//! Where an object is told to start and to end, kind by kind: the
//! needle goes in at the Start point and comes out at the End point,
//! and gets there along the object's own lines, or under stitches of
//! its own that are still to come; never by a line of stitches across
//! what's sewn already, nor across bare cloth.
//!
//! Each kind has its own measure of "its own lines", said where it's
//! tested. An object with neither point is sewn as it always was: the
//! last test here says so of every kind.

use broidy_engine::geom::{Path, Point, Rect, polyline, pt};
use broidy_engine::model::{
    AppliqueStitch, BlanketStitch, Color, ContourStitch, CouchingStitch, CrossStitch, Design, FillStitch, Lettering,
    MeanderStitch, Object, ObjectId, RippleStitch, RunStitch, SatinCorners, SatinStitch, Stitch,
};
use broidy_engine::plan::{self, StitchPlan};
use broidy_engine::stitch::Layer;
use broidy_engine::text::{self, Fonts};

const RED: Color = Color::rgb(200, 30, 30);
/// How far a needle point may be from a drawn line and still be on it.
const ON: f64 = 0.02;
/// How near the place asked for a line's first or last needle point is.
const AT: f64 = 0.5;
/// A running stitch's length in these tests, and the slack a stitch's
/// length is measured with.
const LENGTH: f64 = 2.5;
const SLACK: f64 = 1e-6;

/// One stitch of an object: from one needle point to the next within a
/// length of thread, and the layer each is in.
#[derive(Clone, Copy, Debug)]
struct Sewn {
    from: Point,
    to: Point,
    layers: (Layer, Layer),
}

impl Sewn {
    fn length(&self) -> f64 {
        self.from.distance(self.to)
    }

    fn top(&self) -> bool {
        self.layers == (Layer::Top, Layer::Top)
    }

    /// Places along it, a quarter of a millimetre apart or less.
    fn along(&self) -> Vec<Point> {
        let steps = (self.length() / 0.25).ceil().max(1.0) as usize;
        (0..=steps)
            .map(|k| self.from.lerp(self.to, k as f64 / steps as f64))
            .collect()
    }
}

/// A design of one object, with the points it's told.
fn one(path: Path, stitch: Stitch, start: Option<Point>, end: Option<Point>) -> (Design, ObjectId) {
    let mut design = Design::new("t");
    let mut object = Object::new(path, stitch, RED);
    (object.start, object.end) = (start, end);
    let id = design.add(object);
    (design, id)
}

/// An object's needle points, in the order they're sewn.
fn points(sewn: &StitchPlan, id: ObjectId) -> Vec<Point> {
    (sewn.steps().filter(|step| step.object == id))
        .map(|step| step.point)
        .collect()
}

/// An object's stitches, in the order they're sewn.
fn stitches(sewn: &StitchPlan, id: ObjectId) -> Vec<Sewn> {
    let steps: Vec<plan::Step> = sewn.steps().collect();
    (steps.windows(2))
        .filter(|two| two[0].object == id && two[1].object == id)
        .filter(|two| (two[0].block, two[0].run) == (two[1].block, two[1].run))
        .map(|two| Sewn {
            from: two[0].point,
            to: two[1].point,
            layers: (two[0].layer, two[1].layer),
        })
        .collect()
}

/// How many times the thread is cut, or carried loose, in a plan.
fn cuts(sewn: &StitchPlan) -> usize {
    sewn.runs().count().saturating_sub(1)
}

fn longest(stitches: &[Sewn]) -> f64 {
    stitches.iter().map(Sewn::length).fold(0.0, f64::max)
}

fn sewn_length(stitches: &[Sewn]) -> f64 {
    stitches.iter().map(Sewn::length).sum()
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

/// How far a place is from the nearest of some lines.
fn off(lines: &[Vec<Point>], at: Point) -> f64 {
    (lines.iter())
        .filter_map(|line| polyline::nearest(line, at))
        .map(|near| near.distance)
        .fold(f64::INFINITY, f64::min)
}

/// The furthest any place along `stitches` is from `lines`: nothing,
/// where every stitch lies on them from end to end.
fn furthest_off(stitches: &[Sewn], lines: &[Vec<Point>]) -> f64 {
    (stitches.iter())
        .flat_map(Sewn::along)
        .map(|at| off(lines, at))
        .fold(0.0, f64::max)
}

/// The stitches as lines, to measure other stitches against.
fn as_lines(stitches: &[Sewn]) -> Vec<Vec<Point>> {
    stitches.iter().map(|stitch| vec![stitch.from, stitch.to]).collect()
}

/// The furthest any place along `lines` is from the stitches: nothing,
/// where all of them is sewn.
fn furthest_unsewn(lines: &[Vec<Point>], stitches: &[Sewn]) -> f64 {
    let sewn = as_lines(stitches);
    (lines.iter())
        .flat_map(|line| polyline::resample(line, 0.25))
        .map(|at| off(&sewn, at))
        .fold(0.0, f64::max)
}

/// How much thread that isn't the top's a plan leaves in sight, mm:
/// what lies on top stitches sewn before it with none sewn over it
/// after.
fn carried_in_sight(sewn: &StitchPlan, id: ObjectId) -> f64 {
    let thread = stitches(sewn, id);
    let on = |at: Point, some: &[Sewn]| {
        (some.iter())
            .filter(|stitch| stitch.top())
            .any(|stitch| polyline::nearest(&[stitch.from, stitch.to], at).is_some_and(|near| near.distance < 0.3))
    };
    let mut seen = 0.0;
    for (k, stitch) in thread.iter().enumerate() {
        if stitch.top() {
            continue;
        }
        let steps = (stitch.length() / 0.25).ceil().max(1.0) as usize;
        for step in 0..steps {
            let at = stitch.from.lerp(stitch.to, (step as f64 + 0.5) / steps as f64);
            if on(at, &thread[..k]) && !on(at, &thread[k + 1..]) {
                seen += stitch.length() / steps as f64;
            }
        }
    }
    seen
}

/// Looks at every one of `cases`, and says of each that fails what was
/// found of it: not only of the first.
fn every<T>(cases: impl IntoIterator<Item = T>, check: impl Fn(T)) {
    let mut wrong: Vec<String> = Vec::new();
    for case in cases {
        if let Err(why) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check(case))) {
            let said = (why.downcast_ref::<String>().cloned())
                .or_else(|| why.downcast_ref::<&str>().map(|said| said.to_string()));
            wrong.push(said.unwrap_or_default());
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Path {
    Path::rect(Rect::new(pt(x, y), pt(x + w, y + h)))
}

fn run(passes: u32, bean: u32) -> Stitch {
    Stitch::Run(RunStitch {
        length: Some(LENGTH),
        passes,
        bean,
        joined: false,
    })
}

fn blanket() -> Stitch {
    Stitch::Blanket(BlanketStitch {
        spacing: Some(3.0),
        width: Some(2.5),
        flip: false,
    })
}

fn column(width: f64) -> Stitch {
    Stitch::Satin(SatinStitch::of_width(width))
}

fn contour(spiral: bool) -> Stitch {
    Stitch::Contour(ContourStitch {
        spacing: Some(1.0),
        length: Some(LENGTH),
        spiral,
    })
}

/// The ways a running stitch is sewn: once, there and back, three times
/// over, and as a bean stitch.
const RUNS: [(u32, u32); 4] = [(1, 1), (2, 1), (3, 1), (1, 3)];

fn fonts() -> Fonts {
    let mut fonts = Fonts::new();
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fonts");
    for name in ["graduate", "relief-singleline"] {
        fonts.add(std::fs::read(folder.join(format!("{name}.ttf"))).expect("the repository's fonts"));
    }
    fonts
}

/// What's asked of a line's stitches wherever it's begun and ended: one
/// length of thread, every stitch on the drawn line from end to end and
/// none longer than its own, and all of the line sewn.
fn stays_on_its_line(said: &str, design: &Design, id: ObjectId, most: f64) -> (Point, Point, f64) {
    let sewn = plan::plan(design);
    let drawn = lines(&design.object(id).unwrap().path);
    let thread = stitches(&sewn, id);
    let all = points(&sewn, id);
    assert!(all.len() >= 2, "{said}: nothing sewn");
    assert_eq!(cuts(&sewn), 0, "{said}: cut");
    let off = furthest_off(&thread, &drawn);
    assert!(off <= ON, "{said}: a stitch {off:.2} mm off its line");
    let long = longest(&thread);
    assert!(long <= most + SLACK, "{said}: a stitch {long:.2} mm long");
    let bare = furthest_unsewn(&drawn, &thread);
    assert!(bare <= ON, "{said}: {bare:.2} mm of the line from any stitch");
    (all[0], all[all.len() - 1], sewn_length(&thread))
}

// ---------------------------------------------------------------- Run

#[test]
fn an_open_run_is_sewn_whole_and_goes_back_along_itself_to_its_end_point() {
    // An L of two legs, 40 and 30 mm: told to end 15 mm along the first.
    let path = Path::polyline(&[pt(0.0, 0.0), pt(40.0, 0.0), pt(40.0, 30.0)], false);
    let end = pt(15.0, 0.0);
    for (passes, bean) in RUNS {
        let said = format!("{passes} passes, bean {bean}");
        let (design, id) = one(path.clone(), run(passes, bean), None, Some(end));
        let (first, last, _) = stays_on_its_line(&said, &design, id, LENGTH);
        assert!(last.distance(end) <= AT, "{said}: ended at {last:?}");
        // (Begun at one of its ends: nothing before it to lead in.)
        assert!(
            first.distance(pt(0.0, 0.0)) <= AT || first.distance(pt(40.0, 30.0)) <= AT,
            "{said}: begun at {first:?}"
        );
    }
}

#[test]
fn an_open_run_begins_at_its_start_point() {
    // Told to start 15 mm along its first leg, and then to end 10 mm
    // down its second as well.
    let path = Path::polyline(&[pt(0.0, 0.0), pt(40.0, 0.0), pt(40.0, 30.0)], false);
    let (start, end) = (pt(15.0, 0.0), pt(40.0, 10.0));
    for (passes, bean) in RUNS {
        for end in [None, Some(end)] {
            let said = format!("{passes} passes, bean {bean}, to {end:?}");
            let (design, id) = one(path.clone(), run(passes, bean), Some(start), end);
            let (first, last, _) = stays_on_its_line(&said, &design, id, LENGTH);
            assert!(first.distance(start) <= AT, "{said}: begun at {first:?}");
            if let Some(end) = end {
                assert!(last.distance(end) <= AT, "{said}: ended at {last:?}");
            }
        }
    }
}

#[test]
fn a_closed_run_is_sewn_from_its_end_point_and_back_to_it() {
    // A rectangle 40 by 30, drawn from its corner at the origin: told
    // to end part way along its far side.
    let end = pt(17.0, 30.0);
    for (passes, bean) in RUNS {
        let said = format!("{passes} passes, bean {bean}");
        let (design, id) = one(rect(0.0, 0.0, 40.0, 30.0), run(passes, bean), None, Some(end));
        let (first, last, _) = stays_on_its_line(&said, &design, id, LENGTH);
        assert!(last.distance(end) <= AT, "{said}: ended at {last:?}");
        assert!(first.distance(end) <= AT, "{said}: begun at {first:?}");
    }
}

#[test]
fn a_closed_run_with_both_points_goes_round_from_its_start_and_on_by_the_shorter_way_to_its_end() {
    // Round from 11 mm down its right side, and on to 17 mm along its
    // far side: 42 mm by the shorter way, 98 by the other.
    let (start, end) = (pt(40.0, 11.0), pt(17.0, 30.0));
    for (passes, bean) in RUNS {
        let said = format!("{passes} passes, bean {bean}");
        let (design, id) = one(rect(0.0, 0.0, 40.0, 30.0), run(passes, bean), Some(start), Some(end));
        let (first, last, length) = stays_on_its_line(&said, &design, id, LENGTH);
        assert!(first.distance(start) <= AT, "{said}: begun at {first:?}");
        assert!(last.distance(end) <= AT, "{said}: ended at {last:?}");
        let round = 140.0 * f64::from(passes * bean);
        assert!(
            (length - round - 42.0).abs() <= 2.0 * AT,
            "{said}: {length:.1} mm of thread, for {round} round and 42 on"
        );
    }
}

#[test]
fn a_closed_run_begins_at_its_start_point() {
    let start = pt(40.0, 11.0);
    for (passes, bean) in RUNS {
        let said = format!("{passes} passes, bean {bean}");
        let (design, id) = one(rect(0.0, 0.0, 40.0, 30.0), run(passes, bean), Some(start), None);
        let (first, last, _) = stays_on_its_line(&said, &design, id, LENGTH);
        assert!(first.distance(start) <= AT, "{said}: begun at {first:?}");
        assert!(last.distance(start) <= AT, "{said}: ended at {last:?}");
    }
}

#[test]
fn lettering_in_single_lines_goes_back_along_its_strokes_to_its_end_point() {
    // A capital T in a single-line font: told to end half way up its
    // stem, it's sewn whole, then back along a stroke to there.
    let fonts = fonts();
    let letter = text::object(Lettering::new("T", "Relief SingleLine", 30.0), &fonts, RED).unwrap();
    assert!(matches!(&letter.stitch, Stitch::Run(run) if run.joined));
    let bounds = letter.bounds();
    let drawn = lines(&letter.path);
    // (The place on its strokes nearest the middle of its box: on the stem.)
    let middle = bounds.center();
    let end = (drawn.iter())
        .filter_map(|line| polyline::nearest(line, middle))
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
        .unwrap()
        .point;
    let mut design = Design::new("t");
    let id = design.add(letter);
    let natural = points(&plan::plan(&design), id);
    assert!(
        natural[0].distance(end) > 5.0 && natural[natural.len() - 1].distance(end) > 5.0,
        "the end asked for is where it ends anyway"
    );
    design.object_mut(id).unwrap().end = Some(end);
    let sewn = plan::plan(&design);
    let thread = stitches(&sewn, id);
    let all = points(&sewn, id);
    assert_eq!(cuts(&sewn), 0);
    let last = all[all.len() - 1];
    assert!(last.distance(end) <= AT, "ended at {last:?}, asked {end:?}");
    // (A font's strokes stop a little short of one another, and the
    // thread goes from one to the next: so it's measured against the
    // stitches it has with no end said, which it goes back over.)
    let own = as_lines(&stitches(
        &plan::plan(&{
            let mut plain = design.clone();
            plain.object_mut(id).unwrap().end = None;
            plain
        }),
        id,
    ));
    let off = furthest_off(&thread, &own);
    assert!(off <= ON, "a stitch {off:.2} mm off its strokes");
    assert!(furthest_unsewn(&drawn, &thread) <= 0.6, "a stroke isn't sewn");
}

// ------------------------------------------------------------ Blanket

/// A blanket's stitches wherever it's begun and ended: one length of
/// thread, every stitch either along the drawn line or a prong off it
/// and back, none longer than its own, a prong at every step of the
/// line. The first and last needle points, and how many stitches lie
/// along the line.
fn blanket_stays_on_its_line(said: &str, design: &Design, id: ObjectId) -> (Point, Point) {
    let sewn = plan::plan(design);
    let drawn = lines(&design.object(id).unwrap().path);
    let thread = stitches(&sewn, id);
    let all = points(&sewn, id);
    assert!(all.len() >= 2, "{said}: nothing sewn");
    assert_eq!(cuts(&sewn), 0, "{said}: cut");
    for stitch in &thread {
        let (a, b) = (off(&drawn, stitch.from), off(&drawn, stitch.to));
        // Along the line, or a prong: one end on the line and the other
        // its width off it, square to it.
        let along = a <= ON && b <= ON && furthest_off(&[*stitch], &drawn) <= ON;
        let prong = (a <= ON) != (b <= ON) && (stitch.length() - 2.5).abs() <= 0.6;
        assert!(
            along || prong,
            "{said}: a stitch from {:?} to {:?}",
            stitch.from,
            stitch.to
        );
        assert!(
            stitch.length() <= 3.6,
            "{said}: a stitch {:.2} mm long",
            stitch.length()
        );
    }
    let bare = furthest_unsewn(&drawn, &thread);
    assert!(bare <= ON, "{said}: {bare:.2} mm of the line from any stitch");
    (all[0], all[all.len() - 1])
}

#[test]
fn an_open_blanket_is_sewn_whole_and_goes_back_over_its_line_to_its_end_point() {
    let path = Path::polyline(&[pt(0.0, 0.0), pt(40.0, 0.0), pt(40.0, 30.0)], false);
    let end = pt(15.0, 0.0);
    let (design, id) = one(path, blanket(), None, Some(end));
    let (_, last) = blanket_stays_on_its_line("to its end", &design, id);
    assert!(last.distance(end) <= AT, "ended at {last:?}");
}

#[test]
fn an_open_blanket_begins_at_its_start_point() {
    let path = Path::polyline(&[pt(0.0, 0.0), pt(40.0, 0.0), pt(40.0, 30.0)], false);
    let (start, end) = (pt(15.0, 0.0), pt(40.0, 10.0));
    for end in [None, Some(end)] {
        let said = format!("to {end:?}");
        let (design, id) = one(path.clone(), blanket(), Some(start), end);
        let (first, last) = blanket_stays_on_its_line(&said, &design, id);
        assert!(first.distance(start) <= AT, "{said}: begun at {first:?}");
        if let Some(end) = end {
            assert!(last.distance(end) <= AT, "{said}: ended at {last:?}");
        }
    }
}

#[test]
fn a_closed_blanket_is_sewn_from_its_end_point_and_back_to_it() {
    let end = pt(17.0, 30.0);
    let (design, id) = one(rect(0.0, 0.0, 40.0, 30.0), blanket(), None, Some(end));
    let (first, last) = blanket_stays_on_its_line("round", &design, id);
    assert!(last.distance(end) <= AT, "ended at {last:?}");
    assert!(first.distance(end) <= AT, "begun at {first:?}");
    // With a start as well: round from there, and on along its line.
    let start = pt(40.0, 11.0);
    let (design, id) = one(rect(0.0, 0.0, 40.0, 30.0), blanket(), Some(start), Some(end));
    let (first, last) = blanket_stays_on_its_line("round and on", &design, id);
    assert!(first.distance(start) <= AT, "begun at {first:?}");
    assert!(last.distance(end) <= AT, "ended at {last:?}");
    // And with a start alone.
    let (design, id) = one(rect(0.0, 0.0, 40.0, 30.0), blanket(), Some(start), None);
    let (first, last) = blanket_stays_on_its_line("round from its start", &design, id);
    assert!(
        first.distance(start) <= AT && last.distance(start) <= AT,
        "{first:?} to {last:?}"
    );
}

// -------------------------------------------------------------- Satin

/// What's asked of a satin wherever it's begun and ended: no cut,
/// nothing carried in sight (under a millimetre of it), and its top
/// over all of `middle`, the line down the middle of its columns.
fn satin_hides_its_thread(said: &str, design: &Design, id: ObjectId, middle: &[Vec<Point>]) -> (Point, Point) {
    let sewn = plan::plan(design);
    let thread = stitches(&sewn, id);
    let all = points(&sewn, id);
    assert!(all.len() >= 2, "{said}: nothing sewn");
    assert_eq!(cuts(&sewn), 0, "{said}: cut");
    let seen = carried_in_sight(&sewn, id);
    assert!(seen < 1.0, "{said}: {seen:.1} mm of carried thread in sight");
    let top: Vec<Sewn> = thread.iter().copied().filter(Sewn::top).collect();
    let bare = furthest_unsewn(middle, &top);
    assert!(
        bare <= 0.6,
        "{said}: the top is {bare:.2} mm from a place on the column's middle"
    );
    (all[0], all[all.len() - 1])
}

#[test]
fn a_satin_line_is_sewn_toward_its_end_point_from_both_ends() {
    // A column 40 mm long and 4 wide: told to end 15 mm along it, at
    // its edge. Its last stitch is the top's, there.
    let path = Path::line(pt(0.0, 0.0), pt(40.0, 0.0));
    let middle = lines(&path);
    for end in [pt(15.0, 2.0), pt(15.0, -2.0), pt(28.0, 2.0)] {
        let said = format!("to {end:?}");
        let (design, id) = one(path.clone(), column(4.0), None, Some(end));
        let (_, last) = satin_hides_its_thread(&said, &design, id, &middle);
        assert!(last.distance(end) <= 1.0, "{said}: ended at {last:?}");
        let sewn = plan::plan(&design);
        let layers: Vec<Layer> = sewn.steps().map(|step| step.layer).collect();
        assert_eq!(layers.last(), Some(&Layer::Top), "{said}");
    }
}

#[test]
fn a_satin_line_begins_at_its_start_point() {
    // Told to start 25 mm along it: the needle goes in there, in the
    // column (no further from the point than it's wide), and not at an
    // end of it.
    let path = Path::line(pt(0.0, 0.0), pt(40.0, 0.0));
    let middle = lines(&path);
    let start = pt(25.0, -2.0);
    for end in [None, Some(pt(15.0, 2.0)), Some(pt(34.0, 2.0))] {
        let said = format!("to {end:?}");
        let (design, id) = one(path.clone(), column(4.0), Some(start), end);
        let (first, last) = satin_hides_its_thread(&said, &design, id, &middle);
        assert!(first.distance(start) <= 4.5, "{said}: begun at {first:?}");
        if let Some(end) = end {
            assert!(last.distance(end) <= 1.0, "{said}: ended at {last:?}");
        }
    }
}

#[test]
fn a_satin_of_several_legs_ends_at_its_end_point() {
    // A line in satin with mitred corners, a column for each of its
    // three legs: told to end half way along the middle one.
    let path = Path::polyline(&[pt(0.0, 0.0), pt(0.0, 30.0), pt(30.0, 30.0), pt(30.0, 60.0)], false);
    let middle = lines(&path);
    let stitch = Stitch::Satin(SatinStitch {
        corners: SatinCorners::Mitred,
        ..SatinStitch::of_width(6.0)
    });
    for end in [pt(15.0, 33.0), pt(3.0, 12.0), pt(27.0, 48.0)] {
        let said = format!("to {end:?}");
        let (design, id) = one(path.clone(), stitch.clone(), None, Some(end));
        let (_, last) = satin_hides_its_thread(&said, &design, id, &middle);
        assert!(last.distance(end) <= 1.0, "{said}: ended at {last:?}");
    }
}

#[test]
fn a_letter_in_satin_ends_at_its_end_point() {
    // A capital H, its columns found in it and sewn as one walk: told
    // to end part way up a stem, at its edge, and at the middle of its
    // bar.
    let fonts = fonts();
    let mut letter = text::object(Lettering::new("H", "Graduate", 30.0), &fonts, RED).unwrap();
    letter.stitch = Stitch::Satin(SatinStitch::auto());
    let bounds = letter.bounds();
    let outline = lines(&letter.path);
    let on_outline = |at: Point| {
        (outline.iter())
            .filter_map(|line| polyline::nearest(line, at))
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
            .unwrap()
            .point
    };
    let mut design = Design::new("t");
    let id = design.add(letter);
    let places = [
        // Up the left stem, between its foot and the bar.
        on_outline(pt(bounds.min.x, bounds.min.y + bounds.height() * 0.75)),
        // The middle of the bar, on its upper edge.
        on_outline(pt(bounds.center().x, bounds.center().y - 1.0)),
        // Down the right stem, between its head and the bar.
        on_outline(pt(bounds.max.x, bounds.min.y + bounds.height() * 0.3)),
    ];
    for end in places {
        design.object_mut(id).unwrap().end = Some(end);
        let sewn = plan::plan(&design);
        let all = points(&sewn, id);
        let last = all[all.len() - 1];
        assert_eq!(cuts(&sewn), 0, "to {end:?}: cut");
        let seen = carried_in_sight(&sewn, id);
        assert!(seen < 1.0, "to {end:?}: {seen:.1} mm of carried thread in sight");
        assert!(last.distance(end) <= 1.5, "to {end:?}: ended at {last:?}");
    }
}

#[test]
fn a_closed_satin_is_sewn_from_its_end_point_and_back_to_it() {
    // A ring in satin, 30 mm across and 4 wide: told to end at its
    // foot, where its line doesn't begin.
    let path = Path::circle(pt(0.0, 0.0), 15.0);
    let begins = lines(&path)[0][0];
    let end = pt(0.0, 17.0);
    assert!(begins.distance(end) > 10.0);
    let (design, id) = one(path.clone(), column(4.0), None, Some(end));
    let sewn = plan::plan(&design);
    let all = points(&sewn, id);
    assert_eq!(cuts(&sewn), 0);
    let top: Vec<Sewn> = stitches(&sewn, id).into_iter().filter(Sewn::top).collect();
    let (first, last) = (top[0].from, top[top.len() - 1].to);
    assert!(
        first.distance(end) <= 4.5 && last.distance(end) <= 4.5,
        "its top from {first:?} to {last:?}"
    );
    assert!(
        all[all.len() - 1].distance(end) <= 4.5,
        "ended at {:?}",
        all[all.len() - 1]
    );
    assert!(carried_in_sight(&sewn, id) < 1.0);
}

/// The satins that are entered and left only at an end of a column as
/// they're made: one whose stitches lean, a zigzag, an S stitch, one
/// with a figure, a closed column between two drawn sides, and one
/// found in a shape (a letter O). Each with a place part way along it
/// to end at, and another to start at, both on its edge.
fn other_satins() -> Vec<(&'static str, Design, ObjectId, Point, Point)> {
    use broidy_engine::model::{SatinPattern, SatinStyle};
    let line = || Path::line(pt(0.0, 0.0), pt(40.0, 0.0));
    let of = |satin: SatinStitch| one(line(), Stitch::Satin(satin), None, None);
    let mut all = Vec::new();
    let (design, id) = of(SatinStitch {
        lean: 20.0,
        ..SatinStitch::of_width(4.0)
    });
    all.push(("leaning", design, id, pt(15.0, 2.0), pt(25.0, -2.0)));
    let (design, id) = of(SatinStitch {
        style: SatinStyle::Zigzag,
        ..SatinStitch::of_width(4.0)
    });
    all.push(("a zigzag", design, id, pt(15.0, 2.0), pt(25.0, -2.0)));
    let (design, id) = of(SatinStitch {
        style: SatinStyle::SStitch,
        ..SatinStitch::of_width(6.0)
    });
    all.push(("an S stitch", design, id, pt(15.0, 3.0), pt(25.0, -3.0)));
    let (design, id) = of(SatinStitch {
        pattern: Some(SatinPattern::Chevron),
        ..SatinStitch::of_width(6.0)
    });
    all.push(("with a figure", design, id, pt(15.0, 3.0), pt(25.0, -3.0)));
    // A ring between two circles, 4 mm wide.
    let mut ring = Path::circle(pt(0.0, 0.0), 17.0);
    ring.subpaths.extend(Path::circle(pt(0.0, 0.0), 13.0).subpaths);
    let (design, id) = one(ring, Stitch::Satin(SatinStitch::between_rails()), None, None);
    all.push(("between two closed sides", design, id, pt(0.0, 17.0), pt(0.0, -17.0)));
    // A capital O, its one column found in it: the foot of its outline,
    // and its left side.
    let fonts = fonts();
    let mut letter = text::object(Lettering::new("O", "Graduate", 30.0), &fonts, RED).unwrap();
    letter.stitch = Stitch::Satin(SatinStitch::auto());
    let bounds = letter.bounds();
    let outline = lines(&letter.path);
    let on_outline = |at: Point| {
        (outline.iter())
            .filter_map(|line| polyline::nearest(line, at))
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
            .unwrap()
            .point
    };
    let foot = on_outline(pt(bounds.center().x + 1.0, bounds.max.y));
    let side = on_outline(pt(bounds.min.x, bounds.center().y + 1.0));
    let mut design = Design::new("t");
    let id = design.add(letter);
    all.push(("a letter O", design, id, foot, side));
    all
}

/// A column 6 mm wide in two threads.
fn two_threads() -> Stitch {
    Stitch::Satin(SatinStitch {
        colors: vec![Color::rgb(30, 60, 200)],
        ..SatinStitch::of_width(6.0)
    })
}

#[test]
fn the_other_satins_end_at_their_end_point() {
    // Each is sewn toward the point from both sides of it, its top the
    // stitches it has with no point said, every one of them once, and
    // the thread carried under those still to come.
    every(other_satins(), |(name, mut design, id, end, _)| {
        design.object_mut(id).unwrap().end = Some(end);
        // (A zigzag hides nothing: it has no thread more but from its
        // edge to its middle and back under one stitch, see below.)
        let most_under = if name == "a zigzag" { 5.0 } else { 60.0 };
        let (_, last) = keeps_its_top(name, &design, id, ON, most_under);
        assert!(last.distance(end) <= 1.0, "{name}: ended at {last:?}");
    });
}

#[test]
fn the_other_satins_begin_at_their_start_point() {
    // Told to start part way along: the needle goes in there, and comes
    // to where the column's stitches begin under them. And told both.
    let cases = (other_satins().into_iter())
        .flat_map(|(name, design, id, end, start)| [None, Some(end)].map(|end| (name, design.clone(), id, end, start)));
    every(cases, |(name, mut design, id, end, start)| {
        let said = format!("{name}, to {end:?}");
        let object = design.object_mut(id).unwrap();
        (object.start, object.end) = (Some(start), end);
        // (A zigzag hides nothing, and no thread is carried under it:
        // it's sewn in two parts from the point, each over its own part
        // of the underlay, so it has no more thread than with no point
        // but from its edge to its middle, each time under the stitch
        // that's sewn there after: 2 mm, three times. Told both, the
        // end point is the one kept, since the way from one to the
        // other would be in sight.)
        let open = name == "a zigzag";
        let most_under = if open { 7.0 } else { 70.0 };
        let (first, last) = keeps_its_top(&said, &design, id, ON, most_under);
        if !(open && end.is_some()) {
            assert!(first.distance(start) <= 1.0, "{said}: begun at {first:?}");
        }
        if let Some(end) = end {
            assert!(last.distance(end) <= 1.0, "{said}: ended at {last:?}");
        }
    });
}

#[test]
fn a_satin_in_two_threads_ends_beside_its_end_point() {
    // A column 6 mm wide in two threads, a strip each: its second
    // thread is sewn last, on its second side. Told to end part way
    // along that side, it ends there; told to end on the other side, it
    // ends across from the point on the edge of its second strip, half
    // the column's width away.
    let path = Path::line(pt(0.0, 0.0), pt(40.0, 0.0));
    let satin = two_threads();
    let (plain, id) = one(path.clone(), satin.clone(), None, None);
    let last_strip: Vec<Point> = plan::plan(&plain).runs().last().unwrap().points.clone();
    let _ = id;
    // (The side its second thread is on.)
    let far_side = if last_strip.iter().map(|at| at.y).sum::<f64>() > 0.0 {
        3.0
    } else {
        -3.0
    };
    every(
        [(pt(15.0, far_side), 1.0), (pt(15.0, -far_side), 3.0 + 1.0)],
        |(end, near)| {
            let said = format!("to {},{}", end.x, end.y);
            let (design, id) = one(path.clone(), satin.clone(), None, Some(end));
            let (_, last) = keeps_its_top(&said, &design, id, ON, 60.0);
            assert!(last.distance(end) <= near, "{said}: ended at {last:?}");
        },
    );
}

// ------------------------------------------------------------ Contour

#[test]
fn a_contour_with_an_end_point_is_sewn_from_the_middle_out_and_ends_beside_it() {
    // A square 30 mm across in rings a millimetre apart, the outermost
    // half a millimetre inside its outline: told to end part way down
    // its right side, it ends on that ring, beside the point, and no
    // stitch of it is longer than a running stitch (none goes across
    // its rings).
    let end = pt(30.0, 13.0);
    for spiral in [false, true] {
        let said = if spiral { "a spiral" } else { "rings" };
        let (design, id) = one(rect(0.0, 0.0, 30.0, 30.0), contour(spiral), None, Some(end));
        let sewn = plan::plan(&design);
        let thread = stitches(&sewn, id);
        let all = points(&sewn, id);
        let (first, last) = (all[0], all[all.len() - 1]);
        assert_eq!(cuts(&sewn), 0, "{said}: cut");
        assert!(last.distance(end) <= 0.5 + AT, "{said}: ended at {last:?}");
        assert!(first.distance(pt(15.0, 15.0)) <= 3.0, "{said}: begun at {first:?}");
        let long = longest(&thread);
        assert!(long <= LENGTH + SLACK, "{said}: a stitch {long:.2} mm long");
        // With none said it's as it was: from the outline in.
        let (design, id) = one(rect(0.0, 0.0, 30.0, 30.0), contour(spiral), None, None);
        let all = points(&plan::plan(&design), id);
        assert!(all[all.len() - 1].distance(pt(15.0, 15.0)) <= 3.0, "{said}");
    }
}

#[test]
fn a_contour_with_a_start_point_begins_beside_it() {
    // Told to start part way down its right side: begun there, on its
    // outermost ring, and sewn inward as ever.
    let start = pt(30.0, 13.0);
    for spiral in [false, true] {
        let said = if spiral { "a spiral" } else { "rings" };
        let (design, id) = one(rect(0.0, 0.0, 30.0, 30.0), contour(spiral), Some(start), None);
        let sewn = plan::plan(&design);
        let all = points(&sewn, id);
        let (first, last) = (all[0], all[all.len() - 1]);
        assert_eq!(cuts(&sewn), 0, "{said}: cut");
        assert!(first.distance(start) <= 0.5 + AT, "{said}: begun at {first:?}");
        assert!(last.distance(pt(15.0, 15.0)) <= 3.0, "{said}: ended at {last:?}");
        let long = longest(&stitches(&sewn, id));
        assert!(long <= LENGTH + SLACK, "{said}: a stitch {long:.2} mm long");
    }
}

/// A rectangle 40 by 30 with a hole 10 across in its middle, and two
/// squares joined by a thin neck.
fn holed() -> Path {
    let mut holed = rect(0.0, 0.0, 40.0, 30.0);
    let hole = [pt(15.0, 10.0), pt(15.0, 20.0), pt(25.0, 20.0), pt(25.0, 10.0)];
    holed.subpaths.extend(Path::polyline(&hole, true).subpaths);
    holed
}

fn waisted() -> Path {
    let outline = [
        pt(0.0, 0.0),
        pt(14.0, 0.0),
        pt(14.0, 5.0),
        pt(18.0, 5.0),
        pt(18.0, 0.0),
        pt(32.0, 0.0),
        pt(32.0, 14.0),
        pt(18.0, 14.0),
        pt(18.0, 9.0),
        pt(14.0, 9.0),
        pt(14.0, 14.0),
        pt(0.0, 14.0),
    ];
    Path::polyline(&outline, true)
}

/// How much of an object's thread goes from one of its rings to
/// another, mm: the stitches whose two needle points aren't on the
/// same ring (the rings drawn finely, so that a needle point part way
/// round a ring's rounded corner is on its own ring and not nearer the
/// next one's).
fn between_rings(design: &Design, id: ObjectId, sewn: &StitchPlan) -> f64 {
    let area = design.object(id).unwrap().area();
    let rings: Vec<Vec<Point>> = (broidy_engine::stitch::contour::contour(&area, 1.0, 0.25).into_iter())
        .flatten()
        .collect();
    let ring_of = |at: Point| {
        (0..rings.len())
            .min_by(|a, b| off(&rings[*a..=*a], at).total_cmp(&off(&rings[*b..=*b], at)))
            .unwrap()
    };
    (stitches(sewn, id).iter())
        .filter(|stitch| ring_of(stitch.from) != ring_of(stitch.to))
        .map(Sewn::length)
        .sum()
}

#[test]
fn a_contour_with_a_hole_or_a_waist_ends_beside_its_end_point_with_no_more_thread_between_its_rings() {
    // A shape with a hole has rings round the hole as well, and one
    // that narrows parts into rings of its own each side: told to end,
    // each ends on its outermost ring beside the point, with no more
    // cuts and no more thread from ring to ring than with no point
    // said.
    for (said, path, end) in [
        ("with a hole", holed(), pt(17.0, 30.0)),
        ("waisted", waisted(), pt(32.0, 6.0)),
    ] {
        for spiral in [false, true] {
            let said = format!("{said}, {}", if spiral { "a spiral" } else { "rings" });
            let (plain, id) = one(path.clone(), contour(spiral), None, None);
            let was = plan::plan(&plain);
            let (design, id_told) = one(path.clone(), contour(spiral), None, Some(end));
            let sewn = plan::plan(&design);
            let all = points(&sewn, id_told);
            let last = all[all.len() - 1];
            println!(
                "contour {said}: {:.1} mm between rings and {} cuts with no point, {:.1} and {} told to end",
                between_rings(&plain, id, &was),
                cuts(&was),
                between_rings(&design, id_told, &sewn),
                cuts(&sewn),
            );
            assert!(last.distance(end) <= 0.5 + AT, "{said}: ended at {last:?}");
            assert!(
                cuts(&sewn) <= cuts(&was),
                "{said}: {} cuts for {}",
                cuts(&sewn),
                cuts(&was)
            );
            if !spiral {
                let (across, before) = (between_rings(&design, id_told, &sewn), between_rings(&plain, id, &was));
                assert!(
                    across <= before + 0.5,
                    "{said}: {across:.1} mm between rings, for {before:.1}"
                );
            }
        }
    }
}

// ------------------------------------------------------------- Ripple

#[test]
fn a_ripple_with_an_end_point_is_sewn_from_the_middle_out_and_ends_beside_it() {
    // A rectangle 40 by 30 in lines 2 mm apart, the outermost a
    // millimetre inside its outline: told to end part way along its far
    // side, it ends on that line, beside the point, in no more lengths
    // of thread than with no point said and with no stitch off its
    // lines. A spiral ends on its outside turn likewise.
    let end = pt(17.0, 30.0);
    for spiral in [false, true] {
        let said = if spiral { "a spiral" } else { "rings" };
        let ripple = Stitch::Ripple(RippleStitch {
            spiral,
            ..RippleStitch::default()
        });
        let (design, id) = one(rect(0.0, 0.0, 40.0, 30.0), ripple.clone(), None, Some(end));
        let sewn = plan::plan(&design);
        let (plain, plain_id) = one(rect(0.0, 0.0, 40.0, 30.0), ripple, None, None);
        let was = plan::plan(&plain);
        let all = points(&sewn, id);
        let last = all[all.len() - 1];
        assert!(last.distance(end) <= 1.0 + AT, "{said}: ended at {last:?}");
        assert_eq!(cuts(&sewn), cuts(&was), "{said}: cuts");
        let (thread, own) = (stitches(&sewn, id), stitches(&was, plain_id));
        let long = longest(&thread);
        assert!(long <= longest(&own) + 0.05, "{said}: a stitch {long:.2} mm long");
        if !spiral {
            let off = furthest_off(&thread, &as_lines(&own));
            assert!(off <= ON, "{said}: a stitch {off:.2} mm off its own lines");
        }
        // Told to start part way up its right side, and not to end: it
        // begins on its outermost line beside the point, and goes in.
        let start = pt(40.0, 11.0);
        let ripple = design.object(id).unwrap().stitch.clone();
        let (design, id) = one(rect(0.0, 0.0, 40.0, 30.0), ripple, Some(start), None);
        let sewn = plan::plan(&design);
        let all = points(&sewn, id);
        let (first, last) = (all[0], all[all.len() - 1]);
        assert!(first.distance(start) <= 1.0 + AT + 1.25, "{said}: begun at {first:?}");
        assert!(last.distance(pt(20.0, 15.0)) <= 9.0, "{said}: ended at {last:?}");
        assert_eq!(cuts(&sewn), cuts(&was), "{said}, told to start: cuts");
    }
}

// ----------------------------------------------------------- Appliqué

#[test]
fn an_applique_is_sewn_round_from_its_end_point_and_back_to_it() {
    // A patch 40 by 30: told to end part way along its far side. Each
    // of its three steps (the line it's placed by, its tack-down and
    // its cover) begins there and ends there, and none has a stitch
    // across the patch.
    let end = pt(17.0, 30.0);
    let (design, id) = one(
        rect(0.0, 0.0, 40.0, 30.0),
        Stitch::Applique(AppliqueStitch::default()),
        None,
        Some(end),
    );
    let sewn = plan::plan(&design);
    assert_eq!(sewn.blocks.len(), 3, "its three steps");
    let outline = lines(&design.object(id).unwrap().path);
    for (step, block) in sewn.blocks.iter().enumerate() {
        assert_eq!(block.runs.len(), 1, "step {step}: cut");
        let all = &block.runs[0].points;
        let (first, last) = (all[0], all[all.len() - 1]);
        assert!(first.distance(end) <= 4.0, "step {step}: begun at {first:?}");
        assert!(last.distance(end) <= 4.0, "step {step}: ended at {last:?}");
        // Every stitch within the cover's width of the outline.
        for two in all.windows(2) {
            let middle = two[0].midpoint(two[1]);
            assert!(off(&outline, middle) <= 3.0, "step {step}: a stitch through {middle:?}");
        }
    }
}

#[test]
fn an_applique_begins_at_its_start_point_and_its_cover_ends_at_its_end_point() {
    // The same patch told to start part way up its right side: each
    // step round from there and back. Told to end part way along its
    // far side as well: the line it's placed by and its tack-down round
    // from the start point, the cover round from the end point.
    let (start, end) = (pt(40.0, 11.0), pt(17.0, 30.0));
    for end in [None, Some(end)] {
        let (design, _) = one(
            rect(0.0, 0.0, 40.0, 30.0),
            Stitch::Applique(AppliqueStitch::default()),
            Some(start),
            end,
        );
        let sewn = plan::plan(&design);
        assert_eq!(sewn.blocks.len(), 3, "its three steps");
        for (step, block) in sewn.blocks.iter().enumerate() {
            assert_eq!(block.runs.len(), 1, "to {end:?}, step {step}: cut");
            let all = &block.runs[0].points;
            let (first, last) = (all[0], all[all.len() - 1]);
            let at = if step == 2 { end.unwrap_or(start) } else { start };
            assert!(first.distance(at) <= 4.0, "to {end:?}, step {step}: begun at {first:?}");
            assert!(last.distance(at) <= 4.0, "to {end:?}, step {step}: ended at {last:?}");
        }
    }
}

// ------------------------------------------------------------ Meander

/// An object's stitches against the ones it has with no point said:
/// every stitch of it on one of those, from end to end, and every one
/// of those sewn.
fn keeps_to_its_own_lines(said: &str, design: &Design, id: ObjectId) -> (Point, Point, Vec<Sewn>) {
    keeps_to_its_lines(said, design, id, (0, ON))
}

/// The same, of an object that may have more cuts than with no point
/// said, and stitches off its own by more: `(more, near)`.
fn keeps_to_its_lines(
    said: &str,
    design: &Design,
    id: ObjectId,
    (more, near): (usize, f64),
) -> (Point, Point, Vec<Sewn>) {
    let mut plain = design.clone();
    let object = plain.object_mut(id).unwrap();
    (object.start, object.end) = (None, None);
    let own = stitches(&plan::plan(&plain), id);
    let sewn = plan::plan(design);
    let thread = stitches(&sewn, id);
    let all = points(&sewn, id);
    let (cut, was_cut) = (cuts(&sewn), cuts(&plan::plan(&plain)));
    assert!(cut <= was_cut + more, "{said}: {cut} cuts, for {was_cut}");
    let off = furthest_off(&thread, &as_lines(&own));
    assert!(off <= near, "{said}: a stitch {off:.2} mm off its own lines");
    let bare = furthest_unsewn(&as_lines(&own), &thread);
    assert!(bare <= near, "{said}: {bare:.2} mm of its lines from any stitch");
    assert!(
        longest(&thread) <= longest(&own) + SLACK,
        "{said}: a stitch {:.2} mm long",
        longest(&thread)
    );
    (all[0], all[all.len() - 1], own)
}

/// The place on some stitches nearest a point.
fn nearest_on(own: &[Sewn], at: Point) -> Point {
    (own.iter())
        .filter_map(|stitch| polyline::nearest(&[stitch.from, stitch.to], at))
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
        .unwrap()
        .point
}

#[test]
fn a_meander_begins_at_its_start_point_and_ends_at_its_end_point_over_its_own_line() {
    // A square 40 mm across in one wandering line: each point is on its
    // outline, and the line's nearest place to it is where it begins,
    // or ends.
    let (start, end) = (pt(0.0, 13.0), pt(40.0, 29.0));
    let meander = Stitch::Meander(MeanderStitch::default());
    for (start, end) in [(Some(start), None), (None, Some(end)), (Some(start), Some(end))] {
        let said = format!("from {start:?} to {end:?}");
        let (design, id) = one(rect(0.0, 0.0, 40.0, 40.0), meander.clone(), start, end);
        let (first, last, own) = keeps_to_its_own_lines(&said, &design, id);
        if let Some(start) = start {
            let near = nearest_on(&own, start);
            assert!(
                first.distance(near) <= AT,
                "{said}: begun at {first:?}, {near:?} being nearest"
            );
        }
        if let Some(end) = end {
            let near = nearest_on(&own, end);
            assert!(
                last.distance(near) <= AT,
                "{said}: ended at {last:?}, {near:?} being nearest"
            );
        }
    }
}

// ------------------------------- The other kinds sewn along lines

/// The kinds sewn along lines of their own that are neither a running
/// stitch, a blanket stitch nor a meander: each on a line or a shape,
/// with a place on it to start at and one to end at.
fn other_lines() -> Vec<(&'static str, Path, Stitch, Point, Point)> {
    use broidy_engine::model::{BorderStitch, FlowStitch, MotifStitch, SashikoStitch};
    let open = Path::polyline(&[pt(0.0, 0.0), pt(40.0, 0.0), pt(40.0, 30.0)], false);
    let shape = rect(0.0, 0.0, 40.0, 30.0);
    let (right, far) = (pt(40.0, 11.0), pt(17.0, 30.0));
    let border = |passes: u32| {
        Stitch::Border(BorderStitch {
            passes,
            ..BorderStitch::default()
        })
    };
    let along = Stitch::Motif(MotifStitch {
        outline: true,
        ..MotifStitch::default()
    });
    vec![
        ("border, open", open.clone(), border(2), pt(15.0, 0.0), pt(40.0, 10.0)),
        ("border, open, once", open, border(1), pt(15.0, 0.0), pt(40.0, 10.0)),
        ("border, closed", shape.clone(), border(2), right, far),
        ("border, closed, once", shape.clone(), border(1), right, far),
        (
            "motif",
            shape.clone(),
            Stitch::Motif(MotifStitch::default()),
            right,
            far,
        ),
        ("motif, along its outline", shape.clone(), along, right, far),
        (
            "sashiko",
            shape.clone(),
            Stitch::Sashiko(SashikoStitch::default()),
            right,
            far,
        ),
        ("flow", shape, Stitch::Flow(FlowStitch::default()), right, far),
    ]
}

#[test]
fn the_other_kinds_sewn_along_lines_begin_and_end_at_their_points_over_their_own_stitches() {
    // A border, motifs in rows and along an outline, a sashiko and a
    // Flow Run: each begins at the place on its stitches nearest its
    // Start Point and ends at the place nearest its End Point, and gets
    // there over its own stitches, in their holes.
    let cases = (other_lines().into_iter()).flat_map(|(name, path, stitch, start, end)| {
        [(Some(start), None), (None, Some(end)), (Some(start), Some(end))]
            .map(|(start, end)| (name, path.clone(), stitch.clone(), start, end))
    });
    every(cases, |(name, path, stitch, start, end)| {
        let said = format!("{name}, from {start:?} to {end:?}");
        let (design, id) = one(path, stitch, start, end);
        // (A Flow Run's strokes are lengths of thread of their own,
        // sewn each after the nearest, and one that ends within a
        // millimetre of the next is sewn on to it by a stitch: begun
        // with another than it would be, they come in another order,
        // which here has one cut more, and such a stitch between two
        // others. It had both before it was taught to reach its points.)
        let but = if name == "flow" && start.is_some() {
            (1, 0.5)
        } else {
            (0, ON)
        };
        let (first, last, own) = keeps_to_its_lines(&said, &design, id, but);
        let (thread, was) = (stitches(&plan::plan(&design), id), &own);
        let length = |some: &[Sewn]| some.iter().map(Sewn::length).sum::<f64>();
        println!(
            "lines: {said}: {} stitches and {:.1} mm (was {} and {:.1})",
            thread.len(),
            length(&thread),
            was.len(),
            length(was)
        );
        if let Some(start) = start {
            let near = nearest_on(&own, start);
            assert!(
                first.distance(near) <= AT,
                "{said}: begun at {first:?}, {near:?} being nearest"
            );
        }
        if let Some(end) = end {
            let near = nearest_on(&own, end);
            assert!(
                last.distance(near) <= AT,
                "{said}: ended at {last:?}, {near:?} being nearest"
            );
        }
        // (No more gone over than half way round the shape for each
        // point, and the corners on the way; and of motifs round a
        // closed line, begun at the point, none but from the one point
        // to the other.)
        // A border round a shape too, which goes on one stitch to
        // the hole it began at, where it stops short of it.
        let most = if name == "motif, along its outline" || name.starts_with("border, closed") {
            if start.is_some() && end.is_some() { 90.0 } else { 3.0 }
        } else {
            80.0 * (usize::from(start.is_some()) + usize::from(end.is_some())) as f64
        };
        assert!(
            length(&thread) <= length(was) + most,
            "{said}: {:.1} mm of thread, for {:.1}",
            length(&thread),
            length(was)
        );
    });
}

// ------------------------------------------------------- Cross stitch

#[test]
fn cross_stitch_begins_at_its_start_point_and_ends_at_its_end_point_over_its_own_crosses() {
    // A square 30 mm across in crosses 2.5 mm wide: it begins and ends
    // at a corner of a cross no further from the point than the
    // nearest corner is (1 mm at most from either point here) and a
    // cross's width more, and gets there along the legs of its crosses.
    let (start, end) = (pt(30.0, 12.0), pt(11.0, 30.0));
    let crosses = Stitch::Cross(CrossStitch { cell: Some(2.5) });
    for (start, end) in [(Some(start), None), (None, Some(end)), (Some(start), Some(end))] {
        let said = format!("from {start:?} to {end:?}");
        let (design, id) = one(rect(0.0, 0.0, 30.0, 30.0), crosses.clone(), start, end);
        let (first, last, _) = keeps_to_its_own_lines(&said, &design, id);
        if let Some(start) = start {
            assert!(first.distance(start) <= 1.0 + 2.5 + SLACK, "{said}: begun at {first:?}");
        }
        if let Some(end) = end {
            assert!(last.distance(end) <= 1.0 + 2.5 + SLACK, "{said}: ended at {last:?}");
        }
    }
}

#[test]
fn cross_stitch_takes_the_corner_beside_its_point_that_its_legs_lead_to() {
    // The legs of crosses lead from a corner to every other corner
    // only, and to the ones between by way of the upright stitch at a
    // row's end. A rectangle 40 by 30 told to end 17 mm along its far
    // side has its nearest corner, half a millimetre away, among those
    // its last row doesn't lead to: it ends at the corner beside that
    // one, and not after going round by the end of a row.
    let end = pt(17.0, 30.0);
    let crosses = Stitch::Cross(CrossStitch { cell: Some(2.5) });
    let (design, id) = one(rect(0.0, 0.0, 40.0, 30.0), crosses, None, Some(end));
    let (_, last, own) = keeps_to_its_own_lines("to 17,30", &design, id);
    let more = sewn_length(&stitches(&plan::plan(&design), id)) - sewn_length(&own);
    assert!(last.distance(end) <= 0.5 + 2.5 + SLACK, "ended at {last:?}");
    let leg = 2.5 * 2f64.sqrt();
    assert!(more <= 8.0 * leg, "{more:.1} mm of legs sewn again");
}

// --------------------------------------------------------------- Fill

fn filled(angle: f64) -> Stitch {
    Stitch::Fill(FillStitch {
        angle,
        ..FillStitch::default()
    })
}

/// How far from a row of its own a stitch of a fill's top may lie, mm:
/// a turn at the other end of a row than it has with no point said is
/// between two of its rows, and where the two aren't as long as each
/// other (an outline that slants) it's the one stitch from the end of
/// the shorter to the end of the longer, the step between them being
/// too short to sew by itself.
const ROW: f64 = 0.5;

/// What's asked of a kind that covers its shape in rows, wherever it's
/// told to begin and to end: as many lengths of thread as with no point
/// said; its top the rows it has then, every stitch of it on one of
/// them and every one of them sewn, in no more thread and none of them
/// twice; no stitch longer; no more carried thread in sight; what's
/// carried under it no more than `most_under` mm longer; and its last
/// needle point one of its top. Its first and last needle points.
fn keeps_its_rows(said: &str, design: &Design, id: ObjectId, most_under: f64) -> (Point, Point) {
    keeps_its_top(said, design, id, ROW, most_under)
}

/// The same of any kind whose top hides what's under it, each stitch of
/// its top no further than `near` from one it has with no point said.
fn keeps_its_top(said: &str, design: &Design, id: ObjectId, near: f64, most_under: f64) -> (Point, Point) {
    keeps_its_top_but(said, design, id, (near, most_under, 0.0))
}

/// The same, of an object that may have `more_seen` mm more carried
/// thread in sight than with no point said: `(near, most_under,
/// more_seen)`.
fn keeps_its_top_but(
    said: &str,
    design: &Design,
    id: ObjectId,
    (near, most_under, more_seen): (f64, f64, f64),
) -> (Point, Point) {
    let mut plain = design.clone();
    let object = plain.object_mut(id).unwrap();
    (object.start, object.end) = (None, None);
    let (was, sewn) = (plan::plan(&plain), plan::plan(design));
    let (own, thread) = (stitches(&was, id), stitches(&sewn, id));
    let all = points(&sewn, id);
    assert_eq!(cuts(&sewn), cuts(&was), "{said}: cuts");
    let tops = |some: &[Sewn]| -> Vec<Sewn> { some.iter().copied().filter(Sewn::top).collect() };
    let (own_top, top) = (tops(&own), tops(&thread));
    let own_lines = as_lines(&own_top);
    for stitch in &top {
        let off = furthest_off(&[*stitch], &own_lines);
        assert!(
            off <= near,
            "{said}: a stitch of its top from {:.2},{:.2} to {:.2},{:.2} is {off:.2} mm off its own",
            stitch.from.x,
            stitch.from.y,
            stitch.to.x,
            stitch.to.y
        );
    }
    let bare = furthest_unsewn(&as_lines(&own_top), &top);
    assert!(
        bare <= near,
        "{said}: {bare:.2} mm of its top from any stitch of its top now"
    );
    // (Thread carried under the top is in stitches of 3 mm, as it's
    // carried anywhere: longer than the stitches of a top whose own
    // are shorter.)
    let long = longest(&thread);
    assert!(
        long <= longest(&own).max(3.0) + SLACK,
        "{said}: a stitch {long:.2} mm long"
    );
    let (length, was_length) = (sewn_length(&top), sewn_length(&own_top));
    assert!(
        (length - was_length).abs() <= was_length * 0.01,
        "{said}: {length:.1} mm of thread on top, for {was_length:.1}"
    );
    let (seen, was_seen) = (carried_in_sight(&sewn, id), carried_in_sight(&was, id));
    assert!(
        seen <= was_seen + more_seen + SLACK,
        "{said}: {seen:.1} mm of carried thread in sight, for {was_seen:.1}"
    );
    let (under, was_under) = (sewn_length(&thread) - length, sewn_length(&own) - was_length);
    println!(
        "rows: {said}: {} needle points and {:.1} mm (was {} and {:.1}), {under:.1} mm of it under the top (was {was_under:.1}), {seen:.1} mm in sight (was {was_seen:.1})",
        all.len(),
        sewn_length(&thread),
        points(&was, id).len(),
        sewn_length(&own),
    );
    assert!(
        under <= was_under + most_under,
        "{said}: {under:.1} mm of thread under its top, for {was_under:.1}"
    );
    let last_layer = sewn
        .steps()
        .filter(|step| step.object == id)
        .last()
        .map(|step| step.layer);
    assert_eq!(last_layer, Some(Layer::Top), "{said}: its last needle point");
    (all[0], all[all.len() - 1])
}

#[test]
fn a_fill_with_a_hole_ends_at_its_end_point_and_begins_at_its_start_point() {
    // A rectangle 40 by 30 with a hole 10 across in its middle: its
    // rows are in four sections, above the hole, either side of it and
    // below. Told to end on its outline or on the hole's edge, the
    // section the point is on is the last and ends there; told to
    // start, the needle goes in at the point. The thread gets from one
    // section to the next as it always did, the nearest next by the
    // shortest way, which leaves some of it in sight over rows already
    // sewn: 19.5 to 29.5 mm at these places (on 97439fc 34.8 mm at five
    // of them and 26.7 at the sixth). With no point the sections are
    // sewn in an order that leaves none in sight (`tests/carried.rs`),
    // which isn't done yet for a fill told where to start or to end:
    // so the 30 mm more than with no point that's let pass here is
    // what such a fill is short of, to come down to nothing when it's
    // sewn in such an order too.
    let mut holed = rect(0.0, 0.0, 40.0, 30.0);
    let hole = [pt(15.0, 10.0), pt(15.0, 20.0), pt(25.0, 20.0), pt(25.0, 10.0)];
    holed.subpaths.extend(Path::polyline(&hole, true).subpaths);
    let ends = [
        ("its far side", pt(17.0, 30.0)),
        ("its near side", pt(23.0, 0.0)),
        ("its left side", pt(0.0, 14.0)),
        ("its right side", pt(40.0, 16.0)),
        ("the hole's left edge", pt(15.0, 15.0)),
        ("the hole's far edge", pt(20.0, 20.0)),
    ];
    let cases = ends.into_iter().flat_map(|(name, end)| {
        [(None, Some(end)), (Some(pt(40.0, 11.0)), Some(end))].map(|(start, end)| (name, start, end))
    });
    let cases = cases.chain([("a start alone", Some(pt(40.0, 11.0)), None)]);
    every(cases, |(name, start, end)| {
        let said = format!("a hole, {name}, from {start:?} to {end:?}");
        let (design, id) = one(holed.clone(), filled(0.0), start, end);
        let (first, last) = keeps_its_top_but(&said, &design, id, (ROW, 100.0, 30.0));
        if let Some(start) = start {
            assert!(first.distance(start) <= 1.0, "{said}: begun at {first:?}");
        }
        if let Some(end) = end {
            assert!(last.distance(end) <= 1.0, "{said}: ended at {last:?}");
        }
    });
}

/// A fill whose rows turn with its shape.
fn turning() -> Stitch {
    Stitch::Fill(FillStitch {
        turning: true,
        ..FillStitch::default()
    })
}

/// Shapes for a fill whose rows turn: each with a place on its edge to
/// end at and one to start at.
fn turning_shapes() -> Vec<(&'static str, Path, Point, Point)> {
    // A crescent: the rows fan round it.
    let mut bow = Vec::new();
    for k in 0..=24 {
        let a = std::f64::consts::PI * k as f64 / 24.0;
        bow.push(pt(20.0 - 20.0 * a.cos(), 20.0 * a.sin()));
    }
    for k in (0..=24).rev() {
        let a = std::f64::consts::PI * k as f64 / 24.0;
        bow.push(pt(20.0 - 12.0 * a.cos(), 12.0 * a.sin()));
    }
    vec![
        ("a bar", rect(0.0, 0.0, 40.0, 8.0), pt(17.0, 8.0), pt(25.0, 0.0)),
        ("a wide bar", rect(0.0, 0.0, 40.0, 20.0), pt(17.0, 20.0), pt(25.0, 0.0)),
        (
            "a bow",
            Path::polyline(&bow, true),
            pt(20.0, 20.0),
            pt(30.0, 12.0 * 0.866),
        ),
    ]
}

#[test]
fn a_fill_whose_rows_turn_begins_at_its_start_point_and_ends_at_its_end_point() {
    // Its rows go across the shape and turn with it, as a satin's
    // stitches do: told to end part way along, it ends there with the
    // rows it has anyway, the thread carried along the shape under the
    // rows still to come; told to start part way along, the needle
    // goes in there and comes under the rows to where they begin.
    let cases = (turning_shapes().into_iter()).flat_map(|(name, path, end, start)| {
        [(None, Some(end)), (Some(start), None), (Some(start), Some(end))]
            .map(|(start, end)| (name, path.clone(), start, end))
    });
    every(cases, |(name, path, start, end)| {
        let said = format!("{name}, from {start:?} to {end:?}");
        let (design, id) = one(path, turning(), start, end);
        // (Carried: from the edge to the middle of the shape, along it
        // and out to the edge again, to end; and along the edge from
        // the start. Told to start and not where to end, it's begun at
        // its end nearer the point, as it was: sewn from its other end
        // its rows are the same rows a hair along, as a satin's are.)
        let near = if end.is_none() { 0.2 } else { ON };
        let (first, last) = keeps_its_top(&said, &design, id, near, 80.0);
        if let Some(start) = start {
            assert!(first.distance(start) <= 1.0, "{said}: begun at {first:?}");
        }
        if let Some(end) = end {
            assert!(last.distance(end) <= 1.0, "{said}: ended at {last:?}");
        }
    });
}

#[test]
fn a_fill_ends_at_its_end_point_under_rows_of_its_own_still_to_come() {
    // A rectangle 40 by 30 in rows along it, at 45 degrees and upright:
    // told to end part way along each of its four sides, it ends there,
    // whether that's where its rows end or part way along its first or
    // last row; its rows are the ones it has with no point said.
    for angle in [0.0, 45.0, 90.0] {
        for end in [pt(17.0, 30.0), pt(40.0, 11.0), pt(17.0, 0.0), pt(0.0, 22.0)] {
            let said = format!("rows at {angle}, to {},{}", end.x, end.y);
            let (design, id) = one(rect(0.0, 0.0, 40.0, 30.0), filled(angle), None, Some(end));
            let (_, last) = keeps_its_rows(&said, &design, id, 60.0);
            assert!(last.distance(end) <= 1.0, "{said}: ended at {last:?}");
        }
    }
}

#[test]
fn a_fill_begins_at_its_start_point() {
    // Told to start part way down its right side: the needle goes in
    // there, and comes to where its stitches begin under them. Told to
    // end as well, on another side or on the same one: both.
    let start = pt(40.0, 11.0);
    for angle in [0.0, 45.0] {
        for end in [None, Some(pt(17.0, 30.0)), Some(pt(40.0, 25.0)), Some(pt(0.0, 5.0))] {
            let said = format!("rows at {angle}, to {end:?}");
            let (design, id) = one(rect(0.0, 0.0, 40.0, 30.0), filled(angle), Some(start), end);
            let (first, last) = keeps_its_rows(&said, &design, id, 100.0);
            assert!(first.distance(start) <= 1.0, "{said}: begun at {first:?}");
            if let Some(end) = end {
                assert!(last.distance(end) <= 1.0, "{said}: ended at {last:?}");
            }
        }
    }
}

#[test]
fn a_round_fill_ends_at_its_end_point() {
    // A disc 30 mm across: told to end at eight places round it, where
    // its rows end and where they lie along its edge.
    for k in 0..8 {
        let turn = f64::from(k) * std::f64::consts::FRAC_PI_4 + 0.2;
        let end = pt(15.0 * turn.cos(), 15.0 * turn.sin());
        let said = format!("a disc, to {:.1},{:.1}", end.x, end.y);
        let (design, id) = one(Path::circle(pt(0.0, 0.0), 15.0), filled(0.0), None, Some(end));
        let (_, last) = keeps_its_rows(&said, &design, id, 60.0);
        assert!(last.distance(end) <= 1.0, "{said}: ended at {last:?}");
    }
}

// ----------------------------------------------------------- Couching

#[test]
fn couching_does_as_it_did() {
    // A closed line of yarn goes round from its end point and back to
    // it; an open one is sewn whole towards whichever of its ends is
    // nearer, and finishes at that end, nothing sewn on from there; a
    // shape filled with yarn ends where its rows do.
    let couching = Stitch::Couching(CouchingStitch::default());
    let end = pt(17.0, 30.0);
    let (design, id) = one(rect(0.0, 0.0, 40.0, 30.0), couching.clone(), None, Some(end));
    let all = points(&plan::plan(&design), id);
    assert!(all[0].distance(end) <= 1.5 && all[all.len() - 1].distance(end) <= 1.5);
    let path = Path::polyline(&[pt(0.0, 0.0), pt(40.0, 0.0), pt(40.0, 30.0)], false);
    let (design, id) = one(path.clone(), couching.clone(), None, Some(pt(15.0, 0.0)));
    let all = points(&plan::plan(&design), id);
    assert!(
        all[all.len() - 1].distance(pt(0.0, 0.0)) <= 1.5,
        "{:?}",
        all[all.len() - 1]
    );
    assert!(all[0].distance(pt(40.0, 30.0)) <= 1.5, "{:?}", all[0]);
    let drawn = lines(&path);
    assert!(all.iter().all(|at| off(&drawn, *at) <= 2.0));
    let filled = Stitch::Couching(CouchingStitch {
        fill: true,
        ..CouchingStitch::default()
    });
    let (with, id) = one(rect(0.0, 0.0, 40.0, 30.0), filled.clone(), None, Some(end));
    let (without, other) = one(rect(0.0, 0.0, 40.0, 30.0), filled, None, None);
    assert_eq!(points(&plan::plan(&with), id), points(&plan::plan(&without), other));
}

// ------------------------------------------- On to what's sewn next

/// An object told to end at `end` and to sew on to the next, which
/// begins `beside` it, 2 mm from the point: how long the stitches sewn
/// from one to the other are, mm, and how many lengths of thread the
/// plan is. That's the line of stitches across the object, where it
/// ends somewhere else than it's told: sewn on from wherever it does
/// end.
fn sewn_on_to_the_next(path: Path, stitch: Stitch, end: Point, beside: Point) -> (f64, usize) {
    let mut design = Design::new("t");
    let mut object = Object::new(path, stitch, RED);
    object.end = Some(end);
    object.carry_after = Some(broidy_engine::model::Carry::Run);
    design.add(object);
    let next = design.add(Object::new(
        Path::line(beside, beside + (beside - end) * 3.0),
        run(1, 1),
        RED,
    ));
    let sewn = plan::plan(&design);
    let link: f64 = (stitches(&sewn, next).iter())
        .filter(|stitch| stitch.layers.0 == Layer::Travel || stitch.layers.1 == Layer::Travel)
        .map(Sewn::length)
        .sum();
    // (With the stitch from the object's last needle point to the
    // first of them.)
    let steps: Vec<plan::Step> = sewn.steps().collect();
    let joint: f64 = (steps.windows(2))
        .filter(|two| two[0].object != next && two[1].object == next && two[0].run == two[1].run)
        .map(|two| two[0].point.distance(two[1].point))
        .sum();
    (link + joint, sewn.runs().count())
}

/// The kinds that reach an end point on their own lines, each told to
/// end part way round, or along, with the next object beside the point.
fn ended_and_sewn_on(kind: &str) -> (f64, usize) {
    let shape = rect(0.0, 0.0, 40.0, 30.0);
    let open = Path::polyline(&[pt(0.0, 0.0), pt(40.0, 0.0), pt(40.0, 30.0)], false);
    // Part way along the shape's far side, and beside it, outside; and
    // part way along the line's first leg.
    let (far, below) = (pt(17.0, 30.0), pt(17.0, 32.0));
    let (along, above) = (pt(15.0, 0.0), pt(15.0, -2.0));
    match kind {
        "run, open" => sewn_on_to_the_next(open, run(1, 1), along, above),
        "run, closed, three times" => sewn_on_to_the_next(shape, run(3, 1), far, below),
        "blanket, open" => sewn_on_to_the_next(open, blanket(), along, above),
        "blanket, closed" => sewn_on_to_the_next(shape, blanket(), far, below),
        "satin line" => sewn_on_to_the_next(
            Path::line(pt(0.0, 0.0), pt(40.0, 0.0)),
            column(4.0),
            pt(15.0, 2.0),
            pt(15.0, 4.0),
        ),
        "contour, rings" => sewn_on_to_the_next(shape, contour(false), far, below),
        "contour, a spiral" => sewn_on_to_the_next(shape, contour(true), far, below),
        "applique" => sewn_on_to_the_next(shape, Stitch::Applique(AppliqueStitch::default()), far, below),
        "meander" => sewn_on_to_the_next(shape, Stitch::Meander(MeanderStitch::default()), far, below),
        "cross" => sewn_on_to_the_next(shape, Stitch::Cross(CrossStitch { cell: Some(2.5) }), far, below),
        "fill" => sewn_on_to_the_next(shape, filled(0.0), far, below),
        _ => unreachable!(),
    }
}

/// Sewn on to an object that begins 2 mm from the end point, the
/// stitches between the two are no more than a few millimetres: none
/// goes across the object from where it would end by itself. (A
/// meander's line and a cross's corner may be a little further from a
/// point on the outline than a line's own stitches are.)
#[test]
fn what_is_sewn_on_from_an_end_point_doesnt_cross_the_object() {
    let kinds = [
        ("run, open", 3.0),
        ("run, closed, three times", 3.0),
        ("blanket, open", 3.0),
        ("blanket, closed", 3.0),
        ("satin line", 3.5),
        ("contour, rings", 3.5),
        ("contour, a spiral", 3.5),
        ("applique", 6.0),
        ("meander", 6.0),
        ("cross", 5.0),
        ("fill", 3.5),
    ];
    let mut across: Vec<String> = Vec::new();
    for (kind, most) in kinds {
        let (sewn_on, lengths) = ended_and_sewn_on(kind);
        println!("sewn on: {kind}: {sewn_on:.1} mm, {lengths} lengths of thread");
        if sewn_on > most {
            across.push(format!(
                "{kind}: {sewn_on:.1} mm sewn on to the next, for {most} at most"
            ));
        }
    }
    assert!(across.is_empty(), "{across:#?}");
}

// --------------------------------------------------- The other kinds

/// What a kind does with a start and an end point away from where it
/// begins and ends by itself: said in figures, for the kinds that
/// aren't taught to reach them.
struct Found {
    /// How far its first needle point is from the start asked for, and
    /// its last from the end, mm; and the same with neither said.
    begins: f64,
    ends: f64,
    begins_plain: f64,
    ends_plain: f64,
    /// Lengths of thread, with the points and without.
    lengths: (usize, usize),
    /// Its longest stitch, with and without.
    longest: (f64, f64),
    /// Needle points, with and without.
    count: (usize, usize),
    /// The furthest any stitch of it comes off the stitches it has with
    /// neither point: nothing, where the points only change the order
    /// and the way its lines are sewn.
    off_own: f64,
    /// The furthest any stitch lies outside the shape, mm, with and
    /// without.
    outside: (f64, f64),
    /// Thread not of the top lying on top stitches in sight, mm, with
    /// and without.
    in_sight: (f64, f64),
}

fn found(path: &Path, stitch: &Stitch, start: Option<Point>, end: Option<Point>) -> Found {
    let (plain, id) = one(path.clone(), stitch.clone(), None, None);
    let (told, _) = one(path.clone(), stitch.clone(), start, end);
    let (plain, told) = (plan::plan(&plain), plan::plan(&told));
    let (own, thread) = (stitches(&plain, id), stitches(&told, id));
    let (was, all) = (points(&plain, id), points(&told, id));
    let far = |from: Option<Point>, at: Point| from.map_or(0.0, |from| from.distance(at));
    let area = Object::new(path.clone(), stitch.clone(), RED).area();
    let outside = |thread: &[Sewn]| {
        if path.is_closed() {
            (thread.iter())
                .flat_map(Sewn::along)
                .filter(|at| !area.contains(*at))
                .map(|at| off(&lines(path), at))
                .fold(0.0, f64::max)
        } else {
            0.0
        }
    };
    Found {
        begins: far(start, all[0]),
        ends: far(end, all[all.len() - 1]),
        begins_plain: far(start, was[0]),
        ends_plain: far(end, was[was.len() - 1]),
        lengths: (told.runs().count(), plain.runs().count()),
        longest: (longest(&thread), longest(&own)),
        count: (all.len(), was.len()),
        off_own: furthest_off(&thread, &as_lines(&own)),
        outside: (outside(&thread), outside(&own)),
        in_sight: (carried_in_sight(&told, id), carried_in_sight(&plain, id)),
    }
}

/// The kinds whose thread lies on stitches of their own that are sewn
/// already more with an end point than without: a fill with a hole in
/// it, whose rows are in several sections, and a tartan, of several
/// threads. Their thread is carried from one section, or stripe, to the
/// next inside the shape, where the stitches to come hide it; kept for
/// last, the section nearest the end point is come to over more of
/// what's sewn (25 mm more of it in sight on this tartan; on this fill
/// none more at this end point since the section is sewn to end at it,
/// and up to 10 mm more at others, which the fill's own test says).
/// It's what's found of them, and isn't put right here.
/// (With neither point the fill has none in sight now,
/// `tests/carried.rs`.)
const MORE_IN_SIGHT: [&str; 2] = ["fill, with a hole", "tartan"];

/// The kinds that aren't taught to reach their points: what each does
/// with a start part way down its right side and an end part way along
/// its far side (of a line: part way along each leg). None sews a
/// stitch across itself for them: with the points each is the stitches
/// it has without them, in another order or begun elsewhere, no stitch
/// longer, nothing further outside its shape, and (but for the two
/// above) nothing more in sight; and each begins and ends no further
/// from its points than it did.
#[test]
fn the_other_kinds_only_turn_their_own_stitches_toward_their_points() {
    let reached = [
        "run", "blanket", "satin", "contour", "ripple", "meander", "cross", "applique", "couching", "border", "motif",
        "sashiko",
    ];
    for (name, path, stitch) in every_kind() {
        if reached.iter().any(|kind| name.starts_with(kind)) {
            continue;
        }
        let (start, end) = if path.is_closed() {
            (pt(40.0, 11.0), pt(17.0, 30.0))
        } else {
            (pt(15.0, 0.0), pt(40.0, 10.0))
        };
        for (start, end) in [(Some(start), None), (None, Some(end)), (Some(start), Some(end))] {
            let f = found(&path, &stitch, start, end);
            let said = format!(
                "{name}, from {} to {}",
                start.map_or("-".to_string(), |p| format!("{},{}", p.x, p.y)),
                end.map_or("-".to_string(), |p| format!("{},{}", p.x, p.y)),
            );
            println!(
                "found: {said}: begins {:.1} mm off (was {:.1}), ends {:.1} mm off (was {:.1}); \
                 {} lengths (was {}); longest stitch {:.2} (was {:.2}); {} points (was {}); \
                 {:.2} mm off its own stitches; {:.2} mm outside (was {:.2}); {:.1} mm in sight (was {:.1})",
                f.begins,
                f.begins_plain,
                f.ends,
                f.ends_plain,
                f.lengths.0,
                f.lengths.1,
                f.longest.0,
                f.longest.1,
                f.count.0,
                f.count.1,
                f.off_own,
                f.outside.0,
                f.outside.1,
                f.in_sight.0,
                f.in_sight.1,
            );
            assert!(
                f.begins <= f.begins_plain + SLACK,
                "{said}: begins {:.1} mm off",
                f.begins
            );
            assert!(f.ends <= f.ends_plain + SLACK, "{said}: ends {:.1} mm off", f.ends);
            assert!(
                f.lengths.0 <= f.lengths.1 + 1,
                "{said}: {} lengths of thread",
                f.lengths.0
            );
            assert!(
                f.longest.0 <= f.longest.1 + SLACK,
                "{said}: a stitch {:.2} mm long",
                f.longest.0
            );
            assert!(f.off_own <= AT, "{said}: a stitch {:.2} mm off its own", f.off_own);
            assert!(
                f.outside.0 <= f.outside.1 + SLACK,
                "{said}: {:.2} mm outside",
                f.outside.0
            );
            if !MORE_IN_SIGHT.contains(&name) {
                assert!(
                    f.in_sight.0 <= f.in_sight.1 + SLACK,
                    "{said}: {:.1} mm in sight",
                    f.in_sight.0
                );
            }
        }
    }
}

// ----------------------------------------------------------- Pictures

/// A picture of a plan, as an SVG: above, its thread as it lies (every
/// stitch as wide as a thread, in the object's color); below, its
/// stitches as lines, from blue for the first sewn to red for
/// the last, what's carried dashed in black, a dot at every needle
/// point; on both the start point asked for (green, a triangle), the
/// end point (red, a square) and a black ring where the needle comes
/// out last.
fn picture(title: &str, design: &Design) -> String {
    use std::fmt::Write;
    let sewn = plan::plan(design);
    let steps: Vec<plan::Step> = sewn.steps().collect();
    let mut bounds = Rect::of(&steps.iter().map(|step| step.point).collect::<Vec<_>>());
    for object in &design.objects {
        bounds = bounds.union(object.bounds());
    }
    let bounds = bounds.inflated(4.0);
    let (w, h) = (bounds.width(), bounds.height());
    // (One over the other, on a square page.)
    let side = w.max(2.0 * h + 7.0);
    let mut out = String::new();
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {side} {side}">"#,
        side * 12.0,
        side * 12.0,
    );
    let _ = writeln!(out, r##"<rect width="100%" height="100%" fill="#f4f1ea"/>"##);
    let _ = writeln!(
        out,
        r##"<text x="1" y="3.2" font-family="Helvetica" font-size="2.6" fill="#222">{title}: {} needle points, {} lengths of thread</text>"##,
        sewn.stitch_count(),
        sewn.runs().count()
    );
    let marks = |out: &mut String| {
        for object in &design.objects {
            if let Some(at) = object.start {
                let _ = writeln!(
                    out,
                    r##"<circle cx="{}" cy="{}" r="1.3" fill="#34C759" stroke="#222" stroke-width="0.15"/><path d="M{} {} l1.2 0.7 l-1.2 0.7 Z" fill="#fff"/>"##,
                    at.x,
                    at.y,
                    at.x - 0.4,
                    at.y - 0.7
                );
            }
            if let Some(at) = object.end {
                let _ = writeln!(
                    out,
                    r##"<circle cx="{}" cy="{}" r="1.3" fill="#FF3B30" stroke="#222" stroke-width="0.15"/><rect x="{}" y="{}" width="1" height="1" fill="#fff"/>"##,
                    at.x,
                    at.y,
                    at.x - 0.5,
                    at.y - 0.5
                );
            }
        }
        if let Some(last) = steps.last() {
            let _ = writeln!(
                out,
                r##"<circle cx="{}" cy="{}" r="1.9" fill="none" stroke="#000" stroke-width="0.3"/>"##,
                last.point.x, last.point.y
            );
        }
    };
    for panel in 0..2 {
        let _ = writeln!(
            out,
            r#"<g transform="translate({} {})">"#,
            -bounds.min.x,
            5.0 + panel as f64 * (h + 2.0) - bounds.min.y
        );
        for object in &design.objects {
            let _ = writeln!(
                out,
                r##"<path d="{}" fill="none" stroke="#999" stroke-width="0.1"/>"##,
                object.path.to_svg(3)
            );
        }
        for (k, two) in steps.windows(2).enumerate() {
            let (a, b) = (two[0], two[1]);
            let line = format!(
                r#"x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}""#,
                a.point.x, a.point.y, b.point.x, b.point.y
            );
            let same = (a.block, a.run) == (b.block, b.run);
            if panel == 0 {
                if same {
                    let _ = writeln!(
                        out,
                        r#"<line {line} stroke="{}" stroke-width="0.4" stroke-linecap="round"/>"#,
                        a.color.to_hex()
                    );
                }
                continue;
            }
            let carried = a.layer == Layer::Travel || b.layer == Layer::Travel;
            if !same {
                let _ = writeln!(
                    out,
                    r##"<line {line} stroke="#000" stroke-width="0.12" stroke-dasharray="0.3 0.5"/>"##
                );
            } else if carried {
                let _ = writeln!(
                    out,
                    r##"<line {line} stroke="#000" stroke-width="0.25" stroke-dasharray="0.8 0.4"/>"##
                );
            } else {
                let hue = 240.0 * (1.0 - k as f64 / (steps.len() - 1).max(1) as f64);
                let _ = writeln!(
                    out,
                    r#"<line {line} stroke="hsl({hue:.0} 90% 45%)" stroke-width="0.16"/>"#
                );
            }
        }
        if panel == 1 {
            for step in &steps {
                let _ = writeln!(
                    out,
                    r##"<circle cx="{:.3}" cy="{:.3}" r="0.16" fill="#222"/>"##,
                    step.point.x, step.point.y
                );
            }
        }
        marks(&mut out);
        out.push_str("</g>\n");
    }
    out.push_str("</svg>\n");
    out
}

/// The designs the pictures are of: each kind told where to end, or to
/// start and to end, away from where it would by itself; the last few
/// with an object sewn on to from the end point.
fn pictured() -> Vec<(String, Design)> {
    let mut all = pictured_before();
    // The satins that are made whole: told to end, and to start too.
    let names = [
        ("leaning", "satin-leaning"),
        ("a zigzag", "satin-zigzag"),
        ("an S stitch", "satin-s-stitch"),
        ("with a figure", "satin-figure"),
        ("between two closed sides", "satin-closed-sides"),
        ("a letter O", "satin-letter-o"),
    ];
    for (name, mut design, id, end, start) in other_satins() {
        let Some((_, file)) = names.iter().find(|(of, _)| *of == name) else {
            continue;
        };
        design.object_mut(id).unwrap().end = Some(end);
        all.push((format!("{file}-end"), design.clone()));
        design.object_mut(id).unwrap().start = Some(start);
        all.push((format!("{file}-start-end"), design.clone()));
        design.object_mut(id).unwrap().end = None;
        all.push((format!("{file}-start"), design));
    }
    // A fill with a hole, told to end on its near side and on the
    // hole's edge.
    let mut holed = rect(0.0, 0.0, 40.0, 30.0);
    let hole = [pt(15.0, 10.0), pt(15.0, 20.0), pt(25.0, 20.0), pt(25.0, 10.0)];
    holed.subpaths.extend(Path::polyline(&hole, true).subpaths);
    for (file, end) in [("near-side", pt(23.0, 0.0)), ("hole-edge", pt(15.0, 15.0))] {
        let ended = one(holed.clone(), filled(0.0), None, Some(end)).0;
        all.push((format!("holed-fill-end-{file}"), ended));
    }
    // A fill whose rows turn: told to end, to start, and both.
    for (name, path, end, start) in turning_shapes() {
        let file = name.replace(' ', "-");
        let ended = one(path.clone(), turning(), None, Some(end)).0;
        all.push((format!("turning-{file}-end"), ended));
        let begun = one(path.clone(), turning(), Some(start), None).0;
        all.push((format!("turning-{file}-start"), begun));
        let both = one(path, turning(), Some(start), Some(end)).0;
        all.push((format!("turning-{file}-start-end"), both));
    }
    // The other kinds sewn along lines: told to end, and to start too.
    for (name, path, stitch, start, end) in other_lines() {
        let file = name.replace(", ", "-").replace(' ', "-");
        let ended = one(path.clone(), stitch.clone(), None, Some(end)).0;
        all.push((format!("lines-{file}-end"), ended));
        let both = one(path, stitch, Some(start), Some(end)).0;
        all.push((format!("lines-{file}-start-end"), both));
    }
    all
}

fn pictured_before() -> Vec<(String, Design)> {
    pictured_first()
        .into_iter()
        .map(|(name, design)| (name.to_string(), design))
        .collect()
}

fn pictured_first() -> Vec<(&'static str, Design)> {
    let shape = || rect(0.0, 0.0, 40.0, 30.0);
    let open = || Path::polyline(&[pt(0.0, 0.0), pt(40.0, 0.0), pt(40.0, 30.0)], false);
    let (right, far) = (pt(40.0, 11.0), pt(17.0, 30.0));
    let (along, down) = (pt(15.0, 0.0), pt(40.0, 10.0));
    let of = |path: Path, stitch: Stitch, start: Option<Point>, end: Option<Point>| one(path, stitch, start, end).0;
    let fonts = fonts();
    let mut word = text::object(Lettering::new("Tk", "Relief SingleLine", 30.0), &fonts, RED).unwrap();
    let strokes = lines(&word.path);
    word.end = (strokes.iter())
        .filter_map(|line| polyline::nearest(line, word.bounds().center()))
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
        .map(|near| near.point);
    let mut lettered = Design::new("t");
    lettered.add(word);
    let mut h = text::object(Lettering::new("H", "Graduate", 30.0), &fonts, RED).unwrap();
    h.stitch = Stitch::Satin(SatinStitch::auto());
    let box_of = h.bounds();
    h.end = Some(pt(box_of.min.x, box_of.min.y + box_of.height() * 0.75));
    let mut letter = Design::new("t");
    letter.add(h);
    let mitred = Stitch::Satin(SatinStitch {
        corners: SatinCorners::Mitred,
        ..SatinStitch::of_width(6.0)
    });
    let legs = Path::polyline(&[pt(0.0, 0.0), pt(0.0, 30.0), pt(30.0, 30.0), pt(30.0, 60.0)], false);
    let mut holed = shape();
    let hole = [pt(15.0, 10.0), pt(15.0, 20.0), pt(25.0, 20.0), pt(25.0, 10.0)];
    holed.subpaths.extend(Path::polyline(&hole, true).subpaths);
    let sewn_on = |path: Path, stitch: Stitch, end: Point, beside: Point| {
        let mut design = Design::new("t");
        let mut object = Object::new(path, stitch, RED);
        object.end = Some(end);
        object.carry_after = Some(broidy_engine::model::Carry::Run);
        design.add(object);
        design.add(Object::new(
            Path::line(beside, beside + (beside - end) * 3.0),
            run(1, 1),
            RED,
        ));
        design
    };
    let crosses = || Stitch::Cross(CrossStitch { cell: Some(2.5) });
    let meander = || Stitch::Meander(MeanderStitch::default());
    let patch = || Stitch::Applique(AppliqueStitch::default());
    vec![
        ("run-open-end", of(open(), run(1, 1), None, Some(along))),
        ("run-open-start-end", of(open(), run(1, 1), Some(along), Some(down))),
        ("run-open-bean-end", of(open(), run(1, 3), None, Some(along))),
        ("run-closed-end", of(shape(), run(1, 1), None, Some(far))),
        ("run-closed-start-end", of(shape(), run(1, 1), Some(right), Some(far))),
        (
            "run-closed-three-times-start-end",
            of(shape(), run(3, 1), Some(right), Some(far)),
        ),
        ("run-lettering-end", lettered),
        ("blanket-open-end", of(open(), blanket(), None, Some(along))),
        ("blanket-open-start-end", of(open(), blanket(), Some(along), Some(down))),
        ("blanket-closed-end", of(shape(), blanket(), None, Some(far))),
        (
            "blanket-closed-start-end",
            of(shape(), blanket(), Some(right), Some(far)),
        ),
        (
            "satin-line-end",
            of(
                Path::line(pt(0.0, 0.0), pt(40.0, 0.0)),
                column(4.0),
                None,
                Some(pt(15.0, 2.0)),
            ),
        ),
        (
            "satin-line-start-end",
            of(
                Path::line(pt(0.0, 0.0), pt(40.0, 0.0)),
                column(4.0),
                Some(pt(25.0, -2.0)),
                Some(pt(34.0, 2.0)),
            ),
        ),
        ("satin-legs-end", of(legs, mitred, None, Some(pt(15.0, 33.0)))),
        ("satin-letter-end", letter),
        (
            "satin-ring-end",
            of(Path::circle(pt(0.0, 0.0), 15.0), column(4.0), None, Some(pt(0.0, 17.0))),
        ),
        ("contour-rings-end", of(shape(), contour(false), None, Some(far))),
        ("contour-spiral-end", of(shape(), contour(true), None, Some(far))),
        (
            "contour-rings-hole-end",
            of(holed.clone(), contour(false), None, Some(far)),
        ),
        (
            "contour-spiral-hole-end",
            of(holed.clone(), contour(true), None, Some(far)),
        ),
        (
            "contour-rings-waist-end",
            of(waisted(), contour(false), None, Some(pt(32.0, 6.0))),
        ),
        (
            "contour-spiral-waist-end",
            of(waisted(), contour(true), None, Some(pt(32.0, 6.0))),
        ),
        (
            "contour-rings-start-end",
            of(shape(), contour(false), Some(right), Some(far)),
        ),
        (
            "ripple-rings-end",
            of(shape(), Stitch::Ripple(RippleStitch::default()), None, Some(far)),
        ),
        (
            "ripple-spiral-end",
            of(
                shape(),
                Stitch::Ripple(RippleStitch {
                    spiral: true,
                    ..RippleStitch::default()
                }),
                None,
                Some(far),
            ),
        ),
        ("applique-end", of(shape(), patch(), None, Some(far))),
        ("applique-hole-end", of(holed.clone(), patch(), None, Some(far))),
        (
            "meander-start-end",
            of(
                rect(0.0, 0.0, 40.0, 40.0),
                meander(),
                Some(pt(0.0, 13.0)),
                Some(pt(40.0, 29.0)),
            ),
        ),
        (
            "cross-start-end",
            of(
                rect(0.0, 0.0, 30.0, 30.0),
                crosses(),
                Some(pt(30.0, 12.0)),
                Some(pt(11.0, 30.0)),
            ),
        ),
        (
            "cross-end",
            of(rect(0.0, 0.0, 30.0, 30.0), crosses(), None, Some(pt(11.0, 30.0))),
        ),
        (
            "fill-hole-end",
            of(holed, Stitch::Fill(FillStitch::default()), None, Some(far)),
        ),
        ("fill-end", of(shape(), filled(0.0), None, Some(far))),
        ("fill-end-side", of(shape(), filled(0.0), None, Some(right))),
        ("fill-start-end", of(shape(), filled(0.0), Some(right), Some(far))),
        ("fill-slanted-end", of(shape(), filled(45.0), None, Some(far))),
        (
            "fill-disc-end",
            of(Path::circle(pt(0.0, 0.0), 15.0), filled(0.0), None, Some(pt(8.3, 12.5))),
        ),
        ("on-fill", sewn_on(shape(), filled(0.0), far, pt(17.0, 32.0))),
        ("satin-two-threads-end", {
            let line = Path::line(pt(0.0, 0.0), pt(40.0, 0.0));
            of(line, two_threads(), None, Some(pt(15.0, 3.0)))
        }),
        ("on-run-open", sewn_on(open(), run(1, 1), along, pt(15.0, -2.0))),
        ("on-blanket-closed", sewn_on(shape(), blanket(), far, pt(17.0, 32.0))),
        (
            "on-satin-line",
            sewn_on(
                Path::line(pt(0.0, 0.0), pt(40.0, 0.0)),
                column(4.0),
                pt(15.0, 2.0),
                pt(15.0, 4.0),
            ),
        ),
        (
            "on-contour-rings",
            sewn_on(shape(), contour(false), far, pt(17.0, 32.0)),
        ),
        ("on-applique", sewn_on(shape(), patch(), far, pt(17.0, 32.0))),
        ("on-cross", sewn_on(shape(), crosses(), far, pt(17.0, 32.0))),
    ]
}

/// The pictures, written where `BROIDY_START_END` says (a folder), for
/// looking at: not run otherwise, and nothing's asserted of them.
#[test]
fn pictures_of_each_kind_reaching_its_points() {
    let Some(folder) = std::env::var_os("BROIDY_START_END") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    std::fs::create_dir_all(&folder).expect("the pictures' folder");
    for (name, design) in pictured() {
        std::fs::write(folder.join(format!("{name}.svg")), picture(&name, &design)).expect("a picture written");
        // (And what each comes to, for telling one version from another.)
        let sewn = plan::plan(&design);
        let (points, lengths, thread, last) = figures(&sewn);
        println!(
            "pictured: {name}: {points} needle points, {lengths} lengths of thread, {thread:.1} mm, last at {:.1}, {:.1}",
            last.0, last.1
        );
    }
}

// ------------------------------------------------- With neither point

/// Every kind of stitch, each on a line or a shape that suits it.
fn every_kind() -> Vec<(&'static str, Path, Stitch)> {
    use broidy_engine::model::{BorderStitch, FlowStitch, MotifStitch, SashikoStitch, Stripe, TartanStitch};
    let open = Path::polyline(&[pt(0.0, 0.0), pt(40.0, 0.0), pt(40.0, 30.0)], false);
    let shape = rect(0.0, 0.0, 40.0, 30.0);
    // (A hole: drawn the other way round than the outline.)
    let mut holed = rect(0.0, 0.0, 40.0, 30.0);
    let hole = [pt(15.0, 10.0), pt(15.0, 20.0), pt(25.0, 20.0), pt(25.0, 10.0)];
    holed.subpaths.extend(Path::polyline(&hole, true).subpaths);
    let tartan = TartanStitch {
        sett: vec![
            Stripe { color: RED, width: 6.0 },
            Stripe {
                color: Color::rgb(30, 60, 200),
                width: 4.0,
            },
        ],
        ..TartanStitch::default()
    };
    vec![
        ("run, open", open.clone(), run(1, 1)),
        ("run, open, there and back", open.clone(), run(2, 1)),
        ("run, open, bean", open.clone(), run(1, 3)),
        ("run, closed", shape.clone(), run(1, 1)),
        ("run, closed, three times", shape.clone(), run(3, 1)),
        ("run, closed, bean", shape.clone(), run(1, 3)),
        ("blanket, open", open.clone(), blanket()),
        ("blanket, closed", shape.clone(), blanket()),
        ("satin line, open", open.clone(), column(4.0)),
        ("satin line, closed", Path::circle(pt(0.0, 0.0), 15.0), column(4.0)),
        (
            "satin line, mitred",
            open.clone(),
            Stitch::Satin(SatinStitch {
                corners: SatinCorners::Mitred,
                ..SatinStitch::of_width(5.0)
            }),
        ),
        (
            "satin, found in a shape",
            rect(0.0, 0.0, 40.0, 5.0),
            Stitch::Satin(SatinStitch::auto()),
        ),
        ("fill", shape.clone(), Stitch::Fill(FillStitch::default())),
        ("fill, with a hole", holed.clone(), Stitch::Fill(FillStitch::default())),
        (
            "fill, turning",
            rect(0.0, 0.0, 40.0, 8.0),
            Stitch::Fill(FillStitch {
                turning: true,
                ..FillStitch::default()
            }),
        ),
        ("contour, rings", shape.clone(), contour(false)),
        ("contour, a spiral", shape.clone(), contour(true)),
        ("contour, rings, with a hole", holed.clone(), contour(false)),
        ("ripple", shape.clone(), Stitch::Ripple(RippleStitch::default())),
        (
            "ripple, a spiral",
            shape.clone(),
            Stitch::Ripple(RippleStitch {
                spiral: true,
                ..RippleStitch::default()
            }),
        ),
        ("meander", shape.clone(), Stitch::Meander(MeanderStitch::default())),
        ("cross", shape.clone(), Stitch::Cross(CrossStitch { cell: Some(2.5) })),
        (
            "cross, with a hole",
            holed.clone(),
            Stitch::Cross(CrossStitch { cell: Some(2.5) }),
        ),
        ("applique", shape.clone(), Stitch::Applique(AppliqueStitch::default())),
        (
            "applique, with a hole",
            holed,
            Stitch::Applique(AppliqueStitch::default()),
        ),
        ("tartan", shape.clone(), Stitch::Tartan(tartan)),
        ("flow", shape.clone(), Stitch::Flow(FlowStitch::default())),
        ("motif", shape.clone(), Stitch::Motif(MotifStitch::default())),
        (
            "motif, along its outline",
            shape.clone(),
            Stitch::Motif(MotifStitch {
                outline: true,
                ..MotifStitch::default()
            }),
        ),
        ("border, open", open.clone(), Stitch::Border(BorderStitch::default())),
        ("border, closed", shape.clone(), Stitch::Border(BorderStitch::default())),
        ("sashiko", shape.clone(), Stitch::Sashiko(SashikoStitch::default())),
        (
            "couching, open",
            open.clone(),
            Stitch::Couching(CouchingStitch::default()),
        ),
        (
            "couching, closed",
            shape.clone(),
            Stitch::Couching(CouchingStitch::default()),
        ),
        ("manual", open, Stitch::Manual),
    ]
}

/// What a plan comes to: its needle points, its lengths of thread, how
/// much thread, mm, and where its last needle point is.
type Figures = (usize, usize, f64, (f64, f64));

fn figures(sewn: &StitchPlan) -> Figures {
    let last = sewn.runs().last().and_then(|run| run.points.last().copied());
    (
        sewn.stitch_count(),
        sewn.runs().count(),
        sewn.runs().map(|run| run.length()).sum::<f64>(),
        last.map_or((0.0, 0.0), |at| (at.x, at.y)),
    )
}

/// Every needle point of a plan, bit for bit, as one number: for
/// telling on one computer whether a plan is the same before and after
/// a change (it's printed, and not asserted: a curve's last bits may
/// differ from one system to another).
fn bits(sewn: &StitchPlan) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bits: u64| {
        for byte in bits.to_le_bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for run in sewn.runs() {
        feed(run.points.len() as u64);
        for at in &run.points {
            feed(at.x.to_bits());
            feed(at.y.to_bits());
        }
    }
    hash
}

/// Every kind with no point said is sewn as it was before any kind was
/// taught to reach its points: what each plan comes to, taken on the
/// commit before the first of those changes (9f435cc). But the fill
/// with a hole: its parts are sewn in another order since the thread
/// carried between them was put out of sight (`tests/carried.rs`), and
/// its figures are of that (they were 2121, 1, 5285.36, (-0.20, 29.88)).
#[test]
fn with_neither_point_every_kind_is_sewn_as_it_was() {
    as_it_was(&every_kind(), &WAS);
    // And the shapes and settings looked at since, as they were sewn on
    // the commit before any of them was taught to reach its points
    // (97439fc).
    as_it_was(&more_kinds(), &WAS_MORE);
}

fn as_it_was(kinds: &[(&'static str, Path, Stitch)], was: &[(&str, Figures)]) {
    let mut now: Vec<(&str, Figures)> = Vec::new();
    for (name, path, stitch) in kinds {
        let (design, _) = one(path.clone(), stitch.clone(), None, None);
        let sewn = plan::plan(&design);
        println!("\nbits: {name}: {:016x}", bits(&sewn));
        now.push((name, figures(&sewn)));
    }
    for (name, (points, lengths, thread, (x, y))) in &now {
        println!("    (\"{name}\", ({points}, {lengths}, {thread:.2}, ({x:.2}, {y:.2}))),");
    }
    assert_eq!(now.len(), was.len());
    for ((name, is), (was_name, was)) in now.iter().zip(was) {
        assert_eq!(name, was_name);
        assert_eq!(
            (is.0, is.1),
            (was.0, was.1),
            "{name}: needle points and lengths of thread"
        );
        // (Within what's printed of them, and a hair.)
        let near = |a: f64, b: f64| (a - b).abs() <= 0.02;
        assert!(
            near(is.2, was.2) && near(is.3.0, was.3.0) && near(is.3.1, was.3.1),
            "{name}: {is:?}, was {was:?}"
        );
    }
}

/// More of the kinds of stitch, on other shapes and with other
/// settings than [`every_kind`] has them.
fn more_kinds() -> Vec<(&'static str, Path, Stitch)> {
    let shape = rect(0.0, 0.0, 40.0, 30.0);
    let mut all = vec![
        ("fill, slanted", shape.clone(), filled(45.0)),
        ("fill, a disc", Path::circle(pt(0.0, 0.0), 15.0), filled(0.0)),
    ];
    // The satins that are made whole.
    for (name, design, id, _, _) in other_satins() {
        let object = design.object(id).unwrap();
        all.push((name, object.path.clone(), object.stitch.clone()));
    }
    all.push(("in two threads", Path::line(pt(0.0, 0.0), pt(40.0, 0.0)), two_threads()));
    // A fill whose rows turn, in a wide shape and round a bend.
    for (name, path, _, _) in turning_shapes() {
        if name != "a bar" {
            all.push((name, path, turning()));
        }
    }
    // A border that goes over its line once.
    for (name, path, stitch, _, _) in other_lines() {
        if name.ends_with("once") {
            all.push((name, path, stitch));
        }
    }
    all
}

const WAS_MORE: [(&str, Figures); 13] = [
    ("fill, slanted", (2373, 1, 5817.49, (39.33, -0.14))),
    ("fill, a disc", (1390, 1, 3403.63, (-2.09, -14.88))),
    ("leaning", (220, 1, 962.32, (-0.03, -2.15))),
    ("a zigzag", (87, 1, 341.61, (0.00, 2.15))),
    ("an S stitch", (702, 1, 1595.35, (0.00, 3.15))),
    ("with a figure", (668, 1, 1584.64, (0.00, 3.15))),
    ("between two closed sides", (579, 1, 2393.53, (17.15, 0.00))),
    ("a letter O", (376, 1, 1062.41, (-7.50, -15.06))),
    ("in two threads", (440, 2, 1418.92, (0.00, -0.15))),
    ("a wide bar", (3104, 1, 7129.06, (40.00, 20.20))),
    ("a bow", (2185, 1, 4638.15, (-0.20, 0.00))),
    ("border, open, once", (31, 1, 70.00, (40.00, 30.00))),
    ("border, closed, once", (61, 1, 140.00, (18.82, 0.00))),
];

const WAS: [(&str, Figures); 35] = [
    ("run, open", (29, 1, 70.00, (40.00, 30.00))),
    ("run, open, there and back", (57, 1, 140.00, (0.00, 0.00))),
    ("run, open, bean", (85, 1, 210.00, (40.00, 30.00))),
    ("run, closed", (57, 1, 140.00, (0.00, 0.00))),
    ("run, closed, three times", (169, 1, 420.00, (0.00, 0.00))),
    ("run, closed, bean", (169, 1, 420.00, (0.00, 0.00))),
    ("blanket, open", (72, 1, 190.00, (40.00, 30.00))),
    ("blanket, closed", (139, 1, 370.00, (0.00, 0.00))),
    ("satin line, open", (486, 1, 1944.23, (0.00, -2.15))),
    ("satin line, closed", (696, 1, 2735.58, (17.15, 0.00))),
    ("satin line, mitred", (519, 1, 2315.45, (42.50, -2.50))),
    ("satin, found in a shape", (278, 1, 1343.01, (40.00, 5.15))),
    ("fill", (2159, 1, 5662.24, (-0.20, 29.88))),
    ("fill, with a hole", (2114, 1, 5267.29, (-0.20, 0.12))),
    ("fill, turning", (1377, 1, 2919.77, (0.00, 8.20))),
    ("contour, rings", (519, 1, 1219.80, (14.50, 15.50))),
    ("contour, a spiral", (545, 1, 1284.32, (14.50, 15.50))),
    ("contour, rings, with a hole", (465, 1, 1076.43, (14.73, 9.58))),
    ("ripple", (255, 7, 588.00, (13.00, 17.00))),
    ("ripple, a spiral", (289, 1, 675.33, (13.00, 17.00))),
    ("meander", (155, 1, 366.83, (2.29, 1.37))),
    ("cross", (397, 1, 1387.65, (0.00, 30.00))),
    ("cross, with a hole", (378, 1, 1311.43, (25.00, 10.00))),
    ("applique", (1003, 3, 3024.87, (-1.61, 31.61))),
    ("applique, with a hole", (1342, 6, 4054.70, (16.61, 11.61))),
    ("tartan", (1958, 2, 5058.67, (-0.20, 29.75))),
    ("flow", (426, 51, 586.64, (1.93, 13.58))),
    ("motif", (432, 6, 402.87, (0.00, 27.50))),
    ("motif, along its outline", (285, 1, 268.58, (0.00, 0.00))),
    ("border, open", (60, 1, 137.65, (2.35, 0.00))),
    ("border, closed", (120, 1, 277.65, (16.47, 0.00))),
    ("sashiko", (623, 1, 1451.90, (34.02, 30.00))),
    ("couching, open", (95, 1, 203.17, (40.00, 30.00))),
    ("couching, closed", (189, 1, 410.42, (0.00, 0.00))),
    ("manual", (3, 1, 70.00, (40.00, 30.00))),
];
