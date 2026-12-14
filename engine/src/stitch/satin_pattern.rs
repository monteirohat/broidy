//! The figures a satin's needle holes draw: each stitch across the
//! column is sewn in parts where the figure's lines cross it, and the
//! holes show as grooves in the column's shine.
//!
//! A figure is drawn on a tile that repeats along the column: across
//! it, from the column's first side (0) to its second (1), inside a
//! margin; along it, over one repeat (0 to 1). So it bends with the
//! column and widens and narrows with it.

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

/// A figure on its tile: its lines, and its tips, where lines meet at
/// an angle (a stitch through one is sewn to it).
#[derive(Clone, Debug, PartialEq)]
pub struct Figure {
    pub lines: Vec<Vec<Point>>,
    pub tips: Vec<Point>,
}

impl Figure {
    /// A figure, or with `flip`, the same turned to point back along the
    /// column.
    pub fn of(figure: SatinPattern, flip: bool) -> Figure {
        let drawn = Figure::drawn(figure);
        if !flip {
            return drawn;
        }
        let turned = |p: &Point| pt(p.x, 1.0 - p.y);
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
                lines: vec![
                    (0..=WAVE_PIECES)
                        .map(|i| {
                            let v = i as f64 / WAVE_PIECES as f64;
                            pt(0.5 + 0.5 * (TAU * v).sin(), v)
                        })
                        .collect(),
                ],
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

    /// The figure's tips the same stitch passes through, as shares of the
    /// way over the tile: those it passes within `reach` repeats of
    /// along the column, (half the way to the next stitch, so that one
    /// stitch has each).
    pub fn tips_on(&self, first: f64, second: f64, within: Option<usize>, reach: f64) -> Vec<f64> {
        let mut found = Vec::new();
        for repeat in repeats(first, second, within) {
            for tip in &self.tips {
                let passing = first + (second - first) * tip.x;
                let at = tip.y + repeat as f64;
                if (at - reach..at + reach).contains(&passing) {
                    found.push(tip.x);
                }
            }
        }
        found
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
    (span >= 3.0 * margin).then(|| margin / span)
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
        // of a repeat apart, aslant: one has the tip at the end of the
        // first repeat.
        let chevron = Figure::of(SatinPattern::Chevron, false);
        let mut sewn = 0;
        for k in 0..40 {
            let along = 0.5 + k as f64 * 0.05;
            let (first, second) = if k % 2 == 0 {
                (along - 0.025, along + 0.025)
            } else {
                (along + 0.025, along - 0.025)
            };
            let tips = chevron.tips_on(first, second, Some(3), 0.025);
            sewn += tips.len();
            assert!(tips.iter().all(|t| (t - 0.5).abs() < 1e-9));
        }
        assert_eq!(sewn, 2);
        // None before the first repeat.
        assert!(chevron.tips_on(-0.01, 0.01, Some(3), 0.025).is_empty());
        assert_eq!(chevron.tips_on(-0.01, 0.01, None, 0.025), [0.5]);
    }
}
