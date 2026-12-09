//! Zip archives, as far as the engine needs them: several files
//! written as one (stored as they are: machine files are small, and a
//! page's picture is text), and an archive's files read back.

use crate::formats::ReadError;

/// One file of an archive: its name (folders with `/`) and its bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filed {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// The most files read from one archive, and the most bytes from one
/// of its files: an archive that claims more is damaged, or isn't
/// meant kindly.
const MOST_FILES: usize = 4096;
const LARGEST: usize = 64 << 20;

/// The check sum zip keeps of each file (CRC-32).
fn check_sum(bytes: &[u8]) -> u32 {
    let mut sum = !0u32;
    for &byte in bytes {
        sum ^= u32::from(byte);
        for _ in 0..8 {
            sum = (sum >> 1) ^ (0xEDB8_8320 & 0u32.wrapping_sub(sum & 1));
        }
    }
    !sum
}

/// Files as one zip archive. The same files always come to the same
/// bytes: no file says when it was made.
pub fn zip(files: &[Filed]) -> Vec<u8> {
    // (The first day a zip can say: 1 January 1980.)
    const DAY: u16 = 1 << 5 | 1;
    // (Names are UTF-8.)
    const FLAGS: u16 = 1 << 11;
    let short = |n: usize| u16::try_from(n).unwrap_or(u16::MAX).to_le_bytes();
    let long = |n: usize| u32::try_from(n).unwrap_or(u32::MAX).to_le_bytes();
    let mut out: Vec<u8> = Vec::new();
    let mut listed: Vec<u8> = Vec::new();
    for file in files {
        let (at, sum) = (out.len(), check_sum(&file.bytes));
        // What's said of the file before it, and again in the list.
        let mut said: Vec<u8> = Vec::new();
        said.extend(20u16.to_le_bytes());
        said.extend(FLAGS.to_le_bytes());
        said.extend(0u16.to_le_bytes());
        said.extend(0u16.to_le_bytes());
        said.extend(DAY.to_le_bytes());
        said.extend(sum.to_le_bytes());
        said.extend(long(file.bytes.len()));
        said.extend(long(file.bytes.len()));
        said.extend(short(file.name.len()));
        said.extend(0u16.to_le_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(&said);
        out.extend(file.name.as_bytes());
        out.extend(&file.bytes);
        listed.extend(b"PK\x01\x02");
        listed.extend(20u16.to_le_bytes());
        listed.extend(&said);
        // No comment, the first disk, a plain file, and where it is.
        listed.extend([0u8; 2 + 2 + 2 + 4]);
        listed.extend(long(at));
        listed.extend(file.name.as_bytes());
    }
    let at = out.len();
    out.extend(&listed);
    out.extend(b"PK\x05\x06");
    out.extend([0u8; 4]);
    out.extend(short(files.len()));
    out.extend(short(files.len()));
    out.extend(long(listed.len()));
    out.extend(long(at));
    out.extend(0u16.to_le_bytes());
    out
}

/// Whether bytes are a zip archive's, by how they start.
pub fn is_zip(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06")
}

/// A zip archive's files, in the order its list has them (folders
/// aren't files). Read from the list at its end, as archives are meant
/// to be; a file packed in a way other than stored or deflated, or one
/// that isn't what its check sum says, is damage.
pub fn unzip(bytes: &[u8]) -> Result<Vec<Filed>, ReadError> {
    let short = |at: usize| -> Result<usize, ReadError> {
        let b = bytes.get(at..at + 2).ok_or(ReadError::Truncated)?;
        Ok(usize::from(u16::from_le_bytes([b[0], b[1]])))
    };
    let long = |at: usize| -> Result<usize, ReadError> {
        let b = bytes.get(at..at + 4).ok_or(ReadError::Truncated)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    };
    if !is_zip(bytes) {
        return Err(ReadError::NotThisFormat);
    }
    // The end of the list: the last place its mark is.
    let end = (0..=bytes.len().saturating_sub(22))
        .rev()
        .find(|&at| bytes[at..].starts_with(b"PK\x05\x06"))
        .ok_or(ReadError::Truncated)?;
    let (count, mut at) = (short(end + 10)?, long(end + 16)?);
    if count > MOST_FILES {
        return Err(ReadError::Malformed("more files than an archive holds"));
    }
    let mut files = Vec::with_capacity(count);
    for _ in 0..count {
        if !bytes.get(at..).is_some_and(|rest| rest.starts_with(b"PK\x01\x02")) {
            return Err(ReadError::Malformed("an archive's list that isn't one"));
        }
        let (how, sum) = (short(at + 10)?, long(at + 16)?);
        let (packed, size) = (long(at + 20)?, long(at + 24)?);
        let (name, more, comment) = (short(at + 28)?, short(at + 30)?, short(at + 32)?);
        let file = long(at + 42)?;
        let named = bytes.get(at + 46..at + 46 + name).ok_or(ReadError::Truncated)?;
        at += 46 + name + more + comment;
        let name = String::from_utf8_lossy(named).into_owned();
        if name.ends_with('/') {
            continue;
        }
        if size > LARGEST {
            return Err(ReadError::Malformed("a file too large"));
        }
        // The file itself: after what's said before it there.
        if !bytes.get(file..).is_some_and(|rest| rest.starts_with(b"PK\x03\x04")) {
            return Err(ReadError::Malformed("an archive's file that isn't there"));
        }
        let from = file + 30 + short(file + 26)? + short(file + 28)?;
        let kept = bytes.get(from..from + packed).ok_or(ReadError::Truncated)?;
        let own = match how {
            0 => kept.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(kept, LARGEST)
                .map_err(|_| ReadError::Malformed("a file that doesn't unpack"))?,
            _ => return Err(ReadError::Malformed("a file packed some other way")),
        };
        if own.len() != size || check_sum(&own) as usize != sum {
            return Err(ReadError::Malformed("a file that isn't what the archive says"));
        }
        files.push(Filed { name, bytes: own });
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filed(name: &str, bytes: &[u8]) -> Filed {
        Filed {
            name: name.to_string(),
            bytes: bytes.to_vec(),
        }
    }

    #[test]
    fn files_zipped_are_the_files_they_were() {
        assert_eq!(check_sum(b"123456789"), 0xCBF4_3926);
        let files = vec![
            filed("maçã.pes", b"#PES0001"),
            filed("pages/worksheet.html", &b"<html>".repeat(500)),
            filed("empty.txt", b""),
        ];
        let archive = zip(&files);
        assert!(is_zip(&archive) && !is_zip(b"#PES0001"));
        assert_eq!(unzip(&archive), Ok(files.clone()));
        assert_eq!(zip(&files), archive);
        assert_eq!(unzip(&zip(&[])), Ok(vec![]));
    }

    #[test]
    fn a_deflated_file_is_unpacked() {
        // "hello hello hello hello\n", deflated by zlib, in an archive.
        let archive: &[u8] = &[
            0x50, 0x4b, 0x03, 0x04, 0x14, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x21, 0x00, 0x00, 0x88, 0x59, 0x0b,
            0x0b, 0x00, 0x00, 0x00, 0x18, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x61, 0x2e, 0x74, 0x78, 0x74, 0xcb,
            0x48, 0xcd, 0xc9, 0xc9, 0x57, 0xc8, 0x40, 0x27, 0xb9, 0x00, 0x50, 0x4b, 0x01, 0x02, 0x14, 0x00, 0x14, 0x00,
            0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x21, 0x00, 0x00, 0x88, 0x59, 0x0b, 0x0b, 0x00, 0x00, 0x00, 0x18, 0x00,
            0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x61, 0x2e, 0x74, 0x78, 0x74, 0x50, 0x4b, 0x05, 0x06, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01,
            0x00, 0x33, 0x00, 0x00, 0x00, 0x2e, 0x00, 0x00, 0x00, 0x00, 0x00,
        ];
        assert_eq!(unzip(archive), Ok(vec![filed("a.txt", b"hello hello hello hello\n")]));
    }

    #[test]
    fn what_isnt_an_archive_or_is_a_damaged_one_is_said() {
        assert_eq!(unzip(b"#PES0001"), Err(ReadError::NotThisFormat));
        let archive = zip(&[filed("a.txt", b"hello")]);
        assert_eq!(unzip(&archive[..archive.len() - 30]), Err(ReadError::Truncated));
        // A byte of the file changed: it's not what its check sum says.
        let mut changed = archive.clone();
        changed[30 + 5] ^= 1;
        assert!(matches!(unzip(&changed), Err(ReadError::Malformed(_))));
    }
}
