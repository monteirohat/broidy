//! Brother PEN: what a Skitch (PP1) is sent over Bluetooth.
//!
//! No header: four bytes a stitch, two little-endian 16-bit numbers.
//! Each is a coordinate (where the needle goes, in tenths of a
//! millimetre from the middle of the hoop, x then y) in its upper 13
//! bits and flags in its lower 3. On y: 1 for a move without sewing, 2
//! with it for the thread to be cut first. On x: 3 on the last stitch of
//! a thread, 5 on the last stitch of all (or on a move, where the design
//! ends with one). No other marks are a PEN's: a file with them isn't
//! one.
//!
//! A file without the last mark is cut short: read up to its last whole
//! record.
//!
//! The layout was worked out by Respira
//! (<https://github.com/jhbruhn/respira>, Apache-2.0, Copyright
//! Jan-Henrik Bruhn), whose PEN encoder is where it's learned from.

use super::ReadError;
use super::stream::{Command, Op, STAND_INS, Stream};

const FEED: u16 = 0x01;
const CUT: u16 = 0x02;
const COLOR_END: u16 = 0x03;
const DATA_END: u16 = 0x05;
/// As far as a coordinate goes either way: 13 bits, signed.
const REACH: i32 = 4095;
/// The machine doesn't cut the thread for a move shorter than this
/// (5 mm): it's carried across, to be snipped by hand.
const SHORTEST_CUT: f64 = 50.0;

fn record(out: &mut Vec<u8>, x: i32, y: i32, on_x: u16, on_y: u16) {
    let pack = |v: i32, flags: u16| (((v.clamp(-REACH, REACH) << 3) as u16) & 0xFFF8) | flags;
    out.extend(pack(x, on_x).to_le_bytes());
    out.extend(pack(y, on_y).to_le_bytes());
}

pub fn write(stream: &Stream) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(stream.commands.len() * 4);
    // Where the last stitch's record starts, for marking it an end.
    let mut last_stitch: Option<usize> = None;
    let mark = |out: &mut Vec<u8>, at: Option<usize>, flag: u16| {
        if let Some(at) = at {
            let x = u16::from_le_bytes([out[at], out[at + 1]]);
            out[at..at + 2].copy_from_slice(&((x & 0xFFF8) | flag).to_le_bytes());
        }
    };
    let mut at = (0i32, 0i32);
    // A move not yet written: where to, and whether the thread was cut.
    let mut moving: Option<(i32, i32)> = None;
    let mut cut = false;
    for c in &stream.commands {
        match c.op {
            Op::Jump => moving = Some((c.x, c.y)),
            Op::Trim => cut = true,
            Op::Stitch => {
                // (A move said in several steps is one here: every
                // record says where, not how far.)
                if let Some((x, y)) = moving.take() {
                    let far = (((x - at.0) as f64).powi(2) + ((y - at.1) as f64).powi(2)).sqrt();
                    let flags = if cut && far > SHORTEST_CUT { FEED | CUT } else { FEED };
                    record(&mut out, x, y, 0, flags);
                }
                cut = false;
                last_stitch = Some(out.len());
                record(&mut out, c.x, c.y, 0, 0);
                at = (c.x, c.y);
            }
            Op::ColorChange => mark(&mut out, last_stitch, COLOR_END),
            Op::End => {
                mark(&mut out, last_stitch, DATA_END);
                break;
            }
        }
    }
    out
}

pub fn read(bytes: &[u8]) -> Result<Stream, ReadError> {
    let mut commands: Vec<Command> = Vec::new();
    let mut changes = 0;
    let (mut x, mut y) = (0, 0);
    let mut ended = false;
    // (Whole records: part of one after the last is left out.)
    for r in bytes.as_chunks::<4>().0 {
        let (xe, ye) = (u16::from_le_bytes([r[0], r[1]]), u16::from_le_bytes([r[2], r[3]]));
        // Marked as only a PEN's records are: on x, a thread's end or
        // the design's, or nothing; on y, a move, a cut, or nothing.
        if !matches!(xe & 0x07, 0 | COLOR_END | DATA_END) || ye & 0x04 != 0 {
            return Err(ReadError::Malformed("a stitch marked as nothing a PEN has"));
        }
        (x, y) = (((xe as i16) >> 3) as i32, ((ye as i16) >> 3) as i32);
        if ye & FEED != 0 {
            if ye & CUT != 0 {
                commands.push(Command { op: Op::Trim, x, y });
            }
            commands.push(Command { op: Op::Jump, x, y });
            // (The design's end is marked on its last record, which
            // Respira's encoder has a move where the design ends with
            // one.)
            if xe & 0x07 == DATA_END {
                ended = true;
                break;
            }
            continue;
        }
        commands.push(Command { op: Op::Stitch, x, y });
        match xe & 0x07 {
            COLOR_END => {
                commands.push(Command { op: Op::Trim, x, y });
                commands.push(Command {
                    op: Op::ColorChange,
                    x,
                    y,
                });
                changes += 1;
            }
            DATA_END => {
                ended = true;
                break;
            }
            _ => {}
        }
    }
    if ended && !commands.iter().any(|c| c.op == Op::Stitch) {
        return Err(ReadError::Malformed("an end with nothing sewn before it"));
    }
    // Without its end, it's cut short: but for an empty file, which is
    // an empty design.
    let cut_short = !ended && !bytes.is_empty();
    if ended {
        commands.push(Command { op: Op::Trim, x, y });
        commands.push(Command { op: Op::End, x, y });
    }
    // (A PEN doesn't say what its threads are.)
    let colors = if commands.is_empty() {
        Vec::new()
    } else {
        (0..=changes).map(|i| STAND_INS[i % STAND_INS.len()]).collect()
    };
    Ok(Stream {
        name: String::new(),
        commands,
        colors,
        cut_short,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::Format;
    use crate::formats::testing::round_trip;

    fn c(op: Op, x: i32, y: i32) -> Command {
        Command { op, x, y }
    }

    #[test]
    fn the_sample_survives() {
        let (written, read) = round_trip(Format::Pen);
        assert_eq!(written.count(Op::ColorChange), read.count(Op::ColorChange));
        assert_eq!(written.count(Op::Stitch), read.count(Op::Stitch));
    }

    #[test]
    fn the_bits_are_where_the_format_puts_them() {
        let stream = Stream {
            name: String::new(),
            commands: vec![
                c(Op::Jump, 10, -20),
                c(Op::Stitch, 10, -20),
                c(Op::Stitch, 30, -20),
                c(Op::Trim, 30, -20),
                // A far move in two steps, the thread cut: one record.
                c(Op::Jump, 130, -20),
                c(Op::Jump, 230, -20),
                c(Op::Stitch, 230, -20),
                c(Op::Stitch, 250, -20),
                c(Op::Trim, 250, -20),
                c(Op::ColorChange, 250, -20),
                // A near one: carried, not cut.
                c(Op::Jump, 260, -20),
                c(Op::Stitch, 260, -20),
                c(Op::Stitch, 280, 0),
                c(Op::Trim, 280, 0),
                c(Op::End, 280, 0),
            ],
            colors: vec![crate::model::Color::BLACK; 2],
            cut_short: false,
        };
        let bytes = write(&stream);
        let records: Vec<(u16, u16)> = bytes
            .chunks(4)
            .map(|r| (u16::from_le_bytes([r[0], r[1]]), u16::from_le_bytes([r[2], r[3]])))
            .collect();
        let y = ((-20i32 << 3) as u16) & 0xFFF8;
        assert_eq!(
            records,
            vec![
                (10 << 3, y | 1),
                (10 << 3, y),
                (30 << 3, y),
                (230 << 3, y | 3),
                (230 << 3, y),
                (250 << 3 | 3, y),
                (260 << 3, y | 1),
                (260 << 3, y),
                (280 << 3 | 5, 0),
            ]
        );
        // And back: the same stitches, a cut where one was sewn.
        let back = read(&bytes).unwrap();
        assert_eq!(back.count(Op::Stitch), 6);
        assert_eq!(back.count(Op::ColorChange), 1);
        assert_eq!(back.count(Op::Trim), 3);
        assert_eq!(back.colors.len(), 2);
    }

    #[test]
    fn what_isnt_a_pen_is_refused() {
        use crate::formats::{Format, read_stream};
        assert_eq!(read_stream(&[1, 2, 3], Format::Pen), Err(ReadError::Truncated));
        assert!(matches!(read(&[0x07, 0, 0, 0]), Err(ReadError::Malformed(_))));
        assert!(read(&[]).unwrap().commands.is_empty());
        // A record no PEN has: a move marked as a stitch is, or a mark
        // on y that isn't a move's or a cut's.
        let record = |x: u16, y: u16| [x.to_le_bytes(), y.to_le_bytes()].concat();
        let ended = record(20 << 3 | DATA_END, 0);
        for odd in [
            record(10 << 3 | 1, FEED),
            record(10 << 3, 0x04),
            record(10 << 3, FEED | 0x04),
        ] {
            let file = [record(0, 0), odd, ended.clone()].concat();
            assert!(matches!(read(&file), Err(ReadError::Malformed(_))), "{file:02X?}");
        }
        // An end with nothing sewn before it, marked on a move.
        let moved = record(10 << 3, 10 << 3 | FEED);
        let move_ended = |x: u16| record(x << 3 | DATA_END, 10 << 3 | FEED);
        for file in [move_ended(10), [moved, move_ended(30)].concat()] {
            assert!(matches!(read(&file), Err(ReadError::Malformed(_))), "{file:02X?}");
        }
    }

    #[test]
    fn the_end_marked_on_a_move_ends_it() {
        // (As Respira marks it where the design's last record is a move.)
        let record = |x: u16, y: u16| [x.to_le_bytes(), y.to_le_bytes()].concat();
        let file = [
            record(0, 0),
            record(10 << 3, 0),
            record(30 << 3 | DATA_END, 10 << 3 | FEED),
        ]
        .concat();
        let read = read(&file).unwrap();
        assert!(!read.cut_short);
        assert_eq!(read.count(Op::Stitch), 2);
        assert_eq!(read.commands.last().map(|c| c.op), Some(Op::End));
    }

    #[test]
    fn one_cut_short_opens_with_every_whole_record_before_the_cut_and_says_so() {
        use crate::formats::testing::points;
        use crate::formats::{Format, read_stream};
        let bytes = write(&round_trip(Format::Pen).0);
        let whole = read(&bytes).unwrap();
        assert!(!whole.cut_short);
        let records = bytes.len() / 4;
        // The needle points of the records before record `k` (those that
        // aren't moves), and the changes of thread (marked on a stitch).
        let stitches: Vec<usize> = (0..records).filter(|r| bytes[4 * r + 2] & 0x01 == 0).collect();
        let changes_on = |r: usize| u16::from(bytes[4 * r] & 0x07) == COLOR_END;
        let sewn = |k: usize| stitches.iter().take_while(move |&&r| r < k);
        let changed = |k: usize| sewn(k).filter(|&&r| changes_on(r)).count();
        let change = *stitches.iter().find(|&&r| changes_on(r)).unwrap();
        for k in [records / 3, change, change + 1, records - 1] {
            // Between two records, and in the middle of one: the one cut
            // is left out, and every one before it is there.
            for cut in 4 * k..4 * k + 4 {
                let got = read(&bytes[..cut]).unwrap();
                assert!(got.cut_short, "cut at {cut}");
                assert_eq!(points(&got), points(&whole)[..sewn(k).count()], "cut at {cut}");
                let changes = changed(k);
                assert_eq!(got.count(Op::ColorChange), changes, "cut at {cut}");
                assert_eq!(got.colors.len(), changes + 1, "cut at {cut}");
            }
        }
        // Cut before anything's sewn: refused.
        for cut in [1, 3, 4, 7] {
            assert_eq!(
                read_stream(&bytes[..cut], Format::Pen).err(),
                Some(ReadError::Truncated),
                "cut at {cut}"
            );
        }
    }
}
