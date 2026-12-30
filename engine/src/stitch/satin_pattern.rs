//! The figures a satin's needle holes draw: each stitch across the
//! column is sewn in parts where the figure's lines cross it, and the
//! holes show as grooves in the column's shine.
//!
//! A figure is drawn on a tile that repeats along the column: across
//! it, from the column's first side (0) to its second (1), inside a
//! margin; along it, over one repeat (0 to 1). So it bends with the
//! column and widens and narrows with it.

use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

use crate::geom::{Point, pt, segment_intersection};
use crate::model::SatinPattern;

/// How many straight pieces a wave's line is drawn in, over a repeat.
const WAVE_PIECES: usize = 48;
/// How many straight pieces a heart is drawn in.
const HEART_PIECES: usize = 96;
/// How much of a repeat a heart leaves before it and after it: the gap
/// between one heart and the next is twice this.
const HEART_GAP: f64 = 0.05;
/// How many straight pieces each side of a leaf is drawn in, how much
/// of a repeat it leaves before it and after it, and how far along it
/// its vein reaches.
const LEAF_PIECES: usize = 48;
const LEAF_GAP: f64 = 0.04;
const VEIN: f64 = 0.8;
/// How much of a repeat a star leaves before it and after it.
const STAR_GAP: f64 = 0.08;
/// How far out of a five-pointed star's middle its notches are, as a
/// share of how far its points are: where its lines cross each other.
const STAR_NOTCH: f64 = 0.381_966_011_250_105_1;

/// A figure on its tile: its lines, and its tips, where lines meet at
/// an angle (a stitch through one is sewn to it).
#[derive(Clone, Debug, PartialEq)]
pub struct Figure {
    pub lines: Vec<Vec<Point>>,
    pub tips: Vec<Point>,
}

impl Figure {
    /// A figure, or with `flip`, the same turned to point back along the
    /// column: a star, the same either way along, to point to the other
    /// side.
    pub fn of(figure: SatinPattern, flip: bool) -> Figure {
        let drawn = Figure::drawn(figure);
        if !flip {
            return drawn;
        }
        let turned = |p: &Point| match figure {
            SatinPattern::Stars => pt(1.0 - p.x, p.y),
            _ => pt(p.x, 1.0 - p.y),
        };
        Figure {
            lines: (drawn.lines.iter())
                .map(|line| line.iter().map(turned).collect())
                .collect(),
            tips: drawn.tips.iter().map(turned).collect(),
        }
    }

    fn drawn(figure: SatinPattern) -> Figure {
        match figure {
            SatinPattern::Wave => Figure {
                lines: vec![wave(0.5, 0.5)],
                tips: Vec::new(),
            },
            // (One in each half of the tile, going together.)
            SatinPattern::DoubleWave => Figure {
                lines: vec![wave(0.25, 0.25), wave(0.75, 0.25)],
                tips: Vec::new(),
            },
            // (Each from a side at the start of the repeat to the middle
            // at its end: the next starts from the sides again.)
            SatinPattern::Chevron => Figure {
                lines: vec![vec![pt(0.0, 0.0), pt(0.5, 1.0)], vec![pt(1.0, 0.0), pt(0.5, 1.0)]],
                tips: vec![pt(0.5, 1.0)],
            },
            // (Its tips: where the lobes meet, and its point.)
            SatinPattern::Hearts => {
                let heart = heart();
                let tips = vec![heart[0], heart[HEART_PIECES / 2]];
                Figure {
                    lines: vec![heart],
                    tips,
                }
            }
            // (Its tip: where its sides meet; its stalk, where they meet
            // its vein.)
            SatinPattern::Leaves => {
                let leaf = leaf();
                let tip = leaf[0][LEAF_PIECES];
                Figure {
                    lines: leaf,
                    tips: vec![tip],
                }
            }
            // (Two zigzags from the middle out to the sides and back,
            // crossing where one diamond meets the next.)
            SatinPattern::Diamonds => Figure {
                lines: vec![
                    vec![pt(0.5, 0.0), pt(1.0, 0.5), pt(0.5, 1.0)],
                    vec![pt(0.5, 0.0), pt(0.0, 0.5), pt(0.5, 1.0)],
                ],
                tips: vec![pt(0.5, 0.0), pt(0.5, 1.0)],
            },
            // (Its tips: its points, and the notches where both its lines
            // go on the same way along, as a stitch near one would cross
            // both.)
            SatinPattern::Stars => {
                let star = star();
                let corners = star.len() - 1;
                let tips = (0..corners)
                    .filter(|&i| {
                        let (p, before, after) = (star[i], star[(i + corners - 1) % corners], star[i + 1]);
                        i % 2 == 0 || (before.y - p.y) * (after.y - p.y) > 0.0
                    })
                    .map(|i| star[i])
                    .collect();
                Figure {
                    lines: vec![star],
                    tips,
                }
            }
        }
    }

    /// Where a stitch across a column crosses the figure's lines, as
    /// shares of the way over the figure's tile (0 to 1): the stitch from
    /// where the tile starts across, `first` repeats along the column,
    /// to where it ends, `second` repeats along. `within`: on an open
    /// column, how many repeats it has (none before the first nor after
    /// the last).
    pub fn crossings(&self, first: f64, second: f64, within: Option<usize>) -> Vec<f64> {
        let (from, to) = (pt(0.0, first), pt(1.0, second));
        let mut found = Vec::new();
        for repeat in repeats(first, second, within) {
            let on = pt(0.0, repeat as f64);
            for line in &self.lines {
                for w in line.windows(2) {
                    if let Some((t, _)) = segment_intersection(from, to, w[0] + on, w[1] + on) {
                        found.push(t);
                    }
                }
            }
        }
        found
    }

    /// The figure's tips each of stitches across the column sews (each
    /// from `first` to `second` repeats along, as `crossings` has them;
    /// none where there's no room for the figure), as shares of the way
    /// over the tile: each tip by the stitch passing nearest it, where
    /// one passes within `reach` repeats of it. (Stitches near a side
    /// come in twos, where they meet on it: a tip there may lie between
    /// two, as far from one as from the other.)
    pub fn tips_sewn(&self, stitches: &[Option<(f64, f64)>], within: Option<usize>, reach: f64) -> Vec<Vec<f64>> {
        let mut nearest: HashMap<(usize, i64), (usize, f64)> = HashMap::new();
        for (i, stitch) in stitches.iter().enumerate() {
            let Some((first, second)) = *stitch else {
                continue;
            };
            for repeat in repeats(first, second, within) {
                for (j, tip) in self.tips.iter().enumerate() {
                    let passing = first + (second - first) * tip.x;
                    let off = (passing - (tip.y + repeat as f64)).abs();
                    let nearer = (nearest.get(&(j, repeat))).is_none_or(|&(_, before)| off < before);
                    if off < reach && nearer {
                        nearest.insert((j, repeat), (i, off));
                    }
                }
            }
        }
        let mut sewn = vec![Vec::new(); stitches.len()];
        for ((j, _), (i, _)) in nearest {
            sewn[i].push(self.tips[j].x);
        }
        sewn
    }
}

/// The repeats a stitch from `first` to `second` repeats along may pass
/// through (each of a figure's lines lying within its own): of the
/// first `within`, where there are no more.
fn repeats(first: f64, second: f64, within: Option<usize>) -> std::ops::RangeInclusive<i64> {
    let (low, high) = (first.min(second).floor() as i64 - 1, first.max(second).floor() as i64);
    match within {
        Some(within) => low.max(0)..=high.min(within as i64 - 1),
        None => low..=high,
    }
}

/// A line waving from side to side over the tile along, about `middle`
/// across and as far as `out` either side of it.
fn wave(middle: f64, out: f64) -> Vec<Point> {
    (0..=WAVE_PIECES)
        .map(|i| {
            let v = i as f64 / WAVE_PIECES as f64;
            pt(middle + out * (TAU * v).sin(), v)
        })
        .collect()
}

/// A five-pointed star filling the tile across, one point to its first
/// side half way along (on the column's left as it's drawn), with a gap
/// before and after it: its outline from that point round by its notches
/// and its other points, and back to it.
fn star() -> Vec<Point> {
    let drawn: Vec<(f64, f64)> = (0..=10)
        .map(|k| {
            let turn = TAU * k as f64 / 10.0;
            let out = if k % 2 == 0 { 1.0 } else { STAR_NOTCH };
            (out * turn.cos(), out * turn.sin())
        })
        .collect();
    let (back, point) = (drawn.iter()).fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), d| {
        (low.min(d.0), high.max(d.0))
    });
    let reach = drawn.iter().map(|d| d.1.abs()).fold(0.0, f64::max);
    (drawn.iter())
        .map(|&(across, along)| {
            pt(
                (point - across) / (point - back),
                0.5 + (0.5 - STAR_GAP) * along / reach,
            )
        })
        .collect()
}

/// A leaf filling the tile across, from its stalk to its tip, with a gap
/// before and after it: its outline, round from the stalk by one side to
/// the tip and back by the other (widest two fifths of the way along,
/// rounder at the stalk and pointed at the tip), and a line down its
/// middle, from just before it, as its stalk, to most of the way along
/// it, as its vein.
fn leaf() -> Vec<Vec<Point>> {
    let along = |t: f64| LEAF_GAP + (1.0 - 2.0 * LEAF_GAP) * t;
    let half = |t: f64| 0.5 * (PI * t.powf(0.75)).sin();
    let side = |sign: f64| {
        (0..=LEAF_PIECES).map(move |i| {
            let t = i as f64 / LEAF_PIECES as f64;
            pt(0.5 + sign * half(t), along(t))
        })
    };
    let outline: Vec<Point> = side(1.0).chain(side(-1.0).rev().skip(1)).collect();
    vec![outline, vec![pt(0.5, 0.0), pt(0.5, along(VEIN))]]
}

/// A heart filling the tile across, its lobes first and its point
/// further along, with a gap before and after it: drawn from where its
/// lobes meet, round to its point (half way) and back.
fn heart() -> Vec<Point> {
    let drawn: Vec<(f64, f64)> = (0..=HEART_PIECES)
        .map(|i| {
            let t = TAU * i as f64 / HEART_PIECES as f64;
            let across = t.sin().powi(3);
            let up = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
            (across, up)
        })
        .collect();
    let top = drawn.iter().map(|d| d.1).fold(f64::NEG_INFINITY, f64::max);
    let bottom = drawn.iter().map(|d| d.1).fold(f64::INFINITY, f64::min);
    (drawn.iter())
        .map(|&(across, up)| {
            let down = (top - up) / (top - bottom);
            pt(0.5 + 0.5 * across, HEART_GAP + (1.0 - 2.0 * HEART_GAP) * down)
        })
        .collect()
}

/// How much of a stitch `span` long is left either side of a figure
/// drawn `margin` inside each end, as a share of it: None where it's
/// too short for a figure there.
pub fn inside(span: f64, margin: f64) -> Option<f64> {
    (span >= 3.0 * margin).then_some(margin / span)
}

/// Holes in a stitch `span` long where it crosses a figure's lines
/// (`found`) and passes its tips (`tips`), as shares of the way over the
/// figure's tile, drawn inside `margin` of each end of the stitch. Where
/// lines come nearer each other than the margin, as they meet, one of
/// them has the hole: the first (`first`) or the last, so that stitches
/// one way and the other take turns and both lines go on to where they
/// meet, no part of a stitch shorter than the margin; and where they
/// meet, a tip is sewn. In order, as shares of the way over the stitch
/// from its first end.
pub fn holes(mut found: Vec<f64>, tips: Vec<f64>, span: f64, margin: f64, first: bool) -> Vec<f64> {
    let Some(inside) = inside(span, margin).filter(|_| !found.is_empty() || !tips.is_empty()) else {
        return Vec::new();
    };
    let room = 1.0 - 2.0 * inside;
    let laid = |t: f64| inside + room * t;
    let mut tips: Vec<f64> = tips.into_iter().map(laid).collect();
    tips.sort_by(f64::total_cmp);
    tips.dedup_by(|b, a| *b - *a < inside);
    found.sort_by(f64::total_cmp);
    // Each run of crossings nearer each other than the margin, one hole.
    let mut runs: Vec<Vec<f64>> = Vec::new();
    for t in found.into_iter().map(laid) {
        match runs.last_mut() {
            Some(run) if t - run[run.len() - 1] < inside => run.push(t),
            _ => runs.push(vec![t]),
        }
    }
    let mut holes: Vec<f64> = (runs.iter())
        .map(|run| if first { run[0] } else { run[run.len() - 1] })
        .filter(|t| tips.iter().all(|tip| (t - tip).abs() >= inside))
        .collect();
    holes.extend(tips);
    holes.sort_by(f64::total_cmp);
    holes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_figure_lies_on_its_tile() {
        for figure in SatinPattern::ALL {
            let drawn = Figure::of(figure, false);
            for line in drawn.lines {
                assert!(line.len() >= 2);
                for p in line.into_iter().chain(drawn.tips.iter().copied()) {
                    assert!((-1e-9..=1.0 + 1e-9).contains(&p.x), "{figure:?} {p:?}");
                    assert!((-1e-9..=1.0 + 1e-9).contains(&p.y), "{figure:?} {p:?}");
                }
            }
        }
    }

    #[test]
    fn a_heart_is_closed_and_the_same_either_side() {
        let heart = heart();
        assert!(heart[0].distance(*heart.last().unwrap()) < 1e-9);
        // Its tips in its middle: where its lobes meet, and its point.
        let tips = Figure::of(SatinPattern::Hearts, false).tips;
        assert_eq!(tips.len(), 2);
        assert!(tips.iter().all(|tip| (tip.x - 0.5).abs() < 1e-9));
        assert!(tips[0].y < 0.5 && (tips[1].y - (1.0 - HEART_GAP)).abs() < 1e-9);
        for p in &heart {
            let mirrored = pt(1.0 - p.x, p.y);
            let near = heart.iter().any(|q| q.distance(mirrored) < 1e-6);
            assert!(near, "{p:?}");
        }
    }

    #[test]
    fn a_star_has_five_points_one_to_a_side_and_its_turns_are_tips() {
        let star = Figure::of(SatinPattern::Stars, false);
        assert_eq!(star.lines.len(), 1);
        let outline = &star.lines[0];
        assert_eq!(outline.len(), 11);
        assert!(outline[0].distance(outline[10]) < 1e-9);
        // A point to the column's first side (on its left, as it's
        // drawn: a column drawn left to right has its stars upright),
        // half way along; across from it, two more on the second side;
        // as wide as the tile is.
        let has = |p: Point| outline.iter().any(|q| q.distance(p) < 1e-9);
        assert!(has(pt(0.0, 0.5)));
        let second = outline.iter().filter(|p| (p.x - 1.0).abs() < 1e-9).count();
        assert_eq!(second, 2);
        // The same either side of its middle along, with a gap before
        // and after it.
        for p in outline {
            assert!(has(pt(p.x, 1.0 - p.y)), "{p:?}");
            assert!((0.05..=0.95).contains(&p.y), "{p:?}");
        }
        // Its tips: its five points, and the two notches where both its
        // lines go on the same way along (between those on the second
        // side and the two nearer the ends).
        assert_eq!(star.tips.len(), 7);
        assert!(star.tips.iter().all(|tip| has(*tip)));
        assert!(star.tips.iter().any(|tip| tip.distance(pt(0.0, 0.5)) < 1e-9));
        // Flipped, it points to the second side.
        let flipped = Figure::of(SatinPattern::Stars, true);
        assert!(flipped.lines[0].iter().any(|p| p.distance(pt(1.0, 0.5)) < 1e-9));
    }

    #[test]
    fn of_lines_nearer_than_the_margin_one_has_the_hole_and_a_tip_is_sewn() {
        // 6 mm with a margin of 0.6 mm: shares are laid inside 0.1 and
        // 0.9, and of holes nearer than 0.1 each other, the first or the
        // last is sewn.
        let near = |found: Vec<f64>, want: [f64; 3]| {
            assert_eq!(found.len(), 3, "{found:?}");
            assert!(
                found.iter().zip(want).all(|(t, want)| (t - want).abs() < 1e-9),
                "{found:?}"
            );
        };
        near(
            holes(vec![0.5, 0.0, 0.52, 1.0], Vec::new(), 6.0, 0.6, true),
            [0.1, 0.5, 0.9],
        );
        near(
            holes(vec![0.5, 0.0, 0.52, 1.0], Vec::new(), 6.0, 0.6, false),
            [0.1, 0.516, 0.9],
        );
        // A tip is sewn, and what's nearer it than that isn't.
        near(
            holes(vec![0.5, 0.0, 1.0, 0.45], vec![0.5], 6.0, 0.6, true),
            [0.1, 0.5, 0.9],
        );
        // No room for a figure inside the margins.
        assert!(holes(vec![0.5], vec![0.5], 1.5, 0.6, true).is_empty());
    }

    #[test]
    fn a_tip_is_sewn_by_the_stitch_passing_nearest_it() {
        // Stitches across the middle of a chevron's tile at a twentieth
        // of a repeat apart, aslant: at the end of each repeat, the one
        // passing nearest has its tip; none has the third's, after them.
        let chevron = Figure::of(SatinPattern::Chevron, false);
        let stitches: Vec<Option<(f64, f64)>> = (0..40)
            .map(|k| {
                let along = 0.51 + k as f64 * 0.05;
                Some(if k % 2 == 0 {
                    (along - 0.025, along + 0.025)
                } else {
                    (along + 0.025, along - 0.025)
                })
            })
            .collect();
        let sewn = chevron.tips_sewn(&stitches, Some(3), 0.05);
        let by: Vec<usize> = (0..40).filter(|&k| !sewn[k].is_empty()).collect();
        assert_eq!(by, [10, 30]);
        assert!(sewn.iter().flatten().all(|t| (t - 0.5).abs() < 1e-9));
        // Two stitches as far from a tip, either side of it: one has it.
        let between = [Some((0.9, 0.9)), Some((1.1, 1.1)), None];
        let sewn = chevron.tips_sewn(&between, None, 0.2);
        assert_eq!(sewn.iter().flatten().count(), 1);
        // None before the first repeat.
        let start = [Some((-0.01, 0.01))];
        assert!(chevron.tips_sewn(&start, Some(3), 0.05)[0].is_empty());
        assert_eq!(chevron.tips_sewn(&start, None, 0.05)[0], [0.5]);
    }
}
