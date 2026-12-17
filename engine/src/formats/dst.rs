//! Tajima DST.
//!
//! A 512-byte header of text, then three bytes a command: the move in
//! balanced ternary (a bit each for ±1, ±3, ±9, ±27, ±81 on each axis),
//! with two bits that tell a jump or a color change from a stitch. Y is
//! up. There are no thread colors and no cut command: a cut is said by
//! three jumps in a row.
//!
//! The header starts by naming the design ("LA:"): a file that doesn't
//! isn't a DST, whatever its name. The last record is the end's: a file
//! without it is cut short, read up to its last whole record.

use super::stream::{Command, Op, Stream, moved};
use super::{ReadError, plain_name};

const HEADER: usize = 512;
/// The jumps that say "cut": out and back, ending where they started.
const TRIM_MOVES: [(i32, i32); 3] = [(2, 2), (-4, -4), (2, 2)];
/// This many jumps in a row are a cut.
const JUMPS_FOR_TRIM: usize = 3;

/// One axis of a move as its five ternary digits, units first: each −1,
/// 0 or 1.
fn ternary(mut v: i32) -> [i32; 5] {
    let mut digits = [0; 5];
    for d in &mut digits {
        let r = v.rem_euclid(3);
        *d = if r == 2 { -1 } else { r };
        v = (v - *d) / 3;
    }
    digits
}

/// A move as its three bytes (without the flags). `dy` is up.
fn record(dx: i32, dy: i32) -> [u8; 3] {
    let (x, y) = (ternary(dx), ternary(dy));
    let mut b = [0u8; 3];
    // For each digit (1, 3, 9, 27, 81): the byte it's in, and the bits
    // for +x, −x, +y, −y.
    const PLACES: [(usize, u8, u8, u8, u8); 5] = [
        (0, 0x01, 0x02, 0x80, 0x40),
        (1, 0x01, 0x02, 0x80, 0x40),
        (0, 0x04, 0x08, 0x20, 0x10),
        (1, 0x04, 0x08, 0x20, 0x10),
        (2, 0x04, 0x08, 0x20, 0x10),
    ];
    for (i, &(byte, xp, xn, yp, yn)) in PLACES.iter().enumerate() {
        match x[i] {
            1 => b[byte] |= xp,
            -1 => b[byte] |= xn,
            _ => {}
        }
        match y[i] {
            1 => b[byte] |= yp,
            -1 => b[byte] |= yn,
            _ => {}
        }
    }
    b
}

/// The move three bytes say: (dx, dy), `dy` up.
fn unrecord(b: [u8; 3]) -> (i32, i32) {
    let bit = |byte: usize, mask: u8, worth: i32| if b[byte] & mask != 0 { worth } else { 0 };
    let dx = bit(0, 0x01, 1) - bit(0, 0x02, 1) + bit(1, 0x01, 3) - bit(1, 0x02, 3) + bit(0, 0x04, 9) - bit(0, 0x08, 9)
        + bit(1, 0x04, 27)
        - bit(1, 0x08, 27)
        + bit(2, 0x04, 81)
        - bit(2, 0x08, 81);
    let dy = bit(0, 0x80, 1) - bit(0, 0x40, 1) + bit(1, 0x80, 3) - bit(1, 0x40, 3) + bit(0, 0x20, 9) - bit(0, 0x10, 9)
        + bit(1, 0x20, 27)
        - bit(1, 0x10, 27)
        + bit(2, 0x20, 81)
        - bit(2, 0x10, 81);
    (dx, dy)
}

pub fn write(stream: &Stream) -> Vec<u8> {
    let mut body: Vec<u8> = Vec::new();
    let mut put = |dx: i32, dy: i32, flags: u8| {
        let mut b = record(dx, -dy);
        b[2] |= 0x03 | flags;
        body.extend(b);
    };
    for (c, dx, dy) in stream.moves() {
        match c.op {
            Op::Stitch => put(dx, dy, 0),
            Op::Jump => put(dx, dy, 0x80),
            Op::Trim => TRIM_MOVES.iter().for_each(|&(x, y)| put(x, y, 0x80)),
            Op::ColorChange => put(0, 0, 0xC0),
            Op::End => {}
        }
    }
    put(0, 0, 0xF0);
    let records = body.len() / 3;

    let (x0, y0, x1, y1) = stream.bounds();
    let last = stream.commands.last().map_or((0, 0), |c| (c.x, c.y));
    let signed = |v: i32| format!("{}{:5}", if v < 0 { '-' } else { '+' }, v.abs());
    // Each field ends in a carriage return; the header is text, padded
    // with spaces. Extents are how far the design reaches each way from
    // where it starts (y up).
    let mut header = format!("LA:{:<16}\r", plain_name(&stream.name, 16));
    header += &format!("ST:{records:7}\r");
    header += &format!("CO:{:3}\r", stream.count(Op::ColorChange));
    header += &format!(
        "+X:{:5}\r-X:{:5}\r+Y:{:5}\r-Y:{:5}\r",
        x1.max(0),
        (-x0).max(0),
        (-y0).max(0),
        y1.max(0)
    );
    header += &format!("AX:{}\rAY:{}\r", signed(last.0), signed(-last.1));
    header += &format!("MX:{}\rMY:{}\r", signed(0), signed(0));
    header += "PD:******\r";
    let mut out = header.into_bytes();
    out.push(0x1A);
    out.resize(HEADER, b' ');
    out.extend(body);
    out
}

pub fn read(bytes: &[u8]) -> Result<Stream, ReadError> {
    // (Nothing else tells one: another format's file, or rubbish, would
    // read as a few stitches, and as cut short.)
    if !bytes.starts_with(b"LA:") {
        return Err(ReadError::NotThisFormat);
    }
    if bytes.len() < HEADER {
        return Err(ReadError::Truncated);
    }
    let header = String::from_utf8_lossy(&bytes[..HEADER]);
    let name = header
        .split(['\r', '\n'])
        .find_map(|field| field.strip_prefix("LA:"))
        .map(|n| n.trim().to_string())
        .unwrap_or_default();
    let mut commands: Vec<Command> = Vec::new();
    let (mut x, mut y) = (0i32, 0i32);
    // How many jumps there have been since the last stitch.
    let mut jumps = 0;
    let mut ended = false;
    // (Whole records: part of one after the last is left out.)
    for rec in bytes[HEADER..].as_chunks::<3>().0 {
        let b = [rec[0], rec[1], rec[2]];
        let (dx, dy) = unrecord(b);
        if b[2] & 0xF3 == 0xF3 {
            commands.push(Command { op: Op::End, x, y });
            ended = true;
            break;
        }
        x = moved(x, dx)?;
        y = moved(y, -dy)?;
        if b[2] & 0xC3 == 0xC3 {
            commands.push(Command {
                op: Op::ColorChange,
                x,
                y,
            });
            jumps = 0;
        } else if b[2] & 0x80 != 0 {
            jumps += 1;
            if jumps == JUMPS_FOR_TRIM {
                commands.push(Command { op: Op::Trim, x, y });
            }
            commands.push(Command { op: Op::Jump, x, y });
        } else {
            commands.push(Command { op: Op::Stitch, x, y });
            jumps = 0;
        }
    }
    let colors = Vec::new();
    Ok(Stream {
        name,
        commands,
        colors,
        cut_short: !ended,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::testing::round_trip;
    use crate::formats::{Format, read_stream};

    #[test]
    fn every_move_it_can_say_reads_back() {
        for dx in -121..=121 {
            for dy in [-121, -80, -41, -14, -5, -1, 0, 1, 2, 13, 40, 121] {
                assert_eq!(unrecord(record(dx, dy)), (dx, dy));
                assert_eq!(unrecord(record(dy, dx)), (dy, dx));
            }
        }
    }

    #[test]
    fn the_bits_are_where_the_format_puts_them() {
        // One to the right: the lowest bit of the first byte.
        assert_eq!(record(1, 0), [0x01, 0, 0]);
        // One up: the highest.
        assert_eq!(record(0, 1), [0x80, 0, 0]);
        assert_eq!(record(-81, -81), [0, 0, 0x18]);
        // 5 = 9 − 3 − 1.
        assert_eq!(record(5, 0), [0x04 | 0x02, 0x02, 0]);
    }

    #[test]
    fn the_header_is_text_of_a_fixed_shape() {
        let (written, _) = round_trip(Format::Dst);
        let bytes = write(&written);
        let text = String::from_utf8_lossy(&bytes[..125]).to_string();
        assert!(text.starts_with("LA:Sample          \rST:"), "{text:?}");
        assert_eq!(bytes[124], 0x1A);
        assert!(bytes[125..512].iter().all(|&b| b == b' '));
        assert_eq!((bytes.len() - 512) % 3, 0);
        // The count is of records, the end's included.
        let st: usize = text[23..30].trim().parse().unwrap();
        assert_eq!(st, (bytes.len() - 512) / 3);
        assert_eq!(&text[31..37], "CO:  3");
        assert_eq!(&bytes[bytes.len() - 3..], &[0, 0, 0xF3]);
        // The sample reaches 35 mm right and 30 left of its start.
        assert!(text.contains("+X:  35"), "{text}");
        assert!(text.contains("-X:  300"), "{text}");
    }

    #[test]
    fn what_is_written_reads_back() {
        let (written, read) = round_trip(Format::Dst);
        assert_eq!(read.name, "Sample");
        assert_eq!(read.count(Op::ColorChange), written.count(Op::ColorChange));
        // A cut is told by its three jumps, so a long move after a thread change reads as one too.
        assert!(read.count(Op::Trim) >= written.count(Op::Trim));
        assert_eq!(read.count(Op::Stitch), written.count(Op::Stitch));
    }

    /// The sample as a DST, and where its record numbered `k` starts.
    fn sample_dst() -> Vec<u8> {
        write(&round_trip(Format::Dst).0)
    }

    fn record_at(k: usize) -> usize {
        HEADER + 3 * k
    }

    #[test]
    fn one_cut_short_opens_with_every_whole_record_before_the_cut_and_says_so() {
        let bytes = sample_dst();
        let whole = read_stream(&bytes, Format::Dst).unwrap();
        let records = (bytes.len() - HEADER) / 3;
        // What a file that stopped after record `k` should read as: the
        // same records, without the end the file would have had.
        let ended = |k: usize| {
            let mut file = bytes[..record_at(k)].to_vec();
            file.extend([0, 0, 0xF3]);
            let mut ended = read(&file).unwrap();
            assert_eq!(ended.commands.pop().map(|c| c.op), Some(Op::End));
            ended
        };
        // (The first change of thread.)
        let change = (0..records).find(|&k| bytes[record_at(k) + 2] & 0xF3 == 0xC3).unwrap();
        for k in [records / 4, records / 2, change, records - 1] {
            let ended = ended(k);
            // Between two records, and in the middle of one: the one cut
            // is left out, and every one before it is there.
            for cut in record_at(k)..record_at(k) + 3 {
                let read = read_stream(&bytes[..cut], Format::Dst).unwrap();
                assert!(read.cut_short, "cut at {cut}");
                assert_eq!(read.commands, ended.commands, "cut at {cut}");
                assert_eq!(read.name, "Sample");
            }
        }
        // A change of thread cut is none: the first thread alone.
        let read = read_stream(&bytes[..record_at(change) + 2], Format::Dst).unwrap();
        assert_eq!(read.count(Op::ColorChange), 0);
        assert!(read.count(Op::Stitch) > 100);
        // Cut before its end record: every stitch, and it's said.
        let read = read_stream(&bytes[..bytes.len() - 3], Format::Dst).unwrap();
        assert_eq!(read.count(Op::Stitch), whole.count(Op::Stitch));
        assert!(read.cut_short && !whole.cut_short);
        // Cut in its header, or before anything's sewn: refused.
        for cut in [3, 100, HEADER - 1, HEADER, record_at(1)] {
            let read = read_stream(&bytes[..cut], Format::Dst);
            assert_eq!(read.err(), Some(ReadError::Truncated), "cut at {cut}");
        }
    }

    #[test]
    fn what_doesnt_start_as_a_dst_does_isnt_read_as_one() {
        use crate::formats::testing::{junk, sample};
        use crate::model::Lock;
        // Other formats' files, whole and cut short, though as long as a
        // DST's header and with what reads as a DST's end in them.
        for format in Format::ALL.into_iter().filter(|&format| format != Format::Dst) {
            let bytes = crate::formats::write(&sample(), format, Lock::default()).unwrap();
            for cut in [bytes.len(), bytes.len() * 2 / 3] {
                assert_eq!(read(&bytes[..cut]).err(), Some(ReadError::NotThisFormat), "{format:?}");
            }
        }
        for len in [600, 2000] {
            assert_eq!(read(&junk(len)).err(), Some(ReadError::NotThisFormat), "{len}");
        }
        // A DST's own stitches, after a header that isn't one.
        let mut headless = sample_dst();
        headless[..3].copy_from_slice(b"   ");
        assert_eq!(read(&headless).err(), Some(ReadError::NotThisFormat));
    }
}
