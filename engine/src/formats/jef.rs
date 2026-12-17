//! Janome JEF.
//!
//! A header of little-endian numbers (where the stitches start, how many
//! threads, which hoop, how far the design reaches), the threads as
//! places in Janome's chart, then two bytes a stitch: signed moves, y
//! up. 0x80 starts the other commands. There's no cut command: as in
//! DST, three jumps in a row are a cut.
//!
//! The stitches end with 0x80 0x10: a file without it is cut short,
//! read up to its last whole record. One cut in its header or its list
//! of threads is refused.

use super::palettes::{JEF_THREADS, places};
use super::stream::{Command, Op, Stream, moved};
use super::{Bytes, ReadError};

/// Where the threads are listed.
const THREADS_AT: usize = 0x74;
/// This many jumps in a row are a cut.
const JUMPS_FOR_TRIM: usize = 3;
/// When the file says it was made. A fixed moment, so the same design
/// always gives the same bytes.
const WRITTEN: &[u8; 14] = b"20260101000000";

/// The hoop a design of this size (tenths of a millimetre) goes in, as
/// the file numbers them.
fn hoop_code(width: i32, height: i32) -> i32 {
    if width < 500 && height < 500 {
        1 // 50 × 50
    } else if width < 1260 && height < 1100 {
        3 // 126 × 110
    } else if width < 1400 && height < 2000 {
        2 // 140 × 200
    } else if width < 2000 && height < 2000 {
        4 // 200 × 200
    } else {
        0 // 110 × 110, the machine's own
    }
}

pub fn write(stream: &Stream) -> Vec<u8> {
    // The stitches first: the header counts them.
    let mut body: Vec<u8> = Vec::new();
    let mut points = 1;
    let commands: Vec<_> = stream.moves().collect();
    for (i, &(c, dx, dy)) in commands.iter().enumerate() {
        let (bx, by) = (dx as i8 as u8, (-dy) as i8 as u8);
        match c.op {
            Op::Stitch => {
                body.extend([bx, by]);
                points += 1;
            }
            Op::Jump => {
                body.extend([0x80, 0x02, bx, by]);
                points += 2;
            }
            Op::ColorChange => {
                body.extend([0x80, 0x01, 0, 0]);
                points += 2;
            }
            Op::Trim => {
                // A cut is three jumps in a row. The jumps that follow
                // count toward them; jumps on the spot make up the rest.
                // (Before a change of thread or the end, the machine
                // cuts anyway.)
                let following = commands[i + 1..].iter().take_while(|m| m.0.op == Op::Jump).count();
                if following > 0 {
                    for _ in following..JUMPS_FOR_TRIM {
                        body.extend([0x80, 0x02, 0, 0]);
                        points += 2;
                    }
                }
            }
            Op::End => {}
        }
    }
    body.extend([0x80, 0x10]);

    let threads = places(&JEF_THREADS, &stream.colors);
    // A file always names at least one thread.
    let threads = if threads.is_empty() { vec![0] } else { threads };
    let n = threads.len();
    let (x0, y0, x1, y1) = stream.bounds();
    let (width, height) = (x1 - x0, y1 - y0);
    let (half_w, half_h) = ((width + 1) / 2, (height + 1) / 2);

    let mut out: Vec<u8> = Vec::new();
    let int = |out: &mut Vec<u8>, v: i32| out.extend(v.to_le_bytes());
    int(&mut out, (THREADS_AT + 8 * n) as i32);
    int(&mut out, 0x14);
    out.extend(WRITTEN);
    out.extend([0, 0]);
    int(&mut out, n as i32);
    int(&mut out, points);
    int(&mut out, hoop_code(width, height));
    // How far the design reaches from its middle: left, up, right, down.
    for v in [half_w, half_h, half_w, half_h] {
        int(&mut out, v);
    }
    // How far that leaves it from the edge of each hoop the machine
    // knows (half sizes; the last twice over), or −1 where it doesn't fit.
    for (hoop_w, hoop_h) in [(550, 550), (250, 250), (700, 1000), (700, 1000)] {
        let (x, y) = (hoop_w - half_w, hoop_h - half_h);
        let fits = x >= 0 && y >= 0;
        for v in [x, y, x, y] {
            int(&mut out, if fits { v } else { -1 });
        }
    }
    debug_assert_eq!(out.len(), THREADS_AT);
    for &place in &threads {
        int(&mut out, place as i32 + 1);
    }
    for _ in 0..n {
        int(&mut out, 0x0D);
    }
    out.extend(body);
    out
}

pub fn read(bytes: &[u8]) -> Result<Stream, ReadError> {
    let mut r = Bytes::new(bytes);
    let start = r.i32_le()?;
    if r.i32_le()? != 0x14 {
        return Err(ReadError::NotThisFormat);
    }
    r.seek(0x18)?;
    let n = r.i32_le()?;
    if start < THREADS_AT as i32 || !(0..=4096).contains(&n) {
        return Err(ReadError::Malformed("the header's counts"));
    }
    r.seek(THREADS_AT)?;
    let mut colors = Vec::with_capacity(n as usize);
    for _ in 0..n {
        let place = r.i32_le()?.unsigned_abs() as usize % (JEF_THREADS.len() + 1);
        // 0 isn't a thread of the chart: shown as the chart's first.
        colors.push(JEF_THREADS[place.saturating_sub(1)].1);
    }
    r.seek(start as usize)?;
    let mut commands: Vec<Command> = Vec::new();
    let (mut x, mut y) = (0i32, 0i32);
    let mut jumps = 0;
    let mut ended = false;
    // (Whole records: one the file stops in the middle of is left out.)
    while r.left() >= 2 {
        let (a, b) = (r.u8()?, r.u8()?);
        if a != 0x80 {
            x = moved(x, a as i8 as i32)?;
            y = moved(y, -(b as i8 as i32))?;
            commands.push(Command { op: Op::Stitch, x, y });
            jumps = 0;
            continue;
        }
        if b == 0x10 {
            commands.push(Command { op: Op::End, x, y });
            ended = true;
            break;
        }
        if r.left() < 2 {
            break;
        }
        let (dx, dy) = (r.i8()? as i32, r.i8()? as i32);
        x = moved(x, dx)?;
        y = moved(y, -dy)?;
        match b {
            0x01 => {
                commands.push(Command {
                    op: Op::ColorChange,
                    x,
                    y,
                });
                jumps = 0;
            }
            0x02 | 0x04 => {
                jumps += 1;
                if jumps == JUMPS_FOR_TRIM {
                    commands.push(Command { op: Op::Trim, x, y });
                }
                commands.push(Command { op: Op::Jump, x, y });
            }
            _ => return Err(ReadError::Malformed("a command JEF doesn't have")),
        }
    }
    Ok(Stream {
        name: String::new(),
        commands,
        colors,
        cut_short: !ended,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::Format;
    use crate::formats::testing::round_trip;
    use crate::model::Color;

    #[test]
    fn the_header_says_where_everything_is() {
        let (written, read) = round_trip(Format::Jef);
        let bytes = write(&written);
        let int = |at: usize| i32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        // Four threads: red, blue, blue again after the stop, black.
        assert_eq!(int(0x18), 4);
        assert_eq!(int(0), 0x74 + 8 * 4);
        assert_eq!(&bytes[8..22], b"20260101000000");
        // The sample is 65 mm by about 42: the 126 × 110 hoop.
        assert_eq!(int(0x20), 3);
        assert_eq!(&bytes[bytes.len() - 2..], &[0x80, 0x10]);
        // Chart places: the nearest Janome has to the sample's red (burnt orange, its 33rd)
        // and blue (its 61st), and black, its 1st. Then a 0x0D for each.
        assert_eq!((int(0x74), int(0x78), int(0x7C), int(0x80)), (33, 61, 61, 1));
        assert_eq!((int(0x84), int(0x90)), (0x0D, 0x0D));
        assert_eq!(
            read.colors,
            vec![JEF_THREADS[32].1, JEF_THREADS[60].1, JEF_THREADS[60].1, Color::BLACK]
        );
    }

    #[test]
    fn a_cut_is_three_jumps_in_a_row() {
        let cmd = |op, x, y| Command { op, x, y };
        // A cut then a short move: one jump of the move, two on the spot before it.
        let stream = Stream {
            name: String::new(),
            commands: vec![
                cmd(Op::Stitch, 5, 0),
                cmd(Op::Trim, 5, 0),
                cmd(Op::Jump, 25, 0),
                cmd(Op::Stitch, 25, 0),
                cmd(Op::End, 25, 0),
            ],
            colors: vec![Color::BLACK],
            cut_short: false,
        };
        let bytes = write(&stream);
        let body = &bytes[0x74 + 8..];
        assert_eq!(
            body,
            &[5, 0, 0x80, 2, 0, 0, 0x80, 2, 0, 0, 0x80, 2, 20, 0, 0, 0, 0x80, 0x10]
        );
        let back = read(&bytes).unwrap();
        assert_eq!(back.count(Op::Trim), 1);
        assert_eq!(back.commands.last().map(|c| (c.op, c.x, c.y)), Some((Op::End, 25, 0)));
    }

    #[test]
    fn one_cut_short_opens_with_every_whole_record_before_the_cut_and_says_so() {
        let bytes = write(&round_trip(Format::Jef).0);
        let whole = read(&bytes).unwrap();
        assert!(!whole.cut_short);
        let start = i32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
        // Where each record starts, two bytes a stitch and four any other,
        // up to the end's.
        let (mut starts, mut at) = (Vec::new(), start);
        while bytes[at..at + 2] != [0x80, 0x10] {
            starts.push(at);
            at += if bytes[at] == 0x80 { 4 } else { 2 };
        }
        starts.push(at);
        // What a file that stopped at a record should read as: the same
        // records, without the end the file would have had.
        let ended = |at: usize| {
            let mut file = bytes[..at].to_vec();
            file.extend([0x80, 0x10]);
            let mut ended = read(&file).unwrap();
            assert_eq!(ended.commands.pop().map(|c| c.op), Some(Op::End));
            ended
        };
        let half = &starts[starts.len() / 2..];
        let stitch = *half.iter().find(|&&at| bytes[at] != 0x80).unwrap();
        let jump = *half.iter().find(|&&at| bytes[at..at + 2] == [0x80, 0x02]).unwrap();
        let change = *starts.iter().find(|&&at| bytes[at..at + 2] == [0x80, 0x01]).unwrap();
        let end = *starts.last().unwrap();
        for at in [stitch, jump, change, end] {
            let ended = ended(at);
            let long = if bytes[at] == 0x80 && at != end { 4 } else { 2 };
            for cut in at..at + long {
                let read = read(&bytes[..cut]).unwrap();
                assert!(read.cut_short, "cut at {cut}");
                assert_eq!(read.commands, ended.commands, "cut at {cut}");
                assert_eq!(read.colors, whole.colors, "cut at {cut}");
            }
        }
        // A change of thread cut is none.
        assert_eq!(read(&bytes[..change + 2]).unwrap().count(Op::ColorChange), 0);
        // Cut before its end: every stitch, and it's said.
        let read_all = read(&bytes[..end]).unwrap();
        assert_eq!(read_all.count(Op::Stitch), whole.count(Op::Stitch));
        // Cut in its header or its list of threads, or before anything's
        // sewn: refused.
        for cut in [3, 8, 0x18, THREADS_AT, start - 1, start, start + 2] {
            let read = crate::formats::read_stream(&bytes[..cut], Format::Jef);
            assert_eq!(read.err(), Some(ReadError::Truncated), "cut at {cut}");
        }
    }

    #[test]
    fn hoops_by_size() {
        assert_eq!(hoop_code(400, 400), 1);
        assert_eq!(hoop_code(1000, 1000), 3);
        assert_eq!(hoop_code(1300, 1900), 2);
        assert_eq!(hoop_code(1900, 1900), 4);
        assert_eq!(hoop_code(2500, 2500), 0);
    }
}
