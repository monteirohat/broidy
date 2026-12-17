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
//!
//! Since 0.3.16: how far it's turned is said beside the pointer while
//! it's dragged; Shift held keeps the turn to eighths of a turn from
//! where it began; Option (Alt) held as it's let go turns a copy, made as
//! Duplicate makes one, and leaves what was picked where it was. And the
//! tool's bar has an angle, which Enter turns what's picked by about the
//! point, and Copy turns a copy by: the last turn a drag made, till
//! another is typed.

use crate::canvas::Canvas;
use crate::document::Document;
use crate::icons::Icon;
use crate::theme;
use crate::tools::Tool;
use crate::words::words;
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
/// With Shift held, the steps a turn goes in, degrees: an eighth of a
/// turn, as a line drawn with Shift is kept to.
const STEP: f64 = 45.0;

/// The point what's picked turns about, where it was put by hand.
#[derive(Default)]
pub(crate) struct Turning {
    put: Option<Put>,
    /// How far the last drag turned what was picked, degrees, until the
    /// tool's bar takes it for its angle.
    dragged: Option<f64>,
}

/// A point put, and what was picked when it was: it's theirs alone.
struct Put {
    at: Point,
    objects: Vec<ObjectId>,
    pictures: Vec<ReferenceId>,
}

/// How a press of the Rotate tool ended: a click, which puts the point
/// where it was let go; or a drag, which turned what's picked so far,
/// degrees (none, where there's no telling which way), or turned a copy
/// of it, with Option (Alt) held as it was let go.
pub(crate) enum LetGo {
    Clicked(Point),
    Dragged { degrees: Option<f64>, copy: bool },
}

/// An angle, degrees, as the same turn from −180 (not itself) to 180.
pub(crate) fn within_a_half_turn(degrees: f64) -> f64 {
    let turned = (degrees + 180.0).rem_euclid(360.0) - 180.0;
    if turned <= -180.0 { 180.0 } else { turned }
}

/// How far taking the pointer from one place to another turns what's
/// turned about a point: degrees the way a clock's hands go (less than
/// none, the other way), from −180 to 180, as the Transform panel says
/// a turn. `stepped` (Shift held), to the nearest eighth of a turn. None,
/// from a place or to one that's on the point itself, where there's no
/// telling which way.
pub(crate) fn turned_degrees(about: Point, from: Point, to: Point, stepped: bool) -> Option<f64> {
    let (was, now) = (from - about, to - about);
    if was.length() < 1e-9 || now.length() < 1e-9 {
        return None;
    }
    let degrees = within_a_half_turn((now.angle() - was.angle()).to_degrees());
    Some(match stepped {
        true => within_a_half_turn((degrees / STEP).round() * STEP),
        false => degrees,
    })
}

/// What taking the pointer from one place to another does to what's
/// turned about a point: it goes round as far as the pointer has (see
/// [`turned_degrees`]).
pub(crate) fn turned(about: Point, from: Point, to: Point, stepped: bool) -> Option<Transform> {
    turned_degrees(about, from, to, stepped).map(|degrees| turn_about(about, degrees))
}

/// Turns what's picked so many degrees about a point, or a copy of it,
/// made as Duplicate makes one and picked: one change. False, where
/// there's no turn, or nothing it would turn.
fn turn(about: Point, degrees: f64, copy: bool, document: &mut Document) -> bool {
    if degrees.abs() < 1e-9 {
        return false;
    }
    let by = turn_about(about, degrees);
    match copy {
        true => document.copy_selection_by(by),
        false => document.transform_selection(by),
    }
}

/// A turn of so many degrees about a point.
fn turn_about(about: Point, degrees: f64) -> Transform {
    Transform::rotate(degrees.to_radians()).about(about)
}

/// An angle as it was typed in the tool's bar, degrees: a number, with
/// or without the sign for them after it, as the same turn from −180 to
/// 180 (270 is −90). None, of what isn't.
pub(crate) fn turn_typed(typed: &str) -> Option<f64> {
    let (number, after) = crate::transform::number_typed(typed)?;
    matches!(after, "" | "°" | "º").then(|| within_a_half_turn(number))
}

/// How a turn is said: in degrees to a tenth, the way the Transform
/// panel says how far something's turned.
pub(crate) fn said(degrees: f64) -> String {
    format!("{}°", words().figure(degrees, 1))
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

    /// The point is at `at` for what's picked now.
    fn keep_turn_point(&mut self, at: Point, document: &Document) {
        self.turn.put = Some(Put {
            at,
            objects: document.selection().to_vec(),
            pictures: document.picked_references().to_vec(),
        });
    }

    /// The Rotate tool, let go: dragged, what's picked is turned about
    /// the point, or a copy of it is, one change; clicked, the point is
    /// where it was clicked. Either way the point is kept where it is,
    /// so it isn't taken to the middle of what's been turned (a copy
    /// turned, picked now, has it).
    pub(crate) fn turn_let_go(&mut self, about: Point, let_go: LetGo, document: &mut Document) {
        let at = match let_go {
            LetGo::Clicked(at) => at,
            LetGo::Dragged { degrees, copy } => {
                if let Some(degrees) = degrees
                    && turn(about, degrees, copy, document)
                {
                    self.turn.dragged = Some(degrees);
                }
                about
            }
        };
        self.keep_turn_point(at, document);
    }

    /// Turns what's picked so many degrees about the Rotate tool's
    /// point, or a copy of it (picked then): one change, as its bar asks.
    /// The point stays where it is. False, where there's no point, or no
    /// turn.
    pub(crate) fn turn_by(&mut self, degrees: f64, copy: bool, document: &mut Document) -> bool {
        let Some(about) = self.turn_point(document, Tool::Rotate) else {
            return false;
        };
        let turned = turn(about, degrees, copy, document);
        self.keep_turn_point(about, document);
        turned
    }

    /// How far the last drag of the Rotate tool turned what was picked,
    /// degrees: once, for the tool's bar to take for its angle.
    pub(crate) fn turned_by_hand(&mut self) -> Option<f64> {
        self.turn.dragged.take()
    }

    /// What's said beside the pointer while what's picked is turned with
    /// the Rotate tool: how far, in degrees. None while it isn't, or
    /// while the pointer's on the point.
    pub(crate) fn turn_said(&self) -> Option<String> {
        self.work.turned_by().map(said)
    }

    /// Whether what's turned with the Rotate tool is to be a copy:
    /// Option (Alt) is held as it's dragged.
    pub(crate) fn turns_a_copy(&self) -> bool {
        self.work.turns_a_copy()
    }

    /// The target at the point what's picked turns about, and, while
    /// it's turned, the dashed line from the point to the pointer, how
    /// far it's turned in a capsule up and right of the pointer, and,
    /// with Option (Alt) held, a plus on a plate under the pointer's
    /// right: a copy is what's turned.
    pub(crate) fn turn_overlay(&self, painter: &Painter, document: &Document, tool: Tool) {
        let Some(about) = self.turn_point(document, tool) else {
            return;
        };
        let at = self.spot(about);
        let pointer = self.work.turning().map(|(_, _, to)| self.spot(to));
        if let Some(pointer) = pointer {
            let arm = Stroke::new(ARM.0, theme::ON_CLOTH);
            painter.extend(Shape::dashed_line(&[at, pointer], arm, ARM.1, ARM.2));
        }
        let line = Stroke::new(LINE, theme::ON_CLOTH);
        painter.circle_filled(at, RING + UNDER, Color32::WHITE);
        painter.circle_stroke(at, RING, line);
        let reach = RING + CROSS;
        painter.line_segment([at - vec2(reach, 0.0), at + vec2(reach, 0.0)], line);
        painter.line_segment([at - vec2(0.0, reach), at + vec2(0.0, reach)], line);
        let Some(pointer) = pointer else {
            return;
        };
        if let Some(said) = self.turn_said() {
            crate::work::said_beside(painter, pointer, said);
        }
        if self.turns_a_copy() {
            crate::work::badge_beside(painter, pointer, Icon::Add);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use broidy_engine::geom::pt;

    #[test]
    fn a_turn_is_said_from_a_half_turn_back_to_a_half_turn_on() {
        for (degrees, within) in [
            (0.0, 0.0),
            (90.0, 90.0),
            (180.0, 180.0),
            (-180.0, 180.0),
            (190.0, -170.0),
            (270.0, -90.0),
            (-270.0, 90.0),
            (360.0, 0.0),
            (-725.0, -5.0),
        ] {
            assert!((within_a_half_turn(degrees) - within).abs() < 1e-9, "{degrees}");
        }
    }

    #[test]
    fn a_drag_turns_as_far_as_the_pointer_goes_and_with_shift_by_eighths() {
        let about = pt(10.0, 10.0);
        let from = pt(20.0, 10.0);
        // A quarter of the way round, the way a clock's hands go (down
        // the cloth is down), and back the other way.
        let near = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1e-9);
        // (Ten away from the point, so many degrees round from `from`.)
        let round = |degrees: f64| {
            let (down, across) = degrees.to_radians().sin_cos();
            pt(10.0 + 10.0 * across, 10.0 + 10.0 * down)
        };
        assert!(near(turned_degrees(about, from, pt(10.0, 20.0), false), 90.0));
        assert!(near(turned_degrees(about, from, pt(10.0, 0.0), false), -90.0));
        // Past half way round, it's the turn the other way.
        let past = round(200.0);
        assert!(near(turned_degrees(about, from, past, false), -160.0));
        // With Shift, to the nearest eighth of a turn.
        let some = round(55.0);
        assert!(near(turned_degrees(about, from, some, false), 55.0));
        assert!(near(turned_degrees(about, from, some, true), 45.0));
        assert!(near(turned_degrees(about, from, pt(10.5, 10.5), true), 45.0));
        assert!(near(turned_degrees(about, from, pt(21.0, 11.0), true), 0.0));
        assert!(near(turned_degrees(about, from, past, true), 180.0));
        // On the point itself, there's no telling.
        assert_eq!(turned_degrees(about, about, some, false), None);
        assert_eq!(turned_degrees(about, from, about, true), None);
    }

    #[test]
    fn an_angle_typed_is_a_number_with_or_without_its_sign_as_a_turn_either_way() {
        assert_eq!(turn_typed("45"), Some(45.0));
        assert_eq!(turn_typed("45°"), Some(45.0));
        assert_eq!(turn_typed(" -30 ° "), Some(-30.0));
        assert_eq!(turn_typed("12,5º"), Some(12.5));
        assert_eq!(turn_typed("−90"), Some(-90.0));
        assert_eq!(turn_typed("270"), Some(-90.0));
        assert_eq!(turn_typed("180"), Some(180.0));
        assert_eq!(turn_typed("0"), Some(0.0));
        for typed in ["", "°", "a quarter", "45 mm", "45°°"] {
            assert_eq!(turn_typed(typed), None, "{typed}");
        }
    }
}
