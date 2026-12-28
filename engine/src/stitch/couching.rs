//! Couching: a yarn laid on the cloth and held down by the needle's
//! thread, as it's sewn with a couching foot. The yarn comes out of the
//! foot beside the needle and lies wherever the needle has been, so
//! all that's planned is the needle's way: along the line the yarn is
//! to follow, with a small triangle across it every so far that tacks
//! it down.
//!
//! Over what a shape encloses the yarn is laid in rows a triangle's
//! width apart ([`laid`]): round and round following the outline
//! (`spiral`), or back and forth (`zigzag`), in as few lines as it
//! can be, each new line being a stop of the machine; and what's too
//! narrow for rows has a line down its middle (`narrow`).

mod depth;
mod narrow;
mod spiral;
mod ways;
mod zigzag;

use super::fill::Bend;
use super::running;
use crate::geom::polyline::{self, Measured};
use crate::geom::{Area, Point};
use crate::model::{YarnCorner, YarnRows};

/// How long the stitches are that run from a line's start to its first
/// triangle and from its last to its end, mm, at the most.
pub const END_RUN: f64 = 2.5;
/// The most of the spacing a triangle is long: there's always a
/// stretch of plain line between one triangle and the next.
const LONGEST: f64 = 0.7;
/// A whole number of spacings is told from one a hair short by this
/// much, mm, so that the count of triangles is the same wherever it's
/// worked out.
const WHOLE: f64 = 1e-6;

/// A corner of a closed line this near the place it's to end at, mm,
/// is where it's begun: no point is made right beside it.
const AT_CORNER: f64 = 0.1;

/// The lines of yarn of an object that's to end at `end`, in the
/// order and the way they're sewn for it: each a line as it's drawn
/// and whether it's closed (given, and returned, with its first point
/// again at its end).
///
/// The line `end` is on, or nearest, is sewn last, the others before
/// it in the order they had. Closed, it's begun at the place on it
/// nearest `end`, goes once round and finishes there. Open, it's sewn
/// whole towards whichever of its ends is nearer that place as the
/// line goes, and finishes at that end: the yarn lies wherever the
/// needle goes, so nothing is sewn on from there to `end`, nor back
/// along the line.
pub fn ending_at(mut lines: Vec<(Vec<Point>, bool)>, end: Point) -> Vec<(Vec<Point>, bool)> {
    let far = |line: &[Point]| polyline::nearest(line, end).map_or(f64::INFINITY, |near| near.distance);
    let mut last: Option<(usize, f64)> = None;
    for (k, (line, _)) in lines.iter().enumerate() {
        let far = far(line);
        // (Of two as near, the one listed first.)
        if last.is_none_or(|(_, least)| far < least - 1e-9) {
            last = Some((k, far));
        }
    }
    let Some((last, _)) = last else {
        return lines;
    };
    let (line, closed) = lines.remove(last);
    let Some(near) = polyline::nearest(&line, end) else {
        lines.push((line, closed));
        return lines;
    };
    let turned = if closed && line.len() >= 3 {
        let ring = &line[..line.len() - 1];
        let (before, after) = (near.segment % ring.len(), (near.segment + 1) % ring.len());
        // Begun at a corner of its own, where one is as good as there.
        let corner = [before, after]
            .into_iter()
            .map(|k| (ring[k].distance(near.point), k))
            .filter(|(far, _)| *far <= AT_CORNER)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let mut round = match corner {
            Some((_, k)) => polyline::rotate_ring(ring, k),
            None => {
                let mut round = vec![near.point];
                round.extend(polyline::rotate_ring(ring, after));
                round
            }
        };
        round.push(round[0]);
        round
    } else if near.along < polyline::length(&line) / 2.0 - 1e-9 {
        line.into_iter().rev().collect()
    } else {
        line
    };
    lines.push((turned, closed));
    lines
}

/// How long a triangle is along its line, mm, for triangles `spacing`
/// apart and `width` across: as long as it's wide, and no more than
/// [`LONGEST`] of the spacing.
pub fn unit_length(spacing: f64, width: f64) -> f64 {
    width.min(LONGEST * spacing)
}

/// The needle points that couch a yarn along `line`, sewn from its
/// first point to its last (a closed line is given with its first
/// point again at its end).
///
/// Every `spacing` along the line there's a triangle pointing the way
/// it's sewn: its tip on the line, its base `width` long across the
/// line, a triangle's length behind the tip as the line goes, square
/// to the straight way from where it crosses to the tip. With the
/// needle on a tip, it goes back to the base's corner on the right of
/// the way sewn (as seen with y down), across the yarn to the other
/// corner, and forward to the tip again; then in one stitch to the
/// next tip, round a bend too, with no needle point between. What the
/// triangles leave over of the line is shared between its two ends,
/// which are sewn in running stitches no longer than [`END_RUN`].
///
/// A line too short for one triangle, or triangles with no width, is
/// a running stitch from end to end.
pub fn couching(line: &[Point], spacing: f64, width: f64) -> Vec<Point> {
    let mut pts = line.to_vec();
    pts.dedup_by(|b, a| a.distance(*b) < 1e-9);
    if pts.len() < 2 {
        return pts;
    }
    let along = Measured::new(&pts);
    let whole = along.length();
    let long = unit_length(spacing, width);
    if width <= 0.0 || spacing <= 0.0 || whole < long {
        return running::run(&pts, END_RUN);
    }
    let units = ((whole - long) / spacing + WHOLE).floor().max(0.0) as usize + 1;
    let lead = ((whole - ((units - 1) as f64 * spacing + long)) / 2.0).max(0.0);
    let crossing = |k: usize| lead + k as f64 * spacing;
    let mut out = running::run(&along.slice(0.0, crossing(0) + long), END_RUN);
    for k in 0..units {
        let tip = along.at(crossing(k) + long);
        let base = along.at(crossing(k));
        // The way the triangle points: straight from where its base
        // crosses to its tip (along the line there, where the two are
        // the one place: a line doubled back on itself).
        let way = match (tip - base).normalized() {
            way if way == Point::ZERO => along.tangent(crossing(k) + long),
            way => way,
        };
        let right = way.perp() * (width / 2.0);
        if k > 0 {
            out.push(tip);
        }
        out.extend([base + right, base - right, tip]);
    }
    let last = crossing(units - 1) + long;
    if whole - last > 1e-9 {
        out.extend(running::run(&along.slice(last, whole), END_RUN).into_iter().skip(1));
    }
    // The line's last point exactly, not as arithmetic left it.
    *out.last_mut().unwrap() = pts[pts.len() - 1];
    out
}

/// What's said of a shape filled with yarn that has a part too small
/// to hold any (a whole part of it: see [`Laid::bare`]).
pub const NO_ROOM: &str = "A part of this shape is too small to hold a line of yarn, and nothing is sewn there: couch it \
                           along its outline, or make it bigger.";

/// How yarn is laid over what a shape encloses.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laying {
    /// Round and round, or back and forth.
    pub rows: YarnRows,
    /// Round and round, from the middle outward.
    pub center: bool,
    /// Back and forth, the corner the first row begins in. None: the
    /// one that lays the least yarn between the shape's parts.
    pub corner: Option<YarnCorner>,
    /// It ends on the point it began at.
    pub back: bool,
    /// Which way zigzag rows run, radians clockwise from level.
    pub angle: f64,
    /// A line zigzag rows follow in place of running straight, where
    /// it is on the cloth, in straight pieces.
    pub guide: Option<Vec<Point>>,
}

/// Yarn laid over a shape.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laid {
    /// The lines of yarn, in the order they're sewn: the rows first,
    /// then a line down the middle of each place too narrow for rows.
    /// One that ends where it began has its first point again at its
    /// end.
    pub lines: Vec<Vec<Point>>,
    /// How many whole parts of the shape hold no yarn at all, too
    /// small for a row and for a line down their middle.
    pub bare: usize,
}

/// Rows of yarn are never laid closer than this, mm, however narrow
/// the triangles.
const LEAST_GAP: f64 = 1.0;
/// Rows that follow a line are bent back onto the cloth in steps of
/// this much of a row's gap, and what the bending leaves within that
/// much of a gap of straight is left out again.
const BENT_IN: f64 = 0.5;
const BENT_TO: f64 = 0.05;
/// A line down the middle of an arm or an end of a wider part is laid
/// if it's at least this many triangles' widths long (down a part
/// that's narrow as a whole, one width).
const ARM: f64 = 3.0;

/// Lays yarn over `area` for triangles `width` mm wide: rows that far
/// apart (a millimetre at the least), the outermost half as far inside
/// the outline, in as few lines as they can be laid in with all of the
/// yarn inside the shape; then a line down the middle of each place
/// too narrow for rows.
pub fn laid(area: &Area, width: f64, how: &Laying) -> Laid {
    if area.is_empty() || !width.is_finite() || width <= 0.0 {
        return Laid::default();
    }
    let gap = width.max(LEAST_GAP);
    let bend = (how.guide.as_deref())
        .filter(|_| how.rows == YarnRows::Zigzag)
        .and_then(Bend::new);
    let rows = match (how.rows, bend) {
        (YarnRows::Spiral, _) => spiral::spiral(area, gap, how.center, how.back),
        // Along a line: the shape straightened along it, the rows laid
        // level there, and the yarn bent back as the line is.
        (YarnRows::Zigzag, Some(bend)) => (zigzag::zigzag(&bend.level(area), gap, how.corner, how.back, 0.0).iter())
            .map(|line| {
                let mut bent = polyline::simplify(&bend.back(line, gap * BENT_IN), gap * BENT_TO);
                if how.back && line.len() >= 2 && line[0] == line[line.len() - 1] {
                    let last = bent.len() - 1;
                    bent[last] = bent[0];
                }
                bent
            })
            .collect(),
        (YarnRows::Zigzag, None) => zigzag::zigzag(area, gap, how.corner, how.back, how.angle),
    };
    let narrow = match how.rows {
        YarnRows::Spiral => narrow::beside_rings(area, gap),
        YarnRows::Zigzag => narrow::beside_rows(area, gap, &rows),
    };
    let mut laid = Laid { lines: rows, bare: 0 };
    for (place, whole) in narrow {
        let least = if whole { width } else { ARM * width };
        let middles = narrow::middles(&place, least);
        if whole && middles.is_empty() {
            laid.bare += 1;
        }
        laid.lines.extend(middles);
    }
    laid
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{polyline, pt};

    /// How far a needle point may be from the line and still be on it.
    const ON: f64 = 1e-6;

    fn off(line: &[Point], at: Point) -> f64 {
        polyline::nearest(line, at).unwrap().distance
    }

    /// The stitches across the yarn: those with both ends off the line.
    fn bases(line: &[Point], sewn: &[Point]) -> Vec<(Point, Point)> {
        sewn.windows(2)
            .filter(|w| off(line, w[0]) > ON && off(line, w[1]) > ON)
            .map(|w| (w[0], w[1]))
            .collect()
    }

    fn straight(long: f64) -> Vec<Point> {
        vec![pt(0.0, 0.0), pt(long, 0.0)]
    }

    #[test]
    fn a_straight_line_is_couched_with_triangles_a_spacing_apart_pointing_the_way_its_sewn() {
        let line = straight(30.0);
        let sewn = couching(&line, 3.0, 1.8);
        assert_eq!(sewn[0], pt(0.0, 0.0));
        assert_eq!(*sewn.last().unwrap(), pt(30.0, 0.0));
        // Ten triangles: each base 1.8 long and square across the line,
        // 3 mm from the one before.
        let bases = bases(&line, &sewn);
        assert_eq!(bases.len(), 10);
        for (k, (from, to)) in bases.iter().enumerate() {
            assert!((from.distance(*to) - 1.8).abs() < 1e-9, "{k}");
            assert!((from.x - to.x).abs() < 1e-9, "{k}");
            assert!((from.x - (0.6 + 3.0 * k as f64)).abs() < 1e-9, "{k}: {from:?}");
            // (From the corner on the right of the way sewn, y down.)
            assert!((from.y - 0.9).abs() < 1e-9 && (to.y + 0.9).abs() < 1e-9, "{k}");
        }
        // One stitch of each goes backward.
        let backward = sewn.windows(2).filter(|w| w[1].x < w[0].x - 1e-9).count();
        assert_eq!(backward, 10);
        // Nothing reaches further from the yarn than half a width.
        assert!(sewn.iter().all(|at| off(&line, *at) <= 0.9 + 1e-9));
        // From each tip the needle goes straight to the next: nine
        // stitches 3 mm long, with no needle point where a base crosses.
        let tips: Vec<f64> = (0..10).map(|k| 2.4 + 3.0 * k as f64).collect();
        let on_tip = |at: Point| at.y.abs() < ON && tips.iter().any(|tip| (at.x - tip).abs() < 1e-9);
        let between: Vec<f64> = (sewn.windows(2))
            .filter(|w| on_tip(w[0]) && on_tip(w[1]) && w[0].distance(w[1]) > 1e-9)
            .map(|w| w[0].distance(w[1]))
            .collect();
        assert_eq!(between.len(), 9);
        assert!(between.iter().all(|long| (long - 3.0).abs() < 1e-9), "{between:?}");
        for k in 0..10 {
            let crossing = pt(0.6 + 3.0 * k as f64, 0.0);
            assert!(sewn.iter().all(|at| at.distance(crossing) > 0.1), "{k}");
        }
        // The start, a run to the first tip, ten triangles of three
        // stitches, nine stitches between them, and a run to the end.
        assert_eq!(sewn.len(), 42);
        assert!((sewn[1].x - 2.4).abs() < 1e-9 && (sewn[sewn.len() - 2].x - 29.4).abs() < 1e-9);
    }

    #[test]
    fn what_the_triangles_leave_over_is_shared_between_the_lines_two_ends() {
        let line = straight(31.7);
        let sewn = couching(&line, 3.0, 1.8);
        let bases = bases(&line, &sewn);
        assert_eq!(bases.len(), 10);
        assert!((bases[0].0.x - 1.45).abs() < 1e-9, "{:?}", bases[0]);
        // (The last tip is the needle point before the run to the end.)
        let tip = bases[9].0.x + 1.8;
        assert!((31.7 - tip - 1.45).abs() < 1e-9, "{tip}");
        assert!(sewn.iter().any(|at| at.distance(pt(tip, 0.0)) < 1e-9));
    }

    #[test]
    fn a_whole_number_of_spacings_is_counted_the_same_however_its_reckoned() {
        // 1.8 for the first triangle and ten spacings more is eleven,
        // a hair under as a hair over.
        for long in [31.8 - 1e-9, 31.8, 31.8 + 1e-9] {
            let line = straight(long);
            let sewn = couching(&line, 3.0, 1.8);
            assert_eq!(bases(&line, &sewn).len(), 11, "{long}");
            assert_eq!(*sewn.last().unwrap(), pt(long, 0.0));
        }
    }

    #[test]
    fn a_line_too_short_for_a_triangle_is_a_running_stitch() {
        let sewn = couching(&straight(1.0), 3.0, 1.8);
        assert_eq!(sewn, vec![pt(0.0, 0.0), pt(1.0, 0.0)]);
        // And so is any line, with triangles of no width.
        let plain = couching(&straight(10.0), 3.0, 0.0);
        assert_eq!(plain, running::run(&straight(10.0), END_RUN));
        assert!(couching(&[pt(1.0, 1.0)], 3.0, 1.8).len() < 2);
    }

    #[test]
    fn round_a_closed_line_the_triangles_follow_it_and_it_ends_where_it_began() {
        let ring: Vec<Point> = (0..=64)
            .map(|k| Point::from_angle(std::f64::consts::TAU * f64::from(k % 64) / 64.0) * 20.0)
            .collect();
        let sewn = couching(&ring, 3.0, 1.8);
        assert_eq!(sewn[0], ring[0]);
        assert_eq!(*sewn.last().unwrap(), ring[0]);
        for at in &sewn {
            assert!((at.length() - 20.0).abs() <= 0.95, "{at:?}");
        }
        let bases = bases(&ring, &sewn);
        assert_eq!(bases.len(), 42);
        // After each triangle the needle is on the ring, at its tip,
        // and so is the needle point after that, the next tip or one
        // of the run to the end: nothing between tips.
        for k in 0..sewn.len() - 2 {
            if off(&ring, sewn[k]) > ON && off(&ring, sewn[k + 1]) > ON {
                let tip = sewn[k + 2];
                assert!(off(&ring, tip) <= ON, "{k}");
                let Some(next) = sewn.get(k + 3) else { continue };
                assert!(off(&ring, *next) <= ON, "{k}");
                // (Tip to tip: a spacing, as near as the bend has it.)
                if sewn.get(k + 4).is_some_and(|corner| off(&ring, *corner) > ON) {
                    assert!((tip.distance(*next) - 3.0).abs() < 0.05, "{k}");
                }
            }
        }
        // Each triangle points the way the ring is sewn: its base is
        // square to the straight way from its crossing to its tip.
        for (k, (from, to)) in bases.iter().enumerate() {
            let crossing = from.midpoint(*to);
            let at = sewn.iter().position(|p| p == to).unwrap();
            let way = (sewn[at + 1] - crossing).normalized();
            assert!((*to - *from).normalized().dot(way).abs() < 1e-9, "{k}");
            assert!(((*to - *from).length() - 1.8).abs() < 1e-9, "{k}");
            // (Its first corner on the right: inside a ring sewn
            // clockwise on the screen, as this one is.)
            assert!(from.length() < to.length(), "{k}");
        }
    }

    #[test]
    fn no_stitch_is_longer_than_the_spacing_and_the_ends_are_run_in_short_stitches() {
        let line = straight(100.0);
        let sewn = couching(&line, 6.0, 1.8);
        assert!(sewn.windows(2).all(|w| w[0].distance(w[1]) <= 6.0 + 1e-9));
        let first = sewn.iter().position(|at| off(&line, *at) > ON).unwrap();
        assert!(first >= 2);
        assert!(sewn[..first].windows(2).all(|w| w[0].distance(w[1]) <= END_RUN + 1e-9));
        let last = sewn.iter().rposition(|at| off(&line, *at) > ON).unwrap();
        assert!(
            sewn[last + 1..]
                .windows(2)
                .all(|w| w[0].distance(w[1]) <= END_RUN + 1e-9)
        );
    }

    #[test]
    fn a_triangle_is_as_long_as_its_wide_and_never_more_than_seven_tenths_of_the_spacing() {
        assert_eq!(unit_length(3.0, 1.8), 1.8);
        assert!((unit_length(1.5, 4.0) - 1.05).abs() < 1e-12);
        // Closest and widest: twenty on 30 mm, none wider than 4.
        let line = straight(30.0);
        let sewn = couching(&line, 1.5, 4.0);
        assert_eq!(bases(&line, &sewn).len(), 20);
        assert!(sewn.iter().all(|at| off(&line, *at) <= 2.0 + 1e-9));
    }

    #[test]
    fn the_line_an_end_is_on_is_sewn_last_and_towards_it() {
        let open = |y: f64| (vec![pt(0.0, y), pt(40.0, y)], false);
        let ring = || {
            let ring = vec![
                pt(0.0, 20.0),
                pt(40.0, 20.0),
                pt(40.0, 60.0),
                pt(0.0, 60.0),
                pt(0.0, 20.0),
            ];
            (ring, true)
        };
        // Nearer its first point: sewn the other way, to end there.
        let sewn = ending_at(vec![open(0.0), open(10.0), ring()], pt(15.0, 0.4));
        assert_eq!(sewn[0], open(10.0));
        assert_eq!(sewn[1], ring());
        assert_eq!(sewn[2], (vec![pt(40.0, 0.0), pt(0.0, 0.0)], false));
        // Nearer its last, or at the middle: as it's drawn.
        for x in [20.0, 31.0] {
            let sewn = ending_at(vec![open(0.0), open(10.0)], pt(x, 9.0));
            assert_eq!(sewn, vec![open(0.0), open(10.0)]);
        }
        // A closed one goes round from the place and back to it, the
        // way it's drawn.
        let sewn = ending_at(vec![ring(), open(0.0)], pt(41.0, 30.0));
        assert_eq!(sewn[0], open(0.0));
        let round = vec![
            pt(40.0, 30.0),
            pt(40.0, 60.0),
            pt(0.0, 60.0),
            pt(0.0, 20.0),
            pt(40.0, 20.0),
            pt(40.0, 30.0),
        ];
        assert_eq!(sewn[1], (round, true));
        // From a corner of its own, where the place is as good as on it.
        let sewn = ending_at(vec![ring()], pt(40.0, 59.95));
        assert_eq!(sewn[0].0[0], pt(40.0, 60.0));
        assert_eq!(sewn[0].0.len(), 5);
        assert_eq!(*sewn[0].0.last().unwrap(), pt(40.0, 60.0));
    }

    #[test]
    fn a_corner_of_the_line_has_no_needle_point_between_two_tips() {
        // An L: the tips either side of its corner are joined straight
        // across it.
        let line = vec![pt(0.0, 0.0), pt(10.5, 0.0), pt(10.5, 12.0)];
        let sewn = couching(&line, 3.0, 1.8);
        assert!(sewn.iter().all(|at| at.distance(pt(10.5, 0.0)) > 0.5), "{sewn:?}");
        assert_eq!(bases(&line, &sewn).len(), 7);
    }
}
