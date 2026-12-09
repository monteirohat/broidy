//! The window: its menu and bars, the work area, the gallery, and what
//! each command does.

use crate::canvas::Canvas;
use crate::document::{DESIGN_EXTENSION, Document};
use crate::gallery::{Gallery, Outcome};
use crate::icons::{self, Icon};
use crate::settings::Settings;
use crate::theme::{self, MEDIUM, SEMIBOLD};
use crate::widgets;
use crate::words::words;
use broidy_engine::io;
use eframe::egui::{self, Align, Key, KeyboardShortcut, Layout, Modifiers, Stroke, Ui, Vec2, vec2};
use std::path::{Path, PathBuf};

/// Something the File menu does.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// A new design in the work area.
    New,
    /// Asks for a file, and opens it.
    Open,
    /// Opens this file.
    OpenFile(PathBuf),
    /// Shows the gallery, or leaves it.
    Gallery,
    /// Saves the design to its file, asking where the first time.
    Save,
    /// Saves it to a new file.
    SaveAs,
}

const NEW: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
const OPEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
const SAVE_AS: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::S);

/// Something to tell the person, that waits for their OK.
struct Notice {
    title: String,
    lines: Vec<String>,
}

/// Where the menu bar is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuBar {
    /// In the window, under its title: Windows and Linux.
    InWindow,
    /// The system's own, along the top of the screen: the Mac. The app
    /// is told its commands with [`App::run`].
    Systems,
}

pub struct App {
    pub document: Document,
    canvas: Canvas,
    /// The gallery, while it's showing in place of the work area.
    gallery: Option<Gallery>,
    pub settings: Settings,
    notice: Option<Notice>,
    menu_bar: MenuBar,
    /// The window's title as it was last set.
    titled: String,
}

impl App {
    /// The app as it starts: in the work area, on a new design.
    pub fn new(ctx: &egui::Context, settings: Settings, menu_bar: MenuBar) -> App {
        theme::apply(ctx);
        // The keys that would resize the whole window's contents zoom
        // the cloth instead.
        ctx.options_mut(|options| options.zoom_with_keyboard = false);
        App {
            document: Document::new(words().untitled),
            canvas: Canvas::default(),
            gallery: None,
            settings,
            notice: None,
            menu_bar,
            titled: String::new(),
        }
    }

    /// Whether the gallery is showing.
    pub fn in_gallery(&self) -> bool {
        self.gallery.is_some()
    }

    /// The gallery, while it's showing.
    pub fn gallery_mut(&mut self) -> Option<&mut Gallery> {
        self.gallery.as_mut()
    }

    /// What's waiting to be read and answered with OK, if anything.
    pub fn notice(&self) -> Option<(&str, &[String])> {
        self.notice
            .as_ref()
            .map(|notice| (notice.title.as_str(), notice.lines.as_slice()))
    }

    /// Does what a command asks.
    pub fn run(&mut self, command: Command, ctx: &egui::Context) {
        match command {
            Command::New => {
                self.document = Document::new(words().untitled);
                self.show_work_area();
            }
            Command::Open => {
                let said = words();
                let machine = io::machine_file_extensions();
                let every: Vec<&str> = machine.iter().copied().chain([DESIGN_EXTENSION]).collect();
                let mut dialog = rfd::FileDialog::new()
                    .add_filter(said.embroidery_files, &every)
                    .add_filter(said.designs, &[DESIGN_EXTENSION])
                    .add_filter(said.machine_files, &machine);
                if let Some(folder) = &self.document.folder {
                    dialog = dialog.set_directory(folder);
                }
                if let Some(file) = dialog.pick_file() {
                    self.open(&file);
                }
            }
            Command::OpenFile(file) => self.open(&file),
            Command::Gallery => match self.gallery {
                Some(_) => self.gallery = None,
                None => {
                    let folder = self.settings.gallery_folder.clone().or(self.document.folder.clone());
                    self.gallery = Some(Gallery::new(ctx, folder.as_deref()));
                }
            },
            Command::Save => match self.document.file.clone() {
                Some(file) => self.save(&file),
                None => self.run(Command::SaveAs, ctx),
            },
            Command::SaveAs => {
                let mut dialog = rfd::FileDialog::new()
                    .add_filter(words().designs, &[DESIGN_EXTENSION])
                    .set_file_name(self.document.file_name());
                if let Some(folder) = &self.document.folder {
                    dialog = dialog.set_directory(folder);
                }
                if let Some(file) = dialog.save_file() {
                    // (A name typed without its ending gets it.)
                    let file = match file.extension() {
                        Some(_) => file,
                        None => file.with_extension(DESIGN_EXTENSION),
                    };
                    self.save(&file);
                }
            }
        }
    }

    /// Opens a file in the work area, and says so if it couldn't.
    pub fn open(&mut self, file: &Path) {
        match Document::open(file) {
            Ok((document, notes)) => {
                self.document = document;
                self.settings.opened(file);
                self.show_work_area();
                if !notes.is_empty() {
                    self.notice = Some(Notice {
                        title: words().opened_with_notes.to_string(),
                        lines: notes,
                    });
                }
            }
            Err(why) => {
                // One that's gone isn't offered again.
                if !file.exists() {
                    self.settings.forget(file);
                }
                self.notice = Some(Notice {
                    title: format!("{} “{}”", words().couldnt_open, name_of(file)),
                    lines: vec![why],
                });
            }
        }
    }

    /// Saves the design to a file, and says so if it couldn't.
    pub fn save(&mut self, file: &Path) {
        match self.document.save(file) {
            Ok(()) => self.settings.opened(file),
            Err(why) => {
                self.notice = Some(Notice {
                    title: format!("{} “{}”", words().couldnt_save, name_of(file)),
                    lines: vec![why],
                });
            }
        }
    }

    /// Back to the work area, with the hoop filling it.
    fn show_work_area(&mut self) {
        self.gallery = None;
        self.canvas.fit_hoop();
    }

    /// Draws the window, and does what's asked in it.
    pub fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let mut commands = Vec::new();
        if self.menu_bar == MenuBar::InWindow {
            // Where the menu is the system's, the keys are its too.
            let pressed = |shortcut: &KeyboardShortcut| ctx.input_mut(|input| input.consume_shortcut(shortcut));
            for (shortcut, command) in [
                (&SAVE_AS, Command::SaveAs),
                (&SAVE, Command::Save),
                (&NEW, Command::New),
                (&OPEN, Command::Open),
            ] {
                if pressed(shortcut) {
                    commands.push(command);
                }
            }
            self.menu(ui, &mut commands);
        }
        self.bar(ui, &mut commands);
        // What's being told is answered first: its keys aren't the
        // gallery's while it's up.
        self.tell(&ctx);

        if let Some(gallery) = &mut self.gallery {
            let outcome = gallery.show(ui);
            self.settings.gallery_shows(gallery.folder());
            match outcome {
                Outcome::Stay => {}
                Outcome::Close => self.gallery = None,
                Outcome::Open(file) => commands.push(Command::OpenFile(file)),
            }
        } else {
            self.foot(ui);
            egui::CentralPanel::default()
                .frame(egui::Frame::new())
                .show(ui, |ui| self.canvas.show(ui, &self.document));
        }
        for command in commands {
            self.run(command, &ctx);
        }
        let title = format!("{} — Broidy", self.document.title());
        if title != self.titled {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.titled = title;
        }
    }

    /// The menu bar, where it's in the window.
    fn menu(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        let colors = theme::palette(ui.ctx());
        egui::Panel::top("menu")
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(colors.bar)
                    .inner_margin(egui::Margin::symmetric(6, 2)),
            )
            .show(ui, |ui| {
                egui::MenuBar::new().ui(ui, |ui| {
                    ui.menu_button(words().file, |ui| {
                        ui.set_min_width(220.0);
                        let item = |ui: &mut Ui, name: &str, shortcut: Option<&KeyboardShortcut>| {
                            let mut button = egui::Button::new(name);
                            if let Some(shortcut) = shortcut {
                                button = button.shortcut_text(ui.ctx().format_shortcut(shortcut));
                            }
                            ui.add(button).clicked()
                        };
                        if item(ui, words().new, Some(&NEW)) {
                            commands.push(Command::New);
                        }
                        if item(ui, &format!("{}…", words().open), Some(&OPEN)) {
                            commands.push(Command::Open);
                        }
                        ui.menu_button(words().open_recent, |ui| {
                            ui.set_min_width(240.0);
                            if self.settings.recent.is_empty() {
                                ui.add_enabled(false, egui::Button::new(words().nothing_opened_lately));
                            }
                            for file in &self.settings.recent {
                                let shown = ui.button(name_of(file)).on_hover_text(file.to_string_lossy());
                                if shown.clicked() {
                                    commands.push(Command::OpenFile(file.clone()));
                                }
                            }
                        });
                        if item(ui, words().gallery, None) {
                            commands.push(Command::Gallery);
                        }
                        ui.separator();
                        if item(ui, words().save, Some(&SAVE)) {
                            commands.push(Command::Save);
                        }
                        if item(ui, &format!("{}…", words().save_as), Some(&SAVE_AS)) {
                            commands.push(Command::SaveAs);
                        }
                    });
                });
            });
    }

    /// The bar under the menu: the mark, and the File menu's commands as
    /// buttons with their names.
    fn bar(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let key = |shortcut: &KeyboardShortcut| ui.ctx().format_shortcut(shortcut);
        let hints = [
            format!("{} ({})", said.new, key(&NEW)),
            format!("{} ({})", said.open, key(&OPEN)),
            said.gallery.to_string(),
            format!("{} ({})", said.save, key(&SAVE)),
        ];
        egui::Panel::top("bar")
            .exact_size(52.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(colors.bar)
                    .inner_margin(egui::Margin::symmetric(10, 0)),
            )
            .show(ui, |ui| {
                let room = ui.max_rect().expand2(vec2(10.0, 0.0));
                ui.painter()
                    .hline(room.x_range(), room.bottom() - 0.5, Stroke::new(1.0, colors.divider));
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let (mark, _) = ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::hover());
                    icons::paint(ui.painter(), Icon::Mark, mark, egui::Color32::WHITE);
                    ui.add_space(8.0);
                    widgets::rule(ui, 26.0);
                    ui.add_space(6.0);
                    if widgets::bar_button(ui, Icon::New, said.new, &hints[0], false).clicked() {
                        commands.push(Command::New);
                    }
                    if widgets::bar_button(ui, Icon::Open, said.open, &hints[1], false).clicked() {
                        commands.push(Command::Open);
                    }
                    if widgets::bar_button(ui, Icon::Gallery, said.gallery, &hints[2], self.gallery.is_some()).clicked()
                    {
                        commands.push(Command::Gallery);
                    }
                    if widgets::bar_button(ui, Icon::Save, said.save, &hints[3], false).clicked() {
                        commands.push(Command::Save);
                    }
                });
            });
    }

    /// The foot of the work area: what the design is, and the zoom.
    fn foot(&mut self, ui: &mut Ui) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        egui::Panel::bottom("foot")
            .exact_size(30.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(colors.bar)
                    .inner_margin(egui::Margin::symmetric(12, 0)),
            )
            .show(ui, |ui| {
                let room = ui.max_rect().expand2(vec2(12.0, 0.0));
                ui.painter()
                    .hline(room.x_range(), room.top() + 0.5, Stroke::new(1.0, colors.divider));
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(
                        egui::RichText::new(self.document.title())
                            .font(theme::font(12.0, SEMIBOLD))
                            .color(colors.text),
                    );
                    let hoop = self.document.design.hoop;
                    widgets::quiet(ui, said.size(hoop.width, hoop.height), 12.0);
                    widgets::quiet(ui, "·", 12.0);
                    widgets::quiet(ui, said.stitches(self.document.stats.stitches), 12.0);
                    let threads = self.document.colors();
                    if !threads.is_empty() {
                        widgets::quiet(ui, "·", 12.0);
                        ui.spacing_mut().item_spacing.x = 3.0;
                        // As many dots as there's sense in, then the count.
                        for thread in threads.iter().take(12) {
                            widgets::swatch(ui, *thread, 12.0);
                        }
                        ui.add_space(3.0);
                        widgets::quiet(ui, said.thread_count(threads.len()), 12.0);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if widgets::icon_button(ui, Icon::FitHoop, said.fit_hoop, 24.0).clicked() {
                            self.canvas.fit_hoop();
                        }
                        ui.add_space(4.0);
                        if widgets::icon_button(ui, Icon::ZoomIn, said.zoom_in, 24.0).clicked() {
                            self.canvas.zoom_in();
                        }
                        // The percentage keeps its room as its figures change.
                        let (percent, _) = ui.allocate_exact_size(vec2(44.0, 20.0), egui::Sense::hover());
                        widgets::words_at(
                            ui,
                            percent.center(),
                            egui::Align2::CENTER_CENTER,
                            &format!("{}%", self.canvas.percent()),
                            theme::font(11.0, MEDIUM),
                            colors.text,
                        );
                        if widgets::icon_button(ui, Icon::ZoomOut, said.zoom_out, 24.0).clicked() {
                            self.canvas.zoom_out();
                        }
                    });
                });
            });
    }

    /// Shows what there is to tell, until it's answered.
    fn tell(&mut self, ctx: &egui::Context) {
        let Some(notice) = &self.notice else {
            return;
        };
        let colors = theme::palette(ctx);
        let mut answered = false;
        let shown = egui::Modal::new(egui::Id::unique("notice"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(theme::TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(
                    egui::RichText::new(&notice.title)
                        .font(theme::font(14.0, SEMIBOLD))
                        .color(colors.text),
                );
                ui.add_space(4.0);
                for line in &notice.lines {
                    ui.label(
                        egui::RichText::new(sentence(line))
                            .font(theme::regular(13.0))
                            .color(colors.text_secondary),
                    );
                }
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::capsule(ui, words().ok, true, true).clicked() {
                        answered = true;
                    }
                });
            });
        let keyed = [Key::Enter, Key::Escape]
            .into_iter()
            .any(|key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key)));
        if answered || keyed || shown.should_close() {
            self.notice = None;
        }
    }
}

/// A file's name, without the folders it's in.
fn name_of(file: &Path) -> String {
    file.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| file.to_string_lossy().into_owned())
}

/// The engine's words as a sentence: a capital first, a full stop last.
fn sentence(of: &str) -> String {
    let mut letters = of.chars();
    let mut said: String = match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => return String::new(),
    };
    if !said.ends_with(['.', '!', '?']) {
        said.push('.');
    }
    said
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engines_words_are_made_a_sentence() {
        assert_eq!(sentence("the file is cut short"), "The file is cut short.");
        assert_eq!(sentence("Already one."), "Already one.");
        assert_eq!(sentence(""), "");
    }

    #[test]
    fn a_file_is_named_without_its_folders() {
        assert_eq!(name_of(Path::new("/designs/roses/red rose.pes")), "red rose.pes");
    }
}
