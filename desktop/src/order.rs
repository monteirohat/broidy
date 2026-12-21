//! Set Order: the order the parts of the one object picked are sewn in,
//! set on the cloth. It's on from Order, at the foot of the Stitch
//! panel, with the arrow in hand.
//!
//! An object sewn in more than one length of thread (a letter in satin:
//! its columns) has parts, and where two of them meet the one sewn
//! later lies over the other. With the tool on each part shows its
//! number in the sewing, and the parts are clicked in the order they're
//! to be sewn: the first clicked is sewn first of them, the last over
//! the rest. Those clicked are sewn in that order whatever comes
//! between them; the others are left to the plan. A part clicked again
//! is the last of them from then on. The design shows it as it's
//! clicked; Done keeps it, one change, and Cancel (or Escape) leaves
//! the object as it was.

use crate::canvas::Canvas;
use crate::document::Document;
use crate::settings_bar;
use crate::theme::{self, BOLD};
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::Point;
use broidy_engine::model::ObjectId;
use broidy_engine::plan::Part;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, Key, PointerButton, Pos2, Rect, Response, Stroke, StrokeKind, Ui,
    pos2, vec2,
};

/// What the area of this bar under the cloth goes by: what's in it is
/// told by that, where the screen is listed for a teacher.
pub(crate) const AREA: &str = "part-order-bar";

/// A number on the cloth: as tall as this, on the screen.
const TALL: f32 = 20.0;
/// A part that isn't in the order yet: its number dark on white.
const FREE_FILL: Color32 = Color32::from_rgba_premultiplied(250, 250, 250, 245);
const FREE_INK: Color32 = Color32::from_rgb(26, 26, 30);
/// How far the bar keeps from the foot of the work area.
const FROM_EDGE: f32 = 16.0;
/// Two places this near, mm, are the same part's.
const SAME: f64 = 0.05;

/// The tool, on one design's cloth.
#[derive(Default)]
pub(crate) struct Ordering {
    on: Option<On>,
}

/// What it's at: the object, the order it had, and the parts clicked so
/// far, each by its place.
struct On {
    object: ObjectId,
    was: Vec<Point>,
    said: Vec<Point>,
    /// How many changes the design had seen when it was last attended
    /// to here: another since, and the tool lets go.
    changes: u64,
}

/// What the bar was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    Done,
    Cancel,
}

impl Canvas {
    /// Turns the tool on or off, as the Stitch panel has it. On, it's
    /// for the one object picked, where that has parts; off, what was
    /// clicked is given up, where it wasn't kept. Whether it's on.
    pub(crate) fn set_ordering(&mut self, on: bool, document: &mut Document) -> bool {
        match (&self.parts_order.on, on) {
            (None, true) => {
                if let Some(object) = document
                    .lone_picked()
                    .filter(|object| document.parts_of(object.id).len() > 1)
                {
                    self.let_go();
                    self.parts_order.on = Some(On {
                        object: object.id,
                        was: object.order.clone(),
                        said: Vec::new(),
                        changes: document.changes(),
                    });
                }
            }
            (Some(_), false) => self.give_up_order(document),
            (Some(at), true) => {
                // Another object picked, or the design changed by
                // something else (Undo, an agent, a setting): it lets
                // go, with what's there left as it is.
                let still = document.lone_picked().is_some_and(|object| object.id == at.object);
                if !still || document.changes() != at.changes {
                    if still {
                        self.parts_order.on = None;
                    } else {
                        self.give_up_order(document);
                    }
                }
            }
            (None, false) => {}
        }
        self.parts_order.on.is_some()
    }

    /// Whether the tool is on.
    pub(crate) fn ordering(&self) -> bool {
        self.parts_order.on.is_some()
    }

    /// Done: the order clicked is the object's, one change. (With
    /// nothing clicked, nothing's changed.)
    pub(crate) fn keep_order(&mut self, document: &mut Document) {
        if self.parts_order.on.take().is_some() {
            document.settle();
        }
    }

    /// Cancel: the object is sewn in the order it was.
    pub(crate) fn give_up_order(&mut self, document: &mut Document) {
        let Some(on) = self.parts_order.on.take() else {
            return;
        };
        if on.said.is_empty() || document.changes() != on.changes {
            return;
        }
        let (id, was) = (on.object, on.was);
        document.try_out(|design| {
            if let Some(object) = design.object_mut(id) {
                object.order.clone_from(&was);
            }
        });
        document.settle();
    }

    /// Does what the pointer asks of the tool: a click on a part puts
    /// it next in the order (last, where it was in it already).
    pub(crate) fn order_parts(&mut self, ui: &Ui, response: &Response, document: &mut Document) {
        let (pressed, space) = ui.input(|input| {
            let pressed: Vec<Pos2> = (input.events.iter())
                .filter_map(|event| match event {
                    egui::Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: true,
                        ..
                    } => Some(*pos),
                    _ => None,
                })
                .collect();
            (pressed, input.key_down(Key::Space))
        });
        // (Pressed and let go within the one frame, it's a click.)
        let ours = response.is_pointer_button_down_on() || response.clicked();
        for at in pressed {
            if ours && !space && self.view.contains(at) {
                self.click_part(at, document);
            }
        }
        let hover = response.hover_pos().filter(|at| self.view.contains(*at));
        if let Some(at) = hover.filter(|_| !space) {
            let over = self.part_at(at, document).is_some();
            ui.ctx().set_cursor_icon(if over {
                CursorIcon::PointingHand
            } else {
                CursorIcon::Default
            });
        }
    }

    /// The part of the object in hand that a place on the screen is
    /// on: the nearest whose thread is within reach.
    fn part_at<'a>(&self, at: Pos2, document: &'a Document) -> Option<&'a Part> {
        let on = self.parts_order.on.as_ref()?;
        let (place, reach) = (self.place(at), self.pick_reach().max(1.0));
        (document.parts_of(on.object).iter())
            .map(|part| (part, part.far(place)))
            .filter(|(_, far)| *far <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(part, _)| part)
    }

    fn click_part(&mut self, at: Pos2, document: &mut Document) {
        let Some(place) = self.part_at(at, document).map(|part| part.at) else {
            return;
        };
        let Some(on) = &mut self.parts_order.on else {
            return;
        };
        on.said.retain(|said| said.distance(place) > SAME);
        on.said.push(place);
        let (id, said) = (on.object, on.said.clone());
        document.try_out(|design| {
            if let Some(object) = design.object_mut(id) {
                object.order.clone_from(&said);
            }
        });
        if let Some(on) = &mut self.parts_order.on {
            on.changes = document.changes();
        }
    }

    /// Draws each part's number in the sewing, on it: those clicked in
    /// the accent, the rest dark on white.
    pub(crate) fn order_overlay(&self, painter: &egui::Painter, document: &Document, accent: Color32) {
        let Some(on) = &self.parts_order.on else {
            return;
        };
        for (index, part) in document.parts_of(on.object).iter().enumerate() {
            let said = on.said.iter().any(|said| said.distance(part.at) <= SAME);
            let (fill, ink) = if said {
                (accent, Color32::WHITE)
            } else {
                (FREE_FILL, FREE_INK)
            };
            let figures = painter.layout_no_wrap((index + 1).to_string(), theme::font(11.5, BOLD), ink);
            let size = vec2((figures.size().x + 10.0).max(TALL), TALL);
            let pill = Rect::from_center_size(self.spot(part.at), size);
            if !self.view.intersects(pill) {
                continue;
            }
            let edge = Stroke::new(1.5, if said { Color32::WHITE } else { FREE_INK });
            painter.rect(
                pill,
                CornerRadius::same((TALL / 2.0) as u8),
                fill,
                edge,
                StrokeKind::Outside,
            );
            painter.galley(pill.center() - figures.size() / 2.0, figures, ink);
        }
    }
}

/// The bar under the cloth while the tool is on: what to do, then Done
/// and Cancel. What was pressed.
pub(crate) fn bar(ctx: &egui::Context, view: Rect) -> Option<Asked> {
    if !view.is_positive() {
        return None;
    }
    let said = words();
    let colors = theme::palette(ctx);
    let mut asked = None;
    egui::Area::new(egui::Id::unique(AREA))
        .order(egui::Order::Middle)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(pos2(view.center().x, view.bottom() - FROM_EDGE))
        .constrain_to(view)
        .show(ctx, |ui| {
            settings_bar::frame(colors).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    let words = egui::RichText::new(said.click_parts_in_order)
                        .font(theme::regular(13.0))
                        .color(colors.text);
                    let wide = (view.width() - 260.0).clamp(160.0, 460.0);
                    ui.allocate_ui(vec2(wide, 0.0), |ui| {
                        ui.add(egui::Label::new(words).wrap().selectable(false));
                    });
                    if widgets::capsule(ui, said.cancel, false, true).clicked() {
                        asked = Some(Asked::Cancel);
                    }
                    if widgets::capsule(ui, said.done, true, true).clicked() {
                        asked = Some(Asked::Done);
                    }
                });
            });
        });
    asked
}
