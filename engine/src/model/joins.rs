//! Where a satin's columns meet, moved by hand.
//!
//! A shape sewn in satin columns found in it ([`SatinColumn::Auto`]) is
//! sewn column by column, one ending where the next begins: the stem of
//! a T against its bar. Where that is, its join, is shown on the cloth
//! and dragged: along the outline at either end, which turns it, or
//! whole. The first moved keeps them all where they are ([`SatinStitch::joins`]),
//! and the shape is sewn cut at them; set back, they're found again.
//! Lettering has none to move: it's drawn again from its words.

use super::design::{Design, Object, ObjectId};
use super::stitch::{SatinColumn, Stitch};
use crate::geom::{Path, Point};
use crate::stitch::columns;

/// A join: where one of a satin's columns ends and the next begins, a
/// straight line across its shape between these two points of its
/// outline.
pub type Join = (Point, Point);

impl Object {
    /// Whether it's a shape sewn in satin columns found in it, whose
    /// joins can be moved: not lettering.
    pub fn has_joins(&self) -> bool {
        self.lettering.is_none() && matches!(&self.stitch, Stitch::Satin(satin) if satin.column == SatinColumn::Auto)
    }
}

impl Design {
    /// Where the columns of a shape sewn in satin columns found in it
    /// meet, each a line across it between two points of its outline:
    /// as they're set by hand, or, with none set, where the columns
    /// found in it meet; and whether they're set by hand. None, of what
    /// has no joins to move (see [`Object::has_joins`]), or is hidden
    /// or locked.
    pub fn satin_joins(&self, id: ObjectId) -> Option<(Vec<Join>, bool)> {
        let object = self.joined(id)?;
        let Stitch::Satin(satin) = &object.stitch else {
            return None;
        };
        let kept = satin.joins_at();
        Some(match kept.is_empty() {
            true => (columns::joins(&object.area()), false),
            false => (kept, true),
        })
    }

    /// Sets where the columns of `id` meet, by hand (see
    /// [`Design::satin_joins`]): none, and they're where the columns
    /// found in it meet again. Whether that changed anything.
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
    fn a_satins_joins_are_found_set_by_hand_carried_with_it_and_found_again() {
        let mut design = Design::new("joins");
        let id = design.add(columned(t()));
        // As it comes: the one where the stem meets the bar, found.
        let (found, by_hand) = design.satin_joins(id).unwrap();
        assert_eq!((found.len(), by_hand), (1, false));
        let sewn = |design: &Design| plan(design).stitch_count();
        let usual = sewn(&design);

        // Set lower down the stem, by hand: kept, and sewn otherwise.
        let low = [(pt(10.5, 7.0), pt(13.5, 7.0))];
        assert!(design.set_satin_joins(id, &low));
        assert!(!design.set_satin_joins(id, &low), "as it is already");
        assert_eq!(design.satin_joins(id), Some((low.to_vec(), true)));
        assert_ne!(sewn(&design), usual);
        // Moved and turned with the shape, they go with it.
        let by = Transform::translate(pt(30.0, 10.0)).then(Transform::rotate(0.5));
        design.object_mut(id).unwrap().transform(by);
        let (moved, _) = design.satin_joins(id).unwrap();
        assert!(moved[0].0.distance(by.apply(low[0].0)) < 1e-9, "{moved:?}");
        assert!(moved[0].1.distance(by.apply(low[0].1)) < 1e-9);
        // A point dragged off the outline is put on it.
        let near = design.onto_outline(id, by.apply(pt(10.0, 12.0))).unwrap();
        assert!(near.distance(by.apply(pt(10.5, 12.0))) < 1e-6, "{near:?}");
        // None set: they're found again, where they are now.
        assert!(design.set_satin_joins(id, &[]));
        let (again, by_hand) = design.satin_joins(id).unwrap();
        assert!(!by_hand && again.len() == 1);
        assert!(by.apply(pt(12.0, 3.0)).distance(again[0].0.lerp(again[0].1, 0.5)) < 0.5);

        // What has none: a fill, a satin along a line, lettering, what's
        // locked or hidden.
        let fill = design.add(Object::new(t(), Stitch::Fill(FillStitch::default()), NAVY));
        let along = design.add(Object::new(t(), Stitch::Satin(SatinStitch::of_width(2.0)), NAVY));
        let mut words = columned(t());
        words.lettering = Some(Lettering::new("T", "a font", 10.0));
        let words = design.add(words);
        for none in [fill, along, words] {
            assert_eq!(design.satin_joins(none), None);
            assert!(!design.set_satin_joins(none, &low));
            assert_eq!(design.onto_outline(none, pt(0.0, 0.0)), None);
        }
        design.object_mut(id).unwrap().locked = true;
        assert_eq!(design.satin_joins(id), None);
        assert!(!design.set_satin_joins(id, &low));
    }
}
