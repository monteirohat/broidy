//! Finding what's on the cloth by its thread: the object under a place,
//! the objects in a box, and the box round what some of them sew.

use super::StitchPlan;
use crate::geom::{Point, Rect, distance_to_segment, pt, segment_intersection};
use crate::model::{Design, ObjectId};
use crate::stitch::Layer;

impl StitchPlan {
    /// Every stitch that's an object's own, as its two ends and whose
    /// it is: not the thread carried out of sight from one place to the
    /// next, nor what joins one object to another.
    fn own_stitches(&self) -> impl Iterator<Item = (ObjectId, Point, Point)> + '_ {
        self.runs().flat_map(|run| {
            run.spans.iter().enumerate().flat_map(move |(k, span)| {
                let end = (run.spans.get(k + 1)).map_or(run.points.len(), |next| next.start);
                let points = if span.layer == Layer::Travel || span.start >= end {
                    &run.points[..0]
                } else {
                    &run.points[span.start..end.min(run.points.len())]
                };
                points.windows(2).map(move |w| (span.object, w[0], w[1]))
            })
        })
    }

    /// The objects with thread no further than `reach` from `at`, each
    /// once, in the order they're first sewn.
    pub fn objects_near(&self, at: Point, reach: f64) -> Vec<ObjectId> {
        let mut near = Vec::new();
        for (object, a, b) in self.own_stitches() {
            let apart = (a.x.min(b.x) - at.x).max(at.x - a.x.max(b.x));
            let below = (a.y.min(b.y) - at.y).max(at.y - a.y.max(b.y));
            if apart > reach || below > reach || near.contains(&object) {
                continue;
            }
            if distance_to_segment(at, a, b).0 <= reach {
                near.push(object);
            }
        }
        near
    }

    /// The objects with thread in a box, or across it, each once, in
    /// the order they're first sewn.
    pub fn objects_in(&self, within: Rect) -> Vec<ObjectId> {
        let corners = [
            within.min,
            pt(within.max.x, within.min.y),
            within.max,
            pt(within.min.x, within.max.y),
        ];
        let crosses =
            |a: Point, b: Point| (0..4).any(|k| segment_intersection(a, b, corners[k], corners[(k + 1) % 4]).is_some());
        let mut found = Vec::new();
        for (object, a, b) in self.own_stitches() {
            if found.contains(&object) || !within.intersects(&Rect::of(&[a, b])) {
                continue;
            }
            if within.contains(a) || within.contains(b) || crosses(a, b) {
                found.push(object);
            }
        }
        found
    }

    /// The box round the thread of the objects in `ids`: empty, where
    /// none of them sews anything.
    pub fn extent_of(&self, ids: &[ObjectId]) -> Rect {
        (self.own_stitches())
            .filter(|(object, _, _)| ids.contains(object))
            .fold(Rect::EMPTY, |round, (_, a, b)| round.union(Rect::of(&[a, b])))
    }
}

impl Design {
    /// The object a click at `at` picks: of those with thread no
    /// further than `reach` from there, the one in front (sewn last),
    /// leaving out what's locked. `plan` is this design's.
    pub fn object_at(&self, plan: &StitchPlan, at: Point, reach: f64) -> Option<ObjectId> {
        let near = plan.objects_near(at, reach);
        (self.objects.iter().rev())
            .find(|object| near.contains(&object.id) && !self.is_locked(object))
            .map(|object| object.id)
    }

    /// The objects a box drawn over the cloth picks: those with thread
    /// in it or across it, in the order they're sewn, leaving out
    /// what's locked. `plan` is this design's.
    pub fn objects_within(&self, plan: &StitchPlan, within: Rect) -> Vec<ObjectId> {
        let found = plan.objects_in(within);
        (self.objects.iter())
            .filter(|object| found.contains(&object.id) && !self.is_locked(object))
            .map(|object| object.id)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::geom::{Path, Rect, pt};
    use crate::model::{Color, Design, FillStitch, Object, ObjectId, RunStitch, Stitch};
    use crate::plan::plan;

    /// A square of fill 20 mm across about the middle, with a line of
    /// running stitch across it that goes on to the right, sewn after.
    fn design() -> (Design, ObjectId, ObjectId) {
        let mut design = Design::new("");
        let square = design.add(Object::new(
            Path::rect(Rect::centered(pt(0.0, 0.0), 20.0, 20.0)),
            Stitch::Fill(FillStitch::default()),
            Color::rgb(200, 16, 46),
        ));
        let line = design.add(Object::new(
            Path::line(pt(-8.0, 0.0), pt(40.0, 0.0)),
            Stitch::Run(RunStitch::default()),
            Color::BLACK,
        ));
        (design, square, line)
    }

    #[test]
    fn a_click_picks_the_object_in_front_of_those_under_it() {
        let (mut design, square, line) = design();
        let sewn = plan(&design);
        // On the line, where it lies over the square.
        assert_eq!(design.object_at(&sewn, pt(0.0, 0.2), 0.5), Some(line));
        // On the square alone, and on the line alone.
        assert_eq!(design.object_at(&sewn, pt(0.0, 6.0), 0.5), Some(square));
        assert_eq!(design.object_at(&sewn, pt(30.0, 0.3), 0.5), Some(line));
        // Off them both.
        assert_eq!(design.object_at(&sewn, pt(30.0, 6.0), 0.5), None);
        // A longer reach finds the line from further off.
        assert_eq!(design.object_at(&sewn, pt(30.0, 6.0), 6.5), Some(line));
        // What's locked is passed over for what's under it.
        design.object_mut(line).unwrap().locked = true;
        assert_eq!(design.object_at(&sewn, pt(0.0, 0.2), 0.5), Some(square));
        assert_eq!(design.object_at(&sewn, pt(30.0, 0.3), 0.5), None);
    }

    #[test]
    fn a_box_picks_what_has_thread_in_it_or_across_it() {
        let (mut design, square, line) = design();
        let sewn = plan(&design);
        let within = |x0: f64, y0: f64, x1: f64, y1: f64| Rect::new(pt(x0, y0), pt(x1, y1));
        // Round everything, in the order it's sewn.
        assert_eq!(
            design.objects_within(&sewn, within(-50.0, -50.0, 50.0, 50.0)),
            [square, line]
        );
        // Across the line's far end only: no stitch ends in it, but one crosses it.
        assert_eq!(design.objects_within(&sewn, within(30.1, -3.0, 30.3, 3.0)), [line]);
        // A corner of the square.
        assert_eq!(design.objects_within(&sewn, within(-12.0, -12.0, -7.0, -7.0)), [square]);
        // Clear of both.
        assert!(design.objects_within(&sewn, within(20.0, 5.0, 30.0, 9.0)).is_empty());
        design.object_mut(square).unwrap().locked = true;
        assert_eq!(design.objects_within(&sewn, within(-50.0, -50.0, 50.0, 50.0)), [line]);
    }

    #[test]
    fn the_box_round_an_objects_thread_is_round_what_it_sews() {
        let (design, square, line) = design();
        let sewn = plan(&design);
        let round = sewn.extent_of(&[line]);
        assert!(
            (round.min.x + 8.0).abs() < 0.01 && (round.max.x - 40.0).abs() < 0.01,
            "{round:?}"
        );
        assert!(round.height() < 0.01);
        let round = sewn.extent_of(&[square]);
        assert!(
            (round.width() - 20.0).abs() < 1.5 && (round.height() - 20.0).abs() < 1.5,
            "{round:?}"
        );
        let both = sewn.extent_of(&[square, line]);
        assert!(both.min.x < -9.0 && both.max.x > 39.9);
        assert!(sewn.extent_of(&[]).is_empty());
        assert!(sewn.extent_of(&[ObjectId(999)]).is_empty());
    }
}
