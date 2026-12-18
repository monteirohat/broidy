//! The scissors: an outline cut at one place on it, or a satin column
//! between two sides cut across it (see [`super::column_cut`]).

use super::column_cut::Across;
use super::design::{Carry, Design, Object, ObjectId};
use super::stitch::Stitch;
use crate::geom::{Place, Point};

/// Where the scissors would cut: an object's outline, at a place on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Snip {
    pub object: ObjectId,
    /// Which of the lines of its outline.
    pub subpath: usize,
    /// Where on that line.
    pub place: Place,
    /// The point there, mm.
    pub at: Point,
    /// Of a satin column between two sides: where it's cut across, from
    /// one side to the other, both at once. `subpath` and `place` are
    /// then on its first side, and `at` is the middle of the cut.
    pub across: Option<Across>,
}

/// A point of the outline this share of the reach away is where it's
/// cut, before anywhere between two points.
const POINT_FIRST: f64 = 0.6;

impl Object {
    /// Whether the scissors cut the object: its outline, but not
    /// lettering's or a photo's (see [`Object::erasable`]), nor a border
    /// that goes round more than one thing; and a satin column between
    /// two sides, across it (see [`Object::is_column`]).
    pub fn snippable(&self) -> bool {
        let borders_more = matches!(self.stitch, Stitch::Border(_)) && self.path.subpaths.len() > 1;
        (self.erasable() || self.is_column()) && !borders_more
    }

    /// Where on the object's outline scissors at `at` would cut, no
    /// further than `reach` from it: the line, the place on it, the
    /// point there and how far off it is. Nowhere, at an end of a line,
    /// where there's nothing to cut off.
    fn snip_near(&self, at: Point, reach: f64) -> Option<(usize, Place, Point, f64)> {
        let mut best: Option<(usize, Place, Point, f64)> = None;
        for (k, subpath) in self.path.subpaths.iter().enumerate() {
            let n = subpath.segments.len();
            if n == 0 {
                continue;
            }
            // Its points: where it starts, and where each stretch ends.
            let points = std::iter::once(subpath.start).chain(subpath.segments.iter().map(|s| s.end()));
            let nearest = (points.enumerate())
                .map(|(i, p)| (i, p, p.distance(at)))
                .min_by(|a, b| a.2.total_cmp(&b.2));
            let found = match nearest {
                Some((i, p, far)) if far <= reach * POINT_FIRST => {
                    let place = if i < n {
                        Place { segment: i, t: 0.0 }
                    } else {
                        Place { segment: n - 1, t: 1.0 }
                    };
                    Some((place, p, far))
                }
                _ => subpath.nearest(at).filter(|(_, _, far)| *far <= reach),
            };
            let Some((place, p, far)) = found else { continue };
            let at_end = (place.segment == 0 && place.t < 1e-3) || (place.segment == n - 1 && place.t > 1.0 - 1e-3);
            if !subpath.closed && at_end {
                continue;
            }
            if best.as_ref().is_none_or(|(_, _, _, least)| far < *least) {
                best = Some((k, place, p, far));
            }
        }
        best
    }

    /// The object with line `subpath` of its outline cut at `place`. A
    /// closed line is opened there: the same object, its outline
    /// beginning and ending at the cut. An open one is in two, each an
    /// object of its own: the second is sewn straight after the first,
    /// with the thread not cut between them, and what was asked for
    /// after the object comes after the second. None, where there's no
    /// such place or a piece would have no length.
    pub fn snipped(&self, subpath: usize, place: Place) -> Option<Vec<Object>> {
        let line = self.path.subpaths.get(subpath)?;
        // (A column is cut across it: see [`Object::cut_across`].)
        if !self.snippable() || self.is_column() || place.segment >= line.segments.len() {
            return None;
        }
        let pieces = line.split_at(place);
        if line.closed {
            let mut opened = self.clone();
            opened.path.subpaths[subpath] = pieces.into_iter().next()?;
            return Some(vec![opened]);
        }
        let [before, after] = <[_; 2]>::try_from(pieces).ok()?;
        let mut first = self.clone();
        first.path.subpaths.truncate(subpath);
        first.path.subpaths.push(before);
        first.end = None;
        first.trim_after = false;
        first.stop_after = false;
        first.carry_after = Some(Carry::Jump);
        let mut second = self.clone();
        second.path.subpaths.drain(..subpath);
        second.path.subpaths[0] = after;
        second.start = None;
        second.trim_before = false;
        Some(vec![first, second])
    }
}

impl Design {
    /// Where scissors at `at` would cut, no further than `reach` from
    /// an outline, or from a satin column between two sides (anywhere
    /// between its sides is on it): of one of the objects in `first`
    /// before any other, then of the one in front. Not what's hidden or
    /// locked, nor what [`Object::snippable`] says isn't cut.
    pub fn snip_at(&self, at: Point, reach: f64, first: &[ObjectId]) -> Option<Snip> {
        let picked = self.objects.iter().filter(|object| first.contains(&object.id));
        let rest = (self.objects.iter().rev()).filter(|object| !first.contains(&object.id));
        for object in picked.chain(rest) {
            if !object.snippable() || !self.is_sewn(object) || self.is_locked(object) {
                continue;
            }
            if !object.bounds().inflated(reach).contains(at) {
                continue;
            }
            if object.is_column() {
                if let Some((across, _)) = object.across_near(at, reach) {
                    return Some(Snip {
                        object: object.id,
                        subpath: 0,
                        place: across.places[0],
                        at: across.middle(),
                        across: Some(across),
                    });
                }
                continue;
            }
            if let Some((subpath, place, at, _)) = object.snip_near(at, reach) {
                return Some(Snip {
                    object: object.id,
                    subpath,
                    place,
                    at,
                    across: None,
                });
            }
        }
        None
    }

    /// Cuts where [`Design::snip_at`] found (see [`Object::snipped`],
    /// and of a column [`Object::cut_across`]). What the object is now,
    /// in its place in the sewing order: itself, or itself and the piece
    /// cut off it, which is new. None, with nothing changed, where it's
    /// no longer there to cut.
    pub fn snip(&mut self, snip: &Snip) -> Option<Vec<ObjectId>> {
        let object = self.object(snip.object)?;
        let pieces = match &snip.across {
            Some(across) => object.cut_across(across.along)?,
            None => object.snipped(snip.subpath, snip.place)?,
        };
        self.put(vec![(snip.object, pieces)]).into_iter().next()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, Rect, polyline, pt};
    use crate::model::{Color, FillStitch, RunStitch, SatinStitch};

    fn run(path: Path) -> Object {
        Object::new(path, Stitch::Run(RunStitch::default()), Color::BLACK)
    }

    fn long(object: &Object) -> f64 {
        (object.path.flatten(0.01).iter())
            .map(|flat| polyline::length(&flat.points))
            .sum()
    }

    #[test]
    fn a_line_cut_is_two_lines_the_second_sewn_straight_after_the_first() {
        let mut design = Design::new("");
        let mut line = run(Path::line(pt(0.0, 0.0), pt(30.0, 0.0)));
        line.stop_after = true;
        let id = design.add(line);
        let after = design.add(run(Path::line(pt(0.0, 10.0), pt(30.0, 10.0))));
        let snip = design.snip_at(pt(10.0, 0.4), 1.0, &[]).unwrap();
        assert_eq!(snip.object, id);
        assert!(snip.at.distance(pt(10.0, 0.0)) < 1e-6);
        let pieces = design.snip(&snip).unwrap();
        assert_eq!((pieces.len(), pieces[0]), (2, id));
        // In its place in the order, before what came after it.
        let order: Vec<ObjectId> = design.objects.iter().map(|o| o.id).collect();
        assert_eq!(order, [pieces[0], pieces[1], after]);
        let (first, second) = (design.object(pieces[0]).unwrap(), design.object(pieces[1]).unwrap());
        assert!((long(first) - 10.0).abs() < 1e-6 && (long(second) - 20.0).abs() < 1e-6);
        assert_eq!(first.carry_after, Some(Carry::Jump));
        assert!(!first.stop_after && second.stop_after);
    }

    #[test]
    fn a_closed_outline_is_opened_where_its_cut() {
        let mut design = Design::new("");
        let id = design.add(run(Path::rect(Rect::centered(pt(0.0, 0.0), 20.0, 20.0))));
        let snip = design.snip_at(pt(4.0, -10.3), 1.0, &[]).unwrap();
        assert_eq!(design.snip(&snip).unwrap(), [id]);
        let opened = &design.object(id).unwrap().path.subpaths[0];
        assert!(!opened.closed);
        assert!(opened.start.distance(pt(4.0, -10.0)) < 1e-6 && opened.end().distance(pt(4.0, -10.0)) < 1e-6);
        assert!((long(design.object(id).unwrap()) - 80.0).abs() < 1e-6);
    }

    #[test]
    fn a_point_of_the_outline_near_enough_is_where_its_cut() {
        let mut design = Design::new("");
        let bent = Path::polyline(&[pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0)], false);
        design.add(run(bent));
        // Nearer the stretch than its corner, but the corner is near enough.
        let snip = design.snip_at(pt(9.6, 0.2), 1.0, &[]).unwrap();
        assert!(snip.at.distance(pt(10.0, 0.0)) < 1e-9);
        // Further along, it's cut where it is.
        let snip = design.snip_at(pt(5.0, 0.2), 1.0, &[]).unwrap();
        assert!(snip.at.distance(pt(5.0, 0.0)) < 1e-6);
    }

    #[test]
    fn nothing_is_cut_off_the_end_of_a_line_or_too_far_from_one() {
        let mut design = Design::new("");
        let id = design.add(run(Path::line(pt(0.0, 0.0), pt(30.0, 0.0))));
        assert_eq!(design.snip_at(pt(0.1, 0.1), 1.0, &[]), None);
        assert_eq!(design.snip_at(pt(30.0, 0.0), 1.0, &[]), None);
        assert_eq!(design.snip_at(pt(10.0, 3.0), 1.0, &[]), None);
        design.object_mut(id).unwrap().locked = true;
        assert_eq!(design.snip_at(pt(10.0, 0.0), 1.0, &[]), None);
    }

    #[test]
    fn the_objects_picked_are_cut_before_the_one_in_front() {
        let mut design = Design::new("");
        let under = design.add(run(Path::line(pt(0.0, 0.0), pt(30.0, 0.0))));
        let over = design.add(run(Path::line(pt(0.0, 0.2), pt(30.0, 0.2))));
        assert_eq!(design.snip_at(pt(10.0, 0.0), 1.0, &[]).unwrap().object, over);
        assert_eq!(design.snip_at(pt(10.0, 0.0), 1.0, &[under]).unwrap().object, under);
    }

    #[test]
    fn a_shapes_outline_is_opened_and_a_column_between_its_sides_is_cut_across() {
        let mut design = Design::new("");
        let square = Path::rect(Rect::centered(pt(0.0, 0.0), 20.0, 20.0));
        let fill = design.add(Object::new(square, Stitch::Fill(FillStitch::default()), Color::BLACK));
        let snip = design.snip_at(pt(0.0, 10.0), 1.0, &[]).unwrap();
        assert_eq!(design.snip(&snip).unwrap(), [fill]);
        assert!(!design.object(fill).unwrap().path.subpaths[0].closed);
        // It covers what it did.
        assert!((design.object(fill).unwrap().area().area() - 400.0).abs() < 1e-6);

        let mut sides = Path::line(pt(40.0, 0.0), pt(70.0, 0.0));
        sides.subpaths.extend(Path::line(pt(40.0, 4.0), pt(70.0, 4.0)).subpaths);
        let column = design.add(Object::new(
            sides,
            Stitch::Satin(SatinStitch::between_rails()),
            Color::BLACK,
        ));
        // (Pointed at by its first side, it's cut across both: see
        // `column_cut`.)
        let snip = design.snip_at(pt(55.0, 0.0), 1.0, &[]).unwrap();
        let across = snip.across.unwrap();
        assert_eq!(snip.object, column);
        assert!(across.ends[0].distance(pt(55.0, 0.0)) < 1e-6 && across.ends[1].distance(pt(55.0, 4.0)) < 1e-6);
        assert_eq!(design.snip(&snip).map(|pieces| pieces.len()), Some(2));
    }
}
