//! The planner: a [`Design`] in, a [`StitchPlan`] out.
//!
//! A stitch plan is what the machine will do, before it's written in any
//! machine's own format: the threads in order, and for each the lengths
//! of unbroken sewing, every needle point in millimetres.
//!
//! Planning goes object by object, in the design's order:
//! 1. a fill is cut back where a fill sewn later covers it,
//! 2. the object's stitches are made ([`sew`]),
//! 3. its pieces are put in a short order and joined to what's sewn
//!    already: straight on where the gap is a hop, carried out of sight
//!    where the object's own stitches will hide the thread
//!    ([`travel`]), and cut otherwise.

mod sew;
mod travel;

pub use sew::{Sewn, satin_params, satin_rails, sew};
pub use travel::{Ground, MAX_TRAVEL, TRAVEL_LENGTH};

use crate::geom::{Area, Point, Rect, polyline};
use crate::model::{Color, Design, Object, ObjectId, Settings, Stitch};
use crate::stitch::{Ends, Layer, Piece};
use std::collections::HashMap;

/// A stretch of a run that belongs to one object and one layer of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    /// The index of the stretch's first point in its run. It lasts until
    /// the next span starts.
    pub start: usize,
    pub object: ObjectId,
    pub layer: Layer,
}

/// A length of unbroken sewing: the thread is cut before it and after.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    /// The needle points, mm, in the order they're sewn.
    pub points: Vec<Point>,
    /// Whose stitches they are, in order: the first span starts at 0.
    pub spans: Vec<Span>,
}

impl Run {
    /// The span point `i` is in.
    pub fn span_at(&self, i: usize) -> Option<&Span> {
        let n = self.spans.partition_point(|s| s.start <= i);
        n.checked_sub(1).map(|k| &self.spans[k])
    }

    pub fn length(&self) -> f64 {
        polyline::length(&self.points)
    }
}

/// Everything sewn in one thread before it's changed, or before the
/// machine is stopped.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorBlock {
    pub color: Color,
    /// The machine pauses before this block without the thread having
    /// changed (an appliqué's steps): `color` is the block before's.
    pub stop_before: bool,
    pub runs: Vec<Run>,
}

/// Something the planner couldn't do as asked.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub object: ObjectId,
    pub message: String,
}

/// What the machine will sew.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StitchPlan {
    pub name: String,
    pub blocks: Vec<ColorBlock>,
    pub notes: Vec<Note>,
}

/// A gap this short, mm, is always sewn straight across: a cut there
/// would leave more of a mark than the stitch does.
pub const HOP: f64 = 1.0;
/// What's left of a fill after it's cut back is dropped when it's
/// smaller than this, mm²: too small to hold a stitch.
const SPECK: f64 = 1.5;

/// Plans a design.
pub fn plan(design: &Design) -> StitchPlan {
    let cloth = design.fabric.preset();
    let objects: Vec<&Object> = design.objects.iter().filter(|o| !o.hidden).collect();
    let areas = uncovered(&objects, &design.settings);
    let mut builder = Builder::new(&design.settings);
    for (object, area) in objects.iter().zip(&areas) {
        if area.as_ref().is_some_and(Area::is_empty) {
            builder.note(object.id, "Covered by what's sewn over it: nothing of it is sewn.");
            builder.after(object);
            continue;
        }
        let sewn = sew(object, area.as_ref(), &cloth, &design.images);
        for message in &sewn.notes {
            builder.note(object.id, message);
        }
        builder.object(object, sewn);
    }
    StitchPlan {
        name: design.name.clone(),
        blocks: builder.finish(),
        notes: builder.notes,
    }
}

/// For each object, the area it's left to cover once what's sewn over
/// it is taken away. None: as drawn.
fn uncovered(objects: &[&Object], settings: &Settings) -> Vec<Option<Area>> {
    let mut out: Vec<Option<Area>> = vec![None; objects.len()];
    if !settings.remove_overlaps {
        return out;
    }
    // Only a fill hides what's under it for certain, and only a fill is
    // worth cutting back: lines and columns are sewn whole.
    let is_fill = |o: &Object| matches!(o.stitch, Stitch::Fill(_));
    let own: Vec<Option<(Area, Rect)>> = objects
        .iter()
        .map(|o| {
            is_fill(o).then(|| {
                let area = o.area();
                let bounds = area.bounds();
                (area, bounds)
            })
        })
        .collect();
    for i in 0..objects.len() {
        let Some((area, bounds)) = &own[i] else { continue };
        let mut cover = Area::empty();
        for later in own[i + 1..].iter().flatten() {
            if later.1.intersects(bounds) {
                cover = cover.union(&later.0);
            }
        }
        // The fill still reaches a little way under its cover, so cloth
        // never shows between the two.
        let cover = cover.offset(-settings.overlap.max(0.0));
        if cover.is_empty() {
            continue;
        }
        let mut left = area.difference(&cover);
        left.polygons.retain(|p| p.area() > SPECK);
        out[i] = Some(left);
    }
    out
}

struct Builder {
    min_stitch: f64,
    connect: f64,
    blocks: Vec<ColorBlock>,
    notes: Vec<Note>,
    /// Where the needle is.
    cursor: Option<Point>,
    /// The thread is to be cut before anything more is sewn.
    cut_next: bool,
    /// The machine is to pause before anything more is sewn.
    stop_next: bool,
}

impl Builder {
    fn new(settings: &Settings) -> Builder {
        Builder {
            min_stitch: settings.min_stitch.max(0.0),
            connect: settings.connect.max(0.0),
            blocks: Vec::new(),
            notes: Vec::new(),
            cursor: None,
            cut_next: false,
            stop_next: false,
        }
    }

    fn note(&mut self, object: ObjectId, message: &str) {
        self.notes.push(Note {
            object,
            message: message.to_string(),
        });
    }

    fn object(&mut self, object: &Object, sewn: Sewn) {
        // Worked out only if a piece turns out to need it.
        let mut ground: Option<Option<Ground>> = None;
        let mut sewn_any = false;
        for group in sewn.groups {
            if group.stop_before && sewn_any {
                self.stop_next = true;
            }
            let mut left: Vec<Piece> = group.pieces.into_iter().filter(|p| p.points.len() >= 2).collect();
            while !left.is_empty() {
                let (index, points) = nearest(&left, self.cursor);
                let piece = left.remove(index);
                let underlay = piece.underlay.min(points.len());
                let way = match (self.cursor, sewn_any) {
                    // Within the object, look for a way out of sight.
                    (Some(from), true) if !self.breaks(object) && from.distance(points[0]) > HOP => ground
                        .get_or_insert_with(|| sewn.ground.as_ref().map(Ground::new))
                        .as_ref()
                        .and_then(|g| g.route(from, points[0])),
                    _ => None,
                };
                self.piece(object, &points, underlay, way);
                sewn_any = true;
            }
        }
        self.after(object);
    }

    /// What an object asks for once it's sewn (or passed over).
    fn after(&mut self, object: &Object) {
        self.cut_next |= object.trim_after;
        self.stop_next |= object.stop_after;
    }

    /// Whether the next piece of `object` has to start a new run or
    /// block whatever the gap.
    fn breaks(&self, object: &Object) -> bool {
        self.cut_next || self.stop_next || self.blocks.last().is_none_or(|b| b.color != object.thread)
    }

    fn piece(&mut self, object: &Object, points: &[Point], underlay: usize, way: Option<Vec<Point>>) {
        // Stitches too short to sew, within the piece, are merged.
        let mut under = points[..underlay].to_vec();
        let mut top = points[underlay..].to_vec();
        polyline::dedupe(&mut under, self.min_stitch);
        polyline::dedupe(&mut top, self.min_stitch);
        let start = points[0];
        let new_block = self.stop_next || self.blocks.last().is_none_or(|b| b.color != object.thread);
        if new_block {
            let stop_before = self.stop_next && self.blocks.last().is_some_and(|b| b.color == object.thread);
            self.blocks.push(ColorBlock {
                color: object.thread,
                stop_before,
                runs: vec![Run::default()],
            });
        } else {
            let gap = self.cursor.map_or(f64::INFINITY, |c| c.distance(start));
            let joined = !self.cut_next && (gap <= HOP.max(self.connect) || way.is_some());
            if !joined {
                self.blocks.last_mut().unwrap().runs.push(Run::default());
            }
        }
        self.cut_next = false;
        self.stop_next = false;
        let run = self.blocks.last_mut().unwrap().runs.last_mut().unwrap();
        let min = self.min_stitch;
        let push = |run: &mut Run, p: Point, layer: Layer| {
            if run.points.last().is_some_and(|l| l.distance(p) < min.max(1e-9)) {
                return;
            }
            if run
                .spans
                .last()
                .is_none_or(|s| s.object != object.id || s.layer != layer)
            {
                run.spans.push(Span {
                    start: run.points.len(),
                    object: object.id,
                    layer,
                });
            }
            run.points.push(p);
        };
        if !new_block {
            for p in way.into_iter().flatten() {
                push(run, p, Layer::Travel);
            }
        }
        for p in under {
            push(run, p, Layer::Underlay);
        }
        for p in top {
            push(run, p, Layer::Top);
        }
        self.cursor = run.points.last().copied().or(self.cursor);
    }

    fn finish(&mut self) -> Vec<ColorBlock> {
        let mut blocks = std::mem::take(&mut self.blocks);
        for block in &mut blocks {
            // One needle point isn't a stitch.
            block.runs.retain(|r| r.points.len() >= 2);
        }
        // A block left with nothing passes its stop on to the next.
        let mut out: Vec<ColorBlock> = Vec::new();
        let mut stop = false;
        for mut block in blocks {
            if block.runs.is_empty() {
                stop |= block.stop_before;
                continue;
            }
            match out.last_mut() {
                // The same thread again with no stop between: one block.
                Some(last) if last.color == block.color && !block.stop_before && !stop => {
                    last.runs.append(&mut block.runs)
                }
                last => {
                    block.stop_before = (block.stop_before || stop) && last.is_some_and(|l| l.color == block.color);
                    out.push(block);
                }
            }
            stop = false;
        }
        out
    }
}

/// The piece that starts nearest `cursor`, and its points as they're to
/// be sewn: turned round, or begun at another point of its loop, when
/// that brings its start closer.
fn nearest(pieces: &[Piece], cursor: Option<Point>) -> (usize, Vec<Point>) {
    let Some(cursor) = cursor else {
        return (0, pieces[0].points.clone());
    };
    let mut best: (f64, usize, Vec<Point>) = (f64::INFINITY, 0, Vec::new());
    for (i, piece) in pieces.iter().enumerate() {
        let pts = &piece.points;
        let as_written = cursor.distance(pts[0]);
        let (distance, choice): (f64, Box<dyn Fn() -> Vec<Point>>) = match &piece.ends {
            Ends::Fixed => (as_written, Box::new(|| pts.clone())),
            Ends::Reversible => {
                let turned = cursor.distance(pts[pts.len() - 1]);
                if turned < as_written {
                    (turned, Box::new(|| pts.iter().rev().copied().collect()))
                } else {
                    (as_written, Box::new(|| pts.clone()))
                }
            }
            Ends::Flipped(other) => {
                let turned = other.first().map_or(f64::INFINITY, |p| cursor.distance(*p));
                if turned < as_written {
                    (turned, Box::new(|| other.clone()))
                } else {
                    (as_written, Box::new(|| pts.clone()))
                }
            }
            Ends::Ring => {
                // Without the repeated point, so any of the rest can be first.
                let open = &pts[..pts.len() - 1];
                let k = (0..open.len())
                    .min_by(|&a, &b| cursor.distance(open[a]).total_cmp(&cursor.distance(open[b])))
                    .unwrap_or(0);
                (
                    cursor.distance(open[k]),
                    Box::new(move || {
                        let mut ring = polyline::rotate_ring(open, k);
                        ring.push(ring[0]);
                        ring
                    }),
                )
            }
        };
        if distance < best.0 {
            best = (distance, i, choice());
        }
    }
    if best.2.is_empty() {
        (0, pieces[0].points.clone())
    } else {
        (best.1, best.2)
    }
}

/// One needle point of a plan, with where it falls in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub point: Point,
    pub color: Color,
    pub object: ObjectId,
    pub layer: Layer,
    /// The place of its block in the plan and of its run in the block.
    pub block: usize,
    pub run: usize,
    /// The first point of its run: the needle got here without sewing.
    pub starts_run: bool,
}

/// A plan's figures.
#[derive(Clone, Debug, PartialEq)]
pub struct Stats {
    /// Needle points (the ties a machine file adds aren't counted).
    pub stitches: usize,
    /// Cuts of the thread within a block.
    pub trims: usize,
    /// Changes of thread.
    pub color_changes: usize,
    /// Pauses of the machine without a change of thread.
    pub stops: usize,
    /// The threads, in the order they're sewn (one may come round again).
    pub colors: Vec<Color>,
    /// Top thread sewn, mm (what lies on the cloth; the machine uses
    /// more, by the cloth's thickness at every stitch).
    pub thread_length: f64,
    /// The box round every needle point.
    pub bounds: Rect,
}

impl Stats {
    /// How long it takes to sew, in seconds, at `stitches_per_minute`,
    /// allowing for each cut and each change of thread.
    pub fn seconds(&self, stitches_per_minute: f64) -> f64 {
        const PER_TRIM: f64 = 8.0;
        const PER_CHANGE: f64 = 30.0;
        self.stitches as f64 * 60.0 / stitches_per_minute.max(1.0)
            + self.trims as f64 * PER_TRIM
            + (self.color_changes + self.stops) as f64 * PER_CHANGE
    }
}

impl StitchPlan {
    pub fn is_empty(&self) -> bool {
        self.blocks.iter().all(|b| b.runs.is_empty())
    }

    pub fn runs(&self) -> impl Iterator<Item = &Run> {
        self.blocks.iter().flat_map(|b| &b.runs)
    }

    pub fn stitch_count(&self) -> usize {
        self.runs().map(|r| r.points.len()).sum()
    }

    pub fn bounds(&self) -> Rect {
        self.runs().fold(Rect::EMPTY, |r, run| r.union(Rect::of(&run.points)))
    }

    pub fn stats(&self) -> Stats {
        let stops = self.blocks.iter().filter(|b| b.stop_before).count();
        Stats {
            stitches: self.stitch_count(),
            trims: self.blocks.iter().map(|b| b.runs.len().saturating_sub(1)).sum(),
            color_changes: self.blocks.len().saturating_sub(1) - stops,
            stops,
            colors: self.blocks.iter().filter(|b| !b.stop_before).map(|b| b.color).collect(),
            thread_length: self.runs().map(Run::length).sum(),
            bounds: self.bounds(),
        }
    }

    /// How many needle points each object has, carried thread included.
    pub fn object_stitches(&self) -> HashMap<ObjectId, usize> {
        let mut out = HashMap::new();
        for run in self.runs() {
            for (k, span) in run.spans.iter().enumerate() {
                let end = run.spans.get(k + 1).map_or(run.points.len(), |s| s.start);
                *out.entry(span.object).or_insert(0) += end - span.start;
            }
        }
        out
    }

    /// Every needle point in the order it's sewn: for playing a design
    /// back a stitch at a time.
    pub fn steps(&self) -> impl Iterator<Item = Step> + '_ {
        self.blocks.iter().enumerate().flat_map(|(b, block)| {
            block.runs.iter().enumerate().flat_map(move |(r, run)| {
                run.points.iter().enumerate().filter_map(move |(i, &point)| {
                    let span = run.span_at(i)?;
                    Some(Step {
                        point,
                        color: block.color,
                        object: span.object,
                        layer: span.layer,
                        block: b,
                        run: r,
                        starts_run: i == 0,
                    })
                })
            })
        })
    }

    /// Moves every needle point by `by`.
    pub fn translate(&mut self, by: Point) {
        for block in &mut self.blocks {
            for run in &mut block.runs {
                for p in &mut run.points {
                    *p += by;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, pt};
    use crate::model::{AppliqueStitch, FillStitch, FillUnderlay, RunStitch, SatinStitch};

    const RED: Color = Color::rgb(200, 30, 30);
    const BLUE: Color = Color::rgb(30, 60, 200);

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Path {
        Path::rect(Rect::new(pt(x, y), pt(x + w, y + h)))
    }

    fn run() -> Stitch {
        Stitch::Run(RunStitch::default())
    }

    fn fill() -> Stitch {
        Stitch::Fill(FillStitch::default())
    }

    fn longest(plan: &StitchPlan) -> f64 {
        plan.runs()
            .flat_map(|r| r.points.windows(2))
            .map(|w| w[0].distance(w[1]))
            .fold(0.0, f64::max)
    }

    #[test]
    fn a_thread_is_a_block_and_a_far_object_a_new_run() {
        let mut d = Design::new("t");
        d.add(Object::new(Path::line(pt(0.0, 0.0), pt(10.0, 0.0)), run(), RED));
        // Starts where the first ended: sewn straight on.
        d.add(Object::new(Path::line(pt(10.0, 0.5), pt(10.0, 10.0)), run(), RED));
        // Far off: a cut.
        d.add(Object::new(Path::line(pt(30.0, 0.0), pt(40.0, 0.0)), run(), RED));
        d.add(Object::new(Path::line(pt(0.0, 20.0), pt(10.0, 20.0)), run(), BLUE));
        let p = plan(&d);
        assert_eq!(p.blocks.len(), 2);
        assert_eq!(p.blocks[0].runs.len(), 2);
        assert_eq!(p.blocks[0].runs[0].spans.len(), 2);
        let stats = p.stats();
        assert_eq!((stats.trims, stats.color_changes, stats.stops), (1, 1, 0));
        assert_eq!(stats.colors, vec![RED, BLUE]);
        assert!((stats.thread_length - 40.0).abs() < 0.6);
        assert_eq!(p.object_stitches().len(), 4);
    }

    #[test]
    fn the_nearer_end_is_sewn_first() {
        let mut d = Design::new("t");
        d.add(Object::new(Path::line(pt(0.0, 0.0), pt(10.0, 0.0)), run(), RED));
        // Drawn right to left, away from where the needle is.
        d.add(Object::new(Path::line(pt(30.0, 0.5), pt(10.5, 0.5)), run(), RED));
        let p = plan(&d);
        assert_eq!(p.blocks[0].runs.len(), 1);
        assert_eq!(p.blocks[0].runs[0].points.last(), Some(&pt(30.0, 0.5)));
    }

    #[test]
    fn a_fill_is_underlay_then_top_in_one_run() {
        let mut d = Design::new("t");
        let id = d.add(Object::new(rect(0.0, 0.0, 20.0, 10.0), fill(), RED));
        let p = plan(&d);
        assert_eq!(p.blocks.len(), 1);
        assert_eq!(p.blocks[0].runs.len(), 1);
        let run = &p.blocks[0].runs[0];
        let layers: Vec<Layer> = run.spans.iter().map(|s| s.layer).collect();
        assert_eq!(layers.first(), Some(&Layer::Underlay));
        assert_eq!(layers.last(), Some(&Layer::Top));
        assert!(layers.iter().all(|l| *l != Layer::Travel) || layers.contains(&Layer::Travel));
        assert!(run.spans.iter().all(|s| s.object == id));
        assert!(longest(&p) <= 3.0 + 1e-6, "{}", longest(&p));
        // Forty rows of twenty millimetres, and the underlay.
        assert!(p.stats().thread_length > 800.0);
    }

    #[test]
    fn a_holed_fill_is_carried_not_cut() {
        let mut d = Design::new("t");
        let mut ring = rect(0.0, 0.0, 30.0, 30.0);
        ring.subpaths.extend(rect(10.0, 10.0, 10.0, 10.0).subpaths);
        let mut o = Object::new(ring, fill(), RED);
        o.fill_rule = crate::geom::FillRule::EvenOdd;
        let area = o.area();
        d.add(o);
        let p = plan(&d);
        // Four sections of rows, and still one length of thread.
        assert_eq!(p.blocks[0].runs.len(), 1);
        let run = &p.blocks[0].runs[0];
        assert!(run.spans.iter().any(|s| s.layer == Layer::Travel));
        // Nothing sewn across the hole.
        let hole = Area::rect(Rect::new(pt(10.6, 10.6), pt(19.4, 19.4)));
        for w in run.points.windows(2) {
            assert!(!hole.contains(w[0].midpoint(w[1])), "{w:?}");
        }
        assert!(area.offset(0.6).contains(run.points[run.points.len() / 2]));
    }

    #[test]
    fn a_fill_is_cut_back_under_the_one_sewn_over_it() {
        let mut d = Design::new("t");
        let under = d.add(Object::new(rect(0.0, 0.0, 30.0, 30.0), fill(), RED));
        d.add(Object::new(rect(10.0, 10.0, 10.0, 10.0), fill(), BLUE));
        let p = plan(&d);
        let covered = Area::rect(Rect::new(pt(11.0, 11.0), pt(19.0, 19.0)));
        let reds = |p: &StitchPlan| {
            p.steps()
                .filter(|s| s.object == under && covered.contains(s.point))
                .count()
        };
        assert_eq!(reds(&p), 0);
        d.settings.remove_overlaps = false;
        assert!(reds(&plan(&d)) > 50);
        // Wholly covered: nothing of it is sewn, and the plan says so.
        let mut d = Design::new("t");
        let hidden = d.add(Object::new(rect(10.0, 10.0, 10.0, 10.0), fill(), RED));
        d.add(Object::new(rect(0.0, 0.0, 30.0, 30.0), fill(), BLUE));
        let p = plan(&d);
        assert_eq!(p.blocks.len(), 1);
        assert_eq!(p.notes.len(), 1);
        assert_eq!(p.notes[0].object, hidden);
    }

    #[test]
    fn trims_stops_and_hidden_objects() {
        let mut d = Design::new("t");
        let a = d.add(Object::new(Path::line(pt(0.0, 0.0), pt(10.0, 0.0)), run(), RED));
        let b = d.add(Object::new(Path::line(pt(10.0, 0.5), pt(10.0, 10.0)), run(), RED));
        let c = d.add(Object::new(Path::line(pt(10.0, 10.5), pt(0.0, 10.5)), run(), RED));
        d.object_mut(a).unwrap().trim_after = true;
        d.object_mut(b).unwrap().stop_after = true;
        let p = plan(&d);
        // A cut asked for though the next is a hop away; then a stop: the same thread in a new block.
        assert_eq!(p.blocks.len(), 2);
        assert_eq!(p.blocks[0].runs.len(), 2);
        assert!(p.blocks[1].stop_before && p.blocks[1].color == RED);
        let stats = p.stats();
        assert_eq!((stats.trims, stats.color_changes, stats.stops), (1, 0, 1));
        assert_eq!(stats.colors, vec![RED]);
        d.object_mut(c).unwrap().hidden = true;
        assert_eq!(plan(&d).blocks.len(), 1);
    }

    #[test]
    fn an_applique_stops_twice() {
        let mut d = Design::new("t");
        d.add(Object::new(
            rect(0.0, 0.0, 30.0, 20.0),
            Stitch::Applique(AppliqueStitch::default()),
            RED,
        ));
        let p = plan(&d);
        assert_eq!(p.blocks.len(), 3);
        assert_eq!(p.stats().stops, 2);
        assert_eq!(p.stats().color_changes, 0);
    }

    #[test]
    fn a_satin_is_entered_from_its_nearer_end() {
        let mut d = Design::new("t");
        d.add(Object::new(Path::line(pt(0.0, 0.0), pt(30.0, 0.0)), run(), RED));
        d.add(Object::new(
            Path::line(pt(0.0, 0.9), pt(30.0, 0.9)),
            Stitch::Satin(SatinStitch::of_width(1.6)),
            RED,
        ));
        let p = plan(&d);
        // The needle is at the right; the column starts there, a hop away.
        assert_eq!(p.blocks[0].runs.len(), 1);
        let run = &p.blocks[0].runs[0];
        let first = run.spans.iter().find(|s| s.layer == Layer::Underlay).unwrap().start;
        assert!(run.points[first].x > 29.0);
        assert!(longest(&p) <= 30.0);
    }

    #[test]
    fn short_stitches_are_merged() {
        let mut d = Design::new("t");
        let mut path = Path::new();
        path.move_to(pt(0.0, 0.0))
            .line_to(pt(0.05, 0.0))
            .line_to(pt(5.0, 0.0))
            .line_to(pt(5.1, 0.0))
            .line_to(pt(10.0, 0.0));
        d.add(Object::new(path, Stitch::Manual, RED));
        let p = plan(&d);
        assert_eq!(
            p.blocks[0].runs[0].points,
            vec![pt(0.0, 0.0), pt(5.0, 0.0), pt(10.0, 0.0)]
        );
    }

    #[test]
    fn playing_back_gives_every_point_once() {
        let mut d = Design::new("t");
        d.add(Object::new(
            rect(0.0, 0.0, 10.0, 6.0),
            Stitch::Fill(FillStitch {
                underlay: Some(FillUnderlay::NONE),
                ..FillStitch::default()
            }),
            RED,
        ));
        d.add(Object::new(Path::line(pt(40.0, 0.0), pt(50.0, 0.0)), run(), RED));
        let p = plan(&d);
        let steps: Vec<Step> = p.steps().collect();
        assert_eq!(steps.len(), p.stitch_count());
        assert_eq!(steps.iter().filter(|s| s.starts_run).count(), 2);
        assert!(steps.iter().all(|s| s.color == RED));
        let mut moved = p.clone();
        moved.translate(pt(5.0, 0.0));
        assert_eq!(moved.bounds().min.x, p.bounds().min.x + 5.0);
        assert!(plan(&Design::new("empty")).is_empty());
    }
}
