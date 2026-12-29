//! A picture's file opened, to be sewn as a photo or made shapes or
//! lines to sew: how it will look in thread beside what there is to set
//! of it. As a photo, how wide it is, which way its rows run and how
//! close they are, its contrast, the cloth it's for and whether its
//! background is sewn; as shapes, how wide, in how many threads, how
//! small a shape is kept, how much of its grain is smoothed out,
//! whether what's thin is sewn as lines, whether its background is left
//! bare, and its colors' hue, saturation and brightness; as lines, how
//! wide, whether they're its drawn strokes or the borders between its
//! colors, how dark a stroke is or how faint a border, the shortest
//! line kept, how smooth they are, how they're sewn and in which
//! thread, and whether its background is left bare. Each way, the part
//! of it that's kept, cropped on the picture itself. Placed, it's a
//! design of its own with the photo (of that part), or the shapes, or
//! the lines, in the middle of the hoop, to move and size, and to set
//! otherwise in the panel of stitches.

use crate::document;
use crate::gallery;
use crate::install::Progress;
use crate::references;
use crate::settings::Settings;
use crate::stitch::{
    FLASH_SPACINGS, PHOTO_STYLES, beside, degrees, note, percent, pick_row, reef_line, slider_row, titled, toggle_row,
};
use crate::subject::{Lost, Means};
use crate::theme::{self, BOLD, MEDIUM};
use crate::thread_picker::{Answered, Chosen, NewColor, ThreadPicker};
use crate::threads::{self, Thread};
use crate::tools::Asked as Wish;
use crate::unit::Unit;
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::{Path as Outline, Point, Rect as Frame, Transform};
use broidy_engine::model::{
    Color, Design, FlashRows, LineSource, LineStitch, LineTrace, ObjectId, PhotoStitch, PhotoStyle, ReefLine, Stitch,
    Trace, trace, trace_lines,
};
use broidy_engine::plan;
use broidy_engine::raster::{self, Raster};
use broidy_engine::stitch::photo::reef;
use eframe::egui::{
    self, Align, Color32, ColorImage, CornerRadius, CursorIcon, Key, Layout, Modifiers, Pos2, Rect, Response, Sense,
    Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use std::borrow::Cow;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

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
/// No more pixels a side than this are kept of it to make shapes of:
/// more than the widest hoop has a use for (the engine looks no finer
/// than a needle sews).
const TRACED: usize = 4096;
/// How far across the smallest shape kept can be set, and how wide
/// what's sewn as a line: mm.
const SMALLEST: (f64, f64) = (0.5, 5.0);
const WIDEST_LINE: (f64, f64) = (1.0, 4.0);
/// How far across the grain smoothed out of a picture made shapes can
/// be, mm (none, to begin with).
const SMOOTHING: (f64, f64) = (0.0, 2.0);
/// Of a picture made lines: how short the shortest line kept can be
/// set, how long a stitch of a running or bean stitch, and how wide a
/// satin: mm.
const SHORTEST_LINE: (f64, f64) = (0.5, 10.0);
const LINE_STITCH: (f64, f64) = (1.0, 5.0);
const LINE_SATIN: (f64, f64) = (1.0, 6.0);
/// A thread's dab, across, in the row that chooses the lines' thread.
const DAB: f32 = 30.0;
/// The frame round the part of the picture that's kept: how near one of
/// its corners or sides a press takes hold of it, how large its handles
/// are, and how much what's outside it is darkened.
const GRIP: f32 = 9.0;
const HANDLE: f32 = 8.0;
const OUTSIDE: Color32 = Color32::from_black_alpha(140);
/// The least a part of the picture can be, either way: a share of it, or
/// so many of its pixels, whichever's more.
const LEAST_SHARE: f64 = 0.02;
const LEAST_PIXELS: f64 = 8.0;
/// The cloth a photo is shown on, and the one its design is given
/// where it's sewn for dark cloth (a light thread wouldn't show on a
/// light one).
const LIGHT_CLOTH: Color32 = theme::hex(0xFBF9F4);
const DARK_CLOTH: Color = Color::rgb(0x1c, 0x1c, 0x1f);
/// No more pixels a side than this are kept of the picture cut out to
/// its subject, to sew as a photo: more than a photo is looked at (a
/// million cells at most), and a file of a few megabytes in its design.
const CUT_PHOTO: u32 = 1536;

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
    /// A design with the photo in it, as it was set, and the photo; or
    /// with the shapes it was made, and them.
    Place(Box<Design>, Vec<ObjectId>),
}

/// The part of the picture that's kept, to be sewn or made shapes: how
/// far across and down its edges are, each a share of the picture's
/// width or height.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Crop {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Crop {
    const WHOLE: Crop = Crop {
        left: 0.0,
        top: 0.0,
        right: 1.0,
        bottom: 1.0,
    };

    /// The part in the pixels of a picture `across` × `down`: where its
    /// top left is, and how many it has across and down (one at least).
    fn pixels(&self, across: u32, down: u32) -> [u32; 4] {
        let (across, down) = (across.max(1), down.max(1));
        let edge = |share: f64, of: u32| (share * f64::from(of)).round().clamp(0.0, f64::from(of)) as u32;
        let (left, top) = (
            edge(self.left, across).min(across - 1),
            edge(self.top, down).min(down - 1),
        );
        let (right, bottom) = (edge(self.right, across), edge(self.bottom, down));
        [
            left,
            top,
            right.saturating_sub(left).max(1),
            bottom.saturating_sub(top).max(1),
        ]
    }

    /// Where the part lies in `at`, where all the picture is shown.
    fn within(&self, at: Rect) -> Rect {
        let spot = |x: f64, y: f64| at.min + vec2(x as f32 * at.width(), y as f32 * at.height());
        Rect::from_min_max(spot(self.left, self.top), spot(self.right, self.bottom))
    }
}

/// What a press on the picture itself holds of the frame round the part
/// that's kept.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Grip {
    /// A corner or a side: which of the part's edges (its left, top,
    /// right and bottom) go where the pointer goes.
    Edges([bool; 4]),
    /// All of it, moved as it is.
    Inside,
    /// A new part, drawn out from where it was pressed.
    New,
}

impl Grip {
    /// What's held of `frame` by a press at `at`: a corner, else a side,
    /// within [`GRIP`] of it; else all of it, from inside it; else a new
    /// one.
    fn at(frame: Rect, at: Pos2) -> Grip {
        let near = |x: f32, y: f32| (at - pos2(x, y)).length() <= GRIP;
        for (left, top) in [(true, true), (false, true), (false, false), (true, false)] {
            let x = if left { frame.left() } else { frame.right() };
            let y = if top { frame.top() } else { frame.bottom() };
            if near(x, y) {
                return Grip::Edges([left, top, !left, !top]);
            }
        }
        let (across, down) = (frame.x_range().expand(GRIP), frame.y_range().expand(GRIP));
        let sides = [
            down.contains(at.y) && (at.x - frame.left()).abs() <= GRIP,
            across.contains(at.x) && (at.y - frame.top()).abs() <= GRIP,
            down.contains(at.y) && (at.x - frame.right()).abs() <= GRIP,
            across.contains(at.x) && (at.y - frame.bottom()).abs() <= GRIP,
        ];
        if let Some(side) = sides.iter().position(|near| *near) {
            let mut edges = [false; 4];
            edges[side] = true;
            return Grip::Edges(edges);
        }
        if frame.contains(at) { Grip::Inside } else { Grip::New }
    }

    /// The pointer over what it would hold.
    fn pointer(self, held: bool) -> CursorIcon {
        match self {
            Grip::Edges([true, true, _, _] | [_, _, true, true]) => CursorIcon::ResizeNwSe,
            Grip::Edges([true, _, _, true] | [_, true, true, _]) => CursorIcon::ResizeNeSw,
            Grip::Edges([true, false, false, false] | [false, false, true, false]) => CursorIcon::ResizeHorizontal,
            Grip::Edges(_) => CursorIcon::ResizeVertical,
            Grip::Inside if held => CursorIcon::Grabbing,
            Grip::Inside => CursorIcon::Grab,
            Grip::New => CursorIcon::Crosshair,
        }
    }

    /// The part `from`, as it is when what's held of it is moved `by`
    /// (shares of the picture across and down), from where it was
    /// pressed, `pressed`: no smaller than `least` either way, and
    /// within the picture.
    fn moved(self, from: Crop, by: (f64, f64), pressed: (f64, f64), least: (f64, f64)) -> Crop {
        match self {
            Grip::Edges([left, top, right, bottom]) => {
                let mut part = from;
                if left {
                    part.left = (from.left + by.0).clamp(0.0, from.right - least.0);
                }
                if top {
                    part.top = (from.top + by.1).clamp(0.0, from.bottom - least.1);
                }
                if right {
                    part.right = (from.right + by.0).clamp(from.left + least.0, 1.0);
                }
                if bottom {
                    part.bottom = (from.bottom + by.1).clamp(from.top + least.1, 1.0);
                }
                part
            }
            Grip::Inside => {
                let (wide, tall) = (from.right - from.left, from.bottom - from.top);
                let left = (from.left + by.0).clamp(0.0, 1.0 - wide);
                let top = (from.top + by.1).clamp(0.0, 1.0 - tall);
                Crop {
                    left,
                    top,
                    right: left + wide,
                    bottom: top + tall,
                }
            }
            Grip::New => {
                // (From the press to the pointer, whichever way, and at
                // least the least: grown on from the press.)
                let span = |pressed: f64, by: f64, least: f64| {
                    let (start, end) = (pressed.clamp(0.0, 1.0), (pressed + by).clamp(0.0, 1.0));
                    let (low, high) = (start.min(end), start.max(end));
                    if high - low >= least {
                        (low, high)
                    } else if end >= start {
                        let low = start.min(1.0 - least);
                        (low, low + least)
                    } else {
                        let high = start.max(least);
                        (high - least, high)
                    }
                };
                let (left, right) = span(pressed.0, by.0, least.0);
                let (top, bottom) = span(pressed.1, by.1, least.1);
                Crop {
                    left,
                    top,
                    right,
                    bottom,
                }
            }
        }
    }
}

/// A press on the picture itself that's being dragged: what it holds,
/// the part as it was when it was pressed, and where it was pressed.
#[derive(Clone, Copy, Debug)]
struct Held {
    grip: Grip,
    from: Crop,
    at: Pos2,
}

/// What the picture is made, to sew.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Photo,
    Shapes,
    Lines,
}

impl Way {
    /// In the order Sew as has them.
    const ALL: [Way; 3] = [Way::Photo, Way::Shapes, Way::Lines];
}

/// All that what's sewn depends on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Asked {
    /// The part of the picture sewn, whichever way.
    crop: Crop,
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
    /// Sewn as a photo, or made shapes or lines to sew. As shapes: the
    /// most threads they're in, how far across the smallest that's kept
    /// is, how wide what's sewn as a line can be (where what's thin is
    /// sewn at all), and whether the picture's ground is left as cloth.
    way: Way,
    threads: usize,
    smallest: f64,
    lines: Option<f64>,
    bare: bool,
    /// And how much the picture's grain is smoothed out first (mm), and
    /// how its colors are adjusted first: their hue turned so many
    /// degrees, their saturation and brightness so many hundredths more
    /// or less.
    smoothing: f64,
    hue: f64,
    saturation: f64,
    brightness: f64,
    /// Its background, where it's removed (whichever way it's sewn), is
    /// all but its subject, not the color round its edge.
    subject: bool,
    /// As lines: whether they're its drawn strokes or the borders
    /// between its colors; what's darker than how light a share of
    /// white is a stroke, or how faint a border is still one (from 0, the
    /// sharpest alone, to 100); the shortest line kept (mm); how much
    /// they're smoothed (0 to 100); how they're sewn, how long a stitch
    /// and how wide a satin (mm); whether the picture's ground is left
    /// out; and the thread they're in.
    source: LineSource,
    threshold: f64,
    faint: f64,
    shortest: f64,
    smoothness: f64,
    stitch: LineStitch,
    length: f64,
    satin: f64,
    lines_bare: bool,
    thread: Color,
}

impl Asked {
    /// Its background is removed, and found as all but its subject.
    fn by_subject(&self) -> bool {
        self.subject
            && match self.way {
                Way::Photo => self.background.is_some(),
                Way::Shapes => self.bare,
                Way::Lines => self.lines_bare,
            }
    }

    /// How the picture is made lines, as it's asked.
    fn line_trace(&self) -> LineTrace {
        LineTrace {
            source: self.source,
            threshold: self.threshold / 100.0,
            detail: self.faint / 100.0,
            shortest: self.shortest,
            smoothness: self.smoothness / 100.0,
            stitch: self.stitch,
            length: self.length,
            satin: self.satin,
            // (Of a picture cut out to its subject, what isn't the
            // subject is see-through already.)
            bare: self.lines_bare && !self.subject,
            thread: self.thread,
        }
    }
}

/// A picture's file as it was read: a new design with the photo in it,
/// how tall the picture is for its width and how many pixels it has
/// across and down, the picture itself to show, and its pixels to make
/// shapes of.
struct Read {
    design: Design,
    photo: ObjectId,
    aspect: f64,
    size: [u32; 2],
    original: ColorImage,
    picture: Raster,
}

/// A picture made shapes: a design of its own with them in it, and
/// them, in the order they're sewn.
type Shapes = (Design, Vec<ObjectId>);

/// A design of its own for a photo of a part of the picture, and the
/// photo in it.
type Photo = (Design, ObjectId);

/// One way of sewing the photo to show: as it's asked for, in a
/// picture so many pixels across and down.
type Wanted = (Asked, [u32; 2]);

/// What comes back of one sewn off to one side: its thread as a
/// picture, how many stitches it took and in how many threads; of one
/// made shapes, those; and of a photo of a part of the picture made a
/// design of its own there, that part and the design.
struct Told {
    picture: Option<ColorImage>,
    stitches: usize,
    colors: usize,
    shapes: Option<Shapes>,
    cropped: Option<(Crop, Photo)>,
}

type Sewing = (Wanted, Receiver<Told>);

/// The picture sewn one way: its thread as a picture, how many stitches
/// it took and in how many threads, and, made shapes, those.
struct Sewn {
    of: Wanted,
    picture: Option<TextureHandle>,
    stitches: usize,
    colors: usize,
    shapes: Option<Shapes>,
}

/// The part of the picture that's kept cut out to its subject, all
/// else see-through: which part it was found in, the part as it's made
/// shapes, and a design of the photo with it as its picture, where any
/// of it is background.
struct Cut {
    crop: Crop,
    picture: Arc<Raster>,
    photo: Option<(Design, ObjectId)>,
}

/// The picture's subject, as far as it's been found: once for the part
/// of it that's kept, whichever way it's then sewn, and again when
/// another part is kept.
enum Subject {
    /// Not asked for yet.
    Unasked,
    /// Being found, off to one side.
    Finding(Receiver<Result<Cut, Lost>>),
    /// The model it's found with is to be downloaded first, which is
    /// asked; with why it wasn't there to use, where it was tried.
    Wanted(Option<Lost>),
    /// The model being downloaded, off to one side, and the subject then
    /// found with it.
    Downloading {
        progress: Arc<Progress>,
        coming: Receiver<Result<Cut, Lost>>,
    },
    Found(Arc<Cut>),
    /// It couldn't be found, and why.
    Failed(Lost),
}

/// Finds the subject of the part of a picture that's kept and cuts it
/// out (see [`Cut`]): the photo that wide, in a design called `name`.
fn cut(means: &Means, picture: &Raster, crop: Crop, name: &str, width: f64) -> Result<Cut, Lost> {
    let part = part(picture, crop);
    let matte = means.find(&part)?.cleaned();
    let picture = part.cut_out(&matte);
    // (All of it the subject, a photo has no background to leave.)
    let photo = match matte.share() < 1.0 {
        true => {
            let mut design = Design::new(name);
            let file = picture.fitted(CUT_PHOTO).png();
            let photo = (design.add_photo(name, file, width)).map_err(|why| Lost::Failed(why.to_string()))?;
            Some((design, photo))
        }
        false => None,
    };
    Ok(Cut {
        crop,
        picture: Arc::new(picture),
        photo,
    })
}

/// What's kept once the file is read.
struct Ready {
    design: Design,
    photo: ObjectId,
    aspect: f64,
    /// How many pixels the file's picture has, across and down.
    size: [u32; 2],
    original: TextureHandle,
    picture: Arc<Raster>,
    /// The photo of the part of the picture last made a design of its
    /// own, and which part: made again only when the part is another.
    cropped: Option<(Crop, Photo)>,
    /// A press on the picture itself being dragged, to crop it.
    held: Option<Held>,
    asked: Asked,
    /// And as it was first set: what each of its sliders comes set to.
    usual: Asked,
    /// How its subject is found, and as far as it has been.
    means: Means,
    subject: Subject,
    /// How tolerant the background's removal was when it was last on,
    /// and how wide a line could be when what's thin was last sewn.
    tolerance: f64,
    line: f64,
    /// The thread the lines are sewn in, as it was chosen (a chart's,
    /// it's that spool); the threads it's chosen from, where they're
    /// open; and the color of one's own being asked for there.
    thread: Thread,
    threads: ThreadPicker,
    new_color: Option<NewColor>,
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
    /// How the picture's subject is found, where it's asked for.
    means: Means,
    /// The file being read, off to one side.
    reading: Option<Receiver<Result<Read, String>>>,
    ready: Option<Ready>,
    /// What was asked for among the lines' threads that's the app's to
    /// do: a color table added, or their folder shown.
    wish: Option<Wish>,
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
    let size = [raster.width(), raster.height()];
    let picture = kept(raster);
    let name = stem(file);
    let mut design = Design::new(name.clone());
    let width = design.hoop.photo_width(aspect);
    let photo = (design.add_photo(name, bytes, width)).map_err(|why| why.to_string())?;
    Ok(Read {
        design,
        photo,
        aspect,
        size,
        original,
        picture,
    })
}

/// A picture's pixels as they're kept to make shapes of: no more than
/// [`TRACED`] a side.
fn kept(picture: Raster) -> Raster {
    if picture.width().max(picture.height()) as usize <= TRACED {
        return picture;
    }
    let smaller = references::scaled(&picture, TRACED);
    let rgba = (smaller.pixels.iter())
        .flat_map(|pixel| pixel.to_srgba_unmultiplied())
        .collect();
    Raster::from_rgba(smaller.size[0] as u32, smaller.size[1] as u32, rgba).unwrap_or(picture)
}

/// Makes a picture shapes as they're asked for, in a design of their
/// own called `name`: the picture that wide about the middle of the
/// hoop (`aspect` is how tall it is for its width), its shapes one
/// group, called as the design is. No shapes, where there's nothing in
/// it to sew as it's set.
fn shapes(picture: &Raster, name: &str, aspect: f64, asked: &Asked) -> Shapes {
    let mut design = Design::new(name);
    let (width, height) = (asked.width, asked.width * aspect);
    let place = Transform::scale(width, height).then(Transform::translate(Point::new(-width / 2.0, -height / 2.0)));
    let how = Trace {
        threads: asked.threads,
        smallest: asked.smallest * asked.smallest,
        // (Of a picture cut out to its subject, nothing's ground: what
        // isn't the subject is see-through already.)
        ground: !asked.bare || asked.subject,
        lines: asked.lines.unwrap_or(0.0),
        smoothing: asked.smoothing,
        ..Trace::default()
    };
    // (The part that's kept, its colors adjusted.)
    let part = part(picture, asked.crop);
    let (hue, saturation, brightness) = (asked.hue, asked.saturation / 100.0, asked.brightness / 100.0);
    let adjusted = match hue == 0.0 && saturation == 0.0 && brightness == 0.0 {
        true => part,
        false => Cow::Owned(part.adjusted(hue, saturation, brightness)),
    };
    let ids: Vec<ObjectId> = (trace(&adjusted, place, &how).into_iter())
        .map(|object| design.add(object.named(name)))
        .collect();
    if ids.len() > 1 {
        design.group(&ids, name);
    }
    (design, ids)
}

/// Makes a picture shapes or lines, whichever's asked for.
fn made(picture: &Raster, name: &str, aspect: f64, asked: &Asked) -> Shapes {
    match asked.way {
        Way::Lines => lines(picture, name, aspect, asked),
        _ => shapes(picture, name, aspect, asked),
    }
}

/// Makes a picture lines as they're asked for, in a design of their own
/// called `name`: the part of the picture that's kept that wide about
/// the middle of the hoop (`aspect` is how tall it is for its width),
/// in the order they're sewn, one group called as the design is. No
/// lines, where there's nothing in it to sew as it's set.
fn lines(picture: &Raster, name: &str, aspect: f64, asked: &Asked) -> Shapes {
    let mut design = Design::new(name);
    let (width, height) = (asked.width, asked.width * aspect);
    let place = Transform::scale(width, height).then(Transform::translate(Point::new(-width / 2.0, -height / 2.0)));
    let part = part(picture, asked.crop);
    let ids: Vec<ObjectId> = (trace_lines(&part, place, &asked.line_trace()).into_iter())
        .map(|object| design.add(object.named(name)))
        .collect();
    if ids.len() > 1 {
        design.group(&ids, name);
    }
    (design, ids)
}

/// The part of the picture that's kept: all of it, or a picture of its
/// own.
fn part(picture: &Raster, crop: Crop) -> Cow<'_, Raster> {
    if crop == Crop::WHOLE {
        return Cow::Borrowed(picture);
    }
    let [x, y, across, down] = crop.pixels(picture.width(), picture.height());
    Cow::Owned(picture.cropped(x, y, across, down))
}

/// How tall the part of the picture that's kept is for its width:
/// `whole`, of all of it.
fn aspect_of(picture: &Raster, crop: Crop, whole: f64) -> f64 {
    if crop == Crop::WHOLE {
        return whole;
    }
    let [_, _, across, down] = crop.pixels(picture.width(), picture.height());
    f64::from(down) / f64::from(across)
}

/// A design of its own for a photo of the part of the picture that's
/// kept, called `name`: that part a picture of its own (a PNG), in the
/// middle of the hoop. None, where it can't be made one.
fn cropped_photo(picture: &Raster, name: &str, crop: Crop) -> Option<Photo> {
    let part = part(picture, crop);
    let mut design = Design::new(name);
    let width = (design.hoop).photo_width(f64::from(part.height()) / f64::from(part.width()));
    let photo = design.add_photo(name, part.png(), width).ok()?;
    Some((design, photo))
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
    fn of(ctx: &egui::Context, read: Read, means: Means) -> Ready {
        let (width, _) = match read.design.object(read.photo) {
            Some(object) => {
                let bounds = object.bounds();
                (bounds.width(), bounds.height())
            }
            None => (read.design.hoop.photo_width(read.aspect), 0.0),
        };
        let (rows, line, how) = (FlashRows::default(), ReefLine::default(), Trace::default());
        let traced = LineTrace::default();
        // (The app's own black, which the lines are in to begin with.)
        let thread = (threads::basic().iter())
            .find(|thread| thread.color == traced.thread)
            .cloned()
            .unwrap_or(Thread {
                chart: String::new(),
                code: String::new(),
                name: String::new(),
                color: traced.thread,
            });
        let asked = Asked {
            crop: Crop::WHOLE,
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
            way: Way::Photo,
            threads: how.threads,
            // (To the tenth of a millimetre, as it's set.)
            smallest: (how.smallest.sqrt() * 10.0).round() / 10.0,
            lines: Some(how.lines),
            bare: !how.ground,
            smoothing: how.smoothing,
            hue: 0.0,
            saturation: 0.0,
            brightness: 0.0,
            subject: false,
            source: traced.source,
            threshold: traced.threshold * 100.0,
            faint: traced.detail * 100.0,
            shortest: traced.shortest,
            smoothness: traced.smoothness * 100.0,
            stitch: traced.stitch,
            length: traced.length,
            satin: traced.satin,
            lines_bare: traced.bare,
            thread: thread.color,
        };
        Ready {
            original: ctx.load_texture("photo-original", read.original, TextureOptions::LINEAR),
            picture: Arc::new(read.picture),
            design: read.design,
            photo: read.photo,
            aspect: read.aspect,
            size: read.size,
            cropped: None,
            held: None,
            asked,
            usual: asked,
            means,
            subject: Subject::Unasked,
            tolerance: PhotoStitch::BACKGROUND_TOLERANCE,
            line: how.lines,
            thread,
            threads: ThreadPicker::default(),
            new_color: None,
            sewn: None,
            sewing: None,
            shows_original: false,
            pixels: [0; 2],
        }
    }

    /// How tall the part of the picture that's kept is for its width.
    fn aspect(&self) -> f64 {
        aspect_of(&self.picture, self.asked.crop, self.aspect)
    }

    /// The least a part of the picture can be, across and down: shares
    /// of it.
    fn least(&self) -> (f64, f64) {
        let least = |pixels: u32| (LEAST_PIXELS / f64::from(pixels.max(1))).clamp(LEAST_SHARE, 1.0);
        (least(self.picture.width()), least(self.picture.height()))
    }

    /// Keeps that part of the picture: its width as it was, where that
    /// fits the hoop at the part's height.
    fn crop_to(&mut self, crop: Crop) {
        self.asked.crop = crop;
        let (least, most) = self.design.hoop.photo_widths(self.aspect());
        self.asked.width = self.asked.width.clamp(least, most.max(least));
    }

    /// The photo's design as it's been made, not yet set: where its
    /// background is removed by its subject, the one whose picture is
    /// cut out to it; else the one the file was read into, where all of
    /// the picture is kept, or the part's, where that's been made. None,
    /// where it's still to make.
    fn photo_made(&self) -> Option<Photo> {
        if self.asked.by_subject()
            && let Some(photo) = self.found().and_then(|cut| cut.photo.as_ref())
        {
            return Some(photo.clone());
        }
        match (self.asked.crop == Crop::WHOLE, &self.cropped) {
            (true, _) => Some((self.design.clone(), self.photo)),
            (false, Some((made, photo))) if *made == self.asked.crop => Some(photo.clone()),
            _ => None,
        }
    }

    /// The photo's design as it's asked for (see [`Ready::photo_made`]),
    /// the part's made where it hasn't been. None, while its subject is
    /// still to find, or of a part that can't be made one.
    fn photo_design(&mut self) -> Option<Photo> {
        if self.waits_for_subject() {
            return None;
        }
        if let Some(photo) = self.photo_made() {
            return Some(photo);
        }
        let crop = self.asked.crop;
        let photo = cropped_photo(&self.picture, &self.design.name, crop)?;
        self.cropped = Some((crop, photo.clone()));
        Some(photo)
    }

    /// Has the picture sewn again (and, as shapes, made them again)
    /// where it's set otherwise than the one last sewn, or is shown
    /// another size: off to one side, one at a time, where it doesn't
    /// hold the window up.
    fn sew(&mut self, ctx: &egui::Context, pixels: [u32; 2]) {
        self.pixels = pixels;
        if let Some((of, found)) = &self.sewing {
            match found.try_recv() {
                Ok(told) => {
                    let picture =
                        (told.picture).map(|image| ctx.load_texture("photo-sewn", image, TextureOptions::LINEAR));
                    self.sewn = Some(Sewn {
                        of: *of,
                        picture,
                        stitches: told.stitches,
                        colors: told.colors,
                        shapes: told.shapes,
                    });
                    if told.cropped.is_some() {
                        self.cropped = told.cropped;
                    }
                    self.sewing = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.sewing = None,
            }
        }
        self.look_for_subject(ctx);
        let wanted = (self.asked, pixels);
        let sewn = self.sewn.as_ref().is_some_and(|sewn| sewn.of == wanted);
        if sewn || self.sewing.is_some() {
            return;
        }
        // (With its subject still to find, what was last sewn stands.)
        if self.waits_for_subject() {
            return;
        }
        let (asked, aspect, name) = (self.photo_asked(), self.aspect(), self.design.name.clone());
        // (Made shapes or lines: the part of the picture kept, or that
        // part cut out to its subject. A photo's design: the one read,
        // the part's or the subject's, where that's been made; else
        // it's made there of the part.)
        let (traced, kept) = self.traced().unwrap_or((self.picture.clone(), asked.crop));
        let picture = self.picture.clone();
        let photo = self.photo_made();
        let (width, height) = (asked.width, asked.width * aspect);
        let (sent, sewing) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let scale = ctx.pixels_per_point();
            let told = move || {
                let (design, made, cropped) = if asked.way != Way::Photo {
                    let (design, made) = made(&traced, &name, aspect, &Asked { crop: kept, ..asked });
                    (design, Some(made), None)
                } else {
                    let (photo, cropped) = match photo {
                        Some(photo) => (Some(photo), None),
                        None => {
                            let made = cropped_photo(&picture, &name, asked.crop);
                            (made.clone(), made.map(|made| (asked.crop, made)))
                        }
                    };
                    let (mut design, photo) = photo.unwrap_or_else(|| (Design::new(name.as_str()), ObjectId(0)));
                    set(&mut design, photo, aspect, &asked);
                    (design, None, cropped)
                };
                let sewn = plan::plan(&design);
                let threads = document::threads(&sewn);
                let around = 2.0 * AROUND * scale;
                let room = (
                    (pixels[0] as f32 - around).max(1.0),
                    (pixels[1] as f32 - around).max(1.0),
                );
                let scale = (room.0 / width.max(1.0) as f32).min(room.1 / height.max(1.0) as f32);
                let mut colors: Vec<Color> = Vec::new();
                for object in &design.objects {
                    if !colors.contains(&object.thread) {
                        colors.push(object.thread);
                    }
                }
                Told {
                    picture: gallery::drawn(&threads, (0.0, 0.0), scale, (pixels[0], pixels[1])),
                    stitches: sewn.stitch_count(),
                    colors: colors.len(),
                    shapes: made.map(|made| (design, made)),
                    cropped,
                }
            };
            // (A picture that trips the sewing up has nothing to sew:
            // it isn't tried again and again.)
            let told = catch_unwind(AssertUnwindSafe(told)).unwrap_or(Told {
                picture: None,
                stitches: 0,
                colors: 0,
                shapes: None,
                cropped: None,
            });
            let _ = sent.send(told);
            ctx.request_repaint();
        });
        self.sewing = Some((wanted, sewing));
    }

    /// The picture as it's made shapes, and the part of it that's kept:
    /// cut out to its subject, where its background is left by its
    /// subject. None, while that's still to find.
    fn traced(&self) -> Option<(Arc<Raster>, Crop)> {
        if !self.asked.by_subject() {
            return Some((self.picture.clone(), self.asked.crop));
        }
        // (Cut out, it's all of the part already.)
        self.found().map(|cut| (cut.picture.clone(), Crop::WHOLE))
    }

    /// The subject of the part of the picture that's kept now, where
    /// it's been found.
    fn found(&self) -> Option<&Cut> {
        match &self.subject {
            Subject::Found(cut) if cut.crop == self.asked.crop => Some(cut),
            _ => None,
        }
    }

    /// How the photo's set: as it's asked for, but with no background
    /// to remove where all of the picture is its subject.
    fn photo_asked(&self) -> Asked {
        match self.found() {
            Some(cut) if self.asked.by_subject() && cut.photo.is_none() => Asked {
                background: None,
                ..self.asked
            },
            _ => self.asked,
        }
    }

    /// Whether its background is to be removed by its subject, which
    /// isn't found yet: nothing's placed till it is.
    fn waits_for_subject(&self) -> bool {
        self.asked.by_subject() && self.found().is_none()
    }

    /// Finds the subject once it's first asked for, off to one side, and
    /// again once another part of the picture is kept (when its frame's
    /// let go, not as it's dragged); and takes in what's come of finding
    /// it or of the model's download.
    fn look_for_subject(&mut self, ctx: &egui::Context) {
        let held = self.held.is_some();
        if matches!(&self.subject, Subject::Found(cut) if cut.crop != self.asked.crop) && !held {
            self.subject = Subject::Unasked;
        }
        let came = match &self.subject {
            Subject::Unasked if self.asked.by_subject() && !held => {
                let coming = self.finding(ctx, false, Arc::new(Progress::default()));
                self.subject = Subject::Finding(coming);
                return;
            }
            Subject::Finding(coming) | Subject::Downloading { coming, .. } => match coming.try_recv() {
                Ok(came) => came,
                Err(TryRecvError::Empty) => {
                    if matches!(self.subject, Subject::Downloading { .. }) {
                        // (How far it is, as it comes.)
                        ctx.request_repaint_after(Duration::from_millis(100));
                    }
                    return;
                }
                Err(TryRecvError::Disconnected) => Err(Lost::Failed(String::new())),
            },
            _ => return,
        };
        self.subject = match came {
            Ok(cut) => Subject::Found(Arc::new(cut)),
            Err(Lost::NoModel) | Err(Lost::Stopped) => Subject::Wanted(None),
            Err(why @ (Lost::Damaged | Lost::Unreached)) => Subject::Wanted(Some(why)),
            Err(why) => Subject::Failed(why),
        };
    }

    /// Finds the picture's subject off to one side, having downloaded
    /// the model first where `download` asks: what comes of it.
    fn finding(&self, ctx: &egui::Context, download: bool, progress: Arc<Progress>) -> Receiver<Result<Cut, Lost>> {
        let (means, picture, ctx) = (self.means.clone(), self.picture.clone(), ctx.clone());
        let (crop, name, width) = (self.asked.crop, self.design.name.clone(), self.asked.width);
        let (sent, coming) = mpsc::channel();
        std::thread::spawn(move || {
            let found = || {
                if download {
                    means.download(&progress)?;
                }
                cut(&means, &picture, crop, &name, width)
            };
            // (What trips the model up finds nothing, and says so.)
            let found = catch_unwind(AssertUnwindSafe(found)).unwrap_or(Err(Lost::Failed(String::new())));
            if sent.send(found).is_ok() {
                ctx.request_repaint();
            }
        });
        coming
    }

    /// What's said of the subject under the choice of it, and what's
    /// done of it there: that it's being found; that the model it's
    /// found with is to be downloaded (which, from where, how large),
    /// with Download; how far that is, with Cancel; or that it couldn't
    /// be found, with Try again.
    fn subject_rows(&mut self, ui: &mut Ui) {
        let said = words();
        let colors = theme::palette(ui.ctx());
        let model = self.means.model;
        let why = |lost: &Lost| match lost {
            Lost::Unreached => said.subject.unreached.to_string(),
            Lost::Damaged => said.subject.damaged.to_string(),
            Lost::Unkept(why) => said.subject.unkept(why),
            _ => said.subject.failed.to_string(),
        };
        let mut asked = None;
        ui.add_space(2.0);
        match &self.subject {
            Subject::Found(_) => {}
            Subject::Unasked | Subject::Finding(_) => note(ui, said.subject.finding),
            Subject::Wanted(lost) => {
                if let Some(lost) = lost {
                    told(ui, &why(lost), colors.error);
                    ui.add_space(4.0);
                }
                let size = said.figure((model.size as f64 / 1_000_000.0).round(), 0);
                note(ui, &said.subject.needs_model(model.name, &size, model.from));
                ui.add_space(8.0);
                if widgets::capsule(ui, said.download, true, true).clicked() {
                    asked = Some(true);
                }
            }
            Subject::Downloading { progress, .. } => {
                let come = progress.come.load(Ordering::Relaxed);
                note(ui, &said.downloading(come, model.size));
                // How far along: a track, filled in the accent.
                ui.add_space(6.0);
                let (track, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
                ui.painter().rect_filled(track, 3.0, colors.divider);
                let mut filled = track;
                filled.set_width(track.width() * (come.min(model.size) as f32 / model.size.max(1) as f32));
                ui.painter().rect_filled(filled, 3.0, colors.accent);
                ui.add_space(8.0);
                if widgets::capsule(ui, said.cancel, false, true).clicked() {
                    asked = Some(false);
                }
            }
            Subject::Failed(lost) => {
                told(ui, &why(lost), colors.error);
                ui.add_space(8.0);
                if widgets::capsule(ui, said.try_again, false, true).clicked() {
                    self.subject = Subject::Unasked;
                }
            }
        }
        match (asked, &self.subject) {
            // (Download: the model, then the subject with it.)
            (Some(true), _) => {
                let progress = Arc::new(Progress::default());
                let coming = self.finding(ui.ctx(), true, progress.clone());
                self.subject = Subject::Downloading { progress, coming };
            }
            // (Given up: what's downloading stops at its next piece, and
            // takes away what it wrote.)
            (Some(false), Subject::Downloading { progress, .. }) => {
                progress.stop.store(true, Ordering::Relaxed);
                self.subject = Subject::Wanted(None);
            }
            _ => {}
        }
        ui.add_space(4.0);
    }
}

/// Words said under a setting, in a color of their own (red, of what's
/// gone wrong), on as many lines as they take.
fn told(ui: &mut Ui, text: &str, color: Color32) {
    let words = egui::RichText::new(text).font(theme::regular(11.5)).color(color);
    ui.add(egui::Label::new(words).wrap().selectable(false));
}

impl Converter {
    /// The window for a picture's file, its subject found by `means`
    /// where that's asked for. (The file is read once the window is
    /// first shown.)
    pub(crate) fn of(file: &Path, means: Means) -> Converter {
        Converter {
            file: file.to_path_buf(),
            means,
            reading: None,
            ready: None,
            wish: None,
        }
    }

    /// What was asked for among the lines' threads that's the app's to
    /// do, once.
    pub(crate) fn wished(&mut self) -> Option<Wish> {
        self.wish.take()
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
                self.ready = Some(Ready::of(ctx, read, self.means.clone()));
                None
            }
            Ok(Err(why)) => Some(Answer::Refused(why)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Answer::Refused(words().unreadable.to_lowercase())),
        }
    }

    /// Shows the window over the app's, until it's answered. (The
    /// settings are the app's: the unit things are measured in, and the
    /// threads chosen lately and of one's own.)
    pub(crate) fn show(&mut self, ctx: &egui::Context, settings: &mut Settings) -> Option<Answer> {
        if let Some(refused) = self.take_in(ctx) {
            return Some(refused);
        }
        let unit = settings.unit;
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
        // (Nor while its subject, asked for, is still to find.)
        let can_place = (self.ready.as_ref()).is_some_and(|ready| !ready.waits_for_subject()) && stitches != Some(0);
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
                    let title = egui::RichText::new(said.picture)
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
                            Some(ready) => {
                                if let Some(wish) = ready.settings(ui, settings) {
                                    self.wish = Some(wish);
                                }
                            }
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
        // A color of one's own, asked for among the lines' threads, over
        // the window: added to the person's own, and the lines' thread.
        if let Some(ready) = &mut self.ready
            && let Some(new_color) = &mut ready.new_color
        {
            // (While it's asked, the window under it waits.)
            if let Some(answered) = new_color.show(ctx) {
                ready.new_color = None;
                if let Answered::Add(thread) = answered {
                    settings.add_thread(thread.clone());
                    settings.used(&thread);
                    ready.set_thread(thread);
                }
            }
            return None;
        }
        let pressed = |key: Key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        if pressed(Key::Escape) || shown.should_close() {
            answer = Some(false);
        } else if widgets::enter_goes_ahead(ctx) && can_place {
            answer = Some(true);
        }
        match (answer?, &mut self.ready) {
            (true, Some(ready)) if ready.asked.way != Way::Photo => {
                // (As they're set now: the ones shown, where those are;
                // else they're made here, and the window waits.)
                let shown = (ready.sewn.as_mut())
                    .filter(|sewn| sewn.of.0 == ready.asked)
                    .and_then(|sewn| sewn.shapes.take());
                let (mut design, made) = match shown {
                    Some(shown) => shown,
                    None => {
                        let (traced, kept) = ready.traced()?;
                        let asked = Asked {
                            crop: kept,
                            ..ready.asked
                        };
                        self::made(&traced, &ready.design.name, ready.aspect(), &asked)
                    }
                };
                // (Lines in a maker's thread are that spool.)
                if ready.asked.way == Way::Lines {
                    for &id in &made {
                        if let Some(object) = design.object_mut(id) {
                            object.spool = ready.thread.spool();
                        }
                    }
                }
                // (With nothing to sew there's nothing to place: the
                // window stays, and says so.)
                (!made.is_empty()).then(|| Answer::Place(Box::new(design), made))
            }
            (true, Some(ready)) => {
                // (As it's set now, whatever was last sewn for its
                // picture: the part of it that's kept, or its subject.)
                let asked = ready.photo_asked();
                let (mut design, photo) = ready.photo_design()?;
                set(&mut design, photo, ready.aspect(), &asked);
                Some(Answer::Place(Box::new(design), vec![photo]))
            }
            _ => Some(Answer::Cancel),
        }
    }

    /// The picture as it's sewn, on its cloth, or the picture itself;
    /// under it, which of the two is shown, and how many stitches it
    /// takes and how large it is (and, as shapes, in how many colors).
    fn picture(&mut self, ui: &mut Ui, unit: Unit, stitches: Option<usize>) {
        let said = words();
        let colors = theme::palette(ui.ctx());
        let mut ready = self.ready.as_mut();
        let shows_original = ready.as_ref().is_some_and(|ready| ready.shows_original);
        // (The picture itself is cropped by pressing on it.)
        let sense = if shows_original { Sense::drag() } else { Sense::hover() };
        let (rect, response) = ui.allocate_exact_size(PICTURE, sense);
        let label = if shows_original { said.original } else { said.stitched };
        response.widget_info(move || WidgetInfo::labeled(egui::Role::Image, true, label));
        let corners = CornerRadius::same(14);
        // (The cloth is a photo's to choose: shapes and lines have their
        // colors.)
        let dark = (ready.as_ref()).is_some_and(|ready| ready.asked.dark && ready.asked.way == Way::Photo);
        let cloth = match (shows_original, dark) {
            (true, _) => colors.quiet_fill(),
            (false, true) => Color32::from_rgb(DARK_CLOTH.r, DARK_CLOTH.g, DARK_CLOTH.b),
            (false, false) => LIGHT_CLOTH,
        };
        ui.painter().rect_filled(rect, corners, cloth);
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        match &mut ready {
            Some(ready) if shows_original => {
                let room = rect.shrink(AROUND);
                let size = ready.original.size_vec2();
                let fit = (room.width() / size.x.max(1.0)).min(room.height() / size.y.max(1.0));
                let at = Rect::from_center_size(room.center(), size * fit);
                ui.painter().image(ready.original.id(), at, whole, Color32::WHITE);
                ready.crop_on(ui, &response, at);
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
        // (Of the one that's shown, which is the last one sewn: shapes in
        // so many colors, or so many lines.)
        let sewn = ready.sewn.as_ref();
        let made = sewn.map_or(Way::Photo, |sewn| sewn.of.0.way);
        let counted = sewn.map(|sewn| match made {
            Way::Shapes => said.color_count(sewn.colors),
            _ => said.line_count(sewn.shapes.as_ref().map_or(0, |(_, made)| made.len())),
        });
        let (told, ink) = match stitches {
            Some(0) if made != Way::Photo => (said.nothing_of_picture.to_string(), colors.error),
            Some(0) => (said.nothing_of_photo.to_string(), colors.error),
            Some(stitches) => {
                let size = said.size(ready.asked.width, ready.asked.width * ready.aspect(), unit);
                let mut told = format!("{} · {size}", said.stitches(stitches));
                if let Some(counted) = counted.filter(|_| made != Way::Photo) {
                    told = format!("{told} · {counted}");
                }
                (told, colors.text_secondary)
            }
            None => (String::new(), colors.text_secondary),
        };
        let (line, _) = ui.allocate_exact_size(vec2(PICTURE.x, 18.0), Sense::hover());
        let told = egui::RichText::new(told).font(theme::font(13.0, MEDIUM)).color(ink);
        ui.put(line, egui::Label::new(told).selectable(false));
    }
}

impl Ready {
    /// What there is to set of the picture: what it's made, how wide,
    /// and what there is to set of that. Each change is sewn again.
    /// Gives what was asked for among the lines' threads that's the
    /// app's to do, when something was.
    fn settings(&mut self, ui: &mut Ui, settings: &mut Settings) -> Option<Wish> {
        let said = words();
        let unit = settings.unit;
        let made = [said.photo, said.shapes, said.lines.lines];
        let way = Way::ALL.iter().position(|&way| way == self.asked.way).unwrap_or(0);
        if let Some(made) = pick_row(ui, said.sew_as, &made, way) {
            self.asked.way = Way::ALL[made];
        }
        // The part of the picture that's kept, whichever way it's sewn;
        // then how wide that part is.
        self.crop_row(ui);
        let (least, most) = self.design.hoop.photo_widths(self.aspect());
        let usual = self.usual;
        let asked = &mut self.asked;
        let shown = said.setting(asked.width, 1, unit);
        if let Some(width) = slider_row(ui, said.width, asked.width, usual.width, least..=most, 0.5, &shown) {
            asked.width = width;
        }
        if asked.way == Way::Lines {
            return self.line_rows(ui, settings);
        }
        if asked.way == Way::Shapes {
            let shown = said.figure(asked.threads as f64, 0);
            if let Some(threads) = slider_row(
                ui,
                said.colors,
                asked.threads as f64,
                usual.threads as f64,
                2.0..=16.0,
                1.0,
                &shown,
            ) {
                asked.threads = threads.round() as usize;
            }
            let (shown, sizes) = (said.setting(asked.smallest, 1, unit), SMALLEST.0..=SMALLEST.1);
            if let Some(smallest) = slider_row(
                ui,
                said.smallest_shape,
                asked.smallest,
                usual.smallest,
                sizes,
                0.1,
                &shown,
            ) {
                asked.smallest = smallest;
            }
            // (Grain smoothed out of a photograph, not only the specks
            // under the smallest shape: none, to begin with.)
            let shown = match asked.smoothing > 0.0 {
                true => said.setting(asked.smoothing, 1, unit),
                false => said.none.to_string(),
            };
            let amounts = SMOOTHING.0..=SMOOTHING.1;
            if let Some(smoothing) = slider_row(
                ui,
                said.smoothing,
                asked.smoothing,
                usual.smoothing,
                amounts,
                0.1,
                &shown,
            ) {
                asked.smoothing = smoothing;
            }
            // (Turned on again, a line can be as wide as when it was
            // last on.)
            if let Some(lines) = toggle_row(ui, said.thin_as_lines, "", asked.lines.is_some()) {
                asked.lines = lines.then_some(self.line);
            }
            if let Some(widest) = asked.lines {
                let (shown, widths) = (said.setting(widest, 1, unit), WIDEST_LINE.0..=WIDEST_LINE.1);
                if let Some(widest) = slider_row(ui, said.widest_line, widest, usual.lines, widths, 0.1, &shown) {
                    asked.lines = Some(widest);
                    self.line = widest;
                }
            }
            if let Some(bare) = toggle_row(ui, said.remove_background, "", asked.bare) {
                asked.bare = bare;
            }
            // (How the background's found: by the color round its edge,
            // or as all but its subject.)
            if asked.bare {
                let methods = [said.subject.edge_color, said.subject.subject];
                if let Some(method) = pick_row(ui, said.subject.method, &methods, usize::from(asked.subject)) {
                    asked.subject = method == 1;
                }
            }
            if asked.by_subject() {
                self.subject_rows(ui);
            }
            let asked = &mut self.asked;
            // The picture's colors adjusted before it's made shapes, to
            // tell those that are near apart.
            if let Some(hue) = slider_row(
                ui,
                said.hue,
                asked.hue,
                usual.hue,
                -180.0..=180.0,
                1.0,
                &degrees(asked.hue),
            ) {
                asked.hue = hue;
            }
            let shown = percent(asked.saturation);
            if let Some(more) = slider_row(
                ui,
                said.saturation,
                asked.saturation,
                usual.saturation,
                -100.0..=100.0,
                1.0,
                &shown,
            ) {
                asked.saturation = more;
            }
            let shown = percent(asked.brightness);
            if let Some(more) = slider_row(
                ui,
                said.brightness,
                asked.brightness,
                usual.brightness,
                -100.0..=100.0,
                1.0,
                &shown,
            ) {
                asked.brightness = more;
            }
            ui.add_space(4.0);
            note(ui, said.shapes_note);
            return None;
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
            if let Some(loops) = slider_row(ui, said.spacing, asked.loops, usual.loops, reef::SPACING, 0.05, &shown) {
                asked.loops = loops;
            }
            let shown = said.figure(asked.detail, 1);
            if let Some(detail) = slider_row(ui, said.detail, asked.detail, usual.detail, reef::DETAIL, 0.1, &shown) {
                asked.detail = detail;
            }
        } else {
            if let Some(angle) = slider_row(
                ui,
                said.angle,
                asked.angle,
                usual.angle,
                -90.0..=90.0,
                1.0,
                &degrees(asked.angle),
            ) {
                asked.angle = angle;
            }
            let (shown, spacings) = (
                said.setting(asked.spacing, 2, unit),
                FLASH_SPACINGS.0..=FLASH_SPACINGS.1,
            );
            if let Some(spacing) = slider_row(ui, said.spacing, asked.spacing, usual.spacing, spacings, 0.05, &shown) {
                asked.spacing = spacing;
            }
        }
        let shown = said.figure(asked.contrast, 0);
        if let Some(contrast) = slider_row(
            ui,
            said.contrast,
            asked.contrast,
            usual.contrast,
            -100.0..=100.0,
            1.0,
            &shown,
        ) {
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
        // (Found by the color round its edge, it's as tolerant as it's
        // set; as all but its subject, it's what the subject isn't.)
        if asked.background.is_some() {
            let methods = [said.subject.edge_color, said.subject.subject];
            if let Some(method) = pick_row(ui, said.subject.method, &methods, usize::from(asked.subject)) {
                asked.subject = method == 1;
            }
        }
        let by_edge = !asked.subject;
        if let Some(tolerance) = asked.background.filter(|_| by_edge) {
            let share = tolerance * 100.0;
            if let Some(share) = slider_row(
                ui,
                said.tolerance,
                share,
                PhotoStitch::BACKGROUND_TOLERANCE * 100.0,
                0.0..=100.0,
                1.0,
                &percent(share),
            ) {
                asked.background = Some(share / 100.0);
                self.tolerance = share / 100.0;
            }
        }
        if self.asked.by_subject() {
            self.subject_rows(ui);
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
        None
    }

    /// What there is to set of the picture made lines: where they're
    /// found, how dark a drawn stroke is or how faint a border, the
    /// shortest kept, how smooth they are, how they're sewn (how long a
    /// stitch, or how wide a satin), their thread, and whether the
    /// picture's background is left out (and how it's found). The hue,
    /// saturation and brightness that shapes are found by aren't here:
    /// Threshold says how dark a stroke is, and a border is found by
    /// all of a color, not its lightness alone. Nor is Smoothing: a
    /// drawing's specks and pinholes are cleaned of themselves, a
    /// border's grain is blurred by Detail, and Shortest line takes the
    /// crumbs.
    fn line_rows(&mut self, ui: &mut Ui, settings: &mut Settings) -> Option<Wish> {
        let said = words();
        let (lines, unit) = (&said.lines, settings.unit);
        let usual = self.usual;
        let asked = &mut self.asked;
        let sources = [lines.drawn, lines.edges];
        let source = usize::from(asked.source == LineSource::Edges);
        if let Some(source) = pick_row(ui, lines.source, &sources, source) {
            asked.source = if source == 1 {
                LineSource::Edges
            } else {
                LineSource::Drawn
            };
        }
        match asked.source {
            LineSource::Drawn => {
                let shown = percent(asked.threshold);
                if let Some(threshold) = slider_row(
                    ui,
                    lines.threshold,
                    asked.threshold,
                    usual.threshold,
                    1.0..=99.0,
                    1.0,
                    &shown,
                ) {
                    asked.threshold = threshold;
                }
            }
            LineSource::Edges => {
                let shown = percent(asked.faint);
                if let Some(faint) = slider_row(ui, said.detail, asked.faint, usual.faint, 0.0..=100.0, 1.0, &shown) {
                    asked.faint = faint;
                }
            }
        }
        let (shown, lengths) = (said.setting(asked.shortest, 1, unit), SHORTEST_LINE.0..=SHORTEST_LINE.1);
        if let Some(shortest) = slider_row(ui, lines.shortest, asked.shortest, usual.shortest, lengths, 0.5, &shown) {
            asked.shortest = shortest;
        }
        let shown = percent(asked.smoothness);
        if let Some(smoothness) = slider_row(
            ui,
            said.smoothness,
            asked.smoothness,
            usual.smoothness,
            0.0..=100.0,
            1.0,
            &shown,
        ) {
            asked.smoothness = smoothness;
        }
        let stitches = [LineStitch::Run, LineStitch::Bean, LineStitch::Satin];
        let at = stitches.iter().position(|&stitch| stitch == asked.stitch).unwrap_or(0);
        if let Some(at) = pick_row(ui, lines.stitch, &[lines.run, lines.bean, lines.satin], at) {
            asked.stitch = stitches[at];
        }
        if asked.stitch == LineStitch::Satin {
            // (Down a drawn stroke, a satin's as wide as the stroke, up to
            // this; along a border, it's this wide.)
            let title = match asked.source {
                LineSource::Drawn => lines.widest_satin,
                LineSource::Edges => lines.satin_width,
            };
            let (shown, widths) = (said.setting(asked.satin, 1, unit), LINE_SATIN.0..=LINE_SATIN.1);
            if let Some(satin) = slider_row(ui, title, asked.satin, usual.satin, widths, 0.1, &shown) {
                asked.satin = satin;
            }
        } else {
            let (shown, lengths) = (said.setting(asked.length, 1, unit), LINE_STITCH.0..=LINE_STITCH.1);
            if let Some(length) = slider_row(ui, said.stitch_length, asked.length, usual.length, lengths, 0.1, &shown) {
                asked.length = length;
            }
        }
        let wish = self.thread_row(ui, settings);
        let asked = &mut self.asked;
        if let Some(bare) = toggle_row(ui, said.remove_background, "", asked.lines_bare) {
            asked.lines_bare = bare;
        }
        // (How the background's found: by the color round its edge, or
        // as all but its subject.)
        if asked.lines_bare {
            let methods = [said.subject.edge_color, said.subject.subject];
            if let Some(method) = pick_row(ui, said.subject.method, &methods, usize::from(asked.subject)) {
                asked.subject = method == 1;
            }
        }
        if self.asked.by_subject() {
            self.subject_rows(ui);
        }
        ui.add_space(4.0);
        note(
            ui,
            match self.asked.source {
                LineSource::Drawn => lines.drawn_note,
                LineSource::Edges => lines.edges_note,
            },
        );
        wish
    }

    /// The lines' thread: a dab of its color with what it's called,
    /// which opens the threads to choose another from, as the tools'
    /// bar's thread does. Gives what was asked for there that's the
    /// app's to do, when something was.
    fn thread_row(&mut self, ui: &mut Ui, settings: &mut Settings) -> Option<Wish> {
        let said = words();
        let colors = theme::palette(ui.ctx());
        let room = titled(ui, said.thread_color);
        let mut inside = beside(ui, "photo-lines-thread", room, false);
        let (dot, dab) = inside.allocate_exact_size(Vec2::splat(DAB), Sense::click());
        let called = format!("{}: {}", said.thread_color, self.thread.title());
        dab.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, &called));
        if inside.is_rect_visible(dot) {
            let ground = if dab.is_pointer_button_down_on() {
                colors.pressed_fill()
            } else if dab.hovered() || dab.has_focus() || self.threads.is_open() {
                colors.quiet_fill()
            } else {
                Color32::TRANSPARENT
            };
            inside.painter().rect_filled(dot, CornerRadius::same(7), ground);
            let color = self.thread.color;
            let painter = inside.painter();
            painter.circle_filled(dot.center(), 10.0, Color32::from_rgb(color.r, color.g, color.b));
            painter.circle_stroke(dot.center(), 9.5, Stroke::new(1.0, Color32::from_black_alpha(46)));
            let wide = (room.right() - dot.right() - 8.0).max(0.0);
            let name = widgets::fitted(&inside, &self.thread.title(), theme::regular(12.5), colors.text, wide);
            let at = pos2(dot.right() + 8.0, dot.center().y - name.size().y / 2.0);
            inside.painter().galley(at, name, colors.text);
        }
        match self.threads.show(&dab, &self.thread, settings)? {
            Chosen::Thread(picked) => {
                settings.used(&picked);
                self.set_thread(picked);
                None
            }
            Chosen::NewColor => {
                self.new_color = Some(NewColor::default());
                None
            }
            Chosen::AddTable => Some(Wish::ColorTable),
            Chosen::ShowTables => Some(Wish::ColorTables),
        }
    }

    /// The lines sewn in another thread.
    fn set_thread(&mut self, thread: Thread) {
        self.asked.thread = thread.color;
        self.thread = thread;
    }

    /// The part of the picture that's kept: how many of the file's
    /// pixels it has across and down, and the way back to all of it.
    fn crop_row(&mut self, ui: &mut Ui) {
        let said = words();
        let colors = theme::palette(ui.ctx());
        let room = titled(ui, said.crop);
        let cropped = self.asked.crop != Crop::WHOLE;
        let mut inside = beside(ui, said.whole_picture, room, true);
        let whole = widgets::capsule(&mut inside, said.whole_picture, false, cropped);
        if whole.clicked() {
            self.crop_to(Crop::WHOLE);
        }
        let [_, _, across, down] = self.asked.crop.pixels(self.size[0], self.size[1]);
        let room = Rect::from_min_max(room.min, pos2(whole.rect.left() - 8.0, room.max.y));
        let pixels = format!("{across} × {down} px");
        let words = widgets::fitted(ui, &pixels, theme::font(12.5, MEDIUM), colors.text, room.width());
        let at = pos2(room.left(), room.center().y - words.size().y / 2.0);
        let told = ui.interact(
            Rect::from_min_size(at, words.size()),
            egui::Id::unique("photo-crop-pixels"),
            Sense::hover(),
        );
        told.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, &pixels));
        ui.painter().galley(at, words, colors.text);
    }

    /// The frame round the part of the picture that's kept, over the
    /// picture shown at `at`: what's outside it darkened, a handle at
    /// each corner and side. Pressed and dragged (`response`), a handle
    /// moves its corner or side, a press inside moves all of it, and one
    /// outside draws a new one out from there.
    fn crop_on(&mut self, ui: &Ui, response: &Response, at: Rect) {
        let size = at.size().max(Vec2::splat(1.0));
        let share = |p: Pos2| {
            (
                f64::from((p.x - at.left()) / size.x),
                f64::from((p.y - at.top()) / size.y),
            )
        };
        if response.drag_started()
            && let Some(pressed) = ui.input(|input| input.pointer.press_origin())
        {
            let grip = self.grip(at, pressed);
            self.held = Some(Held {
                grip,
                from: self.asked.crop,
                at: pressed,
            });
        }
        if let (Some(held), Some(now)) = (self.held, response.interact_pointer_pos())
            && response.dragged()
        {
            let moved = now - held.at;
            let by = (f64::from(moved.x / size.x), f64::from(moved.y / size.y));
            let crop = held.grip.moved(held.from, by, share(held.at), self.least());
            if crop != self.asked.crop {
                self.crop_to(crop);
            }
        }
        if response.drag_stopped() {
            self.held = None;
        }

        let frame = self.asked.crop.within(at);
        let painter = ui.painter();
        if self.asked.crop != Crop::WHOLE {
            for outside in [
                Rect::from_min_max(at.min, pos2(at.right(), frame.top())),
                Rect::from_min_max(pos2(at.left(), frame.bottom()), at.max),
                Rect::from_min_max(pos2(at.left(), frame.top()), pos2(frame.left(), frame.bottom())),
                Rect::from_min_max(pos2(frame.right(), frame.top()), pos2(at.right(), frame.bottom())),
            ] {
                if outside.is_positive() {
                    painter.rect_filled(outside, 0.0, OUTSIDE);
                }
            }
        }
        // (As what's picked on the cloth is framed: a thin line in the
        // cloth's blue, white squares at its corners and balls at its
        // sides.)
        let line = Stroke::new(1.5, theme::ON_CLOTH);
        painter.rect_stroke(frame, 0.0, Stroke::new(1.0, theme::ON_CLOTH), StrokeKind::Middle);
        for corner in [
            frame.left_top(),
            frame.right_top(),
            frame.right_bottom(),
            frame.left_bottom(),
        ] {
            let square = Rect::from_center_size(corner, Vec2::splat(HANDLE));
            painter.rect(square, 1.0, Color32::WHITE, line, StrokeKind::Middle);
        }
        for side in [
            frame.center_top(),
            frame.right_center(),
            frame.center_bottom(),
            frame.left_center(),
        ] {
            painter.circle(side, HANDLE / 2.0, Color32::WHITE, line);
        }
        // The pointer says what a press would hold, and holds.
        let over = match self.held {
            Some(held) => Some((held.grip, true)),
            None => response.hover_pos().map(|pointer| (self.grip(at, pointer), false)),
        };
        if let Some((grip, held)) = over {
            ui.ctx().set_cursor_icon(grip.pointer(held));
        }
    }

    /// What a press at `pointer` holds of the frame, over the picture
    /// shown at `at`. Inside all of the picture, with all of it kept,
    /// that's a new part drawn out (there being nowhere to move it).
    fn grip(&self, at: Rect, pointer: Pos2) -> Grip {
        match Grip::at(self.asked.crop.within(at), pointer) {
            Grip::Inside if self.asked.crop == Crop::WHOLE => Grip::New,
            grip => grip,
        }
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
            size,
            original,
            picture,
        } = read(&file).unwrap();
        assert_eq!((picture.width(), picture.height()), (64, 32));
        assert_eq!(
            (design.name.as_str(), aspect, size, original.size),
            ("stripes", 0.5, [64, 32], [64, 32])
        );
        // Four fifths of the hoop across, about its middle.
        let bounds = design.object(photo).unwrap().bounds();
        assert_eq!((bounds.width(), bounds.height()), (80.0, 40.0));
        assert_eq!(bounds.center(), Point::ZERO);

        let asked = Asked {
            crop: Crop::WHOLE,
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
            way: Way::Photo,
            threads: 6,
            smallest: 1.4,
            lines: Some(2.0),
            bare: true,
            smoothing: 0.0,
            hue: 0.0,
            saturation: 0.0,
            brightness: 0.0,
            subject: false,
            ..as_shapes()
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

    /// A picture 240 by 160: a red disc and a blue bar on white, and a
    /// thin dark line under them.
    fn badge() -> Raster {
        Raster::from_fn(240, 160, |x, y| {
            let (x, y) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            if (x - 70.0).hypot(y - 70.0) <= 45.0 {
                [200, 30, 40, 255]
            } else if (140.0..220.0).contains(&x) && (40.0..100.0).contains(&y) {
                [20, 60, 160, 255]
            } else if (30.0..210.0).contains(&x) && (138.0..142.0).contains(&y) {
                [20, 20, 20, 255]
            } else {
                [255; 4]
            }
        })
    }

    /// What's asked of the badge made shapes, to begin with.
    fn as_shapes() -> Asked {
        Asked {
            crop: Crop::WHOLE,
            width: 60.0,
            reef: false,
            angle: 0.0,
            spacing: 2.0,
            winding: ReefLine::CORAL,
            loops: 1.2,
            detail: 1.0,
            contrast: 0.0,
            dark: false,
            background: None,
            way: Way::Shapes,
            threads: 6,
            smallest: 1.4,
            lines: Some(2.0),
            bare: true,
            smoothing: 0.0,
            hue: 0.0,
            saturation: 0.0,
            brightness: 0.0,
            subject: false,
            source: LineSource::Drawn,
            threshold: 50.0,
            faint: 50.0,
            shortest: 3.0,
            smoothness: 40.0,
            stitch: LineStitch::Run,
            length: 2.5,
            satin: 3.0,
            lines_bare: false,
            thread: Color::rgb(0x1F, 0x1F, 0x1F),
        }
    }

    /// What's asked of the badge made lines, to begin with: its dark line
    /// alone, darker than a fifth of white (the disc and the bar aren't).
    fn as_lines() -> Asked {
        Asked {
            way: Way::Lines,
            threshold: 20.0,
            thread: Color::rgb(0x2B, 0x6C, 0xC4),
            ..as_shapes()
        }
    }

    #[test]
    fn a_picture_is_made_lines_as_theyre_asked_for_in_a_design_of_their_own() {
        let aspect = 160.0 / 240.0;
        // The dark line under the disc and the bar, end to end (180 of
        // the 240 pixels across, so 45 mm of 60, 15 mm under the middle),
        // in the thread asked for and called as the design is.
        let (design, made) = lines(&badge(), "Badge", aspect, &as_lines());
        assert_eq!((design.name.as_str(), made.len()), ("Badge", 1));
        assert_eq!(made, design.objects.iter().map(|object| object.id).collect::<Vec<_>>());
        let line = &design.objects[0];
        assert_eq!((line.name.as_str(), line.thread), ("Badge", as_lines().thread));
        assert!(
            matches!(&line.stitch, Stitch::Run(run) if run.length == Some(2.5) && run.bean == 1),
            "{:?}",
            line.stitch
        );
        let bounds = line.bounds();
        assert!(
            (bounds.min.x + 22.5).abs() < 0.6 && (bounds.max.x - 22.5).abs() < 0.6,
            "{bounds:?}"
        );
        assert!((bounds.center().y - 15.0).abs() < 0.3, "{bounds:?}");
        // Lighter, the disc and the bar are strokes too: more lines, one
        // group called as the design is.
        let (more, made) = lines(
            &badge(),
            "Badge",
            aspect,
            &Asked {
                threshold: 50.0,
                ..as_lines()
            },
        );
        assert!(made.len() > 1, "{}", made.len());
        let group = more.objects[0].group.expect("they're one group");
        assert!((more.objects.iter()).all(|object| object.group == Some(group) && object.name == "Badge"));
        assert_eq!(more.group_info(group).unwrap().name, "Badge");
        // Sewn as it's asked: a bean stitch, or a satin as wide as the
        // line (a millimetre).
        let (bean, _) = lines(
            &badge(),
            "Badge",
            aspect,
            &Asked {
                stitch: LineStitch::Bean,
                ..as_lines()
            },
        );
        assert!(matches!(&bean.objects[0].stitch, Stitch::Run(run) if run.bean == 3));
        let satin = Asked {
            stitch: LineStitch::Satin,
            satin: 4.0,
            ..as_lines()
        };
        let (satin, _) = lines(&badge(), "Badge", aspect, &satin);
        assert!(
            matches!(&satin.objects[0].stitch, Stitch::Satin(s) if (s.width - 1.0).abs() < 0.3),
            "{:?}",
            satin.objects[0].stitch
        );
        // Of the part that's kept, the borders in it alone: of the badge's
        // left half, down to over its line, the disc's edge, a ring 45 mm
        // across about 5 mm right of the part's middle and 3 mm under it.
        let part = Crop {
            left: 0.0,
            top: 0.0,
            right: 0.5,
            bottom: 0.8,
        };
        let edges = Asked {
            crop: part,
            source: LineSource::Edges,
            ..as_lines()
        };
        let (disc, made) = lines(&badge(), "Badge", aspect_of(&badge(), part, aspect), &edges);
        assert_eq!(made.len(), 1);
        assert!(disc.objects[0].path.subpaths[0].closed);
        let bounds = disc.objects[0].bounds();
        assert!((bounds.width() - 45.0).abs() < 0.6, "{bounds:?}");
        assert!(bounds.center().distance(Point::new(5.0, 3.0)) < 0.5, "{bounds:?}");
        // And a picture with nothing in it to draw is no lines.
        let blank = Raster::from_fn(40, 40, |_, _| [255; 4]);
        let (design, made) = lines(&blank, "Blank", 1.0, &as_lines());
        assert!(made.is_empty() && design.objects.is_empty());
    }

    #[test]
    fn a_part_of_the_picture_is_all_thats_made_shapes_or_sewn_as_a_photo() {
        // The badge's left half, down to over its line: the disc alone,
        // 90 of its 120 pixels across, so 45 mm of 60.
        let part = Crop {
            left: 0.0,
            top: 0.0,
            right: 0.5,
            bottom: 0.8,
        };
        assert_eq!(part.pixels(240, 160), [0, 0, 120, 128]);
        let aspect = aspect_of(&badge(), part, 160.0 / 240.0);
        assert_eq!(aspect, 128.0 / 120.0);
        let asked = Asked {
            crop: part,
            ..as_shapes()
        };
        let (design, made) = shapes(&badge(), "Badge", aspect, &asked);
        assert_eq!(made.len(), 1);
        let disc = &design.objects[0];
        assert!(matches!(disc.stitch, Stitch::Fill(_)) && disc.thread.r > 150);
        let bounds = disc.bounds();
        assert!((bounds.width() - 45.0).abs() < 0.5, "{bounds:?}");
        // Its middle where the disc's is in the part: 70 of 120 pixels
        // across, so 5 mm right of the part's.
        assert!((bounds.center().x - 5.0).abs() < 0.5, "{bounds:?}");

        // As a photo, it's that part, a picture of its own, in a design
        // of its own: as tall for its width as the part.
        let (design, photo) = cropped_photo(&badge(), "Badge", part).unwrap();
        let Stitch::Photo(stitch) = &design.object(photo).unwrap().stitch else {
            panic!("a photo is sewn as one");
        };
        let picture = Raster::decode(design.image(stitch.image).unwrap().data()).unwrap();
        assert_eq!((picture.width(), picture.height()), (120, 128));
        assert_eq!(picture.pixel(70, 70), badge().pixel(70, 70));
        // A part's edges are kept within the picture, and a part is a
        // pixel at least.
        let past = Crop {
            left: -0.5,
            top: 0.99,
            right: 2.0,
            bottom: 0.995,
        };
        assert_eq!(past.pixels(240, 160), [0, 158, 240, 1]);
        assert_eq!(Crop::WHOLE.pixels(240, 160), [0, 0, 240, 160]);
    }

    #[test]
    fn a_pictures_colors_are_adjusted_and_smoothed_before_its_made_shapes() {
        let threads = |asked: &Asked| -> Vec<Color> {
            let (design, _) = shapes(&badge(), "Badge", 160.0 / 240.0, asked);
            design.objects.iter().map(|object| object.thread).collect()
        };
        let red = |threads: &[Color]| {
            *threads
                .iter()
                .find(|thread| u16::from(thread.r) > 2 * u16::from(thread.g.max(thread.b).max(20)))
                .expect("the red disc")
        };
        let before = threads(&as_shapes());
        let disc = red(&before);
        // A third of the way round, the red disc is green, and the blue
        // bar red.
        let turned = threads(&Asked {
            hue: 120.0,
            ..as_shapes()
        });
        assert_eq!(turned.len(), before.len());
        assert!(
            turned.iter().any(|thread| thread.g > 150 && thread.r < 80),
            "{turned:?}"
        );
        assert!(turned.iter().all(|thread| *thread != disc), "{turned:?}");
        // Without saturation, every thread is a gray; darker, the disc's
        // thread is half as light.
        let gray = threads(&Asked {
            saturation: -100.0,
            ..as_shapes()
        });
        assert!(
            gray.iter()
                .all(|thread| thread.r.abs_diff(thread.g) < 6 && thread.g.abs_diff(thread.b) < 6),
            "{gray:?}"
        );
        let darker = red(&threads(&Asked {
            brightness: -50.0,
            ..as_shapes()
        }));
        assert!(darker.r.abs_diff(disc.r / 2) < 8, "{darker:?} of {disc:?}");
        // Smoothed by 2 mm (4 pixels each way, at a quarter of a
        // millimetre a pixel), the line, a millimetre wide, is gone.
        let (smoothed, _) = shapes(
            &badge(),
            "Badge",
            160.0 / 240.0,
            &Asked {
                smoothing: 2.0,
                ..as_shapes()
            },
        );
        assert_eq!(smoothed.objects.len(), 2);
        assert!(
            smoothed
                .objects
                .iter()
                .all(|object| matches!(object.stitch, Stitch::Fill(_)))
        );
    }

    #[test]
    fn a_picture_is_made_shapes_as_theyre_asked_for_in_a_design_of_their_own() {
        let asked = as_shapes();
        let kinds = |design: &Design| {
            let of =
                |wanted: fn(&Stitch) -> bool| design.objects.iter().filter(|object| wanted(&object.stitch)).count();
            (
                of(|stitch| matches!(stitch, Stitch::Fill(_))),
                of(|stitch| matches!(stitch, Stitch::Satin(_))),
                of(|stitch| matches!(stitch, Stitch::Run(_))),
            )
        };
        // The disc and the bar are filled, each in its thread, and the
        // line (a millimetre wide) is a satin column: the white they're
        // on is left as cloth. They're one group, called as the design
        // is, about the middle of the hoop.
        let (design, made) = shapes(&badge(), "Badge", 160.0 / 240.0, &asked);
        assert_eq!(
            (design.name.as_str(), made.len(), kinds(&design)),
            ("Badge", 3, (2, 1, 0))
        );
        assert_eq!(made, design.objects.iter().map(|object| object.id).collect::<Vec<_>>());
        assert!(design.objects.iter().all(|object| object.name == "Badge"));
        let group = design.objects[0].group.expect("they're one group");
        assert!(design.objects.iter().all(|object| object.group == Some(group)));
        assert_eq!(design.group_info(group).unwrap().name, "Badge");
        let bounds = (design.objects.iter())
            .map(|object| object.bounds())
            .reduce(|all, one| all.union(one))
            .unwrap();
        assert!(bounds.width() < 60.0 && bounds.height() < 40.0, "{bounds:?}");
        assert!(bounds.center().distance(Point::ZERO) < 4.0, "{bounds:?}");
        assert!(plan::plan(&design).stitch_count() > 500);

        // Wider, they're that much larger; with its ground sewn there's
        // a fill more, as wide as the picture.
        let wide = Asked { width: 90.0, ..asked };
        let (larger, _) = shapes(&badge(), "Badge", 160.0 / 240.0, &wide);
        let across = |design: &Design| design.objects[0].bounds().width();
        assert!((across(&larger) / across(&design) - 1.5).abs() < 0.02);
        let (whole, _) = shapes(&badge(), "Badge", 160.0 / 240.0, &Asked { bare: false, ..asked });
        assert_eq!(kinds(&whole), (3, 1, 0));
        assert!((whole.objects[0].bounds().width() - 60.0).abs() < 0.3);

        // With nothing sewn as a line, or only what's narrower than
        // it is, the line is filled as the others are.
        for lines in [None, Some(0.9)] {
            let (plain, _) = shapes(&badge(), "Badge", 160.0 / 240.0, &Asked { lines, ..asked });
            assert_eq!(kinds(&plain), (3, 0, 0), "{lines:?}");
        }
        // One thread for two: the nearest colors are sewn as one.
        let (fewer, _) = shapes(&badge(), "Badge", 160.0 / 240.0, &Asked { threads: 2, ..asked });
        let threads = |design: &Design| {
            let mut threads: Vec<Color> = design.objects.iter().map(|object| object.thread).collect();
            threads.dedup();
            threads.len()
        };
        assert_eq!((threads(&design), threads(&fewer)), (3, 2));
        // A shape under the smallest kept is left out: at five
        // millimetres, nothing's changed of shapes this large.
        let (coarse, _) = shapes(&badge(), "Badge", 160.0 / 240.0, &Asked { smallest: 5.0, ..asked });
        assert_eq!(kinds(&coarse).0, 2);

        // And a picture with nothing in it but its ground is no shapes.
        let blank = Raster::from_fn(40, 40, |_, _| [255; 4]);
        let (design, made) = shapes(&blank, "Blank", 1.0, &asked);
        assert!(made.is_empty() && design.objects.is_empty());
    }

    #[test]
    fn a_picture_larger_than_is_any_use_is_kept_smaller() {
        let large = Raster::from_fn(5000, 10, |x, _| {
            if x < 2500 {
                [10, 10, 10, 255]
            } else {
                [240, 240, 240, 255]
            }
        });
        let smaller = kept(large);
        assert_eq!((smaller.width(), smaller.height()), (4096, 9));
        assert_eq!(
            (smaller.pixel(100, 4), smaller.pixel(4000, 4)),
            ([10, 10, 10, 255], [240, 240, 240, 255])
        );
        let small = kept(badge());
        assert_eq!((small.width(), small.height()), (240, 160));
    }
}
