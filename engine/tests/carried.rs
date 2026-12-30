//! Thread carried from one part of a fill to the next: none of it is
//! left in sight on rows of its own that are sewn already. The way
//! from one part to the next lies under rows still to come, and where
//! there's no such way the thread is cut: but not so as to cut off a
//! part too small to hold as a length of thread of its own.
//!
//! A shape with a hole, or one its outline parts (a waist, a U, a
//! letter), is filled in several parts, each a run of rows sewn back
//! and forth, and so is each thread of a tartan. The measure here is
//! [`in_sight`]: how much of the thread that isn't the top's lies on
//! top stitches sewn before it with none sewn over it after.
//!
//! A tartan's carried thread is measured here too, and is in sight as
//! it was: its test is written and waits (see
//! `a_tartan_carries_no_thread_in_sight_over_its_own_rows`).
//!
//! A shape sewn in one part has nothing carried: the last tests here
//! say that such a fill is needle point for needle point what it was.

use broidy_engine::checks::{self, Problem};
use broidy_engine::geom::{FillRule, Path, Point, Rect, Transform, polyline, pt};
use broidy_engine::model::{
    Color, Design, Expression, Eye, EyePair, EyePreset, EyeStyle, FillPattern, FillStitch, FillUnderlay, Lettering,
    Object, SatinStitch, SmartKind, Stitch, Stripe, TartanStitch,
};
use broidy_engine::plan::{self, StitchPlan};
use broidy_engine::stitch::Layer;
use broidy_engine::text::{self, Fonts};
use std::collections::HashMap;

const RED: Color = Color::rgb(200, 30, 30);
const BLUE: Color = Color::rgb(30, 60, 200);
const GREEN: Color = Color::rgb(20, 120, 60);

/// How near a top stitch a place is on it, or under it, mm: a fill's
/// rows lie closer to one another than twice this (0.25 mm apart on the
/// cloth these designs are for), and so do a tartan's each way (0.5).
const NEAR: f64 = 0.3;
/// How much of one stretch of carried thread may lie in sight, mm: what
/// a stitch from the edge of one part to the edge of the next comes to,
/// no more than is sewn straight across anywhere without asking.
const HOP: f64 = 1.0;

/// One stitch: from one needle point to the next within a length of
/// thread, the layer each is in, and its place among the stitches.
#[derive(Clone, Copy, Debug)]
struct Sewn {
    from: Point,
    to: Point,
    layers: (Layer, Layer),
    carried: bool,
}

impl Sewn {
    fn length(&self) -> f64 {
        self.from.distance(self.to)
    }

    fn top(&self) -> bool {
        self.layers == (Layer::Top, Layer::Top)
    }
}

/// A plan's stitches, in the order they're sewn.
fn stitches(sewn: &StitchPlan) -> Vec<Sewn> {
    let steps: Vec<plan::Step> = sewn.steps().collect();
    (steps.windows(2))
        .filter(|two| (two[0].block, two[0].run) == (two[1].block, two[1].run))
        .map(|two| Sewn {
            from: two[0].point,
            to: two[1].point,
            layers: (two[0].layer, two[1].layer),
            carried: two[0].layer == Layer::Travel || two[1].layer == Layer::Travel,
        })
        .collect()
}

/// The top stitches of a plan, found by where they are: each square of
/// the cloth, 2 mm across, knows the stitches that come near it.
struct Tops<'a> {
    thread: &'a [Sewn],
    squares: HashMap<(i64, i64), Vec<usize>>,
}

const SQUARE: f64 = 2.0;

impl Tops<'_> {
    fn of(thread: &[Sewn], near: f64) -> Tops<'_> {
        let mut squares: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (k, stitch) in thread.iter().enumerate().filter(|(_, stitch)| stitch.top()) {
            let low = pt(
                stitch.from.x.min(stitch.to.x) - near,
                stitch.from.y.min(stitch.to.y) - near,
            );
            let high = pt(
                stitch.from.x.max(stitch.to.x) + near,
                stitch.from.y.max(stitch.to.y) + near,
            );
            for x in (low.x / SQUARE).floor() as i64..=(high.x / SQUARE).floor() as i64 {
                for y in (low.y / SQUARE).floor() as i64..=(high.y / SQUARE).floor() as i64 {
                    squares.entry((x, y)).or_default().push(k);
                }
            }
        }
        Tops { thread, squares }
    }

    /// Whether `at` is on a top stitch sewn before the `k`th stitch,
    /// and whether it's under one sewn after it.
    fn about(&self, at: Point, k: usize, near: f64) -> (bool, bool) {
        let (mut before, mut after) = (false, false);
        let square = ((at.x / SQUARE).floor() as i64, (at.y / SQUARE).floor() as i64);
        for &j in self.squares.get(&square).into_iter().flatten() {
            if (j < k && before) || (j > k && after) || j == k {
                continue;
            }
            let stitch = &self.thread[j];
            if polyline::nearest(&[stitch.from, stitch.to], at).is_some_and(|found| found.distance < near) {
                if j < k {
                    before = true;
                } else {
                    after = true;
                }
            }
        }
        (before, after)
    }
}

/// What a plan leaves in sight of the thread that isn't the top's:
/// what lies on top stitches sewn before it with none sewn over it
/// after.
#[derive(Debug, Default)]
struct Seen {
    /// All of it, mm.
    all: f64,
    /// The most in one stretch of carried thread (from one part to the
    /// next), mm.
    most: f64,
    /// Where: each bit of it, a quarter of a millimetre or less.
    places: Vec<(Point, Point)>,
    /// What lies on open cloth instead, with no top stitch under it or
    /// over it (across a hole, or off the shape): the most in one
    /// stretch of carried thread, mm.
    bare: f64,
}

fn in_sight(sewn: &StitchPlan) -> Seen {
    let thread = stitches(sewn);
    let tops = Tops::of(&thread, NEAR);
    let mut seen = Seen::default();
    // (What's in sight of the stretch being gone along, and what of it
    // is on open cloth.)
    let (mut stretch, mut bare) = (0.0, 0.0);
    for (k, stitch) in thread.iter().enumerate() {
        if stitch.top() || stitch.layers == (Layer::Underlay, Layer::Underlay) {
            (stretch, bare) = (0.0, 0.0);
            continue;
        }
        let steps = (stitch.length() / 0.25).ceil().max(1.0) as usize;
        for step in 0..steps {
            let at = stitch.from.lerp(stitch.to, (step as f64 + 0.5) / steps as f64);
            let about = tops.about(at, k, NEAR);
            if about == (false, false) {
                bare += stitch.length() / steps as f64;
                seen.bare = seen.bare.max(bare);
            }
            if about == (true, false) {
                seen.all += stitch.length() / steps as f64;
                stretch += stitch.length() / steps as f64;
                seen.most = seen.most.max(stretch);
                seen.places.push((
                    stitch.from.lerp(stitch.to, step as f64 / steps as f64),
                    stitch.from.lerp(stitch.to, (step + 1) as f64 / steps as f64),
                ));
            }
        }
    }
    seen
}

/// How many times the thread is cut within a thread of a plan: its
/// lengths of thread, less one for each thread.
fn cuts(sewn: &StitchPlan) -> usize {
    sewn.runs().count() - sewn.blocks.len()
}

/// How much thread a plan carries, mm, in sight or out of it.
fn carried(sewn: &StitchPlan) -> f64 {
    (stitches(sewn).iter())
        .filter(|stitch| stitch.carried)
        .map(Sewn::length)
        .sum()
}

/// What the design's own checks say shows of carried thread, mm.
fn checks_say(design: &Design, sewn: &StitchPlan) -> f64 {
    (checks::check(design, sewn).iter())
        .map(|issue| match issue.problem {
            Problem::TravelShows { length } => length,
            _ => 0.0,
        })
        .sum()
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Path {
    Path::rect(Rect::new(pt(x, y), pt(x + w, y + h)))
}

/// A shape with holes: what's inside an odd number of its lines.
fn with_holes(mut outline: Path, holes: &[Path]) -> Path {
    for hole in holes {
        outline.subpaths.extend(hole.subpaths.iter().cloned());
    }
    outline
}

/// A rectangle 40 by 30 with a hole 10 across in its middle.
fn holed() -> Path {
    with_holes(rect(0.0, 0.0, 40.0, 30.0), &[rect(15.0, 10.0, 10.0, 10.0)])
}

/// Two squares joined by a thin neck.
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

/// Two arms joined along the bottom.
fn u_shape() -> Path {
    let outline = [
        pt(0.0, 0.0),
        pt(10.0, 0.0),
        pt(10.0, 20.0),
        pt(20.0, 20.0),
        pt(20.0, 0.0),
        pt(30.0, 0.0),
        pt(30.0, 30.0),
        pt(0.0, 30.0),
    ];
    Path::polyline(&outline, true)
}

/// Three arms down from a bar: a comb.
fn comb() -> Path {
    let outline = [
        pt(0.0, 0.0),
        pt(50.0, 0.0),
        pt(50.0, 30.0),
        pt(40.0, 30.0),
        pt(40.0, 10.0),
        pt(30.0, 10.0),
        pt(30.0, 30.0),
        pt(20.0, 30.0),
        pt(20.0, 10.0),
        pt(10.0, 10.0),
        pt(10.0, 30.0),
        pt(0.0, 30.0),
    ];
    Path::polyline(&outline, true)
}

fn l_shape() -> Path {
    let outline = [
        pt(0.0, 0.0),
        pt(15.0, 0.0),
        pt(15.0, 20.0),
        pt(35.0, 20.0),
        pt(35.0, 35.0),
        pt(0.0, 35.0),
    ];
    Path::polyline(&outline, true)
}

/// A square 100 mm across with nine holes in it, three by three.
fn sieve() -> Path {
    let mut holes = Vec::new();
    for row in 0..3 {
        for column in 0..3 {
            holes.push(Path::circle(
                pt(20.0 + 30.0 * f64::from(column), 20.0 + 30.0 * f64::from(row)),
                7.0,
            ));
        }
    }
    with_holes(rect(0.0, 0.0, 100.0, 100.0), &holes)
}

fn fill() -> FillStitch {
    FillStitch::default()
}

fn at(angle: f64) -> FillStitch {
    FillStitch { angle, ..fill() }
}

fn tartan() -> TartanStitch {
    TartanStitch {
        sett: vec![
            Stripe { color: RED, width: 6.0 },
            Stripe {
                color: BLUE,
                width: 4.0,
            },
        ],
        ..TartanStitch::default()
    }
}

/// A design of one object, its holes what's inside an even number of
/// its lines.
fn one(path: Path, stitch: Stitch) -> Design {
    let mut design = Design::new("t");
    let mut object = Object::new(path, stitch, RED);
    object.fill_rule = FillRule::EvenOdd;
    design.add(object);
    design
}

fn fonts() -> Fonts {
    let mut fonts = Fonts::new();
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fonts");
    fonts.add(std::fs::read(folder.join("graduate.ttf")).expect("the repository's fonts"));
    fonts
}

/// Letters 30 mm tall, filled.
fn letters(said: &str, fonts: &Fonts) -> Design {
    let mut letter = text::object(Lettering::new(said, "Graduate", 30.0), fonts, RED).unwrap();
    letter.stitch = Stitch::Fill(fill());
    let mut design = Design::new("t");
    design.add(letter);
    design
}

/// The fills tried: each a shape that's filled in more than one part,
/// and how near a top stitch counts as on it.
fn fills() -> Vec<(&'static str, Design)> {
    let fonts = fonts();
    let filled = |path: Path, stitch: FillStitch| one(path, Stitch::Fill(stitch));
    let two_beside = with_holes(
        rect(0.0, 0.0, 60.0, 30.0),
        &[rect(12.0, 10.0, 10.0, 10.0), rect(38.0, 10.0, 10.0, 10.0)],
    );
    let two_stacked = with_holes(
        rect(0.0, 0.0, 30.0, 50.0),
        &[rect(10.0, 8.0, 10.0, 10.0), rect(10.0, 30.0, 10.0, 10.0)],
    );
    let two_askew = with_holes(
        rect(0.0, 0.0, 50.0, 40.0),
        &[rect(8.0, 6.0, 12.0, 10.0), rect(28.0, 22.0, 12.0, 10.0)],
    );
    let near_edge = with_holes(rect(0.0, 0.0, 40.0, 30.0), &[rect(2.0, 10.0, 10.0, 10.0)]);
    let ring = with_holes(Path::circle(pt(0.0, 0.0), 20.0), &[Path::circle(pt(0.0, 0.0), 8.0)]);
    let six = with_holes(
        rect(0.0, 0.0, 60.0, 40.0),
        &[
            rect(8.0, 8.0, 8.0, 8.0),
            rect(26.0, 8.0, 8.0, 8.0),
            rect(44.0, 8.0, 8.0, 8.0),
            rect(8.0, 24.0, 8.0, 8.0),
            rect(26.0, 24.0, 8.0, 8.0),
            rect(44.0, 24.0, 8.0, 8.0),
        ],
    );
    let bare = FillStitch {
        underlay: Some(FillUnderlay::NONE),
        ..fill()
    };
    let arc = Path::from_svg("M 0 20 Q 20 5 40 20").unwrap();
    let mut cap = filled(holed(), fill());
    cap.settings.cap_order = true;
    let mut auto = one(holed(), Stitch::Satin(SatinStitch::auto()));
    auto.objects[0].fill_rule = FillRule::EvenOdd;
    vec![
        ("fill-hole", filled(holed(), fill())),
        ("fill-hole-30", filled(holed(), at(30.0))),
        ("fill-hole-45", filled(holed(), at(45.0))),
        ("fill-hole-90", filled(holed(), at(90.0))),
        ("fill-hole-135", filled(holed(), at(135.0))),
        ("fill-hole-no-underlay", filled(holed(), bare.clone())),
        ("fill-two-holes-beside", filled(two_beside.clone(), fill())),
        ("fill-two-holes-beside-90", filled(two_beside, at(90.0))),
        ("fill-two-holes-stacked", filled(two_stacked, fill())),
        ("fill-two-holes-askew", filled(two_askew.clone(), fill())),
        ("fill-two-holes-askew-45", filled(two_askew, at(45.0))),
        ("fill-hole-near-edge", filled(near_edge.clone(), fill())),
        ("fill-hole-near-edge-90", filled(near_edge, at(90.0))),
        ("fill-ring", filled(ring.clone(), fill())),
        ("fill-ring-45", filled(ring.clone(), at(45.0))),
        ("fill-ring-no-underlay", filled(ring, bare)),
        ("fill-six-holes", filled(six.clone(), fill())),
        ("fill-six-holes-30", filled(six, at(30.0))),
        ("fill-waist", filled(waisted(), fill())),
        ("fill-waist-90", filled(waisted(), at(90.0))),
        ("fill-u", filled(u_shape(), fill())),
        ("fill-u-180", filled(u_shape(), at(180.0))),
        ("fill-comb", filled(comb(), fill())),
        ("fill-l-45", filled(l_shape(), at(45.0))),
        ("fill-letter-o", letters("O", &fonts)),
        ("fill-letter-b", letters("B", &fonts)),
        ("fill-letter-a", letters("A", &fonts)),
        ("fill-letters-boa", letters("BOA", &fonts)),
        (
            "fill-hole-guide",
            filled(
                holed(),
                FillStitch {
                    guide: Some(arc.clone()),
                    ..fill()
                },
            ),
        ),
        // (Rows that follow a line are in several parts in a shape that
        // straight rows fill in one.)
        (
            "fill-rect-guide",
            filled(
                rect(0.0, 0.0, 40.0, 30.0),
                FillStitch {
                    guide: Some(arc),
                    ..fill()
                },
            ),
        ),
        (
            "fill-hole-brick",
            filled(
                holed(),
                FillStitch {
                    pattern: FillPattern::Brick,
                    ..fill()
                },
            ),
        ),
        (
            "fill-hole-random",
            filled(
                holed(),
                FillStitch {
                    randomness: 60.0,
                    ..fill()
                },
            ),
        ),
        ("fill-hole-cap", cap),
        ("fill-hole-auto-satin", auto),
        ("fill-sieve", filled(sieve(), fill())),
        ("fill-sieve-30", filled(sieve(), at(30.0))),
    ]
}

/// The tartans tried.
fn tartans() -> Vec<(&'static str, Design)> {
    let woven = |path: Path, stitch: TartanStitch| one(path, Stitch::Tartan(stitch));
    let three = TartanStitch {
        sett: vec![
            Stripe { color: RED, width: 6.0 },
            Stripe {
                color: BLUE,
                width: 4.0,
            },
            Stripe {
                color: GREEN,
                width: 3.0,
            },
        ],
        ..TartanStitch::default()
    };
    vec![
        ("tartan", woven(rect(0.0, 0.0, 40.0, 30.0), tartan())),
        (
            "tartan-30",
            woven(
                rect(0.0, 0.0, 40.0, 30.0),
                TartanStitch {
                    angle: 30.0,
                    ..tartan()
                },
            ),
        ),
        (
            "tartan-one-way",
            woven(
                rect(0.0, 0.0, 40.0, 30.0),
                TartanStitch {
                    one_way: true,
                    ..tartan()
                },
            ),
        ),
        ("tartan-hole", woven(holed(), tartan())),
        ("tartan-circle", woven(Path::circle(pt(0.0, 0.0), 20.0), tartan())),
        ("tartan-three-threads", woven(rect(0.0, 0.0, 50.0, 40.0), three)),
        ("tartan-u", woven(u_shape(), tartan())),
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

/// Every needle point of a plan as one number, each to the nearest
/// millionth of a millimetre: for telling whether a plan is the same
/// before and after a change.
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
            feed((at.x * 1e6).round() as i64 as u64);
            feed((at.y * 1e6).round() as i64 as u64);
        }
    }
    hash
}

// ----------------------------------------------------------- Pictures

/// A picture of a plan, as an SVG: above, its thread as it lies (every
/// stitch as wide as a thread, in its own color, in the order it's
/// sewn, so what's sewn later lies over what's sewn before); below, its
/// stitches as lines, from blue for the first sewn to red for the last,
/// what's carried dashed in black, and what of it is in sight ([`in_sight`])
/// under a wide band of magenta; a dotted line where the thread is cut.
fn picture(title: &str, design: &Design) -> String {
    use std::fmt::Write;
    let sewn = plan::plan(design);
    let steps: Vec<plan::Step> = sewn.steps().collect();
    let Seen { all: seen, places, .. } = in_sight(&sewn);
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
        (side * 12.0).min(2400.0),
        (side * 12.0).min(2400.0),
    );
    let _ = writeln!(out, r##"<rect width="100%" height="100%" fill="#f4f1ea"/>"##);
    let _ = writeln!(
        out,
        r##"<text x="1" y="3.2" font-family="Helvetica" font-size="{:.2}" fill="#222">{title}: {} needle points, {} lengths of thread, {:.1} mm carried, {seen:.1} mm of it in sight</text>"##,
        (side / 40.0).clamp(1.6, 2.6),
        sewn.stitch_count(),
        sewn.runs().count(),
        carried(&sewn),
    );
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
        if panel == 1 {
            for (from, to) in &places {
                let _ = writeln!(
                    out,
                    r##"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="#ff2bd6" stroke-width="1.1" stroke-linecap="round"/>"##,
                    from.x, from.y, to.x, to.y
                );
            }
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
                    r##"<line {line} stroke="#000" stroke-width="0.3" stroke-dasharray="0.8 0.4"/>"##
                );
            } else {
                let hue = 240.0 * (1.0 - k as f64 / (steps.len() - 1).max(1) as f64);
                let _ = writeln!(
                    out,
                    r#"<line {line} stroke="hsl({hue:.0} 90% 45%)" stroke-width="0.12"/>"#
                );
            }
        }
        out.push_str("</g>\n");
    }
    out.push_str("</svg>\n");
    out
}

/// What each shape tried comes to, said one to a line; and its picture,
/// written where `BROIDY_CARRIED` says (a folder), for looking at.
/// With `BROIDY_CARRIED_PLACES` said, where its thread is in sight as
/// well, bit by bit. Nothing's asserted here.
#[test]
fn what_each_shape_tried_comes_to() {
    let folder = std::env::var_os("BROIDY_CARRIED").map(std::path::PathBuf::from);
    if let Some(folder) = &folder {
        std::fs::create_dir_all(folder).expect("the pictures' folder");
    }
    // (Only the shapes whose names have `BROIDY_CARRIED_ONLY` in them,
    // where that's said.)
    let only = std::env::var("BROIDY_CARRIED_ONLY").unwrap_or_default();
    for (name, design) in fills().into_iter().chain(tartans()).chain([("eyes", eyes())]) {
        if !name.contains(&only) {
            continue;
        }
        let sewn = plan::plan(&design);
        let (points, _, thread, _) = figures(&sewn);
        let seen = in_sight(&sewn);
        println!(
            "tried: {name}: {:.1} mm in sight ({:.1} at the most in one stretch, {:.1} on open cloth) of {:.1} carried, {} cuts, {points} needle points, {thread:.1} mm of thread, the checks say {:.1} mm shows, bits {:016x}",
            seen.all,
            seen.most,
            seen.bare,
            carried(&sewn),
            cuts(&sewn),
            checks_say(&design, &sewn),
            bits(&sewn),
        );
        if std::env::var_os("BROIDY_CARRIED_PLACES").is_some() {
            for (a, b) in &seen.places {
                println!("  in sight: {:.2},{:.2} to {:.2},{:.2}", a.x, a.y, b.x, b.y);
            }
        }
        if let Some(folder) = &folder {
            std::fs::write(folder.join(format!("{name}.svg")), picture(name, &design)).expect("a picture written");
        }
    }
}

// -------------------------------------------------------------- Fills

/// The shapes of `tried` whose carried thread shows: each with how
/// much of it, and the most in one stretch from part to part.
fn showing(tried: Vec<(&'static str, Design)>) -> Vec<String> {
    let mut showing = Vec::new();
    for (name, design) in tried {
        let seen = in_sight(&plan::plan(&design));
        if seen.most > HOP {
            showing.push(format!(
                "{name}: {:.1} mm in sight, {:.1} of it in one stretch",
                seen.all, seen.most
            ));
        }
    }
    showing
}

#[test]
fn a_fill_in_several_parts_carries_no_thread_in_sight_over_its_own_rows() {
    let showing = showing(fills());
    assert!(
        showing.is_empty(),
        "thread carried in sight over rows sewn already, in {} fills: {}",
        showing.len(),
        showing.join("; ")
    );
}

/// How many times each fill tried was cut before its carried thread was
/// kept out of sight: none of them is cut more for it but the one in
/// [`FILLS_CUT_FOR_IT`]. (The three letters are three shapes, cut
/// between one and the next, and the O and the B once more each; a
/// fill asked for as a satin and the square with nine holes, at either
/// angle, were cut once.)
const FILLS_CUT: [(&str, usize); 4] = [
    ("fill-letters-boa", 6),
    ("fill-hole-auto-satin", 1),
    ("fill-sieve", 1),
    ("fill-sieve-30", 1),
];

/// The fills tried that are cut where they weren't, and how many times
/// now: the letter B by itself, once. Its thread was carried 19.8 mm in
/// sight across rows sewn already, from the top of one bowl to the
/// part beside the other; no order was found of its seven parts that
/// doesn't leave one the needle can't get to under rows still to come,
/// each part ending on the side its rows end on, so the thread is cut
/// before that one.
const FILLS_CUT_FOR_IT: [(&str, usize); 1] = [("fill-letter-b", 1)];

#[test]
fn a_fill_in_several_parts_is_cut_no_more_than_it_was() {
    let may_be_cut = |name: &str| {
        (FILLS_CUT.iter().chain(&FILLS_CUT_FOR_IT))
            .find(|(of, _)| *of == name)
            .map_or(0, |(_, cuts)| *cuts)
    };
    let mut more = Vec::new();
    for (name, design) in fills() {
        let now = cuts(&plan::plan(&design));
        if now > may_be_cut(name) {
            more.push(format!("{name}: cut {now} times, was {}", may_be_cut(name)));
        }
    }
    assert!(more.is_empty(), "{}", more.join("; "));
}

/// The thread carried from part to part doesn't lie out over open cloth
/// either, across a hole or off the shape: of any one stretch of it, no
/// more than is sewn straight across anywhere.
#[test]
fn no_thread_is_carried_over_open_cloth() {
    let mut over = Vec::new();
    for (name, design) in fills().into_iter().chain(tartans()) {
        let seen = in_sight(&plan::plan(&design));
        if seen.bare > HOP {
            over.push(format!("{name}: {:.1} mm of one stretch on open cloth", seen.bare));
        }
    }
    assert!(over.is_empty(), "{}", over.join("; "));
}

/// A pair of eyes whose whites are each a fill with a hole in it, the
/// iris's, and among the fill's parts one that's two stitches: too few
/// to hold as a length of thread of their own.
fn eyes() -> Design {
    let mut design = Design::new("eyes");
    (design.hoop.width, design.hoop.height) = (400.0, 400.0);
    let pair = EyePair::of(&EyePreset::RealisticBrown.eye(pt(1.0, 2.0)));
    design.add_smart(SmartKind::EyePair(pair), "Eyes", Default::default());
    design
}

/// An eye smiling as wide as it goes, with its eyebrow, 21 mm across:
/// the white is a fill in ten parts round the iris, most of them a
/// stitch or two, and one of five needle points of which the planner
/// leaves one out as too near the last: three stitches as it's sewn.
fn eye_smiling() -> Design {
    let mut eye = Eye::of(EyeStyle::Realistic);
    (eye.expression, eye.expression_intensity) = (Some(Expression::Happy), Some(1.0));
    let mut brow = eye.eyebrow_sewn();
    brow.on = true;
    eye.eyebrow = Some(brow);
    let times = 21.0 / eye.width.min(eye.height);
    let eye = eye.transformed(Transform::scale(times, times).about(eye.at));
    let mut design = Design::new("eye");
    (design.hoop.width, design.hoop.height) = (400.0, 400.0);
    for (_, object) in eye.made().parts {
        design.add(object);
    }
    design
}

/// Where no way out of sight leads to a part, the thread is cut before
/// it: but not where that leaves a length of thread too short to hold
/// (the checks' "run too short"), a part of a stitch or two cut off
/// from the rest. There the thread is carried as it was.
#[test]
fn no_part_of_a_fill_is_cut_off_as_a_length_of_thread_too_short_to_hold() {
    let mut short = Vec::new();
    let eyes = [("eyes", eyes()), ("eye-smiling", eye_smiling())];
    for (name, design) in fills().into_iter().chain(eyes) {
        let sewn = plan::plan(&design);
        for issue in checks::check(&design, &sewn) {
            if let Problem::ShortRun { stitches, length } = issue.problem {
                short.push(format!(
                    "{name}: a length of thread of {stitches} stitches, {length:.1} mm"
                ));
            }
        }
    }
    assert!(short.is_empty(), "{}", short.join("; "));
}

/// The parts an object is sewn in, as its generator makes them, and
/// where each is found in a plan of it: every part's needle points are
/// there once, one after another, in the order they're written or the
/// other way round. (In a design that keeps every stitch, however
/// short: nothing's merged on the way into the plan.)
fn parts_sewn_whole(name: &str, design: &Design) {
    let mut design = design.clone();
    design.settings.min_stitch = 0.0;
    let object = &design.objects[0];
    let made = plan::sew(object, None, &design.fabric.preset(), &design.images);
    let sewn = plan::plan(&design);
    // The top's needle points, each length of thread's by itself, and
    // which of them a part has been found at.
    let top: Vec<Vec<Point>> = (sewn.runs())
        .map(|run| {
            (run.points.iter().enumerate())
                .filter(|(k, _)| run.span_at(*k).is_some_and(|span| span.layer == Layer::Top))
                .map(|(_, at)| *at)
                .collect()
        })
        .collect();
    let mut found: Vec<Vec<bool>> = top.iter().map(|points| vec![false; points.len()]).collect();
    let mut parts = 0;
    for piece in made.groups.iter().flat_map(|group| &group.pieces) {
        if piece.underlay >= piece.points.len() || piece.points.len() < 2 {
            continue;
        }
        parts += 1;
        let turned: Vec<Point> = piece.points.iter().rev().copied().collect();
        let n = piece.points.len();
        let same = |a: &[Point], b: &[Point]| a.iter().zip(b).all(|(a, b)| a.distance(*b) < 1e-9);
        // (A part that begins exactly where the one before it ended
        // has that needle point with it: one hole, not two.)
        let at = (0..top.len())
            .flat_map(|run| (0..(top[run].len() + 1).saturating_sub(n)).map(move |k| (run, k)))
            .find(|&(run, k)| {
                let here = &top[run][k..k + n];
                !found[run][k + 1..k + n - 1].iter().any(|found| *found)
                    && (same(here, &piece.points) || same(here, &turned))
            });
        match at {
            Some((run, k)) => found[run][k..k + n].fill(true),
            None => panic!(
                "{name}: a part of {n} needle points from {:?} isn't sewn whole",
                piece.points[0]
            ),
        }
    }
    assert!(parts > 0, "{name}: nothing sewn");
    let over = found.iter().flatten().filter(|found| !**found).count();
    assert_eq!(over, 0, "{name}: top needle points that are no part's");
}

#[test]
fn every_part_of_a_fill_is_sewn_whole_and_once_whichever_way_round() {
    for (name, design) in fills() {
        // (But as a cap is sewn, where the rows are turned by the
        // planner's own hand, and as a satin, which isn't made in rows.)
        if !["fill-hole-cap", "fill-hole-auto-satin"].contains(&name) {
            parts_sewn_whole(name, &design);
        }
    }
}

// ------------------------------------------------------------ Tartans

/// Not so yet: a tartan is sewn as it was, with thread carried in sight
/// from stripe to stripe (57.5 mm of it in the first of these, 10 mm at
/// a stretch). Kept under the stripes still to come it was out of sight
/// by this measure, and the design's own check then told of it under
/// another thread's stripes a line or two wide (40 mm of it in a
/// pinstripe); kept under its own thread's stripes alone it was cut
/// from four to ten times a tartan. Which of those a tartan is to have
/// isn't settled.
#[test]
#[ignore = "a tartan's carried thread is in sight still: how it's to be hidden isn't settled"]
fn a_tartan_carries_no_thread_in_sight_over_its_own_rows() {
    let showing = showing(tartans());
    assert!(
        showing.is_empty(),
        "thread carried in sight over rows sewn already, in {} tartans: {}",
        showing.len(),
        showing.join("; ")
    );
}

#[test]
fn every_stripe_of_a_tartan_is_sewn_whole_and_once_whichever_way_round() {
    for (name, design) in tartans() {
        parts_sewn_whole(name, &design);
    }
}

// ---------------------------------------------- What's sewn as it was

/// Shapes that carry no thread in sight as they were sewn before any
/// of this: filled in one part with nothing carried at all, or in
/// several with the thread out of sight between them already.
fn as_they_were() -> Vec<(&'static str, Design)> {
    let filled = |path: Path, stitch: FillStitch| one(path, Stitch::Fill(stitch));
    let shape = || rect(0.0, 0.0, 40.0, 30.0);
    let triangle = Path::polyline(&[pt(0.0, 30.0), pt(20.0, 0.0), pt(40.0, 30.0)], true);
    let mut cap = filled(shape(), fill());
    cap.settings.cap_order = true;
    let all: HashMap<&str, Design> = fills().into_iter().chain(tartans()).collect();
    vec![
        ("plain-rect", filled(shape(), fill())),
        ("plain-rect-30", filled(shape(), at(30.0))),
        ("plain-rect-45", filled(shape(), at(45.0))),
        ("plain-rect-90", filled(shape(), at(90.0))),
        (
            "plain-rect-no-underlay",
            filled(
                shape(),
                FillStitch {
                    underlay: Some(FillUnderlay::NONE),
                    ..fill()
                },
            ),
        ),
        (
            "plain-rect-brick",
            filled(
                shape(),
                FillStitch {
                    pattern: FillPattern::Brick,
                    ..fill()
                },
            ),
        ),
        (
            "plain-rect-feather",
            filled(shape(), FillStitch { feather: 2.0, ..fill() }),
        ),
        ("plain-rect-fade", filled(shape(), FillStitch { fade: 60.0, ..fill() })),
        ("plain-rect-cap", cap),
        ("plain-circle", filled(Path::circle(pt(0.0, 0.0), 15.0), fill())),
        ("plain-circle-45", filled(Path::circle(pt(0.0, 0.0), 15.0), at(45.0))),
        ("plain-triangle", filled(triangle, fill())),
        ("plain-l", filled(l_shape(), fill())),
        ("fill-waist-90", all["fill-waist-90"].clone()),
        ("fill-letter-o", all["fill-letter-o"].clone()),
        ("fill-sieve", all["fill-sieve"].clone()),
        ("fill-hole-auto-satin", all["fill-hole-auto-satin"].clone()),
        ("tartan-one-way", all["tartan-one-way"].clone()),
    ]
}

/// What each of them comes to, and every needle point of it as one
/// number, taken before any of this (on 97439fc).
const WAS: [(&str, Figures, u64); 18] = [
    ("plain-rect", (2159, 1, 5662.24, (-0.20, 29.88)), 0x5988daed783aceb9),
    ("plain-rect-30", (2315, 1, 5791.63, (39.08, -0.10)), 0x5f23fc35fbe6ef0b),
    ("plain-rect-45", (2373, 1, 5817.49, (39.33, -0.14)), 0xe85c94d3102dbe1e),
    ("plain-rect-90", (2245, 1, 5659.20, (39.88, -0.20)), 0x0e3d8031358cc946),
    (
        "plain-rect-no-underlay",
        (1860, 1, 4863.97, (-0.20, 29.88)),
        0x2699c8f56e874916,
    ),
    (
        "plain-rect-brick",
        (2159, 1, 5662.24, (-0.20, 29.88)),
        0x096dbf16a4ecb8cd,
    ),
    (
        "plain-rect-feather",
        (2038, 1, 5353.55, (1.80, 29.88)),
        0x83435cbdb64ff718,
    ),
    (
        "plain-rect-fade",
        (1302, 1, 3420.10, (-0.20, 29.42)),
        0x7fc127599b1aa3ee,
    ),
    ("plain-rect-cap", (2175, 1, 5709.59, (-0.20, 0.12)), 0x648884bee18ffa77),
    ("plain-circle", (1390, 1, 3403.63, (-2.09, -14.88)), 0x5b3113f6a23f554f),
    (
        "plain-circle-45",
        (1389, 1, 3403.78, (9.06, -11.97)),
        0x60fd5a0e96cea475,
    ),
    ("plain-triangle", (1246, 1, 2946.01, (40.12, 29.88)), 0xd1de7a492b50a112),
    ("plain-l", (1620, 1, 3935.33, (-0.20, 0.12)), 0x5120d61d34f4e688),
    ("fill-waist-90", (940, 1, 2031.52, (0.12, -0.20)), 0x62ef4b9f352a0324),
    ("fill-letter-o", (537, 1, 812.57, (-4.55, -22.38)), 0x7a91bf43183573df),
    ("fill-sieve", (15700, 2, 41178.74, (-0.20, 0.12)), 0x001c3b20608ad7a4),
    (
        "fill-hole-auto-satin",
        (2115, 2, 5265.36, (-0.20, 29.88)),
        0x0d3e3daa29720956c,
    ),
    ("tartan-one-way", (1860, 7, 4863.16, (-0.20, 0.12)), 0x70d9f34619dea414),
];

#[test]
fn what_carried_nothing_in_sight_is_sewn_needle_point_for_needle_point_as_it_was() {
    let shapes = as_they_were();
    let mut now: Vec<(&str, Figures, u64)> = Vec::new();
    for (name, design) in &shapes {
        let sewn = plan::plan(design);
        let seen = in_sight(&sewn);
        assert!(seen.most <= HOP, "{name}: {:.1} mm in sight", seen.all);
        now.push((name, figures(&sewn), bits(&sewn)));
    }
    for (name, (points, lengths, thread, (x, y)), bits) in &now {
        println!("    (\"{name}\", ({points}, {lengths}, {thread:.2}, ({x:.2}, {y:.2})), 0x{bits:016x}),");
    }
    assert_eq!(now.len(), WAS.len());
    for ((name, is, bits), (was_name, was, was_bits)) in now.iter().zip(WAS) {
        assert_eq!(*name, was_name);
        let near = |a: f64, b: f64| (a - b).abs() <= 0.02;
        assert!(
            (is.0, is.1) == (was.0, was.1) && near(is.2, was.2) && near(is.3.0, was.3.0) && near(is.3.1, was.3.1),
            "{name}: {is:?}, was {was:?}"
        );
        assert_eq!(*bits, was_bits, "{name}: its needle points aren't where they were");
    }
}

/// A feathered fill with a hole is left as it was, its carried thread
/// in sight as it was too (19.8 mm of it, across the rows above the
/// hole): what's under a feathered fill keeps to the part every one of
/// its rows covers, which the ways found here under rows still to come
/// know nothing of.
#[test]
fn a_feathered_fill_in_several_parts_is_sewn_as_it_was() {
    let design = one(holed(), Stitch::Fill(FillStitch { feather: 2.0, ..fill() }));
    let sewn = plan::plan(&design);
    let (points, lengths, thread, _) = figures(&sewn);
    assert_eq!((points, lengths), (1969, 1));
    assert!((thread - 4876.9).abs() < 0.1, "{thread}");
    assert_eq!(bits(&sewn), FEATHERED, "{:016x}", bits(&sewn));
}

const FEATHERED: u64 = 0x09e9_32fb_e508_4296;

// ------------------------------------------------------------ How long

/// How long some of the shapes take to plan, said one to a line: for
/// running by hand, built for release, before a change to the planner
/// and after it (`cargo test --release -p broidy-engine --test carried
/// how_long -- --ignored --nocapture`). Nothing's asserted here.
/// A line of lettering in fill is very many parts, a few to a letter,
/// and looking for an order of them all took many times as long with
/// each part more: seconds for a line, each time anything in the
/// design was changed (the person's finding of 2026-12-30, with
/// several lines of lettering in a design). A fill in more parts than
/// an order is looked for is sewn as it was before any was.
#[test]
fn a_line_of_lettering_in_fill_is_planned_in_no_time_to_speak_of() {
    let mut fonts = Fonts::new();
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fonts");
    fonts.add(std::fs::read(folder.join("fredoka.ttf")).expect("the repository's fonts"));
    let family = fonts.families().into_iter().next().expect("a family");
    let words = Lettering::new("Feliz Aniversario Maria", &family, 20.0);
    let mut design = Design::new("t");
    design.add(text::object(words, &fonts, RED).expect("the font has the letters"));
    let cloth = design.fabric.preset();
    let sewn = plan::sew(&design.objects[0], None, &cloth, &[]);
    let parts = (sewn.groups.iter())
        .map(|group| group.pieces.iter().filter(|piece| piece.points.len() >= 2).count())
        .max()
        .unwrap_or(0);
    assert!(parts > 40, "a line of very many parts: {parts}");
    let began = std::time::Instant::now();
    let planned = plan::plan(&design);
    let took = began.elapsed();
    assert!(planned.stitch_count() > 1000);
    assert!(took.as_secs_f64() < 5.0, "planned in {took:?}, of {parts} parts");
}

#[test]
#[ignore = "a measurement, run by hand"]
fn how_long_each_takes_to_plan() {
    let timed: Vec<(&str, Design)> = (fills().into_iter().chain(tartans()))
        .filter(|(name, _)| {
            [
                "fill-hole",
                "fill-six-holes",
                "fill-six-holes-30",
                "fill-letters-boa",
                "fill-sieve",
                "fill-sieve-30",
                "tartan",
                "tartan-hole",
                "tartan-three-threads",
            ]
            .contains(name)
        })
        .chain([(
            "plain-rect-100",
            one(rect(0.0, 0.0, 100.0, 100.0), Stitch::Fill(fill())),
        )])
        .collect();
    for (name, design) in timed {
        let times = 5;
        let mut least = f64::INFINITY;
        for _ in 0..times {
            let began = std::time::Instant::now();
            let sewn = plan::plan(&design);
            least = least.min(began.elapsed().as_secs_f64() * 1000.0);
            std::hint::black_box(sewn);
        }
        println!("how long: {name}: {least:.1} ms (the least of {times})");
    }
}

/// A fill whose rows are turned a whole turn more is the same fill,
/// and is sewn the same: the same needle points, to a millionth of a
/// millimetre. (A whole turn more changes nothing but the last digits
/// of the sine and cosine its rows are laid by, as another computer's
/// arithmetic does: which way the carried thread takes between a
/// fill's parts mustn't turn on those, or a design is sewn otherwise
/// on Windows than on a Mac.) Of each of the catalog's designs.
///
/// (One, two and one less: with five more, the label's underlay, whose
/// parts lie as far from one another one way as the other, is sewn in
/// another order, by the order the planner has always taken parts in,
/// the nearest next: that's as it was, and isn't held here.)
#[test]
fn a_fill_turned_a_whole_turn_more_is_sewn_the_same() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../designs");
    let mut fonts = broidy_engine::text::Fonts::new();
    let mut files: Vec<_> = std::fs::read_dir(folder.join("../fonts"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|file| file.extension().is_some_and(|kind| kind == "ttf"))
        .collect();
    files.sort();
    for file in files {
        fonts.add(std::fs::read(&file).unwrap());
    }
    let options = broidy_engine::io::SvgOptions {
        fonts,
        ..broidy_engine::io::SvgOptions::default()
    };
    let mut otherwise = Vec::new();
    for file in [
        "patches/heart-patch.svg",
        "patches/star-badge.svg",
        "patches/hello-label.svg",
        "nature/daisy.svg",
        "nature/sun-and-cloud.svg",
        "nature/butterfly.svg",
        "nature/monstera.svg",
        "animals/cat.svg",
    ] {
        let data = std::fs::read(folder.join(file)).expect("the catalog's designs");
        let design = broidy_engine::io::design_from_svg(&data, file, &options)
            .expect("a design")
            .0;
        let points = |design: &Design| -> Vec<Point> {
            let sewn = plan::plan(design);
            (sewn.blocks.iter())
                .flat_map(|block| &block.runs)
                .flat_map(|run| run.points.iter().copied())
                .collect()
        };
        let as_it_is = points(&design);
        for turns in [1.0, 2.0, -1.0] {
            let mut turned = design.clone();
            for object in &mut turned.objects {
                if let Stitch::Fill(fill) = &mut object.stitch {
                    fill.angle += 360.0 * turns;
                }
            }
            let turned = points(&turned);
            let apart = (as_it_is.iter().zip(&turned))
                .map(|(a, b)| a.distance(*b))
                .fold(0.0, f64::max);
            if as_it_is.len() != turned.len() || apart > 1e-6 {
                otherwise.push(format!(
                    "{file}, {turns} turns more: {} needle points, {} as it is, the furthest apart {apart:.3} mm",
                    turned.len(),
                    as_it_is.len()
                ));
            }
        }
    }
    assert!(
        otherwise.is_empty(),
        "sewn otherwise with its fills a whole turn more:\n{}",
        otherwise.join("\n")
    );
}
