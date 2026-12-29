//! Export: a design written out as files of the kinds chosen, into a
//! folder: for a machine to sew from, as a picture to look at, as the
//! drawing itself, to go on with, or as the worksheet to print and keep
//! by the machine. And all of it at once, as one zip archive; or in
//! several sizes at once, each as large as a hoop takes.

use crate::canvas::NATURAL_CLOTH;
use crate::document::{self, Document, Thread};
use crate::gallery;
use crate::icons::{self, Icon};
use crate::issues::{self, Issue};
use crate::settings::Settings;
use crate::theme::{self, SEMIBOLD, TILE, faded};
use crate::threads;
use crate::unit::Unit;
use crate::widgets;
use crate::words::{Words, words};
use broidy_engine::formats::{self, Format, WriteError};
use broidy_engine::io::sizes::Sized;
use broidy_engine::io::{self, Bundle, Paper, Worksheet};
use broidy_engine::model::{Design, Hoop};
use broidy_engine::weave;
use eframe::egui::{
    self, Align, Align2, CornerRadius, Key, Layout, Modifiers, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui,
    Vec2, WidgetInfo, vec2,
};
use resvg::tiny_skia;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// How wide the window's contents are; how many kinds there are to a
/// row, how far apart, and how tall each is.
const WIDE: f32 = 520.0;
const ACROSS: usize = 4;
const BETWEEN: f32 = 10.0;
const TILE_TALL: f32 = 74.0;

/// A picture has this many pixels a mm, and no more than this many a
/// side; and this much round the stitches, mm: with nothing behind
/// them, and on the fabric the design is previewed on.
const PIXELS_A_MM: f32 = 20.0;
const MOST_PIXELS: f32 = 4096.0;
const ROUND: (f32, f32) = (2.0, 6.0);

/// A kind of file a design is written out as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Dst,
    Exp,
    /// A BERNINA reads the thread colors from an `.inf` beside the
    /// `.exp`.
    ExpInf,
    Pes,
    /// What Brother's machines read before PES: the stitches and the
    /// threads' numbers in the maker's own chart, and no more.
    Pec,
    Jef,
    Vp3,
    /// What a Brother Skitch is sent: no thread colors.
    Pen,
    Png,
    Svg,
    /// The production worksheet, as a page a browser opens.
    Worksheet,
    /// And as a PDF.
    WorksheetPdf,
}

/// What a kind of file is for: a machine to sew from, a picture to look
/// at, the drawing itself, or a page to print and keep by the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum For {
    Machine,
    Image,
    Artwork,
    Worksheet,
}

impl Kind {
    pub const ALL: [Kind; 12] = [
        Kind::Dst,
        Kind::Exp,
        Kind::ExpInf,
        Kind::Pes,
        Kind::Pec,
        Kind::Jef,
        Kind::Vp3,
        Kind::Pen,
        Kind::Png,
        Kind::Svg,
        Kind::Worksheet,
        Kind::WorksheetPdf,
    ];

    /// What it's remembered by.
    pub fn key(self) -> &'static str {
        match self {
            Kind::Dst => "dst",
            Kind::Exp => "exp",
            Kind::ExpInf => "exp+inf",
            Kind::Pes => "pes",
            Kind::Pec => "pec",
            Kind::Jef => "jef",
            Kind::Vp3 => "vp3",
            Kind::Pen => "pen",
            Kind::Png => "png",
            Kind::Svg => "svg",
            Kind::Worksheet => "worksheet-html",
            Kind::WorksheetPdf => "worksheet-pdf",
        }
    }

    /// As it's written on its tile: ".exp + .inf".
    pub fn title(self) -> &'static str {
        match self {
            Kind::Dst => ".dst",
            Kind::Exp => ".exp",
            Kind::ExpInf => ".exp + .inf",
            Kind::Pes => ".pes",
            Kind::Pec => ".pec",
            Kind::Jef => ".jef",
            Kind::Vp3 => ".vp3",
            Kind::Pen => ".pen",
            Kind::Png => ".png",
            Kind::Svg => ".svg",
            Kind::Worksheet => ".html",
            Kind::WorksheetPdf => ".pdf",
        }
    }

    /// Whose it is, or what it is. `on_fabric`: the design is previewed
    /// on a fabric, which its picture has behind it.
    pub fn caption(self, on_fabric: bool) -> &'static str {
        self.caption_in(words(), on_fabric)
    }

    /// That, in the words of one language.
    fn caption_in(self, said: &'static Words, on_fabric: bool) -> &'static str {
        match self {
            Kind::Dst => "Tajima · universal",
            Kind::Exp => "Melco",
            Kind::ExpInf => "Bernina EXP",
            Kind::Pes => "Brother · Baby Lock",
            Kind::Pec => "Brother · older",
            Kind::Jef => "Janome · Elna",
            Kind::Vp3 => "Husqvarna · Pfaff",
            Kind::Pen => "Brother Skitch",
            Kind::Png if on_fabric => said.preview_on_fabric,
            Kind::Png => said.transparent_preview,
            Kind::Svg => said.broidy_design,
            Kind::Worksheet => said.web_page,
            Kind::WorksheetPdf => said.pdf_document,
        }
    }

    /// The files it is: what each one's name ends in, after the
    /// design's.
    pub fn endings(self) -> &'static [&'static str] {
        match self {
            Kind::ExpInf => &[".exp", ".inf"],
            Kind::Dst => &[".dst"],
            Kind::Exp => &[".exp"],
            Kind::Pes => &[".pes"],
            Kind::Pec => &[".pec"],
            Kind::Jef => &[".jef"],
            Kind::Vp3 => &[".vp3"],
            Kind::Pen => &[".pen"],
            Kind::Png => &[".png"],
            Kind::Svg => &[".svg"],
            Kind::Worksheet => &["-worksheet.html"],
            Kind::WorksheetPdf => &["-worksheet.pdf"],
        }
    }

    fn is_for(self) -> For {
        match self {
            Kind::Png => For::Image,
            Kind::Svg => For::Artwork,
            Kind::Worksheet | Kind::WorksheetPdf => For::Worksheet,
            _ => For::Machine,
        }
    }
}

/// What the worksheet is to say beyond the design itself: its threads
/// named from the maker's chart last browsed (by their colors alone,
/// where that was none of the makers'), the time at the speed the app
/// reckons it at, and the paper of the unit sizes are shown in:
/// Letter for inches, A4 for the rest.
pub fn sheet(settings: &Settings) -> Worksheet {
    Worksheet {
        chart: threads::maker(settings.thread_chart()),
        speed: document::SPEED,
        paper: match settings.unit {
            Unit::Inches => Paper::Letter,
            _ => Paper::A4,
        },
        ..Worksheet::default()
    }
}

/// The kinds chosen, in the order they're shown.
pub fn chosen(settings: &Settings) -> Vec<Kind> {
    let keys = settings.exported();
    Kind::ALL
        .into_iter()
        .filter(|kind| keys.iter().any(|key| key == kind.key()))
        .collect()
}

/// A file to write: its name, and what's in it.
pub type File = (String, Vec<u8>);

/// A name for a design's files: its own, without what a file's name
/// can't have.
pub fn name_of(document: &Document) -> String {
    let kept: String = document
        .title()
        .chars()
        .map(|c| {
            if "/\\:?%*|\"<>".contains(c) || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    match kept.trim() {
        "" => words().untitled.to_string(),
        kept => kept.to_string(),
    }
}

/// Whether there's anything of a design to write out: a stitch of it.
pub fn sews(document: &Document) -> bool {
    document.threads.iter().any(|thread| thread.points.len() >= 2)
}

/// Why a design isn't written as a machine's file, said of the file by
/// its name.
pub(crate) fn why_not(file: &str, why: WriteError) -> String {
    match why {
        WriteError::Threads { has, most } => words().too_many_threads(file, has, most),
        WriteError::Parts { has, most } => words().too_many_parts(file, has, most),
    }
}

/// A design written out as each of `kinds`: one file of a name, whatever
/// kinds have it. None, where there's nothing sewn. `sheet`: what its
/// worksheet is to say (see [`sheet`]). With them, of each machine's
/// file that can't hold the design (more threads than it lists), why:
/// it's left out, where it would be written wrong.
pub fn files(document: &Document, kinds: &[Kind], sheet: &Worksheet) -> (Vec<File>, Vec<String>) {
    let mut files: Vec<File> = Vec::new();
    let mut left_out: Vec<String> = Vec::new();
    if !sews(document) {
        return (files, left_out);
    }
    let name = name_of(document);
    // (The worksheet is headed by the name the files have.)
    let named = || {
        let mut plan = document.plan.clone();
        plan.name = name.clone();
        plan
    };
    let hoop = document.design.hoop;
    for ending in kinds.iter().flat_map(|kind| kind.endings()) {
        let file = format!("{name}{ending}");
        if files.iter().any(|(other, _)| *other == file) {
            continue;
        }
        let written = match *ending {
            ".png" => png(document).unwrap_or_default(),
            // (The drawing is the design itself, as Save keeps it.)
            ".svg" => io::design_to_svg(&document.design).into(),
            ".inf" => formats::inf::write(&formats::inf::threads(&document.plan, None)),
            "-worksheet.html" => io::worksheet(&named(), hoop, sheet).into_bytes(),
            "-worksheet.pdf" => io::worksheet_pdf(&named(), hoop, sheet),
            machine => {
                let lock = document.design.settings.lock;
                match Format::from_extension(machine).map(|format| formats::write(&document.plan, format, lock)) {
                    Some(Ok(written)) => written,
                    Some(Err(why)) => {
                        left_out.push(why_not(&file, why));
                        continue;
                    }
                    None => Vec::new(),
                }
            }
        };
        if !written.is_empty() {
            files.push((file, written));
        }
    }
    (files, left_out)
}

/// Everything a design is handed over as, in one zip archive: its
/// machine file in each maker's format, the worksheet as a page and as
/// a PDF, a picture of its stitches, and a note saying what's what (the
/// engine's [`io::bundle`]). With the name the archive is offered
/// under. None, where there's nothing sewn.
pub fn everything(document: &Document, sheet: &Worksheet) -> Option<File> {
    if !sews(document) {
        return None;
    }
    let name = name_of(document);
    let mut plan = document.plan.clone();
    plan.name = name.clone();
    let what = Bundle {
        pages: Some(sheet.clone()),
        ..Bundle::default()
    };
    let files = io::bundle(&plan, document.design.hoop, document.design.settings.lock, &what);
    Some((format!("{name}.zip"), io::zip::zip(&files)))
}

/// A design as one hoop's size of it: the design made as large as the
/// hoop takes, its stitches worked out for that size, and what's likely
/// to go wrong when that's sewn.
pub struct Worked {
    pub sized: Sized,
    pub issues: Vec<Issue>,
}

impl Worked {
    /// A design made for a hoop (the engine's [`io::sizes::sized`]),
    /// and checked. None, of one that sews nothing.
    pub fn of(design: &Design, hoop: Hoop) -> Option<Worked> {
        let sized = io::sizes::sized(design, hoop)?;
        let issues = issues::found(&sized.design, &sized.plan);
        Some(Worked { sized, issues })
    }
}

/// A design in several sizes, as one zip archive (the engine's
/// [`io::sizes::sizes`]): a folder for each, with everything
/// [`everything`] hands over of that size, and its picture as Export
/// writes one (a PNG, on the design's fabric where it's previewed on
/// one). With the name the archive is offered under.
pub fn sizes(document: &Document, worked: &[Arc<Worked>], sheet: &Worksheet) -> File {
    let name = name_of(document);
    let what = Bundle {
        pages: Some(sheet.clone()),
        ..Bundle::default()
    };
    let each: Vec<&Sized> = worked.iter().map(|worked| &worked.sized).collect();
    let mut files = io::sizes::sizes(&name, &each, &what);
    for sized in each {
        // (After that size's picture of the stitches, and named as it
        // is.)
        let folder = format!("{}/", io::sizes::folder(sized.hoop));
        let drawing = |file: &io::zip::Filed| file.name.starts_with(&folder) && file.name.ends_with(".svg");
        let Some(after) = files.iter().position(drawing) else {
            continue;
        };
        let Some(bytes) = picture(&document::threads(&sized.plan), &sized.design) else {
            continue;
        };
        let name = format!("{}.png", files[after].name.trim_end_matches(".svg"));
        files.insert(after + 1, io::zip::Filed { name, bytes });
    }
    (format!("{name}-sizes.zip"), io::zip::zip(&files))
}

/// Those of the files that a folder has already, by name.
pub fn there(folder: &Path, files: &[File]) -> Vec<String> {
    (files.iter())
        .filter(|(name, _)| folder.join(name).exists())
        .map(|(name, _)| name.clone())
        .collect()
}

/// Writes the files into a folder, over any of their names: each whole
/// or not at all (see [`crate::files::write_whole`]), so that one of a
/// name there was is never left cut short, to be handed to a machine.
pub fn write(folder: &Path, files: &[File]) -> Result<(), String> {
    for (name, written) in files {
        crate::files::write_whole(&folder.join(name), written).map_err(|why| why.to_string())?;
    }
    Ok(())
}

/// A picture of a design's stitches, as a PNG: with nothing behind
/// them, or, where the design is previewed on a fabric, on that fabric
/// in the cloth's color, at its true size and with more of it round
/// them. None, where nothing's sewn.
pub fn png(document: &Document) -> Option<Vec<u8>> {
    picture(&document.threads, &document.design)
}

/// The picture of a design's threads as they lie on the cloth (see
/// [`png`]).
fn picture(threads: &[Thread], design: &Design) -> Option<Vec<u8>> {
    let sewn = (threads.iter()).filter(|thread| thread.points.len() >= 2);
    let (mut least, mut most) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
    for point in sewn.flat_map(|thread| thread.points.iter()) {
        for axis in 0..2 {
            least[axis] = least[axis].min(point[axis]);
            most[axis] = most[axis].max(point[axis]);
        }
    }
    if least[0] > most[0] {
        return None;
    }
    let view = &design.view;
    let round = if view.weave.is_some() { ROUND.1 } else { ROUND.0 };
    let (least, most) = (least.map(|at| at - round), most.map(|at| at + round));
    let (across, down) = (most[0] - least[0], most[1] - least[1]);
    let scale = PIXELS_A_MM.min(MOST_PIXELS / across.max(down));
    let pixels = |mm: f32| ((mm * scale).ceil() as u32).max(1);
    let mut picture = tiny_skia::Pixmap::new(pixels(across), pixels(down))?;
    if let Some(weave) = view.weave {
        // The fabric's tile, as fine as the picture is: laid from the
        // hoop's corner, as it is on the cloth.
        let side = ((weave::REPEAT as f32 * scale).round() as usize).max(1);
        let tile = weave.tile(side).colored(view.cloth.unwrap_or(NATURAL_CLOTH));
        let hoop = design.hoop.rect();
        let from = |least: f32, corner: f64| ((least - corner as f32) * scale).round() as i64;
        let (left, top) = (from(least[0], hoop.min.x), from(least[1], hoop.min.y));
        let wide = picture.width() as usize;
        for (y, row) in picture.data_mut().chunks_exact_mut(4 * wide).enumerate() {
            let in_tile = (top + y as i64).rem_euclid(side as i64) as usize * side;
            for (x, place) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let at = 4 * (in_tile + (left + x as i64).rem_euclid(side as i64) as usize);
                place.copy_from_slice(&tile[at..at + 4]);
            }
        }
    }
    let middle = ((least[0] + most[0]) / 2.0, (least[1] + most[1]) / 2.0);
    // (The picture is a whole number of pixels, a little more than the
    // stitches and what's round them: they're in its middle.)
    gallery::draw(&mut picture, threads, middle, scale);
    picture.encode_png().ok()
}

/// Export's window: the kinds of file there are, each a tile that's
/// chosen or not, and the button that writes the ones chosen.
#[derive(Default)]
pub struct Window {
    /// The files to write over ones of their names the folder chosen
    /// has already, while it's asked whether to.
    waiting: Option<Waiting>,
    /// Export Sizes' panel, while it's open over the window.
    sizes: Option<Sizes>,
}

struct Waiting {
    folder: PathBuf,
    files: Vec<File>,
    there: Vec<String>,
}

/// What was asked in the window.
pub enum Outcome {
    Stay,
    Close,
    /// The folder is to be asked for, and the files written into it.
    Choose,
    /// Where to keep a zip archive of everything is to be asked for,
    /// and the archive written there.
    Everything,
    /// These files are to be written into this folder, over the ones
    /// it has.
    Write(PathBuf, Vec<File>),
    /// Where to keep a zip archive of the design in these sizes is to
    /// be asked for, and the archive written there.
    Sizes(Vec<Arc<Worked>>),
}

impl Window {
    /// Has it ask whether to write these files into this folder, which
    /// has `there` of them already.
    pub fn wait(&mut self, folder: PathBuf, files: Vec<File>, there: Vec<String>) {
        self.waiting = Some(Waiting { folder, files, there });
    }

    /// Whether it's asking that.
    pub fn is_waiting(&self) -> bool {
        self.waiting.is_some()
    }

    /// Shows the window, until it's put away: by its close button,
    /// Escape or a click outside it. Enter exports. `covered`:
    /// something else is being told over it, and the keys are that's.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        document: &Document,
        settings: &mut Settings,
        covered: bool,
    ) -> Outcome {
        let colors = theme::palette(ctx);
        let said = words();
        let picked = chosen(settings);
        let count: usize = picked.iter().map(|kind| kind.endings().len()).sum();
        let sews = sews(document);
        let on_fabric = document.design.view.weave.is_some();
        let (mut close, mut export, mut everything, mut turned) = (false, false, false, None);
        let mut in_sizes = false;
        let shown = egui::Modal::new(egui::Id::unique("export"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(WIDE);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(
                        egui::RichText::new(said.export)
                            .font(theme::font(14.0, SEMIBOLD))
                            .color(colors.text),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close = widgets::close_button(ui, said.close).clicked();
                        // Which design it is, after the window's name:
                        // cut short where it's longer than the room.
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(name_of(document))
                                        .font(theme::regular(14.0))
                                        .color(colors.text_secondary),
                                )
                                .truncate(),
                            );
                        });
                    });
                });
                let wide = (WIDE - (ACROSS - 1) as f32 * BETWEEN) / ACROSS as f32;
                // The machines' files, in rows; then, side by side in
                // one row, the picture, the drawing and the worksheet.
                let mut group = |ui: &mut Ui, group: For, name: &str| {
                    if let Some(pressed) = section(ui, group, name, &picked, on_fabric, wide) {
                        turned = Some(pressed);
                    }
                };
                ui.add_space(14.0);
                group(ui, For::Machine, said.machine_file);
                ui.add_space(14.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = BETWEEN;
                    group(ui, For::Image, said.image);
                    group(ui, For::Artwork, said.artwork);
                    group(ui, For::Worksheet, said.production_worksheet);
                });

                // Where they go, the button, and a word under it.
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let (spot, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                    ui.painter().circle_filled(spot.center(), 16.0, colors.accent);
                    icons::paint(ui.painter(), Icon::Folder, spot.shrink(8.0), colors.on_accent);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(
                            egui::RichText::new(said.destination)
                                .font(theme::font(13.0, SEMIBOLD))
                                .color(colors.text),
                        );
                        widgets::quiet(ui, said.choose_folder_next, 12.0);
                    });
                });
                // Under it, at the window's right: the design in
                // several sizes, and everything at once, whatever's
                // chosen, each as one archive. (A row of their own:
                // there's no room for both after the words in every
                // language.)
                ui.add_space(10.0);
                let row = vec2(WIDE, 28.0);
                ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let all = widgets::capsule(ui, said.export_all_formats, false, sews);
                    everything = all.on_hover_text(said.all_formats_about).clicked();
                    let sizes = widgets::capsule(ui, said.export_sizes, false, sews);
                    in_sizes = sizes.on_hover_text(said.sizes_about).clicked();
                });
                ui.add_space(12.0);
                export = go(ui, &said.export_files(count), count > 0 && sews, WIDE).clicked();
                ui.add_space(8.0);
                let under = if sews {
                    said.selection_remembered
                } else {
                    said.nothing_drawn
                };
                ui.vertical_centered(|ui| widgets::quiet(ui, under, 11.0));
            });
        if let Some((kind, on)) = turned {
            settings.exports(kind.key(), on);
        }
        if covered {
            return Outcome::Stay;
        }
        if in_sizes && self.sizes.is_none() {
            self.sizes = Some(Sizes::default());
            return Outcome::Stay;
        }
        if let Some(sizes) = &mut self.sizes {
            return match sizes.show(ctx, document, settings) {
                InSizes::Stay => Outcome::Stay,
                InSizes::Close => {
                    self.sizes = None;
                    Outcome::Stay
                }
                InSizes::Export(worked) => Outcome::Sizes(worked),
            };
        }
        if self.waiting.is_some() {
            return match self.ask(ctx) {
                Some(true) => match self.waiting.take() {
                    Some(waiting) => Outcome::Write(waiting.folder, waiting.files),
                    None => Outcome::Stay,
                },
                Some(false) => {
                    self.waiting = None;
                    Outcome::Stay
                }
                None => Outcome::Stay,
            };
        }
        let pressed = |key: Key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        if everything {
            Outcome::Everything
        } else if export || (widgets::enter_goes_ahead(ctx) && count > 0 && sews) {
            Outcome::Choose
        } else if close || pressed(Key::Escape) || shown.should_close() {
            Outcome::Close
        } else {
            Outcome::Stay
        }
    }

    /// Asks whether to write over the files the folder has already,
    /// until it's answered: by its buttons, Enter for yes, Escape for
    /// no.
    fn ask(&self, ctx: &egui::Context) -> Option<bool> {
        let waiting = self.waiting.as_ref()?;
        let colors = theme::palette(ctx);
        let said = words();
        let folder = match waiting.folder.file_name() {
            Some(name) => name.to_string_lossy().into_owned(),
            None => waiting.folder.to_string_lossy().into_owned(),
        };
        let mut answer = None;
        let shown = egui::Modal::new(egui::Id::unique("export-replace"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(
                    egui::RichText::new(said.replace_files(waiting.there.len()))
                        .font(theme::font(14.0, SEMIBOLD))
                        .color(colors.text),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(said.already_has(&folder, &waiting.there.join(", ")))
                        .font(theme::regular(13.0))
                        .color(colors.text_secondary),
                );
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::capsule(ui, said.replace, true, true).clicked() {
                        answer = Some(true);
                    }
                    if widgets::capsule(ui, said.cancel, false, true).clicked() {
                        answer = Some(false);
                    }
                });
            });
        let pressed = |key: Key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        if widgets::enter_goes_ahead(ctx) {
            answer = Some(true);
        } else if pressed(Key::Escape) || shown.should_close() {
            answer = answer.or(Some(false));
        }
        answer
    }
}

/// Export Sizes' panel: the hoops there are to make the design for,
/// each a tile that's chosen or not; what the design comes to in each
/// one chosen, as far as that's worked out; and the button that keeps
/// them all as one archive.
#[derive(Default)]
struct Sizes {
    /// Which working out of the design's stitches the sizes are of.
    planned: u64,
    /// The sizes worked out so far.
    worked: Vec<Arc<Worked>>,
    /// The one being worked out, off to one side, where it doesn't
    /// hold the window up.
    working: Option<(Hoop, Receiver<Option<Worked>>)>,
    /// The hoops the design couldn't be made for.
    none: Vec<Hoop>,
}

/// What was asked in Export Sizes' panel.
enum InSizes {
    Stay,
    Close,
    Export(Vec<Arc<Worked>>),
}

/// How a hoop is said on its tile: its size in the unit sizes are
/// shown in, and under it the size it's sold by in the other measure
/// ("100 × 100 mm" over "4 × 4 in", and the other way round in inches).
fn hoop_said(hoop: Hoop, unit: Unit) -> (String, String) {
    let said = words();
    let inches = match io::sizes::inches(hoop) {
        Some(sold) => format!("{} {}", sold.replace('x', " × "), said.unit_symbol(Unit::Inches)),
        None => said.size(hoop.width, hoop.height, Unit::Inches),
    };
    match unit {
        Unit::Inches => (inches, said.size(hoop.width, hoop.height, Unit::Millimeters)),
        _ => (said.size(hoop.width, hoop.height, unit), inches),
    }
}

impl Sizes {
    /// The size worked out for a hoop, once it is.
    fn of(&self, hoop: Hoop) -> Option<&Arc<Worked>> {
        self.worked.iter().find(|worked| worked.sized.hoop == hoop)
    }

    /// Has the sizes chosen worked out, one at a time: again from the
    /// first, where the design has changed since.
    fn work(&mut self, ctx: &egui::Context, document: &Document, hoops: &[Hoop]) {
        // (Never by a rehearsing copy of the app: see the rehearsal.)
        if crate::rehearsal::bars("a design's file") {
            return;
        }
        if self.planned != document.planned() {
            *self = Sizes {
                planned: document.planned(),
                ..Sizes::default()
            };
        }
        if let Some((hoop, found)) = &self.working {
            match found.try_recv() {
                Ok(Some(worked)) => {
                    self.worked.push(Arc::new(worked));
                    self.working = None;
                }
                Ok(None) | Err(TryRecvError::Disconnected) => {
                    self.none.push(*hoop);
                    self.working = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if self.working.is_some() || !sews(document) {
            return;
        }
        let waits = |hoop: &&Hoop| self.of(**hoop).is_none() && !self.none.contains(hoop);
        let Some(&hoop) = hoops.iter().find(waits) else {
            return;
        };
        let design = document.design.clone();
        let (sent, found) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = sent.send(Worked::of(&design, hoop));
            ctx.request_repaint();
        });
        self.working = Some((hoop, found));
    }

    /// Shows the panel, until it's put away: by its close button,
    /// Escape or a click outside it. Enter exports.
    fn show(&mut self, ctx: &egui::Context, document: &Document, settings: &mut Settings) -> InSizes {
        let colors = theme::palette(ctx);
        let said = words();
        let unit = settings.unit;
        let hoops = settings.sizes_exported();
        self.work(ctx, document, &hoops);
        let sews = sews(document);
        let ready: Vec<Arc<Worked>> = hoops.iter().filter_map(|hoop| self.of(*hoop).cloned()).collect();
        let all = sews && !hoops.is_empty() && ready.len() == hoops.len();
        let (mut close, mut export, mut turned) = (false, false, None);
        let shown = egui::Modal::new(egui::Id::unique("export-sizes"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(WIDE);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(
                        egui::RichText::new(said.export_sizes_title())
                            .font(theme::font(14.0, SEMIBOLD))
                            .color(colors.text),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close = widgets::close_button(ui, said.close).clicked();
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(name_of(document))
                                        .font(theme::regular(14.0))
                                        .color(colors.text_secondary),
                                )
                                .truncate(),
                            );
                        });
                    });
                });
                ui.add_space(14.0);
                ui.label(
                    egui::RichText::new(crate::words::capitals(said.hoop))
                        .font(theme::font(11.0, SEMIBOLD))
                        .color(colors.text_secondary),
                );
                ui.add_space(4.0);
                let wide = (WIDE - (ACROSS - 1) as f32 * BETWEEN) / ACROSS as f32;
                for (row, sizes) in Hoop::SIZES.chunks(ACROSS).enumerate() {
                    if row > 0 {
                        ui.add_space(BETWEEN);
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = BETWEEN;
                        for hoop in sizes {
                            let on = hoops.contains(hoop);
                            let (title, caption) = hoop_said(*hoop, unit);
                            let font = theme::font(13.0, SEMIBOLD);
                            if tile(ui, &title, font, &caption, on, wide).clicked() {
                                turned = Some((*hoop, !on));
                            }
                        }
                    });
                }

                // What the design comes to in each hoop chosen.
                if sews && !hoops.is_empty() {
                    ui.add_space(14.0);
                    egui::ScrollArea::vertical().max_height(SIZES_TALL).show(ui, |ui| {
                        ui.set_width(WIDE);
                        for (row, hoop) in hoops.iter().enumerate() {
                            if row > 0 {
                                ui.add_space(8.0);
                            }
                            self.row(ui, *hoop, unit);
                        }
                    });
                }

                ui.add_space(18.0);
                export = go(ui, &said.export_sizes_of(hoops.len()), all, WIDE).clicked();
                ui.add_space(8.0);
                let under = if sews { said.sizes_under } else { said.nothing_drawn };
                ui.vertical_centered(|ui| widgets::quiet(ui, under, 11.0));
            });
        if let Some((hoop, on)) = turned {
            settings.exports_size(hoop, on);
        }
        let pressed = |key: Key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        if (export || widgets::enter_goes_ahead(ctx)) && all {
            InSizes::Export(ready)
        } else if close || pressed(Key::Escape) || shown.should_close() {
            InSizes::Close
        } else {
            InSizes::Stay
        }
    }

    /// A hoop's row: its size, and what the design comes to in it (how
    /// large, how many times what was drawn, its stitches, and whether
    /// it lies across the hoop), with what's likely to go wrong at that
    /// size at the row's end and under it; or that it's being worked
    /// out.
    fn row(&self, ui: &mut Ui, hoop: Hoop, unit: Unit) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let worked = self.of(hoop);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(
                    egui::RichText::new(hoop_said(hoop, unit).0)
                        .font(theme::font(13.0, SEMIBOLD))
                        .color(colors.text),
                );
                match worked {
                    Some(worked) => {
                        let stats = worked.sized.plan.stats();
                        let mut about = vec![
                            said.size(stats.bounds.width(), stats.bounds.height(), unit),
                            format!("{:.0}%", worked.sized.scale * 100.0),
                            said.stitches(stats.stitches),
                        ];
                        if worked.sized.turned {
                            about.push(said.across_hoop.to_string());
                        }
                        widgets::quiet(ui, about.join(" · "), 12.0);
                    }
                    None if self.none.contains(&hoop) => {
                        widgets::quiet(ui, said.nothing_drawn, 12.0);
                    }
                    None => {
                        widgets::quiet(ui, said.working_out, 12.0);
                    }
                }
            });
            let Some(worked) = worked else {
                return;
            };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (words, ink) = match issues::worst(&worked.issues) {
                    Some(worst) => (said.issues_found(worked.issues.len()), issues::ink(worst, colors)),
                    None => (said.no_issues.to_string(), colors.text_secondary),
                };
                ui.label(egui::RichText::new(words).font(theme::font(12.0, SEMIBOLD)).color(ink));
            });
        });
        // What they are, the most serious first: each with the layer
        // it's about.
        let Some(worked) = worked else {
            return;
        };
        let objects = &worked.sized.design.objects;
        for issue in worked.issues.iter().take(ISSUES_SAID) {
            let layer = (issue.object)
                .and_then(|id| objects.iter().find(|object| object.id == id))
                .map(|object| object.name.as_str())
                .filter(|name| !name.is_empty());
            let line = match layer {
                Some(layer) => format!("{} · {layer}", issue.title()),
                None => issue.title().to_string(),
            };
            ui.add(
                egui::Label::new(
                    egui::RichText::new(line)
                        .font(theme::regular(11.0))
                        .color(issues::ink(issue.severity, colors)),
                )
                .truncate(),
            );
        }
        if worked.issues.len() > ISSUES_SAID {
            widgets::quiet(
                ui,
                format!("+ {}", said.number(worked.issues.len() - ISSUES_SAID)),
                11.0,
            );
        }
    }
}

/// How tall the rows of the sizes chosen are at the most, before
/// they're scrolled; and how many of a size's issues are said under
/// its row.
const SIZES_TALL: f32 = 230.0;
const ISSUES_SAID: usize = 3;

/// The kinds of file there are for one thing, under its name: as wide
/// as its tiles in a row, four at the most. Gives the kind whose tile
/// was pressed, and whether that chooses it.
fn section(ui: &mut Ui, group: For, name: &str, picked: &[Kind], on_fabric: bool, wide: f32) -> Option<(Kind, bool)> {
    let colors = theme::palette(ui.ctx());
    let kinds: Vec<Kind> = (Kind::ALL.into_iter()).filter(|kind| kind.is_for() == group).collect();
    let across = kinds.len().min(ACROSS);
    let room = across as f32 * wide + across.saturating_sub(1) as f32 * BETWEEN;
    let mut pressed = None;
    ui.allocate_ui_with_layout(vec2(room, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_width(room);
        ui.add(
            egui::Label::new(
                egui::RichText::new(crate::words::capitals(name))
                    .font(theme::font(11.0, SEMIBOLD))
                    .color(colors.text_secondary),
            )
            .extend(),
        );
        ui.add_space(4.0);
        for (row, kinds) in kinds.chunks(ACROSS).enumerate() {
            if row > 0 {
                ui.add_space(BETWEEN);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = BETWEEN;
                for kind in kinds {
                    let on = picked.contains(kind);
                    if tile(ui, kind.title(), theme::code(14.0), kind.caption(on_fabric), on, wide).clicked() {
                        pressed = Some((*kind, !on));
                    }
                }
            });
        }
    });
    pressed
}

/// A kind of file to choose: its files' endings, and whose it is under
/// them; or a hoop: its size, and what it's sold as. Chosen, it's on
/// the accent's wash with the accent round it and a check in its
/// corner.
fn tile(ui: &mut Ui, title: &str, font: egui::FontId, caption: &str, chosen: bool, wide: f32) -> Response {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(wide, TILE_TALL), Sense::click());
    let name = format!("{title}, {caption}");
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, &name));
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(TILE as u8);
        let fill = match (chosen, response.hovered()) {
            (true, _) => colors.accent_wash_soft(),
            (false, true) => colors.pressed_fill(),
            (false, false) => colors.quiet_fill(),
        };
        ui.painter().rect_filled(rect, corners, fill);
        if chosen {
            ui.painter()
                .rect_stroke(rect, corners, Stroke::new(2.0, colors.accent), StrokeKind::Inside);
            // (Over the files' endings, which are under it however
            // long they are.)
            let mark = Rect::from_center_size(rect.right_top() + vec2(-13.0, 13.0), Vec2::splat(14.0));
            ui.painter().circle_filled(mark.center(), 7.0, colors.accent);
            icons::paint(ui.painter(), Icon::Check, mark.shrink(3.0), colors.on_accent);
        } else if response.has_focus() {
            ui.painter()
                .rect_stroke(rect, corners, Stroke::new(2.0, colors.accent), StrokeKind::Outside);
        }
        let middle = rect.center();
        let (over, under) = tile_words(ui, title, font, caption, wide);
        let at = egui::pos2(middle.x - over.size().x / 2.0, middle.y + 3.0 - over.size().y);
        ui.painter().galley(at, over, colors.text);
        let at = egui::pos2(middle.x - under.size().x / 2.0, middle.y + 7.0);
        ui.painter().galley(at, under, colors.text_secondary);
    }
    response
}

/// A tile's two lines as they're laid out for it, each cut short where
/// it's longer than the tile has room for: what's over, and under it
/// the caption in Small, secondary.
fn tile_words(
    ui: &Ui,
    title: &str,
    font: egui::FontId,
    caption: &str,
    wide: f32,
) -> (Arc<egui::Galley>, Arc<egui::Galley>) {
    let colors = theme::palette(ui.ctx());
    (
        widgets::fitted(ui, title, font, colors.text, wide - 12.0),
        widgets::fitted(ui, caption, theme::regular(11.0), colors.text_secondary, wide - 12.0),
    )
}

/// The button that goes ahead, as wide as the window: solid accent.
pub(crate) fn go(ui: &mut Ui, word: &str, enabled: bool, wide: f32) -> Response {
    let colors = theme::palette(ui.ctx());
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(wide, 36.0), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, word));
    if ui.is_rect_visible(rect) {
        let fill = match (response.is_pointer_button_down_on(), response.hovered()) {
            (true, _) => faded(colors.accent, 0.8),
            (_, true) => faded(colors.accent, 0.9),
            _ => colors.accent,
        };
        // What can't be pressed is shown at 35%.
        let share = if enabled { 1.0 } else { 0.35 };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(18), faded(fill, share));
        widgets::words_at(
            ui,
            rect.center(),
            Align2::CENTER_CENTER,
            word,
            theme::font(13.0, SEMIBOLD),
            faded(colors.on_accent, share),
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use broidy_engine::geom::{Path as Outline, pt};
    use broidy_engine::model::{Color, Design, Object, RunStitch, Stitch};
    use broidy_engine::weave::Weave;

    /// A line of running stitch 40 mm long, in a design of this name.
    fn line(name: &str) -> Document {
        let mut design = Design::new(name);
        design.add(Object::new(
            Outline::line(pt(-20.0, 0.0), pt(20.0, 0.0)),
            Stitch::Run(RunStitch::default()),
            Color::rgb(200, 16, 46),
        ));
        Document::of(design)
    }

    #[test]
    fn a_designs_files_are_named_after_it_one_of_each_name() {
        let document = line("Leaf: a/b");
        assert_eq!(name_of(&document), "Leaf  a b");
        // A BERNINA's two files, and the EXP they share once.
        let (files, left_out) = files(&document, &[Kind::Exp, Kind::ExpInf, Kind::Svg], &Worksheet::default());
        assert!(left_out.is_empty());
        let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["Leaf  a b.exp", "Leaf  a b.inf", "Leaf  a b.svg"]);
        assert!(files.iter().all(|(_, written)| !written.is_empty()));
        // The machine's file is the plan as the engine writes it, and
        // the drawing is the design as Save keeps it.
        let lock = document.design.settings.lock;
        assert_eq!(files[0].1, formats::write(&document.plan, Format::Exp, lock).unwrap());
        assert_eq!(files[2].1, io::design_to_svg(&document.design).into_bytes());
        // Nothing drawn, nothing written.
        let (none, left_out) = super::files(&Document::new("Empty"), &Kind::ALL, &Worksheet::default());
        assert!(none.is_empty() && left_out.is_empty());
        assert_eq!(name_of(&Document::new("")), "Untitled");
    }

    #[test]
    fn the_picture_is_the_stitches_with_nothing_behind_or_on_the_fabric() {
        let mut document = line("Leaf");
        // 40 mm of thread and 2 round it, 20 pixels a mm: clear but
        // for the thread through its middle.
        let picture = tiny_skia::Pixmap::decode_png(&png(&document).unwrap()).unwrap();
        assert_eq!((picture.width(), picture.height()), (880, 80));
        assert_eq!(picture.pixel(2, 2).unwrap().alpha(), 0);
        let thread = picture.pixel(440, 40).unwrap();
        assert_eq!(
            (thread.red(), thread.green(), thread.blue(), thread.alpha()),
            (200, 16, 46, 255)
        );
        // On a fabric there's 6 mm of it round them, and nothing's clear.
        document.set_weave(Some(Weave::Jersey));
        let picture = tiny_skia::Pixmap::decode_png(&png(&document).unwrap()).unwrap();
        assert_eq!((picture.width(), picture.height()), (1040, 240));
        assert!(picture.pixels().iter().all(|pixel| pixel.alpha() == 255));
        let thread = picture.pixel(520, 120).unwrap();
        assert_eq!((thread.red(), thread.green(), thread.blue()), (200, 16, 46));
        // (The fabric repeats every 8 mm, from the hoop's corner.)
        assert_eq!(picture.pixel(10, 10), picture.pixel(170, 170));
        assert!(png(&Document::new("Empty")).is_none());
    }

    #[test]
    fn the_kinds_chosen_are_a_dst_until_another_is_and_are_remembered() {
        let mut settings = Settings::default();
        assert_eq!(chosen(&settings), [Kind::Dst]);
        settings.exports("svg", true);
        settings.exports("exp+inf", true);
        assert_eq!(chosen(&settings), [Kind::Dst, Kind::ExpInf, Kind::Svg]);
        settings.exports("dst", false);
        settings.exports("svg", false);
        settings.exports("exp+inf", false);
        assert!(chosen(&settings).is_empty());
        let kept = serde_json::to_string(&settings).unwrap();
        assert!(chosen(&serde_json::from_str(&kept).unwrap()).is_empty());
    }

    #[test]
    fn a_kinds_tile_has_room_for_its_words_in_every_language() {
        // Words laid out as a tile has them, in the app's font: in a
        // drawing of the window's, its fonts there from the first.
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let wide = (WIDE - (ACROSS - 1) as f32 * BETWEEN) / ACROSS as f32;
        let mut cut = Vec::new();
        for _ in 0..2 {
            cut.clear();
            let mut drawn = ctx.run_ui(egui::RawInput::default(), |ui| {
                for language in crate::words::Language::ALL {
                    let said = language.words();
                    for (kind, on_fabric) in Kind::ALL.into_iter().flat_map(|kind| [(kind, false), (kind, true)]) {
                        let (title, caption) = (kind.title(), kind.caption_in(said, on_fabric));
                        let (over, under) = tile_words(ui, title, theme::code(14.0), caption, wide);
                        for (words, laid) in [(title, over), (caption, under)] {
                            if !laid.elided {
                                continue;
                            }
                            let font = laid.job.sections[0].format.font_id.clone();
                            let whole = ui.painter().layout_no_wrap(words.to_string(), font, egui::Color32::WHITE);
                            let (needs, has) = (whole.size().x, laid.job.wrap.max_width);
                            cut.push(format!(
                                "{language:?}, {title}: “{words}” is {needs:.1} wide where there's room for {has:.1}, {:.1} too wide",
                                needs - has
                            ));
                        }
                    }
                }
            });
            drawn.textures_delta.clear();
        }
        assert!(
            cut.is_empty(),
            "{} of the tiles' words are cut short:\n{}",
            cut.len(),
            cut.join("\n")
        );
    }
}
