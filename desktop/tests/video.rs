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

/// A square drawn by a lesson: 20 mm, in the middle of the hoop.
fn square() -> Value {
    json!({"say": "Draw a square.", "do": [
        {"tool": "Rectangle"},
        {"drag": {"from": {"mm": [-10, -10]}, "to": {"mm": [10, 10]}}},
    ]})
}

/// Draws the window until the video being made is over, one way or the
/// other: by the computer's own clock, which the copy works by.
fn made(harness: &mut Harness<'_, App>) -> Video {
    let since = Instant::now();
    loop {
        harness.step();
        match app(harness).video() {
            Video::Making(_) if since.elapsed() < Duration::from_secs(180) => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Video::Making(share) => panic!("still being made after three minutes, at {share}"),
            over => return over,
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
    harness.get_by_label("Video…").click();
    harness.run_steps(2);
    // Asked once: in no folder (the design has no file), under the
    // lesson's title as a file can be named, as an MP4 where one can be
    // made (on a Mac it can).
    assert_eq!(
        asked(),
        [(None, "A square 20 mm".to_string(), cfg!(target_os = "macos"))]
    );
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
    harness.get_by_label("Video…").click();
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
    harness.get_by_label("Video…").click();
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
    harness.get_by_label("Video…").click();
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
    harness.get_by_label("Video…").click();
    harness.run_steps(2);
    assert_eq!(asked().len(), 1);
    assert_eq!(app(&mut harness).video(), Video::None);
    assert!(harness.query_by_label_contains("Making the video").is_none());
    // Cancel.
    save_to(Some(folder.join("given up.gif")));
    harness.get_by_label("Video…").click();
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
    harness.get_by_label("Video…").click();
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
        each: Some(Arc::new(move |copy: &mut App, _, frame| {
            if frame >= 12 && !spoil.swap(true, Ordering::SeqCst) {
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
    harness.get_by_label("Video…").click();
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
    harness.get_by_label("Video…").click();
    harness.run_steps(2);
    assert_eq!(
        asked(),
        [(None, "How to draw a square".to_string(), cfg!(target_os = "macos"))]
    );
}
