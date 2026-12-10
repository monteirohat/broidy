//! Where the app starts: under a bar of its own, the designs there are,
//! as cards to open one from, and the way to a new one.

use crate::document::{self, Document, Kind};
use crate::gallery::{self, Pictures};
use crate::icons::{self, Icon};
use crate::theme::{self, BOLD, SEMIBOLD, faded};
use crate::unit::Unit;
use crate::update::{self, Release};
use crate::widgets;
use crate::words::words;
use broidy_engine::model::Color;
use broidy_engine::plan;
use eframe::egui::{
    self, Align, Align2, Color32, ColorImage, CornerRadius, Layout, Rect, ScrollArea, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, UiBuilder, pos2, vec2,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Round the cards, and between them.
const EDGE: f32 = 24.0;
const GAP: f32 = 20.0;
/// A card is no wider than this: one more goes in the row before it is.
const WIDEST: f32 = 300.0;
/// Between a card's edge and what's in it.
const INSIDE: f32 = 12.0;
/// Under a card's picture: its name, and when it was last changed.
const WORDS: f32 = 53.0;
/// A picture is drawn this many pixels across and down: three by four,
/// sharp on any screen.
const DRAWN: (u32, u32) = (540, 720);
/// The cloth a picture is shown on where its design doesn't say.
const NATURAL: Color32 = theme::hex(0xF1EFEA);

/// What the start screen was left asking for.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// Nothing yet.
    Stay,
    /// A new design, in the work area.
    New,
    /// The gallery, to find a file in the computer's folders.
    Gallery,
    /// This file opened in the work area.
    Open(PathBuf),
    /// The design in this tab, which has no file yet, shown again.
    Show(usize),
}

/// One of the designs there are.
#[derive(Clone, Debug, PartialEq)]
pub enum Which {
    /// One kept in a file.
    File(PathBuf),
    /// One that's open and hasn't been saved to a file yet: its tab.
    Tab(usize),
}

/// What a card says of its design, besides its picture.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Details {
    /// The hoop it's for, mm.
    hoop: (f64, f64),
    cloth: Option<Color>,
    /// There's nothing sewn in it.
    empty: bool,
}

/// A file's picture, as far as it's got.
enum Picture {
    /// Being drawn.
    Asked,
    Ready(Details, TextureHandle),
    /// The file couldn't be read.
    Failed,
}

/// What's kept of a file between one frame and the next.
struct Kept {
    /// When the file was last changed, as its picture was asked for: a
    /// file changed since is drawn again.
    changed: Option<SystemTime>,
    picture: Picture,
}

/// A card, ready to draw.
struct Card {
    which: Which,
    name: String,
    /// Under its name: when it was last changed.
    said: String,
    details: Option<Details>,
    picture: Option<TextureHandle>,
    /// Its file couldn't be read.
    failed: bool,
    /// It's the one that was in the work area last.
    last: bool,
}

/// A design as a picture three by four, the hoop fitted into it (or
/// what's sewn, where that goes past the hoop).
fn pictured(threads: &[document::Thread], hoop: (f64, f64), sewn: broidy_engine::geom::Rect) -> Option<ColorImage> {
    let reach = |least: f64, from: f64, to: f64| least.max(from.abs()).max(to.abs()) as f32;
    let (across, down) = (
        reach(hoop.0 / 2.0, sewn.min.x, sewn.max.x) * 2.0,
        reach(hoop.1 / 2.0, sewn.min.y, sewn.max.y) * 2.0,
    );
    // (A little room round it, as the cards of the iPad have.)
    let (wide, tall) = (DRAWN.0 as f32 * 0.91, DRAWN.1 as f32 * 0.93);
    let scale = (wide / across.max(1.0)).min(tall / down.max(1.0));
    gallery::drawn(threads, (0.0, 0.0), scale, DRAWN)
}

/// A file's design as a picture, with what its card says of it.
fn picture(file: &Path) -> Option<(ColorImage, Details)> {
    let (design, _, _) = document::read(file).ok()?;
    let sewn = plan::plan(&design);
    let hoop = (design.hoop.width, design.hoop.height);
    let details = Details {
        hoop,
        cloth: design.view.cloth,
        empty: sewn.stitch_count() == 0,
    };
    let bounds = if details.empty {
        broidy_engine::geom::Rect::default()
    } else {
        sewn.bounds()
    };
    let image = pictured(&document::threads(&sewn), hoop, bounds)?;
    Some((image, details))
}

/// How many cards go in a row so many points wide: as many as keep each
/// no wider than [`WIDEST`], and never fewer than two.
fn across(width: f32) -> usize {
    (((width - 2.0 * EDGE + GAP) / (WIDEST + GAP)).ceil() as usize).max(2)
}

/// The start screen: what's kept of it from one showing to the next.
pub struct Home {
    pictures: Pictures<Details>,
    files: HashMap<PathBuf, Kept>,
    /// The pictures of the designs that are open with no file yet, by
    /// which working out of their stitches each was drawn from.
    open: HashMap<u64, TextureHandle>,
}

impl Home {
    pub fn new(ctx: &egui::Context) -> Home {
        Home {
            pictures: Pictures::new(ctx, picture),
            files: HashMap::new(),
            open: HashMap::new(),
        }
    }

    /// Takes in the pictures drawn since the last frame.
    fn collect(&mut self, ctx: &egui::Context) {
        while let Ok(made) = self.pictures.made.try_recv() {
            let Some(kept) = self.files.get_mut(&made.file) else {
                continue;
            };
            kept.picture = match made.picture {
                Some((image, details)) => {
                    let name = format!("home-{}", made.file.display());
                    Picture::Ready(details, ctx.load_texture(name, image, TextureOptions::LINEAR))
                }
                None => Picture::Failed,
            };
        }
    }

    /// The card of a design that's open and has no file yet.
    fn card_of_tab(&mut self, ctx: &egui::Context, tab: usize, document: &Document, last: Option<&Which>) -> Card {
        let hoop = (document.design.hoop.width, document.design.hoop.height);
        let empty = document.stats.stitches == 0;
        let planned = document.planned();
        let picture = (!empty).then(|| {
            (self.open.entry(planned))
                .or_insert_with(|| {
                    let image = pictured(&document.threads, hoop, document.plan.bounds())
                        .unwrap_or_else(|| ColorImage::filled([1, 1], Color32::TRANSPARENT));
                    ctx.load_texture(format!("home-open-{planned}"), image, TextureOptions::LINEAR)
                })
                .clone()
        });
        let which = Which::Tab(tab);
        Card {
            last: last == Some(&which),
            which,
            name: document.title(),
            said: words().not_saved_yet.to_string(),
            details: Some(Details {
                hoop,
                cloth: document.design.view.cloth,
                empty,
            }),
            picture,
            failed: false,
        }
    }

    /// The card of a design kept in a file: its picture is asked for
    /// the first time, and again once the file has changed.
    fn card_of_file(&mut self, file: &Path, now: SystemTime, last: Option<&Which>) -> (Card, Option<SystemTime>) {
        let changed = std::fs::metadata(file).and_then(|data| data.modified()).ok();
        let is_stale = self.files.get(file).is_none_or(|kept| kept.changed != changed);
        if is_stale && self.pictures.ask.send((0, file.to_path_buf())).is_ok() {
            // (The picture there was stays until the new one's drawn.)
            let kept = self.files.entry(file.to_path_buf()).or_insert(Kept {
                changed,
                picture: Picture::Asked,
            });
            kept.changed = changed;
        }
        let (details, picture, failed) = match self.files.get(file).map(|kept| &kept.picture) {
            Some(Picture::Ready(details, picture)) => (Some(*details), Some(picture.clone()), false),
            Some(Picture::Failed) => (None, None, true),
            _ => (None, None, false),
        };
        // A machine's file says which kind it is, before when.
        let ago = changed.map(|changed| {
            let since = now.duration_since(changed).unwrap_or(Duration::ZERO);
            words().ago(since.as_secs())
        });
        let kind = match Kind::by_name(file) {
            Some(Kind::MachineFile) => (file.extension()).map(|kind| kind.to_string_lossy().to_uppercase()),
            _ => None,
        };
        let said = match (kind, ago) {
            (Some(kind), Some(ago)) => format!("{kind} · {ago}"),
            (Some(said), None) | (None, Some(said)) => said,
            (None, None) => String::new(),
        };
        let which = Which::File(file.to_path_buf());
        let card = Card {
            last: last == Some(&which),
            which,
            name: (file.file_stem()).map_or_else(String::new, |stem| stem.to_string_lossy().into_owned()),
            said,
            details,
            picture,
            failed,
        };
        (card, changed)
    }

    /// Shows the designs there are in the room there is: the ones open
    /// with no file yet, each by its tab, then the files opened lately.
    /// `last` is the one that was in the work area last, each hoop is
    /// told in `unit`, and `newer` is the newer version of the app there
    /// is to get, for its bar to offer.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        open: &[(usize, &Document)],
        files: &[PathBuf],
        last: Option<&Which>,
        unit: Unit,
        newer: Option<&Release>,
    ) -> Outcome {
        let colors = theme::palette(ui.ctx());
        let ctx = ui.ctx().clone();
        self.collect(&ctx);
        let now = SystemTime::now();
        let mut cards: Vec<Card> = (open.iter())
            .map(|(tab, document)| self.card_of_tab(&ctx, *tab, document, last))
            .collect();
        // (Of the files, the ones that are still there.)
        let mut latest: Option<SystemTime> = None;
        for file in files.iter().filter(|file| file.is_file()) {
            let (card, changed) = self.card_of_file(file, now, last);
            latest = latest.max(changed);
            cards.push(card);
        }
        // What's not on the screen any more isn't kept.
        (self.open).retain(|planned, _| open.iter().any(|(_, document)| document.planned() == *planned));
        self.files.retain(|file, _| files.contains(file));
        // ("8 minutes ago" goes out of date by itself.)
        ctx.request_repaint_after(Duration::from_secs(30));

        let mut outcome = bar(ui, newer);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(colors.window))
            .show(ui, |ui| {
                if cards.is_empty() {
                    if first_design(ui) {
                        outcome = Outcome::New;
                    }
                    return;
                }
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    // When the latest of them was changed: where one's
                    // open that isn't saved yet, that's now.
                    let edited = match (open.is_empty(), latest) {
                        (false, _) => Some(words().ago(0)),
                        (true, Some(latest)) => {
                            Some(words().ago(now.duration_since(latest).unwrap_or(Duration::ZERO).as_secs()))
                        }
                        (true, None) => None,
                    };
                    heading(ui, cards.len(), edited);
                    if let Some(which) = grid(ui, &cards, unit) {
                        outcome = match which {
                            Which::File(file) => Outcome::Open(file),
                            Which::Tab(tab) => Outcome::Show(tab),
                        };
                    }
                });
            });
        outcome
    }
}

/// The start screen's own bar, across the top: at its left end a new
/// design, then the gallery; and at its right end the mark and the
/// app's name, with the way to a newer version of the app before them,
/// where there's one. It gives what was asked for in it.
fn bar(ui: &mut Ui, newer: Option<&Release>) -> Outcome {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let mut outcome = Outcome::Stay;
    egui::Panel::top("home-bar")
        .exact_size(52.0)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(colors.bar)
                .inner_margin(egui::Margin::symmetric(16, 0)),
        )
        .show(ui, |ui| {
            let room = ui.max_rect().expand2(vec2(16.0, 0.0));
            ui.painter()
                .hline(room.x_range(), room.bottom() - 0.5, Stroke::new(1.0, colors.divider));
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if widgets::capsule(ui, said.new, true, true).clicked() {
                    outcome = Outcome::New;
                }
                if widgets::capsule(ui, said.gallery, false, true).clicked() {
                    outcome = Outcome::Gallery;
                }
                // (From the right: the name, the mark before it, and
                // before them the newer version.)
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.label(
                        egui::RichText::new("Broidy")
                            .font(theme::font(16.0, BOLD))
                            .color(colors.text),
                    );
                    let (mark, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                    icons::paint(ui.painter(), Icon::Mark, mark, Color32::WHITE);
                    if let Some(release) = newer {
                        ui.add_space(6.0);
                        update::button(ui, release);
                    }
                });
            });
        });
    outcome
}

/// Over the cards: "Your designs", and under it how many there are and
/// when the latest was changed.
fn heading(ui: &mut Ui, count: usize, edited: Option<String>) {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let (room, _) = ui.allocate_exact_size(vec2(ui.available_width(), 96.0), Sense::hover());
    let title = widgets::words_at(
        ui,
        room.left_top() + vec2(EDGE, 20.0),
        Align2::LEFT_TOP,
        said.your_designs,
        theme::font(24.0, BOLD),
        colors.text,
    );
    let mut counted = said.designs_found(count);
    if let Some(edited) = edited {
        counted = format!("{counted} · {}", said.last_edited(&edited));
    }
    let under = widgets::words_at(
        ui,
        title.left_bottom() + vec2(0.0, 3.0),
        Align2::LEFT_TOP,
        &counted,
        theme::regular(13.0),
        colors.text,
    );
    // (Read as one, as the heading it is.)
    let whole = ui.interact(title.union(under), ui.scope_id().with("heading"), Sense::hover());
    let read = format!("{}, {counted}", said.your_designs);
    whole.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Heading, true, &read));
}

/// The cards, in rows. Gives the one that was clicked.
fn grid(ui: &mut Ui, cards: &[Card], unit: Unit) -> Option<Which> {
    let colors = theme::palette(ui.ctx());
    let width = ui.available_width();
    let across = across(width);
    let wide = (width - 2.0 * EDGE - (across - 1) as f32 * GAP) / across as f32;
    let picture_wide = wide - 2.0 * INSIDE;
    let tall = INSIDE + picture_wide * 4.0 / 3.0 + INSIDE + WORDS;
    let rows = cards.len().div_ceil(across);
    let height = rows as f32 * tall + rows.saturating_sub(1) as f32 * GAP + EDGE;
    let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let mut clicked = None;
    for (i, card) in cards.iter().enumerate() {
        let (row, column) = (i / across, i % across);
        let rect = Rect::from_min_size(
            area.min + vec2(EDGE + column as f32 * (wide + GAP), row as f32 * (tall + GAP)),
            vec2(wide, tall),
        );
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let response = ui.interact(rect, ui.scope_id().with(("card", i)), Sense::click());
        // (Read as one: its name, its hoop, when it was changed, and
        // that it was the last one opened.)
        let hoop = (card.details).map(|details| words().size(details.hoop.0, details.hoop.1, unit));
        let last = card.last.then_some(words().last_opened);
        let read = [
            Some(card.name.as_str()),
            hoop.as_deref(),
            Some(card.said.as_str()),
            last,
        ];
        let read = read.into_iter().flatten().collect::<Vec<_>>().join(", ");
        response.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &read));
        if response.clicked() {
            clicked = Some(card.which.clone());
        }

        let corners = CornerRadius::same(22);
        ui.painter().rect_filled(rect, corners, colors.card);
        let edge = if card.last {
            Stroke::new(2.0, colors.accent)
        } else if response.hovered() {
            Stroke::new(1.0, faded(colors.text, 0.30))
        } else {
            Stroke::new(1.0, faded(colors.text, 0.08))
        };
        ui.painter().rect_stroke(rect, corners, edge, StrokeKind::Inside);

        // Its picture, on the cloth it's sewn on.
        let picture = Rect::from_min_size(
            rect.min + vec2(INSIDE, INSIDE),
            vec2(picture_wide, picture_wide * 4.0 / 3.0),
        );
        let cloth = (card.details)
            .and_then(|details| details.cloth)
            .map_or(NATURAL, |cloth| Color32::from_rgb(cloth.r, cloth.g, cloth.b));
        ui.painter().rect_filled(picture, CornerRadius::same(14), cloth);
        match &card.picture {
            Some(texture) if card.details.is_some_and(|details| !details.empty) => {
                let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                egui::Image::new((texture.id(), picture.size()))
                    .uv(whole)
                    .corner_radius(CornerRadius::same(14))
                    .paint_at(ui, picture);
            }
            _ if card.failed => {
                widgets::words_at(
                    ui,
                    picture.center(),
                    Align2::CENTER_CENTER,
                    words().unreadable,
                    theme::regular(12.0),
                    theme::hex(0x77777B),
                );
            }
            // Nothing sewn, or its picture still to come: the
            // capybara, faint.
            _ => {
                let capybara = Rect::from_center_size(picture.center(), vec2(76.0, 46.0));
                icons::paint(ui.painter(), Icon::Capybara, capybara, faded(Color32::BLACK, 0.18));
            }
        }
        // On the picture: the hoop it's for and, on the one that was
        // in the work area last, that it was. Side by side; one under
        // the other where they don't go so.
        let mut at = picture.min + vec2(10.0, 10.0);
        if let Some(details) = card.details {
            let said = words().size(details.hoop.0, details.hoop.1, unit);
            let hoop = badge(
                ui,
                at,
                Align2::LEFT_TOP,
                &said,
                faded(Color32::BLACK, 0.62),
                Color32::WHITE,
            );
            at = hoop.left_bottom() + vec2(0.0, 6.0);
            if card.last {
                let font = theme::font(11.0, SEMIBOLD);
                let needed = ui
                    .painter()
                    .layout_no_wrap(words().last_opened.to_string(), font, colors.on_accent)
                    .size()
                    .x
                    + 18.0;
                let (corner, anchor) = if hoop.right() + 6.0 + needed <= picture.right() - 10.0 {
                    (picture.right_top() + vec2(-10.0, 10.0), Align2::RIGHT_TOP)
                } else {
                    (at, Align2::LEFT_TOP)
                };
                badge(ui, corner, anchor, words().last_opened, colors.accent, colors.on_accent);
            }
        } else if card.last {
            badge(
                ui,
                at,
                Align2::LEFT_TOP,
                words().last_opened,
                colors.accent,
                colors.on_accent,
            );
        }

        // Under it, its name, and when it was last changed.
        let from = picture.left_bottom() + vec2(2.0, INSIDE);
        let name = widgets::fitted(
            ui,
            &card.name,
            theme::font(14.0, SEMIBOLD),
            colors.text,
            picture_wide - 4.0,
        );
        let down = name.size().y;
        ui.painter().galley(from, name, colors.text);
        let said = widgets::fitted(
            ui,
            &card.said,
            theme::regular(11.5),
            colors.text_secondary,
            picture_wide - 4.0,
        );
        ui.painter()
            .galley(from + vec2(0.0, down + 5.0), said, colors.text_secondary);
    }
    clicked
}

/// A few words in a capsule, on a picture: a corner of it at `at`.
fn badge(ui: &Ui, at: egui::Pos2, anchor: Align2, said: &str, fill: Color32, ink: Color32) -> Rect {
    let words = ui
        .painter()
        .layout_no_wrap(said.to_string(), theme::font(11.0, SEMIBOLD), ink);
    let rect = anchor.anchor_size(at, vec2(words.size().x + 18.0, 22.0));
    ui.painter().rect_filled(rect, CornerRadius::same(11), fill);
    ui.painter().galley(rect.center() - words.size() / 2.0, words, ink);
    rect
}

/// Nothing drawn yet: one thing to do, in the middle of the screen.
/// True once it's pressed.
fn first_design(ui: &mut Ui) -> bool {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let room = ui.available_rect_before_wrap();
    // A little above the middle, where the eye rests.
    let top = (room.center().y - 40.0 - 115.0).max(room.top() + 16.0);
    let within = Rect::from_min_max(pos2(room.left() + 32.0, top), room.max - vec2(32.0, 0.0));
    let mut inside = ui.new_child(
        UiBuilder::new()
            .max_rect(within)
            .layout(Layout::top_down(Align::Center)),
    );
    let ui = &mut inside;
    ui.spacing_mut().item_spacing.y = 0.0;
    // A zigzag stitch sewn along a wave.
    let (wave, _) = ui.allocate_exact_size(vec2(260.0, 64.0), Sense::hover());
    let turns = 34;
    let points: Vec<egui::Pos2> = (0..=turns)
        .map(|i| {
            let t = i as f32 / turns as f32;
            let along = wave.center().y - wave.height() * 0.26 * (t * std::f32::consts::TAU).sin();
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            pos2(wave.left() + wave.width() * t, along + wave.height() * 0.2 * side)
        })
        .collect();
    ui.painter()
        .add(egui::Shape::line(points, Stroke::new(2.5, colors.accent)));
    ui.add_space(20.0);
    ui.label(
        egui::RichText::new(said.first_embroidery)
            .font(theme::font(24.0, BOLD))
            .color(colors.text),
    );
    ui.add_space(8.0);
    ui.scope(|ui| {
        ui.set_max_width(420.0);
        ui.add(
            egui::Label::new(
                egui::RichText::new(said.first_embroidery_hint)
                    .font(theme::regular(14.0))
                    .color(colors.text_secondary),
            )
            .wrap()
            .halign(Align::Center),
        );
    });
    ui.add_space(20.0);
    widgets::capsule(ui, said.new_design, true, true).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use broidy_engine::geom::{Path as Outline, pt};
    use broidy_engine::io;
    use broidy_engine::model::{Design, Object, RunStitch, Stitch};

    #[test]
    fn a_row_has_as_many_cards_as_keep_each_from_being_too_wide() {
        assert_eq!(across(1180.0), 4);
        assert_eq!(across(1280.0), 4);
        assert_eq!(across(800.0), 3);
        assert_eq!(across(1920.0), 6);
        assert_eq!(across(300.0), 2);
    }

    #[test]
    fn a_files_picture_fits_its_hoop_and_says_what_its_for() {
        let folder = std::env::temp_dir().join(format!("broidy-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let mut design = Design::new("line");
        design.hoop.width = 130.0;
        design.hoop.height = 180.0;
        design.add(Object::new(
            Outline::line(pt(-20.0, 0.0), pt(20.0, 0.0)),
            Stitch::Run(RunStitch::default()),
            Color::rgb(200, 16, 46),
        ));
        let file = folder.join("line.svg");
        std::fs::write(&file, io::design_to_svg(&design)).unwrap();

        let (image, details) = picture(&file).unwrap();
        assert_eq!(image.size, [DRAWN.0 as usize, DRAWN.1 as usize]);
        assert_eq!(details.hoop, (130.0, 180.0));
        assert!(!details.empty);
        // Red thread across the middle: 40 mm of a hoop 130 across, so
        // under a third of the picture's width, and clear at its edges.
        let row = DRAWN.1 as usize / 2;
        let is_red = |x: usize, y: usize| {
            let p = image.pixels[y * DRAWN.0 as usize + x];
            p.a() > 100 && p.r() > 80 && p.g() < 40
        };
        // (The line is thin, and falls between two rows of pixels.)
        let red: Vec<usize> = (0..DRAWN.0 as usize)
            .filter(|x| (row - 2..=row + 1).any(|y| is_red(*x, y)))
            .collect();
        let (first, last) = (red[0], red[red.len() - 1]);
        assert!((140..=180).contains(&(last - first)), "{first}..{last}");
        assert!((first + last).abs_diff(DRAWN.0 as usize) < 6, "{first}..{last}");

        // One with nothing sewn says so; one that can't be read has none.
        let empty = folder.join("empty.svg");
        std::fs::write(&empty, io::design_to_svg(&Design::new("empty"))).unwrap();
        assert!(picture(&empty).unwrap().1.empty);
        std::fs::write(folder.join("broken.pes"), "not a pes").unwrap();
        assert!(picture(&folder.join("broken.pes")).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
