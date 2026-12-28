//! The panels of the work area, and what every one of them does: the
//! layers, the sequence the design is sewn in, how what's picked is
//! sewn, the lettering, where what's picked is and how large, the
//! objects made from the ones picked, and what the design is sewn on
//! and how.
//!
//! A panel has a head, with an arrow that folds it, its icon, its title
//! and its buttons, and under it what it shows, down to its foot. Each is where it was last
//! put, on its own:
//!
//! - **Docked** down the work area's right, or its left, from under
//!   the bar to the foot: the pin in its head is filled. Those docked at
//!   the same side stand one over the other, sharing the side's height.
//! - **Floating** over the window, once its pin is pressed, Float
//!   is chosen in its menu, or its head is dragged from where it's
//!   docked: it's dragged about by its head, whole inside the window,
//!   and made taller or shorter by its foot's lower edge. Pressed, it
//!   comes over the others that float. Where it is and how tall are
//!   the settings', which have them the next time the app is opened.
//! - **Folded** to its head alone, by the arrow at the head's left
//!   (which points down while the panel is open, and to the right
//!   while it's folded), by its head clicked twice, or by Collapse in
//!   its menu; and opened again the same ways.
//! - **Put away**, with the others that are docked, by the bar's
//!   button: they're a bar of their icons down the same side, and an
//!   icon there brings its panel out beside it, over the work area,
//!   and puts it back. One is out at a time.
//!
//! - **Closed**, in the View menu, which lists them all with a check
//!   at those that are shown: it's nowhere, until it's chosen there
//!   again, and then it's where and as it was.
//!
//! The clean view has none of them, wherever they are.

use crate::assistant::AssistantPanel;
use crate::document::Document;
use crate::document_panel::DocumentPanel;
use crate::icons::{self, Icon};
use crate::layers::Layers;
use crate::lettering::LetteringPanel;
use crate::path::PathPanel;
use crate::pictures::Pictures;
use crate::sequence::Sequence;
use crate::settings::{Dock, Settings};
use crate::stitch::StitchPanel;
use crate::theme::{self, BOLD};
use crate::transform::TransformPanel;
use crate::widgets;
use crate::words::words;
use broidy_engine::model::ObjectId;
use eframe::egui::{
    self, Align, Key, Layout, Modifiers, PointerButton, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2,
};

/// How wide a panel is.
pub const WIDE: f32 = 300.0;
/// How tall a panel's head is, with its title, and its foot.
pub const HEAD: f32 = 40.0;
pub const FOOT: f32 = 26.0;
/// How tall a panel is while it floats, where there's the room and
/// until it's made another height, and how far from the work area's
/// edges it is until it's dragged.
const FLOAT_TALL: f32 = 440.0;
const FLOAT_ROOM: f32 = 12.0;
/// The least it's made: its head, its foot, and two rows between.
pub const LEAST: f32 = HEAD + FOOT + 96.0;
/// How much of the foot's lower edge is held to make it taller or
/// shorter: this far up into the foot, and the line under it.
const EDGE: f32 = 5.0;
/// And how far in from a floating panel's side the pointer takes the
/// side, to make the panel wider or narrower.
const SIDE: f32 = 4.0;
/// How wide the bar of icons the docked panels are put away into is,
/// and how far from it a panel is that's out beside its icon.
pub const STRIP: f32 = 44.0;
const BESIDE: f32 = 6.0;
/// How large a panel's icon is in that bar.
const ICON: f32 = 32.0;
/// How far something pressed is dragged before it's taken somewhere
/// else: a panel's head, to float; a row of a list, to another place
/// in it.
const TAKEN_PAST: f32 = 6.0;
/// How far out past the side it's docked at a panel held by its head is
/// dragged before it's let float.
const OUT_PAST: f32 = 16.0;
/// How near a list's ends a row is dragged before the list scrolls,
/// and how far it does at each drawing.
const SCROLL_WITHIN: f32 = 24.0;
const SCROLL_BY: f32 = 8.0;

/// How a panel is shown: docked down a side of the work area, floating
/// over the window, or out beside its icon in the bar the docked
/// panels are put away into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Docked,
    Floating,
    Beside,
}

/// The panels there are, in the order they stand in down a side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Layers,
    Sequence,
    Stitch,
    Lettering,
    Transform,
    Path,
    Document,
    /// An AI agent, asked from inside the app (see [`crate::assistant`]).
    Assistant,
}

impl Panel {
    pub const ALL: [Panel; 8] = [
        Panel::Layers,
        Panel::Sequence,
        Panel::Stitch,
        Panel::Lettering,
        Panel::Transform,
        Panel::Path,
        Panel::Document,
        Panel::Assistant,
    ];

    /// What the settings keep where it is under.
    pub fn name(self) -> &'static str {
        match self {
            Panel::Layers => "layers",
            Panel::Sequence => "sequence",
            Panel::Stitch => "stitch",
            Panel::Lettering => "lettering",
            Panel::Transform => "transform",
            Panel::Path => "path",
            Panel::Document => "document",
            Panel::Assistant => "assistant",
        }
    }

    /// What it's called, in its head and at its icon.
    pub fn title(self) -> &'static str {
        match self {
            Panel::Layers => words().layers,
            Panel::Sequence => words().sequence,
            Panel::Stitch => words().stitch_panel,
            Panel::Lettering => words().lettering_panel,
            Panel::Transform => words().transform_panel,
            Panel::Path => words().path_panel,
            Panel::Document => words().document_panel,
            Panel::Assistant => words().assistant.panel,
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Panel::Layers => Icon::Layers,
            Panel::Sequence => Icon::Sequence,
            Panel::Stitch => Icon::Needle,
            Panel::Lettering => Icon::Type,
            Panel::Transform => Icon::Transform,
            Panel::Path => Icon::PathPanel,
            Panel::Document => Icon::DocumentSettings,
            Panel::Assistant => Icon::Assistant,
        }
    }

    /// Whether it's made wider and narrower by its sides, while it
    /// floats: the agent's, whose chat wants the room. (The others are
    /// laid out for the width they have.)
    pub fn widens(self) -> bool {
        self == Panel::Assistant
    }

    /// What it's drawn in while it floats.
    pub fn float_id(self) -> egui::Id {
        egui::Id::unique(("panel-float", self.name()))
    }

    fn float_layer(self) -> egui::LayerId {
        egui::LayerId::new(egui::Order::Middle, self.float_id())
    }

    /// And while it's out beside its icon.
    fn beside_id(self) -> egui::Id {
        egui::Id::unique(("panel-beside", self.name()))
    }

    fn beside_layer(self) -> egui::LayerId {
        egui::LayerId::new(egui::Order::Middle, self.beside_id())
    }
}

/// A panel out beside its icon: where the icon is, in the bar the
/// docked panels are put away into, which bar that is, and whether
/// it's down the window's left.
#[derive(Clone, Copy)]
struct Flyout {
    panel: Panel,
    icon: Rect,
    strip: Rect,
    left: bool,
}

/// The panels, and what they keep from one drawing to the next.
#[derive(Default)]
pub struct Panels {
    pub layers: Layers,
    pub sequence: Sequence,
    pub stitch: StitchPanel,
    pub lettering: LetteringPanel,
    pub transform: TransformPanel,
    pub path: PathPanel,
    pub document: DocumentPanel,
    pub assistant: AssistantPanel,
    /// What each object sews, for their rows.
    pictures: Pictures,
    /// A panel's head is held, to drag it about while it floats (taken
    /// docked, it's let float): how far from the head's corner it was
    /// taken. It follows the pointer until the button's let go.
    held: Option<(Panel, Vec2)>,
    /// A docked panel's head is held, to put the panel over or under
    /// the others docked at its side, or (dragged out past the side)
    /// to let it float: how far from the head's corner it was taken.
    moving: Option<(Panel, Vec2)>,
    /// A panel's icon is held, in the bar the docked panels are put
    /// away into, to put it over or under the others there.
    arranging: Option<Panel>,
    /// A panel's foot's lower edge is held, to make it taller or
    /// shorter: how far under the edge it was taken.
    sizing: Option<(Panel, f32)>,
    /// A side of a floating panel is held, to make the panel wider or
    /// narrower: whether it's the left one, and how far from the side
    /// it was taken.
    widening: Option<(Panel, bool, f32)>,
    /// One was let go, where it was dragged to or as tall as it was
    /// made: that's to be written down.
    let_go: bool,
    /// The panel that's out beside its icon, in the bar the docked
    /// panels are put away into.
    pub out: Option<Panel>,
    /// It's folded to its head alone, there beside its icon: which is
    /// its own to be, whatever the panel is where it's docked, and it
    /// comes out open each time.
    out_folded: bool,
    /// Where it's to be drawn, once those that float are.
    flyout: Option<Flyout>,
    /// Where each was as this drawing began, those that are shown at
    /// all: one moved in the middle of it is shown where it's moved to
    /// from the next.
    at: [Option<Dock>; Panel::ALL.len()],
}

impl Panels {
    /// An issue chosen in the list was about this layer: the layers
    /// are opened, out beside their icon where they're put away, and
    /// the layer's row is brought into sight.
    pub fn reveal(&mut self, id: ObjectId, settings: &mut Settings) {
        let name = Panel::Layers.name();
        self.layers.reveal(id);
        settings.closes_panel(name, false);
        settings.collapses(name, false);
        if settings.panels_hidden && settings.at(name) != Dock::Float {
            (self.out, self.out_folded) = (Some(Panel::Layers), false);
        }
    }

    /// The panels down the sides of the work area they're docked at,
    /// from under the bar to the foot; or, put away, the bars of their
    /// icons. None in a clean view.
    pub fn docked(&mut self, ui: &mut Ui, document: &mut Document, settings: &mut Settings, clean: bool) {
        self.pictures.refresh(document);
        self.at = Panel::ALL.map(|panel| {
            let name = panel.name();
            // (The agent's has no place while the AI features are off.)
            let off = panel == Panel::Assistant && settings.ai_off;
            (!off && !settings.is_closed(name)).then(|| settings.at(name))
        });
        self.flyout = None;
        // (What the layers were in the middle of is put by with them.)
        if self.at[Panel::Layers as usize].is_none() {
            self.layers.put_by(document);
        }
        if clean {
            return;
        }
        let hidden = settings.panels_hidden;
        // (A panel is out beside its icon only while it's put away.)
        let docked = |at: Option<Dock>| matches!(at, Some(Dock::Left | Dock::Right));
        if self.out.is_some_and(|out| !hidden || !docked(self.at[out as usize])) {
            self.out = None;
        }
        // (A panel is moved among those at its side only while it's
        // docked, and there to see.)
        if self
            .moving
            .is_some_and(|(moving, _)| hidden || !docked(self.at[moving as usize]))
        {
            self.moving = None;
        }
        // (And an icon among the icons, only while they're put away.)
        if self
            .arranging
            .is_some_and(|held| !hidden || !docked(self.at[held as usize]))
        {
            self.arranging = None;
        }
        for (side, left) in [(Dock::Left, true), (Dock::Right, false)] {
            let here: Vec<Panel> = (ordered(settings).into_iter())
                .filter(|panel| self.at[*panel as usize] == Some(side))
                .collect();
            if here.is_empty() {
                continue;
            }
            if hidden {
                self.strip(ui, left, &here, settings);
            } else {
                self.column(ui, left, &here, document, settings);
            }
        }
    }

    /// The panels docked at a side, one over the other down it: those
    /// that are folded as tall as their heads, the others sharing
    /// what's left alike.
    fn column(&mut self, ui: &mut Ui, left: bool, here: &[Panel], document: &mut Document, settings: &mut Settings) {
        let colors = theme::palette(ui.ctx());
        let side = if left {
            egui::Panel::left("side-left")
        } else {
            egui::Panel::right("side")
        };
        side.exact_size(WIDE)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(colors.bar))
            .show(ui, |ui| {
                let room = ui.max_rect();
                let line = Stroke::new(1.0, colors.divider);
                let folded: Vec<bool> = (here.iter()).map(|panel| settings.is_collapsed(panel.name())).collect();
                let open = folded.iter().filter(|folded| !**folded).count();
                let heads = (here.len() - open) as f32 * HEAD;
                let share = ((room.height() - heads) / open.max(1) as f32).floor();
                let mut top = room.top();
                let mut still_open = open;
                let mut placed: Vec<Rect> = Vec::with_capacity(here.len());
                for (place, panel) in here.iter().enumerate() {
                    // (The last that's open has what the others left.)
                    let tall = match (folded[place], still_open) {
                        (true, _) => HEAD,
                        (false, 1) => room.bottom() - top - folded[place + 1..].len() as f32 * HEAD,
                        (false, _) => share,
                    };
                    still_open -= usize::from(!folded[place]);
                    let rect = Rect::from_min_size(pos2(room.left(), top), vec2(room.width(), tall));
                    let within = egui::UiBuilder::new()
                        .id_salt(panel.name())
                        .max_rect(rect)
                        .layout(Layout::top_down(Align::Min));
                    let mut inside = ui.new_child(within);
                    inside.set_clip_rect(rect.intersect(ui.clip_rect()));
                    self.show(*panel, &mut inside, document, settings, Shown::Docked);
                    // (A line over each but the first: under one that's
                    // folded, its head's own is that line.)
                    if place > 0 && !folded[place - 1] {
                        ui.painter().hline(rect.x_range(), rect.top() + 0.5, line);
                    }
                    placed.push(rect);
                    top += tall;
                }
                self.moved(ui, room, here, &placed, settings);
                self.brought(ui, left, room, here, &placed, settings);
                // (A line down the side the cloth is at.)
                let edge = if left { room.right() - 0.5 } else { room.left() + 0.5 };
                ui.painter().vline(edge, room.y_range(), line);
            });
    }

    /// A docked panel held by its head, among those docked at its side
    /// (`here`, each where it's `placed`, in the `room` the side has):
    /// a line shows between which of them it would go, over the first
    /// whose middle the pointer is above; let go there, that's where
    /// it's put, and the app remembers the order. Dragged out past the
    /// side, it's let float, and follows the pointer from there as a
    /// floating panel held by its head does.
    fn moved(&mut self, ui: &mut Ui, room: Rect, here: &[Panel], placed: &[Rect], settings: &mut Settings) {
        let Some((panel, taken)) = self.moving else {
            return;
        };
        let Some(from) = here.iter().position(|other| *other == panel) else {
            return;
        };
        let (pointer, down) = ui.input(|input| (input.pointer.latest_pos(), input.pointer.primary_down()));
        let Some(pointer) = pointer else {
            self.moving = None;
            return;
        };
        if down && !room.expand2(vec2(OUT_PAST, 0.0)).x_range().contains(pointer.x) {
            self.moving = None;
            self.held = Some((panel, taken));
            settings.docks_panel(panel.name(), Dock::Float);
            return;
        }
        // Before the first whose middle is under the pointer: which,
        // with the panel taken from where it is, is the place it comes
        // to.
        let before = (placed.iter()).filter(|placed| placed.center().y < pointer.y).count();
        let to = if before > from { before - 1 } else { before };
        if !down {
            self.moving = None;
            if to != from {
                put(settings, here, from, to);
            }
            return;
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if to != from {
            between(ui, room, placed, before);
        }
    }

    /// A floating panel held by its head, brought over a side that has
    /// panels docked at it (`here`, each where it's `placed`, in the
    /// `room` the side has): the same line shows between which of them
    /// it would go, and let go there, it's docked at that side, in that
    /// place, as one dragged down the side is put. Let go anywhere
    /// else, it's left floating there.
    fn brought(
        &mut self,
        ui: &mut Ui,
        left: bool,
        room: Rect,
        here: &[Panel],
        placed: &[Rect],
        settings: &mut Settings,
    ) {
        // (One that floated as this drawing began: not one let float
        // by being dragged out past the side just now.)
        let Some((panel, _)) = (self.held).filter(|(held, _)| self.at[*held as usize] == Some(Dock::Float)) else {
            return;
        };
        let (pointer, down) = ui.input(|input| (input.pointer.latest_pos(), input.pointer.primary_down()));
        let Some(pointer) = pointer.filter(|pointer| room.x_range().contains(pointer.x)) else {
            return;
        };
        let before = (placed.iter()).filter(|placed| placed.center().y < pointer.y).count();
        if down {
            between(ui, room, placed, before);
            return;
        }
        (self.held, self.let_go) = (None, true);
        settings.docks_panel(panel.name(), if left { Dock::Left } else { Dock::Right });
        // Among them all, it comes just before the one it was let go
        // over; or, under the last at the side, just after that one.
        let mut order: Vec<Panel> = (ordered(settings).into_iter())
            .filter(|other| *other != panel)
            .collect();
        let found = |of: Option<&Panel>| of.and_then(|of| order.iter().position(|other| other == of));
        let at = match here.get(before) {
            Some(next) => found(Some(next)),
            None => found(here.last()).map(|last| last + 1),
        };
        order.insert(at.unwrap_or(order.len()), panel);
        settings.orders_panels(order.iter().map(|panel| panel.name().to_owned()).collect());
    }

    /// The panels docked at a side, put away: a bar of their icons down
    /// it, from under the bar to the foot. An icon brings its panel
    /// out beside it, over the work area, and puts it back. Held and
    /// dragged up or down the bar, an icon is put over or under the
    /// others, as a docked panel is by its head: a line shows between
    /// which of them it would go, and let go there, that's the place
    /// its panel has down the side from then on, put away or not.
    fn strip(&mut self, ui: &mut Ui, left: bool, here: &[Panel], settings: &mut Settings) {
        let colors = theme::palette(ui.ctx());
        let side = if left {
            egui::Panel::left("side-strip-left")
        } else {
            egui::Panel::right("side-strip")
        };
        let out = self.out;
        let shown = side
            .exact_size(STRIP)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(colors.bar))
            .show(ui, |ui| {
                let room = ui.max_rect();
                let line = Stroke::new(1.0, colors.divider);
                let edge = if left { room.right() - 0.5 } else { room.left() + 0.5 };
                ui.painter().vline(edge, room.y_range(), line);
                ui.add_space(6.0);
                ui.spacing_mut().item_spacing = vec2(0.0, 4.0);
                // (Each is a button to click, and under it, where the
                // button is to be, something to drag: the click is the
                // button's, which is over it, and the drag the bar's.)
                let icons: Vec<(Response, Response)> = (here.iter())
                    .map(|panel| {
                        let chosen = out == Some(*panel);
                        let under = Rect::from_center_size(
                            pos2(room.center().x, ui.cursor().top() + ICON / 2.0),
                            Vec2::splat(ICON),
                        );
                        let grip = ui.interact(under, ui.scope_id().with(("held", panel.name())), Sense::drag());
                        let icon = ui.vertical_centered(|ui| {
                            widgets::icon_button_chosen(ui, panel.icon(), panel.title(), ICON, chosen)
                        });
                        (icon.inner, grip)
                    })
                    .collect();
                (room, icons)
            });
        let (strip, icons) = shown.inner;
        let (icons, grips): (Vec<Response>, Vec<Response>) = icons.into_iter().unzip();
        // An icon pressed and pulled further than a click's unsteady
        // hand goes is held.
        let (taken, pointer, down) = ui.input(|input| {
            let pointer = &input.pointer;
            (pointer.press_origin(), pointer.latest_pos(), pointer.primary_down())
        });
        for (panel, grip) in here.iter().zip(&grips) {
            if self.arranging.is_none()
                && grip.dragged()
                && let (Some(taken), Some(pointer)) = (taken, pointer)
                && taken.distance(pointer) > TAKEN_PAST
            {
                self.arranging = Some(*panel);
            }
        }
        let held = (self.arranging).and_then(|held| here.iter().position(|panel| *panel == held));
        if let (Some(from), Some(pointer)) = (held, pointer) {
            // Before the first whose middle is under the pointer:
            // which, with the icon taken from where it is, is the
            // place it comes to.
            let before = (icons.iter()).filter(|icon| icon.rect.center().y < pointer.y).count();
            let to = if before > from { before - 1 } else { before };
            if !down {
                self.arranging = None;
                if to != from {
                    put(settings, here, from, to);
                }
            } else {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                if to != from {
                    // (Halfway between the two icons it would go
                    // between; or as far under the last.)
                    let y = match icons.get(before) {
                        Some(next) => next.rect.top() - 2.0,
                        None => icons[icons.len() - 1].rect.bottom() + 2.0,
                    };
                    let (from, to) = (strip.left() + 5.0, strip.right() - 5.0);
                    let painter = ui.ctx().layer_painter(held_layer());
                    painter.hline(from..=to, y, Stroke::new(3.0, colors.accent));
                    painter.circle_filled(pos2(from, y), 4.0, colors.accent);
                }
            }
        } else if held.is_none() {
            // (Dragged, an icon isn't clicked: its panel stays in or
            // out as it was.)
            for (panel, icon) in here.iter().zip(&icons) {
                if icon.clicked() {
                    // (Brought out, it's open, however it was left.)
                    (self.out, self.out_folded) = ((out != Some(*panel)).then_some(*panel), false);
                }
            }
        }
        for (panel, icon) in here.iter().zip(&icons) {
            if self.out == Some(*panel) {
                self.flyout = Some(Flyout {
                    panel: *panel,
                    icon: icon.rect,
                    strip,
                    left,
                });
            }
        }
    }

    /// The panels floating over the window, and the one that's out
    /// beside its icon, over them: the bar's button doesn't put those
    /// that float away, as it does those that are docked; the clean
    /// view does. What's left of the window once the bars and the
    /// docked panels have their room is the work area, where a panel
    /// that was never dragged floats.
    pub fn floating(&mut self, ui: &mut Ui, document: &mut Document, settings: &mut Settings, clean: bool) {
        if clean {
            return;
        }
        let ctx = ui.ctx().clone();
        let within = ui.available_rect_before_wrap();
        let floats: Vec<Panel> = (Panel::ALL.into_iter())
            .filter(|panel| self.at[*panel as usize] == Some(Dock::Float))
            .collect();
        // They're over the bars under the cloth, wherever they are, and
        // the one that's pressed is over the others from then on.
        // (Of those that ask to be on top at a drawing, each stays
        // over what it was over: so as one is pressed, it alone asks.)
        let pressed = ctx.input(|input| {
            (input.pointer.any_pressed())
                .then(|| input.pointer.interact_pos())
                .flatten()
        });
        let pressed = pressed.and_then(|at| ctx.layer_id_at(at));
        let out = self.flyout.map(|flyout| flyout.panel.beside_layer());
        let pressed = pressed.filter(|layer| {
            let floating = floats.iter().any(|panel| panel.float_layer() == *layer);
            floating || out == Some(*layer)
        });
        let over = |layer: egui::LayerId| {
            if pressed.is_none_or(|pressed| pressed == layer) {
                ctx.move_to_top(layer);
            }
        };
        for panel in floats {
            over(panel.float_layer());
            self.float(&ctx, within, panel, document, settings);
        }
        if let Some(flyout) = self.flyout.take() {
            over(flyout.panel.beside_layer());
            self.beside(&ctx, flyout, document, settings);
        }
        if std::mem::take(&mut self.let_go) {
            settings.keep();
        }
    }

    /// A panel floating: where it was dragged to by its head, and as
    /// tall as it was made by its foot's lower edge, kept whole inside
    /// the window; until it's dragged, at the top right of the work
    /// area, which is `within`, each a little down and to the left of
    /// the one before.
    fn float(
        &mut self,
        ctx: &egui::Context,
        within: Rect,
        panel: Panel,
        document: &mut Document,
        settings: &mut Settings,
    ) {
        let name = panel.name();
        let (window, room) = (ctx.content_rect(), within.shrink(FLOAT_ROOM));
        let mut kept = settings.floating(name);
        // (The line round it is outside its size. Folded, it's its
        // head alone, and as tall as it was when it's opened again.)
        let collapsed = settings.is_collapsed(name);
        let most = (window.height() - 2.0).max(LEAST);
        let tall = kept.tall.unwrap_or(FLOAT_TALL.min(room.height()));
        let tall = if collapsed { HEAD } else { tall.clamp(LEAST, most) };
        // (The agent's is as wide as it was made by its sides.)
        let widest = (window.width() - 2.0).max(WIDE);
        let wide = match panel.widens() {
            true => kept.wide.unwrap_or(WIDE).clamp(WIDE, widest),
            false => WIDE,
        };
        let size = vec2(wide, tall);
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
        let held = |panels: &Panels| panels.held.filter(|(of, _)| *of == panel).map(|(_, held)| held);
        if let Some(to) = held(self).and_then(led) {
            kept.at = Some(to);
        }
        let step = (panel as usize) as f32;
        let mut first = pos2(room.right() - whole.x - step * 24.0, room.top() + step * HEAD);
        if panel == Panel::Assistant {
            // (The agent's is beside its button, at the foot of the tools.)
            first = pos2(room.left(), room.bottom() - whole.y);
        }
        let at = in_window(kept.at.map_or(first, |[x, y]| pos2(x, y)));
        let id = panel.float_id();
        egui::Area::new(id)
            .order(egui::Order::Middle)
            .fixed_pos(at)
            .constrain(false)
            .show(ctx, |ui| {
                let rect = self.framed(ui, size, panel, Shown::Floating, document, settings);
                // Its foot's lower edge makes it taller or shorter, no
                // further than the window's lower edge. (Not while
                // it's folded: it has no foot.)
                if !collapsed && let Some(tall) = self.edge(ui, id, panel, rect, window.bottom() - 1.0) {
                    kept.tall = Some(tall);
                }
                // And the agent's sides make it wider or narrower, no
                // further than the window's.
                if panel.widens()
                    && let Some((left, wide)) = self.sides(ui, id, panel, rect, window.shrink(1.0))
                {
                    (kept.at, kept.wide) = (Some([left - 1.0, at.y]), Some(wide));
                }
            });
        // (Its head may have been taken just now.)
        if let Some(held) = held(self) {
            if let Some(to) = led(held) {
                kept.at = Some(to);
            }
            if ctx.input(|input| input.pointer.primary_down()) {
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            } else {
                (self.held, self.let_go) = (None, true);
            }
        }
        settings.floats(name, kept);
    }

    /// A panel out beside its icon in the bar the docked panels are
    /// put away into: at the side of the bar that's the cloth's, its
    /// top at the icon's, whole between the bar's ends. It's as tall
    /// as it's made by its foot's lower edge, there or floating: the
    /// settings have that.
    fn beside(&mut self, ctx: &egui::Context, flyout: Flyout, document: &mut Document, settings: &mut Settings) {
        let Flyout {
            panel,
            icon,
            strip,
            left,
        } = flyout;
        let name = panel.name();
        let mut kept = settings.floating(name);
        // (Folded, it's its head alone, and as tall as it was when
        // it's opened again.)
        let collapsed = self.out_folded;
        let most = (strip.height() - 2.0 * BESIDE - 2.0).max(LEAST);
        let tall = kept.tall.unwrap_or(FLOAT_TALL).clamp(LEAST, most);
        let size = vec2(WIDE, if collapsed { HEAD } else { tall });
        let x = if left {
            strip.right() + BESIDE
        } else {
            strip.left() - BESIDE - size.x - 2.0
        };
        let lowest = (strip.bottom() - BESIDE - size.y - 2.0).max(strip.top() + BESIDE);
        let y = icon.top().clamp(strip.top() + BESIDE, lowest);
        let id = panel.beside_id();
        egui::Area::new(id)
            .order(egui::Order::Middle)
            .fixed_pos(pos2(x, y))
            .constrain(false)
            .show(ctx, |ui| {
                let rect = self.framed(ui, size, panel, Shown::Beside, document, settings);
                // Its foot's lower edge makes it taller or shorter, no
                // further than the bar's lower end. (Not while it's
                // folded: it has no foot.)
                if !collapsed && let Some(tall) = self.edge(ui, id, panel, rect, strip.bottom() - BESIDE - 1.0) {
                    kept.tall = Some(tall);
                }
            });
        settings.floats(name, kept);
    }

    /// The lower edge of a panel's foot, where the panel is in a frame
    /// of its own at `rect`: held, it makes the panel taller or
    /// shorter, its head staying where it is, and the pointer says so
    /// over it. No shorter than two rows, nor lower than `lowest`.
    /// Gives how tall the panel is made, while the edge is held.
    fn edge(&mut self, ui: &mut Ui, id: egui::Id, panel: Panel, rect: Rect, lowest: f32) -> Option<f32> {
        let edge = Rect::from_min_max(
            pos2(rect.left(), rect.bottom() - EDGE),
            pos2(rect.right(), rect.bottom() + 1.0),
        );
        let held = ui
            .interact(edge, id.with("tall"), Sense::drag())
            .on_hover_and_drag_cursor(egui::CursorIcon::ResizeVertical);
        let pointer = held.interact_pointer_pos();
        if held.drag_started() {
            self.sizing = pointer.map(|pointer| (panel, pointer.y - rect.bottom()));
        }
        let under = self.sizing.filter(|(of, _)| *of == panel).map(|(_, under)| under);
        let tall = under.zip(pointer).map(|(under, pointer)| {
            let most = (lowest - rect.top()).max(LEAST);
            (pointer.y - under - rect.top()).clamp(LEAST, most)
        });
        if held.drag_stopped() {
            (self.sizing, self.let_go) = (None, true);
        }
        tall
    }

    /// The sides of a panel floating at `rect`: held, one makes the
    /// panel wider or narrower, the other side staying where it is,
    /// and the pointer says so over it. No narrower than a panel is
    /// docked, nor past `within`. Gives where the panel's left is and
    /// how wide it's made, while a side is held.
    fn sides(&mut self, ui: &mut Ui, id: egui::Id, panel: Panel, rect: Rect, within: Rect) -> Option<(f32, f32)> {
        let mut made = None;
        for left in [true, false] {
            // (The foot's lower edge is the height's.)
            let (from, to) = match left {
                true => (rect.left() - 1.0, rect.left() + SIDE),
                false => (rect.right() - SIDE, rect.right() + 1.0),
            };
            let side = Rect::from_min_max(pos2(from, rect.top()), pos2(to, (rect.bottom() - EDGE).max(rect.top())));
            let held = ui
                .interact(side, id.with(("wide", left)), Sense::drag())
                .on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal);
            let pointer = held.interact_pointer_pos();
            let edge = if left { rect.left() } else { rect.right() };
            if held.drag_started() {
                self.widening = pointer.map(|pointer| (panel, left, pointer.x - edge));
            }
            let taken = (self.widening)
                .filter(|(of, side, _)| *of == panel && *side == left)
                .map(|(_, _, taken)| taken);
            if let Some((taken, pointer)) = taken.zip(pointer) {
                let to = pointer.x - taken;
                made = Some(match left {
                    true => {
                        let to = to.clamp(within.left(), (rect.right() - WIDE).max(within.left()));
                        (to, rect.right() - to)
                    }
                    false => {
                        let to = to.clamp(rect.left() + WIDE, within.right().max(rect.left() + WIDE));
                        (rect.left(), to - rect.left())
                    }
                });
            }
            if held.drag_stopped() {
                (self.widening, self.let_go) = (None, true);
            }
        }
        made
    }

    /// A panel in a frame of its own, over what's under it: solid,
    /// with the tile's corners, a line round it and the panel's
    /// shadow. Gives the room it has inside the line.
    fn framed(
        &mut self,
        ui: &mut Ui,
        size: Vec2,
        panel: Panel,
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
                self.show(panel, &mut inside, document, settings, how);
                rect
            });
        framed.inner
    }

    /// A panel, in the room it's given: its head, with its arrow, its
    /// icon, its title and its buttons, and under it what it shows, down to its
    /// foot. While it floats, its head is what it's dragged about by;
    /// docked, its head dragged lets it float. Folded, it's its head
    /// alone.
    fn show(&mut self, panel: Panel, ui: &mut Ui, document: &mut Document, settings: &mut Settings, how: Shown) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let name = panel.name();
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let whole = ui.max_rect();
        crate::teacher::mark_ui(ui, crate::teacher::Region::Panel(panel), whole);
        let line = Stroke::new(1.0, colors.divider);

        let (floats, docked) = (how == Shown::Floating, how == Shown::Docked);
        // (Out beside its icon, whether it's folded is its own there.)
        let beside = how == Shown::Beside;
        let collapsed = if beside {
            self.out_folded
        } else {
            settings.is_collapsed(name)
        };
        let mut fold = false;
        let grip = if floats || docked {
            Sense::click_and_drag()
        } else {
            Sense::click()
        };
        let (head, grip) = ui.allocate_exact_size(vec2(ui.available_width(), HEAD), grip);
        let taken = ui.input(|input| input.pointer.press_origin());
        // Clicked twice, the head folds the panel to itself alone, or
        // opens it again.
        fold |= grip.double_clicked();
        let held = self.held.is_some_and(|(of, _)| of == panel);
        if floats {
            // It follows the pointer from where the head was taken
            // (see [`Panels::float`]).
            if grip.drag_started() {
                self.held = taken.map(|taken| (panel, taken - head.min));
            }
            if !held && grip.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
        } else if docked {
            // Docked, its head dragged takes the panel, to be put over
            // or under the others at its side, or out past the side to
            // float (see [`Panels::moved`]). (Dragged: taken somewhere
            // else, not held where it is.)
            let pointer = grip.interact_pointer_pos().filter(|_| grip.dragged());
            if let (Some(taken), Some(pointer)) = (taken, pointer)
                && self.moving.is_none()
                && taken.distance(pointer) > TAKEN_PAST
            {
                self.moving = Some((panel, taken - head.min));
            }
            if self.moving.is_some_and(|(of, _)| of == panel) {
                ui.painter().rect_filled(head, 0.0, colors.accent_wash_soft());
            }
        } else if held {
            self.held = None;
        }
        let titled = egui::UiBuilder::new()
            .max_rect(Rect::from_min_max(pos2(head.left() + 8.0, head.top()), head.max))
            .layout(Layout::left_to_right(Align::Center));
        ui.scope_builder(titled, |ui| {
            // An arrow that folds the panel to its head, or opens it
            // again: down while it's open, to the right while it's
            // folded. Then its icon, and its name 8 after it.
            let (arrow, does) = if collapsed {
                (Icon::Shut, said.expand)
            } else {
                (Icon::Opened, said.collapse)
            };
            let named = format!("{does} {}", panel.title());
            fold |= widgets::icon_button(ui, arrow, &named, 22.0).clicked();
            // (The agent's has, in their place, the agent it talks to,
            // to choose another.)
            if panel == Panel::Assistant {
                self.assistant.title(ui, settings);
                return;
            }
            ui.add_space(4.0);
            let (sign, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
            icons::paint(ui.painter(), panel.icon(), sign, colors.text);
            ui.add_space(8.0);
            // (Not to be picked out as text: a drag on it is the head's.)
            let title = egui::RichText::new(panel.title())
                .font(theme::font(16.0, BOLD))
                .color(colors.text);
            ui.add(egui::Label::new(title).selectable(false));
        });
        // (Folded in a frame of its own, the head has the frame's line
        // under it.)
        if !collapsed || docked {
            ui.painter().hline(head.x_range(), head.bottom() - 0.5, line);
        }
        // At the head's right, its buttons, from the right: first the
        // pin, filled while the panel is docked, and only its outline
        // while it floats. Pressed while it's filled, it lets the panel
        // float; pressed while it isn't, it docks it at the side it
        // was last docked at.
        let buttons = egui::UiBuilder::new()
            .max_rect(head.shrink2(vec2(8.0, 0.0)))
            .layout(Layout::right_to_left(Align::Center));
        let mut inside = ui.new_child(buttons);
        inside.spacing_mut().item_spacing = vec2(2.0, 0.0);
        let pinned = !floats;
        let pin = widgets::icon_button_switched(&mut inside, Icon::PinFilled, Icon::Pin, said.pin, 28.0, pinned);
        if pin.clicked() {
            settings.pins_panel(name, !pinned);
        }
        // Before it, the panel's menu: where it is, docked at the
        // window's left or its right, or floating, of which it offers
        // the two it isn't at; and Collapse, or Expand.
        let menu = widgets::icon_button(&mut inside, Icon::Menu, said.panel_options, 28.0);
        egui::Popup::menu(&menu)
            .align(egui::RectAlign::BOTTOM_END)
            .gap(4.0)
            .show(|ui| {
                if panel == Panel::Assistant {
                    self.assistant.menu(ui);
                }
                let places = [
                    (said.dock_left, Dock::Left),
                    (said.dock_right, Dock::Right),
                    (said.float, Dock::Float),
                ];
                for (place, at) in places {
                    if at != settings.at(name) && ui.button(place).clicked() {
                        settings.docks_panel(name, at);
                    }
                }
                // Under a line, what the head clicked twice does too:
                // the panel folded to its head, or opened again.
                ui.separator();
                let named = if collapsed { said.expand } else { said.collapse };
                fold |= ui.button(named).clicked();
            });
        if fold && beside {
            self.out_folded = !collapsed;
        } else if fold {
            settings.collapses(name, !collapsed);
        }
        // And before that, the buttons that are the panel's own.
        match panel {
            Panel::Layers => self.layers.head(&mut inside, settings),
            Panel::Assistant => self.assistant.head(&mut inside, settings),
            Panel::Sequence => self.sequence.head(&mut inside, settings),
            Panel::Stitch | Panel::Lettering | Panel::Transform | Panel::Path | Panel::Document => {}
        }
        if collapsed {
            if panel == Panel::Layers {
                self.layers.put_by(document);
            }
            return;
        }

        // Under the head, what the panel shows.
        let room = Rect::from_min_max(head.left_bottom(), whole.max);
        let under = egui::UiBuilder::new()
            .max_rect(room)
            .layout(Layout::top_down(Align::Min));
        let mut body = ui.new_child(under);
        body.set_clip_rect(room.intersect(ui.clip_rect()));
        crate::teacher::mark_ui(&body, crate::teacher::Region::PanelBody(panel), body.clip_rect());
        body.spacing_mut().item_spacing = Vec2::ZERO;
        match panel {
            Panel::Layers => (self.layers).show(&mut body, document, settings, &self.pictures),
            Panel::Sequence => (self.sequence).show(&mut body, document, &self.pictures),
            Panel::Stitch => (self.stitch).show(&mut body, document, settings),
            Panel::Lettering => (self.lettering).show(&mut body, document, settings),
            Panel::Transform => (self.transform).show(&mut body, document, settings),
            Panel::Path => (self.path).show(&mut body, document),
            Panel::Document => (self.document).show(&mut body, document, settings),
            Panel::Assistant => (self.assistant).show(&mut body, settings),
        }
    }

    /// Shows a panel that was closed, to be seen: out beside its icon,
    /// where the docked panels are put away and it's one of them.
    pub fn bring(&mut self, panel: Panel, settings: &mut Settings) {
        let name = panel.name();
        settings.closes_panel(name, false);
        settings.collapses(name, false);
        if settings.panels_hidden && settings.at(name) != Dock::Float {
            (self.out, self.out_folded) = (Some(panel), false);
        }
    }
}

/// Over everything: where the line is drawn that shows where a panel
/// that's held, or its icon, would go.
fn held_layer() -> egui::LayerId {
    egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("panel-held"))
}

/// The panel that's `from` the top of those docked at a side (`here`)
/// is put `to` the top of them: the side's panels in their new order,
/// in the places the side's panels had among them all. The app
/// remembers.
fn put(settings: &mut Settings, here: &[Panel], from: usize, to: usize) {
    let mut side = here.to_vec();
    let panel = side.remove(from);
    side.insert(to, panel);
    let mut side = side.into_iter();
    let order = ordered(settings).map(|other| {
        let other = if here.contains(&other) {
            side.next().unwrap_or(other)
        } else {
            other
        };
        other.name().to_owned()
    });
    settings.orders_panels(order.to_vec());
}

/// The line that shows where a panel that's held would go among those
/// docked at a side, each where it's `placed` in the `room` the side
/// has: over the one that `before` of them come before, or under the
/// last. Over everything, the panel that's held too.
fn between(ui: &Ui, room: Rect, placed: &[Rect], before: usize) {
    let colors = theme::palette(ui.ctx());
    let y = placed
        .get(before)
        .map_or(room.bottom() - 1.5, |next| next.top().max(room.top() + 1.5));
    let (left, right) = (room.left() + 8.0, room.right() - 8.0);
    let painter = ui.ctx().layer_painter(held_layer());
    painter.hline(left..=right, y, Stroke::new(3.0, colors.accent));
    painter.circle_filled(pos2(left, y), 4.0, colors.accent);
}

/// The panels in the order they come in down a side: the order they
/// were put in ([`Settings::panel_order`]), and after those any it
/// doesn't have, in their own: the Document panel first, what the
/// design is made for coming before what's in it, then the others as
/// [`Panel::ALL`] has them.
pub fn ordered(settings: &Settings) -> [Panel; Panel::ALL.len()] {
    let own = |panel: Panel| match panel {
        Panel::Document => 0,
        other => other as usize + 1,
    };
    let place = |panel: &Panel| {
        let put = settings.panel_order.iter().position(|name| name == panel.name());
        (put.is_none(), put, own(*panel))
    };
    let mut all = Panel::ALL;
    all.sort_by_key(place);
    all
}

/// A panel's foot, at the bottom of the room the panel has under its
/// head, with what's said in it. Gives the room that's left over it.
pub fn foot(ui: &mut Ui, said: String) -> Rect {
    let colors = theme::palette(ui.ctx());
    let whole = ui.max_rect();
    let foot = Rect::from_min_max(pos2(whole.left(), whole.bottom() - FOOT), whole.max);
    let line = Stroke::new(1.0, colors.divider);
    ui.painter().hline(foot.x_range(), foot.top() + 0.5, line);
    let within = egui::UiBuilder::new()
        .max_rect(foot.shrink2(vec2(14.0, 0.0)))
        .layout(Layout::left_to_right(Align::Center));
    let mut inside = ui.new_child(within);
    widgets::quiet(&mut inside, said, 11.0);
    Rect::from_min_max(whole.min, foot.right_top())
}

/// Where a panel lists what it shows: in `room`, between its head and
/// its foot, and no further.
pub fn list(ui: &mut Ui, room: Rect) -> Ui {
    let within = egui::UiBuilder::new()
        .max_rect(room)
        .layout(Layout::top_down(Align::Min));
    let mut list = ui.new_child(within);
    list.set_clip_rect(room.intersect(ui.clip_rect()));
    list.spacing_mut().item_spacing = Vec2::ZERO;
    crate::teacher::mark_ui(&list, crate::teacher::Region::List, list.clip_rect());
    list
}

/// Where a row that's moved by dragging it is in its list: what it's
/// the row of (an object, unless it's said otherwise), its top, with
/// what stands over it and goes where it goes, and the row itself.
pub struct Placed<T = ObjectId> {
    pub id: T,
    pub top: f32,
    pub row: Rect,
}

/// Whether a row that was pressed on has been dragged far enough to be
/// taken, to be put elsewhere in its list: no waiting, but further
/// than a click's unsteady hand goes.
pub fn pulled(ui: &Ui, row: &Response) -> bool {
    let from = ui.input(|input| input.pointer.press_origin());
    let pointer = (row.interact_pointer_pos()).filter(|_| row.dragged_by(PointerButton::Primary));
    from.zip(pointer)
        .is_some_and(|(from, pointer)| from.distance(pointer) > TAKEN_PAST)
}

/// A row of a list that was held, to be put elsewhere in it, was given
/// up by Undo's keys with the button still down (since 0.4.1): no row is
/// taken until the button's let go.
#[derive(Default)]
pub struct GivenUp(bool);

impl GivenUp {
    /// Hears Undo's keys while a row is `held`: they give it up, as
    /// they do what the pointer holds on the cloth, and are heard here
    /// before the cloth hears them and goes back over a change. Redo's
    /// are taken too and do nothing: nothing's made again while
    /// something's held. (A field that's being typed in has the keys.)
    /// Whether the row was given up just now: it's the list's to let go.
    pub fn heard(&mut self, ui: &Ui, held: bool) -> bool {
        self.0 &= ui.input(|input| input.pointer.primary_down());
        if !held || ui.ctx().memory(|memory| memory.focused().is_some()) {
            return false;
        }
        let (redo, undo) = ui.input_mut(|input| {
            (
                input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z),
                input.consume_key(Modifiers::COMMAND, Key::Z),
            )
        });
        self.0 |= undo && !redo;
        undo && !redo
    }

    /// Whether a row was given up, and the button's still down.
    pub fn still(&self) -> bool {
        self.0
    }
}

/// A row of a list that's `held`, to be put where it's let go: a line
/// shows where that would be, between the rows the pointer is between;
/// near the list's ends, the list scrolls; and the pointer is a closed
/// hand. Let go at another place than its own, gives the row and that
/// place, counted from none down the list.
pub fn held_row<T: Copy + PartialEq>(ui: &mut Ui, held: &mut Option<T>, placed: &[Placed<T>]) -> Option<(T, usize)> {
    held_row_where(ui, held, placed, |_| false)
}

/// As [`held_row`], for a list where a row let go at its own place may
/// still be somewhere else for it (a layer's, among a group's rows):
/// `also` says whether it is, of where the pointer is, and then the
/// line shows there too, and the row and its place are given.
pub fn held_row_where<T: Copy + PartialEq>(
    ui: &mut Ui,
    held: &mut Option<T>,
    placed: &[Placed<T>],
    also: impl FnOnce(Pos2) -> bool,
) -> Option<(T, usize)> {
    let id = (*held)?;
    let colors = theme::palette(ui.ctx());
    let (pointer, down) = ui.input(|input| (input.pointer.latest_pos(), input.pointer.primary_down()));
    let from = placed.iter().position(|placed| placed.id == id);
    let (Some(pointer), Some(from)) = (pointer, from) else {
        *held = None;
        return None;
    };
    // Before the first row whose middle is under the pointer: which,
    // with the row taken from where it is, is the place it comes to.
    let before = (placed.iter())
        .filter(|placed| placed.row.center().y < pointer.y)
        .count();
    let to = if before > from { before - 1 } else { before };
    let elsewhere = to != from || also(pointer);
    if !down {
        *held = None;
        return elsewhere.then_some((id, to));
    }
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    if elsewhere {
        let y = placed
            .get(before)
            .map_or(placed[placed.len() - 1].row.bottom(), |next| next.top);
        let (left, right) = (placed[from].row.left() + 8.0, placed[from].row.right() - 8.0);
        let painter = ui.painter();
        painter.hline(left..=right, y, Stroke::new(2.0, colors.accent));
        painter.circle_filled(pos2(left, y), 3.0, colors.accent);
    }
    let shown = ui.clip_rect();
    if pointer.y < shown.top() + SCROLL_WITHIN {
        ui.scroll_with_delta(vec2(0.0, SCROLL_BY));
    } else if pointer.y > shown.bottom() - SCROLL_WITHIN {
        ui.scroll_with_delta(vec2(0.0, -SCROLL_BY));
    }
    ui.ctx().request_repaint();
    None
}
