//! Flow Run: an area sewn with strokes of running stitch, each a short
//! line of its own with cloth between them, as fur, hair and grass are
//! drawn with a pen.
//!
//! It's made in steps, each knowing nothing of the next:
//! 1. the area is taken in by the padding, and a [`Mask`] made of it;
//! 2. the [`Field`] is made, which says which way strokes go at any
//!    place: the same way everywhere, along guide lines, from a point
//!    or along the outline (`base`);
//! 3. roots are set out: in rows where the way is the same everywhere
//!    (`rooted`), and along lines that follow the field, evenly apart,
//!    where it isn't (`rooted_along`); each moved off its even place;
//! 4. each root grows into a stroke along the field, and stops at the
//!    edge (`grown`); a feather's barbs leave its stem (`feather`) and
//!    curls are drawn round where they stand (`curls`);
//! 5. unless strokes may overlap, one is cut short where it comes near
//!    another, or left out, and where that leaves the cloth bare a
//!    stroke more is put ([`Settled`]);
//! 6. each stroke is cut into stitches ([`needled`]);
//! 7. the strokes are put in a short order and joined into pieces as
//!    the connection says (`routed`, `strung`, `plumed`).
//!
//! The same settings and the same seed make the same strokes, always.

use crate::geom::polyline::{self, Measured};
use crate::geom::{Area, Point, distance_to_segment, pt};
use crate::model::{FlowDirection, FlowJoin, FlowPattern};
use crate::stitch::{Joins, running};
use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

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
    /// What says the way strokes go, of a pattern that has none of its
    /// own.
    pub direction: FlowDirection,
    /// The guide lines, each as the points along it from its first to
    /// its last.
    pub guides: Vec<Vec<Point>>,
    /// The point strokes go from or to. None: the middle of the area.
    pub centre: Option<Point>,
    /// To the point, not from it.
    pub inward: bool,
    /// How far strokes are turned from the way a point or the outline
    /// gives, radians.
    pub turn: f64,
    /// The angle a feather's barbs leave its stem at, radians.
    pub branch: f64,
    /// A feather's barbs leave by turns, each its own length.
    pub staggered: bool,
    /// How many times round a curl goes.
    pub turns: f64,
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
/// How far from every stroke a place is, for the spacing, to be bare
/// cloth that a stroke more is put on.
const BARE: f64 = 1.15;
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
/// How much shorter the way across to the next stroke must be from a
/// place back along the one just sewn than from its tip, for the
/// needle to go back there first.
const BACK: f64 = 0.6;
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

/// From a point, or to it, turned by so much from that.
pub struct Around {
    pub centre: Point,
    pub inward: bool,
    pub turn: f64,
}

impl Field for Around {
    fn heading(&self, at: Point) -> f64 {
        let out = at - self.centre;
        let way = if out.length() > 1e-9 { out.angle() } else { 0.0 };
        way + if self.inward { PI } else { 0.0 } + self.turn
    }
}

/// The way of the guide lines near a place: each line's way where it
/// comes nearest, the nearer the line the more it counts, so the way
/// turns smoothly from one line's to another's between them. Where the
/// lines about a place go against one another and say nothing between
/// them, the nearest one's way is taken.
pub struct Guided {
    lines: Vec<Vec<Point>>,
}

/// How far from a guide line its say is halved again and again, mm:
/// what keeps a place on a line from being that line's alone.
const GUIDE_SOFT: f64 = 0.5;
/// How much of a way guide lines must agree on, of all they say, for
/// it to be the way: less, and the nearest line's is.
const GUIDES_AGREE: f64 = 0.2;

impl Guided {
    /// None, with no line to follow.
    pub fn new(lines: &[Vec<Point>]) -> Option<Guided> {
        let lines: Vec<Vec<Point>> = (lines.iter())
            .filter(|line| line.len() >= 2 && polyline::length(line) > 1e-6)
            .cloned()
            .collect();
        (!lines.is_empty()).then_some(Guided { lines })
    }
}

impl Field for Guided {
    fn heading(&self, at: Point) -> f64 {
        let mut sum = Point::ZERO;
        let mut weight = 0.0;
        let mut nearest = (f64::INFINITY, Point::new(1.0, 0.0));
        for line in &self.lines {
            // Where this line comes nearest, and which way it goes there.
            let mut best = (f64::INFINITY, Point::new(1.0, 0.0));
            for pair in line.windows(2) {
                let far = distance_to_segment(at, pair[0], pair[1]).0;
                if far < best.0 && pair[0].distance(pair[1]) > 1e-9 {
                    best = (far, (pair[1] - pair[0]).normalized());
                }
            }
            if !best.0.is_finite() {
                continue;
            }
            let counts = 1.0 / (best.0 * best.0 + GUIDE_SOFT * GUIDE_SOFT);
            sum += best.1 * counts;
            weight += counts;
            if best.0 < nearest.0 {
                nearest = best;
            }
        }
        if weight > 0.0 && sum.length() / weight >= GUIDES_AGREE {
            sum.angle()
        } else {
            nearest.1.angle()
        }
    }
}

/// Along the outline: at each place the way the nearest edge goes,
/// with the shape's inside always to the same hand, turned by so much
/// from that (a quarter turn is in from the edge).
pub struct Along {
    edges: Edges,
    pub turn: f64,
}

impl Field for Along {
    fn heading(&self, at: Point) -> f64 {
        match self.edges.nearest(at) {
            Some((on, edge)) => {
                // In from the edge: from where it's nearest to here. (On
                // the edge itself, a quarter turn from the edge's way.)
                let inward = at - on;
                let inward = if inward.length() > 1e-7 {
                    inward.angle()
                } else {
                    edge.angle() + FRAC_PI_2
                };
                inward - FRAC_PI_2 + self.turn
            }
            None => self.turn,
        }
    }
}

/// The edges of some rings, to be asked which is nearest a place:
/// kept by the squares of the cloth they go through.
struct Edges {
    min: Point,
    cell: f64,
    wide: usize,
    tall: usize,
    cells: Vec<Vec<(Point, Point)>>,
}

impl Edges {
    fn new<'a>(rings: impl Iterator<Item = &'a Vec<Point>>) -> Edges {
        let edges: Vec<(Point, Point)> = rings
            .flat_map(|ring| (0..ring.len()).map(move |k| (ring[k], ring[(k + 1) % ring.len()])))
            .filter(|(a, b)| a.is_finite() && b.is_finite() && a.distance(*b) > 1e-9)
            .collect();
        let (mut min, mut max) = (
            pt(f64::INFINITY, f64::INFINITY),
            pt(f64::NEG_INFINITY, f64::NEG_INFINITY),
        );
        for (a, b) in &edges {
            for at in [a, b] {
                (min, max) = (
                    pt(min.x.min(at.x), min.y.min(at.y)),
                    pt(max.x.max(at.x), max.y.max(at.y)),
                );
            }
        }
        if edges.is_empty() {
            (min, max) = (Point::ZERO, Point::ZERO);
        }
        let cell = ((max.x - min.x).max(max.y - min.y) / 64.0).max(0.5);
        let wide = ((max.x - min.x) / cell).floor() as usize + 1;
        let tall = ((max.y - min.y) / cell).floor() as usize + 1;
        let mut cells = vec![Vec::new(); wide * tall];
        for (a, b) in edges {
            let column = |x: f64| (((x - min.x) / cell).floor().max(0.0) as usize).min(wide - 1);
            let row = |y: f64| (((y - min.y) / cell).floor().max(0.0) as usize).min(tall - 1);
            for j in row(a.y.min(b.y))..=row(a.y.max(b.y)) {
                for i in column(a.x.min(b.x))..=column(a.x.max(b.x)) {
                    cells[j * wide + i].push((a, b));
                }
            }
        }
        Edges {
            min,
            cell,
            wide,
            tall,
            cells,
        }
    }

    /// Where the edges come nearest `at`, and which way the edge goes
    /// there.
    fn nearest(&self, at: Point) -> Option<(Point, Point)> {
        let i = (((at.x - self.min.x) / self.cell).floor().max(0.0) as i64).min(self.wide as i64 - 1);
        let j = (((at.y - self.min.y) / self.cell).floor().max(0.0) as i64).min(self.tall as i64 - 1);
        let furthest = (self.wide.max(self.tall)) as i64;
        let mut best: Option<(f64, Point, Point)> = None;
        for ring in 0..=furthest {
            // (Nothing in a ring further out is nearer than what's
            // found, once the ring before it is that far.)
            if best.is_some_and(|(found, ..)| found <= (ring - 1).max(0) as f64 * self.cell) {
                break;
            }
            for (di, dj) in (-ring..=ring).flat_map(|di| (-ring..=ring).map(move |dj| (di, dj))) {
                if di.abs().max(dj.abs()) != ring {
                    continue;
                }
                let (ci, cj) = (i + di, j + dj);
                if ci < 0 || cj < 0 || ci >= self.wide as i64 || cj >= self.tall as i64 {
                    continue;
                }
                for (a, b) in &self.cells[cj as usize * self.wide + ci as usize] {
                    let (far, t) = distance_to_segment(at, *a, *b);
                    if best.is_none_or(|(found, ..)| far < found) {
                        best = Some((far, a.lerp(*b, t), (*b - *a).normalized()));
                    }
                }
            }
        }
        best.map(|(_, on, edge)| (on, edge))
    }
}

/// A way that swings from side to side as it goes, in waves a little
/// out of step from one side of the cloth to the other: about the way
/// another field gives.
pub struct Waves<'a> {
    pub about: Box<dyn Field + 'a>,
    /// How far to either side, radians.
    pub swing: f64,
    /// How long a wave is, mm.
    pub wave: f64,
    /// How far out of step the waves get across the way, radians.
    pub drift: f64,
}

impl Field for Waves<'_> {
    fn heading(&self, at: Point) -> f64 {
        let angle = self.about.heading(at);
        let along = Point::from_angle(angle);
        let (u, v) = (at.dot(along), at.dot(along.perp()));
        angle + self.swing * (TAU * u / self.wave + self.drift * (TAU * v / (self.wave * 2.5)).sin()).sin()
    }
}

/// The way strokes go before anything of a pattern's own is added to
/// it, over `area`: and whether that's the same way everywhere.
fn base<'a>(area: &'a Area, p: &FlowParams) -> (Box<dyn Field + 'a>, bool) {
    let around = || -> Box<dyn Field + 'a> {
        Box::new(Around {
            centre: p.centre.unwrap_or(area.bounds().center()),
            inward: p.inward,
            turn: p.turn,
        })
    };
    match (p.pattern, p.direction) {
        (FlowPattern::Radial, _) => (around(), false),
        (FlowPattern::Feather | FlowPattern::Curly, _) => (Box::new(Straight(p.angle)), true),
        (_, FlowDirection::Radial) => (around(), false),
        (_, FlowDirection::Boundary) => (
            Box::new(Along {
                edges: Edges::new(area.rings()),
                turn: p.turn,
            }),
            false,
        ),
        (_, FlowDirection::Guides) => match Guided::new(&p.guides) {
            Some(guided) => (Box::new(guided), false),
            None => (Box::new(Straight(p.angle)), true),
        },
        (_, FlowDirection::Angle) => (Box::new(Straight(p.angle)), true),
    }
}

/// The field a pattern's strokes follow, about the way `about` gives.
fn field<'a>(about: Box<dyn Field + 'a>, p: &FlowParams) -> Box<dyn Field + 'a> {
    match p.pattern {
        FlowPattern::Hair => Box::new(Waves {
            about,
            swing: p.curvature * SWING,
            wave: (p.stroke * WAVE).clamp(WAVES.0, WAVES.1),
            drift: p.curvature_variation * 2.5,
        }),
        _ => about,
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
        FlowPattern::Fur | FlowPattern::Hair | FlowPattern::Radial | FlowPattern::Feather => (p.spacing, along),
        FlowPattern::Scatter => {
            let even = (p.spacing * along).sqrt();
            (even, even)
        }
        // (A curl is as wide as its stroke is long, and stands in a
        // square of its own.)
        FlowPattern::Curly => (p.stroke + p.spacing, p.stroke + p.spacing),
    }
}

/// What's a root's own, of its numbers: how long its stroke is, how
/// far it leans and how it bends. (All of them are drawn, whatever
/// becomes of it: what's set of one thing leaves the others as they
/// were.)
fn own(p: &FlowParams, random: &mut Random, at: Point) -> Root {
    let (longer, lean, bend, turn_of) = (random.spread(), random.bell(), random.spread(), random.next());
    let turn = match p.pattern {
        FlowPattern::Hair => 0.0,
        _ => p.curvature * ARC * (1.0 + p.curvature_variation * 1.5 * bend),
    };
    Root {
        at,
        length: p.stroke * (1.0 + p.stroke_variation * longer),
        lean: p.angle_variation * lean,
        turn,
        turn_of,
    }
}

/// The roots over `inner`, in rows along the way strokes go: each row
/// begun at its own place, each root moved off its even place by the
/// jitter. `across`, `along`: how far apart they're set.
///
/// `entered`: one more root where a row comes into the shape with none
/// near, which is for strokes that go along their rows.
fn rooted(inner: &Area, mask: &Mask, p: &FlowParams, across: f64, along: f64, entered: bool) -> Vec<Root> {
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
    let own = |random: &mut Random, at: Point| own(p, random, at);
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
        if !entered {
            continue;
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
        self.within(at, self.clear)
    }

    /// Whether any stroke comes within `reach` of `at`: no further than
    /// the clearance.
    fn within(&self, at: Point, reach: f64) -> bool {
        let (i, j) = self.cell(at);
        (-1..=1).any(|di| {
            (-1..=1).any(|dj| {
                (self.cells.get(&(i + di, j + dj)))
                    .is_some_and(|there| there.iter().any(|other| other.distance(at) < reach))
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

/// The strokes there are to stay, each kept clear of the ones before
/// it where strokes may not overlap.
struct Settled {
    overlap: bool,
    /// Where they are, for keeping clear of them.
    near: Near,
    /// Where they are, for telling where the cloth is bare.
    cover: Near,
    lines: Vec<Vec<Point>>,
}

impl Settled {
    /// `clear`: how near one may come to another. `bare`: how far from
    /// every stroke a place is, to be bare.
    fn new(overlap: bool, clear: f64, bare: f64) -> Settled {
        Settled {
            overlap,
            near: Near::new(clear),
            cover: Near::new(bare),
            lines: Vec::new(),
        }
    }

    /// Takes a stroke in: whole, or cut short where it first comes near
    /// one that's there (its first `free` points aren't asked: a barb
    /// begins where another does). Left out, where less than `least`
    /// mm of it is left. Says whether it was taken.
    fn take(&mut self, mut line: Vec<Point>, free: usize, least: f64) -> bool {
        if !self.overlap {
            let stops = (line.iter().enumerate())
                .position(|(k, at)| k >= free && self.near.taken(*at))
                .unwrap_or(line.len());
            line.truncate(stops);
        }
        if line.len() < 2 || polyline::length(&line) < least - 1e-9 {
            return false;
        }
        if !self.overlap {
            self.near.add(&line);
        }
        self.cover.add(&line);
        self.lines.push(line);
        true
    }
}

/// The least of a stroke meant to be `length` long that's kept when
/// it's cut short, mm.
fn least_kept(length: f64, p: &FlowParams) -> f64 {
    (length * KEPT).min(KEPT_MOST).max(p.shortest.min(length))
}

/// What a curl is drawn as, for its own size: whole, and smaller where
/// the whole one has no room among the others.
const CURL_SIZES: [f64; 3] = [1.0, 0.7, 0.5];
/// The least of a curl that's kept when it's cut short, for its length.
const CURL_KEPT: f64 = 0.6;

/// How many paces a line that follows the field is traced, at most.
const TRACED: usize = 40_000;

/// The roots over `inner` where strokes don't go the same way
/// everywhere: lines are traced that follow `about` from end to end of
/// the shape, `apart` mm from one another all the way (each begun
/// beside one that's there, so they pack as rows do), and the roots
/// are set along each as they are along a row, a stroke and a gap,
/// each moved off its even place. So strokes that follow a curve, or
/// go out from a point, are side by side as they are in rows.
fn rooted_along(inner: &Area, mask: &Mask, p: &FlowParams, about: &dyn Field, apart: f64, along: f64) -> Vec<Root> {
    let pace = (apart * 0.3).clamp(0.05, STEP * 2.0);
    let lag = (2.0 * apart / pace).ceil() as usize + 1;
    let mut near = Near::new(apart);
    // A line through `from`, followed both ways until it leaves the
    // shape, comes close to another, or comes round on itself.
    let trace = |from: Point, near: &Near| -> Vec<Point> {
        let mut halves: [Vec<Point>; 2] = [Vec::new(), Vec::new()];
        for (half, way) in [1.0, -1.0].into_iter().enumerate() {
            // (Its own points, once they're far enough behind to tell
            // a line come round from one going on.)
            let mut own = Near::new(apart);
            if half == 1 {
                own.add(&halves[0][lag.min(halves[0].len())..]);
            }
            let mut at = from;
            let mut line: Vec<Point> = Vec::new();
            for step in 1..=TRACED {
                let middle = at + Point::from_angle(about.heading(at)) * (way * pace / 2.0);
                let next = at + Point::from_angle(about.heading(middle)) * (way * pace);
                if !next.is_finite()
                    || !mask.contains(next)
                    || near.within(next, apart * 0.5)
                    || own.within(next, apart * 0.5)
                {
                    break;
                }
                line.push(next);
                at = next;
                if let Some(behind) = line.len().checked_sub(lag + 1) {
                    own.add(&line[behind..=behind]);
                }
                // (The other half's first points, as this one gets far
                // enough from them.)
                if half == 1 && step <= lag && lag - step < halves[0].len() {
                    own.add(&halves[0][lag - step..=lag - step]);
                }
            }
            halves[half] = line;
        }
        let [onward, back] = halves;
        let mut line: Vec<Point> = back.into_iter().rev().collect();
        line.push(from);
        line.extend(onward);
        line
    };
    // Places to begin a line at when none can be begun beside another:
    // all over the shape, in an order of the seed's.
    let bounds = inner.bounds();
    let columns = ((bounds.width() / apart).ceil() as i64 + 1).max(1);
    let rows = ((bounds.height() / apart).ceil() as i64 + 1).max(1);
    let mut loose: Vec<(u64, Point)> = (0..rows)
        .flat_map(|j| (0..columns).map(move |i| (i, j)))
        .map(|(i, j)| {
            let mut random = Random::of(p.seed, i, j ^ 0x5EED);
            let at = pt(
                bounds.min.x + (i as f64 + random.unit()) * apart,
                bounds.min.y + (j as f64 + random.unit()) * apart,
            );
            (random.next(), at)
        })
        .filter(|(_, at)| mask.contains(*at))
        .collect();
    loose.sort_by_key(|(order, _)| *order);
    let mut loose = loose.into_iter().map(|(_, at)| at);
    let mut lines: Vec<Vec<Point>> = Vec::new();
    let stride = ((apart / 2.0 / pace).ceil() as usize).max(1);
    let mut beside = 0;
    loop {
        // Beside each line there is, in the order they were made.
        while beside < lines.len() {
            let mut k = 0;
            while k < lines[beside].len() {
                let at = lines[beside][k];
                let across = Point::from_angle(about.heading(at)).perp();
                for side in [1.0, -1.0] {
                    let from = at + across * (apart * side);
                    if mask.contains(from) && !near.within(from, apart * 0.98) {
                        let line = trace(from, &near);
                        if polyline::length(&line) >= apart {
                            near.add(&line);
                            lines.push(line);
                        }
                    }
                }
                k += stride;
            }
            beside += 1;
        }
        // Then wherever the shape has none yet.
        let Some(from) = loose.find(|at| !near.within(*at, apart * 0.98)) else {
            break;
        };
        let line = trace(from, &near);
        // (Even a short one is kept in mind, so the place isn't tried
        // again.)
        near.add(&line);
        if polyline::length(&line) >= apart.min(p.stroke * KEPT) {
            lines.push(line);
        }
    }
    // The roots along each: a stroke and a gap, begun at its own place.
    let mut roots = Vec::new();
    for (k, line) in lines.iter().enumerate() {
        let measured = Measured::new(line);
        let whole = measured.length();
        let mut of_line = Random::of(p.seed, k as i64, i64::MIN);
        let mut at = -of_line.unit() * along;
        let mut place: i64 = 0;
        while at < whole {
            let mut random = Random::of(p.seed, k as i64, place);
            let (aside, forth) = (random.spread(), random.spread());
            let begun = at + p.jitter * along * 0.5 * forth;
            at += along;
            place += 1;
            // (Each root's own numbers are drawn where it would stand,
            // whether or not it stands there.)
            let from = begun.clamp(0.0, whole);
            let on = measured.at(from);
            let across = Point::from_angle(about.heading(on)).perp();
            let moved = (p.jitter + p.spacing_variation) * apart * 0.25 * aside;
            let stood = on + across * moved;
            let mut root = own(p, &mut random, if mask.contains(stood) { stood } else { on });
            // (One begun before the line is has what's left of it.)
            root.length += begun.min(0.0);
            if begun < whole && root.length >= least_kept(p.stroke, p) {
                roots.push(root);
            }
        }
    }
    roots.sort_by_key(|root| root.turn_of);
    roots
}

/// A feather: its stem, and its barbs, each with how far along the
/// stem it leaves it.
struct Feather {
    stem: Vec<Point>,
    barbs: Vec<(f64, Vec<Point>)>,
}

/// A feather over `inner`. Its stem is the first guide line, as much of
/// it as is in the shape; or, with none, a line through the middle of
/// the shape the way its angle says, from edge to edge. Barbs leave
/// the stem at its branch angle, a spacing apart, to both sides: in
/// pairs alike, or by turns each its own length; each bending back
/// towards the way the stem goes as far as its curvature says, as far
/// as its length or the edge. None, where there's no stem.
fn feather(inner: &Area, mask: &Mask, p: &FlowParams, apart: f64) -> Option<Feather> {
    let pace = STEP;
    let stem: Vec<Point> = match p.guides.first() {
        Some(guide) => {
            // The longest of it that's inside.
            let walked = polyline::resample(guide, pace);
            let (mut best, mut run): (Vec<Point>, Vec<Point>) = (Vec::new(), Vec::new());
            for at in walked.into_iter().chain([pt(f64::NAN, f64::NAN)]) {
                if at.is_finite() && mask.contains(at) {
                    run.push(at);
                } else {
                    if polyline::length(&run) > polyline::length(&best) {
                        best = std::mem::take(&mut run);
                    }
                    run.clear();
                }
            }
            best
        }
        None => {
            let way = Point::from_angle(p.angle);
            let bounds = inner.bounds();
            let middle = bounds.center();
            let reach = bounds.width().hypot(bounds.height());
            // (Where the line through the middle is in the shape: the
            // longest of it.)
            let steps = (2.0 * reach / pace).ceil() as usize;
            let (mut best, mut run): (Vec<Point>, Vec<Point>) = (Vec::new(), Vec::new());
            for step in 0..=steps + 1 {
                let at = middle + way * (step as f64 * pace - reach);
                if step <= steps && mask.contains(at) {
                    run.push(at);
                } else {
                    if run.len() > best.len() {
                        best = std::mem::take(&mut run);
                    }
                    run.clear();
                }
            }
            best
        }
    };
    if stem.len() < 2 || polyline::length(&stem) < p.shortest.max(apart) {
        return None;
    }
    let measured = Measured::new(&stem);
    let whole = measured.length();
    // (Barbs side by side are as far apart as the spacing across them,
    // which is less than that along the stem.)
    let clear = (apart * CLEAR).min(apart * p.branch.sin().abs() * 0.6).max(0.05);
    let mut settled = Settled::new(p.overlap, clear, apart);
    let mut barbs: Vec<(f64, Vec<Point>)> = Vec::new();
    let stations = (whole / apart).floor() as i64;
    for station in 0..=stations {
        let mut pair = Random::of(p.seed, station, 0);
        let (shared_longer, moved) = (pair.spread(), pair.spread());
        for (side, hand) in [(1_i64, 1.0), (2, -1.0)] {
            let mut random = Random::of(p.seed, station, side);
            let mut root = own(p, &mut random, Point::ZERO);
            if !p.staggered {
                root.length = p.stroke * (1.0 + p.stroke_variation * shared_longer);
            }
            let shift = if p.staggered && side == 2 { 0.5 } else { 0.0 };
            let on = (station as f64 + 0.5 + shift + p.spacing_variation * 0.3 * moved) * apart;
            if !(0.0..=whole).contains(&on) {
                continue;
            }
            root.at = measured.at(on);
            let leaves = measured.tangent(on).angle() + hand * p.branch;
            // (More open where it leaves the stem, and bent back
            // towards the stem's way at its tip.)
            root.turn = -hand * root.turn.abs() * 0.6;
            let step = pace.min(root.length / 6.0).max(0.02);
            let line = grown(&root, &Straight(leaves), mask, step);
            let free = ((2.0 * clear / step).ceil() as usize).min(line.len());
            if settled.take(line, free, least_kept(root.length, p)) {
                barbs.push((on, settled.lines[settled.lines.len() - 1].clone()));
            }
        }
    }
    Some(Feather { stem, barbs })
}

/// A curl in each of the sizes it may be drawn in, the largest first:
/// its line, and what it was meant to be long.
type Sizes = Vec<(Vec<Point>, f64)>;

/// A curl about `middle`, with the numbers that are its own: drawn
/// round where it stands, as wide as a stroke is long, going round as
/// many times as is said and in towards its middle as far as the
/// curvature says, begun at any angle and turned either way. With what
/// it was meant to be long, and after it the same curl smaller and
/// smaller, for where the whole one has no room among the others.
fn curl(mask: &Mask, p: &FlowParams, random: &mut Random, middle: Point, sizes: &[f64]) -> Sizes {
    let (larger, longer, tighter) = (random.spread(), random.spread(), random.spread());
    let (begun, hand) = (random.unit() * TAU, random.next() & 1 == 0);
    let full = (p.stroke / 2.0 * (1.0 + p.stroke_variation * larger)).max(0.3);
    let round = (p.turns * (1.0 + p.stroke_variation * 0.4 * longer)).max(0.2) * TAU;
    let inward = (p.curvature * 0.75 * (1.0 + p.curvature_variation * tighter)).clamp(0.0, 0.9);
    let hand = if hand { 1.0 } else { -1.0 };
    (sizes.iter())
        .filter_map(|size| {
            let radius = full * size;
            let steps = ((round * radius / STEP).ceil() as usize).clamp(8, 4000);
            let whole: Vec<Point> = (0..=steps)
                .map(|step| {
                    let share = step as f64 / steps as f64;
                    middle + Point::from_angle(begun + hand * round * share) * (radius * (1.0 - inward * share))
                })
                .collect();
            let meant = polyline::length(&whole);
            // What of it is in the shape: from the first of its points
            // that is, as far as it stays in.
            let line: Vec<Point> = (whole.into_iter())
                .skip_while(|at| !mask.contains(*at))
                .take_while(|at| mask.contains(*at))
                .collect();
            (line.len() >= 2).then_some((line, meant))
        })
        .collect()
}

/// Curls over `inner`, each in a square of its own `pitch` wide, every
/// other row between the places of the last, in the order they're to
/// be taken: each as [`curl`] gives it.
fn curls(inner: &Area, mask: &Mask, p: &FlowParams, pitch: f64) -> Vec<Sizes> {
    let bounds = inner.bounds();
    let rows = (
        (bounds.min.y / pitch).floor() as i64 - 1,
        (bounds.max.y / pitch).ceil() as i64 + 1,
    );
    let files = (
        (bounds.min.x / pitch).floor() as i64 - 1,
        (bounds.max.x / pitch).ceil() as i64 + 1,
    );
    let mut made: Vec<(u64, Sizes)> = Vec::new();
    for row in rows.0..=rows.1 {
        for file in files.0..=files.1 {
            let mut random = Random::of(p.seed, row, file);
            let (aside, forth, order) = (random.spread(), random.spread(), random.next());
            let offset = if row.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
            let middle = pt(
                (file as f64 + offset + p.jitter * 0.5 * aside) * pitch,
                (row as f64 + (p.jitter + p.spacing_variation) * 0.25 * forth) * pitch,
            );
            let sizes = curl(mask, p, &mut random, middle, &CURL_SIZES);
            if !sizes.is_empty() {
                made.push((order, sizes));
            }
        }
    }
    made.sort_by_key(|(order, ..)| *order);
    made.into_iter().map(|(_, sizes)| sizes).collect()
}

/// The strokes as they're drawn, before they're cut into stitches: each
/// from its root to its tip, in the order they were grown. And whether
/// they're further apart than was asked, for being too many.
pub fn drawn(area: &Area, p: &FlowParams) -> (Vec<Vec<Point>>, bool) {
    match made(area, p) {
        Some((Made::Strokes(lines), thinned)) => (lines, thinned),
        Some((Made::Feather(feather), thinned)) => {
            let mut lines = vec![feather.stem];
            lines.extend(feather.barbs.into_iter().map(|(_, barb)| barb));
            (lines, thinned)
        }
        None => (Vec::new(), false),
    }
}

/// What a flow is drawn as.
enum Made {
    Strokes(Vec<Vec<Point>>),
    Feather(Feather),
}

/// The flow as it's drawn, and whether its strokes are further apart
/// than was asked. None, where there's nothing to draw.
fn made(area: &Area, p: &FlowParams) -> Option<(Made, bool)> {
    let sound = [p.stroke, p.spacing, p.length, p.shortest, p.turns]
        .iter()
        .all(|v| v.is_finite() && *v > 0.0)
        && [
            p.angle,
            p.angle_variation,
            p.curvature,
            p.jitter,
            p.padding,
            p.turn,
            p.branch,
        ]
        .iter()
        .all(|v| v.is_finite());
    if !sound || area.is_empty() {
        return None;
    }
    let taken_in;
    let inner = if p.padding > 0.0 {
        taken_in = area.offset(-p.padding);
        &taken_in
    } else {
        area
    };
    if inner.is_empty() {
        return None;
    }
    let mask = Mask::new(inner);
    let (about, level) = base(area, p);
    // How far the shape reaches the way strokes go, where that's one
    // way: a stroke is no longer.
    let room = if level && p.pattern != FlowPattern::Curly {
        let way = Point::from_angle(p.angle);
        let (least, most) = (inner.rings().flatten()).fold((f64::INFINITY, f64::NEG_INFINITY), |(least, most), at| {
            (least.min(at.dot(way)), most.max(at.dot(way)))
        });
        most - least
    } else {
        f64::INFINITY
    };
    let (mut across, mut along) = pitches(p, room);
    let asked = inner.area() / (across * along);
    let thinned = asked > MOST as f64;
    if thinned {
        let apart = (asked / MOST as f64).sqrt();
        (across, along) = (across * apart, along * apart);
    }
    let clear = p.spacing * CLEAR;
    let step = if p.overlap {
        STEP
    } else {
        // (Close enough that no stroke slips between another's points.)
        STEP.min(clear * 0.7).max(0.05)
    };
    match p.pattern {
        FlowPattern::Feather => {
            return feather(inner, &mask, p, across).map(|feather| (Made::Feather(feather), thinned));
        }
        FlowPattern::Curly => {
            // (A place is bare where no curl comes as near as a small
            // one is wide.)
            let bare = (across * CURL_SIZES[CURL_SIZES.len() - 1]).max(0.3);
            let mut settled = Settled::new(p.overlap, clear, bare);
            let put = |settled: &mut Settled, sizes: Sizes| {
                for (line, meant) in sizes {
                    if settled.take(line, 0, (meant * CURL_KEPT).max(p.shortest)) {
                        break;
                    }
                }
            };
            for sizes in curls(inner, &mask, p, across) {
                put(&mut settled, sizes);
            }
            // Where the curls left the cloth bare (a corner, a narrow
            // part, where two gave way), a small one more.
            let bounds = inner.bounds();
            let columns = (bounds.width() / bare).ceil() as i64 + 1;
            let rows = (bounds.height() / bare).ceil() as i64 + 1;
            if columns * rows <= 4 * MOST as i64 {
                let mut places: Vec<(u64, i64, i64)> = (0..rows)
                    .flat_map(|j| (0..columns).map(move |i| (i, j)))
                    .map(|(i, j)| (Random::of(p.seed, i ^ 0x0B_A2E, j).next(), i, j))
                    .collect();
                places.sort_by_key(|(order, ..)| *order);
                for (_, i, j) in places {
                    let mut random = Random::of(p.seed, i ^ 0x0B_A2E, j);
                    random.next();
                    let at = pt(
                        bounds.min.x + (i as f64 + random.unit()) * bare,
                        bounds.min.y + (j as f64 + random.unit()) * bare,
                    );
                    if !mask.contains(at) || settled.cover.within(at, bare) {
                        continue;
                    }
                    let sizes = curl(&mask, p, &mut random, at, &CURL_SIZES[1..]);
                    put(&mut settled, sizes);
                }
            }
            return Some((Made::Strokes(settled.lines), thinned));
        }
        _ => {}
    }
    let roots = if level {
        rooted(inner, &mask, p, across, along, true)
    } else if p.pattern == FlowPattern::Scatter {
        rooted(inner, &mask, p, across, along, false)
    } else {
        rooted_along(inner, &mask, p, about.as_ref(), across, along)
    };
    let field = field(about, p);
    // (A place is bare where no stroke is as near as strokes are set
    // apart, and a little more.)
    let bare = p.spacing * BARE * if thinned { across / p.spacing } else { 1.0 };
    let mut settled = Settled::new(p.overlap, clear, bare);
    for root in roots {
        let line = grown(&root, field.as_ref(), &mask, step.min(root.length / 6.0).max(0.02));
        settled.take(line, 0, least_kept(root.length, p));
    }
    // Where strokes gave way to one another and left the cloth bare, a
    // stroke more: begun where nothing is near, as long as it has room
    // to be. (Strokes that may overlap leave nothing bare.)
    if !p.overlap {
        let bounds = inner.bounds();
        let pitch = bare.max(0.2);
        let columns = (bounds.width() / pitch).ceil() as i64 + 1;
        let rows = (bounds.height() / pitch).ceil() as i64 + 1;
        if columns * rows <= 4 * MOST as i64 {
            let mut places: Vec<(u64, i64, i64)> = (0..rows)
                .flat_map(|j| (0..columns).map(move |i| (i, j)))
                .map(|(i, j)| (Random::of(p.seed, i ^ 0x0B_A2E, j).next(), i, j))
                .collect();
            places.sort_by_key(|(order, ..)| *order);
            for (_, i, j) in places {
                let mut random = Random::of(p.seed, i ^ 0x0B_A2E, j);
                random.next();
                let at = pt(
                    bounds.min.x + (i as f64 + random.unit()) * pitch,
                    bounds.min.y + (j as f64 + random.unit()) * pitch,
                );
                if !mask.contains(at) || settled.cover.within(at, bare) {
                    continue;
                }
                let root = own(p, &mut random, at);
                let line = grown(&root, field.as_ref(), &mask, step.min(root.length / 6.0).max(0.02));
                settled.take(line, 0, least_kept(root.length, p));
            }
        }
    }
    Some((Made::Strokes(settled.lines), thinned))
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
            // How many of the piece's last points are the stroke just
            // sewn.
            let mut last = 0;
            for stroke in chain {
                if let Some(tip) = piece.last().copied() {
                    let to = stroke[0];
                    // Back along the stroke just sewn, over its own
                    // stitches, to where it's nearest the next: the
                    // way across from there is the shorter, and what's
                    // sewn back lies on the stroke itself.
                    let sewn = &piece[piece.len() - last..];
                    let nearest = (0..sewn.len().saturating_sub(1))
                        .map(|k| (k, sewn[k].distance(to)))
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .filter(|(k, far)| {
                            *far < tip.distance(to) * BACK && area.contains_segment(sewn[*k], to, WAY_STEP)
                        });
                    if let Some((k, _)) = nearest {
                        let back: Vec<Point> = sewn[k..sewn.len() - 1].iter().rev().copied().collect();
                        piece.extend(back);
                    }
                    let from = piece[piece.len() - 1];
                    if from.distance(to) > p.length {
                        let across = running::run(&[from, to], p.length);
                        piece.extend(&across[1..across.len() - 1]);
                    }
                    last = stroke.len();
                    piece.extend(&stroke[usize::from(from.distance(to) < 1e-9)..]);
                } else {
                    last = stroke.len();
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

/// A feather sewn in one length, with no cut: along its stem from end
/// to end, and at each barb out to its tip and back along it to the
/// stem. Nothing is sewn that isn't the stem or a barb.
fn plumed(feather: &Feather, p: &FlowParams) -> Vec<Point> {
    let shortest = p.shortest.min(p.length);
    let measured = Measured::new(&feather.stem);
    let whole = measured.length();
    let mut barbs: Vec<&(f64, Vec<Point>)> = feather.barbs.iter().collect();
    barbs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut piece: Vec<Point> = vec![feather.stem[0]];
    let sew = |piece: &mut Vec<Point>, points: &[Point]| {
        for at in points {
            if piece.last().is_none_or(|last| last.distance(*at) > 1e-9) {
                piece.push(*at);
            }
        }
    };
    let mut at = 0.0;
    for (on, barb) in barbs {
        if *on > at + 1e-9 {
            sew(&mut piece, &needled(&measured.slice(at, *on), p.length, shortest));
            at = *on;
        }
        let out = needled(barb, p.length, shortest);
        sew(&mut piece, &out);
        let back: Vec<Point> = out.iter().rev().copied().collect();
        sew(&mut piece, &back);
    }
    if whole > at + 1e-9 {
        sew(&mut piece, &needled(&measured.slice(at, whole), p.length, shortest));
    }
    piece
}

/// A flow over `area`: its strokes in stitches, joined as its
/// connection says.
pub fn flow(area: &Area, p: &FlowParams) -> Flow {
    let (lines, thinned) = match made(area, p) {
        // A feather left to the engine, or to be sewn with the fewest
        // cuts, is one length: its barbs are all on its stem.
        Some((Made::Feather(feather), thinned)) if matches!(p.connection, FlowJoin::Auto | FlowJoin::Connected) => {
            let piece = plumed(&feather, p);
            return Flow {
                pieces: if piece.len() >= 2 { vec![piece] } else { Vec::new() },
                between: Joins::Cut,
                strokes: feather.barbs.len() + 1,
                thinned,
            };
        }
        Some((Made::Feather(feather), thinned)) => {
            let mut lines = vec![feather.stem];
            lines.extend(feather.barbs.into_iter().map(|(_, barb)| barb));
            (lines, thinned)
        }
        Some((Made::Strokes(lines), thinned)) => (lines, thinned),
        None => (Vec::new(), false),
    };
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
            // (A feather's barbs begin on its stem, two at a place.)
            assert!(
                nearest >= clear - 1e-9 || pattern == FlowPattern::Feather,
                "{pattern:?}: {nearest} < {clear}"
            );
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
            let apart = matches!(pattern, FlowPattern::Hair | FlowPattern::Feather | FlowPattern::Curly);
            assert!(crossed || apart, "{pattern:?}");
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

    /// The strokes of a flow that go straight where nothing bends them:
    /// with no lean and no bend of their own.
    fn straight(pattern: FlowPattern) -> FlowParams {
        FlowParams {
            angle_variation: 0.0,
            curvature: 0.0,
            jitter: 0.0,
            ..params(pattern)
        }
    }

    /// How nearly a stroke goes the way `way` does: 1 the same, -1 against.
    fn agrees(line: &[Point], way: Point) -> f64 {
        chord(line).normalized().dot(way.normalized())
    }

    /// How far `at` is from the nearest of `lines`.
    fn far_from(at: Point, lines: &[Vec<Point>]) -> f64 {
        (lines.iter().flat_map(|line| line.windows(2))).fold(f64::INFINITY, |least, pair| {
            least.min(distance_to_segment(at, pair[0], pair[1]).0)
        })
    }

    #[test]
    fn strokes_go_out_from_a_point_or_in_to_it_turned_as_is_said() {
        let area = square(40.0);
        let out = FlowParams {
            direction: FlowDirection::Radial,
            ..straight(FlowPattern::Fur)
        };
        // (Near the point itself a stroke has no way to speak of.)
        let far = |line: &&Vec<Point>, centre: Point| line[0].distance(centre) > 4.0 && chord(line).length() > 1.0;
        // With no point said, the shape's middle: out from it.
        let middle = pt(20.0, 20.0);
        let (lines, _) = drawn(&area, &out);
        let asked: Vec<&Vec<Point>> = lines.iter().filter(|line| far(line, middle)).collect();
        assert!(asked.len() > 50, "{}", asked.len());
        for line in &asked {
            assert!(agrees(line, line[0] - middle) > 0.97, "{:?} doesn't go out", line[0]);
        }
        // In to it.
        let (lines, _) = drawn(
            &area,
            &FlowParams {
                inward: true,
                ..out.clone()
            },
        );
        for line in lines.iter().filter(|line| far(line, middle)) {
            assert!(agrees(line, middle - line[0]) > 0.97, "{:?} doesn't go in", line[0]);
        }
        // From a point of its own.
        let corner = pt(8.0, 30.0);
        let (lines, _) = drawn(
            &area,
            &FlowParams {
                centre: Some(corner),
                ..out.clone()
            },
        );
        for line in lines.iter().filter(|line| far(line, corner)) {
            assert!(
                agrees(line, line[0] - corner) > 0.97,
                "{:?} doesn't go from the point",
                line[0]
            );
        }
        // Turned a quarter, round it: always to the same hand.
        let (lines, _) = drawn(
            &area,
            &FlowParams {
                turn: FRAC_PI_2,
                stroke: 3.0,
                ..out.clone()
            },
        );
        let asked: Vec<&Vec<Point>> = (lines.iter())
            .filter(|line| line[0].distance(middle) > 8.0 && chord(line).length() > 1.0)
            .collect();
        assert!(asked.len() > 50);
        for line in asked {
            assert!(
                agrees(line, (line[0] - middle).perp()) > 0.9,
                "{:?} doesn't go round",
                line[0]
            );
        }
        // The Radial pattern goes out from the point whatever the
        // direction says.
        let (lines, _) = drawn(
            &area,
            &FlowParams {
                direction: FlowDirection::Boundary,
                ..straight(FlowPattern::Radial)
            },
        );
        for line in lines.iter().filter(|line| far(line, middle)) {
            assert!(agrees(line, line[0] - middle) > 0.97);
        }
    }

    #[test]
    fn strokes_follow_the_outline_or_come_in_from_it() {
        let area = square(40.0);
        let along = FlowParams {
            direction: FlowDirection::Boundary,
            ..straight(FlowPattern::Fur)
        };
        // Beside the left edge, away from the corners: along it, and
        // beside the bottom one along that. All the same way round.
        let beside = |lines: &[Vec<Point>], left: bool| -> Vec<Vec<Point>> {
            (lines.iter())
                .filter(|line| {
                    let (near, along) = if left {
                        (line[0].x, line[0].y)
                    } else {
                        (40.0 - line[0].y, line[0].x)
                    };
                    near < 6.0 && (12.0..28.0).contains(&along) && chord(line).length() > 1.0
                })
                .cloned()
                .collect()
        };
        let (lines, _) = drawn(&area, &along);
        let (left, bottom) = (beside(&lines, true), beside(&lines, false));
        assert!(left.len() > 5 && bottom.len() > 5, "{} {}", left.len(), bottom.len());
        let round = agrees(&left[0], pt(0.0, 1.0)).signum();
        for line in &left {
            assert!(
                agrees(line, pt(0.0, round)) > 0.97,
                "{:?} isn't along the left edge",
                line[0]
            );
        }
        for line in &bottom {
            assert!(
                agrees(line, pt(round, 0.0)) > 0.97,
                "{:?} isn't along the bottom edge",
                line[0]
            );
        }
        // A quarter turn: in from the edge.
        let (lines, _) = drawn(
            &area,
            &FlowParams {
                turn: FRAC_PI_2,
                ..along.clone()
            },
        );
        let (left, bottom) = (beside(&lines, true), beside(&lines, false));
        assert!(left.len() > 5 && bottom.len() > 5);
        for line in &left {
            assert!(
                agrees(line, pt(1.0, 0.0)) > 0.97,
                "{:?} doesn't come in from the left",
                line[0]
            );
        }
        for line in &bottom {
            assert!(
                agrees(line, pt(0.0, -1.0)) > 0.97,
                "{:?} doesn't come in from the bottom",
                line[0]
            );
        }
        // A hole's edge is an edge: beside it strokes go round it.
        let (lines, _) = drawn(&donut(), &along);
        let hub = pt(30.0, 30.0);
        let by_hole: Vec<&Vec<Point>> = (lines.iter())
            .filter(|line| line[0].distance(hub) < 13.0 && chord(line).length() > 1.0)
            .collect();
        assert!(by_hole.len() > 5);
        for line in by_hole {
            assert!(
                agrees(line, (line[0] - hub).perp()).abs() > 0.85,
                "{:?} doesn't go round the hole",
                line[0]
            );
        }
    }

    #[test]
    fn strokes_follow_guide_lines_and_what_lies_between_them() {
        let area = square(40.0);
        let level = vec![pt(0.0, 20.0), pt(40.0, 20.0)];
        // One line: its way everywhere, whatever the angle says.
        let guided = FlowParams {
            direction: FlowDirection::Guides,
            guides: vec![level.clone()],
            angle: FRAC_PI_2,
            ..straight(FlowPattern::Fur)
        };
        let (lines, _) = drawn(&area, &guided);
        assert!(lines.len() > 100);
        for line in lines.iter().filter(|line| chord(line).length() > 1.0) {
            assert!(agrees(line, pt(1.0, 0.0)) > 0.99, "{:?}", line[0]);
        }
        // Turned round, strokes go the other way.
        let back: Vec<Point> = level.iter().rev().copied().collect();
        let (lines, _) = drawn(
            &area,
            &FlowParams {
                guides: vec![back],
                ..guided.clone()
            },
        );
        for line in lines.iter().filter(|line| chord(line).length() > 1.0) {
            assert!(agrees(line, pt(-1.0, 0.0)) > 0.99, "{:?}", line[0]);
        }
        // Two lines: each one's way beside it, and a way between the
        // two between them.
        let (low, up) = (vec![pt(0.0, 36.0), pt(40.0, 36.0)], vec![pt(4.0, 40.0), pt(4.0, 0.0)]);
        let between = Guided::new(&[low.clone(), up.clone()]).unwrap();
        let way = |at: Point| Point::from_angle(between.heading(at));
        assert!(way(pt(30.0, 35.5)).dot(pt(1.0, 0.0)) > 0.99);
        assert!(way(pt(4.5, 8.0)).dot(pt(0.0, -1.0)) > 0.99);
        let middle = way(pt(24.0, 16.0));
        assert!(middle.x > 0.5 && middle.y < -0.5, "{middle:?}");
        // Two that go against one another say nothing between them:
        // the nearer one's way is the way.
        let against = Guided::new(&[low.clone(), vec![pt(40.0, 4.0), pt(0.0, 4.0)]]).unwrap();
        assert!(Point::from_angle(against.heading(pt(20.0, 21.0))).dot(pt(1.0, 0.0)) > 0.99);
        assert!(Point::from_angle(against.heading(pt(20.0, 19.0))).dot(pt(-1.0, 0.0)) > 0.99);
        // A curved line is followed round its bend.
        let bow: Vec<Point> = (0..=40)
            .map(|k| pt(f64::from(k), 20.0 + 8.0 * (f64::from(k) / 40.0 * TAU).sin()))
            .collect();
        let (lines, _) = drawn(
            &area,
            &FlowParams {
                guides: vec![bow.clone()],
                ..guided.clone()
            },
        );
        let measured = Measured::new(&bow);
        let mut asked = 0;
        for line in lines
            .iter()
            .filter(|line| chord(line).length() > 1.0 && far_from(line[0], std::slice::from_ref(&bow)) < 3.0)
        {
            let middle = line[line.len() / 2];
            let along = (0..=400)
                .map(|k| measured.length() * f64::from(k) / 400.0)
                .min_by(|a, b| {
                    measured
                        .at(*a)
                        .distance(middle)
                        .total_cmp(&measured.at(*b).distance(middle))
                })
                .unwrap();
            assert!(agrees(line, measured.tangent(along)) > 0.9, "{:?}", line[0]);
            asked += 1;
        }
        assert!(asked > 20, "{asked}");
        // With no line drawn, the angle is the way: as if guides had
        // never been asked for.
        let none = FlowParams {
            guides: Vec::new(),
            ..guided.clone()
        };
        assert!(Guided::new(&[]).is_none() && Guided::new(&[vec![pt(1.0, 1.0)]]).is_none());
        assert_eq!(
            flow(&area, &none).pieces,
            flow(
                &area,
                &FlowParams {
                    direction: FlowDirection::Angle,
                    ..none.clone()
                }
            )
            .pieces
        );
        // Feather and curls have ways of their own: the direction
        // changes nothing of them.
        for pattern in [FlowPattern::Feather, FlowPattern::Curly] {
            let p = params(pattern);
            assert_eq!(
                flow(&area, &p).pieces,
                flow(
                    &area,
                    &FlowParams {
                        direction: FlowDirection::Radial,
                        ..p.clone()
                    }
                )
                .pieces,
                "{pattern:?}"
            );
        }
    }

    #[test]
    fn no_cloth_is_left_bare_where_the_way_strokes_go_turns() {
        // How far the barest place is from every stroke.
        let barest = |area: &Area, p: &FlowParams| -> f64 {
            let (lines, _) = drawn(area, p);
            let inner = area.offset(-(p.padding + p.spacing));
            let bounds = area.bounds();
            let mut most: f64 = 0.0;
            for i in 0..=80 {
                for j in 0..=80 {
                    let at = pt(
                        bounds.min.x + bounds.width() * f64::from(i) / 80.0,
                        bounds.min.y + bounds.height() * f64::from(j) / 80.0,
                    );
                    if inner.contains(at) {
                        most = most.max(far_from(at, &lines));
                    }
                }
            }
            most
        };
        let wave: Vec<Point> = (0..=40)
            .map(|k| pt(f64::from(k), 12.0 + 6.0 * (f64::from(k) / 40.0 * TAU).sin()))
            .collect();
        for (name, p) in [
            (
                "out from a point",
                FlowParams {
                    direction: FlowDirection::Radial,
                    ..params(FlowPattern::Fur)
                },
            ),
            (
                "along the outline",
                FlowParams {
                    direction: FlowDirection::Boundary,
                    ..params(FlowPattern::Fur)
                },
            ),
            (
                "in from the outline",
                FlowParams {
                    direction: FlowDirection::Boundary,
                    turn: FRAC_PI_2,
                    ..params(FlowPattern::Fur)
                },
            ),
            (
                "along a guide",
                FlowParams {
                    direction: FlowDirection::Guides,
                    guides: vec![wave.clone()],
                    ..params(FlowPattern::Hair)
                },
            ),
            ("the radial pattern", params(FlowPattern::Radial)),
        ] {
            for (shape, area) in [("square", square(40.0)), ("donut", donut())] {
                let far = barest(&area, &p);
                // (A stroke and the gap after it leave no more bare
                // than rows do.)
                assert!(far <= p.spacing * 2.6, "{name}, {shape}: {far} mm from any stroke");
            }
        }
    }

    #[test]
    fn a_feather_is_a_stem_with_barbs_to_both_sides() {
        let area = square(40.0);
        let p = FlowParams {
            angle: 0.0,
            angle_variation: 0.0,
            curvature: 0.0,
            ..params(FlowPattern::Feather)
        };
        let inner = area.offset(-p.padding);
        let mask = Mask::new(&inner);
        let plume = feather(&inner, &mask, &p, p.spacing).expect("a feather");
        // The stem: through the middle the way the angle says, from
        // edge to edge.
        let (from, to) = (plume.stem[0], plume.stem[plume.stem.len() - 1]);
        assert!(plume.stem.iter().all(|at| (at.y - 20.0).abs() < 1e-6));
        assert!(from.x < 1.0 + p.padding && to.x > 39.0 - p.padding, "{from:?} {to:?}");
        // Barbs: each begun on the stem, leaving it at the branch
        // angle, as many to one side as to the other, in pairs.
        assert!(plume.barbs.len() > 40, "{}", plume.barbs.len());
        let (mut one, mut other) = (Vec::new(), Vec::new());
        for (on, barb) in &plume.barbs {
            assert!((barb[0].y - 20.0).abs() < 1e-6 && (barb[0].x - from.x - on).abs() < 1e-6);
            let leaves = chord(barb).normalized();
            assert!((leaves.x - p.branch.cos()).abs() < 0.02, "{leaves:?}");
            if leaves.y > 0.0 { one.push(*on) } else { other.push(*on) }
        }
        assert!(one.len().abs_diff(other.len()) <= 2, "{} {}", one.len(), other.len());
        let paired = one
            .iter()
            .filter(|on| other.iter().any(|there| (*on - there).abs() < 1e-9))
            .count();
        assert!(
            paired + 2 >= one.len().min(other.len()),
            "{paired} pairs of {}",
            one.len()
        );
        // A wider branch angle, barbs more across the stem.
        let wide = FlowParams {
            branch: 80.0_f64.to_radians(),
            ..p.clone()
        };
        let across = feather(&inner, &mask, &wide, wide.spacing).unwrap();
        for (_, barb) in &across.barbs {
            assert!(chord(barb).normalized().x.abs() < 0.2);
        }
        // Staggered: the barbs of one side leave between those of the
        // other, each its own length.
        let by_turns = FlowParams {
            staggered: true,
            ..p.clone()
        };
        let turns = feather(&inner, &mask, &by_turns, by_turns.spacing).unwrap();
        let side = |up: bool| -> Vec<f64> {
            (turns.barbs.iter())
                .filter(|(_, barb)| (chord(barb).y > 0.0) == up)
                .map(|(on, _)| *on)
                .collect()
        };
        let (one, other) = (side(true), side(false));
        assert!(one.len() > 20 && other.len() > 20);
        for on in &one {
            let nearest = other
                .iter()
                .fold(f64::INFINITY, |least, there| least.min((on - there).abs()));
            assert!(nearest > p.spacing * 0.2, "a barb at {on} has one across from it");
        }
        // Curvature bends a barb back towards the way the stem goes.
        let bent_back = FlowParams {
            curvature: 0.6,
            curvature_variation: 0.0,
            ..p.clone()
        };
        let curved = feather(&inner, &mask, &bent_back, bent_back.spacing).unwrap();
        let (_, barb) = (curved.barbs.iter())
            .find(|(_, barb)| polyline::length(barb) > 8.0)
            .expect("a long barb");
        let (leaves, ends) = (
            (barb[3] - barb[0]).normalized(),
            (barb[barb.len() - 1] - barb[barb.len() - 4]).normalized(),
        );
        assert!(ends.x > leaves.x + 0.1, "{leaves:?} {ends:?}");
    }

    #[test]
    fn a_feather_is_sewn_in_one_length_along_its_stem_and_its_guide_is_its_stem() {
        let area = square(40.0);
        let p = params(FlowPattern::Feather);
        let (lines, _) = drawn(&area, &p);
        // Left to the engine, or connected: one length, every stitch on
        // the stem or on a barb, each barb sewn out and back.
        for connection in [FlowJoin::Auto, FlowJoin::Connected] {
            let sewn = flow(
                &area,
                &FlowParams {
                    connection,
                    ..p.clone()
                },
            );
            assert_eq!(sewn.pieces.len(), 1, "{connection:?}");
            assert_eq!(sewn.strokes, lines.len());
            assert_eq!(sewn.between, Joins::Cut);
            let piece = &sewn.pieces[0];
            for pair in piece.windows(2) {
                let middle = pair[0].lerp(pair[1], 0.5);
                assert!(
                    far_from(middle, &lines) < 0.15,
                    "a stitch at {middle:?} is on no stroke"
                );
                assert!(pair[0].distance(pair[1]) <= p.length + 1e-6);
            }
            // (Begun at one end of the stem and ended at the other.)
            let stem = &lines[0];
            assert!(piece[0].distance(stem[0]) < 1e-6 && piece[piece.len() - 1].distance(stem[stem.len() - 1]) < 1e-6);
            // (Out and back: twice a barb's length for each.)
            let sewn_long = polyline::length(piece);
            let drawn_long = polyline::length(stem) + 2.0 * lines[1..].iter().map(|l| polyline::length(l)).sum::<f64>();
            assert!(
                (sewn_long - drawn_long).abs() < drawn_long * 0.03,
                "{sewn_long} {drawn_long}"
            );
        }
        // Cut after every stroke: the stem and each barb its own.
        let trimmed = flow(
            &area,
            &FlowParams {
                connection: FlowJoin::Trim,
                ..p.clone()
            },
        );
        assert_eq!(trimmed.pieces.len(), lines.len());
        // A guide line drawn is the stem: as much of it as is in the
        // shape.
        let bow: Vec<Point> = (-5..=45)
            .map(|k| pt(f64::from(k), 20.0 + 8.0 * (f64::from(k) / 40.0 * TAU).sin()))
            .collect();
        let guided = FlowParams {
            guides: vec![bow.clone()],
            ..p.clone()
        };
        let (lines, _) = drawn(&area, &guided);
        let stem = &lines[0];
        assert!(stem.iter().all(|at| far_from(*at, std::slice::from_ref(&bow)) < 1e-6));
        assert!(polyline::length(stem) > 40.0, "{}", polyline::length(stem));
        assert!(stem[0].x < 2.0 && stem[stem.len() - 1].x > 38.0);
        assert!(lines.len() > 40);
        // No stem, no feather: a guide that misses the shape.
        let missed = FlowParams {
            guides: vec![vec![pt(50.0, 0.0), pt(60.0, 0.0)]],
            ..p.clone()
        };
        assert!(flow(&area, &missed).pieces.is_empty());
    }

    #[test]
    fn a_curl_goes_round_as_many_times_as_is_said_and_is_as_wide_as_its_stroke() {
        let area = square(60.0);
        let mask = Mask::new(&area);
        let middle = pt(30.0, 30.0);
        let p = FlowParams {
            stroke: 6.0,
            stroke_variation: 0.0,
            curvature_variation: 0.0,
            ..params(FlowPattern::Curly)
        };
        // How far round a line goes about `middle`, in turns.
        let round = |line: &[Point]| -> f64 {
            (line.windows(2))
                .map(|pair| {
                    let (a, b) = (pair[0] - middle, pair[1] - middle);
                    a.cross(b).atan2(a.dot(b))
                })
                .sum::<f64>()
                .abs()
                / TAU
        };
        for turns in [0.75, 1.25, 2.0, 3.0] {
            let p = FlowParams { turns, ..p.clone() };
            let made = curl(&mask, &p, &mut Random::of(3, 1, 2), middle, &CURL_SIZES);
            assert_eq!(made.len(), CURL_SIZES.len());
            let (line, meant) = &made[0];
            assert!((round(line) - turns).abs() < 0.01, "{} turns for {turns}", round(line));
            assert!((polyline::length(line) - meant).abs() < 1e-9);
            // As wide as a stroke is long, where it begins, and in
            // towards its middle from there.
            let reach: Vec<f64> = line.iter().map(|at| at.distance(middle)).collect();
            assert!((reach[0] - 3.0).abs() < 1e-9 && reach.iter().all(|far| *far <= 3.0 + 1e-9));
            assert!(reach[reach.len() - 1] < reach[0] - 0.5);
            // The smaller ones are the same curl, smaller.
            for (size, (small, _)) in CURL_SIZES.iter().zip(&made) {
                assert!((small[0].distance(middle) - 3.0 * size).abs() < 1e-9);
                assert!((round(small) - turns).abs() < 0.02);
            }
        }
        // With no curvature it's a ring: as far from its middle all the
        // way round.
        let ring = curl(
            &mask,
            &FlowParams {
                curvature: 0.0,
                ..p.clone()
            },
            &mut Random::of(3, 1, 2),
            middle,
            &[1.0],
        );
        assert!(ring[0].0.iter().all(|at| (at.distance(middle) - 3.0).abs() < 1e-9));
        // Curls turn both ways, begun at every angle.
        let hands: Vec<bool> = (0..40)
            .map(|k| {
                let line = &curl(&mask, &p, &mut Random::of(3, k, 0), middle, &[1.0])[0].0;
                (line[0] - middle).cross(line[4] - middle) > 0.0
            })
            .collect();
        assert!(hands.iter().filter(|hand| **hand).count() > 8 && hands.iter().filter(|hand| !**hand).count() > 8);
        // Over a shape: curls all over it, none touching another, and a
        // small one where a whole one has no room.
        let (lines, _) = drawn(&star(), &params(FlowPattern::Curly));
        assert!(lines.len() >= 20, "{}", lines.len());
        let widths: Vec<f64> = (lines.iter())
            .map(|line| {
                let (least, most) = line
                    .iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(least, most), at| {
                        (least.min(at.x), most.max(at.x))
                    });
                most - least
            })
            .collect();
        let usual = params(FlowPattern::Curly).stroke;
        assert!(widths.iter().any(|wide| *wide < usual * 0.6), "no small curl");
        assert!(widths.iter().any(|wide| *wide > usual * 0.8), "no whole curl");
    }

    #[test]
    fn a_way_sewn_across_begins_where_the_stroke_just_sewn_is_nearest_the_next() {
        let area = square(40.0);
        let p = FlowParams {
            connection: FlowJoin::Connected,
            jump: 12.0,
            length: 2.0,
            ..params(FlowPattern::Fur)
        };
        // A stroke along x, and the next begun beside its root: the
        // needle goes back along the first, over its own stitches, and
        // across from there.
        let first: Vec<Point> = (0..=5).map(|k| pt(5.0 + 2.0 * f64::from(k), 10.0)).collect();
        let next: Vec<Point> = (0..=3).map(|k| pt(7.0, 11.0 + 2.0 * f64::from(k))).collect();
        let pieces = routed(vec![first.clone(), next.clone()], &area, &p);
        assert_eq!(pieces.len(), 1);
        let mut expected = first.clone();
        expected.extend([pt(13.0, 10.0), pt(11.0, 10.0), pt(9.0, 10.0), pt(7.0, 10.0)]);
        expected.extend(next.clone());
        assert_eq!(pieces[0], expected);
        // Begun beyond its tip, there's nothing nearer than the tip:
        // straight across.
        let beyond: Vec<Point> = (0..=3).map(|k| pt(15.0, 12.0 + 2.0 * f64::from(k))).collect();
        let pieces = routed(vec![first.clone(), beyond.clone()], &area, &p);
        let mut expected = first.clone();
        expected.extend(beyond);
        assert_eq!(pieces, vec![expected]);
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
        // The ways strokes can be told to go.
        let wave: Vec<Point> = (0..=40)
            .map(|k| pt(f64::from(k), 12.0 + 6.0 * (f64::from(k) / 40.0 * TAU).sin()))
            .collect();
        let rise: Vec<Point> = (0..=40)
            .map(|k| pt(4.0 + f64::from(k) * 0.8, 38.0 - f64::from(k) * 0.35))
            .collect();
        let ways: Vec<(&str, FlowParams)> = vec![
            (
                "radial",
                FlowParams {
                    direction: FlowDirection::Radial,
                    ..params(FlowPattern::Fur)
                },
            ),
            (
                "radial-in-turned",
                FlowParams {
                    direction: FlowDirection::Radial,
                    inward: true,
                    turn: 0.6,
                    ..params(FlowPattern::Fur)
                },
            ),
            (
                "boundary",
                FlowParams {
                    direction: FlowDirection::Boundary,
                    ..params(FlowPattern::Fur)
                },
            ),
            (
                "boundary-in",
                FlowParams {
                    direction: FlowDirection::Boundary,
                    turn: FRAC_PI_2,
                    ..params(FlowPattern::Fur)
                },
            ),
            (
                "guides",
                FlowParams {
                    direction: FlowDirection::Guides,
                    guides: vec![wave.clone(), rise.clone()],
                    ..params(FlowPattern::Fur)
                },
            ),
            (
                "guides-hair",
                FlowParams {
                    direction: FlowDirection::Guides,
                    guides: vec![wave.clone(), rise.clone()],
                    ..params(FlowPattern::Hair)
                },
            ),
            (
                "feather-guide",
                FlowParams {
                    guides: vec![wave.clone()],
                    ..params(FlowPattern::Feather)
                },
            ),
            (
                "feather-staggered",
                FlowParams {
                    staggered: true,
                    angle: 1.2,
                    ..params(FlowPattern::Feather)
                },
            ),
            (
                "connected",
                FlowParams {
                    connection: FlowJoin::Connected,
                    ..params(FlowPattern::Fur)
                },
            ),
        ];
        for (name, p) in ways {
            for (shape, area) in &areas {
                println!("PICTURE way-{name}-{shape} {}", picture(area, &flow(area, &p)));
            }
        }
    }
}
