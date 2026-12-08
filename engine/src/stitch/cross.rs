//! Cross stitch: a grid of X's over an area.

use crate::geom::{Area, Point, pt};

/// The most cells an area is cut into.
const MAX_CELLS: f64 = 1_000_000.0;

/// The crosses, in as few lengths of thread as the area allows: each a
/// list of needle points. A cell is sewn when its middle is inside the
/// area.
///
/// Each row of cells is sewn in two passes of diagonal stitches, out and
/// back, so every stitch on the cloth is a leg of a cross.
pub fn cross(area: &Area, cell: f64) -> Vec<Vec<Point>> {
    let bounds = area.bounds();
    if bounds.is_empty() || cell <= 0.0 {
        return Vec::new();
    }
    let cols = (bounds.width() / cell).ceil() as usize;
    let rows = (bounds.height() / cell).ceil() as usize;
    if cols as f64 * rows as f64 > MAX_CELLS {
        return Vec::new();
    }
    let corner = |col: usize, row: usize| pt(bounds.min.x + col as f64 * cell, bounds.min.y + row as f64 * cell);
    let mut pieces: Vec<Vec<Point>> = Vec::new();
    for row in 0..rows {
        // The stretches of this row that are inside, as (first cell, one past the last).
        let mut runs: Vec<(usize, usize)> = Vec::new();
        let mut start = None;
        for col in 0..=cols {
            let inside = col < cols && area.contains(corner(col, row) + pt(cell / 2.0, cell / 2.0));
            match (inside, start) {
                (true, None) => start = Some(col),
                (false, Some(s)) => {
                    runs.push((s, col));
                    start = None;
                }
                _ => {}
            }
        }
        for (from, to) in runs {
            let n = to - from;
            // Out along the row, zigzagging between its top and bottom
            // edges: one leg of each cross. Then back the same way a
            // cell out of step: the other legs. It starts at the row's
            // top and ends at its bottom, where the next row starts.
            let lattice = |i: usize, bottom: bool| corner(from + i, if bottom { row + 1 } else { row });
            let mut stitches: Vec<Point> = (0..=n).map(|i| lattice(i, i % 2 == 1)).collect();
            stitches.extend((0..=n).rev().map(|i| lattice(i, i % 2 == 0)));
            // Joined to the row before where it's a cell or so away;
            // further than that is a new length of thread.
            match pieces.last_mut() {
                Some(last) if last[last.len() - 1].distance(stitches[0]) <= cell * 1.5 => last.extend(stitches),
                _ => pieces.push(stitches),
            }
        }
    }
    for piece in &mut pieces {
        piece.dedup_by(|b, a| a.distance(*b) < 1e-9);
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Rect;

    #[test]
    fn every_cell_gets_both_its_legs() {
        let area = Area::rect(Rect::new(pt(0.0, 0.0), pt(7.5, 5.0)));
        let pieces = cross(&area, 2.5);
        assert_eq!(pieces.len(), 1);
        let s = &pieces[0];
        // The legs: stitches that cross a cell corner to corner.
        let diagonal =
            |a: Point, b: Point| ((a.x - b.x).abs() - 2.5).abs() < 1e-9 && ((a.y - b.y).abs() - 2.5).abs() < 1e-9;
        let mut legs: Vec<(i64, i64, bool)> = s
            .windows(2)
            .filter(|w| diagonal(w[0], w[1]))
            .map(|w| {
                let mid = w[0].midpoint(w[1]);
                let rising = (w[1].x - w[0].x) * (w[1].y - w[0].y) < 0.0;
                ((mid.x / 2.5).floor() as i64, (mid.y / 2.5).floor() as i64, rising)
            })
            .collect();
        legs.sort();
        legs.dedup();
        // Three cells by two, two legs each.
        assert_eq!(legs.len(), 12);
        // Nothing but legs and the short upright that turns a row round.
        assert!(
            s.windows(2)
                .all(|w| diagonal(w[0], w[1]) || w[0].distance(w[1]) <= 2.5 + 1e-9)
        );
    }

    #[test]
    fn cells_outside_are_left_out() {
        let area = Area::from_path(
            &crate::geom::Path::circle(pt(0.0, 0.0), 10.0),
            crate::geom::FillRule::NonZero,
            0.05,
        );
        let pieces = cross(&area, 2.5);
        assert!(!pieces.is_empty());
        for p in pieces.iter().flatten() {
            assert!(p.length() < 10.0 + 2.5);
        }
    }
}
