//! Zeng Hsing's ZHS: the file the machines Zeng Hsing makes read from a
//! USB stick, sold under other makers' names (the Necchi Logica NCH01AX
//! among them). It's read here, not written.
//!
//! Fifteen bytes in, two little-endian 32-bit numbers: where the
//! stitches start, and where the threads are listed. The threads: a
//! byte, how many colors; each color in three bytes, red, green and
//! blue; then a little-endian 16-bit length and that much text, in
//! which each thread, after `&$`, is its chart, its name and its number,
//! `&#` between them, and two characters after the number that end it.
//!
//! The stitches: three bytes a record, what it is and then its move, x
//! and y (up) woven through the other two: x's bits 0, 2, 4 and 6 in the
//! first and 1, 3, 5 and 7 in the second, y's the other way round. Each
//! is a signed byte, one further from nought where it's 63 or more
//! either way, so a move reaches 128 one way and 129 the other. A record
//! is a stitch, a move without sewing, a change of thread (whose two
//! bytes aren't a move), the end, or a checksum, passed over; one of any
//! other kind carries its move on into the next. There's no cut: a move
//! ends a stretch of stitches, as a DST's do. Tenths of a millimetre.
//!
//! A file that stops before its end record is cut short, and read up to
//! its last whole record: so long as each of those is of a kind a ZHS
//! has, since nothing else tells a ZHS from another format's file.
//!
//! The layout is as pyembroidery's reader has it
//! (<https://github.com/EmbroidePy/pyembroidery>, MIT, Copyright (c)
//! 2018 Tatarize), where it's learned from.

use super::stream::{Command, Op, STAND_INS, Stream, moved};
use super::{Bytes, ReadError};
use crate::model::{Color, Spool};
use crate::plan::StitchPlan;

/// Where the two places are said: the stitches', then the threads'.
const PLACES: usize = 0x0F;
/// What a record is, by its first byte.
const MOVE: u8 = 0x01;
const STITCH: u8 = 0x02;
const CHANGE: u8 = 0x04;
const CHECKSUM: u8 = 0x10;
const END: u8 = 0x80;
/// The kinds of record a ZHS has: those above, and one whose move is
/// carried on into the next (seen in files, not known for what).
const KNOWN: [u8; 6] = [MOVE, STITCH, CHANGE, CHECKSUM, END, 0x41];

/// A move's two bytes as the move, (x, y) with y up.
fn unwoven(first: u8, second: u8) -> (i32, i32) {
    // (Bits 0, 2, 4 and 6; and 1, 3, 5 and 7.)
    const EVEN: u8 = 0x55;
    const ODD: u8 = 0xAA;
    let stretched = |v: u8| match i32::from(v as i8) {
        v if v >= 63 => v + 1,
        v if v <= -63 => v - 1,
        v => v,
    };
    (
        stretched(first & EVEN | second & ODD),
        stretched(second & EVEN | first & ODD),
    )
}

/// The spool a thread of the list is, from what's said of it there: its
/// chart, name and number. None, where nothing is.
fn spool(said: &str) -> Option<Spool> {
    let clean = |field: &str| {
        field
            .trim_matches(|c: char| c.is_whitespace() || c.is_control())
            .to_string()
    };
    let mut fields = said.split("&#");
    let (chart, name) = (fields.next().unwrap_or_default(), fields.next().unwrap_or_default());
    // (The number is all but the two characters that end the thread.)
    let number = fields.next().unwrap_or_default();
    let number = number.char_indices().rev().nth(1).map_or("", |(end, _)| &number[..end]);
    let spool = Spool {
        chart: clean(chart),
        number: clean(number),
        name: clean(name),
    };
    (spool != Spool::default()).then_some(spool)
}

/// The threads a file lists: each one's color, and the spool it's named
/// as where it's named as one (the list names no more than it colors).
fn threads(file: &mut Bytes) -> Result<(Vec<Color>, Vec<Option<Spool>>), ReadError> {
    let count = usize::from(file.u8()?);
    let colors = (0..count)
        .map(|_| file.take(3).map(|rgb| Color::rgb(rgb[0], rgb[1], rgb[2])))
        .collect::<Result<Vec<Color>, ReadError>>()?;
    let length = usize::from(file.u16_le()?);
    let said = String::from_utf8_lossy(file.take(length)?);
    let spools = said.split("&$").skip(1).take(count).map(spool).collect();
    Ok((colors, spools))
}

/// A ZHS file's commands, and the spool the file names each of its
/// threads as (counting changes of thread, from 0), where it names one.
pub(crate) fn stream(bytes: &[u8]) -> Result<(Stream, Vec<Option<Spool>>), ReadError> {
    let mut file = Bytes::new(bytes);
    file.seek(PLACES)?;
    let stitches = file.u32_le()? as usize;
    let listed = file.u32_le()? as usize;
    file.seek(listed)?;
    let (listed, spools) = threads(&mut file)?;
    file.seek(stitches)?;
    let mut commands: Vec<Command> = Vec::new();
    let (mut x, mut y) = (0i32, 0i32);
    // The move of records of a kind not known, carried on to the next.
    let (mut dx, mut dy) = (0i32, 0i32);
    // Whether its end record was read, and whether every record before
    // it was of a kind a ZHS has.
    let (mut ended, mut known) = (false, true);
    // (A file that stops before its end record is cut short: the part of
    // a record it stops in is left out.)
    while let Ok(record) = file.take(3) {
        if record[0] == CHECKSUM {
            continue;
        }
        known &= KNOWN.contains(&record[0]);
        let (by_x, by_y) = unwoven(record[1], record[2]);
        (dx, dy) = (dx.saturating_add(by_x), dy.saturating_add(by_y));
        let op = match record[0] {
            STITCH => Op::Stitch,
            MOVE => Op::Jump,
            CHANGE => Op::ColorChange,
            END => Op::End,
            _ => continue,
        };
        // A change of thread, and the end, don't move the needle.
        if matches!(op, Op::Stitch | Op::Jump) {
            (x, y) = (moved(x, dx)?, moved(y, dy.saturating_neg())?);
        }
        (dx, dy) = (0, 0);
        commands.push(Command { op, x, y });
        if op == Op::End {
            ended = true;
            break;
        }
    }
    // With no end and records of kinds a ZHS hasn't, it's no ZHS cut
    // short: it's another format's file (a ZHS has nothing to tell it
    // by but its records).
    if !ended && !known {
        return Err(ReadError::NotThisFormat);
    }
    // A color to each thread sewn: the list's, as far as it goes.
    let sewn = commands.iter().any(|c| c.op == Op::Stitch);
    let changes = commands.iter().filter(|c| c.op == Op::ColorChange).count();
    let colors = (0..=changes)
        .filter(|_| sewn)
        .map(|k| listed.get(k).copied().unwrap_or(STAND_INS[k % STAND_INS.len()]))
        .collect();
    let stream = super::something_to_sew(Stream {
        name: String::new(),
        commands,
        colors,
        cut_short: !ended,
    })?;
    Ok((stream, spools))
}

/// A ZHS file as a plan: its needle points, in runs and blocks, each
/// block in the thread the file lists for it and the spool it names.
pub fn read(bytes: &[u8]) -> Result<StitchPlan, ReadError> {
    stream(bytes).map(|(stream, spools)| stream.to_plan_spooled(&spools))
}

#[cfg(test)]
pub(crate) mod testing {
    use crate::model::Color;

    /// What a record is, by its first byte.
    pub const MOVE: u8 = super::MOVE;
    pub const STITCH: u8 = super::STITCH;
    pub const CHANGE: u8 = super::CHANGE;
    pub const CHECKSUM: u8 = super::CHECKSUM;
    pub const END: u8 = super::END;

    /// A record: what it is, and its move (y up) woven into its two
    /// bytes, a byte's 63 standing for 64 and its -63 for -64.
    pub fn record(kind: u8, dx: i32, dy: i32) -> [u8; 3] {
        let squeezed = |v: i32| {
            assert!((-129..=128).contains(&v) && v.abs() != 63, "{v} can't be said");
            let v = if v >= 64 {
                v - 1
            } else if v <= -64 {
                v + 1
            } else {
                v
            };
            v as i8 as u8
        };
        let (x, y) = (squeezed(dx), squeezed(dy));
        [kind, (x & 0x55) | (y & 0xAA), (y & 0x55) | (x & 0xAA)]
    }

    /// A ZHS file of these threads (their colors, and the text that
    /// names them) and records: where its stitches start and where its
    /// threads are listed said 15 bytes in, the threads first.
    pub fn file(colors: &[Color], names: &str, records: &[[u8; 3]]) -> Vec<u8> {
        let mut out = vec![0u8; 0x20];
        let threads = out.len();
        out.push(colors.len() as u8);
        for color in colors {
            out.extend([color.r, color.g, color.b]);
        }
        out.extend((names.len() as u16).to_le_bytes());
        out.extend(names.as_bytes());
        let stitches = out.len();
        out.extend(records.iter().flatten());
        out[0x0F..0x13].copy_from_slice(&(stitches as u32).to_le_bytes());
        out[0x13..0x17].copy_from_slice(&(threads as u32).to_le_bytes());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{CHANGE, CHECKSUM, END, MOVE, STITCH, file, record};
    use super::*;
    use crate::formats::testing::sample;
    use crate::formats::{Format, write};
    use crate::geom::pt;
    use crate::model::Lock;

    const RED: Color = Color::rgb(200, 30, 40);
    const BLUE: Color = Color::rgb(20, 60, 180);

    fn ops(stream: &Stream) -> String {
        (stream.commands.iter())
            .map(|c| match c.op {
                Op::Stitch => 's',
                Op::Jump => 'j',
                Op::Trim => 't',
                Op::ColorChange => 'c',
                Op::End => 'e',
            })
            .collect()
    }

    fn at(stream: &Stream) -> Vec<(i32, i32)> {
        stream.commands.iter().map(|c| (c.x, c.y)).collect()
    }

    /// The checksum a file has after its records: what it adds up to
    /// doesn't matter to the reading.
    fn checksum() -> [u8; 3] {
        [CHECKSUM, 0x5A, 0x01]
    }

    #[test]
    fn a_moves_bits_are_woven_through_its_two_bytes() {
        // Worked out by hand from the layout: x's bits 0, 2, 4 and 6 in
        // the first byte and 1, 3, 5 and 7 in the second, y's the other
        // way round; a byte's 63 or more is one more, its -63 or less
        // one less.
        for (bytes, read) in [
            ([0x05, 0x00], (5, 0)),
            ([0x0A, 0x00], (0, 10)),
            ([0x0F, 0x00], (5, 10)),
            ([0x00, 0x05], (0, 5)),
            ([0x00, 0x0A], (10, 0)),
            ([0x55, 0xAA], (-1, 0)),
            ([0xAA, 0x55], (0, -1)),
            ([0x14, 0x2A], (62, 0)),
            ([0x15, 0x2A], (64, 0)),
            ([0x55, 0x2A], (128, 0)),
            ([0x41, 0x80], (-64, 0)),
            ([0x00, 0x80], (-129, 0)),
            ([0x2A, 0x15], (0, 64)),
        ] {
            assert_eq!(unwoven(bytes[0], bytes[1]), read, "{bytes:02X?}");
        }
        // (And the tests' own weaving is the reader's, every move it can say.)
        for dx in (-129..=128).filter(|v: &i32| v.abs() != 63) {
            for dy in [-129, -64, -62, -1, 0, 1, 62, 64, 128] {
                let [_, first, second] = record(STITCH, dx, dy);
                assert_eq!(unwoven(first, second), (dx, dy));
            }
        }
    }

    #[test]
    fn stitches_are_where_the_file_puts_them_in_millimetres() {
        let bytes = file(
            &[RED],
            "",
            &[
                // Out from the start without sewing, in two moves (y up).
                record(MOVE, 100, 50),
                record(MOVE, 20, -10),
                // The needle down there, then a stitch right, one down,
                // and the longest either way.
                record(STITCH, 0, 0),
                record(STITCH, 25, 0),
                record(STITCH, 0, -30),
                record(STITCH, 128, 0),
                record(STITCH, -129, 64),
                record(END, 0, 0),
                checksum(),
            ],
        );
        let (read, _) = stream(&bytes).unwrap();
        assert_eq!(ops(&read), "jjssssse");
        // Tenths of a millimetre from the start, y down.
        assert_eq!(
            at(&read),
            [
                (100, -50),
                (120, -40),
                (120, -40),
                (145, -40),
                (145, -10),
                (273, -10),
                (144, -74),
                (144, -74)
            ]
        );
        let plan = read_plan(&bytes);
        assert_eq!(plan.blocks.len(), 1);
        assert_eq!(plan.blocks[0].runs.len(), 1);
        let points = &plan.blocks[0].runs[0].points;
        let mm = [(12.0, -4.0), (14.5, -4.0), (14.5, -1.0), (27.3, -1.0), (14.4, -7.4)];
        assert_eq!(points.len(), mm.len());
        for (p, (x, y)) in points.iter().zip(mm) {
            assert!(p.distance(pt(x, y)) < 1e-9, "{p:?} for ({x}, {y})");
        }
    }

    fn read_plan(bytes: &[u8]) -> StitchPlan {
        read(bytes).unwrap_or_else(|e| panic!("it reads: {e}"))
    }

    #[test]
    fn a_move_between_stitches_is_a_jump_that_ends_a_stretch_of_them() {
        let bytes = file(
            &[RED],
            "",
            &[
                record(MOVE, 10, 0),
                record(STITCH, 0, 0),
                record(STITCH, 20, 0),
                // (A checksum among the records is passed over, and
                // moves nothing.)
                [CHECKSUM, 0x7F, 0x2A],
                record(STITCH, 20, 0),
                // Across without sewing.
                record(MOVE, 60, 0),
                record(MOVE, 60, -20),
                record(STITCH, 0, 0),
                // A record of a kind not known carries its move into the
                // next.
                record(0x41, 0, -10),
                record(STITCH, 15, 0),
                record(END, 0, 0),
            ],
        );
        let (read, _) = stream(&bytes).unwrap();
        // There's no cut in a ZHS: a move is a jump, which ends a run.
        assert_eq!(ops(&read), "jsssjjsse");
        assert_eq!(read.count(Op::Trim), 0);
        assert_eq!(
            at(&read)[3..],
            [(50, 0), (110, 0), (170, 20), (170, 20), (185, 30), (185, 30)]
        );
        let plan = read_plan(&bytes);
        assert_eq!(plan.blocks.len(), 1);
        let runs: Vec<usize> = plan.blocks[0].runs.iter().map(|run| run.points.len()).collect();
        assert_eq!(runs, [3, 2]);
        assert!(plan.blocks[0].runs[1].points[0].distance(pt(17.0, 2.0)) < 1e-9);
    }

    #[test]
    fn a_change_of_thread_starts_a_block_in_the_next_thread_the_file_lists() {
        let rose = Spool {
            chart: "Madeira Polyneon".into(),
            number: "1147".into(),
            name: "Red".into(),
        };
        let bytes = file(
            &[RED, BLUE],
            "&$Madeira Polyneon&#Red&#1147&%&$&#Blue&#&%",
            &[
                record(MOVE, 10, 10),
                record(STITCH, 0, 0),
                record(STITCH, 20, 0),
                // The change's own bytes aren't a move: the needle is
                // where the red ended until the next record moves it.
                record(CHANGE, 1, 0),
                record(MOVE, 0, -30),
                record(STITCH, 0, 0),
                record(STITCH, 20, 0),
                record(CHANGE, 2, 0),
                record(STITCH, 0, -20),
                record(STITCH, -20, 0),
                record(END, 0, 0),
            ],
        );
        let (read, spools) = stream(&bytes).unwrap();
        assert_eq!(ops(&read), "jsscjsscsse");
        assert_eq!(at(&read)[3..6], [(30, -10), (30, 20), (30, 20)]);
        // The threads it lists, the third (which it doesn't) a stand-in.
        assert_eq!(read.colors, [RED, BLUE, STAND_INS[2]]);
        let blue = Spool {
            name: "Blue".into(),
            ..Spool::default()
        };
        assert_eq!(spools, [Some(rose.clone()), Some(blue.clone())]);
        // Three blocks, each in its thread and the spool it's named as.
        let plan = read_plan(&bytes);
        let blocks: Vec<(Color, Option<Spool>, usize)> = (plan.blocks.iter())
            .map(|block| (block.color, block.spool.clone(), block.runs.len()))
            .collect();
        assert_eq!(
            blocks,
            [(RED, Some(rose), 1), (BLUE, Some(blue), 1), (STAND_INS[2], None, 1)]
        );
        assert!(plan.blocks.iter().all(|block| !block.stop_before));
    }

    #[test]
    fn a_thread_named_by_nothing_is_a_color_alone() {
        // A list whose every thread has nothing said of it; and one cut
        // short of its fields.
        let records = [record(STITCH, 0, 0), record(STITCH, 20, 0), record(END, 0, 0)];
        for names in ["", "&$&#&#&%", "&$", "&$ &# &#&%", "&$Isacord"] {
            let (_, spools) = stream(&file(&[RED], names, &records)).unwrap();
            let isacord = Spool {
                chart: "Isacord".into(),
                ..Spool::default()
            };
            let named = (names == "&$Isacord").then_some(isacord);
            assert_eq!(spools.into_iter().flatten().next(), named, "{names:?}");
        }
    }

    #[test]
    fn the_design_ends_at_the_end_record() {
        let bytes = file(
            &[RED],
            "",
            &[
                record(STITCH, 0, 0),
                record(STITCH, 20, 0),
                record(END, 5, 5),
                // Nothing after the end is sewn.
                record(STITCH, 40, 0),
                checksum(),
            ],
        );
        let (read, _) = stream(&bytes).unwrap();
        assert_eq!(ops(&read), "sse");
        assert_eq!(read.commands.last().map(|c| (c.x, c.y)), Some((20, 0)));
        assert_eq!(read_plan(&bytes).stitch_count(), 2);
        // A file with nothing sewn is an empty design, of no thread.
        let (empty, _) = stream(&file(&[RED], "", &[record(END, 0, 0), checksum()])).unwrap();
        assert_eq!(ops(&empty), "e");
        assert!(empty.colors.is_empty());
        assert!(read_plan(&file(&[], "", &[record(END, 0, 0)])).is_empty());
    }

    #[test]
    fn a_file_cut_short_opens_with_every_whole_record_before_the_cut_and_says_so() {
        let records = [
            record(MOVE, 10, 0),
            record(STITCH, 0, 0),
            record(STITCH, 20, 0),
            record(CHECKSUM, 0, 0),
            record(CHANGE, 1, 0),
            record(MOVE, 0, 10),
            record(STITCH, 0, 0),
            record(0x41, 5, 0),
            record(STITCH, 20, 0),
            record(END, 0, 0),
        ];
        let whole = file(&[RED, BLUE], "&$Madeira&#Red&#1147&%", &records);
        let start = whole.len() - records.len() * 3;
        let (all, named) = stream(&whole).unwrap();
        assert!(!all.cut_short);
        // What a file that stopped after its first `k` records should
        // read as: the same records, without the end it would have had.
        let ended = |k: usize| {
            let mut file = whole[..start + 3 * k].to_vec();
            file.extend(record(END, 0, 0));
            let (mut ended, _) = stream(&file).unwrap();
            assert_eq!(ended.commands.pop().map(|c| c.op), Some(Op::End));
            ended
        };
        // Between two records and in the middle of one, the checksum, the
        // change of thread and the record of a kind not known among them:
        // the one cut is left out, and every one before it is there.
        for k in 3..records.len() {
            let ended = ended(k);
            for cut in start + 3 * k..start + 3 * k + 3 {
                let (read, spools) = stream(&whole[..cut]).unwrap();
                assert!(read.cut_short, "cut at {cut}");
                assert_eq!(read.commands, ended.commands, "cut at {cut}");
                assert_eq!(read.colors, all.colors[..read.colors.len()], "cut at {cut}");
                assert_eq!(spools, named, "cut at {cut}");
            }
        }
        // A change of thread cut is none: the first thread alone.
        let (first, _) = stream(&whole[..start + 3 * 4 + 1]).unwrap();
        assert_eq!(
            (first.count(Op::ColorChange), first.colors.as_slice()),
            (0, [RED].as_slice())
        );
        // Cut before anything's sewn (in its header, its list of threads,
        // or before its second stitch): refused as cut short.
        for cut in 0..start + 3 * 3 {
            assert_eq!(read(&whole[..cut]).err(), Some(ReadError::Truncated), "cut at {cut}");
        }
        // Without its end, a file is taken for a ZHS cut short only where
        // each of its records is of a kind a ZHS has: one of any other is
        // another format's. With its end, it's passed over as before.
        let others = [
            record(STITCH, 0, 0),
            record(STITCH, 20, 0),
            record(0x07, 5, 5),
            record(STITCH, 20, 0),
        ];
        let other = file(&[RED], "", &others);
        assert_eq!(read(&other).err(), Some(ReadError::NotThisFormat));
        let other = file(&[RED], "", &[others.as_slice(), &[record(END, 0, 0)]].concat());
        assert_eq!(read_plan(&other).stitch_count(), 3);
    }

    #[test]
    fn a_file_damaged_is_refused_not_crashed_on() {
        let records = [
            record(MOVE, 10, 0),
            record(STITCH, 0, 0),
            record(STITCH, 20, 0),
            record(CHANGE, 1, 0),
            record(STITCH, 20, 0),
            record(END, 0, 0),
        ];
        let whole = file(&[RED, BLUE], "&$Madeira&#Red&#1147&%", &records);
        assert!(read(&whole).is_ok());
        // Where its stitches or threads are said to be past its end.
        for at in [0x0F, 0x13] {
            for far in [whole.len() as u32 + 1, u32::MAX] {
                let mut wrong = whole.clone();
                wrong[at..at + 4].copy_from_slice(&far.to_le_bytes());
                assert_eq!(read(&wrong).err(), Some(ReadError::Truncated), "{at:#X} at {far}");
            }
        }
        // More colors, or longer names, than it has room for.
        let mut more = whole.clone();
        more[0x20] = 200;
        assert_eq!(read(&more).err(), Some(ReadError::Truncated));
        let mut longer = file(&[RED], "", &records);
        longer[0x24..0x26].copy_from_slice(&5000u16.to_le_bytes());
        assert_eq!(read(&longer).err(), Some(ReadError::Truncated));
        // Names that aren't UTF-8 are read as far as they are.
        let mut odd = file(&[RED], "&$\u{FFFD}&#Red&#12&%", &records);
        let bad = odd.windows(3).position(|w| w == "\u{FFFD}".as_bytes()).unwrap();
        odd[bad..bad + 3].copy_from_slice(&[0xFF, 0xFE, 0x80]);
        let (_, spools) = stream(&odd).unwrap();
        assert_eq!(spools[0].as_ref().map(|spool| spool.name.as_str()), Some("Red"));
        // Sending the needle over a metre away, by moves or by records
        // of a kind not known carrying theirs on and on.
        let far = Some(ReadError::Malformed("a stitch over a metre from the start"));
        let moves: Vec<[u8; 3]> = std::iter::repeat_n(record(MOVE, 128, 0), 100).collect();
        assert_eq!(read(&file(&[RED], "", &moves)).err(), far);
        let mut carried: Vec<[u8; 3]> = std::iter::repeat_n(record(0x41, 128, -129), 100_000).collect();
        carried.extend([record(STITCH, 0, 0), record(END, 0, 0)]);
        assert_eq!(read(&file(&[RED], "", &carried)).err(), far);
        // And rubbish of any length.
        let junk: Vec<u8> = (0..3000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
        for len in [0, 1, 7, 15, 19, 23, 100, 600, 3000] {
            let _ = read(&junk[..len]);
        }
        // A file of another format, named as a ZHS, isn't read as one,
        // whole or cut short.
        for format in Format::ALL {
            let bytes = write(&sample(), format, Lock::default()).unwrap();
            for cut in [bytes.len(), bytes.len() * 2 / 3, bytes.len() / 3] {
                assert!(read(&bytes[..cut]).is_err(), "{format:?} cut at {cut}");
            }
        }
    }
}
