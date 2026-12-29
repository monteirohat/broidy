//! A petal set by itself (the user's item 12) and the flower's second
//! phase (item 13): rings, a rose's spiral and a tulip's cup, a petal's
//! curve, wave and scallop, Flow Run textures and fibres, the center's
//! styles, an angled stem, leaves placed and veined (since 0.4.0).

use super::*;
use crate::model::{Color, Design, FlowStitch};
use crate::stitch::flow;
use crate::{checks, plan};

const AT: Point = pt(3.0, -2.0);

fn flower(style: FlowerStyle, across: f64) -> Flower {
    Flower::in_box(style, AT, across, across)
}

fn design(made: &FlowerMade) -> Design {
    let mut design = Design::new("flower");
    for (_, object) in &made.parts {
        design.add(object.clone());
    }
    design
}

fn red() -> Strand {
    Strand::of(Color::rgb(0xC0, 0x20, 0x30))
}

/// What's wrong with how a flower sews, where it is in a hoop aside.
fn sewing_problems(made: &FlowerMade) -> Vec<String> {
    let design = design(made);
    let sewn = plan::plan(&design);
    let mut said: Vec<String> = sewn.notes.iter().map(|note| format!("{note:?}")).collect();
    said.extend(
        (checks::check(&design, &sewn).into_iter())
            .filter(|issue| {
                !matches!(
                    issue.problem,
                    checks::Problem::OffCenter { .. }
                        | checks::Problem::OutsideHoop
                        | checks::Problem::TooBigForHoop { .. }
                )
            })
            .map(|issue| format!("{issue:?}")),
    );
    if sewn.stats().stitches < 20 {
        said.push(format!("only {} stitches", sewn.stats().stitches));
    }
    said
}

fn keys(made: &FlowerMade) -> Vec<String> {
    made.keys().into_iter().map(String::from).collect()
}

fn flow_of(object: &Object) -> Option<&FlowStitch> {
    match &object.stitch {
        Stitch::Flow(flow) => Some(flow),
        _ => None,
    }
}

#[test]
fn a_petal_set_by_itself_is_longer_wider_turned_shaped_and_threaded_alone() {
    let daisy = flower(FlowerStyle::Daisy, 30.0);
    let plain = daisy.made();
    let set = daisy.with_petal(PetalOverride {
        length: Some(1.3),
        width: Some(1.4),
        turn: Some(15.0),
        profile: Some(PetalProfile::Pointed),
        ..PetalOverride::of(1, 3)
    });
    assert_eq!(set.petal_set(1, 3).map(|own| own.length), Some(Some(1.3)));
    let made = set.made();
    assert_eq!(keys(&made), keys(&plain), "the same parts, sewn in the same order");
    let (was, now) = (plain.part("petal-3").unwrap(), made.part("petal-3").unwrap());
    let (was, now) = (was.area(), now.area());
    assert!(now.area() > was.area() * 1.2, "{} {}", now.area(), was.area());
    // Its tip further out, and turned the way a clock's hands go.
    let reach = |area: &Area| area.bounds().max.distance(AT).max(area.bounds().min.distance(AT));
    assert!(reach(&now) > reach(&was));
    // The petals away from it are as they were, to the last stitch.
    for k in 6..=12 {
        let key = format!("petal-{k}");
        assert_eq!(made.part(&key), plain.part(&key), "{key}");
    }
    // A thread of its own: sewn after the rest of its ring, so the
    // thread isn't changed back and forth, and over the two beside it.
    // (A cherry blossom's petals overlap well out from its center.)
    let blossom = flower(FlowerStyle::CherryBlossom, 30.0);
    let plain = blossom.made();
    let threaded = blossom.with_petal(PetalOverride {
        thread: Some(red()),
        ..PetalOverride::of(1, 3)
    });
    let made = threaded.made();
    let mut expected: Vec<String> = keys(&plain).into_iter().filter(|key| key != "petal-3").collect();
    let after = expected.iter().rposition(|key| key.starts_with("petal-")).unwrap() + 1;
    expected.insert(after, "petal-3".into());
    assert_eq!(keys(&made), expected);
    assert_eq!(made.part("petal-3").unwrap().thread, red().color);
    // (The one after it was over it, and is under it now: cut back.)
    let next = (
        made.part("petal-4").unwrap().area(),
        plain.part("petal-4").unwrap().area(),
    );
    assert!(
        next.0.area() < next.1.area() - 0.5,
        "{} {}",
        next.0.area(),
        next.1.area()
    );
    let sewn = plan::plan(&design(&made));
    assert_eq!(sewn.blocks.iter().filter(|block| block.color == red().color).count(), 1);
    assert!(sewing_problems(&made).is_empty(), "{:?}", sewing_problems(&made));
}

#[test]
fn a_petal_set_by_itself_is_kept_and_comes_back_when_its_made_again() {
    let daisy = flower(FlowerStyle::Daisy, 24.0);
    let own = PetalOverride {
        width: Some(1.5),
        thread: Some(red()),
        ..PetalOverride::of(1, 9)
    };
    let set = daisy.with_petal(own.clone());
    // Kept in the file, and nothing kept of a flower with none.
    let kept = serde_json::to_string(&set).unwrap();
    assert!(kept.contains("petal_overrides"), "{kept}");
    assert_eq!(serde_json::from_str::<Flower>(&kept).unwrap(), set);
    assert!(!serde_json::to_string(&daisy).unwrap().contains("petal_overrides"));
    // Resized, turned: the same petal, set the same.
    let there = set.transformed(Transform::scale(1.5, 1.5).then(Transform::rotate(0.4)));
    assert_eq!(there.petal_set(1, 9), Some(&own));
    // Fewer petals: the ninth isn't made, and it's said; its settings are
    // kept and it's as it was set when there are nine again.
    let fewer = Flower {
        petals: 8,
        ..set.clone()
    }
    .sound();
    let made = fewer.made();
    assert!(made.part("petal-9").is_none());
    assert!(
        made.left_out.contains(&FlowerLeft::PetalSet(1, 9)),
        "{:?}",
        made.left_out
    );
    assert_eq!(fewer.petal_set(1, 9), Some(&own));
    let again = Flower { petals: 12, ..fewer }.made();
    assert_eq!(again, set.made());
    // Reset: the flower as it was.
    assert_eq!(set.without_petal(1, 9), daisy);
    // Set to nothing of its own, it isn't kept at all; nor set to what
    // every petal is (a slider taken back to where it began).
    assert_eq!(daisy.with_petal(PetalOverride::of(1, 4)), daisy);
    let alike = PetalOverride {
        length: Some(1.0),
        width: Some(1.0),
        turn: Some(0.0),
        profile: Some(daisy.profile),
        thread: Some(daisy.petal_thread.clone()),
        ..PetalOverride::of(1, 4)
    };
    assert_eq!(daisy.with_petal(alike.clone()), daisy);
    let longer = set.with_petal(PetalOverride {
        length: Some(1.2),
        ..alike
    });
    assert_eq!(longer.petal_set(1, 4).map(|own| own.length), Some(Some(1.2)));
    assert_eq!(longer.petal_set(1, 4).map(|own| own.profile), Some(None));
    // Out of range, held to what it can be.
    let wild = daisy
        .with_petal(PetalOverride {
            length: Some(40.0),
            width: Some(-1.0),
            turn: Some(500.0),
            ..PetalOverride::of(1, 2)
        })
        .sound();
    let held = wild.petal_set(1, 2).unwrap();
    assert_eq!(
        (held.length, held.width, held.turn),
        (Some(OWN_LENGTHS.1), Some(OWN_WIDTHS.0), Some(OWN_TURNS.1))
    );
    // A style, and a preset, set the petals all alike again.
    assert!(set.styled(FlowerStyle::Daisy).petal_overrides.is_empty());
    assert!(FlowerPreset::ClassicDaisy.on(&set).petal_overrides.is_empty());
    // Keys and numbers, ring by ring.
    assert_eq!(petal_key(1, 3), "petal-3");
    assert_eq!(petal_key(2, 3), "inner-petal-3");
    assert_eq!(petal_key(3, 11), "innermost-petal-11");
    assert_eq!(petal_of("inner-petal-3"), Some((2, 3)));
    assert_eq!(petal_of("petal-12"), Some((1, 12)));
    assert_eq!(petal_of("center"), None);
    assert_eq!(part_name("inner-petal-3"), "Inner Petal 3");
}

#[test]
fn every_new_setting_of_an_old_flower_is_as_it_was_made_and_kept_as_it_was() {
    for style in [
        FlowerStyle::Daisy,
        FlowerStyle::Wildflower,
        FlowerStyle::ForgetMeNot,
        FlowerStyle::CherryBlossom,
        FlowerStyle::Sunflower,
    ] {
        let mut old = Flower::of(style);
        (old.stem, old.leaves) = (true, true);
        let kept = serde_json::to_string(&old).unwrap();
        for new in [
            "arrangement",
            "rings",
            "ring_reach",
            "ring_stagger",
            "inner_thread",
            "curvature",
            "wave",
            "scallop",
            "fibres",
            "fibre_length",
            "fibre_thread",
            "center_style",
            "center_count",
            "spiral_turns",
            "detail_thread",
            "stem_angle",
            "leaf_arrangement",
            "leaf_angle",
            "leaf_from",
            "leaf_spread",
            "veins",
            "vein_count",
            "vein_thread",
            "petal_overrides",
        ] {
            assert!(!kept.contains(&format!("\"{new}\"")), "{style:?} keeps {new}: {kept}");
        }
        let read: Flower = serde_json::from_str(&kept).unwrap();
        assert_eq!(read, old);
        assert_eq!(read.arrangement, FlowerArrangement::Radial);
        assert_eq!((read.rings, read.center_style), (1, CenterStyle::Solid));
    }
}

#[test]
fn inner_rings_stand_inside_the_outer_staggered_and_are_sewn_over_it() {
    let mut sunflower = flower(FlowerStyle::Sunflower, 40.0);
    let one = sunflower.made();
    sunflower.rings = 2;
    let made = sunflower.made();
    let count = sunflower.petals as usize;
    let mut expected: Vec<String> = (1..=count).map(|k| format!("petal-{k}")).collect();
    expected.extend((1..=count).map(|k| format!("inner-petal-{k}")));
    expected.extend(["center".to_string(), "border".to_string()]);
    assert_eq!(keys(&made), expected);
    // The inner ring reaches as far out as its reach says, its petals half
    // way between the outer ones.
    let reach = |object: &Object| {
        let area = object.area();
        (area.polygons.iter())
            .flat_map(|piece| piece.outer.iter())
            .map(|p| p.distance(AT))
            .fold(0.0, f64::max)
    };
    let inner = made.part("inner-petal-1").unwrap();
    let outer = one.part("petal-1").unwrap();
    let ratio = reach(inner) / reach(outer);
    assert!((ratio - sunflower.ring_reach).abs() < 0.06, "{ratio}");
    let way = |object: &Object| {
        let b = object.area().bounds();
        let tip = b.center() - AT;
        tip.angle()
    };
    let step = std::f64::consts::TAU / count as f64;
    let between = (way(inner) - way(outer)).rem_euclid(std::f64::consts::TAU);
    assert!((between - step / 2.0).abs() < 0.12, "{between} {}", step / 2.0);
    // The outer ring's petals are cut back under the inner's. (What each
    // covers, between its two sides: they begin apart, across its foot,
    // and what each side encloses by itself says nothing of it.)
    let covers = |made: &FlowerMade| made.part("petal-1").unwrap().covered().unwrap().area();
    assert!(covers(&made) < covers(&one) - 1.0);
    // In a thread of their own, where one's given; else the petals'.
    assert_eq!(inner.thread, sunflower.petal_thread.color);
    sunflower.inner_thread = Some(Box::new(red()));
    sunflower.rings = 3;
    // (Three rings, where they reach out from under the center far
    // enough to be sewn.)
    let made = Flower {
        ring_reach: 0.8,
        ..sunflower.clone()
    }
    .made();
    assert_eq!(made.part("inner-petal-2").unwrap().thread, red().color);
    let (_, innermost) = (made.parts.iter())
        .find(|(key, _)| key.starts_with("innermost-petal-"))
        .unwrap_or_else(|| panic!("an innermost ring: {:?} {:?}", keys(&made), made.left_out));
    assert_eq!(innermost.thread, red().color);
    assert!(sewing_problems(&made).is_empty(), "{:?}", sewing_problems(&made));
    // A small flower is made with fewer rings, and says so.
    let small = Flower {
        width: 9.0,
        height: 9.0,
        ..sunflower.clone()
    }
    .made();
    assert!(!keys(&small).iter().any(|key| key.starts_with("innermost-")));
    assert!(small.left_out.contains(&FlowerLeft::Rings(2)) || small.left_out.contains(&FlowerLeft::Rings(1)));
}

#[test]
fn a_rose_spirals_its_petals_in_from_the_outside_round_a_spiral_center() {
    let rose = flower(FlowerStyle::Rose, 30.0);
    assert_eq!(rose.arrangement, FlowerArrangement::Spiral);
    assert_eq!(rose.center_style, CenterStyle::Spiral);
    let made = rose.made();
    let petals: Vec<&Object> = (made.parts.iter())
        .filter(|(key, _)| key.starts_with("petal-"))
        .map(|(_, object)| object)
        .collect();
    assert!(petals.len() >= 8, "{:?}", keys(&made));
    // The first sewn is the outermost: each reaches less far out than the
    // one before it, as their whole shapes are made.
    let set = rose.sound();
    let mut level = FlowerMade::default();
    let shapes = set.spiral_petals(set.level(), &mut level);
    let reach: Vec<f64> = (shapes.iter())
        .map(|blade| (blade.sections.iter()).map(|(_, out)| out.length()).fold(0.0, f64::max))
        .collect();
    assert!(reach.windows(2).all(|two| two[0] >= two[1] - 1e-9), "{reach:?}");
    // The center over the innermost petals, and a spiral line over it,
    // last.
    let (last, spiral) = made.parts.last().unwrap();
    assert_eq!(last, "detail");
    assert!(matches!(spiral.stitch, Stitch::Run(_)), "{:?}", spiral.stitch);
    assert!(made.part("center").is_some());
    assert!(sewing_problems(&made).is_empty(), "{:?}", sewing_problems(&made));
    // A small rose has fewer petals, and says so.
    let small = flower(FlowerStyle::Rose, 8.0).made();
    assert!(small.left_out.iter().any(|left| matches!(left, FlowerLeft::Petals(_))));
}

#[test]
fn a_tulip_is_a_cup_of_petals_seen_from_the_side_its_front_one_sewn_last() {
    let mut tulip = Flower::in_box(FlowerStyle::Tulip, AT, 15.0, 22.0);
    assert_eq!(tulip.arrangement, FlowerArrangement::Cup);
    assert_eq!(tulip.petals, 3);
    tulip.stem = true;
    let made = tulip.made();
    assert_eq!(keys(&made), ["stem", "petal-1", "petal-3", "petal-2"]);
    // Left, front, right, across the cup, the cup within its box.
    let middle = |key: &str| made.part(key).unwrap().area().bounds().center().x;
    assert!(middle("petal-1") < middle("petal-2") && middle("petal-2") < middle("petal-3"));
    let all = (made.parts.iter())
        .filter(|(key, _)| key.starts_with("petal-"))
        .fold(Area::empty(), |all, (_, object)| all.union(&object.area()));
    let b = all.bounds();
    assert!(b.width() <= 15.0 + 0.5 && b.height() <= 22.0 + 0.5, "{b:?}");
    assert!(b.height() > 22.0 * 0.85, "{b:?}");
    // The stem meets the cup at its foot.
    let stem = made.part("stem").unwrap().path.bounds();
    assert!(stem.min.y < AT.y + 11.0 && stem.min.y > AT.y, "{stem:?}");
    // No center, whatever it's set as.
    tulip.center = true;
    assert!(tulip.made().part("center").is_none());
    for count in 2..=5 {
        let made = Flower {
            petals: count,
            ..tulip.clone()
        }
        .made();
        assert_eq!(made.parts.len(), count as usize + 1, "{count}");
        assert!(
            sewing_problems(&made).is_empty(),
            "{count}: {:?}",
            sewing_problems(&made)
        );
    }
}

#[test]
fn a_petals_curve_wave_and_scallop_shape_its_edges() {
    let daisy = flower(FlowerStyle::ForgetMeNot, 30.0);
    let plain = daisy.made();
    let area = |made: &FlowerMade| made.part("petal-1").unwrap().area();
    // Curved: its tip goes aside, the way the curve says.
    let bent = Flower {
        curvature: 0.8,
        ..daisy.clone()
    }
    .made();
    let other = Flower {
        curvature: -0.8,
        ..daisy.clone()
    }
    .made();
    let (a, b, c) = (area(&plain).bounds(), area(&bent).bounds(), area(&other).bounds());
    assert!(
        b.center().x > a.center().x + 0.3 && c.center().x < a.center().x - 0.3,
        "{a:?} {b:?} {c:?}"
    );
    // Waved: its edges go in and out, by the seed.
    let waved = Flower {
        wave: 0.8,
        ..daisy.clone()
    };
    let one = area(&waved.made());
    assert!(one.exclusion(&area(&plain)).area() > 0.5);
    let reseeded = Flower {
        seed: 7,
        ..waved.clone()
    };
    assert!(area(&reseeded.made()).exclusion(&one).area() > 0.2);
    // Scalloped: lobes along its sides, every petal alike.
    let scalloped = Flower {
        scallop: 0.8,
        ..daisy.clone()
    }
    .made();
    assert!(area(&scalloped).area() < area(&plain).area() - 1.0);
    for set in [
        Flower {
            curvature: 0.8,
            ..daisy.clone()
        },
        waved,
        Flower {
            scallop: 0.8,
            ..daisy.clone()
        },
    ] {
        let made = set.made();
        assert!(sewing_problems(&made).is_empty(), "{:?}", sewing_problems(&made));
    }
    // Nothing of them, the flower as it was.
    assert_eq!(
        Flower {
            curvature: 0.0,
            wave: 0.0,
            scallop: 0.0,
            ..daisy.clone()
        }
        .made(),
        plain
    );
}

#[test]
fn open_texture_sews_each_petal_in_flow_run_strokes_along_it() {
    let mut cosmos = flower(FlowerStyle::Daisy, 30.0);
    cosmos.mode = FlowerMode::Texture;
    let made = cosmos.made();
    for (key, object) in &made.parts {
        if key.starts_with("petal-") {
            let flow = flow_of(object).unwrap_or_else(|| panic!("{key}: {:?}", object.stitch));
            assert_eq!(flow.direction, crate::model::FlowDirection::Guides, "{key}");
            assert_eq!(flow.guides.len(), 1, "{key}");
            // Sewn: its strokes inside it.
            let sewn = flow::flow(&object.area(), &flow.params());
            assert!(sewn.strokes >= 6, "{key}: {}", sewn.strokes);
        }
    }
    assert!(sewing_problems(&made).is_empty(), "{:?}", sewing_problems(&made));
}

#[test]
fn fibres_shade_the_petals_from_their_roots_in_flow_run_strokes_under_the_center() {
    let mut daisy = flower(FlowerStyle::CherryBlossom, 30.0);
    daisy.fibres = true;
    let made = daisy.made();
    let order = keys(&made);
    let fibres = order.iter().position(|key| key == "fibres").expect("fibres");
    assert_eq!(order[fibres + 1], "center");
    let object = made.part("fibres").unwrap();
    let flow = flow_of(object).expect("a flow");
    assert_eq!(flow.pattern, crate::model::FlowPattern::Radial);
    assert_ne!(object.thread, daisy.petal_thread.color, "a darker shade");
    // From the roots out as far as it's set, no further.
    let reach = object.area().bounds();
    let head = daisy.width / 2.0;
    assert!(reach.width() / 2.0 < head * 0.9, "{reach:?}");
    let longer = Flower {
        fibre_length: 0.9,
        ..daisy.clone()
    }
    .made();
    assert!(longer.part("fibres").unwrap().area().area() > object.area().area());
    assert!(sewing_problems(&made).is_empty(), "{:?}", sewing_problems(&made));
    // Its own thread, where one's given.
    daisy.fibre_thread = Some(Box::new(red()));
    assert_eq!(daisy.made().part("fibres").unwrap().thread, red().color);
}

#[test]
fn each_center_style_sews_its_detail_where_it_shows() {
    let sunflower = flower(FlowerStyle::Sunflower, 35.0);
    // Seeds: in spirals over the center, in its detail thread.
    let seeds = Flower {
        center_style: CenterStyle::Seeds,
        ..sunflower.clone()
    };
    let made = seeds.made();
    let order = keys(&made);
    let at = |key: &str| order.iter().position(|k| k == key).unwrap_or(usize::MAX);
    assert!(at("center") < at("detail") && at("detail") < at("border"), "{order:?}");
    let detail = made.part("detail").unwrap();
    assert!(matches!(detail.stitch, Stitch::Run(_)));
    assert_ne!(detail.thread, seeds.center_thread.color);
    // (As many as suit its size, unless it's set to have so many.)
    let fewer = Flower {
        center_count: 30,
        ..seeds.clone()
    }
    .made();
    let points = |made: &FlowerMade| made.part("detail").unwrap().path.flatten(0.01)[0].points.len();
    assert!(points(&fewer) < points(&made), "{} {}", points(&fewer), points(&made));
    // Stamens: out from under the center over the petals, sewn before it.
    let blossom = Flower {
        center_style: CenterStyle::Stamens,
        ..flower(FlowerStyle::CherryBlossom, 25.0)
    };
    let made = blossom.made();
    let order = keys(&made);
    let at = |key: &str| order.iter().position(|k| k == key).unwrap();
    assert_eq!(at("detail") + 1, at("center"), "{order:?}");
    let reach = made.part("detail").unwrap().path.bounds();
    let center = made.part("center").unwrap().area().bounds();
    assert!(reach.width() > center.width() * 1.3, "{reach:?} {center:?}");
    // Textured: Flow Run curls over it.
    let textured = Flower {
        center_style: CenterStyle::Textured,
        ..sunflower.clone()
    }
    .made();
    let flow = flow_of(textured.part("detail").unwrap()).expect("a flow");
    assert_eq!(flow.pattern, crate::model::FlowPattern::Curly);
    // A spiral: a line round and round over it.
    let spiral = Flower {
        center_style: CenterStyle::Spiral,
        border: false,
        ..sunflower.clone()
    };
    let made = spiral.made();
    assert!(matches!(made.part("detail").unwrap().stitch, Stitch::Run(_)));
    let turns = Flower {
        spiral_turns: 5.0,
        ..spiral.clone()
    }
    .made();
    let long = |made: &FlowerMade| polyline::length(&made.part("detail").unwrap().path.flatten(0.01)[0].points);
    assert!(long(&turns) > long(&made) * 1.8);
    for set in [seeds, blossom, spiral] {
        for across in [8.0, 18.0, 35.0, 60.0] {
            let made = Flower {
                width: across,
                height: across,
                ..set.clone()
            }
            .made();
            assert!(
                sewing_problems(&made).is_empty(),
                "{:?} {across}: {:?}",
                set.center_style,
                sewing_problems(&made)
            );
        }
    }
}

#[test]
fn a_stem_angled_and_its_leaves_set_opposite_or_at_random_and_veined() {
    let mut daisy = flower(FlowerStyle::Daisy, 18.0);
    (daisy.stem, daisy.leaves, daisy.leaf_count) = (true, true, 4);
    let upright = daisy.made();
    let foot = |made: &FlowerMade| made.part("stem").unwrap().start.unwrap();
    let angled = Flower {
        stem_angle: 30.0,
        ..daisy.clone()
    };
    assert!(
        foot(&angled.made()).x > foot(&upright).x + 5.0,
        "positive: the foot to the right"
    );
    // Its handles go with it.
    let (_, end) = (angled.handles().into_iter())
        .find(|(handle, _)| *handle == FlowerHandle::StemEnd)
        .unwrap();
    assert!(end.distance(foot(&angled.made())) < 0.5, "{end:?}");
    let longer = angled.handled(FlowerHandle::StemEnd, end + (end - AT) * 0.2);
    assert!(longer.stem_length > angled.stem_length && longer.stem_angle == angled.stem_angle);
    // Opposite: in pairs, each pair's two at one height.
    let opposite = Flower {
        leaf_arrangement: LeafArrangement::Opposite,
        ..daisy.clone()
    }
    .made();
    let root = |made: &FlowerMade, key: &str| made.part(key).unwrap().start.unwrap();
    assert!(root(&opposite, "leaf-1").distance(root(&opposite, "leaf-2")) < 0.5);
    assert!(root(&opposite, "leaf-3").distance(root(&opposite, "leaf-4")) < 0.5);
    // At random, by the seed.
    let random = Flower {
        leaf_arrangement: LeafArrangement::Random,
        ..daisy.clone()
    };
    let (one, other) = (
        random.made(),
        Flower {
            seed: 9,
            ..random.clone()
        }
        .made(),
    );
    assert_ne!(one.part("leaf-1"), other.part("leaf-1"));
    // Where they begin and how far they spread, and how far they lean.
    let low = Flower {
        leaf_from: 0.6,
        leaf_spread: 0.2,
        leaf_angle: 30.0,
        ..daisy.clone()
    }
    .made();
    assert!(root(&low, "leaf-1").y > root(&upright, "leaf-1").y + 2.0);
    // Veins: a line along each leaf and its branches, over it, after the stem.
    let veined = Flower {
        veins: true,
        ..daisy.clone()
    };
    let made = veined.made();
    let order = keys(&made);
    let stem = order.iter().position(|key| key == "stem").unwrap();
    for k in 1..=4 {
        let vein = order
            .iter()
            .position(|key| *key == format!("vein-{k}"))
            .expect("a vein");
        assert!(vein > stem, "{order:?}");
        let object = made.part(&format!("vein-{k}")).unwrap();
        assert!(matches!(object.stitch, Stitch::Run(_)));
        // (Its foot on the stem, where the leaf grows from it; to half a
        // millimetre, the leaf's satin narrowing to its root there.)
        let stem = made.part("stem").unwrap().area();
        let leaf = made.part(&format!("leaf-{k}")).unwrap().area().union(&stem).offset(0.5);
        for line in object.path.flatten(0.01) {
            for p in line.points {
                assert!(leaf.contains(p), "vein-{k} off its leaf at {p:?}");
            }
        }
    }
    let fewer = Flower {
        vein_count: 0,
        ..veined.clone()
    }
    .made();
    assert!(
        polyline::length(&fewer.part("vein-1").unwrap().path.flatten(0.01)[0].points)
            < polyline::length(&made.part("vein-1").unwrap().path.flatten(0.01)[0].points)
    );
    for set in [angled, random, veined] {
        let made = set.made();
        assert!(sewing_problems(&made).is_empty(), "{:?}", sewing_problems(&made));
    }
}

/// The flowers of the second phase, each at the sizes the first phase's
/// are checked at: in each mode, with a stem and leaves (veined), at half,
/// once and twice its usual size, as every style is; and as it's set, at
/// each of the flower sampler's sizes. Every one sews cleanly, twice made
/// the same.
#[test]
fn every_new_style_and_setting_sews_clean_at_every_size() {
    let mut set: Vec<(String, Flower)> = Vec::new();
    for style in [FlowerStyle::Rose, FlowerStyle::Peony, FlowerStyle::Tulip] {
        set.push((format!("{style:?}"), Flower::of(style)));
    }
    let daisy = Flower::of(FlowerStyle::Daisy);
    let sunflower = Flower::of(FlowerStyle::Sunflower);
    set.push((
        "rings".into(),
        Flower {
            rings: 2,
            ..daisy.clone()
        },
    ));
    set.push((
        "waved".into(),
        Flower {
            wave: 0.6,
            scallop: 0.5,
            curvature: 0.4,
            ..daisy.clone()
        },
    ));
    set.push((
        "fibres".into(),
        Flower {
            fibres: true,
            ..Flower::of(FlowerStyle::CherryBlossom)
        },
    ));
    set.push((
        "seeds".into(),
        Flower {
            center_style: CenterStyle::Seeds,
            ..sunflower.clone()
        },
    ));
    set.push((
        "stamens".into(),
        Flower {
            center_style: CenterStyle::Stamens,
            ..Flower::of(FlowerStyle::CherryBlossom)
        },
    ));
    set.push((
        "textured".into(),
        Flower {
            center_style: CenterStyle::Textured,
            ..daisy.clone()
        },
    ));
    set.push((
        "own".into(),
        daisy
            .with_petal(PetalOverride {
                length: Some(0.7),
                width: Some(1.6),
                thread: Some(red()),
                ..PetalOverride::of(1, 2)
            })
            .with_petal(PetalOverride {
                turn: Some(-20.0),
                profile: Some(PetalProfile::Notched),
                ..PetalOverride::of(1, 6)
            }),
    ));
    let failed: Vec<String> = std::thread::scope(|scope| {
        let each: Vec<_> = (set.iter())
            .map(|(name, flower)| {
                scope.spawn(move || {
                    let mut each: Vec<(String, Flower)> = Vec::new();
                    for mode in FlowerMode::ALL {
                        for times in [0.5, 1.0, 2.0] {
                            let mut usual = flower.clone();
                            (usual.mode, usual.stem, usual.leaves, usual.veins) = (mode, true, true, true);
                            each.push((
                                format!("{mode:?} x {times}"),
                                usual.transformed(Transform::scale(times, times)),
                            ));
                        }
                    }
                    for across in [5.0, 8.0, 12.0, 18.0, 25.0, 35.0] {
                        let mut flower = flower.clone();
                        let wide = flower.width / flower.height;
                        (flower.width, flower.height) = (across * wide.min(1.0), across / wide.max(1.0));
                        each.push((format!("{across} mm"), flower));
                    }
                    let mut failed = Vec::new();
                    for (at, flower) in each {
                        let made = flower.made();
                        let problems = sewing_problems(&made);
                        if !problems.is_empty() {
                            failed.push(format!("{name} {at}: {problems:?}"));
                        }
                        if flower.made() != made {
                            failed.push(format!("{name} {at}: made otherwise twice"));
                        }
                    }
                    failed
                })
            })
            .collect();
        each.into_iter().flat_map(|one| one.join().unwrap()).collect()
    });
    assert!(failed.is_empty(), "{} not clean:\n{}", failed.len(), failed.join("\n"));
}

/// The sines and powers a flower is worked out from don't come out the
/// same to the last place on every system: each new style and setting,
/// made a part in 1e12 larger and smaller, has the same parts, each sewn
/// the same way and reaching as far, to a fiftieth of a millimetre.
#[test]
fn a_new_flower_made_a_hair_larger_or_smaller_is_the_same_flower() {
    let kind = |object: &Object| object.stitch.kind();
    let mut set: Vec<Flower> = [FlowerStyle::Rose, FlowerStyle::Peony, FlowerStyle::Tulip]
        .into_iter()
        .map(Flower::of)
        .collect();
    let daisy = Flower::of(FlowerStyle::Daisy);
    let sunflower = Flower::of(FlowerStyle::Sunflower);
    set.push(Flower {
        rings: 3,
        ring_reach: 0.8,
        ..sunflower.clone()
    });
    set.push(Flower {
        wave: 0.6,
        scallop: 0.5,
        curvature: 0.4,
        ..daisy.clone()
    });
    set.push(Flower {
        fibres: true,
        center_style: CenterStyle::Stamens,
        ..Flower::of(FlowerStyle::CherryBlossom)
    });
    set.push(Flower {
        center_style: CenterStyle::Seeds,
        stem: true,
        leaves: true,
        veins: true,
        stem_angle: 25.0,
        leaf_arrangement: LeafArrangement::Opposite,
        leaf_count: 4,
        ..sunflower.clone()
    });
    set.push(Flower {
        mode: FlowerMode::Texture,
        center_style: CenterStyle::Textured,
        ..daisy.clone()
    });
    set.push(daisy.with_petal(PetalOverride {
        width: Some(1.6),
        turn: Some(12.0),
        thread: Some(red()),
        ..PetalOverride::of(1, 2)
    }));
    let off: Vec<String> = std::thread::scope(|scope| {
        let each: Vec<_> = (set.iter())
            .map(|flower| {
                scope.spawn(move || {
                    let mut off = Vec::new();
                    for across in [5.0, 8.0, 12.0, 18.0, 25.0, 35.0] {
                        let at = |times: f64| {
                            let mut flower = flower.clone();
                            let wide = flower.width / flower.height;
                            flower.width = across * wide.min(1.0) * times;
                            flower.height = across / wide.max(1.0) * times;
                            flower.made()
                        };
                        let made = at(1.0);
                        // (Larger alone at 5 and 8 mm: a hair under either is rightly
                        // made with less, as its size says alike everywhere.)
                        let either = [1.0 + 1e-12, 1.0 - 1e-12];
                        for times in if across > SMALL { &either[..] } else { &either[..1] } {
                            let times = *times;
                            let wobbled = at(times);
                            let name = format!("{:?} {:?} {across} x {times}", flower.style, flower.center_style);
                            if wobbled.keys() != made.keys() || wobbled.left_out != made.left_out {
                                off.push(format!("{name}: {:?} and {:?}", made.keys(), wobbled.keys()));
                                continue;
                            }
                            for ((key, one), (_, other)) in made.parts.iter().zip(&wobbled.parts) {
                                let (a, b) = (one.path.bounds(), other.path.bounds());
                                if kind(one) != kind(other)
                                    || a.min.distance(b.min) >= 0.02
                                    || a.max.distance(b.max) >= 0.02
                                {
                                    off.push(format!("{name}: {key} {a:?} and {b:?}"));
                                }
                            }
                        }
                    }
                    off
                })
            })
            .collect();
        each.into_iter().flat_map(|one| one.join().unwrap()).collect()
    });
    assert!(off.is_empty(), "{} parts not the same:\n{}", off.len(), off.join("\n"));
}

#[test]
fn each_new_preset_is_a_flower_of_its_own_and_sews_cleanly() {
    for preset in [
        FlowerPreset::BotanicalCosmos,
        FlowerPreset::SoftPoppy,
        FlowerPreset::GardenRose,
        FlowerPreset::MinimalistTulip,
    ] {
        let flower = preset.flower(pt(4.0, 6.0));
        assert_eq!((flower.width, flower.height), preset.size(), "{preset:?}");
        assert_eq!(FlowerPreset::of(&flower), Some(preset));
        let made = flower.made();
        assert!(
            sewing_problems(&made).is_empty(),
            "{preset:?}: {:?}",
            sewing_problems(&made)
        );
    }
    assert_eq!(FlowerPreset::MinimalistTulip.size(), (15.0, 22.0));
    assert_eq!(
        FlowerPreset::MinimalistTulip.flower(Point::ZERO).mode,
        FlowerMode::Outline
    );
    assert_eq!(
        FlowerPreset::BotanicalCosmos.flower(Point::ZERO).mode,
        FlowerMode::Texture
    );
    assert_eq!(FlowerPreset::GardenRose.flower(Point::ZERO).style, FlowerStyle::Rose);
}
