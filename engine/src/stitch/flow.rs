//! Flow Run: an area sewn with strokes of running stitch, each a short
//! line of its own with cloth between them, as fur, hair and grass are
//! drawn with a pen.
//!
//! It's made in steps, each knowing nothing of the next:
//! 1. the area is taken in by the padding, and a [`Mask`] made of it;
//! 2. roots are set out over it in rows, moved off their even places
//!    (`rooted`);
//! 3. each root grows into a stroke along the [`Field`], which says
//!    which way strokes go at any place, and stops at the edge
//!    (`grown`);
//! 4. unless strokes may overlap, one is cut short where it comes near
//!    another, or left out ([`Near`]);
//! 5. each stroke is cut into stitches ([`needled`]);
//! 6. the strokes are put in a short order and joined into pieces as
//!    the connection says (`routed`).
//!
//! The same settings and the same seed make the same strokes, always.

use crate::geom::polyline::{self, Measured};
use crate::geom::{Area, Point, distance_to_segment, pt};
use crate::model::{FlowJoin, FlowPattern};
use crate::stitch::{Joins, running};
use std::collections::HashMap;
use std::f64::consts::TAU;

/// How a flow is made: everything said, nothing left to the cloth.
#[derive(Clone, Debug, PartialEq)]
pub struct FlowParams {
    pub pattern: FlowPattern,
    pub seed: u32,
    /// A stroke's length along its own line, mm.
    pub stroke: f64,
    /// How unlike in length strokes are: 0 to 1.
    pub stroke_variation: f64,
    /// Between a stroke and the ones beside it, mm.
    pub spacing: f64,
    /// How unlike that is from one to the next: 0 to 1.
    pub spacing_variation: f64,
    /// The way strokes go, radians: 0 along x, a quarter turn along y.
    pub angle: f64,
    /// How far a stroke may turn from it, radians to either side.
    pub angle_variation: f64,
    /// How much a stroke bends: 0 to 1.
    pub curvature: f64,
    /// How unlike in their bend strokes are: 0 to 1.
    pub curvature_variation: f64,
    /// How far a root is moved off its even place: 0 to 1.
    pub jitter: f64,
    /// How far strokes keep from the area's edge, mm.
    pub padding: f64,
    /// Strokes may cross, and come as near one another as they will.
    pub overlap: bool,
    /// The stitch length, mm.
    pub length: f64,
    /// The shortest stitch a stroke is cut into, mm.
    pub shortest: f64,
    /// How many times a stroke is sewn: there, back, there again.
    pub passes: u32,
    pub connection: FlowJoin,
    /// The longest way between strokes sewn across or carried, mm.
    pub jump: f64,
}

/// A flow, made: lengths of unbroken sewing, and what the thread does
/// from one to the next.
#[derive(Clone, Debug, PartialEq)]
pub struct Flow {
    pub pieces: Vec<Vec<Point>>,
    pub between: Joins,
    /// How many strokes there are in it.
    pub strokes: usize,
    /// The strokes asked for were more than are made ([`MOST`]): they're
    /// further apart than was said.
    pub thinned: bool,
}

/// The most strokes made of one shape: more would be thread piled on
/// thread, and a long wait for it.
pub const MOST: usize = 6000;
/// How far a stroke turns from end to end at full curvature, radians.
const ARC: f64 = 2.2;
/// How far to either side a strand of hair swings at full curvature,
/// radians.
const SWING: f64 = 1.0;
/// How long a strand's wave is, for its length, and within what, mm.
const WAVE: f64 = 0.8;
const WAVES: (f64, f64) = (6.0, 30.0);
/// How far along a stroke is drawn at a time, mm, at most.
const STEP: f64 = 0.25;
/// How near strokes may come to one another, for their spacing, where
/// they may not overlap.
const CLEAR: f64 = 0.5;
/// The least of a stroke that's kept when it's cut short, for its
/// length, and no more than this, mm.
const KEPT: f64 = 0.3;
const KEPT_MOST: f64 = 2.5;
/// How far a stitch may stray from the stroke it's cut from, mm: more,
/// and the stroke is cut into shorter ones.
const BEND: f64 = 0.12;
/// How far apart a way between strokes is tested for staying in the
/// shape, mm.
const WAY_STEP: f64 = 0.25;
/// How many times over the lengths sewn without a cut are looked at, to
/// take one into another.
const MERGES: usize = 6;
/// How nearly a way sewn across must lie the way the strokes at its
/// ends go, to read as one of them: the cosine of the most it may turn
/// from either (about 40 degrees).
const IN_LINE: f64 = 0.766;
/// A way this short, mm, is sewn across whichever way it lies: it's a
/// stitch's width, and nothing to see.
const TOUCH: f64 = 0.4;
/// How much further an end to the side of the stroke just sewn counts
/// as being than one straight on from it, when the next is chosen.
const ASIDE: f64 = 1.5;

/// Which way strokes go at each place: the heading there, radians. It's
/// a function of the place and nothing else, so strokes that follow it
/// alone never cross.
pub trait Field {
    fn heading(&self, at: Point) -> f64;
}

/// The same way everywhere.
pub struct Straight(pub f64);

impl Field for Straight {
    fn heading(&self, _: Point) -> f64 {
        self.0
    }
}

/// A way that swings from side to side as it goes, in waves a little
/// out of step from one side of the cloth to the other.
pub struct Waves {
    pub angle: f64,
    /// How far to either side, radians.
    pub swing: f64,
    /// How long a wave is, mm.
    pub wave: f64,
    /// How far out of step the waves get across the way, radians.
    pub drift: f64,
}

impl Field for Waves {
    fn heading(&self, at: Point) -> f64 {
        let along = Point::from_angle(self.angle);
        let (u, v) = (at.dot(along), at.dot(along.perp()));
        self.angle + self.swing * (TAU * u / self.wave + self.drift * (TAU * v / (self.wave * 2.5)).sin()).sin()
    }
}

/// The field a pattern's strokes follow.
fn field(p: &FlowParams) -> Box<dyn Field> {
    match p.pattern {
        FlowPattern::Hair => Box::new(Waves {
            angle: p.angle,
            swing: p.curvature * SWING,
            wave: (p.stroke * WAVE).clamp(WAVES.0, WAVES.1),
            drift: p.curvature_variation * 2.5,
        }),
        FlowPattern::Fur | FlowPattern::Scatter => Box::new(Straight(p.angle)),
    }
}

/// Numbers that look random and are the same every time, each root's
/// its own: what's set of one stroke changes nothing of another.
struct Random(u64);

impl Random {
    fn of(seed: u32, a: i64, b: i64) -> Random {
        let mut random = Random(
            u64::from(seed).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ (a as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
                ^ (b as u64).wrapping_mul(0x1656_67B1_9E37_79F9),
        );
        random.next();
        random
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// From 0 to 1.
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// From -1 to 1, any of them as likely as another.
    fn spread(&mut self) -> f64 {
        self.unit() * 2.0 - 1.0
    }

    /// From -1 to 1, most often near the middle.
    fn bell(&mut self) -> f64 {
        (self.spread() + self.spread()) / 2.0
    }
}

/// Where an area is, told fast: the cloth in small squares, each known
/// to be all in, all out, or on the edge (and only those are asked of
/// the area itself).
pub struct Mask<'a> {
    area: &'a Area,
    min: Point,
    cell: f64,
    wide: usize,
    tall: usize,
    cells: Vec<u8>,
}

const OUT: u8 = 0;
const IN: u8 = 1;
const EDGE: u8 = 2;

impl<'a> Mask<'a> {
    pub fn new(area: &'a Area) -> Mask<'a> {
        let bounds = area.bounds();
        let (w, h) = (bounds.width().max(0.0), bounds.height().max(0.0));
        let cell = (w.max(h) / 1500.0).max(0.25);
        let wide = (w / cell).ceil() as usize + 2;
        let tall = (h / cell).ceil() as usize + 2;
        let min = pt(bounds.min.x - cell, bounds.min.y - cell);
        let mut cells = vec![OUT; wide * tall];
        for j in 0..tall {
            let y = min.y + (j as f64 + 0.5) * cell;
            for (from, to) in area.spans_at(y) {
                let first = ((from - min.x) / cell - 0.5).ceil().max(0.0) as usize;
                let last = ((to - min.x) / cell - 0.5).floor();
                if last < 0.0 {
                    continue;
                }
                for i in first..=(last as usize).min(wide - 1) {
                    cells[j * wide + i] = IN;
                }
            }
        }
        // Every square an edge goes through, and those about it: within
        // any other, nothing changes from one place to the next.
        for ring in area.rings() {
            for (k, from) in ring.iter().enumerate() {
                let to = ring[(k + 1) % ring.len()];
                let steps = (from.distance(to) / (cell * 0.5)).ceil().max(1.0) as usize;
                for step in 0..=steps {
                    let at = from.lerp(to, step as f64 / steps as f64);
                    let i = ((at.x - min.x) / cell).floor() as i64;
                    let j = ((at.y - min.y) / cell).floor() as i64;
                    for (di, dj) in (-1..=1).flat_map(|di| (-1..=1).map(move |dj| (di, dj))) {
                        let (i, j) = (i + di, j + dj);
                        if i >= 0 && j >= 0 && (i as usize) < wide && (j as usize) < tall {
                            cells[j as usize * wide + i as usize] = EDGE;
                        }
                    }
                }
            }
        }
        Mask {
            area,
            min,
            cell,
            wide,
            tall,
            cells,
        }
    }

    pub fn contains(&self, at: Point) -> bool {
        let i = ((at.x - self.min.x) / self.cell).floor();
        let j = ((at.y - self.min.y) / self.cell).floor();
        if !(i >= 0.0 && j >= 0.0 && (i as usize) < self.wide && (j as usize) < self.tall) {
            return false;
        }
        match self.cells[j as usize * self.wide + i as usize] {
            IN => true,
            OUT => false,
            _ => self.area.contains(at),
        }
    }
}

/// What's a stroke's own: where it begins, how long it is, how far it
/// leans from the way strokes go, and how far it turns from end to end.
#[derive(Clone, Copy, Debug)]
struct Root {
    at: Point,
    length: f64,
    lean: f64,
    turn: f64,
    /// Where it comes among the others when they're grown: those grown
    /// first are whole, and later ones give way to them.
    turn_of: u64,
}

/// How far apart roots are set, across the way strokes go and along
/// it: a stroke and the gap after it along, the spacing across. Short
/// strokes that go every way have as much cloth each, set out evenly.
///
/// `room`: how far the shape reaches along the way strokes go, which is
/// as long as a stroke can be there: roots set by a longer one would
/// miss a small shape altogether.
fn pitches(p: &FlowParams, room: f64) -> (f64, f64) {
    let along = p.stroke.min(room.max(p.spacing)) + p.spacing;
    match p.pattern {
        FlowPattern::Fur | FlowPattern::Hair => (p.spacing, along),
        FlowPattern::Scatter => {
            let even = (p.spacing * along).sqrt();
            (even, even)
        }
    }
}

/// The roots over `inner`, in rows along the way strokes go: each row
/// begun at its own place, each root moved off its even place by the
/// jitter. `across`, `along`: how far apart they're set.
fn rooted(inner: &Area, mask: &Mask, p: &FlowParams, across: f64, along: f64) -> Vec<Root> {
    let bounds = inner.bounds();
    let (u, v) = (Point::from_angle(p.angle), Point::from_angle(p.angle).perp());
    let corners = [
        bounds.min,
        pt(bounds.max.x, bounds.min.y),
        bounds.max,
        pt(bounds.min.x, bounds.max.y),
    ];
    let reach = |axis: Point| {
        corners
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(least, most), corner| {
                (least.min(corner.dot(axis)), most.max(corner.dot(axis)))
            })
    };
    let ((u0, u1), (v0, v1)) = (reach(u), reach(v));
    // (Rows and places are counted from the cloth's own lines, so a
    // shape made larger keeps the strokes it had.)
    let rows = ((v0 / across).floor() as i64 - 1, (v1 / across).ceil() as i64 + 1);
    let files = ((u0 / along).floor() as i64 - 2, (u1 / along).ceil() as i64 + 2);
    let mut roots = Vec::new();
    // What's a root's own, of its numbers. (All of them are drawn,
    // whatever becomes of it: what's set of one thing leaves the others
    // as they were.)
    let own = |random: &mut Random, at: Point| -> Root {
        let (longer, lean, bend, turn_of) = (random.spread(), random.bell(), random.spread(), random.next());
        let turn = match p.pattern {
            FlowPattern::Hair => 0.0,
            FlowPattern::Fur | FlowPattern::Scatter => p.curvature * ARC * (1.0 + p.curvature_variation * 1.5 * bend),
        };
        Root {
            at,
            length: p.stroke * (1.0 + p.stroke_variation * longer),
            lean: p.angle_variation * lean,
            turn,
            turn_of,
        }
    };
    let pace = ((u1 - u0) / 4000.0).max(STEP);
    for row in rows.0..=rows.1 {
        let mut of_row = Random::of(p.seed, row, i64::MIN);
        let begun = of_row.unit() * along;
        let moved = p.spacing_variation * across * 0.5 * of_row.spread();
        let across_at = row as f64 * across + moved;
        // Where along the row its roots are.
        let mut set: Vec<f64> = Vec::new();
        for file in files.0..=files.1 {
            let mut random = Random::of(p.seed, row, file);
            let (aside, forth) = (random.spread(), random.spread());
            let along_at = file as f64 * along + begun + p.jitter * along * 0.5 * forth;
            let root = own(
                &mut random,
                u * along_at + v * (across_at + p.jitter * across * 0.5 * aside),
            );
            if mask.contains(root.at) {
                set.push(along_at);
                roots.push(root);
            }
        }
        // Where the row comes into the shape with no root near, one
        // more, at the edge: a stroke as far as the first of the row's
        // own, or as far as the shape goes where the row has none
        // there (a part too narrow for them to fall in).
        let mut entered: Option<f64> = None;
        let mut spans = 0;
        let steps = ((u1 - u0) / pace).ceil() as usize + 1;
        for step in 0..=steps {
            let at = u0 + step as f64 * pace;
            let inside = step < steps && mask.contains(u * at + v * across_at);
            match (entered, inside) {
                (None, true) => entered = Some(at),
                (Some(from), false) => {
                    entered = None;
                    spans += 1;
                    let to = at - pace;
                    let first = set
                        .iter()
                        .copied()
                        .filter(|root| *root >= from && *root <= to)
                        .fold(f64::INFINITY, f64::min);
                    let room = if first.is_finite() {
                        first - from - p.spacing
                    } else {
                        to - from
                    };
                    let mut random = Random::of(p.seed, row, i64::MAX - spans);
                    let mut root = own(&mut random, u * from + v * across_at);
                    root.length = root.length.min(room);
                    if root.length >= (p.stroke * KEPT).min(KEPT_MOST).max(p.shortest) {
                        roots.push(root);
                    }
                }
                _ => {}
            }
        }
    }
    roots.sort_by_key(|root| root.turn_of);
    roots
}

/// A root grown into a stroke: along the field, leaning and turning as
/// is its own, as far as its length or the edge, whichever's first.
/// Its length is along its own line.
fn grown(root: &Root, field: &dyn Field, mask: &Mask, step: f64) -> Vec<Point> {
    let heading =
        |at: Point, along: f64| field.heading(at) + root.lean + root.turn * (along / root.length.max(1e-9) - 0.5);
    let mut line = vec![root.at];
    let (mut at, mut along) = (root.at, 0.0);
    while along < root.length - 1e-9 {
        let pace = step.min(root.length - along);
        // (The way at the middle of the pace, which keeps a bend round.)
        let half = at + Point::from_angle(heading(at, along)) * (pace / 2.0);
        let next = at + Point::from_angle(heading(half, along + pace / 2.0)) * pace;
        if !next.is_finite() || !mask.contains(next) {
            break;
        }
        line.push(next);
        (at, along) = (next, along + pace);
    }
    line
}

/// The strokes there are so far, to be asked what's near a place.
struct Near {
    clear: f64,
    cells: HashMap<(i64, i64), Vec<Point>>,
}

impl Near {
    fn new(clear: f64) -> Near {
        Near {
            clear,
            cells: HashMap::new(),
        }
    }

    fn cell(&self, at: Point) -> (i64, i64) {
        ((at.x / self.clear).floor() as i64, (at.y / self.clear).floor() as i64)
    }

    /// Whether any stroke comes within the clearance of `at`.
    fn taken(&self, at: Point) -> bool {
        let (i, j) = self.cell(at);
        (-1..=1).any(|di| {
            (-1..=1).any(|dj| {
                (self.cells.get(&(i + di, j + dj)))
                    .is_some_and(|there| there.iter().any(|other| other.distance(at) < self.clear))
            })
        })
    }

    fn add(&mut self, line: &[Point]) {
        for at in line {
            let cell = self.cell(*at);
            self.cells.entry(cell).or_default().push(*at);
        }
    }
}

/// The strokes as they're drawn, before they're cut into stitches: each
/// from its root to its tip, in the order they were grown. And whether
/// they're further apart than was asked, for being too many.
pub fn drawn(area: &Area, p: &FlowParams) -> (Vec<Vec<Point>>, bool) {
    let sound = [p.stroke, p.spacing, p.length, p.shortest]
        .iter()
        .all(|v| v.is_finite() && *v > 0.0)
        && [p.angle, p.angle_variation, p.curvature, p.jitter, p.padding]
            .iter()
            .all(|v| v.is_finite());
    if !sound || area.is_empty() {
        return (Vec::new(), false);
    }
    let taken_in;
    let inner = if p.padding > 0.0 {
        taken_in = area.offset(-p.padding);
        &taken_in
    } else {
        area
    };
    if inner.is_empty() {
        return (Vec::new(), false);
    }
    let mask = Mask::new(inner);
    let way = Point::from_angle(p.angle);
    let room = (inner.rings().flatten()).fold((f64::INFINITY, f64::NEG_INFINITY), |(least, most), at| {
        (least.min(at.dot(way)), most.max(at.dot(way)))
    });
    let (mut across, mut along) = pitches(p, room.1 - room.0);
    let asked = inner.area() / (across * along);
    let thinned = asked > MOST as f64;
    if thinned {
        let apart = (asked / MOST as f64).sqrt();
        (across, along) = (across * apart, along * apart);
    }
    let field = field(p);
    let clear = p.spacing * CLEAR;
    let step = if p.overlap {
        STEP
    } else {
        // (Close enough that no stroke slips between another's points.)
        STEP.min(clear * 0.7).max(0.05)
    };
    let mut near = Near::new(clear);
    let mut strokes = Vec::new();
    for root in rooted(inner, &mask, p, across, along) {
        let mut line = grown(&root, field.as_ref(), &mask, step.min(root.length / 6.0).max(0.02));
        if !p.overlap {
            let free = line.iter().position(|at| near.taken(*at)).unwrap_or(line.len());
            line.truncate(free);
        }
        let least = (root.length * KEPT).min(KEPT_MOST).max(p.shortest.min(root.length));
        if line.len() < 2 || polyline::length(&line) < least - 1e-9 {
            continue;
        }
        if !p.overlap {
            near.add(&line);
        }
        strokes.push(line);
    }
    (strokes, thinned)
}

/// Needle points along a stroke: stitches all of a length, no longer
/// than `length`, and as many more as it takes for the thread to keep
/// to a bend, but none shorter than `shortest` (a stroke shorter than
/// that is one stitch).
pub fn needled(line: &[Point], length: f64, shortest: f64) -> Vec<Point> {
    let mut points = line.to_vec();
    points.dedup_by(|b, a| a.distance(*b) < 1e-9);
    if points.len() < 2 {
        return points;
    }
    let measured = Measured::new(&points);
    let whole = measured.length();
    let fewest = ((whole / length.max(1e-6)) - 1e-9).ceil().max(1.0) as usize;
    let most = ((whole / shortest.max(1e-6)) + 1e-9).floor().max(1.0) as usize;
    let cut = |stitches: usize| -> Vec<Point> {
        let mut out: Vec<Point> = (0..=stitches)
            .map(|k| measured.at(whole * k as f64 / stitches as f64))
            .collect();
        out[stitches] = points[points.len() - 1];
        out
    };
    // How far the stroke gets from stitches cut so.
    let strays = |sewn: &[Point]| -> f64 {
        let stitches = sewn.len() - 1;
        (0..points.len()).fold(0.0, |most: f64, i| {
            let k = ((measured.along(i) / whole * stitches as f64).floor() as usize).min(stitches - 1);
            most.max(distance_to_segment(points[i], sewn[k], sewn[k + 1]).0)
        })
    };
    let mut stitches = fewest.min(most);
    let mut sewn = cut(stitches);
    while stitches < most && strays(&sewn) > BEND {
        stitches += 1;
        sewn = cut(stitches);
    }
    sewn
}

/// The strokes in a short order: from the one nearest `from`, each
/// time on to the one with an end nearest where the needle is, turned
/// round if that's its far end. An end straight on from the stroke just
/// sewn counts as nearer than one as far off to its side
/// ([`ASIDE`]): thread sewn across to it lies the way the strokes go,
/// and reads as one of them.
fn ordered(strokes: Vec<Vec<Point>>, from: Point, cell: f64) -> Vec<Vec<Point>> {
    let cell = cell.max(0.5);
    let key = |at: Point| ((at.x / cell).floor() as i64, (at.y / cell).floor() as i64);
    // Each stroke's two ends, by where they are.
    let mut ends: HashMap<(i64, i64), Vec<(usize, bool)>> = HashMap::new();
    let (mut low, mut high) = ((i64::MAX, i64::MAX), (i64::MIN, i64::MIN));
    for (k, stroke) in strokes.iter().enumerate() {
        for (far, at) in [(false, stroke[0]), (true, stroke[stroke.len() - 1])] {
            let cell = key(at);
            (low, high) = (
                (low.0.min(cell.0), low.1.min(cell.1)),
                (high.0.max(cell.0), high.1.max(cell.1)),
            );
            ends.entry(cell).or_default().push((k, far));
        }
    }
    let end = |k: usize, far: bool| {
        if far {
            strokes[k][strokes[k].len() - 1]
        } else {
            strokes[k][0]
        }
    };
    let mut done = vec![false; strokes.len()];
    let mut order: Vec<(usize, bool)> = Vec::with_capacity(strokes.len());
    let mut at = from;
    // The way the stroke just sewn lies, once there is one.
    let mut lies: Option<Point> = None;
    for _ in 0..strokes.len() {
        let (i, j) = key(at);
        let furthest = (i - low.0).max(high.0 - i).max(j - low.1).max(high.1 - j).max(0);
        let mut best: Option<(f64, usize, bool)> = None;
        for ring in 0..=furthest {
            // (Nothing in a ring further out is nearer than what's
            // found, once the ring before it is that far.)
            if best.is_some_and(|(found, ..)| found <= (ring - 1).max(0) as f64 * cell) {
                break;
            }
            let on_ring = |di: i64, dj: i64| di.abs().max(dj.abs()) == ring;
            for (di, dj) in (-ring..=ring).flat_map(|di| (-ring..=ring).map(move |dj| (di, dj))) {
                if !on_ring(di, dj) {
                    continue;
                }
                let Some(there) = ends.get_mut(&(i + di, j + dj)) else {
                    continue;
                };
                there.retain(|(k, _)| !done[*k]);
                for (k, far) in there.iter() {
                    let to = end(*k, *far) - at;
                    let aside = lies.map_or(0.0, |lies| to.normalized().cross(lies).abs());
                    let away = to.length() * (1.0 + ASIDE * aside);
                    if best.is_none_or(|(found, ..)| away < found) {
                        best = Some((away, *k, *far));
                    }
                }
            }
        }
        let Some((_, k, far)) = best else {
            break;
        };
        done[k] = true;
        order.push((k, far));
        at = end(k, !far);
        lies = Some((end(k, true) - end(k, false)).normalized()).filter(|lies| lies.is_finite() && lies.length() > 0.5);
    }
    let mut strokes: Vec<Option<Vec<Point>>> = strokes.into_iter().map(Some).collect();
    order
        .into_iter()
        .filter_map(|(k, far)| {
            let mut stroke = strokes[k].take()?;
            if far {
                stroke.reverse();
            }
            Some(stroke)
        })
        .collect()
}

/// The strokes sewn one after another as the connection says: those
/// sewn across to are one piece with the one before, and the rest
/// begin a piece of their own. A way is sewn across only where it's no
/// longer than the jump and stays inside `area` all along, whichever
/// way it lies ([`FlowJoin::Connected`]).
///
/// Going each time to the nearest leaves strokes behind, with nothing
/// near them left to sew: each length sewn without a cut is then taken
/// into another wherever it can be, at an end of it or between two of
/// its strokes, so there are as few cuts as the jump allows.
fn routed(strokes: Vec<Vec<Point>>, area: &Area, p: &FlowParams) -> Vec<Vec<Point>> {
    // Where the needle is and which way it's going: as a stroke is
    // begun, and as it's left.
    type End = (Point, Point);
    let enters = |stroke: &Vec<Point>| -> End { (stroke[0], (stroke[1] - stroke[0]).normalized()) };
    let leaves = |stroke: &Vec<Point>| -> End {
        let n = stroke.len();
        (stroke[n - 1], (stroke[n - 1] - stroke[n - 2]).normalized())
    };
    let sewn_across = |from: End, to: End| -> bool {
        let long = from.0.distance(to.0);
        long <= p.jump && area.contains_segment(from.0, to.0, WAY_STEP)
    };
    // Lengths of strokes, each sewn across to the next.
    let mut chains: Vec<Vec<Vec<Point>>> = Vec::new();
    for stroke in strokes {
        match chains.last_mut() {
            Some(chain) if sewn_across(leaves(&chain[chain.len() - 1]), enters(&stroke)) => chain.push(stroke),
            _ => chains.push(vec![stroke]),
        }
    }
    let turned = |chain: &[Vec<Point>]| -> Vec<Vec<Point>> {
        chain
            .iter()
            .rev()
            .map(|stroke| stroke.iter().rev().copied().collect())
            .collect()
    };
    // The shortest first: a stroke left alone is the easiest to place.
    for _ in 0..MERGES {
        let mut merged = false;
        let mut by_size: Vec<usize> = (0..chains.len()).collect();
        by_size.sort_by_key(|k| chains[*k].len());
        for k in by_size {
            if chains[k].is_empty() {
                continue;
            }
            let (head, tail) = (enters(&chains[k][0]), leaves(&chains[k][chains[k].len() - 1]));
            // (Turned round, it's begun where it ended, going back.)
            let back = |end: End| (end.0, end.1 * -1.0);
            // Where it goes in another: after its stroke `at` (before
            // them all, at 0), and whether it's turned round to.
            let mut place: Option<(usize, usize, bool)> = None;
            'others: for (j, other) in chains.iter().enumerate() {
                if j == k || other.is_empty() {
                    continue;
                }
                for at in 0..=other.len() {
                    let before = at.checked_sub(1).map(|i| leaves(&other[i]));
                    let after = other.get(at).map(enters);
                    for (turn, from, to) in [(false, head, tail), (true, back(tail), back(head))] {
                        let reach = |a: End, b: End| a.0.distance(b.0) <= p.jump;
                        if before.is_none_or(|before| reach(before, from))
                            && after.is_none_or(|after| reach(to, after))
                            && before.is_none_or(|before| sewn_across(before, from))
                            && after.is_none_or(|after| sewn_across(to, after))
                        {
                            place = Some((j, at, turn));
                            break 'others;
                        }
                    }
                }
            }
            if let Some((j, at, turn)) = place {
                let taken = std::mem::take(&mut chains[k]);
                let taken = if turn { turned(&taken) } else { taken };
                chains[j].splice(at..at, taken);
                merged = true;
            }
        }
        chains.retain(|chain| !chain.is_empty());
        if !merged {
            break;
        }
    }
    chains
        .into_iter()
        .map(|chain| {
            let mut piece: Vec<Point> = Vec::new();
            for stroke in chain {
                if let Some(from) = piece.last().copied() {
                    let to = stroke[0];
                    if from.distance(to) > p.length {
                        let across = running::run(&[from, to], p.length);
                        piece.extend(&across[1..across.len() - 1]);
                    }
                    piece.extend(&stroke[usize::from(from.distance(to) < 1e-9)..]);
                } else {
                    piece = stroke;
                }
            }
            piece
        })
        .collect()
}

/// The strokes strung into lengths as the engine does it left to
/// itself ([`FlowJoin::Auto`]): a stroke's tip is sewn across to the
/// root of one further on only where the way lies as both strokes go
/// ([`IN_LINE`]), so it reads as one of them and never as a rung
/// between two; where it's no longer than the jump; where it stays
/// inside `area`; and, where strokes keep clear of one another
/// (`taken`), where it comes near no other stroke on its way. The
/// shortest ways first, a tip to one root and a root from one tip.
/// The strokes are as they were: nothing of one is moved to meet
/// another.
fn strung(strokes: Vec<Vec<Point>>, area: &Area, p: &FlowParams, taken: Option<&Near>) -> Vec<Vec<Point>> {
    let cell = p.jump.max(0.5);
    let key = |at: Point| ((at.x / cell).floor() as i64, (at.y / cell).floor() as i64);
    let mut roots: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (k, stroke) in strokes.iter().enumerate() {
        roots.entry(key(stroke[0])).or_default().push(k);
    }
    // Every way there could be, from a tip to a root.
    let mut ways: Vec<(f64, usize, usize)> = Vec::new();
    for (a, stroke) in strokes.iter().enumerate() {
        let n = stroke.len();
        let (tip, going) = (stroke[n - 1], (stroke[n - 1] - stroke[n - 2]).normalized());
        let (i, j) = key(tip);
        for (di, dj) in (-1..=1).flat_map(|di| (-1..=1).map(move |dj| (di, dj))) {
            for b in roots.get(&(i + di, j + dj)).into_iter().flatten().copied() {
                if a == b {
                    continue;
                }
                let next = &strokes[b];
                let (root, begun) = (next[0], (next[1] - next[0]).normalized());
                let way = root - tip;
                let long = way.length();
                if long > p.jump {
                    continue;
                }
                let in_line = long < TOUCH || (way.dot(going) >= long * IN_LINE && way.dot(begun) >= long * IN_LINE);
                // (Its middle, clear of its own two strokes' ends.)
                let crowded = taken.is_some_and(|taken| {
                    let steps = (long / (taken.clear * 0.5)).ceil().max(1.0) as usize;
                    (1..steps)
                        .map(|step| tip.lerp(root, step as f64 / steps as f64))
                        .any(|at| {
                            at.distance(tip) >= taken.clear && at.distance(root) >= taken.clear && taken.taken(at)
                        })
                });
                if in_line && !crowded && area.contains_segment(tip, root, WAY_STEP) {
                    ways.push((long, a, b));
                }
            }
        }
    }
    ways.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut next: Vec<Option<usize>> = vec![None; strokes.len()];
    let mut led: Vec<bool> = vec![false; strokes.len()];
    for (_, a, b) in ways {
        if next[a].is_some() || led[b] {
            continue;
        }
        // (Never round in a ring: `b` mustn't lead back to `a`.)
        let mut at = b;
        while let Some(on) = next[at] {
            at = on;
        }
        if at == a {
            continue;
        }
        next[a] = Some(b);
        led[b] = true;
    }
    let mut strokes: Vec<Option<Vec<Point>>> = strokes.into_iter().map(Some).collect();
    let mut pieces = Vec::new();
    // (From each stroke no other leads to.)
    let firsts: Vec<usize> = (0..led.len()).filter(|k| !led[*k]).collect();
    for first in firsts {
        let mut piece: Vec<Point> = Vec::new();
        let mut at = Some(first);
        while let Some(k) = at {
            let Some(stroke) = strokes[k].take() else {
                break;
            };
            if let Some(from) = piece.last().copied() {
                let to = stroke[0];
                if from.distance(to) > p.length {
                    let across = running::run(&[from, to], p.length);
                    piece.extend(&across[1..across.len() - 1]);
                }
                piece.extend(&stroke[usize::from(from.distance(to) < 1e-9)..]);
            } else {
                piece = stroke;
            }
            at = next[k];
        }
        pieces.push(piece);
    }
    pieces
}

/// A flow over `area`: its strokes in stitches, joined as its
/// connection says.
pub fn flow(area: &Area, p: &FlowParams) -> Flow {
    let (lines, thinned) = drawn(area, p);
    let shortest = p.shortest.min(p.length);
    let strokes: Vec<Vec<Point>> = lines
        .iter()
        .map(|line| running::passes(&needled(line, p.length, shortest), p.passes))
        .filter(|sewn| sewn.len() >= 2)
        .collect();
    let count = strokes.len();
    let pieces = match p.connection {
        FlowJoin::Auto => {
            // Where the strokes are, for a way sewn across to keep
            // clear of them as they do of one another.
            let taken = (!p.overlap).then(|| {
                let mut near = Near::new(p.spacing * CLEAR);
                lines.iter().for_each(|line| near.add(line));
                near
            });
            strung(strokes, area, p, taken.as_ref())
        }
        FlowJoin::Connected => {
            let cell = (p.spacing + p.stroke / 2.0).max(p.jump);
            routed(ordered(strokes, area.bounds().min, cell), area, p)
        }
        // (Each a piece of its own: the plan sews them in a short
        // order.)
        FlowJoin::Jump | FlowJoin::Trim => strokes,
    };
    Flow {
        pieces,
        between: match p.connection {
            // (Thread carried uncut lies across the strokes, in sight:
            // only where that's asked for.)
            FlowJoin::Jump => Joins::Carried(p.jump),
            FlowJoin::Auto => Joins::Close,
            FlowJoin::Connected | FlowJoin::Trim => Joins::Cut,
        },
        strokes: count,
        thinned,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{FillRule, Rect};

    fn params(pattern: FlowPattern) -> FlowParams {
        crate::model::FlowStitch::default().with_pattern(pattern).params()
    }

    fn square(side: f64) -> Area {
        Area::rect(Rect {
            min: pt(0.0, 0.0),
            max: pt(side, side),
        })
    }

    fn round(radius: f64, at: Point) -> Vec<Point> {
        (0..96)
            .map(|k| at + Point::from_angle(TAU * f64::from(k) / 96.0) * radius)
            .collect()
    }

    /// A ring with a hole through it.
    fn donut() -> Area {
        Area::from_rings(
            &[round(25.0, pt(30.0, 30.0)), round(10.0, pt(30.0, 30.0))],
            FillRule::EvenOdd,
        )
    }

    /// A five-pointed star: its sides turn in between the points.
    fn star() -> Area {
        let ring: Vec<Point> = (0..10)
            .map(|k| {
                let radius = if k % 2 == 0 { 30.0 } else { 12.0 };
                pt(35.0, 35.0) + Point::from_angle(TAU * f64::from(k) / 10.0 - TAU / 4.0) * radius
            })
            .collect();
        Area::from_rings(&[ring], FillRule::NonZero)
    }

    fn chord(line: &[Point]) -> Point {
        line[line.len() - 1] - line[0]
    }

    /// How far a line gets from the straight way between its ends.
    fn bent(line: &[Point]) -> f64 {
        (line.iter()).fold(0.0, |most: f64, at| {
            most.max(distance_to_segment(*at, line[0], line[line.len() - 1]).0)
        })
    }

    #[test]
    fn the_same_seed_makes_the_same_strokes_and_another_makes_others() {
        for pattern in FlowPattern::ALL {
            let p = params(pattern);
            let first = flow(&star(), &p);
            assert!(first.strokes > 10, "{pattern:?}: {}", first.strokes);
            assert_eq!(first, flow(&star(), &p), "{pattern:?}");
            let other = flow(&star(), &FlowParams { seed: 2, ..p.clone() });
            assert!(other.strokes > 10);
            assert_ne!(first.pieces, other.pieces, "{pattern:?}");
        }
    }

    #[test]
    fn strokes_keep_inside_the_shape_and_out_of_its_holes() {
        for (area, name) in [(square(40.0), "square"), (donut(), "donut"), (star(), "star")] {
            for pattern in FlowPattern::ALL {
                for connection in [FlowJoin::Auto, FlowJoin::Connected, FlowJoin::Jump, FlowJoin::Trim] {
                    let p = FlowParams {
                        connection,
                        ..params(pattern)
                    };
                    // As drawn: every point within the padding's edge.
                    let within = area.offset(-(p.padding - 0.02));
                    let (lines, _) = drawn(&area, &p);
                    assert!(lines.len() > 10, "{name} {pattern:?}");
                    for at in lines.iter().flatten() {
                        assert!(within.contains(*at), "{name} {pattern:?}: {at:?} past the padding");
                    }
                    // As sewn: every stitch inside the shape all along,
                    // the ways sewn across among them.
                    let sewn = flow(&area, &p);
                    for stitch in sewn.pieces.iter().flat_map(|piece| piece.windows(2)) {
                        assert!(
                            area.contains_segment(stitch[0], stitch[1], 0.1),
                            "{name} {pattern:?} {connection:?}: a stitch leaves the shape at {stitch:?}"
                        );
                    }
                }
            }
        }
        // Nothing in the hole, and nothing sewn across it.
        let sewn = flow(&donut(), &params(FlowPattern::Fur));
        for at in sewn.pieces.iter().flatten() {
            assert!(at.distance(pt(30.0, 30.0)) > 10.0, "{at:?} is in the hole");
        }
    }

    #[test]
    fn a_strokes_length_is_its_own_and_as_unlike_as_is_said() {
        // Room for every stroke, and nothing to cut one short.
        let even = FlowParams {
            stroke: 6.0,
            stroke_variation: 0.0,
            overlap: true,
            padding: 0.0,
            ..params(FlowPattern::Fur)
        };
        let whole = |line: &Vec<Point>| {
            line.iter()
                .all(|at| at.x > 8.0 && at.x < 52.0 && at.y > 8.0 && at.y < 52.0)
        };
        let lengths = |p: &FlowParams| -> Vec<f64> {
            (drawn(&square(60.0), p).0.iter())
                .filter(|line| whole(line))
                .map(|line| polyline::length(line))
                .collect()
        };
        let all = lengths(&even);
        assert!(all.len() > 50);
        // (Along its own line: a bent one is no shorter.)
        assert!(all.iter().all(|length| (length - 6.0).abs() < 1e-6), "{all:?}");
        let unlike = lengths(&FlowParams {
            stroke_variation: 0.5,
            ..even.clone()
        });
        let (least, most) = unlike
            .iter()
            .fold((f64::MAX, 0.0_f64), |(a, b), l| (a.min(*l), b.max(*l)));
        assert!(least >= 3.0 - 1e-6 && most <= 9.0 + 1e-6, "{least} {most}");
        assert!(most - least > 3.0, "{least} {most}");
    }

    #[test]
    fn strokes_go_the_way_thats_said_and_turn_from_it_no_further_than_is_said() {
        for degrees in [0.0_f64, 70.0, 200.0] {
            let p = FlowParams {
                angle: degrees.to_radians(),
                angle_variation: 20f64.to_radians(),
                curvature: 0.0,
                ..params(FlowPattern::Fur)
            };
            let (lines, _) = drawn(&square(50.0), &p);
            assert!(lines.len() > 50);
            let way = Point::from_angle(p.angle);
            let mut leans = Vec::new();
            for line in &lines {
                let lean = chord(line).normalized().cross(way).asin().abs();
                assert!(
                    chord(line).dot(way) > 0.0 && lean <= p.angle_variation + 1e-6,
                    "{degrees}: {lean}"
                );
                // (With no curvature, straight.)
                assert!(bent(line) < 1e-6);
                leans.push(lean);
            }
            assert!(leans.iter().any(|lean| *lean > 5f64.to_radians()));
            // With none, every one the same way.
            let (lines, _) = drawn(
                &square(50.0),
                &FlowParams {
                    angle_variation: 0.0,
                    ..p
                },
            );
            assert!(lines.iter().all(|line| chord(line).normalized().distance(way) < 1e-6));
        }
    }

    #[test]
    fn curvature_bends_a_stroke() {
        let straight = FlowParams {
            curvature: 0.0,
            overlap: true,
            ..params(FlowPattern::Fur)
        };
        let most_bent = |p: &FlowParams| {
            drawn(&square(50.0), p)
                .0
                .iter()
                .map(|line| bent(line))
                .fold(0.0, f64::max)
        };
        assert!(most_bent(&straight) < 1e-6);
        let some = most_bent(&FlowParams {
            curvature: 0.3,
            ..straight.clone()
        });
        let much = most_bent(&FlowParams {
            curvature: 0.9,
            ..straight.clone()
        });
        assert!(some > 0.1 && much > some * 2.0, "{some} {much}");
        // A strand of hair swings from side to side along its length.
        let hair = FlowParams {
            curvature: 0.7,
            ..params(FlowPattern::Hair)
        };
        assert!(most_bent(&hair) > 0.5);
    }

    #[test]
    fn strokes_that_may_not_overlap_keep_clear_of_one_another() {
        for pattern in FlowPattern::ALL {
            let p = params(pattern);
            let (lines, _) = drawn(&star(), &p);
            let clear = p.spacing * CLEAR;
            let mut nearest = f64::MAX;
            for (k, line) in lines.iter().enumerate() {
                for other in &lines[k + 1..] {
                    for at in line {
                        for there in other {
                            nearest = nearest.min(at.distance(*there));
                        }
                    }
                }
            }
            assert!(nearest >= clear - 1e-9, "{pattern:?}: {nearest} < {clear}");
            // Let to, some do.
            let (lines, _) = drawn(
                &star(),
                &FlowParams {
                    overlap: true,
                    angle_variation: 1.0,
                    ..p
                },
            );
            let crossed = lines.iter().enumerate().any(|(k, line)| {
                lines[k + 1..].iter().any(|other| {
                    line.windows(2).any(|a| {
                        (other.windows(2)).any(|b| crate::geom::segment_intersection(a[0], a[1], b[0], b[1]).is_some())
                    })
                })
            });
            assert!(crossed || pattern == FlowPattern::Hair, "{pattern:?}");
        }
    }

    #[test]
    fn a_stroke_is_cut_into_stitches_of_the_length_asked_and_none_too_short() {
        // Ten millimetres in stitches of two: five of them.
        let line = [pt(0.0, 0.0), pt(10.0, 0.0)];
        let sewn = needled(&line, 2.0, 0.5);
        assert_eq!(sewn.len(), 6);
        assert!(sewn.windows(2).all(|s| (s[0].distance(s[1]) - 2.0).abs() < 1e-9));
        // The stroke no longer, the stitches longer: fewer of them.
        assert_eq!(needled(&line, 5.0, 0.5).len(), 3);
        // A tight bend takes more, to keep to it: but none shorter than
        // the shortest.
        let arc: Vec<Point> = (0..=40)
            .map(|k| Point::from_angle(f64::from(k) / 40.0 * 2.0) * 3.0)
            .collect();
        let round = needled(&arc, 4.0, 0.5);
        assert!(round.len() > 3, "{}", round.len());
        let coarse = needled(&arc, 4.0, 2.5);
        assert!(coarse.len() < round.len());
        assert!(coarse.windows(2).all(|s| s[0].distance(s[1]) > 2.0));
        // Every stitch of a flow: within the two.
        let p = FlowParams {
            connection: FlowJoin::Trim,
            ..params(FlowPattern::Hair)
        };
        let sewn = flow(&star(), &p);
        assert!(sewn.pieces.len() > 10);
        for piece in &sewn.pieces {
            for stitch in piece.windows(2) {
                let long = stitch[0].distance(stitch[1]);
                assert!(long <= p.length + 1e-9, "{long}");
                assert!(long >= p.shortest - 1e-9 || piece.len() == 2, "{long}");
            }
        }
        // Twice over: there and back, ending where it began.
        let twice = flow(&star(), &FlowParams { passes: 2, ..p });
        assert!(twice.pieces.iter().all(|piece| piece[0] == piece[piece.len() - 1]));
    }

    #[test]
    fn strokes_are_joined_as_the_connection_says() {
        let area = square(40.0);
        let with = |connection: FlowJoin| {
            flow(
                &area,
                &FlowParams {
                    connection,
                    ..params(FlowPattern::Fur)
                },
            )
        };
        // Cut after each, or carried to each: a piece a stroke.
        let trimmed = with(FlowJoin::Trim);
        assert!(trimmed.strokes > 100, "{}", trimmed.strokes);
        assert_eq!((trimmed.pieces.len(), trimmed.between), (trimmed.strokes, Joins::Cut));
        let jumped = with(FlowJoin::Jump);
        assert_eq!(
            (jumped.pieces.len(), jumped.between),
            (jumped.strokes, Joins::Carried(3.0))
        );
        // Sewn across where it's near: fewer pieces, and no way sewn
        // across longer than the jump. Whichever way it lies
        // (Connected), a few lengths and no more; left to the engine,
        // only along the strokes, never as a rung from one to the one
        // beside it: every stitch lies much as the strokes go.
        for (connection, between, fewer) in [
            (FlowJoin::Auto, Joins::Close, 0.7),
            (FlowJoin::Connected, Joins::Cut, 0.2),
        ] {
            let sewn = with(connection);
            assert_eq!((sewn.strokes, sewn.between), (trimmed.strokes, between));
            assert!(
                (sewn.pieces.len() as f64) < sewn.strokes as f64 * fewer,
                "{connection:?}: {} pieces of {} strokes",
                sewn.pieces.len(),
                sewn.strokes
            );
            for stitch in sewn.pieces.iter().flat_map(|piece| piece.windows(2)) {
                let way = stitch[1] - stitch[0];
                assert!(way.length() <= 3.0 + 1e-9);
                if connection == FlowJoin::Auto && way.length() > TOUCH {
                    // (Strokes lean 15 degrees at most and turn 40 from
                    // end to end; a way across, 40 from either.)
                    assert!(way.normalized().x > 0.3, "a rung: {stitch:?}");
                }
            }
        }
        // A shorter jump, more pieces.
        let short = flow(
            &area,
            &FlowParams {
                jump: 1.0,
                ..params(FlowPattern::Fur)
            },
        );
        assert!(short.pieces.len() > with(FlowJoin::Auto).pieces.len());
        // The strokes themselves are the same however they're joined.
        let stitches = |sewn: &Flow| sewn.pieces.iter().map(Vec::len).sum::<usize>();
        assert_eq!(stitches(&trimmed), stitches(&jumped));
    }

    #[test]
    fn the_patterns_are_unlike_one_another() {
        let area = square(60.0);
        let seen = |pattern: FlowPattern| {
            let (lines, _) = drawn(&area, &params(pattern));
            let long = lines.iter().map(|line| polyline::length(line)).sum::<f64>() / lines.len() as f64;
            let ways: Vec<f64> = lines.iter().map(|line| chord(line).angle()).collect();
            let mean = ways.iter().sum::<f64>() / ways.len() as f64;
            let spread = (ways.iter().map(|way| (way - mean).powi(2)).sum::<f64>() / ways.len() as f64).sqrt();
            (long, spread)
        };
        let (fur, hair, scatter) = (
            seen(FlowPattern::Fur),
            seen(FlowPattern::Hair),
            seen(FlowPattern::Scatter),
        );
        // Hair is long; scattered strokes go every way.
        assert!(hair.0 > fur.0 * 1.8, "{hair:?} {fur:?}");
        assert!(scatter.1 > fur.1 * 1.8, "{scatter:?} {fur:?}");
    }

    #[test]
    fn what_cant_be_sewn_is_nothing_and_too_many_strokes_are_thinned() {
        let p = params(FlowPattern::Fur);
        // No shape, a shape the padding leaves nothing of, numbers that
        // aren't numbers.
        assert!(flow(&Area::empty(), &p).pieces.is_empty());
        assert!(flow(&square(0.5), &p).pieces.is_empty());
        for broken in [
            FlowParams {
                stroke: f64::NAN,
                ..p.clone()
            },
            FlowParams {
                spacing: 0.0,
                ..p.clone()
            },
            FlowParams {
                angle: f64::INFINITY,
                ..p.clone()
            },
        ] {
            assert!(flow(&square(30.0), &broken).pieces.is_empty());
        }
        // A stroke longer than the shape is as long as the shape lets it.
        let long = flow(
            &square(6.0),
            &FlowParams {
                stroke: 40.0,
                ..p.clone()
            },
        );
        assert!(long.strokes > 0);
        // The closest spacing over a large shape: no more than the most.
        let close = FlowParams {
            stroke: 0.5,
            spacing: 0.2,
            overlap: true,
            ..p
        };
        let (lines, thinned) = drawn(&square(120.0), &close);
        assert!(thinned && lines.len() <= MOST + MOST / 10, "{}", lines.len());
        assert!(!drawn(&square(20.0), &params(FlowPattern::Fur)).1);
    }

    /// Every pattern as it's sewn, as SVGs on what the test prints: to
    /// look at, asked for by name. A length sewn without a cut begins
    /// at a red dot.
    #[test]
    #[ignore = "prints pictures to look at"]
    fn pictures_of_the_patterns() {
        let picture = |area: &Area, sewn: &Flow| -> String {
            let mut svg = String::from(
                "<svg xmlns='http://www.w3.org/2000/svg' viewBox='-2 -2 44 46' width='1320' height='1380'>\
                 <rect x='-2' y='-2' width='44' height='46' fill='white'/>",
            );
            let bounds = area.bounds();
            let fit = 40.0 / bounds.width().max(bounds.height());
            svg += &format!(
                "<g transform='scale({fit}) translate({} {})'>",
                -bounds.min.x, -bounds.min.y
            );
            for ring in area.rings() {
                let d: Vec<String> = ring.iter().map(|q| format!("{:.2},{:.2}", q.x, q.y)).collect();
                svg += &format!(
                    "<polygon points='{}' fill='#f3efe6' fill-opacity='0.6' stroke='#bbb' stroke-width='0.15'/>",
                    d.join(" ")
                );
            }
            for piece in &sewn.pieces {
                let d: Vec<String> = piece.iter().map(|q| format!("{:.2},{:.2}", q.x, q.y)).collect();
                svg += &format!(
                    "<polyline points='{}' fill='none' stroke='#5b3a1e' stroke-width='0.3' stroke-linejoin='round' stroke-linecap='round'/>",
                    d.join(" ")
                );
                svg += &format!(
                    "<circle cx='{:.2}' cy='{:.2}' r='0.35' fill='#d22'/>",
                    piece[0].x, piece[0].y
                );
            }
            svg += &format!(
                "</g><text x='-1' y='43.4' font-size='1.6' font-family='Helvetica'>{} strokes, {} lengths</text></svg>",
                sewn.strokes,
                sewn.pieces.len()
            );
            svg
        };
        let areas = [("square", square(40.0)), ("donut", donut()), ("star", star())];
        for pattern in FlowPattern::ALL {
            for (shape, area) in &areas {
                for (connection, how) in [(FlowJoin::Auto, "auto"), (FlowJoin::Trim, "trim")] {
                    let p = FlowParams {
                        connection,
                        ..params(pattern)
                    };
                    println!(
                        "PICTURE {}-{shape}-{how} {}",
                        pattern.name(),
                        picture(area, &flow(area, &p))
                    );
                }
            }
        }
        for preset in crate::model::FlowPreset::ALL {
            let p = preset.applied(&crate::model::FlowStitch::default()).params();
            let area = square(40.0);
            println!("PICTURE preset-{preset:?} {}", picture(&area, &flow(&area, &p)));
        }
    }
}
