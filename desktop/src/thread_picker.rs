//! Where a thread is chosen: what the thread's button opens beside it,
//! and the panel that asks for a color of one's own.
//!
//! The popover has the threads chosen lately (once there are any), a
//! line, and the threads of a chart, to browse or to search: the app's
//! own few colors (and the person's, with the way to add one), a
//! maker's chart, or a color table the person added, chosen from the
//! list over them. The plus at the right of its title adds a color
//! table: from a file, or by putting one in the folder they're kept in.

use crate::icons::{self, Icon};
use crate::settings::Settings;
use crate::theme::{self, BOLD, SEMIBOLD, faded};
use crate::threads::{self, Thread};
use crate::widgets;
use crate::words::words;
use broidy_engine::model::Color;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Key, Layout, Modifiers, Pos2, Rect, Response, Role, Sense, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};

/// A thread's place among a chart's, across, and the room between two.
const CELL: f32 = 72.0;
const GAP: f32 = 8.0;
/// How much of a chart shows at once: the rest scrolls.
const TALL: f32 = 392.0;
/// As much of the list of charts as shows at once: it scrolls past it.
const CHARTS_TALL: f32 = 340.0;
/// How wide a chart is shown: four threads across, and the hair of room
/// round them.
const ACROSS: f32 = 4.0 * CELL + 3.0 * GAP + 4.0;
/// How large a recent thread's dot is, with the ring round the one in
/// use.
const RECENT_DOT: f32 = 36.0;
/// A thread's dab among the app's own colors, across; a maker's swatch
/// is as tall.
const DAB: f32 = 38.0;
/// The room a thread's name has under it.
const NAME_TALL: f32 = 17.0;
/// The room round the popover's contents.
const MARGIN: f32 = 16.0;

/// What was asked for in the popover.
#[derive(Clone, Debug, PartialEq)]
pub enum Chosen {
    /// A thread, to sew with.
    Thread(Thread),
    /// A color of one's own, to be asked for once the popover has gone.
    NewColor,
    /// A color table, to be asked for as a file and added to the charts.
    AddTable,
    /// The folder the color tables are kept in, to be shown.
    ShowTables,
}

/// The popover of threads, beside the thread's button.
#[derive(Default)]
pub struct ThreadPicker {
    open: bool,
    /// The threads chosen lately, as they were when this opened:
    /// choosing one doesn't shuffle them on the way out.
    recent: Vec<Thread>,
    search: String,
    /// The thread in use is still to be brought in sight.
    settle: bool,
}

/// How tall a thread's place is, with its name: a dab has the room of
/// its ring round it.
fn row_tall(basic: bool) -> f32 {
    let swatch = if basic { DAB + 6.0 } else { DAB };
    swatch + 3.0 + NAME_TALL
}

/// How far apart so many recent threads are, for them all to fit across
/// the chart.
fn recent_spacing(count: usize) -> f32 {
    if count < 2 {
        return GAP;
    }
    GAP.min((ACROSS - count as f32 * RECENT_DOT) / (count - 1) as f32)
}

impl ThreadPicker {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens it, as its button pressed does: for one of several buttons
    /// that share it, which is shown from the next drawing on.
    pub fn open(&mut self, settings: &mut Settings) {
        self.open = true;
        // (A color table put in their folder since is a chart now.)
        settings.read_charts();
        self.recent = settings.recent_threads.clone();
        self.search.clear();
        self.settle = true;
    }

    /// The popover, while it's open: `button` opens and closes it, and
    /// it stands to that button's right. `in_use` is the thread ringed
    /// in it. Gives what's asked for, when something is: it has closed
    /// by then.
    pub fn show(&mut self, button: &Response, in_use: &Thread, settings: &mut Settings) -> Option<Chosen> {
        if button.clicked() {
            if self.open {
                self.open = false;
            } else {
                self.open(settings);
            }
        }
        if !self.open {
            return None;
        }
        let ctx = button.ctx.clone();
        let mut open = true;
        let mut chosen = None;
        // (A list or a menu opened from within it: a press in one of
        // those isn't a press away from this.)
        let mut within = false;
        let frame = egui::Frame::popup(&ctx.global_style())
            .inner_margin(egui::Margin::same(MARGIN as i8))
            .corner_radius(theme::TILE);
        // Beside the button, from its top down: higher, where it
        // wouldn't all be in the window from there.
        let (_, whole) = self.sizes(&ctx, settings);
        let window = ctx.content_rect();
        let top = (button.rect.top())
            .min(window.bottom() - 8.0 - whole)
            .max(window.top() + 8.0);
        let beside = Rect::from_min_max(pos2(button.rect.left(), top), pos2(button.rect.right(), top + 1.0));
        let shown = egui::Popup::from_response(button)
            .anchor(beside)
            .open_bool(&mut open)
            .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
            .align(egui::RectAlign::RIGHT_START)
            .gap(8.0)
            .frame(frame)
            .show(|ui| chosen = self.contents(ui, in_use, settings, &mut within));
        let away = shown.is_some_and(|shown| shown.response.clicked_elsewhere()) && !button.clicked() && !within;
        if !open || away || chosen.is_some() {
            self.open = false;
        }
        chosen
    }

    /// How tall the threads are shown, and the whole popover with them.
    /// The threads: as tall as so many of them are, up to where they
    /// scroll. (A maker's chart, always as tall as that: it doesn't jump
    /// about as it's searched.) Less, in a window too short for it.
    fn sizes(&self, ctx: &egui::Context, settings: &Settings) -> (f32, f32) {
        let basic = settings.thread_chart() == threads::BASIC;
        // The room round it, its title, the chart's name, and what's
        // between them; the threads chosen lately; the search.
        let rest = 2.0 * MARGIN + 20.0 + 42.0 + 10.0;
        let rest = rest + if self.recent.is_empty() { 0.0 } else { 81.0 } + if basic { 0.0 } else { 48.0 };
        let row_tall = row_tall(basic);
        let most = TALL.min(ctx.content_rect().height() - 16.0 - rest);
        let most = most.max(2.0 * row_tall + GAP);
        let tall = if basic {
            let rows = (settings.own_threads.len() + threads::basic().len() + 1).div_ceil(4);
            (rows as f32 * (row_tall + GAP) - GAP + 4.0).min(most)
        } else {
            most
        };
        (tall, rest + tall)
    }

    fn contents(&mut self, ui: &mut Ui, in_use: &Thread, settings: &mut Settings, within: &mut bool) -> Option<Chosen> {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let mut chosen = None;
        ui.set_width(ACROSS);
        ui.spacing_mut().item_spacing = vec2(0.0, 10.0);

        let (title, _) = ui.allocate_exact_size(vec2(ACROSS, 20.0), Sense::hover());
        let at = title.left_center() + vec2(4.0, 0.0);
        let font = theme::font(15.0, SEMIBOLD);
        widgets::words_at(ui, at, Align2::LEFT_CENTER, said.thread_color, font, colors.text);
        // At the title's right, the plus: a color table added from a
        // file, or the folder they're kept in shown, to put one there.
        let plus = Rect::from_center_size(pos2(title.right() - 13.0, title.center().y), Vec2::splat(26.0));
        let within_plus = egui::UiBuilder::new().max_rect(plus);
        let add = widgets::icon_button(&mut ui.new_child(within_plus), Icon::Add, said.add_color_table, 26.0);
        *within |= egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&add));
        let has_folder = settings.charts_folder().is_some();
        egui::Popup::menu(&add)
            .align(egui::RectAlign::BOTTOM_END)
            .gap(2.0)
            .show(|ui| {
                ui.set_min_width(220.0);
                if ui.button(said.import_color_table).clicked() {
                    chosen = Some(Chosen::AddTable);
                }
                let show = ui.add_enabled(has_folder, egui::Button::new(said.show_color_tables));
                if show.on_hover_text(said.color_tables_hint).clicked() {
                    chosen = Some(Chosen::ShowTables);
                }
            });

        if !self.recent.is_empty() {
            let (named, _) = ui.allocate_exact_size(vec2(ACROSS, 14.0), Sense::hover());
            let at = named.left_center() + vec2(4.0, 0.0);
            let font = theme::regular(11.0);
            widgets::words_at(ui, at, Align2::LEFT_CENTER, said.recent, font, colors.text_secondary);
            // (As far apart as the threads under them, while there's
            // room for that across the chart; closer, with more of them.)
            let (row, _) = ui.allocate_exact_size(vec2(ACROSS, RECENT_DOT), Sense::hover());
            let step = RECENT_DOT + recent_spacing(self.recent.len());
            for (place, thread) in self.recent.iter().enumerate() {
                let rect = Rect::from_min_size(row.min + vec2(place as f32 * step, 0.0), Vec2::splat(RECENT_DOT));
                let response = ui.interact(rect, egui::Id::unique(("recent-thread", place)), Sense::click());
                let on = thread == in_use;
                let title = thread.title();
                response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, &title));
                dab(ui, rect.center(), 15.0, thread.color, on, &response);
                if response.clicked() {
                    chosen = Some(Chosen::Thread(thread.clone()));
                }
                response.on_hover_text(title);
            }
            let (rule, _) = ui.allocate_exact_size(vec2(ACROSS, 1.0), Sense::hover());
            let line = Stroke::new(1.0, colors.divider);
            ui.painter().hline(rule.x_range(), rule.center().y, line);
        }

        // The chart to browse.
        if let Some(chart) = chart_list(ui, settings, within) {
            settings.browses(&chart);
            self.search.clear();
            self.settle = true;
        }
        let chart = settings.thread_chart().to_string();
        let chart = chart.as_str();
        // (One of the person's color tables is listed as a maker's is.)
        let table = settings.own_chart(chart).map(|own| own.threads.clone());
        // The app's own colors are browsed; a maker's chart is searched too.
        let basic = chart == threads::BASIC;
        if !basic {
            let hint = said.search_code_or_name;
            // (Where it is, for a lesson's own hand to click it.)
            let field = Rect::from_min_size(ui.cursor().min, vec2(ACROSS, 38.0));
            crate::teacher::mark(ui.ctx(), crate::teacher::Region::ThreadSearch, field);
            widgets::search_field(ui, "thread-search", &mut self.search, hint, ACROSS, colors.popover);
        }

        // The threads to show: the chart's, or of them the ones whose
        // number or name has what's searched for in it.
        let own = if basic {
            settings.own_threads.clone()
        } else {
            Vec::new()
        };
        let sought = self.search.trim().to_lowercase();
        let listed: Vec<&Thread> = if basic {
            own.iter().chain(threads::basic()).collect()
        } else {
            let all: &[Thread] = match &table {
                Some(table) => table,
                None => threads::threads_of(chart),
            };
            (all.iter())
                .filter(|thread| {
                    sought.is_empty()
                        || thread.code.to_lowercase().contains(&sought)
                        || thread.name.to_lowercase().contains(&sought)
                })
                .collect()
        };
        // (First among the app's own colors: the way to add one.)
        let lead = usize::from(basic);
        let cells = listed.len() + lead;
        let rows = cells.div_ceil(4);
        let row_tall = row_tall(basic);
        let (tall, _) = self.sizes(ui.ctx(), settings);

        if cells == 0 {
            let room = vec2(ACROSS, tall);
            ui.allocate_ui_with_layout(room, Layout::top_down(Align::Center), |ui| {
                ui.set_min_size(room);
                ui.add_space(28.0);
                widgets::quiet(ui, said.no_threads_found, 13.0);
            });
            return chosen;
        }

        let mut area = egui::ScrollArea::vertical()
            .id_salt("threads")
            .max_height(tall)
            .auto_shrink([false, false]);
        if self.settle {
            // The thread in use, where it's among them, in the middle.
            let row = (listed.iter().position(|thread| *thread == in_use)).map_or(0, |place| (place + lead) / 4);
            area = area.vertical_scroll_offset(settled(row, row_tall, tall));
            self.settle = ui.is_sizing_pass();
        }
        let mut removed = None;
        // (Asked for at its full height: a popover that was shorter the
        // last time it was up grows to it.)
        ui.allocate_ui(vec2(ACROSS, tall), |ui| {
            ui.set_min_size(vec2(ACROSS, tall));
            area.show_viewport(ui, |ui, seen| {
                // Four across, with the hair of room round them all;
                // only the rows in sight are drawn.
                let pitch = row_tall + GAP;
                ui.set_width(ACROSS);
                ui.set_height(rows as f32 * pitch - GAP + 4.0);
                // (What's seen of them, for a lesson's own hand: a
                // thread drawn outside it is out of sight.)
                let in_sight = Rect::from_x_y_ranges(ui.max_rect().x_range(), ui.clip_rect().y_range());
                crate::teacher::mark_ui(ui, crate::teacher::Region::Threads, in_sight);
                let corner = ui.max_rect().min + vec2(2.0, 2.0);
                let first = ((seen.min.y - 2.0) / pitch).floor().max(0.0) as usize;
                let last = (((seen.max.y - 2.0) / pitch).ceil().max(0.0) as usize).min(rows);
                for row in first..last {
                    for column in 0..4 {
                        let place = row * 4 + column;
                        if place >= cells {
                            break;
                        }
                        let from = corner + vec2(column as f32 * (CELL + GAP), row as f32 * pitch);
                        let rect = Rect::from_min_size(from, vec2(CELL, row_tall));
                        let response = ui.interact(rect, egui::Id::unique(("thread", place)), Sense::click());
                        if place < lead {
                            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, said.new_color));
                            add_cell(ui, rect, &response);
                            if response.clicked() {
                                chosen = Some(Chosen::NewColor);
                            }
                            continue;
                        }
                        let thread = listed[place - lead];
                        let on = thread == in_use;
                        let title = thread.title();
                        response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, &title));
                        if basic {
                            let middle = pos2(rect.center().x, rect.top() + DAB / 2.0 + 3.0);
                            dab(ui, middle, DAB / 2.0, thread.color, on, &response);
                        } else {
                            swatch(
                                ui,
                                Rect::from_min_size(rect.min, vec2(CELL, DAB)),
                                thread.color,
                                on,
                                &response,
                            );
                        }
                        name(ui, rect, thread.caption(), on);
                        if response.clicked() {
                            chosen = Some(Chosen::Thread(thread.clone()));
                        }
                        // One of the person's own can be deleted.
                        if thread.is_own() {
                            *within |= egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
                            response.context_menu(|ui| {
                                if ui.button(said.delete).clicked() {
                                    removed = Some(thread.clone());
                                }
                            });
                        }
                        if !basic {
                            response.on_hover_text(title);
                        }
                    }
                }
            });
        });
        if let Some(thread) = removed {
            settings.remove_thread(&thread);
            self.recent.retain(|other| *other != thread);
        }
        chosen
    }
}

/// The chart being browsed, as a button the width of the popover that
/// opens the charts there are: the app's own colors, then the person's
/// color tables, where there are any, and under a line the makers', by
/// name. Gives the one chosen, when one is.
fn chart_list(ui: &mut Ui, settings: &Settings, within: &mut bool) -> Option<String> {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let chart = settings.thread_chart();
    let (rect, response) = ui.allocate_exact_size(vec2(ACROSS, 32.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, said.thread_chart));
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    *within |= open;
    if ui.is_rect_visible(rect) {
        let ground = if response.is_pointer_button_down_on() || open {
            colors.pressed_fill()
        } else if response.hovered() || response.has_focus() {
            colors.quiet_fill()
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, CornerRadius::same(8), ground);
        let at = rect.left_center() + vec2(4.0, 0.0);
        let font = theme::font(13.0, SEMIBOLD);
        let title = threads::chart_title(chart);
        let named = widgets::words_at(ui, at, Align2::LEFT_CENTER, title, font, colors.text);
        // Up and down, after its name: there are others to choose.
        let middle = pos2(named.right() + 11.0, rect.center().y);
        let pen = Stroke::new(1.5, colors.text);
        for turn in [-1.0, 1.0] {
            let tip = middle + vec2(0.0, turn * 5.5);
            let ends = [tip + vec2(-3.5, -turn * 3.5), tip, tip + vec2(3.5, -turn * 3.5)];
            ui.painter().add(egui::Shape::line(ends.to_vec(), pen));
        }
    }
    // (The one being browsed is brought into sight as the list opens:
    // there are more charts than there's room to show at once.)
    let seen = response.id.with("seen");
    let opened = open && !ui.data(|data| data.get_temp::<bool>(seen).unwrap_or(false));
    ui.data_mut(|data| data.insert_temp(seen, open));
    let tall = CHARTS_TALL.min(ui.ctx().content_rect().height() - 220.0).max(120.0);
    let mut chosen = None;
    egui::Popup::menu(&response)
        .align(egui::RectAlign::BOTTOM_START)
        .gap(2.0)
        .show(|ui| {
            ui.set_min_width(220.0);
            egui::ScrollArea::vertical().max_height(tall).show(ui, |ui| {
                ui.set_min_width(220.0);
                let mut row = |ui: &mut Ui, name: &str, title: &str| {
                    let item = ui.add(egui::Button::new(title).selected(name == chart));
                    if opened && name == chart {
                        item.scroll_to_me(Some(egui::Align::Center));
                    }
                    if item.clicked() {
                        chosen = Some(name.to_string());
                    }
                };
                let (own, makers) = threads::charts().split_at(1);
                for (name, _) in own {
                    row(ui, name, threads::chart_title(name));
                }
                for table in settings.own_charts() {
                    row(ui, &table.name, &table.name);
                }
                ui.separator();
                for (name, _) in makers {
                    row(ui, name, threads::chart_title(name));
                }
            });
        });
    chosen
}

/// A round dab of a thread's color, ringed when it's the one in use.
/// (The menu over the cloth's threads are dabs too.)
pub(crate) fn dab(ui: &Ui, middle: Pos2, radius: f32, color: Color, in_use: bool, response: &Response) {
    let colors = theme::palette(ui.ctx());
    let painter = ui.painter();
    painter.circle_filled(middle, radius, Color32::from_rgb(color.r, color.g, color.b));
    painter.circle_stroke(middle, radius - 0.5, Stroke::new(1.0, faded(colors.text, 0.2)));
    if in_use {
        painter.circle_stroke(middle, radius + 1.75, Stroke::new(2.5, colors.accent));
    } else if response.hovered() || response.has_focus() {
        painter.circle_stroke(middle, radius + 2.25, Stroke::new(1.5, faded(colors.text, 0.25)));
    }
}

/// A thread of a maker's chart: its color, ringed when it's the one in
/// use.
fn swatch(ui: &Ui, rect: Rect, color: Color, in_use: bool, response: &Response) {
    let colors = theme::palette(ui.ctx());
    let painter = ui.painter();
    let corners = CornerRadius::same(9);
    painter.rect_filled(rect, corners, Color32::from_rgb(color.r, color.g, color.b));
    let edge = if in_use {
        Stroke::new(3.0, colors.accent)
    } else if response.hovered() || response.has_focus() {
        Stroke::new(1.5, faded(colors.text, 0.4))
    } else {
        Stroke::new(1.0, faded(colors.text, 0.18))
    };
    painter.rect_stroke(rect, corners, edge, StrokeKind::Inside);
}

/// What a thread goes by, under it at the foot of its place: bold for
/// the one in use. A long one is set smaller to fit, down to seven
/// tenths, and cut short past that.
fn name(ui: &Ui, place: Rect, text: &str, in_use: bool) {
    let colors = theme::palette(ui.ctx());
    let font = |size: f32| {
        if in_use {
            theme::font(size, BOLD)
        } else {
            theme::regular(size)
        }
    };
    let ink = if in_use { colors.text } else { colors.text_secondary };
    let room = Rect::from_min_max(pos2(place.left(), place.bottom() - NAME_TALL), place.max);
    let wide = (ui.painter())
        .layout_no_wrap(text.to_string(), font(11.0), ink)
        .size()
        .x;
    let size = if wide > room.width() {
        (11.0 * room.width() / wide).max(7.7)
    } else {
        11.0
    };
    let words = widgets::fitted(ui, text, font(size), ink, room.width());
    let at = room.center() - words.size() / 2.0;
    ui.painter().galley(at, words, ink);
}

/// The way to add a color of one's own: a dashed ring with a plus in it.
fn add_cell(ui: &Ui, rect: Rect, response: &Response) {
    let colors = theme::palette(ui.ctx());
    let ink = if response.hovered() || response.has_focus() {
        colors.text
    } else {
        colors.text_secondary
    };
    let middle = pos2(rect.center().x, rect.top() + DAB / 2.0 + 3.0);
    let round: Vec<Pos2> = (0..=64)
        .map(|step| middle + (DAB / 2.0 - 0.75) * Vec2::angled(std::f32::consts::TAU * step as f32 / 64.0))
        .collect();
    ui.painter()
        .extend(egui::Shape::dashed_line(&round, Stroke::new(1.5, ink), 4.0, 3.0));
    icons::paint(
        ui.painter(),
        Icon::New,
        Rect::from_center_size(middle, Vec2::splat(17.0)),
        ink,
    );
    name(ui, rect, words().add, false);
}

/// A color as its hue, how strong it is and how light, each from 0 to 1.
fn hsv_of(color: Color) -> [f32; 3] {
    let [r, g, b] = [color.r, color.g, color.b].map(|part| f32::from(part) / 255.0);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let spread = most - least;
    let hue = if spread == 0.0 {
        0.0
    } else if most == r {
        ((g - b) / spread).rem_euclid(6.0)
    } else if most == g {
        (b - r) / spread + 2.0
    } else {
        (r - g) / spread + 4.0
    };
    let strong = if most == 0.0 { 0.0 } else { spread / most };
    [hue / 6.0, strong, most]
}

/// The color of a hue, so strong and so light.
fn color_of([hue, strong, light]: [f32; 3]) -> Color {
    let part = |n: f32| {
        let k = (n + hue * 6.0).rem_euclid(6.0);
        let share = light - light * strong * k.min(4.0 - k).clamp(0.0, 1.0);
        (share * 255.0).round() as u8
    };
    Color::rgb(part(5.0), part(3.0), part(1.0))
}

fn paint_of(color: Color) -> Color32 {
    Color32::from_rgb(color.r, color.g, color.b)
}

/// A color's hex code, without the sign before it: "C81E3A".
fn hex_of(color: Color) -> String {
    color.to_hex().trim_start_matches('#').to_uppercase()
}

/// What's answered when a color of one's own is asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Answered {
    Add(Thread),
    Cancel,
}

/// The panel that asks for a color of the person's own: chosen by its
/// hue, how strong and how light it is, or typed as its hex code.
pub struct NewColor {
    /// Hue, strength and lightness, as they're set on the panel.
    set: [f32; 3],
    hex: String,
    /// It has just come up: what's typed goes in the hex code's place.
    fresh: bool,
    /// What the panel is called, and the button that takes the color.
    title: &'static str,
    take: &'static str,
}

impl Default for NewColor {
    fn default() -> Self {
        NewColor::of(Color::rgb(0x99, 0x99, 0x99), words().new_color, words().add)
    }
}

/// How wide the panel's contents are.
const PANEL: f32 = 280.0;

impl NewColor {
    /// The panel called `title`, starting from a color, with `take` on
    /// the button that takes the one chosen.
    pub fn of(color: Color, title: &'static str, take: &'static str) -> NewColor {
        NewColor {
            set: hsv_of(color),
            hex: hex_of(color),
            fresh: true,
            title,
            take,
        }
    }

    /// The color typed, if all six digits of it are there.
    fn typed(&self) -> Option<Color> {
        (self.hex.len() == 6).then(|| Color::from_hex(&self.hex)).flatten()
    }

    /// Sets the color by its parts, and its code with it.
    fn set_to(&mut self, set: [f32; 3]) {
        self.set = set;
        self.hex = hex_of(color_of(set));
    }

    /// The panel, until it's answered.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Answered> {
        let colors = theme::palette(ctx);
        let said = words();
        let mut answer = None;
        let shown = egui::Modal::new(egui::Id::unique("new-color"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(theme::TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(PANEL);
                ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
                ui.label(
                    egui::RichText::new(self.title)
                        .font(theme::font(14.0, SEMIBOLD))
                        .color(colors.text),
                );
                ui.add_space(16.0);
                // The color as it stands.
                let (room, _) = ui.allocate_exact_size(vec2(PANEL, 120.0), Sense::hover());
                let shown = self.typed().unwrap_or(color_of(self.set));
                ui.painter().circle_filled(room.center(), 60.0, paint_of(shown));
                let edge = Stroke::new(1.0, faded(colors.text, 0.18));
                ui.painter().circle_stroke(room.center(), 59.5, edge);
                ui.add_space(16.0);
                self.field(ui);
                ui.add_space(10.0);
                self.rail(ui);
                ui.add_space(14.0);
                self.code(ui);
                ui.add_space(10.0);
                widgets::quiet(ui, said.choose_a_color, 11.0);
                ui.add_space(16.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::capsule(ui, self.take, true, self.typed().is_some()).clicked() {
                        answer = self.typed().map(|color| Answered::Add(Thread::own(color)));
                    }
                    if widgets::capsule(ui, said.cancel, false, true).clicked() {
                        answer = Some(Answered::Cancel);
                    }
                });
            });
        let pressed = |key: Key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        if widgets::enter_goes_ahead(ctx) {
            answer = (self.typed()).map(|color| Answered::Add(Thread::own(color))).or(answer);
        } else if pressed(Key::Escape) || shown.should_close() {
            answer = answer.or(Some(Answered::Cancel));
        }
        answer
    }

    /// Every strength and lightness of the hue, to press or drag on:
    /// stronger to the right, lighter to the top.
    fn field(&mut self, ui: &mut Ui) {
        let colors = theme::palette(ui.ctx());
        let (rect, response) = ui.allocate_exact_size(vec2(PANEL, 140.0), Sense::click_and_drag());
        let [hue, strong, light] = self.set;
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, words().color));
        if let Some(at) = response.interact_pointer_pos() {
            let strong = ((at.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            let light = (1.0 - (at.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
            self.set_to([hue, strong, light]);
        }
        if !ui.is_rect_visible(rect) {
            return;
        }
        const STEPS: u32 = 24;
        let mut mesh = egui::Mesh::default();
        for down in 0..=STEPS {
            for along in 0..=STEPS {
                let (x, y) = (along as f32 / STEPS as f32, down as f32 / STEPS as f32);
                let at = rect.min + vec2(x * rect.width(), y * rect.height());
                mesh.colored_vertex(at, paint_of(color_of([hue, x, 1.0 - y])));
                if down < STEPS && along < STEPS {
                    let first = down * (STEPS + 1) + along;
                    mesh.add_triangle(first, first + 1, first + STEPS + 1);
                    mesh.add_triangle(first + 1, first + STEPS + 2, first + STEPS + 1);
                }
            }
        }
        ui.painter().add(mesh);
        rounded(ui, rect, 8.0);
        let at = rect.min + vec2(strong * rect.width(), (1.0 - light) * rect.height());
        ui.painter().circle_filled(at, 7.0, paint_of(color_of(self.set)));
        ui.painter().circle_stroke(at, 7.0, Stroke::new(2.0, Color32::WHITE));
        ui.painter()
            .circle_stroke(at, 8.5, Stroke::new(1.0, faded(Color32::BLACK, 0.35)));
        if response.has_focus() {
            let ring = Stroke::new(2.0, colors.accent);
            ui.painter()
                .rect_stroke(rect, CornerRadius::same(8), ring, StrokeKind::Outside);
        }
    }

    /// The hues, in a rail to press or drag along.
    fn rail(&mut self, ui: &mut Ui) {
        let (rect, response) = ui.allocate_exact_size(vec2(PANEL, 14.0), Sense::click_and_drag());
        let [hue, strong, light] = self.set;
        response.widget_info(|| WidgetInfo::slider(true, f64::from(hue), words().color));
        if let Some(at) = response.interact_pointer_pos() {
            let hue = ((at.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            self.set_to([hue, strong, light]);
        }
        if !ui.is_rect_visible(rect) {
            return;
        }
        const STEPS: u32 = 36;
        let mut mesh = egui::Mesh::default();
        for step in 0..=STEPS {
            let share = step as f32 / STEPS as f32;
            let ink = paint_of(color_of([share, 1.0, 1.0]));
            let x = rect.left() + share * rect.width();
            mesh.colored_vertex(pos2(x, rect.top()), ink);
            mesh.colored_vertex(pos2(x, rect.bottom()), ink);
            if step < STEPS {
                let first = step * 2;
                mesh.add_triangle(first, first + 2, first + 1);
                mesh.add_triangle(first + 1, first + 2, first + 3);
            }
        }
        ui.painter().add(mesh);
        rounded(ui, rect, 7.0);
        let at = pos2(rect.left() + self.set[0] * rect.width(), rect.center().y);
        ui.painter().circle_filled(at, 9.0, faded(Color32::BLACK, 0.2));
        ui.painter().circle_filled(at, 8.0, Color32::WHITE);
        ui.painter()
            .circle_filled(at, 5.0, paint_of(color_of([self.set[0], 1.0, 1.0])));
    }

    /// The color's hex code, to read and to type: hex digits and nothing
    /// else, six at most.
    fn code(&mut self, ui: &mut Ui) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let (row, _) = ui.allocate_exact_size(vec2(PANEL, 30.0), Sense::hover());
        let font = theme::regular(13.0);
        widgets::words_at(ui, row.left_center(), Align2::LEFT_CENTER, said.hex, font, colors.text);
        let field = Rect::from_min_max(pos2(row.right() - 96.0, row.top()), row.max);
        let corners = CornerRadius::same(6);
        ui.painter().rect_filled(field, corners, colors.field);
        let sign = field.left_center() - vec2(8.0, 0.0);
        widgets::words_at(
            ui,
            sign,
            Align2::RIGHT_CENTER,
            "#",
            theme::code(13.0),
            colors.text_secondary,
        );

        let id = egui::Id::unique("new-color-hex");
        let typed = field.shrink2(vec2(8.0, 0.0));
        let within = egui::UiBuilder::new()
            .max_rect(typed)
            .layout(Layout::left_to_right(Align::Center));
        let mut inside = ui.new_child(within);
        inside.spacing_mut().interact_size.y = typed.height();
        let before = self.hex.clone();
        let output = egui::TextEdit::singleline(&mut self.hex)
            .id(id)
            .font(theme::code(13.0))
            .text_color(colors.text)
            .hint_text(egui::RichText::new("RRGGBB").color(colors.text_secondary))
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .desired_width(typed.width())
            .min_size(typed.size())
            .align(Align2::LEFT_CENTER)
            .show(&mut inside);
        let code: String = (self.hex.to_uppercase().chars())
            .filter(char::is_ascii_hexdigit)
            .take(6)
            .collect();
        self.hex = code;
        if self.hex != before
            && let Some(color) = self.typed()
        {
            self.set = hsv_of(color);
        }
        let response = output.response.response;
        if self.fresh {
            response.request_focus();
            if !ui.input(|input| input.pointer.any_down()) {
                let mut state = output.state;
                let all = egui::text_selection::CCursorRange::select_all_str(&self.hex);
                state.cursor.set_char_range(Some(all));
                state.store(ui.ctx(), id);
                self.fresh = false;
                ui.ctx().request_repaint();
            }
        }
        if response.has_focus() {
            let ring = Stroke::new(1.5, colors.accent);
            ui.painter().rect_stroke(field, corners, ring, StrokeKind::Inside);
        }
    }
}

/// Rounds the corners of something painted square, on a popover: what's
/// past the corners is painted over in the popover's color.
fn rounded(ui: &Ui, rect: Rect, corner: f32) {
    let colors = theme::palette(ui.ctx());
    let wide = (corner * 0.5).ceil();
    let corners = CornerRadius::same(corner as u8);
    ui.painter()
        .rect_stroke(rect, corners, Stroke::new(wide, colors.popover), StrokeKind::Outside);
    let edge = Stroke::new(1.0, faded(colors.text, 0.18));
    ui.painter().rect_stroke(rect, corners, edge, StrokeKind::Inside);
}

/// How far down the threads are scrolled as the popover opens, for the
/// one in use, in row `row`, to be about the middle of the `tall` that
/// shows of them: by whole rows, so the one at the top is all there
/// (in a short window, where two rows and a little show, it was cut
/// through its swatches), with as many rows over the one in use as
/// under it, or one fewer.
fn settled(row: usize, row_tall: f32, tall: f32) -> f32 {
    let pitch = row_tall + GAP;
    let whole = (((tall - 2.0 + GAP) / pitch).floor() as usize).max(1);
    row.saturating_sub((whole - 1) / 2) as f32 * pitch
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_threads_open_at_a_whole_row_with_the_one_in_use_in_sight() {
        // In a short window two rows and a little show: the row at the
        // top was cut through its swatches. However much shows, the top
        // one is whole, and the one in use is all there.
        for basic in [true, false] {
            let row_tall = row_tall(basic);
            let pitch = row_tall + GAP;
            for tall in [2.0 * row_tall + GAP, 2.6 * pitch, 200.0, TALL] {
                for row in 0..40 {
                    let down = settled(row, row_tall, tall);
                    let rows = down / pitch;
                    assert!(
                        (rows - rows.round()).abs() < 1e-3,
                        "row {row}, {tall} tall: {rows} rows down"
                    );
                    let top = 2.0 + row as f32 * pitch - down;
                    assert!(
                        top >= 0.0 && top + row_tall <= tall + 0.01,
                        "row {row}, {tall} tall: at {top}"
                    );
                }
            }
        }
        // The first rows are where they'd be anyway; one further down
        // has as many over it as under it, or one fewer.
        assert_eq!(settled(1, 40.0, 400.0), 0.0);
        let pitch = row_tall(true) + GAP;
        let (over, under) = (settled(20, row_tall(true), 5.0 * pitch) / pitch, 4.0);
        assert_eq!(20.0 - over, under / 2.0);
    }

    #[test]
    fn a_color_is_the_same_by_its_parts_and_back() {
        for hex in [
            0x000000, 0xFFFFFF, 0x999999, 0xC81E3A, 0x2B6CC4, 0x1D2F5F, 0xF6C324, 0x2E8B57, 0x7A3E9D,
        ] {
            let color = Color::rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
            assert_eq!(color_of(hsv_of(color)), color, "{hex:06X}");
        }
        assert_eq!(color_of([0.0, 1.0, 1.0]), Color::rgb(255, 0, 0));
        assert_eq!(color_of([1.0 / 3.0, 1.0, 1.0]), Color::rgb(0, 255, 0));
        assert_eq!(color_of([2.0 / 3.0, 1.0, 0.5]), Color::rgb(0, 0, 128));
        assert_eq!(hex_of(Color::rgb(0xC8, 0x1E, 0x3A)), "C81E3A");
    }

    #[test]
    fn recent_threads_never_take_more_room_than_the_chart_is_wide() {
        assert_eq!(recent_spacing(1), GAP);
        assert_eq!(recent_spacing(4), GAP);
        for count in 2..=crate::settings::RECENT_THREADS {
            let wide = count as f32 * RECENT_DOT + (count - 1) as f32 * recent_spacing(count);
            assert!(wide <= ACROSS + 0.001, "{count}");
        }
    }

    #[test]
    fn the_hex_code_typed_is_a_color_once_its_all_there() {
        let mut asked = NewColor::default();
        assert_eq!(asked.typed(), Some(Color::rgb(0x99, 0x99, 0x99)));
        asked.hex = "C81E3".to_string();
        assert_eq!(asked.typed(), None);
        asked.hex = "C81E3A".to_string();
        assert_eq!(asked.typed(), Some(Color::rgb(0xC8, 0x1E, 0x3A)));
        asked.set_to([0.0, 1.0, 1.0]);
        assert_eq!(asked.hex, "FF0000");
    }
}
