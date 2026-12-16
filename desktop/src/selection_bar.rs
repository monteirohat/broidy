//! The bar under the cloth while the arrow has something picked: what
//! can be done to it. And, with Nodes in hand, what's done to the node
//! picked of the outline whose nodes show.

use crate::canvas::Canvas;
use crate::document::Document;
use crate::icons::Icon;
use crate::settings_bar;
use crate::theme::{self, MEDIUM, SEMIBOLD, faded};
use crate::tools::{self, Tool};
use crate::unit::Unit;
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::{Corner, Regular};
use broidy_engine::model::{ObjectId, RegularTo};
use eframe::egui::{self, Align2, CornerRadius, Margin, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo, pos2, vec2};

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
    /// The sides of the polygons picked and the points of the stars
    /// are being set: they're showing, and what's set there is tried
    /// out on the cloth, not yet a change to go back over.
    siding: bool,
    /// What's been set of them since they showed: the rest is as it is.
    sided: RegularTo,
    /// What was picked as that began: with anything else picked, it's
    /// over.
    siding_of: Vec<ObjectId>,
}

/// In what sets sides and points: the slider, and the room what it's
/// set to is said in.
const SIDES_SLIDER: f32 = 180.0;
const SIDES_SET: f32 = 40.0;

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

/// The Nodes tool's bar. Split: a point the outline goes smoothly
/// through (a ball), made a corner (a square), its handles each their
/// own way; it waits while no such node is picked.
fn nodes_buttons(ui: &mut Ui, canvas: &mut Canvas) {
    let can = canvas.can_split_node();
    if widgets::icon_button_when(ui, Icon::Split, words().split, BUTTON, can).clicked() {
        canvas.split_node();
    }
}

impl SelectionBar {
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
        if tool == Tool::Nodes {
            // (What was open of the arrow's bar isn't any more.)
            self.shut(document);
        }
        let colors = theme::palette(ctx);
        let frame = settings_bar::frame(colors).inner_margin(Margin::symmetric(10, 6));
        egui::Area::new(egui::Id::unique("selection-bar"))
            .order(egui::Order::Middle)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(pos2(view.center().x, view.bottom() - FROM_EDGE))
            .constrain_to(view)
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if tool == Tool::Nodes {
                            nodes_buttons(ui, canvas);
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
        if (self.setting_angle || self.rounding || self.siding) && ctx.input_mut(escaped) {
            self.shut(document);
        }
    }

    /// Nothing of the bar is open any more; an angle that was being
    /// tried out is the one kept, and so are corners.
    pub(crate) fn shut(&mut self, document: &mut Document) {
        self.shut_angle(document);
        self.shut_corners(document);
        self.shut_sides(document);
    }

    /// The polygons and stars are as they were set: one change, where
    /// anything of them was set otherwise at all.
    fn shut_sides(&mut self, document: &mut Document) {
        if std::mem::take(&mut self.siding) {
            document.settle();
        }
        self.sided = RegularTo::default();
        self.siding_of.clear();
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
    }

    fn buttons(&mut self, ui: &mut Ui, document: &mut Document, unit: Unit) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let divider = |ui: &mut Ui| {
            ui.add_space(2.0);
            widgets::rule(ui, 22.0);
            ui.add_space(2.0);
        };
        // The corners of what's picked, taken off: it waits where
        // nothing picked has one (a circle, lettering, what's locked).
        let cornered = document.corner_reach(Corner::Round).is_some();
        let round = widgets::icon_button_chosen_when(
            ui,
            Icon::RoundCorners,
            said.round_corners,
            BUTTON,
            self.rounding,
            cornered,
        );
        if round.clicked() {
            if self.rounding {
                self.shut_corners(document);
            } else {
                self.shut_angle(document);
                self.shut_sides(document);
                self.rounding = true;
                self.radius = 0.0;
                self.rounding_of = document.selection().to_vec();
            }
        }
        if self.rounding && cornered && self.rounding_of == document.selection() {
            self.corners(&round, document, unit);
        } else {
            self.shut_corners(document);
        }
        // A polygon's sides and a star's points, set after it's drawn:
        // it waits where nothing picked is either (what's had a point
        // moved or been stretched one way is an outline and no more).
        let regulars = document.regulars();
        let sides = widgets::icon_button_chosen_when(
            ui,
            Icon::SidesAndPoints,
            said.sides_and_points,
            BUTTON,
            self.siding,
            !regulars.is_empty(),
        );
        if sides.clicked() {
            if self.siding {
                self.shut_sides(document);
            } else {
                self.shut_angle(document);
                self.shut_corners(document);
                self.siding = true;
                self.siding_of = document.selection().to_vec();
            }
        }
        if self.siding && !regulars.is_empty() && self.siding_of == document.selection() {
            self.sides(&sides, &regulars, document);
        } else {
            self.shut_sides(document);
        }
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
                    let slider = widgets::slider(ui, said.angle, &mut angle, -180.0..=180.0, 1.0, SLIDER, &set_to);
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

    /// How many sides the polygons picked have, and how many points
    /// the stars and how far out their notches, in a popover over the
    /// button: a slider each, as the tools that draw them have, for
    /// those there are among what's picked (the first of each says
    /// what they're set to). What's set is seen on the cloth as it's
    /// set, each time from the outlines as they were; and it's one
    /// change to go back over, once the popover is shut.
    fn sides(&mut self, button: &Response, regulars: &[(ObjectId, Regular)], document: &mut Document) {
        let ctx = button.ctx.clone();
        let colors = theme::palette(&ctx);
        let said = words();
        // (Gone back over while it shows: as they were again.)
        if self.sided != RegularTo::default() && !document.trying() {
            self.sided = RegularTo::default();
        }
        let first =
            |star: bool| (regulars.iter().map(|(_, regular)| regular)).find(|regular| regular.inner.is_some() == star);
        let (polygon, star) = (first(false), first(true));
        let mut open = true;
        let frame = egui::Frame::popup(&ctx.global_style())
            .inner_margin(Margin::same(16))
            .corner_radius(theme::TILE);
        let shown = egui::Popup::from_response(button)
            .id(egui::Id::unique("selection-sides"))
            .open_bool(&mut open)
            .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
            .align(egui::RectAlign::TOP)
            .gap(14.0)
            .frame(frame)
            .show(|ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 8.0);
                let names = [
                    (polygon.is_some(), said.sides),
                    (star.is_some(), said.star_points),
                    (star.is_some(), said.star_inner),
                ];
                // The names in one column, as wide as the widest.
                let font = theme::regular(13.0);
                let wide = (names.iter().filter(|(shown, _)| *shown))
                    .map(|(_, name)| {
                        let laid = (ui.painter()).layout_no_wrap(name.to_string(), font.clone(), colors.text_secondary);
                        laid.size().x
                    })
                    .fold(0.0, f32::max);
                let row =
                    |ui: &mut Ui, name: &str, value: &mut f64, (least, most): (f64, f64), step: f64, set: &str| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            let (room, _) = ui.allocate_exact_size(vec2(wide, 22.0), Sense::hover());
                            let at = room.left_center();
                            widgets::words_at(ui, at, Align2::LEFT_CENTER, name, font.clone(), colors.text_secondary);
                            let slider = widgets::slider(ui, name, value, least..=most, step, SIDES_SLIDER, set);
                            let (room, _) = ui.allocate_exact_size(vec2(SIDES_SET, 22.0), Sense::hover());
                            let at = room.right_center();
                            widgets::words_at(
                                ui,
                                at,
                                Align2::RIGHT_CENTER,
                                set,
                                theme::font(13.0, MEDIUM),
                                colors.text,
                            );
                            slider.changed()
                        })
                        .inner
                    };
                let mut changed = false;
                if let Some(polygon) = polygon {
                    let (least, most) = tools::POLYGON_SIDES;
                    let sides = self.sided.sides.unwrap_or(polygon.count).clamp(least, most);
                    let mut set = sides as f64;
                    if row(
                        ui,
                        said.sides,
                        &mut set,
                        (least as f64, most as f64),
                        1.0,
                        &sides.to_string(),
                    ) {
                        self.sided.sides = Some((set.round() as usize).clamp(least, most));
                        changed = true;
                    }
                }
                if let Some(star) = star {
                    let (least, most) = tools::STAR_POINTS;
                    let points = self.sided.points.unwrap_or(star.count).clamp(least, most);
                    let mut set = points as f64;
                    if row(
                        ui,
                        said.star_points,
                        &mut set,
                        (least as f64, most as f64),
                        1.0,
                        &points.to_string(),
                    ) {
                        self.sided.points = Some((set.round() as usize).clamp(least, most));
                        changed = true;
                    }
                    let (least, most) = tools::STAR_INNER;
                    let share = (self.sided.inner).unwrap_or(star.inner_share().unwrap_or(least));
                    let mut set = (share.clamp(least, most) * 100.0).round();
                    let says = format!("{}%", set as i64);
                    if row(ui, said.star_inner, &mut set, (least * 100.0, most * 100.0), 5.0, &says) {
                        self.sided.inner = Some((set / 100.0).clamp(least, most));
                        changed = true;
                    }
                }
                if changed {
                    document.reshape_regular_selection(self.sided);
                    // (What a slider is set to is said from the next
                    // drawing on.)
                    ui.ctx().request_repaint();
                }
            });
        let away = shown.is_some_and(|shown| shown.response.clicked_elsewhere()) && !button.clicked();
        if !open || away {
            self.shut_sides(document);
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
                let most = |kind: Corner| {
                    let reach = document.corner_reach(kind).unwrap_or(0.0);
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
                    let slider = widgets::slider(ui, name, &mut radius, 0.0..=far, 0.1, SLIDER, &set_to);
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
                    document.round_selection_to(self.radius, self.corner);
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
