//! Getting designs in and out of the engine: a design's own file, which
//! is an SVG ([`design_to_svg`], [`design_from_svg`]); any other SVG
//! drawing brought in as objects ([`svg`]); a machine file opened as a
//! design; and an SVG picture of a plan's stitches.

mod bundle;
mod cse;
mod inkstitch;
mod names;
mod pdf;
pub mod sizes;
pub mod svg;
pub mod template;
pub mod worksheet;
pub mod zip;

pub use bundle::{Bundle, bundle};
pub use cse::read_cse;
pub use svg::{Imported, Place, SvgError, SvgOptions, add_svg, design_from_svg, import_svg, is_design_svg, is_svg};
pub use template::{NoSheet, Sheet, Silhouette, Template, template_pdf};
pub use worksheet::{Job, Paper, Worksheet, proof, worksheet, worksheet_pdf};

use crate::formats::{self, Format, ReadError};
use crate::geom::{Path, Point, Rect};
use crate::model::{Color, Design, GroupId, Hoop, Object, ObjectId, Stitch};
use crate::plan::StitchPlan;
use std::fmt::Write as _;

/// A stitch plan as a design: each run an object whose every point is a
/// needle point, in the plan's threads and order, centred in the
/// smallest of the usual hoops that holds it.
///
/// This is how a machine file is opened for editing. What it was drawn
/// from can't be had back: only its stitches.
pub fn design_from_plan(plan: &StitchPlan) -> Design {
    design_from_plan_in(plan, &[])
}

/// A stitch plan as a design ([`design_from_plan`]) for a machine with
/// these hoops: in the smallest of them that holds it, and where none
/// does, or there's none, in the smallest of the usual ones.
pub fn design_from_plan_in(plan: &StitchPlan, hoops: &[Hoop]) -> Design {
    made_of(plan, hoops).0
}

/// A stitch plan as a design ([`design_from_plan_in`]), with the
/// objects each of its blocks' runs became, block by block.
fn made_of(plan: &StitchPlan, hoops: &[Hoop]) -> (Design, Vec<Vec<ObjectId>>) {
    let mut design = Design::new(plan.name.clone());
    let mut made = Vec::with_capacity(plan.blocks.len());
    let bounds = plan.bounds();
    let center = bounds.center();
    // Ties are in the file already; a design reads as it's sewn.
    design.settings.lock = crate::model::Lock::NONE;
    design.settings.remove_overlaps = false;
    design.settings.min_stitch = 0.0;
    let fits = |h: &&Hoop| h.width >= bounds.width() && h.height >= bounds.height();
    let smallest = (hoops.iter().filter(fits)).min_by(|one, other| {
        let area = |hoop: &Hoop| hoop.width * hoop.height;
        area(one).total_cmp(&area(other))
    });
    design.hoop = smallest
        .or_else(|| Hoop::SIZES.iter().find(fits))
        .copied()
        .unwrap_or(Hoop::new(bounds.width().ceil(), bounds.height().ceil()));
    for (b, block) in plan.blocks.iter().enumerate() {
        let mut ids = Vec::with_capacity(block.runs.len());
        for run in &block.runs {
            let points: Vec<Point> = run.points.iter().map(|&p| p - center).collect();
            let mut object = Object::new(Path::polyline(&points, false), Stitch::Manual, block.color);
            // (The spool the file, or the list beside it, says it is.)
            object.spool = block.spool.clone();
            // The file cut the thread here, wherever the next run starts.
            object.trim_after = true;
            ids.push(design.add(object));
        }
        made.push(ids);
        // A stop that isn't a change of thread has to be said.
        if plan.blocks.get(b + 1).is_some_and(|next| next.stop_before)
            && let Some(object) = design.objects.last_mut()
        {
            object.stop_after = true;
        }
    }
    (design, made)
}

/// What each design of a file that holds several (a VP3 can) is called:
/// the word, then its number among those with stitches, in the file's
/// order.
pub const DESIGN_WORD: &str = "Design";

/// The plan of a file that holds several designs as a design
/// ([`made_of`]), each of the file's designs in a group of its own
/// called [`DESIGN_WORD`] and its number, so each can be picked and
/// moved apart from the others; and the groups, in order. `threads`:
/// the thread each block of `plan` is sewn in; `designs`: how many
/// threads each of the file's designs has, in order. No groups, where
/// fewer than two of its designs have stitches: the design is as a file
/// of one opens.
fn grouped(plan: &StitchPlan, hoops: &[Hoop], threads: &[usize], designs: &[usize]) -> (Design, Vec<GroupId>) {
    let (mut design, made) = made_of(plan, hoops);
    // Which of the file's designs each thread is of.
    let of: Vec<usize> = (designs.iter().enumerate())
        .flat_map(|(k, &threads)| std::iter::repeat_n(k, threads))
        .collect();
    let mut members: Vec<Vec<ObjectId>> = vec![Vec::new(); designs.len()];
    for (ids, thread) in made.into_iter().zip(threads) {
        if let Some(&k) = of.get(*thread) {
            members[k].extend(ids);
        }
    }
    members.retain(|ids| !ids.is_empty());
    if members.len() < 2 {
        return (design, Vec::new());
    }
    let groups = (members.iter().enumerate())
        .filter_map(|(k, ids)| design.group(ids, format!("{DESIGN_WORD} {}", k + 1)))
        .collect();
    (design, groups)
}

/// The extensions of the files [`open_machine_file`] reads, lower case,
/// without the dot: for an app to offer them, and to pick them out of a
/// folder. The formats written first, then those only read.
pub fn machine_file_extensions() -> Vec<&'static str> {
    (Format::ALL.into_iter().map(Format::extension))
        .chain(["cse", "zhs"])
        .collect()
}

/// Opens a machine file as a design. The format is told by the file's
/// extension: a machine format's, `cse` (see [`read_cse`], which also
/// says what was lost in the reading), or `zhs`, a Zeng Hsing machine's
/// (see [`formats::read_zhs`]), which are read and not written.
///
/// Each thread is the spool the file names it as, where it names one: a
/// VP3 in each thread's block, a PES of version 5 or later in its list
/// of threads, a ZHS in its list (and an EXP in the list beside it:
/// [`Beside::threads`]).
///
/// A file that ends before it should opens with every stitch that
/// could be read, and says so ([`Opened::cut_short`]); one cut before
/// anything could be placed is refused as cut short
/// ([`ReadError::Truncated`]), as is what isn't the format's file at
/// all (see each format's reader for how it's told).
pub fn open_machine_file(bytes: &[u8], extension: &str) -> Result<Opened, ReadError> {
    open_machine_file_with(bytes, extension, Beside::default())
}

/// A machine file opened as a design ([`open_machine_file`]), with
/// what's to be said of its reading.
#[derive(Clone, Debug, PartialEq)]
pub struct Opened {
    pub design: Design,
    /// The file ends before it should (a download that stopped part
    /// way, a stick pulled out while it was written, a file damaged at
    /// its end): the design is every stitch read before it stops, and
    /// what came after is missing. Nothing is made up in its place.
    pub cut_short: bool,
    /// The groups the file's designs are in, in the file's order, where
    /// it holds more than one with stitches (a VP3 can): each called
    /// [`DESIGN_WORD`] and its number, for an app to call in its own
    /// language. None, of a file of one design, which has no group.
    pub designs: Vec<GroupId>,
}

/// What a machine file is opened with, beyond what it holds itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct Beside<'a> {
    /// The thread list kept beside it, as its file has it: an EXP's
    /// `.inf` (see [`formats::inf`]). An EXP names no threads: its
    /// parts take the list's colors, in order, and the spools it names
    /// them as. Of any other format, and where the list can't be read,
    /// it says nothing.
    pub threads: Option<&'a [u8]>,
    /// The hoops of the machine it's opened for: the design is in the
    /// smallest of them that holds it. None of them holding it, or
    /// none given, it's in the smallest of the usual sizes that does.
    pub hoops: &'a [Hoop],
}

/// Where the thread list kept beside a machine file may be, in the
/// order to look for it: an EXP's `.inf` of its name ([`Beside::threads`]),
/// as Export writes it, then in the capitals a machine's stick has.
/// Nowhere, beside any other file, which names its threads itself or
/// names none. The engine reads no files: the app reads the first of
/// these there is and hands it over, so that wherever an EXP is opened
/// (by File › Open, by an agent) it's looked for the same way.
pub fn thread_lists_beside(file: &std::path::Path) -> Vec<std::path::PathBuf> {
    let ending = file.extension().and_then(|ending| ending.to_str());
    if !ending.is_some_and(|ending| ending.eq_ignore_ascii_case(Format::Exp.extension())) {
        return Vec::new();
    }
    (["inf", "INF", "Inf"].into_iter())
        .map(|ending| file.with_extension(ending))
        .collect()
}

/// Opens a machine file as a design ([`open_machine_file`]), with
/// what's known of it beside its own bytes.
pub fn open_machine_file_with(bytes: &[u8], extension: &str, beside: Beside) -> Result<Opened, ReadError> {
    let opened = |plan: &StitchPlan, cut_short: bool| Opened {
        design: design_from_plan_in(plan, beside.hoops),
        cut_short,
        designs: Vec::new(),
    };
    let ending = extension.trim_start_matches('.');
    if ending.eq_ignore_ascii_case("cse") {
        let (stream, _) = cse::read(bytes)?;
        return Ok(opened(&stream.to_plan(), stream.cut_short));
    }
    // (In the threads it lists, each the spool it names.)
    if ending.eq_ignore_ascii_case("zhs") {
        let (stream, spools) = formats::zhs_stream(bytes)?;
        return Ok(opened(&stream.to_plan_spooled(&spools), stream.cut_short));
    }
    let format = Format::from_extension(extension).ok_or(ReadError::NotThisFormat)?;
    // A VP3 can hold several designs, each where its middle puts it:
    // every one is read, each in a group of its own. (Each thread the
    // spool its block names.)
    if format == Format::Vp3 {
        let (stream, designs, spools) = formats::read_vp3(bytes)?;
        let (plan, threads) = stream.to_plan_threaded(&spools);
        let (design, designs) = grouped(&plan, beside.hoops, &threads, &designs);
        return Ok(Opened {
            design,
            cut_short: stream.cut_short,
            designs,
        });
    }
    // (A PES of version 5 or later names its threads' spools in its list.)
    let (mut stream, spools) = formats::read_spooled(bytes, format)?;
    // An EXP's parts in the threads its list has for them, as far as
    // it has: one that's sewn in the thread before it is a stop.
    let mut listed = Vec::new();
    if format == Format::Exp
        && stream.colors.is_empty()
        && let Some(Ok(threads)) = beside.threads.map(formats::inf::read)
    {
        stream.colors = threads.iter().map(|thread| thread.color).collect();
        listed = threads
            .iter()
            .enumerate()
            .map(|(k, thread)| spool_listed(thread, k))
            .collect();
    }
    // (And each the spool the list says it is, where it names one.)
    let mut plan = stream.to_plan_spooled(&spools);
    for (block, spool) in plan.blocks.iter_mut().zip(listed) {
        block.spool = spool;
    }
    Ok(opened(&plan, stream.cut_short))
}

/// The spool a thread list names its thread number `k` (from 0) as: its
/// chart, where that's known, and its name, the number before it apart
/// where there's one ("1990 Pink Rose"). None, for one the list only
/// counts ("Color 3", of no chart), which is a color and nothing more.
fn spool_listed(thread: &formats::inf::Listed, k: usize) -> Option<crate::model::Spool> {
    let (name, chart) = (thread.name.trim(), thread.chart.trim());
    let chart = if chart.eq_ignore_ascii_case("unknown") {
        ""
    } else {
        chart
    };
    if name.is_empty() || chart.is_empty() && name == format!("Color {}", k + 1) {
        return None;
    }
    // (A number is the first word, where it has a figure in it.)
    let (number, name) = match name.split_once(char::is_whitespace) {
        Some((first, rest)) if first.bytes().any(|b| b.is_ascii_digit()) => (first, rest.trim()),
        None if name.bytes().all(|b| b.is_ascii_digit()) => (name, ""),
        _ => ("", name),
    };
    Some(crate::model::Spool {
        chart: chart.to_string(),
        number: number.to_string(),
        name: name.to_string(),
    })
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
/// color, as wide as a thread lies on the cloth
/// ([`crate::plan::THREAD_WIDTH`], as the app's work area draws it), on
/// a page the size of the hoop.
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
            r#"<g fill="none" stroke="{}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round">"#,
            block.color.to_hex(),
            num(crate::plan::THREAD_WIDTH),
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
            let opened = open_machine_file(&bytes, format.extension()).unwrap();
            assert!(!opened.cut_short, "{format:?}");
            let design = opened.design;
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
    fn an_exp_names_its_spools_as_the_list_beside_it_does() {
        use crate::formats::inf;
        use crate::model::Spool;
        let mut first = plan(&sample());
        let red = first.blocks[0].color;
        let rose = Spool {
            chart: "Madeira Polyneon".into(),
            number: "1990".into(),
            name: "Pink Rose".into(),
        };
        // (The first thread's two parts, either side of a stop.)
        first.blocks[0].spool = Some(rose.clone());
        first.blocks[1].spool = Some(rose.clone());
        let exp = formats::write(&first, Format::Exp, Lock::NONE).unwrap();
        let with = |threads: &[inf::Listed]| {
            let list = inf::write(threads);
            let beside = Beside {
                threads: Some(&list),
                ..Beside::default()
            };
            open_machine_file_with(&exp, "exp", beside).unwrap().design
        };
        // The thread the list names is that spool, chart, number and
        // name; the one it only counts ("Color 3", of no chart) is a
        // color and no spool.
        let listed = inf::threads(&first, None);
        let opened = with(&listed);
        assert!(!opened.objects.is_empty());
        for object in &opened.objects {
            let spool = (object.thread == red).then(|| rose.clone());
            assert_eq!(object.spool, spool, "{:?}", object.thread);
        }
        // Written out again, the list is the one it was opened with.
        assert_eq!(inf::threads(&plan(&opened), None), listed);
        // A name with no number is all name; a chart that isn't known
        // is none.
        let mut plain = listed.clone();
        plain[0].name = "Pink Rose".into();
        plain[0].chart = "Unknown".into();
        let opened = with(&plain);
        let spool = opened.objects[0].spool.clone().unwrap();
        assert_eq!(
            (spool.chart.as_str(), spool.number.as_str(), spool.name.as_str()),
            ("", "", "Pink Rose")
        );
        // By itself, no spools.
        let alone = open_machine_file(&exp, "exp").unwrap().design;
        assert!(alone.objects.iter().all(|object| object.spool.is_none()));
    }

    #[test]
    fn an_exp_takes_its_threads_from_the_list_beside_it() {
        use crate::formats::inf;
        let first = plan(&sample());
        let exp = formats::write(&first, Format::Exp, Lock::NONE).unwrap();
        let list = inf::write(&inf::threads(&first, None));
        let threads = |design: &Design| -> Vec<Color> {
            let mut colors: Vec<Color> = Vec::new();
            for object in &design.objects {
                if colors.last() != Some(&object.thread) {
                    colors.push(object.thread);
                }
            }
            colors
        };
        // (Three parts in two threads: the second is the first's thread
        // again after a stop, which an EXP says as a change of thread.)
        let parts: Vec<Color> = first.blocks.iter().map(|block| block.color).collect();
        assert_eq!(parts, [Color::rgb(200, 0, 0), Color::rgb(200, 0, 0), Color::BLACK]);
        let own = vec![parts[0], parts[2]];
        // By itself it's in the stand-ins, a color to a part.
        let alone = open_machine_file(&exp, "exp").unwrap().design;
        assert_eq!(threads(&alone).len(), 3);
        // With its list, in the threads it was sewn in; and sewn the same.
        let with = |list: &[u8], extension: &str, file: &[u8]| {
            let beside = Beside {
                threads: Some(list),
                ..Beside::default()
            };
            open_machine_file_with(file, extension, beside).unwrap().design
        };
        let listed = with(&list, "EXP", &exp);
        assert_eq!(threads(&listed), own);
        assert_eq!(plan(&listed).stitch_count(), plan(&alone).stitch_count());
        // (The stop is a stop again, not a thread to change.)
        let (again, was) = (plan(&listed).stats(), first.stats());
        assert_eq!((again.stops, again.color_changes), (was.stops, was.color_changes));
        // A list of fewer threads than it has parts: the rest are
        // stand-ins still. One that can't be read says nothing.
        let short = inf::write(&inf::list(&own[..1], None));
        let partly = with(&short, "exp", &exp);
        assert_eq!(threads(&partly)[0], own[0]);
        assert_eq!(threads(&partly)[1..], threads(&alone)[1..]);
        assert_eq!(with(b"not a list", "exp", &exp), alone);
        // A file that names its threads keeps them, whatever's beside it.
        let pes = formats::write(&first, Format::Pes, Lock::NONE).unwrap();
        let other = inf::write(&inf::list(&[Color::rgb(1, 2, 3), Color::rgb(4, 5, 6)], None));
        assert_eq!(
            with(&other, "pes", &pes),
            open_machine_file(&pes, "pes").unwrap().design
        );
    }

    #[test]
    fn an_exps_thread_list_is_looked_for_beside_it_under_its_name() {
        use std::path::{Path as File, PathBuf};
        let beside = |file: &str| thread_lists_beside(File::new(file));
        // As Export writes it, then in the capitals a machine's stick
        // has; and of an EXP in capitals too.
        assert_eq!(
            beside("/stick/Leaf.exp"),
            ["/stick/Leaf.inf", "/stick/Leaf.INF", "/stick/Leaf.Inf"].map(PathBuf::from)
        );
        assert_eq!(
            beside("LEAF.EXP"),
            ["LEAF.inf", "LEAF.INF", "LEAF.Inf"].map(PathBuf::from)
        );
        // (Its name kept whole, dots and all.)
        assert_eq!(beside("a.b c.Exp")[0], PathBuf::from("a.b c.inf"));
        // Any other file names its threads, or none: nothing's looked for.
        for file in [
            "Leaf.dst", "Leaf.pes", "Leaf.zhs", "Leaf.cse", "Leaf.svg", "Leaf.inf", "Leaf", "exp", ".exp",
        ] {
            assert!(beside(file).is_empty(), "{file}");
        }
    }

    #[test]
    fn a_machine_file_opens_in_the_smallest_of_the_machines_hoops_that_holds_it() {
        // 45 mm across and 30 down: in the smallest of the usual sizes
        // by itself.
        let first = plan(&sample());
        let pes = formats::write(&first, Format::Pes, Lock::NONE).unwrap();
        let alone = open_machine_file(&pes, "pes").unwrap().design;
        assert_eq!(alone.hoop, Hoop::new(70.0, 70.0));
        let in_hoops = |hoops: &[Hoop]| {
            let beside = Beside {
                hoops,
                ..Beside::default()
            };
            open_machine_file_with(&pes, "pes", beside).unwrap().design
        };
        // For a machine, in the smallest of its hoops that holds it,
        // in whatever order they're given (the usual one is first).
        let nv880e = [
            Hoop::new(160.0, 260.0),
            Hoop::new(150.0, 150.0),
            Hoop::new(100.0, 100.0),
        ];
        let opened = in_hoops(&nv880e);
        assert_eq!(opened.hoop, Hoop::new(100.0, 100.0));
        // (Nothing else of it is another way.)
        assert_eq!(opened.objects, alone.objects);
        assert_eq!(
            in_hoops(&[Hoop::new(40.0, 40.0), Hoop::new(200.0, 300.0), Hoop::new(130.0, 180.0)]).hoop,
            Hoop::new(130.0, 180.0)
        );
        // One too small alone, or none: a usual size, as without.
        assert_eq!(in_hoops(&[Hoop::new(40.0, 40.0)]).hoop, alone.hoop);
        assert_eq!(in_hoops(&[]).hoop, alone.hoop);
    }

    #[test]
    fn every_extension_offered_is_one_that_opens() {
        let offered = machine_file_extensions();
        assert!(offered.contains(&"pes") && offered.contains(&"cse") && !offered.contains(&"svg"));
        // A Zeng Hsing machine's file among them, after the ones written.
        assert_eq!(offered.last(), Some(&"zhs"));
        let first = plan(&sample());
        for extension in offered {
            let Some(format) = Format::from_extension(extension) else {
                assert!(["cse", "zhs"].contains(&extension), "{extension}");
                continue;
            };
            let bytes = formats::write(&first, format, Lock::NONE).unwrap();
            assert!(open_machine_file(&bytes, extension).is_ok(), "{extension}");
        }
        // (Opened, and never written: none of the formats Export and
        // Send to Machine write, or a machine is said to read.)
        assert_eq!(Format::from_extension("zhs"), None);
        assert!(open_machine_file(&zhs_file(), "zhs").is_ok());
    }

    /// A ZHS of three stretches in two threads, the second listed by
    /// name, 22 mm across and 6 down: a move without sewing between the
    /// first two, and a change of thread.
    fn zhs_file() -> Vec<u8> {
        use crate::formats::testing::zhs::{CHANGE, END, MOVE, STITCH, file, record};
        file(
            &[Color::rgb(200, 0, 0), Color::BLACK],
            "&$&#&#&%&$Isacord&#Black&#0020&%",
            &[
                record(MOVE, -100, 30),
                record(STITCH, 0, 0),
                record(STITCH, 50, 0),
                record(STITCH, 50, 0),
                record(MOVE, 60, 0),
                record(STITCH, 0, 0),
                record(STITCH, 40, 0),
                record(CHANGE, 1, 0),
                record(MOVE, -100, -60),
                record(STITCH, 0, 0),
                record(STITCH, 60, 0),
                record(STITCH, 60, 0),
                record(END, 0, 0),
            ],
        )
    }

    #[test]
    fn a_zhs_opens_as_a_design_in_the_threads_it_lists() {
        use crate::model::Spool;
        let bytes = zhs_file();
        let opened = open_machine_file(&bytes, "zhs").unwrap();
        assert!(!opened.cut_short);
        let design = opened.design;
        // Whatever the case of its name's ending.
        assert_eq!(open_machine_file(&bytes, ".ZHS").unwrap().design, design);
        // Each stretch an object of its needle points, the thread cut
        // after it, in the file's threads and the spool it names.
        assert!(
            design
                .objects
                .iter()
                .all(|o| o.stitch == Stitch::Manual && o.trim_after)
        );
        let threads: Vec<(Color, Option<Spool>)> =
            (design.objects.iter()).map(|o| (o.thread, o.spool.clone())).collect();
        let black = Spool {
            chart: "Isacord".into(),
            number: "0020".into(),
            name: "Black".into(),
        };
        let red = Color::rgb(200, 0, 0);
        assert_eq!(threads, [(red, None), (red, None), (Color::BLACK, Some(black))]);
        // Its stitches where the file has them, its middle the hoop's.
        let sewn = plan(&design);
        assert_eq!((sewn.stats().color_changes, sewn.stats().stops), (1, 0));
        assert!(sewn.bounds().center().distance(Point::new(0.0, 0.0)) < 1e-9);
        assert!((sewn.bounds().width() - 22.0).abs() < 1e-9 && (sewn.bounds().height() - 6.0).abs() < 1e-9);
        let runs: Vec<(Point, usize)> = sewn.runs().map(|run| (run.points[0], run.points.len())).collect();
        let starts = [(pt(-11.0, -3.0), 3), (pt(5.0, -3.0), 2), (pt(-1.0, 3.0), 3)];
        assert_eq!(runs.len(), starts.len());
        for ((at, points), (start, count)) in runs.into_iter().zip(starts) {
            assert!(at.distance(start) < 1e-9 && points == count, "{at:?} {points}");
        }
        // In the smallest of the usual hoops that holds it, or of the
        // machine's it's opened for.
        assert_eq!(design.hoop, Hoop::new(70.0, 70.0));
        let hoops = [Hoop::new(120.0, 180.0), Hoop::new(50.0, 70.0)];
        let beside = Beside {
            hoops: &hoops,
            ..Beside::default()
        };
        assert_eq!(
            open_machine_file_with(&bytes, "zhs", beside).unwrap().design.hoop,
            hoops[1]
        );
        // One cut short opens with every stitch it has, and says so: cut
        // in its end record, all of them; cut in its change of thread,
        // the first thread's two stretches.
        let cut = open_machine_file(&bytes[..bytes.len() - 1], "zhs").unwrap();
        assert!(cut.cut_short);
        assert_eq!(plan(&cut.design).stitch_count(), sewn.stitch_count());
        let change = bytes.len() - 6 * 3 + 1;
        let cut = open_machine_file(&bytes[..change], "zhs").unwrap();
        assert!(cut.cut_short);
        assert_eq!(cut.design.objects.len(), 2);
        assert!(cut.design.objects.iter().all(|o| o.thread == red));
        // One cut before its stitches is refused, as it was.
        let header = bytes.len() - 13 * 3;
        assert_eq!(
            open_machine_file(&bytes[..header - 1], "zhs"),
            Err(ReadError::Truncated)
        );
    }

    /// Each thread an object of a design sews in, once each, in order.
    fn threads_of(design: &Design, ids: &[ObjectId]) -> Vec<Color> {
        let mut threads: Vec<Color> = Vec::new();
        for object in design.objects.iter().filter(|object| ids.contains(&object.id)) {
            if threads.last() != Some(&object.thread) {
                threads.push(object.thread);
            }
        }
        threads
    }

    #[test]
    fn a_vp3_of_several_designs_opens_with_each_a_group_of_its_own() {
        use crate::formats::testing::vp3::{FIRST, THREADS, design, file, three};
        let [red, blue, green, gold, plum] = THREADS;
        let bytes = file(&three());
        let opened = open_machine_file(&bytes, "vp3").unwrap();
        assert!(!opened.cut_short);
        let design_of = opened.design;
        // Every design's stitches, where the file has them, the middle
        // of them all the hoop's, which holds them all.
        let read = formats::read(&bytes, Format::Vp3).unwrap();
        let again = plan(&design_of);
        assert_eq!(again.stitch_count(), read.stitch_count());
        assert_eq!(again.blocks.len(), 5);
        let shift = read.bounds().center();
        assert_eq!(read.runs().count(), again.runs().count());
        for (a, b) in read.runs().zip(again.runs()) {
            assert_eq!(a.points.len(), b.points.len());
            for (p, q) in a.points.iter().zip(&b.points) {
                assert!((*p - shift).distance(*q) < 1e-9, "{p:?} {q:?}");
            }
        }
        assert!(design_of.hoop.width >= again.bounds().width() && design_of.hoop.height >= again.bounds().height());
        // Each design a group of its own, by its number in the file, in
        // its own threads; to be picked and moved apart from the others.
        let groups: Vec<(String, Vec<Color>)> = (design_of.groups.iter())
            .map(|group| {
                let ids = design_of.group_objects(group.id);
                (group.name.clone(), threads_of(&design_of, &ids))
            })
            .collect();
        assert_eq!(
            groups,
            [
                ("Design 1".to_string(), vec![red, blue]),
                ("Design 2".to_string(), vec![green, gold]),
                ("Design 3".to_string(), vec![plum]),
            ]
        );
        assert!(design_of.objects.iter().all(|object| object.group.is_some()));
        // (The second's first stitch where its middle, 40 mm left of the
        // first's and 25 up, puts it: 3 mm right of that middle, where
        // the first's is 1 mm left of its own and 1 up.)
        let first_stitch = |k: usize| {
            let ids = design_of.group_objects(design_of.groups[k].id);
            let first = design_of.objects.iter().find(|object| object.id == ids[0]).unwrap();
            first.path.subpaths[0].start
        };
        assert!((first_stitch(1) - first_stitch(0)).distance(pt(-36.0, -24.0)) < 1e-9);

        // A file of one design: no group, as it opened before.
        let one = file(&three()[..1]);
        let alone = open_machine_file(&one, "vp3").unwrap().design;
        assert!(alone.groups.is_empty());
        assert_eq!(alone, design_from_plan(&formats::read(&one, Format::Vp3).unwrap()));

        // Cut short in its second design: the first whole and what's
        // whole of the second, each a group of its own, and it's said.
        let two = file(&three()[..2]);
        let second_at = FIRST + design(&three()[0]).len();
        let green_at = second_at
            + (two[second_at..].windows(3))
                .position(|w| w == [0x0A, 0xF6, 0x00])
                .unwrap();
        // (Two of its first thread's three stitches.)
        let cut = open_machine_file(&two[..green_at + 3 + 4], "vp3").unwrap();
        assert!(cut.cut_short);
        assert_eq!(
            cut.designs,
            (cut.design.groups.iter()).map(|group| group.id).collect::<Vec<_>>()
        );
        let names: Vec<&str> = cut.design.groups.iter().map(|group| group.name.as_str()).collect();
        assert_eq!(names, ["Design 1", "Design 2"]);
        let second = cut.design.group_objects(cut.design.groups[1].id);
        assert_eq!(threads_of(&cut.design, &second), [green]);
        assert_eq!(plan(&cut.design).stitch_count(), plan(&alone).stitch_count() + 2);
        // Cut before the second has a stitch: the first alone, as a file
        // of one.
        let cut = open_machine_file(&two[..FIRST + design(&three()[0]).len() + 20], "vp3").unwrap();
        assert!(cut.cut_short && cut.design.groups.is_empty());
        assert_eq!(
            threads_of(
                &cut.design,
                &cut.design.objects.iter().map(|o| o.id).collect::<Vec<_>>()
            ),
            [red, blue]
        );
    }

    /// Each thread an object of a design sews in, with its spool, once
    /// each, in order.
    fn spools_of(design: &Design) -> Vec<(Color, Option<crate::model::Spool>)> {
        let mut threads: Vec<(Color, Option<crate::model::Spool>)> = Vec::new();
        for object in &design.objects {
            let thread = (object.thread, object.spool.clone());
            if threads.last() != Some(&thread) {
                threads.push(thread);
            }
        }
        threads
    }

    /// A design whose threads are a chart's spools, written as a VP3 and
    /// opened again, is in those spools again; and so it is when it's
    /// written again from what was opened. A thread of no spool is a
    /// color and none.
    #[test]
    fn a_vp3_opens_in_the_spools_it_was_written_with() {
        use crate::threads::Chart;
        let mut design = sample();
        let madeira = |color: Color| Chart::Madeira.nearest(color).0;
        for object in &mut design.objects {
            if object.thread != Color::BLACK {
                let thread = madeira(object.thread);
                (object.thread, object.spool) = (thread.color, Some(thread.spool()));
            }
        }
        let threads = spools_of(&design);
        assert_eq!(threads.len(), 2);
        assert!(
            threads[0]
                .1
                .as_ref()
                .is_some_and(|spool| spool.chart == "Madeira Polyneon")
        );
        assert_eq!(threads[1], (Color::BLACK, None));
        let vp3 = formats::write(&plan(&design), Format::Vp3, Lock::NONE).unwrap();
        let opened = open_machine_file(&vp3, "vp3").unwrap().design;
        assert_eq!(spools_of(&opened), threads);
        // Written again from what was opened, and opened: the same.
        let again = formats::write(&plan(&opened), Format::Vp3, Lock::NONE).unwrap();
        assert_eq!(spools_of(&open_machine_file(&again, "vp3").unwrap().design), threads);
    }

    /// Every design of a VP3 that holds several is in the spools its
    /// threads' blocks name, each in its own group.
    #[test]
    fn every_design_of_a_vp3_opens_in_the_spools_its_threads_name() {
        use crate::formats::testing::vp3::{THREADS, file, spools, three};
        let opened = open_machine_file(&file(&three()), "vp3").unwrap().design;
        let named: Vec<(Color, Option<crate::model::Spool>)> = THREADS.into_iter().zip(spools()).collect();
        assert_eq!(spools_of(&opened), named);
        assert_eq!(opened.groups.len(), 3);
        let first = opened.group_objects(opened.groups[0].id);
        let in_first: Vec<_> = (opened.objects.iter())
            .filter(|object| first.contains(&object.id))
            .map(|object| object.spool.clone())
            .collect();
        assert_eq!(in_first[0], named[0].1);
    }

    /// A PES of version 5 or later is in the spools its list names, each
    /// thread its catalog number, description, maker and chart; one of
    /// version 1, as the engine writes, names none, as before.
    #[test]
    fn a_newer_pes_opens_in_the_spools_its_list_names() {
        use crate::formats::testing::pes::version_6_named;
        let first = plan(&sample());
        let stream = formats::Stream::from_plan(&first, Lock::NONE, Format::Pes.max_step());
        let (red, black) = (stream.colors[0], stream.colors[2]);
        let listed: [(Color, [&[u8]; 4]); 2] = [
            (red, [b"1147", b"Red", b"Madeira", b"Polyneon"]),
            (black, [b"", b"", b"", b""]),
        ];
        let pes = version_6_named(&stream, &listed);
        let opened = open_machine_file(&pes, "pes").unwrap().design;
        let rose = crate::model::Spool {
            chart: "Madeira Polyneon".into(),
            number: "1147".into(),
            name: "Red".into(),
        };
        assert_eq!(spools_of(&opened), [(red, Some(rose)), (black, None)]);
        let plain = formats::write(&first, Format::Pes, Lock::NONE).unwrap();
        let opened = open_machine_file(&plain, "pes").unwrap().design;
        assert!(opened.objects.iter().all(|object| object.spool.is_none()));
    }

    #[test]
    fn a_machine_file_cut_short_opens_with_what_it_has_and_says_so() {
        let first = plan(&sample());
        for format in Format::ALL {
            let bytes = formats::write(&first, format, Lock::NONE).unwrap();
            // Cut two thirds of the way: the design has the stitches
            // before the cut, as many as there are, and no more. (At an
            // odd byte: an EXP, which has no end to miss, is known to be
            // cut short only part way through a record, each of which is
            // two bytes or four.)
            let whole = open_machine_file(&bytes, format.extension()).unwrap();
            let cut = open_machine_file(&bytes[..(bytes.len() * 2 / 3) | 1], format.extension());
            let cut = cut.unwrap_or_else(|why| panic!("{format:?}: {why}"));
            assert!(cut.cut_short && !whole.cut_short, "{format:?}");
            let (has, had) = (plan(&cut.design).stitch_count(), plan(&whole.design).stitch_count());
            assert!(has > 0 && has < had, "{format:?}: {has} of {had}");
            // Saved and opened again, it's what was read.
            let again = formats::write(&plan(&cut.design), format, Lock::NONE).unwrap();
            let again = open_machine_file(&again, format.extension()).unwrap();
            assert!(!again.cut_short, "{format:?}");
            assert_eq!(plan(&again.design).stitch_count(), has, "{format:?}");
        }
        // A CSE whose stitches stop short: its archive is whole, its DST
        // isn't.
        let dst = formats::write(&first, Format::Dst, Lock::NONE).unwrap();
        let file = |name: &str, bytes: &[u8]| zip::Filed {
            name: name.into(),
            bytes: bytes.to_vec(),
        };
        let manifest = b"<EmbroideryManifest><StitchData>needle.dst</StitchData></EmbroideryManifest>";
        let cse = |dst: &[u8]| zip::zip(&[file("Manifest.xml", manifest), file("needle.dst", dst)]);
        let whole = open_machine_file(&cse(&dst), "cse").unwrap();
        let cut = open_machine_file(&cse(&dst[..dst.len() / 2]), "cse").unwrap();
        assert!(cut.cut_short && !whole.cut_short);
        assert!(plan(&cut.design).stitch_count() < plan(&whole.design).stitch_count());
        // A CSE cut short itself has lost the list of its files, at its
        // end: nothing can be found in it.
        let archive = cse(&dst);
        assert!(open_machine_file(&archive[..archive.len() - 10], "cse").is_err());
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

    #[test]
    fn a_picture_of_the_stitches_draws_each_thread_as_wide_as_it_lies() {
        // Every thread's line as wide as the app's work area draws it,
        // and no other width anywhere: the cloth seen between the rows
        // is the cloth the person sees there.
        let d = sample();
        let sewn = plan_to_svg(&plan(&d), d.hoop);
        let wide = format!(r#"stroke-width="{}""#, num(crate::plan::THREAD_WIDTH));
        assert_eq!(sewn.matches(&wide).count(), 3, "{sewn}");
        assert_eq!(sewn.matches("stroke-width=").count(), 3, "{sewn}");
        // (The worksheet's and the proof's picture is the same.)
        let page = worksheet(&plan(&d), d.hoop, &Worksheet::default());
        assert!(page.contains(&wide), "{page}");
        assert!(!page.contains(r#"stroke-width="0.3""#), "{page}");
    }
}
