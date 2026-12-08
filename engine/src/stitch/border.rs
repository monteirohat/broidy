//! A border: the outline of a shape sewn as a running stitch twice over
//! the same holes, the way a hand digitiser's outline is.
//!
//! The rule is measured on a design whose outline its maker calls perfect
//! (the "Urso-Rei" pattern): stitches as long as they're let be on the
//! straight (2.4 mm there), shorter round a curve so that none strays more
//! than a twenty-fifth of a millimetre from it, never under a millimetre,
//! and a hole in every corner. The line is gone over twice through the
//! same holes; and it never ends in the hole it began in, where the needle
//! would go down a third time on top of the lock stitches.

use crate::geom::Point;

/// The shortest a stitch is made round a curve, mm.
const LEAST: f64 = 1.0;
/// How far a stitch may pass from the curve it's sewn along, mm.
const GAP: f64 = 0.04;
/// A turn of this much or more is a corner: a hole goes in it. Degrees.
const CORNER: f64 = 30.0;
/// The line is read at points this far apart, mm.
const SAMPLE: f64 = 0.1;
/// A line that ends this near where it began goes round a shape, mm.
const CLOSES: f64 = 0.5;
/// The longest and shortest its stitches can be asked to be on the
/// straight, mm; and the most times it can go over its line.
const LENGTHS: (f64, f64) = (0.5, 12.0);
const MOST_PASSES: u32 = 5;

/// The value at `x` of what's `ys` at `xs` (which go up), straight
/// between them.
fn between(x: f64, xs: &[f64], ys: &[f64]) -> f64 {
    let k = xs.partition_point(|&v| v < x).clamp(1, xs.len() - 1);
    let span = xs[k] - xs[k - 1];
    let t = if span > 1e-12 {
        ((x - xs[k - 1]) / span).clamp(0.0, 1.0)
    } else {
        1.0
    };
    ys[k - 1] + (ys[k] - ys[k - 1]) * t
}

/// A line at points evenly spaced along it, about [`SAMPLE`] apart, and
/// how far along it each is.
fn sampled(line: &[Point]) -> (Vec<Point>, Vec<f64>) {
    let mut along = vec![0.0];
    for w in line.windows(2) {
        along.push(along[along.len() - 1] + w[0].distance(w[1]));
    }
    let whole = along[along.len() - 1];
    if whole < 1e-9 {
        return (vec![line[0]], vec![0.0]);
    }
    let count = ((whole / SAMPLE).ceil() as usize + 1).max(2);
    let (xs, ys): (Vec<f64>, Vec<f64>) = line.iter().map(|p| (p.x, p.y)).unzip();
    let s: Vec<f64> = (0..count).map(|k| whole * k as f64 / (count - 1) as f64).collect();
    (
        s.iter()
            .map(|&at| Point::new(between(at, &along, &xs), between(at, &along, &ys)))
            .collect(),
        s,
    )
}

/// Where the needle goes down along an open line, its ends among them:
/// the stitches no longer than `most`, and which of the holes are in
/// corners.
fn holes(line: &[Point], most: f64) -> Vec<(Point, bool)> {
    use std::f64::consts::{PI, TAU};
    let least = LEAST.min(most);
    let (p, s) = sampled(line);
    let n = p.len();
    if n < 2 {
        return vec![(line[0], false), (line[line.len() - 1], false)];
    }
    // Which way the line goes from each point to the next, never jumping
    // a whole turn from one to the next.
    let mut ang: Vec<f64> = Vec::with_capacity(n - 1);
    for w in p.windows(2) {
        let mut a = (w[1].y - w[0].y).atan2(w[1].x - w[0].x);
        if let Some(&before) = ang.last() {
            while a - before > PI {
                a -= TAU;
            }
            while a - before < -PI {
                a += TAU;
            }
        }
        ang.push(a);
    }
    let last_ang = ang.len() - 1;
    // How far it turns about each point, over 0.4 mm either side.
    let k = (0.4 / SAMPLE).round().max(1.0) as usize;
    let mut turn = vec![0.0; n];
    for (i, turned) in turn.iter_mut().enumerate().take(n - 1).skip(1) {
        let (a0, a1) = (ang[i.saturating_sub(k)], ang[(i + k - 1).min(last_ang)]);
        *turned = (a1 - a0).to_degrees().abs();
    }
    // The corners: where a run of points that turn enough breaks most.
    let mut corners = vec![0usize];
    let mut i = 1;
    while i < n - 1 {
        if turn[i] > CORNER {
            let mut j = i;
            while j + 1 < n - 1 && turn[j + 1] > CORNER {
                j += 1;
            }
            let breaks = |x: usize| (ang[x.min(last_ang)] - ang[x - 1]).abs();
            let m = (i..=j).fold(i, |best, x| if breaks(x) > breaks(best) { x } else { best });
            let before = corners[corners.len() - 1];
            if s[m] - s[before] >= least {
                corners.push(m);
            } else if corners.len() > 1 && turn[m] > turn[before] {
                // (Two corners on top of each other: the sharper one.)
                let at = corners.len() - 1;
                corners[at] = m;
            }
            i = j + 1;
        } else {
            i += 1;
        }
    }
    if s[n - 1] - s[corners[corners.len() - 1]] >= least || corners.len() == 1 {
        corners.push(n - 1);
    } else {
        let at = corners.len() - 1;
        corners[at] = n - 1;
    }
    // How tightly it curves at each point (one over the radius), over
    // half a mm either side.
    let w = (0.5 / SAMPLE).round().max(1.0) as usize;
    let mut curve = vec![0.0; n];
    for (i, bent) in curve.iter_mut().enumerate() {
        let (a, b) = (i.saturating_sub(w), (i + w - 1).min(last_ang));
        if b > a {
            *bent = (ang[b] - ang[a]).abs() / (s[(b + 1).min(n - 1)] - s[a]).max(1e-6);
        }
    }
    let (xs, ys): (Vec<f64>, Vec<f64>) = p.iter().map(|q| (q.x, q.y)).unzip();
    let at = |along: f64| Point::new(between(along, &s, &xs), between(along, &s, &ys));
    let mut out = vec![(p[0], false)];
    for pair in corners.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let stretch = &s[a..=b];
        let mut bent = curve[a..=b].to_vec();
        // (Near a corner, the corner's own turn isn't a curve.)
        let edge = (0.5 / SAMPLE).round() as usize;
        if bent.len() > 2 * edge + 2 {
            let (first, last) = (bent[edge], bent[bent.len() - edge - 1]);
            let len = bent.len();
            bent[..edge].fill(first);
            bent[len - edge..].fill(last);
        }
        let step: Vec<f64> = bent
            .iter()
            .map(|&c| (8.0 * GAP / c.max(1e-6)).sqrt().clamp(least, most))
            .collect();
        // A stitch ahead and one behind: the shortest step there is near.
        let near = (1.0 / SAMPLE).round() as usize;
        let step: Vec<f64> = (0..step.len())
            .map(|i| {
                step[i.saturating_sub(near)..(i + near + 1).min(step.len())]
                    .iter()
                    .copied()
                    .fold(f64::MAX, f64::min)
            })
            .collect();
        // How many stitches along the stretch each point is.
        let mut count = vec![0.0];
        for (k, w) in stretch.windows(2).enumerate() {
            count.push(count[count.len() - 1] + (w[1] - w[0]) / step[k]);
        }
        let whole = count[count.len() - 1];
        let placed = |stitches: usize| -> Vec<f64> {
            (1..=stitches)
                .map(|k| between(whole * k as f64 / stitches as f64, &count, stretch))
                .collect()
        };
        let spans = |places: &[f64]| -> (f64, f64) {
            let mut from = stretch[0];
            let (mut short, mut long) = (f64::MAX, 0.0f64);
            for &to in places {
                (short, long) = (short.min(to - from), long.max(to - from));
                from = to;
            }
            (short, long)
        };
        // Rounding up leaves short stitches (2.1 steps would be three of
        // seven tenths): one fewer at a time while the shortest is under
        // the least, unless that makes one too long.
        let mut stitches = ((whole - 1e-9).ceil() as usize).max(1);
        while stitches > 1 {
            if spans(&placed(stitches)).0 >= 0.95 * least || spans(&placed(stitches - 1)).1 > 1.02 * most {
                break;
            }
            stitches -= 1;
        }
        out.extend(placed(stitches).into_iter().map(|along| (at(along), false)));
        // The stretch ends in its corner (or the line's end), exactly.
        let end = out.len() - 1;
        out[end] = (p[b], b + 1 < n);
    }
    out
}

/// How much a closed line turns at one of its points, degrees.
fn turning(ring: &[Point], i: usize) -> f64 {
    let n = ring.len();
    let (a, b, c) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
    let (from, to) = ((b.y - a.y).atan2(b.x - a.x), (c.y - b.y).atan2(c.x - b.x));
    let mut turn = (to - from).to_degrees().abs();
    if turn > 180.0 {
        turn = 360.0 - turn;
    }
    turn
}

/// A border's needle points, in the order they're sewn: along `path`,
/// which is a shape's outline where it ends where it began, `passes`
/// times over the same holes, the stitches no longer than `most` mm.
///
/// A shape's outline is gone round as many times, from a hole away from
/// its corners, and (gone round more than once) stops one hole short of
/// where it began; a line is gone along and back, and stops one short of
/// its start where it would end there.
pub fn border(path: &[Point], most: f64, passes: u32) -> Vec<Point> {
    let passes = passes.clamp(1, MOST_PASSES) as usize;
    let most = most.clamp(LENGTHS.0, LENGTHS.1);
    let mut line: Vec<Point> = Vec::with_capacity(path.len());
    for &at in path {
        if at.x.is_finite() && at.y.is_finite() && line.last().is_none_or(|last| last.distance(at) > 1e-6) {
            line.push(at);
        }
    }
    if line.len() < 2 || !most.is_finite() {
        return Vec::new();
    }
    let round = line.len() > 3 && line[0].distance(line[line.len() - 1]) < CLOSES;
    if !round {
        let there: Vec<Point> = holes(&line, most).into_iter().map(|(at, _)| at).collect();
        let mut all = there.clone();
        for pass in 1..passes {
            if pass % 2 == 1 {
                all.extend(there.iter().rev().skip(1));
            } else {
                all.extend(there.iter().skip(1));
            }
        }
        // (Back where it began, it stops a hole short of it.)
        if passes.is_multiple_of(2) && all.len() > 2 {
            all.pop();
        }
        return all;
    }
    // A shape's outline: from its sharpest corner, if it has one, so the
    // place the reading of it begins and ends is a hole anyway.
    line.pop();
    let sharpest = (0..line.len()).fold(0, |best, i| {
        if turning(&line, i) > turning(&line, best) {
            i
        } else {
            best
        }
    });
    if turning(&line, sharpest) > CORNER {
        line.rotate_left(sharpest);
    }
    line.push(line[0]);
    let mut ring = holes(&line, most);
    ring.pop();
    if ring.len() < 3 {
        return Vec::new();
    }
    // It's begun in the hole furthest from a corner (and from where the
    // reading began): in the middle of a straight or a curve.
    let count = ring.len();
    let marks: Vec<usize> = (0..count).filter(|&i| i == 0 || ring[i].1).collect();
    let far = |i: usize| {
        marks
            .iter()
            .map(|&m| (i + count - m).min(m + count - i) % count)
            .map(|d| d.min(count - d))
            .min()
            .unwrap_or(0)
    };
    let start = (0..count).fold(0, |best, i| if far(i) > far(best) { i } else { best });
    let once: Vec<Point> = (0..count).map(|k| ring[(start + k) % count].0).collect();
    let mut all = Vec::with_capacity(count * passes + 1);
    for _ in 0..passes {
        all.extend(once.iter().copied());
    }
    if passes == 1 {
        // (Once round, it's closed.)
        all.push(once[0]);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;

    /// The lengths of the stitches between needle points, mm.
    fn stitches(sewn: &[Point]) -> Vec<f64> {
        sewn.windows(2).map(|w| w[0].distance(w[1])).collect()
    }

    /// A round of `radius` mm, as an outline: back to its first point.
    fn round(radius: f64) -> Vec<Point> {
        let mut ring: Vec<Point> = (0..360)
            .map(|d| f64::from(d).to_radians())
            .map(|t| pt(radius * t.cos(), radius * t.sin()))
            .collect();
        ring.push(ring[0]);
        ring
    }

    #[test]
    fn a_straight_line_is_sewn_in_even_stitches_as_long_as_theyre_let_be() {
        let line = [pt(0.0, 0.0), pt(30.0, 0.0)];
        let once = border(&line, 2.4, 1);
        let lengths = stitches(&once);
        // 30 mm in thirteen stitches of 2.31: none over 2.4, all alike.
        assert_eq!(lengths.len(), 13);
        assert!(lengths.iter().all(|&l| (l - 30.0 / 13.0).abs() < 0.001), "{lengths:?}");
        assert_eq!((once[0], once[13]), (pt(0.0, 0.0), pt(30.0, 0.0)));
        // Shorter, where shorter is asked for.
        assert_eq!(stitches(&border(&line, 1.5, 1)).len(), 20);
        // Nothing, of no line.
        assert!(border(&[pt(1.0, 1.0)], 2.4, 2).is_empty());
        assert!(border(&[pt(1.0, 1.0), pt(1.0, 1.0)], 2.4, 2).is_empty());
    }

    #[test]
    fn a_line_gone_over_twice_goes_back_through_its_holes_and_stops_one_short() {
        let line = [pt(0.0, 0.0), pt(30.0, 0.0)];
        let once = border(&line, 2.4, 1);
        let twice = border(&line, 2.4, 2);
        // There and back, but for the last stitch: 14 holes, then 12 of
        // them again.
        assert_eq!(twice.len(), 2 * once.len() - 2);
        assert!(
            twice.iter().all(|q| once.iter().any(|h| h.distance(*q) < 1e-9)),
            "a hole of its own on the way back"
        );
        assert!(twice[twice.len() - 1].distance(once[1]) < 1e-9);
        assert!(twice[twice.len() - 1].distance(twice[0]) > 1.0);
        // Three times, it ends at its far end.
        let thrice = border(&line, 2.4, 3);
        assert_eq!(thrice.len(), 3 * once.len() - 2);
        assert!(thrice[thrice.len() - 1].distance(pt(30.0, 0.0)) < 1e-9);
    }

    #[test]
    fn stitches_shorten_round_a_curve_and_more_round_a_tighter_one() {
        // Round a wide curve, as long as on the straight; about 2 mm at a
        // radius of 12, and 1.3 at one of 5; never under a millimetre.
        let median = |radius: f64| {
            let mut lengths = stitches(&border(&round(radius), 2.4, 1));
            lengths.sort_by(f64::total_cmp);
            lengths[lengths.len() / 2]
        };
        assert!((2.25..=2.41).contains(&median(40.0)), "{}", median(40.0));
        assert!((1.8..=2.1).contains(&median(12.0)), "{}", median(12.0));
        assert!((1.15..=1.45).contains(&median(5.0)), "{}", median(5.0));
        assert!((0.95..=1.1).contains(&median(1.5)), "{}", median(1.5));
        let all = stitches(&border(&round(5.0), 2.4, 2));
        assert!(all.iter().all(|&l| (0.9..=2.45).contains(&l)), "{all:?}");
    }

    #[test]
    fn a_shape_is_gone_round_twice_through_the_same_holes_with_one_in_each_corner() {
        // A box, 30 by 20 mm.
        let corners = [pt(-15.0, -10.0), pt(15.0, -10.0), pt(15.0, 10.0), pt(-15.0, 10.0)];
        let mut outline = corners.to_vec();
        outline.push(corners[0]);
        let once = border(&outline, 2.4, 1);
        let twice = border(&outline, 2.4, 2);
        // Once round, it's closed: it ends where it began.
        assert!(once[0].distance(once[once.len() - 1]) < 1e-9);
        let holes = once.len() - 1;
        // 100 mm of outline: 13 stitches a long side, 9 a short one.
        assert_eq!(holes, 2 * (13 + 9));
        // A hole in each corner (to the twentieth of a mm it's read at).
        for corner in corners {
            assert!(
                once.iter().any(|q| q.distance(corner) < 0.06),
                "no hole in the corner at {corner:?}"
            );
        }
        assert!(stitches(&once).iter().all(|&l| (2.2..=2.41).contains(&l)));
        // Twice round: every hole twice, and no more. It doesn't end in
        // the hole it began in, but one short of it.
        assert_eq!(twice.len(), 2 * holes);
        for q in &twice {
            assert_eq!(twice.iter().filter(|h| h.distance(*q) < 1e-9).count(), 2);
        }
        assert!(twice[twice.len() - 1].distance(twice[0]) > 2.0);
        // It begins in the middle of a side, not in a corner.
        let from_corner = |q: Point| corners.iter().map(|c| q.distance(*c)).fold(f64::MAX, f64::min);
        assert!(
            from_corner(twice[0]) > 8.0,
            "it begins {} from a corner",
            from_corner(twice[0])
        );
    }
}
