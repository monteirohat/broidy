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
use egui_kittest::kittest::Queryable as _;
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
    let overview = guided(&mut harness, None);
    for topic in ["tools", "menus", "panels", "places", "by_hand", "screen"] {
        assert!(overview.contains(topic), "no {topic} in the overview");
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
