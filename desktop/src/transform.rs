//! The Transform panel: where what's picked is, how large, and how it's
//! turned, in a panel of the work area (see [`crate::panels`] for what
//! a panel does).
//!
//! What's picked, objects and pictures to draw over alike, is one thing
//! here: the box round it all, the one the frame on the cloth is drawn
//! round. Down the panel: where one point of that box is, from the
//! hoop's middle, with the nine points there are to choose it from; how
//! wide and how tall the box is, kept in proportion or not; then, under
//! a line, a row each with its name before it: how far it's turned, and
//! the quarter turns; and what the bar under the cloth does too, done
//! the same way: turned over, put in the middle of the hoop (or made
//! the size that just goes in it), copied. With two shapes or more
//! picked, under them, the ways the engine has of making shapes from
//! shapes.
//!
//! A field is typed in and taken at Enter, or when the keys leave it:
//! one change to go back over. Escape gives up what was typed. While
//! what's picked is moved or resized on the cloth, the fields say where
//! it is and how large as it goes.
//!
//! The panel's foot says how many layers are picked, and the size of
//! the box round them.

use crate::document::Document;
use crate::icons::{self, Icon};
use crate::panels;
use crate::settings::Settings;
use crate::stitch::{beside, note, rule, titled};
use crate::theme::{self, MEDIUM, faded};
use crate::unit::Unit;
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::{self, Point, Transform, pt};
use broidy_engine::model::{ObjectId, Pathfinder, ReferenceId};
use eframe::egui::{
    self, Align2, CornerRadius, Key, Margin, Modifiers, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};
use std::ops::RangeInclusive;

/// How far in from the panel's sides what it shows is.
const SIDE: i8 = 14;
/// How tall the name over a group of what's set is, and the row under
/// it.
const NAME: f32 = 20.0;
const ROW: f32 = 30.0;
/// How tall a field is, and how wide the one an angle is typed in.
const FIELD: f32 = 26.0;
const ANGLE: f32 = 72.0;
/// A button that's a small picture, across; and the box of the nine
/// points, which is as large.
const SMALL: f32 = 30.0;
/// The room the letter before a field has, and the room between a
/// row's two fields: the proportions' button stands in it.
const LETTER: f32 = 12.0;
const BETWEEN: f32 = 28.0;
/// The proportions' button, across.
const LINK: f32 = 24.0;
/// How wide what a button says of itself is, at most.
const TIP_WIDE: f32 = 260.0;
/// How far from the hoop's middle a point can be typed to be, how small
/// and how large a side, mm; and how far a turn goes, degrees.
const PLACES: RangeInclusive<f64> = -500.0..=500.0;
const SIDES: RangeInclusive<f64> = 0.5..=500.0;
const TURNS: RangeInclusive<f64> = -180.0..=180.0;

/// One of the nine points of a box: its corners, the middles of its
/// sides, and its middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Spot {
    /// From its left: 0, at its middle 1, at its right 2.
    across: u8,
    /// From its top, the same.
    down: u8,
}

impl Default for Spot {
    fn default() -> Self {
        Spot::MIDDLE
    }
}

impl Spot {
    /// The middle of the box.
    pub const MIDDLE: Spot = Spot { across: 1, down: 1 };

    /// The point so many steps from the box's left and from its top:
    /// none, one or two of each (more is two).
    pub fn at(across: usize, down: usize) -> Spot {
        Spot {
            across: across.min(2) as u8,
            down: down.min(2) as u8,
        }
    }

    /// Each of the nine, a row at a time from the top left.
    pub fn all() -> impl Iterator<Item = Spot> {
        (0..9).map(|place| Spot::at(place % 3, place / 3))
    }

    /// Where it comes among the nine, counted that way.
    fn place(self) -> usize {
        usize::from(self.down) * 3 + usize::from(self.across)
    }

    /// Where the point is, of a box.
    pub fn of(self, round: geom::Rect) -> Point {
        let along = |from: f64, to: f64, steps: u8| from + (to - from) * f64::from(steps) / 2.0;
        pt(
            along(round.min.x, round.max.x, self.across),
            along(round.min.y, round.max.y, self.down),
        )
    }
}

/// A number as it was typed, with a comma or a point in it, and what
/// was typed after it.
pub(crate) fn number_typed(typed: &str) -> Option<(f64, &str)> {
    let typed = typed.trim();
    let figure = |c: char| c.is_ascii_digit() || matches!(c, '.' | ',' | '+' | '-' | '−');
    let end = typed.find(|c: char| !figure(c)).unwrap_or(typed.len());
    let (figures, after) = typed.split_at(end);
    let number: f64 = figures.replace(',', ".").replace('−', "-").parse().ok()?;
    number.is_finite().then_some((number, after.trim()))
}

/// A length as it was typed, in millimetres: a number, with or without
/// its unit after it ("12", "12mm", "12,5 mm", "0.5 in"). With none,
/// it's in the unit sizes are shown in. None, of what isn't a number,
/// or is in no unit there is.
fn length_typed(typed: &str, shown_in: Unit) -> Option<f64> {
    let (number, after) = number_typed(typed)?;
    let unit = match after.to_lowercase().as_str() {
        "" => shown_in,
        "mm" => Unit::Millimeters,
        "cm" => Unit::Centimeters,
        "pt" => Unit::Points,
        "px" => Unit::Pixels,
        _ if crate::words::means_inches(after) => Unit::Inches,
        _ => return None,
    };
    Some(number * unit.mm())
}

/// An angle as it was typed, in degrees: a number, with or without the
/// sign for them after it, and no further than a half turn either way.
fn angle_typed(typed: &str) -> Option<f64> {
    let (number, after) = number_typed(typed)?;
    matches!(after, "" | "°" | "º").then(|| number.clamp(*TURNS.start(), *TURNS.end()))
}

/// The box as what's picked is taken about the cloth: moved or resized,
/// it's the box moved or resized as much. (Turned, there's no saying
/// what box will be round it until it's sewn again: it's the box as it
/// was, until then.)
fn taken(round: geom::Rect, by: Option<Transform>) -> geom::Rect {
    match by.filter(|by| by.b.abs() < 1e-9 && by.c.abs() < 1e-9) {
        Some(by) => geom::Rect::of(&[by.apply(round.min), by.apply(round.max)]),
        None => round,
    }
}

/// What's picked, to tell it from what's picked later.
type Picked = (Vec<ObjectId>, Vec<ReferenceId>);

/// A field while it's typed in.
#[derive(Default)]
struct Typed {
    /// What the field has in it.
    text: String,
    /// What it had when the keys came to it: left as it was, nothing
    /// was typed.
    was: String,
    /// It's being typed in: what's there is the person's, not what's
    /// picked.
    typing: bool,
    /// All of it is to be selected, once the button that chose the field
    /// is let go.
    select: bool,
    /// What was picked when the keys came to it: what's typed is for
    /// that, and nothing else.
    of: Picked,
}

/// What a field was left with, once the keys left it.
struct Left {
    /// What's in it, where that's something else than there was.
    text: Option<String>,
}

/// A field a number is read in and typed in. Gives what it was left
/// with, once Enter is pressed or the keys leave it; nothing, where
/// Escape gave up what was typed (the cloth doesn't hear that Escape:
/// what's picked stays picked), or something else is picked by then.
/// One that can't be typed in is at 35%.
#[allow(clippy::too_many_arguments)]
fn field(
    ui: &mut Ui,
    at: Rect,
    name: &str,
    hint: &str,
    shown: &str,
    enabled: bool,
    typed: &mut Typed,
    picked: &Picked,
) -> Option<Left> {
    let colors = theme::palette(ui.ctx());
    let id = egui::Id::unique(("transform", name));
    let keyed = ui.memory(|memory| memory.has_focus(id));
    if !typed.typing {
        typed.text = shown.to_string();
    }
    let corners = CornerRadius::same(7);
    ui.painter().rect_filled(at, corners, colors.field);
    let edge = if keyed {
        Stroke::new(1.5, colors.accent)
    } else {
        Stroke::new(1.0, colors.divider)
    };
    ui.painter().rect_stroke(at, corners, edge, StrokeKind::Inside);
    let room = at.shrink2(vec2(8.0, 0.0));
    let within = egui::UiBuilder::new()
        .max_rect(room)
        .layout(egui::Layout::left_to_right(egui::Align::Center));
    // (A child of its own, for the field not to move where the next thing goes.)
    let mut inside = ui.new_child(within);
    inside.spacing_mut().interact_size.y = room.height();
    let ink = if enabled { colors.text } else { faded(colors.text, 0.35) };
    let output = egui::TextEdit::singleline(&mut typed.text)
        .id(id)
        .font(theme::font(12.5, MEDIUM))
        .text_color(ink)
        .frame(egui::Frame::NONE)
        .margin(Margin::ZERO)
        .desired_width(room.width())
        .min_size(room.size())
        .align(Align2::LEFT_CENTER)
        .interactive(enabled)
        .show(&mut inside);
    let mut response = output.response.response.clone();
    response.widget_info(|| {
        // (Told by its name, as what it's the field of.)
        let mut told = WidgetInfo::text_edit(enabled, &typed.text, &typed.text, "");
        told.label = Some(name.to_string());
        told
    });
    if !hint.is_empty() {
        response = response.on_hover_text(hint);
    }
    if response.gained_focus() {
        typed.typing = true;
        typed.select = true;
        typed.was = typed.text.clone();
        typed.of = picked.clone();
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
    if !response.lost_focus() {
        // (The keys went while it wasn't shown: nothing's typed in it.)
        if typed.typing && !response.has_focus() {
            typed.typing = false;
            typed.select = false;
        }
        return None;
    }
    let escaped = ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
    typed.typing = false;
    typed.select = false;
    ui.ctx().request_repaint();
    (!escaped && typed.of == *picked).then(|| Left {
        text: (typed.text != typed.was).then(|| typed.text.clone()),
    })
}

/// The name over a group of what's set: small and quiet, at the left.
fn name(ui: &mut Ui, title: &str) {
    let colors = theme::palette(ui.ctx());
    let (line, response) = ui.allocate_exact_size(vec2(ui.available_width(), NAME), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, title));
    if ui.is_rect_visible(line) {
        widgets::words_at(
            ui,
            line.left_center(),
            Align2::LEFT_CENTER,
            title,
            theme::regular(12.5),
            colors.text_secondary,
        );
    }
}

/// The letter before a field, in the middle of the room it has.
fn letter(ui: &Ui, room: Rect, letter: &str) {
    let colors = theme::palette(ui.ctx());
    widgets::words_at(
        ui,
        room.center(),
        Align2::CENTER_CENTER,
        letter,
        theme::regular(12.5),
        colors.text_secondary,
    );
}

/// The nine points of the box, to choose the one X and Y are of: a dot
/// each, the one chosen larger and in the accent. Gives the one
/// pressed, when another is.
fn locator(ui: &mut Ui, at: Rect, held: Spot) -> Option<Spot> {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let corners = CornerRadius::same(7);
    ui.painter().rect_filled(at, corners, colors.field);
    (ui.painter()).rect_stroke(at, corners, Stroke::new(1.0, colors.divider), StrokeKind::Inside);
    let cell = at.width() / 3.0;
    let dot = |spot: Spot| {
        at.min
            + vec2(
                (f32::from(spot.across) + 0.5) * cell,
                (f32::from(spot.down) + 0.5) * cell,
            )
    };
    // (The box they're the points of, faint behind them.)
    let round = Rect::from_two_pos(dot(Spot::at(0, 0)), dot(Spot::at(2, 2)));
    let faint = Stroke::new(1.0, faded(colors.text_secondary, 0.45));
    ui.painter().rect_stroke(round, 0.0, faint, StrokeKind::Middle);
    let hint = format!("{}: {}", said.reference_point, said.reference_point_hint);
    let mut pressed = None;
    for spot in Spot::all() {
        let room = Rect::from_center_size(dot(spot), Vec2::splat(cell));
        let response = ui.interact(
            room,
            egui::Id::unique(("reference-point", spot.place())),
            Sense::click(),
        );
        let chosen = spot == held;
        let told = format!("{}: {}", said.reference_point, said.reference_points[spot.place()]);
        response.widget_info(move || WidgetInfo::selected(Role::RadioButton, true, chosen, &told));
        if chosen {
            ui.painter().circle_filled(dot(spot), 3.5, colors.accent);
        } else {
            let (across, ink) = if response.hovered() || response.has_focus() {
                (3.0, colors.text)
            } else {
                (2.0, colors.text_secondary)
            };
            ui.painter().circle_filled(dot(spot), across + 1.0, colors.field);
            ui.painter().circle_filled(dot(spot), across, ink);
        }
        if response.clicked() && !chosen {
            pressed = Some(spot);
        }
        response.on_hover_ui(|ui| {
            ui.set_max_width(TIP_WIDE);
            ui.add(egui::Label::new(hint.as_str()).wrap());
        });
    }
    pressed
}

/// The button between the width and the height that keeps them in
/// proportion: a link, whole and in the accent on its wash while it
/// does, and broken while each is free of the other. `held`, it's on
/// and can't be turned off: a picture to draw over is picked, which is
/// only resized whole.
fn link(ui: &mut Ui, at: Rect, on: bool, held: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let on = on || held;
    let sense = if held { Sense::hover() } else { Sense::click() };
    let response = ui.interact(at, egui::Id::unique("transform-proportions"), sense);
    response.widget_info(|| WidgetInfo::selected(Role::Button, !held, on, said.keep_proportions));
    if ui.is_rect_visible(at) {
        let corners = CornerRadius::same(6);
        let fill = if on {
            colors.accent_wash()
        } else if response.is_pointer_button_down_on() {
            colors.pressed_fill()
        } else if response.hovered() || response.has_focus() {
            colors.quiet_fill()
        } else {
            egui::Color32::TRANSPARENT
        };
        ui.painter().rect_filled(at, corners, fill);
        if response.has_focus() {
            let ring = Stroke::new(2.0, colors.accent);
            ui.painter().rect_stroke(at, corners, ring, StrokeKind::Outside);
        }
        let (icon, ink) = if on {
            (Icon::Proportions, colors.accent)
        } else {
            (Icon::FreeProportions, colors.icon())
        };
        let picture = Rect::from_center_size(at.center(), Vec2::splat(15.0));
        icons::paint(ui.painter(), icon, picture, ink);
    }
    let says = match (held, on) {
        (true, _) => said.proportions_of_image,
        (false, true) => said.proportions_locked,
        (false, false) => said.keep_proportions,
    };
    response.on_hover_ui(|ui| {
        ui.set_max_width(TIP_WIDE);
        ui.add(egui::Label::new(says).wrap());
    })
}

/// A button that's a small picture of what it does to what's picked,
/// with its name to hover for and, under the name, what it makes, where
/// that's to be said. One that can't be pressed is at 35%.
fn action(ui: &mut Ui, icon: Icon, name: &str, does: &str, enabled: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(SMALL), sense);
    let told = name.to_string();
    response.widget_info(move || WidgetInfo::labeled(Role::Button, enabled, &told));
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(7);
        let fill = if enabled && (response.is_pointer_button_down_on() || response.hovered()) {
            colors.pressed_fill()
        } else {
            colors.quiet_fill()
        };
        let share = if enabled { 1.0 } else { 0.35 };
        ui.painter().rect_filled(rect, corners, faded(fill, share));
        if response.has_focus() {
            let ring = Stroke::new(2.0, colors.accent);
            ui.painter().rect_stroke(rect, corners, ring, StrokeKind::Outside);
        }
        let picture = Rect::from_center_size(rect.center(), Vec2::splat(17.0));
        icons::paint(ui.painter(), icon, picture, faded(colors.icon(), share));
    }
    response.on_hover_ui(|ui| {
        ui.set_max_width(TIP_WIDE);
        ui.label(name);
        if !does.is_empty() {
            let does = egui::RichText::new(does).color(colors.text_secondary);
            ui.add(egui::Label::new(does).wrap());
        }
    })
}

/// What the foot says: how many layers are picked, and the size of the
/// box round them; nothing, with nothing picked.
fn summary(document: &Document, round: Option<geom::Rect>, unit: Unit) -> String {
    let said = words();
    let picked = document.selection().len() + document.picked_references().len();
    match round {
        _ if picked == 0 => String::new(),
        Some(round) => format!(
            "{} · {}",
            said.layer_count(picked),
            said.size(round.width(), round.height(), unit)
        ),
        None => said.layer_count(picked),
    }
}

/// The fields there are, in the order they're kept.
const ACROSS: usize = 0;
const DOWN: usize = 1;
const WIDE: usize = 2;
const TALL: usize = 3;
const TURN: usize = 4;

/// The Transform panel, and what it keeps from one drawing to the next.
pub struct TransformPanel {
    /// The point of the box round what's picked that X and Y are of,
    /// and that stays where it is while the box is resized.
    held: Spot,
    /// The width and the height keep their proportions: one typed, the
    /// other follows.
    whole: bool,
    /// Each field, while it's typed in.
    typed: [Typed; 5],
    /// How what's picked is being moved or resized on the cloth, before
    /// it's let go.
    moving: Option<Transform>,
    /// How many of the objects picked are shapes that others can be
    /// made from, and the design and the picking that's so of.
    shapes: Option<((u64, Vec<ObjectId>), usize)>,
}

impl Default for TransformPanel {
    fn default() -> Self {
        TransformPanel {
            held: Spot::MIDDLE,
            whole: true,
            typed: Default::default(),
            moving: None,
            shapes: None,
        }
    }
}

impl TransformPanel {
    /// Told how what's picked is being moved or resized on the cloth
    /// (nothing, once it's let go), for the fields to follow it as it
    /// goes.
    pub fn follow(&mut self, moving: Option<Transform>) {
        self.moving = moving;
    }

    /// The panel under its head, in the room it's given: with nothing
    /// picked, a line that says to pick something; and its foot.
    pub fn show(&mut self, ui: &mut Ui, document: &mut Document, settings: &mut Settings) {
        let unit = settings.unit;
        let round = document.extent().map(|round| taken(round, self.moving));
        let room = panels::foot(ui, summary(document, round, unit));
        let mut list = panels::list(ui, room);
        egui::ScrollArea::vertical().auto_shrink(false).show(&mut list, |ui| {
            egui::Frame::new()
                .inner_margin(Margin::symmetric(SIDE, 12))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    ui.set_width(ui.available_width());
                    if document.has_picked() {
                        self.rows(ui, document, round, unit);
                    } else {
                        for typed in &mut self.typed {
                            typed.typing = false;
                        }
                        note(ui, words().select_to_transform);
                    }
                });
        });
    }

    /// How many of the objects picked are shapes others can be made
    /// from: counted again when the design or what's picked is another.
    fn shapes(&mut self, document: &Document) -> usize {
        let of = (document.planned(), document.selection().to_vec());
        match &self.shapes {
            Some((counted, shapes)) if *counted == of => *shapes,
            _ => {
                let shapes = document.shapes_picked().len();
                self.shapes = Some((of, shapes));
                shapes
            }
        }
    }

    /// The rows, top to bottom, of what's picked: `round`, the box
    /// round it, where there's any of it to see.
    fn rows(&mut self, ui: &mut Ui, document: &mut Document, round: Option<geom::Rect>, unit: Unit) {
        let said = words();
        let can = document.can_change_selection();
        let sized = can && round.is_some();
        let picked: Picked = (document.selection().to_vec(), document.picked_references().to_vec());
        let wide = ui.available_width();
        // A row of two fields: the room of the nine points, then a
        // letter and its field, twice, the proportions' room between.
        // (The letters have the room the widest of them needs: a
        // language may say a side in two, as Spanish does.)
        let lettering = [
            said.position_across,
            said.position_down,
            said.size_across,
            said.size_down,
        ]
        .into_iter()
        .map(|letter| {
            let font = theme::regular(12.5);
            let set = ui
                .painter()
                .layout_no_wrap(letter.to_string(), font, egui::Color32::PLACEHOLDER);
            (set.size().x + 3.0).ceil()
        })
        .fold(LETTER, f32::max);
        let each = ((wide - SMALL - 8.0 - 2.0 * lettering - BETWEEN) / 2.0).floor();
        let two = |row: Rect| {
            let first = row.left() + SMALL + 8.0;
            let second = first + lettering + each + BETWEEN;
            let lettered = |from: f32| {
                let letter = Rect::from_min_size(pos2(from, row.top()), vec2(lettering, row.height()));
                let field =
                    Rect::from_min_size(pos2(from + lettering, row.center().y - FIELD / 2.0), vec2(each, FIELD));
                (letter, field)
            };
            (lettered(first), lettered(second))
        };
        let length = |mm: Option<f64>| mm.map_or_else(String::new, |mm| said.setting(mm, 1, unit));
        let within = |mm: f64, range: &RangeInclusive<f64>| mm.clamp(*range.start(), *range.end());

        // Where it is: the point held, from the hoop's middle, as the
        // rulers count.
        let middle = document.design.hoop.rect().center();
        let at = round.map(|round| self.held.of(round) - middle);
        name(ui, said.position);
        let (row, _) = ui.allocate_exact_size(vec2(wide, ROW), Sense::hover());
        if let Some(held) = locator(ui, Rect::from_min_size(row.min, Vec2::splat(SMALL)), self.held) {
            self.held = held;
        }
        let (across, down) = two(row);
        letter(ui, across.0, said.position_across);
        letter(ui, down.0, said.position_down);
        let typed = &mut self.typed;
        let left = [
            (across.1, said.position_across, at.map(|at| at.x), ACROSS),
            (down.1, said.position_down, at.map(|at| at.y), DOWN),
        ]
        .map(|(room, name, mm, which)| field(ui, room, name, "", &length(mm), sized, &mut typed[which], &picked));
        for (left, down) in left.into_iter().zip([false, true]) {
            let typed = left.and_then(|left| left.text);
            if let (Some(at), Some(mm)) = (at, typed.and_then(|typed| length_typed(&typed, unit))) {
                let mm = within(mm, &PLACES);
                let to = if down { pt(at.x, mm) } else { pt(mm, at.y) };
                document.move_selection_to(self.held, to + middle);
            }
        }

        // How large it is: one side typed, and the other with it while
        // the two are linked.
        ui.add_space(4.0);
        name(ui, said.size);
        let (row, _) = ui.allocate_exact_size(vec2(wide, ROW), Sense::hover());
        let (across, down) = two(row);
        letter(ui, across.0, said.size_across);
        letter(ui, down.0, said.size_down);
        let between = Rect::from_min_max(across.1.right_top(), down.0.left_bottom());
        let pictures = document.keeps_proportions();
        let linked = link(
            ui,
            Rect::from_center_size(between.center(), Vec2::splat(LINK)),
            self.whole,
            pictures,
        );
        if linked.clicked() {
            self.whole = !self.whole;
        }
        let left = [
            (across.1, said.width, round.map(|round| round.width()), WIDE),
            (down.1, said.height, round.map(|round| round.height()), TALL),
        ]
        .map(|(room, name, mm, which)| field(ui, room, name, "", &length(mm), sized, &mut typed[which], &picked));
        for (left, down) in left.into_iter().zip([false, true]) {
            let typed = left.and_then(|left| left.text);
            if let Some(mm) = typed.and_then(|typed| length_typed(&typed, unit)) {
                document.size_selection(down, within(mm, &SIDES), self.whole, self.held);
            }
        }

        // Under a line, a row each, its name before what it's done
        // with. How far it's turned, the way a clock's hands go, as the
        // bar under the cloth says it: typed, it's turned until it's
        // that far, one change. And the quarter turns.
        ui.add_space(10.0);
        rule(ui);
        ui.add_space(4.0);
        let row = titled(ui, said.rotate);
        let room = Rect::from_min_size(pos2(row.left(), row.center().y - FIELD / 2.0), vec2(ANGLE, FIELD));
        let turned = document.selection_angle().unwrap_or(0.0);
        let shown = format!("{}°", said.figure(turned, 1));
        let hint = said.rotation_hint;
        if let Some(left) = field(ui, room, said.angle, hint, &shown, can, &mut typed[TURN], &picked) {
            // (What isn't an angle is nothing to turn to.)
            if let Some(to) = left.text.as_deref().and_then(angle_typed) {
                document.turn_selection_to(to);
                document.settle();
            }
        }
        let after = Rect::from_min_max(pos2(room.right() + 8.0, row.top()), row.max);
        let mut inside = beside(ui, "transform-turns", after, false);
        if action(&mut inside, Icon::TurnLeft, said.turn_left, "", can).clicked() {
            document.turn_selection(-90.0);
        }
        if action(&mut inside, Icon::TurnRight, said.turn_right, "", can).clicked() {
            document.turn_selection(90.0);
        }

        // What the bar under the cloth does too, the same way; and the
        // size that just goes in the hoop.
        let room = titled(ui, said.flip_over);
        let mut inside = beside(ui, said.flip_over, room, false);
        if action(&mut inside, Icon::FlipHorizontal, said.flip_horizontal, "", can).clicked() {
            document.flip_selection(true);
        }
        if action(&mut inside, Icon::FlipVertical, said.flip_vertical, "", can).clicked() {
            document.flip_selection(false);
        }
        let room = titled(ui, said.in_hoop);
        let mut inside = beside(ui, said.in_hoop, room, false);
        if action(&mut inside, Icon::CenterInHoop, said.center_in_hoop, "", can).clicked() {
            document.center_selection();
        }
        for (icon, name, across) in [
            (Icon::CenterAcrossHoop, said.center_across_hoop, true),
            (Icon::CenterDownHoop, said.center_down_hoop, false),
        ] {
            if action(&mut inside, icon, name, "", can).clicked() {
                document.center_selection_along(across);
            }
        }
        if action(&mut inside, Icon::FitInHoop, said.fit_to_hoop, "", can).clicked() {
            document.fit_selection();
        }
        // (What's locked can still be copied.)
        let room = titled(ui, said.copy);
        let mut inside = beside(ui, said.copy, room, false);
        if action(&mut inside, Icon::Copy, said.copy, "", true).clicked() {
            document.copy_selection();
        }

        // Shapes made from the shapes picked, with two of them or more.
        if self.shapes(document) < 2 {
            return;
        }
        ui.add_space(12.0);
        rule(ui);
        ui.add_space(6.0);
        let groups = [
            (
                said.shape_modes,
                &[
                    (Pathfinder::Unite, Icon::Unite),
                    (Pathfinder::MinusFront, Icon::MinusFront),
                    (Pathfinder::Intersect, Icon::Intersect),
                    (Pathfinder::Exclude, Icon::Exclude),
                ][..],
            ),
            (
                said.pathfinders,
                &[
                    (Pathfinder::Divide, Icon::Divide),
                    (Pathfinder::Trim, Icon::Trim),
                    (Pathfinder::Merge, Icon::Merge),
                    (Pathfinder::Crop, Icon::Crop),
                    (Pathfinder::Outline, Icon::Outline),
                    (Pathfinder::MinusBack, Icon::MinusBack),
                ][..],
            ),
        ];
        for (title, ways) in groups {
            name(ui, title);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for &(how, icon) in ways {
                    let (called, makes) = way_said(how);
                    if action(ui, icon, called, makes, can).clicked() {
                        document.combine_selection(how);
                    }
                }
            });
            ui.add_space(6.0);
        }
    }
}

/// What a way of making shapes from shapes is called, and what it
/// makes, in a line.
fn way_said(how: Pathfinder) -> (&'static str, &'static str) {
    let at = Pathfinder::ALL.iter().position(|other| *other == how);
    words().shape_ways[at.unwrap_or(0)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use broidy_engine::geom::Path;
    use broidy_engine::model::{Color, Design, FillStitch, Hoop, Object, RunStitch, SatinStitch, Stitch};

    fn boxed(x: f64, y: f64, w: f64, h: f64) -> Object {
        let path = Path::rect(geom::Rect::new(pt(x, y), pt(x + w, y + h)));
        Object::new(path, Stitch::Fill(FillStitch::default()), Color::BLACK)
    }

    fn line(from: Point, to: Point) -> Object {
        Object::new(Path::line(from, to), Stitch::Run(RunStitch::default()), Color::BLACK)
    }

    /// A design in a hoop 100 by 100, with these in it.
    fn document(objects: Vec<Object>) -> (Document, Vec<ObjectId>) {
        let mut design = Design::new("transform");
        design.hoop = Hoop {
            width: 100.0,
            height: 100.0,
        };
        let ids = objects.into_iter().map(|object| design.add(object)).collect();
        (Document::of(design), ids)
    }

    #[test]
    fn a_length_is_typed_with_or_without_its_unit_and_with_a_comma() {
        let mm = Unit::Millimeters;
        assert_eq!(length_typed("12", mm), Some(12.0));
        assert_eq!(length_typed(" 12mm ", mm), Some(12.0));
        assert_eq!(length_typed("12 mm", mm), Some(12.0));
        assert_eq!(length_typed("12,5 mm", mm), Some(12.5));
        assert_eq!(length_typed("-3.25", mm), Some(-3.25));
        assert_eq!(length_typed("−3", mm), Some(-3.0));
        assert_eq!(length_typed("+7", mm), Some(7.0));
        assert_eq!(length_typed("12 MM", mm), Some(12.0));
        // With no unit, it's in the one sizes are shown in; with one,
        // in that, whatever is shown.
        assert_eq!(length_typed("2", Unit::Centimeters), Some(20.0));
        assert_eq!(length_typed("2 in", mm), Some(50.8));
        // Inches, by what follows them in any language the app speaks.
        for inches in [
            "2 pol", "2 Zoll", "2 pulg", "2 po", "2 cal", "2 inç", "2 İNÇ", "2\"", "2″",
        ] {
            assert_eq!(length_typed(inches, mm), Some(50.8), "{inches}");
        }
        assert_eq!(length_typed("2 pol", Unit::Centimeters), Some(50.8));
        assert_eq!(length_typed("2\"", mm), Some(50.8));
        assert_eq!(length_typed("1,5cm", Unit::Inches), Some(15.0));
        assert!((length_typed("72 pt", mm).unwrap() - 25.4).abs() < 1e-9);
        assert!((length_typed("96px", mm).unwrap() - 25.4).abs() < 1e-9);
        // What isn't a number, or is in no unit there is, is nothing.
        for typed in ["", "mm", "wide", "12 yards", "1.2.3", "1e3", "12 mm mm", "--4"] {
            assert_eq!(length_typed(typed, mm), None, "{typed}");
        }
    }

    #[test]
    fn an_angle_is_typed_with_or_without_its_sign_and_goes_a_half_turn_at_most() {
        assert_eq!(angle_typed("45"), Some(45.0));
        assert_eq!(angle_typed("45°"), Some(45.0));
        assert_eq!(angle_typed("-30 °"), Some(-30.0));
        assert_eq!(angle_typed("12,5º"), Some(12.5));
        assert_eq!(angle_typed("270"), Some(180.0));
        assert_eq!(angle_typed("-1000°"), Some(-180.0));
        assert_eq!(angle_typed("0"), Some(0.0));
        for typed in ["", "°", "a quarter", "45 mm", "45°°"] {
            assert_eq!(angle_typed(typed), None, "{typed}");
        }
    }

    #[test]
    fn each_of_the_nine_points_is_where_it_says_on_the_box() {
        let round = geom::Rect::new(pt(-10.0, 20.0), pt(30.0, 50.0));
        let at: Vec<Point> = Spot::all().map(|spot| spot.of(round)).collect();
        assert_eq!(
            at,
            [
                pt(-10.0, 20.0),
                pt(10.0, 20.0),
                pt(30.0, 20.0),
                pt(-10.0, 35.0),
                pt(10.0, 35.0),
                pt(30.0, 35.0),
                pt(-10.0, 50.0),
                pt(10.0, 50.0),
                pt(30.0, 50.0),
            ]
        );
        assert_eq!(Spot::default(), Spot::MIDDLE);
        assert_eq!(Spot::MIDDLE.of(round), round.center());
        assert_eq!((Spot::at(2, 0).place(), Spot::at(9, 9)), (2, Spot::at(2, 2)));
        let places: Vec<usize> = Spot::all().map(Spot::place).collect();
        assert_eq!(places, (0..9).collect::<Vec<usize>>());
    }

    #[test]
    fn the_box_follows_whats_moved_or_resized_on_the_cloth_and_waits_for_a_turn() {
        let round = geom::Rect::new(pt(0.0, 0.0), pt(40.0, 20.0));
        assert_eq!(taken(round, None), round);
        let moved = taken(round, Some(Transform::translate(pt(5.0, -3.0))));
        assert_eq!((moved.min, moved.max), (pt(5.0, -3.0), pt(45.0, 17.0)));
        // Resized from its bottom right corner, the top left stays.
        let resized = taken(round, Some(Transform::scale(2.0, 2.0).about(round.min)));
        assert_eq!((resized.min, resized.max), (pt(0.0, 0.0), pt(80.0, 40.0)));
        let turned = Transform::rotate(0.3).about(round.center());
        assert_eq!(taken(round, Some(turned)), round);
    }

    #[test]
    fn whats_picked_goes_where_the_point_held_is_typed_to_be() {
        let (mut document, ids) = document(vec![
            line(pt(-20.0, -10.0), pt(20.0, -10.0)),
            line(pt(-20.0, 10.0), pt(20.0, 10.0)),
        ]);
        document.select(&ids);
        let round = document.extent().unwrap();
        assert!((round.width() - 40.0).abs() < 0.01 && (round.height() - 20.0).abs() < 0.01);
        // Its middle 5 to the right; then its top left corner at the
        // hoop's middle.
        assert!(document.move_selection_to(Spot::MIDDLE, pt(5.0, 0.0)));
        assert!(document.extent().unwrap().center().distance(pt(5.0, 0.0)) < 0.01);
        assert!(document.move_selection_to(Spot::at(0, 0), pt(0.0, 0.0)));
        let round = document.extent().unwrap();
        assert!(round.min.length() < 0.01 && round.max.distance(pt(40.0, 20.0)) < 0.02);
        // There already, it's no change; and each was one.
        assert!(!document.move_selection_to(Spot::at(0, 0), pt(0.0, 0.0)));
        assert!(document.undo() && document.undo() && !document.can_undo());
        // Nothing picked, or only what's locked: nothing moved.
        document.select(&[]);
        assert!(!document.move_selection_to(Spot::MIDDLE, pt(5.0, 0.0)));
        document.design.object_mut(ids[0]).unwrap().locked = true;
        document.select(&ids[..1]);
        assert!(!document.move_selection_to(Spot::MIDDLE, pt(5.0, 5.0)) && !document.can_undo());
    }

    #[test]
    fn a_side_typed_resizes_whats_picked_about_the_point_held() {
        let (mut document, ids) = document(vec![
            line(pt(-20.0, -10.0), pt(20.0, -10.0)),
            line(pt(-20.0, 10.0), pt(20.0, 10.0)),
        ]);
        document.select(&ids);
        let size = |document: &Document| {
            let round = document.extent().unwrap();
            (round.width(), round.height())
        };
        let near = |a: f64, b: f64| (a - b).abs() < 0.03;
        // Whole: twice as wide is twice as tall, about its middle.
        assert!(document.size_selection(false, 80.0, true, Spot::MIDDLE));
        let (wide, tall) = size(&document);
        assert!(near(wide, 80.0) && near(tall, 40.0), "{wide} {tall}");
        assert!(document.extent().unwrap().center().length() < 0.03);
        assert!(document.undo() && !document.can_undo());
        // One side alone, the bottom right corner held: the other side
        // stays, and so does that corner.
        let corner = document.extent().unwrap().max;
        assert!(document.size_selection(true, 30.0, false, Spot::at(2, 2)));
        let (wide, tall) = size(&document);
        assert!(near(wide, 40.0) && near(tall, 30.0), "{wide} {tall}");
        assert!(document.extent().unwrap().max.distance(corner) < 0.03);
        // That size already, it's no change; nor is a side of nothing.
        assert!(!document.size_selection(true, tall, false, Spot::MIDDLE));
        assert!(!document.size_selection(true, 0.0, false, Spot::MIDDLE));
        assert!(document.undo() && !document.can_undo());
        // What's locked isn't resized.
        document.design.object_mut(ids[0]).unwrap().locked = true;
        document.design.object_mut(ids[1]).unwrap().locked = true;
        document.select(&ids);
        assert!(!document.size_selection(false, 80.0, true, Spot::MIDDLE));
    }

    /// A lone upright stroke, a hyphen, in a font of single lines, has no
    /// width or no height: that side typed is nothing to make so many
    /// times larger, and isn't done; the other resizes it, whole.
    #[test]
    fn a_side_a_lone_stroke_hasnt_isnt_sized_and_the_other_is() {
        for (words, upright) in [("I", true), ("-", false), ("|", true), ("I\nI", true)] {
            let mut next = crate::lettering::Next::usual().expect("a font");
            next.set.font = "Hershey Sans".into();
            next.set.text = words.into();
            next.kind = crate::lettering::Kind::Run;
            let stroke = next.at(pt(0.0, 0.0), Color::BLACK).expect("words");
            let (mut document, ids) = document(vec![stroke]);
            document.select(&ids);
            let round = document.extent().unwrap();
            let (long, thin) = match upright {
                true => (round.height(), round.width()),
                false => (round.width(), round.height()),
            };
            assert!(long > 3.0 && thin < 1e-6, "{words}: {round:?}");
            for whole in [true, false] {
                assert!(!document.size_selection(!upright, 20.0, whole, Spot::MIDDLE), "{words}");
                assert!(!document.can_undo(), "{words}");
            }
            assert!(
                document.size_selection(upright, 2.0 * long, true, Spot::MIDDLE),
                "{words}"
            );
            let now = document.extent().unwrap();
            let (longer, thinner) = match upright {
                true => (now.height(), now.width()),
                false => (now.width(), now.height()),
            };
            assert!((longer - 2.0 * long).abs() < 0.05 && thinner < 0.01, "{words}: {now:?}");
            assert!(now.center().length() < 0.05, "{words}: {now:?}");
            assert!(document.undo() && !document.can_undo());
        }
    }

    #[test]
    fn what_a_fill_and_a_satin_sew_is_the_size_typed_though_its_not_their_outlines() {
        // A fill's rows are pulled past its outline, and a satin's
        // width has its own say: the box is round what's sewn.
        let satin = Object::new(
            Path::line(pt(-20.0, 30.0), pt(20.0, 30.0)),
            Stitch::Satin(SatinStitch::of_width(4.0)),
            Color::BLACK,
        );
        let (mut document, ids) = document(vec![boxed(-20.0, -10.0, 40.0, 20.0), satin]);
        for (id, down, long, whole) in [
            (ids[0], false, 60.0, true),
            (ids[0], true, 12.0, false),
            (ids[1], false, 25.0, true),
            (ids[1], false, 33.0, false),
        ] {
            document.select(&[id]);
            let held = document.extent().unwrap().min;
            assert!(document.size_selection(down, long, whole, Spot::at(0, 0)));
            let round = document.extent().unwrap();
            let got = if down { round.height() } else { round.width() };
            assert!((got - long).abs() < 0.05, "{got} for {long}");
            assert!(round.min.distance(held) < 0.05, "{:?} {held:?}", round.min);
            // However many sizes were tried, it's one change.
            assert!(document.undo() && !document.can_undo());
        }
    }

    #[test]
    fn whats_picked_is_sized_to_the_hoop_as_one_change() {
        let (mut document, ids) = document(vec![boxed(10.0, 10.0, 20.0, 10.0), boxed(-45.0, -45.0, 5.0, 5.0)]);
        document.select(&ids[..1]);
        let rest = document.design.object(ids[1]).unwrap().clone();
        assert!(document.fit_selection());
        // 20 by 10 in 100 by 100 with 2 to spare: 96 by 48, in the
        // middle; and what isn't picked is where it was.
        let round = document.design.object(ids[0]).unwrap().extent();
        assert!((round.width() - 96.0).abs() < 1e-9 && (round.height() - 48.0).abs() < 1e-9);
        assert!(round.center().length() < 1e-9);
        assert_eq!(document.design.object(ids[1]), Some(&rest));
        assert!(!document.fit_selection());
        assert!(document.undo() && !document.can_undo());
        document.select(&[]);
        assert!(!document.fit_selection());
    }

    #[test]
    fn shapes_picked_are_made_into_others_and_whats_made_is_picked() {
        let two = || {
            let (mut document, ids) = document(vec![
                boxed(-20.0, -20.0, 20.0, 20.0).named("Back"),
                boxed(-10.0, -10.0, 20.0, 20.0).named("Front"),
                line(pt(-30.0, 30.0), pt(30.0, 30.0)).named("Line"),
            ]);
            document.select(&ids);
            (document, ids)
        };
        // (The line isn't a shape: it's left as it is, and let go of.)
        let (document, ids) = two();
        assert_eq!(document.shapes_picked(), ids[..2]);
        // How many objects each way leaves of the two squares, the one
        // over a corner of the other.
        for (how, left) in [
            (Pathfinder::Unite, 1),
            (Pathfinder::MinusFront, 1),
            (Pathfinder::MinusBack, 1),
            (Pathfinder::Intersect, 1),
            (Pathfinder::Exclude, 1),
            (Pathfinder::Divide, 3),
            (Pathfinder::Trim, 2),
            (Pathfinder::Merge, 1),
            (Pathfinder::Crop, 1),
            (Pathfinder::Outline, 4),
        ] {
            let (mut document, ids) = two();
            assert!(document.combine_selection(how), "{how:?}");
            let made = document.selection().to_vec();
            assert_eq!(made.len(), left, "{how:?}");
            assert_eq!(document.design.objects.len(), left + 1, "{how:?}");
            assert!(!made.contains(&ids[2]), "{how:?}");
            // Each made is called something no other is.
            let mut names: Vec<&str> = document.design.objects.iter().map(|o| o.name.as_str()).collect();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), left + 1, "{how:?} {names:?}");
            // One change.
            assert!(document.undo() && !document.can_undo(), "{how:?}");
            assert_eq!(document.design.objects.len(), 3, "{how:?}");
        }
        // With one shape, or none in common, nothing's made.
        let (mut document, ids) = two();
        document.select(&[ids[0], ids[2]]);
        assert_eq!(document.shapes_picked(), [ids[0]]);
        assert!(!document.combine_selection(Pathfinder::Unite) && !document.can_undo());
        let (mut apart, ids) = self::document(vec![boxed(-40.0, 0.0, 10.0, 10.0), boxed(20.0, 0.0, 10.0, 10.0)]);
        apart.select(&ids);
        assert!(!apart.combine_selection(Pathfinder::Intersect) && !apart.can_undo());
        assert_eq!(apart.selection(), ids);
    }

    #[test]
    fn the_foot_says_how_many_are_picked_and_the_size_of_the_box_round_them() {
        let (mut document, ids) = document(vec![
            line(pt(-20.0, -10.0), pt(20.0, -10.0)),
            line(pt(-20.0, 15.5), pt(20.0, 15.5)),
        ]);
        let mm = Unit::Millimeters;
        assert_eq!(summary(&document, document.extent(), mm), "");
        document.select(&ids[..1]);
        assert_eq!(summary(&document, None, mm), "1 layer");
        document.select(&ids);
        assert_eq!(summary(&document, document.extent(), mm), "2 layers · 40 × 25.5 mm");
        assert_eq!(
            summary(&document, document.extent(), Unit::Centimeters),
            "2 layers · 4 × 2.55 cm"
        );
    }
}
