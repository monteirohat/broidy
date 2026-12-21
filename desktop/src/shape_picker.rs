//! Where a shape is chosen: what the shapes' button opens beside it,
//! the gallery of every shape there is, and the catalog there are more
//! to download from.
//!
//! The popover has the shapes added lately (once there are any), the
//! usual ones, and the way to the gallery. The gallery has the person's
//! own shapes, the ones downloaded, and every ready one by its group; a
//! shape is added to it from a drawing or a picture. The catalog is read
//! from where it's kept, and what the app hasn't yet is downloaded from
//! it with a press.

use crate::icons::{self, Icon};
use crate::settings::Settings;
use crate::shapes::{self, DownloadedShape, OwnShape, ShapeItem, Source};
use crate::theme::{self, MEDIUM, SEMIBOLD, faded};
use crate::widgets;
use crate::words::words;
use broidy_engine::shapes::catalog::{self, Catalog};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Id, Key, Layout, Modifiers, Rect, Response, Role, Sense, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// A shape's place in the popover, and the room between two.
const CELL: Vec2 = vec2(78.0, 76.0);
const GAP: f32 = 6.0;
/// How wide the popover's contents are: four shapes across.
const ACROSS: f32 = 4.0 * CELL.x + 3.0 * GAP;
/// The room round the popover's contents, and between its parts.
const MARGIN: f32 = 16.0;
const BETWEEN: f32 = 10.0;
/// How large a shape is drawn in the popover, and on a tile.
const SMALL: f32 = 40.0;
const LARGE: f32 = 64.0;
/// How tall the way to the gallery is, at the popover's foot.
const MORE_TALL: f32 = 36.0;

/// What was asked for in the popover.
#[derive(Clone, Debug, PartialEq)]
pub enum Chosen {
    /// A shape, to add to the design.
    Shape(ShapeItem),
    /// The gallery of them all, once the popover has gone.
    More,
}

/// The popover of shapes, beside the shapes' button.
#[derive(Default)]
pub struct ShapePicker {
    open: bool,
    /// Asked for by the shapes' key: it opens, or shuts, as on a press
    /// of its button, the next time that's shown.
    asked: bool,
    /// The shapes added lately, as they were when this opened: adding
    /// one doesn't shuffle them on the way out.
    recent: Vec<ShapeItem>,
}

impl ShapePicker {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens it the next time its button is shown, as a press on that
    /// does; shuts it, where it's open.
    pub fn ask(&mut self) {
        self.asked = true;
    }

    /// Puts it away, and what was asked by the key with it: its button
    /// isn't shown (Smart Objects shows in its place), or what's behind
    /// that is offered.
    pub fn shut(&mut self) {
        self.open = false;
        self.asked = false;
    }

    /// The popover, while it's open: `button` opens and closes it, and
    /// it stands to that button's right. Gives what's asked for, when
    /// something is: it has closed by then.
    pub fn show(&mut self, button: &Response, settings: &Settings) -> Option<Chosen> {
        if button.clicked() || std::mem::take(&mut self.asked) {
            self.open = !self.open;
            if self.open {
                self.recent = (settings.recent_shapes.iter())
                    .filter_map(|id| shapes::item(id, settings))
                    .collect();
            }
        }
        if !self.open {
            return None;
        }
        let ctx = button.ctx.clone();
        let mut open = true;
        let mut chosen = None;
        let frame = egui::Frame::popup(&ctx.global_style())
            .inner_margin(egui::Margin::same(MARGIN as i8))
            .corner_radius(theme::TILE);
        // Beside the button, from its top down: higher, where it
        // wouldn't all be in the window from there.
        let window = ctx.content_rect();
        let top = (button.rect.top())
            .min(window.bottom() - 8.0 - self.tall())
            .max(window.top() + 8.0);
        let beside = Rect::from_min_max(pos2(button.rect.left(), top), pos2(button.rect.right(), top + 1.0));
        let shown = egui::Popup::from_response(button)
            .anchor(beside)
            .open_bool(&mut open)
            .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
            .align(egui::RectAlign::RIGHT_START)
            .gap(8.0)
            .frame(frame)
            .show(|ui| chosen = self.contents(ui));
        let away = shown.is_some_and(|shown| shown.response.clicked_elsewhere()) && !button.clicked();
        if !open || away || chosen.is_some() {
            self.open = false;
        }
        chosen
    }

    /// How tall the usual shapes are, four to a row.
    fn usual_tall() -> f32 {
        let rows = shapes::usual().len().div_ceil(4) as f32;
        rows * CELL.y + (rows - 1.0).max(0.0) * GAP
    }

    /// How tall the whole popover is: the room round it, its title, the
    /// shapes added lately (their name, themselves, a line), the usual
    /// ones, a line and the way to the gallery.
    fn tall(&self) -> f32 {
        let lately = if self.recent.is_empty() {
            0.0
        } else {
            14.0 + CELL.y + 1.0 + 3.0 * BETWEEN
        };
        2.0 * MARGIN + 20.0 + BETWEEN + lately + Self::usual_tall() + BETWEEN + 1.0 + BETWEEN + MORE_TALL
    }

    fn contents(&self, ui: &mut Ui) -> Option<Chosen> {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let mut chosen = None;
        ui.set_width(ACROSS);
        ui.spacing_mut().item_spacing = vec2(0.0, BETWEEN);
        let line = Stroke::new(1.0, colors.divider);

        let (title, _) = ui.allocate_exact_size(vec2(ACROSS, 20.0), Sense::hover());
        let at = title.left_center() + vec2(6.0, 0.0);
        let font = theme::font(15.0, SEMIBOLD);
        widgets::words_at(ui, at, Align2::LEFT_CENTER, said.shapes, font, colors.text);

        if !self.recent.is_empty() {
            let (named, _) = ui.allocate_exact_size(vec2(ACROSS, 14.0), Sense::hover());
            let at = named.left_center() + vec2(6.0, 0.0);
            let font = theme::regular(11.0);
            widgets::words_at(ui, at, Align2::LEFT_CENTER, said.recent, font, colors.text_secondary);
            let (row, _) = ui.allocate_exact_size(vec2(ACROSS, CELL.y), Sense::hover());
            for (place, shape) in self.recent.iter().take(4).enumerate() {
                let rect = Rect::from_min_size(row.min + vec2(place as f32 * (CELL.x + GAP), 0.0), CELL);
                if cell(ui, rect, Id::unique(("recent-shape", place)), shape) {
                    chosen = Some(Chosen::Shape(shape.clone()));
                }
            }
            let (rule, _) = ui.allocate_exact_size(vec2(ACROSS, 1.0), Sense::hover());
            ui.painter().hline(rule.x_range(), rule.center().y, line);
        }

        let (grid, _) = ui.allocate_exact_size(vec2(ACROSS, Self::usual_tall()), Sense::hover());
        for (place, shape) in shapes::usual().iter().enumerate() {
            let from = vec2((place % 4) as f32 * (CELL.x + GAP), (place / 4) as f32 * (CELL.y + GAP));
            let rect = Rect::from_min_size(grid.min + from, CELL);
            if cell(ui, rect, Id::unique(("usual-shape", place)), shape) {
                chosen = Some(Chosen::Shape(shape.clone()));
            }
        }

        let (rule, _) = ui.allocate_exact_size(vec2(ACROSS, 1.0), Sense::hover());
        ui.painter().hline(rule.x_range(), rule.center().y, line);

        // The way to the gallery, where they all are.
        let (more, response) = ui.allocate_exact_size(vec2(ACROSS, MORE_TALL), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, said.more_shapes));
        if ui.is_rect_visible(more) {
            let corners = CornerRadius::same(10);
            ui.painter().rect_filled(more, corners, ground(ui, &response));
            focus_ring(ui, &response, more, corners);
            let font = theme::font(13.0, MEDIUM);
            let named = (ui.painter()).layout_no_wrap(said.more_shapes.to_string(), font, colors.accent);
            let left = more.center().x - (15.0 + 7.0 + named.size().x) / 2.0;
            let picture = Rect::from_min_size(pos2(left, more.center().y - 7.5), Vec2::splat(15.0));
            icons::paint(ui.painter(), Icon::Gallery, picture, colors.accent);
            let at = pos2(left + 22.0, more.center().y - named.size().y / 2.0);
            ui.painter().galley(at, named, colors.accent);
        }
        if response.clicked() {
            chosen = Some(Chosen::More);
        }
        chosen
    }
}

/// What's behind something to press on a popover, by what the pointer
/// is doing to it.
fn ground(ui: &Ui, response: &Response) -> Color32 {
    let colors = theme::palette(ui.ctx());
    if response.is_pointer_button_down_on() {
        colors.pressed_fill()
    } else if response.hovered() || response.has_focus() {
        colors.quiet_fill()
    } else {
        Color32::TRANSPARENT
    }
}

/// The ring that says where the keyboard is.
fn focus_ring(ui: &Ui, response: &Response, rect: Rect, corners: CornerRadius) {
    if response.has_focus() {
        let colors = theme::palette(ui.ctx());
        let ring = Stroke::new(2.0, colors.accent);
        ui.painter().rect_stroke(rect, corners, ring, StrokeKind::Inside);
    }
}

/// A shape's name in the middle of `room`: set smaller where it's too
/// long for it, down to three quarters, and cut short past that.
fn named(ui: &Ui, room: Rect, text: &str, size: f32, ink: Color32) {
    let wide = (ui.painter())
        .layout_no_wrap(text.to_string(), theme::regular(size), ink)
        .size()
        .x;
    let size = if wide > room.width() {
        (size * room.width() / wide).max(size * 0.75)
    } else {
        size
    };
    let words = widgets::fitted(ui, text, theme::regular(size), ink, room.width());
    let at = room.center() - words.size() / 2.0;
    ui.painter().galley(at, words, ink);
}

/// A shape in the popover: its picture with its name under it. True
/// when it's pressed.
fn cell(ui: &mut Ui, rect: Rect, id: Id, shape: &ShapeItem) -> bool {
    let colors = theme::palette(ui.ctx());
    let response = ui.interact(rect, id, Sense::click());
    let title = shape.title();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(10);
        ui.painter().rect_filled(rect, corners, ground(ui, &response));
        focus_ring(ui, &response, rect, corners);
        let picture = Rect::from_min_size(
            pos2(rect.center().x - SMALL / 2.0, rect.top() + 7.0),
            Vec2::splat(SMALL),
        );
        shapes::paint(ui.painter(), shape, picture, colors.accent);
        let room = Rect::from_min_max(
            pos2(rect.left() + 3.0, picture.bottom() + 6.0),
            pos2(rect.right() - 3.0, picture.bottom() + 22.0),
        );
        named(ui, room, title, 12.0, colors.text);
    }
    response.clicked()
}

/// What came of the gallery this time round.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// It's still up.
    Stay,
    /// It was put away, with nothing chosen.
    Close,
    /// A shape was chosen, to add to the design: it has closed.
    Add(ShapeItem),
    /// The files chosen had no shape in them: to be told.
    NoneFound,
}

/// Which of the gallery's two pages is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    /// Every shape there is to add.
    Shapes,
    /// The catalog, to download more from.
    Catalog,
}

/// The catalog, as far as it's been read.
enum Read {
    Asked(Receiver<Option<Catalog>>),
    Failed,
    /// It, and each of its shapes as one to draw.
    Loaded(Catalog, Vec<ShapeItem>),
}

/// What a shape of the catalog is to the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kept {
    /// It has it, built in.
    InApp,
    Downloaded,
    NotYet,
}

/// The room round the gallery's shapes, between a group and the next,
/// and between two tiles.
const EDGE: f32 = 24.0;
const GROUPS_APART: f32 = 28.0;
const TILES_APART: f32 = 12.0;
/// How tall the gallery's head is.
const HEAD: f32 = 52.0;
/// The narrowest a tile is, and how tall: in the gallery, and in the
/// catalog, where it says under its name whether the app has it.
const TILE: Vec2 = vec2(112.0, 122.0);
const CATALOG_TILE: Vec2 = vec2(128.0, 146.0);

/// The gallery of shapes, over the window until it's put away.
pub struct ShapeGallery {
    page: Page,
    /// The person's own shapes and the ones downloaded, as ones to draw.
    own: Vec<ShapeItem>,
    downloaded: Vec<ShapeItem>,
    /// The files being read for shapes, while they are.
    reading: Option<Receiver<Vec<OwnShape>>>,
    /// The catalog, once it's been asked for.
    catalog: Option<Read>,
    /// Which of the catalog's shapes are shown: all of them, or the ones
    /// the app hasn't.
    all: usize,
    search: String,
}

impl ShapeGallery {
    pub fn new(settings: &Settings) -> ShapeGallery {
        let mut gallery = ShapeGallery {
            page: Page::Shapes,
            own: Vec::new(),
            downloaded: Vec::new(),
            reading: None,
            catalog: None,
            all: 0,
            search: String::new(),
        };
        gallery.gather(settings);
        gallery
    }

    /// Takes the person's shapes and the downloaded ones as they are now.
    fn gather(&mut self, settings: &Settings) {
        self.own = settings.own_shapes.iter().map(OwnShape::item).collect();
        self.downloaded = (settings.downloaded_shapes.iter()).map(DownloadedShape::item).collect();
    }

    /// Whether files are being read for shapes.
    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// Reads files for the shapes in them, apart from the window's
    /// drawing: they're the person's own once read.
    pub fn read(&mut self, files: Vec<PathBuf>, ctx: &egui::Context) {
        let (found, reading) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = found.send(shapes::in_files(&files));
            ctx.request_repaint();
        });
        self.reading = Some(reading);
    }

    /// Asks for the catalog, from where it's kept.
    fn load(&mut self, source: &Source, ctx: &egui::Context) {
        // (A rehearsing copy of the app reaches nothing on the network:
        // quietly, what would come from there isn't there.)
        if crate::rehearsal::on() && !matches!(source, Source::Handed(_)) {
            return;
        }
        if let Source::Handed(_) = source {
            // (Nothing to wait for.)
            self.catalog = Some(Self::read_as(source.load().ok()));
            self.settle();
            return;
        }
        let (read, reading) = mpsc::channel();
        let (source, ctx) = (source.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = read.send(source.load().ok());
            ctx.request_repaint();
        });
        self.catalog = Some(Read::Asked(reading));
    }

    fn read_as(catalog: Option<Catalog>) -> Read {
        match catalog {
            Some(catalog) => {
                let items = (catalog.shapes.iter())
                    .map(|shape| DownloadedShape::of(shape).item())
                    .collect();
                Read::Loaded(catalog, items)
            }
            None => Read::Failed,
        }
    }

    /// The catalog just read shows its new shapes: all of them, where
    /// none is new.
    fn settle(&mut self) {
        if let Some(Read::Loaded(catalog, _)) = &self.catalog {
            let any_new = catalog.shapes.iter().any(|shape| !shapes::is_ready(&shape.id));
            self.all = usize::from(!any_new);
        }
    }

    /// Takes in what's been read since the last time: the files' shapes,
    /// the catalog. True if files were read and had no shape in them.
    fn take_in(&mut self, settings: &mut Settings) -> bool {
        let mut none_found = false;
        if let Some(reading) = &self.reading {
            match reading.try_recv() {
                Ok(found) => {
                    none_found = found.is_empty();
                    settings.add_shapes(found);
                    self.gather(settings);
                    self.reading = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.reading = None,
            }
        }
        if let Some(Read::Asked(reading)) = &self.catalog {
            match reading.try_recv() {
                Ok(catalog) => {
                    self.catalog = Some(Self::read_as(catalog));
                    self.settle();
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.catalog = Some(Read::Failed),
            }
        }
        none_found
    }

    /// The gallery, until it's put away or a shape is chosen in it.
    /// `covered`: something else is being told over it, and the keys
    /// are that thing's.
    pub fn show(&mut self, ctx: &egui::Context, settings: &mut Settings, source: &Source, covered: bool) -> Outcome {
        let colors = theme::palette(ctx);
        let mut outcome = if self.take_in(settings) {
            Outcome::NoneFound
        } else {
            Outcome::Stay
        };
        // Most of the window, up to a size that's still a panel.
        let window = ctx.content_rect();
        let size = vec2(
            (window.width() - 80.0).clamp(320.0, 860.0),
            (window.height() - 64.0).clamp(240.0, 720.0),
        );
        let frame = egui::Frame::popup(&ctx.global_style())
            .fill(colors.window)
            .inner_margin(egui::Margin::ZERO)
            .corner_radius(theme::TILE);
        let shown = egui::Modal::new(Id::unique("shape-gallery"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_min_size(size);
                ui.set_max_size(size);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                match self.page {
                    Page::Shapes => self.shapes_page(ui, settings, source, &mut outcome),
                    Page::Catalog => self.catalog_page(ui, settings, source),
                }
            });
        if covered {
            return outcome;
        }
        // Escape leaves the catalog for the gallery, and the gallery for
        // the design; a press outside puts it all away.
        let escaped = shown.is_top_modal
            && !shown.any_popup_open
            && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        if shown.backdrop_response.clicked() && outcome == Outcome::Stay {
            outcome = Outcome::Close;
        } else if escaped && self.page == Page::Catalog {
            self.page = Page::Shapes;
        } else if escaped && outcome == Outcome::Stay {
            outcome = Outcome::Close;
        }
        outcome
    }

    /// A page's head: its title, and what `right` puts at its right end,
    /// from the end inwards; a line under it.
    fn head(ui: &mut Ui, title: &str, right: impl FnOnce(&mut Ui)) {
        let colors = theme::palette(ui.ctx());
        let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEAD), Sense::hover());
        let at = head.left_center() + vec2(EDGE, 0.0);
        let font = theme::font(16.0, SEMIBOLD);
        widgets::words_at(ui, at, Align2::LEFT_CENTER, title, font, colors.text);
        let within = egui::UiBuilder::new()
            .max_rect(head.shrink2(vec2(14.0, 0.0)))
            .layout(Layout::right_to_left(Align::Center));
        let mut inside = ui.new_child(within);
        inside.spacing_mut().item_spacing = vec2(6.0, 0.0);
        right(&mut inside);
        let line = Stroke::new(1.0, colors.divider);
        ui.painter().hline(head.x_range(), head.bottom() - 0.5, line);
    }

    /// Every shape there is to add: the person's own, the ones
    /// downloaded, and the ready ones by their groups.
    fn shapes_page(&mut self, ui: &mut Ui, settings: &mut Settings, source: &Source, outcome: &mut Outcome) {
        let said = words();
        let (mut to_catalog, mut add) = (false, false);
        let reading = self.is_reading();
        Self::head(ui, said.shapes, |ui| {
            if widgets::close_button(ui, said.cancel).clicked() {
                *outcome = Outcome::Close;
            }
            ui.add_space(6.0);
            if reading {
                // (Where the button was, while the files are read.)
                let (room, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                egui::Spinner::new()
                    .size(16.0)
                    .paint_at(ui, Rect::from_center_size(room.center(), Vec2::splat(16.0)));
            } else {
                add = widgets::icon_button(ui, Icon::New, said.add_a_shape, 28.0).clicked();
            }
            to_catalog = widgets::icon_button(ui, Icon::Download, said.get_shapes, 28.0).clicked();
        });
        if to_catalog {
            self.page = Page::Catalog;
            self.search.clear();
            self.load(source, ui.ctx());
        }
        if add && !crate::rehearsal::bars("a dialog") {
            let files = rfd::FileDialog::new()
                .add_filter(said.shape_files, &["svg", "png", "jpg", "jpeg"])
                .pick_files();
            if let Some(files) = files {
                self.read(files, ui.ctx());
            }
        }

        let (mut removed, mut removed_downloaded) = (None, None);
        egui::ScrollArea::vertical()
            .id_salt("shape-gallery")
            .auto_shrink(false)
            .show(ui, |ui| {
                let wide = ui.available_width() - 2.0 * EDGE;
                let mut first = true;
                let mut group =
                    |ui: &mut Ui, id: &str, title: &str, theirs: &[&ShapeItem], removed: &mut Option<String>| {
                        if theirs.is_empty() {
                            return;
                        }
                        ui.add_space(if std::mem::take(&mut first) { EDGE } else { GROUPS_APART });
                        let places = tiles(ui, title, theirs.len(), wide, TILE);
                        for (shape, rect) in theirs.iter().zip(places) {
                            if !ui.is_rect_visible(rect) {
                                continue;
                            }
                            let response = tile(ui, rect, Id::unique(("shape", id, &shape.id)), shape);
                            if response.clicked() {
                                *outcome = Outcome::Add((*shape).clone());
                            }
                            // One of the person's own, or one downloaded,
                            // can be deleted. (Not a ready one: `removed`
                            // is for the first two groups alone.)
                            if id == "own" || id == "downloaded" {
                                response.context_menu(|ui| {
                                    if ui.button(said.delete).clicked() {
                                        *removed = Some(shape.id.clone());
                                    }
                                });
                            }
                        }
                    };
                let own: Vec<&ShapeItem> = self.own.iter().collect();
                group(ui, "own", said.my_shapes, &own, &mut removed);
                let downloaded: Vec<&ShapeItem> = self.downloaded.iter().collect();
                group(
                    ui,
                    "downloaded",
                    said.downloaded_shapes,
                    &downloaded,
                    &mut removed_downloaded,
                );
                for (id, title) in shapes::groups() {
                    let theirs: Vec<&ShapeItem> = (shapes::ready().iter())
                        .filter(|shape| shape.group.as_deref() == Some(id))
                        .collect();
                    group(ui, id, &title, &theirs, &mut None);
                }
                ui.add_space(EDGE);
            });
        if let Some(shape) = removed {
            settings.remove_shape(&shape);
            self.gather(settings);
        }
        if let Some(shape) = removed_downloaded {
            settings.remove_downloaded(&shape);
            self.gather(settings);
        }
    }

    /// The catalog: its shapes by their groups, the new ones or all of
    /// them, and of those the ones searched for; what the app hasn't is
    /// downloaded with a press.
    fn catalog_page(&mut self, ui: &mut Ui, settings: &mut Settings, source: &Source) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let mut done = false;
        Self::head(ui, said.get_shapes, |ui| {
            ui.add_space(4.0);
            done = widgets::capsule(ui, said.done, true, true).clicked();
        });
        if done {
            self.page = Page::Shapes;
            return;
        }
        let room = ui.available_size();
        let (mut again, mut download) = (false, None);
        match &self.catalog {
            None | Some(Read::Asked(_)) => {
                said_in_the_middle(ui, room, |ui| {
                    ui.add(egui::Spinner::new().size(22.0));
                    ui.add_space(10.0);
                    widgets::quiet(ui, said.loading_shapes, 13.0);
                });
            }
            Some(Read::Failed) => {
                said_in_the_middle(ui, room, |ui| {
                    told(ui, said.couldnt_load_shapes, said.check_the_connection);
                    ui.add_space(14.0);
                    again = widgets::capsule(ui, said.try_again, true, true).clicked();
                });
            }
            Some(Read::Loaded(catalog, items)) => {
                // What's searched for, and which of them are shown.
                ui.add_space(14.0);
                let wide = ui.available_width() - 2.0 * EDGE;
                let choice = 236.0_f32.min(wide);
                let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
                let fields = egui::UiBuilder::new()
                    .max_rect(row.shrink2(vec2(EDGE, 0.0)))
                    .layout(Layout::left_to_right(Align::Center));
                let mut inside = ui.new_child(fields);
                inside.spacing_mut().item_spacing = Vec2::ZERO;
                let search = (wide - choice - 12.0).min(320.0);
                if search >= 120.0 {
                    let hint = said.search_shapes;
                    widgets::search_field(
                        &mut inside,
                        "shape-search",
                        &mut self.search,
                        hint,
                        search,
                        colors.window,
                    );
                }
                inside.add_space((inside.available_width() - choice).max(0.0));
                let choices = [said.new_shapes, said.all_shapes];
                widgets::segmented(&mut inside, "catalog-showing", &choices, &mut self.all, choice);
                ui.add_space(14.0);
                let line = Stroke::new(1.0, colors.divider);
                let under = ui.cursor().top();
                ui.painter().hline(row.x_range(), under - 0.5, line);

                let kept = |id: &str| {
                    if shapes::is_ready(id) {
                        Kept::InApp
                    } else if settings.downloaded_shapes.iter().any(|shape| shape.id == id) {
                        Kept::Downloaded
                    } else {
                        Kept::NotYet
                    }
                };
                let all = self.all == 1;
                let shown: Vec<(&ShapeItem, Kept)> = (items.iter())
                    .map(|shape| (shape, kept(&shape.id)))
                    .filter(|(shape, kept)| {
                        (all || *kept != Kept::InApp) && shapes::found_by(shape.title(), &self.search)
                    })
                    .collect();
                if shown.is_empty() {
                    let room = ui.available_size();
                    said_in_the_middle(ui, room, |ui| {
                        if self.search.trim().is_empty() {
                            told(ui, said.no_new_shapes, said.has_every_shape);
                        } else {
                            told(ui, said.no_shapes_found, said.try_another_word);
                        }
                    });
                    return;
                }
                egui::ScrollArea::vertical()
                    .id_salt("shape-catalog")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        let mut first = true;
                        for group in &catalog.groups {
                            let theirs: Vec<&(&ShapeItem, Kept)> = (shown.iter())
                                .filter(|(shape, _)| shape.group.as_deref() == Some(group.id.as_str()))
                                .collect();
                            if theirs.is_empty() {
                                continue;
                            }
                            ui.add_space(if std::mem::take(&mut first) { EDGE } else { GROUPS_APART });
                            let title = catalog::said_in(&group.title, shapes::language());
                            let places = tiles(ui, title, theirs.len(), wide, CATALOG_TILE);
                            for ((shape, kept), rect) in theirs.into_iter().zip(places) {
                                if ui.is_rect_visible(rect) && catalog_tile(ui, rect, shape, *kept) {
                                    download = Some(shape.id.clone());
                                }
                            }
                        }
                        ui.add_space(EDGE);
                    });
                if let Some(shape) = download.as_deref().and_then(|id| catalog.shape(id)) {
                    settings.download(DownloadedShape::of(shape));
                }
            }
        }
        if download.is_some() {
            self.gather(settings);
        }
        if again {
            self.load(source, ui.ctx());
        }
    }
}

/// Something said in the middle of the room there is, one thing under
/// another.
fn said_in_the_middle(ui: &mut Ui, room: Vec2, said: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(room, Layout::top_down(Align::Center), |ui| {
        ui.set_min_size(room);
        ui.add_space((room.y * 0.5 - 40.0).max(16.0));
        said(ui);
    });
}

/// What there is to tell in place of the shapes: in a few words, and
/// what to do about it under them.
fn told(ui: &mut Ui, title: &str, more: &str) {
    let colors = theme::palette(ui.ctx());
    ui.label(
        egui::RichText::new(title)
            .font(theme::font(15.0, SEMIBOLD))
            .color(colors.text),
    );
    ui.add_space(6.0);
    widgets::quiet(ui, more, 13.0);
}

/// A group of shapes: its title, and under it room for `count` tiles in
/// as many columns as fit `wide` across, none narrower than `least`.
/// Gives each tile's place.
fn tiles(ui: &mut Ui, title: &str, count: usize, wide: f32, least: Vec2) -> Vec<Rect> {
    let colors = theme::palette(ui.ctx());
    let (named, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
    let at = named.left_center() + vec2(EDGE, 0.0);
    let font = theme::font(15.0, SEMIBOLD);
    widgets::words_at(ui, at, Align2::LEFT_CENTER, title, font, colors.text);
    ui.add_space(12.0);
    let across = (((wide + TILES_APART) / (least.x + TILES_APART)).floor() as usize).max(1);
    let each = (wide - (across - 1) as f32 * TILES_APART) / across as f32;
    let rows = count.div_ceil(across);
    let tall = rows as f32 * least.y + rows.saturating_sub(1) as f32 * TILES_APART;
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
    (0..count)
        .map(|place| {
            let (row, column) = (place / across, place % across);
            let from = vec2(
                EDGE + column as f32 * (each + TILES_APART),
                row as f32 * (least.y + TILES_APART),
            );
            Rect::from_min_size(area.min + from, vec2(each, least.y))
        })
        .collect()
}

/// A tile's card, with its edge by what the pointer is doing to it.
fn card(ui: &Ui, rect: Rect, response: &Response) {
    let colors = theme::palette(ui.ctx());
    let corners = CornerRadius::same(theme::TILE as u8);
    ui.painter().rect_filled(rect, corners, colors.card);
    let edge = if response.is_pointer_button_down_on() || response.has_focus() {
        Stroke::new(2.0, colors.accent)
    } else if response.hovered() {
        Stroke::new(1.5, faded(colors.accent, 0.6))
    } else {
        Stroke::NONE
    };
    ui.painter().rect_stroke(rect, corners, edge, StrokeKind::Inside);
}

/// A shape in the gallery: its picture on a card, its name under it.
fn tile(ui: &mut Ui, rect: Rect, id: Id, shape: &ShapeItem) -> Response {
    let colors = theme::palette(ui.ctx());
    let response = ui.interact(rect, id, Sense::click());
    let title = shape.title();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
    card(ui, rect, &response);
    let picture = Rect::from_min_size(
        pos2(rect.center().x - LARGE / 2.0, rect.top() + 16.0),
        Vec2::splat(LARGE),
    );
    shapes::paint(ui.painter(), shape, picture, colors.accent);
    let room = Rect::from_min_max(
        pos2(rect.left() + 6.0, picture.bottom() + 8.0),
        pos2(rect.right() - 6.0, picture.bottom() + 26.0),
    );
    named(ui, room, title, 13.0, colors.text);
    response
}

/// A shape in the catalog: its picture and name, and whether the app
/// has it, has downloaded it, or it's there to download. True when one
/// to download is pressed.
fn catalog_tile(ui: &mut Ui, rect: Rect, shape: &ShapeItem, kept: Kept) -> bool {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let to_get = kept == Kept::NotYet;
    let sense = if to_get { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, Id::unique(("catalog-shape", &shape.id)), sense);
    let (icon, state, ink) = match kept {
        Kept::InApp => (Icon::Check, said.in_the_app, colors.text_secondary),
        Kept::Downloaded => (Icon::CheckCircle, said.downloaded, colors.accent),
        Kept::NotYet => (Icon::Download, said.download, colors.accent),
    };
    let title = shape.title();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, to_get, format!("{title}, {state}")));
    if to_get {
        card(ui, rect, &response);
    } else {
        let corners = CornerRadius::same(theme::TILE as u8);
        ui.painter().rect_filled(rect, corners, colors.card);
    }
    let picture = Rect::from_min_size(
        pos2(rect.center().x - LARGE / 2.0, rect.top() + 14.0),
        Vec2::splat(LARGE),
    );
    // (Fainter, what the app has already.)
    let share = if kept == Kept::InApp { 0.55 } else { 1.0 };
    shapes::paint(ui.painter(), shape, picture, faded(colors.accent, share));
    let room = Rect::from_min_max(
        pos2(rect.left() + 6.0, picture.bottom() + 10.0),
        pos2(rect.right() - 6.0, picture.bottom() + 28.0),
    );
    named(ui, room, title, 13.0, colors.text);
    // Under its name: a mark, and what it is to the app.
    let font = if to_get {
        theme::font(12.0, SEMIBOLD)
    } else {
        theme::regular(12.0)
    };
    let words = (ui.painter()).layout_no_wrap(state.to_string(), font, ink);
    let left = rect.center().x - (13.0 + 4.0 + words.size().x) / 2.0;
    let middle = room.bottom() + 10.0 + 8.0;
    let mark = Rect::from_min_size(pos2(left, middle - 6.5), Vec2::splat(13.0));
    icons::paint(ui.painter(), icon, mark, ink);
    let at = pos2(left + 17.0, middle - words.size().y / 2.0);
    ui.painter().galley(at, words, ink);
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_popover_is_as_tall_as_its_parts() {
        let mut picker = ShapePicker::default();
        // Sixteen usual shapes in four rows; with the ones added lately,
        // their name, their row and a line more.
        assert_eq!(ShapePicker::usual_tall(), 4.0 * 76.0 + 3.0 * 6.0);
        assert_eq!(picker.tall(), 441.0);
        picker.recent = vec![shapes::usual()[0].clone()];
        assert_eq!(picker.tall(), 441.0 + 121.0);
    }

    #[test]
    fn a_catalog_that_couldnt_be_read_is_said_to_have_failed() {
        assert!(matches!(ShapeGallery::read_as(None), Read::Failed));
        let read = ShapeGallery::read_as(Some(Catalog::default()));
        assert!(matches!(read, Read::Loaded(_, items) if items.is_empty()));
    }
}
