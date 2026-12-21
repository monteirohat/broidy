//! Teaching Mode in a window as a real one is: the app drawn frame by
//! frame into an `egui::Context` that says what's in it (the controls'
//! tree a lesson finds its controls in) only while it's asked to, as
//! eframe's does.
//!
//! The other tests of a lesson (teaching.rs, split.rs, rehearsal.rs)
//! show the app in egui_kittest's harness, which has the tree made at
//! every frame for its own use and won't draw a frame without it: there
//! a lesson finds its controls whatever the app does about the tree, so
//! what a real window does differently can't be seen. Here nothing
//! asks for the tree but the app itself.
//!
//! No window is opened, no agent runs, no server listens; the settings
//! are kept nowhere.

use broidy_desktop::app::{App, Command, MenuBar};
use broidy_desktop::clipboard::Clipboard;
use broidy_desktop::settings::Settings;
use eframe::egui;
use serde_json::{Value, json};
use std::sync::mpsc::Receiver;

/// A frame, seconds.
const FRAME: f64 = 0.05;

type Answer = Receiver<Result<String, String>>;

/// The app, and what it's drawn in.
struct Window {
    ctx: egui::Context,
    app: App,
    frame: u64,
    /// The last frame said what's in the window.
    said: bool,
}

impl Window {
    fn new(menu_bar: MenuBar) -> Window {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| {
            style.scroll_animation = egui::style::ScrollAnimation::none();
            style.animation_time = 0.0;
        });
        let mut settings = Settings::default();
        settings.lesson_speed = 8.0;
        let mut app = App::new(&ctx, settings, menu_bar);
        // (Never the clipboard of whoever runs the tests, never a
        // dialog of the system's, and no lesson rehearsed first.)
        app.clipboard = Clipboard::Handed(None);
        app.import_file = |_| None;
        app.rehearsal.on = false;
        app.run(Command::New, &ctx);
        let mut window = Window {
            ctx,
            app,
            frame: 0,
            said: false,
        };
        window.steps(3);
        window
    }

    fn step(&mut self) {
        let size = egui::vec2(1180.0, 760.0);
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            time: Some(self.frame as f64 * FRAME),
            predicted_dt: FRAME as f32,
            focused: true,
            system_theme: Some(egui::Theme::Light),
            ..egui::RawInput::default()
        };
        if let Some(viewport) = input.viewports.get_mut(&egui::ViewportId::ROOT) {
            viewport.native_pixels_per_point = Some(2.0);
            viewport.focused = Some(true);
        }
        let app = &mut self.app;
        let mut drawn = self.ctx.run_ui(input, |ui| app.draw(ui));
        self.said = drawn.platform_output.accesskit_update.is_some();
        drawn.textures_delta.clear();
        self.frame += 1;
    }

    fn steps(&mut self, frames: usize) {
        for _ in 0..frames {
            self.step();
        }
    }

    /// Draws frames until the call is answered.
    fn answered(&mut self, call: &Answer) -> Result<String, String> {
        for _ in 0..6000 {
            if let Ok(answer) = call.try_recv() {
                return answer;
            }
            self.step();
        }
        panic!("not answered: {:?}", self.app.lesson())
    }

    /// What `gui_guide`'s `screen` answers.
    fn screen(&mut self) -> String {
        let call = self.app.guide(Some("screen"));
        self.answered(&call).expect("the screen is read")
    }

    /// A lesson given and played to its end: what its agent is told.
    fn taught(&mut self, lesson: Value) -> Result<String, String> {
        let call = self.app.teach(lesson);
        self.answered(&call)
    }

    fn stop(&mut self) {
        self.taught(json!({"stop": true})).expect("closed");
        self.steps(3);
        assert!(self.app.lesson().is_none());
    }
}

/// A lesson that presses a control of the tools' bar: the thread's
/// button, which opens the threads, shut again with Escape.
fn threads() -> Value {
    json!({"title": "The threads", "steps": [
        {"say": "Open the threads.", "do": [{"click": "Thread color"}, {"key": "Escape"}]},
    ]})
}

/// As the user's two trials in the real window went (2026-12-21): the
/// teacher read `screen` first, and every step of the lesson after it
/// that named a control was told nothing by that name is on the
/// screen. The window stops saying what's in it once the reading is
/// answered; it says it again for the lesson.
#[test]
fn a_lesson_finds_its_controls_after_the_screen_was_read() {
    let mut window = Window::new(MenuBar::InWindow);
    assert!(!window.said, "nothing asks a window what's in it until the app does");
    let screen = window.screen();
    assert!(screen.contains("Thread color (button)"), "{screen}");
    // (Read, and no lesson open: it's no longer asked what's in it.)
    window.steps(3);
    assert!(!window.said);
    let told = window.taught(threads()).unwrap_or_else(|why| panic!("{why}"));
    assert!(told.starts_with("The lesson was shown: 1 step"), "{told}");
    // And the screen read again says the controls again.
    let screen = window.screen();
    assert!(screen.contains("Thread color (button)"), "{screen}");
}

/// A lesson after another: the first closed, the window stops saying
/// what's in it, and says it again for the second.
#[test]
fn a_second_lesson_finds_its_controls_as_the_first_did() {
    let mut window = Window::new(MenuBar::InWindow);
    window
        .taught(threads())
        .unwrap_or_else(|why| panic!("the first: {why}"));
    window.stop();
    window.steps(3);
    assert!(!window.said, "with no lesson open the window isn't asked what's in it");
    window
        .taught(threads())
        .unwrap_or_else(|why| panic!("the second: {why}"));
    window.stop();
    // And a third, with the screen read between them.
    window.screen();
    window.steps(3);
    window
        .taught(threads())
        .unwrap_or_else(|why| panic!("the third: {why}"));
}

/// On a Mac the menus are the system's, which a pointer in the window
/// can't reach: a lesson with a step that chooses from a menu has the
/// window's own menus drawn along its top for as long as it's open, and
/// its pointer opens them there. (The real window of the trials said
/// "Nothing called "View" is on the screen".)
#[test]
fn a_menus_command_is_chosen_where_the_menus_are_the_systems() {
    let mut window = Window::new(MenuBar::Systems);
    let zoom = |screen: &str| {
        let (_, rest) = screen.split_once("Zoom: ").expect("the zoom is said");
        rest.split_once('%').expect("as a percentage").0.to_string()
    };
    let fitted = zoom(&window.screen());
    window.steps(3);
    // (The view drawn in first, for Zoom to Fit to have something to do.)
    let close = window.taught(json!({"title": "Closer", "steps": [
        {"say": "Look closer.", "do": [{"zoom": {"mm": [0, 0], "across_mm": 10}}]},
    ]}));
    close.unwrap_or_else(|why| panic!("{why}"));
    assert_ne!(zoom(&window.screen()), fitted);
    let told = window.taught(json!({"title": "All of it", "steps": [
        {"say": "See all of it.", "do": [{"menu": "View › Zoom to Fit"}]},
    ]}));
    let told = told.unwrap_or_else(|why| panic!("{why}"));
    assert!(told.starts_with("The lesson was shown: 1 step"), "{told}");
    // The hoop is fitted to its room: which, with the window's own
    // menus over it while the lesson is open, is a little less than it
    // was.
    let with_menus: f32 = zoom(&window.screen()).parse().unwrap();
    let before: f32 = fitted.parse().unwrap();
    assert!(
        with_menus < before && with_menus > 0.9 * before,
        "{with_menus} of {before}"
    );
}

/// What else reads the window (a screen reader, through eframe) has it
/// say what's in it without the app's asking, and it goes on saying so
/// once a lesson has closed: the app turns off only what it turned on.
#[test]
fn a_window_that_is_read_by_something_else_goes_on_saying_whats_in_it() {
    let mut window = Window::new(MenuBar::InWindow);
    window.ctx.enable_accesskit();
    window.steps(3);
    assert!(window.said);
    window.taught(threads()).unwrap_or_else(|why| panic!("{why}"));
    window.stop();
    window.steps(3);
    assert!(window.said, "the app turned off what something else had turned on");
    window.screen();
    window.steps(3);
    assert!(window.said);
    window.taught(threads()).unwrap_or_else(|why| panic!("{why}"));
}

/// And where whatever read the window stops in the middle of a lesson
/// (eframe turns the tree off as a screen reader goes), the lesson asks
/// for it itself from then on.
#[test]
fn a_lesson_goes_on_finding_its_controls_once_nothing_else_reads_the_window() {
    let mut window = Window::new(MenuBar::InWindow);
    window.ctx.enable_accesskit();
    window.steps(3);
    let call = window.app.teach(json!({"title": "The threads, twice", "steps": [
        {"say": "Open the threads.", "do": [{"click": "Thread color"}, {"key": "Escape"}]},
        {"say": "And once more.", "do": [{"click": "Thread color"}, {"key": "Escape"}]},
    ]}));
    for _ in 0..2000 {
        window.step();
        if window.app.lesson().is_some_and(|lesson| lesson.step == 2) {
            break;
        }
    }
    assert!(window.app.lesson().is_some_and(|lesson| lesson.step == 2));
    window.ctx.disable_accesskit();
    let told = window.answered(&call).unwrap_or_else(|why| panic!("{why}"));
    assert!(told.starts_with("The lesson was shown: 2 steps"), "{told}");
    // Closed, nothing asks any more: the window says nothing.
    window.stop();
    window.steps(3);
    assert!(!window.said);
}
