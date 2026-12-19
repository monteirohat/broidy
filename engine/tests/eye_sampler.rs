//! The eye sampler: a design to sew on a machine, with an eye of each
//! style at five sizes, one at each of its levels of detail (3.5 mm the
//! smaller way, its dark part alone; 6, no white and one highlight; 10,
//! its main parts; 14, the iris's rim and a third band; 18, a fourth
//! band, and fibers where it has them), each preset as it comes, an iris in each of its
//! patterns with its inner ring and a pupil of each of the two shapes
//! 0.3.17 brought, each expression with an eyebrow, and a pair of eyes
//! with all of those (since 0.3.17).
//! It's kept in `docs/samples/eye-sampler.svg` as the engine writes it,
//! and this keeps the file in step with what the engine makes of it:
//! read back, each is the eye it was, each part where the engine makes
//! it now, and sewn again it has the stitches it had. (Not to the last
//! figure: an eye's parts are worked out with sines and powers that
//! don't come out the same to the last place on every system; their
//! points are put on a 2048th of a millimetre, so each part comes out
//! the same on every system to a fiftieth of a millimetre of the file,
//! and its stitches to within 3%.)
//!
//! It's in a hoop of 200 by 300 mm: a hoop of 160 by 260 doesn't hold an
//! eye of each style at 18 mm beside its smaller ones with the rest.
//!
//! Run with `BROIDY_SAMPLES=write` to write the file anew.

use std::collections::BTreeMap;

use broidy_engine::geom::{Rect, Transform, pt};
use broidy_engine::model::smart::SmartKind;
use broidy_engine::model::{
    Design, Expression, Eye, EyePair, EyePart, EyePreset, EyeStyle, Hoop, IrisPattern, PupilShape,
};
use broidy_engine::{checks, io, plan};

/// The sizes the styles are shown at, the smaller way across, mm: one at
/// each level of detail.
const LEVELS: [f64; 5] = [3.5, 6.0, 10.0, 14.0, 18.0];
/// How large the eyes with a pattern, a new pupil and an expression are,
/// the smaller way across, mm.
const PATTERNED: f64 = 20.0;
const PUPILLED: f64 = 18.0;
const EXPRESSED: f64 = 12.0;
/// How much room there is between two eyes of a row and two rows, mm.
const GAP: f64 = 4.0;
const ROW_GAP: f64 = 4.0;
const HOOP: (f64, f64) = (200.0, 300.0);

/// An eye made larger or smaller to be `across` the smaller way.
fn sized(eye: &Eye, across: f64) -> Eye {
    let times = across / eye.width.min(eye.height);
    on_grain(eye.transformed(Transform::scale(times, times).about(eye.at)))
}

/// A number to a 1024th: read back from the file, it's the number
/// written, to the last place.
fn grain(v: f64) -> f64 {
    (v * 1024.0).round() / 1024.0
}

/// An eye where it is and as large, to a 1024th of a millimetre.
fn on_grain(mut eye: Eye) -> Eye {
    (eye.at, eye.width, eye.height) = (
        pt(grain(eye.at.x), grain(eye.at.y)),
        grain(eye.width),
        grain(eye.height),
    );
    eye
}

/// An eye or a pair where it is and as large, to a 1024th of a
/// millimetre (a pair's eyes as large and as far apart).
fn kind_on_grain(kind: SmartKind) -> SmartKind {
    match kind {
        SmartKind::Eye(eye) => SmartKind::Eye(on_grain(eye)),
        SmartKind::EyePair(mut pair) => {
            pair.at = pt(grain(pair.at.x), grain(pair.at.y));
            pair.separation = grain(pair.separation);
            pair.eye = on_grain(pair.eye);
            SmartKind::EyePair(pair)
        }
        other => other,
    }
}

/// What an eye or a pair takes up on the cloth, all its parts.
fn bounds(kind: &SmartKind) -> Rect {
    let made = match kind {
        SmartKind::Eye(eye) => vec![eye.made()],
        SmartKind::EyePair(pair) => pair.made().into(),
        _ => Vec::new(),
    };
    (made.iter().flat_map(|made| &made.parts)).fold(Rect::EMPTY, |all, (_, object)| all.union(object.bounds()))
}

/// Its eye: an eye's own, a pair's right one; its style and size.
fn eye_of(kind: &SmartKind) -> &Eye {
    match kind {
        SmartKind::Eye(eye) => eye,
        SmartKind::EyePair(pair) => &pair.eye,
        _ => panic!("an eye or a pair"),
    }
}

/// What the panel calls a pattern and a pupil's shape.
fn pattern_name(pattern: IrisPattern) -> &'static str {
    match pattern {
        IrisPattern::Solid => "Solid",
        IrisPattern::Radial => "Radial",
        IrisPattern::NaturalFibres => "Natural Fibres",
        IrisPattern::Spiral => "Spiral",
        IrisPattern::TwoTone => "Two-Tone",
        IrisPattern::IrregularFibres => "Irregular Fibres",
    }
}

fn shape_name(shape: PupilShape) -> &'static str {
    match shape {
        PupilShape::Round => "Round",
        PupilShape::Oval => "Oval",
        PupilShape::Slit => "Slit",
        PupilShape::HorizontalSlit => "Horizontal Slit",
        PupilShape::RoundedRectangle => "Rounded Rectangle",
    }
}

/// The sampler's rows, each its eyes (and its pair) by name, from the
/// left.
fn rows() -> Vec<Vec<(String, SmartKind)>> {
    let mut rows: Vec<Vec<(String, SmartKind)>> = (eye_rows().into_iter())
        .map(|row| {
            (row.into_iter())
                .map(|(name, eye)| (name, SmartKind::Eye(eye)))
                .collect()
        })
        .collect();
    // A pair: a cartoon's eyes, happy, with eyebrows, natural fibres and an
    // inner ring, each as the eye alone is in its row.
    let mut eye = sized(
        &Eye::of(EyeStyle::Cartoon).with_iris_pattern(IrisPattern::NaturalFibres),
        PATTERNED,
    );
    eye.inner_ring = true;
    (eye.expression, eye.expression_intensity) = (Some(Expression::Happy), Some(1.0));
    let mut brow = eye.eyebrow_sewn();
    brow.on = true;
    eye.eyebrow = Some(brow);
    rows.push(vec![(
        "Cartoon pair, Happy, Natural Fibres".to_string(),
        SmartKind::EyePair(EyePair::of(&eye)),
    )]);
    rows
}

/// The sampler's rows of eyes alone, each by name, from the left.
fn eye_rows() -> Vec<Vec<(String, Eye)>> {
    let mut rows = Vec::new();
    // A row for each style, from the smallest to the largest.
    for style in EyeStyle::ALL {
        rows.push(
            (LEVELS.iter())
                .map(|across| (format!("{style:?} {across} mm"), sized(&Eye::of(style), *across)))
                .collect(),
        );
    }
    // The presets, each as it comes, in two rows.
    let presets: Vec<(String, Eye)> = (EyePreset::ALL.iter())
        .map(|preset| (preset.name().to_string(), preset.eye(pt(0.0, 0.0))))
        .collect();
    rows.push(presets[..8].to_vec());
    rows.push(presets[8..].to_vec());
    // A cartoon's iris in each pattern, its inner ring on; and the
    // pupils 0.3.17 brought.
    let cartoon = Eye::of(EyeStyle::Cartoon);
    let mut row: Vec<(String, Eye)> = (IrisPattern::ALL.into_iter())
        .filter(|pattern| *pattern != IrisPattern::Solid)
        .map(|pattern| {
            let mut eye = sized(&cartoon.with_iris_pattern(pattern), PATTERNED);
            eye.inner_ring = true;
            (format!("Cartoon, {}", pattern_name(pattern)), eye)
        })
        .collect();
    for shape in [PupilShape::HorizontalSlit, PupilShape::RoundedRectangle] {
        let eye = sized(&cartoon.with_pupil_shape(shape), PUPILLED);
        row.push((format!("Cartoon, {}", shape_name(shape)), eye));
    }
    rows.push(row);
    // Each expression but Neutral, as strongly as it goes, with an
    // eyebrow.
    rows.push(
        (Expression::ALL.into_iter())
            .filter(|expression| *expression != Expression::Neutral)
            .map(|expression| {
                let mut eye = sized(&cartoon, EXPRESSED);
                (eye.expression, eye.expression_intensity) = (Some(expression), Some(1.0));
                let mut brow = eye.eyebrow_sewn();
                brow.on = true;
                eye.eyebrow = Some(brow);
                (format!("Cartoon, {expression:?}"), eye)
            })
            .collect(),
    );
    rows
}

/// The sampler: its rows one under the other, each eye in its row from
/// the left, the whole about the hoop's middle; each an eye still (a
/// smart object, to set otherwise once it's opened).
fn sampler() -> Design {
    let mut design = Design::new("Eye sampler");
    design.hoop = Hoop::new(HOOP.0, HOOP.1);
    // (Its threads grouped: one eye after another, it would change
    // thread more than a machine takes.)
    design.settings.group_threads = true;
    let names: BTreeMap<String, String> = (EyePart::ALL.iter())
        .map(|part| (part.key().to_string(), part.name().to_string()))
        .collect();
    let rows = rows();
    let sizes: Vec<Vec<Rect>> = (rows.iter())
        .map(|row| row.iter().map(|(_, kind)| bounds(kind)).collect())
        .collect();
    let tall = |row: &[Rect]| row.iter().map(|each| each.height()).fold(0.0, f64::max);
    let wide = |row: &[Rect]| row.iter().map(|each| each.width()).sum::<f64>() + GAP * (row.len() - 1) as f64;
    let all = sizes.iter().map(|row| tall(row)).sum::<f64>() + ROW_GAP * (rows.len() - 1) as f64;
    let mut top = -all / 2.0;
    for (row, sized) in rows.into_iter().zip(&sizes) {
        let middle = top + tall(sized) / 2.0;
        let mut left = -wide(sized) / 2.0;
        for ((name, kind), taken) in row.into_iter().zip(sized) {
            let to = pt(left + taken.width() / 2.0, middle);
            let kind = kind_on_grain(kind.transformed(Transform::translate(to - taken.center())));
            design.add_smart(kind, &name, names.clone()).expect("an eye made");
            left += taken.width() + GAP;
        }
        top += tall(sized) + ROW_GAP;
    }
    design
}

/// Where the sampler's file is.
fn file() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/samples/eye-sampler.svg")
}

#[test]
fn the_eye_sampler_is_kept_as_the_engine_makes_it_and_sews_as_it_did() {
    let design = sampler();
    if std::env::var_os("BROIDY_SAMPLES").is_some_and(|asked| asked == "write") {
        std::fs::write(file(), io::design_to_svg(&design)).expect("the sampler's file written");
    }
    let kept = std::fs::read_to_string(file())
        .expect("docs/samples/eye-sampler.svg")
        .replace("\r\n", "\n");

    // Read back, it's the design it was: each eye an eye still and the
    // pair a pair, by its name, of its style and at its size.
    let (read, said) = io::design_from_svg(kept.as_bytes(), "", &Default::default()).expect("a design");
    assert!(said.is_empty(), "{said:?}");
    let eyes: Vec<(String, SmartKind)> = (read.groups.iter())
        .filter_map(|group| Some((group.name.clone(), group.smart.as_ref()?.of.clone())))
        .collect();
    let made: Vec<(String, SmartKind)> = rows().into_iter().flatten().collect();
    assert_eq!(eyes.len(), made.len());
    assert_eq!(eyes.len(), STITCHES.len());
    for ((name, kind), (wanted, like)) in eyes.iter().zip(&made) {
        assert_eq!(name, wanted);
        assert_eq!(std::mem::discriminant(kind), std::mem::discriminant(like), "{name}");
        let (eye, like) = (eye_of(kind), eye_of(like));
        assert!(
            eye.style == like.style && (eye.width - like.width).abs() < 1e-9 && (eye.height - like.height).abs() < 1e-9,
            "{name}"
        );
    }
    // Each set as the engine sets it now, and each part as it's made
    // now, to a fiftieth of a millimetre: else the file isn't in step,
    // and BROIDY_SAMPLES=write writes it anew.
    let set = |design: &Design| -> Vec<SmartKind> {
        (design.groups.iter())
            .filter_map(|group| Some(group.smart.as_ref()?.of.clone()))
            .collect()
    };
    assert_eq!(set(&read), set(&design), "BROIDY_SAMPLES=write writes the file anew");
    assert_eq!(read.objects.len(), design.objects.len());
    for (kept, made) in read.objects.iter().zip(&design.objects) {
        let (one, other) = (kept.path.bounds(), made.path.bounds());
        assert!(
            kept.name == made.name
                && kept.stitch.kind() == made.stitch.kind()
                && kept.thread == made.thread
                && one.min.distance(other.min) < 0.02
                && one.max.distance(other.max) < 0.02,
            "{}: {} in {:?} at {one:?} in the file, and {} in {:?} at {other:?} made now \
             (BROIDY_SAMPLES=write writes the file anew)",
            kept.name,
            kept.stitch.kind(),
            kept.thread,
            made.stitch.kind(),
            made.thread,
        );
    }
    // What it shows: every level of detail, the lid's shading on the
    // person's eyes, a pattern and an inner ring, the two new pupils,
    // eyebrows over the eyes with an expression, and all of those on both
    // eyes of the pair.
    let eye = |name: &str| -> Eye {
        let (_, kind) = eyes.iter().find(|(each, _)| each == name).expect(name);
        eye_of(kind).clone()
    };
    let parts = |name: &str| -> Vec<EyePart> { eye(name).made().parts.iter().map(|(part, _)| *part).collect() };
    assert!(!parts("Realistic 3.5 mm").contains(&EyePart::Sclera));
    assert!(parts("Realistic 10 mm").contains(&EyePart::LidShading));
    assert!(parts("Realistic 14 mm").contains(&EyePart::Limbus));
    let keys = |name: &str| eye(name).made().keys();
    assert!(keys("Realistic 14 mm").contains(&"iris-3") && !keys("Realistic 14 mm").contains(&"iris-4"));
    assert!(keys("Realistic 18 mm").contains(&"iris-4"));
    for pattern in ["Radial", "Natural Fibres", "Spiral", "Two-Tone", "Irregular Fibres"] {
        let parts = parts(&format!("Cartoon, {pattern}"));
        assert!(
            parts.contains(&EyePart::Fibers) && parts.contains(&EyePart::InnerRing),
            "{pattern}"
        );
    }
    for expression in ["Happy", "Sad", "Angry", "Surprised", "Sleepy", "Curious", "Friendly"] {
        assert!(
            parts(&format!("Cartoon, {expression}")).contains(&EyePart::Eyebrow),
            "{expression}"
        );
    }
    let pair = (eyes.iter())
        .find_map(|(_, kind)| match kind {
            SmartKind::EyePair(pair) => Some(pair.clone()),
            _ => None,
        })
        .expect("a pair");
    for made in pair.made() {
        let parts: Vec<EyePart> = made.parts.iter().map(|(part, _)| *part).collect();
        for part in [EyePart::Fibers, EyePart::InnerRing, EyePart::Eyebrow] {
            assert!(parts.contains(&part), "{part:?}");
        }
    }

    // Sewn: all of it in the hoop, nothing to tell of, and as many
    // stitches in each eye as it had (within a little: the arithmetic
    // isn't the same to the last place on every computer).
    let sewn = plan::plan(&read);
    assert!(sewn.notes.is_empty(), "{:?}", sewn.notes);
    let hoop = Rect::new(pt(-HOOP.0 / 2.0, -HOOP.1 / 2.0), pt(HOOP.0 / 2.0, HOOP.1 / 2.0));
    let bounds = sewn.bounds();
    assert!(hoop.contains(bounds.min) && hoop.contains(bounds.max), "{bounds:?}");
    let issues = checks::check(&read, &sewn);
    assert!(issues.is_empty(), "{issues:?}");
    let counts = sewn.object_stitches();
    let now: Vec<usize> = (read.groups.iter())
        .filter(|group| group.smart.is_some())
        .map(|group| {
            (read.smart_members(group.id).iter())
                .map(|id| counts.get(id).copied().unwrap_or(0))
                .sum()
        })
        .collect();
    let all = &now;
    for (((name, _), had), now) in eyes.iter().zip(STITCHES).zip(all) {
        let (had, sewn) = (had as f64, *now as f64);
        assert!(
            (sewn - had).abs() <= had * 0.03,
            "{name}: {sewn} stitches, and it had {had} (all of them now: {all:?})"
        );
    }
}

/// How many stitches each eye had, row by row.
const STITCHES: [usize; 66] = [
    35, 127, 302, 543, 818, // Cute
    34, 233, 440, 650, 943, // Animal
    35, 244, 486, 698, 927, // Cartoon
    48, 225, 798, 1387, 2207, // Realistic
    34, 213, 428, 900, 1163, // Anime
    34, 223, 480, 804, 1231, // Cat
    83, 126, 194, 261, 331, // Sleeping
    70, 128, 101, 161, 397, 595, 765, 662, // Tiny Teddy Bear to Princess Eye
    1484, 2825, 1042, 859, 529, 466, 142, 75, // Realistic Brown to Sleeping Bunny
    1257, 1237, 1235, 1165, 1216, 1055,
    1111, // Radial, Natural Fibres, Spiral, Two-Tone, Irregular Fibres; Horizontal Slit, Rounded Rectangle
    743, 747, 666, 762, 673, 788, 743,  // Happy, Sad, Angry, Surprised, Sleepy, Curious, Friendly
    3212, // A cartoon pair, happy, with eyebrows and natural fibres
];
