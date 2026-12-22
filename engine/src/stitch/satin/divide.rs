//! Columns divided at their sharp corners into straight pieces.
//!
//! Turned round a sharp corner, a column's stitches fan about the
//! inside of it: every stitch of the turn goes down in nearly the same
//! hole there, and the thread piles into a hard lump that can break a
//! needle. Divided, the column ends short of the corner and another
//! begins past it. Each keeps the stitch direction it came with, right
//! into the corner, and the two meet on a straight line: one piece
//! runs straight on to the outline, its inside edge continued past the
//! corner, and the other ends on that edge, a little under it. Where
//! that edge lies at a slant across the piece that ends, the piece
//! comes to a point along it: its stitches stay as they were and grow
//! shorter, and none turns to lie along the cut. Nothing is mitred: a
//! letter's stem runs whole to its end, and what leaves it ends on its
//! side.
//!
//! A corner is where the inside of the column turns sharply at a point
//! (or within a length small against the column's width: a corner drawn
//! as a tiny curve) and the outside goes round it. A bend the inside
//! takes its time over is a curve, and is left to turn.
//!
//! A column found in a shape has another kind of corner: where a stroke
//! butts against it, its side goes straight across that stroke's mouth,
//! and where that's a turn from the way the side came, the column
//! widens there into what is really the end of the other stroke (an
//! N's upright into the top of its diagonal, one arm of a V into the
//! foot of the other). Such a column is cut straight on from where its
//! side turned, and what's beyond the cut is given to the stroke that
//! butts there, which then runs on to a point against the cut with its
//! own stitch direction.
//!
//! What's a corner, which way it's cut and which piece runs through are
//! decided from the columns' points put on a grain of a 2048th of a
//! millimetre, so a column a hair larger or smaller, or worked out on
//! another system, is divided the same.

use super::{Column, Rails};
use crate::geom::polyline::Measured;
use crate::geom::{Point, segment_intersection};

/// The cosine of the least turn that's a corner (50 degrees).
const CORNER_COS: f64 = 0.642_787_609_686_539_4;
/// Where a column's side goes across the mouth of a stroke that butts
/// against it, the cosine of the least turn from the way it came that
/// the column is cut at (10 degrees).
const MOUTH_COS: f64 = 0.984_807_753_012_208;
/// Past a mouth, a side is back on the line it was on before it where
/// it's within this of it, mm.
const BACK_ON: f64 = 0.02;
/// And it comes back to it within this many times the mouth's length
/// along the side, or it isn't the same line it's on.
const DETOUR: f64 = 1.5;
/// A step of a side longer than this, mm, is across a mouth: along the
/// outline, a found column's points are a third of a millimetre apart.
const MOUTH_LEAST: f64 = 1.0;
/// Two pieces one of which is this many times as wide as the other are
/// of unlike widths: the wider runs through and the narrower ends on
/// it.
const UNLIKE: f64 = 1.27;
/// How near as far on two points of a piece's end are to be as far on,
/// mm: what the grain makes of a stretch that lies as the stitches do.
const LEVEL: f64 = 4.0 / GRAIN;
/// The shortest stretch of a piece's end, as far on all along, that's
/// a stretch and not one place, mm.
const LEVEL_LEAST: f64 = 0.1;
/// How much longer one of two pieces as wide is than the other for it
/// to be the one that runs through: by more than what the same corner
/// measures turned on the cloth, on the grain.
const LONGER: f64 = 1.02;
/// How far a piece that ends on another's side runs on under it, mm: a
/// row of its own stitches there, so that no cloth shows between the
/// two when the thread pulls them apart. And no further than this share
/// of the other's width.
const CAP_OVER: f64 = 0.4;
const CAP_OVER_SHARE: f64 = 0.4;
/// Where neither piece of a corner can run through (its inside edge
/// continued doesn't come to the outside between the two), the two end
/// on the line from the inside of the corner to the outside, and each
/// runs on this far past it at the outside, mm.
const MITRE_OVER: f64 = 0.3;
/// A piece's point stops where it's this narrow, mm: stitches shorter
/// than that are only holes.
const TIP: f64 = 0.5;
/// A stretch of a piece's edge is its end, and no side of it, where
/// it's within this of the way the piece's stitches lie (the cosine of
/// 35 degrees); and the stitches turn to lie along it over this many
/// times its length.
const END_COS: f64 = 0.819_152_044_288_991_8;
const TURN: f64 = 1.5;
/// And it's an end where it's no longer than this many times the piece
/// is wide: longer, it's a side the piece runs along.
const END_MOST: f64 = 1.7;
/// How far back along the inside of the column, and how far on, its
/// way into a corner and out of it is taken from, mm.
const LOOK: f64 = 0.75;
/// A bend of the inside is a corner where it's no longer than this
/// share of the column's width, or this many millimetres.
const BEND_SHARE: f64 = 0.15;
const BEND_LEAST: f64 = 0.3;
/// The grain decisions are made on: so many to the millimetre.
const GRAIN: f64 = 2048.0;
/// The outside of a corner is the outside's own corner where it turns
/// at least this much there (the cosine of 30 degrees).
const OUTER_COS: f64 = 0.866;
/// A point a side turns at by less than this isn't one it turns at
/// (the cosine of 3 degrees).
const LEVEL_COS: f64 = 0.9986;
/// How far a ray is cast, mm.
const REACH: f64 = 400.0;

fn grained(p: Point) -> Point {
    Point::new((p.x * GRAIN).round() / GRAIN, (p.y * GRAIN).round() / GRAIN)
}

fn long(pts: &[Point]) -> f64 {
    pts.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// A line of points with how far along it each is.
struct Side {
    pts: Vec<Point>,
    along: Vec<f64>,
}

impl Side {
    fn new(pts: Vec<Point>) -> Side {
        let mut along = Vec::with_capacity(pts.len());
        let mut sum = 0.0;
        for (i, p) in pts.iter().enumerate() {
            if i > 0 {
                sum += pts[i - 1].distance(*p);
            }
            along.push(sum);
        }
        Side { pts, along }
    }

    fn length(&self) -> f64 {
        self.along.last().copied().unwrap_or(0.0)
    }

    fn at(&self, d: f64) -> Point {
        Measured::new(&self.pts).at(d)
    }

    /// From `from` to `to` along it, every point between; backwards
    /// where `to` is before `from`.
    fn slice(&self, from: f64, to: f64) -> Vec<Point> {
        Measured::new(&self.pts).slice(from, to)
    }

    /// The points after its first as far as `to` along it.
    fn on_to(&self, to: f64) -> Vec<Point> {
        self.slice(0.0, to).into_iter().skip(1).collect()
    }

    /// The same line the other way.
    fn turned(&self) -> Side {
        Side::new(self.pts.iter().rev().copied().collect())
    }

    /// Where a ray from `origin` first crosses the line between `lo`
    /// and `hi` along it: how far along.
    fn hit(&self, origin: Point, way: Point, lo: f64, hi: f64) -> Option<f64> {
        let far = origin + way * REACH;
        let mut first: Option<(f64, f64)> = None;
        for (i, step) in self.pts.windows(2).enumerate() {
            if self.along[i + 1] < lo - 1e-9 || self.along[i] > hi + 1e-9 {
                continue;
            }
            let Some((t, u)) = segment_intersection(origin, far, step[0], step[1]) else {
                continue;
            };
            let at = self.along[i] + u * (self.along[i + 1] - self.along[i]);
            if t * REACH > 1e-6 && at >= lo - 1e-9 && at <= hi + 1e-9 && first.is_none_or(|(nearest, _)| t < nearest) {
                first = Some((t, at));
            }
        }
        first.map(|(_, at)| at)
    }
}

/// A sharp corner of a column.
#[derive(Clone, Copy, Debug)]
struct Corner {
    /// Which side is the inside of it: 0, the first.
    side: usize,
    /// Where the inside's bend begins and ends, along it.
    from: f64,
    to: f64,
    /// The column's way into the corner and out of it.
    way_in: Point,
    way_out: Point,
    /// Across the column, outward, before the corner and after.
    out_in: Point,
    out_out: Point,
    /// Where the outside faces the bend's beginning and its end.
    faces_from: f64,
    faces_to: f64,
    /// The cosine of the turn.
    cos: f64,
    /// The inside goes across a stroke's mouth there, and what's past
    /// the cut is that stroke's.
    mouth: Option<Mouth>,
}

/// The mouth of a stroke that butts against a column, in a corner of
/// that column.
#[derive(Clone, Copy, Debug)]
struct Mouth {
    /// The piece before the corner runs through (true), or the one
    /// after it.
    first: bool,
    /// Where the mouth begins and ends along the inside.
    from: f64,
    to: f64,
    /// Past the mouth the side comes back to the line it was on, and
    /// the column runs straight on: it isn't cut, only made straight
    /// there.
    through: bool,
}

impl Corner {
    /// Where it begins and ends along each side of the column.
    fn begins(&self) -> [f64; 2] {
        if self.side == 0 {
            [self.from, self.faces_from]
        } else {
            [self.faces_from, self.from]
        }
    }

    fn ends(&self) -> [f64; 2] {
        if self.side == 0 {
            [self.to, self.faces_to]
        } else {
            [self.faces_to, self.to]
        }
    }

    /// The corner as it is along the column gone the other way, whose
    /// inside is `inner` long and whose outside `outer`.
    fn turned(&self, inner: f64, outer: f64) -> Corner {
        let back = |p: Point| Point::ZERO - p;
        Corner {
            side: self.side,
            from: inner - self.to,
            to: inner - self.from,
            way_in: back(self.way_out),
            way_out: back(self.way_in),
            out_in: self.out_out,
            out_out: self.out_in,
            faces_from: outer - self.faces_to,
            faces_to: outer - self.faces_from,
            cos: self.cos,
            mouth: self.mouth.map(|mouth| Mouth {
                first: !mouth.first,
                from: inner - mouth.to,
                to: inner - mouth.from,
                through: mouth.through,
            }),
        }
    }
}

/// A piece of a column as it's put together.
struct Leg {
    side: [Vec<Point>; 2],
    sync: Vec<(f64, f64)>,
    /// One more than `sync` has (see [`Rails::straight`]).
    straight: Vec<bool>,
}

impl Leg {
    fn of(rails: &Rails) -> Leg {
        let straight = if rails.straight.len() == rails.sync.len() + 1 {
            rails.straight.clone()
        } else {
            vec![false; rails.sync.len() + 1]
        };
        Leg {
            side: [rails.a.clone(), rails.b.clone()],
            sync: rails.sync.clone(),
            straight,
        }
    }

    fn reverse(&mut self) {
        let (la, lb) = (long(&self.side[0]), long(&self.side[1]));
        self.side[0].reverse();
        self.side[1].reverse();
        self.sync.reverse();
        for place in &mut self.sync {
            *place = (la - place.0, lb - place.1);
        }
        self.straight.reverse();
    }

    /// The piece taken on from its last line across to a point: its
    /// sides go on through `on` (each from its own end to the one point
    /// they come to), and its stitches lie there as that last line
    /// does, shorter and shorter, to where they'd be shorter than
    /// [`TIP`]. Unless it comes there to an end of the letter: `outline`
    /// says which of the two ways on is along the letter's own outline
    /// (the other is a cut, against another piece), and where the
    /// outline's last stretch lies nearly as the stitches do, the piece
    /// ends on that stretch, its last stitches turned to lie along it.
    /// (A step of it longer than `mouth` is across the mouth of a
    /// stroke that butts there, and no outline.)
    fn point(&mut self, on: [Vec<Point>; 2], outline: [bool; 2], mouth: f64) {
        self.shaped(on, outline, mouth, true);
    }

    /// The last `by` mm of the piece taken off both its sides, and
    /// given back as what each side then goes on through. None, where
    /// the piece isn't twice as long as that.
    fn taken_back(&mut self, by: f64) -> Option<[Vec<Point>; 2]> {
        let sides = [Side::new(self.side[0].clone()), Side::new(self.side[1].clone())];
        let (la, lb) = (sides[0].length(), sides[1].length());
        if by > la.min(lb) * 0.5 {
            return None;
        }
        let off = [
            sides[0].slice(la - by, la).into_iter().skip(1).collect(),
            sides[1].slice(lb - by, lb).into_iter().skip(1).collect(),
        ];
        self.side = [sides[0].slice(0.0, la - by), sides[1].slice(0.0, lb - by)];
        self.sync.retain(|&(a, b)| a < la - by - 1e-6 && b < lb - by - 1e-6);
        self.straight.truncate(self.sync.len() + 1);
        Some(off)
    }

    fn shaped(&mut self, on: [Vec<Point>; 2], outline: [bool; 2], mouth: f64, may_take_back: bool) {
        let (Some(&a0), Some(&b0)) = (self.side[0].last(), self.side[1].last()) else {
            return;
        };
        let lies = (b0 - a0).normalized();
        if lies == Point::ZERO {
            return;
        }
        // The edge of what the piece goes on to cover: from its first
        // side's end, round by the point the two come to, back to its
        // second side's end.
        let mut edge = vec![a0];
        // (And whether the step to each point of it is along the
        // letter's outline.)
        let mut open = vec![false];
        let first_way = on[0].iter().map(|p| (p, outline[0]));
        let second_way = on[1].iter().rev().chain([&b0]).map(|p| (p, outline[1]));
        for (&p, along) in first_way.chain(second_way) {
            if edge.last().is_none_or(|last| last.distance(p) > 1e-9) {
                edge.push(p);
                open.push(along);
            }
        }
        if edge.len() < 3 {
            return;
        }
        // How far on each point is, square to the stitches: toward the
        // furthest of them.
        let mut onward = lies.perp();
        let far = |p: Point| (p - a0).dot(onward);
        let tip = (edge.iter().copied()).fold(a0, |tip, p| if far(p).abs() > far(tip).abs() { p } else { tip });
        if far(tip) < 0.0 {
            onward = Point::ZERO - onward;
        }
        // (Points of the edge as far on as one another to within the
        // grain are as far on: those of a stretch that lies as the
        // stitches do are, wherever on the cloth it is and however
        // turned. Not points nearer one another than a stitch is wide,
        // which are no stretch.)
        let raw = |p: Point| (p - a0).dot(onward);
        let mut by_level: Vec<usize> = (0..edge.len()).collect();
        by_level.sort_by(|&i, &j| raw(edge[i]).total_cmp(&raw(edge[j])));
        let mut levels: Vec<(f64, f64)> = Vec::new();
        let mut k = 0;
        while k < by_level.len() {
            let lowest = raw(edge[by_level[k]]);
            let mut end = k;
            while end + 1 < by_level.len()
                && raw(edge[by_level[end + 1]]) - raw(edge[by_level[end]]) <= LEVEL
                && raw(edge[by_level[end + 1]]) - lowest <= 2.0 * LEVEL
            {
                end += 1;
            }
            let together = &by_level[k..=end];
            let highest = raw(edge[by_level[end]]);
            let mut apart: f64 = 0.0;
            for &i in together {
                for &j in together {
                    apart = apart.max(edge[i].distance(edge[j]));
                }
            }
            if highest > lowest && apart >= LEVEL_LEAST {
                levels.push((lowest, highest));
            }
            k = end + 1;
        }
        let level = |p: Point| {
            let far = raw(p);
            (levels.iter())
                .find(|(lowest, highest)| far >= lowest - 1e-12 && far <= highest + 1e-12)
                .map_or(far, |&(_, highest)| highest)
        };
        let top = edge.iter().map(|&p| level(p)).fold(0.0, f64::max);
        if top < 1e-6 {
            return;
        }
        // The edge is two sides, each from the piece's end out to the
        // furthest place: and where that's a stretch as level as the
        // stitches lie, the piece ends on it squarely.
        let level_with_top = |p: &Point| level(*p) >= top - 1e-6;
        let (first, last) = (
            edge.iter().position(level_with_top).unwrap_or(0),
            edge.iter().rposition(level_with_top).unwrap_or(0),
        );
        let mut runs = [
            edge[..=first].to_vec(),
            edge[last..].iter().rev().copied().collect::<Vec<Point>>(),
        ];
        // Where a side comes to that place along a stretch of the
        // letter's outline that's nearly as the stitches lie, the
        // stretch is the piece's end and no side of it: an end of the
        // letter cut a little aslant. The stitches turn to lie along
        // it, little by little, over [`TURN`] times its length, and the
        // last of them is on it: they aren't stepped along it, each
        // shorter than the last. (Against a cut, where another piece
        // lies, they stay as they are and come to a point.)
        let mut turns_from = None;
        if first == last {
            // (A run's step to its point `k` is the edge's step to
            // `k`, on the first; on the second, which goes the other
            // way, the edge's step from that point on.)
            let n = edge.len();
            let ended = |run: &[Point], along: &dyn Fn(usize) -> bool| {
                let (mut k, mut long) = (run.len() - 1, 0.0);
                while k > 0 {
                    let step = run[k] - run[k - 1];
                    if !along(k) || step.length() > mouth || step.normalized().dot(lies).abs() < END_COS {
                        break;
                    }
                    long += step.length();
                    k -= 1;
                }
                (k, long)
            };
            let found = [ended(&runs[0], &|k| open[k]), ended(&runs[1], &|k| open[n - k])];
            let which = usize::from(found[1].1 > found[0].1);
            let (k, long) = found[which];
            if long >= TIP && long <= END_MOST * a0.distance(b0) {
                let from = level(runs[which][k]).min(top) - TURN * long;
                if from >= -1e-6 || !may_take_back {
                    runs[which].truncate(k + 1);
                    turns_from = Some(from.max(0.0));
                } else if let Some(off) = self.taken_back(-from) {
                    // (The turn begins within the piece as it was: that
                    // much of it is taken back, to be shaped with its
                    // end. With no room for the turn, there's none.)
                    let [mut one, mut other] = off;
                    one.extend(on[0].iter().copied());
                    other.extend(on[1].iter().copied());
                    return self.shaped([one, other], outline, mouth, false);
                }
            }
        }
        // With no such end, each side is as it was given, as far as the
        // one point the two come to.
        if turns_from.is_none() {
            let given = |from: Point, on: &[Point]| {
                let mut pts = vec![from];
                for &p in on {
                    if pts.last().is_none_or(|last| last.distance(p) > 1e-9) {
                        pts.push(p);
                    }
                }
                pts
            };
            runs = [given(a0, &on[0]), given(b0, &on[1])];
        }
        let chains = [Side::new(runs[0].clone()), Side::new(runs[1].clone())];
        // Where a side first comes level with `u`: its end, where it
        // never does.
        let reach = |c: &Side, u: f64| -> f64 {
            for (i, step) in c.pts.windows(2).enumerate() {
                let (u0, u1) = (level(step[0]), level(step[1]));
                if u0 <= u + 1e-9 && u1 >= u - 1e-9 {
                    if u1 - u0 < 1e-9 {
                        return c.along[i];
                    }
                    return c.along[i] + ((u - u0) / (u1 - u0)).clamp(0.0, 1.0) * (c.along[i + 1] - c.along[i]);
                }
            }
            c.length()
        };
        // Each point of either side faces the place level with it on
        // the other: as far as the stitches all lie one way.
        let one_way_to = turns_from.unwrap_or(f64::INFINITY);
        let mut facing: Vec<(f64, f64, f64)> = Vec::new();
        for (i, &p) in chains[0].pts.iter().enumerate().skip(1) {
            let u = level(p);
            if u > -1e-9 && u <= one_way_to + 1e-9 {
                facing.push((u, chains[0].along[i], reach(&chains[1], u)));
            }
        }
        for (j, &p) in chains[1].pts.iter().enumerate().skip(1) {
            let u = level(p);
            if u > -1e-9 && u <= one_way_to + 1e-9 {
                facing.push((u, reach(&chains[0], u), chains[1].along[j]));
            }
        }
        if let Some(from) = turns_from
            && from > 1e-6
        {
            facing.push((from, reach(&chains[0], from), reach(&chains[1], from)));
        }
        facing.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1)).then(p.2.total_cmp(&q.2)));
        let mut kept: Vec<(f64, f64, f64)> = Vec::with_capacity(facing.len() + 1);
        for place in facing {
            let (_, a, b) = kept.last().copied().unwrap_or((0.0, 0.0, 0.0));
            if place.1 >= a - 1e-9 && place.2 >= b - 1e-9 && (place.1 > a + 1e-9 || place.2 > b + 1e-9) {
                kept.push(place);
            }
        }
        // Where a side runs on as the stitches lie, the places along it
        // are all level: the first of them and the last are kept, and
        // at the end of the piece the first alone, a stitch along that
        // side being the piece's last.
        let mut k = 0;
        while k < kept.len() {
            let level = kept[k].0;
            let same = kept[k..].iter().take_while(|place| place.0 - level < 1e-6).count();
            let to = if k + same == kept.len() { k + 1 } else { k + same.min(2) };
            if same > 1 {
                let last = kept[k + same - 1];
                kept.drain(k + 1..k + same);
                if to == k + 2 {
                    kept.insert(k + 1, last);
                }
            }
            k = to;
        }
        let wide = |place: &(f64, f64, f64)| chains[0].at(place.1).distance(chains[1].at(place.2));
        if turns_from.is_some() {
            // The end itself: all of both sides.
            kept.retain(|place| wide(place) >= TIP);
            kept.push((top, chains[0].length(), chains[1].length()));
        } else {
            // As far as it's wide enough to sew; and to where it's just
            // that wide, between the last place that is and the next.
            let Some(last) = kept.iter().rposition(|place| wide(place) >= TIP) else {
                return;
            };
            let mut end = kept[last];
            let next = kept.get(last + 1).copied();
            kept.truncate(last + 1);
            if let Some(next) = next
                && next.0 - end.0 > 1e-6
            {
                let (here, there) = (wide(&end), wide(&next));
                let t = ((here - TIP) / (here - there).max(1e-9)).clamp(0.0, 1.0);
                let between = |x: f64, y: f64| x + (y - x) * t;
                end = (between(end.0, next.0), between(end.1, next.1), between(end.2, next.2));
                kept.push(end);
            }
        }
        let Some(&end) = kept.last() else {
            return;
        };
        let (la, lb) = (long(&self.side[0]), long(&self.side[1]));
        if la > 1e-9 || lb > 1e-9 {
            self.sync.push((la, lb));
            self.straight.push(true);
        } else if let Some(first) = self.straight.last_mut() {
            *first = true;
        }
        for place in &kept[..kept.len() - 1] {
            self.sync.push((la + place.1, lb + place.2));
            self.straight.push(true);
        }
        // (Into an end they turn to, the stitches don't all lie one
        // way.)
        if turns_from.is_some()
            && let Some(turning) = self.straight.last_mut()
        {
            *turning = false;
        }
        for (side, to) in [(0, end.1), (1, end.2)] {
            self.side[side].extend(chains[side].on_to(to));
        }
    }

    /// What butts against other strokes at its end taken off it, where
    /// its end is the mouth from `one` to `other`, and the piece taken
    /// back to where its end is square to it: which of the two its
    /// first side ended at (0: `one`), and what was taken back off each
    /// side, as far as the mouth. None, where its end isn't that mouth.
    fn unbutted(&mut self, one: Point, other: Point) -> Option<(usize, [Vec<Point>; 2])> {
        let ends = |side: &Vec<Point>| (side.len() >= 3).then(|| side[side.len() - 2]);
        let (a, b) = (ends(&self.side[0])?, ends(&self.side[1])?);
        let first = if a.distance(one) < 1e-6 && b.distance(other) < 1e-6 {
            0
        } else if a.distance(other) < 1e-6 && b.distance(one) < 1e-6 {
            1
        } else {
            return None;
        };
        self.side[0].pop();
        self.side[1].pop();
        // A mouth lies at a slant to the stroke: the side that runs
        // further on is taken back to where it's level with the end of
        // the other, the stroke's way being the two sides' ways into
        // their ends.
        let mut more = [Vec::new(), Vec::new()];
        let sides = [Side::new(self.side[0].clone()), Side::new(self.side[1].clone())];
        let into = |side: &Side| {
            let back = side.length().min(LOOK);
            (side.at(side.length()) - side.at(side.length() - back)).normalized()
        };
        let way = (into(&sides[0]) + into(&sides[1])).normalized();
        let (a, b) = (sides[0].at(sides[0].length()), sides[1].at(sides[1].length()));
        let ahead = (b - a).dot(way);
        if way != Point::ZERO && ahead.abs() > 1e-6 {
            let (long, level) = if ahead > 0.0 { (1, a) } else { (0, b) };
            let side = &sides[long];
            let on = |p: Point| (p - level).dot(way);
            let cut = (0..side.pts.len() - 1)
                .rev()
                .take_while(|&i| side.length() - side.along[i + 1] <= ahead.abs() * 3.0 + 1.0)
                .find(|&i| on(side.pts[i]) <= 0.0 && on(side.pts[i + 1]) > 0.0);
            if let Some(i) = cut {
                let (from, to) = (on(side.pts[i]), on(side.pts[i + 1]));
                let at = grained(side.pts[i] + (side.pts[i + 1] - side.pts[i]) * (-from / (to - from)));
                more[long] = self.side[long].split_off(i + 1);
                if self.side[long].last().is_none_or(|last| last.distance(at) > 1e-9) {
                    self.side[long].push(at);
                }
                if more[long].first().is_some_and(|next| next.distance(at) < 1e-9) {
                    more[long].remove(0);
                }
            }
        }
        let (la, lb) = (long(&self.side[0]), long(&self.side[1]));
        while self.sync.last().is_some_and(|&(x, y)| x > la - 1e-6 || y > lb - 1e-6) {
            self.sync.pop();
            self.straight.pop();
        }
        Some((first, more))
    }

    fn rails(self) -> Option<Rails> {
        let [a, b] = self.side;
        if a.len() < 2 || b.len() < 2 || (long(&a) + long(&b)) / 2.0 < TIP {
            return None;
        }
        Some(Rails {
            a,
            b,
            closed: false,
            sync: self.sync,
            straight: self.straight,
        })
    }
}

/// What's past a cut where a column widened into the end of a stroke
/// that butts against it: the mouth of that stroke, and from each end
/// of the mouth what a side goes on through to the point the two come
/// to against the cut.
struct Tail {
    mouth: [Point; 2],
    on: [Vec<Point>; 2],
    /// Which of the two is along the letter's outline (see
    /// [`Leg::point`]).
    outline: [bool; 2],
}

/// How a corner is cut: what each of the two pieces' sides go on
/// through from where the corner begins (the piece before it) or back
/// from where it ends (the piece after), inside first, to the point
/// they come to. A piece there's none of (None) is all in the `tail`.
struct Cut {
    before: Option<[Vec<Point>; 2]>,
    after: Option<[Vec<Point>; 2]>,
    tail: Option<Tail>,
    /// It's no cut: the column runs straight through, the two pieces
    /// one, and only what's in the tail is taken off its side.
    through: bool,
    /// Where the piece that ends on the other's side is taken back to
    /// before it goes on to its point, along the inside and the
    /// outside: at a corner gentler than a right angle the cut lies
    /// within it, past where the corner ends (or before it begins).
    back: Option<[f64; 2]>,
    /// Which of each piece's two ways on is along the letter's outline,
    /// the piece before and the one after (see [`Leg::point`]): the
    /// outside, but where the cut lies within the piece.
    outline: [[bool; 2]; 2],
}

/// A column's pieces, with what was cut off them for other columns.
struct Divided {
    legs: Vec<Leg>,
    tails: Vec<Tail>,
    /// Whether its first piece begins where the column did, and its
    /// last ends where it did: where a stroke may butt.
    ends: [bool; 2],
}

/// The columns found in a shape, each divided at its sharp corners into
/// straight pieces (see [`Rails::divided`]); and where one widened into
/// the end of a stroke that butts against it, that end given back to
/// the stroke. Those with no corner are as they were.
pub fn divided(columns: &[Rails]) -> Vec<Rails> {
    divided_by(columns, MOUTH_LEAST)
}

/// The columns divided, a step of a side longer than `mouth` being one
/// across the mouth of a stroke that butts there: none is, of a column
/// that was drawn.
fn divided_by(columns: &[Rails], mouth: f64) -> Vec<Rails> {
    let mut all: Vec<Option<Divided>> = columns.iter().map(|column| column.pieces(mouth)).collect();
    // What was cut off one goes on the end of the stroke that butts
    // there; or, with none, is a piece of its own.
    let tails: Vec<Tail> = (all.iter_mut().flatten())
        .flat_map(|divided| std::mem::take(&mut divided.tails))
        .collect();
    let mut alone: Vec<Rails> = Vec::new();
    for tail in tails {
        let [one, other] = tail.mouth;
        let mut given = false;
        for (k, divided) in all.iter_mut().enumerate() {
            // (One not divided may be the stroke: its pieces are the
            // one, as it is on the grain.)
            let was = divided.is_some();
            let mut held = divided.take().unwrap_or_else(|| Divided {
                legs: vec![Leg::of(&columns[k].on_grain())],
                tails: Vec::new(),
                ends: [!columns[k].closed; 2],
            });
            let last = held.legs.len().wrapping_sub(1);
            for (end, leg) in [(0, 0), (1, last)] {
                let Some(leg) = held.legs.get_mut(leg).filter(|_| held.ends[end] && !given) else {
                    continue;
                };
                if end == 0 {
                    leg.reverse();
                }
                if let Some((first, more)) = leg.unbutted(one, other) {
                    // (Each side through what was taken back off it,
                    // then on as the tail goes.)
                    let [mut a, mut b] = more;
                    a.extend(tail.on[first].iter().copied());
                    b.extend(tail.on[1 - first].iter().copied());
                    leg.point([a, b], [tail.outline[first], tail.outline[1 - first]], mouth);
                    held.ends[end] = false;
                    given = true;
                }
                if end == 0 {
                    leg.reverse();
                }
            }
            if was || given {
                *divided = Some(held);
            }
            if given {
                break;
            }
        }
        if !given {
            let mut leg = Leg {
                side: [vec![one], vec![other]],
                sync: Vec::new(),
                straight: vec![false],
            };
            leg.point(tail.on, tail.outline, mouth);
            alone.extend(leg.rails());
        }
    }
    let mut made: Vec<Rails> = Vec::with_capacity(columns.len() + alone.len());
    for (column, divided) in columns.iter().zip(all) {
        match divided {
            Some(divided) => made.extend(divided.legs.into_iter().filter_map(Leg::rails)),
            None => made.push(column.clone()),
        }
    }
    made.extend(alone);
    made
}

impl Rails {
    /// The column divided at its sharp corners into straight pieces,
    /// each with its own stitch direction, that meet on a straight
    /// line (see [`crate::model::SatinCorners`]).
    /// Without a sharp corner, the column as it is.
    pub fn divided(&self) -> Vec<Rails> {
        divided_by(std::slice::from_ref(self), f64::INFINITY)
    }

    fn on_grain(&self) -> Rails {
        Rails {
            a: self.a.iter().copied().map(grained).collect(),
            b: self.b.iter().copied().map(grained).collect(),
            ..self.clone()
        }
    }

    /// The column's pieces. None, with no corner to divide it at.
    fn pieces(&self, mouth: f64) -> Option<Divided> {
        let on_grain = self.on_grain();
        if !self.closed {
            return on_grain.divided_open(mouth);
        }
        // A loop is opened where it runs straight, divided, and the
        // piece that ends there joined to the one that begins there.
        let mut divided = on_grain.opened(mouth)?.divided_open(mouth)?;
        if divided.ends == [true, true] && divided.legs.len() >= 2 {
            let first = divided.legs.remove(0);
            let last = divided.legs.pop().expect("two pieces at the least");
            divided.legs.insert(0, joined(last, first));
        }
        divided.ends = [false, false];
        Some(divided)
    }

    /// A loop as an open column that begins and ends at one place,
    /// where both its sides run straight. None, with no such place.
    fn opened(&self, mouth: f64) -> Option<Rails> {
        let column = Column::new(self);
        let clear = LOOK * 2.0 + 1.0;
        let straight = |side: &[Point], at: f64| -> bool {
            // (Round the loop: its first point is its last.)
            let ring = Side::new(side.to_vec());
            let n = ring.pts.len() - 1;
            (0..n).all(|i| {
                let off = (ring.along[i] - at).abs();
                if off.min(ring.length() - off) > clear {
                    return true;
                }
                let before = (ring.pts[i] - ring.pts[(i + n - 1) % n]).normalized();
                let after = (ring.pts[(i + 1) % n] - ring.pts[i]).normalized();
                before.dot(after) > MOUTH_COS && ring.pts[i].distance(ring.pts[(i + 1) % n]) <= mouth
            })
        };
        let seam = (0..8).map(|k| column.length * (k as f64 + 0.5) / 8.0).find(|&u| {
            let across = column.at(u);
            straight(&self.a, across.along_a) && straight(&self.b, across.along_b)
        })?;
        let across = column.at(seam);
        let round = |side: &[Point], from: f64| -> Vec<Point> {
            let ring = Side::new(side.to_vec());
            let mut pts = ring.slice(from, ring.length());
            pts.extend(ring.on_to(from));
            pts
        };
        let (la, lb) = (long(&self.a), long(&self.b));
        let mut sync: Vec<(f64, f64)> = (self.sync.iter())
            .map(|&(a, b)| ((a - across.along_a).rem_euclid(la), (b - across.along_b).rem_euclid(lb)))
            .collect();
        sync.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1)));
        let mut kept: Vec<(f64, f64)> = Vec::with_capacity(sync.len());
        for (a, b) in sync {
            let (past_a, past_b) = kept.last().copied().unwrap_or((0.0, 0.0));
            if a > past_a + 1e-6 && b > past_b + 1e-6 && a < la - 1e-6 && b < lb - 1e-6 {
                kept.push((a, b));
            }
        }
        Some(Rails {
            a: round(&self.a, across.along_a),
            b: round(&self.b, across.along_b),
            closed: false,
            sync: kept,
            straight: Vec::new(),
        })
    }

    /// An open column's pieces, one for each stretch between its sharp
    /// corners. None, with no corner.
    fn divided_open(&self, mouth: f64) -> Option<Divided> {
        let sides = [Side::new(self.a.clone()), Side::new(self.b.clone())];
        if sides[0].pts.len() < 2 || sides[1].pts.len() < 2 {
            return None;
        }
        let wide = self.mean_width();
        let mut corners: Vec<Corner> = (0..2).flat_map(|side| corners_of(&sides, side, wide, mouth)).collect();
        corners.sort_by(|p, q| {
            let (p, q) = (p.begins(), q.begins());
            (p[0] + p[1]).total_cmp(&(q[0] + q[1]))
        });
        // Two too near each other for a piece between them: the less
        // sharp of them is left to turn.
        while let Some(k) = (corners.windows(2)).position(|pair| {
            let (ends, begins) = (pair[0].ends(), pair[1].begins());
            ends[0] > begins[0] + 1e-6 || ends[1] > begins[1] + 1e-6
        }) {
            let weaker = if corners[k].cos > corners[k + 1].cos { k } else { k + 1 };
            corners.remove(weaker);
        }
        let mut cuts: Vec<Cut> = Vec::with_capacity(corners.len());
        let mut k = 0;
        while k < corners.len() {
            // How long the pieces before the corner and after it are,
            // along the side it's the inside of.
            let side = corners[k].side;
            let from = k.checked_sub(1).map_or(0.0, |j| corners[j].ends()[side]);
            let to = corners
                .get(k + 1)
                .map_or(sides[side].length(), |next| next.begins()[side]);
            let runs = [corners[k].begins()[side] - from, to - corners[k].ends()[side]];
            match cut(&sides, &corners[k], runs) {
                Some(cut) => {
                    cuts.push(cut);
                    k += 1;
                }
                None => {
                    corners.remove(k);
                }
            }
        }
        // All past a cut that leaves no piece after it is in its tail,
        // and all before one that leaves none before it.
        if let Some(last) = cuts.iter().position(|cut| cut.after.is_none() && !cut.through) {
            cuts.truncate(last + 1);
            corners.truncate(last + 1);
        }
        if let Some(first) = cuts.iter().rposition(|cut| cut.before.is_none() && !cut.through) {
            cuts.drain(..first);
            corners.drain(..first);
        }
        // Where each piece begins and ends along the two sides: at its
        // corners, or where a cut within it takes it back to. A piece
        // taken back past its other end has no room for that cut, and
        // the corner is left to turn.
        let places = |corners: &[Corner], cuts: &[Cut], k: usize| {
            let on_sides = |corner: &Corner, at: [f64; 2]| if corner.side == 0 { at } else { [at[1], at[0]] };
            let from = match k.checked_sub(1) {
                None => [0.0, 0.0],
                Some(j) => match cuts[j].back {
                    Some(at) if at[0] >= corners[j].to => on_sides(&corners[j], at),
                    _ => corners[j].ends(),
                },
            };
            let to = match corners.get(k) {
                None => [sides[0].length(), sides[1].length()],
                Some(corner) => match cuts[k].back {
                    Some(at) if at[0] <= corner.from => on_sides(corner, at),
                    _ => corner.begins(),
                },
            };
            (from, to)
        };
        while let Some(k) = (0..=corners.len()).find(|&k| {
            let (from, to) = places(&corners, &cuts, k);
            from[0] > to[0] + 1e-6 || from[1] > to[1] + 1e-6
        }) {
            let taken_back = |j: usize| cuts.get(j).is_some_and(|cut| cut.back.is_some());
            let drop = if k > 0 && taken_back(k - 1) {
                k - 1
            } else if taken_back(k) {
                k
            } else {
                break;
            };
            corners.remove(drop);
            cuts.remove(drop);
        }
        if corners.is_empty() {
            return None;
        }
        let column = Column::new(self);
        let mut legs: Vec<Leg> = Vec::with_capacity(corners.len() + 1);
        let mut ends = [true, true];
        for k in 0..=corners.len() {
            let none_before = k < corners.len() && cuts[k].before.is_none() && !cuts[k].through;
            let none_after = k > 0 && cuts[k - 1].after.is_none() && !cuts[k - 1].through;
            if none_before || none_after {
                ends[usize::from(k > 0)] = false;
                continue;
            }
            let (from, to) = places(&corners, &cuts, k);
            // The stretch as it was found, with the places of it that
            // face each other.
            let sync: Vec<(f64, f64)> = (column.stations.iter())
                .filter(|&&(_, a, b)| a > from[0] + 0.05 && a < to[0] - 0.05 && b > from[1] + 0.05 && b < to[1] - 0.05)
                .map(|&(_, a, b)| (a - from[0], b - from[1]))
                .collect();
            let mut leg = Leg {
                side: [sides[0].slice(from[0], to[0]), sides[1].slice(from[1], to[1])],
                straight: vec![false; sync.len() + 1],
                sync,
            };
            // (A stretch of no length on a side is the one point.)
            for side in &mut leg.side {
                side.dedup_by(|b, a| a.distance(*b) < 1e-9);
            }
            let inside_first = |corner: &Corner, on: &[Vec<Point>; 2], outline: [bool; 2]| {
                if corner.side == 0 {
                    ([on[0].clone(), on[1].clone()], outline)
                } else {
                    ([on[1].clone(), on[0].clone()], [outline[1], outline[0]])
                }
            };
            if k > 0
                && let Some(on) = &cuts[k - 1].after
            {
                let (on, outline) = inside_first(&corners[k - 1], on, cuts[k - 1].outline[1]);
                leg.reverse();
                leg.point(on, outline, mouth);
                leg.reverse();
            }
            if k < corners.len()
                && let Some(on) = &cuts[k].before
            {
                let (on, outline) = inside_first(&corners[k], on, cuts[k].outline[0]);
                leg.point(on, outline, mouth);
            }
            // Past a mouth the column ran straight through, it's one
            // with the piece before: the inside straight from where the
            // mouth's corner began to where the side came back, the
            // outside as it was.
            if k > 0
                && cuts[k - 1].through
                && let Some(mut whole) = legs.pop()
            {
                let corner = &corners[k - 1];
                let (inner, outer) = (corner.side, 1 - corner.side);
                let place = |leg: &Leg| (long(&leg.side[0]), long(&leg.side[1]));
                let mut sync = std::mem::take(&mut whole.sync);
                let before = place(&whole);
                if before.0 > 1e-6 && before.1 > 1e-6 {
                    sync.push(before);
                    whole.straight.push(true);
                } else if let Some(first) = whole.straight.last_mut() {
                    *first = true;
                }
                let (begins, ends) = (corner.begins(), corner.ends());
                whole.side[outer].extend(sides[outer].slice(begins[outer], ends[outer]).into_iter().skip(1));
                whole.side[inner].push(sides[inner].at(ends[inner]));
                let after = place(&whole);
                sync.push(after);
                sync.extend(leg.sync.iter().map(|&(a, b)| (a + after.0, b + after.1)));
                whole.straight.extend(leg.straight.iter().copied());
                for side in 0..2 {
                    whole.side[side].extend(leg.side[side].iter().skip(1).copied());
                }
                whole.sync = sync;
                leg = whole;
            }
            legs.push(leg);
        }
        Some(Divided {
            legs,
            tails: cuts.into_iter().filter_map(|cut| cut.tail).collect(),
            ends,
        })
    }
}

/// The sharp corners a column has with `side` on the inside of them.
fn corners_of(sides: &[Side; 2], side: usize, wide: f64, mouth_least: f64) -> Vec<Corner> {
    let (inner, outer) = (&sides[side], &sides[1 - side]);
    let n = inner.pts.len();
    if n < 3 {
        return Vec::new();
    }
    let step = |i: usize| inner.pts[i].distance(inner.pts[i + 1]);
    let heading = |i: usize| (inner.pts[i + 1] - inner.pts[i]).normalized();
    // A step across a mouth: from point `i` to the next.
    let mouth = |i: usize| step(i) > mouth_least;
    // How much the side turns at a point, and which way: as the sine
    // and the cosine of it.
    let turn = |i: usize| -> (f64, f64) { (heading(i - 1).cross(heading(i)), heading(i - 1).dot(heading(i))) };
    // The column's way along the inside into a point and out of one:
    // from a little way back and to a little way on, no further than
    // the next point it turns sharply at, or a mouth.
    let way_into = |i: usize| -> Option<Point> {
        let mut back = inner.along[i].min(LOOK);
        for j in (1..i).rev() {
            if inner.along[i] - inner.along[j] >= back {
                break;
            }
            if turn(j).1 < CORNER_COS || mouth(j - 1) {
                back = inner.along[i] - inner.along[j];
                break;
            }
        }
        let way = (inner.pts[i] - inner.at(inner.along[i] - back)).normalized();
        (back > 1e-6 && way != Point::ZERO).then_some(way)
    };
    let way_out_of = |i: usize| -> Option<Point> {
        let mut on = (inner.length() - inner.along[i]).min(LOOK);
        for j in i + 1..n - 1 {
            if inner.along[j] - inner.along[i] >= on {
                break;
            }
            if turn(j).1 < CORNER_COS || mouth(j) {
                on = inner.along[j] - inner.along[i];
                break;
            }
        }
        let way = (inner.at(inner.along[i] + on) - inner.pts[i]).normalized();
        (on > 1e-6 && way != Point::ZERO).then_some(way)
    };
    // Outward, across the column, of a piece going `way` beside one
    // going `other`: the way the column doesn't turn.
    let outward = |way: Point, other: Point, before: bool| -> Point {
        let out = way.perp();
        if (out.dot(other) > 0.0) == before {
            Point::ZERO - out
        } else {
            out
        }
    };
    let far = wide * 4.0 + 2.0;
    let faces = |at: Point, out: Point| -> Option<f64> {
        outer
            .hit(at, out, 0.0, outer.length())
            .filter(|&faces| outer.at(faces).distance(at) <= far)
    };
    let most = (wide * BEND_SHARE).max(BEND_LEAST);
    // The side may turn into a mouth, or out of one, at a point or at a
    // few close together: where that bend begins, back from the mouth,
    // and where it ends, on from it.
    let bend_from = |i: usize| -> usize {
        let mut first = i;
        while first >= 2 && inner.along[i] - inner.along[first - 1] <= most && turn(first - 1).1 <= LEVEL_COS {
            first -= 1;
        }
        first
    };
    let bend_to = |i: usize| -> usize {
        let mut last = i;
        while last + 2 < n && inner.along[last + 1] - inner.along[i] <= most && turn(last + 1).1 <= LEVEL_COS {
            last += 1;
        }
        last
    };
    let mut found: Vec<Corner> = Vec::new();
    // (The points of those bends, which are no corners of their own.)
    let mut at_mouth = vec![false; n];
    // Across a mouth: cut where the side turns into it, at the end of
    // it with the longer stretch of the column beyond.
    for i in 0..n - 1 {
        if !mouth(i) {
            continue;
        }
        let across = heading(i);
        let (begins, ends) = (bend_from(i), bend_to(i + 1));
        for taken in &mut at_mouth[begins..=ends] {
            *taken = true;
        }
        // The column may run straight on past the mouth: its side goes
        // off the line it was on, and comes back to it.
        if let Some(way) = way_into(begins) {
            let at = inner.pts[begins];
            let lean = (inner.pts[i + 1] - at).cross(way);
            let off = |p: Point| (p - at).cross(way) * lean.signum();
            // (Soon, and before any other mouth: what's off the line is
            // then the end of the stroke that butts there and no more.)
            let back = (i + 2..n)
                .take_while(|&j| inner.along[j] - inner.along[i + 1] <= step(i) * DETOUR && !mouth(j - 1))
                .find(|&j| off(inner.pts[j]) <= BACK_ON);
            if lean.abs() > BACK_ON * 2.0
                && way.dot(across) <= MOUTH_COS
                && let Some(j) = back
            {
                let (was, is) = (off(inner.pts[j - 1]), off(inner.pts[j]));
                let rejoins = if is >= 0.0 {
                    inner.along[j]
                } else {
                    inner.along[j - 1] + was / (was - is) * (inner.along[j] - inner.along[j - 1])
                };
                let on = (j + 1 < n).then(|| (inner.pts[j + 1] - inner.at(rejoins)).normalized());
                let out = outward(way, across, true);
                if on.is_none_or(|on| on.dot(way) >= MOUTH_COS)
                    && let (Some(faces_from), Some(faces_to)) = (faces(at, out), faces(inner.at(rejoins), out))
                    && faces_to > faces_from + 1e-6
                {
                    for taken in &mut at_mouth[begins..=j] {
                        *taken = true;
                    }
                    found.push(Corner {
                        side,
                        from: inner.along[begins],
                        to: rejoins,
                        way_in: way,
                        way_out: way,
                        out_in: out,
                        out_out: out,
                        faces_from,
                        faces_to,
                        // (Before any corner it's too near.)
                        cos: -2.0,
                        mouth: Some(Mouth {
                            first: true,
                            from: inner.along[i],
                            to: inner.along[i + 1],
                            through: true,
                        }),
                    });
                    continue;
                }
            }
        }
        let (before, after) = (inner.along[begins], inner.length() - inner.along[ends]);
        // A column is cut at a mouth only where it ends there: one
        // that goes on past it, wider, is left as it was found.
        let ends_there = |beyond: f64| beyond <= wide.max(MOUTH_LEAST);
        let through_first = (way_into(begins))
            .filter(|way| way.dot(across) <= MOUTH_COS && ends_there(after))
            .and_then(|way| {
                let out = outward(way, across, true);
                Some((way, out, faces(inner.pts[begins], out)?))
            });
        let through_last = (way_out_of(ends))
            .filter(|way| way.dot(across) <= MOUTH_COS && ends_there(before))
            .and_then(|way| {
                let out = outward(way, across, false);
                Some((way, out, faces(inner.pts[ends], out)?))
            });
        let mouth = |first: bool| {
            Some(Mouth {
                first,
                from: inner.along[i],
                to: inner.along[i + 1],
                through: false,
            })
        };
        let first = match (&through_first, &through_last) {
            (Some(_), Some(_)) => before >= after,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => continue,
        };
        // (The other end of it, as the column goes on from there: with
        // no way on, it only ends.)
        let corner = if first {
            let (way_in, out_in, faces_from) = through_first.expect("looked at");
            let way_out = way_out_of(i + 1).unwrap_or(across);
            let out_out = outward(way_out, way_in, false);
            let faces_to = faces(inner.pts[i + 1], out_out).unwrap_or(outer.length());
            Corner {
                side,
                from: inner.along[begins],
                to: inner.along[i + 1],
                way_in,
                way_out,
                out_in,
                out_out,
                faces_from,
                faces_to: faces_to.max(faces_from),
                cos: way_in.dot(across),
                mouth: mouth(true),
            }
        } else {
            let (way_out, out_out, faces_to) = through_last.expect("looked at");
            let way_in = way_into(i).unwrap_or(across);
            let out_in = outward(way_in, way_out, true);
            let faces_from = faces(inner.pts[i], out_in).unwrap_or(0.0);
            Corner {
                side,
                from: inner.along[i],
                to: inner.along[ends],
                way_in,
                way_out,
                out_in,
                out_out,
                faces_from: faces_from.min(faces_to),
                faces_to,
                cos: way_out.dot(across),
                mouth: mouth(false),
            }
        };
        found.push(corner);
    }
    // Along the outline: where the side turns sharply within a length
    // short against the column's width.
    let mut i = 1;
    while i + 1 < n {
        let (sine, cosine) = turn(i);
        if cosine > LEVEL_COS || mouth(i - 1) || mouth(i) || at_mouth[i] {
            i += 1;
            continue;
        }
        // The bend: on through the points it goes on turning the same
        // way at, while what turns is short enough to be a corner (a
        // point's turn is that of a quarter of the step either side of
        // it, so two points of a curve aren't taken for one).
        let reach =
            |last: usize| inner.along[last] - inner.along[i] + (step(i - 1).min(most) + step(last).min(most)) / 4.0;
        let mut last = i;
        while last + 2 < n && !mouth(last + 1) && !at_mouth[last + 1] && reach(last + 1) <= most {
            let (next, level) = turn(last + 1);
            if level > LEVEL_COS || next * sine <= 0.0 {
                break;
            }
            last += 1;
        }
        let first = i;
        i = last + 1;
        if heading(first - 1).dot(heading(last)) >= CORNER_COS {
            continue;
        }
        let (Some(way_in), Some(way_out)) = (way_into(first), way_out_of(last)) else {
            continue;
        };
        let cos = way_in.dot(way_out);
        if cos >= CORNER_COS {
            continue;
        }
        let (out_in, out_out) = (outward(way_in, way_out, true), outward(way_out, way_in, false));
        // The outside faces it, and goes round it.
        let (Some(faces_from), Some(faces_to)) = (faces(inner.pts[first], out_in), faces(inner.pts[last], out_out))
        else {
            continue;
        };
        if faces_to <= faces_from + 1e-6 {
            continue;
        }
        // (Its way before the corner and after it: the column's own,
        // where the outside has no length there.)
        let round = {
            // (Where the outside is across a mouth there, its way
            // before the mouth and after it.)
            let step_at = |at: f64| {
                let i = outer
                    .along
                    .partition_point(|&along| along <= at)
                    .clamp(1, outer.pts.len() - 1);
                (outer.along[i - 1], outer.along[i])
            };
            let (from, to) = (step_at(faces_from), step_at(faces_to));
            let from = if from.1 - from.0 > mouth_least {
                from.0
            } else {
                faces_from
            };
            let to = if to.1 - to.0 > mouth_least { to.1 } else { faces_to };
            let (back, on) = (from.min(LOOK), (outer.length() - to).min(LOOK));
            let before = (outer.at(from) - outer.at(from - back)).normalized();
            let after = (outer.at(to + on) - outer.at(to)).normalized();
            let before = if back > 0.05 { before } else { way_in };
            let after = if on > 0.05 { after } else { way_out };
            before.dot(after)
        };
        // (Or a stroke butts against the outside there: the column is
        // two strokes that meet a third, a K's arm and its leg.)
        let butted = (outer.pts.windows(2).zip(outer.along.windows(2))).any(|(step, along)| {
            step[0].distance(step[1]) > mouth_least && along[1] > faces_from && along[0] < faces_to
        });
        if round > OUTER_COS && !butted {
            continue;
        }
        found.push(Corner {
            side,
            from: inner.along[first],
            to: inner.along[last],
            way_in,
            way_out,
            out_in,
            out_out,
            faces_from,
            faces_to,
            cos,
            mouth: None,
        });
    }
    found
}

/// How a corner is cut: capped, with one piece or the other running
/// through. None, where it can't be.
fn cut(sides: &[Side; 2], corner: &Corner, runs: [f64; 2]) -> Option<Cut> {
    let (inner, outer) = (&sides[corner.side], &sides[1 - corner.side]);
    if let Some(mouth) = corner.mouth
        && mouth.through
    {
        // What's off the column's straight side, and a little of the
        // column beside it, is the stroke's that butts there.
        let (at, back) = (inner.at(corner.from), inner.at(corner.to));
        let wide = at.distance(outer.at(corner.faces_from));
        let over = corner.out_in * CAP_OVER.min(wide * CAP_OVER_SHARE);
        let mut one: Vec<Point> = inner.slice(mouth.to, corner.to).into_iter().skip(1).collect();
        one.push(back + over);
        let mut other: Vec<Point> = inner.slice(mouth.from, corner.from).into_iter().skip(1).collect();
        other.extend([at + over, back + over]);
        return Some(Cut {
            before: None,
            after: None,
            tail: Some(Tail {
                mouth: [inner.at(mouth.to), inner.at(mouth.from)],
                on: [one, other],
                outline: [false, false],
            }),
            through: true,
            back: None,
            outline: [[false, false]; 2],
        });
    }
    if let Some(mouth) = corner.mouth {
        // (Looked at with the piece that runs through before it.)
        if !mouth.first {
            let (inner, outer) = (inner.turned(), outer.turned());
            let turned = corner.turned(inner.length(), outer.length());
            let cut = mouth_cut(&inner, &outer, &turned)?;
            return Some(Cut {
                before: cut.after,
                after: cut.before,
                tail: cut.tail,
                through: false,
                back: cut.back.map(|at| [inner.length() - at[0], outer.length() - at[1]]),
                outline: [cut.outline[1], cut.outline[0]],
            });
        }
        return mouth_cut(inner, outer, corner);
    }
    let (p_from, p_to) = (inner.at(corner.from), inner.at(corner.to));
    let (q_from, q_to) = (outer.at(corner.faces_from), outer.at(corner.faces_to));
    let (wide_in, wide_out) = (p_from.distance(q_from), p_to.distance(q_to));
    let unlike = wide_in.max(wide_out) > wide_in.min(wide_out) * UNLIKE;
    {
        // Which runs through: the wider; of two as wide, the longer;
        // of two as long, the one the other lies clockwise of, seen
        // from the corner. None of which is changed by turning the
        // column on the cloth. And the other, where that one can't.
        let (off_in, off_out) = (Point::ZERO - corner.way_in, corner.way_out);
        let longer = runs[0].max(runs[1]) > runs[0].min(runs[1]) * LONGER;
        let first = if unlike {
            wide_in > wide_out
        } else if longer {
            runs[0] > runs[1]
        } else {
            off_in.cross(off_out) > 0.0
        };
        let capped = |first: bool| {
            if first {
                return cap(inner, outer, corner);
            }
            let (inner, outer) = (inner.turned(), outer.turned());
            let long = [inner.length(), outer.length()];
            cap(&inner, &outer, &corner.turned(long[0], long[1])).map(|cut| Cut {
                before: cut.after,
                after: cut.before,
                tail: None,
                through: false,
                back: cut.back.map(|at| [long[0] - at[0], long[1] - at[1]]),
                outline: [cut.outline[1], cut.outline[0]],
            })
        };
        if let Some(cut) = capped(first).or_else(|| capped(!first)) {
            return Some(cut);
        }
    }
    // Neither can: from the middle of the inside's bend to the outside's own
    // corner, or to where the line half way between the two pieces'
    // ways across meets the outside.
    let middle = (corner.from + corner.to) / 2.0;
    let own = (1..outer.pts.len().saturating_sub(1))
        .filter(|&j| outer.along[j] > corner.faces_from + 1e-6 && outer.along[j] < corner.faces_to - 1e-6)
        .map(|j| {
            let before = (outer.pts[j] - outer.pts[j - 1]).normalized();
            let after = (outer.pts[j + 1] - outer.pts[j]).normalized();
            (before.dot(after), outer.along[j])
        })
        .filter(|&(cosine, _)| cosine <= OUTER_COS)
        .min_by(|p, q| p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1)))
        .map(|(_, at)| at);
    let between = (corner.out_in + corner.out_out).normalized();
    let tip = own
        .or_else(|| outer.hit(inner.at(middle), between, corner.faces_from, corner.faces_to))
        .unwrap_or((corner.faces_from + corner.faces_to) / 2.0);
    let (past, short) = (
        (tip + MITRE_OVER).min(corner.faces_to),
        (tip - MITRE_OVER).max(corner.faces_from),
    );
    let mut inside_before: Vec<Point> = inner.slice(corner.from, middle).into_iter().skip(1).collect();
    inside_before.push(outer.at(past));
    let mut inside_after: Vec<Point> = inner.slice(corner.to, middle).into_iter().skip(1).collect();
    inside_after.push(outer.at(short));
    Some(Cut {
        before: Some([
            inside_before,
            outer.slice(corner.faces_from, past).into_iter().skip(1).collect(),
        ]),
        after: Some([
            inside_after,
            outer.slice(corner.faces_to, short).into_iter().skip(1).collect(),
        ]),
        tail: None,
        through: false,
        back: None,
        outline: [[false, true]; 2],
    })
}

/// A corner capped: the piece before it runs straight on to the
/// outside, its inside edge continued, and the one after it ends on
/// that edge, [`CAP_OVER`] under it. None, where the edge continued
/// doesn't come to the outside near the corner.
fn cap(inner: &Side, outer: &Side, corner: &Corner) -> Option<Cut> {
    let at = inner.at(corner.from);
    let wide = at.distance(outer.at(corner.faces_from));
    // (At a corner gentler than a right angle the edge comes to the
    // outside past where the corner ends: no further than a corner of
    // the least turn takes it.)
    let far = (corner.faces_to + wide * 1.25).min(outer.length());
    let edge = outer.hit(at, corner.way_in, corner.faces_from, far)?;
    let lapped = at + corner.out_in * CAP_OVER.min(wide * CAP_OVER_SHARE);
    // The other's end: the inside's bend, a step into the piece that
    // runs through, and along it to the outside.
    let (lap, onto) = match outer.hit(lapped, corner.way_in, corner.faces_from, edge) {
        Some(lap) => (lap, vec![lapped, outer.at(lap)]),
        None => (edge, vec![outer.at(edge)]),
    };
    let before = Some([
        vec![outer.at(edge)],
        outer.slice(corner.faces_from, edge).into_iter().skip(1).collect(),
    ]);
    if lap < corner.faces_to - 1e-6 {
        let mut inside: Vec<Point> = inner.slice(corner.to, corner.from).into_iter().skip(1).collect();
        inside.extend(onto);
        return Some(Cut {
            before,
            after: Some([inside, outer.slice(corner.faces_to, lap).into_iter().skip(1).collect()]),
            tail: None,
            through: false,
            back: None,
            outline: [[false, true]; 2],
        });
    }
    // The cut lies within the piece after: that begins level with where
    // its outside comes to the cut, and from there its inside goes back
    // to the corner and its outside back along the cut, to a point.
    let level = (outer.at(lap) - inner.at(corner.to)).dot(corner.way_out);
    let begins = corner.to + level;
    let straight = inner.at(corner.to) + corner.way_out * level;
    if level < 1e-6 || begins > inner.length() - 1e-6 || inner.at(begins).distance(straight) > 0.05 {
        return None;
    }
    let mut inside: Vec<Point> = inner.slice(begins, corner.from).into_iter().skip(1).collect();
    let tip = *onto.first()?;
    inside.push(tip);
    Some(Cut {
        before,
        after: Some([inside, vec![tip]]),
        tail: None,
        through: false,
        back: Some([begins, lap]),
        outline: [[false, true], [false, false]],
    })
}

/// A column cut where its inside turns to go across a mouth: the piece
/// before runs straight on, its inside edge continued to the outline,
/// and what's past that is the tail, for the stroke whose mouth it is;
/// or, where the column goes on past the mouth as a stroke of its own,
/// that's capped by the piece before as any corner is.
fn mouth_cut(inner: &Side, outer: &Side, corner: &Corner) -> Option<Cut> {
    if corner.faces_to > corner.faces_from + 1e-6
        && let Some(capped) = cap(inner, outer, corner)
    {
        return Some(capped);
    }
    let mouth = corner.mouth?;
    let (at, mouth_end) = (inner.at(corner.from), inner.at(mouth.to));
    // The column's outline from where the outside faces the cut, round
    // its end, and back along the inside to the far end of the mouth.
    let mut round = outer.slice(corner.faces_from, outer.length());
    // (Its end is the letter's outline as its sides are, and in steps
    // as short as theirs: a long step is across a mouth.)
    if let (Some(&from), Some(&to)) = (round.last(), inner.pts.last()) {
        let steps = (from.distance(to) / (MOUTH_LEAST / 2.0)).ceil().max(1.0) as usize;
        round.extend((1..steps).map(|k| from.lerp(to, k as f64 / steps as f64)));
    }
    round.extend(inner.slice(inner.length(), corner.to));
    round.dedup_by(|b, a| a.distance(*b) < 1e-9);
    let round = Side::new(round);
    let edge = round.hit(at, corner.way_in, 0.0, round.length())?;
    let wide = at.distance(outer.at(corner.faces_from));
    let lapped = at + corner.out_in * CAP_OVER.min(wide * CAP_OVER_SHARE);
    // (From where the mouth begins: back through the bend into it.)
    let mut onto: Vec<Point> = inner.slice(mouth.from, corner.from).into_iter().skip(1).collect();
    let lap = match round.hit(lapped, corner.way_in, 0.0, edge) {
        Some(lap) => {
            onto.extend([lapped, round.at(lap)]);
            lap
        }
        None => {
            onto.push(round.at(edge));
            edge
        }
    };
    Some(Cut {
        before: Some([vec![round.at(edge)], round.on_to(edge)]),
        after: None,
        tail: Some(Tail {
            mouth: [mouth_end, inner.at(mouth.from)],
            on: [round.slice(round.length(), lap).into_iter().skip(1).collect(), onto],
            outline: [true, false],
        }),
        through: false,
        back: None,
        outline: [[false, true], [false, false]],
    })
}

/// Two pieces that meet end to end made one: the second goes on from
/// where the first ends.
fn joined(first: Leg, second: Leg) -> Leg {
    let (la, lb) = (long(&first.side[0]), long(&first.side[1]));
    let mut straight = first.straight;
    straight.extend(second.straight);
    let mut sync = first.sync;
    sync.push((la, lb));
    sync.extend(second.sync.iter().map(|&(a, b)| (a + la, b + lb)));
    let run_on = |mut side: Vec<Point>, more: &[Point]| {
        let from = usize::from(
            side.last()
                .zip(more.first())
                .is_some_and(|(p, q)| p.distance(*q) < 1e-6),
        );
        side.extend_from_slice(&more[from..]);
        side
    };
    let [a, b] = first.side;
    Leg {
        side: [run_on(a, &second.side[0]), run_on(b, &second.side[1])],
        sync,
        straight,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Area, FillRule, pt};
    use crate::model::SatinCorners;
    use crate::stitch::satin::{SatinParams, satin};

    /// How far a column's lines across are from lying all one way,
    /// degrees.
    fn spread(rails: &Rails) -> f64 {
        let across: Vec<Point> = (rails.across(0.4).iter())
            .filter(|line| line[0].distance(line[1]) >= 1.0)
            .map(|line| (line[1] - line[0]).normalized())
            .collect();
        let Some(&first) = across.first() else { return 0.0 };
        (across.iter())
            .map(|way| first.cross(*way).atan2(first.dot(*way)).abs().to_degrees())
            .fold(0.0, f64::max)
    }

    fn covered(whole: &Rails, pieces: &[Rails]) -> f64 {
        let area = |rails: &Rails| Area::from_rings(&rails.outline(), FillRule::NonZero);
        let whole = area(whole);
        let mut all = Area::empty();
        for piece in pieces {
            all = all.union(&area(piece));
        }
        whole.intersection(&all).area() / whole.area()
    }

    /// The most needle points of the pieces' satin within 0.3 mm of one
    /// of them.
    fn crowd(pieces: &[Rails]) -> usize {
        let params = SatinParams::default();
        let points: Vec<Point> = (pieces.iter())
            .flat_map(|piece| {
                let sewn = satin(piece, &params, false);
                sewn.points[sewn.underlay..].to_vec()
            })
            .collect();
        (points.iter())
            .map(|p| points.iter().filter(|q| p.distance(**q) <= 0.3).count())
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn a_line_with_a_sharp_corner_is_two_straight_pieces_one_capped_by_the_other() {
        // A V drawn as a line, 3 mm wide: its arms 30 degrees apart.
        let line = [pt(-4.0, -15.0), pt(0.0, 0.0), pt(4.0, -15.0)];
        let whole = Rails::from_centerline(&line, false, 3.0).unwrap();
        let pieces = Rails::legs(&line, false, 3.0, SatinCorners::Divided);
        assert_eq!(pieces.len(), 2);
        for piece in &pieces {
            assert!(
                spread(piece) < 1.0,
                "a piece's stitches turn {:.1} degrees",
                spread(piece)
            );
        }
        // Nothing of the column is left bare, the corner's point too.
        let cover = covered(&whole, &pieces);
        assert!(cover > 0.98, "{cover:.3} of the column is covered");
        let holes = crowd(&pieces);
        assert!(holes <= 5, "{holes} holes together");
        // One runs through to the point, and is the longer for it.
        let long = |piece: &Rails| piece.span();
        assert!((long(&pieces[0]) - long(&pieces[1])).abs() > 2.0);
    }

    #[test]
    fn a_corner_is_never_mitred_one_piece_runs_through_and_the_other_ends_under_its_side() {
        let params = SatinParams::default();
        // An L drawn as its two sides, 3 mm wide: the upright runs
        // whole to the outside, and the foot ends on its side.
        let whole = Rails::from_pair(
            &[pt(1.5, -20.0), pt(1.5, -1.5), pt(15.0, -1.5)],
            &[pt(-1.5, -20.0), pt(-1.5, 1.5), pt(15.0, 1.5)],
            false,
        )
        .unwrap();
        let pieces = whole.cornered(SatinCorners::Divided);
        assert_eq!(pieces.len(), 2);
        let ends_square = |piece: &Rails| {
            let across = piece.across(0.4);
            let (first, last) = (across[0], across[across.len() - 1]);
            first[0].distance(first[1]) > 2.9 && last[0].distance(last[1]) > 2.9
        };
        assert!(ends_square(&pieces[0]), "the upright ends squarely");
        let reach = (pieces[0].a.iter().chain(&pieces[0].b))
            .map(|p| p.y)
            .fold(f64::MIN, f64::max);
        assert!((reach - 1.5).abs() < 0.01, "the upright runs on to {reach}");
        // The foot begins 0.4 mm under the upright's side, which is at
        // 1.5: one row of its own stitches there, no more.
        let under = (pieces[1].a.iter().chain(&pieces[1].b))
            .map(|p| p.x)
            .fold(f64::MAX, f64::min);
        assert!((under - 1.1).abs() < 0.01, "the foot begins at {under}");
        assert!(covered(&whole, &pieces) > 0.99);
        assert!(crowd(&pieces) <= 4);
        // A bend of 60 degrees is no mitre either: of two pieces as
        // wide, the longer, here the slanted one, runs through to the
        // outside's corner, and the other comes to a point along its
        // side, its stitches still its own.
        let whole = Rails::from_pair(
            &[pt(-12.0, 1.5), pt(0.866, 1.5), pt(11.299, -16.57)],
            &[pt(-12.0, -1.5), pt(-0.866, -1.5), pt(8.701, -18.07)],
            false,
        )
        .unwrap();
        let pieces = whole.cornered(SatinCorners::Divided);
        assert_eq!(pieces.len(), 2);
        // (The outside's corner is at 0.866, and the slanted piece's
        // inside edge continued comes to the outside at -2.598.)
        let least = |piece: &Rails| piece.a.iter().chain(&piece.b).map(|p| p.x).fold(f64::MAX, f64::min);
        let most = |piece: &Rails| {
            let outside = piece.a.iter().chain(&piece.b).filter(|p| p.y > 1.4);
            outside.map(|p| p.x).fold(f64::MIN, f64::max)
        };
        assert!(
            least(&pieces[1]) < -1.8,
            "the slanted piece runs on to {}",
            least(&pieces[1])
        );
        assert!(
            most(&pieces[0]) < -1.8,
            "the level piece's outside ends at {}, short of the outside's corner",
            most(&pieces[0])
        );
        assert!(!ends_square(&pieces[0]), "the level piece comes to a point");
        assert!(spread(&pieces[0]) < 1.0);
        // The slanted piece ends on the outline, which lies 30 degrees
        // off its stitches there: its last stitches turn to lie along
        // it, and the last of them is on it, from where its inside
        // edge came to the outline to the outside's corner. They aren't
        // stepped along it.
        let (a, b) = (&pieces[1].a, &pieces[1].b);
        let end = if a[0].y > a[a.len() - 1].y {
            [a[0], b[0]]
        } else {
            [a[a.len() - 1], b[b.len() - 1]]
        };
        assert!(
            end.iter().all(|p| (p.y - 1.5).abs() < 0.01),
            "the slanted piece's last stitch is from {:?} to {:?}",
            end[0],
            end[1]
        );
        assert!(end[0].distance(end[1]) > 3.4, "it's {} long", end[0].distance(end[1]));
        let turned = spread(&pieces[1]);
        assert!((25.0..31.0).contains(&turned), "its stitches turn {turned} degrees");
        assert!(covered(&whole, &pieces) > 0.99);
        assert!(crowd(&pieces) <= 4);
        // A piece cut at a slant has its stitches as far apart as any,
        // measured square across them: as many as its length takes.
        let stitches = satin(&pieces[0], &params, false).points.len() as f64 / 2.0;
        let long = pieces[0]
            .a
            .iter()
            .chain(&pieces[0].b)
            .map(|p| p.x)
            .fold(f64::MIN, f64::max)
            + 12.0;
        assert!(
            (stitches - long / params.spacing).abs() <= 3.0,
            "{stitches} stitches along {long:.1} mm at {} apart",
            params.spacing
        );
        // Which of the two runs through is the column's own, and not
        // how it lies on the cloth: turned a quarter round and by an
        // angle that's no part of a turn, the same piece is the longer
        // by as much. Two as wide and as long, an L with its arms
        // alike, too.
        let alike = Rails::from_pair(
            &[pt(1.5, -15.0), pt(1.5, -1.5), pt(15.0, -1.5)],
            &[pt(-1.5, -15.0), pt(-1.5, 1.5), pt(15.0, 1.5)],
            false,
        )
        .unwrap();
        for shape in [&whole, &alike] {
            let upright: Vec<f64> = (shape.cornered(SatinCorners::Divided).iter())
                .map(Rails::span)
                .collect();
            for degrees in [90.0_f64, 37.0, 180.0, -53.0] {
                let by = degrees.to_radians();
                let turned = Rails::from_pair(
                    &shape.a.iter().map(|p| p.rotated(by)).collect::<Vec<Point>>(),
                    &shape.b.iter().map(|p| p.rotated(by)).collect::<Vec<Point>>(),
                    false,
                )
                .unwrap();
                let spans: Vec<f64> = (turned.cornered(SatinCorners::Divided).iter())
                    .map(Rails::span)
                    .collect();
                assert_eq!(spans.len(), upright.len());
                for (was, is) in upright.iter().zip(&spans) {
                    assert!(
                        (was - is).abs() < 0.01,
                        "turned by {degrees}: a piece {is} long for {was}"
                    );
                }
            }
        }
        // And a curve is no corner: a ring is left as it is.
        let ring: Vec<Point> = (0..=72)
            .map(|k| (k as f64 * 5.0).to_radians())
            .map(|t| pt(10.0 * t.cos(), 10.0 * t.sin()))
            .collect();
        let round = Rails::from_centerline(&ring, true, 3.0).unwrap();
        assert_eq!(round.cornered(SatinCorners::Divided), vec![round.clone()]);
    }
}
