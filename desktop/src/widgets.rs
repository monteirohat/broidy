//! The buttons and small parts the bars are made of.

use crate::icons::{self, Icon, Picture};
use crate::theme::{self, MEDIUM, SEMIBOLD, faded};
use crate::words::words;
use broidy_engine::model::Color;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Id, Key, Layout, Modifiers, Rect, Response, Role, Sense, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo, emath::GuiRounding as _, pos2, vec2,
};
use std::ops::RangeInclusive;

/// Says what a button is to a screen reader, and to a test.
fn named(response: &Response, enabled: bool, name: &str) {
    let name = name.to_string();
    response.widget_info(move || WidgetInfo::labeled(Role::Button, enabled, &name));
}

/// What's behind a button, by what the pointer is doing to it.
fn ground(ui: &Ui, response: &Response, chosen: bool) -> Color32 {
    let colors = theme::palette(ui.ctx());
    if chosen {
        colors.accent_wash()
    } else if response.is_pointer_button_down_on() {
        colors.pressed_fill()
    } else if response.hovered() || response.has_focus() {
        colors.quiet_fill()
    } else {
        Color32::TRANSPARENT
    }
}

/// Whether a button has the keys: one Tab put them on, which Enter
/// presses as a click would (and Space). A slider or a field with the
/// keys isn't one (Enter is nothing to it), nor is a button under a
/// question that's over it.
pub fn a_button_has_the_keys(ctx: &egui::Context) -> bool {
    let Some(response) = (ctx.memory(|memory| memory.focused())).and_then(|id| ctx.read_response(id)) else {
        return false;
    };
    response.enabled()
        && response.sense.senses_click()
        && !response.sense.senses_drag()
        && ctx.memory(|memory| memory.allows_interaction(response.layer_id))
}

/// Whether Enter is pressed for what a question, or a window with a
/// button that goes ahead, does by itself. It's taken either way, so
/// nothing under has it too; and it isn't the question's own while a
/// button has the keys ([`a_button_has_the_keys`]): Enter presses that
/// button, Cancel as well as any other, and does nothing more. To be
/// asked after the buttons are shown.
pub fn enter_goes_ahead(ctx: &egui::Context) -> bool {
    let pressed = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
    pressed && !a_button_has_the_keys(ctx)
}

/// The ring that says where the keyboard is.
fn focus_ring(ui: &Ui, response: &Response, rect: Rect, corners: CornerRadius) {
    if response.has_focus() {
        let colors = theme::palette(ui.ctx());
        ui.painter()
            .rect_stroke(rect, corners, Stroke::new(2.0, colors.accent), StrokeKind::Outside);
    }
}

/// A bar's button: its icon with its name under it. `chosen` is for the
/// one whose screen is showing.
pub fn bar_button(ui: &mut Ui, icon: Icon, name: &str, hint: &str, chosen: bool) -> Response {
    bar_button_when(ui, icon, name, hint, chosen, true)
}

/// A bar's button that can't always be pressed: where it can't, it's
/// shown at 35% and does nothing.
pub fn bar_button_when(ui: &mut Ui, icon: Icon, name: &str, hint: &str, chosen: bool, enabled: bool) -> Response {
    let response = bar_button_drawn(ui, icon.into(), name, chosen, enabled, f32::INFINITY);
    named(&response, enabled, name);
    response.on_hover_text(hint)
}

/// A bar's button with a short name under its icon, called `called`
/// in full: what it's told by, and what it says when it's hovered.
pub fn bar_button_called(ui: &mut Ui, icon: Icon, name: &str, called: &str) -> Response {
    let response = bar_button_drawn(ui, icon.into(), name, false, true, f32::INFINITY);
    named(&response, true, called);
    response.on_hover_text(called)
}

/// The most room the name under a bar's button has, where the button
/// isn't one of the app's own: a longer one is cut short.
const LONGEST_NAME: f32 = 86.0;

/// A bar's button that isn't one of the app's own, drawn with a
/// picture from elsewhere: an extension's. Its name is cut short where
/// it's long, and said whole to whoever reads the window aloud.
pub fn bar_button_pictured(ui: &mut Ui, picture: Picture<'_>, name: &str, hint: &str, enabled: bool) -> Response {
    let response = bar_button_drawn(ui, picture, name, false, enabled, LONGEST_NAME);
    named(&response, enabled, name);
    response.on_hover_text(hint)
}

/// How wide a bar's button that isn't one of the app's own is, by its
/// name: to tell whether there's room for it.
pub fn bar_button_wide(ui: &Ui, name: &str) -> f32 {
    let caption = fitted(ui, name, theme::font(10.0, MEDIUM), Color32::WHITE, LONGEST_NAME);
    (caption.size().x + 14.0).max(52.0)
}

/// A bar's button that's one of a few to choose between, `chosen` where
/// it's the one: called `called` in full, with a shorter name under its
/// icon.
pub fn bar_choice(ui: &mut Ui, icon: Icon, name: &str, called: &str, chosen: bool, enabled: bool) -> Response {
    let response = bar_button_drawn(ui, icon.into(), name, chosen, enabled, f32::INFINITY);
    let label = called.to_string();
    response.widget_info(move || WidgetInfo::selected(Role::Button, enabled, chosen, &label));
    response.on_hover_text(called)
}

fn bar_button_drawn(
    ui: &mut Ui,
    picture: Picture<'_>,
    name: &str,
    chosen: bool,
    enabled: bool,
    longest: f32,
) -> Response {
    let colors = theme::palette(ui.ctx());
    let caption = theme::font(10.0, MEDIUM);
    let ink = if chosen { colors.accent } else { colors.icon() };
    let ink = if enabled { ink } else { faded(ink, 0.35) };
    let words = if longest.is_finite() {
        fitted(ui, name, caption, ink, longest)
    } else {
        ui.painter().layout_no_wrap(name.to_string(), caption, ink)
    };
    // As wide as its name needs, and never narrower than the rest.
    let size = vec2((words.size().x + 14.0).max(52.0), 44.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(8);
        if enabled {
            ui.painter().rect_filled(rect, corners, ground(ui, &response, chosen));
        }
        focus_ring(ui, &response, rect, corners);
        let room = Rect::from_center_size(rect.center_top() + vec2(0.0, 15.0), Vec2::splat(18.0));
        icons::paint_picture(ui.painter(), picture, room, ink);
        let at = rect.center_bottom() - vec2(words.size().x / 2.0, 5.0 + words.size().y);
        ui.painter().galley(at, words, ink);
    }
    response
}

/// A button that's its icon alone, with its name to hover for.
pub fn icon_button(ui: &mut Ui, icon: Icon, name: &str, side: f32) -> Response {
    icon_button_chosen(ui, icon, name, side, false)
}

/// A button that's its icon alone, in the accent on the accent wash
/// while what it brings up is `chosen`.
pub fn icon_button_chosen(ui: &mut Ui, icon: Icon, name: &str, side: f32, chosen: bool) -> Response {
    icon_button_drawn(ui, icon, name, side, chosen, true, None)
}

/// A button that's its icon alone and can't always be pressed: where it
/// can't, it's shown at 35% and does nothing.
pub fn icon_button_when(ui: &mut Ui, icon: Icon, name: &str, side: f32, enabled: bool) -> Response {
    icon_button_drawn(ui, icon, name, side, false, enabled, None)
}

/// A button that's its icon alone, in the accent on the accent wash
/// while what it does is on, and can't always be pressed.
pub fn icon_button_chosen_when(
    ui: &mut Ui,
    icon: Icon,
    name: &str,
    side: f32,
    chosen: bool,
    enabled: bool,
) -> Response {
    icon_button_drawn(ui, icon, name, side, chosen, enabled, None)
}

/// A button that's its icon alone and says whether what it does is
/// `on` by the icon it's drawn with, in the ordinary icon's color either
/// way: `icon` while it's on, `off` while it isn't.
pub fn icon_button_switched(ui: &mut Ui, icon: Icon, off: Icon, name: &str, side: f32, on: bool) -> Response {
    let response = icon_button_drawn(ui, if on { icon } else { off }, name, side, false, true, None);
    let name = name.to_string();
    response.widget_info(move || WidgetInfo::selected(Role::Button, true, on, &name));
    response
}

/// A button that's its icon alone, in a color of its own (what takes
/// something away is in red), and can't always be pressed.
pub fn icon_button_tinted(ui: &mut Ui, icon: Icon, name: &str, side: f32, ink: Color32, enabled: bool) -> Response {
    icon_button_drawn(ui, icon, name, side, false, enabled, Some(ink))
}

fn icon_button_drawn(
    ui: &mut Ui,
    icon: Icon,
    name: &str,
    side: f32,
    chosen: bool,
    enabled: bool,
    tint: Option<Color32>,
) -> Response {
    let colors = theme::palette(ui.ctx());
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), sense);
    named(&response, enabled, name);
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(6);
        if enabled {
            ui.painter().rect_filled(rect, corners, ground(ui, &response, chosen));
        }
        focus_ring(ui, &response, rect, corners);
        let picture = Rect::from_center_size(rect.center(), Vec2::splat((side * 0.58).round()));
        let ink = if chosen { colors.accent } else { colors.icon() };
        let ink = tint.unwrap_or(ink);
        let ink = if enabled { ink } else { faded(ink, 0.35) };
        icons::paint(ui.painter(), icon, picture, ink);
    }
    response.on_hover_text(name)
}

/// A row of a menu: what it does, by name; at its right end, the keys
/// that do it too; and before its name, in a menu where some rows are
/// on or off, a check while this one is on (`on`: none where it's
/// neither, in a menu that has such rows).
pub fn menu_row(ui: &mut Ui, name: &str, keys: Option<&str>, on: Option<bool>) -> Response {
    let colors = theme::palette(ui.ctx());
    let font = theme::regular(13.0);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
    match on {
        Some(on) => response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, name)),
        None => named(&response, true, name),
    }
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(5);
        ui.painter().rect_filled(rect, corners, ground(ui, &response, false));
        focus_ring(ui, &response, rect, corners);
        if on == Some(true) {
            let check = Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), Vec2::splat(13.0));
            icons::paint(ui.painter(), Icon::Check, check, colors.text);
        }
        let at = rect.left_center() + vec2(28.0, 0.0);
        words_at(ui, at, Align2::LEFT_CENTER, name, font.clone(), colors.text);
        if let Some(keys) = keys {
            let at = rect.right_center() - vec2(10.0, 0.0);
            words_at(ui, at, Align2::RIGHT_CENTER, keys, font, colors.text_secondary);
        }
    }
    response
}

/// What draws a row's picture: in the room it's given, in the ink it's
/// given.
pub type RowPicture<'a> = &'a dyn Fn(&egui::Painter, Rect, Color32);

/// A row of a menu whose rows have a picture before their names: the
/// picture, drawn by `picture` in the room it's given and in the ink
/// it's given, where the row has one; its name, in line with the names
/// of the rows that have none; and at its right end the keys that do
/// it too, or a check while it's `on`, in the accent as its picture
/// and its name are then.
pub fn menu_row_pictured(
    ui: &mut Ui,
    name: &str,
    keys: Option<&str>,
    on: Option<bool>,
    picture: Option<RowPicture<'_>>,
) -> Response {
    let colors = theme::palette(ui.ctx());
    let font = theme::regular(13.0);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
    match on {
        Some(on) => response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, name)),
        None => named(&response, true, name),
    }
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(5);
        ui.painter().rect_filled(rect, corners, ground(ui, &response, false));
        focus_ring(ui, &response, rect, corners);
        let ink = if on == Some(true) { colors.accent } else { colors.text };
        if let Some(picture) = picture {
            let room = Rect::from_center_size(pos2(rect.left() + 19.0, rect.center().y), vec2(20.0, 15.0));
            picture(ui.painter(), room, ink);
        }
        let at = rect.left_center() + vec2(38.0, 0.0);
        words_at(ui, at, Align2::LEFT_CENTER, name, font.clone(), ink);
        if let Some(keys) = keys {
            let at = rect.right_center() - vec2(10.0, 0.0);
            words_at(ui, at, Align2::RIGHT_CENTER, keys, font, colors.text_secondary);
        } else if on == Some(true) {
            let check = Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), Vec2::splat(13.0));
            icons::paint(ui.painter(), Icon::Check, check, ink);
        }
    }
    response
}

/// A capsule with an icon and a name, for something to show or not:
/// solid accent while it's `on`, quiet grey while it's off.
pub fn show_capsule(ui: &mut Ui, icon: Icon, name: &str, on: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let ink = if on { colors.on_accent } else { colors.icon() };
    let words = ui
        .painter()
        .layout_no_wrap(name.to_string(), theme::font(12.0, MEDIUM), ink);
    let size = vec2(12.0 + 14.0 + 6.0 + words.size().x + 12.0, 26.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let label = name.to_string();
    response.widget_info(move || WidgetInfo::selected(Role::Button, true, on, &label));
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(13);
        let fill = match (on, response.is_pointer_button_down_on(), response.hovered()) {
            (true, true, _) => faded(colors.accent, 0.8),
            (true, _, true) => faded(colors.accent, 0.9),
            (true, _, _) => colors.accent,
            (false, _, true) => colors.pressed_fill(),
            (false, _, _) => colors.quiet_fill(),
        };
        ui.painter().rect_filled(rect, corners, fill);
        focus_ring(ui, &response, rect.expand(1.0), CornerRadius::same(14));
        let picture = Rect::from_center_size(pos2(rect.left() + 12.0 + 7.0, rect.center().y), Vec2::splat(14.0));
        icons::paint(ui.painter(), icon, picture, ink);
        let at = pos2(picture.right() + 6.0, rect.center().y - words.size().y / 2.0);
        ui.painter().galley(at, words, ink);
    }
    response
}

/// The round grey button that closes.
pub fn close_button(ui: &mut Ui, name: &str) -> Response {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
    named(&response, true, name);
    if ui.is_rect_visible(rect) {
        let fill = if response.hovered() {
            colors.pressed_fill()
        } else {
            colors.quiet_fill()
        };
        ui.painter().circle_filled(rect.center(), 12.0, fill);
        focus_ring(ui, &response, rect, CornerRadius::same(12));
        let picture = Rect::from_center_size(rect.center(), Vec2::splat(12.0));
        icons::paint(ui.painter(), Icon::Close, picture, colors.text_secondary);
    }
    response.on_hover_text(name)
}

/// How wide a capsule's word is, in the capsule's font.
pub fn capsule_word(ui: &Ui, word: &str) -> f32 {
    let words = ui
        .painter()
        .layout_no_wrap(word.to_string(), theme::font(13.0, SEMIBOLD), Color32::WHITE);
    words.size().x
}

/// How wide a capsule with a word in it is.
pub fn capsule_wide(ui: &Ui, word: &str) -> f32 {
    (capsule_word(ui, word) + 28.0).max(72.0)
}

/// How much wider than its word a capsule with a picture before it is:
/// 14 at either end, and the picture (14) 6 before the word.
pub const PICTURED: f32 = 48.0;

/// A capsule with a word in it: solid accent for the one that goes
/// ahead, quiet grey for any other.
pub fn capsule(ui: &mut Ui, word: &str, goes_ahead: bool, enabled: bool) -> Response {
    capsule_told(ui, word, word, goes_ahead, enabled)
}

/// A [`capsule`] whose word is short for what it does: it's told (read
/// aloud, and found) by `told`, which has the word in it, and says it
/// when hovered.
pub fn capsule_told(ui: &mut Ui, word: &str, told: &str, goes_ahead: bool, enabled: bool) -> Response {
    let response = capsule_drawn(ui, word, told, goes_ahead, enabled);
    match told == word {
        true => response,
        false => response.on_hover_text(told),
    }
}

fn capsule_drawn(ui: &mut Ui, word: &str, told: &str, goes_ahead: bool, enabled: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let ink = if goes_ahead { colors.on_accent } else { colors.text };
    let words = ui
        .painter()
        .layout_no_wrap(word.to_string(), theme::font(13.0, SEMIBOLD), ink);
    let size = vec2(capsule_wide(ui, word), 28.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    named(&response, enabled, told);
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(14);
        let fill = match (goes_ahead, response.is_pointer_button_down_on(), response.hovered()) {
            (true, true, _) => faded(colors.accent, 0.8),
            (true, _, true) => faded(colors.accent, 0.9),
            (true, _, _) => colors.accent,
            (false, true, _) => colors.pressed_fill(),
            (false, _, true) => colors.pressed_fill(),
            (false, _, _) => colors.quiet_fill(),
        };
        // What can't be pressed is shown at 35%.
        let share = if enabled { 1.0 } else { 0.35 };
        ui.painter().rect_filled(rect, corners, faded(fill, share));
        focus_ring(ui, &response, rect.expand(1.0), CornerRadius::same(15));
        let at = rect.center() - words.size() / 2.0;
        ui.painter()
            .galley_with_override_text_color(at, words, faded(ink, share));
    }
    response
}

/// A quiet grey capsule with a picture before its word, the picture in
/// a color of its own (the agent's sparkles in the accent). It's
/// `name`d for a screen reader, and where its word says less than its
/// name, the name is there to hover for. What can't be pressed is shown
/// at 35%.
pub fn capsule_pictured(ui: &mut Ui, icon: Icon, ink: Color32, word: &str, name: &str, enabled: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let words = ui
        .painter()
        .layout_no_wrap(word.to_string(), theme::font(13.0, SEMIBOLD), colors.text);
    let size = vec2(words.size().x + PICTURED, 28.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    named(&response, enabled, name);
    if ui.is_rect_visible(rect) {
        let fill = match (enabled, response.is_pointer_button_down_on() || response.hovered()) {
            (true, true) => colors.pressed_fill(),
            _ => colors.quiet_fill(),
        };
        let share = if enabled { 1.0 } else { 0.35 };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(14), faded(fill, share));
        focus_ring(ui, &response, rect.expand(1.0), CornerRadius::same(15));
        let picture = Rect::from_center_size(pos2(rect.left() + 14.0 + 7.0, rect.center().y), Vec2::splat(14.0));
        icons::paint(ui.painter(), icon, picture, faded(ink, share));
        let at = pos2(picture.right() + 6.0, rect.center().y - words.size().y / 2.0);
        ui.painter()
            .galley_with_override_text_color(at, words, faded(colors.text, share));
    }
    if word == name {
        response
    } else {
        response.on_hover_text(name)
    }
}

/// A slider: a rail with a white knob on it, the rail in the accent as
/// far as the knob. Pressed or dragged, the value goes where the pointer
/// is, to the nearest `step`; with the keys on it (Tab), the arrows step
/// it. `shown` is what it's set to, in words, for a screen reader.
/// `usual` is what it comes set to, where it comes set to anything (see
/// [`slider_by`]).
#[allow(clippy::too_many_arguments)]
pub fn slider(
    ui: &mut Ui,
    name: &str,
    value: &mut f64,
    usual: Option<f64>,
    range: RangeInclusive<f64>,
    step: f64,
    wide: f32,
    shown: &str,
) -> Response {
    let (low, high) = (*range.start(), *range.end());
    let stepped = |to: f64| (((to - low) / step).round() * step + low).clamp(low, high);
    let scale = Scale {
        share: &|value| if high > low { (value - low) / (high - low) } else { 0.0 },
        value: &|share| stepped(low + (high - low) * share),
        stepped: &|value, steps| stepped(value + steps * step),
    };
    let response = slider_by(ui, name, value, usual, &scale, wide, shown);
    // (What it goes from and to, for whoever reads the window: a place
    // along it is that share of the way between the two.)
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_min_numeric_value(low);
        node.set_max_numeric_value(high);
    });
    response
}

/// Half the width of a slider's knob: its middle stops that far short
/// of each end of the slider, so that's where its rail begins and ends.
pub const SLIDER_KNOB: f32 = 8.0;

/// The mark on a slider's rail where it comes set (since 0.4.1): a tick
/// across the rail, this wide and this tall, its middle on the rail's.
pub const SLIDER_MARK: Vec2 = vec2(2.0, 10.0);

/// How near where a slider comes set its knob is caught there (since
/// 0.4.1): pressed or dragged to within this of its mark, either side,
/// it's set to what it comes set to.
pub const SLIDER_CATCH: f32 = 4.0;

/// What the sliders drawn since it was last asked had done to them, for
/// whoever keeps the changes to go back over (see [`slider_asked`]).
#[derive(Clone, Copy, Default)]
pub struct SliderAsked {
    /// One was pressed: the first of what may be two clicks, or a drag.
    pub pressed: bool,
    /// One was put back where it comes set by two clicks: whether it
    /// was there already before the first of them.
    pub put_back: Option<bool>,
}

/// A click on a slider, kept between its frames to tell a second from:
/// what the slider was set to before it was pressed, where, and when it
/// was let go of (not yet, while it's held).
#[derive(Clone, Copy, Default)]
struct SliderClick {
    before: f64,
    at: egui::Pos2,
    let_go: Option<f64>,
}

fn slider_asking() -> Id {
    Id::unique("what was asked of a slider")
}

/// What the sliders have had done to them since this was last asked:
/// asked once a frame, after everything is drawn. Two clicks on a slider
/// set it twice, where the first landed and then where it comes set,
/// which whoever keeps its changes may have as two: with this they can
/// be made one, from before the first click (see
/// `Document::slider_put_back`).
pub fn slider_asked(ctx: &egui::Context) -> SliderAsked {
    ctx.data_mut(|data| data.remove_temp(slider_asking()).unwrap_or_default())
}

/// How far apart the places the light on thread can come from are set
/// out, middle to middle.
pub const LIGHT_APART: f32 = 18.0;

/// Where the light on thread comes from, of nine: three rows of three
/// dots about `middle`, straight on in the middle of them, the one it's
/// from filled in the accent. Each is a button, named for the light and
/// where it's from. Gives the one pressed.
pub fn lights(ui: &mut Ui, middle: egui::Pos2, light: crate::settings::Light) -> Option<crate::settings::Light> {
    use crate::settings::Light;
    let colors = theme::palette(ui.ctx());
    let said = words();
    let mut pressed = None;
    for (at, each) in Light::ALL.into_iter().enumerate() {
        let (x, y) = ((at % 3) as f32 - 1.0, (at / 3) as f32 - 1.0);
        let center = middle + vec2(x, y) * LIGHT_APART;
        let cell = Rect::from_center_size(center, Vec2::splat(LIGHT_APART));
        let name = format!("{}: {}", said.thread_light, said.lights[at]);
        let chosen = each == light;
        let response = ui.interact(cell, ui.scope_id().with(("light", at)), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, &name));
        if ui.is_rect_visible(cell) {
            let painter = ui.painter();
            if response.is_pointer_button_down_on() {
                painter.circle_filled(center, 8.0, colors.pressed_fill());
            } else if response.hovered() {
                painter.circle_filled(center, 8.0, colors.quiet_fill());
            }
            if chosen {
                painter.circle_filled(center, 5.0, colors.accent);
            } else {
                painter.circle_stroke(center, 4.0, Stroke::new(1.25, colors.icon()));
            }
            if response.has_focus() {
                painter.circle_stroke(center, 8.0, Stroke::new(2.0, colors.accent));
            }
        }
        if response.on_hover_text(said.lights[at]).clicked() {
            pressed = Some(each);
        }
    }
    pressed
}

/// How a slider's rail is read, where it isn't evenly from one end to
/// the other: how far along it a value is, from 0 to 1; the value that
/// far along, to the nearest it can be set to; and a value so many
/// steps on (back, with fewer than none), no further than the ends.
pub struct Scale<'a> {
    pub share: &'a dyn Fn(f64) -> f64,
    pub value: &'a dyn Fn(f64) -> f64,
    pub stepped: &'a dyn Fn(f64, f64) -> f64,
}

/// A slider whose rail is read by `scale`: as [`slider`] is, which is
/// one read evenly.
///
/// `usual` is what it comes set to, where it comes set to anything: the
/// value a new object, a new design or the tool as first taken up has
/// (since 0.4.1). That place on its rail is marked with a tick
/// ([`SLIDER_MARK`]), under the knob when it's set there. Pressed or
/// dragged to within [`SLIDER_CATCH`] of the mark, it's set to `usual`
/// exactly, whatever its steps; with Command held (Ctrl), as wherever
/// the app lines things up, it's caught nowhere, nor is it while a
/// lesson's teacher is at the window. Two clicks on it, as near in time
/// and place as a double-click's, set it to `usual`: the first has set
/// it where it landed, as any click does, and what was asked is kept
/// for [`slider_asked`]. One with no `usual`, or whose `usual` is off
/// its rail, has no mark, is caught nowhere and takes two clicks as two.
pub fn slider_by(
    ui: &mut Ui,
    name: &str,
    value: &mut f64,
    usual: Option<f64>,
    scale: &Scale<'_>,
    wide: f32,
    shown: &str,
) -> Response {
    const KNOB: f32 = SLIDER_KNOB;
    let colors = theme::palette(ui.ctx());
    let (rect, mut response) = ui.allocate_exact_size(vec2(wide, 22.0), Sense::click_and_drag());
    // (The knob's middle stops its own half short of each end.)
    let rail = rect.shrink2(vec2(KNOB, 0.0));
    let before = *value;
    // What it comes set to and where along the rail that is: none where
    // that's off the rail.
    let marked = usual.and_then(|usual| {
        let share = (scale.share)(usual);
        (share.is_finite() && (-1e-6..=1.0 + 1e-6).contains(&share))
            .then(|| (usual, rail.left() + rail.width() * share.clamp(0.0, 1.0) as f32))
    });
    let taught = crate::teacher::acting();
    if response.is_pointer_button_down_on()
        && let Some(at) = response.interact_pointer_pos()
    {
        let free = taught || ui.input(|input| input.modifiers.command);
        match marked {
            Some((usual, mark)) if !free && (at.x - mark).abs() <= SLIDER_CATCH => *value = usual,
            _ => {
                let share = ((at.x - rail.left()) / rail.width()).clamp(0.0, 1.0);
                *value = (scale.value)(f64::from(share));
            }
        }
    }
    if let Some((usual, _)) = marked
        && !taught
    {
        // Two clicks: the second is one let go of within a double-click's
        // time of the first, and its reach.
        let id = response.id.with("clicked");
        let (within, reach) = (ui.ctx()).options(|options| {
            let options = &options.input_options;
            (options.max_double_click_delay, options.max_click_dist)
        });
        let (now, pressed, pointer) = ui.input(|input| {
            (
                input.time,
                input.pointer.primary_pressed(),
                input.pointer.interact_pos(),
            )
        });
        let second = |first: &SliderClick| {
            (first.let_go).is_some_and(|let_go| now - let_go < within)
                && pointer.is_some_and(|at| at.distance(first.at) < reach)
        };
        let last: Option<SliderClick> = ui.data(|data| data.get_temp(id));
        if pressed
            && (response.is_pointer_button_down_on() || response.clicked())
            && !last.as_ref().is_some_and(second)
            && let Some(at) = pointer
        {
            let first = SliderClick {
                before,
                at,
                let_go: None,
            };
            ui.data_mut(|data| {
                data.insert_temp(id, first);
                data.get_temp_mut_or_default::<SliderAsked>(slider_asking()).pressed = true;
            });
        }
        if response.clicked() {
            match ui.data(|data| data.get_temp::<SliderClick>(id)) {
                Some(first) if second(&first) => {
                    *value = usual;
                    let there = (first.before - usual).abs() < 1e-9;
                    ui.data_mut(|data| {
                        data.remove_temp::<SliderClick>(id);
                        data.get_temp_mut_or_default::<SliderAsked>(slider_asking()).put_back = Some(there);
                    });
                }
                Some(first) if first.let_go.is_none() => {
                    let first = SliderClick {
                        let_go: Some(now),
                        ..first
                    };
                    ui.data_mut(|data| data.insert_temp(id, first));
                }
                _ => ui.data_mut(|data| {
                    data.remove_temp::<SliderClick>(id);
                }),
            }
        } else if response.drag_stopped() {
            ui.data_mut(|data| {
                data.remove_temp::<SliderClick>(id);
            });
        }
    }
    if response.has_focus() {
        // The arrows are the slider's while the keys are on it: they
        // don't take the keys on to the next thing.
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
        });
        // (Each press of an arrow is a step, however many come at once.)
        let pressed = |key: Key| ui.input_mut(|input| input.count_and_consume_key(Modifiers::NONE, key)) as f64;
        let steps =
            pressed(Key::ArrowRight) + pressed(Key::ArrowUp) - pressed(Key::ArrowLeft) - pressed(Key::ArrowDown);
        if steps != 0.0 {
            *value = (scale.stepped)(*value, steps);
        }
    }
    if *value != before {
        response.mark_changed();
    }
    let (said, set_to) = (format!("{name}: {shown}"), *value);
    response.widget_info(move || WidgetInfo::slider(true, set_to, &said));
    if ui.is_rect_visible(rect) {
        let share = (scale.share)(*value).clamp(0.0, 1.0) as f32;
        let knob = pos2(rail.left() + rail.width() * share, rect.center().y);
        let line = |from: f32, to: f32| Rect::from_min_max(pos2(from, knob.y - 2.0), pos2(to, knob.y + 2.0));
        let painter = ui.painter();
        painter.rect_filled(line(rect.left(), rect.right()), 2.0, colors.pressed_fill());
        painter.rect_filled(line(rect.left(), knob.x), 2.0, colors.accent);
        if let Some((_, mark)) = marked {
            // (Under the knob, which is drawn after it: set where it
            // comes set, the knob is all there is to see.)
            let tick = Rect::from_center_size(pos2(mark, knob.y), SLIDER_MARK);
            let tick = tick.round_to_pixels(ui.pixels_per_point());
            painter.rect_filled(tick, 1.0, colors.text_secondary);
        }
        painter.circle_filled(knob + vec2(0.0, 1.0), KNOB, Color32::from_black_alpha(36));
        painter.circle_filled(knob, KNOB, Color32::WHITE);
        painter.circle_stroke(knob, KNOB - 0.5, Stroke::new(1.0, Color32::from_black_alpha(46)));
        if response.has_focus() {
            painter.circle_stroke(knob, KNOB + 2.0, Stroke::new(2.0, colors.accent));
        }
    }
    response
}

/// A thread's dot: its color, with a faint dark edge.
pub fn swatch(ui: &mut Ui, thread: Color, across: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(across), Sense::hover());
    if ui.is_rect_visible(rect) {
        let fill = Color32::from_rgb(thread.r, thread.g, thread.b);
        ui.painter().circle_filled(rect.center(), across / 2.0, fill);
        ui.painter().circle_stroke(
            rect.center(),
            across / 2.0 - 0.5,
            Stroke::new(1.0, Color32::from_black_alpha(46)),
        );
    }
    response.on_hover_text(thread.to_hex().to_uppercase())
}

/// Words that say something on their own, in the quieter color.
pub fn quiet(ui: &mut Ui, words: impl Into<String>, size: f32) -> Response {
    let colors = theme::palette(ui.ctx());
    ui.label(
        egui::RichText::new(words)
            .font(theme::regular(size))
            .color(colors.text_secondary),
    )
}

/// An upright line between a bar's parts.
pub fn rule(ui: &mut Ui, tall: f32) {
    let colors = theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, tall), Sense::hover());
    ui.painter()
        .vline(rect.center().x, rect.y_range(), Stroke::new(1.0, colors.divider));
}

/// Words in the middle of a room, cut short with an ellipsis where
/// they're longer than `width`.
pub fn fitted(ui: &Ui, text: &str, font: egui::FontId, ink: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}

/// Paints words with one corner at a point.
pub fn words_at(ui: &Ui, at: egui::Pos2, anchor: Align2, text: &str, font: egui::FontId, ink: Color32) -> Rect {
    ui.painter().text(at, anchor, text, font, ink)
}

/// Where something is searched for: a glass, what's typed, and (once
/// something is) a button that clears it. `name` tells it from any
/// other; `ground` is the color of what it stands on.
pub fn search_field(ui: &mut Ui, name: &str, search: &mut String, hint: &str, wide: f32, ground: Color32) {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let (whole, _) = ui.allocate_exact_size(vec2(wide, 38.0), Sense::hover());
    ui.painter().rect_filled(whole, CornerRadius::same(10), colors.field);
    // The glass.
    let pen = Stroke::new(1.5, colors.text_secondary);
    let glass = pos2(whole.left() + 16.5, whole.center().y - 1.0);
    ui.painter().circle_stroke(glass, 5.0, pen);
    ui.painter()
        .line_segment([glass + vec2(3.6, 3.6), glass + vec2(7.0, 7.0)], pen);

    let clear = Rect::from_center_size(pos2(whole.right() - 18.0, whole.center().y), Vec2::splat(18.0));
    let field = Rect::from_min_max(
        pos2(whole.left() + 32.0, whole.top()),
        pos2(clear.left() - 6.0, whole.bottom()),
    );
    let within = egui::UiBuilder::new()
        .max_rect(field)
        .layout(Layout::left_to_right(Align::Center));
    // (A child of its own, for the field not to move where the next thing goes.)
    let mut inside = ui.new_child(within);
    inside.spacing_mut().interact_size.y = field.height();
    egui::TextEdit::singleline(search)
        .id(egui::Id::unique(name))
        .font(theme::regular(13.0))
        .text_color(colors.text)
        .hint_text(egui::RichText::new(hint).color(colors.text_secondary))
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .desired_width(field.width())
        .min_size(field.size())
        .align(Align2::LEFT_CENTER)
        .show(&mut inside);
    if !search.is_empty() {
        let response = ui.interact(clear, egui::Id::unique((name, "clear")), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, said.clear));
        let share = if response.hovered() { 1.0 } else { 0.75 };
        ui.painter()
            .circle_filled(clear.center(), 8.0, faded(colors.text_secondary, share));
        let pen = Stroke::new(1.5, ground);
        for turn in [-1.0, 1.0] {
            let arm = vec2(2.8, 2.8 * turn);
            ui.painter()
                .line_segment([clear.center() - arm, clear.center() + arm], pen);
        }
        if response.clicked() {
            search.clear();
        }
        response.on_hover_text(said.clear);
    }
}

/// A switch: a capsule with a white knob in it, at its right and the
/// capsule in the accent while it's on. Clicked, it's to be the other
/// way. `name` is what it switches, for a screen reader.
pub fn switch(ui: &mut Ui, name: &str, on: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
    let said = name.to_string();
    response.widget_info(move || WidgetInfo::selected(Role::Button, true, on, &said));
    if ui.is_rect_visible(rect) {
        let how_far = ui.ctx().animate_bool_with_time(response.id, on, 0.12);
        let corners = CornerRadius::same(10);
        let rail = if on { colors.accent } else { colors.pressed_fill() };
        ui.painter().rect_filled(rect, corners, rail);
        focus_ring(ui, &response, rect.expand(1.0), CornerRadius::same(11));
        let knob = pos2(
            egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, how_far),
            rect.center().y,
        );
        ui.painter()
            .circle_filled(knob + vec2(0.0, 0.5), 8.0, Color32::from_black_alpha(36));
        ui.painter().circle_filled(knob, 8.0, Color32::WHITE);
    }
    response
}

/// A box that says what's chosen of a few, with an arrow at its right:
/// pressed, it opens what there is to choose (a menu hung from what
/// this gives). `name` is what's chosen there, for a screen reader.
pub fn choice_box(ui: &mut Ui, name: &str, shown: &str, wide: f32) -> Response {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(wide, 26.0), Sense::click());
    let said = format!("{name}: {shown}");
    response.widget_info(move || WidgetInfo::labeled(Role::Button, true, &said));
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(7);
        ui.painter().rect_filled(rect, corners, colors.field);
        if response.is_pointer_button_down_on() || open {
            ui.painter().rect_filled(rect, corners, colors.pressed_fill());
        } else if response.hovered() {
            ui.painter().rect_filled(rect, corners, colors.quiet_fill());
        }
        let edge = if response.has_focus() {
            Stroke::new(1.5, colors.accent)
        } else {
            Stroke::new(1.0, colors.divider)
        };
        ui.painter().rect_stroke(rect, corners, edge, StrokeKind::Inside);
        let words = fitted(ui, shown, theme::font(12.5, MEDIUM), colors.text, wide - 32.0);
        let at = pos2(rect.left() + 10.0, rect.center().y - words.size().y / 2.0);
        ui.painter().galley(at, words, colors.text);
        let picture = Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), Vec2::splat(11.0));
        icons::paint(ui.painter(), Icon::Opened, picture, colors.icon());
    }
    response
}

/// A choice of one among a few, side by side in a rail: the one chosen
/// stands raised on it. `name` tells the rail from any other. True when
/// another is chosen.
pub fn segmented(ui: &mut Ui, name: &str, choices: &[&str], chosen: &mut usize, wide: f32) -> bool {
    segmented_hinted(ui, name, choices, &[], chosen, wide)
}

/// That rail, with what each choice is said over it: `hints` has one
/// for each of `choices`, or none.
pub fn segmented_hinted(
    ui: &mut Ui,
    name: &str,
    choices: &[&str],
    hints: &[&str],
    chosen: &mut usize,
    wide: f32,
) -> bool {
    let colors = theme::palette(ui.ctx());
    let (rail, _) = ui.allocate_exact_size(vec2(wide, 30.0), Sense::hover());
    ui.painter().rect_filled(rail, CornerRadius::same(8), colors.field);
    let each = (rail.width() - 4.0) / choices.len().max(1) as f32;
    let mut changed = false;
    for (place, choice) in choices.iter().enumerate() {
        let rect = Rect::from_min_size(
            pos2(rail.left() + 2.0 + place as f32 * each, rail.top() + 2.0),
            vec2(each, rail.height() - 4.0),
        );
        // (Its own, where it stands: the same choice may be offered in
        // a panel and in a window over it at once.)
        let response = ui.interact(rect, ui.scope_id().with((name, place)), Sense::click());
        let response = match hints.get(place) {
            Some(hint) => response.on_hover_text(*hint),
            None => response,
        };
        let on = *chosen == place;
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, *choice));
        let corners = CornerRadius::same(6);
        if on {
            ui.painter().rect_filled(rect, corners, colors.card);
            let edge = Stroke::new(1.0, faded(colors.text, 0.1));
            ui.painter().rect_stroke(rect, corners, edge, StrokeKind::Inside);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, corners, colors.quiet_fill());
        }
        focus_ring(ui, &response, rect, corners);
        let font = theme::font(12.0, if on { SEMIBOLD } else { MEDIUM });
        words_at(ui, rect.center(), Align2::CENTER_CENTER, choice, font, colors.text);
        if response.clicked() && !on {
            *chosen = place;
            changed = true;
        }
    }
    changed
}
