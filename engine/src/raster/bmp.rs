//! A Windows bitmap (BMP) file read into pixels: with a palette of 2,
//! 16 or 256 colors (plain or run-length packed), or 16, 24 or 32 bits
//! a pixel.

use super::{Raster, RasterError, sized};

fn bad(why: &str) -> RasterError {
    RasterError::Malformed(why.into())
}

/// One of a pixel's colors, picked out of its bits by a mask and made a
/// byte.
fn part(pixel: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 0;
    }
    let most = mask >> mask.trailing_zeros();
    let value = (pixel & mask) >> mask.trailing_zeros();
    ((u64::from(value) * 255 + u64::from(most) / 2) / u64::from(most)) as u8
}

pub(super) fn decode(bytes: &[u8]) -> Result<Raster, RasterError> {
    let u16_at = |at: usize| bytes.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |at: usize| {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let short = || bad("the header is cut short");
    let pixels_at = u32_at(10).ok_or_else(short)? as usize;
    let header = u32_at(14).ok_or_else(short)? as usize;
    // The oldest kind of header has less in it, in less room.
    let old = header == 12;
    let (width, tall, bits, packing) = if old {
        (
            i64::from(u16_at(18).ok_or_else(short)?),
            i64::from(u16_at(20).ok_or_else(short)?),
            u16_at(24).ok_or_else(short)?,
            0,
        )
    } else if header >= 40 {
        (
            i64::from(u32_at(18).ok_or_else(short)? as i32),
            i64::from(u32_at(22).ok_or_else(short)? as i32),
            u16_at(28).ok_or_else(short)?,
            u32_at(30).ok_or_else(short)?,
        )
    } else {
        return Err(bad("a header of no known kind"));
    };
    // (Rows run from the bottom up, unless its height is written as
    // less than nothing.)
    let top_down = tall < 0;
    let (width, height) = (
        u32::try_from(width).map_err(|_| bad("no pixels"))?,
        u32::try_from(tall.abs()).map_err(|_| bad("no pixels"))?,
    );
    sized(width, height)?;
    let (w, h) = (width as usize, height as usize);
    // Which bits of a pixel are which color.
    let masked = packing == 3 || packing == 6;
    let mut masks = match bits {
        16 => [0x7C00, 0x03E0, 0x001F, 0],
        _ => [0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0],
    };
    if masked {
        for (k, mask) in masks.iter_mut().take(3).enumerate() {
            *mask = u32_at(54 + 4 * k).ok_or_else(short)?;
        }
    }
    if (masked && header >= 56) || packing == 6 {
        masks[3] = u32_at(66).ok_or_else(short)?;
    }
    // The palette follows the header (and the masks, where they aren't
    // part of it).
    let mut palette: Vec<[u8; 3]> = Vec::new();
    if bits <= 8 {
        let said = if old { 0 } else { u32_at(46).unwrap_or(0) as usize };
        let count = if said == 0 { 1usize << bits } else { said.min(256) };
        let each = if old { 3 } else { 4 };
        let from = 14 + header;
        for k in 0..count {
            // (One cut short has the colors that are there.)
            let Some(c) = bytes.get(from + k * each..from + k * each + 3) else {
                break;
            };
            palette.push([c[2], c[1], c[0]]);
        }
    }
    let inked = |index: u8| -> [u8; 4] {
        let [r, g, b] = palette.get(usize::from(index)).copied().unwrap_or([0, 0, 0]);
        [r, g, b, 255]
    };
    let data = bytes.get(pixels_at..).ok_or_else(|| bad("pixels missing"))?;
    let mut rgba = vec![0u8; w * h * 4];
    // The row of the picture that the file's row `y` is.
    let row_of = |y: usize| if top_down { y } else { h - 1 - y };
    match (packing, bits) {
        (0, 1 | 2 | 4 | 8) | (0 | 3 | 6, 16 | 24 | 32) => {
            let stride = (usize::from(bits) * w).div_ceil(32) * 4;
            if data.len() < stride.checked_mul(h).ok_or(RasterError::TooBig)? {
                return Err(bad("pixels missing"));
            }
            for y in 0..h {
                let row = &data[y * stride..(y + 1) * stride];
                let out = &mut rgba[row_of(y) * w * 4..][..w * 4];
                for (x, pixel) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    *pixel = match bits {
                        1 | 2 | 4 => {
                            let bits = usize::from(bits);
                            let shift = 8 - bits - (x * bits) % 8;
                            inked(row[x * bits / 8] >> shift & ((1 << bits) - 1))
                        }
                        8 => inked(row[x]),
                        24 => [row[x * 3 + 2], row[x * 3 + 1], row[x * 3], 255],
                        _ => {
                            let value = if bits == 16 {
                                u32::from(u16::from_le_bytes([row[x * 2], row[x * 2 + 1]]))
                            } else {
                                u32::from_le_bytes([row[x * 4], row[x * 4 + 1], row[x * 4 + 2], row[x * 4 + 3]])
                            };
                            let solid = if masks[3] == 0 { 255 } else { part(value, masks[3]) };
                            [
                                part(value, masks[0]),
                                part(value, masks[1]),
                                part(value, masks[2]),
                                solid,
                            ]
                        }
                    };
                }
            }
            // (A file that says how solid each pixel is, and says none
            // is at all, means nothing by it.)
            if masks[3] != 0 && rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
                for pixel in rgba.as_chunks_mut::<4>().0 {
                    pixel[3] = 255;
                }
            }
        }
        // Run-length packed: so many of a color, or so many each given.
        (1, 8) | (2, 4) => {
            let nibbles = bits == 4;
            let (mut x, mut y, mut at) = (0usize, 0usize, 0usize);
            let mut put = |x: usize, y: usize, index: u8| {
                if x < w && y < h {
                    rgba[(row_of(y) * w + x) * 4..][..4].copy_from_slice(&inked(index));
                }
            };
            while let Some(&[count, value]) = data.get(at..at + 2).and_then(|pair| pair.first_chunk::<2>()) {
                at += 2;
                match (count, value) {
                    (0, 0) => (x, y) = (0, y + 1),
                    (0, 1) => break,
                    (0, 2) => {
                        let Some(by) = data.get(at..at + 2) else { break };
                        (x, y, at) = (x + usize::from(by[0]), y + usize::from(by[1]), at + 2);
                    }
                    (0, given) => {
                        let given = usize::from(given);
                        let room = if nibbles { given.div_ceil(2) } else { given };
                        let Some(run) = data.get(at..at + room) else { break };
                        for k in 0..given {
                            let index = if nibbles {
                                run[k / 2] >> (4 - 4 * (k % 2)) & 15
                            } else {
                                run[k]
                            };
                            put(x, y, index);
                            x += 1;
                        }
                        // (Each such run fills a whole number of words.)
                        at += room + room % 2;
                    }
                    (count, value) => {
                        for k in 0..usize::from(count) {
                            let index = if nibbles {
                                value >> (4 - 4 * (k % 2)) & 15
                            } else {
                                value
                            };
                            put(x, y, index);
                            x += 1;
                        }
                    }
                }
                if y >= h {
                    break;
                }
            }
            // (What a packed file leaves out is its first color.)
            let first = inked(0);
            for pixel in rgba.as_chunks_mut::<4>().0.iter_mut().filter(|p| p[3] == 0) {
                *pixel = first;
            }
        }
        _ => return Err(bad("packed in a way that isn't read")),
    }
    Raster::from_rgba(width, height, rgba).ok_or_else(|| bad("pixels missing"))
}

#[cfg(test)]
mod tests {
    use super::super::testing::{bytes, striped};
    use super::*;

    /// A bitmap file: the header for `bits` a pixel packed as `packing`,
    /// then `rest` (masks, palette, pixels), which starts at 54.
    fn file(width: i32, height: i32, bits: u16, packing: u32, pixels_at: u32, rest: &[u8]) -> Vec<u8> {
        let mut out = b"BM".to_vec();
        out.extend((54 + rest.len() as u32).to_le_bytes());
        out.extend([0; 4]);
        out.extend(pixels_at.to_le_bytes());
        out.extend(40u32.to_le_bytes());
        out.extend(width.to_le_bytes());
        out.extend(height.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(bits.to_le_bytes());
        out.extend(packing.to_le_bytes());
        out.extend([0; 20]);
        out.extend(rest);
        out
    }

    /// Four colors, as a palette keeps them (blue first).
    const PALETTE: [u8; 16] = [0, 0, 0, 0, 0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0, 0];
    const BLACK: [u8; 4] = [0, 0, 0, 255];
    const RED: [u8; 4] = [255, 0, 0, 255];
    const GREEN: [u8; 4] = [0, 255, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];

    #[test]
    fn a_bitmap_another_program_wrote_reads_as_the_picture_it_was() {
        // (Written by macOS from the striped picture: 24 bits a pixel,
        // its rows from the top.)
        let file = bytes(
            "424dae00000000000000360000002800000007000000fbffffff0100180000000000690000000000000000000000\
             0000000000000000281ec8dc7814fafafa0a0a0a00c8f0281ec8dc7814000000fafafa0a0a0a00c8f0281ec8dc78\
             14fafafa0a0a0a00000000c8f0281ec8dc7814fafafa0a0a0a00c8f0281ec8000000dc7814fafafa0a0a0a00c8f0\
             281ec8dc7814fafafa0000000a0a0a00c8f0281ec8dc7814fafafa0a0a0a00c8f0000000",
        );
        assert_eq!(Raster::decode(&file).unwrap(), striped());
    }

    #[test]
    fn a_palette_s_pixels_are_its_colors_from_the_bottom_row_up() {
        // Three across, two down, 4 bits each: the bottom row first,
        // each row filling whole words.
        let mut rest = PALETTE.to_vec();
        rest.extend([0x01, 0x20, 0, 0, 0x33, 0x10, 0, 0]);
        let read = decode(&file(3, 2, 4, 0, 70, &rest)).unwrap();
        assert_eq!((read.width(), read.height()), (3, 2));
        assert_eq!(
            [read.pixel(0, 0), read.pixel(1, 0), read.pixel(2, 0)],
            [BLUE, BLUE, RED]
        );
        assert_eq!(
            [read.pixel(0, 1), read.pixel(1, 1), read.pixel(2, 1)],
            [BLACK, RED, GREEN]
        );
        // One bit each: of two colors.
        let mut rest = PALETTE[..8].to_vec();
        rest.extend([0b1010_0000, 0, 0, 0]);
        let read = decode(&file(3, 1, 1, 0, 62, &rest)).unwrap();
        assert_eq!(
            [read.pixel(0, 0), read.pixel(1, 0), read.pixel(2, 0)],
            [RED, BLACK, RED]
        );
    }

    #[test]
    fn a_run_length_packed_bitmap_is_unpacked() {
        // Bottom row: three of red, then two given (green, blue). Top
        // row: skipped along by two, then one blue; what's left out is
        // the first color.
        let mut rest = PALETTE.to_vec();
        rest.extend([3, 1, 0, 3, 2, 3, 3, 0, 0, 0, 0, 2, 2, 0, 1, 3, 0, 1]);
        let read = decode(&file(6, 2, 8, 1, 70, &rest)).unwrap();
        let row = |y: u32| (0..6).map(|x| read.pixel(x, y)).collect::<Vec<_>>();
        assert_eq!(row(1), [RED, RED, RED, GREEN, BLUE, BLUE]);
        assert_eq!(row(0), [BLACK, BLACK, BLUE, BLACK, BLACK, BLACK]);
        // Four bits each: a run is two colors by turns.
        let mut rest = PALETTE.to_vec();
        rest.extend([5, 0x12, 0, 1]);
        let read = decode(&file(5, 1, 4, 2, 70, &rest)).unwrap();
        assert_eq!(
            (0..5).map(|x| read.pixel(x, 0)).collect::<Vec<_>>(),
            [RED, GREEN, RED, GREEN, RED]
        );
    }

    #[test]
    fn colors_are_picked_out_of_a_pixel_by_its_masks() {
        // 16 bits a pixel, 5 of red, 6 of green, 5 of blue.
        let mut rest: Vec<u8> = [0xF800u32, 0x07E0, 0x001F]
            .iter()
            .flat_map(|m| m.to_le_bytes())
            .collect();
        for pixel in [0xF800u16, 0x07E0, 0x001F, 0x8410] {
            rest.extend(pixel.to_le_bytes());
        }
        let read = decode(&file(4, 1, 16, 3, 66, &rest)).unwrap();
        assert_eq!(
            [read.pixel(0, 0), read.pixel(1, 0), read.pixel(2, 0)],
            [RED, GREEN, BLUE]
        );
        assert_eq!(read.pixel(3, 0), [132, 130, 132, 255]);
        // With none given, 5 bits of each.
        let rest: Vec<u8> = [0x7C00u16, 0x03E0].iter().flat_map(|p| p.to_le_bytes()).collect();
        let read = decode(&file(2, 1, 16, 0, 54, &rest)).unwrap();
        assert_eq!([read.pixel(0, 0), read.pixel(1, 0)], [RED, GREEN]);
        // 32 bits a pixel: the fourth byte means nothing unless the
        // file says it's how solid the pixel is.
        let read = decode(&file(1, 1, 32, 0, 54, &[10, 20, 30, 0])).unwrap();
        assert_eq!(read.pixel(0, 0), [30, 20, 10, 255]);
        let mut solid = file(2, 1, 32, 3, 138, &[0; 84]);
        solid[14] = 124;
        for (k, mask) in [0x00FF_0000u32, 0x0000_FF00, 0x0000_00FF, 0xFF00_0000]
            .iter()
            .enumerate()
        {
            solid[54 + 4 * k..58 + 4 * k].copy_from_slice(&mask.to_le_bytes());
        }
        solid.extend([10, 20, 30, 128, 1, 2, 3, 255]);
        let read = decode(&solid).unwrap();
        assert_eq!(
            [read.pixel(0, 0), read.pixel(1, 0)],
            [[30, 20, 10, 128], [3, 2, 1, 255]]
        );
    }

    #[test]
    fn a_damaged_bitmap_is_refused() {
        let whole = file(3, 2, 24, 0, 54, &[0; 24]);
        assert!(decode(&whole).is_ok());
        // Cut short, in the header or in the pixels.
        assert!(matches!(decode(&whole[..20]), Err(RasterError::Malformed(_))));
        assert!(matches!(decode(&whole[..70]), Err(RasterError::Malformed(_))));
        // No pixels, too many, or packed some other way.
        assert!(matches!(
            decode(&file(0, 2, 24, 0, 54, &[])),
            Err(RasterError::Malformed(_))
        ));
        assert_eq!(decode(&file(60_000, 60_000, 24, 0, 54, &[])), Err(RasterError::TooBig));
        assert!(matches!(
            decode(&file(3, 2, 24, 4, 54, &[0; 24])),
            Err(RasterError::Malformed(_))
        ));
        assert_eq!(Raster::decode(b"BM"), decode(b"BM"));
    }
}
