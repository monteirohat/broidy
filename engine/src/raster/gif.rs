//! A GIF file read into pixels: its first picture (of one that moves,
//! where it starts), on the page the file gives it.

use super::{Raster, RasterError, sized};

fn bad(why: &str) -> RasterError {
    RasterError::Malformed(why.into())
}

/// The most codes the packing has names for.
const CODES: usize = 4096;

/// A picture's pixels unpacked (LZW, as GIF has it: codes that grow from
/// `least` + 1 bits to 12, the first bit of each the lowest), up to
/// `pixels` of them: each a place in the palette. Where the packing goes
/// wrong, what there was up to there.
fn unpacked(data: &[u8], least: u8, pixels: usize) -> Vec<u8> {
    let clear = 1u16 << least;
    let end = clear + 1;
    // Each code past those is an earlier one's pixels and one more.
    let mut before = [0u16; CODES];
    let mut more = [0u8; CODES];
    let mut out: Vec<u8> = Vec::with_capacity(pixels);
    let (mut bits, mut have) = (0u32, 0u32);
    let mut size = u32::from(least) + 1;
    let mut next = end + 1;
    let mut last: Option<(u16, u8)> = None;
    let mut run: Vec<u8> = Vec::new();
    for &byte in data {
        bits |= u32::from(byte) << have;
        have += 8;
        while have >= size {
            let code = (bits & ((1 << size) - 1)) as u16;
            bits >>= size;
            have -= size;
            if code == clear {
                (size, next, last) = (u32::from(least) + 1, end + 1, None);
                continue;
            }
            if code == end || out.len() >= pixels {
                return out;
            }
            let Some((was, first_was)) = last else {
                if code > clear {
                    return out;
                }
                out.push(code as u8);
                last = Some((code, code as u8));
                continue;
            };
            if code > next {
                return out;
            }
            // (A code not yet named is the last one's pixels and the
            // first of them again.)
            let mut at = code;
            if code == next {
                run.push(first_was);
                at = was;
            }
            while at > end {
                run.push(more[usize::from(at)]);
                at = before[usize::from(at)];
            }
            let first = at as u8;
            run.push(first);
            if usize::from(next) < CODES {
                before[usize::from(next)] = was;
                more[usize::from(next)] = first;
                next += 1;
                if u32::from(next) == 1 << size && size < 12 {
                    size += 1;
                }
            }
            out.extend(run.drain(..).rev());
            last = Some((code, first));
        }
    }
    out
}

pub(super) fn decode(bytes: &[u8]) -> Result<Raster, RasterError> {
    let short = || bad("the file is cut short");
    let u16_at = |at: usize| {
        bytes
            .get(at..at + 2)
            .map(|b| usize::from(u16::from_le_bytes([b[0], b[1]])))
            .ok_or_else(short)
    };
    let byte_at = |at: usize| bytes.get(at).copied().ok_or_else(short);
    // A palette of `count` colors at `at`.
    let colors = |at: usize, count: usize| -> Result<Vec<[u8; 3]>, RasterError> {
        let table = bytes.get(at..at + count * 3).ok_or_else(short)?;
        Ok(table.as_chunks::<3>().0.to_vec())
    };
    let (page_wide, page_tall) = (u16_at(6)?, u16_at(8)?);
    let packed = byte_at(10)?;
    let mut at = 13;
    let mut shared: Vec<[u8; 3]> = Vec::new();
    if packed & 0x80 != 0 {
        let count = 2usize << (packed & 7);
        shared = colors(at, count)?;
        at += count * 3;
    }
    // The color that stands for nothing, if the picture has one.
    let mut clear: Option<u8> = None;
    loop {
        match byte_at(at)? {
            // Something said about the picture that follows.
            0x21 => {
                let kind = byte_at(at + 1)?;
                at += 2;
                if kind == 0xF9 && byte_at(at)? >= 4 && byte_at(at + 1)? & 1 != 0 {
                    clear = Some(byte_at(at + 4)?);
                }
                loop {
                    let size = usize::from(byte_at(at)?);
                    at += 1 + size;
                    if size == 0 {
                        break;
                    }
                }
            }
            // A picture.
            0x2C => {
                let (left, top, wide, tall) = (u16_at(at + 1)?, u16_at(at + 3)?, u16_at(at + 5)?, u16_at(at + 7)?);
                let packed = byte_at(at + 9)?;
                at += 10;
                let mut palette = shared;
                if packed & 0x80 != 0 {
                    let count = 2usize << (packed & 7);
                    palette = colors(at, count)?;
                    at += count * 3;
                }
                let least = byte_at(at)?;
                if !(1..=11).contains(&least) {
                    return Err(bad("packed in a way that isn't read"));
                }
                at += 1;
                // (A page of no size is the picture's.)
                let (page_wide, page_tall) = if page_wide == 0 || page_tall == 0 {
                    (left + wide, top + tall)
                } else {
                    (page_wide, page_tall)
                };
                sized(page_wide as u32, page_tall as u32)?;
                sized(wide as u32, tall as u32)?;
                let mut data: Vec<u8> = Vec::new();
                // (One cut short has the rows that are there.)
                while let Some(&size) = bytes.get(at).filter(|&&size| size != 0) {
                    let rest = &bytes[at + 1..];
                    data.extend_from_slice(&rest[..rest.len().min(usize::from(size))]);
                    at += 1 + usize::from(size);
                }
                let pixels = unpacked(&data, least, wide * tall);
                // Rows in order; or every eighth, then those half way
                // between, and so on.
                let rows: Vec<usize> = if packed & 0x40 != 0 {
                    [(0, 8), (4, 8), (2, 4), (1, 2)]
                        .into_iter()
                        .flat_map(|(from, step)| (from..tall).step_by(step))
                        .collect()
                } else {
                    (0..tall).collect()
                };
                let mut rgba = vec![0u8; page_wide * page_tall * 4];
                for (row, line) in rows.into_iter().zip(pixels.chunks(wide)) {
                    for (x, &index) in line.iter().enumerate() {
                        let (px, py) = (left + x, top + row);
                        if px >= page_wide || py >= page_tall || Some(index) == clear {
                            continue;
                        }
                        let [r, g, b] = palette.get(usize::from(index)).copied().unwrap_or([0, 0, 0]);
                        rgba[(py * page_wide + px) * 4..][..4].copy_from_slice(&[r, g, b, 255]);
                    }
                }
                return Raster::from_rgba(page_wide as u32, page_tall as u32, rgba)
                    .ok_or_else(|| bad("pixels missing"));
            }
            _ => return Err(bad("no picture in it")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::{bytes, striped};
    use super::*;

    /// Pixels (each one of four colors) packed the plainest way: none
    /// named but the colors themselves, starting afresh every other one.
    fn packed(pixels: &[u8]) -> Vec<u8> {
        let (mut bits, mut have, mut out) = (0u32, 0u32, Vec::new());
        let mut codes: Vec<u32> = Vec::new();
        for pair in pixels.chunks(2) {
            codes.push(4);
            codes.extend(pair.iter().map(|&p| u32::from(p)));
        }
        codes.push(5);
        for code in codes {
            bits |= code << have;
            have += 3;
            while have >= 8 {
                out.push(bits as u8);
                bits >>= 8;
                have -= 8;
            }
        }
        if have > 0 {
            out.push(bits as u8);
        }
        out
    }

    /// A GIF on a page `page` across and down, of one picture at `at`
    /// of size `size`, in black, red, green and blue.
    fn file(
        page: (u16, u16),
        at: (u16, u16),
        size: (u16, u16),
        interlaced: bool,
        clear: Option<u8>,
        pixels: &[u8],
    ) -> Vec<u8> {
        let mut out = b"GIF89a".to_vec();
        out.extend(page.0.to_le_bytes());
        out.extend(page.1.to_le_bytes());
        out.extend([0x81, 0, 0]);
        out.extend([0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255]);
        if let Some(clear) = clear {
            out.extend([0x21, 0xF9, 4, 1, 0, 0, clear, 0]);
        }
        out.push(0x2C);
        for v in [at.0, at.1, size.0, size.1] {
            out.extend(v.to_le_bytes());
        }
        out.push(if interlaced { 0x40 } else { 0 });
        out.push(2);
        let data = packed(pixels);
        out.push(data.len() as u8);
        out.extend(data);
        out.extend([0, 0x3B]);
        out
    }

    const NOTHING: [u8; 4] = [0, 0, 0, 0];
    const BLACK: [u8; 4] = [0, 0, 0, 255];
    const RED: [u8; 4] = [255, 0, 0, 255];
    const GREEN: [u8; 4] = [0, 255, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];

    #[test]
    fn a_gif_another_program_wrote_reads_as_the_picture_it_was() {
        // (Written by macOS from the striped picture, its colors packed
        // with names for runs of them. Its white is a little whiter.)
        let file = bytes(
            "47494638376107000500a200000000000a0a0ac81e281478dcf0c800ffffff00000000000021f90404000000002c\
             000000000700050000030b285341ca6eb53765849424003b",
        );
        let (read, drawn) = (Raster::decode(&file).unwrap(), striped());
        assert_eq!((read.width(), read.height()), (7, 5));
        assert!(read.rgba().iter().zip(drawn.rgba()).all(|(a, b)| a.abs_diff(*b) <= 5));
    }

    #[test]
    fn a_gif_s_picture_lies_on_its_page_with_nothing_round_it() {
        // Two by two, one along and one down a page of four by three.
        let read = decode(&file((4, 3), (1, 1), (2, 2), false, None, &[1, 2, 3, 0])).unwrap();
        assert_eq!((read.width(), read.height()), (4, 3));
        let row = |y: u32| (0..4).map(|x| read.pixel(x, y)).collect::<Vec<_>>();
        assert_eq!(row(0), [NOTHING; 4]);
        assert_eq!(row(1), [NOTHING, RED, GREEN, NOTHING]);
        assert_eq!(row(2), [NOTHING, BLUE, BLACK, NOTHING]);
        // One of its colors can stand for nothing.
        let read = decode(&file((2, 2), (0, 0), (2, 2), false, Some(2), &[1, 2, 3, 0])).unwrap();
        assert_eq!(
            [read.pixel(0, 0), read.pixel(1, 0), read.pixel(0, 1)],
            [RED, NOTHING, BLUE]
        );
        // A page of no size is the picture's.
        let read = decode(&file((0, 0), (0, 0), (2, 1), false, None, &[3, 3])).unwrap();
        assert_eq!((read.width(), read.height()), (2, 1));
    }

    #[test]
    fn rows_kept_out_of_order_are_put_back() {
        // Five rows of one pixel, kept as the first, (there's no
        // fifth,) the third, then the second and fourth... which is
        // rows 0, 4, 2, 1, 3.
        let read = decode(&file((1, 5), (0, 0), (1, 5), true, None, &[1, 2, 3, 1, 3])).unwrap();
        let down: Vec<[u8; 4]> = (0..5).map(|y| read.pixel(0, y)).collect();
        assert_eq!(down, [RED, RED, BLUE, BLUE, GREEN]);
    }

    #[test]
    fn a_damaged_gif_is_refused_or_read_as_far_as_it_goes() {
        let whole = file((2, 2), (0, 0), (2, 2), false, None, &[1, 2, 3, 0]);
        // Cut short before the picture: refused.
        assert!(matches!(decode(&whole[..20]), Err(RasterError::Malformed(_))));
        // Cut short in it: the rows that are there.
        let read = decode(&whole[..whole.len() - 3]).unwrap();
        assert_eq!(
            [read.pixel(0, 0), read.pixel(1, 0), read.pixel(1, 1)],
            [RED, GREEN, NOTHING]
        );
        // No picture in it at all.
        let mut none = whole[..25].to_vec();
        none.push(0x3B);
        assert!(matches!(decode(&none), Err(RasterError::Malformed(_))));
        assert_eq!(
            decode(&file((60_000, 60_000), (0, 0), (1, 1), false, None, &[1])),
            Err(RasterError::TooBig)
        );
    }
}
