//! A path pulled out of shape: its corners dragged apart, its sides
//! drawn in or blown out, its line made rough or wavy, twisted about
//! its middle.

use super::corners::{CHORDS, heading, measured, reaching};
use super::fit::Fit;
use super::path::{Anchor, Path, Segment, Subpath};
use super::point::Point;
use super::transform::Rect;

/// A way of pulling a path out of shape. Millimetres and degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Distort {
    /// The four corners of the box round the path are put where these
    /// are (its top left, top right, bottom right and bottom left) and
    /// everything in the box goes with them.
    Free { corners: [Point; 4] },
    /// Each side drawn in towards the middle of the box (less than
    /// none, down to −2) or blown out from it (more, up to 2), its ends
    /// where they were: at −1 a side's curve is pulled right to the
    /// middle.
    PuckerBloat { amount: f64 },
    /// The line made rough: `detail` points to the centimetre along it,
    /// each put up to `size` from where it was, any way. `smooth`: a
    /// curve through them, and not straight lines between. The same
    /// `seed` roughens the same way again.
    Roughen {
        size: f64,
        detail: f64,
        smooth: bool,
        seed: u64,
    },
    /// Each point moved by chance, up to `across` to either side and up
    /// to `down` up or down: the points on the line (`anchors`), the
    /// handles the curves come in to them by (`handles_in`) and the ones
    /// they leave by (`handles_out`).
    Tweak {
        across: f64,
        down: f64,
        anchors: bool,
        handles_in: bool,
        handles_out: bool,
        seed: u64,
    },
    /// Turned about the middle of the box: by `angle` at the middle and
    /// by less and less towards the box's corners, which stay.
    Twist { angle: f64 },
    /// Each of the line's segments made to go from side to side of
    /// where it ran, `ridges` times, `size` to either side. `smooth`: in
    /// waves, and not in points.
    ZigZag { size: f64, ridges: usize, smooth: bool },
}

/// The most points a centimetre is roughened by, and the most ridges a
/// segment is given.
const MOST_DETAIL: f64 = 40.0;
const MOST_RIDGES: usize = 100;
/// How far apart a line's points are looked at to twist it, mm, and how
/// near the curves fitted to them keep.
const TWIST_STEP: f64 = 0.5;
const TWIST_FIT: Fit = Fit {
    tolerance: 0.04,
    corner: Some(40.0),
};

/// A small source of numbers by chance, the same from the same seed.
struct Chance(u64);

impl Chance {
    /// From −1 to 1.
    fn next(&mut self) -> f64 {
        // (SplitMix64.)
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }
}

/// A segment as a cubic curve that draws the same line.
fn cubic(segment: &Segment, from: Point) -> (Point, Point, Point) {
    match *segment {
        Segment::Line(p) => (from.lerp(p, 1.0 / 3.0), from.lerp(p, 2.0 / 3.0), p),
        Segment::Quad(c, p) => (from.lerp(c, 2.0 / 3.0), p.lerp(c, 2.0 / 3.0), p),
        Segment::Cubic(c1, c2, p) => (c1, c2, p),
    }
}

impl Subpath {
    fn mapped(&self, f: impl Fn(Point) -> Point) -> Subpath {
        Subpath {
            start: f(self.start),
            segments: self.segments.iter().map(|s| s.map(&f)).collect(),
            closed: self.closed,
        }
    }

    /// The points of the line `along` each of its segments finds: its
    /// own first, then what `along` adds for each segment (given the
    /// segment, where it starts, and its number), then that segment's
    /// end. A closed one's start isn't said again at the end.
    fn points(&self, mut along: impl FnMut(&Segment, Point, &mut Vec<Point>)) -> Vec<Point> {
        let segments = self.round();
        let mut points = vec![self.start];
        for (i, segment) in segments.iter().enumerate() {
            let from = self.from(&segments, i);
            along(segment, from, &mut points);
            points.push(segment.end());
        }
        if self.closed && points.len() > 1 {
            points.pop();
        }
        points
    }

    /// A line through `points`: straight from each to the next, or
    /// smoothly through them all.
    fn drawn(points: &[Point], closed: bool, smooth: bool) -> Option<Subpath> {
        if smooth {
            let anchors: Vec<Anchor> = points.iter().map(|&at| Anchor { at, corner: false }).collect();
            Subpath::through(&anchors, closed)
        } else {
            Subpath::polyline(points, closed)
        }
    }

    fn distorted(&self, how: &Distort, frame: Rect) -> Option<Subpath> {
        if self.segments.is_empty() {
            return Some(self.clone());
        }
        let middle = frame.center();
        let segments = self.round();
        match *how {
            Distort::Free { corners } => {
                let share = |at: f64, from: f64, size: f64| if size > 1e-9 { (at - from) / size } else { 0.5 };
                Some(self.mapped(|p| {
                    let u = share(p.x, frame.min.x, frame.width());
                    let v = share(p.y, frame.min.y, frame.height());
                    corners[0].lerp(corners[1], u).lerp(corners[3].lerp(corners[2], u), v)
                }))
            }
            Distort::PuckerBloat { amount } => {
                let by = amount.clamp(-2.0, 2.0);
                let blown = |p: Point| p + (p - middle) * by;
                let mut from = self.start;
                let curved = segments.iter().map(|segment| {
                    let to = segment.end();
                    let curve = Segment::Cubic(blown(from), blown(to), to);
                    from = to;
                    curve
                });
                Some(Subpath {
                    start: self.start,
                    segments: curved.collect(),
                    closed: self.closed,
                })
            }
            Distort::Roughen {
                size,
                detail,
                smooth,
                seed,
            } => {
                let apart = 10.0 / detail.clamp(0.1, MOST_DETAIL);
                let mut points = self.points(|segment, from, points| {
                    let along = measured(segment, from);
                    let parts = (along[CHORDS] / apart).round().max(1.0) as usize;
                    for k in 1..parts {
                        let t = reaching(&along, along[CHORDS] * k as f64 / parts as f64);
                        points.push(segment.at(from, t));
                    }
                });
                let mut chance = Chance(seed);
                for p in &mut points {
                    let way = Point::from_angle(chance.next() * std::f64::consts::PI);
                    *p += way * (size.max(0.0) * chance.next().abs());
                }
                Subpath::drawn(&points, self.closed, smooth)
            }
            Distort::Tweak {
                across,
                down,
                anchors,
                handles_in,
                handles_out,
                seed,
            } => {
                let mut chance = Chance(seed);
                let mut moved = |does: bool| {
                    // (Drawn whether it's used or not, so one choice
                    // doesn't change what chance the others get.)
                    let by = Point::new(chance.next() * across, chance.next() * down);
                    if does { by } else { Point::ZERO }
                };
                let n = segments.len();
                // Where each of the line's points goes: a closed one's
                // last is its first.
                let ends: Vec<Point> = (0..=n)
                    .map(|i| if i == 0 { self.start } else { segments[i - 1].end() })
                    .collect();
                let mut to: Vec<Point> = ends.iter().map(|&p| p + moved(anchors)).collect();
                if self.closed {
                    to[n] = to[0];
                }
                let tweaked = segments.iter().enumerate().map(|(i, segment)| {
                    let (out, into) = (moved(handles_out), moved(handles_in));
                    match segment {
                        Segment::Line(_) => Segment::Line(to[i + 1]),
                        _ => {
                            let (c1, c2, _) = cubic(segment, ends[i]);
                            Segment::Cubic(c1 + out, c2 + into, to[i + 1])
                        }
                    }
                });
                Some(Subpath {
                    start: to[0],
                    segments: tweaked.collect(),
                    closed: self.closed,
                })
            }
            Distort::Twist { angle } => {
                let reach = (frame.max - middle).length();
                if reach < 1e-9 || angle.abs() < 1e-9 {
                    return Some(self.clone());
                }
                let mut points = self.points(|segment, from, points| {
                    let along = measured(segment, from);
                    let parts = (along[CHORDS] / TWIST_STEP).ceil().clamp(1.0, 4096.0) as usize;
                    for k in 1..parts {
                        let t = reaching(&along, along[CHORDS] * k as f64 / parts as f64);
                        points.push(segment.at(from, t));
                    }
                });
                for p in &mut points {
                    let out = *p - middle;
                    let less = (1.0 - out.length() / reach).clamp(0.0, 1.0);
                    *p = middle + out.rotated(angle.to_radians() * less);
                }
                TWIST_FIT.line(&points, self.closed)
            }
            Distort::ZigZag { size, ridges, smooth } => {
                let ridges = ridges.min(MOST_RIDGES);
                let mut side = 1.0;
                let points = self.points(|segment, from, points| {
                    let along = measured(segment, from);
                    for k in 1..=ridges {
                        let t = reaching(&along, along[CHORDS] * k as f64 / (ridges + 1) as f64);
                        points.push(segment.at(from, t) + heading(segment, from, t).perp() * (size * side));
                        side = -side;
                    }
                });
                Subpath::drawn(&points, self.closed, smooth)
            }
        }
    }
}

impl Path {
    /// The path pulled out of shape (see [`Distort`]). `frame`: the box
    /// it's done in, which says where the middle and the corners are;
    /// None, the box round the path itself. (Several paths distorted
    /// together are given the box round them all.)
    pub fn distorted(&self, how: &Distort, frame: Option<Rect>) -> Path {
        let frame = frame.unwrap_or_else(|| self.tight_bounds());
        if frame.is_empty() {
            return self.clone();
        }
        Path {
            subpaths: self.subpaths.iter().filter_map(|s| s.distorted(how, frame)).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Area, FLATTEN_TOLERANCE, FillRule, polyline, pt};

    fn square() -> Path {
        Path::rect(Rect::new(pt(-10.0, -10.0), pt(10.0, 10.0)))
    }

    fn area(path: &Path) -> f64 {
        Area::from_path(path, FillRule::NonZero, 0.005).area()
    }

    fn long(path: &Path) -> f64 {
        let flat = path.flatten(FLATTEN_TOLERANCE);
        flat.iter()
            .map(|f| polyline::length(&polyline::closed(&f.points)))
            .sum()
    }

    #[test]
    fn a_box_goes_where_its_corners_are_dragged() {
        let corners = [pt(-5.0, -10.0), pt(5.0, -10.0), pt(10.0, 10.0), pt(-10.0, 10.0)];
        let trapeze = square().distorted(&Distort::Free { corners }, None);
        assert!((area(&trapeze) - 300.0).abs() < 1e-6);
        // In a box of its own, half the size, the path is half the box.
        let frame = Rect::new(pt(-10.0, -10.0), pt(30.0, 10.0));
        let half = square().distorted(&Distort::Free { corners }, Some(frame));
        assert!(half.tight_bounds().max.x <= 0.0 + 1e-9);
    }

    #[test]
    fn sides_are_drawn_in_or_blown_out_between_corners_that_stay() {
        let square = square();
        let puckered = square.distorted(&Distort::PuckerBloat { amount: -0.5 }, None);
        let bloated = square.distorted(&Distort::PuckerBloat { amount: 0.5 }, None);
        assert!(area(&puckered) < 300.0 && area(&bloated) > 500.0);
        assert_eq!(puckered.subpaths[0].start, square.subpaths[0].start);
        for path in [&puckered, &bloated] {
            let ends: Vec<Point> = path.subpaths[0].segments.iter().map(Segment::end).collect();
            assert_eq!(
                ends,
                vec![pt(10.0, -10.0), pt(10.0, 10.0), pt(-10.0, 10.0), pt(-10.0, -10.0)]
            );
        }
        let same = square.distorted(&Distort::PuckerBloat { amount: 0.0 }, None);
        assert!((area(&same) - 400.0).abs() < 1e-6);
    }

    #[test]
    fn a_rough_line_keeps_near_where_it_ran_and_is_the_same_from_the_same_seed() {
        let square = square();
        let how = |seed| Distort::Roughen {
            size: 1.0,
            detail: 10.0,
            smooth: false,
            seed,
        };
        let rough = square.distorted(&how(7), None);
        assert_eq!(rough, square.distorted(&how(7), None));
        assert_ne!(rough, square.distorted(&how(8), None));
        // A point every millimetre of the 80 round.
        assert_eq!(rough.subpaths[0].segments.len(), 79);
        assert!(long(&rough) > 85.0);
        let within = square.bounds().inflated(1.0 + 1e-9);
        assert!(rough.flatten(0.01)[0].points.iter().all(|&p| within.contains(p)));
        let smooth = Distort::Roughen {
            size: 1.0,
            detail: 10.0,
            smooth: true,
            seed: 7,
        };
        let curved = &square.distorted(&smooth, None).subpaths[0];
        assert!(curved.segments.iter().all(|s| matches!(s, Segment::Cubic(..))));
    }

    #[test]
    fn points_and_handles_are_tweaked_each_or_not() {
        let circle = Path::circle(Point::ZERO, 10.0);
        let how = |anchors, handles| Distort::Tweak {
            across: 2.0,
            down: 1.0,
            anchors,
            handles_in: handles,
            handles_out: handles,
            seed: 3,
        };
        let ends = |path: &Path| -> Vec<Point> { path.subpaths[0].segments.iter().map(Segment::end).collect() };
        assert_eq!(circle.distorted(&how(false, false), None), circle);
        let handles = circle.distorted(&how(false, true), None);
        assert_eq!(ends(&handles), ends(&circle));
        assert_ne!(handles, circle);
        let anchors = circle.distorted(&how(true, false), None);
        let (was, is) = (ends(&circle), ends(&anchors));
        assert!(
            was.iter()
                .zip(&is)
                .all(|(a, b)| a != b && (a.x - b.x).abs() <= 2.0 && (a.y - b.y).abs() <= 1.0)
        );
        // Still closed where it starts.
        assert_eq!(anchors.subpaths[0].start, *is.last().unwrap());
    }

    #[test]
    fn a_twist_turns_the_middle_and_leaves_the_corners() {
        let cross = {
            let mut path = Path::line(pt(-10.0, 0.0), pt(10.0, 0.0));
            path.subpaths
                .extend(Path::line(pt(-10.0, -10.0), pt(-10.0, 10.0)).subpaths);
            path
        };
        let frame = Rect::new(pt(-10.0, -10.0), pt(10.0, 10.0));
        let twisted = cross.distorted(&Distort::Twist { angle: 90.0 }, Some(frame));
        // The line through the middle still goes through it, an S now,
        // longer than it was.
        let across = &twisted.subpaths[0];
        let near = across.nearest(Point::ZERO).unwrap();
        assert!(near.2 < 0.05, "{}", near.2);
        let s = Path {
            subpaths: vec![across.clone()],
        };
        assert!(long(&s) > 22.0, "{}", long(&s));
        // The side through two corners has them where they were.
        let side = &twisted.subpaths[1];
        assert!(side.start.distance(pt(-10.0, -10.0)) < 1e-9 && side.end().distance(pt(-10.0, 10.0)) < 1e-9);
    }

    #[test]
    fn a_line_zigzags_from_side_to_side_of_itself() {
        let line = Path::line(pt(0.0, 0.0), pt(30.0, 0.0));
        let how = |smooth| Distort::ZigZag {
            size: 2.0,
            ridges: 5,
            smooth,
        };
        let points = line.distorted(&how(false), None).flatten(0.01)[0].points.clone();
        let heights: Vec<f64> = points.iter().map(|p| p.y).collect();
        assert_eq!(heights, vec![0.0, 2.0, -2.0, 2.0, -2.0, 2.0, 0.0]);
        assert!((points[1].x - 5.0).abs() < 1e-6);
        let waves = line.distorted(&how(true), None);
        let bounds = waves.tight_bounds();
        assert!(bounds.height() >= 4.0 && bounds.height() < 5.5, "{}", bounds.height());
        // A square's zigzag goes on round it without missing a beat.
        let round = square().distorted(&how(false), None);
        assert_eq!(round.subpaths[0].flatten(0.01).len(), 24);
    }
}
