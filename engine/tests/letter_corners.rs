//! Letters in satin, divided at their corners: a column found in a
//! letter isn't turned round a sharp corner in a fan, every stitch of
//! the turn through one hole at the inside of it; it's cut there into
//! straight pieces, each with its own stitch direction, that meet on a
//! straight line (see `SatinCorners::Divided`). The letters are the
//! repository's own fonts': Bebas Neue's plain capitals and Graduate's
//! slab serifs.

use broidy_engine::checks::{self, Problem};
use broidy_engine::geom::{Area, FillRule, Point};
use broidy_engine::model::{Color, Design, Lettering, SatinColumn, SatinCorners, SatinStitch, Stitch};
use broidy_engine::plan::{self, StitchPlan};
use broidy_engine::stitch::Layer;
use broidy_engine::stitch::satin::Rails;
use broidy_engine::text::{self, Fonts};
use std::collections::HashMap;

/// Needle holes nearer one another than this, mm, are in one place.
const NEAR: f64 = 0.3;
/// The most holes a divided letter has in one place: what a satin has
/// where two of its columns meet, each with its underlay.
const MOST_HOLES: usize = 6;
/// The letters with corners: a column turning back on itself (M, N, W,
/// V, A), arms off a stem (K) and a bar into a slant (Z).
const LETTERS: [&str; 7] = ["M", "N", "W", "V", "A", "K", "Z"];
const FACES: [&str; 2] = ["Bebas Neue", "Graduate"];

fn fonts() -> Fonts {
    let mut fonts = Fonts::new();
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fonts");
    for name in ["bebas-neue", "graduate"] {
        fonts.add(std::fs::read(folder.join(format!("{name}.ttf"))).expect("the repository's fonts"));
    }
    fonts
}

/// A letter in satin, its columns found in it, `size` mm tall.
fn letter(fonts: &Fonts, word: &str, face: &str, size: f64, corners: SatinCorners) -> Design {
    let mut made = text::object(Lettering::new(word, face, size), fonts, Color::rgb(30, 40, 110)).unwrap();
    made.stitch = Stitch::Satin(SatinStitch {
        corners,
        ..SatinStitch::auto()
    });
    let mut design = Design::new("letter");
    design.add(made);
    design
}

fn columns(design: &Design) -> Vec<Rails> {
    let object = &design.objects[0];
    match &object.stitch {
        Stitch::Satin(satin) => plan::satin_rails(object, satin).expect("columns in a letter"),
        _ => Vec::new(),
    }
}

/// The most needle holes within [`NEAR`] of one of them, and where.
fn crowd(sewn: &StitchPlan) -> (usize, Point) {
    let points: Vec<Point> = sewn.runs().flat_map(|run| run.points.iter().copied()).collect();
    let cell = |p: Point| ((p.x / NEAR).floor() as i64, (p.y / NEAR).floor() as i64);
    let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, &p) in points.iter().enumerate() {
        grid.entry(cell(p)).or_default().push(i);
    }
    let mut most = (0, Point::ZERO);
    for &p in &points {
        let (x, y) = cell(p);
        let mut count = 0;
        for dx in -1..=1 {
            for dy in -1..=1 {
                if let Some(there) = grid.get(&(x + dx, y + dy)) {
                    count += there.iter().filter(|&&j| points[j].distance(p) <= NEAR).count();
                }
            }
        }
        if count > most.0 {
            most = (count, p);
        }
    }
    most
}

/// How far the lines across a column, as its stitches lie, are from
/// lying all one way, degrees: the most any is turned from the first.
/// (Those shorter than a millimetre say little of which way they lie.)
fn spread(rails: &Rails) -> f64 {
    let across: Vec<Point> = (rails.across(0.4).iter())
        .filter(|line| line[0].distance(line[1]) >= 1.0)
        .map(|line| (line[1] - line[0]).normalized())
        .collect();
    let Some(&first) = across.first() else { return 0.0 };
    (across.iter())
        .map(|way| first.cross(*way).atan2(first.dot(*way)).abs().to_degrees())
        .fold(0.0, f64::max)
}

/// How much of the letter its columns cover, and how much they cover
/// that isn't the letter's, as shares of its size.
fn cover(design: &Design, rails: &[Rails]) -> (f64, f64) {
    let letter = design.objects[0].area();
    let mut all = Area::empty();
    for r in rails {
        all = all.union(&Area::from_rings(&r.outline(), FillRule::NonZero));
    }
    (
        letter.intersection(&all).area() / letter.area(),
        all.difference(&letter).area() / letter.area(),
    )
}

/// The thread carried from one piece to the next, mm, and how many
/// times it's cut.
fn carried(sewn: &StitchPlan) -> (f64, usize) {
    let mut travel = 0.0;
    for run in sewn.runs() {
        for (i, pair) in run.points.windows(2).enumerate() {
            if run.span_at(i + 1).map(|span| span.layer) == Some(Layer::Travel) {
                travel += pair[0].distance(pair[1]);
            }
        }
    }
    (travel, sewn.runs().count().saturating_sub(1))
}

#[test]
fn a_letters_corners_are_divided_and_no_hole_is_used_more_than_a_satins_share() {
    let fonts = fonts();
    for face in FACES {
        for word in LETTERS {
            let design = letter(&fonts, word, face, 25.0, SatinCorners::Divided);
            let sewn = plan::plan(&design);
            // No pile of holes at any corner, where the fan had as many
            // as eighteen.
            let (holes, at) = crowd(&sewn);
            assert!(
                holes <= MOST_HOLES,
                "{face} {word}: {holes} holes within {NEAR} mm of ({:.1}, {:.1})",
                at.x,
                at.y
            );
            // The thread on the heaviest square millimetre is under what
            // the checks call dense, and they say nothing of it.
            let (_, thread) = checks::density_map_fine(&sewn).heaviest().unwrap();
            assert!(
                thread <= checks::DENSE,
                "{face} {word}: {thread:.1} mm of thread on a mm²"
            );
            let issues = checks::check(&design, &sewn);
            assert!(
                !issues
                    .iter()
                    .any(|issue| matches!(issue.problem, Problem::Dense { .. } | Problem::TravelShows { .. })),
                "{face} {word}: {:?}",
                issues.iter().map(|issue| &issue.problem).collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn each_piece_of_a_divided_letter_keeps_its_own_stitch_direction() {
    let fonts = fonts();
    // Bebas Neue's strokes are straight: every piece of them is sewn
    // one way, where a column turned round the M's shoulder through
    // more than 170 degrees. (A V's arms taper, and their stitches lie
    // across the taper, some ten degrees; an A's bar ends along the
    // legs it's between, some sixteen. A K's arm and leg meet at 42
    // degrees, which is under what's a corner, and turn as a curve
    // does.)
    for word in LETTERS {
        let most = if word == "K" { 50.0 } else { 20.0 };
        let design = letter(&fonts, word, "Bebas Neue", 25.0, SatinCorners::Divided);
        for (k, rails) in columns(&design).iter().enumerate() {
            let turned = spread(rails);
            assert!(
                turned <= most,
                "{word}, piece {k}: its stitches turn {turned:.1} degrees"
            );
        }
    }
    // And the M is its two uprights and its two diagonals at the least.
    let m = columns(&letter(&fonts, "M", "Bebas Neue", 25.0, SatinCorners::Divided));
    assert!(m.len() >= 4, "{} pieces", m.len());
    let round = columns(&letter(&fonts, "M", "Bebas Neue", 25.0, SatinCorners::Auto));
    assert!(round.iter().any(|rails| spread(rails) > 150.0));
}

#[test]
fn no_cloth_shows_between_the_pieces_and_the_thread_isnt_cut_within_a_letter() {
    let fonts = fonts();
    for face in FACES {
        for word in LETTERS {
            let design = letter(&fonts, word, face, 25.0, SatinCorners::Divided);
            let (covered, spilt) = cover(&design, &columns(&design));
            assert!(
                covered > 0.97 && spilt < 0.02,
                "{face} {word}: {covered:.3} covered, {spilt:.3} spilt"
            );
            // One length of thread, and little of it carried: what is,
            // under the pieces sewn after.
            let sewn = plan::plan(&design);
            let (travel, cuts) = carried(&sewn);
            assert_eq!(cuts, 0, "{face} {word}: the thread is cut {cuts} times");
            assert!(travel < 40.0, "{face} {word}: {travel:.1} mm carried");
        }
    }
}

#[test]
fn a_letter_is_divided_the_same_a_hair_larger_or_smaller() {
    // Which corners are cut, mitred or capped, and which piece runs
    // through, is decided on the grain: a letter a part in 1e12 larger
    // or smaller is the same pieces with the same stitches.
    let fonts = fonts();
    for face in FACES {
        for word in ["M", "A", "K", "Z"] {
            for size in [12.0, 25.0] {
                let sewn = |size: f64| {
                    let design = letter(&fonts, word, face, size, SatinCorners::Divided);
                    (columns(&design).len(), plan::plan(&design))
                };
                let (pieces, exact) = sewn(size);
                for hair in [size * (1.0 + 1e-12), size * (1.0 - 1e-12)] {
                    let (other_pieces, other) = sewn(hair);
                    assert_eq!(pieces, other_pieces, "{face} {word} at {size}");
                    let (a, b): (Vec<Point>, Vec<Point>) = (
                        exact.runs().flat_map(|run| run.points.iter().copied()).collect(),
                        other.runs().flat_map(|run| run.points.iter().copied()).collect(),
                    );
                    assert_eq!(a.len(), b.len(), "{face} {word} at {size}");
                    let off = a.iter().zip(&b).map(|(p, q)| p.distance(*q)).fold(0.0, f64::max);
                    assert!(off < 1e-6, "{face} {word} at {size}: {off} mm apart");
                }
            }
        }
    }
}

#[test]
fn a_letter_saved_before_there_were_divided_corners_is_sewn_as_it_was() {
    // A design's file says a satin's corners only where they aren't
    // left to turn: one saved by 0.3.16 says nothing, is read as turning
    // round them, and sews as it did, the fan and all.
    let fonts = fonts();
    let design = letter(&fonts, "M", "Bebas Neue", 25.0, SatinCorners::Auto);
    let kept = design.to_json();
    assert!(!kept.contains("corners"), "{kept}");
    let read = Design::from_json(&kept).unwrap();
    assert!(matches!(&read.objects[0].stitch, Stitch::Satin(satin)
        if satin.corners == SatinCorners::Auto && satin.column == SatinColumn::Auto));
    let sewn = plan::plan(&read);
    assert_eq!(columns(&read).len(), 2);
    let stitches: usize = sewn.runs().map(|run| run.points.len()).sum();
    assert!((428..=436).contains(&stitches), "{stitches} stitches (432 in 0.3.16)");
    let (holes, _) = crowd(&sewn);
    assert!(holes >= 15, "{holes} holes at the shoulder (18 in 0.3.16)");
    // Divided, it says so, and is read back so.
    let divided = letter(&fonts, "M", "Bebas Neue", 25.0, SatinCorners::Divided);
    let kept = divided.to_json();
    assert!(kept.contains(r#""corners": "divided""#), "{kept}");
    let read = Design::from_json(&kept).unwrap();
    assert!(matches!(&read.objects[0].stitch, Stitch::Satin(satin) if satin.corners == SatinCorners::Divided));
}
