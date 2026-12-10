//! A picture's file opened, to be sewn as a photo: how it will look in
//! thread beside what there is to set of it. How wide it is, which way
//! its rows run and how close they are, its contrast, the cloth it's
//! for and whether its background is sewn. Placed, it's a design of its
//! own with the photo in the middle of the hoop, to move and size, and
//! to set otherwise in the panel of stitches.

use crate::document;
use crate::gallery;
use crate::references;
use crate::stitch::{
    FLASH_SPACINGS, PHOTO_STYLES, degrees, note, percent, pick_row, reef_line, slider_row, toggle_row,
};
use crate::theme::{self, BOLD, MEDIUM};
use crate::unit::Unit;
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::{Path as Outline, Point, Rect as Frame};
use broidy_engine::model::{Color, Design, FlashRows, ObjectId, PhotoStitch, PhotoStyle, ReefLine, Stitch};
use broidy_engine::plan;
use broidy_engine::raster::{self, Raster};
use broidy_engine::stitch::photo::reef;
use eframe::egui::{
    self, Align, Color32, ColorImage, CornerRadius, Key, Layout, Modifiers, Rect, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// How wide the picture's side of the window is, how tall the picture
/// in it, and how wide the side of what there is to set.
const PICTURE: Vec2 = vec2(340.0, 340.0);
const SETTINGS: f32 = 300.0;
const BETWEEN: f32 = 24.0;
/// The room left round the photo in its picture.
const AROUND: f32 = 14.0;
/// No more pixels a side than this are kept of the picture itself, to
/// show beside its stitches.
const ORIGINAL: usize = 1024;
/// The cloth a photo is shown on, and the one its design is given
/// where it's sewn for dark cloth (a light thread wouldn't show on a
/// light one).
const LIGHT_CLOTH: Color32 = theme::hex(0xFBF9F4);
const DARK_CLOTH: Color = Color::rgb(0x1c, 0x1c, 0x1f);

/// Whether a file is a picture, by its name: one of the kinds the
/// engine reads.
pub fn is_picture(file: &Path) -> bool {
    (file.extension())
        .map(|ending| ending.to_string_lossy().to_lowercase())
        .is_some_and(|ending| raster::FILE_EXTENSIONS.contains(&ending.as_str()))
}

/// What was answered in the window.
pub(crate) enum Answer {
    Cancel,
    /// The file isn't a picture that can be read, and why.
    Refused(String),
    /// A design with the photo in it, as it was set, and the photo.
    Place(Box<Design>, ObjectId),
}

/// All that what's sewn depends on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Asked {
    width: f64,
    /// Sewn as Reef's one wandering line, not as Flash's rows.
    reef: bool,
    /// Flash's: which way its rows run, and how far apart they are.
    angle: f64,
    spacing: f64,
    /// Reef's: how its line goes, how far apart its loops are where the
    /// photo is darkest, and how its features stand out. (Each style
    /// keeps its own while the other is tried.)
    winding: f64,
    loops: f64,
    detail: f64,
    contrast: f64,
    dark: bool,
    /// How much of it is taken for background and left bare, where
    /// that's asked.
    background: Option<f64>,
}

/// A picture's file as it was read: a new design with the photo in it,
/// how tall the picture is for its width, and the picture itself.
struct Read {
    design: Design,
    photo: ObjectId,
    aspect: f64,
    original: ColorImage,
}

/// One way of sewing the photo to show: as it's asked for, in a
/// picture so many pixels across and down.
type Wanted = (Asked, [u32; 2]);

/// What comes back of one sewn off to one side: its thread as a
/// picture, and how many stitches it took.
type Sewing = (Wanted, Receiver<(Option<ColorImage>, usize)>);

/// The photo sewn one way: its thread as a picture, and how many
/// stitches it took.
struct Sewn {
    of: Wanted,
    picture: Option<TextureHandle>,
    stitches: usize,
}

/// What's kept once the file is read.
struct Ready {
    design: Design,
    photo: ObjectId,
    aspect: f64,
    original: TextureHandle,
    asked: Asked,
    /// How tolerant the background's removal was when it was last on.
    tolerance: f64,
    sewn: Option<Sewn>,
    /// One being sewn, off to one side.
    sewing: Option<Sewing>,
    shows_original: bool,
    /// How many pixels its picture was last shown in, across and down.
    pixels: [u32; 2],
}

/// The window, and what it keeps while it's open.
pub(crate) struct Converter {
    file: PathBuf,
    /// The file being read, off to one side.
    reading: Option<Receiver<Result<Read, String>>>,
    ready: Option<Ready>,
}

fn stem(file: &Path) -> String {
    (file.file_stem()).map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
}

/// Reads a picture's file into a new design called as the file is: the
/// photo in the middle of the hoop, as wide as one first comes.
fn read(file: &Path) -> Result<Read, String> {
    let bytes = std::fs::read(file).map_err(|why| why.to_string())?;
    let raster = Raster::decode(&bytes).map_err(|why| why.to_string())?;
    let original = references::scaled(&raster, ORIGINAL);
    let aspect = f64::from(raster.height().max(1)) / f64::from(raster.width().max(1));
    drop(raster);
    let name = stem(file);
    let mut design = Design::new(name.clone());
    let width = design.hoop.photo_width(aspect);
    let photo = (design.add_photo(name, bytes, width)).map_err(|why| why.to_string())?;
    Ok(Read {
        design,
        photo,
        aspect,
        original,
    })
}

/// Sets the photo in its design as it's asked for: its frame that wide
/// about the middle of the hoop, its rows, its contrast, its cloth (and
/// the design's with it) and its background.
fn set(design: &mut Design, photo: ObjectId, aspect: f64, asked: &Asked) {
    design.view.cloth = asked.dark.then_some(DARK_CLOTH);
    let Some(object) = design.object_mut(photo) else {
        return;
    };
    object.path = Outline::rect(Frame::centered(Point::ZERO, asked.width, asked.width * aspect));
    object.set_photo_cloth(asked.dark);
    if let Stitch::Photo(stitch) = &mut object.stitch {
        stitch.style = if asked.reef {
            PhotoStyle::Reef(ReefLine {
                spacing: asked.loops,
                winding: asked.winding,
                detail: asked.detail,
                ..ReefLine::default()
            })
        } else {
            PhotoStyle::Flash(FlashRows {
                angle: asked.angle,
                spacing: asked.spacing,
                ..FlashRows::default()
            })
        };
        (stitch.contrast, stitch.background) = (asked.contrast, asked.background);
    }
}

impl Ready {
    fn of(ctx: &egui::Context, read: Read) -> Ready {
        let (width, _) = match read.design.object(read.photo) {
            Some(object) => {
                let bounds = object.bounds();
                (bounds.width(), bounds.height())
            }
            None => (read.design.hoop.photo_width(read.aspect), 0.0),
        };
        let (rows, line) = (FlashRows::default(), ReefLine::default());
        Ready {
            original: ctx.load_texture("photo-original", read.original, TextureOptions::LINEAR),
            design: read.design,
            photo: read.photo,
            aspect: read.aspect,
            asked: Asked {
                width,
                reef: false,
                angle: rows.angle,
                spacing: rows.spacing,
                winding: line.winding,
                loops: line.spacing,
                detail: line.detail,
                contrast: 0.0,
                dark: false,
                background: None,
            },
            tolerance: PhotoStitch::BACKGROUND_TOLERANCE,
            sewn: None,
            sewing: None,
            shows_original: false,
            pixels: [0; 2],
        }
    }

    /// Has the photo sewn again where it's set otherwise than the one
    /// last sewn, or is shown another size: off to one side, one at a
    /// time, where it doesn't hold the window up.
    fn sew(&mut self, ctx: &egui::Context, pixels: [u32; 2]) {
        self.pixels = pixels;
        if let Some((of, found)) = &self.sewing {
            match found.try_recv() {
                Ok((picture, stitches)) => {
                    let picture = picture.map(|image| ctx.load_texture("photo-sewn", image, TextureOptions::LINEAR));
                    self.sewn = Some(Sewn {
                        of: *of,
                        picture,
                        stitches,
                    });
                    self.sewing = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.sewing = None,
            }
        }
        let wanted = (self.asked, pixels);
        let sewn = self.sewn.as_ref().is_some_and(|sewn| sewn.of == wanted);
        if sewn || self.sewing.is_some() {
            return;
        }
        let design = self.design.clone();
        let (width, height) = (self.asked.width, self.asked.width * self.aspect);
        let (sent, sewing) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let sewn = plan::plan(&design);
            let threads = document::threads(&sewn);
            let around = 2.0 * AROUND * ctx.pixels_per_point();
            let room = (
                (pixels[0] as f32 - around).max(1.0),
                (pixels[1] as f32 - around).max(1.0),
            );
            let scale = (room.0 / width.max(1.0) as f32).min(room.1 / height.max(1.0) as f32);
            let picture = gallery::drawn(&threads, (0.0, 0.0), scale, (pixels[0], pixels[1]));
            let _ = sent.send((picture, sewn.stitch_count()));
            ctx.request_repaint();
        });
        self.sewing = Some((wanted, sewing));
    }
}

impl Converter {
    /// The window for a picture's file. (The file is read once the
    /// window is first shown.)
    pub(crate) fn of(file: &Path) -> Converter {
        Converter {
            file: file.to_path_buf(),
            reading: None,
            ready: None,
        }
    }

    /// How many stitches the photo takes, once it's been sewn the way
    /// it's set now and its picture is the one shown.
    pub(crate) fn stitches(&self) -> Option<usize> {
        let ready = self.ready.as_ref()?;
        let sewn = ready.sewn.as_ref()?;
        (sewn.of == (ready.asked, ready.pixels)).then_some(sewn.stitches)
    }

    /// The file it's of.
    pub(crate) fn file(&self) -> &Path {
        &self.file
    }

    /// Takes the file in once it's read. What couldn't be read is said.
    fn take_in(&mut self, ctx: &egui::Context) -> Option<Answer> {
        if self.ready.is_some() {
            return None;
        }
        let Some(reading) = &self.reading else {
            let (sent, reading) = mpsc::channel();
            let (file, ctx) = (self.file.clone(), ctx.clone());
            std::thread::spawn(move || {
                // (A file that trips the reader up is one that couldn't
                // be read.)
                let read =
                    std::panic::catch_unwind(|| read(&file)).unwrap_or_else(|_| Err(words().unreadable.to_lowercase()));
                let _ = sent.send(read);
                ctx.request_repaint();
            });
            self.reading = Some(reading);
            return None;
        };
        match reading.try_recv() {
            Ok(Ok(read)) => {
                self.ready = Some(Ready::of(ctx, read));
                None
            }
            Ok(Err(why)) => Some(Answer::Refused(why)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Answer::Refused(words().unreadable.to_lowercase())),
        }
    }

    /// Shows the window over the app's, until it's answered.
    pub(crate) fn show(&mut self, ctx: &egui::Context, unit: Unit) -> Option<Answer> {
        if let Some(refused) = self.take_in(ctx) {
            return Some(refused);
        }
        let said = words();
        let colors = theme::palette(ctx);
        let scale = ctx.pixels_per_point();
        let pixels = [(PICTURE.x * scale).round() as u32, (PICTURE.y * scale).round() as u32];
        if let Some(ready) = &mut self.ready {
            ready.sew(ctx, pixels);
        }
        // (As sewn the way it's set: while it's sewn another way, the
        // last one stands.)
        let stitches = (self.ready.as_ref())
            .and_then(|ready| ready.sewn.as_ref())
            .map(|sewn| sewn.stitches);
        let can_place = self.ready.is_some() && stitches != Some(0);
        let name = self.file.file_name().map(|name| name.to_string_lossy().into_owned());
        let mut answer = None;
        let shown = egui::Modal::new(egui::Id::unique("photo"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(theme::TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(PICTURE.x + BETWEEN + SETTINGS);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                ui.horizontal(|ui| {
                    let title = egui::RichText::new(said.photo)
                        .font(theme::font(16.0, BOLD))
                        .color(colors.text);
                    ui.add(egui::Label::new(title).selectable(false));
                    ui.add_space(8.0);
                    widgets::quiet(ui, name.unwrap_or_default(), 12.0);
                });
                ui.add_space(12.0);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(PICTURE.x);
                        self.picture(ui, unit, stitches);
                    });
                    ui.add_space(BETWEEN);
                    ui.vertical(|ui| {
                        ui.set_width(SETTINGS);
                        match &mut self.ready {
                            Some(ready) => ready.settings(ui, unit),
                            None => {
                                widgets::quiet(ui, said.reading_picture, 12.5);
                            }
                        }
                    });
                });
                ui.add_space(16.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if widgets::capsule(ui, said.place, true, can_place).clicked() {
                        answer = Some(true);
                    }
                    if widgets::capsule(ui, said.cancel, false, true).clicked() {
                        answer = Some(false);
                    }
                });
            });
        let pressed = |key: Key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        if pressed(Key::Escape) || shown.should_close() {
            answer = Some(false);
        } else if pressed(Key::Enter) && can_place {
            answer = Some(true);
        }
        match (answer?, &mut self.ready) {
            (true, Some(ready)) => {
                // (As it's set now, whatever was last sewn for its picture.)
                set(&mut ready.design, ready.photo, ready.aspect, &ready.asked);
                Some(Answer::Place(Box::new(ready.design.clone()), ready.photo))
            }
            _ => Some(Answer::Cancel),
        }
    }

    /// The photo as it's sewn, on its cloth, or the picture it's sewn
    /// from; under it, which of the two is shown, and how many stitches
    /// it takes and how large it is.
    fn picture(&mut self, ui: &mut Ui, unit: Unit, stitches: Option<usize>) {
        let said = words();
        let colors = theme::palette(ui.ctx());
        let (rect, response) = ui.allocate_exact_size(PICTURE, Sense::hover());
        let ready = self.ready.as_mut();
        let shows_original = ready.as_ref().is_some_and(|ready| ready.shows_original);
        let label = if shows_original { said.original } else { said.stitched };
        response.widget_info(move || WidgetInfo::labeled(egui::Role::Image, true, label));
        let corners = CornerRadius::same(14);
        let dark = ready.as_ref().is_some_and(|ready| ready.asked.dark);
        let cloth = match (shows_original, dark) {
            (true, _) => colors.quiet_fill(),
            (false, true) => Color32::from_rgb(DARK_CLOTH.r, DARK_CLOTH.g, DARK_CLOTH.b),
            (false, false) => LIGHT_CLOTH,
        };
        ui.painter().rect_filled(rect, corners, cloth);
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        match &ready {
            Some(ready) if shows_original => {
                let room = rect.shrink(AROUND);
                let size = ready.original.size_vec2();
                let fit = (room.width() / size.x.max(1.0)).min(room.height() / size.y.max(1.0));
                let at = Rect::from_center_size(room.center(), size * fit);
                ui.painter().image(ready.original.id(), at, whole, Color32::WHITE);
            }
            Some(ready) => {
                if let Some(picture) = ready.sewn.as_ref().and_then(|sewn| sewn.picture.as_ref()) {
                    ui.painter().image(picture.id(), rect, whole, Color32::WHITE);
                }
            }
            None => {}
        }
        let edge = Stroke::new(1.0, theme::faded(colors.text, 0.10));
        ui.painter().rect_stroke(rect, corners, edge, StrokeKind::Inside);

        ui.add_space(10.0);
        let Some(ready) = ready else {
            return;
        };
        let shown = [said.stitched, said.original];
        let mut chosen = usize::from(ready.shows_original);
        if widgets::segmented(ui, said.preview, &shown, &mut chosen, PICTURE.x) {
            ready.shows_original = chosen == 1;
        }
        ui.add_space(10.0);
        let (told, ink) = match stitches {
            Some(0) => (said.nothing_of_photo.to_string(), colors.error),
            Some(stitches) => {
                let size = said.size(ready.asked.width, ready.asked.width * ready.aspect, unit);
                (format!("{} · {size}", said.stitches(stitches)), colors.text_secondary)
            }
            None => (String::new(), colors.text_secondary),
        };
        let (line, _) = ui.allocate_exact_size(vec2(PICTURE.x, 18.0), Sense::hover());
        let told = egui::RichText::new(told).font(theme::font(13.0, MEDIUM)).color(ink);
        ui.put(line, egui::Label::new(told).selectable(false));
    }
}

impl Ready {
    /// What there is to set of the photo: each change is sewn again.
    fn settings(&mut self, ui: &mut Ui, unit: Unit) {
        let said = words();
        let asked = &mut self.asked;
        let (least, most) = self.design.hoop.photo_widths(self.aspect);
        let shown = said.setting(asked.width, 1, unit);
        if let Some(width) = slider_row(ui, said.width, asked.width, least..=most, 0.5, &shown) {
            asked.width = width;
        }
        // The way it's sewn, then what there is to set of that way.
        if let Some(style) = pick_row(ui, said.style, &PHOTO_STYLES, usize::from(asked.reef)) {
            asked.reef = style == 1;
        }
        if asked.reef {
            let lines = [said.coral, said.maze];
            if let Some(line) = pick_row(ui, said.line, &lines, reef_line(asked.winding)) {
                asked.winding = if line == 1 { ReefLine::MAZE } else { ReefLine::CORAL };
            }
            let shown = said.setting(asked.loops, 2, unit);
            if let Some(loops) = slider_row(ui, said.spacing, asked.loops, reef::SPACING, 0.05, &shown) {
                asked.loops = loops;
            }
            let shown = said.figure(asked.detail, 1);
            if let Some(detail) = slider_row(ui, said.detail, asked.detail, reef::DETAIL, 0.1, &shown) {
                asked.detail = detail;
            }
        } else {
            if let Some(angle) = slider_row(ui, said.angle, asked.angle, -90.0..=90.0, 1.0, &degrees(asked.angle)) {
                asked.angle = angle;
            }
            let (shown, spacings) = (
                said.setting(asked.spacing, 2, unit),
                FLASH_SPACINGS.0..=FLASH_SPACINGS.1,
            );
            if let Some(spacing) = slider_row(ui, said.spacing, asked.spacing, spacings, 0.05, &shown) {
                asked.spacing = spacing;
            }
        }
        let shown = said.figure(asked.contrast, 0);
        if let Some(contrast) = slider_row(ui, said.contrast, asked.contrast, -100.0..=100.0, 1.0, &shown) {
            asked.contrast = contrast;
        }
        let cloths = [said.light, said.dark];
        if let Some(dark) = pick_row(ui, said.cloth, &cloths, usize::from(asked.dark)) {
            asked.dark = dark == 1;
        }
        // (Turned on again, it's as tolerant as it was when it was last on.)
        if let Some(bare) = toggle_row(ui, said.remove_background, "", asked.background.is_some()) {
            asked.background = bare.then_some(self.tolerance);
        }
        if let Some(tolerance) = asked.background {
            let share = tolerance * 100.0;
            if let Some(share) = slider_row(ui, said.tolerance, share, 0.0..=100.0, 1.0, &percent(share)) {
                asked.background = Some(share / 100.0);
                self.tolerance = share / 100.0;
            }
        }
        ui.add_space(4.0);
        note(
            ui,
            if self.asked.reef {
                said.reef_note
            } else {
                said.photo_note
            },
        );
        set(&mut self.design, self.photo, self.aspect, &self.asked);
    }
}

#[cfg(test)]
pub(crate) mod testing {
    /// A picture's file (a BMP): dark down its left half, light down
    /// its right.
    pub(crate) fn halves(across: u32, down: u32) -> Vec<u8> {
        let row = (across as usize * 3).div_ceil(4) * 4;
        let mut file = b"BM".to_vec();
        file.extend_from_slice(&((54 + row * down as usize) as u32).to_le_bytes());
        file.extend_from_slice(&[0; 4]);
        file.extend_from_slice(&54u32.to_le_bytes());
        file.extend_from_slice(&40u32.to_le_bytes());
        file.extend_from_slice(&(across as i32).to_le_bytes());
        file.extend_from_slice(&(down as i32).to_le_bytes());
        file.extend_from_slice(&1u16.to_le_bytes());
        file.extend_from_slice(&24u16.to_le_bytes());
        file.extend_from_slice(&[0; 24]);
        for _ in 0..down {
            for x in 0..across {
                file.extend_from_slice(&[if x < across / 2 { 10 } else { 240 }; 3]);
            }
            file.resize(file.len() + row - across as usize * 3, 0);
        }
        file
    }
}

#[cfg(test)]
mod tests {
    use super::testing::halves;
    use super::*;

    #[test]
    fn a_picture_is_told_by_how_its_files_name_ends() {
        for name in ["cat.png", "Cat.JPG", "a.b.jpeg", "/x/y/z.bmp", "moving.gif"] {
            assert!(is_picture(Path::new(name)), "{name}");
        }
        for name in ["cat.pes", "cat.svg", "png", "cat.png.txt", "cat.webp", "cat"] {
            assert!(!is_picture(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn a_photo_is_set_as_its_asked_for_in_its_design() {
        let folder = std::env::temp_dir().join(format!("broidy-photo-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("stripes.bmp");
        std::fs::write(&file, halves(64, 32)).unwrap();

        let Read {
            mut design,
            photo,
            aspect,
            original,
        } = read(&file).unwrap();
        assert_eq!(
            (design.name.as_str(), aspect, original.size),
            ("stripes", 0.5, [64, 32])
        );
        // Four fifths of the hoop across, about its middle.
        let bounds = design.object(photo).unwrap().bounds();
        assert_eq!((bounds.width(), bounds.height()), (80.0, 40.0));
        assert_eq!(bounds.center(), Point::ZERO);

        let asked = Asked {
            width: 60.0,
            reef: false,
            angle: 30.0,
            spacing: 2.0,
            winding: ReefLine::MAZE,
            loops: 1.2,
            detail: 1.5,
            contrast: 25.0,
            dark: true,
            background: Some(0.4),
        };
        set(&mut design, photo, aspect, &asked);
        let object = design.object(photo).unwrap();
        assert_eq!((object.bounds().width(), object.bounds().height()), (60.0, 30.0));
        assert_eq!(object.thread, PhotoStitch::LIGHT_THREAD);
        assert_eq!(design.view.cloth, Some(DARK_CLOTH));
        let Stitch::Photo(stitch) = &object.stitch else {
            panic!("a photo is sewn as one");
        };
        let PhotoStyle::Flash(rows) = &stitch.style else {
            panic!("in rows");
        };
        assert_eq!((rows.angle, rows.spacing), (30.0, 2.0));
        assert_eq!(
            (stitch.contrast, stitch.dark_cloth, stitch.background),
            (25.0, true, Some(0.4))
        );
        let rows = plan::plan(&design).stitch_count();
        assert!(rows > 0);

        // As Reef it's one wandering line, set as Reef was asked for,
        // with the same contrast, cloth and background; and as Flash
        // again its rows are as they were.
        set(&mut design, photo, aspect, &Asked { reef: true, ..asked });
        let Stitch::Photo(stitch) = &design.object(photo).unwrap().stitch else {
            panic!("a photo is sewn as one");
        };
        let PhotoStyle::Reef(line) = &stitch.style else {
            panic!("as a line");
        };
        assert_eq!((line.winding, line.spacing, line.detail), (ReefLine::MAZE, 1.2, 1.5));
        assert_eq!(
            (stitch.contrast, stitch.dark_cloth, stitch.background),
            (25.0, true, Some(0.4))
        );
        // (With its background kept: what's left of two halves without
        // it has no light for a light thread to sew.)
        let whole = Asked {
            reef: true,
            background: None,
            ..asked
        };
        set(&mut design, photo, aspect, &whole);
        let line = plan::plan(&design).stitch_count();
        assert!(line > 0 && line != rows, "{line} as a line, {rows} in rows");
        set(&mut design, photo, aspect, &asked);
        assert_eq!(plan::plan(&design).stitch_count(), rows);

        // Back on light cloth, the design's cloth is the app's own again.
        set(&mut design, photo, aspect, &Asked { dark: false, ..asked });
        assert_eq!(design.view.cloth, None);
        assert_eq!(design.object(photo).unwrap().thread, PhotoStitch::DARK_THREAD);

        // What isn't a picture is refused, whatever its name says.
        std::fs::write(folder.join("not.png"), "not a picture").unwrap();
        assert!(read(&folder.join("not.png")).is_err());
        assert!(read(&folder.join("missing.png")).is_err());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
