//! The bar under the cloth, in the middle: how the tool in hand is set.

use crate::icons::Icon;
use crate::smart_pictures::{self, Drawn};
use crate::theme::{self, MEDIUM, Palette};
use crate::tools::{
    self, MIRROR_APARTS, REPEAT_COUNTS, REPEAT_GAPS, REPEAT_TURNS, RepeatWay, SATINS, Tool, ToolSettings,
};
use crate::unit::Unit;
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::Point;
use broidy_engine::model::layout::Mirror;
use broidy_engine::model::{
    BrushStyle, EyePreset, EyeStyle, FlowerPreset, FlowerStyle, Measure, Paintbrush, PenPoint, SatinColumn,
    SatinPattern, SatinStyle, Stitch, defaults,
};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Margin, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};
use std::ops::RangeInclusive;
use std::sync::OnceLock;

/// What the area of this bar under the cloth goes by: what's in it is
/// told by that, where the screen is listed for a teacher.
pub(crate) const AREA: &str = "tool-settings";

/// How far the bar keeps from the foot of the work area.
const FROM_EDGE: f32 = 16.0;
/// Between one thing to set and the next.
const BETWEEN: f32 = 20.0;
/// How wide what a setting is set to is, for the bar not to move as it changes.
const VALUE_WIDE: f32 = 62.0;
/// A button for one of the eraser's shapes, across.
const SHAPE_BUTTON: f32 = 28.0;
/// The box a satin's figure is picked in, across; and the sliders of how
/// long each of its repeats is and how far in it's drawn.
const FIGURE_WIDE: f32 = 112.0;
const FIGURE_SLIDER: f32 = 110.0;
/// The button an eye's preset is picked with; a style's tile, its eye
/// drawn over its name; and a preset's, six across in the presets'
/// popover (seventeen in three rows, since 0.3.16: in four across they
/// stood taller than a small window has room for over the bar).
const PRESET_BUTTON: Vec2 = vec2(210.0, 34.0);
const EYE_STYLE_TILE: Vec2 = vec2(68.0, 62.0);
const EYE_PRESET_TILE: Vec2 = vec2(104.0, 100.0);
const EYE_PRESETS_ACROSS: usize = 6;
/// A flower style's tile: room for its name in two lines, as some of
/// them are long. (Its presets' are the eye's, four across.)
const FLOWER_STYLE_TILE: Vec2 = vec2(76.0, 76.0);
const FLOWER_PRESETS_ACROSS: usize = 4;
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
        Tool::Run
            | Tool::Line
            | Tool::Polygon
            | Tool::Star
            | Tool::Satin
            | Tool::Fill
            | Tool::BlobBrush
            | Tool::Brush
            | Tool::Eraser
            | Tool::Repeat
            | Tool::Rotate
            | Tool::Eye
            | Tool::Flower
    )
}

/// What the Repeat tool's bar is told: whether there's something
/// picked to make copies of, and, while copies are being drawn out, how
/// many they are and how many stitches.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Repeating {
    pub picked: bool,
    pub going: Option<(usize, usize)>,
}

/// A button of the Repeat tool's bar, across.
const REPEAT_BUTTON: f32 = 30.0;

/// What the Rotate tool's bar is told: whether there's something picked
/// it can turn, about its point; and, while what's picked is dragged
/// round, how far it's turned.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Rotating {
    pub can: bool,
    pub turning: Option<f64>,
}

/// What's asked for in the bar, to be done to what's picked: the
/// reflection one of the Repeat tool's buttons makes; or, of the Rotate
/// tool's, what's picked turned by its angle about its point, or a copy
/// of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Asked {
    Mirror(Mirror),
    Turn { copy: bool },
}

/// The field the Rotate tool's angle is typed in: how wide and how tall
/// (the Transform panel's angle's).
const ANGLE_FIELD: Vec2 = vec2(72.0, 26.0);

/// The Rotate tool's angle while it's being typed in, from one frame to
/// the next.
#[derive(Clone, Default)]
struct AngleTyped {
    /// What the field has in it.
    text: String,
    /// It's being typed in: what's there is the person's, not the angle.
    typing: bool,
    /// All of it is to be selected, once the button that chose the field
    /// is let go.
    select: bool,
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
/// says, once something is: nothing's set there. With the Repeat tool
/// it's told what's `repeating`, and gives the reflection one of its
/// buttons asked for, of what's picked; with the Rotate tool, what's
/// `rotating`, and gives the turn asked for.
#[allow(clippy::too_many_arguments)]
pub(crate) fn show(
    ctx: &egui::Context,
    view: Rect,
    tool: Tool,
    set: &mut ToolSettings,
    unit: Unit,
    measured: Option<Measure>,
    repeating: Repeating,
    rotating: Rotating,
) -> Option<Asked> {
    let measured = measured.filter(|_| tool == Tool::Measure);
    if !(has(tool) || measured.is_some()) || !view.is_positive() {
        return None;
    }
    let colors = theme::palette(ctx);
    let mut rows = Rows::last(ctx);
    let mut asked = None;
    egui::Area::new(egui::Id::unique(AREA))
        .order(egui::Order::Middle)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(pos2(view.center().x, view.bottom() - FROM_EDGE))
        .constrain_to(view)
        .show(ctx, |ui| {
            frame(colors).show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 4.0);
                match tool {
                    Tool::Satin => presets(ui, &mut rows, set, unit),
                    Tool::Brush => styles(ui, &mut rows, set),
                    Tool::Repeat => rows.row(ui, "ways", 6.0, |ui| repeat_ways(ui, set)),
                    Tool::Eye => eye_styles(ui, &mut rows, set),
                    Tool::Flower => flower_styles(ui, &mut rows, set),
                    _ => {}
                }
                // (A zigzag's holes are where they are: it has no figure.)
                if tool == Tool::Satin && set.satin_style == SatinStyle::Satin {
                    rows.row(ui, "figure", BETWEEN, |ui| figure(ui, set, unit));
                }
                rows.row(ui, "settings", BETWEEN, |ui| match (measured, tool) {
                    (Some(measure), _) => readings(ui, &measure, unit),
                    (None, Tool::Repeat) => asked = repeat(ui, set, unit, repeating).map(Asked::Mirror),
                    (None, Tool::Rotate) => asked = rotate(ui, set, rotating),
                    (None, _) => settings(ui, tool, set, unit),
                });
                if matches!(tool, Tool::Eye | Tool::Flower) {
                    // (What a drag makes, and a click.)
                    let ((wide, tall), said) = match tool {
                        Tool::Eye => (set.eye_clicked(), words().eye.click_hint),
                        _ => (set.flower_clicked(), words().flower.click_hint),
                    };
                    let size = words().size(wide, tall, unit);
                    rows.row(ui, "hint", 0.0, |ui| {
                        let hint = egui::RichText::new(said.replace("{}", &size))
                            .font(theme::regular(12.0))
                            .color(colors.text_secondary);
                        ui.add(egui::Label::new(hint).selectable(false));
                    });
                }
                if tool == Tool::Repeat && !repeating.picked {
                    // (With nothing picked, what to do first.)
                    rows.row(ui, "hint", 0.0, |ui| {
                        let hint = egui::RichText::new(words().repeat_pick)
                            .font(theme::regular(12.0))
                            .color(colors.text_secondary);
                        ui.add(egui::Label::new(hint).selectable(false));
                    });
                }
            });
        });
    rows.keep(ctx);
    asked
}

/// The ways the Repeat tool lays its copies out, side by side: the one
/// it's set to in the accent.
fn repeat_ways(ui: &mut Ui, set: &mut ToolSettings) {
    let said = words();
    for way in RepeatWay::ALL {
        let name = match way {
            RepeatWay::Line => said.line,
            RepeatWay::Circle => said.circle,
            RepeatWay::Kaleidoscope => said.kaleidoscope,
            RepeatWay::Mirror => said.mirror,
        };
        if chip(ui, name, set.repeat_way == way).clicked() {
            set.repeat_way = way;
        }
    }
}

/// What there is to set of the Repeat tool, for the way it's set to;
/// or, while copies are being drawn out, how many they are and how many
/// stitches. Gives the reflection asked for, of what's picked.
fn repeat(ui: &mut Ui, set: &mut ToolSettings, unit: Unit, repeating: Repeating) -> Option<Mirror> {
    let said = words();
    if let Some((copies, stitches)) = repeating.going {
        let (long, _) = READ_WIDE;
        reading(ui, said.copies, &said.number(copies), long);
        let colors = theme::palette(ui.ctx());
        ui.label(
            egui::RichText::new(said.stitches(stitches))
                .font(theme::font(13.0, MEDIUM))
                .color(colors.text),
        );
        return None;
    }
    let usual = ToolSettings::default();
    let gap = |ui: &mut Ui, set: &mut ToolSettings| {
        let shown = said.setting(set.repeat_gap, 1, unit);
        let comes = Some(usual.repeat_gap);
        measure(
            ui,
            said.gap,
            &mut set.repeat_gap,
            comes,
            REPEAT_GAPS,
            0.5,
            &shown,
            130.0,
        );
    };
    let mut asked = None;
    match set.repeat_way {
        RepeatWay::Line => {
            // How far apart, and how much more each is turned than the
            // one before.
            gap(ui, set);
            widgets::rule(ui, 22.0);
            let shown = format!("{}°", set.repeat_turn.round() as i64);
            measure(
                ui,
                said.turn_copies,
                &mut set.repeat_turn,
                Some(usual.repeat_turn),
                REPEAT_TURNS,
                5.0,
                &shown,
                130.0,
            );
        }
        way @ (RepeatWay::Circle | RepeatWay::Kaleidoscope) => {
            // As many as go round, that far apart; or so many.
            if chip(ui, said.automatic, set.repeat_fits).clicked() {
                set.repeat_fits = !set.repeat_fits;
            }
            if set.repeat_fits {
                gap(ui, set);
            } else {
                let mut count = set.repeat_count as f64;
                let shown = said.number(set.repeat_count);
                let comes = Some(usual.repeat_count as f64);
                measure(ui, said.count, &mut count, comes, REPEAT_COUNTS, 1.0, &shown, 130.0);
                set.repeat_count = count.round() as usize;
            }
            // (A kaleidoscope's are turned as they go, every other
            // one turned over: there's no keeping them upright.)
            if way == RepeatWay::Circle {
                widgets::rule(ui, 22.0);
                if chip(ui, said.turn_copies, set.repeat_turned).clicked() {
                    set.repeat_turned = !set.repeat_turned;
                }
            }
        }
        RepeatWay::Mirror => {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (icon, name, way) in [
                    (Icon::FlipHorizontal, said.mirror_across, Mirror::Across),
                    (Icon::FlipVertical, said.mirror_down, Mirror::Down),
                    (Icon::MirrorBoth, said.mirror_both, Mirror::Both),
                ] {
                    if widgets::icon_button_when(ui, icon, name, REPEAT_BUTTON, repeating.picked).clicked() {
                        asked = Some(way);
                    }
                }
            });
            widgets::rule(ui, 22.0);
            let shown = said.setting(set.mirror_apart, 1, unit);
            measure(
                ui,
                said.distance,
                &mut set.mirror_apart,
                Some(usual.mirror_apart),
                MIRROR_APARTS,
                0.5,
                &shown,
                150.0,
            );
        }
    }
    asked
}

/// The Rotate tool's bar: Angle, and the field it's typed in, which
/// says what it is (while what's picked is dragged round, how far it's
/// turned); Enter there turns what's picked so far about the tool's
/// point. Then Copy, which turns a copy of it so far, and waits where
/// there's nothing to turn or the angle is none. Gives the turn asked
/// for.
fn rotate(ui: &mut Ui, set: &mut ToolSettings, rotating: Rotating) -> Option<Asked> {
    let said = words();
    let colors = theme::palette(ui.ctx());
    let mut asked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.label(
            egui::RichText::new(said.angle)
                .font(theme::regular(13.0))
                .color(colors.text_secondary),
        );
        if angle_field(ui, set, rotating) {
            asked = Some(Asked::Turn { copy: false });
        }
    });
    widgets::rule(ui, 22.0);
    let can = rotating.can && set.rotate_angle.abs() > 1e-9;
    let copy = widgets::capsule(ui, said.copy, false, can).on_hover_text(said.rotate_copy_hint);
    if copy.clicked() {
        asked = Some(Asked::Turn { copy: true });
    }
    asked
}

/// The field the Rotate tool's angle is typed in, in the look of the
/// Transform panel's. What's typed is the angle once the keys leave it,
/// where it's an angle (past a half turn, the same turn the other way);
/// Escape gives it up. True, where it was left with Enter: what's picked
/// is to be turned so far.
fn angle_field(ui: &mut Ui, set: &mut ToolSettings, rotating: Rotating) -> bool {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let id = egui::Id::unique("rotate-tool-angle");
    let mut typed: AngleTyped = ui.ctx().data(|data| data.get_temp(id)).unwrap_or_default();
    if !typed.typing {
        typed.text = crate::turn::said(rotating.turning.unwrap_or(set.rotate_angle));
    }
    let (at, _) = ui.allocate_exact_size(ANGLE_FIELD, Sense::hover());
    let keyed = ui.memory(|memory| memory.has_focus(id));
    let corners = CornerRadius::same(7);
    ui.painter().rect_filled(at, corners, colors.field);
    let edge = match keyed {
        true => Stroke::new(1.5, colors.accent),
        false => Stroke::new(1.0, colors.divider),
    };
    ui.painter().rect_stroke(at, corners, edge, StrokeKind::Inside);
    let room = at.shrink2(vec2(8.0, 0.0));
    let within = egui::UiBuilder::new()
        .max_rect(room)
        .layout(egui::Layout::left_to_right(egui::Align::Center));
    // (A child of its own, for the field not to move where the next thing goes.)
    let mut inside = ui.new_child(within);
    inside.spacing_mut().interact_size.y = room.height();
    let output = egui::TextEdit::singleline(&mut typed.text)
        .id(id)
        .font(theme::font(12.5, MEDIUM))
        .text_color(colors.text)
        .frame(egui::Frame::NONE)
        .margin(Margin::ZERO)
        .desired_width(room.width())
        .min_size(room.size())
        .align(Align2::LEFT_CENTER)
        // (Escape is the field's to hear, not egui's, which would let go
        // of the field as the frame begins: the cloth, drawn before the
        // bar, would then find no field typed in, and hear it as well.)
        .event_filter(egui::EventFilter {
            escape: true,
            horizontal_arrows: true,
            vertical_arrows: true,
            ..Default::default()
        })
        .show(&mut inside);
    let response = output.response.response.clone();
    response.widget_info(|| {
        // (Told by its name, as what it's the field of.)
        let mut told = WidgetInfo::text_edit(true, &typed.text, &typed.text, "");
        told.label = Some(said.angle.to_string());
        told
    });
    let response = response.on_hover_text(said.rotate_angle_hint);
    if response.gained_focus() {
        typed.typing = true;
        typed.select = true;
    }
    if typed.select && !ui.input(|input| input.pointer.any_down()) {
        // What's typed takes the place of what's there.
        let mut state = output.state;
        let all = egui::text_selection::CCursorRange::select_all_str(&typed.text);
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), id);
        typed.select = false;
        ui.ctx().request_repaint();
    }
    let mut entered = false;
    let escaped =
        response.has_focus() && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    if escaped {
        // Escape gives up what's typed, and lets go of the field. (The
        // cloth doesn't hear it: what's picked stays picked.)
        response.surrender_focus();
        typed.typing = false;
        typed.select = false;
        ui.ctx().request_repaint();
    } else if response.lost_focus() {
        let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
        if let Some(degrees) = crate::turn::turn_typed(&typed.text).filter(|_| typed.typing) {
            set.rotate_angle = degrees;
            entered = enter;
        }
        typed.typing = false;
        typed.select = false;
        ui.ctx().request_repaint();
    } else if typed.typing && !response.has_focus() {
        // (The keys went while it wasn't shown: nothing's typed in it.)
        typed.typing = false;
        typed.select = false;
    }
    ui.ctx().data_mut(|data| data.insert_temp(id, typed));
    entered
}

/// The rows of the bar, each in the middle of the widest: as far in as
/// half of what that one came out wider than it did, the last time
/// they were shown.
struct Rows {
    last: Vec<(&'static str, f32)>,
    widest: f32,
    now: Vec<(&'static str, f32)>,
}

impl Rows {
    fn id() -> egui::Id {
        egui::Id::unique("tool-settings-rows")
    }

    /// How wide the rows came out the last time.
    fn last(ctx: &egui::Context) -> Rows {
        let last: Vec<(&'static str, f32)> = ctx.data(|data| data.get_temp(Self::id())).unwrap_or_default();
        let widest = last.iter().map(|(_, wide)| *wide).fold(0.0, f32::max);
        Rows {
            last,
            widest,
            now: Vec::new(),
        }
    }

    /// A row named `name`, `apart` between what's in it.
    fn row(&mut self, ui: &mut Ui, name: &'static str, apart: f32, row: impl FnOnce(&mut Ui)) {
        let was = (self.last.iter())
            .find(|(named, _)| *named == name)
            .map_or(self.widest, |(_, wide)| *wide);
        let shown = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = apart;
            ui.add_space(((self.widest - was) / 2.0).max(0.0));
            let from = ui.cursor().left();
            row(ui);
            ui.min_rect().right() - from
        });
        self.now.push((name, shown.inner));
    }

    /// Kept for next time: once more straight away, where a row came out
    /// another width, for all to be in the middle again.
    fn keep(self, ctx: &egui::Context) {
        if self.now != self.last {
            ctx.request_repaint();
        }
        ctx.data_mut(|data| data.insert_temp(Self::id(), self.now));
    }
}

/// What there is to set of a tool, side by side.
fn settings(ui: &mut Ui, tool: Tool, set: &mut ToolSettings, unit: Unit) {
    let said = words();
    let length = |mm: f64, places: usize| said.setting(mm, places, unit);
    let usual = ToolSettings::default();
    match tool {
        Tool::Run | Tool::Line => {
            let shown = length(set.stitch_length, 1);
            measure(
                ui,
                said.stitch_length,
                &mut set.stitch_length,
                Some(usual.stitch_length),
                1.0..=5.0,
                0.5,
                &shown,
                150.0,
            );
        }
        // How many sides a polygon drawn next has; how many points a
        // star, and how far in its notches are.
        Tool::Polygon => {
            let (least, most) = tools::POLYGON_SIDES;
            let mut sides = set.polygon_sides as f64;
            let shown = set.polygon_sides.to_string();
            measure(
                ui,
                said.sides,
                &mut sides,
                Some(usual.polygon_sides as f64),
                least as f64..=most as f64,
                1.0,
                &shown,
                150.0,
            );
            set.polygon_sides = (sides.round() as usize).clamp(least, most);
        }
        Tool::Star => {
            let (least, most) = tools::STAR_POINTS;
            let mut points = set.star_points as f64;
            let shown = set.star_points.to_string();
            measure(
                ui,
                said.star_points,
                &mut points,
                Some(usual.star_points as f64),
                least as f64..=most as f64,
                1.0,
                &shown,
                150.0,
            );
            set.star_points = (points.round() as usize).clamp(least, most);
            let (least, most) = tools::STAR_INNER;
            let mut inner = (set.star_inner * 100.0).round();
            let shown = format!("{}%", inner as i64);
            measure(
                ui,
                said.star_inner,
                &mut inner,
                Some((usual.star_inner * 100.0).round()),
                least * 100.0..=most * 100.0,
                5.0,
                &shown,
                130.0,
            );
            set.star_inner = (inner / 100.0).clamp(least, most);
        }
        Tool::Satin => {
            let shown = length(set.satin_width, 1);
            let comes = Some(usual.satin_width);
            measure(
                ui,
                said.width,
                &mut set.satin_width,
                comes,
                1.0..=8.0,
                0.5,
                &shown,
                150.0,
            );
            let shown = length(set.satin_spacing, 2);
            let comes = Some(usual.satin_spacing);
            measure(
                ui,
                said.spacing,
                &mut set.satin_spacing,
                comes,
                0.3..=1.0,
                0.05,
                &shown,
                150.0,
            );
        }
        Tool::Fill => {
            // Which way its rows run, and how far apart they are.
            let shown = format!("{}°", set.fill_angle.round() as i64);
            let comes = Some(usual.fill_angle);
            measure(
                ui,
                said.angle,
                &mut set.fill_angle,
                comes,
                -90.0..=90.0,
                5.0,
                &shown,
                130.0,
            );
            let shown = length(set.fill_spacing, 2);
            let comes = Some(usual.fill_spacing);
            measure(
                ui,
                said.spacing,
                &mut set.fill_spacing,
                comes,
                0.2..=0.8,
                0.05,
                &shown,
                150.0,
            );
        }
        Tool::Eraser => {
            // How wide it rubs out.
            let shown = length(set.eraser_size, 1);
            let comes = Some(usual.eraser_size);
            measure(
                ui,
                said.size,
                &mut set.eraser_size,
                comes,
                1.0..=40.0,
                0.5,
                &shown,
                170.0,
            );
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
            let comes = Some(usual.brush_size);
            measure(
                ui,
                said.size,
                &mut set.brush_size,
                comes,
                1.0..=40.0,
                0.5,
                &shown,
                130.0,
            );
            let shown = format!("{}%", set.brush_smoothness.round() as i64);
            measure(
                ui,
                said.smoothness,
                &mut set.brush_smoothness,
                Some(usual.brush_smoothness),
                0.0..=100.0,
                5.0,
                &shown,
                110.0,
            );
        }
        // The preset an eye is made as, where one is chosen.
        Tool::Eye => eye_preset(ui, set),
        Tool::Flower => flower_preset(ui, set),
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
                Some(usual.paint_size),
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
/// opens on those there are, over the bar; and with one, how long each
/// of its repeats is along the column and how far in from the sides
/// it's drawn (as suits the satin till they're set), and Flip, lit while
/// it's turned to point back along the column. A figure picked is as
/// long as suits it, again.
fn figure(ui: &mut Ui, set: &mut ToolSettings, unit: Unit) {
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
                    if ui.add(named).clicked() && each != set.satin_pattern {
                        set.satin_pattern = each;
                        set.satin_pattern_length = None;
                    }
                }
            });
    });
    if set.satin_pattern.is_none() {
        return;
    }
    let satin = set.satin();
    let mut size = satin.figure_length(set.satin_width);
    let was = size;
    let shown = said.setting(size, 1, unit);
    let suits = broidy_engine::model::SatinStitch {
        pattern_length: None,
        pattern_margin: None,
        ..satin.clone()
    };
    let comes = Some(suits.figure_length(set.satin_width));
    measure(ui, said.size, &mut size, comes, 1.0..=40.0, 0.1, &shown, FIGURE_SLIDER);
    if size != was {
        set.satin_pattern_length = Some(size);
    }
    let mut margin = satin.figure_margin(set.satin_width);
    let was = margin;
    let shown = said.setting(margin, 2, unit);
    let range = defaults::PATTERN_MARGIN_LEAST..=defaults::PATTERN_MARGIN_MOST;
    let comes = Some(suits.figure_margin(set.satin_width));
    measure(ui, said.margin, &mut margin, comes, range, 0.05, &shown, FIGURE_SLIDER);
    if margin != was {
        set.satin_pattern_margin = Some(margin);
    }
    if chip(ui, said.flip, set.satin_flip).clicked() {
        set.satin_flip = !set.satin_flip;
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
fn presets(ui: &mut Ui, rows: &mut Rows, set: &mut ToolSettings, unit: Unit) {
    let said = words();
    let picked = set.satin_preset();
    rows.row(ui, "presets", 8.0, |ui| {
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
    ui.add_space(2.0);
}

/// The Eye Generator's styles, side by side, each a tile with its eye
/// drawn over its name: the one it makes lit (a preset's, where one is
/// chosen). One pressed is made from then on, as it comes, with no
/// preset.
fn eye_styles(ui: &mut Ui, rows: &mut Rows, set: &mut ToolSettings) {
    let said = words();
    rows.row(ui, "styles", 6.0, |ui| {
        for (style, name) in EyeStyle::ALL.into_iter().zip(said.eye.styles) {
            let on = set.eye_style == style;
            if smart_pictures::tile(ui, Drawn::Style(style), name, on, EYE_STYLE_TILE, 1).clicked() {
                set.eye_style = style;
                set.eye_preset = None;
            }
        }
    });
    ui.add_space(2.0);
}

/// The preset the Eye Generator makes its eyes as: a button with its
/// eye drawn in it and its name, that opens them all over the bar,
/// each drawn over its name, six across. None, first, is the style's
/// eye as it comes. One picked has its style lit.
fn eye_preset(ui: &mut Ui, set: &mut ToolSettings) {
    let said = words();
    let colors = theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.label(
            egui::RichText::new(said.preset)
                .font(theme::regular(13.0))
                .color(colors.text_secondary),
        );
        let drawn = |preset: Option<EyePreset>, style| preset.map_or(Drawn::Style(style), Drawn::Preset);
        let shown = set.eye_preset.map_or(said.none, crate::eye_panel::preset_name);
        let which = drawn(set.eye_preset, set.eye_style);
        let chosen = smart_pictures::preset_button(ui, which, said.preset, shown, PRESET_BUTTON);
        egui::Popup::menu(&chosen)
            .align(egui::RectAlign::TOP_START)
            .gap(6.0)
            .show(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                let all: Vec<Option<EyePreset>> = std::iter::once(None).chain(EyePreset::ALL.map(Some)).collect();
                for row in all.chunks(EYE_PRESETS_ACROSS) {
                    ui.horizontal(|ui| {
                        for each in row {
                            let name = each.map_or(said.none, crate::eye_panel::preset_name);
                            let which = drawn(*each, set.eye_style);
                            let on = *each == set.eye_preset;
                            if smart_pictures::tile(ui, which, name, on, EYE_PRESET_TILE, 2).clicked() {
                                set.eye_preset = *each;
                                if let Some(preset) = each {
                                    set.eye_style = preset.style();
                                }
                            }
                        }
                    });
                }
            });
    });
}

/// The styles of flower the Flower Generator makes, over its preset: a
/// tile each, its flower drawn over its name; the one it's set to lit.
/// One pressed is made as it comes, with no preset.
fn flower_styles(ui: &mut Ui, rows: &mut Rows, set: &mut ToolSettings) {
    let said = words();
    rows.row(ui, "styles", 6.0, |ui| {
        for (style, name) in FlowerStyle::ALL.into_iter().zip(said.flower.styles) {
            let on = set.flower_style == style;
            if smart_pictures::tile(ui, Drawn::FlowerStyle(style), name, on, FLOWER_STYLE_TILE, 2).clicked() {
                set.flower_style = style;
                set.flower_preset = None;
            }
        }
    });
    ui.add_space(2.0);
}

/// The preset the Flower Generator makes its flowers as, as the eye's
/// is chosen: a button with its flower drawn in it, that opens them all,
/// each drawn over its name, four across, None first.
fn flower_preset(ui: &mut Ui, set: &mut ToolSettings) {
    let said = words();
    let colors = theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.label(
            egui::RichText::new(said.preset)
                .font(theme::regular(13.0))
                .color(colors.text_secondary),
        );
        let drawn = |preset: Option<FlowerPreset>, style| preset.map_or(Drawn::FlowerStyle(style), Drawn::FlowerPreset);
        let shown = set.flower_preset.map_or(said.none, crate::flower_panel::preset_name);
        let which = drawn(set.flower_preset, set.flower_style);
        let chosen = smart_pictures::preset_button(ui, which, said.preset, shown, PRESET_BUTTON);
        egui::Popup::menu(&chosen)
            .align(egui::RectAlign::TOP_START)
            .gap(6.0)
            .show(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                let all: Vec<Option<FlowerPreset>> = std::iter::once(None).chain(FlowerPreset::ALL.map(Some)).collect();
                for four in all.chunks(FLOWER_PRESETS_ACROSS) {
                    ui.horizontal(|ui| {
                        for each in four {
                            let name = each.map_or(said.none, crate::flower_panel::preset_name);
                            let which = drawn(*each, set.flower_style);
                            let on = *each == set.flower_preset;
                            if smart_pictures::tile(ui, which, name, on, EYE_PRESET_TILE, 2).clicked() {
                                set.flower_preset = *each;
                                if let Some(preset) = each {
                                    set.flower_style = preset.style();
                                }
                            }
                        }
                    });
                }
            });
    });
}

/// The paintbrush's styles, over how wide it is: a button each, with a
/// picture of a stroke in it.
fn styles(ui: &mut Ui, rows: &mut Rows, set: &mut ToolSettings) {
    let said = words();
    rows.row(ui, "styles", STYLES_APART, |ui| {
        for style in BrushStyle::ALL {
            if style_button(ui, style, said.brush_style(style), set.paint_style == style).clicked() {
                set.paint_style = style;
            }
        }
    });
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
/// `usual` is what it comes set to: marked on the slider, which is
/// caught there and put back there by two clicks (since 0.4.1).
#[allow(clippy::too_many_arguments)]
fn measure(
    ui: &mut Ui,
    name: &str,
    value: &mut f64,
    usual: Option<f64>,
    range: RangeInclusive<f64>,
    step: f64,
    shown: &str,
    slider: f32,
) {
    let colors = theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.label(
            egui::RichText::new(name)
                .font(theme::regular(13.0))
                .color(colors.text_secondary),
        );
        widgets::slider(ui, name, value, usual, range, step, slider, shown);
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
