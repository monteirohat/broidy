//! Carrying the thread from one piece of an object to the next without
//! cutting it, where the object's own stitches hide it.
//!
//! The thread goes straight where that stays on the object's cloth.
//! Where it doesn't, it goes round: along the inside of the outline (or
//! of a hole), stepping from one to another where they're in sight of
//! each other, by the shortest such way.

use crate::geom::polyline;
use crate::geom::{Area, Point, segment_intersection};
use crate::stitch::running;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// The stitch length of carried thread, mm.
pub const TRAVEL_LENGTH: f64 = 3.0;
/// How far inside an outline the thread is carried round it, mm.
const EDGE_INSET: f64 = 0.6;
/// How far past the outline still counts as on the object's cloth, mm:
/// pull carries the ends of its rows a little past.
const REACH: f64 = 0.5;
/// The furthest thread is carried, mm: past that it's cut.
pub const MAX_TRAVEL: f64 = 60.0;
/// How many places on the way round each end of a route is tried from.
const ENTRIES: usize = 6;
/// How many of the nearest places are looked at to find those.
const ENTRY_TRIES: usize = 48;
/// A part of an object with more outlines than this (a sieve) has its
/// holes joined only to its outer edge, not each to each.
const MANY_RINGS: usize = 16;

/// The places thread can be carried within an object.
pub struct Ground {
    /// The object's cloth, and a little past its edge.
    area: Area,
    /// The bounds of each separate part of it.
    parts: Vec<crate::geom::Rect>,
    /// The edges of `area`, for testing a straight way against.
    walls: Vec<(Point, Point)>,
    /// The corners of the ways round, just inside each outline.
    nodes: Vec<Point>,
    /// For each node, the nodes that can be gone to from it, and how far.
    links: Vec<Vec<(usize, f64)>>,
}

impl Ground {
    pub fn new(area: &Area) -> Ground {
        let reach = area.offset(REACH);
        let walls = reach
            .rings()
            .flat_map(|r| (0..r.len()).map(move |i| (r[i], r[(i + 1) % r.len()])))
            .collect();
        let mut ground = Ground {
            parts: reach.polygons.iter().map(|polygon| polygon.bounds()).collect(),
            area: reach,
            walls,
            nodes: Vec::new(),
            links: Vec::new(),
        };
        for polygon in &area.offset(-EDGE_INSET).polygons {
            // Each ring's nodes, as the range of their places in `nodes`.
            let mut rings: Vec<std::ops::Range<usize>> = Vec::new();
            for ring in polygon.rings() {
                // Thinned out, but by less than the room there is
                // between the way round and the edge of the cloth.
                let mut thin = polyline::simplify(&polyline::closed(ring), 0.2);
                thin.pop();
                if thin.len() < 3 {
                    continue;
                }
                let first = ground.nodes.len();
                let n = thin.len();
                ground.nodes.extend(&thin);
                ground.links.resize(first + n, Vec::new());
                for i in 0..n {
                    let (a, b) = (first + i, first + (i + 1) % n);
                    let d = thin[i].distance(thin[(i + 1) % n]);
                    ground.links[a].push((b, d));
                    ground.links[b].push((a, d));
                }
                rings.push(first..first + n);
            }
            // From one way round to another where they come closest, if
            // that's a straight way over the object's cloth.
            for i in 0..rings.len() {
                for j in i + 1..rings.len() {
                    if rings.len() > MANY_RINGS && i != 0 {
                        continue;
                    }
                    let mut best: Option<(f64, usize, usize)> = None;
                    for a in rings[i].clone() {
                        for b in rings[j].clone() {
                            let d = ground.nodes[a].distance(ground.nodes[b]);
                            if best.is_none_or(|x| d < x.0) {
                                best = Some((d, a, b));
                            }
                        }
                    }
                    if let Some((d, a, b)) = best
                        && ground.clear(ground.nodes[a], ground.nodes[b])
                    {
                        ground.links[a].push((b, d));
                        ground.links[b].push((a, d));
                    }
                }
            }
        }
        ground
    }

    /// Whether the straight line from `a` to `b` stays on the cloth.
    fn clear(&self, a: Point, b: Point) -> bool {
        self.area.contains(a.midpoint(b))
            && self.area.contains(a)
            && self.area.contains(b)
            && !self
                .walls
                .iter()
                .any(|&(p, q)| segment_intersection(a, b, p, q).is_some())
    }

    /// The nodes in sight of `p`, nearest first, with how far each is.
    fn entries(&self, p: Point) -> Vec<(usize, f64)> {
        let mut near: Vec<(usize, f64)> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (i, p.distance(*n)))
            .collect();
        near.sort_by(|a, b| a.1.total_cmp(&b.1));
        near.into_iter()
            .take(ENTRY_TRIES)
            .filter(|&(i, _)| self.clear(p, self.nodes[i]))
            .take(ENTRIES)
            .collect()
    }

    /// The needle points between `from` and `to` (neither included) that
    /// carry the thread from one to the other out of sight; None when
    /// there's no such way, and the thread has to be cut.
    pub fn route(&self, from: Point, to: Point) -> Option<Vec<Point>> {
        if from.distance(to) > MAX_TRAVEL {
            return None;
        }
        // No way from one separate part of the cloth to another, nor
        // from or to a place that's on none: said before it's looked for.
        let part = |p: Point| {
            (self.area.polygons.iter().zip(&self.parts))
                .position(|(polygon, bounds)| bounds.contains(p) && polygon.contains(p))
        };
        match (part(from), part(to)) {
            (Some(a), Some(b)) if a == b => {}
            _ => return None,
        }
        if self.clear(from, to) {
            return Some(inner(&running::run(&[from, to], TRAVEL_LENGTH)));
        }
        let mut line = self.way_round(from, to)?;
        // Corners that can be cut are: the way round the outline is a
        // way, not a rule.
        let mut i = 0;
        while i + 2 < line.len() {
            if self.clear(line[i], line[i + 2]) {
                line.remove(i + 1);
            } else {
                i += 1;
            }
        }
        if polyline::length(&line) > MAX_TRAVEL {
            return None;
        }
        Some(inner(&running::run(&line, TRAVEL_LENGTH)))
    }

    /// The shortest way from `from` to `to` over the nodes (Dijkstra).
    fn way_round(&self, from: Point, to: Point) -> Option<Vec<Point>> {
        #[derive(PartialEq)]
        struct Reached(f64, usize);
        impl Eq for Reached {}
        impl PartialOrd for Reached {
            fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
                Some(self.cmp(o))
            }
        }
        impl Ord for Reached {
            // The nearest first out of the heap.
            fn cmp(&self, o: &Self) -> Ordering {
                o.0.total_cmp(&self.0)
            }
        }
        let exits: Vec<(usize, f64)> = self.entries(to);
        if exits.is_empty() {
            return None;
        }
        let mut exit_cost = vec![f64::INFINITY; self.nodes.len()];
        for &(i, d) in &exits {
            exit_cost[i] = d;
        }
        let mut cost = vec![f64::INFINITY; self.nodes.len()];
        let mut came: Vec<Option<usize>> = vec![None; self.nodes.len()];
        let mut heap = BinaryHeap::new();
        for (i, d) in self.entries(from) {
            cost[i] = d;
            heap.push(Reached(d, i));
        }
        let mut best: Option<(f64, usize)> = None;
        while let Some(Reached(d, i)) = heap.pop() {
            if d > cost[i] || d > MAX_TRAVEL || best.is_some_and(|b| d >= b.0) {
                continue;
            }
            if exit_cost[i].is_finite() && best.is_none_or(|b| d + exit_cost[i] < b.0) {
                best = Some((d + exit_cost[i], i));
            }
            for &(j, step) in &self.links[i] {
                if d + step < cost[j] {
                    cost[j] = d + step;
                    came[j] = Some(i);
                    heap.push(Reached(d + step, j));
                }
            }
        }
        let (_, mut at) = best?;
        let mut line = vec![to, self.nodes[at]];
        while let Some(prev) = came[at] {
            line.push(self.nodes[prev]);
            at = prev;
        }
        line.push(from);
        line.reverse();
        Some(line)
    }
}

fn inner(points: &[Point]) -> Vec<Point> {
    if points.len() <= 2 {
        Vec::new()
    } else {
        points[1..points.len() - 1].to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{FillRule, Rect, pt};

    /// A U: two arms joined along the bottom.
    fn u_shape() -> Area {
        Area::from_rings(
            &[vec![
                pt(0.0, 0.0),
                pt(10.0, 0.0),
                pt(10.0, 20.0),
                pt(20.0, 20.0),
                pt(20.0, 0.0),
                pt(30.0, 0.0),
                pt(30.0, 30.0),
                pt(0.0, 30.0),
            ]],
            FillRule::NonZero,
        )
    }

    fn check(area: &Area, from: Point, to: Point, way: &[Point]) -> f64 {
        let mut line = vec![from];
        line.extend(way);
        line.push(to);
        for w in line.windows(2) {
            assert!(w[0].distance(w[1]) <= TRAVEL_LENGTH + 1e-9);
            assert!(area.contains(w[0].midpoint(w[1])), "{w:?}");
        }
        polyline::length(&line)
    }

    #[test]
    fn straight_across_where_that_stays_inside() {
        let g = Ground::new(&u_shape());
        let way = g.route(pt(2.0, 25.0), pt(28.0, 25.0)).unwrap();
        assert!(way.iter().all(|p| (p.y - 25.0).abs() < 1e-9));
        assert_eq!(way.len(), 8);
    }

    #[test]
    fn round_the_outline_where_straight_would_cross_open_cloth() {
        let area = u_shape();
        let g = Ground::new(&area);
        // From the top of one arm to the top of the other: the gap between them is open.
        let (from, to) = (pt(9.5, 1.0), pt(20.5, 1.0));
        let way = g.route(from, to).unwrap();
        // Down one arm, across under the gap, up the other: about 19 + 11 + 19.
        let length = check(&area, from, to, &way);
        assert!((length - 50.0).abs() < 3.0, "{length}");
    }

    #[test]
    fn from_the_outline_to_a_hole_and_round_it() {
        let ring = |r: Rect| vec![r.min, pt(r.max.x, r.min.y), r.max, pt(r.min.x, r.max.y)];
        let area = Area::from_rings(
            &[
                ring(Rect::new(pt(0.0, 0.0), pt(30.0, 30.0))),
                ring(Rect::new(pt(10.0, 10.0), pt(20.0, 20.0))),
            ],
            FillRule::EvenOdd,
        );
        let g = Ground::new(&area);
        // From the left edge of the hole to its right edge: straight is across the hole.
        let (from, to) = (pt(9.8, 15.0), pt(20.2, 15.0));
        let way = g.route(from, to).unwrap();
        let length = check(&area, from, to, &way);
        assert!(length > 20.0 && length < 26.0, "{length}");
        // From the outer edge to the far side of the hole.
        let (from, to) = (pt(0.0, 15.0), pt(20.2, 15.0));
        let way = g.route(from, to).unwrap();
        check(&area, from, to, &way);
    }

    #[test]
    fn too_far_or_off_the_cloth_is_a_cut() {
        let wide = Area::rect(Rect::new(pt(0.0, 0.0), pt(200.0, 10.0)));
        assert!(Ground::new(&wide).route(pt(1.0, 5.0), pt(199.0, 5.0)).is_none());
        // In the open, between the arms.
        assert!(Ground::new(&u_shape()).route(pt(15.0, 5.0), pt(15.0, 10.0)).is_none());
        // Two separate parts: no way from one to the other.
        let apart = Area::rect(Rect::new(pt(0.0, 0.0), pt(10.0, 10.0)))
            .union(&Area::rect(Rect::new(pt(15.0, 0.0), pt(25.0, 10.0))));
        assert!(Ground::new(&apart).route(pt(9.0, 5.0), pt(16.0, 5.0)).is_none());
    }
}
