//! Where the copies of something go when it's repeated: along a row,
//! round a circle, or reflected. Each is what takes the thing itself to
//! one copy of it, so [`Design::repeated`](super::Design::repeated)
//! makes them of any objects. Millimetres, and nothing here changes a
//! design.

use crate::geom::{Point, Rect, Transform};

/// As many copies as a layout makes, at the most.
pub const MOST: usize = 1000;
/// A box narrower than this across the way its copies go is taken as
/// this wide, mm: there's no end of copies of nothing.
const LEAST: f64 = 0.2;

/// Which way something is reflected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mirror {
    /// Left to right: a copy at its right, turned over.
    Across,
    /// Top to bottom: a copy under it, turned over.
    Down,
    /// Both ways: three copies, one beside it, one under it, and one
    /// across from it.
    Both,
}

/// A row of copies drawn out from what's in the box `round`, as far and
/// the way `along` goes: each as far from the one before as the two
/// reach toward each other that way, and `gap` more; another for each
/// such step along, each once half the step to it is gone. None, drawn
/// out less than that.
///
/// Each copy is turned `turn` more than the one before (radians, the
/// way a clock's hands go), about its own middle; by nothing, they're
/// all as the thing is. A copy turned is taken to reach as far as its
/// box does, turned with it.
pub fn row(round: Rect, along: Point, gap: f64, turn: f64) -> Vec<Transform> {
    let far = along.length();
    if far < 1e-9 || nothing(round) {
        return Vec::new();
    }
    let way = along * (1.0 / far);
    let middle = round.center();
    let mut copies = Vec::new();
    let (mut gone, mut before) = (0.0, across(round, way));
    while copies.len() < MOST {
        // (A box turned reaches as far along the way as it does, as it
        // is, along the way turned back.)
        let turned = turn * (copies.len() + 1) as f64;
        let reach = across(round, way.rotated(-turned));
        let step = ((before + reach) / 2.0 + gap).max(LEAST);
        if far < gone + step / 2.0 {
            break;
        }
        gone += step;
        before = reach;
        let there = Transform::translate(way * gone);
        copies.push(if turned == 0.0 {
            there
        } else {
            Transform::rotate(turned).about(middle).then(there)
        });
    }
    copies
}

/// Whether a box has nothing in it to copy: none, or a point.
fn nothing(round: Rect) -> bool {
    round.is_empty() || round.width() + round.height() < 1e-9
}

/// How far a box reaches along a direction (one long).
fn across(round: Rect, way: Point) -> f64 {
    round.width() * way.x.abs() + round.height() * way.y.abs()
}

/// Copies round a circle whose middle is `center`, the thing in the box
/// `round` being one of those that stand on it: evenly round, the way
/// a clock's hands go, so the last is as far from the first as each is
/// from the next.
///
/// `count` is how many stand on the circle, the thing itself counted;
/// with none said, as many as go round it with `gap` between one box
/// and the next and none over another. `turned`, each is turned as it
/// goes round, so what faced the middle still does; not, each is
/// upright as the thing is. None, where the circle has no size, or no
/// second one goes on it.
pub fn ring(round: Rect, center: Point, count: Option<usize>, gap: f64, turned: bool) -> Vec<Transform> {
    let from = round.center() - center;
    let radius = from.length();
    if radius < 1e-6 || nothing(round) {
        return Vec::new();
    }
    let standing = match count {
        Some(count) => count.min(MOST + 1),
        None => fitting(round, from, gap, turned),
    };
    if standing < 2 {
        return Vec::new();
    }
    let turn = std::f64::consts::TAU / standing as f64;
    (1..standing)
        .map(|copy| {
            let by = turn * copy as f64;
            if turned {
                Transform::rotate(by).about(center)
            } else {
                Transform::translate(from.rotated(by) - from)
            }
        })
        .collect()
}

/// Copies round a circle as a kaleidoscope has them: as [`ring`]'s,
/// each turned as it goes round, but every other one turned over, so
/// each is the reflection of the one before it and of the one after,
/// about the line from the middle that runs half way between them.
///
/// `count` is how many stand on the circle, the thing itself counted,
/// and one less where that's odd (they go in pairs); with none said,
/// as many as go round with `gap` between one box and the next. None,
/// where the circle has no size, or no second one goes on it.
pub fn kaleidoscope(round: Rect, center: Point, count: Option<usize>, gap: f64) -> Vec<Transform> {
    let from = round.center() - center;
    let radius = from.length();
    if radius < 1e-6 || nothing(round) {
        return Vec::new();
    }
    let standing = match count {
        Some(count) => count.min(MOST + 1),
        None => fitting(round, from, gap, true),
    };
    let standing = standing - standing % 2;
    if standing < 2 {
        return Vec::new();
    }
    let turn = std::f64::consts::TAU / standing as f64;
    let out = from.angle();
    (1..standing)
        .map(|copy| {
            let by = turn * copy as f64;
            if copy % 2 == 0 {
                return Transform::rotate(by).about(center);
            }
            // Turned over about the line from the middle half way to
            // where it stands.
            let line = Transform::rotate(out + by / 2.0);
            let back = Transform::rotate(-(out + by / 2.0));
            back.then(Transform::scale(1.0, -1.0)).then(line).about(center)
        })
        .collect()
}

/// How many of the box go round the circle it stands on, `from` its
/// middle to the box's, with `gap` between one and the next.
fn fitting(round: Rect, from: Point, gap: f64, turned: bool) -> usize {
    let radius = from.length();
    let out = from * (1.0 / radius);
    if turned {
        // Turned as they go, they're nearest each other at the corners
        // they have toward the middle: the half of that side each has,
        // seen from the middle, is half the turn between two of them.
        let along = (across(round, Point::new(-out.y, out.x)) + gap).max(LEAST);
        let inner = radius - across(round, out) / 2.0;
        if inner <= 1e-9 {
            // (The middle is inside the box: one across from it, where
            // there's room for that.)
            return if 2.0 * radius >= across(round, out) + gap { 2 } else { 1 };
        }
        let most = (std::f64::consts::PI / (along / (2.0 * inner)).atan()).floor();
        return (most as usize).clamp(1, MOST + 1);
    }
    // Upright, how near two can stand depends on where they are on the
    // circle: the most of them that leaves every one clear of the next.
    let (wide, tall) = ((round.width() + gap).max(LEAST), (round.height() + gap).max(LEAST));
    let clear = |standing: usize| {
        let turn = std::f64::consts::TAU / standing as f64;
        (0..standing).all(|at| {
            let apart = from.rotated(turn * (at + 1) as f64) - from.rotated(turn * at as f64);
            apart.x.abs() >= wide - 1e-9 || apart.y.abs() >= tall - 1e-9
        })
    };
    let most = ((std::f64::consts::TAU * radius / wide.min(tall)).floor() as usize).clamp(1, MOST + 1);
    (2..=most).rev().find(|standing| clear(*standing)).unwrap_or(1)
}

/// The thing in the box `round` reflected, `apart` between it and each
/// copy beside it: turned over about a line half of `apart` past its
/// right side (across), past its foot (down), or both, where a third
/// copy is across from it, turned over both ways.
pub fn mirrored(round: Rect, way: Mirror, apart: f64) -> Vec<Transform> {
    if nothing(round) {
        return Vec::new();
    }
    let about = Point::new(round.max.x + apart / 2.0, round.max.y + apart / 2.0);
    let across = Transform::scale(-1.0, 1.0).about(about);
    let down = Transform::scale(1.0, -1.0).about(about);
    match way {
        Mirror::Across => vec![across],
        Mirror::Down => vec![down],
        Mirror::Both => vec![across, Transform::scale(-1.0, -1.0).about(about), down],
    }
}

/// Which way the thing in the box `round` was reflected, and how far
/// from it, where `steps` are what took it to its reflections, as
/// [`mirrored`] makes them: so they can be set nearer or further. None,
/// where they aren't that (turned since, or not beside it).
pub fn reflection(round: Rect, steps: &[Transform]) -> Option<(Mirror, f64)> {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    // Which way each turns over, and how far its line is past the box.
    let each = |step: &Transform| {
        if !(near(step.b, 0.0) && near(step.c, 0.0) && near(step.a.abs(), 1.0) && near(step.d.abs(), 1.0)) {
            return None;
        }
        let (across, down) = (step.e - 2.0 * round.max.x, step.f - 2.0 * round.max.y);
        match (step.a < 0.0, step.d < 0.0) {
            (true, false) if near(step.f, 0.0) => Some((Mirror::Across, across, across)),
            (false, true) if near(step.e, 0.0) => Some((Mirror::Down, down, down)),
            (true, true) => Some((Mirror::Both, across, down)),
            _ => None,
        }
    };
    let ways: Vec<(Mirror, f64, f64)> = steps.iter().map(each).collect::<Option<_>>()?;
    let apart = ways.first()?.1;
    let alike = ways
        .iter()
        .all(|(_, across, down)| near(*across, apart) && near(*down, apart));
    let has = |way: Mirror| ways.iter().filter(|(each, ..)| *each == way).count();
    let way = match (has(Mirror::Across), has(Mirror::Down), has(Mirror::Both)) {
        (1, 0, 0) => Mirror::Across,
        (0, 1, 0) => Mirror::Down,
        (1, 1, 1) => Mirror::Both,
        _ => return None,
    };
    (alike && apart > -1e-6 && !nothing(round)).then_some((way, apart.max(0.0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;

    fn boxed(x: f64, y: f64, wide: f64, tall: f64) -> Rect {
        Rect::new(pt(x, y), pt(x + wide, y + tall))
    }

    /// The box, where a copy's transform takes it.
    fn taken(round: Rect, by: Transform) -> Rect {
        let corners = [
            round.min,
            pt(round.max.x, round.min.y),
            round.max,
            pt(round.min.x, round.max.y),
        ];
        Rect::of(&corners.map(|corner| by.apply(corner)))
    }

    #[test]
    fn a_row_has_another_copy_for_each_step_its_drawn_out() {
        let round = boxed(0.0, 0.0, 10.0, 6.0);
        // Level: a box's width and the gap from one to the next.
        assert!(row(round, pt(5.9, 0.0), 2.0, 0.0).is_empty());
        assert_eq!(row(round, pt(6.1, 0.0), 2.0, 0.0).len(), 1);
        let three = row(round, pt(37.0, 0.0), 2.0, 0.0);
        assert_eq!(three.len(), 3);
        for (at, by) in three.iter().enumerate() {
            let copy = taken(round, *by);
            assert!((copy.min.x - 12.0 * (at + 1) as f64).abs() < 1e-9 && copy.min.y.abs() < 1e-9);
            assert!((copy.width() - 10.0).abs() < 1e-9);
        }
        // Upright, its height; the other way, back along it.
        let up = row(round, pt(0.0, -16.5), 2.0, 0.0);
        assert_eq!(up.len(), 2);
        assert!((taken(round, up[1]).min.y + 16.0).abs() < 1e-9);
        // Aslant, as far as the box is across that way: no copy is
        // over the one before.
        let aslant = row(round, pt(40.0, 40.0), 0.0, 0.0);
        assert!(aslant.len() >= 3);
        let (first, second) = (taken(round, aslant[0]), taken(round, aslant[1]));
        assert!(first.min.x >= round.max.x - 1e-9 || first.min.y >= round.max.y - 1e-9);
        assert!((second.min.x - first.min.x - (first.min.x - round.min.x)).abs() < 1e-9);
        // Never without end.
        assert_eq!(row(boxed(0.0, 0.0, 0.0, 0.0), pt(10.0, 0.0), 0.0, 0.0).len(), 0);
        assert_eq!(row(boxed(0.0, 0.0, 0.01, 0.01), pt(900.0, 0.0), 0.0, 0.0).len(), MOST);
    }

    #[test]
    fn a_rows_copies_are_each_turned_more_than_the_one_before_and_still_clear_of_it() {
        // A box 10 wide and 6 tall, each copy a quarter turn on from
        // the one before: the first is 6 wide and 10 tall, the second
        // upside down, as wide as the box; each about its own middle,
        // level with the box's, and the gap from the one before.
        let round = boxed(0.0, 0.0, 10.0, 6.0);
        let quarter = std::f64::consts::FRAC_PI_2;
        let turned = row(round, pt(40.0, 0.0), 2.0, quarter);
        assert_eq!(turned.len(), 4);
        let stand: Vec<Rect> = turned.iter().map(|by| taken(round, *by)).collect();
        let mut before = round;
        for (at, copy) in stand.iter().enumerate() {
            let (wide, tall) = if at % 2 == 0 { (6.0, 10.0) } else { (10.0, 6.0) };
            assert!(
                (copy.width() - wide).abs() < 1e-9 && (copy.height() - tall).abs() < 1e-9,
                "{at}: {copy:?}"
            );
            assert!((copy.center().y - 3.0).abs() < 1e-9, "{at}: {copy:?}");
            assert!((copy.min.x - before.max.x - 2.0).abs() < 1e-9, "{at}: {copy:?}");
            before = *copy;
        }
        // The way a clock's hands go: what was its head's middle is at
        // the first copy's right, and at the second's foot.
        let head = pt(5.0, 0.0);
        assert!((turned[0].apply(head) - pt(stand[0].max.x, 3.0)).length() < 1e-9);
        assert!((turned[1].apply(head) - pt(stand[1].center().x, 6.0)).length() < 1e-9);
        // The other way, by as much: what was its head is at the left.
        let back = row(round, pt(40.0, 0.0), 2.0, -quarter);
        assert!((back[0].apply(head) - pt(taken(round, back[0]).min.x, 3.0)).length() < 1e-9);
        // A copy is there once half the step to it is gone: the first
        // step here is half of each box and the gap, 10.
        assert!(row(round, pt(4.9, 0.0), 2.0, quarter).is_empty());
        assert_eq!(row(round, pt(5.1, 0.0), 2.0, quarter).len(), 1);
        // Turned by nothing, they're as the box is.
        let level = row(round, pt(40.0, 0.0), 2.0, 0.0);
        assert_eq!(level.len(), 3);
        assert!((level[0].apply(head) - pt(17.0, 0.0)).length() < 1e-9);
        // Never without end, turned either.
        assert_eq!(row(boxed(0.0, 0.0, 0.01, 0.01), pt(900.0, 0.0), 0.0, 1.0).len(), MOST);
    }

    #[test]
    fn a_ring_goes_round_until_the_last_meets_the_first() {
        // A box 10 wide and 6 tall, 30 over the middle of the circle.
        let round = boxed(-5.0, -33.0, 10.0, 6.0);
        let center = pt(0.0, 0.0);
        let ring_of = |count, turned| ring(round, center, count, 0.0, turned);

        // As many as are asked for, the box counted: evenly round, each
        // as far from the middle, the way a clock's hands go.
        let six = ring_of(Some(6), true);
        assert_eq!(six.len(), 5);
        for (at, by) in six.iter().enumerate() {
            let middle = by.apply(round.center());
            assert!((middle.length() - 30.0).abs() < 1e-9);
            let turn = (at + 1) as f64 * std::f64::consts::TAU / 6.0;
            assert!((middle - pt(0.0, -30.0).rotated(turn)).length() < 1e-9);
        }
        assert!(six[0].apply(round.center()).x > 0.0);
        // Turned as it goes, what faced the middle still does: its
        // foot's middle is nearer the circle's than its head's.
        let (foot, head) = (pt(0.0, -27.0), pt(0.0, -33.0));
        for by in &six {
            assert!(by.apply(foot).length() < by.apply(head).length() - 5.9);
        }
        // Upright, it's as it was, moved.
        for by in ring_of(Some(6), false) {
            let copy = taken(round, by);
            assert!((copy.width() - 10.0).abs() < 1e-9 && (copy.height() - 6.0).abs() < 1e-9);
        }

        // With none said, as many as go round with none over another;
        // one more would be.
        for turned in [true, false] {
            let fit = ring_of(None, turned);
            let standing = fit.len() + 1;
            assert!((10..=18).contains(&standing), "{standing}");
            let clear = |copies: &[Transform]| {
                let all: Vec<Transform> = std::iter::once(Transform::IDENTITY)
                    .chain(copies.iter().copied())
                    .collect();
                (0..all.len()).all(|at| {
                    let (a, b) = (all[at], all[(at + 1) % all.len()]);
                    if turned {
                        // (No corner of the one is inside the other.)
                        let back = b.inverse().expect("a turn");
                        let corners = [
                            round.min,
                            pt(round.max.x, round.min.y),
                            round.max,
                            pt(round.min.x, round.max.y),
                        ];
                        corners.iter().all(|corner| {
                            let seen = back.apply(a.apply(*corner));
                            !round.inflated(-1e-6).contains(seen)
                        })
                    } else {
                        let (a, b) = (taken(round, a), taken(round, b));
                        (a.center().x - b.center().x).abs() >= 10.0 - 1e-6
                            || (a.center().y - b.center().y).abs() >= 6.0 - 1e-6
                    }
                })
            };
            assert!(clear(&fit), "{turned}");
            assert!(!clear(&ring_of(Some(standing + 1), turned)), "{turned}");
        }
        // The further apart they're to be, the fewer.
        assert!(ring(round, center, None, 4.0, true).len() < ring_of(None, true).len());

        // A circle too small for a second, and one of no size.
        assert!(ring(round, pt(0.0, -29.0), None, 0.0, true).is_empty());
        assert!(ring(round, round.center(), Some(8), 0.0, true).is_empty());
        // (Just room for one across from it.)
        assert_eq!(ring(round, pt(0.0, -26.5), None, 0.0, true).len(), 1);
        assert_eq!(ring(round, center, Some(1), 0.0, true).len(), 0);
    }

    #[test]
    fn a_kaleidoscopes_copies_go_round_each_the_reflection_of_the_one_before() {
        // A box 10 wide and 6 tall, 30 over the middle of the circle.
        let round = boxed(-5.0, -33.0, 10.0, 6.0);
        let center = pt(0.0, 0.0);
        let six = kaleidoscope(round, center, Some(6), 0.0);
        assert_eq!(six.len(), 5);
        let turn = std::f64::consts::TAU / 6.0;
        let (foot, head) = (pt(0.0, -27.0), pt(0.0, -33.0));
        for (at, by) in six.iter().enumerate() {
            // Evenly round, the way a clock's hands go, what faced the
            // middle still facing it.
            let stands = turn * (at + 1) as f64;
            assert!(
                (by.apply(round.center()) - pt(0.0, -30.0).rotated(stands)).length() < 1e-9,
                "{at}"
            );
            assert!(by.apply(foot).length() < by.apply(head).length() - 5.9);
            // Every other one is turned over, the rest turned alone.
            assert_eq!(by.determinant() < 0.0, at % 2 == 0, "{at}");
            assert!((by.determinant().abs() - 1.0).abs() < 1e-9);
        }
        // Each turned over is the reflection of the box about the line
        // half way to it: a place on that line stays where it is, and
        // the box's side toward the line is the copy's side toward it.
        let on_line = pt(0.0, -30.0).rotated(turn / 2.0);
        assert!((six[0].apply(on_line) - on_line).length() < 1e-9);
        let (near, far) = (pt(5.0, -30.0), pt(-5.0, -30.0));
        assert!((six[0].apply(near) - on_line).length() < (six[0].apply(far) - on_line).length() - 5.0);
        // And of the one after it, about the line half way between them.
        let between = pt(0.0, -30.0).rotated(turn * 1.5);
        let over = six[0].inverse().unwrap().then(six[1]);
        assert!(over.determinant() < 0.0 && (over.apply(between) - between).length() < 1e-9);

        // They go in pairs: an odd number asked for is one less; two is
        // the box and its reflection across the middle.
        assert_eq!(kaleidoscope(round, center, Some(7), 0.0).len(), 5);
        let two = kaleidoscope(round, center, Some(2), 0.0);
        assert_eq!(two.len(), 1);
        assert!((two[0].apply(pt(5.0, -33.0)) - pt(5.0, 33.0)).length() < 1e-9);
        assert!(kaleidoscope(round, center, Some(1), 0.0).is_empty());
        // With none said, as many as a ring of them turned has, or one
        // less: an even number.
        let fit = kaleidoscope(round, center, None, 0.0).len() + 1;
        let ringed = ring(round, center, None, 0.0, true).len() + 1;
        assert!(
            fit.is_multiple_of(2) && (fit == ringed || fit + 1 == ringed),
            "{fit} of {ringed}"
        );
        // A circle of no size has none.
        assert!(kaleidoscope(round, round.center(), Some(8), 0.0).is_empty());
    }

    #[test]
    fn whats_reflected_is_turned_over_as_far_from_the_line_as_it_is() {
        let round = boxed(2.0, 3.0, 10.0, 6.0);
        // Across: at its right, 4 from it, what was its right side
        // toward it.
        let across = mirrored(round, Mirror::Across, 4.0);
        assert_eq!(across.len(), 1);
        let copy = taken(round, across[0]);
        assert!((copy.min.x - 16.0).abs() < 1e-9 && (copy.min.y - 3.0).abs() < 1e-9);
        assert!((across[0].apply(pt(12.0, 3.0)) - pt(16.0, 3.0)).length() < 1e-9);
        // Down: under it.
        let down = mirrored(round, Mirror::Down, 4.0);
        let copy = taken(round, down[0]);
        assert!((copy.min.y - 13.0).abs() < 1e-9 && (copy.min.x - 2.0).abs() < 1e-9);
        assert!((down[0].apply(pt(2.0, 9.0)) - pt(2.0, 13.0)).length() < 1e-9);
        // Both: beside it, across from it, under it; the four about
        // one middle.
        let both = mirrored(round, Mirror::Both, 4.0);
        assert_eq!(both.len(), 3);
        let all = (both.iter()).fold(round, |all, by| all.union(taken(round, *by)));
        assert!((all.center() - pt(14.0, 11.0)).length() < 1e-9);
        assert!((taken(round, both[1]).min - pt(16.0, 13.0)).length() < 1e-9);
        // With nothing between, they touch.
        let touching = taken(round, mirrored(round, Mirror::Across, 0.0)[0]);
        assert!((touching.min.x - round.max.x).abs() < 1e-9);

        // What was reflected is known for it, with how far apart: also
        // once it's all been moved; not once a reflection is turned,
        // or moved by itself off the line.
        for way in [Mirror::Across, Mirror::Down, Mirror::Both] {
            for apart in [0.0, 4.0, 12.5] {
                let steps = mirrored(round, way, apart);
                let (found, far) = reflection(round, &steps).unwrap();
                assert!(found == way && (far - apart).abs() < 1e-9, "{way:?} {apart}");
                let moved = Transform::translate(pt(7.0, -3.0));
                let there: Vec<Transform> = (steps.iter())
                    .map(|step| moved.inverse().unwrap().then(*step).then(moved))
                    .collect();
                let (found, far) = reflection(taken(round, moved), &there).unwrap();
                assert!(found == way && (far - apart).abs() < 1e-9, "{way:?} {apart} moved");
            }
        }
        let across = mirrored(round, Mirror::Across, 4.0)[0];
        assert!(reflection(round, &[]).is_none());
        assert!(reflection(round, &[across.then(Transform::rotate(0.3))]).is_none());
        assert!(reflection(round, &[across.then(Transform::translate(pt(0.0, 2.0)))]).is_none());
        assert!(reflection(round, &[Transform::translate(pt(20.0, 0.0))]).is_none());
        assert!(reflection(round, &[across, across]).is_none());
        assert!(reflection(round, &mirrored(round, Mirror::Both, 4.0)[..2]).is_none());
    }
}
