//! Corners taken off a path: rounded, rounded the other way, or cut
//! straight across.
//!
//! A corner is a point where the path turns sharply. Taking it off cuts
//! the path back either side of it and joins the two cuts: with an arc
//! that runs smoothly into both, with an arc that bites into the corner,
//! or with a straight line.

use super::path::{Path, Segment, Subpath};
use super::point::Point;

/// How a corner is taken off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Corner {
    /// An arc that runs smoothly into the lines either side.
    #[default]
    Round,
    /// An arc about the corner itself: a bite out of it.
    Inverted,
    /// A straight line across.
    Chamfer,
}

/// A point where the path turns by less than this, radians, runs
/// smoothly through and has no corner to take off.
const SHARP: f64 = 0.02;
/// How many chords a segment is measured by.
pub(super) const CHORDS: usize = 48;
/// A corner cut back less than this, mm, is left as it is.
const LEAST: f64 = 1e-6;
/// How far off a line a curve's handle may point and still be along
/// it: the sine of the angle between them.
const ALONG: f64 = 1e-4;
/// The share of a line that stays whatever the radius, where corners
/// are rounded by hand: a sliver, for a corner rounded all the way to
/// be known for one still (see [`Path::rounded_to`]).
const SLIVER: f64 = 0.002;

/// How far along each of a segment's chords ends, by its length.
pub(super) fn measured(segment: &Segment, from: Point) -> [f64; CHORDS + 1] {
    let mut along = [0.0; CHORDS + 1];
    let mut at = from;
    for k in 1..=CHORDS {
        let p = segment.at(from, k as f64 / CHORDS as f64);
        along[k] = along[k - 1] + at.distance(p);
        at = p;
    }
    along
}

/// How far along a segment (0 to 1) it is `d` long, from its start.
pub(super) fn reaching(along: &[f64; CHORDS + 1], d: f64) -> f64 {
    let k = along.partition_point(|&l| l < d).clamp(1, CHORDS);
    let (l0, l1) = (along[k - 1], along[k]);
    let within = if l1 > l0 {
        ((d - l0) / (l1 - l0)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (k as f64 - 1.0 + within) / CHORDS as f64
}

/// Which way a segment heads at `t` of the way along it.
pub(super) fn heading(segment: &Segment, from: Point, t: f64) -> Point {
    let way = match *segment {
        Segment::Line(p) => p - from,
        Segment::Quad(c, p) => (c - from).lerp(p - c, t),
        Segment::Cubic(c1, c2, p) => (c1 - from).lerp(c2 - c1, t).lerp((c2 - c1).lerp(p - c2, t), t),
    };
    if way.length() > 1e-9 {
        return way.normalized();
    }
    // (A control point on the end it leaves from: by the points a
    // little either side.)
    let (a, b) = ((t - 1e-3).max(0.0), (t + 1e-3).min(1.0));
    (segment.at(from, b) - segment.at(from, a)).normalized()
}

/// The angle between two headings, radians: none between two the same,
/// half a turn between opposite ones.
fn turn(u: Point, v: Point) -> f64 {
    u.cross(v).abs().atan2(u.dot(v))
}

impl Subpath {
    /// Which of the subpath's points are corners: counted from 0 at its
    /// start, each the point its segment of that number starts from. An
    /// open one's two ends aren't.
    pub fn corners(&self) -> Vec<usize> {
        let segments = self.round();
        let n = segments.len();
        (0..n)
            .filter(|&i| self.closed || i > 0)
            .filter(|&i| {
                let before = (i + n - 1) % n;
                let u = heading(&segments[before], self.from(&segments, before), 1.0);
                let v = heading(&segments[i], self.from(&segments, i), 0.0);
                turn(u, v) > SHARP
            })
            .collect()
    }

    /// The largest radius, mm, any of the subpath's corners can be
    /// taken off by (see [`Subpath::cornered`]): past it, a larger one
    /// changes nothing more. None, with no corner.
    pub fn corner_reach(&self, kind: Corner) -> Option<f64> {
        let segments = self.round();
        let n = segments.len();
        let corners = self.corners();
        if corners.is_empty() || n < 2 {
            return None;
        }
        let long: Vec<f64> = (0..n)
            .map(|i| measured(&segments[i], self.from(&segments, i))[CHORDS])
            .collect();
        // The most each end of a segment can be cut back: half of it,
        // where its other end is a corner too.
        let spare = |i: usize, at_start: bool| {
            let other = if at_start { (i + 1) % n } else { i };
            let shared = corners.contains(&other) && (self.closed || other != 0);
            long[i] * if shared { 0.5 } else { 1.0 }
        };
        (corners.iter())
            .map(|&i| {
                let before = (i + n - 1) % n;
                let back = spare(before, false).min(spare(i, true));
                match kind {
                    Corner::Inverted => back,
                    Corner::Round | Corner::Chamfer => {
                        let u = heading(&segments[before], self.from(&segments, before), 1.0);
                        let v = heading(&segments[i], self.from(&segments, i), 0.0);
                        back / (turn(u, v) / 2.0).tan().max(1e-9)
                    }
                }
            })
            .filter(|reach| reach.is_finite() && *reach > LEAST)
            .max_by(f64::total_cmp)
    }

    /// The subpath with its corners taken off (see [`Corner`]): each
    /// rounded to `radius`, mm, or as near it as the lines either side
    /// have the length for (two corners at the ends of one line share
    /// it half each). `only`: the corners to take off, as
    /// [`Subpath::corners`] numbers them; empty, all of them.
    pub fn cornered(&self, radius: f64, kind: Corner, only: &[usize]) -> Subpath {
        self.cornered_keeping(radius, kind, only, 0.0)
    }

    /// [`Subpath::cornered`], with a share of each line kept whatever
    /// the radius (`keep`, of what could be cut back): none, and a
    /// line between two corners rounded all the way is gone.
    fn cornered_keeping(&self, radius: f64, kind: Corner, only: &[usize], keep: f64) -> Subpath {
        let segments = self.round();
        let n = segments.len();
        let corners: Vec<usize> = (self.corners().into_iter())
            .filter(|i| only.is_empty() || only.contains(i))
            .collect();
        if corners.is_empty() || radius.is_nan() || radius <= 0.0 || n < 2 {
            return self.clone();
        }
        let along: Vec<[f64; CHORDS + 1]> = (0..n)
            .map(|i| measured(&segments[i], self.from(&segments, i)))
            .collect();
        let long = |i: usize| along[i][CHORDS];
        // The most each end of a segment can be cut back.
        let spare = |i: usize, at_start: bool| {
            let other = if at_start { (i + 1) % n } else { i };
            let shared = corners.contains(&other) && (self.closed || (other != 0 && other != n));
            long(i) * if shared { 0.5 } else { 1.0 } * (1.0 - keep)
        };
        // How much of each segment stays: from where to where along it.
        let mut stays: Vec<(f64, f64)> = vec![(0.0, 1.0); n];
        let mut cut: Vec<usize> = Vec::new();
        for &i in &corners {
            let before = (i + n - 1) % n;
            let u = heading(&segments[before], self.from(&segments, before), 1.0);
            let v = heading(&segments[i], self.from(&segments, i), 0.0);
            let wanted = match kind {
                Corner::Inverted => radius,
                Corner::Round | Corner::Chamfer => radius * (turn(u, v) / 2.0).tan(),
            };
            let back = wanted.min(spare(before, false)).min(spare(i, true));
            if back < LEAST {
                continue;
            }
            stays[before].1 = reaching(&along[before], long(before) - back);
            stays[i].0 = reaching(&along[i], back);
            cut.push(i);
        }
        if cut.is_empty() {
            return self.clone();
        }
        // Across corner `i`: from where the segment before it was cut
        // to where its own was.
        let across = |i: usize, a: Point, b: Point| -> Segment {
            let before = (i + n - 1) % n;
            let u = heading(&segments[before], self.from(&segments, before), stays[before].1);
            let v = heading(&segments[i], self.from(&segments, i), stays[i].0);
            let chord = a.distance(b);
            match kind {
                Corner::Chamfer => Segment::Line(b),
                Corner::Round => {
                    let swept = turn(u, v);
                    let radius = chord / (2.0 * (swept / 2.0).sin()).max(1e-9);
                    let handle = 4.0 / 3.0 * (swept / 4.0).tan() * radius;
                    Segment::Cubic(a + u * handle, b - v * handle, b)
                }
                Corner::Inverted => {
                    let corner = self.from(&segments, i);
                    let (ra, rb) = (a - corner, b - corner);
                    let swept = turn(ra, rb);
                    let radius = (ra.length() + rb.length()) / 2.0;
                    let handle = 4.0 / 3.0 * (swept / 4.0).tan() * radius;
                    // Round the corner, each end heading for the other.
                    let towards = |r: Point| {
                        let side = r.perp().normalized();
                        if side.dot(b - a) >= 0.0 { side } else { -side }
                    };
                    Segment::Cubic(a + towards(ra) * handle, b - towards(rb) * handle, b)
                }
            }
        };
        let mut start = self.start;
        let mut out: Vec<Segment> = Vec::with_capacity(n + cut.len());
        let mut at = self.start;
        for i in 0..n {
            let from = self.from(&segments, i);
            let (t0, t1) = stays[i];
            let begins = if t0 <= 0.0 { from } else { segments[i].at(from, t0) };
            if cut.contains(&i) {
                if i == 0 {
                    // (A closed one's first corner is joined last.)
                    start = begins;
                } else {
                    out.push(across(i, at, begins));
                }
            }
            at = begins;
            if t1 - t0 > 1e-9 {
                let (_, part) = segments[i].between(from, t0, t1);
                out.push(part);
                at = part.end();
            }
        }
        if cut.contains(&0) {
            out.push(across(0, at, start));
        }
        Subpath {
            start,
            segments: out,
            closed: self.closed,
        }
    }
}

/// A corner of a path, as it's shown to be rounded by hand: a sharp
/// one, or one that's rounded already, a curve between two straight
/// lines that runs smoothly into both.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CornerAt {
    /// Where the corner is: the point itself, or, of a rounded one,
    /// where its two lines would meet.
    pub at: Point,
    /// The way into it from there, between its two lines (of length 1).
    pub inward: Point,
    /// Half the angle between its two lines, radians.
    pub half: f64,
    /// The radius it's rounded by, mm: none, of a sharp one.
    pub radius: f64,
}

impl Subpath {
    /// The subpath's corners, sharp and rounded (see [`CornerAt`]).
    pub fn corners_at(&self) -> Vec<CornerAt> {
        let segments = self.round();
        let n = segments.len();
        let sharp = self.corners().into_iter().map(|i| {
            let before = (i + n - 1) % n;
            let u = heading(&segments[before], self.from(&segments, before), 1.0);
            let v = heading(&segments[i], self.from(&segments, i), 0.0);
            CornerAt {
                at: self.from(&segments, i),
                inward: (v - u).normalized(),
                half: (std::f64::consts::PI - turn(u, v)) / 2.0,
                radius: 0.0,
            }
        });
        sharp
            .chain(self.rounds(&segments).into_iter().map(|(_, corner)| corner))
            .collect()
    }

    /// The rounded corners among `segments` (the subpath's, all the way
    /// round): each with which segment is its curve. A curve is one
    /// where the segments either side of it are straight lines that
    /// would meet past it, and it leaves the one and reaches the other
    /// along them, its handles no further than where they'd meet.
    fn rounds(&self, segments: &[Segment]) -> Vec<(usize, CornerAt)> {
        let n = segments.len();
        let mut found = Vec::new();
        for i in 0..n {
            let Segment::Cubic(c1, c2, b) = segments[i] else {
                continue;
            };
            if n < 3 || (!self.closed && (i == 0 || i + 1 == n)) {
                continue;
            }
            let (before, after) = ((i + n - 1) % n, (i + 1) % n);
            let (Segment::Line(_), Segment::Line(_)) = (segments[before], segments[after]) else {
                continue;
            };
            let a = self.from(segments, i);
            let u = heading(&segments[before], self.from(segments, before), 1.0);
            let v = heading(&segments[after], b, 0.0);
            let turned = turn(u, v);
            if !(SHARP..std::f64::consts::PI - SHARP).contains(&turned) {
                continue;
            }
            // Where the two lines would meet: so far on from the one's
            // end, and so far back from the other's start.
            let across = u.cross(v);
            let (on, back) = ((b - a).cross(v) / across, u.cross(b - a) / across);
            let along = |handle: Point, way: Point, most: f64| {
                let long = handle.length();
                long > LEAST
                    && long <= most * (1.0 + 1e-6)
                    && handle.cross(way).abs() <= ALONG * long
                    && handle.dot(way) > 0.0
            };
            if !(on > LEAST && back > LEAST && along(c1 - a, u, on) && along(b - c2, v, back)) {
                continue;
            }
            let half = (std::f64::consts::PI - turned) / 2.0;
            found.push((
                i,
                CornerAt {
                    at: a + u * on,
                    inward: (v - u).normalized(),
                    half,
                    radius: (on * back).sqrt() * half.tan(),
                },
            ));
        }
        found
    }

    /// The subpath with its rounded corners sharp again: each curve
    /// between two straight lines that runs smoothly into both taken
    /// out, and the lines met where they cross.
    pub fn sharpened(&self) -> Subpath {
        let segments = self.round();
        let rounds = self.rounds(&segments);
        if rounds.is_empty() {
            return self.clone();
        }
        let mut start = self.start;
        let mut out: Vec<Segment> = Vec::with_capacity(segments.len());
        // (A closed one that starts with a curve: the line before the
        // curve is its last.)
        let mut last_to: Option<Point> = None;
        for (i, segment) in segments.iter().enumerate() {
            match rounds.iter().find(|(curve, _)| *curve == i) {
                Some((_, corner)) if i == 0 => {
                    start = corner.at;
                    last_to = Some(corner.at);
                }
                Some((_, corner)) => {
                    if let Some(Segment::Line(end)) = out.last_mut() {
                        *end = corner.at;
                    }
                    // (A closed one that ends with a curve: the line
                    // after the curve is its first, from the start.)
                    if i + 1 == segments.len() {
                        start = corner.at;
                    }
                }
                None => out.push(*segment),
            }
        }
        if let (Some(at), Some(Segment::Line(end))) = (last_to, out.last_mut()) {
            *end = at;
        }
        Subpath {
            start,
            segments: out,
            closed: self.closed,
        }
    }
}

impl Path {
    /// The corners of all its lines, sharp and rounded (see
    /// [`CornerAt`]).
    pub fn corners_at(&self) -> Vec<CornerAt> {
        self.subpaths.iter().flat_map(Subpath::corners_at).collect()
    }

    /// The path with its rounded corners sharp again (see
    /// [`Subpath::sharpened`]).
    pub fn sharpened(&self) -> Path {
        Path {
            subpaths: self.subpaths.iter().map(Subpath::sharpened).collect(),
        }
    }

    /// The path with every corner of it round by `radius`, mm, the
    /// ones rounded already too, more or less than they were: none,
    /// and they're sharp again. Each as near the radius as the lines
    /// either side have the length for, a sliver of each line staying,
    /// so that what's rounded all the way is still known for a corner.
    pub fn rounded_to(&self, radius: f64) -> Path {
        let sharp = self.sharpened();
        if radius.is_nan() || radius <= 0.0 {
            return sharp;
        }
        Path {
            subpaths: (sharp.subpaths.iter())
                .map(|s| s.cornered_keeping(radius, Corner::Round, &[], SLIVER))
                .collect(),
        }
    }

    /// The path with every corner of every one of its lines taken off
    /// (see [`Subpath::cornered`]).
    pub fn cornered(&self, radius: f64, kind: Corner) -> Path {
        Path {
            subpaths: self.subpaths.iter().map(|s| s.cornered(radius, kind, &[])).collect(),
        }
    }

    /// The largest radius, mm, any corner of any of its lines can be
    /// taken off by (see [`Subpath::corner_reach`]). None, with no
    /// corner.
    pub fn corner_reach(&self, kind: Corner) -> Option<f64> {
        (self.subpaths.iter())
            .filter_map(|subpath| subpath.corner_reach(kind))
            .max_by(f64::total_cmp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Area, FillRule, Rect, pt};

    fn square() -> Path {
        Path::rect(Rect::new(pt(0.0, 0.0), pt(20.0, 20.0)))
    }

    fn area(path: &Path) -> f64 {
        Area::from_path(path, FillRule::NonZero, 0.005).area()
    }

    #[test]
    fn how_far_corners_can_be_taken_off_is_by_the_lines_either_side() {
        // A rectangle's corners share its sides half each: the short
        // side's half is as far as any goes, whichever the kind.
        let rect = Path::rect(Rect::new(pt(0.0, 0.0), pt(40.0, 20.0)));
        for kind in [Corner::Round, Corner::Inverted, Corner::Chamfer] {
            let reach = rect.corner_reach(kind).expect("corners");
            assert!((reach - 10.0).abs() < 1e-6, "{kind:?} {reach}");
            // (Past it, nothing more is taken off.)
            assert_eq!(rect.cornered(reach, kind), rect.cornered(reach * 3.0, kind));
            assert_ne!(rect.cornered(reach, kind), rect.cornered(reach * 0.9, kind));
        }
        // An open bend has one corner, with each line whole to itself;
        // a slighter turn is rounded further for as much cut back.
        let bend = Subpath {
            start: pt(0.0, 0.0),
            segments: vec![Segment::Line(pt(10.0, 0.0)), Segment::Line(pt(10.0, 30.0))],
            closed: false,
        };
        assert!((bend.corner_reach(Corner::Round).unwrap() - 10.0).abs() < 1e-6);
        let slight = Subpath {
            start: pt(0.0, 0.0),
            segments: vec![Segment::Line(pt(10.0, 0.0)), Segment::Line(pt(20.0, 10.0))],
            closed: false,
        };
        assert!(slight.corner_reach(Corner::Round).unwrap() > 20.0);
        assert!((slight.corner_reach(Corner::Inverted).unwrap() - 10.0).abs() < 1e-6);
        // What has no corner has none to take off.
        let line = Subpath {
            start: pt(0.0, 0.0),
            segments: vec![Segment::Line(pt(10.0, 0.0))],
            closed: false,
        };
        assert_eq!(line.corner_reach(Corner::Round), None);
        assert_eq!(
            Path::ellipse(pt(10.0, 10.0), 10.0, 6.0).corner_reach(Corner::Round),
            None
        );
    }

    #[test]
    fn a_squares_corners_are_rounded_bitten_or_cut() {
        let square = square();
        assert_eq!(square.subpaths[0].corners(), vec![0, 1, 2, 3]);
        let r = 4.0;
        // What each corner loses: the square about it less a quarter
        // disc, the quarter disc itself, or half the square.
        let lost = |kind: Corner| (400.0 - area(&square.cornered(r, kind))) / 4.0;
        let quarter = std::f64::consts::PI * r * r / 4.0;
        assert!(
            (lost(Corner::Round) - (r * r - quarter)).abs() < 0.02,
            "{}",
            lost(Corner::Round)
        );
        assert!(
            (lost(Corner::Inverted) - quarter).abs() < 0.02,
            "{}",
            lost(Corner::Inverted)
        );
        assert!(
            (lost(Corner::Chamfer) - r * r / 2.0).abs() < 1e-6,
            "{}",
            lost(Corner::Chamfer)
        );
        // Round all the way, a square is a disc.
        let disc = square.cornered(100.0, Corner::Round);
        assert!(
            (area(&disc) - std::f64::consts::PI * 100.0).abs() < 0.2,
            "{}",
            area(&disc)
        );
        assert!(disc.subpaths[0].corners().is_empty());
    }

    #[test]
    fn a_rounded_corner_is_known_again_and_rounded_more_or_less_or_made_sharp() {
        let near = |a: Point, b: Point| a.distance(b) < 1e-6;
        let square = square();
        // A square's four corners, sharp: each at its point, the way in
        // towards the middle, half a right angle either side.
        let sharp = square.corners_at();
        assert_eq!(sharp.len(), 4);
        for corner in &sharp {
            assert_eq!(corner.radius, 0.0);
            assert!((corner.half - std::f64::consts::FRAC_PI_4).abs() < 1e-9);
            assert!(
                near(corner.at + corner.inward * 200.0_f64.sqrt(), pt(10.0, 10.0)),
                "{corner:?}"
            );
        }
        // Rounded, they're known for the corners they were, where the
        // sides would meet, with the radius they have.
        let round = square.cornered(4.0, Corner::Round);
        assert!(round.subpaths[0].corners().is_empty());
        let known = round.corners_at();
        assert_eq!(known.len(), 4);
        for corner in &known {
            assert!((corner.radius - 4.0).abs() < 1e-6, "{corner:?}");
            assert!(
                sharp
                    .iter()
                    .any(|was| near(was.at, corner.at) && near(was.inward, corner.inward))
            );
        }
        // Made sharp again, it's the square.
        assert!((area(&round.sharpened()) - 400.0).abs() < 1e-6);
        assert_eq!(round.sharpened().corners_at().len(), 4);
        assert!(round.sharpened().corners_at().iter().all(|corner| corner.radius == 0.0));
        // Rounded to another radius, more or less, from what it is; to
        // none, sharp.
        for radius in [1.5, 4.0, 7.0] {
            let again = round.rounded_to(radius);
            assert!(
                (area(&again) - area(&square.cornered(radius, Corner::Round))).abs() < 0.05,
                "{radius}: {} {}",
                area(&again),
                area(&square.cornered(radius, Corner::Round))
            );
            let known = again.corners_at();
            assert!(
                known.len() == 4 && known.iter().all(|corner| (corner.radius - radius).abs() < 1e-6),
                "{radius}: {known:?}"
            );
        }
        assert!((area(&round.rounded_to(0.0)) - 400.0).abs() < 1e-6);
        // All the way, it's all but a disc, and its corners are known still.
        let most = square.rounded_to(100.0);
        assert!(
            (area(&most) - std::f64::consts::PI * 100.0).abs() < 0.5,
            "{}",
            area(&most)
        );
        assert_eq!(most.corners_at().len(), 4);
        assert!((area(&most.rounded_to(0.0)) - 400.0).abs() < 1e-6);
        // What was drawn round has no corner: an ellipse, a disc.
        assert!(Path::ellipse(pt(10.0, 10.0), 10.0, 6.0).corners_at().is_empty());
        assert!(Path::ellipse(pt(10.0, 10.0), 10.0, 10.0).corners_at().is_empty());
        // A bend in an open line is a corner; its ends aren't.
        let bend = Path {
            subpaths: vec![Subpath {
                start: pt(0.0, 0.0),
                segments: vec![Segment::Line(pt(10.0, 0.0)), Segment::Line(pt(10.0, 30.0))],
                closed: false,
            }],
        };
        assert_eq!(bend.corners_at().len(), 1);
        let bent = bend.rounded_to(3.0);
        let known = bent.corners_at();
        assert!(known.len() == 1 && (known[0].radius - 3.0).abs() < 1e-6 && near(known[0].at, pt(10.0, 0.0)));
        let sharp = &bent.rounded_to(0.0).subpaths[0];
        assert!(sharp.segments.len() == 2 && near(sharp.segments[0].end(), pt(10.0, 0.0)));
        assert!(near(sharp.start, pt(0.0, 0.0)) && near(sharp.end(), pt(10.0, 30.0)));
    }

    #[test]
    fn only_the_corners_asked_for_are_taken_off() {
        let one = square().subpaths[0].cornered(4.0, Corner::Chamfer, &[2]);
        assert_eq!(one.segments.len(), 5);
        assert_eq!(one.start, pt(0.0, 0.0));
        let path = Path { subpaths: vec![one] };
        assert!((area(&path) - 392.0).abs() < 1e-6);
    }

    #[test]
    fn an_open_lines_ends_stay_and_a_smooth_line_is_left_alone() {
        let bend = Subpath::polyline(&[pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0)], false).unwrap();
        assert_eq!(bend.corners(), vec![1]);
        let rounded = bend.cornered(3.0, Corner::Round, &[]);
        assert_eq!((rounded.start, rounded.end()), (pt(0.0, 0.0), pt(10.0, 10.0)));
        assert_eq!(rounded.segments.len(), 3);
        // The arc is 3 mm from the middle it's drawn about.
        let Segment::Cubic(..) = rounded.segments[1] else {
            panic!("no arc");
        };
        let middle = rounded.segments[1].at(pt(7.0, 0.0), 0.5);
        assert!((middle.distance(pt(7.0, 3.0)) - 3.0).abs() < 0.01);
        let circle = Path::circle(pt(0.0, 0.0), 10.0);
        assert_eq!(circle.cornered(3.0, Corner::Round), circle);
    }
}
