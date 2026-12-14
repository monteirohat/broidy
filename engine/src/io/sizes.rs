//! A design in several sizes at once, to hand over or to sell: for each
//! hoop asked for, the design as large as goes in it, its stitches
//! worked out again at that size (none is another stretched), each
//! size's files in a folder of its own, and a note saying what's what.

use super::bundle::{Bundle, bundle};
use super::num;
use super::zip::Filed;
use crate::geom::Transform;
use crate::model::{Design, Hoop};
use crate::plan::{self, StitchPlan};
use std::fmt::Write as _;

/// The room left between the stitches and the hoop's edge at each
/// side, mm.
pub const SPARE: f64 = 2.0;

/// A design made the size of a hoop.
#[derive(Clone, Debug, PartialEq)]
pub struct Sized {
    /// The hoop it was asked for, as hoops are said: upright.
    pub hoop: Hoop,
    /// The design lies across the hoop, which is turned on its side
    /// for it: that way it's larger than it would be upright.
    pub turned: bool,
    /// The design at that size, in the middle of the hoop as it lies
    /// round it (`hoop`, on its side where `turned`).
    pub design: Design,
    /// Its stitches, worked out for that size.
    pub plan: StitchPlan,
    /// How many times the size it was drawn at.
    pub scale: f64,
}

/// The hoops a size is called by its inches for, and what it's called.
const IN_INCHES: [(Hoop, &str); 5] = [
    (Hoop::new(100.0, 100.0), "4x4"),
    (Hoop::new(130.0, 180.0), "5x7"),
    (Hoop::new(160.0, 260.0), "6x10"),
    (Hoop::new(200.0, 200.0), "8x8"),
    (Hoop::new(200.0, 300.0), "8x12"),
];

/// What a hoop's size is called in inches, as hoops are sold: "5x7".
/// None, of one that isn't sold by its inches.
pub fn inches(hoop: Hoop) -> Option<&'static str> {
    let same = |a: f64, b: f64| (a - b).abs() < 0.5;
    (IN_INCHES.iter())
        .find(|(sold, _)| same(sold.width, hoop.width) && same(sold.height, hoop.height))
        .map(|(_, name)| *name)
}

/// What a hoop's size is called at the end of its files' names: "5x7",
/// or its mm where it has no inches ("70x70mm").
pub fn label(hoop: Hoop) -> String {
    match inches(hoop) {
        Some(inches) => inches.to_string(),
        None => format!("{}x{}mm", num(hoop.width), num(hoop.height)),
    }
}

/// The folder a hoop's files are in: "5x7_130x180mm", "70x70mm".
pub fn folder(hoop: Hoop) -> String {
    let mm = format!("{}x{}mm", num(hoop.width), num(hoop.height));
    match inches(hoop) {
        Some(inches) => format!("{inches}_{mm}"),
        None => mm,
    }
}

/// How many times a design is fitted to its stitches at the most.
const FITTINGS: usize = 6;

/// How many times larger what's `wide` by `tall` is made to just go in
/// a hoop with `spare` at each side.
fn times(wide: f64, tall: f64, hoop: Hoop, spare: f64) -> f64 {
    let of = |room: f64, has: f64| if has > 1e-9 { room / has } else { f64::INFINITY };
    of(hoop.width - 2.0 * spare, wide).min(of(hoop.height - 2.0 * spare, tall))
}

/// A design made as large as goes in a hoop, with [`SPARE`] between its
/// stitches and the hoop's edge at each side: larger or smaller than
/// it's drawn, the same shape, upright in the hoop or across it,
/// whichever way it's larger. Its stitches are worked out again for
/// that size, as long and as close as the design asks: they aren't
/// stretched. None, of a design that sews nothing.
pub fn sized(design: &Design, hoop: Hoop) -> Option<Sized> {
    let drawn = design.bounds();
    let (wide, tall) = (drawn.width(), drawn.height());
    if drawn.is_empty() || wide.max(tall) < 1e-6 {
        return None;
    }
    let across = Hoop::new(hoop.height, hoop.width);
    let turned = times(wide, tall, across, SPARE) > times(wide, tall, hoop, SPARE) * (1.0 + 1e-9);
    let lies = if turned { across } else { hoop };
    // Fitted by what's drawn first; then by its stitches, which go a
    // little past that (half a border's width, what a fill is let out
    // by): made larger or smaller, and moved, until they have their
    // room and no more.
    let room = lies.rect().inflated(-SPARE);
    let mut at = design.clone();
    at.hoop = lies;
    if !at.fit_in_hoop(SPARE) {
        return None;
    }
    let mut made = None;
    for _ in 0..FITTINGS {
        let plan = plan::plan(&at);
        let sewn = plan.stats().bounds;
        if plan.is_empty() || sewn.is_empty() {
            return None;
        }
        let by = times(sewn.width(), sewn.height(), lies, SPARE);
        let past = [
            room.min.x - sewn.min.x,
            sewn.max.x - room.max.x,
            room.min.y - sewn.min.y,
            sewn.max.y - room.max.y,
        ];
        let inside = past.into_iter().all(|past| past < 0.005);
        let last = inside.then_some((at.clone(), plan));
        // (One that's inside is kept, until a closer one is too.)
        made = last.or(made);
        if (inside && by < 1.002) || !by.is_finite() {
            break;
        }
        let t = Transform::translate(room.center() - sewn.center())
            .then_first(Transform::scale(by, by).about(sewn.center()));
        for object in &mut at.objects {
            object.transform(t);
        }
        for reference in &mut at.references {
            reference.transform(t);
        }
    }
    let (design, plan) = made?;
    let now = design.bounds();
    let scale = now.width().max(now.height()) / wide.max(tall);
    Some(Sized {
        hoop,
        turned,
        design,
        plan,
        scale,
    })
}

/// So many of a thing, as it's said: "1 cut", "3 cuts".
fn counted(n: usize, one: &str, more: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { more })
}

/// A design in several sizes, as one set of files: each size's in a
/// folder of its own ([`folder`]), what [`bundle`] makes of it (`what`),
/// named for the design and the size ("Leaf-5x7.pes"), and a note
/// (`README.txt`) first, listing the sizes. `name`: the design's.
pub fn sizes(name: &str, sized: &[&Sized], what: &Bundle) -> Vec<Filed> {
    let named = if name.trim().is_empty() { "design" } else { name.trim() };
    let mut files: Vec<Filed> = Vec::new();
    let mut note = format!("{named}\n");
    let _ = writeln!(
        note,
        "\nIn {}, each in a folder of its own. The stitches of each were worked out for its\nsize: none is another stretched.\n\nSizes",
        if sized.len() == 1 {
            "one size".to_string()
        } else {
            format!("{} sizes", sized.len())
        },
    );
    let folders: Vec<String> = sized.iter().map(|size| folder(size.hoop)).collect();
    let wide = folders.iter().map(|folder| folder.chars().count()).max().unwrap_or(0);
    for (size, folder) in sized.iter().zip(&folders) {
        let mut plan = size.plan.clone();
        plan.name = format!("{named} {}", label(size.hoop));
        let lock = size.design.settings.lock;
        for file in bundle(&plan, size.design.hoop, lock, what) {
            files.push(Filed {
                name: format!("{folder}/{}", file.name),
                bytes: file.bytes,
            });
        }
        let stats = size.plan.stats();
        let tenth = |mm: f64| num((mm * 10.0).round() / 10.0);
        let _ = writeln!(
            note,
            "  {folder:wide$}  {} x {} mm, for a {} x {} mm hoop{}. {}, {}, {}.",
            tenth(stats.bounds.width()),
            tenth(stats.bounds.height()),
            num(size.hoop.width),
            num(size.hoop.height),
            if size.turned {
                ", across it (turn the design or the hoop a quarter)"
            } else {
                ""
            },
            counted(stats.stitches, "stitch", "stitches"),
            counted(stats.colors.len(), "thread", "threads"),
            counted(stats.trims, "cut", "cuts"),
        );
    }
    note.push_str(
        "\nIn each folder, README.txt says whose machines read which file, and lists the threads\nin the order they go on.\n",
    );
    files.insert(
        0,
        Filed {
            name: "README.txt".to_string(),
            bytes: note.into_bytes(),
        },
    );
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, Rect, pt};
    use crate::model::{Color, FillStitch, Object, RunStitch, SatinStitch, Stitch};

    /// A leaf 40 mm wide and 20 tall: a filled box, a line of running
    /// stitch along its middle, and a satin border round it.
    fn leaf() -> Design {
        let mut design = Design::new("Leaf");
        let round = Path::rect(Rect::new(pt(0.0, 0.0), pt(40.0, 20.0)));
        design.add(Object::new(
            round.clone(),
            Stitch::Fill(FillStitch::default()),
            Color::rgb(40, 120, 60),
        ));
        design.add(Object::new(
            Path::line(pt(2.0, 10.0), pt(38.0, 10.0)),
            Stitch::Run(RunStitch::default()),
            Color::rgb(20, 60, 30),
        ));
        design.add(Object::new(
            round,
            Stitch::Satin(SatinStitch::of_width(2.0)),
            Color::rgb(20, 60, 30),
        ));
        design
    }

    /// The longest stitch of a plan's run along the leaf's middle, mm.
    fn longest_in_the_middle(plan: &StitchPlan, half: f64) -> f64 {
        let mut longest: f64 = 0.0;
        for run in plan.runs() {
            for pair in run.points.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                // (Along the middle, clear of the border and the fill's
                // rows, which turn at the edges.)
                if a.y.abs() < 0.05 && b.y.abs() < 0.05 && a.x.abs() < half && b.x.abs() < half {
                    longest = longest.max((b - a).length());
                }
            }
        }
        longest
    }

    #[test]
    fn a_design_is_made_as_large_as_a_hoop_takes_with_its_stitches_worked_out_again() {
        let design = leaf();
        let drawn = plan::plan(&design);
        let small = sized(&design, Hoop::new(100.0, 100.0)).expect("it sews");
        assert!(!small.turned && small.design.hoop == Hoop::new(100.0, 100.0));
        // The stitches have 2 mm to the hoop's edge at each side, and
        // are as wide as that leaves: 96.
        let sewn = small.plan.stats().bounds;
        let room = Hoop::new(100.0, 100.0).rect().inflated(-SPARE + 0.01);
        assert!(room.contains(sewn.min) && room.contains(sewn.max), "{sewn:?}");
        assert!(sewn.width() > 95.0, "{sewn:?}");
        assert!(sewn.center().length() < 0.6, "{sewn:?}");
        assert!(small.scale > 2.2 && small.scale < 2.4, "{}", small.scale);
        // More stitches, not longer ones: the line along its middle is
        // sewn in stitches as long as it was drawn with.
        assert!(small.plan.stats().stitches > 2 * drawn.stats().stitches);
        let centred = {
            let mut centred = design.clone();
            centred.center_in_hoop(&[]);
            plan::plan(&centred)
        };
        let (was, now) = (
            longest_in_the_middle(&centred, 15.0),
            longest_in_the_middle(&small.plan, 15.0),
        );
        assert!(was > 1.0 && (now - was).abs() < 0.3, "{was} {now}");
        // Nothing drawn, nothing made.
        assert!(sized(&Design::new("Empty"), Hoop::new(100.0, 100.0)).is_none());
    }

    #[test]
    fn a_wide_design_lies_across_a_tall_hoop() {
        let across = sized(&leaf(), Hoop::new(130.0, 180.0)).expect("it sews");
        assert!(across.turned);
        assert_eq!(
            (across.hoop, across.design.hoop),
            (Hoop::new(130.0, 180.0), Hoop::new(180.0, 130.0))
        );
        let sewn = across.plan.stats().bounds;
        assert!(sewn.width() > 175.0 && sewn.width() <= 176.01, "{sewn:?}");
        // A tall one stays upright.
        let mut tall = leaf();
        for object in &mut tall.objects {
            object.transform(crate::geom::Transform::rotate(std::f64::consts::FRAC_PI_2));
        }
        let upright = sized(&tall, Hoop::new(130.0, 180.0)).expect("it sews");
        assert!(!upright.turned && upright.design.hoop == Hoop::new(130.0, 180.0));
        assert!(upright.plan.stats().bounds.height() > 175.0);
    }

    #[test]
    fn the_sizes_are_each_in_a_folder_with_a_note_listing_them() {
        let design = leaf();
        let hoops = [Hoop::new(70.0, 70.0), Hoop::new(100.0, 100.0), Hoop::new(130.0, 180.0)];
        let sized: Vec<Sized> = hoops.iter().filter_map(|hoop| sized(&design, *hoop)).collect();
        assert_eq!(sized.len(), 3);
        let what = Bundle {
            formats: vec![crate::formats::Format::Pes, crate::formats::Format::Dst],
            pages: None,
            picture: false,
            ..Bundle::default()
        };
        let files = sizes("Leaf", &sized.iter().collect::<Vec<_>>(), &what);
        let names: Vec<&str> = files.iter().map(|file| file.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "README.txt",
                "70x70mm/README.txt",
                "70x70mm/Leaf-70x70mm.pes",
                "70x70mm/Leaf-70x70mm.dst",
                "4x4_100x100mm/README.txt",
                "4x4_100x100mm/Leaf-4x4.pes",
                "4x4_100x100mm/Leaf-4x4.dst",
                "5x7_130x180mm/README.txt",
                "5x7_130x180mm/Leaf-5x7.pes",
                "5x7_130x180mm/Leaf-5x7.dst",
            ]
        );
        // Each machine's file is that size's stitches, under the name
        // of the design and the size.
        let lock = design.settings.lock;
        let mut plan = sized[1].plan.clone();
        plan.name = "Leaf 4x4".into();
        let written = crate::formats::write(&plan, crate::formats::Format::Pes, lock).unwrap();
        assert!(files[5].bytes == written);
        let note = String::from_utf8(files[0].bytes.clone()).unwrap();
        assert!(
            note.starts_with("Leaf\n\nIn 3 sizes, each in a folder of its own."),
            "{note}"
        );
        let stats = sized[1].plan.stats();
        let line = format!(
            "  4x4_100x100mm  {} x {} mm, for a 100 x 100 mm hoop. {} stitches, 2 threads, 1 cut.\n",
            num((stats.bounds.width() * 10.0).round() / 10.0),
            num((stats.bounds.height() * 10.0).round() / 10.0),
            stats.stitches,
        );
        assert!(note.contains(&line), "{note}\n{line}");
        assert!(
            note.contains("for a 130 x 180 mm hoop, across it (turn the design or the hoop a quarter)."),
            "{note}"
        );
        // And as one archive.
        assert_eq!(super::super::zip::unzip(&super::super::zip::zip(&files)), Ok(files));
    }

    #[test]
    fn a_hoops_size_is_called_by_its_inches_where_its_sold_by_them() {
        assert_eq!(label(Hoop::new(160.0, 260.0)), "6x10");
        assert_eq!(folder(Hoop::new(160.0, 260.0)), "6x10_160x260mm");
        assert_eq!(
            (label(Hoop::new(140.0, 200.0)), folder(Hoop::new(140.0, 200.0))),
            ("140x200mm".to_string(), "140x200mm".to_string())
        );
        assert_eq!(inches(Hoop::new(240.0, 360.0)), None);
    }
}
