//! Tartan: stripes of several threads woven across each other, as the
//! cloth is.
//!
//! A tartan is said by its sett: stripes, each a thread and a width.
//! The sett is laid out and then back again, mirrored (the first and
//! last stripes are the turning points and aren't doubled), over and
//! over, both across the area and down it. The stripes one way are sewn
//! in rows half as close as a fill's, and so are the stripes the other
//! way, square to them: where two stripes of different threads cross,
//! each shows through the other, and where a thread crosses itself it's
//! solid.
//!
//! Laid one way only, the stripes are bands across the area and not a
//! check: each is sewn in rows along it as close as a fill's, the rows
//! of the one fill of the whole area at that angle, so the cloth is
//! covered as evenly as by a fill, row after row from one band into the
//! next, each row in the thread of the band it's in.

use super::fill::{FillParams, fill};
use crate::geom::{Area, FillRule, Point, Rect, Transform, pt};

/// The most stripes laid across an area either way.
const MAX_STRIPES: usize = 4000;
/// How many rows a stripe at the area's edge holds at the least to be
/// sewn as a stripe of its own, and how wide it is at the least, mm:
/// where the edge is a corner, a stripe across it is only its tip.
const EDGE_ROWS: f64 = 3.0;
const EDGE_WIDTH: f64 = 1.5;

/// How a tartan is sewn. Millimetres and radians.
#[derive(Clone, Debug, PartialEq)]
pub struct TartanParams {
    /// How far the whole cloth is turned: 0 has its stripes level and
    /// upright.
    pub angle: f64,
    /// Between rows where a thread crosses itself: each way's rows are
    /// twice this apart.
    pub spacing: f64,
    /// The longest stitch along a row.
    pub length: f64,
    /// How far each end of a row is carried past the area's outline.
    pub pull: f64,
    /// The stripes are laid one way only, level once the cloth is
    /// turned: a striped cloth, not a check.
    pub one_way: bool,
    /// The shortest stitch that's sewn, where one way's rows turn (see
    /// [`FillParams::shortest`]): they're as close as a fill's.
    pub shortest: f64,
}

/// A stripe laid across the area: which of the sett's it is, and from
/// where to where it lies.
type Laid = (usize, f64, f64);

/// The order the sett's stripes come in across one whole repeat: out
/// and back, the two ends once each.
pub fn repeat(stripes: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..stripes).collect();
    if stripes > 2 {
        order.extend((1..stripes - 1).rev());
    }
    order
}

/// What one stripe of the sett comes to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Woven {
    /// The lengths of thread that sew it: each can be sewn from either
    /// end.
    pub lengths: Vec<Vec<Point>>,
    /// The cloth it covers: its stripes (both ways, or the one way),
    /// within the area.
    pub cloth: Area,
}

/// Each stripe of the sett, by its place in `widths`.
///
/// The middle of the area is the middle of the sett's first stripe, both
/// ways: the pattern is the same about it left, right, up and down. One
/// way, the stripes are the level ones (once the cloth is turned).
pub fn tartan(area: &Area, widths: &[f64], p: &TartanParams) -> Vec<Woven> {
    let mut sewn: Vec<Woven> = vec![Woven::default(); widths.len()];
    let order = repeat(widths.len());
    let whole: f64 = order.iter().map(|&i| widths[i]).sum();
    if p.spacing <= 0.0 || p.length <= 0.0 || widths.iter().any(|w| w.is_nan() || *w <= 0.0) || whole <= 0.0 {
        return sewn;
    }
    let turn = Transform::rotate(-p.angle);
    let back = Transform::rotate(p.angle);
    let level = area.transformed(turn);
    let bounds = level.bounds();
    if bounds.is_empty() {
        return sewn;
    }
    // Both ways, each way's rows are twice the spacing apart; one way,
    // the spacing apart.
    let apart = if p.one_way { p.spacing } else { p.spacing * 2.0 };
    // The stripes over a stretch from `low` to `high` about `middle`:
    // (stripe, from, to).
    let stripes = |low: f64, high: f64, middle: f64| -> Vec<Laid> {
        let mut out = Vec::new();
        let mut at = middle - widths[0] / 2.0;
        at -= ((at - low) / whole).ceil().max(0.0) * whole;
        'all: loop {
            for &i in &order {
                if at >= high || out.len() >= MAX_STRIPES {
                    break 'all;
                }
                if at + widths[i] > low {
                    out.push((i, at.max(low), (at + widths[i]).min(high)));
                }
                at += widths[i];
            }
        }
        // A stripe the area's edge leaves too thin to hold a few rows is
        // sewn as the one beside it: a sliver, or the tip of a corner,
        // in a thread of its own would be stitches too few to hold, and
        // thread carried along the edge to them.
        let thin = |&(_, from, to): &Laid| to - from < (EDGE_ROWS * apart).max(EDGE_WIDTH);
        if out.len() > 1 && out.first().is_some_and(thin) {
            let (_, from, _) = out.remove(0);
            out[0].1 = from;
        }
        if out.len() > 1 && out.last().is_some_and(thin) {
            let (_, _, to) = out.remove(out.len() - 1);
            let last = out.len() - 1;
            out[last].2 = to;
        }
        out
    };
    let middle = bounds.center();
    let across = stripes(bounds.min.x, bounds.max.x, middle.x);
    let down = stripes(bounds.min.y, bounds.max.y, middle.y);
    // One way, on the rows of a fill of the whole area.
    let rows = FillParams {
        spacing: apart,
        length: p.length,
        pull: p.pull,
        grid: p.one_way.then_some(bounds),
        shortest: if p.one_way { p.shortest } else { 0.0 },
        ..FillParams::default()
    };
    for (stripe, woven) in sewn.iter_mut().enumerate() {
        // The stripes that lie level (their rows run along them), then
        // the upright ones.
        let bands = |all: &[Laid], upright: bool| -> Area {
            let rings: Vec<Vec<Point>> = all
                .iter()
                .filter(|&&(i, from, to)| i == stripe && to - from > 1e-6)
                .map(|&(_, from, to)| {
                    let r = if upright {
                        Rect::new(pt(from, bounds.min.y - 1.0), pt(to, bounds.max.y + 1.0))
                    } else {
                        Rect::new(pt(bounds.min.x - 1.0, from), pt(bounds.max.x + 1.0, to))
                    };
                    vec![r.min, pt(r.max.x, r.min.y), r.max, pt(r.min.x, r.max.y)]
                })
                .collect();
            level.intersection(&Area::from_rings(&rings, FillRule::NonZero))
        };
        let ways: &[(&[Laid], bool, f64)] = if p.one_way {
            &[(&down, false, 0.0)]
        } else {
            &[(&down, false, 0.0), (&across, true, std::f64::consts::FRAC_PI_2)]
        };
        for &(laid, upright, angle) in ways {
            let cloth = bands(laid, upright);
            if cloth.is_empty() {
                continue;
            }
            let sections = fill(&cloth, &FillParams { angle, ..rows.clone() });
            woven.lengths.extend(
                sections
                    .into_iter()
                    .map(|s| s.into_iter().map(|q| back.apply(q)).collect()),
            );
            woven.cloth = woven.cloth.union(&cloth.transformed(back));
        }
    }
    sewn
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> TartanParams {
        TartanParams {
            angle: 0.0,
            spacing: 0.3,
            length: 3.0,
            pull: 0.0,
            one_way: false,
            shortest: 0.0,
        }
    }

    #[test]
    fn a_sett_goes_out_and_back() {
        assert_eq!(repeat(1), [0]);
        assert_eq!(repeat(2), [0, 1]);
        assert_eq!(repeat(4), [0, 1, 2, 3, 2, 1]);
    }

    #[test]
    fn each_thread_sews_its_own_stripes_both_ways() {
        // 6 mm of the first thread, 4 of the second: a repeat of 10.
        let area = Area::rect(Rect::new(pt(0.0, 0.0), pt(30.0, 30.0)));
        let woven = tartan(&area, &[6.0, 4.0], &params());
        assert_eq!(woven.len(), 2);
        // Each covers its share of the cloth: its stripes both ways,
        // less where they cross.
        assert!((woven[0].cloth.area() - (2.0 * 18.0 * 30.0 - 18.0 * 18.0)).abs() < 0.01);
        assert!((woven[1].cloth.area() - (2.0 * 12.0 * 30.0 - 12.0 * 12.0)).abs() < 0.01);
        let sewn: Vec<&Vec<Vec<Point>>> = woven.iter().map(|w| &w.lengths).collect();
        // The first thread's stripes are centered on the middle (15) and
        // every 10 from it: 2 to 8, 12 to 18, 22 to 28, across and down.
        let in_first = |v: f64| (2.0..=8.0).contains(&v) || (12.0..=18.0).contains(&v) || (22.0..=28.0).contains(&v);
        assert!(!sewn[0].is_empty() && !sewn[1].is_empty());
        for q in sewn[0].iter().flatten() {
            assert!(in_first(q.x) || in_first(q.y), "{q:?}");
        }
        for q in sewn[1].iter().flatten() {
            assert!(!in_first(q.x + 1e-6) || !in_first(q.y + 1e-6) || !in_first(q.x - 1e-6) || !in_first(q.y - 1e-6));
            assert!(area.contains(pt(q.x.clamp(0.01, 29.99), q.y.clamp(0.01, 29.99))));
        }
        // Rows level and rows upright, each twice the spacing apart.
        let level: Vec<&Vec<Point>> = sewn[0].iter().filter(|s| (s[1].y - s[0].y).abs() < 1e-9).collect();
        let upright: Vec<&Vec<Point>> = sewn[0].iter().filter(|s| (s[1].x - s[0].x).abs() < 1e-9).collect();
        assert_eq!(level.len(), 3);
        assert_eq!(upright.len(), 3);
        let mut ys: Vec<f64> = level[0].iter().map(|q| q.y).collect();
        ys.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        assert!(ys.windows(2).all(|w| ((w[1] - w[0]).abs() - 0.6).abs() < 1e-9));
        // No stitch over the length.
        assert!(
            sewn.iter()
                .flat_map(|s| s.iter())
                .all(|s| s.windows(2).all(|w| w[0].distance(w[1]) <= 3.0 + 1e-9))
        );
    }

    #[test]
    fn one_way_lays_the_stripes_along_the_angle_alone_and_covers_the_cloth_evenly() {
        // 6 mm of the first thread, 4 of the second, one way only.
        let area = Area::rect(Rect::new(pt(0.0, 0.0), pt(30.0, 30.0)));
        let one_way = TartanParams {
            one_way: true,
            ..params()
        };
        let woven = tartan(&area, &[6.0, 4.0], &one_way);
        assert_eq!(woven.len(), 2);
        // Each covers its own bands and nothing more, from side to side:
        // the first's are 2 to 8, 12 to 18 and 22 to 28 down; together
        // they're the whole of it, neither over the other.
        assert!((woven[0].cloth.area() - 18.0 * 30.0).abs() < 0.01);
        assert!((woven[1].cloth.area() - 12.0 * 30.0).abs() < 0.01);
        assert!((woven[0].cloth.union(&woven[1].cloth).area() - 900.0).abs() < 0.01);
        assert!(woven[0].cloth.intersection(&woven[1].cloth).area() < 0.01);
        let in_first = |y: f64| (2.0..=8.0).contains(&y) || (12.0..=18.0).contains(&y) || (22.0..=28.0).contains(&y);
        for (stripe, w) in woven.iter().enumerate() {
            assert!(!w.lengths.is_empty());
            for q in w.lengths.iter().flatten() {
                assert_eq!(in_first(q.y), stripe == 0, "{q:?}");
            }
        }
        // The rows are level, as far apart as a fill's (the spacing, not
        // twice it): every needle point is on one, and each row of the
        // cloth is sewn once, in its band's thread, the rows going on
        // evenly from one band to the next.
        for angle in [0.0, 30.0, -45.0, 90.0] {
            let p = TartanParams {
                angle: f64::to_radians(angle),
                ..one_way.clone()
            };
            let turn = Transform::rotate(-p.angle);
            let top = area.transformed(turn).bounds().min.y;
            let woven = tartan(&area, &[6.0, 4.0], &p);
            let mut rows: Vec<i64> = Vec::new();
            for w in &woven {
                for q in w.lengths.iter().flatten() {
                    let row = (turn.apply(*q).y - top) / p.spacing - 0.5;
                    assert!((row - row.round()).abs() < 1e-6, "{angle}°: {q:?} is between rows");
                    rows.push(row.round() as i64);
                }
                // (No stitch over the length.)
                assert!(
                    w.lengths
                        .iter()
                        .all(|s| s.windows(2).all(|w| w[0].distance(w[1]) <= 3.0 + 1e-9))
                );
            }
            rows.sort_unstable();
            rows.dedup();
            assert!(rows.windows(2).all(|w| w[1] == w[0] + 1), "{angle}°: {rows:?}");
            let fill_rows = super::super::fill::fill(
                &area,
                &FillParams {
                    angle: p.angle,
                    spacing: p.spacing,
                    length: p.length,
                    ..FillParams::default()
                },
            );
            let mut filled: Vec<i64> = (fill_rows.iter().flatten())
                .map(|q| ((turn.apply(*q).y - top) / p.spacing - 0.5).round() as i64)
                .collect();
            filled.sort_unstable();
            filled.dedup();
            assert_eq!(rows, filled, "{angle}°");
        }
        // Both ways is as it was: rows across and down.
        let both = tartan(&area, &[6.0, 4.0], &params());
        assert!(both[0].lengths.iter().any(|s| (s[1].x - s[0].x).abs() < 1e-9));
    }

    #[test]
    fn a_stripe_the_edge_leaves_too_thin_is_sewn_as_the_one_beside_it() {
        // 4 mm of the first thread about the middle (10), 7 of the
        // second either side, and the first again: a millimetre of it at
        // each edge, too thin for the three rows a stripe is to hold.
        let area = Area::rect(Rect::new(pt(0.0, 0.0), pt(20.0, 20.0)));
        let woven = tartan(&area, &[4.0, 7.0], &params());
        // Both ways, the second thread covers the edges: the first is 8
        // to 12 across and down, less where it crosses itself.
        assert!(
            (woven[0].cloth.area() - (80.0 + 80.0 - 16.0)).abs() < 0.01,
            "{}",
            woven[0].cloth.area()
        );
        assert!((woven[1].cloth.area() - (320.0 + 320.0 - 256.0)).abs() < 0.01);
        // One way, as well.
        let one_way = TartanParams {
            one_way: true,
            ..params()
        };
        let woven = tartan(&area, &[4.0, 7.0], &one_way);
        assert!((woven[0].cloth.area() - 80.0).abs() < 0.01, "{}", woven[0].cloth.area());
        assert!((woven[1].cloth.area() - 320.0).abs() < 0.01);
        for q in woven[0].lengths.iter().flatten() {
            assert!((8.0..=12.0).contains(&q.y), "{q:?}");
        }
        // Two millimetres hold their rows: they stay the first's.
        let woven = tartan(&area, &[4.0, 6.0], &params());
        assert!((woven[0].cloth.area() - (160.0 + 160.0 - 64.0)).abs() < 0.01);
    }

    #[test]
    fn nothing_from_no_sett_or_a_stripe_of_no_width() {
        let area = Area::rect(Rect::new(pt(0.0, 0.0), pt(30.0, 30.0)));
        assert!(tartan(&area, &[], &params()).is_empty());
        assert!(
            tartan(&area, &[5.0, 0.0], &params())
                .iter()
                .all(|w| w.lengths.is_empty())
        );
        assert!(
            tartan(&Area::empty(), &[5.0], &params())
                .iter()
                .all(|w| w.lengths.is_empty())
        );
    }
}
