//! Yarn laid round and round a shape: rings that follow its outline,
//! one inside the next, gone round one after another with a short step
//! across from each to the next.
//!
//! The first ring is half a row inside the outline; the rest are where
//! the shape's depth, counted in rows, is a row and a half, two and a
//! half and so on (see [`super::depth`]). Where the shape parts (a
//! letter's strokes, the two sides of a hole) a ring has more than one
//! ring inside it: the yarn then follows the part that goes deepest,
//! and steps in to each of the others on its way round, lays it whole
//! and steps back out. So a shape in one piece is one line of yarn.
//! The rings round a hole are stepped to from the ring beside them,
//! the nearest the hole last, so that none is reached across a row.

use super::depth::Depth;
use super::ways::{Chain, Ways};
use crate::geom::polyline::{self, Measured};
use crate::geom::{Area, FillRule, Point, Polygon};

/// A ring shorter all round than this many rows' gaps is laid whole;
/// a longer one stops a gap short of closing, where the yarn steps
/// across to the next.
const WHOLE: f64 = 3.0;
/// No more levels of rings than this are looked for.
const MOST: usize = 2000;

/// A part of the shape at one depth: the ring round it there, those
/// round the holes in it, and the parts a row further in. Rings have
/// no point repeated and all go the same way round.
struct Turn {
    ring: Vec<Point>,
    holes: Vec<Round>,
    inner: Vec<Turn>,
}

/// A ring round a hole (or round holes close together), with the
/// rings between it and the hole: those a row nearer the hole, which
/// it goes round. Each of them is stepped to from this one, the ring
/// beside it, so that no yarn is laid across a row to reach one.
struct Round {
    ring: Vec<Point>,
    within: Vec<Round>,
}

impl Round {
    fn encloses(&self, at: Point) -> bool {
        Polygon {
            outer: self.ring.clone(),
            holes: Vec::new(),
        }
        .encloses(at)
    }

    /// Takes a ring nearer a hole that this one goes round: under the
    /// nearest to it of those already here, or here. Gives it back
    /// where this one doesn't go round it.
    fn take(&mut self, nearer: Round) -> Result<(), Round> {
        if !self.encloses(nearer.ring[0]) {
            return Err(nearer);
        }
        let mut nearer = nearer;
        for round in &mut self.within {
            match round.take(nearer) {
                Ok(()) => return Ok(()),
                Err(back) => nearer = back,
            }
        }
        self.within.push(nearer);
        Ok(())
    }

    /// Lays it from its point nearest `from`, a gap short of closing
    /// unless it's a small one; and, on the way round, each ring
    /// nearer the hole from the place beside it.
    fn lay(&self, from: Point, gap: f64, pieces: &mut Vec<Vec<Point>>) {
        let round = nearly_round(&self.ring, from, gap);
        let measured = Measured::new(&round);
        let end = measured.length();
        let mut asides: Vec<(f64, &Round)> = (self.within.iter())
            .map(|nearer| (leaves(&round, &measured, &nearer.ring, end), nearer))
            .collect();
        asides.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut done = 0.0;
        for (at, nearer) in asides {
            if at > done {
                pieces.push(measured.slice(done, at));
            }
            nearer.lay(measured.at(at), gap, pieces);
            done = at;
        }
        if end > done {
            pieces.push(measured.slice(done, end));
        }
    }
}

/// How far along `round` (measured, and gone along no further than
/// `end`) the yarn leaves it for `other`: where the two are nearest.
fn leaves(round: &[Point], measured: &Measured, other: &[Point], end: f64) -> f64 {
    let mut best = (f64::INFINITY, 0.0);
    for &corner in other {
        if let Some(near) = polyline::nearest(round, corner).filter(|near| near.distance < best.0) {
            best = (near.distance, near.along);
        }
    }
    for (k, &corner) in round.iter().enumerate() {
        if let Some(near) = polyline::nearest(other, corner).filter(|near| near.distance < best.0) {
            best = (near.distance, measured.along(k));
        }
    }
    best.1.min(end)
}

/// A ring going the way every ring is laid.
fn turned(mut ring: Vec<Point>) -> Vec<Point> {
    if polyline::signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    ring
}

/// The first rows of `area`, half a row's `gap` inside its outline:
/// each a piece with its ring and the rings round its holes. A ring
/// with no more than a gap by a gap inside it is left out: there's no
/// room in it for a row a gap long.
pub(super) fn first_rows(area: &Area, gap: f64) -> Vec<Polygon> {
    let room = |ring: &[Point]| polyline::signed_area(ring).abs() > gap * gap;
    (area.offset(-gap / 2.0).polygons.into_iter())
        .filter(|piece| piece.outer.len() >= 3 && room(&piece.outer))
        .map(|mut piece| {
            piece.holes.retain(|hole| hole.len() >= 3 && room(hole));
            piece
        })
        .collect()
}

fn turn(piece: Polygon) -> Turn {
    let round = |hole: Vec<Point>| Round {
        ring: turned(hole),
        within: Vec::new(),
    };
    Turn {
        ring: turned(piece.outer),
        holes: piece.holes.into_iter().map(round).collect(),
        inner: Vec::new(),
    }
}

impl Turn {
    /// Takes a ring round a hole from the part this one is in, a row
    /// nearer the hole than its own: under the ring of its own, or of
    /// a part further in, that goes round it most closely. Gives it
    /// back where none does (a hole the part's rings don't reach).
    fn take(&mut self, nearer: Round) -> Result<(), Round> {
        let mut nearer = nearer;
        for part in &mut self.inner {
            match part.take(nearer) {
                Ok(()) => return Ok(()),
                Err(back) => nearer = back,
            }
        }
        for round in &mut self.holes {
            match round.take(nearer) {
                Ok(()) => return Ok(()),
                Err(back) => nearer = back,
            }
        }
        Err(nearer)
    }
}

/// The shape's rings, each under the one it's inside: its outermost
/// parts, with all that's further in.
fn turns(area: &Area, depth: &Depth, gap: f64) -> Vec<Turn> {
    let mut levels: Vec<Vec<Turn>> = vec![first_rows(area, gap).into_iter().map(turn).collect()];
    if levels[0].is_empty() {
        return Vec::new();
    }
    let deepest = depth.deepest();
    for level in 1..MOST {
        let at = (level as f64 + 0.5) * gap;
        if at >= deepest {
            break;
        }
        let rings: Vec<Vec<Point>> = (depth.rings_at(at).into_iter())
            .filter(|ring| polyline::signed_area(ring).abs() > gap * gap / 4.0)
            .collect();
        let found = Area::from_rings(&rings, FillRule::EvenOdd);
        if found.is_empty() {
            break;
        }
        levels.push(found.polygons.into_iter().map(turn).collect());
    }
    // From the deepest out, each part is put in the one that's round it.
    while levels.len() > 1 {
        let inner = levels.pop().unwrap_or_default();
        let Some(outer) = levels.last_mut() else { break };
        for part in inner {
            let at = part.ring[0];
            let round = |turn: &Turn| {
                Polygon {
                    outer: turn.ring.clone(),
                    holes: Vec::new(),
                }
                .encloses(at)
            };
            let size = |turn: &Turn| polyline::signed_area(&turn.ring).abs();
            let off = |turn: &Turn| polyline::nearest(&turn.ring, at).map_or(f64::INFINITY, |near| near.distance);
            let within = (0..outer.len())
                .filter(|&k| round(&outer[k]))
                .min_by(|&a, &b| size(&outer[a]).total_cmp(&size(&outer[b])))
                .or_else(|| (0..outer.len()).min_by(|&a, &b| off(&outer[a]).total_cmp(&off(&outer[b]))));
            if let Some(within) = within {
                // The rings round its holes a row nearer them are
                // beside the part's own, not beside the ring it's in.
                let mut part = part;
                let nearer = std::mem::take(&mut outer[within].holes);
                for round in nearer {
                    if let Err(round) = part.take(round) {
                        outer[within].holes.push(round);
                    }
                }
                outer[within].inner.push(part);
            }
        }
    }
    levels.pop().unwrap_or_default()
}

/// `ring` as a line that begins at its point nearest `from`, goes once
/// round and ends there.
fn round_from(ring: &[Point], from: Point) -> Vec<Point> {
    let shut = polyline::closed(ring);
    let Some(near) = polyline::nearest(&shut, from) else {
        return shut;
    };
    let mut round = vec![near.point];
    round.extend(&shut[near.segment + 1..shut.len() - 1]);
    round.extend(&shut[..=near.segment]);
    round.push(near.point);
    round.dedup_by(|next, last| next.distance(*last) < 1e-9);
    if round.len() < 2 {
        round.push(near.point);
    }
    round
}

/// A ring gone round from its point nearest `from`, short of closing
/// by a row's `gap` unless it's a small one.
fn nearly_round(ring: &[Point], from: Point, gap: f64) -> Vec<Point> {
    let round = round_from(ring, from);
    let measured = Measured::new(&round);
    let whole = measured.length();
    if whole < WHOLE * gap {
        round
    } else {
        measured.slice(0.0, whole - gap)
    }
}

impl Turn {
    /// The way in to the deepest of its parts: which part further in,
    /// at each depth; with how many depths that is and how much the
    /// innermost ring there has inside it (of two ways as deep, the
    /// one that ends in the bigger ring).
    fn way_in(&self) -> (Vec<usize>, f64) {
        let mut best: Option<(Vec<usize>, f64)> = None;
        for (k, part) in self.inner.iter().enumerate() {
            let (mut way, size) = part.way_in();
            way.insert(0, k);
            if best
                .as_ref()
                .is_none_or(|(deepest, most)| way.len() > deepest.len() || (way.len() == deepest.len() && size > *most))
            {
                best = Some((way, size));
            }
        }
        best.unwrap_or_else(|| (Vec::new(), polyline::signed_area(&self.ring).abs()))
    }

    /// The part `way` leads in to.
    fn innermost(&self, way: &[usize]) -> &Turn {
        match way.split_first() {
            Some((&first, rest)) => self.inner[first].innermost(rest),
            None => self,
        }
    }

    /// Lays this part and all that's in it, as pieces of yarn in the
    /// order they're sewn, from the point of its ring nearest `here`
    /// (which is left where the yarn ends).
    ///
    /// Its ring is gone round. On the way, at the place nearest each
    /// part further in that isn't on the way `inward`, and each hole,
    /// the yarn steps in, lays that whole and comes back to go on
    /// round. Going `inward` (the parts on the way to where the yarn
    /// is to end), the ring stops a gap short of closing and the yarn
    /// goes on in from there; the last ring of the way is closed. Not
    /// going inward, every part further in is laid on the way round,
    /// and the yarn ends beside where it began.
    fn lay(&self, here: &mut Point, inward: Option<&[usize]>, gap: f64, pieces: &mut Vec<Vec<Point>>) {
        let round = round_from(&self.ring, *here);
        let measured = Measured::new(&round);
        let whole = measured.length();
        let main = inward.and_then(|way| way.first().copied());
        let last = inward.is_some_and(<[usize]>::is_empty);
        let end = if last || whole < WHOLE * gap {
            whole
        } else {
            whole - gap
        };
        // Where along the ring each side trip leaves it.
        enum Aside<'t> {
            Part(&'t Turn),
            Hole(&'t Round),
        }
        let mut asides: Vec<(f64, Aside)> = Vec::new();
        for (k, part) in self.inner.iter().enumerate() {
            if Some(k) != main {
                asides.push((leaves(&round, &measured, &part.ring, end), Aside::Part(part)));
            }
        }
        for hole in &self.holes {
            asides.push((leaves(&round, &measured, &hole.ring, end), Aside::Hole(hole)));
        }
        asides.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut from = 0.0;
        for (at, aside) in asides {
            if at > from {
                pieces.push(measured.slice(from, at));
            }
            let mut there = measured.at(at);
            match aside {
                Aside::Part(part) => part.lay(&mut there, None, gap, pieces),
                Aside::Hole(hole) => hole.lay(there, gap, pieces),
            }
            from = at;
        }
        if end > from {
            pieces.push(measured.slice(from, end));
        }
        *here = measured.at(end);
        if let (Some(main), Some(way)) = (main, inward) {
            self.inner[main].lay(here, Some(&way[1..]), gap, pieces);
        }
    }
}

/// Lines of yarn that fill `area` round and round, rows `gap` apart:
/// from the outline in, or (`center`) the same yarn the other way,
/// from the middle out; or (`back`) part of the way round each ring
/// going in and the rest of it coming back out, ending on the point
/// it began at. One line for each piece of the shape that the yarn
/// can't be taken to inside it from the one before.
pub(super) fn spiral(area: &Area, gap: f64, center: bool, back: bool) -> Vec<Vec<Point>> {
    let Some(depth) = Depth::of(area, gap) else {
        return Vec::new();
    };
    let outermost = turns(area, &depth, gap);
    if outermost.is_empty() {
        return Vec::new();
    }
    let ways = Ways::of(area, gap).through(&depth);
    let mut chain = Chain::new(&ways, back);
    let mut left: Vec<&Turn> = outermost.iter().collect();
    while !left.is_empty() {
        // The nearest of what's left, from where the yarn is.
        let next = match chain.here() {
            Some(here) => {
                let off = |turn: &Turn| polyline::nearest(&turn.ring, here).map_or(f64::INFINITY, |near| near.distance);
                (0..left.len())
                    .min_by(|&a, &b| off(left[a]).total_cmp(&off(left[b])))
                    .unwrap_or(0)
            }
            None => 0,
        };
        let part = left.remove(next);
        let (way, _) = part.way_in();
        // It begins on its outermost ring beside where its innermost
        // is: each ring then begins and ends beside the one before.
        let innermost = &part.innermost(&way).ring;
        let middle = innermost.iter().fold(Point::ZERO, |sum, &p| sum + p) * (1.0 / innermost.len() as f64);
        let mut here = polyline::nearest(&polyline::closed(&part.ring), middle).map_or(part.ring[0], |near| near.point);
        let start = here;
        let mut pieces = Vec::new();
        part.lay(&mut here, (!back).then_some(&way[..]), gap, &mut pieces);
        for piece in &pieces {
            chain.along(piece);
        }
        if back {
            // (Its outermost ring is closed before the yarn goes on.)
            chain.to(start);
        }
    }
    let mut lines = chain.done();
    match (center, back) {
        (false, _) => {}
        (true, false) => {
            lines.reverse();
            lines.iter_mut().for_each(|line| line.reverse());
        }
        // Out and back from the middle: the same closed line, begun
        // (and ended) at its deepest point.
        (true, true) => {
            for line in &mut lines {
                if line.len() < 3 || line[0].distance(line[line.len() - 1]) > 1e-9 {
                    continue;
                }
                line.pop();
                let deepest = (0..line.len())
                    .max_by(|&a, &b| (depth.rows_at(line[a]).total_cmp(&depth.rows_at(line[b]))).then(b.cmp(&a)))
                    .unwrap_or(0);
                line.rotate_left(deepest);
                line.push(line[0]);
            }
        }
    }
    lines
}
