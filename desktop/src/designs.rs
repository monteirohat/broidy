//! The designs there are to download: the catalog of them, read from
//! where it's kept, and the window they're chosen in, opened from the
//! start screen. One downloaded is a file among the app's own, and one
//! of the designs the start screen has from then on.

use crate::document;
use crate::home;
use crate::icons::{self, Icon};
use crate::settings::Settings;
use crate::shapes::{Failure, language};
use crate::theme::{self, SEMIBOLD, faded};
use crate::unit::Unit;
use crate::widgets;
use crate::words::words;
use broidy_engine::designs::{Catalog, CatalogDesign, said_in};
use broidy_engine::io::{self, SvgOptions};
use broidy_engine::model::Color;
use eframe::egui::{
    self, Align, Align2, Color32, ColorImage, CornerRadius, Key, Layout, Margin, Modifiers, Rect, Sense, Stroke,
    StrokeKind, TextureHandle, TextureOptions, Ui, pos2, vec2,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

/// Where the catalog of designs is: the `designs` folder of the engine's
/// repository, read as it is on `main`, each design's file beside it.
/// Any design added there since the app was built is there to download.
pub const CATALOG: &str = "https://raw.githubusercontent.com/monteirohat/broidy/main/designs/index.json";

/// The window's size, where the app's own has room for it.
const WIDE: f32 = 860.0;
const TALL: f32 = 640.0;
const HEAD: f32 = 56.0;
/// Round the cards, between them, and between one group and the next.
const EDGE: f32 = 24.0;
const APART: f32 = 16.0;
const GROUPS_APART: f32 = 28.0;
/// A card is no narrower than this, and has this much round what's in
/// it; under its picture come its name, two lines of what's said of it
/// and its button.
const NARROWEST: f32 = 170.0;
const INSIDE: f32 = 10.0;
const UNDER: f32 = 104.0;
/// The cloth a picture is shown on where its design doesn't say.
const NATURAL: Color32 = theme::hex(0xF1EFEA);

/// A design downloaded from the catalog: the file it was kept in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DownloadedDesign {
    /// What it goes by in the catalog: `heart-patch`.
    pub id: String,
    pub file: PathBuf,
}

/// Where the catalog is read from.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Source {
    /// The repository, at [`CATALOG`].
    #[default]
    Repository,
    /// A folder on this computer that holds the catalog as the
    /// repository does, for what can't reach it: the tests.
    Folder(PathBuf),
}

impl Source {
    /// The catalog as it is now. (It waits for the answer: not to be
    /// asked for where the window is drawn, of the repository.)
    pub fn catalog(&self) -> Result<Catalog, Failure> {
        let json = self.file("index.json")?;
        Catalog::read(&json).map_err(|_| Failure::Unreadable)
    }

    /// One of the catalog's files, by where the catalog says it is.
    pub fn file(&self, file: &str) -> Result<Vec<u8>, Failure> {
        match self {
            Source::Folder(folder) => std::fs::read(folder.join(file)).map_err(|_| Failure::Unreachable),
            Source::Repository => {
                let folder = CATALOG.rsplit_once('/').map_or(CATALOG, |(folder, _)| folder);
                let agent: ureq::Agent = ureq::Agent::config_builder()
                    .timeout_global(Some(Duration::from_secs(20)))
                    .build()
                    .into();
                let mut answer = (agent.get(format!("{folder}/{file}")).call()).map_err(|_| Failure::Unreachable)?;
                (answer.body_mut().read_to_vec()).map_err(|_| Failure::Unreachable)
            }
        }
    }

    /// Whether what's asked of it takes a while to come.
    fn waits(&self) -> bool {
        matches!(self, Source::Repository)
    }
}

/// A design's file as it came from the catalog, and how it looks: its
/// picture, and the cloth it's on where it says.
struct Piece {
    svg: Vec<u8>,
    picture: Option<(ColorImage, Option<Color>)>,
}

/// A design of the catalog, fetched and drawn: not one, of a file that
/// isn't a design Broidy kept.
fn piece(source: &Source, file: &str) -> Result<Piece, Failure> {
    let svg = source.file(file)?;
    if !io::is_design_svg(&svg) {
        return Err(Failure::Unreadable);
    }
    let options = SvgOptions {
        fonts: document::fonts().clone(),
        ..SvgOptions::default()
    };
    let (design, _) = io::design_from_svg(&svg, "design", &options).map_err(|_| Failure::Unreadable)?;
    Ok(Piece {
        picture: home::pictured_design(&design),
        svg,
    })
}

/// The folder downloaded designs are kept in, among the app's own
/// files: none, where its settings are kept nowhere.
pub fn folder(settings: &Settings) -> Option<PathBuf> {
    Some(settings.folder()?.join("designs"))
}

/// What a design's file is called: its title, without what a file's
/// name can't have; or what it goes by, where nothing's left of that.
fn file_name(title: &str, id: &str) -> String {
    let allowed: String = (title.chars())
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let name = allowed.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = name.trim_matches('.').trim();
    if name.is_empty() {
        id.to_string()
    } else {
        name.to_string()
    }
}

/// Keeps a design downloaded: its file written among the app's own,
/// called by its title (numbered, where there's one of that name), and
/// the design the latest of the ones the start screen has. Its file; or
/// none, where it couldn't be written.
fn keep(settings: &mut Settings, design: &CatalogDesign, svg: &[u8]) -> Option<PathBuf> {
    let folder = folder(settings)?;
    std::fs::create_dir_all(&folder).ok()?;
    let name = file_name(design.title_in(language()), &design.id);
    let mut file = folder.join(format!("{name}.svg"));
    let mut count = 2;
    while file.exists() {
        file = folder.join(format!("{name} {count}.svg"));
        count += 1;
    }
    std::fs::write(&file, svg).ok()?;
    settings.downloaded_design(&design.id, &file);
    Some(file)
}

/// What the window was left asking for.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// Nothing yet.
    Stay,
    /// Put away.
    Close,
    /// Put away, and this file, a design downloaded, opened in the work
    /// area.
    Open(PathBuf),
}

/// The catalog, as far as it's got.
enum Read {
    Asked,
    Failed,
    Loaded(Catalog),
}

/// A design's file, as far as it's got.
enum Got {
    Asked,
    Failed,
    Ready {
        svg: Vec<u8>,
        picture: Option<TextureHandle>,
        cloth: Option<Color>,
    },
}

/// What's come of what was asked for.
enum Arrived {
    Catalog(Result<Catalog, Failure>),
    /// A design's file, by what the design goes by.
    Piece(String, Result<Piece, Failure>),
}

/// What was pressed in the window, to be done once it's drawn.
#[derive(Default)]
struct Pressed {
    done: bool,
    again: bool,
    /// The designs whose files are to be asked for: the ones shown for
    /// the first time, or asked for again.
    ask: Vec<CatalogDesign>,
    download: Option<CatalogDesign>,
    open: Option<PathBuf>,
}

/// The window of the designs there are to download, while it's open.
pub struct GetDesigns {
    catalog: Read,
    /// Each design's file, by what the design goes by.
    pieces: HashMap<String, Got>,
    /// Which asking of the catalog this is: what comes of an earlier
    /// one is passed over.
    round: u64,
    give: Sender<(u64, Arrived)>,
    arrived: Receiver<(u64, Arrived)>,
    /// The design that couldn't be kept when it was downloaded.
    couldnt: Option<String>,
}

impl GetDesigns {
    /// The window, with the catalog asked for.
    pub fn asking(source: &Source, ctx: &egui::Context) -> GetDesigns {
        let (give, arrived) = mpsc::channel();
        let mut window = GetDesigns {
            catalog: Read::Asked,
            pieces: HashMap::new(),
            round: 0,
            give,
            arrived,
            couldnt: None,
        };
        window.ask_catalog(source, ctx);
        window
    }

    /// Asks `source` for something, off to one side where it takes a
    /// while, and has what comes of it arrive here.
    fn fetch(&self, source: &Source, ctx: &egui::Context, what: impl FnOnce(&Source) -> Arrived + Send + 'static) {
        // (A rehearsing copy of the app reaches nothing on the network:
        // quietly, what would come from there isn't there.)
        if crate::rehearsal::on() {
            return;
        }
        let (give, round) = (self.give.clone(), self.round);
        if source.waits() {
            let (source, ctx) = (source.clone(), ctx.clone());
            std::thread::spawn(move || {
                let _ = give.send((round, what(&source)));
                ctx.request_repaint();
            });
        } else {
            // (Nothing to wait for.)
            let _ = give.send((round, what(source)));
        }
    }

    /// Asks for the catalog, from where it's kept.
    fn ask_catalog(&mut self, source: &Source, ctx: &egui::Context) {
        self.round += 1;
        self.catalog = Read::Asked;
        self.pieces.clear();
        self.couldnt = None;
        self.fetch(source, ctx, |source| Arrived::Catalog(source.catalog()));
    }

    /// Asks for a design's file, to show it and to have it to keep.
    fn ask_piece(&mut self, source: &Source, ctx: &egui::Context, design: &CatalogDesign) {
        self.pieces.insert(design.id.clone(), Got::Asked);
        let (id, file) = (design.id.clone(), design.file.clone());
        self.fetch(source, ctx, move |source| {
            let piece = piece(source, &file);
            Arrived::Piece(id, piece)
        });
    }

    /// Takes in what's arrived since the last frame.
    fn take_in(&mut self, ctx: &egui::Context) {
        while let Ok((round, arrived)) = self.arrived.try_recv() {
            if round != self.round {
                continue;
            }
            match arrived {
                Arrived::Catalog(Ok(catalog)) => self.catalog = Read::Loaded(catalog),
                Arrived::Catalog(Err(_)) => self.catalog = Read::Failed,
                Arrived::Piece(id, Ok(piece)) => {
                    let (picture, cloth) = match piece.picture {
                        Some((image, cloth)) => {
                            let name = format!("get-design-{id}");
                            (Some(ctx.load_texture(name, image, TextureOptions::LINEAR)), cloth)
                        }
                        None => (None, None),
                    };
                    let ready = Got::Ready {
                        svg: piece.svg,
                        picture,
                        cloth,
                    };
                    self.pieces.insert(id, ready);
                }
                Arrived::Piece(id, Err(_)) => {
                    self.pieces.insert(id, Got::Failed);
                }
            }
        }
    }

    /// The window, until it's put away or a design downloaded is opened
    /// from it. Sizes are told in `unit`.
    pub fn show(&mut self, ctx: &egui::Context, settings: &mut Settings, source: &Source, unit: Unit) -> Outcome {
        self.take_in(ctx);
        let colors = theme::palette(ctx);
        let said = words();
        let mut pressed = Pressed::default();
        let frame = egui::Frame::popup(&ctx.global_style())
            .inner_margin(Margin::ZERO)
            .corner_radius(theme::TILE);
        let modal = egui::Modal::new(egui::Id::unique("get-designs"))
            .frame(frame)
            .show(ctx, |ui| {
                // (No larger than the window it's over has room for.)
                let room = ui.ctx().content_rect().size();
                let size = vec2(
                    WIDE.min(room.x - 60.0).max(2.0 * NARROWEST + 2.0 * EDGE + APART),
                    TALL.min(room.y - 60.0).max(320.0),
                );
                let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
                let head = Rect::from_min_max(whole.min, pos2(whole.right(), whole.top() + HEAD));
                let at = head.left_center() + vec2(EDGE, 0.0);
                let font = theme::font(16.0, SEMIBOLD);
                let title = widgets::words_at(ui, at, Align2::LEFT_CENTER, said.get_designs, font, colors.text);
                let heading = ui.interact(title, ui.scope_id().with("title"), Sense::hover());
                heading.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, said.get_designs));
                let within = egui::UiBuilder::new()
                    .id_salt("head")
                    .max_rect(head.shrink2(vec2(14.0, 0.0)))
                    .layout(Layout::right_to_left(Align::Center));
                let mut inside = ui.new_child(within);
                pressed.done = widgets::capsule(&mut inside, said.done, true, true).clicked();
                let line = Stroke::new(1.0, colors.divider);
                ui.painter().hline(head.x_range(), head.bottom() - 0.5, line);

                let body = Rect::from_min_max(head.left_bottom(), whole.max);
                let within = egui::UiBuilder::new().id_salt("body").max_rect(body);
                let mut inside = ui.new_child(within);
                let ui = &mut inside;
                match &self.catalog {
                    Read::Asked => in_the_middle(ui, |ui| {
                        ui.add(egui::Spinner::new().size(22.0));
                        ui.add_space(10.0);
                        widgets::quiet(ui, said.loading_designs, 13.0);
                    }),
                    Read::Failed => in_the_middle(ui, |ui| {
                        told(ui, said.couldnt_load_designs, said.check_the_connection);
                        ui.add_space(14.0);
                        pressed.again = widgets::capsule(ui, said.try_again, true, true).clicked();
                    }),
                    Read::Loaded(catalog) if catalog.designs.is_empty() => in_the_middle(ui, |ui| {
                        told(ui, said.no_designs_to_get, said.designs_come_later);
                    }),
                    Read::Loaded(catalog) => {
                        let shown = Shown {
                            pieces: &self.pieces,
                            settings,
                            unit,
                            couldnt: self.couldnt.as_deref(),
                        };
                        // (Its bar keeps clear of the window's round corner.)
                        let bar = Rect::from_min_max(body.min, body.max - vec2(0.0, theme::TILE));
                        egui::ScrollArea::vertical()
                            .id_salt("get-designs")
                            .auto_shrink(false)
                            .scroll_bar_rect(bar)
                            .show(ui, |ui| groups(ui, catalog, &shown, &mut pressed));
                    }
                }
            });
        // Escape puts it away, and so does a press beside it.
        let left = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        let away = modal.backdrop_response.clicked();

        if pressed.again {
            self.ask_catalog(source, ctx);
        }
        for design in &pressed.ask {
            self.ask_piece(source, ctx, design);
        }
        if let Some(design) = &pressed.download
            && let Some(Got::Ready { svg, .. }) = self.pieces.get(&design.id)
        {
            self.couldnt = match keep(settings, design, svg) {
                Some(_) => None,
                None => Some(design.id.clone()),
            };
        }
        match pressed.open {
            Some(file) => Outcome::Open(file),
            None if pressed.done || left || away => Outcome::Close,
            None => Outcome::Stay,
        }
    }
}

/// What the cards are drawn from, besides the catalog.
struct Shown<'a> {
    pieces: &'a HashMap<String, Got>,
    settings: &'a Settings,
    unit: Unit,
    couldnt: Option<&'a str>,
}

/// A few things said in the middle of the room there is, in place of
/// the designs.
pub(crate) fn in_the_middle(ui: &mut Ui, said: impl FnOnce(&mut Ui)) {
    let room = ui.available_size();
    ui.allocate_ui_with_layout(room, Layout::top_down(Align::Center), |ui| {
        ui.set_min_size(room);
        ui.add_space((room.y * 0.5 - 40.0).max(16.0));
        said(ui);
    });
}

/// What there is to tell in place of the designs: in a few words, and
/// what to do about it under them.
pub(crate) fn told(ui: &mut Ui, title: &str, more: &str) {
    let colors = theme::palette(ui.ctx());
    ui.label(
        egui::RichText::new(title)
            .font(theme::font(15.0, SEMIBOLD))
            .color(colors.text),
    );
    ui.add_space(6.0);
    widgets::quiet(ui, more, 13.0);
}

/// The catalog's designs by their groups, each group under its title:
/// a card each, in rows.
fn groups(ui: &mut Ui, catalog: &Catalog, shown: &Shown<'_>, pressed: &mut Pressed) {
    let colors = theme::palette(ui.ctx());
    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    let width = ui.available_width();
    let wide = width - 2.0 * EDGE;
    let across = (((wide + APART) / (NARROWEST + APART)).floor() as usize).max(1);
    let each = (wide - (across - 1) as f32 * APART) / across as f32;
    let tall = INSIDE + (each - 2.0 * INSIDE) * 4.0 / 3.0 + UNDER;
    let mut first = true;
    for group in &catalog.groups {
        let theirs: Vec<&CatalogDesign> = (catalog.designs.iter())
            .filter(|design| design.group == group.id)
            .collect();
        if theirs.is_empty() {
            continue;
        }
        ui.add_space(if std::mem::take(&mut first) { EDGE } else { GROUPS_APART });
        let (named, _) = ui.allocate_exact_size(vec2(width, 20.0), Sense::hover());
        let title = said_in(&group.title, language());
        let font = theme::font(15.0, SEMIBOLD);
        let at = named.left_center() + vec2(EDGE, 0.0);
        let drawn = widgets::words_at(ui, at, Align2::LEFT_CENTER, title, font, colors.text);
        let heading = ui.interact(drawn, ui.scope_id().with(("group", &group.id)), Sense::hover());
        heading.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, title));
        ui.add_space(12.0);
        let rows = theirs.len().div_ceil(across);
        let height = rows as f32 * tall + rows.saturating_sub(1) as f32 * APART;
        let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        for (i, design) in theirs.into_iter().enumerate() {
            let (row, column) = (i / across, i % across);
            let rect = Rect::from_min_size(
                area.min + vec2(EDGE + column as f32 * (each + APART), row as f32 * (tall + APART)),
                vec2(each, tall),
            );
            if ui.is_rect_visible(rect) {
                card(ui, rect, design, shown, pressed);
            }
        }
    }
    ui.add_space(EDGE);
}

/// A design's card: its picture on its cloth, its name, the size of
/// what it sews, its stitches and its threads, and its button: Download,
/// or, of one that's been, Open.
fn card(ui: &mut Ui, rect: Rect, design: &CatalogDesign, shown: &Shown<'_>, pressed: &mut Pressed) {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let title = design.title_in(language());
    let kept = shown.settings.design_kept(&design.id);
    let got = shown.pieces.get(&design.id);
    if got.is_none() {
        // (Its file is asked for the first time it's seen.)
        pressed.ask.push(design.clone());
    }
    let size = said.size(design.size[0], design.size[1], shown.unit);
    let sewn = format!(
        "{} · {}",
        said.stitches(design.stitches),
        said.color_count(design.colors)
    );

    // Read as one, as the card it is.
    let whole = ui.interact(rect, ui.scope_id().with(("design", &design.id)), Sense::hover());
    let mut read = format!("{title}, {size}, {sewn}");
    if kept.is_some() {
        read = format!("{read}, {}", said.design_downloaded);
    }
    whole.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Label, true, &read));

    let corners = CornerRadius::same(18);
    ui.painter().rect_filled(rect, corners, colors.card);
    let edge = Stroke::new(1.0, faded(colors.text, 0.08));
    ui.painter().rect_stroke(rect, corners, edge, StrokeKind::Inside);

    // Its picture, on the cloth it's sewn on.
    let across = rect.width() - 2.0 * INSIDE;
    let picture = Rect::from_min_size(rect.min + vec2(INSIDE, INSIDE), vec2(across, across * 4.0 / 3.0));
    let rounded = CornerRadius::same(12);
    let cloth = match got {
        Some(Got::Ready { cloth: Some(cloth), .. }) => Color32::from_rgb(cloth.r, cloth.g, cloth.b),
        _ => NATURAL,
    };
    ui.painter().rect_filled(picture, rounded, cloth);
    let ink = theme::hex(0x77777B);
    match got {
        Some(Got::Ready {
            picture: Some(texture), ..
        }) => {
            let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            egui::Image::new((texture.id(), picture.size()))
                .uv(all)
                .corner_radius(rounded)
                .paint_at(ui, picture);
        }
        Some(Got::Ready { .. }) => {
            let capybara = Rect::from_center_size(picture.center(), vec2(60.0, 60.0 * 46.0 / 76.0));
            icons::paint(ui.painter(), Icon::Capybara, capybara, faded(Color32::BLACK, 0.18));
        }
        Some(Got::Failed) => {
            let font = theme::regular(12.0);
            widgets::words_at(ui, picture.center(), Align2::CENTER_CENTER, said.unreadable, font, ink);
        }
        Some(Got::Asked) | None => {
            let spinner = Rect::from_center_size(picture.center(), vec2(20.0, 20.0));
            egui::Spinner::new().color(ink).paint_at(ui, spinner);
        }
    }
    if kept.is_some() {
        let badge = (ui.painter()).layout_no_wrap(
            said.design_downloaded.to_string(),
            theme::font(11.0, SEMIBOLD),
            colors.on_accent,
        );
        let at = Rect::from_min_size(picture.min + vec2(8.0, 8.0), vec2(badge.size().x + 18.0, 22.0));
        ui.painter().rect_filled(at, CornerRadius::same(11), colors.accent);
        (ui.painter()).galley(at.center() - badge.size() / 2.0, badge, colors.on_accent);
    }

    // Under it: its name, and what's said of it.
    let from = picture.left_bottom() + vec2(2.0, 10.0);
    let room = across - 4.0;
    let name = widgets::fitted(ui, title, theme::font(13.5, SEMIBOLD), colors.text, room);
    let mut down = name.size().y + 4.0;
    ui.painter().galley(from, name, colors.text);
    let failed = shown.couldnt == Some(design.id.as_str());
    let lines = if failed {
        [(said.couldnt_download, colors.error), ("", colors.error)]
    } else {
        [
            (size.as_str(), colors.text_secondary),
            (sewn.as_str(), colors.text_secondary),
        ]
    };
    for (line, ink) in lines {
        let line = widgets::fitted(ui, line, theme::regular(11.5), ink, room);
        let tall = line.size().y;
        ui.painter().galley(from + vec2(0.0, down), line, ink);
        down += tall + 2.0;
    }

    // Its button, along the card's foot.
    let foot = Rect::from_min_max(
        pos2(picture.left(), rect.bottom() - INSIDE - 28.0),
        pos2(picture.right(), rect.bottom() - INSIDE),
    );
    let within = egui::UiBuilder::new()
        .id_salt(("button", &design.id))
        .max_rect(foot)
        .layout(Layout::left_to_right(Align::Center));
    let mut inside = ui.new_child(within);
    match (kept, got) {
        (Some(file), _) => {
            if widgets::capsule(&mut inside, said.open, false, true).clicked() {
                pressed.open = Some(file.to_path_buf());
            }
        }
        (None, Some(Got::Failed)) => {
            if widgets::capsule(&mut inside, said.try_again, false, true).clicked() {
                pressed.ask.push(design.clone());
            }
        }
        (None, got) => {
            // (It waits for its file to have come.)
            let ready = matches!(got, Some(Got::Ready { .. }));
            if widgets::capsule(&mut inside, said.download, true, ready).clicked() {
                pressed.download = Some(design.clone());
            }
        }
    }
}

/// The designs kept downloaded, in the folder they're kept in.
#[cfg(test)]
fn kept_in(folder: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = (std::fs::read_dir(folder).into_iter().flatten().flatten())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// The catalog as the repository keeps it.
    fn repository() -> Source {
        Source::Folder(Path::new(env!("CARGO_MANIFEST_DIR")).join("../designs"))
    }

    #[test]
    fn the_catalog_and_its_designs_are_read_from_where_theyre_kept() {
        let catalog = repository().catalog().unwrap();
        assert!(catalog.designs.len() >= 6, "{}", catalog.designs.len());
        // Every design in it comes whole, and has a picture.
        for design in &catalog.designs {
            let piece = piece(&repository(), &design.file).unwrap_or_else(|_| panic!("{}", design.file));
            assert!(piece.picture.is_some(), "{}", design.id);
            assert!(io::is_design_svg(&piece.svg));
        }
        // What isn't there couldn't be reached; what isn't a design
        // Broidy kept isn't one to offer.
        assert_eq!(repository().file("nothing.svg"), Err(Failure::Unreachable));
        assert!(matches!(piece(&repository(), "index.json"), Err(Failure::Unreadable)));
        let nowhere = Source::Folder(std::env::temp_dir().join("broidy-no-such-catalog"));
        assert_eq!(nowhere.catalog().err(), Some(Failure::Unreachable));
    }

    #[test]
    fn a_design_downloaded_is_kept_by_its_title_among_the_apps_files() {
        let home = std::env::temp_dir().join(format!("broidy-designs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let mut settings = Settings::kept_in(home.join("settings.json"));
        let catalog = repository().catalog().unwrap();
        let heart = catalog.design("heart-patch").unwrap();
        let svg = repository().file(&heart.file).unwrap();

        assert_eq!(settings.design_kept("heart-patch"), None);
        let file = keep(&mut settings, heart, &svg).unwrap();
        assert_eq!(file, home.join("designs").join("Heart Patch.svg"));
        assert_eq!(std::fs::read(&file).unwrap(), svg);
        // It's the latest of the designs the start screen has, and is
        // remembered so.
        assert_eq!(settings.recent.first(), Some(&file));
        assert_eq!(settings.design_kept("heart-patch"), Some(file.as_path()));
        let again = Settings::kept_in(home.join("settings.json"));
        assert_eq!(again.design_kept("heart-patch"), Some(file.as_path()));

        // Deleted, it's there to download again; and what's of that
        // name already is left as it is.
        std::fs::remove_file(&file).unwrap();
        assert_eq!(settings.design_kept("heart-patch"), None);
        std::fs::write(&file, "someone's own").unwrap();
        let second = keep(&mut settings, heart, &svg).unwrap();
        assert_eq!(kept_in(&home.join("designs")), ["Heart Patch 2.svg", "Heart Patch.svg"]);
        assert_eq!(settings.design_kept("heart-patch"), Some(second.as_path()));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "someone's own");

        // With the settings kept nowhere, there's nowhere to keep it.
        assert_eq!(keep(&mut Settings::default(), heart, &svg), None);
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_designs_file_is_called_by_its_title() {
        assert_eq!(file_name("Heart Patch", "heart-patch"), "Heart Patch");
        assert_eq!(file_name("Patch de coração", "heart-patch"), "Patch de coração");
        assert_eq!(file_name("Sun / Cloud: \"day\"?", "sun"), "Sun Cloud day");
        assert_eq!(file_name(" ../.. ", "sun"), "sun");
        assert_eq!(file_name("", "sun"), "sun");
    }
}
