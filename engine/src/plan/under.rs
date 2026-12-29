//! An object begun at its start point and ended at its end point (since
//! 0.4.1), of the kinds that cover their shape: a fill, a fill whose
//! rows turn with its shape, and the satins that aren't sewn in
//! stretches (see [`super::branch`]).
//!
//! What covers its shape hides thread sewn before it: the needle goes
//! in at the start point and comes to where the object's stitches begin
//! by stitches of its own, under everything it's still to sew. Where it
//! ends is on top, with nothing to come over it: the section of rows the
//! end point is on is kept for last and sewn to end there, the thread
//! carried under its own rows still to come (see
//! [`crate::stitch::fill::Rows`]) and over none that's sewn.
//!
//! A satin column that's made whole (one whose stitches lean, a zigzag,
//! an S stitch, one with a figure, a closed one, a strip of one in
//! several threads), and a column of a fill whose rows turn, which is
//! made as a satin's is, ends part way along with the stitches it has
//! anyway, in another order: its top as far as the needle point nearest
//! the end point, the thread then carried down the middle of the column
//! under the rest of its top to the far end, and the rest sewn back, the
//! last stitch ending in the hole the first part ended in. Told to start
//! part way along, it's begun there and the thread comes down the middle
//! of the column to where its stitches begin.
//!
//! A zigzag hides nothing under it, and no thread is carried under one:
//! where it has a line of underlay down its middle and no other, that
//! line is sewn in two parts, each before the part of the zigzag over
//! it, from the place out to one end and back in zigzag, then out to the
//! other end and back: every stitch it has, once, and none more.

use super::HOP;
use super::travel::TRAVEL_LENGTH;
use crate::geom::{Point, polyline};
use crate::model::Stitch;
use crate::stitch::{Ends, Layer, Piece, running};

/// How near a place a needle point of a column's top is for the place
/// to be on that column, mm: a point on its edge has the stitches that
/// end there no further from it than they are from one another, and
/// the pull they're carried past the edge by.
const ON_TOP: f64 = 1.5;
/// How far along its column a top goes with each row across, mm, from
/// which it's open: a thread's width, the rows then leaving the cloth
/// between them in sight, and whatever is under them.
const OPEN: f64 = 0.4;
/// How far from a line of underlay the middle of a stitch of the top
/// may be for the line to be the one down the middle of the column, mm.
const ON_MIDDLE: f64 = 0.5;
/// How near its end point a section of rows ends, sewn as it would be
/// anyway from one of its ends, to be left so, mm: to end nearer, part
/// way along its last row, it's sewn in another order with the thread
/// carried under its rows from one side of it to the other, as many
/// millimetres as the section is long for the one gained.
const NEAR: f64 = 1.5;

/// Whether a kind of stitch is begun at its start point by stitches
/// under its own, where the planner knows the cloth it covers.
pub(super) fn leads(stitch: &Stitch) -> bool {
    matches!(stitch, Stitch::Fill(_))
}

/// Of an object's pieces that `may` be sewn last, the section of rows
/// that `end` is on: the one whose rows come nearest it (the first of
/// several as near). None, where none of them is a section that can be
/// sewn to end where it's told.
pub(super) fn last_of(pieces: &[Piece], end: Point, may: &[bool]) -> Option<usize> {
    let mut best: Option<(f64, usize)> = None;
    for (i, piece) in pieces.iter().enumerate() {
        let Some(rows) = piece.rows.as_ref().filter(|_| may.get(i).copied().unwrap_or(true)) else {
            continue;
        };
        let off = rows.off(end);
        if best.is_none_or(|(least, _)| off < least - 1e-6) {
            best = Some((off, i));
        }
    }
    best.map(|(_, i)| i)
}

/// A section of rows sewn to end at `end`, the needle coming to it
/// from `from`: its needle points, and the layer each is in (what's
/// carried under its rows still to come is thread that isn't seen).
/// None, of a piece that isn't one.
/// None, too, where `as_is`, the needle points it would have anyway,
/// end near enough the place (see [`NEAR`]).
pub(super) fn ending(
    piece: &Piece,
    as_is: &[Point],
    end: Point,
    from: Option<Point>,
) -> Option<(Vec<Point>, Vec<Layer>)> {
    if ends_near(as_is, end) {
        return None;
    }
    let sewn = piece.rows.as_ref()?.ending_at(end, from);
    if sewn.len() < 2 {
        return None;
    }
    Some(
        (sewn.into_iter())
            .map(|(at, top)| (at, if top { Layer::Top } else { Layer::Travel }))
            .unzip(),
    )
}

/// Puts before an object's first needle points the way to them from
/// where it's told to start: `start` itself, and `way`, the needle
/// points between the two, all of it thread that isn't seen. Nothing,
/// where it begins within a hop of there already.
pub(super) fn lead_in(
    start: Point,
    way: impl FnOnce(Point) -> Option<Vec<Point>>,
    sewn: &mut (Vec<Point>, Vec<Layer>),
) {
    let Some(&first) = sewn.0.first() else { return };
    if start.distance(first) <= HOP {
        return;
    }
    let Some(way) = way(first) else { return };
    let lead: Vec<Point> = std::iter::once(start).chain(way).collect();
    sewn.1.splice(0..0, std::iter::repeat_n(Layer::Travel, lead.len()));
    sewn.0.splice(0..0, lead);
}

/// A piece's top, where it has one of three needle points or more.
fn top_of(piece: &Piece) -> Option<&[Point]> {
    piece.points.get(piece.underlay..).filter(|top| top.len() >= 3)
}

/// The needle point of `top` nearest `at` (the first of several as
/// near): which, and how far.
fn nearest_in(top: &[Point], at: Point) -> Option<(usize, f64)> {
    let mut best: Option<(usize, f64)> = None;
    for (i, point) in top.iter().enumerate() {
        let far = point.distance(at);
        if best.is_none_or(|(_, least)| far < least - 1e-9) {
            best = Some((i, far));
        }
    }
    best
}

/// Whether a column's top turns back at its needle point `i`: there
/// it's at an edge of the column, and between two such it goes across
/// (in one stitch, or in several: an S stitch, a pattern, a fill's rows).
fn turns(top: &[Point], i: usize) -> bool {
    if i == 0 || i + 1 >= top.len() {
        return true;
    }
    let (came, goes) = (top[i] - top[i - 1], top[i + 1] - top[i]);
    came.x * goes.x + came.y * goes.y < 0.0
}

/// The middle of the column where its top's needle point `i` is: half
/// way along the row across that it's in (the one that begins there, of
/// a needle point at an edge).
fn middle(top: &[Point], i: usize) -> Point {
    let mut from = i.min(top.len() - 2);
    while !turns(top, from) {
        from -= 1;
    }
    let mut to = from + 1;
    while !turns(top, to) {
        to += 1;
    }
    top[from].midpoint(top[to])
}

/// The line down the middle of a column from where needle point `first`
/// of its top is to where `last` is: the middles of its rows, one every
/// stitch's length of the way (rows that stop short of an edge, round a
/// bend, have their middles to one side, and a line through every one
/// of them would wander).
fn middle_line(top: &[Point], first: usize, last: usize) -> Vec<Point> {
    let mut line = vec![middle(top, first)];
    let mut i = first;
    while i != last {
        i = if first < last { i + 1 } else { i - 1 };
        let at = middle(top, i);
        if i == last || at.distance(line[line.len() - 1]) >= TRAVEL_LENGTH {
            line.push(at);
        }
    }
    line
}

/// The needle points between `from` and `to` that carry the thread
/// from one to the other down the middle of a column, under its top,
/// from where needle point `first` of it is to where `last` is.
fn down_the_middle(top: &[Point], from: Point, first: usize, last: usize, to: Point) -> Vec<Point> {
    let mut line = vec![from];
    line.extend(middle_line(top, first, last));
    line.push(to);
    let sewn = running::run(&polyline::simplify(&line, 0.3), TRAVEL_LENGTH);
    match sewn.len() {
        0..=2 => Vec::new(),
        n => sewn[1..n - 1].to_vec(),
    }
}

/// Of a satin's pieces that `may` be chosen, the column `at` is on: the
/// one with a needle point of its top nearest it, within [`ON_TOP`]
/// (the first of several as near). `strips`: how many threads the satin
/// is in, each sewn as a strip of every column: a place on the column's
/// edge is as far from the nearest needle point of a strip as the other
/// strips are wide together.
pub(super) fn on_top(pieces: &[Piece], at: Point, may: &[bool], strips: usize) -> Option<usize> {
    let mut best: Option<(f64, usize)> = None;
    for (i, piece) in pieces.iter().enumerate() {
        if !may.get(i).copied().unwrap_or(true) {
            continue;
        }
        let Some(top) = top_of(piece) else { continue };
        let Some((k, far)) = nearest_in(top, at) else { continue };
        let stitch = top[k].distance(top[if k + 1 < top.len() { k + 1 } else { k - 1 }]);
        let reach = ON_TOP + strips.saturating_sub(1) as f64 * stitch;
        if far <= reach && best.is_none_or(|(least, _)| far < least - 1e-6) {
            best = Some((far, i));
        }
    }
    best.map(|(_, i)| i)
}

/// Whether needle points end near enough a place for what's sewn to be
/// left as it is: within [`NEAR`] of it.
pub(super) fn ends_near(points: &[Point], end: Point) -> bool {
    points.last().is_some_and(|last| last.distance(end) <= NEAR)
}

/// A column sewn as it's written, but for its top ending at its needle
/// point nearest `end` (see the module): its needle points, and the
/// layer each is in. None, where it ends there as it is, or within a hop
/// of as near.
pub(super) fn top_ending(piece: &Piece, end: Point) -> Option<(Vec<Point>, Vec<Layer>)> {
    let top = top_of(piece)?;
    let last = top.len() - 1;
    let (k, far) = nearest_in(top, end)?;
    if k == last || top[last].distance(end) <= far + HOP {
        return None;
    }
    if open(top) {
        return in_two(piece, k, None);
    }
    let under = &piece.points[..piece.underlay];
    let carried = down_the_middle(top, top[k], k, last, top[last]);
    let mut points: Vec<Point> = Vec::with_capacity(piece.points.len() + carried.len() + 1);
    let mut layers: Vec<Layer> = Vec::with_capacity(points.capacity());
    points.extend(under);
    layers.resize(points.len(), Layer::Underlay);
    points.extend(&top[..=k]);
    layers.resize(points.len(), Layer::Top);
    points.extend(carried);
    layers.resize(points.len(), Layer::Travel);
    points.extend(top[k..].iter().rev());
    layers.resize(points.len(), Layer::Top);
    Some((points, layers))
}

/// The needle points that bring the thread from `start`, a place on a
/// column, to the column's first needle point as it's written, down its
/// middle and under its top: of a closed column, the shorter way round.
/// None, where the place isn't on it, and of an open one, which would
/// leave the thread in sight.
pub(super) fn under_top(piece: &Piece, start: Point) -> Option<Vec<Point>> {
    let top = top_of(piece)?;
    let first = piece.points[0];
    let (from, far) = nearest_in(top, start)?;
    if far > ON_TOP || open(top) {
        return None;
    }
    let (to, _) = nearest_in(top, first)?;
    let last = top.len() - 1;
    let direct = down_the_middle(top, start, from, to, first);
    // (Round by where its top begins and ends, of one that comes back
    // to where it began.)
    let closed = piece.ends == Ends::Fixed && top[0].distance(top[last]) <= top[0].distance(top[1]) + HOP;
    if !closed {
        return Some(direct);
    }
    let (out, back) = if from <= to { (0, last) } else { (last, 0) };
    let mut round = vec![start];
    round.extend(down_the_middle(top, start, from, out, middle(top, out)));
    round.extend(down_the_middle(top, middle(top, out), back, to, first));
    let length = |way: &[Point]| polyline::length(way) + way.last().map_or(0.0, |at| at.distance(first));
    let direct_length = start.distance(*direct.first().unwrap_or(&first)) + length(&direct);
    if length(&round) < direct_length - 1e-6 {
        Some(round[1..].to_vec())
    } else {
        Some(direct)
    }
}

/// How long the middle of a column is, by its top.
fn length_of(top: &[Point]) -> f64 {
    polyline::length(&middle_line(top, 0, top.len() - 1))
}

/// Whether a column's top is open: its stitches further apart than a
/// thread is wide, and what's under them in sight between them.
pub(super) fn open(top: &[Point]) -> bool {
    let rows = (1..top.len()).filter(|i| turns(top, *i)).count();
    length_of(top) > OPEN * rows as f64
}

/// An open column sewn in two parts, to end at needle point `k` of its
/// top (not its last): its line of underlay from the middle of the
/// stitch after that one out to where its top begins, the top as far
/// as `k`, the rest of the underlay from there out to the other end,
/// and the rest of the top back; `begun`: the needle point of that
/// stitch it's begun at, of one told to start there, the thread from it
/// to the underlay under that stitch. None, where its underlay isn't
/// one line down its middle from where its top ends to where it
/// begins.
fn in_two(piece: &Piece, k: usize, begun: Option<usize>) -> Option<(Vec<Point>, Vec<Layer>)> {
    let top = top_of(piece)?;
    let under = &piece.points[..piece.underlay];
    let (first, last) = (*under.first()?, *under.last()?);
    let at = top[k].midpoint(top[k + 1]);
    let near = polyline::nearest(under, at)?;
    let one_line = polyline::length(under) <= 1.2 * length_of(top) + HOP
        && last.distance(top[0]) < first.distance(top[0])
        && near.distance <= ON_MIDDLE;
    if !one_line {
        return None;
    }
    let mut points: Vec<Point> = Vec::with_capacity(piece.points.len() + 3);
    let mut layers: Vec<Layer> = Vec::with_capacity(points.capacity());
    points.extend(begun.map(|i| top[i]));
    points.push(at);
    points.extend(&under[near.segment + 1..]);
    layers.resize(points.len(), Layer::Underlay);
    points.extend(&top[..=k]);
    layers.resize(points.len(), Layer::Top);
    points.push(at);
    points.extend(under[..=near.segment].iter().rev());
    layers.resize(points.len(), Layer::Underlay);
    points.extend(top[k..].iter().rev());
    layers.resize(points.len(), Layer::Top);
    Some((points, layers))
}

/// An open column begun at the needle point of its top nearest `start`,
/// a place on it, and sewn in two parts from there (see [`in_two`]): it
/// ends where it began. None of a column that isn't open, or whose
/// underlay isn't one line down its middle.
pub(super) fn open_from(piece: &Piece, start: Point) -> Option<(Vec<Point>, Vec<Layer>)> {
    let top = top_of(piece)?;
    let (k, far) = nearest_in(top, start)?;
    if far > ON_TOP || !open(top) {
        return None;
    }
    in_two(piece, k.min(top.len() - 2), Some(k))
}
