//! Husqvarna Viking / Pfaff VP3.
//!
//! Blocks within blocks, each starting with how long it is: the file,
//! the design, then one block a thread, holding the thread's own color
//! and its stitches. Numbers are big-endian. Places are in thousandths
//! of a millimetre with y up; the stitches themselves are moves in
//! tenths, y down, a byte each way, with 0x80 opening a longer one.

use super::stream::{Command, Op, Stream, moved};
use super::{Bytes, ReadError};
use crate::model::Color;

const MAGIC: &[u8; 6] = b"%vsm%\0";
/// The program the file says it's from. Readers expect a name here.
const PRODUCER: &str = "Produced by     Software Ltd";

fn i32be(out: &mut Vec<u8>, v: i32) {
    out.extend(v.to_be_bytes());
}

/// Text as the file keeps it: its length in bytes, then UTF-16.
fn text16(out: &mut Vec<u8>, text: &str) {
    let units: Vec<u16> = text.encode_utf16().collect();
    out.extend(((units.len() * 2) as u16).to_be_bytes());
    for u in units {
        out.extend(u.to_be_bytes());
    }
}

/// Text in single bytes: its length, then the bytes.
fn text8(out: &mut Vec<u8>, text: &str) {
    out.extend((text.len() as u16).to_be_bytes());
    out.extend(text.bytes());
}

/// Leaves room for a block's length, to be filled in by [`close`].
fn open(out: &mut Vec<u8>) -> usize {
    out.extend([0u8; 4]);
    out.len()
}

/// Writes a block's length now that it's all there: from just after the
/// length to here.
fn close(out: &mut [u8], opened: usize) {
    let len = (out.len() - opened) as u32;
    out[opened - 4..opened].copy_from_slice(&len.to_be_bytes());
}

/// Tenths of a millimetre to thousandths.
const FINE: i32 = 100;

pub fn write(stream: &Stream) -> Vec<u8> {
    let (x0, y0, x1, y1) = stream.bounds();
    let (w, h) = (x1 - x0, y1 - y0);
    // The design's middle, on a whole tenth.
    let (cx, cy) = (x0 + w / 2, y0 + h / 2);
    // Each thread's commands. (The end isn't one of them.)
    let mut threads: Vec<Vec<Command>> = vec![Vec::new()];
    for c in stream.commands.iter().filter(|c| c.op != Op::End) {
        if c.op == Op::ColorChange {
            threads.push(Vec::new());
        } else {
            threads.last_mut().unwrap().push(*c);
        }
    }
    if stream.commands.is_empty() {
        threads.clear();
    }

    let mut out = MAGIC.to_vec();
    text16(&mut out, PRODUCER);
    out.extend([0x00, 0x02, 0x00]);
    let file = open(&mut out);
    text16(&mut out, "");
    // How far the design reaches: right, up, left, down.
    i32be(&mut out, x1 * FINE);
    i32be(&mut out, -y0 * FINE);
    i32be(&mut out, x0 * FINE);
    i32be(&mut out, -y1 * FINE);
    i32be(
        &mut out,
        stream.commands.iter().filter(|c| c.op != Op::End).count() as i32,
    );
    // (No more than 255 threads are given it: see [`super::write_stream`].)
    out.extend([0x00, threads.len().min(255) as u8, 0x0C, 0x00, 0x01]);
    out.extend([0x00, 0x03, 0x00]);
    let design = open(&mut out);
    i32be(&mut out, cx * FINE);
    i32be(&mut out, -cy * FINE);
    out.extend([0, 0, 0]);
    // The same reach, from the middle; then the size.
    i32be(&mut out, -(w / 2) * FINE);
    i32be(&mut out, (w / 2) * FINE);
    i32be(&mut out, -(h / 2) * FINE);
    i32be(&mut out, (h / 2) * FINE);
    i32be(&mut out, w * FINE);
    i32be(&mut out, h * FINE);
    text16(&mut out, "");
    out.extend([0x64, 0x64]);
    // Unscaled and unturned.
    for v in [4096, 0, 0, 4096] {
        i32be(&mut out, v);
    }
    out.extend(b"xxPP\x01\x00");
    text16(&mut out, PRODUCER);
    out.extend((threads.len() as u16).to_be_bytes());

    // Where the needle was left by the thread before.
    let mut from = (0, 0);
    for (k, commands) in threads.iter().enumerate() {
        let color = stream.colors.get(k).copied().unwrap_or(Color::BLACK);
        let last = commands.last().map_or(from, |c| (c.x, c.y));
        out.extend([0x00, 0x05, 0x00]);
        let block = open(&mut out);
        // Where this thread starts, from the design's middle.
        i32be(&mut out, (from.0 - cx) * FINE);
        i32be(&mut out, -(from.1 - cy) * FINE);
        // The thread: one shade, its color, a 40-weight embroidery thread.
        out.extend([0x01, 0x00, color.r, color.g, color.b, 0x00, 0x00, 0x00, 0x05, 0x28]);
        text8(&mut out, "");
        text8(&mut out, &color.to_hex());
        text8(&mut out, "");
        // How far this thread takes the needle in all.
        i32be(&mut out, (last.0 - from.0) * FINE);
        i32be(&mut out, -(last.1 - from.1) * FINE);
        out.extend([0x00, 0x01, 0x00]);
        let stitches = open(&mut out);
        out.extend([0x0A, 0xF6, 0x00]);
        // Moves without sewing aren't written: the stitch after one
        // carries the whole way there, the long way.
        let mut at = from;
        for c in commands {
            match c.op {
                Op::Stitch => {
                    let (dx, dy) = (c.x - at.0, c.y - at.1);
                    if (-127..=127).contains(&dx) && (-127..=127).contains(&dy) {
                        out.extend([dx as i8 as u8, dy as i8 as u8]);
                    } else {
                        out.extend([0x80, 0x01]);
                        out.extend((dx as i16).to_be_bytes());
                        out.extend((dy as i16).to_be_bytes());
                        out.extend([0x80, 0x02]);
                    }
                    at = (c.x, c.y);
                }
                Op::Trim => out.extend([0x80, 0x03]),
                _ => {}
            }
        }
        if k + 1 == threads.len() {
            out.extend([0x80, 0x03]);
        }
        close(&mut out, stitches);
        out.push(0x00);
        close(&mut out, block);
        from = last;
    }
    close(&mut out, design);
    close(&mut out, file);
    out
}

fn skip_text(r: &mut Bytes) -> Result<(), ReadError> {
    let len = r.u16_be()? as usize;
    r.skip(len)
}

pub fn read(bytes: &[u8]) -> Result<Stream, ReadError> {
    if !bytes.starts_with(b"%vsm%") {
        return Err(ReadError::NotThisFormat);
    }
    let mut r = Bytes::new(bytes);
    r.skip(6)?;
    skip_text(&mut r)?;
    r.skip(3 + 4)?;
    skip_text(&mut r)?;
    r.skip(4 * 4 + 4)?;
    r.skip(5 + 3 + 4)?;
    let cx = r.i32_be()?;
    let cy = -r.i32_be()?;
    r.skip(3 + 6 * 4)?;
    skip_text(&mut r)?;
    r.skip(2 + 4 * 4 + 6)?;
    skip_text(&mut r)?;
    let count = r.u16_be()? as usize;

    let mut commands: Vec<Command> = Vec::new();
    let mut colors: Vec<Color> = Vec::new();
    // Thousandths to the tenth, the half way one always the same way.
    let units = |fine: i64| (fine + i64::from(FINE) / 2).div_euclid(i64::from(FINE)) as i32;
    // Where the first thread starts, in thousandths: the others are
    // placed from there, so that threads are as far apart as the file
    // has them. (Each start taken to the tenth by itself, in a file
    // whose middle is between two tenths the threads to the left of
    // the middle went a tenth from those to its right.)
    let mut first: Option<(i64, i64)> = None;
    for k in 0..count {
        r.skip(3)?;
        let len = r.u32_be()? as usize;
        let end =
            r.at.checked_add(len)
                .filter(|&e| e <= bytes.len())
                .ok_or(ReadError::Truncated)?;
        let starts = (
            i64::from(cx) + i64::from(r.i32_be()?),
            i64::from(cy) - i64::from(r.i32_be()?),
        );
        let from = *first.get_or_insert(starts);
        let x = units(from.0).wrapping_add(units(starts.0 - from.0));
        let y = units(from.1).wrapping_add(units(starts.1 - from.1));
        // The thread: its shades (the first is shown), then three texts.
        let shades = r.u8()? as usize;
        r.skip(1)?;
        let rgb = r.take(3)?;
        colors.push(Color::rgb(rgb[0], rgb[1], rgb[2]));
        r.skip(shades.saturating_sub(1) * 6 + 5)?;
        for _ in 0..3 {
            skip_text(&mut r)?;
        }
        r.skip(8 + 3)?;
        let stitches = r.u32_be()? as usize;
        let stop =
            r.at.checked_add(stitches)
                .filter(|&e| e <= end)
                .ok_or(ReadError::Malformed("a block longer than its file"))?;
        r.skip(3)?;
        if k > 0 {
            commands.push(Command {
                op: Op::ColorChange,
                x,
                y,
            });
        }
        let (mut x, mut y) = (x, y);
        // The needle is up: after a cut, or at a thread's start.
        let mut lifted = true;
        while r.at + 1 < stop {
            let (a, b) = (r.u8()?, r.u8()?);
            if a != 0x80 {
                x = moved(x, a as i8 as i32)?;
                y = moved(y, b as i8 as i32)?;
                commands.push(Command { op: Op::Stitch, x, y });
                lifted = false;
                continue;
            }
            match b {
                0x01 => {
                    if r.at + 4 > stop {
                        break;
                    }
                    x = moved(x, r.i16_be()? as i32)?;
                    y = moved(y, r.i16_be()? as i32)?;
                    // The first stitch after the needle was lifted
                    // carries the move to where it comes down.
                    if lifted {
                        commands.push(Command { op: Op::Jump, x, y });
                    }
                    commands.push(Command { op: Op::Stitch, x, y });
                    lifted = false;
                }
                0x03 => {
                    commands.push(Command { op: Op::Trim, x, y });
                    lifted = true;
                }
                // 0x02 closes a long stitch; anything else is passed over.
                _ => {}
            }
        }
        r.seek(end)?;
    }
    if !commands.is_empty() {
        let (x, y) = commands.last().map_or((0, 0), |c| (c.x, c.y));
        commands.push(Command { op: Op::End, x, y });
    } else {
        colors.clear();
    }
    Ok(Stream {
        name: String::new(),
        commands,
        colors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::Format;
    use crate::formats::testing::round_trip;

    #[test]
    fn blocks_say_how_long_they_are() {
        let (written, read) = round_trip(Format::Vp3);
        let bytes = write(&written);
        assert_eq!(&bytes[..6], b"%vsm%\0");
        // The producer's name: 28 letters, two bytes each.
        assert_eq!(&bytes[6..8], &[0, 56]);
        assert_eq!(&bytes[64..67], &[0, 2, 0]);
        // The file block runs to the end of the file, and so does the design's.
        let u32at = |i: usize| u32::from_be_bytes(bytes[i..i + 4].try_into().unwrap()) as usize;
        assert_eq!(67 + 4 + u32at(67), bytes.len());
        assert_eq!(&bytes[98..101], &[0, 3, 0]);
        assert_eq!(101 + 4 + u32at(101), bytes.len());
        // Four threads, counted in a byte up top and in two further down.
        assert_eq!(bytes[94], 4);
        assert_eq!(&bytes[224..226], &[0, 4]);
        // The first thread's block follows, and the next starts where it says it ends.
        assert_eq!(&bytes[226..229], &[0, 5, 0]);
        let second = 229 + 4 + u32at(229);
        assert_eq!(&bytes[second..second + 3], &[0, 5, 0]);
        assert_eq!(&bytes[bytes.len() - 3..], &[0x80, 0x03, 0x00]);
        // Threads keep their own colors.
        assert_eq!(read.colors, written.colors);
    }

    /// A file from another program may have its middle between two
    /// tenths of a millimetre, and so every thread's start: threads
    /// either side of the middle are then as far apart as they were
    /// sewn, not a tenth further (each start was taken to the tenth
    /// further from the middle, the one to the left leftward and the
    /// one to the right rightward).
    #[test]
    fn threads_stay_as_far_apart_where_the_middle_is_between_two_tenths() {
        let at = |op, x, y| Command { op, x, y };
        let stream = Stream {
            name: String::new(),
            commands: vec![
                at(Op::Stitch, -100, -100),
                at(Op::Stitch, -90, -100),
                at(Op::ColorChange, -90, -100),
                at(Op::Stitch, 100, 100),
                at(Op::Stitch, 110, 100),
                at(Op::End, 110, 100),
            ],
            colors: vec![Color::rgb(200, 0, 0), Color::BLACK],
        };
        let bytes = write(&stream);
        // Where each stitch is from the first.
        let apart = |stream: &Stream| -> Vec<(i32, i32)> {
            let sewn: Vec<&Command> = stream.commands.iter().filter(|c| c.op == Op::Stitch).collect();
            sewn.iter().map(|c| (c.x - sewn[0].x, c.y - sewn[0].y)).collect()
        };
        let plain = read(&bytes).unwrap();
        assert_eq!(apart(&plain), [(0, 0), (10, 0), (200, 200), (210, 200)]);
        // The same file, its middle half a tenth to the right and down.
        assert_eq!(&bytes[98..101], &[0, 3, 0]);
        let mut moved = bytes.clone();
        for (place, by) in [(105, 50), (109, -50)] {
            let was = i32::from_be_bytes(moved[place..place + 4].try_into().unwrap());
            moved[place..place + 4].copy_from_slice(&(was + by).to_be_bytes());
        }
        let read_moved = read(&moved).unwrap();
        assert_eq!(apart(&read_moved), apart(&plain));
        // And half a tenth the other way.
        let mut moved = bytes.clone();
        for (place, by) in [(105, -50), (109, 50)] {
            let was = i32::from_be_bytes(moved[place..place + 4].try_into().unwrap());
            moved[place..place + 4].copy_from_slice(&(was + by).to_be_bytes());
        }
        assert_eq!(apart(&read(&moved).unwrap()), apart(&plain));
    }

    #[test]
    fn a_thread_block_names_its_color() {
        let (written, _) = round_trip(Format::Vp3);
        let bytes = write(&written);
        let hex = written.colors[0].to_hex();
        assert_eq!(hex, "#ed171f");
        let at = bytes.windows(7).position(|w| w == hex.as_bytes()).unwrap();
        // Before the name: the name's length, and an empty text; before those, the thread.
        assert_eq!(&bytes[at - 4..at], &[0, 0, 0, 7]);
        assert_eq!(&bytes[at - 14..at - 4], &[1, 0, 0xED, 0x17, 0x1F, 0, 0, 0, 5, 0x28]);
    }
}
