//! The sequence: the order the design is sewn in, a color block at a
//! time, in a panel of the work area (see [`crate::panels`] for what a
//! panel does). A bar for each block, with its number at the machine,
//! its thread, whether the machine stops for it with the thread it
//! has, and how many stitches it is; under it, the objects it sews.
//!
//! An object's row is clicked to pick it, as a layer's row is in the
//! Layers panel, and shows that it's picked as that does; its eye takes
//! it off the cloth. Every object but the last has a button that says
//! what the thread does once it's sewn, before the next, and offers the
//! others: left to the plan; cut; carried over to the next, as a jump;
//! sewn along to it; or the machine stopped. An object's row dragged, anywhere on it or
//! by the handle at its end, has it sewn elsewhere in the order; a
//! block's bar dragged has all that's under it sewn elsewhere, together.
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
use crate::layers;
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
/// how wide the handle a row is dragged by; and how wide its eye is.
const AFTER: f32 = 28.0;
const GRIP: f32 = 22.0;
const EYE: f32 = 28.0;

/// What the thread can do after an object, in the order it's offered
/// (after As Planned, which leaves it to the plan).
pub(crate) const WAYS: [After; 4] = [After::Trim, After::Jump, After::Run, After::Stop];

/// What one of those is called.
pub(crate) fn called(after: After) -> &'static str {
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
    /// What the thread does after an object; none, left to the plan.
    After(ObjectId, Option<After>),
    /// An object, sewn just before another in the order; or, before
    /// none, last.
    Move(ObjectId, Option<ObjectId>),
    /// The objects under a block's bar, all of them, sewn one after
    /// another just before another object; or, before none, last.
    MoveBlock(Vec<ObjectId>, Option<ObjectId>),
    /// An object picked, alone; with the others picked, or let go; or
    /// all from the one last clicked through to it, with what's picked
    /// already or in its place.
    Pick(ObjectId),
    Toggle(ObjectId),
    Through(ObjectId, bool),
    /// An object taken off the cloth, or put back.
    Hide(ObjectId, bool),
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
    /// The block whose bar is held, by its first object: what's under
    /// it is sewn where it's let go.
    carrying: Option<ObjectId>,
    /// A row or a bar that was held was given up by Undo's keys.
    given_up: panels::GivenUp,
    /// The object last clicked: where a click with Shift held picks
    /// from.
    from: Option<ObjectId>,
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
            (self.dragging, self.carrying) = (None, None);
            ui.add_space(20.0);
            ui.vertical_centered(|ui| widgets::quiet(ui, said.nothing_drawn, 13.0));
            return;
        }

        // (Sewn as a cap is, the order isn't the person's to change.)
        let by_hand = document.design.settings.order_by_hand();
        if !by_hand {
            (self.dragging, self.carrying) = (None, None);
        }
        // Undo's keys let go of a row or a bar that's held, where it
        // was: it's sewn where it was, and nothing's gone back over.
        if (self.given_up).heard(ui, self.dragging.is_some() || self.carrying.is_some()) {
            (self.dragging, self.carrying) = (None, None);
        }
        let given_up = self.given_up.still();
        let mut ask = None;
        let count = self.steps.len();
        let picked = document.selection().to_vec();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            if !by_hand {
                set_for_you(ui);
            }
            let mut placed: Vec<Placed> = Vec::with_capacity(count);
            // (Each block, by its first object: where it is, its bar and
            // its rows; and the objects under its bar.)
            let mut blocks: Vec<Placed> = Vec::new();
            let mut under: Vec<Vec<ObjectId>> = Vec::new();
            for step in &self.steps {
                let Some(object) = document.design.object(step.object) else {
                    continue;
                };
                let top = ui.cursor().top();
                if let Some(block) = &step.block {
                    let held = self.carrying == Some(object.id);
                    if bar(ui, block, object.id, by_hand, held) && self.dragging.is_none() && !given_up {
                        self.carrying = Some(object.id);
                    }
                    blocks.push(Placed {
                        id: object.id,
                        top,
                        row: Rect::NOTHING,
                    });
                    under.push(Vec::new());
                }
                let carried = self.carrying.is_some() && self.carrying == blocks.last().map(|block| block.id);
                let place = Place {
                    number: step.number,
                    last: step.number == count,
                    held: carried || self.dragging == Some(object.id),
                    picked: picked.contains(&object.id),
                    by_hand,
                };
                let row = row(ui, pictures, object, place);
                if row.taken && self.carrying.is_none() && !given_up {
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
                if let (Some(block), Some(objects)) = (blocks.last_mut(), under.last_mut()) {
                    block.row = Rect::from_min_max(pos2(row.rect.left(), block.top), row.rect.max);
                    objects.push(object.id);
                }
            }
            ui.add_space(6.0);
            // A row that's held is sewn where it's let go: before the
            // object whose row it's let go over.
            if let Some((id, to)) = panels::held_row(ui, &mut self.dragging, &placed) {
                let mut others = placed.iter().map(|placed| placed.id).filter(|other| *other != id);
                ask = Some(Ask::Move(id, others.nth(to)));
            }
            // A block that's held is sewn, all that's under its bar, where
            // it's let go: before the block it's let go over.
            if let Some((first, to)) = panels::held_row(ui, &mut self.carrying, &blocks) {
                let mut others = blocks.iter().map(|block| block.id).filter(|other| *other != first);
                if let Some(at) = blocks.iter().position(|block| block.id == first) {
                    ask = Some(Ask::MoveBlock(std::mem::take(&mut under[at]), others.nth(to)));
                }
            }
        });

        match ask {
            Some(Ask::After(id, after)) => {
                document.set_after(id, after);
            }
            Some(Ask::Move(id, before)) => {
                document.resequence_before(id, before);
            }
            Some(Ask::MoveBlock(ids, before)) => {
                document.resequence_all_before(&ids, before);
            }
            Some(Ask::Pick(id)) => {
                document.select(&[id]);
                self.from = Some(id);
            }
            Some(Ask::Toggle(id)) => {
                document.toggle_picked(id);
                self.from = Some(id);
            }
            Some(Ask::Through(id, with)) => {
                // Down the rows, in the order they're sewn: from the one
                // last clicked, while it's picked still; or else from
                // the first that is; or this one alone.
                let listed: Vec<ObjectId> = self.steps.iter().map(|step| step.object).collect();
                let picked = document.selection();
                let first = listed.iter().copied().find(|id| picked.contains(id));
                let from = (self.from.filter(|from| picked.contains(from))).or(first).unwrap_or(id);
                let place = |id: ObjectId| listed.iter().position(|other| *other == id);
                if let (Some(a), Some(b)) = (place(from), place(id)) {
                    let (mut objects, references) = if with {
                        (picked.to_vec(), document.picked_references().to_vec())
                    } else {
                        (Vec::new(), Vec::new())
                    };
                    objects.extend_from_slice(&listed[a.min(b)..=a.max(b)]);
                    document.pick(&objects, &references);
                    self.from = Some(from);
                }
            }
            Some(Ask::Hide(id, hidden)) => {
                document.set_hidden(id, hidden);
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
/// stitches it is. A block that isn't sewn, its objects all hidden, has
/// no number, and the rest at 40%, as their rows are. Pulled, where the
/// order is the person's to change (`by_hand`), it's taken, with all
/// that's under it, to be sewn elsewhere: whether it was taken just
/// now. While it's `held`, it's on the accent's soft wash. (`first`: the
/// object it's over.)
fn bar(ui: &mut Ui, block: &SequenceBlock, first: ObjectId, by_hand: bool, held: bool) -> bool {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let (space, _) = ui.allocate_exact_size(vec2(ui.available_width(), BAR_ROOM + BAR), Sense::hover());
    let bar = Rect::from_min_max(
        pos2(space.left() + 6.0, space.top() + BAR_ROOM),
        pos2(space.right() - 6.0, space.bottom()),
    );
    let number = number(block);
    let title = thread(block).title();
    let stitches = said.stitches(block.stitches);
    let moved = if by_hand { Sense::drag() } else { Sense::hover() };
    let mut told = ui.interact(bar, ui.scope_id().with(("block", first.0)), moved);
    if by_hand {
        told = told.on_hover_cursor(egui::CursorIcon::Grab);
    }
    let taken = by_hand && !held && panels::pulled(ui, &told);
    told.widget_info(|| {
        let stop = if block.stop { said.stop } else { "" };
        let parts = [number.as_deref().unwrap_or(""), title.as_str(), stop, stitches.as_str()];
        let all: Vec<&str> = parts.into_iter().filter(|part| !part.is_empty()).collect();
        WidgetInfo::labeled(Role::Label, true, all.join(" · "))
    });
    if !ui.is_rect_visible(space) {
        return taken;
    }
    let painter = ui.painter();
    if held {
        painter.rect_filled(space, CornerRadius::ZERO, colors.accent_wash_soft());
    }
    painter.rect_filled(bar, CornerRadius::same(8), colors.quiet_fill());
    let middle = bar.center().y;
    let share = if block.sewn { 1.0 } else { pictures::OFF };

    // Its number, white on the accent.
    let lead = match number {
        Some(number) => {
            let figures = painter.layout_no_wrap(number, theme::font(12.0, BOLD), colors.on_accent);
            let wide = (figures.size().x + 14.0).max(24.0);
            let capsule = Rect::from_min_size(pos2(bar.left() + 5.0, middle - 10.0), vec2(wide, 20.0));
            painter.rect_filled(capsule, CornerRadius::same(10), colors.accent);
            painter.galley(capsule.center() - figures.size() / 2.0, figures, colors.on_accent);
            capsule.right() + 8.0
        }
        None => bar.left() + 8.0,
    };

    // Its thread: a dot of its color, and what it's called.
    let dot = pos2(lead + 7.0, middle);
    let color = Color32::from_rgb(block.color.r, block.color.g, block.color.b);
    painter.circle_filled(dot, 7.0, faded(color, share));
    painter.circle_stroke(dot, 6.5, Stroke::new(1.0, faded(Color32::from_black_alpha(46), share)));

    // At the bar's right, how many stitches it is.
    let counted = painter.text(
        pos2(bar.right() - 8.0, middle),
        Align2::RIGHT_CENTER,
        stitches,
        theme::regular(11.0),
        faded(colors.text_secondary, share),
    );

    // Between them, its thread's name, as much of it as fits; and
    // after it, the stop.
    let from = dot.x + 7.0 + 8.0;
    let stop =
        (block.stop).then(|| painter.layout_no_wrap(said.stop.to_owned(), theme::regular(11.0), colors.text_secondary));
    let stop_wide = stop.as_ref().map_or(0.0, |stop| 8.0 + 12.0 + 3.0 + stop.size().x);
    let room = (counted.left() - 8.0 - from - stop_wide).max(0.0);
    let ink = faded(colors.text, share);
    let name = widgets::fitted(ui, &title, theme::font(13.0, SEMIBOLD), ink, room);
    let after = from + name.size().x;
    painter.galley(pos2(from, middle - name.size().y / 2.0), name, ink);
    if let Some(stop) = stop {
        let sign = Rect::from_center_size(pos2(after + 8.0 + 6.0, middle), Vec2::splat(12.0));
        icons::paint(painter, Icon::Pause, sign, colors.text_secondary);
        painter.galley(
            pos2(sign.right() + 3.0, middle - stop.size().y / 2.0),
            stop,
            colors.text_secondary,
        );
    }
    taken
}

/// A block's number at the machine: "3", or "3–4" of an object that
/// sews several threads; none, of a block that isn't sewn.
pub(crate) fn number(block: &SequenceBlock) -> Option<String> {
    match (block.sewn, block.first == block.last) {
        (false, _) => None,
        (true, true) => Some(block.first.to_string()),
        (true, false) => Some(format!("{}–{}", block.first, block.last)),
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

/// Where an object's row comes, and how it's to be shown.
struct Place {
    /// Where it comes in the sewing, counted from 1.
    number: usize,
    last: bool,
    /// Its row is held, to be sewn where it's let go; or its block's
    /// bar is.
    held: bool,
    picked: bool,
    /// Whether the order is the person's to change.
    by_hand: bool,
}

/// An object's row: its thread, where it comes in the sewing, a
/// picture of it, its name and how many stitches it is; then its eye,
/// what the thread does after it, unless it's the last, and the handle
/// it's dragged by, as it is by the rest of itself. Clicked, it's
/// picked, as a layer's row is; on the accent's soft wash while it's
/// picked, or held. Faded while it's off the cloth. Where the order
/// isn't the person's to change, the handle is at 35% and nothing drags
/// the row.
fn row(ui: &mut Ui, pictures: &Pictures, object: &Object, place: Place) -> Row {
    let Place {
        number,
        last,
        held,
        picked,
        by_hand,
    } = place;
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
    // every object but the last (or left to the plan).
    let button = Rect::from_center_size(pos2(handle.left() - 2.0 - AFTER / 2.0, middle), Vec2::splat(AFTER));
    let after = object.said_after();
    let pressed = (!last).then(|| {
        let pressed = ui.interact(button, within.with("after"), Sense::click());
        pressed.widget_info(|| WidgetInfo::labeled(Role::Button, true, said.after_object(name)));
        let now = after.map_or(said.as_planned, called);
        let pressed = pressed.on_hover_text(format!("{}: {now}", said.after_this_object));
        egui::Popup::menu(&pressed)
            .align(egui::RectAlign::BOTTOM_END)
            .gap(4.0)
            .show(|ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
                if choice(ui, said.as_planned, after.is_none(), planned).clicked() {
                    ask = Some(Ask::After(id, None));
                    ui.close();
                }
                for way in WAYS {
                    let drawn = |ui: &Ui, middle, ink| picture(ui, way, middle, ink);
                    if choice(ui, called(way), Some(way) == after, drawn).clicked() {
                        ask = Some(Ask::After(id, Some(way)));
                        ui.close();
                    }
                }
            });
        pressed
    });
    // Before that, its eye. The rest of the row, before them, is
    // clicked to pick it, and dragged as the handle is: once it's pulled
    // from where it was pressed.
    let eye = Rect::from_min_max(
        pos2(button.left() - 2.0 - EYE, rect.top()),
        pos2(button.left() - 2.0, rect.bottom()),
    );
    let body = Rect::from_min_max(rect.min, pos2(eye.left(), rect.bottom()));
    let sense = if by_hand {
        Sense::click_and_drag()
    } else {
        Sense::click()
    };
    let body = ui.interact(body, within.with("row"), sense);
    taken |= by_hand && !held && panels::pulled(ui, &body);
    // (With Ctrl, or ⌘, held: with the others picked, or let go; with
    // Shift, all from the one last clicked to it.)
    if body.clicked() {
        let keys = ui.input(|input| input.modifiers);
        let (also, through) = (keys.command || keys.ctrl, keys.shift);
        ask = Some(match (through, also) {
            (true, _) => Ask::Through(id, also),
            (false, true) => Ask::Toggle(id),
            (false, false) => Ask::Pick(id),
        });
    }
    if !ui.is_rect_visible(rect) {
        return Row { rect, ask, taken };
    }

    let painter = ui.painter();
    if picked || held {
        painter.rect_filled(rect, CornerRadius::ZERO, colors.accent_wash_soft());
    } else if body.hovered() {
        painter.rect_filled(rect, CornerRadius::ZERO, colors.quiet_fill());
    }
    if !last {
        let under = Stroke::new(1.0, colors.divider);
        painter.hline((rect.left() + 14.0)..=rect.right(), rect.bottom() - 0.5, under);
    }
    let share = if object.hidden { pictures::OFF } else { 1.0 };
    let words_from = pictures.lead(ui, rect, object, number);
    let room = eye.left() - 6.0 - words_from;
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

    // Its eye: plain while it's on the cloth, in the accent while it's
    // off. Pressed, it's taken off, or put back.
    let (icon, does) = if object.hidden {
        (Icon::Hidden, said.show_layer)
    } else {
        (Icon::Eye, said.hide_layer)
    };
    let ink = if object.hidden {
        colors.accent
    } else {
        colors.text_secondary
    };
    let does = format!("{does} {name}");
    if layers::switch(ui, eye, within.with("eye"), icon, 15.0, ink, does, object.hidden).clicked() {
        ask = Some(Ask::Hide(id, !object.hidden));
    }

    let painter = ui.painter();
    if let Some(pressed) = pressed {
        let ground = if pressed.is_pointer_button_down_on() || pressed.hovered() {
            colors.pressed_fill()
        } else {
            colors.quiet_fill()
        };
        painter.rect_filled(button, CornerRadius::same(7), ground);
        // (In the accent, once something's said of it.)
        match after {
            Some(after) => picture(ui, after, button.center(), colors.accent),
            None => planned(ui, button.center(), colors.icon()),
        }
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
    let enabled = response.enabled();
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, chosen, name));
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

/// A picture of what the thread does after an object where it's left to
/// the plan, about `middle`: a ring of dashes.
fn planned(ui: &Ui, middle: egui::Pos2, ink: Color32) {
    let sign = Rect::from_center_size(middle, Vec2::splat(15.0));
    icons::paint(ui.painter(), Icon::Automatic, sign, ink);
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
