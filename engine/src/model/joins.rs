//! Where a satin's columns meet, moved by hand.
//!
//! A shape sewn in satin columns found in it ([`SatinColumn::Auto`]) is
//! sewn column by column, one ending where the next begins: the stem of
//! a T against its bar. Where that is, its join, is shown on the cloth
//! and dragged: along the outline at either end, which turns it, or
//! whole. The first moved keeps them all where they are ([`SatinStitch::joins`]),
//! and the shape is sewn cut at them; set back, they're found again.
//! Between those set by hand, where the columns of the parts meet is
//! found in each part. One's put in across the shape where it's asked
//! for, and one set by hand is taken away. Lettering's are kept with
//! their letters as it's set again (see [`crate::text::keep_joins`]).

use super::design::{Design, Object, ObjectId};
use super::stitch::{SatinColumn, Stitch};
use crate::geom::{Path, Point};
use crate::stitch::columns;

/// A join: where one of a satin's columns ends and the next begins, a
/// straight line across its shape between these two points of its
/// outline.
pub type Join = (Point, Point);

impl Object {
    /// Whether it's sewn in satin columns found in it, whose joins can
    /// be moved: a shape, or lettering.
    pub fn has_joins(&self) -> bool {
        matches!(&self.stitch, Stitch::Satin(satin) if satin.column == SatinColumn::Auto)
    }
}

impl Design {
    /// Where the columns of a shape sewn in satin columns found in it
    /// meet, each a line across it between two points of its outline,
    /// and whether it's set by hand: those set by hand, then where the
    /// columns of the parts between them meet as they're found (with
    /// none set, where the columns found in the whole of it meet). None,
    /// of what has no joins to move (see [`Object::has_joins`]), or is
    /// hidden or locked.
    pub fn satin_joins(&self, id: ObjectId) -> Option<Vec<(Join, bool)>> {
        let object = self.joined(id)?;
        let Stitch::Satin(satin) = &object.stitch else {
            return None;
        };
        let kept = satin.joins_at();
        let found = columns::joins_beside(&object.area(), &kept);
        Some(
            (kept.into_iter().map(|join| (join, true)))
                .chain(found.into_iter().map(|join| (join, false)))
                .collect(),
        )
    }

    /// Where a join put in at `p` goes: the shortest line across the
    /// shape of `id` through it. None, where `p` isn't in it, or of what
    /// has no joins to move.
    pub fn join_across(&self, id: ObjectId, p: Point) -> Option<Join> {
        columns::across(&self.joined(id)?.area(), p)
    }

    /// Sets where the columns of `id` meet, by hand (see
    /// [`Design::satin_joins`]): none, and they're where the columns
    /// found in it meet again. Whether that changed anything. (Of
    /// lettering, they're kept with its letters by
    /// [`crate::text::keep_joins`].)
    pub fn set_satin_joins(&mut self, id: ObjectId, joins: &[Join]) -> bool {
        if self.joined(id).is_none() {
            return false;
        }
        let Some(Stitch::Satin(satin)) = self.object_mut(id).map(|o| &mut o.stitch) else {
            return false;
        };
        let lines: Vec<Path> = joins.iter().map(|&(a, b)| Path::line(a, b)).collect();
        if satin.joins == lines {
            return false;
        }
        satin.joins = lines;
        true
    }

    /// The point of the outline of `id` nearest `p`, its holes' too:
    /// where a join's end goes when it's dragged there. None, of what
    /// has no joins to move.
    pub fn onto_outline(&self, id: ObjectId, p: Point) -> Option<Point> {
        Some(columns::onto_outline(&self.joined(id)?.area(), p))
    }

    /// The object, where it has joins to move and isn't hidden or locked.
    fn joined(&self, id: ObjectId) -> Option<&Object> {
        self.object(id)
            .filter(|o| o.has_joins() && self.is_sewn(o) && !self.is_locked(o))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Transform, pt};
    use crate::model::{Color, FillStitch, Lettering, SatinStitch};
    use crate::plan::plan;

    const NAVY: Color = Color::rgb(0x1d, 0x2f, 0x5f);

    /// A T, 3 mm strokes: a bar across the top and a stem down its middle.
    fn t() -> Path {
        Path::polyline(
            &[
                pt(0.0, 0.0),
                pt(24.0, 0.0),
                pt(24.0, 3.0),
                pt(13.5, 3.0),
                pt(13.5, 25.0),
                pt(10.5, 25.0),
                pt(10.5, 3.0),
                pt(0.0, 3.0),
            ],
            true,
        )
    }

    fn columned(path: Path) -> Object {
        let satin = SatinStitch {
            column: SatinColumn::Auto,
            ..SatinStitch::of_width(3.0)
        };
        Object::new(path, Stitch::Satin(satin), NAVY)
    }

    #[test]
    fn a_satins_joins_are_found_set_by_hand_put_in_carried_with_it_and_found_again() {
        let mut design = Design::new("joins");
        let id = design.add(columned(t()));
        // As it comes: the one where the stem meets the bar, found.
        let shown = design.satin_joins(id).unwrap();
        assert!(shown.len() == 1 && !shown[0].1, "{shown:?}");
        let sewn = |design: &Design| plan(design).stitch_count();
        let usual = sewn(&design);

        // Set lower down the stem, by hand: kept, and sewn otherwise;
        // and where the short stem over it meets the bar, found.
        let low = [(pt(10.5, 7.0), pt(13.5, 7.0))];
        assert!(design.set_satin_joins(id, &low));
        assert!(!design.set_satin_joins(id, &low), "as it is already");
        let shown = design.satin_joins(id).unwrap();
        assert_eq!(shown.len(), 2, "{shown:?}");
        assert_eq!(shown[0], (low[0], true));
        assert!(!shown[1].1 && shown[1].0.0.lerp(shown[1].0.1, 0.5).distance(pt(12.0, 3.0)) < 0.6);
        assert_ne!(sewn(&design), usual);
        // Moved and turned with the shape, they go with it.
        let by = Transform::translate(pt(30.0, 10.0)).then(Transform::rotate(0.5));
        design.object_mut(id).unwrap().transform(by);
        let moved = design.satin_joins(id).unwrap()[0].0;
        assert!(moved.0.distance(by.apply(low[0].0)) < 1e-9, "{moved:?}");
        assert!(moved.1.distance(by.apply(low[0].1)) < 1e-9);
        // A point dragged off the outline is put on it.
        let near = design.onto_outline(id, by.apply(pt(10.0, 12.0))).unwrap();
        assert!(near.distance(by.apply(pt(10.5, 12.0))) < 1e-6, "{near:?}");
        // One put in further down the stem goes straight across it;
        // none, where the point isn't in the shape.
        let put = design.join_across(id, by.apply(pt(12.0, 20.0))).unwrap();
        let ends = [by.apply(pt(10.5, 20.0)), by.apply(pt(13.5, 20.0))];
        assert!(
            ends.iter()
                .all(|e| put.0.distance(*e) < 0.05 || put.1.distance(*e) < 0.05),
            "{put:?}"
        );
        assert_eq!(design.join_across(id, by.apply(pt(20.0, 20.0))), None);
        // None set: they're found again, where they are now.
        assert!(design.set_satin_joins(id, &[]));
        let again = design.satin_joins(id).unwrap();
        assert!(again.len() == 1 && !again[0].1);
        assert!(by.apply(pt(12.0, 3.0)).distance(again[0].0.0.lerp(again[0].0.1, 0.5)) < 0.5);

        // Lettering in satin columns has them too.
        let mut words = columned(t());
        words.lettering = Some(Lettering::new("T", "a font", 10.0));
        let words = design.add(words);
        assert_eq!(design.satin_joins(words).map(|joins| joins.len()), Some(1));
        assert!(design.set_satin_joins(words, &low));
        // What has none: a fill, a satin along a line, what's locked or
        // hidden.
        let fill = design.add(Object::new(t(), Stitch::Fill(FillStitch::default()), NAVY));
        let along = design.add(Object::new(t(), Stitch::Satin(SatinStitch::of_width(2.0)), NAVY));
        for none in [fill, along] {
            assert_eq!(design.satin_joins(none), None);
            assert!(!design.set_satin_joins(none, &low));
            assert_eq!(design.onto_outline(none, pt(0.0, 0.0)), None);
            assert_eq!(design.join_across(none, pt(12.0, 20.0)), None);
        }
        design.object_mut(id).unwrap().locked = true;
        assert_eq!(design.satin_joins(id), None);
        assert!(!design.set_satin_joins(id, &low));
    }
}
