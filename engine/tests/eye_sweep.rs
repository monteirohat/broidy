//! Every eye style and preset made at sizes from 3 to 60 mm the smaller
//! way and sewn, with nothing the checks tell of: not too dense, no fill
//! too narrow, no run too short, no gap (since 0.3.17). A style is swept
//! with an iris in one thread and shaded in or out, with what it has
//! besides as it can have it: fibers, lashes under it and a lid crease;
//! and, an open eye, with a level slit and a bar for a pupil.
//!
//! 0.3.16 had something to tell of in 159 of them at sizes a half
//! millimetre apart, 95 too dense, 70 with a run too short, one with a
//! fill too narrow; they're listed below, each style or preset with the
//! sizes it had them at, and none has any now. The rest are swept every
//! three millimetres; every half millimetre, as the 159 were found, by
//! `cargo test -p broidy-engine --test eye_sweep -- --ignored` (some ten
//! minutes).

use broidy_engine::checks;
use broidy_engine::geom::{Transform, pt};
use broidy_engine::model::{Design, Eye, EyePreset, EyeStyle, Hoop, IrisShading, PupilShape};
use broidy_engine::plan;

/// What the checks and the planner tell of an eye sewn alone, in a hoop
/// large enough for it.
fn told(eye: &Eye) -> Vec<String> {
    let mut design = Design::new("eye");
    design.hoop = Hoop::new(400.0, 400.0);
    let made = eye.made();
    let keys = made.keys();
    let ids: Vec<_> = made.parts.into_iter().map(|(_, object)| design.add(object)).collect();
    let sewn = plan::plan(&design);
    let mut said: Vec<String> = sewn.notes.iter().map(|note| format!("{note:?}")).collect();
    for issue in checks::check(&design, &sewn) {
        let part = (issue.object)
            .and_then(|id| ids.iter().position(|each| *each == id))
            .map_or("", |at| keys[at]);
        said.push(format!("{:?} ({part}) at {:?}", issue.problem, issue.at));
    }
    said
}

/// The eye made larger or smaller so its smaller way is `across` mm.
fn sized(eye: &Eye, across: f64) -> Eye {
    let times = across / eye.width.min(eye.height);
    eye.transformed(Transform::scale(times, times).about(eye.at))
}

/// Every preset as it comes, by its name.
fn presets() -> Vec<(String, Eye)> {
    (EyePreset::ALL.iter())
        .map(|preset| (format!("{preset:?}"), preset.eye(pt(0.0, 0.0))))
        .collect()
}

/// Every style shaded `shading` (a closed one only in one thread), with
/// fibers where it has an iris, and lashes under it and a crease where
/// the style has them: "Cat Outward extras".
fn styles(shading: IrisShading) -> Vec<(String, Eye)> {
    (EyeStyle::ALL.iter())
        .filter(|style| style.open() || shading == IrisShading::Solid)
        .map(|style| {
            let mut eye = Eye::of(*style);
            eye.iris_shading = shading;
            eye.fibers = style.open() && eye.iris;
            eye.lower_lashes = style.lower_lashes();
            eye.crease = style.crease();
            (format!("{style:?} {shading:?} extras"), eye)
        })
        .collect()
}

/// Every open style with a pupil of `shape` (since 0.3.17).
fn pupils(shape: PupilShape) -> Vec<(String, Eye)> {
    (EyeStyle::ALL.iter())
        .filter(|style| style.open())
        .map(|style| (format!("{style:?} {shape:?}"), Eye::of(*style).with_pupil_shape(shape)))
        .collect()
}

fn every() -> Vec<(String, Eye)> {
    let mut all = presets();
    for shading in IrisShading::ALL {
        all.extend(styles(shading));
    }
    for shape in [PupilShape::HorizontalSlit, PupilShape::RoundedRectangle] {
        all.extend(pupils(shape));
    }
    all
}

/// From 3 to 60 mm, `step` apart.
fn sizes(step: f64) -> Vec<f64> {
    let steps = ((60.0 - 3.0) / step + 1e-9).floor() as usize;
    (0..=steps).map(|i| 3.0 + step * i as f64).collect()
}

/// Each of `eyes` at each of `sizes`, and what's told of it, where
/// anything is.
fn swept(eyes: &[(String, Eye)], sizes: &[f64]) -> Vec<String> {
    let mut found = Vec::new();
    for (name, eye) in eyes {
        for across in sizes {
            let said = told(&sized(eye, *across));
            if !said.is_empty() {
                found.push(format!("{name} at {across}: {said:?}"));
            }
        }
    }
    found
}

/// What 0.3.16 had something to tell of, at a half millimetre apart.
const TOLD_IN_0_3_16: &[(&str, &[f64])] = &[
    ("TinyTeddyBear", &[7.0, 7.5, 8.0, 8.5]),
    ("GoldenRetriever", &[5.5]),
    ("RealisticDog", &[5.5, 6.5]),
    ("FriendlyCartoon", &[22.0, 27.5, 28.0, 29.0, 29.5, 30.0]),
    ("PrincessEye", &[9.5]),
    ("MagicalGirl", &[9.5, 10.5, 11.5, 12.0, 13.5]),
    ("AnimeHero", &[7.0, 7.5, 8.0]),
    (
        "TabbyCat",
        &[
            12.0, 12.5, 33.0, 36.5, 40.0, 40.5, 43.5, 44.5, 45.5, 47.5, 48.5, 49.0, 50.0, 51.5, 52.5, 54.0, 54.5, 55.5,
            56.5, 57.0, 57.5, 58.0, 58.5, 59.0, 59.5, 60.0,
        ],
    ),
    (
        "Snake",
        &[
            12.0, 13.0, 13.5, 14.0, 32.0, 32.5, 34.0, 34.5, 35.0, 36.5, 37.0, 38.0, 39.5, 41.0, 42.0, 44.5, 45.0, 47.5,
            49.0, 52.5, 53.5, 55.0, 57.5, 58.0, 58.5, 59.5, 60.0,
        ],
    ),
    ("Animal Solid extras", &[16.0, 17.0, 17.5, 18.0, 18.5]),
    (
        "Cartoon Solid extras",
        &[7.0, 27.0, 27.5, 28.0, 28.5, 29.0, 29.5, 30.0, 31.0, 33.0],
    ),
    ("Cartoon Outward extras", &[7.0]),
    ("Cartoon Inward extras", &[7.0]),
    (
        "Realistic Solid extras",
        &[11.0, 12.5, 13.0, 13.5, 14.0, 14.5, 15.0, 15.5, 16.0, 16.5, 17.0],
    ),
    (
        "Anime Solid extras",
        &[9.5, 15.5, 16.0, 16.5, 17.0, 18.0, 18.5, 19.0, 19.5, 20.0, 20.5, 21.0],
    ),
    ("Anime Outward extras", &[9.5]),
    ("Anime Inward extras", &[9.5]),
    (
        "Cat Outward extras",
        &[
            12.5, 33.0, 39.0, 40.0, 40.5, 42.0, 42.5, 45.5, 46.0, 46.5, 47.5, 48.0, 48.5, 49.5, 50.0, 51.0, 53.0, 53.5,
            55.5, 57.5, 58.0,
        ],
    ),
    (
        "Cat Inward extras",
        &[
            12.5, 33.0, 39.0, 40.0, 40.5, 42.0, 42.5, 45.5, 46.0, 46.5, 47.5, 48.0, 48.5, 49.5, 50.0, 51.0, 53.0, 53.5,
            55.5, 57.5, 58.0,
        ],
    ),
];

#[test]
fn the_eyes_0_3_16_had_something_to_tell_of_have_nothing_to_tell_of() {
    let every = every();
    let mut found = Vec::new();
    let mut count = 0;
    for (name, at) in TOLD_IN_0_3_16 {
        let (_, eye) = every.iter().find(|(each, _)| each == name).expect(name);
        found.extend(swept(&[(name.to_string(), eye.clone())], at));
        count += at.len();
    }
    assert_eq!(count, 159);
    assert!(found.is_empty(), "{} told of:\n{}", found.len(), found.join("\n"));
}

#[test]
fn every_preset_sews_with_nothing_to_tell_of_from_3_to_60_mm() {
    let found = swept(&presets(), &sizes(3.0));
    assert!(found.is_empty(), "{} told of:\n{}", found.len(), found.join("\n"));
}

#[test]
fn every_style_in_one_thread_sews_with_nothing_to_tell_of_from_3_to_60_mm() {
    let found = swept(&styles(IrisShading::Solid), &sizes(3.0));
    assert!(found.is_empty(), "{} told of:\n{}", found.len(), found.join("\n"));
}

#[test]
fn every_style_shaded_out_sews_with_nothing_to_tell_of_from_3_to_60_mm() {
    let found = swept(&styles(IrisShading::Outward), &sizes(3.0));
    assert!(found.is_empty(), "{} told of:\n{}", found.len(), found.join("\n"));
}

#[test]
fn every_style_shaded_in_sews_with_nothing_to_tell_of_from_3_to_60_mm() {
    let found = swept(&styles(IrisShading::Inward), &sizes(3.0));
    assert!(found.is_empty(), "{} told of:\n{}", found.len(), found.join("\n"));
}

#[test]
fn every_style_with_a_level_slit_or_a_bar_sews_with_nothing_to_tell_of_from_3_to_60_mm() {
    let mut eyes = pupils(PupilShape::HorizontalSlit);
    eyes.extend(pupils(PupilShape::RoundedRectangle));
    let found = swept(&eyes, &sizes(3.0));
    assert!(found.is_empty(), "{} told of:\n{}", found.len(), found.join("\n"));
}

#[test]
#[ignore = "some ten minutes: every eye every half millimetre"]
fn every_eye_sews_with_nothing_to_tell_of_every_half_millimetre_from_3_to_60_mm() {
    let found = swept(&every(), &sizes(0.5));
    assert!(found.is_empty(), "{} told of:\n{}", found.len(), found.join("\n"));
}
