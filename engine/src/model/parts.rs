//! A picture read as someone would draw it: the parts it's made of,
//! from the back to the front, and for each the tool that draws it and
//! where it's dragged or clicked.
//!
//! The picture's regions are found as [`super::trace`] finds them (by
//! VectorCraft's Image Trace, `vendor/vectorcraft-trace`). What's made
//! of them here is for a hand to draw, not for a needle: each region by
//! its outer edge alone, a rectangle or an ellipse where it's one, an
//! open line where it's too narrow to be a shape, and otherwise a closed
//! line through a few points, the ones where it turns sharply marked as
//! corners (see [`Subpath::through`]).

use super::color::Color;
use super::trace::found;
use crate::geom::{Anchor, Area, FillRule, Point, Rect, Segment, Subpath, Transform, polyline, pt};
use crate::raster::Raster;
use crate::stitch::columns::columns;

/// How a picture is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    /// The most colors looked for (from 2 to 10), the ground's not
    /// counted. None: as many as a flat picture has, up to ten.
    pub colors: Option<usize>,
    /// The most parts kept (from 1 to [`MOST_PARTS`]): the largest.
    pub most: usize,
}

impl Default for Reading {
    fn default() -> Reading {
        Reading {
            colors: None,
            most: USUAL_PARTS,
        }
    }
}

/// The parts kept where no number is asked for.
pub const USUAL_PARTS: usize = 24;
/// And the most that can be asked for.
pub const MOST_PARTS: usize = 40;
/// A picture is measured against one laid this wide, mm: the sizes below
/// are for that, and larger or smaller in proportion.
pub const MEASURE: f64 = 80.0;
/// A part smaller than this, mm², is left out.
const TINY: f64 = 1.0;
/// What takes up this much of the picture each way is its ground.
const GROUND: f64 = 0.97;
/// What fills this much of its own box is a rectangle.
const BOXY: f64 = 0.93;
/// An ellipse's area is within this share of the one its box holds, and
/// its edge within [`NEAR`] of that one's (or [`ROUND_OFF`] of its
/// size).
const ROUND: f64 = 0.04;
const ROUND_OFF: f64 = 0.02;
/// How near the line drawn through a part's points stays to its outline,
/// mm: or this share of the part's size, where that's more.
const NEAR: f64 = 0.3;
const NEAR_SHARE: f64 = 0.004;
/// How far apart a part's points are kept: this share of its size, but
/// not under the first of [`GAP`] nor over the second, mm; and never
/// under [`GAP_SHARE`] of its size, so that with the part across a good
/// half of the window two of them are never taken for one by a click.
const APART: f64 = 0.06;
const GAP: (f64, f64) = (0.4, 1.5);
const GAP_SHARE: f64 = 0.05;
/// The most points a line is given.
pub const MOST_POINTS: usize = 64;
/// An outline turns a corner where it turns by more than this, degrees,
/// within the gap between two points.
const CORNER: f64 = 50.0;
/// What's nowhere wider than this, mm, and this many times as long as
/// it's wide, is a line.
const LINE: f64 = 1.2;
const SLENDER: f64 = 3.0;
/// A part lies on another when this much of it does.
const ON: f64 = 0.9;
/// Two parts are one shape drawn twice when their sizes are within
/// [`NEAR`] and no more than this share of either lies off the other.
const SAME: f64 = 0.06;

/// The tool a part is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    /// A drag across its box.
    Rectangle,
    /// A drag across its box.
    Ellipse,
    /// A closed line through its points.
    Path,
    /// An open line through its points.
    Line,
}

/// How a copy is turned over from its original.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flip {
    /// Left to right.
    Across,
    /// Top to bottom.
    Down,
}

/// One part of a picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub draw: Draw,
    /// Its color in the picture.
    pub color: Color,
    /// The box of what's drawn: of a line through points, that line's.
    pub bounds: Rect,
    /// How much cloth its outline goes round, mm² (a line's: what it
    /// covers in the picture).
    pub area: f64,
    /// The points a path or a line is drawn through, in order.
    pub points: Vec<Anchor>,
    /// The earlier part this one is the same shape as: its points are
    /// that one's, moved here (and turned over, see `flip`).
    pub copy_of: Option<usize>,
    pub flip: Option<Flip>,
    /// The earlier part this one lies on.
    pub on: Option<usize>,
}

/// A picture read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Read {
    /// From the back to the front.
    pub parts: Vec<Part>,
    /// How many more there were: smaller than the ones kept.
    pub left_out: usize,
    /// Whether the picture is flat art, its shapes lying over each
    /// other: else its tones were cut into regions side by side.
    pub flat: bool,
    /// How large it lies against [`MEASURE`].
    pub scale: f64,
}

/// One region's outer edge, before it's known how it's drawn.
struct Outline {
    ring: Vec<Point>,
    color: [u8; 3],
    size: f64,
    /// Where it comes in the order they're painted.
    order: (usize, usize),
}

/// Reads `picture`, laid by `place` (which takes it as a square of one
/// by one, its top left at nothing, to the page). Nothing, of a picture
/// with nothing in it or laid nowhere.
pub fn read(picture: &Raster, place: Transform, how: &Reading) -> Read {
    let (across, down) = (
        place.apply_vector(pt(1.0, 0.0)).length(),
        place.apply_vector(pt(0.0, 1.0)).length(),
    );
    if !(across.is_finite() && down.is_finite() && across > 1e-6 && down > 1e-6) {
        return Read::default();
    }
    let scale = across.max(down) / MEASURE;
    let tiny = TINY * scale * scale;
    // (The ground is a color of the picture's, and not one of those
    // asked for.)
    let colors = how.colors.map_or(10, |colors| colors.clamp(2, 10) + 1);
    let Some(found) = found(picture, place, colors, tiny / 2.0, 0.0) else {
        return Read::default();
    };
    let grounds = |b: Rect| b.width() >= GROUND * across && b.height() >= GROUND * down;
    let mut outlines: Vec<Outline> = Vec::new();
    for (k, (color, area)) in found.regions.iter().enumerate() {
        for polygon in &area.polygons {
            let size = polyline::signed_area(&polygon.outer).abs();
            let ground = grounds(Rect::of(&polygon.outer));
            if !ground {
                outlines.push(Outline {
                    ring: polygon.outer.clone(),
                    color: *color,
                    size,
                    order: (k, 0),
                });
            }
            // A hole nothing is painted in shows what's under it: a
            // part of that color, drawn on this one.
            for hole in &polygon.holes {
                let size = polyline::signed_area(hole).abs();
                if size < tiny || ground {
                    continue;
                }
                let shut = Area::from_rings(std::slice::from_ref(hole), FillRule::NonZero);
                let covers = |other: &Area| other.intersection(&shut).area() >= size / 2.0;
                let others = || (found.regions.iter().enumerate()).filter(move |(other, _)| *other != k);
                let filled = match found.stacked {
                    true => others().any(|(other, (_, area))| other > k && covers(area)),
                    false => others().any(|(_, (_, area))| covers(area)),
                };
                let under = (others().filter(|(other, _)| *other < k)).rfind(|(_, (_, area))| covers(area));
                if let (false, Some((_, (color, _)))) = (filled, under) {
                    outlines.push(Outline {
                        ring: hole.iter().rev().copied().collect(),
                        color: *color,
                        size,
                        order: (k, 1),
                    });
                }
            }
        }
    }
    // The largest kept, in the order they're painted: or, of regions
    // side by side, the larger first.
    let before = outlines.len();
    outlines.retain(|outline| outline.size >= tiny);
    outlines.sort_by(|a, b| b.size.total_cmp(&a.size));
    outlines.truncate(how.most.clamp(1, MOST_PARTS));
    let left_out = before - outlines.len();
    if found.stacked {
        outlines.sort_by_key(|outline| outline.order);
    }
    let mut parts: Vec<Part> = Vec::new();
    let mut whole: Vec<Area> = Vec::new();
    for outline in &outlines {
        let (draw, points, bounds) = drawn(&outline.ring, scale);
        let area = Area::from_rings(std::slice::from_ref(&outline.ring), FillRule::NonZero);
        let mut part = Part {
            draw,
            color: Color::rgb(outline.color[0], outline.color[1], outline.color[2]),
            bounds,
            area: outline.size,
            points,
            copy_of: None,
            flip: None,
            on: None,
        };
        let ring_box = Rect::of(&outline.ring);
        part.on = (0..parts.len()).rev().find(|&under| {
            parts[under].draw != Draw::Line
                && (whole[under].bounds().inflated(NEAR * scale)).contains_rect(&ring_box)
                && whole[under].intersection(&area).area() >= ON * outline.size
        });
        if draw == Draw::Path {
            let copied = (0..parts.len())
                .filter(|&k| parts[k].draw == Draw::Path && parts[k].copy_of.is_none())
                .filter(|&k| parts[k].color == part.color)
                .find_map(|k| Some((k, same(&whole[k], &area, scale)?)));
            if let Some((original, (flip, moved))) = copied {
                part.points = (parts[original].points.iter())
                    .map(|point| Anchor {
                        at: moved.apply(point.at),
                        corner: point.corner,
                    })
                    .collect();
                part.bounds = Subpath::through(&part.points, true).map_or(bounds, |line| Rect::of(&line.flatten(0.01)));
                part.copy_of = Some(original);
                part.flip = flip;
            }
        }
        parts.push(part);
        whole.push(area);
    }
    Read {
        parts,
        left_out,
        flat: found.stacked,
        scale,
    }
}

/// Whether `copy` is `original` again elsewhere: how it's turned over,
/// and what takes the original onto it.
fn same(original: &Area, copy: &Area, scale: f64) -> Option<(Option<Flip>, Transform)> {
    let (a, b) = (original.bounds(), copy.bounds());
    let near = (NEAR * scale).max(0.02 * a.width().max(a.height()));
    if (a.width() - b.width()).abs() > near || (a.height() - b.height()).abs() > near {
        return None;
    }
    let size = original.area().min(copy.area());
    let ways = [
        (None, Transform::scale(1.0, 1.0)),
        (Some(Flip::Across), Transform::scale(-1.0, 1.0)),
        (Some(Flip::Down), Transform::scale(1.0, -1.0)),
    ];
    ways.into_iter().find_map(|(flip, turned)| {
        // Turned over about the original's middle, then moved to the
        // copy's.
        let moved = Transform::translate(b.center())
            .then_first(turned)
            .then_first(Transform::translate(pt(-a.center().x, -a.center().y)));
        let rings: Vec<Vec<Point>> = (original.rings())
            .map(|ring| ring.iter().map(|&p| moved.apply(p)).collect())
            .collect();
        let there = Area::from_rings(&rings, FillRule::NonZero);
        let off = there.difference(copy).area() + copy.difference(&there).area();
        (off <= SAME * size).then_some((flip, moved))
    })
}

/// How an outline is drawn: with which tool, through which points, and
/// the box of what's drawn.
fn drawn(ring: &[Point], scale: f64) -> (Draw, Vec<Anchor>, Rect) {
    let b = Rect::of(ring);
    let (wide, tall) = (b.width(), b.height());
    let longer = wide.max(tall);
    let size = polyline::signed_area(ring).abs();
    let near = (NEAR * scale).max(NEAR_SHARE * longer);
    let gap = |longer: f64| {
        (APART * longer)
            .clamp(GAP.0 * scale, GAP.1 * scale)
            .max(GAP_SHARE * longer)
    };
    let area = Area::from_rings(&[ring.to_vec()], FillRule::NonZero);
    if area.offset(-LINE * scale / 2.0).is_empty() {
        let found = columns(&area);
        if let [rails] = &found.rails[..] {
            let middle = rails.middle();
            let long = polyline::length(&middle);
            if !rails.closed && long >= (SLENDER * found.widest).max(2.0 * gap(long)) {
                let points = fitted(&middle, false, near, gap(long));
                if let Some(line) = Subpath::through(&points, false) {
                    return (Draw::Line, points, Rect::of(&line.flatten(0.01)));
                }
            }
        }
    }
    if size > BOXY * wide * tall {
        return (Draw::Rectangle, Vec::new(), b);
    }
    let oval = std::f64::consts::FRAC_PI_4 * wide * tall;
    if (size - oval).abs() <= ROUND * oval && wide > 0.0 && tall > 0.0 {
        let off = (ring.iter())
            .map(|&p| {
                let from = p - b.center();
                (pt(from.x / (wide / 2.0), from.y / (tall / 2.0)).length() - 1.0).abs() * wide.min(tall) / 2.0
            })
            .fold(0.0, f64::max);
        if off <= (NEAR * scale).max(ROUND_OFF * longer) {
            return (Draw::Ellipse, Vec::new(), b);
        }
    }
    let points = fitted(ring, true, near, gap(longer));
    let bounds = Subpath::through(&points, true).map_or(b, |line| Rect::of(&line.flatten(0.01)));
    (Draw::Path, points, bounds)
}

/// The few points a line is drawn through to stay within `near` of
/// `line` (a ring, where `closed`): its corners, and between them as
/// many as it takes, none nearer another than `gap`.
fn fitted(line: &[Point], closed: bool, near: f64, gap: f64) -> Vec<Anchor> {
    // The line with a point every little way along it, its own kept.
    let whole = match closed {
        true => polyline::closed(line),
        false => line.to_vec(),
    };
    let whole = polyline::simplify(&whole, near * 0.1);
    let step = (polyline::length(&whole) / 320.0).max(1e-6);
    let mut pts: Vec<Point> = Vec::new();
    for pair in whole.windows(2) {
        let pieces = (pair[0].distance(pair[1]) / step).ceil().max(1.0) as usize;
        pts.extend((0..pieces).map(|k| pair[0].lerp(pair[1], k as f64 / pieces as f64)));
    }
    if !closed {
        pts.extend(whole.last());
    }
    let n = pts.len();
    if n < 3 {
        return (pts.iter()).map(|&at| Anchor { at, corner: true }).collect();
    }
    let total = polyline::length(&whole);
    // How sharply the line turns at each, looked at from half a gap
    // away each side.
    let reach = (gap / 2.0).min(total / 8.0);
    let aside = |k: usize, back: bool| -> Option<Point> {
        let count = n as isize;
        let (mut at, mut gone) = (k as isize, 0.0);
        while gone < reach {
            let next = if back { at - 1 } else { at + 1 };
            if !closed && !(0..count).contains(&next) {
                return None;
            }
            gone += pts[at.rem_euclid(count) as usize].distance(pts[next.rem_euclid(count) as usize]);
            at = next;
        }
        Some(pts[at.rem_euclid(count) as usize])
    };
    let turns: Vec<f64> = (0..n)
        .map(|k| match (aside(k, true), aside(k, false)) {
            (Some(before), Some(after)) => {
                let (a, b) = ((pts[k] - before).normalized(), (after - pts[k]).normalized());
                a.dot(b).clamp(-1.0, 1.0).acos().to_degrees()
            }
            _ => 0.0,
        })
        .collect();
    // A corner: where it turns the most, of those that turn sharply
    // within a gap of each other.
    let mut sharp: Vec<usize> = (0..n).filter(|&k| turns[k] > CORNER).collect();
    sharp.sort_by(|&a, &b| turns[b].total_cmp(&turns[a]));
    let clear =
        |anchors: &[(usize, bool)], k: usize| (anchors.iter()).all(|&(other, _)| pts[other].distance(pts[k]) >= gap);
    let mut anchors: Vec<(usize, bool)> = Vec::new();
    if !closed {
        anchors.push((0, false));
        anchors.push((n - 1, false));
    }
    for k in sharp {
        if clear(&anchors, k) && anchors.len() < MOST_POINTS {
            anchors.push((k, true));
        }
    }
    anchors.sort();
    // A closed line takes three points at the least.
    while closed && anchors.len() < 3 {
        let k = match (spans(&anchors, n, closed).iter()).max_by_key(|span| span.1 - span.0) {
            Some(&(from, to)) => (from + (to - from) / 2) % n,
            None => 0,
        };
        if anchors.iter().any(|&(other, _)| other == k) {
            break;
        }
        anchors.push((k, false));
        anchors.sort();
    }
    // Then a point where the line through them is furthest off, until
    // it's nowhere further off than `near`.
    while anchors.len() < MOST_POINTS {
        let given: Vec<Anchor> = (anchors.iter())
            .map(|&(k, corner)| Anchor { at: pts[k], corner })
            .collect();
        let Some(line) = Subpath::through(&given, closed) else {
            break;
        };
        let mut worst: Option<(f64, usize)> = None;
        let mut from = line.start;
        for (span, segment) in spans(&anchors, n, closed).iter().zip(&line.segments) {
            let flat: Vec<Point> = match segment {
                Segment::Line(to) => vec![from, *to],
                curve => (0..=16).map(|t| curve.at(from, f64::from(t) / 16.0)).collect(),
            };
            for k in span.0 + 1..span.1 {
                let k = k % n;
                let Some(nearest) = polyline::nearest(&flat, pts[k]) else {
                    continue;
                };
                let off = nearest.point.distance(pts[k]);
                if off > near && worst.is_none_or(|(most, _)| off > most) && clear(&anchors, k) {
                    worst = Some((off, k));
                }
            }
            from = segment.end();
        }
        let Some((_, k)) = worst else {
            break;
        };
        anchors.push((k, false));
        anchors.sort();
    }
    (anchors.iter())
        .map(|&(k, corner)| Anchor { at: pts[k], corner })
        .collect()
}

/// The stretches between one point and the next, as places along the
/// line: a closed line's last runs on past its end to its first again.
fn spans(anchors: &[(usize, bool)], n: usize, closed: bool) -> Vec<(usize, usize)> {
    let mut spans: Vec<(usize, usize)> = (anchors.windows(2)).map(|pair| (pair[0].0, pair[1].0)).collect();
    if let (true, Some(first), Some(last)) = (closed, anchors.first(), anchors.last()) {
        spans.push((last.0, first.0 + n));
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Rect, Subpath, Transform, polyline, pt};
    use crate::model::Color;
    use crate::raster::Raster;

    const WHITE: [f64; 3] = [255.0, 255.0, 255.0];
    const RED: [f64; 3] = [200.0, 30.0, 40.0];
    const BLUE: [f64; 3] = [20.0, 60.0, 160.0];
    const GREEN: [f64; 3] = [40.0, 140.0, 70.0];
    const DARK: [f64; 3] = [20.0, 20.0, 20.0];

    /// A picture 300 by 200 drawn by `at` (a color for a place, or None
    /// for nothing there), its edges softened as a drawing program's are.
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

    /// Laid 60 mm wide (a pixel a fifth of a millimetre), its middle at
    /// the page's: the pixel at (x, y) is at (x / 5 - 30, y / 5 - 20).
    fn laid() -> Transform {
        Transform::translate(pt(-30.0, -20.0)).then_first(Transform::scale(60.0, 40.0))
    }

    fn inside(ring: &[(f64, f64)], x: f64, y: f64) -> bool {
        (0..ring.len()).fold(false, |inside, k| {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            inside ^ ((a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0))
        })
    }

    fn near(color: Color, want: [f64; 3]) -> bool {
        let (a, b) = (
            color.lab(),
            Color::rgb(want[0] as u8, want[1] as u8, want[2] as u8).lab(),
        );
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() < 4.0
    }

    fn within(b: Rect, want: Rect, by: f64) -> bool {
        (b.min - want.min).length() < by && (b.max - want.max).length() < by
    }

    /// How far the line drawn through a part's points strays from
    /// `truth` at the most, and `truth` from it.
    fn strays(part: &Part, closed: bool, truth: &[Point]) -> f64 {
        let drawn = Subpath::through(&part.points, closed).unwrap().flatten(0.01);
        let (drawn, truth) = match closed {
            true => (polyline::closed(&drawn), polyline::closed(truth)),
            false => (drawn, truth.to_vec()),
        };
        let far = |from: &[Point], to: &[Point]| {
            (from.iter())
                .map(|&p| polyline::nearest(to, p).unwrap().point.distance(p))
                .fold(0.0, f64::max)
        };
        far(&drawn, &truth).max(far(&polyline::resample(&truth, 0.2), &drawn))
    }

    #[test]
    fn a_picture_s_shapes_are_parts_to_draw_from_the_back_to_the_front_without_its_ground() {
        // A blue rectangle with a red disc on it, a green triangle and a
        // hairline, on white.
        let triangle = [(170.0, 160.0), (280.0, 160.0), (225.0, 40.0)];
        let picture = painted(move |x, y| {
            Some(if (x - 80.0).hypot(y - 100.0) <= 30.0 {
                RED
            } else if (20.0..140.0).contains(&x) && (20.0..180.0).contains(&y) {
                BLUE
            } else if inside(&triangle, x, y) {
                GREEN
            } else if (y - 185.0).abs() <= 0.6 && (160.0..290.0).contains(&x) {
                DARK
            } else {
                WHITE
            })
        });
        let read = read(&picture, laid(), &Reading::default());
        let kinds: Vec<Draw> = read.parts.iter().map(|part| part.draw).collect();
        assert_eq!(read.parts.len(), 4, "{kinds:?}");
        assert_eq!(read.left_out, 0);
        let of = |draw: Draw| read.parts.iter().position(|part| part.draw == draw).unwrap();
        let (rectangle, disc, path, line) = (of(Draw::Rectangle), of(Draw::Ellipse), of(Draw::Path), of(Draw::Line));
        // The rectangle before the disc that lies on it.
        assert!(rectangle < disc);
        assert_eq!(read.parts[disc].on, Some(rectangle));
        assert_eq!(read.parts[rectangle].on, None);
        assert!(near(read.parts[rectangle].color, BLUE) && near(read.parts[disc].color, RED));
        // (A hairline is the color its soft edges leave of it: dark, at the least.)
        assert!(near(read.parts[path].color, GREEN) && read.parts[line].color.lab()[0] < 60.0);
        // Each where it was painted.
        let b = read.parts[rectangle].bounds;
        assert!(within(b, Rect::new(pt(-26.0, -16.0), pt(-2.0, 16.0)), 0.15), "{b:?}");
        assert!((read.parts[rectangle].area - 768.0).abs() < 4.0);
        let b = read.parts[disc].bounds;
        assert!(within(b, Rect::new(pt(-20.0, -6.0), pt(-8.0, 6.0)), 0.15), "{b:?}");
        // A drag across its box draws a rectangle or an ellipse: no
        // points to place.
        assert!(read.parts[rectangle].points.is_empty() && read.parts[disc].points.is_empty());
        // The triangle is its three corners.
        let points = &read.parts[path].points;
        assert_eq!(points.len(), 3, "{points:?}");
        assert!(points.iter().all(|point| point.corner));
        for (x, y) in [(4.0, 12.0), (26.0, 12.0), (15.0, -12.0)] {
            let nearest = (points.iter())
                .map(|point| point.at.distance(pt(x, y)))
                .fold(f64::INFINITY, f64::min);
            assert!(nearest < 0.4, "{nearest} from ({x}, {y}): {points:?}");
        }
        // And the hairline a line from one of its ends to the other.
        let points = &read.parts[line].points;
        assert_eq!(points.len(), 2, "{points:?}");
        let (left, right) = match points[0].at.x < points[1].at.x {
            true => (points[0].at, points[1].at),
            false => (points[1].at, points[0].at),
        };
        assert!(
            left.distance(pt(2.0, 17.0)) < 0.5 && right.distance(pt(28.0, 17.0)) < 0.5,
            "{points:?}"
        );
    }

    #[test]
    fn a_round_outline_with_a_tip_is_a_few_points_with_one_corner_and_the_line_through_them_stays_on_it() {
        // A drop: a disc 10 mm from its middle to its edge, at (0, 2),
        // drawn out to a tip at (0, -16).
        let (middle, tip, far) = (pt(0.0, 2.0), pt(0.0, -16.0), 10.0);
        let half = (far / middle.distance(tip)).acos();
        // (Up is -90°: the arc runs from one tangent round the bottom to
        // the other.)
        let mut truth = vec![tip];
        let (from, to) = (-90.0 + half.to_degrees(), 270.0 - half.to_degrees());
        let mut turn = from;
        while turn <= to {
            let at = turn.to_radians();
            truth.push(middle + pt(at.cos(), at.sin()) * far);
            turn += 1.0;
        }
        let drop: Vec<(f64, f64)> = (truth.iter())
            .map(|p| ((p.x + 30.0) * 5.0, (p.y + 20.0) * 5.0))
            .collect();
        let picture = painted(move |x, y| Some(if inside(&drop, x, y) { RED } else { WHITE }));
        let read = read(&picture, laid(), &Reading::default());
        assert_eq!(read.parts.len(), 1);
        let part = &read.parts[0];
        assert_eq!(part.draw, Draw::Path);
        let corners: Vec<Point> = (part.points.iter())
            .filter(|point| point.corner)
            .map(|point| point.at)
            .collect();
        assert_eq!(corners.len(), 1, "{:?}", part.points);
        assert!(corners[0].distance(tip) < 0.5, "{corners:?}");
        assert!((4..=24).contains(&part.points.len()), "{}", part.points.len());
        // Within three tenths of a millimetre, all the way round.
        let off = strays(part, true, &truth);
        assert!(off < 0.3, "{off}");
        // No two points nearer each other than can be told apart with a
        // click.
        for (k, a) in part.points.iter().enumerate() {
            for b in &part.points[k + 1..] {
                assert!(a.at.distance(b.at) > 0.9, "{:?}", part.points);
            }
        }
        // Its box is that of the line that will be drawn.
        let drawn = Subpath::through(&part.points, true).unwrap().flatten(0.01);
        assert!(within(part.bounds, Rect::of(&drawn), 0.02));
    }

    #[test]
    fn a_shape_drawn_again_elsewhere_or_mirrored_is_a_copy_with_its_originals_points() {
        // A right-angled triangle three times: as it is, moved, and
        // mirrored left to right.
        let first = [(20.0, 150.0), (80.0, 150.0), (20.0, 50.0)];
        let moved = first.map(|(x, y)| (x + 100.0, y));
        let mirrored = first.map(|(x, y)| (300.0 - x, y));
        let picture = painted(move |x, y| {
            let any = [first, moved, mirrored].iter().any(|ring| inside(ring, x, y));
            Some(if any { GREEN } else { WHITE })
        });
        let read = read(&picture, laid(), &Reading::default());
        assert_eq!(read.parts.len(), 3);
        let originals: Vec<usize> = (0..3).filter(|&k| read.parts[k].copy_of.is_none()).collect();
        assert_eq!(originals, [0], "{:?}", read.parts);
        let original = &read.parts[0];
        assert_eq!(original.points.len(), 3);
        let mut flipped = 0;
        for copy in &read.parts[1..] {
            assert_eq!(copy.copy_of, Some(0));
            assert_eq!(copy.points.len(), 3);
            let across = copy.flip == Some(Flip::Across);
            let by: Vec<Point> = (copy.points.iter().zip(&original.points))
                .map(|(copy, original)| match across {
                    true => pt(copy.at.x + original.at.x, copy.at.y - original.at.y),
                    false => copy.at - original.at,
                })
                .collect();
            assert!(by.iter().all(|at| at.distance(by[0]) < 1e-6), "{by:?}");
            assert!((copy.points.iter().zip(&original.points)).all(|(copy, original)| copy.corner == original.corner));
            flipped += usize::from(copy.flip == Some(Flip::Across));
            assert_ne!(copy.flip, Some(Flip::Down));
            // Where it was painted, each.
            assert!((copy.bounds.width() - 12.0).abs() < 0.3 && (copy.bounds.height() - 20.0).abs() < 0.3);
        }
        assert!(flipped == 1 || flipped == 2, "{flipped}");
        // Each of the three where it was painted.
        let mut lefts: Vec<f64> = read.parts.iter().map(|part| part.bounds.min.x).collect();
        lefts.sort_by(f64::total_cmp);
        for (left, want) in lefts.iter().zip([-26.0, -6.0, 14.0]) {
            assert!((left - want).abs() < 0.3, "{lefts:?}");
        }
    }

    #[test]
    fn no_more_parts_than_asked_for_are_kept_the_largest_and_the_rest_counted() {
        // Twelve squares, each a little larger than the one before.
        let side = |k: usize| 20.0 + 3.0 * k as f64;
        let picture = painted(move |x, y| {
            let dark = (0..12).any(|k| {
                let (left, top) = (10.0 + 72.0 * (k % 4) as f64, 6.0 + 64.0 * (k / 4) as f64);
                (left..left + side(k)).contains(&x) && (top..top + side(k)).contains(&y)
            });
            Some(if dark { DARK } else { WHITE })
        });
        let all = read(&picture, laid(), &Reading::default());
        assert_eq!((all.parts.len(), all.left_out), (12, 0));
        assert!(all.parts.iter().all(|part| part.draw == Draw::Rectangle));
        let five = Reading {
            most: 5,
            ..Reading::default()
        };
        let read = read(&picture, laid(), &five);
        assert_eq!((read.parts.len(), read.left_out), (5, 7));
        // The five largest: the smallest of them is the eighth square,
        // 41 pixels a side, 8.2 mm.
        let smallest = (read.parts.iter())
            .map(|part| part.bounds.width())
            .fold(f64::INFINITY, f64::min);
        assert!((smallest - 8.2).abs() < 0.2, "{smallest}");
    }

    #[test]
    fn a_ragged_outline_takes_more_points_than_most_and_every_tip_is_a_corner() {
        // A star of fourteen tips: twenty-eight corners.
        let star: Vec<(f64, f64)> = (0..28)
            .map(|k| {
                let far = if k % 2 == 0 { 90.0 } else { 55.0 };
                let turn = (f64::from(k) * 360.0 / 28.0 - 90.0).to_radians();
                (150.0 + far * turn.cos(), 100.0 + far * turn.sin())
            })
            .collect();
        let truth: Vec<Point> = star.iter().map(|&(x, y)| pt(x / 5.0 - 30.0, y / 5.0 - 20.0)).collect();
        let picture = painted(move |x, y| Some(if inside(&star, x, y) { BLUE } else { WHITE }));
        let read = read(&picture, laid(), &Reading::default());
        assert_eq!(read.parts.len(), 1);
        let part = &read.parts[0];
        assert_eq!(part.draw, Draw::Path);
        assert_eq!(part.points.len(), 28, "{:?}", part.points);
        assert!(part.points.iter().all(|point| point.corner));
        for want in &truth {
            let nearest = (part.points.iter())
                .map(|point| point.at.distance(*want))
                .fold(f64::INFINITY, f64::min);
            assert!(nearest < 0.5, "{nearest} from {want:?}");
        }
    }

    #[test]
    fn a_hole_s_color_is_a_part_of_its_own_on_the_shape_round_it() {
        // A blue ring: its middle the ground's white, shut in.
        let picture = painted(|x, y| {
            let far = (x - 150.0).hypot(y - 100.0);
            Some(if (40.0..=80.0).contains(&far) { BLUE } else { WHITE })
        });
        let read = read(&picture, laid(), &Reading::default());
        let kinds: Vec<Draw> = read.parts.iter().map(|part| part.draw).collect();
        assert_eq!(kinds, [Draw::Ellipse, Draw::Ellipse]);
        let (ring, middle) = (&read.parts[0], &read.parts[1]);
        assert!(near(ring.color, BLUE) && near(middle.color, WHITE));
        assert!(within(ring.bounds, Rect::new(pt(-16.0, -16.0), pt(16.0, 16.0)), 0.15));
        assert!(within(middle.bounds, Rect::new(pt(-8.0, -8.0), pt(8.0, 8.0)), 0.15));
        assert_eq!(middle.on, Some(0));
    }

    #[test]
    fn a_thin_curve_is_an_open_line_through_a_few_points() {
        // Half a circle 12 mm from its middle, six tenths of a millimetre
        // wide.
        let picture = painted(|x, y| {
            let far = (x - 150.0).hypot(y - 140.0);
            Some(if (far - 60.0).abs() <= 1.5 && y <= 140.0 {
                DARK
            } else {
                WHITE
            })
        });
        let read = read(&picture, laid(), &Reading::default());
        assert_eq!(read.parts.len(), 1);
        let part = &read.parts[0];
        assert_eq!(part.draw, Draw::Line);
        assert!((3..=12).contains(&part.points.len()), "{:?}", part.points);
        let truth: Vec<Point> = (0..=180)
            .map(|turn| {
                let at = f64::from(turn).to_radians();
                pt(0.0, 8.0) + pt(-at.cos(), -at.sin()) * 12.0
            })
            .collect();
        // (Its ends are rounded off a little short of the picture's.)
        let drawn = Subpath::through(&part.points, false).unwrap().flatten(0.01);
        let off = (drawn.iter())
            .map(|&p| polyline::nearest(&truth, p).unwrap().point.distance(p))
            .fold(0.0, f64::max);
        assert!(off < 0.3, "{off}");
        assert!(polyline::length(&drawn) > std::f64::consts::PI * 12.0 - 2.0);
        let _ = strays;
    }

    #[test]
    fn a_picture_of_nothing_has_no_parts() {
        let read_of = |picture: &Raster, place| read(picture, place, &Reading::default());
        assert!(read_of(&painted(|_, _| None), laid()).parts.is_empty());
        assert!(read_of(&painted(|_, _| Some(WHITE)), laid()).parts.is_empty());
        let disc = painted(|x, y| {
            Some(if (x - 150.0).hypot(y - 100.0) <= 50.0 {
                RED
            } else {
                WHITE
            })
        });
        assert!(read_of(&disc, Transform::scale(0.0, 0.0)).parts.is_empty());
        assert_eq!(read_of(&disc, laid()).parts.len(), 1);
    }
}
