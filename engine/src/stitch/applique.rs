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
    let column = |width: f64, params: &SatinParams| -> Vec<Piece> {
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
        TACK_WIDTH,
        &SatinParams {
            spacing: TACK_SPACING,
            style: SatinStyle::Zigzag,
            short_stitches: false,
            ..SatinParams::default()
        },
    );
    let cover = column(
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
        },
        Group {
            pieces: tack,
            stop_before: true,
            thread: None,
            ground: None,
        },
        Group {
            pieces: cover,
            stop_before: true,
            thread: None,
            ground: None,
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
}
