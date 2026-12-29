//! Every Cherry Blossom the Flower Generator makes, the style as it comes
//! and its preset, its petals sewn each of the five ways a flower's are,
//! at sizes from 3 to 150 mm across, with no place too dense for the
//! checks (since 0.4.1), wherever it lies on the cloth and however it's
//! turned.
//!
//! 0.4.0 sewed a notched petal as a satin along the strokes found in it
//! where they were up to 3.5 mm wide, before anything else: a Cherry
//! Blossom's at 151 of the 2,710 sizes a tenth of a millimetre apart from
//! 3 to 30 mm (the style and the preset, each sewn the five ways), all
//! from 8 to 11.7 mm across. That satin's stitches fanned out from one
//! place under the notch, with more thread there than the 20 mm to the
//! mm² the checks tell of: at 118 of the 151 with the flower at the
//! middle of the cloth, up to 25.5, and at every one of the 66 sewn as
//! Auto has it somewhere on the cloth, a sixteenth of a millimetre aside
//! or nine degrees turned, 20.2 to 26.3 at the most. The 17 a half
//! millimetre apart are listed below, and none has any now: a notched
//! petal is a fill where it's wide enough for one and else a satin across
//! it, and those 66 have 13.6 at the most wherever they lie. Every other
//! Cherry Blossom is made as it was.
//!
//! The 17 are swept with the rest of the tests; every tenth of a
//! millimetre to 30 mm and every half to 150, and 128 places and turns at
//! every tenth from 8 to 12 mm, by
//! `cargo test -p broidy-engine --release --test flower_sweep -- --ignored`
//! (21 minutes on a computer busy with other work).
//!
//! And every other flower (since 0.4.1): the eight styles and the eleven
//! presets, each sewn the five ways, at 130 sizes from 3 to 150 mm with
//! the flower at the middle of the cloth, 12,350 flowers, in a table of
//! what's told of each (`the_table_of_what_every_flower_is_told_of`,
//! ignored: 2 to 5 minutes in release, written where `BROIDY_FLOWER_TABLE`
//! says). Before, 605 of them were told of; the lists below
//! are the ones each cause was found in, with nothing told of now, some of
//! each swept with the rest of the tests; and `STILL_TOLD` is what's left
//! as found, 67 flowers, each with why: the table fails where anything
//! else is told of.

use broidy_engine::checks;
use broidy_engine::geom::pt;
use broidy_engine::model::{Design, Flower, FlowerMode, FlowerPreset, FlowerStyle, Hoop};
use broidy_engine::plan;

/// A flower's parts in a design of their own, in a hoop large enough for
/// it, with their keys.
fn alone(flower: &Flower) -> (Design, Vec<(String, broidy_engine::model::ObjectId)>) {
    let mut design = Design::new("flower");
    design.hoop = Hoop::new(400.0, 400.0);
    let parts = (flower.made().parts.into_iter())
        .map(|(key, object)| (key, design.add(object)))
        .collect();
    (design, parts)
}

/// What the checks and the planner tell of a flower sewn alone.
fn told(flower: &Flower) -> Vec<String> {
    let (design, parts) = alone(flower);
    let sewn = plan::plan(&design);
    let mut said: Vec<String> = sewn.notes.iter().map(|note| format!("{note:?}")).collect();
    for issue in checks::check(&design, &sewn) {
        let part = (issue.object)
            .and_then(|id| parts.iter().find(|(_, each)| *each == id))
            .map_or("", |(key, _)| key.as_str());
        said.push(format!("{:?} ({part}) at {:?}", issue.problem, issue.at));
    }
    said
}

/// The most thread a flower sewn alone lays on a square millimetre, as
/// the checks measure it.
fn heaviest(flower: &Flower) -> f64 {
    let sewn = plan::plan(&alone(flower).0);
    checks::density_map_fine(&sewn)
        .heaviest()
        .map_or(0.0, |(_, thread)| thread)
}

/// The flower with its head `across` mm wide and high.
fn sized(flower: &Flower, across: f64) -> Flower {
    let mut flower = flower.clone();
    (flower.width, flower.height) = (across, across);
    flower.sound()
}

/// The Cherry Blossom as the style comes and as its preset, each sewn
/// each way: "Cherry Blossom Auto", "Cherry Blossom preset Satin".
fn cherries() -> Vec<(String, Flower)> {
    let mut all = Vec::new();
    for (name, flower) in [
        ("Cherry Blossom", Flower::of(FlowerStyle::CherryBlossom)),
        (
            "Cherry Blossom preset",
            FlowerPreset::CherryBlossom.flower(pt(0.0, 0.0)),
        ),
    ] {
        for mode in FlowerMode::ALL {
            all.push((format!("{name} {mode:?}"), Flower { mode, ..flower.clone() }));
        }
    }
    all
}

/// From `from` to `to` mm, `step` apart.
fn sizes(from: f64, to: f64, step: f64) -> Vec<f64> {
    let steps = ((to - from) / step + 1e-9).floor() as usize;
    (0..=steps).map(|i| from + step * i as f64).collect()
}

/// Each of `flowers` with what `found` finds of it, where it finds
/// anything, in the order they're given: each worked out on a thread of
/// its own, as many at once as the computer has cores.
fn each<F>(flowers: &[(String, Flower)], found: F) -> Vec<String>
where
    F: Fn(&Flower) -> Option<String> + Sync,
{
    let threads = std::thread::available_parallelism().map_or(4, |cores| cores.get());
    let mut all: Vec<(usize, String)> = std::thread::scope(|scope| {
        let found = &found;
        let workers: Vec<_> = (0..threads)
            .map(|worker| {
                scope.spawn(move || {
                    (flowers.iter().enumerate())
                        .filter(|(k, _)| k % threads == worker)
                        .filter_map(|(k, (name, flower))| Some((k, format!("{name}: {}", found(flower)?))))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers.into_iter().flat_map(|worker| worker.join().unwrap()).collect()
    });
    all.sort();
    all.into_iter().map(|(_, found)| found).collect()
}

/// Each of `flowers` at each of `sizes`, and what's told of it, where
/// anything is: "Cherry Blossom Auto at 8.5: [...]".
fn swept(flowers: &[(String, Flower)], sizes: &[f64]) -> Vec<String> {
    let mut all = Vec::new();
    for (name, flower) in flowers {
        for across in sizes {
            all.push((format!("{name} at {across:.1}"), sized(flower, *across)));
        }
    }
    each(&all, |flower| {
        let said = told(flower);
        (!said.is_empty()).then(|| format!("{said:?}"))
    })
}

/// What 0.4.0 told was too dense, at a half millimetre apart, the flower
/// at the middle of the cloth.
const TOLD_IN_0_4_0: &[(&str, &[f64])] = &[
    ("Cherry Blossom Auto", &[8.5, 9.5, 11.0]),
    ("Cherry Blossom Satin", &[8.5, 9.5, 11.0]),
    ("Cherry Blossom preset Auto", &[8.5, 9.5, 10.0, 11.0, 11.5]),
    ("Cherry Blossom preset Satin", &[8.5, 9.5, 10.0, 11.0, 11.5]),
    ("Cherry Blossom preset Texture", &[11.5]),
];

#[test]
fn the_cherry_blossoms_0_4_0_told_were_too_dense_have_nothing_to_tell_of() {
    let cherries = cherries();
    let mut found = Vec::new();
    let mut count = 0;
    for (name, at) in TOLD_IN_0_4_0 {
        let (_, flower) = cherries.iter().find(|(each, _)| each == name).expect(name);
        found.extend(swept(&[(name.to_string(), flower.clone())], at));
        count += at.len();
    }
    assert_eq!(count, 17);
    assert!(found.is_empty(), "{} told of:\n{}", found.len(), found.join("\n"));
}

/// The places a flower is tried at, a sixteenth of a millimetre apart
/// each way within the quarter millimetre the checks measure by, and the
/// turns, nine degrees apart within the fifth of a turn its five petals
/// come round in: `every`th of each.
fn placed(flower: &Flower, every: usize) -> Vec<Flower> {
    let mut all = Vec::new();
    for turn in (0..8).step_by(every) {
        for across in (0..4).step_by(every) {
            for down in (0..4).step_by(every) {
                let mut there = flower.clone();
                there.at = pt(across as f64 * 0.0625, down as f64 * 0.0625);
                there.turn = turn as f64 * 9.0;
                all.push(there);
            }
        }
    }
    all
}

/// The flowers of `flowers` at `sizes` that are heavier than `most`
/// somewhere on the cloth, with how heavy at the most.
fn heavier(flowers: &[(String, Flower)], sizes: &[f64], every: usize, most: f64) -> Vec<String> {
    let mut all = Vec::new();
    for (name, flower) in flowers {
        for across in sizes {
            all.push((format!("{name} at {across:.1}"), sized(flower, *across)));
        }
    }
    each(&all, |flower| {
        let thread = (placed(flower, every).iter()).map(heaviest).fold(0.0, f64::max);
        (thread > most).then(|| format!("{thread:.2} mm of thread to the mm²"))
    })
}

/// (Where 0.4.0 wasn't told at the middle of the cloth, it was a little
/// aside or turned: the style's own at 8 mm had 19.2 there and up to 20.9
/// elsewhere, at 10 mm 19.2 and up to 21.1. A fill and a satin across are
/// nowhere near.)
#[test]
fn a_cherry_blossom_is_well_under_too_dense_wherever_it_lies_and_however_its_turned() {
    let cherries: Vec<_> = (cherries().into_iter())
        .filter(|(name, _)| name == "Cherry Blossom Auto" || name == "Cherry Blossom preset Auto")
        .collect();
    let found = heavier(&cherries, &[8.0, 10.0], 2, checks::DENSE - 4.0);
    assert!(found.is_empty(), "{} too heavy:\n{}", found.len(), found.join("\n"));
}

/// What's told of a Cherry Blossom under 92 mm across besides, left as
/// found (0.4.0 told of it too, the flower being made as it was): a
/// sliver of cloth 0.8 mm wide between the preset's fifth petal and its
/// first at 15 mm. Each by its name and size.
const TOLD_BESIDES: &[(&str, f64)] = &[
    ("Cherry Blossom preset Auto", 15.0),
    ("Cherry Blossom preset Satin", 15.0),
    ("Cherry Blossom preset Fill", 15.0),
];

/// (From 92 mm up a filled Cherry Blossom is told of slivers of cloth by
/// its center and between its petals, and now and then of a run too
/// short, at 501 of the 1,170 a half millimetre apart to 150 mm, in
/// 0.4.0 as now, none of them made otherwise: left as found, and nothing
/// of it too dense.)
#[test]
#[ignore = "minutes in release: every Cherry Blossom every tenth of a millimetre to 30 mm and every half to 150"]
fn every_cherry_blossom_sews_with_nothing_too_dense_from_3_to_150_mm_and_nothing_to_tell_of_but_the_known_under_92() {
    let mut small = sizes(3.0, 30.0, 0.1);
    small.extend(sizes(30.5, 91.5, 0.5));
    let cherries = cherries();
    let mut found = swept(&cherries, &small);
    let known = |found: &String| {
        (TOLD_BESIDES.iter()).any(|(name, across)| found.starts_with(&format!("{name} at {across:.1}: ")))
    };
    found.retain(|found| !known(found));
    // (Larger, what's too dense alone.)
    found.extend((swept(&cherries, &sizes(92.0, 150.0, 0.5)).into_iter()).filter(|found| found.contains("Dense")));
    assert!(found.is_empty(), "{} told of:\n{}", found.len(), found.join("\n"));
}

#[test]
#[ignore = "minutes in release: every Cherry Blossom from 8 to 12 mm at 128 places and turns"]
fn every_cherry_blossom_from_8_to_12_mm_is_under_too_dense_wherever_it_lies_and_however_its_turned() {
    let found = heavier(&cherries(), &sizes(8.0, 12.0, 0.1), 1, checks::DENSE);
    assert!(found.is_empty(), "{} too dense:\n{}", found.len(), found.join("\n"));
}

// ---------------------------------------------------------------------
// Every style and every preset, measured: what's told of each, in a
// table.

/// What a style goes by.
fn style_name(style: FlowerStyle) -> &'static str {
    match style {
        FlowerStyle::Daisy => "Daisy",
        FlowerStyle::Wildflower => "Wildflower",
        FlowerStyle::ForgetMeNot => "Forget-me-not",
        FlowerStyle::CherryBlossom => "Cherry Blossom",
        FlowerStyle::Sunflower => "Sunflower",
        FlowerStyle::Rose => "Rose",
        FlowerStyle::Peony => "Peony",
        FlowerStyle::Tulip => "Tulip",
    }
}

/// Every style as it comes and every preset, by what it goes by: "Peony",
/// "Soft Poppy preset".
fn kinds() -> Vec<(String, Flower)> {
    let styles = (FlowerStyle::ALL.into_iter()).map(|style| (style_name(style).to_string(), Flower::of(style)));
    let presets = (FlowerPreset::ALL.into_iter())
        .map(|preset| (format!("{} preset", preset.name()), preset.flower(pt(0.0, 0.0))));
    styles.chain(presets).collect()
}

/// The flower with the longer side of its head `across` mm, as wide for
/// its height as it comes (a tulip is taller than it's wide, a Soft Poppy
/// a little wider than it's tall).
fn scaled(flower: &Flower, across: f64) -> Flower {
    if flower.width == flower.height {
        return sized(flower, across);
    }
    let by = across / flower.width.max(flower.height);
    let mut flower = flower.clone();
    (flower.width, flower.height) = (flower.width * by, flower.height * by);
    flower.sound()
}

/// The sizes the table is made at, mm: every half millimetre from 3 to
/// 30, every millimetre to 60 and every two to 150.
fn table_sizes() -> Vec<f64> {
    let mut all = sizes(3.0, 30.0, 0.5);
    all.extend(sizes(31.0, 60.0, 1.0));
    all.extend(sizes(62.0, 150.0, 2.0));
    all
}

/// Something told of a flower: what kind of problem, its figure (the
/// thread to the mm² of what's too dense, how wide a sliver of cloth is,
/// how long a run too short or thread in sight is; of anything else,
/// none), in words, which part it's told of, and where: how far from the
/// head's middle, as a share of the way to the edge of its longer side,
/// and at what angle (degrees, 0 to the right, 90 down).
#[derive(Clone, Debug)]
struct Told {
    kind: String,
    figure: f64,
    words: String,
    part: String,
    out: f64,
    angle: f64,
}

/// A flower measured: how many stitches it's sewn in, what it's made as
/// and what it's sewn as, each as a number that's the same where they're
/// the same, and what's told of it.
#[derive(Clone, Debug)]
struct Measured {
    stitches: usize,
    made: u64,
    sewn: u64,
    told: Vec<Told>,
}

/// A number made of bytes (FNV-1a), the same wherever it's worked out.
fn number_of(bytes: impl Iterator<Item = u8>) -> u64 {
    bytes.fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn measured(flower: &Flower) -> Measured {
    let made = flower.made();
    let made_as = number_of(format!("{:?}", made.parts).bytes());
    let mut design = Design::new("flower");
    design.hoop = Hoop::new(400.0, 400.0);
    let parts: Vec<(String, broidy_engine::model::ObjectId)> = (made.parts.into_iter())
        .map(|(key, object)| (key, design.add(object)))
        .collect();
    let part_of = |id: broidy_engine::model::ObjectId| {
        (parts.iter().find(|(_, each)| *each == id)).map_or(String::new(), |(key, _)| key.clone())
    };
    let sewn = plan::plan(&design);
    let points = (sewn.runs())
        .flat_map(|run| run.points.iter())
        .flat_map(|p| (p.x.to_bits().to_le_bytes().into_iter()).chain(p.y.to_bits().to_le_bytes()));
    let sewn_as = number_of(points);
    let reach = flower.width.max(flower.height) / 2.0;
    let mut told: Vec<Told> = (sewn.notes.iter())
        .map(|note| Told {
            kind: "planner".to_string(),
            figure: 0.0,
            words: note.message.clone(),
            part: part_of(note.object),
            out: 0.0,
            angle: 0.0,
        })
        .collect();
    for issue in checks::check(&design, &sewn) {
        let figure = match &issue.problem {
            checks::Problem::Dense { thread_per_mm2 } => *thread_per_mm2,
            checks::Problem::Gap { width } => *width,
            checks::Problem::ShortRun { length, .. } => *length,
            checks::Problem::TravelShows { length } => *length,
            checks::Problem::NarrowFill { width } => *width,
            checks::Problem::NarrowSatin { width } => *width,
            checks::Problem::TinyFill { size } => *size,
            checks::Problem::ShortStitch { shortest, .. } => *shortest,
            checks::Problem::TinyStitches { mean, .. } => *mean,
            checks::Problem::LongStitch { length } => *length,
            _ => 0.0,
        };
        let at = issue.at.map(|at| at - flower.at);
        told.push(Told {
            kind: issue.problem.kind().to_string(),
            figure,
            words: format!("{:?}", issue.problem),
            part: issue.object.map_or(String::new(), part_of),
            out: at.map_or(0.0, |at| at.length() / reach),
            angle: at.map_or(0.0, |at| at.y.atan2(at.x).to_degrees()),
        });
    }
    Measured {
        stitches: sewn.stitch_count(),
        made: made_as,
        sewn: sewn_as,
        told,
    }
}

/// A flower to measure: what it goes by, the way it's sewn, how large.
type Asked = (String, FlowerMode, f64, Flower);

/// Each of `flowers` measured, in the order they're given, as many at
/// once as `BROIDY_SWEEP_THREADS` says (else as the computer has cores),
/// saying on the error output how far it's got.
fn all_measured(flowers: &[Asked]) -> Vec<Measured> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let threads = (std::env::var("BROIDY_SWEEP_THREADS").ok())
        .and_then(|asked| asked.parse().ok())
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(4, |cores| cores.get()))
        .max(1);
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let began = std::time::Instant::now();
    let mut all: Vec<(usize, Measured)> = std::thread::scope(|scope| {
        let (next, done) = (&next, &done);
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(move || {
                    let mut mine = Vec::new();
                    loop {
                        let k = next.fetch_add(1, Ordering::Relaxed);
                        let Some((_, _, _, flower)) = flowers.get(k) else { break };
                        mine.push((k, measured(flower)));
                        let so_far = done.fetch_add(1, Ordering::Relaxed) + 1;
                        if so_far % 250 == 0 || so_far == flowers.len() {
                            let seconds = began.elapsed().as_secs_f64();
                            eprintln!("{so_far} of {} flowers measured in {seconds:.0} s", flowers.len());
                        }
                    }
                    mine
                })
            })
            .collect();
        workers.into_iter().flat_map(|worker| worker.join().unwrap()).collect()
    });
    all.sort_by_key(|(k, _)| *k);
    all.into_iter().map(|(_, measured)| measured).collect()
}

/// A part's kind, without its number: "petal" of "petal-3".
fn part_kind(key: &str) -> &str {
    match key.rsplit_once('-') {
        Some((kind, number)) if number.chars().all(|c| c.is_ascii_digit()) => kind,
        _ => key,
    }
}

/// What a line of the table is of: which of the kinds of flower, the way
/// it's sewn, the problem and the kind of part.
type Line = (usize, String, String, String);

/// The table: a line for every kind of flower, way of sewing, problem and
/// part it's told of, with the sizes it's told at (stretches of the sizes
/// measured, one after the next), how many, and the least and the most of
/// its figure and of how far out on the flower it is; then how many
/// flowers were told of anything, of how many.
fn table(flowers: &[Asked], all: &[Measured], sizes: &[f64]) -> String {
    use std::collections::BTreeMap;
    use std::fmt::Write;
    let place = |size: f64| sizes.iter().position(|each| *each == size).unwrap_or(0);
    let mut lines: BTreeMap<Line, Vec<(f64, f64, f64)>> = BTreeMap::new();
    let mut names: Vec<&String> = Vec::new();
    for ((name, mode, size, _), measured) in flowers.iter().zip(all) {
        if !names.contains(&name) {
            names.push(name);
        }
        let nth = names.iter().position(|each| *each == name).unwrap_or(0);
        for told in &measured.told {
            let key = (
                nth,
                format!("{mode:?}"),
                told.kind.clone(),
                part_kind(&told.part).to_string(),
            );
            lines.entry(key).or_default().push((*size, told.figure, told.out));
        }
    }
    let mut out = String::new();
    for ((nth, mode, kind, part), found) in &lines {
        let mut at: Vec<f64> = found.iter().map(|(size, ..)| *size).collect();
        at.dedup();
        let mut stretches: Vec<(f64, f64)> = Vec::new();
        for size in &at {
            match stretches.last_mut() {
                Some((_, to)) if place(*size) == place(*to) + 1 => *to = *size,
                _ => stretches.push((*size, *size)),
            }
        }
        let said: Vec<String> = (stretches.iter())
            .map(|(from, to)| {
                if from == to {
                    format!("{from}")
                } else {
                    format!("{from}–{to}")
                }
            })
            .collect();
        let least = |of: fn(&(f64, f64, f64)) -> f64| found.iter().map(of).fold(f64::MAX, f64::min);
        let most = |of: fn(&(f64, f64, f64)) -> f64| found.iter().map(of).fold(f64::MIN, f64::max);
        let _ = writeln!(
            out,
            "{} | {mode} | {kind} | {part} | {} sizes: {} | figure {:.2}–{:.2} | out {:.2}–{:.2}",
            names[*nth],
            at.len(),
            said.join(", "),
            least(|found| found.1),
            most(|found| found.1),
            least(|found| found.2),
            most(|found| found.2),
        );
    }
    let told_of = all.iter().filter(|measured| !measured.told.is_empty()).count();
    let _ = writeln!(out, "{told_of} flowers told of, of {} made", all.len());
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for measured in all {
        let mut of: Vec<&str> = measured.told.iter().map(|told| told.kind.as_str()).collect();
        of.sort_unstable();
        of.dedup();
        for kind in of {
            *kinds.entry(kind).or_default() += 1;
        }
    }
    for (kind, count) in kinds {
        let _ = writeln!(out, "  {kind}: {count} flowers");
    }
    out
}

/// Every flower measured, a line each, to be compared with another
/// version's: what it is, the way it's sewn, its size, its stitches, what
/// it's made as and sewn as, and what's told of it.
fn rows(flowers: &[Asked], all: &[Measured]) -> String {
    use std::fmt::Write;
    let mut out = String::from("flower\tway\tsize\tstitches\tmade\tsewn\ttold\n");
    for ((name, mode, size, _), measured) in flowers.iter().zip(all) {
        let told: Vec<String> = (measured.told.iter())
            .map(|told| {
                let Told {
                    kind,
                    part,
                    out,
                    angle,
                    words,
                    ..
                } = told;
                format!("{kind} ({part}) {out:.2} out at {angle:.0}°: {words}")
            })
            .collect();
        let Measured {
            stitches, made, sewn, ..
        } = measured;
        let _ = writeln!(
            out,
            "{name}\t{mode:?}\t{size}\t{stitches}\t{made:016x}\t{sewn:016x}\t{}",
            told.join("; ")
        );
    }
    out
}

/// Every style and preset, each way, at each of `sizes`.
fn every(sizes: &[f64]) -> Vec<Asked> {
    let mut all = Vec::new();
    for (name, flower) in kinds() {
        for mode in FlowerMode::ALL {
            for across in sizes {
                let flower = scaled(&Flower { mode, ..flower.clone() }, *across);
                all.push((name.clone(), mode, *across, flower));
            }
        }
    }
    all
}

/// The flower that goes by `name` (see [`kinds`]), sewn the way `way`
/// names, its head `across` mm.
fn asked(name: &str, way: &str, across: f64) -> Flower {
    let (_, flower) = kinds().into_iter().find(|(each, _)| each == name).expect(name);
    let mode = (FlowerMode::ALL.into_iter())
        .find(|mode| format!("{mode:?}") == way)
        .expect(way);
    scaled(&Flower { mode, ..flower }, across)
}

/// Each flower of `list` (what it goes by, the way it's sewn, its sizes)
/// that anything's told of, with what: "Sunflower Satin at 80: [...]".
fn told_of(list: &[(&str, &str, &[f64])]) -> Vec<String> {
    let mut all = Vec::new();
    for (name, way, sizes) in list {
        for across in *sizes {
            all.push((format!("{name} {way} at {across}"), asked(name, way, *across)));
        }
    }
    each(&all, |flower| {
        let said = told(flower);
        (!said.is_empty()).then(|| format!("{said:?}"))
    })
}

/// How many flowers a list has.
fn count(list: &[(&str, &str, &[f64])]) -> usize {
    list.iter().map(|(_, _, sizes)| sizes.len()).sum()
}

/// The flowers the table told were too dense at a petal's foot until
/// 0.4.1, at the sizes the table is made at: a petal sewn as a satin
/// between its two sides, where it came out from under the center, began
/// at the corner that came out first, and its stitches fanned out from
/// there across its whole foot, up to 17.9 mm of its thread in the square
/// millimetre at that corner where a satin lays 2.5, under the center's
/// own and its border's.
const TOLD_OF_A_FAN: &[(&str, &str, &[f64])] = &[
    ("Wildflower", "Satin", &[34.0, 38.0, 39.0, 41.0, 42.0, 43.0]),
    ("Sunflower", "Auto", &[54.0, 55.0, 56.0, 57.0, 58.0]),
    (
        "Sunflower",
        "Satin",
        &[54.0, 55.0, 56.0, 57.0, 58.0, 59.0, 76.0, 78.0, 80.0, 82.0, 84.0, 86.0],
    ),
    ("Chamomile preset", "Satin", &[90.0, 92.0, 100.0, 102.0]),
    ("Sunflower preset", "Auto", &[41.0, 42.0, 43.0, 44.0, 57.0]),
    (
        "Sunflower preset",
        "Satin",
        &[
            41.0, 42.0, 43.0, 44.0, 68.0, 70.0, 72.0, 74.0, 76.0, 78.0, 80.0, 82.0, 84.0, 86.0,
        ],
    ),
];

#[test]
fn flowers_whose_satin_petals_fanned_out_from_a_corner_of_their_foot_have_nothing_to_tell_of() {
    let found = told_of(TOLD_OF_A_FAN);
    assert_eq!(count(TOLD_OF_A_FAN), 46);
    assert!(found.is_empty(), "{} told of:\n{}", found.len(), found.join("\n"));
}

/// The sizes the table is made at that `stretches` names, as the table
/// writes them: "47–48, 53–58, 60" is 47, 48, 53 to 58 and 60.
fn stretched(stretches: &str) -> Vec<f64> {
    let all = table_sizes();
    let size = |text: &str| text.trim().parse::<f64>().expect("a size");
    let mut found = Vec::new();
    for stretch in stretches.split(',') {
        let (from, to) = match stretch.split_once('–') {
            Some((from, to)) => (size(from), size(to)),
            None => (size(stretch), size(stretch)),
        };
        found.extend(all.iter().copied().filter(|each| (from..=to).contains(each)));
    }
    found
}

/// Each flower of `list` (what it goes by, the ways it's sewn, and its
/// sizes as [`stretched`] reads them) that anything's told of, with
/// what; and how many flowers the list has.
fn told_of_stretches(list: &[(&str, &[&str], &str)]) -> (Vec<String>, usize) {
    let mut all = Vec::new();
    for (name, ways, stretches) in list {
        for way in *ways {
            for across in stretched(stretches) {
                all.push((format!("{name} {way} at {across}"), asked(name, way, across)));
            }
        }
    }
    let found = each(&all, |flower| {
        let said = told(flower);
        (!said.is_empty()).then(|| format!("{said:?}"))
    });
    (found, all.len())
}

/// The flowers the table tells are too dense beside their center, at the
/// sizes the table is made at: small ones whose petals' flat feet stand
/// a little way off the center, the sliver of cloth between each foot
/// and the center filled by its own petal and by the petal before it as
/// well, two fills and their margins under a small center, 20.1 to
/// 22.4 mm of thread to the mm². Not put right yet: taking a petal's own
/// slivers out of what the petal before it fills left hairs between the
/// two for the planner, and gaps told of at 247 other flowers.
const TOLD_OF_A_SLIVER_FILLED_TWICE: &[(&str, &[&str], &str)] = &[
    ("Peony", FILLED, "10–11, 12.5, 13.5"),
    ("Botanical Cosmos preset", &["Fill"], "11.5–13"),
];

#[test]
#[ignore = "not put right yet: 19 flowers told too dense beside a small center, where two petals fill one sliver"]
fn flowers_whose_slivers_beside_the_center_were_filled_twice_have_nothing_to_tell_of() {
    let (found, of) = told_of_stretches(TOLD_OF_A_SLIVER_FILLED_TWICE);
    assert_eq!(of, 19);
    assert!(found.is_empty(), "{} told of:\n{}", found.len(), found.join("\n"));
}

/// The flowers the table told had a run too short to hold until 0.4.1,
/// sewn as outlines, at the sizes the table is made at: a rose's third
/// petal, of whose line 1.8 to 2.9 mm show from under the two before it,
/// sewn in two or three stitches with a cut before it and after; and the
/// Tiny Baby Flower preset at 4 mm, each petal's line 3.3 mm round in
/// three.
const TOLD_OF_AN_OUTLINE_TOO_SHORT: &[(&str, &[&str], &str)] = &[
    ("Rose", &["Outline"], "6.5–9.5"),
    ("Garden Rose preset", &["Outline"], "6.5–9.5"),
    ("Tiny Baby Flower preset", &["Outline"], "4"),
];

#[test]
fn flowers_whose_outlines_were_too_short_to_hold_have_nothing_to_tell_of() {
    let (found, of) = told_of_stretches(TOLD_OF_AN_OUTLINE_TOO_SHORT);
    assert_eq!(of, 15);
    assert!(found.is_empty(), "{} told of:\n{}", found.len(), found.join("\n"));
}

/// And those three every tenth of a millimetre from 3 to 12 mm: none with
/// a run too short to hold.
#[test]
fn small_roses_and_tiny_flowers_in_outline_have_no_run_too_short_to_hold() {
    let mut all = Vec::new();
    for (name, ways, _) in TOLD_OF_AN_OUTLINE_TOO_SHORT {
        for across in sizes(3.0, 12.0, 0.1) {
            let way = ways[0];
            all.push((format!("{name} {way} at {across:.1}"), asked(name, way, across)));
        }
    }
    let found = each(&all, |flower| {
        let said: Vec<String> = (told(flower).into_iter())
            .filter(|said| said.contains("ShortRun"))
            .collect();
        (!said.is_empty()).then(|| format!("{said:?}"))
    });
    assert!(
        found.is_empty(),
        "{} of 273 told of:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// The three ways a petal can be a fill.
const FILLED: &[&str] = &["Auto", "Satin", "Fill"];

/// The flowers the table told had a gap beside their center until 0.4.1,
/// at the sizes the table is made at: where two petals' feet and the
/// center leave a pocket of cloth between them wider than a gap that
/// looks a mistake, its ends narrow down to nothing between a petal and
/// the center, and only an end between the petal and the next one was
/// filled; from where such an end is 3 mm long, the checks tell of it,
/// 0.39 to 0.88 mm wide. (423 of the 438: the Botanical Cosmos at 120,
/// 122 and 148 mm and the Soft Poppy at 70 and 136 have that gap no
/// longer and are told of another, see [`STILL_TOLD`].)
const TOLD_OF_A_GAP_BESIDE_THE_CENTER: &[(&str, &[&str], &str)] = &[
    ("Cherry Blossom", FILLED, "102–104, 108, 112–142, 146–150"),
    (
        "Cherry Blossom preset",
        FILLED,
        "102–104, 108, 112–118, 122–142, 146–150",
    ),
    ("Forget-me-not preset", FILLED, "88–102, 106–126, 130–150"),
    ("Botanical Cosmos preset", FILLED, "104–118, 124–146, 150"),
    (
        "Soft Poppy preset",
        FILLED,
        "47–48, 53–58, 60–66, 72–112, 116–118, 122–124, 130–134, 138–150",
    ),
];

/// A few of them, swept with the rest of the tests.
const SOME_TOLD_OF_A_GAP_BESIDE_THE_CENTER: &[(&str, &[&str], &str)] = &[
    ("Cherry Blossom", &["Auto"], "102"),
    ("Cherry Blossom preset", &["Fill"], "112"),
    ("Forget-me-not preset", &["Auto"], "88"),
    ("Botanical Cosmos preset", &["Auto"], "104"),
    ("Soft Poppy preset", &["Auto", "Satin"], "47, 60"),
];

#[test]
fn flowers_with_a_sliver_of_cloth_between_a_petal_and_the_center_have_nothing_to_tell_of() {
    let (found, of) = told_of_stretches(SOME_TOLD_OF_A_GAP_BESIDE_THE_CENTER);
    assert_eq!(of, 8);
    assert!(found.is_empty(), "{} told of:\n{}", found.len(), found.join("\n"));
}

#[test]
#[ignore = "minutes in release: 423 flowers told of a gap beside their center"]
fn every_flower_told_of_a_gap_beside_its_center_has_nothing_to_tell_of() {
    let (found, of) = told_of_stretches(TOLD_OF_A_GAP_BESIDE_THE_CENTER);
    assert_eq!(of, 423);
    assert!(found.is_empty(), "{} told of:\n{}", found.len(), found.join("\n"));
}

/// The table of what's told of every flower the generator makes: written
/// to the folder `BROIDY_FLOWER_TABLE` names, as `flower-table.txt` (the
/// table) and `flower-rows.tsv` (a line a flower), and on the error
/// output.
/// What the table still tells of, left as found, 67 flowers:
///
/// - a rose in Texture at four sizes: thread carried 2.5 to 3.7 mm in
///   sight between the strokes of its Flow Run, the stitch's own joins;
/// - a Peony's slivers beside its center filled twice (see
///   [`TOLD_OF_A_SLIVER_FILLED_TWICE`], and the Botanical Cosmos in Fill
///   from 11.5 to 13 mm); its inner petals sewn as satin where the next
///   one cuts a side at a slant, the stitches counted along that side,
///   20.2 to 27.2 mm to the mm² (at 23.5 mm each way, and in Satin from
///   40 to 52), as the Tiny Baby Flower's petals are at 11.5 and 12.5 mm,
///   20.2 to 20.6; and at 130 mm a sliver its eighth petal fills, sewn
///   as a part of its own in three stitches;
/// - the Cherry Blossom preset at 15 mm and the Soft Poppy at 43, 70 and
///   136: the notch in the flower's outline where its last petal's edge
///   meets its first's, 0.6 to 0.8 mm wide at its tip;
/// - the Botanical Cosmos at 120, 122 and 148 mm: 0.6 mm between a petal
///   and the center where they and the next petal meet.
const STILL_TOLD: &[(&str, &[&str], &str)] = &[
    ("Rose", &["Texture"], "25.5, 27, 28–28.5"),
    ("Garden Rose preset", &["Texture"], "25.5, 27, 28–28.5"),
    ("Peony", FILLED, "10–11, 12.5, 13.5, 23.5, 130"),
    ("Peony", &["Satin"], "40, 44–45, 47–48, 50–52"),
    ("Tiny Baby Flower preset", &["Auto", "Satin"], "11.5, 12.5"),
    ("Tiny Baby Flower preset", &["Fill"], "11.5"),
    ("Cherry Blossom preset", FILLED, "15"),
    ("Botanical Cosmos preset", FILLED, "120–122, 148"),
    ("Botanical Cosmos preset", &["Fill"], "11.5–13"),
    ("Soft Poppy preset", FILLED, "43, 70, 136"),
];

#[test]
#[ignore = "long in release: every style and preset, the five ways, at 130 sizes from 3 to 150 mm"]
fn the_table_of_what_every_flower_is_told_of() {
    let sizes = table_sizes();
    let flowers = every(&sizes);
    let all = all_measured(&flowers);
    let table = table(&flowers, &all, &sizes);
    eprintln!("{table}");
    if let Some(folder) = std::env::var_os("BROIDY_FLOWER_TABLE") {
        let folder = std::path::PathBuf::from(folder);
        std::fs::write(folder.join("flower-table.txt"), &table).expect("the table written");
        std::fs::write(folder.join("flower-rows.tsv"), rows(&flowers, &all)).expect("the rows written");
    }
    // Nothing told of but what's left as found, and all of that still.
    let mut left: Vec<String> = Vec::new();
    for (name, ways, stretches) in STILL_TOLD {
        for way in *ways {
            let sizes = stretched(stretches);
            left.extend(sizes.iter().map(|across| format!("{name} {way} at {across}")));
        }
    }
    let found: Vec<String> = (flowers.iter().zip(&all))
        .filter(|(_, measured)| !measured.told.is_empty())
        .map(|((name, mode, across, _), _)| format!("{name} {mode:?} at {across}"))
        .collect();
    let new: Vec<&String> = found.iter().filter(|each| !left.contains(each)).collect();
    let gone: Vec<&String> = left.iter().filter(|each| !found.contains(each)).collect();
    assert!(
        new.is_empty() && gone.is_empty(),
        "{} told of that weren't: {new:?}; {} of those left as found told of no longer: {gone:?}",
        new.len(),
        gone.len()
    );
}
