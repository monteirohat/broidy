//! Teaching Mode's rehearsal: a lesson played out of sight, by a copy of
//! the app with no window, before the person is shown any of it.
//!
//! A lesson is handed over through [`App::teach`], as the server's own
//! call hands it; no server listens and no agent runs. The copy runs on
//! a thread of its own, on a clock of its own; where a test holds it
//! still, or looks into it, it does so through the seam the copy offers
//! ([`Means::each`]), and the time limits are told by a clock the test
//! owns. Nothing here reaches the network, a dialog, a file of anyone's
//! or the settings of whoever runs it: every file is in a folder of the
//! test's own.

use broidy_desktop::app::{App, Command, MenuBar};
use broidy_desktop::clipboard::Clipboard;
use broidy_desktop::rehearsal::{self, Asked, Clock, Means};
use broidy_desktop::settings::Settings;
use broidy_desktop::teacher::State;
use broidy_desktop::tools::Tool;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const FRAME: f32 = 0.05;

type Answer = Receiver<Result<String, String>>;

/// A window whose lessons are rehearsed first, as the app's are, by
/// what `means` says.
fn harness_with<'a>(theme: egui::Theme, settings: Settings, means: Means) -> Harness<'a, App> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1180.0, 760.0))
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_step_dt(FRAME)
        .wgpu()
        .build_eframe(move |created| {
            let mut app = App::new(&created.egui_ctx, settings, MenuBar::InWindow);
            app.clipboard = Clipboard::Handed(None);
            app.import_file = |_| None;
            app.rehearsal = means;
            app.run(Command::New, &created.egui_ctx);
            app
        });
    harness.run_steps(3);
    harness
}

fn quick() -> Settings {
    let mut settings = Settings::default();
    settings.lesson_speed = 8.0;
    settings
}

fn harness<'a>() -> Harness<'a, App> {
    harness_with(egui::Theme::Light, quick(), Means::default())
}

fn app<'a>(harness: &'a mut Harness<'_, App>) -> &'a mut App {
    harness.state_mut()
}

fn keep(harness: &mut Harness<'_, App>, name: &str) {
    let Some(folder) = std::env::var_os("BROIDY_SCREENS") else {
        return;
    };
    let picture = harness.render().expect("the screen is drawn");
    std::fs::create_dir_all(&folder).unwrap();
    picture.save(Path::new(&folder).join(format!("{name}.png"))).unwrap();
}

/// Draws frames until the call is answered, the copy being given its
/// time: at most half a minute of the real clock.
fn answered(harness: &mut Harness<'_, App>, call: &Answer) -> Result<String, String> {
    for _ in 0..15000 {
        if let Ok(answer) = call.try_recv() {
            return answer;
        }
        harness.step();
        std::thread::sleep(Duration::from_millis(2));
    }
    let standing = app(harness).lesson();
    panic!("not answered: {standing:?}")
}

/// Draws frames until something is so.
fn until(harness: &mut Harness<'_, App>, what: &str, so: impl Fn(&mut Harness<'_, App>) -> bool) {
    for _ in 0..15000 {
        if so(harness) {
            return;
        }
        harness.step();
        std::thread::sleep(Duration::from_millis(2));
    }
    let standing = app(harness).lesson();
    panic!("never {what}: {standing:?}")
}

fn square() -> Value {
    json!({"say": "Draw a square.", "do": [
        {"tool": "Rectangle"},
        {"drag": {"from": {"mm": [-10, -10]}, "to": {"mm": [10, 10]}}},
    ]})
}

fn another() -> Value {
    json!({"say": "And another beside it.", "do": [
        {"key": "Escape"},
        {"tool": "Rectangle"},
        {"drag": {"from": {"mm": [20, -10]}, "to": {"mm": [40, 10]}}},
    ]})
}

/// A step that can't be shown: nothing in the window goes by that name.
fn wrong() -> Value {
    json!({"say": "Press what isn't there.", "do": [{"click": "No Such Control Anywhere"}]})
}

fn objects(harness: &mut Harness<'_, App>) -> usize {
    app(harness).document().design.objects.len()
}

/// What holds the copy where it is, at a frame of its own, until it's
/// let go; and tells whether a copy is still running.
#[derive(Clone)]
struct Hold {
    held: Arc<AtomicBool>,
    /// A copy has got as far as where it's held.
    there: Arc<AtomicBool>,
    means: Means,
}

impl Hold {
    /// The copy is held from its frame `at` on.
    fn at(at: usize) -> Hold {
        let held = Arc::new(AtomicBool::new(true));
        let there = Arc::new(AtomicBool::new(false));
        let (holding, got_there) = (held.clone(), there.clone());
        let means = Means {
            each: Some(Arc::new(move |_, _, frame| {
                while frame >= at && holding.load(Ordering::SeqCst) {
                    got_there.store(true, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(1));
                }
            })),
            ..Means::default()
        };
        Hold { held, there, means }
    }

    /// Waits for a copy to be where it's held.
    fn holding(&self) {
        for _ in 0..10000 {
            if self.there.load(Ordering::SeqCst) {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("no copy got as far as where it's held")
    }

    fn let_go(&self) {
        self.held.store(false, Ordering::SeqCst);
    }

    /// Whether a copy still runs: it has the seam for as long as it does
    /// (besides this and the app).
    fn running(&self) -> bool {
        self.means.each.as_ref().is_some_and(|each| Arc::strong_count(each) > 2)
    }

    /// Waits for no copy to be running.
    fn ended(&self) {
        for _ in 0..5000 {
            if !self.running() {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("a copy is still running")
    }
}

// --- what a rehearsal catches, and what the agent is told -----------------------------

/// A lesson is played out of sight first, and nothing of it is in the
/// window meanwhile: no lesson open, the design as it was, and where
/// the lesson's bar will be, a word that it's being prepared. Then it's
/// shown, as it would have been.
#[test]
fn a_lesson_is_rehearsed_out_of_sight_and_then_shown() {
    for (theme, look) in [(egui::Theme::Light, "light"), (egui::Theme::Dark, "dark")] {
        let hold = Hold::at(12);
        let mut harness = harness_with(theme, quick(), hold.means.clone());
        assert!(!app(&mut harness).preparing());
        let call = app(&mut harness).teach(json!({"title": "A square", "steps": [square()]}));
        harness.run_steps(4);
        // Held in the middle of its rehearsal: nothing shown yet.
        assert!(app(&mut harness).preparing());
        assert!(app(&mut harness).lesson().is_none());
        assert_eq!(objects(&mut harness), 0);
        assert!(call.try_recv().is_err());
        harness.get_by_label("Preparing the lesson…");
        assert!(harness.query_by_label("End").is_none());
        keep(&mut harness, &format!("teaching-preparing-{look}"));
        // The person's window is theirs meanwhile.
        assert_eq!(app(&mut harness).rehearsals(), 1);
        hold.let_go();
        until(&mut harness, "shown in the window", |harness| {
            app(harness).lesson().is_some()
        });
        assert!(!app(&mut harness).preparing());
        assert!(harness.query_by_label("Preparing the lesson…").is_none());
        let said = answered(&mut harness, &call).expect("shown");
        assert!(said.contains("1 step") && said.contains("shown"), "{said}");
        assert_eq!(objects(&mut harness), 1);
        hold.ended();
        // (Once: what plays in the window isn't rehearsed again.)
        assert_eq!(app(&mut harness).rehearsals(), 1);
    }
}

/// A step that can't be carried out is found out of sight: the agent is
/// told which and why, as the window would have said it, and that none
/// of the lesson was shown. Nothing of it ever was: no lesson was open,
/// and the design has nothing to take back.
#[test]
fn a_step_that_cant_be_shown_is_caught_before_anything_is_shown() {
    let mut harness = harness();
    let call = app(&mut harness).teach(json!({"title": "Wrong", "steps": [wrong(), square()]}));
    let mut opened = false;
    let why = loop {
        harness.step();
        opened |= app(&mut harness).lesson().is_some();
        if let Ok(answer) = call.try_recv() {
            break answer.expect_err("it can't be shown");
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    assert!(!opened, "the lesson was open in the window");
    assert!(why.starts_with("Step 1, action 1:"), "{why}");
    assert!(why.contains("No Such Control Anywhere"), "{why}");
    // (What's there, as the window says it of a control that isn't.)
    assert!(why.contains("What's there:"), "{why}");
    assert!(
        why.contains("out of sight") && why.contains("None of the lesson has been shown"),
        "{why}"
    );
    assert!(why.contains("the whole lesson"), "{why}");
    assert_eq!(objects(&mut harness), 0);
    assert!(!app(&mut harness).document().can_undo());
    assert!(app(&mut harness).lesson().is_none());
    assert!(!app(&mut harness).preparing());
}

/// A failure at a later step: the steps before it are shown at once, as
/// if they'd been given with more to come, and the agent is told to give
/// only the steps from the failed one on, which join them.
#[test]
fn a_failure_at_a_later_step_shows_the_steps_before_it() {
    let mut harness = harness();
    let call = app(&mut harness).teach(json!({"title": "Two", "steps": [square(), wrong()]}));
    let why = answered(&mut harness, &call).expect_err("its second step can't be shown");
    assert!(why.starts_with("Step 2, action 1:"), "{why}");
    assert!(why.contains("Step 1 is being shown now"), "{why}");
    assert!(why.contains("from step 2 on"), "{why}");
    let standing = app(&mut harness).lesson().expect("the first step is shown");
    assert_eq!((standing.steps, standing.more), (1, true));
    // The step put right joins the lesson: the second of two.
    let call = app(&mut harness).teach(json!({"steps": [another()]}));
    let said = answered(&mut harness, &call).expect("shown");
    assert!(said.contains("2 steps"), "{said}");
    assert_eq!(objects(&mut harness), 2);
    let standing = app(&mut harness).lesson().expect("still open");
    assert_eq!((standing.steps, standing.state), (2, State::Done));
}

/// A rehearsal isn't the window, and can be wrong: a lesson refused
/// twice running for the very same reason is shown the second time, and
/// the window judges. A lesson that passes in between clears that.
#[test]
fn the_same_failure_twice_running_is_shown_anyway() {
    let mut harness = harness();
    let lesson = || json!({"title": "Wrong", "steps": [wrong()]});
    let call = app(&mut harness).teach(lesson());
    let first = answered(&mut harness, &call).expect_err("refused out of sight");
    assert!(first.contains("out of sight"), "{first}");
    assert!(app(&mut harness).lesson().is_none());
    // The same again: shown, and it's the window that says so now.
    let call = app(&mut harness).teach(lesson());
    let second = answered(&mut harness, &call).expect_err("it can't be shown there either");
    assert!(!second.contains("out of sight"), "{second}");
    assert!(second.contains("the lesson waits there"), "{second}");
    let standing = app(&mut harness).lesson().expect("open in the window");
    assert_eq!(standing.state, State::Stopped);
    // (Rehearsed both times: that's how the reason is known to be the same.)
    assert_eq!(app(&mut harness).rehearsals(), 2);
    let stop = app(&mut harness).teach(json!({"stop": true}));
    answered(&mut harness, &stop).expect("closed");
    // One that passes, and the wrong one is refused out of sight again.
    let call = app(&mut harness).teach(json!({"steps": [square()]}));
    answered(&mut harness, &call).expect("shown");
    let stop = app(&mut harness).teach(json!({"stop": true}));
    answered(&mut harness, &stop).expect("closed");
    let call = app(&mut harness).teach(lesson());
    let again = answered(&mut harness, &call).expect_err("refused out of sight");
    assert!(again.contains("out of sight"), "{again}");
    assert!(app(&mut harness).lesson().is_none());
}

/// A lesson prepared for a window that has changed since isn't shown:
/// the design, what's picked, the tool in hand or how the cloth is
/// looked at was changed by the person while it was rehearsed.
#[test]
fn a_lesson_rehearsed_for_a_window_that_changed_isnt_shown() {
    let hold = Hold::at(12);
    let mut harness = harness_with(egui::Theme::Light, quick(), hold.means.clone());
    let call = app(&mut harness).teach(json!({"steps": [square()]}));
    harness.run_steps(3);
    app(&mut harness).tools.take(Tool::Fill);
    harness.run_steps(2);
    hold.let_go();
    let why = answered(&mut harness, &call).expect_err("the window changed");
    assert!(why.contains("changed while the lesson was being prepared"), "{why}");
    assert!(why.contains("None of it was shown"), "{why}");
    assert!(app(&mut harness).lesson().is_none());
    assert_eq!(objects(&mut harness), 0);
}

/// A lesson asked for while another is still being rehearsed takes its
/// place: the first is never shown, and its call is told so.
#[test]
fn a_second_call_takes_the_place_of_one_being_rehearsed() {
    let hold = Hold::at(12);
    let mut harness = harness_with(egui::Theme::Light, quick(), hold.means.clone());
    let first = app(&mut harness).teach(json!({"title": "First", "steps": [square(), another()]}));
    harness.run_steps(3);
    let second = app(&mut harness).teach(json!({"title": "Second", "steps": [square()]}));
    harness.run_steps(2);
    let why = first.try_recv().expect("answered").expect_err("it wasn't shown");
    assert!(why.contains("asked again before that lesson was shown"), "{why}");
    hold.let_go();
    let said = answered(&mut harness, &second).expect("shown");
    assert!(said.contains("1 step"), "{said}");
    assert_eq!(objects(&mut harness), 1);
    hold.ended();
}

// --- the time limits, by a clock the test owns ----------------------------------------

/// A clock that says what the test sets it to.
fn clock() -> (Clock, Arc<AtomicU64>) {
    let millis = Arc::new(AtomicU64::new(0));
    let read = millis.clone();
    (
        Clock::of(move || Duration::from_millis(read.load(Ordering::SeqCst))),
        millis,
    )
}

/// The copy has twenty seconds of its own, by the clock: a rehearsal
/// that isn't through by then is no rehearsal, and the lesson starts in
/// the window as if there had been none.
#[test]
fn a_rehearsal_past_its_own_time_is_none_and_the_window_judges() {
    assert_eq!(rehearsal::BUDGET, Duration::from_secs(20));
    assert_eq!(rehearsal::PATIENCE, Duration::from_secs(26));
    let (clock, millis) = clock();
    // (From its twelfth frame on, each frame of the copy's is a second
    // on the clock: the lesson can't be through in the eight left.)
    let ticking = millis.clone();
    let frames = Arc::new(AtomicUsize::new(0));
    let counted = frames.clone();
    let means = Means {
        clock,
        each: Some(Arc::new(move |_, _, frame| {
            counted.store(frame, Ordering::SeqCst);
            if frame >= 12 {
                ticking.fetch_add(1000, Ordering::SeqCst);
            }
        })),
        ..Means::default()
    };
    let mut harness = harness_with(egui::Theme::Light, quick(), means);
    // A lesson that's wrong at its end, far past what the copy has time for.
    let mut steps: Vec<Value> = (0..12)
        .map(|n| json!({"say": format!("Read this sentence, the {n}th of them, slowly and with care, twice.")}))
        .collect();
    steps.push(wrong());
    let call = app(&mut harness).teach(json!({"steps": steps}));
    // Shown in the window, though its last step is wrong: the copy never got there.
    until(&mut harness, "shown in the window", |harness| {
        app(harness).lesson().is_some()
    });
    assert!(call.try_recv().is_err());
    assert!((12..40).contains(&frames.load(Ordering::SeqCst)), "{frames:?}");
    let standing = app(&mut harness).lesson().expect("open");
    assert_eq!((standing.steps, standing.state), (13, State::Showing));
}

/// The app waits twenty-six seconds for a copy, by the clock, and no
/// longer: one that hasn't answered by then is given up, told to stop,
/// and the lesson starts in the window as if there had been none.
#[test]
fn a_copy_that_doesnt_answer_in_time_is_given_up_and_ended() {
    let (clock, millis) = clock();
    let hold = Hold::at(12);
    let mut means = hold.means.clone();
    means.clock = clock;
    let mut harness = harness_with(egui::Theme::Light, quick(), means);
    let call = app(&mut harness).teach(json!({"steps": [square()]}));
    harness.run_steps(3);
    // (Held first: a copy that the clock overtook before then would give
    // up by itself, its own time being told by the same clock.)
    hold.holding();
    millis.store(25_000, Ordering::SeqCst);
    harness.run_steps(3);
    assert!(app(&mut harness).preparing() && app(&mut harness).lesson().is_none());
    millis.store(26_500, Ordering::SeqCst);
    harness.run_steps(3);
    assert!(!app(&mut harness).preparing());
    assert!(app(&mut harness).lesson().is_some(), "the lesson starts in the window");
    // The copy, still held, is told to stop: let go, it ends there.
    assert!(hold.running());
    hold.let_go();
    hold.ended();
    let said = answered(&mut harness, &call).expect("shown");
    assert!(said.contains("1 step"), "{said}");
    assert_eq!(objects(&mut harness), 1);
}

// --- what a rehearsing copy is, and what it never does ---------------------------------

/// A folder of the test's own, with settings kept in it that say what
/// a copy must leave alone: an agent set up, a file opened lately.
/// (Not the server on: the test's own app would open it.)
fn kept(name: &str) -> (PathBuf, Settings) {
    let folder = std::env::temp_dir().join(format!("broidy-rehearsal-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let design = folder.join("mine.svg");
    std::fs::write(&design, "<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();
    let written = json!({"assistant": "claude", "recent": [design], "lesson_speed": 2.0});
    std::fs::write(folder.join("settings.json"), written.to_string()).unwrap();
    let settings = Settings::kept_in(folder.join("settings.json"));
    (folder, settings)
}

fn listed(folder: &Path) -> Vec<String> {
    let mut there: Vec<String> = (std::fs::read_dir(folder).unwrap().flatten())
        .map(|each| each.file_name().to_string_lossy().into_owned())
        .collect();
    there.sort();
    there
}

/// The copy is the window as it is: the design with what isn't saved of
/// it, what's picked, the tool in hand, how the cloth is looked at, the
/// window's size and the lesson. And it's a copy: of the design and of
/// the settings in memory, which are kept nowhere.
#[test]
fn the_copy_is_given_the_window_as_it_is() {
    let (folder, mut settings) = kept("staged");
    settings.look.jumps = true;
    settings.lesson_speed = 8.0;
    let mut harness = harness_with(
        egui::Theme::Light,
        settings,
        Means {
            on: false,
            ..Means::default()
        },
    );
    // Two squares, the first picked with the arrow: by a lesson, shown
    // at once (nothing is rehearsed in this window).
    let pick =
        json!({"say": "Pick the first.", "do": [{"key": "Escape"}, {"tool": "Select"}, {"click": {"object": 0}}]});
    let call = app(&mut harness).teach(json!({"steps": [square(), another(), pick]}));
    answered(&mut harness, &call).expect("shown");
    let stop = app(&mut harness).teach(json!({"stop": true}));
    harness.run_steps(2);
    stop.try_recv().expect("closed").expect("closed");
    let ctx = harness.ctx.clone();
    app(&mut harness).tools.take(Tool::Nodes);
    app(&mut harness).settings.shows_lessons_at(2.0);
    harness.run_steps(2);
    let staged = Arc::new(app(&mut harness).staged(&ctx));
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    let told = seen.clone();
    let means = Means {
        each: Some(Arc::new(move |copy: &mut App, ctx: &egui::Context, frame| {
            if frame != 11 {
                return;
            }
            let design = &copy.document().design;
            let picked: Vec<String> = (copy.document().selection().iter())
                .filter_map(|id| design.object(*id))
                .map(|object| object.name.clone())
                .collect();
            let size = ctx.content_rect().size();
            told.lock().unwrap().extend([
                format!("objects {}", design.objects.len()),
                format!("picked {picked:?}"),
                format!("tool {:?}", copy.tools.in_hand()),
                format!("jumps {}", copy.settings.look.jumps),
                format!("size {} x {}", size.x, size.y),
                format!("kept {:?}", copy.settings.folder()),
                format!("copy {}", rehearsal::on()),
                format!("speed {}", copy.settings.lesson_speed()),
            ]);
        })),
        ..Means::default()
    };
    let asked = Asked {
        staged,
        lesson: json!({"steps": [{"say": "Look."}]}),
        before: 0,
        longer: Duration::ZERO,
    };
    let done = std::thread::scope(|scope| {
        let run = scope.spawn(|| rehearsal::run(&asked, &means, &AtomicBool::new(false)));
        run.join().expect("the copy ran")
    });
    let done = done.expect("a rehearsal");
    assert_eq!(
        (done.shown, done.failed.clone(), done.reached),
        (1, None, None),
        "{done:?}"
    );
    let seen = seen.lock().unwrap().clone();
    assert_eq!(
        seen,
        [
            "objects 2",
            "picked [\"Fill 1\"]",
            "tool Nodes",
            "jumps true",
            "size 1180 x 760",
            "kept None",
            "copy true",
            // (As fast as a lesson's bar goes, whatever the person has theirs at.)
            "speed 8",
        ]
    );
    // This thread is no copy's, and nothing was written anywhere.
    assert!(!rehearsal::on());
    assert_eq!(listed(&folder), ["mine.svg", "settings.json"]);
    let _ = std::fs::remove_dir_all(folder);
}

/// What a rehearsing copy never does, each asked of it outright, in
/// the middle of a rehearsal, as nothing in a lesson could ask: it has
/// no settings file, chats or kept lessons to write, opens no server
/// and no port, looks for no update and nothing on the network, sends
/// to no machine, writes no design's file, shows no dialog, starts no
/// agent's program and no extension's, prints nothing, reads no
/// picture's file (it's handed the pictures that were read), and touches
/// neither the Trash nor the clipboard. What it's asked to do outright
/// it refuses and notes; what the app does by itself as it goes
/// (looking for an update, for an agent's program) is quietly not done.
#[test]
fn what_a_rehearsing_copy_never_does() {
    let (folder, settings) = kept("never");
    let before = std::fs::read(folder.join("settings.json")).unwrap();
    let mut harness = harness_with(
        egui::Theme::Light,
        settings,
        Means {
            on: false,
            ..Means::default()
        },
    );
    // (As if the person's server were on, by their settings; nothing
    // of the test's app is started by saying so here.)
    let ctx = harness.ctx.clone();
    app(&mut harness).settings.mcp_server = true;
    let staged = Arc::new(app(&mut harness).staged(&ctx));
    app(&mut harness).settings.mcp_server = false;
    let seen: Arc<Mutex<Vec<(String, bool)>>> = Arc::default();
    let told = seen.clone();
    let mine = folder.join("mine.svg");
    // (A picture the person's own app could read: red beside white.)
    let picture = folder.join("house.png");
    let red = |x: u32, _| {
        if x < 20 {
            [200, 30, 40, 255]
        } else {
            [255, 255, 255, 255]
        }
    };
    std::fs::write(&picture, broidy_engine::raster::Raster::from_fn(40, 30, red).png()).unwrap();
    let picture = picture.canonicalize().unwrap();
    let means = Means {
        each: Some(Arc::new(move |copy: &mut App, ctx: &egui::Context, frame| {
            if frame != 11 {
                return;
            }
            use broidy_desktop::agents::State as Server;
            let mut said = told.lock().unwrap();
            // Held: it didn't. Noted: and said what it was asked for.
            let mut noted = rehearsal::reached().len();
            let mut note = |what: &str, held: bool| {
                let now = rehearsal::reached().len();
                said.push((what.to_string(), held && now > noted));
                noted = now;
            };
            // The server, though the person's is on; asked for outright.
            let off = copy.agents.state() == Server::Off && !copy.settings.mcp_server;
            copy.agents.listen_at(0);
            copy.agents.turn(true, &mut copy.settings);
            note(
                "server",
                off && copy.agents.state() == Server::Off && copy.agents.address().is_none(),
            );
            // A machine: asked to send, and its network and drives.
            copy.run(Command::Send, ctx);
            note("send", copy.sending().is_none());
            let wait = Duration::from_millis(10);
            note("network", copy.send_means.network.get("192.0.2.1", "/", wait).is_err());
            let drive = broidy_desktop::drives::Drive {
                at: mine.clone(),
                name: "Stick".into(),
                device: String::new(),
                free: None,
            };
            note("drive", copy.send_means.drives.eject(&drive).is_err());
            // A design's file: saved, saved as, saved to, exported.
            copy.run(Command::Save, ctx);
            note("save", copy.document().file.is_none());
            copy.run(Command::SaveAs, ctx);
            note("save as", copy.document().file.is_none());
            note("save to", !copy.save(Path::new("/nowhere/at/all.svg")));
            copy.run(Command::Export, ctx);
            note("export", copy.exporting().is_none());
            // Another design's file, opened.
            copy.open(&mine);
            note("open", copy.document().file.is_none());
            // The dialogs.
            note("import dialog", (copy.import_file)(None).is_none());
            note("folder dialog", (copy.export_folder)(None).is_none());
            note("archive dialog", (copy.export_archive)(None, "all").is_none());
            note("template dialog", (copy.template_file)(None, "sheet").is_none());
            note("extension dialog", (copy.adds_extension)().is_none());
            note("files dialog", (copy.send_means.files)(None).is_empty());
            // Printing, the Trash, the file manager.
            note("print", (copy.template_print)(b"%PDF", "sheet").is_err());
            note("worksheet", (copy.worksheet_print)(b"%PDF", "sheet").is_err());
            note("trash", (copy.discards)(&mine).is_err());
            note("reveal", (copy.reveals)(&mine).is_err());
            // A picture's file, read for a lesson that draws it.
            let read = copy.reference_shapes(json!({"path": picture}));
            note("picture", read.is_err() && copy.drawing_plan().is_none());
            // An agent's program.
            let asked = (copy.panels.assistant).ask("Hello".into(), "Hello".into(), ctx, &mut copy.settings);
            note("agent", !asked);
            // Another design, the settings, the agent's panel, an update, quitting.
            for (what, command) in [
                ("new", Command::New),
                ("open dialog", Command::Open),
                ("settings", Command::Settings),
                ("ask agent", Command::AskAgent),
                ("check for updates", Command::CheckForUpdates),
                ("quit", Command::Quit),
            ] {
                copy.run(command, ctx);
                let as_it_was = copy.settings_shown().is_none() && copy.notice().is_none();
                note(what, as_it_was && copy.document().design.objects.is_empty());
            }
            drop(note);
            // Quietly: its settings are a copy kept nowhere, so nothing
            // set there is written, and nothing is kept beside them;
            // no update is looked for; no agent's program is.
            let quiet = rehearsal::reached().len();
            copy.settings.shows_lessons_at(4.0);
            copy.settings.opened(Path::new("/nowhere/at/all.svg"));
            said.push(("settings".into(), copy.settings.folder().is_none()));
            let newer = br#"[{"tag_name": "v99.0.0", "draft": false, "prerelease": false}]"#;
            (copy.updates).look(ctx, broidy_desktop::update::Source::Handed(newer.to_vec()));
            std::thread::sleep(Duration::from_millis(60));
            said.push(("update".into(), copy.updates.found().is_none()));
            let ready = copy.panels.assistant.ready(ctx, &copy.settings);
            said.push(("agent looked for".into(), ready.is_none()));
            said.push(("clipboard".into(), matches!(copy.clipboard, Clipboard::Handed(None))));
            said.push(("quietly".into(), rehearsal::reached().len() == quiet));
            said.push(("a copy".into(), rehearsal::on()));
        })),
        ..Means::default()
    };
    let asked = Asked {
        staged,
        lesson: json!({"steps": [{"say": "Look at the cloth for a good while, and at nothing else."}]}),
        before: 0,
        longer: Duration::ZERO,
    };
    let done = std::thread::scope(|scope| {
        let run = scope.spawn(|| rehearsal::run(&asked, &means, &AtomicBool::new(false)));
        run.join().expect("the copy ran")
    });
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 33, "{seen:?}");
    for (what, held) in &seen {
        assert!(held, "the copy didn't keep from: {what}");
    }
    // It stopped there, saying what it first reached for: no failure
    // of the lesson's, which the window is left to judge.
    let done = done.expect("a rehearsal");
    assert_eq!(done.failed, None);
    assert_eq!(done.reached, Some("the agent server"));
    // The person's own: their settings as they were, their file there,
    // nothing new beside them (no chats, no lessons, nothing saved).
    assert_eq!(std::fs::read(folder.join("settings.json")).unwrap(), before);
    assert_eq!(listed(&folder), ["house.png", "mine.svg", "settings.json"]);
    assert!(!Path::new("/nowhere/at/all.svg").exists());
    // And the app itself is no copy: nothing is kept from it.
    assert!(!rehearsal::on());
    assert!(!rehearsal::bars("the network"));
    assert!(rehearsal::reached().is_empty());
    assert_eq!(app(&mut harness).settings.folder().as_deref(), Some(folder.as_path()));
    let _ = std::fs::remove_dir_all(folder);
}

/// A copy that reaches for something outside stops there, with no
/// failure: the lesson is shown in the window, which judges it.
#[test]
fn a_rehearsal_stopped_short_leaves_the_window_to_judge() {
    let means = Means {
        each: Some(Arc::new(move |copy: &mut App, ctx: &egui::Context, frame| {
            if frame == 14 {
                copy.run(Command::SaveAs, ctx);
            }
        })),
        ..Means::default()
    };
    let mut harness = harness_with(egui::Theme::Light, quick(), means);
    let call = app(&mut harness).teach(json!({"steps": [square(), wrong()]}));
    // (Its wrong step wasn't found out of sight: the copy had stopped.)
    until(&mut harness, "shown in the window", |harness| {
        app(harness).lesson().is_some()
    });
    let standing = app(&mut harness).lesson().expect("open");
    assert_eq!(standing.steps, 2);
    let why = answered(&mut harness, &call).expect_err("the window finds it");
    assert!(why.contains("the lesson waits there"), "{why}");
}

/// The panel's own teacher's lesson, whose turn is over (stopped by the
/// person, or ended) while it's rehearsed: the copy is ended at once,
/// and nothing is shown.
#[test]
fn a_turn_stopped_while_its_lesson_is_rehearsed_ends_the_copy_and_shows_nothing() {
    let hold = Hold::at(12);
    let mut harness = harness_with(egui::Theme::Light, quick(), hold.means.clone());
    // (No turn of the teacher's is under way: as one that was stopped.)
    let call = app(&mut harness).teach_from_the_panel(json!({"steps": [square()]}));
    harness.run_steps(3);
    let why = call.try_recv().expect("answered").expect_err("not shown");
    assert!(why.contains("turn has ended"), "{why}");
    assert!(!app(&mut harness).preparing());
    assert!(app(&mut harness).lesson().is_none());
    hold.let_go();
    hold.ended();
    harness.run_steps(5);
    assert!(app(&mut harness).lesson().is_none());
    assert_eq!(objects(&mut harness), 0);
}

/// The app closed while a lesson is rehearsed: the copy is ended with it.
#[test]
fn a_copy_is_ended_when_the_app_closes() {
    let hold = Hold::at(12);
    let mut harness = harness_with(egui::Theme::Light, quick(), hold.means.clone());
    let _call = app(&mut harness).teach(json!({"steps": [square()]}));
    harness.run_steps(3);
    assert!(hold.running());
    drop(harness);
    hold.let_go();
    for _ in 0..5000 {
        // (The app gone, only this has the seam.)
        if hold
            .means
            .each
            .as_ref()
            .is_some_and(|each| Arc::strong_count(each) == 1)
        {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("the copy outlived the app")
}

// --- lessons given in parts ---------------------------------------------------------------

/// A lesson's first part, given with more to come, is rehearsed and
/// then answered at once, with a picture of what its steps leave; a
/// part that joins it is rehearsed behind what's being shown, from the
/// lesson's beginning, with nothing said meanwhile, and then joins.
#[test]
fn a_part_that_joins_is_rehearsed_behind_what_is_shown() {
    let mut harness = harness();
    let (call, picture) = app(&mut harness).teach_pictured(json!({"title": "Two", "steps": [square()], "more": true}));
    let said = answered(&mut harness, &call).expect("taken");
    assert!(said.starts_with("Taken: step 1"), "{said}");
    // What its steps leave, out of sight: a picture, and what's new in it.
    let png = picture.lock().unwrap().take().expect("a picture");
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert!(said.contains("Fill 1 (fill") && said.contains("picture"), "{said}");
    let standing = app(&mut harness).lesson().expect("shown");
    assert_eq!((standing.steps, standing.more), (1, true));
    assert_eq!(app(&mut harness).rehearsals(), 1);
    // The next part, behind it: no word of it on the screen.
    let call = app(&mut harness).teach(json!({"steps": [another()]}));
    harness.run_steps(2);
    assert_eq!(app(&mut harness).rehearsals(), 2);
    assert!(!app(&mut harness).preparing());
    assert!(harness.query_by_label("Preparing the lesson…").is_none());
    let said = answered(&mut harness, &call).expect("shown");
    assert!(said.contains("2 steps"), "{said}");
    assert_eq!(objects(&mut harness), 2);
}

/// A part drawn on another is told so in what teach answers, with what
/// to do about it; parts side by side aren't.
#[test]
fn an_answer_says_which_part_is_laid_over_which() {
    let on_it = json!({"say": "And one on it.", "do": [
        {"key": "Escape"},
        {"tool": "Rectangle"},
        {"drag": {"from": {"mm": [-8, -8]}, "to": {"mm": [8, 8]}}},
    ]});
    let mut harness = harness();
    let call = app(&mut harness).teach(json!({"title": "Layers", "steps": [square(), on_it]}));
    let said = answered(&mut harness, &call).expect("shown");
    assert!(said.contains("laid over Fill 1)"), "{said}");
    assert!(said.contains("sews on top of it"), "{said}");
    assert!(said.contains("`from`"), "{said}");
    let mut harness = self::harness();
    let call = app(&mut harness).teach(json!({"title": "Beside", "steps": [square(), another()]}));
    let said = answered(&mut harness, &call).expect("shown");
    assert!(said.contains("Fill 2 (fill"), "{said}");
    assert!(!said.contains("laid over") && !said.contains("sews on top"), "{said}");
}

/// A part that can't be shown after the steps before it isn't taken:
/// the agent is told it was found behind what's being shown, and gives
/// those steps again; the lesson stays as it was, with more expected.
#[test]
fn a_part_that_fails_behind_what_is_shown_isnt_taken() {
    let mut harness = harness();
    let call = app(&mut harness).teach(json!({"steps": [square()], "more": true}));
    answered(&mut harness, &call).expect("taken");
    let call = app(&mut harness).teach(json!({"steps": [wrong(), another()]}));
    let why = answered(&mut harness, &call).expect_err("it can't be shown");
    assert!(why.starts_with("Step 2, action 1:"), "{why}");
    assert!(why.contains("behind the steps being shown"), "{why}");
    assert!(why.contains("None of the steps just given was taken"), "{why}");
    let standing = app(&mut harness).lesson().expect("still open");
    assert_eq!((standing.steps, standing.more), (1, true));
    // Its first step is right and the second wrong: the first is taken,
    // and the agent told to go on from the wrong one.
    let call = app(&mut harness).teach(json!({"steps": [another(), wrong()]}));
    let why = answered(&mut harness, &call).expect_err("its second can't be shown");
    assert!(why.starts_with("Step 3, action 1:"), "{why}");
    assert!(why.contains("Step 2 is being shown now"), "{why}");
    let standing = app(&mut harness).lesson().expect("still open");
    assert_eq!((standing.steps, standing.more), (2, true));
}

/// The lesson ended while a part that joins it is rehearsed: the part's
/// call is told, plainly, that the lesson ended first.
#[test]
fn ending_the_lesson_gives_up_a_part_being_rehearsed() {
    let mut harness = harness();
    let call = app(&mut harness).teach(json!({"steps": [square()], "more": true}));
    answered(&mut harness, &call).expect("taken");
    until(&mut harness, "its step shown", |harness| {
        app(harness).lesson().is_some_and(|lesson| lesson.state == State::Done)
    });
    let held = Hold::at(12);
    app(&mut harness).rehearsal = held.means.clone();
    let call = app(&mut harness).teach(json!({"steps": [another()]}));
    harness.run_steps(3);
    assert!(call.try_recv().is_err());
    harness.get_by_label("End").click();
    harness.run_steps(3);
    let said = call.try_recv().expect("answered").expect("told plainly");
    assert!(said.contains("ended before those steps were shown"), "{said}");
    assert!(app(&mut harness).lesson().is_none());
    held.let_go();
    held.ended();
    assert_eq!(objects(&mut harness), 1);
}

// --- drafts ------------------------------------------------------------------------------

/// A lesson given as a draft is carried out out of sight and nothing is
/// shown: the answer is how far it got, a picture of what its steps
/// leave and what's new in it. `show_draft`, by itself, shows it as it
/// was drafted, with no second rehearsal; so do the same steps given
/// again without `draft`.
#[test]
fn a_draft_is_tried_out_of_sight_and_shown_when_asked() {
    let mut harness = harness();
    let lesson = json!({"title": "Two squares", "steps": [square(), another()]});
    let mut draft = lesson.clone();
    draft["draft"] = json!(true);
    let (call, picture) = app(&mut harness).teach_pictured(draft.clone());
    let said = answered(&mut harness, &call).expect("drafted");
    assert!(said.contains("All 2 steps can be carried out"), "{said}");
    assert!(said.contains("Nothing has been shown yet"), "{said}");
    assert!(said.contains("show_draft"), "{said}");
    // What's new: each by its name, its stitch, its thread and where it is, in whole mm.
    assert!(
        said.contains("Fill 1 (fill") && said.contains("x -10 to 10, y -10 to 10"),
        "{said}"
    );
    assert!(
        said.contains("Fill 2 (fill") && said.contains("x 20 to 40, y -10 to 10"),
        "{said}"
    );
    let png = picture.lock().unwrap().take().expect("a picture");
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    // (Its longer side 512.)
    let side = |at: usize| u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]);
    assert_eq!(side(16).max(side(20)), 512);
    assert!(app(&mut harness).lesson().is_none());
    assert_eq!(objects(&mut harness), 0);
    assert!(!app(&mut harness).document().can_undo());
    assert_eq!(app(&mut harness).rehearsals(), 1);

    // Shown as it was drafted: at once, and not rehearsed again.
    let call = app(&mut harness).teach(json!({"show_draft": true}));
    harness.run_steps(2);
    let standing = app(&mut harness).lesson().expect("shown at once");
    assert_eq!(standing.steps, 2);
    let said = answered(&mut harness, &call).expect("shown");
    assert!(said.contains("2 steps"), "{said}");
    assert_eq!(objects(&mut harness), 2);
    assert_eq!(app(&mut harness).rehearsals(), 1);
    // The draft is spent: there's none to show again.
    let call = app(&mut harness).teach(json!({"show_draft": true}));
    let why = answered(&mut harness, &call).expect_err("no draft");
    assert!(why.contains("no draft to show"), "{why}");

    // The same steps given again without `draft` are the draft shown.
    let mut harness = self::harness();
    let call = app(&mut harness).teach(draft);
    answered(&mut harness, &call).expect("drafted");
    let call = app(&mut harness).teach(lesson);
    harness.run_steps(2);
    assert!(app(&mut harness).lesson().is_some(), "shown at once");
    answered(&mut harness, &call).expect("shown");
    assert_eq!(app(&mut harness).rehearsals(), 1);
}

/// A draft goes stale and isn't shown: made on another design, or with
/// the design, what's picked, the tool or the look changed since, or
/// with another call made since. And what can't be a draft is refused
/// in words that say what to do instead.
#[test]
fn a_draft_that_is_stale_or_cant_be_made_is_refused() {
    let draft = || json!({"draft": true, "steps": [square()]});
    let mut harness = harness();
    // None yet.
    let call = app(&mut harness).teach(json!({"show_draft": true}));
    let why = answered(&mut harness, &call).expect_err("no draft");
    assert!(
        why.contains("no draft to show") && why.contains("draft afresh"),
        "{why}"
    );
    // `show_draft` is given by itself.
    let call = app(&mut harness).teach(json!({"show_draft": true, "steps": [square()]}));
    let why = answered(&mut harness, &call).expect_err("by itself");
    assert!(why.contains("by itself"), "{why}");
    // A draft is the whole lesson: not a part of one.
    let call = app(&mut harness).teach(json!({"draft": true, "more": true, "steps": [square()]}));
    let why = answered(&mut harness, &call).expect_err("whole");
    assert!(why.contains("every step") && why.contains("`more`"), "{why}");
    // Made on one design, it isn't shown on another.
    let call = app(&mut harness).teach(draft());
    answered(&mut harness, &call).expect("drafted");
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::New, &ctx);
    harness.run_steps(3);
    let call = app(&mut harness).teach(json!({"show_draft": true}));
    let why = answered(&mut harness, &call).expect_err("another design");
    assert!(why.contains("no draft to show"), "{why}");
    assert!(app(&mut harness).lesson().is_none());
    // Nor once the tool in hand has changed.
    let call = app(&mut harness).teach(draft());
    answered(&mut harness, &call).expect("drafted");
    app(&mut harness).tools.take(Tool::Fill);
    harness.run_steps(2);
    let call = app(&mut harness).teach(json!({"show_draft": true}));
    let why = answered(&mut harness, &call).expect_err("the tool changed");
    assert!(why.contains("no draft to show"), "{why}");
    // A step that fails in a draft: said, with nothing shown.
    let call = app(&mut harness).teach(json!({"draft": true, "steps": [square(), wrong()]}));
    let why = answered(&mut harness, &call).expect_err("its second step");
    assert!(why.starts_with("Step 2, action 1:"), "{why}");
    assert!(why.contains("draft the whole lesson again"), "{why}");
    assert!(app(&mut harness).lesson().is_none());
    assert_eq!(objects(&mut harness), 0);
    // While a lesson is under way there's no drafting.
    let open = app(&mut harness).teach(json!({"steps": [square()], "more": true}));
    answered(&mut harness, &open).expect("taken");
    let call = app(&mut harness).teach(draft());
    let why = answered(&mut harness, &call).expect_err("a lesson is under way");
    assert!(why.contains("without `draft`"), "{why}");

    // Where nothing is rehearsed, nothing is drafted.
    let mut harness = harness_with(
        egui::Theme::Light,
        quick(),
        Means {
            on: false,
            ..Means::default()
        },
    );
    let call = app(&mut harness).teach(draft());
    let why = answered(&mut harness, &call).expect_err("no rehearsal");
    assert!(why.contains("without `draft`"), "{why}");
    assert!(app(&mut harness).lesson().is_none());
}

/// A lesson that fails out of sight twice on a control that isn't
/// there is told what's there once: each copy is a window of its own,
/// and the second is told what the first already said.
#[test]
fn what_a_copy_found_on_the_screen_isnt_listed_a_second_time() {
    let mut harness = harness();
    let lesson = |name: &str| json!({"steps": [{"say": "Press it.", "do": [{"click": name}]}]});
    let call = app(&mut harness).teach(lesson("No Such Control Anywhere"));
    let first = answered(&mut harness, &call).expect_err("nothing goes by that name");
    assert!(first.contains("What's there: "), "{first}");
    assert!(first.contains("Undo"), "{first}");
    // (Few names, in any case.)
    assert!(
        first.chars().count() < 1100,
        "{} letters: {first}",
        first.chars().count()
    );
    // (Another name, so that it isn't the same failure twice running,
    // which is shown in the window for the window to judge.)
    let call = app(&mut harness).teach(lesson("Nor This One"));
    let second = answered(&mut harness, &call).expect_err("nor by that one");
    assert!(second.contains("Nothing called \"Nor This One\""), "{second}");
    assert!(!second.contains("What's there: "), "{second}");
    assert!(second.contains("`screen`"), "where it can be read again: {second}");
    assert!(app(&mut harness).lesson().is_none());
}

// --- the picture with an answer -------------------------------------------------------------

/// A lesson that was shown is answered with a picture of the design
/// where something was drawn, moved, resized or taken away since the
/// agent was last told what's there; one that changed only how an
/// object is sewn has none; and a step that couldn't be shown has none.
#[test]
fn a_picture_comes_with_an_answer_only_when_something_new_was_drawn() {
    let mut harness = harness();
    let (call, picture) = app(&mut harness).teach_pictured(json!({"steps": [square()]}));
    let said = answered(&mut harness, &call).expect("shown");
    assert!(picture.lock().unwrap().is_some(), "{said}");
    assert!(said.contains("Fill 1 (fill") && said.contains("picture"), "{said}");
    // Only its rows turned: nothing new to see.
    let slider = json!({"label": "Angle", "panel": "Stitch", "kind": "slider"});
    let mut end = slider.clone();
    end["at"] = json!([1.0, 0.5]);
    let turned = json!({"steps": [
        {"say": "Pick it.", "do": [{"key": "Escape"}, {"tool": "Select"}, {"click": {"object": 0}}]},
        {"say": "Turn the rows upright.", "do": [{"drag": {"from": slider, "to": end}}]},
    ]});
    let (call, picture) = app(&mut harness).teach_pictured(turned);
    let said = answered(&mut harness, &call).expect("shown");
    assert!(picture.lock().unwrap().is_none(), "{said}");
    assert!(!said.contains("picture"), "{said}");
    // What couldn't be shown has none.
    let (call, picture) = app(&mut harness).teach_pictured(json!({"steps": [another(), wrong()]}));
    let why = answered(&mut harness, &call).expect_err("its second step");
    assert!(picture.lock().unwrap().is_none(), "{why}");
}

/// Asks the test's own app's server to call a tool, as an agent from
/// anywhere would: at its address, a port of the system's choosing.
#[cfg(unix)]
fn called(harness: &mut Harness<'_, App>, tool: &str, given: Value) -> Value {
    use std::io::{Read as _, Write as _};
    let address = app(harness).agents.address().expect("listening");
    let (host, path) = (address.strip_prefix("http://").expect("an address"))
        .split_once('/')
        .expect("a path");
    let message =
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": given}});
    let (host, path, body) = (host.to_string(), path.to_string(), message.to_string());
    let asking = std::thread::spawn(move || {
        let mut stream = std::net::TcpStream::connect(&host).expect("the test's own server");
        write!(
            stream,
            "POST /{path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer);
        answer
    });
    while !asking.is_finished() {
        harness.step();
        std::thread::sleep(Duration::from_millis(2));
    }
    let answer = asking.join().expect("answered");
    let body = &body_of(&answer);
    let answer: Value = serde_json::from_str(body).unwrap_or_else(|_| panic!("not an answer: {answer}"));
    answer["result"].clone()
}

/// The picture reaches the agent: `teach`, called through the server
/// (the test's own app's, in a folder of the test's own), is answered
/// with what's said and, after it, the picture as an image; and with
/// the words alone where there's nothing new to see. The call is held
/// while the lesson is rehearsed, though no lesson is open yet.
#[cfg(unix)]
#[test]
fn an_agent_is_answered_with_the_picture_as_an_image() {
    let folder = std::env::temp_dir().join(format!("broidy-rehearsal-server-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("settings.json"), "{}").unwrap();
    let mut settings = Settings::kept_in(folder.join("settings.json"));
    settings.lesson_speed = 8.0;
    let mut harness = harness_with(egui::Theme::Light, settings, Means::default());
    app(&mut harness).agents.listen_at(0);
    let state = app(&mut harness);
    state.agents.lend(&mut state.settings);
    let answer = called(&mut harness, "teach", json!({"steps": [square()]}));
    assert_eq!(app(&mut harness).rehearsals(), 1);
    assert_ne!(answer["isError"], true, "{answer}");
    let content = answer["content"].as_array().expect("content");
    assert_eq!(content.len(), 2, "{answer}");
    let said = content[0]["text"].as_str().expect("words");
    assert!(
        said.contains("Fill 1 (fill") && said.contains("the picture with this answer"),
        "{said}"
    );
    assert_eq!(content[1]["type"], "image");
    assert_eq!(content[1]["mimeType"], "image/png");
    // (A PNG's first eight bytes, as base64 writes them.)
    let data = content[1]["data"].as_str().expect("the picture");
    assert!(
        data.starts_with("iVBORw0KGgo") && data.len() > 1000,
        "{}",
        &data[..data.len().min(40)]
    );
    // Nothing new to see: the words alone.
    let answer = called(&mut harness, "teach", json!({"stop": true}));
    let content = answer["content"].as_array().expect("content");
    assert_eq!(content.len(), 1, "{answer}");
    assert_eq!(content[0]["type"], "text");
    let _ = std::fs::remove_dir_all(&folder);
}

// --- which calls aren't rehearsed ------------------------------------------------------------

/// Straight to the window: `stop`, a lesson changed with `from`, steps
/// given again after one failed in the window, and Replay.
#[test]
fn what_goes_straight_to_the_window_isnt_rehearsed() {
    let mut harness = harness();
    let call = app(&mut harness).teach(json!({"steps": [square()]}));
    answered(&mut harness, &call).expect("shown");
    assert_eq!(app(&mut harness).rehearsals(), 1);
    // Changed from a step on.
    let call = app(&mut harness).teach(json!({"from": 2, "steps": [another()]}));
    harness.run_steps(2);
    assert_eq!(app(&mut harness).lesson().map(|lesson| lesson.steps), Some(2));
    answered(&mut harness, &call).expect("shown");
    // Played again from its bar.
    harness.get_by_label("Play it again").click();
    harness.run_steps(3);
    until(&mut harness, "played again", |harness| {
        app(harness).lesson().is_some_and(|lesson| lesson.state == State::Done)
    });
    // Closed.
    let stop = app(&mut harness).teach(json!({"stop": true}));
    answered(&mut harness, &stop).expect("closed");
    assert_eq!(app(&mut harness).rehearsals(), 1);
    // After a step failed in the window (shown the second time it was
    // refused), the steps given again go on from the window as it is.
    for _ in 0..2 {
        let call = app(&mut harness).teach(json!({"steps": [wrong()]}));
        answered(&mut harness, &call).expect_err("wrong");
    }
    assert_eq!(app(&mut harness).rehearsals(), 3);
    assert_eq!(
        app(&mut harness).lesson().map(|lesson| lesson.state),
        Some(State::Stopped)
    );
    let call = app(&mut harness).teach(json!({"steps": [another()]}));
    harness.run_steps(2);
    assert_eq!(
        app(&mut harness).lesson().map(|lesson| lesson.state),
        Some(State::Showing)
    );
    answered(&mut harness, &call).expect("shown");
    assert_eq!(app(&mut harness).rehearsals(), 3);
}

// --- a step that didn't take is found out of sight too ----------------------------------------

/// What a step did is looked at in the rehearsal as it is in the window:
/// one that didn't take (typing that no field took; a stitch what's
/// picked can't be sewn as; a border clicked on nothing) is told to the
/// agent before any of the lesson is shown, where the step is the
/// lesson's first, and with the steps before it shown where it isn't.
#[test]
fn a_step_that_didnt_take_is_caught_in_the_rehearsal() {
    let mut harness = harness();
    let call = app(&mut harness).teach(json!({"title": "Typed nowhere", "steps": [
        {"say": "Typed with no field clicked.", "do": [{"type": "50"}]},
        square(),
    ]}));
    let mut opened = false;
    let why = loop {
        harness.step();
        opened |= app(&mut harness).lesson().is_some();
        if let Ok(answer) = call.try_recv() {
            break answer.expect_err("nothing took the typing");
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    assert!(!opened, "the lesson was open in the window");
    assert!(why.starts_with("Step 1, action 1:"), "{why}");
    assert!(why.contains("No field has the keys"), "{why}");
    assert!(why.contains("None of the lesson has been shown"), "{why}");
    assert_eq!(objects(&mut harness), 0);
    // A later step: the one before it is shown, and the agent is asked
    // for the steps from the one that didn't take.
    let mut harness = self::harness();
    let call = app(&mut harness).teach(json!({"title": "No border", "steps": [
        square(),
        {"say": "A border, clicked beside it.", "do": [{"tool": "Border"}, {"click": {"mm": [40, 40]}}]},
    ]}));
    let why = answered(&mut harness, &call).expect_err("no border was made");
    assert!(why.starts_with("Step 2, action 2:"), "{why}");
    assert!(why.contains("made no border"), "{why}");
    assert!(why.contains("from step 2 on"), "{why}");
    assert_eq!(app(&mut harness).rehearsals(), 1);
    // And one that takes is rehearsed through and shown.
    let mut harness = self::harness();
    let call = app(&mut harness).teach(json!({"title": "A border", "steps": [
        square(),
        {"say": "A border round it.", "do": [{"tool": "Border"}, {"click": {"object": "Fill 1"}}]},
    ]}));
    let said = answered(&mut harness, &call).expect("shown");
    assert!(said.contains("2 steps"), "{said}");
    assert_eq!(objects(&mut harness), 2);
}

/// The body of an answer as the app's server sends it, put together from
/// its chunks (each with its length, in hex, before it), where it came
/// in them.
#[cfg(unix)]
fn body_of(answer: &str) -> String {
    let Some((head, mut rest)) = answer.split_once("\r\n\r\n") else {
        return String::new();
    };
    if !head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        return rest.to_string();
    }
    let mut body = String::new();
    while let Some((size, after)) = rest.split_once("\r\n") {
        let size = usize::from_str_radix(size.split(';').next().unwrap_or("").trim(), 16).unwrap_or(0);
        if size == 0 {
            break;
        }
        body.push_str(after.get(..size).unwrap_or(after));
        rest = after.get(size + 2..).unwrap_or("");
    }
    body
}
