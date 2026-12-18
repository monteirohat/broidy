//! A flower's center as its style has it (since 0.3.17): seeds in
//! spirals over it, stamens out from under it, Flow Run curls over it, or
//! a spiral line over it; and fibres out from the petals' roots, shading
//! them.

use std::f64::consts::{FRAC_PI_2, TAU};

use serde::{Deserialize, Serialize};

use super::super::design::Object;
use super::super::stitch::{FlowJoin, FlowPattern, FlowStitch, RunStitch, Stitch};
use super::{FIT, Flower, LINE_STITCH, flows_well, grained, noise, oval, spooled};
use crate::geom::{Area, FillRule, Path, Point, pt};

/// How a flower's center is sewn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CenterStyle {
    /// Filled, or a satin where it's small.
    #[default]
    Solid,
    /// Filled, and seeds over it in spirals, each a small loop, the way a
    /// sunflower's seeds stand.
    Seeds,
    /// Lines out from under it over the petals, each with a small loop at
    /// its tip, and it filled over their roots.
    Stamens,
    /// Filled, and Flow Run curls over it.
    Textured,
    /// Filled, and a line over it round and round out from its middle: a
    /// rose's.
    Spiral,
}

impl CenterStyle {
    pub const ALL: [CenterStyle; 5] = [
        CenterStyle::Solid,
        CenterStyle::Seeds,
        CenterStyle::Stamens,
        CenterStyle::Textured,
        CenterStyle::Spiral,
    ];
}

/// The golden angle, radians: a sunflower's seeds each this far round from
/// the last.
const GOLDEN: f64 = 2.399_963_229_728_653;
/// How far apart seeds are at the least, mm, and as many as suit a
/// center's size are; how far a seed's loop reaches from it, at most, and
/// how far its center's edge is from the outermost; how far in under the
/// center a stamen begins, as a share of the way to its edge; and how
/// long a stamen's loop is.
const SEED_LEAST: f64 = 0.8;
const SEED_USUAL: f64 = 1.2;
const SEED_LOOP: f64 = 0.45;
const SEEDS_IN: f64 = 0.4;
const STAMEN_ROOT: f64 = 0.75;
const ANTHER: f64 = 0.45;

/// A run along `line` in `thread`, its stitches no longer than
/// `length`, beginning at its first point and ending at its last.
fn run_along(line: &[Point], length: f64, bean: u32, thread: &super::Strand) -> Object {
    let run = RunStitch {
        length: Some(length),
        bean,
        ..RunStitch::default()
    };
    let mut object = spooled(
        Object::new(Path::polyline(line, false), Stitch::Run(run), thread.color),
        thread,
    );
    (object.start, object.end) = (line.first().copied(), line.last().copied());
    object
}

/// Fibres: strokes of Flow Run out from the middle over the petals (what
/// shows of them, `shown`), from under the center out as far as their
/// share of each petal says. None, where there's too little to sew.
pub(super) fn fibres(flower: &Flower, shown: &[Area], base: Option<&Area>) -> Option<Object> {
    let petals = shown.iter().fold(Area::empty(), |all, petal| all.union(petal));
    let (a, b) = (flower.width / 2.0, flower.height / 2.0);
    let root = 1.0 - flower.petal_length;
    let share = root + flower.fibre_length * flower.petal_length;
    let mut region = petals.intersection(&oval(Point::ZERO, (a * share, b * share)));
    if let Some(base) = base {
        region = region.difference(&base.offset(-0.5));
    }
    let long = a.min(b) * flower.petal_length * flower.fibre_length;
    if region.area() < 4.0 || long < 1.5 {
        return None;
    }
    let thread = flower.fibre_strand();
    let flow = FlowStitch {
        pattern: FlowPattern::Radial,
        seed: flower.seed,
        stroke: Some((long * 0.6).clamp(1.2, 4.0)),
        spacing: Some(1.0),
        centre: Some(Point::ZERO),
        connection: FlowJoin::Connected,
        jump: Some(long * 2.0),
        ..FlowStitch::default()
    };
    let mut object = Object::new(FIT.outline(&region), Stitch::Flow(flow), thread.color);
    object.fill_rule = FillRule::EvenOdd;
    flows_well(&object).then(|| spooled(object, &thread))
}

/// How many seeds or stamens a center has: as many as it's set to have,
/// or as suit its size, and no more than there's room for.
fn counted(flower: &Flower, suits: f64, room: f64) -> usize {
    let asked = match flower.center_count {
        0 => suits,
        count => f64::from(count),
    };
    asked.min(room).floor() as usize
}

/// Seeds over a center's fill (`within`, about `middle`): in spirals out
/// from its middle, the golden angle round from one to the next, each a
/// small loop; sewn along the spirals one after another, out along one,
/// in along the next, so the thread runs from seed to seed. None, where
/// it's too small for them.
pub(super) fn seeds(flower: &Flower, middle: Point, within: &Area) -> Option<Object> {
    let inner = within.offset(-SEEDS_IN);
    let bounds = inner.bounds();
    let (ra, rb) = ((bounds.width() / 2.0), (bounds.height() / 2.0));
    if inner.is_empty() || ra.min(rb) < 1.0 {
        return None;
    }
    let area = std::f64::consts::PI * ra * rb;
    let count = counted(
        flower,
        area / (SEED_USUAL * SEED_USUAL),
        area / (SEED_LEAST * SEED_LEAST),
    );
    if count < 8 {
        return None;
    }
    let spacing = (area / count as f64).sqrt();
    let seed = |k: usize| {
        let s = ((k as f64 + 0.5) / count as f64).sqrt();
        let turn = k as f64 * GOLDEN - FRAC_PI_2;
        grained(middle + pt(ra * s * turn.cos(), rb * s * turn.sin()))
    };
    // The spirals: every `arms`th seed is the next one out along one.
    let arms = match count {
        0..20 => 8,
        20..55 => 13,
        _ => 21,
    };
    let lines: Vec<Vec<usize>> = (0..arms.min(count))
        .map(|j| (j..count).step_by(arms).collect())
        .collect();
    let mut left: Vec<usize> = (0..lines.len()).collect();
    let mut route: Vec<Point> = Vec::new();
    let mut outward = true;
    let mut at = seed(0);
    while !left.is_empty() {
        // The spiral whose near end is nearest where the thread is.
        let end = |line: &Vec<usize>| seed(if outward { line[0] } else { line[line.len() - 1] });
        let (place, _) = (left.iter().enumerate())
            .min_by(|(_, a), (_, b)| end(&lines[**a]).distance(at).total_cmp(&end(&lines[**b]).distance(at)))?;
        let line = &lines[left.remove(place)];
        let order: Vec<usize> = match outward {
            true => line.clone(),
            false => line.iter().rev().copied().collect(),
        };
        for k in order {
            let p = seed(k);
            let (size, turn) = (
                (spacing * 0.35).min(SEED_LOOP),
                k as f64 * GOLDEN + TAU * noise(flower.seed, k as u32, 7),
            );
            route.push(p);
            route.push(grained(p + Point::from_angle(turn) * size));
            route.push(grained(p + Point::from_angle(turn + TAU / 3.0) * size));
            route.push(p);
            at = p;
        }
        outward = !outward;
    }
    route.dedup_by(|a, b| a.distance(*b) < 1e-9);
    let thread = flower.detail_strand();
    Some(run_along(&route, spacing.max(1.0) * 2.0, 1, &thread))
}

/// Stamens out from under a center (about `middle`, as large as
/// `radii`): lines over the petals from a ring under it, each out and
/// back with a small loop at its tip, the thread run on round the ring
/// from one to the next, which the center's fill is sewn over. None,
/// where there's no room round it for them.
pub(super) fn stamens(flower: &Flower, middle: Point, radii: (f64, f64)) -> Option<Object> {
    let reach = (flower.width / 2.0).min(flower.height / 2.0);
    let center = radii.0.min(radii.1);
    let long = (0.4 * (reach - center)).min(7.0);
    if long < 1.0 {
        return None;
    }
    let count = counted(
        flower,
        (TAU * center / 2.2).round().clamp(5.0, 24.0),
        TAU * center / 0.8,
    );
    if count < 3 {
        return None;
    }
    let step = TAU / count as f64;
    let ring = |turn: f64| middle + pt(radii.0 * STAMEN_ROOT * turn.cos(), radii.1 * STAMEN_ROOT * turn.sin());
    let mut route: Vec<Point> = Vec::new();
    for i in 0..count {
        let [longer, turned] = [1, 2].map(|which| noise(flower.seed, 300 + i as u32, which));
        let turn = -FRAC_PI_2 + flower.petal_turn.to_radians() + step * (i as f64 + 0.5) + 0.3 * step * (turned - 0.5);
        let way = Point::from_angle(turn);
        let out = long * (0.8 + 0.4 * longer);
        let root = grained(ring(turn));
        let tip = grained(middle + pt((radii.0 + out) * way.x, (radii.1 + out) * way.y));
        let going = (tip - root).normalized();
        let across = going.perp() * (ANTHER * 0.6);
        // Round the ring from the last, out to its tip, its loop, and back.
        if let Some(last) = route.last().copied() {
            let from = (last - middle).angle();
            let mut to = turn;
            while to < from {
                to += TAU;
            }
            let steps = ((to - from) / 0.2).ceil().max(1.0) as usize;
            route.extend((1..steps).map(|s| grained(ring(from + (to - from) * s as f64 / steps as f64))));
        }
        route.extend([
            root,
            tip,
            grained(tip + across + going * (ANTHER * 0.5)),
            grained(tip + going * ANTHER),
            grained(tip - across + going * (ANTHER * 0.5)),
            tip,
            root,
        ]);
    }
    route.dedup_by(|a, b| a.distance(*b) < 1e-9);
    let thread = flower.detail_strand();
    Some(run_along(&route, LINE_STITCH, 1, &thread))
}

/// Flow Run curls over a center's fill (`within`). None, where it's too
/// small for them.
pub(super) fn textured(flower: &Flower, within: &Area) -> Option<Object> {
    let inner = within.offset(-0.3);
    let bounds = inner.bounds();
    if inner.is_empty() || bounds.width().min(bounds.height()) < 2.5 {
        return None;
    }
    let thread = flower.detail_strand();
    let flow = FlowStitch {
        pattern: FlowPattern::Curly,
        seed: flower.seed,
        ..FlowStitch::default()
    };
    let mut object = Object::new(FIT.outline(&inner), Stitch::Flow(flow), thread.color);
    object.fill_rule = FillRule::EvenOdd;
    flows_well(&object).then(|| spooled(object, &thread))
}

/// A spiral over a center's fill (`within`, about `middle`): a line round
/// and round from near its middle out to near its edge, as many times
/// round as the flower says, three times over so it shows. None, where
/// it's too small for one.
pub(super) fn spiral(flower: &Flower, middle: Point, within: &Area) -> Option<Object> {
    let bounds = within.offset(-0.3).bounds();
    let radii = (bounds.width() / 2.0, bounds.height() / 2.0);
    if within.is_empty() || radii.0.min(radii.1) < 1.0 {
        return None;
    }
    let turns = flower.spiral_turns;
    let long = TAU * turns * radii.0.max(radii.1) / 2.0;
    let steps = ((long / 0.25).ceil() as usize).clamp(24, 2000);
    let line: Vec<Point> = (0..=steps)
        .map(|i| {
            let s = i as f64 / steps as f64;
            let turn = -FRAC_PI_2 + flower.petal_turn.to_radians() + TAU * turns * s;
            let out = 0.15 + 0.65 * s;
            grained(middle + pt(radii.0 * out * turn.cos(), radii.1 * out * turn.sin()))
        })
        .collect();
    let thread = flower.detail_strand();
    Some(run_along(&line, LINE_STITCH, 3, &thread))
}
