//! Appliqué: a piece of cloth sewn onto the cloth in the hoop.
//!
//! Three steps, with the machine stopped between them: a line showing
//! where to lay the piece, a tack-down holding it while it's trimmed,
//! and a satin covering its cut edge.

use super::satin::{Rails, SatinParams, satin};
use super::{Ends, Group, Piece, running};
use crate::geom::{Area, polyline};
use crate::model::{SatinStyle, SatinUnderlay};

/// How an appliqué is sewn. Millimetres.
#[derive(Clone, Debug, PartialEq)]
pub struct AppliqueParams {
    /// The stitch length of the placement line.
    pub run_length: f64,
    /// The width of the satin cover.
    pub width: f64,
    /// Between the cover's stitches.
    pub spacing: f64,
    pub pull: f64,
    /// A line of running stitch under the cover.
    pub underlay: bool,
    /// How far inside the piece's edge the middle of the cover is (the
    /// piece's own side of each ring, a hole's as the outer one's);
    /// outside it, when less than none.
    pub shift: f64,
}

/// The width of the zigzag that tacks the piece down, mm.
pub(crate) const TACK_WIDTH: f64 = 1.2;
/// Between the tack-down's stitches, mm.
pub(crate) const TACK_SPACING: f64 = 0.8;

/// The three steps, each a group; the second and third are preceded by a
/// stop. Every ring of the area is sewn, a hole's edge like the outer
/// one.
pub fn applique(area: &Area, p: &AppliqueParams) -> Vec<Group> {
    let rings: Vec<_> = area.rings().filter(|r| r.len() >= 3).collect();
    let placement = rings
        .iter()
        .map(|r| Piece::top(running::run(&polyline::closed(r), p.run_length), Ends::Ring))
        .filter(|piece| piece.points.len() >= 3)
        .collect();
    // (The cover's middle line, where it's moved off the edge: what a
    // line that far inside the piece goes round, its corners kept.)
    let moved = (p.shift.abs() > 1e-9).then(|| area.offset_sharp(-p.shift));
    let covered: Vec<_> = match &moved {
        Some(moved) => moved.rings().filter(|r| r.len() >= 3).collect(),
        None => rings.clone(),
    };
    let column = |rings: &[&Vec<crate::geom::Point>], width: f64, params: &SatinParams| -> Vec<Piece> {
        rings
            .iter()
            .filter_map(|r| Rails::from_centerline(r, true, width))
            .map(|rails| {
                let sewn = satin(&rails, params, false);
                Piece {
                    points: sewn.points,
                    underlay: sewn.underlay,
                    ends: Ends::Fixed,
                    column: None,
                }
            })
            .filter(|piece| piece.points.len() >= 3)
            .collect()
    };
    let tack = column(
        &rings,
        TACK_WIDTH,
        &SatinParams {
            spacing: TACK_SPACING,
            style: SatinStyle::Zigzag,
            short_stitches: false,
            ..SatinParams::default()
        },
    );
    let cover = column(
        &covered,
        p.width,
        &SatinParams {
            spacing: p.spacing,
            pull: p.pull,
            underlay: SatinUnderlay {
                center: p.underlay,
                edge: false,
                zigzag: false,
            },
            ..SatinParams::default()
        },
    );
    vec![
        Group {
            pieces: placement,
            stop_before: false,
            thread: None,
            ground: None,
            between: None,
        },
        Group {
            pieces: tack,
            stop_before: true,
            thread: None,
            ground: None,
            between: None,
        },
        Group {
            pieces: cover,
            stop_before: true,
            thread: None,
            ground: None,
            between: None,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Rect, pt};

    #[test]
    fn three_steps_with_a_stop_before_the_second_and_third() {
        let area = Area::rect(Rect::new(pt(0.0, 0.0), pt(30.0, 20.0)));
        let asked = AppliqueParams {
            run_length: 2.5,
            width: 3.0,
            spacing: 0.4,
            pull: 0.15,
            underlay: true,
            shift: 0.0,
        };
        let groups = applique(&area, &asked);
        assert_eq!(groups.len(), 3);
        assert_eq!(
            groups.iter().map(|g| g.stop_before).collect::<Vec<_>>(),
            vec![false, true, true]
        );
        assert!(groups.iter().all(|g| g.pieces.len() == 1));
        // The placement line is on the outline; the cover straddles it.
        let on_edge = |p: &crate::geom::Point| p.x.min(p.y).min(30.0 - p.x).min(20.0 - p.y);
        assert!(groups[0].pieces[0].points.iter().all(|p| on_edge(p).abs() < 1e-6));
        let cover = &groups[2].pieces[0];
        assert!(cover.underlay > 0);
        assert!(cover.points[cover.underlay..].iter().all(|p| on_edge(p).abs() < 3.4));
        // The tack-down is far more open than the cover.
        assert!(groups[1].pieces[0].points.len() * 3 < cover.points.len());
        // Asked not to, there's nothing under the cover.
        let bare = applique(
            &area,
            &AppliqueParams {
                underlay: false,
                ..asked
            },
        );
        assert_eq!(bare[2].pieces[0].underlay, 0);
        assert_eq!(bare[2].pieces[0].points.len(), cover.points.len() - cover.underlay);
    }

    #[test]
    fn the_cover_is_moved_in_or_out_of_the_edge_and_the_other_steps_stay_on_it() {
        // A piece with a hole in it: in is away from the hole too.
        let whole = Area::rect(Rect::new(pt(0.0, 0.0), pt(40.0, 30.0)));
        let area = whole.difference(&Area::rect(Rect::new(pt(15.0, 10.0), pt(25.0, 20.0))));
        let asked = AppliqueParams {
            run_length: 2.5,
            width: 3.0,
            spacing: 0.4,
            pull: 0.0,
            underlay: true,
            shift: 0.0,
        };
        // How far inside the piece a point is (outside, less than none).
        let inside = |p: &crate::geom::Point| {
            let outer = p.x.min(p.y).min(40.0 - p.x).min(30.0 - p.y);
            let hole = (15.0 - p.x).max(p.x - 25.0).max(10.0 - p.y).max(p.y - 20.0);
            outer.min(hole)
        };
        let reach = |groups: &[Group]| {
            let cover = groups[2]
                .pieces
                .iter()
                .flat_map(|piece| &piece.points[piece.underlay..]);
            let all: Vec<f64> = cover.map(inside).collect();
            (
                all.iter().copied().fold(f64::INFINITY, f64::min),
                all.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            )
        };
        let centred = applique(&area, &asked);
        let (out, into) = reach(&centred);
        assert!((out + 1.5).abs() < 0.2 && (into - 1.5).abs() < 0.2, "{out} {into}");
        // Three quarters of a millimetre in: that much less outside the
        // edge and that much more inside, round the piece and its hole.
        let moved = applique(
            &area,
            &AppliqueParams {
                shift: 0.75,
                ..asked.clone()
            },
        );
        assert_eq!(moved[2].pieces.len(), 2);
        let (out, into) = reach(&moved);
        assert!((out + 0.75).abs() < 0.2 && (into - 2.25).abs() < 0.2, "{out} {into}");
        // And out, the other way.
        let (out, into) = reach(&applique(&area, &AppliqueParams { shift: -0.75, ..asked }));
        assert!((out + 2.25).abs() < 0.2 && (into - 0.75).abs() < 0.2, "{out} {into}");
        // The line that places the piece and its tack-down are where
        // they were: on the edge.
        assert_eq!(moved[..2], centred[..2]);
    }
}
