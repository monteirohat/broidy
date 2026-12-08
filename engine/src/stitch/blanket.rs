//! The blanket stitch (an E stitch): a line with a prong off it at every
//! step, as round the edge of a patch.

use crate::geom::Point;
use crate::geom::polyline::{self, Measured};

/// A corner sharper than this (radians of turn) gets a prong of its own.
const CORNER_TURN: f64 = 0.6;

/// Needle points along `line` with a prong `width` long every `spacing`.
/// The prongs go to the right of the line's direction (on screen), or to
/// the left when `left`. A closed line is given with its first point
/// repeated at the end.
pub fn blanket(line: &[Point], spacing: f64, width: f64, left: bool) -> Vec<Point> {
    let mut pts = line.to_vec();
    pts.dedup_by(|b, a| a.distance(*b) < 1e-9);
    if pts.len() < 2 || spacing <= 0.0 {
        return pts;
    }
    let closed = polyline::is_closed(&pts, 1e-9);
    let side = if left { -1.0 } else { 1.0 };
    let m = Measured::new(&pts);
    // Prongs are spread evenly between corners, with one on each corner.
    let mut cuts = vec![0.0];
    for i in polyline::corners(&pts, CORNER_TURN) {
        let at = m.along(i);
        if at - cuts[cuts.len() - 1] >= spacing / 2.0 && m.length() - at >= spacing / 2.0 {
            cuts.push(at);
        }
    }
    cuts.push(m.length());
    let mut out = Vec::new();
    let mut prong = |at: f64, normal: Point| {
        let q = m.at(at);
        out.push(q);
        out.push(q + normal * (width * side));
        out.push(q);
    };
    for (c, w) in cuts.windows(2).enumerate() {
        let (from, to) = (w[0], w[1]);
        let steps = ((to - from) / spacing).round().max(1.0) as usize;
        for k in 0..steps {
            let at = from + (to - from) * k as f64 / steps as f64;
            // On a corner the prong splits the angle; elsewhere it's
            // square to the line.
            let normal = if k == 0 && (c > 0 || closed) {
                let before = if c > 0 {
                    m.tangent(at - 1e-6)
                } else {
                    m.tangent(m.length() - 1e-6)
                };
                let n = (before.perp() + m.tangent(at + 1e-6).perp()).normalized();
                if n == Point::ZERO { before.perp() } else { n }
            } else {
                m.tangent(at + 1e-6).perp()
            };
            prong(at, normal);
        }
    }
    if closed {
        // Back to the first prong's foot.
        out.push(pts[0]);
    } else {
        let end = m.length();
        prong(end, m.tangent(end - 1e-6).perp());
    }
    out.dedup_by(|b, a| a.distance(*b) < 1e-9);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;

    #[test]
    fn a_prong_at_every_step() {
        let s = blanket(&[pt(0.0, 0.0), pt(10.0, 0.0)], 2.5, 2.0, false);
        // Five feet (0, 2.5, 5, 7.5, 10), each with a prong down (to the right of travel).
        let tips: Vec<Point> = s.iter().copied().filter(|p| p.y > 1.0).collect();
        assert_eq!(tips.len(), 5);
        assert!(tips.iter().all(|p| (p.y - 2.0).abs() < 1e-9));
        assert_eq!(s.first(), Some(&pt(0.0, 0.0)));
        assert_eq!(s.last(), Some(&pt(10.0, 0.0)));
        let up = blanket(&[pt(0.0, 0.0), pt(10.0, 0.0)], 2.5, 2.0, true);
        assert!(up.iter().all(|p| p.y <= 1e-9));
    }

    #[test]
    fn a_closed_line_has_a_prong_on_each_corner_and_ends_where_it_began() {
        let square = [pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0), pt(0.0, 10.0), pt(0.0, 0.0)];
        let s = blanket(&square, 2.5, 2.0, false);
        assert_eq!(s.first(), s.last());
        // Clockwise on screen: the right of travel is inside.
        let tips: Vec<Point> = s
            .iter()
            .copied()
            .filter(|p| p.x > 0.5 && p.x < 9.5 && p.y > 0.5 && p.y < 9.5)
            .collect();
        assert_eq!(tips.len(), 16);
        // The corner's prong points along the diagonal.
        assert!(tips.iter().any(|p| (p.x - p.y).abs() < 1e-9 && p.x < 2.0));
    }
}
