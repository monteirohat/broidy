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
