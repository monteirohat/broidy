//! Where an object's sewing starts and ends, and what the thread does
//! either side of it: Start and End, at the foot of the Stitch panel,
//! and the marks of the points on the cloth.
//!
//! Start offers Set Start Point, Trim Before and As Planned; End, Set
//! End Point, what the thread does once the object is sewn (Trim After,
//! Jump to Next, Run to Next or Stop: one of them, as the Sequence panel
//! says it) and As Planned, which leaves it all to the plan again. Each
//! box says what's set of the first object picked that isn't locked,
//! and what's chosen is set of each that's picked. One that's chosen,
//! chosen again, is taken back.
//!
//! Set Start Point (or End) is for one object picked: it takes the
//! arrow in hand, and the next press on the cloth puts the point at the
//! place on the object's outline nearest it, where it can be dragged on
//! from before it's let go. With the arrow in hand, the one object
//! picked shows its points: a green mark where sewing starts and a red
//! one where it ends; one dragged goes along the outline. Each is one
//! change to go back over.

use crate::canvas::Canvas;
use crate::document::Document;
use crate::icons::{self, Icon};
use crate::sequence;
use crate::settings_bar;
use crate::stitch;
use crate::theme;
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::Point;
use broidy_engine::model::{After, Object};
use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, Ui, Vec2, pos2, vec2};

/// What the area of this bar under the cloth goes by: what's in it is
/// told by that, where the screen is listed for a teacher.
pub(crate) const AREA: &str = "sewing-point-bar";

/// Where sewing starts, on the cloth: green.
const START: Color32 = Color32::from_rgb(0x34, 0xC7, 0x59);
/// Where it ends: red.
const END: Color32 = Color32::from_rgb(0xFF, 0x3B, 0x30);
/// How far from a mark's middle a press takes it, on the screen.
const GRAB: f32 = 9.0;
/// How far the bar keeps from the foot of the work area.
const FROM_EDGE: f32 = 16.0;

/// One of an object's two points: where its sewing starts, or ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    Start,
    End,
}

/// What a point to be put is for, on the cloth: which, and whether the
/// press that put it has been made.
#[derive(Default)]
pub(crate) struct Ends {
    /// The point the next press on the cloth puts.
    pub(crate) putting: Option<Marker>,
    /// It was put, since this was last asked.
    pub(crate) put: bool,
}

/// What's said of where an object starts and ends, for Start and End to
/// show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Said {
    start: bool,
    end: bool,
    trim_before: bool,
    after: Option<After>,
    /// The order its parts are sewn in is said.
    order: bool,
}

impl Said {
    pub(crate) fn of(object: &Object) -> Said {
        Said {
            start: object.start.is_some(),
            end: object.end.is_some(),
            trim_before: object.trim_before,
            after: object.said_after(),
            order: !object.order.is_empty(),
        }
    }
}

/// What was chosen in Start or End.
pub(crate) enum Chosen {
    /// A point, to be put on the cloth.
    Put(Marker),
    /// A cut before the objects picked, or none said.
    TrimBefore(bool),
    /// What the thread does after them; none, left to the plan.
    After(Option<After>),
    /// All that's said of where they start, or end, taken back.
    Planned(Marker),
    /// The order the one object's parts are sewn in, to be set on the
    /// cloth.
    Order,
    /// The order of their parts left to the plan again.
    OrderPlanned,
}

/// Start and End, a row each: its name, and a box that says what's set
/// (as `said`) and opens a menu of what there is. `one`: a single object
/// is picked, for a point to be put for it; `putting`, the point that's
/// waiting for its press.
///
/// Under them, Order: Set Order and As Planned. `parted`: the one object
/// picked is sewn in more than one part, so there's an order to set;
/// `ordering`: it's being set on the cloth. With neither parts nor an
/// order said, the row waits.
pub(crate) fn rows(
    ui: &mut Ui,
    said: Said,
    one: bool,
    putting: Option<Marker>,
    parted: bool,
    ordering: bool,
) -> Option<Chosen> {
    let words = words();
    let mut chosen = None;

    let mut parts = Vec::new();
    if said.start {
        parts.push(words.start_point);
    }
    if said.trim_before {
        parts.push(words.trim_before);
    }
    menu_row(ui, words.start, &parts, |ui| {
        let lit = said.start || putting == Some(Marker::Start);
        let drawn = |ui: &Ui, middle, ink| picture(ui, Marker::Start, middle, ink);
        if item(ui, one, words.set_start_point, words.set_start_point_hint, lit, drawn) {
            chosen = Some(Chosen::Put(Marker::Start));
        }
        let drawn = |ui: &Ui, middle, ink| sequence::picture(ui, After::Trim, middle, ink);
        if item(
            ui,
            true,
            words.trim_before,
            words.trim_before_hint,
            said.trim_before,
            drawn,
        ) {
            chosen = Some(Chosen::TrimBefore(!said.trim_before));
        }
        let planned = !said.start && !said.trim_before;
        if item(
            ui,
            true,
            words.as_planned,
            words.start_planned_hint,
            planned,
            planned_picture,
        ) {
            chosen = Some(Chosen::Planned(Marker::Start));
        }
    });

    let mut parts = Vec::new();
    if said.end {
        parts.push(words.end_point);
    }
    if let Some(after) = said.after {
        parts.push(sequence::called(after));
    }
    menu_row(ui, words.end, &parts, |ui| {
        let lit = said.end || putting == Some(Marker::End);
        let drawn = |ui: &Ui, middle, ink| picture(ui, Marker::End, middle, ink);
        if item(ui, one, words.set_end_point, words.set_end_point_hint, lit, drawn) {
            chosen = Some(Chosen::Put(Marker::End));
        }
        for way in sequence::WAYS {
            let hint = match way {
                After::Trim => words.trim_after_hint,
                After::Jump => words.jump_to_next_hint,
                After::Run => words.run_to_next_hint,
                After::Stop => words.stop_hint,
            };
            let on = said.after == Some(way);
            let drawn = |ui: &Ui, middle, ink| sequence::picture(ui, way, middle, ink);
            if item(ui, true, sequence::called(way), hint, on, drawn) {
                chosen = Some(Chosen::After((!on).then_some(way)));
            }
        }
        let planned = !said.end && said.after.is_none();
        if item(
            ui,
            true,
            words.as_planned,
            words.end_planned_hint,
            planned,
            planned_picture,
        ) {
            chosen = Some(Chosen::Planned(Marker::End));
        }
    });

    let set: &[&str] = if said.order { &[words.order_by_hand] } else { &[] };
    ui.add_enabled_ui(parted || said.order, |ui| {
        menu_row(ui, words.part_order, set, |ui| {
            let lit = said.order || ordering;
            if item(ui, parted, words.set_order, words.set_order_hint, lit, order_picture) {
                chosen = Some(Chosen::Order);
            }
            let planned = !said.order && !ordering;
            if item(
                ui,
                true,
                words.as_planned,
                words.order_planned_hint,
                planned,
                planned_picture,
            ) {
                chosen = Some(Chosen::OrderPlanned);
            }
        });
    });
    chosen
}

/// Set Order's picture, about `middle`: a ring with a 1 in it, as a
/// part's number is on the cloth.
fn order_picture(ui: &Ui, middle: Pos2, ink: Color32) {
    let painter = ui.painter();
    painter.circle_stroke(middle, 6.5, Stroke::new(1.5, ink));
    painter.text(middle, Align2::CENTER_CENTER, "1", theme::font(9.5, theme::BOLD), ink);
}

/// A row of Start or End: its name, and the box that says what's set
/// (As Planned, where nothing is) and opens `menu` under it.
fn menu_row(ui: &mut Ui, title: &str, parts: &[&str], menu: impl FnOnce(&mut Ui)) {
    let shown = if parts.is_empty() {
        words().as_planned.to_string()
    } else {
        parts.join(" · ")
    };
    let room = stitch::titled(ui, title);
    let mut inside = stitch::beside(ui, title, room, true);
    let opened = widgets::choice_box(&mut inside, title, &shown, room.width());
    egui::Popup::menu(&opened)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(4.0)
        .show(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
            menu(ui);
        });
}

/// One of what a menu offers: its picture and its name, in the accent
/// with a check while it's chosen, and what it does to hover for. True,
/// when it's pressed (and then the menu's put away). It can't be pressed
/// where it can't be done.
fn item(ui: &mut Ui, can: bool, name: &str, hint: &str, chosen: bool, drawn: impl FnOnce(&Ui, Pos2, Color32)) -> bool {
    let pressed = ui
        .add_enabled_ui(can, |ui| sequence::choice(ui, name, chosen, drawn))
        .inner;
    if pressed.on_hover_text(hint).clicked() {
        ui.close();
        return true;
    }
    false
}

/// As Planned's picture, about `middle`: a ring of dashes, as what's
/// left to Broidy has.
fn planned_picture(ui: &Ui, middle: Pos2, ink: Color32) {
    let sign = Rect::from_center_size(middle, Vec2::splat(15.0));
    icons::paint(ui.painter(), Icon::Automatic, sign, ink);
}

/// A point's picture in a menu, about `middle`: a ring, with a
/// triangle in it where sewing starts and a square where it ends.
pub(crate) fn picture(ui: &Ui, marker: Marker, middle: Pos2, ink: Color32) {
    let painter = ui.painter();
    painter.circle_stroke(middle, 6.5, Stroke::new(1.5, ink));
    sign(painter, marker, middle, 0.8, ink);
}

/// What's in a mark: a triangle pointing on, where sewing starts; a
/// square, where it ends. `size`: a share of the mark on the cloth's.
fn sign(painter: &egui::Painter, marker: Marker, middle: Pos2, size: f32, ink: Color32) {
    match marker {
        Marker::Start => {
            let (back, ahead, high) = (2.4 * size, 3.6 * size, 3.4 * size);
            let points = vec![
                middle + vec2(-back, -high),
                middle + vec2(ahead, 0.0),
                middle + vec2(-back, high),
            ];
            painter.add(Shape::convex_polygon(points, ink, Stroke::NONE));
        }
        Marker::End => {
            let square = Rect::from_center_size(middle, Vec2::splat(5.4 * size));
            painter.rect_filled(square, CornerRadius::same(1), ink);
        }
    }
}

/// A point's mark on the cloth, at `at`: a round in its color with a
/// dark edge, its sign in white; larger while it's held, and faint
/// where it's only where a press would put it.
fn mark(painter: &egui::Painter, marker: Marker, at: Pos2, held: bool, faint: bool) {
    let share = if faint { 0.55 } else { 1.0 };
    let color = match marker {
        Marker::Start => START,
        Marker::End => END,
    };
    let half = if held { 9.0 } else { 7.0 };
    let edge = Stroke::new(1.5, Color32::from_black_alpha(153).gamma_multiply(share));
    painter.circle(at, half, color.gamma_multiply(share), edge);
    sign(painter, marker, at, half / 7.0, Color32::WHITE.gamma_multiply(share));
}

impl Canvas {
    /// Has a press on the cloth put a point of the one object picked,
    /// or not; the Stitch panel says which.
    pub(crate) fn set_putting(&mut self, putting: Option<Marker>) {
        self.ends.putting = putting;
    }

    /// Whether the point waited for was put, since this was last asked.
    pub(crate) fn point_put(&mut self) -> bool {
        std::mem::take(&mut self.ends.put)
    }

    /// The mark of the one object picked that a point of the screen is
    /// on, if it's on one: the nearer, where it's on both.
    pub(crate) fn marker_at(&self, at: Pos2, document: &Document) -> Option<Marker> {
        let object = document.lone_picked()?;
        [(Marker::Start, object.start), (Marker::End, object.end)]
            .into_iter()
            .filter_map(|(marker, place)| Some((marker, (self.spot(object.on_outline(place?)?) - at).length())))
            .filter(|(_, far)| *far <= GRAB)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(marker, _)| marker)
    }

    /// Puts a point of the one object picked at the place on its
    /// outline nearest `p`, to try out until it's settled.
    pub(crate) fn put_point(&mut self, marker: Marker, p: Point, document: &mut Document) {
        let Some(on) = document.lone_picked().and_then(|object| object.on_outline(p)) else {
            return;
        };
        document.adjust_picked(move |object| match marker {
            Marker::Start => object.start = Some(on),
            Marker::End => object.end = Some(on),
        });
    }

    /// Draws the marks of the one object picked, where it has points:
    /// moved as it is (`by`), the one `held` larger. While a point
    /// waits for its press, a faint mark where the pointer would put it.
    pub(crate) fn ends_overlay(
        &self,
        painter: &egui::Painter,
        document: &Document,
        by: broidy_engine::geom::Transform,
        held: Option<Marker>,
        hover: Option<Pos2>,
    ) {
        let Some(object) = document.lone_picked() else {
            return;
        };
        for (marker, place) in [(Marker::Start, object.start), (Marker::End, object.end)] {
            if let Some(on) = place.and_then(|p| object.on_outline(p)) {
                mark(painter, marker, self.spot(by.apply(on)), held == Some(marker), false);
            }
        }
        if let (Some(marker), None, Some(at)) = (self.ends.putting, held, hover)
            && let Some(on) = object.on_outline(self.place(at))
        {
            mark(painter, marker, self.spot(on), false, true);
        }
    }
}

/// The bar under the cloth while a point waits for its press: what to
/// do, and Cancel at its right. True, when Cancel is pressed.
pub(crate) fn bar(ctx: &egui::Context, view: Rect, marker: Marker) -> bool {
    if !view.is_positive() {
        return false;
    }
    let said = words();
    let colors = theme::palette(ctx);
    let told = match marker {
        Marker::Start => said.click_where_sewing_starts,
        Marker::End => said.click_where_sewing_ends,
    };
    let mut cancelled = false;
    egui::Area::new(egui::Id::unique(AREA))
        .order(egui::Order::Middle)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(pos2(view.center().x, view.bottom() - FROM_EDGE))
        .constrain_to(view)
        .show(ctx, |ui| {
            settings_bar::frame(colors).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    let words = egui::RichText::new(told).font(theme::regular(13.0)).color(colors.text);
                    ui.add(egui::Label::new(words).selectable(false));
                    cancelled = widgets::capsule(ui, said.cancel, false, true).clicked();
                });
            });
        });
    cancelled
}
