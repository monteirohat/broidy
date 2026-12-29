//! The Document panel: what the design is made for, in a panel of the
//! work area (see [`crate::panels`] for what a panel does).
//!
//! Down it: the machine, chosen from the person's own (made in
//! Settings) and the list the engine has, a maker's together, or any;
//! the cloth it's sewn on; the hoop, one of the
//! machine's, one of the usual sizes, or one of a size of its own, with
//! its two sides to type; and how the whole design is sewn: fills cut
//! back under what covers them, threads grouped, the order a cap needs,
//! thread sewn over a fill; and how narrow a satin the issues let pass.
//! Each of them set is one change to go back over.
//!
//! The panel's foot says, of a design made for a machine, the file that
//! machine reads and the shortest stitch sewn; of any other, its hoop's
//! size.

use crate::document::{Document, HOOP_SIDES};
use crate::icons::{self, Icon};
use crate::machines::OwnMachine;
use crate::panels;
use crate::settings::Settings;
use crate::stitch::{beside, rule, slider_row};
use crate::theme::{self, MEDIUM, SEMIBOLD};
use crate::unit::Unit;
use crate::widgets;
use crate::words::words;
use broidy_engine::machines::{self, Machine};
use broidy_engine::model::{Fabric, Hoop};
use eframe::egui::{
    self, Align2, CornerRadius, Key, Margin, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
    pos2, vec2,
};

/// How far in from the panel's sides what it shows is.
const SIDE: i8 = 14;
/// How wide the name of a setting is, where what it's set by is beside
/// it (narrower than the Stitch panel has it: the names here are short,
/// and what's beside them long, in Portuguese above all), and how tall
/// such a row is.
const TITLE: f32 = 76.0;
const ROW: f32 = 34.0;
/// How wide the list of machines is, how tall at most, and how tall a
/// line of it.
const LIST_WIDE: f32 = 248.0;
const LIST_TALL: f32 = 300.0;
const LINE: f32 = 28.0;
/// How wide a tip about a setting is, at most.
const TIP_WIDE: f32 = 280.0;
/// How tall a field one of a hoop's sides is typed in is, and the room
/// the cross between the two has.
const FIELD: f32 = 26.0;
const CROSS: f32 = 18.0;

/// A line of the list of machines: any machine, a maker's name over its
/// machines (or what the person's own are called together), or a
/// machine.
#[derive(Clone, Copy)]
enum Line<'a> {
    Any,
    Maker(&'a str),
    Machine(&'a Machine),
}

/// The list of machines as it's shown: any machine (where `any` is
/// offered), then the person's `own` under what they're called
/// together, then each maker's name over its machines, the makers in
/// alphabetical order and so the machines under each. Searched, the
/// machines with what's searched for in their name or their maker's,
/// whatever its letters' case, each still under its maker; and no "any
/// machine".
fn listed<'a>(search: &str, own: &'a [Machine], any: bool) -> Vec<Line<'a>> {
    let wanted = search.trim().to_lowercase();
    let mut lines = Vec::new();
    if wanted.is_empty() && any {
        lines.push(Line::Any);
    }
    // (In alphabetical order, as the makers' are, whatever order they
    // were made in.)
    let mut mine: Vec<&Machine> = (own.iter())
        .filter(|machine| wanted.is_empty() || machine.name.to_lowercase().contains(&wanted))
        .collect();
    mine.sort_by(|a, b| machines::by_name(&a.name, &b.name));
    if !mine.is_empty() {
        lines.push(Line::Maker(words().settings.my_machines));
        lines.extend(mine.into_iter().map(Line::Machine));
    }
    for maker in machines::brands() {
        let found = |machine: &&Machine| {
            machine.brand == maker
                && (wanted.is_empty()
                    || machine.name.to_lowercase().contains(&wanted)
                    || machine.brand.to_lowercase().contains(&wanted))
        };
        let of: Vec<&'static Machine> = machines::all().iter().filter(found).collect();
        if !of.is_empty() {
            lines.push(Line::Maker(maker));
            lines.extend(of.into_iter().map(Line::Machine));
        }
    }
    lines
}

/// The hoops there are to choose from, for a design made for a machine
/// or for any: the machine's own, the usual one first; and the sizes
/// hoops usually come in, but for those the machine has already.
pub fn hoops_offered(machine: Option<&Machine>) -> (Vec<Hoop>, Vec<Hoop>) {
    let own: Vec<Hoop> = machine.map(|machine| machine.hoops.clone()).unwrap_or_default();
    let usual = (Hoop::SIZES.into_iter())
        .filter(|size| !own.iter().any(|has| machines::same_hoop(*has, *size)))
        .collect();
    (own, usual)
}

/// The sizes of hoop there are to choose from, hung from the box that
/// says the one chosen: the machine's own, then the usual ones, the one
/// chosen (`now`) marked; and last, where one of a size of its own can
/// be asked for (`custom`: whether that's what's chosen), that. What
/// was asked for: one of the sizes listed, or (none) a size of its own.
pub fn hoop_sizes(
    chosen: &egui::Response,
    (own, usual): (&[Hoop], &[Hoop]),
    now: Hoop,
    custom: Option<bool>,
    unit: Unit,
) -> Option<Option<Hoop>> {
    let said = words();
    let is_custom = custom == Some(true);
    let mut asked = None;
    egui::Popup::menu(chosen)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(4.0)
        .show(|ui| {
            // (A machine with many hoops, in a window that's short:
            // scrolled, where they don't all fit.)
            let tall = (ui.ctx().content_rect().height() - 160.0).max(120.0);
            let scrolled = egui::ScrollArea::vertical().max_height(tall).min_scrolled_height(tall);
            scrolled.show(ui, |ui| {
                for (group, sizes) in [own, usual].into_iter().enumerate() {
                    if group == 1 && !own.is_empty() {
                        ui.separator();
                    }
                    for each in sizes {
                        let named = egui::Button::new(said.size(each.width, each.height, unit))
                            .selected(!is_custom && machines::same_hoop(*each, now));
                        if ui.add(named).clicked() {
                            asked = Some(Some(*each));
                        }
                    }
                }
                if custom.is_some() {
                    ui.separator();
                    if ui
                        .add(egui::Button::new(said.custom_hoop).selected(is_custom))
                        .clicked()
                    {
                        asked = Some(None);
                    }
                }
            });
        });
    asked
}

/// A row with a setting's name at its left: gives the room beside the
/// name, for what it's set by.
fn titled(ui: &mut Ui, title: &str) -> Rect {
    let colors = theme::palette(ui.ctx());
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    if ui.is_rect_visible(row) {
        let words = widgets::fitted(ui, title, theme::regular(12.5), colors.text_secondary, TITLE - 6.0);
        let at = pos2(row.left(), row.center().y - words.size().y / 2.0);
        ui.painter().galley(at, words, colors.text_secondary);
    }
    Rect::from_min_max(pos2(row.left() + TITLE, row.top()), row.max)
}

/// One side of a hoop as it was typed, in a unit: a number, with a
/// comma or a point in it, and with or without the unit after it. In
/// millimetres, and no shorter or longer than a hoop's side can be.
fn side_typed(typed: &str, unit: Unit) -> Option<f64> {
    let figures = typed.trim().trim_end_matches(char::is_alphabetic).trim_end();
    let side: f64 = figures.replace(',', ".").parse().ok()?;
    (side.is_finite() && side > 0.0).then(|| (side * unit.mm()).clamp(*HOOP_SIDES.start(), *HOOP_SIDES.end()))
}

/// What the foot says: of a design made for a machine, the file the
/// machine reads and the shortest stitch sewn; of any other, and where
/// neither is known, the hoop's size.
fn summary(document: &Document, unit: Unit, own: &[OwnMachine]) -> String {
    let said = words();
    let design = &document.design;
    let mut parts: Vec<String> = Vec::new();
    if let Some(machine) = crate::machines::of(own, design) {
        parts.extend(machine.format.map(|format| format.extension().to_uppercase()));
        if design.settings.min_stitch > 0.0 {
            let least = said.setting(design.settings.min_stitch, 2, unit);
            parts.push(said.shortest_stitch.replace("{}", &least));
        }
    }
    if parts.is_empty() {
        return said.size(design.hoop.width, design.hoop.height, unit);
    }
    parts.join(" · ")
}

/// The popover of machines, under the machine's box: any machine, the
/// person's own, then each maker's, found by typing some of a name.
#[derive(Default)]
pub(crate) struct MachinePicker {
    open: bool,
    search: String,
    /// The machine chosen is still to be brought in sight.
    settle: bool,
}

impl MachinePicker {
    /// The popover, while it's open: `button` opens and closes it.
    /// `chosen` is the machine checked in it; none, any machine, which
    /// is offered where `any` is. `own` are the person's. Gives what's
    /// picked, when something is (none: any machine): it has closed by
    /// then.
    pub(crate) fn show(
        &mut self,
        button: &Response,
        chosen: Option<&Machine>,
        own: &[Machine],
        any: bool,
    ) -> Option<Option<Machine>> {
        if button.clicked() {
            self.open = !self.open;
            if self.open {
                self.search.clear();
                self.settle = true;
            }
        }
        if !self.open {
            return None;
        }
        let ctx = button.ctx.clone();
        let mut open = true;
        let mut picked = None;
        let frame = egui::Frame::popup(&ctx.global_style())
            .inner_margin(Margin::same(12))
            .corner_radius(theme::TILE);
        let shown = egui::Popup::from_response(button)
            .open_bool(&mut open)
            .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
            .align(egui::RectAlign::BOTTOM_END)
            .gap(4.0)
            .frame(frame)
            .show(|ui| picked = self.contents(ui, chosen, own, any));
        let away = shown.is_some_and(|shown| shown.response.clicked_elsewhere()) && !button.clicked();
        if !open || away || picked.is_some() {
            self.open = false;
        }
        picked
    }

    fn contents(
        &mut self,
        ui: &mut Ui,
        chosen: Option<&Machine>,
        own: &[Machine],
        any: bool,
    ) -> Option<Option<Machine>> {
        let colors = theme::palette(ui.ctx());
        let said = words();
        ui.set_width(LIST_WIDE);
        ui.spacing_mut().item_spacing = vec2(0.0, 8.0);
        let before = self.search.clone();
        widgets::search_field(
            ui,
            "machine-search",
            &mut self.search,
            said.search_machines,
            LIST_WIDE,
            colors.popover,
        );
        // (Searched otherwise, the list starts from its top.)
        let from_top = before != self.search;
        let (line, _) = ui.allocate_exact_size(vec2(LIST_WIDE, 1.0), Sense::hover());
        ui.painter()
            .hline(line.x_range(), line.center().y, Stroke::new(1.0, colors.divider));

        let lines = listed(&self.search, own, any);
        let tall = LIST_TALL.min(ui.ctx().content_rect().height() - 200.0).max(3.0 * LINE);
        let mut area = egui::ScrollArea::vertical()
            .id_salt("machines")
            .max_height(tall)
            .auto_shrink([false, false]);
        let is_chosen = |machine: &Machine| chosen.is_some_and(|chosen| chosen.id == machine.id);
        if self.settle {
            // The machine chosen, where it's among them, in the middle.
            let row = (lines.iter()).position(|line| matches!(line, Line::Machine(machine) if is_chosen(machine)));
            let middle = (row.unwrap_or(0) as f32 + 0.5) * LINE;
            area = area.vertical_scroll_offset((middle - tall / 2.0).max(0.0));
            self.settle = ui.is_sizing_pass();
        } else if from_top {
            area = area.vertical_scroll_offset(0.0);
        }
        let mut picked = None;
        ui.allocate_ui(vec2(LIST_WIDE, tall), |ui| {
            ui.set_min_size(vec2(LIST_WIDE, tall));
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            if lines.is_empty() {
                ui.add_space(20.0);
                ui.vertical_centered(|ui| widgets::quiet(ui, said.no_machines_found, 13.0));
                return;
            }
            area.show_rows(ui, LINE, lines.len(), |ui, rows| {
                ui.set_width(LIST_WIDE);
                for line in &lines[rows] {
                    match *line {
                        Line::Any => {
                            if machine_line(ui, said.any_machine, chosen.is_none()).clicked() {
                                picked = Some(None);
                            }
                        }
                        Line::Maker(maker) => maker_line(ui, maker),
                        Line::Machine(machine) => {
                            if machine_line(ui, &machine.name, is_chosen(machine)).clicked() {
                                picked = Some(Some(machine.clone()));
                            }
                        }
                    }
                }
            });
        });
        picked
    }
}

/// A maker's name, over its machines: small and quiet.
fn maker_line(ui: &mut Ui, maker: &str) {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), LINE), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, maker));
    if ui.is_rect_visible(rect) {
        let at = pos2(rect.left() + 8.0, rect.bottom() - 5.0);
        let font = theme::font(11.0, SEMIBOLD);
        widgets::words_at(ui, at, Align2::LEFT_BOTTOM, maker, font, colors.text_secondary);
    }
}

/// A machine, to pick, or any: its name, as much of it as fits (all of
/// it to hover for), and at the line's right a check where it's the one
/// chosen.
fn machine_line(ui: &mut Ui, name: &str, chosen: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), LINE), Sense::click());
    let said = name.to_string();
    response.widget_info(move || WidgetInfo::selected(Role::Button, true, chosen, &said));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let corners = CornerRadius::same(6);
    if response.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, corners, colors.pressed_fill());
    } else if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, corners, colors.quiet_fill());
    }
    let weight = if chosen { SEMIBOLD } else { MEDIUM };
    let room = rect.width() - 16.0 - if chosen { 24.0 } else { 0.0 };
    let words = widgets::fitted(ui, name, theme::font(13.0, weight), colors.text, room);
    let cut = words.elided;
    let at = pos2(rect.left() + 8.0, rect.center().y - words.size().y / 2.0);
    ui.painter().galley(at, words, colors.text);
    if chosen {
        let check = Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), Vec2::splat(14.0));
        icons::paint(ui.painter(), Icon::Check, check, colors.accent);
    }
    if cut { response.on_hover_text(name) } else { response }
}

/// One side of a hoop while it's typed.
#[derive(Default)]
struct Side {
    /// What the field has in it.
    text: String,
    /// What it had when the keys came to it: left as it was, nothing
    /// was typed.
    was: String,
    /// It's being typed in: what's there is the person's, not the
    /// hoop's.
    typing: bool,
    /// All of it is to be selected, once the button that chose the field
    /// is let go.
    select: bool,
}

/// A field one side of the hoop is read in and typed in, in the unit
/// sizes are shown in. Gives the side typed, mm, once Enter is pressed
/// or the keys leave the field with something else in it than there
/// was; Escape leaves the side as it was.
fn side_field(ui: &mut Ui, field: Rect, name: &str, mm: f64, unit: Unit, typed: &mut Side) -> Option<f64> {
    let colors = theme::palette(ui.ctx());
    let said = words();
    if !typed.typing {
        typed.text = said.figure(unit.of(mm), unit.places());
    }
    let id = egui::Id::unique(("hoop-side", name));
    let keyed = ui.memory(|memory| memory.has_focus(id));
    let corners = CornerRadius::same(7);
    ui.painter().rect_filled(field, corners, colors.field);
    let edge = if keyed {
        Stroke::new(1.5, colors.accent)
    } else {
        Stroke::new(1.0, colors.divider)
    };
    ui.painter().rect_stroke(field, corners, edge, StrokeKind::Inside);
    let room = field.shrink2(vec2(8.0, 0.0));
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
        .show(&mut inside);
    let response = output.response.response.clone();
    response.widget_info(|| {
        // (Told by its name, as the side of the hoop it is.)
        let mut told = WidgetInfo::text_edit(true, &typed.text, &typed.text, "");
        told.label = Some(name.to_string());
        told
    });
    if response.gained_focus() {
        typed.typing = true;
        typed.select = true;
        typed.was = typed.text.clone();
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
        return None;
    }
    // Escape leaves the side as it was; anything else takes what was
    // typed, where something was.
    let left = ui.input(|input| input.key_pressed(Key::Escape));
    let side = side_typed(&typed.text, unit).filter(|_| !left && typed.text != typed.was);
    typed.typing = false;
    typed.select = false;
    side
}

/// Says what a setting does, where it's pointed at: on as many lines
/// as it takes.
fn tip(response: Response, text: &str) -> Response {
    response.on_hover_ui(|ui| {
        ui.set_max_width(TIP_WIDE);
        ui.add(egui::Label::new(text).wrap());
    })
}

/// Something of the whole design's sewing that's on or off: what it's
/// about, what it's called, and a switch at the right; and what it
/// does, on and off, to hover for anywhere on its row. Gives what it's
/// switched to, when it is.
fn option_row(ui: &mut Ui, (title, name, does): (&str, &str, &str), on: bool) -> Option<bool> {
    let colors = theme::palette(ui.ctx());
    let left = ui.cursor().left();
    let room = titled(ui, title);
    let row = Rect::from_min_max(pos2(left, room.top()), room.max);
    let told = ui.interact(row, ui.scope_id().with(("sewing", name)), Sense::hover());
    tip(told, does);
    let words = widgets::fitted(ui, name, theme::font(12.5, MEDIUM), colors.text, room.width() - 42.0);
    let at = pos2(room.left(), room.center().y - words.size().y / 2.0);
    ui.painter().galley(at, words, colors.text);
    let mut inside = beside(ui, name, room, true);
    let switch = tip(widgets::switch(&mut inside, name, on), does);
    switch.clicked().then_some(!on)
}

/// The Document panel, and what it keeps from one drawing to the next.
#[derive(Default)]
pub struct DocumentPanel {
    machines: MachinePicker,
    /// A hoop of a size of its own was asked for: its sides are there
    /// to type, though the hoop is still one of the sizes listed.
    custom: bool,
    /// The hoop the design had when it was last shown here, or was
    /// given here: another, it was changed elsewhere (gone back over,
    /// or it's another design's), and nothing is asked of it yet.
    seen: Option<Hoop>,
    /// The hoop's two sides, across and down, while they're typed.
    sides: [Side; 2],
    /// A setting is being tried out with a slider: not yet a change to
    /// go back over.
    trying: bool,
}

impl DocumentPanel {
    /// The panel under its head, in the room it's given: what the
    /// design is made for and how it's sewn; and its foot.
    pub fn show(&mut self, ui: &mut Ui, document: &mut Document, settings: &mut Settings) {
        let unit = settings.unit;
        let room = panels::foot(ui, summary(document, unit, &settings.own_machines));
        let mut list = panels::list(ui, room);
        egui::ScrollArea::vertical().auto_shrink(false).show(&mut list, |ui| {
            egui::Frame::new()
                .inner_margin(Margin::symmetric(SIDE, 12))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    ui.set_width(ui.available_width());
                    let own: Vec<Machine> = (settings.own_machines.iter()).filter_map(OwnMachine::machine).collect();
                    let chosen = crate::machines::of(&settings.own_machines, &document.design);
                    self.machine_row(ui, document, chosen.as_ref(), &own);
                    fabric_row(ui, document);
                    self.hoop_rows(ui, document, unit, chosen.as_ref());
                    ui.add_space(8.0);
                    rule(ui);
                    self.sewing_rows(ui, document, unit);
                });
        });
        // A slider let go of: however far it was dragged, it was one
        // change.
        if self.trying && !ui.input(|input| input.pointer.any_down()) {
            document.settle();
            self.trying = false;
        }
    }

    /// The machine the design is made for: its name under "Machine", in
    /// a box as wide as the panel's room (a machine's name is long),
    /// which opens the machines there are: `chosen` is the one it's
    /// made for, and `own` the person's.
    fn machine_row(&mut self, ui: &mut Ui, document: &mut Document, chosen: Option<&Machine>, own: &[Machine]) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        let name = theme::regular(12.5);
        widgets::words_at(
            ui,
            line.left_center(),
            Align2::LEFT_CENTER,
            said.machine,
            name,
            colors.text_secondary,
        );
        let shown = chosen.map_or(said.any_machine, |machine| machine.name.as_str());
        let wide = ui.available_width();
        let button = widgets::choice_box(ui, said.machine, shown, wide);
        ui.add_space(8.0);
        if let Some(picked) = self.machines.show(&button, chosen, own, true) {
            document.set_machine(picked.as_ref());
        }
    }

    /// The hoop: its size in a box that opens the sizes there are (the
    /// machine's own first, then the usual ones, then one of a size of
    /// its own); and, of one of a size of its own, its two sides to
    /// type.
    fn hoop_rows(&mut self, ui: &mut Ui, document: &mut Document, unit: Unit, machine: Option<&Machine>) {
        let said = words();
        let hoop = document.design.hoop;
        if self.seen != Some(hoop) {
            (self.custom, self.seen) = (false, Some(hoop));
        }
        let (own, usual) = hoops_offered(machine);
        let same = |other: &Hoop| machines::same_hoop(*other, hoop);
        let custom = self.custom || !own.iter().chain(&usual).any(same);
        let size = |hoop: &Hoop| said.size(hoop.width, hoop.height, unit);
        let shown = if custom {
            said.custom_hoop.to_string()
        } else {
            size(&hoop)
        };
        let room = titled(ui, said.hoop);
        let mut inside = beside(ui, said.hoop, room, true);
        let chosen = widgets::choice_box(&mut inside, said.hoop, &shown, room.width());
        // (Some: one of the sizes listed; none: one of a size of its own.)
        let asked = hoop_sizes(&chosen, (&own, &usual), hoop, Some(custom), unit);
        match asked {
            Some(Some(hoop)) => {
                document.set_hoop(hoop);
                (self.custom, self.seen) = (false, Some(document.design.hoop));
            }
            Some(None) => self.custom = true,
            None => {}
        }
        if custom {
            self.size_row(ui, document, unit);
        }
    }

    /// The two sides of a hoop of a size of its own, across and down,
    /// each in a field, with the unit they're in after them.
    fn size_row(&mut self, ui: &mut Ui, document: &mut Document, unit: Unit) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let room = titled(ui, said.hoop_size);
        let hoop = document.design.hoop;
        let font = theme::regular(12.5);
        let symbol = said.unit_symbol(unit);
        let symbol_wide = (ui.painter())
            .layout_no_wrap(symbol.to_string(), font.clone(), colors.text_secondary)
            .size()
            .x;
        let each = ((room.width() - CROSS - 6.0 - symbol_wide) / 2.0).floor();
        let top = room.center().y - FIELD / 2.0;
        let across = Rect::from_min_size(pos2(room.left(), top), vec2(each, FIELD));
        let down = Rect::from_min_size(pos2(across.right() + CROSS, top), vec2(each, FIELD));
        let between = pos2(across.right() + CROSS / 2.0, room.center().y);
        let ink = colors.text_secondary;
        widgets::words_at(ui, between, Align2::CENTER_CENTER, "×", font.clone(), ink);
        let after = pos2(down.right() + 6.0, room.center().y);
        widgets::words_at(ui, after, Align2::LEFT_CENTER, symbol, font, ink);
        let [width, height] = &mut self.sides;
        let typed = (
            side_field(ui, across, said.hoop_width, hoop.width, unit, width),
            side_field(ui, down, said.hoop_height, hoop.height, unit, height),
        );
        let set = match typed {
            (None, None) => return,
            (width, height) => Hoop::new(width.unwrap_or(hoop.width), height.unwrap_or(hoop.height)),
        };
        document.set_hoop(set);
        // (Still one of a size of its own, whatever size that is.)
        (self.custom, self.seen) = (true, Some(document.design.hoop));
    }

    /// How the whole design is sewn: the four that are on or off, and
    /// how narrow a satin the issues let pass.
    fn sewing_rows(&mut self, ui: &mut Ui, document: &mut Document, unit: Unit) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        ui.add_space(12.0);
        let title = egui::RichText::new(crate::words::capitals(said.sewing))
            .font(theme::font(11.0, SEMIBOLD))
            .color(colors.text_secondary);
        ui.add(egui::Label::new(title).selectable(false));
        ui.add_space(4.0);

        let set = document.design.settings;
        let [overlaps, threads, cap, over_fill] = said.sewing_options;
        if let Some(on) = option_row(ui, overlaps, set.remove_overlaps) {
            document.set_sewing(|settings| settings.remove_overlaps = on);
        }
        if let Some(on) = option_row(ui, threads, set.group_threads) {
            document.set_sewing(|settings| settings.group_threads = on);
        }
        if let Some(on) = option_row(ui, cap, set.cap_order) {
            document.set_sewing(|settings| settings.cap_order = on);
        }
        if let Some(on) = option_row(ui, over_fill, set.sew_over_fill) {
            document.set_sewing(|settings| settings.sew_over_fill = on);
        }

        ui.add_space(6.0);
        let top = ui.cursor().left_top();
        let narrow = set.narrow_satin;
        let shown = said.setting(narrow, 1, unit);
        let usual = broidy_engine::model::Settings::default().narrow_satin;
        let slid = slider_row(ui, said.narrow_satin, narrow, usual, 0.0..=3.0, 0.1, &shown);
        // (What it's for, to hover for on its name: the slider under it
        // is the pointer's to drag.)
        let name = Rect::from_min_size(top, vec2(ui.available_width(), 18.0));
        tip(
            ui.interact(name, ui.scope_id().with("narrow-satin"), Sense::hover()),
            said.narrow_satin_hint,
        );
        if let Some(narrow) = slid {
            document.try_sewing(|settings| settings.narrow_satin = narrow);
            self.trying = true;
        }
    }
}

/// The cloth the design is sewn on, by its kind, in a box that opens
/// the kinds there are.
fn fabric_row(ui: &mut Ui, document: &mut Document) {
    let said = words();
    let name = |fabric: Fabric| {
        let at = Fabric::ALL.iter().position(|other| *other == fabric);
        said.design_fabrics[at.unwrap_or(0)]
    };
    let now = document.design.fabric;
    let room = titled(ui, said.design_fabric);
    let mut inside = beside(ui, said.design_fabric, room, true);
    let chosen = widgets::choice_box(&mut inside, said.design_fabric, name(now), room.width());
    let mut asked = None;
    egui::Popup::menu(&chosen)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(4.0)
        .show(|ui| {
            for each in Fabric::ALL {
                if ui.add(egui::Button::new(name(each)).selected(each == now)).clicked() {
                    asked = Some(each);
                }
            }
        });
    if let Some(fabric) = asked {
        document.set_fabric(fabric);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The makers' names in a list of machines, as they come.
    fn makers_of<'a>(lines: &[Line<'a>]) -> Vec<&'a str> {
        (lines.iter())
            .filter_map(|line| match line {
                Line::Maker(maker) => Some(*maker),
                _ => None,
            })
            .collect()
    }

    /// The machines' names in a list of them, as they come.
    fn names_of<'a>(lines: &[Line<'a>]) -> Vec<&'a str> {
        (lines.iter())
            .filter_map(|line| match line {
                Line::Machine(machine) => Some(machine.name.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_machines_are_listed_under_their_makers_and_searched_by_either_name() {
        // Any machine first, then every maker's name over its machines.
        let all = listed("", &[], true);
        assert!(matches!(all[0], Line::Any));
        let makers: Vec<&str> = (all.iter())
            .filter_map(|line| match line {
                Line::Maker(maker) => Some(*maker),
                _ => None,
            })
            .collect();
        assert_eq!(makers, machines::brands());
        let count = |lines: &[Line]| lines.iter().filter(|line| matches!(line, Line::Machine(_))).count();
        assert_eq!(count(&all), machines::all().len());
        assert_eq!(all.len(), 1 + makers.len() + machines::all().len());
        // (In alphabetical order: the makers, and each one's machines.)
        assert!(matches!(
            (all[1], all[2]),
            (Line::Maker("Baby Lock"), Line::Machine(first)) if first.name == "Baby Lock Alliance"
        ));
        assert!(matches!(all[all.len() - 1], Line::Machine(last) if last.name == "ZSK Sprint 8"));

        // Searched by some of a machine's name, whatever its letters'
        // case: its maker over it, and no "any machine".
        let found = listed("  memory CRAFT 5 ", &[], true);
        assert!(matches!(found[0], Line::Maker("Janome")));
        let names: Vec<&str> = (found.iter())
            .filter_map(|line| match line {
                Line::Machine(machine) => Some(machine.name.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(names, ["Janome Memory Craft 500E", "Janome Memory Craft 550E"]);
        assert_eq!(found.len(), 3);
        // By its maker's: all of that maker's.
        let makers = listed("pfaff", &[], true);
        assert_eq!((makers.len(), count(&makers)), (12, 11));
        assert!(listed("no such machine", &[], true).is_empty());
        // The machines the list came to have, as any other: BAi's
        // three under their maker, between Baby Lock's and bernette's,
        // and Brother's Innov-is BP2100 found by some of its name.
        let at = makers_of(&all).iter().position(|maker| *maker == "BAi");
        let at = at.expect("BAi among the makers");
        assert_eq!(
            (makers_of(&all)[at - 1], makers_of(&all)[at + 1]),
            ("Baby Lock", "bernette")
        );
        let bais = listed("bai", &[], true);
        assert!(matches!(bais[0], Line::Maker("BAi")));
        assert_eq!(
            names_of(&bais),
            [
                "BAi The Mirror (15-needle)",
                "BAi The Vision (15-needle)",
                "BAi The Vision 2-Head (15-needle)"
            ]
        );
        assert_eq!(bais.len(), 4);
        let found = listed("bp2100", &[], true);
        assert!(matches!(found[0], Line::Maker("Brother")));
        assert_eq!((names_of(&found), found.len()), (vec!["Brother Innov-is BP2100"], 2));

        // The person's own come before the makers', under what
        // they're called together; and "any machine" only where it's
        // offered.
        let mine = OwnMachine::new("Garage Pfaff", Hoop::new(120.0, 120.0), &[])
            .machine()
            .unwrap();
        let own = [mine];
        let with = listed("", &own, false);
        assert!(
            matches!((with[0], with[1]), (Line::Maker("My machines"), Line::Machine(first)) if first.id == "own-garage-pfaff")
        );
        assert_eq!(with.len(), all.len() + 1);
        let found = listed("pfaff", &own, true);
        assert_eq!((found.len(), count(&found)), (14, 12));

        // The person's own are in alphabetical order too, whatever
        // order they were made in, the numbers in a name as numbers.
        let mut made: Vec<OwnMachine> = Vec::new();
        for name in ["Workshop 10", "attic Janome", "Workshop 9", "Garage Pfaff"] {
            let machine = OwnMachine::new(name, Hoop::new(120.0, 120.0), &made);
            made.push(machine);
        }
        let own: Vec<Machine> = made.iter().filter_map(OwnMachine::machine).collect();
        let with = listed("", &own, true);
        let names: Vec<&str> = (with[2..6].iter())
            .filter_map(|line| match line {
                Line::Machine(machine) => Some(machine.name.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(names, ["attic Janome", "Garage Pfaff", "Workshop 9", "Workshop 10"]);
        assert!(matches!((with[0], with[1]), (Line::Any, Line::Maker("My machines"))));
    }

    #[test]
    fn a_machines_hoops_come_before_the_usual_sizes_it_hasnt() {
        // For any machine: the usual sizes.
        let (own, usual) = hoops_offered(None);
        assert!(own.is_empty());
        assert_eq!(usual, Hoop::SIZES);
        // For a machine: its own, the usual one first; and the usual
        // sizes, but for those it has.
        let janome = machines::find("janome-550e").unwrap();
        let (own, usual) = hoops_offered(Some(janome));
        assert_eq!(own, janome.hoops);
        assert_eq!(own[0], Hoop::new(200.0, 360.0));
        assert!(own.contains(&Hoop::new(200.0, 200.0)) && !usual.contains(&Hoop::new(200.0, 200.0)));
        assert!(!usual.contains(&Hoop::new(140.0, 200.0)) && usual.contains(&Hoop::new(100.0, 100.0)));
        assert_eq!(usual.len(), Hoop::SIZES.len() - 2);
    }

    #[test]
    fn a_hoops_side_is_typed_in_the_unit_shown_and_kept_in_millimetres() {
        assert_eq!(side_typed("120", Unit::Millimeters), Some(120.0));
        assert_eq!(side_typed(" 62,5 mm ", Unit::Millimeters), Some(62.5));
        assert_eq!(side_typed("12.5", Unit::Centimeters), Some(125.0));
        assert_eq!(side_typed("4 in", Unit::Inches), Some(101.6));
        // No shorter than a hoop's side can be, and no longer.
        assert_eq!(side_typed("3", Unit::Millimeters), Some(10.0));
        assert_eq!(side_typed("5000", Unit::Millimeters), Some(1000.0));
        for none in ["", "wide", "-20", "0", "1e999"] {
            assert_eq!(side_typed(none, Unit::Millimeters), None, "{none}");
        }
    }

    #[test]
    fn the_foot_says_the_machines_file_and_shortest_stitch_or_the_hoops_size() {
        let mut document = Document::new("made for");
        let summary = |document: &Document, unit: Unit| summary(document, unit, &[]);
        assert_eq!(summary(&document, Unit::Millimeters), "100 × 100 mm");
        // A machine with a shortest stitch of its own.
        assert!(document.set_machine(machines::find("brother-pr")));
        assert_eq!(summary(&document, Unit::Millimeters), "PES · shortest stitch 0.4 mm");
        // One whose file the engine doesn't write: the shortest stitch
        // the design has.
        assert!(document.set_machine(machines::find("viking-jade-35")));
        assert_eq!(summary(&document, Unit::Millimeters), "shortest stitch 0.4 mm");
        // For any machine again: the hoop it was left with.
        assert!(document.set_machine(None));
        assert_eq!(summary(&document, Unit::Millimeters), "150 × 240 mm");
        assert_eq!(summary(&document, Unit::Inches), "5.91 × 9.45 in");
    }
}
