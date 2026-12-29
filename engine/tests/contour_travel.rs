//! How a contour fill gets from one of its rings to the next, and from
//! one group of rings to another, where its shape has a hole or a waist:
//! along its own rings, a step of one spacing from a ring to its
//! neighbour, and never by thread laid across rings.
//!
//! What's measured of a plan here is measured on its stitches alone,
//! against the shape's rings as they're drawn: thread across a ring is
//! a stitch that goes from inside the ring's line to outside it with
//! both its ends clear of the line; a step is a stitch straight from one
//! ring to another that's across none.

use broidy_engine::geom::{Path, Point, Rect, polyline, pt, segment_intersection};
use broidy_engine::model::{Color, ContourStitch, Design, Lettering, Object, ObjectId, Stitch};
use broidy_engine::plan::{self, StitchPlan};
use broidy_engine::stitch::{Layer, running};
use broidy_engine::text::{self, Fonts};

const RED: Color = Color::rgb(200, 30, 30);

/// A design of one object, with the points it's told.
fn one(path: &Path, stitch: Stitch, start: Option<Point>, end: Option<Point>) -> (Design, ObjectId) {
    let mut design = Design::new("t");
    let mut object = Object::new(path.clone(), stitch, RED);
    (object.start, object.end) = (start, end);
    let id = design.add(object);
    (design, id)
}

/// A contour of rings (or one spiral) `spacing` apart, in stitches no
/// longer than `length`.
fn contour(spiral: bool, spacing: f64, length: f64) -> Stitch {
    Stitch::Contour(ContourStitch {
        spacing: Some(spacing),
        length: Some(length),
        spiral,
    })
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Path {
    Path::rect(Rect::new(pt(x, y), pt(x + w, y + h)))
}

/// `path` with a rectangle cut out of it.
fn with_hole(mut path: Path, x: f64, y: f64, w: f64, h: f64) -> Path {
    let hole = [pt(x, y), pt(x, y + h), pt(x + w, y + h), pt(x + w, y)];
    path.subpaths.extend(Path::polyline(&hole, true).subpaths);
    path
}

/// A capital letter's outline, in letters 60 mm to the em, as a plain
/// shape.
fn letter(letter: &str) -> Path {
    let mut fonts = Fonts::new();
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fonts/graduate.ttf");
    fonts.add(std::fs::read(file).expect("the repository's fonts"));
    (text::object(Lettering::new(letter, "Graduate", 60.0), &fonts, RED).unwrap()).path
}

/// The shapes whose rings part into groups: a hole in the middle, two
/// holes, a hole near one edge, two squares joined by a neck, a ring,
/// two letters with holes, and two rectangles apart drawn as one
/// shape.
fn parted() -> Vec<(&'static str, Path)> {
    let waist = [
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
    // (A hole: drawn the other way round than the outline.)
    let mut ring = Path::circle(pt(15.0, 15.0), 15.0);
    let hole = Path::circle(pt(15.0, 15.0), 6.0);
    ring.subpaths.extend(hole.subpaths.iter().map(|line| line.reversed()));
    vec![
        ("hole", with_hole(rect(0.0, 0.0, 40.0, 30.0), 15.0, 10.0, 10.0, 10.0)),
        (
            "two-holes",
            with_hole(
                with_hole(rect(0.0, 0.0, 50.0, 30.0), 8.0, 9.0, 9.0, 12.0),
                30.0,
                6.0,
                12.0,
                9.0,
            ),
        ),
        (
            "hole-near-edge",
            with_hole(rect(0.0, 0.0, 40.0, 30.0), 3.0, 10.0, 10.0, 10.0),
        ),
        ("waist", Path::polyline(&waist, true)),
        ("ring", ring),
        ("letter-a", letter("A")),
        ("letter-b", letter("B")),
        ("two-parts", {
            let mut two = rect(0.0, 0.0, 16.0, 20.0);
            two.subpaths.extend(rect(19.0, 4.0, 14.0, 12.0).subpaths);
            two
        }),
        ("five-holes", {
            let mut five = rect(0.0, 0.0, 60.0, 60.0);
            for (x, y, w, h) in [
                (6.0, 7.0, 12.0, 8.0),
                (36.0, 5.0, 15.0, 18.0),
                (23.0, 25.0, 11.0, 11.0),
                (7.0, 37.0, 18.0, 13.0),
                (40.0, 36.0, 8.0, 17.0),
            ] {
                five = with_hole(five, x, y, w, h);
            }
            five
        }),
        ("round-holes", {
            let mut round = Path::circle(pt(25.0, 25.0), 25.0);
            for (x, y, r) in [(15.0, 15.0, 4.5), (34.0, 18.0, 6.0), (22.0, 35.0, 5.0)] {
                let hole = Path::circle(pt(x, y), r);
                round.subpaths.extend(hole.subpaths.iter().map(|line| line.reversed()));
            }
            round
        }),
    ]
}

/// The shapes whose rings are simply one inside the next.
fn nested() -> Vec<(&'static str, Path)> {
    vec![
        ("rectangle", rect(0.0, 0.0, 40.0, 30.0)),
        ("square", rect(0.0, 0.0, 30.0, 30.0)),
        ("circle", Path::circle(pt(15.0, 15.0), 15.0)),
        ("ellipse", Path::ellipse(pt(20.0, 12.0), 20.0, 12.0)),
        (
            "triangle",
            Path::polyline(&[pt(0.0, 0.0), pt(36.0, 4.0), pt(10.0, 30.0)], true),
        ),
    ]
}

/// Where a shape is told to start and to end in these tests: on its
/// outline, part way down its right side and part way along its far
/// side.
fn told(path: &Path) -> (Point, Point) {
    let bounds = path.bounds();
    let outline: Vec<Vec<Point>> = (path.flatten(0.01).into_iter())
        .map(|flat| polyline::closed(&flat.points))
        .collect();
    let on = |at: Point| {
        (outline.iter())
            .filter_map(|line| polyline::nearest(line, at))
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
            .unwrap()
            .point
    };
    (
        on(pt(bounds.max.x, bounds.min.y + bounds.height() * 0.37)),
        on(pt(bounds.min.x + bounds.width() * 0.42, bounds.max.y)),
    )
}

/// The four ways an object is told its points: neither, where to start,
/// where to end, and both.
fn tellings(path: &Path) -> [(&'static str, Option<Point>, Option<Point>); 4] {
    let (start, end) = told(path);
    [
        ("no points", None, None),
        ("start", Some(start), None),
        ("end", None, Some(end)),
        ("start and end", Some(start), Some(end)),
    ]
}

/// One stitch of a plan.
#[derive(Clone, Copy, Debug)]
struct Sewn {
    from: Point,
    to: Point,
    travel: bool,
}

impl Sewn {
    fn length(&self) -> f64 {
        self.from.distance(self.to)
    }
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
            travel: two[0].layer == Layer::Travel || two[1].layer == Layer::Travel,
        })
        .collect()
}

/// How many times the thread is cut in a plan.
fn cuts(sewn: &StitchPlan) -> usize {
    sewn.runs().count().saturating_sub(1)
}

/// What a stitch of a contour is: along a ring (or a turn of a spiral),
/// a step from one ring to its neighbour, or thread across rings.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Along,
    Step,
    Across,
}

/// Lines to measure places against, found by the squares they pass
/// through.
struct Lines {
    cell: f64,
    squares: std::collections::HashMap<(i64, i64), Vec<(Point, Point)>>,
}

impl Lines {
    fn new(cell: f64) -> Lines {
        Lines {
            cell,
            squares: std::collections::HashMap::new(),
        }
    }

    fn square(&self, at: Point) -> (i64, i64) {
        ((at.x / self.cell).floor() as i64, (at.y / self.cell).floor() as i64)
    }

    fn add(&mut self, from: Point, to: Point) {
        let (a, b) = (self.square(from), self.square(to));
        for x in a.0.min(b.0)..=a.0.max(b.0) {
            for y in a.1.min(b.1)..=a.1.max(b.1) {
                self.squares.entry((x, y)).or_default().push((from, to));
            }
        }
    }

    /// Whether `at` is within `reach` (no more than a square) of a line.
    fn near(&self, at: Point, reach: f64) -> bool {
        let (x, y) = self.square(at);
        (x - 1..=x + 1).any(|x| {
            (y - 1..=y + 1).any(|y| {
                (self.squares.get(&(x, y)).into_iter().flatten())
                    .any(|(a, b)| polyline::nearest(&[*a, *b], at).is_some_and(|near| near.distance <= reach))
            })
        })
    }
}

/// What a contour's plan comes to.
#[derive(Clone, Copy, Debug, Default)]
struct Found {
    /// Needle points, and thread, mm.
    points: usize,
    thread: f64,
    cuts: usize,
    /// Thread across rings, mm: every stitch that passes a ring between
    /// its ends.
    across: f64,
    /// The longest carry: stitches one after another that aren't along
    /// a ring, some of them across rings; mm.
    carry: f64,
    /// The steps from a ring to its neighbour: how many, mm, and the
    /// longest of them.
    steps: usize,
    stepped: f64,
    step: f64,
    /// Stitches that aren't a step and haven't both ends on one ring,
    /// mm (of rings: a spiral's turns are on none), and where the first
    /// is from.
    off: f64,
    off_at: (f64, f64),
    /// Thread sewn where thread of the object is already: of steps,
    /// and along rings, mm.
    steps_twice: f64,
    along_twice: f64,
    /// The longest stitch.
    longest: f64,
    /// Carried by the planner (its travel layer), mm.
    travel: f64,
    first: (f64, f64),
    last: (f64, f64),
}

/// How deep in a shape a place is: how far from its outline.
fn depth(outline: &[Vec<Point>], at: Point) -> f64 {
    (outline.iter())
        .filter_map(|line| polyline::nearest(line, at))
        .map(|near| near.distance)
        .fold(f64::INFINITY, f64::min)
}

/// How near a ring's line a needle point is to be on it, mm: the ring
/// as it's known here, in points a quarter of a millimetre apart, which
/// may leave out a corner that near its first point.
const ON: f64 = 0.1;

/// A contour's rings as they're drawn, to measure its stitches against:
/// every ring in points a quarter of a millimetre apart, and its pieces
/// by the square of cloth they pass through.
struct Drawn {
    spacing: f64,
    outline: Vec<Vec<Point>>,
    rings: Vec<Vec<Point>>,
    /// For each square (a millimetre), the pieces of ring in it: the
    /// ring, and the point of it the piece starts at.
    squares: std::collections::HashMap<(i64, i64), Vec<(usize, usize)>>,
}

impl Drawn {
    fn of(design: &Design, id: ObjectId, spacing: f64) -> Drawn {
        let area = design.object(id).unwrap().area();
        let rings: Vec<Vec<Point>> = (broidy_engine::stitch::contour::contour(&area, spacing, 0.25).into_iter())
            .flatten()
            .collect();
        let mut squares: std::collections::HashMap<(i64, i64), Vec<(usize, usize)>> = std::collections::HashMap::new();
        for (r, ring) in rings.iter().enumerate() {
            for (i, piece) in ring.windows(2).enumerate() {
                let (a, b) = (Drawn::square(piece[0]), Drawn::square(piece[1]));
                for x in a.0.min(b.0)..=a.0.max(b.0) {
                    for y in a.1.min(b.1)..=a.1.max(b.1) {
                        squares.entry((x, y)).or_default().push((r, i));
                    }
                }
            }
        }
        Drawn {
            spacing,
            outline: area.rings().map(|ring| polyline::closed(ring)).collect(),
            rings,
            squares,
        }
    }

    fn square(at: Point) -> (i64, i64) {
        (at.x.floor() as i64, at.y.floor() as i64)
    }

    /// The pieces of ring in the squares a stitch from `from` to `to`
    /// passes, and those round them: each once.
    fn pieces(&self, from: Point, to: Point) -> Vec<(usize, usize)> {
        let (a, b) = (Drawn::square(from), Drawn::square(to));
        let mut pieces: Vec<(usize, usize)> = Vec::new();
        for x in a.0.min(b.0) - 1..=a.0.max(b.0) + 1 {
            for y in a.1.min(b.1) - 1..=a.1.max(b.1) + 1 {
                pieces.extend(self.squares.get(&(x, y)).into_iter().flatten());
            }
        }
        pieces.sort_unstable();
        pieces.dedup();
        pieces
    }

    /// How far `at` is from a ring's line.
    fn away_from(&self, ring: usize, at: Point) -> f64 {
        polyline::nearest(&self.rings[ring], at).map_or(f64::INFINITY, |near| near.distance)
    }

    /// The rings `at` is on.
    fn on(&self, at: Point) -> Vec<usize> {
        let mut on: Vec<usize> = (self.pieces(at, at).into_iter())
            .filter(|(r, i)| polyline::nearest(&self.rings[*r][*i..*i + 2], at).is_some_and(|near| near.distance <= ON))
            .map(|(r, _)| r)
            .collect();
        on.dedup();
        on
    }

    /// The rings a stitch is across: those whose line it goes from one
    /// side of to the other (it crosses the line an odd number of
    /// times), with both its ends further from the line than a third
    /// of the spacing. (A stitch of a spiral's turn, which goes from
    /// one ring over to the next, ends nearer than that to the ring it
    /// goes over; a step from a ring to the one beside it ends on
    /// both, and goes over neither.)
    fn across(&self, stitch: &Sewn) -> usize {
        let mut crossed: Vec<usize> = (self.pieces(stitch.from, stitch.to).into_iter())
            .filter(|(r, i)| {
                segment_intersection(stitch.from, stitch.to, self.rings[*r][*i], self.rings[*r][*i + 1])
                    .is_some_and(|(_, along)| along < 1.0)
            })
            .map(|(r, _)| r)
            .collect();
        crossed.sort_unstable();
        let clear = 0.35 * self.spacing;
        (crossed.chunk_by(|a, b| a == b))
            .filter(|times| times.len() % 2 == 1)
            .filter(|times| {
                self.away_from(times[0], stitch.from) > clear && self.away_from(times[0], stitch.to) > clear
            })
            .count()
    }

    /// What each stitch of a thread is: across a ring; or else a step
    /// from a ring to another ring, sewn straight (in one stitch, or in
    /// several where it's longer than a stitch, their needle points on
    /// no ring) and no longer than [`STEP`] spacings; or else along a
    /// ring, or a turn of a spiral. With each, how long the whole step
    /// is that it's a stitch of (or the stitch, of the others).
    fn kinds(&self, thread: &[Sewn]) -> Vec<(Kind, f64)> {
        // (The rings each stitch begins on, and ends on.)
        let from: Vec<Vec<usize>> = thread.iter().map(|stitch| self.on(stitch.from)).collect();
        let to: Vec<Vec<usize>> = thread.iter().map(|stitch| self.on(stitch.to)).collect();
        (0..thread.len())
            .map(|k| {
                if self.across(&thread[k]) > 0 {
                    return (Kind::Across, thread[k].length());
                }
                // Back to the needle point on a ring this stitch comes
                // from, and on to the one it goes to: no further than
                // the stitches of one step.
                let joined = |a: usize, b: usize| thread[a].to.distance(thread[b].from) < 1e-9;
                let mut first = k;
                while from[first].is_empty() && first > 0 && k - first < 6 && joined(first - 1, first) {
                    first -= 1;
                }
                let mut last = k;
                while to[last].is_empty() && last + 1 < thread.len() && last - k < 6 && joined(last, last + 1) {
                    last += 1;
                }
                let (a, b) = (thread[first].from, thread[last].to);
                let apart = !from[first].is_empty()
                    && !to[last].is_empty()
                    && from[first].iter().all(|ring| !to[last].contains(ring));
                let straight = (first..last)
                    .all(|i| polyline::nearest(&[a, b], thread[i].to).is_some_and(|near| near.distance <= LEAST));
                if apart && straight && a.distance(b) <= STEP * self.spacing {
                    (Kind::Step, a.distance(b))
                } else {
                    (Kind::Along, thread[k].length())
                }
            })
            .collect()
    }

    /// Whether a stitch has both its ends on one ring.
    fn on_one(&self, stitch: &Sewn) -> bool {
        let to = self.on(stitch.to);
        self.on(stitch.from).iter().any(|ring| to.contains(ring))
    }
}

/// How long a step from a ring to another may be, of the spacing: the
/// gap two rings leave where they meet, with a ring too small to sew
/// between them.
const STEP: f64 = 2.6;

/// The shortest stitch a design sews, as it's made: a needle point
/// nearer than this to the one before is left out by the planner.
const LEAST: f64 = 0.3;

fn found(design: &Design, id: ObjectId, sewn: &StitchPlan, spacing: f64) -> Found {
    let drawn = Drawn::of(design, id, spacing);
    let thread = stitches(sewn, id);
    let mut found = Found {
        points: sewn.stitch_count(),
        thread: thread.iter().map(Sewn::length).sum(),
        cuts: cuts(sewn),
        ..Found::default()
    };
    let all: Vec<Point> = (sewn.steps().filter(|step| step.object == id))
        .map(|step| step.point)
        .collect();
    if let (Some(first), Some(last)) = (all.first(), all.last()) {
        (found.first, found.last) = ((first.x, first.y), (last.x, last.y));
    }
    let mut before = Lines::new(1.0);
    // (The carry so far: its length, and whether any of it is across.)
    let mut carry = (0.0, false);
    let kinds = drawn.kinds(&thread);
    for (stitch, (kind, whole)) in thread.iter().zip(kinds) {
        let twice = (0..=4).all(|k| before.near(stitch.from.lerp(stitch.to, k as f64 / 4.0), 0.08));
        let length = stitch.length();
        if stitch.travel {
            found.travel += length;
        }
        found.longest = found.longest.max(length);
        match kind {
            Kind::Along => {
                if !drawn.on_one(stitch) {
                    if found.off == 0.0 {
                        found.off_at = (stitch.from.x, stitch.from.y);
                    }
                    found.off += length;
                }
                if twice {
                    found.along_twice += length;
                }
                carry = (0.0, false);
            }
            Kind::Step | Kind::Across => {
                if kind == Kind::Across {
                    found.across += length;
                } else {
                    found.steps += 1;
                    found.stepped += length;
                    found.step = found.step.max(whole);
                    if twice {
                        found.steps_twice += length;
                    }
                }
                carry = (carry.0 + length, carry.1 || kind == Kind::Across);
                if carry.1 {
                    found.carry = found.carry.max(carry.0);
                }
            }
        }
        before.add(stitch.from, stitch.to);
    }
    found
}

impl Found {
    fn said(&self) -> String {
        format!(
            "{} points, {:.1} mm, {} cuts; across rings {:.1} mm, longest carry {:.1}; {} steps {:.1} mm (longest {:.2}, \
             {:.1} sewn twice); {:.1} mm along a ring sewn twice; {:.1} mm on no one ring; longest stitch {:.2}; {:.1} mm \
             carried by the planner; from {:.1}, {:.1} to {:.1}, {:.1}",
            self.points,
            self.thread,
            self.cuts,
            self.across,
            self.carry,
            self.steps,
            self.stepped,
            self.step,
            self.steps_twice,
            self.along_twice,
            self.off,
            self.longest,
            self.travel,
            self.first.0,
            self.first.1,
            self.last.0,
            self.last.1,
        )
    }
}

/// The spacings tried: a contour's own, a millimetre, and two.
const SPACINGS: [f64; 3] = [0.45, 1.0, 2.0];

/// The stitch length of these tests' contours. (Short, so that a
/// stitch along a small ring keeps near the ring.)
const LENGTH: f64 = 1.5;

fn style(spiral: bool) -> &'static str {
    if spiral { "spiral" } else { "rings" }
}

/// What's found of every shape, each way: printed, for telling one
/// version from another. Nothing's asserted of it here.
#[test]
fn what_each_contour_comes_to() {
    if std::env::var_os("BROIDY_CONTOUR_FOUND").is_none() {
        return;
    }
    for (name, path) in parted().into_iter().chain(nested()) {
        for spacing in SPACINGS {
            for spiral in [false, true] {
                for (points, start, end) in tellings(&path) {
                    let (design, id) = one(&path, contour(spiral, spacing, LENGTH), start, end);
                    let sewn = plan::plan(&design);
                    println!(
                        "found: {name}, {spacing}, {}, {points}: {}",
                        style(spiral),
                        found(&design, id, &sewn, spacing).said()
                    );
                }
            }
        }
    }
}

// ----------------------------------------------------------- Pictures

/// A picture of a plan, as an SVG: above, its thread as it lies (every
/// stitch as wide as a thread); below, its stitches as lines, from blue
/// for the first sewn to red for the last, a step from ring to ring in
/// black, thread across rings in black and dashed, wide, thread sewn
/// where thread is already with a pale band under it, a dot at every
/// needle point; on both the start point asked for (green), the end
/// point (red) and a black ring where the needle comes out last.
fn picture(title: &str, design: &Design, id: ObjectId, spacing: f64) -> String {
    use std::fmt::Write;
    let sewn = plan::plan(design);
    let object = design.object(id).unwrap();
    let thread = stitches(&sewn, id);
    let kinds = Drawn::of(design, id, spacing).kinds(&thread);
    let steps: Vec<plan::Step> = sewn.steps().collect();
    let bounds = object.bounds().inflated(4.0);
    let (w, h) = (bounds.width(), bounds.height());
    let side = w.max(2.0 * h + 9.0);
    let mut out = String::new();
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {side} {side}">"#,
        side * 14.0,
        side * 14.0,
    );
    let _ = writeln!(out, r##"<rect width="100%" height="100%" fill="#f4f1ea"/>"##);
    let said = found(design, id, &sewn, spacing);
    let _ = writeln!(
        out,
        r##"<text x="1" y="2.6" font-family="Helvetica" font-size="1.7" fill="#222">{title}: {} points, {:.0} mm, {} cuts</text>"##,
        said.points, said.thread, said.cuts
    );
    let _ = writeln!(
        out,
        r##"<text x="1" y="4.8" font-family="Helvetica" font-size="1.7" fill="#222">across rings {:.1} mm (longest carry {:.1}), {} steps ({:.1} mm twice), {:.1} mm along twice</text>"##,
        said.across, said.carry, said.steps, said.steps_twice, said.along_twice
    );
    let marks = |out: &mut String| {
        if let Some(at) = object.start {
            let _ = writeln!(
                out,
                r##"<circle cx="{}" cy="{}" r="1.1" fill="#34C759" stroke="#222" stroke-width="0.15"/>"##,
                at.x, at.y
            );
        }
        if let Some(at) = object.end {
            let _ = writeln!(
                out,
                r##"<rect x="{}" y="{}" width="2" height="2" fill="#FF3B30" stroke="#222" stroke-width="0.15"/>"##,
                at.x - 1.0,
                at.y - 1.0
            );
        }
        if let Some(last) = steps.last() {
            let _ = writeln!(
                out,
                r##"<circle cx="{}" cy="{}" r="1.7" fill="none" stroke="#000" stroke-width="0.3"/>"##,
                last.point.x, last.point.y
            );
        }
    };
    for panel in 0..2 {
        let _ = writeln!(
            out,
            r#"<g transform="translate({} {})">"#,
            -bounds.min.x,
            6.5 + panel as f64 * (h + 1.5) - bounds.min.y
        );
        let _ = writeln!(
            out,
            r##"<path d="{}" fill="none" stroke="#999" stroke-width="0.08"/>"##,
            object.path.to_svg(3)
        );
        let mut before = Lines::new(1.0);
        for (k, stitch) in thread.iter().enumerate() {
            let line = format!(
                r#"x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}""#,
                stitch.from.x, stitch.from.y, stitch.to.x, stitch.to.y
            );
            if panel == 0 {
                let _ = writeln!(
                    out,
                    r#"<line {line} stroke="{}" stroke-width="0.4" stroke-linecap="round"/>"#,
                    RED.to_hex()
                );
                continue;
            }
            let twice = (0..=4).all(|k| before.near(stitch.from.lerp(stitch.to, k as f64 / 4.0), 0.08));
            before.add(stitch.from, stitch.to);
            if twice {
                let _ = writeln!(
                    out,
                    r##"<line {line} stroke="#f0c020" stroke-width="0.7" stroke-linecap="round" opacity="0.7"/>"##
                );
            }
            match kinds[k].0 {
                Kind::Across => {
                    let _ = writeln!(
                        out,
                        r##"<line {line} stroke="#000" stroke-width="0.3" stroke-dasharray="0.7 0.35"/>"##
                    );
                }
                Kind::Step => {
                    let _ = writeln!(out, r##"<line {line} stroke="#000" stroke-width="0.14"/>"##);
                }
                Kind::Along => {
                    let hue = 240.0 * (1.0 - k as f64 / (thread.len() - 1).max(1) as f64);
                    let _ = writeln!(
                        out,
                        r#"<line {line} stroke="hsl({hue:.0} 90% 45%)" stroke-width="0.14"/>"#
                    );
                }
            }
        }
        if panel == 1 {
            // (Where the thread is cut and begun again: a dotted line.)
            for two in steps.windows(2) {
                if (two[0].block, two[0].run) != (two[1].block, two[1].run) {
                    let _ = writeln!(
                        out,
                        r##"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="#d0f" stroke-width="0.2" stroke-dasharray="0.2 0.4"/>"##,
                        two[0].point.x, two[0].point.y, two[1].point.x, two[1].point.y
                    );
                }
            }
            for step in &steps {
                let _ = writeln!(
                    out,
                    r##"<circle cx="{:.3}" cy="{:.3}" r="0.1" fill="#222"/>"##,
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

/// The pictures, written where `BROIDY_CONTOUR_PICTURES` says (a
/// folder), for looking at: not run otherwise, and nothing's asserted
/// of them. Every shape a millimetre apart, each way; and a hole at a
/// contour's own spacing and at two millimetres.
#[test]
fn pictures_of_each_contour() {
    let Some(folder) = std::env::var_os("BROIDY_CONTOUR_PICTURES") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    std::fs::create_dir_all(&folder).expect("the pictures' folder");
    let mut all: Vec<(&str, Path, f64)> = Vec::new();
    for (name, path) in parted() {
        all.push((name, path.clone(), 1.0));
        if matches!(name, "hole" | "letter-a") {
            all.push((name, path.clone(), 0.45));
            all.push((name, path, 2.0));
        }
    }
    all.push(("rectangle", rect(0.0, 0.0, 40.0, 30.0), 1.0));
    for (name, path, spacing) in all {
        for spiral in [false, true] {
            for (points, start, end) in tellings(&path) {
                let (design, id) = one(&path, contour(spiral, spacing, LENGTH), start, end);
                let title = format!("{name}-{spacing}-{}-{}", style(spiral), points.replace(' ', "-"));
                std::fs::write(
                    folder.join(format!("{title}.svg")),
                    picture(&title, &design, id, spacing),
                )
                .expect("a picture written");
            }
        }
    }
}

// -------------------------------------------------------------- Tests

/// How near the place asked for a contour begins or ends, mm, past the
/// half spacing its outside ring is from the outline.
const AT: f64 = 0.5;

/// The stitch length of a contour looked at for whether its rings are
/// all sewn: short, so that a stitch keeps to the ring it's along round
/// the tightest of its corners.
const SHORT: f64 = 0.5;

#[test]
fn a_contour_whose_rings_part_has_no_thread_across_them() {
    // A shape with a hole has rings round the hole too, and one that
    // narrows parts into rings of its own each side. However it's told
    // to start and to end, as rings and as a spiral: no stitch of it
    // goes across a ring; every stitch of rings is along one ring, or
    // of a step straight from a ring to another, no longer than the gap
    // two rings leave where they meet; the thread is cut only from one
    // separate part of the shape to the next; and it begins and ends
    // where it's told.
    let mut wrong = Vec::new();
    for (name, path) in parted() {
        for spacing in SPACINGS {
            for spiral in [false, true] {
                for (points, start, end) in tellings(&path) {
                    let said = format!("{name}, {spacing} mm, {}, {points}", style(spiral));
                    let (design, id) = one(&path, contour(spiral, spacing, LENGTH), start, end);
                    let sewn = plan::plan(&design);
                    let found = found(&design, id, &sewn, spacing);
                    let parts = design.object(id).unwrap().area().polygons.len();
                    if found.across > 0.05 {
                        wrong.push(format!(
                            "{said}: {:.1} mm of thread across its rings, the longest carry {:.1} mm",
                            found.across, found.carry
                        ));
                    }
                    if found.cuts != parts - 1 {
                        wrong.push(format!("{said}: {} cuts, of {parts} separate parts", found.cuts));
                    }
                    if !spiral && found.off > 0.0 {
                        wrong.push(format!(
                            "{said}: {:.1} mm of stitches neither along a ring nor a step to the next, from {:.1}, {:.1}",
                            found.off, found.off_at.0, found.off_at.1
                        ));
                    }
                    // (A needle point left out by the planner, for
                    // being nearer the one before than the shortest
                    // stitch there is, makes the stitch that much
                    // longer.)
                    if found.longest > LENGTH + LEAST {
                        wrong.push(format!("{said}: a stitch {:.2} mm long", found.longest));
                    }
                    let all: Vec<Point> = sewn.steps().map(|step| step.point).collect();
                    let (first, last) = (all[0], all[all.len() - 1]);
                    if let Some(end) = end
                        && last.distance(end) > spacing / 2.0 + AT
                    {
                        wrong.push(format!("{said}: ended at {last:?}, told {end:?}"));
                    }
                    if let (Some(start), None) = (start, end)
                        && first.distance(start) > spacing / 2.0 + AT
                    {
                        wrong.push(format!("{said}: begun at {first:?}, told {start:?}"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} of them:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_contour_whose_rings_part_is_sewn_whole_and_nowhere_else() {
    // Getting from ring to ring along the rings leaves none of them
    // out, and none in part: every place on every ring has thread on it
    // (of a spiral: within a spacing, its turns going from one ring to
    // the next), and every needle point is on a ring (of a spiral:
    // inside the shape, or on its outline).
    let mut wrong = Vec::new();
    for (name, path) in parted() {
        for spacing in SPACINGS {
            for spiral in [false, true] {
                for (points, start, end) in tellings(&path) {
                    let said = format!("{name}, {spacing} mm, {}, {points}", style(spiral));
                    let (design, id) = one(&path, contour(spiral, spacing, SHORT), start, end);
                    let sewn = plan::plan(&design);
                    let thread = stitches(&sewn, id);
                    let drawn = Drawn::of(&design, id, spacing);
                    let mut lines = Lines::new(2.0_f64.max(spacing));
                    for stitch in &thread {
                        lines.add(stitch.from, stitch.to);
                    }
                    // (A stitch along a curve cuts across it a little,
                    // and the planner leaves out a needle point nearer
                    // the one before than the shortest stitch there
                    // is. A ring too small for three stitches isn't
                    // sewn.)
                    let reach = if spiral { spacing * 1.05 + LEAST } else { LEAST };
                    let bare: Vec<Point> = (drawn.rings.iter())
                        .filter(|ring| running::run(ring, SHORT).len() >= 4)
                        .flatten()
                        .filter(|at| !lines.near(**at, reach))
                        .copied()
                        .collect();
                    if let Some(first) = bare.first() {
                        wrong.push(format!(
                            "{said}: {:.1} mm of its rings with no thread on them, from {:.1}, {:.1}",
                            bare.len() as f64 * 0.25,
                            first.x,
                            first.y
                        ));
                    }
                    let area = design.object(id).unwrap().area();
                    let all: Vec<Point> = (sewn.steps().filter(|step| step.object == id))
                        .map(|step| step.point)
                        .collect();
                    let on: Vec<bool> = (all.iter())
                        .map(|at| {
                            if spiral {
                                area.contains(*at) || depth(&drawn.outline, *at) <= ON
                            } else {
                                !drawn.on(*at).is_empty()
                            }
                        })
                        .collect();
                    // (A step longer than a stitch is sewn in several:
                    // their needle points lie on the straight line from
                    // the ring it leaves to the ring it comes to, or
                    // as near it as a needle point left out puts them.)
                    let stepped = |k: usize| {
                        let before = (0..k).rev().find(|i| on[*i]);
                        let after = (k + 1..all.len()).find(|i| on[*i]);
                        let (Some(before), Some(after)) = (before, after) else {
                            return false;
                        };
                        all[before].distance(all[after]) <= 2.6 * spacing
                            && polyline::nearest(&[all[before], all[after]], all[k])
                                .is_some_and(|near| near.distance <= LEAST)
                    };
                    let off: Vec<Point> = (0..all.len())
                        .filter(|k| !on[*k] && !stepped(*k))
                        .map(|k| all[k])
                        .collect();
                    if let Some(first) = off.first() {
                        wrong.push(format!(
                            "{said}: {} needle points off its rings, the first at {:.1}, {:.1}",
                            off.len(),
                            first.x,
                            first.y
                        ));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} of them:\n{}", wrong.len(), wrong.join("\n"));
}

/// What a plan comes to: its needle points, its lengths of thread, how
/// much thread, mm, and where its first and last needle points are.
type Figures = (usize, usize, f64, (f64, f64), (f64, f64));

fn figures(sewn: &StitchPlan) -> Figures {
    let ends = |at: Option<Point>| at.map_or((0.0, 0.0), |at| (at.x, at.y));
    (
        sewn.stitch_count(),
        sewn.runs().count(),
        sewn.runs().map(|run| run.length()).sum::<f64>(),
        ends(sewn.runs().next().and_then(|run| run.points.first().copied())),
        ends(sewn.runs().last().and_then(|run| run.points.last().copied())),
    )
}

/// Every needle point of a plan, bit for bit, as one number: printed,
/// for telling on one computer whether a plan is the same before and
/// after a change (and not asserted: a curve's last bits may differ
/// from one system to another).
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

/// Checks plans against what they came to before (`was`), in the order
/// they're given; where `BROIDY_CONTOUR_PINS` is set, prints what they
/// come to now as well, written as `was` is.
fn as_it_was(now: &[(String, Figures, u64)], was: &[Figures]) {
    if std::env::var_os("BROIDY_CONTOUR_PINS").is_some() {
        for (name, (points, lengths, thread, first, last), bits) in now {
            println!("bits: {name}: {bits:016x}");
            println!(
                "    ({points}, {lengths}, {thread:.2}, ({:.2}, {:.2}), ({:.2}, {:.2})), // {name}",
                first.0, first.1, last.0, last.1
            );
        }
    }
    assert_eq!(now.len(), was.len());
    for ((name, is, _), was) in now.iter().zip(was) {
        assert_eq!(
            (is.0, is.1),
            (was.0, was.1),
            "{name}: needle points and lengths of thread"
        );
        // (Within what's written of them, and a hair.)
        let near = |a: f64, b: f64| (a - b).abs() <= 0.02;
        assert!(
            near(is.2, was.2)
                && near(is.3.0, was.3.0)
                && near(is.3.1, was.3.1)
                && near(is.4.0, was.4.0)
                && near(is.4.1, was.4.1),
            "{name}: {is:?}, was {was:?}"
        );
    }
}

#[test]
fn rings_one_inside_the_next_are_sewn_as_they_were() {
    // A shape with no hole and no waist has one ring inside the next,
    // and is sewn needle point for needle point as it was before a
    // contour was taught its way from one group of rings to another
    // (what each plan comes to, taken on 97439fc): as rings and as a
    // spiral, at three spacings, told nothing, where to start, where to
    // end, and both.
    let mut now = Vec::new();
    for (name, path) in nested() {
        for spacing in SPACINGS {
            for spiral in [false, true] {
                for (points, start, end) in tellings(&path) {
                    let (design, _) = one(&path, contour(spiral, spacing, LENGTH), start, end);
                    let sewn = plan::plan(&design);
                    let said = format!("{name}, {spacing}, {}, {points}", style(spiral));
                    now.push((said, figures(&sewn), bits(&sewn)));
                }
            }
        }
    }
    as_it_was(&now, &NESTED);
}

#[test]
fn a_ripple_is_sewn_as_it_was() {
    // A ripple's lines are apart, with cloth between them: its thread
    // is cut from line to line as it was, hole or no hole. (What each
    // plan comes to, taken on 97439fc.)
    use broidy_engine::model::RippleStitch;
    let mut now = Vec::new();
    for (name, path) in parted()
        .into_iter()
        .filter(|(name, _)| matches!(*name, "hole" | "waist"))
    {
        for spiral in [false, true] {
            for (points, start, end) in tellings(&path) {
                let ripple = Stitch::Ripple(RippleStitch {
                    spacing: None,
                    length: Some(LENGTH),
                    spiral,
                });
                let (design, _) = one(&path, ripple, start, end);
                let sewn = plan::plan(&design);
                let said = format!("ripple, {name}, {}, {points}", style(spiral));
                now.push((said, figures(&sewn), bits(&sewn)));
            }
        }
    }
    as_it_was(&now, &APART);
}

#[test]
fn the_parts_of_a_contour_are_sewn_in_the_order_said_by_hand() {
    // Two rectangles apart, drawn as one shape, the right-hand one with
    // a hole in it: two parts, each one length of thread, which is what
    // an order said by hand puts in order. Whichever is named first is
    // sewn first, whole and with no thread across its rings, and the
    // thread is cut once, from the one to the other.
    let mut path = rect(0.0, 0.0, 16.0, 20.0);
    path.subpaths
        .extend(with_hole(rect(19.0, 0.0, 20.0, 20.0), 25.0, 6.0, 8.0, 8.0).subpaths);
    let (left, right) = (pt(8.0, 0.5), pt(29.0, 0.5));
    let mut wrong = Vec::new();
    for spiral in [false, true] {
        for (order, first) in [(vec![right, left], "right"), (vec![left, right], "left")] {
            let said = format!("{}, the {first} one first", style(spiral));
            let (mut design, id) = one(&path, contour(spiral, 1.0, LENGTH), None, None);
            design.object_mut(id).unwrap().order = order;
            let (sewn, parts) = plan::planned(&design);
            if parts.len() != 2 {
                wrong.push(format!("{said}: {} parts to put in order", parts.len()));
            }
            let found = found(&design, id, &sewn, 1.0);
            if found.cuts != 1 {
                wrong.push(format!("{said}: {} cuts", found.cuts));
            }
            if found.across > 0.05 {
                wrong.push(format!("{said}: {:.1} mm of thread across its rings", found.across));
            }
            // (Every needle point before the cut is in the part named
            // first: left or right of the gap between the two.)
            let before: Vec<Point> = (sewn.runs().next().into_iter())
                .flat_map(|run| run.points.iter().copied())
                .collect();
            let there = before.iter().filter(|at| (at.x > 17.5) == (first == "right")).count();
            if there != before.len() || before.is_empty() {
                wrong.push(format!(
                    "{said}: {} of the first length of thread's {} needle points in the part named first",
                    there,
                    before.len()
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of them:\n{}", wrong.len(), wrong.join("\n"));
}

/// How long planning a big contour with holes takes, printed where
/// `BROIDY_CONTOUR_TIME` is set (to be run built for release): a square
/// 100 mm across with five holes, a millimetre apart and at a contour's
/// own spacing, as rings and as a spiral. Nothing's asserted of it.
#[test]
fn how_long_a_big_contour_with_holes_takes() {
    if std::env::var_os("BROIDY_CONTOUR_TIME").is_none() {
        return;
    }
    let mut path = rect(0.0, 0.0, 100.0, 100.0);
    for (x, y, w, h) in [
        (10.0, 12.0, 20.0, 14.0),
        (60.0, 8.0, 25.0, 30.0),
        (38.0, 42.0, 18.0, 18.0),
        (12.0, 62.0, 30.0, 22.0),
        (66.0, 60.0, 14.0, 28.0),
    ] {
        path = with_hole(path, x, y, w, h);
    }
    let mut round = Path::circle(pt(50.0, 50.0), 50.0);
    for (x, y, r) in [(30.0, 30.0, 9.0), (68.0, 36.0, 12.0), (44.0, 70.0, 10.0)] {
        let hole = Path::circle(pt(x, y), r);
        round.subpaths.extend(hole.subpaths.iter().map(|line| line.reversed()));
    }
    for (name, path) in [
        ("a square with five holes", &path),
        ("a circle with three holes", &round),
        ("a square", &rect(0.0, 0.0, 100.0, 100.0)),
    ] {
        for spacing in [1.0, 0.45] {
            for spiral in [false, true] {
                for (points, start, end) in tellings(path).into_iter().take(3) {
                    let (design, _) = one(path, contour(spiral, spacing, 2.5), start, end);
                    let mut least = f64::INFINITY;
                    let mut count = 0;
                    for _ in 0..5 {
                        let before = std::time::Instant::now();
                        count = plan::plan(&design).stitch_count();
                        least = least.min(before.elapsed().as_secs_f64());
                    }
                    println!(
                        "time: {name}, {spacing}, {}, {points}: {:.1} ms, {count} points",
                        style(spiral),
                        least * 1000.0
                    );
                }
            }
        }
    }
}

const NESTED: [Figures; 120] = [
    (1869, 1, 2680.16, (0.23, 29.77), (14.63, 15.38)), // rectangle, 0.45, rings, no points
    (1869, 1, 2681.13, (39.77, 10.57), (25.38, 14.62)), // rectangle, 0.45, rings, start
    (1889, 1, 2674.20, (16.80, 15.38), (16.80, 29.77)), // rectangle, 0.45, rings, end
    (1889, 1, 2674.20, (16.80, 15.38), (16.80, 29.77)), // rectangle, 0.45, rings, start and end
    (1898, 1, 2739.55, (0.23, 29.77), (14.63, 15.38)), // rectangle, 0.45, spiral, no points
    (1890, 1, 2731.69, (39.77, 11.10), (25.38, 14.62)), // rectangle, 0.45, spiral, start
    (1900, 1, 2737.70, (16.80, 15.38), (16.80, 29.77)), // rectangle, 0.45, spiral, end
    (1900, 1, 2737.70, (16.80, 15.38), (16.80, 29.77)), // rectangle, 0.45, spiral, start and end
    (835, 1, 1219.80, (0.50, 29.50), (14.50, 15.50)),  // rectangle, 1, rings, no points
    (835, 1, 1217.66, (39.50, 10.65), (25.50, 14.50)), // rectangle, 1, rings, start
    (845, 1, 1214.00, (16.80, 15.50), (16.80, 29.50)), // rectangle, 1, rings, end
    (845, 1, 1214.00, (16.80, 15.50), (16.80, 29.50)), // rectangle, 1, rings, start and end
    (886, 1, 1284.32, (0.50, 29.50), (14.50, 15.50)),  // rectangle, 1, spiral, no points
    (879, 1, 1276.25, (39.50, 11.10), (25.50, 14.50)), // rectangle, 1, spiral, start
    (885, 1, 1279.27, (16.80, 15.50), (16.80, 29.50)), // rectangle, 1, spiral, end
    (885, 1, 1279.27, (16.80, 15.50), (16.80, 29.50)), // rectangle, 1, spiral, start and end
    (409, 1, 604.97, (1.00, 29.00), (13.00, 17.00)),   // rectangle, 2, rings, no points
    (409, 1, 600.46, (39.00, 11.32), (27.00, 14.33)),  // rectangle, 2, rings, start
    (413, 1, 600.00, (16.80, 17.00), (16.80, 29.00)),  // rectangle, 2, rings, end
    (413, 1, 600.00, (16.80, 17.00), (16.80, 29.00)),  // rectangle, 2, rings, start and end
    (469, 1, 675.33, (1.00, 29.00), (13.00, 17.00)),   // rectangle, 2, spiral, no points
    (462, 1, 668.43, (39.00, 11.10), (27.00, 13.00)),  // rectangle, 2, spiral, start
    (467, 1, 673.28, (16.80, 17.00), (16.80, 29.00)),  // rectangle, 2, spiral, end
    (467, 1, 673.28, (16.80, 17.00), (16.80, 29.00)),  // rectangle, 2, spiral, start and end
    (1433, 1, 2020.16, (0.22, 29.78), (14.62, 15.38)), // square, 0.45, rings, no points
    (1433, 1, 2021.13, (29.78, 10.57), (15.38, 14.62)), // square, 0.45, rings, start
    (1446, 1, 2014.80, (14.62, 15.38), (12.60, 29.78)), // square, 0.45, rings, end
    (1446, 1, 2014.80, (14.62, 15.38), (12.60, 29.78)), // square, 0.45, rings, start and end
    (1435, 1, 2056.01, (0.22, 29.78), (14.62, 15.38)), // square, 0.45, spiral, no points
    (1431, 1, 2049.12, (29.78, 11.10), (15.38, 14.62)), // square, 0.45, spiral, start
    (1444, 1, 2057.02, (14.62, 15.38), (12.60, 29.78)), // square, 0.45, spiral, end
    (1444, 1, 2057.02, (14.62, 15.38), (12.60, 29.78)), // square, 0.45, spiral, start and end
    (630, 1, 914.38, (0.50, 29.50), (13.50, 16.50)),   // square, 1, rings, no points
    (630, 1, 912.24, (29.50, 10.65), (16.50, 13.50)),  // square, 1, rings, start
    (638, 1, 909.25, (13.50, 16.50), (12.60, 29.50)),  // square, 1, rings, end
    (638, 1, 909.25, (13.50, 16.50), (12.60, 29.50)),  // square, 1, rings, start and end
    (671, 1, 960.39, (0.50, 29.50), (13.50, 16.50)),   // square, 1, spiral, no points
    (664, 1, 953.51, (29.50, 11.10), (16.50, 13.50)),  // square, 1, spiral, start
    (676, 1, 961.44, (13.50, 16.50), (12.60, 29.50)),  // square, 1, spiral, end
    (676, 1, 961.44, (13.50, 16.50), (12.60, 29.50)),  // square, 1, spiral, start and end
    (315, 1, 464.97, (1.00, 29.00), (13.00, 17.00)),   // square, 2, rings, no points
    (315, 1, 460.46, (29.00, 11.32), (17.00, 14.33)),  // square, 2, rings, start
    (319, 1, 460.04, (13.00, 17.00), (12.60, 29.00)),  // square, 2, rings, end
    (319, 1, 460.04, (13.00, 17.00), (12.60, 29.00)),  // square, 2, rings, start and end
    (361, 1, 512.63, (1.00, 29.00), (13.00, 17.00)),   // square, 2, spiral, no points
    (353, 1, 506.71, (29.00, 11.10), (17.00, 13.00)),  // square, 2, spiral, start
    (361, 1, 514.50, (13.00, 17.00), (12.60, 29.00)),  // square, 2, spiral, end
    (361, 1, 514.50, (13.00, 17.00), (12.60, 29.00)),  // square, 2, spiral, start and end
    (1092, 1, 1575.14, (0.32, 16.72), (14.21, 15.12)), // circle, 0.45, rings, no points
    (1092, 1, 1576.80, (29.42, 11.80), (15.79, 14.88)), // circle, 0.45, rings, start
    (1092, 1, 1575.09, (14.88, 15.79), (12.68, 29.57)), // circle, 0.45, rings, end
    (1092, 1, 1575.09, (14.88, 15.79), (12.68, 29.57)), // circle, 0.45, rings, start and end
    (1078, 1, 1607.80, (0.32, 16.72), (14.65, 15.06)), // circle, 0.45, spiral, no points
    (1078, 1, 1608.02, (29.29, 11.29), (15.34, 14.90)), // circle, 0.45, spiral, start
    (1078, 1, 1607.57, (14.94, 15.35), (12.68, 29.57)), // circle, 0.45, spiral, end
    (1078, 1, 1607.57, (14.94, 15.35), (12.68, 29.57)), // circle, 0.45, spiral, start and end
    (489, 1, 713.82, (0.60, 16.69), (13.53, 15.19)),   // circle, 1, rings, no points
    (489, 1, 714.27, (28.95, 11.12), (16.24, 14.19)),  // circle, 1, rings, start
    (489, 1, 713.76, (14.81, 16.47), (12.72, 29.30)),  // circle, 1, rings, end
    (489, 1, 713.76, (14.81, 16.47), (12.72, 29.30)),  // circle, 1, rings, start and end
    (503, 1, 750.54, (0.60, 16.69), (13.53, 15.19)),   // circle, 1, spiral, no points
    (503, 1, 750.78, (29.02, 11.37), (16.44, 14.64)),  // circle, 1, spiral, start
    (503, 1, 750.38, (14.81, 16.47), (12.72, 29.30)),  // circle, 1, spiral, end
    (503, 1, 750.38, (14.81, 16.47), (12.72, 29.30)),  // circle, 1, spiral, start and end
    (245, 1, 362.43, (1.10, 16.63), (13.04, 15.25)),   // circle, 2, rings, no points
    (245, 1, 362.61, (28.45, 11.18), (16.76, 14.09)),  // circle, 2, rings, start
    (245, 1, 362.41, (14.75, 16.96), (12.81, 28.81)),  // circle, 2, rings, end
    (245, 1, 362.41, (14.75, 16.96), (12.81, 28.81)),  // circle, 2, rings, start and end
    (269, 1, 400.56, (1.10, 16.63), (13.04, 15.25)),   // circle, 2, spiral, no points
    (269, 1, 400.77, (28.55, 11.51), (16.93, 14.53)),  // circle, 2, spiral, start
    (269, 1, 400.39, (14.75, 16.96), (12.81, 28.81)),  // circle, 2, spiral, end
    (269, 1, 400.39, (14.75, 16.96), (12.81, 28.81)),  // circle, 2, spiral, start and end
    (1164, 1, 1686.78, (0.33, 13.19), (18.68, 12.03)), // ellipse, 0.45, rings, no points
    (1163, 1, 1687.26, (39.27, 9.39), (21.64, 12.00)), // ellipse, 0.45, rings, start
    (1168, 1, 1683.45, (18.36, 12.00), (16.84, 23.61)), // ellipse, 0.45, rings, end
    (1168, 1, 1683.45, (18.36, 12.00), (16.84, 23.61)), // ellipse, 0.45, rings, start and end
    (1163, 1, 1724.74, (0.33, 13.19), (18.36, 12.00)), // ellipse, 0.45, spiral, no points
    (1164, 1, 1725.83, (39.20, 9.24), (21.64, 12.00)), // ellipse, 0.45, spiral, start
    (1166, 1, 1727.43, (18.36, 12.00), (16.84, 23.61)), // ellipse, 0.45, spiral, end
    (1166, 1, 1727.43, (18.36, 12.00), (16.84, 23.61)), // ellipse, 0.45, spiral, start and end
    (526, 1, 768.13, (0.60, 13.14), (15.48, 12.00)),   // ellipse, 1, rings, no points
    (526, 1, 768.32, (38.98, 9.42), (24.52, 12.00)),   // ellipse, 1, rings, start
    (524, 1, 764.11, (17.86, 12.38), (16.86, 23.34)),  // ellipse, 1, rings, end
    (524, 1, 764.11, (17.86, 12.38), (16.86, 23.34)),  // ellipse, 1, rings, start and end
    (550, 1, 812.57, (0.60, 13.14), (15.48, 12.00)),   // ellipse, 1, spiral, no points
    (551, 1, 813.69, (38.95, 9.35), (24.52, 12.00)),   // ellipse, 1, spiral, start
    (550, 1, 813.52, (17.86, 12.38), (16.86, 23.34)),  // ellipse, 1, spiral, end
    (550, 1, 813.52, (17.86, 12.38), (16.86, 23.34)),  // ellipse, 1, spiral, start and end
    (263, 1, 390.11, (1.09, 13.06), (13.88, 12.09)),   // ellipse, 2, rings, no points
    (263, 1, 389.81, (38.48, 9.51), (26.36, 12.00)),   // ellipse, 2, rings, start
    (262, 1, 387.67, (17.82, 12.88), (16.91, 22.84)),  // ellipse, 2, rings, end
    (262, 1, 387.67, (17.82, 12.88), (16.91, 22.84)),  // ellipse, 2, rings, start and end
    (297, 1, 438.95, (1.09, 13.06), (13.64, 12.00)),   // ellipse, 2, spiral, no points
    (298, 1, 439.93, (38.49, 9.54), (26.36, 12.00)),   // ellipse, 2, spiral, start
    (297, 1, 440.14, (17.82, 12.88), (16.91, 22.84)),  // ellipse, 2, spiral, end
    (297, 1, 440.14, (17.82, 12.88), (16.91, 22.84)),  // ellipse, 2, spiral, start and end
    (824, 1, 1173.52, (10.10, 29.58), (14.23, 12.09)), // triangle, 0.45, rings, no points
    (824, 1, 1176.40, (32.33, 7.35), (14.92, 11.39)),  // triangle, 0.45, rings, start
    (828, 1, 1171.19, (14.23, 12.09), (12.40, 27.28)), // triangle, 0.45, rings, end
    (828, 1, 1171.19, (14.23, 12.09), (12.40, 27.28)), // triangle, 0.45, rings, start and end
    (836, 1, 1204.19, (10.10, 29.58), (14.23, 12.09)), // triangle, 0.45, spiral, no points
    (835, 1, 1200.80, (32.29, 7.39), (14.92, 11.39)),  // triangle, 0.45, spiral, start
    (838, 1, 1206.37, (14.23, 12.09), (12.40, 27.28)), // triangle, 0.45, spiral, end
    (838, 1, 1206.37, (14.23, 12.09), (12.40, 27.28)), // triangle, 0.45, spiral, start and end
    (372, 1, 537.11, (10.22, 29.07), (14.15, 12.41)),  // triangle, 1, rings, no points
    (372, 1, 537.38, (31.82, 7.47), (15.31, 11.26)),   // triangle, 1, rings, start
    (373, 1, 535.39, (14.15, 12.41), (12.21, 27.09)),  // triangle, 1, rings, end
    (373, 1, 535.39, (14.15, 12.41), (12.21, 27.09)),  // triangle, 1, rings, start and end
    (398, 1, 570.88, (10.22, 29.07), (14.15, 12.41)),  // triangle, 1, spiral, no points
    (395, 1, 567.69, (32.10, 7.20), (15.31, 11.26)),   // triangle, 1, spiral, start
    (400, 1, 572.66, (14.15, 12.41), (12.21, 27.09)),  // triangle, 1, spiral, end
    (400, 1, 572.66, (14.15, 12.41), (12.21, 27.09)),  // triangle, 1, spiral, start and end
    (191, 1, 275.21, (10.44, 28.15), (13.93, 13.34)),  // triangle, 2, rings, no points
    (190, 1, 276.22, (31.79, 6.80), (16.40, 10.88)),   // triangle, 2, rings, start
    (190, 1, 273.76, (13.93, 13.34), (11.85, 26.73)),  // triangle, 2, rings, end
    (190, 1, 273.76, (13.93, 13.34), (11.85, 26.73)),  // triangle, 2, rings, start and end
    (216, 1, 310.06, (10.44, 28.15), (13.93, 13.34)),  // triangle, 2, spiral, no points
    (215, 1, 308.27, (31.74, 6.84), (16.40, 10.88)),   // triangle, 2, spiral, start
    (219, 1, 312.23, (13.93, 13.34), (11.85, 26.73)),  // triangle, 2, spiral, end
    (219, 1, 312.23, (13.93, 13.34), (11.85, 26.73)),  // triangle, 2, spiral, start and end
];

const APART: [Figures; 16] = [
    (391, 8, 554.69, (1.00, 29.00), (8.68, 23.00)), // ripple, hole, rings, no points
    (391, 8, 554.69, (39.00, 11.32), (31.37, 7.10)), // ripple, hole, rings, start
    (392, 8, 554.87, (16.80, 21.00), (16.80, 29.00)), // ripple, hole, rings, end
    (392, 8, 554.87, (16.80, 21.00), (16.80, 29.00)), // ripple, hole, rings, start and end
    (466, 2, 668.83, (1.00, 29.00), (31.32, 7.00)), // ripple, hole, spiral, no points
    (461, 2, 659.51, (39.00, 11.10), (32.00, 11.10)), // ripple, hole, spiral, start
    (457, 2, 659.03, (16.80, 21.00), (16.80, 29.00)), // ripple, hole, spiral, end
    (457, 2, 659.03, (16.80, 21.00), (16.80, 29.00)), // ripple, hole, spiral, start and end
    (147, 5, 198.55, (1.00, 13.00), (9.19, 7.65)),  // ripple, waist, rings, no points
    (147, 5, 198.55, (31.00, 5.50), (22.80, 7.59)), // ripple, waist, rings, start
    (147, 5, 198.59, (9.00, 9.00), (13.00, 13.00)), // ripple, waist, rings, end
    (147, 5, 198.59, (9.00, 9.00), (13.00, 13.00)), // ripple, waist, rings, start and end
    (182, 3, 246.50, (1.00, 13.00), (22.58, 7.00)), // ripple, waist, spiral, no points
    (183, 3, 245.36, (31.00, 5.18), (9.42, 7.00)),  // ripple, waist, spiral, start
    (183, 3, 247.09, (9.00, 9.00), (13.00, 13.00)), // ripple, waist, spiral, end
    (183, 3, 247.09, (9.00, 9.00), (13.00, 13.00)), // ripple, waist, spiral, start and end
];
