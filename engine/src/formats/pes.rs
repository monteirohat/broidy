//! Brother PES, written as version 1 and read in any.
//!
//! Two designs in one file: first the design as Brother's own software
//! keeps it (the needle points as lists, a thread to each), then the
//! PEC block a machine sews from (see [`super::pec`]). The file starts
//! by saying where the second begins, and that's nearly all a machine or
//! this engine needs to read one. From version 5 on, the first part also
//! lists the threads in the colors the design was made in, where the PEC
//! block can only give the nearest of Brother's 64.
//!
//! A file cut short in the PEC block's stitches is read as far as they
//! go, as a PEC is. One cut before them (in the first part, which this
//! engine reads only for its threads, or in the block's header) has
//! nothing that can be placed, and is refused.

use super::palettes::{PEC_THREADS, places};
use super::pec;
use super::stream::{Op, Stream};
use super::{Bytes, ReadError, WriteError};
use crate::model::Color;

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
    let threads = places(&PEC_THREADS, &stream.colors);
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
    pec::read_block(bytes.get(pec_at..).ok_or(ReadError::Truncated)?, &listed)
}

/// The threads the first part of a PES file of version 5 or later lists
/// (`head`: the file up to its PEC block). None when the file is older,
/// when the part keeps something this engine doesn't read ahead of its
/// threads, or when it's cut short.
fn listed_threads(head: &[u8]) -> Option<Vec<Color>> {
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
    // A text: its length in a byte, then its letters.
    let text = |r: &mut Bytes| -> Result<String, ReadError> {
        let length = r.u8()? as usize;
        Ok(String::from_utf8_lossy(r.take(length)?).into_owned())
    };
    let read = |r: &mut Bytes| -> Result<Option<Vec<Color>>, ReadError> {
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
            text(r)?;
            let rgb = r.take(3)?;
            r.skip(5)?;
            for _ in 0..3 {
                text(r)?;
            }
            threads.push(Color::rgb(rgb[0], rgb[1], rgb[2]));
        }
        Ok(Some(threads))
    };
    read(&mut r).ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::Format;
    use crate::formats::stream::Command;
    use crate::formats::testing::round_trip;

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

    /// A version 6 file of `stream`, its first part listing `threads`.
    fn version_6(stream: &Stream, threads: &[Color]) -> Vec<u8> {
        let mut out = b"#PES0060".to_vec();
        out.extend([0u8; 8]);
        let text = |out: &mut Vec<u8>, text: &str| {
            out.push(text.len() as u8);
            out.extend(text.bytes());
        };
        // A name, and no category, author, keywords or notes.
        text(&mut out, "Test");
        out.extend([0u8; 4]);
        out.extend([0u8; 36]);
        // No picture.
        text(&mut out, "");
        out.extend([0u8; 24]);
        // No fill patterns, motifs or feathered edges.
        out.extend([0u8; 6]);
        out.extend((threads.len() as u16).to_le_bytes());
        for (i, thread) in threads.iter().enumerate() {
            text(&mut out, &format!("{}", 1100 + i));
            out.extend([thread.r, thread.g, thread.b]);
            out.extend([0u8; 5]);
            for said in ["Light Blue", "Madeira", "Rayon 40"] {
                text(&mut out, said);
            }
        }
        let at = out.len() as u32;
        out[8..12].copy_from_slice(&at.to_le_bytes());
        out.extend(pec::write_block(stream));
        out
    }

    /// A stitch in each of `colors`, a thread change between them.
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
            commands.push(Command {
                op: Op::Stitch,
                x: i * 10 + 5,
                y: 0,
            });
        }
        commands.push(Command {
            op: Op::End,
            x: colors.len() as i32 * 10 - 5,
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
    }
}
