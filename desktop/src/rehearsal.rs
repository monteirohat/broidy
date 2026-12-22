//! A lesson rehearsed out of sight, before the person is shown any of
//! it: played through by a copy of the app that has no window, on a
//! copy of the design, so that a step that can't be carried out is found
//! and told to the agent with nothing shown and nothing to take back.
//!
//! The copy is a second [`App`] in this same program, on a thread of
//! its own, with an `egui::Context` of its own that is never given to a
//! window: each frame it's drawn into nothing ([`run`]), the teacher
//! moving its pointer over controls laid out as the person's are, for
//! the window is given the person's size, panels and look. It was
//! chosen over a second program because it needs nothing started and
//! nothing written anywhere: what it works on is handed to it in memory
//! ([`Staged`]: the design, what's picked, the tool, how the cloth is
//! looked at, and the settings with where they're kept taken out), it
//! begins within a frame with the fonts and the shapes already read,
//! and there's no folder to take away after it. Its clock is its own:
//! the time each frame is given, a twentieth of a second however long
//! the frame took, with the lesson at the fastest pace its bar has and
//! nothing animated; so it runs as fast as the computer draws, and
//! what it does is the same whatever else the computer is at.
//!
//! What a copy never does is kept from it three ways. It's made with
//! nothing to reach with ([`App::rehearsing`]): settings kept nowhere
//! (so no chats and no lessons are, either), the agent server off,
//! every dialog, printer, drive and network a seam that refuses. Its thread is marked ([`on`]), and whatever in the app
//! opens a port, looks for an update, fetches, sends to a machine,
//! writes a file, asks with a dialog of the system's, starts a program,
//! or touches the Trash or the clipboard asks [`bars`] first, and
//! doesn't on a copy's thread. And no command but one a lesson may
//! choose is run there ([`App::run`]). A copy that reaches for any of
//! it stops there and says what for ([`Rehearsed::reached`]): that's no
//! failure of the lesson's, which the window is left to judge.
//!
//! A copy is told to stop by a flag it reads every frame, which is set
//! when what waits for it is dropped ([`Running`]): the rehearsal over
//! or given up, the turn stopped, the app closed. A thread can't be
//! ended from outside; a copy that doesn't come back to read its flag
//! is no longer waited for after [`PATIENCE`], and ends with the
//! program.

use crate::app::App;
use broidy_engine::model::Design;
use eframe::egui;
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long a copy has to play its lesson through, by the clock: one
/// that isn't through by then gives up, and there was no rehearsal.
pub const BUDGET: Duration = Duration::from_secs(20);

/// How long a copy is waited for, by the clock: one that hasn't
/// answered by then is given up.
pub const PATIENCE: Duration = Duration::from_secs(26);

/// The frames a copy draws before its lesson is handed to it: for its
/// window to be laid out, and to say what's in it.
const WARM: usize = 8;

/// How long each of a copy's frames is, by its own clock; and how fast
/// its lesson goes by it: as fast as a lesson's bar goes.
const FRAME: f64 = 0.05;
pub(crate) const PACE: f32 = 8.0;

/// How wide the picture of what a lesson leaves is, its longer side.
pub(crate) const PICTURE: u32 = 512;

/// How many objects are told one by one.
const TOLD: usize = 14;

thread_local! {
    /// This thread is a rehearsing copy's.
    static COPY: Cell<bool> = const { Cell::new(false) };
    /// What it has reached for that a copy never does.
    static REACHED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

/// Whether this thread is a rehearsing copy's.
pub fn on() -> bool {
    COPY.with(Cell::get)
}

/// Asked by whatever reaches outside the app, before it does: true on a
/// rehearsing copy's thread, where it isn't to, and what was reached
/// for is noted, for the copy to stop at.
pub fn bars(what: &'static str) -> bool {
    if !on() {
        return false;
    }
    REACHED.with(|reached| reached.borrow_mut().push(what));
    true
}

/// What this thread, a copy's, has reached for.
pub fn reached() -> Vec<&'static str> {
    REACHED.with(|reached| reached.borrow().clone())
}

/// Marks this thread a copy's, for as long as it's held.
pub(crate) struct Marked;

impl Marked {
    pub(crate) fn new() -> Marked {
        COPY.with(|copy| copy.set(true));
        REACHED.with(|reached| reached.borrow_mut().clear());
        Marked
    }
}

impl Drop for Marked {
    fn drop(&mut self) {
        COPY.with(|copy| copy.set(false));
        REACHED.with(|reached| reached.borrow_mut().clear());
    }
}

/// The clock a rehearsal's time limits are told by: how long since some
/// moment.
#[derive(Clone)]
pub struct Clock(Arc<dyn Fn() -> Duration + Send + Sync>);

impl Clock {
    pub fn of(read: impl Fn() -> Duration + Send + Sync + 'static) -> Clock {
        Clock(Arc::new(read))
    }

    pub fn now(&self) -> Duration {
        (self.0)()
    }
}

impl Default for Clock {
    /// The computer's own.
    fn default() -> Clock {
        let began = Instant::now();
        Clock::of(move || began.elapsed())
    }
}

/// What a copy is shown each frame of its own, once drawn: the copy,
/// what it's drawn in, and which frame that was, from 1.
pub type Each = Arc<dyn Fn(&mut App, &egui::Context, usize) + Send + Sync>;

/// How the app rehearses.
#[derive(Clone)]
pub struct Means {
    /// Lessons are rehearsed before they're shown.
    pub on: bool,
    pub clock: Clock,
    /// (For a test: to look into a copy, or to hold one where it is.)
    pub each: Option<Each>,
}

impl Default for Means {
    fn default() -> Means {
        Means {
            on: true,
            clock: Clock::default(),
            each: None,
        }
    }
}

/// The window as it is, for a copy to be made of: all of it held here,
/// none of it the person's own.
pub struct Staged {
    pub(crate) design: Design,
    /// What's picked, by where each object is among the rest.
    pub(crate) picked: Vec<usize>,
    pub(crate) tools: crate::tools::Staged,
    /// The settings, with where they're kept taken out.
    pub(crate) settings: crate::settings::Settings,
    pub(crate) menu_bar: crate::app::MenuBar,
    pub(crate) view: crate::canvas::ClothView,
    /// How far in the cloth is looked at, about which point of it, and
    /// whether the hoop is fitted to the view.
    pub(crate) looked: (f32, egui::Vec2, bool),
    pub(crate) clean: bool,
    pub(crate) size: egui::Vec2,
    pub(crate) pixels_per_point: f32,
    pub(crate) theme: egui::Theme,
    pub(crate) os: egui::os::OperatingSystem,
    /// What an agent was last told is on the screen, a control it
    /// named not being there (see [`crate::teacher::Teacher`]).
    pub(crate) listed: Option<u64>,
    /// The pictures that have been read: handed to the copy, which
    /// reads no file of them.
    pub(crate) pictures: Vec<crate::drawing::Picture>,
}

/// A lesson to rehearse.
pub struct Asked {
    pub staged: Arc<Staged>,
    /// The lesson as `teach` takes it: its `steps`, all of them.
    pub lesson: Value,
    /// How many of its steps are shown or being shown already: a
    /// failure among those isn't the steps' that are new.
    pub before: usize,
    /// How much longer than [`BUDGET`] the copy has, and is waited for:
    /// a picture's plan is many steps of many clicks.
    pub longer: Duration,
}

/// One object, as an agent is told of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub name: String,
    pub stitch: &'static str,
    pub thread: String,
    /// Left, top, right, bottom: whole mm.
    pub bounds: [i64; 4],
    /// The object sewn before it that it's laid over, by name: where
    /// the two cover much of the same cloth, and it's no small detail
    /// on a larger part ([`laid_over`]).
    pub over: Option<String>,
}

/// How much of the smaller of two objects must lie on the other for
/// the later to be said to be laid over the earlier: a third of it.
const LAID: f64 = 1.0 / 3.0;
/// What's this small beside what it lies on is a detail on a larger
/// part (an eye on a face, a window on a wall), and isn't said: under a
/// fifth of its size.
const DETAIL: f64 = 0.2;
/// No more objects than this are looked at for what they're laid over
/// (the first of the design): what's told is a list of the same few.
const LOOKED: usize = 60;

/// For each object, the one sewn before it that it's laid over, by
/// name: the last of those it shares at least [`LAID`] of the smaller
/// one's cloth with, unless the smaller is a [`DETAIL`] beside the
/// larger. Only what covers cloth (a fill, a satin, letters) is laid
/// over anything or has anything laid over it.
pub fn laid_over(design: &Design) -> Vec<Option<String>> {
    let covers: Vec<Option<(broidy_engine::geom::Area, f64)>> = (design.objects.iter())
        .take(LOOKED)
        .map(|object| {
            let cover = object.covered()?;
            let size = cover.area();
            (size > 0.0).then_some((cover, size))
        })
        .collect();
    (0..design.objects.len())
        .map(|over| {
            let (cover, size) = covers.get(over)?.as_ref()?;
            (0..over).rev().find_map(|under| {
                let (below, below_size) = covers[under].as_ref()?;
                let (small, large) = (size.min(*below_size), size.max(*below_size));
                if small < large * DETAIL || !cover.bounds().intersects(&below.bounds()) {
                    return None;
                }
                (cover.intersection(below).area() >= small * LAID).then(|| design.objects[under].name.clone())
            })
        })
        .collect()
}

/// What a design has, as an agent is told of it.
pub fn seen(design: &Design) -> Vec<Seen> {
    let mut laid = laid_over(design).into_iter();
    (design.objects.iter())
        .map(|object| {
            let bounds = object.bounds();
            Seen {
                name: object.name.clone(),
                stitch: object.stitch.kind(),
                thread: object.thread.to_hex(),
                bounds: [bounds.min.x, bounds.min.y, bounds.max.x, bounds.max.y].map(|side| side.round() as i64),
                over: laid.next().flatten(),
            }
        })
        .collect()
}

/// Whether what's there to see is another thing than was told: another
/// number of objects, or one with another name or in another place.
pub fn differs(now: &[Seen], told: &[Seen]) -> bool {
    now.len() != told.len()
        || (now.iter().zip(told)).any(|(now, told)| now.name != told.name || now.bounds != told.bounds)
}

/// The objects, one by one, in a line.
pub fn listed(objects: &[Seen]) -> String {
    if objects.is_empty() {
        return "no objects".to_string();
    }
    let mut each: Vec<String> = (objects.iter().take(TOLD))
        .map(|object| {
            let [left, top, right, bottom] = object.bounds;
            let name = if object.name.is_empty() {
                "(unnamed)"
            } else {
                &object.name
            };
            let over = (object.over.as_ref()).map_or(String::new(), |under| match under.is_empty() {
                true => ", laid over another".to_string(),
                false => format!(", laid over {under}"),
            });
            format!(
                "{name} ({}, {}, x {left} to {right}, y {top} to {bottom}{over})",
                object.stitch, object.thread
            )
        })
        .collect();
    if objects.len() > TOLD {
        each.push(format!("and {} more", objects.len() - TOLD));
    }
    each.join("; ")
}

/// A picture of a design as it's sewn, its whole hoop: a PNG.
pub fn picture(design: &Design, plan: &broidy_engine::plan::StitchPlan) -> Option<Vec<u8>> {
    let cloth = design.view.cloth.unwrap_or(broidy_mcp::picture::CLOTH);
    broidy_mcp::picture::png(plan, design.hoop, design.hoop.rect(), PICTURE, cloth).ok()
}

/// What came of a rehearsal.
#[derive(Clone, Debug)]
pub struct Rehearsed {
    /// How many of the lesson's steps were carried out, from its first.
    pub shown: usize,
    /// The step after those couldn't be: which, and why, as the window
    /// says it.
    pub failed: Option<String>,
    /// The copy stopped short, having reached for this: something a
    /// copy never does. (No failure of the lesson's.)
    pub reached: Option<&'static str>,
    /// What the design has once those steps are carried out.
    pub objects: Vec<Seen>,
    /// The design then, where every step was carried out: a PNG.
    pub picture: Option<Vec<u8>>,
    /// What the copy last listed of its screen, where it did, for the
    /// same not to be listed again.
    pub listed: Option<u64>,
}

/// Plays a lesson through on a copy, on this thread, which is the
/// copy's until it's over. None: there was no rehearsal (told to stop,
/// out of its time, or the lesson not taken).
pub fn run(asked: &Asked, means: &Means, stop: &AtomicBool) -> Option<Rehearsed> {
    let _marked = Marked::new();
    let staged = &asked.staged;
    let began = means.clock.now();
    let ctx = egui::Context::default();
    ctx.set_os(staged.os);
    // (Nothing moves into place: it's there at the next frame.)
    ctx.all_styles_mut(|style| {
        style.scroll_animation = egui::style::ScrollAnimation::none();
        style.animation_time = 0.0;
    });
    let mut app = App::rehearsing(&ctx, staged);
    let steps = (asked.lesson.get("steps").and_then(Value::as_array)).map_or(0, Vec::len);
    let mut calls = Vec::new();
    let mut frame = 0;
    loop {
        if stop.load(Ordering::SeqCst) || means.clock.now().saturating_sub(began) > BUDGET + asked.longer {
            return None;
        }
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, staged.size)),
            time: Some(frame as f64 * FRAME),
            predicted_dt: FRAME as f32,
            focused: true,
            system_theme: Some(staged.theme),
            ..egui::RawInput::default()
        };
        if let Some(viewport) = input.viewports.get_mut(&egui::ViewportId::ROOT) {
            viewport.native_pixels_per_point = Some(staged.pixels_per_point);
            viewport.focused = Some(true);
        }
        // (Drawn into nothing: what comes of it is let go, the pictures
        // it would have had drawn among it.)
        let mut drawn = ctx.run_ui(input, |ui| app.draw(ui));
        drawn.textures_delta.clear();
        drop(drawn);
        frame += 1;
        if let Some(each) = &means.each {
            each(&mut app, &ctx, frame);
        }
        if frame == WARM {
            calls = app.teach_whole(&asked.lesson);
        }
        if let Some(reached) = reached().first().copied() {
            let shown = app.lesson().map_or(0, |lesson| lesson.step.saturating_sub(1));
            return Some(Rehearsed {
                shown,
                failed: None,
                reached: Some(reached),
                objects: seen(&app.document().design),
                picture: None,
                listed: app.teacher.listed,
            });
        }
        if frame <= WARM {
            continue;
        }
        // (A lesson the copy didn't take: no rehearsal.)
        let refused = calls.iter().any(|call| matches!(call.try_recv(), Ok(Err(_))));
        let lesson = app.lesson()?;
        match lesson.state {
            crate::teacher::State::Stopped => {
                return Some(Rehearsed {
                    shown: lesson.step.saturating_sub(1),
                    failed: Some(lesson.stopped?),
                    reached: None,
                    objects: seen(&app.document().design),
                    picture: None,
                    listed: app.teacher.listed,
                });
            }
            crate::teacher::State::Done if lesson.steps == steps => {
                let document = app.document();
                return Some(Rehearsed {
                    shown: steps,
                    failed: None,
                    reached: None,
                    objects: seen(&document.design),
                    picture: picture(&document.design, &document.plan),
                    listed: app.teacher.listed,
                });
            }
            _ if refused => return None,
            _ => {}
        }
    }
}

/// A rehearsal under way, on a thread of its own. Dropped, its copy is
/// told to stop, and does at its next frame.
pub struct Running {
    result: Receiver<Option<Rehearsed>>,
    stop: Arc<AtomicBool>,
    since: Duration,
    /// How much longer than [`PATIENCE`] it's waited for.
    longer: Duration,
    /// What came of it, once it's over, until it's asked for.
    over: Mutex<Option<Option<Rehearsed>>>,
}

impl Running {
    pub fn start(asked: Asked, means: &Means) -> Running {
        let stop = Arc::new(AtomicBool::new(false));
        let (send, result) = channel();
        let since = means.clock.now();
        let longer = asked.longer;
        let (told, means) = (stop.clone(), means.clone());
        // (As deep as the window's own thread: the app is drawn on it.)
        let _ = std::thread::Builder::new()
            .name("rehearsal".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                // (Whatever goes wrong in a copy is the copy's alone:
                // there was no rehearsal.)
                let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&asked, &means, &told)));
                drop((asked, means));
                let _ = send.send(ran.ok().flatten());
            });
        Running {
            result,
            stop,
            since,
            longer,
            over: Mutex::new(None),
        }
    }

    /// Whether it's over, and what came of it: Some(None), no rehearsal
    /// (so too where it's waited for no longer).
    pub fn over(&self, clock: &Clock) -> Option<Option<Rehearsed>> {
        let mut over = self.over.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if over.is_none() {
            *over = match self.result.try_recv() {
                Ok(rehearsed) => Some(rehearsed),
                Err(TryRecvError::Disconnected) => Some(None),
                Err(TryRecvError::Empty) if clock.now().saturating_sub(self.since) > PATIENCE + self.longer => {
                    self.stop.store(true, Ordering::SeqCst);
                    Some(None)
                }
                Err(TryRecvError::Empty) => None,
            };
        }
        over.clone()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_copys_thread_is_kept_from_reaching_outside() {
        assert!(!on());
        assert!(!bars("the network"));
        assert!(reached().is_empty());
        std::thread::spawn(|| {
            let marked = Marked::new();
            assert!(on());
            assert!(bars("the network"));
            assert!(bars("a dialog"));
            assert_eq!(reached(), ["the network", "a dialog"]);
            drop(marked);
            assert!(!on() && reached().is_empty());
        })
        .join()
        .unwrap();
        assert!(!on());
    }

    /// A part laid over another is told so wherever a design's objects
    /// are listed for an agent: a real teacher asked for a beach ball
    /// (2026-12-21) drew a disc, a lens on it and a narrower lens on
    /// that, which looks right in the picture, sews three deep, and was
    /// judged as asked by the teacher that was shown it, since nothing
    /// it's told says what lies on what. Not told: a small detail on a
    /// larger part (an eye, a window), parts side by side or barely
    /// overlapping, and what's sewn along a line.
    #[test]
    fn a_part_laid_over_another_is_told_so_and_a_small_detail_isnt() {
        use broidy_engine::geom::{Path as Outline, Point, Rect, pt};
        use broidy_engine::model::{Color, FillStitch, Object, RunStitch, Stitch};
        let fill = |name: &str, outline: Outline| {
            let mut object = Object::new(outline, Stitch::Fill(FillStitch::default()), Color::rgb(200, 16, 46));
            object.name = name.to_string();
            object
        };
        let mut design = Design::new("layers");
        design.add(fill("Disc", Outline::circle(Point::ZERO, 20.0)));
        design.add(fill("Lens", Outline::ellipse(Point::ZERO, 13.0, 20.0)));
        design.add(fill("Narrow lens", Outline::ellipse(Point::ZERO, 6.0, 20.0)));
        design.add(fill("Dot", Outline::circle(pt(-16.0, 0.0), 2.0)));
        design.add(fill(
            "Beside",
            Outline::rect(Rect::new(pt(20.0, -10.0), pt(40.0, 10.0))),
        ));
        design.add(fill(
            "Corner",
            Outline::rect(Rect::new(pt(-30.0, -30.0), pt(-12.0, -12.0))),
        ));
        let mut line = Object::new(
            Outline::line(pt(-20.0, 0.0), pt(20.0, 0.0)),
            Stitch::Run(RunStitch::default()),
            Color::rgb(0, 0, 0),
        );
        line.name = "Line".to_string();
        design.add(line);
        let seen = seen(&design);
        let over: Vec<(&str, Option<&str>)> = (seen.iter())
            .map(|object| (object.name.as_str(), object.over.as_deref()))
            .collect();
        assert_eq!(
            over,
            [
                ("Disc", None),
                ("Lens", Some("Disc")),
                // (The one it lies on: the last sewn before it.)
                ("Narrow lens", Some("Lens")),
                ("Dot", None),
                ("Beside", None),
                ("Corner", None),
                ("Line", None),
            ]
        );
        let said = listed(&seen);
        assert!(
            said.contains("Lens (fill, #c8102e, x -13 to 13, y -20 to 20, laid over Disc)"),
            "{said}"
        );
        assert!(said.contains("Dot (fill, #c8102e, x -18 to -14, y -2 to 2)"), "{said}");
        // (Where it's laid changes nothing of what's new to see.)
        let mut bare = seen.clone();
        bare[1].over = None;
        assert!(!differs(&seen, &bare));
    }

    #[test]
    fn whats_there_is_told_object_by_object_up_to_fourteen() {
        let one = |n: usize| Seen {
            name: format!("Fill {n}"),
            stitch: "fill",
            thread: "#102030".into(),
            bounds: [-10, -5, 10, 5],
            over: None,
        };
        assert_eq!(listed(&[]), "no objects");
        assert_eq!(listed(&[one(1)]), "Fill 1 (fill, #102030, x -10 to 10, y -5 to 5)");
        let many: Vec<Seen> = (1..=16).map(one).collect();
        let said = listed(&many);
        assert!(said.contains("Fill 14 (") && !said.contains("Fill 15 ("), "{said}");
        assert!(said.ends_with("; and 2 more"), "{said}");
        // Another number of objects, another name or another place is
        // something new to see; another thread or stitch isn't.
        let mut other = many.clone();
        assert!(!differs(&many, &other));
        other[3].thread = "#ffffff".into();
        other[3].stitch = "satin";
        assert!(!differs(&many, &other));
        other[3].bounds[2] = 11;
        assert!(differs(&many, &other));
        assert!(differs(&many, &many[..15]));
        let mut named = many.clone();
        named[0].name = "Leaf".into();
        assert!(differs(&many, &named));
    }
}
