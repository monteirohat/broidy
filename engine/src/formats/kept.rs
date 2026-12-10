//! A stitch plan kept as a file: every needle point as it was planned,
//! with whose stitches they are, so a plan can be put away and sewn or
//! looked at later without the design, its fonts or its pictures.
//!
//! A machine file keeps less: its points are to the tenth of a
//! millimetre, and it doesn't say which object a stitch is of, nor
//! which are underlay.
//!
//! The file is `BROIDYPLAN`, a version byte, and then, numbers
//! little-endian: the plan's name; its blocks, each a color, whether
//! the machine only pauses before it, its spool where it has one, and
//! its runs; each run whether it's carried to, its points (x and y as
//! 64-bit floats, mm) and its spans (start, object, layer); and the
//! planner's notes. Counts are 32 bits, and a string is its length in
//! bytes and then its UTF-8.

use super::{Bytes, ReadError};
use crate::geom::Point;
use crate::model::{Color, ObjectId, Spool};
use crate::plan::{ColorBlock, Note, Run, Span, StitchPlan};
use crate::stitch::Layer;

const MAGIC: &[u8] = b"BROIDYPLAN";
const VERSION: u8 = 1;
/// The most needle points a plan file may hold, and the furthest from
/// the middle of the hoop one may be, mm: past these it's damaged.
const MOST_POINTS: usize = 5_000_000;
const FURTHEST: f64 = 100_000.0;
/// The longest a name, a spool's words or a note may be, bytes.
const LONGEST_TEXT: usize = 1 << 20;

fn count(out: &mut Vec<u8>, n: usize) {
    out.extend(u32::try_from(n).unwrap_or(u32::MAX).to_le_bytes());
}

fn text(out: &mut Vec<u8>, s: &str) {
    count(out, s.len());
    out.extend(s.as_bytes());
}

/// A plan as the bytes of a plan file.
pub fn write_plan(plan: &StitchPlan) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.push(VERSION);
    text(&mut out, &plan.name);
    count(&mut out, plan.blocks.len());
    for block in &plan.blocks {
        out.extend([block.color.r, block.color.g, block.color.b]);
        out.push(u8::from(block.stop_before) | u8::from(block.spool.is_some()) << 1 | u8::from(block.stop_asked) << 2);
        if let Some(spool) = &block.spool {
            text(&mut out, &spool.chart);
            text(&mut out, &spool.number);
            text(&mut out, &spool.name);
        }
        count(&mut out, block.runs.len());
        for run in &block.runs {
            out.push(u8::from(run.carried));
            count(&mut out, run.points.len());
            for p in &run.points {
                out.extend(p.x.to_le_bytes());
                out.extend(p.y.to_le_bytes());
            }
            count(&mut out, run.spans.len());
            for span in &run.spans {
                count(&mut out, span.start);
                out.extend(span.object.0.to_le_bytes());
                out.push(match span.layer {
                    Layer::Underlay => 0,
                    Layer::Top => 1,
                    Layer::Travel => 2,
                });
            }
        }
    }
    count(&mut out, plan.notes.len());
    for note in &plan.notes {
        out.extend(note.object.0.to_le_bytes());
        text(&mut out, &note.message);
    }
    out
}

/// A plan file's plan.
pub fn read_plan(bytes: &[u8]) -> Result<StitchPlan, ReadError> {
    let mut file = Bytes::new(bytes);
    if file.take(MAGIC.len()).ok() != Some(MAGIC) {
        return Err(ReadError::NotThisFormat);
    }
    if file.u8()? != VERSION {
        return Err(ReadError::Malformed("a plan file of another version"));
    }
    // (Nothing can be more of than there are bytes left to say it in.)
    fn count(file: &mut Bytes, each: usize) -> Result<usize, ReadError> {
        let n = file.u32_le()? as usize;
        if n.saturating_mul(each.max(1)) > file.left() {
            return Err(ReadError::Truncated);
        }
        Ok(n)
    }
    fn text(file: &mut Bytes) -> Result<String, ReadError> {
        let n = count(file, 1)?;
        if n > LONGEST_TEXT {
            return Err(ReadError::Malformed("a text too long"));
        }
        String::from_utf8(file.take(n)?.to_vec()).map_err(|_| ReadError::Malformed("a text that isn't text"))
    }
    fn long(file: &mut Bytes) -> Result<[u8; 8], ReadError> {
        file.take(8)?.try_into().map_err(|_| ReadError::Truncated)
    }
    let name = text(&mut file)?;
    let mut blocks = Vec::new();
    let mut points_in_all = 0usize;
    for _ in 0..count(&mut file, 8)? {
        let rgb = file.take(3)?;
        let color = Color::rgb(rgb[0], rgb[1], rgb[2]);
        let flags = file.u8()?;
        let spool = match flags & 2 != 0 {
            true => Some(Spool {
                chart: text(&mut file)?,
                number: text(&mut file)?,
                name: text(&mut file)?,
            }),
            false => None,
        };
        let mut runs = Vec::new();
        for _ in 0..count(&mut file, 9)? {
            let carried = file.u8()? != 0;
            let n = count(&mut file, 16)?;
            points_in_all += n;
            if points_in_all > MOST_POINTS {
                return Err(ReadError::Malformed("more stitches than a plan holds"));
            }
            let mut points = Vec::with_capacity(n);
            for _ in 0..n {
                let p = Point::new(
                    f64::from_le_bytes(long(&mut file)?),
                    f64::from_le_bytes(long(&mut file)?),
                );
                if !(p.is_finite() && p.x.abs() <= FURTHEST && p.y.abs() <= FURTHEST) {
                    return Err(ReadError::Malformed("a stitch that's nowhere"));
                }
                points.push(p);
            }
            let mut spans = Vec::new();
            for _ in 0..count(&mut file, 13)? {
                let start = file.u32_le()? as usize;
                let object = ObjectId(u64::from_le_bytes(long(&mut file)?));
                let layer = match file.u8()? {
                    0 => Layer::Underlay,
                    1 => Layer::Top,
                    2 => Layer::Travel,
                    _ => return Err(ReadError::Malformed("a kind of stitch there isn't")),
                };
                // (In order, and within the run.)
                if start > n || spans.last().is_some_and(|before: &Span| before.start > start) {
                    return Err(ReadError::Malformed("stitches out of order"));
                }
                spans.push(Span { start, object, layer });
            }
            runs.push(Run { points, spans, carried });
        }
        blocks.push(ColorBlock {
            color,
            spool,
            stop_before: flags & 1 != 0,
            // (A stop the machine makes was asked for, whatever the file says.)
            stop_asked: flags & 0b101 != 0,
            runs,
        });
    }
    let mut notes = Vec::new();
    for _ in 0..count(&mut file, 12)? {
        notes.push(Note {
            object: ObjectId(u64::from_le_bytes(long(&mut file)?)),
            message: text(&mut file)?,
        });
    }
    Ok(StitchPlan { name, blocks, notes })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::testing::sample;

    #[test]
    fn a_plan_kept_as_a_file_is_the_plan_it_was() {
        let mut plan = sample();
        plan.name = "Maçã".into();
        plan.blocks[0].spool = Some(Spool {
            chart: "Madeira Polyneon".into(),
            number: "1839".into(),
            name: String::new(),
        });
        plan.blocks[1].runs[0].carried = true;
        plan.notes.push(Note {
            object: ObjectId(7),
            message: "said".into(),
        });
        let file = write_plan(&plan);
        assert!(file.starts_with(b"BROIDYPLAN\x01"));
        assert_eq!(read_plan(&file), Ok(plan));
        assert_eq!(
            read_plan(&write_plan(&StitchPlan::default())),
            Ok(StitchPlan::default())
        );
    }

    #[test]
    fn a_file_thats_no_plan_or_a_damaged_one_is_said() {
        let file = write_plan(&sample());
        assert_eq!(read_plan(b"#PES0001"), Err(ReadError::NotThisFormat));
        assert_eq!(read_plan(b""), Err(ReadError::NotThisFormat));
        assert_eq!(read_plan(&file[..file.len() / 2]), Err(ReadError::Truncated));
        let mut later = file.clone();
        later[MAGIC.len()] = 9;
        assert!(matches!(read_plan(&later), Err(ReadError::Malformed(_))));
        // A count of more than the file could hold isn't believed.
        let mut many = MAGIC.to_vec();
        many.extend([VERSION, 0, 0, 0, 0, 255, 255, 255, 255]);
        assert_eq!(read_plan(&many), Err(ReadError::Truncated));
        // Nor a stitch that's nowhere.
        let mut plan = sample();
        plan.blocks[0].runs[0].points[1].x = f64::NAN;
        assert!(matches!(read_plan(&write_plan(&plan)), Err(ReadError::Malformed(_))));
    }
}
