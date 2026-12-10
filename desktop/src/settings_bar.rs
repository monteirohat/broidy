//! The bar under the cloth, in the middle: how the tool in hand is set.

use crate::theme::{self, MEDIUM, Palette};
use crate::tools::{SATINS, Tool, ToolSettings};
use crate::unit::Unit;
use crate::widgets;
use crate::words::words;
use broidy_engine::model::Measure;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Margin, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
    pos2, vec2,
};
use std::ops::RangeInclusive;

/// How far the bar keeps from the foot of the work area.
const FROM_EDGE: f32 = 16.0;
/// Between one thing to set and the next.
const BETWEEN: f32 = 20.0;
/// How wide what a setting is set to is, for the bar not to move as it changes.
const VALUE_WIDE: f32 = 62.0;
/// A button for one of the eraser's shapes, across.
const SHAPE_BUTTON: f32 = 28.0;

/// Whether a tool has anything to set in the bar.
pub(crate) fn has(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::Run | Tool::Line | Tool::Satin | Tool::Fill | Tool::BlobBrush | Tool::Eraser
    )
}

/// How wide a length a measure reads is, and its angle, for the bar
/// not to move as it's dragged out.
const READ_WIDE: (f32, f32) = (64.0, 52.0);

/// What a bar under the cloth stands on: solid, with a line round it,
/// round corners and a shadow.
pub(crate) fn frame(colors: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(colors.bar)
        .stroke(Stroke::new(1.0, colors.divider))
        .corner_radius(CornerRadius::same(22))
        .inner_margin(Margin::symmetric(16, 6))
        // A bar's shadow: black 10%, blur 10, down 3.
        .shadow(egui::Shadow {
            offset: [0, 3],
            blur: 10,
            spread: 0,
            color: Color32::from_black_alpha(26),
        })
}

/// Shows the bar for the tool in hand over the foot of the work area
/// (`view`), and sets what's set in it. Lengths are shown in `unit`.
/// With the measure tool in hand it's what was `measured` that it
/// says, once something is: nothing's set there.
pub(crate) fn show(
    ctx: &egui::Context,
    view: Rect,
    tool: Tool,
    set: &mut ToolSettings,
    unit: Unit,
    measured: Option<Measure>,
) {
    let measured = measured.filter(|_| tool == Tool::Measure);
    if !(has(tool) || measured.is_some()) || !view.is_positive() {
        return;
    }
    let colors = theme::palette(ctx);
    egui::Area::new(egui::Id::unique("tool-settings"))
        .order(egui::Order::Middle)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(pos2(view.center().x, view.bottom() - FROM_EDGE))
        .constrain_to(view)
        .show(ctx, |ui| {
            frame(colors).show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 4.0);
                if tool == Tool::Satin {
                    presets(ui, set, unit);
                }
                let row = ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = BETWEEN;
                    match measured {
                        Some(measure) => readings(ui, &measure, unit),
                        None => settings(ui, tool, set, unit),
                    }
                });
                // (How wide the settings came out, for what's over
                // them to be set in the middle next time.)
                let wide = row.response.rect.width();
                ui.data_mut(|data| data.insert_temp(egui::Id::unique("tool-settings-wide"), wide));
            });
        });
}

/// What there is to set of a tool, side by side.
fn settings(ui: &mut Ui, tool: Tool, set: &mut ToolSettings, unit: Unit) {
    let said = words();
    let length = |mm: f64, places: usize| said.setting(mm, places, unit);
    match tool {
        Tool::Run | Tool::Line => {
            let shown = length(set.stitch_length, 1);
            measure(
                ui,
                said.stitch_length,
                &mut set.stitch_length,
                1.0..=5.0,
                0.5,
                &shown,
                150.0,
            );
        }
        Tool::Satin => {
            let shown = length(set.satin_width, 1);
            measure(ui, said.width, &mut set.satin_width, 1.0..=8.0, 0.5, &shown, 150.0);
            let shown = length(set.satin_spacing, 2);
            measure(ui, said.spacing, &mut set.satin_spacing, 0.3..=1.0, 0.05, &shown, 150.0);
        }
        Tool::Fill => {
            // Which way its rows run, and how far apart they are.
            let shown = format!("{}°", set.fill_angle.round() as i64);
            measure(ui, said.angle, &mut set.fill_angle, -90.0..=90.0, 5.0, &shown, 130.0);
            let shown = length(set.fill_spacing, 2);
            measure(ui, said.spacing, &mut set.fill_spacing, 0.2..=0.8, 0.05, &shown, 150.0);
        }
        Tool::Eraser => {
            // How wide it rubs out.
            let shown = length(set.eraser_size, 1);
            measure(ui, said.size, &mut set.eraser_size, 1.0..=40.0, 0.5, &shown, 170.0);
            widgets::rule(ui, 22.0);
            // What it rubs out as it goes: a square, or a disc.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if shape_button(ui, said.square_eraser, true, set.eraser_square).clicked() {
                    set.eraser_square = true;
                }
                if shape_button(ui, said.round_eraser, false, !set.eraser_square).clicked() {
                    set.eraser_square = false;
                }
            });
        }
        Tool::BlobBrush => {
            let shown = length(set.brush_size, 1);
            measure(ui, said.size, &mut set.brush_size, 1.0..=40.0, 0.5, &shown, 130.0);
            let shown = format!("{}%", set.brush_smoothness.round() as i64);
            measure(
                ui,
                said.smoothness,
                &mut set.brush_smoothness,
                0.0..=100.0,
                5.0,
                &shown,
                110.0,
            );
        }
        _ => {}
    }
}

/// What a measure reads, side by side: how far, which way (degrees
/// from level, the way a clock's hands go), and how far across and up
/// and down.
fn readings(ui: &mut Ui, measure: &Measure, unit: Unit) {
    let said = words();
    let length = |mm: f64| said.setting(mm, 1, unit);
    let (long, turn) = READ_WIDE;
    reading(ui, said.distance, &length(measure.distance()), long);
    reading(ui, said.angle, &format!("{}°", said.figure(measure.angle(), 1)), turn);
    reading(ui, said.width, &length(measure.width()), long);
    reading(ui, said.height, &length(measure.height()), long);
}

/// One thing a measure reads: its name, and what it is, in room `wide`.
fn reading(ui: &mut Ui, name: &str, shown: &str, wide: f32) {
    let colors = theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(
            egui::RichText::new(name)
                .font(theme::regular(13.0))
                .color(colors.text_secondary),
        );
        let (rect, response) = ui.allocate_exact_size(vec2(wide, 22.0), Sense::hover());
        let said = format!("{name}: {shown}");
        response.widget_info(move || WidgetInfo::labeled(Role::Label, true, &said));
        widgets::words_at(
            ui,
            rect.left_center(),
            Align2::LEFT_CENTER,
            shown,
            theme::font(13.0, MEDIUM),
            colors.text,
        );
    });
}

/// The satins ready to pick, over what there is to set of one: in the
/// middle of the bar.
fn presets(ui: &mut Ui, set: &mut ToolSettings, unit: Unit) {
    let said = words();
    let picked = set.satin_preset();
    let below: f32 = ui
        .data(|data| data.get_temp(egui::Id::unique("tool-settings-wide")))
        .unwrap_or(0.0);
    let last: f32 = ui
        .data(|data| data.get_temp(egui::Id::unique("tool-presets-wide")))
        .unwrap_or(0.0);
    let row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add_space(((below - last) / 2.0).max(0.0));
        let from = ui.cursor().left();
        for (i, preset) in SATINS.iter().enumerate() {
            let name = match preset.style {
                broidy_engine::model::SatinStyle::Zigzag => said.open_zigzag.to_string(),
                _ => said.satin_named(preset.width, unit),
            };
            if chip(ui, &name, picked == Some(i)).clicked() {
                set.use_satin(preset);
            }
        }
        ui.min_rect().right() - from
    });
    ui.data_mut(|data| data.insert_temp(egui::Id::unique("tool-presets-wide"), row.inner));
    ui.add_space(2.0);
}

/// Something to set along a slider: its name, the slider, and what it's
/// set to.
fn measure(ui: &mut Ui, name: &str, value: &mut f64, range: RangeInclusive<f64>, step: f64, shown: &str, slider: f32) {
    let colors = theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.label(
            egui::RichText::new(name)
                .font(theme::regular(13.0))
                .color(colors.text_secondary),
        );
        widgets::slider(ui, name, value, range, step, slider, shown);
        let (rect, _) = ui.allocate_exact_size(vec2(VALUE_WIDE, 22.0), Sense::hover());
        widgets::words_at(
            ui,
            rect.right_center(),
            Align2::RIGHT_CENTER,
            shown,
            theme::font(13.0, MEDIUM),
            colors.text,
        );
    });
}

/// One of a row of things ready to pick: its name in a capsule, solid
/// accent while it's the one that's set.
fn chip(ui: &mut Ui, name: &str, picked: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let ink = if picked { colors.on_accent } else { colors.text };
    let words = ui
        .painter()
        .layout_no_wrap(name.to_string(), theme::font(12.0, MEDIUM), ink);
    let (rect, response) = ui.allocate_exact_size(vec2(words.size().x + 24.0, 24.0), Sense::click());
    let said = name.to_string();
    response.widget_info(move || WidgetInfo::selected(Role::Button, true, picked, &said));
    if ui.is_rect_visible(rect) {
        let fill = match (picked, response.hovered()) {
            (true, _) => colors.accent,
            (false, true) => colors.pressed_fill(),
            (false, false) => colors.quiet_fill(),
        };
        ui.painter().rect_filled(rect, CornerRadius::same(12), fill);
        let at = rect.center() - words.size() / 2.0;
        ui.painter().galley(at, words, ink);
    }
    response
}

/// One of the shapes the eraser can be: drawn, solid on the accent's
/// wash while it's the one it is.
fn shape_button(ui: &mut Ui, name: &str, square: bool, on: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(SHAPE_BUTTON), Sense::click());
    let said = name.to_string();
    response.widget_info(move || WidgetInfo::selected(Role::Button, true, on, &said));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if on {
            painter.circle_filled(rect.center(), SHAPE_BUTTON / 2.0, colors.accent_wash());
        } else if response.hovered() {
            painter.circle_filled(rect.center(), SHAPE_BUTTON / 2.0, colors.quiet_fill());
        }
        let ink = if on { colors.accent } else { colors.icon() };
        let fill = if on { ink } else { Color32::TRANSPARENT };
        let edge = Stroke::new(1.5, ink);
        if square {
            let shape = Rect::from_center_size(rect.center(), Vec2::splat(12.0));
            painter.rect(shape, 2.0, fill, edge, StrokeKind::Middle);
        } else {
            painter.circle(rect.center(), 6.5, fill, edge);
        }
    }
    response.on_hover_text(name)
}
