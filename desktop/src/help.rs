//! What the Help menu brings up: about the app, what's new in this
//! version of it, and a message to the people who make it.
//!
//! Each is a window over the rest, answered before anything else is
//! done. What's new is the version's release notes, read from the
//! repository's releases off to the side. A message to support is
//! posted as an issue on the repository's page: the app fills it in and
//! shows it in the browser, where the person sends it, signed in there.

use crate::icons::{self, Icon};
use crate::theme::{self, BOLD, SEMIBOLD};
use crate::update::{self, Noted, Source};
use crate::widgets;
use crate::words::words;
use eframe::egui::{
    self, Align, Color32, CornerRadius, Key, Layout, Modifiers, Sense, Stroke, StrokeKind, Ui, WidgetInfo, vec2,
};
use std::sync::mpsc::{Receiver, channel};

/// The repository's page, its credits, and where an issue is written.
pub const REPOSITORY: &str = "https://github.com/monteirohat/broidy";
pub const CREDITS: &str = "https://github.com/monteirohat/broidy/blob/main/CREDITS.md";
const NEW_ISSUE: &str = "https://github.com/monteirohat/broidy/issues/new";

/// What a message can be about, as the issue is titled with it.
pub const TOPICS: [&str; 4] = ["Bug", "Feature request", "Question", "Something else"];
/// The longest message there's room for in the address of the page
/// that takes it.
pub const MOST_MESSAGE: usize = 4000;
/// How much of a message's first line titles its issue.
const MOST_TITLE: usize = 70;

/// How wide each window's contents are.
const ABOUT_WIDE: f32 = 320.0;
const NEWS_WIDE: f32 = 460.0;
const SUPPORT_WIDE: f32 = 460.0;

/// This version's notes, while they're read and once they are.
struct News {
    reading: Option<Receiver<Option<String>>>,
    /// None: there are none to show, or they couldn't be read.
    notes: Option<Vec<Noted>>,
}

/// A message to support, as far as it's written.
#[derive(Default)]
struct Support {
    /// Which of [`TOPICS`] it's about.
    topic: usize,
    message: String,
    /// The keys are still to be given to the message.
    begun: bool,
}

/// What the Help menu has up.
#[derive(Default)]
pub struct Help {
    about: bool,
    news: Option<News>,
    support: Option<Support>,
}

/// Which Broidy this is, and on what: "Broidy 0.1.0 on macOS (aarch64)".
pub fn this_app() -> String {
    let system = match std::env::consts::OS {
        "macos" => "macOS",
        "windows" => "Windows",
        "linux" => "Linux",
        other => other,
    };
    format!("Broidy {} on {system} ({})", update::VERSION, std::env::consts::ARCH)
}

/// Text as it goes in a page's address.
fn in_address(text: &str) -> String {
    let mut written = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            written.push(byte as char);
        } else {
            written.push_str(&format!("%{byte:02X}"));
        }
    }
    written
}

/// The page that takes a message to support: a new issue, titled with
/// what it's about and how it begins, with the message in it and, under
/// a line, which Broidy it was written in.
pub fn issue_page(topic: usize, message: &str, app: &str) -> String {
    let message = message.trim();
    let first = message.lines().next().unwrap_or("").trim();
    let mut begins: String = first.chars().take(MOST_TITLE).collect();
    if first.chars().count() > MOST_TITLE {
        begins.push('…');
    }
    let title = format!("{}: {begins}", TOPICS[topic.min(TOPICS.len() - 1)]);
    let body = format!("{message}\n\n---\n{app}");
    format!("{NEW_ISSUE}?title={}&body={}", in_address(&title), in_address(&body))
}

/// A window's frame: the popover's, with the tile's corners.
fn framed(ctx: &egui::Context) -> egui::Frame {
    egui::Frame::popup(&ctx.global_style())
        .inner_margin(egui::Margin::same(20))
        .corner_radius(theme::TILE)
}

fn heading(ui: &mut Ui, text: &str) {
    let colors = theme::palette(ui.ctx());
    ui.label(
        egui::RichText::new(text)
            .font(theme::font(14.0, SEMIBOLD))
            .color(colors.text),
    );
}

fn said(ui: &mut Ui, text: &str, ink: Color32) {
    ui.label(egui::RichText::new(text).font(theme::regular(13.0)).color(ink));
}

impl Help {
    /// Shows what the app is.
    pub fn about(&mut self) {
        self.about = true;
    }

    /// Shows what's new in the version `version`, reading its notes
    /// from `source` off to the side.
    pub fn whats_new(&mut self, ctx: &egui::Context, source: Source, version: &'static str) {
        // (A rehearsing copy of the app reaches nothing on the network:
        // quietly, what would come from there isn't there.)
        if crate::rehearsal::on() {
            return;
        }
        let (found, reading) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let notes = source.list().and_then(|json| update::notes(&json, version));
            if found.send(notes).is_ok() {
                ctx.request_repaint();
            }
        });
        self.news = Some(News {
            reading: Some(reading),
            notes: None,
        });
    }

    /// Begins a message to support.
    pub fn contact(&mut self) {
        self.support = Some(Support::default());
    }

    /// Something of it is up.
    pub fn is_open(&self) -> bool {
        self.about || self.news.is_some() || self.support.is_some()
    }

    /// Shows what's up, until it's answered.
    pub fn show(&mut self, ctx: &egui::Context) {
        self.show_about(ctx);
        self.show_news(ctx);
        self.show_support(ctx);
    }

    /// The mark, the app's name and its version; whose it is, and under
    /// what license; its thanks; and the ways to its credits and its
    /// repository.
    fn show_about(&mut self, ctx: &egui::Context) {
        if !self.about {
            return;
        }
        let colors = theme::palette(ctx);
        let words = words();
        let mut done = false;
        let shown = egui::Modal::new(egui::Id::unique("about"))
            .frame(framed(ctx))
            .show(ctx, |ui| {
                ui.set_width(ABOUT_WIDE);
                ui.vertical_centered(|ui| {
                    ui.add_space(4.0);
                    let (mark, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
                    icons::paint(ui.painter(), Icon::Mark, mark, Color32::WHITE);
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new("Broidy")
                            .font(theme::font(20.0, BOLD))
                            .color(colors.text),
                    );
                    ui.add_space(2.0);
                    said(ui, &words.version_is(update::VERSION), colors.text_secondary);
                    ui.add_space(10.0);
                    said(ui, words.about_line, colors.text);
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(words.about_rights)
                            .font(theme::regular(11.5))
                            .color(colors.text_secondary),
                    );
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(words.about_thanks)
                            .font(theme::regular(11.5))
                            .color(colors.text_secondary),
                    );
                    ui.add_space(16.0);
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if widgets::capsule(ui, words.credits, false, true).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(CREDITS));
                    }
                    if widgets::capsule(ui, words.on_github, false, true).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(REPOSITORY));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        done = widgets::capsule(ui, words.ok, true, true).clicked();
                    });
                });
            });
        let keyed = [Key::Enter, Key::Escape]
            .into_iter()
            .any(|key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key)));
        if done || keyed || shown.should_close() {
            self.about = false;
        }
    }

    /// This version's notes, in a box that scrolls; while they're read,
    /// that they are; and where there are none to show, where they're
    /// read. Every release's notes are a press away.
    fn show_news(&mut self, ctx: &egui::Context) {
        let Some(news) = &mut self.news else {
            return;
        };
        if let Some(reading) = &news.reading {
            match reading.try_recv() {
                Ok(notes) => {
                    news.notes = notes.map(|notes| update::read_notes(&notes));
                    news.reading = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => news.reading = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        let colors = theme::palette(ctx);
        let words = words();
        let mut done = false;
        let shown = egui::Modal::new(egui::Id::unique("whats-new"))
            .frame(framed(ctx))
            .show(ctx, |ui| {
                ui.set_width(NEWS_WIDE);
                heading(ui, &words.whats_new_in(update::VERSION));
                ui.add_space(8.0);
                match (&news.notes, news.reading.is_some()) {
                    (Some(notes), _) => {
                        egui::ScrollArea::vertical()
                            .id_salt("release-notes")
                            .max_height(320.0)
                            .min_scrolled_height(320.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.set_width(NEWS_WIDE - 12.0);
                                ui.spacing_mut().item_spacing.y = 5.0;
                                for line in notes {
                                    noted(ui, line);
                                }
                            });
                    }
                    (None, true) => said(ui, words.reading_notes, colors.text_secondary),
                    (None, false) => said(ui, words.notes_elsewhere, colors.text_secondary),
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if widgets::capsule(ui, words.all_release_notes, false, true).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(update::ALL_RELEASES));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        done = widgets::capsule(ui, words.ok, true, true).clicked();
                    });
                });
            });
        let keyed = [Key::Enter, Key::Escape]
            .into_iter()
            .any(|key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key)));
        if done || keyed || shown.should_close() {
            self.news = None;
        }
    }

    /// A message to support: what it's about, the message, and what
    /// goes with it; and the way on to the page that takes it.
    fn show_support(&mut self, ctx: &egui::Context) {
        let Some(support) = &mut self.support else {
            return;
        };
        let colors = theme::palette(ctx);
        let words = words();
        let (mut go, mut cancel) = (false, false);
        let ready = !support.message.trim().is_empty();
        let shown = egui::Modal::new(egui::Id::unique("contact-support"))
            .frame(framed(ctx))
            .show(ctx, |ui| {
                ui.set_width(SUPPORT_WIDE);
                heading(ui, words.support_title);
                ui.add_space(4.0);
                said(ui, words.support_about, colors.text_secondary);
                ui.add_space(12.0);
                let named = |ui: &mut Ui, name: &str| {
                    ui.label(
                        egui::RichText::new(name)
                            .font(theme::regular(12.0))
                            .color(colors.text_secondary),
                    );
                    ui.add_space(4.0);
                };
                named(ui, words.support_topic);
                widgets::segmented(
                    ui,
                    "support-topic",
                    &words.support_topics,
                    &mut support.topic,
                    SUPPORT_WIDE,
                );
                ui.add_space(12.0);
                named(ui, words.message);
                // The message: a field of its own surface, a line round it
                // that's in the accent while it's typed in.
                let id = egui::Id::unique("support-message");
                let keyed = ui.memory(|memory| memory.has_focus(id));
                let (field, _) = ui.allocate_exact_size(vec2(SUPPORT_WIDE, 150.0), Sense::hover());
                let corners = CornerRadius::same(8);
                ui.painter().rect_filled(field, corners, colors.field);
                let edge = if keyed {
                    Stroke::new(1.5, colors.accent)
                } else {
                    Stroke::new(1.0, colors.divider)
                };
                ui.painter().rect_stroke(field, corners, edge, StrokeKind::Inside);
                let room = field.shrink(8.0);
                let within = egui::UiBuilder::new()
                    .max_rect(room)
                    .layout(Layout::top_down(Align::Min));
                let mut inside = ui.new_child(within);
                let output = egui::ScrollArea::vertical()
                    .id_salt("support-message")
                    .max_height(room.height())
                    .auto_shrink([false, false])
                    .show(&mut inside, |ui| {
                        egui::TextEdit::multiline(&mut support.message)
                            .id(id)
                            .font(theme::regular(13.0))
                            .text_color(colors.text)
                            .hint_text(egui::RichText::new(words.message_hint).color(colors.text_secondary))
                            .frame(egui::Frame::NONE)
                            .margin(egui::Margin::ZERO)
                            .desired_width(ui.available_width())
                            .desired_rows(7)
                            .char_limit(MOST_MESSAGE)
                            .show(ui)
                    })
                    .inner;
                let response = output.response.response.clone();
                response.widget_info(|| {
                    // (Told by its name, as the field it is.)
                    let mut told = WidgetInfo::text_edit(true, &support.message, &support.message, words.message_hint);
                    told.label = Some(words.message.to_string());
                    told
                });
                if !std::mem::replace(&mut support.begun, true) {
                    response.request_focus();
                }
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(words.sent_with(&this_app()))
                        .font(theme::regular(11.5))
                        .color(colors.text_secondary),
                );
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    go = widgets::capsule(ui, words.continue_on_github, true, ready).clicked();
                    cancel = widgets::capsule(ui, words.cancel, false, true).clicked();
                });
            });
        let escaped = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        if go && ready {
            let page = issue_page(support.topic, &support.message, &this_app());
            ctx.open_url(egui::OpenUrl::new_tab(page));
            self.support = None;
        } else if cancel || escaped || shown.should_close() {
            self.support = None;
        }
    }
}

/// A line of the notes: a heading, with room over it; a point of a
/// list, after its dot and as far in as it is, its words wrapped in the
/// room left beside the dot, each line under the one before; or a
/// paragraph.
fn noted(ui: &mut Ui, line: &Noted) {
    let colors = theme::palette(ui.ctx());
    match line {
        Noted::Heading(text) => {
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(text)
                    .font(theme::font(13.0, SEMIBOLD))
                    .color(colors.text),
            );
        }
        Noted::Point(depth, text) => {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.add_space(4.0 + *depth as f32 * 16.0);
                said(ui, "•", colors.text_secondary);
                // (Side by side, words go on as far as they're long
                // unless they're told to wrap.)
                let words = egui::RichText::new(text).font(theme::regular(13.0)).color(colors.text);
                ui.add(egui::Label::new(words).wrap());
            });
        }
        Noted::Words(text) => said(ui, text, colors.text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_to_support_is_an_issue_titled_with_what_its_about_and_how_it_begins() {
        let page = issue_page(
            1,
            "  A hoop of 200 × 300\nwould be good & useful.  ",
            "Broidy 9.9.9 on Linux (x86_64)",
        );
        assert_eq!(
            page,
            "https://github.com/monteirohat/broidy/issues/new\
             ?title=Feature%20request%3A%20A%20hoop%20of%20200%20%C3%97%20300\
             &body=A%20hoop%20of%20200%20%C3%97%20300%0Awould%20be%20good%20%26%20useful.\
             %0A%0A---%0ABroidy%209.9.9%20on%20Linux%20%28x86_64%29"
        );
        // A long first line titles it as far as there's room.
        let long = "x".repeat(200);
        let page = issue_page(0, &long, "Broidy");
        assert!(page.contains(&format!("title=Bug%3A%20{}%E2%80%A6&body=", "x".repeat(70))));
        assert!(page.contains(&format!("&body={long}%0A%0A---%0ABroidy")));
        // (A topic there isn't is the last of them.)
        assert!(issue_page(9, "?", "Broidy").contains("title=Something%20else%3A%20%3F&"));
    }

    #[test]
    fn this_app_says_its_version_and_what_its_on() {
        let app = this_app();
        assert!(app.starts_with(&format!("Broidy {} on ", update::VERSION)), "{app}");
        assert!(app.ends_with(&format!("({})", std::env::consts::ARCH)), "{app}");
    }
}
