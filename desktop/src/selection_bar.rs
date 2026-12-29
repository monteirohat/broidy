//! The bar under the cloth while the arrow has something picked: what
//! can be done to it. And, with Nodes in hand, what's done to the node
//! picked of the outline whose nodes show.

use crate::canvas::Canvas;
use crate::document::Document;
use crate::icons::Icon;
use crate::settings_bar;
use crate::sides::SidesPopover;
use crate::theme::{self, MEDIUM, SEMIBOLD, faded};
use crate::tools::Tool;
use crate::unit::Unit;
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::{Corner, Point};
use broidy_engine::model::ObjectId;
use eframe::egui::{self, Align2, CornerRadius, Margin, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo, pos2, vec2};

/// What the area of this bar under the cloth goes by: what's in it is
/// told by that, where the screen is listed for a teacher.
pub(crate) const AREA: &str = "selection-bar";

/// How far the bar keeps from the foot of the work area.
const FROM_EDGE: f32 = 16.0;
/// One of its buttons, across.
const BUTTON: f32 = 30.0;
/// The room the angle is shown in.
const ANGLE: Vec2 = vec2(52.0, 26.0);
/// How wide the slider an angle is set by is, and the room either side
/// of it for how far it goes.
const SLIDER: f32 = 220.0;
const ENDS: f32 = 40.0;

/// The keys that make one group of what's picked, and let it out of
/// its groups.
pub(crate) const GROUP: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::G);
pub(crate) const UNGROUP: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT), egui::Key::G);

/// The bar, and what's open of it.
#[derive(Default)]
pub(crate) struct SelectionBar {
    /// The slider the angle is set by is showing.
    setting_angle: bool,
    /// An angle is being tried out with it: not yet a change to go back
    /// over.
    turning: bool,
    /// The corners of what's picked are being taken off: how far and
    /// which way are showing, and what's set there is tried out on the
    /// cloth, not yet a change to go back over.
    rounding: bool,
    /// How far back from each corner, mm, and which way.
    radius: f64,
    corner: Corner,
    /// What was picked as that began: with anything else picked, it's
    /// over.
    rounding_of: Vec<ObjectId>,
    /// Which corners: where those picked with Nodes in hand were as it
    /// began; none, and it's every corner.
    rounding_at: Vec<Point>,
    /// It was begun in the Nodes tool's bar, not the arrow's.
    rounding_nodes: bool,
    /// The sides of the polygons picked and the points of the stars,
    /// where they're being set.
    sides: SidesPopover,
}

/// The three ways a corner is taken off, as they're offered.
const CORNERS: [Corner; 3] = [Corner::Round, Corner::Inverted, Corner::Chamfer];

/// Whether there's a bar to show: the arrow in hand, with something
/// picked, an object or a picture laid on the cloth to draw over; or
/// Nodes in hand, with the nodes of what's picked showing.
pub(crate) fn has(tool: Tool, canvas: &Canvas, document: &Document) -> bool {
    match tool {
        Tool::Select => document.has_picked(),
        Tool::Nodes => canvas.shows_nodes(),
        _ => false,
    }
}

/// How far something is turned, in whole degrees, as it's shown.
fn degrees(angle: f64) -> String {
    format!("{}°", angle.round() as i64)
}

impl SelectionBar {
    /// The Nodes tool's bar. Split: a point the outline goes smoothly
    /// through (a ball), made a corner (a square), its handles each
    /// their own way; it waits while no such node is picked. Round
    /// Corners: the corners whose nodes are picked taken off, and no
    /// others; with no node picked, every corner, as the arrow's bar
    /// has it. It waits where no node picked is a corner.
    fn nodes_buttons(&mut self, ui: &mut Ui, canvas: &mut Canvas, document: &mut Document, unit: Unit) {
        let can = canvas.can_split_node();
        if widgets::icon_button_when(ui, Icon::Split, words().split, BUTTON, can).clicked() {
            canvas.split_node();
        }
        // (While it's open, the corners it was opened on: taken off, the
        // nodes picked are others.)
        let at = match self.rounding {
            true => Some(self.rounding_at.clone()),
            false => canvas.corners_picked(document),
        };
        self.round_corners(ui, document, unit, at, true);
    }

    /// Round Corners, and what's open of it: of the corners at `at`
    /// alone, or of all, with none said. It waits where nothing picked
    /// has one there (`at` none: nothing at all) to take off.
    fn round_corners(&mut self, ui: &mut Ui, document: &mut Document, unit: Unit, at: Option<Vec<Point>>, nodes: bool) {
        let cornered = (at.as_ref()).is_some_and(|at| document.corner_reach_at(Corner::Round, at).is_some());
        let round = widgets::icon_button_chosen_when(
            ui,
            Icon::RoundCorners,
            words().round_corners,
            BUTTON,
            self.rounding,
            cornered,
        );
        if round.clicked() {
            if self.rounding {
                self.shut_corners(document);
            } else {
                self.shut_angle(document);
                self.sides.shut(document);
                self.rounding = true;
                self.radius = 0.0;
                self.rounding_of = document.selection().to_vec();
                self.rounding_at = at.unwrap_or_default();
                self.rounding_nodes = nodes;
            }
        }
        if self.rounding && cornered && self.rounding_of == document.selection() {
            self.corners(&round, document, unit);
        } else {
            self.shut_corners(document);
        }
    }

    /// Shows the bar over the foot of the work area (`view`), and does
    /// what's asked for in it to what's picked.
    pub(crate) fn show(
        &mut self,
        ctx: &egui::Context,
        view: Rect,
        tool: Tool,
        canvas: &mut Canvas,
        document: &mut Document,
        unit: Unit,
    ) {
        if !has(tool, canvas, document) || !view.is_positive() {
            self.shut(document);
            return;
        }
        // (What was open of the other tool's bar isn't any more.)
        if tool == Tool::Nodes {
            self.shut_angle(document);
            self.sides.shut(document);
        }
        if self.rounding && self.rounding_nodes != (tool == Tool::Nodes) {
            self.shut_corners(document);
        }
        let colors = theme::palette(ctx);
        let frame = settings_bar::frame(colors).inner_margin(Margin::symmetric(10, 6));
        egui::Area::new(egui::Id::unique(AREA))
            .order(egui::Order::Middle)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(pos2(view.center().x, view.bottom() - FROM_EDGE))
            .constrain_to(view)
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if tool == Tool::Nodes {
                            self.nodes_buttons(ui, canvas, document, unit);
                        } else {
                            self.buttons(ui, document, unit);
                        }
                    });
                });
            });
    }

    /// Escape shuts the slider the angle is set by, or what the corners
    /// are taken off by, or sides and points are set by, where it's
    /// open. (To be heard before the cloth
    /// is: there, Escape lets go of what's picked.)
    pub(crate) fn hear(&mut self, ctx: &egui::Context, document: &mut Document) {
        let escaped = |input: &mut egui::InputState| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
        if (self.setting_angle || self.rounding || self.sides.is_open()) && ctx.input_mut(escaped) {
            self.shut(document);
        }
    }

    /// Nothing of the bar is open any more; an angle that was being
    /// tried out is the one kept, and so are corners.
    pub(crate) fn shut(&mut self, document: &mut Document) {
        self.shut_angle(document);
        self.shut_corners(document);
        self.sides.shut(document);
    }

    fn shut_angle(&mut self, document: &mut Document) {
        self.setting_angle = false;
        if std::mem::take(&mut self.turning) {
            document.settle();
        }
    }

    /// The corners are as far off as they were set: one change, where
    /// that's any way off at all. The way they were taken off is the
    /// way the next are, to begin with.
    fn shut_corners(&mut self, document: &mut Document) {
        if std::mem::take(&mut self.rounding) {
            document.settle();
        }
        self.radius = 0.0;
        self.rounding_of.clear();
        self.rounding_at.clear();
    }

    fn buttons(&mut self, ui: &mut Ui, document: &mut Document, unit: Unit) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let divider = |ui: &mut Ui| {
            ui.add_space(2.0);
            widgets::rule(ui, 22.0);
            ui.add_space(2.0);
        };
        // The corners of what's picked, taken off: every one. It waits
        // where nothing picked has one (a circle, lettering, what's
        // locked).
        self.round_corners(ui, document, unit, Some(Vec::new()), false);
        // A polygon's sides and a star's points, set after it's drawn:
        // it waits where nothing picked is either (what's had a point
        // moved or been stretched one way is an outline and no more).
        let regulars = document.regulars();
        let sides = widgets::icon_button_chosen_when(
            ui,
            Icon::SidesAndPoints,
            said.sides_and_points,
            BUTTON,
            self.sides.is_open(),
            !regulars.is_empty(),
        );
        if sides.clicked() {
            if !self.sides.is_open() {
                self.shut_angle(document);
                self.shut_corners(document);
            }
            self.sides.toggle(document);
        }
        (self.sides).show(&sides, egui::RectAlign::TOP, "selection-sides", &regulars, document);
        divider(ui);
        if widgets::icon_button(ui, Icon::Copy, said.copy, BUTTON).clicked() {
            document.copy_selection();
        }
        // A locked object can only be copied.
        let can = document.can_change_selection();
        if widgets::icon_button_when(ui, Icon::CenterInHoop, said.center_in_hoop, BUTTON, can).clicked() {
            document.center_selection();
        }
        // One way alone: left to right, then top to bottom.
        for (icon, name, across) in [
            (Icon::CenterAcrossHoop, said.center_across_hoop, true),
            (Icon::CenterDownHoop, said.center_down_hoop, false),
        ] {
            if widgets::icon_button_when(ui, icon, name, BUTTON, can).clicked() {
                document.center_selection_along(across);
            }
        }
        divider(ui);
        // What's picked made one group, picked, moved and turned as one
        // from then on; and let out of the groups it's in.
        let group = format!("{} ({})", said.group, ui.ctx().format_shortcut(&GROUP));
        if widgets::icon_button_when(ui, Icon::Group, &group, BUTTON, document.can_group()).clicked() {
            document.group_picked(said.a_group);
        }
        let ungroup = format!("{} ({})", said.ungroup, ui.ctx().format_shortcut(&UNGROUP));
        if widgets::icon_button_when(ui, Icon::Ungroup, &ungroup, BUTTON, document.can_ungroup()).clicked() {
            document.ungroup_picked();
        }
        divider(ui);
        if widgets::icon_button_when(ui, Icon::FlipHorizontal, said.flip_horizontal, BUTTON, can).clicked() {
            document.flip_selection(true);
        }
        if widgets::icon_button_when(ui, Icon::FlipVertical, said.flip_vertical, BUTTON, can).clicked() {
            document.flip_selection(false);
        }
        divider(ui);
        if widgets::icon_button_when(ui, Icon::TurnLeft, said.turn_left, BUTTON, can).clicked() {
            document.turn_selection(-90.0);
        }
        if widgets::icon_button_when(ui, Icon::TurnRight, said.turn_right, BUTTON, can).clicked() {
            document.turn_selection(90.0);
        }
        let turned = document.selection_angle().unwrap_or(0.0);
        let field = angle_field(ui, &degrees(turned), can, self.setting_angle);
        if field.clicked() {
            self.setting_angle = !self.setting_angle;
            self.shut_corners(document);
        }
        if self.setting_angle && can {
            self.angle_slider(&field, document);
        } else {
            self.shut_angle(document);
        }
        divider(ui);
        if widgets::icon_button_tinted(ui, Icon::Delete, said.delete, BUTTON, colors.error, can).clicked() {
            document.delete_selection();
        }
    }

    /// The slider that turns what's picked, in a popover over the angle:
    /// to the right the way a clock's hands go, to the left the other
    /// way. However far it's dragged, it's one change to go back over.
    fn angle_slider(&mut self, field: &Response, document: &mut Document) {
        let ctx = field.ctx.clone();
        let colors = theme::palette(&ctx);
        let said = words();
        let mut open = true;
        let frame = egui::Frame::popup(&ctx.global_style())
            .inner_margin(Margin::same(16))
            .corner_radius(theme::TILE);
        let shown = egui::Popup::from_response(field)
            .id(egui::Id::unique("selection-angle"))
            .open_bool(&mut open)
            .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
            .align(egui::RectAlign::TOP)
            .gap(14.0)
            .frame(frame)
            .show(|ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 8.0);
                // A whole number of degrees.
                let mut angle = document.selection_angle().unwrap_or(0.0).round();
                let set_to = degrees(angle);
                let across = ENDS + SLIDER + ENDS;
                let (title, _) = ui.allocate_exact_size(vec2(across, 22.0), Sense::hover());
                widgets::words_at(
                    ui,
                    title.center(),
                    Align2::CENTER_CENTER,
                    &set_to,
                    theme::font(17.0, SEMIBOLD),
                    colors.text,
                );
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let end = |ui: &mut Ui, words: &str| {
                        let (room, _) = ui.allocate_exact_size(vec2(ENDS, 22.0), Sense::hover());
                        widgets::words_at(
                            ui,
                            room.center(),
                            Align2::CENTER_CENTER,
                            words,
                            theme::regular(11.0),
                            colors.text_secondary,
                        );
                    };
                    end(ui, "-180°");
                    // (What's drawn comes not turned at all.)
                    let usual = Some(0.0);
                    let slider =
                        widgets::slider(ui, said.angle, &mut angle, usual, -180.0..=180.0, 1.0, SLIDER, &set_to);
                    end(ui, "180°");
                    if slider.changed() {
                        // From what it was at first each time, so nothing drifts.
                        document.turn_selection_to(angle);
                        self.turning = true;
                    }
                    if self.turning && !slider.is_pointer_button_down_on() && !slider.dragged() {
                        self.turning = false;
                        document.settle();
                    }
                });
            });
        let away = shown.is_some_and(|shown| shown.response.clicked_elsewhere()) && !field.clicked();
        if !open || away {
            self.shut_angle(document);
        }
    }

    /// How far the corners of what's picked are taken off, and which
    /// way, in a popover over the button: a slider from none to as far
    /// as any of them can go, and under it the three ways. What's set
    /// is seen on the cloth as it's set, each time from the outlines
    /// as they were; and it's one change to go back over, once the
    /// popover is shut.
    fn corners(&mut self, button: &Response, document: &mut Document, unit: Unit) {
        let ctx = button.ctx.clone();
        let colors = theme::palette(&ctx);
        let said = words();
        // (Gone back over while it shows: nothing's off any more.)
        if self.radius > 0.0 && !document.trying() {
            self.radius = 0.0;
        }
        let mut open = true;
        let frame = egui::Frame::popup(&ctx.global_style())
            .inner_margin(Margin::same(16))
            .corner_radius(theme::TILE);
        let shown = egui::Popup::from_response(button)
            .id(egui::Id::unique("selection-corners"))
            .open_bool(&mut open)
            .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
            .align(egui::RectAlign::TOP)
            .gap(14.0)
            .frame(frame)
            .show(|ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 8.0);
                let across = ENDS + SLIDER + ENDS;
                // As far as any corner can go this way, to the tenth
                // of a millimetre over it.
                let at = &self.rounding_at;
                let most = |kind: Corner| {
                    let reach = document.corner_reach_at(kind, at).unwrap_or(0.0);
                    ((reach * 10.0 - 1e-6).ceil() / 10.0).max(0.1)
                };
                let mut radius = self.radius.min(most(self.corner));
                let set_to = said.setting(radius, 1, unit);
                let (title, _) = ui.allocate_exact_size(vec2(across, 22.0), Sense::hover());
                widgets::words_at(
                    ui,
                    title.center(),
                    Align2::CENTER_CENTER,
                    &set_to,
                    theme::font(17.0, SEMIBOLD),
                    colors.text,
                );
                let mut changed = false;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let end = |ui: &mut Ui, words: &str| {
                        let (room, _) = ui.allocate_exact_size(vec2(ENDS, 22.0), Sense::hover());
                        widgets::words_at(
                            ui,
                            room.center(),
                            Align2::CENTER_CENTER,
                            words,
                            theme::regular(11.0),
                            colors.text_secondary,
                        );
                    };
                    let far = most(self.corner);
                    end(ui, "0");
                    let name = said.corner_radius;
                    // (Corners come as they are, with nothing taken off.)
                    let usual = Some(0.0);
                    let slider = widgets::slider(ui, name, &mut radius, usual, 0.0..=far, 0.1, SLIDER, &set_to);
                    end(ui, &said.figure(unit.of(far), unit.places()));
                    changed |= slider.changed();
                });
                // Round, bitten out, or cut straight across.
                let mut chosen = CORNERS.iter().position(|kind| *kind == self.corner).unwrap_or(0);
                if widgets::segmented(ui, "corner-kind", &said.corner_kinds, &mut chosen, across) {
                    self.corner = CORNERS[chosen];
                    radius = radius.min(most(self.corner));
                    changed = true;
                }
                if changed {
                    self.radius = radius;
                    document.round_selection_at(self.radius, self.corner, &self.rounding_at);
                }
            });
        let away = shown.is_some_and(|shown| shown.response.clicked_elsewhere()) && !button.clicked();
        if !open || away {
            self.shut_corners(document);
        }
    }
}

/// How far what's picked is turned, as a field: pressed, it opens the
/// slider it's set by.
fn angle_field(ui: &mut Ui, shown: &str, enabled: bool, open: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(ANGLE.x + 4.0, BUTTON), sense);
    let label = format!("{}: {shown}", said.angle);
    response.widget_info(move || WidgetInfo::labeled(Role::Button, enabled, &label));
    if ui.is_rect_visible(rect) {
        let field = Rect::from_center_size(rect.center(), ANGLE);
        let fill = if open {
            colors.accent_wash()
        } else if enabled && (response.hovered() || response.has_focus()) {
            colors.pressed_fill()
        } else {
            colors.quiet_fill()
        };
        ui.painter().rect_filled(field, CornerRadius::same(8), fill);
        let ink = if open { colors.accent } else { colors.text };
        let ink = if enabled { ink } else { faded(ink, 0.35) };
        widgets::words_at(
            ui,
            field.center(),
            Align2::CENTER_CENTER,
            shown,
            theme::font(13.0, MEDIUM),
            ink,
        );
    }
    response.on_hover_text(said.angle)
}
