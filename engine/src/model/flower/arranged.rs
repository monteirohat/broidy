//! A rose's petals curled round each other in a spiral, and a tulip's
//! cup of petals seen from the side (since 0.3.17).

use std::f64::consts::{FRAC_PI_2, TAU};

use super::{
    Blade, CUP_PETALS, Flower, FlowerDetail, FlowerLeft, FlowerMade, MINIMAL_PETALS, PETALS, Point, grained, noise, pt,
};
use crate::geom::{Area, FillRule};

/// The golden angle, radians: each of a rose's petals this far round from
/// the last.
const GOLDEN: f64 = 2.399_963_229_728_653;
/// Where every petal of a rose begins, as a share of the way out to the
/// head's edge (under those over it); and the least its innermost petals
/// reach out to.
const CORE: f64 = 0.06;
const INNERMOST: f64 = 0.12;
/// How far in from its rim a rose's outer petal reaches, as a share of
/// the way to the middle: its inner ones further, the innermost to the
/// middle.
const DEPTH: f64 = 0.6;
/// How far round a rose's petal goes where its width is 1, degrees.
const SPAN: f64 = 150.0;

impl Flower {
    /// A rose's petals, in its own frame, from the outermost in, as many
    /// as there's room for at this size: each curled round the middle
    /// from its root to its tip, the golden angle round from the last and
    /// reaching less far out, from the head's edge in to as far as its
    /// petals' length says; each, from its root end round to its tip,
    /// as its profile has it, from the middle out to its edge. Each
    /// section across it goes from the middle out (its outer end the
    /// second).
    pub(super) fn spiral_petals(&self, level: FlowerDetail, made: &mut FlowerMade) -> Vec<Blade> {
        let (a, b) = (self.width / 2.0, self.height / 2.0);
        let reach = a.min(b);
        let minimal = level == FlowerDetail::Minimal;
        let varied = self.varied(level);
        if minimal && self.variation > 0.0 {
            made.leave_out(FlowerLeft::Variation);
        }
        let innermost = (1.0 - self.petal_length).max(INNERMOST).max(match self.center {
            true => self.center_size * 2.2,
            false => 0.0,
        });
        // (Under the center, where it has one, no further in: it's sewn
        // over them.)
        let core = match self.center {
            true => (self.center_size * 0.75).max(CORE),
            false => CORE,
        };
        let span = (SPAN * self.petal_width).clamp(60.0, 300.0).to_radians();
        // As many as leave each a rim as wide as a petal is sewn in with
        // this much detail, where it shows from under those inside it.
        let least = match level {
            FlowerDetail::Minimal => 2.0,
            FlowerDetail::Detailed => 1.2,
            _ => 1.6,
        };
        let room = ((1.0 - innermost) * reach * TAU / (span * least)).floor();
        let mut count = self.petals.min(room.max(f64::from(PETALS.0)) as u32);
        if minimal {
            count = count.min(MINIMAL_PETALS);
        }
        if count < self.petals {
            made.leave_out(FlowerLeft::Petals(count));
        }
        (0..count)
            .map(|k| {
                let s = match count {
                    1 => 0.0,
                    _ => f64::from(k) / f64::from(count - 1),
                };
                let [turned, shorter, wider] = [0, 1, 2].map(|which| noise(self.seed, k, which));
                let mut rim = (1.0 - (1.0 - innermost) * s.powf(1.15)) * (1.0 - varied * 0.15 * shorter);
                let deep = DEPTH + (1.0 - DEPTH) * s.powi(3);
                let mut turn = -FRAC_PI_2
                    + self.petal_turn.to_radians()
                    + GOLDEN * f64::from(k)
                    + varied * 0.35 * (2.0 * turned - 1.0);
                // (The outer ones further round, the inner curled tighter.)
                let mut spread = span * (1.25 - 0.5 * s) * (1.0 + varied * 0.3 * (2.0 * wider - 1.0));
                let mut shape = self.profile.outline();
                if let Some(own) = self.own(1, k + 1) {
                    rim = (rim * own.length.unwrap_or(1.0)).clamp(CORE * 2.0, 1.6);
                    spread *= own.width.unwrap_or(1.0);
                    turn += own.turn.unwrap_or(0.0).to_radians();
                    shape = own.profile.unwrap_or(self.profile).outline();
                }
                let spread = spread.min(TAU * 0.9);
                let steps = ((spread * rim * reach / 0.35).ceil() as usize).clamp(16, 64);
                let at = |out: f64, angle: f64| grained(pt(a * out * angle.cos(), b * out * angle.sin()));
                let sections: Vec<(Point, Point)> = (0..=steps)
                    .map(|i| {
                        let u = i as f64 / steps as f64;
                        let angle = turn - spread / 2.0 + spread * u;
                        let out = core + (rim - core) * shape.swell(u, self.root_width);
                        (at((out * (1.0 - deep)).max(core), angle), at(out, angle))
                    })
                    .collect();
                let mut ring: Vec<Point> = sections.iter().map(|section| section.0).collect();
                ring.extend(sections.iter().rev().skip(1).map(|section| section.1));
                Blade {
                    root: sections[0].0,
                    way: grained(Point::from_angle(turn)),
                    area: Area::from_rings(&[ring], FillRule::NonZero),
                    sections,
                    notched: false,
                }
            })
            .collect()
    }

    /// A tulip's petals, in its own frame, left to right across its cup:
    /// each from the cup's foot, near the bottom of the head, up and out to
    /// the top, the middle ones broader and the outer ones bent in toward
    /// the middle as its curvature says. And the order they're sewn in:
    /// from the outside in, the middle, in front, last.
    pub(super) fn cup_petals(&self, level: FlowerDetail, made: &mut FlowerMade) -> (Vec<Blade>, Vec<usize>) {
        let (a, b) = (self.width / 2.0, self.height / 2.0);
        let varied = self.varied(level);
        if level == FlowerDetail::Minimal && self.variation > 0.0 {
            made.leave_out(FlowerLeft::Variation);
        }
        let count = self.petals.clamp(CUP_PETALS.0, CUP_PETALS.1);
        let foot = pt(0.0, b * 0.9);
        let edged = self.edged(level, b * self.petal_length, made);
        let blades: Vec<Blade> = (0..count)
            .map(|i| {
                let s = 2.0 * f64::from(i) / f64::from(count - 1) - 1.0;
                let front = 1.0 - s.abs();
                let [shorter, wider] = [1, 2].map(|which| noise(self.seed, i, which));
                let tip = pt(s * a * 0.5, -b * (1.0 - 0.1 * s.abs()) * (1.0 - varied * 0.1 * shorter));
                // (The outer ones from behind the front ones, a little up.)
                let root = foot + pt(s * a * 0.2, -b * 0.12 * s.abs());
                let mut way = (tip - root).normalized();
                let mut long = tip.distance(root) * self.petal_length;
                let mut wide = self.petal_width * a * (0.85 + 0.3 * front) * (1.0 + varied * 0.2 * (2.0 * wider - 1.0));
                let mut shape = self.profile.outline();
                let mut edges = self.edges(edged, i);
                // (Bent in toward the middle.)
                edges.curve = self.curvature * -s;
                if let Some(own) = self.own(1, i + 1) {
                    long *= own.length.unwrap_or(1.0);
                    wide *= own.width.unwrap_or(1.0);
                    way = way.rotated(own.turn.unwrap_or(0.0).to_radians());
                    shape = own.profile.unwrap_or(self.profile).outline();
                }
                Blade::shaped(root, way, long, wide, self.root_width, shape, 0.0, edges)
            })
            .collect();
        let mut order: Vec<usize> = (0..blades.len()).collect();
        let outer = |i: usize| (2.0 * i as f64 / f64::from(count - 1) - 1.0).abs();
        order.sort_by(|i, j| outer(*j).total_cmp(&outer(*i)));
        (blades, order)
    }
}
