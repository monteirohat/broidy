//! The places of a shape too narrow for rows of yarn side by side: a
//! bar, a stem, a thin arm of a wider part. Each has one line of yarn
//! down its middle instead, so that none of it is left bare.

use super::spiral::first_rows;
use super::zigzag::LEAST_ROW;
use crate::geom::{Area, Point, Rect, polyline};
use crate::stitch::columns::columns;

/// A spiral's first ring is taken to cover this far past half a row
/// to either side of it, mm.
const REACHED: f64 = 0.1;
/// A place is too narrow for a zigzag row where it's under this many
/// rows' gaps across (a row there would be shorter than the shortest
/// laid), and a hair.
const ACROSS: f64 = 1.0 + LEAST_ROW;
const HAIR: f64 = 0.05;
/// What's left of a wide part smaller than this many gaps from corner
/// to corner is a corner of it, not an arm.
const CORNER: f64 = 2.0;
/// Yarn laid near a narrow place is taken to cover this many gaps
/// across, and a little: a row along one side of an arm, or the yarn
/// on its way through it, covers it to the other side.
const COVERED: f64 = 1.0 + 2.0 * LEAST_ROW;
const LITTLE: f64 = 0.2;

fn alone(piece: &crate::geom::Polygon) -> Area {
    Area {
        polygons: vec![piece.clone()],
    }
}

/// The narrow places of `area` filled round and round with rows `gap`
/// apart: what its first rings, as wide as a row, don't come to. Each
/// with whether it's a whole piece of the shape (one with no ring in
/// it at all), or only an end or an arm of a wider piece.
pub(super) fn beside_rings(area: &Area, gap: f64) -> Vec<(Area, bool)> {
    let rings = first_rows(area, gap);
    let rowed = Area {
        polygons: rings.clone(),
    }
    .offset(gap / 2.0 + REACHED);
    let mut narrow = Vec::new();
    for piece in &area.polygons {
        if !rings.iter().any(|ring| piece.contains(ring.outer[0])) {
            narrow.push((alone(piece), true));
            continue;
        }
        let bare = alone(piece).difference(&rowed);
        narrow.extend(bare.polygons.iter().map(|left| (alone(left), false)));
    }
    narrow
}

/// The narrow places of `area` filled in zigzag rows `gap` apart that
/// came out as `lines`: where it's too narrow for a row across it,
/// less what the rows laid near and the yarn between them cover. A
/// whole piece of the shape with no yarn in it is narrow as a whole.
pub(super) fn beside_rows(area: &Area, gap: f64, lines: &[Vec<Point>]) -> Vec<(Area, bool)> {
    // Wide enough for a row: what's left of the shape shrunk by half
    // of what a row needs and grown back.
    let half = gap * ACROSS / 2.0 + HAIR;
    let wide = area.offset(-half).offset(half + HAIR);
    let mut narrow = Vec::new();
    for piece in &area.polygons {
        if !lines.iter().flatten().any(|&p| piece.contains(p)) {
            narrow.push((alone(piece), true));
            continue;
        }
        for thin in alone(piece).difference(&wide).polygons {
            let bounds = thin.bounds();
            if bounds.min.distance(bounds.max) < CORNER * gap {
                continue;
            }
            // The yarn laid near it, each run of it a line.
            let near = bounds.inflated(gap);
            let mut laid: Vec<(Vec<Point>, bool)> = Vec::new();
            for line in lines {
                let mut run: Vec<Point> = Vec::new();
                for step in line.windows(2) {
                    if near.intersects(&Rect::of(step)) {
                        if run.is_empty() {
                            run.push(step[0]);
                        }
                        run.push(step[1]);
                    } else if !run.is_empty() {
                        laid.push((std::mem::take(&mut run), false));
                    }
                }
                if !run.is_empty() {
                    laid.push((run, false));
                }
            }
            let bare = if laid.is_empty() {
                alone(&thin)
            } else {
                alone(&thin).difference(&Area::stroke(&laid, gap * COVERED + LITTLE))
            };
            narrow.extend(bare.polygons.iter().map(|left| (alone(left), false)));
        }
    }
    narrow
}

/// The lines down the middle of a narrow place, one for each of its
/// strokes as a satin's columns are found in it, none shorter than
/// `least` mm. One that goes round (the place is a ring) is back at
/// its start.
pub(super) fn middles(place: &Area, least: f64) -> Vec<Vec<Point>> {
    // (A line down the middle of a place is no longer than half of the
    // way round it.)
    let round: f64 = place
        .rings()
        .map(|ring| polyline::length(&polyline::closed(ring)))
        .sum();
    if round < 2.0 * least {
        return Vec::new();
    }
    (columns(place).rails.iter())
        .map(|rails| {
            let mut middle: Vec<Point> = rails.middle_line().into_iter().map(|(at, _)| at).collect();
            middle.dedup_by(|next, last| next.distance(*last) < 1e-9);
            if rails.closed && middle.len() >= 3 {
                middle = polyline::closed(&middle);
            }
            middle
        })
        .filter(|middle| middle.len() >= 2 && polyline::length(middle) >= least)
        .collect()
}
