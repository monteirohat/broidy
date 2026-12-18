//! The eraser: what's left of an object once a band as wide as the
//! eraser has been rubbed along it.
//!
//! An object that covers an area loses the area under the band, and may
//! be left in pieces, or with a hole in it. One that's sewn along a line
//! is cut where the band passes over the line, into so many lines, each
//! with the curves it had.

use super::column_cut::joins_within;
use super::design::{Design, Object, ObjectId};
use super::stitch::{SatinColumn, Stitch};
use crate::geom::{
    Area, FLATTEN_TOLERANCE, FillRule, Path, Point, Polygon, Rect, Subpath, distance_to_segment, polyline,
};

/// An eraser. Millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eraser {
    /// How wide it rubs out.
    pub size: f64,
    /// It's a square that stays upright on the cloth as it goes, and
    /// not a disc.
    pub square: bool,
    /// What's left of a line shorter than this isn't kept.
    pub least: f64,
}

/// The least of a line that's worth keeping, until it's said.
const LEAST: f64 = 0.5;
/// The narrowest an eraser is.
const NARROWEST: f64 = 0.02;
/// An area too small to count, mm²: less than this rubbed out is
/// nothing rubbed out, and a speck this size against the eraser's edge
/// would only be sewn as a speck.
const SLIVER: f64 = 0.05;
/// A piece of an area smaller than this, mm², isn't kept; nor one
/// thinner than this, mm, taken along its outline (a thread of a shape).
const LEAST_AREA: f64 = 1.0;
const LEAST_THICK: f64 = 0.1;
/// How near what's left of an area keeps to where the eraser cut it, mm:
/// as few points as say the same shape, since it's sewn from them.
const OUTLINE: f64 = 0.03;

impl Eraser {
    /// A round eraser `size` across.
    pub fn round(size: f64) -> Eraser {
        Eraser {
            size,
            square: false,
            least: LEAST,
        }
    }

    /// A square one, `size` a side.
    pub fn square(size: f64) -> Eraser {
        Eraser {
            square: true,
            ..Eraser::round(size)
        }
    }

    pub(super) fn half(&self) -> f64 {
        self.size.max(NARROWEST) / 2.0
    }

    /// How far apart what's looked at to see whether it's under the
    /// eraser is, mm: near enough that the eraser can't pass between two
    /// looks.
    pub(super) fn step(&self) -> f64 {
        (self.half() / 2.0).clamp(NARROWEST, 0.25)
    }

    /// The cloth under the eraser rubbed along `line` (one place is a
    /// dab).
    pub fn rubbed(&self, line: &[Point]) -> Area {
        let mut places: Vec<Point> = line.iter().copied().filter(|p| p.is_finite()).collect();
        let half = self.half();
        if self.square {
            // No closer together than makes a difference: a hand's line
            // has hundreds of places.
            let mut thinned: Vec<Point> = Vec::new();
            for (i, &at) in places.iter().enumerate() {
                if thinned.last().is_none_or(|l| l.distance(at) >= half / 10.0) || i + 1 == places.len() {
                    thinned.push(at);
                }
            }
            let corners = |at: Point| {
                [
                    Point::new(at.x - half, at.y - half),
                    Point::new(at.x + half, at.y - half),
                    Point::new(at.x + half, at.y + half),
                    Point::new(at.x - half, at.y + half),
                ]
            };
            // Between one place and the next, everything between the
            // square at the one and the square at the other.
            let stamps: Vec<Vec<Point>> = match thinned.as_slice() {
                [dab] => vec![corners(*dab).to_vec()],
                many => many
                    .windows(2)
                    .map(|w| hull(corners(w[0]).into_iter().chain(corners(w[1])).collect()))
                    .collect(),
            };
            Area::from_rings(&stamps, FillRule::NonZero)
        } else {
            polyline::dedupe(&mut places, 1e-6);
            match places.as_slice() {
                [] => Area::empty(),
                [dab] => Area::from_path(&Path::circle(*dab, half), FillRule::NonZero, OUTLINE / 3.0),
                _ => Area::stroke(&[(places, false)], half * 2.0),
            }
        }
    }

    /// Whether `p` is under the eraser rubbed along `line`.
    pub fn over(&self, line: &[Point], p: Point) -> bool {
        let half = self.half();
        match line {
            [] => false,
            [dab] if self.square => (p.x - dab.x).abs() <= half && (p.y - dab.y).abs() <= half,
            [dab] => dab.distance(p) <= half,
            // (The square at some place of a stretch covers `p` when the
            // stretch passes through the square that size about `p`.)
            _ if self.square => line.windows(2).any(|w| passes(w[0], w[1], p, half)),
            _ => line.windows(2).any(|w| distance_to_segment(p, w[0], w[1]).0 <= half),
        }
    }
}

/// Whether the stretch from `a` to `b` passes through the upright square
/// that reaches `half` either way of `middle`.
fn passes(a: Point, b: Point, middle: Point, half: f64) -> bool {
    let (mut from, mut to) = (0.0f64, 1.0f64);
    for (start, way, at) in [(a.x, b.x - a.x, middle.x), (a.y, b.y - a.y, middle.y)] {
        let (low, high) = (at - half, at + half);
        if way.abs() < 1e-12 {
            if start < low || start > high {
                return false;
            }
        } else {
            let (t0, t1) = ((low - start) / way, (high - start) / way);
            from = from.max(t0.min(t1));
            to = to.min(t0.max(t1));
        }
    }
    from <= to
}

/// The least outline round `points` with no dent in it.
fn hull(mut points: Vec<Point>) -> Vec<Point> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup_by(|a, b| a.distance(*b) < 1e-9);
    if points.len() < 3 {
        return points;
    }
    let mut out: Vec<Point> = Vec::with_capacity(points.len() + 1);
    // Along the bottom of them one way, then back along the top.
    for half in [points.clone(), points.into_iter().rev().collect()] {
        let start = out.len();
        for p in half {
            while out.len() >= start + 2
                && (out[out.len() - 1] - out[out.len() - 2]).cross(p - out[out.len() - 2]) <= 0.0
            {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
    }
    out
}

/// A part of next to nothing: a speck, or a thread of a shape.
pub(super) fn slight(part: &Polygon) -> bool {
    let around: f64 = part.rings().map(|ring| polyline::length(&polyline::closed(ring))).sum();
    let area = part.area();
    area < LEAST_AREA || area < around * LEAST_THICK
}

/// A piece of an area as an outline: round it, then round each hole in
/// it, with as few points as say the same shape.
fn outlined(part: &Polygon) -> Path {
    let mut path = Path::new();
    for (k, ring) in part.rings().enumerate() {
        let mut thinned = polyline::simplify(&polyline::closed(ring), OUTLINE);
        thinned.pop();
        if thinned.len() >= 3 {
            path.subpaths.extend(Subpath::polyline(&thinned, true));
        } else if k == 0 {
            return Path::new();
        }
    }
    path
}

impl Object {
    /// Whether the eraser rubs anything out of the object's outline: not
    /// out of lettering, a photo, or a satin drawn as its two sides (a
    /// column, which is rubbed out across it instead: see
    /// [`Object::erased`]).
    pub fn erasable(&self) -> bool {
        let column = matches!(&self.stitch, Stitch::Satin(satin) if satin.column == SatinColumn::Rails);
        self.lettering.is_none() && !matches!(self.stitch, Stitch::Photo(_)) && !column
    }

    /// What `eraser` rubbed along `line` leaves of the object: None,
    /// where it rubbed none of it out, and otherwise what's left (nothing,
    /// with all of it gone).
    ///
    /// An object left in more pieces than it was in is so many objects,
    /// a piece each: an area in two halves, a line in the lines either
    /// side of the cut. What an area is left as is an outline of
    /// straight lines, with a hole where the eraser made one; of a
    /// shape sewn in satin columns found in it, each join set by hand
    /// goes with the piece it's across (see [`Design::satin_joins`]).
    ///
    /// A satin column between two sides loses each stretch of it the
    /// eraser goes right across, from one side to the other, both sides
    /// at once: what's left either side is a column each, with the rungs
    /// across it (see [`Object::is_column`]). Where it only grazes a
    /// side, the column is as it was.
    pub fn erased(&self, line: &[Point], eraser: &Eraser) -> Option<Vec<Object>> {
        let line: Vec<Point> = line.iter().copied().filter(|p| p.is_finite()).collect();
        let reach = Rect::of(&line).inflated(eraser.half());
        let column = self.is_column();
        if line.is_empty() || !(self.erasable() || column) || !reach.intersects(&self.bounds()) {
            return None;
        }
        if column {
            let mut left = self.column_rubbed(&line, eraser)?;
            after_the_last(&mut left);
            return Some(left);
        }
        let (was, parts): (usize, Vec<Path>) = if self.stitch.covers_area() {
            let whole = self.area();
            let left = whole.difference(&eraser.rubbed(&line));
            if whole.area() - left.area() <= SLIVER {
                return None;
            }
            let parts = left.polygons.iter().filter(|part| !slight(part)).map(outlined);
            (whole.polygons.len(), parts.filter(|path| !path.is_empty()).collect())
        } else {
            let step = eraser.step();
            let long = |piece: &Subpath| polyline::length(&piece.flatten(FLATTEN_TOLERANCE));
            let mut touched = false;
            let mut was = 0;
            let mut parts: Vec<Path> = Vec::new();
            let lone = |piece: Subpath| Path { subpaths: vec![piece] };
            for subpath in self.path.subpaths.iter().filter(|s| !s.segments.is_empty()) {
                was += 1;
                match subpath.without(|p| eraser.over(&line, p), step) {
                    None => parts.push(lone(subpath.clone())),
                    Some(left) => {
                        touched = true;
                        parts.extend(left.into_iter().filter(|piece| long(piece) >= eraser.least).map(lone));
                    }
                }
            }
            if !touched {
                return None;
            }
            (was, parts)
        };
        let area = self.stitch.covers_area();
        let remade = |path: Path| Object {
            path,
            // (Round a piece and round its holes: whichever way they go.)
            fill_rule: if area { FillRule::EvenOdd } else { self.fill_rule },
            ..self.clone()
        };
        let mut left: Vec<Object> = if parts.len() > was {
            parts.into_iter().map(remade).collect()
        } else if parts.is_empty() {
            Vec::new()
        } else {
            let subpaths = parts.into_iter().flat_map(|part| part.subpaths).collect();
            vec![remade(Path { subpaths })]
        };
        // A shape's joins set by hand, each with the piece it's across.
        for piece in &mut left {
            let area = piece.area();
            if let Stitch::Satin(satin) = &mut piece.stitch
                && !satin.joins.is_empty()
            {
                satin.joins = joins_within(&satin.joins, &area);
            }
        }
        after_the_last(&mut left);
        Some(left)
    }
}

/// What was asked for after an object comes after the last of what's
/// left of it.
fn after_the_last(left: &mut [Object]) {
    let last = left.len().saturating_sub(1);
    for piece in &mut left[..last] {
        piece.trim_after = false;
        piece.stop_after = false;
    }
}

impl Design {
    /// Rubs `eraser` along `line` over the design: over the objects in
    /// `only`, or over every one, with none said. What's hidden or
    /// locked stays as it is, and so does what [`Object::erasable`]
    /// says does.
    ///
    /// What's left of an object is in its place in the sewing order, in
    /// its layer and its group. Its first piece is the object still (it
    /// keeps its id) and the rest are new. Returns the ids of all that's
    /// left of the objects it rubbed something out of (none, where they're
    /// gone altogether), or None where it rubbed nothing out.
    pub fn erase(&mut self, line: &[Point], eraser: &Eraser, only: &[ObjectId]) -> Option<Vec<ObjectId>> {
        let changes: Vec<(usize, Vec<Object>)> = self
            .objects
            .iter()
            .enumerate()
            .filter(|(_, object)| only.is_empty() || only.contains(&object.id))
            .filter(|(_, object)| self.is_sewn(object) && !self.is_locked(object))
            .filter_map(|(place, object)| Some((place, object.erased(line, eraser)?)))
            .collect();
        if changes.is_empty() {
            return None;
        }
        let mut left: Vec<Vec<ObjectId>> = Vec::new();
        // (From the last, so the places before it stay where they are.)
        for (place, mut pieces) in changes.into_iter().rev() {
            for piece in pieces.iter_mut().skip(1) {
                piece.id = ObjectId(self.fresh_id());
            }
            left.push(pieces.iter().map(|piece| piece.id).collect());
            self.objects.splice(place..=place, pieces);
        }
        self.prune_groups();
        self.arrange();
        Some(left.into_iter().rev().flatten().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Segment, pt};
    use crate::model::{Color, FillStitch, ImageId, Lettering, PhotoStitch, RunStitch, SatinStitch};

    const NAVY: Color = Color::rgb(0x1d, 0x2f, 0x5f);

    fn fill(path: Path) -> Object {
        Object::new(path, Stitch::Fill(FillStitch::default()), NAVY)
    }

    fn run(path: Path) -> Object {
        Object::new(path, Stitch::Run(RunStitch::default()), NAVY)
    }

    /// A filled round, 30 mm across.
    fn round() -> Object {
        fill(Path::circle(Point::ZERO, 15.0))
    }

    fn square(x: f64, y: f64, side: f64) -> Path {
        Path::rect(Rect::new(pt(x, y), pt(x + side, y + side)))
    }

    /// How much the ring `k` of an object's outline goes round.
    fn within(object: &Object, k: usize) -> f64 {
        polyline::signed_area(&object.path.flatten(0.01)[k].points).abs()
    }

    fn ends(object: &Object) -> (Point, Point) {
        (object.path.subpaths[0].start, object.path.subpaths[0].end())
    }

    #[test]
    fn the_eraser_takes_what_its_rubbed_over_out_of_an_area() {
        // (As much as its outline in straight pieces goes round.)
        let whole = round().area().area();
        assert!((whole - std::f64::consts::PI * 15.0 * 15.0).abs() < 3.0);
        // Beside it, nothing.
        assert!(
            round()
                .erased(&[pt(30.0, -10.0), pt(30.0, 10.0)], &Eraser::round(4.0))
                .is_none()
        );
        // Right across it: two pieces, a band 4 mm wide gone from between
        // them, each an object.
        let across = round()
            .erased(&[pt(-25.0, 0.0), pt(25.0, 0.0)], &Eraser::round(4.0))
            .unwrap();
        assert_eq!(across.len(), 2);
        assert!(
            across
                .iter()
                .all(|piece| piece.path.subpaths.len() == 1 && piece.path.subpaths[0].closed)
        );
        let left: f64 = across.iter().map(|piece| piece.area().area()).sum();
        assert!((whole - left - 4.0 * 29.8).abs() < 1.0, "{left} left of {whole}");
        for piece in &across {
            let bounds = piece.bounds();
            assert!(
                bounds.center().y.abs() > 6.0 && (12.9..=13.1).contains(&bounds.height()),
                "{bounds:?}"
            );
            assert!(matches!(piece.stitch, Stitch::Fill(_)) && piece.thread == NAVY);
        }
        // A bite out of its edge: one piece still, smaller.
        let bitten = round().erased(&[pt(15.0, 0.0)], &Eraser::round(8.0)).unwrap();
        assert_eq!((bitten.len(), bitten[0].path.subpaths.len()), (1, 1));
        assert!(bitten[0].area().area() < whole - 15.0);
        // A dab in the middle of it: a hole, 6 mm across.
        let dabbed = round().erased(&[Point::ZERO], &Eraser::round(6.0)).unwrap();
        assert_eq!((dabbed.len(), dabbed[0].path.subpaths.len()), (1, 2));
        assert!((within(&dabbed[0], 0) - whole).abs() < 1.0);
        assert!((within(&dabbed[0], 1) - std::f64::consts::PI * 9.0).abs() < 0.3);
        assert!((dabbed[0].area().area() - (whole - std::f64::consts::PI * 9.0)).abs() < 1.0);
        // Rubbed again, across the hole: open to the edge, one piece.
        let opened = dabbed[0]
            .erased(&[Point::ZERO, pt(20.0, 0.0)], &Eraser::round(4.0))
            .unwrap();
        assert_eq!((opened.len(), opened[0].path.subpaths.len()), (1, 1));
        // All of it, gone.
        let gone = round()
            .erased(&[pt(-20.0, 0.0), pt(20.0, 0.0)], &Eraser::round(40.0))
            .unwrap();
        assert!(gone.is_empty());
        // Next to nothing off its edge is nothing.
        assert!(round().erased(&[pt(16.97, 0.0)], &Eraser::round(4.0)).is_none());
    }

    #[test]
    fn the_eraser_parts_a_round_drawn_by_hand_and_not_quite_closed() {
        let ring: Vec<Point> = (0..=200)
            .map(|i| {
                let turn = i as f64 / 200.0 * 1.9 * std::f64::consts::PI;
                pt(16.0 * turn.cos(), 12.0 * turn.sin())
            })
            .collect();
        // Rubbed down the middle of it, by a hand: many places.
        let down: Vec<Point> = (0..=60).map(|i| pt(0.0, -22.0 + i as f64 * 44.0 / 60.0)).collect();
        let parted = fill(Path::polyline(&ring, true))
            .erased(&down, &Eraser::round(3.0))
            .unwrap();
        assert_eq!(parted.len(), 2);
    }

    #[test]
    fn a_square_eraser_rubs_out_a_square_that_stays_upright() {
        // A dab: a square hole, 6 mm a side (a disc's is less).
        let dabbed = round().erased(&[Point::ZERO], &Eraser::square(6.0)).unwrap();
        assert_eq!((dabbed.len(), dabbed[0].path.subpaths.len()), (1, 2));
        assert!((within(&dabbed[0], 1) - 36.0).abs() < 0.01);
        let hole = Rect::of(&dabbed[0].path.flatten(0.01)[1].points);
        assert!(
            hole.center().length() < 0.01 && (hole.width() - 6.0).abs() < 0.01 && (hole.height() - 6.0).abs() < 0.01
        );
        // Taken across at a slant, it's wider than it is a side: from one
        // of its corners to the one across from it.
        let slanted = round()
            .erased(&[pt(-3.0, -3.0), pt(3.0, 3.0)], &Eraser::square(4.0))
            .unwrap();
        assert!((within(&slanted[0], 1) - (16.0 + 2.0 * 4.0 * 6.0)).abs() < 0.01);
        // And a line under it is cut at its sides: 2 mm either way of a
        // dab 4 mm a side, wherever across its top or bottom it is.
        let line = || run(Path::line(pt(-10.0, 1.9), pt(10.0, 1.9)));
        let cut = line().erased(&[Point::ZERO], &Eraser::square(4.0)).unwrap();
        assert_eq!(cut.len(), 2);
        assert!(ends(&cut[0]).1.distance(pt(-2.0, 1.9)) < 1e-4 && ends(&cut[1]).0.distance(pt(2.0, 1.9)) < 1e-4);
        // (A disc that size doesn't reach it there.)
        assert!(line().erased(&[Point::ZERO], &Eraser::round(3.6)).is_none());
        // Rubbed along at a slant, the same: the square never turns.
        let cut = line()
            .erased(&[pt(-1.0, -1.0), pt(1.0, 1.0)], &Eraser::square(4.0))
            .unwrap();
        assert!(ends(&cut[0]).1.distance(pt(-2.1, 1.9)) < 1e-4 && ends(&cut[1]).0.distance(pt(3.0, 1.9)) < 1e-4);
    }

    #[test]
    fn the_eraser_cuts_a_line_where_it_passes_over_it() {
        let line = || run(Path::line(pt(-10.0, 0.0), pt(10.0, 0.0)));
        // Beside it, nothing.
        assert!(line().erased(&[pt(0.0, 5.0)], &Eraser::round(4.0)).is_none());
        // Across its middle: two lines, 4 mm gone from between them.
        let cut = line()
            .erased(&[pt(0.0, -5.0), pt(0.0, 5.0)], &Eraser::round(4.0))
            .unwrap();
        assert_eq!(cut.len(), 2);
        assert_eq!((ends(&cut[0]).0, ends(&cut[1]).1), (pt(-10.0, 0.0), pt(10.0, 0.0)));
        assert!(ends(&cut[0]).1.distance(pt(-2.0, 0.0)) < 1e-4 && ends(&cut[1]).0.distance(pt(2.0, 0.0)) < 1e-4);
        assert!(
            cut.iter()
                .all(|piece| matches!(piece.stitch, Stitch::Run(_)) && !piece.path.subpaths[0].closed)
        );
        // Near an end, what's left past it is too short to keep.
        let eraser = Eraser {
            least: 1.0,
            ..Eraser::round(2.0)
        };
        let trimmed = line().erased(&[pt(8.5, 0.0)], &eraser).unwrap();
        assert_eq!(trimmed.len(), 1);
        assert!(ends(&trimmed[0]).1.distance(pt(7.5, 0.0)) < 1e-4);
        // All of it, gone.
        let gone = line()
            .erased(&[pt(-10.0, 0.0), pt(10.0, 0.0)], &Eraser::round(4.0))
            .unwrap();
        assert!(gone.is_empty());
        // A shape's outline, cut once, is one line: open, from one side
        // of the cut round to the other.
        let outline = run(square(-10.0, -10.0, 20.0));
        let opened = outline.erased(&[pt(0.0, -10.0)], &Eraser::round(4.0)).unwrap();
        assert_eq!((opened.len(), opened[0].path.subpaths.len()), (1, 1));
        let piece = &opened[0].path.subpaths[0];
        assert!(!piece.closed && piece.segments.len() == 5);
        assert!(piece.start.distance(pt(2.0, -10.0)) < 1e-4 && piece.end().distance(pt(-2.0, -10.0)) < 1e-4);
        // A satin along a line is cut as its line is, and stays as wide.
        let satin = Object::new(
            Path::line(pt(-10.0, 0.0), pt(10.0, 0.0)),
            Stitch::Satin(SatinStitch::of_width(3.0)),
            NAVY,
        );
        let cut = satin.erased(&[pt(0.0, 0.0)], &Eraser::round(4.0)).unwrap();
        assert_eq!(cut.len(), 2);
        assert!(cut.iter().all(|piece| piece.stitch == satin.stitch));
    }

    #[test]
    fn a_curve_cut_keeps_its_curves() {
        // A ring of four curves, cut at its top and at its bottom.
        let ring = run(Path::circle(Point::ZERO, 10.0));
        let halves = ring
            .erased(&[pt(0.0, -15.0), pt(0.0, 15.0)], &Eraser::round(4.0))
            .unwrap();
        assert_eq!(halves.len(), 2);
        let mut around = 0.0;
        for half in &halves {
            let piece = &half.path.subpaths[0];
            assert!(piece.segments.iter().all(|s| matches!(s, Segment::Cubic(..))));
            // Still on the ring, all the way, and ending 2 mm off the
            // eraser's middle.
            let points = piece.flatten(0.001);
            assert!(points.iter().all(|p| (p.length() - 10.0).abs() < 0.01));
            assert!((piece.start.x.abs() - 2.0).abs() < 1e-3 && (piece.end().x.abs() - 2.0).abs() < 1e-3);
            around += polyline::length(&points);
        }
        // Less the two stretches under the eraser (each 2 mm either way).
        let gap = 2.0 * 10.0 * (0.2f64).asin();
        assert!(
            (around - (std::f64::consts::TAU * 10.0 - 2.0 * gap)).abs() < 0.05,
            "{around}"
        );
        // The piece that goes through where the ring begins and ends is
        // one piece.
        let cut = ring
            .erased(&[pt(-15.0, 0.0), pt(-5.0, 0.0)], &Eraser::round(2.0))
            .unwrap();
        assert_eq!((cut.len(), cut[0].path.subpaths.len()), (1, 1));
        let points = cut[0].path.subpaths[0].flatten(0.001);
        assert!((polyline::length(&points) - (std::f64::consts::TAU * 10.0 - 2.0)).abs() < 0.05);
    }

    #[test]
    fn an_object_left_in_more_pieces_than_it_was_in_is_as_many_objects() {
        // Two squares, one object.
        let mut two = square(0.0, 0.0, 10.0);
        two.subpaths.extend(square(20.0, 0.0, 10.0).subpaths);
        // A bite out of one: still the one object, of two parts.
        let bitten = fill(two.clone()).erased(&[pt(0.0, 0.0)], &Eraser::round(6.0)).unwrap();
        assert_eq!((bitten.len(), bitten[0].path.subpaths.len()), (1, 2));
        // One of them gone: the one object, of one part.
        let less = fill(two.clone())
            .erased(&[pt(5.0, -2.0), pt(5.0, 12.0)], &Eraser::round(14.0))
            .unwrap();
        assert_eq!((less.len(), less[0].path.subpaths.len()), (1, 1));
        // One of them cut in two: three objects.
        let mut whole = fill(two.clone());
        (whole.trim_after, whole.stop_after) = (true, true);
        let cut = whole
            .erased(&[pt(5.0, -2.0), pt(5.0, 12.0)], &Eraser::round(2.0))
            .unwrap();
        assert_eq!(cut.len(), 3);
        // (What was to come after it comes after the last of it.)
        let after: Vec<(bool, bool)> = cut.iter().map(|piece| (piece.trim_after, piece.stop_after)).collect();
        assert_eq!(after, [(false, false), (false, false), (true, true)]);
        // The same of lines.
        let lines = run(two);
        let opened = lines.erased(&[pt(5.0, 0.0)], &Eraser::round(2.0)).unwrap();
        assert_eq!((opened.len(), opened[0].path.subpaths.len()), (1, 2));
        let parted = lines
            .erased(&[pt(5.0, -2.0), pt(5.0, 12.0)], &Eraser::round(2.0))
            .unwrap();
        assert_eq!(parted.len(), 3);
    }

    #[test]
    fn lettering_and_a_photo_stay_as_they_are_and_a_column_is_rubbed_across() {
        let across = [pt(-5.0, 5.0), pt(15.0, 5.0)];
        let mut word = fill(square(0.0, 0.0, 10.0));
        word.lettering = Some(Lettering::new("I", "Graduate", 10.0));
        let photo = Object::new(square(0.0, 0.0, 10.0), Stitch::Photo(PhotoStitch::of(ImageId(1))), NAVY);
        let mut sides = Path::line(pt(0.0, 0.0), pt(0.0, 10.0));
        sides
            .subpaths
            .extend(Path::line(pt(10.0, 0.0), pt(10.0, 10.0)).subpaths);
        let column = Object::new(sides, Stitch::Satin(SatinStitch::between_rails()), NAVY);
        for object in [word, photo] {
            assert!(!object.erasable());
            assert!(object.erased(&across, &Eraser::round(4.0)).is_none());
        }
        // A column's outline isn't rubbed out: it's rubbed out across it,
        // both its sides at once (see `column_cut`).
        assert!(!column.erasable() && column.is_column());
        assert_eq!(
            column.erased(&across, &Eraser::round(4.0)).map(|left| left.len()),
            Some(2)
        );
        assert!(
            fill(square(0.0, 0.0, 10.0))
                .erased(&across, &Eraser::round(4.0))
                .is_some()
        );
        // And a place that isn't one rubs nothing out.
        assert!(round().erased(&[pt(f64::NAN, 0.0)], &Eraser::round(4.0)).is_none());
        assert!(round().erased(&[], &Eraser::round(4.0)).is_none());
    }

    #[test]
    fn a_design_is_rubbed_out_where_its_open_to_it() {
        let across = [pt(-5.0, 5.0), pt(100.0, 5.0)];
        let eraser = Eraser::round(2.0);
        let mut design = Design::new("rubbed");
        let first = design.add(fill(square(0.0, 0.0, 10.0)).named("first"));
        let locked = design.add(fill(square(20.0, 0.0, 10.0)).named("locked"));
        let hidden = design.add(fill(square(40.0, 0.0, 10.0)).named("hidden"));
        let small = design.add(fill(square(60.0, 4.5, 1.0)).named("small"));
        let last = design.add(run(Path::line(pt(85.0, 0.0), pt(85.0, 10.0))).named("last"));
        design.object_mut(locked).unwrap().locked = true;
        design.object_mut(hidden).unwrap().hidden = true;
        let group = design.group(&[first, last], "pair").unwrap();
        // Over nothing, nothing.
        let mut same = design.clone();
        assert!(same.erase(&[pt(0.0, 50.0), pt(100.0, 50.0)], &eraser, &[]).is_none());
        assert_eq!(same, design);
        // Over one of them only, when it's said.
        let mut one = design.clone();
        assert_eq!(one.erase(&across, &eraser, &[last]).map(|left| left.len()), Some(2));
        assert_eq!(one.objects.len(), 6);
        assert!(one.erase(&across, &eraser, &[locked, hidden]).is_none());
        // Over all of them: each in two, in its place, but for the ones
        // locked and hidden (as they were) and the small one (gone).
        let left = design.erase(&across, &eraser, &[]).unwrap();
        let names: Vec<&str> = design.objects.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(names, ["first", "first", "locked", "hidden", "last", "last"]);
        assert_eq!(left.len(), 4);
        assert_eq!((left[0], left[2]), (first, last));
        assert_eq!(
            left,
            [
                design.objects[0].id,
                design.objects[1].id,
                design.objects[4].id,
                design.objects[5].id
            ]
        );
        assert!(design.object(small).is_none());
        // Every id is its own, and the pieces are in the group still.
        let mut ids: Vec<ObjectId> = design.objects.iter().map(|o| o.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 6);
        assert_eq!(design.group_objects(group), left);
        assert_eq!(design.object(locked).unwrap().path, square(20.0, 0.0, 10.0));
    }
}
