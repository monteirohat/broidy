//! Pictures laid on the page to draw over: a sketch, a logo, a photo to
//! follow by hand. They aren't sewn, and no machine file has them.

use super::design::Design;
use super::image::{Image, ImageId};
use crate::geom::{Point, Rect, Transform, pt};
use crate::raster::RasterError;
use serde::{Deserialize, Serialize};

/// A reference picture's name within its design.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ReferenceId(pub u64);

/// A picture laid on the page, under everything that's sewn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reference {
    pub id: ReferenceId,
    /// Which of the design's pictures it is.
    pub image: ImageId,
    /// Where it lies: what takes the picture as a square of one by one
    /// (its top left at nothing) to its place on the page, mm.
    pub place: Transform,
    /// How strongly it shows: from 0, not at all, to 1, as it is.
    #[serde(default = "usual_strength")]
    pub strength: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// Not to be moved by hand.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

fn usual_strength() -> f64 {
    Reference::USUAL_STRENGTH
}

impl Reference {
    /// Pale enough to draw over, and still be seen.
    pub const USUAL_STRENGTH: f64 = 0.5;

    /// Its corners on the page: top left, top right, bottom right,
    /// bottom left, as the picture has them.
    pub fn corners(&self) -> [Point; 4] {
        [pt(0.0, 0.0), pt(1.0, 0.0), pt(1.0, 1.0), pt(0.0, 1.0)].map(|corner| self.place.apply(corner))
    }

    /// The box round it.
    pub fn bounds(&self) -> Rect {
        Rect::of(&self.corners())
    }

    /// Where in the picture a place on the page is: across and down,
    /// each from 0 to 1. None, of a place off it.
    pub fn at(&self, place: Point) -> Option<(f64, f64)> {
        let within = self.place.inverse()?.apply(place);
        ((0.0..=1.0).contains(&within.x) && (0.0..=1.0).contains(&within.y)).then_some((within.x, within.y))
    }

    /// Moves, turns, resizes or flips it.
    pub fn transform(&mut self, t: Transform) {
        self.place = self.place.then(t);
    }

    /// Sets how strongly it shows, kept between 0 and 1.
    pub fn set_strength(&mut self, strength: f64) {
        if strength.is_finite() {
            self.strength = strength.clamp(0.0, 1.0);
        }
    }
}

impl Design {
    /// Lays a picture (a PNG, JPEG, BMP or GIF file's bytes) on the
    /// page to draw over: kept in the design, in the middle of the
    /// hoop, `width` mm wide and as tall as its proportions make it,
    /// over the reference pictures there already. A file that isn't a
    /// picture is refused, and nothing kept.
    pub fn add_reference(
        &mut self,
        name: impl Into<String>,
        file: Vec<u8>,
        width: f64,
    ) -> Result<ReferenceId, RasterError> {
        let image = Image::new(name, file);
        let aspect = image.picture()?.aspect();
        Ok(self.lay_reference(image, width, aspect))
    }

    /// Lays a picture on the page as [`Design::add_reference`] does,
    /// as large as goes whole in the hoop at its proportions, with
    /// `spare` mm to spare at each side.
    pub fn add_reference_in_hoop(
        &mut self,
        name: impl Into<String>,
        file: Vec<u8>,
        spare: f64,
    ) -> Result<ReferenceId, RasterError> {
        let image = Image::new(name, file);
        let aspect = image.picture()?.aspect();
        // (Something of it, in a hoop with no room to spare.)
        let room = |side: f64| (side - 2.0 * spare).max(1.0);
        let width = room(self.hoop.width).min(room(self.hoop.height) / aspect);
        Ok(self.lay_reference(image, width, aspect))
    }

    /// A picture that's been read, laid in the middle of the hoop
    /// `width` mm wide, and `aspect` times as tall.
    fn lay_reference(&mut self, image: Image, width: f64, aspect: f64) -> ReferenceId {
        // (Kept as it was read: its file isn't read again.)
        let image = self.keep_image(image);
        let id = ReferenceId(self.references.iter().map(|r| r.id.0).max().unwrap_or(0) + 1);
        let (width, height) = (width, width * aspect);
        self.references.push(Reference {
            id,
            image,
            place: Transform::translate(pt(-width / 2.0, -height / 2.0)).then_first(Transform::scale(width, height)),
            strength: Reference::USUAL_STRENGTH,
            hidden: false,
            locked: false,
        });
        id
    }

    pub fn reference(&self, id: ReferenceId) -> Option<&Reference> {
        self.references.iter().find(|r| r.id == id)
    }

    pub fn reference_mut(&mut self, id: ReferenceId) -> Option<&mut Reference> {
        self.references.iter_mut().find(|r| r.id == id)
    }

    /// Takes a reference picture off the page. Its file stays in the
    /// design until [`Design::drop_unused_images`].
    pub fn remove_reference(&mut self, id: ReferenceId) -> Option<Reference> {
        let at = self.references.iter().position(|r| r.id == id)?;
        Some(self.references.remove(at))
    }

    /// The topmost reference picture that's shown at a place on the
    /// page.
    pub fn reference_at(&self, place: Point) -> Option<ReferenceId> {
        (self.references.iter().rev())
            .find(|r| !r.hidden && r.at(place).is_some())
            .map(|r| r.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{FillStitch, Object, Stitch};
    use crate::raster::Raster;
    use crate::raster::testing::png;

    fn sketch() -> Vec<u8> {
        png(&Raster::from_fn(8, 4, |x, _| [x as u8 * 30, 0, 0, 255]))
    }

    #[test]
    fn a_reference_lies_in_the_middle_of_the_hoop_at_its_proportions() {
        let mut d = Design::new("traced");
        let id = d.add_reference("sketch", sketch(), 60.0).unwrap();
        let r = d.reference(id).unwrap();
        assert_eq!(
            r.corners(),
            [pt(-30.0, -15.0), pt(30.0, -15.0), pt(30.0, 15.0), pt(-30.0, 15.0)]
        );
        assert_eq!((r.strength, r.hidden, r.locked), (0.5, false, false));
        // A place on the page is a place in the picture.
        assert_eq!(r.at(pt(0.0, 0.0)), Some((0.5, 0.5)));
        assert_eq!(r.at(pt(-30.0, 15.0)), Some((0.0, 1.0)));
        assert_eq!(r.at(pt(31.0, 0.0)), None);
        // It isn't sewn, and isn't an object.
        assert!(d.objects.is_empty() && d.bounds().is_empty());
        // What isn't a picture is refused, and nothing kept of it.
        assert!(d.add_reference("notes", b"not a picture".to_vec(), 60.0).is_err());
        assert_eq!((d.references.len(), d.images.len()), (1, 1));
    }

    #[test]
    fn a_reference_laid_in_the_hoop_is_as_large_as_goes_in_it() {
        let mut d = Design::new("traced");
        d.hoop.width = 100.0;
        d.hoop.height = 130.0;
        // Twice as wide as it's tall: the hoop's width is what it fills.
        let wide = d.add_reference_in_hoop("sketch", sketch(), 5.0).unwrap();
        let round = d.reference(wide).unwrap().bounds();
        assert!((round.width() - 90.0).abs() < 1e-9 && (round.height() - 45.0).abs() < 1e-9);
        assert!(round.center().length() < 1e-9);
        // Taller than the hoop is for its width: its height is.
        let tall = png(&Raster::from_fn(4, 8, |_, y| [0, y as u8 * 30, 0, 255]));
        let tall = d.add_reference_in_hoop("stem", tall, 0.0).unwrap();
        let round = d.reference(tall).unwrap().bounds();
        assert!((round.width() - 65.0).abs() < 1e-9 && (round.height() - 130.0).abs() < 1e-9);
        assert!(round.center().length() < 1e-9);
        // Laid over the one before, as pale as any is at first.
        assert_eq!(d.references.iter().map(|r| r.id).collect::<Vec<_>>(), [wide, tall]);
        assert_eq!(d.reference(tall).unwrap().strength, Reference::USUAL_STRENGTH);
        // What isn't a picture is refused, and nothing kept of it.
        assert!(
            d.add_reference_in_hoop("notes", b"not a picture".to_vec(), 5.0)
                .is_err()
        );
        assert_eq!((d.references.len(), d.images.len()), (2, 2));
        // With no room to spare, there's something of it still.
        let small = d.add_reference_in_hoop("sketch", sketch(), 80.0).unwrap();
        assert!((d.reference(small).unwrap().bounds().width() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_reference_is_moved_turned_and_found_under_a_place() {
        let mut d = Design::new("traced");
        let under = d.add_reference("sketch", sketch(), 60.0).unwrap();
        let over = d.add_reference("sketch", sketch(), 20.0).unwrap();
        // (The same file twice is kept once.)
        assert_eq!(d.images.len(), 1);
        assert_eq!(d.reference_at(pt(0.0, 0.0)), Some(over));
        assert_eq!(d.reference_at(pt(25.0, 0.0)), Some(under));
        assert_eq!(d.reference_at(pt(0.0, 40.0)), None);
        d.reference_mut(over).unwrap().hidden = true;
        assert_eq!(d.reference_at(pt(0.0, 0.0)), Some(under));
        // A quarter turn about the middle: now taller than wide.
        let r = d.reference_mut(under).unwrap();
        r.transform(Transform::rotate(std::f64::consts::FRAC_PI_2));
        r.transform(Transform::translate(pt(5.0, 0.0)));
        let b = r.bounds();
        assert!((b.width() - 30.0).abs() < 1e-9 && (b.height() - 60.0).abs() < 1e-9);
        assert!((b.center() - pt(5.0, 0.0)).length() < 1e-9);
        // The picture's top left is now at the top right.
        assert!((r.corners()[0] - pt(20.0, -30.0)).length() < 1e-9);
        r.set_strength(3.0);
        assert_eq!(r.strength, 1.0);
        r.set_strength(f64::NAN);
        assert_eq!(r.strength, 1.0);
    }

    #[test]
    fn a_picture_is_kept_while_a_reference_or_a_photo_needs_it() {
        let mut d = Design::new("traced");
        let reference = d.add_reference("sketch", sketch(), 60.0).unwrap();
        let other = png(&Raster::from_fn(4, 4, |_, y| [0, y as u8 * 60, 0, 255]));
        let photo = d.add_photo("cat", other, 30.0).unwrap();
        d.add(Object::new(
            crate::geom::Path::rect(Rect::centered(Point::ZERO, 10.0, 10.0)),
            Stitch::Fill(FillStitch::default()),
            crate::model::Color::BLACK,
        ));
        d.drop_unused_images();
        assert_eq!(d.images.len(), 2);
        d.remove(photo);
        d.drop_unused_images();
        assert_eq!(d.images.len(), 1);
        assert_eq!(d.remove_reference(reference).map(|r| r.id), Some(reference));
        assert!(d.remove_reference(reference).is_none());
        d.drop_unused_images();
        assert!(d.images.is_empty());
    }

    #[test]
    fn the_whole_design_resized_takes_its_references_along() {
        let mut d = Design::new("traced");
        let id = d.add_reference("sketch", sketch(), 60.0).unwrap();
        // A square drawn over the picture's left half.
        d.add(Object::new(
            crate::geom::Path::rect(Rect::new(pt(-30.0, -15.0), pt(0.0, 15.0))),
            Stitch::Fill(FillStitch::default()),
            crate::model::Color::BLACK,
        ));
        let over_its_left_half = |d: &Design| {
            let (drawn, under) = (d.bounds(), d.reference(id).unwrap().bounds());
            (drawn.min - under.min).length() < 1e-9
                && (drawn.max.x - under.center().x).abs() < 1e-9
                && (drawn.max.y - under.max.y).abs() < 1e-9
        };
        assert!(d.center_in_hoop(&[]));
        assert!(d.bounds().center().length() < 1e-9 && over_its_left_half(&d));
        assert!(d.fit_in_hoop(5.0));
        assert!((d.bounds().height() - (d.hoop.height - 10.0)).abs() < 1e-6 && over_its_left_half(&d));
        // One object moved there by itself leaves the picture be.
        let object = d.objects[0].id;
        d.objects[0].transform(Transform::translate(pt(3.0, 0.0)));
        assert!(d.center_in_hoop(&[object]) && over_its_left_half(&d));
    }
}
