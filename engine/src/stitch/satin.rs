//! The satin stitch: a column of stitches from side to side.
//!
//! A column is two [`Rails`], its two sides. The needle goes from one to
//! the other and back, a little further along each time. Underlay, when
//! asked for, is sewn first and along the same column.

use crate::geom::polyline::{self, Measured};
use crate::geom::{Point, distance_to_segment, segment_intersection};
use crate::model::defaults::{PATTERN_MARGIN, UNDERLAY_INSET, UNDERLAY_LENGTH, UNDERLAY_SPACING};
use crate::model::{SatinCorners, SatinPattern, SatinStyle, SatinUnderlay};
use crate::stitch::Layer;
use crate::stitch::satin_pattern::{self, Figure};

mod divide;

pub use divide::divided;

/// The two sides of a satin column, drawn in the same direction.
#[derive(Clone, Debug, PartialEq)]
pub struct Rails {
    pub a: Vec<Point>,
    pub b: Vec<Point>,
    /// The column is a loop: each rail ends where it starts (and is
    /// written with its first point repeated at the end).
    pub closed: bool,
    /// Places that face each other across the column, as the distance
    /// along `a` and the distance along `b`, in order. Between them (and
    /// before the first and after the last) the rails are matched in
    /// proportion. None: matched end to end.
    pub sync: Vec<(f64, f64)>,
    /// Where the column is a straight piece cut at a slant (a piece of
    /// one divided at a corner: see [`Rails::divided`]): for each
    /// stretch between two of `sync`'s places (the first, from the
    /// column's start; one more than `sync` has, to its end), whether
    /// its stitches all lie one way there. The column's length is then
    /// measured square across them, and not along its sides: a side cut
    /// at a slant is longer than the piece is. None: nowhere.
    pub straight: Vec<bool>,
}

/// How far along `rail` a line first crosses it, where it does: where a
/// rung laid across a column says a place on that side is.
pub fn crossing(rail: &[Point], line: &[Point]) -> Option<f64> {
    let mut along = 0.0;
    let mut first: Option<f64> = None;
    for side in rail.windows(2) {
        let length = side[0].distance(side[1]);
        for step in line.windows(2) {
            if let Some((t, _)) = segment_intersection(side[0], side[1], step[0], step[1]) {
                let here = along + t * length;
                first = Some(first.map_or(here, |f| f.min(here)));
            }
        }
        along += length;
    }
    first
}

/// A line with each bend too tight for a column to turn round made the
/// one corner it looks (a notch drawn as a tiny curve, as an outline's
/// often is, has many points and none that turns sharply by itself):
/// where the line turns one way more than a corner does
/// ([`CORNER_TURN`]) within `reach` mm of itself, the points of the bend
/// are the one point where the lines into it and out of it meet; or,
/// where those would meet far off or never (a hairpin), the point in
/// the middle of the bend. `pts`: a loop's without its first repeated.
fn sharpened(pts: &[Point], closed: bool, reach: f64) -> Vec<Point> {
    let n = pts.len();
    if n < 4 || reach <= 0.0 {
        return pts.to_vec();
    }
    let at = |i: usize| pts[i % n];
    // How much the line turns at each point, and which way.
    let turns: Vec<f64> = (0..n)
        .map(|i| {
            if !closed && (i == 0 || i == n - 1) {
                return 0.0;
            }
            let before = (at(i) - at(i + n - 1)).normalized();
            let after = (at(i + 1) - at(i)).normalized();
            before.cross(after).atan2(before.dot(after))
        })
        .collect();
    // Round each point, the points before it and after it that turn the
    // same way within half the reach of it, and how much they all turn.
    let bend = |k: usize| -> (usize, usize, f64) {
        let (mut back, mut on, mut turned) = (0, 0, turns[k]);
        let mut far = 0.0;
        while back + on + 1 < n && (closed || k > back) {
            let i = k + n - back - 1;
            far += at(i).distance(at(i + 1));
            if far > reach / 2.0 || turns[i % n] * turns[k] <= 0.0 {
                break;
            }
            turned += turns[i % n];
            back += 1;
        }
        far = 0.0;
        while back + on + 1 < n && (closed || k + on + 1 < n) {
            let i = k + on + 1;
            far += at(i - 1).distance(at(i));
            if far > reach / 2.0 || turns[i % n] * turns[k] <= 0.0 {
                break;
            }
            turned += turns[i % n];
            on += 1;
        }
        (back, on, turned)
    };
    // The tightest first; none of a bend's points in another.
    let mut bends: Vec<(usize, usize, usize, f64)> = (0..n)
        .filter(|&k| turns[k] != 0.0)
        .map(|k| {
            let (back, on, turned) = bend(k);
            (k, back, on, turned)
        })
        .filter(|&(_, back, on, turned)| back + on > 0 && turned.abs() > CORNER_TURN)
        .collect();
    bends.sort_by(|p, q| q.3.abs().total_cmp(&p.3.abs()).then(p.0.cmp(&q.0)));
    // Which corner each point is made (none: it stays).
    let mut made: Vec<Option<Point>> = vec![None; n];
    let mut taken = vec![false; n];
    let mut first: Vec<bool> = vec![false; n];
    for (k, back, on, _) in bends {
        let (from, to) = (k + n - back, k + n + on);
        if (from..=to).any(|i| taken[i % n]) {
            continue;
        }
        // Where the line into the bend and the line out of it meet.
        let (enters, leaves) = (at(from), at(to));
        let (coming, going) = (
            (enters - at(from + n - 1)).normalized(),
            (at(to + 1) - leaves).normalized(),
        );
        let turned = coming.cross(going);
        let between = leaves - enters;
        let meet = (turned.abs() > 0.17)
            .then(|| (between.cross(going) / turned, coming.cross(between) / turned))
            .filter(|&(on, back)| (0.0..=2.0 * reach).contains(&on) && (0.0..=2.0 * reach).contains(&back))
            .map(|(on, _)| enters + coming * on);
        let corner = meet.unwrap_or(at(k));
        for i in from..=to {
            taken[i % n] = true;
            made[i % n] = Some(corner);
        }
        first[from % n] = true;
    }
    (0..n)
        .filter(|&i| !taken[i] || first[i])
        .map(|i| made[i].unwrap_or(pts[i]))
        .collect()
}

/// A sharp corner of a column: which point of each of its sides, and
/// whether the first side's is the one on the outside of the turn.
#[derive(Clone, Copy, Debug)]
struct Corner {
    a: usize,
    b: usize,
    a_outside: bool,
}

/// How sharply both sides of a column turn at a corner, radians (50°).
const CORNER_TURN: f64 = 0.87;
/// Where a line's column is divided at its corners, how far the column
/// that begins on another's side there runs back under it, mm, and no
/// further than this share of its width. (As a column found in a shape
/// is divided: see [`divide`].)
const LEG_OVER: f64 = 0.4;
const LEG_OVER_SHARE: f64 = 0.4;
/// How finely a middle line is cut up before its sides are drawn, mm.
const CENTERLINE_STEP: f64 = 0.5;
/// A corner's rail goes no further out than this many half-widths.
const MITER_LIMIT: f64 = 2.0;

impl Rails {
    /// The column `width` wide along a middle line. A closed line is
    /// given without its first point repeated.
    pub fn from_centerline(line: &[Point], closed: bool, width: f64) -> Option<Rails> {
        let mut pts = line.to_vec();
        pts.dedup_by(|b, a| a.distance(*b) < 1e-9);
        if closed && pts.len() > 2 && pts[0].distance(pts[pts.len() - 1]) < 1e-9 {
            pts.pop();
        }
        if pts.len() < 2 || width <= 0.0 || (closed && pts.len() < 3) {
            return None;
        }
        // Finer pieces, with every drawn point kept: the rails then
        // follow a curve closely, and each piece of one rail faces the
        // same piece of the other.
        let mut fine = Vec::new();
        let n = pts.len();
        let segments = if closed { n } else { n - 1 };
        for i in 0..segments {
            let (p, q) = (pts[i], pts[(i + 1) % n]);
            let parts = (p.distance(q) / CENTERLINE_STEP).ceil().max(1.0) as usize;
            for k in 0..parts {
                fine.push(p.lerp(q, k as f64 / parts as f64));
            }
        }
        if !closed {
            fine.push(pts[n - 1]);
        }
        let mut a = polyline::offset(&fine, -width / 2.0, closed, MITER_LIMIT);
        let mut b = polyline::offset(&fine, width / 2.0, closed, MITER_LIMIT);
        if closed {
            a.push(a[0]);
            b.push(b[0]);
        }
        let (ma, mb) = (Measured::new(&a), Measured::new(&b));
        let sync = (1..a.len() - 1).map(|i| (ma.along(i), mb.along(i))).collect();
        Some(Rails {
            a,
            b,
            closed,
            sync,
            straight: Vec::new(),
        })
    }

    /// The column between two drawn sides. The second is turned round if
    /// it was drawn the other way. `closed`: both are loops (given
    /// without their first points repeated).
    pub fn from_pair(a: &[Point], b: &[Point], closed: bool) -> Option<Rails> {
        if a.len() < 2 || b.len() < 2 {
            return None;
        }
        let mut a = a.to_vec();
        let mut b = b.to_vec();
        if closed {
            // Wound the same way, and started at facing points.
            if (polyline::signed_area(&a) > 0.0) != (polyline::signed_area(&b) > 0.0) {
                b.reverse();
            }
            let near = (0..b.len())
                .min_by(|&i, &j| a[0].distance(b[i]).total_cmp(&a[0].distance(b[j])))
                .unwrap_or(0);
            b = polyline::rotate_ring(&b, near);
            a.push(a[0]);
            b.push(b[0]);
        } else {
            let (a0, a1, b0, b1) = (a[0], a[a.len() - 1], b[0], b[b.len() - 1]);
            if a0.distance(b1) + a1.distance(b0) < a0.distance(b0) + a1.distance(b1) {
                b.reverse();
            }
        }
        Some(Rails {
            a,
            b,
            closed,
            sync: Vec::new(),
            straight: Vec::new(),
        })
    }

    /// The same column with `rungs` laid across it: where a rung crosses
    /// the two rails, those two places face each other, and a stitch
    /// there lies along the rung. A rung that misses a rail says
    /// nothing, and neither does one that crosses the rungs before it.
    pub fn with_rungs(mut self, rungs: &[Vec<Point>]) -> Rails {
        let mut facing: Vec<(f64, f64)> = rungs
            .iter()
            .filter_map(|rung| Some((crossing(&self.a, rung)?, crossing(&self.b, rung)?)))
            .collect();
        facing.sort_by(|p, q| p.0.total_cmp(&q.0));
        let mut sync: Vec<(f64, f64)> = Vec::with_capacity(facing.len());
        for (a, b) in facing {
            if sync.last().is_none_or(|last| a > last.0 && b > last.1) {
                sync.push((a, b));
            }
        }
        if !sync.is_empty() {
            self.sync = sync;
            self.straight.clear();
        }
        self
    }

    /// The two places that face each other across the column `at`
    /// along it (see [`Rails::span`]), one on each side, as its stitches
    /// lie there; and how far along each side they are.
    pub fn facing_at(&self, at: f64) -> ([Point; 2], [f64; 2]) {
        let across = Column::new(self).at(at);
        ([across.a, across.b], [across.along_a, across.along_b])
    }

    /// The column's width, averaged along it.
    pub fn mean_width(&self) -> f64 {
        let col = Column::new(self);
        let n = 24;
        (0..=n)
            .map(|k| col.at(col.length * k as f64 / n as f64).width())
            .sum::<f64>()
            / (n + 1) as f64
    }

    /// How long the column is, along its middle.
    pub fn length(&self) -> f64 {
        (polyline::length(&self.a) + polyline::length(&self.b)) / 2.0
    }

    /// A strip of the column along it: from `from` of the way across
    /// (0, its first side; 1, its second) to `to`. None, of no width.
    pub fn strip(&self, from: f64, to: f64) -> Option<Rails> {
        let column = Column::new(self);
        if column.length < 1e-9 || (to - from).abs() < 1e-9 {
            return None;
        }
        let steps = (column.length / CENTERLINE_STEP).ceil().max(1.0) as usize;
        let (mut a, mut b) = (Vec::with_capacity(steps + 1), Vec::with_capacity(steps + 1));
        let place = |k: usize| column.length * k as f64 / steps as f64;
        for k in 0..=steps {
            let across = column.at(place(k));
            a.push(across.a.lerp(across.b, from));
            b.push(across.a.lerp(across.b, to));
        }
        let (ma, mb) = (Measured::new(&a), Measured::new(&b));
        let sync = (1..a.len() - 1).map(|i| (ma.along(i), mb.along(i))).collect();
        let straight = column.straight_between((0..=steps).map(place));
        Some(Rails {
            a,
            b,
            closed: self.closed,
            sync,
            straight,
        })
    }

    /// How long the column is as its stitches are counted along it:
    /// along the longer of its sides, bend by bend.
    pub fn span(&self) -> f64 {
        Column::new(self).length
    }

    /// The stretch of an open column from `from` to `to` along it (see
    /// [`Rails::span`]). None, of a loop or of no length.
    pub fn stretch(&self, from: f64, to: f64) -> Option<Rails> {
        let column = Column::new(self);
        let (from, to) = (from.clamp(0.0, column.length), to.clamp(0.0, column.length));
        if self.closed || to - from < 1e-6 {
            return None;
        }
        let steps = ((to - from) / CENTERLINE_STEP).ceil().max(1.0) as usize;
        let (mut a, mut b) = (Vec::with_capacity(steps + 1), Vec::with_capacity(steps + 1));
        let place = |k: usize| from + (to - from) * k as f64 / steps as f64;
        for k in 0..=steps {
            let across = column.at(place(k));
            a.push(across.a);
            b.push(across.b);
        }
        let (ma, mb) = (Measured::new(&a), Measured::new(&b));
        let sync = (1..a.len() - 1).map(|i| (ma.along(i), mb.along(i))).collect();
        let straight = column.straight_between((0..=steps).map(place));
        Some(Rails {
            a,
            b,
            closed: false,
            sync,
            straight,
        })
    }

    /// The place half way across the column, `at` along it (see
    /// [`Rails::span`]).
    pub fn middle_at(&self, at: f64) -> Point {
        Column::new(self).at(at).middle()
    }

    /// The column's middle, a point every half millimetre or so along
    /// it, each with half the column's width there.
    pub fn middle_line(&self) -> Vec<(Point, f64)> {
        (Column::new(self).pairs(CENTERLINE_STEP, false).iter())
            .map(|across| (across.middle(), across.width() / 2.0))
            .collect()
    }

    /// Where along the column (see [`Rails::span`]) a place is nearest,
    /// and how far off the column it is: nothing, between its sides.
    pub fn along(&self, p: Point) -> (f64, f64) {
        let column = Column::new(self);
        let middle: Vec<Point> = column
            .pairs(CENTERLINE_STEP, false)
            .iter()
            .map(Across::middle)
            .collect();
        let Some(near) = polyline::nearest(&middle, p) else {
            return (0.0, f64::INFINITY);
        };
        let step = column.length / (middle.len() - 1).max(1) as f64;
        let (from, to) = (middle[near.segment], middle[(near.segment + 1).min(middle.len() - 1)]);
        let share = if from.distance(to) < 1e-9 {
            0.0
        } else {
            from.distance(near.point) / from.distance(to)
        };
        let at = ((near.segment as f64 + share) * step).clamp(0.0, column.length);
        (at, (near.distance - column.at(at).width() / 2.0).max(0.0))
    }

    /// The column as so many, one for each stretch between its sharp
    /// corners, made to meet at them as `how` says (see
    /// [`SatinCorners`]). A corner is where both its sides turn
    /// sharply, facing each other. Without one, or left to turn round
    /// them, it's the column as it is.
    pub fn cornered(&self, how: SatinCorners) -> Vec<Rails> {
        if how == SatinCorners::Divided {
            return self.divided();
        }
        let corners = if how == SatinCorners::Auto {
            Vec::new()
        } else {
            self.corners()
        };
        if corners.is_empty() {
            return vec![self.clone()];
        }
        // Each rail without the point a loop repeats.
        let open = |rail: &[Point]| {
            if self.closed {
                rail[..rail.len() - 1].to_vec()
            } else {
                rail.to_vec()
            }
        };
        let (a, b) = (open(&self.a), open(&self.b));
        // The points of a rail from one place to another, round the loop
        // where it's past its end.
        let stretch = |rail: &[Point], from: usize, to: usize| -> Vec<Point> {
            if to > from {
                rail[from..=to].to_vec()
            } else {
                rail[from..].iter().chain(&rail[..=to]).copied().collect()
            }
        };
        // Each leg: the corner it starts at and the one it ends at.
        let mut legs: Vec<(Option<Corner>, Option<Corner>)> = Vec::new();
        if self.closed {
            for (k, &corner) in corners.iter().enumerate() {
                legs.push((Some(corner), Some(corners[(k + 1) % corners.len()])));
            }
        } else {
            legs.push((None, Some(corners[0])));
            legs.extend(corners.windows(2).map(|pair| (Some(pair[0]), Some(pair[1]))));
            legs.push((Some(corners[corners.len() - 1]), None));
        }
        let mut made = Vec::with_capacity(legs.len());
        for (start, end) in legs {
            let mut leg = [
                stretch(&a, start.map_or(0, |c| c.a), end.map_or(a.len() - 1, |c| c.a)),
                stretch(&b, start.map_or(0, |c| c.b), end.map_or(b.len() - 1, |c| c.b)),
            ];
            if leg[0].len() < 2 || leg[1].len() < 2 {
                continue;
            }
            // Which of the two sides is the outside of each corner.
            let outside = |corner: Corner| usize::from(!corner.a_outside);
            if how != SatinCorners::Mitred {
                if let Some(out) = start.map(outside) {
                    let (o, i) = (leg[out][0], leg[1 - out][0]);
                    let leaving = (leg[out][1] - o).normalized();
                    let past = (i - o).dot(leaving);
                    if how == SatinCorners::Cut {
                        // (From square with the inside, on.)
                        let outer = Measured::new(&leg[out]);
                        let kept = outer.slice(past.clamp(0.0, outer.length() * 0.95), outer.length());
                        leg[out] = kept;
                    } else {
                        leg[1 - out].insert(0, i - leaving * past);
                    }
                }
                if let Some(out) = end.map(outside) {
                    let (o, i) = (leg[out][leg[out].len() - 1], leg[1 - out][leg[1 - out].len() - 1]);
                    let arriving = (o - leg[out][leg[out].len() - 2]).normalized();
                    leg[1 - out].push(i + arriving * (o - i).dot(arriving));
                }
                let facing = Rails::facing(&leg[0], &leg[1]);
                let [leg_a, leg_b] = leg;
                made.push(Rails::synced(leg_a, leg_b, facing));
            } else {
                // (Across the column, not across the mitre: before the
                // points of it are added.)
                let facing = Rails::facing(&leg[0], &leg[1]);
                made.push(Rails::mitred(leg, facing, start.map(outside), end.map(outside)));
            }
        }
        made
    }

    /// The columns `width` wide along a middle line, one for each
    /// stretch of it between its sharp corners, made to meet at them as
    /// `how` says (see [`SatinCorners`]). Left to turn round its
    /// corners, or without any, it's the one column (see
    /// [`Rails::from_centerline`]).
    pub fn legs(line: &[Point], closed: bool, width: f64, how: SatinCorners) -> Vec<Rails> {
        let mut pts = line.to_vec();
        pts.dedup_by(|b, a| a.distance(*b) < 1e-9);
        if closed && pts.len() > 2 && pts[0].distance(pts[pts.len() - 1]) < 1e-9 {
            pts.pop();
        }
        let n = pts.len();
        let whole = || {
            Rails::from_centerline(line, closed, width)
                .into_iter()
                .collect::<Vec<Rails>>()
        };
        if how == SatinCorners::Auto || n < 3 || width <= 0.0 {
            return whole();
        }
        // (A bend too tight for the column to turn round is a corner.)
        let pts = sharpened(&pts, closed, width / 2.0);
        let n = pts.len();
        if n < 3 {
            return whole();
        }
        // How much the line turns at each of its points (none, at the
        // ends of an open one).
        let turn = |i: usize| -> f64 {
            if !closed && (i == 0 || i == n - 1) {
                return 0.0;
            }
            let before = (pts[i] - pts[(i + n - 1) % n]).normalized();
            let after = (pts[(i + 1) % n] - pts[i]).normalized();
            before.dot(after).clamp(-1.0, 1.0).acos()
        };
        let corners: Vec<usize> = (0..n).filter(|&i| turn(i) > CORNER_TURN).collect();
        if corners.is_empty() {
            return whole();
        }
        // Each stretch: from which point to which, and whether it
        // starts and ends at a corner.
        let mut stretches: Vec<(usize, usize, bool, bool)> = Vec::new();
        if closed {
            for (k, &from) in corners.iter().enumerate() {
                stretches.push((from, corners[(k + 1) % corners.len()], true, true));
            }
        } else {
            stretches.push((0, corners[0], false, true));
            stretches.extend(corners.windows(2).map(|pair| (pair[0], pair[1], true, true)));
            stretches.push((corners[corners.len() - 1], n - 1, true, false));
        }
        let half = width / 2.0;
        // How far past a corner a column runs to be square with the
        // outside of it (no further than its own width, at a point).
        let past = |i: usize| (half * (turn(i) / 2.0).tan()).min(width);
        // The point a mitred corner comes to: where the outsides of the
        // two columns meet, out along the line between them; or, at a
        // corner so sharp they'd meet far off, as far out as the two
        // would reach, so that both still come to the one point.
        let tip = |i: usize| {
            let before = (pts[i] - pts[(i + n - 1) % n]).normalized();
            let after = (pts[(i + 1) % n] - pts[i]).normalized();
            let out = (before - after).normalized();
            let far = half / (turn(i) / 2.0).cos().max(1e-9);
            pts[i] + out * far.min(half.hypot(width))
        };
        // Divided, no corner is mitred: the column before it runs on,
        // square with the outside, and the one after begins on its
        // side, a little under it.
        let mitred = how == SatinCorners::Mitred;
        let lap = if how == SatinCorners::Divided {
            LEG_OVER.min(width * LEG_OVER_SHARE)
        } else {
            0.0
        };
        let mut made = Vec::with_capacity(stretches.len());
        for (from, to, starts, ends) in stretches {
            let mut piece: Vec<Point> = if to > from {
                pts[from..=to].to_vec()
            } else {
                pts[from..].iter().chain(&pts[..=to]).copied().collect()
            };
            if piece.len() < 2 {
                continue;
            }
            let last = piece.len() - 1;
            let (leaving, arriving) = (
                (piece[1] - piece[0]).normalized(),
                (piece[last] - piece[last - 1]).normalized(),
            );
            // Which way the line goes on past each end of the piece.
            let (came, goes) = (
                (pts[from] - pts[(from + n - 1) % n]).normalized(),
                (pts[(to + 1) % n] - pts[to]).normalized(),
            );
            let (at_start, at_end) = (piece[0], piece[last]);
            if ends {
                piece[last] = at_end + arriving * past(to);
            }
            if starts {
                // (Cut: begun against the side of the column before.)
                let back = if matches!(how, SatinCorners::Cut | SatinCorners::Divided) {
                    lap - past(from)
                } else {
                    past(from)
                };
                let room = piece[0].distance(piece[1]) * 0.9;
                piece[0] = at_start - leaving * back.max(-room);
            }
            let Some(rails) = Rails::from_centerline(&piece, false, width) else {
                continue;
            };
            if !mitred {
                made.push(rails);
                continue;
            }
            // Mitred: the inside of each corner is cut back to where
            // the two columns' insides meet. (Which places face each
            // other stays as the line has them, point for point: the
            // nearest place across would be the column's other end,
            // where it comes back to the corner it left.)
            let mut facing = rails.sync;
            let mut leg = [rails.a, rails.b];
            let mut outside = [None, None];
            fn along(place: &mut (f64, f64), side: usize) -> &mut f64 {
                if side == 0 { &mut place.0 } else { &mut place.1 }
            }
            if ends {
                let out = usize::from((leg[0][leg[0].len() - 1] - leg[1][leg[1].len() - 1]).dot(arriving - goes) < 0.0);
                let inner = Measured::new(&leg[1 - out]);
                let keep = (inner.length() - 2.0 * past(to)).max(inner.length() * 0.05);
                let kept = inner.slice(0.0, keep);
                leg[1 - out] = kept;
                facing.retain_mut(|place| *along(place, 1 - out) < keep - 1e-6);
                let last = leg[out].len() - 1;
                leg[out][last] = tip(to);
                outside[1] = Some(out);
            }
            if starts {
                let out = usize::from((leg[0][0] - leg[1][0]).dot(came - leaving) < 0.0);
                let inner = Measured::new(&leg[1 - out]);
                let cut = (2.0 * past(from)).min(inner.length() * 0.95);
                let kept = inner.slice(cut, inner.length());
                leg[1 - out] = kept;
                facing.retain_mut(|place| {
                    *along(place, 1 - out) -= cut;
                    *along(place, 1 - out) > 1e-6
                });
                // (The outside begins at the point: what faces what
                // along it is as much further along as that makes it.)
                let further = tip(from).distance(leg[out][1]) - leg[out][0].distance(leg[out][1]);
                leg[out][0] = tip(from);
                for place in &mut facing {
                    *along(place, out) += further;
                }
                outside[0] = Some(out);
            }
            if leg[0].len() >= 2 && leg[1].len() >= 2 {
                made.push(Rails::mitred(leg, facing, outside[0], outside[1]));
            }
        }
        made
    }

    /// A column that comes to a point at a mitred corner: `leg`'s two
    /// sides, each ending at its corner of the column, where `start` and
    /// `end` say which of them (0 or 1) is on the outside of the corner
    /// the column starts or ends at, and `facing` which places of the
    /// two face each other across the column, as how far along each.
    /// The inside is taken on along the mitre to the outside's corner,
    /// and the stitches stay square to the column, shorter and shorter
    /// into the point.
    fn mitred(
        mut leg: [Vec<Point>; 2],
        mut facing: Vec<(f64, f64)>,
        start: Option<usize>,
        end: Option<usize>,
    ) -> Rails {
        if let Some(out) = start {
            let tip = leg[out][0];
            let added = tip.distance(leg[1 - out][0]);
            leg[1 - out].insert(0, tip);
            for place in &mut facing {
                if out == 0 {
                    place.1 += added;
                } else {
                    place.0 += added;
                }
            }
        }
        if let Some(out) = end {
            let tip = leg[out][leg[out].len() - 1];
            leg[1 - out].push(tip);
        }
        let [a, b] = leg;
        Rails::synced(a, b, facing)
    }

    /// The column's sharp corners, in order along it: where a point of
    /// each side at which it turns sharply faces one of the other's.
    fn corners(&self) -> Vec<Corner> {
        let sharp = |rail: &[Point]| -> Vec<usize> {
            if !self.closed {
                return polyline::corners(rail, CORNER_TURN);
            }
            // (Round a loop, the point it starts at is looked at too.)
            let ring = &rail[..rail.len() - 1];
            let n = ring.len();
            (0..n)
                .filter(|&i| {
                    let before = (ring[i] - ring[(i + n - 1) % n]).normalized();
                    let after = (ring[(i + 1) % n] - ring[i]).normalized();
                    before != Point::ZERO
                        && after != Point::ZERO
                        && before.dot(after).clamp(-1.0, 1.0).acos() > CORNER_TURN
                })
                .collect()
        };
        let (on_a, on_b) = (sharp(&self.a), sharp(&self.b));
        let column = Column::new(self);
        // How far along the second side faces a place along the first.
        let facing = |along_a: f64| -> f64 {
            let hi = column
                .stations
                .partition_point(|s| s.1 < along_a)
                .clamp(1, column.stations.len() - 1);
            let ((_, a0, b0), (_, a1, b1)) = (column.stations[hi - 1], column.stations[hi]);
            if a1 - a0 > 1e-9 {
                b0 + (b1 - b0) * ((along_a - a0) / (a1 - a0)).clamp(0.0, 1.0)
            } else {
                b0
            }
        };
        if column.stations.len() < 2 {
            return Vec::new();
        }
        let mut corners: Vec<Corner> = Vec::new();
        for i in on_a {
            let wanted = facing(column.a.along(i));
            let off = |j: usize| (column.b.along(j) - wanted).abs();
            let Some(&j) = on_b.iter().min_by(|&&p, &&q| off(p).total_cmp(&off(q))) else {
                break;
            };
            let (pa, pb) = (self.a[i], self.b[j]);
            // (Facing: no further along than the column is wide there.)
            if off(j) > pa.distance(pb) + 0.5 || corners.last().is_some_and(|last| last.b >= j) {
                continue;
            }
            // The outside of the corner is the side whose point sticks
            // out the way the column came, against the way it goes on.
            let n = self.a.len();
            let before = self.a[i] - self.a[if i == 0 { n - 2 } else { i - 1 }];
            let after = self.a[(i + 1).min(n - 1)] - self.a[i];
            let out = before.normalized() - after.normalized();
            corners.push(Corner {
                a: i,
                b: j,
                a_outside: (pa - pb).dot(out) > 0.0,
            });
        }
        corners
    }

    /// The places of two sides that face each other squarely, as how
    /// far along each: every point of a side (its ends too) faces the
    /// nearest place on the other.
    fn facing(a: &[Point], b: &[Point]) -> Vec<(f64, f64)> {
        let (ma, mb) = (Measured::new(a), Measured::new(b));
        let mut facing: Vec<(f64, f64)> = Vec::with_capacity(a.len() + b.len());
        // (A point past the other side's end has nothing facing it:
        // the nearest place to it there is only that end.)
        let (la, lb) = (ma.length(), mb.length());
        let within = |along: f64, long: f64| along > 1e-6 && along < long - 1e-6;
        for (i, &p) in a.iter().enumerate() {
            let near = polyline::nearest(b, p).filter(|near| within(near.along, lb));
            facing.extend(near.map(|near| (ma.along(i), near.along)));
        }
        for (j, &p) in b.iter().enumerate() {
            let near = polyline::nearest(a, p).filter(|near| within(near.along, la));
            facing.extend(near.map(|near| (near.along, mb.along(j))));
        }
        facing
    }

    /// The open column between two sides, with those of `facing` kept
    /// that go on along both sides, short of their ends.
    fn synced(a: Vec<Point>, b: Vec<Point>, mut facing: Vec<(f64, f64)>) -> Rails {
        facing.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1)));
        let (la, lb) = (polyline::length(&a), polyline::length(&b));
        let mut sync: Vec<(f64, f64)> = Vec::with_capacity(facing.len());
        for (at_a, at_b) in facing {
            let (past_a, past_b) = sync.last().copied().unwrap_or((0.0, 0.0));
            if at_a > past_a + 1e-6 && at_b > past_b + 1e-6 && at_a < la - 1e-6 && at_b < lb - 1e-6 {
                sync.push((at_a, at_b));
            }
        }
        Rails {
            a,
            b,
            closed: false,
            sync,
            straight: Vec::new(),
        }
    }

    /// The line down the column's middle: half way between its sides,
    /// all the way along. A loop's doesn't repeat its first point.
    pub fn middle(&self) -> Vec<Point> {
        let column = Column::new(self);
        let steps = (column.length / CENTERLINE_STEP).ceil().max(1.0) as usize;
        let mut line: Vec<Point> = (0..=steps)
            .map(|k| column.at(column.length * k as f64 / steps as f64).middle())
            .collect();
        line.dedup_by(|b, a| a.distance(*b) < 1e-9);
        if self.closed && line.len() > 2 {
            line.pop();
        }
        line
    }

    /// Lines across the column, each from a place on one side to the
    /// place facing it on the other, as its stitches lie: at even steps
    /// along it, about `every` mm apart and one at the least, none at
    /// its ends (a loop's, all the way round).
    pub fn across(&self, every: f64) -> Vec<[Point; 2]> {
        let column = Column::new(self);
        if column.length < 1e-9 {
            return Vec::new();
        }
        let count = (column.length / every.max(1e-6)).round().max(1.0) as usize;
        // (A loop has no ends to keep clear of: one where it starts.)
        let (from, steps) = if self.closed { (0, count) } else { (1, count + 1) };
        (from..from + count)
            .map(|k| {
                let facing = column.at(column.length * k as f64 / steps as f64);
                [facing.a, facing.b]
            })
            .collect()
    }

    /// The outline of the cloth the column covers.
    pub fn outline(&self) -> Vec<Vec<Point>> {
        if self.closed {
            let open = |r: &Vec<Point>| r[..r.len().saturating_sub(1)].to_vec();
            vec![open(&self.a), open(&self.b)]
        } else {
            let mut ring = self.a.clone();
            ring.extend(self.b.iter().rev());
            vec![ring]
        }
    }
}

/// A pair of facing points, one on each rail.
#[derive(Clone, Copy, Debug)]
struct Across {
    a: Point,
    b: Point,
    /// How far along each rail they are.
    along_a: f64,
    along_b: f64,
    /// How fast each rail is passing here, against the faster of the two
    /// (1 on the outside of a bend, less on the inside).
    pace_a: f64,
    pace_b: f64,
}

impl Across {
    fn width(&self) -> f64 {
        self.a.distance(self.b)
    }

    fn middle(&self) -> Point {
        self.a.midpoint(self.b)
    }

    /// Both points moved toward each other by `inset`, but never past a
    /// quarter of the way.
    fn inset(&self, inset: f64) -> (Point, Point) {
        let w = self.width();
        if w < 1e-9 {
            return (self.a, self.b);
        }
        let t = (inset / w).min(0.25);
        (self.a.lerp(self.b, t), self.b.lerp(self.a, t))
    }
}

/// The rails with their matching worked out: ask for the facing pair at
/// any distance along the column.
struct Column<'a> {
    a: Measured<'a>,
    b: Measured<'a>,
    /// (distance along the column, along a, along b) where the matching
    /// changes pace. The column's own distance follows whichever rail is
    /// longer between two of these, so stitches are never further apart
    /// than asked on the outside of a bend.
    stations: Vec<(f64, f64, f64)>,
    /// Whether the stitches all lie one way from the station before
    /// each to it (see [`Rails::straight`]); the first's says nothing.
    straight: Vec<bool>,
    length: f64,
}

impl<'a> Column<'a> {
    fn new(r: &'a Rails) -> Column<'a> {
        Column::spaced(r, 0.0)
    }

    /// The column with its own distance measured `at` so much of the
    /// way from the outside of each bend to the inside: 0, the longer
    /// rail's; 0.5, its middle's (the mean of the two rails'); 1, the
    /// shorter rail's.
    fn spaced(r: &'a Rails, at: f64) -> Column<'a> {
        let (a, b) = (Measured::new(&r.a), Measured::new(&r.b));
        let mut stations = vec![(0.0, 0.0, 0.0)];
        let mut straight = vec![false];
        let ends = std::iter::once((a.length(), b.length()));
        for (k, (sa, sb)) in r.sync.iter().copied().chain(ends).enumerate() {
            let &(u, la, lb) = stations.last().unwrap();
            let (sa, sb) = (sa.clamp(la, a.length()), sb.clamp(lb, b.length()));
            let one_way = r.straight.get(k).copied().unwrap_or(false);
            let step = if one_way {
                // Square across the stitches, which lie as the longer
                // of the two lines across does.
                let (from, to) = ([a.at(la), b.at(lb)], [a.at(sa), b.at(sb)]);
                let (first, last) = (from[1] - from[0], to[1] - to[0]);
                let way = if first.length() >= last.length() { first } else { last }.normalized();
                ((to[0] - from[0]).cross(way).abs()).max((to[1] - from[1]).cross(way).abs())
            } else if at == 0.5 {
                ((sa - la) + (sb - lb)) / 2.0
            } else {
                let (outside, inside) = ((sa - la).max(sb - lb), (sa - la).min(sb - lb));
                if at > 0.0 {
                    outside + (inside - outside) * at.min(1.0)
                } else {
                    outside
                }
            };
            if step > 1e-9 {
                stations.push((u + step, sa, sb));
                straight.push(one_way);
            }
        }
        let length = stations.last().unwrap().0;
        Column {
            a,
            b,
            stations,
            straight,
            length,
        }
    }

    /// For a column made of this one's places at `at` along it, one
    /// after another: whether its stitches all lie one way between each
    /// and the next (see [`Rails::straight`]). None, where they don't
    /// anywhere.
    fn straight_between(&self, at: impl Iterator<Item = f64>) -> Vec<bool> {
        if !self.straight.iter().any(|one_way| *one_way) {
            return Vec::new();
        }
        let at: Vec<f64> = at.collect();
        (at.windows(2))
            .map(|pair| {
                let middle = ((pair[0] + pair[1]) / 2.0).clamp(0.0, self.length);
                let hi = self
                    .stations
                    .partition_point(|s| s.0 < middle)
                    .clamp(1, self.stations.len().max(2) - 1);
                self.straight.get(hi).copied().unwrap_or(false)
            })
            .collect()
    }

    fn at(&self, u: f64) -> Across {
        let u = u.clamp(0.0, self.length);
        let hi = self
            .stations
            .partition_point(|s| s.0 < u)
            .clamp(1, self.stations.len().max(2) - 1);
        if self.stations.len() < 2 {
            return Across {
                a: self.a.at(0.0),
                b: self.b.at(0.0),
                along_a: 0.0,
                along_b: 0.0,
                pace_a: 1.0,
                pace_b: 1.0,
            };
        }
        let (u0, a0, b0) = self.stations[hi - 1];
        let (u1, a1, b1) = self.stations[hi];
        let span = u1 - u0;
        let t = (u - u0) / span;
        let (along_a, along_b) = (a0 + (a1 - a0) * t, b0 + (b1 - b0) * t);
        Across {
            a: self.a.at(along_a),
            b: self.b.at(along_b),
            along_a,
            along_b,
            pace_a: (a1 - a0) / span,
            pace_b: (b1 - b0) / span,
        }
    }

    /// A facing pair leaning `lean` degrees from straight across: its
    /// end on the second rail further along the column, its end on the
    /// first less far. Round a closed column it leans all the way; at
    /// the ends of an open one, as far as there's rail to lean along.
    fn leaning(&self, x: Across, lean: f64, closed: bool) -> Across {
        let shift = x.width() / 2.0 * lean.clamp(-LEAN_MOST, LEAN_MOST).to_radians().tan();
        if shift.abs() < 1e-9 {
            return x;
        }
        let along = |rail: &Measured, at: f64| {
            let length = rail.length();
            if closed && length > 1e-9 {
                at.rem_euclid(length)
            } else {
                at.clamp(0.0, length)
            }
        };
        let (along_a, along_b) = (along(&self.a, x.along_a - shift), along(&self.b, x.along_b + shift));
        Across {
            a: self.a.at(along_a),
            b: self.b.at(along_b),
            along_a,
            along_b,
            ..x
        }
    }

    /// Facing pairs no more than `step` apart, from one end of the
    /// column to the other: from the far end when `backward`.
    fn pairs(&self, step: f64, backward: bool) -> Vec<Across> {
        let n = (self.length / step.max(1e-6) - 1e-9).ceil().max(1.0) as usize;
        (0..=n)
            .map(|k| {
                let u = self.length * k as f64 / n as f64;
                self.at(if backward { self.length - u } else { u })
            })
            .collect()
    }
}

/// How a column is sewn. Millimetres.
#[derive(Clone, Debug, PartialEq)]
pub struct SatinParams {
    /// Between stitches along the column: from one needle point on a
    /// rail to the next on the same rail.
    pub spacing: f64,
    pub style: SatinStyle,
    pub underlay: SatinUnderlay,
    /// How far inside the rails the underlay stays.
    pub underlay_inset: f64,
    /// Between the zigzag underlay's needle points, along the column.
    pub underlay_spacing: f64,
    /// How far each end of a stitch is carried past its rail.
    pub pull: f64,
    /// Stitches longer than this are sewn in parts, none of them longer
    /// than it. 0: never.
    pub split: f64,
    /// Where it's shorter than `split`: stitches are sewn in parts from
    /// this length on. 0: from `split`.
    pub split_from: f64,
    /// An underlay stitch longer than this is sewn in parts. 0: as the
    /// top's are, at `split`; or, where they aren't split, at the
    /// longest stitch a machine sews as one.
    pub underlay_longest: f64,
    /// Shorten stitches on the inside of tight bends.
    pub short_stitches: bool,
    /// How far the stitches lean from straight across, degrees.
    pub lean: f64,
    /// Stitches spaced evenly along the column's middle, and not along
    /// the outside of each bend.
    pub even: bool,
    /// Where across the column `spacing` is measured: 0, along the
    /// outside of each bend; 1, along the inside. (`even` is 0.5, where
    /// this is 0.)
    pub spacing_at: f64,
    /// Every stitch over straight across, the one back taking the whole
    /// step; and not the two sharing it.
    pub square: bool,
    /// A figure the needle's holes draw over the column (a satin's
    /// alone).
    pub pattern: Option<SatinPattern>,
    /// How long one of the figure's repeats is along the column: made a
    /// little longer or shorter, for the column to be a whole number of
    /// them.
    pub pattern_length: f64,
    /// The shortest part the figure leaves of a stitch.
    pub pattern_margin: f64,
    /// The figure turned to point back along the column.
    pub pattern_flip: bool,
}

impl Default for SatinParams {
    fn default() -> Self {
        SatinParams {
            spacing: 0.4,
            style: SatinStyle::Satin,
            underlay: SatinUnderlay::NONE,
            underlay_inset: UNDERLAY_INSET,
            underlay_spacing: UNDERLAY_SPACING,
            pull: 0.0,
            split: 0.0,
            split_from: 0.0,
            underlay_longest: 0.0,
            short_stitches: true,
            lean: 0.0,
            even: false,
            spacing_at: 0.0,
            square: false,
            pattern: None,
            pattern_length: 0.0,
            pattern_margin: PATTERN_MARGIN,
            pattern_flip: false,
        }
    }
}

/// The underlay a column gets when it's left to the engine: none under a
/// thin one (there's no room), a line down the middle of a middling one,
/// and edges with a zigzag between them under a wide one. `from`: the
/// narrowest column that gets any, which depends on the cloth.
pub fn underlay_for_width(width: f64, from: f64) -> SatinUnderlay {
    if width < from {
        SatinUnderlay::NONE
    } else if width <= 4.0 {
        SatinUnderlay {
            center: true,
            edge: false,
            zigzag: false,
        }
    } else {
        SatinUnderlay {
            center: false,
            edge: true,
            zigzag: true,
        }
    }
}

/// The spacing a column gets when it's left to the engine: the cloth's,
/// a little more open where the column is narrow (the stitches there are
/// short and crowd each other) and a little closer where it's wide.
pub fn spacing_for_width(spacing: f64, width: f64) -> f64 {
    if width < 1.2 {
        spacing * 1.2
    } else if width > 5.0 {
        spacing * 0.95
    } else {
        spacing
    }
}

/// The most a satin's stitches lean, degrees: further, and they'd run
/// along the column more than across it.
const LEAN_MOST: f64 = 60.0;
/// How far the two needle points in the middle of an S-stitch are set
/// back and forward along the column, as a share of the way from one
/// stitch to the next.
const S_SWAY: f64 = 1.0;
/// On the inside of a bend, where one rail passes this much slower than
/// the other (or slower still), stitches start to be shortened.
const SHORT_FROM_PACE: f64 = 0.6;
/// The most a shortened stitch gives up, as a share of the column's width.
const SHORT_MOST: f64 = 0.35;
/// Where the parts of split stitches fall, stitch after stitch, as
/// shares of a part: spread so the splits of neighbouring stitches
/// don't line up into a ridge across the column.
const SPLIT_SHIFTS: [f64; 4] = [-0.3, 0.1, -0.1, 0.3];
/// How many times as long as an even share of it a split stitch's
/// longest part can be, moved along as the parts are: it's sewn in
/// parts enough for that one to be no longer than it's split at.
pub const SPLIT_OVER: f64 = 1.3;
/// The longest stitch a machine sews as one, mm (the checks'
/// [`crate::checks::LONGEST_STITCH`]): what an underlay's stitches are
/// split at under a top that isn't split.
const LONGEST: f64 = 12.1;

/// A column's stitches: underlay first, then the top.
#[derive(Clone, Debug, PartialEq)]
pub struct SatinStitches {
    pub points: Vec<Point>,
    /// How many of the leading points are underlay.
    pub underlay: usize,
}

/// Sews a column. `from_end`: begun at the rails' far end instead of
/// their start (an open column can be entered from either).
pub fn satin(rails: &Rails, p: &SatinParams, from_end: bool) -> SatinStitches {
    let col = Column::new(rails);
    if col.length < 1e-9 {
        return SatinStitches {
            points: Vec::new(),
            underlay: 0,
        };
    }
    let (mut points, at_end) = passes(&col, rails, p, from_end);
    let under = points.len();
    points.extend(top_from(&col, rails, p, at_end, [true; 2]));
    if under == 0 {
        return SatinStitches { points, underlay: 0 };
    }
    // Across a wide column an underlay's stitches are as long as the
    // top's: sewn in even parts, none longer than a stitch may be; and
    // so is the one from the last of the underlay over to where the
    // top begins.
    let most = underlay_longest(p);
    let mut sewn: Vec<Point> = Vec::with_capacity(points.len());
    let mut underlay = under;
    for (i, &to) in points.iter().enumerate() {
        match sewn.last().copied() {
            Some(from) if i <= under => {
                let parts = (from.distance(to) / most - 1e-9).ceil().max(1.0) as usize;
                sewn.extend((1..=parts).map(|j| from.lerp(to, j as f64 / parts as f64)));
                underlay += parts - 1;
            }
            _ => sewn.push(to),
        }
    }
    SatinStitches { points: sewn, underlay }
}

/// A column's underlay, its passes one after another, begun at its far
/// end where `from_end`: the needle points, and whether the last pass
/// leaves the needle at the far end. Each pass leaves it at one end of
/// the column or the other, and the next one starts from there.
fn passes(col: &Column, rails: &Rails, p: &SatinParams, from_end: bool) -> (Vec<Point>, bool) {
    let mut at_end = from_end;
    let mut points: Vec<Point> = Vec::new();
    if p.underlay.center {
        points.extend(col.pairs(UNDERLAY_LENGTH, at_end).iter().map(Across::middle));
        at_end = !at_end || rails.closed;
    }
    if p.underlay.edge {
        // Down one side and back up the other: it ends where it began.
        let pairs = col.pairs(UNDERLAY_LENGTH, at_end);
        points.extend(pairs.iter().map(|x| x.inset(p.underlay_inset).0));
        points.extend(pairs.iter().rev().map(|x| x.inset(p.underlay_inset).1));
    }
    if p.underlay.zigzag {
        let pairs = col.pairs(p.underlay_spacing, at_end);
        points.extend(pairs.iter().enumerate().map(|(i, x)| {
            let (a, b) = x.inset(p.underlay_inset);
            if i % 2 == 0 { a } else { b }
        }));
        at_end = !at_end || rails.closed;
    }
    points.dedup_by(|b, a| a.distance(*b) < 1e-9);
    (points, at_end)
}

/// A column's top, begun at its far end where `backward`; `square`:
/// whether it's squared across at its start and at its far end.
fn top_from(col: &Column, rails: &Rails, p: &SatinParams, backward: bool, square: [bool; 2]) -> Vec<Point> {
    let at = if p.spacing_at > 0.0 {
        p.spacing_at
    } else if p.even {
        0.5
    } else {
        0.0
    };
    if at > 0.0 {
        top(&Column::spaced(rails, at), rails.closed, p, backward, square)
    } else {
        top(col, rails.closed, p, backward, square)
    }
}

/// The longest an underlay's stitch is sewn as one, mm.
fn underlay_longest(p: &SatinParams) -> f64 {
    match (p.underlay_longest > 0.0, p.split > 0.0) {
        (true, _) => p.underlay_longest,
        (false, true) => p.split,
        (false, false) => LONGEST,
    }
}

/// Whether an open column's underlay, begun at one end, ends at the
/// other: then its top, sewn after it, comes back to where it began.
pub fn underlay_crosses(p: &SatinParams) -> bool {
    (usize::from(p.underlay.center) + usize::from(p.underlay.zigzag)) % 2 == 1
}

/// The underlay of an open column (a stretch of one) sewn by itself, as
/// it is where the needle goes on to other columns before its top is
/// sewn: begun at its start, or at its far end (`backward`), and
/// leaving the needle at the other end (`across`) or back where it
/// began. It's the column's own passes, and a walk down its middle
/// first where those alone would leave the needle at the other end than
/// asked; the walk is underlay where the column has a line down its
/// middle, and thread carried under what's still to be sewn where it
/// hasn't. Each needle point with its layer.
pub fn underlay_alone(rails: &Rails, p: &SatinParams, backward: bool, across: bool) -> Vec<(Point, Layer)> {
    let col = Column::new(rails);
    if col.length < 1e-9 || rails.closed {
        return Vec::new();
    }
    let walked = if p.underlay.center {
        Layer::Underlay
    } else {
        Layer::Travel
    };
    let mut sewn: Vec<(Point, Layer)> = Vec::new();
    let mut from_end = backward;
    if underlay_crosses(p) != across {
        sewn.extend((col.pairs(UNDERLAY_LENGTH, backward).iter()).map(|x| (x.middle(), walked)));
        from_end = !backward;
    }
    let (points, _) = passes(&col, rails, p, from_end);
    // (Sewn in parts where a stitch of it is longer than may be.)
    let most = underlay_longest(p);
    for to in points {
        if let Some(&(from, _)) = sewn.last() {
            let parts = (from.distance(to) / most - 1e-9).ceil().max(1.0) as usize;
            sewn.extend((1..parts).map(|j| (from.lerp(to, j as f64 / parts as f64), Layer::Underlay)));
        }
        sewn.push((to, Layer::Underlay));
    }
    sewn.dedup_by(|b, a| a.0.distance(b.0) < 1e-9);
    sewn
}

/// The top of an open column (a stretch of one) sewn by itself, from
/// its start to its far end, or from its far end back (`backward`).
/// `ends`: whether its start and its far end are the column's own ends,
/// squared across so they're full; where one isn't, the top of the
/// stretch beyond it goes on from there, and the two meet as the top's
/// stitches do along a column, with no stitch across between them.
pub fn top_alone(rails: &Rails, p: &SatinParams, backward: bool, ends: [bool; 2]) -> Vec<Point> {
    let col = Column::new(rails);
    if col.length < 1e-9 || rails.closed {
        return Vec::new();
    }
    top_from(&col, rails, p, backward, ends)
}

/// A satin's last stitch made to end on the side of its column nearer
/// `toward`, where the needle goes on to: one stitch more across, back
/// to the side it came from, where that's nearer. Not where the last
/// stitches are parts of one split (no more than `most` long, or any
/// length, of 0), nor where the last isn't the top's.
pub fn end_toward(sewn: &mut Vec<(Point, Layer)>, toward: Point, most: f64) {
    let Some(&(last, Layer::Top)) = sewn.last() else { return };
    let other = (sewn.iter().rev().skip(1).take(3))
        .filter(|(_, layer)| *layer == Layer::Top)
        .map(|(point, _)| *point)
        .max_by(|a, b| a.distance(last).total_cmp(&b.distance(last)));
    if let Some(other) = other
        && (most <= 0.0 || other.distance(last) <= most)
        && toward.distance(other) + 0.3 < toward.distance(last)
    {
        sewn.push((other, Layer::Top));
    }
}

fn top(col: &Column, closed: bool, p: &SatinParams, backward: bool, square: [bool; 2]) -> Vec<Point> {
    let spacing = match p.style {
        SatinStyle::Satin | SatinStyle::SStitch => p.spacing,
        SatinStyle::Zigzag => p.spacing * 3.0,
    };
    // A needle point every half spacing, on one rail then the other.
    let mut n = (col.length / (spacing / 2.0).max(1e-6) - 1e-9).ceil().max(1.0) as usize;
    if closed {
        n = (n + n % 2).max(2);
    }
    // (Square: the point on the second rail faces the one before it on
    // the first, and doesn't go half a step on.)
    let facing = |k: usize| if p.square { k - k % 2 } else { k };
    // How far along the column the k-th facing pair is: the same
    // whichever end it's begun from.
    let along = |k: usize| {
        let u = col.length * k as f64 / n as f64;
        if backward { col.length - u } else { u }
    };
    let lean = p.lean.clamp(-LEAN_MOST, LEAN_MOST).to_radians().tan();
    // The needle point on rail a (or b) of a facing pair. `nth`: how
    // many points that rail has had before this one.
    let needle = |x: &Across, on_a: bool, nth: usize| -> Point {
        let (mut here, there, pace) = if on_a {
            (x.a, x.b, x.pace_a)
        } else {
            (x.b, x.a, x.pace_b)
        };
        let outward = (here - there).normalized();
        if p.short_stitches && nth % 2 == 1 && pace < SHORT_FROM_PACE {
            // Every other stitch stops short of the inside of the bend,
            // the shorter the tighter it is.
            let share = (SHORT_FROM_PACE - pace) / SHORT_FROM_PACE * SHORT_MOST;
            here = here.lerp(there, share);
        }
        // Past the rail by the pull, though never by more than half the
        // column's own width: a hairline stays a hairline.
        here + outward * p.pull.min(x.width() / 2.0)
    };
    // The needle point of the k-th facing pair on rail a (or b), and how
    // far along the column it is, its stitch leaning.
    let place = |k: usize, on_a: bool, nth: usize| -> Needle {
        let (here, square) = (along(k), col.at(along(k)));
        let shift = square.width() / 2.0 * lean;
        Needle {
            at: needle(&col.leaning(square, p.lean, closed), on_a, nth),
            along: if on_a { here - shift } else { here + shift },
            on_a,
        }
    };
    let mut out = Vec::with_capacity(n + 3);
    if closed {
        for k in 0..n {
            out.push(place(facing(k), k % 2 == 0, k / 2));
        }
        out.push(out[0]);
    } else {
        // Square across at each end, so the column's ends are full.
        let (first, last) = if backward {
            (square[1], square[0])
        } else {
            (square[0], square[1])
        };
        if first {
            out.push(place(0, true, 0));
        }
        out.push(place(0, false, 0));
        for k in 1..=n {
            // (Open, the first rail has the odd points: a point on the
            // second faces the one before it.)
            let at = if p.square { (k + k % 2).min(n) } else { k };
            out.push(place(at, k % 2 == 1, k.div_ceil(2)));
        }
        if last {
            out.push(place(n, n.is_multiple_of(2), 0));
        }
    }
    out.dedup_by(|b, a| a.at.distance(b.at) < 1e-9);
    let out: Vec<Point> = match p.pattern {
        Some(figure) if p.style == SatinStyle::Satin && p.pattern_length > 0.0 => {
            // A whole number of repeats: round a closed column the
            // figure meets itself, and an open one ends with a whole one.
            let repeats = (col.length / p.pattern_length).round().max(1.0);
            let within = (!closed).then_some(repeats as usize);
            let repeat = col.length / repeats;
            // (From one stitch to the next, along.)
            let step = col.length / n as f64 / repeat;
            let drawn = Figure::of(figure, p.pattern_flip);
            figured(&out, &drawn, repeat, within, step, p.pattern_margin)
        }
        _ => out.iter().map(|x| x.at).collect(),
    };
    match p.style {
        SatinStyle::Satin if p.split > 0.0 => {
            let from = if p.split_from > 0.0 {
                p.split_from.min(p.split)
            } else {
                p.split
            };
            split_long(&out, from, p.split)
        }
        SatinStyle::SStitch => s_stitched(&out),
        _ => out,
    }
}

/// Whether a column can be sewn in stretches, entered at one place
/// along it and left at another (see [`satin_between`]): an open one in
/// plain satin, its stitches straight across. (A figure wouldn't meet
/// itself where two stretches do, nor would stitches that lean.)
pub fn enters_anywhere(rails: &Rails, p: &SatinParams) -> bool {
    !rails.closed && p.style == SatinStyle::Satin && p.pattern.is_none() && p.lean.abs() < 1e-9
}

/// Sews an open column in stretches, so that the needle comes into it
/// at `enter` and leaves it at `leave` (how far along it: see
/// [`Rails::span`]), as a column is sewn by hand where another meets it
/// part way along: the stretch from where it's entered out to the end
/// on that side and back, the thread then carried under what isn't
/// sewn yet to where it's to be left, the stretch from there out to the
/// other end and back, and last what's between the two. Each stretch
/// has the column's underlay, and where that wouldn't bring the needle
/// back to where the stretch began, a line down its middle takes it out
/// first. Nothing is carried over stitches sewn already. `toward`: the
/// place the needle goes on to, for the last stitch to end on the side
/// of the column nearer it. Each needle point with its layer.
pub fn satin_between(
    rails: &Rails,
    p: &SatinParams,
    enter: f64,
    leave: f64,
    toward: Option<Point>,
) -> Vec<(Point, Layer)> {
    let length = rails.span();
    let (enter, leave) = (enter.clamp(0.0, length), leave.clamp(0.0, length));
    // A walk down the middle is underlay where the column has one
    // there, and carried thread where it hasn't.
    let walked = if p.underlay.center {
        Layer::Underlay
    } else {
        Layer::Travel
    };
    // Whether a stretch's underlay and top, begun at one end, end there.
    let comes_back = (usize::from(p.underlay.center) + usize::from(p.underlay.zigzag)) % 2 == 1;
    let mut sewn: Vec<(Point, Layer)> = Vec::new();
    let walk = |sewn: &mut Vec<(Point, Layer)>, stretch: &Rails, backward: bool| {
        let pairs = Column::new(stretch).pairs(UNDERLAY_LENGTH, backward);
        sewn.extend(pairs.iter().map(|across| (across.middle(), walked)));
    };
    // A stretch sewn from one of its ends back to that end: `far`,
    // from its far end.
    let out_and_back = |sewn: &mut Vec<(Point, Layer)>, from: f64, to: f64, far: bool| {
        let Some(stretch) = rails.stretch(from, to) else { return };
        if !comes_back {
            walk(sewn, &stretch, far);
        }
        let made = satin(&stretch, p, far == comes_back);
        sewn.extend((made.points.iter().enumerate()).map(|(i, point)| {
            let layer = if i < made.underlay { Layer::Underlay } else { Layer::Top };
            (*point, layer)
        }));
    };
    if enter <= leave {
        out_and_back(&mut sewn, 0.0, enter, true);
        if let Some(between) = rails.stretch(enter, leave) {
            walk(&mut sewn, &between, false);
        }
        out_and_back(&mut sewn, leave, length, false);
        out_and_back(&mut sewn, enter, leave, true);
    } else {
        out_and_back(&mut sewn, enter, length, false);
        if let Some(between) = rails.stretch(leave, enter) {
            walk(&mut sewn, &between, true);
        }
        out_and_back(&mut sewn, 0.0, leave, true);
        out_and_back(&mut sewn, leave, enter, false);
    }
    sewn.dedup_by(|b, a| a.0.distance(b.0) < 1e-9);
    // One stitch more across, where that's the side to go on from.
    if let Some(toward) = toward
        && p.split <= 0.0
        && let Some(&(last, Layer::Top)) = sewn.last()
    {
        let other = (sewn.iter().rev().skip(1).take(3))
            .filter(|(_, layer)| *layer == Layer::Top)
            .map(|(point, _)| *point)
            .max_by(|a, b| a.distance(last).total_cmp(&b.distance(last)));
        if let Some(other) = other
            && toward.distance(other) + 0.3 < toward.distance(last)
        {
            sewn.push((other, Layer::Top));
        }
    }
    sewn
}

/// A needle point of a satin's top: where it is, how far along the
/// column (where it's laid in a figure), and on which rail.
#[derive(Clone, Copy, Debug)]
struct Needle {
    at: Point,
    along: f64,
    on_a: bool,
}

/// Each stitch across sewn in parts where it crosses a figure repeated
/// along the column every `repeat` (`within` times, on an open one),
/// and through the figure's tips it passes nearest (within `step`
/// repeats, from one stitch to the next), none shorter than `margin`.
fn figured(
    needles: &[Needle],
    figure: &Figure,
    repeat: f64,
    within: Option<usize>,
    step: f64,
    margin: f64,
) -> Vec<Point> {
    // Each stitch across, from the first rail over to the second (the
    // figure is laid that way), and where along the column it is at
    // either end of the figure's tile, inside the margins, in repeats:
    // none where it doesn't go across or has no room for the figure.
    let across: Vec<Option<(Needle, Needle, f64, f64)>> = (needles.windows(2))
        .map(|w| {
            let (from, to) = (w[0], w[1]);
            if from.on_a == to.on_a {
                return None;
            }
            let (a, b) = if from.on_a { (from, to) } else { (to, from) };
            let inside = satin_pattern::inside(a.at.distance(b.at), margin)?;
            let first = a.along + (b.along - a.along) * inside;
            let second = b.along - (b.along - a.along) * inside;
            Some((a, b, first / repeat, second / repeat))
        })
        .collect();
    let passing: Vec<Option<(f64, f64)>> = (across.iter())
        .map(|stitch| stitch.map(|(_, _, first, second)| (first, second)))
        .collect();
    let tips = figure.tips_sewn(&passing, within, step);
    let mut out = Vec::with_capacity(needles.len() * 3);
    for ((w, stitch), tips) in needles.windows(2).zip(&across).zip(tips) {
        out.push(w[0].at);
        let Some((a, b, first, second)) = *stitch else {
            continue;
        };
        let found = figure.crossings(first, second, within);
        let holes = satin_pattern::holes(found, tips, a.at.distance(b.at), margin, w[0].on_a);
        // (A stitch coming back has its holes the other way round.)
        if w[0].on_a {
            out.extend(holes.iter().map(|&t| a.at.lerp(b.at, t)));
        } else {
            out.extend(holes.iter().rev().map(|&t| a.at.lerp(b.at, t)));
        }
    }
    out.extend(needles.last().map(|x| x.at));
    out
}

/// Each stitch across sewn in three, as a shallow S: a needle point a
/// third of the way over, set back along the column, and one two thirds
/// over, set forward.
fn s_stitched(points: &[Point]) -> Vec<Point> {
    let mut out = Vec::with_capacity(points.len() * 3);
    for (i, w) in points.windows(2).enumerate() {
        out.push(w[0]);
        // Which way the column goes on from here: from this stitch's
        // middle to the next one's (or from the last one's to this).
        let middle = |k: usize| points[k].midpoint(points[k + 1]);
        let onward = if i + 2 < points.len() {
            middle(i + 1) - middle(i)
        } else if i > 0 {
            middle(i) - middle(i - 1)
        } else {
            Point::ZERO
        };
        if onward.length() > 1e-9 {
            let sway = onward * S_SWAY;
            out.push(w[0].lerp(w[1], 1.0 / 3.0) - sway);
            out.push(w[0].lerp(w[1], 2.0 / 3.0) + sway);
        }
    }
    out.extend(points.last());
    out
}

/// Stitches longer than `from` sewn in parts, the parts placed so they
/// don't line up from one stitch to the next, and enough of them for
/// none to be longer than `most` wherever it's placed.
fn split_long(points: &[Point], from: f64, most: f64) -> Vec<Point> {
    let mut out = Vec::with_capacity(points.len());
    for (i, w) in points.windows(2).enumerate() {
        out.push(w[0]);
        let len = w[0].distance(w[1]);
        if len > from {
            let parts = (len / (most / SPLIT_OVER)).ceil() as usize;
            let shift = SPLIT_SHIFTS[i % SPLIT_SHIFTS.len()];
            // The shift is measured the same way across the column
            // whichever way this stitch happens to cross it: otherwise
            // going over and coming back would cancel it out.
            let flipped = (w[0].x, w[0].y) > (w[1].x, w[1].y);
            for j in 1..parts {
                let t = if flipped {
                    1.0 - ((parts - j) as f64 + shift) / parts as f64
                } else {
                    (j as f64 + shift) / parts as f64
                };
                out.push(w[0].lerp(w[1], t));
            }
        }
    }
    out.extend(points.last());
    out
}

/// How far a point is from the nearer rail: for telling whether stitches
/// stayed where they belong.
pub fn distance_to_rails(rails: &Rails, p: Point) -> f64 {
    let near = |line: &[Point]| {
        line.windows(2)
            .map(|w| distance_to_segment(p, w[0], w[1]).0)
            .fold(f64::INFINITY, f64::min)
    };
    near(&rails.a).min(near(&rails.b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;

    fn straight(width: f64) -> Rails {
        Rails::from_centerline(&[pt(0.0, 0.0), pt(20.0, 0.0)], false, width).unwrap()
    }

    fn longest(points: &[Point]) -> f64 {
        points.windows(2).map(|w| w[0].distance(w[1])).fold(0.0, f64::max)
    }

    #[test]
    fn lines_across_a_column_lie_as_its_stitches_do() {
        // A column 20 long and 4 wide along a level line: three lines
        // across it, evenly, none at its ends, each from side to side.
        let column = Rails::from_centerline(&[pt(0.0, 0.0), pt(20.0, 0.0)], false, 4.0).unwrap();
        let across = column.across(6.0);
        assert_eq!(across.len(), 3);
        for (line, x) in across.iter().zip([5.0, 10.0, 15.0]) {
            assert!((line[0].x - x).abs() < 1e-6 && (line[1].x - x).abs() < 1e-6, "{line:?}");
            assert!((line[0].distance(line[1]) - 4.0).abs() < 1e-6);
        }
        // A short one has one, in its middle; further apart, fewer.
        let short = Rails::from_centerline(&[pt(0.0, 0.0), pt(3.0, 0.0)], false, 2.0).unwrap();
        assert_eq!(short.across(6.0).len(), 1);
        assert!((short.across(6.0)[0][0].x - 1.5).abs() < 1e-6);
        assert_eq!(column.across(10.0).len(), 2);
        // Round a bend each joins the places that face each other: the
        // line across is as long as the column is wide.
        let bent: Vec<Point> = (0..=24)
            .map(|k| {
                let turn = std::f64::consts::PI * k as f64 / 24.0;
                pt(10.0 * turn.cos(), 10.0 * turn.sin())
            })
            .collect();
        let arch = Rails::from_centerline(&bent, false, 4.0).unwrap();
        let across = arch.across(6.0);
        assert!(across.len() >= 4, "{}", across.len());
        for line in &across {
            assert!((line[0].distance(line[1]) - 4.0).abs() < 0.3, "{line:?}");
            let middle = line[0].midpoint(line[1]);
            assert!((middle.distance(pt(0.0, 0.0)) - 10.0).abs() < 0.3, "{middle:?}");
        }
        // A ring's go all the way round it.
        let ring: Vec<Point> = (0..48)
            .map(|k| {
                let turn = std::f64::consts::TAU * k as f64 / 48.0;
                pt(10.0 * turn.cos(), 10.0 * turn.sin())
            })
            .collect();
        let round = Rails::from_centerline(&ring, true, 4.0).unwrap();
        assert!(round.closed);
        let all = round.across(6.0);
        assert!((10..=13).contains(&all.len()), "{}", all.len());
        for line in &all {
            assert!((line[0].distance(line[1]) - 4.0).abs() < 0.3, "{line:?}");
        }
    }

    #[test]
    fn rails_sit_half_a_width_either_side() {
        let r = straight(3.0);
        assert!(r.a.iter().all(|p| (p.y + 1.5).abs() < 1e-9));
        assert!(r.b.iter().all(|p| (p.y - 1.5).abs() < 1e-9));
        assert!((r.mean_width() - 3.0).abs() < 1e-9);
        assert!((r.length() - 20.0).abs() < 1e-9);
    }

    #[test]
    fn the_needle_goes_side_to_side_at_the_spacing() {
        let r = straight(3.0);
        let s = satin(
            &r,
            &SatinParams {
                spacing: 0.4,
                ..SatinParams::default()
            },
            false,
        );
        assert_eq!(s.underlay, 0);
        // Sides alternate (after the square stitch that opens the column).
        for w in s.points.windows(2) {
            assert!(w[0].y * w[1].y < 0.0, "{w:?}");
        }
        // 20 mm at 0.4: a hundred points on the two rails together, and the ends.
        assert_eq!(s.points.len(), 103);
        // Two points on the same rail are a spacing apart.
        assert!((s.points[4].x - s.points[2].x - 0.4).abs() < 1e-9);
        assert_eq!(s.points.first().unwrap().x, 0.0);
        assert_eq!(s.points.last().unwrap().x, 20.0);
    }

    #[test]
    fn begun_from_the_far_end_it_runs_the_other_way() {
        let s = satin(&straight(3.0), &SatinParams::default(), true);
        assert_eq!(s.points.first().unwrap().x, 20.0);
        assert_eq!(s.points.last().unwrap().x, 0.0);
    }

    #[test]
    fn pull_widens_and_is_held_back_on_a_hairline() {
        let wide = satin(
            &straight(3.0),
            &SatinParams {
                pull: 0.2,
                ..SatinParams::default()
            },
            false,
        );
        assert!(wide.points.iter().all(|p| (p.y.abs() - 1.7).abs() < 1e-9));
        let thin = satin(
            &straight(0.2),
            &SatinParams {
                pull: 0.5,
                ..SatinParams::default()
            },
            false,
        );
        assert!(thin.points.iter().all(|p| p.y.abs() <= 0.2 + 1e-9));
    }

    #[test]
    fn underlay_comes_first_and_the_top_starts_where_it_ends() {
        let r = straight(3.0);
        let p = SatinParams {
            underlay: SatinUnderlay {
                center: true,
                edge: false,
                zigzag: false,
            },
            ..SatinParams::default()
        };
        let s = satin(&r, &p, false);
        assert!(s.underlay > 2);
        // The walk runs down the middle to the far end…
        assert!(s.points[..s.underlay].iter().all(|q| q.y.abs() < 1e-9));
        assert_eq!(s.points[s.underlay - 1], pt(20.0, 0.0));
        // …and the top comes back from there.
        assert_eq!(s.points[s.underlay].x, 20.0);
        assert_eq!(s.points.last().unwrap().x, 0.0);

        let p = SatinParams {
            underlay: SatinUnderlay {
                center: false,
                edge: true,
                zigzag: true,
            },
            ..SatinParams::default()
        };
        let s = satin(&straight(6.0), &p, false);
        let under = &s.points[..s.underlay];
        // Inside the rails by the inset, never on them.
        assert!(under.iter().all(|q| (q.y.abs() - 2.6).abs() < 1e-9), "{under:?}");
        assert!(longest(under) < 6.0);
    }

    #[test]
    fn a_wide_columns_underlay_is_split_as_its_top_is() {
        let wide = |split: f64| {
            let p = SatinParams {
                underlay: SatinUnderlay {
                    center: false,
                    edge: true,
                    zigzag: true,
                },
                split,
                ..SatinParams::default()
            };
            satin(&straight(15.0), &p, false)
        };
        // Across 15 mm the zigzag under it is 14 mm from side to side:
        // sewn in parts no longer than the top's.
        let s = wide(7.0);
        let under = &s.points[..s.underlay];
        assert!(longest(under) <= 7.0 + 1e-9, "{}", longest(under));
        // And so is the stitch from the last of it over to the top.
        assert!(longest(&s.points[..=s.underlay]) <= 7.0 + 1e-9);
        // Where the top isn't split, at the longest stitch a machine
        // sews as one.
        let s = wide(0.0);
        assert!(longest(&s.points[s.underlay..]) > 14.0);
        assert!(
            longest(&s.points[..=s.underlay]) <= LONGEST + 1e-9,
            "{}",
            longest(&s.points[..=s.underlay])
        );
        assert_eq!(LONGEST, crate::checks::LONGEST_STITCH);
        // A column narrow enough is sewn under as it was: no point of
        // its underlay off the lines it's sewn along.
        let p = SatinParams {
            underlay: SatinUnderlay {
                center: false,
                edge: true,
                zigzag: true,
            },
            split: 7.0,
            ..SatinParams::default()
        };
        let s = satin(&straight(6.0), &p, false);
        assert!(s.points[..s.underlay].iter().all(|q| (q.y.abs() - 2.6).abs() < 1e-9));
    }

    #[test]
    fn long_stitches_are_split_off_the_line() {
        let r = straight(12.0);
        let whole = satin(&r, &SatinParams::default(), false);
        assert!(longest(&whole.points) > 12.0);
        let s = satin(
            &r,
            &SatinParams {
                split: 7.0,
                ..SatinParams::default()
            },
            false,
        );
        // No part is longer than what it's split at, wherever the
        // parts are moved to: across a column 12 mm wide, one 14, and
        // one of 10 whose stitches lean (11.5 mm long).
        assert!(longest(&s.points) <= 7.0 + 1e-9, "{}", longest(&s.points));
        for (width, lean) in [(14.0, 0.0), (10.0, 30.0), (22.0, 0.0)] {
            let split = SatinParams {
                split: 7.0,
                lean,
                ..SatinParams::default()
            };
            let sewn = satin(&straight(width), &split, false);
            assert!(
                longest(&sewn.points) <= 7.0 + 1e-9,
                "{width}: {}",
                longest(&sewn.points)
            );
        }
        // The splits don't all fall on the middle line.
        let inner: Vec<f64> = s.points.iter().map(|p| p.y).filter(|y| y.abs() < 5.0).collect();
        assert!(inner.len() > 40);
        assert!(inner.iter().any(|y| *y > 0.5) && inner.iter().any(|y| *y < -0.5));
    }

    #[test]
    fn a_bend_shortens_stitches_on_its_inside() {
        // A tight quarter turn: the inside rail is much the shorter.
        let arc: Vec<Point> = (0..=30)
            .map(|i| Point::from_angle(i as f64 / 30.0 * 1.6) * 3.0)
            .collect();
        let r = Rails::from_centerline(&arc, false, 4.0).unwrap();
        let reach = |short: bool| {
            let s = satin(
                &r,
                &SatinParams {
                    short_stitches: short,
                    ..SatinParams::default()
                },
                false,
            );
            // How close to the bend's centre the stitches come.
            let near = s.points.iter().filter(|p| p.length() < 1.2).count();
            (near, s.points.len())
        };
        let (crowded, total) = reach(false);
        let (eased, same_total) = reach(true);
        assert_eq!(total, same_total);
        assert!(eased < crowded * 3 / 4, "{eased} of {crowded}");
    }

    #[test]
    fn a_closed_column_comes_back_to_its_start() {
        let ring = crate::geom::Path::circle(pt(0.0, 0.0), 10.0)
            .flatten(0.01)
            .remove(0)
            .points;
        let r = Rails::from_centerline(&ring, true, 2.0).unwrap();
        assert!(r.closed);
        let s = satin(&r, &SatinParams::default(), false);
        assert_eq!(s.points.first(), s.points.last());
        // Between radius 9 and 11 all the way round.
        assert!(s.points.iter().all(|p| (p.length() - 10.0).abs() < 1.05));
        assert!(longest(&s.points) < 2.3);
        assert_eq!(r.outline().len(), 2);
    }

    #[test]
    fn two_drawn_sides_make_a_column_whichever_way_they_run() {
        let a = [pt(0.0, 0.0), pt(10.0, 0.0)];
        let b = [pt(10.0, 3.0), pt(0.0, 4.0)];
        let r = Rails::from_pair(&a, &b, false).unwrap();
        assert_eq!(r.b[0], pt(0.0, 4.0));
        let s = satin(&r, &SatinParams::default(), false);
        assert!(s.points.iter().all(|p| distance_to_rails(&r, *p) < 1e-9));
        assert!((r.mean_width() - 3.5).abs() < 0.05);
    }

    #[test]
    fn a_rung_says_which_places_face_each_other() {
        let sides = || Rails::from_pair(&[pt(0.0, 0.0), pt(20.0, 0.0)], &[pt(0.0, 4.0), pt(20.0, 4.0)], false).unwrap();
        // A slanted rung: the stitch there slants with it.
        let slanted = vec![pt(5.0, -1.0), pt(15.0, 5.0)];
        let r = sides().with_rungs(std::slice::from_ref(&slanted));
        assert_eq!(r.sync.len(), 1);
        assert!((r.sync[0].0 - 20.0 / 3.0).abs() < 1e-9 && (r.sync[0].1 - 40.0 / 3.0).abs() < 1e-9);
        let column = Column::new(&r);
        let there = column.at(column.stations[1].0);
        assert!(there.a.distance(pt(20.0 / 3.0, 0.0)) < 1e-9 && there.b.distance(pt(40.0 / 3.0, 4.0)) < 1e-9);
        // One that misses a side says nothing, nor one that crosses the
        // rung before it.
        let short = vec![pt(2.0, -1.0), pt(2.0, 2.0)];
        let crossed = vec![pt(12.0, -1.0), pt(8.0, 5.0)];
        let upright = vec![pt(18.0, -1.0), pt(18.0, 5.0)];
        let r = sides().with_rungs(&[upright, short, crossed, slanted]);
        assert_eq!(r.sync.len(), 2);
        assert!((r.sync[1].0 - 18.0).abs() < 1e-9 && (r.sync[1].1 - 18.0).abs() < 1e-9);
        assert!(sides().with_rungs(&[]).sync.is_empty());
    }

    #[test]
    fn stitches_lean_as_far_as_theyre_asked_to() {
        let r = straight(4.0);
        let lean = |degrees: f64| {
            let p = SatinParams {
                lean: degrees,
                ..SatinParams::default()
            };
            satin(&r, &p, false).points
        };
        let upright = lean(0.0);
        for degrees in [30.0, -30.0] {
            let leant = lean(degrees);
            assert_eq!(leant.len(), upright.len());
            // Every needle point is on a rail still, and the column's
            // ends are as full as they were.
            assert!(leant.iter().all(|p| (p.y.abs() - 2.0).abs() < 1e-9));
            let (first, last) = (
                leant[0].x.min(leant[1].x),
                leant[leant.len() - 1].x.max(leant[leant.len() - 2].x),
            );
            assert!(first.abs() < 1e-9 && (last - 20.0).abs() < 1e-9);
            // In the middle of it, a stitch's two ends are as far apart
            // along the column as the lean makes them: the second rail's
            // (y more than none) further on.
            let mid = leant.len() / 2;
            let (a, b) = if leant[mid].y < 0.0 {
                (leant[mid], leant[mid + 1])
            } else {
                (leant[mid + 1], leant[mid])
            };
            let want = 4.0 * degrees.to_radians().tan();
            assert!((b.x - a.x - want).abs() < 0.25, "{degrees}: {}", b.x - a.x);
        }
        // No further than still sews across.
        let most = lean(89.0);
        let mid = most.len() / 2;
        assert!((most[mid].x - most[mid + 1].x).abs() < 4.0 * 60f64.to_radians().tan() + 0.25);
    }

    #[test]
    fn square_stitches_go_straight_across_and_come_back_the_whole_step() {
        // A column 20 mm long and 4 mm wide, level: its rails 2 mm above
        // and below.
        let sewn = |square: bool| {
            let p = SatinParams {
                square,
                ..SatinParams::default()
            };
            satin(&straight(4.0), &p, false).points
        };
        let (shared, square) = (sewn(false), sewn(true));
        // As many stitches either way, from end to end of the column.
        assert_eq!(square.len(), shared.len());
        assert_eq!((square[0].x, square[square.len() - 1].x), (0.0, 20.0));
        // Shared, every stitch goes half a step on; square, one stitch
        // goes straight over and the next a whole step.
        let steps = |points: &[Point]| -> Vec<f64> { points.windows(2).map(|w| w[1].x - w[0].x).collect() };
        let inner = |steps: Vec<f64>| steps[1..steps.len() - 1].to_vec();
        assert!(inner(steps(&shared)).iter().all(|s| (s - 0.2).abs() < 1e-6));
        let over_and_back = inner(steps(&square));
        assert!(over_and_back.iter().all(|s| s.abs() < 1e-6 || (s - 0.4).abs() < 1e-6));
        assert!(over_and_back.windows(2).all(|w| (w[0] - w[1]).abs() > 0.3));
        // Round a ring too: it closes on its first point.
        let ring: Vec<Point> = (0..72)
            .map(|i| Point::from_angle(i as f64 * 5f64.to_radians()) * 10.0)
            .collect();
        let round = Rails::from_centerline(&ring, true, 4.0).unwrap();
        let p = SatinParams {
            square: true,
            ..SatinParams::default()
        };
        let points = satin(&round, &p, false).points;
        assert_eq!(points[0], points[points.len() - 1]);
        // (Straight over: towards or away from the ring's middle.)
        let straight_over = points
            .windows(2)
            .filter(|w| (w[1] - w[0]).normalized().cross(w[0].normalized()).abs() < 1e-3)
            .count();
        assert!(
            straight_over.abs_diff(points.len() / 2) <= 2,
            "{straight_over} of {}",
            points.len()
        );
    }

    #[test]
    fn evenly_spaced_is_along_the_middle_of_a_bend() {
        // A half ring, 10 mm to its middle and 6 mm wide.
        let arc: Vec<Point> = (0..=60)
            .map(|i| Point::from_angle(i as f64 * 3f64.to_radians()) * 10.0)
            .collect();
        let bent = Rails::from_centerline(&arc, false, 6.0).unwrap();
        let count = |rails: &Rails, even: bool| {
            let p = SatinParams {
                even,
                short_stitches: false,
                ..SatinParams::default()
            };
            satin(rails, &p, false).points.len() as f64
        };
        // Along its outside (13 mm out), or along its middle (10 mm).
        let (outside, middle) = (count(&bent, false), count(&bent, true));
        assert!((outside / middle - 1.3).abs() < 0.03, "{outside} {middle}");
        assert!((middle - std::f64::consts::PI * 10.0 / 0.2).abs() < 5.0, "{middle}");
        // On the straight it's all one.
        assert_eq!(count(&straight(4.0), false), count(&straight(4.0), true));
    }

    #[test]
    fn spacing_is_measured_where_its_said_between_the_outside_of_a_bend_and_its_inside() {
        // A half ring, 10 mm to its middle and 6 mm wide: 13 mm out to
        // its outside and 7 to its inside.
        let arc: Vec<Point> = (0..=60)
            .map(|i| Point::from_angle(i as f64 * 3f64.to_radians()) * 10.0)
            .collect();
        let bent = Rails::from_centerline(&arc, false, 6.0).unwrap();
        let sewn = |rails: &Rails, spacing_at: f64, even: bool| {
            let p = SatinParams {
                spacing_at,
                even,
                short_stitches: false,
                ..SatinParams::default()
            };
            satin(rails, &p, false).points
        };
        // How far apart the needle points are along one side, most of
        // them: the outside's, or the inside's.
        let apart = |points: &[Point], outside: bool| {
            let side: Vec<Point> = (points.iter().copied())
                .filter(|p| (p.length() > 10.0) == outside)
                .collect();
            let mut gaps: Vec<f64> = side.windows(2).map(|pair| pair[0].distance(pair[1])).collect();
            gaps.sort_by(f64::total_cmp);
            gaps[gaps.len() / 2]
        };
        // Along the outside (0), the middle (0.5), three quarters of
        // the way in (8.5 mm out), and the inside itself: the spacing
        // is 0.4 where it's measured, and as the radius goes elsewhere.
        for (at, radius) in [(0.0, 13.0), (0.5, 10.0), (0.75, 8.5), (1.0, 7.0)] {
            let points = sewn(&bent, at, false);
            let (outside, inside) = (apart(&points, true), apart(&points, false));
            assert!(
                (outside - 0.4 * 13.0 / radius).abs() < 0.015 && (inside - 0.4 * 7.0 / radius).abs() < 0.015,
                "measured {at} of the way in: {outside:.3} apart outside, {inside:.3} inside"
            );
        }
        // Not said, it's the outside as ever; and the middle is what
        // `even` has always been, to the point.
        assert_eq!(
            sewn(&bent, 0.0, false),
            satin(
                &bent,
                &SatinParams {
                    short_stitches: false,
                    ..SatinParams::default()
                },
                false
            )
            .points
        );
        assert_eq!(sewn(&bent, 0.5, false), sewn(&bent, 0.0, true));
        // On the straight it's all one.
        assert_eq!(sewn(&straight(4.0), 0.0, false), sewn(&straight(4.0), 0.75, false));
    }

    #[test]
    fn an_s_stitch_goes_across_in_three() {
        let r = straight(6.0);
        let sewn = |style: SatinStyle| {
            let p = SatinParams {
                style,
                split: 7.0,
                ..SatinParams::default()
            };
            satin(&r, &p, false).points
        };
        let (plain, s) = (sewn(SatinStyle::Satin), sewn(SatinStyle::SStitch));
        assert_eq!(s.len(), plain.len() * 3 - 2);
        // No stitch much longer than a third of the way over.
        assert!(longest(&s) < 2.2, "{}", longest(&s));
        // The needle goes down on the rails, and a third and two thirds
        // of the way between them: two lines of holes along the column.
        assert!(
            s.iter()
                .all(|p| (p.y.abs() - 3.0).abs() < 1e-9 || (p.y.abs() - 1.0).abs() < 1e-9)
        );
        let inner = s.iter().filter(|p| (p.y.abs() - 1.0).abs() < 1e-9).count();
        assert_eq!(inner, (plain.len() - 1) * 2);
        // No hole is gone down twice.
        let mut holes: Vec<(i64, i64)> = s
            .iter()
            .map(|p| ((p.x * 1e6).round() as i64, (p.y * 1e6).round() as i64))
            .collect();
        holes.sort();
        holes.dedup();
        assert_eq!(holes.len(), s.len());
    }

    /// A column 6 mm wide and 36 long sewn with a figure 6 mm long, and
    /// nothing else: its points.
    fn sewn_with(figure: SatinPattern, from_end: bool) -> Vec<Point> {
        let r = Rails::from_centerline(&[pt(0.0, 0.0), pt(36.0, 0.0)], false, 6.0).unwrap();
        let p = SatinParams {
            pattern: Some(figure),
            pattern_length: 6.0,
            ..SatinParams::default()
        };
        satin(&r, &p, from_end).points
    }

    /// The holes of each stitch across that column (the needle points
    /// between its sides), each as how far from its first side and how
    /// far along it, mm, from the first side over.
    fn holes_of(points: &[Point]) -> Vec<Vec<(f64, f64)>> {
        let mut stitches = Vec::new();
        let mut holes: Vec<(f64, f64)> = Vec::new();
        for q in points {
            if q.y.abs() > 3.0 - 1e-6 {
                holes.sort_by(|a, b| a.0.total_cmp(&b.0));
                stitches.push(std::mem::take(&mut holes));
            } else {
                holes.push((q.y + 3.0, q.x));
            }
        }
        stitches
    }

    #[test]
    fn a_chevrons_holes_lie_on_two_lines_meeting_in_the_middle() {
        let stitches = holes_of(&sewn_with(SatinPattern::Chevron, false));
        let holes: Vec<(f64, f64)> = stitches.iter().flatten().copied().collect();
        assert!(holes.len() > 200, "{}", holes.len());
        // Its lines go from each side, inside the margin (0.8 mm), at
        // the start of each repeat, to the middle at its end; where
        // they come within the margin of each other there's one hole,
        // between them.
        for &(across, along) in &holes {
            let v = (along / 6.0).rem_euclid(1.0);
            // (At the start of a repeat, the tip of the one before.)
            let tip = if v < 0.01 { (across - 3.0).abs() } else { f64::INFINITY };
            let off = (across - (0.8 + 2.2 * v)).abs().min((across - (5.2 - 2.2 * v)).abs());
            assert!(off.min(tip) < 0.45, "{across} {along}: {off}");
        }
        // None before the first nor after the last: the column starts
        // with the sides of one, and ends with the tip of one.
        let (start, end) = (holes.iter().filter(|h| h.1 < 0.1), holes.iter().filter(|h| h.1 > 35.9));
        assert!(start.clone().count() >= 2 && start.into_iter().all(|h| (h.0 - 3.0).abs() > 2.0));
        assert!(end.clone().count() == 1 && end.into_iter().all(|h| (h.0 - 3.0).abs() < 0.1));
        assert!(holes.iter().any(|h| h.0 < 1.5) && holes.iter().any(|h| h.0 > 4.5));
        // Most stitches have two holes, as far either side of the middle.
        let pairs: Vec<&Vec<(f64, f64)>> = stitches.iter().filter(|s| s.len() == 2).collect();
        assert!(pairs.len() > 120, "{}", pairs.len());
        for s in pairs {
            assert!((s[0].0 + s[1].0 - 6.0).abs() < 0.1, "{s:?}");
        }
    }

    #[test]
    fn a_waves_holes_lie_on_a_line_waving_from_side_to_side() {
        let stitches = holes_of(&sewn_with(SatinPattern::Wave, false));
        assert!(stitches.iter().all(|s| s.len() <= 1));
        let holes: Vec<(f64, f64)> = stitches.iter().flatten().copied().collect();
        assert!(holes.len() > 160, "{}", holes.len());
        // From the margin on one side to the margin on the other, and
        // back, over each repeat.
        for &(across, along) in &holes {
            let line = 3.0 + 2.2 * (std::f64::consts::TAU * along / 6.0).sin();
            assert!((across - line).abs() < 0.02, "{across} {along}: {line}");
        }
    }

    #[test]
    fn hearts_holes_are_hearts_one_after_another() {
        let stitches = holes_of(&sewn_with(SatinPattern::Hearts, false));
        let holes: Vec<(f64, f64)> = stitches.iter().flatten().copied().collect();
        assert!(holes.len() > 200, "{}", holes.len());
        // Inside the margins (along each stitch, a little aslant), and a
        // gap between one heart and the next.
        for &(across, along) in &holes {
            let v = (along / 6.0).rem_euclid(1.0);
            assert!((0.79..=5.21).contains(&across), "{across}");
            assert!((0.04..=0.96).contains(&v), "{along}");
        }
        // Each the same either side of the middle (as near as stitches
        // 0.4 mm apart, a little aslant, can make it): and through its
        // two lobes, a stitch goes in and out of each.
        for h in &holes {
            let mirrored = holes.iter().any(|o| (6.0 - o.0 - h.0).hypot(o.1 - h.1) < 0.7);
            assert!(mirrored, "{h:?}");
        }
        assert!(stitches.iter().any(|s| s.len() == 4));
        // Wide first, its point further along: through the middle of a
        // heart, holes far either side of the middle of the column, and
        // through its end, holes near it.
        let at = |from: f64, to: f64| {
            (stitches.iter().filter(|s| !s.is_empty()))
                .filter(|s| (from..to).contains(&(s[0].1 / 6.0).rem_euclid(1.0)))
                .collect::<Vec<_>>()
        };
        let (middle, end) = (at(0.3, 0.6), at(0.88, 0.95));
        assert!(!middle.is_empty() && !end.is_empty());
        assert!(
            middle
                .iter()
                .all(|s| s.len() == 2 && s.iter().all(|h| (h.0 - 3.0).abs() > 1.4)),
            "{middle:?}"
        );
        assert!(end.iter().all(|s| s.iter().all(|h| (h.0 - 3.0).abs() < 0.5)), "{end:?}");
    }

    /// That column's holes, as `holes_of` has them, all together.
    fn all_holes(points: &[Point]) -> Vec<(f64, f64)> {
        holes_of(points).into_iter().flatten().collect()
    }

    /// Whether there's a hole among `holes` within `near` mm of `hole`.
    fn has_near(holes: &[(f64, f64)], hole: (f64, f64), near: f64) -> bool {
        holes.iter().any(|h| (h.0 - hole.0).hypot(h.1 - hole.1) < near)
    }

    #[test]
    fn leaves_have_a_vein_and_are_widest_before_their_middle() {
        let stitches = holes_of(&sewn_with(SatinPattern::Leaves, false));
        let holes: Vec<(f64, f64)> = stitches.iter().flatten().copied().collect();
        assert!(holes.len() > 200, "{}", holes.len());
        // Inside the margins, and the same either side of the middle.
        for &h in &holes {
            assert!((0.79..=5.21).contains(&h.0), "{h:?}");
            assert!(has_near(&holes, (6.0 - h.0, h.1), 0.7), "{h:?}");
        }
        // A vein down the middle, from a stalk before the leaf to most of
        // the way along it.
        let middle = |from: f64, to: f64| {
            (stitches.iter().filter(|s| !s.is_empty()))
                .filter(|s| (from..to).contains(&(s[0].1 / 6.0).rem_euclid(1.0)))
                .all(|s| s.iter().any(|h| (h.0 - 3.0).abs() < 0.1))
        };
        assert!(middle(0.0, 0.03) && middle(0.25, 0.7));
        // Widest nearer its stalk than its tip: holes further out a
        // third of the way along than two thirds.
        let widest = |from: f64, to: f64| {
            (holes
                .iter()
                .filter(|h| (from..to).contains(&(h.1 / 6.0).rem_euclid(1.0))))
            .map(|h| (h.0 - 3.0).abs())
            .fold(0.0, f64::max)
        };
        assert!(
            widest(0.3, 0.45) > widest(0.65, 0.8) + 0.3,
            "{} {}",
            widest(0.3, 0.45),
            widest(0.65, 0.8)
        );
        assert!(widest(0.3, 0.45) > 2.0);
    }

    #[test]
    fn diamonds_are_two_zigzags_crossing_point_to_point() {
        let holes = all_holes(&sewn_with(SatinPattern::Diamonds, false));
        assert!(holes.len() > 200, "{}", holes.len());
        // Each on one of two zigzags from the middle out to the margins
        // (0.8 mm in) and back, over a repeat: or, where they meet in
        // the middle, a point between them.
        for &(across, along) in &holes {
            let v = (along / 6.0).rem_euclid(1.0);
            let out = 2.2 * (1.0 - (2.0 * v - 1.0).abs());
            let off = (across - (3.0 + out)).abs().min((across - (3.0 - out)).abs());
            assert!(off < 0.45, "{across} {along}: {off}");
        }
        // Points in the middle where one diamond meets the next.
        for k in 1..6 {
            assert!(has_near(&holes, (3.0, 6.0 * k as f64), 0.25), "{k}");
        }
    }

    #[test]
    fn a_double_waves_holes_lie_on_two_lines_waving_side_by_side() {
        let stitches = holes_of(&sewn_with(SatinPattern::DoubleWave, false));
        assert!(stitches.iter().all(|s| s.len() <= 2));
        let holes: Vec<(f64, f64)> = stitches.iter().flatten().copied().collect();
        assert!(holes.len() > 320, "{}", holes.len());
        // Each on one of two waves, one in each half of the column
        // inside the margins (0.8 mm), going together.
        for &(across, along) in &holes {
            let wave = 1.1 * (std::f64::consts::TAU * along / 6.0).sin();
            let off = (across - (1.9 + wave)).abs().min((across - (4.1 + wave)).abs());
            assert!(off < 0.02, "{across} {along}: {off}");
        }
        // Most stitches have a hole on each.
        let pairs = stitches.iter().filter(|s| s.len() == 2).count();
        assert!(pairs > 160, "{pairs}");
    }

    #[test]
    fn stars_point_to_the_first_side_one_after_another() {
        let holes = all_holes(&sewn_with(SatinPattern::Stars, false));
        assert!(holes.len() > 200, "{}", holes.len());
        // Inside the margins (0.8 mm), with a gap between one star and
        // the next.
        for &(across, along) in &holes {
            let v = (along / 6.0).rem_euclid(1.0);
            assert!((0.79..=5.21).contains(&across), "{across}");
            assert!((0.04..=0.96).contains(&v), "{along}");
        }
        for k in 0..6 {
            let middle = 6.0 * k as f64 + 3.0;
            // Each the same either side of its middle along (as near as
            // stitches a little aslant make it).
            for h in holes.iter().filter(|h| (h.1 - middle).abs() < 3.0) {
                assert!(has_near(&holes, (h.0, 2.0 * middle - h.1), 0.7), "{h:?}");
            }
            // Its point at the first side, half way along: across from
            // it on the second side, a notch between two points, with
            // nothing nearer that side.
            assert!(has_near(&holes, (0.8, middle), 0.3), "{k}");
            let notch = (holes.iter())
                .filter(|h| (h.1 - middle).abs() < 0.2)
                .map(|h| h.0)
                .fold(f64::NEG_INFINITY, f64::max);
            assert!((3.8..4.4).contains(&notch), "{k}: {notch}");
            for point in [middle - 1.5, middle + 1.5] {
                assert!(has_near(&holes, (5.2, point), 0.45), "{k} {point}");
            }
        }
    }

    #[test]
    fn a_flipped_figure_points_back_along_the_column() {
        let r = Rails::from_centerline(&[pt(0.0, 0.0), pt(36.0, 0.0)], false, 6.0).unwrap();
        for figure in SatinPattern::ALL {
            let sewn = |flip: bool| {
                let p = SatinParams {
                    pattern: Some(figure),
                    pattern_length: 6.0,
                    pattern_flip: flip,
                    ..SatinParams::default()
                };
                all_holes(&satin(&r, &p, false).points)
            };
            let (forward, back) = (sewn(false), sewn(true));
            assert_ne!(forward, back, "{figure:?}");
            // Each the other turned end to end (as near as stitches can
            // make it that take turns where lines come together: which
            // has which may go the other way, as far as the margin): a
            // star, the same either way along, turned to point to the
            // other side.
            let turned = |(across, along): (f64, f64)| match figure {
                SatinPattern::Stars => (6.0 - across, along),
                _ => (across, 36.0 - along),
            };
            for &hole in &back {
                assert!(has_near(&forward, turned(hole), 0.9), "{figure:?} {hole:?}");
            }
            for &hole in &forward {
                assert!(has_near(&back, turned(hole), 0.9), "{figure:?} {hole:?}");
            }
        }
        // A chevron's arrowheads point back to the start: the column
        // starts with a point in its middle.
        let p = SatinParams {
            pattern: Some(SatinPattern::Chevron),
            pattern_length: 6.0,
            pattern_flip: true,
            ..SatinParams::default()
        };
        let back = all_holes(&satin(&r, &p, false).points);
        assert!(has_near(&back, (3.0, 0.0), 0.1));
    }

    #[test]
    fn a_figure_leaves_no_part_shorter_than_its_margin() {
        for figure in SatinPattern::ALL {
            for width in [6.0, 3.0, 1.5] {
                let r = Rails::from_centerline(&[pt(0.0, 0.0), pt(30.0, 0.0)], false, width).unwrap();
                let p = SatinParams {
                    pattern: Some(figure),
                    pattern_length: 5.0,
                    pattern_margin: 0.7,
                    ..SatinParams::default()
                };
                let s = satin(&r, &p, false).points;
                let shortest = s.windows(2).map(|w| w[0].distance(w[1])).fold(f64::INFINITY, f64::min);
                assert!(shortest >= 0.7 - 1e-9, "{figure:?} {width}: {shortest}");
            }
        }
    }

    #[test]
    fn a_figure_is_where_it_is_whichever_end_the_column_is_begun_from() {
        for figure in SatinPattern::ALL {
            let there = |from_end: bool| -> Vec<(f64, f64)> {
                holes_of(&sewn_with(figure, from_end)).into_iter().flatten().collect()
            };
            let (forward, backward) = (there(false), there(true));
            assert!(!forward.is_empty());
            // (Where lines come together, stitches one way and the other
            // take turns: which has which may go the other way, as far
            // as the margin.)
            let near = |h: &(f64, f64), among: &[(f64, f64)]| has_near(among, *h, 0.9);
            assert!(forward.iter().all(|h| near(h, &backward)), "{figure:?}");
            assert!(backward.iter().all(|h| near(h, &forward)), "{figure:?}");
        }
    }

    #[test]
    fn a_column_is_a_whole_number_of_a_figures_repeats() {
        // 36 mm with a wave asked to be 7 long: five of 7.2 mm.
        let r = Rails::from_centerline(&[pt(0.0, 0.0), pt(36.0, 0.0)], false, 6.0).unwrap();
        let p = SatinParams {
            pattern: Some(SatinPattern::Wave),
            pattern_length: 7.0,
            ..SatinParams::default()
        };
        let holes: Vec<(f64, f64)> = holes_of(&satin(&r, &p, false).points).into_iter().flatten().collect();
        assert!(holes.len() > 160, "{}", holes.len());
        for &(across, along) in &holes {
            let line = 3.0 + 2.2 * (std::f64::consts::TAU * along / 7.2).sin();
            assert!((across - line).abs() < 0.02, "{across} {along}: {line}");
        }
    }

    #[test]
    fn only_a_satin_has_a_figure() {
        let r = straight(6.0);
        for style in [SatinStyle::SStitch, SatinStyle::Zigzag] {
            let plain = SatinParams {
                style,
                ..SatinParams::default()
            };
            let figured = SatinParams {
                pattern: Some(SatinPattern::Hearts),
                pattern_length: 6.0,
                ..plain.clone()
            };
            assert_eq!(satin(&r, &plain, false), satin(&r, &figured, false));
        }
    }

    #[test]
    fn a_column_is_a_leg_for_each_stretch_between_its_sharp_corners() {
        // Down, then to the right: the outside of the corner is at
        // (-3, 33).
        let line = [pt(0.0, 0.0), pt(0.0, 30.0), pt(30.0, 30.0)];
        let ends = |r: &Rails| (r.a[0], r.b[0], r.a[r.a.len() - 1], r.b[r.b.len() - 1]);
        let near = |p: Point, x: f64, y: f64| p.distance(pt(x, y)) < 1e-6;
        // Left to turn round it, or with nothing sharp, it's the one.
        assert_eq!(Rails::legs(&line, false, 6.0, SatinCorners::Auto).len(), 1);
        let gentle = [pt(0.0, 0.0), pt(0.0, 30.0), pt(10.0, 60.0)];
        assert_eq!(Rails::legs(&gentle, false, 6.0, SatinCorners::Cut).len(), 1);

        // Cut: the first runs on to be square with the outside, and the
        // second starts against its side.
        let cut = Rails::legs(&line, false, 6.0, SatinCorners::Cut);
        assert_eq!(cut.len(), 2);
        let (_, _, a, b) = ends(&cut[0]);
        assert!((a.y - 33.0).abs() < 1e-6 && (b.y - 33.0).abs() < 1e-6, "{a:?} {b:?}");
        let (a, b, ..) = ends(&cut[1]);
        assert!((a.x - 3.0).abs() < 1e-6 && (b.x - 3.0).abs() < 1e-6, "{a:?} {b:?}");

        // Overlapped: the second starts square with the outside too.
        let over = Rails::legs(&line, false, 6.0, SatinCorners::Overlap);
        let (a, b, ..) = ends(&over[1]);
        assert!((a.x + 3.0).abs() < 1e-6 && (b.x + 3.0).abs() < 1e-6, "{a:?} {b:?}");

        // Mitred: each comes to a point at the outside of the corner,
        // its stitches still square to it, shorter and shorter.
        let mitred = Rails::legs(&line, false, 6.0, SatinCorners::Mitred);
        assert_eq!(mitred.len(), 2);
        let (_, _, a, b) = ends(&mitred[0]);
        assert!(near(a, -3.0, 33.0) && near(b, -3.0, 33.0), "{a:?} {b:?}");
        let (a, b, ..) = ends(&mitred[1]);
        assert!(near(a, -3.0, 33.0) && near(b, -3.0, 33.0), "{a:?} {b:?}");
        let sewn = satin(
            &mitred[0],
            &SatinParams {
                underlay: SatinUnderlay::NONE,
                pull: 0.0,
                short_stitches: false,
                ..SatinParams::default()
            },
            false,
        );
        let across: Vec<(Point, Point)> = (sewn.points.windows(2))
            .filter(|w| (w[0].x - w[1].x).abs() > 0.5)
            .map(|w| (w[0], w[1]))
            .collect();
        assert!(across.len() > 50);
        // (Square: no more down the column than the spacing.)
        assert!(across.iter().all(|(p, q)| (p.y - q.y).abs() < 0.5), "{across:?}");
        let width = |at: f64| -> f64 {
            (across.iter())
                .filter(|(p, _)| (p.y - at).abs() < 0.5)
                .map(|(p, q)| (p.x - q.x).abs())
                .fold(0.0, f64::max)
        };
        assert!((width(10.0) - 6.0).abs() < 0.05 && (width(30.0) - 3.0).abs() < 0.5 && width(32.5) < 1.0);

        // Round a loop every corner is one: a square is four legs.
        let square = [pt(0.0, 0.0), pt(20.0, 0.0), pt(20.0, 20.0), pt(0.0, 20.0)];
        for how in [SatinCorners::Mitred, SatinCorners::Cut, SatinCorners::Overlap] {
            let legs = Rails::legs(&square, true, 4.0, how);
            assert_eq!(legs.len(), 4, "{how:?}");
            assert!(
                legs.iter()
                    .all(|leg| !leg.closed && (leg.mean_width() - 4.0).abs() < 1.0)
            );
        }
    }

    /// A bend too tight for the column to turn round (a notch drawn as
    /// a tiny curve, as an outline's often is: many points, none of
    /// them turning sharply by itself) is the one corner it looks.
    #[test]
    fn a_bend_too_tight_for_the_column_is_a_corner() {
        // In along one line, round a bend 0.3 mm in radius through
        // 120°, and out along another: a notch.
        let (turn, radius, steps) = (120.0_f64.to_radians(), 0.3, 8);
        let mut line = vec![pt(-20.0, radius)];
        for k in 0..=steps {
            let by = turn * f64::from(k) / f64::from(steps);
            line.push(pt(radius * by.sin(), radius * by.cos()));
        }
        let out = pt(turn.cos(), -turn.sin());
        line.push(line[line.len() - 1] + out * 20.0);
        // (No point of it turns as much as a corner does.)
        assert!(polyline::corners(&line, CORNER_TURN).is_empty());
        for how in [SatinCorners::Mitred, SatinCorners::Cut, SatinCorners::Overlap] {
            assert_eq!(Rails::legs(&line, false, 3.0, how).len(), 2, "{how:?}");
        }
        assert_eq!(Rails::legs(&line, false, 3.0, SatinCorners::Auto).len(), 1);
        // Mitred, both come to the one point, out past the bend: where
        // the outsides of the two lines meet.
        let mitred = Rails::legs(&line, false, 3.0, SatinCorners::Mitred);
        let (tip, other) = (mitred[0].a[mitred[0].a.len() - 1], mitred[1].a[0]);
        assert!(tip.distance(other) < 0.05, "{tip:?} {other:?}");
        assert!(
            tip.distance(pt(0.0, 0.0)) > 2.0 && tip.x > 0.5 && tip.y > 0.5,
            "{tip:?}"
        );
        // A corner so sharp that the outsides would meet far off (a
        // hairpin, 160° round) still comes to one point, both columns
        // to the same, no further out than they'd each reach.
        let back = 160.0_f64.to_radians();
        let hairpin = [
            pt(-20.0, 0.0),
            pt(0.0, 0.0),
            pt(0.0, 0.0) + pt(-back.cos().abs(), back.sin()) * 20.0,
        ];
        let legs = Rails::legs(&hairpin, false, 3.0, SatinCorners::Mitred);
        assert_eq!(legs.len(), 2);
        let ends = [
            legs[0].a[legs[0].a.len() - 1],
            legs[0].b[legs[0].b.len() - 1],
            legs[1].a[0],
            legs[1].b[0],
        ];
        assert!(ends.iter().all(|end| end.distance(ends[0]) < 1e-6), "{ends:?}");
        let out = ends[0].distance(pt(0.0, 0.0));
        assert!(out > 3.0 && out < 3.4, "{out}");
        // A bend the column can turn round stays a bend: a column 3 mm
        // wide round one 6 mm in radius.
        let wide: Vec<Point> = (0..=24)
            .map(|k| {
                let by = turn * f64::from(k) / 24.0;
                pt(6.0 * by.sin(), 6.0 * by.cos())
            })
            .collect();
        assert_eq!(Rails::legs(&wide, false, 3.0, SatinCorners::Mitred).len(), 1);
    }

    /// Round a loop with one sharp corner (a drop), the one column
    /// that starts and ends at it is sewn across itself all the way:
    /// no stitch from one end of it over to the other.
    #[test]
    fn a_loop_with_one_corner_is_sewn_across_itself_all_the_way_round() {
        // A drop: a point at the top, round below.
        let mut drop = vec![pt(0.0, -30.0)];
        for k in 0..=40 {
            let by = std::f64::consts::PI * (f64::from(k) / 40.0 - 0.5) * 1.5;
            drop.push(pt(12.0 * by.cos(), 12.0 * by.sin()).rotated(std::f64::consts::FRAC_PI_2));
        }
        let plain = SatinParams {
            underlay: SatinUnderlay::NONE,
            pull: 0.0,
            ..SatinParams::default()
        };
        for how in [SatinCorners::Mitred, SatinCorners::Cut, SatinCorners::Overlap] {
            let legs = Rails::legs(&drop, true, 3.0, how);
            assert_eq!(legs.len(), 1, "{how:?}");
            let sewn = satin(&legs[0], &plain, false);
            let longest = (sewn.points.windows(2))
                .map(|w| w[0].distance(w[1]))
                .fold(0.0, f64::max);
            assert!(longest < 5.0, "{how:?}: {longest}");
        }
    }

    #[test]
    fn a_column_drawn_by_its_sides_is_cut_where_both_turn_sharply() {
        let outer = [pt(-3.0, 0.0), pt(-3.0, 33.0), pt(30.0, 33.0)];
        let inner = [pt(3.0, 0.0), pt(3.0, 27.0), pt(30.0, 27.0)];
        let rails = Rails::from_pair(&outer, &inner, false).unwrap();
        assert_eq!(rails.cornered(SatinCorners::Auto), vec![rails.clone()]);
        let last = |line: &[Point]| line[line.len() - 1];

        let cut = rails.cornered(SatinCorners::Cut);
        assert_eq!(cut.len(), 2);
        assert!((last(&cut[0].a).y - 33.0).abs() < 1e-6 && (last(&cut[0].b).y - 33.0).abs() < 1e-6);
        assert!((cut[1].a[0].x - 3.0).abs() < 1e-6 && (cut[1].b[0].x - 3.0).abs() < 1e-6);

        let over = rails.cornered(SatinCorners::Overlap);
        assert!((over[1].a[0].x + 3.0).abs() < 1e-6 && (over[1].b[0].x + 3.0).abs() < 1e-6);

        let mitred = rails.cornered(SatinCorners::Mitred);
        assert_eq!(mitred.len(), 2);
        let tip = pt(-3.0, 33.0);
        assert!(last(&mitred[0].a).distance(tip) < 1e-6 && last(&mitred[0].b).distance(tip) < 1e-6);
        assert!(mitred[1].a[0].distance(tip) < 1e-6 && mitred[1].b[0].distance(tip) < 1e-6);

        // One side turning alone is no corner.
        let straight = [pt(3.0, 0.0), pt(3.0, 40.0)];
        let lone = Rails::from_pair(
            &[pt(-3.0, 0.0), pt(-3.0, 20.0), pt(-9.0, 20.0), pt(-3.0, 40.0)],
            &straight,
            false,
        );
        assert_eq!(lone.unwrap().cornered(SatinCorners::Cut).len(), 1);
    }

    #[test]
    fn a_strip_is_a_share_of_the_column_across() {
        let r = straight(4.0);
        let strip = r.strip(0.5, 1.0).unwrap();
        assert!(strip.a.iter().all(|p| p.y.abs() < 1e-9) && strip.b.iter().all(|p| (p.y - 2.0).abs() < 1e-9));
        assert!((strip.mean_width() - 2.0).abs() < 1e-9 && (strip.length() - 20.0).abs() < 1e-9);
        assert!(r.strip(0.3, 0.3).is_none());
        // Round a loop it's a loop.
        let ring: Vec<Point> = (0..=48)
            .map(|k| {
                let t = k as f64 / 48.0 * std::f64::consts::TAU;
                pt(10.0 * t.cos(), 10.0 * t.sin())
            })
            .collect();
        let ring = Rails::from_centerline(&ring, true, 3.0).unwrap();
        let outer = ring.strip(0.0, 1.0 / 3.0).unwrap();
        assert!(
            outer.closed && (outer.mean_width() - 1.0).abs() < 0.05,
            "{}",
            outer.mean_width()
        );
    }

    #[test]
    fn a_column_entered_part_way_along_is_sewn_in_stretches_and_left_where_its_asked() {
        // A column 20 long and 3 wide, along x.
        let rails = straight(3.0);
        assert!((rails.span() - 20.0).abs() < 1e-6);
        // Where along it a place is, and how far off it.
        let (at, off) = rails.along(pt(7.0, 1.0));
        assert!((at - 7.0).abs() < 0.05 && off == 0.0, "{at} {off}");
        let (at, off) = rails.along(pt(25.0, 4.5));
        assert!((at - 20.0).abs() < 0.05 && off > 3.0, "{at} {off}");
        // A stretch of it is that much of each side.
        let stretch = rails.stretch(5.0, 12.0).unwrap();
        assert!((stretch.span() - 7.0).abs() < 1e-6);
        assert!(
            stretch
                .a
                .iter()
                .chain(&stretch.b)
                .all(|p| p.x > 4.99 && p.x < 12.01 && (p.y.abs() - 1.5).abs() < 1e-6)
        );
        assert!(rails.stretch(5.0, 5.0).is_none());

        let underlays = [
            SatinUnderlay::NONE,
            SatinUnderlay {
                center: true,
                ..SatinUnderlay::NONE
            },
            SatinUnderlay {
                edge: true,
                zigzag: true,
                ..SatinUnderlay::NONE
            },
            SatinUnderlay {
                center: true,
                zigzag: true,
                ..SatinUnderlay::NONE
            },
        ];
        for underlay in underlays {
            let p = SatinParams {
                underlay,
                ..SatinParams::default()
            };
            assert!(enters_anywhere(&rails, &p));
            for (enter, leave) in [
                (5.0, 12.0),
                (12.0, 5.0),
                (8.0, 8.0),
                (0.0, 20.0),
                (20.0, 0.0),
                (0.0, 9.0),
            ] {
                let said = format!("{underlay:?} {enter} {leave}");
                let sewn = satin_between(&rails, &p, enter, leave, None);
                // It begins where it's entered and ends where it's left.
                let (first, last) = (sewn[0].0, sewn[sewn.len() - 1].0);
                assert!(
                    (first.x - enter).abs() < 0.5 && (last.x - leave).abs() < 0.5,
                    "{said}: {first:?} {last:?}"
                );
                assert_eq!(sewn[sewn.len() - 1].1, Layer::Top, "{said}");
                // Its top covers the whole of it: a stitch across at
                // every step along, from side to side.
                let across: Vec<(Point, Point)> = (sewn.windows(2))
                    .filter(|two| two[0].1 == Layer::Top && two[1].1 == Layer::Top)
                    .map(|two| (two[0].0, two[1].0))
                    .filter(|(a, b)| (a.y - b.y).abs() > 2.9)
                    .collect();
                for step in 0..=40 {
                    let x = step as f64 * 0.5;
                    let near = across.iter().any(|(a, b)| (a.midpoint(*b).x - x).abs() < 0.45);
                    assert!(near, "{said}: nothing across at {x}");
                }
                // No stitch goes further than the next along the
                // column but a walk down its middle, or along a side.
                // And nothing but the top is sewn where the top is
                // already: every other stitch is under top sewn later.
                for (k, two) in sewn.windows(2).enumerate() {
                    if two[0].1 == Layer::Top && two[1].1 == Layer::Top {
                        assert!((two[0].0.x - two[1].0.x).abs() < 0.5, "{said}: {two:?}");
                        continue;
                    }
                    let at = two[0].0.midpoint(two[1].0).x;
                    let covered = |from: usize, to: usize| {
                        (sewn[from..to].windows(2))
                            .filter(|two| two[0].1 == Layer::Top && two[1].1 == Layer::Top)
                            .any(|two| (two[0].0.midpoint(two[1].0).x - at).abs() < 0.3)
                    };
                    assert!(
                        !covered(0, k + 1) || covered(k + 1, sewn.len()),
                        "{said}: over the top at {at}"
                    );
                }
            }
        }
        // The last stitch ends on the side the needle goes on from.
        let p = SatinParams {
            underlay: underlays[1],
            ..SatinParams::default()
        };
        for side in [-4.0, 4.0] {
            let sewn = satin_between(&rails, &p, 8.0, 8.0, Some(pt(8.0, side)));
            let last = sewn[sewn.len() - 1].0;
            assert!(last.y * side > 0.0 && (last.x - 8.0).abs() < 0.5, "{side}: {last:?}");
        }
        // Not a loop, nor a figure, nor stitches that lean.
        let ring = Rails::from_centerline(&[pt(0.0, 0.0), pt(20.0, 0.0), pt(10.0, 15.0)], true, 3.0).unwrap();
        assert!(!enters_anywhere(&ring, &p));
        let leaning = SatinParams {
            lean: 20.0,
            ..p.clone()
        };
        let figured = SatinParams {
            pattern: Some(SatinPattern::Wave),
            ..p.clone()
        };
        assert!(!enters_anywhere(&rails, &leaning) && !enters_anywhere(&rails, &figured));
    }

    #[test]
    fn the_engine_picks_underlay_by_width() {
        assert_eq!(underlay_for_width(1.0, 1.5), SatinUnderlay::NONE);
        assert!(underlay_for_width(3.0, 1.5).center);
        let wide = underlay_for_width(6.0, 1.5);
        assert!(wide.edge && wide.zigzag && !wide.center);
        assert!(spacing_for_width(0.4, 1.0) > 0.4 && spacing_for_width(0.4, 6.0) < 0.4);
    }
}
