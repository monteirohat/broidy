//! Curves fitted to points: as few Bézier curves as go through a line
//! drawn by hand or round an outline, no further from it than a
//! tolerance. What a pen tool would have placed the line by, so that it
//! can be reshaped by a few points and not by hundreds.
//!
//! The fitting is Philip J. Schneider's ("An Algorithm for Automatically
//! Fitting Digitized Curves", Graphics Gems, 1990): a curve is fitted to
//! a stretch of points by least squares, the points' places along it are
//! refined, and where it still strays too far the stretch is cut in two
//! at the worst point and each half fitted again.

use super::area::Area;
use super::path::{Path, Segment, Subpath};
use super::point::{Point, distance_to_segment};

/// How points are fitted. Millimetres and degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    /// How far the curves may stray from the points.
    pub tolerance: f64,
    /// A point where the line turns by this much or more is kept as a
    /// corner: the curves either side of it don't run smoothly through.
    /// None: only the line's ends are.
    pub corner: Option<f64>,
}

/// Points further apart than this many tolerances have more put between
/// them before a curve is fitted.
const SPARSE: f64 = 6.0;
/// How many times a curve's fit is refined before the stretch is cut.
const REFINEMENTS: usize = 4;
/// A fit this many times worse than asked isn't worth refining.
const HOPELESS: f64 = 16.0;
/// The most a stretch is cut and cut again.
const DEEPEST: usize = 24;
/// Two places where a curve strays from its points as far as each
/// other to within this part of how far (squared) stray as far, for
/// [`Fit::line_steady`]: many times what the last places of the points
/// make of it (a part in a million million, as seen), and far less than
/// two places that aren't each other's image differ by.
const AS_FAR: f64 = 1e-9;

impl Fit {
    /// For a line drawn by hand: the hand's tremor isn't kept.
    pub const DRAWN: Fit = Fit {
        tolerance: 0.3,
        corner: None,
    };
    /// For an outline: close to it, and its corners kept.
    pub const OUTLINE: Fit = Fit {
        tolerance: 0.08,
        corner: Some(40.0),
    };

    /// Curves through `points`, in order; `closed`: and back to the
    /// first (given without the first repeated at the end). The line's
    /// ends, and its corners, are where they were to the last bit. None,
    /// of less than a line.
    pub fn line(&self, points: &[Point], closed: bool) -> Option<Subpath> {
        self.line_cut(points, closed, false)
    }

    /// [`Fit::line`] for a line worked out from sines and powers that
    /// may be its own mirror image (an arc of a circle, the line round
    /// something alike at both its ends). The curve first fitted to such
    /// a line strays as far from it at two places, one the other's
    /// mirror image, and where it strays most it's cut in two: which of
    /// the two that is was whichever the last place of a point made it,
    /// and that isn't the same on every system, whose sines differ in
    /// their last places. Here places where it strays as far, to a part
    /// in a thousand million ([`AS_FAR`]), stray as far, and the line is
    /// cut at the first of them: the same curves on every system. (Not
    /// in `line` itself: what was fitted before is fitted as it was,
    /// where one of two such places was the further by a last place.)
    pub fn line_steady(&self, points: &[Point], closed: bool) -> Option<Subpath> {
        self.line_cut(points, closed, true)
    }

    /// [`Fit::line`]; `steady`: cut as [`Fit::line_steady`] cuts.
    fn line_cut(&self, points: &[Point], closed: bool, steady: bool) -> Option<Subpath> {
        let mut pts: Vec<Point> = Vec::with_capacity(points.len() + 1);
        for &p in points {
            if p.is_finite() && pts.last().is_none_or(|l: &Point| l.distance(p) > 1e-6) {
                pts.push(p);
            }
        }
        if closed && pts.len() > 1 && pts[0].distance(pts[pts.len() - 1]) <= 1e-6 {
            pts.pop();
        }
        if pts.len() < 2 || (closed && pts.len() < 3) {
            return None;
        }
        // A curve is held only to the points it's given: along a straight
        // stretch with none, it's given some, or it would bow out there.
        let gap = self.tolerance.max(1e-6) * SPARSE;
        let sparse = std::mem::take(&mut pts);
        for (i, &p) in sparse.iter().enumerate() {
            pts.push(p);
            let next = match sparse.get(i + 1) {
                Some(&next) => next,
                None if closed => sparse[0],
                None => break,
            };
            let more = (p.distance(next) / gap).ceil() as usize;
            pts.extend((1..more).map(|k| p.lerp(next, k as f64 / more as f64)));
        }
        let n = pts.len();
        // How far the line turns at a point, degrees.
        let turn = |i: usize| {
            let (before, after) = (pts[i] - pts[(i + n - 1) % n], pts[(i + 1) % n] - pts[i]);
            before.cross(after).atan2(before.dot(after)).to_degrees().abs()
        };
        let sharp = |i: usize| self.corner.is_some_and(|corner| turn(i) >= corner);
        // The line from a corner round to the same corner again (or from
        // one end to the other), and where along it the corners are.
        let (line, breaks, smooth_ends): (Vec<Point>, Vec<usize>, bool) = if closed {
            let start = (0..n).find(|&i| sharp(i));
            let from = start.unwrap_or(0);
            let line: Vec<Point> = (0..=n).map(|k| pts[(from + k) % n]).collect();
            let mut breaks: Vec<usize> = (0..n).filter(|&k| k == 0 || sharp((from + k) % n)).collect();
            breaks.push(n);
            (line, breaks, start.is_none())
        } else {
            let mut breaks: Vec<usize> = (0..n).filter(|&k| k == 0 || k == n - 1 || sharp(k)).collect();
            breaks.dedup();
            (pts.clone(), breaks, false)
        };
        let error = self.tolerance.max(1e-6);
        let mut segments: Vec<Segment> = Vec::new();
        for pair in breaks.windows(2) {
            let piece = &line[pair[0]..=pair[1]];
            // Round a closed line with no corner, the curve leaves its
            // first point the way it comes back into it.
            let (leaving, arriving) = if smooth_ends {
                let through = (line[1] - line[n - 1]).normalized();
                (through, through * -1.0)
            } else {
                (
                    heading(piece, error),
                    heading(&piece.iter().rev().copied().collect::<Vec<_>>(), error),
                )
            };
            fit_stretch(piece, (leaving, arriving), error, (DEEPEST, steady), &mut segments);
        }
        // Straight stretches that were fitted in pieces are one line each.
        let mut joined: Vec<Segment> = Vec::with_capacity(segments.len());
        let (mut from, mut at) = (line[0], line[0]);
        let mut joints: Vec<Point> = Vec::new();
        for segment in segments {
            let to = segment.end();
            match (joined.last(), &segment) {
                (Some(Segment::Line(_)), Segment::Line(_))
                    if joints
                        .iter()
                        .chain([&at])
                        .all(|&j| distance_to_segment(j, from, to).0 <= error / 2.0) =>
                {
                    joints.push(at);
                    *joined.last_mut().unwrap() = segment;
                }
                _ => {
                    from = at;
                    joints.clear();
                    joined.push(segment);
                }
            }
            at = to;
        }
        let segments = joined;
        Some(Subpath {
            start: line[0],
            segments,
            closed,
        })
    }

    /// The outline of an area in curves: round each of its pieces, and
    /// round each hole (to be filled by the even-odd rule).
    pub fn outline(&self, area: &Area) -> Path {
        Path {
            subpaths: area.rings().filter_map(|ring| self.line(ring, true)).collect(),
        }
    }
}

impl Subpath {
    /// The subpath with the stretches of it that `touched` holds on
    /// drawn again smoothly: each run of segments with a touched point
    /// on them becomes as few curves as keep within `fit`'s tolerance of
    /// where they ran, between the same two ends, and the rest is as it
    /// was. (A looser tolerance smooths more away; with no corner asked
    /// for, the corners in the stretch are smoothed too.) None, where
    /// nothing of it is touched.
    pub fn smoothed(&self, touched: impl Fn(Point) -> bool, fit: &Fit) -> Option<Subpath> {
        /// How many places along a segment are tried.
        const LOOKS: usize = 16;
        let segments = self.round();
        let n = segments.len();
        let hit: Vec<bool> = (0..n)
            .map(|i| {
                let from = self.from(&segments, i);
                (0..=LOOKS).any(|k| touched(segments[i].at(from, k as f64 / LOOKS as f64)))
            })
            .collect();
        if !hit.contains(&true) {
            return None;
        }
        let flat = |from: Point, run: &[Segment]| -> Vec<Point> {
            let piece = Subpath {
                start: from,
                segments: run.to_vec(),
                closed: false,
            };
            piece.flatten(fit.tolerance / 4.0)
        };
        if self.closed && !hit.contains(&false) {
            let mut points = flat(self.start, &segments);
            points.pop();
            return fit.line(&points, true).or_else(|| Some(self.clone()));
        }
        // A closed one is gone round from a segment that stays, so no
        // touched stretch runs through where it starts.
        let first = if self.closed {
            hit.iter().position(|h| !h).unwrap_or(0)
        } else {
            0
        };
        let order: Vec<usize> = (0..n).map(|k| (first + k) % n).collect();
        let start = self.from(&segments, first);
        let mut out: Vec<Segment> = Vec::with_capacity(n);
        let mut at = start;
        let mut k = 0;
        while k < n {
            if !hit[order[k]] {
                out.push(segments[order[k]]);
                at = segments[order[k]].end();
                k += 1;
                continue;
            }
            let mut run: Vec<Segment> = Vec::new();
            while k < n && hit[order[k]] {
                run.push(segments[order[k]]);
                k += 1;
            }
            match fit.line(&flat(at, &run), false) {
                Some(smooth) => out.extend(smooth.segments),
                None => out.extend(run.iter().copied()),
            }
            at = out.last().map_or(at, Segment::end);
        }
        Some(Subpath {
            start,
            segments: out,
            closed: self.closed,
        })
    }
}

impl Path {
    /// The same path in as few curves as keep within `fit`'s tolerance
    /// of it: each of its subpaths fitted again.
    pub fn fitted(&self, fit: &Fit) -> Path {
        let subpaths = self
            .flatten(fit.tolerance / 4.0)
            .into_iter()
            .filter_map(|flat| fit.line(&flat.points, flat.closed))
            .collect();
        Path { subpaths }
    }
}

/// Which way a stretch of points sets off: towards the first of them
/// that's far enough from its start to say.
fn heading(piece: &[Point], far: f64) -> Point {
    let start = piece[0];
    let toward = piece[1..]
        .iter()
        .find(|q| q.distance(start) >= far)
        .unwrap_or(&piece[piece.len() - 1]);
    (*toward - start).normalized()
}

/// A curve from `p[0]` by its two control points to `p[3]`, at `t`.
fn at(p: &[Point; 4], t: f64) -> Point {
    let s = 1.0 - t;
    p[0] * (s * s * s) + p[1] * (3.0 * s * s * t) + p[2] * (3.0 * s * t * t) + p[3] * (t * t * t)
}

/// Fits `piece` (its first and last points kept) with curves that leave
/// its first point along `leaving` and come into its last against
/// `arriving`, and adds them to `out`.
/// (`steady`: cut as [`Fit::line_steady`] cuts.)
fn fit_stretch(
    piece: &[Point],
    (leaving, arriving): (Point, Point),
    error: f64,
    (depth, steady): (usize, bool),
    out: &mut Vec<Segment>,
) {
    let (first, last) = (piece[0], piece[piece.len() - 1]);
    // Straight, as near as makes no difference: a line.
    if piece
        .iter()
        .all(|&q| distance_to_segment(q, first, last).0 <= error / 2.0)
    {
        out.push(Segment::Line(last));
        return;
    }
    let third = first.distance(last) / 3.0;
    if piece.len() == 2 {
        out.push(Segment::Cubic(first + leaving * third, last + arriving * third, last));
        return;
    }
    // Where along the curve each point is taken to be: by how far along
    // the points it is, to start with.
    let mut along = vec![0.0];
    for w in piece.windows(2) {
        along.push(along[along.len() - 1] + w[0].distance(w[1]));
    }
    let whole = along[along.len() - 1];
    for u in &mut along {
        *u /= whole;
    }
    let mut curve = least_squares(piece, &along, leaving, arriving);
    let (mut worst, mut at_worst) = furthest(piece, &along, &curve, steady);
    if worst > error * error && worst < error * error * HOPELESS {
        for _ in 0..REFINEMENTS {
            refine(piece, &mut along, &curve);
            curve = least_squares(piece, &along, leaving, arriving);
            (worst, at_worst) = furthest(piece, &along, &curve, steady);
            if worst <= error * error {
                break;
            }
        }
    }
    if worst <= error * error || depth == 0 {
        out.push(Segment::Cubic(curve[1], curve[2], curve[3]));
        return;
    }
    // In two, at the point the curve was furthest from: smoothly through
    // it, the way its neighbours lie.
    let cut = at_worst.clamp(1, piece.len() - 2);
    let through = (piece[cut - 1] - piece[cut + 1]).normalized();
    let through = if through.length() < 1e-9 {
        (piece[cut - 1] - piece[cut]).normalized()
    } else {
        through
    };
    fit_stretch(&piece[..=cut], (leaving, through), error, (depth - 1, steady), out);
    fit_stretch(
        &piece[cut..],
        (through * -1.0, arriving),
        error,
        (depth - 1, steady),
        out,
    );
}

/// The curve between the piece's ends that best goes through its points,
/// taken to lie at `along`: how far out its two control points are, by
/// least squares.
fn least_squares(piece: &[Point], along: &[f64], leaving: Point, arriving: Point) -> [Point; 4] {
    let (first, last) = (piece[0], piece[piece.len() - 1]);
    let (mut c00, mut c01, mut c11, mut x0, mut x1) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (&q, &u) in piece.iter().zip(along) {
        let s = 1.0 - u;
        let (b0, b1, b2, b3) = (s * s * s, 3.0 * s * s * u, 3.0 * s * u * u, u * u * u);
        let (a0, a1) = (leaving * b1, arriving * b2);
        c00 += a0.dot(a0);
        c01 += a0.dot(a1);
        c11 += a1.dot(a1);
        let rest = q - (first * (b0 + b1) + last * (b2 + b3));
        x0 += a0.dot(rest);
        x1 += a1.dot(rest);
    }
    let det = c00 * c11 - c01 * c01;
    let (mut out, mut back) = if det.abs() > 1e-12 {
        ((x0 * c11 - x1 * c01) / det, (c00 * x1 - c01 * x0) / det)
    } else {
        (0.0, 0.0)
    };
    // (A control point behind its end, or on top of it, makes a loop or
    // a kink: a third of the way is the plain answer.)
    let chord = first.distance(last);
    if out < chord * 1e-6 || back < chord * 1e-6 {
        (out, back) = (chord / 3.0, chord / 3.0);
    }
    [first, first + leaving * out, last + arriving * back, last]
}

/// How far the curve strays (squared), and the point nearest where it
/// strays most. It's held to each point, and halfway between each two
/// to the straight between them: a curve made to turn sharply can swing
/// out in a loop between two points and be back for the next.
/// (`steady`: the first point where it strays as far as that, to
/// [`AS_FAR`], and not the one where it strays further by a last place:
/// see [`Fit::line_steady`].)
fn furthest(piece: &[Point], along: &[f64], curve: &[Point; 4], steady: bool) -> (f64, usize) {
    let mut worst = (0.0, piece.len() / 2);
    let mut each: Vec<f64> = Vec::with_capacity(if steady { piece.len() } else { 0 });
    for (i, (&q, &u)) in piece.iter().zip(along).enumerate() {
        let mut here = (at(curve, u) - q).length_squared();
        if here > worst.0 {
            worst = (here, i);
        }
        if let (Some(&next), Some(&v)) = (piece.get(i + 1), along.get(i + 1)) {
            let off = distance_to_segment(at(curve, (u + v) / 2.0), q, next).0.powi(2);
            if off > worst.0 {
                worst = (off, i);
            }
            here = here.max(off);
        }
        if steady {
            each.push(here);
        }
    }
    if worst.0 > 0.0
        && let Some(first) = each.iter().position(|off| *off >= worst.0 * (1.0 - AS_FAR))
    {
        worst.1 = first;
    }
    worst
}

/// Moves each point's place along the curve nearer to where the curve
/// passes closest to the point (a step of Newton's method).
fn refine(piece: &[Point], along: &mut [f64], curve: &[Point; 4]) {
    // The curve's first and second derivatives, as curves themselves.
    let d1 = [
        (curve[1] - curve[0]) * 3.0,
        (curve[2] - curve[1]) * 3.0,
        (curve[3] - curve[2]) * 3.0,
    ];
    let d2 = [(d1[1] - d1[0]) * 2.0, (d1[2] - d1[1]) * 2.0];
    for (&q, u) in piece.iter().zip(along.iter_mut()) {
        let s = 1.0 - *u;
        let off = at(curve, *u) - q;
        let speed = d1[0] * (s * s) + d1[1] * (2.0 * s * *u) + d1[2] * (*u * *u);
        let bend = d2[0] * s + d2[1] * *u;
        let slope = speed.dot(speed) + off.dot(bend);
        if slope.abs() > 1e-12 {
            *u = (*u - off.dot(speed) / slope).clamp(0.0, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{FillRule, Rect, polyline, pt};

    /// How far the fitted curves stray from the points, and the points
    /// from them.
    fn apart(fitted: &Subpath, points: &[Point], closed: bool) -> f64 {
        let mut curve = fitted.flatten(0.001);
        let mut line = points.to_vec();
        if closed {
            curve.push(curve[0]);
            line.push(line[0]);
        }
        let off = |from: &[Point], to: &[Point]| {
            from.iter()
                .map(|&q| {
                    to.windows(2)
                        .map(|w| distance_to_segment(q, w[0], w[1]).0)
                        .fold(f64::MAX, f64::min)
                })
                .fold(0.0, f64::max)
        };
        off(&line, &curve).max(off(&curve, &line))
    }

    #[test]
    fn a_sharp_turn_between_points_close_together_makes_no_loop() {
        // A piece cut from an outline: after a corner, a small round
        // turning back on itself in points less than half a millimetre
        // apart. Fitted only to its points, a curve through them swung
        // 2.5 mm out between two and was back for the next.
        let ring: Vec<Point> = [
            (-12.9147, 12.2063),
            (-20.6523, 3.1964),
            (-19.5093, -6.0649),
            (-19.2195, -6.1703),
            (-19.0327, -6.3774),
            (-18.9663, -6.6371),
            (-19.0375, -6.9004),
            (-19.2639, -7.1183),
            (-10.0785, -16.2168),
            (1.4938, -23.4151),
            (8.2854, -11.2182),
            (-12.7018, 13.0780),
            (-12.7030, 13.0792),
            (-12.7044, 13.0802),
            (-12.7059, 13.0810),
            (-12.7061, 13.0811),
            (-12.8794, 12.6820),
        ]
        .iter()
        .map(|&(x, y)| pt(x, y))
        .collect();
        let fitted = Fit::OUTLINE.line(&ring, true).unwrap();
        assert!(
            apart(&fitted, &ring, true) <= 0.08 + 1e-3,
            "{}",
            apart(&fitted, &ring, true)
        );
    }

    /// A number a last place more, a last place less or as it is, by
    /// turns that `state` goes through.
    fn last_place(state: &mut u64, v: f64) -> f64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        match *state % 3 {
            0 => v.next_up(),
            1 => v.next_down(),
            _ => v,
        }
    }

    /// An arc of a circle is its own mirror image, and the one curve
    /// first fitted to it strays as far from it near one end as near the
    /// other: which of the two is "the furthest", where the arc is cut
    /// in two, was whichever the last place of a point's sine made it,
    /// and the curves either side of the cut have their handles in other
    /// places. `line_steady` cuts at the first of them whatever the last
    /// places are: the same curves on every system. (The arc the eye
    /// sampler's 18 mm person's eye has for the left of its iris's rim,
    /// 9.54 mm round, from step 76 to step 125 of 192 round it.)
    #[test]
    fn an_arc_is_cut_at_the_same_place_whatever_the_last_place_of_its_points() {
        let fit = Fit {
            tolerance: 0.02,
            corner: Some(40.0),
        };
        let arc = |seed: u64| -> Vec<Point> {
            let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            (76..=125)
                .map(|i| {
                    let t = std::f64::consts::TAU * f64::from(i) / 192.0;
                    let (x, y) = (9.54 * t.cos(), 9.54 * t.sin());
                    match seed {
                        0 => pt(x, y),
                        _ => pt(last_place(&mut state, x), last_place(&mut state, y)),
                    }
                })
                .collect()
        };
        let joints = |points: &[Point]| -> Vec<Point> {
            let fitted = fit.line_steady(points, false).unwrap();
            fitted.segments.iter().map(Segment::end).collect()
        };
        let as_it_is = joints(&arc(0));
        assert_eq!(as_it_is.len(), 2, "{as_it_is:?}");
        let mut elsewhere = Vec::new();
        for seed in 1..=24 {
            let other = joints(&arc(seed));
            if other.len() != as_it_is.len() || other.iter().zip(&as_it_is).any(|(a, b)| a.distance(*b) > 1e-9) {
                elsewhere.push(format!("{:.4?}", (other[0].x, other[0].y)));
            }
        }
        assert!(
            elsewhere.is_empty(),
            "cut at {:.4?} as its points are, and with a last place of them otherwise, {} times of 24, at {}",
            (as_it_is[0].x, as_it_is[0].y),
            elsewhere.len(),
            elsewhere.join(", ")
        );
        // (And `line` as it was, to the last bit: what was fitted before
        // is fitted as it was.)
        let ring: Vec<Point> = (0..240)
            .map(|i| Point::from_angle(f64::from(i) * 1.5f64.to_radians()) * 10.0)
            .collect();
        assert_eq!(
            Fit::OUTLINE.line(&ring, true).unwrap().segments.len(),
            Fit::OUTLINE.line_steady(&ring, true).unwrap().segments.len()
        );
    }

    #[test]
    fn a_round_is_a_few_curves() {
        let ring: Vec<Point> = (0..240)
            .map(|i| Point::from_angle(i as f64 * 1.5f64.to_radians()) * 10.0)
            .collect();
        let fitted = Fit::OUTLINE.line(&ring, true).unwrap();
        assert!(fitted.closed);
        assert!(
            (4..=8).contains(&fitted.segments.len()),
            "{} curves",
            fitted.segments.len()
        );
        assert!(fitted.segments.iter().all(|s| matches!(s, Segment::Cubic(..))));
        assert!(apart(&fitted, &ring, true) <= 0.08 + 1e-3);
        // It ends where it starts, and goes smoothly through there.
        assert_eq!((fitted.start, fitted.end()), (ring[0], ring[0]));
        let (Segment::Cubic(out, ..), Segment::Cubic(_, back, _)) =
            (fitted.segments[0], fitted.segments[fitted.segments.len() - 1])
        else {
            panic!()
        };
        assert!((out - ring[0]).normalized().dot((ring[0] - back).normalized()) > 0.9999);
    }

    #[test]
    fn corners_stay_corners_and_straight_stays_straight() {
        // A square, each side in many points.
        let corners = [pt(0.0, 0.0), pt(20.0, 0.0), pt(20.0, 20.0), pt(0.0, 20.0)];
        let mut ring: Vec<Point> = Vec::new();
        for k in 0..4 {
            ring.extend((0..40).map(|i| corners[k].lerp(corners[(k + 1) % 4], i as f64 / 40.0)));
        }
        // (Begun in the middle of a side: it's fitted from a corner.)
        ring.rotate_left(17);
        let fitted = Fit::OUTLINE.line(&ring, true).unwrap();
        assert_eq!(fitted.segments.len(), 4);
        assert!(fitted.segments.iter().all(|s| matches!(s, Segment::Line(_))));
        assert!(corners.contains(&fitted.start));
        assert!(fitted.segments.iter().all(|s| corners.contains(&s.end())));
        // A square with a round end: lines, a corner, and curves.
        let mut ring: Vec<Point> = vec![pt(0.0, 20.0), pt(0.0, 0.0), pt(20.0, 0.0)];
        ring.extend((0..=60).map(|i| pt(20.0, 10.0) + Point::from_angle((-90.0 + i as f64 * 3.0).to_radians()) * 10.0));
        let fitted = Fit::OUTLINE.line(&ring, true).unwrap();
        let lines = fitted.segments.iter().filter(|s| matches!(s, Segment::Line(_))).count();
        assert!((3..=4).contains(&lines), "{lines} lines");
        assert!((5..=9).contains(&fitted.segments.len()), "{}", fitted.segments.len());
        assert!(apart(&fitted, &ring, true) <= 0.08 + 1e-3);
        // With no corners kept it's as near, the corners only as sharp
        // as that takes.
        let soft = Fit {
            corner: None,
            ..Fit::OUTLINE
        };
        assert!(apart(&soft.line(&ring, true).unwrap(), &ring, true) <= 0.08 + 1e-3);
    }

    #[test]
    fn a_line_drawn_by_hand_is_a_few_curves_between_its_ends() {
        // A wave, with a tremor in it.
        let drawn: Vec<Point> = (0..=300)
            .map(|i| {
                let x = i as f64 * 0.2;
                pt(x, 8.0 * (x / 8.0).sin() + if i % 2 == 0 { 0.1 } else { -0.1 })
            })
            .collect();
        let fitted = Fit::DRAWN.line(&drawn, false).unwrap();
        assert!(!fitted.closed);
        assert_eq!((fitted.start, fitted.end()), (drawn[0], drawn[300]));
        assert!(
            (3..=10).contains(&fitted.segments.len()),
            "{} curves",
            fitted.segments.len()
        );
        assert!(apart(&fitted, &drawn, false) <= 0.3 + 1e-3);
        // Closer, more curves.
        let close = Fit {
            tolerance: 0.11,
            corner: None,
        };
        assert!(close.line(&drawn, false).unwrap().segments.len() > fitted.segments.len());
        // Two points are a line; one is nothing, and so is a ring of two.
        let two = Fit::DRAWN.line(&[pt(0.0, 0.0), pt(5.0, 5.0)], false).unwrap();
        assert_eq!(two.segments, [Segment::Line(pt(5.0, 5.0))]);
        assert!(Fit::DRAWN.line(&[pt(1.0, 1.0), pt(1.0, 1.0)], false).is_none());
        assert!(Fit::DRAWN.line(&[pt(0.0, 0.0), pt(5.0, 5.0)], true).is_none());
    }

    #[test]
    fn an_area_and_a_path_are_outlined_in_curves() {
        // A ring: round its outside and round its hole.
        let disc = Area::from_path(&Path::circle(pt(0.0, 0.0), 15.0), FillRule::NonZero, 0.01);
        let hole = Area::from_path(&Path::circle(pt(0.0, 0.0), 6.0), FillRule::NonZero, 0.01);
        let outline = Fit::OUTLINE.outline(&disc.difference(&hole));
        assert_eq!(outline.subpaths.len(), 2);
        assert!(outline.subpaths.iter().all(|s| s.closed && s.segments.len() <= 8));
        let again = Area::from_path(&outline, FillRule::EvenOdd, 0.01);
        let whole = std::f64::consts::PI * (225.0 - 36.0);
        assert!((again.area() - whole).abs() < 1.5, "{}", again.area());
        // A path of hundreds of straight pieces, fitted again.
        let square = Path::rect(Rect::new(pt(0.0, 0.0), pt(10.0, 10.0)));
        assert_eq!(square.fitted(&Fit::OUTLINE).subpaths[0].segments.len(), 4);
        let many: Vec<Point> = (0..=200)
            .map(|i| pt(i as f64 * 0.1, (i as f64 * 0.05).sin() * 5.0))
            .collect();
        let fitted = Path::polyline(&many, false).fitted(&Fit::DRAWN);
        assert!(fitted.subpaths[0].segments.len() <= 6);
        assert!((polyline::length(&fitted.subpaths[0].flatten(0.01)) - polyline::length(&many)).abs() < 0.3);
    }
}
