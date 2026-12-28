//! Yarn laid over what a shape encloses: round and round following its
//! outline, or back and forth in straight rows, in as few lines as it
//! can be, every one of them inside the shape, with a line down the
//! middle of what's too narrow for rows.

use broidy_engine::geom::{Area, FillRule, Point, polyline, pt};
use broidy_engine::model::{YarnCorner, YarnRows};
use broidy_engine::stitch::couching::{self, Laid, Laying, laid};
use std::time::Instant;

/// The triangles' width everything here is laid for: rows that far apart.
const WIDTH: f64 = 1.8;

fn area(rings: &[Vec<Point>]) -> Area {
    Area::from_rings(rings, FillRule::EvenOdd)
}

fn ring(corners: &[(f64, f64)]) -> Vec<Point> {
    corners.iter().map(|&(x, y)| pt(x, y)).collect()
}

fn rect(x: f64, y: f64, wide: f64, high: f64) -> Vec<Point> {
    ring(&[(x, y), (x + wide, y), (x + wide, y + high), (x, y + high)])
}

fn square(side: f64) -> Area {
    area(&[rect(0.0, 0.0, side, side)])
}

fn round(radius: f64, sides: usize) -> Vec<Point> {
    (0..sides)
        .map(|k| Point::from_angle(std::f64::consts::TAU * k as f64 / sides as f64) * radius)
        .collect()
}

fn letter_m() -> Area {
    area(&[ring(&[
        (0.0, 60.0),
        (0.0, 0.0),
        (15.0, 0.0),
        (25.0, 30.0),
        (35.0, 0.0),
        (50.0, 0.0),
        (50.0, 60.0),
        (38.0, 60.0),
        (38.0, 25.0),
        (29.0, 52.0),
        (21.0, 52.0),
        (12.0, 25.0),
        (12.0, 60.0),
    ])])
}

fn font_m() -> Area {
    area(&[ring(&[
        (0.0, 40.0),
        (0.0, 0.0),
        (9.0, 0.0),
        (19.3, 29.0),
        (29.6, 0.0),
        (38.6, 0.0),
        (38.6, 40.0),
        (31.0, 40.0),
        (31.0, 12.0),
        (23.0, 40.0),
        (15.6, 40.0),
        (7.6, 12.0),
        (7.6, 40.0),
    ])])
}

fn spiral(center: bool, back: bool) -> Laying {
    Laying {
        rows: YarnRows::Spiral,
        center,
        back,
        ..Laying::default()
    }
}

fn zigzag(corner: Option<YarnCorner>, back: bool) -> Laying {
    Laying {
        rows: YarnRows::Zigzag,
        corner,
        back,
        ..Laying::default()
    }
}

const CORNERS: [YarnCorner; 4] = [
    YarnCorner::TopLeft,
    YarnCorner::TopRight,
    YarnCorner::BottomLeft,
    YarnCorner::BottomRight,
];

fn yarn(lines: &[Vec<Point>]) -> f64 {
    lines.iter().map(|line| polyline::length(line)).sum()
}

/// Every stretch of a line is inside `area`, looked at every 0.45 mm.
/// (By a hair's margin: a row's end is on the line half a row inside
/// the edge, to the last digit.)
fn stays_inside(area: &Area, line: &[Point]) -> Result<(), Point> {
    let roomy = area.offset(0.02);
    for step in line.windows(2) {
        let parts = (step[0].distance(step[1]) / 0.45).ceil().max(1.0) as usize;
        for k in 0..=parts {
            let at = step[0].lerp(step[1], k as f64 / parts as f64);
            if !roomy.contains(at) {
                return Err(at);
            }
        }
    }
    Ok(())
}

/// How far `at` is from the nearest yarn.
fn from_yarn(laid: &Laid, at: Point) -> f64 {
    (laid.lines.iter())
        .filter_map(|line| polyline::nearest(line, at))
        .map(|near| near.distance)
        .fold(f64::INFINITY, f64::min)
}

/// Where a line of yarn crosses the upright line at `x`, between two
/// heights: the heights it crosses at, in order.
fn crossings(lines: &[Vec<Point>], x: f64, from: f64, to: f64) -> Vec<f64> {
    let mut found: Vec<f64> = Vec::new();
    for line in lines {
        for step in line.windows(2) {
            if (step[0].x > x) != (step[1].x > x) {
                let y = step[0].y + (x - step[0].x) / (step[1].x - step[0].x) * (step[1].y - step[0].y);
                if y > from && y < to {
                    found.push(y);
                }
            }
        }
    }
    found.sort_by(f64::total_cmp);
    found
}

#[test]
fn a_square_is_one_line_of_yarn_round_and_round_inward_from_its_edge() {
    let laid = laid(&square(20.0), WIDTH, &spiral(false, false));
    assert_eq!((laid.lines.len(), laid.bare), (1, 0));
    let line = &laid.lines[0];
    // The outer row half a row inside the edge, and nothing past it.
    for p in line {
        assert!(p.x > 0.89 && p.x < 19.11 && p.y > 0.89 && p.y < 19.11, "{p:?}");
    }
    let outer = line.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
    assert!((outer - 0.9).abs() < 0.02, "{outer}");
    // Some five times round, to the middle, with no step across it.
    assert!(yarn(&laid.lines) > 200.0, "{}", yarn(&laid.lines));
    assert!(line.last().unwrap().distance(pt(10.0, 10.0)) < 4.0);
    assert!(line[0].distance(pt(10.0, 10.0)) > 7.0);
    assert!(line.windows(2).all(|w| w[0].distance(w[1]) < 20.0));
    assert_eq!(stays_inside(&square(20.0), line), Ok(()));
}

#[test]
fn the_rings_of_a_wide_shape_are_a_row_apart_and_the_first_half_a_row_in() {
    let laid = laid(&square(40.0), WIDTH, &spiral(false, false));
    assert_eq!(laid.lines.len(), 1);
    // Across its left half, level with its middle but clear of where
    // the yarn steps from a ring to the next: a crossing every 1.8 mm
    // from 0.9 mm in.
    let mut seen = 0;
    for across in [12.0, 20.0, 28.0] {
        let mut rows: Vec<f64> = Vec::new();
        for line in &laid.lines {
            for step in line.windows(2) {
                if (step[0].y > across) != (step[1].y > across) {
                    let x = step[0].x + (across - step[0].y) / (step[1].y - step[0].y) * (step[1].x - step[0].x);
                    if x < 9.5 {
                        rows.push(x);
                    }
                }
            }
        }
        rows.sort_by(f64::total_cmp);
        // (Where the yarn steps in, a ring is crossed twice or not at
        // all: only a clean count is held to the measure.)
        if rows.len() != 5 {
            continue;
        }
        seen += 1;
        for (k, x) in rows.iter().enumerate() {
            let due = 0.9 + 1.8 * k as f64;
            assert!((x - due).abs() < 0.3, "{rows:?}");
        }
    }
    assert!(seen >= 2, "{seen}");
}

#[test]
fn in_a_stroke_the_inner_rings_close_up_so_its_two_sides_meet_a_row_apart() {
    // A bar 6 mm wide: 3 mm to its middle, and rings 1.8 mm apart
    // would leave the two sides of the second ring 2.4 mm apart with
    // bare cloth between. Two rings a side, the second 1.4 mm in from
    // the first, and its two sides 1.4 mm apart.
    let bar = area(&[rect(0.0, 0.0, 40.0, 6.0)]);
    let laid = laid(&bar, WIDTH, &spiral(false, false));
    assert_eq!((laid.lines.len(), laid.bare), (1, 0));
    let mut seen = 0;
    for x in [14.0, 20.0, 26.0] {
        let rows = crossings(&laid.lines, x, 0.0, 6.0);
        if rows.len() != 4 {
            continue;
        }
        seen += 1;
        for (y, due) in rows.iter().zip([0.9, 2.3, 3.7, 5.1]) {
            assert!((y - due).abs() < 0.3, "{rows:?}");
        }
    }
    assert!(seen >= 2, "{seen}");
    // A bar hardly wider than a row has the one ring and no second.
    let thin = area(&[rect(0.0, 0.0, 40.0, 1.85 * 1.04)]);
    let one = couching::laid(&thin, WIDTH, &spiral(false, false));
    assert_eq!(one.lines.len(), 1);
    assert_eq!(crossings(&one.lines, 20.0, 0.0, 2.0).len(), 2);
}

#[test]
fn a_ring_is_laid_round_its_hole_and_nowhere_else() {
    let shape = area(&[round(20.0, 96), round(8.0, 64)]);
    let laid = laid(&shape, WIDTH, &spiral(false, false));
    assert!(!laid.lines.is_empty() && laid.bare == 0);
    assert_eq!(laid.lines.len(), 1);
    for p in laid.lines.iter().flatten() {
        let far = p.length();
        assert!(far > 8.0 && far < 20.0, "{far}");
    }
    assert!(yarn(&laid.lines) > 500.0);
}

/// How many times a line of yarn goes across itself.
fn crossed(line: &[Point]) -> usize {
    let side = |a: Point, b: Point, p: Point| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
    let mut times = 0;
    for one in 0..line.len().saturating_sub(1) {
        for other in one + 2..line.len() - 1 {
            let (a, b, c, d) = (line[one], line[one + 1], line[other], line[other + 1]);
            if side(a, b, c) * side(a, b, d) < -1e-12 && side(c, d, a) * side(c, d, b) < -1e-12 {
                times += 1;
            }
        }
    }
    times
}

#[test]
fn the_rings_round_a_hole_are_stepped_to_from_the_ring_beside_them_and_no_yarn_is_laid_across_a_row() {
    // A band 8 mm wide round a hole: two rings inside its outer edge
    // and two round the hole, each stepped to from the one beside it.
    let band = area(&[round(13.0, 72), round(5.0, 72)]);
    // A square with two holes, and one with a hole off its middle.
    let two = area(&[
        rect(0.0, 0.0, 50.0, 30.0),
        rect(9.0, 10.0, 10.0, 10.0),
        rect(31.0, 10.0, 10.0, 10.0),
    ]);
    let off = area(&[rect(0.0, 0.0, 40.0, 40.0), rect(6.0, 6.0, 8.0, 8.0)]);
    for (name, shape) in [("band", &band), ("two holes", &two), ("a hole off the middle", &off)] {
        for how in [spiral(false, false), spiral(true, false), spiral(false, true)] {
            let laid = laid(shape, WIDTH, &how);
            assert_eq!(laid.lines.len(), 1, "{name}");
            // (Ending where it began, the short steps from ring to ring
            // meet at the one place, and one may go over another there:
            // never the yarn across a row.)
            let most = if how.back { 2 } else { 0 };
            assert!(crossed(&laid.lines[0]) <= most, "{name} {how:?}");
            assert_eq!(stays_inside(shape, &laid.lines[0]), Ok(()), "{name}");
        }
    }
    // (As much yarn as its rings are long: four round the band.)
    let rings: f64 = [12.1, 10.3, 7.7, 5.9]
        .iter()
        .map(|radius| std::f64::consts::TAU * radius)
        .sum();
    let long = yarn(&laid(&band, WIDTH, &spiral(false, false)).lines);
    assert!((long - rings).abs() < 0.12 * rings, "{long} {rings}");
}

#[test]
fn a_spiral_from_the_center_is_the_same_yarn_the_other_way() {
    let inward = laid(&square(20.0), WIDTH, &spiral(false, false));
    let outward = laid(&square(20.0), WIDTH, &spiral(true, false));
    assert_eq!(outward.lines.len(), 1);
    let line = &outward.lines[0];
    assert!(line[0].distance(pt(10.0, 10.0)) < 4.0);
    assert!(line.last().unwrap().distance(pt(10.0, 10.0)) > 7.0);
    let mut back = inward.lines[0].clone();
    back.reverse();
    assert_eq!(*line, back);
}

#[test]
fn a_spiral_that_ends_at_its_start_closes_on_the_point_it_began_at() {
    for center in [false, true] {
        let laid = laid(&square(20.0), WIDTH, &spiral(center, true));
        assert_eq!((laid.lines.len(), laid.bare), (1, 0), "{center}");
        let line = &laid.lines[0];
        assert_eq!(line[0], *line.last().unwrap(), "{center}");
        let from_middle = line[0].distance(pt(10.0, 10.0));
        if center {
            assert!(from_middle < 4.0, "{from_middle}");
        } else {
            assert!(from_middle > 7.0, "{from_middle}");
        }
        assert!(line.windows(2).all(|w| w[0].distance(w[1]) < 20.0));
        assert!(yarn(&laid.lines) > 200.0);
        assert_eq!(stays_inside(&square(20.0), line), Ok(()));
    }
}

#[test]
fn zigzag_rows_go_back_and_forth_from_the_corner_asked_for() {
    let laid = laid(&square(20.0), WIDTH, &zigzag(Some(YarnCorner::TopLeft), false));
    assert_eq!((laid.lines.len(), laid.bare), (1, 0));
    let line = &laid.lines[0];
    assert!(line[0].x < 2.0 && line[0].y < 2.0, "{:?}", line[0]);
    // Its points are the rows' ends and nothing else: two to a row,
    // each row level, the next one the other way, no more than a
    // triangle's width on.
    assert!(line.len().is_multiple_of(2) && line.len() >= 24, "{}", line.len());
    let rows: Vec<(Point, Point)> = line.chunks(2).map(|row| (row[0], row[1])).collect();
    for (k, (from, to)) in rows.iter().enumerate() {
        assert!((from.y - to.y).abs() < 1e-9, "{k}");
        assert!(from.x > 0.89 && from.x < 19.11 && to.x > 0.89 && to.x < 19.11, "{k}");
        assert!((to.x - from.x).abs() > 18.0, "{k}");
        if k > 0 {
            let before = rows[k - 1];
            assert!((to.x - from.x) * (before.1.x - before.0.x) < 0.0, "{k}");
            let on = from.y - before.0.y;
            assert!(on > 0.0 && on <= 1.8 + 1e-9, "{k}: {on}");
        }
    }
    // Spread evenly: 12 rows over 20 mm, the first and last half a
    // step from its sides.
    assert_eq!(rows.len(), 12);
    assert!((rows[0].0.y - 20.0 / 24.0).abs() < 1e-9 && (rows[11].0.y - (20.0 - 20.0 / 24.0)).abs() < 1e-9);
    // It ends at the far side from its first row.
    assert!(line.last().unwrap().y > 18.0);

    let other = couching::laid(&square(20.0), WIDTH, &zigzag(Some(YarnCorner::BottomRight), false));
    assert!(other.lines[0][0].x > 18.0 && other.lines[0][0].y > 18.0);
    let other = couching::laid(&square(20.0), WIDTH, &zigzag(Some(YarnCorner::TopRight), false));
    assert!(other.lines[0][0].x > 18.0 && other.lines[0][0].y < 2.0);
    let other = couching::laid(&square(20.0), WIDTH, &zigzag(Some(YarnCorner::BottomLeft), false));
    assert!(other.lines[0][0].x < 2.0 && other.lines[0][0].y > 18.0);
}

#[test]
fn zigzag_rows_that_end_at_their_start_go_every_other_row_out_and_the_rest_back() {
    for corner in CORNERS {
        let laid = laid(&square(20.0), WIDTH, &zigzag(Some(corner), true));
        assert_eq!((laid.lines.len(), laid.bare), (1, 0), "{corner:?}");
        let line = &laid.lines[0];
        assert_eq!(line[0], *line.last().unwrap(), "{corner:?}");
        assert_eq!(stays_inside(&square(20.0), line), Ok(()), "{corner:?}");
        // An even number of rows, so the last ends on the side the
        // first began: 12 of them, every one laid once.
        let mut heights: Vec<f64> = (line.windows(2))
            .filter(|w| (w[0].y - w[1].y).abs() < 1e-9 && (w[0].x - w[1].x).abs() > 18.0)
            .map(|w| w[0].y)
            .collect();
        heights.sort_by(f64::total_cmp);
        heights.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        assert_eq!(heights.len(), 12, "{corner:?}");
    }
    // A square 19 mm high would have 11 rows: 12, to come back.
    let odd = area(&[rect(0.0, 0.0, 20.0, 19.0)]);
    let there = laid(&odd, WIDTH, &zigzag(Some(YarnCorner::TopLeft), false));
    let back = laid(&odd, WIDTH, &zigzag(Some(YarnCorner::TopLeft), true));
    assert_eq!(there.lines[0].len(), 22);
    assert_eq!(back.lines[0][0], *back.lines[0].last().unwrap());
    assert!(back.lines[0].iter().any(|p| (p.y - 19.0 / 24.0).abs() < 1e-9));
}

#[test]
fn zigzag_rows_run_at_the_angle_and_the_corners_turn_with_them() {
    let how = Laying {
        angle: 90f64.to_radians(),
        ..zigzag(Some(YarnCorner::TopLeft), false)
    };
    let laid = laid(&square(20.0), WIDTH, &how);
    assert_eq!(laid.lines.len(), 1);
    let line = &laid.lines[0];
    assert!((line[0].x - line[1].x).abs() < 1e-6, "{:?} {:?}", line[0], line[1]);
    assert!((line[0].y - line[1].y).abs() > 15.0);
    // At a slant, every row is at the slant.
    let how = Laying {
        angle: 30f64.to_radians(),
        ..zigzag(None, false)
    };
    let slanted = couching::laid(&square(20.0), WIDTH, &how);
    assert_eq!(slanted.lines.len(), 1);
    let long: Vec<f64> = (slanted.lines[0].windows(2))
        .filter(|w| w[0].distance(w[1]) > 4.0)
        .map(|w| (w[1] - w[0]).angle().to_degrees().rem_euclid(180.0))
        .collect();
    assert!(long.len() >= 10);
    assert!(long.iter().all(|angle| (angle - 30.0).abs() < 1e-6), "{long:?}");
    assert_eq!(stays_inside(&square(20.0), &slanted.lines[0]), Ok(()));
}

#[test]
fn a_letter_m_is_one_line_of_yarn_inside_it_however_its_laid() {
    let ways: [(&str, Laying); 7] = [
        (
            "zigzag from the bottom left",
            zigzag(Some(YarnCorner::BottomLeft), false),
        ),
        ("zigzag from where it's least", zigzag(None, false)),
        (
            "zigzag from the bottom left and back",
            zigzag(Some(YarnCorner::BottomLeft), true),
        ),
        ("a spiral from the edge", spiral(false, false)),
        ("a spiral from the center", spiral(true, false)),
        ("a spiral from the edge and back", spiral(false, true)),
        ("a spiral from the center and back", spiral(true, true)),
    ];
    for (name, letter) in [("a wide M", letter_m()), ("a font's M", font_m())] {
        for (way, how) in &ways {
            let laid = laid(&letter, WIDTH, how);
            assert_eq!(laid.lines.len(), 1, "{name}, {way}");
            assert_eq!(laid.bare, 0, "{name}, {way}");
            let line = &laid.lines[0];
            assert_eq!(stays_inside(&letter, line), Ok(()), "{name}, {way}");
            if how.back {
                assert_eq!(line[0], *line.last().unwrap(), "{name}, {way}");
            }
            // And it's filled: no place in it far from yarn.
            let bounds = letter.bounds();
            let inner = letter.offset(-1.0);
            let mut y = bounds.min.y + 0.5;
            while y < bounds.max.y {
                let mut x = bounds.min.x + 0.5;
                while x < bounds.max.x {
                    if inner.contains(pt(x, y)) {
                        let far = from_yarn(&laid, pt(x, y));
                        assert!(far < 2.2, "{name}, {way}: bare at {x}, {y} ({far})");
                    }
                    x += 1.0;
                }
                y += 1.0;
            }
        }
    }
}

#[test]
fn the_same_shape_is_laid_the_same_every_time() {
    let first = laid(&letter_m(), WIDTH, &spiral(false, false));
    assert_eq!(first.lines.len(), 1);
    for _ in 0..8 {
        assert_eq!(laid(&letter_m(), WIDTH, &spiral(false, false)), first);
    }
    let rows = laid(&letter_m(), WIDTH, &zigzag(None, false));
    for _ in 0..3 {
        assert_eq!(laid(&letter_m(), WIDTH, &zigzag(None, false)), rows);
    }
}

#[test]
fn every_island_is_a_line_of_its_own_and_no_way_is_looked_for_between_them() {
    let squares: Vec<Vec<Point>> = (0..64)
        .map(|k| rect(8.0 * (k % 8) as f64, 8.0 * (k / 8) as f64, 5.0, 5.0))
        .collect();
    let shape = area(&squares);
    for back in [false, true] {
        let began = Instant::now();
        let laid = laid(&shape, WIDTH, &zigzag(None, back));
        let took = began.elapsed().as_secs_f64();
        assert!(took < 5.0, "{took} s");
        assert_eq!((laid.lines.len(), laid.bare), (64, 0), "{back}");
        let mut homes: Vec<usize> = Vec::new();
        for line in &laid.lines {
            let home = squares
                .iter()
                .position(|square| area(std::slice::from_ref(square)).contains(line[0]))
                .expect("a square it's in");
            let own = area(&squares[home..=home]);
            assert_eq!(stays_inside(&own, line), Ok(()));
            if back {
                assert_eq!(line[0], *line.last().unwrap());
            }
            homes.push(home);
        }
        homes.sort_unstable();
        homes.dedup();
        assert_eq!(homes.len(), 64);
    }
    // Round and round, too: an island a line.
    let two = area(&[rect(0.0, 0.0, 12.0, 12.0), rect(30.0, 0.0, 12.0, 12.0)]);
    let round = laid(&two, WIDTH, &spiral(false, false));
    assert_eq!((round.lines.len(), round.bare), (2, 0));
    let closed = laid(&two, WIDTH, &spiral(false, true));
    assert_eq!(closed.lines.len(), 2);
    assert!(closed.lines.iter().all(|line| line[0] == *line.last().unwrap()));
}

#[test]
fn rows_round_many_holes_are_laid_soon_and_round_one_hole_in_one_line() {
    let mut rings = vec![rect(0.0, 0.0, 100.0, 100.0)];
    for k in 0..20 {
        rings.push(rect(8.0 + 19.0 * (k % 5) as f64, 8.0 + 23.0 * (k / 5) as f64, 9.0, 9.0));
    }
    let holed = area(&rings);
    let began = Instant::now();
    let laid_holed = laid(&holed, WIDTH, &zigzag(None, false));
    let took = began.elapsed().as_secs_f64();
    assert!(took < 5.0, "{took} s");
    assert!(!laid_holed.lines.is_empty());
    for line in &laid_holed.lines {
        assert_eq!(stays_inside(&holed, line), Ok(()));
    }

    let one = area(&[rect(0.0, 0.0, 50.0, 50.0), rect(20.0, 20.0, 10.0, 10.0)]);
    for how in [
        zigzag(None, false),
        zigzag(Some(YarnCorner::TopLeft), false),
        zigzag(None, true),
    ] {
        let laid = laid(&one, WIDTH, &how);
        assert_eq!((laid.lines.len(), laid.bare), (1, 0), "{how:?}");
        assert_eq!(stays_inside(&one, &laid.lines[0]), Ok(()), "{how:?}");
    }
    // And round and round it: the hole's rings on the way, one line.
    let round = laid(&one, WIDTH, &spiral(false, false));
    assert_eq!((round.lines.len(), round.bare), (1, 0));
    assert_eq!(stays_inside(&one, &round.lines[0]), Ok(()));
}

#[test]
fn zigzag_rows_follow_a_line_laid_along_a_band() {
    // Half a ring, 20 to 30 mm from its middle, and a line along it at 25.
    let arc = |radius: f64, back: bool| -> Vec<Point> {
        let mut points: Vec<Point> = (0..=90)
            .map(|k| Point::from_angle(std::f64::consts::PI * (1.0 + k as f64 / 90.0)) * radius)
            .collect();
        if back {
            points.reverse();
        }
        points
    };
    let mut outline = arc(30.0, false);
    outline.extend(arc(20.0, true));
    let band = area(&[outline]);
    let how = Laying {
        guide: Some(arc(25.0, false)),
        ..zigzag(None, false)
    };
    let laid = laid(&band, WIDTH, &how);
    assert_eq!((laid.lines.len(), laid.bare), (1, 0));
    let line = &laid.lines[0];
    for p in line {
        let far = p.length();
        assert!(far > 19.8 && far < 30.2 && p.y < 0.2, "{p:?}");
    }
    // Most of it runs round the band, not across it.
    let (mut round, mut all) = (0.0, 0.0);
    for step in line.windows(2) {
        let way = step[1] - step[0];
        let middle = step[0].lerp(step[1], 0.5);
        let out = middle * (1.0 / middle.length().max(1e-9));
        let across = (way.x * out.x + way.y * out.y).abs();
        all += way.length();
        if across < 0.5 * way.length() {
            round += way.length();
        }
    }
    assert!(round > 0.85 * all, "{round} of {all}");
    // With no line, its rows are straight.
    let straight = couching::laid(&band, WIDTH, &zigzag(None, false));
    assert!(
        (straight.lines.iter().flatten()).all(|p| p.length() > 19.8 && p.length() < 30.2),
        "{straight:?}"
    );
    // Round and round takes no line.
    let how = Laying {
        guide: Some(arc(25.0, false)),
        ..spiral(false, false)
    };
    assert_eq!(
        couching::laid(&band, WIDTH, &how),
        couching::laid(&band, WIDTH, &spiral(false, false))
    );
}

#[test]
fn a_bar_too_narrow_for_rows_has_a_line_of_yarn_down_its_middle() {
    for how in [spiral(false, false), zigzag(None, false)] {
        for (long, wide) in [(30.0, 1.5), (14.0, 2.0), (14.0, 0.8)] {
            let bar = area(&[rect(0.0, 0.0, long, wide)]);
            let laid = laid(&bar, WIDTH, &how);
            assert_eq!((laid.lines.len(), laid.bare), (1, 0), "{long} by {wide}, {how:?}");
            let line = &laid.lines[0];
            assert!(line.iter().all(|p| (p.y - wide / 2.0).abs() < 0.95), "{long} by {wide}");
            for end in [pt(0.0, wide / 2.0), pt(long, wide / 2.0)] {
                assert!(
                    from_yarn(&laid, end) < 1.2,
                    "{long} by {wide}: {}",
                    from_yarn(&laid, end)
                );
            }
        }
    }
}

#[test]
fn an_arm_too_narrow_for_rows_has_a_line_of_its_own_and_a_corner_has_none() {
    // A block, and an arm 1.2 mm wide out of the middle of its right side.
    let shape = area(&[ring(&[
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 4.4),
        (30.0, 4.4),
        (30.0, 5.6),
        (10.0, 5.6),
        (10.0, 10.0),
        (0.0, 10.0),
    ])]);
    for how in [spiral(false, false), zigzag(None, false)] {
        let laid = laid(&shape, WIDTH, &how);
        assert_eq!((laid.lines.len(), laid.bare), (2, 0), "{how:?}");
        assert!(from_yarn(&laid, pt(30.0, 5.0)) < 1.2, "{how:?}");
        for line in &laid.lines {
            assert_eq!(stays_inside(&shape, line), Ok(()), "{how:?}");
        }
        // The rows first, the arm's line after them.
        assert!(laid.lines[0].iter().all(|p| p.x < 10.0), "{how:?}");
        assert!(laid.lines[1].iter().all(|p| p.x > 8.0), "{how:?}");
        // A square's corners are no arms.
        let plain = couching::laid(&square(20.0), WIDTH, &how);
        assert_eq!((plain.lines.len(), plain.bare), (1, 0), "{how:?}");
    }
}

#[test]
fn a_speck_holds_no_yarn_and_thats_said() {
    for how in [spiral(false, false), zigzag(None, false)] {
        let speck = laid(&square(1.0), WIDTH, &how);
        assert!(speck.lines.is_empty(), "{how:?}");
        assert_eq!(speck.bare, 1, "{how:?}");
        // Beside a shape that's filled, it's the one part left out.
        let both = area(&[rect(0.0, 0.0, 20.0, 20.0), rect(30.0, 0.0, 1.0, 1.0)]);
        let laid = laid(&both, WIDTH, &how);
        assert_eq!((laid.lines.len(), laid.bare), (1, 1), "{how:?}");
    }
    assert_eq!(laid(&Area::empty(), WIDTH, &spiral(false, false)), Laid::default());
}

#[test]
fn no_width_of_bar_or_stem_is_left_without_yarn() {
    let ways: [(&str, Laying); 4] = [
        ("a spiral", spiral(false, false)),
        ("level rows", zigzag(None, false)),
        (
            "rows at 45°",
            Laying {
                angle: 45f64.to_radians(),
                ..zigzag(None, false)
            },
        ),
        (
            "upright rows",
            Laying {
                angle: 90f64.to_radians(),
                ..zigzag(None, false)
            },
        ),
    ];
    for tenth in 8..=40 {
        let wide = f64::from(tenth) / 10.0;
        // A bar 30 mm long.
        let bar = area(&[rect(0.0, 0.0, 30.0, wide)]);
        // A T: a bar 30 by 6 across the top, and a stem that wide down
        // to 30 mm from the top.
        let (left, right) = (15.0 - wide / 2.0, 15.0 + wide / 2.0);
        let tee = area(&[ring(&[
            (0.0, 0.0),
            (30.0, 0.0),
            (30.0, 6.0),
            (right, 6.0),
            (right, 30.0),
            (left, 30.0),
            (left, 6.0),
            (0.0, 6.0),
        ])]);
        for (way, how) in &ways {
            let laid_bar = laid(&bar, WIDTH, how);
            assert_eq!(laid_bar.lines.len(), 1, "a bar {wide} wide, {way}");
            assert_eq!(laid_bar.bare, 0, "a bar {wide} wide, {way}");
            for end in [pt(0.0, wide / 2.0), pt(30.0, wide / 2.0)] {
                let far = from_yarn(&laid_bar, end);
                assert!(far < 3.0, "a bar {wide} wide, {way}: {far} from its end");
            }
            let laid_tee = laid(&tee, WIDTH, how);
            assert!(
                (1..=2).contains(&laid_tee.lines.len()),
                "a stem {wide} wide, {way}: {} lines",
                laid_tee.lines.len()
            );
            assert_eq!(laid_tee.bare, 0, "a stem {wide} wide, {way}");
            for (what, at) in [("its foot", pt(15.0, 30.0)), ("its top", pt(15.0, 9.0))] {
                let far = from_yarn(&laid_tee, at);
                assert!(far < 3.0, "a stem {wide} wide, {way}: {far} from {what}");
            }
            for line in &laid_tee.lines {
                assert_eq!(stays_inside(&tee, line), Ok(()), "a stem {wide} wide, {way}");
            }
        }
    }
}

#[test]
fn a_triangle_narrower_than_a_millimetre_has_rows_a_millimetre_apart() {
    // Rows are a triangle's width apart, and never closer than 1 mm.
    let laid = laid(&square(20.0), 0.8, &zigzag(Some(YarnCorner::TopLeft), false));
    let line = &laid.lines[0];
    assert_eq!(line.len(), 40);
    assert!(
        (line[0].x - 0.5).abs() < 1e-9 && (line[0].y - 0.5).abs() < 1e-9,
        "{:?}",
        line[0]
    );
}

// As a design is planned, checked and kept.

mod planned {
    use super::{rect, ring};
    use broidy_engine::checks::{self, Problem, Severity};
    use broidy_engine::geom::{Path, Point, Rect, pt};
    use broidy_engine::io;
    use broidy_engine::model::{
        AsDrawn, Color, CouchingStitch, Design, FillStitch, Object, RowShape, Stitch, YarnCorner, YarnRows,
    };
    use broidy_engine::plan::{self, StitchPlan};

    const RED: Color = Color::rgb(200, 30, 30);
    const BLUE: Color = Color::rgb(30, 60, 200);

    fn filled(how: CouchingStitch) -> Stitch {
        Stitch::Couching(CouchingStitch { fill: true, ..how })
    }

    fn zigzag() -> CouchingStitch {
        CouchingStitch {
            rows: YarnRows::Zigzag,
            ..CouchingStitch::default()
        }
    }

    fn square(x: f64, y: f64, side: f64) -> Path {
        Path::rect(Rect::new(pt(x, y), pt(x + side, y + side)))
    }

    fn outline(points: &[Point]) -> Path {
        Path::polyline(points, true)
    }

    fn design(objects: Vec<Object>) -> Design {
        let mut design = Design::new("t");
        for object in objects {
            design.add(object);
        }
        design
    }

    fn every_point(sewn: &StitchPlan) -> Vec<Point> {
        sewn.runs().flat_map(|run| run.points.iter().copied()).collect()
    }

    #[test]
    fn a_shape_set_to_fill_is_sewn_in_rows_of_yarn_up_to_its_outline_each_line_a_block() {
        for how in [CouchingStitch::default(), zigzag()] {
            let made = design(vec![Object::new(square(0.0, 0.0, 20.0), filled(how.clone()), RED)]);
            let sewn = plan::plan(&made);
            assert_eq!(sewn.blocks.len(), 1, "{how:?}");
            let points = every_point(&sewn);
            // Some 200 mm of yarn and a triangle every 3 mm of it.
            assert!(points.len() > 200, "{}", points.len());
            // The outer row is half a triangle's width in, and the
            // triangles half a width to either side of it: to the
            // outline. (Back and forth, twelve rows are spread over
            // the 20 mm where eleven at 1.8 would leave cloth bare, so
            // the outer ones are a little under half a width in.)
            let (mut least, mut most) = (f64::INFINITY, f64::NEG_INFINITY);
            for p in &points {
                least = least.min(p.x).min(p.y);
                most = most.max(p.x).max(p.y);
            }
            assert!(least > -0.07 && least < 0.3, "{how:?}: {least}");
            assert!(most < 20.07 && most > 19.7, "{how:?}: {most}");
            assert!(sewn.notes.is_empty());
            // Along its outline it's one line round it, as it comes.
            let round = plan::plan(&design(vec![Object::new(
                square(0.0, 0.0, 20.0),
                Stitch::Couching(CouchingStitch { fill: false, ..how }),
                RED,
            )]));
            assert!(every_point(&round).len() < 150);
        }
        // Two shapes apart in one object: two lines of yarn, the
        // machine stopped before the second.
        let mut two = square(0.0, 0.0, 12.0);
        two.subpaths.extend(square(30.0, 0.0, 12.0).subpaths);
        let sewn = plan::plan(&design(vec![Object::new(two, filled(CouchingStitch::default()), RED)]));
        assert_eq!(sewn.blocks.len(), 2);
        assert!(!sewn.blocks[0].stop_before && sewn.blocks[1].stop_before);
    }

    #[test]
    fn many_shapes_apart_in_one_object_are_as_many_blocks() {
        let mut all = Path::default();
        for k in 0..64 {
            all.subpaths
                .extend(square(8.0 * f64::from(k % 8), 8.0 * f64::from(k / 8), 5.0).subpaths);
        }
        let sewn = plan::plan(&design(vec![Object::new(all, filled(zigzag()), RED)]));
        assert_eq!(sewn.blocks.len(), 64);
        assert!(sewn.blocks[1..].iter().all(|block| block.stop_before));
    }

    #[test]
    fn a_shape_filled_with_yarn_ends_where_its_rows_do_whatever_end_its_given() {
        for how in [CouchingStitch::default(), zigzag()] {
            let plain = Object::new(square(0.0, 0.0, 40.0), filled(how.clone()), RED);
            let mut ended = plain.clone();
            ended.end = Some(pt(40.0, 24.0));
            ended.start = Some(pt(0.0, 8.0));
            let (plain, ended) = (plan::plan(&design(vec![plain])), plan::plan(&design(vec![ended])));
            assert_eq!(plain.blocks, ended.blocks, "{how:?}");
        }
    }

    #[test]
    fn a_line_set_to_fill_is_couched_along_itself_all_the_same() {
        let line = Path::polyline(&[pt(0.0, 0.0), pt(30.0, 0.0), pt(30.0, 20.0)], false);
        let along = plan::plan(&design(vec![Object::new(
            line.clone(),
            Stitch::Couching(CouchingStitch::default()),
            RED,
        )]));
        let set = plan::plan(&design(vec![Object::new(line, filled(zigzag()), RED)]));
        assert_eq!(along.blocks, set.blocks);
        assert!(!every_point(&set).is_empty());
    }

    #[test]
    fn the_rows_run_at_the_stitchs_angle_and_follow_its_line() {
        let upright = CouchingStitch {
            angle: 90.0,
            corner: Some(YarnCorner::TopLeft),
            ..zigzag()
        };
        let sewn = plan::plan(&design(vec![Object::new(square(0.0, 0.0, 20.0), filled(upright), RED)]));
        // The tips of its triangles lie along upright rows: far more of
        // its stitches' length runs up and down than across.
        let (mut across, mut down) = (0.0, 0.0);
        for run in sewn.runs() {
            for step in run.points.windows(2) {
                across += (step[1].x - step[0].x).abs();
                down += (step[1].y - step[0].y).abs();
            }
        }
        assert!(down > 1.5 * across, "{down} {across}");
        // Laid along an arc, the rows follow it: set as a fill's are.
        let mut object = Object::new(square(0.0, 0.0, 30.0), filled(zigzag()), RED);
        let level = plan::plan(&design(vec![object.clone()]));
        assert!(object.lay_rows(RowShape::Arc));
        assert_eq!(object.rows_laid(), Some((RowShape::Arc, false)));
        let Stitch::Couching(set) = &object.stitch else {
            panic!("couching")
        };
        assert!(set.guide.is_some());
        let bent = plan::plan(&design(vec![object.clone()]));
        assert_ne!(level.blocks, bent.blocks);
        assert_eq!(bent.blocks.len(), 1);
        // Turned, the angle is the stitch's own.
        assert!(object.turn_rows(40.0));
        let Stitch::Couching(set) = &object.stitch else {
            panic!("couching")
        };
        assert_eq!(set.angle, 40.0);
        // Round and round, or along its outline, it has no rows to turn.
        for stitch in [filled(CouchingStitch::default()), Stitch::Couching(zigzag())] {
            let mut other = Object::new(square(0.0, 0.0, 30.0), stitch, RED);
            assert!(!other.lay_rows(RowShape::Arc) && !other.turn_rows(30.0) && other.rows_laid().is_none());
            assert!(!other.has_rows() && other.aim_line().is_none());
            assert!(!other.drag_aim(2, pt(15.0, 30.0)) && !other.split_aim(pt(15.0, 15.0), 1.0));
        }
        // The line across it that its rows are set by on the cloth is
        // a fill's: straight through its middle at its angle, an end
        // of it turning the rows and its middle bending them.
        let mut aimed = Object::new(square(0.0, 0.0, 30.0), filled(zigzag()), RED);
        let fill = Object::new(square(0.0, 0.0, 30.0), Stitch::Fill(FillStitch::default()), RED);
        assert!(aimed.has_rows() && fill.has_rows());
        assert_eq!(aimed.aim_line(), fill.aim_line());
        let (line, own) = aimed.aim_line().unwrap();
        assert!(!own && line.anchors().len() == 3);
        assert!(aimed.drag_aim(2, pt(15.0, 40.0)));
        let Stitch::Couching(set) = &aimed.stitch else {
            panic!("couching")
        };
        assert!(set.angle.abs() == 90.0 && set.guide.is_none(), "{set:?}");
        assert!(aimed.drag_aim(1, pt(20.0, 15.0)));
        let (bent, own) = aimed.aim_line().unwrap();
        assert!(own && bent.anchors().len() == 3);
        let between = bent.anchors()[0].at.lerp(bent.anchors()[1].at, 0.5);
        let near = bent
            .nearest(between)
            .map(|(place, _, _)| bent.inserted(place).anchors().len());
        assert_eq!(near, Some(4));
        assert!(aimed.split_aim(between, 3.0));
        assert_eq!(aimed.aim_line().unwrap().0.anchors().len(), 4);
        assert_eq!(plan::plan(&design(vec![aimed])).blocks.len(), 1);
    }

    #[test]
    fn yarn_covers_nothing_under_it_and_is_laid_whole_under_what_covers_it() {
        let under = || Object::new(square(0.0, 0.0, 30.0), Stitch::Fill(FillStitch::default()), BLUE);
        let yarn = || Object::new(square(5.0, 5.0, 20.0), filled(CouchingStitch::default()), RED);
        assert!(yarn().covered().is_none());
        // A fill under it is sewn whole.
        let alone = plan::plan(&design(vec![under()]));
        let both = plan::plan(&design(vec![under(), yarn()]));
        assert_eq!(alone.blocks[0], both.blocks[0]);
        // And under a fill it's laid whole: a line of yarn cut where
        // the fill is would be so many more lines, each a stop.
        let alone = plan::plan(&design(vec![yarn()]));
        let over = Object::new(square(10.0, 10.0, 30.0), Stitch::Fill(FillStitch::default()), BLUE);
        let both = plan::plan(&design(vec![yarn(), over]));
        assert_eq!(alone.blocks[0].runs, both.blocks[0].runs);
    }

    #[test]
    fn what_holds_no_yarn_is_said_once_and_as_a_warning_where_nothing_is_sewn() {
        // A speck: nothing sewn, and a warning.
        let speck = design(vec![Object::new(
            square(0.0, 0.0, 1.0),
            filled(CouchingStitch::default()),
            RED,
        )]);
        let sewn = plan::plan(&speck);
        assert!(every_point(&sewn).is_empty());
        let about = |made: &Design, sewn: &StitchPlan| -> Vec<checks::Issue> {
            (checks::check(made, sewn).into_iter())
                .filter(|issue| issue.object.is_some())
                .collect()
        };
        let issues = about(&speck, &sewn);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].problem, Problem::NoRoomForYarn);
        assert_eq!(issues[0].severity, Severity::Warning);
        assert_eq!(issues[0].object, Some(speck.objects[0].id));
        assert_eq!(issues[0].problem.kind(), "no_room_for_yarn");
        // A shape with two specks beside it: the shape is sewn, and
        // it's said once, as worth knowing.
        let mut path = square(0.0, 0.0, 20.0);
        path.subpaths.extend(square(30.0, 0.0, 1.0).subpaths);
        path.subpaths.extend(square(30.0, 10.0, 1.0).subpaths);
        for how in [CouchingStitch::default(), zigzag()] {
            let made = design(vec![Object::new(path.clone(), filled(how), RED)]);
            let sewn = plan::plan(&made);
            assert_eq!(sewn.blocks.len(), 1);
            let issues = about(&made, &sewn);
            assert_eq!(issues.len(), 1, "{issues:?}");
            assert_eq!(
                (issues[0].problem.clone(), issues[0].severity),
                (Problem::NoRoomForYarn, Severity::Note)
            );
        }
        // Along its outline a speck is sewn, and nothing's said.
        let round = design(vec![Object::new(
            square(0.0, 0.0, 1.0),
            Stitch::Couching(CouchingStitch::default()),
            RED,
        )]);
        let sewn = plan::plan(&round);
        assert!(!every_point(&sewn).is_empty());
        assert!(
            checks::check(&round, &sewn)
                .iter()
                .all(|issue| issue.problem != Problem::NoRoomForYarn)
        );
        // Bars and a stem, narrow as they are, hold a line of yarn each.
        let tee = outline(&ring(&[
            (0.0, 0.0),
            (30.0, 0.0),
            (30.0, 6.0),
            (16.0, 6.0),
            (16.0, 30.0),
            (14.0, 30.0),
            (14.0, 6.0),
            (0.0, 6.0),
        ]));
        let made = design(vec![
            Object::new(tee, filled(CouchingStitch::default()), RED),
            Object::new(outline(&rect(40.0, 0.0, 14.0, 0.8)), filled(zigzag()), RED),
        ]);
        let sewn = plan::plan(&made);
        assert!(
            checks::check(&made, &sewn)
                .iter()
                .all(|issue| issue.problem != Problem::NoRoomForYarn)
        );
        let foot = (every_point(&sewn).iter())
            .map(|p| p.distance(pt(15.0, 30.0)))
            .fold(f64::INFINITY, f64::min);
        assert!(foot < 2.0, "{foot}");
    }

    #[test]
    fn a_design_file_keeps_how_the_yarn_is_laid_and_a_drawing_says_it_by_name() {
        let how = CouchingStitch {
            spacing: Some(4.0),
            width: Some(2.5),
            fill: true,
            rows: YarnRows::Zigzag,
            center: true,
            corner: Some(YarnCorner::BottomLeft),
            back: true,
            angle: 30.0,
            guide: None,
        };
        let mut bent = Object::new(square(0.0, 40.0, 30.0), filled(zigzag()), BLUE);
        assert!(bent.lay_rows(RowShape::Wave));
        let mut made = design(vec![
            Object::new(square(0.0, 0.0, 30.0), Stitch::Couching(how.clone()), RED),
            bent,
            Object::new(square(40.0, 0.0, 30.0), filled(CouchingStitch::default()), BLUE),
        ]);
        made.objects[0].name = "patch".into();
        made.objects[2].name = "round".into();
        let kept = io::design_to_svg(&made);
        assert!(
            kept.contains(
                r#"id="patch_couching_a=30_s=4_w=2.5_yarn=fill_rows=zigzag_begin=center_begin=bl_finish=start""#
            ),
            "{kept}"
        );
        assert!(kept.contains(r#"id="round_couching_yarn=fill""#), "{kept}");
        let (read, notes) = io::design_from_svg(kept.as_bytes(), "t", &io::SvgOptions::default()).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        for k in [0, 2] {
            assert_eq!(read.objects[k].stitch, made.objects[k].stitch, "{k}");
        }
        // (A line its rows follow is read as a name says it, to a
        // thousandth of a millimetre, as a fill's is.)
        let (Stitch::Couching(was), Stitch::Couching(is)) = (&made.objects[1].stitch, &read.objects[1].stitch) else {
            panic!("couching")
        };
        let flat = |yarn: &CouchingStitch| yarn.guide.as_ref().unwrap().flatten(0.01)[0].points.clone();
        assert_eq!(flat(was).len(), flat(is).len());
        assert!(flat(was).iter().zip(flat(is)).all(|(a, b)| a.distance(b) < 0.01));
        assert_eq!(
            CouchingStitch {
                guide: None,
                ..was.clone()
            },
            CouchingStitch {
                guide: None,
                ..is.clone()
            }
        );
        let (first, again) = (plan::plan(&made), plan::plan(&read));
        assert_eq!(first.blocks.len(), again.blocks.len());
        assert!(first.stitch_count().abs_diff(again.stitch_count()) <= 4);
        // Only what's set is written.
        let json = serde_json::to_value(&made.objects[2].stitch).unwrap();
        assert_eq!(json, serde_json::json!({ "kind": "couching", "fill": true }));
        let json = serde_json::to_value(&made.objects[0].stitch).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "kind": "couching", "spacing": 4.0, "width": 2.5, "fill": true, "rows": "zigzag",
                "center": true, "corner": "bottom_left", "back": true, "angle": 30.0,
            })
        );
        // A drawing from another program, named for it.
        let drawing = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
        <rect id="patch_couching_a=30_s=4_w=2.5_yarn=fill_rows=zigzag_begin=center_begin=bl_finish=start" x="0" y="0" width="30" height="30" fill="#c81e1e"/>
        <rect id="a_couching_yarn=fill_rows=zigzag_begin=tr" x="40" y="0" width="30" height="30" fill="#1e3cc8"/>
        <rect id="b_couching_yarn=fill_rows=zigzag_begin=center_begin=tl_finish=start_yarn=outline_rows=spiral_begin=edge_begin=auto_finish=opposite" x="40" y="40" width="30" height="30" fill="#1e3cc8"/>
        <rect id="backdrop_couching" x="0" y="40" width="30" height="30" fill="#1e3cc8"/>
    </svg>"##;
        let (drawn, _) = io::design_from_svg(drawing.as_bytes(), "t", &io::SvgOptions::default()).unwrap();
        assert_eq!(drawn.objects[0].stitch, Stitch::Couching(how));
        assert_eq!(
            drawn.objects[1].stitch,
            filled(CouchingStitch {
                corner: Some(YarnCorner::TopRight),
                ..zigzag()
            })
        );
        assert_eq!(drawn.objects[2].stitch, Stitch::Couching(CouchingStitch::default()));
        // (A word of a thing's name that isn't a setting is no setting.)
        assert_eq!(drawn.objects[3].stitch, Stitch::Couching(CouchingStitch::default()));
        assert_eq!(drawn.objects[3].name, "backdrop");
    }

    #[test]
    fn among_the_shapes_yarn_that_fills_is_an_area_and_yarn_along_the_outline_a_line() {
        let fills = Object::new(square(0.0, 0.0, 20.0), filled(zigzag()), RED);
        assert!(matches!(fills.as_drawn(), AsDrawn::Area(area) if (area.area() - 400.0).abs() < 1e-6));
        let round = Object::new(square(0.0, 0.0, 20.0), Stitch::Couching(zigzag()), RED);
        assert!(matches!(round.as_drawn(), AsDrawn::Lines(lines) if lines.len() == 1));
        let line = Object::new(Path::line(pt(0.0, 0.0), pt(20.0, 0.0)), filled(zigzag()), RED);
        assert!(matches!(line.as_drawn(), AsDrawn::Lines(_)));
    }
}
