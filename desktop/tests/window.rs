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
use broidy_desktop::panels::Panel;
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
    /// How large the window is, and whether it has the keys.
    size: egui::Vec2,
    focused: bool,
    /// A frame of this window, seconds.
    tick: f64,
}

impl Window {
    fn new(menu_bar: MenuBar) -> Window {
        Window::with(menu_bar, Settings::default(), egui::vec2(1180.0, 760.0))
    }

    /// A window of a size, with the settings it starts with.
    fn with(menu_bar: MenuBar, mut settings: Settings, size: egui::Vec2) -> Window {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| {
            style.scroll_animation = egui::style::ScrollAnimation::none();
            style.animation_time = 0.0;
        });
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
            size,
            focused: true,
            tick: FRAME,
        };
        window.steps(3);
        window
    }

    fn step(&mut self) {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
            time: Some(self.frame as f64 * self.tick),
            predicted_dt: self.tick as f32,
            focused: self.focused,
            system_theme: Some(egui::Theme::Light),
            ..egui::RawInput::default()
        };
        if let Some(viewport) = input.viewports.get_mut(&egui::ViewportId::ROOT) {
            viewport.native_pixels_per_point = Some(2.0);
            viewport.focused = Some(self.focused);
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
        for _ in 0..(300.0 / self.tick) as usize {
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

/// A house to draw over: blue walls, a red roof and a yellow sun on
/// white, its edges softened as a drawing program's are. 240 by 180.
fn house() -> broidy_engine::raster::Raster {
    let roof = [(30.0, 80.0), (140.0, 80.0), (85.0, 30.0)];
    let within = move |x: f64, y: f64| {
        (0..3).fold(false, |within, k| {
            let (a, b): ((f64, f64), (f64, f64)) = (roof[k], roof[(k + 1) % 3]);
            within ^ ((a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0))
        })
    };
    let color = move |x: f64, y: f64| {
        if (40.0..130.0).contains(&x) && (80.0..160.0).contains(&y) {
            [20.0, 60.0, 160.0]
        } else if within(x, y) {
            [200.0, 30.0, 40.0]
        } else if (x - 190.0).hypot(y - 45.0) <= 22.0 {
            [240.0, 200.0, 30.0]
        } else {
            [255.0, 255.0, 255.0]
        }
    };
    broidy_engine::raster::Raster::from_fn(240, 180, |x, y| {
        let mut sum = [0.0; 3];
        for k in 0..9 {
            let at = color(
                f64::from(x) + (f64::from(k % 3) + 0.5) / 3.0,
                f64::from(y) + (f64::from(k / 3) + 0.5) / 3.0,
            );
            for (sum, part) in sum.iter_mut().zip(at) {
                *sum += part / 9.0;
            }
        }
        [sum[0] as u8, sum[1] as u8, sum[2] as u8, 255]
    })
}

/// A lesson that draws a picture, in a window as a real one is, where
/// the menus are the system's: the picture read while nothing asks the
/// window what's in it, then its plan shown. Every step finds what it
/// presses (the Layers panel's Add and Reference Image…, each part's
/// thread chosen by the teacher's own hand, its tool, View › Zoom to
/// Fit from the window's own menus drawn for the lesson), each part is
/// drawn in the thread named for it, and a second such lesson finds
/// its controls as the first did.
#[test]
fn a_picture_lesson_finds_its_controls_and_draws_each_part_in_its_thread() {
    let folder = std::env::temp_dir().join(format!("broidy-window-picture-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("house.png");
    std::fs::write(&file, house().png()).unwrap();
    let file = file.canonicalize().unwrap();
    let mut window = Window::new(MenuBar::Systems);
    for round in 0..2 {
        assert!(
            !window.said,
            "nothing asks the window what's in it before the picture is read"
        );
        let read = window.app.reference_shapes(json!({"path": file})).expect("read");
        let read: Value = serde_json::from_str(&read).unwrap();
        window.steps(3);
        assert!(!window.said, "reading a picture asks nothing of the window");
        let parts = read["shapes"].as_array().expect("its parts").clone();
        assert_eq!(parts.len(), 3, "{read}");
        let plan = &read["reference_drawing"];
        let needed = plan["captions_needed"].as_u64().expect("how many captions") as usize;
        // (Laid already the second time: no caption for laying it.)
        assert_eq!(needed, 4 - round, "{plan}");
        let captions: Vec<String> = (1..=needed).map(|k| format!("Caption {k}.")).collect();
        let before = window.app.persons_design().objects.len();
        let told =
            window.taught(json!({"title": "A house", "reference_drawing": {"id": plan["id"], "captions": captions}}));
        let told = told.unwrap_or_else(|why| panic!("round {round}: {why}"));
        assert!(told.contains(&format!("{needed} steps")), "{told}");
        let design = window.app.persons_design().clone();
        assert_eq!((design.references.len(), design.objects.len()), (1, before + 3));
        for (k, part) in parts.iter().enumerate() {
            let object = &design.objects[before + k];
            assert_eq!(part["thread_color"], json!(object.thread.to_hex()), "{part}");
            let b = object.path.tight_bounds();
            let planned: Vec<f64> = (0..4).map(|at| part["box_mm"][at].as_f64().unwrap()).collect();
            let drawn = [b.min.x, b.min.y, b.max.x, b.max.y];
            assert!(
                drawn.iter().zip(&planned).all(|(a, b)| (a - b).abs() <= 0.05),
                "{drawn:?} {part}"
            );
        }
        window.stop();
        window.steps(3);
        assert!(!window.said, "with no lesson open the window isn't asked what's in it");
        // (The second reads the picture where it's laid.)
        if round == 0 {
            let laid = design.references[0].id.0;
            let again = window
                .app
                .reference_shapes(json!({"reference": laid}))
                .expect("read where it lies");
            let again: Value = serde_json::from_str(&again).unwrap();
            assert_eq!(again["reference_drawing"]["captions_needed"], 3, "{again}");
        }
    }
    let _ = std::fs::remove_dir_all(&folder);
}

/// A ball's radius, mm, and how far its inner lines bulge from its
/// middle: it's cut in three segments by two lines from pole to pole.
const BALL: f64 = 20.0;
const INNER: f64 = BALL / 3.0;

/// A place on a line from the ball's top pole to its bottom one that
/// bulges `bulge` mm sideways: so many degrees round from the top.
fn on_ball(bulge: f64, degrees: f64) -> [f64; 2] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let hundredth = |mm: f64| (mm * 100.0).round() / 100.0;
    [hundredth(bulge * sin), hundredth(-BALL * cos)]
}

/// A segment of the ball as a teacher would write it by hand: its
/// thread, the Curvature tool, a click on the top pole and a second to
/// make it a corner, a point every 30° down one side, the bottom pole
/// and its corner, a point every 30° up the other side, and a click on
/// the first point to close it.
fn segment(say: &str, thread: &str, down: f64, up: f64) -> Value {
    let click = |at: [f64; 2]| json!({"click": {"mm": at}});
    let mut actions = vec![
        json!({"key": "Escape"}),
        json!({"thread": thread}),
        json!({"tool": "Curvature"}),
    ];
    actions.extend([click(on_ball(0.0, 0.0)), click(on_ball(0.0, 0.0))]);
    actions.extend((1..=5).map(|k| click(on_ball(down, 30.0 * f64::from(k)))));
    actions.extend([click(on_ball(0.0, 180.0)), click(on_ball(0.0, 180.0))]);
    actions.extend((1..=5).rev().map(|k| click(on_ball(up, 30.0 * f64::from(k)))));
    actions.push(click(on_ball(0.0, 0.0)));
    json!({"say": say, "do": actions})
}

/// The ball's lesson: three segments side by side, each closed on its
/// first point with a corner at each pole, neighbours sharing the points
/// of the line between them; then a border round each, made from the
/// segment itself by the Border tool.
fn ball() -> Value {
    json!({"title": "A beach ball", "steps": [
        segment("The left segment: a point every 30° round it, a corner at each pole.", "#c8102e", -BALL, -INNER),
        segment("The middle one shares the left one's inner points.", "#f6c324", -INNER, INNER),
        segment("And the right segment closes the ball.", "#1d2f5f", INNER, BALL),
        {"say": "A border round each segment, made from the segment itself.", "do": [
            {"tool": "Border"},
            {"click": {"object": "Fill 1"}},
            {"click": {"object": "Fill 2"}},
            {"click": {"object": "Fill 3"}},
        ]},
    ]})
}

/// How far a place is from a line of the ball that bulges `bulge` mm.
fn off_the_ball(at: broidy_engine::geom::Point, bulge: f64) -> f64 {
    (0..=3600)
        .map(|k| {
            let (sin, cos) = (f64::from(k) * 0.05).to_radians().sin_cos();
            (at.x - bulge * sin).hypot(at.y + BALL * cos)
        })
        .fold(f64::INFINITY, f64::min)
}

/// A lesson written by hand that draws well, in a window as a real one
/// is: a ball of three segments, each an outline placed point by point
/// with Curvature. Each comes out one closed object with its corners at
/// the poles and nowhere else, within 0.4 mm of the curves meant (a
/// ball 40 mm across, a point every 30°); neighbours meet along the
/// line they share, with no gap and nothing laid over anything; and
/// the Border tool sews a border round each from the segment itself.
#[test]
fn a_ball_drawn_point_by_point_keeps_to_its_curves_and_its_segments_meet() {
    let mut window = Window::new(MenuBar::Systems);
    let told = window.taught(ball()).unwrap_or_else(|why| panic!("{why}"));
    assert!(told.starts_with("The lesson was shown: 4 steps"), "{told}");
    let design = window.app.persons_design().clone();
    let kinds: Vec<&str> = design.objects.iter().map(|object| object.stitch.kind()).collect();
    assert_eq!(kinds, ["fill", "fill", "fill", "border", "border", "border"]);
    let sides = [(-BALL, -INNER), (-INNER, INNER), (INNER, BALL)];
    let mut worst: f64 = 0.0;
    for (object, (down, up)) in design.objects.iter().zip(sides) {
        let [outline] = &object.path.subpaths[..] else {
            panic!("{}: not one outline", object.name)
        };
        assert!(outline.closed, "{} isn't closed", object.name);
        let anchors = outline.anchors();
        assert_eq!(anchors.len(), 12, "{}", object.name);
        let corners: Vec<[f64; 2]> = (anchors.iter().filter(|anchor| anchor.corner))
            .map(|anchor| [anchor.at.x.round(), anchor.at.y.round()])
            .collect();
        assert_eq!(corners, [[0.0, -BALL], [0.0, BALL]], "{}", object.name);
        for at in outline.flatten(0.01) {
            let off = off_the_ball(at, down).min(off_the_ball(at, up));
            worst = worst.max(off);
            assert!(off < 0.4, "{} is {off:.2} mm off its curve at {at:?}", object.name);
        }
    }
    // (How near, for whoever reads the test's output.)
    println!("the ball's outlines keep within {worst:.3} mm of the curves meant");
    // Neighbours share a line: every place along the middle segment's
    // outline is on the left one's or the right one's.
    let outline = |k: usize| design.objects[k].path.subpaths[0].clone();
    for at in outline(1).flatten(0.01) {
        let near = [0, 2].map(|k| outline(k).nearest(at).map_or(f64::INFINITY, |(_, _, far)| far));
        assert!(
            near[0].min(near[1]) < 0.02,
            "a gap or an overlap of {near:?} mm at {at:?}"
        );
    }
    // The borders are the segments' own outlines, not drawn by hand.
    for k in 0..3 {
        let border = &design.objects[3 + k];
        for flat in border.path.flatten(0.05) {
            for at in flat.points.iter().step_by(4) {
                let far = outline(k).nearest(*at).map_or(f64::INFINITY, |(_, _, far)| far);
                assert!(
                    far < 1.0,
                    "{} is {far:.2} mm from {}",
                    border.name,
                    design.objects[k].name
                );
            }
        }
    }
}

/// The Pen, in a lesson written by hand: a click for each corner and a
/// click on the first point to close makes one closed shape with
/// straight sides through exactly those places; and a drag in place of
/// a click bends the line there.
#[test]
fn the_pen_draws_straight_sides_and_closes_on_its_first_point() {
    let mut window = Window::new(MenuBar::InWindow);
    let told = window.taught(json!({"title": "A sail", "steps": [
        {"say": "Three corners, and back to the first.", "do": [
            {"key": "Escape"},
            {"tool": "Pen"},
            {"click": {"mm": [-10, 15]}},
            {"click": {"mm": [10, 15]}},
            {"click": {"mm": [-10, -20]}},
            {"click": {"mm": [-10, 15]}},
        ]},
        {"say": "A line that bends where the Pen is dragged.", "do": [
            {"tool": "Pen"},
            {"click": {"mm": [15, 15]}},
            {"drag": {"from": {"mm": [25, 0]}, "to": {"mm": [25, -8]}}},
            {"click": {"mm": [15, -15]}},
            {"key": "Enter"},
        ]},
    ]}));
    let told = told.unwrap_or_else(|why| panic!("{why}"));
    assert!(told.starts_with("The lesson was shown: 2 steps"), "{told}");
    let design = window.app.persons_design().clone();
    assert_eq!(design.objects.len(), 2, "{told}");
    let sail = &design.objects[0].path.subpaths[0];
    assert!(sail.closed);
    let corners: Vec<[f64; 2]> = (sail.flatten(0.01).iter())
        .map(|at| [(at.x * 10.0).round() / 10.0, (at.y * 10.0).round() / 10.0])
        .collect();
    assert_eq!(
        corners[..3],
        [[-10.0, 15.0], [10.0, 15.0], [-10.0, -20.0]],
        "{corners:?}"
    );
    assert!(corners.len() <= 4, "straight sides: {corners:?}");
    // The dragged point bends the line: it's no longer three places.
    let line = &design.objects[1].path.subpaths[0];
    assert!(!line.closed);
    assert!(line.flatten(0.01).len() > 6, "{:?}", line.flatten(0.01));
}

/// A square 30 mm across, drawn and picked, and its width set to 50 in
/// the Transform panel: a click on the panel's Width field, and typing.
fn widened() -> Value {
    json!({"title": "50 mm wide", "steps": [
        {"say": "A square.", "do": [
            {"tool": "Rectangle"},
            {"drag": {"from": {"mm": [-15, -15]}, "to": {"mm": [15, 15]}}},
        ]},
        {"say": "Pick it.", "do": [{"tool": "Select"}, {"click": {"object": "Fill 1"}}]},
        {"say": "Its width is typed in the Transform panel.", "do": [
            {"click": {"label": "Width", "panel": "Transform", "kind": "field"}},
            {"type": "50"},
        ]},
    ]})
}

/// How wide the design's one object is, mm.
fn width(window: &Window) -> f64 {
    let design = window.app.persons_design();
    assert_eq!(design.objects.len(), 1);
    design.objects[0].path.tight_bounds().width()
}

/// As a real trial of the teacher went (2026-12-21, asked how a shape
/// is made 50 mm wide): in a window 1280 by 820 with the panels of a
/// first opening down its side (Layers, Sequence, Stitch, Document) and
/// the Agent panel shown, on a screen drawn 120 times a second, the
/// Transform panel the teacher opened showed a row or two, its Width
/// field was scrolled out of sight, and the lesson stopped there
/// ("out of sight where it is, and scrolling didn't bring it into
/// view: the panel is too short for it now"), leaving its agent to fold
/// a panel, which took it a call more and the person a stop. The panel
/// wasn't too short: the wheel was turned 40 points a frame, which a
/// window takes over the frames that follow, so the field went by and
/// back and was never still in sight. (At the 20 frames a second of the
/// other tests, and of a lesson's rehearsal, it happened to stop there.)
#[test]
fn a_field_scrolled_out_of_sight_in_a_short_panel_is_reached_at_120_frames_a_second() {
    for speed in [1.0, 2.0, 8.0] {
        let mut window = Window::with(MenuBar::Systems, Settings::at_first(), egui::vec2(1280.0, 820.0));
        window.app.settings.lesson_speed = speed;
        window.tick = 1.0 / 120.0;
        if !window.app.panel_shown(Panel::Assistant) {
            let ctx = window.ctx.clone();
            window.app.run(Command::Panel(Panel::Assistant), &ctx);
        }
        window.steps(3);
        let told = window
            .taught(widened())
            .unwrap_or_else(|why| panic!("at {speed}: {why}"));
        assert!(told.starts_with("The lesson was shown: 3 steps"), "{told}");
        // (As wide as was typed, to what the panel measures by: the
        // stitches at its edge.)
        assert!(
            (width(&window) - 50.0).abs() < 0.6,
            "at {speed}: {} mm wide",
            width(&window)
        );
        // And the field is whole in what its panel shows, not a sliver
        // of it at the edge.
        let screen = window.screen();
        assert!(screen.contains("Width (field: 50 mm)"), "at {speed}: {screen}");
    }
}

/// A lesson types into a field whether or not the window has the keys:
/// the person may have gone to another program while it plays, and the
/// teacher's hand is its own. (The real trials' window was shown
/// without the keys, and a width typed there was never taken, the
/// lesson saying all the while that every step was shown.)
#[test]
fn a_lesson_types_into_a_field_in_a_window_without_the_keys() {
    let mut window = Window::new(MenuBar::InWindow);
    window.focused = false;
    window.steps(3);
    let told = window.taught(widened()).unwrap_or_else(|why| panic!("{why}"));
    assert!(told.starts_with("The lesson was shown: 3 steps"), "{told}");
    assert!((width(&window) - 50.0).abs() < 0.6, "{} mm wide", width(&window));
}

/// What the guide says of three things a real teacher got wrong is so,
/// in a lesson written as it says: a slice of a circle drawn with
/// Curvature has straight sides between its corners and a round edge
/// through the points between them; a generator's drag is its box from
/// corner to corner, and what it makes is sewn in its own threads
/// whatever thread is in hand; and words typed after a click with the
/// Type tool are set about the click.
#[test]
fn a_slice_a_flower_and_words_come_out_as_the_guide_says() {
    let mut window = Window::new(MenuBar::InWindow);
    let told = window.taught(json!({"title": "As the guide says", "steps": [
        {"say": "A slice of a circle, its tip at the left.", "do": [
            {"thread": "Red"},
            {"tool": "Curvature"},
            {"click": {"mm": [-20, 0]}}, {"click": {"mm": [-20, 0]}},
            {"click": {"mm": [-20, -30]}}, {"click": {"mm": [-20, -30]}},
            {"click": {"mm": [-5, -25.98]}},
            {"click": {"mm": [5.98, -15]}},
            {"click": {"mm": [10, 0]}}, {"click": {"mm": [10, 0]}},
            {"click": {"mm": [-20, 0]}},
        ]},
        {"say": "A flower, from corner to corner.", "do": [
            {"key": "Escape"},
            {"tool": "Flower Generator"},
            {"drag": {"from": {"mm": [15, -40]}, "to": {"mm": [45, -10]}}},
        ]},
        {"say": "A name.", "do": [
            {"key": "Escape"},
            {"tool": "Type"},
            {"click": {"mm": [0, 30]}},
            {"type": "Maria"},
            {"key": "Escape"},
        ]},
    ]}));
    let told = told.unwrap_or_else(|why| panic!("{why}"));
    assert!(told.starts_with("The lesson was shown: 3 steps"), "{told}");
    let design = window.app.persons_design().clone();
    // The slice: one closed outline of five points, three of them
    // corners; from each corner to the next with nothing between, a
    // straight side; between the two ends of its round edge, the circle
    // 30 mm about its tip.
    let [slice] = &design.objects[0].path.subpaths[..] else {
        panic!("not one outline")
    };
    assert!(slice.closed);
    let anchors = slice.anchors();
    assert_eq!(anchors.len(), 5, "{anchors:?}");
    let corners: Vec<[f64; 2]> = (anchors.iter().filter(|anchor| anchor.corner))
        .map(|anchor| [anchor.at.x.round(), anchor.at.y.round()])
        .collect();
    assert_eq!(corners, [[-20.0, 0.0], [-20.0, -30.0], [10.0, 0.0]]);
    let mut worst: f64 = 0.0;
    for at in slice.flatten(0.01) {
        let straight = (at.x + 20.0).abs().min(at.y.abs());
        let round = ((at.x + 20.0).hypot(at.y) - 30.0).abs();
        worst = worst.max(straight.min(round));
    }
    println!("the slice keeps within {worst:.3} mm of its sides and its curve");
    assert!(worst < 0.6, "{worst:.2} mm off");
    // The flower: as large as the box dragged, and none of it red.
    let red = design.objects[0].thread;
    let (words, flower) = design.objects[1..].split_last().expect("the words, and a flower");
    assert!(flower.len() > 3, "{told}");
    let around = (flower.iter().map(|part| part.path.tight_bounds()))
        .reduce(|all, part| all.union(part))
        .expect("its parts");
    for (drawn, dragged) in [around.min.x, around.min.y, around.max.x, around.max.y]
        .iter()
        .zip([15.0, -40.0, 45.0, -10.0])
    {
        assert!((drawn - dragged).abs() < 0.6, "the flower's box: {around:?}");
    }
    assert!(flower.iter().all(|part| part.thread != red), "{told}");
    // The words: about the click, across and down.
    assert_eq!(words.lettering.as_ref().map(|set| set.text.as_str()), Some("Maria"));
    let about = words.path.tight_bounds();
    assert!(about.center().x.abs() < 1.0, "{about:?}");
    assert!(about.min.y < 30.0 && 30.0 < about.max.y, "{about:?}");
    assert!((about.center().y - 30.0).abs() < 2.0, "{about:?}");
}

/// Words a lesson types on the cloth are sewn as its `type` enters
/// them, by the keys that sew them there; Enter, a key of the lesson's
/// own, starts a line of them as a person's does and sews nothing: the
/// Escape after it gives them up.
#[test]
fn a_lessons_type_sews_the_words_it_types_on_the_cloth_and_its_enter_starts_a_line_of_them() {
    let mut window = Window::new(MenuBar::InWindow);
    let told = window.taught(json!({"title": "Lines", "steps": [
        {"say": "A name, entered.", "do": [
            {"tool": "Type"},
            {"click": {"mm": [0, -20]}},
            {"type": "Ana"},
            {"key": "Escape"},
        ]},
        {"say": "Another, left at Enter and given up.", "do": [
            {"click": {"mm": [0, 20]}},
            {"type": "Bia", "enter": false},
            {"key": "Enter"},
            {"key": "Escape"},
        ]},
    ]}));
    let told = told.unwrap_or_else(|why| panic!("{why}"));
    assert!(told.starts_with("The lesson was shown: 2 steps"), "{told}");
    let design = window.app.persons_design().clone();
    let said: Vec<&str> = (design.objects.iter())
        .filter_map(|object| object.lettering.as_ref())
        .map(|set| set.text.as_str())
        .collect();
    assert_eq!(said, ["Ana"], "{told}");
}

/// As a real teacher wrote a beach ball's first slice (the trial of
/// 2026-12-21, its third round): the thread and the Curvature tool
/// taken in one step, and the outline in the next, begun with two
/// clicks on its first point for a corner there. At the fastest pace,
/// in a window drawn 120 times a second, those two clicks were lost:
/// the outline began at its second point, the click meant to close it
/// placed one more, and the slice was left an open line in the thread
/// of the next. At any pace and any rate it's the slice that was
/// written: one closed outline, its first point a corner.
#[test]
fn an_outline_begun_with_a_corner_at_the_start_of_a_step_keeps_its_first_point() {
    for (speed, tick) in [(8.0, 1.0 / 120.0), (8.0, FRAME), (1.0, 1.0 / 120.0)] {
        let mut window = Window::new(MenuBar::Systems);
        window.app.settings.lesson_speed = speed;
        window.tick = tick;
        let told = window.taught(json!({"title": "A slice", "steps": [
            {"say": "The thread, and the tool.", "do": [
                {"key": "Escape"},
                {"thread": "Red"},
                {"tool": "Curvature"},
            ]},
            {"say": "Round the slice, a corner at its tip and at each end of its arc.", "do": [
                {"click": {"mm": [0, 0]}}, {"click": {"mm": [0, 0]}},
                {"click": {"mm": [30, 0]}}, {"click": {"mm": [30, 0]}},
                {"click": {"mm": [28.2, 10.3]}},
                {"click": {"mm": [23, 19.3]}},
                {"click": {"mm": [15, 26]}}, {"click": {"mm": [15, 26]}},
                {"click": {"mm": [0, 0]}},
            ]},
        ]}));
        let told = told.unwrap_or_else(|why| panic!("at {speed}, {tick}: {why}"));
        let design = window.app.persons_design().clone();
        assert_eq!(design.objects.len(), 1, "at {speed}, {tick}: {told}");
        let slice = &design.objects[0];
        assert_eq!(slice.stitch.kind(), "fill", "at {speed}, {tick}: {told}");
        let [outline] = &slice.path.subpaths[..] else {
            panic!("not one outline")
        };
        assert!(outline.closed, "at {speed}, {tick}: {told}");
        let corners: Vec<[f64; 2]> = (outline.anchors().iter().filter(|anchor| anchor.corner))
            .map(|anchor| [anchor.at.x.round(), anchor.at.y.round()])
            .collect();
        assert_eq!(
            corners,
            [[0.0, 0.0], [30.0, 0.0], [15.0, 26.0]],
            "at {speed}, {tick}: {told}"
        );
    }
}

/// A slider is set to a number by how far along its range the number
/// is: a star's points, 3 to 30, are made seven by a drag to 4/27 of the
/// way along "Points", and five again by one to 2/27. (A real teacher's
/// lesson, 2026-12-21: 0.1 of the way made a star of four points, 0.16
/// one of six and 0.13 one of five, the place being taken across the
/// whole of the slider where its knob stops half its own width short of
/// each end.)
#[test]
fn a_slider_is_set_to_the_number_its_share_of_the_range_says() {
    let mut window = Window::new(MenuBar::InWindow);
    let star = |points: f64, left: f64| {
        json!({"say": "So many points, and a star.", "do": [
            {"tool": "Star"},
            {"drag": {
                "from": {"label": "Points", "kind": "slider"},
                "to": {"label": "Points", "kind": "slider", "at": [(points - 3.0) / 27.0, 0.5]},
            }},
            {"drag": {"from": {"mm": [left, 0]}, "to": {"mm": [left, -15]}}},
        ]})
    };
    let mut steps = Vec::new();
    let wanted = [7.0, 5.0, 3.0, 30.0, 12.0];
    for (k, points) in wanted.iter().enumerate() {
        steps.push(star(*points, -36.0 + 18.0 * k as f64));
    }
    let told = window.taught(json!({"title": "Stars", "steps": steps}));
    let told = told.unwrap_or_else(|why| panic!("{why}"));
    let design = window.app.persons_design().clone();
    let points: Vec<f64> = (design.objects.iter())
        .map(|object| object.path.subpaths[0].anchors().len() as f64 / 2.0)
        .collect();
    assert_eq!(points, wanted, "{told}");
}

// --- a step checks that what it did took --------------------------------------------

/// What a lesson that can't go on is told: it was stopped, and why.
fn stopped(window: &mut Window, lesson: Value) -> String {
    match window.taught(lesson) {
        Ok(told) => {
            let design = window.app.persons_design();
            let there: Vec<String> = (design.objects.iter())
                .map(|object| format!("{} ({})", object.name, object.stitch.kind()))
                .collect();
            panic!("every step was said to be shown: {told}\nwith: {there:?}")
        }
        Err(why) => why,
    }
}

/// Typing with no field clicked first goes nowhere: the step stops
/// there, where it once went on and the lesson said it was shown. (As
/// the real trials' lesson did, 2026-12-21: a width typed that no field
/// took, "every step was shown", and the circle as wide as before.)
#[test]
fn typing_that_no_field_takes_stops_the_step() {
    let mut window = Window::new(MenuBar::InWindow);
    let why = stopped(
        &mut window,
        json!({"title": "Typed nowhere", "steps": [
            {"say": "A square.", "do": [
                {"tool": "Rectangle"},
                {"drag": {"from": {"mm": [-15, -15]}, "to": {"mm": [15, 15]}}},
            ]},
            {"say": "Its width, typed with no field clicked.", "do": [{"key": "Escape"}, {"type": "50"}]},
        ]}),
    );
    assert!(why.starts_with("Step 2, action 2:"), "{why}");
    assert!(why.contains("No field has the keys"), "{why}");
    assert!(why.contains("Step 1 is done"), "{why}");
}

/// A field that goes back to what it held once Enter is pressed didn't
/// take what was typed: the step stops there and says what the field
/// holds.
#[test]
fn a_field_that_goes_back_to_what_it_held_stops_the_step() {
    let mut window = Window::new(MenuBar::InWindow);
    let mut lesson = widened();
    lesson["steps"][2]["do"][1] = json!({"type": "wide", "enter": true});
    let why = stopped(&mut window, lesson);
    assert!(why.starts_with("Step 3, action 2:"), "{why}");
    assert!(why.contains("\"Width\"") && why.contains("went back to"), "{why}");
    assert!((width(&window) - 30.0).abs() < 0.6, "{} mm wide", width(&window));
    // And a number typed and entered is taken, and the lesson goes on.
    let mut window = Window::new(MenuBar::InWindow);
    let mut lesson = widened();
    lesson["steps"][2]["do"][1] = json!({"type": "50", "enter": true});
    let told = window.taught(lesson).unwrap_or_else(|why| panic!("{why}"));
    assert!(told.starts_with("The lesson was shown: 3 steps"), "{told}");
    assert!((width(&window) - 50.0).abs() < 0.6, "{} mm wide", width(&window));
}

/// A drag with a tool that draws, which left nothing drawn, stops the
/// step: a rectangle dragged no way at all.
#[test]
fn a_drag_that_draws_nothing_stops_the_step() {
    let mut window = Window::new(MenuBar::InWindow);
    let why = stopped(
        &mut window,
        json!({"title": "Nothing drawn", "steps": [
            {"say": "A rectangle of no size.", "do": [
                {"tool": "Rectangle"},
                {"drag": {"from": {"mm": [5, 5]}, "to": {"mm": [5.02, 5.02]}}},
            ]},
        ]}),
    );
    assert!(why.starts_with("Step 1, action 2:"), "{why}");
    assert!(why.contains("drew nothing"), "{why}");
}

/// An outline placed point by point that's ended with too few points to
/// be one leaves nothing: the step stops there. (A corner's two clicks
/// taken for a double click ended a real lesson's outline so, and the
/// lesson went on to draw the rest of it as another.)
#[test]
fn an_outline_ended_with_nothing_drawn_stops_the_step() {
    let mut window = Window::new(MenuBar::InWindow);
    let why = stopped(
        &mut window,
        json!({"title": "One point", "steps": [
            {"say": "One point, and Enter.", "do": [
                {"tool": "Curvature"},
                {"click": {"mm": [0, 0]}},
                {"key": "Enter"},
            ]},
        ]}),
    );
    assert!(why.starts_with("Step 1, action 3:"), "{why}");
    assert!(why.contains("ended with nothing drawn"), "{why}");
    let mut window = Window::new(MenuBar::InWindow);
    let why = stopped(
        &mut window,
        json!({"title": "Clicked twice", "steps": [
            {"say": "A point clicked twice at once.", "do": [
                {"tool": "Pen"},
                {"click": {"mm": [0, 0]}, "double": true},
            ]},
        ]}),
    );
    assert!(why.starts_with("Step 1, action 2:"), "{why}");
    assert!(why.contains("ended with nothing drawn"), "{why}");
}

/// A click on an object that picks another, which lies over it there,
/// stops the step and says which was picked.
#[test]
fn a_click_that_picks_another_object_stops_the_step() {
    let squares = || {
        json!({"say": "A square, and a smaller one on it.", "do": [
            {"tool": "Rectangle"},
            {"drag": {"from": {"mm": [-20, -20]}, "to": {"mm": [20, 20]}}},
            {"drag": {"from": {"mm": [-8, -8]}, "to": {"mm": [8, 8]}}},
        ]})
    };
    let mut window = Window::new(MenuBar::InWindow);
    let why = stopped(
        &mut window,
        json!({"title": "Under another", "steps": [
            squares(),
            {"say": "The larger one, clicked in its middle.", "do": [
                {"tool": "Select"},
                {"click": {"object": "Fill 1", "at": [0.5, 0.5]}},
            ]},
        ]}),
    );
    assert!(why.starts_with("Step 2, action 2:"), "{why}");
    assert!(
        why.contains("didn't pick \"Fill 1\"") && why.contains("\"Fill 2\""),
        "{why}"
    );
    // (Where the lesson leaves the spot to the app, it's one that picks it.)
    let mut window = Window::new(MenuBar::InWindow);
    let told = window.taught(json!({"title": "Under another", "steps": [
        squares(),
        {"say": "The larger one.", "do": [{"tool": "Select"}, {"click": {"object": "Fill 1"}}]},
    ]}));
    let told = told.unwrap_or_else(|why| panic!("{why}"));
    assert!(told.starts_with("The lesson was shown: 2 steps"), "{told}");
}

/// A stitch chosen in the Stitch panel that what's picked can't be sewn
/// as stops the step: a straight line has nothing to fill.
#[test]
fn a_stitch_that_doesnt_take_stops_the_step() {
    let line = |kind: &str| {
        json!({"title": "A line", "steps": [
            {"say": "A straight line.", "do": [
                {"tool": "Line"},
                {"drag": {"from": {"mm": [-20, 0]}, "to": {"mm": [20, 0]}}},
            ]},
            {"say": "Pick it.", "do": [{"tool": "Select"}, {"click": {"object": 0}}]},
            {"say": "Its stitch.", "do": [{"click": {"label": kind, "panel": "Stitch"}}]},
        ]})
    };
    let mut window = Window::new(MenuBar::InWindow);
    let why = stopped(&mut window, line("Fill"));
    assert!(why.starts_with("Step 3, action 1:"), "{why}");
    assert!(why.contains("isn't sewn as \"Fill\""), "{why}");
    // And one it can be sewn as is taken, and the lesson goes on.
    let mut window = Window::new(MenuBar::InWindow);
    let told = window.taught(line("Satin")).unwrap_or_else(|why| panic!("{why}"));
    assert!(told.starts_with("The lesson was shown: 3 steps"), "{told}");
    assert_eq!(window.app.persons_design().objects[0].stitch.kind(), "satin");
}

/// The Border tool clicked where there's nothing to sew a border round
/// makes nothing: the step stops there.
#[test]
fn a_border_clicked_on_nothing_stops_the_step() {
    let mut window = Window::new(MenuBar::InWindow);
    let why = stopped(
        &mut window,
        json!({"title": "No border", "steps": [
            {"say": "A square.", "do": [
                {"tool": "Rectangle"},
                {"drag": {"from": {"mm": [-15, -15]}, "to": {"mm": [15, 15]}}},
            ]},
            {"say": "A border, clicked beside it.", "do": [{"tool": "Border"}, {"click": {"mm": [40, 40]}}]},
        ]}),
    );
    assert!(why.starts_with("Step 2, action 2:"), "{why}");
    assert!(why.contains("made no border"), "{why}");
}

// --- the bar under the cloth, in what the screen says ---------------------------------

/// The bar under the cloth, as `screen` says it: `None` where it says
/// there's none.
fn bar_under(screen: &str) -> Option<&str> {
    assert!(
        screen.contains("under the cloth"),
        "nothing is said of the bar under the cloth: {screen}"
    );
    screen.lines().find(|line| line.starts_with("The bar under the cloth"))
}

/// What a teacher reads with `screen` listed the tools' bar, the panels
/// and what's open over the rest, and never the bar under the cloth,
/// where the tool in hand keeps how it draws: a real teacher asked for a
/// star of five points (2026-12-21) couldn't read that Points stood at
/// five already, and set it. `screen` lists that bar now, each control
/// with where it stands, a slider with what it goes from and to; says
/// so where there's none; and lists the bar of what's picked in its
/// place, as the window has it.
#[test]
fn the_screen_lists_the_bar_under_the_cloth_with_where_each_control_stands() {
    let mut window = Window::new(MenuBar::InWindow);
    // The Select tool with nothing picked has none.
    let screen = window.screen();
    assert_eq!(bar_under(&screen), None, "{screen}");
    assert!(screen.contains("No bar is under the cloth"), "{screen}");
    // The Star tool's: how many points, on a slider, and where it stands.
    let star = json!({"steps": [{"say": "The Star tool.", "do": [{"tool": "Star"}]}]});
    window.taught(star).unwrap_or_else(|why| panic!("{why}"));
    let screen = window.screen();
    let bar = bar_under(&screen).unwrap_or_else(|| panic!("{screen}")).to_string();
    assert!(bar.starts_with("The bar under the cloth (the Star tool's): "), "{bar}");
    assert!(bar.contains("Points: 5 (slider: 5, from 3 to 30)"), "{bar}");
    assert!(bar.contains("Inner radius"), "{bar}");
    // Set by a lesson, it says what it was set to.
    let seven = json!({"steps": [{"say": "Seven points.", "do": [{"drag": {
        "from": {"label": "Points", "kind": "slider"},
        "to": {"label": "Points", "kind": "slider", "at": [4.0 / 27.0, 0.5]},
    }}]}]});
    window.taught(seven).unwrap_or_else(|why| panic!("{why}"));
    let screen = window.screen();
    let bar = bar_under(&screen).unwrap_or_else(|| panic!("{screen}")).to_string();
    assert!(bar.contains("Points: 7 (slider: 7, from 3 to 30)"), "{bar}");
    // (Once only: it's no panel's, and isn't said to be open over the rest.)
    assert_eq!(screen.matches("Points: 7").count(), 1, "{screen}");
    // The Polygon tool's, in its place.
    let polygon = json!({"steps": [{"say": "The Polygon tool.", "do": [{"tool": "Polygon"}]}]});
    window.taught(polygon).unwrap_or_else(|why| panic!("{why}"));
    let screen = window.screen();
    let bar = bar_under(&screen).unwrap_or_else(|| panic!("{screen}")).to_string();
    assert!(
        bar.starts_with("The bar under the cloth (the Polygon tool's): "),
        "{bar}"
    );
    assert!(bar.contains("Sides: 6 (slider: 6, from 3 to 20)"), "{bar}");
    assert!(!bar.contains("Points"), "{bar}");
    // Something drawn and picked with Select: the bar of what's picked.
    let picked = json!({"steps": [{"say": "A square, picked.", "do": [
        {"tool": "Rectangle"},
        {"drag": {"from": {"mm": [-15, -15]}, "to": {"mm": [15, 15]}}},
        {"tool": "Select"},
        {"click": {"object": "Fill 1"}},
    ]}]});
    window.taught(picked).unwrap_or_else(|why| panic!("{why}"));
    let screen = window.screen();
    let bar = bar_under(&screen).unwrap_or_else(|| panic!("{screen}")).to_string();
    assert!(bar.starts_with("The bar under the cloth (of what's picked): "), "{bar}");
    assert!(bar.contains("Center in hoop (button)"), "{bar}");
    assert!(!bar.contains("slider"), "{bar}");
    // In Teaching Mode what's picked has no bar (things are shown how
    // there, not done at a press): that's what is said, not that
    // nothing's picked that has one. (A real teacher's `screen`, with a
    // circle picked: "Picked: Fill 1", and "nothing's picked that has
    // one" five lines on.)
    window.app.panels.assistant.teaches(true);
    let screen = window.screen();
    assert_eq!(bar_under(&screen), None, "{screen}");
    assert!(screen.contains("Picked: Fill 1"), "{screen}");
    assert!(
        screen.contains("No bar is under the cloth now: what's picked has its bar only out of Teaching Mode"),
        "the screen says that nothing's picked that has a bar: {screen}"
    );
}
