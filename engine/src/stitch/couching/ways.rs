//! Ways for the yarn from one place in a shape to another, and the
//! lines of yarn made by going from each piece that's laid to the
//! next. The yarn lies wherever the needle goes, so every way keeps
//! inside the shape; and each new line of yarn is a stop of the
//! machine, so a new one is begun only where there's no way at all.

use super::depth::Depth;
use crate::geom::polyline::{self, Measured};
use crate::geom::{Area, FillRule, Point};

/// A straight way is looked at this often along it, in rows' gaps.
const LOOKED: f64 = 0.25;
/// An outline is read without detail finer than this, in rows' gaps:
/// far finer than the yarn, and every way is held against every piece
/// of it.
const DETAIL: f64 = 0.03;
/// An outline with no more points than this is read as it is.
const PLAIN: usize = 48;

/// The ways there are in one shape.
pub(super) struct Ways<'a> {
    /// The shape, without its outline's finest detail.
    shape: Area,
    /// How often along a straight way it's looked at, mm.
    step: f64,
    /// The lines half a row inside its outline, each back at its start.
    inset: Vec<Vec<Point>>,
    /// The shape's depths, where a way may go through the middle of
    /// its strokes.
    depth: Option<&'a Depth>,
}

impl<'a> Ways<'a> {
    /// The ways in `area`, for rows `gap` apart.
    pub(super) fn of(area: &Area, gap: f64) -> Ways<'a> {
        let rings: Vec<Vec<Point>> = (area.rings())
            .map(|ring| {
                if ring.len() <= PLAIN {
                    return ring.clone();
                }
                let mut less = polyline::simplify(&polyline::closed(ring), gap * DETAIL);
                less.pop();
                less
            })
            .collect();
        let less = Area::from_rings(&rings, FillRule::EvenOdd);
        let shape = if less.polygons.len() == area.polygons.len() {
            less
        } else {
            area.clone()
        };
        let inset = (area.offset(-gap / 2.0).rings())
            .filter(|ring| ring.len() >= 3)
            .map(|ring| polyline::closed(ring))
            .collect();
        Ways {
            shape,
            step: gap * LOOKED,
            inset,
            depth: None,
        }
    }

    /// The same, a way that can't be straight going through the middle
    /// of the shape's strokes where it can, by `depth`, before it's
    /// taken along the outline.
    pub(super) fn through(mut self, depth: &'a Depth) -> Ways<'a> {
        self.depth = Some(depth);
        self
    }

    /// Whether the straight line from `a` to `b` stays in the shape.
    pub(super) fn inside(&self, a: Point, b: Point) -> bool {
        self.shape.contains_segment(a, b, self.step)
    }

    /// The way from `a` to `b`: the points after `a`, `b` the last.
    /// Straight, where that stays in the shape; else through the
    /// middle of its strokes, where its depths are had; else along the
    /// line half a row inside its outline, the shorter way round.
    /// None: there's no way inside the shape.
    pub(super) fn way(&self, a: Point, b: Point) -> Option<Vec<Point>> {
        if a.distance(b) < 1e-9 {
            return Some(Vec::new());
        }
        if self.inside(a, b) {
            return Some(vec![b]);
        }
        if let Some(way) = self.depth.and_then(|depth| depth.way(a, b, |p, q| self.inside(p, q))) {
            return Some(way);
        }
        let mut best: Option<(f64, Vec<Point>)> = None;
        for ring in &self.inset {
            let (Some(from), Some(to)) = (polyline::nearest(ring, a), polyline::nearest(ring, b)) else {
                continue;
            };
            if !self.inside(a, from.point) || !self.inside(to.point, b) {
                continue;
            }
            let round = Measured::new(ring);
            let whole = round.length();
            for forward in [true, false] {
                // (Past the ring's own start, where it has to be.)
                let mut along = match (forward, to.along >= from.along) {
                    (true, true) | (false, false) => round.slice(from.along, to.along),
                    (true, false) => {
                        let mut on = round.slice(from.along, whole);
                        on.extend(round.slice(0.0, to.along));
                        on
                    }
                    (false, true) => {
                        let mut on = round.slice(from.along, 0.0);
                        on.extend(round.slice(whole, to.along));
                        on
                    }
                };
                along.push(b);
                let long = a.distance(along[0]) + polyline::length(&along);
                if best.as_ref().is_none_or(|(least, _)| long < *least - 1e-9) {
                    best = Some((long, along));
                }
            }
        }
        best.map(|(_, mut way)| {
            way.dedup_by(|next, last| next.distance(*last) < 1e-6);
            if way.first().is_some_and(|first| first.distance(a) < 1e-6) {
                way.remove(0);
            }
            way
        })
    }

    /// How long the way from `a` to `b` is. None: there's none.
    pub(super) fn long(&self, a: Point, b: Point) -> Option<f64> {
        let way = self.way(a, b)?;
        let mut from = a;
        let mut long = 0.0;
        for to in way {
            long += from.distance(to);
            from = to;
        }
        Some(long)
    }
}

/// Lines of yarn being made: each piece laid is gone to from where the
/// yarn is by a way inside the shape, and a new line is begun only
/// where there's none.
pub(super) struct Chain<'w, 'a> {
    ways: &'w Ways<'a>,
    /// Each line, once it's ended, goes back to the point it began at.
    home: bool,
    lines: Vec<Vec<Point>>,
    line: Vec<Point>,
}

impl<'w, 'a> Chain<'w, 'a> {
    pub(super) fn new(ways: &'w Ways<'a>, home: bool) -> Self {
        Chain {
            ways,
            home,
            lines: Vec::new(),
            line: Vec::new(),
        }
    }

    /// Where the yarn is.
    pub(super) fn here(&self) -> Option<Point> {
        self.line.last().copied().or_else(|| self.lines.last()?.last().copied())
    }

    fn put(&mut self, p: Point) {
        if self.line.last().is_none_or(|last| last.distance(p) > 1e-6) {
            self.line.push(p);
        }
    }

    /// The line being made is ended: brought home where lines are, and
    /// kept if there's any length to it.
    fn end(&mut self) {
        if self.home
            && let (Some(&first), Some(&last)) = (self.line.first(), self.line.last())
            && self.line.len() >= 2
        {
            if first.distance(last) > 1e-6
                && let Some(way) = self.ways.way(last, first)
            {
                for p in way {
                    self.put(p);
                }
            }
            // (On the very point, not a hair off it.)
            if let Some(last) = self.line.last_mut().filter(|last| last.distance(first) <= 1e-6) {
                *last = first;
            }
        }
        let line = std::mem::take(&mut self.line);
        if line.len() >= 2 {
            self.lines.push(line);
        }
    }

    /// The yarn goes on to `p`.
    pub(super) fn to(&mut self, p: Point) {
        let Some(&from) = self.line.last() else {
            self.line.push(p);
            return;
        };
        match self.ways.way(from, p) {
            Some(way) => {
                for q in way {
                    self.put(q);
                }
            }
            None => {
                self.end();
                self.line.push(p);
            }
        }
    }

    /// The yarn goes to where `piece` begins and along it.
    pub(super) fn along(&mut self, piece: &[Point]) {
        let Some((&first, rest)) = piece.split_first() else {
            return;
        };
        self.to(first);
        for &p in rest {
            self.put(p);
        }
    }

    /// The lines made.
    pub(super) fn done(mut self) -> Vec<Vec<Point>> {
        self.end();
        self.lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;

    fn ell() -> Area {
        Area::from_rings(
            &[vec![
                pt(0.0, 0.0),
                pt(10.0, 0.0),
                pt(10.0, 30.0),
                pt(40.0, 30.0),
                pt(40.0, 40.0),
                pt(0.0, 40.0),
            ]],
            FillRule::EvenOdd,
        )
    }

    #[test]
    fn a_way_is_straight_where_that_stays_inside_and_round_the_inside_of_the_outline_where_not() {
        let ell = ell();
        let ways = Ways::of(&ell, 2.0);
        assert_eq!(ways.way(pt(5.0, 5.0), pt(5.0, 35.0)), Some(vec![pt(5.0, 35.0)]));
        assert_eq!(ways.way(pt(5.0, 5.0), pt(5.0, 5.0)), Some(Vec::new()));
        // Round the corner that points in: along the line a millimetre
        // inside the outline, the shorter way.
        let (a, b) = (pt(8.0, 3.0), pt(37.0, 32.0));
        let way = ways.way(a, b).unwrap();
        assert_eq!(*way.last().unwrap(), b);
        let mut all = vec![a];
        all.extend(way);
        assert!(all.windows(2).all(|step| ways.inside(step[0], step[1])), "{all:?}");
        let long = polyline::length(&all);
        assert!(long > 41.0 && long < 62.0, "{long}");
        assert!((ways.long(a, b).unwrap() - long).abs() < 1e-9);
        // And none out of the shape.
        assert_eq!(ways.way(a, pt(30.0, 10.0)), None);
    }

    #[test]
    fn a_new_line_of_yarn_is_begun_only_where_theres_no_way_and_a_line_is_brought_home_where_asked() {
        let two = Area::from_rings(
            &[
                vec![pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0), pt(0.0, 10.0)],
                vec![pt(20.0, 0.0), pt(30.0, 0.0), pt(30.0, 10.0), pt(20.0, 10.0)],
            ],
            FillRule::EvenOdd,
        );
        let ways = Ways::of(&two, 2.0);
        let mut chain = Chain::new(&ways, false);
        chain.along(&[pt(2.0, 2.0), pt(8.0, 2.0)]);
        chain.along(&[pt(8.0, 8.0), pt(2.0, 8.0)]);
        chain.along(&[pt(22.0, 2.0), pt(28.0, 2.0)]);
        assert_eq!(chain.here(), Some(pt(28.0, 2.0)));
        assert_eq!(
            chain.done(),
            vec![
                vec![pt(2.0, 2.0), pt(8.0, 2.0), pt(8.0, 8.0), pt(2.0, 8.0)],
                vec![pt(22.0, 2.0), pt(28.0, 2.0)],
            ]
        );
        let mut chain = Chain::new(&ways, true);
        chain.along(&[pt(2.0, 2.0), pt(8.0, 2.0)]);
        chain.along(&[pt(8.0, 8.0), pt(2.0, 8.0)]);
        chain.along(&[pt(22.0, 2.0), pt(28.0, 2.0)]);
        let lines = chain.done();
        assert_eq!(
            lines[0],
            vec![pt(2.0, 2.0), pt(8.0, 2.0), pt(8.0, 8.0), pt(2.0, 8.0), pt(2.0, 2.0)]
        );
        assert_eq!(lines[1], vec![pt(22.0, 2.0), pt(28.0, 2.0), pt(22.0, 2.0)]);
    }
}
