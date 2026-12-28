//! Teaching Mode's lessons that draw a picture: a picture read into the
//! parts someone would draw (`reference_shapes`), the plan made of them,
//! and `teach` with `reference_drawing`, which shows the plan a few
//! captions at a time, the app supplying every click.
//!
//! A call is handed over as the server's own hands it; no server
//! listens and no agent runs. Time is the harness's. Nothing here
//! reaches the network, a dialog, the clipboard or the settings of
//! whoever runs it: every picture is drawn here, in code, and every
//! file is in a folder of the test's own.

use broidy_desktop::app::{App, Command, MenuBar};
use broidy_desktop::clipboard::Clipboard;
use broidy_desktop::rehearsal::Means;
use broidy_desktop::settings::Settings;
use broidy_desktop::teacher::State;
use broidy_engine::raster::Raster;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

/// A frame of the harness, seconds.
const FRAME: f32 = 0.05;

type Answer = Receiver<Result<String, String>>;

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
/// rehearsed first.
fn quick<'a>() -> Harness<'a, App> {
    harness_with(egui::Theme::Light, at(8.0), false)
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

fn teach(harness: &mut Harness<'_, App>, lesson: Value) -> Answer {
    let call = app(harness).teach(lesson);
    harness.step();
    call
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

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("broidy-drawing-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

// --- pictures, drawn here -----------------------------------------------------------------------

const WHITE: [f64; 3] = [255.0, 255.0, 255.0];
const RED: [f64; 3] = [200.0, 30.0, 40.0];
const BLUE: [f64; 3] = [20.0, 60.0, 160.0];
const GREEN: [f64; 3] = [40.0, 140.0, 70.0];
const YELLOW: [f64; 3] = [240.0, 200.0, 30.0];

/// A picture drawn by `at` (a color for a place), its edges softened as
/// a drawing program's are.
fn painted(wide: u32, tall: u32, at: impl Fn(f64, f64) -> [f64; 3]) -> Raster {
    Raster::from_fn(wide, tall, |x, y| {
        let mut sum = [0.0; 3];
        for k in 0..9 {
            let color = at(
                f64::from(x) + (f64::from(k % 3) + 0.5) / 3.0,
                f64::from(y) + (f64::from(k / 3) + 0.5) / 3.0,
            );
            for (sum, part) in sum.iter_mut().zip(color) {
                *sum += part / 9.0;
            }
        }
        [sum[0] as u8, sum[1] as u8, sum[2] as u8, 255]
    })
}

fn inside(ring: &[(f64, f64)], x: f64, y: f64) -> bool {
    (0..ring.len()).fold(false, |inside, k| {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        inside ^ ((a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0))
    })
}

/// A drop: a disc with a tip drawn out of it, upwards.
fn in_drop(x: f64, y: f64, middle: (f64, f64), far: f64, tip: f64) -> bool {
    let (dx, dy) = (x - middle.0, y - middle.1);
    if dx.hypot(dy) <= far {
        return true;
    }
    // (Between the two lines from the tip that touch the disc.)
    let half = (far / tip).asin();
    let (ux, uy) = (dx, dy + tip);
    uy > 0.0 && (ux / uy).atan().abs() <= half && uy <= tip * half.cos().powi(2)
}

/// A house: blue walls, a red roof, a yellow sun and a green drop, on
/// white. 240 by 180.
fn house() -> Raster {
    let roof = [(30.0, 80.0), (140.0, 80.0), (85.0, 30.0)];
    painted(240, 180, move |x, y| {
        if (40.0..130.0).contains(&x) && (80.0..160.0).contains(&y) {
            BLUE
        } else if inside(&roof, x, y) {
            RED
        } else if (x - 190.0).hypot(y - 45.0) <= 22.0 {
            YELLOW
        } else if in_drop(x, y, (190.0, 130.0), 22.0, 50.0) {
            GREEN
        } else {
            WHITE
        }
    })
}

/// A star of so many tips.
fn star(middle: (f64, f64), far: f64, near: f64, tips: usize) -> Vec<(f64, f64)> {
    (0..tips * 2)
        .map(|k| {
            let from = if k % 2 == 0 { far } else { near };
            let turn = (k as f64 * 180.0 / tips as f64 - 90.0).to_radians();
            (middle.0 + from * turn.cos(), middle.1 + from * turn.sin())
        })
        .collect()
}

/// The picture written as a PNG in a folder of the test's own.
fn written(folder: &Path, name: &str, picture: &Raster) -> PathBuf {
    let file = folder.join(name);
    std::fs::write(&file, picture.png()).unwrap();
    file.canonicalize().unwrap()
}

/// Reads a picture as an agent from outside does: the answer, as it's
/// given.
fn shapes(harness: &mut Harness<'_, App>, asked: Value) -> Value {
    let said = app(harness).reference_shapes(asked).expect("read");
    serde_json::from_str(&said).unwrap_or_else(|why| panic!("{why}: {said}"))
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or_else(|| panic!("a number: {value}"))
}

fn boxed(value: &Value) -> [f64; 4] {
    [0, 1, 2, 3].map(|k| number(&value[k]))
}

/// The boxes of the design's objects, in sewing order.
fn drawn(harness: &mut Harness<'_, App>) -> Vec<[f64; 4]> {
    (app(harness).persons_design().objects.iter())
        .map(|object| {
            let b = object.path.tight_bounds();
            [b.min.x, b.min.y, b.max.x, b.max.y]
        })
        .collect()
}

fn near(a: [f64; 4], b: [f64; 4], by: f64) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= by)
}

/// A caption for each of so many steps.
fn captions(count: usize) -> Vec<String> {
    (1..=count).map(|k| format!("Caption {k}.")).collect()
}

// --- the picture read ---------------------------------------------------------------------------

/// `reference_shapes` answers the parts of a picture, each with the tool
/// that draws it, its thread and where it goes, and a plan to draw them;
/// and changes nothing.
#[test]
fn a_picture_is_read_into_its_parts_and_a_plan_and_nothing_is_changed() {
    let folder = folder("read");
    let file = written(&folder, "house.png", &house());
    let mut harness = quick();
    let read = shapes(&mut harness, json!({"path": file}));
    // Laid as Reference Image… lays it: as large as goes whole in the
    // hoop with 5 mm to spare, its middle at the hoop's.
    let hoop = app(&mut harness).persons_design().hoop;
    let wide = (hoop.width - 10.0).min((hoop.height - 10.0) * 240.0 / 180.0);
    let size = [number(&read["picture_mm"][0]), number(&read["picture_mm"][1])];
    assert!(
        (size[0] - wide).abs() < 0.05 && (size[1] - wide * 0.75).abs() < 0.05,
        "{size:?}"
    );
    let place = boxed(&read["where"]["box_mm"]);
    assert!(
        near(place, [-wide / 2.0, -wide * 0.375, wide / 2.0, wide * 0.375], 0.05),
        "{place:?}"
    );
    assert_eq!(read["picture"], json!(file), "{read}");
    // Its four parts, from the back to the front, numbered from 1.
    let parts = read["shapes"].as_array().unwrap();
    let kinds: Vec<&str> = parts.iter().map(|part| part["draw"].as_str().unwrap()).collect();
    let mut sorted = kinds.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, ["ellipse", "path", "path", "rectangle"], "{read}");
    assert_eq!(read["left_out"], 0);
    let scale = wide / 240.0;
    for (k, part) in parts.iter().enumerate() {
        assert_eq!(part["n"], k + 1);
        let b = boxed(&part["box_mm"]);
        let want = match (
            part["draw"].as_str().unwrap(),
            part["points_mm"].as_array().map(Vec::len),
        ) {
            ("rectangle", None) => [40.0, 80.0, 130.0, 160.0],
            ("ellipse", None) => [168.0, 23.0, 212.0, 67.0],
            ("path", Some(3)) => [30.0, 30.0, 140.0, 80.0],
            ("path", Some(_)) => [168.0, 80.0, 212.0, 152.0],
            other => panic!("{other:?}: {part}"),
        };
        let want = [
            want[0] * scale - wide / 2.0,
            want[1] * scale - wide * 0.375,
            want[2] * scale - wide / 2.0,
            want[3] * scale - wide * 0.375,
        ];
        assert!(near(b, want, 0.5), "{b:?} {want:?}: {part}");
        assert!(
            part["thread"].as_str().is_some_and(|thread| !thread.is_empty()),
            "{part}"
        );
        assert!(
            part["color"].as_str().is_some_and(|color| color.starts_with('#')),
            "{part}"
        );
        assert!(number(&part["area_mm2"]) > 10.0);
    }
    // The roof's three points are corners; the drop has one, its tip.
    let roof = parts
        .iter()
        .find(|part| part["points_mm"].as_array().is_some_and(|p| p.len() == 3));
    assert_eq!(roof.unwrap()["corner_points"], json!([1, 2, 3]), "{read}");
    let drop = (parts.iter())
        .find(|part| part["points_mm"].as_array().is_some_and(|p| p.len() > 3))
        .unwrap();
    assert_eq!(drop["corner_points"].as_array().unwrap().len(), 1, "{drop}");
    // Four threads, each its own.
    let mut threads: Vec<&str> = parts.iter().map(|part| part["thread"].as_str().unwrap()).collect();
    threads.sort_unstable();
    threads.dedup();
    assert_eq!(threads.len(), 4, "{read}");
    // The plan: a part each, and a caption for each and for the picture
    // brought in.
    let plan = &read["reference_drawing"];
    assert!(plan["id"].as_str().is_some_and(|id| !id.is_empty()), "{plan}");
    assert_eq!(plan["captions_needed"], 5, "{plan}");
    let planned = plan["parts"].as_array().unwrap();
    assert_eq!(planned.len(), 4);
    for (part, planned) in parts.iter().zip(planned) {
        assert_eq!((&part["n"], &part["thread"]), (&planned["n"], &planned["thread"]));
        let tool = match part["draw"].as_str().unwrap() {
            "rectangle" => "Rectangle",
            "ellipse" => "Ellipse",
            _ => "Curvature",
        };
        assert_eq!(planned["tool"], tool, "{planned}");
    }
    assert_eq!(plan["too_small_to_fit"], json!([]));
    assert!(
        read["how"]
            .as_str()
            .is_some_and(|how| how.contains("reference_drawing")),
        "{read}"
    );
    // Nothing of the design's has changed, and nothing is shown.
    let app = app(&mut harness);
    let design = app.persons_design();
    assert!(design.objects.is_empty() && design.references.is_empty());
    assert!(!app.document().can_undo() && !app.document().unsaved());
    assert!(app.lesson().is_none() && app.early_picture().is_none());
    // `colors` and `most` are kept to what they may be.
    let fewer = shapes(&mut harness, json!({"path": file, "most": 2}));
    assert_eq!(fewer["shapes"].as_array().unwrap().len(), 2);
    assert_eq!(fewer["left_out"], 2);
    assert_ne!(fewer["reference_drawing"]["id"], plan["id"]);
    let all = shapes(&mut harness, json!({"path": file, "most": 400, "colors": 6}));
    assert_eq!(all["shapes"].as_array().unwrap().len(), 4);
    let _ = std::fs::remove_dir_all(&folder);
}

/// A picture's file is read from where a person keeps pictures, as a
/// picture and nothing else: each other thing is refused in words that
/// say why, with nothing read into the app.
#[test]
fn a_file_that_is_no_picture_or_is_out_of_bounds_is_refused() {
    let folder = folder("door");
    let file = written(&folder, "house.png", &house());
    let mut harness = quick();
    let refused = |harness: &mut Harness<'_, App>, asked: Value| -> String {
        let why = app(harness).reference_shapes(asked.clone()).expect_err("refused");
        assert!(app(harness).drawing_plan().is_none(), "a plan was made of {asked}");
        why
    };
    // Nothing named, or both.
    let why = refused(&mut harness, json!({}));
    assert!(why.contains("`path`") && why.contains("`reference`"), "{why}");
    let why = refused(&mut harness, json!({"path": file, "reference": 1}));
    assert!(why.contains("one of"), "{why}");
    // No file there, and a path that isn't whole.
    let why = refused(&mut harness, json!({"path": folder.join("none.png")}));
    assert!(why.contains("There's no file at"), "{why}");
    let why = refused(&mut harness, json!({"path": "house.png"}));
    assert!(why.contains("whole path"), "{why}");
    // A folder, and a file that isn't named as a picture.
    let why = refused(&mut harness, json!({"path": folder}));
    assert!(why.contains("There's no file at"), "{why}");
    std::fs::write(folder.join("notes.txt"), "not a picture").unwrap();
    let why = refused(&mut harness, json!({"path": folder.join("notes.txt")}));
    assert!(why.contains("png") && why.contains("jpg"), "{why}");
    // One named as a picture that isn't one.
    std::fs::write(folder.join("words.png"), "not a picture either").unwrap();
    let why = refused(&mut harness, json!({"path": folder.join("words.png")}));
    assert!(why.contains("isn't a picture"), "{why}");
    // One too large to be read (nothing of it is: its size is asked).
    let large = std::fs::File::create(folder.join("large.png")).unwrap();
    large.set_len(broidy_desktop::drawing::MOST_FILE + 1).unwrap();
    drop(large);
    let why = refused(&mut harness, json!({"path": folder.join("large.png")}));
    assert!(why.contains("32 MB"), "{why}");
    // One in a folder that's hidden, and one reached by a link out of
    // where it's named.
    std::fs::create_dir_all(folder.join(".hidden")).unwrap();
    std::fs::copy(&file, folder.join(".hidden/house.png")).unwrap();
    let why = refused(&mut harness, json!({"path": folder.join(".hidden/house.png")}));
    assert!(why.contains("hidden"), "{why}");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(folder.join(".hidden/house.png"), folder.join("link.png")).unwrap();
        let why = refused(&mut harness, json!({"path": folder.join("link.png")}));
        assert!(why.contains("hidden"), "{why}");
    }
    // The system's own folders.
    for path in ["/etc/hosts", "/usr/share/house.png", "/System/Library/house.png"] {
        let why = refused(&mut harness, json!({"path": path}));
        assert!(!why.is_empty());
    }
    // What's asked for that can't be: too few colors, a picture that
    // isn't laid.
    let why = refused(&mut harness, json!({"path": file, "colors": 1}));
    assert!(why.contains("2 to 10"), "{why}");
    let why = refused(&mut harness, json!({"reference": 3}));
    assert!(why.contains("no reference picture"), "{why}");
    // And a picture with nothing in it to draw.
    let blank = written(&folder, "blank.png", &painted(60, 40, |_, _| WHITE));
    let why = refused(&mut harness, json!({"path": blank}));
    assert!(why.contains("nothing to draw"), "{why}");
    let design = app(&mut harness).persons_design();
    assert!(design.objects.is_empty() && design.references.is_empty());
    let _ = std::fs::remove_dir_all(&folder);
}

// --- the plan -----------------------------------------------------------------------------------

/// The places a plan's steps click on the cloth for part `n`, in order.
fn clicks(harness: &mut Harness<'_, App>, n: u64) -> Vec<[f64; 2]> {
    let plan = app(harness).drawing_plan().expect("a plan");
    (plan.steps.iter())
        .filter(|step| step.part == Some(n as usize))
        .flat_map(|step| step.step["do"].as_array().unwrap().clone())
        .filter_map(|action| {
            let at = action.get("click")?.get("mm")?;
            Some([number(&at[0]), number(&at[1])])
        })
        .collect()
}

/// A plan clicks every listed point, clicks a second time on exactly the
/// listed corners, and closes on the first point.
#[test]
fn a_plan_clicks_every_point_again_on_each_corner_and_closes_on_the_first() {
    let folder = folder("plan");
    let file = written(&folder, "house.png", &house());
    let mut harness = quick();
    let read = shapes(&mut harness, json!({"path": file}));
    for part in read["shapes"].as_array().unwrap() {
        let n = part["n"].as_u64().unwrap();
        let clicked = clicks(&mut harness, n);
        let Some(points) = part["points_mm"].as_array() else {
            // A rectangle or an ellipse is one drag across its box.
            assert!(clicked.is_empty(), "{part}");
            let plan = app(&mut harness).drawing_plan().unwrap();
            let step = (plan.steps.iter()).find(|step| step.part == Some(n as usize)).unwrap();
            let drags: Vec<&Value> = (step.step["do"].as_array().unwrap().iter())
                .filter_map(|action| action.get("drag"))
                .collect();
            assert_eq!(drags.len(), 1, "{}", step.step);
            let b = boxed(&part["box_mm"]);
            let (from, to) = (&drags[0]["from"]["mm"], &drags[0]["to"]["mm"]);
            let dragged = [number(&from[0]), number(&from[1]), number(&to[0]), number(&to[1])];
            assert!(near(dragged, b, 0.011), "{dragged:?} {b:?}");
            continue;
        };
        let corners: Vec<u64> = (part["corner_points"].as_array().unwrap().iter())
            .map(|corner| corner.as_u64().unwrap())
            .collect();
        let at = |k: usize| [number(&points[k][0]), number(&points[k][1])];
        let mut want: Vec<[f64; 2]> = Vec::new();
        for k in 0..points.len() {
            want.push(at(k));
            if corners.contains(&(k as u64 + 1)) {
                want.push(at(k));
            }
        }
        want.push(at(0));
        assert_eq!(clicked.len(), want.len(), "{clicked:?} {want:?}");
        for (clicked, want) in clicked.iter().zip(&want) {
            assert!((clicked[0] - want[0]).abs() < 0.011 && (clicked[1] - want[1]).abs() < 0.011);
        }
    }
    // Each part's thread is one action of its first step, the thread
    // named for it by its color, before its tool: the teacher's own hand
    // finds it. Nothing presses the thread's button or types for it.
    let plan = app(&mut harness).drawing_plan().unwrap().clone();
    for part in read["shapes"].as_array().unwrap() {
        let n = part["n"].as_u64().unwrap() as usize;
        let actions: Vec<Value> = (plan.steps.iter())
            .filter(|step| step.part == Some(n))
            .flat_map(|step| step.step["do"].as_array().unwrap().clone())
            .collect();
        let threads: Vec<usize> = (0..actions.len())
            .filter(|at| actions[*at].get("thread").is_some())
            .collect();
        assert_eq!(threads.len(), 1, "{actions:?}");
        assert_eq!(actions[threads[0]]["thread"], part["thread_color"], "{part}");
        let tool = (actions.iter()).position(|action| action.get("tool").is_some());
        assert!(tool.is_some_and(|tool| tool == threads[0] + 1), "{actions:?}");
        let pressed = (actions.iter()).any(|action| action["click"] == "Thread color" || action.get("type").is_some());
        assert!(!pressed, "{actions:?}");
    }
    // Step 1 lays the picture, from the Layers panel's own list, and
    // every step is within what a step may hold.
    assert_eq!(plan.steps[0].part, None);
    let first = plan.steps[0].step["do"].to_string();
    assert!(
        first.contains("Reference Image") && first.contains("house.png"),
        "{first}"
    );
    assert!(
        plan.steps
            .iter()
            .all(|step| step.step["do"].as_array().unwrap().len() <= 30)
    );
    assert_eq!(plan.steps.len(), 5);
    let _ = std::fs::remove_dir_all(&folder);
}

/// A ragged outline is drawn with more than 24 points, over more than
/// one step: the steps before its last have captions of the app's own.
#[test]
fn a_ragged_outline_takes_more_points_and_more_than_one_step() {
    let folder = folder("ragged");
    let tips = star((120.0, 90.0), 80.0, 50.0, 14);
    let picture = painted(240, 180, move |x, y| if inside(&tips, x, y) { BLUE } else { WHITE });
    let file = written(&folder, "star.png", &picture);
    let mut harness = quick();
    let read = shapes(&mut harness, json!({"path": file}));
    let parts = read["shapes"].as_array().unwrap();
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0]["points_mm"].as_array().unwrap().len(), 28, "{read}");
    assert_eq!(read["reference_drawing"]["captions_needed"], 2);
    let plan = app(&mut harness).drawing_plan().unwrap();
    let steps: Vec<_> = plan.steps.iter().filter(|step| step.part == Some(1)).collect();
    assert!(steps.len() > 1, "{}", steps.len());
    assert!(
        steps
            .iter()
            .rev()
            .skip(1)
            .all(|step| !step.last && step.step["say"].is_string())
    );
    assert!(steps.last().unwrap().last);
    assert_eq!(clicks(&mut harness, 1).len(), 28 * 2 + 1);
    // Shown, it's one outline of twenty-eight points.
    let id = read["reference_drawing"]["id"].clone();
    let call = teach(
        &mut harness,
        json!({"reference_drawing": {"id": id, "captions": captions(2)}}),
    );
    answered(&mut harness, &call, 900.0).expect("shown");
    let design = app(&mut harness).persons_design();
    assert_eq!(design.objects.len(), 1);
    let outline = &design.objects[0].path.subpaths;
    assert_eq!(
        (outline.len(), outline[0].segments.len(), outline[0].closed),
        (1, 28, true)
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// A busy picture is planned within 45 steps: the smallest parts are
/// left out of the plan and named, and the largest is kept.
#[test]
fn a_busy_picture_is_planned_within_45_steps_and_keeps_its_largest_part() {
    let folder = folder("busy");
    // Thirty stars of eight tips, each a little larger than the one
    // before: two steps apiece.
    let stars: Vec<Vec<(f64, f64)>> = (0..30)
        .map(|k| {
            let middle = (50.0 + 100.0 * (k % 6) as f64, 50.0 + 100.0 * (k / 6) as f64);
            star(middle, 30.0 + 0.5 * k as f64, 16.0 + 0.3 * k as f64, 8)
        })
        .collect();
    let picture = painted(600, 500, move |x, y| {
        match stars.iter().any(|star| inside(star, x, y)) {
            true => RED,
            false => WHITE,
        }
    });
    let file = written(&folder, "stars.png", &picture);
    let mut harness = quick();
    let read = shapes(&mut harness, json!({"path": file, "most": 40}));
    assert_eq!(read["shapes"].as_array().unwrap().len(), 30, "{}", read["left_out"]);
    let plan = &read["reference_drawing"];
    let steps = app(&mut harness).drawing_plan().unwrap().steps.len();
    assert!((43..=45).contains(&steps), "{steps}");
    let left: Vec<u64> = (plan["too_small_to_fit"].as_array().unwrap().iter())
        .map(|n| n.as_u64().unwrap())
        .collect();
    let kept: Vec<u64> = (plan["parts"].as_array().unwrap().iter())
        .map(|part| part["n"].as_u64().unwrap())
        .collect();
    assert_eq!(kept.len() + left.len(), 30);
    assert!(!left.is_empty() && kept.len() >= 20, "{plan}");
    assert_eq!(plan["captions_needed"], kept.len() + 1);
    // The parts left out are smaller than every one kept.
    let area = |n: u64| number(&read["shapes"][n as usize - 1]["area_mm2"]);
    let least = kept.iter().map(|&n| area(n)).fold(f64::INFINITY, f64::min);
    assert!(left.iter().all(|&n| area(n) <= least), "{plan}");
    let largest = (1..=30).max_by(|&a, &b| area(a).total_cmp(&area(b))).unwrap();
    assert!(kept.contains(&largest));
    let _ = std::fs::remove_dir_all(&folder);
}

// --- the lesson ---------------------------------------------------------------------------------

/// `teach` with `reference_drawing` lays the picture and draws each part
/// where the picture has it, in its thread: the app's own clicks, and
/// the agent's captions.
#[test]
fn a_picture_lesson_draws_each_part_where_the_picture_has_it() {
    let folder = folder("lesson");
    let file = written(&folder, "house.png", &house());
    let mut harness = quick();
    let read = shapes(&mut harness, json!({"path": file}));
    let id = read["reference_drawing"]["id"].clone();
    let call = teach(
        &mut harness,
        json!({"title": "A house", "reference_drawing": {"id": id, "captions": captions(5)}}),
    );
    let said = answered(&mut harness, &call, 900.0).expect("shown");
    assert!(said.contains("5 steps"), "{said}");
    harness.run_steps(2);
    let standing = app(&mut harness).lesson().expect("a lesson");
    assert_eq!((standing.step, standing.steps, standing.state), (5, 5, State::Done));
    // The picture, where it was said it would be laid.
    let design = app(&mut harness).persons_design().clone();
    assert_eq!((design.references.len(), design.objects.len()), (1, 4));
    let place = design.references[0].place;
    let (corner, other) = (
        place.apply(broidy_engine::geom::pt(0.0, 0.0)),
        place.apply(broidy_engine::geom::pt(1.0, 1.0)),
    );
    let laid = boxed(&read["where"]["box_mm"]);
    assert!(near([corner.x, corner.y, other.x, other.y], laid, 0.02));
    // Each part where it was said it would be, in the thread named.
    let boxes = drawn(&mut harness);
    for (k, part) in read["shapes"].as_array().unwrap().iter().enumerate() {
        assert!(near(boxes[k], boxed(&part["box_mm"]), 0.05), "{:?} {part}", boxes[k]);
        let color = design.objects[k].thread.to_hex();
        assert_eq!(part["thread_color"], json!(color), "{part}");
        let closed = design.objects[k].path.subpaths.iter().all(|subpath| subpath.closed);
        assert!(closed, "{part}");
    }
    // Each step is one change of theirs to take back.
    assert!(app(&mut harness).document().can_undo());
    // The cloth is looked at whole again.
    let said = guided(&mut harness, Some("screen"));
    assert!(
        said.contains("house") && said.contains("reference 1") && said.contains("plan"),
        "{said}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// With a maker's chart in use, each part's thread is that chart's
/// nearest, named with the chart, and the plan chooses it in one action
/// (`thread`): the teacher's own hand finds it in the list, searching
/// where it's out of sight. The plan itself types nothing.
#[test]
fn on_a_makers_chart_each_part_is_drawn_in_that_charts_thread() {
    let folder = folder("chart");
    let file = written(&folder, "house.png", &house());
    let chart = broidy_desktop::threads::charts()[1].0;
    let mut settings = at(8.0);
    settings.browses(chart);
    let mut harness = harness_with(egui::Theme::Light, settings, false);
    let read = shapes(&mut harness, json!({"path": file}));
    for part in read["shapes"].as_array().unwrap() {
        assert!(part["thread"].as_str().unwrap().starts_with(chart), "{part}");
    }
    let plan = app(&mut harness).drawing_plan().expect("a plan").clone();
    let actions: Vec<Value> = (plan.steps.iter())
        .flat_map(|step| step.step["do"].as_array().unwrap().clone())
        .collect();
    let chosen: Vec<&Value> = actions.iter().filter_map(|action| action.get("thread")).collect();
    let colors: Vec<&Value> = (read["shapes"].as_array().unwrap().iter())
        .map(|part| &part["thread_color"])
        .collect();
    assert_eq!(chosen, colors, "a thread chosen for each part, by its color");
    assert!(
        !actions.iter().any(|action| action.get("type").is_some()),
        "nothing is typed by the plan"
    );
    let id = read["reference_drawing"]["id"].clone();
    let call = teach(
        &mut harness,
        json!({"reference_drawing": {"id": id, "captions": captions(5)}}),
    );
    answered(&mut harness, &call, 900.0).expect("shown");
    let design = app(&mut harness).persons_design().clone();
    assert_eq!(design.objects.len(), 4);
    for (k, part) in read["shapes"].as_array().unwrap().iter().enumerate() {
        assert_eq!(part["thread_color"], json!(design.objects[k].thread.to_hex()), "{part}");
    }
    let _ = std::fs::remove_dir_all(&folder);
}

/// Captions are given a few at a time: none is refused, too many are
/// refused with how many are left, a draft of only some is refused; and
/// later parts join the same lesson.
#[test]
fn captions_are_given_a_few_at_a_time_and_later_parts_join_the_lesson() {
    let folder = folder("captions");
    let file = written(&folder, "house.png", &house());
    let mut harness = quick();
    let read = shapes(&mut harness, json!({"path": file}));
    let id = read["reference_drawing"]["id"].clone();
    let drawing = |captions: Vec<String>| json!({"id": id, "captions": captions});
    let refused = |harness: &mut Harness<'_, App>, lesson: Value| -> String {
        let call = teach(harness, lesson);
        let why = call.try_recv().expect("answered at once").expect_err("refused");
        assert!(app(harness).lesson().is_none());
        why
    };
    let why = refused(&mut harness, json!({"reference_drawing": drawing(Vec::new())}));
    assert!(why.contains("`captions`"), "{why}");
    let why = refused(&mut harness, json!({"reference_drawing": drawing(captions(6))}));
    assert!(why.contains("6 captions") && why.contains("5 are left"), "{why}");
    let why = refused(
        &mut harness,
        json!({"draft": true, "reference_drawing": drawing(captions(2))}),
    );
    assert!(why.contains("`draft`") && why.contains("5"), "{why}");
    let why = refused(
        &mut harness,
        json!({"reference_drawing": {"id": "none", "captions": captions(5)}}),
    );
    assert!(why.contains("reference_shapes"), "{why}");
    let why = refused(
        &mut harness,
        json!({"from": 2, "reference_drawing": drawing(captions(5))}),
    );
    assert!(why.contains("`from`"), "{why}");
    let why = refused(
        &mut harness,
        json!({"reference_drawing": drawing(captions(2)), "steps": [{"say": "And look."}]}),
    );
    assert!(why.contains("last captions"), "{why}");
    let why = refused(
        &mut harness,
        json!({"reference_drawing": drawing(vec![String::new(), "Two.".into()])}),
    );
    assert!(why.contains("Caption 1"), "{why}");
    // Two of the five: the picture and the first part, with more to
    // come. Answered at once, saying what's left.
    let call = teach(
        &mut harness,
        json!({"title": "A house", "reference_drawing": drawing(captions(2))}),
    );
    let said = answered(&mut harness, &call, 30.0).expect("begun");
    assert!(said.contains("3 captions") && said.contains("part 2"), "{said}");
    // (What's still to send is captions: the answer doesn't speak of
    // steps to write, nor of `more`, which a picture's lesson hasn't.)
    assert!(said.contains("write the captions that follow now"), "{said}");
    assert!(!said.contains("`more`") && !said.contains("write the steps"), "{said}");
    until(&mut harness, State::Done, 300.0);
    let standing = app(&mut harness).lesson().expect("a lesson");
    assert_eq!((standing.step, standing.steps), (2, 2));
    assert_eq!(app(&mut harness).persons_design().objects.len(), 1);
    // Too many for what's left.
    let call = teach(&mut harness, json!({"reference_drawing": drawing(captions(4))}));
    let why = call.try_recv().expect("answered at once").expect_err("refused");
    assert!(why.contains("3 are left"), "{why}");
    // The rest, with a step of its own after them: the same lesson.
    let call = teach(
        &mut harness,
        json!({"reference_drawing": drawing(captions(3)), "steps": [{"say": "And that's the house."}]}),
    );
    let said = answered(&mut harness, &call, 900.0).expect("shown");
    assert!(!said.contains("left to draw"), "{said}");
    harness.run_steps(2);
    let standing = app(&mut harness).lesson().expect("a lesson");
    assert_eq!((standing.step, standing.steps, standing.state), (6, 6, State::Done));
    let design = app(&mut harness).persons_design();
    assert_eq!((design.references.len(), design.objects.len()), (1, 4));
    // And none are left to give.
    let call = teach(&mut harness, json!({"reference_drawing": drawing(captions(1))}));
    let why = call.try_recv().expect("answered at once").expect_err("refused");
    assert!(why.contains("none are left") || why.contains("None are left"), "{why}");
    let _ = std::fs::remove_dir_all(&folder);
}

/// The mark of a picture's part is the app's own to put on a step: on a
/// step of the agent's own, given after the last captions, it's nothing.
/// (With the mark taken as the app's, a step of words alone would be
/// looked at as a part that drew nothing, and stop the lesson.)
#[test]
fn a_part_mark_on_a_step_of_the_agents_own_is_nothing() {
    let folder = folder("forged");
    let file = written(&folder, "house.png", &house());
    let mut harness = quick();
    let read = shapes(&mut harness, json!({"path": file}));
    let id = read["reference_drawing"]["id"].clone();
    let b = &read["shapes"][0]["box_mm"];
    let forged = json!({"plan": id, "k": 1, "n": 1, "first": true, "last": true, "draw": "rectangle", "box_mm": b});
    let call = teach(
        &mut harness,
        json!({"title": "A house", "reference_drawing": {"id": id, "captions": captions(5)}, "steps": [
            {"say": "And that's the house.", "part": forged},
        ]}),
    );
    let said = answered(&mut harness, &call, 900.0).unwrap_or_else(|why| panic!("{why}"));
    assert!(said.contains("6 steps"), "{said}");
    harness.run_steps(2);
    let standing = app(&mut harness).lesson().expect("a lesson");
    assert_eq!((standing.step, standing.steps, standing.state), (6, 6, State::Done));
    assert_eq!(app(&mut harness).persons_design().objects.len(), 4);
    let _ = std::fs::remove_dir_all(&folder);
}

/// A part's step with a click taken out of it stops the lesson, naming
/// the part: what was drawn isn't the outline that was planned.
#[test]
fn a_part_that_comes_out_other_than_planned_stops_the_lesson_naming_it() {
    let folder = folder("spoiled");
    let file = written(&folder, "house.png", &house());
    let mut harness = quick();
    let read = shapes(&mut harness, json!({"path": file}));
    let id = read["reference_drawing"]["id"].clone();
    let roof = (read["shapes"].as_array().unwrap().iter())
        .find(|part| part["points_mm"].as_array().is_some_and(|points| points.len() == 3))
        .unwrap()["n"]
        .as_u64()
        .unwrap() as usize;
    // (The roof's second point is never placed.)
    let plan = app(&mut harness).drawing_plan_mut().expect("a plan");
    // (The lesson's step it's drawn in: the picture is laid in the first.)
    let at = plan.steps.iter().position(|step| step.part == Some(roof)).unwrap() + 1;
    let step = plan.steps.iter_mut().find(|step| step.part == Some(roof)).unwrap();
    let actions = step.step["do"].as_array_mut().unwrap();
    let clicks: Vec<usize> = (0..actions.len())
        .filter(|&k| actions[k].get("click").is_some_and(|click| click.get("mm").is_some()))
        .collect();
    actions.remove(clicks[3]);
    actions.remove(clicks[2]);
    let call = teach(
        &mut harness,
        json!({"reference_drawing": {"id": id, "captions": captions(5)}}),
    );
    let why = answered(&mut harness, &call, 900.0).expect_err("stopped");
    assert!(
        why.contains(&format!("part {roof}")) && why.contains("from_part"),
        "{why}"
    );
    // The step is taken back: the parts before it stay, and the lesson
    // waits there.
    let standing = app(&mut harness).lesson().expect("a lesson");
    assert_eq!((standing.step, standing.state), (at, State::Stopped));
    assert_eq!(app(&mut harness).persons_design().objects.len(), roof - 1);
    // Put right (read again), it goes on from that part.
    let read = shapes(&mut harness, json!({"reference": 1}));
    let id = read["reference_drawing"]["id"].clone();
    assert_eq!(read["reference_drawing"]["captions_needed"], 4, "{read}");
    let left = 4 - (roof - 1);
    let call = teach(
        &mut harness,
        json!({"reference_drawing": {"id": id, "captions": captions(left), "from_part": roof}}),
    );
    answered(&mut harness, &call, 900.0).expect("shown");
    let design = app(&mut harness).persons_design();
    assert_eq!((design.references.len(), design.objects.len()), (1, 4));
    let _ = std::fs::remove_dir_all(&folder);
}

// --- the picture shown early --------------------------------------------------------------------

/// A picture the Agent panel's teacher reads is shown at once, faintly,
/// where it will be laid: not in the design, and nothing to undo. The
/// lesson's first step lays the real one on the same spot. It goes when
/// the teacher's turn ends with no lesson; and none is shown for another
/// agent.
#[test]
fn the_picture_is_shown_early_for_the_panels_teacher_alone() {
    let folder = folder("early");
    let file = written(&folder, "house.png", &house());
    let mut harness = quick();
    let said = (app(&mut harness).reference_shapes_from_the_panel(json!({"path": file}))).expect("read");
    let read: Value = serde_json::from_str(&said).unwrap();
    harness.run_steps(3);
    let early = app(&mut harness).early_picture().expect("shown early");
    assert!(near(early, boxed(&read["where"]["box_mm"]), 0.02), "{early:?}");
    assert_eq!(broidy_desktop::drawing::EARLY, 0.35);
    let design = app(&mut harness).persons_design();
    assert!(design.references.is_empty() && design.objects.is_empty());
    assert!(!app(&mut harness).document().can_undo() && !app(&mut harness).document().unsaved());
    keep(&mut harness, "teaching-picture-early-light");
    // The turn over with no lesson given: it goes.
    app(&mut harness).tend_early_picture(true);
    assert!(app(&mut harness).early_picture().is_some());
    app(&mut harness).tend_early_picture(false);
    assert!(app(&mut harness).early_picture().is_none());
    // Read again and taught: the first step lays the real one there, and
    // the early one is gone.
    let said = (app(&mut harness).reference_shapes_from_the_panel(json!({"path": file}))).expect("read");
    let read: Value = serde_json::from_str(&said).unwrap();
    assert!(app(&mut harness).early_picture().is_some());
    let id = read["reference_drawing"]["id"].clone();
    let call = app(&mut harness).teach(json!({"reference_drawing": {"id": id, "captions": captions(1)}}));
    answered(&mut harness, &call, 30.0).expect("begun");
    until(&mut harness, State::Done, 300.0);
    assert!(app(&mut harness).early_picture().is_none());
    let design = app(&mut harness).persons_design();
    assert_eq!(design.references.len(), 1);
    let place = design.references[0].place;
    let corner = place.apply(broidy_engine::geom::pt(0.0, 0.0));
    assert!((corner.x - early[0]).abs() < 0.02 && (corner.y - early[1]).abs() < 0.02);
    // None for an agent that isn't the panel's teacher.
    let mut other = quick();
    shapes(&mut other, json!({"path": file}));
    other.run_steps(2);
    assert!(app(&mut other).early_picture().is_none());
    let _ = std::fs::remove_dir_all(&folder);
}

/// The guide says how a picture is laid to draw over and how an
/// outline is drawn round it by hand, as a lesson's steps: for steps of
/// an agent's own, and for what a plan's steps are seen to do.
#[test]
fn the_guide_says_how_a_picture_is_laid_and_drawn_over_by_hand() {
    let mut harness = quick();
    let by_hand = guided(&mut harness, Some("by_hand"));
    for word in [
        "Reference Image…",
        "\"file\"",
        "reference_shapes",
        "Curvature",
        "corner",
        "first point",
    ] {
        assert!(by_hand.contains(word), "no {word}: {by_hand}");
    }
    let tools = guided(&mut harness, Some("tools"));
    let curvature = tools.lines().find(|line| line.contains("Curvature")).expect("the tool");
    assert!(
        curvature.contains("corner") && curvature.contains("closes"),
        "{curvature}"
    );
}

// --- through the server -------------------------------------------------------------------------

/// Asks the test's own app's server to call a tool, at its address, a
/// port of the system's choosing. `who`: what the address says of who's
/// calling ("" for an agent from outside).
#[cfg(unix)]
fn called(harness: &mut Harness<'_, App>, who: &str, tool: &str, given: Value) -> Value {
    use std::io::{Read as _, Write as _};
    let address = app(harness).agents.address().expect("listening");
    let (host, path) = (address.strip_prefix("http://").expect("an address"))
        .split_once('/')
        .expect("a path");
    let path = match who {
        "" => path.to_string(),
        who => format!("{path}?{who}"),
    };
    let message =
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": given}});
    let (host, body) = (host.to_string(), message.to_string());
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
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let answer = asking.join().expect("answered");
    let body = &body_of(&answer);
    let answer: Value = serde_json::from_str(body).unwrap_or_else(|_| panic!("not an answer: {answer}"));
    answer["result"].clone()
}

/// `reference_shapes` called through the server (the test's own app's,
/// its settings in a folder of the test's own): the picture's file is
/// read and its parts and plan answered, for an agent from outside and
/// for the Agent panel's teacher, who alone has the picture shown
/// early; a file that may not be read is refused with why, and so is
/// anything that isn't a file's path; and the plan it answered is the
/// one `teach` then draws.
#[cfg(unix)]
#[test]
fn the_apps_server_reads_a_picture_and_teaches_its_plan() {
    let folder = folder("server");
    std::fs::write(folder.join("settings.json"), "{}").unwrap();
    let file = written(&folder, "house.png", &house());
    let mut settings = Settings::kept_in(folder.join("settings.json"));
    settings.lesson_speed = 8.0;
    let mut harness = harness_with(egui::Theme::Light, settings, false);
    app(&mut harness).agents.listen_at(0);
    let state = app(&mut harness);
    state.agents.lend(&mut state.settings);

    let answer = called(&mut harness, "", "reference_shapes", json!({"path": file}));
    assert_ne!(answer["isError"], true, "{answer}");
    let content = answer["content"].as_array().expect("content");
    let read: Value = serde_json::from_str(content[0]["text"].as_str().expect("words")).expect("the parts");
    assert_eq!(read["shapes"].as_array().map(Vec::len), Some(4), "{read}");
    let id = read["reference_drawing"]["id"].as_str().expect("a plan").to_string();
    assert_eq!(
        app(&mut harness).drawing_plan().map(|plan| plan.id.clone()),
        Some(id.clone())
    );
    // (For an agent from outside nothing is shown, and nothing changed.)
    harness.run_steps(2);
    assert!(app(&mut harness).early_picture().is_none());
    let design = app(&mut harness).persons_design();
    assert!(design.references.is_empty() && design.objects.is_empty());

    // What may not be read, and what isn't a file's path at all.
    let notes = folder.join("notes.txt");
    std::fs::write(&notes, "not a picture").unwrap();
    let hidden = folder.join(".kept");
    std::fs::create_dir_all(&hidden).unwrap();
    let inside = written(&hidden, "house.png", &house());
    for (given, word) in [
        (json!({"path": notes}), "isn't named as a picture"),
        (json!({"path": inside}), "hidden"),
        (json!({"path": "house.png"}), "whole path"),
        (json!({"path": "/etc/hosts"}), "isn't named as a picture"),
        (json!({"path": folder.join("none.png")}), "no file"),
        (json!({"url": "https://example.com/house.png"}), "no argument `url`"),
        (json!({}), "`path`"),
    ] {
        let answer = called(&mut harness, "", "reference_shapes", given.clone());
        let why = answer["content"][0]["text"].as_str().unwrap_or_default();
        assert!(answer["isError"] == true && why.contains(word), "{given}: {answer}");
    }
    // (The plan read before is still the one held.)
    assert_eq!(app(&mut harness).drawing_plan().map(|plan| plan.id.clone()), Some(id));

    // The Agent panel's teacher: the same, and the picture shown early.
    let answer = called(
        &mut harness,
        "panel=1&role=teacher",
        "reference_shapes",
        json!({"path": file, "most": 3}),
    );
    assert_ne!(answer["isError"], true, "{answer}");
    let read: Value = serde_json::from_str(answer["content"][0]["text"].as_str().expect("words")).expect("the parts");
    assert_eq!(read["shapes"].as_array().map(Vec::len), Some(3), "{read}");
    assert_eq!(read["left_out"], 1, "{read}");
    harness.run_steps(2);
    assert!(app(&mut harness).early_picture().is_some());
    app(&mut harness).tend_early_picture(true);
    app(&mut harness).tend_early_picture(false);

    // And the plan it answers is what `teach` draws, called the same way.
    let answer = called(&mut harness, "", "reference_shapes", json!({"path": file}));
    let read: Value = serde_json::from_str(answer["content"][0]["text"].as_str().expect("words")).expect("the parts");
    let id = read["reference_drawing"]["id"].clone();
    let answer = called(
        &mut harness,
        "",
        "teach",
        json!({"title": "A house", "reference_drawing": {"id": id, "captions": captions(5)}}),
    );
    assert_ne!(answer["isError"], true, "{answer}");
    let design = app(&mut harness).persons_design();
    assert_eq!((design.references.len(), design.objects.len()), (1, 4), "{answer}");
    let _ = std::fs::remove_dir_all(&folder);
}

// --- rehearsed, in Split, kept ------------------------------------------------------------------

/// The whole picture is tried out of sight on the first call, whatever
/// part of it that call shows, with the picture handed to the copy; a
/// part that can't be drawn there shows nothing.
#[test]
fn the_whole_picture_is_rehearsed_before_any_of_it_is_shown() {
    let folder = folder("rehearsed");
    let file = written(&folder, "house.png", &house());
    let mut harness = harness_with(egui::Theme::Light, at(8.0), true);
    let read = shapes(&mut harness, json!({"path": file}));
    let id = read["reference_drawing"]["id"].clone();
    // (The copy has no file to read: the picture is gone from the disk.)
    std::fs::remove_file(&file).unwrap();
    let (call, picture) =
        app(&mut harness).teach_pictured(json!({"reference_drawing": {"id": id, "captions": captions(2)}}));
    harness.step();
    assert!(app(&mut harness).preparing());
    let said = answered(&mut harness, &call, 1200.0).expect("begun");
    assert_eq!(app(&mut harness).rehearsals(), 1);
    assert!(said.contains("whole drawing"), "{said}");
    assert!(picture.lock().unwrap().is_some(), "no picture of the whole drawing");
    until(&mut harness, State::Done, 300.0);
    assert_eq!(app(&mut harness).persons_design().objects.len(), 1);
    // The rest joins with no rehearsal of its own.
    let call = teach(
        &mut harness,
        json!({"reference_drawing": {"id": id, "captions": captions(3)}}),
    );
    answered(&mut harness, &call, 900.0).expect("shown");
    assert_eq!(app(&mut harness).rehearsals(), 1);
    assert_eq!(app(&mut harness).persons_design().objects.len(), 4);

    // A part that can't be drawn: nothing is shown, and the design is
    // as it was.
    let file = written(&folder, "house.png", &house());
    let mut harness = harness_with(egui::Theme::Light, at(8.0), true);
    let read = shapes(&mut harness, json!({"path": file}));
    let id = read["reference_drawing"]["id"].clone();
    let plan = app(&mut harness).drawing_plan_mut().expect("a plan");
    let last = plan.steps.last_mut().unwrap();
    let actions = last.step["do"].as_array_mut().unwrap();
    let dragged = actions.iter().position(|action| action.get("drag").is_some());
    let clicked = actions
        .iter()
        .position(|action| action.get("click").is_some_and(|c| c.get("mm").is_some()));
    actions.remove(dragged.or(clicked).unwrap());
    let call = teach(
        &mut harness,
        json!({"reference_drawing": {"id": id, "captions": captions(2)}}),
    );
    let why = answered(&mut harness, &call, 1200.0).expect_err("not shown");
    assert!(why.contains("part 4") && why.contains("`most`"), "{why}");
    harness.run_steps(3);
    assert!(app(&mut harness).lesson().is_none());
    let design = app(&mut harness).persons_design();
    assert!(design.references.is_empty() && design.objects.is_empty());
    assert!(!app(&mut harness).document().can_undo());
    let _ = std::fs::remove_dir_all(&folder);
}

/// With `practice` the picture is laid and drawn over on the teacher's
/// copy, and the person's own design is left as it was.
#[test]
fn a_picture_lesson_in_split_is_drawn_on_the_copy() {
    let folder = folder("split");
    let file = written(&folder, "house.png", &house());
    let mut harness = quick();
    let read = shapes(&mut harness, json!({"path": file}));
    let id = read["reference_drawing"]["id"].clone();
    let call = teach(
        &mut harness,
        json!({"practice": true, "reference_drawing": {"id": id, "captions": captions(5)}}),
    );
    let said = answered(&mut harness, &call, 900.0).expect("shown");
    assert!(said.contains("on a copy"), "{said}");
    harness.run_steps(2);
    let app = app(&mut harness);
    let copy = app.teachers_copy().expect("a copy");
    assert_eq!((copy.references.len(), copy.objects.len()), (1, 4));
    let theirs = app.persons_design();
    assert!(theirs.references.is_empty() && theirs.objects.is_empty());
    let _ = std::fs::remove_dir_all(&folder);
}

/// A picture lesson the panel's teacher gives is kept with its picture:
/// opened again once the picture's own file is gone, it lays it and
/// draws over it as before.
#[test]
fn a_kept_picture_lesson_is_opened_again_with_its_picture() {
    let folder = folder("kept");
    std::fs::write(folder.join("settings.json"), "{}").unwrap();
    let mut settings = Settings::kept_in(folder.join("settings.json"));
    settings.lesson_speed = 8.0;
    let pictures = folder.join("pictures");
    std::fs::create_dir_all(&pictures).unwrap();
    let file = written(&pictures, "house.png", &house());
    let mut harness = harness_with(egui::Theme::Light, settings, false);
    let said = (app(&mut harness).reference_shapes_from_the_panel(json!({"path": file}))).expect("read");
    let read: Value = serde_json::from_str(&said).unwrap();
    let id = read["reference_drawing"]["id"].clone();
    let call = app(&mut harness)
        .teach_from_the_panel(json!({"title": "A house", "reference_drawing": {"id": id, "captions": captions(5)}}));
    harness.step();
    answered(&mut harness, &call, 900.0).expect("shown");
    harness.run_steps(2);
    harness.get_by_label("End").click();
    harness.run_steps(3);
    app(&mut harness).lessons_settled();
    let kept: Vec<PathBuf> = (std::fs::read_dir(folder.join("lessons")).unwrap().flatten())
        .map(|each| each.path())
        .collect();
    assert_eq!(kept.len(), 1, "{kept:?}");
    let lesson = kept[0].file_name().unwrap().to_string_lossy().into_owned();
    let written: Value = serde_json::from_str(&std::fs::read_to_string(kept[0].join("lesson.json")).unwrap()).unwrap();
    assert_eq!(written["steps"].as_array().unwrap().len(), 5, "{written}");
    assert_eq!(written["pictures"].as_array().unwrap().len(), 1, "{written}");
    let beside: Vec<String> = (std::fs::read_dir(&kept[0]).unwrap().flatten())
        .map(|each| each.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(beside.iter().any(|name| name.starts_with("picture-")), "{beside:?}");
    // The picture's own file gone, and a new design in front, as the
    // lesson began on: it plays again, with its picture.
    std::fs::remove_dir_all(&pictures).unwrap();
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::New, &ctx);
    harness.run_steps(3);
    assert!(app(&mut harness).persons_design().references.is_empty());
    app(&mut harness).reopen_lesson(&lesson);
    harness.run_steps(3);
    until(&mut harness, State::Done, 900.0);
    let design = app(&mut harness).persons_design();
    assert_eq!((design.references.len(), design.objects.len()), (1, 4));
    app(&mut harness).lessons_settled();
    let _ = std::fs::remove_dir_all(&folder);
}

// --- by hand ------------------------------------------------------------------------------------

/// A lesson of the agent's own steps lays a picture with the Layers
/// panel's Reference Image… and `file`: a picture `reference_shapes` has
/// read, taken in place of the system's dialog. Any other file there, or
/// `file` on any other click, is refused before anything is shown.
#[test]
fn a_lesson_of_its_own_steps_lays_a_picture_that_was_read() {
    let folder = folder("by-hand");
    let file = written(&folder, "house.png", &house());
    let other = written(&folder, "other.png", &house());
    let mut harness = quick();
    let lay = |file: &Path| {
        json!({"steps": [{"say": "Lay the picture to draw over.", "do": [
            {"panel": "Layers"},
            {"click": {"label": "Add", "panel": "Layers"}},
            {"click": "Reference Image…", "file": file},
        ]}]})
    };
    // Not read yet: refused, in words that say what to do.
    let call = teach(&mut harness, lay(&file));
    let why = call.try_recv().expect("answered at once").expect_err("refused");
    assert!(why.contains("reference_shapes"), "{why}");
    let read = shapes(&mut harness, json!({"path": file}));
    assert!(read["how"].as_str().unwrap().contains("Reference Image…"), "{read}");
    let call = teach(&mut harness, lay(&other));
    let why = call.try_recv().expect("answered at once").expect_err("refused");
    assert!(why.contains("reference_shapes"), "{why}");
    let call = teach(
        &mut harness,
        json!({"steps": [{"say": "No.", "do": [{"click": "Undo", "file": file}]}]}),
    );
    let why = call.try_recv().expect("answered at once").expect_err("refused");
    assert!(why.contains("Reference Image…"), "{why}");
    // Read: laid, as one change to take back, where it was said.
    let call = teach(&mut harness, lay(&file));
    answered(&mut harness, &call, 300.0).expect("shown");
    let design = app(&mut harness).persons_design();
    assert_eq!((design.references.len(), design.objects.len()), (1, 0));
    let corner = design.references[0].place.apply(broidy_engine::geom::pt(0.0, 0.0));
    let laid = boxed(&read["where"]["box_mm"]);
    assert!((corner.x - laid[0]).abs() < 0.02 && (corner.y - laid[1]).abs() < 0.02);
    // Without `file` the row asks for a file, which a lesson never does.
    harness.get_by_label("End").click();
    harness.run_steps(3);
    let call = teach(
        &mut harness,
        json!({"steps": [{"say": "Ask.", "do": [
            {"click": {"label": "Add", "panel": "Layers"}},
            {"click": "Reference Image…"},
        ]}]}),
    );
    let why = answered(&mut harness, &call, 300.0).expect_err("refused");
    assert!(why.contains("outside the design") || why.contains("file"), "{why}");
    assert_eq!(app(&mut harness).persons_design().references.len(), 1);
    let _ = std::fs::remove_dir_all(&folder);
}

// --- as it looks --------------------------------------------------------------------------------

/// The screens: the picture shown early, a part being drawn over it, the
/// lesson finished beside its picture, and the same in Split; light and
/// dark.
#[test]
fn picture_lesson_pictures() {
    let folder = folder("pictures");
    let file = written(&folder, "house.png", &house());
    for (theme, look) in [(egui::Theme::Light, "light"), (egui::Theme::Dark, "dark")] {
        let mut harness = harness_with(theme, at(1.0), false);
        let said = (app(&mut harness).reference_shapes_from_the_panel(json!({"path": file}))).expect("read");
        let read: Value = serde_json::from_str(&said).unwrap();
        harness.run_steps(3);
        keep(&mut harness, &format!("teaching-picture-early-{look}"));
        let id = read["reference_drawing"]["id"].clone();
        let drop = (read["shapes"].as_array().unwrap().iter())
            .position(|part| part["points_mm"].as_array().is_some_and(|points| points.len() > 3))
            .unwrap();
        let _call = teach(
            &mut harness,
            json!({"title": "A house", "reference_drawing": {"id": id, "captions": [
                "Lay the picture to draw over.",
                "Draw the first part over the picture.",
                "Then the next, in its own thread.",
                "And the next.",
                "The last part finishes the house.",
            ]}}),
        );
        // (In the middle of the drop: some of its points placed.)
        for _ in 0..20000 {
            let standing = app(&mut harness).lesson().expect("a lesson");
            if standing.step == drop + 2 && app(&mut harness).placing_points() >= 4 {
                break;
            }
            harness.step();
        }
        keep(&mut harness, &format!("teaching-picture-drawing-{look}"));
        until(&mut harness, State::Done, 2000.0);
        harness.run_steps(3);
        keep(&mut harness, &format!("teaching-picture-done-{look}"));
        harness.get_by_label("End").click();
        harness.run_steps(3);

        let mut harness = harness_with(theme, at(8.0), false);
        let read = shapes(&mut harness, json!({"path": file}));
        let id = read["reference_drawing"]["id"].clone();
        let call = teach(
            &mut harness,
            json!({"practice": true, "title": "A house", "reference_drawing": {"id": id, "captions": captions(5)}}),
        );
        answered(&mut harness, &call, 900.0).expect("shown");
        harness.run_steps(3);
        keep(&mut harness, &format!("teaching-picture-split-{look}"));
    }
    let _ = std::fs::remove_dir_all(&folder);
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
