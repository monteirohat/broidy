//! The pen: a line drawn by hand, made into what an object is drawn by.
//!
//! A hand's line comes as the places the pen passed, unevenly spaced and
//! with the hand's tremor in them. It's spaced evenly and smoothed
//! ([`smoothed`]) before it's a line to sew along ([`line()`]), the outline
//! of an area ([`outline`]), or a satin column that's wider where the
//! pen pressed harder ([`column()`]).

use super::color::Color;
use super::design::{Design, Object, ObjectId};
use super::stitch::{SatinColumn, SatinStitch, Stitch};
use crate::geom::{Area, FLATTEN_TOLERANCE, FillRule, Fit, Path, Point, polyline};

/// One place of the pen's path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PenPoint {
    /// Where, mm.
    pub at: Point,
    /// How hard the pen pressed, 0 to 1: 1, of what can't tell (a mouse).
    pub pressure: f64,
}

impl PenPoint {
    pub fn new(at: Point, pressure: f64) -> PenPoint {
        PenPoint { at, pressure }
    }
}

/// How far apart the pen's path is spaced before it's smoothed, mm.
const STEP: f64 = 0.5;
/// How many times over it's smoothed.
const PASSES: usize = 3;
/// A line that ends this near where it began goes round an area as it
/// is, mm: its last point isn't a corner of its own.
const CLOSES: f64 = 0.5;
/// How far a manual stitch may cut a corner of the pen's path, mm.
const MANUAL_TOLERANCE: f64 = 0.15;
/// How narrow the lightest touch makes a satin that follows the pen's
/// pressure, as a share of its full width.
pub const LIGHTEST: f64 = 0.3;
/// The narrowest and the widest such a satin gets, mm: narrower isn't
/// sewn as a column, and wider is further than a stitch safely reaches.
pub const WIDTHS: (f64, f64) = (1.0, 12.0);
/// It has a rung this many points of its path apart (2 mm).
const RUNG_EVERY: usize = 4;
/// How far past the column's sides a rung reaches, mm.
const RUNG_PAST: f64 = 0.1;

/// The pen's path evenly spaced, with the hand's tremor taken out. Its
/// ends stay where the pen went down and came up. Nothing, of a tap (a
/// path with no length).
pub fn smoothed(pen: &[PenPoint]) -> Vec<PenPoint> {
    let pen: Vec<PenPoint> = pen
        .iter()
        .copied()
        .filter(|q| q.at.is_finite() && q.pressure.is_finite())
        .collect();
    let mut line = spaced(&pen, STEP);
    if line.len() < 3 {
        return line;
    }
    for _ in 0..PASSES {
        let before = line.clone();
        for i in 1..line.len() - 1 {
            let (a, b, c) = (before[i - 1], before[i], before[i + 1]);
            line[i] = PenPoint {
                at: (a.at + b.at * 2.0 + c.at) * 0.25,
                pressure: (a.pressure + b.pressure * 2.0 + c.pressure) * 0.25,
            };
        }
    }
    line
}

/// `pen` at places `step` apart along it, and its last place.
fn spaced(pen: &[PenPoint], step: f64) -> Vec<PenPoint> {
    let (Some(&first), Some(&last)) = (pen.first(), pen.last()) else {
        return Vec::new();
    };
    if pen.windows(2).map(|w| w[0].at.distance(w[1].at)).sum::<f64>() < 1e-6 {
        return Vec::new();
    }
    let mut out = vec![first];
    // How far along the stretch the next place is due.
    let mut due = step;
    for w in pen.windows(2) {
        let (a, b) = (w[0], w[1]);
        let length = a.at.distance(b.at);
        if length < 1e-9 {
            continue;
        }
        while due <= length {
            let t = due / length;
            out.push(PenPoint {
                at: a.at.lerp(b.at, t),
                pressure: a.pressure + (b.pressure - a.pressure) * t,
            });
            due += step;
        }
        due -= length;
    }
    match out.last() {
        // The end, and not a place a hair short of it.
        Some(q) if out.len() > 1 && q.at.distance(last.at) < step * 0.5 => {
            let n = out.len();
            out[n - 1] = last;
        }
        _ => out.push(last),
    }
    out
}

/// The line the pen drew, smoothed: what a running stitch, a blanket
/// stitch or a satin of one width is sewn along. None, of a tap.
pub fn line(pen: &[PenPoint]) -> Option<Path> {
    let places: Vec<Point> = smoothed(pen).iter().map(|q| q.at).collect();
    (places.len() >= 2).then(|| Path::polyline(&places, false))
}

/// What the pen went round, smoothed: the outline of an area, closed
/// straight back to where the pen went down. None, where it went round
/// nothing.
pub fn outline(pen: &[PenPoint]) -> Option<Path> {
    let mut ring: Vec<Point> = smoothed(pen).iter().map(|q| q.at).collect();
    if ring.len() > 3 && ring[0].distance(ring[ring.len() - 1]) < CLOSES {
        ring.pop();
    }
    if ring.len() < 3 || Area::from_rings(std::slice::from_ref(&ring), FillRule::NonZero).is_empty() {
        return None;
    }
    Some(Path::polyline(&ring, true))
}

/// A satin column along the pen's line, `width` mm wide where the pen
/// pressed hardest and narrower with a lighter touch (down to
/// [`LIGHTEST`] of it): the column's two sides, then a rung across them
/// every so far, where the stitch goes straight across as the pen was
/// held. Sewn with [`SatinColumn::Rails`]. None, of a tap.
pub fn column(pen: &[PenPoint], width: f64) -> Option<Path> {
    let line = smoothed(pen);
    let places: Vec<Point> = line.iter().map(|q| q.at).collect();
    let widths: Vec<f64> = line
        .iter()
        .map(|q| (width * (LIGHTEST + (1.0 - LIGHTEST) * q.pressure.clamp(0.0, 1.0))).clamp(WIDTHS.0, WIDTHS.1))
        .collect();
    let halves: Vec<f64> = widths.iter().map(|width| width * 0.5).collect();
    railed(&places, &halves, &halves)
}

/// A satin column along `line` that reaches `lefts[i]` mm to one side of
/// `line[i]` and `rights[i]` to the other: its two sides, then a rung
/// across them every so far (see [`column()`]). None, of less than a line.
pub(super) fn railed(line: &[Point], lefts: &[f64], rights: &[f64]) -> Option<Path> {
    let (a, b) = sides(line, lefts, rights)?;
    let mut path = Path::polyline(&a, false);
    path.subpaths.extend(Path::polyline(&b, false).subpaths);
    for i in (RUNG_EVERY..a.len().saturating_sub(1)).step_by(RUNG_EVERY) {
        let across = b[i] - a[i];
        if across.length() > 1e-6 {
            let past = across.normalized() * RUNG_PAST;
            path.subpaths.extend(Path::line(a[i] - past, b[i] + past).subpaths);
        }
    }
    Some(path)
}

/// What a brush `size` mm across covers, taken along the pen's line: the
/// outline of all it painted, in curves, round at its ends, with a hole
/// where the line went round one (filled by the even-odd rule). A tap
/// is a dot the size of the brush. None, of no pen at all.
pub fn blob(pen: &[PenPoint], size: f64) -> Option<Path> {
    let size = size.max(0.1);
    let places: Vec<Point> = smoothed(pen).iter().map(|q| q.at).collect();
    if places.len() < 2 {
        let dab = pen.iter().find(|q| q.at.is_finite())?;
        return Some(Path::circle(dab.at, size / 2.0));
    }
    let painted = Area::stroke(&[(places, false)], size);
    let outline = Fit::OUTLINE.outline(&painted);
    (!outline.is_empty()).then_some(outline)
}

/// A brush to paint with: how wide, and how much of the hand's tremor
/// it takes out of the line it's painted along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brush {
    /// How wide it paints, mm.
    pub size: f64,
    /// How far the line may be moved from where the hand went to
    /// steady it, mm.
    pub tolerance: f64,
    /// How many times over its tremor is taken out.
    pub passes: u32,
}

impl Brush {
    /// A brush `size` mm across that steadies the hand a little.
    pub fn new(size: f64) -> Brush {
        Brush {
            size,
            tolerance: 0.3,
            passes: 2,
        }
    }

    /// The brush taking out so much of the hand's tremor: none of it at
    /// 0, all it can at 1. `per_mm` is how many points of the screen a
    /// millimetre is where it's painted: a hand is steadied by what the
    /// eye sees, as much zoomed in as out.
    pub fn steadying(self, smoothness: f64, per_mm: f64) -> Brush {
        let share = if smoothness.is_finite() {
            smoothness.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let per_mm = if per_mm.is_finite() && per_mm > 1e-6 {
            per_mm
        } else {
            1.0
        };
        Brush {
            tolerance: (0.6 + 7.4 * share) / per_mm,
            passes: (share * 4.0).round() as u32,
            ..self
        }
    }

    /// What it covers, painted along the pen's line: the outline of it
    /// all, in curves, round at its ends, with a hole where the line went
    /// round one (filled by the even-odd rule). A tap is a dot the size
    /// of the brush. None, of no pen at all.
    pub fn paint(&self, pen: &[PenPoint]) -> Option<Path> {
        let size = if self.size.is_finite() { self.size.max(0.1) } else { 0.1 };
        let mut places: Vec<Point> = pen.iter().map(|q| q.at).filter(|at| at.is_finite()).collect();
        polyline::dedupe(&mut places, 1e-6);
        let mut line = places.clone();
        if places.len() >= 3 {
            // Steadied, then drawn as curves through what's left, its
            // sharp turns kept: those were meant.
            let fit = Fit {
                tolerance: self.tolerance.clamp(0.01, 10.0),
                corner: Some(60.0),
            };
            if let Some(curves) = fit.line(&steadied(&places, self.passes), false) {
                let smooth = curves.flatten(FLATTEN_TOLERANCE);
                if smooth.len() >= 2 {
                    line = smooth;
                }
            }
        }
        let painted = match line.as_slice() {
            [] => return None,
            [dab] => return Some(Path::circle(*dab, size / 2.0)),
            _ => Area::stroke(&[(line, false)], size),
        };
        let outline = Fit::OUTLINE.outline(&painted);
        (!outline.is_empty()).then_some(outline)
    }
}

/// A line with its tremor taken out, `passes` times over: each point
/// drawn towards the middle of its neighbours, but for its ends and
/// for a point where the line turns sharply.
fn steadied(line: &[Point], passes: u32) -> Vec<Point> {
    let n = line.len();
    let mut line = line.to_vec();
    if n < 3 {
        return line;
    }
    // (A turn this sharp is one that was meant.)
    let sharp = |a: Point, b: Point, c: Point| (b - a).normalized().dot((c - b).normalized()) < 0.5;
    for _ in 0..passes.min(16) {
        let before = line.clone();
        for i in 1..n - 1 {
            let (a, b, c) = (before[i - 1], before[i], before[i + 1]);
            if !sharp(a, b, c) {
                line[i] = (a + b * 2.0 + c) * 0.25;
            }
        }
    }
    line
}

/// Two outlines as one: round all that either goes round (each filled
/// by the even-odd rule, as [`blob`] draws them, and so is the answer).
/// What a brush adds to a shape it's painted onto.
pub fn joined(one: &Path, other: &Path) -> Path {
    let area = |path: &Path| Area::from_path(path, FillRule::EvenOdd, FLATTEN_TOLERANCE / 3.0);
    Fit::OUTLINE.outline(&area(one).union(&area(other)))
}

/// The two sides of a column along `line` that reaches `lefts[i]` to one
/// side of `line[i]` and `rights[i]` to the other, a point of each for
/// every point of the line.
fn sides(line: &[Point], lefts: &[f64], rights: &[f64]) -> Option<(Vec<Point>, Vec<Point>)> {
    let n = line.len();
    if n < 2 || lefts.len() != n || rights.len() != n {
        return None;
    }
    let toward = |i: usize, j: usize| (line[j] - line[i]).normalized();
    let (mut a, mut b) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for i in 0..n {
        let before = if i > 0 { toward(i - 1, i) } else { toward(0, 1) };
        let after = if i + 1 < n {
            toward(i, i + 1)
        } else {
            toward(n - 2, n - 1)
        };
        let mean = before + after;
        let along = if mean.length() < 1e-9 { after } else { mean.normalized() };
        // Wider at a bend, so the column keeps its width round it, but
        // not so wide that a sharp turn throws a spike.
        let miter = (1.0 / along.dot(after).abs().max(0.5)).min(2.0);
        let out = along.perp() * miter;
        a.push(line[i] + out * lefts[i]);
        b.push(line[i] - out * rights[i]);
    }
    Some((a, b))
}

impl Object {
    /// What the pen drew, sewn as `stitch`: an area's outline, of a
    /// stitch that covers an area, and otherwise the line itself (for
    /// manual stitches, its corners: the needle goes down at each).
    /// None, of a tap, or of an area that goes round nothing.
    pub fn drawn(pen: &[PenPoint], stitch: Stitch, thread: Color) -> Option<Object> {
        let path = if stitch.covers_area() {
            outline(pen)?
        } else if stitch == Stitch::Manual {
            let places: Vec<Point> = smoothed(pen).iter().map(|q| q.at).collect();
            let corners = polyline::simplify(&places, MANUAL_TOLERANCE);
            if corners.len() < 2 {
                return None;
            }
            Path::polyline(&corners, false)
        } else {
            line(pen)?
        };
        Some(Object::new(path, stitch, thread))
    }

    /// What a brush `size` mm across painted along the pen's line (see
    /// [`blob`]), sewn as `stitch`: an area, however thin the line. None,
    /// of no pen at all.
    pub fn brushed(pen: &[PenPoint], size: f64, stitch: Stitch, thread: Color) -> Option<Object> {
        let mut object = Object::new(blob(pen, size)?, stitch, thread);
        object.fill_rule = FillRule::EvenOdd;
        Some(object)
    }

    /// What the pen drew as a satin that's wider where it pressed
    /// harder (see [`column()`]): `satin`'s width is its width at the
    /// hardest, and its other settings are kept. None, of a tap.
    pub fn pressed(pen: &[PenPoint], satin: SatinStitch, thread: Color) -> Option<Object> {
        let path = column(pen, satin.width)?;
        let satin = SatinStitch {
            column: SatinColumn::Rails,
            ..satin
        };
        Some(Object::new(path, Stitch::Satin(satin), thread))
    }
}

impl Design {
    /// Paints with a brush along the pen's line (see [`Brush::paint`]).
    /// Painted onto fills of the same thread, the paint is
    /// one shape with them: the one sewn last grows to take in the
    /// paint and the others, which are gone. (Not onto lettering, nor
    /// what's hidden or locked.) Painted onto none, it's a new object
    /// sewn as `stitch`. The id of what was painted or grew; None, of no
    /// pen at all.
    pub fn brush(&mut self, pen: &[PenPoint], brush: &Brush, stitch: Stitch, thread: Color) -> Option<ObjectId> {
        let paint = brush.paint(pen)?;
        let mut whole = Area::from_path(&paint, FillRule::EvenOdd, FLATTEN_TOLERANCE / 3.0);
        // Each fill it takes in may reach another.
        let mut taken: Vec<ObjectId> = Vec::new();
        loop {
            let onto = self.objects.iter().find(|object| {
                !taken.contains(&object.id)
                    && matches!(object.stitch, Stitch::Fill(_))
                    && object.thread == thread
                    && object.lettering.is_none()
                    && self.is_sewn(object)
                    && !self.is_locked(object)
                    && !whole.intersection(&object.area()).is_empty()
            });
            let Some(onto) = onto else { break };
            whole = whole.union(&onto.area());
            taken.push(onto.id);
        }
        // The one in front of those it took in; or, with none, the paint alone.
        let Some(grown) = (self.objects.iter().rev())
            .find(|object| taken.contains(&object.id))
            .map(|object| object.id)
        else {
            let mut painted = Object::new(paint, stitch, thread);
            painted.fill_rule = FillRule::EvenOdd;
            return Some(self.add(painted));
        };
        for id in taken.into_iter().filter(|id| *id != grown) {
            self.remove(id);
        }
        let object = self.object_mut(grown)?;
        object.path = Fit::OUTLINE.outline(&whole);
        object.fill_rule = FillRule::EvenOdd;
        Some(grown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;
    use crate::model::{Design, FillStitch, RunStitch};

    const NAVY: Color = Color::rgb(0x1d, 0x2f, 0x5f);

    /// A wavy line `length` mm long, in `n` places.
    fn wave(n: usize, length: f64, pressure: impl Fn(f64) -> f64) -> Vec<PenPoint> {
        (0..n)
            .map(|i| {
                let t = i as f64 / (n - 1) as f64;
                PenPoint::new(pt(t * length, 5.0 * (t * 6.0).sin()), pressure(t))
            })
            .collect()
    }

    /// Round a circle `across` mm wide, back to where it began.
    fn round(across: f64) -> Vec<PenPoint> {
        (0..=360)
            .map(|i| PenPoint::new(Point::from_angle((i as f64).to_radians()) * (across / 2.0), 1.0))
            .collect()
    }

    fn points(path: &Path, k: usize) -> Vec<Point> {
        path.flatten(0.01)[k].points.clone()
    }

    #[test]
    fn paint_on_fills_of_its_thread_is_one_shape_with_them() {
        let across = |y: f64, from: f64, to: f64| -> Vec<PenPoint> {
            (0..=40)
                .map(|i| PenPoint::new(pt(from + (to - from) * i as f64 / 40.0, y), 1.0))
                .collect()
        };
        let fill = || Stitch::Fill(FillStitch::default());
        let brush = Brush::new(4.0);
        let mut design = Design::new("");
        // Two dabs apart, and one in another thread between them.
        let left = design.brush(&across(0.0, 0.0, 10.0), &brush, fill(), NAVY).unwrap();
        let right = design.brush(&across(0.0, 30.0, 40.0), &brush, fill(), NAVY).unwrap();
        let red = Color::rgb(200, 16, 46);
        let other = design.brush(&across(0.0, 18.0, 22.0), &brush, fill(), red).unwrap();
        assert_eq!(design.objects.len(), 3);
        // Paint across all three joins the two of its thread: the one
        // sewn last is what's left of them, and the other thread's stays.
        let grown = design.brush(&across(0.5, 5.0, 35.0), &brush, fill(), NAVY).unwrap();
        assert_eq!(grown, right);
        let left_there = design.object(left).is_some();
        assert!(!left_there && design.object(other).is_some());
        let round = design.object(grown).unwrap().bounds();
        assert!(round.min.x < -1.5 && round.max.x > 41.5, "{round:?}");
        // Paint clear of everything is a new object.
        let apart = design.brush(&across(20.0, 0.0, 10.0), &brush, fill(), NAVY).unwrap();
        assert!(apart != grown && design.objects.len() == 3);
        // What's locked isn't painted onto.
        design.object_mut(apart).unwrap().locked = true;
        let beside = design.brush(&across(21.0, 0.0, 10.0), &brush, fill(), NAVY).unwrap();
        assert!(beside != apart && design.objects.len() == 4);
        assert!(design.brush(&[], &brush, fill(), NAVY).is_none());
    }

    #[test]
    fn a_brush_steadies_the_hand_as_much_as_its_asked_to() {
        // A line that wavers 0.4 mm either side of level, 40 mm long.
        let shaky: Vec<PenPoint> = (0..=160)
            .map(|i| {
                let x = f64::from(i) * 0.25;
                PenPoint::new(pt(x, 0.4 * (x * std::f64::consts::TAU / 4.0).sin()), 1.0)
            })
            .collect();
        let tall = |brush: Brush| brush.paint(&shaky).unwrap().bounds().height();
        let rough = tall(Brush::new(4.0).steadying(0.0, 4.0));
        let smooth = tall(Brush::new(4.0).steadying(1.0, 4.0));
        // Not steadied, it's as tall as the brush and the wavering (and
        // more: its outline's curves are measured by their handles);
        // steadied all it can be, little more than the brush alone.
        assert!(rough > 4.7 && smooth < 4.5, "{rough} {smooth}");
        // The same hand is steadied less in millimetres zoomed in.
        let near = Brush::new(4.0).steadying(0.5, 20.0);
        let far = Brush::new(4.0).steadying(0.5, 2.0);
        assert!(near.tolerance < far.tolerance && near.passes == far.passes);
        // Its size is how wide it paints, and a tap is a dot of it.
        let line = [PenPoint::new(pt(0.0, 0.0), 1.0), PenPoint::new(pt(20.0, 0.0), 1.0)];
        let wide = Brush::new(10.0).paint(&line).unwrap().bounds();
        assert!(
            (wide.height() - 10.0).abs() < 0.5 && (wide.width() - 30.0).abs() < 0.8,
            "{wide:?}"
        );
        let dab = Brush::new(6.0).paint(&line[..1]).unwrap().bounds();
        assert!((dab.width() - 6.0).abs() < 0.05 && (dab.height() - 6.0).abs() < 0.05);
        assert!(Brush::new(6.0).paint(&[]).is_none());
    }

    #[test]
    fn a_line_is_spaced_evenly_between_where_the_pen_went_down_and_came_up() {
        let pen = wave(400, 60.0, |_| 1.0);
        let line = smoothed(&pen);
        assert_eq!((line[0], line[line.len() - 1]), (pen[0], pen[399]));
        let steps: Vec<f64> = line.windows(2).map(|w| w[0].at.distance(w[1].at)).collect();
        assert!(
            steps[..steps.len() - 1].iter().all(|d| (0.4..=0.55).contains(d)),
            "{steps:?}"
        );
        // The same line, as a path.
        let path = super::line(&pen).unwrap();
        assert_eq!(path.subpaths.len(), 1);
        assert!(!path.subpaths[0].closed);
        assert_eq!(points(&path, 0).len(), line.len());
    }

    #[test]
    fn a_shaky_hand_is_steadied() {
        // A straight line with a tremor of a fifth of a millimetre.
        let shaky: Vec<PenPoint> = (0..=300)
            .map(|i| PenPoint::new(pt(i as f64 * 0.1, if i % 2 == 0 { 0.2 } else { -0.2 }), 1.0))
            .collect();
        let line = smoothed(&shaky);
        let off = line[2..line.len() - 2].iter().map(|q| q.at.y.abs()).fold(0.0, f64::max);
        assert!(off < 0.05, "{off} mm off the line");
        // A corner the hand meant is still there, a little rounder.
        let corner: Vec<PenPoint> = (0..=100)
            .map(|i| {
                PenPoint::new(
                    if i <= 50 {
                        pt(i as f64 * 0.4, 0.0)
                    } else {
                        pt(20.0, (i - 50) as f64 * 0.4)
                    },
                    1.0,
                )
            })
            .collect();
        let nearest = smoothed(&corner)
            .iter()
            .map(|q| q.at.distance(pt(20.0, 0.0)))
            .fold(f64::MAX, f64::min);
        assert!(nearest < 0.5, "{nearest} mm inside the corner");
    }

    #[test]
    fn a_tap_draws_nothing() {
        let still = [PenPoint::new(pt(3.0, 4.0), 1.0); 5];
        for pen in [&still[..], &[]] {
            assert!(smoothed(pen).is_empty());
            assert!(line(pen).is_none() && outline(pen).is_none() && column(pen, 4.0).is_none());
            for stitch in [
                Stitch::Run(RunStitch::default()),
                Stitch::Fill(FillStitch::default()),
                Stitch::Manual,
            ] {
                assert!(Object::drawn(pen, stitch, NAVY).is_none());
            }
            assert!(Object::pressed(pen, SatinStitch::of_width(4.0), NAVY).is_none());
        }
        // A place that isn't one is left out.
        let mut pen = wave(50, 20.0, |_| 1.0);
        pen.insert(10, PenPoint::new(pt(f64::NAN, 0.0), 1.0));
        assert!(smoothed(&pen).iter().all(|q| q.at.is_finite()));
    }

    #[test]
    fn what_the_pen_went_round_is_an_area() {
        let path = outline(&round(30.0)).unwrap();
        assert!(path.subpaths[0].closed);
        // (Its last place, back on the first, isn't a corner of its own.)
        let ring = points(&path, 0);
        assert!(ring[0].distance(ring[ring.len() - 1]) > 0.3);
        let area = Area::from_path(&path, FillRule::NonZero, 0.01).area();
        assert!((area - 15.0 * 15.0 * std::f64::consts::PI).abs() < 5.0, "{area}");
        // A fill is drawn as the area, a running stitch as the line.
        let fill = Object::drawn(&round(30.0), Stitch::Fill(FillStitch::default()), NAVY).unwrap();
        assert!(fill.path.subpaths[0].closed && fill.thread == NAVY);
        let run = Object::drawn(&round(30.0), Stitch::Run(RunStitch::default()), NAVY).unwrap();
        assert!(!run.path.subpaths[0].closed);
        // A line straight there and back goes round nothing.
        let flat: Vec<PenPoint> = (0..=40)
            .map(|i| PenPoint::new(pt((20 - (i - 20i32).abs()) as f64, 0.0), 1.0))
            .collect();
        assert!(outline(&flat).is_none());
    }

    #[test]
    fn manual_stitches_go_down_at_the_corners_of_the_line() {
        let corner: Vec<PenPoint> = (0..=100)
            .map(|i| {
                PenPoint::new(
                    if i <= 50 {
                        pt(i as f64 * 0.4, 0.0)
                    } else {
                        pt(20.0, (i - 50) as f64 * 0.4)
                    },
                    1.0,
                )
            })
            .collect();
        let manual = Object::drawn(&corner, Stitch::Manual, NAVY).unwrap();
        let places = points(&manual.path, 0);
        assert!((3..=8).contains(&places.len()), "{} places", places.len());
        assert_eq!((places[0], places[places.len() - 1]), (pt(0.0, 0.0), pt(20.0, 20.0)));
    }

    #[test]
    fn a_lighter_touch_draws_a_narrower_column() {
        // Pressed hard for the first half, lightly for the second.
        let pen = wave(400, 60.0, |t| if t < 0.5 { 1.0 } else { 0.1 });
        let path = column(&pen, 4.0).unwrap();
        let (a, b) = (points(&path, 0), points(&path, 1));
        assert_eq!(a.len(), b.len());
        let wide = |from: f64, to: f64| {
            let across: Vec<f64> = (0..a.len())
                .filter(|&i| a[i].x >= from && a[i].x <= to)
                .map(|i| a[i].distance(b[i]))
                .collect();
            across.iter().sum::<f64>() / across.len() as f64
        };
        let (hard, light) = (wide(5.0, 20.0), wide(40.0, 55.0));
        assert!((3.9..=4.6).contains(&hard), "pressed hard: {hard} mm");
        assert!((1.4..=1.8).contains(&light), "pressed lightly: {light} mm");
        // A rung every two millimetres, each across both sides.
        let rungs = path.subpaths.len() - 2;
        assert!((25..=40).contains(&rungs), "{rungs} rungs");
        // Never narrower than sews as a column, nor wider than a stitch
        // reaches.
        for (width, pressure) in [(1.5, 0.0), (40.0, 1.0)] {
            let path = column(&wave(200, 40.0, |_| pressure), width).unwrap();
            let (a, b) = (points(&path, 0), points(&path, 1));
            let across: Vec<f64> = (0..a.len()).map(|i| a[i].distance(b[i])).collect();
            assert!(across.iter().all(|w| (0.99..=24.01).contains(w)));
            let mean = across.iter().sum::<f64>() / across.len() as f64;
            assert!((0.99..=14.5).contains(&mean), "{mean}");
        }
    }

    #[test]
    fn a_brush_paints_an_area_along_the_line() {
        use std::f64::consts::PI;
        // A line 40 mm long, painted 6 mm wide: round at its ends.
        let straight: Vec<PenPoint> = (0..=80).map(|i| PenPoint::new(pt(i as f64 * 0.5, 0.0), 1.0)).collect();
        let painted = blob(&straight, 6.0).unwrap();
        assert_eq!(painted.subpaths.len(), 1);
        assert!(painted.subpaths[0].closed && painted.subpaths[0].segments.len() <= 10);
        let area = Area::from_path(&painted, FillRule::EvenOdd, 0.01);
        assert!((area.area() - (40.0 * 6.0 + PI * 9.0)).abs() < 1.5, "{}", area.area());
        let bounds = painted.tight_bounds();
        assert!((bounds.width() - 46.0).abs() < 0.2 && (bounds.height() - 6.0).abs() < 0.2);
        // Round a ring: an outline outside and one inside.
        let ring = blob(&round(30.0), 4.0).unwrap();
        assert_eq!(ring.subpaths.len(), 2);
        let area = Area::from_path(&ring, FillRule::EvenOdd, 0.01).area();
        assert!((area - PI * (17.0 * 17.0 - 13.0 * 13.0)).abs() < 3.0, "{area}");
        // A tap is a dot; no pen, nothing.
        let dot = blob(&[PenPoint::new(pt(5.0, 5.0), 1.0)], 4.0).unwrap();
        assert!((Area::from_path(&dot, FillRule::EvenOdd, 0.01).area() - PI * 4.0).abs() < 0.1);
        assert!(blob(&[], 4.0).is_none());
        // As an object it's an area, whatever stitch it's given.
        let object = Object::brushed(&straight, 6.0, Stitch::Fill(FillStitch::default()), NAVY).unwrap();
        assert_eq!(object.fill_rule, FillRule::EvenOdd);
        assert!((object.area().area() - (240.0 + PI * 9.0)).abs() < 1.5);
        // Painted across itself, two strokes are one shape; apart, two.
        let across: Vec<PenPoint> = (0..=60)
            .map(|i| PenPoint::new(pt(20.0, -15.0 + i as f64 * 0.5), 1.0))
            .collect();
        let cross = joined(&painted, &blob(&across, 6.0).unwrap());
        assert_eq!(cross.subpaths.len(), 1);
        let area = Area::from_path(&cross, FillRule::EvenOdd, 0.01).area();
        assert!((area - (240.0 + 180.0 + 2.0 * PI * 9.0 - 36.0)).abs() < 2.5, "{area}");
        let far: Vec<PenPoint> = (0..=60)
            .map(|i| PenPoint::new(pt(80.0, -15.0 + i as f64 * 0.5), 1.0))
            .collect();
        assert_eq!(joined(&painted, &blob(&far, 6.0).unwrap()).subpaths.len(), 2);
    }

    #[test]
    fn a_pressed_satin_keeps_its_settings_and_is_sewn_between_its_sides() {
        let satin = SatinStitch {
            spacing: Some(0.5),
            ..SatinStitch::of_width(5.0)
        };
        let object = Object::pressed(&wave(300, 50.0, |t| 1.0 - t * 0.8), satin, NAVY).unwrap();
        let Stitch::Satin(kept) = &object.stitch else { panic!() };
        assert_eq!(
            (kept.column, kept.spacing, kept.width),
            (SatinColumn::Rails, Some(0.5), 5.0)
        );
    }
}
