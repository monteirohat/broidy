//! A lesson saved as a video.
//!
//! The video is made out of sight: a copy of the app, on a thread of
//! its own, is given the lesson and carries it out from its first step
//! as the window would, drawn by the graphics card into a picture with
//! no window, and each frame of it is read back and written to the
//! file. The window stays the person's meanwhile.
//!
//! What a file is written by: a GIF by the app itself ([`gif`]); an MP4
//! by the Mac's own writer, or elsewhere by a program named ffmpeg
//! where one is on the PATH ([`mp4`]).

pub mod gif;
pub mod here;
pub mod look;
pub mod mp4;
pub mod screen;

pub use look::Shape;

/// A frame of a video as it's made: its dots (four bytes each), its
/// size, when it is in the video, the part of the copy's window the
/// camera is on, and where the teacher's pointer is in that window and
/// whether it's pressing.
pub struct Shot<'a> {
    pub rgba: &'a [u8],
    pub size: [u32; 2],
    pub at: f64,
    pub seen: egui::Rect,
    pub pointer: Option<egui::Pos2>,
    pub pressing: bool,
}

/// What's shown each frame of a video.
pub type Frames = Arc<dyn Fn(&Shot<'_>) + Send + Sync>;

use crate::app::App;
use crate::rehearsal::{Each, Staged};
use eframe::egui;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

/// Which kind of file a video is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Mp4,
    Gif,
}

/// What an MP4 is written by on this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Way {
    /// The Mac's own writer.
    Mac,
    /// A program named ffmpeg, found on the PATH: where it is.
    Ffmpeg(PathBuf),
    /// Nothing: a video is a GIF here.
    None,
}

impl Way {
    /// As this computer has it.
    pub fn here() -> Way {
        if cfg!(target_os = "macos") {
            return Way::Mac;
        }
        let found = std::env::var_os("PATH").and_then(|path| mp4::ffmpeg_on(&path));
        found.map_or(Way::None, Way::Ffmpeg)
    }

    pub fn makes_mp4(&self) -> bool {
        *self != Way::None
    }
}

/// How the app makes a video.
#[derive(Clone)]
pub struct Means {
    pub way: Way,
    /// (For a test: to look into the copy, or to hold it where it is.)
    pub each: Option<Each>,
    /// (For a test: each frame of the video as it's made, its dots
    /// (red, green, blue, alpha), its size and when it's shown.)
    pub frames: Option<Frames>,
}

impl Default for Means {
    fn default() -> Means {
        Means {
            way: Way::here(),
            each: None,
            frames: None,
        }
    }
}

/// The name a lesson's video is offered under: the lesson's title, with
/// what a file's name can't have made spaces; `generic` where nothing
/// is left of it.
pub fn name_for(title: Option<&str>, generic: &str) -> String {
    let spaced: String = (title.unwrap_or_default().chars())
        .map(|letter| match letter {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            letter if letter.is_control() => ' ',
            letter => letter,
        })
        .collect();
    let name = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = name.trim_matches(|letter| letter == '.' || letter == ' ');
    match name.is_empty() {
        true => generic.to_string(),
        false => name.to_string(),
    }
}

/// What a file of another kind than a video's own ends in: an ending
/// that gives way to the video's. (Any other is part of the name.)
const OTHER_KINDS: [&str; 12] = [
    "mp4", "gif", "mov", "m4v", "avi", "mkv", "webm", "wmv", "mpg", "mpeg", "png", "jpg",
];

/// A file's name ending as its kind does: put after a name with no
/// ending of a kind, in place of one that has.
fn ending(chosen: &Path, with: &str) -> PathBuf {
    let ends = (chosen.extension())
        .map(|ending| ending.to_string_lossy().to_lowercase())
        .filter(|ending| OTHER_KINDS.contains(&ending.as_str()));
    match ends {
        Some(_) => chosen.with_extension(with),
        None => {
            let mut name = chosen.as_os_str().to_os_string();
            name.push(format!(".{with}"));
            PathBuf::from(name)
        }
    }
}

fn ends_in(chosen: &Path, with: &str) -> bool {
    (chosen.extension()).is_some_and(|ending| ending.to_string_lossy().eq_ignore_ascii_case(with))
}

/// The file a video is written to and its kind, from the file chosen:
/// one named `.gif` is a GIF; any other an MP4 where one can be made
/// here, its name ending so, and a GIF where not.
pub fn kind_for(chosen: &Path, way: &Way) -> (PathBuf, Kind) {
    if ends_in(chosen, "gif") {
        return (chosen.to_path_buf(), Kind::Gif);
    }
    match way.makes_mp4() {
        true if ends_in(chosen, "mp4") => (chosen.to_path_buf(), Kind::Mp4),
        true => (ending(chosen, "mp4"), Kind::Mp4),
        false => (ending(chosen, "gif"), Kind::Gif),
    }
}

/// The name a video is written under until it's whole: beside where
/// it's to be, out of sight there, ending as it will.
pub fn making_beside(to: &Path) -> PathBuf {
    let name = to.file_name().unwrap_or_default().to_string_lossy();
    to.with_file_name(format!(".making-{}-{name}", std::process::id()))
}

/// How much longer a video takes, as it's said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    Few,
    Seconds(u32),
    Minute,
    Minutes(u32),
}

/// How much longer, from how long it has taken (seconds) to come how
/// far (0 to 1): nothing until there's something to go by.
pub fn left(taken: f64, share: f32) -> Option<Left> {
    if taken < 1.5 || share <= 0.04 || share >= 1.0 {
        return None;
    }
    let more = taken * f64::from(1.0 - share) / f64::from(share);
    Some(match more {
        more if more < 8.0 => Left::Few,
        more if more < 52.0 => Left::Seconds((((more / 5.0).round() * 5.0) as u32).max(10)),
        more if more < 90.0 => Left::Minute,
        more => Left::Minutes(((more / 60.0).round() as u32).max(2)),
    })
}

/// How many frames a second a video has, at most: every second drawing
/// of the copy, whose clock goes on by a sixtieth of a second at each.
pub const RATE: f64 = 30.0;
const TICK: f64 = 1.0 / 60.0;

/// The drawings a copy makes before its lesson begins and anything is
/// kept of it: the window settles in them.
const WARM: usize = 8;

/// How long a video stays on what the lesson left, at its end.
pub const TAIL: f64 = 1.9;

/// How long a video is made for, before it's given up.
pub(crate) const GIVES_UP: Duration = Duration::from_secs(15 * 60);

/// How large a video's frame is, in dots, of a window so large in
/// points and drawn at so many dots a point: the window's own dots,
/// or half as many each way where it's drawn at 1.75 a point or more,
/// or is wider than 3840; each side even, as a video has them.
pub fn frame_of(size: egui::Vec2, pixels_per_point: f32) -> [u32; 2] {
    let mut dots = size * pixels_per_point;
    if pixels_per_point >= 1.75 || dots.x > 3840.0 {
        dots *= 0.5;
    }
    let even = |dots: f32| ((dots.round() as u32) / 2 * 2).max(2);
    [even(dots.x), even(dots.y)]
}

/// A video to make.
#[derive(Clone)]
pub struct Asked {
    /// The window as it was when the lesson began.
    pub staged: Arc<Staged>,
    /// The lesson as `teach` takes it: its `steps`, all of them.
    pub lesson: Value,
    /// Where the video goes, and which kind of file it is.
    pub to: PathBuf,
    pub kind: Kind,
    /// The shape it's made in.
    pub shape: Shape,
    /// What the card it opens on says: the lesson's `video_title`, or
    /// else its title. (None, or nothing in it: no card.)
    pub card: Option<String>,
    /// Whether the pointer jumps from one place to the next: Quick Cuts.
    pub quick: bool,
}

/// Why no video was made.
#[derive(Clone, Debug, PartialEq)]
pub enum Failed {
    /// A step couldn't be shown by the copy: which, and why, as the
    /// window says it.
    Step(usize, String),
    /// The copy reached for this: something a copy never does.
    Reached(&'static str),
    /// Nothing here draws without a window: why.
    NoScreen(String),
    TooLong,
    Why(String),
    /// It was told to stop.
    Stopped,
}

/// How the making of a video stands: nothing the app shows, kept for
/// what a test says where one is slow or stands still.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    /// What draws it ([`screen::Screen::drawn_by`]), and what writes it.
    pub drawn_by: String,
    pub written_by: String,
    /// The lesson is being played ahead, with no frame drawn.
    pub ahead: bool,
    /// How many times the copy (or, of one recorded in the window, the
    /// window) was drawn for it, and how many frames were made.
    pub drawings: u64,
    pub frames: u64,
    /// The video's own clock, and since when it has stayed on what the
    /// lesson left: seconds of the video.
    pub clock: f64,
    pub tail: Option<f64>,
    /// The computer's seconds so far: the copy laid out, the frames
    /// drawn and read back, the frames looked at by a test that asked
    /// for each ([`Means::frames`]), the frames written; and all of it.
    pub laid: f64,
    pub drawn: f64,
    pub looked: f64,
    pub written: f64,
    pub lasted: f64,
}

impl std::fmt::Display for Told {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let each = |seconds: f64| seconds / self.frames.max(1) as f64;
        let end = match self.tail {
            Some(since) => format!("its end held since {since:.2} s"),
            None => "its end not come to".to_string(),
        };
        write!(
            f,
            "{}: {} drawings and {} frames in {:.1} s ({:.3} s a frame drawn and read back, {:.3} s written, \
             {:.3} s looked at by the test, {:.3} s a drawing laid out); the video at {:.2} s, {end}; drawn by {}; \
             written as {}",
            if self.ahead { "played ahead" } else { "being made" },
            self.drawings,
            self.frames,
            self.lasted,
            each(self.drawn),
            each(self.written),
            each(self.looked),
            self.laid / self.drawings.max(1) as f64,
            self.clock,
            self.drawn_by,
            self.written_by,
        )
    }
}

/// What writes a video of a kind, said for [`Told`].
fn written_by(kind: Kind, way: &Way) -> String {
    match (kind, way) {
        (Kind::Gif, way) => format!("a GIF, by the app (what would write an MP4 here: {way:?})"),
        (Kind::Mp4, way) => format!("an MP4, by {way:?}"),
    }
}

/// What the copy and the window have between them.
struct Shared {
    /// How its making stands, and a number that's another whenever it
    /// has gone on.
    told: std::sync::Mutex<Told>,
    went: std::sync::atomic::AtomicU64,
    stop: AtomicBool,
    /// How far the video has come, 0 to 1: the bits of an f32.
    share: AtomicU32,
    /// How many stays its camera has off the cloth, and how often it
    /// has set off for somewhere else so far.
    stays: AtomicU32,
    moves: AtomicU32,
}

impl Shared {
    fn came(&self, share: f32) {
        self.share.store(share.to_bits(), Ordering::SeqCst);
    }
}

/// What a video is written by.
enum Sink {
    Gif(Box<gif::Gif<std::io::BufWriter<std::fs::File>>>),
    #[cfg(target_os = "macos")]
    Mac(mp4::mac::Written),
    Piped(mp4::Piped),
}

impl Sink {
    fn new(kind: Kind, way: &Way, size: [u32; 2], to: &Path) -> Result<Sink, String> {
        match (kind, way) {
            (Kind::Gif, _) => {
                let file = std::fs::File::create(to).map_err(|why| why.to_string())?;
                let gif = gif::Gif::new(std::io::BufWriter::new(file), size[0], size[1]);
                Ok(Sink::Gif(Box::new(gif.map_err(|why| why.to_string())?)))
            }
            #[cfg(target_os = "macos")]
            (Kind::Mp4, Way::Mac) => Ok(Sink::Mac(mp4::mac::Written::new((size[0], size[1]), to)?)),
            (Kind::Mp4, Way::Ffmpeg(ffmpeg)) => Ok(Sink::Piped(mp4::Piped::new(ffmpeg, (size[0], size[1]), to)?)),
            (Kind::Mp4, _) => Err("Nothing here writes an MP4.".into()),
        }
    }

    fn frame(&mut self, rgba: &[u8], at: f64) -> Result<(), String> {
        match self {
            Sink::Gif(gif) => gif.frame(rgba, at).map_err(|why| why.to_string()),
            #[cfg(target_os = "macos")]
            Sink::Mac(written) => written.frame(rgba, at),
            Sink::Piped(piped) => piped.frame(rgba, at),
        }
    }

    fn finish(self, end: f64) -> Result<(), String> {
        match self {
            Sink::Gif(gif) => {
                let mut file = gif.finish(end).map_err(|why| why.to_string())?;
                std::io::Write::flush(&mut file).map_err(|why| why.to_string())
            }
            #[cfg(target_os = "macos")]
            Sink::Mac(written) => written.finish(end),
            Sink::Piped(piped) => piped.finish(end),
        }
    }
}

/// The file a video is written as until it's whole: taken away when
/// this is let go of, where it's still there.
struct Making(PathBuf);

impl Drop for Making {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// What a drawing of a copy is told: when it is, and how large and how
/// finely it's drawn.
fn input(at: f64, size: egui::Vec2, pixels_per_point: f32, theme: egui::Theme) -> egui::RawInput {
    let mut input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        time: Some(at),
        predicted_dt: TICK as f32,
        focused: true,
        system_theme: Some(theme),
        ..egui::RawInput::default()
    };
    if let Some(viewport) = input.viewports.get_mut(&egui::ViewportId::ROOT) {
        viewport.native_pixels_per_point = Some(pixels_per_point);
        viewport.focused = Some(true);
    }
    input
}

/// The names a step uses that a video may say under its sentence: its
/// tools, the commands it chooses from the menus, its panels.
fn names(step: &crate::lesson::Step) -> Vec<String> {
    use crate::lesson::Does;
    (step.actions.iter())
        .filter_map(|action| match &action.does {
            Does::Tool(tool) => Some(tool.name().to_string()),
            Does::Menu { path, .. } => path.last().cloned(),
            Does::Panel(panel) => Some(panel.title().to_string()),
            _ => None,
        })
        .collect()
}

/// What each step of a lesson is shown with, in a video's band.
fn worded(staged: &Staged, lesson: &Value) -> Vec<look::Words> {
    let pictures: Vec<PathBuf> = staged.pictures.iter().map(|picture| picture.path.clone()).collect();
    let window = crate::lesson::Window {
        design: &staged.design,
        joining: false,
        pictures: &pictures,
        own: true,
    };
    if let Ok(crate::lesson::Call::Steps(given)) = crate::lesson::read(lesson, &window) {
        let words = |step: &crate::lesson::Step| look::Words::of(&step.say, &names(step));
        return given.steps.iter().map(words).collect();
    }
    let steps = (lesson.get("steps").and_then(Value::as_array).cloned()).unwrap_or_default();
    let words = |step: &Value| look::Words::of(step["say"].as_str().unwrap_or_default(), &[]);
    steps.iter().map(words).collect()
}

/// How long a video aims to be, in seconds; how long before that it
/// aims to have the lesson over, besides its end's 1.9 s; and the
/// slowest and the fastest a lesson is shown in one.
pub const AIM: f64 = 60.0;
const MARGIN: f64 = 1.5;
pub const PACES: (f32, f32) = (1.25, 2.5);

/// How long a step is taken to last at the pace of 1, before it's
/// been shown: its sentence's pause (0.6 s at most where it does
/// something, as a video has it), 1.8 s for each thing it does, 1.1 s
/// for each note, and 0.7 s besides.
pub fn guess(step: &Value) -> f64 {
    let letters = step["say"].as_str().map_or(0, |say| say.trim().chars().count()) as f64;
    let actions = step["do"].as_array().map_or(&[][..], Vec::as_slice);
    if actions.is_empty() {
        return (1.2 + 0.045 * letters).min(9.0) + 0.7;
    }
    let notes = (actions.iter())
        .filter(|action| action.get("tip").is_some_and(Value::is_string))
        .count();
    (0.35 + 0.02 * letters).min(0.6) + 1.8 * actions.len() as f64 + 1.1 * notes as f64 + 0.7
}

/// The pace the steps left are shown at: what brings a video to its
/// aim, so much of the steps being left (seconds at the pace of 1) and
/// the video so long so far; within the slowest and the fastest; and
/// never under the speed the lesson's bar is set to.
pub fn pace(left: f64, so_far: f64, bars: f32) -> f32 {
    let room = AIM - TAIL - MARGIN - so_far;
    let needed = if room > 0.0 { (left / room) as f32 } else { PACES.1 };
    needed.max(bars).clamp(PACES.0, PACES.1)
}

/// The lesson as a video shows it. Put right (`right`), a step that
/// `fixes` an earlier one is left out and the earlier one is done as
/// it says, with its sentence where it gives one; as shown, every
/// step is done as it was. Either way steps that only say something,
/// or only point, are left out, unless none would be left; and no
/// step keeps its `fixes`.
pub fn shown_in_video(lesson: &Value, right: bool) -> Value {
    let mut steps: Vec<Value> = lesson["steps"].as_array().cloned().unwrap_or_default();
    let mut out = vec![false; steps.len()];
    for at in 0..steps.len() {
        if !right {
            break;
        }
        let fixes = steps[at]["fixes"].clone();
        let earlier = (fixes["step"].as_u64())
            .map(|step| step as usize)
            .filter(|step| (1..=at).contains(step));
        let instead = fixes["do"].as_array().filter(|actions| !actions.is_empty());
        let (Some(earlier), Some(instead)) = (earlier, instead) else {
            continue;
        };
        let Some(step) = steps[earlier - 1].as_object_mut() else {
            continue;
        };
        step.insert("do".into(), Value::Array(instead.clone()));
        if let Some(say) = fixes["say"].as_str().map(str::trim).filter(|say| !say.is_empty()) {
            step.insert("say".into(), say.into());
        }
        out[at] = true;
    }
    // (What only says something, or only points, does nothing.)
    let does = |step: &Value| {
        (step["do"].as_array()).is_some_and(|actions| actions.iter().any(|action| action.get("point").is_none()))
    };
    let any = steps.iter().zip(&out).any(|(step, out)| !out && does(step));
    let kept = (steps.into_iter().zip(out))
        .filter(|(step, out)| !out && (!any || does(step)))
        .map(|(mut step, _)| {
            if let Some(step) = step.as_object_mut() {
                step.remove("fixes");
            }
            step
        })
        .collect();
    let mut shown = lesson.clone();
    if let Some(shown) = shown.as_object_mut() {
        shown.insert("steps".into(), Value::Array(kept));
    }
    shown
}

/// How long a video's pointer takes to go at the end.
const POINTER_GOES: f64 = 0.35;
/// Makes a video of a lesson on a copy of the app, on this thread,
/// which is the copy's until it's over.
fn run(asked: &Asked, means: &Means, shared: &Shared) -> Result<(), Failed> {
    let _marked = crate::rehearsal::Marked::new();
    let began = Instant::now();
    // Where a step puts an earlier one right, the lesson is shown put
    // right; and where that can't be shown, as it was shown, whole.
    let steps = asked.lesson.get("steps").and_then(Value::as_array);
    let fixed = steps.is_some_and(|steps| {
        steps
            .iter()
            .any(|step| step.get("fixes").is_some_and(|fixes| !fixes.is_null()))
    });
    if fixed {
        match run_twice(asked, &shown_in_video(&asked.lesson, true), means, shared, began) {
            Err(Failed::Step(..) | Failed::Why(_)) => {}
            over => return over,
        }
    }
    run_twice(asked, &shown_in_video(&asked.lesson, false), means, shared, began)
}

/// Plays the lesson ahead on a copy, with no frame drawn, to know where
/// the teacher will stay off the cloth; then makes the video on another
/// copy, its camera coming in for those stays.
fn run_twice(asked: &Asked, lesson: &Value, means: &Means, shared: &Shared, began: Instant) -> Result<(), Failed> {
    let (track, layout, cloth) = run_once(asked, lesson, means, shared, began, None)?;
    let stays = layout.stays(cloth, &track);
    shared.stays.store(stays.len() as u32, Ordering::SeqCst);
    shared.moves.store(0, Ordering::SeqCst);
    run_once(asked, lesson, means, shared, began, Some(&stays)).map(|_| ())
}

/// What a lesson played ahead leaves: each of its moments, how the
/// video is laid out, and where the cloth is in the copy's window.
type Ahead = (Vec<look::Moment>, look::Layout, egui::Rect);

/// Plays a lesson as it's to be shown in a video, on a copy: ahead,
/// with no frame drawn (`stays` None), or making the video, with the
/// camera's stays known.
fn run_once(
    asked: &Asked,
    lesson: &Value,
    means: &Means,
    shared: &Shared,
    began: Instant,
    stays: Option<&[look::Stay]>,
) -> Result<Ahead, Failed> {
    let ahead = stays.is_none();
    let staged = &asked.staged;
    let mut screen = screen::Screen::new().map_err(Failed::NoScreen)?;
    // (How it stands, for whoever asks: what draws it and writes it, and
    // the computer's seconds each part of it has taken.)
    if let Ok(mut told) = shared.told.lock() {
        *told = Told {
            drawn_by: screen.drawn_by(),
            written_by: written_by(asked.kind, &means.way),
            ahead,
            ..Told::default()
        };
    }
    let (mut frames_made, mut laid_for, mut drawn_for) = (0u64, 0.0f64, 0.0f64);
    let (mut looked_for, mut written_for) = (0.0f64, 0.0f64);
    // What the video says: each step's words, the card it opens on,
    // and the line it closes on.
    let said = &crate::words::words().teach.video;
    let words = worded(staged, lesson);
    let card = asked.card.as_deref().map(str::trim).filter(|card| !card.is_empty());
    let card_lasts = card.map_or(0.0, look::card_lasts);
    let closing = look::Words {
        main: said.closing[look::closing_of(card.unwrap_or_default(), words.len(), said.closing.len())].to_string(),
        under: String::new(),
    };
    // The frame, and the drawing of its own that's over the window in
    // it: laid out once, for every sentence it will show.
    let shape = asked.shape;
    let frame = shape.frame(staged.size, staged.pixels_per_point);
    let points = look::Layout::points_of(shape, staged.size, frame);
    let fine = frame[0] as f32 / points.x;
    let over = egui::Context::default();
    crate::theme::apply(&over);
    let mut laid = None;
    {
        let mut all = words.clone();
        all.push(closing.clone());
        let egui::FullOutput {
            shapes,
            textures_delta: mut its,
            pixels_per_point,
            ..
        } = over.run_ui(input(0.0, points, fine, staged.theme), |ui| {
            laid = Some(look::Layout::of(ui.painter(), shape, staged.size, frame, &all));
        });
        let drawn = screen::Drawn {
            ctx: &over,
            shapes,
            pixels_per_point,
            size: frame,
        };
        let warmed = screen.frame(drawn, &its);
        its.clear();
        warmed.map_err(Failed::Why)?;
    }
    let layout = laid.ok_or_else(|| Failed::Why("The video couldn't be laid out.".into()))?;
    // The copy: its window drawn at two dots a point at least (it's
    // looked at more closely than a window is), as far as the graphics
    // card draws a picture that large.
    let ctx = egui::Context::default();
    ctx.set_os(staged.os);
    let mut app = App::rehearsing(&ctx, staged);
    app.filmed(screen.state());
    let most = screen.state().device.limits().max_texture_dimension_2d as f32;
    let longest = layout.window.x.max(layout.window.y).max(1.0);
    let dense = staged.pixels_per_point.max(2.0).min(most / longest).max(0.5);
    let window = [
        (layout.window.x * dense).round() as u32,
        (layout.window.y * dense).round() as u32,
    ];
    let making = Making(making_beside(&asked.to));
    let _ = std::fs::remove_file(&making.0);
    let mut sink = match ahead {
        true => None,
        false => Some(Sink::new(asked.kind, &means.way, frame, &making.0).map_err(Failed::Why)?),
    };
    // The lesson's own time, which goes at its pace and not while the
    // camera is waited for; and each moment of it, played ahead.
    let mut taught = 0.0f64;
    let mut track: Vec<look::Moment> = Vec::new();
    let its_steps = (lesson.get("steps").and_then(Value::as_array).cloned()).unwrap_or_default();
    let steps = its_steps.len();
    // The pace the steps from one on are shown at, the video being as
    // long as it is by then: never under the speed of the lesson's bar.
    let bars = staged.settings.lesson_speed();
    let paced = |from: usize, so_far: f64| {
        let left: f64 = its_steps.iter().skip(from.saturating_sub(1)).map(guess).sum();
        Some(pace(left, so_far, bars))
    };
    app.teacher.quick = asked.quick;
    app.teacher.pace = paced(1, card_lasts);
    let mut calls = Vec::new();
    // How many drawings of the copy there have been; the video's own
    // clock, in sixtieths and in seconds, which stops while the
    // teacher waits for something; whether the copy has been given the
    // lesson; which step's words are up, and since when; and since
    // when the video has stayed on what the lesson left.
    let (mut drawings, mut ticks, mut clock) = (0usize, 0u64, 0.0f64);
    let mut given = false;
    // The camera: where it is, where it's going, and for how long the
    // lesson has stayed for it.
    let whole = egui::Rect::from_min_size(egui::Pos2::ZERO, layout.window);
    let mut camera: Option<look::Camera> = None;
    let mut aim = whole;
    let mut stayed = 0.0f64;
    // (The first step's words come in as the card clears, before the
    // copy has the lesson.)
    let mut worded_since = (1usize, card.map_or(0.0, look::card_clears));
    let mut tail: Option<f64> = None;
    let mut gone = false;
    loop {
        if shared.stop.load(Ordering::SeqCst) {
            return Err(Failed::Stopped);
        }
        if began.elapsed() > GIVES_UP {
            return Err(Failed::TooLong);
        }
        let at = drawings as f64 * TICK;
        if given && !app.teacher.stay {
            taught += TICK * f64::from(app.teacher.pace.unwrap_or(1.0));
        }
        let mut input_now = input(at, layout.window, dense, staged.theme);
        if tail.is_some() && !gone {
            // (The lesson's over: the pointer leaves the window, and
            // the tool's mark beside it with it.)
            input_now.events.push(egui::Event::PointerGone);
            gone = true;
        }
        let laying = Instant::now();
        let egui::FullOutput {
            shapes,
            mut textures_delta,
            pixels_per_point,
            ..
        } = ctx.run_ui(input_now, |ui| app.draw(ui));
        screen.takes(&textures_delta);
        laid_for += laying.elapsed().as_secs_f64();
        drawings += 1;
        let lead = drawings <= WARM;
        let standing = app.lesson().filter(|_| given);
        if let Some(standing) = &standing
            && standing.step != worded_since.0
        {
            worded_since = (standing.step, clock);
            app.teacher.pace = paced(standing.step, clock);
        }
        // What the teacher waits for isn't in the video: its clock
        // stops, and no frame is made.
        let runs = !lead && !(given && tail.is_none() && app.lesson_waits());
        // The camera goes to where the teacher is headed, and the
        // lesson stays where it is until that's in the picture (for
        // two and a half seconds at most).
        let room = app.teacher.room;
        let headed = app.lesson_headed().filter(|_| given && tail.is_none());
        if ahead && given && tail.is_none() {
            let (off, menu, last) = app.lesson_off_cloth(&ctx);
            track.push(look::Moment {
                at: taught,
                lasts: if runs { TICK } else { 0.0 },
                headed,
                off,
                menu,
                last,
            });
        }
        let mut now = camera.unwrap_or_else(|| look::Camera::at(layout.aim(room, None, whole)));
        if camera.is_none() {
            aim = now.seen();
        }
        // (In a stay, on what the stay shows; out of one, at rest, or
        // along with the teacher where it's headed out of the picture.)
        let stay = (stays.unwrap_or_default().iter())
            .find(|stay| headed.is_some() && (stay.from - 1e-6..=stay.to + 1e-6).contains(&taught));
        let was = aim;
        aim = match stay {
            Some(stay) => stay.seen,
            None => layout.aim(room, headed.filter(|_| !ahead), aim),
        };
        if aim != was && !ahead {
            shared.moves.fetch_add(1, Ordering::SeqCst);
        }
        if runs && !ahead {
            now.goes(aim, whole, TICK as f32);
        }
        // (Within a point of where it's going, it's there.)
        let near = now.seen();
        let there = (near.center() - aim.center()).length() < 1.0 && (near.width() - aim.width()).abs() < 1.0;
        if there {
            now = look::Camera::at(aim);
        }
        camera = Some(now);
        let seen_now = now.seen();
        let out = headed.is_some_and(|to| !seen_now.contains(to));
        let waits = (out || stay.is_some_and(|stay| stay.waits)) && !there && stayed < 2.5 && !ahead;
        stayed = if waits { stayed + TICK } else { 0.0 };
        app.teacher.stay = waits;
        let mut taken = Ok(());
        if runs && ticks % 2 == 0 && !ahead {
            let drawing = Instant::now();
            let seen = screen.window(screen::Drawn {
                ctx: &ctx,
                shapes,
                pixels_per_point,
                size: window,
            });
            // What's over the window in this frame.
            let camera = seen_now;
            let told = look::Told {
                words: match (tail, &standing) {
                    (Some(since), _) => Some((&closing, clock - since)),
                    (None, Some(standing)) => (standing.step.checked_sub(1))
                        .and_then(|step| words.get(step))
                        .map(|words| (words, clock - worded_since.1)),
                    (None, None) => (words.first())
                        .filter(|_| clock >= worded_since.1)
                        .map(|words| (words, clock - worded_since.1)),
                },
                card: card.filter(|_| clock < card_lasts).map(|card| {
                    let (words, ground) = look::card_at(card, clock);
                    (card, words, ground)
                }),
                pointer: standing.as_ref().map(|standing| {
                    let strength = match tail {
                        Some(since) => 1.0 - ((clock - since) / POINTER_GOES).clamp(0.0, 1.0) as f32,
                        None => 1.0,
                    };
                    (standing.pointer, strength)
                }),
            };
            let egui::FullOutput {
                shapes,
                textures_delta: mut its,
                pixels_per_point,
                ..
            } = over.run_ui(input(clock, points, fine, staged.theme), |ui| {
                look::paint(ui.painter(), &layout, seen, camera, &told);
            });
            let drawn = screen::Drawn {
                ctx: &over,
                shapes,
                pixels_per_point,
                size: frame,
            };
            let rgba = screen.frame(drawn, &its);
            its.clear();
            drawn_for += drawing.elapsed().as_secs_f64();
            taken = rgba.and_then(|rgba| {
                let looking = Instant::now();
                if let Some(frames) = &means.frames {
                    frames(&Shot {
                        rgba: &rgba,
                        size: frame,
                        at: clock,
                        seen: camera,
                        pointer: standing.as_ref().map(|standing| standing.pointer),
                        pressing: standing.as_ref().is_some_and(|standing| standing.pressing),
                    });
                }
                looked_for += looking.elapsed().as_secs_f64();
                let writing = Instant::now();
                let written = sink.as_mut().map_or(Ok(()), |sink| sink.frame(&rgba, clock));
                written_for += writing.elapsed().as_secs_f64();
                written
            });
            frames_made += 1;
        }
        shared.went.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut told) = shared.told.lock() {
            (told.drawings, told.frames) = (drawings as u64, frames_made);
            (told.clock, told.tail) = (clock, tail);
            (told.laid, told.drawn) = (laid_for, drawn_for);
            (told.looked, told.written) = (looked_for, written_for);
            told.lasted = began.elapsed().as_secs_f64();
        }
        screen.lets_go(&textures_delta);
        textures_delta.clear();
        taken.map_err(Failed::Why)?;
        if runs {
            ticks += 1;
            clock = ticks as f64 * TICK;
        }
        if let Some(each) = means.each.as_ref().filter(|_| !ahead) {
            each(&mut app, &ctx, drawings);
        }
        // The lesson is given to the copy once its window has settled
        // and the card is over.
        if !given && drawings >= WARM && clock >= card_lasts {
            calls = app.teach_whole(lesson);
            given = true;
        }
        if let Some(reached) = crate::rehearsal::reached().first().copied() {
            return Err(Failed::Reached(reached));
        }
        if !given || lead {
            continue;
        }
        if let Some(since) = tail {
            shared.came(0.96);
            if clock - since >= TAIL {
                break;
            }
            continue;
        }
        let refused = calls.iter().find_map(|call| match call.try_recv() {
            Ok(Err(why)) => Some(why),
            _ => None,
        });
        let Some(lesson) = app.lesson() else {
            return Err(Failed::Why(
                refused.unwrap_or_else(|| "The copy didn't take the lesson.".into()),
            ));
        };
        match lesson.state {
            crate::teacher::State::Stopped => {
                return Err(Failed::Step(lesson.step, lesson.stopped.unwrap_or_default()));
            }
            // (Over: the video stays on what it left once the camera
            // is back out.)
            crate::teacher::State::Done if lesson.steps == steps && !lesson.more => {
                if ahead {
                    break;
                }
                if there {
                    tail = Some(clock);
                }
            }
            _ if refused.is_some() => return Err(Failed::Why(refused.unwrap_or_default())),
            _ => {
                // (A quarter of the way is the lesson played ahead.)
                let through = (lesson.step.saturating_sub(1) as f32 / steps.max(1) as f32).clamp(0.0, 1.0);
                shared.came(if ahead {
                    0.02 + 0.23 * through
                } else {
                    0.25 + 0.70 * through
                });
            }
        }
    }
    if let Some(sink) = sink {
        shared.came(0.99);
        sink.finish(clock).map_err(Failed::Why)?;
        std::fs::rename(&making.0, &asked.to).map_err(|why| Failed::Why(why.to_string()))?;
    }
    let cloth = app.teacher.room;
    Ok((track, layout, cloth))
}

/// A video being made, on a thread of its own. Let go of, its copy is
/// told to stop, and does at its next drawing, keeping nothing.
pub struct Filming {
    shared: Arc<Shared>,
    result: Receiver<Result<(), Failed>>,
    to: PathBuf,
    since: Instant,
    /// How far it was last said to have come: never less the next time.
    came: AtomicU32,
}

impl Filming {
    pub fn start(asked: Asked, means: &Means) -> Filming {
        let shared = Arc::new(Shared {
            told: std::sync::Mutex::default(),
            went: std::sync::atomic::AtomicU64::new(0),
            stop: AtomicBool::new(false),
            share: AtomicU32::new(0f32.to_bits()),
            stays: AtomicU32::new(0),
            moves: AtomicU32::new(0),
        });
        let (send, result) = channel();
        let to = asked.to.clone();
        let (theirs, means) = (shared.clone(), means.clone());
        // (As deep as the window's own thread: the app is drawn on it.)
        let _ = std::thread::Builder::new()
            .name("video".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                // (Whatever goes wrong in a copy is the copy's alone.)
                let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&asked, &means, &theirs)));
                drop((asked, means));
                let _ =
                    send.send(ran.unwrap_or_else(|_| Err(Failed::Why("The copy that was making it failed.".into()))));
            });
        Filming {
            shared,
            result,
            to,
            since: Instant::now(),
            came: AtomicU32::new(0f32.to_bits()),
        }
    }

    /// For how long it has been at it.
    pub fn lasted(&self) -> Duration {
        self.since.elapsed()
    }

    /// How its making stands, and a number that's another whenever it
    /// has gone on by a drawing. (For a test's message.)
    pub fn told(&self) -> Told {
        self.shared.told.lock().map(|told| told.clone()).unwrap_or_default()
    }

    pub fn went(&self) -> u64 {
        self.shared.went.load(Ordering::SeqCst)
    }

    /// How far it has come, 0 to 1: never back.
    pub fn share(&self) -> f32 {
        let now = f32::from_bits(self.shared.share.load(Ordering::SeqCst));
        let came = f32::from_bits(self.came.load(Ordering::SeqCst)).max(now);
        self.came.store(came.to_bits(), Ordering::SeqCst);
        came
    }

    /// How much longer it takes, where there's something to go by.
    pub fn left(&self) -> Option<Left> {
        left(self.since.elapsed().as_secs_f64(), self.share())
    }

    /// Where it goes.
    pub fn to(&self) -> &Path {
        &self.to
    }

    /// Whether it's over, and how: the file where it was to go, whole;
    /// or why there's none.
    /// How many stays its camera has off the cloth, and how often the
    /// camera has set off for somewhere else so far.
    pub fn camera(&self) -> (u32, u32) {
        let count = |count: &AtomicU32| count.load(Ordering::SeqCst);
        (count(&self.shared.stays), count(&self.shared.moves))
    }

    pub fn over(&self) -> Option<Result<PathBuf, Failed>> {
        match self.result.try_recv() {
            Ok(Ok(())) => Some(Ok(self.to.clone())),
            Ok(Err(failed)) => Some(Err(failed)),
            Err(TryRecvError::Disconnected) => Some(Err(Failed::Why("The copy that was making it was lost.".into()))),
            Err(TryRecvError::Empty) => None,
        }
    }
}

impl Drop for Filming {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_videos_frame_is_the_windows_dots_or_half_of_them_and_even() {
        // One dot a point: as the window.
        assert_eq!(frame_of(egui::vec2(1400.0, 900.0), 1.0), [1400, 900]);
        // Two: half, which is the window's points.
        assert_eq!(frame_of(egui::vec2(1180.0, 760.0), 2.0), [1180, 760]);
        assert_eq!(frame_of(egui::vec2(1000.0, 700.0), 1.75), [874, 612]);
        // Under 1.75, the window's own dots; unless that's wider than 3840.
        assert_eq!(frame_of(egui::vec2(1000.0, 700.0), 1.5), [1500, 1050]);
        assert_eq!(frame_of(egui::vec2(2600.0, 1400.0), 1.5), [1950, 1050]);
        assert_eq!(frame_of(egui::vec2(4000.0, 1400.0), 1.0), [2000, 700]);
        // Each side even.
        assert_eq!(frame_of(egui::vec2(1181.0, 763.0), 1.0), [1180, 762]);
        assert_eq!(frame_of(egui::vec2(1181.0, 763.0), 2.0), [1180, 762]);
    }

    #[test]
    fn a_video_is_offered_under_the_lessons_title_as_a_file_can_be_named() {
        assert_eq!(name_for(Some("A square"), "Tutorial"), "A square");
        assert_eq!(
            name_for(Some("Fill: angle / density?"), "Tutorial"),
            "Fill angle density"
        );
        assert_eq!(name_for(Some("  a\\b|c*d\"e<f>g\n"), "Tutorial"), "a b c d e f g");
        // (No name of dots alone, nor one that begins with one and is hidden.)
        assert_eq!(name_for(Some("...notes."), "Tutorial"), "notes");
        for nothing in [None, Some(""), Some("  "), Some("/?:"), Some("..")] {
            assert_eq!(name_for(nothing, "Tutorial"), "Tutorial", "{nothing:?}");
        }
        assert_eq!(name_for(Some("Ponto cheio à mão"), "Tutorial"), "Ponto cheio à mão");
    }

    #[test]
    fn a_file_named_gif_is_a_gif_and_any_other_an_mp4_where_one_can_be_made() {
        let chosen = |name: &str, way: &Way| {
            let (file, kind) = kind_for(Path::new(name), way);
            (file.to_string_lossy().to_string(), kind)
        };
        for way in [Way::Mac, Way::Ffmpeg("/usr/bin/ffmpeg".into()), Way::None] {
            assert_eq!(chosen("/a/square.gif", &way), ("/a/square.gif".into(), Kind::Gif));
            assert_eq!(chosen("/a/square.GIF", &way), ("/a/square.GIF".into(), Kind::Gif));
        }
        for way in [Way::Mac, Way::Ffmpeg("/usr/bin/ffmpeg".into())] {
            assert_eq!(chosen("/a/square.mp4", &way), ("/a/square.mp4".into(), Kind::Mp4));
            assert_eq!(chosen("/a/square.MP4", &way), ("/a/square.MP4".into(), Kind::Mp4));
            // The name is put right: another kind's ending gives way, and
            // one that's none is kept.
            assert_eq!(chosen("/a/square.mov", &way), ("/a/square.mp4".into(), Kind::Mp4));
            assert_eq!(chosen("/a/square", &way), ("/a/square.mp4".into(), Kind::Mp4));
            assert_eq!(chosen("/a/step 1.5 mm", &way), ("/a/step 1.5 mm.mp4".into(), Kind::Mp4));
        }
        // Where no MP4 can be made, it's a GIF, named so.
        assert_eq!(chosen("/a/square.mp4", &Way::None), ("/a/square.gif".into(), Kind::Gif));
        assert_eq!(chosen("/a/square", &Way::None), ("/a/square.gif".into(), Kind::Gif));
    }

    #[test]
    fn a_video_being_made_is_out_of_sight_beside_where_its_to_be() {
        let making = making_beside(Path::new("/somewhere/a square.mp4"));
        assert_eq!(making.parent(), Some(Path::new("/somewhere")));
        let name = making.file_name().unwrap().to_string_lossy().to_string();
        assert!(name.starts_with('.') && name.ends_with(".mp4"), "{name}");
        assert_ne!(name, ".mp4");
        assert_ne!(making, making_beside(Path::new("/somewhere/another.mp4")));
    }

    #[test]
    fn how_much_longer_is_said_roughly_and_not_before_theres_something_to_go_by() {
        // Not in the first second and a half, nor before it's come 4 points.
        assert_eq!(left(1.4, 0.5), None);
        assert_eq!(left(30.0, 0.04), None);
        assert_eq!(left(30.0, 0.0), None);
        // 2 s for a half: 2 s more.
        assert_eq!(left(2.0, 0.5), Some(Left::Few));
        assert_eq!(left(7.9, 0.5), Some(Left::Few));
        // To the nearest five, and never under ten.
        assert_eq!(left(8.0, 0.5), Some(Left::Seconds(10)));
        assert_eq!(left(12.0, 0.5), Some(Left::Seconds(10)));
        assert_eq!(left(13.0, 0.5), Some(Left::Seconds(15)));
        assert_eq!(left(10.0, 0.2), Some(Left::Seconds(40)));
        assert_eq!(left(51.0, 0.5), Some(Left::Seconds(50)));
        assert_eq!(left(52.0, 0.5), Some(Left::Minute));
        assert_eq!(left(89.0, 0.5), Some(Left::Minute));
        assert_eq!(left(90.0, 0.5), Some(Left::Minutes(2)));
        assert_eq!(left(200.0, 0.5), Some(Left::Minutes(3)));
        assert_eq!(left(60.0, 0.1), Some(Left::Minutes(9)));
        // (Whole, nothing is left to say.)
        assert_eq!(left(60.0, 1.0), None);
    }

    #[test]
    fn a_video_is_paced_to_a_minute_within_its_slowest_and_fastest_and_never_under_the_bars_speed() {
        use serde_json::json;
        // A step's guess: its sentence's pause, 1.8 s a thing done, 1.1 s
        // a note, 0.7 s besides.
        let said = json!({"say": "Twenty letters here."});
        assert!(
            (guess(&said) - (1.2 + 0.045 * 20.0 + 0.7)).abs() < 1e-6,
            "{}",
            guess(&said)
        );
        let does = json!({"say": "Ten there.", "do": [{"tool": "Rectangle"}, {"key": "Escape", "tip": "Lets go."}]});
        assert!(
            (guess(&does) - (0.55 + 3.6 + 1.1 + 0.7)).abs() < 1e-6,
            "{}",
            guess(&does)
        );
        let long = json!({"say": "A sentence that's a good deal longer than that.", "do": [{"key": "Escape"}]});
        assert!((guess(&long) - (0.6 + 1.8 + 0.7)).abs() < 1e-6, "{}", guess(&long));
        // A short lesson is shown at the slowest; one that wouldn't end
        // within the minute, faster; none faster than the fastest.
        assert_eq!(pace(20.0, 2.0, 1.0), 1.25);
        let room = 60.0 - 1.9 - 1.5 - 6.6;
        assert!((pace(2.0 * room, 6.6, 1.0) - 2.0).abs() < 1e-4);
        assert_eq!(pace(400.0, 6.6, 1.0), 2.5);
        assert_eq!(pace(30.0, 59.0, 1.0), 2.5);
        // The bar's speed is the least it's shown at.
        assert_eq!(pace(20.0, 2.0, 0.5), 1.25);
        assert_eq!(pace(20.0, 2.0, 2.0), 2.0);
        assert_eq!(pace(400.0, 2.0, 4.0), 2.5);
        assert_eq!(pace(20.0, 2.0, 8.0), 2.5);
    }

    #[test]
    fn a_video_leaves_out_what_only_says_or_points_and_shows_a_step_as_a_later_one_put_it_right() {
        use serde_json::json;
        let lesson = json!({"title": "A square", "steps": [
            {"say": "Here's the cloth."},
            {"say": "Draw a square.", "do": [{"drag": {"from": {"mm": [0, 0]}, "to": {"mm": [9, 9]}}}]},
            {"say": "This is its row.", "do": [{"point": {"control": "Fill 1"}}]},
            {"say": "Make it larger.", "do": [{"key": "Delete"}],
             "fixes": {"step": 2, "do": [{"drag": {"from": {"mm": [0, 0]}, "to": {"mm": [20, 20]}}}], "say": "Draw a larger square."}},
            {"say": "Fit it.", "do": [{"key": "Escape"}], "fixes": {"step": 9, "do": [{"key": "Enter"}]}},
        ]});
        let says = |lesson: &Value| -> Vec<String> {
            let steps = lesson["steps"].as_array().unwrap();
            steps
                .iter()
                .map(|step| step["say"].as_str().unwrap().to_string())
                .collect()
        };
        // As shown: the steps that do something, each as it was.
        let shown = shown_in_video(&lesson, false);
        assert_eq!(shown["title"], "A square");
        assert_eq!(says(&shown), ["Draw a square.", "Make it larger.", "Fit it."]);
        assert_eq!(shown["steps"][0]["do"], lesson["steps"][1]["do"]);
        assert!(
            shown["steps"]
                .as_array()
                .unwrap()
                .iter()
                .all(|step| step.get("fixes").is_none())
        );
        // Put right: the step that fixes is left out, the one it fixes is
        // done as it says, with its sentence. (One that names no earlier
        // step fixes nothing, and stays.)
        let right = shown_in_video(&lesson, true);
        assert_eq!(says(&right), ["Draw a larger square.", "Fit it."]);
        assert_eq!(right["steps"][0]["do"], lesson["steps"][3]["fixes"]["do"]);
        assert!(
            right["steps"]
                .as_array()
                .unwrap()
                .iter()
                .all(|step| step.get("fixes").is_none())
        );
        // Without a sentence of its own, the earlier step keeps its own.
        let quiet = json!({"steps": [
            {"say": "One.", "do": [{"key": "Enter"}]},
            {"say": "Two.", "do": [{"key": "Escape"}], "fixes": {"step": 1, "do": [{"key": "Tab"}]}},
        ]});
        let right = shown_in_video(&quiet, true);
        assert_eq!(says(&right), ["One."]);
        assert_eq!(right["steps"][0]["do"], json!([{"key": "Tab"}]));
        // Nothing but words: all of it is kept.
        let words = json!({"steps": [{"say": "One."}, {"say": "Two.", "do": [{"point": {"mm": [0, 0]}}]}]});
        assert_eq!(says(&shown_in_video(&words, true)), ["One.", "Two."]);
    }
}
