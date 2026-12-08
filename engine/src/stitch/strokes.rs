//! Strokes that touch, sewn as one length of thread.
//!
//! A letter drawn in single strokes (a stem and a crossbar, a bowl
//! against a stem) would be cut between each stroke and the next. Here
//! the strokes are joined where they meet into a net, and the net is
//! walked: along every stroke once, and back over one already sewn only
//! where there's no other way to the rest.

use crate::geom::polyline::{self, Measured};
use crate::geom::{Point, Rect, segment_intersection};
use std::collections::BinaryHeap;

/// A stretch of a stroke between two places where strokes meet (or end).
struct Edge {
    /// The nodes it runs between.
    a: usize,
    b: usize,
    /// Its points, from `a` to `b`.
    line: Vec<Point>,
    long: f64,
}

/// The strokes of `lines`, each a list of points (a closed one with its
/// first repeated at the end), as few lines as they can be sewn in: one
/// for every set of strokes that touch. Strokes count as touching when
/// they cross, or when one comes within `reach` of another.
pub fn joined(lines: &[Vec<Point>], reach: f64) -> Vec<Vec<Point>> {
    let lines: Vec<&Vec<Point>> = lines.iter().filter(|l| l.len() >= 2).collect();
    let (nodes, edges) = net(&lines, reach);
    let mut at: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    for (e, edge) in edges.iter().enumerate() {
        at[edge.a].push(e);
        if edge.b != edge.a {
            at[edge.b].push(e);
        }
    }
    // (A stroke from a node back to itself counts twice at it.)
    let degree = |n: usize| {
        at[n]
            .iter()
            .map(|&e| if edges[e].a == edges[e].b { 2 } else { 1 })
            .sum::<usize>()
    };
    // Begun at a loose end where there is one, so nothing need be gone
    // back over to finish there; and of those, the leftmost.
    let mut starts: Vec<usize> = (0..nodes.len()).collect();
    starts.sort_by(|&m, &n| {
        (degree(m) % 2 == 0, degree(m) != 1)
            .cmp(&(degree(n) % 2 == 0, degree(n) != 1))
            .then(nodes[m].x.total_cmp(&nodes[n].x))
            .then(nodes[m].y.total_cmp(&nodes[n].y))
    });
    let mut sewn = vec![false; edges.len()];
    let mut out = Vec::new();
    for start in starts {
        if at[start].iter().all(|&e| sewn[e]) {
            continue;
        }
        let mut line: Vec<Point> = vec![nodes[start]];
        let mut here = start;
        loop {
            let open: Vec<usize> = at[here].iter().copied().filter(|&e| !sewn[e]).collect();
            if open.is_empty() {
                // Back over what's sewn to the nearest place with more to sew.
                let Some(way) = way_back(here, &edges, &at, &sewn) else {
                    break;
                };
                for (e, to) in way {
                    go(&mut line, &edges[e], to);
                    here = to;
                }
                continue;
            }
            // Of the strokes that lead on from here: one that can be
            // come back from another way before one that can't (it's
            // then sewn last, and never gone back over), and of those
            // that can't, the one with least beyond it first.
            let next = open
                .iter()
                .map(|&e| {
                    let other = if edges[e].a == here { edges[e].b } else { edges[e].a };
                    let (comes_back, beyond) = beyond(other, here, e, &edges, &at, &sewn);
                    (
                        !comes_back,
                        if comes_back {
                            edges[e].long
                        } else {
                            beyond + edges[e].long
                        },
                        e,
                        other,
                    )
                })
                .min_by(|x, y| x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)))
                .expect("there is one");
            sewn[next.2] = true;
            go(&mut line, &edges[next.2], next.3);
            here = next.3;
        }
        if line.len() >= 2 {
            out.push(line);
        }
    }
    out
}

/// Along `edge` to its end at node `to`.
fn go(line: &mut Vec<Point>, edge: &Edge, to: usize) {
    let forward = edge.b == to;
    let points: Box<dyn Iterator<Item = &Point>> = if forward {
        Box::new(edge.line.iter())
    } else {
        Box::new(edge.line.iter().rev())
    };
    for &p in points {
        if line.last().is_none_or(|l| l.distance(p) > 1e-9) {
            line.push(p);
        }
    }
}

/// From node `from`, over strokes not yet sewn and without stroke
/// `without`: whether node `home` is reached, and how much there is to
/// sew that way.
fn beyond(from: usize, home: usize, without: usize, edges: &[Edge], at: &[Vec<usize>], sewn: &[bool]) -> (bool, f64) {
    let mut seen_nodes = vec![false; at.len()];
    let mut seen_edges = vec![false; edges.len()];
    let mut stack = vec![from];
    seen_nodes[from] = true;
    let mut total = 0.0;
    while let Some(n) = stack.pop() {
        for &e in &at[n] {
            if sewn[e] || e == without || seen_edges[e] {
                continue;
            }
            seen_edges[e] = true;
            total += edges[e].long;
            let other = if edges[e].a == n { edges[e].b } else { edges[e].a };
            if !seen_nodes[other] {
                seen_nodes[other] = true;
                stack.push(other);
            }
        }
    }
    (seen_nodes[home], total)
}

/// The shortest way from `from`, over any strokes, to a node that has
/// strokes not yet sewn: each stroke gone along and the node it's left
/// at. None when everything that can be reached is sewn.
fn way_back(from: usize, edges: &[Edge], at: &[Vec<usize>], sewn: &[bool]) -> Option<Vec<(usize, usize)>> {
    #[derive(PartialEq)]
    struct Reached(f64, usize);
    impl Eq for Reached {}
    impl PartialOrd for Reached {
        fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
            Some(self.cmp(o))
        }
    }
    impl Ord for Reached {
        fn cmp(&self, o: &Self) -> std::cmp::Ordering {
            o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
        }
    }
    let mut far = vec![f64::INFINITY; at.len()];
    let mut by: Vec<Option<(usize, usize)>> = vec![None; at.len()];
    let mut heap = BinaryHeap::new();
    far[from] = 0.0;
    heap.push(Reached(0.0, from));
    while let Some(Reached(d, n)) = heap.pop() {
        if d > far[n] {
            continue;
        }
        if n != from && at[n].iter().any(|&e| !sewn[e]) {
            // Found: the way here, read back from its end.
            let mut way = Vec::new();
            let mut node = n;
            while let Some((e, before)) = by[node] {
                way.push((e, node));
                node = before;
            }
            way.reverse();
            return Some(way);
        }
        for &e in &at[n] {
            let other = if edges[e].a == n { edges[e].b } else { edges[e].a };
            let d = d + edges[e].long;
            if d < far[other] {
                far[other] = d;
                by[other] = Some((e, n));
                heap.push(Reached(d, other));
            }
        }
    }
    None
}

/// The strokes cut where they meet: the places they meet or end, and
/// the stretches between.
fn net(lines: &[&Vec<Point>], reach: f64) -> (Vec<Point>, Vec<Edge>) {
    let boxes: Vec<Rect> = lines.iter().map(|l| Rect::of(l).inflated(reach)).collect();
    let measured: Vec<Measured> = lines.iter().map(|l| Measured::new(l)).collect();
    // How far along each stroke it's to be cut.
    let mut cuts: Vec<Vec<f64>> = vec![Vec::new(); lines.len()];
    for i in 0..lines.len() {
        for j in 0..lines.len() {
            if i == j || !boxes[i].intersects(&boxes[j]) {
                continue;
            }
            // Where an end of the other comes up to it.
            for end in [lines[j][0], lines[j][lines[j].len() - 1]] {
                if let Some(near) = polyline::nearest(lines[i], end)
                    && near.distance <= reach
                {
                    cuts[i].push(near.along);
                }
            }
            if i > j {
                continue;
            }
            // Where the other crosses it.
            let mut met = false;
            for (m, a) in lines[i].windows(2).enumerate() {
                for (n, b) in lines[j].windows(2).enumerate() {
                    if let Some((t, u)) = segment_intersection(a[0], a[1], b[0], b[1]) {
                        cuts[i].push(measured[i].along(m) + a[0].distance(a[1]) * t);
                        cuts[j].push(measured[j].along(n) + b[0].distance(b[1]) * u);
                        met = true;
                    }
                }
            }
            // And, where neither crosses the other, where a corner of
            // one comes up to the other (a K's arms against its stem).
            if !met {
                let corner = |of: usize, to: usize| {
                    lines[of]
                        .iter()
                        .filter_map(|&p| polyline::nearest(lines[to], p).map(|near| (near, p)))
                        .min_by(|x, y| x.0.distance.total_cmp(&y.0.distance))
                };
                let nearest = match (corner(i, j), corner(j, i)) {
                    (Some(x), Some(y)) if x.0.distance <= y.0.distance => Some((j, i, x)),
                    (_, Some(y)) => Some((i, j, y)),
                    (x, None) => x.map(|x| (j, i, x)),
                };
                if let Some((on, of, (near, p))) = nearest
                    && near.distance <= reach
                    && let Some(own) = polyline::nearest(lines[of], p)
                {
                    cuts[on].push(near.along);
                    cuts[of].push(own.along);
                }
            }
        }
    }
    let mut nodes: Vec<Point> = Vec::new();
    let mut node = |p: Point| -> usize {
        // (Within a little more than the reach: the end of a stroke and
        // the place it touches another are that far apart at most.)
        match nodes.iter().position(|n| n.distance(p) <= reach * 1.01 + 1e-9) {
            Some(n) => n,
            None => {
                nodes.push(p);
                nodes.len() - 1
            }
        }
    };
    let mut edges = Vec::new();
    for (i, m) in measured.iter().enumerate() {
        let whole = m.length();
        let mut stops = vec![0.0];
        cuts[i].sort_by(f64::total_cmp);
        for &c in &cuts[i] {
            // (Not so near an end or another cut that the piece between
            // would be no stitch at all.)
            if c - stops[stops.len() - 1] > reach && whole - c > reach {
                stops.push(c);
            }
        }
        stops.push(whole);
        for w in stops.windows(2) {
            let line = m.slice(w[0], w[1]);
            if line.len() < 2 || w[1] - w[0] < 1e-9 {
                continue;
            }
            let (a, b) = (node(line[0]), node(line[line.len() - 1]));
            edges.push(Edge {
                a,
                b,
                long: w[1] - w[0],
                line,
            });
        }
    }
    (nodes, edges)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;

    fn long(lines: &[Vec<Point>]) -> f64 {
        lines.iter().map(|l| polyline::length(l)).sum()
    }

    #[test]
    fn a_t_is_one_line_with_its_stem_sewn_last() {
        // A crossbar, and a stem down from its middle.
        let t = vec![vec![pt(0.0, 0.0), pt(10.0, 0.0)], vec![pt(5.0, 0.1), pt(5.0, 12.0)]];
        let lines = joined(&t, 0.25);
        assert_eq!(lines.len(), 1);
        let line = &lines[0];
        // From one end of the bar to the other, back to the middle (the
        // one stretch sewn twice), and down the stem.
        assert_eq!((line[0], line[line.len() - 1]), (pt(0.0, 0.0), pt(5.0, 12.0)));
        assert!(
            (polyline::length(line) - (10.0 + 5.0 + 0.1 + 11.9)).abs() < 0.01,
            "{}",
            polyline::length(line)
        );
    }

    #[test]
    fn a_corner_against_a_stroke_touches_it() {
        // A K: a stem, and two arms whose corner stops just short of it.
        let k = vec![
            vec![pt(0.0, 0.0), pt(0.0, 20.0)],
            vec![pt(8.0, 0.0), pt(0.1, 10.0), pt(8.0, 20.0)],
        ];
        let lines = joined(&k, 0.25);
        assert_eq!(lines.len(), 1);
        // Four arms from the middle, two of them sewn twice at most.
        assert!(polyline::length(&lines[0]) < long(&k) * 1.5 + 0.2);
        for p in k.iter().flatten() {
            assert!(polyline::nearest(&lines[0], *p).unwrap().distance < 1e-6, "{p:?}");
        }
        // Further off than the reach, they're two lines.
        let apart = vec![k[0].clone(), k[1].iter().map(|p| pt(p.x + 0.5, p.y)).collect()];
        assert_eq!(joined(&apart, 0.25).len(), 2);
    }

    #[test]
    fn strokes_that_cross_are_sewn_through_the_crossing() {
        // An X is four arms from its middle: in by one, out and back
        // along two, and out by the last. Two arms of the four twice.
        let x = vec![vec![pt(0.0, 0.0), pt(10.0, 10.0)], vec![pt(10.0, 0.0), pt(0.0, 10.0)]];
        let lines = joined(&x, 0.25);
        assert_eq!(lines.len(), 1);
        let whole = 2.0 * 200f64.sqrt();
        assert!(
            (polyline::length(&lines[0]) - whole * 1.5).abs() < 0.01,
            "{}",
            polyline::length(&lines[0])
        );
    }

    #[test]
    fn where_theres_a_way_round_nothing_is_sewn_twice() {
        // A B: a stem, and two bowls from its top to its middle to its foot.
        let stem = vec![pt(0.0, 0.0), pt(0.0, 20.0)];
        let bowls = vec![pt(0.0, 0.0), pt(6.0, 5.0), pt(0.0, 10.0), pt(7.0, 15.0), pt(0.0, 20.0)];
        let b = vec![stem, bowls];
        let lines = joined(&b, 0.25);
        assert_eq!(lines.len(), 1);
        assert!((polyline::length(&lines[0]) - long(&b)).abs() < 0.01);
        // It ends where it began: at one end of the stem.
        assert_eq!(lines[0].first(), lines[0].last());
    }

    #[test]
    fn strokes_apart_stay_apart_and_a_ring_is_gone_round_once() {
        let apart = vec![
            vec![pt(0.0, 0.0), pt(10.0, 0.0)],
            vec![pt(0.0, 5.0), pt(10.0, 5.0)],
            // A ring, and a tail from its edge.
            vec![
                pt(20.0, 0.0),
                pt(30.0, 0.0),
                pt(30.0, 10.0),
                pt(20.0, 10.0),
                pt(20.0, 0.0),
            ],
            vec![pt(30.0, 10.0), pt(35.0, 15.0)],
        ];
        let lines = joined(&apart, 0.25);
        assert_eq!(lines.len(), 3);
        assert!(
            (long(&lines) - long(&apart)).abs() < 0.01,
            "{} {}",
            long(&lines),
            long(&apart)
        );
        // Every stroke is all there: each of its points is on a line.
        for p in apart.iter().flatten() {
            assert!(
                lines.iter().any(|l| polyline::nearest(l, *p).unwrap().distance < 1e-6),
                "{p:?}"
            );
        }
        assert!(joined(&[], 0.25).is_empty());
        assert!(joined(&[vec![pt(1.0, 1.0)]], 0.25).is_empty());
    }
}
