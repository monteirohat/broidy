//! Lines made of straight pieces: measuring them, walking along them,
//! thinning them out.
//!
//! A polyline here is a plain slice of points. A closed one (a ring) does
//! not repeat its first point at the end unless a function says so.

use super::point::{Point, distance_to_segment};
use super::transform::Rect;

/// The length of an open polyline.
pub fn length(pts: &[Point]) -> f64 {
    pts.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// The area a ring encloses, positive when it runs clockwise on screen
/// (y down), negative the other way round.
pub fn signed_area(ring: &[Point]) -> f64 {
    let n = ring.len();
    if n < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..n {
        sum += ring[i].cross(ring[(i + 1) % n]);
    }
    sum / 2.0
}

pub fn bounds(pts: &[Point]) -> Rect {
    Rect::of(pts)
}

/// Drops each point closer than `min` to the one kept before it. The
/// first point always stays, and so does the last: when the last would
/// go, the one before it goes instead.
pub fn dedupe(pts: &mut Vec<Point>, min: f64) {
    if pts.len() < 2 {
        return;
    }
    let last = *pts.last().unwrap();
    let mut kept = 1;
    for i in 1..pts.len() {
        if pts[i].distance(pts[kept - 1]) >= min {
            pts[kept] = pts[i];
            kept += 1;
        }
    }
    pts.truncate(kept);
    if *pts.last().unwrap() != last {
        if pts.len() > 1 {
            *pts.last_mut().unwrap() = last;
        } else if pts[0].distance(last) > 1e-9 {
            pts.push(last);
        }
    }
}

/// A ring written as an open polyline that ends where it starts.
pub fn closed(ring: &[Point]) -> Vec<Point> {
    let mut out = ring.to_vec();
    if let (Some(&first), Some(&last)) = (ring.first(), ring.last())
        && first.distance(last) > 1e-9
    {
        out.push(first);
    }
    out
}

/// Whether an open polyline ends where it starts (within `tol`).
pub fn is_closed(pts: &[Point], tol: f64) -> bool {
    pts.len() > 2 && pts[0].distance(pts[pts.len() - 1]) <= tol
}

/// The nearest place on a polyline to `p`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nearest {
    /// How far `p` is from the line.
    pub distance: f64,
    /// The point on the line.
    pub point: Point,
    /// How far along the line that point is, from its start.
    pub along: f64,
    /// The segment it's on (the index of the segment's first point).
    pub segment: usize,
}

pub fn nearest(pts: &[Point], p: Point) -> Option<Nearest> {
    if pts.is_empty() {
        return None;
    }
    if pts.len() == 1 {
        return Some(Nearest {
            distance: p.distance(pts[0]),
            point: pts[0],
            along: 0.0,
            segment: 0,
        });
    }
    let mut best: Option<Nearest> = None;
    let mut walked = 0.0;
    for (i, w) in pts.windows(2).enumerate() {
        let seg = w[0].distance(w[1]);
        let (d, t) = distance_to_segment(p, w[0], w[1]);
        if best.is_none_or(|b| d < b.distance) {
            best = Some(Nearest {
                distance: d,
                point: w[0].lerp(w[1], t),
                along: walked + seg * t,
                segment: i,
            });
        }
        walked += seg;
    }
    best
}

/// A polyline with the distance along it worked out at each point, for
/// asking where a given distance falls.
#[derive(Clone, Debug)]
pub struct Measured<'a> {
    pts: &'a [Point],
    /// `along[i]`: the length from the start to `pts[i]`.
    along: Vec<f64>,
}

impl<'a> Measured<'a> {
    pub fn new(pts: &'a [Point]) -> Measured<'a> {
        let mut along = Vec::with_capacity(pts.len());
        let mut sum = 0.0;
        for (i, p) in pts.iter().enumerate() {
            if i > 0 {
                sum += pts[i - 1].distance(*p);
            }
            along.push(sum);
        }
        Measured { pts, along }
    }

    pub fn length(&self) -> f64 {
        self.along.last().copied().unwrap_or(0.0)
    }

    pub fn points(&self) -> &'a [Point] {
        self.pts
    }

    /// The distance along the line at point `i`.
    pub fn along(&self, i: usize) -> f64 {
        self.along[i]
    }

    /// The segment that distance `d` falls in, and how far through it.
    fn locate(&self, d: f64) -> (usize, f64) {
        let n = self.pts.len();
        if n < 2 {
            return (0, 0.0);
        }
        let d = d.clamp(0.0, self.length());
        // The first point past `d`; the segment ends there.
        let hi = self.along.partition_point(|&a| a < d).clamp(1, n - 1);
        let (a, b) = (self.along[hi - 1], self.along[hi]);
        let t = if b - a > 1e-12 { (d - a) / (b - a) } else { 0.0 };
        (hi - 1, t)
    }

    /// The point at distance `d` from the start (clamped to the line).
    pub fn at(&self, d: f64) -> Point {
        match self.pts.len() {
            0 => Point::ZERO,
            1 => self.pts[0],
            _ => {
                let (i, t) = self.locate(d);
                self.pts[i].lerp(self.pts[i + 1], t)
            }
        }
    }

    /// The direction of travel at distance `d`, length 1.
    pub fn tangent(&self, d: f64) -> Point {
        if self.pts.len() < 2 {
            return Point::new(1.0, 0.0);
        }
        let (mut i, _) = self.locate(d);
        // A zero-length segment has no direction: look to its neighbours.
        let n = self.pts.len() - 1;
        let mut dir = (self.pts[i + 1] - self.pts[i]).normalized();
        let mut reach = 1;
        while dir == Point::ZERO && reach <= n {
            if i + 1 + reach <= n {
                dir = (self.pts[i + 1 + reach] - self.pts[i]).normalized();
            }
            if dir == Point::ZERO && i >= reach {
                dir = (self.pts[i + 1] - self.pts[i - reach]).normalized();
            }
            reach += 1;
        }
        if dir == Point::ZERO {
            i = 0;
            dir = (self.pts[n] - self.pts[i]).normalized();
        }
        if dir == Point::ZERO { Point::new(1.0, 0.0) } else { dir }
    }

    /// The stretch of the line from distance `from` to distance `to`,
    /// with every point of the line between them. Backwards when `to` is
    /// before `from`.
    pub fn slice(&self, from: f64, to: f64) -> Vec<Point> {
        if self.pts.is_empty() {
            return Vec::new();
        }
        if to < from {
            let mut out = self.slice(to, from);
            out.reverse();
            return out;
        }
        let (i0, _) = self.locate(from);
        let (i1, _) = self.locate(to);
        let mut out = vec![self.at(from)];
        for i in i0 + 1..=i1 {
            if self.along[i] > from && self.along[i] < to {
                out.push(self.pts[i]);
            }
        }
        let end = self.at(to);
        if out.last().is_none_or(|&l| l.distance(end) > 1e-9) || out.len() == 1 {
            out.push(end);
        }
        out
    }
}

/// Points spread evenly along a polyline, about `spacing` apart: the
/// spacing is adjusted so a whole number of steps fits exactly, and both
/// ends are kept. Corners between them are cut across.
pub fn resample(pts: &[Point], spacing: f64) -> Vec<Point> {
    let m = Measured::new(pts);
    let total = m.length();
    if pts.len() < 2 || total < 1e-9 || spacing <= 0.0 {
        return pts.to_vec();
    }
    let steps = (total / spacing).round().max(1.0) as usize;
    (0..=steps).map(|k| m.at(total * k as f64 / steps as f64)).collect()
}

/// The polyline with the points that stray less than `tol` from the line
/// through their neighbours left out (Ramer–Douglas–Peucker). The ends
/// stay.
pub fn simplify(pts: &[Point], tol: f64) -> Vec<Point> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    let mut stack = vec![(0usize, pts.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let mut worst = (tol, None);
        for i in a + 1..b {
            let (d, _) = distance_to_segment(pts[i], pts[a], pts[b]);
            if d > worst.0 {
                worst = (d, Some(i));
            }
        }
        if let Some(i) = worst.1 {
            keep[i] = true;
            stack.push((a, i));
            stack.push((i, b));
        }
    }
    pts.iter().zip(&keep).filter(|(_, k)| **k).map(|(p, _)| *p).collect()
}

/// A polyline moved sideways by `d` (to the right of travel on screen
/// when positive). Corners are mitred, up to `miter_limit` times `d`
/// from the corner; sharper ones are cut short at that distance. `ring`:
/// the line is closed, its last point joined to its first.
///
/// This moves each point on its own: where the line doubles back closer
/// than `d`, the result crosses itself. For areas, use
/// [`crate::geom::Area::offset`].
pub fn offset(pts: &[Point], d: f64, ring: bool, miter_limit: f64) -> Vec<Point> {
    let n = pts.len();
    if n < 2 {
        return pts.to_vec();
    }
    let dir = |a: usize, b: usize| (pts[b] - pts[a]).normalized();
    let mut out = Vec::with_capacity(n);
    // (Each point with the ones either side of it.)
    #[allow(clippy::needless_range_loop)]
    for i in 0..n {
        let before = if i > 0 {
            Some(dir(i - 1, i))
        } else if ring {
            Some(dir(n - 1, 0))
        } else {
            None
        };
        let after = if i + 1 < n {
            Some(dir(i, i + 1))
        } else if ring {
            Some(dir(n - 1, 0))
        } else {
            None
        };
        let (d0, d1) = match (before, after) {
            (Some(a), Some(b)) => (a, b),
            (Some(a), None) => (a, a),
            (None, Some(b)) => (b, b),
            (None, None) => (Point::new(1.0, 0.0), Point::new(1.0, 0.0)),
        };
        let (d0, d1) = match (d0 == Point::ZERO, d1 == Point::ZERO) {
            (true, false) => (d1, d1),
            (false, true) => (d0, d0),
            _ => (d0, d1),
        };
        // The mitre lies along the sum of the two normals, and is longer
        // than `d` by one over the cosine of half the turn.
        let n0 = d0.perp();
        let n1 = d1.perp();
        let m = (n0 + n1).normalized();
        let m = if m == Point::ZERO { n0 } else { m };
        let cos_half = m.dot(n0).abs().max(1.0 / miter_limit.max(1.0));
        out.push(pts[i] + m * (d / cos_half));
    }
    out
}

/// The corners of a polyline: the indices of the points where it turns
/// by more than `min_turn` radians. The ends of an open line aren't
/// counted.
pub fn corners(pts: &[Point], min_turn: f64) -> Vec<usize> {
    let mut out = Vec::new();
    for i in 1..pts.len().saturating_sub(1) {
        let a = (pts[i] - pts[i - 1]).normalized();
        let b = (pts[i + 1] - pts[i]).normalized();
        if a == Point::ZERO || b == Point::ZERO {
            continue;
        }
        if a.dot(b).clamp(-1.0, 1.0).acos() > min_turn {
            out.push(i);
        }
    }
    out
}

/// A ring begun at the place on it nearest `at`, and going round the
/// way it went: a new point there, or the corner of its own that's no
/// further from the place than `snap`. Given with or without its first
/// point again at its end, and returned without.
pub fn begun_near(ring: &[Point], at: Point, snap: f64) -> Vec<Point> {
    let line = closed(ring);
    let ring = &line[..line.len().saturating_sub(1)];
    let Some(near) = nearest(&line, at).filter(|_| ring.len() >= 3) else {
        return ring.to_vec();
    };
    let (before, after) = (near.segment % ring.len(), (near.segment + 1) % ring.len());
    let corner = [before, after]
        .into_iter()
        .map(|k| (ring[k].distance(near.point), k))
        .filter(|(far, _)| *far <= snap)
        .min_by(|a, b| a.0.total_cmp(&b.0));
    match corner {
        Some((_, k)) => rotate_ring(ring, k),
        None => {
            let mut round = vec![near.point];
            round.extend(rotate_ring(ring, after));
            round
        }
    }
}

/// A ring started from point `i` instead of its first.
pub fn rotate_ring(ring: &[Point], i: usize) -> Vec<Point> {
    if ring.is_empty() {
        return Vec::new();
    }
    let i = i % ring.len();
    ring[i..].iter().chain(&ring[..i]).copied().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;

    fn square() -> Vec<Point> {
        vec![pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0), pt(0.0, 10.0)]
    }

    #[test]
    fn measures() {
        let l = [pt(0.0, 0.0), pt(3.0, 0.0), pt(3.0, 4.0)];
        assert_eq!(length(&l), 7.0);
        // Clockwise on screen: right, then down.
        assert_eq!(signed_area(&square()), 100.0);
    }

    #[test]
    fn walks_along() {
        let l = [pt(0.0, 0.0), pt(3.0, 0.0), pt(3.0, 4.0)];
        let m = Measured::new(&l);
        assert_eq!(m.at(1.0), pt(1.0, 0.0));
        assert_eq!(m.at(5.0), pt(3.0, 2.0));
        assert_eq!(m.at(99.0), pt(3.0, 4.0));
        assert_eq!(m.tangent(5.0), pt(0.0, 1.0));
        assert_eq!(m.slice(1.0, 5.0), vec![pt(1.0, 0.0), pt(3.0, 0.0), pt(3.0, 2.0)]);
        assert_eq!(m.slice(5.0, 1.0), vec![pt(3.0, 2.0), pt(3.0, 0.0), pt(1.0, 0.0)]);
    }

    #[test]
    fn resamples_evenly() {
        let r = resample(&[pt(0.0, 0.0), pt(10.0, 0.0)], 3.0);
        assert_eq!(r.len(), 4);
        assert!((r[1].x - 10.0 / 3.0).abs() < 1e-9);
        assert_eq!(*r.last().unwrap(), pt(10.0, 0.0));
    }

    #[test]
    fn simplify_keeps_corners() {
        let l = [pt(0.0, 0.0), pt(5.0, 0.01), pt(10.0, 0.0), pt(10.0, 10.0)];
        assert_eq!(simplify(&l, 0.1), vec![pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0)]);
    }

    #[test]
    fn dedupe_keeps_both_ends() {
        let mut l = vec![pt(0.0, 0.0), pt(0.1, 0.0), pt(5.0, 0.0), pt(5.05, 0.0)];
        dedupe(&mut l, 0.5);
        assert_eq!(l, vec![pt(0.0, 0.0), pt(5.05, 0.0)]);
        let mut same = vec![pt(1.0, 1.0), pt(1.0, 1.0)];
        dedupe(&mut same, 0.5);
        assert_eq!(same, vec![pt(1.0, 1.0)]);
    }

    #[test]
    fn offsets_a_ring_outward_and_inward() {
        // The square runs clockwise on screen, so its right is inside.
        let inner = offset(&square(), 1.0, true, 4.0);
        assert!((signed_area(&inner) - 64.0).abs() < 1e-9);
        let outer = offset(&square(), -1.0, true, 4.0);
        assert!((signed_area(&outer) - 144.0).abs() < 1e-9);
    }

    #[test]
    fn finds_the_nearest_place() {
        let l = [pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0)];
        let n = nearest(&l, pt(12.0, 5.0)).unwrap();
        assert_eq!((n.distance, n.point, n.along, n.segment), (2.0, pt(10.0, 5.0), 15.0, 1));
    }

    #[test]
    fn finds_corners() {
        let l = [pt(0.0, 0.0), pt(5.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0)];
        assert_eq!(corners(&l, 0.5), vec![2]);
    }
}
