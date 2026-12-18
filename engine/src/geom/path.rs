//! Drawn paths: lines and Bézier curves, as a drawing program has them.
//!
//! A [`Path`] is what an object's outline is kept as. The stitch
//! generators don't work on curves: they ask for the path flattened into
//! straight pieces ([`Path::flatten`]).

use super::point::{Point, pt};
use super::transform::{Rect, Transform};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt::Write as _;

/// One piece of a subpath, from where the last one ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment {
    Line(Point),
    /// A quadratic curve: its control point, then its end.
    Quad(Point, Point),
    /// A cubic curve: its two control points, then its end.
    Cubic(Point, Point, Point),
}

impl Segment {
    /// Where the segment ends.
    pub fn end(&self) -> Point {
        match *self {
            Segment::Line(p) | Segment::Quad(_, p) | Segment::Cubic(_, _, p) => p,
        }
    }

    pub(super) fn map(&self, f: impl Fn(Point) -> Point) -> Segment {
        match *self {
            Segment::Line(p) => Segment::Line(f(p)),
            Segment::Quad(c, p) => Segment::Quad(f(c), f(p)),
            Segment::Cubic(c1, c2, p) => Segment::Cubic(f(c1), f(c2), f(p)),
        }
    }
}

impl Segment {
    /// The point `t` of the way along the segment (0 to 1), which starts
    /// at `from`.
    pub fn at(&self, from: Point, t: f64) -> Point {
        match *self {
            Segment::Line(p) => from.lerp(p, t),
            Segment::Quad(c, p) => from.lerp(c, t).lerp(c.lerp(p, t), t),
            Segment::Cubic(c1, c2, p) => blossom(from, c1, c2, p, [t, t, t]),
        }
    }

    /// The stretch of the segment from `t0` to `t1` of the way along
    /// it: where that starts, and the segment from there.
    pub fn between(&self, from: Point, t0: f64, t1: f64) -> (Point, Segment) {
        if t0 <= 0.0 && t1 >= 1.0 {
            return (from, *self);
        }
        // (Its own ends are kept to the last bit, not worked out again.)
        let start = if t0 <= 0.0 { from } else { self.at(from, t0) };
        let end = if t1 >= 1.0 { self.end() } else { self.at(from, t1) };
        let part = match *self {
            Segment::Line(_) => Segment::Line(end),
            Segment::Quad(c, p) => Segment::Quad(from.lerp(c, t0).lerp(c.lerp(p, t0), t1), end),
            Segment::Cubic(c1, c2, p) => Segment::Cubic(
                blossom(from, c1, c2, p, [t0, t0, t1]),
                blossom(from, c1, c2, p, [t0, t1, t1]),
                end,
            ),
        };
        (start, part)
    }

    /// No shorter than the segment is: the length of the lines through
    /// its control points.
    fn reach(&self, from: Point) -> f64 {
        match *self {
            Segment::Line(p) => from.distance(p),
            Segment::Quad(c, p) => from.distance(c) + c.distance(p),
            Segment::Cubic(c1, c2, p) => from.distance(c1) + c1.distance(c2) + c2.distance(p),
        }
    }
}

/// A cubic curve's point for three parameters, one used at each step of
/// working it out: all three the same, a point of the curve; mixed, the
/// control points of a stretch of it.
fn blossom(p0: Point, c1: Point, c2: Point, p1: Point, t: [f64; 3]) -> Point {
    let (a, b, c) = (p0.lerp(c1, t[0]), c1.lerp(c2, t[0]), c2.lerp(p1, t[0]));
    a.lerp(b, t[1]).lerp(b.lerp(c, t[1]), t[2])
}

/// One stroke of the pen: a start and the segments from it.
#[derive(Clone, Debug, PartialEq)]
pub struct Subpath {
    pub start: Point,
    pub segments: Vec<Segment>,
    /// Joined back to its start.
    pub closed: bool,
}

impl Subpath {
    pub fn new(start: Point) -> Subpath {
        Subpath {
            start,
            segments: Vec::new(),
            closed: false,
        }
    }

    /// A subpath of straight pieces through `points`.
    pub fn polyline(points: &[Point], closed: bool) -> Option<Subpath> {
        let (&start, rest) = points.split_first()?;
        Some(Subpath {
            start,
            segments: rest.iter().map(|&p| Segment::Line(p)).collect(),
            closed,
        })
    }

    pub fn end(&self) -> Point {
        self.segments.last().map_or(self.start, Segment::end)
    }

    /// The subpath in straight pieces no further than `tol` from the
    /// curve. A closed one doesn't repeat its start at the end.
    pub fn flatten(&self, tol: f64) -> Vec<Point> {
        let mut out = vec![self.start];
        let mut at = self.start;
        for seg in &self.segments {
            match *seg {
                Segment::Line(p) => out.push(p),
                Segment::Quad(c, p) => flatten_quad(at, c, p, tol, &mut out),
                Segment::Cubic(c1, c2, p) => flatten_cubic(at, c1, c2, p, tol, &mut out),
            }
            at = seg.end();
        }
        // Points that fall on each other tell the stitches nothing.
        out.dedup_by(|b, a| a.distance(*b) < 1e-9);
        if self.closed && out.len() > 1 && out[0].distance(out[out.len() - 1]) < 1e-9 {
            out.pop();
        }
        out
    }

    /// The same subpath drawn from its other end.
    pub fn reversed(&self) -> Subpath {
        let mut starts = vec![self.start];
        starts.extend(self.segments.iter().map(Segment::end));
        let segments = self
            .segments
            .iter()
            .enumerate()
            .rev()
            .map(|(i, seg)| match *seg {
                Segment::Line(_) => Segment::Line(starts[i]),
                Segment::Quad(c, _) => Segment::Quad(c, starts[i]),
                Segment::Cubic(c1, c2, _) => Segment::Cubic(c2, c1, starts[i]),
            })
            .collect();
        Subpath {
            start: self.end(),
            segments,
            closed: self.closed,
        }
    }
}

impl Subpath {
    /// A closed subpath that goes out along a line and back along
    /// itself is that line, drawn the only way an outline can draw one:
    /// this is the line, open, from one of its ends to the other. None
    /// for a subpath that isn't such (it encloses something).
    ///
    /// Single-line fonts are made this way: a font file holds outlines
    /// only, so each stroke of a letter is an outline with nothing in it.
    pub fn retraced(&self, tol: f64) -> Option<Subpath> {
        if !self.closed || self.segments.is_empty() {
            return None;
        }
        // Round the whole of it, the closing line included.
        let mut segments = self.segments.clone();
        if self.end().distance(self.start) > tol {
            segments.push(Segment::Line(self.start));
        }
        let n = segments.len();
        if n < 2 || !n.is_multiple_of(2) {
            return None;
        }
        // Where each segment starts.
        let from = |i: usize| {
            if i.is_multiple_of(n) {
                self.start
            } else {
                segments[(i - 1) % n].end()
            }
        };
        let near = |a: Point, b: Point| a.distance(b) <= tol;
        // Segment `i` is segment `j` drawn the other way.
        let mirrors = |i: usize, j: usize| -> bool {
            let (i, j) = (i % n, j % n);
            near(from(i), segments[j].end())
                && near(segments[i].end(), from(j))
                && match (segments[i], segments[j]) {
                    (Segment::Line(_), Segment::Line(_)) => true,
                    (Segment::Quad(c, _), Segment::Quad(d, _)) => near(c, d),
                    (Segment::Cubic(c1, c2, _), Segment::Cubic(d1, d2, _)) => near(c1, d2) && near(c2, d1),
                    _ => false,
                }
        };
        // It may start anywhere along the line: look for the end it
        // turns round at.
        let turn = (0..n).find(|&r| (0..n / 2).all(|k| mirrors(r + k, r + n - 1 - k)))?;
        let line: Vec<Segment> = (0..n / 2).map(|k| segments[(turn + k) % n]).collect();
        // (Out and back over no distance at all is a dot, not a line.)
        let start = from(turn);
        if line.iter().all(|s| near(s.end(), start)) {
            return None;
        }
        Some(Subpath {
            start,
            segments: line,
            closed: false,
        })
    }
}

impl Subpath {
    /// What's left of the subpath with every part of it where `gone`
    /// holds taken away: so many open lines, their curves as they were
    /// (none, with all of it gone). A closed one cut once is one line,
    /// from one side of the cut round to the other. None, where nothing
    /// of it is gone.
    ///
    /// The subpath is looked at every `step` along it, so a part that's
    /// gone for less than that may be missed.
    pub fn without(&self, gone: impl Fn(Point) -> bool, step: f64) -> Option<Vec<Subpath>> {
        let mut segments = self.segments.clone();
        if self.closed && self.end().distance(self.start) > 1e-9 {
            segments.push(Segment::Line(self.start));
        }
        let mut pieces: Vec<Subpath> = Vec::new();
        // The piece that reaches the end of the last segment looked at.
        let mut open: Option<Subpath> = None;
        let mut touched = false;
        // Whether the first piece starts where the subpath does.
        let mut leads = false;
        let mut from = self.start;
        for (i, segment) in segments.iter().enumerate() {
            let n = (segment.reach(from) / step.max(1e-6)).ceil().clamp(1.0, 4096.0) as usize;
            // The stretches of it that stay, as how far along it.
            let mut kept: Vec<(f64, f64)> = Vec::new();
            let mut was = gone(from);
            let mut since = 0.0;
            for k in 1..=n {
                let t = k as f64 / n as f64;
                let is = gone(segment.at(from, t));
                if is != was {
                    // Where between the two it changes.
                    let (mut lo, mut hi) = ((k - 1) as f64 / n as f64, t);
                    for _ in 0..24 {
                        let mid = (lo + hi) / 2.0;
                        if gone(segment.at(from, mid)) == was {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    let edge = (lo + hi) / 2.0;
                    if was {
                        since = edge;
                    } else {
                        kept.push((since, edge));
                    }
                    was = is;
                }
            }
            if !was {
                kept.push((since, 1.0));
            }
            touched |= kept != [(0.0, 1.0)];
            if i == 0 {
                leads = kept.first().is_some_and(|k| k.0 <= 0.0);
            }
            if kept.first().is_none_or(|k| k.0 > 0.0) {
                pieces.extend(open.take());
            }
            for (t0, t1) in kept {
                let (start, part) = segment.between(from, t0, t1);
                match &mut open {
                    Some(piece) if t0 <= 0.0 => piece.segments.push(part),
                    _ => {
                        pieces.extend(open.take());
                        open = Some(Subpath {
                            start,
                            segments: vec![part],
                            closed: false,
                        });
                    }
                }
                if t1 < 1.0 {
                    pieces.extend(open.take());
                }
            }
            from = segment.end();
        }
        if !touched {
            return None;
        }
        if let Some(mut last) = open.take() {
            // Round a closed one, its last piece runs on into its first.
            if self.closed && leads && !pieces.is_empty() {
                last.segments.append(&mut pieces[0].segments);
                pieces[0] = last;
            } else {
                pieces.push(last);
            }
        }
        Some(pieces)
    }
}

/// A place on a subpath: one of its segments (counted from 0; a closed
/// one's line back to its start, where it has one, is the last), and
/// how far along that segment, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub segment: usize,
    pub t: f64,
}

/// A point a smooth line is drawn through (see [`Subpath::through`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    pub at: Point,
    /// The line turns here as sharply as its neighbours make it. Left
    /// out, it runs smoothly through.
    pub corner: bool,
}

impl Subpath {
    /// The segments all the way round: with a closed one's line back to
    /// its start, where it doesn't end there already.
    pub(super) fn round(&self) -> Vec<Segment> {
        let mut segments = self.segments.clone();
        if self.closed && self.end().distance(self.start) > 1e-9 {
            segments.push(Segment::Line(self.start));
        }
        segments
    }

    /// Where segment `i` of `segments` starts.
    pub(super) fn from(&self, segments: &[Segment], i: usize) -> Point {
        if i == 0 { self.start } else { segments[i - 1].end() }
    }

    /// The point at a place. None, of a place the subpath hasn't got.
    pub fn point_at(&self, place: Place) -> Option<Point> {
        let segments = self.round();
        let segment = segments.get(place.segment)?;
        Some(segment.at(self.from(&segments, place.segment), place.t.clamp(0.0, 1.0)))
    }

    /// The place on the subpath nearest `p`: where, the point there, and
    /// how far from `p` it is. None, of a subpath with no segments.
    pub fn nearest(&self, p: Point) -> Option<(Place, Point, f64)> {
        let segments = self.round();
        let mut best: Option<(Place, Point, f64)> = None;
        for (i, segment) in segments.iter().enumerate() {
            let from = self.from(&segments, i);
            let far = |t: f64| segment.at(from, t).distance(p);
            // Looked at every so far along, then closed in on round the
            // nearest look.
            let n = (segment.reach(from) / 0.5).ceil().clamp(8.0, 512.0) as usize;
            let k = (0..=n).min_by(|&a, &b| far(a as f64 / n as f64).total_cmp(&far(b as f64 / n as f64)))?;
            let (mut lo, mut hi) = (
                (k.saturating_sub(1)) as f64 / n as f64,
                ((k + 1).min(n)) as f64 / n as f64,
            );
            for _ in 0..40 {
                let (a, b) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
                if far(a) <= far(b) {
                    hi = b;
                } else {
                    lo = a;
                }
            }
            let t = (lo + hi) / 2.0;
            if best.is_none_or(|b| far(t) < b.2) {
                best = Some((Place { segment: i, t }, segment.at(from, t), far(t)));
            }
        }
        best
    }

    /// The subpath with a point more, at `place`: the same line, its
    /// segment there in two. As it is, where the place is an end of a
    /// segment already (or isn't on the subpath).
    pub fn inserted(&self, place: Place) -> Subpath {
        let mut segments = self.round();
        if place.segment >= segments.len() || place.t <= 1e-9 || place.t >= 1.0 - 1e-9 {
            return self.clone();
        }
        let from = self.from(&segments, place.segment);
        let (_, first) = segments[place.segment].between(from, 0.0, place.t);
        let (_, second) = segments[place.segment].between(from, place.t, 1.0);
        segments.splice(place.segment..=place.segment, [first, second]);
        // (The line back to the start stays unsaid, where it wasn't the
        // one that changed.)
        if place.segment < self.segments.len() {
            segments.truncate(self.segments.len() + 1);
        }
        Subpath {
            start: self.start,
            segments,
            closed: self.closed,
        }
    }

    /// The subpath cut at `place`. An open one is in two there (one, cut
    /// at an end of it); a closed one is one open line, from the cut
    /// round to the cut.
    pub fn split_at(&self, place: Place) -> Vec<Subpath> {
        let segments = self.round();
        if place.segment >= segments.len() {
            return vec![self.clone()];
        }
        let t = place.t.clamp(0.0, 1.0);
        let from = self.from(&segments, place.segment);
        let (_, before) = segments[place.segment].between(from, 0.0, t);
        let (cut, after) = segments[place.segment].between(from, t, 1.0);
        let mut first: Vec<Segment> = segments[..place.segment].to_vec();
        if t > 1e-9 {
            first.push(before);
        }
        let mut second: Vec<Segment> = Vec::new();
        if t < 1.0 - 1e-9 {
            second.push(after);
        }
        second.extend_from_slice(&segments[place.segment + 1..]);
        let open = |start: Point, segments: Vec<Segment>| Subpath {
            start,
            segments,
            closed: false,
        };
        if self.closed {
            second.extend(first);
            return vec![open(cut, second)];
        }
        [open(self.start, first), open(cut, second)]
            .into_iter()
            .filter(|piece| !piece.segments.is_empty())
            .collect()
    }

    /// How many segments it has all the way round: a closed one's line
    /// back to its start too, where it doesn't end there already (the
    /// places on it are counted along these).
    pub fn round_len(&self) -> usize {
        self.round().len()
    }

    /// The subpath in straight pieces, each point with its place on it:
    /// a straight segment as it is, a curve in pieces no longer than
    /// about `step` round it. From its start to its end; a closed one's
    /// back to its start.
    pub fn placed(&self, step: f64) -> Vec<(Point, Place)> {
        let segments = self.round();
        let mut out = vec![(self.start, Place { segment: 0, t: 0.0 })];
        for (i, segment) in segments.iter().enumerate() {
            let from = self.from(&segments, i);
            let n = match segment {
                Segment::Line(_) => 1,
                _ => (segment.reach(from) / step.max(1e-6)).ceil().clamp(1.0, 4096.0) as usize,
            };
            for k in 1..=n {
                let t = k as f64 / n as f64;
                out.push((segment.at(from, t), Place { segment: i, t }));
            }
        }
        out
    }

    /// The stretch of the subpath from one place on it to another, as
    /// an open line with its curves as they were: on along it, and on a
    /// closed one round past its start where `to` comes before `from`
    /// (from a place round to itself, all the way round). Nothing (no
    /// segments) of an open one where `to` doesn't come after `from`.
    pub fn stretch(&self, from: Place, to: Place) -> Subpath {
        let segments = self.round();
        let n = segments.len();
        if n == 0 {
            return Subpath::new(self.start);
        }
        // (The end of a segment is the start of the next.)
        let settled = |p: Place| {
            let (segment, t) = (p.segment.min(n - 1), p.t.clamp(0.0, 1.0));
            match t >= 1.0 - 1e-12 {
                true if segment + 1 < n => Place {
                    segment: segment + 1,
                    t: 0.0,
                },
                true if self.closed => Place { segment: 0, t: 0.0 },
                _ => Place { segment, t },
            }
        };
        let (from, to) = (settled(from), settled(to));
        let back = to.segment < from.segment || (to.segment == from.segment && to.t <= from.t);
        if back && !self.closed {
            return Subpath::new(self.point_at(from).unwrap_or(self.start));
        }
        let steps = if back {
            n - from.segment + to.segment
        } else {
            to.segment - from.segment
        };
        let mut start: Option<Point> = None;
        let mut out: Vec<Segment> = Vec::with_capacity(steps + 1);
        for k in 0..=steps {
            let i = (from.segment + k) % n;
            let t0 = if k == 0 { from.t } else { 0.0 };
            let t1 = if k == steps { to.t } else { 1.0 };
            if t1 > t0 + 1e-12 {
                let (begins, part) = segments[i].between(self.from(&segments, i), t0, t1);
                start.get_or_insert(begins);
                out.push(part);
            }
        }
        Subpath {
            start: start.unwrap_or_else(|| self.point_at(from).unwrap_or(self.start)),
            segments: out,
            closed: false,
        }
    }

    /// The subpath with the point at `place` dragged to `to`: the
    /// segment it's on bends into a curve to go through there, its two
    /// ends where they were and the rest of the subpath as it was.
    pub fn bent(&self, place: Place, to: Point) -> Subpath {
        let mut segments = self.round();
        let t = place.t.clamp(0.0, 1.0);
        if place.segment >= segments.len() || t <= 1e-6 || t >= 1.0 - 1e-6 {
            return self.clone();
        }
        let from = self.from(&segments, place.segment);
        let by = to - segments[place.segment].at(from, t);
        // As a cubic curve, whatever it was.
        let (c1, c2, end) = match segments[place.segment] {
            Segment::Line(p) => (from.lerp(p, 1.0 / 3.0), from.lerp(p, 2.0 / 3.0), p),
            Segment::Quad(c, p) => (from.lerp(c, 2.0 / 3.0), p.lerp(c, 2.0 / 3.0), p),
            Segment::Cubic(c1, c2, p) => (c1, c2, p),
        };
        // Its two control points moved, the nearer one more, by as much
        // as moves the point there by `by`.
        let s = 1.0 - t;
        let (pull1, pull2) = (3.0 * s * s * t, 3.0 * s * t * t);
        let share = 1.0 / (pull1 * s + pull2 * t);
        segments[place.segment] = Segment::Cubic(c1 + by * (s * share), c2 + by * (t * share), end);
        if place.segment < self.segments.len() {
            segments.truncate(self.segments.len());
        }
        Subpath {
            start: self.start,
            segments,
            closed: self.closed,
        }
    }

    /// A line through `anchors`, in order (`closed`: and back to the
    /// first): smoothly through each, but for the ones that are corners.
    /// How it bends is worked out from where the anchors are, and moving
    /// one bends it again: a path drawn by placing points only. None, of
    /// fewer than two (three, closed).
    pub fn through(anchors: &[Anchor], closed: bool) -> Option<Subpath> {
        let n = anchors.len();
        if n < 2 || (closed && n < 3) {
            return None;
        }
        let at = |i: usize| anchors[i % n].at;
        // The control point the line leaves anchor `i` by (`onward`) or
        // comes into it by: a third of the way to its neighbour on that
        // side, along the line between its two neighbours. None, at a
        // corner or an end, where the line is free to go as it will.
        let handle = |i: usize, onward: bool| -> Option<Point> {
            let (has_before, has_after) = (closed || i > 0, closed || i + 1 < n);
            if anchors[i % n].corner || !has_before || !has_after {
                return None;
            }
            let (before, here, after) = (at(i + n - 1), at(i), at(i + 1));
            let along = (after - before).normalized();
            Some(if onward {
                here + along * (here.distance(after) / 3.0)
            } else {
                here - along * (here.distance(before) / 3.0)
            })
        };
        let count = if closed { n } else { n - 1 };
        let segments = (0..count)
            .map(|i| {
                let (a, b) = (at(i), at(i + 1));
                match (handle(i, true), handle((i + 1) % n, false)) {
                    (None, None) => Segment::Line(b),
                    // (A free end heads halfway towards the other's
                    // control point.)
                    (Some(c1), None) => Segment::Cubic(c1, b.midpoint(c1), b),
                    (None, Some(c2)) => Segment::Cubic(a.midpoint(c2), c2, b),
                    (Some(c1), Some(c2)) => Segment::Cubic(c1, c2, b),
                }
            })
            .collect();
        Some(Subpath {
            start: at(0),
            segments,
            closed,
        })
    }

    /// This line and `other` as one: joined by the two of their ends
    /// that are nearest each other, with a straight line between where
    /// those aren't at the same place, and either line turned round
    /// where it has to be. None, of a closed line or one of no length.
    pub fn joined(&self, other: &Subpath) -> Option<Subpath> {
        if self.closed || other.closed || self.segments.is_empty() || other.segments.is_empty() {
            return None;
        }
        // Each way they could run on from one to the other.
        let ways = [
            (self.clone(), other.clone()),
            (self.clone(), other.reversed()),
            (self.reversed(), other.clone()),
            (other.clone(), self.clone()),
        ];
        let (mut first, second) = ways
            .into_iter()
            .min_by(|x, y| x.0.end().distance(x.1.start).total_cmp(&y.0.end().distance(y.1.start)))?;
        if first.end().distance(second.start) > 1e-6 {
            first.segments.push(Segment::Line(second.start));
        }
        first.segments.extend(second.segments);
        Some(first)
    }

    /// The line through its anchors again with the one at `index` moved
    /// to `to`: a smooth point bends the line through where it's put,
    /// and a corner or an end takes the line's end there. None: there's
    /// no such anchor.
    pub fn dragged(&self, index: usize, to: Point) -> Option<Subpath> {
        let mut anchors = self.anchors();
        anchors.get_mut(index)?.at = to;
        Subpath::through(&anchors, self.closed)
    }

    /// The subpath's points as anchors (to move, and draw a line through
    /// again): each a corner where the line turns at it.
    pub fn anchors(&self) -> Vec<Anchor> {
        let segments = self.round();
        let n = segments.len();
        // Which way a segment leaves its start, and comes into its end.
        let leaves = |i: usize| -> Point {
            let from = self.from(&segments, i);
            (segments[i].at(from, 1e-3) - from).normalized()
        };
        let arrives = |i: usize| -> Point {
            let from = self.from(&segments, i);
            (segments[i].end() - segments[i].at(from, 1.0 - 1e-3)).normalized()
        };
        let turns = |before: usize, after: usize| arrives(before).dot(leaves(after)) < 0.9998;
        let mut anchors: Vec<Anchor> = Vec::with_capacity(n + 1);
        for i in 0..n {
            let corner = if i > 0 {
                turns(i - 1, i)
            } else {
                self.closed && turns(n - 1, 0)
            };
            anchors.push(Anchor {
                at: self.from(&segments, i),
                corner,
            });
        }
        if !self.closed && n > 0 {
            anchors.push(Anchor {
                at: self.end(),
                corner: false,
            });
        }
        anchors
    }
}

/// A flattened subpath: straight pieces, and whether they close.
#[derive(Clone, Debug, PartialEq)]
pub struct Flat {
    pub points: Vec<Point>,
    pub closed: bool,
}

/// A drawn outline: any number of subpaths.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    pub subpaths: Vec<Subpath>,
}

/// How far a flattened curve may stray from the true one, mm, unless a
/// caller says otherwise: well under a thread's width.
pub const FLATTEN_TOLERANCE: f64 = 0.03;

impl Path {
    pub fn new() -> Path {
        Path::default()
    }

    /// The path with every subpath that only goes out and back along a
    /// line (see [`Subpath::retraced`]) as that line, and how many of
    /// them there were.
    pub fn single_lines(&self, tol: f64) -> (Path, usize) {
        let mut lines = 0;
        let subpaths = self
            .subpaths
            .iter()
            .map(|s| match s.retraced(tol) {
                Some(line) => {
                    lines += 1;
                    line
                }
                None => s.clone(),
            })
            .collect();
        (Path { subpaths }, lines)
    }

    pub fn is_empty(&self) -> bool {
        self.subpaths.iter().all(|s| s.segments.is_empty())
    }

    // --- building -------------------------------------------------------

    pub fn move_to(&mut self, p: Point) -> &mut Path {
        self.subpaths.push(Subpath::new(p));
        self
    }

    fn current(&mut self) -> &mut Subpath {
        if self.subpaths.last().is_none_or(|s| s.closed) {
            // Drawing on after a close starts where the closed one did.
            let at = self.subpaths.last().map_or(Point::ZERO, |s| s.start);
            self.subpaths.push(Subpath::new(at));
        }
        self.subpaths.last_mut().unwrap()
    }

    pub fn line_to(&mut self, p: Point) -> &mut Path {
        self.current().segments.push(Segment::Line(p));
        self
    }

    pub fn quad_to(&mut self, c: Point, p: Point) -> &mut Path {
        self.current().segments.push(Segment::Quad(c, p));
        self
    }

    pub fn cubic_to(&mut self, c1: Point, c2: Point, p: Point) -> &mut Path {
        self.current().segments.push(Segment::Cubic(c1, c2, p));
        self
    }

    pub fn close(&mut self) -> &mut Path {
        if let Some(s) = self.subpaths.last_mut() {
            s.closed = true;
        }
        self
    }

    /// A path of straight pieces through `points`.
    pub fn polyline(points: &[Point], closed: bool) -> Path {
        Path {
            subpaths: Subpath::polyline(points, closed).into_iter().collect(),
        }
    }

    pub fn line(a: Point, b: Point) -> Path {
        Path::polyline(&[a, b], false)
    }

    pub fn rect(r: Rect) -> Path {
        Path::polyline(&[r.min, pt(r.max.x, r.min.y), r.max, pt(r.min.x, r.max.y)], true)
    }

    /// An ellipse, in four cubic curves.
    pub fn ellipse(center: Point, rx: f64, ry: f64) -> Path {
        // The handle length that brings a cubic closest to a quarter circle.
        const K: f64 = 0.552_284_749_830_793_4;
        let (c, kx, ky) = (center, rx * K, ry * K);
        let mut p = Path::new();
        p.move_to(pt(c.x + rx, c.y))
            .cubic_to(pt(c.x + rx, c.y + ky), pt(c.x + kx, c.y + ry), pt(c.x, c.y + ry))
            .cubic_to(pt(c.x - kx, c.y + ry), pt(c.x - rx, c.y + ky), pt(c.x - rx, c.y))
            .cubic_to(pt(c.x - rx, c.y - ky), pt(c.x - kx, c.y - ry), pt(c.x, c.y - ry))
            .cubic_to(pt(c.x + kx, c.y - ry), pt(c.x + rx, c.y - ky), pt(c.x + rx, c.y))
            .close();
        p
    }

    pub fn circle(center: Point, radius: f64) -> Path {
        Path::ellipse(center, radius, radius)
    }

    /// A regular polygon of `sides` corners, the first one straight up.
    pub fn regular_polygon(center: Point, radius: f64, sides: usize) -> Path {
        let sides = sides.max(3);
        let pts: Vec<Point> = (0..sides)
            .map(|i| {
                let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * i as f64 / sides as f64;
                center + Point::from_angle(a) * radius
            })
            .collect();
        Path::polyline(&pts, true)
    }

    /// A star of `points` tips, the first one straight up; `inner` is the
    /// radius of the notches between them.
    pub fn star(center: Point, outer: f64, inner: f64, points: usize) -> Path {
        let n = points.max(2) * 2;
        let pts: Vec<Point> = (0..n)
            .map(|i| {
                let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * i as f64 / n as f64;
                center + Point::from_angle(a) * if i % 2 == 0 { outer } else { inner }
            })
            .collect();
        Path::polyline(&pts, true)
    }

    // --- reading --------------------------------------------------------

    /// Every subpath in straight pieces no further than `tol` from the
    /// curve. Subpaths with nothing drawn are left out.
    pub fn flatten(&self, tol: f64) -> Vec<Flat> {
        self.subpaths
            .iter()
            .filter(|s| !s.segments.is_empty())
            .map(|s| Flat {
                points: s.flatten(tol),
                closed: s.closed,
            })
            .filter(|f| f.points.len() >= 2)
            .collect()
    }

    /// The box round the path. (Round its curves' control points too, so
    /// it can be a little generous.)
    pub fn bounds(&self) -> Rect {
        let mut r = Rect::EMPTY;
        for s in &self.subpaths {
            r.add(s.start);
            for seg in &s.segments {
                match *seg {
                    Segment::Line(p) => r.add(p),
                    Segment::Quad(c, p) => {
                        r.add(c);
                        r.add(p);
                    }
                    Segment::Cubic(c1, c2, p) => {
                        r.add(c1);
                        r.add(c2);
                        r.add(p);
                    }
                }
            }
        }
        r
    }

    /// The box round the path as it's drawn, curves measured as curves.
    pub fn tight_bounds(&self) -> Rect {
        let mut r = Rect::EMPTY;
        for f in self.flatten(FLATTEN_TOLERANCE) {
            for p in f.points {
                r.add(p);
            }
        }
        r
    }

    pub fn transformed(&self, t: Transform) -> Path {
        Path {
            subpaths: self
                .subpaths
                .iter()
                .map(|s| Subpath {
                    start: t.apply(s.start),
                    segments: s.segments.iter().map(|seg| seg.map(|p| t.apply(p))).collect(),
                    closed: s.closed,
                })
                .collect(),
        }
    }

    /// Whether every subpath is closed (and there is one).
    pub fn is_closed(&self) -> bool {
        !self.subpaths.is_empty() && self.subpaths.iter().all(|s| s.closed)
    }

    // --- as text --------------------------------------------------------

    /// The path as SVG path data (`M 0 0 L 10 0 … Z`), absolute
    /// coordinates, to `decimals` places.
    pub fn to_svg(&self, decimals: usize) -> String {
        let mut out = String::new();
        let num = |v: f64| {
            let s = format!("{v:.decimals$}");
            let s = if s.contains('.') {
                s.trim_end_matches('0').trim_end_matches('.')
            } else {
                &s
            };
            if s == "-0" { "0".to_string() } else { s.to_string() }
        };
        let put = |out: &mut String, cmd: char, pts: &[Point]| {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push(cmd);
            for p in pts {
                let _ = write!(out, " {} {}", num(p.x), num(p.y));
            }
        };
        for s in &self.subpaths {
            put(&mut out, 'M', &[s.start]);
            for seg in &s.segments {
                match *seg {
                    Segment::Line(p) => put(&mut out, 'L', &[p]),
                    Segment::Quad(c, p) => put(&mut out, 'Q', &[c, p]),
                    Segment::Cubic(c1, c2, p) => put(&mut out, 'C', &[c1, c2, p]),
                }
            }
            if s.closed {
                put(&mut out, 'Z', &[]);
            }
        }
        out
    }

    /// Reads SVG path data: every command of the SVG path grammar, with
    /// arcs turned into cubic curves.
    pub fn from_svg(d: &str) -> Result<Path, PathError> {
        svg_data::parse(d)
    }
}

impl Serialize for Path {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        // Hundredths of a micron: nothing is lost that a needle could find.
        s.serialize_str(&self.to_svg(5))
    }
}

impl<'de> Deserialize<'de> for Path {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Path, D::Error> {
        let text = String::deserialize(d)?;
        Path::from_svg(&text).map_err(serde::de::Error::custom)
    }
}

/// Path data that couldn't be read.
#[derive(Clone, Debug, PartialEq)]
pub struct PathError {
    /// Where in the text it went wrong (a byte offset).
    pub at: usize,
    pub message: &'static str,
}

impl std::fmt::Display for PathError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "path data, at {}: {}", self.at, self.message)
    }
}

impl std::error::Error for PathError {}

// --- flattening -----------------------------------------------------------

/// The most pieces one curve is cut into.
const MAX_PIECES: f64 = 2000.0;

pub fn flatten_quad(p0: Point, c: Point, p1: Point, tol: f64, out: &mut Vec<Point>) {
    // The curve strays from its chord by at most a quarter of its second
    // difference; `n` pieces bring that down by n².
    let dd = (p0 - c * 2.0 + p1).length();
    let n = ((dd / (4.0 * tol.max(1e-6))).sqrt().ceil()).clamp(1.0, MAX_PIECES) as usize;
    for i in 1..=n {
        let t = i as f64 / n as f64;
        let u = 1.0 - t;
        out.push(p0 * (u * u) + c * (2.0 * u * t) + p1 * (t * t));
    }
}

pub fn flatten_cubic(p0: Point, c1: Point, c2: Point, p1: Point, tol: f64, out: &mut Vec<Point>) {
    // As for the quadratic, with the larger of the cubic's two second
    // differences (Wang's bound).
    let dd = (p0 - c1 * 2.0 + c2).length().max((c1 - c2 * 2.0 + p1).length());
    let n = ((3.0 * dd / (4.0 * tol.max(1e-6))).sqrt().ceil()).clamp(1.0, MAX_PIECES) as usize;
    for i in 1..=n {
        let t = i as f64 / n as f64;
        let u = 1.0 - t;
        out.push(p0 * (u * u * u) + c1 * (3.0 * u * u * t) + c2 * (3.0 * u * t * t) + p1 * (t * t * t));
    }
}

// --- SVG path data --------------------------------------------------------

mod svg_data {
    use super::{Path, PathError, Point, Segment, pt};

    struct Reader<'a> {
        bytes: &'a [u8],
        at: usize,
    }

    impl Reader<'_> {
        fn err(&self, message: &'static str) -> PathError {
            PathError { at: self.at, message }
        }

        fn skip_space(&mut self) {
            while self.at < self.bytes.len()
                && matches!(self.bytes[self.at], b' ' | b'\t' | b'\n' | b'\r' | 0x0c | b',')
            {
                self.at += 1;
            }
        }

        fn peek(&mut self) -> Option<u8> {
            self.skip_space();
            self.bytes.get(self.at).copied()
        }

        fn number_ahead(&mut self) -> bool {
            matches!(self.peek(), Some(b'0'..=b'9' | b'.' | b'-' | b'+'))
        }

        fn number(&mut self) -> Result<f64, PathError> {
            self.skip_space();
            let start = self.at;
            let b = self.bytes;
            let mut i = start;
            if i < b.len() && matches!(b[i], b'-' | b'+') {
                i += 1;
            }
            let digits_from = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if i < b.len() && b[i] == b'.' {
                i += 1;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if i == digits_from || (i == digits_from + 1 && b[digits_from] == b'.') {
                return Err(self.err("a number was expected"));
            }
            // An exponent, when digits follow the `e` (else it's not ours).
            if i < b.len() && matches!(b[i], b'e' | b'E') {
                let mut j = i + 1;
                if j < b.len() && matches!(b[j], b'-' | b'+') {
                    j += 1;
                }
                if j < b.len() && b[j].is_ascii_digit() {
                    while j < b.len() && b[j].is_ascii_digit() {
                        j += 1;
                    }
                    i = j;
                }
            }
            let text = std::str::from_utf8(&b[start..i]).map_err(|_| self.err("not text"))?;
            let v: f64 = text.parse().map_err(|_| self.err("not a number"))?;
            if !v.is_finite() {
                return Err(self.err("a number out of range"));
            }
            self.at = i;
            Ok(v)
        }

        /// An arc's flag: a single 0 or 1, which may run into what follows.
        fn flag(&mut self) -> Result<bool, PathError> {
            match self.peek() {
                Some(b'0') => {
                    self.at += 1;
                    Ok(false)
                }
                Some(b'1') => {
                    self.at += 1;
                    Ok(true)
                }
                _ => Err(self.err("an arc flag (0 or 1) was expected")),
            }
        }

        fn point(&mut self, relative: bool, from: Point) -> Result<Point, PathError> {
            let p = pt(self.number()?, self.number()?);
            Ok(if relative { from + p } else { p })
        }
    }

    pub fn parse(d: &str) -> Result<Path, PathError> {
        let mut r = Reader {
            bytes: d.as_bytes(),
            at: 0,
        };
        let mut path = Path::new();
        let mut at = Point::ZERO;
        let mut start = Point::ZERO;
        // The last control point, for the smooth commands to mirror.
        let mut last_cubic: Option<Point> = None;
        let mut last_quad: Option<Point> = None;
        let mut cmd = 0u8;
        while let Some(next) = r.peek() {
            if next.is_ascii_alphabetic() {
                cmd = next;
                r.at += 1;
            } else if cmd == 0 {
                return Err(r.err("path data must start with a move"));
            } else if matches!(cmd, b'Z' | b'z') {
                return Err(r.err("a command was expected after closing"));
            } else if cmd == b'M' {
                // Pairs after a move are lines.
                cmd = b'L';
            } else if cmd == b'm' {
                cmd = b'l';
            }
            if path.subpaths.is_empty() && !matches!(cmd, b'M' | b'm') {
                return Err(r.err("path data must start with a move"));
            }
            let rel = cmd.is_ascii_lowercase();
            let (mut cubic, mut quad) = (None, None);
            match cmd.to_ascii_uppercase() {
                b'M' => {
                    at = r.point(rel, at)?;
                    start = at;
                    path.move_to(at);
                }
                b'L' => {
                    at = r.point(rel, at)?;
                    path.line_to(at);
                }
                b'H' => {
                    let x = r.number()?;
                    at = pt(if rel { at.x + x } else { x }, at.y);
                    path.line_to(at);
                }
                b'V' => {
                    let y = r.number()?;
                    at = pt(at.x, if rel { at.y + y } else { y });
                    path.line_to(at);
                }
                b'C' => {
                    let c1 = r.point(rel, at)?;
                    let c2 = r.point(rel, at)?;
                    let p = r.point(rel, at)?;
                    path.cubic_to(c1, c2, p);
                    cubic = Some(c2);
                    at = p;
                }
                b'S' => {
                    let c1 = last_cubic.map_or(at, |c| at * 2.0 - c);
                    let c2 = r.point(rel, at)?;
                    let p = r.point(rel, at)?;
                    path.cubic_to(c1, c2, p);
                    cubic = Some(c2);
                    at = p;
                }
                b'Q' => {
                    let c = r.point(rel, at)?;
                    let p = r.point(rel, at)?;
                    path.quad_to(c, p);
                    quad = Some(c);
                    at = p;
                }
                b'T' => {
                    let c = last_quad.map_or(at, |c| at * 2.0 - c);
                    let p = r.point(rel, at)?;
                    path.quad_to(c, p);
                    quad = Some(c);
                    at = p;
                }
                b'A' => {
                    let (rx, ry) = (r.number()?, r.number()?);
                    let turn = r.number()?.to_radians();
                    let (large, sweep) = (r.flag()?, r.flag()?);
                    let p = r.point(rel, at)?;
                    arc(&mut path, at, rx, ry, turn, large, sweep, p);
                    at = p;
                }
                b'Z' => {
                    path.close();
                    at = start;
                }
                _ => return Err(r.err("not a path command")),
            }
            last_cubic = cubic;
            last_quad = quad;
            // A command letter may be followed by more of its numbers
            // (handled at the top of the loop), or by another letter.
            if !matches!(cmd, b'Z' | b'z')
                && !r.number_ahead()
                && let Some(c) = r.peek()
                && !c.is_ascii_alphabetic()
            {
                return Err(r.err("a number or a command was expected"));
            }
        }
        // A lone move draws nothing.
        path.subpaths.retain(|s| !s.segments.is_empty());
        Ok(path)
    }

    /// An SVG elliptical arc from `from` to `to`, as cubic curves (the
    /// conversion in the SVG specification's implementation notes).
    #[allow(clippy::too_many_arguments)]
    fn arc(path: &mut Path, from: Point, rx: f64, ry: f64, turn: f64, large: bool, sweep: bool, to: Point) {
        let (mut rx, mut ry) = (rx.abs(), ry.abs());
        if from.distance(to) < 1e-12 {
            return;
        }
        if rx < 1e-12 || ry < 1e-12 {
            path.line_to(to);
            return;
        }
        // Into the ellipse's own axes, with the chord's midpoint at 0.
        let half = (from - to) / 2.0;
        let p = half.rotated(-turn);
        // Radii too small to span the chord are scaled up until they do.
        let lambda = (p.x / rx).powi(2) + (p.y / ry).powi(2);
        if lambda > 1.0 {
            rx *= lambda.sqrt();
            ry *= lambda.sqrt();
        }
        let num = (rx * ry).powi(2) - (rx * p.y).powi(2) - (ry * p.x).powi(2);
        let den = (rx * p.y).powi(2) + (ry * p.x).powi(2);
        let mut k = (num.max(0.0) / den).sqrt();
        if large == sweep {
            k = -k;
        }
        let c = pt(k * rx * p.y / ry, -k * ry * p.x / rx);
        let center = c.rotated(turn) + from.midpoint(to);
        let a0 = pt((p.x - c.x) / rx, (p.y - c.y) / ry).angle();
        let a1 = pt((-p.x - c.x) / rx, (-p.y - c.y) / ry).angle();
        let mut sweep_angle = a1 - a0;
        if sweep && sweep_angle < 0.0 {
            sweep_angle += std::f64::consts::TAU;
        } else if !sweep && sweep_angle > 0.0 {
            sweep_angle -= std::f64::consts::TAU;
        }
        // No piece wider than a quarter turn.
        let pieces = (sweep_angle.abs() / std::f64::consts::FRAC_PI_2 - 1e-9).ceil().max(1.0) as usize;
        let step = sweep_angle / pieces as f64;
        let handle = 4.0 / 3.0 * (step / 4.0).tan();
        let on = |a: f64| pt(rx * a.cos(), ry * a.sin());
        let along = |a: f64| pt(-rx * a.sin(), ry * a.cos());
        let place = |q: Point| q.rotated(turn) + center;
        for i in 0..pieces {
            let (b0, b1) = (a0 + step * i as f64, a0 + step * (i + 1) as f64);
            let end = if i + 1 == pieces { to } else { place(on(b1)) };
            path.subpaths.last_mut().unwrap().segments.push(Segment::Cubic(
                place(on(b0) + along(b0) * handle),
                place(on(b1) - along(b1) * handle),
                end,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A closed subpath from `start` through `segments`.
    fn closed(start: Point, segments: Vec<Segment>) -> Subpath {
        Subpath {
            start,
            segments,
            closed: true,
        }
    }

    #[test]
    fn an_outline_that_goes_out_and_back_is_the_line_it_goes_along() {
        use Segment::{Cubic, Line, Quad};
        let ends = |s: &Subpath| {
            let (a, b) = (s.start, s.end());
            if (a.x, a.y) <= (b.x, b.y) { (a, b) } else { (b, a) }
        };
        // (A closed outline's points don't repeat its first at the end.)
        let long = |s: &Subpath| {
            let points = s.flatten(0.001);
            let closing = if s.closed {
                points[points.len() - 1].distance(points[0])
            } else {
                0.0
            };
            crate::geom::polyline::length(&points) + closing
        };
        // An L, drawn from its foot to its top and back (the last line
        // back is the closing one).
        let l = closed(
            pt(0.0, 0.0),
            vec![Line(pt(10.0, 0.0)), Line(pt(10.0, 5.0)), Line(pt(10.0, 0.0))],
        );
        let line = l.retraced(0.005).unwrap();
        assert!(!line.closed);
        assert_eq!(ends(&line), (pt(0.0, 0.0), pt(10.0, 5.0)));
        assert!((long(&line) - 15.0).abs() < 1e-9);
        // The same begun at its corner: it's found whichever point the
        // outline starts from.
        let from_the_corner = closed(
            pt(10.0, 0.0),
            vec![
                Line(pt(10.0, 5.0)),
                Line(pt(10.0, 0.0)),
                Line(pt(0.0, 0.0)),
                Line(pt(10.0, 0.0)),
            ],
        );
        let line = from_the_corner.retraced(0.005).unwrap();
        assert_eq!(ends(&line), (pt(0.0, 0.0), pt(10.0, 5.0)));
        assert_eq!(line.segments.len(), 2);
        // Curves, back along the same curves.
        let bow = closed(
            pt(0.0, 0.0),
            vec![Quad(pt(5.0, 6.0), pt(10.0, 0.0)), Quad(pt(5.0, 6.0), pt(0.0, 0.0))],
        );
        let line = bow.retraced(0.005).unwrap();
        assert_eq!(line.segments.len(), 1);
        assert_eq!(ends(&line), (pt(0.0, 0.0), pt(10.0, 0.0)));
        let ess = closed(
            pt(0.0, 0.0),
            vec![
                Cubic(pt(4.0, 6.0), pt(6.0, -6.0), pt(10.0, 0.0)),
                Line(pt(14.0, 0.0)),
                Line(pt(10.0, 0.0)),
                Cubic(pt(6.0, -6.0), pt(4.0, 6.0), pt(0.0, 0.0)),
            ],
        );
        let line = ess.retraced(0.005).unwrap();
        assert_eq!(ends(&line), (pt(0.0, 0.0), pt(14.0, 0.0)));
        assert!((long(&line) * 2.0 - long(&ess)).abs() < 0.01);
    }

    #[test]
    fn an_outline_with_something_in_it_is_no_line() {
        use Segment::{Cubic, Line, Quad};
        let rect = Path::rect(Rect::new(pt(0.0, 0.0), pt(10.0, 5.0)));
        assert_eq!(rect.subpaths[0].retraced(0.005), None);
        assert_eq!(Path::circle(pt(0.0, 0.0), 4.0).subpaths[0].retraced(0.005), None);
        let triangle = closed(pt(0.0, 0.0), vec![Line(pt(10.0, 0.0)), Line(pt(5.0, 8.0))]);
        assert_eq!(triangle.retraced(0.005), None);
        // Out by a curve and back by a straight line, or by another curve.
        let half_moon = closed(
            pt(0.0, 0.0),
            vec![Quad(pt(5.0, 6.0), pt(10.0, 0.0)), Line(pt(0.0, 0.0))],
        );
        assert_eq!(half_moon.retraced(0.005), None);
        let leaf = closed(
            pt(0.0, 0.0),
            vec![
                Cubic(pt(3.0, 4.0), pt(7.0, 4.0), pt(10.0, 0.0)),
                Cubic(pt(7.0, -4.0), pt(3.0, -4.0), pt(0.0, 0.0)),
            ],
        );
        assert_eq!(leaf.retraced(0.005), None);
        // A line that's open already, and a dot.
        assert_eq!(Path::line(pt(0.0, 0.0), pt(5.0, 0.0)).subpaths[0].retraced(0.005), None);
        let dot = closed(pt(1.0, 1.0), vec![Line(pt(1.0, 1.0)), Line(pt(1.0, 1.0))]);
        assert_eq!(dot.retraced(0.005), None);
        // A path's lines are told from its shapes one by one.
        let mut both = rect.clone();
        both.subpaths
            .push(closed(pt(20.0, 0.0), vec![Line(pt(20.0, 9.0)), Line(pt(20.0, 0.0))]));
        let (read, lines) = both.single_lines(0.005);
        assert_eq!(lines, 1);
        assert_eq!(read.subpaths[0], rect.subpaths[0]);
        assert!(!read.subpaths[1].closed && read.subpaths[1].segments.len() == 1);
    }

    #[test]
    fn a_circle_flattens_close_to_round() {
        let c = Path::circle(pt(0.0, 0.0), 10.0);
        let flat = c.flatten(0.01);
        assert_eq!(flat.len(), 1);
        assert!(flat[0].closed);
        for p in &flat[0].points {
            assert!((p.length() - 10.0).abs() < 0.02, "{p:?}");
        }
        // Not repeated at the end.
        assert!(flat[0].points[0].distance(*flat[0].points.last().unwrap()) > 0.1);
    }

    #[test]
    fn path_data_round_trips() {
        let mut p = Path::new();
        p.move_to(pt(0.0, 0.0))
            .line_to(pt(10.0, 0.5))
            .quad_to(pt(12.0, 3.0), pt(10.0, 6.0))
            .close();
        p.move_to(pt(1.0, 1.0))
            .cubic_to(pt(2.0, 2.0), pt(3.0, 2.0), pt(4.0, 1.0));
        let text = p.to_svg(3);
        assert_eq!(text, "M 0 0 L 10 0.5 Q 12 3 10 6 Z M 1 1 C 2 2 3 2 4 1");
        assert_eq!(Path::from_svg(&text).unwrap(), p);
    }

    #[test]
    fn reads_the_terse_forms() {
        // Relative commands, implied lines after a move, numbers run together.
        let p = Path::from_svg("m1,1 2,0 0,2h-2z M10-5.5.5.5 V3 H0").unwrap();
        assert_eq!(p.subpaths.len(), 2);
        assert_eq!(
            p.subpaths[0].flatten(0.1),
            vec![pt(1.0, 1.0), pt(3.0, 1.0), pt(3.0, 3.0), pt(1.0, 3.0)]
        );
        assert!(p.subpaths[0].closed);
        assert_eq!(
            p.subpaths[1].flatten(0.1),
            vec![pt(10.0, -5.5), pt(0.5, 0.5), pt(0.5, 3.0), pt(0.0, 3.0)]
        );
    }

    #[test]
    fn smooth_curves_mirror_the_last_handle() {
        let p = Path::from_svg("M0 0 C0 5 5 5 5 0 S10 -5 10 0").unwrap();
        assert_eq!(
            p.subpaths[0].segments[1],
            Segment::Cubic(pt(5.0, -5.0), pt(10.0, -5.0), pt(10.0, 0.0))
        );
    }

    #[test]
    fn an_arc_stays_on_its_circle() {
        // A half circle of radius 5 about (5, 0).
        let p = Path::from_svg("M0 0 A5 5 0 0 1 10 0").unwrap();
        let pts = p.subpaths[0].flatten(0.001);
        assert_eq!(*pts.last().unwrap(), pt(10.0, 0.0));
        for q in &pts {
            assert!((q.distance(pt(5.0, 0.0)) - 5.0).abs() < 0.01, "{q:?}");
        }
        // Sweep 1 goes clockwise on screen: over the top, where y is negative.
        assert!(pts[pts.len() / 2].y < -4.9);
        // Flags may run into the numbers after them.
        assert!(Path::from_svg("M0 0a5 5 0 0110 0").is_ok());
    }

    #[test]
    fn bad_data_is_refused() {
        assert!(Path::from_svg("L 1 1").is_err());
        assert!(Path::from_svg("M 1").is_err());
        assert!(Path::from_svg("M 0 0 X 1 1").is_err());
        assert!(Path::from_svg("").unwrap().is_empty());
    }

    #[test]
    fn reversing_keeps_the_shape() {
        let mut p = Path::new();
        p.move_to(pt(0.0, 0.0))
            .cubic_to(pt(1.0, 4.0), pt(5.0, 4.0), pt(6.0, 0.0))
            .line_to(pt(9.0, 0.0));
        let s = &p.subpaths[0];
        let mut back = s.reversed().flatten(0.001);
        back.reverse();
        let fwd = s.flatten(0.001);
        assert_eq!(fwd.len(), back.len());
        for (a, b) in fwd.iter().zip(&back) {
            assert!(a.distance(*b) < 1e-9);
        }
    }

    #[test]
    fn kept_as_path_data_in_a_file() {
        let p = Path::rect(Rect::new(pt(0.0, 0.0), pt(2.0, 1.0)));
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(json, "\"M 0 0 L 2 0 L 2 1 L 0 1 Z\"");
        assert_eq!(serde_json::from_str::<Path>(&json).unwrap(), p);
    }

    /// The length of a subpath, all the way round where it's closed.
    fn long(s: &Subpath) -> f64 {
        let points = s.flatten(0.001);
        let closing = if s.closed {
            points[points.len() - 1].distance(points[0])
        } else {
            0.0
        };
        crate::geom::polyline::length(&points) + closing
    }

    #[test]
    fn a_place_on_a_path_is_found_and_a_point_put_there() {
        let ring = Path::circle(pt(0.0, 0.0), 10.0).subpaths.remove(0);
        // The place nearest a point outside it: on the ring, on the way
        // to its middle.
        let (place, at, far) = ring.nearest(pt(12.0, 9.0)).unwrap();
        assert!(
            (far - 5.0).abs() < 0.01 && at.distance(pt(8.0, 6.0)) < 0.01,
            "{at:?} {far}"
        );
        assert!(ring.point_at(place).unwrap().distance(at) < 1e-9);
        assert!(ring.point_at(Place { segment: 9, t: 0.5 }).is_none());
        // A point more there: the same line, a segment more.
        let more = ring.inserted(place);
        assert_eq!(more.segments.len(), ring.segments.len() + 1);
        assert!(more.segments.iter().any(|s| s.end().distance(at) < 1e-9));
        assert!((long(&more) - long(&ring)).abs() < 1e-6);
        let (one, other) = (more.flatten(0.001), ring.flatten(0.001));
        assert!(one.iter().all(|q| (q.length() - 10.0).abs() < 0.01) && one.len() + 3 > other.len());
        // At a point it has already, nothing more.
        assert_eq!(ring.inserted(Place { segment: 1, t: 0.0 }), ring);
        // A square's last side is the line back to its start.
        let square = Path::rect(Rect::new(pt(0.0, 0.0), pt(10.0, 10.0))).subpaths.remove(0);
        let (place, at, _) = square.nearest(pt(-3.0, 4.0)).unwrap();
        assert_eq!((place.segment, at.distance(pt(0.0, 4.0)) < 1e-6), (3, true));
        assert_eq!(square.inserted(place).segments.len(), 5);
    }

    #[test]
    fn a_path_is_cut_in_two_or_opened() {
        let line = Subpath::polyline(&[pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0)], false).unwrap();
        let halves = line.split_at(Place { segment: 1, t: 0.3 });
        assert_eq!(halves.len(), 2);
        assert_eq!((halves[0].start, halves[0].end()), (pt(0.0, 0.0), pt(10.0, 3.0)));
        assert_eq!((halves[1].start, halves[1].end()), (pt(10.0, 3.0), pt(10.0, 10.0)));
        assert!((long(&halves[0]) + long(&halves[1]) - 20.0).abs() < 1e-9);
        // At a point of it: in two there, with no stump.
        let at_corner = line.split_at(Place { segment: 1, t: 0.0 });
        assert_eq!((at_corner[0].segments.len(), at_corner[1].segments.len()), (1, 1));
        // At an end of it: as it was.
        assert_eq!(line.split_at(Place { segment: 0, t: 0.0 }), std::slice::from_ref(&line));
        // A ring is opened: one line, from the cut round to the cut.
        let ring = Path::circle(pt(0.0, 0.0), 10.0).subpaths.remove(0);
        let opened = ring.split_at(Place { segment: 2, t: 0.5 });
        assert_eq!(opened.len(), 1);
        assert!(!opened[0].closed && opened[0].segments.len() == 5);
        assert!(opened[0].start.distance(opened[0].end()) < 1e-9);
        assert!((long(&opened[0]) - long(&ring)).abs() < 0.01);
    }

    #[test]
    fn a_stretch_dragged_bends_into_a_curve() {
        let square = Path::rect(Rect::new(pt(-10.0, -10.0), pt(10.0, 10.0)))
            .subpaths
            .remove(0);
        // Its top, dragged up by its middle: the corners stay, and the
        // middle is where it was dragged to.
        let bent = square.bent(Place { segment: 0, t: 0.5 }, pt(0.0, -16.0));
        assert!(matches!(bent.segments[0], Segment::Cubic(..)));
        assert_eq!(
            (bent.start, bent.segments[0].end()),
            (square.start, square.segments[0].end())
        );
        assert_eq!(bent.segments[1..], square.segments[1..]);
        assert!(
            bent.point_at(Place { segment: 0, t: 0.5 })
                .unwrap()
                .distance(pt(0.0, -16.0))
                < 1e-9
        );
        // Off its middle, it goes through there all the same, and a
        // curve dragged is dragged from the curve it was.
        let again = bent.bent(Place { segment: 0, t: 0.25 }, pt(-6.0, -12.0));
        assert!(
            again
                .point_at(Place { segment: 0, t: 0.25 })
                .unwrap()
                .distance(pt(-6.0, -12.0))
                < 1e-9
        );
        // The line back to its start bends like any other.
        let closing = square.bent(Place { segment: 3, t: 0.5 }, pt(-14.0, 0.0));
        assert_eq!(closing.segments.len(), 4);
        assert!(closing.closed && closing.end() == closing.start);
        // By an end of the stretch, nothing.
        assert_eq!(square.bent(Place { segment: 0, t: 0.0 }, pt(0.0, -16.0)), square);
    }

    #[test]
    fn a_line_goes_smoothly_through_its_anchors_but_for_the_corners() {
        let smooth = |x: f64, y: f64| Anchor {
            at: pt(x, y),
            corner: false,
        };
        let corner = |x: f64, y: f64| Anchor {
            at: pt(x, y),
            corner: true,
        };
        // Four points round a square, all smooth: a round, near enough.
        let round = [
            smooth(10.0, 0.0),
            smooth(0.0, 10.0),
            smooth(-10.0, 0.0),
            smooth(0.0, -10.0),
        ];
        let ring = Subpath::through(&round, true).unwrap();
        assert!(ring.closed && ring.segments.len() == 4);
        let points = ring.flatten(0.01);
        assert!(
            points.iter().all(|q| (q.length() - 10.0).abs() < 0.75),
            "{:?}",
            points.iter().map(|q| q.length()).fold(0.0, f64::max)
        );
        // It goes through each as it's asked to: read back, they're the
        // same anchors.
        assert_eq!(ring.anchors(), round);
        // With corners, a square; and with one, a drop.
        let square: Vec<Anchor> = round.iter().map(|a| corner(a.at.x, a.at.y)).collect();
        let sharp = Subpath::through(&square, true).unwrap();
        assert!(sharp.segments.iter().all(|s| matches!(s, Segment::Line(_))));
        assert_eq!(sharp.anchors(), square);
        let mut drop = round;
        drop[3].corner = true;
        let pointed = Subpath::through(&drop, true).unwrap();
        assert_eq!(pointed.anchors(), drop);
        // An open line: free at its ends, smooth between.
        let open = Subpath::through(&[smooth(0.0, 0.0), smooth(10.0, 5.0), smooth(20.0, 0.0)], false).unwrap();
        assert!(!open.closed && open.segments.len() == 2);
        assert_eq!(
            open.anchors().iter().map(|a| a.corner).collect::<Vec<_>>(),
            [false, false, false]
        );
        assert!(open.flatten(0.01).iter().all(|q| q.y > -0.01 && q.y < 5.6));
        // Two points are a straight line; one is nothing.
        let two = Subpath::through(&[smooth(0.0, 0.0), smooth(10.0, 0.0)], false).unwrap();
        assert_eq!(two.segments, [Segment::Line(pt(10.0, 0.0))]);
        assert!(Subpath::through(&[smooth(0.0, 0.0)], false).is_none());
        assert!(Subpath::through(&[smooth(0.0, 0.0), smooth(10.0, 0.0)], true).is_none());
    }
}
