//! Brother PEC: the part of a PES file a machine sews from, and a file
//! format of its own.
//!
//! A 512-byte header (the name, the threads as places in Brother's
//! chart), a short block of sizes, the stitches, then small pictures of
//! the design for the machine's screen. A move is one byte when it's
//! short and two when it's long or isn't sewn; y is down.
//!
//! The stitches end with 0xFF: a file without it is cut short, read up
//! to its last whole record (a change of thread cut is none). One cut
//! after it, in the pictures, has every stitch and is read as whole.
//! One cut in its header is refused.

use super::palettes::{PEC_SEWN, PEC_THREADS, places};
use super::stream::{Command, Op, Stream, moved};
use super::{Bytes, ReadError, plain_name};
use crate::model::Color;

const MAGIC: &[u8; 8] = b"#PEC0001";
/// The pictures: 48 dots by 38, a bit a dot.
const ICON_W: usize = 48;
const ICON_H: usize = 38;
const ICON_BYTES: usize = ICON_W / 8 * ICON_H;
/// From the start of the block to its stitches.
const STITCHES_AT: usize = 532;

/// A standalone `.pec` file.
pub fn write_file(stream: &Stream) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend(write_block(stream));
    out
}

pub fn read_file(bytes: &[u8]) -> Result<Stream, ReadError> {
    if !bytes.starts_with(b"#PEC") {
        return Err(ReadError::NotThisFormat);
    }
    read_block(bytes.get(8..).ok_or(ReadError::Truncated)?, &[])
}

/// One value of a move. `long`: said in two bytes whatever its size,
/// with `flag` (a jump's, or a cut's).
fn value(out: &mut Vec<u8>, v: i32, long: bool, flag: u8) {
    if !long && (-64..63).contains(&v) {
        out.push((v & 0x7F) as u8);
    } else {
        let word = 0x8000 | ((flag as u16) << 8) | (v & 0x0FFF) as u16;
        out.extend(word.to_be_bytes());
    }
}

const JUMP: u8 = 0x10;
const TRIM: u8 = 0x20;

fn stitches(stream: &Stream) -> Vec<u8> {
    let mut out = Vec::new();
    // A cut has no bytes of its own: the move after it carries it.
    let mut cut = false;
    // Color changes are numbered 2, 1, 2, 1…
    let mut change = 2u8;
    for (c, dx, dy) in stream.moves() {
        match c.op {
            Op::Stitch => {
                value(&mut out, dx, false, 0);
                value(&mut out, dy, false, 0);
                cut = false;
            }
            Op::Jump => {
                let flag = if cut { TRIM } else { JUMP };
                value(&mut out, dx, true, flag);
                value(&mut out, dy, true, flag);
            }
            Op::Trim => cut = true,
            Op::ColorChange => {
                out.extend([0xFE, 0xB0, change]);
                change = 3 - change;
                cut = false;
            }
            Op::End => {}
        }
    }
    if !stream.commands.is_empty() {
        out.push(0xFF);
    }
    out
}

/// The design drawn small: a frame, and a dot at each needle point that
/// `shown` picks.
fn icon(stream: &Stream, shown: impl Fn(usize) -> bool) -> [u8; ICON_BYTES] {
    let mut bits = [0u8; ICON_BYTES];
    let mut dot = |x: usize, y: usize| bits[y * (ICON_W / 8) + x / 8] |= 1 << (x % 8);
    // A frame one dot in from the edge, its corners left off.
    for x in 2..ICON_W - 2 {
        dot(x, 1);
        dot(x, ICON_H - 2);
    }
    for y in 2..ICON_H - 2 {
        dot(1, y);
        dot(ICON_W - 2, y);
    }
    let (x0, y0, x1, y1) = stream.stitch_bounds();
    let (w, h) = ((x1 - x0).max(1) as f64, (y1 - y0).max(1) as f64);
    // The whole design fitted inside the frame, with a margin.
    const MARGIN: f64 = 5.0;
    let scale = ((ICON_W as f64 - 2.0 * MARGIN) / w).min((ICON_H as f64 - 2.0 * MARGIN) / h);
    let (cx, cy) = ((x0 + x1) as f64 / 2.0, (y0 + y1) as f64 / 2.0);
    let mut block = 0;
    for c in &stream.commands {
        match c.op {
            Op::ColorChange => block += 1,
            Op::Stitch if shown(block) => {
                let px = ((c.x as f64 - cx) * scale + ICON_W as f64 / 2.0).floor();
                let py = ((c.y as f64 - cy) * scale + ICON_H as f64 / 2.0).floor();
                if px >= 0.0 && py >= 0.0 && (px as usize) < ICON_W && (py as usize) < ICON_H {
                    dot(px as usize, py as usize);
                }
            }
            _ => {}
        }
    }
    bits
}

/// The PEC block, as it sits inside a PES file or after a `.pec`'s magic.
pub fn write_block(stream: &Stream) -> Vec<u8> {
    let threads = places(&PEC_THREADS[..PEC_SEWN], &stream.colors);
    let mut out: Vec<u8> = Vec::new();
    out.extend(format!("LA:{:<16}\r", plain_name(&stream.name, 8)).bytes());
    out.extend([0x20; 12]);
    out.extend([0xFF, 0x00, (ICON_W / 8) as u8, ICON_H as u8]);
    out.extend([0x20; 12]);
    // The count of threads less one, then each thread's place. (No more
    // than 256 are given it: see [`super::write_stream`].)
    out.push(threads.len().saturating_sub(1).min(255) as u8);
    out.extend(threads.iter().take(256).map(|&p| p as u8 + 1));
    if threads.is_empty() {
        out.push(0x20);
    }
    out.resize(512, 0x20);

    let body = stitches(stream);
    let (x0, y0, x1, y1) = stream.stitch_bounds();
    out.extend([0x00, 0x00]);
    // How far it is from here to the pictures.
    let to_icons = (STITCHES_AT - 512 + body.len()) as u32;
    out.extend(&to_icons.to_le_bytes()[..3]);
    out.extend([0x31, 0xFF, 0xF0]);
    out.extend(((x1 - x0) as i16).to_le_bytes());
    out.extend(((y1 - y0) as i16).to_le_bytes());
    out.extend(0x01E0u16.to_le_bytes());
    out.extend(0x01B0u16.to_le_bytes());
    // Where the design's top left corner is from its start. Machines
    // place the design by this: without it they take the first move for
    // it and sew the design off to one side.
    out.extend((0x9000 | ((-x0) & 0x0FFF) as u16).to_be_bytes());
    out.extend((0x9000 | ((-y0) & 0x0FFF) as u16).to_be_bytes());
    debug_assert_eq!(out.len(), STITCHES_AT);
    out.extend(body);

    // The whole design, then each thread's part of it.
    out.extend(icon(stream, |_| true));
    for k in 0..stream.colors.len() {
        out.extend(icon(stream, |block| block == k));
    }
    out
}

/// One value of a move, read: the value, and its flags if it was long.
fn read_value(r: &mut Bytes) -> Result<(i32, u8), ReadError> {
    let a = r.u8()?;
    if a & 0x80 == 0 {
        return Ok((if a > 63 { a as i32 - 128 } else { a as i32 }, 0));
    }
    let b = r.u8()?;
    let v = (((a & 0x0F) as i32) << 8) | b as i32;
    Ok((if v & 0x800 != 0 { v - 0x1000 } else { v }, a & 0x70))
}

/// Which of the threads a PES file lists (so many, `listed`, in the
/// colors the design was made in) each color block is, from its place
/// in Brother's chart: None, where it's the chart's. A list as long as
/// the blocks gives each block its thread in turn. A shorter one names
/// each thread once, so each place in the chart takes the next listed
/// thread the first time it comes, and the places past the list keep
/// the chart's.
fn listed_for(places: &[usize], listed: usize) -> Vec<Option<usize>> {
    if listed >= places.len() {
        return (0..places.len()).map(Some).collect();
    }
    let mut given: Vec<(usize, Option<usize>)> = Vec::new();
    let mut next = 0..listed;
    places
        .iter()
        .map(|&place| {
            if let Some(&(_, k)) = given.iter().find(|(p, _)| *p == place) {
                return k;
            }
            let k = next.next();
            given.push((place, k));
            k
        })
        .collect()
}

/// A PEC block's design. `listed`: the threads the PES file it's in
/// lists, if any.
pub fn read_block(bytes: &[u8], listed: &[Color]) -> Result<Stream, ReadError> {
    read_block_listed(bytes, listed).map(|(stream, _)| stream)
}

/// A PEC block's design ([`read_block`]), with which of `listed` each of
/// its threads is (counting changes of thread, from 0): None, of one in
/// the color of Brother's chart.
pub fn read_block_listed(bytes: &[u8], listed: &[Color]) -> Result<(Stream, Vec<Option<usize>>), ReadError> {
    let mut r = Bytes::new(bytes);
    if r.take(3)? != b"LA:" {
        return Err(ReadError::NotThisFormat);
    }
    let name = String::from_utf8_lossy(r.take(16)?).trim().to_string();
    r.seek(48)?;
    let count = r.u8()? as usize + 1;
    let places = (0..count)
        .map(|_| Ok(r.u8()? as usize % (PEC_THREADS.len() + 1)))
        .collect::<Result<Vec<_>, ReadError>>()?;
    let mut which = listed_for(&places, listed.len());
    let mut colors: Vec<Color> = (which.iter().zip(&places))
        .map(|(k, &place)| match k {
            Some(k) => listed[*k],
            None => PEC_THREADS[place.saturating_sub(1)].1,
        })
        .collect();
    // The corner words read as a move without sewing, and that's what
    // they are: from the design's corner to where it starts. Positions
    // here are counted from the start, so they're passed over. (A file
    // without them goes straight into its stitches.)
    r.seek(STITCHES_AT - 4)?;
    let corner = r.take(4)?;
    if !(corner[0] & 0xF0 == 0x90 && corner[2] & 0xF0 == 0x90) {
        r.seek(STITCHES_AT - 4)?;
    }
    let mut commands: Vec<Command> = Vec::new();
    let (mut x, mut y) = (0i32, 0i32);
    let mut ended = false;
    // In the middle of a move without sewing: a long one comes in
    // several parts, each flagged, and is one cut all the same.
    let mut moving = false;
    while r.left() > 0 {
        let first = bytes[r.at];
        if first == 0xFF {
            commands.push(Command { op: Op::End, x, y });
            ended = true;
            break;
        }
        // (A record the file stops in the middle of is left out.)
        if first == 0xFE && bytes.get(r.at + 1) == Some(&0xB0) {
            if r.skip(3).is_err() {
                break;
            }
            commands.push(Command {
                op: Op::ColorChange,
                x,
                y,
            });
            moving = false;
            continue;
        }
        let Ok(((dx, fx), (dy, fy))) = read_value(&mut r).and_then(|x| Ok((x, read_value(&mut r)?))) else {
            break;
        };
        x = moved(x, dx)?;
        y = moved(y, dy)?;
        let flags = fx | fy;
        if flags & (TRIM | JUMP) != 0 {
            if flags & TRIM != 0 && !moving {
                commands.push(Command {
                    op: Op::Trim,
                    x: x - dx,
                    y: y - dy,
                });
            }
            commands.push(Command { op: Op::Jump, x, y });
            moving = true;
        } else {
            commands.push(Command { op: Op::Stitch, x, y });
            moving = false;
        }
    }
    if commands.is_empty() && !ended {
        // An empty design: its header names no thread.
        colors.clear();
        which.clear();
    }
    // The header counts threads, the stitches change them: where the two
    // disagree, the stitches are what's sewn.
    let threads = commands.iter().filter(|c| c.op == Op::ColorChange).count() + 1;
    colors.truncate(threads);
    which.truncate(threads);
    let stream = Stream {
        name,
        commands,
        colors,
        cut_short: !ended,
    };
    Ok((stream, which))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::Format;
    use crate::formats::testing::round_trip;

    #[test]
    fn short_moves_take_a_byte_and_long_ones_two() {
        let mut out = Vec::new();
        value(&mut out, 5, false, 0);
        value(&mut out, -3, false, 0);
        value(&mut out, 62, false, 0);
        value(&mut out, -64, false, 0);
        assert_eq!(out, vec![5, 0x7D, 62, 0x40]);
        let mut out = Vec::new();
        value(&mut out, 63, false, 0);
        value(&mut out, -65, false, 0);
        value(&mut out, 5, true, JUMP);
        value(&mut out, -1, true, TRIM);
        assert_eq!(out, vec![0x80, 63, 0x8F, 0xBF, 0x90, 5, 0xAF, 0xFF]);
        // And back.
        let mut r = Bytes::new(&out);
        let read: Vec<(i32, u8)> = (0..4).map(|_| read_value(&mut r).unwrap()).collect();
        assert_eq!(read, vec![(63, 0), (-65, 0), (5, JUMP), (-1, TRIM)]);
    }

    #[test]
    fn the_block_is_laid_out_as_machines_expect() {
        let (written, read) = round_trip(Format::Pec);
        let block = write_block(&written);
        assert_eq!(&block[..20], b"LA:Sample          \r");
        assert_eq!(&block[32..36], &[0xFF, 0x00, 6, 38]);
        // Four threads (one comes back after the stop): the count less one, then their places.
        assert_eq!(block[48], 3);
        assert_eq!(&block[49..53], &[5, 2, 2, 20]);
        assert!(block[53..512].iter().all(|&b| b == 0x20));
        // From 512 to the pictures, which fill the rest: one for the design and one a thread.
        let to_icons = u32::from_le_bytes([block[514], block[515], block[516], 0]) as usize;
        assert_eq!(block.len(), 512 + to_icons + 5 * ICON_BYTES);
        assert_eq!(block[512 + to_icons - 1], 0xFF);
        // The corner: the sample's top left is 30 mm left and about 15 up of its start.
        let (x0, y0, _, _) = written.stitch_bounds();
        assert_eq!(
            u16::from_be_bytes([block[528], block[529]]),
            0x9000 | ((-x0) & 0xFFF) as u16
        );
        assert_eq!(
            u16::from_be_bytes([block[530], block[531]]),
            0x9000 | ((-y0) & 0xFFF) as u16
        );
        assert_eq!(read.name, "Sample");
        assert_eq!(read.colors.len(), 4);
        assert_eq!(
            read.count(Op::Trim),
            written.count(Op::Trim) - written.count(Op::ColorChange) - 1
        );
    }

    /// Where each record of a PEC file's stitches starts, up to its end
    /// mark's: a change of thread three bytes, any other move two values
    /// of a byte or two.
    fn starts(file: &[u8]) -> Vec<usize> {
        let value = |at: usize| if file[at] & 0x80 != 0 { 2 } else { 1 };
        let (mut starts, mut at) = (Vec::new(), 8 + STITCHES_AT);
        while file[at] != 0xFF {
            starts.push(at);
            at += match file[at..at + 2] {
                [0xFE, 0xB0] => 3,
                _ => value(at) + value(at + value(at)),
            };
        }
        starts.push(at);
        starts
    }

    #[test]
    fn one_cut_short_opens_with_every_whole_record_before_the_cut_and_says_so() {
        let bytes = write_file(&round_trip(Format::Pec).0);
        let whole = read_file(&bytes).unwrap();
        assert!(!whole.cut_short);
        let starts = starts(&bytes);
        // What a file that stopped at a record should read as: the same
        // records, without the end the file would have had.
        let ended = |at: usize| {
            let mut file = bytes[..at].to_vec();
            file.push(0xFF);
            let mut ended = read_file(&file).unwrap();
            assert_eq!(ended.commands.pop().map(|c| c.op), Some(Op::End));
            ended
        };
        let half = &starts[starts.len() / 2..];
        let short = *half.iter().find(|&&at| bytes[at] & 0x80 == 0).unwrap();
        let long = *half
            .iter()
            .find(|&&at| bytes[at] & 0x80 != 0 && bytes[at] != 0xFE)
            .unwrap();
        let change = *starts.iter().find(|&&at| bytes[at..at + 2] == [0xFE, 0xB0]).unwrap();
        let end = *starts.last().unwrap();
        for (k, &at) in starts.iter().enumerate() {
            if ![short, long, change, end].contains(&at) {
                continue;
            }
            let ended = ended(at);
            let next = starts.get(k + 1).copied().unwrap_or(end + 1);
            for cut in at..next {
                let read = read_file(&bytes[..cut]).unwrap();
                assert!(read.cut_short, "cut at {cut}");
                assert_eq!(read.commands, ended.commands, "cut at {cut}");
                assert_eq!(read.name, "Sample");
            }
        }
        // A change of thread cut is none, and the threads the header
        // lists are as many as are sewn.
        let read = read_file(&bytes[..change + 2]).unwrap();
        assert_eq!((read.count(Op::ColorChange), read.colors.len()), (0, 1));
        // Cut after its end, in the pictures: every stitch is there, and
        // nothing of the design is missing.
        for cut in [end + 1, bytes.len() - 1] {
            let read = read_file(&bytes[..cut]).unwrap();
            assert!(!read.cut_short && read.commands == whole.commands, "cut at {cut}");
        }
        // Cut in its header, or before anything's sewn: refused.
        for cut in [
            4,
            8 + 3,
            8 + 30,
            8 + 49,
            8 + 300,
            8 + STITCHES_AT - 1,
            8 + STITCHES_AT,
            starts[1],
        ] {
            let read = crate::formats::read_stream(&bytes[..cut], Format::Pec);
            assert_eq!(read.err(), Some(ReadError::Truncated), "cut at {cut}");
        }
    }

    #[test]
    fn the_picture_has_a_frame_and_the_design_in_it() {
        let (written, _) = round_trip(Format::Pec);
        let all = icon(&written, |_| true);
        let lit = |bits: &[u8], x: usize, y: usize| bits[y * 6 + x / 8] & (1 << (x % 8)) != 0;
        assert!(lit(&all, 10, 1) && lit(&all, 1, 10) && !lit(&all, 1, 1) && !lit(&all, 0, 0));
        let inside = |bits: &[u8]| {
            (3..ICON_H - 3)
                .flat_map(|y| (3..ICON_W - 3).map(move |x| (x, y)))
                .filter(|&(x, y)| lit(bits, x, y))
                .count()
        };
        assert!(inside(&all) > 40);
        // One thread's picture has less in it than the whole.
        let first = icon(&written, |b| b == 0);
        assert!(inside(&first) > 10 && inside(&first) < inside(&all));
    }
}
