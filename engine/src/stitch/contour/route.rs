//! A contour's way from ring to ring where its rings aren't simply one
//! inside the next (since 0.4.1): a shape with a hole has rings round
//! the hole as well, and one that narrows parts into rings of its own
//! each side of its waist.
//!
//! The needle only ever goes along a ring, or steps from a ring to one
//! that lies beside it: the one inside it or outside it, a spacing
//! away, or one that meets it where the room between two outlines runs
//! out. So no thread lies across a ring. Rings that lie beside one
//! another are taken as a tree, from the ring that's begun with; the
//! needle goes down it to the ring it ends with, a ring sewn whole and
//! then a step to the next. A ring that isn't on that way is sewn on a
//! trip aside from the ring it lies beside: that ring is left part way
//! round, where the two are a step apart, the ring aside sewn (and
//! those beside it likewise, from it), and the needle steps back by the
//! step it came by and goes on round. The thread is cut only from one
//! part of a shape to another that no ring joins it to.

use super::slide;
use crate::geom::{Area, Point, Rect, distance_to_segment, polyline};
use crate::model::defaults::MIN_LENGTH;
use crate::stitch::running;
use std::collections::HashMap;

/// How far from a ring to the one inside it a step may be, of the
/// spacing: a little over it, for the corners a ring's line is drawn
/// with.
const BESIDE: f64 = 1.15;
/// How far the step from where a ring ends to the nearest place on the
/// next may be, of the spacing: from a square corner to the corner
/// inside it.
const CORNER: f64 = 1.5;
/// How near two rings as far in come, of the spacing, to be stepped
/// between where they meet: two, the room a ring between them would
/// take, and a little, for a ring between them too small to sew. (Where
/// one between them is sewn, it lies beside both and is the way from
/// one to the other: see [`Web::new`].)
const MEET: f64 = 2.5;
/// How far the next turn of a spiral may be from where the one before
/// ends, of the spacing, to slide over to it.
const SLIDE: f64 = 3.0;
/// How long a stretch of a ring may have no step from it to the next,
/// of the spacing, for a spiral's turn to slide over from one to the
/// other all the same: what a sharp corner leaves.
const AWAY: f64 = 8.0;
/// How far along a ring already sewn isn't worth going, of the
/// spacing: the step is taken from where the needle is.
const NO_WALK: f64 = 0.75;
/// How far apart the places looked at along a ring are, of the
/// spacing, and how few and how many of them a ring has.
const SPOT: f64 = 0.5;
const LEAST_SPOTS: usize = 12;
const MOST_SPOTS: usize = 160;
/// How much a ring begun elsewhere than where it's drawn from costs,
/// of how far round that is: next to nothing, to choose among ways
/// otherwise as good.
const AS_DRAWN: f64 = 1e-4;

/// One ring: a closed line, its first point again at its end.
struct Ring {
    /// How many rings it is in from the outline.
    level: usize,
    line: Vec<Point>,
    /// How far along the line each of its points is.
    along: Vec<f64>,
    bounds: Rect,
    /// How many places along it are looked at, evenly spread.
    spots: usize,
}

impl Ring {
    fn new(level: usize, line: Vec<Point>, spacing: f64) -> Ring {
        let mut along = Vec::with_capacity(line.len());
        let mut sum = 0.0;
        for (i, p) in line.iter().enumerate() {
            if i > 0 {
                sum += line[i - 1].distance(*p);
            }
            along.push(sum);
        }
        let spots = ((sum / (spacing * SPOT)).ceil() as usize).clamp(LEAST_SPOTS, MOST_SPOTS);
        Ring {
            level,
            bounds: Rect::of(&line),
            line,
            along,
            spots,
        }
    }

    fn length(&self) -> f64 {
        self.along[self.along.len() - 1]
    }

    /// How far round the ring its `i`th place looked at is.
    fn spot(&self, i: usize) -> f64 {
        self.length() * i as f64 / self.spots as f64
    }

    /// The point `place` round the ring from where it's drawn from.
    fn at(&self, place: f64) -> Point {
        let d = place.rem_euclid(self.length());
        let hi = (self.along.partition_point(|&a| a < d)).clamp(1, self.line.len() - 1);
        let (a, b) = (self.along[hi - 1], self.along[hi]);
        let t = if b - a > 1e-12 { (d - a) / (b - a) } else { 0.0 };
        self.line[hi - 1].lerp(self.line[hi], t)
    }

    /// How far it is from one place on the ring on to another, the way
    /// it's drawn.
    fn ahead(&self, from: f64, to: f64) -> f64 {
        (to - from).rem_euclid(self.length())
    }

    /// How far it is from one place on the ring to another, the shorter
    /// way round.
    fn apart(&self, a: f64, b: f64) -> f64 {
        let ahead = self.ahead(a, b);
        ahead.min(self.length() - ahead)
    }

    /// The ring's line from `from` on for `far` (no more than once
    /// round), the way it's drawn.
    fn stretch(&self, from: f64, far: f64) -> Vec<Point> {
        let length = self.length();
        let from = from.rem_euclid(length);
        let to = from + far;
        let mut out = vec![self.at(from)];
        // (Its points once, and once more for what's past where it's
        // drawn from.)
        for round in [0.0, length] {
            for (i, at) in self.along[..self.along.len() - 1].iter().enumerate() {
                let d = round + at;
                if d > from + 1e-9 && d < to - 1e-9 {
                    out.push(self.line[i]);
                }
            }
        }
        if far > 1e-9 {
            out.push(self.at(to));
        }
        out
    }

    /// The ring's line from one place on it to another, the shorter way
    /// round.
    fn walk(&self, from: f64, to: f64) -> Vec<Point> {
        let (ahead, back) = (self.ahead(from, to), self.ahead(to, from));
        if ahead <= back {
            self.stretch(from, ahead)
        } else {
            let mut line = self.stretch(to, back);
            line.reverse();
            line
        }
    }

    /// The place on the ring nearest `p`: how far round it is, and how
    /// far from `p`.
    fn nearest(&self, p: Point) -> (f64, f64) {
        polyline::nearest(&self.line, p).map_or((0.0, f64::INFINITY), |near| {
            (near.along.rem_euclid(self.length()), near.distance)
        })
    }
}

/// A place where two rings are a step apart: how far round each it is,
/// and how long the step.
#[derive(Clone, Copy)]
struct Gate {
    on_a: f64,
    on_b: f64,
    far: f64,
}

/// Two rings that lie beside one another, `a` the one written first
/// (the outer of two, one inside the other), and where the needle can
/// step from one to the other.
struct Link {
    a: usize,
    b: usize,
    /// As far in as each other: they meet where the room between two
    /// outlines runs out.
    meet: bool,
    gates: Vec<Gate>,
    /// The shortest of its steps.
    least: f64,
    /// The longest stretch of each ring, `a` and `b`, with no step to
    /// the other from it: where the other isn't beside it.
    bare: (f64, f64),
}

impl Link {
    /// Its gates as seen from `ring`: the place on `ring`, the place on
    /// the other, and how long the step.
    fn from(&self, ring: usize) -> impl Iterator<Item = (f64, f64, f64)> + '_ {
        let turned = ring != self.a;
        (self.gates.iter()).map(move |gate| {
            if turned {
                (gate.on_b, gate.on_a, gate.far)
            } else {
                (gate.on_a, gate.on_b, gate.far)
            }
        })
    }
}

/// Every ring's pieces of line by the square of cloth they pass
/// through, for finding the rings near a place.
struct Squares {
    cell: f64,
    min: Point,
    columns: usize,
    rows: usize,
    /// For each square, the pieces of line in it: the ring, and its
    /// point the piece starts at.
    held: Vec<Vec<(u32, u32)>>,
}

impl Squares {
    fn new(rings: &[Ring], spacing: f64) -> Squares {
        let bounds = (rings.iter()).fold(rings[0].bounds, |all, ring| all.union(ring.bounds));
        // (No more squares than a few hundred each way, however big
        // the shape and close its rings.)
        let cell = (spacing * 2.0).max(bounds.width().max(bounds.height()) / 256.0);
        let columns = (bounds.width() / cell).floor() as usize + 1;
        let rows = (bounds.height() / cell).floor() as usize + 1;
        let mut squares = Squares {
            cell,
            min: bounds.min,
            columns,
            rows,
            held: vec![Vec::new(); columns * rows],
        };
        for (r, ring) in rings.iter().enumerate() {
            for (i, piece) in ring.line.windows(2).enumerate() {
                // Every half square along it: a place within reach of
                // the piece is within reach, and a quarter square, of
                // one of these.
                let looks = (piece[0].distance(piece[1]) / (cell * 0.5)).ceil().max(1.0) as usize;
                let mut last = usize::MAX;
                for k in 0..=looks {
                    let square = squares.square(piece[0].lerp(piece[1], k as f64 / looks as f64));
                    if square != last {
                        squares.held[square].push((r as u32, i as u32));
                        last = square;
                    }
                }
            }
        }
        squares
    }

    fn column(&self, x: f64) -> usize {
        (((x - self.min.x) / self.cell).floor().max(0.0) as usize).min(self.columns - 1)
    }

    fn row(&self, y: f64) -> usize {
        (((y - self.min.y) / self.cell).floor().max(0.0) as usize).min(self.rows - 1)
    }

    fn square(&self, p: Point) -> usize {
        self.row(p.y) * self.columns + self.column(p.x)
    }

    /// The rings that come within reach of `p`, each with its place
    /// nearest `p` and how far that is, into `found` (emptied first).
    /// `reach`: how near a ring is to come, for each ring looked for,
    /// none of them further than `most`.
    fn near(
        &self,
        rings: &[Ring],
        p: Point,
        most: f64,
        reach: impl Fn(usize) -> Option<f64>,
        found: &mut Vec<(usize, f64, f64)>,
    ) {
        found.clear();
        let wide = most + self.cell * 0.25;
        for row in self.row(p.y - wide)..=self.row(p.y + wide) {
            // (How far the square is from `p`, less the quarter square
            // a piece held in it may lie outside it.)
            let top = self.min.y + row as f64 * self.cell;
            let down = (top - p.y).max(p.y - top - self.cell).max(0.0);
            for column in self.column(p.x - wide)..=self.column(p.x + wide) {
                let left = self.min.x + column as f64 * self.cell;
                let along = (left - p.x).max(p.x - left - self.cell).max(0.0);
                let clear = down.hypot(along) - self.cell * 0.25;
                if clear > most {
                    continue;
                }
                for &(r, i) in &self.held[row * self.columns + column] {
                    let (r, i) = (r as usize, i as usize);
                    let Some(reach) = reach(r).filter(|reach| clear <= *reach) else {
                        continue;
                    };
                    let ring = &rings[r];
                    let (far, t) = distance_to_segment(p, ring.line[i], ring.line[i + 1]);
                    if far > reach {
                        continue;
                    }
                    let place = (ring.along[i] + (ring.along[i + 1] - ring.along[i]) * t).rem_euclid(ring.length());
                    match found.iter_mut().find(|(other, ..)| *other == r) {
                        Some(best) if far < best.2 => *best = (r, place, far),
                        Some(_) => {}
                        None => found.push((r, place, far)),
                    }
                }
            }
        }
    }
}

/// A contour's rings, and which of them lie beside which.
struct Web {
    rings: Vec<Ring>,
    links: Vec<Link>,
    /// For each ring, the rings beside it: the link, and the other
    /// ring.
    beside: Vec<Vec<(usize, usize)>>,
    spacing: f64,
    length: f64,
}

/// The rings that lie beside one another taken as a tree, from the ring
/// a part of the shape is begun with.
struct Tree {
    /// For each ring, the ring it's come to from, and the link.
    up: Vec<Option<(usize, usize)>>,
    /// For each ring, the rings come to from it.
    down: Vec<Vec<usize>>,
    /// The rings in the order they're come to.
    order: Vec<usize>,
}

/// A place a ring may be come to at, on the way down the tree: how far
/// round the ring, how much going along rings already sewn it takes to
/// get there, and the place on the ring before that it's stepped from.
#[derive(Clone, Copy)]
struct Entered {
    place: f64,
    cost: f64,
    from: f64,
}

/// One ring of the way from the ring begun with to the ring ended with:
/// the place on the ring before that it's stepped from, the place on
/// this it's stepped to, and how far along the ring before the needle
/// goes to get there.
struct Leg {
    ring: usize,
    from: f64,
    to: f64,
    walk: f64,
}

/// A ring sewn on a trip aside from another: how far round that one
/// the trip is, the step there, and where this is come to.
struct Side {
    ahead: f64,
    ring: usize,
    from: Point,
    to: Point,
    entry: f64,
}

/// How the needle goes on from a ring to the next on its way.
enum Onward {
    /// By a turn that slides over to it, as a spiral's do: the next,
    /// and where on it the turn ends.
    Slide(usize, f64),
    /// By a step: along the ring first to the place given, where it's
    /// not from where the ring ends; the next, the point stepped to,
    /// and where on the next that is.
    Step(Option<f64>, usize, Point, f64),
}

/// A ring being sewn.
struct Visit {
    ring: usize,
    entry: f64,
    /// Where it is on the way to the last ring; None, on a trip aside.
    main: Option<usize>,
    /// Whether it's gone round once whole.
    turn: bool,
    sides: Vec<Side>,
    /// How many of the trips aside are made, and whether one is being.
    done: usize,
    aside: bool,
    /// How far round it's sewn.
    sewn: f64,
    onward: Option<Onward>,
    stage: Stage,
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Sides,
    Turn,
    Onward,
    Back,
}

/// The thread as it's sewn: needle points so far, and the line being
/// drawn from the last of them, not yet cut into stitches.
struct Thread {
    sewn: Vec<Point>,
    line: Vec<Point>,
    length: f64,
}

impl Thread {
    /// Goes on along `line`, from where the needle is.
    fn draw(&mut self, line: &[Point]) {
        if self.line.is_empty() {
            self.line.extend(self.sewn.last());
        }
        self.line.extend(line);
    }

    /// Ends the line being drawn with a needle point, and sews it.
    fn knot(&mut self) {
        if self.line.len() >= 2 {
            let stitched = running::run(&self.line, self.length);
            self.sewn.extend(stitched.into_iter().skip(1));
        }
        self.line.clear();
    }

    /// A step straight to `to`: one stitch, or as many as its length
    /// takes, none shorter than the shortest length a stitch may be
    /// asked to be (a step a little longer than a stitch is one
    /// stitch, and not two too short to sew).
    fn step(&mut self, to: Point) {
        self.knot();
        let Some(&from) = self.sewn.last() else {
            self.sewn.push(to);
            return;
        };
        let far = from.distance(to);
        if far <= 1e-9 {
            return;
        }
        let stitches = ((far / self.length - 1e-9).ceil() as usize).clamp(1, ((far / MIN_LENGTH) as usize).max(1));
        self.sewn
            .extend((1..=stitches).map(|k| from.lerp(to, k as f64 / stitches as f64)));
    }
}

/// A contour's rings (`levels`, as they're drawn, level by level from
/// the outline in) in the order they're sewn, as lengths of thread: one
/// for each part of the shape that rings join. `spiral`: a ring with
/// one ring inside it and no other is sewn as a turn that slides over
/// to that one. `start`, `end`: where the object is told to start and
/// to end. Told to end, the part with the outline nearest there is sewn
/// last and the other way, so that it ends on its outside ring at the
/// place nearest; told to start, the part nearest there is sewn first,
/// from its outside ring at the place nearest (told both, where it's
/// the one part, it's the end that's kept).
pub(super) fn routed(
    levels: &[Vec<Vec<Point>>],
    area: &Area,
    spacing: f64,
    length: f64,
    spiral: bool,
    start: Option<Point>,
    end: Option<Point>,
) -> Vec<Vec<Point>> {
    let Some(web) = Web::new(levels, area, spacing, length) else {
        return Vec::new();
    };
    let mut parts = web.parts();
    let last = end.map(|end| parts.remove(web.nearest_part(&parts, end)));
    let mut lines = Vec::new();
    let mut at = start;
    while !parts.is_empty() {
        let part = parts.remove(at.map_or(0, |at| web.nearest_part(&parts, at)));
        let line = web.tour(&part, at, spiral);
        at = line.last().copied().or(at);
        lines.push(line);
    }
    if let (Some(part), Some(end)) = (last, end) {
        let mut line = web.tour(&part, Some(end), spiral);
        line.reverse();
        lines.push(line);
    }
    lines.retain(|line| line.len() >= 2);
    lines
}

impl Web {
    /// None, with no ring big enough to sew.
    fn new(levels: &[Vec<Vec<Point>>], area: &Area, spacing: f64, length: f64) -> Option<Web> {
        let mut rings = Vec::new();
        for (level, drawn) in levels.iter().enumerate() {
            for line in drawn {
                // (What's too small for three stitches isn't sewn.)
                if running::run(line, length).len() >= 4 {
                    rings.push(Ring::new(level, line.clone(), spacing));
                }
            }
        }
        if rings.is_empty() {
            return None;
        }
        let squares = Squares::new(&rings, spacing);
        let mut web = Web {
            beside: vec![Vec::new(); rings.len()],
            rings,
            links: Vec::new(),
            spacing,
            length,
        };
        web.link(&squares, area, None);
        // Rings as far in as each other are stepped between only where
        // that joins what the rings one inside another leave apart, in
        // one part of the shape: the rings in from its outline and
        // those out from a hole, where they meet with none between.
        let parts = web.parts();
        let home: Vec<Option<usize>> = (parts.iter())
            .map(|part| {
                let at = web.rings[part[0]].line[0];
                area.polygons.iter().position(|polygon| polygon.contains(at))
            })
            .collect();
        let shared: Vec<bool> = (home.iter())
            .map(|polygon| home.iter().filter(|other| *other == polygon).count() > 1)
            .collect();
        if shared.contains(&true) {
            let mut lot = vec![(0, false); web.rings.len()];
            for (k, part) in parts.iter().enumerate() {
                for &ring in part {
                    lot[ring] = (k, shared[k]);
                }
            }
            web.link(&squares, area, Some(&lot));
        }
        Some(web)
    }

    /// Finds the rings that lie beside one another, and where: one
    /// inside the other, a step apart; or, given the lot each ring is
    /// in so far (`apart`, and whether it's to be joined to another),
    /// as far in as each other and in different lots, where they meet.
    fn link(&mut self, squares: &Squares, area: &Area, apart: Option<&[(usize, bool)]>) {
        let rings = &self.rings;
        let spacing = self.spacing;
        let most = spacing * if apart.is_some() { MEET } else { BESIDE };
        // (The links found so far, by their two rings; those of the
        // ring in hand, by the other ring; and the rings near a place.)
        let mut found: HashMap<(usize, usize), usize> = HashMap::new();
        let mut here: Vec<(usize, usize)> = Vec::new();
        let mut near: Vec<(usize, f64, f64)> = Vec::new();
        for b in 0..rings.len() {
            if apart.is_some_and(|lot| !lot[b].1) {
                continue;
            }
            here.clear();
            let level = rings[b].level;
            for spot in 0..rings[b].spots {
                let place = rings[b].spot(spot);
                let p = rings[b].at(place);
                // The rings a level out; and, from every other place,
                // those a level in: a small ring beside a long one is
                // found from its own places, which are closer together.
                // Or those as far in, written after this one.
                let inward = spot % 2 == 0;
                let reach = |a: usize| {
                    let other = rings[a].level;
                    match apart {
                        Some(lot) => (other == level && a > b && lot[a].0 != lot[b].0).then_some(most),
                        None => (other + 1 == level || (inward && other == level + 1)).then_some(most),
                    }
                };
                squares.near(rings, p, most, reach, &mut near);
                for &(a, on_a, far) in &near {
                    // (Not across cloth that's no part of the shape.)
                    if apart.is_some() && !area.contains(p.midpoint(rings[a].at(on_a))) {
                        continue;
                    }
                    let link = match here.iter().find(|(other, _)| *other == a) {
                        Some((_, link)) => *link,
                        None => {
                            let link = *found.entry((a.min(b), a.max(b))).or_insert_with(|| {
                                self.links.push(Link {
                                    a: a.min(b),
                                    b: a.max(b),
                                    meet: apart.is_some(),
                                    gates: Vec::new(),
                                    least: f64::INFINITY,
                                    bare: (0.0, 0.0),
                                });
                                self.links.len() - 1
                            });
                            here.push((a, link));
                            link
                        }
                    };
                    let link = &mut self.links[link];
                    link.gates.push(if link.a == b {
                        Gate {
                            on_a: place,
                            on_b: on_a,
                            far,
                        }
                    } else {
                        Gate { on_a, on_b: place, far }
                    });
                    link.least = link.least.min(far);
                }
            }
        }
        // The longest way round each ring of a link from one of its
        // steps to the next.
        let bare = |mut places: Vec<f64>, round: f64| {
            places.sort_by(f64::total_cmp);
            let wrapped = places
                .first()
                .map_or(round, |first| first + round - places[places.len() - 1]);
            places.windows(2).map(|two| two[1] - two[0]).fold(wrapped, f64::max)
        };
        for link in &mut self.links {
            link.bare = (
                bare(
                    link.gates.iter().map(|gate| gate.on_a).collect(),
                    self.rings[link.a].length(),
                ),
                bare(
                    link.gates.iter().map(|gate| gate.on_b).collect(),
                    self.rings[link.b].length(),
                ),
            );
        }
        for beside in &mut self.beside {
            beside.clear();
        }
        for (l, link) in self.links.iter().enumerate() {
            self.beside[link.a].push((l, link.b));
            self.beside[link.b].push((l, link.a));
        }
    }

    /// The rings in lots that links join, each lot in the order its
    /// rings are written, the lots by their first ring.
    fn parts(&self) -> Vec<Vec<usize>> {
        let mut lot = vec![usize::MAX; self.rings.len()];
        let mut parts: Vec<Vec<usize>> = Vec::new();
        for first in 0..self.rings.len() {
            if lot[first] != usize::MAX {
                continue;
            }
            let mut part = vec![first];
            lot[first] = parts.len();
            let mut next = 0;
            while next < part.len() {
                for &(_, other) in &self.beside[part[next]] {
                    if lot[other] == usize::MAX {
                        lot[other] = parts.len();
                        part.push(other);
                    }
                }
                next += 1;
            }
            part.sort_unstable();
            parts.push(part);
        }
        parts
    }

    /// The outermost rings of a part: those it can be begun with.
    fn outermost<'a>(&'a self, part: &'a [usize]) -> impl Iterator<Item = usize> + 'a {
        let level = part.iter().map(|ring| self.rings[*ring].level).min();
        (part.iter().copied()).filter(move |ring| Some(self.rings[*ring].level) == level)
    }

    /// Of `parts`, the one with an outermost ring nearest `at`: the
    /// first of them, unless a later one is nearer by more than
    /// [`super::NEARER`].
    fn nearest_part(&self, parts: &[Vec<usize>], at: Point) -> usize {
        let mut best = (f64::INFINITY, 0);
        for (k, part) in parts.iter().enumerate() {
            for ring in self.outermost(part) {
                let far = self.rings[ring].nearest(at).1;
                if far < best.0 - super::NEARER {
                    best = (far, k);
                }
            }
        }
        best.1
    }

    /// Whether `other`, beside `ring`, is the far side of it from the
    /// outline: further in, or as far in and met.
    fn inside(&self, ring: usize, other: usize) -> bool {
        self.rings[other].level >= self.rings[ring].level
    }

    /// The tree of a part's rings from `root`: from each ring, first
    /// to the rings inside it, then to those it meets, then to those
    /// outside it, and as far down each as it goes before the next.
    fn tree(&self, root: usize) -> Tree {
        let n = self.rings.len();
        let mut tree = Tree {
            up: vec![None; n],
            down: vec![Vec::new(); n],
            order: vec![root],
        };
        let mut seen = vec![false; n];
        seen[root] = true;
        let rank = |from: usize, to: usize| {
            let (here, there) = (self.rings[from].level, self.rings[to].level);
            (if there > here { 0 } else { 1 + usize::from(there < here) }, to)
        };
        let ranked = |ring: usize| {
            let mut beside = self.beside[ring].clone();
            beside.sort_by_key(|(_, other)| rank(ring, *other));
            beside
        };
        let mut stack = vec![(root, ranked(root), 0)];
        while let Some((ring, beside, next)) = stack.last_mut() {
            let ring = *ring;
            let Some(&(link, other)) = beside.get(*next) else {
                stack.pop();
                continue;
            };
            *next += 1;
            if seen[other] {
                continue;
            }
            seen[other] = true;
            tree.up[other] = Some((ring, link));
            tree.down[ring].push(other);
            tree.order.push(other);
            stack.push((other, ranked(other), 0));
        }
        tree
    }

    /// How far along a ring already sewn isn't worth going: no further
    /// than this, the step is taken from where the needle is.
    fn no_walk(&self, ring: &Ring) -> f64 {
        (NO_WALK * self.spacing).max(1.5 * ring.length() / ring.spots as f64)
    }

    /// Where the needle steps to from `place` on `ring`, lined up with
    /// it: the place on `other` nearest there, where that's no further
    /// than a corner's step and the two are one inside the other.
    fn lined_up(&self, ring: usize, place: f64, other: usize, meet: bool) -> Option<f64> {
        let (near, far) = self.rings[other].nearest(self.rings[ring].at(place));
        (!meet && far <= CORNER * self.spacing).then_some(near)
    }

    /// One part's rings, sewn as one length of thread. `begin`: where
    /// it's begun, at the place nearest on the outermost ring nearest;
    /// without, on its first outermost ring, wherever on it the way in
    /// is straightest (where it's drawn from, of places as good).
    fn tour(&self, part: &[usize], begin: Option<Point>, spiral: bool) -> Vec<Point> {
        let mut root = part[0];
        if let Some(begin) = begin {
            let mut least = f64::INFINITY;
            for ring in self.outermost(part) {
                let far = self.rings[ring].nearest(begin).1;
                if far < least - super::NEARER {
                    (least, root) = (far, ring);
                }
            }
        } else if let Some(first) = self.outermost(part).next() {
            root = first;
        }
        let tree = self.tree(root);
        let course = self.course(&tree, root, begin, spiral);
        let mut thread = Thread {
            sewn: vec![self.rings[root].at(course[0].to)],
            line: Vec::new(),
            length: self.length,
        };
        let mut stack = vec![self.visit(&tree, &course, root, course[0].to, false, Some(0), spiral)];
        while let Some(top) = stack.last_mut() {
            let ring = &self.rings[top.ring];
            match top.stage {
                Stage::Sides if top.aside => {
                    // Back from a trip aside, by the step it left by.
                    thread.step(top.sides[top.done].from);
                    (top.aside, top.done) = (false, top.done + 1);
                }
                Stage::Sides => {
                    let Some(side) = top.sides.get(top.done) else {
                        top.stage = Stage::Turn;
                        continue;
                    };
                    if side.ahead - top.sewn > 1e-9 {
                        thread.draw(&ring.stretch(top.entry + top.sewn, side.ahead - top.sewn));
                        top.sewn = side.ahead;
                    }
                    thread.step(side.to);
                    top.aside = true;
                    let next = self.visit(&tree, &course, side.ring, side.entry, false, None, spiral);
                    stack.push(next);
                }
                Stage::Turn => {
                    if top.turn {
                        thread.draw(&ring.stretch(top.entry + top.sewn, ring.length() - top.sewn));
                    }
                    top.stage = Stage::Onward;
                }
                Stage::Onward => {
                    let (main, entry) = (top.main, top.entry);
                    let (other, at, slid) = match top.onward.take() {
                        None => {
                            stack.pop();
                            continue;
                        }
                        Some(Onward::Slide(other, at)) => {
                            let inner = &self.rings[other];
                            let turn = slide(&ring.stretch(entry, ring.length()), &inner.stretch(at, inner.length()));
                            thread.draw(&turn);
                            (other, at, true)
                        }
                        Some(Onward::Step(walk, other, to, at)) => {
                            if let Some(walk) = walk {
                                thread.knot();
                                thread.draw(&ring.walk(entry, walk));
                            }
                            thread.step(to);
                            (other, at, false)
                        }
                    };
                    // On the way to the last ring there's no coming
                    // back; from a turn slid over to on a trip aside,
                    // there is.
                    if main.is_some() {
                        stack.pop();
                    } else {
                        top.stage = Stage::Back;
                    }
                    let next = self.visit(&tree, &course, other, at, slid, main.map(|k| k + 1), spiral);
                    stack.push(next);
                }
                Stage::Back => {
                    // Straight back to where the turn slid from, where
                    // that's a step away; or else by the step to the
                    // nearest place on this ring, and along it.
                    let to = ring.at(top.entry);
                    thread.knot();
                    match thread.sewn.last() {
                        Some(from) if from.distance(to) > CORNER * self.spacing => {
                            let near = ring.nearest(*from).0;
                            thread.step(ring.at(near));
                            thread.draw(&ring.walk(near, top.entry));
                            thread.knot();
                        }
                        _ => thread.step(to),
                    }
                    stack.pop();
                }
            }
        }
        thread.knot();
        thread.sewn
    }

    /// The way from `root` to the ring a part ends with, ring by ring
    /// (the first of them `root`, come to at `to`): of every ring it
    /// could end with, the one that takes least thread sewn twice, in
    /// steps taken there and back by the rings left aside and in going
    /// along rings already sewn to where the next is a step away (a
    /// spiral's turn that slides over to the next takes neither).
    fn course(&self, tree: &Tree, root: usize, begin: Option<Point>, spiral: bool) -> Vec<Leg> {
        let n = self.rings.len();
        let mut entered: Vec<Vec<Entered>> = vec![Vec::new(); n];
        let first = &self.rings[root];
        entered[root] = match begin {
            Some(begin) => vec![Entered {
                place: first.nearest(begin).0,
                cost: 0.0,
                from: 0.0,
            }],
            None => (0..first.spots)
                .map(|spot| Entered {
                    place: first.spot(spot),
                    cost: AS_DRAWN * first.apart(0.0, first.spot(spot)),
                    from: 0.0,
                })
                .collect(),
        };
        // How many steps' length down the tree each ring is, and the
        // ring to end with: the one that's furthest down for the least
        // going along rings.
        let mut depth = vec![0.0; n];
        let mut last = (f64::INFINITY, root);
        for &ring in &tree.order {
            let here = &self.rings[ring];
            entered[ring].sort_by(|a, b| a.place.total_cmp(&b.place));
            let reached = reached(here, &entered[ring]);
            let least = reached.iter().copied().fold(f64::INFINITY, f64::min);
            if least - depth[ring] < last.0 - 1e-9 {
                last = (least - depth[ring], ring);
            }
            for &other in &tree.down[ring] {
                let Some((_, link)) = tree.up[other] else { continue };
                let link = &self.links[link];
                depth[other] = depth[ring] + link.least;
                let mut through: Vec<Entered> = (link.from(ring))
                    .map(|(from, to, far)| Entered {
                        place: to,
                        cost: walked(here, &entered[ring], &reached, from) + (far - link.least),
                        from,
                    })
                    .collect();
                // Straight on from the cheapest place this ring is come
                // to at: by the step lined up with it, or by a spiral's
                // turn sliding over, which takes no step at all.
                let straight = (entered[ring].iter().zip(&reached))
                    .min_by(|a, b| a.1.total_cmp(b.1))
                    .map(|(at, cost)| (at.place, *cost));
                if let Some((from, cost)) = straight {
                    let (near, far) = self.rings[other].nearest(here.at(from));
                    if !link.meet && far <= CORNER * self.spacing {
                        let slid = spiral && self.slides(ring, other);
                        through.push(Entered {
                            place: near,
                            cost: cost + if slid { 0.0 } else { (far - link.least).max(0.0) },
                            from,
                        });
                    }
                }
                entered[other] = through;
            }
        }
        // Back up from the last ring, by the cheapest place each was
        // come to at.
        let cheapest = |ring: usize, to: Option<f64>| {
            let here = &self.rings[ring];
            (entered[ring].iter())
                .min_by(|a, b| {
                    let cost = |e: &Entered| e.cost + to.map_or(0.0, |to| here.apart(e.place, to));
                    cost(a).total_cmp(&cost(b))
                })
                .copied()
                .unwrap_or(Entered {
                    place: 0.0,
                    cost: 0.0,
                    from: 0.0,
                })
        };
        let mut course = Vec::new();
        let mut ring = last.1;
        let mut at = cheapest(ring, None);
        while let Some((before, _)) = tree.up[ring] {
            let (from, to) = (at.from, at.place);
            let came = cheapest(before, Some(from));
            course.push(Leg {
                ring,
                from,
                to,
                walk: self.rings[before].apart(came.place, from),
            });
            (ring, at) = (before, came);
        }
        course.push(Leg {
            ring: root,
            from: 0.0,
            to: at.place,
            walk: 0.0,
        });
        course.reverse();
        course
    }

    /// Whether a spiral's turn can slide over from `ring` to `other`:
    /// one is inside the other, `ring` has no other ring beside it on
    /// that side, and each lies beside the other all the way round (no
    /// stretch of either longer than [`AWAY`] with no step across, or
    /// than the places looked at along it tell).
    fn slides(&self, ring: usize, other: usize) -> bool {
        let inside = self.inside(ring, other);
        let Some(&(link, _)) = self.beside[ring].iter().find(|(_, beside)| *beside == other) else {
            return false;
        };
        let link = &self.links[link];
        let beside = |ring: usize, bare: f64| {
            let ring = &self.rings[ring];
            bare <= (AWAY * self.spacing).max(3.0 * ring.length() / ring.spots as f64)
        };
        !link.meet
            && (self.beside[ring].iter()).all(|(_, beside)| *beside == other || self.inside(ring, *beside) != inside)
            && beside(link.a, link.bare.0)
            && beside(link.b, link.bare.1)
    }

    /// A ring about to be sewn, come to at `entry`: the trips aside
    /// made from it, in the order they're come to going round, and how
    /// the needle goes on from it. `slid`: come to by a turn that slid
    /// over to it. `main`: its place in `course`, on the way to the
    /// last ring.
    #[allow(clippy::too_many_arguments)]
    fn visit(
        &self,
        tree: &Tree,
        course: &[Leg],
        ring: usize,
        entry: f64,
        slid: bool,
        main: Option<usize>,
        spiral: bool,
    ) -> Visit {
        let here = &self.rings[ring];
        let from = here.at(entry);
        let next = main.and_then(|k| course.get(k + 1));
        let mut onward = None;
        if let Some(leg) = next {
            let link = tree.up[leg.ring].map(|(_, link)| &self.links[link]);
            let meet = link.is_some_and(|link| link.meet);
            let other = &self.rings[leg.ring];
            // Along the ring to where the next is a step away, where
            // that's worth going or the next isn't a step from here.
            let gate = Onward::Step(Some(leg.from), leg.ring, other.at(leg.to), leg.to);
            onward = Some(if leg.walk > self.no_walk(here) {
                gate
            } else {
                let (near, far) = other.nearest(from);
                if spiral && self.slides(ring, leg.ring) && far <= SLIDE * self.spacing {
                    Onward::Slide(leg.ring, near)
                } else {
                    (self.lined_up(ring, entry, leg.ring, meet))
                        .map_or(gate, |to| Onward::Step(None, leg.ring, other.at(to), to))
                }
            });
        } else if spiral && main.is_none() {
            // A trip aside goes on, as a spiral, through the one ring
            // its turn can slide over to.
            for &other in &tree.down[ring] {
                let (near, far) = self.rings[other].nearest(from);
                if self.slides(ring, other) && far <= SLIDE * self.spacing {
                    onward = Some(Onward::Slide(other, near));
                    break;
                }
            }
        }
        let gone_on = match onward {
            Some(Onward::Slide(other, _)) | Some(Onward::Step(_, other, ..)) => Some(other),
            None => None,
        };
        let mut sides: Vec<Side> = Vec::new();
        for &other in &tree.down[ring] {
            if Some(other) == gone_on {
                continue;
            }
            let Some((_, link)) = tree.up[other] else { continue };
            let link = &self.links[link];
            // The gate nearest where the ring is come to, either way
            // round: there, where it's no further than isn't worth
            // going.
            let Some((mut at, mut to, _)) = (link.from(ring))
                .min_by(|a, b| (here.apart(entry, a.0) + a.2).total_cmp(&(here.apart(entry, b.0) + b.2)))
            else {
                continue;
            };
            if here.apart(entry, at) <= self.no_walk(here)
                && let Some(lined) = self.lined_up(ring, entry, other, link.meet)
            {
                (at, to) = (entry, lined);
            }
            sides.push(Side {
                ahead: here.ahead(entry, at),
                ring: other,
                from: here.at(at),
                to: self.rings[other].at(to),
                entry: to,
            });
        }
        sides.sort_by(|a, b| a.ahead.total_cmp(&b.ahead));
        // A spiral's turn that's slid over to a ring and slides on from
        // it covers it: it isn't gone round as well.
        let turn = !(slid && sides.is_empty() && matches!(onward, Some(Onward::Slide(..))));
        Visit {
            ring,
            entry,
            main,
            turn,
            sides,
            done: 0,
            aside: false,
            sewn: 0.0,
            onward,
            stage: Stage::Sides,
        }
    }
}

/// For each place a ring may be come to at (`entered`, in order round
/// the ring), the least it costs to be there: come to there, or come
/// to at another and gone along the ring from it, either way round.
fn reached(ring: &Ring, entered: &[Entered]) -> Vec<f64> {
    let n = entered.len();
    let mut least: Vec<f64> = entered.iter().map(|e| e.cost).collect();
    if n < 2 {
        return least;
    }
    // (Twice round each way: once for the cheapest to reach them all.)
    for k in 1..2 * n {
        let (i, before) = (k % n, (k - 1) % n);
        let far = ring.ahead(entered[before].place, entered[i].place);
        least[i] = least[i].min(least[before] + far);
    }
    for k in (0..2 * n - 1).rev() {
        let (i, after) = (k % n, (k + 1) % n);
        let far = ring.ahead(entered[i].place, entered[after].place);
        least[i] = least[i].min(least[after] + far);
    }
    least
}

/// The least it costs to be at `place` on a ring: by the places it may
/// be come to at either side of there (`entered`, in order round the
/// ring, and what each takes: see [`reached`]).
fn walked(ring: &Ring, entered: &[Entered], reached: &[f64], place: f64) -> f64 {
    let n = entered.len();
    if n == 0 {
        return f64::INFINITY;
    }
    let after = entered.partition_point(|e| e.place < place) % n;
    let before = (after + n - 1) % n;
    (reached[before] + ring.ahead(entered[before].place, place))
        .min(reached[after] + ring.ahead(place, entered[after].place))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{FillRule, pt};

    /// A rectangle 40 by 30 with a hole 10 across in its middle.
    fn holed() -> Area {
        Area::from_rings(
            &[
                vec![pt(0.0, 0.0), pt(40.0, 0.0), pt(40.0, 30.0), pt(0.0, 30.0)],
                vec![pt(15.0, 10.0), pt(25.0, 10.0), pt(25.0, 20.0), pt(15.0, 20.0)],
            ],
            FillRule::EvenOdd,
        )
    }

    #[test]
    fn rings_lie_beside_the_one_inside_them() {
        let area = holed();
        let levels = super::super::drawn(&area, 1.0);
        let web = Web::new(&levels, &area, 1.0, 2.5).unwrap();
        // Five rings in from the outline and five out from the hole,
        // which meet above and below it; then two more each side of it.
        assert_eq!(web.rings.len(), 14);
        let level = |ring: usize| web.rings[ring].level;
        assert_eq!(
            (0..14).map(level).collect::<Vec<_>>(),
            [0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6]
        );
        // Each of the two beside the hole lies beside both rings round
        // it, and beside the one inside itself: so they're all one
        // part, and the two round it needn't be stepped between.
        for ring in [10, 11] {
            let mut beside: Vec<usize> = web.beside[ring].iter().map(|(_, other)| *other).collect();
            beside.sort_unstable();
            assert_eq!(beside, [8, 9, ring + 2]);
        }
        assert_eq!(web.parts().len(), 1);
        assert!(web.links.iter().all(|link| !link.meet));
        // Every step is a spacing long, at its least.
        for link in &web.links {
            assert!(
                link.gates.iter().all(|gate| gate.far <= BESIDE),
                "{} {}",
                link.a,
                link.b
            );
            assert!((link.least - 1.0).abs() < 0.01, "{} {}: {}", link.a, link.b, link.least);
        }
    }

    #[test]
    fn rings_that_meet_with_none_between_them_are_one_part() {
        // A frame 8 wide, in rings 2 apart: two in from its outline and
        // two out from its hole, the inner two 2 apart with no ring
        // between them to join them. And two squares apart are two.
        let square =
            |x: f64, y: f64, side: f64| vec![pt(x, y), pt(x + side, y), pt(x + side, y + side), pt(x, y + side)];
        let frame = Area::from_rings(&[square(0.0, 0.0, 40.0), square(8.0, 8.0, 24.0)], FillRule::EvenOdd);
        let web = Web::new(&super::super::drawn(&frame, 2.0), &frame, 2.0, 2.5).unwrap();
        assert_eq!(web.rings.len(), 4);
        assert_eq!(web.parts().len(), 1);
        let met: Vec<(usize, usize)> = (web.links.iter())
            .filter(|link| link.meet)
            .map(|link| (link.a, link.b))
            .collect();
        assert_eq!(met, [(2, 3)]);
        let apart = Area::from_rings(&[square(0.0, 0.0, 10.0), square(13.0, 0.0, 10.0)], FillRule::EvenOdd);
        let web = Web::new(&super::super::drawn(&apart, 2.0), &apart, 2.0, 2.5).unwrap();
        assert_eq!(web.parts().len(), 2);
        assert!(web.links.iter().all(|link| !link.meet));
    }

    #[test]
    fn a_ring_is_gone_along_either_way_and_stretches_past_where_its_drawn_from() {
        let square = vec![pt(0.0, 0.0), pt(4.0, 0.0), pt(4.0, 4.0), pt(0.0, 4.0), pt(0.0, 0.0)];
        let ring = Ring::new(0, square, 1.0);
        assert_eq!(ring.length(), 16.0);
        assert_eq!(ring.at(5.0), pt(4.0, 1.0));
        assert_eq!(ring.at(-1.0), pt(0.0, 1.0));
        assert_eq!((ring.ahead(15.0, 1.0), ring.apart(1.0, 15.0)), (2.0, 2.0));
        // From the last side on past the first corner.
        assert_eq!(ring.stretch(15.0, 3.0), [pt(0.0, 1.0), pt(0.0, 0.0), pt(2.0, 0.0)]);
        // Once round from the middle of a side.
        let round = ring.stretch(2.0, 16.0);
        assert_eq!((round.len(), round[0], round[5]), (6, pt(2.0, 0.0), pt(2.0, 0.0)));
        // The shorter way: back.
        assert_eq!(ring.walk(1.0, 15.0), [pt(1.0, 0.0), pt(0.0, 0.0), pt(0.0, 1.0)]);
        assert_eq!(ring.nearest(pt(5.0, 3.0)), (7.0, 1.0));
    }

    #[test]
    fn the_least_to_be_at_a_place_is_by_the_nearer_way_round() {
        let square = vec![pt(0.0, 0.0), pt(4.0, 0.0), pt(4.0, 4.0), pt(0.0, 4.0), pt(0.0, 0.0)];
        let ring = Ring::new(0, square, 1.0);
        let at = |place: f64, cost: f64| Entered { place, cost, from: 0.0 };
        // Come to free at 1 and at a cost of 10 at 9: to be at 9 is
        // cheaper come to at 1 and gone along from there, 8 either way.
        let entered = [at(1.0, 0.0), at(9.0, 10.0)];
        let least = reached(&ring, &entered);
        assert_eq!(least, [0.0, 8.0]);
        assert_eq!(walked(&ring, &entered, &least, 15.0), 2.0);
        assert_eq!(walked(&ring, &entered, &least, 4.0), 3.0);
    }
}
