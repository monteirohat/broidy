//! Getting designs in and out of the engine other than as its own file:
//! a machine file opened as a design, an SVG drawing brought in as
//! objects ([`svg`]), and SVG pictures of a design and of its stitches.

pub mod svg;
pub mod worksheet;

pub use svg::{Imported, Place, SvgError, SvgOptions, design_from_svg, import_svg};
pub use worksheet::{Worksheet, worksheet};

use crate::formats::{self, Format, ReadError};
use crate::geom::{Path, Point, Rect};
use crate::model::{Color, Design, Hoop, Object, Stitch};
use crate::plan::StitchPlan;
use std::fmt::Write as _;

/// A stitch plan as a design: each run an object whose every point is a
/// needle point, in the plan's threads and order, centred in the
/// smallest of the usual hoops that holds it.
///
/// This is how a machine file is opened for editing. What it was drawn
/// from can't be had back: only its stitches.
pub fn design_from_plan(plan: &StitchPlan) -> Design {
    let mut design = Design::new(plan.name.clone());
    let bounds = plan.bounds();
    let center = bounds.center();
    // Ties are in the file already; a design reads as it's sewn.
    design.settings.lock = crate::model::Lock::NONE;
    design.settings.remove_overlaps = false;
    design.settings.min_stitch = 0.0;
    let fits = |h: &&Hoop| h.width >= bounds.width() && h.height >= bounds.height();
    design.hoop = Hoop::SIZES
        .iter()
        .find(fits)
        .copied()
        .unwrap_or(Hoop::new(bounds.width().ceil(), bounds.height().ceil()));
    for (b, block) in plan.blocks.iter().enumerate() {
        for run in &block.runs {
            let points: Vec<Point> = run.points.iter().map(|&p| p - center).collect();
            let mut object = Object::new(Path::polyline(&points, false), Stitch::Manual, block.color);
            // The file cut the thread here, wherever the next run starts.
            object.trim_after = true;
            design.add(object);
        }
        // A stop that isn't a change of thread has to be said.
        if plan.blocks.get(b + 1).is_some_and(|next| next.stop_before)
            && let Some(object) = design.objects.last_mut()
        {
            object.stop_after = true;
        }
    }
    design
}

/// Opens a machine file as a design. The format is told by the file's
/// extension.
pub fn open_machine_file(bytes: &[u8], extension: &str) -> Result<Design, ReadError> {
    let format = Format::from_extension(extension).ok_or(ReadError::NotThisFormat)?;
    Ok(design_from_plan(&formats::read(bytes, format)?))
}

fn num(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() {
        "0".into()
    } else {
        s.into()
    }
}

fn svg_open(out: &mut String, view: Rect) {
    let (w, h) = (view.width(), view.height());
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}mm" height="{}mm" viewBox="{} {} {} {}">"#,
        num(w),
        num(h),
        num(view.min.x),
        num(view.min.y),
        num(w),
        num(h)
    );
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A picture of a plan's stitches: each run a line in its thread's
/// color, thread-thin, on a page the size of the hoop.
pub fn plan_to_svg(plan: &StitchPlan, hoop: Hoop) -> String {
    plan_picture(plan, hoop.rect())
}

/// [`plan_to_svg`], of the part of the cloth `view` takes in.
fn plan_picture(plan: &StitchPlan, view: Rect) -> String {
    let mut out = String::new();
    svg_open(&mut out, view);
    for block in &plan.blocks {
        let _ = writeln!(
            out,
            r#"<g fill="none" stroke="{}" stroke-width="0.3" stroke-linecap="round" stroke-linejoin="round">"#,
            block.color.to_hex()
        );
        for run in &block.runs {
            let mut d = String::new();
            for (i, p) in run.points.iter().enumerate() {
                let _ = write!(d, "{}{} {}", if i == 0 { "M" } else { " L" }, num(p.x), num(p.y));
            }
            let _ = writeln!(out, r#"<path d="{d}"/>"#);
        }
        out.push_str("</g>\n");
    }
    out.push_str("</svg>\n");
    out
}

/// A picture of a design as it's drawn: each object's outline, filled or
/// stroked in its thread as its kind of stitch covers an area or follows
/// a line. For other programs to open; the design file is what keeps
/// stitch settings.
pub fn design_to_svg(design: &Design) -> String {
    let mut out = String::new();
    svg_open(&mut out, design.hoop.rect());
    if !design.name.is_empty() {
        let _ = writeln!(out, "<title>{}</title>", escape(&design.name));
    }
    for object in design.sewn() {
        let color: Color = object.thread;
        let paint = match &object.stitch {
            Stitch::Satin(s) if !object.stitch.covers_area() => {
                format!(
                    r#"fill="none" stroke="{}" stroke-width="{}" stroke-linejoin="round""#,
                    color.to_hex(),
                    num(s.width)
                )
            }
            _ if object.stitch.covers_area() => {
                let rule = match object.fill_rule {
                    crate::geom::FillRule::NonZero => "nonzero",
                    crate::geom::FillRule::EvenOdd => "evenodd",
                };
                format!(r#"fill="{}" fill-rule="{rule}""#, color.to_hex())
            }
            _ => format!(
                r#"fill="none" stroke="{}" stroke-width="0.4" stroke-linejoin="round""#,
                color.to_hex()
            ),
        };
        let name = if object.name.is_empty() {
            String::new()
        } else {
            format!(r#" id="{}""#, escape(&object.name))
        };
        let _ = writeln!(out, r#"<path{name} d="{}" {paint}/>"#, object.path.to_svg(3));
    }
    out.push_str("</svg>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;
    use crate::model::{FillStitch, Lock, RunStitch, SatinStitch};
    use crate::plan::plan;

    fn sample() -> Design {
        let mut d = Design::new("A & B");
        d.add(
            Object::new(
                Path::rect(Rect::new(pt(-20.0, -10.0), pt(0.0, 5.0))),
                Stitch::Fill(FillStitch::default()),
                Color::rgb(200, 0, 0),
            )
            .named("box"),
        );
        let mut stop = Object::new(
            Path::line(pt(5.0, -10.0), pt(25.0, -10.0)),
            Stitch::Satin(SatinStitch::of_width(3.0)),
            Color::rgb(200, 0, 0),
        );
        stop.stop_after = true;
        d.add(stop);
        d.add(Object::new(
            Path::line(pt(5.0, 10.0), pt(25.0, 10.0)),
            Stitch::Run(RunStitch::default()),
            Color::rgb(200, 0, 0),
        ));
        d.add(Object::new(
            Path::line(pt(-20.0, 20.0), pt(25.0, 20.0)),
            Stitch::Run(RunStitch::default()),
            Color::BLACK,
        ));
        d
    }

    #[test]
    fn a_machine_file_opens_as_a_design_that_sews_the_same() {
        let first = plan(&sample());
        for format in Format::ALL {
            let bytes = formats::write(&first, format, Lock::NONE);
            let design = open_machine_file(&bytes, format.extension()).unwrap();
            assert!(design.objects.iter().all(|o| o.stitch == Stitch::Manual));
            let again = plan(&design);
            // The same blocks, runs and needle points, moved to the hoop's middle.
            assert_eq!(again.blocks.len(), first.blocks.len(), "{format:?}");
            // A file that names no threads says a stop as a change of thread.
            let pauses = |p: &StitchPlan| p.stats().stops + p.stats().color_changes;
            assert_eq!(pauses(&again), pauses(&first), "{format:?}");
            if format.keeps_colors() {
                assert_eq!(again.stats().stops, first.stats().stops, "{format:?}");
            }
            let shift = first.bounds().center();
            for (a, b) in first.runs().zip(again.runs()) {
                assert_eq!(a.points.len(), b.points.len(), "{format:?}");
                for (p, q) in a.points.iter().zip(&b.points) {
                    assert!((*p - shift).distance(*q) < 0.08, "{format:?}: {p:?} {q:?}");
                }
            }
            assert!(design.hoop.width >= again.bounds().width());
        }
        assert_eq!(open_machine_file(b"", "txt"), Err(ReadError::NotThisFormat));
    }

    #[test]
    fn pictures_are_well_formed() {
        let d = sample();
        let drawn = design_to_svg(&d);
        assert!(drawn.starts_with(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="-50 -50 100 100">"#
        ));
        assert!(drawn.contains("<title>A &amp; B</title>"));
        assert!(drawn.contains(
            r##"<path id="box" d="M -20 -10 L 0 -10 L 0 5 L -20 5 Z" fill="#c80000" fill-rule="nonzero"/>"##
        ));
        assert!(drawn.contains(r##"stroke="#c80000" stroke-width="3""##));
        assert_eq!(drawn.matches("<path").count(), 4);
        let sewn = plan_to_svg(&plan(&d), d.hoop);
        assert_eq!(sewn.matches("<g ").count(), 3);
        assert_eq!(sewn.matches("<path").count(), plan(&d).runs().count());
        assert!(sewn.trim_end().ends_with("</svg>"));
    }
}
