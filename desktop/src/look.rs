//! How the cloth is looked at: what comes up from the eye in the foot.
//! The grid, a dot at each needle point, the jumps from one piece of
//! thread to the next, thread drawn as yarn or as a line, each object's
//! number in the sewing order; how thick thread is drawn, and where its
//! light is from; and what the design is previewed on: the color of the
//! cloth, and its weave.

use crate::canvas::NATURAL_CLOTH;
use crate::document::Document;
use crate::fabric::{self, Fabrics};
use crate::icons::{self, Icon};
use crate::settings::Look;
use crate::theme::{self, MEDIUM, SEMIBOLD, faded};
use crate::unit::Unit;
use crate::widgets;
use crate::words::words;
use broidy_engine::model::Color;
use broidy_engine::weave::Weave;
use eframe::egui::epaint::RectShape;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2,
    vec2,
};

/// What's asked for from the popover.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Asked {
    /// The grid, on the cloth or off it.
    Grid,
    /// The rulers along the work area, shown or hidden.
    Rulers,
    /// The cloth looked at another way.
    Look(Look),
    /// The color of the cloth, to choose another.
    FabricColor,
    /// Another weave to preview the design on; or none.
    Weave(Option<Weave>),
}

/// How wide the popover's rows are, and how tall each.
const ACROSS: f32 = 236.0;
const ROW: f32 = 30.0;
/// The room round what's in it.
const MARGIN: f32 = 8.0;
/// A weave's tile to choose it by, how far apart they are, how many
/// to a row, and how tall a tile's name is under it.
const TILE: f32 = 64.0;
const APART: f32 = 10.0;
const TO_A_ROW: usize = 4;
const NAME: f32 = 16.0;

/// The popover over the eye.
#[derive(Default)]
pub struct LookMenu {
    open: bool,
    /// The weaves are showing, in place of the rest.
    weaves: bool,
}

impl LookMenu {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The popover, while it's open: `button` opens and shuts it. Gives
    /// what's asked for in it.
    ///
    /// `rulers`: whether the rulers are shown along the work area,
    /// which is the app's to remember, as the look is; `unit`, what the
    /// thread's thickness is said in.
    pub fn show(
        &mut self,
        button: &Response,
        (look, rulers, unit): (Look, bool, Unit),
        document: &Document,
        fabrics: &mut Fabrics,
    ) -> Option<Asked> {
        if button.clicked() {
            self.open = !self.open;
            self.weaves = false;
        }
        if !self.open {
            return None;
        }
        let ctx = button.ctx.clone();
        let mut open = true;
        let mut asked = None;
        let frame = egui::Frame::popup(&ctx.global_style())
            .inner_margin(egui::Margin::same(MARGIN as i8))
            .corner_radius(theme::TILE);
        // (Each of its two faces is its own size: a popover keeps the
        // size it had, and would be set over the eye as if it still had
        // the other's.)
        let shown = egui::Popup::from_response(button)
            .id(egui::Id::unique(("look", self.weaves)))
            .open_bool(&mut open)
            .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
            .align(egui::RectAlign::TOP_START)
            .gap(8.0)
            .frame(frame)
            .show(|ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                asked = if self.weaves {
                    self.fabrics(ui, document, fabrics)
                } else {
                    self.options(ui, (look, rulers, unit), document, fabrics)
                };
            });
        let escaped = ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let away = shown.is_some_and(|shown| shown.response.clicked_elsewhere()) && !button.clicked();
        // (The color is chosen in a panel of its own.)
        if !open || away || escaped || asked == Some(Asked::FabricColor) {
            self.open = false;
        }
        asked
    }

    /// What there is to turn on and off, how thread is drawn, and what
    /// the design is previewed on.
    fn options(
        &mut self,
        ui: &mut Ui,
        (look, rulers, unit): (Look, bool, Unit),
        document: &Document,
        fabrics: &mut Fabrics,
    ) -> Option<Asked> {
        let colors = theme::palette(ui.ctx());
        let said = words();
        ui.set_width(ACROSS);
        let mut asked = None;
        if toggle(ui, Icon::Grid, said.grid, document.has_grid()).clicked() {
            asked = Some(Asked::Grid);
        }
        if toggle(ui, Icon::Rulers, said.rulers, rulers).clicked() {
            asked = Some(Asked::Rulers);
        }
        let turned = [
            (Icon::NeedlePoints, said.needle_points, look.needle_points, {
                let mut look = look;
                look.needle_points = !look.needle_points;
                look
            }),
            (Icon::Jumps, said.jump_stitches, look.jumps, {
                let mut look = look;
                look.jumps = !look.jumps;
                look
            }),
            (Icon::RealisticThread, said.realistic_thread, look.realistic_thread, {
                let mut look = look;
                look.realistic_thread = !look.realistic_thread;
                look
            }),
            (Icon::SewingOrder, said.sewing_order, look.sewing_order, {
                let mut look = look;
                look.sewing_order = !look.sewing_order;
                look
            }),
            (Icon::SewingArea, said.sewing_area, look.sewing_area, {
                let mut look = look;
                look.sewing_area = !look.sewing_area;
                look
            }),
            (Icon::Density, said.density_heatmap, look.density, {
                let mut look = look;
                look.density = !look.density;
                look
            }),
        ];
        for (icon, name, on, other) in turned {
            if toggle(ui, icon, name, on).clicked() {
                asked = Some(Asked::Look(other));
            }
        }
        // How thread is drawn: how thick, and lit from where.
        caption(ui, said.thread_look);
        if let Some(other) = thread(ui, look, unit) {
            asked = Some(Asked::Look(other));
        }
        // What it's previewed on: the cloth's color, and its weave.
        caption(ui, said.preview_on);

        let cloth = document.design.view.cloth.unwrap_or(NATURAL_CLOTH);
        let (row, response) = row(ui, said.fabric_color, None);
        let dab = Rect::from_center_size(pos2(row.right() - 20.0, row.center().y), Vec2::splat(20.0));
        if ui.is_rect_visible(row) {
            ui.painter().circle_filled(dab.center(), 10.0, paint(cloth));
            let edge = Stroke::new(1.0, faded(colors.text, 0.22));
            ui.painter().circle_stroke(dab.center(), 9.5, edge);
        }
        if response.clicked() {
            asked = Some(Asked::FabricColor);
        }

        let weave = document.design.view.weave;
        let (row, response) = row_valued(ui, said.preview_fabric, said.fabric(weave));
        let shown = Rect::from_center_size(pos2(row.right() - 20.0, row.center().y), Vec2::splat(22.0));
        if ui.is_rect_visible(row) {
            tile(ui, shown, weave, cloth, fabrics, 6, false);
        }
        if response.clicked() {
            self.weaves = true;
        }
        asked
    }

    /// The weaves there are to preview a design on, each a tile in the
    /// cloth's color: the one it's on ringed. The first is none of
    /// them: the cloth's color, flat.
    fn fabrics(&mut self, ui: &mut Ui, document: &Document, fabrics: &mut Fabrics) -> Option<Asked> {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let across = TO_A_ROW as f32 * TILE + (TO_A_ROW as f32 - 1.0) * APART + 2.0 * MARGIN;
        ui.set_width(across);
        let (head, _) = ui.allocate_exact_size(vec2(across, 28.0), Sense::hover());
        let back = Rect::from_center_size(head.left_center() + vec2(14.0, 0.0), Vec2::splat(24.0));
        let mut leaving = ui.new_child(egui::UiBuilder::new().max_rect(back));
        if widgets::icon_button(&mut leaving, Icon::Back, said.back, 24.0).clicked() {
            self.weaves = false;
        }
        let at = head.left_center() + vec2(34.0, 0.0);
        let font = theme::font(13.0, SEMIBOLD);
        widgets::words_at(ui, at, Align2::LEFT_CENTER, said.preview_fabric, font, colors.text);
        ui.add_space(10.0);

        let cloth = document.design.view.cloth.unwrap_or(NATURAL_CLOTH);
        let on = document.design.view.weave;
        let all: Vec<Option<Weave>> = std::iter::once(None).chain(Weave::ALL.into_iter().map(Some)).collect();
        let rows = all.len().div_ceil(TO_A_ROW);
        let tall = rows as f32 * (TILE + NAME) + (rows as f32 - 1.0) * APART;
        let (room, _) = ui.allocate_exact_size(vec2(across, tall), Sense::hover());
        let mut asked = None;
        for (i, weave) in all.into_iter().enumerate() {
            let (along, down) = ((i % TO_A_ROW) as f32, (i / TO_A_ROW) as f32);
            let corner = room.min + vec2(MARGIN + along * (TILE + APART), down * (TILE + NAME + APART));
            let cell = Rect::from_min_size(corner, vec2(TILE, TILE + NAME));
            let name = said.fabric(weave);
            let chosen = weave == on;
            let response = ui.interact(cell, egui::Id::unique(("fabric", i)), Sense::click());
            response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, chosen, name));
            if !ui.is_rect_visible(cell) {
                continue;
            }
            let picture = Rect::from_min_size(cell.min, Vec2::splat(TILE));
            tile(ui, picture, weave, cloth, fabrics, 10, chosen);
            if response.hovered() && !chosen {
                let edge = Stroke::new(1.5, faded(colors.text, 0.45));
                ui.painter()
                    .rect_stroke(picture, CornerRadius::same(10), edge, StrokeKind::Inside);
            }
            if response.has_focus() {
                let ring = Stroke::new(2.0, colors.accent);
                ui.painter()
                    .rect_stroke(picture.expand(2.0), CornerRadius::same(12), ring, StrokeKind::Outside);
            }
            let ink = if chosen { colors.text } else { colors.text_secondary };
            let words = widgets::fitted(ui, name, theme::font(10.0, MEDIUM), ink, TILE);
            let at = pos2(cell.center().x - words.size().x / 2.0, picture.bottom() + 3.0);
            ui.painter().galley(at, words, ink);
            if response.clicked() {
                asked = Some(Asked::Weave(weave));
            }
        }
        ui.add_space(MARGIN - 4.0);
        asked
    }
}

/// A line across, and under it the name of what follows, small.
fn caption(ui: &mut Ui, name: &str) {
    let colors = theme::palette(ui.ctx());
    ui.add_space(6.0);
    let (line, _) = ui.allocate_exact_size(vec2(ACROSS, 1.0), Sense::hover());
    ui.painter()
        .hline(line.x_range(), line.center().y, Stroke::new(1.0, colors.divider));
    ui.add_space(8.0);
    let (caption, _) = ui.allocate_exact_size(vec2(ACROSS, 18.0), Sense::hover());
    let at = caption.left_center() + vec2(8.0, 0.0);
    let font = theme::font(11.0, MEDIUM);
    widgets::words_at(ui, at, Align2::LEFT_CENTER, name, font, colors.text_secondary);
    ui.add_space(2.0);
}

/// How thick thread is drawn, its name with what it's at over a
/// slider; and where its light comes from, of nine. Gives the look with
/// either set otherwise.
fn thread(ui: &mut Ui, look: Look, unit: Unit) -> Option<Look> {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let mut asked = None;
    let shown = said.setting(look.thickness_mm(), 2, unit);
    let (head, _) = ui.allocate_exact_size(vec2(ACROSS, 22.0), Sense::hover());
    if ui.is_rect_visible(head) {
        let at = head.left_center() + vec2(8.0, 0.0);
        let name = theme::regular(13.0);
        widgets::words_at(ui, at, Align2::LEFT_CENTER, said.thread_thickness, name, colors.text);
        let at = head.right_center() - vec2(8.0, 0.0);
        let figure = theme::regular(12.0);
        widgets::words_at(ui, at, Align2::RIGHT_CENTER, &shown, figure, colors.text_secondary);
    }
    let (room, _) = ui.allocate_exact_size(vec2(ACROSS, 24.0), Sense::hover());
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(room.shrink2(vec2(6.0, 0.0))));
    if let Some(other) = thickness(&mut inside, look, &shown, ACROSS - 12.0) {
        asked = Some(other);
    }
    // Where the light is from: its name, with the one it's from under
    // it, and the nine at the right.
    let (row, _) = ui.allocate_exact_size(vec2(ACROSS, 3.0 * widgets::LIGHT_APART + 6.0), Sense::hover());
    if ui.is_rect_visible(row) {
        let at = row.left_center() + vec2(8.0, -8.0);
        let name = theme::regular(13.0);
        widgets::words_at(ui, at, Align2::LEFT_CENTER, said.thread_light, name, colors.text);
        let at = row.left_center() + vec2(8.0, 9.0);
        let from = said.lights[look.light.index()];
        let figure = theme::regular(12.0);
        widgets::words_at(ui, at, Align2::LEFT_CENTER, from, figure, colors.text_secondary);
    }
    let middle = pos2(row.right() - 8.0 - 1.5 * widgets::LIGHT_APART, row.center().y);
    if let Some(light) = widgets::lights(ui, middle, look.light) {
        asked = Some(Look { light, ..look });
    }
    asked
}

/// The slider thread's thickness is set by, `wide`: gives the look
/// with it set otherwise. `shown` is what it's at, in words.
pub(crate) fn thickness(ui: &mut Ui, look: Look, shown: &str, wide: f32) -> Option<Look> {
    let said = words();
    let (thinnest, thickest) = Look::THICKNESSES;
    let range = f64::from(thinnest) / 100.0..=f64::from(thickest) / 100.0;
    let step = f64::from(Look::THICKNESS_STEP) / 100.0;
    let mut mm = look.thickness_mm();
    let usual = Some(Look::default().thickness_mm());
    let slider = widgets::slider(ui, said.thread_thickness, &mut mm, usual, range, step, wide, shown);
    let mut other = look;
    other.set_thickness(mm);
    (slider.changed() && other != look).then_some(other)
}

fn paint(color: Color) -> Color32 {
    Color32::from_rgb(color.r, color.g, color.b)
}

/// A weave as it looks in a cloth's color: one repeat of it, larger than
/// life, to tell one from another by. None: the color, with a line
/// across it. The one the design is on is `ringed`.
fn tile(ui: &Ui, rect: Rect, weave: Option<Weave>, cloth: Color, fabrics: &mut Fabrics, corner: u8, ringed: bool) {
    let colors = theme::palette(ui.ctx());
    let corners = CornerRadius::same(corner);
    ui.painter().rect_filled(rect, corners, paint(cloth));
    match weave {
        Some(weave) => {
            if let Some(picture) = fabrics.tile(ui.ctx(), weave, cloth, fabric::CHOICE) {
                let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
                ui.painter()
                    .add(RectShape::filled(rect, corners, Color32::WHITE).with_texture(picture, whole));
            }
        }
        None => {
            let across = [
                rect.min + vec2(rect.width() * 0.12, rect.height() * 0.88),
                rect.min + vec2(rect.width() * 0.88, rect.height() * 0.12),
            ];
            ui.painter()
                .line_segment(across, Stroke::new(1.5, theme::hex(0xD93025)));
        }
    }
    let edge = if ringed {
        Stroke::new(2.5, colors.accent)
    } else {
        Stroke::new(1.0, faded(colors.text, 0.22))
    };
    ui.painter().rect_stroke(rect, corners, edge, StrokeKind::Inside);
}

/// A row to press: its name on the left, with an icon before it or none.
/// What's on its right is the caller's to draw.
fn row(ui: &mut Ui, name: &str, icon: Option<(Icon, Color32)>) -> (Rect, Response) {
    let (rect, response) = row_drawn(ui, name, icon);
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, name));
    (rect, response)
}

/// A row to press that says what it's set to.
fn row_valued(ui: &mut Ui, name: &str, value: &str) -> (Rect, Response) {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = row_drawn(ui, name, None);
    response.widget_info(|| {
        let mut said = WidgetInfo::labeled(egui::Role::Button, true, name);
        said.current_text_value = Some(value.to_string());
        said
    });
    if ui.is_rect_visible(rect) {
        let at = rect.right_center() - vec2(38.0, 0.0);
        let font = theme::regular(12.0);
        widgets::words_at(ui, at, Align2::RIGHT_CENTER, value, font, colors.text_secondary);
    }
    (rect, response)
}

fn row_drawn(ui: &mut Ui, name: &str, icon: Option<(Icon, Color32)>) -> (Rect, Response) {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(ACROSS, ROW), Sense::click());
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(7);
        let ground = if response.is_pointer_button_down_on() {
            colors.pressed_fill()
        } else if response.hovered() || response.has_focus() {
            colors.quiet_fill()
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, corners, ground);
        if response.has_focus() {
            let ring = Stroke::new(2.0, colors.accent);
            ui.painter().rect_stroke(rect, corners, ring, StrokeKind::Inside);
        }
        let mut at = rect.left_center() + vec2(8.0, 0.0);
        if let Some((icon, ink)) = icon {
            let picture = Rect::from_center_size(at + vec2(8.0, 0.0), Vec2::splat(16.0));
            icons::paint(ui.painter(), icon, picture, ink);
            at.x += 26.0;
        }
        widgets::words_at(ui, at, Align2::LEFT_CENTER, name, theme::regular(13.0), colors.text);
    }
    (rect, response)
}

/// A row that turns something on and off: its icon and its name, in the
/// accent with a check after them while it's on.
fn toggle(ui: &mut Ui, icon: Icon, name: &str, on: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let ink = if on { colors.accent } else { colors.icon() };
    let (rect, response) = row_drawn(ui, name, Some((icon, ink)));
    response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, on, name));
    if on && ui.is_rect_visible(rect) {
        let check = Rect::from_center_size(pos2(rect.right() - 20.0, rect.center().y), Vec2::splat(14.0));
        icons::paint(ui.painter(), Icon::Check, check, colors.accent);
    }
    response
}
