//! A satin column sewn between two sides, cut across it: by the
//! scissors where they're pointed, and by the eraser where it's rubbed
//! out from one side to the other.
//!
//! The cut goes from a place on one side to the place facing it on the
//! other, as the column's stitches lie there (its rungs say which places
//! face each other, and between them the sides are matched in
//! proportion), so both sides are cut at once and each piece is a
//! column between two sides still, sewn as that stretch of it was. Its
//! sides keep the curves they had. A rung goes with the piece it's
//! across; one at a cut, or so near it that the piece's end says what it
//! said, goes. A ring of a column is opened where it's cut.

use super::design::{Carry, Object};
use super::erase::Eraser;
use super::stitch::{SatinColumn, Stitch};
use crate::geom::{
    Area, FLATTEN_TOLERANCE, FillRule, Path, Place, Point, Rect, Subpath, polyline, segment_intersection,
};
use crate::stitch::satin::{Rails, crossing};

/// How finely a side's curves are taken to find places on it, mm.
const FINE: f64 = 0.1;
/// A rung (or a join kept with the satin) this near a cut, mm along
/// either side, is at it: the pieces' ends say what it said, which
/// places face each other there, and it goes.
pub const AT_THE_CUT: f64 = 0.1;
/// The shortest piece the scissors cut off a column, mm along it.
const SHORTEST: f64 = 0.1;
/// Less than this rubbed out along a column, mm, is nothing rubbed out.
const SLIGHT: f64 = 0.05;
/// A join set by hand on a shape is left where it was where the edge of
/// what's left of the shape is no further in than this, mm (the edge is
/// in straight pieces, near the outline it was).
const JOIN_EDGE: f64 = 0.05;
/// A join shorter than this, mm, cuts nothing (see
/// [`crate::stitch::columns`]).
const JOIN_LEAST: f64 = 0.1;

/// Where a satin column between two sides is cut across: a place on
/// each of its sides, the two facing each other as its stitches lie
/// there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Across {
    /// How far along the column, mm, as its stitches are counted along
    /// it (along the longer of its sides, bend by bend).
    pub along: f64,
    /// The places on its first side and on its second (its path's first
    /// two lines).
    pub places: [Place; 2],
    /// The points there: the cut is the line from one to the other.
    pub ends: [Point; 2],
}

impl Across {
    /// The middle of the cut.
    pub fn middle(&self) -> Point {
        self.ends[0].lerp(self.ends[1], 0.5)
    }
}

/// A side of the column in straight pieces, as it's sewn along, with
/// where each point is on the side as it's drawn: its segment and how
/// far through it, as one number (`segment + t`).
struct Laid {
    at: Vec<f64>,
    along: Vec<f64>,
    /// Its segments all the way round.
    segments: usize,
    closed: bool,
}

impl Laid {
    /// The place `along` (mm) along the side as it's laid.
    fn place(&self, along: f64) -> Place {
        let n = self.at.len();
        let hi = self.along.partition_point(|&a| a < along).clamp(1, n.max(2) - 1);
        let (a0, a1) = (self.along[hi - 1], self.along[hi]);
        let share = if a1 - a0 > 1e-12 {
            ((along - a0) / (a1 - a0)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (s0, mut s1) = (self.at[hi - 1], self.at[hi]);
        let round = self.segments as f64;
        // (Round a ring, the shorter way between two points.)
        if self.closed && (s1 - s0).abs() > round / 2.0 {
            s1 += if s1 < s0 { round } else { -round };
        }
        let mut s = s0 + (s1 - s0) * share;
        if self.closed {
            s = s.rem_euclid(round);
        }
        let s = s.clamp(0.0, round);
        let segment = (s.floor() as usize).min(self.segments.saturating_sub(1));
        Place {
            segment,
            t: (s - segment as f64).clamp(0.0, 1.0),
        }
    }
}

/// A satin column between two sides as it's cut: its sides as they're
/// drawn, and laid as it's sewn between them.
struct Cutting<'a> {
    object: &'a Object,
    sides: [&'a Subpath; 2],
    laid: [Laid; 2],
    /// The second side is laid the other way from how it's drawn.
    turned: bool,
    rails: Rails,
}

impl<'a> Cutting<'a> {
    /// The column, where it's one between two sides that can be cut.
    fn of(object: &'a Object) -> Option<Cutting<'a>> {
        if !object.is_column() {
            return None;
        }
        let sides = [&object.path.subpaths[0], &object.path.subpaths[1]];
        let closed = sides[0].closed && sides[1].closed;
        if sides[0].closed != sides[1].closed {
            return None;
        }
        let laid = |side: &Subpath| {
            let mut placed = side.placed(FINE);
            placed.dedup_by(|b, a| a.0.distance(b.0) < 1e-9);
            let points: Vec<Point> = placed.iter().map(|(p, _)| *p).collect();
            let at: Vec<f64> = placed.iter().map(|(_, place)| place.segment as f64 + place.t).collect();
            (points, at)
        };
        let ((mut a, mut at_a), (mut b, mut at_b)) = (laid(sides[0]), laid(sides[1]));
        if a.len() < 2 || b.len() < 2 {
            return None;
        }
        // The second the same way round as the first, as the column is
        // sewn (see `Rails::from_pair`).
        let turned = if closed {
            for (points, at) in [(&mut a, &mut at_a), (&mut b, &mut at_b)] {
                if points.len() > 2 && points[0].distance(points[points.len() - 1]) < 1e-9 {
                    points.pop();
                    at.pop();
                }
            }
            if a.len() < 3 || b.len() < 3 {
                return None;
            }
            let turned = (polyline::signed_area(&a) > 0.0) != (polyline::signed_area(&b) > 0.0);
            if turned {
                b.reverse();
                at_b.reverse();
            }
            let near = (0..b.len())
                .min_by(|&i, &j| a[0].distance(b[i]).total_cmp(&a[0].distance(b[j])))
                .unwrap_or(0);
            b.rotate_left(near);
            at_b.rotate_left(near);
            a.push(a[0]);
            at_a.push(at_a[0]);
            b.push(b[0]);
            at_b.push(at_b[0]);
            turned
        } else {
            let (a0, a1, b0, b1) = (a[0], a[a.len() - 1], b[0], b[b.len() - 1]);
            let turned = a0.distance(b1) + a1.distance(b0) < a0.distance(b0) + a1.distance(b1);
            if turned {
                b.reverse();
                at_b.reverse();
            }
            turned
        };
        let measured = |points: &[Point]| -> Vec<f64> {
            let mut along = Vec::with_capacity(points.len());
            let mut sum = 0.0;
            for (i, p) in points.iter().enumerate() {
                if i > 0 {
                    sum += points[i - 1].distance(*p);
                }
                along.push(sum);
            }
            along
        };
        let laid = [
            Laid {
                along: measured(&a),
                at: at_a,
                segments: sides[0].round_len(),
                closed,
            },
            Laid {
                along: measured(&b),
                at: at_b,
                segments: sides[1].round_len(),
                closed,
            },
        ];
        let rungs: Vec<Vec<Point>> = (object.path.subpaths[2..].iter())
            .map(|rung| rung.flatten(FLATTEN_TOLERANCE))
            .collect();
        let rails = Rails {
            a,
            b,
            closed,
            sync: Vec::new(),
            straight: Vec::new(),
        }
        .with_rungs(&rungs);
        (rails.span() > SHORTEST).then_some(Cutting {
            object,
            sides,
            laid,
            turned,
            rails,
        })
    }

    /// How long the column is, as its stitches are counted along it.
    fn long(&self) -> f64 {
        self.rails.span()
    }

    /// Where it's cut across `along` it.
    fn across(&self, along: f64) -> Across {
        let (_, on) = self.rails.facing_at(along);
        let places = [self.laid[0].place(on[0]), self.laid[1].place(on[1])];
        let end = |k: usize| self.sides[k].point_at(places[k]).unwrap_or(self.sides[k].start);
        Across {
            along,
            places,
            ends: [end(0), end(1)],
        }
    }

    /// Where along it `p` is nearest, and how far off it (nothing,
    /// between its sides).
    fn near(&self, p: Point) -> (f64, f64) {
        let (at, off) = self.rails.along(p);
        // (Found along its middle every half millimetre: closed in on.)
        let far = |u: f64| self.rails.middle_at(u).distance(p);
        let (mut lo, mut hi) = ((at - 0.6).max(0.0), (at + 0.6).min(self.long()));
        for _ in 0..40 {
            let (a, b) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
            if far(a) <= far(b) {
                hi = b;
            } else {
                lo = a;
            }
        }
        let refined = (lo + hi) / 2.0;
        (if far(refined) <= far(at) { refined } else { at }, off)
    }

    /// The column in the pieces it's kept in, each from one place along
    /// it to another (round a ring, past its start where the second
    /// comes before the first; from a place round to itself, all of it,
    /// opened there): each a column between two sides still, sewn as
    /// that stretch of it was, with the rungs across it.
    fn pieces(&self, kept: &[(f64, f64)]) -> Vec<Object> {
        let closed = self.rails.closed;
        let lines = |paths: &[Path]| -> Vec<Vec<Point>> {
            (paths.iter())
                .map(|path| {
                    path.subpaths
                        .first()
                        .map_or_else(Vec::new, |line| line.flatten(FLATTEN_TOLERANCE))
                })
                .collect()
        };
        let rungs: Vec<Path> = (self.object.path.subpaths[2..].iter())
            .map(|rung| Path {
                subpaths: vec![rung.clone()],
            })
            .collect();
        let joins = match &self.object.stitch {
            Stitch::Satin(satin) => satin.joins.clone(),
            _ => Vec::new(),
        };
        let (rung_lines, join_lines) = (lines(&rungs), lines(&joins));
        let (long_a, long_b) = (polyline::length(&self.rails.a), polyline::length(&self.rails.b));
        (kept.iter())
            .map(|&(from, to)| {
                let (first, last) = (self.across(from), self.across(to));
                let whole = closed && (to - from).abs() < 1e-12;
                let side = |k: usize| -> Subpath {
                    let side = self.sides[k];
                    let turned = k == 1 && self.turned;
                    let line = match (whole, turned) {
                        (true, _) => side.split_at(first.places[k]).swap_remove(0),
                        (false, false) => side.stretch(first.places[k], last.places[k]),
                        (false, true) => side.stretch(last.places[k], first.places[k]),
                    };
                    if turned { line.reversed() } else { line }
                };
                let (on_first, on_last) = (self.rails.facing_at(from).1, self.rails.facing_at(to).1);
                let within = |x: f64, k: usize| {
                    let long = if k == 0 { long_a } else { long_b };
                    inside(x, on_first[k], on_last[k], long, closed)
                };
                // A line across it is the piece's where it's across the
                // piece, short of its ends.
                let keeps = |line: &Vec<Point>| match (crossing(&self.rails.a, line), crossing(&self.rails.b, line)) {
                    (Some(a), Some(b)) => within(a, 0) && within(b, 1),
                    (Some(a), None) => within(a, 0),
                    (None, Some(b)) => within(b, 1),
                    (None, None) => {
                        let middle = line.first().zip(line.last()).map(|(a, b)| a.lerp(*b, 0.5));
                        middle.is_some_and(|p| inside(self.near(p).0, from, to, self.long(), closed))
                    }
                };
                let mut path = Path {
                    subpaths: vec![side(0), side(1)],
                };
                for (rung, line) in rungs.iter().zip(&rung_lines) {
                    if keeps(line) {
                        path.subpaths.extend(rung.subpaths.iter().cloned());
                    }
                }
                let mut piece = Object {
                    path,
                    ..self.object.clone()
                };
                if let Stitch::Satin(satin) = &mut piece.stitch {
                    satin.joins = (joins.iter().zip(&join_lines))
                        .filter(|(_, line)| keeps(line))
                        .map(|(join, _)| join.clone())
                        .collect();
                }
                piece
            })
            .collect()
    }
}

/// Whether `x` is between `from` and `to` along a side `long` mm long,
/// short of both by [`AT_THE_CUT`]: round a ring, past its start where
/// `to` comes first, and all the way round from `from` to itself.
fn inside(x: f64, from: f64, to: f64, long: f64, closed: bool) -> bool {
    if !closed || to > from + 1e-12 {
        return x > from + AT_THE_CUT && x < to - AT_THE_CUT;
    }
    let x = if x < from { x + long } else { x };
    x > from + AT_THE_CUT && x < to + long - AT_THE_CUT
}

impl Object {
    /// Whether it's a satin column sewn between two sides
    /// ([`SatinColumn::Rails`]) with both of them there: cut across by
    /// the scissors and the eraser, both sides at once.
    pub fn is_column(&self) -> bool {
        let between = matches!(&self.stitch, Stitch::Satin(satin) if satin.column == SatinColumn::Rails);
        let sides = self
            .path
            .subpaths
            .get(..2)
            .is_some_and(|sides| sides.iter().all(|side| !side.segments.is_empty()));
        between && sides && self.lettering.is_none()
    }

    /// Where scissors at `at` would cut the column across, no further
    /// than `reach` off it (anywhere between its sides is on it), and
    /// how far off it that is. Nowhere, at an end of it, where there's
    /// nothing to cut off.
    pub(super) fn across_near(&self, at: Point, reach: f64) -> Option<(Across, f64)> {
        let cutting = Cutting::of(self)?;
        let (along, off) = cutting.near(at);
        if off > reach {
            return None;
        }
        let long = cutting.long();
        if !cutting.rails.closed && (along < SHORTEST || along > long - SHORTEST) {
            return None;
        }
        Some((cutting.across(along), off))
    }

    /// The column cut across `along` it (see [`Across::along`]). A ring
    /// is opened there: the same object, its sides beginning and ending
    /// at the cut. An open one is in two, each a column of its own: the
    /// second is sewn straight after the first, with the thread not cut
    /// between them, and what was asked for after the column comes after
    /// the second (as the scissors cut a line). None, where it isn't a
    /// column or a piece would be next to nothing.
    pub fn cut_across(&self, along: f64) -> Option<Vec<Object>> {
        let cutting = Cutting::of(self)?;
        if cutting.rails.closed {
            return Some(cutting.pieces(&[(along, along)]));
        }
        let long = cutting.long();
        if along < SHORTEST || along > long - SHORTEST {
            return None;
        }
        let [mut first, mut second] = <[Object; 2]>::try_from(cutting.pieces(&[(0.0, along), (along, long)])).ok()?;
        first.end = None;
        first.trim_after = false;
        first.stop_after = false;
        first.carry_after = Some(Carry::Jump);
        second.start = None;
        second.trim_before = false;
        Some(vec![first, second])
    }

    /// What `eraser` rubbed along `line` leaves of a column: None, where
    /// it didn't go right across it anywhere, from one side to the other
    /// (a rub that only grazes a side, or bites into it, leaves it as it
    /// is); and otherwise what's left of it either side of each stretch
    /// it went right across, a column each. Every stitch across it the
    /// eraser touched in such a stretch is gone, so each piece ends in a
    /// stitch the eraser didn't touch; a piece shorter than the eraser's
    /// `least` isn't kept.
    pub(super) fn column_rubbed(&self, line: &[Point], eraser: &Eraser) -> Option<Vec<Object>> {
        let cutting = Cutting::of(self)?;
        let (long, closed) = (cutting.long(), cutting.rails.closed);
        let reach = Rect::of(line).inflated(eraser.half());
        let step = eraser.step();
        let at = |u: f64| if closed { u.rem_euclid(long) } else { u.clamp(0.0, long) };
        // The stitch across it `u` along it, looked at every `step`, from
        // one side to the other (`ends`), or between them.
        let looks = |u: f64, ends: bool| -> Vec<Point> {
            let ([a, b], _) = cutting.rails.facing_at(at(u));
            let n = (a.distance(b) / step).ceil().max(1.0) as usize;
            let share = |k: usize| match ends {
                true => k as f64 / n as f64,
                false => (k as f64 + 0.5) / (n + 1) as f64,
            };
            (0..=n).map(|k| a.lerp(b, share(k))).collect()
        };
        let touched = |u: f64| -> bool {
            let ([a, b], _) = cutting.rails.facing_at(at(u));
            Rect::of(&[a, b]).intersects(&reach) && looks(u, true).into_iter().any(|p| eraser.over(line, p))
        };
        // The stretches of it the eraser touches.
        let n = (long / step).ceil().clamp(1.0, 1e6) as usize;
        let mut runs: Vec<(f64, f64)> = Vec::new();
        let (mut was, mut since) = (touched(0.0), 0.0);
        for k in 1..=n {
            let u = long * k as f64 / n as f64;
            let is = touched(u);
            if is != was {
                // Where between the two it changes.
                let (mut lo, mut hi) = (long * (k - 1) as f64 / n as f64, u);
                for _ in 0..30 {
                    let mid = (lo + hi) / 2.0;
                    if touched(mid) == was {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let edge = (lo + hi) / 2.0;
                if was {
                    runs.push((since, edge));
                } else {
                    since = edge;
                }
                was = is;
            }
        }
        if was {
            runs.push((since, long));
        }
        // Two nearer each other than a sliver are one; round a ring, so
        // are those either side of its start.
        let mut merged: Vec<(f64, f64)> = Vec::with_capacity(runs.len());
        for run in runs {
            match merged.last_mut() {
                Some(last) if run.0 - last.1 < SLIGHT => last.1 = run.1,
                _ => merged.push(run),
            }
        }
        let mut runs = merged;
        if closed && runs.len() > 1 && runs[0].0 <= 0.0 && runs[runs.len() - 1].1 >= long {
            let (from, _) = runs.pop()?;
            runs[0].0 = from - long;
        }
        // Whether it goes right across between `from` and `to`: what's
        // left of the column just before is no part of what's left of it
        // just after (with nothing left before or after, at an end, it
        // is).
        let rubbed = eraser.rubbed(line);
        let right_across = |from: f64, to: f64| -> bool {
            if closed && to - from >= long - SLIGHT {
                // (All the way round: where a stitch is wholly under it.)
                let wholly = |u: f64| looks(u, true).into_iter().all(|p| eraser.over(line, p));
                return (0..n).any(|k| wholly(long * k as f64 / n as f64));
            }
            let margin = SLIGHT / 2.0;
            let before = if !closed && from <= 0.0 { 1e-3 } else { from - margin };
            let after = if !closed && to >= long {
                long - 1e-3
            } else {
                to + margin
            };
            let (s0, s1) = (before - margin, after + margin);
            let (s0, s1) = if closed { (s0, s1) } else { (s0.max(0.0), s1.min(long)) };
            let count = ((s1 - s0) / FINE).ceil().max(2.0) as usize;
            let (mut a, mut b): (Vec<Point>, Vec<Point>) = (Vec::new(), Vec::new());
            for k in 0..=count {
                let ([p, q], _) = cutting.rails.facing_at(at(s0 + (s1 - s0) * k as f64 / count as f64));
                a.push(p);
                b.push(q);
            }
            a.extend(b.into_iter().rev());
            let left = Area::from_rings(&[a], FillRule::NonZero).difference(&rubbed);
            let pieces = |u: f64| -> Vec<usize> {
                (looks(u, false).into_iter())
                    .filter(|p| !eraser.over(line, *p))
                    .filter_map(|p| left.polygons.iter().position(|piece| piece.contains(p)))
                    .collect()
            };
            let (one, other) = (pieces(before), pieces(after));
            one.iter().all(|k| !other.contains(k))
        };
        let gone: Vec<(f64, f64)> = (runs.into_iter())
            .filter(|&(from, to)| to - from >= SLIGHT && right_across(from, to))
            .collect();
        if gone.is_empty() {
            return None;
        }
        // What's kept between them: round a ring, from the end of each
        // round to the start of the next.
        let mut kept: Vec<(f64, f64)> = Vec::with_capacity(gone.len() + 1);
        if closed {
            let m = gone.len();
            for k in 0..m {
                let next = if k + 1 == m { gone[0].0 + long } else { gone[k + 1].0 };
                kept.push((gone[k].1, next));
            }
        } else {
            let mut from = 0.0;
            for &(gap_from, gap_to) in &gone {
                kept.push((from, gap_from));
                from = gap_to;
            }
            kept.push((from, long));
        }
        let kept: Vec<(f64, f64)> = (kept.into_iter())
            .filter(|(from, to)| to - from >= eraser.least.max(SHORTEST))
            .map(|(from, to)| (at(from), at(to)))
            .collect();
        Some(cutting.pieces(&kept))
    }
}

/// A shape's joins set by hand that are across `area`, what's left of
/// it: each one whose middle is in it, brought in to where it leaves it
/// where an end was rubbed away. One rubbed out in the middle goes.
pub(super) fn joins_within(joins: &[Path], area: &Area) -> Vec<Path> {
    let edges: Vec<(Point, Point)> = (area.rings())
        .flat_map(|ring| (0..ring.len()).map(move |k| (ring[k], ring[(k + 1) % ring.len()])))
        .collect();
    // From the middle out toward an end: the first place it leaves.
    let out = |from: Point, to: Point| -> Point {
        let first = (edges.iter())
            .filter_map(|&(p, q)| segment_intersection(from, to, p, q).map(|(t, _)| t))
            .fold(1.0f64, f64::min);
        match (1.0 - first) * from.distance(to) > JOIN_EDGE {
            true => from.lerp(to, first),
            false => to,
        }
    };
    (joins.iter())
        .filter_map(|join| {
            let line = join.subpaths.first()?;
            let (a, b) = (line.start, line.end());
            let middle = a.lerp(b, 0.5);
            if !area.contains(middle) {
                return None;
            }
            let (a, b) = (out(middle, a), out(middle, b));
            (a.distance(b) >= JOIN_LEAST).then(|| match (a, b) == (line.start, line.end()) {
                true => join.clone(),
                false => Path::line(a, b),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::checks;
    use crate::geom::{Anchor, Path, Point, Subpath, polyline, pt};
    use crate::plan::plan;

    const NAVY: Color = Color::rgb(0x1d, 0x2f, 0x5f);

    fn at(x: f64, y: f64) -> Anchor {
        Anchor {
            at: pt(x, y),
            corner: false,
        }
    }

    /// The satin the columns are sewn with: settings of its own, to be
    /// seen kept.
    fn satin() -> SatinStitch {
        SatinStitch {
            spacing: Some(0.45),
            pull: Some(0.2),
            ..SatinStitch::of_width(4.0)
        }
    }

    /// A column 4 mm wide along x from -20 to 20, placed with the
    /// Satin Column tool: a pair every 10 mm, so a rung across it at
    /// -10, 0 and 10.
    fn straight() -> Object {
        let pairs: Vec<[Anchor; 2]> = (0..5)
            .map(|i| {
                let x = -20.0 + i as f64 * 10.0;
                [at(x, -2.0), at(x, 2.0)]
            })
            .collect();
        Object::column(&pairs, satin(), NAVY).unwrap().named("Column")
    }

    /// A column between two drawn sides, with lines across it after
    /// them.
    fn between(sides: [Path; 2], rungs: &[(Point, Point)]) -> Object {
        let mut path = Path::new();
        for side in sides {
            path.subpaths.extend(side.subpaths);
        }
        for &(a, b) in rungs {
            path.subpaths.extend(Path::line(a, b).subpaths);
        }
        Object::new(path, Stitch::Satin(SatinStitch::between_rails()), NAVY)
    }

    /// A ring of a column, between rounds of 10 and 14 mm; the second
    /// drawn the other way round, where it's `turned`.
    fn ring(turned: bool) -> Object {
        let outer = Path::circle(Point::ZERO, 14.0);
        let outer = match turned {
            true => Path {
                subpaths: vec![outer.subpaths[0].reversed()],
            },
            false => outer,
        };
        between([Path::circle(Point::ZERO, 10.0), outer], &[])
    }

    fn side(object: &Object, k: usize) -> &Subpath {
        &object.path.subpaths[k]
    }

    fn ends(line: &Subpath) -> (Point, Point) {
        (line.start, line.end())
    }

    /// Where along x the object's rungs (its lines after its two
    /// sides) cross its middle.
    fn rungs(object: &Object) -> Vec<f64> {
        (object.path.subpaths[2..].iter())
            .map(|rung| rung.start.lerp(rung.end(), 0.5).x)
            .map(|x| (x * 1000.0).round() / 1000.0)
            .collect()
    }

    /// From least to most x a line of the object reaches.
    fn reach(line: &Subpath) -> (f64, f64) {
        let points = line.flatten(0.01);
        let xs = points.iter().map(|p| p.x);
        (
            xs.clone().fold(f64::INFINITY, f64::min),
            xs.fold(f64::NEG_INFINITY, f64::max),
        )
    }

    fn near(a: Point, b: Point, within: f64) -> bool {
        a.distance(b) <= within
    }

    /// A column still: a satin between two sides, as `was` is sewn.
    fn as_was(piece: &Object, was: &Object) {
        assert_eq!(piece.stitch, was.stitch, "{}", piece.name);
        assert_eq!((piece.thread, piece.name.as_str()), (was.thread, was.name.as_str()));
        assert!(piece.path.subpaths.len() >= 2);
        assert!(!side(piece, 0).closed && !side(piece, 1).closed);
    }

    /// The design sewn with nothing for the plan or the checks to say.
    fn clean(design: &Design) -> usize {
        let sewn = plan(design);
        assert!(sewn.notes.is_empty(), "{:?}", sewn.notes);
        let issues = checks::check(design, &sewn);
        assert!(issues.is_empty(), "{issues:?}");
        assert!(sewn.stitch_count() > 0);
        sewn.stitch_count()
    }

    /// About as many stitches as `was`: a tenth either way.
    fn about(now: usize, was: usize) {
        let (now, was) = (now as f64, was as f64);
        assert!((now - was).abs() <= was * 0.1, "{now} stitches for {was}");
    }

    #[test]
    fn the_scissors_cut_a_column_across_into_two_columns_sewn_as_it_was() {
        let mut design = Design::new("cut");
        let mut whole = straight();
        (whole.trim_after, whole.stop_after) = (true, true);
        let id = design.add(whole.clone());
        let after = design.add(Object::new(
            Path::line(pt(-20.0, 20.0), pt(20.0, 20.0)),
            Stitch::Run(RunStitch::default()),
            NAVY,
        ));
        let was = clean(&design);
        // Pointed at anywhere along it, between its sides or by one.
        let snip = design
            .snip_at(pt(5.0, 1.2), 1.0, &[])
            .expect("the column is cut where it's pointed at");
        assert_eq!(snip.object, id);
        assert!(near(snip.at, pt(5.0, 0.0), 0.05), "{snip:?}");
        assert_eq!(design.snip_at(pt(5.0, 2.8), 1.0, &[]).map(|s| s.object), Some(id));
        // Where it's cut: a line across it, from one side to the other,
        // as its stitches lie there. (A line has none.)
        let across = snip.across.expect("a line across the column");
        assert!(near(across.ends[0], pt(5.0, -2.0), 0.05) && near(across.ends[1], pt(5.0, 2.0), 0.05));
        assert!(near(snip.at, across.ends[0].lerp(across.ends[1], 0.5), 1e-9));
        assert_eq!(design.snip_at(pt(0.0, 20.3), 1.0, &[]).map(|s| s.across), Some(None));
        let pieces = design.snip(&snip).unwrap();
        assert_eq!((pieces.len(), pieces[0]), (2, id));
        // In its place in the order, before what came after it.
        let order: Vec<ObjectId> = design.objects.iter().map(|o| o.id).collect();
        assert_eq!(order, [pieces[0], pieces[1], after]);
        let (first, second) = (design.object(pieces[0]).unwrap(), design.object(pieces[1]).unwrap());
        as_was(first, &whole);
        as_was(second, &whole);
        // Both sides cut at the same place, across it: each piece's
        // sides end where the other's begin.
        let cut = [pt(5.0, -2.0), pt(5.0, 2.0)];
        for k in 0..2 {
            let ((a, b), (c, d)) = (ends(side(first, k)), ends(side(second, k)));
            assert!(
                near(a, pt(-20.0, cut[k].y), 1e-6) && near(b, cut[k], 0.05),
                "{a:?} {b:?}"
            );
            assert!(
                near(c, cut[k], 0.05) && near(d, pt(20.0, cut[k].y), 1e-6),
                "{c:?} {d:?}"
            );
            assert!(near(b, c, 1e-9) && near(b, across.ends[k], 1e-9));
        }
        // Each with the rungs it has.
        assert_eq!((rungs(first), rungs(second)), (vec![-10.0, 0.0], vec![10.0]));
        // The second sewn straight after the first, and what was asked
        // for after it after the second.
        assert_eq!(first.carry_after, Some(Carry::Jump));
        assert!(!first.trim_after && !first.stop_after && second.trim_after && second.stop_after);
        about(clean(&design), was);
    }

    #[test]
    fn a_column_is_cut_the_way_its_stitches_lie_there_whichever_way_its_sides_go() {
        // Its second side drawn from the other end.
        let sides = [
            Path::line(pt(-20.0, -2.0), pt(20.0, -2.0)),
            Path::line(pt(20.0, 2.0), pt(-20.0, 2.0)),
        ];
        let mut design = Design::new("cut");
        design.add(between(sides, &[]));
        let was = clean(&design);
        let snip = design.snip_at(pt(0.0, 0.5), 1.0, &[]).unwrap();
        let pieces = design.snip(&snip).unwrap();
        let (first, second) = (design.object(pieces[0]).unwrap(), design.object(pieces[1]).unwrap());
        for k in 0..2 {
            let ((a0, a1), (b0, b1)) = (reach(side(first, k)), reach(side(second, k)));
            assert!((a0 + 20.0).abs() < 1e-6 && a1.abs() < 0.05, "{k}: {a0} {a1}");
            assert!(b0.abs() < 0.05 && (b1 - 20.0).abs() < 1e-6, "{k}: {b0} {b1}");
        }
        about(clean(&design), was);

        // Round an arch, it's cut along a radius, as a rung there lies.
        let pairs: Vec<[Anchor; 2]> = (0..7)
            .map(|i| {
                let turn = std::f64::consts::PI * (1.0 + i as f64 / 6.0);
                let way = Point::from_angle(turn);
                let (inner, outer) = (way * 26.0, way * 30.0);
                [at(inner.x, inner.y + 20.0), at(outer.x, outer.y + 20.0)]
            })
            .collect();
        let mut design = Design::new("arch");
        design.add(Object::column(&pairs, satin(), NAVY).unwrap());
        let was = clean(&design);
        let middle = pt(0.0, 20.0);
        let pointed = middle + Point::from_angle(4.0).normalized() * 28.0;
        let snip = design.snip_at(pointed, 1.0, &[]).unwrap();
        let pieces = design.snip(&snip).unwrap();
        assert_eq!(pieces.len(), 2);
        let first = design.object(pieces[0]).unwrap();
        let (inner, outer) = (side(first, 0).end() - middle, side(first, 1).end() - middle);
        assert!((inner.angle() - 4.0 + std::f64::consts::TAU).abs() < 0.02, "{inner:?}");
        assert!((outer.angle() - 4.0 + std::f64::consts::TAU).abs() < 0.02, "{outer:?}");
        assert!((inner.length() - 26.0).abs() < 0.3 && (outer.length() - 30.0).abs() < 0.3);
        about(clean(&design), was);
    }

    #[test]
    fn its_rungs_go_with_the_pieces_theyre_in_and_one_at_the_cut_goes() {
        // Cut at a rung, or a whisker from it: the cut is across where it
        // is, and the pieces end there, so it's neither's.
        for x in [0.0, 0.04] {
            let mut design = Design::new("cut");
            design.add(straight());
            let snip = design.snip_at(pt(x, 0.5), 1.0, &[]).unwrap();
            let pieces = design.snip(&snip).unwrap();
            let (first, second) = (design.object(pieces[0]).unwrap(), design.object(pieces[1]).unwrap());
            assert_eq!((rungs(first), rungs(second)), (vec![-10.0], vec![10.0]), "{x}");
            clean(&design);
        }
        // Half a millimetre on, it's there still, in the first.
        let mut design = Design::new("cut");
        design.add(straight());
        let snip = design.snip_at(pt(0.5, 0.5), 1.0, &[]).unwrap();
        let pieces = design.snip(&snip).unwrap();
        assert_eq!(rungs(design.object(pieces[0]).unwrap()), [-10.0, 0.0]);
        assert_eq!(rungs(design.object(pieces[1]).unwrap()), [10.0]);

        // Cut through a slanted rung, the cut lies along it.
        let sides = [
            Path::line(pt(-20.0, -2.0), pt(20.0, -2.0)),
            Path::line(pt(-20.0, 2.0), pt(20.0, 2.0)),
        ];
        let mut design = Design::new("slant");
        design.add(between(sides, &[(pt(-1.3, -2.6), pt(1.3, 2.6))]));
        let snip = design.snip_at(pt(0.0, 0.0), 1.0, &[]).unwrap();
        let pieces = design.snip(&snip).unwrap();
        let first = design.object(pieces[0]).unwrap();
        assert!(
            near(side(first, 0).end(), pt(-1.0, -2.0), 0.05),
            "{:?}",
            side(first, 0).end()
        );
        assert!(
            near(side(first, 1).end(), pt(1.0, 2.0), 0.05),
            "{:?}",
            side(first, 1).end()
        );
        assert!(design.objects.iter().all(|piece| piece.path.subpaths.len() == 2));
        clean(&design);
    }

    #[test]
    fn a_ring_column_is_opened_where_its_cut_its_sides_going_round_the_same_way() {
        for turned in [false, true] {
            let mut design = Design::new("ring");
            let id = design.add(ring(turned));
            let was = clean(&design);
            let snip = design.snip_at(pt(0.0, 12.0), 1.0, &[]).unwrap();
            assert_eq!(design.snip(&snip).unwrap(), [id]);
            let opened = design.object(id).unwrap();
            for (k, radius) in [(0, 10.0), (1, 14.0)] {
                let (start, end) = ends(side(opened, k));
                assert!(!side(opened, k).closed, "{turned}");
                assert!(
                    near(start, pt(0.0, radius), 0.05) && near(end, start, 1e-9),
                    "{turned}: {start:?} {end:?}"
                );
            }
            // Each side all the way round, and both the same way.
            let round = |k: usize| polyline::signed_area(&side(opened, k).flatten(0.01));
            assert!(
                round(0).abs() > 300.0 && round(1).abs() > 600.0,
                "{} {}",
                round(0),
                round(1)
            );
            assert_eq!(round(0) > 0.0, round(1) > 0.0, "{turned}");
            about(clean(&design), was);
        }
    }

    #[test]
    fn the_eraser_takes_a_stretch_out_of_a_column_from_side_to_side() {
        let column = straight();
        // Across its middle: two columns, the stretch under it gone from
        // both sides, and the rung there with it.
        let cut = column
            .erased(&[pt(0.0, -8.0), pt(0.0, 8.0)], &Eraser::round(3.0))
            .expect("rubbed across");
        assert_eq!(cut.len(), 2);
        for piece in &cut {
            as_was(piece, &column);
        }
        for (k, y) in [(0, -2.0), (1, 2.0)] {
            let ((a, b), (c, d)) = (ends(side(&cut[0], k)), ends(side(&cut[1], k)));
            assert!(near(a, pt(-20.0, y), 1e-6) && near(b, pt(-1.5, y), 0.01), "{a:?} {b:?}");
            assert!(near(c, pt(1.5, y), 0.01) && near(d, pt(20.0, y), 1e-6), "{c:?} {d:?}");
        }
        assert_eq!((rungs(&cut[0]), rungs(&cut[1])), (vec![-10.0], vec![10.0]));

        // A dab wider than it goes right across it: every stitch it
        // touches is gone.
        let dabbed = column.erased(&[Point::ZERO], &Eraser::round(6.0)).unwrap();
        assert_eq!(dabbed.len(), 2);
        assert!(near(side(&dabbed[0], 0).end(), pt(-3.0, -2.0), 0.01));
        assert!(near(side(&dabbed[1], 1).start, pt(3.0, 2.0), 0.01));
        // Across it at a slant, narrower than it is wide: so too, from
        // the first stitch it touches to the last.
        let slanted = column
            .erased(&[pt(-6.0, -6.0), pt(6.0, 6.0)], &Eraser::round(1.0))
            .unwrap();
        assert_eq!(slanted.len(), 2);
        let reach = 0.5 * 2.0f64.sqrt();
        assert!(near(side(&slanted[0], 0).end(), pt(-2.0 - reach, -2.0), 0.01));
        assert!(near(side(&slanted[0], 1).end(), pt(-2.0 - reach, 2.0), 0.01));
        assert!(near(side(&slanted[1], 0).start, pt(2.0 + reach, -2.0), 0.01));
        // A square one, square across it.
        let squared = column
            .erased(&[pt(0.0, -8.0), pt(0.0, 8.0)], &Eraser::square(3.0))
            .unwrap();
        assert!(near(side(&squared[0], 1).end(), pt(-1.5, 2.0), 0.01));
        assert!(near(side(&squared[1], 0).start, pt(1.5, -2.0), 0.01));

        // Only grazing a side, biting into it from one side and back out,
        // a dab narrower than it, or along its middle: it's as it is.
        assert!(
            column
                .erased(&[pt(-15.0, -2.5), pt(15.0, -2.5)], &Eraser::round(2.0))
                .is_none()
        );
        let bite = [pt(-3.0, -5.0), pt(0.0, 1.0), pt(3.0, -5.0)];
        assert!(column.erased(&bite, &Eraser::round(1.0)).is_none());
        assert!(column.erased(&[pt(0.0, 1.0)], &Eraser::round(3.0)).is_none());
        assert!(
            column
                .erased(&[pt(-15.0, 0.0), pt(15.0, 0.0)], &Eraser::round(3.0))
                .is_none()
        );
        // Rubbed along it from its start: the rest of it, one column.
        let along = column
            .erased(&[pt(-25.0, 0.0), pt(-5.0, 0.0)], &Eraser::round(6.0))
            .unwrap();
        assert_eq!(along.len(), 1);
        assert!(near(side(&along[0], 0).start, pt(-2.0, -2.0), 0.01));
        assert_eq!(rungs(&along[0]), [0.0, 10.0]);
        // A bite out of its end, and not right across it: as it is.
        assert!(column.erased(&[pt(-20.0, -2.0)], &Eraser::round(2.0)).is_none());
        // Near an end, what's left past it is too short to keep.
        let eraser = Eraser {
            least: 1.0,
            ..Eraser::round(2.0)
        };
        let trimmed = column.erased(&[pt(18.5, -8.0), pt(18.5, 8.0)], &eraser).unwrap();
        assert_eq!(trimmed.len(), 1);
        assert!(near(side(&trimmed[0], 0).end(), pt(17.5, -2.0), 0.01));
        // All of it: nothing's left.
        assert_eq!(
            column.erased(&[pt(-25.0, 0.0), pt(25.0, 0.0)], &Eraser::round(6.0)),
            Some(Vec::new())
        );
    }

    #[test]
    fn a_column_rubbed_in_a_design_is_its_pieces_in_its_place_each_sewn_cleanly() {
        let mut design = Design::new("rubbed");
        let mut whole = straight();
        whole.trim_after = true;
        let id = design.add(whole.clone());
        let other = design.add(straight().named("Other"));
        design
            .object_mut(id)
            .unwrap()
            .transform(crate::geom::Transform::translate(pt(0.0, -12.0)));
        design
            .object_mut(other)
            .unwrap()
            .transform(crate::geom::Transform::translate(pt(0.0, 12.0)));
        let group = design.group(&[id, other], "pair").unwrap();
        let was = clean(&design);
        // Over the first alone, said, though it goes over both.
        let left = design
            .erase(&[pt(0.0, -20.0), pt(0.0, 20.0)], &Eraser::round(3.0), &[id])
            .unwrap();
        assert_eq!((left.len(), left[0]), (2, id));
        let names: Vec<&str> = design.objects.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(names, ["Column", "Column", "Other"]);
        assert_eq!(design.group_objects(group), [left[0], left[1], other]);
        assert_eq!(
            (design.objects.iter().map(|o| o.trim_after)).collect::<Vec<_>>(),
            [false, true, false]
        );
        about(clean(&design), was);
    }

    #[test]
    fn a_ring_column_rubbed_across_once_is_opened_and_twice_is_in_two() {
        let mut design = Design::new("ring");
        let id = design.add(ring(true));
        let was = clean(&design);
        let once = design
            .erase(&[pt(0.0, 5.0), pt(0.0, 20.0)], &Eraser::round(3.0), &[])
            .unwrap();
        assert_eq!(once, [id]);
        let opened = design.object(id).unwrap();
        for (k, radius) in [(0, 10.0), (1, 14.0)] {
            let (start, end) = ends(side(opened, k));
            assert!(!side(opened, k).closed);
            // From one side of the gap round to the other: as wide as the
            // eraser on the inside, and wider without, as the column's
            // stitches lie, from its middle out (each one it touched is
            // gone).
            let gap = 1.5 * radius / 10.0;
            assert!(
                (start.x.abs() - gap).abs() < 0.02 && (end.x.abs() - gap).abs() < 0.02,
                "{start:?} {end:?}"
            );
            assert!(start.y > radius - 1.0 && end.y > radius - 1.0 && start.x * end.x < 0.0);
        }
        about(clean(&design), was);

        let mut design = Design::new("ring");
        design.add(ring(false));
        let twice = design
            .erase(&[pt(0.0, -20.0), pt(0.0, 20.0)], &Eraser::round(3.0), &[])
            .unwrap();
        assert_eq!(twice.len(), 2);
        for piece in &design.objects {
            let (least, most) = reach(side(piece, 0));
            assert!(least > 1.45 || most < -1.45, "{least} {most}");
        }
        clean(&design);
    }

    /// A T, 3 mm strokes: a bar across the top and a stem down its middle.
    fn t() -> Path {
        Path::polyline(
            &[
                pt(0.0, 0.0),
                pt(24.0, 0.0),
                pt(24.0, 3.0),
                pt(13.5, 3.0),
                pt(13.5, 25.0),
                pt(10.5, 25.0),
                pt(10.5, 3.0),
                pt(0.0, 3.0),
            ],
            true,
        )
    }

    /// A T sewn in satin columns found in it, with a join set by hand
    /// part way down its stem.
    fn joined_t() -> (Design, ObjectId) {
        let mut design = Design::new("t");
        let satin = SatinStitch {
            column: SatinColumn::Auto,
            ..SatinStitch::of_width(3.0)
        };
        let id = design.add(Object::new(t(), Stitch::Satin(satin), NAVY));
        design
            .object_mut(id)
            .unwrap()
            .transform(crate::geom::Transform::translate(pt(-12.0, -12.0)));
        assert!(design.set_satin_joins(id, &[LOW]));
        (design, id)
    }

    const LOW: Join = (Point { x: -1.5, y: -5.0 }, Point { x: 1.5, y: -5.0 });

    /// What the checks tell of a design, each kind of thing where it is
    /// (to a tenth of a millimetre).
    fn told(design: &Design) -> Vec<(&'static str, Option<(i64, i64)>)> {
        let tenths = |p: Point| ((p.x * 10.0).round() as i64, (p.y * 10.0).round() as i64);
        (checks::check(design, &plan(design)).iter())
            .map(|issue| (issue.problem.kind(), issue.at.map(tenths)))
            .collect()
    }

    fn set(design: &Design, id: ObjectId) -> Vec<Join> {
        (design.satin_joins(id).unwrap().into_iter())
            .filter(|(_, by_hand)| *by_hand)
            .map(|(join, _)| join)
            .collect()
    }

    #[test]
    fn a_satin_shape_rubbed_in_two_keeps_each_join_set_by_hand_with_the_piece_its_in() {
        // Across its stem below the join: it's the top's, and the stem
        // below has none of it.
        let (mut design, id) = joined_t();
        // (Sewn so, it's thick where the stem meets the bar: nothing more
        // is told of it after.)
        let was = told(&design);
        assert_eq!(was, [("dense", Some((10, -90)))]);
        let left = design
            .erase(&[pt(-8.0, 4.0), pt(8.0, 4.0)], &Eraser::round(2.0), &[])
            .unwrap();
        assert_eq!((left.len(), left[0]), (2, id));
        assert_eq!(set(&design, left[0]), [LOW]);
        assert_eq!(set(&design, left[1]), []);
        // Where the stem meets the bar is found again in the top.
        let found = design.satin_joins(left[0]).unwrap();
        assert!(
            found.iter().any(|(join, by_hand)| !by_hand && join.0.y < -8.0),
            "{found:?}"
        );
        assert_eq!(told(&design), was);

        // Over the join: it goes with what's rubbed out.
        let (mut design, id) = joined_t();
        let left = design
            .erase(&[pt(-8.0, -5.0), pt(8.0, -5.0)], &Eraser::round(2.0), &[])
            .unwrap();
        assert_eq!((left.len(), left[0]), (2, id));
        assert!(left.iter().all(|piece| set(&design, *piece).is_empty()));

        // A bite out of the stem at one end of it: the join is brought in
        // to the bite's edge.
        let (mut design, id) = joined_t();
        design.erase(&[pt(-1.5, -5.0)], &Eraser::round(1.0), &[]).unwrap();
        let bitten = set(&design, id);
        assert_eq!(bitten.len(), 1);
        let ((a, b), (c, d)) = (bitten[0], LOW);
        assert!(
            near(a, pt(-1.0, -5.0), 0.05) && near(b, d, 1e-9),
            "{a:?} {b:?} for {c:?} {d:?}"
        );
    }
}
