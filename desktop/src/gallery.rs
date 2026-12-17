//! The gallery: a bar of its own across the top, the computer's folders
//! down the left, and the files of the one chosen that the app opens as
//! pictures, to pick one to open: embroidery, and the pictures that are
//! sewn as a photo or made shapes.

use crate::document::{self, Kind, Thread};
use crate::icons::{self, Icon};
use crate::photo;
use crate::references;
use crate::theme::{self, MEDIUM, SEMIBOLD, TILE, faded};
use crate::unit::Unit;
use crate::update::{self, Release};
use crate::widgets;
use crate::words::words;
use broidy_engine::model::Color;
use broidy_engine::raster::{self, Raster};
use broidy_engine::{io, plan};
use eframe::egui::{
    self, Align, Align2, Color32, ColorImage, CornerRadius, Key, Layout, Rect, ScrollArea, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};
use resvg::tiny_skia;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex};

/// A tile's picture is this wide, and the tile this much taller for the
/// words under it.
const PICTURE: f32 = 152.0;
const WORDS: f32 = 58.0;
/// Between tiles, and round them all.
const GAP: f32 = 18.0;
const EDGE: f32 = 22.0;
/// A picture is drawn this many pixels across: sharp on any screen.
const DRAWN: u32 = 304;
/// How many pictures are kept at once. Past that, the ones looked at
/// longest ago are let go, to be drawn again if they're come back to.
const MOST_KEPT: usize = 400;
/// How long a folder's files are waited for before the window goes on
/// without them: a folder that's on the computer is listed well within
/// it.
const SOON: std::time::Duration = std::time::Duration::from_millis(200);
/// The cloth a picture is shown on where its design doesn't say.
const NATURAL: Color32 = theme::hex(0xFBF9F4);

/// What the gallery was left asking for.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// Nothing yet.
    Stay,
    /// Back to the work area as it was.
    Close,
    /// Open this file in the work area.
    Open(PathBuf),
}

/// What a file's picture says of it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Details {
    /// The size of what's sewn, mm.
    width: f64,
    height: f64,
    stitches: usize,
    cloth: Option<Color>,
    /// Of a picture's file, which has nothing sewn yet: how many pixels
    /// it has, across and down.
    pixels: Option<(u32, u32)>,
}

/// A file's picture, as far as it's got.
enum Picture {
    /// Not looked at yet.
    Unasked,
    /// Being drawn.
    Asked,
    /// Drawn. (The picture itself is let go when it's long unseen.)
    Ready(Details, Option<TextureHandle>),
    /// The file couldn't be read.
    Failed,
}

/// Which of a folder's files the gallery shows: the embroidery alone,
/// which it shows each time it's opened, or the pictures alone, or all
/// the app opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    Embroidery,
    Pictures,
    All,
}

impl Filter {
    /// In the order they're offered.
    pub const ALL: [Filter; 3] = [Filter::Embroidery, Filter::Pictures, Filter::All];

    /// Whether a file is shown: a picture's, or one of embroidery.
    fn shows(self, is_picture: bool) -> bool {
        match self {
            Filter::All => true,
            Filter::Embroidery => !is_picture,
            Filter::Pictures => is_picture,
        }
    }
}

/// A file found in the folder that the app opens.
struct Found {
    file: PathBuf,
    name: String,
    /// Its extension, as a badge.
    kind: String,
    /// A picture's file, to sew as a photo or as shapes: not embroidery.
    is_picture: bool,
    picture: Picture,
    /// When its tile was last on screen, in frames.
    seen: u64,
}

/// A place to start from, down the left.
struct Place {
    name: String,
    icon: Icon,
    folder: PathBuf,
}

/// A picture come back from being drawn, with what's said of it.
pub(crate) struct Made<D> {
    pub(crate) file: PathBuf,
    /// The folder's turn it was asked in: one from a folder since left
    /// is dropped.
    pub(crate) turn: u64,
    pub(crate) picture: Option<(ColorImage, D)>,
}

/// The drawing of pictures, off to the side so the window never waits:
/// each file's by `picture`, which also gives what's said of it.
pub(crate) struct Pictures<D> {
    pub(crate) ask: Sender<(u64, PathBuf)>,
    pub(crate) made: Receiver<Made<D>>,
    pub(crate) turn: Arc<AtomicU64>,
}

impl<D: Send + 'static> Pictures<D> {
    pub(crate) fn new(ctx: &egui::Context, picture: fn(&Path) -> Option<(ColorImage, D)>) -> Pictures<D> {
        let (ask, asked) = channel::<(u64, PathBuf)>();
        let (make, made) = channel();
        let asked = Arc::new(Mutex::new(asked));
        let turn = Arc::new(AtomicU64::new(0));
        for _ in 0..2 {
            let (asked, make, turn, ctx) = (asked.clone(), make.clone(), turn.clone(), ctx.clone());
            std::thread::spawn(move || {
                loop {
                    let next = asked.lock().ok().and_then(|asked| asked.recv().ok());
                    let Some((asked_in, file)) = next else {
                        return;
                    };
                    if asked_in != turn.load(Ordering::Relaxed) {
                        continue;
                    }
                    // A file that trips the reader up is one that couldn't be read.
                    let picture = std::panic::catch_unwind(|| picture(&file)).ok().flatten();
                    let made = Made {
                        file,
                        turn: asked_in,
                        picture,
                    };
                    if make.send(made).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
        }
        Pictures { ask, made, turn }
    }
}

/// A file's stitches as a picture, with what there is to say of them;
/// or, of a picture's file, the picture itself made small.
fn picture(file: &Path) -> Option<(ColorImage, Details)> {
    if photo::is_picture(file) {
        let raster = Raster::decode(&std::fs::read(file).ok()?).ok()?;
        let details = Details {
            width: 0.0,
            height: 0.0,
            stitches: 0,
            cloth: None,
            pixels: Some((raster.width(), raster.height())),
        };
        return Some((references::scaled(&raster, DRAWN as usize), details));
    }
    let (design, _, _) = document::read(file).ok()?;
    let sewn = plan::plan(&design);
    let bounds = sewn.bounds();
    let details = Details {
        width: bounds.width().max(0.0),
        height: bounds.height().max(0.0),
        stitches: sewn.stitch_count(),
        cloth: design.view.cloth,
        pixels: None,
    };
    let threads = document::threads(&sewn);
    let middle = bounds.center();
    // (What's sewn fills most of the picture.)
    let across = bounds.width().max(bounds.height()) as f32;
    let image = drawn(
        &threads,
        (middle.x as f32, middle.y as f32),
        DRAWN as f32 * 0.84 / across.max(1.0),
        (DRAWN, DRAWN),
    )?;
    Some((image, details))
}

/// Thread drawn as a picture so many pixels wide and tall: the place
/// `middle`, in mm, is in its middle, and a millimetre is `scale` pixels.
/// Clear wherever there's no thread.
pub(crate) fn drawn(
    threads: &[Thread],
    middle: (f32, f32),
    scale: f32,
    (wide, tall): (u32, u32),
) -> Option<ColorImage> {
    let mut pixmap = tiny_skia::Pixmap::new(wide, tall)?;
    draw(&mut pixmap, threads, middle, scale);
    Some(ColorImage::from_rgba_premultiplied(
        [wide as usize, tall as usize],
        pixmap.data(),
    ))
}

/// Draws thread over what a picture has: the place `middle`, in mm, is
/// in its middle, and a millimetre is `scale` pixels. Each thread is as
/// wide as it lies on the cloth ([`plan::THREAD_WIDTH`]), and never
/// thinner than a picture this small shows.
pub(crate) fn draw(pixmap: &mut tiny_skia::Pixmap, threads: &[Thread], middle: (f32, f32), scale: f32) {
    let half = (pixmap.width() as f32 / 2.0, pixmap.height() as f32 / 2.0);
    let stroke = tiny_skia::Stroke {
        width: (plan::THREAD_WIDTH as f32 * scale).max(1.25),
        line_cap: tiny_skia::LineCap::Round,
        line_join: tiny_skia::LineJoin::Round,
        ..tiny_skia::Stroke::default()
    };
    for thread in threads {
        let mut line = tiny_skia::PathBuilder::new();
        for (i, p) in thread.points.iter().enumerate() {
            let (x, y) = (half.0 + (p[0] - middle.0) * scale, half.1 + (p[1] - middle.1) * scale);
            if i == 0 {
                line.move_to(x, y);
            } else {
                line.line_to(x, y);
            }
        }
        let Some(line) = line.finish() else {
            continue;
        };
        let mut paint = tiny_skia::Paint::default();
        paint.set_color_rgba8(thread.color.r, thread.color.g, thread.color.b, 255);
        paint.anti_alias = true;
        pixmap.stroke_path(&line, &paint, &stroke, tiny_skia::Transform::identity(), None);
    }
}

fn file_name(of: &Path) -> String {
    of.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The folder's own name, or all of it where it has none (`/`, `C:\`).
fn folder_name(of: &Path) -> String {
    match of.file_name() {
        Some(name) => name.to_string_lossy().into_owned(),
        None => of.to_string_lossy().into_owned(),
    }
}

fn by_name(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b))
}

/// The kinds of file the gallery shows, as their names end: a design's,
/// the machines', and the pictures'. (A JPEG's once, though it ends
/// either way.)
pub fn kinds() -> (Vec<String>, Vec<String>) {
    let capitals = |ending: &&str| ending.to_uppercase();
    let embroidery = [document::DESIGN_EXTENSION].iter().map(capitals);
    let machines = io::machine_file_extensions();
    let pictures = raster::FILE_EXTENSIONS.iter().filter(|ending| **ending != "jpeg");
    (
        embroidery.chain(machines.iter().map(capitals)).collect(),
        pictures.map(capitals).collect(),
    )
}

/// The files of a folder that the app opens, by name: machine files,
/// SVGs (the designs Broidy saved, and drawings from other programs,
/// which open as new designs), and pictures, which are sewn as a photo
/// or made shapes.
/// None, for a folder that can't be read.
fn embroidery_in(folder: &Path) -> Option<Vec<Found>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).ok()?.flatten() {
        let file = entry.path();
        let name = file_name(&file);
        let is_ours = !name.starts_with('.') && (Kind::by_name(&file).is_some() || photo::is_picture(&file));
        if is_ours && file.is_file() {
            let kind = file
                .extension()
                .map(|e| e.to_string_lossy().to_uppercase())
                .unwrap_or_default();
            found.push(Found {
                is_picture: photo::is_picture(&file),
                file,
                name,
                kind,
                picture: Picture::Unasked,
                seen: 0,
            });
        }
    }
    found.sort_by(|a, b| by_name(&a.name, &b.name));
    Some(found)
}

/// The folders in a folder, by name, but for the hidden ones.
fn folders_in(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut inside: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| !file_name(path).starts_with('.') && path.is_dir())
        .collect();
    inside.sort_by(|a, b| by_name(&file_name(a), &file_name(b)));
    inside
}

/// Where to start looking from: the person's own folders, then what's
/// plugged in, then the whole computer.
fn places() -> Vec<Place> {
    let said = words();
    let mut places = Vec::new();
    let home = ["HOME", "USERPROFILE"]
        .iter()
        .find_map(|name| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_dir()));
    if let Some(home) = &home {
        places.push(Place {
            name: said.home.to_string(),
            icon: Icon::Home,
            folder: home.clone(),
        });
        for (name, folder) in [
            (said.desktop, "Desktop"),
            (said.documents, "Documents"),
            (said.downloads, "Downloads"),
        ] {
            let folder = home.join(folder);
            if folder.is_dir() {
                places.push(Place {
                    name: name.to_string(),
                    icon: Icon::Folder,
                    folder,
                });
            }
        }
    }
    let user = std::env::var("USER").unwrap_or_default();
    let mut plugged_in: Vec<PathBuf> = Vec::new();
    if cfg!(target_os = "windows") {
        plugged_in.extend(
            ('A'..='Z')
                .map(|letter| PathBuf::from(format!("{letter}:\\")))
                .filter(|d| d.is_dir()),
        );
    } else if cfg!(target_os = "macos") {
        // (But for the startup disk, which is the whole computer below.)
        let is_startup = |volume: &PathBuf| volume.canonicalize().is_ok_and(|real| real == Path::new("/"));
        plugged_in.extend(
            folders_in(Path::new("/Volumes"))
                .into_iter()
                .filter(|volume| !is_startup(volume)),
        );
    } else {
        for under in [
            format!("/media/{user}"),
            format!("/run/media/{user}"),
            "/mnt".to_string(),
        ] {
            plugged_in.extend(folders_in(Path::new(&under)));
        }
    }
    places.extend(plugged_in.into_iter().map(|folder| Place {
        name: folder_name(&folder),
        icon: Icon::Drive,
        folder,
    }));
    if cfg!(not(target_os = "windows")) {
        places.push(Place {
            name: said.computer.to_string(),
            icon: Icon::Drive,
            folder: PathBuf::from("/"),
        });
    }
    places
}

/// The gallery, while it's showing.
pub struct Gallery {
    /// The folder whose files are shown.
    folder: PathBuf,
    files: Vec<Found>,
    /// Which of the folder's files those are, and the rest of them,
    /// which aren't shown.
    filter: Filter,
    hidden: Vec<Found>,
    /// The folder couldn't be read.
    unread: bool,
    /// The folder's files, while they're still being told apart: see
    /// [`Gallery::go`].
    listing: Option<Receiver<Option<Vec<Found>>>>,
    /// The file picked out, to open.
    chosen: Option<usize>,
    /// The chosen file is to be scrolled into view.
    reveal: bool,
    /// And so is the folder shown, down the left.
    reveal_folder: bool,
    /// The unit each file's size is told in.
    unit: Unit,
    places: Vec<Place>,
    /// The folders shown open down the left, and what's in each.
    open: HashSet<PathBuf>,
    inside: HashMap<PathBuf, Vec<PathBuf>>,
    pictures: Pictures<Details>,
    /// How many tiles go across, as last laid out.
    across: usize,
    frame: u64,
}

impl Gallery {
    /// The gallery, showing a folder: the one asked for, or the person's
    /// own where there's none or it's gone.
    pub fn new(ctx: &egui::Context, folder: Option<&Path>) -> Gallery {
        let places = places();
        let start = folder
            .filter(|folder| folder.is_dir())
            .map(Path::to_path_buf)
            .or_else(|| places.first().map(|place| place.folder.clone()))
            .unwrap_or_else(|| PathBuf::from("/"));
        let mut gallery = Gallery {
            folder: PathBuf::new(),
            files: Vec::new(),
            filter: Filter::default(),
            hidden: Vec::new(),
            unread: false,
            listing: None,
            chosen: None,
            reveal: false,
            reveal_folder: false,
            unit: Unit::default(),
            places,
            open: HashSet::new(),
            inside: HashMap::new(),
            pictures: Pictures::new(ctx, picture),
            across: 1,
            frame: 0,
        };
        gallery.go(start);
        gallery
    }

    /// The folder being shown.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// How many of its files are shown.
    pub fn count(&self) -> usize {
        self.files.len()
    }

    /// Which of the folder's files are shown.
    pub fn filter(&self) -> Filter {
        self.filter
    }

    /// Shows the folder's embroidery alone, or its pictures alone, or
    /// all of its files. The one picked out stays so, if it's still shown.
    pub fn show_only(&mut self, filter: Filter) {
        let chosen = self.chosen().map(Path::to_path_buf);
        self.filter = filter;
        let mut all = std::mem::take(&mut self.files);
        all.append(&mut self.hidden);
        all.sort_by(|a, b| by_name(&a.name, &b.name));
        (self.files, self.hidden) = all.into_iter().partition(|found| filter.shows(found.is_picture));
        self.chosen = chosen.and_then(|file| self.files.iter().position(|found| found.file == file));
        self.reveal = self.chosen.is_some();
    }

    /// Shows another folder.
    pub fn go(&mut self, folder: PathBuf) {
        // Pictures still being drawn for the folder left are dropped.
        self.pictures.turn.fetch_add(1, Ordering::Relaxed);
        // Its files are told apart off the window's thread: which of
        // them are designs is read in each, and one that's slow to come
        // (kept somewhere else, fetched when it's read) would hold the
        // window up. A folder that's on the computer is listed at once.
        let (give, listed) = channel();
        let of = folder.clone();
        std::thread::spawn(move || {
            let _ = give.send(embroidery_in(&of));
        });
        match listed.recv_timeout(SOON) {
            Ok(found) => {
                self.listing = None;
                self.lists(found);
            }
            Err(_) => {
                self.listing = Some(listed);
                self.lists(Some(Vec::new()));
            }
        }
        // Shown down the left, under the nearest place it's in: every
        // folder on the way to it is opened, and so is it, for the
        // folders in it to be gone on to.
        let under = (self.places.iter())
            .filter(|place| folder.starts_with(&place.folder))
            .max_by_key(|place| place.folder.components().count())
            .map(|place| place.folder.clone());
        if let Some(under) = under {
            for above in folder.ancestors() {
                if above.starts_with(&under) {
                    self.open.insert(above.to_path_buf());
                }
            }
        }
        self.folder = folder;
        self.reveal_folder = true;
    }

    /// The folder shown has these files: none, where it couldn't be read.
    fn lists(&mut self, found: Option<Vec<Found>>) {
        self.unread = found.is_none();
        self.files = found.unwrap_or_default();
        self.hidden = Vec::new();
        self.chosen = None;
        self.show_only(self.filter);
    }

    /// Whether the folder's files are still being told apart.
    pub fn is_listing(&self) -> bool {
        self.listing.is_some()
    }

    /// Picks out a file, by its place in the list.
    pub fn choose(&mut self, index: usize) {
        if index < self.files.len() {
            self.chosen = Some(index);
            self.reveal = true;
        }
    }

    /// The file picked out.
    pub fn chosen(&self) -> Option<&Path> {
        self.chosen.map(|i| self.files[i].file.as_path())
    }

    /// Takes in the folder's files, once they're told apart, and the
    /// pictures drawn since the last frame.
    fn collect(&mut self, ctx: &egui::Context) {
        match self.listing.as_ref().map(Receiver::try_recv) {
            Some(Ok(found)) => {
                self.listing = None;
                self.lists(found);
            }
            // (Nothing says they've come: looked for again shortly.)
            Some(Err(TryRecvError::Empty)) => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
            Some(Err(TryRecvError::Disconnected)) => {
                self.listing = None;
                self.lists(None);
            }
            None => {}
        }
        let turn = self.pictures.turn.load(Ordering::Relaxed);
        while let Ok(made) = self.pictures.made.try_recv() {
            if made.turn != turn {
                continue;
            }
            // (One that's not shown now may be shown again.)
            let mut all = self.files.iter_mut().chain(&mut self.hidden);
            let Some(found) = all.find(|found| found.file == made.file) else {
                continue;
            };
            found.picture = match made.picture {
                Some((image, details)) => {
                    let name = format!("gallery-{}", made.file.display());
                    Picture::Ready(details, Some(ctx.load_texture(name, image, TextureOptions::LINEAR)))
                }
                None => Picture::Failed,
            };
        }
        // Long unseen pictures are let go.
        let kept = |found: &Found| matches!(found.picture, Picture::Ready(_, Some(_)));
        let count = self.files.iter().filter(|found| kept(found)).count();
        if count > MOST_KEPT {
            let mut seen: Vec<u64> = self
                .files
                .iter()
                .filter(|found| kept(found))
                .map(|found| found.seen)
                .collect();
            seen.sort_unstable();
            let oldest_kept = seen[count - MOST_KEPT];
            for found in &mut self.files {
                if let Picture::Ready(_, picture) = &mut found.picture
                    && found.seen < oldest_kept
                {
                    *picture = None;
                }
            }
        }
    }

    /// Shows the gallery in the room there is.
    /// Each file's size is to be told in this unit.
    pub fn shows_in(&mut self, unit: Unit) {
        self.unit = unit;
    }

    /// Under a bar of its own, across the window: the way back to where
    /// the gallery was opened from, the folder shown and the way up from
    /// it, and at its right end the way to a newer version of the app,
    /// where there's one.
    pub fn show(&mut self, ui: &mut Ui, newer: Option<&Release>) -> Outcome {
        let colors = theme::palette(ui.ctx());
        self.frame += 1;
        self.collect(ui.ctx());
        let mut outcome = Outcome::Stay;
        let line = Stroke::new(1.0, colors.divider);

        egui::Panel::top("gallery-bar")
            .exact_size(52.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(colors.bar)
                    .inner_margin(egui::Margin::symmetric(10, 0)),
            )
            .show(ui, |ui| {
                let room = ui.max_rect().expand2(vec2(10.0, 0.0));
                ui.painter().hline(room.x_range(), room.bottom() - 0.5, line);
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let said = words();
                    if widgets::bar_button(ui, Icon::Back, said.back, said.back, false).clicked() {
                        outcome = Outcome::Close;
                    }
                    ui.add_space(4.0);
                    widgets::rule(ui, 28.0);
                    ui.add_space(4.0);
                    if widgets::icon_button(ui, Icon::Up, said.up, 28.0).clicked()
                        && let Some(above) = self.folder.parent()
                    {
                        self.go(above.to_path_buf());
                    }
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(folder_name(&self.folder))
                            .font(theme::font(16.0, theme::BOLD))
                            .color(colors.text),
                    );
                    ui.add_space(4.0);
                    if !self.unread {
                        // (How many aren't known while they're still
                        // being told apart.)
                        if self.listing.is_none() {
                            widgets::quiet(ui, said.files_found(self.files.len()), 12.0);
                        }
                    }
                    // At its right end, the way to a newer version;
                    // which of the folder's files are shown, all of
                    // them, the embroidery or the pictures; and which
                    // kinds of file those are, in what room there is,
                    // cut short where it's not all.
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(2.0);
                        if let Some(release) = newer {
                            update::button(ui, release);
                            ui.add_space(8.0);
                        }
                        let names = Filter::ALL.map(|filter| said.gallery_filter(filter));
                        let widest = (names.iter())
                            .map(|name| {
                                let font = theme::font(12.0, SEMIBOLD);
                                let laid = ui.painter().layout_no_wrap(name.to_string(), font, colors.text);
                                laid.size().x
                            })
                            .fold(0.0, f32::max);
                        let wide = (widest + 24.0) * names.len() as f32 + 4.0;
                        let mut shown = Filter::ALL
                            .iter()
                            .position(|filter| *filter == self.filter)
                            .unwrap_or(0);
                        if widgets::segmented(ui, said.gallery_show, &names, &mut shown, wide) {
                            self.show_only(Filter::ALL[shown]);
                        }
                        ui.add_space(10.0);
                        let (mut embroidery, mut pictures) = kinds();
                        match self.filter {
                            Filter::All => {}
                            Filter::Embroidery => pictures.clear(),
                            Filter::Pictures => embroidery.clear(),
                        }
                        let opens = egui::RichText::new(said.gallery_opens(&embroidery, &pictures))
                            .font(theme::regular(12.0))
                            .color(colors.text_secondary);
                        ui.add(egui::Label::new(opens).truncate().selectable(false));
                    });
                });
            });

        egui::Panel::left("gallery-places")
            .default_size(236.0)
            .size_range(180.0..=480.0)
            .resizable(true)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(colors.bar))
            .show(ui, |ui| {
                let room = ui.max_rect();
                ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| self.down_the_left(ui));
                ui.painter().vline(room.right() - 0.5, room.y_range(), line);
            });

        egui::Panel::bottom("gallery-foot")
            .exact_size(52.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(colors.bar)
                    .inner_margin(egui::Margin::symmetric(16, 0)),
            )
            .show(ui, |ui| {
                let room = ui.max_rect().expand2(vec2(16.0, 0.0));
                ui.painter().hline(room.x_range(), room.top() + 0.5, line);
                ui.horizontal_centered(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::capsule(ui, words().open, true, self.chosen.is_some()).clicked()
                            && let Some(file) = self.chosen()
                        {
                            outcome = Outcome::Open(file.to_path_buf());
                        }
                        ui.add_space(8.0);
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| self.said_of_the_chosen(ui));
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(colors.window))
            .show(ui, |ui| {
                if self.files.is_empty() {
                    self.nothing_here(ui);
                } else if let Some(file) = self.tiles(ui) {
                    outcome = Outcome::Open(file);
                }
            });

        // The keyboard: Escape leaves, Enter opens, the arrows pick.
        let key = |key: Key| ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
        if key(Key::Escape) {
            outcome = Outcome::Close;
        }
        if key(Key::Enter)
            && let Some(file) = self.chosen()
        {
            outcome = Outcome::Open(file.to_path_buf());
        }
        let across = self.across as isize;
        for (arrow, by) in [
            (Key::ArrowRight, 1),
            (Key::ArrowLeft, -1),
            (Key::ArrowDown, across),
            (Key::ArrowUp, -across),
        ] {
            if key(arrow) && !self.files.is_empty() {
                let to = match self.chosen {
                    Some(at) => at as isize + by,
                    None => 0,
                };
                if (0..self.files.len() as isize).contains(&to) {
                    self.choose(to as usize);
                }
            }
        }
        outcome
    }

    /// The places, and under each the folders opened in it.
    fn down_the_left(&mut self, ui: &mut Ui) {
        let colors = theme::palette(ui.ctx());
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.add_space(12.0);
        let (heading, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        widgets::words_at(
            ui,
            heading.left_center() + vec2(16.0, 0.0),
            Align2::LEFT_CENTER,
            words().places,
            theme::font(11.0, MEDIUM),
            colors.text_secondary,
        );
        let mut go = None;
        for i in 0..self.places.len() {
            let (name, icon, folder) = (
                self.places[i].name.clone(),
                self.places[i].icon,
                self.places[i].folder.clone(),
            );
            self.row(ui, &folder, &name, icon, 0, &mut go);
        }
        ui.add_space(12.0);
        self.reveal_folder = false;
        if let Some(folder) = go {
            self.go(folder);
            // (Clicked where it is: there's nowhere to scroll to.)
            self.reveal_folder = false;
        }
    }

    /// A folder's row, and the rows of what's in it while it's open.
    fn row(&mut self, ui: &mut Ui, folder: &Path, name: &str, icon: Icon, depth: usize, go: &mut Option<PathBuf>) {
        let colors = theme::palette(ui.ctx());
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
        let is_shown = folder == self.folder;
        let is_open = self.open.contains(folder);
        // Nothing to open in a folder known to have no folders in it.
        let has_more = self.inside.get(folder).is_none_or(|inside| !inside.is_empty());
        let arrow = Rect::from_center_size(
            pos2(rect.left() + 16.0 + depth as f32 * 14.0, rect.center().y),
            Vec2::splat(18.0),
        );
        let arrow_response = ui.interact(arrow, response.id.with("arrow"), Sense::click());
        if is_shown && self.reveal_folder {
            ui.scroll_to_rect(rect, Some(Align::Center));
        }
        if ui.is_rect_visible(rect) {
            let inner = rect.shrink2(vec2(8.0, 0.0));
            let fill = if is_shown {
                colors.accent_wash_soft()
            } else if response.hovered() || arrow_response.hovered() {
                colors.quiet_fill()
            } else {
                Color32::TRANSPARENT
            };
            ui.painter().rect_filled(inner, CornerRadius::same(6), fill);
            if has_more {
                let picture = Rect::from_center_size(arrow.center(), Vec2::splat(12.0));
                let which = if is_open { Icon::Opened } else { Icon::Shut };
                icons::paint(ui.painter(), which, picture, colors.text_secondary);
            }
            let ink = if is_shown { colors.accent } else { colors.icon() };
            let picture = Rect::from_center_size(pos2(arrow.right() + 10.0, rect.center().y), Vec2::splat(15.0));
            icons::paint(ui.painter(), icon, picture, ink);
            let from = picture.right() + 7.0;
            let weight = if is_shown {
                theme::font(13.0, MEDIUM)
            } else {
                theme::regular(13.0)
            };
            let said = widgets::fitted(ui, name, weight, colors.text, (inner.right() - 6.0 - from).max(0.0));
            ui.painter()
                .galley(pos2(from, rect.center().y - said.size().y / 2.0), said, colors.text);
        }
        let (name_said, enabled) = (name.to_string(), true);
        response.widget_info(move || egui::WidgetInfo::selected(egui::Role::Button, enabled, is_shown, &name_said));
        if arrow_response.clicked() && has_more {
            if is_open {
                self.open.remove(folder);
                // Looked into afresh the next time it's opened.
                self.inside.remove(folder);
            } else {
                self.open.insert(folder.to_path_buf());
            }
        } else if response.clicked() {
            *go = Some(folder.to_path_buf());
        }
        if self.open.contains(folder) {
            let inside = self
                .inside
                .entry(folder.to_path_buf())
                .or_insert_with(|| folders_in(folder))
                .clone();
            for folder in inside {
                let name = folder_name(&folder);
                self.row(ui, &folder, &name, Icon::Folder, depth + 1, go);
            }
        }
    }

    /// Down in the foot: what the chosen file is, or what to do.
    fn said_of_the_chosen(&self, ui: &mut Ui) {
        let colors = theme::palette(ui.ctx());
        let Some(found) = self.chosen.map(|i| &self.files[i]) else {
            if !self.files.is_empty() {
                widgets::quiet(ui, words().choose_a_file, 12.0);
            }
            return;
        };
        ui.label(
            egui::RichText::new(&found.name)
                .font(theme::font(13.0, MEDIUM))
                .color(colors.text),
        );
        if let Some(said) = said_of(&found.picture, self.unit) {
            widgets::quiet(ui, said.join(" · "), 12.0);
        }
    }

    /// A folder with no embroidery in it says so.
    fn nothing_here(&self, ui: &mut Ui) {
        let colors = theme::palette(ui.ctx());
        let room = ui.available_rect_before_wrap();
        // A little above the middle, where the eye rests.
        let middle = room.center() - vec2(0.0, room.height() * 0.08);
        let capybara = Rect::from_center_size(middle - vec2(0.0, 44.0), vec2(76.0, 46.0));
        icons::paint(ui.painter(), Icon::Capybara, capybara, faded(colors.text, 0.18));
        let (said, hint) = if self.listing.is_some() {
            (words().reading_folder, "")
        } else if self.unread {
            (words().folder_unread, "")
        } else {
            let none = match self.filter {
                Filter::All => words().no_files_here,
                Filter::Embroidery => words().no_embroidery_here,
                Filter::Pictures => words().no_pictures_here,
            };
            (none, words().no_files_hint)
        };
        widgets::words_at(
            ui,
            middle,
            Align2::CENTER_TOP,
            said,
            theme::font(14.0, SEMIBOLD),
            colors.text,
        );
        widgets::words_at(
            ui,
            middle + vec2(0.0, 24.0),
            Align2::CENTER_TOP,
            hint,
            theme::regular(12.0),
            colors.text_secondary,
        );
    }

    /// The files as tiles. Gives the one opened by a double click.
    fn tiles(&mut self, ui: &mut Ui) -> Option<PathBuf> {
        let colors = theme::palette(ui.ctx());
        let mut opened = None;
        let frame = self.frame;
        let reveal = std::mem::take(&mut self.reveal);
        let turn = self.pictures.turn.load(Ordering::Relaxed);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let width = ui.available_width();
            let across = (((width - 2.0 * EDGE + GAP) / (PICTURE + GAP)).floor() as usize).max(1);
            self.across = across;
            let rows = self.files.len().div_ceil(across);
            let tall = PICTURE + WORDS;
            let height = 2.0 * EDGE + rows as f32 * tall + rows.saturating_sub(1) as f32 * GAP;
            let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
            for (i, found) in self.files.iter_mut().enumerate() {
                let (row, column) = (i / across, i % across);
                let tile = Rect::from_min_size(
                    area.min + vec2(EDGE + column as f32 * (PICTURE + GAP), EDGE + row as f32 * (tall + GAP)),
                    vec2(PICTURE, tall),
                );
                let is_chosen = self.chosen == Some(i);
                if is_chosen && reveal {
                    ui.scroll_to_rect(tile.expand(EDGE), None);
                }
                if !ui.is_rect_visible(tile) {
                    continue;
                }
                found.seen = frame;
                // Its picture is asked for when it first comes into view.
                let needs_drawing = matches!(found.picture, Picture::Unasked | Picture::Ready(_, None));
                if needs_drawing
                    && self.pictures.ask.send((turn, found.file.clone())).is_ok()
                    && let Picture::Unasked = found.picture
                {
                    found.picture = Picture::Asked;
                }
                let response = ui.interact(tile, ui.scope_id().with(("tile", i)), Sense::click());
                let (name, enabled) = (found.name.clone(), true);
                response.widget_info(move || egui::WidgetInfo::selected(egui::Role::Button, enabled, is_chosen, &name));
                if response.clicked() {
                    self.chosen = Some(i);
                }
                if response.double_clicked() {
                    opened = Some(found.file.clone());
                }

                let picture = Rect::from_min_size(tile.min, Vec2::splat(PICTURE));
                let corners = CornerRadius::same(TILE as u8);
                let cloth = match &found.picture {
                    Picture::Ready(details, _) => details.cloth.map_or(NATURAL, |c| Color32::from_rgb(c.r, c.g, c.b)),
                    _ => colors.card,
                };
                ui.painter().rect_filled(picture, corners, cloth);
                match &found.picture {
                    Picture::Ready(_, Some(texture)) => {
                        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                        // (All of it, whatever its proportions: what's
                        // sewn is drawn square, a picture's file as it is,
                        // a little in from the tile's edge.)
                        let size = texture.size_vec2();
                        let room = if size.x == size.y { picture } else { picture.shrink(8.0) };
                        let fit = (room.width() / size.x.max(1.0)).min(room.height() / size.y.max(1.0));
                        let at = Rect::from_center_size(room.center(), size * fit);
                        ui.painter().image(texture.id(), at, whole, Color32::WHITE);
                    }
                    Picture::Failed => {
                        widgets::words_at(
                            ui,
                            picture.center(),
                            Align2::CENTER_CENTER,
                            words().unreadable,
                            theme::regular(11.0),
                            colors.text_secondary,
                        );
                    }
                    // Still to come: the capybara, faint.
                    _ => {
                        let capybara = Rect::from_center_size(picture.center(), vec2(56.0, 34.0));
                        icons::paint(ui.painter(), Icon::Capybara, capybara, faded(colors.text, 0.10));
                    }
                }
                let edge = if is_chosen {
                    Stroke::new(2.0, colors.accent)
                } else if response.hovered() {
                    Stroke::new(1.0, faded(colors.text, 0.30))
                } else {
                    Stroke::new(1.0, faded(colors.text, 0.10))
                };
                let kind = if is_chosen {
                    StrokeKind::Outside
                } else {
                    StrokeKind::Inside
                };
                ui.painter().rect_stroke(picture, corners, edge, kind);

                // The kind of file, in the picture's corner.
                let badge = ui
                    .painter()
                    .layout_no_wrap(found.kind.clone(), theme::code(10.0), colors.text);
                let chip = Rect::from_min_size(
                    picture.left_bottom() + vec2(8.0, -8.0 - 18.0),
                    vec2(badge.size().x + 10.0, 18.0),
                );
                ui.painter()
                    .rect_filled(chip, CornerRadius::same(5), faded(colors.bar, 0.92));
                ui.painter()
                    .galley(chip.center() - badge.size() / 2.0, badge, colors.text);

                let ink = if is_chosen { colors.accent } else { colors.text };
                let name = widgets::fitted(ui, &found.name, theme::font(12.0, MEDIUM), ink, PICTURE - 4.0);
                ui.painter().galley(picture.left_bottom() + vec2(2.0, 7.0), name, ink);
                // Under its name, its size, and under that its stitches.
                for (line, said) in said_of(&found.picture, self.unit).into_iter().flatten().enumerate() {
                    let said = widgets::fitted(ui, &said, theme::regular(11.0), colors.text_secondary, PICTURE - 4.0);
                    let down = 25.0 + line as f32 * 15.0;
                    ui.painter()
                        .galley(picture.left_bottom() + vec2(2.0, down), said, colors.text_secondary);
                }
            }
        });
        opened
    }
}

/// What a file's picture has to say: its size, and how many stitches;
/// or, of a picture's file, its pixels and what opening it does.
fn said_of(picture: &Picture, unit: Unit) -> Option<Vec<String>> {
    match picture {
        Picture::Ready(
            Details {
                pixels: Some((across, down)),
                ..
            },
            _,
        ) => Some(vec![format!("{across} × {down} px"), words().opens_to_sew.to_string()]),
        Picture::Ready(details, _) => Some(vec![
            words().size(details.width, details.height, unit),
            words().stitches(details.stitches),
        ]),
        Picture::Failed => Some(vec![words().unreadable.to_string()]),
        Picture::Unasked | Picture::Asked => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use broidy_engine::formats::{self, Format};
    use broidy_engine::geom::{Path as Outline, pt};
    use broidy_engine::model::{Design, Lock, Object, RunStitch, Stitch};

    fn design() -> Design {
        let mut design = Design::new("line");
        design.add(Object::new(
            Outline::line(pt(-20.0, -5.0), pt(20.0, 5.0)),
            Stitch::Run(RunStitch::default()),
            Color::rgb(200, 16, 46),
        ));
        design
    }

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("broidy-gallery-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// A drawing as another program saves it (Illustrator's way: its
    /// XML line, its own comment, a DOCTYPE, sizes in px): a pink
    /// square and a line round it.
    const DRAWING: &str = r##"<?xml version="1.0" encoding="utf-8"?>
<!-- Generator: Adobe Illustrator 16.0.0, SVG Export Plug-In . SVG Version: 6.00 Build 0)  -->
<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">
<svg version="1.1" id="art" xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" x="0px" y="0px"
	 width="120px" height="120px" viewBox="0 0 120 120" enable-background="new 0 0 120 120" xml:space="preserve">
<g>
	<rect x="20" y="20" fill="#FA8AAF" width="80" height="80"/>
	<path fill="none" stroke="#C94671" stroke-width="2" d="M10,10h100v100H10z"/>
</g>
</svg>
"##;

    #[test]
    fn a_picture_draws_the_thread_as_wide_as_it_lies_on_the_cloth() {
        // A thread across a picture of ten pixels to the millimetre: as
        // many pixels wide as the engine says a thread is, as the work
        // area and the picture an agent is shown draw it.
        let thread = Thread {
            color: Color::BLACK,
            points: vec![[-20.0, 0.0], [20.0, 0.0]],
            bounds: broidy_engine::geom::Rect::new(pt(-20.0, 0.0), pt(20.0, 0.0)),
            object: None,
            first: 0,
        };
        let image = drawn(&[thread], (0.0, 0.0), 10.0, (100, 100)).expect("a picture");
        let hidden: f64 = (0..100)
            .map(|y| f64::from(image.pixels[y * 100 + 50].a()) / 255.0)
            .sum();
        let wide = plan::THREAD_WIDTH * 10.0;
        assert!((hidden - wide).abs() < 0.25, "{hidden} pixels, not {wide}");
    }

    #[test]
    fn the_files_the_app_opens_are_found_in_a_folder_and_by_name() {
        let folder = folder("found");
        let sewn = plan::plan(&design());
        std::fs::write(
            folder.join("b.pes"),
            formats::write(&sewn, Format::Pes, design().settings.lock).unwrap(),
        )
        .unwrap();
        std::fs::write(
            folder.join("A.DST"),
            formats::write(&sewn, Format::Dst, design().settings.lock).unwrap(),
        )
        .unwrap();
        std::fs::write(folder.join("c.svg"), io::design_to_svg(&design())).unwrap();
        // A picture, to be sewn as a photo or as shapes.
        std::fs::write(folder.join("Cat.JPG"), "").unwrap();
        // A drawing from another program, which opens as a new design.
        std::fs::write(folder.join("logo.svg"), DRAWING).unwrap();
        // A note, a hidden file, a folder.
        std::fs::write(folder.join("notes.txt"), "hello").unwrap();
        std::fs::write(folder.join(".hidden.pes"), "").unwrap();
        std::fs::create_dir(folder.join("more.pes")).unwrap();

        let found = embroidery_in(&folder).unwrap();
        let names: Vec<&str> = found.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["A.DST", "b.pes", "c.svg", "Cat.JPG", "logo.svg"]);
        assert_eq!((found[0].kind.as_str(), found[3].kind.as_str()), ("DST", "JPG"));
        // The drawing is shown with the embroidery, as the designs are.
        assert_eq!((found[4].kind.as_str(), found[4].is_picture), ("SVG", false));
        assert_eq!(folders_in(&folder), [folder.join("more.pes")]);
        assert!(embroidery_in(&folder.join("missing")).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_files_picture_shows_its_thread_and_says_its_size() {
        let folder = folder("picture");
        let file = folder.join("line.pes");
        let sewn = plan::plan(&design());
        // (Written without ties, which would be read back as stitches.)
        std::fs::write(&file, formats::write(&sewn, Format::Pes, Lock::NONE).unwrap()).unwrap();

        let (image, details) = picture(&file).unwrap();
        assert_eq!(image.size, [DRAWN as usize; 2]);
        assert_eq!(details.stitches, sewn.stitch_count());
        assert!(
            (details.width - 40.0).abs() < 0.5 && (details.height - 10.0).abs() < 0.5,
            "{details:?}"
        );
        // Red thread across the middle, clear cloth in the corners.
        let red = image
            .pixels
            .iter()
            .filter(|p| p.a() > 200 && p.r() > 150 && p.g() < 80)
            .count();
        assert!(red > 200, "{red}");
        assert_eq!(image.pixels[0].a(), 0);

        std::fs::write(folder.join("broken.pes"), "not a pes").unwrap();
        assert!(picture(&folder.join("broken.pes")).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_folders_files_are_shown_all_or_the_embroidery_or_the_pictures_alone() {
        let folder = folder("filter");
        let sewn = plan::plan(&design());
        for name in ["b.pes", "D.dst"] {
            let format = Format::from_extension(name.rsplit('.').next().unwrap()).unwrap();
            std::fs::write(folder.join(name), formats::write(&sewn, format, Lock::NONE).unwrap()).unwrap();
        }
        for name in ["a.png", "c.JPG", "e.gif"] {
            std::fs::write(folder.join(name), "").unwrap();
        }
        let mut gallery = Gallery::new(&egui::Context::default(), Some(&folder));
        let names = |gallery: &Gallery| -> Vec<String> { gallery.files.iter().map(|f| f.name.clone()).collect() };
        // The embroidery alone to begin with; then all of them, by name.
        assert_eq!((gallery.filter(), gallery.count()), (Filter::Embroidery, 2));
        assert_eq!(names(&gallery), ["b.pes", "D.dst"]);
        assert_eq!(Filter::ALL, [Filter::Embroidery, Filter::Pictures, Filter::All]);
        gallery.show_only(Filter::All);
        assert_eq!(gallery.count(), 5);
        assert_eq!(names(&gallery), ["a.png", "b.pes", "c.JPG", "D.dst", "e.gif"]);
        // The pictures alone: the one picked out, a picture, stays so.
        gallery.choose(2);
        gallery.show_only(Filter::Pictures);
        assert_eq!(names(&gallery), ["a.png", "c.JPG", "e.gif"]);
        assert_eq!(gallery.chosen(), Some(folder.join("c.JPG").as_path()));
        // The embroidery alone: it's not among them, and nothing is.
        gallery.show_only(Filter::Embroidery);
        assert_eq!(names(&gallery), ["b.pes", "D.dst"]);
        assert_eq!((gallery.chosen(), gallery.count()), (None, 2));
        // Another folder is shown the same way; and all again, by name.
        let inside = folder.join("inside");
        std::fs::create_dir(&inside).unwrap();
        std::fs::write(inside.join("only.bmp"), "").unwrap();
        gallery.go(inside.clone());
        assert_eq!((gallery.filter(), gallery.count()), (Filter::Embroidery, 0));
        gallery.show_only(Filter::All);
        assert_eq!(names(&gallery), ["only.bmp"]);
        gallery.go(folder.clone());
        assert_eq!(names(&gallery), ["a.png", "b.pes", "c.JPG", "D.dst", "e.gif"]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_pictures_file_is_shown_as_it_is_and_says_its_pixels() {
        let folder = folder("photo");
        let file = folder.join("halves.bmp");
        std::fs::write(&file, crate::photo::testing::halves(60, 30)).unwrap();
        let (image, details) = picture(&file).unwrap();
        // As it is, where it's no larger than a tile shows; and nothing
        // is said of stitches it doesn't have yet.
        assert_eq!(image.size, [60, 30]);
        assert_eq!((details.pixels, details.stitches), (Some((60, 30)), 0));
        assert!(image.pixels[0].r() < 40 && image.pixels[59].r() > 200);
        let said = said_of(&Picture::Ready(details, None), Unit::default()).unwrap();
        assert_eq!(said, ["60 × 30 px", "Opens as photo or shapes"]);
        // A larger one is made small, in its own proportions.
        std::fs::write(&file, crate::photo::testing::halves(1000, 500)).unwrap();
        let (image, details) = picture(&file).unwrap();
        assert_eq!((image.size, details.pixels), ([304, 152], Some((1000, 500))));
        // And what's called a picture and isn't one can't be read.
        std::fs::write(folder.join("not.png"), "not a picture").unwrap();
        assert!(picture(&folder.join("not.png")).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_kinds_of_file_shown_are_the_designs_the_machines_and_the_pictures() {
        let (embroidery, pictures) = kinds();
        assert_eq!(
            embroidery,
            ["SVG", "DST", "EXP", "PES", "PEC", "JEF", "VP3", "PEN", "CSE", "ZHS"]
        );
        assert_eq!(pictures, ["PNG", "JPG", "BMP", "GIF"]);
        assert_eq!(
            words().gallery_opens(&embroidery, &pictures),
            "Opens: SVG, DST, EXP, PES, PEC, JEF, VP3, PEN, CSE, ZHS · Pictures, as a photo or shapes: PNG, JPG, BMP, GIF"
        );
        // (Either alone, where the other's aren't shown.)
        assert_eq!(
            words().gallery_opens(&embroidery, &[]),
            "Opens: SVG, DST, EXP, PES, PEC, JEF, VP3, PEN, CSE, ZHS"
        );
        assert_eq!(
            words().gallery_opens(&[], &pictures),
            "Pictures, as a photo or shapes: PNG, JPG, BMP, GIF"
        );
    }

    #[test]
    fn a_drawing_from_another_program_shows_the_stitches_it_opens_with() {
        let folder = folder("drawing");
        let file = folder.join("art.svg");
        std::fs::write(&file, DRAWING).unwrap();
        let (image, details) = picture(&file).unwrap();
        // What it's sewn as, opened: the square and the line round it,
        // 100 px across, which is 26.5 mm.
        let (design, _, _) = document::read(&file).unwrap();
        assert_eq!(details.stitches, plan::plan(&design).stitch_count());
        assert!(details.stitches > 100, "{details:?}");
        assert!((details.width - 26.5).abs() < 1.0, "{details:?}");
        let pink = image
            .pixels
            .iter()
            .filter(|p| p.a() > 200 && p.r() > 200 && p.g() > 100)
            .count();
        assert!(pink > 1000, "{pink}");
        // Shown in a folder's embroidery, where it opens from.
        let gallery = Gallery::new(&egui::Context::default(), Some(&folder));
        assert_eq!((gallery.filter(), gallery.count()), (Filter::Embroidery, 1));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_drawing_made_with_ink_stitch_shows_the_stitches_its_file_says() {
        // The badge the engine's tests open (written by hand): its
        // picture is of what it's sewn as when it's opened, as its
        // Ink/Stitch settings say.
        let folder = folder("inkstitch");
        let file = folder.join("badge.svg");
        let badge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../engine/tests/inkstitch/badge.svg");
        std::fs::copy(badge, &file).unwrap();
        let (_, details) = picture(&file).unwrap();
        let (design, _, notes) = document::read(&file).unwrap();
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(design.objects.iter().any(|object| object.stitch.kind() == "contour"));
        assert_eq!(details.stitches, plan::plan(&design).stitch_count());
        assert!((details.width - 68.4).abs() < 1.0, "{details:?}");
        let gallery = Gallery::new(&egui::Context::default(), Some(&folder));
        assert_eq!((gallery.filter(), gallery.count()), (Filter::Embroidery, 1));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_design_with_nothing_sewn_has_an_empty_picture() {
        let folder = folder("empty");
        let file = folder.join("empty.svg");
        std::fs::write(&file, io::design_to_svg(&Design::new("empty"))).unwrap();
        let (image, details) = picture(&file).unwrap();
        assert_eq!(details.stitches, 0);
        assert!(image.pixels.iter().all(|p| p.a() == 0));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
