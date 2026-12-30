//! Keeping the thread carried between the parts of a fill out of sight.
//!
//! A shape with a hole in it, or one its outline parts (a waist, a U,
//! a letter), is filled in several parts, each a run of rows sewn back
//! and forth. Thread carried from one part to the next is out of sight
//! under rows still to come, and in plain sight on rows sewn already:
//! nothing is sewn over those again. Sewn in the usual order (whichever
//! part begins nearest, reached by the shortest way), a part is often
//! left that can only be reached across the others.
//!
//! So where the usual order would leave carried thread in sight, the
//! parts are put in an order, and each begun from the end, that takes
//! the thread from every one of them to the next under rows still to
//! come: round the far side of a hole, or down the very part it's about
//! to sew, where the short way lies over rows sewn already. It's still
//! the part that begins nearest that comes next, each time, but of
//! those that leave the fewest cuts to come; and where no order has a
//! way out of sight to a part, the thread is cut before it: but never
//! so as to cut off a part too small to hold as a length of thread of
//! its own, and where every order found would, the usual one is kept.
//! Where the usual order leaves nothing in sight, nothing here changes
//! it: what was sewn with its thread hidden is sewn as it was.
//!
//! Three things do it. [`Rows`] is the object's stitches found by
//! where they are, which says what a stretch of thread would lie on
//! and under, and which pieces are beside which. [`Search`] puts the
//! parts in an order: it tells how many cuts are still to come from
//! what's beside what alone ([`Search::cuts_yet`]), goes on with the
//! nearest part that comes to no more than that, and looks for the way
//! to it ([`Search::way`]) from square to square of the rows still to
//! come. [`tour`] is what the planner asks.
//!
//! A tartan's stripes are sewn as they were: its threads are several,
//! thread carried under another thread's stripes shows through them
//! where they're a line or two wide, and its own are too few to go
//! under without many more cuts.

use super::travel::{MAX_TRAVEL, TRAVEL_LENGTH};
use super::{Cloth, HOP, IN_SIGHT, UNDER, nearest, shows, top_of};
use crate::geom::{Point, Rect, distance_to_segment, polyline};
use crate::model::{Object, Stitch};
use crate::stitch::{Ends, Group, Piece, running};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

/// How big the squares are that an object's stitches are found by, mm.
const SQUARE: f64 = 1.0;
/// The most squares an object's stitches are found by: over a larger
/// object they're bigger.
const MOST_SQUARES: f64 = 250_000.0;
/// How far apart the places are that carried thread is looked at, mm.
const LOOK: f64 = 0.25;
/// And how far apart, while a way is being looked for, mm.
const GLANCE: f64 = 0.5;
/// How many stitches of each piece the distance between rows is
/// measured at, about, and how near a stitch's line is on its own row,
/// mm.
const MEASURED: usize = 8;
const OWN_ROW: f64 = 0.05;
/// How near a place the row beside the one over it is, of rows that
/// hide a thread there, mm: no further than the rows of a fill are from
/// each other, and a little.
const WIDE: f64 = 0.75;
/// How near the stitches of two pieces come where the one is beside the
/// other, mm: of thread that goes from under the one to under the other
/// there, no more is in sight between them than may be of a whole way.
const BESIDE: f64 = IN_SIGHT + 2.0 * UNDER;
/// How near its end the last corner of a way is, that's cut if it can
/// be, mm.
const SHORT: f64 = 0.5;
/// What a millimetre of carried thread in sight costs a way, in
/// millimetres of going round: a hair in sight where a way leaves a
/// part isn't gone a long way round for.
const TOLL: f64 = 20.0;
/// What going through a square at the rim of the stitches costs a way,
/// mm: one square in from the edge of a shape or of a hole it's as
/// well hidden, and no thread of it comes out over the edge.
const RIM: f64 = 2.0;
/// How many squares off where a way begins, and ends, it may join the
/// rows it goes under.
const JOINS: usize = 2;
/// The furthest thread is carried under a fill's own rows from one of
/// its parts to the next, mm: several times as far as it's carried
/// anywhere else, where the other choice is a cut in the middle of one
/// fill.
const FURTHEST: f64 = 4.0 * MAX_TRAVEL;
/// How many squares a way is looked for through, at the most.
const WAY_SQUARES: usize = 20_000;
/// How many ways from one part to another are looked for, at the most,
/// for one group's parts: so many, and as many again for each of its
/// parts. Past that, a part with no way known to it is one the thread
/// is cut before.
const TRIES: usize = 20;
const TRIES_EACH: usize = 3;
/// How many of the parts still to sew are each tried as the one sewn
/// last, at the most, to tell how many cuts are still to come.
const LASTS: usize = 16;
/// How many times, at the most, the parts still to sew are weighed for
/// the one to sew next, while a better order is looked for than the
/// first that's gone through to its end: so many, and as many again
/// for each part.
const STEPS: usize = 20;
const STEPS_EACH: usize = 3;
/// A length of thread of fewer stitches than this, or shorter than
/// this, mm, may not hold: the thread isn't cut so as to leave one (the
/// checks' own figures for a run too short).
const HOLDS_STITCHES: usize = 4;
const HOLDS_LENGTH: f64 = 2.0;
/// A group of more parts than this isn't put in an order here: it's
/// sewn the nearest part next, as it was. The looking takes many times
/// as long with each part more (some 45 ms for 28 parts and over a
/// second for 60, a line of lettering, which is a few parts to a
/// letter), and a design is planned again at every change to it.
const MOST_PARTS: usize = 32;

/// The stitches that show of an object sewn in rows, found by where
/// they are: what carried thread would lie on, and under.
pub(super) struct Rows {
    origin: Point,
    square: f64,
    columns: usize,
    lines: usize,
    /// The stitches that come near each square: whose part each is
    /// (its place among all the object's pieces), and from where to
    /// where it goes.
    squares: Vec<Vec<(u32, Point, Point)>>,
    /// The place among all the object's pieces of each group's first.
    firsts: Vec<usize>,
    /// For each of the object's pieces, the others beside it, or over
    /// it: with a stitch no further than [`BESIDE`] from one of its
    /// own, and how far that is where they're nearest, mm. No other
    /// piece's rows are near enough to carry thread under on the way
    /// to it.
    beside: Vec<Vec<(u32, f64)>>,
    /// The shortest stitch the planner sews, mm: a needle point nearer
    /// than this to the last is left out.
    least: f64,
}

/// How many stitches a part comes to as the planner sews it, and how
/// long they are, mm: of its needle points, one nearer than `least` to
/// the last is left out.
fn size(points: &[Point], least: f64) -> (usize, f64) {
    let mut sewn = points.to_vec();
    polyline::dedupe(&mut sewn, least);
    (sewn.len().saturating_sub(1), polyline::length(&sewn))
}

/// The pieces of a group that are sewn: as the planner counts them.
fn sewable(group: &Group) -> impl Iterator<Item = &Piece> {
    group.pieces.iter().filter(|piece| piece.points.len() >= 2)
}

/// Whether a group's pieces are parts to put in an order: more than
/// one, each thread that shows, sewn from one end to the other.
fn parts(pieces: &[&Piece]) -> bool {
    pieces.len() > 1
        && (pieces.iter()).all(|piece| {
            shows(piece)
                && piece.underlay == 0
                && piece.column.is_none()
                && matches!(piece.ends, Ends::Reversible | Ends::Fixed)
        })
}

impl Rows {
    /// The rows of an object's `groups`. None, of what this isn't for:
    /// an object that isn't a fill, one told where to start
    /// or to end (which is sewn as it was), one with no group sewn in
    /// more than one part, and one whose rows are too far apart to
    /// hide thread under. `least`: the shortest stitch sewn, mm.
    pub(super) fn of(object: &Object, groups: &[Group], least: f64) -> Option<Rows> {
        let in_rows = match &object.stitch {
            // (A fill that fades to bare cloth hides nothing under its
            // open rows; and what's under a feathered one keeps to the
            // part every row covers for certain, which only its ground
            // knows.)
            Stitch::Fill(fill) => fill.fade == 0.0 && fill.feather == 0.0,
            _ => false,
        };
        if !in_rows || object.start.is_some() || object.end.is_some() {
            return None;
        }
        if !groups.iter().any(|group| parts(&sewable(group).collect::<Vec<_>>())) {
            return None;
        }
        let top = || {
            (groups.iter())
                .flat_map(sewable)
                .filter(|piece| shows(piece))
                .map(top_of)
        };
        let bounds = top().fold(Rect::EMPTY, |all, line| all.union(polyline::bounds(line)));
        if bounds.is_empty() || !bounds.min.is_finite() || !bounds.max.is_finite() {
            return None;
        }
        let bounds = bounds.inflated(UNDER + SQUARE);
        let square = SQUARE.max((bounds.width() * bounds.height() / MOST_SQUARES).sqrt());
        let mut rows = Rows {
            origin: bounds.min,
            square,
            columns: (bounds.width() / square).ceil().max(1.0) as usize,
            lines: (bounds.height() / square).ceil().max(1.0) as usize,
            squares: Vec::new(),
            firsts: Vec::with_capacity(groups.len()),
            beside: Vec::new(),
            least,
        };
        rows.squares = vec![Vec::new(); rows.columns * rows.lines];
        let mut k = 0;
        for group in groups {
            rows.firsts.push(k);
            for piece in sewable(group) {
                if shows(piece) {
                    for two in top_of(piece).windows(2) {
                        rows.lay(k as u32, two[0], two[1]);
                    }
                }
                k += 1;
            }
        }
        rows.beside = vec![Vec::new(); k];
        let mut here: Vec<u32> = Vec::new();
        for square in &rows.squares {
            let Some(&(one, ..)) = square.first() else { continue };
            if square.iter().all(|(part, ..)| *part == one) {
                continue;
            }
            here.clear();
            for (part, ..) in square {
                if !here.contains(part) {
                    here.push(*part);
                }
            }
            for (k, &a) in here.iter().enumerate() {
                for &b in &here[k + 1..] {
                    // (Nearer than thread shows between is as near as
                    // need be known.)
                    let known = (rows.beside[a as usize].iter()).position(|(piece, _)| *piece == b);
                    let so_far = known.map_or(f64::INFINITY, |known| rows.beside[a as usize][known].1);
                    if so_far <= 2.0 * UNDER + HAIR {
                        continue;
                    }
                    let mut least = so_far.min(BESIDE + 1e-9);
                    for &(_, from, to) in square.iter().filter(|stitch| stitch.0 == a) {
                        for &(_, other, end) in square.iter().filter(|stitch| stitch.0 == b) {
                            least = least.min(gap(from, to, other, end));
                        }
                    }
                    if least > BESIDE + HAIR || least >= so_far - HAIR {
                        continue;
                    }
                    for (one, other) in [(a, b), (b, a)] {
                        let beside = &mut rows.beside[one as usize];
                        match beside.iter_mut().find(|(piece, _)| *piece == other) {
                            Some(found) => found.1 = least,
                            None => beside.push((other, least)),
                        }
                    }
                }
            }
        }
        // Rows too far apart to hide thread under (there's cloth
        // between them that none is over): as they were.
        (rows.apart(groups) <= 2.0 * UNDER + HAIR).then_some(rows)
    }

    /// How far apart the object's rows are, about, mm: of stitches
    /// taken here and there in each of its pieces, how far it is from
    /// the middle of one to the nearest stitch that isn't on its own
    /// line, and of those figures the middle one.
    fn apart(&self, groups: &[Group]) -> f64 {
        let mut found: Vec<f64> = Vec::new();
        for piece in groups.iter().flat_map(sewable).filter(|piece| shows(piece)) {
            let top = top_of(piece);
            let every = (top.len() / MEASURED).max(1);
            for two in top.windows(2).step_by(every) {
                if two[0].distance(two[1]) >= HOP - HAIR {
                    found.push(self.beside_row(two[0], two[1]));
                }
            }
        }
        found.sort_by(f64::total_cmp);
        found.get(found.len() / 2).copied().unwrap_or(f64::INFINITY)
    }

    /// How far from the middle of the stitch from `a` to `b` the
    /// nearest stitch is that isn't on its line (its own row, gone on
    /// with): infinitely, where none is within two hops.
    fn beside_row(&self, a: Point, b: Point) -> f64 {
        let (middle, reach) = (a.midpoint(b), 2.0 * HOP);
        let off = |at: Point| ((at - a).cross(b - a) / a.distance(b)).abs();
        let mut least = f64::INFINITY;
        for line in self.line(middle.y - reach)..=self.line(middle.y + reach) {
            for column in self.column(middle.x - reach)..=self.column(middle.x + reach) {
                for &(_, from, to) in &self.squares[line * self.columns + column] {
                    if off(from) > OWN_ROW || off(to) > OWN_ROW {
                        least = least.min(distance_to_segment(middle, from, to).0);
                    }
                }
            }
        }
        if least <= reach { least } else { f64::INFINITY }
    }

    /// The parts with a stitch within `reach` of `at`, and how far off
    /// the nearest of each is, mm.
    fn near(&self, at: Point, reach: f64) -> Vec<(u32, f64)> {
        let mut parts: Vec<(u32, f64)> = Vec::new();
        for line in self.line(at.y - reach)..=self.line(at.y + reach) {
            for column in self.column(at.x - reach)..=self.column(at.x + reach) {
                for &(part, from, to) in &self.squares[line * self.columns + column] {
                    let off = distance_to_segment(at, from, to).0;
                    if off > reach + HAIR {
                        continue;
                    }
                    match parts.iter_mut().find(|(found, _)| *found == part) {
                        Some(found) => found.1 = found.1.min(off),
                        None => parts.push((part, off)),
                    }
                }
            }
        }
        parts
    }

    fn column(&self, x: f64) -> usize {
        (((x - self.origin.x) / self.square).floor().max(0.0) as usize).min(self.columns - 1)
    }

    fn line(&self, y: f64) -> usize {
        (((y - self.origin.y) / self.square).floor().max(0.0) as usize).min(self.lines - 1)
    }

    /// The middle of a square.
    fn middle(&self, square: usize) -> Point {
        self.origin
            + Point::new(
                ((square % self.columns) as f64 + 0.5) * self.square,
                ((square / self.columns) as f64 + 0.5) * self.square,
            )
    }

    /// The squares no more than `off` squares from the one `at` is in,
    /// either way.
    fn about(&self, at: Point, off: usize) -> impl Iterator<Item = usize> + '_ {
        let (line, column) = (self.line(at.y), self.column(at.x));
        let lines = line.saturating_sub(off)..=(line + off).min(self.lines - 1);
        let columns = column.saturating_sub(off)..=(column + off).min(self.columns - 1);
        lines.flat_map(move |line| columns.clone().map(move |column| line * self.columns + column))
    }

    /// A stitch of the `part`th piece, said to every square it comes
    /// near.
    fn lay(&mut self, part: u32, from: Point, to: Point) {
        let columns = self.column(from.x.min(to.x) - WIDE)..=self.column(from.x.max(to.x) + WIDE);
        let lines = self.line(from.y.min(to.y) - WIDE)..=self.line(from.y.max(to.y) + WIDE);
        // (A stitch askew comes near fewer squares than its box does.)
        let half = self.square * std::f64::consts::FRAC_1_SQRT_2 + WIDE;
        for line in lines {
            for column in columns.clone() {
                let square = line * self.columns + column;
                if distance_to_segment(self.middle(square), from, to).0 <= half {
                    self.squares[square].push((part, from, to));
                }
            }
        }
    }

    /// The parts whose rows are at `at`: on it, or over it. In order.
    fn at(&self, at: Point, parts: &mut Vec<u32>) {
        parts.clear();
        let near = &self.squares[self.line(at.y) * self.columns + self.column(at.x)];
        for &(part, from, to) in near {
            if !parts.contains(&part) && Rows::covers(near, at, part, from, to) {
                parts.push(part);
            }
        }
        parts.sort_unstable();
    }

    /// Whether the rows of a part that `coming` says is still to come
    /// are at `at`.
    fn under(&self, at: Point, coming: &dyn Fn(u32) -> bool) -> bool {
        let near = &self.squares[self.line(at.y) * self.columns + self.column(at.x)];
        (near.iter()).any(|&(part, from, to)| coming(part) && Rows::covers(near, at, part, from, to))
    }

    /// Whether a part's stitch from `from` to `to` is at `at`, with
    /// another row of the part's beside it there (of the stitches
    /// `near`): one line of stitches by itself hides no thread under
    /// it, and a thread along the last row of some is hidden no
    /// further out than between two.
    fn covers(near: &[(u32, Point, Point)], at: Point, part: u32, from: Point, to: Point) -> bool {
        if distance_to_segment(at, from, to).0 >= UNDER - HAIR {
            return false;
        }
        let length = from.distance(to);
        // (How far off the stitch's line a place is.)
        let off = |place: Point| match length > 1e-9 {
            true => ((place - from).cross(to - from) / length).abs(),
            false => place.distance(from),
        };
        (near.iter()).any(|&(other, a, b)| {
            other == part && (off(a) > OWN_ROW || off(b) > OWN_ROW) && distance_to_segment(at, a, b).0 < WIDE - HAIR
        })
    }

    /// What a stitch from `a` to `b` lies with: each stretch of it, mm,
    /// and the parts with stitches there (none: bare cloth).
    fn along(&self, a: Point, b: Point) -> Vec<(Vec<u32>, f64)> {
        let length = a.distance(b);
        let looks = (length / LOOK).ceil().max(1.0) as usize;
        let mut lies: Vec<(Vec<u32>, f64)> = Vec::new();
        let mut parts = Vec::new();
        for k in 0..looks {
            self.at(a.lerp(b, (k as f64 + 0.5) / looks as f64), &mut parts);
            match lies.last_mut() {
                Some((last, far)) if *last == parts => *far += length / looks as f64,
                _ => lies.push((parts.clone(), length / looks as f64)),
            }
        }
        lies
    }

    /// Whether a square is at the rim of the object's stitches: with
    /// none at one of its corners, or at its middle, where the cloth
    /// is open.
    fn rim(&self, square: usize) -> bool {
        let half = self.square / 2.0;
        let middle = self.middle(square);
        ([(-half, -half), (half, -half), (-half, half), (half, half), (0.0, 0.0)].iter())
            .any(|(x, y)| !self.under(middle + Point::new(*x, *y), &|_| true))
    }

    /// The parts with stitches near a square, and of each the place on
    /// them nearest its middle, with how far off that is.
    fn places(&self, square: usize) -> Vec<(u32, Point, f64)> {
        let middle = self.middle(square);
        let mut places: Vec<(u32, Point, f64)> = Vec::new();
        for &(part, from, to) in &self.squares[square] {
            let (off, along) = distance_to_segment(middle, from, to);
            let at = from.lerp(to, along);
            match places.iter_mut().find(|place| place.0 == part) {
                Some(place) if off < place.2 - NEARER => *place = (part, at, off),
                Some(_) => {}
                None => places.push((part, at, off)),
            }
        }
        places
    }
}

/// How far apart two stitches are where they're nearest, mm: from `a`
/// to `b`, and from `c` to `d`.
fn gap(a: Point, b: Point, c: Point, d: Point) -> f64 {
    let side = |from: Point, to: Point, at: Point| (to - from).cross(at - from);
    if side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0 {
        return 0.0;
    }
    (distance_to_segment(a, c, d).0)
        .min(distance_to_segment(b, c, d).0)
        .min(distance_to_segment(c, a, b).0)
        .min(distance_to_segment(d, a, b).0)
}

fn both(a: Point, b: Point) -> [u64; 4] {
    [a.x.to_bits(), a.y.to_bits(), b.x.to_bits(), b.y.to_bits()]
}

/// Some of a group's parts, or of an object's pieces: a bit for each.
type Set = Vec<u64>;

fn none_of(many: usize) -> Set {
    vec![0; many.div_ceil(64).max(1)]
}

fn is(set: &[u64], k: usize) -> bool {
    set[k / 64] >> (k % 64) & 1 == 1
}

fn put(set: &mut [u64], k: usize) {
    set[k / 64] |= 1 << (k % 64);
}

/// What carried thread would show of, as a group's parts are sewn.
struct Sight<'a> {
    rows: &'a Rows,
    /// The place among all the object's pieces of the group's first,
    /// and how many the group has: what's before them is sewn already,
    /// and what's after them is still to come.
    first: usize,
    count: usize,
    /// What each stretch asked about lies with (see [`Rows::along`]).
    lies: HashMap<[u64; 4], Vec<(Vec<u32>, f64)>>,
}

impl Sight<'_> {
    /// How much of a stitch from `a` to `b` would be in sight, mm, with
    /// those of the group's parts `sewn` that are: what lies on
    /// stitches sewn already, or on bare cloth, with no stitch still to
    /// come over it.
    fn seen(&mut self, a: Point, b: Point, sewn: &[u64]) -> f64 {
        let (rows, first, count) = (self.rows, self.first, self.count);
        let lies = self.lies.entry(both(a, b)).or_insert_with(|| rows.along(a, b));
        let done = |piece: &u32| {
            let piece = *piece as usize;
            piece < first || (piece < first + count && is(sewn, piece - first))
        };
        (lies.iter())
            .filter(|(parts, _)| parts.iter().all(done))
            .map(|(_, far)| far)
            .sum()
    }

    /// The same of a way, corner by corner.
    fn seen_along(&mut self, line: &[Point], sewn: &[u64]) -> f64 {
        line.windows(2).map(|two| self.seen(two[0], two[1], sewn)).sum()
    }

    /// How much of a way lies on stitches sewn already with none still
    /// to come over it, mm: a stitch that's sewn within [`UNDER`] of
    /// it, and none that isn't. What's asked of a way the usual order
    /// takes, to tell whether it may stay: less than [`Sight::seen`]
    /// asks of a way found here, which counts bare cloth, and a place
    /// under one row alone, as in sight too.
    fn on_sewn(&self, line: &[Point], sewn: &[u64]) -> f64 {
        let (first, count) = (self.first, self.count);
        let done = |piece: u32| {
            let piece = piece as usize;
            piece < first || (piece < first + count && is(sewn, piece - first))
        };
        let mut shows = 0.0;
        for two in line.windows(2) {
            let length = two[0].distance(two[1]);
            let looks = (length / LOOK).ceil().max(1.0) as usize;
            for k in 0..looks {
                let near = self
                    .rows
                    .near(two[0].lerp(two[1], (k as f64 + 0.5) / looks as f64), UNDER);
                if !near.is_empty() && near.iter().all(|(piece, _)| done(*piece)) {
                    shows += length / looks as f64;
                }
            }
        }
        shows
    }
}

/// What's known of the squares an object's stitches are found by, as a
/// group's parts are put in an order: asked of each as it's come to.
struct Squares<'a> {
    rows: &'a Rows,
    /// As in [`Sight`]: where the group's pieces are among the
    /// object's, and how many.
    first: usize,
    count: usize,
    /// The parts with stitches near each square and where (see
    /// [`Rows::places`]).
    places: Vec<Option<Vec<(u32, Point, f64)>>>,
    /// And whether it's at the rim of the stitches (see [`Rows::rim`]).
    rims: Vec<Option<bool>>,
}

impl Squares<'_> {
    /// Whether a piece is still to come, with those of the group's
    /// parts `sewn` that are.
    fn coming(&self, piece: u32, sewn: &[u64]) -> bool {
        let piece = piece as usize;
        piece >= self.first + self.count || (piece >= self.first && !is(sewn, piece - self.first))
    }

    fn rim(&mut self, square: usize) -> bool {
        let rows = self.rows;
        *self.rims[square].get_or_insert_with(|| rows.rim(square))
    }

    /// Where a way goes through a square: the place on its stitches
    /// still to come nearest its middle. None, with none there.
    fn place(&mut self, square: usize, sewn: &[u64]) -> Option<Point> {
        let rows = self.rows;
        let places = self.places[square].take().unwrap_or_else(|| rows.places(square));
        // (Of two as near as each other, the first: see `NEARER`.)
        let place = (places.iter())
            .filter(|place| self.coming(place.0, sewn))
            .fold(None, |nearest: Option<&(u32, Point, f64)>, place| match nearest {
                Some(nearest) if place.2 >= nearest.2 - NEARER => Some(nearest),
                _ => Some(place),
            })
            .map(|place| place.1);
        self.places[square] = Some(places);
        place
    }

    /// Whether thread at `at` would be out of sight: under a stitch
    /// still to come. (In a square off the rim with stitches of such
    /// parts only, or of none, without looking at each.)
    fn hidden(&mut self, at: Point, sewn: &[u64]) -> bool {
        let rows = self.rows;
        let square = rows.line(at.y) * rows.columns + rows.column(at.x);
        if !self.rim(square) {
            let places = self.places[square].take().unwrap_or_else(|| rows.places(square));
            let coming = places.iter().filter(|place| self.coming(place.0, sewn)).count();
            let all = places.len();
            self.places[square] = Some(places);
            if coming == all || coming == 0 {
                return coming > 0;
            }
        }
        rows.under(at, &|piece| self.coming(piece, sewn))
    }

    /// How much of a stitch from `a` to `b` would be in sight, mm, about:
    /// looked at here and there along it.
    fn seen(&mut self, a: Point, b: Point, sewn: &[u64]) -> f64 {
        let length = a.distance(b);
        let looks = (length / GLANCE).ceil().max(1.0) as usize;
        let bare = (0..looks)
            .filter(|k| !self.hidden(a.lerp(b, (*k as f64 + 0.5) / looks as f64), sewn))
            .count();
        length * bare as f64 / looks as f64
    }

    /// Whether a stitch from `a` to `b` would be well inside the
    /// object's stitches: with some on both sides of it, all along.
    fn inside(&mut self, a: Point, b: Point) -> bool {
        let rows = self.rows;
        let length = a.distance(b);
        if length < 1e-9 {
            return true;
        }
        let aside = (b - a).perp() * (GLANCE / length);
        let looks = (length / GLANCE).ceil() as usize;
        (0..looks).all(|k| {
            let at = a.lerp(b, (k as f64 + 0.5) / looks as f64);
            [at + aside, at - aside]
                .into_iter()
                .all(|at| !self.rim(rows.line(at.y) * rows.columns + rows.column(at.x)) || rows.under(at, &|_| true))
        })
    }
}

/// One of a group's parts in the order they're to be sewn: which of
/// the group's pieces, whether from its far end, and the needle points
/// that carry the thread to it out of sight (None where it's a hop, the
/// first of the object, or reached by no such way: the thread is cut).
pub(super) struct Step {
    pub piece: usize,
    pub turned: bool,
    pub way: Option<Vec<Point>>,
}

/// How the needle gets to a part: whether the thread is cut before it,
/// and by which of the ways found (see [`Search::lines`]).
#[derive(Clone, Copy)]
struct Leg {
    cut: bool,
    way: Option<usize>,
}

/// What's known of the ways from where one part ends to where another
/// begins: those found, each good for as long as what it lies under is
/// still to come, and with which parts sewn none was found (nor is
/// there one with more sewn than that).
#[derive(Default)]
struct Known {
    ways: Vec<usize>,
    none: Vec<Set>,
}

/// A square reached on a way being looked for: what the way through it
/// comes to at the least, what it has cost so far (both in [`units`]),
/// and which.
#[derive(PartialEq)]
struct Reached(f64, f64, usize);

/// One place counts as nearer than another where it's nearer by more
/// than this, mm: of two as near as each other, a square's middle
/// between two rows, the first is taken, whatever the last digit of
/// how near each is comes to on the computer at hand.
const NEARER: f64 = 1e-9;
/// A length within this of a limit, mm, is on the limit. Rows are a
/// round figure apart and thread is looked at at even steps along it,
/// so a place asked about is often just as far from a row as a limit
/// says, 0.3 or 0.75 mm, and what's in sight of a way just as much as
/// may be, 1 mm: which side of the limit that falls mustn't turn on
/// the last digit of a sum either (see [`units`]).
const HAIR: f64 = 1e-9;

/// What a way costs, mm, in whole millionths of one. Two ways of the
/// same steps taken in another order cost the same to the last digit
/// so, and which of them is taken doesn't turn on what a sum of lengths
/// comes to in its last digit, which isn't the same on every computer
/// (a sine isn't, on Windows and on a Mac): a design is sewn the same
/// on all of them.
fn units(mm: f64) -> f64 {
    (mm * 1e6).round()
}

impl Eq for Reached {}

impl PartialOrd for Reached {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Reached {
    // (The least first out of the heap, and of two that come to the
    // same the square that's first of the two.)
    fn cmp(&self, other: &Self) -> Ordering {
        (other.0.total_cmp(&self.0)).then(other.2.cmp(&self.2))
    }
}

/// No part: where the needle is before the first is sewn.
const NONE: usize = usize::MAX;

/// A group's parts, and what it takes to put them in an order. A part
/// sewn one way round or the other is a `state`: twice its place among
/// the group's, and one more where it's sewn from its far end.
struct Search<'a> {
    sight: Sight<'a>,
    /// Where the needle is before the first part is sewn, and whether
    /// the thread comes to that part from there.
    from: Option<Point>,
    carried: bool,
    /// Where each part begins and ends, sewn either way (none, from
    /// its far end, of one that can't be sewn from there).
    ends: Vec<Option<(Point, Point)>>,
    /// How many stitches each part is, and how long, mm.
    sizes: Vec<(usize, f64)>,
    /// A gap this short is sewn straight across, whatever it's over.
    reach: f64,
    /// The object's pieces with stitches about where each part ends,
    /// sewn either way: what the needle can get under from there, each
    /// with how much of the thread would be in sight on the way to
    /// under it, mm.
    leave: Vec<Vec<(u32, f64)>>,
    /// The pieces a later group sews: still to come, whatever of the
    /// group is sewn.
    later: Set,
    /// The ways found, corner by corner, and what's known from where
    /// to where.
    lines: Vec<Vec<Point>>,
    known: HashMap<(usize, usize), Known>,
    /// How many more ways may be looked for, and how many more times
    /// what comes next may be weighed.
    tries: usize,
    steps: usize,
    /// How many cuts the whole group was told to come to, and the
    /// order with fewest found so far, with how many it has.
    aim: usize,
    best: Option<(usize, Vec<(usize, Leg)>)>,
    /// What's known of each square (see [`Squares`]).
    squares: Squares<'a>,
    /// Of each square a way being looked for has reached (those marked
    /// with which way it is, `looked`): what it cost to get there, how
    /// far that is, and from which square.
    cost: Vec<f64>,
    long: Vec<f64>,
    came: Vec<u32>,
    mark: Vec<u32>,
    looked: u32,
}

impl Search<'_> {
    /// Where the needle is after `last`.
    fn place(&self, last: usize) -> Option<Point> {
        match last {
            NONE => self.from,
            _ => self.ends[last].map(|(_, end)| end),
        }
    }

    /// How much thread would be in sight, mm, at the least, on the way
    /// from under each of the object's pieces to under `piece`, by way
    /// of those of `live` (the ones still to come): what shows between
    /// one piece and the next where they aren't hard by each other.
    /// More than may be in sight, of a piece there's no way from.
    fn seen_to(&self, piece: usize, live: &[u64]) -> Vec<f64> {
        let mut seen = Vec::new();
        self.seen_into(&mut seen, piece, live);
        seen
    }

    /// The same, written into `seen`.
    fn seen_into(&self, seen: &mut Vec<f64>, piece: usize, live: &[u64]) {
        let beside = &self.sight.rows.beside;
        seen.clear();
        seen.resize(beside.len(), f64::INFINITY);
        seen[piece] = 0.0;
        let mut next = vec![piece];
        while let Some(piece) = next.pop() {
            for &(other, gap) in &beside[piece] {
                let other = other as usize;
                let by = seen[piece] + (gap - 2.0 * UNDER).max(0.0);
                if is(live, other) && by <= IN_SIGHT + HAIR && by < seen[other] - HAIR {
                    seen[other] = by;
                    next.push(other);
                }
            }
        }
    }

    /// Whether the thread gets out of sight from where a part sewn so
    /// (`state`) ends to the piece that `seen` was told for (see
    /// [`Search::seen_to`]): under some piece by its end, and on from
    /// under that, with no more in sight than may be.
    fn gets_to(&self, state: usize, seen: &[f64]) -> bool {
        (self.leave[state].iter()).any(|(piece, leaving)| leaving + seen[*piece as usize] <= IN_SIGHT + HAIR)
    }

    /// How many times the thread is cut, at the least that's found, in
    /// sewing the parts `left` with `last` of them the last, after the
    /// needle is left where `needle` leaves it (anywhere, with none).
    ///
    /// It's told from that end backwards. The thread gets from a part
    /// to the next out of sight if it can get under rows still to come
    /// where the part ends, and from under those, piece by piece of
    /// what's still to come, to the next, with no more of it in sight
    /// on the way than may be. So before the parts told so far can
    /// come any part that ends where the first of them can be got to
    /// so. Put before them, it's itself still to come for whatever is
    /// put before it, and can be got to by more ways: what could come
    /// before still can, whichever is taken first, so any is taken.
    /// Where no part left ends so, the thread is cut after the one
    /// that's put there: the one that most of the others end by.
    fn cuts_ending_with(&self, last: usize, left: &[usize], needle: Option<usize>) -> usize {
        let first = self.sight.first;
        let mut live = self.later.clone();
        put(&mut live, first + last);
        let mut seen = self.seen_to(first + last, &live);
        let mut left: Vec<usize> = left.iter().copied().filter(|part| *part != last).collect();
        let mut cuts = 0;
        while !left.is_empty() {
            let hidden =
                (left.iter()).position(|part| self.gets_to(2 * part, &seen) || self.gets_to(2 * part + 1, &seen));
            let k = hidden.unwrap_or_else(|| {
                let ending_by = |k: &usize| {
                    let piece = (first + left[*k]) as u32;
                    (left.iter())
                        .filter(|other| {
                            (self.leave[2 * **other].iter())
                                .chain(&self.leave[2 * **other + 1])
                                .any(|(by, _)| *by == piece)
                        })
                        .count()
                };
                (0..left.len()).max_by_key(ending_by).unwrap_or(0)
            });
            let part = left.swap_remove(k);
            put(&mut live, first + part);
            cuts += usize::from(hidden.is_none());
            self.seen_into(&mut seen, first + part, &live);
        }
        cuts + usize::from(needle.is_some_and(|needle| !self.gets_to(needle, &seen)))
    }

    /// How many times the thread is cut yet, at the least that's found,
    /// with the parts `left` still to sew and the needle where `needle`
    /// leaves it: whichever of them is sewn last (of very many, some of
    /// them are tried for that). No further is looked once it's no more
    /// than `enough`.
    fn cuts_yet(&self, left: &[usize], needle: Option<usize>, enough: usize) -> usize {
        let mut least = left.len();
        for &last in left.iter().step_by(left.len().div_ceil(LASTS).max(1)) {
            if least <= enough {
                break;
            }
            least = least.min(self.cuts_ending_with(last, left, needle));
        }
        least
    }

    /// A way from `from` to `to` (both with it, and its corners
    /// between) that lies under rows still to come, with those parts
    /// `sewn` that are; None where there's none, or none short enough,
    /// or none with as little in sight as may be.
    ///
    /// Straight, where nothing of that shows. Otherwise from square to
    /// square of the object's stitches: in each that has stitches still
    /// to come, at the place on them nearest its middle, and from one
    /// to the next where the thread between the two is under such
    /// stitches as well; the shortest such way (with what shows of
    /// getting onto it and off it weighed in), and then its corners
    /// cut where that puts no more of it in sight.
    fn way(&mut self, from: Point, to: Point, sewn: &[u64]) -> Option<Vec<Point>> {
        let far = from.distance(to);
        if far > FURTHEST {
            return None;
        }
        let Search {
            sight,
            squares: known,
            cost,
            long,
            came,
            mark,
            looked,
            ..
        } = self;
        let direct = sight.seen(from, to, sewn);
        if direct <= 1e-9 {
            return Some(vec![from, to]);
        }
        let rows = sight.rows;
        *looked += 1;
        let mut heap = BinaryHeap::new();
        for square in rows.about(from, JOINS) {
            if let Some(at) = known.place(square, sewn) {
                let far = from.distance(at);
                let with = units(far) + units(TOLL * sight.seen(from, at, sewn));
                (cost[square], long[square], came[square], mark[square]) = (with, far, u32::MAX, *looked);
                heap.push(Reached(with + units(at.distance(to)), with, square));
            }
        }
        // Where the way may leave the rows for its end, and what that
        // costs from each.
        let mut exits: Vec<(usize, f64, f64)> = Vec::new();
        for square in rows.about(to, JOINS) {
            if let Some(at) = known.place(square, sewn) {
                let far = at.distance(to);
                exits.push((square, units(far) + units(TOLL * sight.seen(at, to, sewn)), far));
            }
        }
        let mut best: Option<(f64, usize)> = None;
        let mut squares = 0;
        while let Some(Reached(least, with, square)) = heap.pop() {
            squares += 1;
            if best.is_some_and(|best| least >= best.0) || squares > WAY_SQUARES {
                break;
            }
            if with > cost[square] {
                continue;
            }
            let Some(at) = known.place(square, sewn) else { continue };
            if let Some(&(_, out, far)) = exits.iter().find(|exit| exit.0 == square)
                && long[square] + far <= FURTHEST
                && best.is_none_or(|best| with + out < best.0)
            {
                best = Some((with + out, square));
            }
            let (line, column) = (square / rows.columns, square % rows.columns);
            // (The eight squares round it: one line up or down, one
            // column either way, as 0, 1 and 2 for one less, the same
            // and one more.)
            for (down, across) in [(0, 1), (1, 0), (1, 2), (2, 1), (0, 0), (0, 2), (2, 0), (2, 2)] {
                if line + down < 1 || line + down > rows.lines || column + across < 1 || column + across > rows.columns
                {
                    continue;
                }
                let next = (line + down - 1) * rows.columns + column + across - 1;
                let Some(there) = known.place(next, sewn) else { continue };
                let step = at.distance(there);
                if (mark[next] == *looked && cost[next] <= with + units(step)) || long[square] + step > FURTHEST {
                    continue;
                }
                // (With what of the thread from the one to the other
                // isn't under stitches still to come.)
                let seen = known.seen(at, there, sewn);
                let by = with + units(step) + units(TOLL * seen) + if known.rim(next) { units(RIM) } else { 0.0 };
                if seen > IN_SIGHT + HAIR || (mark[next] == *looked && cost[next] <= by) {
                    continue;
                }
                (cost[next], long[next], came[next], mark[next]) = (by, long[square] + step, square as u32, *looked);
                heap.push(Reached(by + units(there.distance(to)), by, next));
            }
        }
        let mut found: Option<(f64, Vec<Point>)> =
            (direct <= IN_SIGHT + HAIR).then(|| (far + TOLL * direct, vec![from, to]));
        if let Some((_, mut square)) = best {
            let mut line = vec![to];
            loop {
                line.extend(known.place(square, sewn));
                match came[square] {
                    u32::MAX => break,
                    before => square = before as usize,
                }
            }
            line.push(from);
            line.reverse();
            let rough = line.clone();
            // Corners that can be cut are, where that puts no more of
            // the thread in sight.
            let mut k = 0;
            while k + 2 < line.len() {
                let (a, b, c) = (line[k], line[k + 1], line[k + 2]);
                // (One hard by where the way ends, which a stitch too
                // short to sew would be left out for, with a look's
                // worth more.)
                let more = if k + 3 == line.len() && b.distance(c) < SHORT - HAIR {
                    LOOK
                } else {
                    1e-9
                };
                // (And none cut that would take the thread to the rim
                // of the stitches, or out over it.)
                // (Looked at closely only where some of it is in
                // sight as it is.)
                let no_more = if more < LOOK && known.seen(a, c, sewn) == 0.0 {
                    true
                } else if more < LOOK && known.seen(a, b, sewn) == 0.0 && known.seen(b, c, sewn) == 0.0 {
                    false
                } else {
                    sight.seen(a, c, sewn) <= sight.seen(a, b, sewn) + sight.seen(b, c, sewn) + more
                };
                if no_more && (known.inside(a, c) || !(known.inside(a, b) && known.inside(b, c))) {
                    line.remove(k + 1);
                } else {
                    k += 1;
                }
            }
            // (With too much in sight for the corner cut by its end:
            // the way as it was found.)
            for line in [line, rough] {
                let (shows, long) = (sight.seen_along(&line, sewn), polyline::length(&line));
                if shows <= IN_SIGHT + HAIR && long <= FURTHEST {
                    if found.as_ref().is_none_or(|found| long + TOLL * shows < found.0 - HAIR) {
                        found = Some((long + TOLL * shows, line));
                    }
                    break;
                }
            }
        }
        found.map(|(_, line)| line)
    }

    /// How the needle gets from where `last` leaves it to where
    /// `state` begins, with those parts `sewn` that are: straight on
    /// where it's a hop, by a way out of sight, or not at all. `may`:
    /// whether there may be such a way.
    fn leg(&mut self, last: usize, state: usize, sewn: &[u64], may: bool) -> Leg {
        let free = Leg { cut: false, way: None };
        let (Some(from), Some((to, _))) = (self.place(last), self.ends[state]) else {
            return free;
        };
        let far = from.distance(to);
        if far <= HOP + HAIR || (last == NONE && !self.carried) {
            return free;
        }
        // (No way: cut, but for a gap the design sews straight across.)
        let none = Leg {
            cut: far > self.reach,
            way: None,
        };
        if !may {
            return none;
        }
        // A way found before that's still out of sight: the shortest.
        let known = self.known.entry((last, state)).or_default();
        let mut found: Option<(f64, usize)> = None;
        for &way in &known.ways {
            let line = &self.lines[way];
            let long = polyline::length(line);
            if found.is_none_or(|found| long < found.0 - HAIR) && self.sight.seen_along(line, sewn) <= IN_SIGHT + HAIR {
                found = Some((long, way));
            }
        }
        if let Some((_, way)) = found {
            return Leg {
                cut: false,
                way: Some(way),
            };
        }
        if (known.none.iter()).any(|none| none.iter().zip(sewn).all(|(none, sewn)| none & !sewn == 0))
            || self.tries == 0
        {
            return none;
        }
        self.tries -= 1;
        let line = self.way(from, to, sewn);
        let known = self.known.entry((last, state)).or_default();
        match line {
            Some(line) => {
                known.ways.push(self.lines.len());
                self.lines.push(line);
                Leg {
                    cut: false,
                    way: Some(self.lines.len() - 1),
                }
            }
            None => {
                known.none.push(sewn.to_vec());
                none
            }
        }
    }

    /// The parts that may be sewn next, with `left` still to sew and
    /// the needle where `last` leaves it: each from either end, the
    /// nearest first, with how far off it begins and whether there may
    /// be a way to it under rows still to come (there is, before any of
    /// the group's are sewn).
    fn next(&self, last: usize, left: &[usize]) -> Vec<(f64, usize, bool)> {
        let first = self.sight.first;
        let from = self.place(last).filter(|_| last != NONE || self.carried);
        let mut live = self.later.clone();
        for &part in left {
            put(&mut live, first + part);
        }
        let mut next: Vec<(f64, usize, bool)> = Vec::with_capacity(2 * left.len());
        for &part in left {
            // (From where the last part ends to under some piece by
            // it, and on from under that to under this part's own
            // rows: with no more in sight than may be.)
            let hidden = last == NONE || self.gets_to(last, &self.seen_to(first + part, &live));
            for state in [2 * part, 2 * part + 1] {
                let Some((start, _)) = self.ends[state] else { continue };
                let far = from.map_or(0.0, |from| from.distance(start));
                next.push((far, state, far <= HOP + HAIR || hidden));
            }
        }
        // (Those as far off as each other in the order they're in.)
        next.sort_by(|a, b| units(a.0).total_cmp(&units(b.0)));
        next
    }

    /// Whether the looking is over: an order is found with no more cuts
    /// than were told of at the start, or the looking allowed is used
    /// up.
    fn found(&self) -> bool {
        self.steps == 0 || (self.best.as_ref()).is_some_and(|best| best.0 <= self.aim)
    }

    /// Whether the parts sewn since the thread was last cut (the last
    /// of `path`, the steps so far) are a length of thread too short to
    /// hold: a part of a stitch or two, cut off from the rest. `ends`:
    /// whether the thread is cut after them too. Only a length that a
    /// cut made here begins or ends is asked about, and one the thread
    /// comes to from before the group isn't one by itself.
    fn too_short(&self, path: &[(usize, Leg)], ends: bool) -> bool {
        let (mut parts, mut stitches, mut long, mut begins) = (0, 0, 0.0, false);
        let mut after: Option<Point> = None;
        for &(state, leg) in path.iter().rev() {
            let (count, length) = self.sizes[state / 2];
            (parts, stitches, long) = (parts + 1, stitches + count, long + length);
            // (With the stitch from this part to the next, where
            // there's one: the stitches of a way between them, which
            // would only be more, aren't counted.)
            if let (Some(next), Some((_, end))) = (after, self.ends[state])
                && end.distance(next) >= self.sight.rows.least.max(1e-9)
            {
                stitches += 1;
            }
            if leg.cut {
                begins = true;
                break;
            }
            after = self.ends[state].map(|(start, _)| start);
        }
        if parts == 0 || !(begins || ends) || (!begins && self.carried && self.from.is_some()) {
            return false;
        }
        stitches < HOLDS_STITCHES || long < HOLDS_LENGTH - HAIR
    }

    /// The orders from here on: with `sewn` done and `left` still to
    /// sew, the needle where `last` leaves it, the thread cut `cuts`
    /// times by the steps in `path`, and `told` more cuts told of for
    /// what's left (see [`Search::cuts_yet`]).
    ///
    /// As the usual order does, the part that begins nearest comes
    /// next: but the nearest of those that come to no more cuts than
    /// were told of. Mostly that's the order, and nothing else is
    /// looked at. Where it comes to more after all (a way that should
    /// be there isn't: too long, or with no room for it), the next
    /// nearest is gone on with, and after those the parts that were
    /// told to cost a cut more, fewest first.
    fn explore(
        &mut self,
        last: usize,
        sewn: &mut Set,
        left: &[usize],
        told: usize,
        cuts: usize,
        path: &mut Vec<(usize, Leg)>,
    ) {
        if left.is_empty() {
            // (Not an order that ends in a part cut off, too small to
            // hold.)
            if self.best.as_ref().is_none_or(|best| cuts < best.0) && !self.too_short(path, false) {
                self.best = Some((cuts, path.clone()));
            }
            return;
        }
        self.steps = self.steps.saturating_sub(1);
        let joined = last != NONE || (self.carried && self.from.is_some());
        // (Each kept for after with what it's told to come to, how far
        // off it is, and what's told of the parts after it.)
        let mut after: Vec<(usize, f64, usize, bool, usize)> = Vec::new();
        for (far, state, may) in self.next(last, left) {
            if self.found() {
                return;
            }
            let rest: Vec<usize> = left.iter().copied().filter(|part| *part != state / 2).collect();
            let cut = usize::from(joined && !may && far > self.reach);
            let yet = self.cuts_yet(&rest, Some(state), told.saturating_sub(cut));
            let comes_to = cut + yet;
            if self.best.as_ref().is_some_and(|best| cuts + comes_to >= best.0) {
                continue;
            }
            if comes_to > told {
                after.push((comes_to, far, state, may, yet));
                continue;
            }
            let leg = self.leg(last, state, sewn, may);
            if may && leg.cut {
                after.push((comes_to + 1, far, state, may, yet));
                continue;
            }
            self.step(state, leg, sewn, &rest, yet, cuts, path);
        }
        after.sort_by(|a, b| (a.0.cmp(&b.0)).then(units(a.1).total_cmp(&units(b.1))));
        for (comes_to, _, state, may, yet) in after {
            if self.found() || self.best.as_ref().is_some_and(|best| cuts + comes_to >= best.0) {
                return;
            }
            let rest: Vec<usize> = left.iter().copied().filter(|part| *part != state / 2).collect();
            let leg = self.leg(last, state, sewn, may);
            self.step(state, leg, sewn, &rest, yet, cuts, path);
        }
    }

    /// One part sewn, and the orders on from it (see
    /// [`Search::explore`]).
    #[allow(clippy::too_many_arguments)]
    fn step(
        &mut self,
        state: usize,
        leg: Leg,
        sewn: &mut Set,
        rest: &[usize],
        yet: usize,
        cuts: usize,
        path: &mut Vec<(usize, Leg)>,
    ) {
        let cuts = cuts + usize::from(leg.cut);
        if self.best.as_ref().is_some_and(|best| cuts + yet >= best.0) {
            return;
        }
        // (No cut that leaves what's sewn since the last one too small
        // to hold.)
        if leg.cut && self.too_short(path, true) {
            return;
        }
        sewn[state / 2 / 64] |= 1 << (state / 2 % 64);
        path.push((state, leg));
        self.explore(state, sewn, rest, yet, cuts, path);
        path.pop();
        sewn[state / 2 / 64] &= !(1 << (state / 2 % 64));
    }

    /// The order to sew the group's parts in: each as it's sewn, with
    /// how the needle gets to it.
    fn order(&mut self) -> Vec<(usize, Leg)> {
        let count = self.sight.count;
        let left: Vec<usize> = (0..count).collect();
        self.aim = self.cuts_yet(&left, None, 0);
        let mut sewn = none_of(count);
        self.explore(NONE, &mut sewn, &left, self.aim, 0, &mut Vec::new());
        self.best.take().map_or_else(Vec::new, |best| best.1)
    }
}

/// The needle points of a `way` from `from` to `to`, with none of them
/// so near `to` that the stitch from it would be too short to sew
/// (shorter than `least`, mm) and the part's own first needle point
/// left out for it: those are, and one put where the way comes that
/// near.
pub(super) fn short_of(mut way: Vec<Point>, from: Point, to: Point, least: f64) -> Vec<Point> {
    let clear = 1.1 * least;
    let mut near: Option<Point> = None;
    while way.last().is_some_and(|last| last.distance(to) < clear) {
        near = way.pop();
    }
    let far = way.last().copied().unwrap_or(from);
    if let Some(near) = near
        && far.distance(to) >= clear
    {
        // (Along the stitch that goes in that near, the last place
        // that isn't.)
        let (mut out, mut within) = (0.0, 1.0);
        for _ in 0..20 {
            let middle = (out + within) / 2.0;
            if far.lerp(near, middle).distance(to) >= clear {
                out = middle;
            } else {
                within = middle;
            }
        }
        way.push(far.lerp(near, out));
    }
    way
}

/// The order to sew a group's `pieces` in that leaves no carried
/// thread in sight, where the usual order would leave some: each step
/// of it. None where the usual order is to be kept: it leaves nothing
/// in sight, these aren't parts of a fill to put in an order, or there
/// are more of them than an order is looked for ([`MOST_PARTS`]).
///
/// `rows`: the object's stitches, and `group`, which of its groups
/// this is. `from`: where the needle is, and `carried`, whether the
/// thread comes from there to the first part by a way of the object's
/// own (it doesn't to the first of an object, nor to a new thread).
/// `reach`: how long a gap is sewn straight across whatever it's over.
pub(super) fn tour(
    rows: &Rows,
    group: usize,
    pieces: &[Piece],
    from: Option<Point>,
    carried: bool,
    reach: f64,
    cloth: &mut Cloth,
) -> Option<Vec<Step>> {
    if pieces.len() > MOST_PARTS || !parts(&pieces.iter().collect::<Vec<_>>()) {
        return None;
    }
    let (first, count) = (*rows.firsts.get(group)?, pieces.len());
    let sight = Sight {
        rows,
        first,
        count,
        lies: HashMap::new(),
    };
    // As usual: whichever begins nearest, each time, by the way the
    // ground gives. Nothing of it in sight on rows sewn already: as
    // usual, then.
    let mut sewn = none_of(count);
    let mut may = vec![true; count];
    let (mut at, mut joined, mut shown) = (from, carried, false);
    for _ in 0..count {
        let (next, points) = nearest(pieces, at, &may);
        let start = points[0];
        if let (Some(at), true) = (at, joined)
            && at.distance(start) > HOP + HAIR
            && let Some(way) = cloth.route(at, start)
        {
            let line: Vec<Point> = [at].into_iter().chain(way).chain([start]).collect();
            if sight.on_sewn(&line, &sewn) > IN_SIGHT + HAIR {
                shown = true;
                break;
            }
        }
        may[next] = false;
        put(&mut sewn, next);
        (at, joined) = (points.last().copied(), true);
    }
    if !shown {
        return None;
    }
    let ends: Vec<Option<(Point, Point)>> = (pieces.iter())
        .flat_map(|piece| {
            let (first, last) = (piece.points[0], piece.points[piece.points.len() - 1]);
            [
                Some((first, last)),
                (piece.ends == Ends::Reversible).then_some((last, first)),
            ]
        })
        .collect();
    // (What the needle can get under from where a part ends: its own
    // stitches aside, which are sewn by then.)
    let leave: Vec<Vec<(u32, f64)>> = (ends.iter().enumerate())
        .map(|(state, ends)| {
            (ends
                .map_or_else(Vec::new, |(_, end)| rows.near(end, IN_SIGHT + UNDER))
                .into_iter())
            .filter(|(piece, _)| *piece as usize != first + state / 2)
            .map(|(piece, off)| (piece, (off - UNDER).max(0.0)))
            .collect()
        })
        .collect();
    let mut later = none_of(rows.beside.len());
    for piece in first + count..rows.beside.len() {
        put(&mut later, piece);
    }
    let squares = rows.squares.len();
    let mut search = Search {
        sight,
        from,
        carried,
        ends,
        sizes: pieces.iter().map(|piece| size(&piece.points, rows.least)).collect(),
        reach,
        leave,
        later,
        lines: Vec::new(),
        known: HashMap::new(),
        tries: TRIES + TRIES_EACH * count,
        steps: STEPS + STEPS_EACH * count,
        aim: 0,
        best: None,
        squares: Squares {
            rows,
            first,
            count,
            places: vec![None; squares],
            rims: vec![None; squares],
        },
        cost: vec![0.0; squares],
        long: vec![0.0; squares],
        came: vec![u32::MAX; squares],
        mark: vec![0; squares],
        looked: 0,
    };
    let legs = search.order();
    if legs.len() != count {
        return None;
    }
    Some(
        legs.into_iter()
            .map(|(state, leg)| Step {
                piece: state / 2,
                turned: state % 2 == 1,
                way: leg.way.map(|way| {
                    // The needle points that carry the thread along
                    // it, between its two ends: one at each corner, so
                    // that no stitch leaves the way, and along each
                    // straight stretch as carried thread is sewn.
                    let mut sewn: Vec<Point> = Vec::new();
                    for two in search.lines[way].windows(2) {
                        sewn.extend(running::run(two, TRAVEL_LENGTH).into_iter().skip(1));
                    }
                    sewn.pop();
                    sewn
                }),
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn stitches_that_cross_are_no_way_apart_and_others_as_far_as_they_come_near() {
        assert_eq!(gap(at(0.0, 0.0), at(4.0, 0.0), at(2.0, -1.0), at(2.0, 1.0)), 0.0);
        // (Side by side, and end to end.)
        assert!((gap(at(0.0, 0.0), at(4.0, 0.0), at(1.0, 0.4), at(3.0, 0.4)) - 0.4).abs() < 1e-9);
        assert!((gap(at(0.0, 0.0), at(4.0, 0.0), at(5.5, 0.0), at(8.0, 0.0)) - 1.5).abs() < 1e-9);
    }

    #[test]
    fn a_length_of_thread_too_short_to_hold_is_what_the_checks_say_it_is() {
        assert_eq!(HOLDS_STITCHES, crate::checks::SHORT_RUN_STITCHES);
        assert_eq!(HOLDS_LENGTH, crate::checks::SHORT_RUN_LENGTH);
    }

    #[test]
    fn a_part_is_as_many_stitches_as_the_planner_sews_of_it() {
        // (Five needle points, one of them nearer the last than the
        // shortest stitch sewn: three stitches, where four were made.)
        let part = [at(0.0, 0.0), at(1.5, 0.0), at(1.6, 0.0), at(3.0, 0.0), at(4.5, 0.0)];
        assert_eq!(size(&part, 0.3), (3, 4.5));
        assert_eq!(size(&part, 0.0), (4, 4.5));
    }

    #[test]
    fn a_way_keeps_clear_of_the_first_needle_point_of_the_part_it_goes_to() {
        let (from, to) = (at(0.0, 0.0), at(10.0, 0.0));
        // (Its last needle point a tenth of a millimetre short of
        // the part's first: put back to where the stitch between
        // them can be sewn. The others stay.)
        let way = short_of(vec![at(3.0, 0.0), at(6.0, 0.0), at(9.9, 0.0)], from, to, 0.3);
        assert_eq!(way.len(), 3);
        assert_eq!(&way[..2], &[at(3.0, 0.0), at(6.0, 0.0)]);
        assert!(way[2].distance(to) >= 0.3 && way[2].distance(to) < 0.4, "{:?}", way[2]);
        // (Nothing that near: as it was.)
        let way = short_of(vec![at(3.0, 0.0), at(6.0, 0.0)], from, to, 0.3);
        assert_eq!(way, vec![at(3.0, 0.0), at(6.0, 0.0)]);
        // (A hop: no needle point between.)
        assert!(short_of(vec![at(0.1, 0.0)], from, at(0.2, 0.0), 0.3).is_empty());
    }
}
