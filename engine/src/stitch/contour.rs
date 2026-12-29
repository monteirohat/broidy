//! The contour fill: rings of running stitch that follow the outline
//! inward, like the lines of a map.

mod route;

use super::running;
use crate::geom::{Area, Point, polyline};

/// The most rings an area is given: a guard against a spacing of nearly
/// nothing.
const MAX_LEVELS: usize = 2000;

/// An area's rings as they're drawn, before they're cut into stitches:
/// worked out once, and sewn one of the ways below.
pub struct Rings {
    /// Level by level from the outline inward, each ring ending where
    /// it starts and going the same way round.
    levels: Vec<Vec<Vec<Point>>>,
    spacing: f64,
}

impl Rings {
    /// The rings of `area`, `spacing` apart (none, of a spacing of
    /// nothing).
    pub fn of(area: &Area, spacing: f64) -> Rings {
        Rings {
            levels: if spacing > 0.0 {
                drawn(area, spacing)
            } else {
                Vec::new()
            },
            spacing,
        }
    }

    /// Whether the rings are simply one inside the next: no level has
    /// more than one, as a shape with a hole has, or one that narrows
    /// into parts.
    pub fn nested(&self) -> bool {
        self.levels.iter().all(|level| level.len() == 1)
    }

    /// See [`contour`].
    pub fn contour(&self, length: f64) -> Vec<Vec<Vec<Point>>> {
        let mut levels = Vec::new();
        for level in &self.levels {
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

    /// See [`spiral`], and [`spiral_near`] (`near`: where the object is
    /// told to start).
    pub fn spiral(&self, length: f64, near: Option<Point>) -> Vec<Vec<Point>> {
        (turns(self.levels.clone(), self.spacing, near).into_iter())
            .map(|(line, _)| running::run(&line, length))
            .filter(|stitched| stitched.len() >= 4)
            .collect()
    }

    /// The rings sewn so that no thread lies across them, where they
    /// aren't simply one inside the next (since 0.4.1): the lengths of
    /// thread they're sewn in, one for each part of the shape that
    /// rings join, each going along rings and stepping from a ring to
    /// one beside it, and never across one (see [`route`]). `area`:
    /// what the rings are of. `spiral`: a ring with one ring inside it
    /// and no other is sewn as a turn that slides over to that one.
    /// `start`, `end`: where the object is told to start and to end.
    pub fn routed(
        &self,
        area: &Area,
        length: f64,
        spiral: bool,
        start: Option<Point>,
        end: Option<Point>,
    ) -> Vec<Vec<Point>> {
        route::routed(&self.levels, area, self.spacing, length, spiral, start, end)
    }
}

/// The rings, level by level from the outline inward. Each ring is a
/// closed line of needle points (its first repeated at the end); a level
/// has more than one where the area has pinched into separate parts.
pub fn contour(area: &Area, spacing: f64, length: f64) -> Vec<Vec<Vec<Point>>> {
    if spacing <= 0.0 || length <= 0.0 {
        return Vec::new();
    }
    Rings::of(area, spacing).contour(length)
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
    Rings::of(area, spacing).spiral(length, None)
}

/// A [`spiral`] begun at the place on its outline nearest `at`, where
/// the object is told to start (since 0.4.1): its outermost ring is
/// begun there, and it goes inward as ever. (Of an area with more
/// outlines than one, each one's line is begun at its place nearest.)
pub fn spiral_near(area: &Area, spacing: f64, length: f64, at: Point) -> Vec<Vec<Point>> {
    if spacing <= 0.0 || length <= 0.0 {
        return Vec::new();
    }
    Rings::of(area, spacing).spiral(length, Some(at))
}

/// A [`spiral`] for an object told to end at `at` (since 0.4.1), its
/// lines in the order they're sewn and each the way it's sewn: the
/// line of the outline nearest `at` is sewn from the middle out, and
/// ends on its outermost ring at the place nearest `at`; the lines it
/// parts into as the area narrows are sewn before it, each from its
/// own middle out; and the lines of any other outline (a hole's) before
/// those, from the outline in, so that they end beside where the next
/// begins. No thread crosses a ring that's sewn to get to the point.
pub fn spiral_toward(area: &Area, spacing: f64, length: f64, at: Point) -> Vec<Vec<Point>> {
    if spacing <= 0.0 || length <= 0.0 {
        return Vec::new();
    }
    Rings::of(area, spacing).spiral_toward(length, at)
}

/// The rings of [`contour`] for an object told to end at `at` (since
/// 0.4.1), in the order they're sewn: those of the outline nearest `at`
/// from the middle out, each begun, and so ended, at its place nearest
/// where the ring outside it begins, the outermost at its place nearest
/// `at`, so that from one ring to the next the needle steps one spacing
/// and the last stitch is beside the point; where the area has parted
/// as it narrowed, each part's rings from its own middle out before the
/// ring that goes round them; and the rings of any other outline (a
/// hole's) first of all, from the outline in, so that they end beside
/// where the rest begin. No thread crosses a ring that's sewn to get to
/// the point.
pub fn contour_toward(area: &Area, spacing: f64, length: f64, at: Point) -> Vec<Vec<Point>> {
    if spacing <= 0.0 || length <= 0.0 {
        return Vec::new();
    }
    Rings::of(area, spacing).toward(length, at)
}

impl Rings {
    /// See [`spiral_toward`].
    pub fn spiral_toward(&self, length: f64, at: Point) -> Vec<Vec<Point>> {
        let lines = turns(self.levels.clone(), self.spacing, Some(at));
        let left: Vec<Option<usize>> = lines.iter().map(|(_, left)| *left).collect();
        let Some(last) = nearest_root(lines.iter().map(|(line, left)| (&line[..], *left)), at) else {
            return Vec::new();
        };
        (outward_to(&left, last).into_iter())
            .map(|(k, outward)| {
                let mut stitched = running::run(&lines[k].0, length);
                if outward {
                    stitched.reverse();
                }
                stitched
            })
            .filter(|stitched| stitched.len() >= 4)
            .collect()
    }

    /// See [`contour_toward`].
    pub fn toward(&self, length: f64, at: Point) -> Vec<Vec<Point>> {
        toward(self.levels.clone(), length, at)
    }
}

/// [`contour_toward`], of rings as they're drawn (`levels`).
fn toward(mut levels: Vec<Vec<Vec<Point>>>, length: f64, at: Point) -> Vec<Vec<Point>> {
    let Some(outer) = levels.first_mut() else {
        return Vec::new();
    };
    for ring in outer {
        *ring = started_near(ring, at);
    }
    // Each ring's place among them all, and the ring outside it.
    let firsts: Vec<usize> = (levels.iter())
        .scan(0, |count, level| {
            let first = *count;
            *count += level.len();
            Some(first)
        })
        .collect();
    let mut outside: Vec<Option<usize>> = vec![None; levels[0].len()];
    for k in 1..levels.len() {
        for j in 0..levels[k].len() {
            let parent = nearest_ring(&levels[k - 1], levels[k][j][0], NEARER).map(|(_, i)| i);
            if let Some(i) = parent {
                let from = levels[k - 1][i][0];
                levels[k][j] = started_near(&levels[k][j], from);
            }
            outside.push(parent.map(|i| firsts[k - 1] + i));
        }
    }
    let rings: Vec<&Vec<Point>> = levels.iter().flatten().collect();
    let Some(last) = nearest_root(rings.iter().zip(&outside).map(|(ring, left)| (&ring[..], *left)), at) else {
        return Vec::new();
    };
    (outward_to(&outside, last).into_iter())
        .map(|(k, _)| running::run(rings[k], length))
        .filter(|stitched| stitched.len() >= 4)
        .collect()
}

/// Of `rings`, the one nearest `p`, and how far it is: the first of
/// them, unless a later one is nearer by more than `by`.
fn nearest_ring(rings: &[Vec<Point>], p: Point, by: f64) -> Option<(f64, usize)> {
    let mut best: Option<(f64, usize)> = None;
    for (i, ring) in rings.iter().enumerate() {
        let far = polyline::nearest(ring, p).map_or(f64::INFINITY, |n| n.distance);
        if best.is_none_or(|(least, _)| far < least - by) {
            best = Some((far, i));
        }
    }
    best
}

/// How much nearer one line has to be than another to be the nearer of
/// the two, mm, where an object is told to start or to end: two rings
/// as near as each other to a third are told apart the same way on
/// every computer.
const NEARER: f64 = 1e-6;

/// Of lines that each begin at their place nearest `at` (and leave no
/// other: `left` is None), the one that begins nearest it: the first of
/// them, unless a later one is nearer by more than [`NEARER`].
fn nearest_root<'a>(lines: impl Iterator<Item = (&'a [Point], Option<usize>)>, at: Point) -> Option<usize> {
    let mut best: Option<(f64, usize)> = None;
    for (k, (line, left)) in lines.enumerate() {
        let (Some(first), None) = (line.first(), left) else {
            continue;
        };
        let far = first.distance(at);
        if best.is_none_or(|(least, _)| far < least - NEARER) {
            best = Some((far, k));
        }
    }
    best.map(|(_, k)| k)
}

/// The order a family of lines is sewn in to end with `last`, and
/// whether each is sewn outward. `left`: for each line, the one it
/// leaves, which lies outside it (None of one that begins at an
/// outline). `last` and all that leave it, or leave those, are sewn
/// outward, each after what leaves it; the others inward before them,
/// each before what leaves it.
fn outward_to(left: &[Option<usize>], last: usize) -> Vec<(usize, bool)> {
    let mut leaving: Vec<Vec<usize>> = vec![Vec::new(); left.len()];
    for (line, left) in left.iter().enumerate() {
        if let Some(left) = left {
            leaving[*left].push(line);
        }
    }
    let mut order = Vec::with_capacity(left.len());
    for root in (0..left.len()).filter(|line| left[*line].is_none() && *line != last) {
        let mut stack = vec![root];
        while let Some(line) = stack.pop() {
            order.push((line, false));
            stack.extend(leaving[line].iter().rev());
        }
    }
    let mut outward = Vec::new();
    let mut stack = vec![last];
    while let Some(line) = stack.pop() {
        outward.push((line, true));
        stack.extend(leaving[line].iter());
    }
    order.extend(outward.into_iter().rev());
    order
}

/// A spiral's lines before they're cut into stitches (of rings as
/// they're drawn, `levels`), each with the line it leaves: the one that the ring outside its first ring is a
/// turn of (None of a line that begins at an outline). `near`: where
/// the outermost rings are begun, each at its place nearest there, and
/// a line that leaves another at its place nearest where the ring
/// outside it begins; without, every line begins where its first ring
/// is drawn from.
fn turns(mut levels: Vec<Vec<Vec<Point>>>, spacing: f64, near: Option<Point>) -> Vec<(Vec<Point>, Option<usize>)> {
    if let (Some(near), Some(outer)) = (near, levels.first_mut()) {
        for ring in outer {
            *ring = started_near(ring, near);
        }
    }
    // Each ring's place among the rings of its level, and the one ring
    // of the next level that carries it on: the nearest, where that
    // ring is nearest no other of this level.
    let mut next: Vec<Vec<Option<usize>>> = levels.iter().map(|l| vec![None; l.len()]).collect();
    let mut carried: Vec<Vec<bool>> = levels.iter().map(|l| vec![false; l.len()]).collect();
    // (And the ring outside each.)
    let mut outside: Vec<Vec<Option<usize>>> = levels.iter().map(|l| vec![None; l.len()]).collect();
    for k in 1..levels.len() {
        let mut children: Vec<Vec<usize>> = vec![Vec::new(); levels[k - 1].len()];
        for (j, ring) in levels[k].iter().enumerate() {
            let parent = nearest_ring(&levels[k - 1], ring[0], if near.is_some() { NEARER } else { 0.0 });
            // (A ring further than a few spacings from every ring of the
            // level before isn't the next turn of any of them.)
            if let Some((far, i)) = parent
                && far < spacing * 3.0
            {
                children[i].push(j);
                outside[k][j] = Some(i);
            }
        }
        for (i, c) in children.iter().enumerate() {
            if let [j] = c[..] {
                next[k - 1][i] = Some(j);
                carried[k][j] = true;
            }
        }
    }
    // Which line each ring is a turn of, and where it's begun in it.
    let mut line_of: Vec<Vec<usize>> = levels.iter().map(|l| vec![0; l.len()]).collect();
    let mut begun: Vec<Vec<Point>> = levels.iter().map(|l| l.iter().map(|ring| ring[0]).collect()).collect();
    let mut lines = Vec::new();
    for k in 0..levels.len() {
        for i in 0..levels[k].len() {
            if carried[k][i] {
                continue;
            }
            let left = outside[k][i].map(|outer| (line_of[k - 1][outer], begun[k - 1][outer]));
            // From this ring inward for as long as it's carried on.
            let mut ring = match (near, left) {
                (Some(_), Some((_, from))) => started_near(&levels[k][i], from),
                _ => levels[k][i].clone(),
            };
            let mut line = ring.clone();
            let (mut level, mut at) = (k, i);
            (line_of[level][at], begun[level][at]) = (lines.len(), ring[0]);
            while let Some(j) = next[level][at] {
                let inner = started_near(&levels[level + 1][j], ring[0]);
                line.extend(slide(&ring, &inner));
                (level, at, ring) = (level + 1, j, inner);
                (line_of[level][at], begun[level][at]) = (lines.len(), ring[0]);
            }
            if level > k {
                line.extend(ring.iter().skip(1));
            }
            lines.push((line, left.map(|(line, _)| line)));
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

    #[test]
    fn told_to_end_the_rings_are_sewn_from_the_middle_out_and_end_beside_the_point() {
        let area = Area::rect(Rect::new(pt(0.0, 0.0), pt(10.0, 10.0)));
        let at = pt(10.0, 3.0);
        let rings = contour_toward(&area, 1.0, 2.5, at);
        assert_eq!(rings.len(), 4);
        // The innermost first, each begun and ended a ring further out
        // on the way to the point.
        for (k, ring) in rings.iter().enumerate() {
            let inset = 3.5 - k as f64;
            assert_eq!(ring.first(), ring.last());
            let edge = |p: &Point| p.x.min(p.y).min(10.0 - p.x).min(10.0 - p.y);
            assert!(ring.iter().all(|p| (edge(p) - inset).abs() < 0.02), "ring {k}");
            assert!(ring[0].distance(pt(10.0 - inset, 3.0)) < 1.0, "ring {k}: {:?}", ring[0]);
        }
        assert!(rings[3][0].distance(pt(9.5, 3.0)) < 0.02, "{:?}", rings[3][0]);
        let line = spiral_toward(&area, 1.0, 2.5, at);
        assert_eq!(line.len(), 1);
        let last = line[0][line[0].len() - 1];
        assert!(last.distance(pt(9.5, 3.0)) < 0.02, "{last:?}");
        assert!(line[0][0].distance(pt(5.0, 5.0)) < 2.5, "{:?}", line[0][0]);
        // Told to start there, the spiral is begun there and goes in.
        let line = spiral_near(&area, 1.0, 2.5, at);
        assert!(line[0][0].distance(pt(9.5, 3.0)) < 0.02, "{:?}", line[0][0]);
    }

    #[test]
    fn a_family_of_lines_ends_with_the_one_asked_for_and_what_leaves_it_before_it() {
        // 0 and 1 begin at outlines; 2 and 3 leave 0, 4 leaves 2, 5 leaves 1.
        let left = [None, None, Some(0), Some(0), Some(2), Some(1)];
        // To end with 0: 1 and what leaves it inward, then 0's outward,
        // each after what leaves it.
        assert_eq!(
            outward_to(&left, 0),
            [(1, false), (5, false), (4, true), (2, true), (3, true), (0, true)]
        );
        assert_eq!(
            outward_to(&left, 1),
            [(0, false), (2, false), (4, false), (3, false), (5, true), (1, true)]
        );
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
