//! The motif fill: a small figure repeated along rows of running
//! stitch, over an area. An open, decorative cover.

use super::running;
use crate::geom::{Area, Point, Transform, pt};
use crate::model::Motif;

/// The most figures an area is given.
const MAX_FIGURES: f64 = 200_000.0;
/// A figure is sewn in stitches no longer than this share of its width,
/// so its curves stay curves, though never shorter than [`SHORTEST`].
const FINEST: f64 = 0.2;
const SHORTEST: f64 = 0.8;

/// How an area is covered in motifs. Millimetres and radians.
#[derive(Clone, Debug, PartialEq)]
pub struct MotifParams {
    pub motif: Motif,
    /// The direction of the rows: 0 is level, positive turns clockwise
    /// on screen.
    pub angle: f64,
    /// The width of one figure along its row (and its height at most).
    pub size: f64,
    /// Between rows, middle to middle.
    pub spacing: f64,
    /// The longest stitch.
    pub length: f64,
}

/// One figure, in a square one unit wide: it starts at the left edge and
/// ends at the right at the same height, and keeps within half a unit
/// above and below the row's line (y = 0).
pub fn figure(motif: Motif) -> Vec<Point> {
    use std::f64::consts::{PI, TAU};
    let steps = |n: usize, at: &dyn Fn(f64) -> Point| (0..=n).map(|k| at(k as f64 / n as f64)).collect();
    match motif {
        Motif::Wave => steps(16, &|t| pt(t, -0.4 * (TAU * t).sin())),
        Motif::Chevron => vec![pt(0.0, 0.0), pt(0.25, -0.42), pt(0.75, 0.42), pt(1.0, 0.0)],
        Motif::Scallop => steps(12, &|t| pt(0.5 - 0.5 * (PI * t).cos(), 0.25 - 0.7 * (PI * t).sin())),
        Motif::Loop => steps(24, &|t| pt(t + 0.3 * (TAU * t).sin(), 0.42 * (TAU * t).cos())),
        Motif::Steps => vec![
            pt(0.0, 0.0),
            pt(0.0, -0.4),
            pt(0.5, -0.4),
            pt(0.5, 0.4),
            pt(1.0, 0.4),
            pt(1.0, 0.0),
        ],
    }
}

/// The motifs' needle points: a length of thread for every stretch of a
/// row that's inside the area, sewn from either end. Only whole figures
/// are sewn, and the figures of one row stand over those of the next.
pub fn motif(area: &Area, p: &MotifParams) -> Vec<Vec<Point>> {
    if p.size <= 0.0 || p.spacing <= 0.0 || p.length <= 0.0 {
        return Vec::new();
    }
    let turn = Transform::rotate(-p.angle);
    let back = Transform::rotate(p.angle);
    let level = area.transformed(turn);
    let bounds = level.bounds();
    if bounds.is_empty() || bounds.width() / p.size * (bounds.height() / p.spacing) > MAX_FIGURES {
        return Vec::new();
    }
    let unit = figure(p.motif);
    let length = p.length.min((p.size * FINEST).max(SHORTEST));
    // As many rows and columns of whole figures as fit, centered on the
    // area.
    let (above, below) = unit
        .iter()
        .fold((0.0f64, 0.0f64), |(lo, hi), q| (lo.min(q.y), hi.max(q.y)));
    let tall = (below - above) * p.size;
    if bounds.height() < tall || bounds.width() < p.size {
        return Vec::new();
    }
    let rows = ((bounds.height() - tall) / p.spacing + 1e-9).floor() as usize + 1;
    let cols = (bounds.width() / p.size + 1e-9).floor() as usize;
    let first = bounds.center().y - (rows - 1) as f64 * p.spacing / 2.0 - (above + below) / 2.0 * p.size;
    let left = bounds.center().x - cols as f64 * p.size / 2.0;
    let mut pieces: Vec<Vec<Point>> = Vec::new();
    for row in 0..rows {
        let y = first + row as f64 * p.spacing;
        let mut line: Vec<Point> = Vec::new();
        for col in 0..=cols {
            let placed: Vec<Point> = unit
                .iter()
                .map(|q| pt(left + (col as f64 + q.x) * p.size, y + q.y * p.size))
                .collect();
            if col < cols && placed.iter().all(|&q| level.contains(q)) {
                line.extend(placed);
            } else if !line.is_empty() {
                line.dedup_by(|b, a| a.distance(*b) < 1e-9);
                let stitched: Vec<Point> = running::run(&line, length).into_iter().map(|q| back.apply(q)).collect();
                pieces.push(stitched);
                line = Vec::new();
            }
        }
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Rect;

    const ALL: [Motif; 5] = [Motif::Wave, Motif::Chevron, Motif::Scallop, Motif::Loop, Motif::Steps];

    #[test]
    fn every_figure_fits_its_square_and_ends_level_with_its_start() {
        for motif in ALL {
            let f = figure(motif);
            let (first, last) = (f[0], f[f.len() - 1]);
            assert!(first.x.abs() < 1e-9 && (last.x - 1.0).abs() < 1e-9, "{motif:?}");
            assert!((first.y - last.y).abs() < 1e-9, "{motif:?}");
            assert!(
                f.iter().all(|q| q.y.abs() <= 0.5 && q.x >= -1e-9 && q.x <= 1.0 + 1e-9),
                "{motif:?}"
            );
        }
    }

    #[test]
    fn rows_of_whole_figures_inside_the_area() {
        let area = Area::rect(Rect::new(pt(0.0, 0.0), pt(41.0, 21.0)));
        for motif in ALL {
            let p = MotifParams {
                motif,
                angle: 0.0,
                size: 4.0,
                spacing: 5.0,
                length: 2.0,
            };
            let rows = super::motif(&area, &p);
            // Five rows fit 21 mm at 5 mm apart (the first and last a
            // figure's half height from the edge), each of ten figures.
            assert!(rows.len() == 4 || rows.len() == 5, "{motif:?}: {}", rows.len());
            for row in &rows {
                assert!(row.iter().all(|&q| area.contains(q)), "{motif:?}");
                assert!(row.windows(2).all(|w| w[0].distance(w[1]) <= 2.0 + 1e-9));
                let wide = row[row.len() - 1].x - row[0].x;
                assert!((wide - 40.0).abs() < 1e-6, "{motif:?}: {wide}");
            }
        }
    }

    #[test]
    fn rows_turn_with_the_angle_and_stop_at_a_hole() {
        let holed = Area::rect(Rect::new(pt(0.0, 0.0), pt(40.0, 40.0)))
            .difference(&Area::rect(Rect::new(pt(15.0, 0.5), pt(25.0, 39.5))));
        let p = MotifParams {
            motif: Motif::Chevron,
            angle: 0.0,
            size: 3.0,
            spacing: 4.0,
            length: 2.0,
        };
        let level = motif(&holed, &p);
        // Each row in two, one either side of the hole.
        assert_eq!(level.len() % 2, 0);
        assert!(level.iter().flatten().all(|&q| holed.contains(q)));
        // Turned a quarter, the rows run down the page.
        let upright = motif(
            &Area::rect(Rect::new(pt(0.0, 0.0), pt(10.0, 40.0))),
            &MotifParams {
                angle: std::f64::consts::FRAC_PI_2,
                ..p
            },
        );
        assert!(!upright.is_empty());
        for row in &upright {
            let (tall, wide) = (
                (row[row.len() - 1].y - row[0].y).abs(),
                (row[row.len() - 1].x - row[0].x).abs(),
            );
            assert!(tall > 30.0 && wide < 1e-6, "{tall} {wide}");
        }
    }
}
