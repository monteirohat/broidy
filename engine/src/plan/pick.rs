//! Finding what's on the cloth by its thread: the object under a place,
//! the objects in a box, and the box round what some of them sew.

use super::{ColorBlock, Run, StitchPlan};
use crate::geom::{Point, Rect, distance_to_segment, pt, segment_intersection};
use crate::model::{Baseline, Design, ObjectId, Stitch};
use crate::stitch::Layer;

impl StitchPlan {
    /// Every stitch that's an object's own, as its two ends and whose
    /// it is: not the thread carried out of sight from one place to the
    /// next, nor what joins one object to another.
    fn own_stitches(&self) -> impl Iterator<Item = (ObjectId, Point, Point)> + '_ {
        self.runs().flat_map(own_stitches)
    }

    /// The objects with thread no further than `reach` from `at`, each
    /// once, in the order they're first sewn.
    pub fn objects_near(&self, at: Point, reach: f64) -> Vec<ObjectId> {
        let mut near = Vec::new();
        for (object, a, b) in self.own_stitches() {
            if !near.contains(&object) && within(at, reach, a, b) {
                near.push(object);
            }
        }
        near
    }

    /// The block whose thread is in front at `at`: the last sewn of
    /// those with a stitch of their own no further than `reach` from
    /// there, whatever object it's of (a locked one too). None, where
    /// there's only cloth.
    pub fn block_at(&self, at: Point, reach: f64) -> Option<&ColorBlock> {
        (self.blocks.iter().rev()).find(|block| {
            (block.runs.iter())
                .flat_map(own_stitches)
                .any(|(_, a, b)| within(at, reach, a, b))
        })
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

    /// The box round the thread of each object that sews anything, in
    /// the order they're first sewn.
    pub fn extents(&self) -> Vec<(ObjectId, Rect)> {
        let mut round: Vec<(ObjectId, Rect)> = Vec::new();
        let mut place: std::collections::HashMap<ObjectId, usize> = std::collections::HashMap::new();
        for (object, a, b) in self.own_stitches() {
            let at = *place.entry(object).or_insert_with(|| {
                round.push((object, Rect::EMPTY));
                round.len() - 1
            });
            round[at].1 = round[at].1.union(Rect::of(&[a, b]));
        }
        round
    }

    /// The box round the thread of the objects in `ids`: empty, where
    /// none of them sews anything.
    pub fn extent_of(&self, ids: &[ObjectId]) -> Rect {
        (self.own_stitches())
            .filter(|(object, _, _)| ids.contains(object))
            .fold(Rect::EMPTY, |round, (_, a, b)| round.union(Rect::of(&[a, b])))
    }
}

/// A run's stitches that are an object's own (see
/// [`StitchPlan::own_stitches`]).
fn own_stitches(run: &Run) -> impl Iterator<Item = (ObjectId, Point, Point)> + '_ {
    run.spans.iter().enumerate().flat_map(move |(k, span)| {
        let end = (run.spans.get(k + 1)).map_or(run.points.len(), |next| next.start);
        let points = if span.layer == Layer::Travel || span.start >= end {
            &run.points[..0]
        } else {
            &run.points[span.start..end.min(run.points.len())]
        };
        points.windows(2).map(move |w| (span.object, w[0], w[1]))
    })
}

/// The stitch from `a` to `b` is no further than `reach` from `at`.
fn within(at: Point, reach: f64, a: Point, b: Point) -> bool {
    // (Its box first: most stitches are nowhere near.)
    let apart = (a.x.min(b.x) - at.x).max(at.x - a.x.max(b.x));
    let below = (a.y.min(b.y) - at.y).max(at.y - a.y.max(b.y));
    apart <= reach && below <= reach && distance_to_segment(at, a, b).0 <= reach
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

    /// What a click at `at` takes to type words along: of what was drawn
    /// that's sewn and not locked (not lettering, nor a photo), the one
    /// with a line no further than `reach` from there, the nearest of
    /// them, and of two as near the one in front. With what the words
    /// stand on (see [`crate::text::baseline_at`]): that line, from
    /// where it was clicked. Inside a shape, away from its edge, isn't
    /// on its line.
    pub fn line_at(&self, at: Point, reach: f64) -> Option<(ObjectId, Baseline)> {
        let mut best: Option<(ObjectId, Baseline, f64)> = None;
        for object in self.objects.iter().rev() {
            let drawn = object.lettering.is_none() && !matches!(object.stitch, Stitch::Photo(_));
            if !drawn || !self.is_sewn(object) || self.is_locked(object) {
                continue;
            }
            // (Its box first: most of what's drawn is nowhere near.)
            let round = object.path.bounds();
            let near = (round.min.x - reach..=round.max.x + reach).contains(&at.x)
                && (round.min.y - reach..=round.max.y + reach).contains(&at.y);
            if !near {
                continue;
            }
            let Some((baseline, far)) = crate::text::baseline_at(&object.path, at) else {
                continue;
            };
            if far <= reach && best.as_ref().is_none_or(|(_, _, nearest)| far < *nearest - 1e-9) {
                best = Some((object.id, baseline, far));
            }
        }
        best.map(|(id, baseline, _)| (id, baseline))
    }

    /// The shape a click at `at` takes to fill with something of its
    /// own, as the Flow Run tool does: of what was drawn closed that's
    /// shown and not locked (not lettering, nor a photo), the one in
    /// front of those whose outline encloses the place, whatever of it
    /// is sewn there. None, on a line left open, in a hole of a shape
    /// with nothing under it, or on the cloth alone.
    pub fn shape_at(&self, at: Point) -> Option<ObjectId> {
        (self.objects.iter().rev())
            .find(|object| {
                let drawn = object.lettering.is_none() && !matches!(object.stitch, Stitch::Photo(_));
                drawn
                    && self.is_sewn(object)
                    && !self.is_locked(object)
                    && object.path.subpaths.iter().any(|line| line.closed)
                    && object.path.bounds().contains(at)
                    && object.area().contains(at)
            })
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
    use crate::model::{Baseline, Color, Design, FillStitch, Object, ObjectId, RunStitch, Stitch};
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
    fn the_thread_in_front_at_a_place_is_the_one_taken_there_locked_or_not() {
        let (mut design, _, line) = design();
        design.object_mut(line).unwrap().locked = true;
        let sewn = plan(&design);
        let taken = |at, reach| sewn.block_at(at, reach).map(|block| block.color);
        // The line over the square, locked as it is; the square alone;
        // the line alone; nothing.
        assert_eq!(taken(pt(0.0, 0.2), 0.5), Some(Color::BLACK));
        assert_eq!(taken(pt(0.0, 6.0), 0.5), Some(Color::rgb(200, 16, 46)));
        assert_eq!(taken(pt(30.0, 0.3), 0.5), Some(Color::BLACK));
        assert_eq!(taken(pt(30.0, 6.0), 0.5), None);
        // What isn't sewn isn't there to take.
        design.object_mut(line).unwrap().hidden = true;
        let sewn = plan(&design);
        assert_eq!(sewn.block_at(pt(30.0, 0.3), 0.5).map(|block| block.color), None);
    }

    #[test]
    fn a_click_takes_the_line_under_it_to_type_along() {
        let (mut design, square, line) = design();
        let along = |design: &Design, at, reach| {
            let (id, baseline) = design.line_at(at, reach)?;
            let Baseline::Along { line, start, end, flip } = baseline else {
                panic!("{baseline:?}");
            };
            assert_eq!(end, None);
            Some((id, line, start, flip))
        };
        // On the line clear of the square, a quarter of the way along it
        // from where it was clicked.
        let (id, on, start, flip) = along(&design, pt(4.0, 0.3), 0.5).unwrap();
        assert_eq!((id, flip), (line, false));
        assert_eq!(on, Path::line(pt(-8.0, 0.0), pt(40.0, 0.0)));
        assert!((start - 0.25).abs() < 1e-9, "{start}");
        // The square's edge, not what's inside it: its top, which goes
        // from its first corner to the right, so the letters stand
        // outside it as it is.
        let (id, on, start, flip) = along(&design, pt(-5.0, -10.2), 0.5).unwrap();
        assert_eq!((id, flip), (square, false));
        assert!(on.subpaths[0].closed);
        assert!((start - 5.0 / 80.0).abs() < 1e-9, "{start}");
        assert_eq!(along(&design, pt(5.0, 5.0), 0.5), None);
        // Where the line crosses the square's edge, whichever is nearer;
        // and the one in front, of the two as near.
        assert_eq!(along(&design, pt(10.2, 0.3), 0.5).unwrap().0, square);
        assert_eq!(along(&design, pt(10.3, 0.2), 0.5).unwrap().0, line);
        assert_eq!(along(&design, pt(10.2, 0.2), 0.5).unwrap().0, line);
        // Off them both, and within a longer reach.
        assert_eq!(along(&design, pt(30.0, 6.0), 0.5), None);
        assert_eq!(along(&design, pt(30.0, 6.0), 6.5).unwrap().0, line);
        // A ring drawn the other way round has its letters outside it
        // too: on its other side, as it goes.
        let ring = Path::polyline(&[pt(60.0, 0.0), pt(60.0, 10.0), pt(70.0, 10.0), pt(70.0, 0.0)], true);
        let ring = design.add(Object::new(ring, Stitch::Run(RunStitch::default()), Color::BLACK));
        let (id, _, start, flip) = along(&design, pt(60.0, 5.0), 0.5).unwrap();
        assert_eq!((id, flip), (ring, true));
        assert!((start - 0.125).abs() < 1e-9, "{start}");
        // Not what's locked, hidden, or words already.
        design.object_mut(line).unwrap().locked = true;
        assert_eq!(along(&design, pt(30.0, 0.3), 0.5), None);
        design.object_mut(ring).unwrap().hidden = true;
        assert_eq!(along(&design, pt(60.0, 5.0), 0.5), None);
        let words = crate::model::Lettering::new("HI", "Graduate", 10.0);
        design.object_mut(square).unwrap().lettering = Some(words);
        assert_eq!(along(&design, pt(-5.0, -10.2), 0.5), None);
    }

    #[test]
    fn a_click_takes_the_closed_shape_in_front_whose_outline_goes_round_it() {
        let (mut design, square, line) = design();
        // In the square, away from its thread's edge and on the line
        // across it: the square, which is closed; the line isn't.
        assert_eq!(design.shape_at(pt(0.0, 0.0)), Some(square));
        assert_eq!(design.shape_at(pt(-7.0, 6.0)), Some(square));
        // On the line where it has left the square, and on the cloth.
        assert_eq!(design.shape_at(pt(14.0, 0.0)), None);
        assert_eq!(design.shape_at(pt(0.0, 30.0)), None);
        let _ = line;
        // A smaller one sewn after is in front where it is, and the
        // square is taken beside it.
        let small = design.add(Object::new(
            Path::rect(Rect::centered(pt(5.0, 5.0), 6.0, 6.0)),
            Stitch::Run(RunStitch::default()),
            Color::BLACK,
        ));
        assert_eq!(
            design.shape_at(pt(5.0, 5.0)),
            Some(small),
            "a shape sewn as a line is one all the same"
        );
        assert_eq!(design.shape_at(pt(-5.0, -5.0)), Some(square));
        // Hidden or locked, it's passed over for the one under it.
        design.object_mut(small).expect("there").hidden = true;
        assert_eq!(design.shape_at(pt(5.0, 5.0)), Some(square));
        design.object_mut(small).expect("there").hidden = false;
        design.object_mut(small).expect("there").locked = true;
        assert_eq!(design.shape_at(pt(5.0, 5.0)), Some(square));
        design.object_mut(square).expect("there").locked = true;
        assert_eq!(design.shape_at(pt(5.0, 5.0)), None);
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

    #[test]
    fn the_boxes_round_each_objects_thread_are_those_found_one_at_a_time() {
        let (design, square, line) = design();
        let sewn = plan(&design);
        let each = sewn.extents();
        // Each object once, in the order they're sewn.
        assert_eq!(each.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [square, line]);
        for (id, round) in each {
            assert_eq!(round, sewn.extent_of(&[id]), "{id:?}");
        }
        assert!(plan(&Design::new("")).extents().is_empty());
    }
}
