//! The planner: a [`Design`] in, a [`StitchPlan`] out.
//!
//! A stitch plan is what the machine will do, before it's written in any
//! machine's own format: the threads in order, and for each the lengths
//! of unbroken sewing, every needle point in millimetres.
//!
//! Planning goes object by object, in the order the design is sewn in
//! ([`order::sewing`]: the order its objects are listed in, unless its
//! settings group its threads or sew it as a cap is):
//! 1. a fill is cut back where a fill sewn later covers it,
//! 2. the object's stitches are made ([`sew`]),
//! 3. its pieces are put in a short order and joined to what's sewn
//!    already: straight on where the gap is a hop, carried out of sight
//!    where the object's own stitches will hide the thread
//!    (`plan::travel`), and cut otherwise; or, where the design asks
//!    ([`Settings::sew_over_fill`]), sewn over a fill that's there
//!    already.

mod branch;
mod hide;
mod memory;
pub mod order;
mod pick;
mod reach;
mod sew;
mod travel;
mod under;

pub use memory::Memory;
pub use sew::{Sewn, satin_params, satin_rails, sew};
pub use travel::{Ground, MAX_TRAVEL, TRAVEL_LENGTH};

use crate::geom::{Area, Point, Rect, polyline};
use crate::model::{
    After, Carry, Color, Design, Link, NoStitchEdit, Object, ObjectId, SatinCorners, Settings, Spool, Stitch,
    StitchRun, Stitches,
};
use crate::stitch::satin::satin_between;
use crate::stitch::{Ends, Joins, Layer, Piece, running};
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
    /// The thread isn't cut before it after all: the needle is carried
    /// here from where the run before ended, and the thread lies loose
    /// across the cloth between the two, to snip by hand (see
    /// [`Carry::Jump`]). Never said of a block's first run.
    pub carried: bool,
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
    /// Which spool that is, where the design says (see
    /// [`crate::model::Spool`]).
    pub spool: Option<Spool>,
    /// The machine pauses before this block without the thread having
    /// changed (an appliqué's steps): `color` is the block before's.
    pub stop_before: bool,
    /// A stop was asked for before this block (see
    /// [`Object::stop_after`]), whether or not the thread changes
    /// there. Where it doesn't, `stop_before` has the machine make it;
    /// where it does, the machine stops for the other thread anyway,
    /// and this is what's left to say it was asked for.
    pub stop_asked: bool,
    pub runs: Vec<Run>,
}

impl ColorBlock {
    /// How many times the thread is cut within the block: before each
    /// of its runs after the first, but for the ones it's carried to.
    pub fn cuts(&self) -> usize {
        self.runs.iter().skip(1).filter(|run| !run.carried).count()
    }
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

/// How wide a thread lies on the cloth, mm: what every picture of a
/// plan's stitches draws each of them as, so that what's seen between
/// the rows is the cloth that shows there. The app's work area draws
/// its thread this wide, and so does the picture an agent is shown
/// (since 0.3.16; it was 0.3 there, more cloth showing than the person
/// saw), the picture written with a design's files, the worksheet's,
/// the proof's and the placement template's in color.
pub const THREAD_WIDTH: f64 = 0.4;

/// A gap this short, mm, is always sewn straight across: a cut there
/// would leave more of a mark than the stitch does.
pub const HOP: f64 = 1.0;
/// How long the stitches of a run sewn from one object to the next are,
/// mm (see [`Carry::Run`]).
pub const RUN_TO_NEXT: f64 = 2.5;
/// The cloth thread in the open is taken to lie on, where the design
/// doesn't say what color its cloth is.
const CLOTH: Color = Color::rgb(244, 241, 234);
/// How far apart a gap is looked at for what the thread would lie on.
const BLEND_LOOK: f64 = 0.5;
/// How unlike two colors are (ΔE 2000) when one can't be told from the
/// other at a glance, and when one shows on the other in full.
const BLEND_SAME: f64 = 3.0;
const BLEND_OTHER: f64 = 40.0;
/// What's left of a fill after it's cut back is dropped when it's
/// smaller than this, mm²: too small to hold a stitch.
const SPECK: f64 = 1.5;
/// A piece of a fill this near what's sewn over it was cut by it, mm.
const TOUCH: f64 = 0.01;

/// How many stitches each of `ids` takes sewn as `stitch` instead, alone
/// on the design's cloth: a stitch tried out before it's given. None,
/// of one there'd be nothing to sew of that way.
pub fn stitches_as(design: &Design, ids: &[ObjectId], stitch: &Stitch) -> Vec<(ObjectId, usize)> {
    let mut alone = design.clone();
    (ids.iter())
        .filter_map(|id| design.object(*id))
        .map(|object| {
            let sewn = object.resewn(stitch.clone()).map_or(0, |mut tried| {
                (tried.hidden, tried.layer) = (false, None);
                alone.objects = vec![tried];
                plan(&alone).stitch_count()
            });
            (object.id, sewn)
        })
        .collect()
}

/// One part of an object that's sewn in more than one: a length of
/// thread of its own that shows (a column of a satin found in a shape,
/// a line of several, an island of a fill; not what's underlay alone). They're what [`Object::order`] puts
/// in order.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub object: ObjectId,
    /// A place on it, the middle of its thread: where it's named, and
    /// numbered.
    pub at: Point,
    /// Its needle points, without its underlay.
    pub line: Vec<Point>,
}

impl Part {
    /// How far a place is from its thread, mm.
    pub fn far(&self, from: Point) -> f64 {
        polyline::nearest(&self.line, from).map_or(f64::INFINITY, |near| near.distance)
    }
}

/// A place said in [`Object::order`] names the part whose thread is
/// this near it, mm: further than that from any, it names none.
pub const PART_REACH: f64 = 2.0;

/// Plans a design.
pub fn plan(design: &Design) -> StitchPlan {
    planned(design).0
}

/// Plans a design as [`planned`] does, with what was planned of it
/// before kept in `memory`: an object that's as it was, and that the
/// needle comes to as it did, isn't planned again (see [`Memory`]). The
/// plan is the one [`planned`] makes, to a needle point.
pub fn planned_with(design: &Design, memory: &mut Memory) -> (StitchPlan, Vec<Part>) {
    memory.begin();
    let planned = planned_keeping(design, Memory::serves(design).then_some(&mut *memory));
    memory.end();
    planned
}

/// Plans a design, and says the parts of each object sewn in more than
/// one, in the order they're sewn.
pub fn planned(design: &Design) -> (StitchPlan, Vec<Part>) {
    planned_keeping(design, None)
}

fn planned_keeping(design: &Design, mut memory: Option<&mut Memory>) -> (StitchPlan, Vec<Part>) {
    let cloth = design.fabric.preset();
    let objects: Vec<&Object> = order::sewn(design);
    let areas = uncovered(&objects, &design.settings);
    let mut builder = Builder::new(&design.settings);
    builder.cloth = design.view.cloth.unwrap_or(CLOTH);
    for (object, area) in objects.iter().zip(&areas) {
        let Some(memory) = memory.as_deref_mut().filter(|_| Memory::keeps(object)) else {
            builder.one_object(design, &cloth, object, area.as_ref());
            if let Some(memory) = memory.as_deref_mut() {
                memory.planned_anew();
            }
            continue;
        };
        let stands = builder.stands();
        if let Some(came) = memory.find(design, builder.cloth, object, area.as_ref(), &stands) {
            builder.take(came);
            continue;
        }
        let mark = builder.mark();
        builder.one_object(design, &cloth, object, area.as_ref());
        let came = builder.since(&mark);
        memory.keep(design, builder.cloth, object, area.as_ref(), stands, came);
    }
    let sewn = StitchPlan {
        name: design.name.clone(),
        blocks: builder.finish(),
        notes: builder.notes,
    };
    (sewn, builder.parts)
}

/// An object's stitches, to be set by hand: the ones it has already,
/// or as the engine makes them of it in its design now (its lengths of
/// thread, and what each stretch of them is for). They're then given
/// back, changed, with [`Design::set_stitches`].
pub fn stitches_of(design: &Design, id: ObjectId) -> Result<Vec<StitchRun>, NoStitchEdit> {
    design.stitches_editable(id)?;
    if let Some(own) = design.object(id).and_then(Object::own_stitches) {
        return Ok(own.runs.clone());
    }
    stitches_in(&plan(design), design, id)
}

/// As [`stitches_of`], for whoever has the design's stitches planned
/// already (`sewn`: what [`plan`] makes of `design` as it is now), so
/// they needn't be planned again.
pub fn stitches_in(sewn: &StitchPlan, design: &Design, id: ObjectId) -> Result<Vec<StitchRun>, NoStitchEdit> {
    design.stitches_editable(id)?;
    if let Some(own) = design.object(id).and_then(Object::own_stitches) {
        return Ok(own.runs.clone());
    }
    let mut runs: Vec<StitchRun> = Vec::new();
    for run in sewn.blocks.iter().flat_map(|block| &block.runs) {
        // Each stretch of the run that's the object's, unbroken.
        let mut open: Option<StitchRun> = None;
        for (k, span) in run.spans.iter().enumerate() {
            let until = run.spans.get(k + 1).map_or(run.points.len(), |next| next.start);
            if span.object != id {
                runs.extend(open.take());
                continue;
            }
            let sewn = open.get_or_insert_with(StitchRun::default);
            sewn.layers.push((sewn.points.len(), span.layer));
            sewn.points.extend_from_slice(&run.points[span.start..until]);
        }
        runs.extend(open);
    }
    runs.retain(|run| run.points.len() >= 2);
    if runs.is_empty() {
        return Err(NoStitchEdit::NothingSewn);
    }
    Ok(runs)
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
    let kept: Vec<bool> = objects.iter().map(|o| o.keep).collect();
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
        if kept[i] {
            continue;
        }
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
        // Scraps the cover leaves are dropped; a small piece of the
        // fill's own that the cover never reached (the dot of an i) is
        // sewn as drawn.
        if left.polygons.iter().any(|p| p.area() <= SPECK) {
            let reach = cover.offset(TOUCH);
            left.polygons.retain(|p| {
                p.area() > SPECK
                    || Area {
                        polygons: vec![p.clone()],
                    }
                    .intersection(&reach)
                    .is_empty()
            });
        }
        out[i] = Some(left);
    }
    out
}

struct Builder {
    min_stitch: f64,
    connect: f64,
    blend: f64,
    /// The cloth's color, for what thread in the open lies on.
    cloth: Color,
    /// What's been sewn that covers cloth, and in what thread: what
    /// thread sewn across it lies on. (Kept only where gaps are
    /// blended.)
    sewn: Vec<(Rect, Area, Color)>,
    /// Thread that can't get from one piece of an object to the next
    /// out of sight is sewn over a fill that's there already (see
    /// [`Settings::sew_over_fill`]).
    over_fill: bool,
    /// The fills sewn so far, as they're drawn: where such thread may
    /// lie. (Kept only where it's asked for.)
    fills: Vec<(Rect, Area)>,
    blocks: Vec<ColorBlock>,
    notes: Vec<Note>,
    /// The parts of the objects sewn in more than one, as they're sewn.
    parts: Vec<Part>,
    /// Where the needle is.
    cursor: Option<Point>,
    /// The thread is to be cut before anything more is sewn.
    cut_next: bool,
    /// The machine is to pause before anything more is sewn.
    stop_next: bool,
    /// How the object before asked for the thread to get to the next.
    carry_next: Option<Carry>,
}

impl Builder {
    fn new(settings: &Settings) -> Builder {
        Builder {
            min_stitch: settings.min_stitch.max(0.0),
            connect: settings.connect.max(0.0),
            blend: settings.blend.max(0.0),
            cloth: CLOTH,
            sewn: Vec::new(),
            over_fill: settings.sew_over_fill,
            fills: Vec::new(),
            blocks: Vec::new(),
            notes: Vec::new(),
            parts: Vec::new(),
            cursor: None,
            cut_next: false,
            stop_next: false,
            carry_next: None,
        }
    }

    /// One object of a design planned: sewn on to what's sewn already.
    /// `area`: what it's left to cover (see [`uncovered`]).
    fn one_object(
        &mut self,
        design: &Design,
        cloth: &crate::model::FabricPreset,
        object: &Object,
        area: Option<&Area>,
    ) {
        // Stitches set by hand are sewn as they are; stale ones are
        // left aside, and it's said.
        if let Some(stitches) = object.own_stitches() {
            self.as_set(object, stitches);
            return;
        }
        if object.stitches.is_some() {
            self.note(
                object.id,
                "It's been changed since its stitches were set by hand: it's sewn as it's set now, without them.",
            );
        }
        if area.is_some_and(Area::is_empty) {
            self.note(object.id, "Covered by what's sewn over it: nothing of it is sewn.");
            self.after(object);
            return;
        }
        let sewn = sew::sew_as(
            object,
            area,
            cloth,
            &design.images,
            design.settings.cap_order,
            design.settings.min_stitch,
        );
        for message in &sewn.notes {
            self.note(object.id, message);
        }
        self.object(object, sewn);
    }

    fn note(&mut self, object: ObjectId, message: &str) {
        self.notes.push(Note {
            object,
            message: message.to_string(),
        });
    }

    fn object(&mut self, object: &Object, sewn: Sewn) {
        self.cut_next |= object.trim_before;
        // A yarn is laid by hand where each of a couched object's
        // lines starts: the thread is cut and the machine stopped
        // before the first of them too, whatever came before, and
        // nothing is sewn on to it.
        let couched = matches!(object.stitch, Stitch::Couching(_))
            && (sewn.groups.iter()).any(|group| group.pieces.iter().any(|piece| piece.points.len() >= 2));
        if couched {
            self.cut_next = true;
            self.stop_next = true;
        }
        // Worked out only if a piece turns out to need it.
        let mut ground: Option<Option<Ground>> = None;
        // The fills there already with the object's own cloth, likewise.
        let mut laid: Option<Option<Ground>> = None;
        let mut sewn_any = false;
        let sewable = |p: &Piece| p.points.len() >= 2;
        // Where a lettering says what the thread does between two of
        // its letters: the line between them, and what.
        let gates: Vec<(Point, Point, Link)> = (object.letters().into_iter())
            .flat_map(|lettering| {
                (lettering.links.iter()).filter_map(|link| {
                    let (foot, head) = link.gate?;
                    Some((
                        lettering.placement.apply(foot),
                        lettering.placement.apply(head),
                        link.how,
                    ))
                })
            })
            .collect();
        let last_group = sewn.groups.iter().rposition(|g| g.pieces.iter().any(sewable));
        // A satin's columns lie side by side and one over another's
        // end: thread carried over one that's sewn would lie on it in
        // sight, so what's sewn of it so far is kept, to carry thread
        // only where it won't show.
        let satin = matches!(object.stitch, Stitch::Satin(_));
        // (A fill whose rows turn with its shape is columns made whole,
        // as a satin's are, and ends as they do: see `under`. It
        // begins as a fill does, the thread led in over its cloth.)
        let columns = satin || matches!(&object.stitch, Stitch::Fill(fill) if fill.turning);
        // (How many threads it's in, a strip of every column in each.)
        let strips = match &object.stitch {
            Stitch::Satin(satin) => satin.threads(object.thread).len(),
            _ => 1,
        };
        // How its lines get to where it's told to start, or to end, of
        // a kind that's sewn along lines of its own (see `reach`).
        let reach = reach::of(&object.stitch).filter(|_| object.start.is_some() || object.end.is_some());
        let mut done: Vec<Lid> = Vec::new();
        let crosses = |from: Point, to: Point| {
            (gates.iter()).any(|(foot, head, _)| crate::geom::segment_intersection(from, to, *foot, *head).is_some())
        };
        // The rows of a fill sewn in more than one part: what thread
        // carried from part to part would lie on in sight (see `hide`).
        let rows = hide::Rows::of(object, &sewn.groups, self.min_stitch);
        for (g, group) in sewn.groups.into_iter().enumerate() {
            if group.stop_before && sewn_any {
                self.stop_next = true;
            }
            let thread = group.thread.unwrap_or(object.thread);
            let said = group.between;
            // A group with cloth of its own carries its thread there.
            let own_ground = group.ground.as_ref().map(Ground::new);
            let mut cloth = Cloth {
                own: own_ground.as_ref(),
                whole: &mut ground,
                area: sewn.ground.as_ref(),
                ways: std::collections::HashMap::new(),
            };
            let mut left: Vec<Piece> = group.pieces.into_iter().filter(sewable).collect();
            // Which of them the object's order names, and where in it:
            // those are sewn one after another as they're named,
            // whatever comes between them.
            let mut named = named(&left, &object.order);
            let parted = left.iter().filter(|piece| shows(piece)).count() > 1;
            // What each of them will cover once it's sewn.
            let mut lids: Vec<Option<Lid>> = left.iter().map(|piece| lid(piece).filter(|_| satin)).collect();
            // A satin's columns that meet one another, each lot of them
            // sewn as one walk over them, with no cut (see `branch`):
            // not where an order of its parts is said by hand, which is
            // kept, each part sewn whole.
            let divided = matches!(&object.stitch, Stitch::Satin(s) if s.corners == SatinCorners::Divided);
            let mut branches: Vec<branch::Branches> = if satin && said.is_none() && named.iter().all(Option::is_none) {
                // (Where it's told to start, and to end: a column one
                // of those is part way along is entered, or left, there.)
                let told: Vec<Point> = [object.start, object.end].into_iter().flatten().collect();
                branch::find(&left, divided, &told)
            } else {
                Vec::new()
            };
            // Each piece's place in the group as it was, which the lots
            // know their columns by.
            let mut origin: Vec<usize> = (0..left.len()).collect();
            let mut kept_lid: Option<Lid> = None;
            // Where the object is to end, the piece that can end
            // nearest there is kept for last and sewn towards it: of
            // those named, only the last of them can be. Where that's
            // one of a lot of columns that meet, the lot is sewn last.
            let mut kept: Option<(Piece, Vec<Point>)> = None;
            // (It's a satin's column made whole, to be sewn as it's
            // written with its top ending where the object is told to.)
            let mut kept_whole = false;
            let mut last_lot: Option<Vec<usize>> = None;
            if let Some(end) = object.end
                && Some(g) == last_group
            {
                let last = named.iter().flatten().max().copied();
                let may: Vec<bool> = named.iter().map(|place| place.is_none() || *place == last).collect();
                // (Of a kind sewn along lines of its own, the one the
                // point is on, and all the way to the point.)
                let (index, points) = match reach {
                    Some(how) => {
                        let index = reach::nearest(&left, end, &may);
                        (index, reach::sewn(&left[index], how, None, Some(end)))
                    }
                    // (Of a kind that covers its shape in rows, the
                    // section of them the point is on.)
                    // (As it was, where that ends near enough.)
                    None => {
                        let nearest = ending_nearest(&left, end, &may);
                        match under::last_of(&left, end, &may) {
                            Some(index) if !under::ends_near(&nearest.1, end) => (index, left[index].points.clone()),
                            _ => nearest,
                        }
                    }
                };
                // (A column of a satin that's made whole, where the
                // point is on it: its top is sewn to end there.)
                let whole = (columns && !branches.iter().any(|lot| lot.partway(end)))
                    .then(|| under::on_top(&left, end, &may, strips))
                    .flatten()
                    .filter(|k| !branches.iter().any(|lot| lot.pieces.contains(&origin[*k])));
                let (index, points) = match whole {
                    Some(k) => (k, left[k].points.clone()),
                    None => (index, points),
                };
                kept_whole = whole.is_some();
                // (A lot of columns the point is part way along one of
                // is the one to end with, whichever column can end
                // nearest it by itself.)
                let lot = (branches.iter().find(|lot| lot.partway(end)))
                    .or_else(|| branches.iter().find(|lot| lot.pieces.contains(&origin[index])));
                if let Some(lot) = lot {
                    last_lot = Some(lot.pieces.clone());
                } else {
                    named.remove(index);
                    origin.remove(index);
                    kept_lid = lids.remove(index);
                    kept = Some((left.remove(index), points));
                }
            }
            // A fill's parts, in the order that keeps the thread
            // carried between them out of sight, where the usual one
            // (the nearest next) would leave some on rows sewn already:
            // not where an order of its parts is said by hand.
            let mut tour = (rows.as_ref())
                .filter(|_| said.is_none() && named.iter().all(Option::is_none))
                .and_then(|rows| {
                    let carried = sewn_any && !self.breaks(thread);
                    let reach = HOP.max(self.connect);
                    hide::tour(rows, g, &left, self.cursor, carried, reach, &mut cloth)
                })
                .map(Vec::into_iter);
            while !left.is_empty() || kept.is_some() {
                // (Each point's layer, of a column sewn in stretches.)
                let mut layers: Option<Vec<Layer>> = None;
                // (The way from the start point to the first needle
                // point, of a satin's column made whole.)
                let mut lead: Option<Vec<Point>> = None;
                // (The way to a fill's part, where their order is set.)
                let mut toured: Option<Option<Vec<Point>>> = None;
                // What's sewn next: a piece, or a lot of columns as
                // one walk, pass by pass.
                let passes: Vec<branch::Sewing> = if left.is_empty() {
                    let (piece, mut points) = kept.take().unwrap();
                    // (The one piece of the object, or the first of it
                    // sewn: from where it's to start, too.)
                    if let (Some(how), Some(start), false) = (reach, object.start, sewn_any) {
                        points = reach::sewn(&piece, how, Some(start), object.end);
                    }
                    // (A section of rows, to end where the object is
                    // told to: see `under`.)
                    let ending = object
                        .end
                        .and_then(|end| under::ending(&piece, &points, end, self.cursor));
                    if let Some((sewn, in_layers)) = ending {
                        (points, layers) = (sewn, Some(in_layers));
                    }
                    // (A satin's column made whole: its top to end there,
                    // and where it's the first thing sewn of an object
                    // told to start on it, the way down its middle to
                    // where its stitches begin.)
                    if kept_whole
                        && let Some((sewn, in_layers)) = object.end.and_then(|end| under::top_ending(&piece, end))
                    {
                        (points, layers) = (sewn, Some(in_layers));
                    }
                    if satin
                        && !sewn_any
                        && let Some(start) = object.start
                        && points.first() == piece.points.first()
                    {
                        lead = under::under_top(&piece, start);
                    }
                    self.one(object, parted, piece, points, kept_lid.take(), layers.take())
                } else {
                    // The first piece of all starts where it's asked to.
                    let from = if sewn_any {
                        self.cursor
                    } else {
                        object.start.or(self.cursor)
                    };
                    let next = named.iter().flatten().min().copied();
                    let mut may: Vec<bool> = named.iter().map(|place| place.is_none() || *place == next).collect();
                    // (The lot to end with waits for all the rest.)
                    if let Some(last) = &last_lot
                        && origin.iter().any(|piece| !last.contains(piece))
                    {
                        for (may, piece) in may.iter_mut().zip(&origin) {
                            *may &= !last.contains(piece);
                        }
                    }
                    let (mut index, mut points) = nearest(&left, from, &may);
                    // (A fill's parts in the order set for them.)
                    if let Some(step) = tour.as_mut().and_then(Iterator::next)
                        && let Some(k) = origin.iter().position(|piece| *piece == step.piece)
                    {
                        (index, points) = (k, left[k].points.clone());
                        if step.turned {
                            points.reverse();
                        }
                        let from = self.cursor.unwrap_or(points[0]);
                        toured = Some((step.way).map(|way| hide::short_of(way, from, points[0], self.min_stitch)));
                    }
                    // Of a kind sewn along lines of its own, the first
                    // of them is the one the start point is on, begun
                    // there (see `reach`).
                    if let (Some(how), Some(start), false) = (reach, object.start, sewn_any) {
                        index = reach::nearest(&left, start, &may);
                        points = reach::sewn(&left[index], how, Some(start), None);
                    }
                    // A satin told to start part way along a column
                    // begins with that column's lot, entered there.
                    if !sewn_any
                        && let Some(start) = object.start
                        && let Some(lot) = branches.iter().find(|lot| lot.partway(start))
                        && let Some(k) = (0..left.len()).find(|k| may[*k] && lot.pieces.contains(&origin[*k]))
                    {
                        (index, points) = (k, left[k].points.clone());
                    } else if satin
                        && !sewn_any
                        && let Some(start) = object.start
                        && let Some(k) = under::on_top(&left, start, &may, 1)
                        && !branches.iter().any(|lot| lot.pieces.contains(&origin[k]))
                    {
                        // (On a column that's made whole: that one, as
                        // it's written, the needle coming down its
                        // middle from the point to where it begins; an
                        // open one, in two parts from the point.)
                        if let Some((sewn, in_layers)) = under::open_from(&left[k], start) {
                            (index, points, layers) = (k, sewn, Some(in_layers));
                        } else if let Some(way) = under::under_top(&left[k], start) {
                            (index, points) = (k, left[k].points.clone());
                            lead = Some(way);
                        }
                    }
                    // A satin's columns lie side by side, and one over
                    // another's end: thread carried over one that's
                    // sewn would lie on it in sight, and is cut
                    // instead. So of the nearest few, each from either
                    // end, the one sewn is the one that takes fewest
                    // cuts, getting to it and on from it: the nearest
                    // end of the nearest may leave the needle where the
                    // only way on is back over the column itself.
                    if satin && (sewn_any || object.start.is_none()) {
                        let reach = HOP.max(self.connect);
                        let mut cuts = |i: usize, points: &[Point]| -> usize {
                            let (first, last) = (points[0], points[points.len() - 1]);
                            let to = match self.cursor {
                                None => 0,
                                Some(_) if self.breaks(thread) => 0,
                                Some(from) if from.distance(first) <= reach || crosses(from, first) => 0,
                                Some(_) if !sewn_any => usize::from(self.carry_next.is_none()),
                                Some(from) => {
                                    let coming: Vec<&Lid> = lids.iter().flatten().chain(&kept_lid).collect();
                                    let sewn_so_far: Vec<&Lid> = done.iter().collect();
                                    let seen = Some((&sewn_so_far[..], &coming[..]));
                                    let way = hidden(&mut cloth, (from, first), seen);
                                    usize::from(way.is_none())
                                }
                            };
                            // Where the piece after it would start.
                            let next = if left.len() > 1 {
                                let others = || named.iter().enumerate().filter(move |(k, _)| *k != i);
                                let rank = others().filter_map(|(_, place)| *place).min();
                                let may: Vec<bool> = (named.iter().enumerate())
                                    .map(|(k, place)| k != i && (place.is_none() || *place == rank))
                                    .collect();
                                Some(nearest(&left, Some(last), &may).1[0])
                            } else {
                                kept.as_ref().map(|(_, points)| points[0])
                            };
                            let on = match next {
                                None => 0,
                                Some(next) if last.distance(next) <= reach || crosses(last, next) => 0,
                                Some(next) => {
                                    let coming: Vec<&Lid> = (lids.iter().enumerate())
                                        .filter(|(k, _)| *k != i)
                                        .filter_map(|(_, lid)| lid.as_ref())
                                        .chain(&kept_lid)
                                        .collect();
                                    let sewn_by_then: Vec<&Lid> = done.iter().chain(&lids[i]).collect();
                                    let seen = Some((&sewn_by_then[..], &coming[..]));
                                    let way = hidden(&mut cloth, (last, next), seen);
                                    usize::from(way.is_none())
                                }
                            };
                            to + on
                        };
                        let mut fewest = cuts(index, &points);
                        let mut untried = may.clone();
                        let (mut i, mut as_near) = (index, points.clone());
                        'tries: for tries in 0..NEAR_TRIES {
                            if fewest == 0 {
                                break;
                            }
                            if tries > 0 {
                                if !untried.iter().any(|untried| *untried) {
                                    break;
                                }
                                (i, as_near) = nearest(&left, from, &untried);
                            }
                            untried[i] = false;
                            let ways = [(tries > 0).then(|| as_near.clone()), other_way(&left[i], &as_near)];
                            for way in ways.into_iter().flatten() {
                                let takes = cuts(i, &way);
                                if takes < fewest {
                                    (fewest, index, points) = (takes, i, way);
                                    layers = None;
                                    if fewest == 0 {
                                        break 'tries;
                                    }
                                }
                            }
                            // Neither end will do: a column that
                            // another meets part way along is sewn in
                            // stretches, entered where the needle is
                            // and left where the other begins, as it's
                            // sewn by hand (a bar in two halves, from
                            // where the stem meets it).
                            let Some(column) = &left[i].column else { continue };
                            let others = (left.iter().enumerate())
                                .filter(|(k, _)| *k != i)
                                .map(|(_, piece)| piece)
                                .chain(kept.as_ref().map(|(piece, _)| piece));
                            for (enter, leave, toward) in meetings(&column.0, self.cursor.filter(|_| sewn_any), others)
                            {
                                let sewn = satin_between(&column.0, &column.1, enter, leave, Some(toward));
                                if sewn.len() < 2 {
                                    continue;
                                }
                                let way: Vec<Point> = sewn.iter().map(|(point, _)| *point).collect();
                                let takes = cuts(i, &way);
                                if takes < fewest {
                                    (fewest, index, points) = (takes, i, way);
                                    layers = Some(sewn.iter().map(|(_, layer)| *layer).collect());
                                    if fewest == 0 {
                                        break 'tries;
                                    }
                                }
                            }
                        }
                    }
                    if let Some(lot) = branches.iter().position(|lot| lot.pieces.contains(&origin[index])) {
                        // One of a lot of columns that meet: all of
                        // them, as one walk.
                        let lot = branches.remove(lot);
                        let mut its: Vec<(usize, Piece)> = Vec::new();
                        for k in (0..left.len()).rev() {
                            if lot.pieces.contains(&origin[k]) {
                                named.remove(k);
                                lids.remove(k);
                                its.push((origin.remove(k), left.remove(k)));
                            }
                        }
                        // Entered where the needle is, where that's on
                        // it, or else where the piece chosen begins;
                        // left nearest where what's sewn after it
                        // begins, or where the object is to end.
                        let enter = from.filter(|at| lot.touches(*at)).unwrap_or(points[0]);
                        let after = (lot.nearest(
                            (left.iter())
                                .flat_map(starts)
                                .chain(kept.as_ref().map(|(_, points)| points[0])),
                        ))
                        .or(object.end.filter(|_| Some(g) == last_group));
                        let mut passes = lot.sewn(enter, after, after);
                        // The pieces of a satin divided at its corners
                        // end in points on one another, and which of
                        // them the walk begins and ends at says whether
                        // the needle gets from each to the next out of
                        // sight: where it doesn't, the walk that takes
                        // fewest cuts, of those from each place to each.
                        if divided {
                            let reach = HOP.max(self.connect);
                            let breaks = self.breaks(thread);
                            let cursor = self.cursor.filter(|_| sewn_any);
                            let next: Vec<Point> = (left.iter())
                                .flat_map(starts)
                                .chain(kept.as_ref().map(|(_, points)| points[0]))
                                .collect();
                            let mut cuts = |passes: &[branch::Sewing]| -> usize {
                                let mut cuts = 0;
                                let mut at = cursor;
                                let mut sewn_so_far: Vec<&Lid> = done.iter().collect();
                                for (k, pass) in passes.iter().enumerate() {
                                    let first = pass.points[0];
                                    if let Some(from) = at
                                        && from.distance(first) > reach
                                        && !(k == 0 && (breaks || crosses(from, first)))
                                    {
                                        let coming: Vec<&Lid> = (lids.iter().flatten())
                                            .chain(&kept_lid)
                                            .chain(passes[k..].iter().filter_map(|pass| pass.lid.as_ref()))
                                            .collect();
                                        let seen = Some((&sewn_so_far[..], &coming[..]));
                                        if !pass.led && hidden(&mut cloth, (from, first), seen).is_none() {
                                            cuts += 1;
                                        }
                                    }
                                    at = pass.points.last().copied().or(at);
                                    sewn_so_far.extend(&pass.lid);
                                }
                                let on = at.and_then(|last| {
                                    (next.iter())
                                        .min_by(|a, b| last.distance(**a).total_cmp(&last.distance(**b)))
                                        .map(|next| (last, *next))
                                });
                                if let Some((last, next)) = on
                                    && last.distance(next) > reach
                                    && !crosses(last, next)
                                {
                                    let coming: Vec<&Lid> = lids.iter().flatten().chain(&kept_lid).collect();
                                    let seen = Some((&sewn_so_far[..], &coming[..]));
                                    if hidden(&mut cloth, (last, next), seen).is_none() {
                                        cuts += 1;
                                    }
                                }
                                cuts
                            };
                            let mut fewest = cuts(&passes);
                            if fewest > 0 {
                                let places = lot.places().to_vec();
                                let mut enters = vec![enter];
                                if !from.is_some_and(|at| lot.touches(at)) {
                                    enters.extend(&places);
                                }
                                'walks: for enter in enters {
                                    for leave in [after].into_iter().chain(places.iter().copied().map(Some)) {
                                        let tried = lot.sewn(enter, leave, after);
                                        let takes = cuts(&tried);
                                        if takes < fewest {
                                            (fewest, passes) = (takes, tried);
                                            if fewest == 0 {
                                                break 'walks;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        for k in lot.in_order(&passes) {
                            if let Some((_, piece)) = its.iter().find(|(origin, _)| *origin == k)
                                && parted
                                && shows(piece)
                            {
                                self.part(object, piece);
                            }
                        }
                        passes
                    } else {
                        named.remove(index);
                        origin.remove(index);
                        let (piece, lid) = (left.remove(index), lids.remove(index));
                        self.one(object, parted, piece, points, lid, layers)
                    }
                };
                // What each pass will cover once it's sewn, and whether
                // it's sewn straight on along its column.
                let mut ahead: Vec<Option<Lid>> = Vec::with_capacity(passes.len());
                let mut led: Vec<bool> = Vec::with_capacity(passes.len());
                // (And whether it's sewn after another pass of its walk.)
                let mut follows: Vec<bool> = Vec::with_capacity(passes.len());
                let mut passes: Vec<(Vec<Point>, Vec<Layer>)> = (passes.into_iter())
                    .map(|pass| {
                        ahead.push(pass.lid);
                        led.push(pass.led);
                        follows.push(pass.follows);
                        (pass.points, pass.layers)
                    })
                    .collect();
                // An object that covers its shape begins at its start
                // point: from there to its first stitches under what
                // it's still to sew (see `under`).
                if !sewn_any
                    && let Some(start) = object.start
                    && let Some(first) = passes.first_mut()
                {
                    if let Some(way) = lead.take() {
                        under::lead_in(start, |_| Some(way), first);
                    } else if under::leads(&object.stitch) {
                        under::lead_in(start, |to| cloth.route(start, to), first);
                    }
                }
                for (k, (points, layers)) in passes.into_iter().enumerate() {
                    // What thread carried to it would lie on in sight, and
                    // under: nothing known of an object that isn't a satin.
                    let coming: Vec<&Lid> = (lids.iter().flatten())
                        .chain(&kept_lid)
                        .chain(ahead[k..].iter().flatten())
                        .collect();
                    let sewn_so_far: Vec<&Lid> = done.iter().collect();
                    let seen = satin.then_some((&sewn_so_far[..], &coming[..]));
                    let way = match (self.cursor, sewn_any, said) {
                        // To a fill's part in the order set for them:
                        // by the way found for it, or none (see `hide`).
                        _ if toured.is_some() => toured.take().flatten(),
                        // What the group says of the thread between its
                        // pieces is done, and no way looked for.
                        (Some(_), true, Some(Joins::Cut)) => {
                            self.cut_next = true;
                            None
                        }
                        (Some(from), true, Some(Joins::Close)) => {
                            self.cut_next = from.distance(points[0]) > HOP.max(self.connect);
                            None
                        }
                        (Some(from), true, Some(Joins::Carried(reach))) => {
                            if from.distance(points[0]) <= reach {
                                self.carry_next = Some(Carry::Jump);
                            } else {
                                self.cut_next = true;
                            }
                            None
                        }
                        // Within the object, look for a way out of sight.
                        (Some(from), true, None) if !self.breaks(thread) && from.distance(points[0]) > HOP => {
                            // (A column gone on along, of an object told
                            // where to start or to end, with no cloth
                            // known to it: in stitches down the column.)
                            hidden(&mut cloth, (from, points[0]), seen)
                                .or_else(|| {
                                    led[k].then(|| {
                                        let sewn = running::run(&[from, points[0]], LED_LENGTH);
                                        sewn[1..sewn.len().saturating_sub(1).max(1)].to_vec()
                                    })
                                })
                                // (No way over cloth, since 0.4.1: straight
                                // on where that's under satin still to
                                // come. From one pass of a walk to the
                                // next, the walk's own; to a column sewn
                                // by itself, its own, a stitch's reach.)
                                .or_else(|| {
                                    if follows[k] {
                                        let walk: Vec<&Lid> = ahead[k..].iter().flatten().collect();
                                        under_coming(from, points[0], &walk)
                                    } else {
                                        under_own(from, points[0], ahead[k].as_ref()?)
                                    }
                                })
                        }
                        _ => None,
                    };
                    // From one letter to another the thread does as the
                    // lettering says, where it says: the most that's asked
                    // of the letters it passes.
                    let between = (self.cursor.filter(|_| sewn_any).into_iter())
                        .flat_map(|from| {
                            let to = points[0];
                            (gates.iter())
                                .filter(move |(foot, head, _)| {
                                    crate::geom::segment_intersection(from, to, *foot, *head).is_some()
                                })
                                .map(|(.., how)| *how)
                        })
                        .min_by_key(|how| match how {
                            Link::Trim => 0,
                            Link::Jump => 1,
                            Link::Run => 2,
                        });
                    let way = match between {
                        Some(Link::Trim) => {
                            self.cut_next = true;
                            None
                        }
                        Some(Link::Jump) => {
                            self.carry_next = Some(Carry::Jump);
                            None
                        }
                        Some(Link::Run) => {
                            self.carry_next = Some(Carry::Run);
                            None
                        }
                        None => way,
                    };
                    // No way out of sight, and nothing said: over a fill
                    // that's there already, where that's asked for and
                    // there is one all the way. (A gap short enough to sew
                    // straight across is sewn so.)
                    let way = way.or_else(|| {
                        let from = self
                            .cursor
                            .filter(|_| sewn_any && self.over_fill && between.is_none() && said.is_none())?;
                        if self.breaks(thread) || from.distance(points[0]) <= HOP.max(self.connect) {
                            return None;
                        }
                        laid.get_or_insert_with(|| self.laid(object, sewn.ground.as_ref()))
                            .as_ref()
                            .and_then(|laid| laid.route(from, points[0]))
                            .filter(|way| {
                                seen.is_none_or(|(sewn, coming)| !shows_on(from, way, points[0], sewn, coming))
                            })
                    });
                    drop(coming);
                    drop(sewn_so_far);
                    self.piece(object, thread, &points, &layers, way);
                    done.extend(ahead[k].take());
                    sewn_any = true;
                }
            }
        }
        self.after(object);
        if couched {
            self.yarn_cut();
        }
    }

    /// After a couched object the yarn is cut by hand and the foot
    /// taken off: the thread is cut and the machine stopped before
    /// whatever's sewn next, and nothing is sewn on to that, whatever
    /// the object asks.
    fn yarn_cut(&mut self) {
        self.cut_next = true;
        self.stop_next = true;
        self.carry_next = None;
    }

    /// One piece to be sewn, its `points` as they're to be, said to be
    /// one of the object's parts where it's `parted`: as one pass, each
    /// point in its layer (`layers`, or its underlay's then its top's).
    fn one(
        &mut self,
        object: &Object,
        parted: bool,
        piece: Piece,
        points: Vec<Point>,
        lid: Option<Lid>,
        layers: Option<Vec<Layer>>,
    ) -> Vec<branch::Sewing> {
        if parted && shows(&piece) {
            self.part(object, &piece);
        }
        let underlay = piece.underlay.min(points.len());
        let layers = layers.unwrap_or_else(|| {
            let layer = |i: usize| if i < underlay { Layer::Underlay } else { Layer::Top };
            (0..points.len()).map(layer).collect()
        });
        vec![branch::Sewing {
            points,
            layers,
            lid,
            // (Of no lot of columns.)
            column: 0,
            led: false,
            follows: false,
        }]
    }

    /// An object sewn with the stitches set for it by hand: every run
    /// as it is, the thread cut between one and the next.
    fn as_set(&mut self, object: &Object, stitches: &Stitches) {
        self.cut_next |= object.trim_before;
        // (Each length of a couched object's thread is a line of yarn
        // still: stopped for, as when the engine makes them.)
        let couched = matches!(object.stitch, Stitch::Couching(_));
        let mut sewn_any = false;
        for (k, run) in stitches.runs.iter().enumerate() {
            let sewn: Vec<(Point, Layer)> = run.sewn().collect();
            if sewn.len() < 2 {
                continue;
            }
            self.cut_next |= k > 0;
            if couched {
                self.yarn_cut();
            }
            self.sew_on(object, object.thread, &sewn, None, 0.0);
            sewn_any = true;
        }
        self.after(object);
        if couched && sewn_any {
            self.yarn_cut();
        }
    }

    /// What an object asks for once it's sewn (or passed over).
    fn after(&mut self, object: &Object) {
        self.cut_next |= object.trim_after;
        self.stop_next |= object.stop_after;
        self.carry_next = object.carry_after.clone();
        // Sewn solid: thread sewn over it lies on stitches all the way.
        // (As it's drawn: where a fill was cut back under one sewn
        // later, that one's stitches will be.)
        let solid = match &object.stitch {
            Stitch::Fill(fill) => fill.fade == 0.0,
            Stitch::Contour(_) | Stitch::Tartan(_) => true,
            _ => false,
        };
        if self.blend <= 0.0 && !(self.over_fill && solid) {
            return;
        }
        let Some(area) = object.covered() else { return };
        if self.over_fill && solid {
            self.fills.push((area.bounds(), area.clone()));
        }
        if self.blend > 0.0 {
            self.sewn.push((area.bounds(), area, object.thread));
        }
    }

    /// Where thread may be sewn from one piece of `object` to the next
    /// over what's there already: the fills sewn before it that come
    /// near it, with the cloth its own stitches cover (`own`). None,
    /// with no fill there.
    fn laid(&self, object: &Object, own: Option<&Area>) -> Option<Ground> {
        let near = object.bounds().inflated(TRAVEL_LENGTH);
        let mut under = (self.fills.iter())
            .filter(|(bounds, _)| bounds.intersects(&near))
            .peekable();
        under.peek()?;
        let all = under.fold(own.cloned().unwrap_or_else(Area::empty), |all, (_, fill)| {
            all.union(fill)
        });
        Some(Ground::new(&all))
    }

    /// How far `thread` may be sewn across the gap from `from` to `to`
    /// for the way it blends into what it would lie on: the whole of
    /// the design's `blend` where it can't be told from it, and less
    /// the more it stands out, down to `connect`.
    fn blends(&self, thread: Color, from: Point, to: Point) -> f64 {
        let looks = (from.distance(to) / BLEND_LOOK).ceil().max(1.0) as usize;
        // The most the thread stands out anywhere on the way.
        let mut seen: f64 = 0.0;
        for k in 0..=looks {
            let at = from.lerp(to, k as f64 / looks as f64);
            let under = (self.sewn.iter().rev())
                .find(|(bounds, area, _)| bounds.contains(at) && area.contains(at))
                .map_or(self.cloth, |(_, _, color)| *color);
            seen = seen.max(crate::threads::difference(thread, under));
        }
        let shows = ((seen - BLEND_SAME) / (BLEND_OTHER - BLEND_SAME)).clamp(0.0, 1.0);
        self.connect + (self.blend - self.connect).max(0.0) * (1.0 - shows)
    }

    /// Whether the next piece, in `thread`, has to start a new run or
    /// block whatever the gap.
    fn breaks(&self, thread: Color) -> bool {
        self.cut_next || self.stop_next || self.blocks.last().is_none_or(|b| b.color != thread)
    }

    /// Says a piece of an object sewn in more than one is a part of
    /// it. (Once: a satin in several threads sews each column in each.)
    fn part(&mut self, object: &Object, piece: &Piece) {
        let line = top_of(piece);
        let at = middle_of(line);
        let said = (self.parts.iter().rev())
            .take_while(|part| part.object == object.id)
            .any(|part| part.at.distance(at) < 0.05);
        if !said {
            self.parts.push(Part {
                object: object.id,
                at,
                line: line.to_vec(),
            });
        }
    }

    /// A piece's needle points sewn, each in its layer (`layers`, one
    /// for each point).
    fn piece(&mut self, object: &Object, thread: Color, points: &[Point], layers: &[Layer], way: Option<Vec<Point>>) {
        // Stitches too short to sew, within each stretch of the piece
        // that's all one layer, are merged.
        let mut sewn: Vec<(Point, Layer)> = Vec::with_capacity(points.len());
        let mut from = 0;
        while from < points.len() {
            let layer = layers[from];
            let to = (from..points.len())
                .find(|i| layers[*i] != layer)
                .unwrap_or(points.len());
            let mut stretch = points[from..to].to_vec();
            polyline::dedupe(&mut stretch, self.min_stitch);
            sewn.extend(stretch.into_iter().map(|p| (p, layer)));
            from = to;
        }
        self.sew_on(object, thread, &sewn, way, self.min_stitch);
    }

    /// Needle points sewn on to what's sewn already: in a new block, a
    /// new run, or straight on (by `way`, where there's one out of
    /// sight), as the thread, the gap and what was asked for say.
    /// `least`: the shortest stitch sewn; a point nearer the last is
    /// left out.
    fn sew_on(&mut self, object: &Object, thread: Color, sewn: &[(Point, Layer)], way: Option<Vec<Point>>, least: f64) {
        let start = sewn[0].0;
        // The stitches of a run sewn here from the object before.
        let mut link: Vec<Point> = Vec::new();
        let new_block = self.stop_next || self.blocks.last().is_none_or(|b| b.color != thread);
        if new_block {
            let stop_asked = self.stop_next && !self.blocks.is_empty();
            let stop_before = stop_asked && self.blocks.last().is_some_and(|b| b.color == thread);
            self.blocks.push(ColorBlock {
                color: thread,
                // (A tartan's other stripes aren't the object's thread.)
                spool: object.spool.clone().filter(|_| thread == object.thread),
                stop_before,
                stop_asked,
                runs: vec![Run::default()],
            });
        } else {
            let gap = self.cursor.map_or(f64::INFINITY, |c| c.distance(start));
            let joined = !self.cut_next && (gap <= HOP.max(self.connect) || way.is_some());
            // Too far to sew straight on: as the object before asked,
            // unless it asked for a cut as well.
            let carry = if self.cut_next { None } else { self.carry_next.take() };
            // A way of running stitches through `through`, from where
            // the needle is to where the piece starts.
            let run_through = |from: Point, through: &[Point], length: f64| -> Vec<Point> {
                let mut line = vec![from];
                line.extend(through.iter().copied().filter(|p| p.is_finite()));
                line.push(start);
                let sewn = running::run(&line, length);
                sewn[1..sewn.len().saturating_sub(1).max(1)].to_vec()
            };
            match (joined, carry, self.cursor) {
                (true, ..) => {}
                (false, Some(Carry::Run), Some(from)) => link = run_through(from, &[], RUN_TO_NEXT),
                (false, Some(Carry::Along(way)), Some(from)) => link = run_through(from, &way, RUN_TO_NEXT),
                // Nothing asked: sewn across where the thread blends
                // into what's there, and cut where it would show.
                (false, None, Some(from))
                    if !self.cut_next
                        && self.blend > 0.0
                        && gap <= self.blend
                        && gap <= self.blends(thread, from, start) =>
                {
                    link = run_through(from, &[], RUN_TO_NEXT);
                }
                (false, carry, _) => self.blocks.last_mut().unwrap().runs.push(Run {
                    carried: carry == Some(Carry::Jump),
                    ..Run::default()
                }),
            }
        }
        self.cut_next = false;
        self.stop_next = false;
        self.carry_next = None;
        let run = self.blocks.last_mut().unwrap().runs.last_mut().unwrap();
        let min = least;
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
            for p in way.into_iter().flatten().chain(link) {
                push(run, p, Layer::Travel);
            }
        }
        for &(p, layer) in sewn {
            push(run, p, layer);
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
                stop |= block.stop_asked;
                continue;
            }
            match out.last_mut() {
                // The same thread again with no stop between: one block.
                Some(last) if last.color == block.color && !block.stop_before && !stop => {
                    last.runs.append(&mut block.runs)
                }
                last => {
                    block.stop_asked = (block.stop_asked || stop) && last.is_some();
                    block.stop_before = block.stop_asked && last.is_some_and(|l| l.color == block.color);
                    out.push(block);
                }
            }
            stop = false;
        }
        out
    }
}

/// What a piece covers once it's sewn: the thread of it that shows, and
/// the bounds of that (and a little more).
struct Lid {
    bounds: crate::geom::Rect,
    line: Vec<Point>,
}

/// How near a stitch a place is still under it (or on it), mm: a
/// satin's stitches lie closer to one another than twice this.
const UNDER: f64 = 0.3;
/// The longest stitch from one pass along a satin's column to the next
/// along it, mm (see [`branch::Sewing::led`]).
const LED_LENGTH: f64 = 3.0;
/// How many of the nearest parts of a satin are tried for the one that
/// takes fewest cuts.
const NEAR_TRIES: usize = 4;
/// How much carried thread may lie in sight on a part sewn already, mm:
/// no more than is sewn straight across without asking (see [`HOP`]).
const IN_SIGHT: f64 = HOP;

fn lid(piece: &Piece) -> Option<Lid> {
    shows(piece).then(|| lid_of(top_of(piece).to_vec()))
}

/// What thread that shows covers once it's sewn (`line`, its needle
/// points).
fn lid_of(line: Vec<Point>) -> Lid {
    Lid {
        bounds: polyline::bounds(&line).inflated(UNDER),
        line,
    }
}

/// Whether thread carried from `from` by `way` to `to` would show: more
/// of it than [`IN_SIGHT`] lying on what's `sewn` with nothing of
/// what's still `coming` to be sewn over it.
fn shows_on(from: Point, way: &[Point], to: Point, sewn: &[&Lid], coming: &[&Lid]) -> bool {
    let under = |at: Point, lids: &[&Lid]| {
        (lids.iter()).any(|lid| {
            lid.bounds.contains(at) && polyline::nearest(&lid.line, at).is_some_and(|near| near.distance <= UNDER)
        })
    };
    let mut seen = 0.0;
    let mut last = from;
    for next in way.iter().copied().chain([to]) {
        let length = last.distance(next);
        let looks = (length / 0.5).ceil().max(1.0) as usize;
        for k in 0..looks {
            let at = last.lerp(next, (k as f64 + 0.5) / looks as f64);
            if under(at, sewn) && !under(at, coming) {
                seen += length / looks as f64;
                if seen > IN_SIGHT {
                    return true;
                }
            }
        }
        last = next;
    }
    false
}

/// The cloth thread is carried over within an object: its group's own
/// (`own`) where it has one, or the whole object's (`whole`, worked
/// out from `area` the first time it's needed), and the ways found over
/// it so far, each by the bits of its two ends: a satin asks for the
/// same one more than once, weighing how to go on.
struct Cloth<'a> {
    own: Option<&'a Ground>,
    whole: &'a mut Option<Option<Ground>>,
    area: Option<&'a Area>,
    ways: std::collections::HashMap<[u64; 4], Option<Vec<Point>>>,
}

impl Cloth<'_> {
    fn route(&mut self, from: Point, to: Point) -> Option<Vec<Point>> {
        let key = [from.x.to_bits(), from.y.to_bits(), to.x.to_bits(), to.y.to_bits()];
        if let Some(way) = self.ways.get(&key) {
            return way.clone();
        }
        let area = self.area;
        let ground = (self.own).or_else(|| self.whole.get_or_insert_with(|| area.map(Ground::new)).as_ref());
        let way = ground.and_then(|ground| ground.route(from, to));
        self.ways.insert(key, way.clone());
        way
    }
}

/// The way out of sight from one place to another (`ends`) over an
/// object's cloth. None where there's none, and of a satin (`seen`:
/// what of it is sewn, and what's still to come) where the way would
/// show.
fn hidden(cloth: &mut Cloth, ends: (Point, Point), seen: Option<(&[&Lid], &[&Lid])>) -> Option<Vec<Point>> {
    let (from, to) = ends;
    let way = cloth.route(from, to)?;
    match seen {
        Some((sewn, coming)) if shows_on(from, &way, to, sewn, coming) => None,
        _ => Some(way),
    }
}

/// How long the parts are that the way from one pass of a walk to the
/// next is looked at in, mm: each of them under satin still to come, at
/// its two ends and in its middle.
const UNDER_LOOK: f64 = 0.25;
/// How far to either side of its middle such a way is looked at, mm:
/// its thread has a width.
const WAY_SIDE: f64 = 0.15;
/// How near a stitch still to come each side of such a way is to be for
/// the way to be under it, mm: half a thread's width. Nearer than
/// [`UNDER`], which is for thread among a satin's stitches: this is for
/// thread that may lie along the edge of the satin that's to cover it,
/// half under its first stitch and half out, where it would show.
const HALF_THREAD: f64 = 0.2;

/// The way straight from where one pass of a walk over a satin's
/// columns ends (`from`) to where the next begins (`to`; see
/// [`branch`]), where all of it lies under satin of the walk that's
/// still to be sewn (`coming`: what this pass and those after it
/// cover): the needle points between the two, in stitches of
/// [`LED_LENGTH`] at most. Since 0.4.1, for where no way is found over
/// cloth known to the planner (columns drawn as centerlines have none):
/// an underlay that ends in the middle of its column, half a width from
/// where the top over it begins at the column's edge, is sewn on from as
/// it is in a column sewn whole, under the top's first stitch, and a
/// top that ends at one column's side from where the next column's
/// underlay begins under that column's top. None where any of the way
/// would lie in the open, on bare cloth or on what's sewn already, from
/// its very beginning, where the needle comes up, to its end; or where
/// either side of it would ([`WAY_SIDE`], [`HALF_THREAD`]: a way along
/// the edge of the satin to come, as from one side of a column to the
/// other just before where its next stretch begins): the thread is cut
/// there as before.
fn under_coming(from: Point, to: Point, coming: &[&Lid]) -> Option<Vec<Point>> {
    let far = from.distance(to);
    let under = |at: Point| {
        (coming.iter()).any(|lid| {
            lid.bounds.contains(at) && polyline::nearest(&lid.line, at).is_some_and(|near| near.distance <= HALF_THREAD)
        })
    };
    // (Across the way, a step to one side of it.)
    let aside = if far > 0.0 {
        Point::new(-(to.y - from.y) / far * WAY_SIDE, (to.x - from.x) / far * WAY_SIDE)
    } else {
        Point::new(0.0, 0.0)
    };
    // (A way that begins beside the satin to come shows where the
    // needle comes up, though the rest of it is under.)
    let looks = 2 * (far / UNDER_LOOK).ceil().max(1.0) as usize;
    let hidden = (0..=looks).all(|k| {
        let at = from.lerp(to, k as f64 / looks as f64);
        under(at + aside) && under(at - aside)
    });
    if !hidden {
        return None;
    }
    let sewn = running::run(&[from, to], LED_LENGTH);
    Some(sewn[1..sewn.len().saturating_sub(1).max(1)].to_vec())
}

/// The way straight from where the needle is (`from`) to where a
/// satin's column that's sewn by itself begins (`to`), where the two
/// are no further apart than the column's longest stitch and all of the
/// way lies under the column's own top (`own`; see [`under_coming`]).
/// Since 0.4.1, for columns that meet end to end with no cloth known
/// (an N's strokes drawn as three lines): the one before ends at the
/// side of this one's end, half a width from where its underlay begins
/// in the middle. None of a column whose top is open, a zigzag's, which
/// hides nothing under it; nor further than a stitch of its top is
/// long, which isn't columns that meet but thread carried along one.
fn under_own(from: Point, to: Point, own: &Lid) -> Option<Vec<Point>> {
    let longest = (own.line.windows(2))
        .map(|two| two[0].distance(two[1]))
        .fold(0.0, f64::max);
    (from.distance(to) <= longest && !under::open(&own.line))
        .then(|| under_coming(from, to, &[own]))
        .flatten()
}

/// How near a column another piece begins, or the needle is, to meet
/// it there, mm.
const MEETS: f64 = 1.0;
/// How many of the pieces that meet a column are tried for the one to
/// leave it at.
const MEETINGS: usize = 3;

/// The ways a column (`rails`) can be sewn in stretches for the pieces
/// that meet it part way along (`others`: those still to be sewn):
/// where along it it's entered, where it's left, and the place the
/// needle goes on to from there. It's left where one of them begins
/// (from either of its ends), the nearest few; and entered where the
/// needle is (`from`), if that's on it, or where it's left. A place
/// within [`MEETS`] of an end of the column is that end.
fn meetings<'a>(
    rails: &crate::stitch::satin::Rails,
    from: Option<Point>,
    others: impl Iterator<Item = &'a Piece>,
) -> Vec<(f64, f64, Point)> {
    let length = rails.span();
    let snapped = |at: f64| {
        if at < MEETS {
            0.0
        } else if at > length - MEETS {
            length
        } else {
            at
        }
    };
    // (Only what begins about where the column is is looked at closely.)
    let about = polyline::bounds(&rails.a)
        .union(polyline::bounds(&rails.b))
        .inflated(MEETS);
    let mut met: Vec<(f64, f64, Point)> = Vec::new();
    for piece in others {
        let far = match &piece.ends {
            Ends::Flipped(other) => other.first().copied(),
            Ends::Reversible => piece.points.last().copied(),
            Ends::Fixed | Ends::Ring => None,
        };
        for begins in piece.points.first().copied().into_iter().chain(far) {
            if !about.contains(begins) {
                continue;
            }
            let (at, off) = rails.along(begins);
            if off <= MEETS {
                met.push((off, snapped(at), begins));
            }
        }
    }
    met.sort_by(|a, b| a.0.total_cmp(&b.0));
    met.dedup_by(|b, a| (a.1 - b.1).abs() < MEETS);
    let entered = from.map(|from| rails.along(from)).filter(|(_, off)| *off <= MEETS);
    let mut ways: Vec<(f64, f64, Point)> = Vec::new();
    for (_, leave, toward) in met.into_iter().take(MEETINGS) {
        if let Some((at, _)) = entered
            && (snapped(at) - leave).abs() >= MEETS
        {
            ways.push((snapped(at), leave, toward));
        }
        ways.push((leave, leave, toward));
    }
    ways
}

/// The places a piece can be begun at: its start, its far end where it
/// can be sewn from there, and any of a loop's points.
fn starts(piece: &Piece) -> Vec<Point> {
    let first = piece.points.first().copied();
    match &piece.ends {
        Ends::Fixed => first.into_iter().collect(),
        Ends::Reversible => first.into_iter().chain(piece.points.last().copied()).collect(),
        Ends::Flipped(other) => first.into_iter().chain(other.first().copied()).collect(),
        Ends::Ring => piece.points.clone(),
    }
}

/// A piece's points sewn the other way than `points` has them: None of
/// a piece sewn only as it's written, or of a loop.
fn other_way(piece: &Piece, points: &[Point]) -> Option<Vec<Point>> {
    match &piece.ends {
        Ends::Reversible => Some(points.iter().rev().copied().collect()),
        Ends::Flipped(other) if points == other.as_slice() => Some(piece.points.clone()),
        Ends::Flipped(other) => Some(other.clone()),
        Ends::Fixed | Ends::Ring => None,
    }
}

/// Whether a piece is thread that shows: not underlay and nothing else.
/// (What's all underlay is no part of an object to put in order.)
fn shows(piece: &Piece) -> bool {
    piece.underlay < piece.points.len()
}

/// A piece's needle points without its underlay (or all of them, of a
/// piece that's nothing else).
fn top_of(piece: &Piece) -> &[Point] {
    match piece.points.get(piece.underlay..) {
        Some(top) if top.len() > 1 => top,
        _ => &piece.points,
    }
}

/// The middle of a length of thread: half way along the stitch in the
/// middle of it.
fn middle_of(line: &[Point]) -> Point {
    match line.len() {
        0 => Point::ZERO,
        1 => line[0],
        n => line[n / 2 - 1].midpoint(line[n / 2]),
    }
}

/// Which of an object's pieces its order names, and where in it: each
/// place said names the piece whose thread is nearest it, of those not
/// named yet, within [`PART_REACH`].
fn named(pieces: &[Piece], order: &[Point]) -> Vec<Option<usize>> {
    let mut named = vec![None; pieces.len()];
    if pieces.iter().filter(|piece| shows(piece)).count() < 2 {
        return named;
    }
    for (place, at) in order.iter().enumerate() {
        let far = |k: usize| polyline::nearest(top_of(&pieces[k]), *at).map_or(f64::INFINITY, |near| near.distance);
        let nearest = (0..pieces.len())
            .filter(|k| named[*k].is_none() && shows(&pieces[*k]))
            .map(|k| (k, far(k)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((k, _)) = nearest.filter(|(_, far)| *far <= PART_REACH) {
            named[k] = Some(place);
        }
    }
    named
}

/// The piece that starts nearest `cursor`, of those that `may` be sewn
/// next, and its points as they're to be sewn: turned round, or begun
/// at another point of its loop, when that brings its start closer.
fn nearest(pieces: &[Piece], cursor: Option<Point>, may: &[bool]) -> (usize, Vec<Point>) {
    let first = may.iter().position(|may| *may).unwrap_or(0);
    let Some(cursor) = cursor else {
        return (first, pieces[first].points.clone());
    };
    let mut best: (f64, usize, Vec<Point>) = (f64::INFINITY, 0, Vec::new());
    for (i, piece) in pieces.iter().enumerate() {
        if !may.get(i).copied().unwrap_or(true) {
            continue;
        }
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
        (first, pieces[first].points.clone())
    } else {
        (best.1, best.2)
    }
}

/// The piece that can end nearest `end`, of those that `may` be sewn
/// last, and its points as they're to be sewn for it to.
fn ending_nearest(pieces: &[Piece], end: Point, may: &[bool]) -> (usize, Vec<Point>) {
    let first = may.iter().position(|may| *may).unwrap_or(0);
    let mut best: (f64, usize, Vec<Point>) = (f64::INFINITY, 0, Vec::new());
    for (i, piece) in pieces.iter().enumerate() {
        if !may.get(i).copied().unwrap_or(true) {
            continue;
        }
        let pts = &piece.points;
        let last = |v: &[Point]| v.last().map_or(f64::INFINITY, |p| end.distance(*p));
        let (distance, points) = match &piece.ends {
            Ends::Fixed => (last(pts), pts.clone()),
            Ends::Reversible => {
                if end.distance(pts[0]) < last(pts) {
                    (end.distance(pts[0]), pts.iter().rev().copied().collect())
                } else {
                    (last(pts), pts.clone())
                }
            }
            Ends::Flipped(other) => {
                if last(other) < last(pts) {
                    (last(other), other.clone())
                } else {
                    (last(pts), pts.clone())
                }
            }
            Ends::Ring => {
                // A loop ends where it starts.
                let open = &pts[..pts.len() - 1];
                let k = (0..open.len())
                    .min_by(|&a, &b| end.distance(open[a]).total_cmp(&end.distance(open[b])))
                    .unwrap_or(0);
                let mut ring = polyline::rotate_ring(open, k);
                ring.push(ring[0]);
                (end.distance(ring[0]), ring)
            }
        };
        if distance < best.0 {
            best = (distance, i, points);
        }
    }
    if best.2.is_empty() {
        (first, pieces[first].points.clone())
    } else {
        (best.1, best.2)
    }
}

/// What happens between one piece of thread and the next, as a design
/// is sewn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Between {
    /// The thread is cut: asked for, or because the next piece is too
    /// far to sew on to, or in another thread.
    Trim,
    /// The machine is stopped, as asked (see [`ColorBlock::stop_asked`]).
    Stop,
    /// The thread isn't cut: the needle is carried on (see
    /// [`Run::carried`]).
    Jump,
}

/// Something that happens between two pieces of thread: once `at`
/// needle points are sewn, the needle goes `from` one place `to`
/// another without sewing. `another` says the thread sewn from there on
/// isn't the one sewn before: a cut is a cut, and a stop a stop, before
/// another thread as before more of the same.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub at: usize,
    pub kind: Between,
    pub another: bool,
    pub from: Point,
    pub to: Point,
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

/// A color block of the sewing, as the machine counts them and as a
/// design's sequence lists them: what's sewn in one thread before the
/// machine stops for the next.
#[derive(Clone, Debug, PartialEq)]
pub struct SequenceBlock {
    /// Which of the machine's blocks it is, counted from 1: the first
    /// and the last (the same, but for an object that sews several
    /// threads: a tartan, an appliqué's steps).
    pub first: usize,
    pub last: usize,
    /// Its thread (the first, of several), and which spool that is.
    pub color: Color,
    pub spool: Option<Spool>,
    /// The machine stops before it though the thread is the block
    /// before's.
    pub stop: bool,
    /// How many needle points it is, and how many objects.
    pub stitches: usize,
    pub objects: usize,
    /// Whether the machine sews it. A block that isn't sewn is of
    /// objects that would be a block of their own, were they sewn, but
    /// are all hidden (or have nothing to sew): it has no number at the
    /// machine (`first` and `last` are 0), no stop and no stitches, and
    /// its objects are counted.
    pub sewn: bool,
}

/// An object in the order it's sewn, and the color block it begins, if
/// it begins one.
#[derive(Clone, Debug, PartialEq)]
pub struct SequenceStep {
    pub object: ObjectId,
    /// Where it comes in the sewing, counted from 1.
    pub number: usize,
    /// The block it's the first object of, as it is once all its
    /// objects are counted.
    pub block: Option<SequenceBlock>,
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

/// What a machine is taken to wait at a cut of the thread, and at a
/// change of thread or a stop, seconds.
const PER_TRIM: f64 = 8.0;
const PER_CHANGE: f64 = 30.0;

impl Stats {
    /// How long it takes to sew, in seconds, at `stitches_per_minute`,
    /// allowing for each cut and each change of thread.
    pub fn seconds(&self, stitches_per_minute: f64) -> f64 {
        self.stitches as f64 * 60.0 / stitches_per_minute.max(1.0)
            + self.trims as f64 * PER_TRIM
            + (self.color_changes + self.stops) as f64 * PER_CHANGE
    }
}

/// When each part of a plan is sewn, counted in seconds from its first
/// stitch: for a chart of the sewing against the time it takes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Schedule {
    /// The stretches of sewing, in the order they're sewn: each an
    /// object's, in one thread, with nothing between its stitches.
    pub stretches: Vec<Stretch>,
    /// What the machine waits for between them, in the same order.
    pub waits: Vec<Wait>,
    /// How long it all takes: what [`Stats::seconds`] says.
    pub seconds: f64,
}

impl Schedule {
    /// When `sewn` needle points have been sewn, seconds from the first
    /// stitch: when the last of them is, a stitch's time after the one
    /// before it in its stretch, the waits before it gone by, as the
    /// stretches reckon it. None sewn, none gone by; all of them or
    /// more, the whole of it. (Where the player's needle is on a chart
    /// of the schedule.)
    pub fn when_sewn(&self, sewn: usize) -> f64 {
        let (mut left, mut when) = (sewn, 0.0);
        for stretch in &self.stretches {
            if left == 0 {
                return when;
            }
            let here = left.min(stretch.stitches);
            let share = here as f64 / stretch.stitches.max(1) as f64;
            when = stretch.from + (stretch.to - stretch.from) * share;
            left -= here;
        }
        if left > 0 { self.seconds } else { when }
    }
}

/// A stretch of one object's stitches, sewn without a break.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub object: ObjectId,
    pub color: Color,
    /// The place of its color block in the plan.
    pub block: usize,
    /// When its first stitch is sewn and when its last is, seconds.
    pub from: f64,
    pub to: f64,
    /// How many needle points it is.
    pub stitches: usize,
}

/// A wait of the machine between two stretches of sewing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wait {
    pub from: f64,
    pub to: f64,
    pub kind: Waited,
}

/// What a machine waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waited {
    /// The thread is cut, and sewn again elsewhere.
    Cut,
    /// The thread is changed for another.
    Change,
    /// The machine is stopped, with the thread it has (see
    /// [`ColorBlock::stop_before`]).
    Stop,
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

    /// Where the needle goes without sewing, from one piece of thread
    /// to the next: from the last stitch of each run to the first of
    /// the one after it, whether the thread is cut between them, changed
    /// for another or carried across. In the order they're sewn.
    pub fn jumps(&self) -> Vec<(Point, Point)> {
        (self.events().into_iter())
            .map(|event| (event.from, event.to))
            .filter(|(from, to)| from != to)
            .collect()
    }

    /// What happens between one piece of thread and the next, in the
    /// order it's sewn: for playing a design back, and for marking
    /// where its cuts, stops and changes of thread fall.
    pub fn events(&self) -> Vec<Event> {
        let mut events = Vec::new();
        let mut sewn = 0;
        let mut last: Option<(Point, Color)> = None;
        for block in &self.blocks {
            let mut first = true;
            for run in &block.runs {
                let Some(&to) = run.points.first() else {
                    continue;
                };
                if let Some((from, thread)) = last {
                    let stopped = block.stop_asked || block.stop_before;
                    let kind = match (first, run.carried) {
                        (true, _) if stopped => Between::Stop,
                        (false, true) => Between::Jump,
                        (_, _) => Between::Trim,
                    };
                    events.push(Event {
                        at: sewn,
                        kind,
                        another: thread != block.color,
                        from,
                        to,
                    });
                }
                first = false;
                sewn += run.points.len();
                last = run.points.last().map(|&point| (point, block.color));
            }
        }
        events
    }

    /// Where the needle is once `sewn` needle points are sewn: nowhere
    /// yet with none, and at the last with them all or more.
    pub fn needle(&self, sewn: usize) -> Option<Point> {
        let mut left = sewn.checked_sub(1)?;
        let mut last = None;
        for run in self.runs() {
            if let Some(point) = run.points.get(left) {
                return Some(*point);
            }
            left -= run.points.len();
            last = run.points.last().or(last);
        }
        last.copied()
    }

    /// The threads the design is sewn in, one after another, and how
    /// many needle points each is: a block of the machine's each (a
    /// thread comes again after a stop, and may come round again later).
    pub fn threads(&self) -> Vec<(Color, usize)> {
        (self.blocks.iter())
            .map(|block| (block.color, block.runs.iter().map(|run| run.points.len()).sum()))
            .filter(|(_, stitches)| *stitches > 0)
            .collect()
    }

    pub fn bounds(&self) -> Rect {
        self.runs().fold(Rect::EMPTY, |r, run| r.union(Rect::of(&run.points)))
    }

    pub fn stats(&self) -> Stats {
        let stops = self.blocks.iter().filter(|b| b.stop_before).count();
        Stats {
            stitches: self.stitch_count(),
            trims: self.blocks.iter().map(ColorBlock::cuts).sum(),
            color_changes: self.blocks.len().saturating_sub(1) - stops,
            stops,
            colors: self.blocks.iter().filter(|b| !b.stop_before).map(|b| b.color).collect(),
            thread_length: self.runs().map(Run::length).sum(),
            bounds: self.bounds(),
        }
    }

    /// The design in the order it's sewn ([`order::sewing`]: the order
    /// of its objects, unless its settings group its threads or sew it
    /// as a cap is), a color block at a time: objects one after another
    /// in the same block are listed under it; an object that sews
    /// several threads is a block to itself, numbered for all of them.
    /// What isn't sewn (hidden, or with nothing to sew) is listed where
    /// it falls, with the objects of its thread about it, as it would be
    /// were it sewn: in the block before it, where that's in its thread
    /// and the machine doesn't stop between; or else in the block after
    /// it, which begins with it then; or else in a block of its own that
    /// isn't sewn. It isn't counted in a block that's sewn.
    pub fn sequence(&self, design: &Design) -> Vec<SequenceStep> {
        // The blocks each object is sewn in, the first and the last.
        let mut blocks: HashMap<ObjectId, (usize, usize)> = HashMap::new();
        for (b, block) in self.blocks.iter().enumerate() {
            for span in block.runs.iter().flat_map(|run| &run.spans) {
                let of = blocks.entry(span.object).or_insert((b, b));
                *of = (of.0.min(b), of.1.max(b));
            }
        }
        let stitches = self.object_stitches();
        let mut steps: Vec<SequenceStep> = Vec::new();
        // The step the block being counted began at, and which block
        // it is: none once an object of several blocks has closed it.
        let mut open: Option<(usize, usize)> = None;
        let sewing = order::sewing(design);
        for (index, object) in (sewing.iter().filter_map(|id| design.object(*id))).enumerate() {
            let mut step = SequenceStep {
                object: object.id,
                number: index + 1,
                block: None,
            };
            if let Some(&(first, last)) = blocks.get(&object.id) {
                let sewn = stitches.get(&object.id).copied().unwrap_or(0);
                match open.filter(|(_, block)| first == last && *block == first) {
                    // More of the block that's open.
                    Some((at, _)) => {
                        if let Some(block) = &mut steps[at].block {
                            block.stitches += sewn;
                            block.objects += 1;
                        }
                    }
                    None => {
                        let begun = &self.blocks[first];
                        step.block = Some(SequenceBlock {
                            first: first + 1,
                            last: last + 1,
                            color: begun.color,
                            spool: begun.spool.clone(),
                            stop: begun.stop_before,
                            stitches: sewn,
                            objects: 1,
                            sewn: true,
                        });
                        open = (first == last).then_some((steps.len(), first));
                    }
                }
            }
            steps.push(step);
        }
        self.place_unsewn(design, &mut steps, &blocks);
        steps
    }

    /// Puts what isn't sewn among the steps with the objects of its
    /// thread about it (see [`StitchPlan::sequence`]): each run of steps
    /// that aren't sewn, between the sewn object before it (if any) and
    /// the one after. `blocks`: the blocks each sewn object is in, the
    /// first and the last.
    fn place_unsewn(&self, design: &Design, steps: &mut [SequenceStep], blocks: &HashMap<ObjectId, (usize, usize)>) {
        let object = |step: &SequenceStep| design.object(step.object);
        // The thread of a sewn object's block, where it's sewn in one.
        let thread = |id: ObjectId| {
            (blocks.get(&id))
                .filter(|(first, last)| first == last)
                .map(|(first, _)| self.blocks[*first].color)
        };
        let stops = |step: &SequenceStep| object(step).is_some_and(|object| object.after() == After::Stop);
        let mut at = 0;
        while at < steps.len() {
            if blocks.contains_key(&steps[at].object) {
                at += 1;
                continue;
            }
            let start = at;
            while at < steps.len() && !blocks.contains_key(&steps[at].object) {
                at += 1;
            }
            let end = at;
            // In the block before, from the first: while each is in its
            // thread, with no stop before it.
            let mut before = start.checked_sub(1);
            let open = before.and_then(|at| thread(steps[at].object));
            let mut from = start;
            while from < end {
                let theirs = object(&steps[from]).map(|object| object.thread);
                let stopped = before.is_some_and(|at| stops(&steps[at]));
                if theirs.is_none() || theirs != open || stopped {
                    break;
                }
                (before, from) = (Some(from), from + 1);
            }
            // In the block after, from the last back: while each is in
            // its thread and doesn't stop after; its bar is over the
            // first of them then.
            let next = (steps.get(end))
                .filter(|step| step.block.is_some())
                .and_then(|step| thread(step.object));
            let mut to = end;
            while to > from {
                let it = &steps[to - 1];
                if next.is_none() || object(it).map(|object| object.thread) != next || stops(it) {
                    break;
                }
                to -= 1;
            }
            if to < end {
                steps[to].block = steps[end].block.take();
            }
            // Between, those of a thread one after another, with no stop
            // between them, are a block that isn't sewn: unless the
            // object after them is sewn on in the block before them,
            // which they're in then, as the machine sews it.
            let within = steps.get(end).is_some_and(|step| step.block.is_none());
            let mut last: Option<usize> = None;
            for k in (from..to).filter(|_| !within) {
                let Some(it) = object(&steps[k]) else {
                    continue;
                };
                let joined = last.filter(|&last| {
                    let same = (steps[last].block.as_ref()).is_some_and(|block| block.color == it.thread);
                    same && !stops(&steps[k - 1])
                });
                match joined {
                    Some(last) => {
                        if let Some(block) = &mut steps[last].block {
                            block.objects += 1;
                        }
                    }
                    None => {
                        steps[k].block = Some(SequenceBlock {
                            first: 0,
                            last: 0,
                            color: it.thread,
                            spool: it.spool.clone(),
                            stop: false,
                            stitches: 0,
                            objects: 1,
                            sewn: false,
                        });
                        last = Some(k);
                    }
                }
            }
        }
    }

    /// When each object is sewn, at `stitches_per_minute`: its
    /// stretches of sewing one after another, with a wait at each cut
    /// (none where the thread is carried), each change of thread and
    /// each stop, reckoned as [`Stats::seconds`] reckons them, so the
    /// whole comes to the same time. Stretches of one object that
    /// follow one another in a block without a wait are one.
    pub fn schedule(&self, stitches_per_minute: f64) -> Schedule {
        let a_stitch = 60.0 / stitches_per_minute.max(1.0);
        let mut schedule = Schedule::default();
        let mut now = 0.0;
        for (b, block) in self.blocks.iter().enumerate() {
            if b > 0 {
                let kind = if block.stop_before {
                    Waited::Stop
                } else {
                    Waited::Change
                };
                schedule.waits.push(Wait {
                    from: now,
                    to: now + PER_CHANGE,
                    kind,
                });
                now += PER_CHANGE;
            }
            for (r, run) in block.runs.iter().enumerate() {
                if r > 0 && !run.carried {
                    schedule.waits.push(Wait {
                        from: now,
                        to: now + PER_TRIM,
                        kind: Waited::Cut,
                    });
                    now += PER_TRIM;
                }
                for (k, span) in run.spans.iter().enumerate() {
                    let end = run.spans.get(k + 1).map_or(run.points.len(), |next| next.start);
                    let stitches = end.saturating_sub(span.start);
                    if stitches == 0 {
                        continue;
                    }
                    let to = now + stitches as f64 * a_stitch;
                    match schedule.stretches.last_mut() {
                        Some(last) if last.object == span.object && last.block == b && last.to == now => {
                            last.to = to;
                            last.stitches += stitches;
                        }
                        _ => schedule.stretches.push(Stretch {
                            object: span.object,
                            color: block.color,
                            block: b,
                            from: now,
                            to,
                            stitches,
                        }),
                    }
                    now = to;
                }
            }
        }
        schedule.seconds = now;
        schedule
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
    use crate::model::{After, AppliqueStitch, FillStitch, FillUnderlay, RunStitch, SatinStitch};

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

    /// A figure in a narrow satin (a border made a satin 1.8 mm wide,
    /// say) is drawn inside margins that suit its width, where its
    /// margin isn't said: at the usual 0.8 mm there'd be no room for it
    /// in a column under 2.4 mm, and nothing of it sewn.
    #[test]
    fn a_narrow_satins_figure_is_drawn_inside_margins_that_suit_its_width() {
        use crate::model::SatinPattern;
        let sewn = |width: f64, pattern: Option<SatinPattern>, margin: Option<f64>| {
            let mut design = Design::new("t");
            let satin = SatinStitch {
                pattern,
                pattern_margin: margin,
                ..SatinStitch::of_width(width)
            };
            design.add(Object::new(
                Path::line(pt(0.0, 0.0), pt(60.0, 0.0)),
                Stitch::Satin(satin),
                RED,
            ));
            plan(&design)
        };
        for figure in SatinPattern::ALL {
            let (plain, figured) = (sewn(1.8, None, None), sewn(1.8, Some(figure), None));
            assert!(
                figured.stitch_count() > plain.stitch_count() + 40,
                "{figure:?}: {} then {}",
                plain.stitch_count(),
                figured.stitch_count()
            );
            // No part of a stitch shorter than the least a margin may be.
            let shortest = (figured.runs().flat_map(|r| r.points.windows(2)))
                .map(|w| w[0].distance(w[1]))
                .filter(|far| *far > 1e-9)
                .fold(f64::INFINITY, f64::min);
            assert!(
                shortest >= crate::model::defaults::PATTERN_MARGIN_LEAST - 1e-6,
                "{figure:?}: {shortest}"
            );
        }
        // A margin that's said is the margin: too wide for the column,
        // there's no figure in it.
        let (plain, asked) = (sewn(1.8, None, None), sewn(1.8, Some(SatinPattern::Hearts), Some(0.8)));
        assert_eq!(asked.stitch_count(), plain.stitch_count());
        // And a column with room for the usual margin has it, as ever.
        let (usual, said) = (
            sewn(4.0, Some(SatinPattern::Hearts), None),
            sewn(
                4.0,
                Some(SatinPattern::Hearts),
                Some(crate::model::defaults::PATTERN_MARGIN),
            ),
        );
        assert_eq!(usual.stitch_count(), said.stitch_count());
    }

    #[test]
    fn what_objects_would_take_sewn_another_way_is_counted_each_alone() {
        use crate::model::SashikoStitch;
        let mut design = Design::new("t");
        let large = design.add(Object::new(rect(0.0, 0.0, 40.0, 30.0), fill(), RED));
        // (One too small for anything of the pattern to be sewn in it.)
        let small = design.add(Object::new(rect(60.0, 0.0, 0.4, 0.4), fill(), BLUE));
        let line = design.add(Object::new(Path::line(pt(0.0, 50.0), pt(30.0, 50.0)), run(), RED));
        design.object_mut(large).unwrap().hidden = true;
        let before = design.clone();

        let sashiko = Stitch::Sashiko(SashikoStitch::default());
        let sewn = stitches_as(&design, &[large, small, line, ObjectId(99)], &sashiko);
        // Each that's there, in the order asked; one that's hidden is
        // counted as it would be sewn.
        assert_eq!(sewn.len(), 3);
        assert_eq!((sewn[0].0, sewn[1].0, sewn[2].0), (large, small, line));
        assert!(sewn[0].1 > 100, "{sewn:?}");
        // Nothing of it fits the small one, and a line has no area.
        assert_eq!((sewn[1].1, sewn[2].1), (0, 0));
        // What a run alone takes: as the plan of it alone has.
        let mut alone = Design::new("t");
        alone.add(Object::new(Path::line(pt(0.0, 50.0), pt(30.0, 50.0)), run(), RED));
        assert_eq!(
            stitches_as(&design, &[line], &run()),
            [(line, plan(&alone).stitch_count())]
        );
        // And the design is as it was.
        assert_eq!(design, before);
    }

    #[test]
    fn underlay_runs_as_far_inside_as_its_asked_to() {
        // How near the outline of a 30 by 20 fill its underlay comes,
        // and of a 6 mm satin along a level line, its.
        let nearest = |stitch: Stitch, path: Path, edge: &dyn Fn(Point) -> f64| {
            let mut d = Design::new("t");
            d.add(Object::new(path, stitch, RED));
            let plan = plan(&d);
            let under: Vec<f64> = plan
                .steps()
                .filter(|s| s.layer == Layer::Underlay)
                .map(|s| edge(s.point))
                .collect();
            assert!(under.len() > 10);
            under.into_iter().fold(f64::MAX, f64::min)
        };
        let filled = |inset: Option<f64>| {
            let fill = FillStitch {
                underlay: Some(FillUnderlay { edge: true, rows: true }),
                underlay_inset: inset,
                ..FillStitch::default()
            };
            let edge = |p: Point| p.x.min(p.y).min(30.0 - p.x).min(20.0 - p.y);
            nearest(Stitch::Fill(fill), rect(0.0, 0.0, 30.0, 20.0), &edge)
        };
        assert!((filled(None) - 0.4).abs() < 0.05, "{}", filled(None));
        assert!((filled(Some(2.0)) - 2.0).abs() < 0.05, "{}", filled(Some(2.0)));
        assert!(filled(Some(0.0)).abs() < 0.05);
        // (No further than may be asked.)
        assert!((filled(Some(9.0)) - 3.0).abs() < 0.05);
        let column = |inset: Option<f64>| {
            let satin = SatinStitch {
                underlay: Some(crate::model::SatinUnderlay {
                    center: false,
                    edge: true,
                    zigzag: true,
                }),
                underlay_inset: inset,
                ..SatinStitch::of_width(6.0)
            };
            let edge = |p: Point| 3.0 - p.y.abs();
            nearest(Stitch::Satin(satin), Path::line(pt(0.0, 0.0), pt(40.0, 0.0)), &edge)
        };
        assert!((column(None) - 0.4).abs() < 0.05, "{}", column(None));
        assert!((column(Some(1.0)) - 1.0).abs() < 0.05, "{}", column(Some(1.0)));
    }

    #[test]
    fn an_underlays_rows_and_zigzag_are_as_far_apart_as_theyre_asked_to_be() {
        // How many needle points are under a 30 by 20 fill with rows
        // alone under it, and under a 6 mm satin 40 long with a zigzag
        // alone.
        let under = |stitch: Stitch, path: Path| {
            let mut d = Design::new("t");
            d.add(Object::new(path, stitch, RED));
            let plan = plan(&d);
            let (mut under, mut top) = (0, 0);
            for step in plan.steps() {
                match step.layer {
                    Layer::Underlay => under += 1,
                    _ => top += 1,
                }
            }
            (under, top)
        };
        let filled = |gap: Option<f64>| {
            let fill = FillStitch {
                underlay: Some(FillUnderlay {
                    edge: false,
                    rows: true,
                }),
                underlay_spacing: gap,
                ..FillStitch::default()
            };
            under(Stitch::Fill(fill), rect(0.0, 0.0, 30.0, 20.0))
        };
        // As it comes, the cloth's (1.5 mm on woven cloth): asked for
        // the same, it's the same.
        let usual = filled(None);
        assert!(usual.0 > 50, "{usual:?}");
        assert_eq!(filled(Some(1.5)), usual);
        // Closer, there's more under it; further apart, less; and what's
        // on top is as it was.
        let (close, open) = (filled(Some(0.75)), filled(Some(3.0)));
        assert!(close.0 as f64 > usual.0 as f64 * 1.6, "{close:?} {usual:?}");
        assert!((open.0 as f64) < usual.0 as f64 * 0.65, "{open:?} {usual:?}");
        assert_eq!((close.1, open.1), (usual.1, usual.1));
        // (No closer nor further than may be asked.)
        assert_eq!(filled(Some(0.01)), filled(Some(0.5)));
        assert_eq!(filled(Some(40.0)), filled(Some(6.0)));
        let column = |gap: Option<f64>| {
            let satin = SatinStitch {
                underlay: Some(crate::model::SatinUnderlay {
                    center: false,
                    edge: false,
                    zigzag: true,
                }),
                underlay_spacing: gap,
                ..SatinStitch::of_width(6.0)
            };
            under(Stitch::Satin(satin), Path::line(pt(0.0, 0.0), pt(40.0, 0.0)))
        };
        // A zigzag's points 1.5 mm apart along the column as it comes.
        let usual = column(None);
        assert!((24..=30).contains(&usual.0), "{usual:?}");
        assert_eq!(column(Some(1.5)), usual);
        let (close, open) = (column(Some(0.75)), column(Some(3.0)));
        assert!((50..=58).contains(&close.0), "{close:?}");
        assert!((12..=16).contains(&open.0), "{open:?}");
        assert_eq!((close.1, open.1), (usual.1, usual.1));
        assert_eq!(column(Some(0.01)), column(Some(0.5)));
        assert_eq!(column(Some(40.0)), column(Some(6.0)));
    }

    #[test]
    fn what_is_under_a_feathered_fill_stays_under_the_part_every_row_covers() {
        use crate::model::FeatherEdges;
        // A fill 30 by 20 in level rows, a feather 2 mm deep: how far
        // from its left and from its right its underlay comes (the line
        // round its edge, half a millimetre in).
        let under = |feather: f64, edges: FeatherEdges, outside: bool| {
            let fill = FillStitch {
                underlay: Some(FillUnderlay { edge: true, rows: true }),
                pull: Some(0.0),
                feather,
                edges,
                outside,
                ..FillStitch::default()
            };
            let mut d = Design::new("t");
            d.add(Object::new(rect(0.0, 0.0, 30.0, 20.0), Stitch::Fill(fill), RED));
            let plan = plan(&d);
            let xs: Vec<f64> = plan
                .steps()
                .filter(|s| s.layer == Layer::Underlay)
                .map(|s| s.point.x)
                .collect();
            assert!(xs.len() > 10);
            let (left, right) = (
                xs.iter().copied().fold(f64::MAX, f64::min),
                30.0 - xs.iter().copied().fold(f64::MIN, f64::max),
            );
            [left, right].map(|v| (v * 10.0).round() / 10.0)
        };
        assert_eq!(under(0.0, FeatherEdges::Both, false), [0.5, 0.5]);
        // Short of the outline, the rows' ragged ends have nothing
        // under them to show between.
        assert_eq!(under(2.0, FeatherEdges::Both, false), [2.5, 2.5]);
        assert_eq!(under(2.0, FeatherEdges::Start, false), [2.5, 0.5]);
        assert_eq!(under(2.0, FeatherEdges::End, false), [0.5, 2.5]);
        // Past it, the shape is filled whole, and so is what's under.
        assert_eq!(under(2.0, FeatherEdges::Both, true), [0.5, 0.5]);

        // Its rows start and end where the solid part does, so the
        // thread comes to them from what's under it without a cut, as
        // it does to a fill with clean ends, whichever way the rows run.
        use crate::model::FillStyle;
        for (angle, style, outside) in [
            (45.0, FillStyle::Tatami, false),
            (0.0, FillStyle::Fur, false),
            (45.0, FillStyle::Fur, false),
            (45.0, FillStyle::Fur, true),
            (30.0, FillStyle::ThreadPainting, false),
            (30.0, FillStyle::ThreadPainting, true),
        ] {
            let mut fill = FillStitch {
                angle,
                outside,
                ..FillStitch::default()
            };
            fill.set_style(style);
            let mut d = Design::new("t");
            d.add(Object::new(rect(0.0, 0.0, 40.0, 40.0), Stitch::Fill(fill), RED));
            let plan = plan(&d);
            let runs: usize = plan.blocks.iter().map(|block| block.runs.len()).sum();
            assert_eq!(runs, 1, "{angle} {style:?} {outside}");
            assert!(plan.steps().any(|s| s.layer == Layer::Underlay));
        }

        // Two arms up from a bar, sewn in level rows: the thread carried
        // from one part to another goes under the solid part too.
        let arms = Path::from_svg("M 0 0 L 10 0 L 10 20 L 20 20 L 20 0 L 30 0 L 30 30 L 0 30 Z").unwrap();
        let carried = |feather: f64| {
            let fill = FillStitch {
                underlay: Some(FillUnderlay::NONE),
                pull: Some(0.0),
                feather,
                ..FillStitch::default()
            };
            let mut d = Design::new("t");
            d.add(Object::new(arms.clone(), Stitch::Fill(fill), RED));
            let plan = plan(&d);
            let at: Vec<Point> = plan
                .steps()
                .filter(|s| s.layer == Layer::Travel)
                .map(|s| s.point)
                .collect();
            at
        };
        assert!(!carried(0.0).is_empty());
        for q in carried(2.0) {
            let within = |from: f64, to: f64| q.x >= from - 0.05 && q.x <= to + 0.05;
            let covered = if q.y < 20.0 {
                within(2.0, 8.0) || within(22.0, 28.0)
            } else {
                within(2.0, 28.0)
            };
            assert!(covered, "{q:?}");
        }
    }

    #[test]
    fn a_threads_spool_goes_into_the_plan_with_it() {
        let spool = Spool {
            chart: "Isacord Polyester".into(),
            number: "1902".into(),
            name: String::new(),
        };
        let mut d = Design::new("t");
        let mut named = Object::new(Path::line(pt(0.0, 0.0), pt(10.0, 0.0)), run(), RED);
        named.spool = Some(spool.clone());
        d.add(named);
        d.add(Object::new(Path::line(pt(0.0, 5.0), pt(10.0, 5.0)), run(), BLUE));
        let plan = plan(&d);
        assert_eq!(plan.blocks.len(), 2);
        assert_eq!(
            (plan.blocks[0].spool.as_ref(), plan.blocks[1].spool.as_ref()),
            (Some(&spool), None)
        );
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
    fn a_small_piece_the_cover_never_reached_is_still_sewn() {
        // An i: its stem, and a dot of 1.44 mm² over it.
        let mut i = rect(0.0, 3.0, 1.2, 7.6);
        i.subpaths.extend(rect(0.0, 0.0, 1.2, 1.2).subpaths);
        let mut d = Design::new("t");
        let letter = d.add(Object::new(i, fill(), RED));
        let dot = Area::rect(Rect::new(pt(0.0, 0.0), pt(1.2, 1.2))).offset(0.2);
        let dotted = |p: &StitchPlan| {
            p.steps()
                .filter(|s| s.object == letter && dot.contains(s.point))
                .count()
        };
        let alone = dotted(&plan(&d));
        assert!(alone > 0);
        // A band sewn over the stem near its foot: the dot is as it was,
        // and the scrap of foot the band leaves (about 1 mm²) is dropped.
        d.add(Object::new(rect(-1.0, 8.0, 3.2, 2.0), fill(), BLUE));
        let p = plan(&d);
        assert_eq!(dotted(&p), alone);
        let foot = Area::rect(Rect::new(pt(0.0, 9.9), pt(1.2, 10.6)));
        assert_eq!(
            p.steps()
                .filter(|s| s.object == letter && foot.contains(s.point))
                .count(),
            0
        );
    }

    #[test]
    fn a_schedule_says_when_each_object_is_sewn_and_what_the_machine_waits_for() {
        let mut d = Design::new("t");
        let a = d.add(Object::new(rect(0.0, 0.0, 20.0, 10.0), fill(), RED));
        // (Far from the first: the thread is cut to get there.)
        let b = d.add(Object::new(Path::line(pt(80.0, 0.0), pt(95.0, 0.0)), run(), RED));
        let c = d.add(Object::new(Path::line(pt(0.0, 30.0), pt(10.0, 30.0)), run(), BLUE));
        let e = d.add(Object::new(Path::line(pt(0.0, 40.0), pt(10.0, 40.0)), run(), BLUE));
        d.object_mut(c).unwrap().set_after(After::Stop);
        let p = plan(&d);
        let schedule = p.schedule(600.0);

        // Each object's stretch, in the order they're sewn, one after
        // another: none begins before the one before it ends.
        let whose: Vec<ObjectId> = schedule.stretches.iter().map(|sewn| sewn.object).collect();
        assert_eq!(whose, [a, b, c, e]);
        assert_eq!(schedule.stretches[0].from, 0.0);
        assert!(schedule.stretches.windows(2).all(|pair| pair[0].to <= pair[1].from));
        // A stretch lasts as long as its stitches take: ten a second.
        let counted = p.object_stitches();
        for sewn in &schedule.stretches {
            assert_eq!(sewn.stitches, counted[&sewn.object]);
            assert!((sewn.to - sewn.from - sewn.stitches as f64 / 10.0).abs() < 1e-9);
        }
        assert_eq!((schedule.stretches[0].color, schedule.stretches[2].color), (RED, BLUE));
        assert_eq!(
            (
                schedule.stretches[1].block,
                schedule.stretches[2].block,
                schedule.stretches[3].block
            ),
            (0, 1, 2)
        );

        // Between them the machine waits: for the cut, 8 seconds; for
        // the other thread, 30; and for the stop that was asked, 30.
        let waited: Vec<(Waited, f64)> = (schedule.waits.iter())
            .map(|wait| (wait.kind, wait.to - wait.from))
            .collect();
        assert_eq!(
            waited,
            [(Waited::Cut, 8.0), (Waited::Change, 30.0), (Waited::Stop, 30.0)]
        );
        for (wait, pair) in schedule.waits.iter().zip(schedule.stretches.windows(2)) {
            assert_eq!((wait.from, wait.to), (pair[0].to, pair[1].from));
        }
        // The whole of it is the time the plan's figures say.
        assert_eq!(schedule.seconds, schedule.stretches[3].to);
        assert!((schedule.seconds - p.stats().seconds(600.0)).abs() < 1e-6);
        // At twice the speed the sewing takes half as long, and the
        // waits what they did.
        let faster = p.schedule(1200.0);
        assert!((faster.stretches[0].to - schedule.stretches[0].to / 2.0).abs() < 1e-9);
        assert_eq!(faster.waits[0].to - faster.waits[0].from, 8.0);
        // Nothing sewn, nothing scheduled.
        assert_eq!(plan(&Design::new("t")).schedule(600.0), Schedule::default());
    }

    #[test]
    fn a_schedule_says_when_so_many_needle_points_are_sewn() {
        let mut d = Design::new("t");
        d.add(Object::new(rect(0.0, 0.0, 20.0, 10.0), fill(), RED));
        d.add(Object::new(Path::line(pt(80.0, 0.0), pt(95.0, 0.0)), run(), RED));
        d.add(Object::new(Path::line(pt(0.0, 30.0), pt(10.0, 30.0)), run(), BLUE));
        let p = plan(&d);
        let schedule = p.schedule(600.0);
        let total = p.stitch_count();
        let [first, second, third] = schedule.stretches[..] else {
            panic!("three stretches: {:?}", schedule.stretches);
        };
        // None sewn: nothing has gone by; a stitch takes a tenth of a
        // second at 600 a minute.
        let when = |sewn: usize| schedule.when_sewn(sewn);
        assert_eq!(when(0), 0.0);
        assert!((when(1) - 0.1).abs() < 1e-9);
        assert!((when(5) - 0.5).abs() < 1e-9);
        // The last of a stretch is sewn when the stretch ends; the first
        // of the next, a stitch after the wait between them.
        assert!((when(first.stitches) - first.to).abs() < 1e-9);
        assert!((when(first.stitches + 1) - (second.from + 0.1)).abs() < 1e-9);
        let two = first.stitches + second.stitches;
        assert!((when(two) - second.to).abs() < 1e-9);
        assert!((when(two + 1) - (third.from + 0.1)).abs() < 1e-9);
        // All of them, or more: the whole of it, the time the foot says.
        assert_eq!(first.stitches + second.stitches + third.stitches, total);
        assert!((when(total) - schedule.seconds).abs() < 1e-9);
        assert_eq!(when(total + 40), schedule.seconds);
        // Never earlier for more sewn.
        assert!((0..total).all(|sewn| when(sewn) < when(sewn + 1)));
        // With nothing scheduled, nothing goes by.
        assert_eq!(Schedule::default().when_sewn(12), 0.0);
    }

    #[test]
    fn the_sequence_lists_the_objects_a_color_block_at_a_time() {
        let mut d = Design::new("t");
        let a = d.add(Object::new(Path::line(pt(0.0, 0.0), pt(10.0, 0.0)), run(), RED));
        let b = d.add(Object::new(Path::line(pt(0.0, 5.0), pt(10.0, 5.0)), run(), RED));
        let c = d.add(Object::new(Path::line(pt(0.0, 10.0), pt(10.0, 10.0)), run(), BLUE));
        let hidden = d.add(Object::new(Path::line(pt(0.0, 15.0), pt(10.0, 15.0)), run(), BLUE));
        let e = d.add(Object::new(Path::line(pt(0.0, 20.0), pt(10.0, 20.0)), run(), BLUE));
        let f = d.add(Object::new(Path::line(pt(0.0, 25.0), pt(10.0, 25.0)), run(), BLUE));
        d.object_mut(hidden).unwrap().hidden = true;
        d.object_mut(e).unwrap().set_after(After::Stop);
        let p = plan(&d);
        let steps = p.sequence(&d);
        // Every object, in the order they're sewn, counted from 1.
        let listed: Vec<(ObjectId, usize)> = steps.iter().map(|step| (step.object, step.number)).collect();
        assert_eq!(listed, [(a, 1), (b, 2), (c, 3), (hidden, 4), (e, 5), (f, 6)]);
        // Two in red are the first block; the blue after them the
        // second, with the one after what's hidden (which is in none);
        // and the last is a block of its own, the same blue, after the
        // stop asked for.
        let counted = p.object_stitches();
        let block = |at: usize| steps[at].block.clone();
        let first = block(0).unwrap();
        assert_eq!((first.first, first.last, first.color, first.stop), (1, 1, RED, false));
        assert_eq!((first.objects, first.stitches), (2, counted[&a] + counted[&b]));
        assert_eq!(block(1), None);
        let second = block(2).unwrap();
        assert_eq!(
            (second.first, second.last, second.color, second.stop),
            (2, 2, BLUE, false)
        );
        assert_eq!((second.objects, second.stitches), (2, counted[&c] + counted[&e]));
        assert_eq!((block(3), block(4)), (None, None));
        let third = block(5).unwrap();
        assert_eq!((third.first, third.last, third.color, third.stop), (3, 3, BLUE, true));
        assert_eq!((third.objects, third.stitches), (1, counted[&f]));
        // All the plan's stitches are in one block or another.
        let all: usize = steps
            .iter()
            .filter_map(|step| step.block.as_ref())
            .map(|block| block.stitches)
            .sum();
        assert_eq!(all, p.stitch_count());
        // Nothing drawn: nothing listed.
        assert!(plan(&Design::new("t")).sequence(&Design::new("t")).is_empty());
    }

    #[test]
    fn what_is_hidden_stays_in_the_block_of_its_thread() {
        const GREEN: Color = Color::rgb(30, 160, 60);
        let mut d = Design::new("t");
        let mut line = |y: f64, color: Color| d.add(Object::new(Path::line(pt(0.0, y), pt(10.0, y)), run(), color));
        let ids = [
            line(0.0, RED),
            line(5.0, RED),
            line(10.0, BLUE),
            line(15.0, BLUE),
            line(20.0, GREEN),
        ];
        // Where the bars are: over which objects, of what thread, sewn
        // or not, and how many objects each counts.
        let bars = |d: &Design| -> Vec<(ObjectId, Color, bool, usize)> {
            (plan(d).sequence(d).iter())
                .filter_map(|step| {
                    (step.block.as_ref()).map(|block| (step.object, block.color, block.sewn, block.objects))
                })
                .collect()
        };
        let hide = |d: &mut Design, at: &[usize]| {
            for (k, id) in ids.iter().enumerate() {
                d.object_mut(*id).unwrap().hidden = at.contains(&k);
            }
        };
        let shown = [
            (ids[0], RED, true, 2),
            (ids[2], BLUE, true, 2),
            (ids[4], GREEN, true, 1),
        ];
        assert_eq!(bars(&d), shown);
        // The first blue hidden, the blue's bar is over it still: it's
        // where it was, in its thread, and not counted.
        hide(&mut d, &[2]);
        let steps = plan(&d).sequence(&d);
        assert_eq!(steps.iter().map(|step| step.object).collect::<Vec<_>>(), ids);
        assert_eq!(
            bars(&d),
            [
                (ids[0], RED, true, 2),
                (ids[2], BLUE, true, 1),
                (ids[4], GREEN, true, 1)
            ]
        );
        let blue = steps[2].block.clone().unwrap();
        assert_eq!((blue.first, blue.last), (2, 2));
        // The first of all hidden, the same.
        hide(&mut d, &[0]);
        assert_eq!(
            bars(&d),
            [
                (ids[0], RED, true, 1),
                (ids[2], BLUE, true, 2),
                (ids[4], GREEN, true, 1)
            ]
        );
        // The last of a block hidden, it's under its bar as it was.
        hide(&mut d, &[1]);
        assert_eq!(
            bars(&d),
            [
                (ids[0], RED, true, 1),
                (ids[2], BLUE, true, 2),
                (ids[4], GREEN, true, 1)
            ]
        );
        // A whole block hidden, its bar is there, not sewn: no number at
        // the machine, no stitches; the blocks after it are numbered as
        // the machine sews them.
        hide(&mut d, &[2, 3]);
        assert_eq!(
            bars(&d),
            [
                (ids[0], RED, true, 2),
                (ids[2], BLUE, false, 2),
                (ids[4], GREEN, true, 1)
            ]
        );
        let steps = plan(&d).sequence(&d);
        let unsewn = steps[2].block.clone().unwrap();
        assert_eq!(
            (unsewn.first, unsewn.last, unsewn.stitches, unsewn.stop),
            (0, 0, 0, false)
        );
        assert_eq!(steps[4].block.as_ref().map(|block| block.first), Some(2));
        hide(&mut d, &[4]);
        assert_eq!(
            bars(&d),
            [
                (ids[0], RED, true, 2),
                (ids[2], BLUE, true, 2),
                (ids[4], GREEN, false, 1)
            ]
        );
        // All of it hidden: a bar for each thread, none sewn.
        hide(&mut d, &[0, 1, 2, 3, 4]);
        assert_eq!(
            bars(&d),
            [
                (ids[0], RED, false, 2),
                (ids[2], BLUE, false, 2),
                (ids[4], GREEN, false, 1)
            ]
        );
        // Between two of a thread that are one block, as the machine
        // sews them with nothing between, one of another thread hidden
        // is in that block.
        let mut between = Design::new("t");
        let mut line =
            |y: f64, color: Color| between.add(Object::new(Path::line(pt(0.0, y), pt(10.0, y)), run(), color));
        let (first, blue, second) = (line(0.0, RED), line(5.0, BLUE), line(10.0, RED));
        between.object_mut(blue).unwrap().hidden = true;
        let steps = plan(&between).sequence(&between);
        assert_eq!(
            steps.iter().map(|step| step.object).collect::<Vec<_>>(),
            [first, blue, second]
        );
        assert_eq!(bars(&between), [(first, RED, true, 2)]);
        // A stop after the first red: the second, hidden, would be a
        // block after it, of its own.
        hide(&mut d, &[1]);
        d.object_mut(ids[0]).unwrap().set_after(After::Stop);
        assert_eq!(
            bars(&d),
            [
                (ids[0], RED, true, 1),
                (ids[1], RED, false, 1),
                (ids[2], BLUE, true, 2),
                (ids[4], GREEN, true, 1)
            ]
        );
    }

    #[test]
    fn what_the_thread_does_after_an_object_is_one_thing_said_of_it() {
        let mut object = Object::new(Path::line(pt(0.0, 0.0), pt(10.0, 0.0)), run(), RED);
        // Nothing asked: a cut.
        assert_eq!(object.after(), After::Trim);
        for after in [After::Jump, After::Run, After::Stop, After::Trim] {
            object.set_after(after);
            assert_eq!(object.after(), after);
            // (One of them at a time.)
            let said = [object.trim_after, object.stop_after, object.carry_after.is_some()];
            assert_eq!(said.iter().filter(|said| **said).count(), 1, "{after:?}");
        }
        // A way drawn by hand to the next is a way sewn on to it, and
        // kept while it's that still.
        let along = Carry::Along(vec![pt(10.0, 0.0), pt(12.0, 3.0)]);
        object.set_after(After::Run);
        object.carry_after = Some(along.clone());
        assert_eq!(object.after(), After::Run);
        object.set_after(After::Run);
        assert_eq!(object.carry_after, Some(along));
        object.set_after(After::Jump);
        assert_eq!(object.carry_after, Some(Carry::Jump));
    }

    #[test]
    fn what_the_thread_does_after_an_object_can_be_left_to_the_plan_again() {
        let mut d = Design::new("t");
        let a = d.add(Object::new(Path::line(pt(0.0, 0.0), pt(10.0, 0.0)), run(), RED));
        d.add(Object::new(Path::line(pt(10.0, 0.5), pt(10.0, 10.0)), run(), RED));
        // Nothing said, it's the plan's: the next a hop away is sewn
        // straight on to.
        assert_eq!(d.objects[0].said_after(), None);
        assert_eq!(plan(&d).blocks[0].runs.len(), 1);
        // A cut said is said, though it's what the plan does elsewhere.
        d.object_mut(a).unwrap().set_after(After::Trim);
        assert_eq!(d.objects[0].said_after(), Some(After::Trim));
        assert_eq!(plan(&d).blocks[0].runs.len(), 2);
        for after in [After::Jump, After::Run, After::Stop] {
            d.object_mut(a).unwrap().set_after(after);
            assert_eq!(d.objects[0].said_after(), Some(after));
        }
        // Left to the plan again: nothing's said, and it's sewn on.
        d.object_mut(a).unwrap().carry_after = Some(Carry::Along(vec![pt(12.0, 3.0)]));
        d.object_mut(a).unwrap().plan_after();
        let left = &d.objects[0];
        assert_eq!(left.said_after(), None);
        assert!(!left.trim_after && !left.stop_after && left.carry_after.is_none());
        let p = plan(&d);
        assert_eq!((p.blocks.len(), p.blocks[0].runs.len()), (1, 1));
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
        // Without sewing, the needle goes from the end of each to the
        // start of the next: over the cut, and over the stop.
        let jumps = p.jumps();
        assert_eq!(jumps.len(), 2);
        let near =
            |jump: (Point, Point), from: Point, to: Point| jump.0.distance(from) < 0.3 && jump.1.distance(to) < 0.3;
        assert!(near(jumps[0], pt(10.0, 0.0), pt(10.0, 0.5)), "{jumps:?}");
        assert!(near(jumps[1], pt(10.0, 10.0), pt(10.0, 10.5)), "{jumps:?}");
        // What happens at each, and after how many needle points: the
        // cut after the first object's, the stop after the second's.
        let events = p.events();
        let kinds: Vec<Between> = events.iter().map(|event| event.kind).collect();
        assert_eq!(kinds, [Between::Trim, Between::Stop]);
        assert!(events.iter().all(|event| !event.another), "one thread all through");
        assert!(p.blocks[1].stop_asked);
        let sewn: Vec<usize> = p.runs().map(|run| run.points.len()).collect();
        assert_eq!(events[0].at, sewn[0]);
        assert_eq!(events[1].at, sewn[0] + sewn[1]);
        assert_eq!((events[1].from, events[1].to), jumps[1]);
        // One thread, in two of the machine's blocks.
        assert_eq!(p.threads(), [(RED, sewn[0] + sewn[1]), (RED, sewn[2])]);
        // The needle is where the last point sewn is.
        assert_eq!(p.needle(0), None);
        assert_eq!(p.needle(1), Some(p.blocks[0].runs[0].points[0]));
        assert_eq!(p.needle(sewn[0]), Some(events[0].from));
        assert_eq!(p.needle(sewn[0] + 1), Some(events[0].to));
        let last = p.blocks[1].runs[0].points.last().copied();
        assert_eq!(p.needle(p.stitch_count()), last);
        assert_eq!(p.needle(p.stitch_count() + 5), last);
        d.object_mut(c).unwrap().hidden = true;
        assert_eq!(plan(&d).blocks.len(), 1);
        assert_eq!(plan(&d).jumps().len(), 1);
        // Another thread from the second object on: the first's is cut
        // there, asked for or not.
        d.object_mut(b).unwrap().thread = BLUE;
        d.object_mut(a).unwrap().trim_after = false;
        let between = |d: &Design| -> Vec<(Between, bool)> {
            (plan(d).events().iter())
                .map(|event| (event.kind, event.another))
                .collect()
        };
        assert_eq!(between(&d), [(Between::Trim, true)]);
        // A stop is a stop before another thread as before more of the
        // same: the machine stops for the thread anyway, and the plan
        // still says it was asked to.
        d.object_mut(c).unwrap().hidden = false;
        assert_eq!(between(&d), [(Between::Trim, true), (Between::Stop, true)]);
        let p = plan(&d);
        assert!(!p.blocks[2].stop_before && p.blocks[2].stop_asked && !p.blocks[1].stop_asked);
        let stats = p.stats();
        assert_eq!((stats.color_changes, stats.stops), (2, 0));
        // And kept in a plan's file.
        let kept = crate::formats::read_plan(&crate::formats::write_plan(&p)).unwrap();
        assert_eq!(kept.blocks, p.blocks);
        // A stop with nothing sewn before it isn't one.
        d.object_mut(a).unwrap().hidden = true;
        assert_eq!(between(&d), [(Between::Stop, true)]);
        d.object_mut(b).unwrap().hidden = true;
        assert!(between(&d).is_empty());
        assert!(!plan(&d).blocks[0].stop_asked);
    }

    #[test]
    fn the_thread_is_cut_before_an_object_or_sewn_to_it_by_a_way_drawn() {
        let line = |x: f64| Object::new(Path::line(pt(x, 0.0), pt(x + 10.0, 0.0)), run(), RED);
        let mut d = Design::new("t");
        let ids = [d.add(line(0.0)), d.add(line(10.5))];
        // Half a millimetre on: sewn straight on, unless a cut is asked.
        assert_eq!(plan(&d).blocks[0].runs.len(), 1);
        d.object_mut(ids[1]).unwrap().trim_before = true;
        assert_eq!((plan(&d).blocks[0].runs.len(), plan(&d).stats().trims), (2, 1));
        // 20 mm on, by a way that goes round by a point 10 mm down.
        let mut d = Design::new("t");
        let ids = [d.add(line(0.0)), d.add(line(30.0))];
        d.object_mut(ids[0]).unwrap().carry_after = Some(Carry::Along(vec![pt(20.0, 10.0)]));
        let p = plan(&d);
        let runs = &p.blocks[0].runs;
        assert_eq!((runs.len(), p.stats().trims), (1, 0));
        let way: Vec<Point> = (0..runs[0].points.len())
            .filter(|&i| runs[0].span_at(i).is_some_and(|s| s.layer == Layer::Travel))
            .map(|i| runs[0].points[i])
            .collect();
        assert!(way.contains(&pt(20.0, 10.0)) && way.len() >= 10, "{way:?}");
        let on = |p: Point, a: Point, b: Point| crate::geom::distance_to_segment(p, a, b).0 < 1e-9;
        let corner = pt(20.0, 10.0);
        assert!(
            way.iter()
                .all(|&p| on(p, pt(10.0, 0.0), corner) || on(p, corner, pt(30.0, 0.0)))
        );
        assert!(longest(&p) <= RUN_TO_NEXT + 1e-9);
        // The way moves with the object it leaves.
        d.object_mut(ids[0])
            .unwrap()
            .transform(crate::geom::Transform::translate(pt(0.0, 5.0)));
        assert_eq!(d.objects[0].carry_after, Some(Carry::Along(vec![pt(20.0, 15.0)])));
    }

    #[test]
    fn whats_kept_is_sewn_whole_under_the_fill_over_it() {
        let mut d = Design::new("t");
        let under = d.add(Object::new(rect(0.0, 0.0, 30.0, 30.0), fill(), RED));
        d.add(Object::new(rect(10.0, 10.0, 30.0, 30.0), fill(), BLUE));
        let cut_back = plan(&d).object_stitches()[&under];
        d.object_mut(under).unwrap().keep = true;
        let whole = plan(&d).object_stitches()[&under];
        assert!(whole as f64 > cut_back as f64 * 1.3, "{cut_back} then {whole}");
        d.settings.remove_overlaps = false;
        assert_eq!(plan(&d).object_stitches()[&under], whole);
    }

    #[test]
    fn a_gap_is_sewn_across_where_the_thread_blends_into_whats_under_it() {
        // Two lines 10 mm apart on a red fill, in a thread of their own.
        let on_red = |thread: Color, blend: f64| {
            let line = |x: f64| Object::new(Path::line(pt(x, 10.0), pt(x + 10.0, 10.0)), run(), thread);
            let mut d = Design::new("t");
            d.settings.blend = blend;
            d.add(Object::new(rect(0.0, 0.0, 60.0, 20.0), fill(), RED));
            let ids = [d.add(line(10.0)), d.add(line(30.0))];
            let p = plan(&d);
            let sewn: usize = ids.iter().map(|id| p.object_stitches()[id]).sum();
            (p.stats().trims, sewn)
        };
        let nearly_red = Color::rgb(205, 36, 34);
        let (cut, plain) = on_red(nearly_red, 0.0);
        let (blended, more) = on_red(nearly_red, 15.0);
        assert_eq!((cut - blended, more - plain), (1, 3));
        // Too far for what was asked, it's cut as before.
        assert_eq!(on_red(nearly_red, 8.0), (cut, plain));
        // Blue shows on red: cut, however far blending may go.
        assert_eq!(on_red(BLUE, 15.0), on_red(BLUE, 0.0));
        // And on bare cloth, a thread the cloth's own color is sewn across.
        let on_cloth = |cloth: Color| {
            let line = |x: f64| Object::new(Path::line(pt(x, 10.0), pt(x + 10.0, 10.0)), run(), RED);
            let mut d = Design::new("t");
            d.settings.blend = 15.0;
            d.view.cloth = Some(cloth);
            d.add(line(10.0));
            d.add(line(30.0));
            plan(&d).stats().trims
        };
        assert_eq!((on_cloth(RED), on_cloth(Color::rgb(250, 250, 250))), (0, 1));
    }

    #[test]
    fn the_thread_is_carried_or_sewn_on_to_the_next_object_when_its_asked() {
        use crate::formats::{Op, Stream};
        use crate::model::Lock;
        let line = |x: f64| Object::new(Path::line(pt(x, 0.0), pt(x + 10.0, 0.0)), run(), RED);
        let mut d = Design::new("t");
        let ids = [d.add(line(0.0)), d.add(line(30.0)), d.add(line(60.0))];
        // Left to itself: cut between them, each 20 mm from the last.
        let cut = plan(&d);
        assert_eq!((cut.blocks[0].runs.len(), cut.stats().trims), (3, 2));
        assert!(cut.runs().all(|r| !r.carried));
        // Carried from the first to the second, sewn from there to the third.
        d.object_mut(ids[0]).unwrap().carry_after = Some(Carry::Jump);
        d.object_mut(ids[1]).unwrap().carry_after = Some(Carry::Run);
        let p = plan(&d);
        let runs = &p.blocks[0].runs;
        assert_eq!((runs.len(), p.stats().trims), (2, 0));
        assert!(!runs[0].carried && runs[1].carried);
        // Eight stitches of 2.5 mm across the 20 mm, the third object's.
        let linked: Vec<usize> = (0..runs[1].points.len())
            .filter(|&i| runs[1].span_at(i).is_some_and(|s| s.layer == Layer::Travel))
            .collect();
        assert_eq!(linked.len(), 7);
        assert!(linked.iter().all(|&i| runs[1].span_at(i).unwrap().object == ids[2]));
        assert!((longest(&p) - 2.5).abs() < 1e-9);
        assert_eq!(p.stitch_count(), cut.stitch_count() + 7);
        // In the machine's file: no cut where it's carried, only the
        // needle moved.
        let ops = |plan: &StitchPlan| {
            let stream = Stream::from_plan(plan, Lock::default(), 121);
            (stream.count(Op::Trim), stream.count(Op::Jump))
        };
        assert_eq!(ops(&cut).0, 3);
        assert_eq!(ops(&p).0, 1);
        assert!(ops(&p).1 >= 2);
        // A cut asked for comes first, and so does another thread.
        d.object_mut(ids[0]).unwrap().trim_after = true;
        d.object_mut(ids[2]).unwrap().thread = BLUE;
        let p = plan(&d);
        assert_eq!((p.blocks.len(), p.blocks[0].runs.len(), p.stats().trims), (2, 2, 1));
        assert!(p.runs().all(|r| !r.carried));
        assert_eq!(p.stitch_count(), cut.stitch_count());
    }

    #[test]
    fn a_flows_strokes_are_joined_cut_or_carried_as_its_connection_says() {
        use crate::formats::{Op, Stream};
        use crate::model::{FlowJoin, FlowStitch, Lock};
        use crate::stitch::flow;
        let sewn_as = |connection: FlowJoin| {
            let set = FlowStitch {
                connection,
                ..FlowStitch::default()
            };
            let mut d = Design::new("t");
            let id = d.add(Object::new(rect(0.0, 0.0, 40.0, 40.0), Stitch::Flow(set.clone()), RED));
            let area = d.object(id).unwrap().area();
            (plan(&d), flow::flow(&area, &set.params()).strokes)
        };
        let gaps = |plan: &StitchPlan| -> Vec<(f64, bool)> {
            let runs = &plan.blocks[0].runs;
            (runs.windows(2))
                .map(|two| {
                    (
                        two[0].points[two[0].points.len() - 1].distance(two[1].points[0]),
                        two[1].carried,
                    )
                })
                .collect()
        };
        for connection in [FlowJoin::Auto, FlowJoin::Jump, FlowJoin::Connected, FlowJoin::Trim] {
            let (p, strokes) = sewn_as(connection);
            assert!(
                strokes > 100 && p.notes.is_empty(),
                "{connection:?}: {strokes} {:?}",
                p.notes
            );
            assert_eq!(p.blocks.len(), 1);
            let runs = &p.blocks[0].runs;
            // Whatever the thread does between them, every stitch is
            // in the shape, and none is longer than the stitch asked
            // for: nothing's sewn from one stroke to another but a way
            // the flow itself made.
            for run in runs {
                assert!(
                    (run.points.iter())
                        .all(|at| (-1e-6..=40.0 + 1e-6).contains(&at.x) && (-1e-6..=40.0 + 1e-6).contains(&at.y)),
                    "{connection:?}"
                );
            }
            assert!(longest(&p) <= 2.0 + 1e-6, "{connection:?}: {}", longest(&p));
            let between = gaps(&p);
            // In the machine's file: a cut for each there is in the
            // plan and one at the end, and none where it's carried.
            let stream = Stream::from_plan(&p, Lock::default(), 121);
            assert_eq!(stream.count(Op::Trim), p.stats().trims + 1, "{connection:?}");
            match connection {
                // A cut after every stroke.
                FlowJoin::Trim => {
                    assert_eq!((runs.len(), p.stats().trims), (strokes, strokes - 1));
                    assert!(between.iter().all(|(_, carried)| !carried));
                }
                // Every stroke apart: carried to the next where that's
                // no further than the jump, cut where it's further.
                // (A hop between two is sewn across, as anywhere.)
                FlowJoin::Jump => {
                    assert!(
                        runs.len() <= strokes && runs.len() * 10 > strokes * 8,
                        "{} of {strokes}",
                        runs.len()
                    );
                    assert!(
                        (between.iter()).all(|(far, carried)| *far > HOP && *carried == (*far <= 3.0)),
                        "{between:?}"
                    );
                    let carried = between.iter().filter(|(_, carried)| *carried).count();
                    assert!(carried > strokes / 2, "{carried} of {strokes}");
                    assert_eq!(p.stats().trims, runs.len() - 1 - carried);
                }
                // Strokes sewn on to one another where they're in line,
                // and a cut between the lengths (but for a hop, sewn
                // across as anywhere): no thread lies across.
                FlowJoin::Auto => {
                    assert!(runs.len() * 10 < strokes * 7, "{} of {strokes}", runs.len());
                    assert!(
                        between.iter().all(|(far, carried)| !carried && *far > HOP),
                        "{between:?}"
                    );
                    assert_eq!(p.stats().trims, runs.len() - 1);
                }
                // The fewest cuts.
                FlowJoin::Connected => {
                    assert!(runs.len() * 5 < strokes, "{} of {strokes}", runs.len());
                    assert!(between.iter().all(|(_, carried)| !carried));
                }
            }
        }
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
    fn a_letter_in_satin_is_a_column_for_each_stroke() {
        use crate::model::Lettering;
        let fonts = crate::text::testing::fonts();
        let mut h = crate::text::object(Lettering::new("H", "Graduate", 20.0), &fonts, RED).unwrap();
        h.stitch = Stitch::Satin(SatinStitch::auto());
        let outline = h.area();
        let mut d = Design::new("t");
        d.add(h.clone());
        let p = plan(&d);
        assert!(p.notes.is_empty(), "{:?}", p.notes);
        // Satin, not a fill's rows: nearly every stitch on top goes from
        // one side of a stroke to the other, and none is long.
        assert!(p.stitch_count() > 200);
        assert!(longest(&p) < 7.5, "{}", longest(&p));
        // All of it on the letter (a little over the edge, for the pull).
        let near = outline.offset(0.8);
        assert!(p.runs().flat_map(|r| &r.points).all(|&q| near.contains(q)));
        // The same letter as a fill takes more thread cuts or more rows:
        // what's certain is that the two aren't the same stitches.
        let mut filled = Design::new("t");
        h.stitch = fill();
        filled.add(h);
        assert_ne!(plan(&filled).stitch_count(), p.stitch_count());
    }

    #[test]
    fn the_thread_does_as_its_asked_between_two_letters() {
        use crate::model::{Lettering, Link};
        let fonts = crate::text::testing::fonts();
        // An I and an L, a few millimetres apart, in running stitch
        // round their outlines; then with a word said of the way from
        // the one to the other.
        let sewn = |how: Option<Link>, connect: f64| {
            let mut words = Lettering::new("IL", "Graduate", 20.0);
            words.link(0, how);
            let mut letters = crate::text::object(words, &fonts, RED).unwrap();
            letters.stitch = run();
            let mut d = Design::new("t");
            d.settings.connect = connect;
            d.add(letters);
            plan(&d)
        };
        let boxes = crate::text::letters(&Lettering::new("IL", "Graduate", 20.0), &fonts).unwrap();
        let gap = boxes[1].corners[0].x - boxes[0].corners[1].x;
        assert!(gap > HOP && gap < 6.0, "{gap}");
        // Left to the planner: cut, as it's further than a hop.
        let usual = sewn(None, 0.0);
        assert_eq!((usual.blocks[0].runs.len(), usual.blocks[0].cuts()), (2, 1));
        // Run: sewn across, in one length of thread.
        let run_over = sewn(Some(Link::Run), 0.0);
        assert_eq!(run_over.blocks[0].runs.len(), 1);
        assert!(
            run_over.blocks[0].runs[0]
                .spans
                .iter()
                .any(|s| s.layer == Layer::Travel)
        );
        assert!(run_over.stitch_count() > usual.stitch_count());
        // Jump: carried over, the thread left to snip by hand.
        let jumped = sewn(Some(Link::Jump), 0.0);
        assert_eq!((jumped.blocks[0].runs.len(), jumped.blocks[0].cuts()), (2, 0));
        assert!(jumped.blocks[0].runs[1].carried);
        // Trim: cut, even where the planner would sew straight on.
        let joined = sewn(None, 30.0);
        assert_eq!(joined.blocks[0].runs.len(), 1);
        let cut = sewn(Some(Link::Trim), 30.0);
        assert_eq!((cut.blocks[0].runs.len(), cut.blocks[0].cuts()), (2, 1));
    }

    #[test]
    fn a_shape_with_no_strokes_asked_for_in_satin_is_filled_and_says_so() {
        let mut d = Design::new("t");
        d.add(Object::new(
            rect(0.0, 0.0, 30.0, 30.0),
            Stitch::Satin(SatinStitch::auto()),
            RED,
        ));
        let p = plan(&d);
        assert_eq!(p.notes.len(), 1);
        assert!(
            p.notes[0].message.ends_with("it's sewn as a fill."),
            "{}",
            p.notes[0].message
        );
        let mut filled = Design::new("t");
        filled.add(Object::new(rect(0.0, 0.0, 30.0, 30.0), fill(), RED));
        assert_eq!(p.stitch_count(), plan(&filled).stitch_count());
    }

    #[test]
    fn a_satin_in_several_threads_is_a_strip_and_a_block_for_each() {
        use crate::model::SatinCorners;
        let (gold, navy) = (Color::rgb(230, 180, 40), Color::rgb(20, 20, 90));
        let band = |colors: Vec<Color>| {
            let mut d = Design::new("t");
            d.add(Object::new(
                Path::line(pt(0.0, 0.0), pt(40.0, 0.0)),
                Stitch::Satin(SatinStitch {
                    colors,
                    ..SatinStitch::of_width(6.0)
                }),
                RED,
            ));
            d
        };
        let d = band(vec![gold, navy]);
        // Its own thread first, then the others, each a third across.
        assert_eq!(d.threads(), vec![RED, gold, navy]);
        let p = plan(&d);
        assert!(p.notes.is_empty(), "{:?}", p.notes);
        assert_eq!(
            p.blocks.iter().map(|b| b.color).collect::<Vec<_>>(),
            vec![RED, gold, navy]
        );
        for (k, block) in p.blocks.iter().enumerate() {
            let (low, high) = (-3.0 + 2.0 * k as f64, -1.0 + 2.0 * k as f64);
            let points: Vec<Point> = block.runs.iter().flat_map(|r| r.points.iter().copied()).collect();
            assert!(points.len() > 100);
            // (Pulled a little wider than it's drawn.)
            assert!(points.iter().all(|p| p.y > low - 0.4 && p.y < high + 0.4), "{k}");
            let (top, bottom) = points
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(t, b), p| (t.min(p.y), b.max(p.y)));
            assert!(top < low + 0.2 && bottom > high - 0.2, "{k}: {top} {bottom}");
        }
        // No more than four; and with none it's the one thread, as ever.
        let many = band(vec![gold, navy, gold, navy, gold]);
        assert_eq!(plan(&many).blocks.len(), SatinStitch::MOST_THREADS);
        assert_eq!(plan(&band(Vec::new())).blocks.len(), 1);

        // Sharp corners cut it into a column for each stretch, all in
        // the one thread; and each kind of corner covers the corner.
        let corner = |corners: SatinCorners| {
            let mut d = Design::new("t");
            d.add(Object::new(
                Path::polyline(&[pt(0.0, 0.0), pt(0.0, 30.0), pt(30.0, 30.0)], false),
                Stitch::Satin(SatinStitch {
                    corners,
                    ..SatinStitch::of_width(6.0)
                }),
                RED,
            ));
            plan(&d)
        };
        for how in [
            SatinCorners::Auto,
            SatinCorners::Mitred,
            SatinCorners::Cut,
            SatinCorners::Overlap,
        ] {
            let p = corner(how);
            assert!(p.notes.is_empty() && p.blocks.len() == 1, "{how:?}");
            let points: Vec<Point> = p.blocks[0].runs.iter().flat_map(|r| r.points.iter().copied()).collect();
            let reach = points.iter().map(|p| p.y - p.x).fold(f64::NEG_INFINITY, f64::max);
            assert!(reach > 34.0, "{how:?}: {reach}");
            assert!(points.iter().all(|p| p.x > -3.6 && p.y < 33.6), "{how:?}");
        }
        // Overlapped, the corner is sewn twice: more stitches than cut.
        assert!(corner(SatinCorners::Overlap).stitch_count() > corner(SatinCorners::Cut).stitch_count());
    }

    #[test]
    fn a_turning_fills_rows_turn_with_the_shape() {
        use crate::model::FillUnderlay;
        // Half a ring 16 wide round the origin.
        let arch = Path::from_svg("M -30 0 A 30 30 0 0 1 30 0 L 14 0 A 14 14 0 0 0 -14 0 Z").unwrap();
        let sewn = |turning: bool, underlay: Option<FillUnderlay>| {
            let mut d = Design::new("t");
            d.add(Object::new(
                arch.clone(),
                Stitch::Fill(FillStitch {
                    turning,
                    underlay,
                    ..FillStitch::default()
                }),
                RED,
            ));
            plan(&d)
        };
        let p = sewn(true, Some(FillUnderlay::NONE));
        assert!(p.notes.is_empty(), "{:?}", p.notes);
        // No stitch longer than a fill's, though the stroke is 16 wide;
        // and all of them across it: toward the middle of the ring or
        // away, whichever part of the arch they're in.
        assert!(longest(&p) <= 3.0 + 0.5, "{}", longest(&p));
        let points: Vec<Point> = p.runs().flat_map(|r| r.points.iter().copied()).collect();
        let (mut across, mut along) = (0, 0);
        for pair in points.windows(2) {
            let (step, out) = (pair[1] - pair[0], pair[0].midpoint(pair[1]).normalized());
            if step.length() > 1.0 && pair[0].y < -10.0 && pair[1].y < -10.0 {
                if step.normalized().dot(out).abs() > 0.97 {
                    across += 1;
                } else {
                    along += 1;
                }
            }
        }
        assert!(across > 1500 && along * 50 < across, "{across} {along}");
        // (Into each end they turn to lie along the cut.)
        let level = |pair: &[Point]| pair[0].y > -0.6 && pair[1].y > -0.6 && pair[0].distance(pair[1]) > 1.0;
        assert!(points.windows(2).filter(|pair| level(pair)).count() >= 8);
        // From its inside edge to its outside, all the way round.
        let reach = |from: f64, to: f64| points.iter().any(|q| q.length() > from && q.length() < to);
        assert!(reach(13.5, 14.4) && reach(29.8, 30.6) && !reach(0.0, 13.4) && !reach(30.7, 99.0));
        // Straight rows don't: they're level everywhere.
        let level = sewn(false, Some(FillUnderlay::NONE));
        let slanted = (level.runs().flat_map(|r| r.points.windows(2)))
            .filter(|pair| pair[0].distance(pair[1]) > 2.0 && (pair[1].y - pair[0].y).abs() > 0.5)
            .count();
        assert!(slanted < 20, "{slanted}");
        // Underlay left to the cloth goes under it, in stitches no longer.
        let under = sewn(true, None);
        assert!(under.stitch_count() > p.stitch_count() + 50);
        assert!(under.runs().any(|r| r.spans.iter().any(|s| s.layer == Layer::Underlay)));
        assert!(longest(&under) <= 3.0 + 0.5, "{}", longest(&under));
    }

    #[test]
    fn stitches_set_by_hand_are_sewn_as_they_are() {
        let mut d = Design::new("t");
        let first = d.add(Object::new(rect(0.0, 0.0, 20.0, 10.0), fill(), RED));
        let second = d.add(Object::new(rect(21.0, 0.0, 20.0, 10.0), fill(), RED));
        let made = plan(&d);
        // An object's stitches as the engine makes them: its lengths of
        // thread, underlay and top told apart.
        let runs = stitches_of(&d, first).unwrap();
        assert_eq!(runs.len(), 1);
        let layers: Vec<Layer> = runs[0].layers.iter().map(|(_, layer)| *layer).collect();
        assert_eq!(layers, vec![Layer::Underlay, Layer::Top]);
        let of = |p: &StitchPlan, id: ObjectId| -> usize {
            (p.runs().flat_map(|r| r.spans.iter().map(move |s| (r, s))))
                .filter(|(_, s)| s.object == id)
                .map(|(r, s)| {
                    let next = r
                        .spans
                        .iter()
                        .find(|n| n.start > s.start)
                        .map_or(r.points.len(), |n| n.start);
                    next - s.start
                })
                .sum()
        };
        assert_eq!(runs[0].points.len(), of(&made, first));
        // (Read out of the stitches there are already, they're the same.)
        assert_eq!(stitches_in(&made, &d, first).unwrap(), runs);
        // Given back as they are, the design sews as it did.
        d.set_stitches(first, runs.clone()).unwrap();
        assert_eq!(plan(&d), made);
        assert_eq!(stitches_of(&d, first).unwrap(), runs);

        // Set another way, that's what's sewn: three stitches, the
        // thread cut, two more; and the next object after a cut too,
        // the needle left far from it.
        let by_hand = vec![
            StitchRun {
                points: vec![pt(0.0, 0.0), pt(0.3, 0.0), pt(3.0, 0.0), pt(3.0, 3.0)],
                layers: vec![(0, Layer::Underlay), (2, Layer::Top)],
            },
            StitchRun::of(vec![pt(0.0, 8.0), pt(2.0, 8.0), pt(4.0, 8.0)], Layer::Top),
        ];
        d.set_stitches(first, by_hand.clone()).unwrap();
        let p = plan(&d);
        assert!(p.notes.is_empty());
        assert_eq!(stitches_in(&p, &d, first).unwrap(), by_hand);
        let block = &p.blocks[0];
        assert_eq!(block.runs.len(), 3);
        // (Not even a stitch shorter than the machine's shortest is
        // merged away: it was put there.)
        assert_eq!(block.runs[0].points, by_hand[0].points);
        assert_eq!(block.runs[1].points, by_hand[1].points);
        let spans: Vec<(usize, Layer)> = block.runs[0].spans.iter().map(|s| (s.start, s.layer)).collect();
        assert_eq!(spans, by_hand[0].layers);
        assert!(block.runs[2].spans.iter().all(|s| s.object == second));
        assert_eq!(of(&p, second), of(&made, second));

        // Reshaped since, it's sewn as the engine makes it, and says so;
        // the stale stitches dropped, it says nothing.
        d.object_mut(first).unwrap().path = rect(0.0, 0.0, 20.0, 12.0);
        let p = plan(&d);
        assert_eq!(p.notes.len(), 1);
        assert!(p.notes[0].object == first && p.notes[0].message.contains("set by hand"));
        assert!(of(&p, first) > 100);
        assert_eq!(d.drop_stale_stitches(), vec![first]);
        assert!(plan(&d).notes.is_empty());

        // What has no stitches of its own to start from says why.
        let mut tiny = Design::new("t");
        let speck = tiny.add(Object::new(rect(0.0, 0.0, 0.1, 0.1), fill(), RED));
        assert_eq!(stitches_of(&tiny, speck), Err(NoStitchEdit::NothingSewn));
        assert_eq!(stitches_of(&tiny, ObjectId(9)), Err(NoStitchEdit::NoObject));
    }

    #[test]
    fn a_tartan_is_a_block_for_each_of_its_threads() {
        use crate::model::{Stripe, TartanStitch};
        let (green, navy) = (Color::rgb(0, 80, 40), Color::rgb(20, 20, 90));
        let stripe = |color, width| Stripe { color, width };
        let mut d = Design::new("t");
        d.add(Object::new(
            rect(0.0, 0.0, 30.0, 30.0),
            Stitch::Tartan(TartanStitch {
                sett: vec![stripe(green, 6.0), stripe(navy, 4.0), stripe(green, 1.0)],
                ..TartanStitch::default()
            }),
            RED,
        ));
        // Its threads are its stripes', each sewn once; its own isn't.
        assert_eq!(d.threads(), vec![green, navy]);
        let p = plan(&d);
        assert_eq!(p.blocks.iter().map(|b| b.color).collect::<Vec<_>>(), vec![green, navy]);
        assert!(p.notes.is_empty());
        assert!(
            p.blocks
                .iter()
                .all(|b| b.runs.iter().map(|r| r.points.len()).sum::<usize>() > 100)
        );
        // With no stripes there's nothing to sew, and it says so.
        let mut bare = Design::new("t");
        bare.add(Object::new(
            rect(0.0, 0.0, 30.0, 30.0),
            Stitch::Tartan(TartanStitch::default()),
            RED,
        ));
        let p = plan(&bare);
        assert!(p.is_empty() && p.notes.len() == 1);
    }

    #[test]
    fn open_covers_are_single_lines() {
        use crate::model::{ContourStitch, MeanderStitch, MotifStitch, RippleStitch};
        let one = |stitch: Stitch| {
            let mut d = Design::new("t");
            d.add(Object::new(rect(0.0, 0.0, 30.0, 30.0), stitch, RED));
            plan(&d)
        };
        // A meander and a spiral are each one length of thread.
        let meander = one(Stitch::Meander(MeanderStitch::default()));
        assert_eq!(meander.stats().trims, 0);
        assert!(meander.stitch_count() > 100 && longest(&meander) < 3.0);
        let spiral = |spiral| {
            one(Stitch::Ripple(RippleStitch {
                spiral,
                ..RippleStitch::default()
            }))
        };
        assert_eq!(spiral(true).stats().trims, 0);
        assert!(longest(&spiral(true)) < 3.0);
        // Ripples as rings are cut from one to the next: nothing hides
        // the thread between them.
        assert!(spiral(false).stats().trims >= 5);
        // A close contour's rings are joined out of sight, and its spiral
        // is the same cover in one go.
        let contour = |spiral| {
            one(Stitch::Contour(ContourStitch {
                spiral,
                ..ContourStitch::default()
            }))
        };
        assert_eq!(contour(false).stats().trims, 0);
        assert_eq!(contour(true).stats().trims, 0);
        // Rows of a motif: a length of thread each.
        let motif = one(Stitch::Motif(MotifStitch::default()));
        assert_eq!(motif.runs().count(), 6);
        // In a bean stitch each of its stitches is sewn three times, or
        // five, in as many lengths of thread and in the same holes.
        let beans = |bean| {
            one(Stitch::Motif(MotifStitch {
                bean,
                ..MotifStitch::default()
            }))
        };
        let stitches = motif.stitch_count() - 6;
        for (bean, times) in [(3, 3), (5, 5), (2, 3), (9, 5)] {
            let sewn = beans(bean);
            assert_eq!(sewn.runs().count(), 6, "{bean}");
            assert_eq!(sewn.stitch_count(), times * stitches + 6, "{bean}");
            assert_eq!(sewn.bounds(), motif.bounds());
        }
        assert_eq!(beans(1), motif);
        assert_eq!(beans(0), motif);
        // A fill that fades takes fewer stitches than one that doesn't.
        let fade = |fade| {
            one(Stitch::Fill(FillStitch {
                fade,
                ..FillStitch::default()
            }))
            .stitch_count()
        };
        assert!(fade(100.0) < fade(0.0) / 2 && fade(50.0) < fade(0.0) && fade(-100.0) == fade(100.0));
    }

    #[test]
    fn an_object_starts_and_ends_where_its_asked_to() {
        // A line, with the needle left at its right end by the one before.
        let mut d = Design::new("t");
        d.add(Object::new(Path::line(pt(0.0, 5.0), pt(30.0, 5.0)), run(), RED));
        let line = d.add(Object::new(Path::line(pt(0.0, 0.0), pt(30.0, 0.0)), run(), RED));
        let ends = |d: &Design| {
            let p = plan(d);
            let own: Vec<Point> = p.steps().filter(|s| s.object == line).map(|s| s.point).collect();
            (own[0], own[own.len() - 1])
        };
        assert_eq!(ends(&d), (pt(30.0, 0.0), pt(0.0, 0.0)));
        // Told to end at the right, it's sewn from the left.
        d.object_mut(line).unwrap().end = Some(pt(31.0, 1.0));
        assert_eq!(ends(&d), (pt(0.0, 0.0), pt(30.0, 0.0)));
        // Told to start at the left, the same; and the two move with it.
        let o = d.object_mut(line).unwrap();
        (o.start, o.end) = (Some(pt(1.0, -1.0)), None);
        assert_eq!(ends(&d), (pt(0.0, 0.0), pt(30.0, 0.0)));
        o_moved(&mut d, line);
        // A ring starts and ends at the point nearest where it's asked.
        let mut d = Design::new("t");
        let ring = d.add(Object::new(rect(0.0, 0.0, 20.0, 20.0), run(), RED));
        d.object_mut(ring).unwrap().start = Some(pt(21.0, 21.0));
        let p = plan(&d);
        let pts = &p.blocks[0].runs[0].points;
        assert_eq!((pts[0], pts[pts.len() - 1]), (pt(20.0, 20.0), pt(20.0, 20.0)));
        // A fill ends in the corner it's asked to: its rows are sewn
        // towards it.
        let mut d = Design::new("t");
        let filled = d.add(Object::new(rect(0.0, 0.0, 20.0, 20.0), fill(), RED));
        for corner in [pt(0.0, 0.0), pt(20.0, 20.0)] {
            d.object_mut(filled).unwrap().end = Some(corner);
            let p = plan(&d);
            let last = p.runs().last().unwrap().points.last().copied().unwrap();
            assert!(
                last.distance(corner) < 22.0 && (last.y - corner.y).abs() < 1.0,
                "{last:?} for {corner:?}"
            );
        }
    }

    #[test]
    fn an_objects_parts_are_sewn_in_the_order_asked() {
        // Three lines of one object, one under another: sewn top to
        // bottom as they're drawn, each a part, at a place on it.
        let mut lines = Path::line(pt(0.0, 0.0), pt(20.0, 0.0));
        for y in [10.0, 20.0] {
            lines.subpaths.extend(Path::line(pt(0.0, y), pt(20.0, y)).subpaths);
        }
        let mut d = Design::new("t");
        let alone = d.add(Object::new(Path::line(pt(40.0, 0.0), pt(60.0, 0.0)), run(), RED));
        let id = d.add(Object::new(lines, run(), RED));
        let rows = |d: &Design| -> Vec<f64> {
            let (sewn, parts) = planned(d);
            assert_eq!(sewn, plan(d));
            // (What's sewn in one piece has no parts to put in order.)
            assert!(parts.iter().all(|part| part.object == id && part.object != alone));
            assert!(
                parts
                    .iter()
                    .all(|part| (part.at.x - 10.0).abs() < 2.0 && part.line.len() > 1)
            );
            parts.iter().map(|part| part.at.y).collect()
        };
        assert_eq!(rows(&d), [0.0, 10.0, 20.0]);
        let at = |y: f64| pt(10.0, y);

        // All three said: sewn as they're said, the last over the rest.
        d.object_mut(id).unwrap().order = vec![at(20.0), at(0.0), at(10.0)];
        assert_eq!(rows(&d), [20.0, 0.0, 10.0]);
        // Two said: those two in that order, the third where the plan
        // has it (first, here, being the nearest where the needle is).
        d.object_mut(id).unwrap().order = vec![at(20.0), at(0.0)];
        assert_eq!(rows(&d), [10.0, 20.0, 0.0]);
        // A place said twice is one part's, and a place that's on no
        // part any more says nothing.
        d.object_mut(id).unwrap().order = vec![at(20.0), pt(10.0, 20.3), pt(10.0, 55.0), at(0.0)];
        assert_eq!(rows(&d), [10.0, 20.0, 0.0]);
        // Where it's to end is kept, among the parts that may be last.
        let o = d.object_mut(id).unwrap();
        (o.order, o.end) = (vec![at(10.0), at(20.0)], Some(pt(0.0, 0.0)));
        assert_eq!(rows(&d), [10.0, 20.0, 0.0]);
        o_ended(&mut d, id, pt(0.0, 12.0));
        assert_eq!(rows(&d), [0.0, 10.0, 20.0]);
        // The order moves with the object.
        let o = d.object_mut(id).unwrap();
        (o.order, o.end) = (vec![at(20.0), at(0.0), at(10.0)], None);
        o.transform(crate::geom::Transform::translate(pt(0.0, 100.0)));
        assert_eq!(o.order[0], pt(10.0, 120.0));
        assert_eq!(rows(&d), [120.0, 100.0, 110.0]);

        // A letter in satin: its columns are its parts, and said the
        // other way round they're sewn the other way round.
        let fonts = crate::text::testing::fonts();
        let words = crate::model::Lettering::new("I", "Graduate", 30.0);
        let mut letter = crate::text::object(words, &fonts, RED).unwrap();
        letter.stitch = Stitch::Satin(crate::model::SatinStitch::auto());
        let mut d = Design::new("t");
        let id = d.add(letter);
        let columns: Vec<Point> = planned(&d).1.iter().map(|part| part.at).collect();
        assert!(columns.len() >= 3, "{columns:?}");
        d.object_mut(id).unwrap().order = columns.iter().rev().copied().collect();
        let turned: Vec<Point> = planned(&d).1.iter().map(|part| part.at).collect();
        assert_eq!(turned, columns.iter().rev().copied().collect::<Vec<_>>());
    }

    /// How much carried thread a plan leaves in sight, mm: what lies on
    /// stitches sewn before it with none sewn over it after. (Carried:
    /// every stitch but those of the top, from one of its needle points
    /// to the next.)
    fn carried_in_sight(plan: &StitchPlan) -> f64 {
        let mut thread: Vec<(Point, Point, bool, bool)> = Vec::new();
        for run in plan.blocks.iter().flat_map(|block| &block.runs) {
            let layer = |i: usize| run.span_at(i).map_or(Layer::Top, |span| span.layer);
            for i in 1..run.points.len() {
                let (a, b) = (layer(i - 1), layer(i));
                let top = a == Layer::Top && b == Layer::Top;
                let carried = !top;
                thread.push((run.points[i - 1], run.points[i], carried, top));
            }
        }
        let on = |at: Point, stitches: &[(Point, Point, bool, bool)]| {
            (stitches.iter())
                .filter(|stitch| stitch.3)
                .any(|stitch| polyline::nearest(&[stitch.0, stitch.1], at).is_some_and(|near| near.distance < 0.3))
        };
        let mut seen = 0.0;
        for (k, (from, to, carried, _)) in thread.iter().enumerate() {
            if !carried {
                continue;
            }
            let steps = (from.distance(*to) / 0.25).ceil().max(1.0) as usize;
            for step in 0..steps {
                let at = from.lerp(*to, (step as f64 + 0.5) / steps as f64);
                if on(at, &thread[..k]) && !on(at, &thread[k + 1..]) {
                    seen += from.distance(*to) / steps as f64;
                }
            }
        }
        seen
    }

    /// How many times a plan cuts the thread.
    fn cuts(plan: &StitchPlan) -> usize {
        let runs: usize = plan.blocks.iter().map(|block| block.runs.len()).sum();
        runs.saturating_sub(1)
    }

    #[test]
    fn thread_carried_between_a_satins_parts_isnt_laid_over_one_sewn_already() {
        // A capital I with its two bars: three columns, the stem
        // between the bars.
        let fonts = crate::text::testing::fonts();
        let set = |text: &str| {
            let words = crate::model::Lettering::new(text, "Graduate", 30.0);
            let mut letter = crate::text::object(words, &fonts, RED).unwrap();
            letter.stitch = Stitch::Satin(SatinStitch::auto());
            let mut d = Design::new("t");
            let id = d.add(letter);
            (d, id)
        };
        let (mut d, id) = set("I");
        let (sewn, parts) = planned(&d);
        let parts: Vec<Point> = parts.iter().map(|part| part.at).collect();
        assert_eq!(parts.len(), 3, "{parts:?}");
        // As it's planned, no thread is carried down the stem once it's
        // sewn (it was: a line of it from the top bar to the bottom
        // one, over the stem, in sight): the stem is sewn from the end
        // that leaves the needle beside the bar that comes next. (And
        // with no cut: see the test of a bar sewn in two.)
        assert!(carried_in_sight(&sewn) < 1.5, "{}", carried_in_sight(&sewn));
        assert!(cuts(&sewn) <= 1);
        // The same whatever order its parts are asked for in, and they
        // are sewn in that order.
        for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
            let asked: Vec<Point> = order.iter().map(|k| parts[*k]).collect();
            d.object_mut(id).unwrap().order = asked.clone();
            let (sewn, parts) = planned(&d);
            assert_eq!(parts.iter().map(|part| part.at).collect::<Vec<_>>(), asked);
            assert!(carried_in_sight(&sewn) < 1.5, "{order:?}: {}", carried_in_sight(&sewn));
            assert!(cuts(&sewn) <= 2, "{order:?}: {}", cuts(&sewn));
        }
        // A letter of seven parts, and words: none in sight there
        // either (of the H there were 58 mm). (No cut within a letter:
        // see the test of columns that branch.)
        for (text, most) in [("H", 0), ("BROIDY", 5)] {
            let sewn = plan(&set(text).0);
            assert!(carried_in_sight(&sewn) < 1.5, "{text}: {}", carried_in_sight(&sewn));
            assert!(cuts(&sewn) <= most, "{text}: {}", cuts(&sewn));
        }
        // A ring is sewn in one piece, with no cut, as it was.
        let sewn = plan(&set("O").0);
        assert_eq!((cuts(&sewn), carried_in_sight(&sewn)), (0, 0.0));
    }

    #[test]
    fn a_way_straight_on_is_taken_only_under_satin_still_to_come() {
        // The top of a column 4 mm wide and 10 long, from its end at
        // y 0: a stitch across every 0.35 mm, the first along the end.
        let mut top: Vec<Point> = Vec::new();
        for row in 0..=29 {
            let y = row as f64 * 0.35;
            let (left, right) = (pt(-2.0, y), pt(2.0, y));
            top.extend(if row % 2 == 0 { [right, left] } else { [left, right] });
        }
        let column = lid_of(top);
        // From the middle of its end to where its top begins at the
        // edge, under its first stitch: one stitch, no needle point
        // between.
        assert_eq!(under_coming(pt(0.0, 0.0), pt(2.0, 0.0), &[&column]), Some(vec![]));
        // Across it under its stitches, 5 mm: in stitches of 3 mm at
        // most.
        assert_eq!(
            under_coming(pt(0.0, 1.0), pt(0.0, 6.0), &[&column]),
            Some(vec![pt(0.0, 3.5)])
        );
        // Not where any of it is off the column, on bare cloth, nor
        // with nothing still to come.
        assert_eq!(under_coming(pt(0.0, 0.0), pt(3.0, 0.0), &[&column]), None);
        assert_eq!(under_coming(pt(0.0, -1.0), pt(0.0, 1.0), &[&column]), None);
        assert_eq!(under_coming(pt(0.0, 0.0), pt(2.0, 0.0), &[]), None);
        // Nor along its end a quarter of a millimetre before it, from
        // one side to the other, nor along its edge: half of the thread
        // would lie out from under its stitches. Nor from a place beside
        // it, though all the rest of the way is under it: the thread
        // would show where the needle comes up.
        assert_eq!(under_coming(pt(0.0, -0.3), pt(0.0, 3.0), &[&column]), None);
        assert_eq!(under_coming(pt(-2.0, -0.25), pt(2.0, 0.0), &[&column]), None);
        assert_eq!(under_coming(pt(2.0, 1.0), pt(2.0, 3.0), &[&column]), None);
        // To a column sewn by itself: no further than its longest
        // stitch, 4 mm, though it's all under its top.
        assert_eq!(under_own(pt(0.0, 0.0), pt(2.0, 0.0), &column), Some(vec![]));
        assert_eq!(under_own(pt(0.0, 1.0), pt(0.0, 5.0), &column), Some(vec![pt(0.0, 3.0)]));
        assert_eq!(under_own(pt(0.0, 1.0), pt(0.0, 6.0), &column), None);
        // Nor under an open top, a stitch every 1.2 mm, which hides
        // nothing: not even along one of its stitches.
        let open: Vec<Point> = (0..=8)
            .map(|k| pt(if k % 2 == 0 { 2.0 } else { -2.0 }, k as f64 * 1.2))
            .collect();
        let zigzag = lid_of(open);
        assert_eq!(under_own(pt(0.0, 0.6), pt(2.0, 0.0), &zigzag), None);
    }

    #[test]
    fn a_bar_is_sewn_in_two_from_where_the_stem_meets_it_and_the_thread_isnt_cut() {
        let fonts = crate::text::testing::fonts();
        let set = |text: &str| {
            let words = crate::model::Lettering::new(text, "Graduate", 30.0);
            let mut letter = crate::text::object(words, &fonts, RED).unwrap();
            letter.stitch = Stitch::Satin(SatinStitch::auto());
            let mut d = Design::new("t");
            let id = d.add(letter);
            (d, id)
        };
        // A capital I: its bar is left from its middle, where the stem
        // begins, and not from one of its tips, so the thread goes on
        // into the stem and from the stem into the other bar with no
        // cut (there was one) and none of it in sight.
        let (mut d, id) = set("I");
        let (sewn, parts) = planned(&d);
        let parts: Vec<Point> = parts.iter().map(|part| part.at).collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(cuts(&sewn), 0);
        assert!(carried_in_sight(&sewn) < 1.5, "{}", carried_in_sight(&sewn));
        // Whatever order its parts are asked for in: a bar asked for
        // between the stem and the other bar is the one cut there is.
        let before = sewn.stitch_count() as f64;
        for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
            let asked: Vec<Point> = order.iter().map(|k| parts[*k]).collect();
            d.object_mut(id).unwrap().order = asked.clone();
            let (sewn, parts) = planned(&d);
            assert_eq!(parts.iter().map(|part| part.at).collect::<Vec<_>>(), asked);
            assert!(carried_in_sight(&sewn) < 1.5, "{order:?}: {}", carried_in_sight(&sewn));
            assert!(cuts(&sewn) <= 1, "{order:?}: {}", cuts(&sewn));
            // (As much thread, or little more: the same columns.)
            let now = sewn.stitch_count() as f64;
            assert!((now / before - 1.0).abs() < 0.15, "{order:?}: {before} then {now}");
        }
        // A letter with four bars at the ends of two stems: no cut
        // (there were four, and then two: see the test of columns that
        // branch).
        let sewn = plan(&set("H").0);
        assert_eq!(cuts(&sewn), 0);
        assert!(carried_in_sight(&sewn) < 1.5, "{}", carried_in_sight(&sewn));
        // And every part of the letter is covered as it was: the top
        // stitches reach as far as they did every way.
        let whole = plan(&set("I").0);
        let reach = |plan: &StitchPlan| plan.bounds();
        let (d, id) = set("I");
        let area = d.object(id).unwrap().bounds();
        assert!((reach(&whole).min.x - area.min.x).abs() < 1.0 && (reach(&whole).max.x - area.max.x).abs() < 1.0);
        assert!((reach(&whole).min.y - area.min.y).abs() < 1.0 && (reach(&whole).max.y - area.max.y).abs() < 1.0);
    }

    /// Words in Graduate, of a `size`, sewn in satin as lettering is
    /// at first.
    fn in_satin(text: &str, size: f64) -> (Design, ObjectId) {
        let fonts = crate::text::testing::fonts();
        let words = crate::model::Lettering::new(text, "Graduate", size);
        let mut letters = crate::text::object(words, &fonts, RED).unwrap();
        letters.stitch = Stitch::Satin(SatinStitch::auto());
        let mut d = Design::new("t");
        let id = d.add(letters);
        (d, id)
    }

    /// What the checks find wrong with a plan's stitches themselves:
    /// thread in sight, lengths of thread too short to hold, stitches
    /// too short, too long or knotted.
    fn stitch_issues(d: &Design, sewn: &StitchPlan) -> Vec<crate::checks::Problem> {
        use crate::checks::Problem;
        (crate::checks::check(d, sewn).into_iter())
            .map(|issue| issue.problem)
            .filter(|problem| {
                matches!(
                    problem,
                    Problem::TravelShows { .. }
                        | Problem::ShortRun { .. }
                        | Problem::ShortStitch { .. }
                        | Problem::LongStitch { .. }
                        | Problem::Knot { .. }
                        | Problem::TinyStitches { .. }
                )
            })
            .collect()
    }

    /// The places of an object's shape that no top stitch of a plan
    /// lies on or beside, looked at every half millimetre half a
    /// millimetre in from its edge: cloth that shows where it was to be
    /// covered.
    fn bare(d: &Design, id: ObjectId, sewn: &StitchPlan) -> Vec<Point> {
        let area = d.object(id).unwrap().area().offset(-0.5);
        let mut top: Vec<(Point, Point)> = Vec::new();
        for run in sewn.runs() {
            let layer = |i: usize| run.span_at(i).map_or(Layer::Top, |span| span.layer);
            for i in 1..run.points.len() {
                if layer(i - 1) == Layer::Top && layer(i) == Layer::Top {
                    top.push((run.points[i - 1], run.points[i]));
                }
            }
        }
        let bounds = area.bounds();
        let mut bare = Vec::new();
        let (across, down) = ((bounds.width() / 0.5) as usize, (bounds.height() / 0.5) as usize);
        for (i, j) in (0..=across).flat_map(|i| (0..=down).map(move |j| (i, j))) {
            let at = bounds.min + pt(i as f64 * 0.5, j as f64 * 0.5);
            if area.contains(at)
                && !(top.iter()).any(|(from, to)| crate::geom::distance_to_segment(at, *from, *to).0 < 0.45)
            {
                bare.push(at);
            }
        }
        bare
    }

    #[test]
    fn columns_that_branch_are_sewn_with_no_cut() {
        // An H in satin: two stems, a bar between them and a bar across
        // each end of each stem, seven columns. Sewn a column at a time
        // its thread was cut twice, two of the bars at the ends of the
        // stems being dead ends: now a column is entered where the walk
        // comes to it, part of it sewn, and gone back to, and the thread
        // isn't cut at all. So of an E, an F, a K, an X and a T, large
        // and small: none of the thread in sight on what's sewn,
        // nothing the checks find of the stitches, and all of each
        // letter covered.
        for size in [30.0, 11.4] {
            for text in ["H", "E", "F", "K", "X", "T"] {
                let said = format!("{text} at {size}");
                let (d, id) = in_satin(text, size);
                let (sewn, parts) = planned(&d);
                assert_eq!(cuts(&sewn), 0, "{said}");
                assert!(carried_in_sight(&sewn) < 1.0, "{said}: {}", carried_in_sight(&sewn));
                assert_eq!(stitch_issues(&d, &sewn), [], "{said}");
                assert_eq!(bare(&d, id, &sewn), [], "{said}");
                if text == "H" {
                    assert_eq!(parts.len(), 7, "{said}");
                }
            }
        }
    }

    #[test]
    fn a_shape_of_columns_that_branch_is_sewn_with_no_cut() {
        // Drawn by hand and sewn in satin: an H with a bar across each
        // end of its stems, and a comb, a bar with three teeth.
        let serifs = [
            (0.0, 0.0),
            (9.0, 0.0),
            (9.0, 3.0),
            (6.0, 3.0),
            (6.0, 10.5),
            (16.0, 10.5),
            (16.0, 3.0),
            (13.0, 3.0),
            (13.0, 0.0),
            (22.0, 0.0),
            (22.0, 3.0),
            (19.0, 3.0),
            (19.0, 21.0),
            (22.0, 21.0),
            (22.0, 24.0),
            (13.0, 24.0),
            (13.0, 21.0),
            (16.0, 21.0),
            (16.0, 13.5),
            (6.0, 13.5),
            (6.0, 21.0),
            (9.0, 21.0),
            (9.0, 24.0),
            (0.0, 24.0),
            (0.0, 21.0),
            (3.0, 21.0),
            (3.0, 3.0),
            (0.0, 3.0),
        ];
        let comb = [
            (0.0, 0.0),
            (30.0, 0.0),
            (30.0, 3.0),
            (25.5, 3.0),
            (25.5, 15.0),
            (22.5, 15.0),
            (22.5, 3.0),
            (16.5, 3.0),
            (16.5, 15.0),
            (13.5, 15.0),
            (13.5, 3.0),
            (7.5, 3.0),
            (7.5, 15.0),
            (4.5, 15.0),
            (4.5, 3.0),
            (0.0, 3.0),
        ];
        for (name, outline, columns) in [("H", &serifs[..], 7), ("comb", &comb[..], 4)] {
            let outline: Vec<Point> = outline.iter().map(|(x, y)| pt(*x, *y)).collect();
            let mut d = Design::new("t");
            let id = d.add(Object::new(
                Path::polyline(&outline, true),
                Stitch::Satin(SatinStitch::auto()),
                RED,
            ));
            let (sewn, parts) = planned(&d);
            assert_eq!(parts.len(), columns, "{name}");
            assert_eq!(cuts(&sewn), 0, "{name}");
            assert!(carried_in_sight(&sewn) < 1.0, "{name}: {}", carried_in_sight(&sewn));
            assert_eq!(stitch_issues(&d, &sewn), [], "{name}");
            assert_eq!(bare(&d, id, &sewn), [], "{name}");
        }
    }

    #[test]
    fn columns_that_branch_start_and_end_where_theyre_asked() {
        // An H in satin told where to start, where to end, or both, at
        // two of its corners: its walk begins and ends there, with no
        // cut and nothing in sight.
        let (mut d, id) = in_satin("H", 30.0);
        let area = d.object(id).unwrap().bounds();
        let corners = [
            area.min,
            pt(area.max.x, area.min.y),
            area.max,
            pt(area.min.x, area.max.y),
        ];
        for (k, corner) in corners.iter().enumerate() {
            let other = corners[(k + 2) % 4];
            for (start, end) in [
                (Some(*corner), None),
                (None, Some(*corner)),
                (Some(*corner), Some(other)),
            ] {
                let said = format!("from {start:?} to {end:?}");
                let o = d.object_mut(id).unwrap();
                (o.start, o.end) = (start, end);
                let sewn = plan(&d);
                let points: Vec<Point> = sewn.steps().map(|step| step.point).collect();
                let (first, last) = (points[0], points[points.len() - 1]);
                if let Some(start) = start {
                    assert!(first.distance(start) < 4.0, "{said}: begun at {first:?}");
                }
                if let Some(end) = end {
                    assert!(last.distance(end) < 4.0, "{said}: ended at {last:?}");
                }
                assert_eq!(cuts(&sewn), 0, "{said}");
                assert!(carried_in_sight(&sewn) < 1.0, "{said}: {}", carried_in_sight(&sewn));
                assert_eq!(stitch_issues(&d, &sewn), [], "{said}");
            }
        }
    }

    #[test]
    fn columns_that_branch_keep_the_order_said_by_hand() {
        // An H whose parts are put in an order with Set Order: each is
        // sewn, all of it, before the next, in that order, as it was,
        // and not as one walk over them all, which goes back and forth
        // between them.
        let (mut d, id) = in_satin("H", 30.0);
        let parts: Vec<Point> = planned(&d).1.iter().map(|part| part.at).collect();
        assert_eq!(parts.len(), 7);
        for asked in [parts.clone(), parts.iter().rev().copied().collect()] {
            d.object_mut(id).unwrap().order = asked.clone();
            let (sewn, parts) = planned(&d);
            assert_eq!(parts.iter().map(|part| part.at).collect::<Vec<_>>(), asked);
            assert!(carried_in_sight(&sewn) < 1.5, "{}", carried_in_sight(&sewn));
            // Whose each needle point of the top is, where it's plainly
            // one part's and not where two meet: one after another.
            let mut whose: Vec<usize> = Vec::new();
            for step in sewn.steps().filter(|step| step.layer == Layer::Top) {
                let mut far: Vec<(usize, f64)> = parts
                    .iter()
                    .enumerate()
                    .map(|(k, part)| (k, part.far(step.point)))
                    .collect();
                far.sort_by(|a, b| a.1.total_cmp(&b.1));
                if far[1].1 - far[0].1 > 1.0 && whose.last() != Some(&far[0].0) {
                    whose.push(far[0].0);
                }
            }
            assert_eq!(whose, (0..7).collect::<Vec<_>>(), "{asked:?}");
        }
    }

    #[test]
    fn capitals_in_satin_are_each_sewn_with_no_cut() {
        // The capitals of the satin font, large and small, each by
        // itself: sewn a column at a time, 13 cuts in all at 30 mm (in
        // A, E, F, H, K, M, N, W, X and Y) and 12 at 11.4 mm, and 3.2
        // mm of thread in sight at 30 mm (in A, M, R and W) and 0.5 at
        // 11.4 (in Y). Now none, and none in sight.
        for size in [30.0, 11.4] {
            let (mut cut, mut seen) = (0, 0.0);
            for letter in 'A'..='Z' {
                let (d, _) = in_satin(&letter.to_string(), size);
                let sewn = plan(&d);
                cut += cuts(&sewn);
                seen += carried_in_sight(&sewn);
            }
            assert_eq!(cut, 0, "at {size}");
            assert!(seen < 0.5, "at {size}: {seen}");
        }
    }

    #[test]
    fn columns_that_only_meet_end_to_end_are_sewn_one_after_another_as_they_were() {
        // A line in satin with mitred corners is a column for each leg,
        // the legs meeting end to end along the mitres. They don't
        // branch: each is sewn whole, its underlay then its top, one
        // after another, with no cut, as they were; and not all out
        // under them and back over them, which ends where it began.
        let mut d = Design::new("t");
        d.add(Object::new(
            Path::polyline(&[pt(0.0, 0.0), pt(0.0, 30.0), pt(30.0, 30.0), pt(30.0, 60.0)], false),
            Stitch::Satin(SatinStitch {
                corners: crate::model::SatinCorners::Mitred,
                ..SatinStitch::of_width(6.0)
            }),
            RED,
        ));
        let (sewn, parts) = planned(&d);
        assert_eq!((parts.len(), cuts(&sewn)), (3, 0));
        let steps: Vec<Step> = sewn.steps().collect();
        let tops = (steps.windows(2))
            .filter(|two| two[0].layer != Layer::Top && two[1].layer == Layer::Top)
            .count();
        assert_eq!(tops, 3);
        let (first, last) = (steps[0].point, steps[steps.len() - 1].point);
        assert!(first.distance(last) > 20.0, "from {first:?} to {last:?}");
    }

    #[test]
    fn words_in_satin_are_cut_only_between_their_letters() {
        // Each letter one length of thread, the thread cut only from one
        // to the next, as they're apart.
        for text in ["HEFTKX", "BROIDY"] {
            let (d, id) = in_satin(text, 30.0);
            let sewn = plan(&d);
            assert_eq!(cuts(&sewn), text.len() - 1, "{text}");
            assert!(carried_in_sight(&sewn) < 1.0, "{text}: {}", carried_in_sight(&sewn));
            assert_eq!(stitch_issues(&d, &sewn), [], "{text}");
            assert_eq!(bare(&d, id, &sewn), [], "{text}");
        }
    }

    fn o_ended(d: &mut Design, id: ObjectId, end: Point) {
        d.object_mut(id).unwrap().end = Some(end);
    }

    fn o_moved(d: &mut Design, id: ObjectId) {
        let o = d.object_mut(id).unwrap();
        o.transform(crate::geom::Transform::translate(pt(5.0, 5.0)));
        assert_eq!(o.start, Some(pt(6.0, 4.0)));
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
    /// How long a closed line of a path is, mm.
    fn round(path: &Path, k: usize) -> f64 {
        let flat = &path.flatten(0.01)[k];
        assert!(flat.closed);
        polyline::length(&polyline::closed(&flat.points))
    }

    #[test]
    fn a_fill_is_bordered_round_its_edge_and_round_the_holes_in_it() {
        use crate::geom::FillRule;
        // A disc 40 mm across, with a hole 10 mm square in it.
        let mut disc = Path::circle(pt(0.0, 0.0), 20.0);
        disc.subpaths.extend(rect(-5.0, -5.0, 10.0, 10.0).subpaths);
        let mut holed = Object::new(disc, fill(), Color::from_hex("#d0a660").unwrap());
        holed.fill_rule = FillRule::EvenOdd;
        let border = holed.border().unwrap();
        // Round the disc, and round the hole; in a dark tone of its thread.
        assert_eq!(border.path.subpaths.len(), 2);
        assert!((round(&border.path, 0) - 40.0 * std::f64::consts::PI).abs() < 0.1);
        assert!((round(&border.path, 1) - 40.0).abs() < 0.01);
        assert_eq!(border.thread.to_hex(), "#63460a");
        assert_eq!(border.stitch, Stitch::Border(crate::model::BorderStitch::default()));
        // Added to a design, it goes round the outside of the fill's
        // stitches: as far past its edge as its rows are carried for the
        // pull, and as far into the hole, the hole's corners still
        // square. (On the cloth a design starts on, 0.2 mm.)
        let mut d = Design::new("t");
        let id = d.add(holed);
        let usual = d.object(id).unwrap().pull(&d.fabric.preset());
        assert_eq!(usual, 0.2);
        if let Stitch::Fill(fill) = &mut d.object_mut(id).unwrap().stitch {
            fill.pull = Some(0.25);
        }
        let border = d.add_border(id).unwrap();
        let lines = d.object(border).unwrap().path.flatten(0.01);
        assert_eq!(lines.len(), 2);
        let across = |line: &crate::geom::Flat| crate::geom::polyline::bounds(&line.points).width();
        assert!((across(&lines[0]) - 40.5).abs() < 0.01, "{}", across(&lines[0]));
        assert!((across(&lines[1]) - 9.5).abs() < 0.001, "{}", across(&lines[1]));
        assert_eq!(lines[1].points.len(), 4);
        // Sewn: two pieces of thread, twice round each. (Round the disc
        // at a radius of 20.25, stitches of 2.4 mm; round the hole, four
        // to a side.)
        let sewn = plan(&d);
        let mut runs: Vec<&Run> = sewn
            .runs()
            .filter(|r| r.spans.iter().any(|s| s.object == border))
            .collect();
        assert_eq!(runs.len(), 2);
        // (Whichever is nearer where the needle is comes first.)
        runs.sort_by_key(|r| std::cmp::Reverse(r.points.len()));
        assert!((100..=112).contains(&runs[0].points.len()), "{}", runs[0].points.len());
        assert_eq!(runs[1].points.len(), 2 * 4 * 4);
        for w in runs.iter().flat_map(|r| r.points.windows(2)) {
            let length = w[0].distance(w[1]);
            assert!((0.95..=2.45).contains(&length), "a stitch of {length} mm");
        }
        // It's sewn last, over what it goes round; asked for again, it's
        // the one there is.
        assert_eq!(d.objects.last().unwrap().id, border);
        assert_eq!(d.add_border(id), Some(border));
        assert_eq!(d.objects.len(), 2);
        // Nothing round what isn't sewn, or what's a line already.
        d.object_mut(id).unwrap().hidden = true;
        assert_eq!(d.add_border(id), None);
        assert_eq!(d.add_border(border), None);
    }

    #[test]
    fn a_border_is_sewn_as_long_and_as_often_as_its_set() {
        use crate::model::BorderStitch;
        let count = |border: BorderStitch| {
            let mut d = Design::new("t");
            d.add(Object::new(rect(-15.0, -10.0, 30.0, 20.0), Stitch::Border(border), RED));
            plan(&d).stitch_count()
        };
        // Until it's said: 2.4 mm, twice over (44 holes round, each twice).
        assert_eq!(count(BorderStitch::default()), 88);
        assert_eq!(
            count(BorderStitch {
                passes: 1,
                ..BorderStitch::default()
            }),
            45
        );
        assert_eq!(
            count(BorderStitch {
                passes: 3,
                ..BorderStitch::default()
            }),
            132
        );
        // Shorter stitches: more of them.
        assert_eq!(
            count(BorderStitch {
                length: Some(1.25),
                ..BorderStitch::default()
            }),
            2 * 2 * (24 + 16)
        );
        // An open line: there and back, a hole short of where it began.
        let mut d = Design::new("t");
        d.add(Object::new(
            Path::line(pt(0.0, 0.0), pt(30.0, 0.0)),
            Stitch::Border(BorderStitch::default()),
            RED,
        ));
        let sewn = plan(&d);
        assert_eq!((sewn.stitch_count(), sewn.stats().trims), (26, 0));
    }

    #[test]
    fn a_satin_a_text_and_a_photo_are_bordered_and_a_line_not_at_all() {
        use crate::model::{BorderStitch, ImageId, Lettering, PhotoStitch};
        // A satin 4 mm wide, 30 mm along: its border is 30 by 4.
        let line = Path::line(pt(0.0, 0.0), pt(30.0, 0.0));
        let satin = Object::new(line.clone(), Stitch::Satin(SatinStitch::of_width(4.0)), RED);
        let border = satin.border().unwrap();
        assert_eq!(border.path.subpaths.len(), 1);
        assert!((round(&border.path, 0) - 68.0).abs() < 0.01);
        let box_ = border.bounds();
        assert!((box_.width() - 30.0).abs() < 0.01 && (box_.height() - 4.0).abs() < 0.01);
        // One between two rails: from edge to edge of it, whichever way
        // each was drawn.
        for other in [
            Path::line(pt(0.0, 3.0), pt(30.0, 3.0)),
            Path::line(pt(30.0, 3.0), pt(0.0, 3.0)),
        ] {
            let mut rails = Path::line(pt(0.0, -3.0), pt(30.0, -3.0));
            rails.subpaths.extend(other.subpaths);
            let column = Object::new(rails, Stitch::Satin(SatinStitch::between_rails()), RED);
            assert!((round(&column.border().unwrap().path, 0) - 72.0).abs() < 0.01);
        }
        // A letter: round its outside and round what's inside it.
        let fonts = crate::text::testing::fonts();
        let o = crate::text::object(Lettering::new("O", "Graduate", 20.0), &fonts, BLUE).unwrap();
        let round_o = o.border().unwrap();
        assert_eq!(round_o.path.subpaths.len(), 2);
        assert!(round(&round_o.path, 0) > round(&round_o.path, 1));
        // A photo: round its frame.
        let photo = Object::new(
            rect(0.0, 0.0, 40.0, 30.0),
            Stitch::Photo(PhotoStitch::of(ImageId(1))),
            RED,
        );
        assert!((round(&photo.border().unwrap().path, 0) - 140.0).abs() < 0.01);
        // A running stitch has nothing round it; nor has a border, nor
        // a speck.
        assert!(Object::new(line.clone(), run(), RED).border().is_none());
        assert!(
            Object::new(line, Stitch::Border(BorderStitch::default()), RED)
                .border()
                .is_none()
        );
        assert!(Object::new(rect(0.0, 0.0, 0.5, 0.5), fill(), RED).border().is_none());
        // Shapes of one object that overlap: round the outside of both.
        let mut two = rect(0.0, 0.0, 10.0, 10.0);
        two.subpaths.extend(rect(5.0, 0.0, 10.0, 10.0).subpaths);
        two.subpaths.extend(rect(30.0, 0.0, 10.0, 10.0).subpaths);
        let border = Object::new(two, fill(), RED).border().unwrap();
        let mut rounds = vec![round(&border.path, 0), round(&border.path, 1)];
        rounds.sort_by(f64::total_cmp);
        assert_eq!(border.path.subpaths.len(), 2);
        assert!(
            (rounds[0] - 40.0).abs() < 0.01 && (rounds[1] - 50.0).abs() < 0.01,
            "{rounds:?}"
        );
    }

    #[test]
    fn a_fills_rows_follow_an_arc_a_peak_or_a_wave_laid_across_it() {
        use crate::geom::Transform;
        use crate::model::RowShape;
        let shape = rect(0.0, 0.0, 40.0, 30.0);
        let bounds = shape.bounds();
        let sewn = |guide: Option<Path>| {
            let mut d = Design::new("t");
            let stitch = FillStitch {
                guide,
                underlay: Some(FillUnderlay::NONE),
                ..FillStitch::default()
            };
            d.add(Object::new(shape.clone(), Stitch::Fill(stitch), RED));
            plan(&d)
        };
        // How far the rows' stitches lean from level, at the most (not
        // the thread carried from one stretch of rows to the next, nor
        // a stitch up the side from one row's end to another's).
        let leaning = |p: &StitchPlan| {
            let mut most = 0.0f64;
            for run in p.runs() {
                for (i, w) in run.points.windows(2).enumerate() {
                    let top = |k: usize| run.span_at(k).is_some_and(|s| s.layer == Layer::Top);
                    let inside = w[0].x.max(w[1].x) > 0.5 && w[0].x.min(w[1].x) < 39.5;
                    if top(i) && top(i + 1) && inside && w[0].distance(w[1]) > 1.5 {
                        most = most.max(((w[1].y - w[0].y) / (w[1].x - w[0].x)).abs());
                    }
                }
            }
            most
        };
        let straight = sewn(None);
        assert!(leaning(&straight) < 1e-6);
        for row in [RowShape::Arc, RowShape::Peak, RowShape::Wave] {
            let line = row.across(bounds, 0.0);
            // From side to side, its ends level with each other.
            let (first, last) = (line.subpaths[0].start, line.subpaths[0].end());
            assert!(first.x.abs() < 1e-9 && (last.x - 40.0).abs() < 1e-9 && (first.y - last.y).abs() < 1e-9);
            let p = sewn(Some(line));
            assert!(p.notes.is_empty());
            let lean = leaning(&p);
            // (No steeper than a line is followed at its steepest.)
            assert!((0.25..=2.0).contains(&lean), "{row:?}: {lean}");
            // As much thread as straight rows take, or a little more.
            let (bent, level) = (p.stats().thread_length, straight.stats().thread_length);
            assert!(bent > level * 0.97 && bent < level * 1.3, "{row:?}: {bent} {level}");
        }
        // The line goes with the object when it's moved or turned.
        let line = RowShape::Arc.across(bounds, 0.0);
        let mut object = Object::new(
            shape.clone(),
            Stitch::Fill(FillStitch {
                guide: Some(line.clone()),
                ..FillStitch::default()
            }),
            RED,
        );
        object.transform(Transform::translate(pt(5.0, -3.0)));
        let Stitch::Fill(moved) = &object.stitch else { panic!() };
        assert_eq!(
            moved.guide.as_ref().unwrap().subpaths[0].start,
            line.subpaths[0].start + pt(5.0, -3.0)
        );
        // And turned to an angle, it crosses the box that way: from its
        // top to its foot, the point in its middle.
        let slanted = RowShape::Peak.across(bounds, 90.0).subpaths[0].clone();
        let (first, last) = (slanted.start, slanted.end());
        assert!((first.x - last.x).abs() < 1e-9 && first.y.abs() < 1e-9 && (last.y - 30.0).abs() < 1e-9);
        assert!(slanted.anchors()[1].at.distance(bounds.center()) < 1e-9);
    }

    #[test]
    fn a_satin_drawn_with_a_lighter_touch_is_sewn_narrower() {
        use crate::model::{PenPoint, SatinUnderlay};
        // A wavy line 60 mm long, pressed hard for its first half and
        // lightly for its second.
        let pen: Vec<PenPoint> = (0..400)
            .map(|i| {
                let t = i as f64 / 399.0;
                PenPoint::new(pt(t * 60.0, 5.0 * (t * 6.0).sin()), if t < 0.5 { 1.0 } else { 0.1 })
            })
            .collect();
        let satin = SatinStitch {
            underlay: Some(SatinUnderlay::NONE),
            pull: Some(0.0),
            ..SatinStitch::of_width(4.0)
        };
        let mut d = Design::new("t");
        d.add(Object::pressed(&pen, satin, RED).unwrap());
        let p = plan(&d);
        assert!(p.notes.is_empty(), "{:?}", p.notes);
        assert_eq!(p.runs().count(), 1);
        let points = &p.blocks[0].runs[0].points;
        assert!(points.len() > 200, "{} stitches", points.len());
        let mean = |from: f64, to: f64| {
            let spans: Vec<f64> = points
                .windows(2)
                .filter(|w| w[0].x >= from && w[0].x <= to)
                .map(|w| w[0].distance(w[1]))
                .collect();
            spans.iter().sum::<f64>() / spans.len() as f64
        };
        let (hard, light) = (mean(5.0, 20.0), mean(40.0, 55.0));
        assert!((3.8..=4.6).contains(&hard), "pressed hard: {hard} mm");
        assert!((1.3..=1.9).contains(&light), "pressed lightly: {light} mm");
    }

    #[test]
    fn what_an_eraser_leaves_of_a_fill_is_sewn_round_the_hole_it_made() {
        use crate::model::Eraser;
        let mut d = Design::new("t");
        let disc = d.add(Object::new(Path::circle(pt(0.0, 0.0), 15.0), fill(), RED));
        let whole = plan(&d).stitch_count();
        // A dab in the middle of it: a hole 6 mm across.
        assert_eq!(d.erase(&[pt(0.0, 0.0)], &Eraser::round(6.0), &[]), Some(vec![disc]));
        let p = plan(&d);
        assert!(p.notes.is_empty(), "{:?}", p.notes);
        for run in p.runs() {
            for w in run.points.windows(2) {
                assert!(w[0].midpoint(w[1]).length() > 2.3, "{w:?}");
            }
        }
        assert!(p.stitch_count() > whole * 8 / 10 && p.stitch_count() < whole * 12 / 10);
        // Rubbed right across: two fills, and no stitch in between.
        let left = d
            .erase(&[pt(-20.0, 0.0), pt(20.0, 0.0)], &Eraser::round(8.0), &[])
            .unwrap();
        assert_eq!((left.len(), left[0]), (2, disc));
        let p = plan(&d);
        assert!(p.runs().flat_map(|run| run.points.iter()).all(|at| at.y.abs() > 3.0));
    }

    #[test]
    fn an_area_is_sewn_as_a_sashiko_and_bordered_as_one() {
        use crate::model::{SashikoPattern, SashikoStitch};
        // A disc 40 mm across.
        let sewn = |sashiko: SashikoStitch| {
            let mut d = Design::new("t");
            d.add(Object::new(
                Path::circle(pt(0.0, 0.0), 20.0),
                Stitch::Sashiko(sashiko),
                BLUE,
            ));
            plan(&d)
        };
        let of = |pattern| SashikoStitch {
            pattern,
            ..SashikoStitch::default()
        };
        // The hemp leaf, until another's said; in one piece of thread.
        let leaf = sewn(SashikoStitch::default());
        assert_eq!(leaf.runs().count(), 1);
        assert!(leaf.notes.is_empty());
        assert!(leaf.stitch_count() > 300, "{} stitches", leaf.stitch_count());
        assert!(longest(&leaf) < 4.3);
        // Triangles alone are fewer stitches than triangles with leaves.
        let scales = sewn(of(SashikoPattern::Uroko)).stitch_count();
        assert!(scales * 3 < leaf.stitch_count() * 2);
        // Larger, fewer still; and every stitch three times, three times
        // as many.
        let large = SashikoStitch {
            size: Some(16.0),
            ..of(SashikoPattern::Uroko)
        };
        assert!(sewn(large).stitch_count() * 3 < scales * 2);
        let bean = SashikoStitch {
            bean: 3,
            ..of(SashikoPattern::Uroko)
        };
        assert_eq!(sewn(bean).stitch_count(), 3 * (scales - 1) + 1);
        // Too small for its pattern, it says so.
        let mut d = Design::new("t");
        d.add(Object::new(
            rect(0.0, 0.0, 1.0, 1.0),
            Stitch::Sashiko(SashikoStitch::default()),
            BLUE,
        ));
        let speck = plan(&d);
        assert_eq!((speck.stitch_count(), speck.notes.len()), (0, 1));
        // A border goes round what it's sewn over, as round a fill; and
        // its pattern turns with the shape.
        let mut disc = Object::new(
            Path::circle(pt(0.0, 0.0), 20.0),
            Stitch::Sashiko(SashikoStitch::default()),
            BLUE,
        );
        let filled = Object::new(Path::circle(pt(0.0, 0.0), 20.0), fill(), BLUE);
        assert_eq!(disc.border().unwrap().path, filled.border().unwrap().path);
        disc.transform(crate::geom::Transform::rotate(std::f64::consts::FRAC_PI_4));
        let Stitch::Sashiko(turned) = &disc.stitch else {
            panic!()
        };
        assert!((turned.angle - 45.0).abs() < 1e-9);
    }

    #[test]
    fn a_cap_has_a_fills_rows_and_its_underlays_sewn_from_the_brim_up() {
        // A fill 30 by 20, its rows level and its underlay's upright.
        let filled = |angle: f64, cap: bool| {
            let mut d = Design::new("t");
            d.settings.cap_order = cap;
            let fill = FillStitch {
                angle,
                underlay: Some(FillUnderlay {
                    edge: false,
                    rows: true,
                }),
                ..FillStitch::default()
            };
            d.add(Object::new(rect(0.0, 0.0, 30.0, 20.0), Stitch::Fill(fill), RED));
            plan(&d)
        };
        let of = |plan: &StitchPlan, layer: Layer| -> Vec<Point> {
            plan.steps().filter(|s| s.layer == layer).map(|s| s.point).collect()
        };
        let cap = filled(0.0, true);
        let top = of(&cap, Layer::Top);
        // The first row is the one at the brim (the bottom), the last
        // the one at the top, and no row is sewn below the one before.
        assert!(
            top[0].y > 19.0 && top[top.len() - 1].y < 1.0,
            "{:?} {:?}",
            top[0],
            top.last()
        );
        assert!(top.windows(2).all(|w| w[1].y <= w[0].y + 1e-9));
        // The underlay's rows stand upright: the last is sewn first.
        let under = of(&cap, Layer::Underlay);
        assert!(under.len() > 20);
        assert!(under.windows(2).all(|w| w[1].x >= w[0].x - 1e-9));
        // It's the fill it was, sewn the other way: the same underlay
        // and the same rows, in one length of thread.
        let usual = filled(0.0, false);
        assert_eq!((cap.runs().count(), usual.runs().count()), (1, 1));
        assert_eq!(under.len(), of(&usual, Layer::Underlay).len());
        let sorted = |mut points: Vec<Point>| {
            points.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
            points
        };
        let (rows, usual_rows) = (sorted(top), sorted(of(&usual, Layer::Top)));
        assert_eq!(rows.len(), usual_rows.len());
        assert!(rows.iter().zip(&usual_rows).all(|(a, b)| a.distance(*b) < 1e-6));
        // Rows turned right over are made from the bottom up as it is:
        // they're still sewn from the brim.
        for angle in [20.0, 135.0, 200.0, -70.0] {
            let top = of(&filled(angle, true), Layer::Top);
            let mean = |points: &[Point]| points.iter().map(|p| p.y).sum::<f64>() / points.len() as f64;
            let (first, last) = (mean(&top[..20]), mean(&top[top.len() - 20..]));
            assert!(first > last + 5.0, "{angle}: {first} {last}");
        }
        // A fill with a hole in it: every section of its rows.
        let mut d = Design::new("t");
        d.settings.cap_order = true;
        let mut ring = rect(0.0, 0.0, 30.0, 30.0);
        ring.subpaths.extend(rect(10.0, 10.0, 10.0, 10.0).subpaths);
        let mut holed = Object::new(ring, fill(), RED);
        holed.fill_rule = crate::geom::FillRule::EvenOdd;
        d.add(holed);
        let sewn = plan(&d);
        for run in sewn.runs() {
            for (k, span) in run.spans.iter().enumerate() {
                let end = run.spans.get(k + 1).map_or(run.points.len(), |next| next.start);
                if span.layer == Layer::Top {
                    assert!(run.points[span.start..end].windows(2).all(|w| w[1].y <= w[0].y + 1e-9));
                }
            }
        }
    }

    #[test]
    fn thread_is_sewn_over_a_fill_thats_there_already_where_its_asked() {
        // A red fill, and over it two blue lines 10 mm apart that are
        // one object.
        let lines = |x: f64, y: f64, apart: f64| {
            let mut two = Path::line(pt(x, y), pt(x + 10.0, y));
            two.subpaths
                .extend(Path::line(pt(x + 10.0 + apart, y), pt(x + 20.0 + apart, y)).subpaths);
            Object::new(two, run(), BLUE)
        };
        let mut d = Design::new("t");
        let ground = d.add(Object::new(rect(0.0, 0.0, 100.0, 30.0), fill(), RED));
        let over = d.add(lines(5.0, 10.0, 10.0));
        // There's no way from one line to the other out of sight: cut.
        let cut = plan(&d);
        assert_eq!((cut.blocks.len(), cut.blocks[1].runs.len()), (2, 2));
        assert_eq!(cut.stats().trims, 1);
        assert!(cut.steps().all(|s| s.object != over || s.layer == Layer::Top));
        // Asked for, it's sewn across, over the fill.
        d.settings.sew_over_fill = true;
        let sewn = plan(&d);
        assert_eq!((sewn.blocks.len(), sewn.blocks[1].runs.len()), (2, 1));
        assert_eq!(sewn.stats().trims, 0);
        let across: Vec<Point> = (sewn.steps())
            .filter(|s| s.object == over && s.layer == Layer::Travel)
            .map(|s| s.point)
            .collect();
        assert_eq!(across.len(), 3);
        assert!(
            across
                .iter()
                .all(|p| (p.y - 10.0).abs() < 1e-9 && p.x > 15.0 && p.x < 25.0),
            "{across:?}"
        );
        assert!(longest(&sewn) <= TRAVEL_LENGTH + 1e-6);
        // The fill under it is sewn as it was.
        assert_eq!(sewn.blocks[0], cut.blocks[0]);
        // Turned off again, the plan is the one it was.
        d.settings.sew_over_fill = false;
        assert_eq!(plan(&d), cut);
        d.settings.sew_over_fill = true;
        // No further than thread is carried anywhere.
        let far = d.add(lines(5.0, 20.0, MAX_TRAVEL + 5.0));
        assert_eq!(plan(&d).runs().filter(|r| r.spans[0].object == far).count(), 2);
        d.remove(far);
        // From one object to another it's as it was: cut.
        d.add(Object::new(Path::line(pt(5.0, 25.0), pt(15.0, 25.0)), run(), BLUE));
        assert_eq!(plan(&d).blocks[1].runs.len(), 2);
        // Where there's no fill under the way, it's cut: over bare
        // cloth, with the fill hidden,
        d.object_mut(ground).unwrap().hidden = true;
        let bare = plan(&d);
        assert_eq!((bare.blocks.len(), bare.blocks[0].runs.len()), (1, 3));
        d.object_mut(ground).unwrap().hidden = false;
        // and over a fill that isn't sewn yet.
        d.reorder(ground, 2);
        let under = plan(&d);
        assert_eq!((under.blocks.len(), under.blocks[0].runs.len()), (2, 3));

        // The two halves of a fill, with another fill between them
        // sewn before: one length of thread, where it was two.
        let mut d = Design::new("t");
        d.add(Object::new(rect(0.0, 0.0, 60.0, 30.0), fill(), RED));
        let mut halves = rect(5.0, 5.0, 15.0, 20.0);
        halves.subpaths.extend(rect(40.0, 5.0, 15.0, 20.0).subpaths);
        let halves = d.add(Object::new(halves, fill(), BLUE));
        let runs = |d: &Design| plan(d).runs().filter(|r| r.spans[0].object == halves).count();
        assert!(runs(&d) > 1);
        d.settings.sew_over_fill = true;
        assert_eq!(runs(&d), 1);
    }

    /// Lettering of several lines is sewn a line at a time, the first
    /// line first: all of a line, what's under its stitches too, before
    /// any of the next; and so however it's turned.
    #[test]
    fn lettering_of_several_lines_is_sewn_a_line_at_a_time() {
        use crate::model::Lettering;
        let fonts = crate::text::testing::fonts();
        let underlaid = SatinStitch {
            underlay: Some(crate::model::SatinUnderlay {
                center: true,
                edge: true,
                zigzag: true,
            }),
            ..SatinStitch::auto()
        };
        let stitches = [
            ("fill", Stitch::Fill(FillStitch::default())),
            ("satin", Stitch::Satin(SatinStitch::auto())),
            ("satin underlaid", Stitch::Satin(underlaid)),
        ];
        let mut wrong = Vec::new();
        for (name, stitch) in stitches {
            for turn in [0.0_f64, 90.0, 180.0, 270.0, 37.0] {
                let words = Lettering::new("HIM\nHIM\nHIM", "Graduate", 12.0);
                let mut letters = crate::text::object(words, &fonts, RED).unwrap();
                letters.stitch = stitch.clone();
                let mut d = Design::new("t");
                let id = d.add(letters);
                d.object_mut(id)
                    .unwrap()
                    .transform(crate::geom::Transform::rotate(turn.to_radians()));
                // Each needle point as the words read, before they
                // were turned: how far down them it is.
                let placed = d.object(id).unwrap().lettering.as_ref().unwrap().placement;
                let back = placed.inverse().unwrap();
                let (sewn, _) = planned(&d);
                let down: Vec<f64> = (sewn.blocks.iter())
                    .flat_map(|block| &block.runs)
                    .flat_map(|run| &run.points)
                    .map(|at| back.apply(*at).y)
                    .collect();
                let (top, bottom) = down
                    .iter()
                    .fold((f64::MAX, f64::MIN), |(a, b), y| (a.min(*y), b.max(*y)));
                // (Three lines as tall, as far apart: a third each.)
                let line = |y: f64| (((y - top) / (bottom - top) * 3.0) as usize).min(2);
                let mut lines: Vec<usize> = down.iter().map(|y| line(*y)).collect();
                lines.dedup();
                if lines != [0, 1, 2] {
                    wrong.push(format!("{name}, turned {turn}: {lines:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
