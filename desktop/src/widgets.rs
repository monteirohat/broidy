//! The buttons and small parts the bars are made of.

use crate::icons::{self, Icon};
use crate::theme::{self, MEDIUM, SEMIBOLD, faded};
use broidy_engine::model::Color;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Key, Modifiers, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, pos2, vec2,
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
    let colors = theme::palette(ui.ctx());
    let caption = theme::font(10.0, MEDIUM);
    let ink = if chosen { colors.accent } else { colors.icon() };
    let ink = if enabled { ink } else { faded(ink, 0.35) };
    let words = ui.painter().layout_no_wrap(name.to_string(), caption, ink);
    // As wide as its name needs, and never narrower than the rest.
    let size = vec2((words.size().x + 14.0).max(52.0), 44.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    named(&response, enabled, name);
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(8);
        if enabled {
            ui.painter().rect_filled(rect, corners, ground(ui, &response, chosen));
        }
        focus_ring(ui, &response, rect, corners);
        let picture = Rect::from_center_size(rect.center_top() + vec2(0.0, 15.0), Vec2::splat(18.0));
        icons::paint(ui.painter(), icon, picture, ink);
        let at = rect.center_bottom() - vec2(words.size().x / 2.0, 5.0 + words.size().y);
        ui.painter().galley(at, words, ink);
    }
    response.on_hover_text(hint)
}

/// A button that's its icon alone, with its name to hover for.
pub fn icon_button(ui: &mut Ui, icon: Icon, name: &str, side: f32) -> Response {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    named(&response, true, name);
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(6);
        ui.painter().rect_filled(rect, corners, ground(ui, &response, false));
        focus_ring(ui, &response, rect, corners);
        let picture = Rect::from_center_size(rect.center(), Vec2::splat((side * 0.58).round()));
        icons::paint(ui.painter(), icon, picture, colors.icon());
    }
    response.on_hover_text(name)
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

/// A capsule with a word in it: solid accent for the one that goes
/// ahead, quiet grey for any other.
pub fn capsule(ui: &mut Ui, word: &str, goes_ahead: bool, enabled: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let ink = if goes_ahead { colors.on_accent } else { colors.text };
    let words = ui
        .painter()
        .layout_no_wrap(word.to_string(), theme::font(13.0, SEMIBOLD), ink);
    let size = vec2((words.size().x + 28.0).max(72.0), 28.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    named(&response, enabled, word);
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

/// A slider: a rail with a white knob on it, the rail in the accent as
/// far as the knob. Pressed or dragged, the value goes where the pointer
/// is, to the nearest `step`; with the keys on it (Tab), the arrows step
/// it. `shown` is what it's set to, in words, for a screen reader.
pub fn slider(
    ui: &mut Ui,
    name: &str,
    value: &mut f64,
    range: RangeInclusive<f64>,
    step: f64,
    wide: f32,
    shown: &str,
) -> Response {
    const KNOB: f32 = 8.0;
    let colors = theme::palette(ui.ctx());
    let (rect, mut response) = ui.allocate_exact_size(vec2(wide, 22.0), Sense::click_and_drag());
    let (low, high) = (*range.start(), *range.end());
    let stepped = |to: f64| (((to - low) / step).round() * step + low).clamp(low, high);
    // (The knob's middle stops its own half short of each end.)
    let rail = rect.shrink2(vec2(KNOB, 0.0));
    let before = *value;
    if response.is_pointer_button_down_on()
        && let Some(at) = response.interact_pointer_pos()
    {
        let share = ((at.x - rail.left()) / rail.width()).clamp(0.0, 1.0);
        *value = stepped(low + (high - low) * f64::from(share));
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
            *value = stepped(*value + steps * step);
        }
    }
    if *value != before {
        response.mark_changed();
    }
    let (said, set_to) = (format!("{name}: {shown}"), *value);
    response.widget_info(move || WidgetInfo::slider(true, set_to, &said));
    if ui.is_rect_visible(rect) {
        let share = if high > low {
            ((*value - low) / (high - low)).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let knob = pos2(rail.left() + rail.width() * share, rect.center().y);
        let line = |from: f32, to: f32| Rect::from_min_max(pos2(from, knob.y - 2.0), pos2(to, knob.y + 2.0));
        let painter = ui.painter();
        painter.rect_filled(line(rect.left(), rect.right()), 2.0, colors.pressed_fill());
        painter.rect_filled(line(rect.left(), knob.x), 2.0, colors.accent);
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
