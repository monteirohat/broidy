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
    for k in 0..MAX_LEVELS {
        // The first ring half a spacing in, so the thread's own width
        // brings the stitching to the outline.
        let inner = area.offset(-(k as f64 + 0.5) * spacing);
        let rings: Vec<Vec<Point>> = inner
            .rings()
            // What's left of a part smaller than a stitch isn't sewn.
            .filter(|r| polyline::signed_area(r).abs() > spacing * spacing)
            .map(|r| running::run(&polyline::closed(r), length))
            .filter(|r| r.len() >= 4)
            .collect();
        if rings.is_empty() {
            break;
        }
        levels.push(rings);
    }
    levels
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
    fn a_waist_parts_the_rings() {
        // Two squares joined by a thin neck: the neck closes up first.
        let area = Area::from_rings(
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
        );
        let levels = contour(&area, 1.0, 2.5);
        assert_eq!(levels[0].len(), 1);
        assert_eq!(levels[2].len(), 2);
    }
}
