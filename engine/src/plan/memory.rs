//! What a design's objects came to when it was planned before, kept so
//! that planning it again plans only what's changed (see
//! [`super::planned_with`]).
//!
//! The planner goes object by object, each sewn on to what's sewn
//! already. What an object comes to there is told by the object, the
//! cloth it's left to cover, what holds for the whole design, and how
//! the sewing stands when the needle comes to it: where the needle is,
//! in which thread, what the object before asked of the thread, and
//! the last needle point sewn. With all of that as it was the last
//! time, what the object added then is added again as it was, and
//! nothing of it is worked out. So an object that's changed is planned
//! again, and the one sewn after it where the needle now comes to it
//! from somewhere else; the rest are taken as they were.
//!
//! Not where thread is sewn across a gap for the way it blends into
//! what's under it, or over the fills there already
//! ([`Settings::blend`], [`Settings::sew_over_fill`]): what an object
//! comes to then is told by every object sewn before it as well, and
//! the design is planned whole. Nor a photo, which is sewn from one of
//! the design's pictures.

use super::{Builder, ColorBlock, Note, Part, Run, Span};
use crate::geom::{Area, Point};
use crate::model::{Carry, Color, Design, Fabric, Object, ObjectId, Settings, Stitch};
use crate::stitch::Layer;
use std::collections::HashMap;

/// What an object came to is kept for this many plannings after it was
/// last what the design had: while something is dragged, and for what
/// Undo brings back.
const KEPT_FOR: u64 = 12;
/// And no more ways an object has been than this, the latest of them.
const KEPT_OF_EACH: usize = 8;

/// How the sewing stands when the needle comes to an object: all of
/// what's sewn before it that says anything of how it's sewn.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Stands {
    cursor: Option<Point>,
    cut_next: bool,
    stop_next: bool,
    carry_next: Option<Carry>,
    /// The thread of the block that's being sewn; none, before the
    /// first.
    thread: Option<Color>,
    /// The last needle point of the length of thread being sewn, and
    /// whose it is.
    last: Option<Point>,
    span: Option<(ObjectId, Layer)>,
}

/// How much is sewn when the needle comes to an object: what's sewn
/// past here is the object's.
pub(super) struct Mark {
    blocks: usize,
    runs: usize,
    points: usize,
    spans: usize,
    notes: usize,
    parts: usize,
}

/// What an object added to what was sewn before it.
#[derive(Clone, Debug)]
pub(super) struct Came {
    /// Sewn on to the length of thread that was being sewn (each span
    /// starting so many needle points after where that had got to).
    points: Vec<Point>,
    spans: Vec<Span>,
    /// More lengths of the thread that was being sewn, and then other
    /// threads.
    runs: Vec<Run>,
    blocks: Vec<ColorBlock>,
    notes: Vec<Note>,
    parts: Vec<Part>,
    /// How the sewing stands after it (the needle, and what's asked of
    /// the thread).
    cursor: Option<Point>,
    cut_next: bool,
    stop_next: bool,
    carry_next: Option<Carry>,
}

impl Builder {
    pub(super) fn stands(&self) -> Stands {
        let run = self.blocks.last().and_then(|block| block.runs.last());
        Stands {
            cursor: self.cursor,
            cut_next: self.cut_next,
            stop_next: self.stop_next,
            carry_next: self.carry_next.clone(),
            thread: self.blocks.last().map(|block| block.color),
            last: run.and_then(|run| run.points.last().copied()),
            span: run.and_then(|run| run.spans.last().map(|span| (span.object, span.layer))),
        }
    }

    pub(super) fn mark(&self) -> Mark {
        let block = self.blocks.last();
        let run = block.and_then(|block| block.runs.last());
        Mark {
            blocks: self.blocks.len(),
            runs: block.map_or(0, |block| block.runs.len()),
            points: run.map_or(0, |run| run.points.len()),
            spans: run.map_or(0, |run| run.spans.len()),
            notes: self.notes.len(),
            parts: self.parts.len(),
        }
    }

    /// What's been added since `mark`. (Only ever added: nothing sewn
    /// before an object is changed by it.)
    pub(super) fn since(&self, mark: &Mark) -> Came {
        let open = mark.blocks.checked_sub(1).map(|k| &self.blocks[k]);
        let run = open.and_then(|block| block.runs.get(mark.runs.wrapping_sub(1)));
        Came {
            points: run.map_or_else(Vec::new, |run| run.points[mark.points..].to_vec()),
            spans: run.map_or_else(Vec::new, |run| {
                (run.spans[mark.spans..].iter())
                    .map(|span| Span {
                        start: span.start - mark.points,
                        ..*span
                    })
                    .collect()
            }),
            runs: open.map_or_else(Vec::new, |block| block.runs[mark.runs..].to_vec()),
            blocks: self.blocks[mark.blocks..].to_vec(),
            notes: self.notes[mark.notes..].to_vec(),
            parts: self.parts[mark.parts..].to_vec(),
            cursor: self.cursor,
            cut_next: self.cut_next,
            stop_next: self.stop_next,
            carry_next: self.carry_next.clone(),
        }
    }

    /// Adds what an object came to before, with the sewing standing as
    /// it stood then.
    pub(super) fn take(&mut self, came: &Came) {
        if let Some(block) = self.blocks.last_mut() {
            if let Some(run) = block.runs.last_mut() {
                let from = run.points.len();
                run.spans.extend(came.spans.iter().map(|span| Span {
                    start: span.start + from,
                    ..*span
                }));
                run.points.extend_from_slice(&came.points);
            }
            block.runs.extend(came.runs.iter().cloned());
        }
        self.blocks.extend(came.blocks.iter().cloned());
        self.notes.extend(came.notes.iter().cloned());
        self.parts.extend(came.parts.iter().cloned());
        self.cursor = came.cursor;
        self.cut_next = came.cut_next;
        self.stop_next = came.stop_next;
        self.carry_next = came.carry_next.clone();
    }
}

/// An object as it was planned once, with all that told how, and what
/// it came to.
struct Kept {
    object: Object,
    area: Option<Area>,
    fabric: Fabric,
    settings: Settings,
    cloth: Color,
    stands: Stands,
    came: Came,
    /// The planning it was last what the design had.
    used: u64,
}

/// What was planned of a design's objects the last times it was
/// planned: handed to [`super::planned_with`] each time, for a design
/// that's planned again whenever it's changed.
#[derive(Default)]
pub struct Memory {
    kept: HashMap<ObjectId, Vec<Kept>>,
    round: u64,
    anew: usize,
    taken: usize,
}

impl Memory {
    pub fn new() -> Memory {
        Memory::default()
    }

    /// How many objects the last planning planned anew.
    pub fn anew(&self) -> usize {
        self.anew
    }

    /// How many it took as they were planned before.
    pub fn taken(&self) -> usize {
        self.taken
    }

    /// Whether what a design's objects come to can be kept at all: not
    /// where what an object comes to is told by every object before it.
    pub(super) fn serves(design: &Design) -> bool {
        design.settings.blend <= 0.0 && !design.settings.sew_over_fill
    }

    /// Whether what this object comes to can be kept.
    pub(super) fn keeps(object: &Object) -> bool {
        !matches!(object.stitch, Stitch::Photo(_))
    }

    pub(super) fn begin(&mut self) {
        self.round += 1;
        (self.anew, self.taken) = (0, 0);
    }

    /// What's no longer what the design has, nor was lately, is let go.
    pub(super) fn end(&mut self) {
        let round = self.round;
        self.kept.retain(|_, kept| {
            kept.retain(|kept| kept.used + KEPT_FOR > round);
            if kept.len() > KEPT_OF_EACH {
                kept.sort_by_key(|kept| std::cmp::Reverse(kept.used));
                kept.truncate(KEPT_OF_EACH);
            }
            !kept.is_empty()
        });
    }

    /// One object planned anew, with nothing kept of it.
    pub(super) fn planned_anew(&mut self) {
        self.anew += 1;
    }

    /// What the object came to before, with everything as it is now.
    pub(super) fn find(
        &mut self,
        design: &Design,
        cloth: Color,
        object: &Object,
        area: Option<&Area>,
        stands: &Stands,
    ) -> Option<&Came> {
        let round = self.round;
        let kept = self.kept.get_mut(&object.id)?.iter_mut().find(|kept| {
            kept.stands == *stands
                && kept.cloth == cloth
                && kept.fabric == design.fabric
                && kept.settings == design.settings
                && kept.area.as_ref() == area
                && kept.object == *object
        })?;
        kept.used = round;
        self.taken += 1;
        Some(&kept.came)
    }

    /// Keeps what an object came to.
    pub(super) fn keep(
        &mut self,
        design: &Design,
        cloth: Color,
        object: &Object,
        area: Option<&Area>,
        stands: Stands,
        came: Came,
    ) {
        self.anew += 1;
        self.kept.entry(object.id).or_default().push(Kept {
            object: object.clone(),
            area: area.cloned(),
            fabric: design.fabric,
            settings: design.settings,
            cloth,
            stands,
            came,
            used: self.round,
        });
    }
}
