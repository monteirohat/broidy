//! Couching, as a design is planned and written for a machine: each
//! line of yarn a block of its own with the machine stopped before it
//! and after the object, never moved in the sewing order, sewn towards
//! where it's to end without a stitch off its line.

use broidy_engine::formats::{self, Format, Op, Stream, WriteError};
use broidy_engine::geom::{Path, Point, Rect, Subpath, polyline, pt};
use broidy_engine::io;
use broidy_engine::model::{Carry, Color, CouchingStitch, Design, Object, RunStitch, Stitch};
use broidy_engine::plan::{self, StitchPlan};

const RED: Color = Color::rgb(200, 30, 30);
const BLUE: Color = Color::rgb(30, 60, 200);
/// How far a needle point may be from a line and still be on it.
const ON: f64 = 1e-6;

fn couching() -> Stitch {
    Stitch::Couching(CouchingStitch::default())
}

fn run() -> Stitch {
    Stitch::Run(RunStitch::default())
}

fn line(from: (f64, f64), to: (f64, f64)) -> Path {
    Path::line(pt(from.0, from.1), pt(to.0, to.1))
}

fn square(x: f64, y: f64, side: f64) -> Path {
    Path::rect(Rect::new(pt(x, y), pt(x + side, y + side)))
}

/// The lines an object is drawn in, a closed one back at its start.
fn lines(path: &Path) -> Vec<Vec<Point>> {
    (path.flatten(0.01).into_iter())
        .map(|flat| {
            if flat.closed {
                polyline::closed(&flat.points)
            } else {
                flat.points
            }
        })
        .collect()
}

fn off(lines: &[Vec<Point>], at: Point) -> f64 {
    (lines.iter())
        .filter_map(|line| polyline::nearest(line, at))
        .map(|near| near.distance)
        .fold(f64::INFINITY, f64::min)
}

/// The stitches across the yarn in a length of thread: those with both
/// ends off the lines.
fn bases(lines: &[Vec<Point>], sewn: &[Point]) -> usize {
    sewn.windows(2)
        .filter(|w| off(lines, w[0]) > ON && off(lines, w[1]) > ON)
        .count()
}

fn design(objects: Vec<Object>) -> Design {
    let mut design = Design::new("t");
    for object in objects {
        design.add(object);
    }
    design
}

fn every_point(sewn: &StitchPlan) -> Vec<Point> {
    sewn.runs().flat_map(|run| run.points.iter().copied()).collect()
}

fn sewn_length(sewn: &StitchPlan) -> f64 {
    sewn.runs().map(|run| run.length()).sum()
}

#[test]
fn spacing_and_width_are_sewn_within_what_the_foot_takes_whatever_is_kept() {
    let stitch = CouchingStitch {
        spacing: Some(0.4),
        width: Some(6.0),
        ..CouchingStitch::default()
    };
    assert_eq!((stitch.spacing_sewn(), stitch.width_sewn()), (1.5, 4.0));
    let usual = CouchingStitch::default();
    assert_eq!((usual.spacing_sewn(), usual.width_sewn()), (3.0, 1.8));
    let path = line((0.0, 0.0), (30.0, 0.0));
    let sewn = plan::plan(&design(vec![Object::new(
        path.clone(),
        Stitch::Couching(stitch.clone()),
        RED,
    )]));
    let points = every_point(&sewn);
    assert_eq!(bases(&lines(&path), &points), 20);
    assert!(points.iter().all(|at| off(&lines(&path), *at) <= 2.0 + 1e-9));
    // What's kept is as it was: it's only sewn within the range.
    assert_eq!((stitch.spacing, stitch.width), (Some(0.4), Some(6.0)));
}

#[test]
fn each_line_of_yarn_is_a_block_with_the_machine_stopped_before_it_and_after_the_object() {
    let mut two = line((0.0, 0.0), (30.0, 0.0));
    two.subpaths.extend(line((0.0, 10.0), (30.0, 10.0)).subpaths);
    let after = line((0.0, 20.0), (30.0, 20.0));
    let made = design(vec![
        Object::new(two.clone(), couching(), RED),
        Object::new(after, run(), RED),
    ]);
    let sewn = plan::plan(&made);
    assert_eq!(sewn.blocks.len(), 3);
    assert!(sewn.blocks.iter().all(|block| block.color == RED));
    // (Nothing's sewn before the first line: no stop there.)
    assert!(!sewn.blocks[0].stop_before && sewn.blocks[1].stop_before && sewn.blocks[2].stop_before);
    let drawn = lines(&two);
    for (k, block) in sewn.blocks[..2].iter().enumerate() {
        assert_eq!(block.runs.len(), 1, "{k}");
        let points = &block.runs[0].points;
        assert_eq!(bases(&drawn[k..=k], points), 10, "{k}");
        assert_eq!(points[0], drawn[k][0], "{k}");
        assert_eq!(*points.last().unwrap(), drawn[k][1], "{k}");
    }
    // In the machine's commands: two stops, each right after a cut.
    let stream = Stream::from_plan(&sewn, made.settings.lock, Format::Pes.max_step());
    let stops: Vec<usize> = (stream.commands.iter().enumerate())
        .filter(|(_, command)| command.op == Op::ColorChange)
        .map(|(at, _)| at)
        .collect();
    assert_eq!(stops.len(), 2);
    assert!(stops.iter().all(|at| stream.commands[at - 1].op == Op::Trim));
    assert_eq!(stream.colors, vec![RED, RED, RED]);
    // And a file of them read back has the same three blocks.
    let read = formats::read(
        &formats::write(&sewn, Format::Pes, made.settings.lock).unwrap(),
        Format::Pes,
    )
    .unwrap();
    assert_eq!(read.blocks.len(), 3);
    assert!(read.blocks[1].stop_before && read.blocks[2].stop_before);
}

#[test]
fn every_line_of_yarn_is_tied_in_and_off_as_any_length_of_thread_is() {
    // Decided here, where what was built from didn't say: the tacking
    // is tied where each line starts and before each cut, as every
    // length of thread is, so it can't come undone; the ties lie along
    // the line itself, under the yarn.
    let path = line((0.0, 0.0), (30.0, 0.0));
    let made = design(vec![Object::new(path.clone(), couching(), RED)]);
    let sewn = plan::plan(&made);
    let lock = made.settings.lock;
    assert!(lock.stitches > 0);
    let tied = Stream::from_plan(&sewn, lock, Format::Pes.max_step());
    let bare = Stream::from_plan(&sewn, broidy_engine::model::Lock::NONE, Format::Pes.max_step());
    assert_eq!(bare.count(Op::Stitch), every_point(&sewn).len());
    assert_eq!(
        tied.count(Op::Stitch),
        bare.count(Op::Stitch) + 2 * lock.stitches as usize
    );
    // The first of them and the last are on the line.
    let stitches: Vec<&formats::Command> = tied.commands.iter().filter(|c| c.op == Op::Stitch).collect();
    let ties = lock.stitches as usize;
    for command in stitches[..=ties].iter().chain(&stitches[stitches.len() - ties..]) {
        assert_eq!(command.y, 0, "{command:?}");
    }
}

#[test]
fn a_couched_object_is_sewn_where_its_listed_whatever_the_order_is_bettered_by() {
    let rows = |settings: &dyn Fn(&mut Design)| {
        let mut made = design(
            (0..5)
                .map(|k| {
                    let path = line((0.0, 10.0 * f64::from(k)), (30.0, 10.0 * f64::from(k)));
                    Object::new(path, if k % 2 == 0 { couching() } else { run() }, RED)
                })
                .collect(),
        );
        settings(&mut made);
        made
    };
    for made in [rows(&|_| {}), rows(&|made| made.settings.group_threads = true)] {
        let sewn = plan::plan(&made);
        assert_eq!(sewn.blocks.len(), 5);
        for (k, block) in sewn.blocks.iter().enumerate() {
            assert_eq!(block.runs.len(), 1, "{k}");
            assert!((block.runs[0].points[0].y - 10.0 * k as f64).abs() < 1.0, "{k}");
            assert_eq!(block.stop_before, k > 0, "{k}");
        }
        // Nor is it moved by the orders a design can be put in.
        let listed: Vec<_> = made.objects.iter().map(|object| object.id).collect();
        assert_eq!(plan::order::shortest_travel(&made), listed);
        assert_eq!(plan::order::fewest_threads(&made), listed);
    }
}

#[test]
fn nothing_is_sewn_to_a_couched_object_or_on_from_it_and_a_change_of_thread_is_its_stop() {
    // A run set to sew on to the next, a couched line right where it
    // ends, set to sew on as well, and another run from there.
    let mut before = Object::new(line((0.0, 0.0), (10.0, 0.0)), run(), RED);
    before.carry_after = Some(Carry::Run);
    let mut couched = Object::new(line((10.5, 0.0), (40.0, 0.0)), couching(), RED);
    couched.carry_after = Some(Carry::Run);
    let after = Object::new(line((40.5, 0.0), (50.0, 0.0)), run(), RED);
    let sewn = plan::plan(&design(vec![before, couched.clone(), after]));
    assert_eq!(sewn.blocks.len(), 3);
    assert!(sewn.blocks[1].stop_before && sewn.blocks[2].stop_before);
    assert_eq!(sewn.blocks[1].runs[0].points[0], pt(10.5, 0.0));
    assert_eq!(*sewn.blocks[1].runs[0].points.last().unwrap(), pt(40.0, 0.0));
    assert_eq!(sewn.blocks[2].runs[0].points[0], pt(40.5, 0.0));
    // In another thread than what's before and after it, the changes
    // of thread are the stops: none is added.
    couched.thread = BLUE;
    let others = |k: f64| Object::new(line((0.0, k), (10.0, k)), run(), RED);
    let sewn = plan::plan(&design(vec![others(10.0), couched, others(20.0)]));
    assert_eq!(sewn.blocks.len(), 3);
    assert!(sewn.blocks.iter().all(|block| !block.stop_before));
    assert_eq!(
        sewn.blocks.iter().map(|block| block.color).collect::<Vec<_>>(),
        vec![RED, BLUE, RED]
    );
}

#[test]
fn a_couched_object_that_sews_nothing_stops_nothing() {
    let nothing = Path {
        subpaths: Subpath::polyline(&[pt(5.0, 5.0)], false).into_iter().collect(),
    };
    let runs = |k: f64| Object::new(line((0.0, k), (10.0, k)), run(), RED);
    let sewn = plan::plan(&design(vec![
        runs(0.0),
        Object::new(nothing, couching(), RED),
        runs(1.0),
    ]));
    assert_eq!(sewn.blocks.len(), 1);
}

/// What the end points are tried on: a square, a square with a square
/// hole, an open arc, a straight line and three straight lines.
fn shapes() -> Vec<(&'static str, Path)> {
    let mut holed = square(0.0, 0.0, 40.0);
    holed.subpaths.extend(square(12.0, 12.0, 16.0).subpaths);
    let arc: Vec<Point> = (0..=56)
        .map(|k| Point::from_angle((40.0 + 5.0 * f64::from(k)).to_radians()) * 20.0)
        .collect();
    let mut three = line((0.0, 0.0), (40.0, 0.0));
    three.subpaths.extend(line((0.0, 10.0), (40.0, 10.0)).subpaths);
    three.subpaths.extend(line((0.0, 20.0), (40.0, 20.0)).subpaths);
    vec![
        ("square", square(0.0, 0.0, 40.0)),
        ("holed", holed),
        ("arc", Path::polyline(&arc, false)),
        ("line", line((0.0, 0.0), (40.0, 0.0))),
        ("three", three),
    ]
}

#[test]
fn a_closed_line_goes_round_from_its_end_point_and_an_open_one_ends_at_its_nearer_end() {
    for (name, path) in shapes() {
        let drawn = lines(&path);
        let first = polyline::Measured::new(&drawn[0]);
        let closed = path.subpaths[0].closed;
        let plain = plan::plan(&design(vec![Object::new(path.clone(), couching(), RED)]));
        for share in [0.0, 0.1, 0.25, 0.253, 0.4, 0.62, 0.9, 0.9999] {
            let end = first.at(share * first.length());
            for start in [None, Some(0.05), Some(0.6)] {
                let said = format!("{name}, ending at {share}, starting at {start:?}");
                let mut object = Object::new(path.clone(), couching(), RED);
                object.end = Some(end);
                object.start = start.map(|share| first.at(share * first.length()));
                let sewn = plan::plan(&design(vec![object]));
                let last = *every_point(&sewn).last().unwrap();
                let wanted = match (closed, share < 0.5) {
                    (true, _) => end,
                    (false, true) => drawn[0][0],
                    (false, false) => *drawn[0].last().unwrap(),
                };
                assert!(last.distance(wanted) <= 0.3, "{said}: {last:?}, not {wanted:?}");
                // Nothing strays across the shape: no stitch on to the
                // end point, none back along the line.
                for run in sewn.runs() {
                    for stitch in run.points.windows(2) {
                        let middle = stitch[0].midpoint(stitch[1]);
                        assert!(off(&drawn, middle) <= 1.2, "{said}: {stitch:?}");
                    }
                }
                assert_eq!(sewn.blocks.len(), plain.blocks.len(), "{said}");
                assert!((sewn_length(&sewn) - sewn_length(&plain)).abs() <= 3.0, "{said}");
                // The line it's on is the one sewn last.
                let on = |at: Point| off(&drawn[..1], at) <= 1.2;
                assert!(
                    sewn.blocks.last().unwrap().runs[0].points.iter().all(|at| on(*at)),
                    "{said}"
                );
            }
        }
    }
}

#[test]
fn a_closed_line_begins_at_a_corner_of_its_own_that_the_end_point_is_on() {
    // An end point within a tenth of a millimetre of a corner: begun at
    // the corner, with no point made right beside it.
    let path = square(0.0, 0.0, 40.0);
    let mut object = Object::new(path, couching(), RED);
    object.end = Some(pt(40.0, 0.06));
    let sewn = plan::plan(&design(vec![object]));
    let points = every_point(&sewn);
    assert_eq!(points[0], pt(40.0, 0.0));
    assert_eq!(*points.last().unwrap(), pt(40.0, 0.0));
}

#[test]
fn a_start_point_changes_nothing_of_a_couched_objects_stitches() {
    for (name, path) in shapes() {
        let plain = plan::plan(&design(vec![Object::new(path.clone(), couching(), RED)]));
        let mut object = Object::new(path.clone(), couching(), RED);
        object.start = Some(lines(&path)[0][1].lerp(lines(&path)[0][0], 0.3));
        let started = plan::plan(&design(vec![object]));
        assert_eq!(plain.blocks, started.blocks, "{name}");
    }
}

#[test]
fn a_couched_object_covers_nothing_and_takes_nothing_from_a_fill_under_it() {
    use broidy_engine::model::FillStitch;
    let under = || Object::new(square(0.0, 0.0, 30.0), Stitch::Fill(FillStitch::default()), BLUE);
    let alone = plan::plan(&design(vec![under()]));
    let couched = Object::new(square(5.0, 5.0, 20.0), couching(), RED);
    assert!(couched.covered().is_none());
    let both = plan::plan(&design(vec![under(), couched]));
    assert_eq!(alone.blocks[0], both.blocks[0]);
}

#[test]
fn a_design_file_keeps_couching_and_a_drawing_named_for_it_is_couched() {
    let stitch = CouchingStitch {
        spacing: Some(4.0),
        width: Some(2.5),
        ..CouchingStitch::default()
    };
    let mut made = design(vec![
        Object::new(line((0.0, 0.0), (30.0, 0.0)), Stitch::Couching(stitch.clone()), RED),
        Object::new(square(0.0, 10.0, 20.0), couching(), BLUE),
    ]);
    made.objects[0].name = "cord".into();
    let kept = io::design_to_svg(&made);
    // Its name says the kind and what's set of it; what's left as it
    // usually is isn't written.
    assert!(kept.contains(r#"id="cord_couching_s=4_w=2.5""#), "{kept}");
    let (read, notes) = io::design_from_svg(kept.as_bytes(), "t", &io::SvgOptions::default()).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(read.objects[0].stitch, Stitch::Couching(stitch.clone()));
    assert_eq!(read.objects[1].stitch, couching());
    assert_eq!(plan::plan(&read).blocks, plan::plan(&made).blocks);
    // The same as JSON alone.
    let json = serde_json::to_value(&made.objects[1].stitch).unwrap();
    assert_eq!(json, serde_json::json!({ "kind": "couching" }));
    // A drawing from another program, named for it.
    let drawing = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
        <path id="cord_couching_s=4_w=2.5" d="M 10 10 L 40 10" fill="none" stroke="#c81e1e"/>
        <rect id="frame_couching" x="10" y="20" width="20" height="20" fill="none" stroke="#1e3cc8"/>
    </svg>"##;
    let (drawn, _) = io::design_from_svg(drawing.as_bytes(), "t", &io::SvgOptions::default()).unwrap();
    assert_eq!(drawn.objects[0].stitch, Stitch::Couching(stitch));
    assert_eq!(drawn.objects[1].stitch, couching());
    assert!(drawn.objects[1].path.is_closed());
}

#[test]
fn every_stop_counts_against_what_a_machines_file_lists() {
    // Three hundred lines of yarn are three hundred blocks: more than a
    // PES lists, which is said, and no file written.
    let mut path = Path::default();
    for k in 0..300 {
        let y = f64::from(k) * 0.5;
        path.subpaths.extend(line((0.0, y), (10.0, y)).subpaths);
    }
    let made = design(vec![Object::new(path, couching(), RED)]);
    let sewn = plan::plan(&made);
    assert_eq!(sewn.blocks.len(), 300);
    assert_eq!(
        formats::write(&sewn, Format::Pes, made.settings.lock),
        Err(WriteError::Threads { has: 300, most: 256 })
    );
    assert!(formats::write(&sewn, Format::Dst, made.settings.lock).is_ok());
}

#[test]
fn stitches_of_a_couched_object_set_by_hand_keep_its_stops() {
    let mut two = line((0.0, 0.0), (30.0, 0.0));
    two.subpaths.extend(line((0.0, 10.0), (30.0, 10.0)).subpaths);
    let mut made = design(vec![
        Object::new(line((0.0, -10.0), (30.0, -10.0)), run(), RED),
        Object::new(two, couching(), RED),
        Object::new(line((0.0, 20.0), (30.0, 20.0)), run(), RED),
    ]);
    let id = made.objects[1].id;
    let mut runs = plan::stitches_of(&made, id).unwrap();
    assert_eq!(runs.len(), 2);
    runs[0].points[1].y -= 0.2;
    made.set_stitches(id, runs).unwrap();
    let sewn = plan::plan(&made);
    assert_eq!(sewn.blocks.len(), 4);
    assert!(sewn.blocks[1..].iter().all(|block| block.stop_before));
}

/// None of the design's checks is set off by couching as it comes or at
/// the ends of what the foot takes: its triangles are neither too close
/// for the cloth, nor too long or too short a stitch, nor a knot.
#[test]
fn couching_sets_off_none_of_the_designs_checks() {
    use broidy_engine::checks;
    for (spacing, width) in [
        (None, None),
        (Some(1.5), Some(4.0)),
        (Some(1.5), Some(0.8)),
        (Some(6.0), Some(4.0)),
    ] {
        let stitch = || {
            Stitch::Couching(CouchingStitch {
                spacing,
                width,
                ..CouchingStitch::default()
            })
        };
        let mut wave = Path::line(pt(-40.0, 30.0), pt(-20.0, 24.0));
        wave.line_to(pt(0.0, 32.0)).line_to(pt(40.0, 26.0));
        let made = design(vec![
            Object::new(line((-40.0, -30.0), (40.0, -30.0)), stitch(), RED),
            Object::new(square(-30.0, -20.0, 30.0), stitch(), RED),
            Object::new(Path::circle(pt(21.0, -5.0), 13.0), stitch(), BLUE),
            Object::new(wave, stitch(), BLUE),
        ]);
        let sewn = plan::plan(&made);
        assert_eq!(sewn.blocks.len(), 4);
        let issues = checks::check(&made, &sewn);
        assert!(issues.is_empty(), "{spacing:?} {width:?}: {issues:?}");
    }
}
