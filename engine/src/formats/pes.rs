//! Brother PES, version 1.
//!
//! Two designs in one file: first the design as Brother's own software
//! keeps it (the needle points as lists, a thread to each), then the
//! PEC block a machine sews from (see [`super::pec`]). The file starts
//! by saying where the second begins, and that's all a machine or this
//! engine needs to read one.

use super::palettes::{PEC_THREADS, places};
use super::pec;
use super::stream::{Op, Stream};
use super::{Bytes, ReadError};

const MAGIC: &[u8; 8] = b"#PES0001";

pub fn write(stream: &Stream) -> Vec<u8> {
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
        design(&mut out, stream, &u16le, &i16le);
    }
    let pec_at = out.len() as u32;
    out[8..12].copy_from_slice(&pec_at.to_le_bytes());
    out.extend(pec::write_block(stream));
    out
}

/// The design as Brother's software keeps it.
fn design(out: &mut Vec<u8>, stream: &Stream, u16le: &dyn Fn(&mut Vec<u8>, u16), i16le: &dyn Fn(&mut Vec<u8>, i32)) {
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
        u16le(out, points.len().min(u16::MAX as usize) as u16);
        for &(x, y) in points.iter().take(u16::MAX as usize) {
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
    pec::read_block(bytes.get(pec_at..).ok_or(ReadError::Truncated)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::Format;
    use crate::formats::testing::round_trip;

    #[test]
    fn the_file_points_at_its_pec_block() {
        let (written, read) = round_trip(Format::Pes);
        let bytes = write(&written);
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
        let bytes = write(&written);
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
}
