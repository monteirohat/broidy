//! Satin columns that meet, sewn as one walk (see `plan::branch`): from
//! one pass of the walk to the next the needle goes on under satin
//! that's still to be sewn, and the thread isn't cut (since 0.4.1).
//!
//! The planner carries thread from pass to pass over the cloth an
//! object is known to cover. Columns drawn as centerlines have none
//! known, so wherever a pass ended more than a millimetre from where
//! the next began the thread was cut: at the end of a column 4 mm wide,
//! where its underlay ends in the middle and its top begins at the
//! edge, half a width away, though the stitch from one to the other
//! lies under the top's first stitch, as it does in a column sewn by
//! itself.
//!
//! What's measured of a plan here: its cuts; those of them that needn't
//! be (the straight way from where the thread is cut to where it's
//! begun again lies, all of it, from its beginning to its end and to
//! both its sides, under top stitches sewn after); the carried thread
//! in sight, as `start_end.rs` measures it; the thread sewn from place
//! to place that no top stitch covers after; and, a stricter look than
//! those two, how much of the thread sewn from place to place isn't
//! wholly under top stitches sewn after, thread having a width
//! (`carried_showing`). A way of one stitch from a top needle point to
//! a top needle point is in a plan as a top stitch, which no measure by
//! layers tells from the satin's own: those are looked for by where the
//! thread was cut (`joined`).

use broidy_engine::geom::{Path, Point, Rect, polyline, pt};
use broidy_engine::model::{
    Color, Design, Lettering, Object, SatinCorners, SatinPattern, SatinStitch, SatinStyle, SatinUnderlay, Stitch,
};
use broidy_engine::plan::{self, StitchPlan};
use broidy_engine::stitch::Layer;
use broidy_engine::text::{self, Fonts};

const RED: Color = Color::rgb(200, 30, 30);
/// How near a top stitch a place is under it, mm.
const UNDER: f64 = 0.3;

/// One stitch of a plan: from one needle point to the next within a
/// length of thread, the layer of each, and which length of thread.
#[derive(Clone, Copy, Debug)]
struct Sewn {
    from: Point,
    to: Point,
    layers: (Layer, Layer),
    run: usize,
}

impl Sewn {
    fn length(&self) -> f64 {
        self.from.distance(self.to)
    }

    fn top(&self) -> bool {
        self.layers == (Layer::Top, Layer::Top)
    }

    /// The middles of the parts it's looked at in, a quarter of a
    /// millimetre long or less, and how long each is.
    fn parts(&self) -> (Vec<Point>, f64) {
        let steps = (self.length() / 0.25).ceil().max(1.0) as usize;
        let at = (0..steps)
            .map(|k| self.from.lerp(self.to, (k as f64 + 0.5) / steps as f64))
            .collect();
        (at, self.length() / steps as f64)
    }
}

fn stitches(sewn: &StitchPlan) -> Vec<Sewn> {
    let mut all = Vec::new();
    for (k, run) in sewn.runs().enumerate() {
        let layer = |i: usize| run.span_at(i).map_or(Layer::Top, |span| span.layer);
        for i in 1..run.points.len() {
            all.push(Sewn {
                from: run.points[i - 1],
                to: run.points[i],
                layers: (layer(i - 1), layer(i)),
                run: k,
            });
        }
    }
    all
}

/// Whether a place is on, or under, one of the top stitches among
/// `some`.
fn on_top(at: Point, some: &[Sewn]) -> bool {
    (some.iter())
        .filter(|stitch| stitch.top())
        .any(|stitch| polyline::nearest(&[stitch.from, stitch.to], at).is_some_and(|near| near.distance < UNDER))
}

/// How many times the thread is cut, or carried loose, in a plan.
fn cuts(sewn: &StitchPlan) -> usize {
    sewn.runs().count().saturating_sub(1)
}

/// Half the width thread is taken to have, mm, where it's asked whether
/// thread shows beside the stitch over it.
const HALF_THREAD: f64 = 0.2;

/// How much of a stitch isn't wholly under `some`'s top stitches, mm:
/// the parts of it, a quarter of a millimetre long or less, that have
/// at either end or in the middle, 0.15 mm to one side or the other, no
/// top stitch within half a thread's width. Thread has a width, and
/// what lies along the edge of the satin over it, half under it and
/// half out, shows; and it's looked at from its very beginning, where
/// the needle comes up beside the satin that's to cover the rest.
fn beside(stitch: &Sewn, some: &[Sewn]) -> f64 {
    if stitch.length() < 1e-9 {
        return 0.0;
    }
    let across = pt(
        -(stitch.to.y - stitch.from.y) / stitch.length(),
        (stitch.to.x - stitch.from.x) / stitch.length(),
    );
    let covered = |at: Point| {
        (some.iter()).filter(|other| other.top()).any(|other| {
            polyline::nearest(&[other.from, other.to], at).is_some_and(|near| near.distance <= HALF_THREAD)
        })
    };
    let parts = (stitch.length() / 0.25).ceil().max(1.0) as usize;
    let under: Vec<bool> = (0..=2 * parts)
        .map(|k| {
            let at = stitch.from.lerp(stitch.to, k as f64 / (2 * parts) as f64);
            [-0.15, 0.15]
                .into_iter()
                .all(|side| covered(pt(at.x + across.x * side, at.y + across.y * side)))
        })
        .collect();
    let out = (0..parts)
        .filter(|k| !under[2 * k..=2 * k + 2].iter().all(|is| *is))
        .count();
    out as f64 * stitch.length() / parts as f64
}

/// The cuts of a plan that needn't be: those where the straight way
/// from where the thread is cut to where it's begun again lies, all of
/// it and to both its sides, under top stitches sewn after the cut. And
/// the longest of those ways, mm.
fn needless(sewn: &StitchPlan) -> (usize, f64) {
    let thread = stitches(sewn);
    let runs: Vec<&plan::Run> = sewn.runs().collect();
    let (mut count, mut longest) = (0, 0.0_f64);
    for k in 1..runs.len() {
        let (Some(&from), Some(&to)) = (runs[k - 1].points.last(), runs[k].points.first()) else {
            continue;
        };
        let later: Vec<Sewn> = thread.iter().filter(|stitch| stitch.run >= k).copied().collect();
        let way = Sewn {
            from,
            to,
            layers: (Layer::Travel, Layer::Travel),
            run: k,
        };
        if way.parts().0.into_iter().all(|at| on_top(at, &later)) && beside(&way, &later) == 0.0 {
            count += 1;
            longest = longest.max(way.length());
        }
    }
    (count, longest)
}

/// How much thread that isn't the top's a plan leaves in sight, mm:
/// what lies on top stitches sewn before it with none sewn over it
/// after.
fn carried_in_sight(sewn: &StitchPlan) -> f64 {
    let thread = stitches(sewn);
    let mut seen = 0.0;
    for (k, stitch) in thread.iter().enumerate() {
        if stitch.top() {
            continue;
        }
        let (parts, length) = stitch.parts();
        for at in parts {
            if on_top(at, &thread[..k]) && !on_top(at, &thread[k + 1..]) {
                seen += length;
            }
        }
    }
    seen
}

/// Whether a stitch is one sewn to get from one place to another, and
/// neither underlay nor top: an end of it a needle point of the way
/// (`Layer::Travel`), or its two ends in different layers.
fn carried(stitch: &Sewn) -> bool {
    stitch.layers.0 == Layer::Travel || stitch.layers.1 == Layer::Travel || stitch.layers.0 != stitch.layers.1
}

/// How much of the thread sewn to get from one place to another has no
/// top stitch sewn over it after, mm: on the bare cloth, or on what's
/// sewn.
fn carried_uncovered(sewn: &StitchPlan) -> f64 {
    let thread = stitches(sewn);
    let mut seen = 0.0;
    for (k, stitch) in thread.iter().enumerate() {
        if !carried(stitch) {
            continue;
        }
        let (parts, length) = stitch.parts();
        for at in parts {
            if !on_top(at, &thread[k + 1..]) {
                seen += length;
            }
        }
    }
    seen
}

/// How much of the thread sewn to get from one place to another shows
/// beside the top stitches sewn over it after, mm (see `beside`): a
/// stricter look than `carried_uncovered`'s, which takes thread to be
/// under a stitch that lies 0.3 mm to one side of it.
fn carried_showing(sewn: &StitchPlan) -> f64 {
    let thread = stitches(sewn);
    (thread.iter().enumerate())
        .filter(|(_, stitch)| carried(stitch))
        .map(|(k, stitch)| beside(stitch, &thread[k + 1..]))
        .fold(0.0, |all, more| all + more)
}

/// A number made of numbers, the same for the same ones in the same
/// order.
fn hashed(all: impl Iterator<Item = u64>) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for bits in all {
        for byte in bits.to_le_bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

/// Every needle point of a plan, bit for bit, as one number: for
/// telling on one computer whether a plan is the same before and after
/// a change (printed, and not asserted: a curve's last bits may differ
/// from one system to another).
fn bits(sewn: &StitchPlan) -> u64 {
    hashed(sewn.runs().flat_map(|run| {
        std::iter::once(run.points.len() as u64)
            .chain(run.points.iter().flat_map(|at| [at.x.to_bits(), at.y.to_bits()]))
    }))
}

/// The same of a plan's needle points without those of the ways from
/// place to place, as if it were one length of thread: the same for two
/// plans that differ only in where the thread is cut and in the
/// stitches that join what was cut.
fn bits_but_ways(sewn: &StitchPlan) -> u64 {
    hashed(
        (sewn.steps())
            .filter(|step| step.layer != Layer::Travel)
            .flat_map(|step| [step.point.x.to_bits(), step.point.y.to_bits()]),
    )
}

/// The top stitches of a plan, as one number: each as the bits of its
/// two ends, in the order they're sewn.
fn bits_of_top(sewn: &StitchPlan) -> u64 {
    hashed((stitches(sewn).into_iter()).filter(Sewn::top).flat_map(|stitch| {
        [
            stitch.from.x.to_bits(),
            stitch.from.y.to_bits(),
            stitch.to.x.to_bits(),
            stitch.to.y.to_bits(),
        ]
    }))
}

/// What a plan comes to: its needle points, its lengths of thread, how
/// much thread, mm, how many top stitches and how much thread in them.
type Figures = (usize, usize, f64, usize, f64);

fn figures(sewn: &StitchPlan) -> Figures {
    let top: Vec<Sewn> = stitches(sewn).into_iter().filter(Sewn::top).collect();
    (
        sewn.stitch_count(),
        sewn.runs().count(),
        sewn.runs().map(|run| run.length()).sum::<f64>(),
        top.len(),
        top.iter().map(Sewn::length).sum::<f64>(),
    )
}

/// Lines drawn, each from point to point, as one path.
fn lines(all: &[&[(f64, f64)]]) -> Path {
    let mut path = Path::default();
    for line in all {
        let points: Vec<Point> = line.iter().map(|(x, y)| pt(*x, *y)).collect();
        path.subpaths.extend(Path::polyline(&points, false).subpaths);
    }
    path
}

fn column(width: f64) -> SatinStitch {
    SatinStitch::of_width(width)
}

fn one(path: Path, satin: SatinStitch) -> Design {
    let mut design = Design::new("t");
    design.add(Object::new(path, Stitch::Satin(satin), RED));
    design
}

/// Columns that meet, drawn as centerlines, and some that don't: each
/// by its name. `half`: half the columns' width, for the junction where
/// a column ends at another's side and not on its middle.
fn junctions(half: f64) -> Vec<(&'static str, Path)> {
    vec![
        ("T", lines(&[&[(0.0, 0.0), (40.0, 0.0)], &[(20.0, 0.0), (20.0, 30.0)]])),
        (
            "T, the stem drawn first",
            lines(&[&[(20.0, 0.0), (20.0, 30.0)], &[(0.0, 0.0), (40.0, 0.0)]]),
        ),
        (
            "T, the stem ending at the bar's side",
            lines(&[&[(0.0, 0.0), (40.0, 0.0)], &[(20.0, half), (20.0, 30.0)]]),
        ),
        (
            "T, the stem at a slant",
            lines(&[&[(0.0, 0.0), (40.0, 0.0)], &[(20.0, 0.0), (35.0, 26.0)]]),
        ),
        (
            "cross, a line and two arms",
            lines(&[
                &[(0.0, 15.0), (40.0, 15.0)],
                &[(20.0, 0.0), (20.0, 15.0)],
                &[(20.0, 15.0), (20.0, 30.0)],
            ]),
        ),
        (
            "Y, three at one place",
            lines(&[
                &[(20.0, 15.0), (0.0, 0.0)],
                &[(20.0, 15.0), (40.0, 0.0)],
                &[(20.0, 15.0), (20.0, 40.0)],
            ]),
        ),
        (
            "star, five at one place",
            lines(&[
                &[(20.0, 20.0), (20.0, 0.0)],
                &[(20.0, 20.0), (39.0, 13.8)],
                &[(20.0, 20.0), (31.8, 36.2)],
                &[(20.0, 20.0), (8.2, 36.2)],
                &[(20.0, 20.0), (1.0, 13.8)],
            ]),
        ),
        (
            "H",
            lines(&[
                &[(0.0, 0.0), (0.0, 30.0)],
                &[(20.0, 0.0), (20.0, 30.0)],
                &[(0.0, 15.0), (20.0, 15.0)],
            ]),
        ),
        (
            "E",
            lines(&[
                &[(0.0, 0.0), (0.0, 30.0)],
                &[(0.0, 0.0), (16.0, 0.0)],
                &[(0.0, 15.0), (12.0, 15.0)],
                &[(0.0, 30.0), (16.0, 30.0)],
            ]),
        ),
        (
            "comb",
            lines(&[
                &[(0.0, 0.0), (40.0, 0.0)],
                &[(8.0, 0.0), (8.0, 20.0)],
                &[(20.0, 0.0), (20.0, 20.0)],
                &[(32.0, 0.0), (32.0, 20.0)],
            ]),
        ),
        // Columns that don't branch, which aren't a walk.
        (
            "L, two lines",
            lines(&[&[(0.0, 0.0), (0.0, 30.0)], &[(0.0, 30.0), (25.0, 30.0)]]),
        ),
        ("L, one line", lines(&[&[(0.0, 0.0), (0.0, 30.0), (25.0, 30.0)]])),
        (
            "cross, two lines",
            lines(&[&[(0.0, 15.0), (40.0, 15.0)], &[(20.0, 0.0), (20.0, 30.0)]]),
        ),
        ("a line by itself", lines(&[&[(0.0, 0.0), (40.0, 0.0)]])),
        (
            "two lines apart",
            lines(&[&[(0.0, 0.0), (40.0, 0.0)], &[(0.0, 12.0), (40.0, 12.0)]]),
        ),
    ]
}

/// How many of [`junctions`] branch, and are sewn as one walk: the
/// first of them.
const BRANCH: usize = 10;

fn junction(name: &str, half: f64) -> Path {
    let found = junctions(half).into_iter().find(|(known, _)| *known == name);
    found.expect("a junction of that name").1
}

/// The underlays a column can have, by name: left to the engine, none,
/// and each of the three alone and together.
fn underlays() -> Vec<(&'static str, Option<SatinUnderlay>)> {
    let of = |center, edge, zigzag| Some(SatinUnderlay { center, edge, zigzag });
    vec![
        ("as the engine sets it", None),
        ("none", of(false, false, false)),
        ("center", of(true, false, false)),
        ("edge", of(false, true, false)),
        ("zigzag", of(false, false, true)),
        ("edge and zigzag", of(false, true, true)),
        ("center and edge", of(true, true, false)),
        ("center and zigzag", of(true, false, true)),
        ("all three", of(true, true, true)),
    ]
}

/// The ways a column is sewn other than plain satin straight across,
/// and plain satin first.
fn styles() -> Vec<(&'static str, SatinStitch)> {
    vec![
        ("plain", column(4.0)),
        (
            "mitred",
            SatinStitch {
                corners: SatinCorners::Mitred,
                ..column(4.0)
            },
        ),
        (
            "split",
            SatinStitch {
                split: Some(3.0),
                ..column(8.0)
            },
        ),
        (
            "open, a stitch every millimetre",
            SatinStitch {
                spacing: Some(1.0),
                ..column(4.0)
            },
        ),
        // Those made whole, which are no walk.
        (
            "zigzag",
            SatinStitch {
                style: SatinStyle::Zigzag,
                ..column(4.0)
            },
        ),
        (
            "S stitch",
            SatinStitch {
                style: SatinStyle::SStitch,
                ..column(6.0)
            },
        ),
        (
            "with a figure",
            SatinStitch {
                pattern: Some(SatinPattern::Wave),
                ..column(6.0)
            },
        ),
        (
            "leaning",
            SatinStitch {
                lean: 20.0,
                ..column(4.0)
            },
        ),
        (
            "two threads",
            SatinStitch {
                colors: vec![Color::rgb(30, 60, 200)],
                ..column(6.0)
            },
        ),
    ]
}

fn fonts() -> Fonts {
    let mut fonts = Fonts::new();
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fonts");
    for name in [
        "graduate",
        "bebas-neue",
        "fredoka",
        "relief-singleline",
        "hershey-sans",
        "ems-readability",
    ] {
        fonts.add(std::fs::read(folder.join(format!("{name}.ttf"))).expect("the repository's fonts"));
    }
    fonts
}

/// Words set in a font at a size and sewn in satin: found in the
/// letters' shapes (`width` none: divided at their corners, as the app
/// sews lettering in satin) or along a single-line font's lines, so
/// wide.
fn lettered(fonts: &Fonts, words: &str, font: &str, size: f64, width: Option<f64>) -> Design {
    let mut letters = text::object(Lettering::new(words, font, size), fonts, RED).expect("the font has the letters");
    letters.stitch = Stitch::Satin(match width {
        Some(width) => column(width),
        None => SatinStitch {
            corners: SatinCorners::Divided,
            ..SatinStitch::auto()
        },
    });
    let mut design = Design::new("t");
    design.add(letters);
    design
}

/// The fonts lettering is measured in: three of shapes, and three of
/// single lines, each at the width the app first sews them in satin
/// (1 mm) and wider.
const FONTS: [(&str, Option<f64>); 9] = [
    ("Graduate", None),
    ("Bebas Neue", None),
    ("Fredoka", None),
    ("Relief SingleLine", Some(1.0)),
    ("Relief SingleLine", Some(2.0)),
    ("Relief SingleLine", Some(3.0)),
    ("Hershey Sans", Some(1.0)),
    ("Hershey Sans", Some(3.0)),
    ("EMS Readability", Some(3.0)),
];
const SIZES: [f64; 3] = [12.0, 20.0, 30.0];
const LINES: [&str; 3] = ["THE QUICK BROWN FOX JUMP", "Hamburgefontsiv", "FETCH THE KILT"];

fn alphabet() -> Vec<String> {
    ('A'..='Z')
        .chain('a'..='z')
        .chain('0'..='9')
        .map(String::from)
        .collect()
}

/// What's counted of a plan: its cuts, those of them that needn't be
/// and the longest way one of those would take, the carried thread in
/// sight, the carried thread nothing is sewn over, and its figures.
struct Counted {
    cuts: usize,
    needless: usize,
    longest: f64,
    in_sight: f64,
    uncovered: f64,
    showing: f64,
    figures: Figures,
    bits: [u64; 3],
}

fn counted(design: &Design) -> Counted {
    let sewn = plan::plan(design);
    let (needless, longest) = needless(&sewn);
    Counted {
        cuts: cuts(&sewn),
        needless,
        longest,
        in_sight: carried_in_sight(&sewn),
        uncovered: carried_uncovered(&sewn),
        showing: carried_showing(&sewn),
        figures: figures(&sewn),
        bits: [bits(&sewn), bits_but_ways(&sewn), bits_of_top(&sewn)],
    }
}

impl std::fmt::Display for Counted {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "{} cuts, {} needless (longest {:.2}), {:.1} mm in sight, {:.1} mm carried uncovered, {} points, {:.2} mm showing",
            self.cuts, self.needless, self.longest, self.in_sight, self.uncovered, self.figures.0, self.showing
        )
    }
}

/// Every design the table is of, by its name.
fn every_case() -> Vec<(String, Design)> {
    let mut all: Vec<(String, Design)> = Vec::new();
    for width in [1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0] {
        for (name, path) in junctions(width / 2.0) {
            all.push((format!("junction | {width} mm | {name}"), one(path, column(width))));
        }
    }
    for width in [2.0, 3.0, 4.0, 6.0, 8.0] {
        for (name, underlay) in underlays() {
            for junction in ["T", "T, the stem ending at the bar's side", "E"] {
                let satin = SatinStitch {
                    underlay,
                    ..column(width)
                };
                all.push((
                    format!("underlay | {width} mm | {name} | {junction}"),
                    one(self::junction(junction, width / 2.0), satin),
                ));
            }
        }
    }
    for (style, satin) in styles() {
        for (name, path) in junctions(satin.width / 2.0) {
            all.push((format!("style | {style} | {name}"), one(path, satin.clone())));
        }
    }
    let fonts = fonts();
    for (font, width) in FONTS {
        for size in SIZES {
            for letter in alphabet() {
                all.push((
                    format!("letter | {font} {width:?} at {size} | {letter}"),
                    lettered(&fonts, &letter, font, size, width),
                ));
            }
        }
        for words in LINES {
            all.push((
                format!("line | {font} {width:?} at 20 | {words}"),
                lettered(&fonts, words, font, 20.0, width),
            ));
        }
    }
    // The repository's designs and ready shapes, as their files are
    // opened.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut every_font = Fonts::new();
    every_font.add_folder(root.join("fonts"));
    for kept in ["designs", "shapes"] {
        let mut files: Vec<std::path::PathBuf> = Vec::new();
        for folder in std::fs::read_dir(root.join(kept))
            .expect("the repository's folder")
            .flatten()
        {
            let Ok(inside) = std::fs::read_dir(folder.path()) else {
                continue;
            };
            files.extend(inside.flatten().map(|file| file.path()));
        }
        files.retain(|file| file.extension().is_some_and(|kind| kind == "svg"));
        files.sort();
        for file in files {
            let name = file.file_stem().unwrap().to_string_lossy().to_string();
            let options = broidy_engine::io::SvgOptions {
                fonts: every_font.clone(),
                ..Default::default()
            };
            let data = std::fs::read(&file).expect("the file read");
            if let Ok((design, _)) = broidy_engine::io::design_from_svg(&data, &name, &options) {
                all.push((format!("file | {kept} | {name}"), design));
            }
        }
    }
    all
}

/// The table of what's counted, printed: every junction at every
/// width, under every underlay and in every style, and lettering, a
/// letter at a time and a line at a time; each with its plan's needle
/// points as a number, to tell on one computer which plans a change
/// moved. (Run alone with `--ignored --nocapture`: it asserts nothing.)
#[test]
#[ignore = "a table to read, which asserts nothing"]
fn the_table() {
    let mut letters: Vec<(String, [f64; 4], Vec<String>)> = Vec::new();
    for (name, design) in every_case() {
        let is = counted(&design);
        let (points, lengths, thread, top, top_thread) = is.figures;
        println!(
            "{name} | {is} | {points} {lengths} {thread:.2} {top} {top_thread:.2} | {:016x} {:016x} {:016x}",
            is.bits[0], is.bits[1], is.bits[2]
        );
        if let Some(rest) = name.strip_prefix("letter | ") {
            let (set, letter) = rest.split_once(" | ").unwrap();
            if letters.last().is_none_or(|(known, ..)| known != set) {
                letters.push((set.to_string(), [0.0; 4], Vec::new()));
            }
            let (_, sums, said) = letters.last_mut().unwrap();
            for (sum, more) in sums
                .iter_mut()
                .zip([is.cuts as f64, is.needless as f64, is.in_sight, is.uncovered])
            {
                *sum += more;
            }
            if is.cuts > 0 {
                said.push(format!("{letter} {}/{}", is.needless, is.cuts));
            }
        }
    }
    for (set, [cuts, needless, in_sight, uncovered], said) in letters {
        println!(
            "letters | {set} | {cuts} cuts in 62 letters, {needless} needless, {in_sight:.1} mm in sight, {uncovered:.1} mm carried uncovered | {}",
            said.join(", ")
        );
    }
}

// ------------------------------------------------------------ The fault

#[test]
fn a_t_of_two_columns_is_one_length_of_thread() {
    // Two lines 4 mm wide in satin, one object: a bar, and a stem from
    // the middle of it, with no Start or End Point. It was three
    // lengths of thread, cut where the stem's underlay ends in the
    // middle of its far end, 2.15 mm from where its top begins at the
    // edge, and again at the end of the bar.
    let design = one(junction("T", 2.0), column(4.0));
    let sewn = plan::plan(&design);
    let (needless, longest) = needless(&sewn);
    assert_eq!(
        (cuts(&sewn), needless),
        (0, 0),
        "cut, and of those needlessly (the longest way {longest:.2} mm)"
    );
    // The same stitches as when it was cut: as many needle points (the
    // two ways are a stitch each, from the underlay's last needle point
    // to the top's first), and the top it had, 355 stitches and
    // 1525.98 mm of thread.
    let (points, lengths, thread, top, top_thread) = figures(&sewn);
    assert_eq!((points, lengths, top), (386, 1, 355));
    assert!((top_thread - 1525.98).abs() < 0.02, "{top_thread}");
    // (The thread: what it was, 1595.98 mm, and the two ways, 2.15 mm
    // each.)
    assert!((thread - 1600.28).abs() < 0.02, "{thread}");
    // Nothing of what joins them in sight, nor on the bare cloth, nor
    // showing beside the stitches over it.
    assert!(carried_in_sight(&sewn) < 0.05, "{}", carried_in_sight(&sewn));
    assert!(carried_uncovered(&sewn) < 0.05, "{}", carried_uncovered(&sewn));
    assert_eq!(carried_showing(&sewn), 0.0);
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

#[test]
fn columns_that_branch_have_no_cut_that_neednt_be() {
    // Every junction that's a walk, at every width a millimetre's reach
    // doesn't join by itself: no cut left where the way straight on is
    // under satin still to come, none of the thread that joins the
    // passes in sight, and none of it with nothing sewn over it.
    let mut cases: Vec<(String, Design)> = Vec::new();
    for width in [2.0, 3.0, 4.0, 5.0, 6.0, 8.0] {
        for (name, path) in junctions(width / 2.0).into_iter().take(BRANCH) {
            cases.push((format!("{name}, {width} mm"), one(path, column(width))));
        }
        for (underlay, set) in underlays() {
            let satin = SatinStitch {
                underlay: set,
                ..column(width)
            };
            for name in ["T", "T, the stem ending at the bar's side", "E"] {
                cases.push((
                    format!("{name}, {width} mm, underlay {underlay}"),
                    one(junction(name, width / 2.0), satin.clone()),
                ));
            }
        }
    }
    for (style, satin) in styles().into_iter().take(4) {
        for (name, path) in junctions(satin.width / 2.0).into_iter().take(BRANCH) {
            cases.push((format!("{name}, {style}"), one(path, satin.clone())));
        }
    }
    every(cases, |(said, design)| {
        let is = counted(&design);
        assert_eq!(
            is.needless, 0,
            "{said}: {} cuts, {} of them needless",
            is.cuts, is.needless
        );
        // (No more than there was when they were cut, every one of them
        // the same before and after: the most with nothing over it
        // 0.61 mm, where a T's stem 5 mm wide is drawn before its bar,
        // and the most in sight 1.20 mm, of a star whose satin is open,
        // a stitch every millimetre, which shows what's under it.)
        assert!(is.uncovered < 0.7, "{said}: {:.2} mm carried uncovered", is.uncovered);
        assert!(is.in_sight < 1.3, "{said}: {:.2} mm carried in sight", is.in_sight);
    });
}

#[test]
fn columns_that_meet_end_to_end_are_sewn_on_to_within_a_stitchs_reach() {
    // Columns that don't branch aren't a walk: each is sewn by itself,
    // one after another. Where the one before ends at the side of the
    // next one's end, half a width from where its underlay begins in
    // the middle, the thread was cut; it's sewn on now, under the next
    // one's own top.
    let fonts = fonts();
    // A capital D in a font of single lines, 3 mm wide: its stem and
    // its bow, two lines that meet at both ends. One cut before.
    let letter = plan::plan(&lettered(&fonts, "D", "Hershey Sans", 30.0, Some(3.0)));
    assert_eq!((cuts(&letter), needless(&letter).0), (0, 0), "a D");
    assert!(carried_in_sight(&letter) < 0.05 && carried_uncovered(&letter) < 0.05);
    assert_eq!(carried_showing(&letter), 0.0);
    // Not where the way would lie along the edge of the top to come,
    // half of the thread out from under it: three columns that lean,
    // from one place (no walk, their stitches not being straight
    // across), are cut twice as they were, each way 2.28 mm along the
    // slant of the next one's first stitch and a little off it.
    let leaning = SatinStitch {
        lean: 20.0,
        ..column(4.0)
    };
    let three = plan::plan(&one(junction("Y, three at one place", 2.0), leaning.clone()));
    assert_eq!((cuts(&three), needless(&three).0), (2, 0), "three that lean");
    // Nor further than a stitch of the column's top is long: a stem
    // sewn first leaves the needle in the middle of the bar, 17.85 mm
    // from where the bar begins, and though all that way is under the
    // bar's top to come, it's cut as it was.
    let far = plan::plan(&one(junction("T, the stem drawn first", 2.0), leaning));
    assert_eq!(cuts(&far), 1, "a bar begun 17.85 mm from where the stem ends");
    // And not under a zigzag, which hides nothing: a line and two arms
    // in zigzag are cut twice, as they were, though one of the two ways
    // is 2.15 mm long and under the zigzag to come.
    let zigzag = SatinStitch {
        style: SatinStyle::Zigzag,
        ..column(4.0)
    };
    let open = plan::plan(&one(junction("cross, a line and two arms", 2.0), zigzag));
    assert_eq!(cuts(&open), 2, "a zigzag");
}

#[test]
fn lettering_in_single_lines_sewn_in_wide_satin_is_cut_between_its_letters() {
    // Lettering in a font of single lines is sewn in satin 1 mm wide at
    // first, which a millimetre's reach joins by itself; made wider, its
    // letters are columns that meet with no cloth known, and were cut
    // at nearly every junction. "FETCH THE KILT" at 20 mm, 3 mm wide:
    // 29 cuts in Relief SingleLine and 32 in Hershey Sans, of which 11
    // are from letter to letter; now those 11 and one more, the K's,
    // whose arms are a line that only crosses the end of its stem.
    let fonts = fonts();
    for font in ["Relief SingleLine", "Hershey Sans"] {
        let is = counted(&lettered(&fonts, LINES[2], font, 20.0, Some(3.0)));
        assert_eq!((is.cuts, is.needless), (12, 0), "{font}: {is}");
        assert!(is.in_sight < 0.05 && is.uncovered < 0.05, "{font}: {is}");
    }
    // Every letter and figure by itself, 62 of them, in Relief
    // SingleLine at 20 mm, 3 mm wide: 81 cuts before, in 29 of them
    // (the g five, the A, H, b, d, i, m, p and q four each), now 8, one
    // each in A, B, K, X, j, k, x and 3, none of which is a way under
    // satin still to come.
    let mut all = (0, 0);
    for letter in alphabet() {
        let is = counted(&lettered(&fonts, &letter, "Relief SingleLine", 20.0, Some(3.0)));
        all = (all.0 + is.cuts, all.1 + is.needless);
    }
    assert_eq!(all, (8, 0));
}

// ------------------------------------------------------ What's as it was

/// Plans the change leaves as they were, each with what it came to on
/// the commit before (a759752): its needle points, its lengths of
/// thread, its thread, mm, its top stitches and the thread in them.
fn unmoved(fonts: &Fonts) -> Vec<(&'static str, Design, Figures)> {
    let made = |name: &str, satin: SatinStitch| one(junction(name, satin.width / 2.0), satin);
    let style = |k: usize| styles()[k].1.clone();
    vec![
        // A column by itself, and columns that don't meet.
        (
            "a line by itself",
            made("a line by itself", column(4.0)),
            (220, 1, 911.68, 202, 869.53),
        ),
        (
            "two lines apart",
            made("two lines apart", column(4.0)),
            (440, 2, 1823.36, 404, 1739.06),
        ),
        // Columns that meet and were joined already, or are still cut.
        ("a T 1 mm wide", made("T", column(1.0)), (319, 1, 435.81, 300, 394.40)),
        (
            "an L, one line",
            made("L, one line", column(4.0)),
            (389, 1, 1556.21, 297, 1293.08),
        ),
        (
            "an L, two lines",
            made("L, two lines", column(4.0)),
            (305, 2, 1260.28, 279, 1200.98),
        ),
        (
            "a cross, two lines",
            made("cross, two lines", column(4.0)),
            (386, 2, 1598.13, 354, 1523.83),
        ),
        // A T in the satins that are made whole.
        ("a T in zigzag", made("T", style(4)), (153, 2, 599.45, 121, 525.15)),
        (
            "a T in S stitch",
            made("T", style(5)),
            (1230, 2, 2791.04, 1119, 2369.71),
        ),
        (
            "a T with a figure",
            made("T", style(6)),
            (857, 2, 2772.28, 746, 2350.95),
        ),
        ("a T that leans", made("T", style(7)), (386, 2, 1686.61, 354, 1612.05)),
        (
            "a T in two threads",
            made("T", style(8)),
            (772, 4, 2487.24, 708, 2340.64),
        ),
        // Lettering: a letter with no junction, a letter found in its
        // shape, and lines of it.
        (
            "an O in single lines, 3 mm wide",
            lettered(fonts, "O", "Relief SingleLine", 20.0, Some(3.0)),
            (263, 1, 826.05, 241, 785.99),
        ),
        (
            "an H in shapes",
            lettered(fonts, "H", "Graduate", 20.0, None),
            (335, 1, 639.91, 300, 578.92),
        ),
        (
            "a line in shapes",
            lettered(fonts, LINES[2], "Graduate", 20.0, None),
            (3057, 12, 5866.92, 2658, 5193.99),
        ),
        (
            "a line in single lines, 1 mm wide",
            lettered(fonts, LINES[2], "Relief SingleLine", 20.0, Some(1.0)),
            (1619, 13, 2159.96, 1506, 1971.31),
        ),
    ]
}

#[test]
fn what_had_no_such_cut_is_sewn_as_it_was() {
    let fonts = fonts();
    every(unmoved(&fonts), |(name, design, was)| {
        let sewn = plan::plan(&design);
        let is = figures(&sewn);
        println!("bits: {name}: {:016x}", bits(&sewn));
        assert_eq!((is.0, is.1, is.3), (was.0, was.1, was.3), "{name}: {is:?}, was {was:?}");
        assert!(
            (is.2 - was.2).abs() <= 0.02 && (is.4 - was.4).abs() <= 0.02,
            "{name}: {is:?}, was {was:?}"
        );
    });
}

#[test]
fn what_was_cut_keeps_its_stitches_and_gains_the_ways_between() {
    // What each came to on the commit before (a759752), and now: as
    // many needle points where every way is one stitch (3 mm or less),
    // the thread longer by the ways, and the top the same but for a
    // stitch from one top's last needle point to the next one's first
    // where a pass with no underlay follows another (counted with the
    // top, its two ends being the top's: the T in a font of single
    // lines has one, 1.74 mm long, under the bar still to come).
    let fonts = fonts();
    let cases: Vec<(&str, Design, Figures, Figures)> = vec![
        (
            "a T 4 mm wide",
            one(junction("T", 2.0), column(4.0)),
            (386, 3, 1595.98, 355, 1525.98),
            (386, 1, 1600.28, 355, 1525.98),
        ),
        // (One of its four cuts kept: see
        // `the_stitches_that_join_what_was_cut_lie_under_satin_sewn_after`.)
        (
            "an H 4 mm wide",
            one(junction("H", 2.0), column(4.0)),
            (448, 5, 1839.05, 411, 1758.95),
            (448, 2, 1845.50, 411, 1758.95),
        ),
        (
            "a T in single lines, 3 mm wide",
            lettered(&fonts, "T", "Relief SingleLine", 20.0, Some(3.0)),
            (131, 4, 405.67, 117, 383.37),
            (131, 1, 410.71, 118, 385.11),
        ),
        (
            "a line in single lines, 3 mm wide",
            lettered(&fonts, LINES[2], "Relief SingleLine", 20.0, Some(3.0)),
            (2125, 30, 6658.48, 1881, 6215.47),
            (2125, 13, 6686.53, 1882, 6217.12),
        ),
    ];
    every(cases, |(name, design, was, now)| {
        let sewn = plan::plan(&design);
        let is = figures(&sewn);
        println!("bits: {name}: {:016x}", bits(&sewn));
        assert_eq!((is.0, is.1, is.3), (now.0, now.1, now.3), "{name}: {is:?}, was {was:?}");
        assert!(
            (is.2 - now.2).abs() <= 0.02 && (is.4 - now.4).abs() <= 0.02,
            "{name}: {is:?}, was {was:?}"
        );
    });
}

/// The stitches of a plan that go from one place to another (each said
/// to a thousandth of a millimetre), with only needle points of the way
/// between the two: the first of them and the last, or None where the
/// thread doesn't go from the one to the other.
fn joined(thread: &[Sewn], from: (f64, f64), to: (f64, f64)) -> Option<(usize, usize)> {
    let at = |place: Point, (x, y): (f64, f64)| place.distance(pt(x, y)) < 0.002;
    (0..thread.len()).find_map(|i| {
        if !at(thread[i].from, from) {
            return None;
        }
        (i..thread.len())
            .take_while(|j| *j == i || thread[*j].layers.0 == Layer::Travel)
            .find(|j| at(thread[*j].to, to) && thread[*j].run == thread[i].run)
            .map(|j| (i, j))
    })
}

/// From where the thread was cut to where it was begun again.
type Cut = ((f64, f64), (f64, f64));

#[test]
fn the_stitches_that_join_what_was_cut_lie_under_satin_sewn_after() {
    // Where each of these was cut before (on a759752): from where the
    // thread ended to where it was begun again. The thread goes
    // straight from the one to the other now, and every bit of it, with
    // its two sides, is under a top stitch sewn after: also where it's
    // one stitch from a top's last needle point to the next top's
    // first, which the layers of a plan can't tell from a stitch of the
    // top (the T's in single lines, from its stem to its bar).
    let fonts = fonts();
    let cases: Vec<(&str, Design, Vec<Cut>, Vec<Cut>)> = vec![
        (
            "a T 4 mm wide",
            one(junction("T", 2.0), column(4.0)),
            vec![((20.0, 30.0), (22.15, 30.0)), ((40.0, 0.0), (40.0, -2.15))],
            vec![],
        ),
        (
            "an E 4 mm wide",
            one(junction("E", 2.0), column(4.0)),
            vec![
                ((12.0, 15.0), (12.0, 12.85)),
                ((16.0, 30.0), (16.0, 27.85)),
                ((0.0, 30.0), (2.15, 30.0)),
                ((16.0, 0.0), (16.0, -2.15)),
            ],
            vec![],
        ),
        // An H keeps one of its four cuts: from the end of its bar's
        // top, in the middle of the right stem, 2.25 mm up the stem's
        // middle to where the stem's top begins, a way along the edge of
        // that top, half of the thread on the half of the stem that's
        // sewn already.
        (
            "an H 4 mm wide",
            one(junction("H", 2.0), column(4.0)),
            vec![
                ((20.0, 0.0), (22.15, 0.0)),
                ((20.0, 30.0), (22.15, 30.0)),
                ((0.0, 30.0), (2.15, 30.0)),
            ],
            vec![((20.104, 15.095), (20.0, 12.85))],
        ),
        (
            "a T in single lines, 3 mm wide",
            lettered(&fonts, "T", "Relief SingleLine", 20.0, Some(3.0)),
            vec![
                ((-4.4, -13.4), (-4.4, -15.05)),
                ((4.4, -13.4), (4.4, -15.05)),
                ((0.094, -13.294), (-1.65, -13.4)),
            ],
            vec![],
        ),
    ];
    every(cases, |(name, design, sewn_on, still_cut)| {
        let sewn = plan::plan(&design);
        let thread = stitches(&sewn);
        for (from, to) in sewn_on {
            let Some((first, last)) = joined(&thread, from, to) else {
                panic!("{name}: cut from {from:?} to {to:?}");
            };
            let later = &thread[last + 1..];
            for way in &thread[first..=last] {
                assert!(
                    way.parts().0.into_iter().all(|at| on_top(at, later)) && beside(way, later) == 0.0,
                    "{name}: from {from:?} to {to:?}, {:.2} mm of the way not under what's sewn after",
                    beside(way, later)
                );
            }
        }
        for (from, to) in still_cut {
            assert!(
                joined(&thread, from, to).is_none(),
                "{name}: sewn on from {from:?} to {to:?}"
            );
        }
    });
}

// ------------------------------------------------------------- Pictures

/// A picture of a plan, as an SVG. Above, its thread as it lies, every
/// stitch as wide as a thread and drawn in the order it's sewn: the
/// top's in the object's color, and all that isn't the top's (underlay,
/// and what's sewn from place to place) dark, so that whatever of it
/// can be seen is in sight on the cloth too. Below, its stitches as
/// lines, from blue for the first sewn to red for the last, what's
/// sewn from place to place dashed in black, a dot at every needle
/// point, and at every cut a red cross where the thread ends and a
/// dotted red line to where it's begun again, ringed.
fn picture(title: &str, design: &Design) -> String {
    use std::fmt::Write;
    let sewn = plan::plan(design);
    let thread = stitches(&sewn);
    let runs: Vec<&plan::Run> = sewn.runs().collect();
    let mut bounds = Rect::of(
        &sewn
            .runs()
            .flat_map(|run| run.points.iter().copied())
            .collect::<Vec<_>>(),
    );
    for object in &design.objects {
        bounds = bounds.union(object.bounds());
    }
    let bounds = bounds.inflated(3.0);
    let (w, h) = (bounds.width(), bounds.height());
    // (One over the other, on a square page.)
    let side = w.max(60.0).max(2.0 * h + 9.0);
    let mut out = String::new();
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="1500" height="1500" viewBox="0 0 {side} {side}">"#,
    );
    let _ = writeln!(out, r##"<rect width="100%" height="100%" fill="#f4f1ea"/>"##);
    let _ = writeln!(
        out,
        r##"<text x="1" y="3" font-family="Helvetica" font-size="2.2" fill="#222">{title}: {} cuts, {} needle points</text>"##,
        cuts(&sewn),
        sewn.stitch_count()
    );
    for panel in 0..2 {
        let _ = writeln!(
            out,
            r#"<g transform="translate({} {})">"#,
            -bounds.min.x,
            5.0 + panel as f64 * (h + 2.0) - bounds.min.y
        );
        for (k, stitch) in thread.iter().enumerate() {
            let line = format!(
                r#"x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}""#,
                stitch.from.x, stitch.from.y, stitch.to.x, stitch.to.y
            );
            if panel == 0 {
                let color = if stitch.top() { "#d8362f" } else { "#0b1f6b" };
                let _ = writeln!(
                    out,
                    r#"<line {line} stroke="{color}" stroke-width="0.4" stroke-linecap="round"/>"#
                );
            } else if carried(stitch) {
                let _ = writeln!(
                    out,
                    r##"<line {line} stroke="#000" stroke-width="0.3" stroke-dasharray="0.7 0.35"/>"##
                );
            } else {
                let hue = 240.0 * (1.0 - k as f64 / (thread.len() - 1).max(1) as f64);
                let _ = writeln!(
                    out,
                    r#"<line {line} stroke="hsl({hue:.0} 90% 45%)" stroke-width="0.14"/>"#
                );
            }
        }
        if panel == 1 {
            for at in sewn.runs().flat_map(|run| &run.points) {
                let _ = writeln!(
                    out,
                    r##"<circle cx="{:.3}" cy="{:.3}" r="0.13" fill="#222"/>"##,
                    at.x, at.y
                );
            }
            for k in 1..runs.len() {
                let (Some(from), Some(to)) = (runs[k - 1].points.last(), runs[k].points.first()) else {
                    continue;
                };
                let _ = writeln!(
                    out,
                    r##"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="#e0001a" stroke-width="0.25" stroke-dasharray="0.25 0.4"/><path d="M{:.3} {:.3} l1.6 1.6 m-1.6 0 l1.6 -1.6" stroke="#e0001a" stroke-width="0.45" fill="none"/><circle cx="{:.3}" cy="{:.3}" r="0.7" fill="none" stroke="#e0001a" stroke-width="0.25"/>"##,
                    from.x,
                    from.y,
                    to.x,
                    to.y,
                    from.x - 0.8,
                    from.y - 0.8,
                    to.x,
                    to.y
                );
            }
        }
        out.push_str("</g>\n");
    }
    out.push_str("</svg>\n");
    out
}

/// The designs the pictures are of.
fn pictured() -> Vec<(String, Design)> {
    let mut all: Vec<(String, Design)> = Vec::new();
    for (name, path) in junctions(2.0).into_iter().take(BRANCH) {
        all.push((format!("{name}, 4 mm"), one(path, column(4.0))));
    }
    for (width, underlay) in [(2.0, 0), (3.0, 0), (6.0, 0), (8.0, 0), (6.0, 3), (6.0, 6), (4.0, 1)] {
        let (said, set) = underlays()[underlay];
        let satin = SatinStitch {
            underlay: set,
            ..column(width)
        };
        all.push((
            format!("T, {width} mm, underlay {said}"),
            one(junction("T", width / 2.0), satin),
        ));
    }
    all.push((
        "E, 8 mm, split".to_string(),
        one(
            junction("E", 4.0),
            SatinStitch {
                split: Some(3.0),
                ..column(8.0)
            },
        ),
    ));
    let fonts = fonts();
    for (font, width, size, words) in [
        ("Relief SingleLine", 3.0, 20.0, "T"),
        ("Relief SingleLine", 3.0, 20.0, "E"),
        ("Relief SingleLine", 3.0, 20.0, "F"),
        ("Relief SingleLine", 3.0, 20.0, "H"),
        ("Relief SingleLine", 3.0, 20.0, "K"),
        ("Relief SingleLine", 3.0, 20.0, "A"),
        ("Relief SingleLine", 3.0, 20.0, "B"),
        ("Relief SingleLine", 3.0, 20.0, "R"),
        ("Relief SingleLine", 3.0, 20.0, "a"),
        ("Relief SingleLine", 3.0, 20.0, "g"),
        ("Relief SingleLine", 3.0, 20.0, "m"),
        ("Hershey Sans", 3.0, 20.0, "E"),
        ("Hershey Sans", 3.0, 20.0, "K"),
        ("Hershey Sans", 3.0, 20.0, "R"),
        ("EMS Readability", 3.0, 20.0, "K"),
        ("Relief SingleLine", 1.0, 12.0, "a"),
        ("Relief SingleLine", 3.0, 20.0, "FETCH THE KILT"),
        ("Hershey Sans", 3.0, 20.0, "FETCH THE KILT"),
    ] {
        // (A small letter said so: a file's name may not tell an a from
        // an A.)
        let small = if words.len() == 1 && words.chars().all(char::is_lowercase) {
            "small "
        } else {
            ""
        };
        all.push((
            format!("{small}{words} in {font}, {size} mm, {width} mm wide"),
            lettered(&fonts, words, font, size, Some(width)),
        ));
    }
    all
}

/// Writes a picture of each of [`pictured`] into the folder
/// `BROIDY_COLUMNS_MEET` names, as SVG; without it, does nothing.
#[test]
fn pictures_of_columns_that_meet() {
    let Ok(folder) = std::env::var("BROIDY_COLUMNS_MEET") else {
        return;
    };
    let folder = std::path::Path::new(&folder);
    std::fs::create_dir_all(folder).expect("the folder for the pictures");
    for (name, design) in pictured() {
        let file: String = (name.chars())
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect();
        std::fs::write(folder.join(format!("{file}.svg")), picture(&name, &design)).expect("a picture written");
        println!("pictured: {name}: {}", counted(&design));
    }
}

// --------------------------------------------------------------- Timing

/// How long a line of twenty letters in satin takes to plan, printed:
/// in a font of shapes as the app sews it, and in two fonts of single
/// lines 3 mm wide. (Run alone, built for release, with `--ignored
/// --nocapture`: it asserts nothing.)
#[test]
#[ignore = "a time to read, which asserts nothing"]
fn how_long_a_line_of_twenty_letters_takes_to_plan() {
    let fonts = fonts();
    for (font, width) in [
        ("Graduate", None),
        ("Relief SingleLine", Some(3.0)),
        ("Hershey Sans", Some(3.0)),
    ] {
        let design = lettered(&fonts, LINES[0], font, 20.0, width);
        let mut times: Vec<f64> = Vec::new();
        let mut points = 0;
        for _ in 0..40 {
            let began = std::time::Instant::now();
            points = plan::plan(&design).stitch_count();
            times.push(began.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(f64::total_cmp);
        println!(
            "timing | {font} {width:?} | {} | {points} points | median {:.2} ms, least {:.2} ms, most {:.2} ms of 40",
            LINES[0], times[20], times[0], times[39]
        );
    }
}
