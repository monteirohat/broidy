//! Satin columns found in a filled shape: a letter's strokes, a stem, a
//! ring. What's drawn is the shape's outline; what a satin needs is each
//! stroke's two sides.
//!
//! How they're found: the outline is cut into short steps and the points
//! joined into triangles inside the shape. A triangle with two sides
//! across the shape is part of a stroke, one with a single side across is
//! a stroke's end, and one with all three across is where strokes meet.
//! (This is Prasad's chordal axis.) A stub of a stroke, as a square
//! corner makes, is taken back into the stroke it sticks out of; where
//! strokes meet, the two that run straightest through go on as one and
//! the third butts against them. The sides across the shape, in order
//! along a stroke, are where its stitches lie.

use crate::geom::delaunay::triangles;
use crate::geom::polyline::{self, Measured};
use crate::geom::{Area, Point, Polygon};
use crate::stitch::satin::Rails;
use std::collections::HashMap;

/// How far apart the outline's points are, mm: the finest stroke found
/// is about this wide.
const STEP: f64 = 0.35;
/// Points of an outline nearer each other than this, mm, are one.
const CLOSE: f64 = 0.02;
/// The most points an outline is cut into: a bigger shape has them
/// further apart.
const MOST_POINTS: usize = 30_000;
/// A stub is taken back into its stroke when all of it lies within this
/// many radii of the half circle on the side it joins by.
const STUB: f64 = 1.15;
/// How long a blunt end's edge is, in widths of its stroke there, at
/// the least and at the most: longer, and it's cut off at so much of a
/// slant that it's a point.
const BLUNT: (f64, f64) = (0.5, 2.0);
/// How far back along a stroke's sides from its end a blunt end's
/// corners are looked for, in widths of the stroke.
const BLUNT_BACK: f64 = 1.2;
/// How sharply the outline turns at a corner of a blunt end, radians.
const BLUNT_TURN: f64 = 0.5;
/// Two strokes that meet go on as one when their directions' dot
/// product is under this (they're within about 50° of a straight line).
const THROUGH: f64 = -0.64;
/// How near each other two pairs of strokes' cosines are for the pairs
/// to be as straight as each other.
const TIED: f64 = 0.06;
/// A stroke between two meetings no longer than this many times as
/// it's wide is a link (see [`Shape::link`]).
const LINK: f64 = 1.5;
/// Stitches across a stroke's end are this far apart until the satin
/// places its own, and the end stops where it's narrower than
/// [`NARROWEST`].
const CAP_STEP: f64 = 0.5;
const NARROWEST: f64 = 0.4;
/// How far a stroke that butts against another runs on into it, so no
/// cloth shows between them once the thread pulls.
const BUTT: f64 = 0.6;
/// Where three strokes meet and none goes through, each runs this share
/// of the way in: together they cover the meeting place.
const MEET: f64 = 0.45;
/// Places that face each other across a stroke are kept this far apart
/// along it: between them the satin matches the sides in proportion.
const FACING_APART: f64 = 0.8;

/// The columns of a shape.
#[derive(Clone, Debug, Default)]
pub struct Columns {
    /// Each stroke's two sides, with the places along them that face
    /// each other.
    pub rails: Vec<Rails>,
    /// The widest any of them gets, mm.
    pub widest: f64,
}

/// Finds the satin columns of everything `area` covers.
pub fn columns(area: &Area) -> Columns {
    columns_through(area, THROUGH)
}

/// The columns of everything `area` covers, two strokes that meet
/// going on as one where their directions' dot product is under
/// `through`.
fn columns_through(area: &Area, through: f64) -> Columns {
    let mut found = Columns::default();
    for polygon in &area.polygons {
        let shape = Shape::of(polygon, through);
        shape.columns(&mut found);
    }
    found
}

/// Where the columns found in everything `area` covers meet: each a
/// line across the shape, from a point of its outline to another, that
/// one column ends at and the next begins.
///
/// Where three strokes meet, the two that go on as one are a column
/// through the meeting and the third's side into it is the join; where
/// none go through, the two straightest are taken to, so that the parts
/// either side of the joins are columns each.
pub fn joins(area: &Area) -> Vec<(Point, Point)> {
    let mut found = Vec::new();
    for polygon in &area.polygons {
        let shape = Shape::of(polygon, THROUGH);
        for t in 0..shape.tris.len() as u32 {
            if shape.gone[t as usize] {
                continue;
            }
            let ways = shape.across(t);
            let [a, b, c] = ways[..] else { continue };
            let (one, other) = match shape.through.get(&t) {
                Some(&pair) => pair,
                None => {
                    let (ha, hb, hc) = (shape.heading(t, a), shape.heading(t, b), shape.heading(t, c));
                    let pairs = [(ha.dot(hb), a, b), (ha.dot(hc), a, c), (hb.dot(hc), b, c)];
                    let straightest = pairs.iter().min_by(|x, y| x.0.total_cmp(&y.0)).unwrap();
                    (straightest.1, straightest.2)
                }
            };
            for side in ways.into_iter().filter(|&side| side != one && side != other) {
                found.push((shape.points[side.0 as usize], shape.points[side.1 as usize]));
            }
        }
    }
    found
}

/// How far past the outline a join is cut, mm, so that it's cut through
/// where the outline slants; and how wide the cut is.
const CUT_PAST: f64 = 0.1;
const CUT_WIDE: f64 = 0.02;
/// A join shorter than this, mm, cuts nothing.
const JOIN_LEAST: f64 = 0.1;
/// How far the columns either side of a join run on over it, mm: half
/// each of what a stroke that butts against another runs on into it.
const JOIN_OVER: f64 = BUTT / 2.0;

/// The columns of everything `area` covers, as [`columns`] finds them;
/// or, with joins set by hand, those of each part the shape is cut into
/// at them, each running on a little over the joins it ends at so no
/// cloth shows between them. A join's ends are taken to the nearest
/// points of the outline first.
pub fn columns_joined(area: &Area, joins: &[(Point, Point)]) -> Columns {
    columns_met(area, joins, THROUGH)
}

/// The columns of everything `area` covers as [`columns_joined`] finds
/// them, for a satin divided at its corners (see
/// [`crate::model::SatinCorners::Divided`]): where three strokes meet,
/// the two straightest always go on as one, however far from straight,
/// and the third ends on them (but that a link between two meetings is
/// never the third: see [`Shape::link`]). The column they make is one with a
/// corner there, which is divided as any corner is, where by the usual
/// way the three would each run on into the meeting place and lie
/// there one over another.
pub fn columns_to_divide(area: &Area, joins: &[(Point, Point)]) -> Columns {
    columns_met(area, joins, 1.0)
}

fn columns_met(area: &Area, joins: &[(Point, Point)], through: f64) -> Columns {
    let Some(parts) = parts_joined(area, joins) else {
        return columns_through(area, through);
    };
    let mut found = Columns::default();
    for part in parts {
        let some = columns_through(&part, through);
        found.widest = found.widest.max(some.widest);
        found.rails.extend(some.rails);
    }
    found
}

/// The parts a shape is cut into at its joins set by hand, each grown
/// over the joins it ends at: what's sewn a part at a time. None, where
/// none of them cuts it: one whose middle isn't in the shape (of
/// another line of lettering, or put off it) is across nothing.
fn parts_joined(area: &Area, joins: &[(Point, Point)]) -> Option<Vec<Area>> {
    let cuts: Vec<Vec<Point>> = (joins.iter())
        .filter(|&&(a, b)| area.contains(a.lerp(b, 0.5)))
        .filter_map(|&(a, b)| {
            let (a, b) = (onto_outline(area, a), onto_outline(area, b));
            let along = (b - a).normalized();
            if a.distance(b) < JOIN_LEAST || along == Point::ZERO {
                return None;
            }
            let (a, b) = (a - along * CUT_PAST, b + along * CUT_PAST);
            let side = Point::new(-along.y, along.x) * (CUT_WIDE / 2.0);
            Some(vec![a - side, b - side, b + side, a + side])
        })
        .collect();
    if cuts.is_empty() {
        return None;
    }
    let parts = area.difference(&Area::from_rings(&cuts, crate::geom::FillRule::NonZero));
    let held = (parts.polygons.into_iter()).map(|part| {
        let alone = Area { polygons: vec![part] };
        // Grown over the joins, within the shape: and of what that is,
        // only what holds the part itself (not a sliver from across a
        // narrow gap).
        let own = alone.area();
        let grown = alone.offset(JOIN_OVER).intersection(area);
        Area {
            polygons: (grown.polygons.into_iter())
                .filter(|piece| {
                    let piece = Area {
                        polygons: vec![piece.clone()],
                    };
                    piece.intersection(&alone).area() > own * 0.5
                })
                .collect(),
        }
    });
    Some(held.collect())
}

/// Where the columns of the parts a shape is cut into at its joins set
/// by hand meet, as they're found in each part (see [`joins`]): with
/// none set, where they meet in the whole of it. One found where a join
/// set by hand already is isn't said again.
pub fn joins_beside(area: &Area, kept: &[(Point, Point)]) -> Vec<(Point, Point)> {
    let Some(parts) = parts_joined(area, kept) else {
        return joins(area);
    };
    let near_kept = |(a, b): (Point, Point)| {
        let middle = a.lerp(b, 0.5);
        (kept.iter()).any(|&(c, d)| polyline::nearest(&[c, d], middle).is_some_and(|near| near.distance < JOIN_SAME))
    };
    (parts.iter())
        .flat_map(joins)
        .filter(|&join| !near_kept(join))
        .collect()
}

/// A join found this near one set by hand, mm (its middle from it), is
/// that one.
const JOIN_SAME: f64 = 1.0;
/// How many ways through a point a join put in there is tried, over a
/// half turn.
const ACROSS_WAYS: usize = 180;

/// The shortest straight line across a shape through `p`, from a point
/// of its outline to another: where a join put in at `p` goes. None,
/// where `p` isn't in the shape.
pub fn across(area: &Area, p: Point) -> Option<(Point, Point)> {
    if !area.contains(p) {
        return None;
    }
    let steps: Vec<(Point, Point)> = (area.rings())
        .flat_map(|ring| (0..ring.len()).map(move |k| (ring[k], ring[(k + 1) % ring.len()])))
        .collect();
    let mut shortest: Option<(f64, Point, Point)> = None;
    for k in 0..ACROSS_WAYS {
        let turn = std::f64::consts::PI * k as f64 / ACROSS_WAYS as f64;
        let way = Point::new(turn.cos(), turn.sin());
        // How far the outline is ahead along it, and behind.
        let (mut ahead, mut behind) = (f64::INFINITY, f64::INFINITY);
        for &(a, b) in &steps {
            let (step, to) = (b - a, a - p);
            let facing = way.cross(step);
            if facing.abs() < 1e-12 {
                continue;
            }
            let (far, share) = (to.cross(step) / facing, to.cross(way) / facing);
            if !(0.0..=1.0).contains(&share) {
                continue;
            }
            match far >= 0.0 {
                true => ahead = ahead.min(far),
                false => behind = behind.min(-far),
            }
        }
        let long = ahead + behind;
        if long.is_finite() && shortest.is_none_or(|(least, ..)| long < least) {
            shortest = Some((long, p - way * behind, p + way * ahead));
        }
    }
    shortest.map(|(_, a, b)| (a, b))
}

/// The point of the outline of `area`, its holes' too, nearest `p`.
/// `p` itself, of an area with none.
pub fn onto_outline(area: &Area, p: Point) -> Point {
    (area.rings())
        .filter_map(|ring| polyline::nearest(&polyline::closed(ring), p))
        .min_by(|one, other| one.distance.total_cmp(&other.distance))
        .map_or(p, |near| near.point)
}

/// What a side of a triangle is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    /// A step of the outline.
    Rim,
    /// Across the shape, from one part of its outline to another.
    Across,
    /// Was across, to a stub that's been taken back: the outline goes
    /// round the stub from one end of it to the other.
    Stub,
    /// Neither: outside the triangles, yet not a step of the outline.
    Open,
}

type Key = (u32, u32);

fn key(a: u32, b: u32) -> Key {
    (a.min(b), a.max(b))
}

/// A shape's outline as points, and the triangles between them.
struct Shape {
    points: Vec<Point>,
    /// Each point's ring, and each ring's first point and how many it has.
    ring_of: Vec<u32>,
    rings: Vec<(u32, u32)>,
    tris: Vec<[u32; 3]>,
    gone: Vec<bool>,
    sides: HashMap<Key, Side>,
    /// The (one or two) triangles on each side.
    beside: HashMap<Key, [u32; 2]>,
    /// Where strokes meet and two go on as one: the sides those two come
    /// in by.
    through: HashMap<u32, (Key, Key)>,
    /// It's read for a satin divided at its corners (see
    /// [`columns_to_divide`]).
    divided: bool,
}

const NONE: u32 = u32::MAX;

impl Shape {
    fn of(polygon: &Polygon, through: f64) -> Shape {
        let around: f64 = polygon
            .rings()
            .map(|r| crate::geom::polyline::length(&crate::geom::polyline::closed(r)))
            .sum();
        let step = STEP.max(around / MOST_POINTS as f64);
        let mut points: Vec<Point> = Vec::new();
        let mut ring_of: Vec<u32> = Vec::new();
        let mut rings: Vec<(u32, u32)> = Vec::new();
        // (A hair's scatter, so no four points are on one circle and no
        // three in one line: the triangles are then the only ones.)
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut hair = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            ((seed >> 11) as f64 / (1u64 << 53) as f64 - 0.5) * 4e-6
        };
        for ring in polygon.rings() {
            let first = points.len() as u32;
            // (Points all but on top of each other, as an area cut from
            // others can have, say nothing of its shape and make
            // triangles of no width.)
            let mut ring = ring.clone();
            crate::geom::polyline::dedupe(&mut ring, CLOSE);
            if ring.len() > 3 && ring[0].distance(ring[ring.len() - 1]) < CLOSE {
                ring.pop();
            }
            for i in 0..ring.len() {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                let far = a.distance(b);
                if far < 1e-9 {
                    continue;
                }
                let parts = (far / step).ceil().max(1.0) as usize;
                for k in 0..parts {
                    points.push(a.lerp(b, k as f64 / parts as f64) + Point::new(hair(), hair()));
                    ring_of.push(rings.len() as u32);
                }
            }
            rings.push((first, points.len() as u32 - first));
        }
        let mut shape = Shape {
            points,
            ring_of,
            rings,
            tris: Vec::new(),
            gone: Vec::new(),
            sides: HashMap::new(),
            beside: HashMap::new(),
            through: HashMap::new(),
            divided: through >= 1.0,
        };
        // The triangles inside the shape, and what each of their sides is.
        for t in triangles(&shape.points) {
            let middle = (shape.points[t[0]] + shape.points[t[1]] + shape.points[t[2]]) / 3.0;
            if polygon.contains(middle) {
                shape.tris.push([t[0] as u32, t[1] as u32, t[2] as u32]);
            }
        }
        shape.gone = vec![false; shape.tris.len()];
        for (k, t) in shape.tris.iter().enumerate() {
            for e in 0..3 {
                let beside = shape.beside.entry(key(t[e], t[(e + 1) % 3])).or_insert([NONE; 2]);
                beside[usize::from(beside[0] != NONE)] = k as u32;
            }
        }
        for (&side, beside) in &shape.beside {
            let what = if shape.next_on_ring(side.0, side.1) {
                Side::Rim
            } else if beside[1] != NONE {
                Side::Across
            } else {
                Side::Open
            };
            shape.sides.insert(side, what);
        }
        shape.take_back_stubs();
        // (Links are read where two of three always go through: for a
        // satin divided at its corners.)
        shape.find_throughs(through, shape.divided);
        shape
    }

    /// Whether two points are one step of the outline apart.
    fn next_on_ring(&self, a: u32, b: u32) -> bool {
        let ring = self.ring_of[a as usize];
        if ring != self.ring_of[b as usize] {
            return false;
        }
        let (first, n) = self.rings[ring as usize];
        let (i, j) = (a - first, b - first);
        n > 2 && ((i + 1) % n == j || (j + 1) % n == i)
    }

    /// The outline from one point to another on the same ring, the
    /// shorter way round: each point passed, and the last.
    fn round(&self, from: u32, to: u32) -> Vec<Point> {
        let ring = self.ring_of[from as usize];
        if ring != self.ring_of[to as usize] || from == to {
            return vec![self.points[to as usize]];
        }
        let (first, n) = self.rings[ring as usize];
        let walk = |forward: bool| -> (Vec<Point>, f64) {
            let (mut out, mut far) = (Vec::new(), 0.0);
            let (mut at, mut last) = (from - first, self.points[from as usize]);
            while at != to - first {
                at = if forward { (at + 1) % n } else { (at + n - 1) % n };
                let p = self.points[(first + at) as usize];
                far += last.distance(p);
                last = p;
                out.push(p);
            }
            (out, far)
        };
        let (one, other) = (walk(true), walk(false));
        if one.1 <= other.1 { one.0 } else { other.0 }
    }

    fn side(&self, a: u32, b: u32) -> Side {
        self.sides.get(&key(a, b)).copied().unwrap_or(Side::Open)
    }

    /// A triangle's sides that go across the shape.
    fn across(&self, t: u32) -> Vec<Key> {
        let v = self.tris[t as usize];
        (0..3)
            .map(|e| key(v[e], v[(e + 1) % 3]))
            .filter(|k| self.sides[k] == Side::Across)
            .collect()
    }

    /// The triangle on the other side of `side` from `t`.
    fn over(&self, side: Key, t: u32) -> u32 {
        let [a, b] = self.beside[&side];
        if a == t { b } else { a }
    }

    /// A triangle's corner that isn't on `side`.
    fn apex(&self, t: u32, side: Key) -> u32 {
        *self.tris[t as usize]
            .iter()
            .find(|&&v| v != side.0 && v != side.1)
            .unwrap()
    }

    fn middle(&self, t: u32) -> Point {
        let v = self.tris[t as usize];
        (self.points[v[0] as usize] + self.points[v[1] as usize] + self.points[v[2] as usize]) / 3.0
    }

    fn middle_of(&self, side: Key) -> Point {
        self.points[side.0 as usize].midpoint(self.points[side.1 as usize])
    }

    fn long(&self, side: Key) -> f64 {
        self.points[side.0 as usize].distance(self.points[side.1 as usize])
    }

    /// Stubs taken back into the strokes they stick out of, until there
    /// are none: a square corner's two, a serif's, a bump's.
    fn take_back_stubs(&mut self) {
        loop {
            // Found first and taken back together: a square end's two
            // corners are both stubs of the same meeting, and taking one
            // back would hide the other.
            let mut stubs: Vec<(Vec<u32>, Key)> = Vec::new();
            for t in 0..self.tris.len() as u32 {
                if self.gone[t as usize] {
                    continue;
                }
                let [mut entry] = self.across(t)[..] else { continue };
                // Along the stub from its end to where it joins.
                let mut stub = vec![t];
                let mut cur = self.over(entry, t);
                let joins = loop {
                    let ways = self.across(cur);
                    match ways.len() {
                        2 if stub.len() <= self.tris.len() => {
                            stub.push(cur);
                            let exit = if ways[0] == entry { ways[1] } else { ways[0] };
                            cur = self.over(exit, cur);
                            entry = exit;
                        }
                        3 => break true,
                        _ => break false,
                    }
                };
                if !joins {
                    continue;
                }
                let (middle, reach) = (self.middle_of(entry), self.long(entry) / 2.0 * STUB);
                let within = stub
                    .iter()
                    .flat_map(|&s| self.tris[s as usize])
                    .all(|v| self.points[v as usize].distance(middle) <= reach);
                if within {
                    stubs.push((stub, entry));
                }
            }
            if stubs.is_empty() {
                return;
            }
            for (stub, entry) in stubs {
                for s in stub {
                    self.gone[s as usize] = true;
                }
                self.sides.insert(entry, Side::Stub);
            }
        }
    }

    /// Which way a stroke heads off from where it meets others at `t`,
    /// leaving by `side`.
    fn heading(&self, t: u32, side: Key) -> Point {
        let from = self.middle(t);
        let enough = self.long(side) * 1.5;
        let (mut entry, mut cur, mut at) = (side, self.over(side, t), self.middle_of(side));
        for _ in 0..200 {
            let ways = self.across(cur);
            if ways.len() != 2 {
                // Its end, or another meeting: as far as it goes.
                at = self.middle(cur);
                break;
            }
            let exit = if ways[0] == entry { ways[1] } else { ways[0] };
            at = self.middle_of(exit);
            if at.distance(from) >= enough {
                break;
            }
            cur = self.over(exit, cur);
            entry = exit;
        }
        (at - from).normalized()
    }

    /// Whether the stroke that leaves the meeting at `t` by `side` is
    /// only a link between that meeting and the next: no longer than
    /// [`LINK`] times as it's wide, and ended where it meets others
    /// again and not at an end of its own (the bar an R's bowl comes
    /// back to its stem by).
    fn link(&self, t: u32, side: Key) -> bool {
        let most = self.long(side) * LINK;
        let (mut entry, mut cur, mut at) = (side, self.over(side, t), self.middle_of(side));
        let mut long = self.middle(t).distance(at);
        for _ in 0..200 {
            if cur == NONE || self.gone[cur as usize] {
                return false;
            }
            let ways = self.across(cur);
            if ways.len() != 2 {
                return ways.len() == 3 && long + at.distance(self.middle(cur)) <= most;
            }
            let exit = if ways[0] == entry { ways[1] } else { ways[0] };
            long += at.distance(self.middle_of(exit));
            if long > most {
                return false;
            }
            at = self.middle_of(exit);
            cur = self.over(exit, cur);
            entry = exit;
        }
        false
    }

    /// Where three strokes meet, whether two of them are one stroke going
    /// through. With `links`, a link among the three (see
    /// [`Shape::link`]) is never the one that butts: it's the end of
    /// one of the other two, the one it runs straighter into, and the
    /// third butts against them.
    fn find_throughs(&mut self, through: f64, links: bool) {
        for t in 0..self.tris.len() as u32 {
            if self.gone[t as usize] {
                continue;
            }
            let [a, b, c] = self.across(t)[..] else { continue };
            let (ha, hb, hc) = (self.heading(t, a), self.heading(t, b), self.heading(t, c));
            let pairs = [(ha.dot(hb), a, b), (ha.dot(hc), a, c), (hb.dot(hc), b, c)];
            let short: Vec<Key> = if links {
                [a, b, c].into_iter().filter(|&side| self.link(t, side)).collect()
            } else {
                Vec::new()
            };
            // The straightest of some of the pairs. Of two as straight as
            // each other, an M's two diagonals into the foot of its
            // middle point, or a K's two arms into what joins them to
            // its stem: the one whose other stroke lies clockwise of
            // the stroke they share, seen from the meeting, which is
            // the same however the shape is turned (and not whichever
            // the triangles came to first).
            let heading = |side: Key| {
                if side == a {
                    ha
                } else if side == b {
                    hb
                } else {
                    hc
                }
            };
            let straightest_of = |among: Vec<(f64, Key, Key)>| -> (f64, Key, Key) {
                let least = *among.iter().min_by(|x, y| x.0.total_cmp(&y.0)).unwrap();
                let tied: Vec<&(f64, Key, Key)> = among.iter().filter(|pair| pair.0 <= least.0 + TIED).collect();
                match tied[..] {
                    [one, other] if links => {
                        let shared = if one.1 == other.1 || one.1 == other.2 {
                            one.1
                        } else {
                            one.2
                        };
                        let rest = |pair: &(f64, Key, Key)| if pair.1 == shared { pair.2 } else { pair.1 };
                        let turn = |pair: &(f64, Key, Key)| heading(shared).cross(heading(rest(pair)));
                        if turn(one) >= turn(other) { *one } else { *other }
                    }
                    _ => least,
                }
            };
            let least = pairs.iter().map(|pair| pair.0).fold(f64::INFINITY, f64::min);
            // (Where two of them are one stroke by any reading, a
            // stem past the bar that butts it, they are.)
            let straightest = if least >= THROUGH && short.len() == 1 {
                straightest_of(
                    (pairs.iter().copied())
                        .filter(|pair| pair.1 == short[0] || pair.2 == short[0])
                        .collect(),
                )
            } else {
                straightest_of(pairs.to_vec())
            };
            if straightest.0 < through {
                self.through.insert(t, (straightest.1, straightest.2));
            }
        }
    }

    /// Every stroke of the shape, as a column.
    fn columns(&self, found: &mut Columns) {
        let mut seen: std::collections::HashSet<Key> = std::collections::HashSet::new();
        // From each end, from each place a stroke butts against others,
        // and then whatever's left: strokes that go round in a ring.
        for pass in 0..3 {
            for t in 0..self.tris.len() as u32 {
                if self.gone[t as usize] {
                    continue;
                }
                let ways = self.across(t);
                let starts: Vec<Key> = match (pass, ways.len()) {
                    (0, 1) => ways,
                    (1, 3) => match self.through.get(&t) {
                        Some(&(a, b)) => ways.into_iter().filter(|&w| w != a && w != b).collect(),
                        None => ways,
                    },
                    (2, 2) => ways,
                    _ => continue,
                };
                for start in starts {
                    if seen.contains(&start) {
                        continue;
                    }
                    if let Some((rails, widest)) = self.trace(t, start, &mut seen) {
                        found.widest = found.widest.max(widest);
                        found.rails.push(rails);
                    }
                }
            }
        }
    }

    /// The outline from `from` to `to`, for a side of a triangle that
    /// isn't across the shape: round a stub, or the one step.
    fn along(&self, from: u32, to: u32) -> Vec<Point> {
        match self.side(from, to) {
            Side::Stub => self.round(from, to),
            _ => vec![self.points[to as usize]],
        }
    }

    /// The stroke leaving triangle `from` by `start`, followed to its end.
    fn trace(&self, from: u32, start: Key, seen: &mut std::collections::HashSet<Key>) -> Option<(Rails, f64)> {
        let mut stroke = Stroke::default();
        let (mut a, mut b) = start;
        // Before its first side across: an end's cap, or its run on into
        // the strokes it butts against.
        // (A stroke that goes round in a ring has neither: it's picked up
        // anywhere along it.)
        // (They're put on once it's been followed.)
        let lead = (self.across(from).len() != 2).then(|| self.end(from, a, b));
        stroke.go(&[self.points[a as usize]], &[self.points[b as usize]]);
        stroke.face(self.points[a as usize], self.points[b as usize], true);
        let mut entry = start;
        let mut cur = self.over(start, from);
        let mut closed = false;
        let mut steps = 0;
        let tail = loop {
            seen.insert(entry);
            steps += 1;
            if cur == NONE || self.gone[cur as usize] || steps > self.tris.len() + 1 {
                break None;
            }
            let ways = self.across(cur);
            let exit = match ways.len() {
                2 => {
                    if ways[0] == entry {
                        ways[1]
                    } else {
                        ways[0]
                    }
                }
                3 => match self.through.get(&cur) {
                    Some(&(x, y)) if x == entry => y,
                    Some(&(x, y)) if y == entry => x,
                    _ => break Some(self.end(cur, a, b)),
                },
                _ => break Some(self.end(cur, a, b)),
            };
            // The side it leaves by shares one corner with the side it
            // came in by: the other corner moves on, along the outline.
            let w = self.apex(cur, entry);
            if exit == key(a, w) {
                stroke.go(&[], &self.along(b, w));
                b = w;
            } else {
                stroke.go(&self.along(a, w), &[]);
                a = w;
            }
            stroke.face(self.points[a as usize], self.points[b as usize], false);
            if exit == start {
                closed = true;
                break None;
            }
            entry = exit;
            cur = self.over(exit, cur);
        };
        if let Some(last) = stroke.facing.last_mut() {
            last.keep = true;
        }
        if !closed {
            // (Its far end put on first: where that's its run on into
            // the strokes it butts against, the first step of each of
            // its sides is that run and no outline, which the end it
            // was followed from mustn't take for a corner of its own.)
            let run_on = self.divided && tail.as_ref().is_some_and(|end| end.round.is_none());
            stroke.finish(tail, false);
            stroke.reverse();
            stroke.finish(lead, run_on);
            stroke.reverse();
        }
        stroke.rails(closed)
    }

    /// What's past a stroke's last side across (`a` to `b`), in the
    /// triangle `t` it ends in: pairs of facing points, outward; and,
    /// of a stroke that ends there, the outline round its end, from the
    /// one to the other.
    fn end(&self, t: u32, a: u32, b: u32) -> End {
        let (pa, pb) = (self.points[a as usize], self.points[b as usize]);
        let w = self.apex(t, key(a, b));
        let pw = self.points[w as usize];
        if self.across(t).len() >= 2 {
            // Butting against other strokes: a little way in.
            let high = crate::geom::distance_to_segment(pw, pa, pb).0;
            let share = if self.through.contains_key(&t) {
                (BUTT / high.max(1e-9)).min(0.9)
            } else {
                MEET
            };
            return End {
                cap: vec![(pa.lerp(pw, share), pb.lerp(pw, share))],
                round: None,
            };
        }
        // An end: stitches across it, parallel to its last side, out to
        // its tip (square, round or pointed as the outline is).
        let mut side_a = vec![pa];
        side_a.extend(self.along(a, w));
        let mut side_b = vec![pb];
        side_b.extend(self.along(b, w));
        let out = {
            let n = (pb - pa).normalized().perp();
            if (pw - pa).dot(n) < 0.0 { Point::ZERO - n } else { n }
        };
        let high = |p: Point| (p - pa).dot(out);
        let tip = side_a.iter().chain(&side_b).map(|&p| high(p)).fold(0.0, f64::max);
        // The first place along a side that's `d` out.
        let reach = |side: &[Point], d: f64| -> Option<Point> {
            side.windows(2).find_map(|s| {
                let (h0, h1) = (high(s[0]), high(s[1]));
                (h0 < d && h1 >= d).then(|| s[0].lerp(s[1], (d - h0) / (h1 - h0)))
            })
        };
        let mut cap = Vec::new();
        let mut d = CAP_STEP;
        loop {
            let last = d >= tip - 0.1;
            let at = if last { tip - 0.1 } else { d };
            let (Some(x), Some(y)) = (reach(&side_a, at), reach(&side_b, at)) else {
                break;
            };
            if at <= 0.05 || x.distance(y) < NARROWEST {
                break;
            }
            cap.push((x, y));
            if last {
                break;
            }
            d += CAP_STEP;
        }
        side_a.extend(side_b.iter().rev().skip(1));
        End {
            cap,
            round: Some(side_a),
        }
    }
}

/// What's past the last side across a stroke.
struct End {
    /// Places its sides face each other, outward.
    cap: Vec<(Point, Point)>,
    /// The outline round the end, from its first side's last point to
    /// its second's. None, where it butts against other strokes.
    round: Option<Vec<Point>>,
}

/// The end of a stroke that's cut off straight, as its two sides are
/// then to end: each at its own corner of the cut, so the last stitch
/// lies along the cut's edge. `a` and `b`: its sides as followed,
/// toward the end; `round`: the outline round the end from the one to
/// the other; `wide`: how wide the stroke is thereabouts.
///
/// However a stroke comes into such an end, it's seldom followed
/// squarely into it: a stroke that bends on its way there is followed
/// into one corner, its other side turning the other corner and running
/// along the edge to meet it. So the corners are looked for on the
/// outline, a little way back along both sides too: two it turns
/// inward at, one after the other, with a straight edge between them
/// that's about as long as the stroke is wide. None, of an end that's
/// round or pointed.
///
/// `run_on`: the sides begin with the stroke's run on into the strokes
/// it butts against at its other end, one step of each, which is no
/// outline: the turn from that step into the side is no corner. (A bar
/// not twice as long as it's wide, an E's in a rounded face, has its
/// whole side within reach of its end, and that turn, a hair over the
/// least a corner turns, made the side the bar's end: longer than its
/// real end, it was taken for it, and the bar sewn as a fan from where
/// it meets its stem. Read so for a satin divided at its corners
/// alone: every other satin is as it was.)
fn blunt(a: &[Point], b: &[Point], round: &[Point], wide: f64, run_on: bool) -> Option<(Vec<Point>, Vec<Point>)> {
    let (&end_a, &end_b) = (a.last()?, b.last()?);
    // All the outline: up the first side, round, and back down the second.
    let mut all: Vec<Point> = a.to_vec();
    let from = all.len() - 1;
    all.extend(
        round
            .iter()
            .copied()
            .filter(|p| p.distance(end_a) > 1e-9 && p.distance(end_b) > 1e-9),
    );
    let to = all.len();
    all.extend(b.iter().rev());
    if from == 0 || to >= all.len() {
        return None;
    }
    let along = Measured::new(&all);
    let near = (along.along(from) - wide * BLUNT_BACK)..=(along.along(to) + wide * BLUNT_BACK);
    // Which way the outline turns toward the inside of the stroke.
    let turn = |i: usize| (all[i] - all[i - 1]).cross(all[i + 1] - all[i]);
    let inward = (all[from] - all[from - 1]).cross(end_b - end_a).signum();
    let corners: Vec<usize> = (polyline::corners(&all, BLUNT_TURN).into_iter())
        .filter(|&i| near.contains(&along.along(i)))
        .filter(|&i| !run_on || (i > 1 && i + 2 < all.len()))
        .collect();
    let mut best: Option<(f64, usize, usize)> = None;
    for pair in corners.windows(2) {
        let (i, j) = (pair[0], pair[1]);
        if turn(i).signum() != inward || turn(j).signum() != inward {
            continue;
        }
        let edge = all[i].distance(all[j]);
        if along.along(j) - along.along(i) > edge * 1.02 + 1e-3 {
            continue;
        }
        // How wide the stroke is there: from each corner straight over
        // to the other side.
        let over =
            |corner: Point, side: &[Point]| polyline::nearest(side, corner).map_or(f64::INFINITY, |n| n.distance);
        let across = over(all[i], &all[j..]).min(over(all[j], &all[..=i]));
        if edge >= wide * BLUNT.0 && edge <= across * BLUNT.1 && best.is_none_or(|(longest, ..)| edge > longest) {
            best = Some((edge, i, j));
        }
    }
    let (_, i, j) = best?;
    Some((all[..=i].to_vec(), all[j..].iter().rev().copied().collect()))
}

/// A place where the two sides of a stroke face each other.
struct Facing {
    /// How far along each side.
    a: f64,
    b: f64,
    wide: f64,
    /// Not to be thinned out: an end's, or the first and last.
    keep: bool,
}

/// A stroke as it's followed: its two sides so far.
#[derive(Default)]
struct Stroke {
    a: Vec<Point>,
    b: Vec<Point>,
    long_a: f64,
    long_b: f64,
    facing: Vec<Facing>,
}

impl Stroke {
    /// Each side goes on through these points.
    fn go(&mut self, a: &[Point], b: &[Point]) {
        for (side, long, more) in [(&mut self.a, &mut self.long_a, a), (&mut self.b, &mut self.long_b, b)] {
            for &p in more {
                match side.last() {
                    Some(&last) if last.distance(p) < 1e-9 => {}
                    Some(&last) => {
                        *long += last.distance(p);
                        side.push(p);
                    }
                    None => side.push(p),
                }
            }
        }
    }

    /// The sides face each other here (at `pa` and `pb`, which they've
    /// just reached, or as a lead not yet reached: then they go there).
    fn face(&mut self, pa: Point, pb: Point, keep: bool) {
        self.go(&[pa], &[pb]);
        self.facing.push(Facing {
            a: self.long_a,
            b: self.long_b,
            wide: pa.distance(pb),
            keep,
        });
    }

    /// The stroke's end put on: cut off straight, where it is (see
    /// [`blunt`]), or with the stitches across it that were found.
    fn finish(&mut self, end: Option<End>, run_on: bool) {
        let Some(end) = end else { return };
        // How wide it is coming into its end: as wide as its sides face
        // each other at their furthest apart, back as far as twice that.
        // (Followed into a corner, it's nothing wide at its very end.)
        let mut wide: f64 = 0.0;
        for f in self.facing.iter().rev() {
            if (self.long_a - f.a).min(self.long_b - f.b) > wide * 2.0 + 1.0 {
                break;
            }
            wide = wide.max(f.wide);
        }
        if let Some((a, b)) = end
            .round
            .as_deref()
            .and_then(|round| blunt(&self.a, &self.b, round, wide, run_on))
        {
            (self.long_a, self.long_b) = (polyline::length(&a), polyline::length(&b));
            (self.a, self.b) = (a, b);
            let (long_a, long_b) = (self.long_a, self.long_b);
            // (Within its width of the end, what was found facing each
            // other faces into a corner: from further back to the cut,
            // the stitches turn evenly.)
            self.facing.retain(|f| f.a < long_a - wide && f.b < long_b - wide);
            if let (Some(&pa), Some(&pb)) = (self.a.last(), self.b.last()) {
                self.facing.push(Facing {
                    a: long_a,
                    b: long_b,
                    wide: pa.distance(pb),
                    keep: true,
                });
            }
            return;
        }
        for (pa, pb) in end.cap {
            self.face(pa, pb, true);
        }
    }

    /// The stroke the other way round: from its end to its start.
    fn reverse(&mut self) {
        self.a.reverse();
        self.b.reverse();
        self.facing.reverse();
        for f in &mut self.facing {
            (f.a, f.b) = (self.long_a - f.a, self.long_b - f.b);
        }
    }

    fn rails(mut self, closed: bool) -> Option<(Rails, f64)> {
        if self.a.len() < 2 || self.b.len() < 2 || (self.long_a + self.long_b) / 2.0 < 0.5 {
            return None;
        }
        if closed {
            // (Each side back at its start, said twice: a loop's way.)
            let (a0, b0) = (self.a[0], self.b[0]);
            self.a.pop();
            self.b.pop();
            self.a.push(a0);
            self.b.push(b0);
        }
        let widest = self.facing.iter().map(|f| f.wide).fold(0.0, f64::max);
        // The places it's narrowest across are the ones that face each
        // other squarely: those, and not too many of them.
        let mut sync: Vec<(f64, f64)> = Vec::new();
        let mut last = f64::NEG_INFINITY;
        for (k, f) in self.facing.iter().enumerate() {
            let along = (f.a + f.b) / 2.0;
            let narrow = |j: usize| self.facing.get(j).is_none_or(|o| f.wide <= o.wide);
            let squarely = (k == 0 || narrow(k - 1)) && narrow(k + 1) && along - last >= FACING_APART;
            if f.keep || squarely {
                if sync.last().is_some_and(|&(a, b)| f.a < a || f.b < b) {
                    continue;
                }
                sync.push((f.a, f.b));
                last = along;
            }
        }
        let rails = Rails {
            a: self.a,
            b: self.b,
            closed,
            sync,
            straight: Vec::new(),
        };
        Some((rails, widest))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{FillRule, Path, Rect, pt};

    fn shape(rings: &[Vec<Point>]) -> Area {
        Area::from_rings(rings, FillRule::NonZero)
    }

    /// How much of `area` the columns cover, and how much they cover that
    /// isn't `area`'s, as shares of its size.
    fn cover(area: &Area, found: &Columns) -> (f64, f64) {
        let mut all = Area::empty();
        for r in &found.rails {
            all = all.union(&Area::from_rings(&r.outline(), FillRule::EvenOdd));
        }
        (
            area.intersection(&all).area() / area.area(),
            all.difference(area).area() / area.area(),
        )
    }

    #[test]
    fn a_bar_is_one_column_with_square_ends() {
        let bar = Area::rect(Rect::new(pt(0.0, 0.0), pt(30.0, 4.0)));
        let found = columns(&bar);
        assert_eq!(found.rails.len(), 1);
        assert!((found.widest - 4.0).abs() < 0.05, "{}", found.widest);
        let r = &found.rails[0];
        assert!(!r.closed);
        assert!((r.mean_width() - 4.0).abs() < 0.1, "{}", r.mean_width());
        assert!((r.length() - 30.0).abs() < 0.5, "{}", r.length());
        // One side along the top and the other along the bottom, end to end.
        let (top, bottom) = if r.a[0].y < 2.0 { (&r.a, &r.b) } else { (&r.b, &r.a) };
        assert!(top.iter().all(|p| p.y.abs() < 0.01) && bottom.iter().all(|p| (p.y - 4.0).abs() < 0.01));
        let (covered, spilt) = cover(&bar, &found);
        assert!(covered > 0.985 && spilt < 0.001, "{covered} {spilt}");
        // Places that face each other do so straight across.
        assert!(r.sync.len() > 10);
        assert!(r.sync.iter().all(|&(a, b)| (a - b).abs() < 0.4), "{:?}", r.sync);
    }

    #[test]
    fn a_stroke_that_bends_into_a_blunt_end_still_ends_square() {
        // Half a ring, 16 wide, cut off level at its feet; and a band 14
        // wide that bows a little.
        let arch = Path::from_svg("M -30 0 C -25 -50 25 -50 30 0 L 14 0 C 10 -28 -10 -28 -14 0 Z").unwrap();
        let bow = Path::from_svg("M 0 20 C 26 5 56 5 76 20 L 76 34 C 56 20 26 20 0 34 Z").unwrap();
        for (path, corners) in [
            (arch, [pt(-30.0, 0.0), pt(-14.0, 0.0), pt(14.0, 0.0), pt(30.0, 0.0)]),
            (bow, [pt(0.0, 20.0), pt(0.0, 34.0), pt(76.0, 20.0), pt(76.0, 34.0)]),
        ] {
            let area = Area::from_path(&path, FillRule::NonZero, 0.02);
            let found = columns(&area);
            assert_eq!(found.rails.len(), 1);
            let r = &found.rails[0];
            // Each side ends at a corner of the cut, and not both at one.
            let ends = [r.a[0], r.b[0], r.a[r.a.len() - 1], r.b[r.b.len() - 1]];
            for corner in corners {
                assert!(
                    ends.iter().any(|end| end.distance(corner) < 0.05),
                    "{corner:?}: {ends:?}"
                );
            }
            let (covered, spilt) = cover(&area, &found);
            assert!(covered > 0.995 && spilt < 0.005, "{covered} {spilt}");
            // And the places that face each other go on along both.
            assert!(
                r.sync
                    .windows(2)
                    .all(|pair| pair[1].0 >= pair[0].0 && pair[1].1 >= pair[0].1)
            );
        }
    }

    #[test]
    fn a_ring_is_a_column_that_comes_back_to_its_start() {
        let ring = Area::from_path(&Path::circle(pt(0.0, 0.0), 10.0), FillRule::NonZero, 0.03).difference(
            &Area::from_path(&Path::circle(pt(0.0, 0.0), 7.0), FillRule::NonZero, 0.03),
        );
        let found = columns(&ring);
        assert_eq!(found.rails.len(), 1);
        let r = &found.rails[0];
        assert!(r.closed);
        assert_eq!((r.a.first(), r.b.first()), (r.a.last(), r.b.last()));
        assert!((r.mean_width() - 3.0).abs() < 0.1, "{}", r.mean_width());
        let (covered, spilt) = cover(&ring, &found);
        assert!(covered > 0.99 && spilt < 0.01, "{covered} {spilt}");
    }

    #[test]
    fn a_bend_is_one_column_round_the_corner_and_a_round_end_is_followed() {
        // An L, 3 mm wide.
        let bend = shape(&[vec![
            pt(0.0, 0.0),
            pt(3.0, 0.0),
            pt(3.0, 17.0),
            pt(20.0, 17.0),
            pt(20.0, 20.0),
            pt(0.0, 20.0),
        ]]);
        let found = columns(&bend);
        assert_eq!(found.rails.len(), 1, "one stroke, not two with a stub in the corner");
        let (covered, spilt) = cover(&bend, &found);
        assert!(covered > 0.98 && spilt < 0.002, "{covered} {spilt}");
        // A pill: its round ends are sewn out to where they're too narrow.
        let pill = Area::stroke(&[(vec![pt(0.0, 0.0), pt(20.0, 0.0)], false)], 4.0);
        let found = columns(&pill);
        assert_eq!(found.rails.len(), 1);
        let (covered, spilt) = cover(&pill, &found);
        assert!(covered > 0.97 && spilt < 0.002, "{covered} {spilt}");
        let far = found.rails[0]
            .a
            .iter()
            .chain(&found.rails[0].b)
            .map(|p| p.x)
            .fold(f64::MIN, f64::max);
        assert!(far > 21.5, "{far}");
    }

    #[test]
    fn where_strokes_meet_the_straight_one_goes_through_and_the_other_butts() {
        // A T: a bar across the top, a stem down from its middle.
        let t = shape(&[vec![
            pt(0.0, 0.0),
            pt(24.0, 0.0),
            pt(24.0, 3.0),
            pt(13.5, 3.0),
            pt(13.5, 25.0),
            pt(10.5, 25.0),
            pt(10.5, 3.0),
            pt(0.0, 3.0),
        ]]);
        let found = columns(&t);
        assert_eq!(found.rails.len(), 2);
        let lowest = |r: &Rails| r.a.iter().chain(&r.b).map(|p| p.y).fold(f64::MIN, f64::max);
        let (bar, stem) = if lowest(&found.rails[0]) < lowest(&found.rails[1]) {
            (&found.rails[0], &found.rails[1])
        } else {
            (&found.rails[1], &found.rails[0])
        };
        assert!(
            (bar.length() - 24.0).abs() < 0.6,
            "the bar whole, through the meeting: {}",
            bar.length()
        );
        // The stem runs on a little into the bar.
        let top = stem.a.iter().chain(&stem.b).map(|p| p.y).fold(f64::MAX, f64::min);
        assert!((2.2..2.9).contains(&top), "{top}");
        let (covered, spilt) = cover(&t, &found);
        assert!(covered > 0.98 && spilt < 0.002, "{covered} {spilt}");
        // A Y: three strokes, none straight through, each a column.
        let arm = |turn: f64| (vec![Point::ZERO, Point::from_angle(turn) * 15.0], false);
        let third = std::f64::consts::TAU / 3.0;
        let y = Area::stroke(&[arm(0.3), arm(0.3 + third), arm(0.3 + 2.0 * third)], 3.0);
        let found = columns(&y);
        assert_eq!(found.rails.len(), 3);
        let (covered, spilt) = cover(&y, &found);
        assert!(covered > 0.97 && spilt < 0.002, "{covered} {spilt}");
    }

    #[test]
    fn where_columns_meet_is_a_join_and_columns_are_found_between_joins_moved_by_hand() {
        // The T: where the stem meets the bar, one join, across the
        // stem's top from one inner corner to the other.
        let t = shape(&[vec![
            pt(0.0, 0.0),
            pt(24.0, 0.0),
            pt(24.0, 3.0),
            pt(13.5, 3.0),
            pt(13.5, 25.0),
            pt(10.5, 25.0),
            pt(10.5, 3.0),
            pt(0.0, 3.0),
        ]]);
        let found = joins(&t);
        assert_eq!(found.len(), 1, "{found:?}");
        let (a, b) = found[0];
        let corners = [pt(10.5, 3.0), pt(13.5, 3.0)];
        assert!(
            corners.iter().all(|c| a.distance(*c) < 0.4 || b.distance(*c) < 0.4),
            "{found:?}"
        );
        // Divided where it's suggested, it's sewn about as it is found:
        // two columns, the bar whole and the stem, covering the T.
        let same = columns_joined(&t, &found);
        assert_eq!(same.rails.len(), 2);
        let (covered, spilt) = cover(&t, &same);
        assert!(covered > 0.98 && spilt < 0.002, "{covered} {spilt}");
        // None: as it's found.
        assert_eq!(columns_joined(&t, &[]).rails.len(), columns(&t).rails.len());

        // Moved down the stem, 4 mm: the part over it is a T of its
        // own, with a short stem, found as the T is; the stem's column
        // starts lower, at the join, and runs on over it a little.
        let low = [(pt(10.5, 7.0), pt(13.5, 7.0))];
        let moved = columns_joined(&t, &low);
        assert_eq!(moved.rails.len(), 3, "{:?}", moved.rails.len());
        let highest = |r: &Rails| r.a.iter().chain(&r.b).map(|p| p.y).fold(f64::MAX, f64::min);
        let stem = (moved.rails.iter())
            .max_by(|one, other| highest(one).total_cmp(&highest(other)))
            .unwrap();
        let top = highest(stem);
        assert!((6.4..7.0).contains(&top), "the stem from the join: {top}");
        let (covered, spilt) = cover(&t, &moved);
        assert!(covered > 0.98 && spilt < 0.002, "{covered} {spilt}");

        // Slanted, its left end moved 2 mm down the stem's side: the
        // stem's top is cut on the slant.
        let slant = [(pt(10.5, 5.0), pt(13.5, 3.0))];
        let slanted = columns_joined(&t, &slant);
        let (covered, spilt) = cover(&t, &slanted);
        assert!(covered > 0.98 && spilt < 0.002, "{covered} {spilt}");
        assert_ne!(
            slanted.rails.iter().map(|r| r.a.len() + r.b.len()).sum::<usize>(),
            same.rails.iter().map(|r| r.a.len() + r.b.len()).sum::<usize>()
        );

        // A join's ends are put on the outline: those a little off it,
        // inside or out, are taken to the nearest point of it.
        assert!(onto_outline(&t, pt(5.0, 3.4)).distance(pt(5.0, 3.0)) < 1e-6);
        assert!(onto_outline(&t, pt(11.0, 3.4)).distance(pt(10.5, 3.4)) < 1e-6);
        assert!(onto_outline(&t, pt(5.0, -0.5)).distance(pt(5.0, 0.0)) < 1e-6);
        let off = [(pt(10.7, 3.2), pt(13.2, 2.9))];
        assert_eq!(columns_joined(&t, &off).rails.len(), 2);

        // A bar has no join: nothing meets.
        assert!(joins(&Area::rect(Rect::new(pt(0.0, 0.0), pt(30.0, 4.0)))).is_empty());
        // An H: two, where the crossbar meets each upright.
        let h = shape(&[vec![
            pt(0.0, 0.0),
            pt(3.0, 0.0),
            pt(3.0, 10.0),
            pt(12.0, 10.0),
            pt(12.0, 0.0),
            pt(15.0, 0.0),
            pt(15.0, 24.0),
            pt(12.0, 24.0),
            pt(12.0, 13.0),
            pt(3.0, 13.0),
            pt(3.0, 24.0),
            pt(0.0, 24.0),
        ]]);
        assert_eq!(joins(&h).len(), 2, "{:?}", joins(&h));
    }

    #[test]
    fn the_joins_between_those_set_by_hand_are_found_and_one_put_in_goes_across_where_its_put() {
        let t = shape(&[vec![
            pt(0.0, 0.0),
            pt(24.0, 0.0),
            pt(24.0, 3.0),
            pt(13.5, 3.0),
            pt(13.5, 25.0),
            pt(10.5, 25.0),
            pt(10.5, 3.0),
            pt(0.0, 3.0),
        ]]);
        let middle = |(a, b): (Point, Point)| a.lerp(b, 0.5);
        // None set: those found in the whole of it.
        assert_eq!(joins_beside(&t, &[]), joins(&t));
        // One set lower down the stem: the part over it is a T with a
        // short stem, and where that meets the bar is found in it.
        let low = [(pt(10.5, 7.0), pt(13.5, 7.0))];
        let beside = joins_beside(&t, &low);
        assert_eq!(beside.len(), 1, "{beside:?}");
        assert!(middle(beside[0]).distance(pt(12.0, 3.0)) < 0.6, "{beside:?}");
        // Set where it's found: it isn't found again.
        assert!(
            joins_beside(&t, &joins(&t)).is_empty(),
            "{:?}",
            joins_beside(&t, &joins(&t))
        );

        // Put in down the stem, it goes straight across it; in the bar,
        // from its top to its foot; outside the shape, nowhere.
        let (a, b) = across(&t, pt(12.0, 15.0)).unwrap();
        let ends = [pt(10.5, 15.0), pt(13.5, 15.0)];
        assert!(
            ends.iter().all(|e| a.distance(*e) < 0.05 || b.distance(*e) < 0.05),
            "{a:?} {b:?}"
        );
        let (a, b) = across(&t, pt(5.0, 1.0)).unwrap();
        let ends = [pt(5.0, 0.0), pt(5.0, 3.0)];
        assert!(
            ends.iter().all(|e| a.distance(*e) < 0.05 || b.distance(*e) < 0.05),
            "{a:?} {b:?}"
        );
        assert_eq!(across(&t, pt(20.0, 20.0)), None);

        // A join that isn't across it (another line of lettering's)
        // cuts nothing.
        let elsewhere = [(pt(10.5, 40.0), pt(13.5, 40.0))];
        assert_eq!(columns_joined(&t, &elsewhere).rails.len(), columns(&t).rails.len());
        assert_eq!(joins_beside(&t, &elsewhere), joins(&t));
    }

    #[test]
    fn letters_come_apart_into_their_strokes() {
        use crate::model::Lettering;
        let fonts = crate::text::testing::fonts();
        for (word, strokes) in [("I", 1..=3), ("O", 1..=1), ("L", 1..=3), ("H", 3..=7)] {
            let outline = crate::text::outline(&Lettering::new(word, "Graduate", 20.0), &fonts).unwrap();
            let area = Area::from_path(&outline, FillRule::NonZero, 0.03);
            let found = columns(&area);
            assert!(
                strokes.contains(&found.rails.len()),
                "{word}: {} columns",
                found.rails.len()
            );
            let (covered, spilt) = cover(&area, &found);
            assert!(covered > 0.95 && spilt < 0.01, "{word}: {covered} {spilt}");
            assert!(found.widest < 5.0, "{word}: {}", found.widest);
        }
    }

    #[test]
    fn nothing_and_next_to_nothing_have_no_columns() {
        assert!(columns(&Area::empty()).rails.is_empty());
        assert!(
            columns(&Area::rect(Rect::new(pt(0.0, 0.0), pt(0.2, 0.2))))
                .rails
                .is_empty()
        );
    }
}
