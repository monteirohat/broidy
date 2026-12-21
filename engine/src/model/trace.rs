//! A picture made shapes to sew: its colors made a few threads, what's
//! of each color an area to fill, and what's too narrow to fill a line.
//!
//! The picture's regions and their outlines are found by VectorCraft's
//! Image Trace (`vendor/vectorcraft-trace`), which places an edge to a
//! fraction of a pixel: flat art by its own colors, anything else in as
//! many colors as there are threads to sew it in. What's made of them
//! for sewing is done here. Colors too near each other are one thread,
//! and there are no more threads than asked for. The ground the picture
//! is on is left as cloth, whatever its color, and that color shut
//! inside a shape is sewn. Each thread's areas are sewn the larger
//! first and run a little way under what's sewn after them, so that no
//! cloth shows between them. And what's nowhere wide enough to fill is
//! a satin column, or narrower still a running stitch down its middle.

use super::color::Color;
use super::design::{Design, Object, ObjectId};
use super::reference::ReferenceId;
use super::stitch::{FillStitch, RunStitch, SatinStitch, Stitch};
use crate::geom::{Area, FillRule, Fit, Path, Point, Polygon, Subpath, Transform, polyline, pt};
use crate::raster::{Raster, RasterError};
use crate::stitch::columns::columns;
use vectorcraft_trace as tracer;

/// How a picture is made shapes. Millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trace {
    /// The most threads it's sewn in (from 2 to 16): the ground left
    /// as cloth isn't one of them. Fewer, where the picture hasn't that
    /// many colors that differ.
    pub threads: usize,
    /// An area smaller than this, mm², is left to what's round it.
    pub smallest: f64,
    /// How far an area runs under those sewn over it.
    pub overlap: f64,
    /// Sewn too: the ground the picture is on (the color most of its
    /// edge is). Else that's left as cloth.
    pub ground: bool,
    /// What's nowhere wider than this is sewn as a line: a satin
    /// column, or a running stitch down its middle where it's under
    /// [`RUN`] wide. Nothing (0): what's too narrow to fill is left
    /// out.
    pub lines: f64,
    /// Specks and grain up to about this far across, mm, are smoothed
    /// out of the picture before its colors are found, and the edges
    /// between its colors made smooth: so a photograph's grain isn't
    /// sewn as scraps, slivers and holes along those edges. Nothing (0):
    /// the picture is traced as it is.
    pub smoothing: f64,
}

impl Default for Trace {
    fn default() -> Trace {
        Trace {
            threads: 6,
            smallest: 2.0,
            overlap: 0.3,
            ground: false,
            lines: 2.0,
            smoothing: 0.0,
        }
    }
}

/// A line narrower than this is a running stitch, not a satin column.
pub const RUN: f64 = 0.8;
/// A picture of more pixels than this is looked at coarser.
const MOST_PIXELS: u64 = 16_000_000;
/// And so is one whose pixels are less than this across where it lies:
/// finer than a needle sews, and only longer to look at.
const GRAIN: f64 = 0.1;
/// What's narrower than this isn't an area to fill.
const THIN: f64 = 0.5;
/// Two colors this near each other (as the eye measures them) are one
/// thread, unless one of them is white and the other isn't.
const ALIKE: f64 = 9.0;
/// A color is white when each of its parts is this or more, of 255. A
/// light gray isn't, however near white it is: it's a thread of its own.
const WHITE: u8 = 245;
/// An outline round less than this, mm², is left out.
const FLECK: f64 = 0.25;
/// A running stitch shorter than this is left out.
const SHORT: f64 = 1.5;
/// A narrow part of a wider area is a line of its own when it's this
/// long: shorter, it's the area's point or corner.
const LONG: f64 = 4.0;
/// How much wider than itself a line is cut off the area it runs from.
const CUT: f64 = 0.02;
/// A narrow area is a satin column when its strokes are this many times
/// as long as they're wide: else it's a dot, and filled.
const SLENDER: f64 = 2.0;
/// The most points the outlines may have: more, and the smallest areas
/// are left to what's round them until there are fewer.
const MOST_ANCHORS: usize = 60_000;
/// How near the outlines are kept to where the tracer drew them.
const FINE: f64 = 0.01;
/// How areas' outlines are drawn in curves, and lines down the middle
/// of what's narrow.
const OUTLINE: Fit = Fit {
    tolerance: 0.05,
    corner: Some(40.0),
};
const LINE: Fit = Fit {
    tolerance: 0.06,
    corner: Some(40.0),
};

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn white(color: [f64; 3]) -> bool {
    let rgb = Color::from_lab(color);
    rgb.r.min(rgb.g).min(rgb.b) >= WHITE
}

/// How unlike two colors are: white is never like what isn't.
fn unlike(a: [f64; 3], b: [f64; 3]) -> f64 {
    match white(a) == white(b) {
        true => apart(a, b),
        false => apart(a, b).max(ALIKE),
    }
}

/// The picture's regions as the tracer finds them, in the order they're
/// painted, and whether they lie over each other (flat art's do: a
/// shape inside another lies on it whole). `speck` is the smallest
/// region kept, in pixels. None, of a picture it can't make regions of.
fn regions(picture: &tracer::Raster, threads: usize, speck: f64) -> Option<(tracer::TraceResult, bool)> {
    let mut noise = speck.max(0.0);
    for _ in 0..3 {
        // (Flat art drops what's under a tenth of its noise.)
        let flat = tracer::TraceParams {
            mode: tracer::Mode::Logo,
            colors: threads.clamp(2, 10) as u32,
            paths: 60.0,
            corners: 50.0,
            noise: (noise * 10.0).round().clamp(0.0, 1e7) as u32,
            snap_curves_to_lines: true,
            ..tracer::TraceParams::default()
        };
        let toned = tracer::TraceParams {
            mode: tracer::Mode::Color,
            palette: tracer::Palette::Limited,
            colors: threads as u32,
            paths: 60.0,
            corners: 60.0,
            noise: noise.round().clamp(0.0, 1e6) as u32,
            snap_curves_to_lines: true,
            ..tracer::TraceParams::default()
        };
        let found = match tracer::trace_within(picture, &flat, MOST_ANCHORS) {
            Err(tracer::TraceError::NotFlat { .. }) => {
                tracer::trace_within(picture, &toned, MOST_ANCHORS).map(|found| (found, false))
            }
            found => found.map(|found| (found, true)),
        };
        match found {
            Ok(found) => return Some(found),
            Err(tracer::TraceError::TooComplex { .. }) => noise = noise.max(4.0) * 4.0,
            Err(_) => return None,
        }
    }
    None
}

/// The farthest a pixel's neighbors are looked at to smooth it, each
/// way: more is slow, and smoothes away what's no speck.
const MOST_REACH: f64 = 24.0;

/// The picture smoothed, `reach` pixels each way, and in `colors` colors
/// at most: each part of each pixel the middle of those round it (so a
/// speck, or the grain, smaller than about that square goes, and an edge
/// stays where it was); then its colors found, and each pixel the color
/// most of those round it are (so an edge between two shades the grain
/// left ragged is smooth, and what's left of the grain between them
/// gone). Flat, in its colors, to be traced as flat art is.
fn smoothed(picture: &tracer::Raster, reach: usize, colors: usize) -> tracer::Raster {
    let (wide, tall) = (picture.width as usize, picture.height as usize);
    let Ok(middle) = tracer::Raster::new(picture.width, picture.height, medians(&picture.rgba, wide, tall, reach))
    else {
        return picture.clone();
    };
    let toned = tracer::TraceParams {
        mode: tracer::Mode::Color,
        palette: tracer::Palette::Limited,
        colors: colors as u32,
        ..tracer::TraceParams::default()
    };
    let found = tracer::quantize(&middle, &toned);
    if found.labels.len() != wide * tall || found.palette.is_empty() {
        return middle;
    }
    let kinds = found.palette.len();
    let mut labels: Vec<usize> = (found.labels.iter())
        .map(|&label| usize::from(label).min(kinds))
        .collect();
    // (Twice: once leaves a little of the raggedness.)
    for _ in 0..2 {
        labels = most_round(&labels, wide, tall, reach, kinds + 1);
    }
    let rgba = (labels.iter())
        .flat_map(|&label| match found.palette.get(label) {
            Some(color) => [color[0], color[1], color[2], 255],
            // (What's clear stays so.)
            None => [0; 4],
        })
        .collect();
    tracer::Raster::new(picture.width, picture.height, rgba).unwrap_or(middle)
}

/// Each part of each pixel (`rgba`, `wide` × `tall` of them) made the
/// middle of that part of those up to `reach` away across and down: a
/// square of them, the picture's edge standing for what's past it.
fn medians(rgba: &[u8], wide: usize, tall: usize, reach: usize) -> Vec<u8> {
    let mut out = vec![0; rgba.len()];
    if wide == 0 || tall == 0 {
        return out;
    }
    let reach = reach as isize;
    let at = |x: isize, y: isize, part: usize| {
        let (x, y) = (
            x.clamp(0, wide as isize - 1) as usize,
            y.clamp(0, tall as isize - 1) as usize,
        );
        usize::from(rgba[(y * wide + x) * 4 + part])
    };
    // (The middle of so many is the one with half of them before it.)
    let half = ((2 * reach + 1) * (2 * reach + 1) / 2) as u32;
    for y in 0..tall as isize {
        // How many of each value each part has among those round the
        // pixel: moved along the row a column at a time.
        let mut counts = [[0u32; 256]; 4];
        for down in y - reach..=y + reach {
            for across in -reach..=reach {
                for (part, count) in counts.iter_mut().enumerate() {
                    count[at(across, down, part)] += 1;
                }
            }
        }
        for x in 0..wide as isize {
            if x > 0 {
                for down in y - reach..=y + reach {
                    for (part, count) in counts.iter_mut().enumerate() {
                        count[at(x - reach - 1, down, part)] -= 1;
                        count[at(x + reach, down, part)] += 1;
                    }
                }
            }
            for (part, count) in counts.iter().enumerate() {
                let (mut value, mut before) = (0, count[0]);
                while before <= half {
                    value += 1;
                    before += count[value];
                }
                out[(y as usize * wide + x as usize) * 4 + part] = value as u8;
            }
        }
    }
    out
}

/// Each pixel's label (from 0 to `kinds`, less one) made the one most
/// of those up to `reach` away across and down have: its own, where
/// that's as many as any. The picture's edge stands for what's past it.
fn most_round(labels: &[usize], wide: usize, tall: usize, reach: usize, kinds: usize) -> Vec<usize> {
    let mut out = labels.to_vec();
    if wide == 0 || tall == 0 {
        return out;
    }
    let reach = reach as isize;
    let at = |x: isize, y: isize| {
        let (x, y) = (
            x.clamp(0, wide as isize - 1) as usize,
            y.clamp(0, tall as isize - 1) as usize,
        );
        labels[y * wide + x]
    };
    for y in 0..tall as isize {
        let mut counts = vec![0u32; kinds];
        for down in y - reach..=y + reach {
            for across in -reach..=reach {
                counts[at(across, down)] += 1;
            }
        }
        for x in 0..wide as isize {
            if x > 0 {
                for down in y - reach..=y + reach {
                    counts[at(x - reach - 1, down)] -= 1;
                    counts[at(x + reach, down)] += 1;
                }
            }
            let own = at(x, y);
            let most = (0..kinds).max_by_key(|&kind| (counts[kind], kind == own, usize::MAX - kind));
            out[y as usize * wide + x as usize] = most.unwrap_or(own);
        }
    }
    out
}

/// One thread: its color as the eye measures it, and what's sewn in it.
struct Thread {
    color: [f64; 3],
    area: Area,
}

/// The threads the regions are sewn in: each region's color a thread,
/// then those too alike made one, and the nearest two made one until
/// there are no more than `most` (see [`fewer`]).
fn threads(regions: Vec<([u8; 3], Area)>, most: usize) -> Vec<Thread> {
    let mut threads: Vec<([u8; 3], Thread)> = Vec::new();
    for (rgb, area) in regions {
        if area.is_empty() {
            continue;
        }
        match threads.iter_mut().find(|(known, _)| *known == rgb) {
            Some((_, thread)) => thread.area = thread.area.union(&area),
            None => {
                let color = Color::rgb(rgb[0], rgb[1], rgb[2]).lab();
                threads.push((rgb, Thread { color, area }));
            }
        }
    }
    let mut threads: Vec<Thread> = threads.into_iter().map(|(_, thread)| thread).collect();
    fewer(&mut threads, most);
    threads
}

/// Makes one thread of the two most alike, while two are too alike to
/// tell apart or there are more than `most`.
fn fewer(threads: &mut Vec<Thread>, most: usize) {
    loop {
        let nearest = (0..threads.len())
            .flat_map(|a| (a + 1..threads.len()).map(move |b| (a, b)))
            .map(|(a, b)| (unlike(threads[a].color, threads[b].color), a, b))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((far, a, b)) = nearest else {
            break;
        };
        if far >= ALIKE && threads.len() <= most {
            break;
        }
        let other = threads.remove(b);
        let thread = &mut threads[a];
        let (own, more) = (thread.area.area(), other.area.area());
        if own + more > 0.0 {
            for (part, other) in thread.color.iter_mut().zip(other.color) {
                *part = (*part * own + other * more) / (own + more);
            }
        }
        thread.area = thread.area.union(&other.area);
    }
}

fn piece(polygon: &Polygon) -> Area {
    Area {
        polygons: vec![polygon.clone()],
    }
}

/// Takes away the ground: the thread most of the picture's edge is,
/// where it reaches the edge. (The same color shut inside a shape is
/// part of the picture.) `edge` is how far in from the picture's sides
/// counts as its edge.
fn without_ground(threads: &mut Vec<Thread>, place: Transform, edge: f64) {
    let corners = [pt(0.0, 0.0), pt(1.0, 0.0), pt(1.0, 1.0), pt(0.0, 1.0)].map(|p| place.apply(p));
    let frame = Area::from_rings(&[corners.to_vec()], FillRule::NonZero);
    let round = frame.difference(&frame.offset(-edge));
    let on_edge = |area: &Area| area.intersection(&round).area();
    let ground = (threads.iter().enumerate())
        .map(|(k, thread)| (k, on_edge(&thread.area)))
        .max_by(|a, b| a.1.total_cmp(&b.1));
    let Some((ground, most)) = ground else {
        return;
    };
    if most * 2.0 < round.area() {
        return;
    }
    (threads[ground].area.polygons).retain(|polygon| on_edge(&piece(polygon)) <= edge * edge * 0.01);
    if threads[ground].area.is_empty() {
        threads.remove(ground);
    }
}

/// How a part of the picture is sewn. In the order they're sewn in:
/// what's filled, then the columns, then the lines over them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Sewn {
    Fill,
    Satin,
    Run,
}

/// What's sewn one way in one thread: the cloth it covers and, of a
/// running stitch, the lines it goes along (each closed or not).
struct Part {
    thread: usize,
    sewn: Sewn,
    area: Area,
    lines: Vec<(Vec<Point>, bool)>,
}

/// The lines down the middle of each stroke of `area`, with how wide
/// its widest is.
fn middles(area: &Area) -> (Vec<(Vec<Point>, bool)>, f64) {
    let found = columns(area);
    let lines = (found.rails.iter())
        .map(|rails| (rails.middle(), rails.closed))
        .filter(|(line, _)| line.len() >= 2)
        .collect();
    (lines, found.widest)
}

fn length(lines: &[(Vec<Point>, bool)]) -> f64 {
    lines.iter().map(|(line, _)| polyline::length(line)).sum()
}

/// Whether `area` is nowhere as wide as `wide`.
fn narrower(area: &Area, wide: f64) -> bool {
    area.offset(-wide / 2.0).is_empty()
}

/// Sorts one thread's areas by how they're sewn. With `lines`: what's
/// nowhere that wide is a satin column, and under [`RUN`] a running
/// stitch; and a narrow part that runs a long way off a wider area is a
/// running stitch of its own. Without: what's too thin to fill is left
/// out. `least` is the smallest area sewn at all.
fn sorted(thread: usize, area: &Area, lines: f64, least: f64) -> Vec<Part> {
    let run = RUN.min(lines);
    let mut fill = Area::empty();
    let mut satin = Area::empty();
    let mut ran: (Area, Vec<(Vec<Point>, bool)>) = (Area::empty(), Vec::new());
    for polygon in &area.polygons {
        let mut whole = piece(polygon);
        if whole.area() < least {
            continue;
        }
        if lines <= 0.0 {
            if !narrower(&whole, THIN) {
                fill = fill.union(&whole);
            }
            continue;
        }
        if narrower(&whole, run) {
            let (middles, _) = middles(&whole);
            if length(&middles) >= SHORT {
                ran.0 = ran.0.union(&whole);
                ran.1.extend(middles);
            }
            continue;
        }
        if narrower(&whole, lines) {
            let (middles, widest) = middles(&whole);
            match length(&middles) >= SLENDER * widest && widest > 0.0 {
                true => satin = satin.union(&whole),
                false => fill = fill.union(&whole),
            }
            continue;
        }
        // What's left of it when the narrow parts are taken off: each
        // of those that's long is a line.
        let wide = whole.offset(-run / 2.0).offset(run / 2.0 + 0.05);
        for narrow in &whole.difference(&wide).polygons {
            let narrow = piece(narrow);
            let (middles, _) = middles(&narrow);
            if length(&middles) >= LONG {
                // (Cut off a little wide: cut along its own edge, it
                // leaves slivers of that edge behind.)
                whole = whole.difference(&narrow.offset(CUT));
                ran.0 = ran.0.union(&narrow);
                ran.1.extend(middles);
            }
        }
        fill = fill.union(&whole);
    }
    [
        (Sewn::Fill, fill, Vec::new()),
        (Sewn::Satin, satin, Vec::new()),
        (Sewn::Run, ran.0, ran.1),
    ]
    .into_iter()
    .filter(|(_, area, _)| !area.is_empty())
    .map(|(sewn, area, lines)| Part {
        thread,
        sewn,
        area,
        lines,
    })
    .collect()
}

/// An area's outline in curves: round each of its pieces and each hole.
fn outline(area: &Area) -> Path {
    Path {
        // (A fleck where three areas meet is nothing to sew, nor a
        // hole to leave.)
        subpaths: (area.rings())
            .filter(|ring| polyline::signed_area(ring).abs() >= FLECK)
            .filter_map(|ring| OUTLINE.line(ring, true))
            .collect(),
    }
}

/// What a picture is found to hold, where it lies on the page.
pub(super) struct Found {
    /// Each region's color and the cloth it covers, in the order they're
    /// painted: the one at the back first.
    pub regions: Vec<([u8; 3], Area)>,
    /// Whether they lie over each other (see [`regions`]): where they
    /// do, a region is whole under those painted after it.
    pub stacked: bool,
    /// How far across a pixel is, on the page.
    pub pixel: f64,
}

/// The regions of a picture laid by `place` (see [`trace`]), in `colors`
/// colors at most, none of them smaller than `smallest` mm², its grain
/// smoothed out first over `smoothing` mm. None, of a picture with
/// nothing to find or laid nowhere.
pub(super) fn found(picture: &Raster, place: Transform, colors: usize, smallest: f64, smoothing: f64) -> Option<Found> {
    let (across, down) = (
        place.apply_vector(pt(1.0, 0.0)).length(),
        place.apply_vector(pt(0.0, 1.0)).length(),
    );
    if !(across.is_finite() && down.is_finite() && across > 1e-6 && down > 1e-6) {
        return None;
    }
    let pixels = tracer::Raster::new(picture.width(), picture.height(), picture.rgba().to_vec()).ok()?;
    let looked_at = MOST_PIXELS.min(((across / GRAIN).ceil() * (down / GRAIN).ceil()).max(1.0) as u64);
    let pixels = match u64::from(pixels.width) * u64::from(pixels.height) > looked_at {
        true => tracer::Raster::fitted(&pixels, looked_at),
        false => pixels,
    };
    let (wide, tall) = (f64::from(pixels.width.max(1)), f64::from(pixels.height.max(1)));
    let pixel = ((across / wide) * (down / tall)).sqrt();
    // (Its grain smoothed out first, where that's asked: as many pixels
    // each way as make half of what's smoothed away.)
    let reach = (smoothing.max(0.0) / (2.0 * pixel)).round();
    let pixels = match reach >= 1.0 {
        true => smoothed(&pixels, reach.min(MOST_REACH) as usize, colors),
        false => pixels,
    };
    let (found, stacked) = regions(&pixels, colors, smallest.max(0.0) / (pixel * pixel))?;
    let on_page = |p: kurbo::Point| place.apply(pt(p.x / wide, p.y / tall));
    let mut seen: Vec<([u8; 3], Area)> = Vec::new();
    for region in found.paths.iter().filter(|region| region.stroke.is_none()) {
        let mut rings: Vec<Vec<Point>> = Vec::new();
        let curves = region.path.to_bezpath();
        kurbo::flatten(
            curves.elements().iter().copied(),
            (FINE / pixel).max(0.002),
            |piece| match piece {
                kurbo::PathEl::MoveTo(p) => rings.push(vec![on_page(p)]),
                kurbo::PathEl::LineTo(p) => {
                    if let Some(ring) = rings.last_mut() {
                        ring.push(on_page(p));
                    }
                }
                _ => {}
            },
        );
        seen.push((region.color, Area::from_rings(&rings, FillRule::NonZero)));
    }
    Some(Found {
        regions: seen,
        stacked,
        pixel,
    })
}

/// The shapes a picture is sewn as, in the order they're sewn: what's
/// filled, the largest first, then the satin columns, then the running
/// stitches; an object for each thread of each. `place` is where the
/// picture lies: what takes it as a square of one by one (its top left
/// at nothing) to the page. None, of a picture with nothing in it, or
/// laid nowhere.
pub fn trace(picture: &Raster, place: Transform, how: &Trace) -> Vec<Object> {
    // (One more color is looked for where the ground is to be left as
    // cloth: it's a color of the picture, and no thread.)
    let most = how.threads.clamp(2, 16);
    let looked_for = most + usize::from(!how.ground);
    let Some(found) = found(picture, place, looked_for, how.smallest, how.smoothing) else {
        return Vec::new();
    };
    let pixel = found.pixel;
    // Each region as the cloth it covers, on the page: of those that
    // lie over each other, what shows of it.
    let mut over = Area::empty();
    let mut seen: Vec<([u8; 3], Area)> = Vec::new();
    for (color, whole) in found.regions.into_iter().rev() {
        if found.stacked {
            seen.push((color, whole.difference(&over)));
            over = over.union(&whole);
        } else {
            seen.push((color, whole));
        }
    }
    seen.reverse();
    let mut threads = threads(seen, looked_for);
    if !how.ground {
        without_ground(&mut threads, place, 1.5 * pixel);
        // (With no ground to leave, or one whose color is sewn where
        // it's shut inside a shape, that's one too many.)
        fewer(&mut threads, most);
    }
    if threads.is_empty() {
        return Vec::new();
    }
    let least = how.smallest.max(FLECK);
    let mut parts: Vec<(Part, f64)> = (threads.iter().enumerate())
        .flat_map(|(k, thread)| sorted(k, &thread.area, how.lines.max(0.0), least))
        .map(|part| {
            let size = part.area.area();
            (part, size)
        })
        .collect();
    // What's filled, the largest first; then the columns; then the
    // lines. Each fill runs a little way under what's sewn after it.
    parts.sort_by(|(a, a_size), (b, b_size)| {
        (a.sewn.cmp(&b.sewn))
            .then(b_size.total_cmp(a_size))
            .then(a.thread.cmp(&b.thread))
    });
    let mut over = Area::empty();
    let mut objects: Vec<Object> = Vec::new();
    for (part, _) in parts.into_iter().rev() {
        let thread = Color::from_lab(threads[part.thread].color);
        let (path, stitch) = match part.sewn {
            Sewn::Fill => {
                let area = match how.overlap > 0.0 && !over.is_empty() {
                    true => (part.area).union(&part.area.offset(how.overlap).intersection(&over)),
                    false => part.area.clone(),
                };
                (outline(&area), Stitch::Fill(FillStitch::default()))
            }
            Sewn::Satin => (outline(&part.area), Stitch::Satin(SatinStitch::auto())),
            Sewn::Run => {
                let subpaths: Vec<Subpath> = (part.lines.iter())
                    .filter_map(|(line, closed)| LINE.line(line, *closed))
                    .collect();
                (Path { subpaths }, Stitch::Run(RunStitch::default()))
            }
        };
        over = over.union(&part.area);
        if path.subpaths.is_empty() {
            continue;
        }
        let mut object = Object::new(path, stitch, thread);
        if part.sewn != Sewn::Run {
            object.fill_rule = FillRule::EvenOdd;
        }
        objects.push(object);
    }
    objects.reverse();
    objects
}

impl Design {
    /// Makes shapes to sew of a picture laid on the page (see
    /// [`trace`]): added over everything, where the picture lies, as
    /// one group named as the picture is. The picture stays where it
    /// was. The new objects' ids: none, where it has nothing to sew.
    pub fn trace_reference(&mut self, id: ReferenceId, how: &Trace) -> Result<Vec<ObjectId>, RasterError> {
        let Some(reference) = self.reference(id) else {
            return Ok(Vec::new());
        };
        let place = reference.place;
        let Some(image) = self.image(reference.image) else {
            return Ok(Vec::new());
        };
        let name = image.name.clone();
        let picture = Raster::decode(image.data())?;
        let ids: Vec<ObjectId> = (trace(&picture, place, how).into_iter())
            .map(|object| self.add(object.named(name.clone())))
            .collect();
        if ids.len() > 1 {
            self.group(&ids, name);
        }
        Ok(ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Rect;
    use crate::model::SatinColumn;

    const WHITE: [f64; 3] = [255.0, 255.0, 255.0];
    const RED: [f64; 3] = [200.0, 30.0, 40.0];
    const BLUE: [f64; 3] = [20.0, 60.0, 160.0];
    const DARK: [f64; 3] = [20.0, 20.0, 20.0];
    const SKY: [f64; 3] = [170.0, 205.0, 235.0];

    /// A picture 300 by 200 drawn by `at` (which gives a color for a
    /// place, or None for nothing there), its edges softened as a
    /// drawing program's are.
    fn painted(at: impl Fn(f64, f64) -> Option<[f64; 3]>) -> Raster {
        Raster::from_fn(300, 200, |x, y| {
            let (mut sum, mut solid) = ([0.0; 3], 0.0);
            for k in 0..9 {
                let (px, py) = (
                    f64::from(x) + (f64::from(k % 3) + 0.5) / 3.0,
                    f64::from(y) + (f64::from(k / 3) + 0.5) / 3.0,
                );
                if let Some(color) = at(px, py) {
                    for (sum, part) in sum.iter_mut().zip(color) {
                        *sum += part;
                    }
                    solid += 1.0;
                }
            }
            if solid == 0.0 {
                return [0, 0, 0, 0];
            }
            [
                (sum[0] / solid) as u8,
                (sum[1] / solid) as u8,
                (sum[2] / solid) as u8,
                (solid / 9.0 * 255.0) as u8,
            ]
        })
    }

    /// A red disc with a blue square over part of it, a hairline, and a
    /// speck: on `ground`.
    fn badge(ground: Option<[f64; 3]>) -> Raster {
        painted(move |x, y| {
            if (150.0..230.0).contains(&x) && (80.0..160.0).contains(&y) {
                Some(BLUE)
            } else if (x - 110.0).hypot(y - 100.0) <= 70.0 {
                Some(RED)
            } else if ((y - 20.0).abs() <= 0.6 && (220.0..290.0).contains(&x)) || (x - 270.0).hypot(y - 170.0) <= 3.0 {
                Some(DARK)
            } else {
                ground
            }
        })
    }

    /// Laid 60 mm wide (a pixel a fifth of a millimetre), its middle at
    /// the page's.
    fn laid() -> Transform {
        Transform::translate(pt(-30.0, -20.0)).then_first(Transform::scale(60.0, 40.0))
    }

    fn near(color: Color, want: [f64; 3]) -> bool {
        apart(
            color.lab(),
            Color::rgb(want[0] as u8, want[1] as u8, want[2] as u8).lab(),
        ) < 4.0
    }

    fn area_of(object: &Object) -> Area {
        Area::from_path(&object.path, object.fill_rule, 0.02)
    }

    fn filled(found: &[Object]) -> Vec<&Object> {
        (found.iter())
            .filter(|object| matches!(object.stitch, Stitch::Fill(_)))
            .collect()
    }

    /// How many threads they're sewn in.
    fn spools(found: &[Object]) -> usize {
        let mut threads: Vec<(u8, u8, u8)> = (found.iter())
            .map(|object| (object.thread.r, object.thread.g, object.thread.b))
            .collect();
        threads.sort();
        threads.dedup();
        threads.len()
    }

    fn within(b: Rect, want: Rect, by: f64) -> bool {
        (b.min - want.min).length() < by && (b.max - want.max).length() < by
    }

    #[test]
    fn a_picture_s_colors_are_areas_to_fill_the_largest_first_and_a_hairline_is_a_line() {
        let found = trace(&badge(Some(WHITE)), laid(), &Trace::default());
        // The disc, then the square over it, then the hairline: not the
        // white it's on, or the speck.
        assert_eq!(
            found.len(),
            3,
            "{:?}",
            found.iter().map(|o| o.thread).collect::<Vec<_>>()
        );
        let (disc, square, hairline) = (&found[0], &found[1], &found[2]);
        assert!(
            near(disc.thread, RED) && near(square.thread, BLUE),
            "{:?} {:?}",
            disc.thread,
            square.thread
        );
        assert!(matches!(disc.stitch, Stitch::Fill(_)) && matches!(square.stitch, Stitch::Fill(_)));
        // Where they were drawn, to a twentieth of a millimetre.
        let b = square.path.tight_bounds();
        assert!(within(b, Rect::new(pt(0.0, -4.0), pt(16.0, 12.0)), 0.05), "{b:?}");
        let b = disc.path.tight_bounds();
        assert!(
            (b.min - pt(-22.0, -14.0)).length() < 0.05 && (b.max.y - 14.0).abs() < 0.05,
            "{b:?}"
        );
        // The square is its four corners and four sides, not a line of
        // steps.
        assert!(
            square.path.subpaths.len() == 1 && square.path.subpaths[0].segments.len() <= 6,
            "{:?}",
            square.path
        );
        assert!((area_of(square).area() - 256.0).abs() < 1.0);
        assert!(
            disc.path.subpaths[0].segments.len() <= 24,
            "{}",
            disc.path.subpaths[0].segments.len()
        );
        // The disc runs a little way under the square along the edges
        // they share (some 21 mm of them), and no further.
        let under = area_of(disc).intersection(&area_of(square));
        assert!((5.0..7.5).contains(&under.area()), "{}", under.area());
        assert!(under.intersection(&area_of(square).offset(-0.45)).is_empty());
        // The hairline, a quarter of a millimetre wide, is a running
        // stitch along it.
        assert!(matches!(hairline.stitch, Stitch::Run(_)), "{:?}", hairline.stitch);
        let b = hairline.path.tight_bounds();
        assert!(within(b, Rect::new(pt(14.0, -16.0), pt(28.0, -16.0)), 0.4), "{b:?}");
        // With no lines asked for, it's left out.
        let plain = Trace {
            lines: 0.0,
            ..Trace::default()
        };
        assert_eq!(trace(&badge(Some(WHITE)), laid(), &plain).len(), 2);
    }

    #[test]
    fn a_round_outline_is_kept_within_a_tenth_of_a_millimetre() {
        let found = trace(&badge(Some(WHITE)), laid(), &Trace::default());
        // The disc's edge, away from the square over it: 14 mm from
        // its middle, all the way round.
        let (middle, edge) = (pt(-8.0, 0.0), area_of(&found[0]));
        let rings: Vec<&Vec<Point>> = edge.rings().collect();
        let mut worst = 0.0f64;
        for turn in (60..300).step_by(5) {
            let turn = f64::from(turn).to_radians();
            let at = middle + pt(turn.cos(), turn.sin()) * 14.0;
            let off = (rings.iter())
                .filter_map(|ring| polyline::nearest(&polyline::closed(ring), at))
                .map(|nearest| nearest.point.distance(at))
                .fold(f64::INFINITY, f64::min);
            worst = worst.max(off);
        }
        assert!(worst < 0.08, "{worst}");
    }

    #[test]
    fn a_picture_finer_than_a_needle_sews_is_looked_at_coarser_and_found_the_same() {
        // Thirty pixels to the millimetre, where ten are looked at: a
        // disc 14 mm from its middle to its edge, hard-edged.
        let fine = Raster::from_fn(1800, 1200, |x, y| {
            let inside = (f64::from(x) + 0.5 - 900.0).hypot(f64::from(y) + 0.5 - 600.0) <= 420.0;
            if inside { [200, 30, 40, 255] } else { [255; 4] }
        });
        let found = trace(&fine, laid(), &Trace::default());
        assert_eq!((found.len(), filled(&found).len()), (1, 1));
        assert!(near(found[0].thread, RED));
        let edge = area_of(&found[0]);
        let rings: Vec<&Vec<Point>> = edge.rings().collect();
        let mut worst = 0.0f64;
        for turn in (0..360).step_by(5) {
            let turn = f64::from(turn).to_radians();
            let at = pt(turn.cos(), turn.sin()) * 14.0;
            let off = (rings.iter())
                .filter_map(|ring| polyline::nearest(&polyline::closed(ring), at))
                .map(|nearest| nearest.point.distance(at))
                .fold(f64::INFINITY, f64::min);
            worst = worst.max(off);
        }
        assert!(worst < 0.08, "{worst}");
    }

    #[test]
    fn the_ground_is_sewn_only_when_asked_and_nothing_is_never_sewn() {
        let with = Trace {
            ground: true,
            ..Trace::default()
        };
        let found = trace(&badge(Some(WHITE)), laid(), &with);
        assert_eq!((found.len(), filled(&found).len()), (4, 3));
        // The largest first: the ground, with the shapes run under.
        assert!(near(found[0].thread, WHITE) && near(found[1].thread, RED));
        assert!((area_of(&found[0]).bounds().width() - 60.0).abs() < 0.2);
        // On nothing, there's no ground to take away or to sew.
        for how in [Trace::default(), with] {
            let found = trace(&badge(None), laid(), &how);
            assert_eq!(filled(&found).len(), 2);
            assert!(near(found[0].thread, RED) && near(found[1].thread, BLUE));
        }
        // And a picture of nothing is no shapes.
        assert!(trace(&painted(|_, _| None), laid(), &Trace::default()).is_empty());
        assert!(trace(&badge(None), Transform::scale(0.0, 0.0), &Trace::default()).is_empty());
    }

    #[test]
    fn the_ground_is_left_whatever_its_color_and_white_inside_a_shape_is_sewn() {
        // A blue sign with a white bar on it, on a sky-blue ground.
        let sign = painted(|x, y| {
            Some(if (140.0..160.0).contains(&x) && (60.0..140.0).contains(&y) {
                WHITE
            } else if (100.0..200.0).contains(&x) && (40.0..160.0).contains(&y) {
                BLUE
            } else {
                SKY
            })
        });
        let found = trace(&sign, laid(), &Trace::default());
        assert_eq!(
            found.len(),
            2,
            "{:?}",
            found.iter().map(|o| o.thread).collect::<Vec<_>>()
        );
        assert!(near(found[0].thread, BLUE) && near(found[1].thread, WHITE));
        assert!((area_of(&found[1]).area() - 64.0).abs() < 1.0);
        // Sewn too, when asked: the sky under them.
        let with = Trace {
            ground: true,
            ..Trace::default()
        };
        let found = trace(&sign, laid(), &with);
        assert_eq!(found.len(), 3);
        assert!(near(found[0].thread, SKY));
    }

    #[test]
    fn a_light_gray_is_a_thread_of_its_own_not_white() {
        // A gray disc on white, beside a blue square: the gray is sewn,
        // the white left as cloth.
        let on_white = |gray: f64| {
            painted(move |x, y| {
                Some(if (180.0..260.0).contains(&x) && (60.0..140.0).contains(&y) {
                    BLUE
                } else if (x - 90.0).hypot(y - 100.0) <= 50.0 {
                    [gray; 3]
                } else {
                    WHITE
                })
            })
        };
        for gray in [230.0, 238.0, 244.0] {
            let found = trace(&on_white(gray), laid(), &Trace::default());
            assert_eq!(found.len(), 2, "{gray}");
            assert!(found.iter().any(|o| near(o.thread, [gray; 3])), "{gray}");
        }
        // White, to each part: the ground's, and left as cloth.
        let found = trace(&on_white(248.0), laid(), &Trace::default());
        assert_eq!(found.len(), 1);
        assert!(near(found[0].thread, BLUE));
    }

    #[test]
    fn colors_too_alike_are_one_thread_in_one_piece() {
        // A disc, half of it one red and half a shade off it.
        let disc = painted(|x, y| {
            Some(match ((x - 150.0).hypot(y - 100.0) <= 60.0, x < 150.0) {
                (true, true) => RED,
                (true, false) => [212.0, 42.0, 50.0],
                _ => WHITE,
            })
        });
        let found = trace(&disc, laid(), &Trace::default());
        assert_eq!(
            found.len(),
            1,
            "{:?}",
            found.iter().map(|o| o.thread).collect::<Vec<_>>()
        );
        assert_eq!(found[0].path.subpaths.len(), 1);
        let area = area_of(&found[0]).area();
        assert!((area - std::f64::consts::PI * 144.0).abs() < 2.0, "{area}");
    }

    #[test]
    fn a_hole_stays_a_hole_and_the_ground_s_color_inside_a_shape_is_sewn() {
        // A ring: its middle is the ground's white, but shut in.
        let ring = painted(|x, y| {
            let far = (x - 150.0).hypot(y - 100.0);
            Some(if (40.0..=80.0).contains(&far) { BLUE } else { WHITE })
        });
        let found = trace(&ring, laid(), &Trace::default());
        assert_eq!(found.len(), 2);
        let (ring, middle) = (&found[0], &found[1]);
        assert!(near(ring.thread, BLUE) && near(middle.thread, WHITE));
        // The ring is filled round its hole (but for what runs under
        // the middle).
        assert_eq!((ring.path.subpaths.len(), ring.fill_rule), (2, FillRule::EvenOdd));
        let want = std::f64::consts::PI * (16.0f64.powi(2) - 8.0f64.powi(2));
        let area = area_of(ring).area();
        assert!(
            area > want && area < want + 0.4 * std::f64::consts::TAU * 8.0,
            "{area} {want}"
        );
        assert!((area_of(middle).area() - std::f64::consts::PI * 64.0).abs() < 2.0);
    }

    #[test]
    fn no_more_threads_than_asked_for_and_no_more_than_the_colors_there_are() {
        let two = Trace {
            threads: 2,
            ground: true,
            ..Trace::default()
        };
        assert_eq!(spools(&trace(&badge(Some(WHITE)), laid(), &two)), 2);
        // The ground left as cloth isn't one of them: on white or on
        // nothing, two threads are two sewn, and three are the disc's,
        // the square's and the hairline's.
        for ground in [Some(WHITE), Some(SKY), None] {
            for most in [2, 3] {
                let how = Trace {
                    threads: most,
                    ..Trace::default()
                };
                assert_eq!(spools(&trace(&badge(ground), laid(), &how)), most, "{ground:?}");
            }
        }
        let many = Trace {
            threads: 16,
            ground: true,
            ..Trace::default()
        };
        // (The blends along its soft edges aren't colors of its own.)
        assert_eq!(filled(&trace(&badge(Some(WHITE)), laid(), &many)).len(), 3);
        // A speck is sewn when nothing's too small to be.
        let fine = Trace {
            smallest: 0.0,
            ..Trace::default()
        };
        assert_eq!(filled(&trace(&badge(Some(WHITE)), laid(), &fine)).len(), 3);
    }

    #[test]
    fn a_photograph_is_sewn_in_no_more_threads_than_asked() {
        // A glow, its tones running into each other.
        let glow = Raster::from_fn(240, 160, |x, y| {
            let far = (f64::from(x) - 120.0).hypot(f64::from(y) - 80.0) / 144.0;
            let light = (1.0 - far).clamp(0.0, 1.0);
            [
                (40.0 + 200.0 * light) as u8,
                (30.0 + 150.0 * light) as u8,
                (60.0 + 90.0 * light) as u8,
                255,
            ]
        });
        for most in [3, 6] {
            let how = Trace {
                threads: most,
                ground: true,
                ..Trace::default()
            };
            let found = trace(&glow, laid(), &how);
            assert!((2..=most).contains(&spools(&found)), "{} of {most}", spools(&found));
            // Nearly all of it filled (a narrow band of a tone is a
            // line), each tone run a little under the next.
            let mut sewn = Area::empty();
            let mut each = 0.0;
            for object in filled(&found) {
                sewn = sewn.union(&area_of(object));
                each += area_of(object).area();
            }
            assert!(sewn.area() > 2400.0 * 0.97 && sewn.area() < 2401.0, "{}", sewn.area());
            assert!(each > sewn.area() * 1.005 && each < sewn.area() * 1.2, "{each}");
        }
    }

    /// A block, a bar 1.6 mm wide, and a line under half a millimetre
    /// wide: dark, on white.
    fn bars() -> Raster {
        painted(|x, y| {
            let along = (40.0..260.0).contains(&x);
            Some(
                if (100.0..200.0).contains(&x) && (120.0..180.0).contains(&y)
                    || along && (40.0..48.0).contains(&y)
                    || along && (80.0..82.0).contains(&y)
                {
                    DARK
                } else {
                    WHITE
                },
            )
        })
    }

    #[test]
    fn whats_narrow_is_a_satin_column_and_narrower_still_a_running_stitch() {
        let bars = bars();
        let found = trace(&bars, laid(), &Trace::default());
        assert_eq!(
            found.len(),
            3,
            "{:?}",
            found.iter().map(|o| &o.stitch).collect::<Vec<_>>()
        );
        let (block, bar, line) = (&found[0], &found[1], &found[2]);
        assert_eq!(spools(&found), 1);
        assert!(matches!(block.stitch, Stitch::Fill(_)));
        assert!((area_of(block).area() - 240.0).abs() < 1.0);
        let Stitch::Satin(satin) = &bar.stitch else {
            panic!("the bar is a satin column: {:?}", bar.stitch);
        };
        assert_eq!(satin.column, SatinColumn::Auto);
        assert!((area_of(bar).area() - 70.4).abs() < 1.0);
        assert!(matches!(line.stitch, Stitch::Run(_)));
        let b = line.path.tight_bounds();
        assert!(within(b, Rect::new(pt(-22.0, -3.8), pt(22.0, -3.8)), 0.5), "{b:?}");
        // Lines asked for only up to a millimetre wide: the bar is
        // filled with the block.
        let fine = Trace {
            lines: 1.0,
            ..Trace::default()
        };
        let found = trace(&bars, laid(), &fine);
        assert_eq!(found.len(), 2);
        assert!((area_of(&found[0]).area() - 310.4).abs() < 2.0);
        assert!(matches!(found[1].stitch, Stitch::Run(_)));
        // And none: it's filled too, and the line left out.
        let none = Trace {
            lines: 0.0,
            ..Trace::default()
        };
        let found = trace(&bars, laid(), &none);
        assert_eq!(found.len(), 1);
        assert!((area_of(&found[0]).area() - 310.4).abs() < 2.0);
    }

    #[test]
    fn a_long_tail_off_an_area_is_a_line_and_a_shape_s_points_stay_its_own() {
        // A balloon on its string, and a star.
        let star: Vec<(f64, f64)> = (0..10)
            .map(|k| {
                let far = if k % 2 == 0 { 60.0 } else { 24.0 };
                let turn = (f64::from(k) * 36.0 - 90.0).to_radians();
                (220.0 + far * turn.cos(), 100.0 + far * turn.sin())
            })
            .collect();
        let in_star = move |x: f64, y: f64| {
            (0..10).fold(false, |inside, k| {
                let (a, b) = (star[k], star[(k + 1) % 10]);
                inside ^ ((a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0))
            })
        };
        let drawn = painted(move |x, y| {
            let balloon = (x - 80.0).hypot(y - 60.0) <= 40.0;
            let string = (79.0..81.0).contains(&x) && (95.0..190.0).contains(&y);
            Some(if balloon || string || in_star(x, y) {
                DARK
            } else {
                WHITE
            })
        });
        let found = trace(&drawn, laid(), &Trace::default());
        assert_eq!(
            found.len(),
            2,
            "{:?}",
            found.iter().map(|o| &o.stitch).collect::<Vec<_>>()
        );
        let (shapes, string) = (&found[0], &found[1]);
        // The balloon and the star are filled, the star to its points
        // (the one furthest right is 25.4 mm from the middle).
        assert!(matches!(shapes.stitch, Stitch::Fill(_)));
        assert_eq!(shapes.path.subpaths.len(), 2);
        let b = shapes.path.tight_bounds();
        assert!((b.max.x - 25.41).abs() < 0.3, "{b:?}");
        // The string is a running stitch from the balloon down: the
        // balloon ends 8 mm below its middle, at 0, and the string at 18.
        assert!(matches!(string.stitch, Stitch::Run(_)));
        let b = string.path.tight_bounds();
        assert!(within(b, Rect::new(pt(-14.0, 0.0), pt(-14.0, 18.0)), 0.6), "{b:?}");
        assert!(b.max.y - area_of(shapes).bounds().max.y > 5.0);
    }

    #[test]
    fn whats_traced_is_sewn_each_part_of_it_as_its_kind() {
        let mut d = Design::new("sewn");
        let id = d
            .add_reference("bars", crate::raster::testing::png(&bars()), 60.0)
            .unwrap();
        let ids = d.trace_reference(id, &Trace::default()).unwrap();
        assert_eq!(ids.len(), 3);
        let plan = crate::plan::plan(&d);
        assert!(plan.notes.is_empty(), "{:?}", plan.notes);
        // The block's rows, the bar's stitches from side to side, and
        // the line's along it: each has its own.
        let sewn = |id: ObjectId| -> usize {
            (plan.blocks.iter())
                .flat_map(|block| &block.runs)
                .map(|run| {
                    (run.spans.iter().enumerate())
                        .filter(|(_, span)| span.object == id)
                        .map(|(k, span)| run.spans.get(k + 1).map_or(run.points.len(), |next| next.start) - span.start)
                        .sum::<usize>()
                })
                .sum()
        };
        let counts: Vec<usize> = ids.iter().map(|&id| sewn(id)).collect();
        assert!(counts[0] > 300 && counts[1] > 100 && counts[2] > 10, "{counts:?}");
        // One thread, and nothing a machine can't sew.
        assert_eq!(plan.blocks.len(), 1);
        let issues = crate::checks::check(&d, &plan);
        assert!(
            !issues
                .iter()
                .any(|issue| issue.severity == crate::checks::Severity::Error),
            "{issues:?}"
        );
    }

    #[test]
    fn a_reference_is_traced_where_it_lies() {
        let mut d = Design::new("traced");
        let file = crate::raster::testing::png(&badge(Some(WHITE)));
        let id = d.add_reference("badge", file, 60.0).unwrap();
        d.reference_mut(id)
            .unwrap()
            .transform(Transform::translate(pt(10.0, 5.0)));
        let ids = d.trace_reference(id, &Trace::default()).unwrap();
        assert_eq!((ids.len(), d.objects.len(), d.references.len()), (3, 3, 1));
        let square = d.object(ids[1]).unwrap();
        let b = square.path.tight_bounds();
        assert!(within(b, Rect::new(pt(10.0, 1.0), pt(26.0, 17.0)), 0.05), "{b:?}");
        // One group, named as the picture is.
        let group = square.group.and_then(|g| d.group_info(g)).unwrap();
        assert_eq!((group.name.as_str(), square.name.as_str()), ("badge", "badge"));
        assert_eq!(d.object(ids[0]).unwrap().group, square.group);
        assert!(
            d.trace_reference(ReferenceId(99), &Trace::default())
                .unwrap()
                .is_empty()
        );
    }

    /// Of what's found, how many scraps there are (each running stitch's
    /// line, each piece of a satin column, each piece of a fill under
    /// the smallest shape that's usually kept, 2 mm²), and how many
    /// holes over a fleck's size the fills have.
    fn scraps(found: &[Object]) -> (usize, usize) {
        let (mut scraps, mut holes) = (0, 0);
        for object in found {
            if !matches!(object.stitch, Stitch::Fill(_)) {
                scraps += object.path.subpaths.len();
                continue;
            }
            for ring in area_of(object).rings() {
                match polyline::signed_area(ring) {
                    size if size < -FLECK => holes += 1,
                    size if size > 0.0 && size < 2.0 => scraps += 1,
                    _ => {}
                }
            }
        }
        (scraps, holes)
    }

    /// A number from 0 to 1 that looks like chance, the same each time.
    fn chance(seed: u64) -> f64 {
        let mut n = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        n ^= n >> 29;
        n = n.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        n ^= n >> 32;
        (n >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A blue square on white, hard-edged, with a hundred and twenty
    /// specks over all of it, white on the blue and red on the white:
    /// each a pixel or two across, under 0.75 mm² where it's laid.
    fn specked() -> Raster {
        let specks: Vec<(f64, f64, f64)> = (0..120)
            .map(|k| {
                (
                    chance(3 * k) * 300.0,
                    chance(3 * k + 1) * 200.0,
                    0.8 + chance(3 * k + 2) * 1.6,
                )
            })
            .collect();
        Raster::from_fn(300, 200, |x, y| {
            let (x, y) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            let square = (100.0..220.0).contains(&x) && (40.0..160.0).contains(&y);
            let speck = specks.iter().any(|&(sx, sy, r)| (x - sx).hypot(y - sy) <= r);
            match (square, speck) {
                (true, false) => [20, 60, 160, 255],
                (false, true) => [200, 30, 40, 255],
                _ => [255; 4],
            }
        })
    }

    #[test]
    fn specks_under_the_smallest_shape_kept_are_left_to_whats_round_them() {
        // The square, in one piece with no holes, and nothing of the
        // specks on the white round it.
        let found = trace(&specked(), laid(), &Trace::default());
        assert_eq!(
            found.len(),
            1,
            "{:?}",
            found.iter().map(|o| o.thread).collect::<Vec<_>>()
        );
        assert!(near(found[0].thread, BLUE));
        assert_eq!(found[0].path.subpaths.len(), 1);
        assert!((area_of(&found[0]).area() - 576.0).abs() < 4.0);
        // As small as they are, kept: the red ones sewn, the white ones
        // holes in the square.
        let fine = Trace {
            smallest: 0.25,
            ..Trace::default()
        };
        let found = trace(&specked(), laid(), &fine);
        assert!(near(found[0].thread, BLUE) && found[0].path.subpaths.len() > 5);
        assert!(found.len() > 1 && found[1..].iter().all(|o| near(o.thread, RED)));
    }

    /// A photograph's grain over a red disc, a dark dot and the cream
    /// and green halves round them: each pixel a little lighter or
    /// darker than it is, by chance, as a camera's are.
    fn grainy() -> Raster {
        Raster::from_fn(300, 200, |x, y| {
            let (fx, fy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            let base = if (fx - 150.0).hypot(fy - 100.0) <= 70.0 {
                [200.0, 60.0, 50.0]
            } else if (fx - 60.0).hypot(fy - 50.0) <= 6.0 {
                DARK
            } else if fx < 150.0 {
                [240.0, 230.0, 200.0]
            } else {
                [60.0, 120.0, 60.0]
            };
            let grain = (chance(u64::from(y) * 1000 + u64::from(x)) - 0.5) * 40.0;
            let part = |k: usize| (base[k] + grain).clamp(0.0, 255.0) as u8;
            [part(0), part(1), part(2), 255]
        })
    }

    #[test]
    fn smoothing_takes_a_pictures_grain_out_before_its_colors_are_found() {
        // Grain is no speck under the smallest shape kept: it's sewn as
        // scraps of running stitch and satin along the edges between
        // two shades the grain makes of one color, with holes in them.
        let how = Trace {
            threads: 4,
            ground: true,
            ..Trace::default()
        };
        let found = trace(&grainy(), laid(), &how);
        let (many, holes) = scraps(&found);
        assert!(many > 20 && holes > 3, "{many} scraps, {holes} holes");
        // Smoothed out first, it's the four colors there are, each a
        // fill in one piece, and the dot's hole in the cream (the dot,
        // 2.4 mm across, being larger than what's smoothed).
        let smooth = Trace { smoothing: 0.8, ..how };
        let found = trace(&grainy(), laid(), &smooth);
        assert_eq!(scraps(&found), (0, 1));
        assert_eq!((found.len(), filled(&found).len(), spools(&found)), (4, 4, 4));
        assert!(found.iter().any(|object| near(object.thread, DARK)));
        // A glow with grain, in six threads: the edges between its
        // shades ragged, scraps of running stitch along them and cloth
        // showing through; smoothed, a fill for each shade, rings one in
        // another, and no scraps.
        let glow = Raster::from_fn(300, 200, |x, y| {
            let far = (f64::from(x) - 150.0).hypot(f64::from(y) - 100.0) / 180.0;
            let light = (1.0 - far).clamp(0.0, 1.0);
            let grain = (chance(u64::from(y) * 1000 + u64::from(x) + 7) - 0.5) * 30.0;
            let part = |dark: f64, more: f64| (dark + more * light + grain).clamp(0.0, 255.0) as u8;
            [part(40.0, 200.0), part(30.0, 150.0), part(60.0, 90.0), 255]
        });
        let how = Trace {
            ground: true,
            ..Trace::default()
        };
        let (many, _) = scraps(&trace(&glow, laid(), &how));
        assert!(many > 20, "{many} scraps");
        let found = trace(&glow, laid(), &Trace { smoothing: 0.8, ..how });
        assert_eq!((scraps(&found).0, filled(&found).len()), (0, found.len()));
        assert!((4..=6).contains(&spools(&found)), "{}", spools(&found));
        // A picture with no grain keeps its shapes where they were, to a
        // quarter of a millimetre: the disc, the square, and the hairline
        // a running stitch still, its ends a little shorter, rounded off
        // as a corner is.
        let flat = trace(&badge(Some(WHITE)), laid(), &Trace::default());
        let smoothed = Trace {
            smoothing: 0.4,
            ..Trace::default()
        };
        let found = trace(&badge(Some(WHITE)), laid(), &smoothed);
        assert_eq!(found.len(), 3);
        for ((one, other), by) in flat.iter().zip(&found).zip([0.25, 0.25, 0.7]) {
            assert_eq!(one.thread, other.thread);
            assert_eq!(
                std::mem::discriminant(&one.stitch),
                std::mem::discriminant(&other.stitch)
            );
            let (b, want) = (other.path.tight_bounds(), one.path.tight_bounds());
            assert!(within(b, want, by), "{b:?} {want:?}");
        }
    }
}
