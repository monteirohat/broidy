//! A regular polygon and a star, known again by their shape.
//!
//! A polygon or a star that was drawn is an outline like any other:
//! nothing in it says how many sides it was asked to have. It's told
//! by what it is, the corners of one closed line all as far from its
//! middle and as far round from one another (a polygon), or by turns
//! at two distances (a star), wherever it's been moved, turned, flipped
//! or resized to, and with its corners rounded too. One whose points
//! were moved, or that was stretched one way, isn't one any more, and
//! is an outline and no more; nor is a circle drawn in straight pieces
//! a polygon, past thirty sides. Known, it can be made again about the
//! same middle, as large and turned the same way, with other sides or
//! points, or with its notches further in or out.

use super::path::{Path, Segment};
use super::point::Point;
use std::f64::consts::TAU;

/// How near where a regular shape's corners would be an outline's are
/// for it to be one, as a share of how far out they are.
const NEAR: f64 = 2e-3;
/// And how near in any case, mm: what a file's figures are kept to.
const LEAST: f64 = 2e-3;
/// The fewest corners a star has: three points.
const STAR_LEAST: usize = 6;
/// The most sides a polygon has: with more it's a circle drawn in
/// straight pieces, and no polygon to set the sides of.
const SIDES_MOST: usize = 30;

/// A regular polygon or a star, as an outline was found to be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Regular {
    pub center: Point,
    /// How far from the middle its corners are, a star's points, mm.
    pub radius: f64,
    /// Of a star, how far from the middle its notches are, mm. A
    /// polygon has none.
    pub inner: Option<f64>,
    /// How many sides a polygon has, or points a star.
    pub count: usize,
    /// Which way its first corner is from the middle, a star's first
    /// point, radians.
    pub turn: f64,
    /// Its corners go round the way angles grow.
    pub forward: bool,
    /// How far its corners are rounded, mm: 0 where they're sharp.
    pub rounded: f64,
}

impl Regular {
    /// How far in a star's notches are, as a share of how far out its
    /// points are.
    pub fn inner_share(&self) -> Option<f64> {
        self.inner.map(|inner| inner / self.radius)
    }

    /// The same shape with other sides, or points.
    pub fn with_count(self, count: usize) -> Regular {
        Regular {
            count: count.max(3),
            ..self
        }
    }

    /// The same star with its notches a share of the way out to its
    /// points. Nothing, of a polygon.
    pub fn with_inner_share(self, share: f64) -> Regular {
        Regular {
            inner: self.inner.map(|_| self.radius * share.clamp(0.01, 0.99)),
            ..self
        }
    }

    /// The polygon of a star's points: a corner where each point is, as
    /// far out, the first where its first is. A polygon is as it is.
    pub fn polygon(self) -> Regular {
        Regular { inner: None, ..self }
    }

    /// The star of a polygon's corners: a point where each corner is, as
    /// far out, the first where its first is, and its notches `share` of
    /// the way out to them. A star is as it is.
    pub fn starred(self, share: f64) -> Regular {
        Regular {
            inner: Some(self.inner.unwrap_or(self.radius * share.clamp(0.01, 0.99))),
            ..self
        }
    }

    /// Where its corners are, in the order they're drawn: a star's
    /// points and notches by turns, a point first.
    fn corners(&self) -> Vec<Point> {
        let (count, way) = (self.count.max(3), if self.forward { 1.0 } else { -1.0 });
        let n = if self.inner.is_some() { count * 2 } else { count };
        (0..n)
            .map(|i| {
                let far = match self.inner {
                    Some(inner) if i % 2 == 1 => inner,
                    _ => self.radius,
                };
                self.center + Point::from_angle(self.turn + way * TAU * i as f64 / n as f64) * far
            })
            .collect()
    }

    /// Its outline, its corners as round as they were.
    pub fn path(&self) -> Path {
        Path::polyline(&self.corners(), true).rounded_to(self.rounded)
    }
}

impl Path {
    /// The regular polygon or star the outline is, if it is one: one
    /// closed line of straight sides, whatever its corners are rounded
    /// by, its corners where a polygon's or a star's are.
    pub fn regular(&self) -> Option<Regular> {
        let [line] = self.subpaths.as_slice() else {
            return None;
        };
        if !line.closed {
            return None;
        }
        let rounded = (line.corners_at().iter())
            .map(|corner| corner.radius)
            .fold(0.0, f64::max);
        let sharp = line.sharpened();
        let mut corners = vec![sharp.start];
        for segment in &sharp.segments {
            let Segment::Line(to) = *segment else {
                return None;
            };
            corners.push(to);
        }
        // (A line drawn back to where it began has that point twice.)
        if corners.len() > 1 && corners[0].distance(corners[corners.len() - 1]) < LEAST {
            corners.pop();
        }
        let n = corners.len();
        if n < 3 {
            return None;
        }
        let center = corners.iter().fold(Point::ZERO, |sum, &p| sum + p) * (1.0 / n as f64);
        let far = |from: usize| {
            let those: Vec<f64> = (from..n).step_by(2).map(|i| corners[i].distance(center)).collect();
            those.iter().sum::<f64>() / those.len() as f64
        };
        let (even, odd) = (far(0), far(1));
        if even.min(odd) < LEAST {
            return None;
        }
        let near = even.max(odd) * NEAR + LEAST;
        let star = (even - odd).abs() > near;
        if (star && (n % 2 == 1 || n < STAR_LEAST)) || (!star && n > SIDES_MOST) {
            return None;
        }
        // A star's first point: the first corner, or the one after it
        // where the outline begins at a notch.
        let first = usize::from(star && odd > even);
        let from = corners[first] - center;
        let found = Regular {
            center,
            radius: even.max(odd),
            inner: star.then_some(even.min(odd)),
            count: if star { n / 2 } else { n },
            turn: from.y.atan2(from.x),
            forward: from.cross(corners[(first + 1) % n] - center) > 0.0,
            rounded,
        };
        // It's one where every corner is where that one's would be.
        (found.corners().iter())
            .enumerate()
            .all(|(i, at)| at.distance(corners[(first + i) % n]) <= near)
            .then_some(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Rect, Transform, pt};

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    /// The two outlines are the same, point for point.
    fn same(a: &Path, b: &Path) -> bool {
        let (a, b) = (&a.subpaths[0], &b.subpaths[0]);
        a.segments.len() == b.segments.len()
            && a.start.distance(b.start) < 1e-6
            && (a.segments.iter().zip(&b.segments)).all(|(a, b)| a.end().distance(b.end()) < 1e-6)
    }

    #[test]
    fn a_polygon_and_a_star_are_known_again_and_made_with_other_sides_and_points() {
        // A hexagon, as the Polygon tool draws it.
        let hexagon = Path::regular_polygon(pt(10.0, -4.0), 12.0, 6);
        let known = hexagon.regular().expect("a hexagon");
        assert_eq!((known.count, known.inner), (6, None));
        assert!(known.center.distance(pt(10.0, -4.0)) < 1e-6 && near(known.radius, 12.0));
        assert!(near(known.rounded, 0.0));
        // Made again as it is, it's the same outline.
        assert!(same(&known.path(), &hexagon));
        // With eight sides: about the same middle, as large, a corner
        // where the first was.
        let eight = known.with_count(8).path();
        let again = eight.regular().expect("an octagon");
        assert_eq!(again.count, 8);
        assert!(again.center.distance(known.center) < 1e-6 && near(again.radius, 12.0));
        let first = eight.subpaths[0].start;
        assert!(first.distance(hexagon.subpaths[0].start) < 1e-6, "{first:?}");

        // A star of five points, its notches half way out.
        let star = Path::star(pt(-3.0, 7.0), 20.0, 10.0, 5);
        let known = star.regular().expect("a star");
        assert_eq!(known.count, 5);
        assert!(near(known.radius, 20.0) && near(known.inner.unwrap(), 10.0));
        assert!(near(known.inner_share().unwrap(), 0.5));
        let seven = known.with_count(7).with_inner_share(0.3).path();
        let again = seven.regular().expect("a star of seven");
        assert_eq!(again.count, 7);
        assert!(near(again.radius, 20.0) && near(again.inner.unwrap(), 6.0));
        assert!(seven.subpaths[0].start.distance(star.subpaths[0].start) < 1e-6);
        // (A polygon has no notches to set.)
        assert_eq!(hexagon.regular().unwrap().with_inner_share(0.3).inner, None);

        // Moved, turned, made larger and flipped, it's known still, and
        // made again it lies where it lay.
        let by = Transform::translate(pt(30.0, -12.0))
            .then(Transform::rotate(0.7))
            .then(Transform::scale(1.5, -1.5));
        let moved = star.transformed(by);
        let known = moved.regular().expect("a star, wherever it is");
        assert_eq!(known.count, 5);
        assert!(near(known.radius, 30.0) && near(known.inner.unwrap(), 15.0));
        assert!(same(&known.path(), &moved));
        let six = known.with_count(6).path();
        assert!(six.subpaths[0].start.distance(moved.subpaths[0].start) < 1e-6);

        // With its corners rounded it's known too, and made again with
        // other sides its corners are as round.
        let round = hexagon.rounded_to(2.0);
        let known = round.regular().expect("a hexagon with round corners");
        assert_eq!(known.count, 6);
        assert!(
            near(known.radius, 12.0) && (known.rounded - 2.0).abs() < 1e-3,
            "{known:?}"
        );
        let five = known.with_count(5).path();
        let again = five.regular().expect("a pentagon with round corners");
        assert_eq!(again.count, 5);
        assert!((again.rounded - 2.0).abs() < 1e-3, "{again:?}");

        // What isn't one: a point moved, a shape stretched one way, a
        // box that's no square, a circle, an open line, two outlines.
        let mut bent = hexagon.clone();
        bent.subpaths[0].start += pt(0.0, -1.0);
        assert_eq!(bent.regular(), None);
        assert_eq!(hexagon.transformed(Transform::scale(1.2, 1.0)).regular(), None);
        assert_eq!(Path::rect(Rect::new(pt(0.0, 0.0), pt(20.0, 10.0))).regular(), None);
        assert_eq!(Path::circle(pt(0.0, 0.0), 5.0).regular(), None);
        let open = Path::polyline(&[pt(0.0, 0.0), pt(5.0, 0.0), pt(2.5, 4.0)], false);
        assert_eq!(open.regular(), None);
        let mut two = hexagon.clone();
        two.subpaths
            .extend(Path::regular_polygon(pt(10.0, -4.0), 4.0, 6).subpaths);
        assert_eq!(two.regular(), None);
        // (Nor a circle drawn in straight pieces, as a shape of the
        // gallery is.)
        assert_eq!(Path::regular_polygon(pt(0.0, 0.0), 20.0, 96).regular(), None);
        assert_eq!(
            Path::regular_polygon(pt(0.0, 0.0), 20.0, 30).regular().unwrap().count,
            30
        );
        // (A square is one: four sides.)
        let square = Path::rect(Rect::new(pt(0.0, 0.0), pt(10.0, 10.0)));
        assert_eq!(square.regular().map(|known| known.count), Some(4));
    }
}
