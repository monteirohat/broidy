//! The running stitch: a line of stitches along a path.

use crate::geom::Point;
use crate::geom::polyline::{self, Measured};

/// A corner sharper than this (radians of turn) gets a needle point of
/// its own, so the thread goes round it and not across.
const CORNER_TURN: f64 = std::f64::consts::FRAC_PI_4;

/// Needle points along `line`, no stitch longer than `length`.
///
/// The line's ends are always needle points, and so are its sharp
/// corners. Between them the stitches are all the same length: as many
/// as it takes to keep under `length`, spread evenly, each needle point
/// on the line itself. A closed line is given with its first point
/// repeated at the end.
pub fn run(line: &[Point], length: f64) -> Vec<Point> {
    let mut pts = line.to_vec();
    pts.dedup_by(|b, a| a.distance(*b) < 1e-9);
    if pts.len() < 2 || length <= 0.0 {
        return pts;
    }
    let m = Measured::new(&pts);
    // Where the line must be cut: its ends and its corners. A corner too
    // close to the cut before it would make a stitch too short to sew.
    let mut cuts = vec![0.0];
    for i in polyline::corners(&pts, CORNER_TURN) {
        let at = m.along(i);
        if at - cuts[cuts.len() - 1] >= length * 0.3 && m.length() - at >= length * 0.3 {
            cuts.push(at);
        }
    }
    cuts.push(m.length());
    let mut out = vec![pts[0]];
    for w in cuts.windows(2) {
        let (from, to) = (w[0], w[1]);
        let steps = ((to - from) / length - 1e-9).ceil().max(1.0) as usize;
        for k in 1..=steps {
            out.push(m.at(from + (to - from) * k as f64 / steps as f64));
        }
    }
    // The last point exactly, not as arithmetic left it.
    *out.last_mut().unwrap() = pts[pts.len() - 1];
    out
}

/// The same line sewn `passes` times over: there, back, there again. An
/// odd number ends at the far end, an even one where it began.
pub fn passes(points: &[Point], passes: u32) -> Vec<Point> {
    let mut out = points.to_vec();
    for pass in 1..passes.max(1) {
        if pass % 2 == 1 {
            out.extend(points.iter().rev().skip(1));
        } else {
            out.extend(points.iter().skip(1));
        }
    }
    out
}

/// A bean stitch: every stitch sewn `times` over (forward, back,
/// forward…) before the next. An even number is taken as the next odd
/// one, since the needle has to end up further along.
pub fn bean(points: &[Point], times: u32) -> Vec<Point> {
    let extra = times.saturating_sub(1).div_ceil(2);
    if extra == 0 || points.len() < 2 {
        return points.to_vec();
    }
    let mut out = vec![points[0]];
    for w in points.windows(2) {
        out.push(w[1]);
        for _ in 0..extra {
            out.push(w[0]);
            out.push(w[1]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;

    fn longest(points: &[Point]) -> f64 {
        points.windows(2).map(|w| w[0].distance(w[1])).fold(0.0, f64::max)
    }

    #[test]
    fn stitches_are_even_and_within_the_length() {
        let s = run(&[pt(0.0, 0.0), pt(10.0, 0.0)], 3.0);
        // 10 mm at no more than 3: four stitches of 2.5.
        assert_eq!(s.len(), 5);
        for w in s.windows(2) {
            assert!((w[0].distance(w[1]) - 2.5).abs() < 1e-9);
        }
        assert_eq!(run(&[pt(0.0, 0.0), pt(9.0, 0.0)], 3.0).len(), 4);
    }

    #[test]
    fn a_corner_gets_a_needle_point() {
        let s = run(&[pt(0.0, 0.0), pt(7.0, 0.0), pt(7.0, 7.0)], 3.0);
        assert!(s.contains(&pt(7.0, 0.0)));
        assert!(longest(&s) <= 3.0 + 1e-9);
    }

    #[test]
    fn a_curve_is_followed_not_cornered() {
        let circle = crate::geom::Path::circle(pt(0.0, 0.0), 10.0).flatten(0.01).remove(0);
        let ring = polyline::closed(&circle.points);
        let s = run(&ring, 2.5);
        assert_eq!(s.first(), s.last());
        // About 62.8 mm round: 26 stitches, each a hair under 2.5.
        assert_eq!(s.len(), 27);
        assert!(longest(&s) <= 2.5);
        for p in &s {
            assert!((p.length() - 10.0).abs() < 0.02);
        }
    }

    #[test]
    fn passes_go_back_and_forth() {
        let s = [pt(0.0, 0.0), pt(1.0, 0.0), pt(2.0, 0.0)];
        let twice = passes(&s, 2);
        assert_eq!(twice.len(), 5);
        assert_eq!(twice[4], pt(0.0, 0.0));
        assert_eq!(passes(&s, 3).last(), Some(&pt(2.0, 0.0)));
        assert_eq!(passes(&s, 0), s.to_vec());
    }

    #[test]
    fn a_bean_sews_each_stitch_three_times() {
        let s = [pt(0.0, 0.0), pt(1.0, 0.0), pt(2.0, 0.0)];
        assert_eq!(
            bean(&s, 3),
            vec![
                pt(0.0, 0.0),
                pt(1.0, 0.0),
                pt(0.0, 0.0),
                pt(1.0, 0.0),
                pt(2.0, 0.0),
                pt(1.0, 0.0),
                pt(2.0, 0.0)
            ]
        );
        assert_eq!(bean(&s, 2), bean(&s, 3));
        assert_eq!(bean(&s, 1), s.to_vec());
    }

    #[test]
    fn a_point_is_left_alone() {
        assert_eq!(run(&[pt(1.0, 1.0)], 2.0), vec![pt(1.0, 1.0)]);
        assert_eq!(run(&[pt(1.0, 1.0), pt(1.0, 1.0)], 2.0), vec![pt(1.0, 1.0)]);
    }
}
