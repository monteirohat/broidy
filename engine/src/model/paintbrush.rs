//! The paintbrush: a line drawn by hand, sewn in the style of a brush.
//!
//! A painting program's brushes come in a few families: tips that are
//! solid (round, or a flat nib held at an angle), tips with a soft edge,
//! dry bristles, spatter, and figures stamped along the stroke (stars,
//! hearts, leaves, blades of grass). Thread has no soft edge and no gray,
//! so each family is made of the stitches that look most like it: a satin
//! whose width says how the brush was pressed or held, a satin whose
//! stitches end unevenly, lines of running stitch side by side, a running
//! stitch that wanders, and figures in running stitch joined along the
//! stroke so the whole is one length of thread.
//!
//! What's made is an ordinary object, a satin or a running stitch, to be
//! set and reshaped as any other is.

use super::color::Color;
use super::design::Object;
use super::pen::{self, PenPoint};
use super::stitch::{RunStitch, SatinColumn, SatinStitch, Stitch};
use crate::geom::{Path, Point, pt};

/// How a paintbrush's stroke is sewn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BrushStyle {
    /// A satin as wide as the brush all along.
    #[default]
    Round,
    /// A satin that swells from a thin start and thins again to its end,
    /// as a pointed brush pressed and lifted.
    Tapered,
    /// A satin as a flat nib held at an angle draws: wide across the nib,
    /// thin along it.
    Calligraphy,
    /// A satin whose stitches end unevenly: a soft edge.
    Feathered,
    /// Lines of running stitch side by side, uneven as a dry brush's hairs.
    Bristles,
    /// A running stitch that wanders from side to side of the stroke.
    Scribble,
    /// Blades of grass standing on the stroke, each a stitch.
    Grass,
    /// Stars, hearts or leaves drawn in running stitch along the stroke.
    Stars,
    Hearts,
    Leaves,
}

impl BrushStyle {
    pub const ALL: [BrushStyle; 10] = [
        BrushStyle::Round,
        BrushStyle::Tapered,
        BrushStyle::Calligraphy,
        BrushStyle::Feathered,
        BrushStyle::Bristles,
        BrushStyle::Scribble,
        BrushStyle::Grass,
        BrushStyle::Stars,
        BrushStyle::Hearts,
        BrushStyle::Leaves,
    ];

    /// What it goes by where it's kept or asked for by name.
    pub fn id(self) -> &'static str {
        match self {
            BrushStyle::Round => "round",
            BrushStyle::Tapered => "tapered",
            BrushStyle::Calligraphy => "calligraphy",
            BrushStyle::Feathered => "feathered",
            BrushStyle::Bristles => "bristles",
            BrushStyle::Scribble => "scribble",
            BrushStyle::Grass => "grass",
            BrushStyle::Stars => "stars",
            BrushStyle::Hearts => "hearts",
            BrushStyle::Leaves => "leaves",
        }
    }

    /// The style that goes by `id`.
    pub fn of_id(id: &str) -> Option<BrushStyle> {
        BrushStyle::ALL.into_iter().find(|style| style.id() == id)
    }

    /// Whether it stamps figures along the stroke: a tap leaves one.
    pub fn stamps(self) -> bool {
        matches!(self, BrushStyle::Stars | BrushStyle::Hearts | BrushStyle::Leaves)
    }
}

/// A paintbrush: its style, and how wide it paints, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paintbrush {
    pub style: BrushStyle,
    pub size: f64,
}

/// The narrowest and the widest a paintbrush is, mm (a satin's: see
/// [`pen::WIDTHS`]).
pub const SIZES: (f64, f64) = pen::WIDTHS;

/// How thin a tapered stroke's ends and a nib's thin strokes are, as a
/// share of the brush's size.
const THIN: f64 = 0.25;
/// A tapered stroke swells over this many times its size, or half its
/// length where that's shorter.
const SWELL: f64 = 3.0;
/// Which way a calligraphy nib is held: up to the right, degrees from level.
const NIB: f64 = 45.0;
/// How far in a feathered edge's stitches may end, as a share of the
/// half width.
const FEATHER: f64 = 0.5;
/// A dry brush's hairs are about this far apart, mm, and there are
/// between this few and this many of them.
const HAIR_APART: f64 = 0.8;
const HAIRS: (usize, usize) = (2, 10);
/// How far a hair strays from its place, as a share of the room between
/// hairs, and how many points of the line it takes to stray and return.
const HAIR_STRAY: f64 = 0.3;
const HAIR_WAVE: usize = 10;
/// How much of the stroke's length a hair may start late or stop early.
const HAIR_SHORT: f64 = 0.1;
/// A scribble's turns are between this far and this far apart along the
/// stroke, mm.
const SCRIBBLE_STEP: (f64, f64) = (0.8, 1.6);
/// Blades of grass are this share of the brush's size apart, within
/// these lengths, mm; the shortest is this share of the tallest; and a
/// blade leans this share of its height either way.
const BLADE_APART: f64 = 0.22;
const BLADE_STEP: (f64, f64) = (0.7, 1.6);
const BLADE_SHORTEST: f64 = 0.55;
const BLADE_LEAN: f64 = 0.35;
/// The longest a blade's one stitch is, mm: taller, it's sewn in more.
const BLADE_STITCH: (f64, f64) = (2.5, 6.0);
/// Stamped figures are this many times the brush's size apart, middle
/// to middle.
const STAMP_APART: f64 = 1.25;
/// A figure's stitches are this share of its size long, within these
/// lengths, mm.
const STAMP_STITCH: f64 = 0.22;
const STAMP_STITCHES: (f64, f64) = (1.0, 2.5);
/// How far a leaf is turned off the stroke, one to one side and the next
/// to the other, degrees.
const LEAF_TURN: f64 = 28.0;

impl Paintbrush {
    pub fn new(style: BrushStyle, size: f64) -> Paintbrush {
        Paintbrush { style, size }
    }

    /// The brush's size, within what a brush can be.
    fn wide(&self) -> f64 {
        if self.size.is_finite() {
            self.size.clamp(SIZES.0, SIZES.1)
        } else {
            SIZES.0
        }
    }

    /// What the brush leaves along the pen's line, in `thread`. A tap
    /// leaves one figure, of a brush that stamps them, and otherwise
    /// nothing: None.
    pub fn stroke(&self, pen: &[PenPoint], thread: Color) -> Option<Object> {
        let size = self.wide();
        let line: Vec<Point> = pen::smoothed(pen).iter().map(|q| q.at).collect();
        if line.len() < 2 {
            let at = pen.iter().map(|q| q.at).find(|at| at.is_finite())?;
            return self.style.stamps().then(|| {
                let ring = placed(&figure(self.style), at, pt(1.0, 0.0), size, 0);
                Object::new(Path::polyline(&ring, true), stamp_stitch(size), thread)
            });
        }
        let along = Along::new(&line);
        let satin = |path: Path| {
            let stitch = SatinStitch {
                column: SatinColumn::Rails,
                ..SatinStitch::of_width(size)
            };
            Object::new(path, Stitch::Satin(stitch), thread)
        };
        let run = |points: Vec<Point>, stitch: Stitch| {
            (points.len() >= 2).then(|| Object::new(Path::polyline(&points, false), stitch, thread))
        };
        match self.style {
            BrushStyle::Round => {
                let stitch = Stitch::Satin(SatinStitch::of_width(size));
                Some(Object::new(Path::polyline(&line, false), stitch, thread))
            }
            BrushStyle::Tapered => {
                let swell = (size * SWELL).min(along.length / 2.0).max(1e-6);
                let halves: Vec<f64> = (along.at.iter())
                    .map(|at| {
                        let share = smooth((at.min(along.length - at) / swell).clamp(0.0, 1.0));
                        half(size, THIN + (1.0 - THIN) * share)
                    })
                    .collect();
                pen::railed(&line, &halves, &halves).map(satin)
            }
            BrushStyle::Calligraphy => {
                // (Up on the cloth is toward smaller y.)
                let nib = pt(NIB.to_radians().cos(), -NIB.to_radians().sin());
                let halves: Vec<f64> = (0..line.len())
                    .map(|i| half(size, THIN + (1.0 - THIN) * along.heading(i).cross(nib).abs()))
                    .collect();
                pen::railed(&line, &halves, &halves).map(satin)
            }
            BrushStyle::Feathered => {
                let edge = |salt: u64| -> Vec<f64> {
                    (0..line.len())
                        .map(|i| half(size, 1.0 - FEATHER * chance(i as u64, salt)))
                        .collect()
                };
                pen::railed(&line, &edge(1), &edge(2)).map(satin)
            }
            BrushStyle::Bristles => run(bristles(&line, &along, size), Stitch::Run(RunStitch::default())),
            BrushStyle::Scribble => run(scribble(&along, size), Stitch::Run(RunStitch::default())),
            BrushStyle::Grass => {
                let stitch = RunStitch {
                    length: Some(size.clamp(BLADE_STITCH.0, BLADE_STITCH.1)),
                    ..RunStitch::default()
                };
                run(grass(&along, size), Stitch::Run(stitch))
            }
            BrushStyle::Stars | BrushStyle::Hearts | BrushStyle::Leaves => {
                run(stamped(&figure(self.style), &along, size), stamp_stitch(size))
            }
        }
    }
}

/// Half the width of a satin that's `share` of a brush `size` wide, no
/// narrower than a satin is sewn.
fn half(size: f64, share: f64) -> f64 {
    (size * share).clamp(SIZES.0.min(size), SIZES.1) * 0.5
}

/// The running stitch figures are stamped in.
fn stamp_stitch(size: f64) -> Stitch {
    Stitch::Run(RunStitch {
        length: Some((size * STAMP_STITCH).clamp(STAMP_STITCHES.0, STAMP_STITCHES.1)),
        ..RunStitch::default()
    })
}

/// 0 to 1, eased at both ends.
fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// A number from 0 up to 1 that looks like chance and is the same every
/// time for the same `i` and `salt`: a stroke is sewn the same each time
/// it's drawn again, and what's drawn of it so far stays as it was while
/// the pen goes on.
fn chance(i: u64, salt: u64) -> f64 {
    let mut z = i
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(salt.wrapping_mul(0xD1B5_4A32_D192_ED03))
        .wrapping_add(0x94D0_49BB_1331_11EB);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// Chance that changes slowly: the same over `every` steps of `i` as
/// [`chance`] is at one, eased from each to the next. −1 to 1.
fn drift(i: usize, every: usize, salt: u64) -> f64 {
    let every = every.max(1);
    let (knot, part) = (i / every, (i % every) as f64 / every as f64);
    let (a, b) = (chance(knot as u64, salt), chance(knot as u64 + 1, salt));
    (a + (b - a) * smooth(part)) * 2.0 - 1.0
}

/// A line with how far along it each of its points is.
struct Along<'a> {
    line: &'a [Point],
    /// How far along the line each point is, mm.
    at: Vec<f64>,
    length: f64,
}

impl<'a> Along<'a> {
    fn new(line: &'a [Point]) -> Along<'a> {
        let mut at = Vec::with_capacity(line.len());
        let mut length = 0.0;
        for (i, p) in line.iter().enumerate() {
            if i > 0 {
                length += p.distance(line[i - 1]);
            }
            at.push(length);
        }
        Along { line, at, length }
    }

    /// Which way the line is going at its point `i`.
    fn heading(&self, i: usize) -> Point {
        let n = self.line.len();
        let (a, b) = (i.saturating_sub(1), (i + 1).min(n - 1));
        (self.line[b] - self.line[a]).normalized()
    }

    /// The place `far` mm along the line, and which way it's going there.
    fn place(&self, far: f64) -> (Point, Point) {
        let far = far.clamp(0.0, self.length);
        let i = self.at.partition_point(|at| *at < far).clamp(1, self.line.len() - 1);
        let (from, to) = (self.at[i - 1], self.at[i]);
        let t = if to > from { (far - from) / (to - from) } else { 0.0 };
        let heading = (self.line[i] - self.line[i - 1]).normalized();
        (self.line[i - 1].lerp(self.line[i], t), heading)
    }
}

/// A dry brush's hairs: lines beside the stroke, each straying a little
/// and starting and stopping where it will, sewn there and back in turn
/// so they're one line.
fn bristles(line: &[Point], along: &Along, size: f64) -> Vec<Point> {
    let hairs = ((size / HAIR_APART).round() as usize).clamp(HAIRS.0, HAIRS.1);
    let apart = size / hairs as f64;
    let n = line.len();
    // (No hair is cut shorter than half the stroke.)
    let most = ((n as f64 * HAIR_SHORT) as usize).min(n / 4);
    let mut points = Vec::new();
    for hair in 0..hairs {
        let salt = 10 + hair as u64;
        let out = (hair as f64 + 0.5) * apart - size / 2.0;
        let from = (chance(0, salt) * most as f64) as usize;
        let to = n - 1 - (chance(1, salt) * most as f64) as usize;
        let mut one: Vec<Point> = (from..=to)
            .map(|i| {
                let stray = drift(i, HAIR_WAVE, salt) * apart * HAIR_STRAY;
                line[i] + along.heading(i).perp() * (out + stray)
            })
            .collect();
        if hair % 2 == 1 {
            one.reverse();
        }
        points.extend(one);
    }
    points
}

/// A line that wanders from side to side of the stroke as it goes.
fn scribble(along: &Along, size: f64) -> Vec<Point> {
    let mut points = vec![along.line[0]];
    let (mut far, mut turn) = (0.0, 0u64);
    loop {
        far += SCRIBBLE_STEP.0 + (SCRIBBLE_STEP.1 - SCRIBBLE_STEP.0) * chance(turn, 30);
        if far >= along.length {
            break;
        }
        let (at, heading) = along.place(far);
        // (To one side and then the other, by as much as chance has it.)
        let side = if turn % 2 == 0 { 1.0 } else { -1.0 };
        points.push(at + heading.perp() * (side * size / 2.0 * (0.25 + 0.75 * chance(turn, 31))));
        turn += 1;
    }
    points.push(along.line[along.line.len() - 1]);
    points
}

/// Blades of grass: from the stroke up to a blade's tip and down to the
/// stroke again a little further on, over and over. They stand to the
/// left of the way the stroke goes: up, of one drawn left to right.
fn grass(along: &Along, size: f64) -> Vec<Point> {
    let step = (size * BLADE_APART).clamp(BLADE_STEP.0, BLADE_STEP.1);
    let blades = (along.length / step).floor().max(1.0) as usize;
    let step = along.length / blades as f64;
    let mut points = Vec::with_capacity(blades * 2 + 1);
    for blade in 0..blades {
        let (foot, _) = along.place(blade as f64 * step);
        let (middle, heading) = along.place((blade as f64 + 0.5) * step);
        let tall = size * (BLADE_SHORTEST + (1.0 - BLADE_SHORTEST) * chance(blade as u64, 40));
        let lean = tall * BLADE_LEAN * (chance(blade as u64, 41) * 2.0 - 1.0);
        points.push(foot);
        points.push(middle - heading.perp() * tall + heading * lean);
    }
    points.push(along.line[along.line.len() - 1]);
    points
}

/// A figure to stamp: its outline once round, in a box of 1 about the
/// origin, facing along x with its top toward smaller y.
fn figure(style: BrushStyle) -> Vec<Point> {
    use std::f64::consts::{PI, TAU};
    match style {
        BrushStyle::Hearts => {
            // (The curve hearts are drawn by, fitted to the box.)
            (0..40)
                .map(|i| {
                    let t = i as f64 / 40.0 * TAU;
                    let x = 16.0 * t.sin().powi(3);
                    let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
                    pt(x / 34.0, -(y + 2.5) / 34.0)
                })
                .collect()
        }
        BrushStyle::Leaves => {
            // Two arcs that meet in a point at each end.
            let side = |sign: f64| {
                (0..=12).map(move |i| {
                    let t = i as f64 / 12.0;
                    pt(t - 0.5, sign * 0.24 * (PI * t).sin().powf(0.8))
                })
            };
            let mut ring: Vec<Point> = side(-1.0).collect();
            ring.extend(side(1.0).rev().skip(1).take(11));
            ring
        }
        // (A star, of any other.)
        _ => (0..10)
            .map(|i| {
                let reach = if i % 2 == 0 { 0.5 } else { 0.21 };
                pt(0.0, -reach).rotated(i as f64 * TAU / 10.0)
            })
            .collect(),
    }
}

/// A figure where it's stamped: `size` across at `at`, turned to the way
/// the stroke goes there. (Every other leaf is turned off it one way,
/// and the rest the other: the ring of a leaf says so by its two points.)
fn placed(ring: &[Point], at: Point, heading: Point, size: f64, nth: usize) -> Vec<Point> {
    // (A leaf's ring is the only one that comes to a point at each end.)
    let leaf = ring
        .first()
        .is_some_and(|first| first.y.abs() < 1e-9 && first.x < -0.49);
    let turn = match (leaf, nth % 2) {
        (true, 0) => -LEAF_TURN.to_radians(),
        (true, _) => LEAF_TURN.to_radians(),
        _ => 0.0,
    };
    let heading = if heading.length() > 1e-9 { heading } else { pt(1.0, 0.0) };
    let angle = heading.angle() + turn;
    ring.iter().map(|p| at + (*p * size).rotated(angle)).collect()
}

/// Figures stamped along the stroke as one line: out along it over the
/// top of each figure, the stretch between two figures between, and back
/// under each to where it began. One figure alone is its outline, closed.
fn stamped(ring: &[Point], along: &Along, size: f64) -> Vec<Point> {
    let apart = size * STAMP_APART;
    let stamps = (along.length / apart).floor() as usize + 1;
    let first = (along.length - (stamps - 1) as f64 * apart) / 2.0;
    // Each figure's outline in two: over from its back to its front, and
    // under from its front to its back.
    let halves: Vec<(Vec<Point>, Vec<Point>)> = (0..stamps)
        .map(|nth| {
            let (at, heading) = along.place(first + nth as f64 * apart);
            let ring = placed(ring, at, heading, size, nth);
            let far = |p: &Point| (*p - at).dot(heading);
            let n = ring.len();
            let by = |a: &usize, b: &usize| far(&ring[*a]).total_cmp(&far(&ring[*b]));
            let back = (0..n).min_by(by).unwrap_or(0);
            let front = (0..n).max_by(by).unwrap_or(0);
            let walk = |from: usize, to: usize| -> Vec<Point> {
                let steps = (to + n - from) % n;
                (0..=steps).map(|step| ring[(from + step) % n]).collect()
            };
            (walk(back, front), walk(front, back))
        })
        .collect();
    let mut points = Vec::new();
    for (over, _) in &halves {
        points.extend(over.iter().copied());
    }
    for (_, under) in halves.iter().rev() {
        points.extend(under.iter().copied());
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Rect;

    const NAVY: Color = Color::rgb(0x1D, 0x2F, 0x5F);

    /// A pen's line from left to right, 40 mm long, with a gentle wave.
    fn wave() -> Vec<PenPoint> {
        (0..=80)
            .map(|i| {
                let x = i as f64 * 0.5;
                PenPoint::new(pt(x, 3.0 * (x / 6.0).sin()), 1.0)
            })
            .collect()
    }

    fn straight() -> Vec<PenPoint> {
        (0..=80).map(|i| PenPoint::new(pt(i as f64 * 0.5, 0.0), 1.0)).collect()
    }

    fn bounds(object: &Object) -> Rect {
        object.path.bounds()
    }

    /// The two sides of a satin between rails, flattened.
    fn rails(object: &Object) -> (Vec<Point>, Vec<Point>) {
        let flat = object.path.flatten(0.05);
        (flat[0].points.clone(), flat[1].points.clone())
    }

    #[test]
    fn every_style_is_found_by_what_it_goes_by() {
        for style in BrushStyle::ALL {
            assert_eq!(BrushStyle::of_id(style.id()), Some(style));
        }
        assert_eq!(BrushStyle::of_id("airbrush"), None);
    }

    #[test]
    fn every_style_leaves_a_stroke_about_as_wide_as_the_brush_along_the_pens_line() {
        for style in BrushStyle::ALL {
            let object = Paintbrush::new(style, 4.0).stroke(&wave(), NAVY).unwrap();
            assert_eq!(object.thread, NAVY);
            let round = bounds(&object);
            // (The line is 40 long and waves 3 either way; a brush of 4
            // reaches 2 past it, a centre line no further than itself,
            // and grass a blade's lean besides.)
            assert!(round.width() > 30.0 && round.width() < 46.0, "{style:?}: {round:?}");
            assert!(round.height() > 5.0 && round.height() < 14.0, "{style:?}: {round:?}");
            let satin = matches!(
                style,
                BrushStyle::Round | BrushStyle::Tapered | BrushStyle::Calligraphy | BrushStyle::Feathered
            );
            assert_eq!(matches!(object.stitch, Stitch::Satin(_)), satin, "{style:?}");
            assert_eq!(matches!(object.stitch, Stitch::Run(_)), !satin, "{style:?}");
            // The same stroke again is the same object.
            assert_eq!(Paintbrush::new(style, 4.0).stroke(&wave(), NAVY).unwrap(), object);
        }
    }

    #[test]
    fn a_tap_leaves_one_figure_of_a_brush_that_stamps_and_nothing_of_another() {
        let tap = [PenPoint::new(pt(10.0, 5.0), 1.0)];
        for style in BrushStyle::ALL {
            let object = Paintbrush::new(style, 6.0).stroke(&tap, NAVY);
            assert_eq!(object.is_some(), style.stamps(), "{style:?}");
            if let Some(object) = object {
                let round = bounds(&object);
                assert!((round.center().x - 10.0).abs() < 0.6 && (round.center().y - 5.0).abs() < 0.8);
                assert!(round.width() > 4.5 && round.width() <= 6.01, "{style:?}: {round:?}");
                assert!(object.path.subpaths[0].closed);
            }
            assert!(Paintbrush::new(style, 6.0).stroke(&[], NAVY).is_none());
        }
    }

    #[test]
    fn a_tapered_stroke_is_thin_at_its_ends_and_the_brushs_width_between() {
        let object = Paintbrush::new(BrushStyle::Tapered, 6.0)
            .stroke(&straight(), NAVY)
            .unwrap();
        let (a, b) = rails(&object);
        let wide = |i: usize| a[i].distance(b[i]);
        let n = a.len();
        assert!((wide(0) - 1.5).abs() < 0.01 && (wide(n - 1) - 1.5).abs() < 0.01);
        assert!((wide(n / 2) - 6.0).abs() < 0.01);
        assert!(wide(n / 8) > wide(0) && wide(n / 8) < wide(n / 2));
        // A short one swells as far as it has the length for, and a
        // small brush is never thinner than a satin is sewn.
        let small = Paintbrush::new(BrushStyle::Tapered, 1.0)
            .stroke(&straight(), NAVY)
            .unwrap();
        let (a, b) = rails(&small);
        assert!(a.iter().zip(&b).all(|(a, b)| (a.distance(*b) - 1.0).abs() < 0.01));
    }

    #[test]
    fn a_nib_draws_wide_across_itself_and_thin_along() {
        let line =
            |to: Point| -> Vec<PenPoint> { (0..=60).map(|i| PenPoint::new(to * (i as f64 / 60.0), 1.0)).collect() };
        let wide = |to: Point| {
            let object = Paintbrush::new(BrushStyle::Calligraphy, 8.0)
                .stroke(&line(to), NAVY)
                .unwrap();
            let (a, b) = rails(&object);
            a[a.len() / 2].distance(b[b.len() / 2])
        };
        // (The nib is held up to the right: a stroke that way is its
        // thinnest, one across it its widest, a level one between.)
        assert!((wide(pt(20.0, -20.0)) - 2.0).abs() < 0.01);
        assert!((wide(pt(20.0, 20.0)) - 8.0).abs() < 0.01);
        let level = wide(pt(30.0, 0.0));
        assert!(level > 5.0 && level < 7.0, "{level}");
    }

    #[test]
    fn a_feathered_edge_is_uneven_and_never_past_the_brush() {
        let object = Paintbrush::new(BrushStyle::Feathered, 6.0)
            .stroke(&straight(), NAVY)
            .unwrap();
        let (a, b) = rails(&object);
        for side in [&a, &b] {
            let out: Vec<f64> = side.iter().map(|p| p.y.abs()).collect();
            let (least, most) = out.iter().fold((f64::MAX, 0.0_f64), |(l, m), o| (l.min(*o), m.max(*o)));
            assert!(most <= 3.0 + 1e-9 && least >= 1.5 - 1e-9, "{least} to {most}");
            assert!(most - least > 1.0, "{least} to {most}");
        }
        // (One side isn't the other's mirror.)
        assert!(a.iter().zip(&b).any(|(a, b)| (a.y + b.y).abs() > 0.3));
    }

    #[test]
    fn bristles_are_lines_side_by_side_sewn_as_one() {
        for (size, hairs) in [(1.0, 2), (4.0, 5), (12.0, 10)] {
            let object = Paintbrush::new(BrushStyle::Bristles, size)
                .stroke(&straight(), NAVY)
                .unwrap();
            assert_eq!(object.path.subpaths.len(), 1);
            let line = &object.path.flatten(0.05)[0].points;
            // It turns back once for each hair after the first.
            // (A hair may begin right beside where the last ended.)
            let ways: Vec<f64> = (line.windows(2).map(|w| w[1].x - w[0].x))
                .filter(|step| step.abs() > 1e-9)
                .collect();
            let turns = ways.windows(2).filter(|w| w[0] * w[1] < 0.0).count();
            assert_eq!(turns, hairs - 1, "{size}");
            assert!(line.iter().all(|p| p.y.abs() <= size / 2.0 + 1e-9));
        }
    }

    #[test]
    fn a_scribble_goes_from_side_to_side_within_the_brush_and_ends_where_the_pen_did() {
        let object = Paintbrush::new(BrushStyle::Scribble, 5.0)
            .stroke(&straight(), NAVY)
            .unwrap();
        let line = &object.path.flatten(0.05)[0].points;
        assert_eq!((line[0], line[line.len() - 1]), (pt(0.0, 0.0), pt(40.0, 0.0)));
        assert!(line.iter().all(|p| p.y.abs() <= 2.5 + 1e-9));
        let inner = &line[1..line.len() - 1];
        assert!(inner.windows(2).all(|w| w[0].y * w[1].y < 0.0 && w[1].x > w[0].x));
        assert!(inner.len() >= 25 && inner.len() <= 50, "{}", inner.len());
    }

    #[test]
    fn grass_stands_to_the_left_of_the_stroke_a_blade_at_a_time() {
        let object = Paintbrush::new(BrushStyle::Grass, 5.0)
            .stroke(&straight(), NAVY)
            .unwrap();
        let line = &object.path.flatten(0.05)[0].points;
        // Feet on the stroke, tips over it (up is toward smaller y), in turn.
        for (i, p) in line.iter().enumerate() {
            if i % 2 == 0 {
                assert!(p.y.abs() < 1e-9, "{i}: {p:?}");
            } else {
                assert!(p.y <= -5.0 * BLADE_SHORTEST + 1e-9 && p.y >= -5.0 - 1e-9, "{i}: {p:?}");
            }
        }
        assert_eq!(line.len() % 2, 1);
        // The other way, they stand the other side.
        let back: Vec<PenPoint> = straight().into_iter().rev().collect();
        let object = Paintbrush::new(BrushStyle::Grass, 5.0).stroke(&back, NAVY).unwrap();
        assert!(object.path.flatten(0.05)[0].points.iter().all(|p| p.y >= -1e-9));
    }

    #[test]
    fn figures_are_stamped_along_the_stroke_as_one_line_that_ends_where_it_began() {
        for style in [BrushStyle::Stars, BrushStyle::Hearts, BrushStyle::Leaves] {
            let object = Paintbrush::new(style, 5.0).stroke(&straight(), NAVY).unwrap();
            assert_eq!(object.path.subpaths.len(), 1, "{style:?}");
            let line = &object.path.flatten(0.05)[0].points;
            assert!(line[0].distance(line[line.len() - 1]) < 1e-9, "{style:?}");
            // Seven of them fit 40 mm at 6.25 apart, evenly from its middle.
            let round = bounds(&object);
            assert!((round.center().x - 20.0).abs() < 0.5, "{style:?}: {round:?}");
            assert!(round.width() > 41.0 && round.width() < 43.0, "{style:?}: {round:?}");
            // Each stitch of a figure is short enough to keep its shape.
            let Stitch::Run(run) = &object.stitch else { panic!() };
            assert_eq!(run.length, Some(1.1));
        }
    }

    #[test]
    fn a_heart_stands_upright_and_a_star_has_its_five_points() {
        let heart = figure(BrushStyle::Hearts);
        let (top, bottom) = heart
            .iter()
            .fold((f64::MAX, f64::MIN), |(t, b), p| (t.min(p.y), b.max(p.y)));
        let (left, right) = heart
            .iter()
            .fold((f64::MAX, f64::MIN), |(l, r), p| (l.min(p.x), r.max(p.x)));
        assert!(top >= -0.5 - 1e-9 && bottom <= 0.5 + 1e-9 && left >= -0.5 - 1e-9 && right <= 0.5 + 1e-9);
        // Its point is at the foot, in the middle.
        let point = heart.iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
        assert!(point.x.abs() < 0.05 && point.y > 0.4, "{point:?}");
        let star = figure(BrushStyle::Stars);
        assert_eq!(star.len(), 10);
        assert!((star[0].y + 0.5).abs() < 1e-9 && star[0].x.abs() < 1e-9);
        let leaf = figure(BrushStyle::Leaves);
        assert!((leaf[0].x + 0.5).abs() < 1e-9 && leaf.iter().any(|p| (p.x - 0.5).abs() < 1e-9));
        assert_eq!(leaf.len(), 24);
    }
}
