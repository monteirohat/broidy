//! The bar under the cloth, in the middle: how the tool in hand is set.

use crate::theme::{self, MEDIUM, Palette};
use crate::tools::{SATINS, Tool, ToolSettings};
use crate::unit::Unit;
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::Point;
use broidy_engine::model::{BrushStyle, Measure, Paintbrush, PenPoint, SatinColumn, SatinPattern, SatinStyle, Stitch};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Margin, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};
use std::ops::RangeInclusive;
use std::sync::OnceLock;

/// How far the bar keeps from the foot of the work area.
const FROM_EDGE: f32 = 16.0;
/// Between one thing to set and the next.
const BETWEEN: f32 = 20.0;
/// How wide what a setting is set to is, for the bar not to move as it changes.
const VALUE_WIDE: f32 = 62.0;
/// A button for one of the eraser's shapes, across.
const SHAPE_BUTTON: f32 = 28.0;
/// The box a satin's figure is picked in, across.
const FIGURE_WIDE: f32 = 112.0;
/// A button for one of the paintbrush's styles, and the room its
/// picture has in it.
const STYLE_BUTTON: Vec2 = vec2(40.0, 28.0);
const STYLE_PICTURE: Vec2 = vec2(32.0, 20.0);
const STYLES_APART: f32 = 4.0;
/// The stroke a style's picture is of: so long, waving so far either
/// way, with a brush so wide, mm.
const STYLE_STROKE: (f64, f64, f64) = (12.0, 1.9, 4.0);

/// Whether a tool has anything to set in the bar.
pub(crate) fn has(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::Run | Tool::Line | Tool::Satin | Tool::Fill | Tool::BlobBrush | Tool::Brush | Tool::Eraser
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
                match tool {
                    Tool::Satin => presets(ui, set, unit),
                    Tool::Brush => styles(ui, set),
                    _ => {}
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
            // (A zigzag's holes are where they are.)
            if set.satin_style == SatinStyle::Satin {
                widgets::rule(ui, 22.0);
                figure(ui, set);
            }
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
        Tool::Brush => {
            let shown = length(set.paint_size, 1);
            let sizes = broidy_engine::model::pen::WIDTHS;
            // (Its slider is as long as the row of styles over it has
            // room for, whatever the language calls a size.)
            let named = (ui.painter())
                .layout_no_wrap(said.size.to_string(), theme::regular(13.0), Color32::PLACEHOLDER)
                .size()
                .x;
            let styles = BrushStyle::ALL.len() as f32;
            let across = styles * STYLE_BUTTON.x + (styles - 1.0) * STYLES_APART;
            let slider = (across - named - 2.0 * 10.0 - VALUE_WIDE).max(120.0);
            measure(
                ui,
                said.size,
                &mut set.paint_size,
                sizes.0..=sizes.1,
                0.5,
                &shown,
                slider,
            );
        }
        _ => {}
    }
}

/// A satin's figure, drawn by its needle holes: picked in a box that
/// opens on those there are, over the bar; and with one, Flip, lit while
/// it's turned to point back along the column.
fn figure(ui: &mut Ui, set: &mut ToolSettings) {
    let said = words();
    let colors = theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.label(
            egui::RichText::new(said.satin_pattern)
                .font(theme::regular(13.0))
                .color(colors.text_secondary),
        );
        let chosen = widgets::choice_box(
            ui,
            said.satin_pattern,
            said.satin_figure(set.satin_pattern),
            FIGURE_WIDE,
        );
        egui::Popup::menu(&chosen)
            .align(egui::RectAlign::TOP_START)
            .gap(4.0)
            .show(|ui| {
                for each in std::iter::once(None).chain(SatinPattern::ALL.map(Some)) {
                    let named = egui::Button::new(said.satin_figure(each)).selected(each == set.satin_pattern);
                    if ui.add(named).clicked() {
                        set.satin_pattern = each;
                    }
                }
            });
        if set.satin_pattern.is_some() && chip(ui, said.flip, set.satin_flip).clicked() {
            set.satin_flip = !set.satin_flip;
        }
    });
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
    over(ui, "tool-presets-wide", 8.0, |ui| {
        for (i, preset) in SATINS.iter().enumerate() {
            let name = match preset.style {
                broidy_engine::model::SatinStyle::Zigzag => said.open_zigzag.to_string(),
                _ => said.satin_named(preset.width, unit),
            };
            if chip(ui, &name, picked == Some(i)).clicked() {
                set.use_satin(preset);
            }
        }
    });
}

/// The paintbrush's styles, over how wide it is: a button each, with a
/// picture of a stroke in it.
fn styles(ui: &mut Ui, set: &mut ToolSettings) {
    let said = words();
    over(ui, "tool-styles-wide", STYLES_APART, |ui| {
        for style in BrushStyle::ALL {
            if style_button(ui, style, said.brush_style(style), set.paint_style == style).clicked() {
                set.paint_style = style;
            }
        }
    });
}

/// A row of things ready to pick over what there is to set, in the
/// middle of the bar: `apart` between them, and how wide it came out
/// kept by `kept` to set it in the middle next time.
fn over(ui: &mut Ui, kept: &'static str, apart: f32, row: impl FnOnce(&mut Ui)) {
    let below: f32 = ui
        .data(|data| data.get_temp(egui::Id::unique("tool-settings-wide")))
        .unwrap_or(0.0);
    let last: f32 = ui.data(|data| data.get_temp(egui::Id::unique(kept))).unwrap_or(0.0);
    let shown = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = apart;
        ui.add_space(((below - last) / 2.0).max(0.0));
        let from = ui.cursor().left();
        row(ui);
        ui.min_rect().right() - from
    });
    ui.data_mut(|data| data.insert_temp(egui::Id::unique(kept), shown.inner));
    ui.add_space(2.0);
}

/// What a style's stroke is drawn as in its button: a band between its
/// two sides, a line with a width, or a line of thread. Millimetres,
/// about the middle of the stroke.
enum Stroked {
    Band(Vec<Point>, Vec<Point>),
    Wide(Vec<Point>, f64),
    Thread(Vec<Point>),
}

/// The pictures of the styles, in the engine's order: each the stroke
/// the engine itself makes of one wave of the pen, so a button shows
/// what its style sews.
fn pictures() -> &'static [Stroked] {
    static PICTURES: OnceLock<Vec<Stroked>> = OnceLock::new();
    PICTURES.get_or_init(|| {
        let (long, wave, size) = STYLE_STROKE;
        let pen: Vec<PenPoint> = (0..=48)
            .map(|i| {
                let x = i as f64 / 48.0 * long - long / 2.0;
                let y = -wave * (x / long * std::f64::consts::TAU).sin();
                PenPoint::new(Point::new(x, y), 1.0)
            })
            .collect();
        (BrushStyle::ALL.into_iter())
            .map(|style| {
                let Some(object) = Paintbrush::new(style, size).stroke(&pen, crate::tools::FIRST_THREAD) else {
                    return Stroked::Thread(Vec::new());
                };
                let mut lines = (object.path.flatten(0.05).into_iter()).map(|line| line.points);
                let (first, second) = (lines.next().unwrap_or_default(), lines.next());
                match (&object.stitch, second) {
                    (Stitch::Satin(satin), Some(second)) if satin.column == SatinColumn::Rails => {
                        Stroked::Band(first, second)
                    }
                    (Stitch::Satin(satin), _) => Stroked::Wide(first, satin.width),
                    _ => Stroked::Thread(first),
                }
            })
            .collect()
    })
}

/// One of the paintbrush's styles: a picture of its stroke, on the
/// accent's wash and in the accent while it's the one that's set.
fn style_button(ui: &mut Ui, style: BrushStyle, name: &str, on: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(STYLE_BUTTON, Sense::click());
    let said = name.to_string();
    response.widget_info(move || WidgetInfo::selected(Role::Button, true, on, &said));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let round = CornerRadius::same(8);
        if on {
            painter.rect_filled(rect, round, colors.accent_wash());
            painter.rect_stroke(rect, round, Stroke::new(1.5, colors.accent), StrokeKind::Inside);
        } else if response.hovered() {
            painter.rect_filled(rect, round, colors.quiet_fill());
        }
        if response.has_focus() {
            painter.rect_stroke(rect, round, Stroke::new(2.0, colors.accent), StrokeKind::Outside);
        }
        let ink = if on { colors.accent } else { colors.text };
        // (The stroke fits the picture's room across, grass and all.)
        let scale = STYLE_PICTURE.x / (STYLE_STROKE.0 + STYLE_STROKE.2) as f32;
        let spot = |p: &Point| rect.center() + vec2(p.x as f32, p.y as f32) * scale;
        let at = BrushStyle::ALL.iter().position(|other| *other == style).unwrap_or(0);
        match &pictures()[at] {
            Stroked::Band(a, b) => {
                let mut mesh = egui::Mesh::default();
                for (a, b) in a.iter().zip(b) {
                    mesh.colored_vertex(spot(a), ink);
                    mesh.colored_vertex(spot(b), ink);
                }
                for i in 0..(a.len().min(b.len()).saturating_sub(1)) as u32 {
                    mesh.add_triangle(2 * i, 2 * i + 1, 2 * i + 2);
                    mesh.add_triangle(2 * i + 1, 2 * i + 3, 2 * i + 2);
                }
                painter.add(Shape::mesh(mesh));
            }
            Stroked::Wide(line, wide) => {
                let points: Vec<_> = line.iter().map(spot).collect();
                for end in [points.first(), points.last()].into_iter().flatten() {
                    painter.circle_filled(*end, *wide as f32 * scale / 2.0, ink);
                }
                painter.add(Shape::line(points, Stroke::new(*wide as f32 * scale, ink)));
            }
            Stroked::Thread(line) => {
                painter.add(Shape::line(line.iter().map(spot).collect(), Stroke::new(1.0, ink)));
            }
        }
    }
    response.on_hover_text(name)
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
