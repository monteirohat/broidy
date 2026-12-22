//! A lesson saved as a video: made out of sight, by a copy of the app,
//! while the window stays the person's.
//!
//! No test here opens a dialog of the system's: where a video goes is
//! asked through the app's own seam, which these answer; and each
//! writes into a folder of its own.

use broidy_desktop::app::{App, Command, MenuBar, Video};
use broidy_desktop::clipboard::Clipboard;
use broidy_desktop::film::{self, Way};
use broidy_desktop::settings::Settings;
use broidy_desktop::teacher::State;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

/// A frame of the harness, seconds.
const FRAME: f32 = 0.05;

type Answer = Receiver<Result<String, String>>;

thread_local! {
    /// Where the next video is to go, as the dialog would answer; and
    /// what the dialog was asked each time.
    static WHERE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    static ASKED: RefCell<Vec<(Option<PathBuf>, String, bool)>> = const { RefCell::new(Vec::new()) };
}

/// In place of the system's dialog.
fn answers(at: Option<&Path>, name: &str, mp4: bool) -> Option<PathBuf> {
    ASKED.with(|asked| {
        asked
            .borrow_mut()
            .push((at.map(Path::to_path_buf), name.to_string(), mp4));
    });
    WHERE.with(|file| file.borrow_mut().take())
}

fn save_to(file: Option<PathBuf>) {
    WHERE.with(|there| *there.borrow_mut() = file);
}

fn asked() -> Vec<(Option<PathBuf>, String, bool)> {
    ASKED.with(|asked| asked.borrow().clone())
}

/// A folder of this test's own, empty.
fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("broidy-video-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder.canonicalize().unwrap()
}

fn files(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = (std::fs::read_dir(folder).unwrap())
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}

/// A window whose lessons play eight times as fast, and are shown as
/// they're given.
fn harness_with<'a>(means: film::Means) -> Harness<'a, App> {
    let mut settings = Settings::default();
    settings.lesson_speed = 8.0;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1180.0, 760.0))
        .with_pixels_per_point(2.0)
        .with_theme(egui::Theme::Light)
        .with_step_dt(FRAME)
        .wgpu()
        .build_eframe(move |created| {
            let mut app = App::new(&created.egui_ctx, settings, MenuBar::InWindow);
            app.clipboard = Clipboard::Handed(None);
            app.import_file = |_| None;
            app.video_file = answers;
            app.film = means;
            app.rehearsal.on = false;
            app.run(Command::New, &created.egui_ctx);
            app
        });
    harness.run_steps(3);
    harness
}

fn harness<'a>() -> Harness<'a, App> {
    harness_with(film::Means::default())
}

fn app<'a>(harness: &'a mut Harness<'_, App>) -> &'a mut App {
    harness.state_mut()
}

/// A video kept for looking at, where the suite's pictures are.
fn keep(file: &Path) {
    let Some(folder) = std::env::var_os("BROIDY_SCREENS") else {
        return;
    };
    std::fs::create_dir_all(&folder).unwrap();
    let name = format!("video-{}", file.file_name().unwrap().to_string_lossy());
    std::fs::copy(file, Path::new(&folder).join(name.replace(' ', "-"))).unwrap();
}

fn answered(harness: &mut Harness<'_, App>, call: &Answer, within: f32) -> Result<String, String> {
    for _ in 0..(within / FRAME) as usize {
        if let Ok(answer) = call.try_recv() {
            return answer;
        }
        harness.step();
    }
    let standing = app(harness).lesson();
    panic!("not answered in {within} s: {standing:?}")
}

/// A lesson given and played to its end.
fn shown(harness: &mut Harness<'_, App>, lesson: Value) {
    let call = app(harness).teach(lesson);
    harness.step();
    answered(harness, &call, 240.0).unwrap_or_else(|why| panic!("couldn't be shown: {why}"));
    harness.run_steps(2);
}

/// Video… pressed on the lesson's bar, and a shape chosen from what it
/// offers: the dialog is asked where at once.
fn video(harness: &mut Harness<'_, App>, shape: &str) {
    harness.get_by_label("Video…").click();
    harness.run_steps(2);
    harness.get_by_label(shape).click();
}

/// A square drawn by a lesson: 20 mm, in the middle of the hoop.
fn square() -> Value {
    json!({"say": "Draw a square.", "do": [
        {"tool": "Rectangle"},
        {"drag": {"from": {"mm": [-10, -10]}, "to": {"mm": [10, 10]}}},
    ]})
}

/// The file a video asked for under an MP4's name is saved as on this
/// computer: that one where an MP4 can be made here (on a Mac, or with
/// a program named ffmpeg on the PATH), else a GIF of the same name, as
/// the app decides it.
fn as_made_here(file: PathBuf) -> PathBuf {
    if Way::here().makes_mp4() {
        file
    } else {
        file.with_extension("gif")
    }
}

/// How long a video may stand still before a test gives it up. A video
/// is waited for as long as its making goes on, however slowly, and
/// not by a time for the whole of it: GitHub's Windows draws a frame
/// in about a second where its Linux takes under a tenth of one, and
/// the app's own limits end a video that takes too long.
const STANDS_STILL: Duration = Duration::from_secs(120);

/// A wait for the video that's being made, kept up while it goes on.
struct Wait {
    went: u64,
    since: Instant,
}

impl Wait {
    fn new() -> Wait {
        Wait {
            went: u64::MAX,
            since: Instant::now(),
        }
    }

    /// Fails where the video hasn't gone on for as long as one may
    /// stand still, saying what was waited for and how its making
    /// stands: what draws it and writes it, how many drawings and
    /// frames in how long.
    fn on(&mut self, harness: &mut Harness<'_, App>, waited_for: &str) {
        let app = app(harness);
        if app.video_went() != self.went {
            (self.went, self.since) = (app.video_went(), Instant::now());
        }
        assert!(
            self.since.elapsed() < STANDS_STILL,
            "{waited_for}: the video hasn't gone on for {} s, at {:?}; {}",
            STANDS_STILL.as_secs(),
            app.video(),
            app.video_told().unwrap_or_else(|| "no video begun".to_string()),
        );
    }
}

/// Where the tests run on GitHub, says how a video's making stood:
/// written past what's kept of a test's output until it fails, so that
/// a run tells what drew its videos and how long a frame took there of
/// the tests that passed as well.
fn note(harness: &mut Harness<'_, App>) {
    use std::io::Write as _;
    if std::env::var_os("CI").is_none() {
        return;
    }
    let app = app(harness);
    let test = std::thread::current().name().unwrap_or("a test").to_string();
    let told = app.video_told().unwrap_or_else(|| "no video begun".to_string());
    let _ = writeln!(std::io::stderr(), "video: {test}: {:?}; {told}", app.video());
}

/// Draws the window until the video being made is over, one way or the
/// other: by the computer's own clock, which the copy works by.
fn made(harness: &mut Harness<'_, App>) -> Video {
    let mut wait = Wait::new();
    loop {
        harness.step();
        match app(harness).video() {
            Video::Making(_) => {
                wait.on(harness, "still being made");
                std::thread::sleep(Duration::from_millis(5));
            }
            over => {
                note(harness);
                return over;
            }
        }
    }
}

/// Waits for a folder to hold these files and no other: a copy told to
/// stop takes away what it was writing at its next frame.
fn holds(folder: &Path, these: &[&str]) {
    let since = Instant::now();
    while files(folder) != these {
        assert!(
            since.elapsed() < Duration::from_secs(20),
            "{:?} and not {these:?}",
            files(folder)
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Video… on the bar of a lesson that's been shown asks where, and the
/// video is made out of sight: the bar says it's being made and how
/// far it has come, with Cancel; the lesson stays open as it was and
/// the design untouched; and the file is there, whole, with nothing
/// else left beside it.
#[test]
fn a_lesson_is_made_a_video_out_of_sight_and_written_whole() {
    let folder = folder("gif");
    let mut harness = harness();
    shown(&mut harness, json!({"title": "A square: 20 mm", "steps": [square()]}));
    assert_eq!(app(&mut harness).video(), Video::None);
    save_to(Some(folder.join("a square.gif")));
    video(&mut harness, "As the window");
    harness.run_steps(2);
    // Asked once: in no folder (the design has no file), under the
    // lesson's title as a file can be named, as an MP4 where one can be
    // made (on a Mac it can; elsewhere with ffmpeg on the PATH).
    assert_eq!(asked(), [(None, "A square 20 mm".to_string(), Way::here().makes_mp4())]);
    // Being made: said on the bar, with Cancel; Video… waits.
    assert!(
        matches!(app(&mut harness).video(), Video::Making(_)),
        "{:?}",
        app(&mut harness).video()
    );
    harness.get_by_label_contains("Making the video");
    harness.get_by_label("Cancel");
    assert!(harness.get_by_label("Video…").accesskit_node().is_disabled());
    // The window is the person's meanwhile: the lesson as it was, the
    // design too.
    let standing = app(&mut harness).lesson().expect("the lesson stays open");
    assert_eq!(
        (standing.step, standing.state, standing.acting),
        (1, State::Done, false)
    );
    assert_eq!(made(&mut harness), Video::Saved(folder.join("a square.gif")));
    harness.run_steps(2);
    harness.get_by_label("Saved as a square.gif");
    assert!(harness.query_by_label_contains("Making the video").is_none());
    assert!(!harness.get_by_label("Video…").accesskit_node().is_disabled());
    let standing = app(&mut harness).lesson().expect("the lesson stays open");
    assert_eq!((standing.step, standing.state), (1, State::Done));
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    // (How its making stood is kept, for what a test's wait says of a
    // video that's slow or stands still: what drew it and wrote it, and
    // how many frames in how long.)
    let stood = app(&mut harness).video_told().expect("how its making stood");
    assert!(
        stood.starts_with("being made: ") && stood.contains(" frames in ") && !stood.contains("and 0 frames"),
        "{stood}"
    );
    assert!(
        stood.contains("; drawn by ") && stood.contains("; written as a GIF, by the app"),
        "{stood}"
    );
    assert!(app(&mut harness).video_went() > 0);
    // The file, whole, and nothing else: what it was written as until
    // then is gone.
    assert_eq!(files(&folder), ["a square.gif"]);
    let bytes = std::fs::read(folder.join("a square.gif")).unwrap();
    let told = film::gif::told(&bytes).expect("a GIF, whole");
    // The window, 1180 by 760 at two dots a point, is filmed at one;
    // and a GIF wider than 1000 is half as large.
    assert_eq!(told.size, (590, 380));
    assert!(told.loops);
    // The square is drawn in it, and it ends on what was drawn for a
    // little under two seconds.
    assert!(told.frames >= 8, "{told:?}");
    assert!((250..3000).contains(&told.hundredths), "{told:?}");
    keep(&folder.join("a square.gif"));
    std::fs::remove_dir_all(folder).unwrap();
}

/// On a Mac the video is an MP4, written by the system; and a file
/// named with no ending is named so.
#[cfg(target_os = "macos")]
#[test]
fn on_a_mac_a_video_is_an_mp4() {
    let folder = folder("mp4");
    let mut harness = harness();
    shown(&mut harness, json!({"title": "A square", "steps": [square()]}));
    save_to(Some(folder.join("a square")));
    video(&mut harness, "As the window");
    harness.run_steps(2);
    assert_eq!(made(&mut harness), Video::Saved(folder.join("a square.mp4")));
    assert_eq!(files(&folder), ["a square.mp4"]);
    let bytes = std::fs::read(folder.join("a square.mp4")).unwrap();
    let has = |name: &[u8]| bytes.windows(name.len()).any(|there| there == name);
    assert_eq!(&bytes[4..8], b"ftyp");
    assert!(has(b"moov") && has(b"mdat") && has(b"avc1"), "{} bytes", bytes.len());
    harness.run_steps(2);
    harness.get_by_label("Saved as a square.mp4");
    keep(&folder.join("a square.mp4"));
    std::fs::remove_dir_all(folder).unwrap();
}

/// Where no MP4 can be made (no ffmpeg on the PATH, off the Mac) the
/// dialog is asked for a GIF, and a GIF is what's written whatever the
/// file was named.
#[test]
fn where_no_mp4_can_be_made_a_video_is_a_gif() {
    let folder = folder("no-mp4");
    let means = film::Means {
        way: Way::None,
        ..film::Means::default()
    };
    let mut harness = harness_with(means);
    shown(&mut harness, json!({"steps": [square()]}));
    save_to(Some(folder.join("untitled.mp4")));
    video(&mut harness, "As the window");
    harness.run_steps(2);
    // (A lesson with no title goes by the word for one.)
    assert_eq!(asked(), [(None, "Tutorial".to_string(), false)]);
    assert_eq!(made(&mut harness), Video::Saved(folder.join("untitled.gif")));
    assert_eq!(files(&folder), ["untitled.gif"]);
    let bytes = std::fs::read(folder.join("untitled.gif")).unwrap();
    assert!(film::gif::told(&bytes).is_some());
    std::fs::remove_dir_all(folder).unwrap();
}

/// A program named ffmpeg writes the MP4 where that's the way: tried
/// here only where one is on the PATH of whoever runs the tests.
#[test]
fn ffmpeg_writes_the_mp4_where_its_the_way() {
    let found = std::env::var_os("PATH").and_then(|path| film::mp4::ffmpeg_on(&path));
    let Some(ffmpeg) = found else {
        eprintln!("no ffmpeg on the PATH: not tried");
        return;
    };
    let folder = folder("ffmpeg");
    let means = film::Means {
        way: Way::Ffmpeg(ffmpeg),
        ..film::Means::default()
    };
    let mut harness = harness_with(means);
    shown(&mut harness, json!({"title": "By ffmpeg", "steps": [square()]}));
    save_to(Some(folder.join("by ffmpeg.mp4")));
    video(&mut harness, "As the window");
    harness.run_steps(2);
    assert_eq!(made(&mut harness), Video::Saved(folder.join("by ffmpeg.mp4")));
    assert_eq!(files(&folder), ["by ffmpeg.mp4"]);
    let bytes = std::fs::read(folder.join("by ffmpeg.mp4")).unwrap();
    let has = |name: &[u8]| bytes.windows(name.len()).any(|there| there == name);
    assert_eq!(&bytes[4..8], b"ftyp");
    assert!(has(b"moov") && has(b"mdat") && has(b"avc1"), "{} bytes", bytes.len());
    keep(&folder.join("by ffmpeg.mp4"));
    std::fs::remove_dir_all(folder).unwrap();
}

/// A copy held at each of its frames, for a test to act meanwhile.
fn slowly() -> film::Means {
    film::Means {
        each: Some(Arc::new(|_, _, _| std::thread::sleep(Duration::from_millis(15)))),
        ..film::Means::default()
    }
}

/// Cancel stops the copy and keeps nothing; so does End, with the
/// lesson; and where nowhere is chosen no video is made.
#[test]
fn cancel_and_end_keep_nothing_of_a_video_and_nowhere_chosen_makes_none() {
    let folder = folder("cancel");
    let mut harness = harness_with(slowly());
    shown(&mut harness, json!({"title": "A square", "steps": [square()]}));
    // Nowhere chosen: nothing is made, and nothing said.
    save_to(None);
    video(&mut harness, "As the window");
    harness.run_steps(2);
    assert_eq!(asked().len(), 1);
    assert_eq!(app(&mut harness).video(), Video::None);
    assert!(harness.query_by_label_contains("Making the video").is_none());
    // Cancel.
    save_to(Some(folder.join("given up.gif")));
    video(&mut harness, "As the window");
    harness.run_steps(4);
    assert!(matches!(app(&mut harness).video(), Video::Making(_)));
    // (Escape isn't Cancel: the video goes on.)
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    assert!(matches!(app(&mut harness).video(), Video::Making(_)));
    harness.get_by_label("Cancel").click();
    harness.run_steps(2);
    assert_eq!(app(&mut harness).video(), Video::None);
    assert!(harness.query_by_label_contains("Making the video").is_none());
    assert!(harness.query_by_label_contains("Saved as").is_none());
    holds(&folder, &[]);
    assert!(app(&mut harness).lesson().is_some(), "the lesson stays open");
    // End, while another is made: the lesson is over, and the video
    // with it.
    save_to(Some(folder.join("ended.gif")));
    video(&mut harness, "As the window");
    harness.run_steps(4);
    assert!(matches!(app(&mut harness).video(), Video::Making(_)));
    harness.get_by_label("End").click();
    harness.run_steps(2);
    assert!(app(&mut harness).lesson().is_none());
    assert_eq!(app(&mut harness).video(), Video::None);
    holds(&folder, &[]);
    std::fs::remove_dir_all(folder).unwrap();
}

/// Video… can't be pressed while the teacher is moving, nor where the
/// lesson stopped on a step that couldn't be shown.
#[test]
fn video_waits_while_the_teacher_moves_and_where_a_step_failed() {
    let mut harness = harness();
    let call = app(&mut harness).teach(json!({"steps": [square(), square()]}));
    harness.run_steps(3);
    assert!(app(&mut harness).lesson().expect("a lesson").acting);
    assert!(harness.get_by_label("Video…").accesskit_node().is_disabled());
    answered(&mut harness, &call, 240.0).expect("shown");
    harness.run_steps(2);
    assert!(!harness.get_by_label("Video…").accesskit_node().is_disabled());
    // A lesson stopped on a step.
    let call = app(&mut harness).teach(json!({"steps": [
        square(),
        {"say": "Press what isn't there.", "do": [{"click": {"label": "Embiggen", "panel": "Transform"}}]},
    ]}));
    harness.step();
    answered(&mut harness, &call, 240.0).expect_err("it stops");
    harness.run_steps(2);
    assert_eq!(app(&mut harness).lesson().expect("still open").state, State::Stopped);
    assert!(harness.get_by_label("Video…").accesskit_node().is_disabled());
    assert!(asked().is_empty());
}

/// A step the copy can't show: no video is saved, the bar says which
/// step, and nothing is left where it was to go.
#[test]
fn a_step_that_cant_be_shown_out_of_sight_saves_no_video_and_says_so() {
    let folder = folder("failed");
    // (The copy is given another lesson in place of the window's, as it
    // begins: one whose first step presses what isn't there.)
    let spoiled = Arc::new(AtomicBool::new(false));
    let spoil = spoiled.clone();
    let means = film::Means {
        each: Some(Arc::new(move |copy: &mut App, _, _| {
            if copy.lesson().is_some() && !spoil.swap(true, Ordering::SeqCst) {
                let _ = copy.teach(json!({"stop": true}));
                let _ = copy.teach(json!({"steps": [
                    {"say": "Press what isn't there.", "do": [{"click": {"label": "Embiggen", "panel": "Transform"}}]},
                ]}));
            }
        })),
        ..film::Means::default()
    };
    let mut harness = harness_with(means);
    shown(&mut harness, json!({"title": "A square", "steps": [square()]}));
    save_to(Some(folder.join("never.gif")));
    video(&mut harness, "As the window");
    harness.run_steps(2);
    let said = match made(&mut harness) {
        Video::Failed(said) => said,
        other => panic!("{other:?}"),
    };
    assert!(spoiled.load(Ordering::SeqCst));
    assert_eq!(said, "The video couldn't be saved: step 1 couldn't be shown");
    harness.run_steps(2);
    harness.get_by_label(&said);
    holds(&folder, &[]);
    // The lesson is as it was, and another can be made.
    let standing = app(&mut harness).lesson().expect("the lesson stays open");
    assert_eq!((standing.step, standing.state), (1, State::Done));
    assert!(!harness.get_by_label("Video…").accesskit_node().is_disabled());
    std::fs::remove_dir_all(folder).unwrap();
}

/// `video_title` is taken with a lesson, and is what its video is
/// offered under; a lesson without one goes by its title.
#[test]
fn a_lessons_video_title_is_taken_and_names_its_video() {
    let mut harness = harness();
    shown(
        &mut harness,
        json!({"title": "A square", "video_title": "How to draw a square", "steps": [square()]}),
    );
    save_to(None);
    video(&mut harness, "As the window");
    harness.run_steps(2);
    assert_eq!(
        asked(),
        [(None, "How to draw a square".to_string(), Way::here().makes_mp4())]
    );
}

// --- how a video looks ---------------------------------------------------------------

/// One frame of a video, as far as a test looks at it.
#[derive(Clone, Debug)]
struct Frame {
    size: [u32; 2],
    at: f64,
    /// How many rows from the top are the band's color at both ends.
    band: u32,
    /// How many dots of the band's rows are light: its words.
    lit: usize,
    /// The dot at the frame's top left corner, and the one in the
    /// middle of its left edge.
    corner: [u8; 3],
    edge: [u8; 3],
    /// A sum of every dot of the frame's lower half, to tell one from
    /// another by.
    below: u64,
    /// The part of the copy's window the camera is on, where the
    /// teacher's pointer is in that window, and whether it's pressing.
    seen: egui::Rect,
    pointer: Option<egui::Pos2>,
    pressing: bool,
}

const GROUND: [u8; 3] = [12, 12, 14];

/// Means that note each frame of the video as it's made.
fn watched() -> (film::Means, Arc<std::sync::Mutex<Vec<Frame>>>) {
    let frames = Arc::new(std::sync::Mutex::new(Vec::new()));
    let noted = frames.clone();
    let means = film::Means {
        frames: Some(Arc::new(move |shot: &film::Shot<'_>| {
            let (rgba, size, at) = (shot.rgba, shot.size, shot.at);
            let (wide, tall) = (size[0] as usize, size[1] as usize);
            let dot = |x: usize, y: usize| {
                let at = (y * wide + x) * 4;
                [rgba[at], rgba[at + 1], rgba[at + 2]]
            };
            let band = (0..tall)
                .take_while(|y| dot(2, *y) == GROUND && dot(wide - 3, *y) == GROUND)
                .count();
            let lit = (0..band)
                .flat_map(|y| (0..wide).map(move |x| (x, y)))
                .filter(|(x, y)| dot(*x, *y).iter().all(|part| *part > 170))
                .count();
            let below = (rgba[rgba.len() / 2..].iter()).map(|byte| u64::from(*byte)).sum();
            noted.lock().unwrap().push(Frame {
                size,
                at,
                band: band as u32,
                lit,
                corner: dot(0, 0),
                edge: dot(2, tall / 2),
                below,
                seen: shot.seen,
                pointer: shot.pointer,
                pressing: shot.pressing,
            });
        })),
        ..film::Means::default()
    };
    (means, frames)
}

/// The video opens on a card with the lesson's title, has a dark band
/// over the window that's as tall for the whole of it, with each
/// step's words in it, and closes on a line of the app's own.
#[test]
#[cfg_attr(
    windows,
    ignore = "too long for GitHub's Windows, which draws a frame of a video in about a second: run on the Mac and on Linux"
)]
fn a_video_has_its_card_its_band_with_each_steps_words_and_its_closing_line() {
    let folder = folder("look");
    let (means, frames) = watched();
    let mut harness = harness_with(means);
    shown(
        &mut harness,
        json!({"title": "A square", "video_title": "How to draw a square", "steps": [
            {"say": "Take the Rectangle tool.", "do": [{"tool": "Rectangle"}]},
            {"say": "Drag across the cloth: a square is drawn where the pointer goes.", "do": [
                {"drag": {"from": {"mm": [-10, -10]}, "to": {"mm": [10, 10]}}},
            ]},
        ]}),
    );
    save_to(Some(folder.join("look.mp4")));
    video(&mut harness, "As the window");
    harness.run_steps(2);
    // (An MP4 where this computer makes one, else a GIF of that name.)
    let look = as_made_here(folder.join("look.mp4"));
    assert_eq!(made(&mut harness), Video::Saved(look.clone()));
    let frames = frames.lock().unwrap().clone();
    assert!(frames.len() > 60, "{} frames", frames.len());
    // As the window: its dots, halved; a frame every thirtieth of a second.
    assert!(frames.iter().all(|frame| frame.size == [1180, 760]));
    for pair in frames.windows(2) {
        assert!((pair[1].at - pair[0].at - 1.0 / 30.0).abs() < 1e-6, "{pair:?}");
    }
    // The card: navy all over for as long as its five words stay (0.3 s
    // in, 1.2 s whole, 0.25 s for the words to go), then clearing over
    // 0.3 s more; its words light on it while it's whole.
    let navy = |dot: [u8; 3]| dot[2] > dot[0].saturating_add(20) && dot[2] > 40 && dot[0] < 40;
    for frame in frames.iter().filter(|frame| frame.at < 1.74) {
        assert!(navy(frame.corner) && navy(frame.edge), "{frame:?}");
    }
    let cleared: Vec<&Frame> = frames.iter().filter(|frame| frame.at > 2.1).collect();
    assert!(
        cleared.iter().all(|frame| !navy(frame.edge)),
        "the card is gone by 2.1 s"
    );
    // The band: the same height from the card's end to the video's, one
    // line of words and room round it; the window under it.
    let band = cleared[0].band;
    assert!((60..=140).contains(&band), "{band}");
    assert!(
        cleared.iter().all(|frame| frame.band == band),
        "one height for the whole video"
    );
    assert!(cleared.iter().all(|frame| frame.corner == GROUND));
    // Words in it from the card's end on: each step's, then the closing
    // line, the band never without for longer than a sentence takes to
    // come in (0.3 s).
    let mut without = 0;
    for frame in &cleared {
        without = if frame.lit > 150 { 0 } else { without + 1 };
        assert!(without <= 9, "no words for {without} frames at {}", frame.at);
    }
    // It ends on what the lesson left, held 1.9 s under the closing line.
    let end = frames.last().unwrap();
    let held: Vec<&Frame> = frames.iter().filter(|frame| frame.at > end.at - 1.5).collect();
    assert!(
        held.iter().all(|frame| frame.below == end.below),
        "the end is held still"
    );
    assert!(held.iter().all(|frame| frame.lit > 150), "under the closing line");
    keep(&look);
    std::fs::remove_dir_all(folder).unwrap();
}

/// Video… offers the four shapes, the one used last ticked; a phone's
/// shape makes a frame of 1080 across; and the shape is remembered.
#[test]
#[cfg_attr(
    windows,
    ignore = "too long for GitHub's Windows, which draws a frame of a video in about a second: run on the Mac and on Linux"
)]
fn a_video_is_made_in_one_of_four_shapes_and_the_last_is_remembered() {
    let folder = folder("shapes");
    let (means, frames) = watched();
    let mut harness = harness_with(means);
    shown(&mut harness, json!({"title": "A square", "steps": [square()]}));
    assert_eq!(app(&mut harness).settings.video_shape, film::Shape::Window);
    harness.get_by_label("Video…").click();
    harness.run_steps(2);
    let ticked = |harness: &Harness<'_, App>, shape: &str| {
        harness.get_by_label(shape).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
    };
    for shape in ["Square (1:1)", "Portrait (4:5)", "Vertical (9:16)"] {
        assert!(!ticked(&harness, shape), "{shape}");
    }
    assert!(ticked(&harness, "As the window"));
    assert!(asked().is_empty(), "nowhere is asked before a shape is chosen");
    // Vertical: 1080 by 1920, its top 8 % and its foot 17 % the ground's.
    // (An MP4 where this computer makes one, else a GIF of that name.)
    save_to(Some(folder.join("vertical.mp4")));
    let vertical = as_made_here(folder.join("vertical.mp4"));
    harness.get_by_label("Vertical (9:16)").click();
    harness.run_steps(2);
    assert_eq!(asked().len(), 1);
    assert_eq!(app(&mut harness).settings.video_shape, film::Shape::Vertical);
    assert_eq!(made(&mut harness), Video::Saved(vertical.clone()));
    {
        let frames = frames.lock().unwrap();
        assert!(frames.iter().all(|frame| frame.size == [1080, 1920]));
        let end = frames.last().unwrap();
        assert!(
            end.band as f32 >= 0.08 * 1920.0 + 60.0 && end.band as f32 <= 0.4 * 1920.0,
            "{end:?}"
        );
        assert!(frames.iter().all(|frame| frame.band == end.band || frame.at < 2.0));
    }
    keep(&vertical);
    // The next time, Vertical is the one ticked; Square is 1080 by 1080.
    frames.lock().unwrap().clear();
    harness.run_steps(2);
    harness.get_by_label("Video…").click();
    harness.run_steps(2);
    assert!(ticked(&harness, "Vertical (9:16)") && !ticked(&harness, "As the window"));
    save_to(Some(folder.join("square.gif")));
    harness.get_by_label("Square (1:1)").click();
    harness.run_steps(2);
    assert_eq!(made(&mut harness), Video::Saved(folder.join("square.gif")));
    assert!(frames.lock().unwrap().iter().all(|frame| frame.size == [1080, 1080]));
    assert_eq!(app(&mut harness).settings.video_shape, film::Shape::Square);
    let bytes = std::fs::read(folder.join("square.gif")).unwrap();
    assert_eq!(film::gif::told(&bytes).expect("a GIF, whole").size, (540, 540));
    keep(&folder.join("square.gif"));
    std::fs::remove_dir_all(folder).unwrap();
}

// --- its pace and its camera ---------------------------------------------------------

/// What a copy was seen at, at each of its drawings: the pace its
/// lesson is shown at, how many steps the lesson has, and how wide its
/// first object is, in mm.
type Seen = Arc<std::sync::Mutex<Vec<(Option<f32>, usize, f64)>>>;

/// Means that note the copy at each of its drawings, and each frame.
fn followed() -> (film::Means, Seen, Arc<std::sync::Mutex<Vec<Frame>>>) {
    let (mut means, frames) = watched();
    let seen: Seen = Arc::default();
    let noted = seen.clone();
    means.each = Some(Arc::new(move |copy: &mut App, _, _| {
        let steps = copy.lesson().map_or(0, |lesson| lesson.steps);
        let design = copy.persons_design();
        let wide = (design.objects.first()).map_or(0.0, |object| object.path.tight_bounds().width());
        noted.lock().unwrap().push((copy.lesson_pace(), steps, wide));
    }));
    (means, seen, frames)
}

/// How long a GIF plays, in hundredths of a second.
fn lasts(file: &Path) -> u32 {
    film::gif::told(&std::fs::read(file).unwrap())
        .expect("a GIF, whole")
        .hundredths
}

/// A video shows its lesson at a pace of its own, the slowest there is
/// for a lesson this short, and never slower than the bar is set to;
/// and with Quick Cuts, which is ticked under Video… until it's
/// unticked, the pointer jumps from one place to the next.
#[test]
#[cfg_attr(
    windows,
    ignore = "too long for GitHub's Windows, which draws a frame of a video in about a second: run on the Mac and on Linux"
)]
fn a_video_has_a_pace_of_its_own_never_under_the_bars_and_quick_cuts_until_unticked() {
    let folder = folder("pace");
    let (means, seen, _) = followed();
    let mut harness = harness_with(means);
    shown(&mut harness, json!({"title": "A square", "steps": [square()]}));
    let paces = |seen: &Seen| {
        let mut paces: Vec<f32> = seen.lock().unwrap().iter().filter_map(|(pace, _, _)| *pace).collect();
        paces.dedup();
        seen.lock().unwrap().clear();
        paces
    };
    // The bar at 1: at the video's slowest, 1.25.
    app(&mut harness).settings.lesson_speed = 1.0;
    save_to(Some(folder.join("quick.gif")));
    video(&mut harness, "As the window");
    assert_eq!(made(&mut harness), Video::Saved(folder.join("quick.gif")));
    assert_eq!(paces(&seen), [1.25]);
    // The bar at 4: no slower than the bar is set to, and still no
    // faster than a video goes, 2.5.
    app(&mut harness).settings.lesson_speed = 4.0;
    save_to(Some(folder.join("fast.gif")));
    harness.run_steps(2);
    video(&mut harness, "As the window");
    assert_eq!(made(&mut harness), Video::Saved(folder.join("fast.gif")));
    assert_eq!(paces(&seen), [2.5]);
    assert!(lasts(&folder.join("fast.gif")) < lasts(&folder.join("quick.gif")));
    // Quick Cuts is ticked; unticked, it stays so, nothing is asked or
    // made, and the next video takes longer: the pointer goes the whole
    // way.
    app(&mut harness).settings.lesson_speed = 1.0;
    harness.run_steps(2);
    harness.get_by_label("Video…").click();
    harness.run_steps(2);
    let ticked = |harness: &Harness<'_, App>| {
        harness.get_by_label("Quick Cuts").accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
    };
    assert!(ticked(&harness) && app(&mut harness).settings.quick_cuts());
    let before = asked().len();
    harness.get_by_label("Quick Cuts").click();
    harness.run_steps(2);
    assert_eq!(
        (asked().len(), app(&mut harness).video()),
        (before, Video::Saved(folder.join("fast.gif")))
    );
    assert!(!app(&mut harness).settings.quick_cuts());
    harness.get_by_label("Video…").click();
    harness.run_steps(2);
    assert!(!ticked(&harness));
    save_to(Some(folder.join("whole.gif")));
    harness.get_by_label("As the window").click();
    assert_eq!(made(&mut harness), Video::Saved(folder.join("whole.gif")));
    let (quick, whole) = (lasts(&folder.join("quick.gif")), lasts(&folder.join("whole.gif")));
    assert!(whole >= quick + 20, "{whole} and {quick} hundredths");
    std::fs::remove_dir_all(folder).unwrap();
}

/// While the teacher looks for something that isn't there yet, nothing
/// is put in the video: its clock stops.
#[test]
fn what_the_teacher_waits_for_isnt_in_the_video() {
    let folder = folder("waits");
    let (mut means, frames) = watched();
    let spoiled = Arc::new(AtomicBool::new(false));
    let spoil = spoiled.clone();
    means.each = Some(Arc::new(move |copy: &mut App, _, _| {
        if copy.lesson().is_some() && !spoil.swap(true, Ordering::SeqCst) {
            let _ = copy.teach(json!({"stop": true}));
            let _ = copy.teach(json!({"steps": [
                {"say": "Press what isn't there.", "do": [{"click": {"label": "Embiggen", "panel": "Transform"}}]},
            ]}));
        }
    }));
    let mut harness = harness_with(means);
    shown(&mut harness, json!({"steps": [square()]}));
    app(&mut harness).settings.lesson_speed = 1.0;
    save_to(Some(folder.join("never.gif")));
    video(&mut harness, "As the window");
    assert!(matches!(made(&mut harness), Video::Failed(_)));
    let last = frames.lock().unwrap().last().expect("frames were made").at;
    // (The teacher looks for it for as long as it has patience, 2.5 s
    // of the lesson each time: with that in it, the video had come to
    // 7.9 s; without, to what the step takes besides, the panel opened
    // and the camera come in on it.)
    assert!(last < 4.0, "the video had come to {last} s");
    std::fs::remove_dir_all(folder).unwrap();
}

/// How often the camera came in over a video's frames, and how close
/// at its closest, against where it began.
fn came_in(frames: &[Frame]) -> (usize, f32) {
    let rest = frames[0].seen.width();
    let mut times = 0;
    for pair in frames.windows(2) {
        if pair[0].seen.width() > rest - 2.0 && pair[1].seen.width() <= rest - 2.0 {
            times += 1;
        }
    }
    let closest = frames.iter().map(|frame| frame.seen.width()).fold(f32::MAX, f32::min);
    (times, rest / closest)
}

/// In a phone's shape the camera comes in where the teacher stays off
/// the cloth (a field clicked, a note beside it, a value typed), once,
/// before the teacher uses it, never in a jump, with the pointer in the
/// picture whenever it presses, and is back out at the end; it doesn't
/// come in for a tool taken on the way to the cloth, where the picture
/// only goes along, no closer.
#[test]
#[cfg_attr(
    windows,
    ignore = "too long for GitHub's Windows, which draws a frame of a video in about a second: run on the Mac and on Linux"
)]
fn the_camera_comes_in_once_where_the_teacher_stays_off_the_cloth_and_not_for_a_tool_taken_on_the_way() {
    let folder = folder("camera");
    let (means, frames) = watched();
    let mut harness = harness_with(means);
    // A tool taken on the way: the picture is never closer.
    shown(&mut harness, json!({"steps": [square()]}));
    app(&mut harness).settings.lesson_speed = 1.0;
    // (An MP4 where this computer makes one, else a GIF of that name.)
    save_to(Some(folder.join("on-the-way.mp4")));
    video(&mut harness, "Vertical (9:16)");
    let on_the_way = as_made_here(folder.join("on-the-way.mp4"));
    assert_eq!(made(&mut harness), Video::Saved(on_the_way));
    {
        let mut frames = frames.lock().unwrap();
        let (times, closer) = came_in(&frames);
        assert_eq!((times, closer), (0, 1.0), "for a tool taken on the way");
        assert_eq!(app(&mut harness).video_camera().0, 0);
        for frame in frames.iter().filter(|frame| frame.pressing) {
            let at = frame.pointer.expect("a pointer that presses");
            assert!(frame.seen.contains(at), "pressed out of the picture at {}", frame.at);
        }
        frames.clear();
    }
    // A stay in a panel: the square picked, its width typed with a note
    // beside the field, and Escape after it.
    harness.get_by_label("End").click();
    harness.run_steps(3);
    app(&mut harness).settings.lesson_speed = 8.0;
    shown(
        &mut harness,
        json!({"steps": [
            {"say": "Pick the square.", "do": [{"key": "Escape"}, {"tool": "Select"}, {"click": {"object": 0}}]},
            {"say": "Type 30 into Width.", "do": [
                {"click": {"label": "Width", "panel": "Transform", "kind": "field"}, "tip": "Its width, in mm."},
                {"type": "30"},
                {"key": "Enter"},
            ]},
            {"say": "Let go of it.", "do": [{"key": "Escape"}]},
        ]}),
    );
    app(&mut harness).settings.lesson_speed = 1.0;
    save_to(Some(folder.join("camera.mp4")));
    video(&mut harness, "Vertical (9:16)");
    let camera = as_made_here(folder.join("camera.mp4"));
    assert_eq!(made(&mut harness), Video::Saved(camera.clone()));
    let frames = frames.lock().unwrap().clone();
    let (first, last) = (&frames[0], frames.last().unwrap());
    let (times, closer) = came_in(&frames);
    assert_eq!(times, 1, "the camera came in {times} times");
    assert!((1.3..=2.0).contains(&closer), "{closer}");
    assert_eq!(app(&mut harness).video_camera().0, 1);
    // (Half the window's width a second, and the point within which it's
    // taken to be there.)
    for pair in frames.windows(2) {
        let moved = (pair[1].seen.center() - pair[0].seen.center()).length();
        assert!(moved <= 1180.0 / 2.0 / 30.0 + 1.0, "{moved} at {}", pair[1].at);
    }
    for frame in frames.iter().filter(|frame| frame.pressing) {
        let at = frame.pointer.expect("a pointer that presses");
        assert!(
            frame.seen.contains(at),
            "pressed out of the picture at {}: {frame:?}",
            frame.at
        );
    }
    assert!(frames.iter().any(|frame| frame.pressing));
    assert!((last.seen.width() - first.seen.width()).abs() < 2.0, "{:?}", last.seen);
    keep(&camera);
    std::fs::remove_dir_all(folder).unwrap();
}

/// A step that `fixes` an earlier one isn't in the video, and the
/// earlier one is done there as it says; where that can't be shown,
/// the video is made again with the lesson as it was shown.
#[test]
#[cfg_attr(
    windows,
    ignore = "too long for GitHub's Windows, which draws a frame of a video in about a second: run on the Mac and on Linux"
)]
fn a_video_shows_a_step_as_a_later_one_put_it_right_or_else_the_lesson_as_it_was() {
    let folder = folder("fixes");
    let (means, seen, _) = followed();
    let mut harness = harness_with(means);
    let larger = json!({"step": 1, "say": "Draw a larger square.", "do": [
        {"tool": "Rectangle"},
        {"drag": {"from": {"mm": [-15, -15]}, "to": {"mm": [15, 15]}}},
    ]});
    let lesson = |fixes: Value| {
        json!({"title": "A square", "steps": [
            square(),
            {"say": "Let go of it.", "do": [{"key": "Escape"}], "fixes": fixes},
        ]})
    };
    // In the window both steps are shown, as they were given.
    shown(&mut harness, lesson(larger));
    let standing = app(&mut harness).lesson().unwrap();
    assert_eq!((standing.step, standing.steps, standing.state), (2, 2, State::Done));
    let wide = app(&mut harness).persons_design().objects[0]
        .path
        .tight_bounds()
        .width();
    assert!((wide - 20.0).abs() < 0.5, "{wide}");
    // In the video: one step, the square drawn 30 mm from the start.
    save_to(Some(folder.join("right.gif")));
    video(&mut harness, "As the window");
    assert_eq!(made(&mut harness), Video::Saved(folder.join("right.gif")));
    {
        let mut seen = seen.lock().unwrap();
        let (_, steps, wide) = *seen.last().unwrap();
        assert_eq!(steps, 1);
        assert!((wide - 30.0).abs() < 0.5, "{wide}");
        assert!(seen.iter().all(|(_, steps, _)| *steps <= 1));
        seen.clear();
    }
    // What a fix asks for can't be shown: the lesson as it was, whole.
    harness.get_by_label("End").click();
    harness.run_steps(3);
    shown(
        &mut harness,
        lesson(json!({"step": 1, "do": [{"click": {"label": "Embiggen", "panel": "Transform"}}]})),
    );
    save_to(Some(folder.join("as-shown.gif")));
    video(&mut harness, "As the window");
    assert_eq!(made(&mut harness), Video::Saved(folder.join("as-shown.gif")));
    let seen = seen.lock().unwrap();
    let (_, steps, wide) = *seen.last().unwrap();
    assert_eq!(steps, 2);
    assert!((wide - 20.0).abs() < 0.5, "{wide}");
    std::fs::remove_dir_all(folder).unwrap();
}

// --- asked for from the lesson's sentence, and of a lesson in Split -------------------

/// A finished lesson's sentence offers Save as video after Play it
/// again: it asks where at once, with no menu, and the video is in the
/// shape used last. Not while the lesson is being shown, nor while a
/// video is made.
#[test]
#[cfg_attr(
    windows,
    ignore = "too long for GitHub's Windows, which draws a frame of a video in about a second: run on the Mac and on Linux"
)]
fn a_finished_lessons_sentence_offers_save_as_video_in_the_shape_used_last() {
    let folder = folder("link");
    let mut harness = harness_with(slowly());
    let call = app(&mut harness).teach(json!({"title": "A square", "steps": [square()]}));
    harness.run_steps(3);
    assert!(harness.query_by_label("Save as video").is_none());
    answered(&mut harness, &call, 240.0).expect("shown");
    harness.run_steps(2);
    harness.get_by_label("Play it again");
    harness.get_by_label("Save as video");
    // (The shape used last: Square, chosen with nowhere to go.)
    save_to(None);
    video(&mut harness, "Square (1:1)");
    harness.run_steps(2);
    assert_eq!(asked().len(), 1);
    save_to(Some(folder.join("linked.gif")));
    harness.get_by_label("Save as video").click();
    harness.run_steps(2);
    assert_eq!(asked().len(), 2, "where is asked at once");
    assert!(harness.query_by_label("Square (1:1)").is_none(), "with no menu");
    assert!(matches!(app(&mut harness).video(), Video::Making(_)));
    assert!(harness.query_by_label("Save as video").is_none());
    assert_eq!(made(&mut harness), Video::Saved(folder.join("linked.gif")));
    let bytes = std::fs::read(folder.join("linked.gif")).unwrap();
    assert_eq!(film::gif::told(&bytes).expect("a GIF, whole").size, (540, 540));
    harness.run_steps(2);
    harness.get_by_label("Save as video");
    std::fs::remove_dir_all(folder).unwrap();
}

/// A lesson taken in Split is made a video too: of the lesson alone,
/// over the whole cloth, played through from its start with no turns;
/// and the person's own design is beside the teacher's afterwards as
/// they left it.
#[test]
#[cfg_attr(
    windows,
    ignore = "too long for GitHub's Windows, which draws a frame of a video in about a second: run on the Mac and on Linux"
)]
fn a_lesson_in_split_is_made_a_video_of_the_teachers_copy_over_the_whole_cloth() {
    let folder = folder("split");
    // (The copy at each of its drawings: whether it's in Split, and how
    // many objects its design has.)
    let seen: Arc<std::sync::Mutex<Vec<(bool, usize)>>> = Arc::default();
    let noted = seen.clone();
    let means = film::Means {
        each: Some(Arc::new(move |copy: &mut App, _, _| {
            let objects = copy.persons_design().objects.len();
            noted.lock().unwrap().push((copy.split().is_some(), objects));
        })),
        ..film::Means::default()
    };
    let mut harness = harness_with(means);
    let another = json!({"say": "And another beside it.", "do": [
        {"tool": "Rectangle"},
        {"drag": {"from": {"mm": [20, -10]}, "to": {"mm": [40, 10]}}},
    ]});
    let call = app(&mut harness).teach(json!({
        "title": "Two squares", "practice": true, "steps": [square(), another],
    }));
    harness.run_steps(3);
    // Once the teacher isn't moving, Video… can be
    // pressed there, the teacher's copy not being in front.
    let since = Instant::now();
    while app(&mut harness).lesson().expect("a lesson").acting {
        assert!(
            since.elapsed() < Duration::from_secs(60),
            "the first step is never over"
        );
        harness.step();
    }
    harness.run_steps(3);
    let sides = |harness: &mut Harness<'_, App>| {
        let app = app(harness);
        assert!(app.split().is_some(), "the lesson is in Split");
        (
            app.teachers_copy().expect("a copy").objects.len(),
            app.persons_design().objects.len(),
        )
    };
    let before = sides(&mut harness);
    assert_eq!(before.1, 0, "nothing of the lesson is on the person's own design");
    assert!(!harness.get_by_label("Video…").accesskit_node().is_disabled());
    save_to(Some(folder.join("split.gif")));
    video(&mut harness, "As the window");
    harness.run_steps(2);
    assert_eq!(made(&mut harness), Video::Saved(folder.join("split.gif")));
    // The copy the video was made on: never in Split, its cloth empty
    // to begin with and both squares on it by the end.
    {
        let seen = seen.lock().unwrap();
        assert!(seen.len() > 40, "{} drawings", seen.len());
        assert!(seen.iter().all(|(split, _)| !split), "the copy was in Split");
        assert_eq!((seen[0].1, seen.last().unwrap().1), (0, 2));
    }
    assert!(film::gif::told(&std::fs::read(folder.join("split.gif")).unwrap()).is_some());
    keep(&folder.join("split.gif"));
    // In the window: still in Split, each side as it was.
    harness.run_steps(2);
    assert_eq!(sides(&mut harness), before);
    drop(call);
    std::fs::remove_dir_all(folder).unwrap();
}

// --- recorded in the window, where it can't be made out of sight ----------------------

/// Means whose copy reaches for something a copy never does, at the
/// first drawing a frame would be made of: a lesson that can't be made
/// out of sight.
fn barred(mut means: film::Means) -> film::Means {
    means.each = Some(Arc::new(|_, _, _| {
        broidy_desktop::rehearsal::bars("a dialog");
    }));
    means
}

/// Has the dots of one color counted in each frame, besides what the
/// means already do with it.
fn counting(means: film::Means, color: [u8; 3]) -> (film::Means, Arc<std::sync::Mutex<Vec<usize>>>) {
    let counts = Arc::new(std::sync::Mutex::new(Vec::new()));
    let (noted, before) = (counts.clone(), means.frames.clone());
    let means = film::Means {
        frames: Some(Arc::new(move |shot: &film::Shot<'_>| {
            if let Some(before) = &before {
                before(shot);
            }
            let dots = shot.rgba.as_chunks::<4>().0.iter();
            let count = dots.filter(|dot| dot[..3] == color).count();
            noted.lock().unwrap().push(count);
        })),
        ..means
    };
    (means, counts)
}

/// Draws the window until it says the video is being recorded in it.
fn recorded_here(harness: &mut Harness<'_, App>) {
    let mut wait = Wait::new();
    while harness.query_by_label_contains("Recording the video here").is_none() {
        let video = app(harness).video();
        assert!(!matches!(video, Video::Failed(_)), "never recorded here: {video:?}");
        wait.on(harness, "never recorded here");
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Draws the window, a video being recorded in it, past the notice and
/// the card and into the lesson.
fn played_here(harness: &mut Harness<'_, App>) {
    let mut wait = Wait::new();
    while app(harness).lesson().is_none_or(|lesson| !lesson.acting) {
        wait.on(harness, "the lesson never played");
        harness.step();
    }
    note(harness);
}

/// A lesson the copy can't carry out is recorded in the window instead:
/// the lesson is taken back to its start, the window says for a moment
/// that it's being recorded (which isn't in the video), and then the
/// lesson plays by itself, its bar not drawn and the person's input
/// held off, each frame made of the window's own picture: the card, the
/// band over the whole window with each step's words, the closing line.
/// Afterwards the bar is back, the lesson is at its end and the speed
/// as it was.
#[test]
fn a_lesson_that_cant_be_made_out_of_sight_is_recorded_in_the_window() {
    let folder = folder("here");
    let (means, frames) = watched();
    // (The grey of the tag that says where the person's own pointer is
    // while the window is the teacher's.)
    let (means, tagged) = counting(means, [110, 110, 110]);
    let mut harness = harness_with(barred(means));
    shown(&mut harness, json!({"title": "A square", "steps": [square()]}));
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    save_to(Some(folder.join("here.gif")));
    video(&mut harness, "As the window");
    recorded_here(&mut harness);
    assert!(matches!(app(&mut harness).video(), Video::Making(_)));
    assert!(harness.query_by_label("End").is_none(), "the bar isn't drawn");
    assert!(harness.query_by_label("Making the video").is_none());
    assert_eq!(
        app(&mut harness).document().design.objects.len(),
        0,
        "back at its start"
    );
    assert!(frames.lock().unwrap().is_empty(), "the notice isn't in the video");
    // The person's input is held off: no tool is taken by a key, and
    // nothing is drawn on the cloth.
    let tool = app(&mut harness).tools.in_hand();
    harness.key_press(egui::Key::E);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.in_hand(), tool);
    assert!(frames.lock().unwrap().is_empty(), "nor is anything of its 1.6 s");
    // It plays by itself, and the video is whole.
    assert_eq!(made(&mut harness), Video::Saved(folder.join("here.gif")));
    let bytes = std::fs::read(folder.join("here.gif")).unwrap();
    assert!(film::gif::told(&bytes).is_some(), "a GIF, whole");
    holds(&folder, &["here.gif"]);
    // (How its making stood is kept of a video recorded here as well.)
    let stood = app(&mut harness).video_told().expect("how its making stood");
    assert!(
        stood.contains(" frames in ") && !stood.contains("and 0 frames") && stood.contains("; drawn by "),
        "{stood}"
    );
    {
        let frames = frames.lock().unwrap();
        assert!(frames.len() > 60, "{} frames", frames.len());
        for pair in frames.windows(2) {
            assert!((pair[1].at - pair[0].at - 1.0 / 30.0).abs() < 1e-6, "{pair:?}");
        }
        // As the window: as wide, and as much taller as the band is
        // tall, the window whole under it.
        let end = frames.last().unwrap();
        assert!((60..=140).contains(&end.band), "{end:?}");
        assert_eq!(end.size, [1180, 760 + end.band]);
        assert!(frames.iter().all(|frame| frame.size == end.size));
        // The card first, navy all over; then the band, with words; and
        // the end held under the closing line.
        let navy = |dot: [u8; 3]| dot[2] > dot[0].saturating_add(20) && dot[2] > 40 && dot[0] < 40;
        assert!(navy(frames[5].corner) && navy(frames[5].edge), "{:?}", frames[5]);
        let cleared: Vec<&Frame> = frames.iter().filter(|frame| frame.at > 2.1).collect();
        assert!(
            cleared
                .iter()
                .all(|frame| frame.band == end.band && frame.corner == GROUND)
        );
        let held: Vec<&Frame> = frames.iter().filter(|frame| frame.at > end.at - 1.2).collect();
        assert!(
            held.iter().all(|frame| frame.below == end.below),
            "the end is held still"
        );
        assert!(held.iter().all(|frame| frame.lit > 150), "under the closing line");
        // The teacher's pointer is in it, pressing as the square is drawn.
        assert!(frames.iter().any(|frame| frame.pressing && frame.pointer.is_some()));
        // The person's own pointer has no tag in it, though it's over
        // the window.
        // (The tag is some 430 dots of it; the window has 44 besides.)
        let most = tagged.lock().unwrap().iter().copied().max();
        assert!(most.is_some_and(|most| most < 150), "{most:?} dots of the tag's grey");
    }
    keep(&folder.join("here.gif"));
    // Afterwards: the bar is back and says where the video is; the
    // lesson is at its end, the square drawn; the speed as it was.
    harness.run_steps(3);
    harness.get_by_label("End");
    harness.get_by_label("Saved as here.gif");
    let standing = app(&mut harness).lesson().expect("the lesson stays open");
    assert_eq!((standing.step, standing.state), (1, State::Done));
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    assert_eq!(app(&mut harness).settings.lesson_speed(), 8.0);
    assert_eq!(app(&mut harness).lesson_pace(), None);
    std::fs::remove_dir_all(folder).unwrap();
}

/// Escape gives a video recorded in the window up: nothing of it is
/// kept, and the lesson stays open, stopped where it was, its bar back.
#[test]
fn escape_gives_up_a_video_recorded_in_the_window_and_leaves_the_lesson_open() {
    let folder = folder("given-up-here");
    let mut harness = harness_with(barred(film::Means::default()));
    shown(&mut harness, json!({"title": "A square", "steps": [square()]}));
    save_to(Some(folder.join("never.gif")));
    video(&mut harness, "As the window");
    recorded_here(&mut harness);
    played_here(&mut harness);
    harness.run_steps(3);
    assert!(matches!(app(&mut harness).video(), Video::Making(_)));
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).video(), Video::None);
    let standing = app(&mut harness).lesson().expect("the lesson stays open");
    assert!(!standing.acting || standing.state == State::Paused, "{standing:?}");
    harness.get_by_label("End");
    assert!(harness.query_by_label_contains("Saved as").is_none());
    assert_eq!(app(&mut harness).lesson_pace(), None);
    holds(&folder, &[]);
    std::fs::remove_dir_all(folder).unwrap();
}

/// A lesson in Split that can't be made out of sight isn't recorded in
/// the window, which holds two designs then: no video is saved, the bar
/// says so, and each side is as it was.
#[test]
fn a_lesson_in_split_that_cant_be_made_out_of_sight_isnt_recorded_in_the_window() {
    let folder = folder("split-here");
    let mut harness = harness_with(barred(film::Means::default()));
    let call = app(&mut harness).teach(json!({
        "title": "A square", "practice": true, "steps": [square()],
    }));
    harness.run_steps(3);
    let since = Instant::now();
    while app(&mut harness).lesson().expect("a lesson").acting {
        assert!(since.elapsed() < Duration::from_secs(60), "the step is never over");
        harness.step();
    }
    harness.run_steps(3);
    let sides = |harness: &mut Harness<'_, App>| {
        let app = app(harness);
        assert!(app.split().is_some(), "the lesson is in Split");
        (
            app.teachers_copy().expect("a copy").objects.len(),
            app.persons_design().objects.len(),
        )
    };
    let before = sides(&mut harness);
    save_to(Some(folder.join("never.gif")));
    video(&mut harness, "As the window");
    harness.run_steps(2);
    let said = match made(&mut harness) {
        Video::Failed(said) => said,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        said,
        "The video couldn't be saved: this computer can't draw it out of sight"
    );
    harness.run_steps(2);
    assert!(harness.query_by_label_contains("Recording the video here").is_none());
    harness.get_by_label(&said);
    assert_eq!(sides(&mut harness), before);
    holds(&folder, &[]);
    drop(call);
    std::fs::remove_dir_all(folder).unwrap();
}

/// A window that draws itself twice over for one picture (as it does
/// where a menu or a list is first laid out) gives a video recorded in
/// it one frame of that picture, the lesson gone on once: not two, the
/// first of them as the lesson stood before what the picture shows.
#[test]
fn a_window_drawn_twice_for_one_picture_makes_one_frame_of_a_video_recorded_in_it() {
    let folder = folder("here-twice");
    let (means, frames) = watched();
    let mut harness = harness_with(barred(means));
    shown(&mut harness, json!({"title": "A square", "steps": [square()]}));
    save_to(Some(folder.join("never.gif")));
    video(&mut harness, "As the window");
    recorded_here(&mut harness);
    played_here(&mut harness);
    harness.run_steps(3);
    // (Two drawings of the window: how many frames they made.)
    let mut made_by = |twice: bool| {
        let before = frames.lock().unwrap().len();
        if twice {
            harness.ctx.request_discard("drawn twice, for the test");
        }
        harness.step();
        harness.step();
        frames.lock().unwrap().len() - before
    };
    assert_eq!(made_by(false), 2);
    assert_eq!(made_by(true), 2, "the first of the two drawn twice over");
    assert_eq!(made_by(false), 2);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).video(), Video::None);
    holds(&folder, &[]);
    std::fs::remove_dir_all(folder).unwrap();
}

/// In a phone's shape a video recorded in the window shows a part of
/// it, with a thin line round that part for whoever watches the window.
/// The line is drawn only while the camera is at rest and has been for
/// two of the window's pictures: a picture the window takes of itself
/// may be of the drawing after the one it was asked in, so a line that
/// went along with the camera would be in the frame.
#[test]
#[cfg_attr(
    windows,
    ignore = "too long for GitHub's Windows, which draws a frame of a video in about a second: run on the Mac and on Linux"
)]
fn the_line_round_what_a_video_recorded_in_the_window_shows_is_drawn_only_while_its_camera_rests() {
    let folder = folder("here-line");
    let mut harness = harness_with(barred(film::Means::default()));
    shown(&mut harness, json!({"title": "A square", "steps": [square()]}));
    save_to(Some(folder.join("here.gif")));
    video(&mut harness, "Vertical (9:16)");
    recorded_here(&mut harness);
    // (At each drawing of the window: the part the camera is on, and
    // whether the line is drawn.)
    let mut stood: Vec<(egui::Rect, bool)> = Vec::new();
    let mut wait = Wait::new();
    while matches!(app(&mut harness).video(), Video::Making(_)) {
        wait.on(&mut harness, "never over");
        harness.step();
        if let Some(now) = app(&mut harness).video_in_window() {
            stood.push(now);
        }
    }
    note(&mut harness);
    assert_eq!(app(&mut harness).video(), Video::Saved(folder.join("here.gif")));
    let whole = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1180.0, 760.0));
    assert!(
        stood
            .iter()
            .all(|(on, _)| whole.contains_rect(*on) && on.width() < 700.0)
    );
    let moved = stood.windows(2).filter(|pair| pair[0].0 != pair[1].0).count();
    assert!(
        moved > 5,
        "the camera went along {moved} times: the tools' bar is out of its part"
    );
    let lined = stood.iter().filter(|(_, line)| *line).count();
    assert!(lined > 30, "the line was drawn {lined} times of {}", stood.len());
    for (at, three) in stood.windows(3).enumerate() {
        let rests = three[0].0 == three[2].0 && three[1].0 == three[2].0;
        assert_eq!(three[2].1, rests, "at {at}: {three:?}");
    }
    std::fs::remove_dir_all(folder).unwrap();
}
