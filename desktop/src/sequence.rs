//! The sequence: the order the design is sewn in, a color block at a
//! time, in a panel of the work area (see [`crate::panels`] for what a
//! panel does). A bar for each block, with its number at the machine,
//! its thread, whether the machine stops for it with the thread it
//! has, and how many stitches it is; under it, the objects it sews.
//!
//! Every object but the last has a button that says what the thread
//! does once it's sewn, before the next, and offers the others: cut;
//! carried over to the next, as a jump; sewn along to it; or the
//! machine stopped. An object's row dragged, anywhere on it or by the
//! handle at its end, has it sewn elsewhere in the order.
//!
//! The rows are in the order the design is really sewn in, which isn't
//! the order its objects are listed in where its threads are grouped or
//! it's sewn as a cap is: so an object is told by what it is, never by
//! where its row stands. Sewn as a cap is, the order is the cap's, and
//! the rows aren't dragged: a note over them says so.
//!
//! The panel's foot says the whole of it in a line: how many color
//! blocks, how many stitches, and about how long at the machine.

use crate::document::Document;
use crate::icons::{self, Icon};
use crate::panels::{self, Placed};
use crate::pictures::{self, Pictures};
use crate::settings::Settings;
use crate::theme::{self, BOLD, SEMIBOLD, faded};
use crate::threads::Thread;
use crate::widgets;
use crate::words::words;
use broidy_engine::model::{After, Object, ObjectId};
use broidy_engine::plan::{SequenceBlock, SequenceStep};
use eframe::egui::epaint::QuadraticBezierShape;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Rect, Response, Role, Sense, Stroke, Ui, Vec2, WidgetInfo, pos2, vec2,
};

/// How tall an object's row is.
const ROW: f32 = 48.0;
/// How tall a block's bar is, and the room over it.
const BAR: f32 = 30.0;
const BAR_ROOM: f32 = 8.0;
/// How far across the button of what the thread does after is, and
/// how wide the handle a row is dragged by.
const AFTER: f32 = 28.0;
const GRIP: f32 = 22.0;

/// What the thread can do after an object, in the order it's offered.
const WAYS: [After; 4] = [After::Trim, After::Jump, After::Run, After::Stop];

/// What one of those is called.
fn called(after: After) -> &'static str {
    let said = words();
    match after {
        After::Trim => said.trim_after,
        After::Jump => said.jump_to_next,
        After::Run => said.run_to_next,
        After::Stop => said.stop,
    }
}

/// What was asked for in the panel.
enum Ask {
    After(ObjectId, After),
    /// An object, sewn just before another in the order; or, before
    /// none, last.
    Move(ObjectId, Option<ObjectId>),
}

/// The sequence, and what its list keeps from one drawing to the next.
#[derive(Default)]
pub struct Sequence {
    /// Which working out of the design's stitches the steps are of
    /// (see [`Document::planned`]).
    planned: Option<u64>,
    steps: Vec<SequenceStep>,
    /// The object whose row is held, to be sewn where it's let go.
    dragging: Option<ObjectId>,
}

impl Sequence {
    /// The sequence's own button in the panel's head: the Gantt chart,
    /// shown under the cloth while it's lit.
    pub fn head(&mut self, ui: &mut Ui, settings: &mut Settings) {
        let shown = settings.gantt;
        if widgets::icon_button_chosen(ui, Icon::Gantt, words().gantt_chart, 28.0, shown).clicked() {
            settings.shows_gantt(!shown);
        }
    }

    /// What the panel shows under its head: the blocks and their
    /// objects, scrolled once they don't fit; and its foot, with the
    /// whole of it in a line.
    pub fn show(&mut self, ui: &mut Ui, document: &mut Document, pictures: &Pictures) {
        let said = words();
        if self.planned != Some(document.planned()) {
            self.planned = Some(document.planned());
            self.steps = document.plan.sequence(&document.design);
        }
        let room = panels::foot(ui, summary(document));
        let mut list = panels::list(ui, room);
        let ui = &mut list;
        if self.steps.is_empty() {
            self.dragging = None;
            ui.add_space(20.0);
            ui.vertical_centered(|ui| widgets::quiet(ui, said.nothing_drawn, 13.0));
            return;
        }

        // (Sewn as a cap is, the order isn't the person's to change.)
        let by_hand = document.design.settings.order_by_hand();
        if !by_hand {
            self.dragging = None;
        }
        let mut ask = None;
        let count = self.steps.len();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            if !by_hand {
                set_for_you(ui);
            }
            let mut placed: Vec<Placed> = Vec::with_capacity(count);
            for step in &self.steps {
                let Some(object) = document.design.object(step.object) else {
                    continue;
                };
                let top = ui.cursor().top();
                if let Some(block) = &step.block {
                    bar(ui, block);
                }
                let last = step.number == count;
                let held = self.dragging == Some(object.id);
                let row = row(ui, pictures, object, step.number, last, held, by_hand);
                if row.taken {
                    self.dragging = Some(object.id);
                }
                ask = row.ask.or(ask.take());
                // (Its top: with the bar of the block it begins, if it
                // begins one.)
                placed.push(Placed {
                    id: object.id,
                    top,
                    row: row.rect,
                });
            }
            ui.add_space(6.0);
            // A row that's held is sewn where it's let go: before the
            // object whose row it's let go over.
            if let Some((id, to)) = panels::held_row(ui, &mut self.dragging, &placed) {
                let mut others = placed.iter().map(|placed| placed.id).filter(|other| *other != id);
                ask = Some(Ask::Move(id, others.nth(to)));
            }
        });

        match ask {
            Some(Ask::After(id, after)) => {
                document.set_after(id, after);
            }
            Some(Ask::Move(id, before)) => {
                document.resequence_before(id, before);
            }
            None => {}
        }
    }
}

/// Over the rows of a design sewn as a cap is: why they can't be
/// dragged, and where that's turned off.
pub(crate) fn set_for_you(ui: &mut Ui) {
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 14,
            right: 14,
            top: 10,
            bottom: 2,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            crate::stitch::note(ui, words().cap_order_note);
        });
}

/// The whole of the sewing, in a line: how many color blocks, how many
/// stitches, and about how long at the machine.
pub(crate) fn summary(document: &Document) -> String {
    let said = words();
    let blocks = (document.plan.blocks.iter())
        .filter(|block| !block.runs.is_empty())
        .count();
    let mut parts = vec![said.color_count(blocks), said.stitches(document.stats.stitches)];
    if let Some(seconds) = document.seconds() {
        parts.push(format!("~{}", said.time(seconds)));
    }
    parts.join(" · ")
}

/// The thread a block is sewn in: the spool the design says, or the
/// one its color is known as.
fn thread(block: &SequenceBlock) -> Thread {
    match &block.spool {
        Some(spool) => Thread {
            chart: spool.chart.clone(),
            code: spool.number.clone(),
            name: spool.name.clone(),
            color: block.color,
        },
        None => Thread::of(block.color),
    }
}

/// A color block's bar: its number at the machine (the first and the
/// last, of an object that sews several threads), its thread, the
/// stop there is before it with the same thread, and how many
/// stitches it is.
fn bar(ui: &mut Ui, block: &SequenceBlock) {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let (space, _) = ui.allocate_exact_size(vec2(ui.available_width(), BAR_ROOM + BAR), Sense::hover());
    let bar = Rect::from_min_max(
        pos2(space.left() + 6.0, space.top() + BAR_ROOM),
        pos2(space.right() - 6.0, space.bottom()),
    );
    let number = if block.first == block.last {
        block.first.to_string()
    } else {
        format!("{}–{}", block.first, block.last)
    };
    let title = thread(block).title();
    let stitches = said.stitches(block.stitches);
    let told = ui.interact(bar, ui.scope_id().with(("block", block.first)), Sense::hover());
    told.widget_info(|| {
        let stop = if block.stop { said.stop } else { "" };
        let parts = [number.as_str(), title.as_str(), stop, stitches.as_str()];
        let all: Vec<&str> = parts.into_iter().filter(|part| !part.is_empty()).collect();
        WidgetInfo::labeled(Role::Label, true, all.join(" · "))
    });
    if !ui.is_rect_visible(space) {
        return;
    }
    let painter = ui.painter();
    painter.rect_filled(bar, CornerRadius::same(8), colors.quiet_fill());
    let middle = bar.center().y;

    // Its number, white on the accent.
    let figures = painter.layout_no_wrap(number.clone(), theme::font(12.0, BOLD), colors.on_accent);
    let wide = (figures.size().x + 14.0).max(24.0);
    let capsule = Rect::from_min_size(pos2(bar.left() + 5.0, middle - 10.0), vec2(wide, 20.0));
    painter.rect_filled(capsule, CornerRadius::same(10), colors.accent);
    painter.galley(capsule.center() - figures.size() / 2.0, figures, colors.on_accent);

    // Its thread: a dot of its color, and what it's called.
    let dot = pos2(capsule.right() + 8.0 + 7.0, middle);
    let color = Color32::from_rgb(block.color.r, block.color.g, block.color.b);
    painter.circle_filled(dot, 7.0, color);
    painter.circle_stroke(dot, 6.5, Stroke::new(1.0, Color32::from_black_alpha(46)));

    // At the bar's right, how many stitches it is.
    let counted = painter.text(
        pos2(bar.right() - 8.0, middle),
        Align2::RIGHT_CENTER,
        stitches,
        theme::regular(11.0),
        colors.text_secondary,
    );

    // Between them, its thread's name, as much of it as fits; and
    // after it, the stop.
    let from = dot.x + 7.0 + 8.0;
    let stop =
        (block.stop).then(|| painter.layout_no_wrap(said.stop.to_owned(), theme::regular(11.0), colors.text_secondary));
    let stop_wide = stop.as_ref().map_or(0.0, |stop| 8.0 + 12.0 + 3.0 + stop.size().x);
    let room = (counted.left() - 8.0 - from - stop_wide).max(0.0);
    let name = widgets::fitted(ui, &title, theme::font(13.0, SEMIBOLD), colors.text, room);
    let after = from + name.size().x;
    painter.galley(pos2(from, middle - name.size().y / 2.0), name, colors.text);
    if let Some(stop) = stop {
        let sign = Rect::from_center_size(pos2(after + 8.0 + 6.0, middle), Vec2::splat(12.0));
        icons::paint(painter, Icon::Pause, sign, colors.text_secondary);
        painter.galley(
            pos2(sign.right() + 3.0, middle - stop.size().y / 2.0),
            stop,
            colors.text_secondary,
        );
    }
}

/// What came of an object's row: where it is, what was asked for in
/// it, and whether it was taken just now, by its handle or by itself
/// dragged.
struct Row {
    rect: Rect,
    ask: Option<Ask>,
    taken: bool,
}

/// An object's row: its thread, where it comes in the sewing, a
/// picture of it, its name and how many stitches it is; then what the
/// thread does after it, unless it's the last; and the handle it's
/// dragged by, as it is by the rest of itself. Faded while it's off
/// the cloth. `by_hand`: whether the order is the person's to change;
/// where it isn't, the handle is at 35% and nothing drags the row.
fn row(ui: &mut Ui, pictures: &Pictures, object: &Object, number: usize, last: bool, held: bool, by_hand: bool) -> Row {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let (id, name) = (object.id, object.name.as_str());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    let within = ui.scope_id().with(("step", id.0));
    let middle = rect.center().y;
    let mut ask = None;

    // At the row's end, the handle it's dragged by.
    let handle = Rect::from_min_max(
        pos2(rect.right() - 4.0 - GRIP, rect.top()),
        pos2(rect.right() - 4.0, rect.bottom()),
    );
    let moved = if by_hand { Sense::drag() } else { Sense::hover() };
    let mut grip = ui.interact(handle, within.with("grip"), moved);
    if by_hand {
        grip = grip.on_hover_cursor(egui::CursorIcon::Grab);
    }
    grip.widget_info(|| WidgetInfo::labeled(Role::Button, by_hand, format!("{} {name}", said.move_layer)));
    let mut taken = by_hand && grip.drag_started();

    // Before it, what the thread does once this is sewn: said of
    // every object but the last.
    let button = Rect::from_center_size(pos2(handle.left() - 2.0 - AFTER / 2.0, middle), Vec2::splat(AFTER));
    let after = object.after();
    let pressed = (!last).then(|| {
        let pressed = ui.interact(button, within.with("after"), Sense::click());
        pressed.widget_info(|| WidgetInfo::labeled(Role::Button, true, said.after_object(name)));
        let pressed = pressed.on_hover_text(format!("{}: {}", said.after_this_object, called(after)));
        egui::Popup::menu(&pressed)
            .align(egui::RectAlign::BOTTOM_END)
            .gap(4.0)
            .show(|ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
                for way in WAYS {
                    let drawn = |ui: &Ui, middle, ink| picture(ui, way, middle, ink);
                    if choice(ui, called(way), way == after, drawn).clicked() {
                        ask = Some(Ask::After(id, way));
                        ui.close();
                    }
                }
            });
        pressed
    });
    // The rest of the row, before them, is dragged as the handle is:
    // once it's pulled from where it was pressed.
    let before = pressed.as_ref().map_or(handle.left(), |_| button.left());
    let body = Rect::from_min_max(rect.min, pos2(before, rect.bottom()));
    let body = ui.interact(body, within.with("row"), moved);
    taken |= by_hand && !held && panels::pulled(ui, &body);
    if !ui.is_rect_visible(rect) {
        return Row { rect, ask, taken };
    }

    let painter = ui.painter();
    if held {
        painter.rect_filled(rect, CornerRadius::ZERO, colors.accent_wash_soft());
    }
    if !last {
        let under = Stroke::new(1.0, colors.divider);
        painter.hline((rect.left() + 14.0)..=rect.right(), rect.bottom() - 0.5, under);
    }
    let share = if object.hidden { pictures::OFF } else { 1.0 };
    let words_from = pictures.lead(ui, rect, object, number);
    let room = button.left() - 6.0 - words_from;
    let ink = faded(colors.text, share);
    let named = widgets::fitted(ui, name, theme::font(14.0, SEMIBOLD), ink, room);
    painter.galley(pos2(words_from, middle - 17.0), named, ink);
    painter.text(
        pos2(words_from, middle + 10.0),
        Align2::LEFT_CENTER,
        said.stitches(pictures.stitches(id)),
        theme::regular(11.0),
        faded(colors.text_secondary, share),
    );

    if let Some(pressed) = pressed {
        let ground = if pressed.is_pointer_button_down_on() || pressed.hovered() {
            colors.pressed_fill()
        } else {
            colors.quiet_fill()
        };
        painter.rect_filled(button, CornerRadius::same(7), ground);
        // (In the accent, once it's something else than a cut.)
        let ink = if after == After::Trim {
            colors.icon()
        } else {
            colors.accent
        };
        picture(ui, after, button.center(), ink);
    }
    let ink = if !by_hand {
        faded(colors.text_secondary, 0.35)
    } else if held || grip.hovered() {
        colors.text
    } else {
        faded(colors.text_secondary, 0.7)
    };
    icons::paint(
        painter,
        Icon::Grip,
        Rect::from_center_size(handle.center(), Vec2::splat(16.0)),
        ink,
    );
    Row { rect, ask, taken }
}

/// One of the things the thread can do after an object (or after a
/// letter of a text), to choose: a picture of it, `drawn` about a place
/// in an ink, and what it's called, with a check at the one that's
/// chosen, which is in the accent.
pub(crate) fn choice(ui: &mut Ui, name: &str, chosen: bool, drawn: impl FnOnce(&Ui, egui::Pos2, Color32)) -> Response {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(230.0, 30.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, name));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if response.is_pointer_button_down_on() {
            painter.rect_filled(rect, CornerRadius::same(6), colors.pressed_fill());
        } else if response.hovered() {
            painter.rect_filled(rect, CornerRadius::same(6), colors.quiet_fill());
        }
        let ink = if chosen { colors.accent } else { colors.text };
        let middle = rect.center().y;
        drawn(ui, pos2(rect.left() + 8.0 + 10.0, middle), ink);
        painter.text(
            pos2(rect.left() + 38.0, middle),
            Align2::LEFT_CENTER,
            name,
            theme::regular(13.0),
            ink,
        );
        if chosen {
            let check = Rect::from_center_size(pos2(rect.right() - 8.0 - 7.0, middle), Vec2::splat(14.0));
            icons::paint(painter, Icon::Check, check, ink);
        }
    }
    response
}

/// A picture of what the thread does after an object, about `middle`:
/// scissors, for a cut; an arc, carried over; a line of stitches, sewn
/// along; a square, the machine stopped.
pub(crate) fn picture(ui: &Ui, after: After, middle: egui::Pos2, ink: Color32) {
    let painter = ui.painter();
    let rect = Rect::from_center_size(middle, vec2(20.0, 14.0));
    let line = Stroke::new(1.7, ink);
    match after {
        After::Trim => icons::paint(
            painter,
            Icon::Scissors,
            Rect::from_center_size(middle, Vec2::splat(15.0)),
            ink,
        ),
        After::Stop => {
            painter.rect_filled(
                Rect::from_center_size(middle, Vec2::splat(10.0)),
                CornerRadius::same(2),
                ink,
            );
        }
        After::Jump => {
            // From one place over to another, a dot at each.
            let (from, to) = (
                pos2(rect.left() + 2.0, rect.bottom() - 3.0),
                pos2(rect.right() - 2.0, rect.bottom() - 3.0),
            );
            let over = pos2(rect.center().x, rect.top() - 4.0);
            painter.add(QuadraticBezierShape::from_points_stroke(
                [from, over, to],
                false,
                Color32::TRANSPARENT,
                line,
            ));
            for end in [from, to] {
                painter.circle_filled(end, 1.7, ink);
            }
        }
        After::Run => {
            // Three stitches along a line.
            let (long, apart) = (4.6, 2.6);
            let mut x = rect.center().x - (3.0 * long + 2.0 * apart) / 2.0;
            for _ in 0..3 {
                painter.line_segment([pos2(x, middle.y), pos2(x + long, middle.y)], line);
                x += long + apart;
            }
        }
    }
}
