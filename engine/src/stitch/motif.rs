//! The motif fill: a small figure repeated over an area, in running
//! stitch. An open, decorative cover.
//!
//! The figure is one of the engine's own ([`figure`]) or one drawn by
//! hand; its copies are laid out in rows and columns, as bricks, or as
//! hexagons are packed ([`MotifLayout`]).

use super::running;
use crate::geom::{Area, Point, Rect, Transform, distance_to_segment, polyline, pt};
use crate::model::{Motif, MotifLayout};

/// The most figures an area is given.
const MAX_FIGURES: f64 = 200_000.0;
/// Where a figure curves it's sewn in stitches no longer than this share
/// of its width, so its curves stay curves, though never shorter than
/// [`SHORTEST`].
const FINEST: f64 = 0.2;
const SHORTEST: f64 = 0.8;
/// A stretch of a figure that keeps this near the straight line between
/// its ends, mm, is straight: its stitches are as long as they're let be.
const STRAIGHT: f64 = 0.05;
/// A turn of more than this, radians, is a corner: a stretch ends there.
const CORNER: f64 = std::f64::consts::FRAC_PI_4;
/// How much closer rows (or columns) are when the figures are packed as
/// hexagons are: the height of a triangle with sides of one.
const PACKED: f64 = 0.866_025_403_784_438_6;

/// How an area is covered in motifs. Millimetres and radians.
#[derive(Clone, Debug, PartialEq)]
pub struct MotifParams {
    /// The figure: its lines, at the size they're sewn, wherever they
    /// were drawn. A copy is sewn from the first point of its first
    /// line to the last of its last, and on to the next copy's first.
    pub figure: Vec<Vec<Point>>,
    /// How far apart the copies are, across and down.
    pub tile: (f64, f64),
    pub layout: MotifLayout,
    /// The direction of the rows: 0 is level, positive turns clockwise
    /// on screen.
    pub angle: f64,
    /// The longest stitch.
    pub length: f64,
}

impl MotifParams {
    /// One of the engine's own figures, `size` wide, in rows `spacing`
    /// apart, each figure over the one in the row below.
    pub fn of(motif: Motif, size: f64, spacing: f64) -> MotifParams {
        MotifParams {
            figure: vec![figure(motif).into_iter().map(|q| q * size).collect()],
            tile: (size, spacing),
            layout: MotifLayout::Grid,
            angle: 0.0,
            length: 2.5,
        }
    }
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

/// The motifs' needle points: a length of thread for every run of
/// copies next to each other that are inside the area, sewn from either
/// end. Only whole copies are sewn. They're laid out from the middle of
/// the area, and joined along the rows (down the columns, in a layout
/// whose columns are the ones that stay straight).
pub fn motif(area: &Area, p: &MotifParams) -> Vec<Vec<Point>> {
    let lines: Vec<&Vec<Point>> = p.figure.iter().filter(|line| line.len() >= 2).collect();
    let (across, down) = p.tile;
    if lines.is_empty() || across <= 0.0 || down <= 0.0 || p.length <= 0.0 {
        return Vec::new();
    }
    // The figure from its own top left corner, as one line.
    let own = Rect::of(
        &lines
            .iter()
            .flat_map(|line| line.iter().copied())
            .collect::<Vec<Point>>(),
    );
    let unit: Vec<Point> = lines
        .iter()
        .flat_map(|line| line.iter().map(|&q| q - own.min))
        .collect();
    let (wide, tall) = (own.width(), own.height());
    let turn = Transform::rotate(-p.angle);
    let back = Transform::rotate(p.angle);
    let level = area.transformed(turn);
    let bounds = level.bounds();
    if bounds.is_empty() || bounds.width() < wide || bounds.height() < tall {
        return Vec::new();
    }
    // Along a row copies are `step.0` apart, and rows `step.1`; in a
    // layout that goes by columns, the same of columns, the figure and
    // the area turned over (x for y) to lay it out.
    let by_columns = matches!(p.layout, MotifLayout::BrickColumn | MotifLayout::HexColumn);
    let over = |q: Point| if by_columns { pt(q.y, q.x) } else { q };
    let (min, max) = (over(bounds.min), over(bounds.max));
    let (room, size, step) = (max - min, over(pt(wide, tall)), over(pt(across, down)));
    let (shifted, packed) = match p.layout {
        MotifLayout::Grid => (false, 1.0),
        MotifLayout::Brick | MotifLayout::BrickColumn => (true, 1.0),
        MotifLayout::Hex | MotifLayout::HexColumn => (true, PACKED),
    };
    let step = pt(step.x, step.y * packed);
    if room.x / step.x * (room.y / step.y) > MAX_FIGURES {
        return Vec::new();
    }
    // As many rows and columns of whole figures as fit, centered on the
    // area.
    let rows = ((room.y - size.y) / step.y + 1e-9).floor() as i64 + 1;
    let cols = ((room.x - size.x) / step.x + 1e-9).floor() as i64 + 1;
    let first = (min.y + max.y) / 2.0 - ((rows - 1) as f64 * step.y + size.y) / 2.0;
    let left = (min.x + max.x) / 2.0 - ((cols - 1) as f64 * step.x + size.x) / 2.0;
    let length = p.length.min((wide.max(tall) * FINEST).max(SHORTEST));
    let mut pieces: Vec<Vec<Point>> = Vec::new();
    for row in 0..rows {
        // Every other row is half a copy along: one more copy may fit
        // before the first.
        let shift = if shifted && row % 2 == 1 { step.x / 2.0 } else { 0.0 };
        let mut line: Vec<Point> = Vec::new();
        for col in -1..=cols {
            let corner = over(pt(left + col as f64 * step.x + shift, first + row as f64 * step.y));
            let placed: Vec<Point> = unit.iter().map(|&q| corner + q).collect();
            if col < cols && placed.iter().all(|&q| level.contains(q)) {
                line.extend(placed);
            } else if !line.is_empty() {
                line.dedup_by(|b, a| a.distance(*b) < 1e-9);
                let stitched: Vec<Point> = sewn(&line, p.length, length)
                    .into_iter()
                    .map(|q| back.apply(q))
                    .collect();
                pieces.push(stitched);
                line = Vec::new();
            }
        }
    }
    pieces
}

/// A figure's copies as they're laid out over a box, each line of each
/// copy by itself: for where the figure's lines are, not to sew. The
/// copies are `tile` apart, one of them with its middle at `origin`,
/// and all of them turned about it by `angle`, radians. They cover
/// `bounds`, and go some way past. None, of copies past counting.
pub fn laid(
    figure: &[Vec<Point>],
    tile: (f64, f64),
    layout: MotifLayout,
    angle: f64,
    origin: Point,
    bounds: Rect,
) -> Vec<Vec<Point>> {
    let lines: Vec<&Vec<Point>> = figure.iter().filter(|line| line.len() >= 2).collect();
    let usable = |far: f64| far.is_finite() && far > 0.05;
    if lines.is_empty() || !usable(tile.0) || !usable(tile.1) || bounds.is_empty() {
        return Vec::new();
    }
    let all: Vec<Point> = lines.iter().flat_map(|line| line.iter().copied()).collect();
    let own = Rect::of(&all);
    // The box as the copies see it: turned back about the origin.
    let turn = Transform::rotate(-angle);
    let back = Transform::rotate(angle);
    let corners = [
        bounds.min,
        pt(bounds.max.x, bounds.min.y),
        bounds.max,
        pt(bounds.min.x, bounds.max.y),
    ];
    let level = Rect::of(&corners.map(|q| turn.apply(q - origin)));
    let reach = own.width().max(own.height()) + tile.0.max(tile.1);
    let (packed_across, packed_down) = match layout {
        MotifLayout::Hex => (1.0, PACKED),
        MotifLayout::HexColumn => (PACKED, 1.0),
        _ => (1.0, 1.0),
    };
    let step = (tile.0 * packed_across, tile.1 * packed_down);
    let columns = (
        ((level.min.x - reach) / step.0).floor() as i64,
        ((level.max.x + reach) / step.0).ceil() as i64,
    );
    let rows = (
        ((level.min.y - reach) / step.1).floor() as i64,
        ((level.max.y + reach) / step.1).ceil() as i64,
    );
    if (columns.1 - columns.0 + 1) as f64 * (rows.1 - rows.0 + 1) as f64 > MAX_FIGURES {
        return Vec::new();
    }
    let middle = own.center();
    let mut out = Vec::new();
    for row in rows.0..=rows.1 {
        for column in columns.0..=columns.1 {
            let at = layout.offset(tile, column, row) - middle;
            for line in &lines {
                out.push(line.iter().map(|&q| origin + back.apply(q + at)).collect());
            }
        }
    }
    out
}

/// A line the figure's copies follow, and which side of it the
/// figure's top is on.
#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    /// The line. A closed one is given without its first point repeated.
    pub points: Vec<Point>,
    pub closed: bool,
    /// The figure's top is to the left of the way the line goes (as
    /// it's drawn on screen); to its right, when not.
    pub left: bool,
}

/// How finely a figure is cut up before it's bent along a line, mm: a
/// straight piece of it follows a curve that closely.
const BENT_STEP: f64 = 0.5;
/// A stretch of a line shorter than this, mm, has no copy of the
/// figure: the thread goes straight along it.
const SHORTEST_STRETCH: f64 = 1.0;

/// The motifs' needle points along lines, in place of rows over an
/// area: one length of thread for each line, the figure's copies one
/// after another along it and bent to follow it, the middle of the
/// figure's height on the line.
///
/// The copies are `p.tile.0` apart, as near as whole copies come to
/// that: each stretch of a line between two of its corners (and a line
/// with none, whole) has as many as fit it best, at least one, drawn
/// out or in along the line so they fill it from end to end. So no
/// copy is bent round a corner, and round a closed line the last copy
/// meets the first. (`p.tile.1`, the layout and the angle say nothing
/// here.)
pub fn along(edges: &[Edge], p: &MotifParams) -> Vec<Vec<Point>> {
    let lines: Vec<&Vec<Point>> = p.figure.iter().filter(|line| line.len() >= 2).collect();
    let step = p.tile.0;
    if lines.is_empty() || step <= 0.0 || p.length <= 0.0 {
        return Vec::new();
    }
    let own = Rect::of(
        &lines
            .iter()
            .flat_map(|line| line.iter().copied())
            .collect::<Vec<Point>>(),
    );
    let (wide, tall) = (own.width(), own.height());
    // The figure from its own top left corner, as one line, in pieces
    // short enough to bend.
    let mut unit: Vec<Point> = Vec::new();
    for line in &lines {
        for pair in line.windows(2) {
            let (a, b) = (pair[0] - own.min, pair[1] - own.min);
            let parts = (a.distance(b) / BENT_STEP).ceil().max(1.0) as usize;
            unit.extend((0..parts).map(|k| a.lerp(b, k as f64 / parts as f64)));
        }
        unit.push(line[line.len() - 1] - own.min);
    }
    let fine = p.length.min((wide.max(tall) * FINEST).max(SHORTEST));
    let mut pieces = Vec::new();
    for edge in edges {
        let mut line = edge.points.clone();
        line.dedup_by(|b, a| a.distance(*b) < 1e-9);
        if edge.closed && line.len() > 2 && line[0].distance(line[line.len() - 1]) < 1e-9 {
            line.pop();
        }
        if line.len() < 2 || (edge.closed && line.len() < 3) {
            continue;
        }
        // Stretches from corner to corner: a closed line from one of
        // its corners round to it again (from where it starts, with
        // none).
        let stretches: Vec<Vec<Point>> = if edge.closed {
            let n = line.len();
            let turn = |i: usize| {
                let a = (line[i] - line[(i + n - 1) % n]).normalized();
                let b = (line[(i + 1) % n] - line[i]).normalized();
                a.dot(b).clamp(-1.0, 1.0).acos()
            };
            let corners: Vec<usize> = (0..n).filter(|&i| turn(i) > CORNER).collect();
            let from = corners.first().copied().unwrap_or(0);
            let ring: Vec<Point> = (0..=n).map(|k| line[(from + k) % n]).collect();
            let mut cuts = vec![0];
            cuts.extend(corners.iter().skip(1).map(|&corner| corner - from));
            cuts.push(n);
            cuts.windows(2).map(|w| ring[w[0]..=w[1]].to_vec()).collect()
        } else {
            let mut cuts = vec![0];
            cuts.extend(polyline::corners(&line, CORNER));
            cuts.push(line.len() - 1);
            cuts.windows(2).map(|w| line[w[0]..=w[1]].to_vec()).collect()
        };
        let side = if edge.left { 1.0 } else { -1.0 };
        let mut bent: Vec<Point> = Vec::new();
        for stretch in &stretches {
            let long = polyline::length(stretch);
            if long < SHORTEST_STRETCH {
                bent.extend(stretch.iter().copied());
                continue;
            }
            let copies = (long / step).round().max(1.0);
            // (A copy has the room of its tile, and is in the middle
            // of it; the whole drawn out or in to fill the stretch.)
            let drawn = long / (copies * step);
            let lead = (step - wide) / 2.0;
            let rail = Rail::new(stretch);
            for copy in 0..copies as usize {
                for &q in &unit {
                    let far = ((copy as f64 * step + lead + q.x) * drawn).clamp(0.0, long);
                    let (on, up) = rail.at(far);
                    bent.push(on + up * (side * (tall / 2.0 - q.y)));
                }
            }
        }
        if edge.closed
            && let Some(&first) = bent.first()
        {
            bent.push(first);
        }
        bent.dedup_by(|b, a| a.distance(*b) < 1e-9);
        if bent.len() >= 2 {
            pieces.push(sewn(&bent, p.length, fine));
        }
    }
    pieces
}

/// A stretch of a line to bend a figure along: where a point so far
/// along it is, and which way is to the left of it there.
struct Rail<'a> {
    points: &'a [Point],
    /// How far along each point is.
    far: Vec<f64>,
    /// To the left of the line at each point: between the two pieces
    /// that meet there, so it turns evenly round a curve.
    left: Vec<Point>,
}

impl Rail<'_> {
    fn new(points: &[Point]) -> Rail<'_> {
        // (On screen, with y down, to the left of a line going right is
        // up.)
        let left_of = |a: Point, b: Point| {
            let way = (b - a).normalized();
            pt(way.y, -way.x)
        };
        let pieces: Vec<Point> = points.windows(2).map(|w| left_of(w[0], w[1])).collect();
        let mut far = vec![0.0];
        for w in points.windows(2) {
            far.push(far[far.len() - 1] + w[0].distance(w[1]));
        }
        let left = (0..points.len())
            .map(|i| {
                let before = pieces[i.saturating_sub(1)];
                let after = pieces[i.min(pieces.len() - 1)];
                (before + after).normalized()
            })
            .collect();
        Rail { points, far, left }
    }

    fn at(&self, far: f64) -> (Point, Point) {
        let piece = (self.far.partition_point(|&along| along <= far))
            .saturating_sub(1)
            .min(self.points.len() - 2);
        let long = self.far[piece + 1] - self.far[piece];
        let share = if long > 0.0 {
            ((far - self.far[piece]) / long).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let on = self.points[piece].lerp(self.points[piece + 1], share);
        let left = self.left[piece].lerp(self.left[piece + 1], share).normalized();
        (on, left)
    }
}

/// A row's needle points: each stretch of it between corners sewn in
/// stitches no longer than `length` where it's straight, and no longer
/// than `fine` where it curves.
fn sewn(line: &[Point], length: f64, fine: f64) -> Vec<Point> {
    let mut cuts = vec![0];
    cuts.extend(polyline::corners(line, CORNER));
    cuts.push(line.len() - 1);
    let mut out: Vec<Point> = vec![line[0]];
    for w in cuts.windows(2) {
        let stretch = &line[w[0]..=w[1]];
        let (from, to) = (stretch[0], stretch[stretch.len() - 1]);
        let straight = stretch.iter().all(|&q| distance_to_segment(q, from, to).0 <= STRAIGHT);
        let stitches = running::run(stretch, if straight { length } else { fine });
        out.extend(stitches.into_iter().skip(1));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Rect;

    #[test]
    fn a_figure_follows_a_line_in_whole_copies_from_corner_to_corner() {
        // A zigzag 4 wide and 2 tall, starting and ending at the middle
        // of its height.
        let zigzag = MotifParams {
            figure: vec![vec![pt(0.0, 1.0), pt(1.0, 0.0), pt(3.0, 2.0), pt(4.0, 1.0)]],
            tile: (4.0, 2.0),
            layout: MotifLayout::Grid,
            angle: 0.0,
            length: 5.0,
        };
        let square = vec![pt(0.0, 0.0), pt(20.0, 0.0), pt(20.0, 20.0), pt(0.0, 20.0)];
        let round = |left: bool| {
            let edge = Edge {
                points: square.clone(),
                closed: true,
                left,
            };
            along(&[edge], &zigzag)
        };
        let sewn = round(true);
        assert_eq!(sewn.len(), 1);
        let line = &sewn[0];
        // Round the square and back to where it began, through every
        // corner: no copy is bent round one.
        assert!(line[0].distance(line[line.len() - 1]) < 1e-9);
        for corner in &square {
            assert!(line.iter().any(|q| q.distance(*corner) < 1e-9), "{corner:?}");
        }
        // Five copies a side: the first peak a millimetre along, and a
        // millimetre to the left of the way the line goes (up, along the
        // top). Nothing is further from the square's outline than half
        // the figure's height.
        assert!(line.iter().any(|q| q.distance(pt(1.0, -1.0)) < 1e-9), "{line:?}");
        assert!(line.iter().any(|q| q.distance(pt(17.0, -1.0)) < 1e-9));
        let off = |q: &Point| {
            let inside = q.x.min(q.y).min(20.0 - q.x).min(20.0 - q.y);
            if inside >= 0.0 {
                inside
            } else {
                let dx = (-q.x).max(q.x - 20.0).max(0.0);
                let dy = (-q.y).max(q.y - 20.0).max(0.0);
                dx.hypot(dy)
            }
        };
        assert!(line.iter().all(|q| off(q) < 1.0 + 1e-9));
        // The other way up, the peak is inside.
        assert!(round(false)[0].iter().any(|q| q.distance(pt(1.0, 1.0)) < 1e-9));

        // Along an open line 9 long, two copies drawn out to fill it:
        // it ends where the line ends.
        let line = Edge {
            points: vec![pt(0.0, 0.0), pt(9.0, 0.0)],
            closed: false,
            left: true,
        };
        let sewn = along(&[line], &zigzag);
        assert_eq!(sewn.len(), 1);
        let (first, last) = (sewn[0][0], sewn[0][sewn[0].len() - 1]);
        assert!(first.distance(pt(0.0, 0.0)) < 1e-9 && last.distance(pt(9.0, 0.0)) < 1e-9);
        assert!(sewn[0].iter().any(|q| q.distance(pt(1.125, -1.0)) < 1e-9));
        assert!(sewn[0].iter().any(|q| q.distance(pt(5.625, -1.0)) < 1e-9));

        // Round a circle, a curve all the way: the copies turn with it,
        // none further from it than half their height (and a hair, for
        // the circle drawn in straight pieces).
        let circle: Vec<Point> = (0..72)
            .map(|k| {
                let turn = std::f64::consts::TAU * k as f64 / 72.0;
                pt(10.0 * turn.cos(), 10.0 * turn.sin())
            })
            .collect();
        let edge = Edge {
            points: circle,
            closed: true,
            left: true,
        };
        let sewn = along(&[edge], &zigzag);
        assert_eq!(sewn.len(), 1);
        let reach: Vec<f64> = sewn[0].iter().map(|q| q.distance(Point::ZERO) - 10.0).collect();
        assert!(reach.iter().all(|far| far.abs() < 1.05), "{reach:?}");
        assert!(reach.iter().any(|far| *far > 0.9) && reach.iter().any(|far| *far < -0.9));
        // Nothing, of no figure.
        let none = MotifParams {
            figure: Vec::new(),
            ..zigzag
        };
        assert!(along(&[], &none).is_empty());
    }

    #[test]
    fn a_figure_of_straight_lines_is_sewn_in_stitches_as_long_as_theyre_let_be() {
        // A zigzag 4 mm wide and 2 mm tall: each of its legs 2.83 mm.
        let area = Area::rect(Rect::new(pt(0.0, 0.0), pt(40.5, 10.5)));
        let zigzag = |length: f64| MotifParams {
            figure: vec![vec![pt(0.0, 2.0), pt(2.0, 0.0), pt(4.0, 2.0)]],
            tile: (4.0, 4.0),
            layout: MotifLayout::Grid,
            angle: 0.0,
            length,
        };
        let steps = |length: f64| -> Vec<f64> {
            let rows = motif(&area, &zigzag(length));
            assert_eq!(rows.len(), 3);
            rows[0].windows(2).map(|w| w[0].distance(w[1])).collect()
        };
        // Whole legs where they may be that long; halves, where not.
        assert!(steps(3.0).iter().all(|s| (s - 8f64.sqrt()).abs() < 1e-9));
        assert!(steps(2.5).iter().all(|s| (s - 2f64.sqrt()).abs() < 1e-9));
        // A figure that curves keeps its short stitches.
        let wave = MotifParams {
            length: 3.0,
            ..MotifParams::of(Motif::Wave, 4.0, 4.0)
        };
        let rows = motif(&area, &wave);
        assert!(rows[0].windows(2).all(|w| w[0].distance(w[1]) <= 0.8 + 1e-9));
    }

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
                length: 2.0,
                ..MotifParams::of(motif, 4.0, 5.0)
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
            length: 2.0,
            ..MotifParams::of(Motif::Chevron, 3.0, 4.0)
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
                ..p.clone()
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

    /// A small flag drawn by hand: a pole and a pennant, 4 mm by 6.
    fn flag() -> Vec<Vec<Point>> {
        vec![
            vec![pt(10.0, 26.0), pt(10.0, 20.0)],
            vec![pt(10.0, 20.0), pt(14.0, 21.5), pt(10.0, 23.0)],
        ]
    }

    fn drawn(layout: MotifLayout, tile: (f64, f64)) -> MotifParams {
        MotifParams {
            figure: flag(),
            tile,
            layout,
            angle: 0.0,
            length: 2.5,
        }
    }

    /// Where each copy starts: the foot of its pole (4 mm from the one
    /// before it in the row at the nearest).
    fn stood(pieces: &[Vec<Point>], area: &Area) -> Vec<Point> {
        assert!(pieces.iter().flatten().all(|&q| area.contains(q)));
        let mut feet: Vec<Point> = Vec::new();
        for piece in pieces {
            // (A pole is the one thing sewn straight up: its foot is
            // where that begins.)
            let mut rising = false;
            for w in piece.windows(2) {
                let up = w[1] - w[0];
                let rises = up.x.abs() < 1e-9 && up.y < 0.0;
                if rises && !rising {
                    feet.push(w[0]);
                }
                rising = rises;
            }
        }
        feet
    }

    #[test]
    fn a_figure_drawn_by_hand_is_copied_from_its_own_corner() {
        let area = Area::rect(Rect::new(pt(-0.5, -0.5), pt(40.5, 30.5)));
        // Touching: ten across and five down, each row one thread.
        let grid = motif(&area, &drawn(MotifLayout::Grid, (4.0, 6.0)));
        assert_eq!(grid.len(), 5);
        let feet = stood(&grid, &area);
        assert_eq!(feet.len(), 50);
        assert!(
            feet.iter()
                .all(|f| (f.x % 4.0).abs() < 1e-9 && ((f.y - 6.0) % 6.0).abs() < 1e-9)
        );
        // A copy is sewn from its first point to its last, and on to the
        // next one's first: from the pennant's end to the next pole's foot.
        let row = &grid[0];
        assert_eq!((row[0], row[row.len() - 1]), (pt(0.0, 6.0), pt(36.0, 3.0)));
        // Further apart, fewer: seven across (the last ends at 40) and
        // three down, in the middle of the area.
        let spread = motif(&area, &drawn(MotifLayout::Grid, (6.0, 10.0)));
        let feet = stood(&spread, &area);
        assert_eq!((spread.len(), feet.len()), (3, 21));
        assert!(
            (feet[0].x - 0.0).abs() < 1e-9 && (feet[0].y - 8.0).abs() < 1e-9,
            "{:?}",
            feet[0]
        );
        // Nothing of a figure that isn't one, or of an area it doesn't fit.
        let mut none = drawn(MotifLayout::Grid, (4.0, 6.0));
        none.figure = vec![vec![pt(1.0, 1.0)]];
        assert!(motif(&area, &none).is_empty());
        let small = Area::rect(Rect::new(pt(0.0, 0.0), pt(3.0, 30.0)));
        assert!(motif(&small, &drawn(MotifLayout::Grid, (4.0, 6.0))).is_empty());
    }

    #[test]
    fn copies_are_laid_as_bricks_or_packed_as_hexagons() {
        let area = Area::rect(Rect::new(pt(-0.5, -0.5), pt(40.5, 30.5)));
        let rows = |layout| {
            let feet = stood(&motif(&area, &drawn(layout, (4.0, 6.0))), &area);
            let mut rows: Vec<(f64, Vec<f64>)> = Vec::new();
            for f in feet {
                match rows.iter_mut().find(|row| (row.0 - f.y).abs() < 1e-6) {
                    Some(row) => row.1.push(f.x),
                    None => rows.push((f.y, vec![f.x])),
                }
            }
            rows.sort_by(|a, b| a.0.total_cmp(&b.0));
            rows
        };
        // Bricks: every other row half a copy across (and one copy short,
        // where it would reach past the edge).
        let bricks = rows(MotifLayout::Brick);
        assert_eq!(bricks.len(), 5);
        assert_eq!(
            bricks.iter().map(|row| row.1.len()).collect::<Vec<_>>(),
            [10, 9, 10, 9, 10]
        );
        assert!((bricks[1].1[0] - bricks[0].1[0] - 2.0).abs() < 1e-9);
        assert!((bricks[1].0 - bricks[0].0 - 6.0).abs() < 1e-9);
        // Hexagons: the same, the rows closer.
        let hex = rows(MotifLayout::Hex);
        assert_eq!(hex.len(), 5);
        assert!((hex[1].0 - hex[0].0 - 6.0 * PACKED).abs() < 1e-9);
        assert!((hex[1].1[0] - hex[0].1[0] - 2.0).abs() < 1e-9);
        // By columns: every other column half a copy down, and each
        // column a thread of its own.
        for (layout, apart) in [(MotifLayout::BrickColumn, 4.0), (MotifLayout::HexColumn, 4.0 * PACKED)] {
            let pieces = motif(&area, &drawn(layout, (4.0, 6.0)));
            let columns = rows(layout);
            let mut xs: Vec<f64> = columns.iter().flat_map(|row| row.1.iter().copied()).collect();
            xs.sort_by(f64::total_cmp);
            xs.dedup_by(|b, a| (*a - *b).abs() < 1e-6);
            assert_eq!(pieces.len(), xs.len(), "{layout:?}");
            assert!((xs[1] - xs[0] - apart).abs() < 1e-9, "{layout:?}");
            // (A column of five, then one of four, half a copy down.)
            let down = |x: f64| -> Vec<f64> {
                columns
                    .iter()
                    .filter(|row| row.1.iter().any(|&at| (at - x).abs() < 1e-6))
                    .map(|row| row.0)
                    .collect()
            };
            assert_eq!((down(xs[0]).len(), down(xs[1]).len()), (5, 4), "{layout:?}");
            assert!((down(xs[1])[0] - down(xs[0])[0] - 3.0).abs() < 1e-9, "{layout:?}");
        }
    }
}
