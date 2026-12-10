//! The points an outline goes through, each with its two handles: what
//! a line or a shape is reshaped by, point by point, as a drawing
//! program's nodes are.

use super::path::{Place, Segment, Subpath};
use super::point::Point;

/// A handle let go of nearer its point than this, mm, is none: the
/// outline comes in (or leaves) straight that side.
pub const NO_HANDLE: f64 = 0.3;
/// How far a handle that isn't there is shown from its point, to take
/// hold of: a third of the way to the point beside it, but no nearer
/// than the first of these, mm, and no further than the second.
const STAND_IN: (f64, f64) = (3.0, 15.0);

/// A point the outline goes through, with the control points it comes
/// into it by and leaves it by. A handle at the point itself is none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub at: Point,
    pub handle_in: Point,
    pub handle_out: Point,
    /// Its handles go their own ways, though one may happen to be
    /// straight across from the other: a corner, said to be one.
    pub split: bool,
}

impl Node {
    /// A corner at `at`, with no handles.
    pub fn corner(at: Point) -> Node {
        Node {
            at,
            handle_in: at,
            handle_out: at,
            split: false,
        }
    }

    /// The outline goes smoothly through it: it has a handle each side,
    /// one straight across from the other, and hasn't been split. Its
    /// handles turn together. Otherwise it's a corner, and each goes
    /// its own way.
    pub fn is_smooth(&self) -> bool {
        let (into, from) = (self.handle_in - self.at, self.handle_out - self.at);
        let (long_in, long_out) = (into.length(), from.length());
        !self.split
            && long_in > 1e-6
            && long_out > 1e-6
            && into.cross(from).abs() <= 0.02 * long_in * long_out
            && into.dot(from) < 0.0
    }

    /// Its handle on one side turned to be straight across from the one
    /// on the other, as long as it was: `out`, the one the outline
    /// leaves by is the one turned.
    pub fn straighten(&mut self, out: bool) {
        let (fixed, turned) = if out {
            (self.handle_in, self.handle_out)
        } else {
            (self.handle_out, self.handle_in)
        };
        let far = fixed.distance(self.at);
        if far <= 1e-6 {
            return;
        }
        let across = self.at - (fixed - self.at) * (turned.distance(self.at) / far);
        if out {
            self.handle_out = across;
        } else {
            self.handle_in = across;
        }
    }

    fn moved(self, by: Point) -> Node {
        Node {
            at: self.at + by,
            handle_in: self.handle_in + by,
            handle_out: self.handle_out + by,
            split: self.split,
        }
    }
}

/// An outline's nodes, in order; `closed`, it goes from the last back
/// to the first.
#[derive(Clone, Debug, PartialEq)]
pub struct Nodes {
    pub points: Vec<Node>,
    pub closed: bool,
}

impl Nodes {
    /// The nodes of a subpath: one where each of its segments ends, and
    /// at its start. None, of less than a line.
    pub fn of(subpath: &Subpath) -> Option<Nodes> {
        let mut points = vec![Node::corner(subpath.start)];
        let mut from = subpath.start;
        for segment in subpath.round() {
            let (c1, c2, end) = match segment {
                Segment::Line(p) => (from, p, p),
                // (A quadratic curve as the cubic it is.)
                Segment::Quad(c, p) => (from.lerp(c, 2.0 / 3.0), p.lerp(c, 2.0 / 3.0), p),
                Segment::Cubic(c1, c2, p) => (c1, c2, p),
            };
            if let Some(last) = points.last_mut() {
                last.handle_out = c1;
            }
            points.push(Node {
                at: end,
                handle_in: c2,
                handle_out: end,
                split: false,
            });
            from = end;
        }
        if subpath.closed && points.len() > 2 {
            // Round to the start again: the last is the first.
            let last = points.pop().expect("more than two");
            points[0].handle_in = last.handle_in;
        }
        (points.len() >= 2).then_some(Nodes {
            points,
            closed: subpath.closed,
        })
    }

    /// The outline through them: straight from one to the next where
    /// neither has a handle that side, curved where either has. (A
    /// shape's straight way back to its start is left unsaid, as a
    /// closed subpath's is.)
    pub fn subpath(&self) -> Subpath {
        let mut line = Subpath::new(self.points[0].at);
        line.closed = self.closed;
        for after in 0..self.stretches() {
            let (a, b) = self.ends(after);
            if self.closed && after + 1 == self.points.len() && self.straight(after) {
                break;
            }
            line.segments.push(if self.straight(after) {
                Segment::Line(b.at)
            } else {
                Segment::Cubic(a.handle_out, b.handle_in, b.at)
            });
        }
        line
    }

    /// How many stretches there are between one node and the next.
    pub fn stretches(&self) -> usize {
        if self.closed {
            self.points.len()
        } else {
            self.points.len().saturating_sub(1)
        }
    }

    /// The nodes at the two ends of the stretch after node `after`.
    fn ends(&self, after: usize) -> (Node, Node) {
        let n = self.points.len();
        (self.points[after], self.points[(after + 1) % n])
    }

    /// The stretch after node `after` has no bend to it: neither end
    /// has a handle on that side.
    pub fn straight(&self, after: usize) -> bool {
        let (a, b) = self.ends(after);
        a.handle_out == a.at && b.handle_in == b.at
    }

    /// Where the handle of node `index` is: the one the outline leaves
    /// it by (`out`), or comes in by. Of a node with none that side, a
    /// place to take hold of one: towards the node beside it, a third of
    /// the way there. None, at an end of a line, on the side there's
    /// nothing on.
    pub fn handle(&self, index: usize, out: bool) -> Option<Point> {
        let node = *self.points.get(index)?;
        let own = if out { node.handle_out } else { node.handle_in };
        if own != node.at {
            return Some(own);
        }
        let n = self.points.len();
        let beside = if out { index + 1 } else { (index + n).checked_sub(1)? };
        if !self.closed && (beside >= n || (!out && index == 0)) {
            return None;
        }
        let other = self.points[beside % n].at;
        let far = other.distance(node.at);
        if far <= 1e-6 {
            return None;
        }
        let reach = (far / 3.0).clamp(STAND_IN.0, STAND_IN.1);
        Some(node.at + (other - node.at) * (reach / far))
    }

    /// Node `index` moved to `to`, its handles with it.
    pub fn moved(&self, index: usize, to: Point) -> Nodes {
        let mut moved = self.clone();
        if let Some(node) = moved.points.get_mut(index) {
            *node = node.moved(to - node.at);
        }
        moved
    }

    /// A handle of node `index` taken to `to`: the one the outline leaves
    /// it by (`out`), or the one it comes in by. Where the outline went
    /// smoothly through it, it still does, the other handle turned with
    /// this one; at a corner they go their own ways. Let go of on the
    /// node, the handle's gone: a corner that side.
    pub fn with_handle(&self, index: usize, out: bool, to: Point) -> Nodes {
        let mut changed = self.clone();
        let Some(node) = changed.points.get_mut(index) else {
            return changed;
        };
        let smooth = node.is_smooth();
        let gone = to.distance(node.at) < NO_HANDLE;
        let handle = if gone { node.at } else { to };
        if out {
            node.handle_out = handle;
        } else {
            node.handle_in = handle;
        }
        if smooth && !gone {
            node.straighten(!out);
        } else {
            node.split = true;
        }
        changed
    }

    /// The stretch after node `after`, taken hold of `along` it (0 to 1),
    /// pulled until that place is at `to`: it bends, a straight stretch
    /// into a curve, its ends where they were. Where the outline went
    /// smoothly through an end, it still does.
    pub fn bent(&self, after: usize, along: f64, to: Point) -> Nodes {
        if after >= self.stretches() {
            return self.clone();
        }
        let place = Place {
            segment: after,
            t: along,
        };
        let Some(bent) = Nodes::of(&self.subpath().bent(place, to)) else {
            return self.clone();
        };
        if bent.points.len() != self.points.len() {
            return self.clone();
        }
        let mut points = bent.points;
        for (point, was) in points.iter_mut().zip(&self.points) {
            point.split = was.split;
        }
        // The handles towards each other are what moved: at an end the
        // outline goes smoothly through, the other handle turns with it.
        let next = (after + 1) % points.len();
        if self.points[after].is_smooth() {
            points[after].straighten(false);
        }
        if self.points[next].is_smooth() {
            points[next].straighten(true);
        }
        Nodes {
            points,
            closed: self.closed,
        }
    }

    /// Where the outline passes nearest `p`: after which node, how far
    /// along that stretch (0 to 1), and how far from `p` it is.
    pub fn nearest(&self, p: Point) -> Option<(usize, f64, f64)> {
        let (place, _, far) = self.subpath().nearest(p)?;
        Some((place.segment, place.t, far))
    }

    /// The place `along` the stretch after node `after` (0 to 1). None,
    /// where there's no such stretch.
    pub fn place(&self, after: usize, along: f64) -> Option<Point> {
        let place = Place {
            segment: after,
            t: along,
        };
        self.subpath().point_at(place).filter(|_| after < self.stretches())
    }

    /// A node more, `along` the stretch after node `after` (0 to 1), the
    /// outline as it was: smooth, with its handles to bend it by. None,
    /// where there's no such stretch.
    pub fn inserted(&self, after: usize, along: f64) -> Option<Nodes> {
        if after >= self.stretches() {
            return None;
        }
        let n = self.points.len();
        let next = (after + 1) % n;
        let (a, b) = self.ends(after);
        let between = |p: Point, q: Point| p.lerp(q, along);
        let mut points = self.points.clone();
        let added = if self.straight(after) {
            // (Its handles a third of the way to the node either side.)
            let at = between(a.at, b.at);
            Node {
                at,
                handle_in: at.lerp(a.at, 1.0 / 3.0),
                handle_out: at.lerp(b.at, 1.0 / 3.0),
                split: false,
            }
        } else {
            let (q0, q1, q2) = (
                between(a.at, a.handle_out),
                between(a.handle_out, b.handle_in),
                between(b.handle_in, b.at),
            );
            let (r0, r1) = (between(q0, q1), between(q1, q2));
            points[after].handle_out = q0;
            points[next].handle_in = q2;
            Node {
                at: between(r0, r1),
                handle_in: r0,
                handle_out: r1,
                split: false,
            }
        };
        points.insert(after + 1, added);
        Some(Nodes {
            points,
            closed: self.closed,
        })
    }

    /// Node `index` taken away, where that leaves a line (or, of a shape,
    /// a shape). None, where it wouldn't.
    pub fn without(&self, index: usize) -> Option<Nodes> {
        let least = if self.closed { 3 } else { 2 };
        if index >= self.points.len() || self.points.len() <= least {
            return None;
        }
        let mut points = self.points.clone();
        points.remove(index);
        Some(Nodes {
            points,
            closed: self.closed,
        })
    }

    /// Node `index` made a corner: its handles where they are, each
    /// going its own way from now on.
    pub fn split(&self, index: usize) -> Nodes {
        let mut split = self.clone();
        if let Some(node) = split.points.get_mut(index) {
            node.split = true;
        }
        split
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, pt};

    fn square() -> Nodes {
        let ring = [pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0), pt(0.0, 10.0)];
        Nodes::of(&Subpath::polyline(&ring, true).unwrap()).unwrap()
    }

    #[test]
    fn a_shapes_nodes_are_its_corners_and_its_curves_handles() {
        // A square: four corners, with no handles, all straight.
        let nodes = square();
        assert!(nodes.closed);
        assert_eq!(nodes.points.len(), 4);
        assert!(
            nodes
                .points
                .iter()
                .all(|node| !node.is_smooth() && node.handle_in == node.at)
        );
        assert!((0..4).all(|after| nodes.straight(after)));
        // And back again: the same outline.
        let again = nodes.subpath();
        assert_eq!(Nodes::of(&again).unwrap(), nodes);
        // A circle: four smooth ones, each with its two handles.
        let circle = &Path::circle(pt(0.0, 0.0), 10.0).subpaths[0];
        let nodes = Nodes::of(circle).unwrap();
        assert_eq!(nodes.points.len(), 4);
        assert!(nodes.points.iter().all(Node::is_smooth));
        let back = nodes.subpath();
        for t in [0.1, 0.5, 0.9] {
            for i in 0..4 {
                let place = Place { segment: i, t };
                let (was, now) = (circle.point_at(place).unwrap(), back.point_at(place).unwrap());
                assert!(was.distance(now) < 1e-9, "{was:?} {now:?}");
            }
        }
        // An open line: its ends, with nothing on their outer sides.
        let line = Subpath::polyline(&[pt(0.0, 0.0), pt(10.0, 0.0), pt(20.0, 5.0)], false).unwrap();
        let nodes = Nodes::of(&line).unwrap();
        assert_eq!((nodes.points.len(), nodes.stretches()), (3, 2));
        assert_eq!(nodes.handle(0, false), None);
        assert_eq!(nodes.handle(2, true), None);
    }

    #[test]
    fn a_node_moves_with_its_handles_and_a_handle_turns_the_other_with_it() {
        let circle = Nodes::of(&Path::circle(pt(0.0, 0.0), 10.0).subpaths[0]).unwrap();
        let node = circle.points[1];
        let moved = circle.moved(1, node.at + pt(2.0, 3.0));
        assert_eq!(moved.points[1].handle_in, node.handle_in + pt(2.0, 3.0));
        assert_eq!(moved.points[0], circle.points[0]);
        // A smooth node's handle turned: the other turns across from it,
        // as long as it was.
        let out = node.handle_out - node.at;
        let turned = node.at + pt(-out.y, out.x);
        let changed = circle.with_handle(1, true, turned);
        let now = changed.points[1];
        assert!(now.is_smooth());
        assert!((now.handle_in.distance(node.at) - node.handle_in.distance(node.at)).abs() < 1e-9);
        // Split, it's a corner: its handles go their own ways.
        let split = circle.split(1);
        assert!(!split.points[1].is_smooth());
        let one = split.with_handle(1, true, turned);
        assert_eq!(one.points[1].handle_in, node.handle_in);
        // A handle let go of on its node is gone: straight in that side.
        let gone = circle.with_handle(1, false, node.at + pt(0.1, 0.0));
        assert_eq!(gone.points[1].handle_in, node.at);
        assert!(!gone.points[1].is_smooth());
    }

    #[test]
    fn a_corners_handle_is_shown_towards_its_neighbour_and_taken_from_there() {
        let nodes = square();
        // A third of the way along a side 10 long: no nearer than 3.
        let at = nodes.handle(0, true).unwrap();
        assert!(at.distance(pt(10.0 / 3.0, 0.0)) < 1e-9, "{at:?}");
        let at = nodes.handle(0, false).unwrap();
        assert!(at.distance(pt(0.0, 10.0 / 3.0)) < 1e-9, "{at:?}");
        // Taken: the side curves, and the corner stays one.
        let curved = nodes.with_handle(0, true, pt(4.0, -3.0));
        assert!(!curved.straight(0) && curved.straight(1));
        assert!(!curved.points[0].is_smooth());
    }

    #[test]
    fn a_stretch_pulled_bends_through_where_its_taken() {
        let nodes = square();
        let bent = nodes.bent(0, 0.5, pt(5.0, -4.0));
        assert_eq!(bent.points.len(), 4);
        assert!(!bent.straight(0) && bent.straight(1));
        let middle = bent.subpath().point_at(Place { segment: 0, t: 0.5 }).unwrap();
        assert!(middle.distance(pt(5.0, -4.0)) < 1e-9, "{middle:?}");
        // Its ends where they were.
        assert_eq!(bent.points[0].at, pt(0.0, 0.0));
        assert_eq!(bent.points[1].at, pt(10.0, 0.0));
        // Bent next to a smooth node, the node stays smooth.
        let circle = Nodes::of(&Path::circle(pt(0.0, 0.0), 10.0).subpaths[0]).unwrap();
        let bent = circle.bent(0, 0.5, pt(12.0, 12.0));
        assert!(bent.points.iter().all(Node::is_smooth));
    }

    #[test]
    fn a_node_is_added_where_the_outline_is_and_taken_away_while_a_shape_is_left() {
        // On a straight side: the same side, with a smooth node at its
        // middle.
        let nodes = square();
        let more = nodes.inserted(0, 0.5).unwrap();
        assert_eq!(more.points.len(), 5);
        assert_eq!(more.points[1].at, pt(5.0, 0.0));
        assert!(more.points[1].is_smooth());
        let side = more.subpath();
        let on = side.point_at(Place { segment: 0, t: 0.5 }).unwrap();
        assert!(on.y.abs() < 1e-9, "{on:?}");
        // On a curve: the curve as it was, in two.
        let circle = Nodes::of(&Path::circle(pt(0.0, 0.0), 10.0).subpaths[0]).unwrap();
        let more = circle.inserted(2, 0.3).unwrap();
        assert_eq!(more.points.len(), 5);
        assert!((more.points[3].at.length() - 10.0).abs() < 0.05);
        assert!(more.points.iter().all(Node::is_smooth));
        // Where it's nearest: the stretch, and how far along.
        let (after, along, far) = nodes.nearest(pt(10.5, 2.5)).unwrap();
        assert_eq!(after, 1);
        assert!((along - 0.25).abs() < 1e-6 && (far - 0.5).abs() < 1e-6);
        assert!(nodes.place(after, along).unwrap().distance(pt(10.0, 2.5)) < 1e-6);
        // (The last side of a shape, back to where it starts, is one too.)
        assert!(nodes.place(3, 0.5).unwrap().distance(pt(0.0, 5.0)) < 1e-9);
        assert!(nodes.place(4, 0.5).is_none());
        // Taken away: down to three of a shape, two of a line.
        let fewer = nodes.without(2).unwrap();
        assert_eq!(fewer.points.len(), 3);
        assert!(fewer.without(0).is_none());
        let line = Nodes::of(&Subpath::polyline(&[pt(0.0, 0.0), pt(10.0, 0.0)], false).unwrap()).unwrap();
        assert!(line.without(0).is_none());
        assert!(nodes.inserted(9, 0.5).is_none());
    }
}
