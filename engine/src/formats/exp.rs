//! Melco EXP.
//!
//! No header: two bytes a stitch, each a signed move (y up). The byte
//! 0x80, which no move uses, starts every other command.

use super::ReadError;
use super::stream::{Command, Op, Stream, moved};

pub fn write(stream: &Stream) -> Vec<u8> {
    let mut out = Vec::new();
    for (c, dx, dy) in stream.moves() {
        let (bx, by) = (dx as i8 as u8, (-dy) as i8 as u8);
        match c.op {
            Op::Stitch => out.extend([bx, by]),
            Op::Jump => out.extend([0x80, 0x04, bx, by]),
            Op::Trim => out.extend([0x80, 0x80, 0x07, 0x00]),
            Op::ColorChange => out.extend([0x80, 0x01, 0x00, 0x00]),
            // The file simply ends.
            Op::End => {}
        }
    }
    out
}

pub fn read(bytes: &[u8]) -> Result<Stream, ReadError> {
    let mut commands: Vec<Command> = Vec::new();
    let (mut x, mut y) = (0i32, 0i32);
    let mut i = 0;
    let step = |x: &mut i32, y: &mut i32, bx: u8, by: u8| -> Result<(), ReadError> {
        *x = moved(*x, bx as i8 as i32)?;
        *y = moved(*y, -(by as i8 as i32))?;
        Ok(())
    };
    while i + 1 < bytes.len() {
        if bytes[i] != 0x80 {
            step(&mut x, &mut y, bytes[i], bytes[i + 1])?;
            commands.push(Command { op: Op::Stitch, x, y });
            i += 2;
            continue;
        }
        if i + 3 >= bytes.len() {
            break;
        }
        let (code, bx, by) = (bytes[i + 1], bytes[i + 2], bytes[i + 3]);
        i += 4;
        match code {
            0x80 => commands.push(Command { op: Op::Trim, x, y }),
            0x01 => {
                step(&mut x, &mut y, bx, by)?;
                commands.push(Command {
                    op: Op::ColorChange,
                    x,
                    y,
                });
            }
            0x04 => {
                step(&mut x, &mut y, bx, by)?;
                commands.push(Command { op: Op::Jump, x, y });
            }
            // A stitch written the long way.
            0x02 => {
                step(&mut x, &mut y, bx, by)?;
                commands.push(Command { op: Op::Stitch, x, y });
            }
            _ => return Err(ReadError::Malformed("a command EXP doesn't have")),
        }
    }
    Ok(Stream {
        name: String::new(),
        commands,
        colors: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::Format;
    use crate::formats::testing::round_trip;

    #[test]
    fn commands_are_spelled_as_the_format_spells_them() {
        let stream = Stream {
            name: String::new(),
            commands: vec![
                Command {
                    op: Op::Jump,
                    x: 10,
                    y: -20,
                },
                Command {
                    op: Op::Stitch,
                    x: 10,
                    y: -20,
                },
                Command {
                    op: Op::Stitch,
                    x: 13,
                    y: -18,
                },
                Command {
                    op: Op::Trim,
                    x: 13,
                    y: -18,
                },
                Command {
                    op: Op::ColorChange,
                    x: 13,
                    y: -18,
                },
                Command {
                    op: Op::End,
                    x: 13,
                    y: -18,
                },
            ],
            colors: Vec::new(),
        };
        assert_eq!(
            write(&stream),
            vec![
                0x80, 0x04, 10, 20, 0, 0, 3, 0xFE, 0x80, 0x80, 0x07, 0x00, 0x80, 0x01, 0x00, 0x00
            ]
        );
    }

    #[test]
    fn what_is_written_reads_back() {
        let (written, read) = round_trip(Format::Exp);
        assert_eq!(read.count(Op::Trim), written.count(Op::Trim));
        assert_eq!(read.count(Op::ColorChange), written.count(Op::ColorChange));
    }
}
