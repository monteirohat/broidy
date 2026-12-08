//! One object's stitches: its settings resolved against the cloth, and
//! the generator for its kind of stitch called.

use crate::geom::{Area, FLATTEN_TOLERANCE, Point, Segment, polyline};
use crate::model::defaults::{
    APPLIQUE_WIDTH, BLANKET_SPACING, BLANKET_WIDTH, CONTOUR_SPACING, CROSS_CELL, FILL_STAGGER, MIN_LENGTH, MIN_SPACING,
    SATIN_SPLIT, UNDERLAY_INSET, UNDERLAY_LENGTH,
};
use crate::model::{
    FabricPreset, FillStitch, FillUnderlay, Image, Object, PhotoStitch, RunStitch, SatinColumn, SatinStitch, Stitch,
};
use crate::stitch::applique::{AppliqueParams, applique};
use crate::stitch::fill::{FillParams, fill};
use crate::stitch::photo::{self, PhotoError};
use crate::stitch::satin::{Rails, SatinParams, satin, spacing_for_width, underlay_for_width};
use crate::stitch::{Ends, Group, Piece, blanket, contour, cross, running};

/// What an object comes to: its stitches in groups, sewn in order.
#[derive(Clone, Debug, Default)]
pub struct Sewn {
    pub groups: Vec<Group>,
    /// The cloth the object's own stitches cover: thread carried from
    /// one of its pieces to the next may run here, where they hide it.
    pub ground: Option<Area>,
    /// Why something asked for couldn't be sewn.
    pub notes: Vec<String>,
}

/// How far inside a fill's outline its edge walk runs, mm.
const EDGE_WALK_INSET: f64 = 0.5;
/// The stitch length of a fill's edge walk, mm.
const EDGE_WALK_LENGTH: f64 = 2.0;

/// `area`: what the object covers, when that's not simply what its
/// outline encloses (a fill cut back under what's sewn over it).
/// `images`: the design's pictures, for its photos.
pub fn sew(object: &Object, area: Option<&Area>, cloth: &FabricPreset, images: &[Image]) -> Sewn {
    let flat = object.path.flatten(FLATTEN_TOLERANCE);
    let own_area = || area.cloned().unwrap_or_else(|| object.area());
    match &object.stitch {
        Stitch::Run(run) => {
            let pieces = flat
                .iter()
                .map(|f| run_piece(&f.points, f.closed, run, cloth))
                .collect();
            Sewn {
                groups: vec![Group::of(pieces)],
                ..Sewn::default()
            }
        }
        Stitch::Satin(s) => sew_satin(object, s, cloth),
        Stitch::Fill(f) => sew_fill(&own_area(), f, cloth),
        Stitch::Contour(c) => {
            let area = own_area();
            let spacing = c.spacing.unwrap_or(CONTOUR_SPACING).max(MIN_SPACING);
            let length = c.length.unwrap_or(cloth.run_length).max(MIN_LENGTH);
            let groups = contour::contour(&area, spacing, length)
                .into_iter()
                .map(|level| Group::of(level.into_iter().map(|ring| Piece::top(ring, Ends::Ring)).collect()))
                .collect();
            Sewn {
                groups,
                ground: Some(area),
                notes: Vec::new(),
            }
        }
        Stitch::Blanket(b) => {
            let spacing = b.spacing.unwrap_or(BLANKET_SPACING).max(MIN_LENGTH);
            let width = b.width.unwrap_or(BLANKET_WIDTH).max(0.0);
            let pieces = flat
                .iter()
                .map(|f| {
                    // Round a closed outline the prongs point inward:
                    // to the right when it runs clockwise.
                    let inward_is_left = f.closed && polyline::signed_area(&f.points) < 0.0;
                    let line = if f.closed {
                        polyline::closed(&f.points)
                    } else {
                        f.points.clone()
                    };
                    Piece::top(
                        blanket::blanket(&line, spacing, width, inward_is_left != b.flip),
                        Ends::Fixed,
                    )
                })
                .collect();
            Sewn {
                groups: vec![Group::of(pieces)],
                ..Sewn::default()
            }
        }
        Stitch::Cross(c) => {
            let area = own_area();
            let cell = c.cell.unwrap_or(CROSS_CELL).max(1.0);
            let pieces = cross::cross(&area, cell)
                .into_iter()
                .map(|p| Piece::top(p, Ends::Reversible))
                .collect();
            Sewn {
                groups: vec![Group::of(pieces)],
                ground: Some(area),
                notes: Vec::new(),
            }
        }
        Stitch::Applique(a) => {
            let area = own_area();
            let width = a.width.unwrap_or(APPLIQUE_WIDTH).max(0.5);
            let params = AppliqueParams {
                run_length: cloth.run_length,
                width,
                spacing: a.spacing.unwrap_or(cloth.satin_spacing).max(MIN_SPACING),
                pull: cloth.satin_pull,
            };
            Sewn {
                groups: applique(&area, &params),
                ..Sewn::default()
            }
        }
        Stitch::Photo(p) => sew_photo(object, p, images),
        Stitch::Manual => {
            // The drawn points themselves: a curve's handles say nothing here.
            let pieces = object
                .path
                .subpaths
                .iter()
                .filter(|s| !s.segments.is_empty())
                .map(|s| {
                    let mut points = vec![s.start];
                    points.extend(s.segments.iter().map(Segment::end));
                    if s.closed {
                        points.push(s.start);
                    }
                    Piece::top(points, Ends::Fixed)
                })
                .collect();
            Sewn {
                groups: vec![Group::of(pieces)],
                ..Sewn::default()
            }
        }
    }
}

/// A photo: its picture's lines over the frame its path is. The thread
/// is cut between one line and the next (there's bare cloth between
/// them), and each is sewn the way it was made.
fn sew_photo(object: &Object, p: &PhotoStitch, images: &[Image]) -> Sewn {
    let rings: Vec<Vec<Point>> = object
        .path
        .flatten(FLATTEN_TOLERANCE)
        .into_iter()
        .map(|f| f.points)
        .collect();
    let image = images.iter().find(|i| i.id == p.image).ok_or(PhotoError::NoPicture);
    match image.and_then(|image| photo::sew(image, &rings, object.fill_rule, p)) {
        Ok(lines) => {
            let pieces = lines.into_iter().map(|line| Piece::top(line, Ends::Fixed)).collect();
            Sewn {
                groups: vec![Group::of(pieces)],
                ..Sewn::default()
            }
        }
        Err(why) => Sewn {
            notes: vec![format!("This photo isn't sewn: {why}.")],
            ..Sewn::default()
        },
    }
}

fn run_piece(points: &[Point], closed: bool, run: &RunStitch, cloth: &FabricPreset) -> Piece {
    let length = run.length.unwrap_or(cloth.run_length).max(MIN_LENGTH);
    let line = if closed {
        polyline::closed(points)
    } else {
        points.to_vec()
    };
    let stitched = running::run(&line, length);
    let plain = run.passes <= 1 && run.bean <= 1;
    let sewn = running::passes(&running::bean(&stitched, run.bean), run.passes);
    // Once round a closed line can start anywhere on it.
    Piece::top(sewn, if closed && plain { Ends::Ring } else { Ends::Reversible })
}

/// A satin's settings against the cloth and its own width.
pub fn satin_params(s: &SatinStitch, width: f64, cloth: &FabricPreset) -> SatinParams {
    SatinParams {
        spacing: s
            .spacing
            .unwrap_or_else(|| spacing_for_width(cloth.satin_spacing, width))
            .max(MIN_SPACING),
        style: s.style,
        underlay: s
            .underlay
            .unwrap_or_else(|| underlay_for_width(width, cloth.satin_underlay_from)),
        underlay_inset: UNDERLAY_INSET,
        pull: s.pull.unwrap_or(cloth.satin_pull).max(0.0),
        split: s.split.unwrap_or(SATIN_SPLIT).max(0.0),
        short_stitches: s.short_stitches.unwrap_or(true),
    }
}

/// The columns a satin object is sewn as.
pub fn satin_rails(object: &Object, s: &SatinStitch) -> Result<Vec<Rails>, String> {
    let flat = object.path.flatten(FLATTEN_TOLERANCE);
    match s.column {
        SatinColumn::Centerline => {
            if s.width <= 0.0 {
                return Err("A satin needs a width.".into());
            }
            Ok(flat
                .iter()
                .filter_map(|f| Rails::from_centerline(&f.points, f.closed, s.width))
                .collect())
        }
        SatinColumn::Rails => {
            let [a, b, ..] = &flat[..] else {
                return Err("A satin between rails needs two lines: its two sides.".into());
            };
            Rails::from_pair(&a.points, &b.points, a.closed && b.closed)
                .map(|r| vec![r])
                .ok_or_else(|| "A satin between rails needs two lines: its two sides.".into())
        }
    }
}

fn sew_satin(object: &Object, s: &SatinStitch, cloth: &FabricPreset) -> Sewn {
    let rails = match satin_rails(object, s) {
        Ok(rails) => rails,
        Err(note) => {
            return Sewn {
                notes: vec![note],
                ..Sewn::default()
            };
        }
    };
    let pieces = rails
        .iter()
        .map(|r| {
            let params = satin_params(s, r.mean_width(), cloth);
            let forward = satin(r, &params, false);
            let ends = if r.closed {
                Ends::Fixed
            } else {
                Ends::Flipped(satin(r, &params, true).points)
            };
            Piece {
                points: forward.points,
                underlay: forward.underlay,
                ends,
            }
        })
        .collect();
    Sewn {
        groups: vec![Group::of(pieces)],
        ..Sewn::default()
    }
}

fn sew_fill(area: &Area, f: &FillStitch, cloth: &FabricPreset) -> Sewn {
    let params = FillParams {
        angle: f.angle.to_radians(),
        spacing: f.spacing.unwrap_or(cloth.fill_spacing).max(MIN_SPACING),
        length: f.length.unwrap_or(cloth.fill_length).max(MIN_LENGTH),
        pull: f.pull.unwrap_or(cloth.fill_pull).max(0.0),
        inset: 0.0,
        stagger: f.stagger.unwrap_or(FILL_STAGGER).max(1),
    };
    let underlay = f.underlay.unwrap_or(FillUnderlay {
        edge: cloth.fill_edge_walk,
        rows: true,
    });
    let mut groups = Vec::new();
    if underlay.edge {
        let rings = area.offset(-EDGE_WALK_INSET);
        let pieces: Vec<Piece> = rings
            .rings()
            .map(|r| Piece::underlay(running::run(&polyline::closed(r), EDGE_WALK_LENGTH), Ends::Ring))
            .filter(|p| p.points.len() >= 4)
            .collect();
        groups.push(Group::of(pieces));
    }
    if underlay.rows {
        // Square to the rows on top, open, and held inside the outline
        // so none of it shows past the edge.
        let under = FillParams {
            angle: params.angle + std::f64::consts::FRAC_PI_2,
            spacing: cloth.fill_underlay_spacing,
            length: UNDERLAY_LENGTH.max(params.length),
            pull: 0.0,
            inset: UNDERLAY_INSET,
            stagger: 2,
        };
        groups.push(Group::of(
            fill(area, &under)
                .into_iter()
                .map(|s| Piece::underlay(s, Ends::Reversible))
                .collect(),
        ));
    }
    groups.push(Group::of(
        fill(area, &params)
            .into_iter()
            .map(|s| Piece::top(s, Ends::Reversible))
            .collect(),
    ));
    groups.retain(|g| !g.pieces.is_empty());
    Sewn {
        groups,
        ground: Some(area.clone()),
        notes: Vec::new(),
    }
}
