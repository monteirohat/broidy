//! Brother PES, written as version 1 and read in any.
//!
//! Two designs in one file: first the design as Brother's own software
//! keeps it (the needle points as lists, a thread to each), then the
//! PEC block a machine sews from (see [`super::pec`]). The file starts
//! by saying where the second begins, and that's nearly all a machine or
//! this engine needs to read one. From version 5 on, the first part also
//! lists the threads in the colors the design was made in, where the PEC
//! block can only give the nearest of Brother's chart, and says what each
//! is: its catalog number, its description, its maker and the maker's
//! chart, each a text of a byte's length (read as its spool's number,
//! name and chart). This engine writes version 1, which lists none, as
//! it always has: what Brother's machines are sent from here.
//!
//! A file cut short in the PEC block's stitches is read as far as they
//! go, as a PEC is. One cut before them (in the first part, which this
//! engine reads only for its threads, or in the block's header) has
//! nothing that can be placed, and is refused.

use super::palettes::{PEC_SEWN, PEC_THREADS, places};
use super::pec;
use super::stream::{Op, Stream};
use super::{Bytes, ReadError, WriteError};
use crate::model::{Color, Spool};

const MAGIC: &[u8; 8] = b"#PES0001";
/// The most a count in the first part says: of the points in a section,
/// and of the sections.
const MOST: usize = u16::MAX as usize;

/// Refused, where the design is in more parts than the first part
/// lists. (No more threads than a PEC block lists are given it: see
/// [`super::write_stream`].)
pub fn write(stream: &Stream) -> Result<Vec<u8>, WriteError> {
    let mut out = MAGIC.to_vec();
    // Where the PEC block starts: filled in once it's known.
    out.extend([0u8; 4]);
    let u16le = |out: &mut Vec<u8>, v: u16| out.extend(v.to_le_bytes());
    let i16le = |out: &mut Vec<u8>, v: i32| out.extend((v.clamp(-32768, 32767) as i16).to_le_bytes());
    let empty = stream.commands.is_empty();
    // Sized to fit, in the 130 × 180 hoop.
    u16le(&mut out, 1);
    u16le(&mut out, 1);
    // How many designs follow.
    u16le(&mut out, if empty { 0 } else { 1 });
    if empty {
        u16le(&mut out, 0);
        u16le(&mut out, 0);
    } else {
        u16le(&mut out, 0xFFFF);
        u16le(&mut out, 0);
        design(&mut out, stream, &u16le, &i16le)?;
    }
    let pec_at = out.len() as u32;
    out[8..12].copy_from_slice(&pec_at.to_le_bytes());
    out.extend(pec::write_block(stream));
    Ok(out)
}

/// The design as Brother's software keeps it.
fn design(
    out: &mut Vec<u8>,
    stream: &Stream,
    u16le: &dyn Fn(&mut Vec<u8>, u16),
    i16le: &dyn Fn(&mut Vec<u8>, i32),
) -> Result<(), WriteError> {
    let (x0, y0, x1, y1) = stream.stitch_bounds();
    let (w, h) = (x1 - x0, y1 - y0);
    let name = |out: &mut Vec<u8>, text: &str| {
        u16le(out, text.len() as u16);
        out.extend(text.bytes());
    };
    name(out, "CEmbOne");
    out.extend([0u8; 16]);
    // Where it sits on the software's page: unscaled, unturned, in the
    // middle of the hoop.
    let place = [
        1.0f32,
        0.0,
        0.0,
        1.0,
        350.0 + 650.0 - w as f32 / 2.0,
        100.0 + h as f32 + 900.0 - h as f32 / 2.0,
    ];
    for v in place {
        out.extend(v.to_le_bytes());
    }
    u16le(out, 1);
    u16le(out, 0);
    u16le(out, 0);
    i16le(out, w);
    i16le(out, h);
    out.extend([0u8; 8]);
    let sections_at = out.len();
    u16le(out, 0);
    u16le(out, 0xFFFF);
    u16le(out, 0);
    name(out, "CSewSeg");

    // The needle points in sections: a stretch of stitches, or a move
    // between two of them, each with its thread's place in the chart.
    let threads = places(&PEC_THREADS[..PEC_SEWN], &stream.colors);
    let thread = |block: usize| threads.get(block).map_or(1, |&p| p as u16 + 1);
    // Each: whether it's a move, its thread, and its points.
    type Section = (bool, usize, Vec<(i32, i32)>);
    let mut sections: Vec<Section> = Vec::new();
    let mut block = 0;
    // Where the needle last came down.
    let mut sewn = (0, 0);
    for c in &stream.commands {
        match c.op {
            Op::Stitch => {
                match sections.last_mut() {
                    Some((false, b, points)) if *b == block => points.push((c.x, c.y)),
                    _ => sections.push((false, block, vec![(c.x, c.y)])),
                }
                sewn = (c.x, c.y);
            }
            Op::Jump => match sections.last_mut() {
                // A move is its two ends, however many parts it came in.
                Some((true, b, points)) if *b == block => points[1] = (c.x, c.y),
                _ => sections.push((true, block, vec![sewn, (c.x, c.y)])),
            },
            Op::ColorChange => block += 1,
            Op::Trim | Op::End => {}
        }
    }
    // A stretch of more stitches than a section says it has goes on in
    // the next, from the point the one before ended at.
    if sections.iter().any(|(_, _, points)| points.len() > MOST) {
        let mut cut: Vec<Section> = Vec::new();
        for (is_move, block, points) in sections {
            let mut from = 0;
            while points.len() - from > MOST {
                cut.push((is_move, block, points[from..from + MOST].to_vec()));
                from += MOST - 1;
            }
            cut.push((is_move, block, points[from..].to_vec()));
        }
        sections = cut;
    }
    if sections.len() > MOST {
        return Err(WriteError::Parts {
            has: sections.len(),
            most: MOST,
        });
    }
    let mut changes: Vec<(u16, u16)> = Vec::new();
    for (i, (is_move, block, points)) in sections.iter().enumerate() {
        if i > 0 {
            u16le(out, 0x8003);
        }
        if i == 0 || sections[i - 1].1 != *block {
            changes.push((i as u16, thread(*block)));
        }
        u16le(out, if *is_move { 1 } else { 0 });
        u16le(out, thread(*block));
        u16le(out, points.len() as u16);
        for &(x, y) in points {
            // From the design's bottom left corner.
            i16le(out, x - x0);
            i16le(out, y - y1);
        }
    }
    u16le(out, changes.len() as u16);
    for (section, thread) in changes {
        u16le(out, section);
        u16le(out, thread);
    }
    u16le(out, 0);
    u16le(out, 0);
    let count = (sections.len() as u16).to_le_bytes();
    out[sections_at..sections_at + 2].copy_from_slice(&count);
    Ok(())
}

pub fn read(bytes: &[u8]) -> Result<Stream, ReadError> {
    read_spooled(bytes).map(|(stream, _)| stream)
}

/// A PES file's commands, and the spool each of its threads is
/// (counting changes of thread, from 0) where the list of a file of
/// version 5 or later names one: as its colors, each thread of the list
/// goes with the blocks the PEC block has in its place in Brother's
/// chart. An older file names none.
pub fn read_spooled(bytes: &[u8]) -> Result<(Stream, Vec<Option<Spool>>), ReadError> {
    if !bytes.starts_with(b"#PES") {
        return Err(ReadError::NotThisFormat);
    }
    let mut r = Bytes::new(bytes);
    r.seek(8)?;
    let pec_at = r.u32_le()? as usize;
    if pec_at < 12 {
        return Err(ReadError::Malformed("where the stitches start"));
    }
    let listed = bytes.get(..pec_at).and_then(listed_threads).unwrap_or_default();
    let colors: Vec<Color> = listed.iter().map(|(color, _)| *color).collect();
    let (stream, which) = pec::read_block_listed(bytes.get(pec_at..).ok_or(ReadError::Truncated)?, &colors)?;
    let spools = (which.into_iter())
        .map(|k| k.and_then(|k| listed[k].1.clone()))
        .collect();
    Ok((stream, spools))
}

/// A maker and its chart as one chart's name, as a chart is called here
/// ("Madeira" and "Rayon 40": "Madeira Rayon 40"): the maker said once,
/// where the chart's name starts with it ("Madeira Polyneon").
fn chart_of(maker: &str, chart: &str) -> String {
    if maker.is_empty() || chart.to_lowercase().starts_with(&maker.to_lowercase()) {
        return chart.to_string();
    }
    if chart.is_empty() {
        return maker.to_string();
    }
    format!("{maker} {chart}")
}

/// The threads the first part of a PES file of version 5 or later lists
/// (`head`: the file up to its PEC block): each one's color, and the
/// spool it's named as, its catalog number, its description, and its
/// maker and the maker's chart, where it's named. None when the file is
/// older, when the part keeps something this engine doesn't read ahead
/// of its threads, or when it's cut short.
fn listed_threads(head: &[u8]) -> Option<Vec<(Color, Option<Spool>)>> {
    let version: u32 = std::str::from_utf8(head.get(4..8)?).ok()?.parse().ok()?;
    // What lies between the fields each version keeps before its
    // threads, bytes: before the hoop's name (a version that has one),
    // before the picture's name, and before the counts.
    let (hoop, picture, counts) = match version {
        50 | 55 | 56 => (None, 24, 24),
        60 | 70 => (None, 36, 24),
        80 => (None, 38, 26),
        90 => (Some(14), 30, 34),
        100 => (Some(14), 38, 34),
        _ => return None,
    };
    let mut r = Bytes::new(head);
    // A text: its length in a byte, then its letters (see
    // [`super::words_of`]).
    let text = |r: &mut Bytes| -> Result<String, ReadError> {
        let length = r.u8()? as usize;
        Ok(super::words_of(r.take(length)?))
    };
    type Listed = Vec<(Color, Option<Spool>)>;
    let read = |r: &mut Bytes| -> Result<Option<Listed>, ReadError> {
        r.seek(16)?;
        // The design's name, its category, author, keywords and notes.
        for _ in 0..5 {
            text(r)?;
        }
        if let Some(gap) = hoop {
            r.skip(gap)?;
            text(r)?;
        }
        r.skip(picture)?;
        text(r)?;
        r.skip(counts)?;
        // Fill patterns, motifs and feathered edges of the software's
        // own, each a list of a length this engine can't tell, come
        // before the threads.
        for _ in 0..3 {
            if r.u16_le()? != 0 {
                return Ok(None);
            }
        }
        let count = r.u16_le()?;
        let mut threads = Vec::with_capacity(count as usize);
        for _ in 0..count {
            // Its number in its maker's chart, its color, then its name,
            // its maker and the chart.
            let number = text(r)?;
            let rgb = r.take(3)?;
            r.skip(5)?;
            let (name, maker, chart) = (text(r)?, text(r)?, text(r)?);
            let spool = super::spool_said(chart_of(&maker, &chart), number, name);
            threads.push((Color::rgb(rgb[0], rgb[1], rgb[2]), spool));
        }
        Ok(Some(threads))
    };
    read(&mut r).ok().flatten()
}

/// PES files of version 6, made as the reader reads them (the engine
/// writes version 1).
#[cfg(test)]
pub(crate) mod testing {
    use super::pec;
    use crate::formats::Stream;
    use crate::model::Color;

    /// A version 6 file of `stream`, its first part listing `threads`:
    /// each its color, and the bytes of what's said of it, its catalog
    /// number, its description, its maker and its chart.
    pub fn version_6_named(stream: &Stream, threads: &[(Color, [&[u8]; 4])]) -> Vec<u8> {
        let mut out = b"#PES0060".to_vec();
        out.extend([0u8; 8]);
        let text = |out: &mut Vec<u8>, text: &[u8]| {
            out.push(text.len() as u8);
            out.extend(text);
        };
        // A name, and no category, author, keywords or notes.
        text(&mut out, b"Test");
        out.extend([0u8; 4]);
        out.extend([0u8; 36]);
        // No picture.
        text(&mut out, b"");
        out.extend([0u8; 24]);
        // No fill patterns, motifs or feathered edges.
        out.extend([0u8; 6]);
        out.extend((threads.len() as u16).to_le_bytes());
        for (thread, [number, rest @ ..]) in threads {
            text(&mut out, number);
            out.extend([thread.r, thread.g, thread.b]);
            out.extend([0u8; 5]);
            for said in rest {
                text(&mut out, said);
            }
        }
        let at = out.len() as u32;
        out[8..12].copy_from_slice(&at.to_le_bytes());
        out.extend(pec::write_block(stream));
        out
    }

    /// A version 6 file of `stream`, its first part listing `threads`,
    /// each numbered from 1100 and said to be Madeira's Rayon 40 Light
    /// Blue.
    pub fn version_6(stream: &Stream, threads: &[Color]) -> Vec<u8> {
        let numbers: Vec<String> = (0..threads.len()).map(|i| format!("{}", 1100 + i)).collect();
        let named: Vec<(Color, [&[u8]; 4])> = (threads.iter().zip(&numbers))
            .map(|(&color, number)| (color, [number.as_bytes(), b"Light Blue", b"Madeira", b"Rayon 40"]))
            .collect();
        version_6_named(stream, &named)
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{version_6, version_6_named};
    use super::*;
    use crate::formats::Format;
    use crate::formats::stream::Command;
    use crate::formats::testing::round_trip;
    use crate::model::Spool;

    #[test]
    fn the_file_points_at_its_pec_block() {
        let (written, read) = round_trip(Format::Pes);
        let bytes = write(&written).unwrap();
        assert_eq!(&bytes[..8], b"#PES0001");
        let at = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        assert_eq!(&bytes[at..at + 3], b"LA:");
        assert_eq!(&bytes[at..], &pec::write_block(&written)[..]);
        assert_eq!(&bytes[22..31], b"\x07\x00CEmbOne");
        assert_eq!(read.colors.len(), 4);
    }

    #[test]
    fn the_design_part_lists_every_stitch_once() {
        let (written, _) = round_trip(Format::Pes);
        let bytes = write(&written).unwrap();
        let find = |needle: &[u8]| bytes.windows(needle.len()).position(|w| w == needle).unwrap();
        let mut at = find(b"CSewSeg") + 7;
        let sections = u16::from_le_bytes([bytes[at - 15], bytes[at - 14]]) as usize;
        let u16at = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]) as usize;
        let (mut stitches, mut moves) = (0, 0);
        for i in 0..sections {
            if i > 0 {
                assert_eq!(u16at(at), 0x8003);
                at += 2;
            }
            let (kind, points) = (u16at(at), u16at(at + 4));
            if kind == 0 {
                stitches += points;
            } else {
                assert_eq!(points, 2);
                moves += 1;
            }
            at += 6 + points * 4;
        }
        assert_eq!(stitches, written.count(Op::Stitch));
        // A move into each run.
        assert_eq!(moves, written.to_plan().runs().count());
        // Then which section each thread starts at: four of them.
        assert_eq!(u16at(at), 4);
    }

    /// A section of a file's first part: whether it's a move, and its
    /// points.
    type Listed = (bool, Vec<(i16, i16)>);

    /// The sections of a file's first part; with how many the part says
    /// it has.
    fn sections_of(bytes: &[u8]) -> (Vec<Listed>, usize) {
        let find = |needle: &[u8]| bytes.windows(needle.len()).position(|w| w == needle).unwrap();
        let mut at = find(b"CSewSeg") + 7;
        let said = u16::from_le_bytes([bytes[at - 15], bytes[at - 14]]) as usize;
        let u16at = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
        let mut sections = Vec::new();
        loop {
            let (kind, points) = (u16at(at), u16at(at + 4) as usize);
            at += 6;
            let points = (0..points).map(|k| (u16at(at + k * 4) as i16, u16at(at + k * 4 + 2) as i16));
            sections.push((kind == 1, points.collect::<Vec<_>>()));
            at += sections.last().unwrap().1.len() * 4;
            // Another section, or else the list of where each thread starts.
            if u16at(at) != 0x8003 {
                return (sections, said);
            }
            at += 2;
        }
    }

    #[test]
    fn a_stretch_of_more_stitches_than_a_section_says_goes_on_in_the_next() {
        // 70,000 stitches with no move among them, back and forth: a
        // section says how many points it has in two bytes.
        let mut long = Stream {
            name: "Long".to_string(),
            colors: vec![Color::BLACK],
            ..Stream::default()
        };
        for i in 0..70_000 {
            long.commands.push(Command {
                op: Op::Stitch,
                x: (i % 2) * 20,
                y: (i / 2) % 100,
            });
        }
        long.commands.push(Command {
            op: Op::End,
            x: 20,
            y: 99,
        });
        let bytes = write(&long).unwrap();
        let (sections, said) = sections_of(&bytes);
        assert_eq!((sections.len(), said), (2, 2));
        assert!(sections.iter().all(|(is_move, _)| !is_move));
        assert_eq!(sections[0].1.len(), 65_535);
        // The second starts at the point the first ended at, so that the
        // line is whole; and every stitch is there, in its order.
        assert_eq!(sections[1].1[0], *sections[0].1.last().unwrap());
        let listed: Vec<(i16, i16)> = (sections[0].1.iter()).chain(&sections[1].1[1..]).copied().collect();
        // (From the design's bottom left corner: 99 down from the start.)
        let sewn = long.commands.iter().filter(|c| c.op == Op::Stitch);
        let sewn: Vec<(i16, i16)> = sewn.map(|c| (c.x as i16, (c.y - 99) as i16)).collect();
        assert_eq!(listed.len(), 70_000);
        assert!(listed == sewn);
        // The part a machine sews from has them all too.
        assert_eq!(read(&bytes).unwrap().count(Op::Stitch), 70_000);
        // A stretch of just as many as a section says is one section.
        long.commands.drain(65_535..70_000);
        assert_eq!(sections_of(&write(&long).unwrap()).0.len(), 1);
    }

    #[test]
    fn a_design_in_more_parts_than_a_pes_lists_is_refused_and_a_pec_holds_it() {
        // 40,000 stitches, a move before each: twice as many sections,
        // where a PES says how many it has in two bytes.
        let mut dots = Stream {
            name: "Dots".to_string(),
            colors: vec![Color::BLACK],
            ..Stream::default()
        };
        let mut at = (0, 0);
        for i in 0..40_000 {
            at = ((i % 200) * 10, (i / 200) * 10);
            dots.commands.push(Command {
                op: Op::Jump,
                x: at.0,
                y: at.1,
            });
            dots.commands.push(Command {
                op: Op::Stitch,
                x: at.0,
                y: at.1,
            });
        }
        dots.commands.push(Command {
            op: Op::End,
            x: at.0,
            y: at.1,
        });
        let refused = WriteError::Parts {
            has: 80_000,
            most: 65_535,
        };
        assert_eq!(write(&dots), Err(refused));
        assert_eq!(crate::formats::write_stream(&dots, Format::Pes), Err(refused));
        assert!(refused.to_string().contains("a PEC file holds it"));
        let pec = crate::formats::write_stream(&dots, Format::Pec).unwrap();
        let read = crate::formats::read_stream(&pec, Format::Pec).unwrap();
        assert_eq!(read.count(Op::Stitch), 40_000);
    }

    /// Two stitches in each of `colors` (a stretch of them, to be a
    /// block of a plan), a thread change between them.
    fn sewn_in(colors: &[Color]) -> Stream {
        let mut commands = Vec::new();
        for i in 0..colors.len() as i32 {
            if i > 0 {
                commands.push(Command {
                    op: Op::ColorChange,
                    x: i * 10,
                    y: 0,
                });
            }
            for x in [i * 10 + 5, i * 10 + 8] {
                commands.push(Command {
                    op: Op::Stitch,
                    x,
                    y: 0,
                });
            }
        }
        commands.push(Command {
            op: Op::End,
            x: colors.len() as i32 * 10 - 2,
            y: 0,
        });
        Stream {
            name: "Test".into(),
            commands,
            colors: colors.to_vec(),
            cut_short: false,
        }
    }

    #[test]
    fn a_newer_file_opens_in_the_threads_it_lists() {
        // Neither is one of Brother's 64.
        let (blue, navy) = (Color::rgb(0x9a, 0xb8, 0xd8), Color::rgb(0x00, 0x51, 0xb3));
        let bytes = version_6(&sewn_in(&[blue, navy]), &[blue, navy]);
        assert_eq!(read(&bytes).unwrap().colors, [blue, navy]);
        // Without the list, the nearest in Brother's chart.
        let plain = read(&write(&sewn_in(&[blue, navy])).unwrap()).unwrap();
        assert_ne!(plain.colors, [blue, navy]);
    }

    #[test]
    fn a_shorter_list_names_each_thread_once() {
        let (red, blue) = (Color::rgb(0xc0, 0x10, 0x10), Color::rgb(0x10, 0x10, 0xc0));
        let bytes = version_6(&sewn_in(&[red, blue, red]), &[red, blue]);
        assert_eq!(read(&bytes).unwrap().colors, [red, blue, red]);
    }

    #[test]
    fn one_cut_short_in_its_stitches_opens_as_far_as_they_go_and_one_cut_before_them_is_refused() {
        let written = round_trip(Format::Pes).0;
        let bytes = write(&written).unwrap();
        let whole = read(&bytes).unwrap();
        assert!(!whole.cut_short);
        // Its PEC block is a PEC file's, after the file's own 8 bytes.
        let pec_at = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let pec = pec::write_file(&written);
        assert_eq!(bytes[pec_at..], pec[8..]);
        // Cut in the block's stitches, it reads as the PEC file cut there.
        let stitches = 532 + u32::from_le_bytes([pec[8 + 514], pec[8 + 515], pec[8 + 516], 0]) as usize - 20;
        for at in [533, 600, (532 + stitches) / 2, stitches - 1] {
            let cut = read(&bytes[..pec_at + at]).unwrap();
            assert!(cut.cut_short, "cut at {at}");
            assert_eq!(cut, pec::read_file(&pec[..8 + at]).unwrap(), "cut at {at}");
        }
        // Cut before them: in the part Brother's software keeps, which
        // this engine reads only for its threads, or in the block's
        // header, nothing can be placed.
        for cut in [10, 30, pec_at / 2, pec_at, pec_at + 100, pec_at + 532] {
            let read = crate::formats::read_stream(&bytes[..cut], Format::Pes);
            assert_eq!(read.err(), Some(ReadError::Truncated), "cut at {cut}");
        }
    }

    #[test]
    fn a_list_cut_short_is_no_list() {
        let (blue, navy) = (Color::rgb(0x9a, 0xb8, 0xd8), Color::rgb(0x00, 0x51, 0xb3));
        let plain = read(&write(&sewn_in(&[blue, navy])).unwrap()).unwrap();
        let mut bytes = version_6(&sewn_in(&[blue, navy]), &[blue, navy]);
        // Says it lists three threads, and lists two.
        let count = bytes.windows(4).position(|w| w == [0, 0, 2, 0]).unwrap() + 2;
        bytes[count] = 3;
        assert_eq!(read(&bytes).unwrap().colors, plain.colors);
        // Nor does it name a thread.
        assert_eq!(spools_read(&bytes), [None, None]);
    }

    fn spool(chart: &str, number: &str, name: &str) -> Spool {
        Spool {
            chart: chart.into(),
            number: number.into(),
            name: name.into(),
        }
    }

    /// The thread and spool each block of a plan read from a PES is, in
    /// order.
    fn threads_read(bytes: &[u8]) -> Vec<(Color, Option<Spool>)> {
        let read = crate::formats::read(bytes, Format::Pes).unwrap();
        (read.blocks.iter())
            .map(|block| (block.color, block.spool.clone()))
            .collect()
    }

    fn spools_read(bytes: &[u8]) -> Vec<Option<Spool>> {
        threads_read(bytes).into_iter().map(|(_, spool)| spool).collect()
    }

    /// A newer file's list names each thread: its catalog number, its
    /// description, and its maker and the maker's chart, which are its
    /// spool's number, name and chart (the maker and the chart in one,
    /// as a chart is called here, "Madeira Rayon 40", the maker said
    /// once where the chart's name starts with it). A thread the list
    /// says nothing of is a color and no spool.
    #[test]
    fn a_newer_file_names_each_thread_as_its_list_does() {
        let colors = [
            Color::rgb(0x9a, 0xb8, 0xd8),
            Color::rgb(0x00, 0x51, 0xb3),
            Color::rgb(0xc8, 0x10, 0x2e),
            Color::rgb(0x2e, 0x8b, 0x57),
            Color::rgb(0x80, 0xc0, 0x20),
        ];
        let said: [[&[u8]; 4]; 5] = [
            [b"1100", b"Light Blue", b"Madeira", b"Rayon 40"],
            [b"", b"", b"", b""],
            [b"800", b"Red", b"Brother", b"Embroidery"],
            [b"1751", b"", b"Madeira", b"Madeira Polyneon"],
            [b"", b"Lime", b"", b"Polyneon"],
        ];
        let listed: Vec<(Color, [&[u8]; 4])> = colors.into_iter().zip(said).collect();
        let bytes = version_6_named(&sewn_in(&colors), &listed);
        let spools = [
            Some(spool("Madeira Rayon 40", "1100", "Light Blue")),
            None,
            Some(spool("Brother Embroidery", "800", "Red")),
            Some(spool("Madeira Polyneon", "1751", "")),
            Some(spool("Polyneon", "", "Lime")),
        ];
        assert_eq!(threads_read(&bytes), colors.into_iter().zip(spools).collect::<Vec<_>>());
    }

    /// A shorter list names each thread once: its spool goes with its
    /// color, each time the thread comes.
    #[test]
    fn a_shorter_list_names_each_thread_as_often_as_it_comes() {
        let (red, blue, green) = (
            Color::rgb(0xc0, 0x10, 0x10),
            Color::rgb(0x10, 0x10, 0xc0),
            Color::rgb(0x10, 0xc0, 0x10),
        );
        let listed: [(Color, [&[u8]; 4]); 2] = [
            (red, [b"1147", b"Red", b"Madeira", b"Polyneon"]),
            (blue, [b"", b"", b"", b""]),
        ];
        let bytes = version_6_named(&sewn_in(&[red, blue, red, green]), &listed);
        let rose = Some(spool("Madeira Polyneon", "1147", "Red"));
        let read = threads_read(&bytes);
        assert_eq!(read[..3], [(red, rose.clone()), (blue, None), (red, rose)]);
        // (The fourth, past the list, in the nearest of Brother's 64, as
        // before, and no spool.)
        assert_eq!(read[3].1, None);
    }

    /// The words of a list may be in any letters: those this engine
    /// writes (UTF-8) are read so, and others as the letters of Windows'
    /// western code page; spaces round a word aren't kept.
    #[test]
    fn a_lists_words_are_read_in_whatever_letters_they_are_written() {
        let red = Color::rgb(0xc8, 0x10, 0x2e);
        for (said, named) in [
            (
                [b"1990" as &[u8], "Rosé".as_bytes(), "Gütermann".as_bytes(), b""],
                spool("Gütermann", "1990", "Rosé"),
            ),
            (
                [
                    b" 1990 ",
                    b"Ros\xe9 \x93P\xe2le\x94",
                    b"G\xfctermann",
                    b"Creativ Dekor\0",
                ],
                spool("Gütermann Creativ Dekor", "1990", "Rosé “Pâle”"),
            ),
        ] {
            let bytes = version_6_named(&sewn_in(&[red]), &[(red, said)]);
            assert_eq!(spools_read(&bytes), [Some(named)], "{said:?}");
        }
    }

    /// Where the part a machine sews from starts, in a PES or a PEC
    /// file.
    fn block_at(bytes: &[u8]) -> usize {
        match &bytes[..4] {
            b"#PES" => u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize,
            _ => 8,
        }
    }

    /// The place in Brother's chart (from 1) each thread of a PES or PEC
    /// file is said to be, in the header of the part a machine sews
    /// from.
    fn chart_places(bytes: &[u8]) -> Vec<u8> {
        let block = block_at(bytes);
        let count = bytes[block + 48] as usize + 1;
        bytes[block + 49..block + 49 + count].to_vec()
    }

    /// The place in Brother's chart (from 1) each section of a PES
    /// file's first part says it's sewn in.
    fn section_places(bytes: &[u8]) -> Vec<u16> {
        let find = |needle: &[u8]| bytes.windows(needle.len()).position(|w| w == needle).unwrap();
        let mut at = find(b"CSewSeg") + 7;
        let u16at = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
        let mut places = Vec::new();
        loop {
            places.push(u16at(at + 2));
            at += 6 + u16at(at + 4) as usize * 4;
            if u16at(at) != 0x8003 {
                return places;
            }
            at += 2;
        }
    }

    fn written_as(stream: &Stream, format: Format) -> Vec<u8> {
        match format {
            Format::Pes => write(stream).unwrap(),
            _ => pec::write_file(stream),
        }
    }

    /// The colors Brother's chart shows its last three entries in: the
    /// marks of an appliqué's material, its position and the appliqué
    /// itself, which a machine names as steps and which are no threads.
    const MARKS: [Color; 3] = [
        Color::rgb(255, 153, 0),
        Color::rgb(255, 240, 141),
        Color::rgb(255, 200, 200),
    ];

    /// A thread that happens to be orange, cream or pale pink is a
    /// thread: written as the nearest of the chart's 61, never as one of
    /// the three marks after them, which would have the machine name a
    /// step of an appliqué.
    #[test]
    fn an_ordinary_thread_is_never_written_as_one_of_brothers_applique_marks() {
        let near = [
            Color::rgb(253, 150, 4),
            Color::rgb(255, 238, 145),
            Color::rgb(252, 198, 203),
        ];
        for color in MARKS.into_iter().chain(near) {
            let stream = sewn_in(&[Color::BLACK, color]);
            for format in [Format::Pes, Format::Pec] {
                let bytes = written_as(&stream, format);
                let places = chart_places(&bytes);
                assert_eq!(places[0], 20, "{format:?}");
                assert!(
                    (1..=61).contains(&places[1]),
                    "{format:?}: a thread of ({}, {}, {}) is written as entry {} of Brother's chart, an appliqué mark",
                    color.r,
                    color.g,
                    color.b,
                    places[1]
                );
                // Read back, it's the thread it was written as: one of
                // the 61, in that thread's color.
                let read = crate::formats::read_stream(&bytes, format).unwrap().colors;
                assert_eq!(
                    read,
                    [Color::BLACK, PEC_THREADS[places[1] as usize - 1].1],
                    "{format:?}"
                );
                assert!(!MARKS.contains(&read[1]), "{format:?}");
            }
            // The first part of a PES says the same of each section.
            let pes = write(&stream).unwrap();
            let sections = section_places(&pes);
            assert!(sections.iter().all(|place| (1..=61).contains(place)), "{sections:?}");
            assert_eq!(*sections.last().unwrap() as u8, chart_places(&pes)[1]);
        }
        // And so every color there is, a step of five apart.
        let steps = || (0..=255u8).step_by(5);
        for r in steps() {
            for g in steps() {
                for b in steps() {
                    let place = pec::write_block(&sewn_in(&[Color::rgb(r, g, b)]))[49];
                    assert!((1..=61).contains(&place), "({r}, {g}, {b}) is written as entry {place}");
                }
            }
        }
    }

    /// Each of the chart's 61 threads is written as itself, and read
    /// back in its own color.
    #[test]
    fn every_thread_of_brothers_chart_is_written_as_itself_and_read_back_in_its_color() {
        let colors: Vec<Color> = PEC_THREADS[..PEC_SEWN].iter().map(|(_, color)| *color).collect();
        let stream = sewn_in(&colors);
        let own: Vec<u8> = (1..=61).collect();
        let pes = write(&stream).unwrap();
        assert_eq!(chart_places(&pes), own);
        assert_eq!(read(&pes).unwrap().colors, colors);
        let mut sections = section_places(&pes);
        sections.dedup();
        assert_eq!(sections, (1..=61).collect::<Vec<u16>>());
        let pec = pec::write_file(&stream);
        assert_eq!(chart_places(&pec), own);
        assert_eq!(pec::read_file(&pec).unwrap().colors, colors);
    }

    /// A file that does use the chart's last three entries (an appliqué
    /// made by Brother's own software) opens as before: each of those
    /// blocks in the color the chart shows its mark in.
    #[test]
    fn a_file_that_uses_brothers_applique_marks_opens_with_each_in_its_marks_color() {
        let stream = sewn_in(&[
            Color::BLACK,
            Color::rgb(237, 23, 31),
            Color::rgb(10, 85, 163),
            Color::BLACK,
        ]);
        for format in [Format::Pes, Format::Pec] {
            let plain = written_as(&stream, format);
            assert_eq!(chart_places(&plain), [20, 5, 2, 20]);
            let mut marked = plain.clone();
            let block = block_at(&marked);
            marked[block + 50..block + 53].copy_from_slice(&[62, 63, 64]);
            let read = crate::formats::read_stream(&marked, format).unwrap();
            assert_eq!(read.colors, [Color::BLACK, MARKS[0], MARKS[1], MARKS[2]], "{format:?}");
            let plain = crate::formats::read_stream(&plain, format).unwrap();
            assert_eq!(read.commands, plain.commands, "{format:?}");
            assert!(!read.cut_short);
        }
    }

    /// The engine writes version 1, which lists no threads: what the
    /// user's machine is sent. A design's spools change nothing in it,
    /// and it's read with none, as before.
    #[test]
    fn a_file_of_version_1_names_no_spool_and_is_written_as_before() {
        use crate::formats::testing::sample;
        use crate::model::Lock;
        let mut named = sample();
        for block in &mut named.blocks {
            block.spool = Some(spool("Madeira Polyneon", "1990", "Pink Rose"));
        }
        let bytes = crate::formats::write(&named, Format::Pes, Lock::default()).unwrap();
        assert_eq!(&bytes[..8], b"#PES0001");
        assert_eq!(
            bytes,
            crate::formats::write(&sample(), Format::Pes, Lock::default()).unwrap()
        );
        assert!(spools_read(&bytes).iter().all(Option::is_none));
    }
}
