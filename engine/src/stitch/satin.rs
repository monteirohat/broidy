//! The satin stitch: a column of stitches from side to side.
//!
//! A column is two [`Rails`], its two sides. The needle goes from one to
//! the other and back, a little further along each time. Underlay, when
//! asked for, is sewn first and along the same column.

use crate::geom::polyline::{self, Measured};
use crate::geom::{Point, distance_to_segment, segment_intersection};
use crate::model::defaults::{UNDERLAY_INSET, UNDERLAY_LENGTH};
use crate::model::{SatinStyle, SatinUnderlay};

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
}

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
        Some(Rails { a, b, closed, sync })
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
        })
    }

    /// The same column with `rungs` laid across it: where a rung crosses
    /// the two rails, those two places face each other, and a stitch
    /// there lies along the rung. A rung that misses a rail says
    /// nothing, and neither does one that crosses the rungs before it.
    pub fn with_rungs(mut self, rungs: &[Vec<Point>]) -> Rails {
        // How far along a rail the rung first crosses it.
        let crossing = |rail: &[Point], rung: &[Point]| -> Option<f64> {
            let mut along = 0.0;
            let mut first: Option<f64> = None;
            for side in rail.windows(2) {
                let length = side[0].distance(side[1]);
                for step in rung.windows(2) {
                    if let Some((t, _)) = segment_intersection(side[0], side[1], step[0], step[1]) {
                        let here = along + t * length;
                        first = Some(first.map_or(here, |f| f.min(here)));
                    }
                }
                along += length;
            }
            first
        };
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
        }
        self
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
    length: f64,
}

impl<'a> Column<'a> {
    fn new(r: &'a Rails) -> Column<'a> {
        Column::spaced(r, false)
    }

    /// `even`: the column's own distance is its middle's (the mean of
    /// the two rails'), and not the longer rail's.
    fn spaced(r: &'a Rails, even: bool) -> Column<'a> {
        let (a, b) = (Measured::new(&r.a), Measured::new(&r.b));
        let mut stations = vec![(0.0, 0.0, 0.0)];
        let ends = std::iter::once((a.length(), b.length()));
        for (sa, sb) in r.sync.iter().copied().chain(ends) {
            let &(u, la, lb) = stations.last().unwrap();
            let (sa, sb) = (sa.clamp(la, a.length()), sb.clamp(lb, b.length()));
            let step = if even {
                ((sa - la) + (sb - lb)) / 2.0
            } else {
                (sa - la).max(sb - lb)
            };
            if step > 1e-9 {
                stations.push((u + step, sa, sb));
            }
        }
        let length = stations.last().unwrap().0;
        Column { a, b, stations, length }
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
    /// How far each end of a stitch is carried past its rail.
    pub pull: f64,
    /// Stitches longer than this are sewn in parts. 0: never.
    pub split: f64,
    /// Shorten stitches on the inside of tight bends.
    pub short_stitches: bool,
    /// How far the stitches lean from straight across, degrees.
    pub lean: f64,
    /// Stitches spaced evenly along the column's middle, and not along
    /// the outside of each bend.
    pub even: bool,
}

impl Default for SatinParams {
    fn default() -> Self {
        SatinParams {
            spacing: 0.4,
            style: SatinStyle::Satin,
            underlay: SatinUnderlay::NONE,
            underlay_inset: UNDERLAY_INSET,
            pull: 0.0,
            split: 0.0,
            short_stitches: true,
            lean: 0.0,
            even: false,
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
/// Between the zigzag underlay's needle points, along the column, mm.
const ZIGZAG_UNDERLAY_STEP: f64 = 1.5;
/// Where the parts of split stitches fall, stitch after stitch, as
/// shares of a part: spread so the splits of neighbouring stitches
/// don't line up into a ridge across the column.
const SPLIT_SHIFTS: [f64; 4] = [-0.3, 0.1, -0.1, 0.3];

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
    // Each pass leaves the needle at one end of the column or the other,
    // and the next one starts from there.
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
        let pairs = col.pairs(ZIGZAG_UNDERLAY_STEP, at_end);
        points.extend(pairs.iter().enumerate().map(|(i, x)| {
            let (a, b) = x.inset(p.underlay_inset);
            if i % 2 == 0 { a } else { b }
        }));
        at_end = !at_end || rails.closed;
    }
    points.dedup_by(|b, a| a.distance(*b) < 1e-9);
    let underlay = points.len();
    if p.even {
        points.extend(top(&Column::spaced(rails, true), rails.closed, p, at_end));
    } else {
        points.extend(top(&col, rails.closed, p, at_end));
    }
    SatinStitches { points, underlay }
}

fn top(col: &Column, closed: bool, p: &SatinParams, backward: bool) -> Vec<Point> {
    let spacing = match p.style {
        SatinStyle::Satin | SatinStyle::SStitch => p.spacing,
        SatinStyle::Zigzag => p.spacing * 3.0,
    };
    // A needle point every half spacing, on one rail then the other.
    let mut n = (col.length / (spacing / 2.0).max(1e-6) - 1e-9).ceil().max(1.0) as usize;
    if closed {
        n = (n + n % 2).max(2);
    }
    let across = |k: usize| {
        let u = col.length * k as f64 / n as f64;
        col.leaning(col.at(if backward { col.length - u } else { u }), p.lean, closed)
    };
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
    let mut out = Vec::with_capacity(n + 3);
    if closed {
        for k in 0..n {
            out.push(needle(&across(k), k % 2 == 0, k / 2));
        }
        out.push(out[0]);
    } else {
        // Square across at each end, so the column's ends are full.
        let first = across(0);
        out.push(needle(&first, true, 0));
        out.push(needle(&first, false, 0));
        for k in 1..=n {
            out.push(needle(&across(k), k % 2 == 1, k.div_ceil(2)));
        }
        let last = across(n);
        out.push(needle(&last, n.is_multiple_of(2), 0));
    }
    out.dedup_by(|b, a| a.distance(*b) < 1e-9);
    match p.style {
        SatinStyle::Satin if p.split > 0.0 => split_long(&out, p.split),
        SatinStyle::SStitch => s_stitched(&out),
        _ => out,
    }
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

/// Stitches longer than `max` sewn in parts, the parts placed so they
/// don't line up from one stitch to the next.
fn split_long(points: &[Point], max: f64) -> Vec<Point> {
    let mut out = Vec::with_capacity(points.len());
    for (i, w) in points.windows(2).enumerate() {
        out.push(w[0]);
        let len = w[0].distance(w[1]);
        if len > max {
            let parts = (len / max).ceil() as usize;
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
        assert!(longest(&s.points) <= 7.0 + 1.3, "{}", longest(&s.points));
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

    #[test]
    fn the_engine_picks_underlay_by_width() {
        assert_eq!(underlay_for_width(1.0, 1.5), SatinUnderlay::NONE);
        assert!(underlay_for_width(3.0, 1.5).center);
        let wide = underlay_for_width(6.0, 1.5);
        assert!(wide.edge && wide.zigzag && !wide.center);
        assert!(spacing_for_width(0.4, 1.0) > 0.4 && spacing_for_width(0.4, 6.0) < 0.4);
    }
}
