//! The Flow Run sampler: a design to sew on a machine, with a swatch of
//! every pattern and every way strokes can be told to go. It's kept in
//! `docs/samples/flow-run-sampler.svg` as the engine writes it, and this
//! keeps the file in step with what the engine makes of it: sewn again,
//! each swatch has the stitches it had.
//!
//! Run with `BROIDY_SAMPLES=write` to write the file anew.

use broidy_engine::geom::{Path, Point, Rect, pt};
use broidy_engine::model::{
    Color, Design, FlowDirection, FlowJoin, FlowPattern, FlowPreset, FlowStitch, Hoop, Object, Stitch,
};
use broidy_engine::{io, plan};
use std::f64::consts::TAU;

/// A swatch is this wide and tall, mm, with this much between two.
const SWATCH: f64 = 40.0;
const GAP: f64 = 10.0;

/// A star of five points in a swatch about `at`.
fn star(at: Point) -> Path {
    let d: Vec<String> = (0..10)
        .map(|k| {
            let reach = if k % 2 == 0 { SWATCH / 2.0 } else { SWATCH / 5.0 };
            let corner = at + Point::from_angle(TAU * f64::from(k) / 10.0 - TAU / 4.0) * reach;
            format!("{} {:.3} {:.3}", if k == 0 { "M" } else { "L" }, corner.x, corner.y)
        })
        .collect();
    Path::from_svg(&format!("{} Z", d.join(" "))).expect("a star")
}

/// The sampler: twelve swatches, three across and four down, in a hoop
/// of 160 by 260 mm, all of one thread.
fn sampler() -> Design {
    let mut design = Design::new("Flow Run sampler");
    design.hoop = Hoop::new(160.0, 260.0);
    let thread = Color::rgb(0x5A, 0x3A, 0x22);
    let place = |k: usize| {
        let (column, row) = ((k % 3) as f64, (k / 3) as f64);
        pt((column - 1.0) * (SWATCH + GAP), (row - 1.5) * (SWATCH + GAP))
    };
    // A line across a swatch, from its left to its right, bowed.
    let bow = |at: Point, down: f64, by: f64| {
        Path::from_svg(&format!(
            "M {:.3} {:.3} Q {:.3} {:.3} {:.3} {:.3}",
            at.x - 18.0,
            at.y + down,
            at.x,
            at.y + down - by,
            at.x + 18.0,
            at.y + down
        ))
        .expect("a line")
    };
    // Each: its name, its shape about a place, and how it's sewn there.
    type Swatch = (&'static str, fn(Point) -> Path, Box<dyn Fn(Point) -> FlowStitch>);
    let swatches: Vec<Swatch> = vec![
        ("fur", square, Box::new(|_| FlowStitch::default())),
        (
            "fur-connected",
            square,
            Box::new(|_| FlowStitch {
                connection: FlowJoin::Connected,
                ..FlowStitch::default()
            }),
        ),
        (
            "fur-guides",
            round,
            Box::new(move |at| FlowStitch {
                direction: FlowDirection::Guides,
                guides: vec![bow(at, -8.0, 10.0), bow(at, 10.0, -8.0)],
                ..FlowStitch::default()
            }),
        ),
        (
            "fur-radial",
            round,
            Box::new(|_| FlowStitch {
                direction: FlowDirection::Radial,
                ..FlowStitch::default()
            }),
        ),
        (
            "fur-boundary",
            star,
            Box::new(|_| FlowStitch {
                direction: FlowDirection::Boundary,
                ..FlowStitch::default()
            }),
        ),
        (
            "hair",
            square,
            Box::new(|_| FlowPreset::WavyHair.applied(&FlowStitch::default())),
        ),
        (
            "hair-guides",
            round,
            Box::new(move |at| FlowStitch {
                direction: FlowDirection::Guides,
                guides: vec![bow(at, 0.0, 12.0)],
                ..FlowPreset::StraightHair.applied(&FlowStitch::default())
            }),
        ),
        (
            "feather",
            |at| Path::ellipse(at, SWATCH * 0.3, SWATCH / 2.0),
            Box::new(|_| FlowStitch {
                angle: 90.0,
                ..FlowPreset::BirdFeather.applied(&FlowStitch::default())
            }),
        ),
        (
            "feather-staggered",
            square,
            Box::new(move |at| FlowStitch {
                staggered: true,
                guides: vec![bow(at, 4.0, 10.0)],
                ..FlowStitch::default().with_pattern(FlowPattern::Feather)
            }),
        ),
        (
            "sunburst",
            round,
            Box::new(|_| FlowPreset::Sunburst.applied(&FlowStitch::default())),
        ),
        (
            "curly-wool",
            donut,
            Box::new(|_| FlowPreset::CurlyWool.applied(&FlowStitch::default())),
        ),
        (
            "grass",
            square,
            Box::new(|_| FlowStitch {
                angle: 270.0,
                ..FlowPreset::FineGrass.applied(&FlowStitch::default())
            }),
        ),
    ];
    for (k, (name, shape, set)) in swatches.into_iter().enumerate() {
        let at = place(k);
        design.add(Object::new(shape(at), Stitch::Flow(set(at)), thread).named(name));
    }
    design
}

/// A square swatch about `at`, a round one, and a ring.
fn square(at: Point) -> Path {
    let half = pt(SWATCH / 2.0, SWATCH / 2.0);
    Path::rect(Rect::new(at - half, at + half))
}

fn round(at: Point) -> Path {
    Path::circle(at, SWATCH / 2.0)
}

fn donut(at: Point) -> Path {
    let mut ring = Path::circle(at, SWATCH / 2.0);
    ring.subpaths.extend(Path::circle(at, SWATCH / 5.0).subpaths);
    ring
}

/// Where the sampler's file is.
fn file() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/samples/flow-run-sampler.svg")
}

#[test]
fn the_flow_run_sampler_is_kept_as_the_engine_writes_it_and_sews_as_it_did() {
    let design = sampler();
    let written = io::design_to_svg(&design);
    if std::env::var_os("BROIDY_SAMPLES").is_some_and(|asked| asked == "write") {
        std::fs::write(file(), &written).expect("the sampler's file written");
    }
    let kept = std::fs::read_to_string(file())
        .expect("docs/samples/flow-run-sampler.svg")
        .replace("\r\n", "\n");
    assert_eq!(
        kept, written,
        "the sampler's file isn't what the engine writes: BROIDY_SAMPLES=write writes it anew"
    );

    // Read back, it's the design it was: twelve swatches, every pattern
    // and every way strokes can be told to go among them.
    let (read, said) = io::design_from_svg(kept.as_bytes(), "", &Default::default()).expect("a design");
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(read.objects.len(), 12);
    let flows: Vec<&FlowStitch> = (read.objects.iter())
        .map(|object| match &object.stitch {
            Stitch::Flow(flow) => flow,
            other => panic!("{} is sewn as {}", object.name, other.kind()),
        })
        .collect();
    for (object, was) in read.objects.iter().zip(&design.objects) {
        assert_eq!(object.stitch, was.stitch, "{}", object.name);
    }
    for pattern in FlowPattern::ALL {
        assert!(flows.iter().any(|flow| flow.pattern == pattern), "{pattern:?}");
    }
    for direction in [
        FlowDirection::Angle,
        FlowDirection::Guides,
        FlowDirection::Radial,
        FlowDirection::Boundary,
    ] {
        assert!(
            flows.iter().any(|flow| flow.direction_sewn() == direction),
            "{direction:?}"
        );
    }

    // Sewn: all of it in the hoop, each swatch's stitches in its own
    // square of the cloth, and as many of them as it had (within a
    // little: the arithmetic isn't the same to the last place on every
    // computer).
    let sewn = plan::plan(&read);
    let hoop = Rect::new(pt(-80.0, -130.0), pt(80.0, 130.0));
    let bounds = sewn.bounds();
    assert!(hoop.contains(bounds.min) && hoop.contains(bounds.max), "{bounds:?}");
    let counts = sewn.object_stitches();
    let names = [
        "fur",
        "fur-connected",
        "fur-guides",
        "fur-radial",
        "fur-boundary",
        "hair",
        "hair-guides",
        "feather",
        "feather-staggered",
        "sunburst",
        "curly-wool",
        "grass",
    ];
    let now: Vec<usize> = (read.objects.iter())
        .map(|object| counts.get(&object.id).copied().unwrap_or(0))
        .collect();
    let all = &now;
    for ((object, name), (had, now)) in read.objects.iter().zip(names).zip(STITCHES.iter().zip(all)) {
        assert_eq!(object.name, name);
        let (had, sewn) = (*had as f64, *now as f64);
        assert!(
            (sewn - had).abs() <= had * 0.03,
            "{name}: {sewn} stitches, and it had {had} (all of them now: {all:?})"
        );
    }
    for object in &read.objects {
        let extent = sewn.extent_of(&[object.id]);
        let room = object.bounds();
        assert!(
            extent.min.x >= room.min.x - 0.05
                && extent.min.y >= room.min.y - 0.05
                && extent.max.x <= room.max.x + 0.05
                && extent.max.y <= room.max.y + 0.05,
            "{}: sewn over {extent:?}, outside {room:?}",
            object.name
        );
    }
    // No thread is carried from one swatch to the next: each is cut
    // from the one before.
    for event in sewn.events() {
        let carried = matches!(event.kind, plan::Between::Jump);
        assert!(
            !carried || event.from.distance(event.to) <= 10.0,
            "thread carried uncut from {:?} to {:?}",
            event.from,
            event.to
        );
    }
}

/// How many stitches each swatch had, in the order they're sewn.
const STITCHES: [usize; 12] = [572, 602, 439, 411, 197, 506, 613, 796, 662, 402, 417, 730];
