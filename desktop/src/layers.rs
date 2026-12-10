//! The layers: what's in the design, in the order it's sewn, in a panel
//! of the work area (see [`crate::panels`] for what a panel does). A
//! click on one picks it out on the cloth, alone; with Ctrl (or ⌘)
//! held, with the others picked, or lets it go; with Shift held, with
//! all from the one last clicked to it. Its check picks it with the
//! others checked, or lets it go; its eye takes it off the cloth, and
//! its lock keeps the arrow from moving it. Clicked twice, or with F2,
//! or from its menu, it's given another name; its menu copies it too,
//! or deletes it unless it's locked.
//!
//! A layer that something's likely to go wrong with when the design is
//! sewn has the sign of it after its stitches (see [`crate::issues`]).
//!
//! The panel's head has a button of the layers' own, between its pin
//! and its menu: it lists the layers in the order they're sewn (off,
//! as it is at first, the last sewn is first, as they lie on the
//! cloth). Its foot says how many layers there are.

use crate::document::Document;
use crate::icons::{self, Icon};
use crate::issues::{self, Issue};
use crate::panels;
use crate::pictures::{self, Pictures};
use crate::settings::Settings;
use crate::theme::{self, MEDIUM, SEMIBOLD, faded};
use crate::widgets;
use crate::words::words;
use broidy_engine::model::{Object, ObjectId};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Key, Layout, Modifiers, Rect, Response, Role, Sense, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use std::collections::HashMap;

/// How tall a layer's row is.
const ROW: f32 = 48.0;
/// How wide each of a row's three buttons is.
const SWITCH: f32 = 28.0;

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

/// The layers, and what their list keeps from one drawing to the next.
#[derive(Default)]
pub struct Layers {
    renaming: Option<Renaming>,
    /// The layer last clicked, or checked: where a click with Shift
    /// held picks from.
    from: Option<ObjectId>,
    /// The layer an issue was about, to bring into sight.
    reveal: Option<ObjectId>,
}

impl Layers {
    /// An issue chosen in the list was about this layer: its row is
    /// brought into sight, and it's where a click with Shift held
    /// picks from.
    pub fn reveal(&mut self, id: ObjectId) {
        (self.reveal, self.from) = (Some(id), Some(id));
    }

    /// The panel is folded to its head: a name being typed is given up.
    pub fn put_by(&mut self) {
        self.renaming = None;
    }

    /// The layers' own button in the panel's head: the order they're
    /// listed in, as they're sewn, the first at the top; or, off, the
    /// last at the top, as they lie on the cloth.
    pub fn head(&mut self, ui: &mut Ui, settings: &mut Settings) {
        let ordered = settings.layers_in_sewing_order;
        let order = widgets::icon_button_chosen(ui, Icon::SewingOrder, words().list_in_sewing_order, 28.0, ordered);
        if order.clicked() {
            settings.lists_layers(!ordered);
        }
    }

    /// What the panel shows under its head: the layers, scrolled once
    /// they don't fit; and its foot, with how many they are.
    pub fn show(&mut self, ui: &mut Ui, document: &mut Document, settings: &mut Settings, pictures: &Pictures) {
        let said = words();
        let ordered = settings.layers_in_sewing_order;
        let room = panels::foot(ui, said.layer_count(document.design.objects.len()));
        let mut list = panels::list(ui, room);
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
                let asked = self.row(ui, document, pictures, object, place, &mut renaming);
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
        pictures: &Pictures,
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
        let share = if object.hidden { pictures::OFF } else { 1.0 };
        let middle = rect.center().y;

        // Its thread, where it comes in the sewing, and a picture of it.
        let words_from = pictures.lead(ui, rect, object, index + 1);

        // Its name, and under it how many stitches it is; or the field
        // its name is typed in.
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
                said.stitches(pictures.stitches(id)),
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
