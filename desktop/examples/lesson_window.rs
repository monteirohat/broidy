//! A lesson played in a real window of the app, for whoever works on
//! Teaching Mode: the tests show a lesson in a harness that has no
//! window, and what a real window does differently (when it says what's
//! in it, whose its menus are) can only be seen in one.
//!
//! It's an example of the crate, built only when asked for and never
//! part of the app:
//!
//! ```text
//! cargo run -p broidy-desktop --example lesson_window -- script.json told.txt
//! ```
//!
//! The window is made as the app's own is (the Mac's menu bar the
//! system's), with settings kept nowhere: no settings file, chat, kept
//! lesson or design of anyone's is read or written, no agent server
//! listens, no update is looked for, and no agent's program is looked
//! for or started (the Agent panel, where the script opens it, is told
//! to look in an empty folder). It does what the script says, one thing
//! after another, writes down what came of each, and ends by itself;
//! and it ends after `seconds` whatever it's in the middle of.
//!
//! The script is a JSON object: `dark` (the dark look), `speed` (the
//! lesson's pace, 1 where not said), `seconds` (60 where not said),
//! `rehearse` (false: lessons aren't tried out of sight first), `chart`
//! (the thread chart in use, by its name: a maker's; the app's own
//! colors where not said) and `do`, a list of:
//!
//! - `{"screen": true}`: what `gui_guide`'s `screen` answers;
//! - `{"teach": {...}}`: a lesson as `teach` takes it, waited for until
//!   it's answered, with each step's outcome, how long it took to open
//!   and what the design has after it (each object's name, stitch,
//!   thread, box and outline);
//! - `{"reference_shapes": {...}}`: a picture read as `reference_shapes`
//!   reads one for an agent from outside (`path`, a picture's file where
//!   one may be read, or `reference`), with how long the reading held
//!   the window, its parts and its plan. A `teach` after it shows that
//!   plan where its `reference_drawing` has `"id": "$plan"`;
//! - `{"video": {"to": "/a/folder/lesson.mp4", "shape": "vertical"}}`:
//!   the open lesson saved as a video, as the bar's Video… does it
//!   (`shape`: `window` where not said, `square`, `portrait` or
//!   `vertical`; `quick` false: Quick Cuts off; `speed`: what the
//!   lesson's bar is set to from then on; `here` true: recorded in
//!   the window, the copy kept from making it), the file's place
//!   answered in place of the system's dialog, waited for until it's
//!   saved or not, with how long it took;
//! - `{"panel": "Agent"}`: a panel shown or put away, by its title;
//! - `{"wait": 1.5}`: seconds.

use broidy_desktop::app::{App, Command, MenuBar};
use broidy_desktop::clipboard::Clipboard;
use broidy_desktop::panels::Panel;
use broidy_desktop::settings::{Appearance, Settings};
use eframe::egui;
use serde_json::Value;
use std::collections::VecDeque;
use std::io::Write as _;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

type Answer = Receiver<Result<String, String>>;

/// What the window is in the middle of.
enum Doing {
    Nothing,
    Screen(Answer),
    /// A lesson given: when, whether it has opened, and how it stood
    /// when that was last written down.
    Lesson(Answer, Instant, bool, String),
    Wait(Instant, f64),
    /// A video being made: since when, and how far it was last said
    /// to have come, in tenths.
    Video(Instant, u32),
}

/// Where the next video goes: what the system's dialog would answer.
static VIDEO_TO: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

fn video_to(_: Option<&std::path::Path>, _: &str, _: bool) -> Option<std::path::PathBuf> {
    VIDEO_TO.lock().ok()?.take()
}

struct Window {
    app: App,
    #[cfg(target_os = "macos")]
    menu: Option<broidy_desktop::system_menu::SystemMenu>,
    script: VecDeque<Value>,
    doing: Doing,
    told: std::fs::File,
    began: Instant,
    frames: u64,
    /// The id of the plan the last picture read came with.
    plan: Option<String>,
}

impl Window {
    fn tell(&mut self, what: &str) {
        let at = self.began.elapsed().as_secs_f64();
        let _ = writeln!(self.told, "[{at:7.2} s, frame {}] {what}", self.frames);
        let _ = self.told.flush();
    }

    fn next(&mut self, ctx: &egui::Context) {
        let Some(thing) = self.script.pop_front() else {
            self.tell("done");
            std::process::exit(0);
        };
        if thing.get("screen").is_some() {
            self.tell("screen asked");
            self.doing = Doing::Screen(self.app.guide(Some("screen")));
        } else if let Some(asked) = thing.get("reference_shapes") {
            let since = Instant::now();
            let read = self.app.reference_shapes(asked.clone());
            let took = since.elapsed().as_secs_f64();
            match read.map(|read| serde_json::from_str::<Value>(&read).unwrap_or_default()) {
                Ok(read) => {
                    let plan = &read["reference_drawing"];
                    self.plan = plan["id"].as_str().map(str::to_string);
                    let parts: Vec<String> = (read["shapes"].as_array().into_iter().flatten())
                        .map(|part| {
                            format!(
                                "{} {} in {} ({}) at {}",
                                part["n"], part["draw"], part["thread"], part["thread_color"], part["box_mm"]
                            )
                        })
                        .collect();
                    self.tell(&format!(
                        "reference_shapes answered after {took:.3} s: {} parts [{}], where {}, {} captions needed, {} steps planned",
                        parts.len(),
                        parts.join("; "),
                        read["where"],
                        plan["captions_needed"],
                        plan["steps"]
                    ));
                }
                Err(why) => self.tell(&format!("reference_shapes refused after {took:.3} s: {why}")),
            }
        } else if let Some(lesson) = thing.get("teach") {
            // (The plan of the picture read last, where it's asked for.)
            let mut lesson = lesson.clone();
            if lesson["reference_drawing"]["id"] == "$plan" {
                lesson["reference_drawing"]["id"] = serde_json::json!(self.plan);
            }
            self.tell(&format!("teach called: {lesson}"));
            self.doing = Doing::Lesson(self.app.teach(lesson), Instant::now(), false, String::new());
        } else if let Some(video) = thing.get("video") {
            let shape = serde_json::from_value(video["shape"].clone()).unwrap_or_default();
            self.app.settings.cuts_quick(video["quick"] != false);
            if let Some(speed) = video["speed"].as_f64() {
                self.app.settings.lesson_speed = speed as f32;
            }
            if let Ok(mut to) = VIDEO_TO.lock() {
                *to = video["to"].as_str().map(std::path::PathBuf::from);
            }
            // (`here`: the copy is kept from making it, as a lesson
            // that reaches for what a copy never does would keep it.)
            self.app.film.each = (video["here"] == true).then(|| {
                let bars: broidy_desktop::rehearsal::Each = std::sync::Arc::new(|_, _, _| {
                    broidy_desktop::rehearsal::bars("a dialog");
                });
                bars
            });
            let making = self.app.video_of_lesson(ctx, shape);
            self.tell(&format!("video asked for ({shape:?}): being made {making}"));
            self.doing = Doing::Video(Instant::now(), 0);
        } else if let Some(title) = thing.get("panel").and_then(Value::as_str) {
            match Panel::ALL.iter().find(|panel| panel.title() == title) {
                Some(panel) => {
                    self.app.run(Command::Panel(*panel), ctx);
                    self.tell(&format!("panel {title}: shown {}", self.app.panel_shown(*panel)));
                }
                None => self.tell(&format!("no panel called {title}")),
            }
        } else if let Some(seconds) = thing.get("wait").and_then(Value::as_f64) {
            self.doing = Doing::Wait(Instant::now(), seconds);
        } else {
            self.tell(&format!("not understood: {thing}"));
        }
    }

    fn go_on(&mut self, ctx: &egui::Context) {
        match std::mem::replace(&mut self.doing, Doing::Nothing) {
            Doing::Nothing => {
                // (A few frames first, for the window to be laid out.)
                if self.frames > 10 {
                    self.next(ctx);
                }
            }
            Doing::Screen(answer) => match answer.try_recv() {
                Ok(said) => self.tell(&format!("screen: {said:?}")),
                Err(_) => self.doing = Doing::Screen(answer),
            },
            Doing::Lesson(answer, since, mut opened, mut stood) => {
                let standing = self.app.lesson();
                if !opened && standing.is_some() {
                    opened = true;
                    let took = since.elapsed().as_secs_f64();
                    self.tell(&format!("the lesson opened {took:.3} s after teach was called"));
                }
                let now = (standing.as_ref()).map_or(String::new(), |standing| {
                    format!(
                        "step {}/{} {:?}{}",
                        standing.step,
                        standing.steps,
                        standing.state,
                        (standing.stopped.as_ref()).map_or(String::new(), |why| format!(": {why}"))
                    )
                });
                if now != stood {
                    self.tell(&now);
                    stood = now;
                }
                match answer.try_recv() {
                    Ok(said) => {
                        let took = since.elapsed().as_secs_f64();
                        self.tell(&format!("teach answered after {took:.3} s: {said:?}"));
                        let design = self.app.persons_design();
                        let objects: Vec<String> = (design.objects.iter())
                            .map(|object| {
                                let b = object.path.tight_bounds();
                                // (Its outline too, as SVG path data in mm:
                                // how well it was drawn is measured from it.)
                                format!(
                                    "{} {} {} [{:.1}, {:.1}, {:.1}, {:.1}] d=\"{}\"",
                                    object.name,
                                    object.stitch.kind(),
                                    object.thread.to_hex(),
                                    b.min.x,
                                    b.min.y,
                                    b.max.x,
                                    b.max.y,
                                    object.path.to_svg(2)
                                )
                            })
                            .collect();
                        self.tell(&format!(
                            "the design has {} reference pictures and {} objects: {}",
                            design.references.len(),
                            objects.len(),
                            objects.join("; ")
                        ));
                    }
                    Err(_) => self.doing = Doing::Lesson(answer, since, opened, stood),
                }
            }
            Doing::Video(since, tenths) => match self.app.video() {
                broidy_desktop::app::Video::Making(share) => {
                    let now = (share * 10.0) as u32;
                    if now != tenths {
                        self.tell(&format!("the video has come to {:.0} %", share * 100.0));
                    }
                    self.doing = Doing::Video(since, now);
                }
                over => {
                    let took = since.elapsed().as_secs_f64();
                    let (stays, moves) = self.app.video_camera();
                    self.tell(&format!(
                        "the video is over after {took:.2} s: {over:?}; its camera came in for {stays} stays and set off {moves} times"
                    ));
                }
            },
            Doing::Wait(since, seconds) => {
                if since.elapsed().as_secs_f64() < seconds {
                    self.doing = Doing::Wait(since, seconds);
                }
            }
        }
        ctx.request_repaint();
    }
}

impl eframe::App for Window {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        eframe::App::logic(&mut self.app, ctx, frame);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.frames += 1;
        let ctx = ui.ctx().clone();
        // (The system's menus, as the app's own window has them.)
        #[cfg(target_os = "macos")]
        if let Some(menu) = &mut self.menu {
            for command in menu.commands(&[]) {
                self.app.run(command, &ctx);
            }
        }
        self.go_on(&ctx);
        eframe::App::ui(&mut self.app, ui, frame);
    }
}

fn main() -> eframe::Result {
    let mut args = std::env::args_os().skip(1);
    let (Some(script), Some(told)) = (args.next(), args.next()) else {
        eprintln!("lesson_window script.json told.txt");
        std::process::exit(2);
    };
    let script: Value = serde_json::from_str(&std::fs::read_to_string(script).expect("the script is read"))
        .expect("the script is JSON");
    let told = std::fs::File::create(told).expect("what's told is written");
    let seconds = script["seconds"].as_f64().unwrap_or(60.0);
    // (Whatever happens, it doesn't stay: not even where the window is
    // never drawn.)
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs_f64(seconds));
        std::process::exit(3);
    });
    // Settings kept nowhere, with no agent server and no update looked for.
    let mut settings = Settings::default().apart();
    settings.lesson_speed = script["speed"].as_f64().unwrap_or(1.0) as f32;
    if script["dark"] == true {
        settings.appearance = Appearance::Dark;
    }
    if let Some(chart) = script["chart"].as_str() {
        settings.browses(chart);
    }
    let rehearse = script["rehearse"] != false;
    let things: VecDeque<Value> = script["do"].as_array().cloned().unwrap_or_default().into();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Broidy (a lesson's trial)")
            .with_inner_size([1280.0, 820.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Broidy (a lesson's trial)",
        options,
        Box::new(move |created| {
            let ctx = &created.egui_ctx;
            #[cfg(target_os = "macos")]
            let menu = broidy_desktop::system_menu::SystemMenu::new(ctx);
            #[cfg(target_os = "macos")]
            let bar = if menu.is_some() {
                MenuBar::Systems
            } else {
                MenuBar::InWindow
            };
            #[cfg(not(target_os = "macos"))]
            let bar = MenuBar::InWindow;
            let mut app = App::new(ctx, settings, bar);
            // No agent's program is looked for, none found; no dialog
            // of the system's for a file; and never the clipboard.
            let nowhere = std::env::temp_dir().join(format!("broidy-lesson-window-{}", std::process::id()));
            app.panels.assistant.look_in(std::slice::from_ref(&nowhere));
            app.import_file = |_| None;
            app.video_file = video_to;
            app.clipboard = Clipboard::Handed(None);
            app.rehearsal.on = rehearse;
            app.run(Command::New, ctx);
            let mut window = Window {
                app,
                #[cfg(target_os = "macos")]
                menu,
                script: things,
                doing: Doing::Nothing,
                told,
                began: Instant::now(),
                frames: 0,
                plan: None,
            };
            window.tell(&format!("the menu bar is {bar:?}"));
            Ok(Box::new(window))
        }),
    )
}
