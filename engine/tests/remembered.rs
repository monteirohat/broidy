//! A design planned again with what was planned of it before kept
//! (`plan::planned_with`, a [`plan::Memory`]): the plan is the one made
//! of it from nothing, needle point for needle point, and only what a
//! change touches is planned again. The app plans its design again at
//! every change; with several lines of lettering in it, a change to
//! one, or its being moved by an arrow key, planned every line again
//! (the person's finding of 2026-12-30, on Windows).

use broidy_engine::geom::{FillRule, Path, Rect, Transform, pt};
use broidy_engine::io;
use broidy_engine::model::{
    Carry, Color, Design, Fabric, FillStitch, Lettering, Object, ObjectId, RunStitch, SatinCorners, SatinStitch, Stitch,
};
use broidy_engine::plan::{self, Memory};
use broidy_engine::text::{self, Fonts};

const RED: Color = Color::rgb(200, 30, 30);
const BLUE: Color = Color::rgb(30, 60, 200);

fn fonts() -> Fonts {
    let mut fonts = Fonts::new();
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fonts");
    for name in ["graduate", "fredoka", "relief-singleline"] {
        fonts.add(std::fs::read(folder.join(format!("{name}.ttf"))).expect("the repository's fonts"));
    }
    fonts
}

fn family(fonts: &Fonts, like: &str) -> String {
    (fonts.families().into_iter())
        .find(|family| family.to_lowercase().contains(like))
        .expect("the family")
}

/// Lines of lettering one under the other, each an object: in fill, or
/// in satin found in the letters' shapes.
fn lines(fonts: &Fonts, many: usize, satin: bool) -> Design {
    let fredoka = family(fonts, "fredoka");
    let mut design = Design::new("lines");
    for k in 0..many {
        let words = Lettering::new("Feliz", &fredoka, 10.0);
        let mut line = text::object(words, fonts, if k % 2 == 0 { RED } else { BLUE }).expect("the letters");
        if satin {
            line.stitch = Stitch::Satin(SatinStitch {
                corners: SatinCorners::Divided,
                ..SatinStitch::auto()
            });
        }
        line.transform(Transform::translate(pt(-30.0, -40.0 + 13.0 * k as f64)));
        design.add(line);
    }
    design
}

/// A design of every sort of thing the planner treats its own way: a
/// fill under another fill, one with a hole, a line, a satin, lines of
/// lettering in fill and in satin, a thread used twice with another
/// between, and things asked of the thread after an object.
fn mixed(fonts: &Fonts) -> Design {
    let mut design = Design::new("mixed");
    let rect = |x: f64, y: f64, w: f64, h: f64| Path::rect(Rect::new(pt(x, y), pt(x + w, y + h)));
    design.add(Object::new(
        rect(-40.0, -40.0, 30.0, 20.0),
        Stitch::Fill(FillStitch::default()),
        RED,
    ));
    design.add(Object::new(
        rect(-30.0, -35.0, 30.0, 20.0),
        Stitch::Fill(FillStitch::default()),
        BLUE,
    ));
    let mut holed = rect(10.0, -40.0, 30.0, 25.0);
    holed.subpaths.extend(rect(18.0, -33.0, 12.0, 10.0).subpaths);
    let mut holed = Object::new(holed, Stitch::Fill(FillStitch::default()), RED);
    holed.fill_rule = FillRule::EvenOdd;
    design.add(holed);
    design.add(Object::new(
        Path::circle(pt(0.0, 0.0), 12.0),
        Stitch::Run(RunStitch::default()),
        BLUE,
    ));
    design.add(Object::new(
        Path::line(pt(-40.0, 5.0), pt(-10.0, 12.0)),
        Stitch::Satin(SatinStitch::auto()),
        BLUE,
    ));
    let fredoka = family(fonts, "fredoka");
    let mut words = text::object(Lettering::new("Bom", &fredoka, 12.0), fonts, RED).expect("the letters");
    words.transform(Transform::translate(pt(-35.0, 30.0)));
    design.add(words);
    let mut more = text::object(Lettering::new("Ma", &fredoka, 14.0), fonts, BLUE).expect("the letters");
    more.stitch = Stitch::Satin(SatinStitch {
        corners: SatinCorners::Divided,
        ..SatinStitch::auto()
    });
    more.transform(Transform::translate(pt(5.0, 20.0)));
    design.add(more);
    let single = family(fonts, "relief");
    let mut lined = text::object(Lettering::new("ola", &single, 12.0), fonts, RED).expect("the letters");
    lined.transform(Transform::translate(pt(10.0, 42.0)));
    design.add(lined);
    design
}

/// The catalog's designs, as they're opened.
fn catalog(fonts: &Fonts) -> Vec<Design> {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../designs");
    let options = io::SvgOptions {
        fonts: fonts.clone(),
        ..io::SvgOptions::default()
    };
    [
        "patches/hello-label.svg",
        "patches/star-badge.svg",
        "nature/daisy.svg",
        "animals/cat.svg",
    ]
    .into_iter()
    .map(|file| {
        let data = std::fs::read(folder.join(file)).expect("the catalog's designs");
        io::design_from_svg(&data, file, &options).expect("a design").0
    })
    .collect()
}

/// Planned with what's remembered, and from nothing: the same, to a
/// needle point, with the same parts and the same notes.
fn same(design: &Design, memory: &mut Memory, said: &str) {
    let with = plan::planned_with(design, memory);
    let from_nothing = plan::planned(design);
    assert!(
        with == from_nothing,
        "{}: {said}: planned otherwise with what's remembered",
        design.name
    );
}

/// The changes a person makes, one after another, each to the design
/// as the last left it: what's done to object `k` of it.
fn changes(design: &mut Design, memory: &mut Memory, most: usize) {
    let ids: Vec<ObjectId> = design.objects.iter().map(|object| object.id).collect();
    same(design, memory, "as it's opened");
    same(design, memory, "again, nothing changed");
    // (Of a design of many objects, the first `most` and the last.)
    let tried = ids.iter().enumerate().filter(|(k, _)| *k < most || *k + 1 == ids.len());
    for (k, id) in tried {
        let moved = Transform::translate(pt(1.0, 0.0));
        design.object_mut(*id).unwrap().transform(moved);
        same(design, memory, &format!("object {k} moved by an arrow"));
        design
            .object_mut(*id)
            .unwrap()
            .transform(Transform::translate(pt(-1.0, 0.0)));
        same(design, memory, &format!("object {k} moved back"));
        let object = design.object_mut(*id).unwrap();
        let before = object.stitch.clone();
        match &mut object.stitch {
            Stitch::Fill(fill) => fill.spacing = Some(0.6),
            Stitch::Satin(satin) => satin.spacing = Some(0.6),
            Stitch::Run(run) => run.length = Some(1.5),
            _ => {}
        }
        same(design, memory, &format!("object {k} sewn further apart"));
        design.object_mut(*id).unwrap().stitch = before;
        same(design, memory, &format!("object {k} as it was sewn"));
        design.object_mut(*id).unwrap().thread = Color::rgb(20, 120, 40);
        same(design, memory, &format!("object {k} in another thread"));
        design.object_mut(*id).unwrap().trim_after = true;
        same(design, memory, &format!("the thread cut after object {k}"));
        design.object_mut(*id).unwrap().trim_after = false;
        design.object_mut(*id).unwrap().carry_after = Some(Carry::Run);
        same(design, memory, &format!("the thread sewn on from object {k}"));
        design.object_mut(*id).unwrap().carry_after = None;
        design.object_mut(*id).unwrap().stop_after = k % 2 == 0;
        same(design, memory, &format!("a stop after object {k}"));
        design.object_mut(*id).unwrap().hidden = true;
        same(design, memory, &format!("object {k} off the cloth"));
        design.object_mut(*id).unwrap().hidden = false;
        same(design, memory, &format!("object {k} back on it"));
    }
    // The order they're sewn in, and what holds for the whole design.
    design.objects.reverse();
    same(design, memory, "sewn in the order turned round");
    if design.objects.len() > 1 {
        design.objects.swap(0, 1);
    }
    same(design, memory, "the first two the other way round");
    design.settings.min_stitch = 0.5;
    same(design, memory, "a longer shortest stitch");
    design.settings.group_threads = !design.settings.group_threads;
    same(design, memory, "threads grouped the other way");
    design.settings.connect = 3.0;
    same(design, memory, "gaps of 3 mm sewn across");
    design.settings.remove_overlaps = false;
    same(design, memory, "fills not cut back under fills");
    design.fabric = Fabric::ALL.into_iter().find(|fabric| *fabric != design.fabric).unwrap();
    same(design, memory, "on another fabric");
    design.settings.sew_over_fill = true;
    same(design, memory, "thread sewn over fills");
    design.settings.sew_over_fill = false;
    design.settings.blend = 4.0;
    same(design, memory, "gaps sewn across where the thread blends in");
    design.settings.blend = 0.0;
    if let Some(gone) = ids.first() {
        design.remove(*gone);
        same(design, memory, "the first object taken out");
    }
    let dot = Object::new(
        Path::circle(pt(40.0, 40.0), 4.0),
        Stitch::Fill(FillStitch::default()),
        RED,
    );
    design.add(dot);
    same(design, memory, "a dot added");
}

#[test]
fn a_design_planned_with_whats_remembered_is_planned_as_it_is_from_nothing() {
    let fonts = fonts();
    for mut design in [mixed(&fonts), lines(&fonts, 2, false), lines(&fonts, 2, true)] {
        let mut memory = Memory::new();
        changes(&mut design, &mut memory, 1);
    }
}

/// The same of more designs, the catalog's among them, with more of
/// each one's objects changed, and with one memory handed from one
/// design to the next: two minutes and more built for trying things
/// out, half a minute built for release.
#[test]
#[ignore = "long: run built for release, as the sweeps are"]
fn more_designs_planned_with_whats_remembered_are_planned_as_they_are_from_nothing() {
    let fonts = fonts();
    let mut designs = vec![mixed(&fonts), lines(&fonts, 4, false), lines(&fonts, 4, true)];
    designs.extend(catalog(&fonts));
    for mut design in designs {
        let mut memory = Memory::new();
        changes(&mut design, &mut memory, 5);
    }
    // (One memory for one design after another, as a tab's isn't: what
    // it holds of another design's objects is never taken for these.)
    let mut memory = Memory::new();
    for mut design in [lines(&fonts, 3, false), lines(&fonts, 3, true), mixed(&fonts)] {
        changes(&mut design, &mut memory, 5);
    }
}

#[test]
fn only_what_a_change_touches_is_planned_again() {
    let fonts = fonts();
    for satin in [false, true] {
        let mut design = lines(&fonts, 8, satin);
        let mut memory = Memory::new();
        plan::planned_with(&design, &mut memory);
        assert_eq!(
            (memory.anew(), memory.taken()),
            (8, 0),
            "all of it planned the first time"
        );
        plan::planned_with(&design, &mut memory);
        assert_eq!(
            (memory.anew(), memory.taken()),
            (0, 8),
            "nothing changed: nothing planned again"
        );
        // The last line sewn, moved a millimetre by an arrow key:
        // itself alone.
        let last = design.objects[7].id;
        design
            .object_mut(last)
            .unwrap()
            .transform(Transform::translate(pt(1.0, 0.0)));
        let moved = plan::planned_with(&design, &mut memory);
        assert!(moved == plan::planned(&design));
        assert_eq!(
            (memory.anew(), memory.taken()),
            (1, 7),
            "satin {satin}: the last line moved"
        );
        design
            .object_mut(last)
            .unwrap()
            .transform(Transform::translate(pt(-1.0, 0.0)));
        // The third, moved: itself, and what the needle now comes to
        // from somewhere else. That's the line after it, and where
        // that one ends somewhere else for it the next, and so on (a
        // line is begun at the end nearest the needle): at the worst
        // every line after the third, never the two before it.
        let third = design.objects[2].id;
        design
            .object_mut(third)
            .unwrap()
            .transform(Transform::translate(pt(1.0, 0.0)));
        let moved = plan::planned_with(&design, &mut memory);
        assert!(moved == plan::planned(&design));
        assert!(
            memory.taken() >= 2 && memory.anew() >= 1 && memory.anew() + memory.taken() == 8,
            "satin {satin}: a line moved: {} planned again and {} taken as they were",
            memory.anew(),
            memory.taken()
        );
        // Its stitches set further apart: the same.
        match &mut design.object_mut(third).unwrap().stitch {
            Stitch::Fill(fill) => fill.spacing = Some(0.6),
            Stitch::Satin(satin) => satin.spacing = Some(0.6),
            _ => unreachable!(),
        }
        plan::planned_with(&design, &mut memory);
        assert!(
            memory.taken() >= 2 && memory.anew() >= 1,
            "satin {satin}: a line's stitches set further apart: {} planned again and {} taken as they were",
            memory.anew(),
            memory.taken()
        );
        // Moved back and sewn as it was (as Undo does, twice): what
        // was planned of it then is still there.
        let mut back = lines(&fonts, 8, satin);
        for (object, was) in back.objects.iter_mut().zip(&design.objects) {
            object.id = was.id;
        }
        plan::planned_with(&back, &mut memory);
        assert_eq!(
            memory.anew(),
            0,
            "satin {satin}: as it was before, and nothing planned again"
        );
    }
}
