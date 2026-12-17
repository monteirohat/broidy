//! The flower sampler: a design to sew on a machine, with a flower of
//! each style at each of six sizes, from 5 to 35 mm across, to see what
//! each comes to at each size. It's kept in
//! `docs/samples/flower-sampler.svg` as the engine writes it, and this
//! keeps the file in step with what the engine makes of it: read back,
//! each is the flower it was, each part where the engine makes it now,
//! and sewn again it has the stitches it had. (Not to the last figure:
//! a flower's parts are worked out with sines and powers that don't
//! come out the same to the last place on every system, where the Flow
//! Run sampler's shapes are whole numbers; and where a sliver of cloth
//! between two petals is filled or not, that last place can tip it: the
//! 35 mm forget-me-not's second and third petals reach up to 0.53 mm
//! further on Linux and Windows than on the Mac, which wrote the file,
//! as the same flower made a millionth of a millionth of a millimetre
//! larger does on the Mac. Making it the same everywhere is for 0.3.16.)
//!
//! Run with `BROIDY_SAMPLES=write` to write the file anew.

use std::collections::BTreeMap;

use broidy_engine::geom::{Rect, pt};
use broidy_engine::model::smart::SmartKind;
use broidy_engine::model::{Design, Flower, FlowerPart, FlowerStyle, Hoop};
use broidy_engine::{checks, io, plan};

/// How large across each column's flowers are, mm, and how much room
/// there is between two columns and two rows.
const SIZES: [f64; 6] = [5.0, 8.0, 12.0, 18.0, 25.0, 35.0];
const GAP: f64 = 4.0;
const ROW_GAP: f64 = 8.0;

/// The sampler: a row for each style, its flowers from the smallest at
/// the left to the largest, in a hoop of 160 by 260 mm, each a flower
/// still (a smart object, to set otherwise once it's opened).
fn sampler() -> Design {
    let mut design = Design::new("Flower sampler");
    design.hoop = Hoop::new(160.0, 260.0);
    let wide = SIZES.iter().sum::<f64>() + GAP * (SIZES.len() - 1) as f64;
    let tall = SIZES[5] * 5.0 + ROW_GAP * 4.0;
    let names: BTreeMap<String, String> = (FlowerPart::ALL.iter())
        .map(|part| (part.key().to_string(), part.name().to_string()))
        .collect();
    for (row, style) in FlowerStyle::ALL.into_iter().enumerate() {
        let y = -tall / 2.0 + SIZES[5] / 2.0 + row as f64 * (SIZES[5] + ROW_GAP);
        let mut left = -wide / 2.0;
        for size in SIZES {
            let at = pt(left + size / 2.0, y);
            let flower = Flower::in_box(style, at, size, size);
            let name = format!("{} {size} mm", style_name(style));
            design
                .add_smart(SmartKind::Flower(flower), &name, names.clone())
                .expect("a flower made");
            left += size + GAP;
        }
    }
    design
}

fn style_name(style: FlowerStyle) -> &'static str {
    match style {
        FlowerStyle::Daisy => "Daisy",
        FlowerStyle::Wildflower => "Wildflower",
        FlowerStyle::ForgetMeNot => "Forget-me-not",
        FlowerStyle::CherryBlossom => "Cherry Blossom",
        FlowerStyle::Sunflower => "Sunflower",
    }
}

/// Where the sampler's file is.
fn file() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/samples/flower-sampler.svg")
}

#[test]
fn the_flower_sampler_is_kept_as_the_engine_makes_it_and_sews_as_it_did() {
    let design = sampler();
    if std::env::var_os("BROIDY_SAMPLES").is_some_and(|asked| asked == "write") {
        std::fs::write(file(), io::design_to_svg(&design)).expect("the sampler's file written");
    }
    let kept = std::fs::read_to_string(file())
        .expect("docs/samples/flower-sampler.svg")
        .replace("\r\n", "\n");

    // Read back, it's the design it was: thirty flowers, each a flower
    // still, of its style and at its size.
    let (read, said) = io::design_from_svg(kept.as_bytes(), "", &Default::default()).expect("a design");
    assert!(said.is_empty(), "{said:?}");
    let flowers: Vec<(String, Flower)> = (read.groups.iter())
        .filter_map(|group| match &group.smart.as_ref()?.of {
            SmartKind::Flower(flower) => Some((group.name.clone(), flower.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(flowers.len(), 30);
    for (k, (name, flower)) in flowers.iter().enumerate() {
        let (style, size) = (FlowerStyle::ALL[k / 6], SIZES[k % 6]);
        assert_eq!(*name, format!("{} {size} mm", style_name(style)));
        assert_eq!(
            (flower.style, flower.width, flower.height),
            (style, size, size),
            "{name}"
        );
    }
    // Each set as the engine sets it now, and each part as it's made
    // now, to a millimetre (a sliver filled or not, above): else the
    // file isn't in step, and BROIDY_SAMPLES=write writes it anew.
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
                && one.min.distance(other.min) < 1.0
                && one.max.distance(other.max) < 1.0,
            "{}: {} in {:?} at {one:?} in the file, and {} in {:?} at {other:?} made now \
             (BROIDY_SAMPLES=write writes the file anew)",
            kept.name,
            kept.stitch.kind(),
            kept.thread,
            made.stitch.kind(),
            made.thread,
        );
    }

    // Sewn: all of it in the hoop, nothing to tell of, and as many
    // stitches in each flower as it had (within a little: the
    // arithmetic isn't the same to the last place on every computer).
    let sewn = plan::plan(&read);
    assert!(sewn.notes.is_empty(), "{:?}", sewn.notes);
    let hoop = Rect::new(pt(-80.0, -130.0), pt(80.0, 130.0));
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
    for (((name, _), had), now) in flowers.iter().zip(STITCHES).zip(all) {
        let (had, sewn) = (had as f64, *now as f64);
        assert!(
            (sewn - had).abs() <= had * 0.03,
            "{name}: {sewn} stitches, and it had {had} (all of them now: {all:?})"
        );
    }
}

/// How many stitches each flower had, a row for each style, from the
/// smallest to the largest.
const STITCHES: [usize; 30] = [
    34, 102, 264, 593, 851, 1441, // Daisy
    36, 53, 84, 132, 192, 287, // Wildflower
    106, 149, 271, 753, 1263, 2133, // Forget-me-not
    106, 250, 427, 763, 1299, 2243, // Cherry Blossom
    49, 140, 282, 807, 1268, 1835, // Sunflower
];
