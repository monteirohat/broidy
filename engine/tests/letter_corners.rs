//! Letters in satin, divided at their corners: a column found in a
//! letter isn't turned round a sharp corner in a fan, every stitch of
//! the turn through one hole at the inside of it; it's cut there into
//! straight pieces, each with its own stitch direction, that meet on a
//! straight line (see `SatinCorners::Divided`). The letters are the
//! repository's own fonts': Bebas Neue's plain capitals and Graduate's
//! slab serifs.

use broidy_engine::checks::{self, Problem};
use broidy_engine::geom::{Area, FillRule, Point, Transform};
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
/// The furthest a piece may stand past the letter's outline, and the
/// furthest the outline may be from what's sewn, mm: a stitch's own
/// width, and no step the eye would find.
const PAST: f64 = 0.1;
const SHORT: f64 = 0.3;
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
    // does. A piece that ends on the letter's outline cut aslant turns
    // its last stitches to lie along it: an M's diagonals by 15.)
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
    // Which corners are cut, and which piece runs through, is decided
    // on the grain: a letter a part in 1e12 larger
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

/// How far a needle point of the letter's top stitches stands past
/// its outline at the most, and how far a place of the outline is from
/// the nearest of those stitches at the most, mm: each with where. (The
/// letter sewn with no pull compensation, its needle points on the
/// sides of its pieces.)
fn edges(design: &Design) -> ((f64, Point), (f64, Point)) {
    use broidy_engine::geom::polyline;
    let mut design = design.clone();
    if let Stitch::Satin(satin) = &mut design.objects[0].stitch {
        satin.pull = Some(0.0);
    }
    let letter = design.objects[0].area();
    let outline: Vec<Vec<Point>> = letter.rings().map(|ring| polyline::closed(ring)).collect();
    let sewn = plan::plan(&design);
    let mut stitches: Vec<[Point; 2]> = Vec::new();
    for run in sewn.runs() {
        for (i, pair) in run.points.windows(2).enumerate() {
            if run.span_at(i + 1).map(|span| span.layer) == Some(Layer::Top) {
                stitches.push([pair[0], pair[1]]);
            }
        }
    }
    let mut past = (0.0, Point::ZERO);
    for p in stitches.iter().flatten().copied() {
        if !letter.contains(p) {
            let off = (outline.iter())
                .filter_map(|line| polyline::nearest(line, p))
                .map(|near| near.distance)
                .fold(f64::MAX, f64::min);
            if off > past.0 {
                past = (off, p);
            }
        }
    }
    // The stitches by the square millimetre each passes through.
    let cell = |p: Point| (p.x.floor() as i64, p.y.floor() as i64);
    let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (k, stitch) in stitches.iter().enumerate() {
        let steps = (stitch[0].distance(stitch[1]) / 0.5).ceil().max(1.0) as usize;
        for step in 0..=steps {
            let at = cell(stitch[0].lerp(stitch[1], step as f64 / steps as f64));
            let there = grid.entry(at).or_default();
            if there.last() != Some(&k) {
                there.push(k);
            }
        }
    }
    let mut short = (0.0, Point::ZERO);
    for line in &outline {
        for q in polyline::resample(line, 0.05) {
            let (x, y) = cell(q);
            let mut near = f64::MAX;
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for &k in grid.get(&(x + dx, y + dy)).into_iter().flatten() {
                        if let Some(found) = polyline::nearest(&stitches[k], q) {
                            near = near.min(found.distance);
                        }
                    }
                }
            }
            // (Nothing within a millimetre: that far, at the least.)
            let near = near.min(1.0);
            if near > short.0 {
                short = (near, q);
            }
        }
    }
    (past, short)
}

/// A piece that ends at the letter's outline ends on it: where one
/// stroke runs through to a letter's flat top or foot and another ends
/// on its side, what's sewn neither stands past the outline nor stops
/// short of it, at any size.
#[test]
fn a_piece_that_ends_at_the_letters_outline_ends_on_it() {
    let fonts = fonts();
    let mut worst = Vec::new();
    for face in FACES {
        for word in LETTERS {
            for size in [10.0, 15.0, 25.0, 35.0, 50.0] {
                let design = letter(&fonts, word, face, size, SatinCorners::Divided);
                let ((past, past_at), (short, short_at)) = edges(&design);
                if past > PAST || short > SHORT {
                    worst.push(format!(
                        "{face} {word} at {size}: {past:.2} mm past the outline at ({:.1}, {:.1}), {short:.2} mm short of it at ({:.1}, {:.1})",
                        past_at.x, past_at.y, short_at.x, short_at.y
                    ));
                }
            }
        }
    }
    assert!(worst.is_empty(), "{} of them:\n{}", worst.len(), worst.join("\n"));
}

/// A letter with a bowl on a stem (R, P, B, D): the stem is one piece,
/// whole; a bowl is one piece that begins on the stem and ends on it,
/// turning as it goes as a curve does, with no piece of its own for the
/// bar it comes back to the stem by; and an R's leg ends on its bowl.
#[test]
fn a_bowl_begins_and_ends_on_its_stem_and_a_leg_ends_on_the_bowl() {
    let fonts = fonts();
    for (word, due) in [("R", 3), ("P", 2), ("B", 3), ("D", 2)] {
        let design = letter(&fonts, word, "Bebas Neue", 25.0, SatinCorners::Divided);
        let pieces = columns(&design);
        assert_eq!(pieces.len(), due, "{word}: {} pieces", pieces.len());
        let all = || pieces.iter().flat_map(|piece| piece.a.iter().chain(&piece.b));
        let top = all().map(|p| p.y).fold(f64::MAX, f64::min);
        let foot = all().map(|p| p.y).fold(f64::MIN, f64::max);
        let tall = |piece: &Rails| {
            let ys = || piece.a.iter().chain(&piece.b).map(|p| p.y);
            ys().fold(f64::MIN, f64::max) - ys().fold(f64::MAX, f64::min) >= 0.98 * (foot - top)
        };
        let stems: Vec<&Rails> = (pieces.iter())
            .filter(|piece| tall(piece) && spread(piece) < 5.0)
            .collect();
        assert_eq!(
            stems.len(),
            1,
            "{word}: {} stems run whole from top to foot",
            stems.len()
        );
        let stem = stems[0];
        let ends = |piece: &Rails| {
            let (a, b) = (&piece.a, &piece.b);
            [a[0].lerp(b[0], 0.5), a[a.len() - 1].lerp(b[b.len() - 1], 0.5)]
        };
        let on = |piece: &Rails, p: Point| piece.along(p).1 <= 0.25;
        let others: Vec<&Rails> = pieces.iter().filter(|piece| !std::ptr::eq(*piece, stem)).collect();
        // Each of the others begins on the stem and ends on it, or
        // ends on one of them that does: an R's leg on its bowl, the
        // second of a B's bowls on the first. And one at the least is
        // a bowl on the stem at both its ends.
        let whole = |piece: &Rails| ends(piece).iter().all(|&end| on(stem, end));
        assert!(
            others.iter().any(|piece| whole(piece)),
            "{word}: no bowl with both its ends on the stem"
        );
        for piece in &others {
            let [one, other] = ends(piece);
            let met = |end: Point| {
                on(stem, end)
                    || end.y > foot - 0.5
                    || (others.iter()).any(|bowl| !std::ptr::eq(*bowl, *piece) && whole(bowl) && on(bowl, end))
            };
            assert!(
                met(one) && met(other),
                "{word}: a piece from ({:.1}, {:.1}) to ({:.1}, {:.1}), an end of it on neither the stem nor a bowl",
                one.x,
                one.y,
                other.x,
                other.y
            );
        }
        // And nowhere crowded: the waist least of all.
        let sewn = plan::plan(&design);
        let (holes, at) = crowd(&sewn);
        assert!(
            holes <= MOST_HOLES,
            "{word}: {holes} holes within {NEAR} mm of ({:.1}, {:.1})",
            at.x,
            at.y
        );
        let (_, thread) = checks::density_map_fine(&sewn).heaviest().unwrap();
        assert!(thread <= checks::DENSE, "{word}: {thread:.1} mm of thread on a mm²");
    }
}

#[test]
fn a_divided_letter_takes_no_more_cuts_of_the_thread_than_one_turned_round_its_corners() {
    // Six faces, since which pieces a letter is divided into and where
    // each ends is the face's: a slab's serifs, a script's loops.
    let mut fonts = Fonts::new();
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fonts");
    let files = [
        "bebas-neue",
        "graduate",
        "oswald",
        "fredoka",
        "dancing-script",
        "righteous",
    ];
    for name in files {
        fonts.add(std::fs::read(folder.join(format!("{name}.ttf"))).expect("the repository's fonts"));
    }
    let faces = [
        "Bebas Neue",
        "Graduate",
        "Oswald",
        "Fredoka",
        "Dancing Script",
        "Righteous",
    ];
    let letters = "M N W V A K Z E T L O S R P B D a e g k m n s w y";
    let mut more: Vec<String> = Vec::new();
    for face in faces {
        for size in [10.0, 15.0, 25.0, 35.0, 50.0] {
            let (mut round, mut divided) = (0, 0);
            let mut which: Vec<String> = Vec::new();
            for word in letters.split_whitespace() {
                let cuts = |corners| carried(&plan::plan(&letter(&fonts, word, face, size, corners))).1;
                let (was, is) = (cuts(SatinCorners::Auto), cuts(SatinCorners::Divided));
                round += was;
                divided += is;
                if is > was {
                    which.push(format!("{word} {was} to {is}"));
                }
            }
            if !which.is_empty() {
                more.push(format!(
                    "{face} at {size}: {round} cuts in all turned round, {divided} divided ({})",
                    which.join(", ")
                ));
            }
        }
    }
    assert!(more.is_empty(), "{} of the thirty:\n{}", more.len(), more.join("\n"));
}

#[test]
fn a_word_turned_on_the_cloth_is_divided_as_it_is_upright() {
    // Which piece runs through at a corner is the letter's own, and not
    // how it lies on the cloth: turned a quarter round, or by an angle
    // that's no part of a turn, each piece ends where it did, to within
    // what the outline's triangles, which aren't the same turned, move
    // a piece's end by (0.10 mm at the most, measured).
    // (Graduate's K is left out: turned, one of its serifs is found as
    // a column the other way across before anything is divided, by the
    // column finder as it was, for a satin that isn't divided too.)
    let fonts = fonts();
    let mut otherwise: Vec<String> = Vec::new();
    for (face, words) in [("Bebas Neue", ["MARIA", "MNWVAKZ"]), ("Graduate", ["MARIA", "MNWVAZ"])] {
        for word in words {
            let upright = letter(&fonts, word, face, 25.0, SatinCorners::Divided);
            let pieces = columns(&upright);
            let ends = |rails: &Rails| {
                [
                    rails.a[0],
                    rails.b[0],
                    rails.a[rails.a.len() - 1],
                    rails.b[rails.b.len() - 1],
                ]
            };
            for degrees in [90.0_f64, 37.0] {
                let mut turned = upright.clone();
                turned.objects[0].transform(Transform::rotate(degrees.to_radians()));
                let back = Transform::rotate(-degrees.to_radians());
                let found: Vec<[Point; 4]> = (columns(&turned).iter())
                    .map(|rails| ends(rails).map(|p| back.apply(p)))
                    .collect();
                // Each piece's four end corners, against the nearest
                // of the turned word's: the same piece, whichever of
                // its ends it's begun from and whichever of its sides
                // is the first.
                let off = |piece: &Rails| {
                    let [a, b, c, d] = ends(piece);
                    (found.iter())
                        .flat_map(|other| {
                            [[a, b, c, d], [b, a, d, c], [c, d, a, b], [d, c, b, a]].map(|same| {
                                (same.iter().zip(other))
                                    .map(|(p, q)| p.distance(*q))
                                    .fold(0.0, f64::max)
                            })
                        })
                        .fold(f64::INFINITY, f64::min)
                };
                let moved: Vec<String> = (pieces.iter().enumerate())
                    .filter(|(_, piece)| off(piece) > 0.15)
                    .map(|(i, piece)| format!("{i} by {:.2}", off(piece)))
                    .collect();
                if found.len() != pieces.len() || !moved.is_empty() {
                    otherwise.push(format!(
                        "{face} {word} turned by {degrees}: {} pieces for {}, moved: {}",
                        found.len(),
                        pieces.len(),
                        moved.join(", ")
                    ));
                }
            }
        }
    }
    assert!(otherwise.is_empty(), "{}", otherwise.join("\n"));
}

#[test]
fn a_short_bar_is_sewn_across_and_not_fanned_from_where_it_meets_its_stem() {
    // Righteous's E has a middle bar not twice as long as it's wide:
    // its stitches lie across it like any bar's, and don't all start
    // from the corner where its top meets the stem.
    let mut fonts = Fonts::new();
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fonts");
    fonts.add(std::fs::read(folder.join("righteous.ttf")).expect("the repository's fonts"));
    let mut fanned: Vec<String> = Vec::new();
    for size in [10.0, 15.0, 25.0, 35.0, 50.0] {
        let design = letter(&fonts, "E", "Righteous", size, SatinCorners::Divided);
        let most = (columns(&design).iter()).map(spread).fold(0.0, f64::max);
        let (holes, at) = crowd(&plan::plan(&design));
        if most > 20.0 || holes > MOST_HOLES {
            fanned.push(format!(
                "at {size}: a piece's stitches turn {most:.0} degrees, {holes} holes within {NEAR} mm of ({:.1}, {:.1})",
                at.x, at.y
            ));
        }
    }
    assert!(fanned.is_empty(), "{}", fanned.join("\n"));
}
