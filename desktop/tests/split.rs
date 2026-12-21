//! Teaching Mode's Split: the lesson shown on the teacher's copy of the
//! design, at the left, beside the person's own, at the right; and
//! `practice`, which opens a lesson that way from its first step.
//!
//! A lesson is handed over through [`App::teach`], as the server's own
//! call hands it; no server listens and no agent runs. Time is the
//! harness's. Nothing here reaches the network, a dialog, the clipboard
//! or the settings of whoever runs it: every file is in a folder of the
//! test's own.

use broidy_desktop::app::{App, Command, MenuBar};
use broidy_desktop::clipboard::Clipboard;
use broidy_desktop::rehearsal::Means;
use broidy_desktop::settings::Settings;
use broidy_desktop::teacher::{Halves, State};
use broidy_desktop::tools::Tool;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

/// A frame of the harness, seconds.
const FRAME: f32 = 0.05;

type Answer = Receiver<Result<String, String>>;

/// What the bar says under a step's sentence when it's the person's turn.
const YOUR_TURN: &str = "Your turn: try it on your design, then go on with Next Step.";

fn harness_with<'a>(theme: egui::Theme, settings: Settings, rehearsed: bool) -> Harness<'a, App> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1180.0, 760.0))
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_step_dt(FRAME)
        .wgpu()
        .build_eframe(move |created| {
            let mut app = App::new(&created.egui_ctx, settings, MenuBar::InWindow);
            // (Never the clipboard of whoever runs the tests, and never a
            // dialog of the system's: a file or a folder asked for is none.)
            app.clipboard = Clipboard::Handed(None);
            app.import_file = |_| None;
            app.export_folder = |_| None;
            app.rehearsal = Means {
                on: rehearsed,
                ..Means::default()
            };
            app.run(Command::New, &created.egui_ctx);
            app
        });
    harness.run_steps(3);
    harness
}

fn at(speed: f32) -> Settings {
    let mut settings = Settings::default();
    settings.lesson_speed = speed;
    settings
}

/// A window whose lessons play eight times as fast, and aren't
/// rehearsed first (the rehearsal has its own tests).
fn quick<'a>() -> Harness<'a, App> {
    harness_with(egui::Theme::Light, at(8.0), false)
}

/// One whose lessons play as slowly as they're given.
fn slow<'a>() -> Harness<'a, App> {
    harness_with(egui::Theme::Light, at(1.0), false)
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

fn answered(harness: &mut Harness<'_, App>, call: &Answer, within: f32) -> Result<String, String> {
    for _ in 0..(within / FRAME) as usize {
        if let Ok(answer) = call.try_recv() {
            return answer;
        }
        harness.step();
        // (A lesson rehearsed first is given the time its copy takes.)
        if app(harness).preparing() {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
    let standing = app(harness).lesson();
    panic!("not answered in {within} s: {standing:?}")
}

fn until(harness: &mut Harness<'_, App>, state: State, within: f32) {
    for _ in 0..(within / FRAME) as usize {
        if app(harness).lesson().is_some_and(|lesson| lesson.state == state) {
            return;
        }
        harness.step();
    }
    let standing = app(harness).lesson();
    panic!("not {state:?} in {within} s: {standing:?}")
}

/// Draws frames until something is so.
fn when(harness: &mut Harness<'_, App>, what: &str, within: f32, so: impl Fn(&mut Harness<'_, App>) -> bool) {
    for _ in 0..(within / FRAME) as usize {
        if so(harness) {
            return;
        }
        harness.step();
    }
    let standing = app(harness).lesson();
    panic!("never {what}: {standing:?}")
}

fn teach(harness: &mut Harness<'_, App>, lesson: Value) -> Answer {
    let call = app(harness).teach(lesson);
    harness.step();
    call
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
        {"drag": {"from": {"mm": [14, -10]}, "to": {"mm": [30, 10]}}},
    ]})
}

fn arrow() -> Value {
    json!({"say": "Take the arrow.", "do": [{"key": "Escape"}, {"tool": "Select"}]})
}

fn three_steps() -> Value {
    json!({"title": "Two squares", "steps": [square(), another(), arrow()]})
}

/// The lesson as it's split, on the design that's showing.
fn split(harness: &mut Harness<'_, App>) -> Halves {
    app(harness).split().expect("the lesson is in Split")
}

/// How many objects the teacher's copy has, and the person's own design.
fn objects(harness: &mut Harness<'_, App>) -> (usize, usize) {
    let app = app(harness);
    let copy = app.teachers_copy().expect("a copy").objects.len();
    (copy, app.persons_design().objects.len())
}

/// Gives a lesson and has it wait before its first step: paused as it
/// begins, and its first step taken back.
fn waiting_at_its_start(harness: &mut Harness<'_, App>, lesson: Value) -> Answer {
    let call = teach(harness, lesson);
    // (Its bar is there to press once the window has said what's in it.)
    harness.run_steps(2);
    harness.get_by_label("Pause Lesson").click();
    harness.run_steps(2);
    if app(harness).lesson().expect("a lesson").state != State::Waiting {
        harness.get_by_label("Previous Step").click();
        harness.run_steps(1);
        until(harness, State::Waiting, 4.0);
    }
    let standing = app(harness).lesson().expect("a lesson");
    assert_eq!((standing.step, standing.state), (0, State::Waiting));
    call
}

/// Presses a button of the lesson's bar and draws a few frames.
fn press(harness: &mut Harness<'_, App>, name: &str) {
    harness.get_by_label(name).click();
    harness.run_steps(3);
}

/// One step shown, from where the lesson waits, until it waits again.
fn next(harness: &mut Harness<'_, App>) {
    harness.get_by_label("Next Step").click();
    harness.run_steps(2);
    when(harness, "waiting after the step", 60.0, |harness| {
        app(harness)
            .lesson()
            .is_some_and(|lesson| matches!(lesson.state, State::Waiting | State::Done))
    });
    harness.run_steps(2);
}

/// The person draws a rectangle on the cloth that's theirs to work on,
/// from so far from its middle to so far, in points of the screen.
fn draw(harness: &mut Harness<'_, App>, from: egui::Vec2, to: egui::Vec2) {
    app(harness).tools.take(Tool::Rectangle);
    harness.run_steps(1);
    let middle = app(harness).cloth_room().center();
    harness.hover_at(middle + from);
    harness.drag_at(middle + from);
    harness.run_steps(1);
    harness.hover_at(middle + (from + to) / 2.0);
    harness.run_steps(1);
    harness.drop_at(middle + to);
    harness.run_steps(3);
}

fn greyed(harness: &Harness<'_, App>, name: &str) -> bool {
    harness.get_by_label(name).accesskit_node().is_disabled()
}

/// A folder of the test's own.
fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("broidy-split-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

// --- the two halves, and whose turn it is ---------------------------------------------------

/// Every lesson starts on the design itself. Split, on its bar, cuts
/// the cloth in two: the teacher's copy at the left, the person's own
/// design at the right, each under 51 % of the room. Taken a step at a
/// time, each step is shown on the copy, which is in front meanwhile,
/// and then it's the person's turn: their design in front, untouched.
/// Played, the lesson runs through on the copy with no turns. End takes
/// the copy away and leaves the design as it was; and the next lesson
/// starts unsplit.
#[test]
fn a_lesson_is_split_beside_the_persons_design_and_takes_turns() {
    let mut harness = quick();
    let whole = app(&mut harness).cloth_room();
    waiting_at_its_start(&mut harness, three_steps());
    assert!(app(&mut harness).split().is_none(), "a lesson starts unsplit");
    assert!(!greyed(&harness, "Split"));
    press(&mut harness, "Split");
    let halves = split(&mut harness);
    assert!(!halves.teachers, "waiting, the person's own design is in front");
    for half in [halves.teacher, halves.yours] {
        assert!(half.width() < whole.width() * 0.51, "{half:?} of {whole:?}");
        assert!(half.width() > whole.width() * 0.40, "{half:?} of {whole:?}");
    }
    assert!(halves.teacher.right() <= halves.yours.left(), "{halves:?}");
    assert!(halves.teacher.left() < whole.center().x && halves.yours.right() > whole.center().x);
    assert_eq!(objects(&mut harness), (0, 0));
    harness.get_by_label("Your design");
    harness.get_by_label("Update Your Design");

    // A step, by hand: the copy is in front while it's shown, and the
    // teacher draws in its half.
    harness.get_by_label("Next Step").click();
    harness.run_steps(2);
    let mut drawn_at = None;
    for _ in 0..400 {
        let standing = app(&mut harness).lesson().expect("a lesson");
        if standing.state != State::Showing {
            break;
        }
        assert!(
            split(&mut harness).teachers,
            "the copy isn't in front while its step is shown"
        );
        if standing.pressing {
            drawn_at = Some(standing.pointer);
        }
        harness.step();
    }
    let drawn_at = drawn_at.expect("the teacher pressed on the cloth");
    assert!(
        halves.teacher.contains(drawn_at),
        "{drawn_at:?} isn't in {:?}",
        halves.teacher
    );
    // Then it's the person's turn: their design in front, as it was.
    harness.run_steps(2);
    assert_eq!(app(&mut harness).lesson().expect("a lesson").state, State::Waiting);
    assert!(!split(&mut harness).teachers);
    assert_eq!(objects(&mut harness), (1, 0));
    assert_eq!(app(&mut harness).document().design.objects.len(), 0);
    harness.get_by_label(YOUR_TURN);

    // Played, it runs through on the copy: no turn until it's done.
    harness.get_by_label("Play Lesson").click();
    harness.run_steps(2);
    for _ in 0..4000 {
        let standing = app(&mut harness).lesson().expect("a lesson");
        if standing.state == State::Done {
            break;
        }
        assert!(split(&mut harness).teachers, "a turn was given while the lesson played");
        harness.step();
    }
    harness.run_steps(2);
    assert_eq!(app(&mut harness).lesson().expect("a lesson").state, State::Done);
    assert!(!split(&mut harness).teachers);
    assert_eq!(objects(&mut harness), (2, 0));
    assert!(harness.query_by_label(YOUR_TURN).is_none());

    // End: the copy goes, and the design is as it was.
    press(&mut harness, "End");
    assert!(app(&mut harness).lesson().is_none() && app(&mut harness).split().is_none());
    assert_eq!(app(&mut harness).document().design.objects.len(), 0);
    assert!(!app(&mut harness).document().can_undo());
    let room = app(&mut harness).cloth_room();
    assert!((room.width() - whole.width()).abs() < 1.0, "{room:?} of {whole:?}");
    // Split was that lesson's: the next starts on the design itself.
    let call = teach(&mut harness, json!({"steps": [square()]}));
    assert!(app(&mut harness).split().is_none());
    let said = answered(&mut harness, &call, 60.0).expect("shown");
    assert!(!said.contains("copy"), "{said}");
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
}

/// What the person does on their side never reaches the copy, and the
/// copy's steps never reach theirs. Each side has its own undo: theirs
/// goes back over their own changes, and Previous Step takes back on
/// the copy only. End leaves their design with their own changes and
/// nothing else to go back over.
#[test]
fn neither_sides_changes_reach_the_other_and_each_has_its_own_undo() {
    let mut harness = quick();
    let ctx = harness.ctx.clone();
    waiting_at_its_start(&mut harness, three_steps());
    press(&mut harness, "Split");
    next(&mut harness);
    assert_eq!(objects(&mut harness), (1, 0));
    // Their own rectangle, on their side.
    draw(&mut harness, egui::vec2(-60.0, 60.0), egui::vec2(-20.0, 100.0));
    assert_eq!(objects(&mut harness), (1, 1));
    let theirs = app(&mut harness).document().design.objects[0].bounds();
    let teachers = app(&mut harness).teachers_copy().expect("a copy").objects[0].bounds();
    assert!((theirs.min.y - teachers.min.y).abs() > 5.0, "{theirs:?} {teachers:?}");
    // Their undo, and their redo.
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness), (1, 0));
    app(&mut harness).run(Command::Redo, &ctx);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness), (1, 1));
    // Previous Step: the copy is as it was before the step; theirs stays.
    harness.get_by_label("Previous Step").click();
    harness.run_steps(1);
    until(&mut harness, State::Waiting, 4.0);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness), (0, 1));
    assert!(!split(&mut harness).teachers);
    // Shown again, and the one after: on the copy.
    next(&mut harness);
    next(&mut harness);
    assert_eq!(objects(&mut harness), (2, 1));
    // End: their design, with what they did and that alone to go back over.
    press(&mut harness, "End");
    assert!(app(&mut harness).split().is_none());
    let document = app(&mut harness).document();
    assert_eq!(document.design.objects.len(), 1);
    assert_eq!(document.design.objects[0].bounds(), theirs);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).document().design.objects.len(), 0);
    assert!(!app(&mut harness).document().can_undo());
}

/// On the person's turn the teacher's half is looked at, not worked on:
/// a scroll moves its cloth, a pinch zooms it, a double click fits it
/// again; a press there draws nothing; and how the person's own cloth is
/// looked at stays as it is.
#[test]
fn the_teachers_half_is_looked_around_without_touching_the_persons() {
    let mut harness = quick();
    waiting_at_its_start(&mut harness, three_steps());
    press(&mut harness, "Split");
    next(&mut harness);
    let before = split(&mut harness);
    let over = before.teacher.center();
    harness.hover_at(over);
    harness.run_steps(2);
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, 40.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(6);
    let moved = split(&mut harness);
    assert_ne!(moved.looks[0].1, before.looks[0].1, "the teacher's cloth wasn't moved");
    assert_eq!(moved.looks[1], before.looks[1], "the person's cloth was moved with it");
    harness.event(egui::Event::Zoom(1.5));
    harness.run_steps(3);
    let zoomed = split(&mut harness);
    assert!(zoomed.looks[0].0 > moved.looks[0].0 * 1.2, "{zoomed:?}");
    assert_eq!(zoomed.looks[1], before.looks[1]);
    // A press there draws nothing, on either side.
    app(&mut harness).tools.take(Tool::Rectangle);
    harness.run_steps(1);
    harness.drag_at(over);
    harness.run_steps(1);
    harness.drop_at(over + egui::vec2(40.0, 30.0));
    harness.run_steps(3);
    assert_eq!(objects(&mut harness), (1, 0));
    // A double click fits it to its half again.
    let slid = split(&mut harness).looks[0];
    harness.run_steps(12);
    harness.hover_at(over);
    harness.run_steps(1);
    for _ in 0..2 {
        for pressed in [true, false] {
            harness.event(egui::Event::PointerButton {
                pos: over,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            harness.run_steps(1);
        }
    }
    harness.run_steps(3);
    let fitted = split(&mut harness);
    assert_ne!(
        fitted.looks[0], slid,
        "a double click didn't fit the teacher's cloth again"
    );
    assert_eq!(fitted.looks[0].1, egui::Vec2::ZERO);
    assert_eq!(fitted.looks[1], before.looks[1]);
    assert_eq!(objects(&mut harness), (1, 0));
}

// --- Split put off, and pressed in the middle of a step -------------------------------------

/// Split put off while the person hasn't changed their side: what the
/// teacher did comes over into their design, as one change of theirs to
/// go back over, with the tool the teacher held, and the lesson goes on
/// from there, Previous Step with it.
#[test]
fn split_put_off_with_their_side_untouched_brings_the_teachers_work_over() {
    let mut harness = quick();
    let ctx = harness.ctx.clone();
    waiting_at_its_start(&mut harness, three_steps());
    press(&mut harness, "Split");
    next(&mut harness);
    next(&mut harness);
    assert_eq!(objects(&mut harness), (2, 0));
    press(&mut harness, "Split");
    assert!(app(&mut harness).split().is_none());
    assert_eq!(app(&mut harness).document().design.objects.len(), 2);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Rectangle);
    // One change of theirs.
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).document().design.objects.len(), 0);
    assert!(!app(&mut harness).document().can_undo());
    app(&mut harness).run(Command::Redo, &ctx);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).document().design.objects.len(), 2);
    // The lesson goes on from there: back a step, on their design now.
    assert_eq!(app(&mut harness).lesson().expect("a lesson").step, 2);
    assert!(!greyed(&harness, "Previous Step"));
    harness.get_by_label("Previous Step").click();
    harness.run_steps(1);
    until(&mut harness, State::Waiting, 4.0);
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    next(&mut harness);
    next(&mut harness);
    assert_eq!(app(&mut harness).lesson().expect("a lesson").state, State::Done);
    assert_eq!(app(&mut harness).document().design.objects.len(), 2);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
}

/// Put off after they've worked on their side: their work stays, the
/// copy is dropped, and there's no step to go back to; the lesson goes
/// on, on their design.
#[test]
fn split_put_off_after_they_changed_their_side_keeps_their_work() {
    let mut harness = quick();
    waiting_at_its_start(&mut harness, three_steps());
    press(&mut harness, "Split");
    next(&mut harness);
    draw(&mut harness, egui::vec2(-60.0, 60.0), egui::vec2(-20.0, 100.0));
    assert_eq!(objects(&mut harness), (1, 1));
    let theirs = app(&mut harness).document().design.objects[0].bounds();
    press(&mut harness, "Split");
    assert!(app(&mut harness).split().is_none());
    let design = &app(&mut harness).document().design;
    assert_eq!(design.objects.len(), 1);
    assert_eq!(design.objects[0].bounds(), theirs);
    assert!(greyed(&harness, "Previous Step") && greyed(&harness, "Replay"));
    assert_eq!(app(&mut harness).lesson().expect("a lesson").step, 1);
    // It goes on, on their design: the second square beside theirs.
    next(&mut harness);
    assert_eq!(app(&mut harness).document().design.objects.len(), 2);
    assert!(!greyed(&harness, "Previous Step"));
}

/// Split pressed in the middle of a step takes effect at once: what the
/// step had done is taken back, and the step is shown again from its
/// start on the copy, playing as it was. Their design has nothing of it.
#[test]
fn split_pressed_in_the_middle_of_a_step_shows_the_step_again_on_the_copy() {
    let mut harness = slow();
    teach(&mut harness, json!({"steps": [square(), another()]}));
    // The second square is being drawn out.
    when(&mut harness, "drawing the second square", 120.0, |harness| {
        let standing = app(harness).lesson().expect("a lesson");
        standing.step == 2 && standing.pressing
    });
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    harness.get_by_label("Split").click();
    when(&mut harness, "split", 10.0, |harness| app(harness).split().is_some());
    let standing = app(&mut harness).lesson().expect("a lesson");
    assert_eq!((standing.step, standing.state), (2, State::Showing));
    assert!(!standing.pressing, "the step wasn't begun again");
    assert!(split(&mut harness).teachers);
    assert_eq!(objects(&mut harness), (1, 1));
    until(&mut harness, State::Done, 240.0);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness), (2, 1));
    assert!(!split(&mut harness).teachers);

    // And put off in the middle of one: taken back on the copy, and
    // shown again on their design, which had been left untouched.
    harness.get_by_label("Replay").click();
    when(&mut harness, "drawing the second square again", 240.0, |harness| {
        let standing = app(harness).lesson().expect("a lesson");
        standing.step == 2 && standing.pressing
    });
    assert_eq!(objects(&mut harness), (1, 1));
    harness.get_by_label("Split").click();
    when(&mut harness, "unsplit", 10.0, |harness| app(harness).split().is_none());
    let standing = app(&mut harness).lesson().expect("a lesson");
    assert_eq!((standing.step, standing.state), (2, State::Showing));
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    until(&mut harness, State::Done, 240.0);
    assert_eq!(app(&mut harness).document().design.objects.len(), 2);
}

// --- Update ---------------------------------------------------------------------------------

/// Update makes the person's design the teacher's copy as it is now:
/// one change of theirs to go back over. Pressed while the copy is in
/// front, it's done when their design next comes to the front; and it's
/// the one thing of theirs, with the lesson's bar, that a press reaches
/// while the window is the teacher's.
#[test]
fn update_makes_their_design_the_teachers_as_one_change() {
    let mut harness = slow();
    let ctx = harness.ctx.clone();
    waiting_at_its_start(&mut harness, three_steps());
    press(&mut harness, "Split");
    app(&mut harness).settings.lesson_speed = 8.0;
    next(&mut harness);
    assert_eq!(objects(&mut harness), (1, 0));
    press(&mut harness, "Update Your Design");
    assert_eq!(objects(&mut harness), (1, 1));
    assert!(!split(&mut harness).teachers);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness), (1, 0));
    assert!(!app(&mut harness).document().can_undo());

    // While the copy is in front: once theirs is.
    app(&mut harness).settings.lesson_speed = 1.0;
    harness.get_by_label("Next Step").click();
    when(&mut harness, "drawing the second square", 120.0, |harness| {
        app(harness).lesson().is_some_and(|lesson| lesson.pressing)
    });
    assert!(split(&mut harness).teachers);
    harness.get_by_label("Update Your Design").click();
    harness.run_steps(3);
    assert!(split(&mut harness).teachers);
    assert_eq!(objects(&mut harness), (1, 0));
    app(&mut harness).settings.lesson_speed = 8.0;
    until(&mut harness, State::Waiting, 120.0);
    harness.run_steps(3);
    assert!(!split(&mut harness).teachers);
    assert_eq!(objects(&mut harness), (2, 2));
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness), (2, 0));
}

// --- what each side has in hand -------------------------------------------------------------

/// Each side keeps its own tool and its own unfinished path: the
/// person's Pen and the two points they've placed are theirs still
/// after the teacher's turn with another tool, and after End.
#[test]
fn each_side_keeps_its_own_tool_and_its_unfinished_path() {
    let mut harness = quick();
    waiting_at_its_start(&mut harness, three_steps());
    press(&mut harness, "Split");
    // Their Pen, and two points of a path placed with it.
    app(&mut harness).tools.take(Tool::Pen);
    harness.run_steps(1);
    let middle = app(&mut harness).cloth_room().center();
    for point in [egui::vec2(-70.0, 80.0), egui::vec2(-10.0, 110.0)] {
        harness.hover_at(middle + point);
        harness.drag_at(middle + point);
        harness.run_steps(1);
        harness.drop_at(middle + point);
        harness.run_steps(2);
    }
    assert_eq!(objects(&mut harness), (0, 0));
    // The teacher's turn, with its own tool.
    harness.get_by_label("Next Step").click();
    harness.run_steps(2);
    let mut teachers_tool = None;
    for _ in 0..400 {
        if app(&mut harness).lesson().expect("a lesson").state != State::Showing {
            break;
        }
        teachers_tool = Some(app(&mut harness).tools.in_hand());
        harness.step();
    }
    assert_eq!(teachers_tool, Some(Tool::Rectangle));
    harness.run_steps(2);
    assert_eq!(objects(&mut harness), (1, 0));
    assert_eq!(
        app(&mut harness).tools.in_hand(),
        Tool::Pen,
        "their own tool wasn't theirs again"
    );
    // And the teacher's is its own at its next turn, before it takes another.
    harness.get_by_label("Next Step").click();
    harness.run_steps(3);
    assert!(split(&mut harness).teachers);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Rectangle);
    until(&mut harness, State::Waiting, 60.0);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Pen);
    // End: their path is still theirs to finish.
    press(&mut harness, "End");
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Pen);
    assert_eq!(app(&mut harness).document().design.objects.len(), 0);
    harness.hover_at(middle + egui::vec2(-10.0, 110.0));
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    let design = &app(&mut harness).document().design;
    assert_eq!(design.objects.len(), 1, "the path they'd begun was lost");
    let bounds = design.objects[0].bounds();
    assert!(bounds.max.x - bounds.min.x > 3.0, "{bounds:?}");
}

// --- files, and the designs that are open ----------------------------------------------------

/// A command on the person's files or designs never acts on the copy.
/// Chosen from the system's menus while the copy is in front, the step
/// is taken back, their own design comes to the front and the command
/// is theirs: Save writes their design to its file, with nothing of
/// the copy's in it; the lesson waits, still split. A lesson's own step
/// can't choose one, split or not. And gone to another design, the
/// lesson waits out of sight, its design with the person's own in
/// front.
#[test]
fn a_file_command_never_acts_on_the_teachers_copy() {
    let folder = folder("files");
    let file = folder.join("mine.svg");
    let mut harness = slow();
    let ctx = harness.ctx.clone();
    assert!(app(&mut harness).save(&file));
    harness.run_steps(2);
    let saved = std::fs::read_to_string(&file).unwrap();
    waiting_at_its_start(&mut harness, three_steps());
    press(&mut harness, "Split");
    app(&mut harness).settings.lesson_speed = 8.0;
    next(&mut harness);
    app(&mut harness).settings.lesson_speed = 1.0;
    for command in [Command::Save, Command::Export] {
        harness.get_by_label("Next Step").click();
        when(&mut harness, "drawing the second square", 120.0, |harness| {
            app(harness).lesson().is_some_and(|lesson| lesson.pressing)
        });
        assert!(split(&mut harness).teachers);
        assert_eq!(
            app(&mut harness).document().design.objects.len(),
            1,
            "the copy isn't in front"
        );
        // (Between two drawings of the window: from the system's menus.)
        app(&mut harness).run(command.clone(), &ctx);
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            saved,
            "{command:?} wrote the copy"
        );
        harness.run_steps(8);
        let standing = app(&mut harness).lesson().expect("a lesson");
        assert_eq!((standing.step, standing.state), (1, State::Waiting), "{command:?}");
        assert!(!split(&mut harness).teachers, "{command:?} left the copy in front");
        assert_eq!(objects(&mut harness), (1, 0), "{command:?}");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            saved,
            "{command:?} wrote the copy"
        );
        // (Export's window, where it opened one, is put away.)
        harness.key_press(egui::Key::Escape);
        harness.run_steps(3);
    }
    // Asked of the app outright while the copy is in front, as whatever
    // saves a design by itself would: it's their own that's written, and
    // the step is taken back on the copy.
    harness.get_by_label("Next Step").click();
    when(&mut harness, "drawing the second square", 120.0, |harness| {
        app(harness).lesson().is_some_and(|lesson| lesson.pressing)
    });
    assert!(split(&mut harness).teachers);
    assert_eq!(
        app(&mut harness).document().design.objects.len(),
        1,
        "the copy isn't in front"
    );
    assert!(app(&mut harness).save(&file));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), saved, "saving wrote the copy");
    assert!(!split(&mut harness).teachers, "saving left the copy in front");
    harness.run_steps(8);
    let standing = app(&mut harness).lesson().expect("a lesson");
    assert_eq!((standing.step, standing.state), (1, State::Waiting));
    assert_eq!(objects(&mut harness), (1, 0));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), saved);

    // Their own change, saved: theirs alone is in the file.
    draw(&mut harness, egui::vec2(-60.0, 60.0), egui::vec2(-20.0, 100.0));
    assert_eq!(objects(&mut harness), (1, 1));
    app(&mut harness).run(Command::Save, &ctx);
    harness.run_steps(2);
    let (written, ..) = broidy_desktop::document::read(&file).expect("their design");
    assert_eq!(written.objects.len(), 1);
    let (kept, theirs) = (
        written.objects[0].bounds(),
        app(&mut harness).document().design.objects[0].bounds(),
    );
    assert!(
        (kept.min.x - theirs.min.x).abs() < 0.001 && (kept.max.y - theirs.max.y).abs() < 0.001,
        "{kept:?} {theirs:?}"
    );
    assert!(!app(&mut harness).document().unsaved());

    // Another design: the lesson waits out of sight, nothing split there.
    app(&mut harness).run(Command::New, &ctx);
    harness.run_steps(4);
    assert!(app(&mut harness).split().is_none());
    assert!(harness.query_by_label("Your design").is_none());
    assert_eq!(app(&mut harness).document().design.objects.len(), 0);
    app(&mut harness).show_tab(0);
    harness.run_steps(4);
    assert!(!split(&mut harness).teachers);
    assert_eq!(objects(&mut harness), (1, 1));
    let _ = std::fs::remove_dir_all(&folder);
}

/// What an agent is told of a lesson in Split: taken a step at a time,
/// that each step is shown on a copy beside the person's design; ended,
/// that their design is unchanged by it.
#[test]
fn an_agent_is_told_a_lesson_in_split_is_shown_on_a_copy() {
    let mut harness = slow();
    let call = teach(&mut harness, json!({"practice": true, "steps": [square(), another()]}));
    harness.run_steps(2);
    assert!(split(&mut harness).teachers);
    harness.get_by_label("Next Step").click();
    harness.run_steps(2);
    let said = answered(&mut harness, &call, 10.0).expect("stepping isn't an error");
    assert!(
        said.contains("a step at a time") && said.contains("on a copy") && said.contains("unchanged"),
        "{said}"
    );
    press(&mut harness, "End");
    let call = teach(&mut harness, json!({"practice": true, "steps": [square(), another()]}));
    harness.run_steps(2);
    press(&mut harness, "End");
    let said = answered(&mut harness, &call, 10.0).expect("ending isn't an error");
    assert!(
        said.contains("ended the lesson") && said.contains("unchanged"),
        "{said}"
    );
    assert_eq!(app(&mut harness).document().design.objects.len(), 0);
    assert!(!app(&mut harness).document().can_undo());
}

/// The guide's `screen` says which side of Split is in front, as what
/// it lists is that side's: the teacher's copy on its turn, the
/// person's own design on theirs; and nothing of Split outside it.
#[test]
fn the_guides_screen_says_which_side_of_split_is_in_front() {
    let mut harness = slow();
    waiting_at_its_start(&mut harness, three_steps());
    let screen = guided(&mut harness);
    assert!(!screen.contains("Split"), "{screen}");
    press(&mut harness, "Split");
    assert!(!split(&mut harness).teachers);
    let screen = guided(&mut harness);
    assert!(
        screen.contains("In Split") && screen.contains("the person's own design is in front"),
        "{screen}"
    );
    harness.get_by_label("Next Step").click();
    harness.run_steps(3);
    assert!(split(&mut harness).teachers);
    let screen = guided(&mut harness);
    assert!(
        screen.contains("In Split") && screen.contains("the teacher's copy is in front"),
        "{screen}"
    );
    press(&mut harness, "End");
}

fn guided(harness: &mut Harness<'_, App>) -> String {
    let call = app(harness).guide(Some("screen"));
    for _ in 0..40 {
        if let Ok(answer) = call.try_recv() {
            return answer.expect("guided");
        }
        harness.step();
    }
    panic!("the guide didn't answer")
}

// --- practice ---------------------------------------------------------------------------------

/// `practice` opens the lesson beside the design from its first step,
/// and leaves the design exactly as it was: the agent is told it was
/// shown on a copy, with no picture of a design that hasn't changed.
/// It's the first call's: on steps that join a lesson that isn't split
/// it's refused; and a practice lesson that would choose a command on
/// the person's files is refused before anything is shown.
#[test]
fn practice_opens_beside_the_design_and_leaves_it_as_it_was() {
    let mut harness = quick();
    let before = app(&mut harness).document().design.clone();
    let (call, picture) = app(&mut harness).teach_pictured(json!({"practice": true, "steps": [square(), another()]}));
    harness.run_steps(2);
    assert!(split(&mut harness).teachers, "it didn't open in Split");
    assert_eq!(app(&mut harness).lesson().expect("a lesson").step, 1);
    let said = answered(&mut harness, &call, 120.0).expect("shown");
    assert!(said.contains("on a copy") && said.contains("unchanged"), "{said}");
    assert!(picture.lock().unwrap().is_none(), "{said}");
    harness.run_steps(2);
    assert!(!split(&mut harness).teachers);
    assert_eq!(objects(&mut harness), (2, 0));
    assert_eq!(app(&mut harness).document().design, before);
    assert!(!app(&mut harness).document().can_undo());
    press(&mut harness, "End");
    assert_eq!(app(&mut harness).document().design, before);

    // A command on their files, in a practice lesson: refused outright.
    let call = teach(
        &mut harness,
        json!({"practice": true, "steps": [{"say": "Save it.", "do": [{"menu": "File > Save"}]}]}),
    );
    let why = answered(&mut harness, &call, 10.0).expect_err("a file command");
    assert!(why.contains("Save"), "{why}");
    assert!(app(&mut harness).lesson().is_none() && app(&mut harness).split().is_none());

    // On steps that join a lesson that isn't split: refused.
    let call = teach(&mut harness, json!({"more": true, "steps": [square()]}));
    answered(&mut harness, &call, 10.0).expect("taken");
    let call = teach(&mut harness, json!({"practice": true, "steps": [another()]}));
    let why = answered(&mut harness, &call, 10.0).expect_err("practice on a part");
    assert!(why.contains("`practice`") && why.contains("first"), "{why}");
    assert!(app(&mut harness).split().is_none());
}

/// A practice lesson is rehearsed out of sight like any other, on the
/// design itself, and then shown in Split. Steps that join it while the
/// copy is in front aren't rehearsed: they go on, on the copy. And a
/// step that couldn't be shown, put right, joins the same lesson on the
/// copy.
#[test]
fn a_practice_lesson_is_rehearsed_and_its_parts_go_on_on_the_copy() {
    let mut harness = harness_with(egui::Theme::Light, at(1.0), true);
    let call = teach(
        &mut harness,
        json!({"practice": true, "more": true, "steps": [square()]}),
    );
    assert!(app(&mut harness).split().is_none());
    let said = answered(&mut harness, &call, 600.0).expect("taken");
    assert!(said.contains("step 1"), "{said}");
    assert_eq!(app(&mut harness).rehearsals(), 1);
    harness.run_steps(2);
    assert!(split(&mut harness).teachers);
    // More, while the copy is in front: straight on.
    let wrong = json!({"say": "Press what isn't there.", "do": [{"click": "No Such Control Anywhere"}]});
    let call = teach(&mut harness, json!({"steps": [another(), wrong]}));
    assert_eq!(app(&mut harness).rehearsals(), 1);
    app(&mut harness).settings.lesson_speed = 8.0;
    let why = answered(&mut harness, &call, 240.0).expect_err("its third step");
    assert!(why.contains("Step 3"), "{why}");
    harness.run_steps(3);
    assert_eq!(app(&mut harness).lesson().expect("a lesson").state, State::Stopped);
    assert!(!split(&mut harness).teachers);
    assert_eq!(objects(&mut harness), (2, 0));
    // Put right: it joins the same lesson, on the copy.
    let call = teach(&mut harness, json!({"steps": [arrow()]}));
    let said = answered(&mut harness, &call, 600.0).expect("shown");
    assert!(said.contains("on a copy"), "{said}");
    harness.run_steps(2);
    let standing = app(&mut harness).lesson().expect("a lesson");
    assert_eq!((standing.step, standing.steps, standing.state), (3, 3, State::Done));
    assert_eq!(objects(&mut harness), (2, 0));
}

/// A lesson the Agent panel's teacher gives with `practice` is kept with
/// it, and with no mark of how it left the design (it left it as it
/// was). Opened again on the design it began on, it plays in Split
/// again; on a design that's changed since, in a tab of its own, on the
/// design itself.
#[test]
fn a_kept_practice_lesson_is_opened_again_beside_the_design() {
    let folder = folder("kept");
    std::fs::write(folder.join("settings.json"), "{}").unwrap();
    let mut settings = Settings::kept_in(folder.join("settings.json"));
    settings.lesson_speed = 8.0;
    let mut harness = harness_with(egui::Theme::Light, settings, false);
    let call =
        app(&mut harness).teach_from_the_panel(json!({"practice": true, "title": "A square", "steps": [square()]}));
    harness.run_steps(2);
    assert!(split(&mut harness).teachers);
    answered(&mut harness, &call, 120.0).expect("shown");
    harness.run_steps(2);
    press(&mut harness, "End");
    app(&mut harness).lessons_settled();
    let kept: Vec<PathBuf> = (std::fs::read_dir(folder.join("lessons")).unwrap().flatten())
        .map(|each| each.path())
        .collect();
    assert_eq!(kept.len(), 1, "{kept:?}");
    let id = kept[0].file_name().unwrap().to_string_lossy().into_owned();
    let written: Value = serde_json::from_str(&std::fs::read_to_string(kept[0].join("lesson.json")).unwrap()).unwrap();
    assert_eq!(written["practice"], true, "{written}");
    assert!(written.get("end").is_none_or(Value::is_null), "{written}");

    // On the design as it began: beside it again.
    app(&mut harness).reopen_lesson(&id);
    harness.run_steps(3);
    assert!(app(&mut harness).split().is_some(), "opened again, it isn't in Split");
    until(&mut harness, State::Done, 120.0);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness), (1, 0));
    press(&mut harness, "End");
    // On a design that's changed since: in a tab of its own, unsplit.
    draw(&mut harness, egui::vec2(-60.0, 60.0), egui::vec2(-20.0, 100.0));
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    let tabs = app(&mut harness).tab_names().len();
    app(&mut harness).reopen_lesson(&id);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tab_names().len(), tabs + 1);
    assert!(app(&mut harness).split().is_none());
    until(&mut harness, State::Done, 120.0);
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    app(&mut harness).lessons_settled();
    let _ = std::fs::remove_dir_all(&folder);
}

// --- as it looks --------------------------------------------------------------------------------

/// The screens: a lesson in Split at the teacher's turn and at the
/// person's, the bar's Split control on and off, Update beside the
/// person's tag; light and dark.
#[test]
fn split_pictures() {
    for (theme, look) in [(egui::Theme::Light, "light"), (egui::Theme::Dark, "dark")] {
        let mut harness = harness_with(theme, at(1.0), false);
        waiting_at_its_start(&mut harness, three_steps());
        harness.hover_at(egui::pos2(4.0, 4.0));
        harness.run_steps(2);
        keep(&mut harness, &format!("teaching-split-off-{look}"));
        press(&mut harness, "Split");
        app(&mut harness).settings.lesson_speed = 8.0;
        next(&mut harness);
        // The person's turn, with something of their own on their side.
        draw(&mut harness, egui::vec2(-60.0, 40.0), egui::vec2(-10.0, 90.0));
        harness.hover_at(egui::pos2(4.0, 4.0));
        harness.run_steps(3);
        assert!(!split(&mut harness).teachers);
        harness.get_by_label(YOUR_TURN);
        keep(&mut harness, &format!("teaching-split-your-turn-{look}"));
        // The teacher's turn: the second square being drawn out.
        app(&mut harness).settings.lesson_speed = 1.0;
        harness.get_by_label("Next Step").click();
        when(&mut harness, "drawing the second square", 120.0, |harness| {
            app(harness).lesson().is_some_and(|lesson| lesson.pressing)
        });
        harness.run_steps(6);
        assert!(split(&mut harness).teachers);
        keep(&mut harness, &format!("teaching-split-teachers-turn-{look}"));
        // Update, pressed then: their design is the teacher's once it's
        // their turn.
        harness.get_by_label("Update Your Design").click();
        app(&mut harness).settings.lesson_speed = 8.0;
        until(&mut harness, State::Waiting, 120.0);
        harness.run_steps(3);
        assert_eq!(objects(&mut harness), (2, 2));
        keep(&mut harness, &format!("teaching-split-updated-{look}"));
    }
}
