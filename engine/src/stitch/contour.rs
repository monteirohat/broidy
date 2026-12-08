//! The contour fill: rings of running stitch that follow the outline
//! inward, like the lines of a map.

use super::running;
use crate::geom::{Area, Point, polyline};

/// The most rings an area is given: a guard against a spacing of nearly
/// nothing.
const MAX_LEVELS: usize = 2000;

/// The rings, level by level from the outline inward. Each ring is a
/// closed line of needle points (its first repeated at the end); a level
/// has more than one where the area has pinched into separate parts.
pub fn contour(area: &Area, spacing: f64, length: f64) -> Vec<Vec<Vec<Point>>> {
    let mut levels = Vec::new();
    if spacing <= 0.0 || length <= 0.0 {
        return levels;
    }
    for level in drawn(area, spacing) {
        let rings: Vec<Vec<Point>> = level
            .iter()
            .map(|r| running::run(r, length))
            .filter(|r| r.len() >= 4)
            .collect();
        if rings.is_empty() {
            break;
        }
        levels.push(rings);
    }
    levels
}

/// The rings as lines, before they're cut into stitches: level by level,
/// each ring ending where it starts and going the same way round.
fn drawn(area: &Area, spacing: f64) -> Vec<Vec<Vec<Point>>> {
    let mut levels = Vec::new();
    for k in 0..MAX_LEVELS {
        // The first ring half a spacing in, so the thread's own width
        // brings the stitching to the outline.
        let inner = area.offset(-(k as f64 + 0.5) * spacing);
        let rings: Vec<Vec<Point>> = inner
            .rings()
            // What's left of a part smaller than a stitch isn't sewn.
            .filter(|r| polyline::signed_area(r).abs() > spacing * spacing)
            .map(|r| {
                let mut ring = r.clone();
                if polyline::signed_area(&ring) < 0.0 {
                    ring.reverse();
                }
                polyline::closed(&ring)
            })
            .collect();
        if rings.is_empty() {
            break;
        }
        levels.push(rings);
    }
    levels
}

/// The same cover as [`contour`]'s rings, sewn as one line: a spiral
/// from the outline in to the middle. Where the area pinches into parts
/// as it narrows, or has a hole, there's a line for each.
///
/// A spiral starts with a turn round its outermost ring and ends with
/// one round its innermost, so both edges are whole; between them each
/// turn slides from one ring to the next.
pub fn spiral(area: &Area, spacing: f64, length: f64) -> Vec<Vec<Point>> {
    if spacing <= 0.0 || length <= 0.0 {
        return Vec::new();
    }
    let levels = drawn(area, spacing);
    // Each ring's place among the rings of its level, and the one ring
    // of the next level that carries it on: the nearest, where that
    // ring is nearest no other of this level.
    let mut next: Vec<Vec<Option<usize>>> = levels.iter().map(|l| vec![None; l.len()]).collect();
    let mut carried: Vec<Vec<bool>> = levels.iter().map(|l| vec![false; l.len()]).collect();
    for k in 1..levels.len() {
        let mut children: Vec<Vec<usize>> = vec![Vec::new(); levels[k - 1].len()];
        for (j, ring) in levels[k].iter().enumerate() {
            let parent = (0..levels[k - 1].len())
                .map(|i| {
                    (
                        polyline::nearest(&levels[k - 1][i], ring[0]).map_or(f64::INFINITY, |n| n.distance),
                        i,
                    )
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            // (A ring further than a few spacings from every ring of the
            // level before isn't the next turn of any of them.)
            if let Some((far, i)) = parent
                && far < spacing * 3.0
            {
                children[i].push(j);
            }
        }
        for (i, c) in children.iter().enumerate() {
            if let [j] = c[..] {
                next[k - 1][i] = Some(j);
                carried[k][j] = true;
            }
        }
    }
    let mut lines = Vec::new();
    for k in 0..levels.len() {
        for i in 0..levels[k].len() {
            if carried[k][i] {
                continue;
            }
            // From this ring inward for as long as it's carried on.
            let mut line = levels[k][i].clone();
            let (mut level, mut at) = (k, i);
            let mut ring = levels[k][i].clone();
            while let Some(j) = next[level][at] {
                let inner = started_near(&levels[level + 1][j], ring[0]);
                line.extend(slide(&ring, &inner));
                (level, at, ring) = (level + 1, j, inner);
            }
            if level > k {
                line.extend(ring.iter().skip(1));
            }
            let stitched = running::run(&line, length);
            if stitched.len() >= 4 {
                lines.push(stitched);
            }
        }
    }
    lines
}

/// A ring begun at the place on it nearest `p`.
fn started_near(ring: &[Point], p: Point) -> Vec<Point> {
    let Some(near) = polyline::nearest(ring, p) else {
        return ring.to_vec();
    };
    let open = &ring[..ring.len() - 1];
    let mut out = vec![near.point];
    out.extend(polyline::rotate_ring(open, near.segment + 1));
    out.push(near.point);
    out.dedup_by(|b, a| a.distance(*b) < 1e-9);
    out
}

/// Once round `outer`, moving over to `inner` as it goes: at `outer`'s
/// start it's on `outer`, at its end on `inner`.
fn slide(outer: &[Point], inner: &[Point]) -> Vec<Point> {
    let fine = polyline::resample(outer, 0.5);
    let whole = (fine.len() - 1).max(1) as f64;
    fine.iter()
        .enumerate()
        .skip(1)
        .map(|(n, &p)| {
            let across = polyline::nearest(inner, p).map_or(p, |near| near.point);
            p.lerp(across, n as f64 / whole)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Rect, pt};

    #[test]
    fn rings_step_inward_until_nothing_is_left() {
        let area = Area::rect(Rect::new(pt(0.0, 0.0), pt(10.0, 10.0)));
        let levels = contour(&area, 1.0, 2.5);
        // Half a millimetre in, then every millimetre: 0.5, 1.5, 2.5, 3.5 (the next would be a speck).
        assert_eq!(levels.len(), 4);
        for (k, level) in levels.iter().enumerate() {
            assert_eq!(level.len(), 1);
            let ring = &level[0];
            assert_eq!(ring.first(), ring.last());
            let inset = k as f64 + 0.5;
            for p in ring {
                let edge = p.x.min(p.y).min(10.0 - p.x).min(10.0 - p.y);
                assert!((edge - inset).abs() < 0.02, "level {k}: {p:?}");
            }
        }
    }

    #[test]
    fn a_spiral_is_the_rings_as_one_line() {
        let area = Area::rect(Rect::new(pt(0.0, 0.0), pt(20.0, 20.0)));
        let lines = spiral(&area, 1.0, 2.5);
        assert_eq!(lines.len(), 1);
        let line = &lines[0];
        // Starts on the outermost ring, ends near the middle, and never
        // jumps: no stitch over the length.
        let edge = |p: &Point| p.x.min(p.y).min(20.0 - p.x).min(20.0 - p.y);
        assert!((edge(&line[0]) - 0.5).abs() < 0.02);
        assert!(edge(&line[line.len() - 1]) > 8.0);
        assert!(line.windows(2).all(|w| w[0].distance(w[1]) <= 2.5 + 1e-9));
        // It only ever goes inward (but for the cut corners of a turn).
        let mut deepest: f64 = 0.0;
        for p in line {
            assert!(edge(p) > deepest - 0.75, "{p:?} after {deepest}");
            deepest = deepest.max(edge(p));
        }
        // About as much thread as the rings take.
        let rings: f64 = contour(&area, 1.0, 2.5)
            .iter()
            .flatten()
            .map(|r| polyline::length(r))
            .sum();
        let long = polyline::length(line);
        assert!((long / rings - 1.0).abs() < 0.15, "{long} {rings}");
    }

    #[test]
    fn a_spiral_parts_where_the_area_does() {
        let lines = spiral(&waisted(), 1.0, 2.5);
        // Round the whole of it until the neck closes, then one for each half.
        assert_eq!(lines.len(), 3);
        assert!(lines.iter().flatten().all(|p| waisted().contains(*p)));
    }

    #[test]
    fn a_waist_parts_the_rings() {
        let levels = contour(&waisted(), 1.0, 2.5);
        assert_eq!(levels[0].len(), 1);
        assert_eq!(levels[2].len(), 2);
    }

    /// Two squares joined by a thin neck: the neck closes up first.
    fn waisted() -> Area {
        Area::from_rings(
            &[vec![
                pt(0.0, 0.0),
                pt(10.0, 0.0),
                pt(10.0, 4.0),
                pt(12.0, 4.0),
                pt(12.0, 0.0),
                pt(22.0, 0.0),
                pt(22.0, 10.0),
                pt(12.0, 10.0),
                pt(12.0, 6.0),
                pt(10.0, 6.0),
                pt(10.0, 10.0),
                pt(0.0, 10.0),
            ]],
            crate::geom::FillRule::NonZero,
        )
    }
}
