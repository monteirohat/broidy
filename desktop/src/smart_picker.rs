//! Smart Objects: the generators, behind one button in the tools' bar,
//! itself behind Shapes in one column (since 0.3.16).
//! Its button opens their list beside it, each with its picture, its
//! name and, under it, what it makes; one chosen is the tool in hand.
//! The Eye Generator and the Flower Generator are the ones there are:
//! each other is put in the list once it's made.

use crate::icons::{self, Icon};
use crate::theme::{self, SEMIBOLD};
use crate::tools::Tool;
use crate::widgets;
use crate::words::words;
use eframe::egui::{
    self, Align, Align2, CornerRadius, Key, Layout, Modifiers, Rect, Response, Role, Sense, Stroke, Ui, UiBuilder,
    WidgetInfo, pos2, vec2,
};

/// The generators, in the list's order.
pub const GENERATORS: [Tool; 2] = [Tool::Eye, Tool::Flower];

/// How wide the list is, the room round it and between its parts, and
/// how tall a generator's row is.
const WIDE: f32 = 300.0;
const MARGIN: f32 = 14.0;
const BETWEEN: f32 = 10.0;
const ROW: f32 = 52.0;
/// The square a generator's picture is drawn on, and the picture.
const SQUARE: f32 = 40.0;
const PICTURE: f32 = 20.0;

/// What's said of a generator in the list: its name, and what it makes.
fn said(tool: Tool) -> (&'static str, &'static str) {
    let said = words();
    match tool {
        Tool::Eye => (said.eye.tool, said.eye.makes),
        Tool::Flower => (said.flower.tool, said.flower.makes),
        _ => (tool.name(), ""),
    }
}

/// The list of the generators, beside the button of Smart Objects.
#[derive(Default)]
pub struct SmartPicker {
    open: bool,
    /// Asked for as Smart Objects was taken from behind Shapes: it
    /// opens, as on a press of its button, the next time that's shown.
    asked: bool,
}

impl SmartPicker {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens it the next time its button is shown, as a press on that
    /// does.
    pub fn ask(&mut self) {
        self.asked = true;
    }

    /// Puts it away, and what was asked: its button isn't shown (Shapes
    /// shows in its place), or what's behind that is offered.
    pub fn shut(&mut self) {
        self.open = false;
        self.asked = false;
    }

    /// The list, opened or put away by a press of its button, shown
    /// while it's open: the generator chosen in it, if one was. Escape,
    /// the button again or a press anywhere else puts it away.
    pub fn show(&mut self, button: &Response) -> Option<Tool> {
        if button.clicked() || std::mem::take(&mut self.asked) {
            self.open = !self.open;
        }
        if !self.open {
            return None;
        }
        let ctx = button.ctx.clone();
        if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
            self.open = false;
            return None;
        }
        let mut chosen = None;
        let frame = egui::Frame::popup(&ctx.global_style())
            .inner_margin(egui::Margin::same(MARGIN as i8))
            .corner_radius(theme::TILE);
        let shown = egui::Popup::from_response(button)
            .open(true)
            .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
            .align(egui::RectAlign::RIGHT_START)
            .gap(8.0)
            .frame(frame)
            .show(|ui| chosen = contents(ui));
        let away = shown.is_some_and(|shown| shown.response.clicked_elsewhere()) && !button.clicked();
        if away || chosen.is_some() {
            self.open = false;
        }
        chosen
    }
}

/// The list's title, a line, and a row for each generator.
fn contents(ui: &mut Ui) -> Option<Tool> {
    let colors = theme::palette(ui.ctx());
    let mut chosen = None;
    ui.set_width(WIDE);
    ui.spacing_mut().item_spacing = vec2(0.0, BETWEEN);

    let (title, _) = ui.allocate_exact_size(vec2(WIDE, 22.0), Sense::hover());
    let mark = Rect::from_center_size(title.left_center() + vec2(9.0, 0.0), egui::Vec2::splat(18.0));
    icons::paint(ui.painter(), Icon::SmartObjects, mark, colors.icon());
    let font = theme::font(15.0, SEMIBOLD);
    let at = title.left_center() + vec2(28.0, 0.0);
    widgets::words_at(
        ui,
        at,
        Align2::LEFT_CENTER,
        words().eye.smart_objects,
        font,
        colors.text,
    );

    let (line, _) = ui.allocate_exact_size(vec2(WIDE, 1.0), Sense::hover());
    ui.painter()
        .hline(line.x_range(), line.center().y, Stroke::new(1.0, colors.divider));

    ui.spacing_mut().item_spacing.y = 4.0;
    for tool in GENERATORS {
        let (name, makes) = said(tool);
        let (row, response) = ui.allocate_exact_size(vec2(WIDE, ROW), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        let round = CornerRadius::same(10);
        if response.is_pointer_button_down_on() {
            ui.painter().rect_filled(row, round, colors.pressed_fill());
        } else if response.hovered() || response.has_focus() {
            ui.painter().rect_filled(row, round, colors.quiet_fill());
        }
        if response.has_focus() {
            let ring = Stroke::new(2.0, colors.accent);
            ui.painter().rect_stroke(row, round, ring, egui::StrokeKind::Inside);
        }
        // Its picture on a square of its own.
        let square = Rect::from_min_size(
            pos2(row.left() + 6.0, row.center().y - SQUARE / 2.0),
            egui::Vec2::splat(SQUARE),
        );
        ui.painter()
            .rect_filled(square, CornerRadius::same(9), colors.quiet_fill());
        let picture = Rect::from_center_size(square.center(), egui::Vec2::splat(PICTURE));
        icons::paint(ui.painter(), tool.icon(), picture, colors.icon());
        // Its name, and under it what it makes, in a line each.
        let left = square.right() + 12.0;
        let font = theme::font(14.0, SEMIBOLD);
        widgets::words_at(
            ui,
            pos2(left, row.center().y - 1.0),
            Align2::LEFT_BOTTOM,
            name,
            font,
            colors.text,
        );
        let under = Rect::from_min_max(
            pos2(left, row.center().y + 1.0),
            pos2(row.right() - 8.0, row.center().y + 19.0),
        );
        let mut beneath = ui.new_child(
            UiBuilder::new()
                .max_rect(under)
                .layout(Layout::left_to_right(Align::Min)),
        );
        let words = egui::RichText::new(makes)
            .font(theme::regular(12.5))
            .color(colors.text_secondary);
        beneath.add(egui::Label::new(words).selectable(false).truncate());
        if response.clicked() {
            chosen = Some(tool);
        }
        response.on_hover_text(tool.hint());
    }
    chosen
}
