//! BERNINA's thread list (`.inf`): the file that goes beside an `.exp`
//! on the USB stick. An EXP says nothing of its threads; the machine
//! shows the colors it finds here.
//!
//! Big-endian. A header of three 32-bit numbers (1, 8, and how many
//! bytes follow), the number of threads, then for each thread: the
//! length of its record, its place from 0, its color as red, green and
//! blue, its needle (its place from 1), and two texts each ended by a
//! zero byte, what it's called and whose chart it's from.
//!
//! The layout is the one pyembroidery writes
//! (<https://github.com/EmbroidePy/pyembroidery>, MIT, Copyright (c)
//! 2018 Tatarize).

use super::{Bytes, ReadError};
use crate::model::Color;
use crate::plan::StitchPlan;
use crate::threads::Chart;

/// One thread of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub color: Color,
    pub name: String,
    /// The maker's chart the name is from.
    pub chart: String,
}

/// The threads of a design, in the order they're sewn, each named for
/// the thread of `chart` nearest it (None: "Color 1", "Color 2"…).
pub fn list(colors: &[Color], chart: Option<Chart>) -> Vec<Listed> {
    colors
        .iter()
        .enumerate()
        .map(|(k, &color)| match chart {
            Some(chart) => {
                let (thread, _) = chart.nearest(color);
                Listed {
                    color,
                    name: match thread.number {
                        Some(number) => format!("{number} {}", thread.name),
                        None => thread.name.to_string(),
                    },
                    chart: chart.name().to_string(),
                }
            }
            None => Listed {
                color,
                name: format!("Color {}", k + 1),
                chart: "Unknown".to_string(),
            },
        })
        .collect()
}

/// The threads of a plan, in the order they're sewn: each as the design
/// names its spool, and otherwise as [`list`] would name it. One for
/// each part the EXP beside it has: a stop is written there as a change
/// of thread, so the part after one is listed too, in the thread it
/// goes on in, and the list stays in step with the file.
pub fn threads(plan: &StitchPlan, chart: Option<Chart>) -> Vec<Listed> {
    let blocks: Vec<_> = plan.blocks.iter().collect();
    let colors: Vec<Color> = blocks.iter().map(|b| b.color).collect();
    let mut listed = list(&colors, chart);
    for (thread, block) in listed.iter_mut().zip(blocks) {
        let Some(spool) = &block.spool else { continue };
        let name = [spool.number.trim(), spool.name.trim()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if !name.is_empty() {
            thread.name = name;
            thread.chart = if spool.chart.trim().is_empty() {
                "Unknown".to_string()
            } else {
                spool.chart.trim().to_string()
            };
        }
    }
    listed
}

pub fn write(threads: &[Listed]) -> Vec<u8> {
    // (The texts in the plain letters a machine's screen has.)
    let plain = |s: &str| -> Vec<u8> { s.bytes().filter(|b| (0x20..0x7F).contains(b)).take(60).collect() };
    let mut body: Vec<u8> = Vec::new();
    body.extend((threads.len() as u32).to_be_bytes());
    for (k, t) in threads.iter().enumerate() {
        let (name, chart) = (plain(&t.name), plain(&t.chart));
        body.extend(((11 + name.len() + chart.len()) as u16).to_be_bytes());
        body.extend((k as u16).to_be_bytes());
        body.extend([t.color.r, t.color.g, t.color.b]);
        body.extend((k as u16 + 1).to_be_bytes());
        body.extend(name);
        body.push(0);
        body.extend(chart);
        body.push(0);
    }
    let mut out = Vec::with_capacity(body.len() + 12);
    out.extend(1u32.to_be_bytes());
    out.extend(8u32.to_be_bytes());
    out.extend((body.len() as u32).to_be_bytes());
    out.extend(body);
    out
}

pub fn read(bytes: &[u8]) -> Result<Vec<Listed>, ReadError> {
    let mut r = Bytes::new(bytes);
    if (r.u32_be()?, r.u32_be()?) != (1, 8) {
        return Err(ReadError::NotThisFormat);
    }
    r.skip(4)?;
    let count = r.u32_be()? as usize;
    // (Each thread takes at least 11 bytes: a count past what the file
    // could hold is a damaged file, not an order for that much memory.)
    if count > r.left() / 11 {
        return Err(ReadError::Malformed("more threads than the file has room for"));
    }
    let mut threads = Vec::with_capacity(count);
    for _ in 0..count {
        let len = r.u16_be()? as usize;
        let record = r.take(
            len.checked_sub(2)
                .ok_or(ReadError::Malformed("a thread of no length"))?,
        )?;
        if record.len() < 9 {
            return Err(ReadError::Malformed("a thread cut short"));
        }
        let color = Color::rgb(record[2], record[3], record[4]);
        let mut texts = record[7..]
            .split(|&b| b == 0)
            .map(|t| String::from_utf8_lossy(t).into_owned());
        threads.push(Listed {
            color,
            name: texts.next().unwrap_or_default(),
            chart: texts.next().unwrap_or_default(),
        });
    }
    Ok(threads)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_is_written_as_the_format_lays_it_out() {
        let threads = list(&[Color::rgb(237, 23, 31), Color::BLACK], None);
        let bytes = write(&threads);
        #[rustfmt::skip]
        let want: Vec<u8> = [
            &[0, 0, 0, 1, 0, 0, 0, 8, 0, 0, 0, 54, 0, 0, 0, 2][..],
            &[0, 25, 0, 0, 237, 23, 31, 0, 1], b"Color 1\0Unknown\0",
            &[0, 25, 0, 1, 0, 0, 0, 0, 2], b"Color 2\0Unknown\0",
        ]
        .concat();
        assert_eq!(bytes, want);
        assert_eq!(read(&bytes).unwrap(), threads);
    }

    #[test]
    fn threads_can_be_named_from_a_makers_chart() {
        let threads = list(&[Color::rgb(237, 23, 31), Color::BLACK], Some(Chart::Brother));
        assert_eq!(threads[0].name, "800 Red");
        assert_eq!(threads[1].name, "900 Black");
        assert_eq!(threads[0].chart, "Brother Embroidery");
        assert_eq!(read(&write(&threads)).unwrap(), threads);
    }

    #[test]
    fn a_plans_threads_are_named_as_the_design_names_them() {
        let mut plan = crate::formats::testing::sample();
        plan.blocks[0].spool = Some(crate::model::Spool {
            chart: "Madeira Polyneon".into(),
            number: "1839".into(),
            name: String::new(),
        });
        let listed = threads(&plan, Some(Chart::Brother));
        // One for each part the EXP has, the part after a stop too (it
        // listed one fewer, and every thread after a stop was the one
        // before's on the machine).
        let stops = plan.blocks.iter().filter(|block| block.stop_before).count();
        assert!(stops > 0);
        assert_eq!(listed.len(), plan.blocks.len());
        let exp = crate::formats::write(&plan, crate::formats::Format::Exp, crate::model::Lock::NONE).unwrap();
        let parts = crate::formats::read(&exp, crate::formats::Format::Exp)
            .unwrap()
            .blocks
            .len();
        assert_eq!(listed.len(), parts);
        for (thread, block) in listed.iter().zip(&plan.blocks) {
            assert_eq!(thread.color, block.color);
        }
        assert_eq!(
            (listed[0].name.as_str(), listed[0].chart.as_str()),
            ("1839", "Madeira Polyneon")
        );
        assert_eq!(listed[1].chart, "Brother Embroidery");
        assert_eq!(read(&write(&listed)).unwrap(), listed);
    }

    #[test]
    fn what_isnt_a_thread_list_is_refused() {
        assert_eq!(read(b"not an inf file at all"), Err(ReadError::NotThisFormat));
        assert_eq!(read(&[0, 0, 0, 1]), Err(ReadError::Truncated));
        let mut huge = write(&list(&[Color::BLACK], None));
        huge[12..16].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(matches!(read(&huge), Err(ReadError::Malformed(_))));
        let whole = write(&list(&[Color::BLACK, Color::WHITE], None));
        for cut in 0..whole.len() {
            let _ = read(&whole[..cut]);
        }
    }
}
