//! An object begun at its start point and ended at its end point (since
//! 0.4.1), of the kinds that cover their shape: a fill.
//!
//! What covers its shape hides thread sewn before it: the needle goes
//! in at the start point and comes to where the object's stitches begin
//! by stitches of its own, under everything it's still to sew. Where it
//! ends is on top, with nothing to come over it: the section of rows the
//! end point is on is kept for last and sewn to end there, the thread
//! carried under its own rows still to come (see
//! [`crate::stitch::fill::Rows`]) and over none that's sewn.

use super::HOP;
use crate::geom::Point;
use crate::model::Stitch;
use crate::stitch::{Layer, Piece};

/// Whether a kind of stitch is begun at its start point by stitches
/// under its own, where the planner knows the cloth it covers.
pub(super) fn leads(stitch: &Stitch) -> bool {
    matches!(stitch, Stitch::Fill(_))
}

/// Of an object's pieces that `may` be sewn last, the section of rows
/// that `end` is on: the one whose rows come nearest it (the first of
/// several as near). None, where none of them is a section that can be
/// sewn to end where it's told.
pub(super) fn last_of(pieces: &[Piece], end: Point, may: &[bool]) -> Option<usize> {
    let mut best: Option<(f64, usize)> = None;
    for (i, piece) in pieces.iter().enumerate() {
        let Some(rows) = piece.rows.as_ref().filter(|_| may.get(i).copied().unwrap_or(true)) else {
            continue;
        };
        let off = rows.off(end);
        if best.is_none_or(|(least, _)| off < least - 1e-6) {
            best = Some((off, i));
        }
    }
    best.map(|(_, i)| i)
}

/// A section of rows sewn to end at `end`, the needle coming to it
/// from `from`: its needle points, and the layer each is in (what's
/// carried under its rows still to come is thread that isn't seen).
/// None, of a piece that isn't one.
pub(super) fn ending(piece: &Piece, end: Point, from: Option<Point>) -> Option<(Vec<Point>, Vec<Layer>)> {
    let sewn = piece.rows.as_ref()?.ending_at(end, from);
    if sewn.len() < 2 {
        return None;
    }
    Some(
        (sewn.into_iter())
            .map(|(at, top)| (at, if top { Layer::Top } else { Layer::Travel }))
            .unzip(),
    )
}

/// Puts before an object's first needle points the way to them from
/// where it's told to start: `start` itself, and `way`, the needle
/// points between the two, all of it thread that isn't seen. Nothing,
/// where it begins within a hop of there already.
pub(super) fn lead_in(
    start: Point,
    way: impl FnOnce(Point) -> Option<Vec<Point>>,
    sewn: &mut (Vec<Point>, Vec<Layer>),
) {
    let Some(&first) = sewn.0.first() else { return };
    if start.distance(first) <= HOP {
        return;
    }
    let Some(way) = way(first) else { return };
    let lead: Vec<Point> = std::iter::once(start).chain(way).collect();
    sewn.1.splice(0..0, std::iter::repeat_n(Layer::Travel, lead.len()));
    sewn.0.splice(0..0, lead);
}
