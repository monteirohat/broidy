//! The Settings window: what's set once for this computer, whatever
//! the design. Down its left, its four parts; beside them, the one
//! that's chosen:
//!
//! - **General:** the language the app speaks, the unit sizes are
//!   shown in, and whether a newer version is looked for as the app
//!   opens (and looking for one now).
//! - **Appearance:** light, dark or as the computer is; how large
//!   everything in the window is drawn; what the cloth shows,
//!   whatever the design (what the eye in the foot turns on and off);
//!   and how thick thread is drawn on it, and where its light is from.
//! - **Agent:** whether the app has its AI features at all; the agent
//!   the Agent panel talks to; and the MCP server, on or off as the
//!   app opens, with its address.
//! - **Machines:** the machine a new design is made for; and the
//!   person's own machines, each a name, its hoops, the file it reads
//!   and a shortest stitch, made new or as a copy of one of the list.
//!
//! Everything is so as it's set: there's nothing to confirm, and Done
//! (or Escape) puts the window away.

use crate::agents;
use crate::app::Command;
use crate::assistant::OFFERED;
use crate::document::HOOP_SIDES;
use crate::document_panel::{MachinePicker, hoop_sizes, hoops_offered};
use crate::icons::{self, Icon};
use crate::machines::{HOOPS_MOST, LEAST_STITCH, NAME_LONG, OwnMachine};
use crate::script_fonts::Writing;
use crate::settings::{Appearance, INTERFACE_SIZES, Settings};
use crate::stitch::beside;
use crate::theme::{self, BOLD, MEDIUM, SEMIBOLD};
use crate::unit::Unit;
use crate::update;
use crate::widgets;
use crate::words::{Language, words};
use broidy_engine::formats::Format;
use broidy_engine::machines::Machine;
use broidy_engine::model::Hoop;
use eframe::egui::{
    self, Align, Align2, CornerRadius, Key, Layout, Margin, Modifiers, Rect, Response, Role, Sense, Stroke, StrokeKind,
    Ui, Vec2, WidgetInfo, pos2, vec2,
};

/// How wide and how tall the window is, how wide the list of its
/// parts, and how far in from its edges what it shows is.
const WIDE: f32 = 740.0;
const TALL: f32 = 520.0;
const PARTS: f32 = 184.0;
const ROOM: f32 = 22.0;
/// How tall a row with a setting in it is, and one of a list.
const ROW: f32 = 38.0;
const LINE: f32 = 34.0;
/// How tall a field something is typed in is, and how wide the box a
/// setting is chosen in.
const FIELD: f32 = 26.0;
const CHOICE: f32 = 230.0;

/// One of the window's parts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Section {
    #[default]
    General,
    Appearance,
    Agent,
    Machines,
}

impl Section {
    /// Each of them, in the order they're listed.
    pub const ALL: [Section; 4] = [Section::General, Section::Appearance, Section::Agent, Section::Machines];

    pub fn name(self) -> &'static str {
        let at = Section::ALL.iter().position(|other| *other == self);
        words().settings.sections[at.unwrap_or(0)]
    }

    fn icon(self) -> Icon {
        match self {
            Section::General => Icon::General,
            Section::Appearance => Icon::Colors,
            Section::Agent => Icon::Assistant,
            Section::Machines => Icon::Machines,
        }
    }
}

/// What the window shows of the app that isn't in its settings.
pub struct Shown {
    /// How the MCP server is, and where an agent reaches it.
    pub server: agents::State,
    pub address: Option<String>,
    /// Whether the rulers are shown along the work area.
    pub rulers: bool,
    /// The hoop of the design that's showing: a new machine's first.
    pub hoop: Hoop,
}

/// What the window asks of the app: what it can't do to the settings
/// alone.
#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    /// Something there's a command for.
    Run(Command),
    /// The language was set: the app is to speak it.
    Speak,
    /// Light or dark, or how large the window's contents are, was set.
    Look,
    /// The AI features turned on, or off.
    Ai(bool),
    /// The MCP server turned on, or off.
    Server(bool),
    /// The server's own window, which says how an agent is given it:
    /// in place of this one.
    Connect,
}

/// One of the person's machines as it's being typed: its name, its
/// hoops' sides and its shortest stitch, as the fields have them.
struct Typed {
    id: String,
    name: String,
    hoops: Vec<[String; 2]>,
    least: String,
}

impl Typed {
    fn of(machine: &OwnMachine, unit: Unit) -> Typed {
        let said = words();
        let side = |mm: f64| said.figure(unit.of(mm), unit.places());
        Typed {
            id: machine.id.clone(),
            name: machine.name.clone(),
            hoops: (machine.hoops.iter())
                .map(|[across, down]| [side(*across), side(*down)])
                .collect(),
            least: machine.min_stitch.map_or(String::new(), |least| said.figure(least, 2)),
        }
    }
}

/// A length as it was typed, in a unit: a number, with a comma or a
/// point in it, and with or without the unit after it; in millimetres.
fn length_typed(typed: &str, unit: Unit) -> Option<f64> {
    let figures = typed.trim().trim_end_matches(char::is_alphabetic).trim_end();
    let length: f64 = figures.replace(',', ".").parse().ok()?;
    (length.is_finite() && length > 0.0).then_some(length * unit.mm())
}

/// The Settings window, while it's open.
#[derive(Default)]
pub struct SettingsWindow {
    section: Section,
    /// The lists of machines: the one new designs are made for, and
    /// the one to copy.
    for_new: MachinePicker,
    copying: MachinePicker,
    /// The one of the person's machines that's picked, as it's typed.
    typed: Option<Typed>,
    /// One of its fields has the keys.
    typing: bool,
    /// The server's address was copied just now.
    copied: Option<std::time::Instant>,
}

/// A part's title: small, in capitals, quiet.
fn group(ui: &mut Ui, name: &str) {
    let colors = theme::palette(ui.ctx());
    ui.add_space(10.0);
    let title = egui::RichText::new(crate::words::capitals(name))
        .font(theme::font(11.0, SEMIBOLD))
        .color(colors.text_secondary);
    ui.add(egui::Label::new(title).selectable(false));
    ui.add_space(2.0);
}

/// Words about what's over them: small and quiet, on as many lines as
/// they take.
fn note(ui: &mut Ui, text: &str) {
    let colors = theme::palette(ui.ctx());
    let words = egui::RichText::new(text)
        .font(theme::regular(12.0))
        .color(colors.text_secondary);
    ui.add(egui::Label::new(words).wrap().selectable(false));
    ui.add_space(6.0);
}

/// A line across, between a part's groups.
fn rule(ui: &mut Ui) {
    let colors = theme::palette(ui.ctx());
    ui.add_space(8.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, colors.divider));
    ui.add_space(4.0);
}

/// A row with a setting's name at its left: gives somewhere to put
/// what it's set by, from the row's right.
pub(crate) fn row(ui: &mut Ui, title: &str) -> Ui {
    let colors = theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    if ui.is_rect_visible(rect) {
        let font = theme::font(13.0, MEDIUM);
        widgets::words_at(ui, rect.left_center(), Align2::LEFT_CENTER, title, font, colors.text);
    }
    beside(ui, title, rect, true)
}

/// A row with something that's on or off: its name, and a switch at
/// its right. Gives what it's switched to, when it is.
fn switch_row(ui: &mut Ui, name: &str, on: bool) -> Option<bool> {
    let mut inside = row(ui, name);
    widgets::switch(&mut inside, name, on).clicked().then_some(!on)
}

/// A row with a box that says what's chosen of a few, which opens them
/// to choose from: `chosen` is the one that is. Gives the one picked,
/// when one is.
fn choice_row(ui: &mut Ui, title: &str, choices: &[&str], chosen: usize) -> Option<usize> {
    let choices: Vec<(&str, Option<Writing>)> = choices.iter().map(|choice| (*choice, None)).collect();
    choice_row_written(ui, title, &choices, chosen)
}

/// As [`choice_row`], with the writing each choice is in, where that's
/// one a font of the computer's draws: the choice is listed in that
/// writing's own font, whichever writing the window has first.
fn choice_row_written(ui: &mut Ui, title: &str, choices: &[(&str, Option<Writing>)], chosen: usize) -> Option<usize> {
    let mut inside = row(ui, title);
    let shown = choices.get(chosen).map_or("", |(choice, _)| *choice);
    let button = widgets::choice_box(&mut inside, title, shown, CHOICE);
    let mut picked = None;
    egui::Popup::menu(&button)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(4.0)
        .show(|ui| {
            ui.set_min_width(CHOICE - 16.0);
            for (at, (choice, writing)) in choices.iter().enumerate() {
                let said = match writing {
                    Some(writing) => egui::RichText::new(*choice).family(writing.family()),
                    None => egui::RichText::new(*choice),
                };
                if ui.add(egui::Button::new(said).selected(at == chosen)).clicked() {
                    picked = Some(at);
                }
            }
        });
    picked.filter(|picked| *picked != chosen)
}

/// A field something is typed in, `wide` across, where the layout puts
/// it next: on the field's ground, with the accent round it while it
/// has the keys, all of it picked as they're given. `name` is what
/// it's told by; `hint` is what it says while it's empty.
pub(crate) fn field(ui: &mut Ui, wide: f32, name: &str, id: egui::Id, text: &mut String, hint: &str) -> Response {
    let colors = theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(wide, FIELD), Sense::hover());
    let keyed = ui.memory(|memory| memory.has_focus(id));
    let corners = CornerRadius::same(7);
    ui.painter().rect_filled(rect, corners, colors.field);
    let edge = if keyed {
        Stroke::new(1.5, colors.accent)
    } else {
        Stroke::new(1.0, colors.divider)
    };
    ui.painter().rect_stroke(rect, corners, edge, StrokeKind::Inside);
    let room = rect.shrink2(vec2(8.0, 0.0));
    let within = egui::UiBuilder::new()
        .max_rect(room)
        .layout(Layout::left_to_right(Align::Center));
    let mut inside = ui.new_child(within);
    inside.spacing_mut().interact_size.y = room.height();
    let hint = egui::RichText::new(hint)
        .font(theme::regular(12.5))
        .color(colors.text_secondary);
    let output = egui::TextEdit::singleline(text)
        .id(id)
        .font(theme::font(12.5, MEDIUM))
        .text_color(colors.text)
        .hint_text(hint)
        .frame(egui::Frame::NONE)
        .margin(Margin::ZERO)
        .desired_width(room.width())
        .min_size(room.size())
        .align(Align2::LEFT_CENTER)
        .show(&mut inside);
    let response = output.response.response;
    response.widget_info(|| {
        let mut told = WidgetInfo::text_edit(true, &*text, &*text, "");
        told.label = Some(name.to_string());
        told
    });
    // Given the keys, all of it is picked: what's typed takes the place
    // of what's there (once the press that gave them is over).
    let whole = id.with("whole");
    if response.gained_focus() {
        ui.data_mut(|data| data.insert_temp(whole, true));
    }
    let waits = ui.data(|data| data.get_temp::<bool>(whole)).unwrap_or(false);
    if waits && !ui.input(|input| input.pointer.any_down()) {
        let mut state = output.state;
        let all = egui::text_selection::CCursorRange::select_all_str(text);
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), id);
        ui.data_mut(|data| data.remove_temp::<bool>(whole));
        ui.ctx().request_repaint();
    }
    response
}

impl SettingsWindow {
    /// The window, opened at one of its parts.
    pub fn at(section: Section) -> SettingsWindow {
        SettingsWindow {
            section,
            ..SettingsWindow::default()
        }
    }

    /// The part that's showing.
    pub fn section(&self) -> Section {
        self.section
    }

    /// Shows the window over everything else. Gives what it asks of
    /// the app, and whether it's done with: put away.
    pub fn show(&mut self, ctx: &egui::Context, settings: &mut Settings, shown: &Shown) -> (Vec<Asked>, bool) {
        let colors = theme::palette(ctx);
        let said = words();
        let mut asked = Vec::new();
        let mut done = false;
        // (As the frame begins: Escape, or a press away, that leaves a
        // field or puts a list away isn't the window's too.)
        let typed_before = std::mem::take(&mut self.typing);
        let open_before = egui::Popup::is_any_open(ctx);
        let frame = egui::Frame::popup(&ctx.global_style())
            .inner_margin(Margin::ZERO)
            .corner_radius(theme::TILE);
        let modal = egui::Modal::new(egui::Id::unique("settings"))
            .frame(frame)
            .show(ctx, |ui| {
                // (No taller than the window it's over has room for.)
                let tall = TALL.min(ui.ctx().content_rect().height() - 60.0).max(320.0);
                let (whole, _) = ui.allocate_exact_size(vec2(WIDE, tall), Sense::hover());
                let parts = Rect::from_min_max(whole.min, pos2(whole.left() + PARTS, whole.bottom()));
                let rest = Rect::from_min_max(pos2(parts.right(), whole.top()), whole.max);
                ui.painter()
                    .vline(parts.right(), whole.y_range(), Stroke::new(1.0, colors.divider));

                // Down the left: what the window is, and its parts.
                let within = egui::UiBuilder::new()
                    .id_salt("parts")
                    .max_rect(parts.shrink2(vec2(10.0, 16.0)));
                let mut list = ui.new_child(within);
                list.spacing_mut().item_spacing = vec2(0.0, 2.0);
                let title = egui::RichText::new(said.settings.title)
                    .font(theme::font(16.0, BOLD))
                    .color(colors.text);
                list.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.add(egui::Label::new(title).selectable(false));
                });
                list.add_space(12.0);
                for section in Section::ALL {
                    if part(&mut list, section, section == self.section).clicked() {
                        self.section = section;
                    }
                }

                // Beside them: the part chosen, under its name, over Done.
                let foot = Rect::from_min_max(pos2(rest.left(), rest.bottom() - 56.0), rest.max);
                let head = Rect::from_min_max(rest.min, pos2(rest.right(), rest.top() + 58.0));
                let font = theme::font(18.0, BOLD);
                let at = pos2(head.left() + ROOM, head.center().y + 4.0);
                widgets::words_at(ui, at, Align2::LEFT_CENTER, self.section.name(), font, colors.text);
                let body = Rect::from_min_max(pos2(rest.left(), head.bottom()), pos2(rest.right(), foot.top()));
                let within = egui::UiBuilder::new().id_salt("part").max_rect(body);
                let mut part = ui.new_child(within);
                egui::ScrollArea::vertical()
                    .id_salt(("settings", self.section))
                    .auto_shrink(false)
                    .show(&mut part, |ui| {
                        egui::Frame::new()
                            .inner_margin(Margin::symmetric(ROOM as i8, 0))
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                ui.set_width(ui.available_width());
                                match self.section {
                                    Section::General => general(ui, settings, &mut asked),
                                    Section::Appearance => appearance(ui, settings, shown, &mut asked),
                                    Section::Agent => self.agent(ui, settings, shown, &mut asked),
                                    Section::Machines => self.machines(ui, settings, shown),
                                }
                                ui.add_space(12.0);
                            });
                    });
                ui.painter()
                    .hline(rest.x_range(), foot.top(), Stroke::new(1.0, colors.divider));
                let within = egui::UiBuilder::new()
                    .id_salt("foot")
                    .max_rect(foot.shrink2(vec2(ROOM, 0.0)))
                    .layout(Layout::right_to_left(Align::Center));
                let mut foot = ui.new_child(within);
                done = widgets::capsule(&mut foot, said.done, true, true).clicked();
            });
        // Escape puts it away, unless something in it is being typed
        // (there, it leaves the field) or one of its lists is open
        // (it's the list that's put away); and so does a press beside
        // the window.
        let busy = typed_before || self.typing || open_before || egui::Popup::is_any_open(ctx);
        let left = !busy && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        let away = !open_before && modal.backdrop_response.clicked();
        (asked, done || left || away)
    }

    /// Whether the app has its AI features; and, while it has: the
    /// agent the Agent panel talks to, and the MCP server.
    fn agent(&mut self, ui: &mut Ui, settings: &mut Settings, shown: &Shown, asked: &mut Vec<Asked>) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let on = !settings.ai_off;
        if let Some(on) = switch_row(ui, said.settings.ai_features, on) {
            asked.push(Asked::Ai(on));
        }
        note(ui, said.assistant.turn_off_tip);
        if !on {
            return;
        }
        rule(ui);
        let names: Vec<&str> = OFFERED.iter().map(|agent| agent.name()).collect();
        let chosen = OFFERED
            .iter()
            .position(|agent| settings.assistant.as_deref() == Some(agent.key()));
        // (None chosen yet: the box says so, and no row is checked.)
        let mut inside = row(ui, said.settings.panel_agent);
        let title = said.settings.panel_agent;
        let now = chosen.map_or(said.settings.no_agent, |at| names[at]);
        let button = widgets::choice_box(&mut inside, title, now, CHOICE);
        egui::Popup::menu(&button)
            .align(egui::RectAlign::BOTTOM_END)
            .gap(4.0)
            .show(|ui| {
                ui.set_min_width(CHOICE - 16.0);
                for (at, agent) in OFFERED.iter().enumerate() {
                    let named = egui::Button::new(agent.name()).selected(chosen == Some(at));
                    if ui.add(named).clicked() {
                        settings.assists_with(agent.key());
                    }
                }
            });

        rule(ui);
        group(ui, said.mcp_server);
        if let Some(runs) = switch_row(ui, said.settings.server_at_start, settings.mcp_server) {
            asked.push(Asked::Server(runs));
        }
        note(ui, said.mcp_about);
        // How it is now; and, while it runs, where an agent reaches
        // it, to copy.
        let (how, ink) = agents::said_of(&shown.server, ui);
        let (line, told) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
        told.widget_info(|| WidgetInfo::labeled(Role::Label, true, &how));
        let dot = pos2(line.left() + 5.0, line.center().y);
        ui.painter().circle_filled(dot, 4.0, ink);
        let font = theme::font(12.5, MEDIUM);
        let at = pos2(line.left() + 16.0, line.center().y);
        widgets::words_at(ui, at, Align2::LEFT_CENTER, &how, font, colors.text);
        if let Some(address) = &shown.address {
            let mut inside = row(ui, said.mcp_address);
            let lately = (self.copied).is_some_and(|at| at.elapsed() < std::time::Duration::from_secs(2));
            let word = if lately { said.copied } else { said.copy };
            if widgets::capsule(&mut inside, word, false, true).clicked() {
                ui.ctx().copy_text(address.clone());
                self.copied = Some(std::time::Instant::now());
            }
            if lately {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
            }
            inside.add_space(6.0);
            let room = inside.available_width() - 110.0;
            let words = widgets::fitted(&inside, address, theme::regular(12.0), colors.text_secondary, room);
            let (rect, told) = inside.allocate_exact_size(words.size(), Sense::hover());
            told.widget_info(|| WidgetInfo::labeled(Role::Label, true, address));
            inside.painter().galley(rect.min, words, colors.text_secondary);
        }
        ui.add_space(6.0);
        if widgets::capsule(ui, said.settings.connect_an_agent, false, true).clicked() {
            asked.push(Asked::Connect);
        }
    }

    /// The machine a new design is made for; and the person's own, in
    /// a list, with the one that's picked to change under it.
    fn machines(&mut self, ui: &mut Ui, settings: &mut Settings, shown: &Shown) {
        let said = words();
        let unit = settings.unit;
        let own: Vec<Machine> = (settings.own_machines.iter()).filter_map(OwnMachine::machine).collect();

        // What new designs are made for.
        let chosen = settings.new_designs_machine();
        let mut inside = row(ui, said.settings.new_designs_for);
        let now = chosen
            .as_ref()
            .map_or(said.any_machine, |machine| machine.name.as_str());
        let button = widgets::choice_box(&mut inside, said.settings.new_designs_for, now, CHOICE + 40.0);
        if let Some(picked) = self.for_new.show(&button, chosen.as_ref(), &own, true) {
            settings.makes_for(picked.as_ref().map(|machine| machine.id.as_str()));
        }
        // And the hoop they're in: one of that machine's, its usual one
        // until another is chosen, or one of the sizes hoops come in.
        let hoop = settings.new_designs_hoop();
        let mut inside = row(ui, said.hoop);
        let size = said.size(hoop.width, hoop.height, unit);
        let button = widgets::choice_box(&mut inside, said.hoop, &size, CHOICE + 40.0);
        let (theirs, usual) = hoops_offered(settings.new_designs_machine().as_ref());
        if let Some(Some(picked)) = hoop_sizes(&button, (&theirs, &usual), hoop, None, unit) {
            settings.makes_in(picked);
        }
        note(ui, said.settings.new_designs_about);
        rule(ui);

        // The person's own: a line each, the one picked to change on
        // the accent's wash, with another of it and none of it at its
        // right.
        group(ui, said.settings.my_machines);
        let mut list = settings.own_machines.clone();
        let picked = self.typed.as_ref().map(|typed| typed.id.clone());
        let mut pick = None;
        let (mut copy, mut delete) = (None, None);
        if list.is_empty() {
            ui.add_space(4.0);
            note(ui, said.settings.no_machines);
        }
        for (at, machine) in list.iter().enumerate() {
            let is_picked = picked.as_deref() == Some(machine.id.as_str());
            match machine_line(ui, machine, unit, is_picked) {
                Some(Line::Pick) => pick = Some(at),
                Some(Line::Copy) => copy = Some(at),
                Some(Line::Delete) => delete = Some(at),
                None => {}
            }
        }
        ui.add_space(8.0);
        let mut made = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if widgets::capsule(ui, said.settings.new_machine, false, true).clicked() {
                made = Some(OwnMachine::new(said.settings.a_machine, shown.hoop, &list));
            }
            // One of the list, the person's own among them, to copy.
            let button = widgets::capsule(ui, said.settings.copy_listed, false, true);
            if let Some(Some(of)) = self.copying.show(&button, None, &own, false) {
                let name = said.settings.copy_of.replace("{}", &of.name);
                made = Some(OwnMachine::copy_of(&of, &name, &list));
            }
        });
        if let Some(at) = copy {
            let of = list[at].clone();
            let name = said.settings.copy_of.replace("{}", &of.name);
            if let Some(machine) = of.machine() {
                made = Some(OwnMachine::copy_of(&machine, &name, &list));
            }
        }
        if let Some(at) = delete {
            let gone = list.remove(at);
            if picked.as_deref() == Some(gone.id.as_str()) {
                self.typed = None;
            }
        }
        if let Some(made) = made {
            self.typed = Some(Typed::of(&made, unit));
            list.push(made);
        }
        if let Some(at) = pick {
            // (Picked again, it's put away.)
            let again = picked.as_deref() == Some(list[at].id.as_str());
            self.typed = (!again).then(|| Typed::of(&list[at], unit));
        }

        // The one that's picked, to change.
        let editing = (self.typed.as_ref()).and_then(|typed| list.iter().position(|machine| machine.id == typed.id));
        if let (Some(at), Some(typed)) = (editing, self.typed.as_mut()) {
            rule(ui);
            self.typing = edit(ui, &mut list[at], typed, unit);
            // What's read in its fields is what's kept, once the keys
            // have left them.
            if !self.typing {
                *typed = Typed::of(&list[at], unit);
            }
        } else {
            self.typed = None;
        }
        settings.keeps_machines(list);
    }
}

/// One of the window's parts, in the list of them: its icon and its
/// name, on the accent's wash and in the accent while it's the one
/// showing.
fn part(ui: &mut Ui, section: Section, chosen: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let name = section.name();
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), LINE), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, name));
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(8);
        if chosen {
            ui.painter().rect_filled(rect, corners, colors.accent_wash_soft());
        } else if response.is_pointer_button_down_on() {
            ui.painter().rect_filled(rect, corners, colors.pressed_fill());
        } else if response.hovered() {
            ui.painter().rect_filled(rect, corners, colors.quiet_fill());
        }
        let ink = if chosen { colors.accent } else { colors.text };
        let picture = Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(16.0));
        icons::paint(ui.painter(), section.icon(), picture, ink);
        let font = theme::font(13.5, if chosen { SEMIBOLD } else { MEDIUM });
        let at = pos2(rect.left() + 36.0, rect.center().y);
        widgets::words_at(ui, at, Align2::LEFT_CENTER, name, font, ink);
    }
    response
}

/// The language, the unit, and the looking for a newer version.
fn general(ui: &mut Ui, settings: &mut Settings, asked: &mut Vec<Asked>) {
    let said = words();
    // The language: the computer's, or one the app speaks, each called
    // as it calls itself. (One this computer has no font to write isn't
    // among them.)
    let offered = Language::offered();
    let mut languages = vec![(said.settings.language_of_computer, None)];
    languages.extend(offered.iter().map(|language| (language.name(), language.writing())));
    let spoken = (settings.language.as_deref())
        .and_then(Language::of_code)
        .and_then(|language| offered.iter().position(|other| *other == language));
    let chosen = spoken.map_or(0, |at| at + 1);
    if let Some(picked) = choice_row_written(ui, said.settings.language, &languages, chosen) {
        let code = picked.checked_sub(1).map(|at| offered[at].code());
        settings.speaks(code);
        asked.push(Asked::Speak);
    }
    let units: Vec<String> = Unit::ALL.iter().map(|unit| said.unit_name(*unit)).collect();
    let units: Vec<&str> = units.iter().map(String::as_str).collect();
    let chosen = Unit::ALL.iter().position(|unit| *unit == settings.unit);
    if let Some(picked) = choice_row(ui, said.unit, &units, chosen.unwrap_or(0)) {
        settings.shows_in(Unit::ALL[picked]);
    }
    rule(ui);
    group(ui, said.settings.updates);
    if let Some(asks) = switch_row(ui, said.settings.updates_at_start, !settings.updates_unasked) {
        settings.asks_for_updates(asks);
    }
    let downloads = settings.downloads_updates_by_themselves();
    if let Some(downloads) = switch_row(ui, said.settings.download_updates, downloads) {
        settings.downloads_updates(downloads);
    }
    let mut inside = row(ui, &said.version_is(update::VERSION));
    if widgets::capsule(&mut inside, said.settings.check_now, false, true).clicked() {
        asked.push(Asked::Run(Command::CheckForUpdates));
    }
}

/// Light or dark, how large the window's contents are, and what the
/// cloth shows.
fn appearance(ui: &mut Ui, settings: &mut Settings, shown: &Shown, asked: &mut Vec<Asked>) {
    let said = words();
    let mut inside = row(ui, said.settings.theme);
    let mut chosen = (Appearance::ALL.iter())
        .position(|other| *other == settings.appearance)
        .unwrap_or(0);
    if widgets::segmented(&mut inside, "theme", &said.settings.themes, &mut chosen, 260.0) {
        settings.appears(Appearance::ALL[chosen]);
        asked.push(Asked::Look);
    }
    let mut inside = row(ui, said.settings.interface_size);
    let sizes: Vec<String> = INTERFACE_SIZES.iter().map(|size| format!("{size}%")).collect();
    let sizes: Vec<&str> = sizes.iter().map(String::as_str).collect();
    let now = settings.interface_size();
    let mut chosen = INTERFACE_SIZES.iter().position(|size| *size == now).unwrap_or(1);
    if widgets::segmented(&mut inside, "interface-size", &sizes, &mut chosen, 320.0) {
        settings.sizes_interface(INTERFACE_SIZES[chosen]);
        asked.push(Asked::Look);
    }
    note(ui, said.settings.interface_size_about);
    rule(ui);
    // What the eye in the foot turns on and off that's the app's to
    // remember, in its order.
    group(ui, said.settings.on_the_cloth);
    let look = settings.look;
    for (name, on, command) in [
        (said.rulers, shown.rulers, Command::Rulers),
        (said.view_needle_points, look.needle_points, Command::NeedlePoints),
        (said.view_jump_stitches, look.jumps, Command::JumpStitches),
        (
            said.view_realistic_thread,
            look.realistic_thread,
            Command::RealisticThread,
        ),
        (said.view_sewing_order, look.sewing_order, Command::SewingOrder),
        (said.view_sewing_area, look.sewing_area, Command::SewingArea),
    ] {
        if switch_row(ui, name, on).is_some() {
            asked.push(Asked::Run(command));
        }
    }
    // How thread is drawn on the cloth, as the eye has it: how thick,
    // and lit from where.
    rule(ui);
    group(ui, said.thread_look);
    thread(ui, settings);
    note(ui, said.settings.thread_about);
}

/// How thick thread is drawn, its slider with what it's at beside it;
/// and where its light comes from, of nine, the one it's from said
/// under its name.
fn thread(ui: &mut Ui, settings: &mut Settings) {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let look = settings.look;
    let shown = said.setting(look.thickness_mm(), 2, settings.unit);
    let mut inside = row(ui, said.thread_thickness);
    let figure = egui::RichText::new(&shown)
        .font(theme::regular(12.5))
        .color(colors.text_secondary);
    inside.add_sized(vec2(58.0, ROW), egui::Label::new(figure).selectable(false));
    if let Some(other) = crate::look::thickness(&mut inside, look, &shown, CHOICE - 62.0) {
        settings.looks(other);
    }
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), 3.0 * widgets::LIGHT_APART + 8.0),
        Sense::hover(),
    );
    if ui.is_rect_visible(rect) {
        let font = theme::font(13.0, MEDIUM);
        let at = rect.left_center() - vec2(0.0, 8.0);
        widgets::words_at(ui, at, Align2::LEFT_CENTER, said.thread_light, font, colors.text);
        let from = said.lights[look.light.index()];
        let at = rect.left_center() + vec2(0.0, 9.0);
        let font = theme::regular(12.0);
        widgets::words_at(ui, at, Align2::LEFT_CENTER, from, font, colors.text_secondary);
    }
    let middle = pos2(rect.right() - 4.0 - 1.5 * widgets::LIGHT_APART, rect.center().y);
    if let Some(light) = widgets::lights(ui, middle, look.light) {
        settings.looks(crate::settings::Look { light, ..look });
    }
}

/// What was asked of one of the person's machines in the list.
enum Line {
    Pick,
    Copy,
    Delete,
}

/// One of the person's machines, in the list of them: its name, and
/// after it its first hoop and the file it reads; at the line's right,
/// another of it and none of it.
fn machine_line(ui: &mut Ui, machine: &OwnMachine, unit: Unit, picked: bool) -> Option<Line> {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), LINE), Sense::hover());
    let buttons = rect.right() - 4.0 - 2.0 * 28.0;
    let main = Rect::from_min_max(rect.min, pos2(buttons, rect.bottom()));
    let within = ui.scope_id().with(("own-machine", &machine.id));
    let response = ui.interact(main, within, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, picked, &machine.name));
    let mut asked = response.clicked().then_some(Line::Pick);
    let corners = CornerRadius::same(8);
    if picked {
        ui.painter().rect_filled(rect, corners, colors.accent_wash_soft());
    } else if response.hovered() {
        ui.painter().rect_filled(rect, corners, colors.quiet_fill());
    }
    // What it is, in a few words: its first hoop, and the file.
    let mut about: Vec<String> = Vec::new();
    if let Some([across, down]) = machine.hoops.first() {
        about.push(said.size(*across, *down, unit));
    }
    about.extend(machine.format().map(|format| format.extension().to_uppercase()));
    let about = about.join(" · ");
    let quiet = (ui.painter()).layout_no_wrap(about, theme::regular(11.5), colors.text_secondary);
    let room = (buttons - rect.left() - 10.0 - quiet.size().x - 16.0).max(40.0);
    let font = theme::font(13.0, if picked { SEMIBOLD } else { MEDIUM });
    let name = widgets::fitted(ui, &machine.name, font, colors.text, room);
    let after = rect.left() + 10.0 + name.size().x + 10.0;
    let middle = rect.center().y;
    ui.painter().galley(
        pos2(rect.left() + 10.0, middle - name.size().y / 2.0),
        name,
        colors.text,
    );
    ui.painter()
        .galley(pos2(after, middle - quiet.size().y / 2.0), quiet, colors.text_secondary);

    let place = |k: f32| Rect::from_min_size(pos2(buttons + k * 28.0, rect.top()), vec2(28.0, rect.height()));
    let within = egui::UiBuilder::new()
        .id_salt(("own-machine-buttons", &machine.id))
        .max_rect(place(0.0).union(place(1.0)))
        .layout(Layout::left_to_right(Align::Center));
    let mut inside = ui.new_child(within);
    inside.spacing_mut().item_spacing = Vec2::ZERO;
    let copy = format!("{} {}", said.settings.duplicate, machine.name);
    if widgets::icon_button(&mut inside, Icon::Copy, &copy, 28.0).clicked() {
        asked = Some(Line::Copy);
    }
    let delete = format!("{} {}", said.delete, machine.name);
    if widgets::icon_button_tinted(&mut inside, Icon::Delete, &delete, 28.0, colors.error, true).clicked() {
        asked = Some(Line::Delete);
    }
    asked
}

/// One of the person's machines, to change: its name, its hoops (each
/// its two sides, in the unit sizes are shown in), the file it reads
/// and its shortest stitch. What's typed is the machine's as soon as
/// it can be read. True, while one of its fields has the keys.
fn edit(ui: &mut Ui, machine: &mut OwnMachine, typed: &mut Typed, unit: Unit) -> bool {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let within = ui.scope_id().with(("machine", &machine.id));
    let mut typing = false;

    // Its name: never none, and no longer than a name is.
    let mut inside = row(ui, said.name);
    let name = field(
        &mut inside,
        CHOICE + 40.0,
        said.name,
        within.with("name"),
        &mut typed.name,
        "",
    );
    typing |= name.has_focus();
    if name.changed() {
        let named: String = typed.name.trim().chars().take(NAME_LONG).collect();
        if !named.is_empty() {
            machine.name = named;
        }
    }

    // Its hoops: across and down, the first the one a design starts
    // in; any other is made the first, or taken away.
    group(ui, said.settings.hoops);
    let symbol = said.unit_symbol(unit);
    let side = |mm: f64| mm.clamp(*HOOP_SIDES.start(), *HOOP_SIDES.end());
    let (mut first, mut gone) = (None, None);
    let several = machine.hoops.len() > 1;
    for at in 0..machine.hoops.len().min(typed.hoops.len()) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), LINE), Sense::hover());
        let mut inside = beside(ui, "hoop", rect, false);
        inside.spacing_mut().item_spacing.x = 6.0;
        let font = theme::regular(12.5);
        let ink = colors.text_secondary;
        let quiet = |ui: &mut Ui, text: &str| {
            let words = egui::RichText::new(text).font(font.clone()).color(ink);
            ui.add(egui::Label::new(words).selectable(false));
        };
        for (which, name) in [(0, said.hoop_width), (1, said.hoop_height)] {
            if which == 1 {
                quiet(&mut inside, "×");
            }
            let told = format!("{name} {}", at + 1);
            let id = within.with(("hoop", at, which));
            let typed_side = &mut typed.hoops[at][which];
            let response = field(&mut inside, 74.0, &told, id, typed_side, "");
            typing |= response.has_focus();
            if response.changed()
                && let Some(mm) = length_typed(typed_side, unit)
            {
                machine.hoops[at][which] = side(mm);
            }
        }
        quiet(&mut inside, symbol);
        if several {
            inside.add_space(6.0);
            if at > 0 {
                let does = format!("{} {}", said.move_up, at + 1);
                if widgets::icon_button(&mut inside, Icon::Up, &does, 26.0).clicked() {
                    first = Some(at);
                }
            }
            let does = format!("{} {}", said.settings.remove_hoop, at + 1);
            if widgets::icon_button(&mut inside, Icon::Close, &does, 26.0).clicked() {
                gone = Some(at);
            }
        }
    }
    if let Some(at) = first {
        machine.hoops.swap(at - 1, at);
        typed.hoops.swap(at - 1, at);
    }
    if let Some(at) = gone {
        machine.hoops.remove(at);
        typed.hoops.remove(at);
    }
    ui.add_space(6.0);
    let room = machine.hoops.len() < HOOPS_MOST;
    if widgets::capsule(ui, said.settings.add_hoop, false, room).clicked() {
        // (Another as the last is, to be typed otherwise.)
        let last = machine.hoops.last().copied().unwrap_or([100.0, 100.0]);
        machine.hoops.push(last);
        *typed = Typed {
            name: std::mem::take(&mut typed.name),
            least: std::mem::take(&mut typed.least),
            ..Typed::of(machine, unit)
        };
    }
    note(ui, said.settings.hoops_about);

    // The file it reads: one the engine writes, or it isn't said.
    let mut files = vec![said.settings.file_unsaid.to_string()];
    files.extend(Format::ALL.iter().map(|format| format.extension().to_uppercase()));
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let now = (machine.format()).and_then(|format| Format::ALL.iter().position(|other| *other == format));
    if let Some(picked) = choice_row(ui, said.settings.file, &files, now.map_or(0, |at| at + 1)) {
        machine.format = (picked.checked_sub(1)).map(|at| Format::ALL[at].extension().to_string());
    }

    // Its shortest stitch, in millimetres as stitches are: none, with
    // nothing typed.
    let mut inside = row(ui, said.settings.shortest_stitch);
    let font = theme::regular(12.5);
    let unit_said = egui::RichText::new("mm").font(font).color(colors.text_secondary);
    inside.add(egui::Label::new(unit_said).selectable(false));
    inside.add_space(2.0);
    let least = field(
        &mut inside,
        74.0,
        said.settings.shortest_stitch,
        within.with("least"),
        &mut typed.least,
        said.settings.none,
    );
    typing |= least.has_focus();
    if least.changed() {
        if typed.least.trim().is_empty() {
            machine.min_stitch = None;
        } else if let Some(mm) = length_typed(&typed.least, Unit::Millimeters) {
            machine.min_stitch = Some(mm.clamp(*LEAST_STITCH.start(), *LEAST_STITCH.end()));
        }
    }
    note(ui, said.settings.shortest_stitch_about);
    typing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_is_typed_with_a_comma_or_a_point_and_in_any_unit() {
        assert_eq!(length_typed("120", Unit::Millimeters), Some(120.0));
        assert_eq!(length_typed(" 0,4 mm", Unit::Millimeters), Some(0.4));
        assert_eq!(length_typed("4 in", Unit::Inches), Some(101.6));
        for none in ["", "wide", "-2", "0", "0.", "1e999"] {
            assert_eq!(length_typed(none, Unit::Millimeters), None, "{none}");
        }
    }

    #[test]
    fn a_machine_is_read_in_its_fields_as_its_kept() {
        let mut machine = OwnMachine::new("Mine", Hoop::new(130.0, 180.0), &[]);
        machine.min_stitch = Some(0.4);
        let typed = Typed::of(&machine, Unit::Millimeters);
        assert_eq!(
            (typed.name.as_str(), &typed.hoops, typed.least.as_str()),
            ("Mine", &vec![["130".to_string(), "180".to_string()]], "0.4")
        );
        let inches = Typed::of(&machine, Unit::Inches);
        assert_eq!(inches.hoops, [["5.12".to_string(), "7.09".to_string()]]);
    }
}
