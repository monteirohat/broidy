//! Teaching Mode, as a teacher gets to its first step in few calls: a
//! thread chosen in one action, by the teacher's own hand; the guide in
//! one answer; a refusal that costs little to read; and answers that
//! don't send an agent back to look at the screen.
//!
//! Every lesson is handed over through [`App::teach`], the seam the
//! server's own call comes through: no server listens, no agent runs.
//! Time is the harness's, and nothing is kept anywhere: the settings
//! are those a test makes, with no file.

use broidy_desktop::app::{App, Command, MenuBar};
use broidy_desktop::clipboard::Clipboard;
use broidy_desktop::settings::Settings;
use broidy_desktop::threads::{self, Thread};
use broidy_engine::model::Color;
use eframe::egui;
use egui_kittest::Harness;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::mpsc::Receiver;

/// A frame of the harness, seconds.
const FRAME: f32 = 0.05;

/// A maker's chart, long enough for most of it to be out of sight.
const MAKERS: &str = "Marathon Polyester";

type Answer = Receiver<Result<String, String>>;

fn harness_with<'a>(theme: egui::Theme, mut settings: Settings) -> Harness<'a, App> {
    settings.lesson_speed = 8.0;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1180.0, 760.0))
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_step_dt(FRAME)
        .wgpu()
        .build_eframe(move |created| {
            let mut app = App::new(&created.egui_ctx, settings, MenuBar::InWindow);
            // (Never the clipboard of whoever runs the tests, and never
            // a dialog of the system's: a file asked for is none.)
            app.clipboard = Clipboard::Handed(None);
            app.import_file = |_| None;
            // (Played in the window: the rehearsal has its own tests.)
            app.rehearsal.on = false;
            app.run(Command::New, &created.egui_ctx);
            app
        });
    harness.run_steps(3);
    harness
}

fn harness<'a>() -> Harness<'a, App> {
    harness_with(egui::Theme::Light, Settings::default())
}

/// A window whose threads are a maker's chart.
fn with_makers<'a>(theme: egui::Theme) -> Harness<'a, App> {
    let mut settings = Settings::default();
    settings.browses(MAKERS);
    assert_eq!(settings.thread_chart(), MAKERS);
    harness_with(theme, settings)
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

/// Draws frames until the call is answered: at most so many seconds of
/// the harness's time. `each` is told of every frame on the way.
fn answered_seeing(
    harness: &mut Harness<'_, App>,
    call: &Answer,
    within: f32,
    mut each: impl FnMut(&mut Harness<'_, App>),
) -> Result<String, String> {
    for _ in 0..(within / FRAME) as usize {
        if let Ok(answer) = call.try_recv() {
            return answer;
        }
        harness.step();
        each(harness);
    }
    let standing = app(harness).lesson();
    panic!("not answered in {within} s: {standing:?}")
}

fn answered(harness: &mut Harness<'_, App>, call: &Answer, within: f32) -> Result<String, String> {
    answered_seeing(harness, call, within, |_| {})
}

fn teach(harness: &mut Harness<'_, App>, lesson: Value) -> Answer {
    let call = app(harness).teach(lesson);
    harness.step();
    call
}

/// A lesson given and played to its end: what the agent is told.
fn shown(harness: &mut Harness<'_, App>, lesson: Value) -> String {
    let call = teach(harness, lesson);
    answered(harness, &call, 240.0).unwrap_or_else(|why| panic!("couldn't be shown: {why}"))
}

fn stopped(harness: &mut Harness<'_, App>, lesson: Value) -> String {
    let call = teach(harness, lesson);
    match answered(harness, &call, 240.0) {
        Err(why) => why,
        Ok(said) => panic!("shown: {said}"),
    }
}

/// A thread taken and, in the same step, a square drawn in it.
fn square_in(thread: &str, left: i32) -> Value {
    json!({"say": "Take the thread and draw a square.", "do": [
        {"key": "Escape"},
        {"thread": thread},
        {"tool": "Rectangle"},
        {"drag": {"from": {"mm": [left, -10]}, "to": {"mm": [left + 20, 10]}}},
    ]})
}

/// An object picked and, in the same step, sewn in another thread.
fn rethreaded(object: usize, thread: &str) -> Value {
    json!({"say": "Pick it and change its thread.", "do": [
        {"key": "Escape"},
        {"tool": "Select"},
        {"click": {"object": object}},
        {"thread": thread},
    ]})
}

fn thread_of(harness: &mut Harness<'_, App>, object: usize) -> Color {
    app(harness).document().design.objects[object].thread
}

fn guided(harness: &mut Harness<'_, App>, topic: Option<&str>) -> String {
    let call = app(harness).guide(topic);
    for _ in 0..40 {
        if let Ok(answer) = call.try_recv() {
            return answer.expect("guided");
        }
        harness.step();
    }
    panic!("the guide didn't answer")
}

/// A thread is one action of a step: the step says a color, and the
/// teacher's own hand opens the threads from their button under the
/// tools, goes to the thread nearest that color in the chart in use and
/// clicks it there. It's the thread of what's drawn next, and of what's
/// picked, where something is. By a color, or by a name the app's own
/// colors have, whatever its case.
#[test]
fn a_thread_is_chosen_in_one_action_by_the_teachers_own_hand() {
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let mut harness = harness_with(theme, Settings::default());
        let named = |name: &str| (threads::basic().iter().find(|thread| thread.name == name)).expect("one of them");
        let (green, red, pink) = (named("Green").color, named("Red").color, named("Pink").color);
        // A color that's none of the app's own exactly: the nearest.
        let lesson = json!({"title": "A green square", "steps": [square_in("#2f8f5a", -30)]});
        let call = teach(&mut harness, lesson);
        // (On the way: the threads are open, as the button opens them,
        // and the pointer goes to the one it takes.)
        let mut opened = 0;
        let tag = if theme == egui::Theme::Dark { "-dark" } else { "" };
        let told = answered_seeing(&mut harness, &call, 240.0, |harness| {
            if app(harness).tools.choosing_thread() {
                opened += 1;
                keep(harness, &format!("teaching-thread-chosen{tag}"));
            }
        })
        .unwrap_or_else(|why| panic!("couldn't be shown: {why}"));
        assert!(opened > 3, "the threads were never open: {told}");
        assert!(!app(&mut harness).tools.choosing_thread(), "left open");
        assert_eq!(thread_of(&mut harness, 0), green, "{told}");
        // By its name, as the window has it, with a note of the step's
        // own under the thread's name.
        let next = json!({"say": "Take red, then draw.", "do": [
            {"key": "Escape"},
            {"thread": "Red", "tip": "The thread of what's drawn next"},
            {"tool": "Rectangle"},
            {"drag": {"from": {"mm": [0, -10]}, "to": {"mm": [20, 10]}}},
        ]});
        shown(&mut harness, json!({"steps": [next]}));
        assert_eq!(thread_of(&mut harness, 1), red);
        // (And the one before is as it was: nothing was picked.)
        assert_eq!(thread_of(&mut harness, 0), green);
        // What's picked is sewn in it: one change of the person's own,
        // which Undo takes back.
        shown(&mut harness, json!({"steps": [rethreaded(0, "pink")]}));
        assert_eq!((thread_of(&mut harness, 0), thread_of(&mut harness, 1)), (pink, red));
        let ctx = harness.ctx.clone();
        app(&mut harness).run(Command::Undo, &ctx);
        harness.step();
        assert_eq!(thread_of(&mut harness, 0), green);
    }
}

/// In a maker's chart most threads are out of sight, and only those in
/// sight are there to press: the teacher's hand types the thread's
/// number in the chart's search and clicks it where it then shows. A
/// color takes the nearest thread of that chart; a number or a name,
/// the thread that has it there.
#[test]
fn a_thread_far_down_a_makers_chart_is_searched_for_by_its_number() {
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let mut harness = with_makers(theme);
        let chart: &[Thread] = threads::threads_of(MAKERS);
        assert!(chart.len() > 200, "a long chart: {}", chart.len());
        let brown = Color::from_hex("#6b3e1f").expect("a color");
        let nearest = (chart.iter())
            .min_by(|a, b| {
                let far = |thread: &Thread| broidy_engine::threads::difference(brown, thread.color);
                far(a).total_cmp(&far(b))
            })
            .expect("a thread");
        // (Far from where the chart opens: nothing of it is in sight.)
        let place = chart.iter().position(|thread| thread == nearest).expect("there");
        assert!(place > 60, "{} is at {place}", nearest.title());
        let tag = if theme == egui::Theme::Dark { "-dark" } else { "" };
        let call = teach(
            &mut harness,
            json!({"title": "A trunk", "steps": [square_in("#6b3e1f", -30)]}),
        );
        let mut opened = 0;
        let told = answered_seeing(&mut harness, &call, 240.0, |harness| {
            if app(harness).tools.choosing_thread() {
                opened += 1;
                keep(harness, &format!("teaching-thread-searched{tag}"));
            }
        })
        .unwrap_or_else(|why| panic!("couldn't be shown: {why}"));
        assert!(opened > 3, "the threads were never open: {told}");
        assert_eq!(thread_of(&mut harness, 0), nearest.color, "{}", nearest.title());
        // By its number there; and by its whole name.
        let other = (chart.iter().rev())
            .find(|thread| !thread.code.is_empty() && thread.color != nearest.color)
            .expect("another");
        shown(&mut harness, json!({"steps": [square_in(&other.code, 0)]}));
        assert_eq!(thread_of(&mut harness, 1), other.color, "{}", other.title());
        let third = (chart.iter().skip(chart.len() / 2))
            .find(|thread| thread.color != other.color && thread.color != nearest.color)
            .expect("a third");
        shown(&mut harness, json!({"steps": [square_in(&third.title(), 30)]}));
        assert_eq!(thread_of(&mut harness, 2), third.color, "{}", third.title());
        assert!(!app(&mut harness).tools.choosing_thread(), "left open");
    }
}

/// The app's own colors have no search: with more of them than the
/// list shows (the person's own colors come first there), the list is
/// wheeled until the thread is in sight, and it's clicked there.
#[test]
fn a_thread_out_of_sight_among_the_apps_own_colors_is_scrolled_to() {
    let mut settings = Settings::default();
    for shade in 0..72u8 {
        let color = Color::from_hex(&format!("#{:02x}{:02x}40", 40 + 2 * shade, 250 - 3 * shade)).expect("a color");
        settings.add_thread(Thread {
            chart: String::new(),
            code: String::new(),
            name: color.to_hex().to_uppercase(),
            color,
        });
    }
    let mut harness = harness_with(egui::Theme::Light, settings);
    let navy = (threads::basic().iter().find(|thread| thread.name == "Navy")).expect("one of them");
    // The first of the person's own: at the list's top, which opens at
    // its foot, where the thread in use is (navy, in a new design).
    let top = harness.state().settings.own_threads[0].clone();
    assert_eq!(top.color.to_hex(), "#b62540");
    shown(&mut harness, json!({"steps": [square_in("#b62540", -10)]}));
    assert_eq!(thread_of(&mut harness, 0), top.color);
    // And back down to navy, from the top.
    shown(&mut harness, json!({"steps": [rethreaded(0, "Navy")]}));
    assert_eq!(thread_of(&mut harness, 0), navy.color);
    assert!(!app(&mut harness).tools.choosing_thread(), "left open");
}

/// A thread the chart in use hasn't is refused in few words: which
/// chart that is, and what a step may say instead. Nothing of the list
/// of what's on the screen.
#[test]
fn a_thread_the_chart_hasnt_is_refused_in_few_words() {
    let mut harness = harness();
    let why = stopped(&mut harness, json!({"steps": [square_in("Moss Green", -10)]}));
    assert!(why.contains("Moss Green") && why.contains("#"), "{why}");
    assert!(why.contains("Green"), "the nearest names: {why}");
    assert!(!why.contains("What's there"), "{why}");
    assert!(why.chars().count() < 700, "{} letters: {why}", why.chars().count());
    // (An action that says nothing is refused as it's read.)
    let why = stopped(
        &mut harness,
        json!({"steps": [{"say": "A thread.", "do": [{"thread": ""}]}]}),
    );
    assert!(why.contains("`thread`"), "{why}");
}

/// A control that isn't there is answered with the names nearest what
/// was asked for, first; then with what's there, in few names: what's
/// open in front where a list or a menu is open, and never the long
/// list a second time.
#[test]
fn a_control_that_isnt_there_is_refused_in_few_words() {
    let mut harness = with_makers(egui::Theme::Light);
    // A name that's nearly one there is: that one is said first.
    let why = stopped(
        &mut harness,
        json!({"steps": [{"say": "The thread.", "do": [{"click": "Thread colour"}]}]}),
    );
    let nearest = why
        .find("Nearest: Thread color")
        .unwrap_or_else(|| panic!("no nearest: {why}"));
    assert!(why.find("What's there").is_none_or(|there| nearest < there), "{why}");
    assert!(why.chars().count() < 900, "{} letters: {why}", why.chars().count());
    // With the threads open, what's there is what's open: a few of its
    // names, and how many more there are.
    let open = json!({"say": "Open the threads.", "do": [{"click": "Thread color"}, {"click": "Zzz"}]});
    let why = stopped(&mut harness, json!({"steps": [open]}));
    assert!(why.contains("Nothing called \"Zzz\""), "{why}");
    assert!(why.contains("Thread chart"), "what's open: {why}");
    assert!(!why.contains("Gallery") && !why.contains("Send to Machine"), "{why}");
    let threads = why.matches(MAKERS).count();
    assert!((1..=24).contains(&threads), "{threads} threads named: {why}");
    assert!(why.contains(" more"), "{why}");
    assert!(why.chars().count() < 1100, "{} letters: {why}", why.chars().count());
    // The same again, with another name that isn't there: the list
    // isn't said a second time.
    let open = json!({"say": "Open the threads.", "do": [{"click": "Thread color"}, {"click": "Zzzz"}]});
    let again = stopped(&mut harness, json!({"steps": [open]}));
    assert!(again.contains("Nothing called \"Zzzz\""), "{again}");
    assert_eq!(again.matches(MAKERS).count(), 0, "{again}");
    assert!(again.contains("`screen`"), "where it can be read again: {again}");
    assert!(again.chars().count() + 300 < why.chars().count(), "{again}");
}

/// The guide is one answer: the window's layout, every tool, the
/// panels, how a step names a place and how the usual things are done
/// by hand, the thread among them. Its topics are for what's rarely
/// needed; the ones it had are still answered.
#[test]
fn the_guide_is_one_answer() {
    let mut harness = harness();
    let whole = guided(&mut harness, None);
    for has in [
        "Satin Column",
        "Eye Generator",
        "behind",
        "Thread color",
        "Transform",
        "{\"mm\": [x, y]}",
        "{\"layer\": its name}",
        "{\"thread\": \"#",
        "View › Zoom to Fit",
        "Escape",
    ] {
        assert!(whole.contains(has), "the guide doesn't say {has}:\n{whole}");
    }
    // (What's left to ask for: every command, and what's on the screen.)
    assert!(whole.contains("`menus`") && whole.contains("`screen`"), "{whole}");
    // (`screen` has the bar under the cloth too, and where its sliders stand.)
    assert!(
        whole.contains("the bar under the cloth with where each slider stands"),
        "the guide doesn't say what `screen` has of the bar under the cloth:\n{whole}"
    );
    // (What the Transform panel's X and Y are of, and from where: a real
    // teacher took X for the left edge, and put a roof a house's
    // width to the left of it.)
    assert!(
        whole.contains("X and Y, its middle's, in mm from the hoop's middle as a spot's `mm` is"),
        "the guide doesn't say what the Transform panel's X and Y are of:\n{whole}"
    );
    for topic in ["`tools`", "`panels`", "`places`", "`by_hand`"] {
        assert!(!whole.contains(topic), "the guide sends to {topic}:\n{whole}");
    }
    assert!(whole.chars().count() < 12_000, "{} letters", whole.chars().count());
    for topic in ["tools", "menus", "panels", "places", "by_hand", "screen"] {
        assert!(!guided(&mut harness, Some(topic)).is_empty());
    }
}

/// The guide says how to draw well, shortly: an exact shape with its
/// own tool, any other outline point by point (Curvature where it
/// curves, with how many points a curve needs; the Pen where its sides
/// are straight), parts side by side, an outline made from the shape
/// with the Border tool. The tools that draw by one drag of the hand
/// are for a lesson about drawing freehand: the guide no longer offers
/// them as a usual way to draw a line. (The user's trial of 2026-12-21:
/// a beach ball traced with Fill stitch and Running stitch through
/// some twenty places each, over a white fill.)
#[test]
fn the_guide_says_how_to_draw_well() {
    let mut harness = harness();
    let whole = guided(&mut harness, None);
    for has in [
        "an exact shape with its own tool",
        "Any other outline is drawn point by point",
        "Curvature",
        "a second click on a point just placed",
        "a click on the first point closes it",
        "every 30° to 45°",
        "five for a half circle",
        "Pen only where every side is straight",
        "side by side",
        "twice as dense",
        "{\"tool\": \"Border\"}",
        "Never trace a shape's edge by hand",
        "Blob Brush",
        "only for a lesson about drawing freehand",
    ] {
        assert!(whole.contains(has), "the guide doesn't say: {has}\n{whole}");
    }
    for had in ["Draw a line by hand (", "draws an outline by hand"] {
        assert!(!whole.contains(had), "the guide still says: {had}");
    }
    assert!(whole.chars().count() < 12_000, "{} letters", whole.chars().count());
}

/// What a real teacher got wrong for want of a word in the guide (the
/// trials of 2026-12-21, Claude Code as the Agent panel starts it):
/// a beach ball's slices drawn with the Pen, their round edge three
/// straight pieces, over a white circle laid under them all; a flower
/// dragged from its middle to the right, which makes the generator's
/// small one of a click, under "the size follows the drag"; a star's
/// number of points said to be set in the bar under the cloth, with the
/// Select tool in hand, where that bar has it only with the Star tool;
/// and a name clicked "where it begins", 12 mm left of where it was
/// wanted, the words being set about the click. The guide says each.
#[test]
fn the_guide_says_what_a_real_teacher_got_wrong_for_want_of_it() {
    let mut harness = harness();
    let whole = guided(&mut harness, None);
    for has in [
        // An outline with a curve and straight sides is Curvature's.
        "Where any of it curves, Curvature",
        "two corners with no point between them are joined by a straight side",
        // (And the second round of the ball: slices side by side with
        // Curvature, their tip clicked once and so left round, the
        // straight sides bent into a pinwheel.)
        "the first point too, clicked twice before the next",
        "the click that closes the outline doesn't make it one",
        "A round edge is never made of the Pen's straight pieces",
        // No ground laid under parts that cover it.
        "No shape is laid under parts that cover it",
        "Only a small detail",
        // A generator's drag.
        "Flower Generator: a flower drawn out by a drag from corner to corner of its box",
        "Eye Generator: an eye drawn out by a drag from corner to corner of its box",
        "a click makes a small one",
        // What a tool's bar sets, and when it's there.
        // (Told only that the bar has a star's points, the teacher of
        // the second round set them where they were five already: a
        // click on the slider made them 16, and three lessons more went
        // on getting back to five, a slider's place being a little off
        // the number it was meant for.)
        "\"Sides\" (3 to 20; a polygon comes with 6)",
        "\"Points\" (3 to 30; a star comes with 5)",
        "\"Inner radius\"",
        "only while that tool is in hand",
        "Leave them where the usual is wanted",
        "the share of the slider's range",
        "A click on a slider sets it to where it's clicked",
        // Where words are set.
        "centred on the click",
    ] {
        assert!(whole.contains(has), "the guide doesn't say: {has}\n{whole}");
    }
    assert!(!whole.contains("Pen where its sides are straight"), "{whole}");
    assert!(whole.chars().count() < 12_000, "{} letters", whole.chars().count());
}

/// The steps that are given with more to come are answered at once,
/// and in words that don't send an agent to watch them play.
#[test]
fn steps_with_more_to_come_are_answered_without_a_word_of_watching() {
    let mut harness = harness();
    let call = teach(&mut harness, json!({"more": true, "steps": [square_in("Red", -10)]}));
    let told = answered(&mut harness, &call, 4.0).expect("taken");
    assert!(told.starts_with("Taken: step 1"), "{told}");
    assert!(told.contains("Don't watch them"), "{told}");
    assert!(!told.contains("`screen`"), "{told}");
    let call = teach(&mut harness, json!({"steps": [square_in("Green", 20)]}));
    let told = answered(&mut harness, &call, 240.0).expect("shown");
    assert!(!told.contains("`screen`"), "{told}");
}
