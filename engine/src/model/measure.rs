//! Measuring on the cloth: how far one place is from another and which
//! way, and the places of a design an end of the measure is taken to.
//! Measuring changes nothing of the design.

use crate::geom::{Point, pt};
use crate::model::Design;

/// A point is taken, within this much of the reach, before anywhere
/// along a line.
const POINT_FIRST: f64 = 1.0;

/// From one place on the cloth to another, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    pub from: Point,
    pub to: Point,
}

impl Measure {
    pub fn new(from: Point, to: Point) -> Measure {
        Measure { from, to }
    }

    /// How far it is from the one to the other, straight.
    pub fn distance(&self) -> f64 {
        self.from.distance(self.to)
    }

    /// Which way the other is from the one, degrees from level the way
    /// a clock's hands go (as an object's turn and a fill's rows are
    /// said): -180 to 180, and 0 where they're the one place. To the
    /// right is 0, and straight down the cloth 90.
    pub fn angle(&self) -> f64 {
        let way = self.to - self.from;
        if way.length_squared() < 1e-18 {
            return 0.0;
        }
        let degrees = way.angle().to_degrees();
        // (Level to the left is 180, not its other name.)
        if degrees <= -180.0 { 180.0 } else { degrees }
    }

    /// How far apart they are across the cloth.
    pub fn width(&self) -> f64 {
        (self.to.x - self.from.x).abs()
    }

    /// How far apart they are up and down it.
    pub fn height(&self) -> f64 {
        (self.to.y - self.from.y).abs()
    }
}

impl Design {
    /// The place an end of a measure at `at` is taken to, where there's
    /// one no further than `reach` from it: a point of an outline, the
    /// hoop's middle or one of its corners, before anywhere along an
    /// outline or a side of the hoop; and of each kind, the nearest.
    /// Of what's shown: not of what's hidden. None, with nothing that
    /// near.
    pub fn measure_at(&self, at: Point, reach: f64) -> Option<Point> {
        if !at.is_finite() || reach.is_nan() || reach < 0.0 {
            return None;
        }
        let (across, down) = (self.hoop.width / 2.0, self.hoop.height / 2.0);
        let corners = [
            pt(-across, -down),
            pt(across, -down),
            pt(across, down),
            pt(-across, down),
        ];
        let near: Vec<_> = (self.sewn())
            .filter(|object| object.bounds().inflated(reach).contains(at))
            .collect();
        let nearest = |places: &mut dyn Iterator<Item = Point>, within: f64| {
            places
                .map(|p| (p, p.distance(at)))
                .filter(|(_, far)| *far <= within)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(p, _)| p)
        };

        // Points: where each line starts and where each of its
        // stretches ends; and the hoop's.
        let mut points = (near.iter())
            .flat_map(|object| object.path.subpaths.iter())
            .flat_map(|line| std::iter::once(line.start).chain(line.segments.iter().map(|s| s.end())))
            .chain(std::iter::once(Point::ZERO))
            .chain(corners);
        if let Some(point) = nearest(&mut points, reach * POINT_FIRST) {
            return Some(point);
        }

        // Anywhere along a line, or along a side of the hoop.
        let sides = (0..4).map(|i| {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            let along = b - a;
            let t = match along.length_squared() {
                long if long > 1e-18 => ((at - a).dot(along) / long).clamp(0.0, 1.0),
                _ => 0.0,
            };
            a.lerp(b, t)
        });
        let mut along = (near.iter())
            .flat_map(|object| object.path.subpaths.iter())
            .filter_map(|line| line.nearest(at).map(|(_, p, _)| p))
            .chain(sides);
        nearest(&mut along, reach)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, Rect};
    use crate::model::{Color, FillStitch, Object, Stitch};

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn square() -> Object {
        Object::new(
            Path::rect(Rect::new(pt(10.0, 10.0), pt(30.0, 20.0))),
            Stitch::Fill(FillStitch::default()),
            Color::rgb(0x1D, 0x2F, 0x5F),
        )
    }

    #[test]
    fn a_measure_says_how_far_which_way_and_how_far_each_way() {
        let measure = Measure::new(pt(1.0, 2.0), pt(4.0, 6.0));
        assert!(near(measure.distance(), 5.0));
        assert!(near(measure.width(), 3.0) && near(measure.height(), 4.0));
        // The way a clock's hands go from level: down the cloth is 90.
        assert!(near(Measure::new(pt(0.0, 0.0), pt(5.0, 0.0)).angle(), 0.0));
        assert!(near(Measure::new(pt(0.0, 0.0), pt(0.0, 5.0)).angle(), 90.0));
        assert!(near(Measure::new(pt(0.0, 0.0), pt(5.0, -5.0)).angle(), -45.0));
        assert!(near(Measure::new(pt(0.0, 0.0), pt(-5.0, 0.0)).angle(), 180.0));
        // Backwards, it's as far, and each way as far.
        let back = Measure::new(measure.to, measure.from);
        assert!(near(back.distance(), 5.0) && near(back.width(), 3.0) && near(back.height(), 4.0));
        // Nowhere to nowhere is nothing, level.
        let none = Measure::new(pt(3.0, 3.0), pt(3.0, 3.0));
        assert!(near(none.distance(), 0.0) && near(none.angle(), 0.0));
    }

    #[test]
    fn an_end_is_taken_to_a_point_before_anywhere_along_a_line() {
        let mut design = Design::default();
        design.add(square());
        // Near a corner of the square: the corner.
        assert_eq!(design.measure_at(pt(10.4, 9.7), 1.0), Some(pt(10.0, 10.0)));
        // Along its top, away from the corners: the place on the top.
        let on = design.measure_at(pt(20.0, 10.6), 1.0).expect("along the top");
        assert!((on.x - 20.0).abs() < 1e-6 && near(on.y, 10.0), "{on:?}");
        // Further than the reach from everything: nowhere.
        assert_eq!(design.measure_at(pt(20.0, 15.0), 1.0), None);
        assert_eq!(design.measure_at(pt(-20.0, -20.0), 1.0), None);
        // No reach at all, and a place that isn't one.
        assert_eq!(design.measure_at(pt(20.0, 15.0), f64::NAN), None);
        assert_eq!(design.measure_at(pt(f64::NAN, 15.0), 1.0), None);
    }

    #[test]
    fn an_end_is_taken_to_the_hoop_too_and_not_to_whats_hidden() {
        let mut design = Design::default();
        let id = design.add(square());
        // The hoop's middle, a corner of it, and along a side.
        assert_eq!(design.measure_at(pt(0.3, -0.2), 1.0), Some(Point::ZERO));
        assert_eq!(design.measure_at(pt(49.6, 49.8), 1.0), Some(pt(50.0, 50.0)));
        let side = design.measure_at(pt(-49.5, 12.0), 1.0).expect("along the left side");
        assert!(near(side.x, -50.0) && (side.y - 12.0).abs() < 1e-6, "{side:?}");
        // Hidden, the square has nothing an end is taken to.
        design.object_mut(id).expect("the square").hidden = true;
        assert_eq!(design.measure_at(pt(10.4, 9.7), 1.0), None);
    }
}
