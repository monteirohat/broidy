//! Where a flower's leaves stand on its stem, and the veins on them
//! (since 0.3.17). (The leaves themselves are the flower's own, made as
//! its petals are; a leaf generator of its own is for later.)

use serde::{Deserialize, Serialize};

use super::super::design::Object;
use super::super::stitch::{RunStitch, Stitch};
use super::{Blade, Flower, LINE_STITCH, noise, spooled};
use crate::geom::{Area, Path, Point, polyline};

/// How a flower's leaves stand on its stem.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeafArrangement {
    /// One side then the other, evenly down the stem.
    #[default]
    Alternate,
    /// In pairs, the two of each across the stem from each other.
    Opposite,
    /// Each where the seed puts it, near where it would be, on either
    /// side, leaning a little more or less.
    Random,
}

impl LeafArrangement {
    pub const ALL: [LeafArrangement; 3] = [
        LeafArrangement::Alternate,
        LeafArrangement::Opposite,
        LeafArrangement::Random,
    ];
}

/// How far in from a leaf's edge its veins keep, mm; how wide a leaf is
/// at the least to have a vein along it, and to have veins branching from
/// that, and how long; and the angle they branch at, degrees.
const VEIN_IN: f64 = 0.35;
const VEIN_LEAST: f64 = 2.0;
const BRANCH_LEAST: f64 = 3.0;
const BRANCH_LONG: f64 = 8.0;
const BRANCH_ANGLE: f64 = 40.0;

impl Flower {
    /// Where each leaf is on the stem, the first nearest the head: as a
    /// share of the way the leaves spread over; on which side, 1 to the
    /// right of the stem going up and -1 to the left; and how far it
    /// leans from it, degrees.
    pub(super) fn leaf_places(&self) -> Vec<(f64, f64, f64)> {
        let count = self.leaf_count;
        let side = |k: u32| if k.is_multiple_of(2) { 1.0 } else { -1.0 };
        (0..count)
            .map(|k| match self.leaf_arrangement {
                LeafArrangement::Alternate => ((f64::from(k) + 0.5) / f64::from(count), side(k), self.leaf_angle),
                LeafArrangement::Opposite => {
                    let pairs = count.div_ceil(2);
                    ((f64::from(k / 2) + 0.5) / f64::from(pairs), side(k), self.leaf_angle)
                }
                LeafArrangement::Random => {
                    let [along, which, lean] = [1, 2, 3].map(|which| noise(self.seed, 500 + k, which));
                    let share = ((f64::from(k) + 0.5 + 0.8 * (along - 0.5)) / f64::from(count)).clamp(0.0, 1.0);
                    let side = if which < 0.5 { 1.0 } else { -1.0 };
                    (share, side, self.leaf_angle + 20.0 * (lean - 0.5))
                }
            })
            .collect()
    }
}

/// A leaf's veins, where it's large enough for them: a line along its
/// middle from where it shows from under `over` out toward its tip, and
/// pairs branching from it toward its tip, as many as the flower says,
/// where it's wide and long enough for them; all within it. Sewn up its
/// middle and back down, out along each branch and back where it leaves
/// it, so it begins and ends at its root with nothing sewn across the
/// leaf. And whether it has all the branches asked for.
pub(super) fn veins(flower: &Flower, leaf: &Blade, over: Option<&Area>) -> (Option<Object>, bool) {
    // (A hundredth over: a leaf as long or as wide as one of these, its
    // points on the grain, is a hair under on some systems.)
    let widest = (leaf.sections.iter()).map(|(l, r)| l.distance(*r)).fold(0.0, f64::max) + 0.01;
    let middles: Vec<Point> = (leaf.sections.iter()).map(|(l, r)| l.midpoint(*r)).collect();
    let long = polyline::length(&middles) + 0.01;
    let asked = flower.vein_count > 0;
    if widest < VEIN_LEAST || long < 2.0 * VEIN_LEAST {
        return (None, !asked);
    }
    let shown = match over {
        Some(over) => leaf.area.difference(over),
        None => leaf.area.clone(),
    };
    let inside = shown.offset(-VEIN_IN);
    if inside.is_empty() {
        return (None, !asked);
    }
    let within = |p: Point| inside.contains(p);
    // Along its middle, as far as 0.85 of the way out: the longest
    // stretch inside it.
    let out = middles.len() * 85 / 100;
    let mut best: (usize, usize) = (0, 0);
    let mut from: Option<usize> = None;
    for (i, p) in middles[..=out.min(middles.len() - 1)].iter().enumerate() {
        match (within(*p), from) {
            (true, None) => from = Some(i),
            (false, Some(start)) => {
                if i - start > best.1 - best.0 {
                    best = (start, i);
                }
                from = None;
            }
            _ => {}
        }
    }
    if let Some(start) = from {
        let end = out.min(middles.len() - 1) + 1;
        if end - start > best.1 - best.0 {
            best = (start, end);
        }
    }
    let middle = &middles[best.0..best.1];
    if polyline::length(middle) < VEIN_LEAST {
        return (None, !asked);
    }
    // The branches, each from a point of the middle line out toward the
    // tip, as far as most of the way to its edge.
    let branched = asked && widest >= BRANCH_LEAST && long >= BRANCH_LONG;
    let mut branches: Vec<(usize, Vec<Point>)> = Vec::new();
    if branched {
        let count = flower.vein_count;
        let way = leaf.way;
        for j in 0..count {
            let t = 0.18 + 0.6 * (f64::from(j) + 0.5) / f64::from(count);
            let at = (0..middle.len())
                .min_by(|a, b| {
                    let along = |i: usize| (middle[i] - leaf.root).dot(way) / long;
                    (along(*a) - t).abs().total_cmp(&(along(*b) - t).abs())
                })
                .unwrap_or(0);
            let i = at + best.0;
            let half = leaf.sections[i].0.distance(leaf.sections[i].1) / 2.0;
            let reach = 0.8 * half / BRANCH_ANGLE.to_radians().sin();
            let mut ends: Vec<Point> = Vec::new();
            for side in [1.0, -1.0] {
                let going = way.rotated(side * BRANCH_ANGLE.to_radians());
                let steps = (reach / 0.2).ceil().max(1.0) as usize;
                let end = (1..=steps)
                    .map(|s| middle[at] + going * (reach * s as f64 / steps as f64))
                    .take_while(|p| within(*p))
                    .last();
                ends.extend(end.filter(|end| end.distance(middle[at]) >= 0.8));
            }
            branches.push((at, ends));
        }
    }
    // Up the middle, and back down it branching out and back.
    let mut route: Vec<Point> = middle.to_vec();
    for i in (0..middle.len()).rev() {
        route.push(middle[i]);
        for (at, ends) in &branches {
            if *at == i {
                for end in ends {
                    route.extend([*end, middle[i]]);
                }
            }
        }
    }
    route.dedup_by(|a, b| a.distance(*b) < 1e-9);
    let thread = flower.vein_strand();
    let run = RunStitch {
        length: Some(LINE_STITCH),
        ..RunStitch::default()
    };
    let mut object = spooled(
        Object::new(Path::polyline(&route, false), Stitch::Run(run), thread.color),
        &thread,
    );
    (object.start, object.end) = (route.first().copied(), route.last().copied());
    let all = !asked || (branched && branches.iter().all(|(_, ends)| ends.len() == 2));
    (Some(object), all)
}
