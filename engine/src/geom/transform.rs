//! Affine transforms and bounding boxes.

use super::point::{Point, pt};
use serde::{Deserialize, Serialize};

/// An affine transform: `x' = a·x + c·y + e`, `y' = b·x + d·y + f` (the
/// order SVG's `matrix(a b c d e f)` uses).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "[f64; 6]", into = "[f64; 6]")]
pub struct Transform {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl From<[f64; 6]> for Transform {
    fn from(m: [f64; 6]) -> Self {
        Transform {
            a: m[0],
            b: m[1],
            c: m[2],
            d: m[3],
            e: m[4],
            f: m[5],
        }
    }
}

impl From<Transform> for [f64; 6] {
    fn from(t: Transform) -> Self {
        [t.a, t.b, t.c, t.d, t.e, t.f]
    }
}

impl Default for Transform {
    fn default() -> Self {
        Transform::IDENTITY
    }
}

impl Transform {
    pub const IDENTITY: Transform = Transform {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    pub fn translate(by: Point) -> Transform {
        Transform {
            e: by.x,
            f: by.y,
            ..Transform::IDENTITY
        }
    }

    pub fn scale(sx: f64, sy: f64) -> Transform {
        Transform {
            a: sx,
            d: sy,
            ..Transform::IDENTITY
        }
    }

    /// A turn by `radians` about the origin (clockwise on screen for a
    /// positive angle, y being down).
    pub fn rotate(radians: f64) -> Transform {
        let (s, c) = radians.sin_cos();
        Transform {
            a: c,
            b: s,
            c: -s,
            d: c,
            e: 0.0,
            f: 0.0,
        }
    }

    /// The same transform about `center` instead of the origin.
    pub fn about(self, center: Point) -> Transform {
        Transform::translate(center)
            .then_first(self)
            .then_first(Transform::translate(-center))
    }

    /// `self ∘ first`: `first` is applied to a point, then `self`.
    pub fn then_first(self, first: Transform) -> Transform {
        Transform {
            a: self.a * first.a + self.c * first.b,
            b: self.b * first.a + self.d * first.b,
            c: self.a * first.c + self.c * first.d,
            d: self.b * first.c + self.d * first.d,
            e: self.a * first.e + self.c * first.f + self.e,
            f: self.b * first.e + self.d * first.f + self.f,
        }
    }

    /// `self` is applied to a point, then `next`.
    pub fn then(self, next: Transform) -> Transform {
        next.then_first(self)
    }

    pub fn apply(self, p: Point) -> Point {
        pt(
            self.a * p.x + self.c * p.y + self.e,
            self.b * p.x + self.d * p.y + self.f,
        )
    }

    /// Applied to a direction: the translation is left out.
    pub fn apply_vector(self, v: Point) -> Point {
        pt(self.a * v.x + self.c * v.y, self.b * v.x + self.d * v.y)
    }

    pub fn determinant(self) -> f64 {
        self.a * self.d - self.b * self.c
    }

    /// The transform that undoes this one; None when it flattens the
    /// plane to a line or a point.
    pub fn inverse(self) -> Option<Transform> {
        let det = self.determinant();
        if det.abs() < 1e-14 {
            return None;
        }
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Some(Transform {
            a,
            b,
            c,
            d,
            e: -(a * self.e + c * self.f),
            f: -(b * self.e + d * self.f),
        })
    }

    /// How much lengths grow under this transform, on average (the square
    /// root of how much areas do).
    pub fn mean_scale(self) -> f64 {
        self.determinant().abs().sqrt()
    }
}

/// A box with sides along the axes. Empty until a point is added.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub min: Point,
    pub max: Point,
}

impl Default for Rect {
    fn default() -> Self {
        Rect::EMPTY
    }
}

impl Rect {
    pub const EMPTY: Rect = Rect {
        min: pt(f64::INFINITY, f64::INFINITY),
        max: pt(f64::NEG_INFINITY, f64::NEG_INFINITY),
    };

    pub fn new(min: Point, max: Point) -> Rect {
        Rect { min, max }
    }

    /// The box `width` × `height` centred on `center`.
    pub fn centered(center: Point, width: f64, height: f64) -> Rect {
        let half = pt(width / 2.0, height / 2.0);
        Rect {
            min: center - half,
            max: center + half,
        }
    }

    pub fn of(points: &[Point]) -> Rect {
        let mut r = Rect::EMPTY;
        for &p in points {
            r.add(p);
        }
        r
    }

    pub fn add(&mut self, p: Point) {
        self.min = pt(self.min.x.min(p.x), self.min.y.min(p.y));
        self.max = pt(self.max.x.max(p.x), self.max.y.max(p.y));
    }

    pub fn union(self, o: Rect) -> Rect {
        if o.is_empty() {
            return self;
        }
        let mut r = self;
        r.add(o.min);
        r.add(o.max);
        r
    }

    pub fn is_empty(&self) -> bool {
        self.min.x > self.max.x || self.min.y > self.max.y
    }

    pub fn width(&self) -> f64 {
        if self.is_empty() { 0.0 } else { self.max.x - self.min.x }
    }

    pub fn height(&self) -> f64 {
        if self.is_empty() { 0.0 } else { self.max.y - self.min.y }
    }

    pub fn center(&self) -> Point {
        if self.is_empty() {
            Point::ZERO
        } else {
            self.min.midpoint(self.max)
        }
    }

    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }

    /// Whether `o` lies wholly inside.
    pub fn contains_rect(&self, o: &Rect) -> bool {
        o.is_empty() || (self.contains(o.min) && self.contains(o.max))
    }

    pub fn intersects(&self, o: &Rect) -> bool {
        !self.is_empty()
            && !o.is_empty()
            && self.min.x <= o.max.x
            && o.min.x <= self.max.x
            && self.min.y <= o.max.y
            && o.min.y <= self.max.y
    }

    /// Grown by `by` on every side (shrunk when negative).
    pub fn inflated(&self, by: f64) -> Rect {
        if self.is_empty() {
            return *self;
        }
        Rect {
            min: self.min - pt(by, by),
            max: self.max + pt(by, by),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Point, b: Point) -> bool {
        a.distance(b) < 1e-9
    }

    #[test]
    fn inverse_undoes() {
        let t = Transform::rotate(0.7)
            .then(Transform::scale(2.0, 3.0))
            .then(Transform::translate(pt(5.0, -1.0)));
        let p = pt(3.0, 4.0);
        assert!(close(t.inverse().unwrap().apply(t.apply(p)), p));
        assert!(Transform::scale(0.0, 1.0).inverse().is_none());
    }

    #[test]
    fn about_keeps_the_center() {
        let c = pt(10.0, 20.0);
        let t = Transform::rotate(1.0).about(c);
        assert!(close(t.apply(c), c));
        assert!(close(
            Transform::rotate(std::f64::consts::FRAC_PI_2).apply(pt(1.0, 0.0)),
            pt(0.0, 1.0)
        ));
    }

    #[test]
    fn then_runs_in_reading_order() {
        let t = Transform::translate(pt(1.0, 0.0)).then(Transform::scale(2.0, 2.0));
        assert!(close(t.apply(pt(1.0, 1.0)), pt(4.0, 2.0)));
    }

    #[test]
    fn rect_grows_and_tests() {
        let r = Rect::of(&[pt(0.0, 0.0), pt(4.0, 2.0)]);
        assert_eq!((r.width(), r.height()), (4.0, 2.0));
        assert!(r.contains(pt(2.0, 1.0)) && !r.contains(pt(5.0, 1.0)));
        assert!(Rect::EMPTY.is_empty() && Rect::EMPTY.width() == 0.0);
        assert!(r.intersects(&Rect::centered(pt(4.0, 2.0), 1.0, 1.0)));
    }
}
