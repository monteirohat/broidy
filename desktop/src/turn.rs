//! The Rotate tool: what's picked turned about a point of the cloth.
//!
//! With the tool in hand the point what's picked turns about shows as a
//! small target, a ring with a cross through it. It starts at the
//! middle of what's picked; a click puts it where it's clicked, on what's
//! picked or off it. Pressed anywhere and dragged, what's picked goes
//! round the point as the pointer does, a dashed line from the point to
//! the pointer, the thread shown turned all the while; let go, it's one
//! change. The point is the one what's picked has: it stays where it
//! was put while the same things are picked, and is at the middle again
//! of anything else.

use crate::canvas::Canvas;
use crate::document::Document;
use crate::theme;
use crate::tools::Tool;
use broidy_engine::geom::{Point, Transform};
use broidy_engine::model::{ObjectId, ReferenceId};
use eframe::egui::{Color32, Painter, Shape, Stroke, vec2};

/// The target: how far out its ring is, how thick its lines are, how
/// far past the ring its cross goes, and how far past it the white
/// under it.
const RING: f32 = 5.0;
const LINE: f32 = 1.5;
const CROSS: f32 = 3.0;
const UNDER: f32 = 1.5;
/// The line from the point to the pointer while what's picked is
/// turned: how thick, its dashes and the gaps between them.
const ARM: (f32, f32, f32) = (1.0, 6.0, 4.0);

/// The point what's picked turns about, where it was put by hand.
#[derive(Default)]
pub(crate) struct Turning {
    put: Option<Put>,
}

/// A point put, and what was picked when it was: it's theirs alone.
struct Put {
    at: Point,
    objects: Vec<ObjectId>,
    pictures: Vec<ReferenceId>,
}

/// What taking the pointer from one place to another does to what's
/// turned about a point: it goes round as far as the pointer has. None,
/// from a place or to one that's on the point itself, where there's no
/// telling which way.
pub(crate) fn turned(about: Point, from: Point, to: Point) -> Option<Transform> {
    let (was, now) = (from - about, to - about);
    if was.length() < 1e-9 || now.length() < 1e-9 {
        return None;
    }
    Some(Transform::rotate(now.angle() - was.angle()).about(about))
}

/// Whether anything picked may be turned: an object or a picture
/// that isn't locked.
fn free(document: &Document) -> bool {
    let design = &document.design;
    let object = |id: &ObjectId| design.object(*id).is_some_and(|object| !design.is_locked(object));
    let picked = document.picked_references();
    let picture = |reference: &broidy_engine::model::Reference| picked.contains(&reference.id) && !reference.locked;
    document.selection().iter().any(object) || design.references.iter().any(picture)
}

impl Canvas {
    /// The point what's picked turns about, with the Rotate tool in
    /// hand: where it was put, of the things picked now, or the middle
    /// of what's picked. None with another tool, with nothing picked
    /// that's to be seen, or with all of it locked.
    pub(crate) fn turn_point(&self, document: &Document, tool: Tool) -> Option<Point> {
        if tool != Tool::Rotate || !free(document) {
            return None;
        }
        let theirs = |put: &&Put| put.objects == document.selection() && put.pictures == document.picked_references();
        match self.turn.put.as_ref().filter(theirs) {
            Some(put) => Some(put.at),
            None => document.extent().map(|extent| extent.center()),
        }
    }

    /// The Rotate tool, pressed at a place: the point what's picked is
    /// to turn about, if the pointer is dragged. With nothing picked,
    /// what's pressed on is picked, with all it's grouped with, and
    /// that's all the press does.
    pub(crate) fn turn_pressed(&mut self, p: Point, document: &mut Document) -> Option<Point> {
        if !document.has_picked() {
            if let Some(id) = document.object_at(p, self.pick_reach()) {
                document.select_whole(&[id]);
            }
            return None;
        }
        self.turn_point(document, Tool::Rotate)
    }

    /// The Rotate tool, let go: dragged, what's picked is turned about
    /// the point, one change; clicked, the point is where it was
    /// clicked. Either way the point is kept where it is, so it isn't
    /// taken to the middle of what's been turned.
    pub(crate) fn turn_let_go(&mut self, about: Point, from: Point, to: Point, dragged: bool, document: &mut Document) {
        let at = if dragged {
            if let Some(by) = turned(about, from, to).filter(|by| *by != Transform::IDENTITY) {
                document.transform_selection(by);
            }
            about
        } else {
            to
        };
        self.turn.put = Some(Put {
            at,
            objects: document.selection().to_vec(),
            pictures: document.picked_references().to_vec(),
        });
    }

    /// The target at the point what's picked turns about, and, while
    /// it's turned, the dashed line from the point to the pointer.
    pub(crate) fn turn_overlay(&self, painter: &Painter, document: &Document, tool: Tool) {
        let Some(about) = self.turn_point(document, tool) else {
            return;
        };
        let at = self.spot(about);
        if let Some((_, _, to)) = self.work.turning() {
            let arm = Stroke::new(ARM.0, theme::ON_CLOTH);
            painter.extend(Shape::dashed_line(&[at, self.spot(to)], arm, ARM.1, ARM.2));
        }
        let line = Stroke::new(LINE, theme::ON_CLOTH);
        painter.circle_filled(at, RING + UNDER, Color32::WHITE);
        painter.circle_stroke(at, RING, line);
        let reach = RING + CROSS;
        painter.line_segment([at - vec2(reach, 0.0), at + vec2(reach, 0.0)], line);
        painter.line_segment([at - vec2(0.0, reach), at + vec2(0.0, reach)], line);
    }
}
