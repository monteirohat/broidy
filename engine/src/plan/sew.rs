//! One object's stitches: its settings resolved against the cloth, and
//! the generator for its kind of stitch called.

use crate::geom::{Area, FLATTEN_TOLERANCE, Point, Rect, Segment, polyline};
use crate::model::defaults::{
    APPLIQUE_WIDTH, AUTO_SATIN_WIDEST, BLANKET_SPACING, BLANKET_WIDTH, BORDER_LENGTH, CONTOUR_SPACING, CROSS_CELL,
    FILL_STAGGER, LETTERS_LENGTH, LETTERS_SHORTEST, LETTERS_TOUCH, LINES_TOUCH, MEANDER_SPACING, MIN_LENGTH,
    MIN_SPACING, MOTIF_SIZE, RIPPLE_SPACING, SASHIKO_SIZE, SATIN_SPLIT, UNDERLAY_INSET, UNDERLAY_LENGTH,
};
use crate::model::{
    FabricPreset, FillStitch, FillUnderlay, Image, MotifLayout, Object, PhotoStitch, RunStitch, SatinColumn,
    SatinStitch, Stitch,
};
use crate::stitch::applique::{AppliqueParams, applique};
use crate::stitch::border::border;
use crate::stitch::fill::{FillParams, fill};
use crate::stitch::motif::{MotifParams, motif};
use crate::stitch::photo::{self, PhotoError};
use crate::stitch::sashiko::{self, SashikoParams};
use crate::stitch::satin::{Rails, SatinParams, satin, spacing_for_width, underlay_for_width};
use crate::stitch::tartan::{TartanParams, tartan};
use crate::stitch::{Ends, Group, Piece, blanket, columns, contour, cross, meander, running, strokes};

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

/// How near a border keeps to the curves it's sewn along, mm: nearer
/// than other stitches need, since it reads how they bend.
const BORDER_TOLERANCE: f64 = 0.01;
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
            let pieces = if run.joined {
                // Lines that touch, as one: a letter's strokes.
                let lines: Vec<Vec<Point>> = flat
                    .iter()
                    .map(|f| {
                        if f.closed {
                            polyline::closed(&f.points)
                        } else {
                            f.points.clone()
                        }
                    })
                    .collect();
                // How tall the letters are on the cloth, if it's lettering.
                let letters = object.lettering.as_ref().map(|l| l.size * l.placement.mean_scale());
                // (A font's strokes stop short of each other by an
                // amount that grows with the letters.)
                let reach = letters.map_or(0.0, |size| size * LETTERS_TOUCH);
                // Letters' curves are tight for their size: unless a
                // length is asked for, they're sewn in shorter stitches
                // than the cloth's, so a bowl stays round.
                let short;
                let run = match (run.length, letters) {
                    (None, Some(size)) => {
                        short = RunStitch {
                            length: Some((size * LETTERS_LENGTH).max(LETTERS_SHORTEST).min(cloth.run_length)),
                            ..run.clone()
                        };
                        &short
                    }
                    _ => run,
                };
                strokes::joined(&lines, reach.max(LINES_TOUCH))
                    .iter()
                    .map(|line| run_piece(line, false, run, cloth))
                    .collect()
            } else {
                flat.iter()
                    .map(|f| run_piece(&f.points, f.closed, run, cloth))
                    .collect()
            };
            Sewn {
                groups: vec![Group::of(pieces)],
                ..Sewn::default()
            }
        }
        Stitch::Satin(s) if s.column == SatinColumn::Auto => sew_auto_satin(&own_area(), s, cloth),
        Stitch::Satin(s) => sew_satin(object, s, cloth),
        Stitch::Fill(f) => sew_fill(&own_area(), f, cloth),
        Stitch::Contour(c) => {
            let spacing = c.spacing.unwrap_or(CONTOUR_SPACING).max(MIN_SPACING);
            let length = c.length.unwrap_or(cloth.run_length).max(MIN_LENGTH);
            sew_rings(own_area(), spacing, length, c.spiral, true)
        }
        Stitch::Ripple(r) => {
            let spacing = r.spacing.unwrap_or(RIPPLE_SPACING).max(MIN_SPACING);
            let length = r.length.unwrap_or(cloth.run_length).max(MIN_LENGTH);
            // Open lines hide no thread carried between them.
            sew_rings(own_area(), spacing, length, r.spiral, false)
        }
        Stitch::Meander(m) => {
            let spacing = m.spacing.unwrap_or(MEANDER_SPACING).max(MIN_LENGTH);
            let length = m.length.unwrap_or(cloth.run_length).max(MIN_LENGTH);
            let pieces: Vec<Piece> = meander::meander(&own_area(), spacing, length)
                .into_iter()
                .map(|line| Piece::top(line, Ends::Ring))
                .collect();
            let notes = if pieces.is_empty() {
                vec!["This shape is too small for a meander: nothing of it is sewn.".to_string()]
            } else {
                Vec::new()
            };
            Sewn {
                groups: vec![Group::of(pieces)],
                ground: None,
                notes,
            }
        }
        Stitch::Motif(m) => {
            let size = m.size.unwrap_or(MOTIF_SIZE).max(1.0);
            // A figure drawn by hand, in straight pieces: or with none
            // (or none with any length), one of the engine's own.
            let lines: Vec<Vec<Point>> = m
                .figure
                .iter()
                .flat_map(|figure| figure.flatten(FLATTEN_TOLERANCE))
                .map(|line| {
                    if line.closed {
                        polyline::closed(&line.points)
                    } else {
                        line.points
                    }
                })
                .filter(|line| polyline::length(line) > 1e-6)
                .collect();
            let own = MotifParams::of(m.motif, size, m.spacing.unwrap_or(size).max(MIN_LENGTH));
            let laid = if lines.is_empty() {
                own
            } else {
                // As far apart as the figure is wide and tall, until it's
                // said (a millimetre, across a figure that's a straight
                // line: with none, they'd be sewn over each other).
                let bounds = Rect::of(&lines.concat());
                let apart =
                    |said: Option<f64>, own: f64| said.unwrap_or(if own < 0.5 { 1.0 } else { own }).clamp(0.5, 100.0);
                MotifParams {
                    figure: lines,
                    tile: (
                        apart(m.tile.map(|t| t.0), bounds.width()),
                        apart(m.tile.map(|t| t.1), bounds.height()),
                    ),
                    layout: MotifLayout::Brick,
                    ..own
                }
            };
            let params = MotifParams {
                layout: m.layout.unwrap_or(laid.layout),
                angle: m.angle.to_radians(),
                length: m.length.unwrap_or(cloth.run_length).max(MIN_LENGTH),
                ..laid
            };
            let pieces = motif(&own_area(), &params)
                .into_iter()
                .map(|row| Piece::top(row, Ends::Reversible))
                .collect();
            Sewn {
                groups: vec![Group::of(pieces)],
                ..Sewn::default()
            }
        }
        Stitch::Tartan(t) => {
            if t.sett.is_empty() {
                return Sewn {
                    notes: vec!["A tartan needs stripes: nothing of it is sewn.".to_string()],
                    ..Sewn::default()
                };
            }
            let area = own_area();
            let params = TartanParams {
                angle: t.angle.to_radians(),
                spacing: t.spacing.unwrap_or(cloth.fill_spacing).max(MIN_SPACING),
                length: t.length.unwrap_or(cloth.fill_length).max(MIN_LENGTH),
                pull: cloth.fill_pull,
            };
            let widths: Vec<f64> = t.sett.iter().map(|s| s.width).collect();
            let sewn = tartan(&area, &widths, &params);
            // A group for each thread, all of its stripes together:
            // thread carried from one to the next keeps under its own.
            let groups = t
                .threads()
                .into_iter()
                .map(|thread| {
                    let own = || {
                        sewn.iter()
                            .zip(&t.sett)
                            .filter(move |(_, stripe)| stripe.color == thread)
                    };
                    Group {
                        pieces: own()
                            .flat_map(|(woven, _)| woven.lengths.iter().cloned())
                            .map(|points| Piece::top(points, Ends::Reversible))
                            .collect(),
                        stop_before: false,
                        thread: Some(thread),
                        ground: Some(own().fold(Area::empty(), |all, (woven, _)| all.union(&woven.cloth))),
                    }
                })
                .filter(|g| !g.pieces.is_empty())
                .collect();
            Sewn {
                groups,
                ground: None,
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
        Stitch::Border(b) => {
            // Each line of the path on its own, begun where the rule
            // has it begin: away from the corners.
            let most = b.length.unwrap_or(BORDER_LENGTH);
            let pieces = object
                .path
                .flatten(BORDER_TOLERANCE)
                .iter()
                .map(|f| {
                    if f.closed {
                        border(&polyline::closed(&f.points), most, b.passes)
                    } else {
                        border(&f.points, most, b.passes)
                    }
                })
                .filter(|line| line.len() >= 2)
                .map(|line| Piece::top(line, Ends::Fixed))
                .collect();
            Sewn {
                groups: vec![Group::of(pieces)],
                ..Sewn::default()
            }
        }
        Stitch::Sashiko(s) => {
            let params = SashikoParams {
                pattern: s.pattern,
                size: s.size.unwrap_or(SASHIKO_SIZE),
                length: s.length.unwrap_or(cloth.run_length),
                angle: s.angle.to_radians(),
                bean: s.bean,
                // (Of the whole shape, whatever's cut out of it here.)
                origin: sashiko::middle(&object.area()),
            };
            let pieces: Vec<Piece> = sashiko::sashiko(&own_area(), &params)
                .into_iter()
                .map(|line| Piece::top(line, Ends::Reversible))
                .collect();
            let notes = if pieces.is_empty() {
                vec!["This shape is too small for the sashiko's pattern: nothing of it is sewn.".to_string()]
            } else {
                Vec::new()
            };
            Sewn {
                groups: vec![Group::of(pieces)],
                ground: None,
                notes,
            }
        }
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

/// Rings following the outline inward, or the one spiral they make.
/// `hides`: whether they're close enough to hide thread carried from
/// one to the next.
fn sew_rings(area: Area, spacing: f64, length: f64, spiral: bool, hides: bool) -> Sewn {
    let groups = if spiral {
        let lines = contour::spiral(&area, spacing, length);
        vec![Group::of(
            lines
                .into_iter()
                .map(|line| Piece::top(line, Ends::Reversible))
                .collect(),
        )]
    } else {
        contour::contour(&area, spacing, length)
            .into_iter()
            .map(|level| Group::of(level.into_iter().map(|ring| Piece::top(ring, Ends::Ring)).collect()))
            .collect()
    };
    Sewn {
        groups,
        ground: hides.then_some(area),
        notes: Vec::new(),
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
        lean: s.lean,
        even: s.even,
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
            // (Any lines after the two sides are rungs across them.)
            let rungs: Vec<Vec<Point>> = flat[2..].iter().map(|f| f.points.clone()).collect();
            Rails::from_pair(&a.points, &b.points, a.closed && b.closed)
                .map(|r| vec![r.with_rungs(&rungs)])
                .ok_or_else(|| "A satin between rails needs two lines: its two sides.".into())
        }
        SatinColumn::Auto => auto_rails(&object.area()),
    }
}

/// The columns found in a shape, when it's one that satin suits.
fn auto_rails(area: &Area) -> Result<Vec<Rails>, String> {
    let found = columns::columns(area);
    if found.rails.is_empty() {
        Err("No satin columns were found in this shape".into())
    } else if found.widest > AUTO_SATIN_WIDEST {
        Err(format!(
            "This shape is too wide for satin columns ({:.0} mm across at its widest)",
            found.widest
        ))
    } else {
        Ok(found.rails)
    }
}

fn satin_pieces(rails: &[Rails], s: &SatinStitch, cloth: &FabricPreset) -> Vec<Piece> {
    rails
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
        .collect()
}

/// A shape's strokes as satin columns; a shape that has none, or is too
/// wide for them, as a fill (and a note says so).
fn sew_auto_satin(area: &Area, s: &SatinStitch, cloth: &FabricPreset) -> Sewn {
    match auto_rails(area) {
        Ok(rails) => Sewn {
            groups: vec![Group::of(satin_pieces(&rails, s, cloth))],
            ground: Some(area.clone()),
            notes: Vec::new(),
        },
        Err(why) => {
            let mut sewn = sew_fill(area, &FillStitch::default(), cloth);
            sewn.notes.push(format!("{why}: it's sewn as a fill."));
            sewn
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
    let pieces = satin_pieces(&rails, s, cloth);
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
        fade: (f.fade / 100.0).clamp(-1.0, 1.0),
        guide: f
            .guide
            .as_ref()
            .and_then(|guide| guide.flatten(FLATTEN_TOLERANCE).into_iter().next())
            .map(|line| line.points),
    };
    // (Rows along a line go the way it does, from end to end.)
    let heading = match params.guide.as_deref() {
        Some([first, .., last]) if first.distance(*last) > 1e-6 => (*last - *first).angle(),
        _ => params.angle,
    };
    // (Under a fill that fades to bare cloth, underlay would show.)
    let underlay = f.underlay.unwrap_or(if params.fade == 0.0 {
        FillUnderlay {
            edge: cloth.fill_edge_walk,
            rows: true,
        }
    } else {
        FillUnderlay::NONE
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
            angle: heading + std::f64::consts::FRAC_PI_2,
            spacing: cloth.fill_underlay_spacing,
            length: UNDERLAY_LENGTH.max(params.length),
            pull: 0.0,
            inset: UNDERLAY_INSET,
            stagger: 2,
            fade: 0.0,
            guide: None,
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
        // (Where a fill has faded there's nothing to hide thread under.)
        ground: (params.fade == 0.0).then(|| area.clone()),
        notes: Vec::new(),
    }
}
