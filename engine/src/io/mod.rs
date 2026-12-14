//! Getting designs in and out of the engine: a design's own file, which
//! is an SVG ([`design_to_svg`], [`design_from_svg`]); any other SVG
//! drawing brought in as objects ([`svg`]); a machine file opened as a
//! design; and an SVG picture of a plan's stitches.

mod bundle;
mod cse;
mod names;
mod pdf;
pub mod sizes;
pub mod svg;
pub mod worksheet;
pub mod zip;

pub use bundle::{Bundle, bundle};
pub use cse::read_cse;
pub use svg::{Imported, Place, SvgError, SvgOptions, add_svg, design_from_svg, import_svg, is_design_svg, is_svg};
pub use worksheet::{Job, Paper, Worksheet, proof, worksheet, worksheet_pdf};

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

/// The extensions of the files [`open_machine_file`] reads, lower case,
/// without the dot: for an app to offer them, and to pick them out of a
/// folder.
pub fn machine_file_extensions() -> Vec<&'static str> {
    Format::ALL.into_iter().map(Format::extension).chain(["cse"]).collect()
}

/// Opens a machine file as a design. The format is told by the file's
/// extension: a machine format's, or `cse` (see [`read_cse`], which
/// also says what was lost in the reading).
pub fn open_machine_file(bytes: &[u8], extension: &str) -> Result<Design, ReadError> {
    if extension.trim_start_matches('.').eq_ignore_ascii_case("cse") {
        return Ok(design_from_plan(&read_cse(bytes)?.0));
    }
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

/// Text as it's written in XML: what would be read as markup spelled
/// out, and what no XML may hold left out (a control character, which
/// a name can come by from a drawing, an agent or a paste: one in a
/// file would leave it a file nothing opens).
fn escape(text: &str) -> String {
    let held = |c: &char| matches!(*c, '\t' | '\n' | '\r' | ' '..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..);
    let mut out = String::with_capacity(text.len());
    for c in text.chars().filter(held) {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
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

/// The attribute a design saved as an SVG keeps itself in: on the
/// drawing, everything about the design but its objects; on each
/// object's shape, everything about the object but its outline. (As
/// they are in a design file: see [`Design::to_json`].)
pub(crate) const KEPT: &str = "data-broidy";

/// The name a design's picture has in its SVG.
pub(crate) fn picture_name(id: u64) -> String {
    format!("picture-{id}")
}

/// A design as an SVG: the file a design is worked on in.
///
/// It's a drawing any program opens: each object's outline, filled or
/// stroked in its thread as its kind of stitch covers an area or
/// follows a line, on a page that's the hoop, and named for how it's
/// sewn (`leaf_fill_a=45_s=0.35`), a photo's picture over its frame,
/// and under it all the pictures it's drawn over. And it's the whole
/// design:
/// [`design_from_svg`] reads it back as it was, its lettering still
/// words and its photos still pictures, with what's hidden, its layers
/// and groups, its cloth and its settings. Outlines are kept to the ten
/// thousandth of a millimetre.
///
/// A shape redrawn in another program is that object's new outline, and
/// one renamed there is sewn as its new name says. A program that
/// doesn't keep what it doesn't know leaves the drawing and its names:
/// then each object is what its name says, and no more.
pub fn design_to_svg(design: &Design) -> String {
    let mut out = String::new();
    let (w, h) = (design.hoop.width, design.hoop.height);
    let object_of = |of: serde_json::Result<serde_json::Value>| match of {
        Ok(serde_json::Value::Object(kept)) => kept,
        _ => serde_json::Map::new(),
    };
    let text = |kept: serde_json::Map<String, serde_json::Value>| escape(&serde_json::Value::Object(kept).to_string());
    // The design but for its objects, which are the shapes, and its
    // pictures' files, which are the pictures drawn.
    let mut whole = object_of(serde_json::to_value(design));
    whole.remove("objects");
    let mut pictures: Vec<(u64, String)> = Vec::new();
    for picture in whole
        .get_mut("images")
        .and_then(|i| i.as_array_mut())
        .into_iter()
        .flatten()
    {
        let id = picture.get("id").and_then(|id| id.as_u64());
        let file = picture.as_object_mut().and_then(|p| p.remove("data"));
        if let (Some(id), Some(serde_json::Value::String(file))) = (id, file) {
            pictures.push((id, file));
        }
    }
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{0}mm" height="{1}mm" viewBox="{2} {3} {0} {1}" xmlns:xlink="http://www.w3.org/1999/xlink" {KEPT}="{4}">"#,
        num(w),
        num(h),
        num(-w / 2.0),
        num(-h / 2.0),
        text(whole),
    );
    if !design.name.is_empty() {
        let _ = writeln!(out, "<title>{}</title>", escape(&design.name));
    }
    // Each picture once, a unit square to be laid over its photo's frame.
    if !pictures.is_empty() {
        out.push_str("<defs>\n");
        for (id, file) in &pictures {
            let kind = match file.as_bytes() {
                [b'i', b'V', b'B', b'O', b'R', ..] => "png",
                [b'R', b'0', b'l', b'G', b'O', b'D', ..] => "gif",
                [b'Q', b'k', ..] => "bmp",
                _ => "jpeg",
            };
            let _ = writeln!(
                out,
                r#"<image id="{}" width="1" height="1" preserveAspectRatio="none" xlink:href="data:image/{kind};base64,{file}"/>"#,
                picture_name(*id),
            );
        }
        out.push_str("</defs>\n");
    }
    // (As fine as the outlines are written.)
    let fine = |v: f64| {
        let s = format!("{v:.4}");
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if s == "-0" { "0".to_string() } else { s.to_string() }
    };
    // The pictures laid on the page to draw over, under everything.
    for reference in &design.references {
        if !pictures.iter().any(|(id, _)| *id == reference.image.0) {
            continue;
        }
        let place: [f64; 6] = reference.place.into();
        let visible = if reference.hidden {
            r#" visibility="hidden""#
        } else {
            ""
        };
        let _ = writeln!(
            out,
            r##"<use id="reference-{}" xlink:href="#{}" transform="matrix({})" opacity="{}"{visible} {KEPT}="{{}}"/>"##,
            reference.id.0,
            picture_name(reference.image.0),
            place.map(fine).join(" "),
            fine(reference.strength),
        );
    }
    let mut shown = 0;
    let mut names: Vec<String> = Vec::new();
    for object in &design.objects {
        let color: Color = object.thread;
        let line = |width: f64| {
            format!(
                r#"fill="none" stroke="{}" stroke-width="{}" stroke-linejoin="round""#,
                color.to_hex(),
                num(width)
            )
        };
        let paint = match &object.stitch {
            // A column drawn by its sides is those lines and its rungs.
            Stitch::Satin(s) if s.column == crate::model::SatinColumn::Rails => line(0.4),
            Stitch::Satin(s) if !object.stitch.covers_area() => line(s.width),
            _ if object.stitch.covers_area() => {
                let rule = match object.fill_rule {
                    crate::geom::FillRule::NonZero => "nonzero",
                    crate::geom::FillRule::EvenOdd => "evenodd",
                };
                format!(r#"fill="{}" fill-rule="{rule}""#, color.to_hex())
            }
            _ => line(0.4),
        };
        let visible = if design.is_sewn(object) {
            ""
        } else {
            r#" visibility="hidden""#
        };
        // A photo's picture, over its frame: from the frame's first
        // corner along to its second and down to its fourth (or over
        // all of an outline that's some other shape).
        if let Stitch::Photo(photo) = &object.stitch
            && pictures.iter().any(|(id, _)| *id == photo.image.0)
        {
            let corners = object
                .path
                .flatten(0.01)
                .into_iter()
                .next()
                .map(|f| f.points)
                .unwrap_or_default();
            let (first, second, fourth) = match corners.as_slice() {
                [a, b, c, d] if (*a + *c - *b - *d).length() < 1e-6 => (*a, *b, *d),
                _ => {
                    let b = object.path.tight_bounds();
                    (b.min, Point::new(b.max.x, b.min.y), Point::new(b.min.x, b.max.y))
                }
            };
            shown += 1;
            let _ = writeln!(
                out,
                r##"<use id="{}-{shown}" xlink:href="#{}" transform="matrix({} {} {} {} {} {})"{visible} {KEPT}="{{}}"/>"##,
                picture_name(photo.image.0),
                picture_name(photo.image.0),
                fine(second.x - first.x),
                fine(second.y - first.y),
                fine(fourth.x - first.x),
                fine(fourth.y - first.y),
                fine(first.x),
                fine(first.y),
            );
        }
        // (No two things in a drawing have the same name: a second of
        // one is numbered.)
        let mut name = names::written(object);
        if names.contains(&name) {
            name = (2..)
                .map(|n| format!("{name}_#{n}"))
                .find(|n| !names.contains(n))
                .unwrap_or(name);
        }
        let mut whole = object_of(serde_json::to_value(object));
        whole.remove("path");
        whole.insert("named".into(), name.as_str().into());
        let _ = writeln!(
            out,
            r#"<path id="{}" d="{}" {paint}{visible} {KEPT}="{}"/>"#,
            escape(&name),
            object.path.to_svg(4),
            text(whole),
        );
        names.push(name);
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
            let bytes = formats::write(&first, format, Lock::NONE).unwrap();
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
    fn every_extension_offered_is_one_that_opens() {
        let offered = machine_file_extensions();
        assert!(offered.contains(&"pes") && offered.contains(&"cse") && !offered.contains(&"svg"));
        let first = plan(&sample());
        for extension in offered {
            let Some(format) = Format::from_extension(extension) else {
                assert_eq!(extension, "cse");
                continue;
            };
            let bytes = formats::write(&first, format, Lock::NONE).unwrap();
            assert!(open_machine_file(&bytes, extension).is_ok(), "{extension}");
        }
    }

    #[test]
    fn a_design_saved_as_a_drawing_is_told_from_any_other_drawing() {
        assert!(is_design_svg(design_to_svg(&sample()).as_bytes()));
        assert!(is_design_svg(design_to_svg(&Design::new("")).as_bytes()));
        // A picture of the stitches isn't a design, nor is anyone's drawing.
        let picture = plan_to_svg(&plan(&sample()), Hoop::default());
        assert!(!is_design_svg(picture.as_bytes()));
        let drawing = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><path id="a" data-broidy="{}" d="M0 0L5 5"/></svg>"#;
        assert!(!is_design_svg(drawing.as_bytes()));
        assert!(!is_design_svg(b"#PES0001"));
        assert!(!is_design_svg(b""));
    }

    #[test]
    fn pictures_are_well_formed() {
        let d = sample();
        let drawn = design_to_svg(&d);
        assert!(drawn.starts_with(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="-50 -50 100 100" xmlns:xlink="http://www.w3.org/1999/xlink" data-broidy="{"#
        ));
        assert!(drawn.contains("<title>A &amp; B</title>"));
        assert!(drawn.contains(
            r##"<path id="box_fill_a=0" d="M -20 -10 L 0 -10 L 0 5 L -20 5 Z" fill="#c80000" fill-rule="nonzero" data-broidy="{"##
        ));
        assert!(drawn.contains(r##"stroke="#c80000" stroke-width="3""##));
        assert_eq!(drawn.matches("<path").count(), 4);
        let sewn = plan_to_svg(&plan(&d), d.hoop);
        assert_eq!(sewn.matches("<g ").count(), 3);
        assert_eq!(sewn.matches("<path").count(), plan(&d).runs().count());
        assert!(sewn.trim_end().ends_with("</svg>"));
    }
}
