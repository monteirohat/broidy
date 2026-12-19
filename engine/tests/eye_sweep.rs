//! Every eye style and preset made at sizes from 3 to 60 mm the smaller
//! way and sewn, with nothing the checks tell of: not too dense, no fill
//! too narrow, no run too short, no gap (since 0.3.17). A style is swept
//! with an iris in one thread and shaded in or out, with what it has
//! besides as it can have it: fibers, lashes under it and a lid crease;
//! and, an open eye, with a level slit and a bar for a pupil, and with an
//! iris in each of its patterns with an inner ring and the line round its
//! rim, and with its texture set at both ends of what it can be; and with
//! each expression, as strongly as it goes and half as strongly, its
//! eyebrow on, which every three millimetres tell of nothing and every
//! half millimetre of the eleven of `TOLD_WITH_AN_EXPRESSION` alone.
//!
//! 0.3.16 had something to tell of in 159 of them at sizes a half
//! millimetre apart, 95 too dense, 70 with a run too short, one with a
//! fill too narrow; they're listed below, each style or preset with the
//! sizes it had them at, and none has any now. The rest are swept every
//! three millimetres; every half millimetre, as the 159 were found, by
//! `cargo test -p broidy-engine --release --test eye_sweep -- --ignored`
//! (some quarter of an hour).

use broidy_engine::checks;
use broidy_engine::geom::{Transform, pt};
use broidy_engine::model::{
    Design, Expression, Eye, EyePreset, EyeStyle, FIBRE_LENGTH, FIBRE_SPACING, Hoop, IrisPattern, IrisShading,
    LIMBUS_WIDTH, PupilShape, SPIRAL_MOST,
};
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

/// Every open style with an iris, in each pattern but none, shaded
/// `shading`, with an inner ring and the line round its rim (since
/// 0.3.17): "Cartoon Spiral Outward rings".
fn patterns(shading: IrisShading) -> Vec<(String, Eye)> {
    let mut all = Vec::new();
    for style in EyeStyle::ALL
        .iter()
        .filter(|style| style.open() && Eye::of(**style).iris)
    {
        for pattern in IrisPattern::ALL.into_iter().filter(|each| *each != IrisPattern::Solid) {
            let mut eye = Eye::of(*style).with_iris_pattern(pattern);
            eye.iris_shading = shading;
            (eye.inner_ring, eye.limbus) = (true, true);
            all.push((format!("{style:?} {pattern:?} {shading:?} rings"), eye));
        }
    }
    all
}

/// Every pattern but none in a person's and a cartoon's eye, its texture
/// set at one end of what it's let be or the other, the line round its
/// rim as wide or as thin as it's let be (since 0.3.17): "Realistic
/// Spiral most".
fn textures() -> Vec<(String, Eye)> {
    let mut all = Vec::new();
    for style in [EyeStyle::Realistic, EyeStyle::Cartoon] {
        for pattern in IrisPattern::ALL.into_iter().filter(|each| *each != IrisPattern::Solid) {
            let made = Eye::of(style).with_iris_pattern(pattern);
            let mut most = made.clone();
            (most.texture_amount, most.texture_variation) = (Some(1.0), Some(1.0));
            (most.fibre_spacing, most.fibre_length) = (Some(FIBRE_SPACING.0), Some(FIBRE_LENGTH.1));
            (most.spiral_turn, most.limbus_width, most.limbus) = (Some(SPIRAL_MOST), Some(LIMBUS_WIDTH.1), true);
            most.inner_ring = true;
            let mut least = made;
            (least.texture_amount, least.texture_variation) = (Some(0.1), Some(0.0));
            (least.fibre_spacing, least.fibre_length) = (Some(FIBRE_SPACING.1), Some(FIBRE_LENGTH.0));
            (least.spiral_turn, least.limbus_width, least.limbus) = (Some(-SPIRAL_MOST), Some(LIMBUS_WIDTH.0), true);
            all.push((format!("{style:?} {pattern:?} most"), most));
            all.push((format!("{style:?} {pattern:?} least"), least));
        }
    }
    all
}

/// Every open style with each expression but Neutral, at `intensity`,
/// its eyebrow on as it comes (since 0.3.17): "Cartoon Happy 1".
fn expressions(intensity: f64) -> Vec<(String, Eye)> {
    let mut all = Vec::new();
    for style in EyeStyle::ALL.iter().filter(|style| style.open()) {
        for expression in Expression::ALL.into_iter().filter(|each| *each != Expression::Neutral) {
            let mut eye = Eye::of(*style);
            (eye.expression, eye.expression_intensity) = (Some(expression), Some(intensity));
            let mut brow = eye.eyebrow_sewn();
            brow.on = true;
            eye.eyebrow = Some(brow);
            all.push((format!("{style:?} {expression:?} {intensity}"), eye));
        }
    }
    all
}

/// Every open style with a level slit and with a bar, at each expression
/// that makes its pupil larger or smaller, as strongly as it goes (since
/// 0.3.17): "Anime RoundedRectangle Curious".
fn expressed_pupils() -> Vec<(String, Eye)> {
    let mut all = Vec::new();
    for (name, eye) in pupils(PupilShape::HorizontalSlit)
        .into_iter()
        .chain(pupils(PupilShape::RoundedRectangle))
    {
        for expression in [
            Expression::Happy,
            Expression::Angry,
            Expression::Surprised,
            Expression::Curious,
            Expression::Friendly,
        ] {
            let mut eye = eye.clone();
            (eye.expression, eye.expression_intensity) = (Some(expression), Some(1.0));
            all.push((format!("{name} {expression:?}"), eye));
        }
    }
    all
}

fn every() -> Vec<(String, Eye)> {
    let mut all = presets();
    for shading in IrisShading::ALL {
        all.extend(styles(shading));
    }
    for shape in [PupilShape::HorizontalSlit, PupilShape::RoundedRectangle] {
        all.extend(pupils(shape));
    }
    for shading in IrisShading::ALL {
        all.extend(patterns(shading));
    }
    all.extend(textures());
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

/// What a level slit or a bar with an expression has to tell of every
/// three millimetres, left as found (since 0.3.17, when the pupils and the
/// expressions were first swept together): ten slivers of cloth between
/// two fills with a satin over the cloth between them, which the checks
/// count as bare (a person's white and inmost band where its expression
/// stops the band short of the lid, an anime eye's second light and a fill
/// band, a person's level slit and its iris's edge at 51 mm), three more
/// by a bar in a person's iris, and one a hair over the density by an
/// anime eye's level slit. Each by its name and size.
const TOLD_WITH_A_PUPIL_EXPRESSED: &[(&str, f64)] = &[
    ("Realistic HorizontalSlit Happy", 9.0),
    ("Realistic HorizontalSlit Angry", 9.0),
    ("Realistic HorizontalSlit Curious", 51.0),
    ("Realistic HorizontalSlit Friendly", 9.0),
    ("Anime HorizontalSlit Angry", 42.0),
    ("Anime HorizontalSlit Angry", 45.0),
    ("Anime HorizontalSlit Angry", 48.0),
    ("Anime HorizontalSlit Angry", 51.0),
    ("Anime HorizontalSlit Angry", 54.0),
    ("Anime HorizontalSlit Surprised", 48.0),
    ("Anime HorizontalSlit Surprised", 51.0),
    ("Realistic RoundedRectangle Happy", 15.0),
    ("Realistic RoundedRectangle Angry", 9.0),
    ("Realistic RoundedRectangle Surprised", 9.0),
];

/// (A bar made larger by an expression in a shaded iris was too dense
/// where its inmost band, a satin round it, gathered its stitches under
/// the bar's straight edges: an anime eye's from 20 to 24 mm, Curious, 23.1
/// thread per mm² at 20.)
#[test]
fn every_level_slit_and_bar_with_an_expression_sizing_its_pupil_tells_of_nothing_but_the_fourteen_known() {
    let found = swept(&expressed_pupils(), &sizes(3.0));
    let known = |found: &String| {
        (TOLD_WITH_A_PUPIL_EXPRESSED.iter()).any(|(name, across)| found.starts_with(&format!("{name} at {across}: ")))
    };
    let new: Vec<_> = found.iter().filter(|found| !known(found)).collect();
    assert!(
        new.is_empty(),
        "{} told of besides:\n{}",
        new.len(),
        (new.iter().map(|each| each.as_str())).collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn every_iris_pattern_in_one_thread_with_its_rings_sews_with_nothing_to_tell_of_from_3_to_60_mm() {
    let found = swept(&patterns(IrisShading::Solid), &sizes(3.0));
    assert!(found.is_empty(), "{} told of:\n{}", found.len(), found.join("\n"));
}

/// (Shaded out: shaded in is the same stitches, its threads the other way
/// round, and every half millimetre sweeps it too.)
#[test]
fn every_iris_pattern_shaded_with_its_rings_sews_with_nothing_to_tell_of_from_3_to_60_mm() {
    let found = swept(&patterns(IrisShading::Outward), &sizes(3.0));
    assert!(found.is_empty(), "{} told of:\n{}", found.len(), found.join("\n"));
}

#[test]
fn every_iris_pattern_with_its_texture_set_at_its_ends_sews_with_nothing_to_tell_of_from_3_to_60_mm() {
    let found = swept(&textures(), &sizes(3.0));
    assert!(found.is_empty(), "{} told of:\n{}", found.len(), found.join("\n"));
}

#[test]
fn every_expression_as_strongly_as_it_goes_with_an_eyebrow_sews_with_nothing_to_tell_of_from_3_to_60_mm() {
    let found = swept(&expressions(1.0), &sizes(3.0));
    assert!(found.is_empty(), "{} told of:\n{}", found.len(), found.join("\n"));
}

#[test]
#[ignore = "some quarter of an hour in release: every eye every half millimetre"]
fn every_eye_sews_with_nothing_to_tell_of_every_half_millimetre_from_3_to_60_mm() {
    let found = swept(&every(), &sizes(0.5));
    assert!(found.is_empty(), "{} told of:\n{}", found.len(), found.join("\n"));
}

/// The eyes with an expression that have something to tell of at sizes a
/// half millimetre apart, of the 9,660 swept so (since 0.3.17): a stitch
/// alone at a corner of the white or of the iris the lid's narrowed, a
/// hair over the density, two lights a little under 1 mm apart. Each by
/// its name and size.
const TOLD_WITH_AN_EXPRESSION: &[(&str, f64)] = &[
    ("Anime Sleepy 0.5", 16.0),
    ("Anime Sleepy 0.5", 16.5),
    ("Anime Surprised 1", 14.5),
    ("Anime Friendly 1", 57.5),
    ("Cartoon Happy 1", 13.0),
    ("Cartoon Happy 1", 14.0),
    ("Cat Surprised 0.5", 32.0),
    ("Cat Happy 1", 53.0),
    ("Cat Happy 1", 53.5),
    ("Realistic Curious 0.5", 41.0),
    ("Realistic Sleepy 1", 58.5),
];

#[test]
#[ignore = "some five minutes in release: every expression every half millimetre"]
fn every_expression_tells_of_nothing_every_half_millimetre_but_the_eleven_known() {
    let mut eyes = expressions(1.0);
    eyes.extend(expressions(0.5));
    let found = swept(&eyes, &sizes(0.5));
    let known = |found: &String| {
        (TOLD_WITH_AN_EXPRESSION.iter()).any(|(name, across)| found.starts_with(&format!("{name} at {across}: ")))
    };
    let new: Vec<_> = found.iter().filter(|found| !known(found)).collect();
    assert!(
        new.is_empty(),
        "{} told of besides:\n{}",
        new.len(),
        (new.iter().map(|each| each.as_str())).collect::<Vec<_>>().join("\n")
    );
}
