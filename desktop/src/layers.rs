//! The layers: what's in the design, in the order it's sewn, in a panel
//! down the right of the work area. A click on one picks it out on the
//! cloth, alone; with Ctrl (or ⌘) held, with the others picked, or lets
//! it go; with Shift held, with all from the one last clicked to it. Its
//! check picks it with the others checked, or lets it go; its eye takes it off the cloth, and its lock keeps the arrow from
//! moving it. Clicked twice, or with F2, or from its menu, it's given
//! another name; its menu copies it too, or deletes it unless it's locked.
//!
//! A layer that something's likely to go wrong with when the design is
//! sewn has the sign of it after its stitches (see [`crate::issues`]).
//!
//! The panel's head has three buttons: a pin, on while the panel is
//! docked and off while it floats, which lets it float and docks it
//! again where it last was; one that lists the layers in the order
//! they're sewn (off, as it is at first, the last sewn is first, as
//! they lie on the cloth); and one that opens its menu, which docks the
//! panels at the window's other side, or lets them float over the work
//! area, where they're dragged about by the head, and made taller or
//! shorter by the foot's lower edge. Its foot says how many layers
//! there are. Clicked twice, its head folds the panel to the head
//! alone, and opens it again; so does Collapse, and Expand, in its
//! menu. Docked, its head dragged lets it float, and it follows the
//! pointer from there.
//!
//! Put away by the bar's button, the docked panels are a bar of their
//! icons down the same side: the layers' icon there brings the panel
//! out beside it, over the work area, and puts it back.

use crate::document::{self, Document, Thread};
use crate::icons::{self, Icon};
use crate::issues::{self, Issue};
use crate::settings::{Dock, Settings};
use crate::theme::{self, BOLD, MEDIUM, SEMIBOLD, faded, hex};
use crate::widgets;
use crate::words::words;
use broidy_engine::model::{Design, Object, ObjectId};
use broidy_engine::plan;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Key, Layout, Modifiers, Pos2, Rect, Response, Role, Sense, Shape,
    Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use std::collections::HashMap;

/// How wide the panels down the right of the work area are.
pub const WIDE: f32 = 300.0;
/// How tall the panel's head is, with its title, and its foot.
const HEAD: f32 = 40.0;
const FOOT: f32 = 26.0;
/// How tall the panel is while it floats, where there's the room and
/// until it's made another height, and how far from the work area's
/// edges it is until it's dragged.
const FLOAT_TALL: f32 = 440.0;
const FLOAT_ROOM: f32 = 12.0;
/// The least it's made: its head, its foot, and two layers between.
const FLOAT_LEAST: f32 = HEAD + FOOT + 2.0 * ROW;
/// How much of the foot's lower edge is held to make it taller or
/// shorter: this far up into the foot, and the line under it.
const EDGE: f32 = 5.0;
/// The name the settings keep where it floats under.
pub const NAME: &str = "layers";
/// How wide the bar of icons the docked panels are put away into is,
/// and how far from it a panel is that's out beside its icon.
pub const STRIP: f32 = 44.0;
const BESIDE: f32 = 6.0;

/// How the panel is shown: docked down a side of the work area,
/// floating over the window, or out beside its icon in the bar the
/// docked panels are put away into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Docked,
    Floating,
    Beside,
}
/// How tall a layer's row is, and its picture across.
const ROW: f32 = 48.0;
const PICTURE: f32 = 36.0;
/// The room round what's drawn in a picture.
const PICTURE_ROOM: f32 = 5.0;
/// What a layer's picture is drawn on, light or dark: a cloth's color.
const PICTURE_GROUND: Color32 = hex(0xF1EFEA);
/// How wide each of a row's three buttons is.
const SWITCH: f32 = 28.0;
/// How much of itself a layer that's off the cloth is shown at.
const OFF: f32 = 0.4;

/// What a layer sews, to show in its row: how many stitches, and its
/// thread as it lies, fitted to the picture (from its middle).
struct Sewn {
    stitches: usize,
    lines: Vec<(Color32, Vec<Pos2>)>,
}

impl Sewn {
    fn of(threads: &[&Thread], stitches: usize) -> Sewn {
        let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
        for thread in threads {
            low = [low[0].min(thread.bounds.min.x), low[1].min(thread.bounds.min.y)];
            high = [high[0].max(thread.bounds.max.x), high[1].max(thread.bounds.max.y)];
        }
        let room = f64::from(PICTURE - 2.0 * PICTURE_ROOM);
        let scale = (room / (high[0] - low[0]).max(0.1)).min(room / (high[1] - low[1]).max(0.1));
        let middle = [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0];
        let lines = (threads.iter())
            .map(|thread| {
                let place = |p: &[f32; 2]| {
                    pos2(
                        ((f64::from(p[0]) - middle[0]) * scale) as f32,
                        ((f64::from(p[1]) - middle[1]) * scale) as f32,
                    )
                };
                // (No finer than the picture can show.)
                let mut points: Vec<Pos2> = Vec::new();
                for (i, p) in thread.points.iter().enumerate() {
                    let at = place(p);
                    let last = i + 1 == thread.points.len();
                    if last || points.last().is_none_or(|before| before.distance(at) >= 0.5) {
                        points.push(at);
                    }
                }
                let color = Color32::from_rgb(thread.color.r, thread.color.g, thread.color.b);
                (color, points)
            })
            .collect();
        Sewn { stitches, lines }
    }

    /// What an object that's off the cloth would sew, were it the only
    /// one on it: `empty` is its design, with nothing in it.
    fn alone(empty: &Design, object: &Object) -> Sewn {
        let mut design = empty.clone();
        let mut object = object.clone();
        object.hidden = false;
        object.layer = None;
        design.objects.push(object);
        let plan = plan::plan(&design);
        let threads = document::threads(&plan);
        Sewn::of(&threads.iter().collect::<Vec<_>>(), plan.stitch_count())
    }
}

/// A layer being given another name.
struct Renaming {
    id: ObjectId,
    typed: String,
    /// It hasn't been given the keys yet.
    fresh: bool,
}

/// Where a layer comes in the list: counted from none, whether it's
/// the last, and the issues that are about it.
struct Place<'a> {
    index: usize,
    last: bool,
    flagged: &'a [&'a Issue],
}

/// What was asked for in the panel.
enum Ask {
    Pick(ObjectId),
    Toggle(ObjectId),
    /// All from the one last clicked through to this one: and with
    /// what's picked already, or in its place.
    Through(ObjectId, bool),
    Hide(ObjectId, bool),
    Lock(ObjectId, bool),
    Rename(ObjectId),
    Name(ObjectId, String),
    Copy(ObjectId),
    Delete(ObjectId),
}

/// The panel of layers, and what it keeps from one drawing to the next.
#[derive(Default)]
pub struct Layers {
    /// Which working out of the design's stitches the rows were made
    /// from (see [`Document::planned`]).
    planned: Option<u64>,
    /// What each layer on the cloth sews.
    sewn: HashMap<ObjectId, Sewn>,
    /// What each layer off it would: with the object as it was when
    /// that was worked out, not to work it out again until it changes.
    off: HashMap<ObjectId, (Object, Sewn)>,
    renaming: Option<Renaming>,
    /// The layer last clicked, or checked: where a click with Shift
    /// held picks from.
    from: Option<ObjectId>,
    /// The layer an issue was about, to bring into sight.
    reveal: Option<ObjectId>,
    /// Its head is held, to drag it about while it floats (taken
    /// docked, it's let float): how far from the head's corner it was
    /// taken. It follows the pointer until the button's let go.
    held: Option<Vec2>,
    /// Its foot's lower edge is held, to make it taller or shorter:
    /// how far under the edge it was taken.
    sizing: Option<f32>,
    /// It was let go, where it was dragged to or as tall as it was
    /// made: that's to be written down.
    let_go: bool,
}

impl Layers {
    /// Works out what each layer shows, once for each working out of
    /// the design's stitches.
    fn refresh(&mut self, document: &Document) {
        if self.planned == Some(document.planned()) {
            return;
        }
        self.planned = Some(document.planned());
        let counts = document.plan.object_stitches();
        let mut of: HashMap<ObjectId, Vec<&Thread>> = HashMap::new();
        for thread in &document.threads {
            if let Some(object) = thread.object {
                of.entry(object).or_default().push(thread);
            }
        }
        self.sewn = (of.iter())
            .map(|(id, threads)| (*id, Sewn::of(threads, counts.get(id).copied().unwrap_or(0))))
            .collect();
        let design = &document.design;
        let mut empty: Option<Design> = None;
        let mut off = HashMap::new();
        for object in design.objects.iter().filter(|object| !design.is_sewn(object)) {
            let kept = self.off.remove(&object.id).filter(|(was, _)| was == object);
            let kept = kept.unwrap_or_else(|| {
                let empty = empty.get_or_insert_with(|| {
                    let mut empty = design.clone();
                    empty.objects.clear();
                    empty
                });
                (object.clone(), Sewn::alone(empty, object))
            });
            off.insert(object.id, kept);
        }
        self.off = off;
    }

    /// How many stitches a layer is, on the cloth or off it.
    fn stitches(&self, id: ObjectId) -> usize {
        (self.sewn.get(&id))
            .or(self.off.get(&id).map(|(_, sewn)| sewn))
            .map_or(0, |sewn| sewn.stitches)
    }

    /// An issue chosen in the list was about this layer: its row is
    /// brought into sight, and it's where a click with Shift held
    /// picks from.
    pub fn reveal(&mut self, id: ObjectId) {
        (self.reveal, self.from) = (Some(id), Some(id));
    }

    /// The panel floating: where it was dragged to by its head, and as
    /// tall as it was made by its foot's lower edge, kept whole inside
    /// the window; until it's dragged, at the top right of the work
    /// area, which is `within`. Where it is and how tall are the
    /// settings', which have them the next time the app is opened.
    pub fn float(&mut self, ctx: &egui::Context, within: Rect, document: &mut Document, settings: &mut Settings) {
        let (window, room) = (ctx.content_rect(), within.shrink(FLOAT_ROOM));
        let mut kept = settings.floating(NAME);
        // (The line round it is outside its size. Folded, it's its
        // head alone, and as tall as it was when it's opened again.)
        let collapsed = settings.is_collapsed(NAME);
        let most = (window.height() - 2.0).max(FLOAT_LEAST);
        let tall = kept.tall.unwrap_or(FLOAT_TALL.min(room.height()));
        let tall = if collapsed { HEAD } else { tall.clamp(FLOAT_LEAST, most) };
        let size = vec2(WIDE, tall);
        let whole = size + Vec2::splat(2.0);
        let (low, high) = (window.min, (window.max - whole).max(window.min));
        let in_window = |at: Pos2| pos2(at.x.clamp(low.x, high.x), at.y.clamp(low.y, high.y));
        // Held by its head, it follows the pointer from where the head
        // was taken, until it's let go: whether it was taken floating,
        // or docked, which let it float.
        let pointer = ctx.input(|input| input.pointer.latest_pos());
        let led = |held: Vec2| {
            pointer.map(|pointer| {
                let to = in_window(pointer - held - Vec2::splat(1.0));
                [to.x, to.y]
            })
        };
        if let Some(to) = self.held.and_then(led) {
            kept.at = Some(to);
        }
        let at = (kept.at).map_or(pos2(room.right() - whole.x, room.top()), |[x, y]| pos2(x, y));
        let at = in_window(at);
        // (Over the bars under the cloth, wherever it's dragged.)
        let id = egui::Id::unique("layers-float");
        ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, id));
        egui::Area::new(id)
            .order(egui::Order::Middle)
            .fixed_pos(at)
            .constrain(false)
            .show(ctx, |ui| {
                let rect = self.framed(ui, size, Shown::Floating, document, settings);
                // Its foot's lower edge makes it taller or shorter, no
                // further than the window's lower edge. (Not while
                // it's folded: it has no foot.)
                if !collapsed && let Some(tall) = self.edge(ui, id, rect, window.bottom() - 1.0) {
                    kept.tall = Some(tall);
                }
            });
        // (Its head may have been taken just now.)
        if let Some(held) = self.held {
            if let Some(to) = led(held) {
                kept.at = Some(to);
            }
            if ctx.input(|input| input.pointer.primary_down()) {
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            } else {
                (self.held, self.let_go) = (None, true);
            }
        }
        settings.floats(NAME, kept);
        if std::mem::take(&mut self.let_go) {
            settings.keep();
        }
    }

    /// The panel out beside its icon, which is at `icon` in the bar the
    /// docked panels are put away into, which is `strip`: at the side
    /// of the bar that's the cloth's, its top at the icon's, whole
    /// between the bar's ends. It's as tall as it's made by its foot's
    /// lower edge, there or floating: the settings have that.
    pub fn beside(
        &mut self,
        ctx: &egui::Context,
        icon: Rect,
        strip: Rect,
        document: &mut Document,
        settings: &mut Settings,
    ) {
        let mut kept = settings.floating(NAME);
        // (Folded, it's its head alone, and as tall as it was when
        // it's opened again.)
        let collapsed = settings.is_collapsed(NAME);
        let most = (strip.height() - 2.0 * BESIDE - 2.0).max(FLOAT_LEAST);
        let tall = kept.tall.unwrap_or(FLOAT_TALL).clamp(FLOAT_LEAST, most);
        let size = vec2(WIDE, if collapsed { HEAD } else { tall });
        let x = if settings.panels_at == Dock::Left {
            strip.right() + BESIDE
        } else {
            strip.left() - BESIDE - size.x - 2.0
        };
        let lowest = (strip.bottom() - BESIDE - size.y - 2.0).max(strip.top() + BESIDE);
        let y = icon.top().clamp(strip.top() + BESIDE, lowest);
        let id = egui::Id::unique("layers-beside");
        ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, id));
        egui::Area::new(id)
            .order(egui::Order::Middle)
            .fixed_pos(pos2(x, y))
            .constrain(false)
            .show(ctx, |ui| {
                let rect = self.framed(ui, size, Shown::Beside, document, settings);
                // Its foot's lower edge makes it taller or shorter, no
                // further than the bar's lower end. (Not while it's
                // folded: it has no foot.)
                if !collapsed && let Some(tall) = self.edge(ui, id, rect, strip.bottom() - BESIDE - 1.0) {
                    kept.tall = Some(tall);
                }
            });
        settings.floats(NAME, kept);
        if std::mem::take(&mut self.let_go) {
            settings.keep();
        }
    }

    /// The lower edge of the panel's foot, where the panel is in a
    /// frame of its own at `rect`: held, it makes the panel taller or
    /// shorter, its head staying where it is, and the pointer says so
    /// over it. No shorter than two layers, nor lower than `lowest`.
    /// Gives how tall the panel is made, while the edge is held.
    fn edge(&mut self, ui: &mut Ui, id: egui::Id, rect: Rect, lowest: f32) -> Option<f32> {
        let edge = Rect::from_min_max(
            pos2(rect.left(), rect.bottom() - EDGE),
            pos2(rect.right(), rect.bottom() + 1.0),
        );
        let held = ui
            .interact(edge, id.with("tall"), Sense::drag())
            .on_hover_and_drag_cursor(egui::CursorIcon::ResizeVertical);
        let pointer = held.interact_pointer_pos();
        if held.drag_started() {
            self.sizing = pointer.map(|pointer| pointer.y - rect.bottom());
        }
        let tall = self.sizing.zip(pointer).map(|(under, pointer)| {
            let most = (lowest - rect.top()).max(FLOAT_LEAST);
            (pointer.y - under - rect.top()).clamp(FLOAT_LEAST, most)
        });
        if held.drag_stopped() {
            (self.sizing, self.let_go) = (None, true);
        }
        tall
    }

    /// The panel in a frame of its own, over what's under it: solid,
    /// with the tile's corners, a line round it and the panel's
    /// shadow. Gives the room it has inside the line.
    fn framed(
        &mut self,
        ui: &mut Ui,
        size: Vec2,
        how: Shown,
        document: &mut Document,
        settings: &mut Settings,
    ) -> Rect {
        let colors = theme::palette(ui.ctx());
        let shadow = ui.ctx().global_style().visuals.window_shadow;
        let framed = egui::Frame::new()
            .fill(colors.bar)
            .stroke(Stroke::new(1.0, colors.divider))
            .corner_radius(theme::TILE)
            .shadow(shadow)
            .show(ui, |ui| {
                // (A press anywhere on it is its own, not the cloth's
                // under it.)
                let (rect, _) = ui.allocate_exact_size(size, Sense::click());
                let inside = egui::UiBuilder::new()
                    .max_rect(rect)
                    .layout(Layout::top_down(Align::Min));
                let mut inside = ui.new_child(inside);
                inside.set_clip_rect(rect);
                self.show(&mut inside, document, settings, how);
                rect
            });
        framed.inner
    }

    /// The panel, in the room it's given: its head, with its icon, its
    /// title and its two buttons; the layers under it, scrolled once they don't
    /// fit; and its foot, with how many they are. While it floats, its
    /// head is what it's dragged about by. Folded, it's its head alone.
    pub fn show(&mut self, ui: &mut Ui, document: &mut Document, settings: &mut Settings, how: Shown) {
        self.refresh(document);
        let colors = theme::palette(ui.ctx());
        let said = words();
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let whole = ui.max_rect();
        let line = Stroke::new(1.0, colors.divider);

        let (floats, docked) = (how == Shown::Floating, how == Shown::Docked);
        // (A layer that's to be brought into sight opens the panel.)
        if self.reveal.is_some() {
            settings.collapses(NAME, false);
        }
        let collapsed = settings.is_collapsed(NAME);
        let grip = if floats || docked {
            Sense::click_and_drag()
        } else {
            Sense::click()
        };
        let (head, grip) = ui.allocate_exact_size(vec2(ui.available_width(), HEAD), grip);
        let taken = ui.input(|input| input.pointer.press_origin());
        // Clicked twice, the head folds the panel to itself alone, or
        // opens it again.
        if grip.double_clicked() {
            settings.collapses(NAME, !collapsed);
        }
        if floats {
            // It follows the pointer from where the head was taken
            // (see [`Layers::float`]).
            if grip.drag_started() {
                self.held = taken.map(|taken| taken - head.min);
            }
            if self.held.is_none() && grip.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
        } else if docked {
            // Docked, its head dragged lets it float, and it follows
            // the pointer from there. (Dragged: taken somewhere else,
            // not held where it is.)
            let pointer = grip.interact_pointer_pos().filter(|_| grip.dragged());
            if let (Some(taken), Some(pointer)) = (taken, pointer)
                && taken.distance(pointer) > 6.0
            {
                self.held = Some(taken - head.min);
                settings.docks_panels(Dock::Float);
            }
        } else {
            self.held = None;
        }
        let titled = egui::UiBuilder::new()
            .max_rect(head.shrink2(vec2(14.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center));
        ui.scope_builder(titled, |ui| {
            // Its icon, then its name 8 after it.
            let (sign, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
            icons::paint(ui.painter(), Icon::Layers, sign, colors.text);
            ui.add_space(8.0);
            // (Not to be picked out as text: a drag on it is the head's.)
            let title = egui::RichText::new(said.layers)
                .font(theme::font(16.0, BOLD))
                .color(colors.text);
            ui.add(egui::Label::new(title).selectable(false));
        });
        // (Folded in a frame of its own, the head has the frame's line
        // under it.)
        if !collapsed || docked {
            ui.painter().hline(head.x_range(), head.bottom() - 0.5, line);
        }
        // At the head's right, the panel's menu: where it is, docked
        // at the window's left or its right, or floating, of which it
        // offers the two it isn't at; and Collapse, or Expand. Before it, the order the layers
        // are listed in: as they're sewn, the first at the top; or,
        // off, the last at the top, as they lie on the cloth.
        let buttons = egui::UiBuilder::new()
            .max_rect(head.shrink2(vec2(8.0, 0.0)))
            .layout(Layout::right_to_left(Align::Center));
        let mut inside = ui.new_child(buttons);
        inside.spacing_mut().item_spacing = vec2(2.0, 0.0);
        let menu = widgets::icon_button(&mut inside, Icon::Menu, said.panel_options, 28.0);
        egui::Popup::menu(&menu)
            .align(egui::RectAlign::BOTTOM_END)
            .gap(4.0)
            .show(|ui| {
                let places = [
                    (said.dock_left, Dock::Left),
                    (said.dock_right, Dock::Right),
                    (said.float, Dock::Float),
                ];
                for (name, at) in places {
                    if at != settings.panels_at && ui.button(name).clicked() {
                        settings.docks_panels(at);
                    }
                }
                // Under a line, what the head clicked twice does too:
                // the panel folded to its head, or opened again.
                ui.separator();
                let fold = if collapsed { said.expand } else { said.collapse };
                if ui.button(fold).clicked() {
                    settings.collapses(NAME, !collapsed);
                }
            });
        let ordered = settings.layers_in_sewing_order;
        let order =
            widgets::icon_button_chosen(&mut inside, Icon::SewingOrder, said.list_in_sewing_order, 28.0, ordered);
        if order.clicked() {
            settings.lists_layers(!ordered);
        }
        // And before that, the pin: on while the panel is docked, off
        // while it floats. Pressed off, it lets the panel float;
        // pressed on, it docks it at the side it was last docked at.
        let pinned = !floats;
        if widgets::icon_button_chosen(&mut inside, Icon::Pin, said.pin, 28.0, pinned).clicked() {
            settings.pins_panels(!pinned);
        }
        if collapsed {
            self.renaming = None;
            return;
        }

        // The foot: how many layers there are.
        let foot = Rect::from_min_max(pos2(whole.left(), whole.bottom() - FOOT), whole.max);
        ui.painter().hline(foot.x_range(), foot.top() + 0.5, line);
        let counted = egui::UiBuilder::new()
            .max_rect(foot.shrink2(vec2(14.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center));
        let mut inside = ui.new_child(counted);
        widgets::quiet(&mut inside, said.layer_count(document.design.objects.len()), 11.0);

        // Between them, the layers.
        let room = Rect::from_min_max(head.left_bottom(), foot.right_top());
        let within = egui::UiBuilder::new()
            .max_rect(room)
            .layout(Layout::top_down(Align::Min));
        let mut list = ui.new_child(within);
        list.set_clip_rect(room.intersect(ui.clip_rect()));
        list.spacing_mut().item_spacing = Vec2::ZERO;
        let ui = &mut list;
        if document.design.objects.is_empty() {
            self.renaming = None;
            ui.add_space(20.0);
            ui.vertical_centered(|ui| widgets::quiet(ui, said.nothing_drawn, 13.0));
            return;
        }
        // (What each layer's issues are, for its row.)
        let mut flags: HashMap<ObjectId, Vec<&Issue>> = HashMap::new();
        for issue in document.issues() {
            if let Some(object) = issue.object {
                flags.entry(object).or_default().push(issue);
            }
        }

        // F2 names the one that's picked, while the keys are no field's.
        let elsewhere = ui.memory(|memory| memory.focused().is_some() || memory.top_modal_layer().is_some());
        let mut ask = None;
        if let [one] = document.selection()
            && self.renaming.is_none()
            && !elsewhere
            && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::F2))
        {
            ask = Some(Ask::Rename(*one));
        }

        let mut renaming = self.renaming.take();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let objects = &document.design.objects;
            let listed: Vec<usize> = if ordered {
                (0..objects.len()).collect()
            } else {
                (0..objects.len()).rev().collect()
            };
            for (row, index) in listed.into_iter().enumerate() {
                let object = &objects[index];
                let place = Place {
                    index,
                    last: row + 1 == objects.len(),
                    flagged: flags.get(&object.id).map_or(&[][..], |flagged| &flagged[..]),
                };
                let asked = self.row(ui, document, object, place, &mut renaming);
                ask = asked.or(ask.take());
            }
        });
        self.renaming = renaming;
        self.reveal = None;
        drop(flags);

        match ask {
            Some(Ask::Pick(id)) => {
                document.select(&[id]);
                self.from = Some(id);
            }
            Some(Ask::Toggle(id)) => {
                document.toggle_picked(id);
                self.from = Some(id);
            }
            Some(Ask::Through(id, with)) => {
                // From the one last clicked, while it's picked still;
                // or else from the first that is; or this one alone.
                let picked = document.selection();
                let from = (self.from.filter(|from| picked.contains(from)))
                    .or(picked.first().copied())
                    .unwrap_or(id);
                let order: Vec<ObjectId> = document.design.objects.iter().map(|object| object.id).collect();
                let place = |id: ObjectId| order.iter().position(|other| *other == id);
                if let (Some(a), Some(b)) = (place(from), place(id)) {
                    let mut through = order[a.min(b)..=a.max(b)].to_vec();
                    if with {
                        through.extend_from_slice(picked);
                    }
                    document.select(&through);
                    self.from = Some(from);
                }
            }
            Some(Ask::Hide(id, hidden)) => {
                document.set_hidden(id, hidden);
            }
            Some(Ask::Lock(id, locked)) => {
                document.set_locked(id, locked);
            }
            Some(Ask::Rename(id)) => {
                self.renaming = document.design.object(id).map(|object| Renaming {
                    id,
                    typed: object.name.clone(),
                    fresh: true,
                });
            }
            Some(Ask::Name(id, name)) => {
                document.rename(id, &name);
                self.renaming = None;
            }
            Some(Ask::Copy(id)) => {
                document.copy(&[id]);
            }
            Some(Ask::Delete(id)) => {
                document.delete(&[id]);
            }
            None => {}
        }
    }

    /// A layer's row: its thread, where it comes in the sewing, a
    /// picture of it, its name and how many stitches it is; then its
    /// check, its eye and its lock. Faded while it's off the cloth.
    fn row(
        &self,
        ui: &mut Ui,
        document: &Document,
        object: &Object,
        place: Place<'_>,
        renaming: &mut Option<Renaming>,
    ) -> Option<Ask> {
        let Place { index, last, flagged } = place;
        let colors = theme::palette(ui.ctx());
        let said = words();
        let (id, name) = (object.id, object.name.as_str());
        let picked = document.selection().contains(&id);
        let mut ask = None;

        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
        let switches = rect.right() - 4.0 - 3.0 * SWITCH;
        let main = Rect::from_min_max(rect.min, pos2(switches, rect.bottom()));
        let within = ui.scope_id().with(("layer", id.0));
        let response = ui.interact(main, within, Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, picked, name));
        // (Ctrl on a Mac too, beside its own ⌘.)
        let held = ui.input(|input| input.modifiers);
        let (also, through) = (held.command || held.ctrl, held.shift);
        if response.clicked() {
            ask = Some(match (through, also) {
                (true, _) => Ask::Through(id, also),
                (false, true) => Ask::Toggle(id),
                (false, false) => Ask::Pick(id),
            });
        }
        if response.double_clicked() && !also && !through {
            ask = Some(Ask::Rename(id));
        }
        // Its menu: another name for it; another of it; or none of it,
        // unless it's locked.
        response.context_menu(|ui| {
            if ui.button(said.rename).clicked() {
                ask = Some(Ask::Rename(id));
            }
            if ui.button(said.copy).clicked() {
                ask = Some(Ask::Copy(id));
            }
            if !object.locked && ui.button(said.delete).clicked() {
                ask = Some(Ask::Delete(id));
            }
        });

        let named = renaming.as_ref().is_some_and(|renaming| renaming.id == id);
        if named && renaming.as_ref().is_some_and(|renaming| renaming.fresh) {
            // (Where it can be seen, to be typed.)
            ui.scroll_to_rect(rect, None);
        }
        if self.reveal == Some(id) {
            ui.scroll_to_rect(rect, Some(Align::Center));
        }
        if !ui.is_rect_visible(rect) && !named {
            return ask;
        }

        let painter = ui.painter();
        if picked {
            painter.rect_filled(rect, CornerRadius::ZERO, colors.accent_wash_soft());
        } else if response.hovered() {
            painter.rect_filled(rect, CornerRadius::ZERO, colors.quiet_fill());
        }
        if !last {
            let under = Stroke::new(1.0, colors.divider);
            painter.hline((rect.left() + 14.0)..=rect.right(), rect.bottom() - 0.5, under);
        }
        let share = if object.hidden { OFF } else { 1.0 };
        let middle = rect.center().y;

        // Its thread, down the row's left.
        let thread = Color32::from_rgb(object.thread.r, object.thread.g, object.thread.b);
        let strip = Rect::from_min_max(
            pos2(rect.left() + 8.0, middle - 17.0),
            pos2(rect.left() + 12.0, middle + 17.0),
        );
        painter.rect_filled(strip, CornerRadius::same(2), thread);
        let edge = Stroke::new(0.5, Color32::from_black_alpha(38));
        painter.rect_stroke(strip, CornerRadius::same(2), edge, StrokeKind::Inside);

        // Where it comes in the sewing.
        painter.text(
            pos2(rect.left() + 38.0, middle),
            Align2::RIGHT_CENTER,
            (index + 1).to_string(),
            theme::regular(12.0),
            colors.text_secondary,
        );

        // A picture of it: its thread as it lies.
        let picture = Rect::from_center_size(pos2(rect.left() + 46.0 + PICTURE / 2.0, middle), Vec2::splat(PICTURE));
        painter.rect_filled(picture, CornerRadius::same(7), faded(PICTURE_GROUND, share));
        let sewn = (self.sewn.get(&id)).or(self.off.get(&id).map(|(_, sewn)| sewn));
        for (color, points) in sewn.iter().flat_map(|sewn| &sewn.lines) {
            let points: Vec<Pos2> = points.iter().map(|p| picture.center() + p.to_vec2()).collect();
            painter.add(Shape::line(points, Stroke::new(1.2, faded(*color, share))));
        }

        // Its name, and under it how many stitches it is; or the field
        // its name is typed in.
        let words_from = picture.right() + 10.0;
        let room = switches - 4.0 - words_from;
        if named {
            let field = Rect::from_min_max(
                pos2(words_from - 6.0, middle - 13.0),
                pos2(switches - 2.0, middle + 13.0),
            );
            match name_field(ui, field, within.with("name"), renaming) {
                Some(Some(name)) => ask = Some(Ask::Name(id, name)),
                // (Given up: the name it has stays.)
                Some(None) => *renaming = None,
                None => {}
            }
        } else {
            let ink = faded(colors.text, share);
            let called = widgets::fitted(ui, name, theme::font(14.0, SEMIBOLD), ink, room);
            ui.painter().galley(pos2(words_from, middle - 17.0), called, ink);
            let counted = ui.painter().text(
                pos2(words_from, middle + 10.0),
                Align2::LEFT_CENTER,
                said.stitches(self.stitches(id)),
                theme::regular(11.0),
                faded(colors.text_secondary, share),
            );
            // Its sign, where something's likely to go wrong with it:
            // in the color of the worst of it, with what to hover for.
            if let Some(worst) = issues::worst(flagged.iter().copied()) {
                let sign = Rect::from_center_size(pos2(counted.right() + 5.0 + 6.0, middle + 10.0), Vec2::splat(12.0));
                icons::paint(ui.painter(), Icon::Issue, sign, issues::ink(worst, colors));
                let flag = ui.interact(sign.expand(3.0), within.with("flag"), Sense::hover());
                flag.widget_info(|| WidgetInfo::labeled(Role::Image, true, said.has_issues));
                let titles: Vec<&str> = flagged.iter().map(|issue| issue.title()).collect();
                flag.on_hover_text(titles.join("\n"));
            }
        }

        // Its check: on, it's one of the ones picked; off, it isn't.
        let place = |k: f32| {
            Rect::from_min_max(
                pos2(switches + k * SWITCH, rect.top()),
                pos2(switches + (k + 1.0) * SWITCH, rect.bottom()),
            )
        };
        let (icon, ink, does) = if picked {
            (Icon::CheckCircle, colors.accent, said.deselect_layer)
        } else {
            (Icon::Unchecked, faded(colors.text, 0.3), said.select_layer)
        };
        let check = switch(
            ui,
            place(0.0),
            within.with("check"),
            icon,
            18.0,
            ink,
            format!("{does} {name}"),
            picked,
        );
        if check.clicked() {
            ask = Some(Ask::Toggle(id));
        }
        // Its eye and its lock: plain while they're off, in the accent on.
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
        let eye = switch(
            ui,
            place(1.0),
            within.with("eye"),
            icon,
            15.0,
            ink,
            format!("{does} {name}"),
            object.hidden,
        );
        if eye.clicked() {
            ask = Some(Ask::Hide(id, !object.hidden));
        }
        let (icon, does) = if object.locked {
            (Icon::Locked, said.unlock_layer)
        } else {
            (Icon::Unlocked, said.lock_layer)
        };
        let ink = if object.locked {
            colors.accent
        } else {
            colors.text_secondary
        };
        let lock = switch(
            ui,
            place(2.0),
            within.with("lock"),
            icon,
            15.0,
            ink,
            format!("{does} {name}"),
            object.locked,
        );
        if lock.clicked() {
            ask = Some(Ask::Lock(id, !object.locked));
        }
        ask
    }
}

/// One of a row's buttons: its icon alone, with what it does to hover for.
#[allow(clippy::too_many_arguments)]
fn switch(
    ui: &mut Ui,
    rect: Rect,
    id: egui::Id,
    icon: Icon,
    across: f32,
    ink: Color32,
    does: String,
    on: bool,
) -> Response {
    let colors = theme::palette(ui.ctx());
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, &does));
    if ui.is_rect_visible(rect) {
        let ground = Rect::from_center_size(rect.center(), Vec2::splat(26.0));
        if response.is_pointer_button_down_on() {
            ui.painter()
                .rect_filled(ground, CornerRadius::same(6), colors.pressed_fill());
        } else if response.hovered() {
            ui.painter()
                .rect_filled(ground, CornerRadius::same(6), colors.quiet_fill());
        }
        icons::paint(
            ui.painter(),
            icon,
            Rect::from_center_size(rect.center(), Vec2::splat(across)),
            ink,
        );
    }
    response.on_hover_text(does)
}

/// The field a layer's name is typed in, in its row. Once it's left:
/// what was typed, or nothing where Escape gave it up.
fn name_field(ui: &mut Ui, field: Rect, id: egui::Id, renaming: &mut Option<Renaming>) -> Option<Option<String>> {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let renaming = renaming.as_mut()?;
    let corners = CornerRadius::same(5);
    ui.painter().rect_filled(field, corners, colors.field);
    (ui.painter()).rect_stroke(field, corners, Stroke::new(1.0, colors.accent), StrokeKind::Inside);
    // (What's typed keeps clear of the field's edge.)
    let typed = field.shrink2(vec2(6.0, 0.0));
    let within = egui::UiBuilder::new()
        .max_rect(typed)
        .layout(Layout::left_to_right(Align::Center));
    let mut inside = ui.new_child(within);
    inside.spacing_mut().interact_size.y = typed.height();
    let output = egui::TextEdit::singleline(&mut renaming.typed)
        .id(id)
        .font(theme::font(13.0, MEDIUM))
        .text_color(colors.text)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .desired_width(typed.width())
        .min_size(typed.size())
        .align(Align2::LEFT_CENTER)
        .show(&mut inside);
    let response = output.response.response.clone();
    response.widget_info(|| WidgetInfo::text_edit(true, "", &renaming.typed, said.name));
    if renaming.fresh {
        // The keys are its own, and what's typed takes the place of
        // the name there is.
        response.request_focus();
        let mut state = output.state;
        let all = egui::text_selection::CCursorRange::select_all_str(&renaming.typed);
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), id);
        renaming.fresh = false;
        ui.ctx().request_repaint();
        return None;
    }
    if response.lost_focus() {
        let left = ui.input(|input| input.key_pressed(Key::Escape));
        return Some((!left).then(|| renaming.typed.clone()));
    }
    None
}
