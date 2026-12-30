//! Teaching Mode: a lesson handed to the app as the `teach` tool hands
//! it, and played in the app's own window by the teacher's pointer.
//!
//! Every lesson is handed over through [`App::teach`], the seam the
//! server's own call comes through: no server listens, no agent runs.
//! Time is the harness's: each frame is as long as the harness says,
//! and the lesson's clock is counted from it, never from the real one.

use broidy_desktop::app::{App, Command, MenuBar};
use broidy_desktop::clipboard::Clipboard;
use broidy_desktop::panels::Panel;
use broidy_desktop::settings::Settings;
use broidy_desktop::teacher::{self, State};
use broidy_desktop::tools::Tool;
use broidy_engine::geom::pt;
use broidy_engine::model::Stitch;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::mpsc::Receiver;

/// A frame of the harness, seconds.
const FRAME: f32 = 0.05;

type Answer = Receiver<Result<String, String>>;

fn harness_with<'a>(theme: egui::Theme, menu_bar: MenuBar, settings: Settings) -> Harness<'a, App> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1180.0, 760.0))
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_step_dt(FRAME)
        .wgpu()
        .build_eframe(move |created| {
            let mut app = App::new(&created.egui_ctx, settings, menu_bar);
            // (Never the clipboard of whoever runs the tests, and never
            // a dialog of the system's: a file asked for is none.)
            app.clipboard = Clipboard::Handed(None);
            app.import_file = |_| None;
            // (These are the tests of a lesson played in the window:
            // none is rehearsed out of sight first. The rehearsal has
            // its own, in rehearsal.rs.)
            app.rehearsal.on = false;
            app.run(Command::New, &created.egui_ctx);
            app
        });
    harness.run_steps(3);
    harness
}

fn harness<'a>() -> Harness<'a, App> {
    harness_with(egui::Theme::Light, MenuBar::InWindow, Settings::default())
}

/// A harness whose lessons play eight times as fast.
fn quick<'a>() -> Harness<'a, App> {
    let mut settings = Settings::default();
    settings.lesson_speed = 8.0;
    harness_with(egui::Theme::Light, MenuBar::InWindow, settings)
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
/// the harness's time.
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

/// Draws frames until the lesson is in a state.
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

/// A square drawn by a lesson: 20 mm, in the middle of the hoop.
fn square() -> Value {
    json!({"say": "Draw a square.", "do": [
        {"tool": "Rectangle"},
        {"drag": {"from": {"mm": [-10, -10]}, "to": {"mm": [10, 10]}}},
    ]})
}

/// The first object picked with the arrow, by a click on it.
fn pick() -> Value {
    json!({"say": "Pick it.", "do": [{"key": "Escape"}, {"tool": "Select"}, {"click": {"object": 0}}]})
}

fn bounds(harness: &mut Harness<'_, App>, object: usize) -> [f64; 4] {
    let design = &app(harness).document().design;
    let bounds = design.objects[object].bounds();
    [bounds.min.x, bounds.min.y, bounds.max.x, bounds.max.y]
}

fn near(a: [f64; 4], b: [f64; 4], within: f64) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= within)
}

// --- each kind of action, on the real controls ---------------------------------

/// A tool is taken by the teacher's pointer pressing its button in the
/// tools' bar; the call is held until the lesson is over, and answered
/// with what was shown.
#[test]
fn a_tool_is_taken_by_pressing_its_button() {
    let mut harness = quick();
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
    let call = teach(
        &mut harness,
        json!({"title": "Fill", "steps": [{"say": "Take the Fill tool.", "do": [{"tool": "Fill"}]}]}),
    );
    // Held while it plays, the window the teacher's.
    let early = call.try_recv();
    assert!(early.is_err(), "{early:?}");
    let standing = app(&mut harness).lesson().expect("a lesson");
    assert_eq!((standing.step, standing.steps, standing.state), (1, 1, State::Showing));
    let said = answered(&mut harness, &call, 60.0).expect("shown");
    assert!(said.contains("1 step") && said.contains("shown"), "{said}");
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Fill);
    // The pointer is where it pressed: on the tool's button.
    let button = harness.get_by_label("Fill stitch").rect();
    let standing = app(&mut harness).lesson().expect("still open");
    assert_eq!(standing.state, State::Done);
    assert!(
        button.contains(standing.pointer),
        "{:?} not in {button:?}",
        standing.pointer
    );
    assert!(!standing.acting);
}

/// A tool behind another's button is taken from what the button offers:
/// the button pressed with the other button, then the tool's row.
#[test]
fn a_tool_behind_another_is_taken_from_what_its_button_offers() {
    let mut harness = quick();
    shown(
        &mut harness,
        json!({"steps": [{"say": "Take the Star tool.", "do": [{"tool": "star"}]}]}),
    );
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Star);
    // And one behind Shapes' Smart Objects, which no row offers at once.
    shown(
        &mut harness,
        json!({"steps": [{"say": "Take the Eye Generator.", "do": [{"tool": "Eye Generator"}]}]}),
    );
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Eye);
}

/// What the teacher pressed stays outlined for the rest of its step
/// while it's there, and the outline goes with it: a button of the
/// tools' bar keeps its own, a row of a list that has closed has none
/// where it was.
#[test]
fn the_outline_goes_with_what_it_was_round() {
    let keys = || json!([{"key": "Escape"}, {"key": "Escape"}, {"key": "Escape"}]);
    let lesson = |tool: &str| {
        let mut actions = vec![json!({"tool": tool})];
        actions.extend(keys().as_array().expect("keys").iter().cloned());
        json!({"steps": [{"say": "Take it.", "do": actions}]})
    };
    // A button stays: outlined from the press to the step's end.
    let mut harness = harness();
    let call = teach(&mut harness, lesson("Fill"));
    let mut seen = 0;
    while call.try_recv().is_err() {
        harness.step();
        let standing = app(&mut harness).lesson().expect("a lesson");
        if app(&mut harness).tools.in_hand() == Tool::Fill && standing.state == State::Showing {
            // (The tools' bar's, left of the tool's name on the lesson's bar.)
            let named = harness.query_all_by_label("Fill stitch").map(|node| node.rect());
            let button = named.min_by(|a, b| a.left().total_cmp(&b.left())).expect("the button");
            let outlined = standing.outlined.expect("the button outlined");
            assert!(outlined.expand(1.0).contains_rect(button) && button.expand(1.0).contains_rect(outlined));
            seen += 1;
        }
        assert!(seen < 2000);
    }
    assert!(seen > 10, "{seen}");
    // A row of the list behind Shapes' button goes with the list.
    let mut harness = self::harness();
    let call = teach(&mut harness, lesson("star"));
    let (mut closed, mut seen) = (0, 0);
    while call.try_recv().is_err() {
        harness.step();
        let standing = app(&mut harness).lesson().expect("a lesson");
        if app(&mut harness).tools.in_hand() != Tool::Star || standing.state != State::Showing {
            continue;
        }
        // (The list, by a row of it that's nowhere else.)
        closed = if harness.query_all_by_label("Polygon").count() == 0 {
            closed + 1
        } else {
            0
        };
        if closed > 3 {
            assert_eq!(standing.outlined, None, "outlined where the row was");
            seen += 1;
        }
        assert!(seen < 2000);
    }
    assert!(seen > 10, "{seen}");
}

/// A shape is drawn out on the cloth by a drag between two places given
/// in millimetres, landing where they say; it's a change of the
/// person's own, which Undo takes back.
#[test]
fn a_shape_is_drawn_on_the_cloth_where_the_lesson_says() {
    let mut harness = quick();
    let said = shown(&mut harness, json!({"steps": [square()]}));
    assert!(said.contains("1 step"), "{said}");
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    let drawn = bounds(&mut harness, 0);
    assert!(near(drawn, [-10.0, -10.0, 10.0, 10.0], 0.05), "{drawn:?}");
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).document().design.objects.len(), 0);
}

/// What the teacher moves lands where its step says: it isn't taken
/// into line with the objects it comes near, as what a hand moves is.
#[test]
fn what_the_teacher_moves_lands_where_its_step_says() {
    let mut harness = quick();
    shown(
        &mut harness,
        json!({"steps": [
            {"say": "Two squares.", "do": [
                {"tool": "Rectangle"},
                {"drag": {"from": {"mm": [-30, -10]}, "to": {"mm": [-10, 10]}}},
                {"drag": {"from": {"mm": [10, 12]}, "to": {"mm": [30, 32]}}},
            ]},
            {"say": "Move the second up, nearly beside the first.", "do": [
                {"key": "Escape"},
                {"tool": "Select"},
                {"drag": {"from": {"object": 1, "at": [0.5, 0.5]}, "to": {"mm": [20, 0.4]}}},
            ]},
        ]}),
    );
    // Its middle 0.4 mm down from the first's: a hand's would have been
    // taken into line with it there.
    let moved = bounds(&mut harness, 1);
    assert!(near(moved, [10.0, -9.6, 30.0, 10.4], 0.08), "{moved:?}");
}

/// A slider is dragged along its rail: pressed where it's asked for
/// and taken, with the button held, to how far along it the step
/// says, the setting following the pointer on the way.
#[test]
fn a_slider_is_dragged_along_its_rail() {
    let mut harness = quick();
    shown(&mut harness, json!({"steps": [square(), pick()]}));
    let angle = |harness: &mut Harness<'_, App>| match &app(harness).document().design.objects[0].stitch {
        Stitch::Fill(fill) => fill.angle,
        other => panic!("not a fill: {other:?}"),
    };
    let slider = json!({"label": "Angle", "panel": "Stitch", "kind": "slider"});
    let mut end = slider.clone();
    end["at"] = json!([1.0, 0.5]);
    let call = teach(
        &mut harness,
        json!({"steps": [{"say": "Turn the rows upright.", "do": [{"drag": {"from": slider, "to": end}}]}]}),
    );
    // On the way: the button held, the rows part of the way round.
    let mut between = false;
    let said = loop {
        harness.step();
        let now = angle(&mut harness);
        let pressing = app(&mut harness).lesson().is_some_and(|lesson| lesson.pressing);
        between |= pressing && now > 5.0 && now < 85.0;
        if let Ok(said) = call.try_recv() {
            break said;
        }
    };
    assert!(said.is_ok(), "{said:?}");
    assert!(
        between,
        "the slider wasn't dragged: its setting was never part of the way"
    );
    assert_eq!(angle(&mut harness), 90.0);
    // One change of the person's own, which Undo takes back.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert!(angle(&mut harness).abs() < 85.0);
}

/// An object is picked by a click on it, by its name; a field of a
/// panel is clicked and typed into; a line is drawn by hand through the
/// places a drag is given.
#[test]
fn an_object_is_clicked_a_field_typed_into_and_a_line_drawn_by_hand() {
    let mut harness = quick();
    shown(&mut harness, json!({"steps": [square()]}));
    let name = app(&mut harness).document().design.objects[0].name.clone();
    let said = shown(
        &mut harness,
        json!({"steps": [
            {"say": "Pick the square.", "do": [
                {"key": "Escape"},
                {"tool": "Select"},
                {"click": {"object": name}, "tip": "A click picks it."},
            ]},
            {"say": "Make it 30 mm wide.", "do": [
                {"click": {"label": "Width", "panel": "Transform", "kind": "field"}},
                {"type": "30"},
            ]},
        ]}),
    );
    assert!(said.contains("2 steps"), "{said}");
    assert_eq!(app(&mut harness).document().selection().len(), 1);
    // (The panel's width is the sewn design's, its stitches counted:
    // a little over the outline's.)
    let screen = guided(&mut harness, Some("screen"));
    assert!(screen.contains("Width (field: 30 mm)"), "{screen}");
    let drawn = bounds(&mut harness, 0);
    assert!((29.0..30.05).contains(&(drawn[2] - drawn[0])), "{drawn:?}");

    shown(
        &mut harness,
        json!({"steps": [{"say": "Draw a line by hand.", "do": [
            {"key": "Escape"},
            {"tool": "Brush"},
            {"drag": {"from": {"mm": [-30, 30]}, "via": [{"mm": [-20, 34]}, {"mm": [-10, 30]}], "to": {"mm": [0, 34]}}},
        ]}]}),
    );
    assert_eq!(app(&mut harness).document().design.objects.len(), 2);
    let line = bounds(&mut harness, 1);
    assert!(line[0] < -27.0 && line[2] > -3.0, "{line:?}");
}

/// A menu's command is chosen by opening the menus along its path; a
/// command's keys run it; a zoom draws the view in on a spot.
#[test]
fn a_menu_command_is_chosen_and_keys_run_a_command() {
    let mut harness = quick();
    shown(&mut harness, json!({"steps": [square()]}));
    let before = app(&mut harness).zoom_percent();
    shown(
        &mut harness,
        json!({"steps": [{"say": "Look closer.", "do": [{"zoom": {"mm": [0, 0], "across_mm": 30}}]}]}),
    );
    let close = app(&mut harness).zoom_percent();
    assert!(close > before, "{before} then {close}");
    let grid = app(&mut harness).grid_shown();
    shown(
        &mut harness,
        json!({"steps": [
            {"say": "Show the grid.", "do": [{"menu": "View › Grid"}]},
            {"say": "Take the square back.", "do": [{"key": "Cmd+Z"}]},
        ]}),
    );
    assert!(
        grid.is_some() && app(&mut harness).grid_shown() == grid.map(|shown| !shown),
        "{grid:?}"
    );
    assert_eq!(app(&mut harness).document().design.objects.len(), 0);
}

/// A panel that's closed, or folded to its head, is brought into view
/// by the teacher before a control in it is pressed: no step says so.
#[test]
fn a_panel_out_of_sight_is_brought_into_view_on_the_way() {
    let mut harness = quick();
    shown(&mut harness, json!({"steps": [square(), pick()]}));
    let ctx = harness.ctx.clone();
    if app(&mut harness).panel_shown(Panel::Transform) {
        app(&mut harness).run(Command::Panel(Panel::Transform), &ctx);
    }
    harness.run_steps(2);
    assert!(!app(&mut harness).panel_shown(Panel::Transform));
    shown(
        &mut harness,
        json!({"steps": [{"say": "Make it 24 mm wide.", "do": [
            {"click": {"label": "Width", "panel": "Transform", "kind": "field"}},
            {"type": "24"},
        ]}]}),
    );
    assert!(app(&mut harness).panel_shown(Panel::Transform));
    let screen = guided(&mut harness, Some("screen"));
    assert!(screen.contains("Width (field: 24 mm)"), "{screen}");
    // Folded: its arrow is pressed.
    app(&mut harness).settings.collapses(Panel::Transform.name(), true);
    harness.run_steps(2);
    shown(
        &mut harness,
        json!({"steps": [{"say": "The Transform panel.", "do": [{"panel": "Transform"}]}]}),
    );
    assert!(!app(&mut harness).settings.is_collapsed(Panel::Transform.name()));
}

// --- the pointer, by the lesson's clock ----------------------------------------------

/// The pointer takes as long to cross to a place as the distance says,
/// off slowly and slowing onto it, bowed a little to one side; at twice
/// the speed, half as long.
#[test]
fn the_pointer_moves_by_the_lessons_clock() {
    for speed in [1.0_f32, 2.0] {
        let mut settings = Settings::default();
        settings.lesson_speed = speed;
        let mut harness = harness_with(egui::Theme::Light, MenuBar::InWindow, settings);
        let call = teach(
            &mut harness,
            json!({"steps": [{"say": "Here.", "do": [{"point": {"mm": [30, 20]}}]}]}),
        );
        let from = app(&mut harness).lesson().expect("a lesson").pointer;
        let to = app(&mut harness).on_screen(pt(30.0, 20.0));
        let far = from.distance(to);
        assert!(far > 100.0, "{far}");
        // It reads the sentence first: 0.35 s and 0.02 a letter.
        let mut waited = 0;
        while app(&mut harness).lesson().expect("a lesson").pointer == from {
            harness.step();
            waited += 1;
            assert!(waited < 200);
        }
        let read = (0.35 + 0.02 * 5.0) / speed;
        assert!(
            (waited as f32 * FRAME - read).abs() <= 3.0 * FRAME,
            "{waited} frames for {read} s"
        );
        // Then it's on its way for as long as the distance says.
        let (mut frames, mut path) = (1, vec![app(&mut harness).lesson().expect("a lesson").pointer]);
        while path.last().is_some_and(|at| at.distance(to) > 0.5) {
            harness.step();
            frames += 1;
            path.push(app(&mut harness).lesson().expect("a lesson").pointer);
            assert!(frames < 400);
        }
        let takes = teacher::travel(far) / speed;
        assert!(
            (frames as f32 * FRAME - takes).abs() <= 3.0 * FRAME,
            "{frames} frames for {takes} s"
        );
        // Half way at half the time, and under a tenth of the way in
        // the first tenth of it.
        let along = |at: egui::Pos2| (at - from).dot(to - from) / (far * far);
        let half = along(path[path.len() / 2]);
        assert!((half - 0.5).abs() < 0.12, "{half}");
        assert!(along(path[path.len() / 10]) < 0.1);
        // Bowed: off the straight line by the smaller of 11% and 46.
        let off = |at: egui::Pos2| {
            let way = (to - from) / far;
            ((at - from).x * way.y - (at - from).y * way.x).abs()
        };
        let bow = (path.iter().copied().map(off)).fold(0.0, f32::max);
        let wanted = (0.11 * far).min(46.0);
        assert!((bow - wanted).abs() < 0.2 * wanted + 2.0, "{bow} for {wanted}");
        answered(&mut harness, &call, 30.0).expect("shown");
    }
}

// --- the bar ----------------------------------------------------------------------

fn three_steps() -> Value {
    json!({"title": "Three", "steps": [
        square(),
        {"say": "Take the arrow.", "do": [{"key": "Escape"}, {"tool": "Select"}]},
        {"say": "Take the Fill tool.", "do": [{"tool": "Fill"}]},
    ]})
}

/// The bar says which step it is and what it says; Pause has the lesson
/// wait, Next Step shows one step and waits again, Previous Step takes
/// back what the last did, Replay starts again, and the speed goes
/// round its seven and is remembered.
#[test]
fn the_bar_pauses_steps_goes_back_and_plays_again() {
    let mut harness = quick();
    let call = teach(&mut harness, three_steps());
    harness.run_steps(2);
    harness.get_by_label("Step 1 of 3");
    harness.get_by_label("Draw a square.");
    // Paused in the middle of the step, it stays where it is.
    harness.get_by_label("Pause Lesson").click();
    until(&mut harness, State::Paused, 2.0);
    let paused = app(&mut harness).lesson().expect("a lesson");
    assert_eq!((paused.step, paused.state), (1, State::Paused));
    harness.run_steps(40);
    let still = app(&mut harness).lesson().expect("a lesson");
    assert_eq!((still.pointer, still.state), (paused.pointer, State::Paused));
    assert_eq!(app(&mut harness).document().design.objects.len(), 0);
    // The call is answered once the person takes it a step at a time.
    harness.get_by_label("Next Step").click();
    let said = answered(&mut harness, &call, 60.0).expect("stepping isn't an error");
    assert!(said.contains("a step at a time") && said.contains("of 3"), "{said}");
    // Next in the middle of a step finishes it and shows the one after,
    // then it waits.
    until(&mut harness, State::Waiting, 60.0);
    let waiting = app(&mut harness).lesson().expect("a lesson");
    assert_eq!(waiting.step, 2);
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
    assert!(!waiting.acting);
    // Previous Step takes back what the step did, the tool with it.
    harness.get_by_label("Previous Step").click();
    harness.run_steps(1);
    until(&mut harness, State::Waiting, 2.0);
    let back = app(&mut harness).lesson().expect("a lesson");
    assert_eq!((back.step, back.state), (1, State::Waiting));
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Rectangle);
    harness.get_by_label("Previous Step").click();
    harness.run_steps(1);
    until(&mut harness, State::Waiting, 2.0);
    assert_eq!(app(&mut harness).document().design.objects.len(), 0);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
    assert_eq!(app(&mut harness).lesson().expect("a lesson").step, 0);
    // Play goes through to the end.
    harness.get_by_label("Play Lesson").click();
    until(&mut harness, State::Done, 120.0);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Fill);
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    harness.get_by_label("That's the whole lesson.");
    // Play it again, from the start.
    harness.get_by_label("Play it again").click();
    let mut emptied = false;
    for _ in 0..8 {
        harness.step();
        emptied |= app(&mut harness).document().design.objects.is_empty();
    }
    assert!(
        emptied,
        "what the lesson drew wasn't taken back before it was played again"
    );
    until(&mut harness, State::Done, 120.0);
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    // The speed: the next of its seven, round again, and remembered.
    assert_eq!(app(&mut harness).settings.lesson_speed, 8.0);
    harness.get_by_label("Lesson speed: 8×").click();
    harness.run_steps(2);
    assert_eq!(app(&mut harness).settings.lesson_speed, 0.5);
    harness.get_by_label("Lesson speed: 0.5×").click();
    harness.run_steps(2);
    assert_eq!(app(&mut harness).settings.lesson_speed, 0.75);
    // End closes it: the design stays as the lesson left it.
    harness.get_by_label("End").click();
    harness.run_steps(3);
    assert!(app(&mut harness).lesson().is_none());
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    assert!(harness.query_by_label("Step 3 of 3").is_none());
}

/// End puts back the tool the person held and the panels as they had
/// them, and tells the agent; Escape closes the lesson while the
/// teacher has the window; the bar folds into the corner and opens
/// again, End working from there.
#[test]
fn end_gives_the_window_back_and_escape_closes_the_lesson() {
    let mut harness = quick();
    app(&mut harness).tools.take(Tool::Pen);
    let shown_before = app(&mut harness).panels_shown();
    let call = teach(&mut harness, three_steps());
    harness.run_steps(12);
    harness.get_by_label("Collapse the Lesson Bar").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Pause Lesson").is_none());
    harness.get_by_label("Step 1 of 3");
    assert!(app(&mut harness).lesson().expect("a lesson").collapsed);
    harness.get_by_label("Expand the Lesson Bar").click();
    harness.run_steps(3);
    harness.get_by_label("Pause Lesson");
    harness.get_by_label("Collapse the Lesson Bar").click();
    harness.run_steps(3);
    harness.get_by_label("End").click();
    let said = answered(&mut harness, &call, 10.0).expect("ended isn't an error");
    assert!(said.contains("ended") && said.contains("of 3"), "{said}");
    assert!(app(&mut harness).lesson().is_none());
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Pen);
    assert_eq!(app(&mut harness).panels_shown(), shown_before);

    // Escape, while the teacher has the window.
    let call = teach(&mut harness, three_steps());
    harness.run_steps(6);
    assert!(app(&mut harness).lesson().expect("a lesson").acting);
    harness.key_press(egui::Key::Escape);
    let said = answered(&mut harness, &call, 10.0).expect("closed isn't an error");
    assert!(said.contains("closed") && said.contains("of 3"), "{said}");
    assert!(app(&mut harness).lesson().is_none());
}

// --- whose the window is ---------------------------------------------------------

/// While the teacher has the window, the person's keys and presses go
/// nowhere: a tool's key takes no tool, a press on the cloth draws
/// nothing. Between steps taken by hand the window is theirs.
#[test]
fn the_persons_input_is_set_aside_while_the_teacher_has_the_window() {
    let mut harness = harness();
    let call = teach(
        &mut harness,
        json!({"steps": [
            {"say": "Take the arrow, and look at it for a long while before anything else is done.", "do": [{"tool": "Select"}]},
            {"say": "Take the Fill tool.", "do": [{"tool": "Fill"}]},
            {"say": "Take the Hand.", "do": [{"tool": "Hand"}]},
        ]}),
    );
    assert!(app(&mut harness).lesson().expect("a lesson").acting);
    harness.key_press(egui::Key::P);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
    let middle = app(&mut harness).cloth_room().center();
    harness.hover_at(middle);
    harness.drag_at(middle);
    harness.run_steps(1);
    harness.drop_at(middle + egui::vec2(60.0, 40.0));
    harness.run_steps(2);
    assert_eq!(app(&mut harness).document().design.objects.len(), 0);
    // A press on the bar is theirs.
    harness.get_by_label("Pause Lesson").click();
    until(&mut harness, State::Paused, 2.0);
    assert_eq!(app(&mut harness).lesson().expect("a lesson").state, State::Paused);
    harness.get_by_label("Next Step").click();
    answered(&mut harness, &call, 30.0).expect("stepping");
    until(&mut harness, State::Waiting, 60.0);
    // Waiting between steps, the window is theirs again.
    assert!(!app(&mut harness).lesson().expect("a lesson").acting);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Fill);
    harness.key_press(egui::Key::P);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Pen);
}

// --- what can't be shown ---------------------------------------------------------

/// A control that isn't on the screen stops the lesson at its step: the
/// agent is told which step and why, with what is there; what the step
/// had done is taken back; the steps given next go on from that step,
/// counted on.
#[test]
fn a_step_that_cant_be_shown_stops_the_lesson_and_is_given_again() {
    let mut harness = quick();
    let why = stopped(
        &mut harness,
        json!({"steps": [
            square(),
            {"say": "Press what isn't there.", "do": [
                {"tool": "Fill"},
                {"click": {"label": "Embiggen", "panel": "Transform"}},
            ]},
            {"say": "Never shown.", "do": [{"tool": "Pen"}]},
        ]}),
    );
    assert!(why.contains("Step 2") && why.contains("Embiggen"), "{why}");
    assert!(why.contains("Transform") && why.contains("step 2 on"), "{why}");
    let standing = app(&mut harness).lesson().expect("still open");
    assert_eq!((standing.step, standing.steps, standing.state), (2, 3, State::Stopped));
    assert!(!standing.acting);
    // The step before is done; what this one did is taken back.
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Rectangle);
    harness.run_steps(2);
    harness.get_by_label("The teacher couldn't show this step.");
    keep(&mut harness, "teaching-stopped");
    // Given again from that step on: the lesson goes on, counted on.
    let said = shown(
        &mut harness,
        json!({"steps": [{"say": "Take the Fill tool.", "do": [{"tool": "Fill"}]}]}),
    );
    assert!(said.contains("2 steps"), "{said}");
    let standing = app(&mut harness).lesson().expect("still open");
    assert_eq!((standing.step, standing.steps, standing.state), (2, 2, State::Done));
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Fill);
}

/// What's under a window that's open isn't pressed through it: the
/// step stops, naming what's over it.
#[test]
fn whats_under_an_open_window_isnt_pressed_through_it() {
    let mut harness = quick();
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Settings, &ctx);
    harness.run_steps(3);
    let why = stopped(
        &mut harness,
        json!({"steps": [{"say": "Take the Fill tool.", "do": [{"tool": "Fill"}]}]}),
    );
    assert!(
        why.contains("Step 1") && why.contains("window") && why.contains("Escape"),
        "{why}"
    );
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
}

/// An object named in a later step that isn't there when its step
/// comes stops the lesson with the names there are.
#[test]
fn an_object_that_isnt_there_when_its_step_comes_stops_the_lesson() {
    let mut harness = quick();
    let why = stopped(
        &mut harness,
        json!({"steps": [
            square(),
            {"say": "Pick it.", "do": [{"key": "Escape"}, {"tool": "Select"}, {"click": {"object": "Rosebud"}}]},
        ]}),
    );
    let name = app(&mut harness).document().design.objects[0].name.clone();
    assert!(
        why.contains("Step 2, action 3") && why.contains("Rosebud") && why.contains(&name),
        "{why}"
    );
}

// --- a lesson in parts, and another ------------------------------------------------

/// With `more` the call is answered at once and the steps given next
/// join the lesson; a lesson holds fifty steps; a call that isn't its
/// continuation is a new lesson; `stop` closes it.
#[test]
fn a_lesson_is_given_in_parts_and_another_is_a_new_one() {
    let mut harness = quick();
    let call = teach(
        &mut harness,
        json!({"more": true, "steps": [{"say": "Take the Fill tool.", "do": [{"tool": "Fill"}]}]}),
    );
    let said = call.try_recv().expect("answered at once").expect("taken");
    assert!(said.contains("step 1") && said.contains("`more`"), "{said}");
    harness.run_steps(2);
    harness.get_by_label("Step 1 of 1, more to come");
    let call = teach(
        &mut harness,
        json!({"steps": [{"say": "Take the Pen.", "do": [{"tool": "Pen"}]}]}),
    );
    let standing = app(&mut harness).lesson().expect("a lesson");
    assert_eq!(standing.steps, 2);
    let said = answered(&mut harness, &call, 60.0).expect("shown");
    assert!(said.contains("2 steps"), "{said}");
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Pen);

    // No more than fifty, however many calls.
    let step = json!({"say": "Look.", "do": []});
    let call = teach(&mut harness, json!({"more": true, "steps": vec![step.clone(); 40]}));
    call.try_recv().expect("at once").expect("taken");
    let call = teach(&mut harness, json!({"steps": vec![step.clone(); 12]}));
    let why = call.try_recv().expect("at once").expect_err("too many");
    assert!(why.contains("10 more") && why.contains("50"), "{why}");
    assert_eq!(app(&mut harness).lesson().expect("a lesson").steps, 40);

    // Stopped by the agent.
    let call = teach(&mut harness, json!({"stop": true}));
    let said = call.try_recv().expect("at once").expect("stopped");
    assert!(said.contains("closed"), "{said}");
    assert!(app(&mut harness).lesson().is_none());
    let call = teach(&mut harness, json!({"stop": true}));
    assert!(
        call.try_recv()
            .expect("at once")
            .expect("nothing to stop")
            .contains("no lesson")
    );

    // A lesson given while another is done is a new one, from step 1.
    shown(
        &mut harness,
        json!({"steps": [{"say": "One.", "do": [{"tool": "Fill"}]}]}),
    );
    shown(
        &mut harness,
        json!({"steps": [{"say": "Two.", "do": [{"tool": "Pen"}]}]}),
    );
    let standing = app(&mut harness).lesson().expect("a lesson");
    assert_eq!((standing.step, standing.steps), (1, 1));
    harness.run_steps(2);
    harness.get_by_label("Step 1 of 1");
}

/// A step that fails after a `more` call was answered is told to the
/// next call, whose steps aren't taken.
#[test]
fn a_failure_after_an_answered_call_is_told_to_the_next() {
    let mut harness = quick();
    let call = teach(
        &mut harness,
        json!({"more": true, "steps": [{"say": "Press what isn't there.", "do": [{"click": "Embiggen"}]}]}),
    );
    call.try_recv().expect("at once").expect("taken");
    until(&mut harness, State::Stopped, 60.0);
    let call = teach(
        &mut harness,
        json!({"more": true, "steps": [{"say": "Take the Pen.", "do": [{"tool": "Pen"}]}]}),
    );
    let why = call.try_recv().expect("at once").expect_err("told of the failure");
    assert!(
        why.contains("Embiggen") && why.contains("weren't taken") && why.contains("step 1 on"),
        "{why}"
    );
    assert_eq!(app(&mut harness).lesson().expect("a lesson").steps, 1);
}

// --- tabs ---------------------------------------------------------------------------

/// A lesson is its design's: gone to another tab, it waits there out of
/// sight and its agent is told; back on its tab the bar is there again;
/// its tab closed, it's over.
#[test]
fn a_lesson_belongs_to_the_design_it_was_given_in() {
    let mut harness = harness();
    let ctx = harness.ctx.clone();
    let call = teach(&mut harness, three_steps());
    harness.run_steps(4);
    // (New, from the system's menus: asked for between two drawings of
    // the window. The step is taken back first, then it's theirs.)
    app(&mut harness).run(Command::New, &ctx);
    assert_eq!(app(&mut harness).tab_names().len(), 1);
    let said = answered(&mut harness, &call, 10.0).expect("not an error");
    assert!(said.contains("another design"), "{said}");
    assert_eq!(app(&mut harness).tab_names().len(), 2);
    harness.run_steps(3);
    assert!(harness.query_by_label("Pause Lesson").is_none());
    let design = app(&mut harness).document().design.objects.len();
    harness.run_steps(60);
    assert_eq!(app(&mut harness).document().design.objects.len(), design);
    // Back on its tab.
    app(&mut harness).show_tab(0);
    harness.run_steps(3);
    harness.get_by_label("Play Lesson");
    assert_eq!(app(&mut harness).lesson().expect("kept").state, State::Waiting);
    // Its tab closed.
    let call = teach(
        &mut harness,
        json!({"steps": [{"say": "A long look at nothing at all, for a while.", "do": []}]}),
    );
    harness.run_steps(2);
    app(&mut harness).close_tab(0);
    let said = answered(&mut harness, &call, 10.0).expect("not an error");
    assert!(said.contains("was closed"), "{said}");
    assert!(app(&mut harness).lesson().is_none());
}

// --- never outside the design ------------------------------------------------------

/// A lesson reaches nothing outside the design by pressing its control
/// either: each of the window's ways out is refused where it stands,
/// and nothing of it is opened, written or sent.
#[test]
fn a_lesson_presses_nothing_that_reaches_outside_the_design() {
    let mut harness = quick();
    shown(&mut harness, json!({"steps": [square()]}));
    let was = app(&mut harness).tab_names();
    for control in [
        "Designs",
        "Save",
        "Export",
        "Send to Machine",
        "Gallery",
        "MCP Server: Stopped",
        "Agent",
        "Settings",
    ] {
        if harness.query_all_by_label(control).next().is_none() {
            continue;
        }
        let why = stopped(
            &mut harness,
            json!({"steps": [{"say": "Press it.", "do": [{"click": control}]}]}),
        );
        assert!(why.contains("outside the design"), "{control}: {why}");
        harness.run_steps(3);
        let app = app(&mut harness);
        assert!(app.settings_shown().is_none(), "{control}");
        assert!(!app.at_home() && !app.in_gallery(), "{control}");
        assert!(!app.agents.is_open(), "{control}");
        assert!(!app.panel_shown(Panel::Assistant), "{control}");
        assert_eq!(app.tab_names(), was, "{control}");
        assert!(app.notice().is_none(), "{control}");
    }
    // The Agent panel, were it showing, is put away while a lesson is
    // open and nothing in it is a lesson's.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Panel(Panel::Assistant), &ctx);
    harness.run_steps(2);
    assert!(app(&mut harness).panel_shown(Panel::Assistant));
    let call = teach(
        &mut harness,
        json!({"steps": [{"say": "A long look at nothing at all, for a while.", "do": []}]}),
    );
    harness.run_steps(3);
    assert!(!app(&mut harness).panel_shown(Panel::Assistant));
    answered(&mut harness, &call, 60.0).expect("shown");
    harness.get_by_label("End").click();
    harness.run_steps(3);
    assert!(app(&mut harness).panel_shown(Panel::Assistant));
}

/// A file a lesson imports is the one its step names, taken in place
/// of the system's dialog, which is never shown.
#[test]
fn import_takes_the_file_its_step_names() {
    let mut harness = quick();
    let folder = std::env::temp_dir().join(format!("broidy-teaching-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("Patch.svg");
    std::fs::write(
        &file,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="30mm" height="20mm" viewBox="0 0 30 20"><rect x="2" y="2" width="20" height="12" fill="#336699"/></svg>"##,
    )
    .unwrap();
    // (The dialog's seam would say were it ever asked.)
    app(&mut harness).import_file = |_| panic!("a lesson asked for a file");
    shown(
        &mut harness,
        json!({"steps": [{"say": "Add the patch.", "do": [{"menu": "File › Import…", "file": file}]}]}),
    );
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    let _ = std::fs::remove_dir_all(&folder);
}

// --- the guide ---------------------------------------------------------------------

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

/// The guide tells an agent what the window has, by the names a lesson
/// uses: its tools, its menus with what a lesson may choose, its
/// panels; and what's on the screen now, with how the lesson stands.
#[test]
fn the_guide_names_what_the_window_has() {
    let mut harness = quick();
    // (With no topic: the whole of it in one answer, but for every
    // command and what's on the screen now, which are asked for.)
    let whole = guided(&mut harness, None);
    for part in [
        "The tools",
        "The panels",
        "How a step names a place",
        "by hand",
        "`menus`",
        "`screen`",
    ] {
        assert!(whole.contains(part), "no {part} in the guide");
    }
    let tools = guided(&mut harness, Some("tools"));
    assert!(
        tools.contains("Satin Column") && tools.contains("behind") && tools.contains("Eye Generator"),
        "{tools}"
    );
    let menus = guided(&mut harness, Some("menus"));
    assert!(
        menus.contains("View › Zoom to Fit") && menus.contains("File › Save"),
        "{menus}"
    );
    assert!(menus.contains("not in a lesson"), "{menus}");
    shown(&mut harness, json!({"steps": [square()]}));
    let name = app(&mut harness).document().design.objects[0].name.clone();
    let screen = guided(&mut harness, Some("screen"));
    assert!(screen.contains("Rectangle") && screen.contains(&name), "{screen}");
    assert!(screen.contains("Transform") && screen.contains("Layers"), "{screen}");
    assert!(screen.contains("step 1 of 1") && screen.contains("shown"), "{screen}");
    // And nothing of the Agent panel's.
    assert!(!screen.contains("Agent panel:"), "{screen}");
}

/// What an agent's other tools are told while a lesson has the window:
/// that one is playing, and at which step.
#[test]
fn the_server_is_told_while_a_lesson_has_the_window() {
    let mut harness = harness();
    assert_eq!(app(&mut harness).lesson_playing(), None);
    let call = teach(&mut harness, three_steps());
    harness.run_steps(3);
    let playing = app(&mut harness).lesson_playing().expect("it has the window");
    assert!(playing.contains("step 1 of 3"), "{playing}");
    harness.get_by_label("End").click();
    answered(&mut harness, &call, 10.0).expect("ended");
    assert_eq!(app(&mut harness).lesson_playing(), None);
}

// --- pictures ----------------------------------------------------------------------

/// The pictures to look at: the bar in each state, the pointer over a
/// control with a note, a step that draws on the cloth, the bar folded.
#[test]
fn teaching_pictures() {
    for (theme, look) in [(egui::Theme::Light, "light"), (egui::Theme::Dark, "dark")] {
        let mut harness = harness_with(theme, MenuBar::InWindow, Settings::default());
        let call = teach(
            &mut harness,
            json!({"title": "A square, filled", "steps": [
                {"say": "Take the Rectangle tool: it's behind Running stitch.", "do": [
                    {"tool": "Rectangle", "tip": "Hold the button, or press it with the other button, for the tools behind it."},
                ]},
                {"say": "Draw the square out from one corner to the other.", "do": [
                    {"drag": {"from": {"mm": [-20, -20]}, "to": {"mm": [20, 20]}}},
                ]},
                {"say": "Pick it with the arrow, and set how wide it is in the Transform panel.", "do": [
                    {"key": "Escape"},
                    {"tool": "Select"},
                    {"click": {"object": 0}},
                    {"click": {"label": "Width", "panel": "Transform", "kind": "field"}, "tip": "Sizes are typed here."},
                    {"type": "30"},
                ]},
            ]}),
        );
        // The pointer on its way, the bar playing.
        harness.run_steps(30);
        keep(&mut harness, &format!("teaching-playing-{look}"));
        // Over the tool, with its note.
        for _ in 0..400 {
            let standing = app(&mut harness).lesson().expect("a lesson");
            if standing.note.is_some() && app(&mut harness).tools.in_hand() == Tool::Rectangle {
                break;
            }
            harness.step();
        }
        keep(&mut harness, &format!("teaching-note-{look}"));
        // Drawing on the cloth.
        for _ in 0..600 {
            let standing = app(&mut harness).lesson().expect("a lesson");
            if standing.step == 2 && standing.pressing {
                break;
            }
            harness.step();
        }
        harness.run_steps(14);
        keep(&mut harness, &format!("teaching-drawing-{look}"));
        harness.get_by_label("Pause Lesson").click();
        until(&mut harness, State::Paused, 2.0);
        harness.run_steps(2);
        keep(&mut harness, &format!("teaching-paused-{look}"));
        harness.get_by_label("Collapse the Lesson Bar").click();
        harness.run_steps(8);
        keep(&mut harness, &format!("teaching-collapsed-{look}"));
        harness.get_by_label("Expand the Lesson Bar").click();
        harness.run_steps(3);
        harness.get_by_label("Play Lesson").click();
        answered(&mut harness, &call, 120.0).expect("stepping or shown");
        until(&mut harness, State::Done, 240.0);
        harness.run_steps(12);
        keep(&mut harness, &format!("teaching-done-{look}"));
    }
}

// --- the teacher behind the Agent panel's chat ---------------------------------------
//
// An agent here is a program of the test's own, in a folder of the
// test's own, that stands for Claude Code: it's started as the panel
// starts one, writes down how it was started and what it was asked,
// and calls the tools of the server the test's own app listens with
// (at a port of its own choosing, never the running app's).

/// The program that stands for an agent. What it does goes by who it's
/// told it is (on the server's address) and the last line it's asked.
#[cfg(unix)]
const AGENT: &str = r##"#!/bin/sh
if [ "$1" = "auth" ]; then echo '{"loggedIn": true}'; exit 0; fi
dir=$(dirname "$0")
url=""; again=""; model=""; effort=""; allowed=""; brief=""; whole=""; input=""
while [ $# -gt 0 ]; do
  case "$1" in
    --mcp-config) url=$(printf '%s' "$2" | sed 's/.*"url":"\([^"]*\)".*/\1/'); shift;;
    --resume) again="$2"; shift;;
    --model) model="$2"; shift;;
    --effort) effort="$2"; shift;;
    --input-format) input="$2"; shift;;
    --allowedTools) allowed="$2"; shift;;
    --append-system-prompt) whole="$2"; brief=$(printf '%s' "$2" | head -c 40); shift;;
  esac
  shift
done
asked=$(cat)
role=outside
case "$url" in *role=teacher*) role=teacher;; *role=work*) role=work;; esac
n=$(ls "$dir" | grep -c '^asked-')
printf '%s' "$asked" > "$dir/asked-$n"
printf '%s' "$whole" > "$dir/brief-$n"
echo "role=$role resume=$again model=$model effort=$effort allowed=$allowed brief=$brief input=$input" >> "$dir/log"
last=$(printf '%s' "$asked" | tail -n 1)
case "$asked" in *"how it came out"*) last=$(printf '%s' "$asked" | tr '\n' ' ');; esac
call() { curl -s -m 110 -X POST -H 'Content-Type: application/json' -d "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"$1\",\"arguments\":$2}}" "$url"; }
say() { echo '{"type":"assistant","message":{"content":[{"type":"text","text":"'"$1"'"}]}}'; }
step() { echo '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"'"$1"'","name":"mcp__broidy__'"$2"'","input":{}}]}}'; }
over() {
  failed=false
  if [ -n "$2" ] && grep -q '"isError":true' "$2"; then failed=true; fi
  echo '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"'"$1"'","is_error":'"$failed"',"content":"told"}]}}'
}
echo '{"type":"system","subtype":"init","session_id":"'"$role"'-1"}'
square='{"say":"Draw a square.","do":[{"tool":"Rectangle"},{"drag":{"from":{"mm":[-10,-10]},"to":{"mm":[10,10]}}}]}'
case "$role:$last" in
  work:*"TWICE"*)
    step t1 ask_teach_or_do; call ask_teach_or_do '{"task":"a circle"}' > "$dir/card-$n"; over t1
    step t2 ask_teach_or_do; call ask_teach_or_do '{"task":"a circle"}' > "$dir/again-$n"; over t2
    say "Which would you like?";;
  work:*"How do I"*)
    step t1 ask_teach_or_do; call ask_teach_or_do '{"task":"a circle"}' > "$dir/card-$n"; over t1
    sleep 0.4
    say "Which would you like?";;
  work:"Do it")
    step t1 ask_teach_or_do; call ask_teach_or_do '{"task":"a circle"}' > "$dir/card-$n"; over t1
    step t2 teach; call teach '{"steps":['"$square"']}' > "$dir/taught-$n"; over t2
    say "Done.";;
  work:*)
    step t1 add_shape; call add_shape '{"design":"Untitled","shape":{"kind":"circle","radius":12},"stitch":{"kind":"fill"},"thread":"#1d4ed8"}' > /dev/null; over t1
    say "A circle, as asked.";;
  teacher:*"how it came out"*"dawdle"*)
    sleep 30
    say "Never said.";;
  teacher:*"how it came out"*"lingers"*)
    step t1 teach; call teach '{"from":2,"steps":[{"say":"Take the Ellipse tool.","do":[{"tool":"Ellipse"}]}]}' > "$dir/taught-$n"; over t1 "$dir/taught-$n"
    sleep 4
    say "Put right, at length.";;
  teacher:*"how it came out"*"mend it"*)
    step t1 teach; call teach '{"from":2,"steps":[{"say":"Take the Ellipse tool.","do":[{"tool":"Ellipse"}]}]}' > "$dir/taught-$n"; over t1 "$dir/taught-$n"
    say "Put right.";;
  teacher:*"how it came out"*)
    say "It came out as asked.";;
  teacher:*"stumbles"*)
    step t1 teach; call teach '{"title":"Stumbles","steps":['"$square"',{"say":"Take the Select tool.","do":[{"tool":"Select"}]},{"say":"Press it.","do":[{"click":{"label":"No Such Button"}}]}]}' > "$dir/taught-$n"; over t1 "$dir/taught-$n"
    say "Three steps, shown.";;
  teacher:*"two parts"*)
    step t1 teach; call teach '{"title":"Two parts","more":true,"steps":['"$square"']}' > "$dir/taught-$n"; over t1
    sleep 6
    step t2 teach; call teach '{"steps":[{"say":"Take the Ellipse tool.","do":[{"tool":"Ellipse"}]}]}' > "$dir/taught-$n-b"; over t2 "$dir/taught-$n-b"
    say "Two parts, shown.";;
  teacher:*"trips"*)
    step t1 teach; call teach '{"title":"Trips","more":true,"steps":[{"say":"Press it.","do":[{"click":{"label":"No Such Button"}}]}]}' > "$dir/taught-$n"; over t1
    sleep 3
    step t2 teach; call teach '{"steps":[{"say":"Take the Ellipse tool.","do":[{"tool":"Ellipse"}]}]}' > "$dir/taught-$n-b"; over t2 "$dir/taught-$n-b"
    say "Told.";;
  teacher:*"at once"*)
    step t1 teach; call teach '{"title":"At once","steps":[{"say":"Press it.","do":[{"click":{"label":"No Such Button"}}]}]}' > "$dir/taught-$n"; over t1 "$dir/taught-$n"
    say "One step, shown.";;
  teacher:*"then leaves"*)
    step t1 teach; call teach '{"title":"Left","more":true,"steps":['"$square"']}' > "$dir/taught-$n"; over t1
    say "More another time.";;
  teacher:*"in parts"*)
    step t1 teach; call teach '{"title":"Two squares","more":true,"steps":['"$square"']}' > "$dir/taught-$n"; over t1
    sleep 30
    say "Never said.";;
  teacher:*"What does"*)
    say "It sets how the fill is sewn.";;
  teacher:*"Why"*)
    say "Because a closed shape is filled.";;
  teacher:*"wrong"*)
    step t1 teach; call teach '{"from":1,"steps":[{"say":"Take the Ellipse tool.","do":[{"tool":"Ellipse"}]}]}' > "$dir/taught-$n"; over t1 "$dir/taught-$n"
    say "Put right.";;
  teacher:*"broken"*)
    step t1 teach; call teach '{"title":"Broken","steps":[{"say":"Press it.","do":[{"click":{"label":"No Such Button"}}]}]}' > "$dir/taught-$n"; over t1 "$dir/taught-$n"
    say "That could not be shown.";;
  teacher:*"badly"*)
    step t1 teach; call teach '{"steps":[]}' > "$dir/taught-$n"; over t1 "$dir/taught-$n"
    say "That was no lesson.";;
  teacher:*"slowly"*)
    step t1 teach; call teach '{"title":"Three steps","steps":['"$square"',{"say":"Take the Select tool.","do":[{"tool":"Select"}]},{"say":"Take the Ellipse tool.","do":[{"tool":"Ellipse"}]}]}' > "$dir/taught-$n"; over t1 "$dir/taught-$n"
    say "Three steps, shown.";;
  teacher:*)
    step t1 add_shape; call add_shape '{"design":"Untitled","shape":{"kind":"circle","radius":12},"stitch":{"kind":"fill"},"thread":"#1d4ed8"}' > "$dir/refused-$n"; over t1
    step t2 teach; call teach '{"title":"A square","steps":['"$square"']}' > "$dir/taught-$n"; over t2
    say "That is how a square is drawn.";;
esac
echo '{"type":"result","subtype":"success","is_error":false,"num_turns":1,"duration_ms":400,"result":"","session_id":"'"$role"'-1"}'
"##;

/// A harness with an agent set up in the Agent panel, the panel in
/// sight and the app's server listening at a port of its own: and the
/// folder of the test's own the agent's program is in, where it writes
/// what it was started with (`log`), what it was asked (`asked-0`…) and
/// what its calls were answered. The settings are kept in that folder
/// too, and so are the chats and the lessons.
#[cfg(unix)]
fn with_agent<'a>(name: &str, theme: egui::Theme) -> (Harness<'a, App>, std::path::PathBuf) {
    use std::os::unix::fs::PermissionsExt as _;
    let folder = std::env::temp_dir().join(format!("broidy-teaching-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let programs = folder.join("programs");
    std::fs::create_dir_all(&programs).unwrap();
    let program = programs.join("claude");
    std::fs::write(&program, AGENT).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(folder.join("settings.json"), "{}").unwrap();
    let mut settings = Settings::kept_in(folder.join("settings.json"));
    settings.lesson_speed = 8.0;
    settings.assists_with("claude");
    let mut harness = harness_with(theme, MenuBar::InWindow, settings);
    (app(&mut harness).panels.assistant).look_in(std::slice::from_ref(&programs));
    // (At a port of the system's choosing, for this test alone.)
    app(&mut harness).agents.listen_at(0);
    let state = app(&mut harness);
    state.agents.lend(&mut state.settings);
    harness.get_by_label("Agent").click();
    for _ in 0..400 {
        harness.run_steps(1);
        if harness.query_by_label("Prompt").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    harness.get_by_label("Prompt");
    (harness, programs)
}

/// Draws frames until the agent is no longer at work.
#[cfg(unix)]
fn rested(harness: &mut Harness<'_, App>) {
    for _ in 0..6000 {
        harness.run_steps(1);
        if !app(harness).panels.assistant.glance().0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    harness.run_steps(2);
    let lines = app(harness).panels.assistant.lines().to_vec();
    assert!(
        !app(harness).panels.assistant.glance().0,
        "the agent is still at it: {lines:?}"
    );
}

/// A message to the agent is written with an input method as anywhere:
/// the letters being put together are in the field while they are, and
/// the words chosen in their place; it's sent as it was written. (What
/// the system sends a window is sent here: a real input method in a
/// real window isn't tried by this.)
#[cfg(unix)]
#[test]
fn an_input_method_writes_the_message_to_the_agent() {
    use broidy_desktop::assistant::Line;
    let (mut harness, programs) = with_agent("input-method", egui::Theme::Light);
    harness.get_by_label("Prompt").click();
    harness.run_steps(2);
    assert!(harness.output().platform_output.ime.is_some());
    // (Each in a writing this computer has a font for: a letter no font
    // has is a fault to the tests' window, where the app's draws a box.)
    use broidy_desktop::script_fonts::Writing;
    let mut written = String::new();
    for (writing, together, chosen) in [
        (Writing::Japanese, &["ほ", "ほし", "ほしの"][..], "星の"),
        (Writing::Korean, &["ㅂ", "벼", "별"][..], "별"),
        (Writing::Chinese, &["x", "xing"][..], "星"),
    ] {
        if !writing.has_a_font() {
            eprintln!(
                "an_input_method_writes_the_message_to_the_agent: skipped for {writing:?}, this computer has no font \
                 for it"
            );
            continue;
        }
        for so_far in together {
            harness.event(egui::Event::Ime(egui::ImeEvent::Preedit {
                text: (*so_far).into(),
                active_range_chars: None,
            }));
            harness.run_steps(2);
            let draft = app(&mut harness).panels.assistant.draft().to_string();
            assert_eq!(draft, format!("{written}{so_far}"));
        }
        harness.event(egui::Event::Ime(egui::ImeEvent::Commit(chosen.into())));
        harness.run_steps(2);
        written.push_str(chosen);
        assert_eq!(app(&mut harness).panels.assistant.draft(), written);
    }
    if [Writing::Japanese, Writing::Korean, Writing::Chinese]
        .into_iter()
        .all(Writing::has_a_font)
    {
        assert_eq!(written, "星の별星");
    }
    // (With a font for none of the three, something written as it is.)
    if written.is_empty() {
        harness.event(egui::Event::Ime(egui::ImeEvent::Commit("star".into())));
        harness.run_steps(2);
        written.push_str("star");
    }
    harness.get_by_label("Send").click();
    harness.run_steps(1);
    rested(&mut harness);
    let lines = app(&mut harness).panels.assistant.lines().to_vec();
    assert!(lines.contains(&Line::You(written.clone())), "{lines:?}");
    assert_eq!(asked_of(&programs, 0), written);
    let _ = std::fs::remove_dir_all(programs.parent().unwrap());
}

/// Writes a message in the Agent panel's field and sends it; and waits
/// for the agent to be done with it.
#[cfg(unix)]
fn write(harness: &mut Harness<'_, App>, message: &str) {
    harness.get_by_label("Prompt").click();
    harness.run_steps(2);
    harness.get_by_label("Prompt").type_text(message);
    harness.run_steps(2);
    harness.get_by_label("Send").click();
    harness.run_steps(1);
}

#[cfg(unix)]
fn sent(harness: &mut Harness<'_, App>, message: &str) {
    write(harness, message);
    rested(harness);
}

/// How the agent's program was started, each time; and what it was
/// asked the nth time.
#[cfg(unix)]
fn started(programs: &Path) -> Vec<String> {
    let log = std::fs::read_to_string(programs.join("log")).unwrap_or_default();
    log.lines().map(str::to_string).collect()
}

#[cfg(unix)]
fn asked_of(programs: &Path, nth: usize) -> String {
    std::fs::read_to_string(programs.join(format!("asked-{nth}"))).unwrap_or_default()
}

/// Ends the open lesson with its bar's End, which brings the Agent
/// panel back.
#[cfg(unix)]
fn ended(harness: &mut Harness<'_, App>) {
    harness.get_by_label("End").click();
    harness.run_steps(4);
    assert!(app(harness).lesson().is_none());
    harness.get_by_label("Prompt");
}

/// Asks the test's own app's server something, as an agent from
/// anywhere would: at its address, with what's after a `?` there.
#[cfg(unix)]
fn post(harness: &mut Harness<'_, App>, query: &str, message: Value) -> Value {
    use std::io::{Read as _, Write as _};
    let address = app(harness).agents.address().expect("listening");
    let (host, path) = (address.strip_prefix("http://").expect("an address"))
        .split_once('/')
        .expect("a path");
    let (host, body) = (host.to_string(), message.to_string());
    let path = if query.is_empty() {
        format!("/{path}")
    } else {
        format!("/{path}?{query}")
    };
    let asking = std::thread::spawn(move || {
        let mut stream = std::net::TcpStream::connect(&host).expect("the test's own server");
        write!(
            stream,
            "POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer);
        answer
    });
    while !asking.is_finished() {
        harness.step();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let answer = asking.join().expect("answered");
    let body = &body_of(&answer);
    serde_json::from_str(body).unwrap_or_else(|_| panic!("not an answer: {answer}"))
}

#[cfg(unix)]
fn tools_listed(harness: &mut Harness<'_, App>, query: &str) -> Vec<String> {
    let listed = post(
        harness,
        query,
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
    );
    (listed["result"]["tools"].as_array().expect("tools").iter())
        .map(|tool| tool["name"].as_str().expect("a name").to_string())
        .collect()
}

#[cfg(unix)]
fn called(harness: &mut Harness<'_, App>, query: &str, tool: &str, given: Value) -> (bool, String) {
    let params = json!({"name": tool, "arguments": given});
    let answer = post(
        harness,
        query,
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params}),
    );
    let failed = answer["result"]["isError"] == true;
    let said = answer["result"]["content"][0]["text"].as_str().unwrap_or_default();
    (failed, said.to_string())
}

/// The server offers each of the panel's two agents its own tools, by
/// who the address says is calling, and refuses the other's when one is
/// called: the teacher the tools that look and `teach`, the agent that
/// works all but `teach` with the card's; and an agent from outside
/// every tool, `teach` with them.
#[cfg(unix)]
#[test]
fn the_apps_server_gives_each_of_the_panels_agents_its_own_tools() {
    let (mut harness, programs) = with_agent("roles", egui::Theme::Light);
    let outside = tools_listed(&mut harness, "");
    assert_eq!(outside.len(), 78);
    assert!(outside.contains(&"reference_shapes".to_string()));
    assert!(outside.contains(&"teach".to_string()) && !outside.contains(&"ask_teach_or_do".to_string()));
    // (A role without the panel's mark is nobody's.)
    assert_eq!(tools_listed(&mut harness, "role=teacher"), outside);

    let teachers = tools_listed(&mut harness, "panel=1&role=teacher");
    assert_eq!(teachers.len(), 16, "{teachers:?}");
    for tool in [
        "teach",
        "reference_shapes",
        "gui_guide",
        "get_design",
        "get_selection",
        "check_design",
        "preview",
    ] {
        assert!(teachers.contains(&tool.to_string()), "{tool}");
    }
    for tool in [
        "add_shape",
        "update_object",
        "remove_objects",
        "undo",
        "save_design",
        "export",
        "select_objects",
    ] {
        assert!(!teachers.contains(&tool.to_string()), "{tool}");
    }
    let works = tools_listed(&mut harness, "panel=1&role=work");
    assert_eq!(works.len(), 78);
    assert!(!works.contains(&"teach".to_string()) && works.contains(&"ask_teach_or_do".to_string()));

    // Called all the same, the other's is refused, and nothing is done.
    let circle = json!({"design": "Untitled", "shape": {"kind": "circle", "radius": 5}, "stitch": {"kind": "fill"}, "thread": "#c8102e"});
    let (failed, why) = called(&mut harness, "panel=1&role=teacher", "add_shape", circle.clone());
    assert!(failed && why.contains("teacher") && why.contains("lesson"), "{why}");
    assert!(app(&mut harness).document().design.objects.is_empty());
    let lesson = json!({"steps": [{"say": "Take the Fill tool.", "do": [{"tool": "Fill"}]}]});
    let (failed, why) = called(&mut harness, "panel=1&role=work", "teach", lesson);
    assert!(failed && why.contains("ask_teach_or_do"), "{why}");
    assert!(app(&mut harness).lesson().is_none());
    // (From outside it's done.)
    let (failed, why) = called(&mut harness, "", "add_shape", circle);
    assert!(!failed, "{why}");
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);

    // An agent from outside reads that the person wants to be shown,
    // while the cap is on, in the design; the panel's own don't.
    let design = json!({"design": "Untitled"});
    let (_, read) = called(&mut harness, "", "get_design", design.clone());
    assert!(!read.contains("teaching_mode"), "{read}");
    harness.get_by_label("Teaching Mode").click();
    harness.run_steps(2);
    let (_, read) = called(&mut harness, "", "get_design", design.clone());
    let read: Value = serde_json::from_str(&read).expect("the design");
    assert!(
        read["teaching_mode"]
            .as_str()
            .is_some_and(|told| told.contains("teach")),
        "{read}"
    );
    let (_, read) = called(&mut harness, "panel=1&role=teacher", "get_design", design);
    assert!(!read.contains("teaching_mode"), "{read}");
    let _ = std::fs::remove_dir_all(programs.parent().unwrap());
}

/// The cap beside Send turns teaching mode on: every message is the
/// teacher's then, and the bar under what's picked is put away. It's
/// off whenever the app starts, whatever a settings file says.
#[cfg(unix)]
#[test]
fn the_cap_turns_teaching_mode_on_and_its_off_at_every_start() {
    for (theme, look) in [(egui::Theme::Light, "light"), (egui::Theme::Dark, "dark")] {
        let (mut harness, programs) = with_agent(&format!("cap-{look}"), theme);
        assert!(!app(&mut harness).panels.assistant.teaching());
        // In the field's row, beside Annotate and Send, as large as Annotate.
        let cap = harness.get_by_label("Teaching Mode");
        assert_eq!(cap.accesskit_node().toggled(), Some(egui::accesskit::Toggled::False));
        let (cap, annotate, send) = (
            cap.rect(),
            harness.get_by_label("Annotate").rect(),
            harness.get_by_label("Send").rect(),
        );
        assert_eq!(cap.size(), annotate.size());
        assert!((cap.center().y - send.center().y).abs() < 1.0, "{cap:?} {send:?}");
        assert!(
            cap.right() <= annotate.left() && annotate.left() - cap.right() < 6.0,
            "{cap:?} {annotate:?}"
        );
        // A square, picked: the bar under it is there.
        let call = app(&mut harness).teach(json!({"steps": [square(), pick()]}));
        answered(&mut harness, &call, 60.0).expect("shown");
        ended(&mut harness);
        harness.run_steps(3);
        harness.get_by_label("Center in hoop");
        keep(&mut harness, &format!("teaching-cap-off-{look}"));

        harness.get_by_label("Teaching Mode").click();
        harness.run_steps(3);
        assert!(app(&mut harness).panels.assistant.teaching());
        let cap = harness.get_by_label("Teaching Mode");
        assert_eq!(cap.accesskit_node().toggled(), Some(egui::accesskit::Toggled::True));
        harness.get_by_label("Teaching Mode is on: each step is shown in this design.");
        assert!(harness.query_by_label("Center in hoop").is_none());
        keep(&mut harness, &format!("teaching-cap-on-{look}"));
        // A plain request is the teacher's now.
        sent(&mut harness, "A circle");
        assert!(
            started(&programs)[0].starts_with("role=teacher "),
            "{:?}",
            started(&programs)
        );
        ended(&mut harness);

        // Never kept: not in the settings as they're written, and off
        // in an app started from a file that says it's on.
        let written = serde_json::to_string(&app(&mut harness).settings).expect("the settings");
        assert!(!written.contains("teaching"), "{written}");
        let folder = programs.parent().unwrap().to_path_buf();
        let said_on = folder.join("on.json");
        std::fs::write(
            &said_on,
            r#"{"teaching_mode": true, "teaching": true, "assistant": "claude"}"#,
        )
        .unwrap();
        let again = harness_with(theme, MenuBar::InWindow, Settings::kept_in(said_on));
        assert!(!again.state().panels.assistant.teaching());
        // Off again, the bar under what's picked is back.
        harness.get_by_label("Teaching Mode").click();
        harness.run_steps(3);
        assert!(!app(&mut harness).panels.assistant.teaching());
        assert!(
            harness
                .query_by_label("Teaching Mode is on: each step is shown in this design.")
                .is_none()
        );
        let _ = std::fs::remove_dir_all(folder);
    }
}

/// One chat, two agents: a message that asks to be taught is the
/// teacher's, any other the agent's that works; each goes on with its
/// own conversation, is started with its own brief and tools, and is
/// told in a few lines what the other did meanwhile; the chat says
/// where the one that answers changes.
#[cfg(unix)]
#[test]
fn a_message_is_answered_by_the_teacher_or_by_the_agent_that_works() {
    use broidy_desktop::assistant::Line;
    let (mut harness, programs) = with_agent("routing", egui::Theme::Light);
    let teacher_answers = "The teacher answers from here: it shows each step in this design.";
    let work_answers = "The agent answers from here: it makes the changes itself.";

    // A plain request: the agent that works, with the whole server.
    sent(&mut harness, "A circle");
    let log = started(&programs);
    assert!(
        log[0].starts_with("role=work resume= model= effort= allowed=mcp__broidy brief=You are the design assistant"),
        "{log:?}"
    );
    assert_eq!(asked_of(&programs, 0), "A circle");
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    let lines = app(&mut harness).panels.assistant.lines().to_vec();
    assert!(!lines.iter().any(|line| matches!(line, Line::Info(_))), "{lines:?}");

    // Asked to be taught: the teacher, in a conversation of its own,
    // quick and thinking little, with its own tools alone; told what
    // the other did. What it shows is a lesson in the window.
    sent(&mut harness, "Teach me to draw a square");
    let log = started(&programs);
    assert!(
        log[1].starts_with("role=teacher resume= model=sonnet effort=low allowed=mcp__broidy__"),
        "{log:?}"
    );
    assert!(
        log[1].contains("mcp__broidy__teach") && !log[1].contains("add_shape"),
        "{log:?}"
    );
    assert!(
        log[1].ends_with("brief=You are the teacher inside Broidy, an em input="),
        "{log:?}"
    );
    let asked = asked_of(&programs, 1);
    assert!(asked.ends_with("\n\nTeach me to draw a square"), "{asked}");
    assert!(asked.starts_with("[Since you last answered"), "{asked}");
    for told in [
        "\"A circle\"",
        "add_shape",
        "\"A circle, as asked.\"",
        "may have changed",
    ] {
        assert!(asked.contains(told), "{told}: {asked}");
    }
    // (It isn't sent to read the design again: the design's note is
    // with the message.)
    assert!(!asked.contains("read it again"), "{asked}");
    // With its message it's told the design in front, as it is then:
    // what it would have had to call for before its first step. And
    // its brief has the window whole, by the names a step uses.
    for told in [
        "[The design in front: \"Untitled\" (design-",
        "hoop 100 × 100 mm",
        "1 object: ",
        "#1d4ed8",
        "x -12 to 12, y -12 to 12",
    ] {
        assert!(asked.contains(told), "{told}: {asked}");
    }
    let brief = std::fs::read_to_string(programs.join("brief-1")).expect("its brief");
    assert!(brief.starts_with(broidy_mcp::ask::TEACHER), "{brief}");
    for has in [
        "Broidy's window",
        "Satin Column",
        "Thread color",
        "{\"thread\": \"#",
        "{\"layer\": its name}",
        "View › Zoom to Fit",
    ] {
        assert!(brief.contains(has), "the teacher's brief doesn't say {has}");
    }
    // (The agent that works is told and asked as it was.)
    let works = std::fs::read_to_string(programs.join("brief-0")).expect("its brief");
    assert_eq!(works, broidy_mcp::ask::BRIEF);
    assert!(!asked_of(&programs, 0).contains("The design in front"));
    // (It tried to draw outright, and was refused; then taught.)
    let refused = std::fs::read_to_string(programs.join("refused-1")).expect("its call");
    assert!(
        refused.contains("\"isError\":true") && refused.contains("teacher"),
        "{refused}"
    );
    let taught = std::fs::read_to_string(programs.join("taught-1")).expect("its call");
    assert!(
        taught.contains("\"isError\":false") && taught.contains("shown"),
        "{taught}"
    );
    assert_eq!(app(&mut harness).document().design.objects.len(), 2);
    let lines = app(&mut harness).panels.assistant.lines().to_vec();
    let at = (lines.iter()).position(|line| *line == Line::You("Teach me to draw a square".into()));
    assert_eq!(
        lines[at.expect("said") + 1],
        Line::Info(teacher_answers.into()),
        "{lines:?}"
    );
    ended(&mut harness);
    harness.get_by_label(teacher_answers);
    keep(&mut harness, "teaching-chat-teacher");

    // A plain request again: the agent that works goes on with its own
    // conversation, told that a lesson was given.
    sent(&mut harness, "Bigger");
    let log = started(&programs);
    assert!(log[2].starts_with("role=work resume=work-1 "), "{log:?}");
    let asked = asked_of(&programs, 2);
    assert!(
        asked.ends_with("\n\nBigger") && asked.contains("gave a lesson"),
        "{asked}"
    );
    assert!(
        asked.contains("\"Teach me to draw a square\"") && asked.contains("may have changed"),
        "{asked}"
    );
    let lines = app(&mut harness).panels.assistant.lines().to_vec();
    let at = lines.iter().position(|line| *line == Line::You("Bigger".into()));
    assert_eq!(
        lines[at.expect("said") + 1],
        Line::Info(work_answers.into()),
        "{lines:?}"
    );

    // The teacher goes on with its own, too; and is told what's picked.
    sent(&mut harness, "Now show me how a square is drawn");
    let log = started(&programs);
    assert!(log[3].starts_with("role=teacher resume=teacher-1 "), "{log:?}");
    let asked = asked_of(&programs, 3);
    assert!(
        asked.contains("\"Bigger\"") && !asked.contains("\"A circle\""),
        "{asked}"
    );
    ended(&mut harness);
    // An agent's own turn is no news to it; and what's picked on the
    // cloth is said, for "this" to mean something.
    let top = json!({"say": "Pick it.", "do": [{"key": "Escape"}, {"tool": "Select"}, {"click": {"object": 3}}]});
    let call = app(&mut harness).teach(json!({"steps": [top]}));
    answered(&mut harness, &call, 60.0).expect("shown");
    ended(&mut harness);
    sent(&mut harness, "Teach me again");
    let asked = asked_of(&programs, 4);
    assert!(
        asked.starts_with("[Picked on the cloth now: ") && asked.contains("(object "),
        "{asked}"
    );
    assert!(asked.ends_with(".]\n\nTeach me again"), "{asked}");
    ended(&mut harness);

    // A new chat: both begin anew, the agent that works first.
    harness.get_by_label("New Chat").click();
    harness.run_steps(3);
    sent(&mut harness, "A circle");
    sent(&mut harness, "Teach me to draw a square");
    let log = started(&programs);
    assert!(log[5].starts_with("role=work resume= "), "{log:?}");
    assert!(log[6].starts_with("role=teacher resume= "), "{log:?}");
    ended(&mut harness);
    // A model chosen in the panel is the teacher's too.
    (app(&mut harness).settings.assistant_models).insert("claude".to_string(), "opus".to_string());
    sent(&mut harness, "Teach me once more");
    let log = started(&programs);
    assert!(
        log[7].starts_with("role=teacher resume=teacher-1 model=opus effort= "),
        "{log:?}"
    );
    let _ = std::fs::remove_dir_all(programs.parent().unwrap());
}

/// The agent that works asks, with a card in the chat, whether the
/// person would rather be shown how or have it done: Teach me is the
/// teacher's, Do it the agent's own, whatever the words; the buttons
/// wait for the agent to be done; what was being written stays; a
/// message written instead passes the card over; and it isn't put
/// twice, nor again once it's been answered.
#[cfg(unix)]
#[test]
fn a_card_asks_whether_to_teach_or_do() {
    use broidy_desktop::assistant::{Line, Offer};
    let can = |harness: &Harness<'_, App>, name: &str| !harness.get_by_label(name).accesskit_node().is_disabled();
    let card = |harness: &mut Harness<'_, App>| -> Vec<Offer> {
        (app(harness).panels.assistant.lines().iter())
            .filter_map(|line| match line {
                Line::Offer { task, state } => {
                    assert_eq!(task, "a circle");
                    Some(*state)
                }
                _ => None,
            })
            .collect()
    };
    for (theme, look) in [(egui::Theme::Light, "light"), (egui::Theme::Dark, "dark")] {
        let (mut harness, programs) = with_agent(&format!("card-{look}"), theme);
        // Nobody's asking: there's no one to put a card for.
        assert!(app(&mut harness).panels.assistant.offer("a circle").is_err());

        // Asked how: the agent puts the card, and is told to end there.
        write(&mut harness, "How do I draw a circle?");
        for _ in 0..3000 {
            harness.run_steps(1);
            if !card(&mut harness).is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(card(&mut harness), [Offer::Open]);
        harness.run_steps(1);
        // (While the agent is still at it, the buttons wait.)
        assert!(app(&mut harness).panels.assistant.glance().0);
        assert!(!can(&harness, "Teach me") && !can(&harness, "Do it"));
        rested(&mut harness);
        let answered = std::fs::read_to_string(programs.join("card-0")).expect("its call");
        assert!(
            answered.contains("\\\"asked\\\":true") && answered.contains("End your reply"),
            "{answered}"
        );
        assert!(can(&harness, "Teach me") && can(&harness, "Do it"));
        harness.get_by_label("Learn to do this yourself, or have it done?");
        harness.get_by_label("a circle");
        let (teach, done) = (
            harness.get_by_label("Teach me").rect(),
            harness.get_by_label("Do it").rect(),
        );
        assert!(teach.height() >= 30.0 && done.height() >= 30.0, "{teach:?} {done:?}");
        keep(&mut harness, &format!("teaching-card-{look}"));

        // Teach me, with something half written: the teacher's, and
        // what was being written is still there.
        harness.get_by_label("Prompt").click();
        harness.run_steps(2);
        harness.get_by_label("Prompt").type_text("half a thought");
        harness.run_steps(2);
        harness.get_by_label("Teach me").click();
        harness.run_steps(1);
        rested(&mut harness);
        assert_eq!(card(&mut harness), [Offer::Answered]);
        let log = started(&programs);
        assert!(log[1].starts_with("role=teacher "), "{log:?}");
        let asked = asked_of(&programs, 1);
        assert!(
            asked.ends_with("\n\nTeach me") && asked.contains("chose to be shown"),
            "{asked}"
        );
        assert!(asked.contains("the next message is their answer"), "{asked}");
        let lines = app(&mut harness).panels.assistant.lines().to_vec();
        assert!(lines.contains(&Line::You("Teach me".into())), "{lines:?}");
        assert_eq!(app(&mut harness).panels.assistant.draft(), "half a thought");
        ended(&mut harness);
        assert!(harness.query_by_label("Do it").is_none());
        keep(&mut harness, &format!("teaching-card-answered-{look}"));

        // Do it: the agent's that works, told to get on with it. It
        // can't put the card again for that, nor give a lesson.
        // (Sent with what was half written before it.)
        write(&mut harness, ": How do I draw a star? TWICE");
        rested(&mut harness);
        assert_eq!(app(&mut harness).panels.assistant.draft(), "");
        assert_eq!(card(&mut harness), [Offer::Answered, Offer::Open]);
        let again = std::fs::read_to_string(programs.join("again-2")).expect("its second call");
        assert!(
            again.contains("\\\"asked\\\":false") && again.contains("already"),
            "{again}"
        );
        harness.get_by_label("Do it").click();
        harness.run_steps(1);
        rested(&mut harness);
        assert_eq!(card(&mut harness), [Offer::Answered, Offer::Answered]);
        let log = started(&programs);
        assert!(log[3].starts_with("role=work resume=work-1 "), "{log:?}");
        let asked = asked_of(&programs, 3);
        assert!(
            asked.ends_with("\n\nDo it") && asked.contains("without asking again"),
            "{asked}"
        );
        let again = std::fs::read_to_string(programs.join("card-3")).expect("its call");
        assert!(
            again.contains("\\\"asked\\\":false") && again.contains("chosen"),
            "{again}"
        );
        let taught = std::fs::read_to_string(programs.join("taught-3")).expect("its call");
        assert!(
            taught.contains("\"isError\":true") && taught.contains("ask_teach_or_do"),
            "{taught}"
        );
        assert!(app(&mut harness).lesson().is_none());

        // A message written instead passes the card over.
        harness.get_by_label("New Chat").click();
        harness.run_steps(3);
        sent(&mut harness, "How do I draw a leaf?");
        assert_eq!(card(&mut harness), [Offer::Open]);
        sent(&mut harness, "Never mind, a circle");
        assert_eq!(card(&mut harness), [Offer::Passed]);
        assert!(harness.query_by_label("Teach me").is_none());
        harness.get_by_label("Offered earlier: a lesson, or having it done.");
        let log = started(&programs);
        assert!(log.last().expect("started").starts_with("role=work "), "{log:?}");
        keep(&mut harness, &format!("teaching-card-passed-{look}"));
        let _ = std::fs::remove_dir_all(programs.parent().unwrap());
    }
}

/// A lesson closed while the person is on another design's tab is kept
/// with how it left its own design, not with the one that's in front:
/// opened again on its own design, it's known there by its end.
#[test]
fn a_lesson_closed_from_behind_another_tab_is_kept_with_its_own_designs_end() {
    use broidy_desktop::lessons::{drawn, fingerprint};
    let folder = std::env::temp_dir().join(format!("broidy-teaching-behind-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("settings.json"), "{}").unwrap();
    let mut settings = Settings::kept_in(folder.join("settings.json"));
    settings.lesson_speed = 8.0;
    let mut harness = harness_with(egui::Theme::Light, MenuBar::InWindow, settings);
    // The panel's own teacher's, so it's kept: a square, then words
    // read for a while.
    let reads = "Now look at the square that was drawn, for a good long while, before going on.";
    let lesson = json!({"title": "A square", "steps": [square(), {"say": reads}]});
    let call = app(&mut harness).teach_from_the_panel(lesson);
    for _ in 0..4000 {
        harness.step();
        if app(&mut harness).lesson().is_some_and(|lesson| lesson.step == 2) {
            break;
        }
    }
    assert_eq!(app(&mut harness).lesson().map(|lesson| lesson.step), Some(2));
    // Its own design as it stands: the square. The person goes to a new
    // design, and the lesson is closed from there.
    let own = fingerprint(&drawn(&app(&mut harness).document().design));
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    // (New is theirs, from the system's menus: the step is taken back
    // first, and then it's done.)
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::New, &ctx);
    for _ in 0..200 {
        harness.step();
        if app(&mut harness).document().design.objects.is_empty() {
            break;
        }
    }
    harness.run_steps(3);
    let front = fingerprint(&drawn(&app(&mut harness).document().design));
    assert_ne!(own, front);
    assert!(app(&mut harness).lesson().is_some(), "the lesson waits behind its tab");
    let away = answered(&mut harness, &call, 5.0).expect("told they went away");
    assert!(away.contains("another design"), "{away}");
    let stop = app(&mut harness).teach(json!({"stop": true}));
    let said = answered(&mut harness, &stop, 5.0).expect("closed");
    assert!(said.contains("closed"), "{said}");
    assert!(app(&mut harness).lesson().is_none());
    app(&mut harness).lessons_settled();
    let kept: Vec<_> = (std::fs::read_dir(folder.join("lessons")).expect("kept").flatten()).collect();
    assert_eq!(kept.len(), 1);
    let written = std::fs::read_to_string(kept[0].path().join("lesson.json")).expect("the lesson");
    let written: Value = serde_json::from_str(&written).expect("a lesson");
    assert_eq!(written["end"], json!(own), "kept with the design in front: {front}");
    let _ = std::fs::remove_dir_all(folder);
}

// --- the lesson's card, lessons kept, and the open lesson changed -----------------------

/// The Agent panel brought out, where a lesson put it away.
#[cfg(unix)]
fn chat(harness: &mut Harness<'_, App>) {
    if harness.query_by_label("Prompt").is_none() {
        let ctx = harness.ctx.clone();
        app(harness).run(Command::Panel(Panel::Assistant), &ctx);
        harness.run_steps(3);
    }
    harness.get_by_label("Prompt");
}

/// The lessons' cards in the chat: each by its id, its title and what
/// was asked.
#[cfg(unix)]
fn cards(harness: &mut Harness<'_, App>) -> Vec<(String, String, String)> {
    use broidy_desktop::assistant::Line;
    (app(harness).panels.assistant.lines().iter())
        .filter_map(|line| match line {
            Line::Lesson { id, title, prompt } => Some((id.clone(), title.clone(), prompt.clone())),
            _ => None,
        })
        .collect()
}

/// Draws frames until something's so, the agent's program being given
/// its time.
#[cfg(unix)]
fn waited(harness: &mut Harness<'_, App>, what: &str, so: impl Fn(&mut Harness<'_, App>) -> bool) {
    for _ in 0..6000 {
        harness.run_steps(1);
        if so(harness) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    let (standing, lines) = (app(harness).lesson(), app(harness).panels.assistant.lines().to_vec());
    panic!("never {what}: {standing:?} {lines:?}")
}

/// A lesson the panel's teacher gives has a card in the chat, once:
/// "Tutorial", its title, what was asked, and how it stands (showing
/// now, or kept with so many steps and Open). It's kept from then on in
/// the app's own folder, beside the settings and the chats, as it was
/// given, with the design it began from; a lesson of an agent from
/// outside has no card and isn't kept; a card whose lesson is gone says
/// so, and has nothing to open.
#[cfg(unix)]
#[test]
fn a_lesson_the_teacher_gives_has_its_card_in_the_chat_and_is_kept() {
    for (theme, look) in [(egui::Theme::Light, "light"), (egui::Theme::Dark, "dark")] {
        let (mut harness, programs) = with_agent(&format!("kept-{look}"), theme);
        let folder = programs.parent().unwrap().to_path_buf();
        // An agent's from outside: no card, nothing kept.
        let call = app(&mut harness).teach(json!({"title": "From outside", "steps": [square()]}));
        answered(&mut harness, &call, 60.0).expect("shown");
        ended(&mut harness);
        assert!(cards(&mut harness).is_empty());
        app(&mut harness).lessons_settled();
        assert!(!folder.join("lessons").exists());

        sent(&mut harness, "Teach me to draw a square");
        let carded = cards(&mut harness);
        assert_eq!(carded.len(), 1, "{carded:?}");
        let (id, title, prompt) = carded[0].clone();
        assert!(id.len() == 16 && id.chars().all(|c| c.is_ascii_hexdigit()), "{id}");
        assert_eq!(
            (title.as_str(), prompt.as_str()),
            ("A square", "Teach me to draw a square")
        );
        // While it's the one that's open.
        chat(&mut harness);
        harness.get_by_label("Tutorial: A square");
        harness.get_by_label("“Teach me to draw a square”");
        harness.get_by_label("Showing now");
        assert!(harness.query_by_label("Open").is_none());
        keep(&mut harness, &format!("teaching-lesson-card-showing-{look}"));
        // Closed, it's kept: how many steps, and Open.
        ended(&mut harness);
        harness.get_by_label("1 step");
        let open = harness.get_by_label("Open").rect();
        assert!(open.height() >= 30.0, "{open:?}");
        assert!(harness.query_by_label("Showing now").is_none());
        keep(&mut harness, &format!("teaching-lesson-card-kept-{look}"));

        // In the app's own folder: the lesson as it was given, and the
        // design it began from. Nothing of it anywhere else.
        app(&mut harness).lessons_settled();
        let kept = folder.join("lessons").join(&id);
        let written = std::fs::read_to_string(kept.join("lesson.json")).expect("the lesson");
        let written: Value = serde_json::from_str(&written).expect("a lesson");
        assert_eq!(written["title"], "A square");
        assert_eq!(written["steps"], json!([square()]));
        assert!(written["end"].is_string(), "{written}");
        let start = std::fs::read_to_string(kept.join("start.svg")).expect("where it began");
        // (The square of the lesson from outside was there already.)
        assert!(start.contains("<svg") && start.matches("<path").count() >= 1, "{start}");
        let left: Vec<String> = (std::fs::read_dir(&kept).unwrap().flatten())
            .map(|file| file.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left.len(), 2, "{left:?}");
        // The card is the chat's: kept with it.
        let chats: Vec<_> = (std::fs::read_dir(folder.join("chats")).unwrap().flatten())
            .filter(|file| file.file_name() != "index.json")
            .collect();
        let chat_kept = std::fs::read_to_string(chats[0].path()).unwrap();
        assert!(
            chat_kept.contains(&format!(
                r#"{{"lesson":{{"id":"{id}","title":"A square","prompt":"Teach me to draw a square"}}}}"#
            )),
            "{chat_kept}"
        );

        // Gone from where it was kept, in an app started again: the
        // card says so, with nothing to open.
        app(&mut harness).lessons_settled();
        std::fs::remove_dir_all(&kept).unwrap();
        let mut settings = Settings::kept_in(folder.join("settings.json"));
        settings.assists_with("claude");
        let mut again = harness_with(theme, MenuBar::InWindow, settings);
        (app(&mut again).panels.assistant).look_in(std::slice::from_ref(&programs));
        app(&mut again).agents.listen_at(0);
        again.run_steps(3);
        // (The panel is where it was left: open.)
        if again.query_by_label("Prompt").is_none() {
            again.get_by_label("Agent").click();
        }
        waited(&mut again, "the chat", |harness| {
            harness.query_by_label("Prompt").is_some()
        });
        again.get_by_label("Chat History").click();
        again.run_steps(3);
        again.get_by_label_contains("Teach me to draw a square  ·").click();
        again.run_steps(4);
        assert_eq!(cards(&mut again).len(), 1);
        again.get_by_label("Tutorial: A square");
        again.get_by_label("No longer kept");
        assert!(again.query_by_label("Open").is_none());
        assert!(again.query_by_label("1 step").is_none());
        keep(&mut again, &format!("teaching-lesson-card-gone-{look}"));
        let _ = std::fs::remove_dir_all(folder);
    }
}

/// A kept lesson is opened again from its card: on the design as the
/// lesson left it, at its end, to be played again; on the design as it
/// was before, from its first step; on anything else, in a tab of its
/// own on the design it began from, the person's left alone. It adds no
/// card, and is the one "showing now" meanwhile.
#[cfg(unix)]
#[test]
fn a_kept_lesson_is_opened_again_as_the_design_in_front_stands() {
    for (theme, look) in [(egui::Theme::Light, "light"), (egui::Theme::Dark, "dark")] {
        let (mut harness, programs) = with_agent(&format!("reopen-{look}"), theme);
        // (Given with the jumps showing on the cloth.)
        app(&mut harness).settings.look.jumps = true;
        sent(&mut harness, "Teach me to draw a square");
        ended(&mut harness);
        assert_eq!(app(&mut harness).document().design.objects.len(), 1);
        let tabs = app(&mut harness).tab_names().len();
        // (Since then the person looks at the cloth another way.)
        let seen = |harness: &mut Harness<'_, App>| {
            let look = app(harness).settings.look;
            (look.jumps, look.needle_points, look.density)
        };
        app(&mut harness).settings.look.jumps = false;
        app(&mut harness).settings.look.needle_points = true;

        // As the lesson left it: open at its end, not playing.
        harness.get_by_label("Open").click();
        harness.run_steps(4);
        // (The cloth looked at as it was for the lesson.)
        assert_eq!(seen(&mut harness), (true, false, false));
        let standing = app(&mut harness).lesson().expect("open again");
        assert_eq!(
            (standing.state, standing.step, standing.steps),
            (State::Done, 1, 1),
            "{standing:?}"
        );
        assert_eq!(app(&mut harness).document().design.objects.len(), 1);
        assert_eq!(app(&mut harness).tab_names().len(), tabs);
        assert_eq!(cards(&mut harness).len(), 1);
        harness.get_by_label("That's the whole lesson.");
        harness.get_by_label("Showing now");
        keep(&mut harness, &format!("teaching-lesson-reopened-{look}"));
        // Played again from where it began.
        harness.get_by_label("Play it again").click();
        harness.run_steps(2);
        until(&mut harness, State::Done, 60.0);
        assert_eq!(app(&mut harness).document().design.objects.len(), 1);
        // Closed, the cloth is looked at as the person had it, but for
        // what they changed meanwhile.
        app(&mut harness).settings.look.density = true;
        ended(&mut harness);
        assert_eq!(seen(&mut harness), (false, true, true));
        app(&mut harness).settings.look.density = false;

        // As it was before the lesson: played from its first step, here.
        let ctx = harness.ctx.clone();
        while !app(&mut harness).document().design.objects.is_empty() {
            app(&mut harness).run(Command::Undo, &ctx);
            harness.run_steps(1);
        }
        harness.get_by_label("Open").click();
        harness.run_steps(2);
        let standing = app(&mut harness).lesson().expect("open again");
        assert_eq!(standing.state, State::Showing, "{standing:?}");
        until(&mut harness, State::Done, 60.0);
        assert_eq!(app(&mut harness).document().design.objects.len(), 1);
        assert_eq!(app(&mut harness).tab_names().len(), tabs);
        ended(&mut harness);

        // Anything else: a tab of its own, named after the lesson, on
        // the design it began from; the person's own as it was.
        let call = app(&mut harness).teach(json!({"steps": [{"say": "Another.", "do": [
            {"tool": "Ellipse"},
            {"drag": {"from": {"mm": [20, 20]}, "to": {"mm": [30, 30]}}},
        ]}]}));
        answered(&mut harness, &call, 60.0).expect("shown");
        ended(&mut harness);
        assert_eq!(app(&mut harness).document().design.objects.len(), 2);
        harness.get_by_label("Open").click();
        harness.run_steps(2);
        let names = app(&mut harness).tab_names();
        assert_eq!(names.len(), tabs + 1, "{names:?}");
        assert_eq!(names.last().map(String::as_str), Some("A square"));
        until(&mut harness, State::Done, 60.0);
        assert_eq!(app(&mut harness).document().design.objects.len(), 1);
        ended(&mut harness);
        assert_eq!(cards(&mut harness).len(), 1);
        // (Their own design, behind it, as it was.)
        app(&mut harness).show_tab(tabs - 1);
        harness.run_steps(3);
        assert_eq!(app(&mut harness).document().design.objects.len(), 2);
        let _ = std::fs::remove_dir_all(programs.parent().unwrap());
    }
}

/// `from` changes the open lesson from one of its steps on: later than
/// the step being shown, only what's still to come; at that step or
/// before it, the design is as it was before that step and the lesson
/// plays from there. It's read and refused as a call is: with no lesson
/// open, out of the lesson's steps, or past a step that couldn't be
/// shown.
#[test]
fn the_open_lesson_is_changed_from_one_of_its_steps_on() {
    let mut harness = quick();
    let take = |tool: &str| json!({"say": format!("Take the {tool} tool."), "do": [{"tool": tool}]});
    // No lesson to change.
    let why = stopped(&mut harness, json!({"from": 1, "steps": [square()]}));
    assert!(
        why.contains("no lesson open") && why.contains("without `from`"),
        "{why}"
    );
    assert!(app(&mut harness).lesson().is_none());

    // Three steps, taken one at a time.
    let call = teach(
        &mut harness,
        json!({"steps": [square(), take("Ellipse"), take("Star")]}),
    );
    harness.run_steps(2);
    harness.get_by_label("Pause Lesson").click();
    until(&mut harness, State::Paused, 4.0);
    harness.get_by_label("Next Step").click();
    answered(&mut harness, &call, 60.0).expect("taken a step at a time");
    until(&mut harness, State::Waiting, 60.0);
    let standing = app(&mut harness).lesson().expect("open");
    assert_eq!((standing.step, standing.steps), (2, 3), "{standing:?}");
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Ellipse);
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);

    // Out of its steps.
    for from in [json!(0), json!(5), json!(1.5), json!("2")] {
        let why = stopped(&mut harness, json!({"from": from, "steps": [take("Line")]}));
        assert!(why.contains("`from`") && why.contains("1 to 4"), "{from}: {why}");
    }
    assert_eq!(app(&mut harness).lesson().expect("open").steps, 3);

    // Later than what's shown: only what's to come changes.
    let call = teach(&mut harness, json!({"from": 3, "steps": [take("Line"), take("Pen")]}));
    let standing = app(&mut harness).lesson().expect("open");
    assert_eq!(
        (standing.step, standing.steps, standing.state),
        (2, 4, State::Waiting),
        "{standing:?}"
    );
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Ellipse);
    harness.get_by_label("Play Lesson").click();
    let told = answered(&mut harness, &call, 60.0).expect("shown");
    assert!(told.contains("4 steps"), "{told}");
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Pen);
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);

    // At a step shown already: the design as it was before it, and the
    // lesson played from there.
    let call = teach(&mut harness, json!({"from": 1, "steps": [take("Polygon")]}));
    let told = answered(&mut harness, &call, 60.0).expect("shown");
    assert!(told.contains("1 step"), "{told}");
    let standing = app(&mut harness).lesson().expect("open");
    assert_eq!(
        (standing.step, standing.steps, standing.state),
        (1, 1, State::Done),
        "{standing:?}"
    );
    assert!(app(&mut harness).document().design.objects.is_empty());
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Polygon);
    // After the last: added.
    let call = teach(&mut harness, json!({"from": 2, "steps": [square()]}));
    answered(&mut harness, &call, 60.0).expect("shown");
    assert_eq!(app(&mut harness).lesson().expect("open").steps, 2);
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);

    // Stopped at a step that couldn't be shown: not from later than it.
    let nothing = json!({"say": "Press it.", "do": [{"click": {"label": "No Such Button"}}]});
    let why = stopped(&mut harness, json!({"from": 2, "steps": [nothing, take("Star")]}));
    assert!(why.contains("Step 2"), "{why}");
    assert_eq!(app(&mut harness).lesson().expect("open").state, State::Stopped);
    let why = stopped(&mut harness, json!({"from": 3, "steps": [take("Star")]}));
    assert!(
        why.contains("couldn't be shown") && why.contains("later than 2"),
        "{why}"
    );
    // (From it, it goes on.)
    let call = teach(&mut harness, json!({"from": 2, "steps": [take("Star")]}));
    answered(&mut harness, &call, 60.0).expect("shown");
    let standing = app(&mut harness).lesson().expect("open");
    assert_eq!((standing.steps, standing.state), (2, State::Done), "{standing:?}");
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Star);
}

// --- asking the teacher from the lesson's bar ---------------------------------------------

/// The bar's field for a question, typed into and sent with Enter.
#[cfg(unix)]
fn asked_on_the_bar(harness: &mut Harness<'_, App>, question: &str) {
    harness.get_by_label("Ask about this step…").type_text(question);
    harness.run_steps(2);
    harness.get_by_label("Send to the Teacher").click();
    harness.run_steps(2);
}

/// The teacher is asked from the lesson's bar: its button (or the
/// tools' bar's Agent button, or Ask Agent…) opens a field there, which
/// pauses the lesson where it is; what's sent is a message of the chat,
/// the teacher's, with a note of the lesson; its answer is shown on the
/// bar, the ones before to page back to, and Go on plays on. A teacher
/// still at the lesson is stopped for the question to go.
#[cfg(unix)]
#[test]
fn the_teacher_is_asked_from_the_lessons_bar() {
    use broidy_desktop::assistant::Line;
    for (theme, look) in [(egui::Theme::Light, "light"), (egui::Theme::Dark, "dark")] {
        let (mut harness, programs) = with_agent(&format!("ask-{look}"), theme);
        // No lesson: the Agent button is the panel's, as ever.
        assert!(harness.query_by_label("Ask the Teacher").is_none());

        // A lesson shown through, its teacher done.
        sent(&mut harness, "Teach me to draw a square");
        assert!(harness.query_by_label("Ask about this step…").is_none());
        // (Something half written in the panel's own field, and the
        // panel put away again.)
        let ctx = harness.ctx.clone();
        chat(&mut harness);
        harness.get_by_label("Prompt").click();
        harness.run_steps(2);
        harness.get_by_label("Prompt").type_text("half a thought");
        harness.run_steps(2);
        app(&mut harness).run(Command::Panel(Panel::Assistant), &ctx);
        harness.run_steps(3);
        assert!(harness.query_by_label("Prompt").is_none());
        harness.get_by_label("Ask the Teacher").click();
        harness.run_steps(3);
        let field = harness.get_by_label("Ask about this step…");
        assert!(field.accesskit_node().is_focused());
        keep(&mut harness, &format!("teaching-ask-field-{look}"));
        // (Nothing to send yet.)
        assert!(
            harness
                .get_by_label("Send to the Teacher")
                .accesskit_node()
                .is_disabled()
        );
        asked_on_the_bar(&mut harness, "What does this do?");
        harness.get_by_label("Thinking…");
        rested(&mut harness);
        harness.run_steps(3);
        harness.get_by_label("It sets how the fill is sewn.");
        // (Finished, there's nothing to go on with.)
        assert!(harness.query_by_label("Go on").is_none());
        assert!(harness.query_by_label("Previous Answer").is_none());
        keep(&mut harness, &format!("teaching-ask-answer-{look}"));
        let log = started(&programs);
        assert!(log[1].starts_with("role=teacher resume=teacher-1 "), "{log:?}");
        let asked = asked_of(&programs, 1);
        assert!(asked.ends_with("\n\nWhat does this do?"), "{asked}");
        for told in [
            "\"A square\"",
            "played through",
            "Draw a square.",
            "\"tool\":\"Rectangle\"",
            "`from`",
        ] {
            assert!(asked.contains(told), "{told}: {asked}");
        }
        let lines = app(&mut harness).panels.assistant.lines().to_vec();
        assert!(lines.contains(&Line::You("What does this do?".into())), "{lines:?}");
        assert!(
            lines.contains(&Line::Said("It sets how the fill is sewn.".into())),
            "{lines:?}"
        );
        // What was half written in the panel's own field is still there.
        assert_eq!(app(&mut harness).panels.assistant.draft(), "half a thought");

        // Another: the one before is there to page back to.
        asked_on_the_bar(&mut harness, "Why is it filled?");
        rested(&mut harness);
        harness.run_steps(3);
        harness.get_by_label("Because a closed shape is filled.");
        harness.get_by_label("2/2");
        keep(&mut harness, &format!("teaching-ask-answers-{look}"));
        harness.get_by_label("Previous Answer").click();
        harness.run_steps(2);
        harness.get_by_label("It sets how the fill is sewn.");
        harness.get_by_label("1/2");
        harness.get_by_label("Next Answer").click();
        harness.run_steps(2);
        harness.get_by_label("Because a closed shape is filled.");

        // Escape puts the field away, and the lesson stays.
        harness.get_by_label("Ask about this step…").click();
        harness.run_steps(2);
        harness.key_press(egui::Key::Escape);
        harness.run_steps(3);
        assert!(harness.query_by_label("Ask about this step…").is_none());
        assert!(app(&mut harness).lesson().is_some());
        // The tools' bar's Agent button opens it again, and not the panel.
        harness.get_by_label("Agent").click();
        harness.run_steps(3);
        harness.get_by_label("Ask about this step…");
        assert!(harness.query_by_label("Prompt").is_none());

        // Told it's wrong, the teacher changes the lesson: that's the
        // answer, and no words are shown for it.
        asked_on_the_bar(&mut harness, "This is wrong");
        rested(&mut harness);
        until(&mut harness, State::Done, 60.0);
        harness.run_steps(3);
        let taught = std::fs::read_to_string(programs.join("taught-3")).expect("its call");
        assert!(taught.contains("\"isError\":false"), "{taught}");
        assert!(harness.query_by_label("Because a closed shape is filled.").is_none());
        assert!(harness.query_by_label("Thinking…").is_none());
        assert_eq!(app(&mut harness).tools.in_hand(), Tool::Ellipse);
        assert!(app(&mut harness).document().design.objects.is_empty());
        assert_eq!(cards(&mut harness).len(), 1);
        ended(&mut harness);
        // (Closed, the answers are gone with it.)
        assert!(harness.query_by_label("Ask the Teacher").is_none());
        assert_eq!(app(&mut harness).panels.assistant.draft(), "half a thought");
        harness.get_by_label("Prompt").click();
        harness.run_steps(2);
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        harness.run_steps(1);
        harness.key_press(egui::Key::Backspace);
        harness.run_steps(2);
        assert_eq!(app(&mut harness).panels.assistant.draft(), "");

        // A lesson still being shown, its teacher waiting on it: the
        // field pauses it where it is, and the question stops the
        // teacher and goes at once.
        app(&mut harness).settings.shows_lessons_at(1.0);
        harness.get_by_label("New Chat").click();
        harness.run_steps(3);
        write(&mut harness, "Teach me slowly");
        // (Half way through drawing its square.)
        waited(&mut harness, "a square being drawn", |harness| {
            app(harness).tools.in_hand() == Tool::Rectangle
                && app(harness).lesson().is_some_and(|lesson| lesson.pressing)
        });
        harness.run_steps(4);
        harness.get_by_label("Ask the Teacher").click();
        harness.run_steps(3);
        let standing = app(&mut harness).lesson().expect("open");
        assert_eq!((standing.state, standing.step), (State::Paused, 1), "{standing:?}");
        assert!(app(&mut harness).panels.assistant.glance().0);
        // (The person's own keys are theirs while the field has them.)
        let field = harness.get_by_label("Ask about this step…");
        assert!(field.accesskit_node().is_focused());
        asked_on_the_bar(&mut harness, "What does this do?");
        let lines = app(&mut harness).panels.assistant.lines().to_vec();
        assert!(
            lines.contains(&Line::Info("The agent was stopped to send your question.".into())),
            "{lines:?}"
        );
        rested(&mut harness);
        harness.run_steps(3);
        harness.get_by_label("It sets how the fill is sewn.");
        let asked = asked_of(&programs, 5);
        assert!(asked.contains("paused at step 1 of 3"), "{asked}");
        let standing = app(&mut harness).lesson().expect("open");
        assert_eq!((standing.state, standing.step), (State::Paused, 1), "{standing:?}");
        keep(&mut harness, &format!("teaching-ask-go-on-{look}"));
        // Go on: played on from where it was, the answer put away.
        harness.get_by_label("Go on").click();
        harness.run_steps(2);
        assert!(harness.query_by_label("It sets how the fill is sewn.").is_none());
        until(&mut harness, State::Done, 240.0);
        assert_eq!(app(&mut harness).tools.in_hand(), Tool::Ellipse);
        // (Ask Agent… is the bar's too, while it's up.)
        harness.get_by_label("Ask the Teacher").click();
        harness.run_steps(2);
        assert!(harness.query_by_label("Ask about this step…").is_none());
        app(&mut harness).run(Command::AskAgent, &ctx);
        harness.run_steps(3);
        harness.get_by_label("Ask about this step…");
        let _ = std::fs::remove_dir_all(programs.parent().unwrap());
    }
}

/// End, while the panel's teacher is still giving the lesson, stops it
/// and says so in the chat; a teacher that stops by itself with more
/// steps promised leaves the lesson as what was given; and one played
/// to its end is ended with nothing said.
#[cfg(unix)]
#[test]
fn a_lesson_ended_or_left_by_its_teacher_is_what_was_given() {
    use broidy_desktop::assistant::Line;
    let (mut harness, programs) = with_agent("ended", egui::Theme::Light);
    let ended_said = |harness: &mut Harness<'_, App>| {
        (app(harness).panels.assistant.lines().iter())
            .filter(|line| **line == Line::Info("Lesson ended.".into()))
            .count()
    };
    let part_shown = |harness: &mut Harness<'_, App>| {
        app(harness)
            .lesson()
            .is_some_and(|lesson| lesson.state == State::Done && lesson.more)
    };
    // Given in parts, the teacher still at it: End stops it.
    write(&mut harness, "Teach me in parts");
    waited(&mut harness, "a part shown", part_shown);
    assert!(app(&mut harness).panels.assistant.glance().0);
    harness.get_by_label("That part is shown. The rest is on its way.");
    ended(&mut harness);
    assert!(!app(&mut harness).panels.assistant.glance().0);
    assert_eq!(ended_said(&mut harness), 1);
    let lines = app(&mut harness).panels.assistant.lines().to_vec();
    assert!(!lines.contains(&Line::Said("Never said.".into())), "{lines:?}");
    // (Kept as what was given.)
    harness.get_by_label("1 step");

    // The teacher stopped by the person: the lesson is what was given.
    harness.get_by_label("New Chat").click();
    harness.run_steps(3);
    write(&mut harness, "Teach me in parts");
    waited(&mut harness, "a part shown", part_shown);
    app(&mut harness).panels.assistant.stop_all();
    harness.run_steps(3);
    let standing = app(&mut harness).lesson().expect("still open");
    assert!(!standing.more && standing.state == State::Done, "{standing:?}");
    harness.get_by_label("That's the whole lesson.");
    ended(&mut harness);
    assert_eq!(ended_said(&mut harness), 0);

    // Played to its end with nothing more to come: nothing's said of End.
    harness.get_by_label("New Chat").click();
    harness.run_steps(3);
    sent(&mut harness, "Teach me to draw a square");
    ended(&mut harness);
    assert_eq!(ended_said(&mut harness), 0);
    let lines = app(&mut harness).panels.assistant.lines().to_vec();
    assert!(
        lines.contains(&Line::Said("That is how a square is drawn.".into())),
        "{lines:?}"
    );
    let _ = std::fs::remove_dir_all(programs.parent().unwrap());
}

/// A step that couldn't be shown is a quiet line of the chat, which
/// step and why in a sentence, and no warning on the tool; a lesson
/// refused for its form is a warning as any tool's. A lesson asked for
/// after that, in a new message, is one of its own.
#[cfg(unix)]
#[test]
fn a_step_that_couldnt_be_shown_is_said_quietly_in_the_chat() {
    use broidy_desktop::assistant::Line;
    let (mut harness, programs) = with_agent("quiet", egui::Theme::Light);
    let teach_failed = |harness: &mut Harness<'_, App>| -> Vec<Option<String>> {
        (app(harness).panels.assistant.lines().iter())
            .filter_map(|line| match line {
                Line::Step { tool, failed, .. } if tool.ends_with("teach") => Some(failed.clone()),
                _ => None,
            })
            .collect()
    };
    sent(&mut harness, "Teach me the broken way");
    let taught = std::fs::read_to_string(programs.join("taught-0")).expect("its call");
    assert!(
        taught.contains("\"isError\":true") && taught.contains("Step 1"),
        "{taught}"
    );
    assert_eq!(teach_failed(&mut harness), [None]);
    let lines = app(&mut harness).panels.assistant.lines().to_vec();
    let said: Vec<&String> = (lines.iter())
        .filter_map(|line| match line {
            Line::Info(said) if said.starts_with("Step 1 couldn't be shown") => Some(said),
            _ => None,
        })
        .collect();
    assert_eq!(said.len(), 1, "{lines:?}");
    assert!(
        said[0].contains("No Such Button") && said[0].chars().count() < 260,
        "{said:?}"
    );
    // (Only its first sentence: nothing of what's there on the screen.)
    assert!(!said[0].contains("What's there"), "{said:?}");
    let standing = app(&mut harness).lesson().expect("open, stopped");
    assert_eq!(standing.state, State::Stopped);
    assert_eq!(cards(&mut harness).len(), 1);

    // Asked again in a new message: a lesson of its own, the one that
    // stopped closed.
    chat(&mut harness);
    sent(&mut harness, "Teach me to draw a square");
    let standing = app(&mut harness).lesson().expect("the new one");
    assert_eq!((standing.state, standing.steps), (State::Done, 1), "{standing:?}");
    let carded = cards(&mut harness);
    assert_eq!(carded.len(), 2, "{carded:?}");
    assert_eq!(carded[1].1, "A square");
    ended(&mut harness);

    // No lesson at all: a warning, as any tool's.
    sent(&mut harness, "Teach me badly");
    let failed = teach_failed(&mut harness);
    assert_eq!(failed.len(), 3, "{failed:?}");
    assert!(failed[2].is_some(), "{failed:?}");
    assert_eq!(cards(&mut harness).len(), 2);
    let _ = std::fs::remove_dir_all(programs.parent().unwrap());
}

// --- the teacher sees how its lesson came out ---------------------------------------------

/// An agent in the panel, lessons at the pace of a person's reading, and
/// a call that waits for a lesson let go after a twentieth of a second
/// in place of the three quarters of a minute the app holds one: so a
/// lesson of three steps outlasts its call, as a long one does a real
/// teacher's.
#[cfg(unix)]
fn outlasted<'a>(name: &str) -> (Harness<'a, App>, std::path::PathBuf) {
    let (mut harness, programs) = with_agent(name, egui::Theme::Light);
    app(&mut harness).settings.shows_lessons_at(1.0);
    (app(&mut harness).agents).hold_for(std::time::Duration::from_millis(50));
    (harness, programs)
}

/// Draws frames until nothing more is to come by itself: no lesson
/// playing and no agent at work, for a dozen drawings running.
#[cfg(unix)]
fn settled(harness: &mut Harness<'_, App>) {
    let mut still = 0;
    for _ in 0..30000 {
        harness.run_steps(1);
        let at_rest = app(harness)
            .lesson()
            .is_none_or(|lesson| matches!(lesson.state, State::Done | State::Stopped) && !lesson.more);
        still = if at_rest && !app(harness).panels.assistant.glance().0 {
            still + 1
        } else {
            0
        };
        if still >= 12 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    let (standing, lines) = (app(harness).lesson(), app(harness).panels.assistant.lines().to_vec());
    panic!("never settled: {standing:?} {lines:?}")
}

/// Which of the times the agent's program was started were to look at
/// how a lesson came out.
#[cfg(unix)]
fn looks(programs: &Path) -> Vec<usize> {
    (0..started(programs).len())
        .filter(|nth| asked_of(programs, *nth).contains("how it came out"))
        .collect()
}

#[cfg(unix)]
fn infos(harness: &mut Harness<'_, App>, said: &str) -> usize {
    use broidy_desktop::assistant::Line;
    (app(harness).panels.assistant.lines().iter())
        .filter(|line| **line == Line::Info(said.into()))
        .count()
}

#[cfg(unix)]
const LOOKING: &str = "The teacher is looking at how the lesson came out.";

/// A lesson that outlasts the call that gave it was never seen by its
/// teacher: the call was let go ("still playing"), the teacher's turn
/// ended, and the lesson played on. (So in the real trials of
/// 2026-12-21: a beach ball, a tree, a house and a cat's face all ran
/// past their call, and none of their teachers saw what was drawn.) Once
/// such a lesson is over its teacher is given a turn of its own, the
/// once: what was shown, the design's note, and a picture of the design
/// as it's sewn, with the question whether it's what was asked. It's a
/// quiet line of the chat and no message of the person's; what the
/// teacher says is on the lesson's bar. And a lesson played again from
/// its bar is given none, nor is one opened again from its card.
#[cfg(unix)]
#[test]
fn the_teacher_is_shown_how_a_lesson_that_outlasted_its_call_came_out() {
    use broidy_desktop::assistant::Line;
    let (mut harness, programs) = outlasted("look");
    write(&mut harness, "Teach me slowly");
    settled(&mut harness);
    let taught = std::fs::read_to_string(programs.join("taught-0")).expect("its call");
    assert!(taught.contains("still playing"), "{taught}");
    assert!(taught.contains("shown how it came out"), "{taught}");
    let log = started(&programs);
    assert_eq!(log.len(), 2, "{log:?}");
    assert!(log[1].starts_with("role=teacher resume=teacher-1 "), "{log:?}");
    assert!(log[1].ends_with("input=stream-json"), "{log:?}");
    assert_eq!(looks(&programs), [1]);
    let asked = asked_of(&programs, 1);
    for told in [
        "how it came out",
        "Three steps",
        "played to its end",
        "3 steps",
        "Teach me slowly",
        "1. Draw a square.",
        "3. Take the Ellipse tool.",
        "Fill 1",
        "`from`",
        "\"type\":\"image\"",
        "\"media_type\":\"image/png\"",
    ] {
        assert!(asked.contains(told), "{told}: {}", &asked[..asked.len().min(3000)]);
    }
    // (One message, as the program reads them; and the steps aren't sent
    // again as they were given: their teacher wrote them.)
    let message: Value = serde_json::from_str(&asked).expect("a message as the program reads one");
    assert_eq!(message["type"], "user");
    assert!(!asked.contains("Rectangle"), "{}", &asked[..asked.len().min(3000)]);
    let picture = (message["message"]["content"][1]["source"]["data"].as_str()).expect("a picture");
    assert!(picture.len() > 400 && picture.len() < 400_000, "{}", picture.len());
    // In the chat: a quiet line, what the teacher said, and no message
    // of the person's but the one they wrote.
    let lines = app(&mut harness).panels.assistant.lines().to_vec();
    assert_eq!(infos(&mut harness, LOOKING), 1, "{lines:?}");
    assert!(lines.contains(&Line::Said("It came out as asked.".into())), "{lines:?}");
    let theirs = lines.iter().filter(|line| matches!(line, Line::You(_))).count();
    assert_eq!((theirs, app(&mut harness).panels.assistant.asks()), (1, 1), "{lines:?}");
    // On the lesson's bar: what the teacher said.
    harness.get_by_label("It came out as asked.");
    keep(&mut harness, "teaching-looked-back-light");
    assert_eq!(cards(&mut harness).len(), 1);
    // Played again from its bar, it's the person's: nobody looks again.
    harness.get_by_label("Play it again").click();
    harness.run_steps(3);
    settled(&mut harness);
    assert_eq!(started(&programs).len(), 2);
    // Ended, opened again from its card and played: the same.
    ended(&mut harness);
    harness.get_by_label("Open").click();
    harness.run_steps(3);
    assert!(app(&mut harness).lesson().is_some());
    harness.get_by_label("Play it again").click();
    harness.run_steps(3);
    settled(&mut harness);
    assert_eq!(app(&mut harness).lesson().map(|lesson| lesson.state), Some(State::Done));
    assert_eq!((looks(&programs), started(&programs).len()), (vec![1], 2));
    let _ = std::fs::remove_dir_all(programs.parent().unwrap());
}

/// A lesson that's over while its call is still held is answered in
/// that call, with the picture, as it was: no turn more.
#[cfg(unix)]
#[test]
fn a_lesson_answered_in_its_own_call_is_looked_at_there() {
    let (mut harness, programs) = with_agent("unlooked", egui::Theme::Light);
    sent(&mut harness, "Teach me slowly");
    settled(&mut harness);
    let taught = std::fs::read_to_string(programs.join("taught-0")).expect("its call");
    assert!(taught.contains("The lesson was shown: 3 steps"), "{taught}");
    assert_eq!(started(&programs).len(), 1);
    assert_eq!(infos(&mut harness, LOOKING), 0);
    let _ = std::fs::remove_dir_all(programs.parent().unwrap());
}

/// What the teacher gives in that turn is played: steps with `from`
/// take the place of the lesson's from there. And it's given such a
/// turn twice at most for one message of the person's: a lesson put
/// right that outlasts its call again is looked at once more, and after
/// that no more.
#[cfg(unix)]
#[test]
fn what_the_teacher_puts_right_is_played_and_its_looked_at_twice_at_most() {
    let (mut harness, programs) = outlasted("mended");
    write(&mut harness, "Teach me slowly, then mend it");
    settled(&mut harness);
    let taught = std::fs::read_to_string(programs.join("taught-1")).expect("its call");
    assert!(taught.contains("\"isError\":false"), "{taught}");
    let standing = app(&mut harness).lesson().expect("open");
    assert_eq!((standing.steps, standing.state), (2, State::Done), "{standing:?}");
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Ellipse);
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    assert_eq!(looks(&programs), [1, 2]);
    assert_eq!(started(&programs).len(), 3);
    assert_eq!(infos(&mut harness, LOOKING), 2);
    // (The second is told it's the last.)
    let second = asked_of(&programs, 2);
    assert!(
        second.contains("the last time"),
        "{}",
        &second[..second.len().min(3000)]
    );
    assert_eq!(cards(&mut harness).len(), 1);
    let _ = std::fs::remove_dir_all(programs.parent().unwrap());
}

/// What the teacher gives to put a lesson right can be over before the
/// turn it was given in is: the teacher still at its last words, the
/// lesson's bar waiting for them. It's looked at all the same, once
/// that turn is over: the bar waits for the teacher there, not for an
/// answer to something the person asked.
#[cfg(unix)]
#[test]
fn what_is_put_right_and_over_before_its_turn_is_looked_at_too() {
    let (mut harness, programs) = outlasted("lingered");
    write(&mut harness, "Teach me slowly, then mend it while it lingers");
    // (What's put right is over, and the turn it was given in isn't.)
    let mut over_first = false;
    for _ in 0..30000 {
        harness.run_steps(1);
        let standing = app(&mut harness).lesson();
        let done = standing.is_some_and(|lesson| (lesson.steps, lesson.state) == (2, State::Done));
        if done && looks(&programs) == [1] {
            over_first = app(&mut harness).panels.assistant.looking();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    assert!(over_first, "the lesson put right wasn't over before its turn was");
    settled(&mut harness);
    assert_eq!(looks(&programs), [1, 2]);
    assert_eq!(infos(&mut harness, LOOKING), 2);
    let second = asked_of(&programs, 2);
    assert!(
        second.contains("played to its end, 2 steps") && second.contains("the last time"),
        "{}",
        &second[..second.len().min(3000)]
    );
    let _ = std::fs::remove_dir_all(programs.parent().unwrap());
}

/// A lesson that stops on a step after its call was let go: its teacher
/// is shown where and why, and the design as the steps before left it.
#[cfg(unix)]
#[test]
fn the_teacher_is_shown_where_a_lesson_that_outlasted_its_call_stopped() {
    let (mut harness, programs) = outlasted("stumbled");
    write(&mut harness, "Teach me, though it stumbles");
    settled(&mut harness);
    assert_eq!(looks(&programs), [1]);
    let asked = asked_of(&programs, 1);
    for told in ["Stumbles", "stopped at step 3", "No Such Button", "from step 3 on"] {
        assert!(asked.contains(told), "{told}: {}", &asked[..asked.len().min(3000)]);
    }
    let standing = app(&mut harness).lesson().expect("open, stopped");
    assert_eq!(standing.state, State::Stopped);
    let _ = std::fs::remove_dir_all(programs.parent().unwrap());
}

/// A part of a lesson that's over while its teacher still writes the
/// next isn't looked at by itself: what waits for the teacher's turn to
/// be over is let go once more steps join, and the lesson is looked at
/// whole, the once, when it's over.
#[cfg(unix)]
#[test]
fn a_part_over_while_the_next_is_written_isnt_looked_at_by_itself() {
    let (mut harness, programs) = outlasted("parts");
    write(&mut harness, "Teach me in two parts");
    settled(&mut harness);
    let standing = app(&mut harness).lesson().expect("open");
    assert_eq!((standing.steps, standing.state), (2, State::Done), "{standing:?}");
    assert_eq!((looks(&programs), started(&programs).len()), (vec![1], 2));
    let asked = asked_of(&programs, 1);
    assert!(
        asked.contains("played to its end, 2 steps"),
        "{}",
        &asked[..asked.len().min(1200)]
    );
    assert_eq!(infos(&mut harness, LOOKING), 1);
    let _ = std::fs::remove_dir_all(programs.parent().unwrap());
}

/// A part that stopped on a step after its call was answered, while its
/// teacher is at work still: the teacher's next call is told, as it was
/// before any look was given (the look waits for the turn to be over,
/// and the call comes first); and having been told there, it isn't
/// shown the same in a turn after.
#[cfg(unix)]
#[test]
fn a_part_that_stopped_is_told_at_its_teachers_next_call_still() {
    let (mut harness, programs) = outlasted("trips");
    write(&mut harness, "Teach me, though it trips");
    settled(&mut harness);
    let told = std::fs::read_to_string(programs.join("taught-0-b")).expect("its second call");
    assert!(told.contains("\"isError\":true"), "{told}");
    assert!(told.contains("No Such Button"), "{told}");
    assert!(told.contains("weren't taken"), "{told}");
    assert_eq!((looks(&programs), started(&programs).len()), (Vec::new(), 1));
    let _ = std::fs::remove_dir_all(programs.parent().unwrap());
}

/// Where the design has nothing in it there's no picture, and the
/// teacher is told so: not sent to make one.
#[cfg(unix)]
#[test]
fn a_look_at_a_design_with_nothing_in_it_has_no_picture_and_asks_for_none() {
    let (mut harness, programs) = outlasted("bare");
    write(&mut harness, "Teach me, and fail at once");
    settled(&mut harness);
    assert_eq!((looks(&programs), started(&programs).len()), (vec![1], 2));
    let asked = asked_of(&programs, 1);
    let log = started(&programs);
    assert!(log[1].ends_with("input="), "{log:?}");
    for told in ["stopped at step 1 of 1", "nothing in it", "No Such Button"] {
        assert!(asked.contains(told), "{told}: {}", &asked[..asked.len().min(3000)]);
    }
    for untold in ["preview", "Look at the picture", "\"type\":\"image\""] {
        assert!(!asked.contains(untold), "{untold}: {}", &asked[..asked.len().min(3000)]);
    }
    let _ = std::fs::remove_dir_all(programs.parent().unwrap());
}

/// A lesson given with more to come that never came, its teacher's turn
/// over: it's what was given, and the teacher is shown how it came out.
#[cfg(unix)]
#[test]
fn a_lesson_left_with_more_to_come_is_looked_at_as_it_was_given() {
    let (mut harness, programs) = outlasted("left");
    write(&mut harness, "Teach me a part, then leaves");
    settled(&mut harness);
    assert_eq!((looks(&programs), started(&programs).len()), (vec![1], 2));
    let asked = asked_of(&programs, 1);
    assert!(
        asked.contains("played to its end, 1 step,"),
        "{}",
        &asked[..asked.len().min(1200)]
    );
    let _ = std::fs::remove_dir_all(programs.parent().unwrap());
}

/// No such turn is given where it isn't the teacher's to take: the
/// person has asked something since; they've something half written;
/// they ended the lesson, or stopped the teacher; the lesson came from
/// an agent outside the panel. And End stops one that's under way.
#[cfg(unix)]
#[test]
fn nobody_looks_back_where_the_person_has_the_lesson_or_the_word() {
    use broidy_desktop::assistant::Line;
    let none: Vec<usize> = Vec::new();
    // The person asked from the bar meanwhile: theirs was the last word.
    let (mut harness, programs) = outlasted("unasked");
    write(&mut harness, "Teach me slowly");
    waited(&mut harness, "its second step", |harness| {
        app(harness).lesson().is_some_and(|lesson| lesson.step >= 2) && !app(harness).panels.assistant.glance().0
    });
    harness.get_by_label("Ask the Teacher").click();
    harness.run_steps(3);
    asked_on_the_bar(&mut harness, "What does this do?");
    rested(&mut harness);
    harness.run_steps(3);
    harness.get_by_label("Go on").click();
    settled(&mut harness);
    assert_eq!(app(&mut harness).lesson().map(|lesson| lesson.state), Some(State::Done));
    assert_eq!((looks(&programs), started(&programs).len()), (none.clone(), 2));
    ended(&mut harness);

    // Something half written in the panel's field: not while they type.
    harness.get_by_label("New Chat").click();
    harness.run_steps(3);
    harness.get_by_label("Prompt").click();
    harness.run_steps(2);
    harness.get_by_label("Prompt").type_text("half a thought");
    harness.run_steps(2);
    let ctx = harness.ctx.clone();
    let state = app(&mut harness);
    let slowly = "Teach me slowly".to_string();
    assert!((state.panels.assistant).ask(slowly.clone(), slowly, &ctx, &mut state.settings));
    settled(&mut harness);
    assert_eq!(app(&mut harness).lesson().map(|lesson| lesson.state), Some(State::Done));
    assert_eq!((looks(&programs), started(&programs).len()), (none.clone(), 3));
    ended(&mut harness);
    harness.get_by_label("Prompt").click();
    harness.run_steps(2);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run_steps(1);
    harness.key_press(egui::Key::Backspace);
    harness.run_steps(2);

    // Ended by the person before its end.
    harness.get_by_label("New Chat").click();
    harness.run_steps(3);
    write(&mut harness, "Teach me slowly");
    waited(&mut harness, "its second step", |harness| {
        app(harness).lesson().is_some_and(|lesson| lesson.step >= 2) && !app(harness).panels.assistant.glance().0
    });
    ended(&mut harness);
    settled(&mut harness);
    assert_eq!((looks(&programs), started(&programs).len()), (none.clone(), 4));

    // The teacher stopped by the person, its lesson left as what was given.
    harness.get_by_label("New Chat").click();
    harness.run_steps(3);
    write(&mut harness, "Teach me in parts");
    waited(&mut harness, "a part shown", |harness| {
        app(harness)
            .lesson()
            .is_some_and(|lesson| lesson.state == State::Done && lesson.more)
    });
    app(&mut harness).panels.assistant.stop_all();
    settled(&mut harness);
    assert_eq!(app(&mut harness).lesson().map(|lesson| lesson.state), Some(State::Done));
    assert_eq!((looks(&programs), started(&programs).len()), (none.clone(), 5));
    ended(&mut harness);

    // A lesson from an agent outside the panel is that agent's.
    let lesson = json!({"title": "Three steps", "steps": [
        square(),
        {"say": "Take the Select tool.", "do": [{"tool": "Select"}]},
        {"say": "Take the Ellipse tool.", "do": [{"tool": "Ellipse"}]},
    ]});
    let (failed, said) = called(&mut harness, "", "teach", lesson);
    assert!(!failed && said.contains("still playing"), "{said}");
    assert!(!said.contains("shown how it came out"), "{said}");
    settled(&mut harness);
    assert_eq!(app(&mut harness).lesson().map(|lesson| lesson.state), Some(State::Done));
    assert_eq!((looks(&programs), started(&programs).len()), (none, 5));
    harness.get_by_label("End").click();
    harness.run_steps(4);
    chat(&mut harness);

    // End, while the teacher is looking: it's stopped, and the chat says
    // the lesson ended.
    harness.get_by_label("New Chat").click();
    harness.run_steps(3);
    write(&mut harness, "Teach me slowly, and dawdle");
    waited(&mut harness, "the teacher looking", |harness| {
        app(harness).lesson().is_some_and(|lesson| lesson.state == State::Done)
            && app(harness).panels.assistant.looking()
            && !looks(&programs).is_empty()
    });
    assert_eq!(looks(&programs), [6]);
    harness.get_by_label("Thinking…");
    ended(&mut harness);
    assert!(!app(&mut harness).panels.assistant.glance().0);
    assert_eq!(infos(&mut harness, "Lesson ended."), 1);
    let lines = app(&mut harness).panels.assistant.lines().to_vec();
    assert!(!lines.contains(&Line::Said("Never said.".into())), "{lines:?}");
    let _ = std::fs::remove_dir_all(programs.parent().unwrap());
}

// --- a lesson's video: from its card, and what waits while one is made ----------------------

#[cfg(unix)]
use broidy_desktop::app::Video;

#[cfg(unix)]
thread_local! {
    /// Where the next video is to go, as the dialog would answer; and
    /// the name the dialog offered each time it was asked.
    static VIDEO_TO: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
    static VIDEO_ASKED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// In place of the system's dialog for where a video goes.
#[cfg(unix)]
fn video_goes(_: Option<&Path>, name: &str, _: bool) -> Option<std::path::PathBuf> {
    VIDEO_ASKED.with(|asked| asked.borrow_mut().push(name.to_string()));
    VIDEO_TO.with(|to| to.borrow_mut().take())
}

#[cfg(unix)]
fn video_asked() -> Vec<String> {
    VIDEO_ASKED.with(|asked| asked.borrow().clone())
}

/// Draws the window until the video being made is over.
#[cfg(unix)]
fn video_made(harness: &mut Harness<'_, App>) -> Video {
    let since = std::time::Instant::now();
    loop {
        harness.step();
        match app(harness).video() {
            Video::Making(_) if since.elapsed() < std::time::Duration::from_secs(180) => {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            Video::Making(share) => panic!("still being made after three minutes, at {share}"),
            over => return over,
        }
    }
}

/// A kept lesson's card has Video… beside Open: it opens the lesson as
/// Open would, but not playing (before its first step where it would
/// have played from there, at its end where the design is as the lesson
/// left it), and asks where the video goes at once, in the shape used
/// last. Nowhere chosen: the lesson stays open, and nothing is made.
#[cfg(unix)]
#[test]
fn a_kept_lessons_card_has_video_which_opens_it_without_playing_and_asks_where() {
    let (mut harness, programs) = with_agent("card-video", egui::Theme::Light);
    let folder = programs.parent().unwrap().to_path_buf();
    app(&mut harness).video_file = video_goes;
    sent(&mut harness, "Teach me to draw a square");
    // While it's the one open, its card has neither button.
    chat(&mut harness);
    harness.get_by_label("Showing now");
    assert!(harness.query_by_label("Open").is_none());
    assert_eq!(harness.query_all_by_label("Video…").count(), 1, "the bar's alone");
    ended(&mut harness);
    harness.get_by_label("Open");
    // The design as the lesson left it, and nowhere chosen: it's open at
    // its end, and no video is made.
    harness.get_by_label("Video…").click();
    harness.run_steps(4);
    let standing = app(&mut harness).lesson().expect("opened by its card's Video…");
    assert_eq!((standing.state, standing.step), (State::Done, 1));
    assert_eq!(video_asked(), ["A square"]);
    assert_eq!(app(&mut harness).video(), Video::None);
    harness.get_by_label("End").click();
    harness.run_steps(4);
    // On a design as it was before the lesson (a new one, empty): open
    // before its first step, not playing, and the video made from there.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::New, &ctx);
    harness.run_steps(3);
    chat(&mut harness);
    VIDEO_TO.with(|to| *to.borrow_mut() = Some(folder.join("from its card.gif")));
    harness.get_by_label("Video…").click();
    harness.run_steps(4);
    assert_eq!(video_asked().len(), 2);
    let standing = app(&mut harness).lesson().expect("opened by its card's Video…");
    assert_eq!(
        (standing.state, standing.step, standing.acting),
        (State::Waiting, 0, false)
    );
    assert!(matches!(app(&mut harness).video(), Video::Making(_)));
    assert_eq!(video_made(&mut harness), Video::Saved(folder.join("from its card.gif")));
    let bytes = std::fs::read(folder.join("from its card.gif")).unwrap();
    assert!(broidy_desktop::film::gif::told(&bytes).is_some(), "a GIF, whole");
    // The lesson is where it was, and the design untouched.
    harness.run_steps(2);
    let standing = app(&mut harness).lesson().expect("still open");
    assert_eq!((standing.state, standing.step), (State::Waiting, 0));
    assert_eq!(app(&mut harness).document().design.objects.len(), 0);
    // And it plays from there as any lesson.
    harness.get_by_label("Play Lesson").click();
    waited(&mut harness, "shown through", |harness| {
        app(harness).lesson().is_some_and(|lesson| lesson.state == State::Done)
    });
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    let _ = std::fs::remove_dir_all(folder);
}

/// While a video is made the teacher isn't asked from the bar, the
/// lesson isn't changed with `from`, and no kept lesson is opened in its
/// place, by its card's Open or by its Video…; all three are back when
/// the video is over.
#[cfg(unix)]
#[test]
fn while_a_video_is_made_the_teacher_isnt_asked_the_lesson_isnt_changed_and_no_card_opens() {
    let (mut harness, programs) = with_agent("video-meanwhile", egui::Theme::Light);
    let folder = programs.parent().unwrap().to_path_buf();
    app(&mut harness).video_file = video_goes;
    // (A copy held at each of its frames, for the test to act meanwhile.)
    app(&mut harness).film = broidy_desktop::film::Means {
        each: Some(std::sync::Arc::new(|_, _, _| {
            std::thread::sleep(std::time::Duration::from_millis(15))
        })),
        ..broidy_desktop::film::Means::default()
    };
    // A lesson kept, with its card; and another open, shown through.
    sent(&mut harness, "Teach me to draw a square");
    ended(&mut harness);
    let kept = cards(&mut harness)[0].0.clone();
    let take = |tool: &str| json!({"say": format!("Take the {tool} tool."), "do": [{"tool": tool}]});
    shown(
        &mut harness,
        json!({"title": "Two tools", "steps": [take("Line"), take("Pen")]}),
    );
    harness.run_steps(2);
    let greyed = |harness: &Harness<'_, App>, name: &str| harness.get_by_label(name).accesskit_node().is_disabled();
    assert!(!greyed(&harness, "Ask the Teacher"));
    // Its video, being made.
    VIDEO_TO.with(|to| *to.borrow_mut() = Some(folder.join("meanwhile.gif")));
    let ctx = harness.ctx.clone();
    assert!(app(&mut harness).video_of_lesson(&ctx, broidy_desktop::film::Shape::Window));
    harness.run_steps(3);
    assert!(matches!(app(&mut harness).video(), Video::Making(_)));
    // The teacher isn't asked.
    assert!(greyed(&harness, "Ask the Teacher"));
    assert!(harness.query_by_label("Ask about this step…").is_none());
    // The lesson isn't changed.
    let why = stopped(&mut harness, json!({"from": 2, "steps": [take("Polygon")]}));
    assert!(why.contains("video") && why.contains("without `from`"), "{why}");
    let standing = app(&mut harness).lesson().expect("still open");
    assert_eq!((standing.state, standing.step, standing.steps), (State::Done, 2, 2));
    // No kept lesson is opened in its place.
    app(&mut harness).reopen_lesson(&kept);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).lesson().expect("still open").steps, 2);
    app(&mut harness).video_of_kept_lesson(&ctx, &kept);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).lesson().expect("still open").steps, 2);
    assert_eq!(video_asked().len(), 1);
    assert!(matches!(app(&mut harness).video(), Video::Making(_)));
    // Cancelled: the teacher can be asked again, and the lesson changed.
    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).video(), Video::None);
    assert!(!greyed(&harness, "Ask the Teacher"));
    let call = teach(&mut harness, json!({"from": 2, "steps": [take("Polygon")]}));
    answered(&mut harness, &call, 60.0).expect("changed");
    let _ = std::fs::remove_dir_all(folder);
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
