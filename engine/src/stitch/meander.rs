//! The meander: one wandering line through an area that never crosses
//! itself, as quilting is sewn. Light and soft: it holds layers together
//! without covering them.
//!
//! How it's made: the area is laid with squares two passes of the line
//! wide, and the squares inside it are joined into a tree, at random.
//! The line goes round the tree, down one side of every branch and back
//! up the other: so it passes everywhere once, keeps its distance from
//! itself, and comes back to where it began. Its corners are then
//! rounded off.

use super::running;
use crate::geom::{Area, Point, pt};

/// The most squares an area is laid with.
const MAX_SQUARES: f64 = 250_000.0;
/// How far the line's turning points are moved off the grid, as a share
/// of the distance between passes: enough that no grid shows.
const WANDER: f64 = 0.22;

const UP: u8 = 1;
const RIGHT: u8 = 2;
const DOWN: u8 = 4;
const LEFT: u8 = 8;

/// The line's needle points: a closed line (its first point repeated at
/// the end) for each part of the area that's on its own. `spacing` is
/// how far the line keeps from itself.
pub fn meander(area: &Area, spacing: f64, length: f64) -> Vec<Vec<Point>> {
    let bounds = area.bounds();
    if bounds.is_empty() || spacing <= 0.0 || length <= 0.0 {
        return Vec::new();
    }
    // Squares two passes wide, stretched a little so a whole number of
    // them fits the area each way: the line then comes as near one edge
    // as the other.
    let cols = (bounds.width() / (spacing * 2.0)).round().max(1.0) as usize;
    let rows = (bounds.height() / (spacing * 2.0)).round().max(1.0) as usize;
    if cols as f64 * rows as f64 > MAX_SQUARES {
        return Vec::new();
    }
    let (wide, high) = (bounds.width() / cols as f64, bounds.height() / rows as f64);
    let middle = |c: usize, r: usize| bounds.min + pt((c as f64 + 0.5) * wide, (r as f64 + 0.5) * high);
    // A square's four turning points: top left, top right, bottom right,
    // bottom left.
    let (x, y) = (wide / 4.0, high / 4.0);
    let corners = [pt(-x, -y), pt(x, -y), pt(x, y), pt(-x, y)];
    // A square is in when all four are well inside the outline.
    let inner = area.offset(-spacing * 0.25);
    let at = |c: usize, r: usize| r * cols + c;
    let mut inside = vec![false; cols * rows];
    for r in 0..rows {
        for c in 0..cols {
            inside[at(c, r)] = corners.iter().all(|&q| inner.contains(middle(c, r) + q));
        }
    }
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut joined = vec![0u8; cols * rows];
    let mut taken = vec![false; cols * rows];
    let mut lines = Vec::new();
    for first in 0..cols * rows {
        if !inside[first] || taken[first] {
            continue;
        }
        // The tree of this part of the area: from the squares it has so
        // far, one at random is joined to a neighbour it hasn't.
        taken[first] = true;
        let mut edge = vec![first];
        while !edge.is_empty() {
            let pick = random.below(edge.len());
            let from = edge[pick];
            let (c, r) = (from % cols, from / cols);
            let mut ways: Vec<(usize, u8, u8)> = Vec::with_capacity(4);
            if r > 0 {
                ways.push((at(c, r - 1), UP, DOWN));
            }
            if c + 1 < cols {
                ways.push((at(c + 1, r), RIGHT, LEFT));
            }
            if r + 1 < rows {
                ways.push((at(c, r + 1), DOWN, UP));
            }
            if c > 0 {
                ways.push((at(c - 1, r), LEFT, RIGHT));
            }
            ways.retain(|&(to, ..)| inside[to] && !taken[to]);
            if ways.is_empty() {
                edge.swap_remove(pick);
                continue;
            }
            let (to, out, back) = ways[random.below(ways.len())];
            joined[from] |= out;
            joined[to] |= back;
            taken[to] = true;
            edge.push(to);
        }
        // Round the tree: within a square from one turning point to the
        // next, clockwise, except where a branch leaves: then out along
        // the branch's near side.
        let mut line: Vec<Point> = Vec::new();
        let (mut square, mut corner) = (first, 0usize);
        loop {
            let (c, r) = (square % cols, square / cols);
            let wander = pt(random.spread(), random.spread()) * (spacing * WANDER);
            line.push(middle(c, r) + corners[corner] + wander);
            let (branch, to, enters) = match corner {
                0 => (UP, square.wrapping_sub(cols), 3),
                1 => (RIGHT, square + 1, 0),
                2 => (DOWN, square + cols, 1),
                _ => (LEFT, square.wrapping_sub(1), 2),
            };
            if joined[square] & branch != 0 {
                (square, corner) = (to, enters);
            } else {
                corner = (corner + 1) % 4;
            }
            if (square, corner) == (first, 0) || line.len() > cols * rows * 4 {
                break;
            }
        }
        let round = rounded(&rounded(&line));
        let mut closed = round;
        closed.push(closed[0]);
        let stitched = running::run(&closed, length);
        if stitched.len() >= 4 {
            lines.push(stitched);
        }
    }
    lines
}

/// A closed line with every corner cut off (its points a quarter and
/// three quarters of the way along each side).
fn rounded(ring: &[Point]) -> Vec<Point> {
    let n = ring.len();
    let mut out = Vec::with_capacity(n * 2);
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        out.push(a.lerp(b, 0.25));
        out.push(a.lerp(b, 0.75));
    }
    out
}

/// Numbers that look random and are the same every time: a design sews
/// the same today as tomorrow.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 33) as usize) % n.max(1)
    }

    /// From −1 to 1.
    fn spread(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{FillRule, Rect, polyline, segment_intersection};

    fn crossings(line: &[Point]) -> usize {
        let mut n = 0;
        for i in 0..line.len() - 1 {
            for j in i + 2..line.len() - 1 {
                // (The last stitch ends where the first begins.)
                if i == 0 && j == line.len() - 2 {
                    continue;
                }
                if segment_intersection(line[i], line[i + 1], line[j], line[j + 1]).is_some() {
                    n += 1;
                }
            }
        }
        n
    }

    #[test]
    fn one_line_that_goes_everywhere_and_never_crosses_itself() {
        let area = Area::rect(Rect::new(pt(0.0, 0.0), pt(40.0, 30.0)));
        let lines = meander(&area, 3.0, 2.0);
        assert_eq!(lines.len(), 1);
        let line = &lines[0];
        assert_eq!(line.first(), line.last());
        assert!(line.iter().all(|&p| area.contains(p)));
        assert!(line.windows(2).all(|w| w[0].distance(w[1]) <= 2.0 + 1e-9));
        assert_eq!(crossings(line), 0);
        // Everywhere: nowhere inside is far from it.
        for x in 0..=10 {
            for y in 0..=10 {
                let p = pt(3.0 + x as f64 * 3.4, 3.0 + y as f64 * 2.4);
                let far = polyline::nearest(line, p).unwrap().distance;
                assert!(far < 3.0, "{p:?} is {far} from the line");
            }
        }
        // And it's as long as a line that keeps 3 mm from itself has to be.
        let long = polyline::length(line);
        assert!(
            long > 40.0 * 30.0 / 3.0 * 0.7 && long < 40.0 * 30.0 / 3.0 * 1.3,
            "{long}"
        );
        // The same every time.
        assert_eq!(meander(&area, 3.0, 2.0), lines);
    }

    #[test]
    fn each_part_of_the_area_has_its_own_line_and_a_hole_is_gone_round() {
        let two = Area::rect(Rect::new(pt(0.0, 0.0), pt(20.0, 20.0)))
            .union(&Area::rect(Rect::new(pt(40.0, 0.0), pt(60.0, 20.0))));
        assert_eq!(meander(&two, 2.5, 2.0).len(), 2);
        let holed = Area::rect(Rect::new(pt(0.0, 0.0), pt(40.0, 40.0)))
            .difference(&Area::rect(Rect::new(pt(14.0, 14.0), pt(26.0, 26.0))));
        let lines = meander(&holed, 2.5, 2.0);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].iter().all(|&p| holed.contains(p)));
        assert_eq!(crossings(&lines[0]), 0);
        // Too small for the line to turn in: nothing.
        let speck = Area::from_rings(
            &[vec![pt(0.0, 0.0), pt(2.0, 0.0), pt(2.0, 2.0), pt(0.0, 2.0)]],
            FillRule::NonZero,
        );
        assert!(meander(&speck, 3.0, 2.0).is_empty());
    }
}
