//! One object's stitches: its settings resolved against the cloth, and
//! the generator for its kind of stitch called.

use crate::geom::{Area, FLATTEN_TOLERANCE, Flat, Point, Rect, Segment, polyline, pt};
use crate::model::defaults::{
    AUTO_SATIN_WIDEST, BLANKET_SPACING, BLANKET_WIDTH, BORDER_LENGTH, CONTOUR_SPACING, CROSS_CELL, LETTERS_LENGTH,
    LETTERS_SHORTEST, LETTERS_TOUCH, LINES_TOUCH, MIN_LENGTH, MIN_SPACING, MOTIF_SIZE, RIPPLE_SPACING, SASHIKO_SIZE,
    SATIN_SPLIT, UNDERLAY_INSET, UNDERLAY_INSET_MOST, UNDERLAY_LENGTH, UNDERLAY_SPACING, UNDERLAY_SPACING_LEAST,
    UNDERLAY_SPACING_MOST,
};
use crate::model::{
    Color, CouchingStitch, FabricPreset, FillPattern, FillStitch, FillUnderlay, Image, MotifLayout, Object,
    PhotoStitch, RunStitch, SatinColumn, SatinCorners, SatinStitch, SatinUnderlay, Stitch,
};
use crate::stitch::applique::{AppliqueParams, applique_from};
use crate::stitch::border::border;
use crate::stitch::couching::Laying;
use crate::stitch::fill::{Feather, FillParams, fill, rows as fill_rows, solid};
use crate::stitch::motif::{self, Edge, MotifParams, motif};
use crate::stitch::photo::{self, PhotoError};
use crate::stitch::sashiko::{self, SashikoParams};
use crate::stitch::satin::{
    Rails, SPLIT_OVER, SatinParams, enters_anywhere, satin, spacing_for_width, underlay_for_width,
};
use crate::stitch::tartan::{TartanParams, tartan};
use crate::stitch::{
    Ends, Group, Joins, Piece, blanket, columns, contour, couching, cross, flow, meander, running, strokes,
};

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

/// How far to one side of a shape's outline is looked at, mm, to tell
/// which side of it the shape is on.
const OUTLINE_PROBE: f64 = 0.05;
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
    sew_as(object, area, cloth, images, false, 0.0)
}

/// An object's stitches (see [`sew`]). `from_brim`: as a cap is sewn
/// (see [`crate::model::Settings::cap_order`]), a fill's rows and its
/// underlay's from the brim up. `shortest`: the shortest stitch the
/// design keeps (see [`crate::model::Settings::min_stitch`]), which a
/// fill's rows turn by (see [`FillParams::shortest`]).
pub(super) fn sew_as(
    object: &Object,
    area: Option<&Area>,
    cloth: &FabricPreset,
    images: &[Image],
    from_brim: bool,
    shortest: f64,
) -> Sewn {
    sew_by_line(object, area, cloth, images, from_brim, shortest)
        .unwrap_or_else(|| sew_whole(object, area, cloth, images, from_brim, shortest))
}

/// Lettering of several lines, sewn a line at a time: all of the first
/// line, what's under its stitches too, then all of the next, as the
/// words read, however the lettering is turned (sewn whole, a fill's
/// underlay went under every line before any was filled, and thread
/// went from a letter to the nearest, in the line over or under it as
/// soon as beside it). None, to be sewn whole: what isn't lettering of
/// several lines, lettering whose parts the person put in an order of
/// their own, and what's sewn in more than one thread or with stops,
/// which a line at a time would have change thread, or stop, at every
/// line.
fn sew_by_line(
    object: &Object,
    area: Option<&Area>,
    cloth: &FabricPreset,
    images: &[Image],
    from_brim: bool,
    shortest: f64,
) -> Option<Sewn> {
    let lettering = object.lettering.as_ref().filter(|_| object.order.is_empty())?;
    let lines = crate::text::by_line(lettering, &object.path);
    if lines.len() < 2 {
        return None;
    }
    let mut all = Sewn::default();
    for line in lines {
        let mut part = object.clone();
        part.path = line;
        // (Of what's left of the object to sew, this line's.)
        let left = area.map(|area| area.intersection(&part.area()));
        if left.as_ref().is_some_and(Area::is_empty) {
            continue;
        }
        let sewn = sew_whole(&part, left.as_ref(), cloth, images, from_brim, shortest);
        if sewn
            .groups
            .iter()
            .any(|group| group.thread.is_some() || group.stop_before)
        {
            return None;
        }
        all.groups.extend(sewn.groups);
        all.ground = match (all.ground.take(), sewn.ground) {
            (Some(so_far), Some(more)) => Some(so_far.union(&more)),
            (so_far, more) => so_far.or(more),
        };
        for note in sewn.notes {
            if !all.notes.contains(&note) {
                all.notes.push(note);
            }
        }
    }
    Some(all)
}

fn sew_whole(
    object: &Object,
    area: Option<&Area>,
    cloth: &FabricPreset,
    images: &[Image],
    from_brim: bool,
    shortest: f64,
) -> Sewn {
    let flat = object.path.flatten(FLATTEN_TOLERANCE);
    let own_area = || area.cloned().unwrap_or_else(|| object.area());
    match &object.stitch {
        Stitch::Run(run) => {
            let begun = begun(&flat, [object.start, object.end]);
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
                let letters = object.letters().map(|l| l.size * l.placement.mean_scale());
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
                (flat.iter().zip(&begun))
                    .map(|(f, at)| match at {
                        Some(at) => run_piece(&begun_near(&f.points, *at), true, run, cloth),
                        None => run_piece(&f.points, f.closed, run, cloth),
                    })
                    .collect()
            };
            Sewn {
                groups: vec![Group::of(pieces)],
                ..Sewn::default()
            }
        }
        Stitch::Satin(s) if s.column == SatinColumn::Auto => {
            sew_auto_satin(&own_area(), s, object, cloth, from_brim, shortest)
        }
        Stitch::Satin(s) => sew_satin(object, s, cloth),
        Stitch::Fill(f) => {
            // (Cut back under what's sewn over it, a feather short of
            // its outline is told which ends of its rows are on the
            // outline: the others go on to the cut.)
            let whole = (area.is_some() && f.feather > 0.0 && !f.outside).then(|| object.area());
            // (A pattern worked into it is laid out from the middle of
            // the whole shape, whatever's cut out of it here.)
            let area = own_area();
            let drawn = f.texture.as_ref().map_or_else(Vec::new, |texture| {
                texture.lines_over(sashiko::middle(&object.area()), area.bounds())
            });
            sew_fill(
                &area,
                whole,
                f,
                &drawn,
                cloth,
                from_brim,
                shortest,
                object.end.is_some(),
            )
        }
        Stitch::Contour(c) => {
            let spacing = c.spacing.unwrap_or(CONTOUR_SPACING).max(MIN_SPACING);
            let length = c.length.unwrap_or(cloth.run_length).max(MIN_LENGTH);
            sew_rings(own_area(), spacing, length, c.spiral, true, [object.end, object.start])
        }
        Stitch::Ripple(r) => {
            let spacing = r.spacing.unwrap_or(RIPPLE_SPACING).max(MIN_SPACING);
            let length = r.length.unwrap_or(cloth.run_length).max(MIN_LENGTH);
            // Open lines hide no thread carried between them.
            sew_rings(own_area(), spacing, length, r.spiral, false, [object.end, object.start])
        }
        Stitch::Meander(m) => {
            let mut params = m.params(cloth.run_length);
            params.spacing = params.spacing.max(MIN_LENGTH);
            params.scale = params.scale.max(MIN_LENGTH);
            params.length = params.length.max(MIN_LENGTH);
            let pieces: Vec<Piece> = meander::meander(&own_area(), &params)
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
        Stitch::Flow(f) => {
            let area = own_area();
            let params = f.params();
            let made = flow::flow(&area, &params);
            let mut notes = Vec::new();
            if made.pieces.is_empty() {
                notes.push(
                    if !area.is_empty() && params.padding > 0.0 && area.offset(-params.padding).is_empty() {
                        "The edge padding leaves nothing of this shape for a Flow Run: nothing of it is sewn."
                    } else {
                        "This shape is too small for a Flow Run: nothing of it is sewn."
                    }
                    .to_string(),
                );
            } else if made.thinned {
                notes.push(format!(
                    "This Flow Run would be more than {} strokes: they're sewn further apart than its spacing says.",
                    flow::MOST
                ));
            }
            let pieces = (made.pieces.into_iter())
                .map(|points| Piece::top(points, Ends::Reversible))
                .collect();
            Sewn {
                groups: vec![Group {
                    between: Some(made.between),
                    ..Group::of(pieces)
                }],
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
            // Along its lines, where that's how it's sewn: the figure's
            // top outside a shape, and to the left of a line that
            // goes round nothing.
            let rows = if m.outline {
                let whole = object.area();
                let edges: Vec<Edge> = flat
                    .iter()
                    .filter(|line| line.points.len() >= 2)
                    .map(|line| {
                        let (from, to) = (line.points[0], line.points[1]);
                        let way = (to - from).normalized();
                        let beside = from.lerp(to, 0.5) + pt(way.y, -way.x) * OUTLINE_PROBE;
                        Edge {
                            points: line.points.clone(),
                            closed: line.closed,
                            left: !(line.closed && whole.contains(beside)),
                        }
                    })
                    .collect();
                motif::along(&edges, &params)
            } else {
                motif(&own_area(), &params)
            };
            // A bean stitch: each stitch there, back and there again
            // (three times, or five), as a sashiko's is.
            let times = match m.bean {
                5.. => 5,
                2.. => 3,
                _ => 1,
            };
            // (Round a closed line, of an object told where to start
            // or to end: a ring, begun at the place nearest the point,
            // see `plan::reach`. With neither it's as it was.)
            let told = m.outline && (object.start.is_some() || object.end.is_some());
            let pieces = (rows.into_iter())
                .map(|row| {
                    let round = told && row.len() > 3 && row[0].distance(row[row.len() - 1]) < 1e-6;
                    Piece::top(
                        running::bean(&row, times),
                        if round { Ends::Ring } else { Ends::Reversible },
                    )
                })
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
                one_way: t.one_way,
                shortest: shortest.max(0.0),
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
                        between: None,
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
            // (Told where to start or to end, an open line is sewn from
            // whichever end takes less going over it to get there: its
            // prongs are the same sewn either way.)
            let told = object.start.is_some() || object.end.is_some();
            let pieces = (flat.iter().zip(begun(&flat, [object.start, object.end])))
                .map(|(f, at)| {
                    // Round a closed outline the prongs point inward:
                    // to the right when it runs clockwise.
                    let inward_is_left = f.closed && polyline::signed_area(&f.points) < 0.0;
                    let line = match (f.closed, at) {
                        (true, Some(at)) => begun_near(&f.points, at),
                        (true, None) => polyline::closed(&f.points),
                        (false, _) => f.points.clone(),
                    };
                    Piece::top(
                        blanket::blanket(&line, spacing, width, inward_is_left != b.flip),
                        if told && !f.closed {
                            Ends::Reversible
                        } else {
                            Ends::Fixed
                        },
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
            let params = AppliqueParams {
                run_length: cloth.run_length,
                width: a.cover(),
                spacing: a.spacing.unwrap_or(cloth.satin_spacing).max(MIN_SPACING),
                pull: cloth.satin_pull,
                underlay: a.underlay.unwrap_or(true),
                shift: a.shift(),
            };
            Sewn {
                groups: applique_from(&area, &params, object.start, object.end),
                ..Sewn::default()
            }
        }
        Stitch::Photo(p) => sew_photo(object, p, images),
        Stitch::Border(b) => {
            // Each line of the path on its own, begun where the rule
            // has it begin: away from the corners.
            let most = b.length.unwrap_or(BORDER_LENGTH);
            let told = object.start.is_some() || object.end.is_some();
            let pieces = object
                .path
                .flatten(BORDER_TOLERANCE)
                .iter()
                .map(|f| {
                    if f.closed {
                        let round = border(&polyline::closed(&f.points), most, b.passes);
                        if told { border_ring(round) } else { (round, Ends::Fixed) }
                    } else {
                        (border(&f.points, most, b.passes), Ends::Fixed)
                    }
                })
                .filter(|(line, _)| line.len() >= 2)
                .map(|(line, ends)| Piece::top(line, ends))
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
            // (In a band along the outline, where that's how it's
            // sewn: what's within that of the shape's edge.)
            let over = match s.band {
                Some(band) => {
                    let area = own_area();
                    area.difference(&area.offset(-band.max(MIN_LENGTH)))
                }
                None => own_area(),
            };
            let pieces: Vec<Piece> = sashiko::sashiko(&over, &params)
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
        Stitch::Couching(c) => sew_couching(object, c),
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

/// A couched object: a line of yarn along each line of its path, a
/// closed one once round, in the order they're drawn. Each is a group
/// of its own that the machine is stopped before, sewn only as it's
/// written: its triangles point the way it goes. Where the object is
/// to end somewhere, the line that's on is sewn last and towards it
/// (see [`couching::ending_at`]); where it's to start changes nothing.
fn sew_couching(object: &Object, c: &CouchingStitch) -> Sewn {
    let (spacing, width) = (c.spacing_sewn(), c.width_sewn());
    if c.fills(&object.path) {
        return sew_yarn_rows(object, c);
    }
    let mut lines: Vec<(Vec<Point>, bool)> = (object.path.flatten(FLATTEN_TOLERANCE).into_iter())
        .map(|line| {
            // (Closed, a line of two points would go back along itself.)
            let closed = line.closed && line.points.len() >= 3;
            let points = if closed {
                polyline::closed(&line.points)
            } else {
                line.points
            };
            (points, closed)
        })
        .collect();
    if let Some(end) = object.end {
        lines = couching::ending_at(lines, end);
    }
    let groups = (lines.iter())
        .map(|(line, _)| couching::couching(line, spacing, width))
        .filter(|yarn| yarn.len() >= 2)
        .map(|yarn| Group {
            stop_before: true,
            ..Group::of(vec![Piece::top(yarn, Ends::Fixed)])
        })
        .collect();
    Sewn {
        groups,
        ..Sewn::default()
    }
}

/// Yarn laid over what the object's outline encloses, each line of it
/// held down as a line is: a block of its own, the machine stopped
/// before it. Where the yarn ends is the rows' to say: the object's
/// end point isn't read.
fn sew_yarn_rows(object: &Object, c: &CouchingStitch) -> Sewn {
    let how = Laying {
        rows: c.rows,
        center: c.center,
        corner: c.corner,
        back: c.back,
        angle: c.angle.to_radians(),
        guide: (c.guide.as_ref())
            .and_then(|guide| guide.flatten(FLATTEN_TOLERANCE).into_iter().next())
            .map(|line| line.points),
    };
    let yarn = couching::laid(&object.area(), c.width_sewn(), &how);
    let groups = (yarn.lines.iter())
        .map(|line| couching::couching(line, c.spacing_sewn(), c.width_sewn()))
        .filter(|sewn| sewn.len() >= 2)
        .map(|sewn| Group {
            stop_before: true,
            ..Group::of(vec![Piece::top(sewn, Ends::Fixed)])
        })
        .collect();
    Sewn {
        groups,
        ground: None,
        notes: (yarn.bare > 0)
            .then(|| couching::NO_ROOM.to_string())
            .into_iter()
            .collect(),
    }
}

/// Rings following the outline inward, or the one spiral they make.
/// `hides`: whether they're close enough to hide thread carried from
/// one to the next. `told`: where the object is told to end, and to
/// start (since 0.4.1). Told to end, it's sewn from the middle out and
/// ends on its outside ring beside the point, each ring (or each of a
/// spiral's lines) in its turn as [`contour::contour_toward`] and
/// [`contour::spiral_toward`] order them, whatever start is said: it
/// begins in the middle. Told only to start, a spiral is begun on its
/// outside ring beside the point; rings are as they were, the planner
/// beginning each where the needle is.
///
/// Rings that hide thread and aren't simply one inside the next (a
/// shape with a hole, or one that narrows into parts) are sewn the way
/// [`contour::Rings::routed`] takes the needle along them, with no
/// thread across them (since 0.4.1): one length of thread for each part
/// of the shape that rings join, the thread cut from one to the next.
/// Those are the parts an order said by hand puts in order.
fn sew_rings(area: Area, spacing: f64, length: f64, spiral: bool, hides: bool, told: [Option<Point>; 2]) -> Sewn {
    // (Each sewn as it's given, in the order given.)
    let in_turn = |lines: Vec<Vec<Point>>| -> Vec<Group> {
        (lines.into_iter())
            .map(|line| Group::of(vec![Piece::top(line, Ends::Fixed)]))
            .collect()
    };
    let rings = contour::Rings::of(&area, spacing);
    let groups = match (spiral, told) {
        _ if hides && !rings.nested() => vec![Group {
            between: Some(Joins::Close),
            ..Group::of(
                (rings.routed(&area, length, spiral, told[1], told[0]).into_iter())
                    .map(|line| Piece::top(line, Ends::Fixed))
                    .collect(),
            )
        }],
        (true, [Some(end), _]) => in_turn(rings.spiral_toward(length, end)),
        (true, [None, start]) => vec![Group::of(
            (rings.spiral(length, start).into_iter())
                .map(|line| Piece::top(line, Ends::Reversible))
                .collect(),
        )],
        (false, [Some(end), _]) => in_turn(rings.toward(length, end)),
        (false, [None, _]) => (rings.contour(length).into_iter())
            .map(|level| Group::of(level.into_iter().map(|ring| Piece::top(ring, Ends::Ring)).collect()))
            .collect(),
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

/// Where each of an object's lines is begun, of an object told where
/// to start or to end (`told`): the closed line each point is on, or
/// nearest (the first of several as near), at that point; where both
/// are on one line, at the first of the two. None, of a line that's
/// begun where it's drawn from: an open one, and one neither point is
/// on.
fn begun(flat: &[Flat], told: [Option<Point>; 2]) -> Vec<Option<Point>> {
    let mut begun = vec![None; flat.len()];
    for at in told.into_iter().flatten() {
        let mut nearest: Option<(f64, usize)> = None;
        for (k, line) in flat.iter().enumerate() {
            let far = if line.closed {
                polyline::nearest(&polyline::closed(&line.points), at)
            } else {
                polyline::nearest(&line.points, at)
            }
            .map_or(f64::INFINITY, |near| near.distance);
            if nearest.is_none_or(|(least, _)| far < least - 1e-9) {
                nearest = Some((far, k));
            }
        }
        if let Some((_, k)) = nearest
            && flat[k].closed
            && flat[k].points.len() >= 3
            && begun[k].is_none()
        {
            begun[k] = Some(at);
        }
    }
    begun
}

/// A corner of a closed line this near the place it's to begin at, mm,
/// is where it's begun: no point is made right beside it.
const AT_CORNER: f64 = 0.1;

/// A closed line begun at the place on it nearest `at`, and written
/// with that place again at its end.
fn begun_near(ring: &[Point], at: Point) -> Vec<Point> {
    polyline::closed(&polyline::begun_near(ring, at, AT_CORNER))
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

/// How far inside an edge underlay runs: as asked, within what may be,
/// or `usual`.
fn inset(asked: Option<f64>, usual: f64) -> f64 {
    asked.map_or(usual, |inset| inset.clamp(0.0, UNDERLAY_INSET_MOST))
}

/// How far apart an underlay's rows, or its zigzag's points, are: as
/// asked, within what may be, or `usual`.
fn underlay_gap(asked: Option<f64>, usual: f64) -> f64 {
    asked.map_or(usual, |gap| gap.clamp(UNDERLAY_SPACING_LEAST, UNDERLAY_SPACING_MOST))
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
        underlay_inset: inset(s.underlay_inset, UNDERLAY_INSET),
        underlay_spacing: underlay_gap(s.underlay_spacing, UNDERLAY_SPACING),
        pull: s.pull.unwrap_or(cloth.satin_pull).max(0.0),
        split: s.split.unwrap_or(SATIN_SPLIT).max(0.0),
        split_from: 0.0,
        underlay_longest: 0.0,
        short_stitches: s.short_stitches.unwrap_or(true),
        lean: s.lean,
        even: s.even && s.spacing_at.is_none(),
        spacing_at: s.measured_at(),
        square: s.square,
        pattern: s.pattern,
        pattern_length: s.figure_length(width),
        pattern_margin: s.figure_margin(width),
        pattern_flip: s.pattern_flip,
    }
}

/// The columns a satin object is sewn as: one for each stretch between
/// sharp corners, where its corners aren't left to turn (see
/// [`crate::model::SatinCorners`]).
pub fn satin_rails(object: &Object, s: &SatinStitch) -> Result<Vec<Rails>, String> {
    let flat = object.path.flatten(FLATTEN_TOLERANCE);
    match s.column {
        SatinColumn::Centerline => {
            if s.width <= 0.0 {
                return Err("A satin needs a width.".into());
            }
            // (A ring that's one column is begun, and so ended, at the
            // place on it nearest where the object is told to end, or
            // else to start.)
            let begun = begun(&flat, [object.end, object.start]);
            Ok((flat.iter().zip(begun))
                .flat_map(|(f, at)| {
                    let legs = Rails::legs(&f.points, f.closed, s.width, s.corners);
                    let one_ring = |legs: &[Rails]| matches!(legs, [ring] if ring.closed);
                    match at {
                        Some(at) if one_ring(&legs) => {
                            let turned = begun_near(&f.points, at);
                            let again = Rails::legs(&turned[..turned.len() - 1], true, s.width, s.corners);
                            if one_ring(&again) { again } else { legs }
                        }
                        _ => legs,
                    }
                })
                .collect())
        }
        SatinColumn::Rails => {
            let [a, b, ..] = &flat[..] else {
                return Err("A satin between rails needs two lines: its two sides.".into());
            };
            // (Any lines after the two sides are rungs across them.)
            let rungs: Vec<Vec<Point>> = flat[2..].iter().map(|f| f.points.clone()).collect();
            Rails::from_pair(&a.points, &b.points, a.closed && b.closed)
                .map(|r| r.with_rungs(&rungs).cornered(s.corners))
                .ok_or_else(|| "A satin between rails needs two lines: its two sides.".into())
        }
        SatinColumn::Auto => auto_rails(&object.area(), s),
    }
}

/// The columns found in a shape, when it's one that satin suits: cut
/// at its joins, where they're set by hand.
fn auto_rails(area: &Area, s: &SatinStitch) -> Result<Vec<Rails>, String> {
    let corners = s.corners;
    // (Divided at their corners, the two straightest of three strokes
    // that meet are always one column, with a corner to divide.)
    let found = match corners {
        SatinCorners::Divided => columns::columns_to_divide(area, &s.joins_at()),
        _ => columns::columns_joined(area, &s.joins_at()),
    };
    if found.rails.is_empty() {
        Err("No satin columns were found in this shape".into())
    } else if found.widest > AUTO_SATIN_WIDEST {
        Err(format!(
            "This shape is too wide for satin columns ({:.0} mm across at its widest)",
            found.widest
        ))
    } else {
        // (Divided, they're looked at together: what's cut off one may
        // be the end of another.)
        Ok(match corners {
            SatinCorners::Divided => crate::stitch::satin::divided(&found.rails),
            _ => found.rails.iter().flat_map(|r| r.cornered(corners)).collect(),
        })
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
                column: enters_anywhere(r, &params).then(|| Box::new((r.clone(), params))),
                rows: None,
            }
        })
        .collect()
}

/// A shape's strokes as satin columns; a shape that has none, or is too
/// wide for them, as a fill (and a note says so).
fn sew_auto_satin(
    area: &Area,
    s: &SatinStitch,
    object: &Object,
    cloth: &FabricPreset,
    from_brim: bool,
    shortest: f64,
) -> Sewn {
    match auto_rails(area, s) {
        Ok(rails) => Sewn {
            groups: satin_groups(&rails, s, object.thread, cloth),
            ground: Some(area.clone()),
            notes: Vec::new(),
        },
        Err(why) => {
            let plain = FillStitch::default();
            let mut sewn = sew_fill(
                area,
                None,
                &plain,
                &[],
                cloth,
                from_brim,
                shortest,
                object.end.is_some(),
            );
            sewn.notes.push(format!("{why}: it's sewn as a fill."));
            sewn
        }
    }
}

fn sew_satin(object: &Object, s: &SatinStitch, cloth: &FabricPreset) -> Sewn {
    match satin_rails(object, s) {
        Ok(rails) => Sewn {
            groups: satin_groups(&rails, s, object.thread, cloth),
            ..Sewn::default()
        },
        Err(note) => Sewn {
            notes: vec![note],
            ..Sewn::default()
        },
    }
}

/// Columns sewn: in the object's `own` thread, or, of a satin in
/// several threads, a strip of every column in each.
fn satin_groups(rails: &[Rails], s: &SatinStitch, own: Color, cloth: &FabricPreset) -> Vec<Group> {
    let threads = s.threads(own);
    if threads.len() == 1 {
        return vec![Group::of(satin_pieces(rails, s, cloth))];
    }
    let share = 1.0 / threads.len() as f64;
    (threads.iter().enumerate())
        .map(|(k, &thread)| {
            let strips: Vec<Rails> = (rails.iter())
                .filter_map(|r| r.strip(k as f64 * share, (k + 1) as f64 * share))
                .collect();
            // (Side by side, each strip is sewn from end to end.)
            let mut pieces = satin_pieces(&strips, s, cloth);
            for piece in &mut pieces {
                piece.column = None;
            }
            Group {
                thread: (k > 0).then_some(thread),
                ..Group::of(pieces)
            }
        })
        .collect()
}

/// A fill's sections of rows as a cap is sewn: each from its row
/// nearest the brim (the bottom of the design) to the one furthest from
/// it, so the cloth is pushed away from the brim and not into a pucker
/// against it, and the lowest first where there's nothing to say which.
/// `angle`: the way the rows run, radians. They're made from one side
/// of the area to the other, down the cloth unless the angle turns them
/// right over; rows that stand upright, neither side nearer the brim,
/// are sewn the last first.
fn rows_from_brim(mut sections: Vec<Piece>, angle: f64) -> Vec<Piece> {
    let upward = angle.cos() < -1e-9;
    if !upward {
        sections.reverse();
    }
    for section in &mut sections {
        if !upward {
            section.points.reverse();
        }
        section.ends = Ends::Fixed;
    }
    sections
}

/// `from_brim`: its rows and its underlay's are sewn from the brim up
/// (see [`rows_from_brim`]). `shortest`: the shortest stitch that's
/// kept, which its rows turn by. `drawn`: the lines of a pattern worked
/// into it, where they are on the cloth. `whole`: its whole outline,
/// where `area` is what's left of it under what's sewn over it and its
/// rows' ends are feathered short of the outline (see
/// [`FillParams::own`]). `ends`: the object is told where to end, and
/// each section of its rows can be sewn to end there (see
/// [`crate::stitch::fill::Rows`]): not of a fill that fades, which
/// hides no thread carried under it, nor of one sewn from the brim,
/// whose rows have their order.
#[allow(clippy::too_many_arguments)]
fn sew_fill(
    area: &Area,
    whole: Option<Area>,
    f: &FillStitch,
    drawn: &[Vec<Point>],
    cloth: &FabricPreset,
    from_brim: bool,
    shortest: f64,
    ends: bool,
) -> Sewn {
    let mut notes = Vec::new();
    if f.turning {
        match sew_turning(area, f, cloth) {
            Some(sewn) => return sewn,
            None => notes.push(
                "This shape has no one way through it for a fill's rows to turn with: it's filled in straight rows."
                    .to_string(),
            ),
        }
    }
    let (spacing, length) = (
        f.spacing.unwrap_or(cloth.fill_spacing).max(MIN_SPACING),
        f.length_on(cloth).max(MIN_LENGTH),
    );
    let params = FillParams {
        angle: f.angle.to_radians(),
        spacing,
        length,
        pull: f.pull.unwrap_or(cloth.fill_pull).max(0.0),
        inset: 0.0,
        stagger: f.stagger_rows(spacing, length),
        pattern: f.pattern,
        fade: (f.fade / 100.0).clamp(-1.0, 1.0),
        guide: f
            .guide
            .as_ref()
            .and_then(|guide| guide.flatten(FLATTEN_TOLERANCE).into_iter().next())
            .map(|line| line.points),
        shortest: shortest.max(0.0),
        texture: drawn.to_vec(),
        randomness: (f.randomness / 100.0).clamp(0.0, 1.0),
        feather: Feather {
            depth: f.feather.clamp(0.0, FillStitch::FEATHER_MOST),
            start: f.edges.sides().0,
            end: f.edges.sides().1,
            outside: f.outside,
        },
        grid: None,
        own: whole,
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
    // What every row covers: where the rows' ends are feathered short
    // of the outline, less than the area. What's under the fill is kept
    // to it, and nothing shows between the ragged ends.
    let covered = solid(area, &params);
    let mut groups = Vec::new();
    if underlay.edge {
        let rings = covered.offset(-inset(f.underlay_inset, EDGE_WALK_INSET));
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
            spacing: underlay_gap(f.underlay_spacing, cloth.fill_underlay_spacing),
            length: UNDERLAY_LENGTH.max(params.length),
            pull: 0.0,
            inset: inset(f.underlay_inset, UNDERLAY_INSET),
            stagger: 2,
            pattern: FillPattern::Plain,
            fade: 0.0,
            guide: None,
            shortest: shortest.max(0.0),
            texture: Vec::new(),
            randomness: 0.0,
            feather: Feather::default(),
            grid: None,
            own: None,
        };
        let rows: Vec<Piece> = fill(&covered, &under)
            .into_iter()
            .map(|s| Piece::underlay(s, Ends::Reversible))
            .collect();
        groups.push(Group::of(if from_brim {
            rows_from_brim(rows, under.angle)
        } else {
            rows
        }));
    }
    let mut rows: Vec<Piece> = fill(area, &params)
        .into_iter()
        .map(|s| Piece::top(s, Ends::Reversible))
        .collect();
    if ends && !from_brim && params.fade == 0.0 {
        let again = fill_rows(area, &params);
        if again.len() == rows.len() {
            for (piece, section) in rows.iter_mut().zip(again) {
                piece.rows = Some(Box::new(section));
            }
        }
    }
    groups.push(Group::of(if from_brim { rows_from_brim(rows, heading) } else { rows }));
    groups.retain(|g| !g.pieces.is_empty());
    Sewn {
        groups,
        // (Where a fill has faded there's nothing to hide thread under,
        // nor is there under ragged ends.)
        ground: (params.fade == 0.0).then_some(covered),
        notes,
    }
}

/// A fill whose rows turn with the shape: each way through it a column
/// sewn across, in stitches of the fill's length. None, of a shape with
/// no way through it.
/// A border round a shape, of an object told where to start or to end:
/// gone round to the hole it began at, where it stops short of it, so
/// it's a ring that can be begun at any place on it (see
/// [`super::reach`]). As it is, where it doesn't come round to where it
/// began.
fn border_ring(mut round: Vec<Point>) -> (Vec<Point>, Ends) {
    let same = |a: Point, b: Point| a.distance(b) < 1e-6;
    let Some(holes) = (1..round.len()).find(|i| same(round[*i], round[0])) else {
        return (round, Ends::Fixed);
    };
    for _ in 0..holes {
        if same(round[round.len() - 1], round[0]) {
            break;
        }
        round.push(round[round.len() % holes]);
    }
    if round.len() > 3 && same(round[round.len() - 1], round[0]) {
        (round, Ends::Ring)
    } else {
        (round, Ends::Fixed)
    }
}

fn sew_turning(area: &Area, f: &FillStitch, cloth: &FabricPreset) -> Option<Sewn> {
    let rails = columns::columns(area).rails;
    if rails.is_empty() {
        return None;
    }
    let length = f.length.unwrap_or(cloth.fill_length).max(MIN_LENGTH);
    let underlay = f.underlay.unwrap_or(FillUnderlay {
        edge: cloth.fill_edge_walk,
        rows: true,
    });
    let params = SatinParams {
        spacing: f.spacing.unwrap_or(cloth.fill_spacing).max(MIN_SPACING),
        underlay: SatinUnderlay {
            center: false,
            edge: underlay.edge,
            zigzag: underlay.rows,
        },
        underlay_inset: inset(f.underlay_inset, UNDERLAY_INSET),
        // (Rows that turn with the shape have a zigzag under them for
        // rows: as far apart as the rows are asked to be.)
        underlay_spacing: underlay_gap(f.underlay_spacing, UNDERLAY_SPACING),
        pull: f.pull.unwrap_or(cloth.fill_pull).max(0.0),
        // (So that no part of a stitch is longer than the fill's: sewn
        // in parts from a length whose longest part would be.)
        split: length,
        split_from: length / SPLIT_OVER,
        // The underlay's stitches across a wide column, no longer than
        // the top's.
        underlay_longest: UNDERLAY_LENGTH.max(length),
        // (Rows that fan round a bend are all sewn to its inside: there
        // are stitches enough in each to keep them from piling up.)
        short_stitches: true,
        ..SatinParams::default()
    };
    let sewn = |r: &Rails, from_end: bool| -> (Vec<Point>, usize) {
        let made = satin(r, &params, from_end);
        (made.points, made.underlay)
    };
    let pieces: Vec<Piece> = (rails.iter())
        .map(|r| {
            let (points, underlay) = sewn(r, false);
            let ends = if r.closed {
                Ends::Fixed
            } else {
                Ends::Flipped(sewn(r, true).0)
            };
            Piece {
                points,
                underlay,
                ends,
                column: None,
                rows: None,
            }
        })
        .collect();
    Some(Sewn {
        groups: vec![Group::of(pieces)],
        ground: Some(area.clone()),
        notes: Vec::new(),
    })
}
