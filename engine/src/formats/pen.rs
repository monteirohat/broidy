//! Brother PEN: what a Skitch (PP1) is sent over Bluetooth.
//!
//! No header: four bytes a stitch, two little-endian 16-bit numbers.
//! Each is a coordinate (where the needle goes, in tenths of a
//! millimetre from the middle of the hoop, x then y) in its upper 13
//! bits and flags in its lower 3. On y: 1 for a move without sewing, 2
//! with it for the thread to be cut first. On x: 3 on the last stitch of
//! a thread, 5 on the last stitch of all.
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
    if !bytes.len().is_multiple_of(4) {
        return Err(ReadError::Truncated);
    }
    let mut commands: Vec<Command> = Vec::new();
    let mut changes = 0;
    let (mut x, mut y) = (0, 0);
    let mut ended = false;
    for r in bytes.as_chunks::<4>().0 {
        let (xe, ye) = (u16::from_le_bytes([r[0], r[1]]), u16::from_le_bytes([r[2], r[3]]));
        (x, y) = (((xe as i16) >> 3) as i32, ((ye as i16) >> 3) as i32);
        if ye & FEED != 0 {
            if ye & CUT != 0 {
                commands.push(Command { op: Op::Trim, x, y });
            }
            commands.push(Command { op: Op::Jump, x, y });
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
            0 => {}
            _ => return Err(ReadError::Malformed("a stitch marked as nothing a PEN has")),
        }
    }
    if !commands.is_empty() {
        commands.push(Command { op: Op::Trim, x, y });
        commands.push(Command { op: Op::End, x, y });
    } else if ended {
        return Err(ReadError::Malformed("an end with nothing before it"));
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
        assert_eq!(read(&[1, 2, 3]), Err(ReadError::Truncated));
        assert!(matches!(read(&[0x07, 0, 0, 0]), Err(ReadError::Malformed(_))));
        assert!(read(&[]).unwrap().commands.is_empty());
    }
}
