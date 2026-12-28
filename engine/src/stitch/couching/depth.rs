//! How deep in a shape each place is, worked out on a grid of places
//! over it: how far from the outline, and the same counted in rows of
//! yarn. A spiral's rings past the first are the lines where that
//! count is a row and a half, two and a half and so on; and where the
//! yarn must go round inside the shape, the way through the middle of
//! its strokes is found over the same places.
//!
//! In a wide shape the count is the distance from the outline: rings a
//! row apart. In a stroke that isn't a whole number of rows across,
//! rings a row apart would leave a strip of bare cloth down its middle
//! or lay one side of the innermost ring on the other. There the rows
//! past the first are counted a little closer than they are, so that
//! the two sides of the innermost ring come out a row apart.

use crate::geom::{Area, Point, distance_to_segment, polyline, pt};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// How many places a row's width is told apart in.
const FINENESS: f64 = 6.0;
/// The most places the grid has, about: over a very large shape
/// they're further apart.
const MOST: f64 = 1.5e6;
/// How many places past the shape the grid goes on, each way.
const MARGIN: usize = 3;
/// A place's nearest outline is looked for from places this many away
/// from where the outline passes.
const SEEDED: isize = 2;
/// A place whose deeper neighbours gain less than this for each
/// millimetre away is on the ridge down the middle of its stroke.
const RIDGE: f64 = 0.5;
/// A stroke no more than this many half rows to its middle has the
/// first ring alone.
const ONE_RING: f64 = 1.05;
/// Rows are let lie this much further apart than a row before a ring
/// more is put in.
const SPREAD: f64 = 1.1;
/// A ring more comes in over this much of a row's count past a whole
/// number of them, and not all at once.
const EASED: f64 = 0.2;
/// A stroke up to so many rows to its middle has its rows closed up
/// in full; from there to [`PLAIN`] by less and less.
const CLOSED_UP: f64 = 3.0;
/// A stroke this many rows to its middle, or more, has rings a row
/// apart and nothing else.
const PLAIN: f64 = 5.0;
/// Within this many rows of the outline a way through the shape counts
/// as longer than it is, the nearer the more: it keeps off the outer
/// rows.
const KEPT_IN: f64 = 1.5;
/// By how much more, at the outline itself.
const DEARER: f64 = 4.0;

/// The eight places round a place: how many across and down each is.
const ROUND: [(isize, isize); 8] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];

/// The places over a shape and how deep each is.
pub(super) struct Depth {
    /// Where the first place is, and how far apart they are.
    origin: Point,
    apart: f64,
    across: usize,
    down: usize,
    /// How far rows of yarn are apart.
    gap: f64,
    /// How far each place is from the outline, mm. Nothing, outside.
    far: Vec<f64>,
    /// The same counted in rows (in mm: a row is `gap`), evened out a
    /// little. Under nothing, outside.
    rows: Vec<f64>,
}

impl Depth {
    /// The depths of `area`, for rows `gap` apart. None, of no area.
    pub(super) fn of(area: &Area, gap: f64) -> Option<Depth> {
        let bounds = area.bounds();
        if bounds.is_empty() || !(bounds.width() > 0.0 && bounds.height() > 0.0) || gap <= 0.0 {
            return None;
        }
        let apart = (gap / FINENESS).max((bounds.width() * bounds.height() / MOST).sqrt());
        let across = (bounds.width() / apart).ceil() as usize + 2 * MARGIN + 1;
        let down = (bounds.height() / apart).ceil() as usize + 2 * MARGIN + 1;
        let origin = bounds.min - pt(apart, apart) * MARGIN as f64;
        let mut depth = Depth {
            origin,
            apart,
            across,
            down,
            gap,
            far: Vec::new(),
            rows: Vec::new(),
        };
        let inside = depth.inside(area);
        depth.far = depth.off_outline(area, &inside);
        let half = depth.strokes(&inside);
        depth.rows = depth.counted(&inside, &half);
        Some(depth)
    }

    fn place(&self, i: usize, j: usize) -> Point {
        self.origin + pt(i as f64, j as f64) * self.apart
    }

    fn at(&self, index: usize) -> Point {
        self.place(index % self.across, index / self.across)
    }

    /// The place `(by.0, by.1)` from place `index`, where there's one.
    fn beside(&self, index: usize, by: (isize, isize)) -> Option<usize> {
        let i = (index % self.across) as isize + by.0;
        let j = (index / self.across) as isize + by.1;
        (i >= 0 && j >= 0 && i < self.across as isize && j < self.down as isize)
            .then(|| j as usize * self.across + i as usize)
    }

    /// Which places are in the shape: along each line of them, those
    /// within a stretch of it.
    fn inside(&self, area: &Area) -> Vec<bool> {
        let mut inside = vec![false; self.across * self.down];
        for j in 0..self.down {
            let y = self.origin.y + j as f64 * self.apart;
            for (from, to) in area.spans_at(y) {
                let first = ((from - self.origin.x) / self.apart).ceil().max(0.0) as usize;
                let last = ((to - self.origin.x) / self.apart).floor();
                if last < 0.0 {
                    continue;
                }
                for i in first..=(last as usize).min(self.across - 1) {
                    inside[j * self.across + i] = true;
                }
            }
        }
        inside
    }

    /// How far each place inside is from the outline. Each place keeps
    /// the point of the outline it's nearest: those beside the outline
    /// are given theirs from the outline's own pieces, and the rest
    /// take the nearest of what their neighbours have, in two sweeps
    /// over the grid each way.
    fn off_outline(&self, area: &Area, inside: &[bool]) -> Vec<f64> {
        let count = self.across * self.down;
        let mut far = vec![f64::INFINITY; count];
        let mut nearest = vec![Point::ZERO; count];
        for ring in area.rings() {
            for k in 0..ring.len() {
                let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                let steps = (a.distance(b) / (self.apart * 0.5)).ceil().max(1.0) as usize;
                for step in 0..=steps {
                    let on = a.lerp(b, step as f64 / steps as f64);
                    let i = ((on.x - self.origin.x) / self.apart).round() as isize;
                    let j = ((on.y - self.origin.y) / self.apart).round() as isize;
                    for dj in -SEEDED..=SEEDED {
                        for di in -SEEDED..=SEEDED {
                            let (i, j) = (i + di, j + dj);
                            if i < 0 || j < 0 || i >= self.across as isize || j >= self.down as isize {
                                continue;
                            }
                            let index = j as usize * self.across + i as usize;
                            let here = self.at(index);
                            let (off, along) = distance_to_segment(here, a, b);
                            if off < far[index] {
                                far[index] = off;
                                nearest[index] = a.lerp(b, along);
                            }
                        }
                    }
                }
            }
        }
        let mut take = |index: usize, from: Option<usize>, far: &mut [f64]| {
            let Some(from) = from.filter(|&from| far[from].is_finite()) else {
                return;
            };
            let off = self.at(index).distance(nearest[from]);
            if off < far[index] - 1e-12 {
                far[index] = off;
                nearest[index] = nearest[from];
            }
        };
        for _ in 0..2 {
            for index in 0..count {
                for by in [(-1, 0), (-1, -1), (0, -1), (1, -1)] {
                    take(index, self.beside(index, by), &mut far);
                }
            }
            for index in (0..count).rev() {
                for by in [(1, 0), (1, 1), (0, 1), (-1, 1)] {
                    take(index, self.beside(index, by), &mut far);
                }
            }
        }
        // (A place on the outline itself is as good as outside.)
        for (far, inside) in far.iter_mut().zip(inside) {
            if !inside || !far.is_finite() || *far < 1e-9 {
                *far = 0.0;
            }
        }
        far
    }

    /// How wide the stroke each place is in is, as half of it: how
    /// deep the ridge is that's come to by going up the steepest way
    /// from the place. The deepest places are seen to first, so each
    /// takes what the place up from it has; a place with none steeper
    /// than [`RIDGE`] up from it is on the ridge itself, which lies
    /// between it and the deepest place beside it.
    fn strokes(&self, inside: &[bool]) -> Vec<f64> {
        let mut order: Vec<usize> = (0..inside.len()).filter(|&index| inside[index]).collect();
        order.sort_by(|&a, &b| self.far[b].total_cmp(&self.far[a]).then(a.cmp(&b)));
        let mut half = vec![0.0; inside.len()];
        for index in order {
            let mut up: Option<(f64, usize)> = None;
            let mut top: Option<(f64, f64)> = None;
            for by in ROUND {
                let Some(other) = self.beside(index, by).filter(|&other| inside[other]) else {
                    continue;
                };
                let step = self.apart * ((by.0 * by.0 + by.1 * by.1) as f64).sqrt();
                let rise = (self.far[other] - self.far[index]) / step;
                if rise > RIDGE && up.is_none_or(|(most, _)| rise > most) {
                    up = Some((rise, other));
                }
                if top.is_none_or(|(most, _)| self.far[other] > most) {
                    top = Some((self.far[other], step));
                }
            }
            half[index] = match (up, top) {
                (Some((_, other)), _) => half[other],
                // (Two places either side of a ridge are as deep
                // between them as the two and the step from one to
                // the other, halved.)
                (None, Some((beside, step))) => ((self.far[index] + beside + step) / 2.0).max(self.far[index]),
                (None, None) => self.far[index],
            };
        }
        half
    }

    /// Each place's depth counted in rows, evened out over the places
    /// round it where they don't agree on which stroke they're in.
    fn counted(&self, inside: &[bool], half: &[f64]) -> Vec<f64> {
        let outside = -self.gap;
        let mut rows: Vec<f64> = (0..inside.len())
            .map(|index| {
                if inside[index] {
                    in_rows(self.far[index], half[index], self.gap)
                } else {
                    outside
                }
            })
            .collect();
        for _ in 0..2 {
            let was = rows.clone();
            for index in (0..inside.len()).filter(|&index| inside[index]) {
                let (mut sum, mut weight) = (was[index] * 4.0, 4.0);
                for by in ROUND {
                    if let Some(other) = self.beside(index, by).filter(|&other| inside[other]) {
                        let share = if by.0 == 0 || by.1 == 0 { 2.0 } else { 1.0 };
                        sum += was[other] * share;
                        weight += share;
                    }
                }
                rows[index] = sum / weight;
            }
        }
        rows
    }

    /// The place in the shape nearest `p`, within a few places of it.
    fn nearest(&self, p: Point) -> Option<usize> {
        let i = ((p.x - self.origin.x) / self.apart).round() as isize;
        let j = ((p.y - self.origin.y) / self.apart).round() as isize;
        let mut found: Option<(f64, usize)> = None;
        for dj in -4..=4isize {
            for di in -4..=4isize {
                let (i, j) = (i + di, j + dj);
                if i < 0 || j < 0 || i >= self.across as isize || j >= self.down as isize {
                    continue;
                }
                let index = j as usize * self.across + i as usize;
                let off = self.at(index).distance(p);
                if self.far[index] > 0.0 && found.is_none_or(|(least, _)| off < least) {
                    found = Some((off, index));
                }
            }
        }
        found.map(|(_, index)| index)
    }

    /// How deep `p` is, counted in rows: what the place nearest it is.
    pub(super) fn rows_at(&self, p: Point) -> f64 {
        self.nearest(p).map_or(0.0, |index| self.rows[index])
    }

    /// The deepest any place is, counted in rows.
    pub(super) fn deepest(&self) -> f64 {
        self.rows.iter().copied().fold(0.0, f64::max)
    }

    /// The closed lines along which the depth counted in rows is
    /// `level`: each a ring, its first point not repeated, and all of
    /// them going the same way round.
    ///
    /// Each square of four places that the line passes through has it
    /// cross two of its sides (or four, where two deeper corners face
    /// each other); from the side it leaves by, the next square takes
    /// it on, until it's back where it began.
    pub(super) fn rings_at(&self, level: f64) -> Vec<Vec<Point>> {
        let over = |i: usize, j: usize| self.rows[j * self.across + i] - level;
        // A square's sides in turn, each by the two places it's
        // between, and what it's known by: twice the number of its
        // first place, and one more for a side that goes down.
        type Side = ((usize, usize), (usize, usize), usize);
        let sides = |i: usize, j: usize| -> [Side; 4] {
            let known = |i: usize, j: usize, goes_down: bool| 2 * (j * self.across + i) + usize::from(goes_down);
            [
                ((i, j), (i + 1, j), known(i, j, false)),
                ((i + 1, j), (i + 1, j + 1), known(i + 1, j, true)),
                ((i + 1, j + 1), (i, j + 1), known(i, j + 1, false)),
                ((i, j + 1), (i, j), known(i, j, true)),
            ]
        };
        const NONE: u32 = u32::MAX;
        let mut onward = vec![NONE; 2 * self.across * self.down];
        let mut crossed = vec![Point::ZERO; 2 * self.across * self.down];
        let mut begun: Vec<usize> = Vec::new();
        for j in 0..self.down - 1 {
            for i in 0..self.across - 1 {
                // Going round the square, the line is come upon where a
                // side goes from shallower to deeper, and left where one
                // goes from deeper to shallower.
                let mut into: Vec<usize> = Vec::new();
                let mut out_of: Vec<usize> = Vec::new();
                for (from, to, known) in sides(i, j) {
                    let (a, b) = (over(from.0, from.1), over(to.0, to.1));
                    if (a > 0.0) == (b > 0.0) {
                        continue;
                    }
                    let along = (a / (a - b)).clamp(0.0, 1.0);
                    crossed[known] = self.place(from.0, from.1).lerp(self.place(to.0, to.1), along);
                    if b > 0.0 {
                        into.push(known);
                    } else {
                        out_of.push(known);
                    }
                }
                match (&into[..], &out_of[..]) {
                    (&[into], &[out_of]) => {
                        onward[out_of] = into as u32;
                        begun.push(out_of);
                    }
                    (&[first, second], &[_, _]) => {
                        // Two deeper corners facing each other: one
                        // deep place through the middle, or two apart.
                        let middle = (over(i, j) + over(i + 1, j) + over(i + 1, j + 1) + over(i, j + 1)) / 4.0;
                        // (Each deeper corner is between the side the
                        // line is come upon at and the one it's left
                        // at: which pair is whose is read from the
                        // order the sides were gone round in.)
                        let pairs = sides(i, j);
                        let order = |known: usize| pairs.iter().position(|side| side.2 == known).unwrap_or(0);
                        let after = |known: usize| {
                            (out_of.iter().copied())
                                .min_by_key(|&left| (order(left) + 4 - order(known)) % 4)
                                .unwrap_or(out_of[0])
                        };
                        // (Left after `first` is the corner `first`
                        // comes upon; apart, the line goes from there
                        // straight back to `first`, and joined, on to
                        // the other.)
                        let (own_first, own_second) = (after(first), after(second));
                        if middle > 0.0 {
                            onward[own_first] = second as u32;
                            onward[own_second] = first as u32;
                        } else {
                            onward[own_first] = first as u32;
                            onward[own_second] = second as u32;
                        }
                        begun.extend([own_first, own_second]);
                    }
                    _ => {}
                }
            }
        }
        let mut rings = Vec::new();
        for first in begun {
            if onward[first] == NONE {
                continue;
            }
            let mut ring: Vec<Point> = Vec::new();
            let mut side = first;
            while onward[side] != NONE {
                ring.push(crossed[side]);
                let next = onward[side] as usize;
                onward[side] = NONE;
                side = next;
            }
            if side != first || ring.len() < 3 {
                continue;
            }
            // Without the points that the grid alone put in it.
            let mut round = polyline::simplify(&polyline::closed(&ring), self.apart * 0.2);
            round.pop();
            if round.len() < 3 {
                continue;
            }
            if polyline::signed_area(&round) < 0.0 {
                round.reverse();
            }
            rings.push(round);
        }
        rings
    }

    /// A way from `a` to `b` through the shape that keeps to the
    /// middle of its strokes, off the rows nearest the outline: the
    /// points after `a`, `b` the last. It's the shortest over the
    /// places of the grid, a stretch near the outline counted as
    /// longer than it is, and then made of as few straight pieces as
    /// `straight` (whether a line between two points stays in the
    /// shape) allows. None, where there's no way inside the shape.
    pub(super) fn way(&self, a: Point, b: Point, straight: impl Fn(Point, Point) -> bool) -> Option<Vec<Point>> {
        let (from, to) = (self.nearest(a)?, self.nearest(b)?);
        let dear = |index: usize| 1.0 + DEARER * (1.0 - self.far[index] / (KEPT_IN * self.gap)).max(0.0);
        let mut cost = vec![f64::INFINITY; self.far.len()];
        let mut back = vec![usize::MAX; self.far.len()];
        // (A cost is never under nothing, so its bits are in its order.)
        let mut open: BinaryHeap<Reverse<(u64, usize)>> = BinaryHeap::new();
        cost[from] = 0.0;
        open.push(Reverse((0f64.to_bits(), from)));
        while let Some(Reverse((bits, index))) = open.pop() {
            if index == to {
                break;
            }
            if f64::from_bits(bits) > cost[index] {
                continue;
            }
            for by in ROUND {
                let Some(other) = self.beside(index, by).filter(|&other| self.far[other] > 0.0) else {
                    continue;
                };
                let step = ((by.0 * by.0 + by.1 * by.1) as f64).sqrt();
                let through = cost[index] + step * (dear(index) + dear(other)) / 2.0;
                if through < cost[other] {
                    cost[other] = through;
                    back[other] = index;
                    open.push(Reverse((through.to_bits(), other)));
                }
            }
        }
        if to != from && back[to] == usize::MAX {
            return None;
        }
        let mut places = vec![to];
        while let Some(&index) = places.last().filter(|&&index| index != from) {
            places.push(back[index]);
        }
        places.reverse();
        let mut through: Vec<Point> = vec![a];
        through.extend(places.iter().map(|&index| self.at(index)));
        through.push(b);
        // The grid's steps taken out, then as straight as stays inside.
        let through = polyline::simplify(&through, self.apart * 0.75);
        let mut way = Vec::new();
        let mut at = 0;
        while at + 1 < through.len() {
            let mut next = at + 1;
            while next + 1 < through.len() && straight(through[at], through[next + 1]) {
                next += 1;
            }
            way.push(through[next]);
            at = next;
        }
        Some(way)
    }
}

/// A depth of `far` mm in a stroke `half` mm from its edge to its
/// middle, counted in rows `gap` apart (and given in mm: `gap` to a
/// row). To the first row, half a row in, it's the depth itself. Past
/// it, where the stroke is narrow, the rows are counted `closer` than
/// a row apart: as many rings a side as keep them no more than
/// [`SPREAD`] of a row apart, spaced to bring the two sides of the
/// innermost a row of theirs apart.
fn in_rows(far: f64, half: f64, gap: f64) -> f64 {
    let first = gap / 2.0;
    if far <= first || half <= first * ONE_RING {
        return far;
    }
    let across = half / gap;
    // Rings a side: the fewest that keep the rows that near, the next
    // one coming in little by little.
    let fewest = (across - 0.5) / SPREAD + 0.5;
    let rings = (fewest.floor() + ((fewest - fewest.floor()) / EASED).clamp(0.0, 1.0)).max(1.0);
    let closer = (half - first) / (rings - 0.5);
    // (Less and less so, the wider the stroke.)
    let plain = ((across - CLOSED_UP) / (PLAIN - CLOSED_UP)).clamp(0.0, 1.0);
    let apart = closer + (gap - closer) * plain;
    first + (far - first) * gap / apart
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::FillRule;

    fn rect(wide: f64, high: f64) -> Area {
        Area::from_rings(
            &[vec![pt(0.0, 0.0), pt(wide, 0.0), pt(wide, high), pt(0.0, high)]],
            FillRule::EvenOdd,
        )
    }

    #[test]
    fn a_place_is_as_deep_as_its_far_from_the_outline() {
        let depth = Depth::of(&rect(40.0, 30.0), 1.8).unwrap();
        let mut seen = 0;
        for index in 0..depth.far.len() {
            let at = depth.at(index);
            let due = at.x.min(40.0 - at.x).min(at.y).min(30.0 - at.y);
            if due > 0.0 {
                seen += 1;
                assert!(
                    (depth.far[index] - due).abs() < 1e-6,
                    "{at:?}: {} for {due}",
                    depth.far[index]
                );
            } else {
                assert_eq!(depth.far[index], 0.0, "{at:?}");
            }
        }
        assert!(seen > 10_000, "{seen}");
        // Round a hole and in a corner that points in, too: from the
        // nearest of the outline, which is a corner of it there.
        let holed = Area::from_rings(
            &[
                vec![pt(0.0, 0.0), pt(40.0, 0.0), pt(40.0, 40.0), pt(0.0, 40.0)],
                vec![pt(15.0, 15.0), pt(25.0, 15.0), pt(25.0, 25.0), pt(15.0, 25.0)],
            ],
            FillRule::EvenOdd,
        );
        let depth = Depth::of(&holed, 1.8).unwrap();
        let near = depth.nearest(pt(10.0, 10.0)).unwrap();
        let at = depth.at(near);
        let due = at.distance(pt(15.0, 15.0)).min(at.x).min(at.y);
        assert!((depth.far[near] - due).abs() < 1e-6, "{} for {due}", depth.far[near]);
        assert_eq!(depth.rows_at(pt(20.0, 20.0)), 0.0);
    }

    #[test]
    fn rows_are_counted_closer_in_a_narrow_stroke_and_as_they_are_in_a_wide_one() {
        let gap = 1.8;
        // To the first row, and anywhere in a wide stroke: as it is.
        assert_eq!(in_rows(0.5, 3.0, gap), 0.5);
        assert_eq!(in_rows(4.0, 9.0, gap), 4.0);
        assert_eq!(in_rows(7.3, 20.0, gap), 7.3);
        // A stroke hardly over a row wide: the first ring alone.
        assert!(in_rows(0.94, 0.94, gap) < 1.5 * gap);
        // 3 mm to its middle: two rings a side, the second 1.4 mm on
        // from the first, and the middle two rows deep.
        assert!((in_rows(2.3, 3.0, gap) - 1.5 * gap).abs() < 1e-9);
        assert!((in_rows(3.0, 3.0, gap) - 2.0 * gap).abs() < 1e-9);
        // A ring more comes in little by little as a stroke widens,
        // and nowhere all at once.
        for hundredth in 100..900 {
            let half = f64::from(hundredth) / 100.0;
            let (here, next) = (in_rows(half, half, gap), in_rows(half + 0.01, half + 0.01, gap));
            assert!((next - here).abs() < 0.1, "{half}: {here} to {next}");
        }
    }

    #[test]
    fn the_line_at_a_depth_is_a_ring_that_far_inside() {
        let depth = Depth::of(&rect(40.0, 40.0), 1.8).unwrap();
        for level in [2.7, 4.5, 9.9] {
            let rings = depth.rings_at(level);
            assert_eq!(rings.len(), 1, "{level}");
            for p in &rings[0] {
                let far = p.x.min(40.0 - p.x).min(p.y).min(40.0 - p.y);
                assert!((far - level).abs() < 0.12, "{level}: {p:?}");
            }
            assert!(polyline::signed_area(&rings[0]) > 0.0);
            let side = 40.0 - 2.0 * level;
            assert!(
                (polyline::signed_area(&rings[0]) - side * side).abs() < side * 0.5,
                "{level}"
            );
        }
        assert!(depth.rings_at(25.0).is_empty());
        assert!((depth.deepest() - 20.0).abs() < 0.5);
    }

    #[test]
    fn a_way_through_a_bend_keeps_to_the_middle_of_the_stroke() {
        // An L, 10 mm wide: from the end of one arm to the end of the other.
        let ell = Area::from_rings(
            &[vec![
                pt(0.0, 0.0),
                pt(10.0, 0.0),
                pt(10.0, 30.0),
                pt(40.0, 30.0),
                pt(40.0, 40.0),
                pt(0.0, 40.0),
            ]],
            FillRule::EvenOdd,
        );
        let depth = Depth::of(&ell, 1.8).unwrap();
        let inside = |a: Point, b: Point| ell.contains_segment(a, b, 0.45);
        let (a, b) = (pt(5.0, 2.0), pt(38.0, 35.0));
        let way = depth.way(a, b, inside).unwrap();
        assert_eq!(*way.last().unwrap(), b);
        let mut all = vec![a];
        all.extend(way);
        for step in all.windows(2) {
            assert!(inside(step[0], step[1]), "{step:?}");
        }
        assert!(polyline::length(&all) < 75.0, "{}", polyline::length(&all));
        assert!(all.len() <= 6, "{all:?}");
        // No way to a place in another part.
        let two = Area::from_rings(
            &[
                vec![pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0), pt(0.0, 10.0)],
                vec![pt(20.0, 0.0), pt(30.0, 0.0), pt(30.0, 10.0), pt(20.0, 10.0)],
            ],
            FillRule::EvenOdd,
        );
        let depth = Depth::of(&two, 1.8).unwrap();
        assert!(depth.way(pt(5.0, 5.0), pt(25.0, 5.0), |_, _| false).is_none());
    }
}
