//! A point (or a vector) on the cloth, in millimetres.

use serde::{Deserialize, Serialize};
use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

/// A position on the cloth, or the step between two of them. Millimetres;
/// x grows to the right and y grows downward, as on a screen.
///
/// Kept in a file as a pair: `[x, y]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "[f64; 2]", into = "[f64; 2]")]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl From<[f64; 2]> for Point {
    fn from(v: [f64; 2]) -> Self {
        Point { x: v[0], y: v[1] }
    }
}

impl From<Point> for [f64; 2] {
    fn from(p: Point) -> Self {
        [p.x, p.y]
    }
}

/// Shorthand for [`Point::new`].
pub const fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

impl Point {
    pub const ZERO: Point = Point { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    /// The unit vector at `radians` from the x axis.
    pub fn from_angle(radians: f64) -> Point {
        Point::new(radians.cos(), radians.sin())
    }

    pub fn dot(self, o: Point) -> f64 {
        self.x * o.x + self.y * o.y
    }

    /// The z of the cross product: positive when `o` is clockwise from
    /// `self` on screen (y down).
    pub fn cross(self, o: Point) -> f64 {
        self.x * o.y - self.y * o.x
    }

    pub fn length(self) -> f64 {
        self.x.hypot(self.y)
    }

    pub fn length_squared(self) -> f64 {
        self.x * self.x + self.y * self.y
    }

    pub fn distance(self, o: Point) -> f64 {
        (o - self).length()
    }

    /// The same direction at length 1; zero stays zero.
    pub fn normalized(self) -> Point {
        let len = self.length();
        if len > 1e-12 { self / len } else { Point::ZERO }
    }

    /// Turned a quarter turn: the normal of a direction.
    pub fn perp(self) -> Point {
        Point::new(-self.y, self.x)
    }

    /// The point `t` of the way from here to `o` (0 here, 1 there).
    pub fn lerp(self, o: Point, t: f64) -> Point {
        Point::new(self.x + (o.x - self.x) * t, self.y + (o.y - self.y) * t)
    }

    pub fn midpoint(self, o: Point) -> Point {
        self.lerp(o, 0.5)
    }

    /// Turned by `radians` about the origin.
    pub fn rotated(self, radians: f64) -> Point {
        let (s, c) = radians.sin_cos();
        Point::new(self.x * c - self.y * s, self.x * s + self.y * c)
    }

    /// The angle of this vector from the x axis, radians (−π to π).
    pub fn angle(self) -> f64 {
        self.y.atan2(self.x)
    }

    /// Where a line from `from` to this point ends when it's kept to the
    /// directions `step` radians apart, counted from the x axis: on the
    /// one nearest the way it was going, at the point of it nearest this
    /// one. (An eighth of a turn keeps it level, upright, or half way
    /// between.)
    pub fn kept_to_angles(self, from: Point, step: f64) -> Point {
        let way = self - from;
        if step <= 0.0 || way.length_squared() < 1e-18 {
            return self;
        }
        let steps = (way.angle() / step).round();
        let along = Point::new(1.0, 0.0).rotated(steps * step);
        // (Level and upright are exactly so, not to a rounding.)
        let along = Point::new(
            if along.x.abs() < 1e-12 { 0.0 } else { along.x },
            if along.y.abs() < 1e-12 { 0.0 } else { along.y },
        );
        from + along * way.dot(along)
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

impl Add for Point {
    type Output = Point;
    fn add(self, o: Point) -> Point {
        Point::new(self.x + o.x, self.y + o.y)
    }
}

impl AddAssign for Point {
    fn add_assign(&mut self, o: Point) {
        *self = *self + o;
    }
}

impl Sub for Point {
    type Output = Point;
    fn sub(self, o: Point) -> Point {
        Point::new(self.x - o.x, self.y - o.y)
    }
}

impl SubAssign for Point {
    fn sub_assign(&mut self, o: Point) {
        *self = *self - o;
    }
}

impl Mul<f64> for Point {
    type Output = Point;
    fn mul(self, k: f64) -> Point {
        Point::new(self.x * k, self.y * k)
    }
}

impl Div<f64> for Point {
    type Output = Point;
    fn div(self, k: f64) -> Point {
        Point::new(self.x / k, self.y / k)
    }
}

impl Neg for Point {
    type Output = Point;
    fn neg(self) -> Point {
        Point::new(-self.x, -self.y)
    }
}

/// The distance from `p` to the segment `a`–`b`, and how far along it the
/// nearest point is (0 at `a`, 1 at `b`).
pub fn distance_to_segment(p: Point, a: Point, b: Point) -> (f64, f64) {
    let ab = b - a;
    let len2 = ab.length_squared();
    let t = if len2 > 1e-18 {
        ((p - a).dot(ab) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.distance(a + ab * t), t)
}

/// Where segments `a0`–`a1` and `b0`–`b1` cross, as how far along each
/// (0 to 1). None when they're parallel or miss.
pub fn segment_intersection(a0: Point, a1: Point, b0: Point, b1: Point) -> Option<(f64, f64)> {
    let r = a1 - a0;
    let s = b1 - b0;
    let denom = r.cross(s);
    if denom.abs() < 1e-12 {
        return None;
    }
    let t = (b0 - a0).cross(s) / denom;
    let u = (b0 - a0).cross(r) / denom;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_kept_to_the_nearest_of_the_angles() {
        let eighth = std::f64::consts::FRAC_PI_4;
        let from = pt(10.0, 10.0);
        // Nearly level: level, as far along as it had gone.
        assert_eq!(pt(50.0, 16.0).kept_to_angles(from, eighth), pt(50.0, 10.0));
        assert_eq!(pt(-30.0, 4.0).kept_to_angles(from, eighth), pt(-30.0, 10.0));
        // Nearly upright: upright.
        assert_eq!(pt(13.0, -40.0).kept_to_angles(from, eighth), pt(10.0, -40.0));
        // Between the two: half way, at the point of it nearest.
        let end = pt(45.0, 48.0).kept_to_angles(from, eighth);
        assert!((end.x - 46.5).abs() < 1e-9 && (end.y - 46.5).abs() < 1e-9);
        let end = pt(-20.0, 42.0).kept_to_angles(from, eighth);
        assert!((end.x + 21.0).abs() < 1e-9 && (end.y - 41.0).abs() < 1e-9);
        // (Nowhere to go, and no angles to keep to, leave it be.)
        assert_eq!(from.kept_to_angles(from, eighth), from);
        assert_eq!(pt(50.0, 16.0).kept_to_angles(from, 0.0), pt(50.0, 16.0));
    }

    #[test]
    fn perp_is_a_quarter_turn() {
        let v = pt(1.0, 0.0).perp();
        assert!((v.x).abs() < 1e-12 && (v.y - 1.0).abs() < 1e-12);
    }

    #[test]
    fn segments_cross_in_the_middle() {
        let (t, u) = segment_intersection(pt(0.0, 0.0), pt(2.0, 2.0), pt(0.0, 2.0), pt(2.0, 0.0)).unwrap();
        assert!((t - 0.5).abs() < 1e-12 && (u - 0.5).abs() < 1e-12);
        assert!(segment_intersection(pt(0.0, 0.0), pt(1.0, 0.0), pt(0.0, 1.0), pt(1.0, 1.0)).is_none());
    }

    #[test]
    fn a_point_is_kept_as_a_pair() {
        let json = serde_json::to_string(&pt(1.5, -2.0)).unwrap();
        assert_eq!(json, "[1.5,-2.0]");
        assert_eq!(serde_json::from_str::<Point>(&json).unwrap(), pt(1.5, -2.0));
    }
}
