//! Photo stitching: stitches made straight from a photograph's light and
//! dark, where tracing would flatten it into a few patches of one fill.
//!
//! Flash ([`flash`]) is one thread in parallel rows across the whole
//! picture. Where the photo is dark a row is a satin as wide as the rows
//! are apart, so the rows close up into solid thread. As it lightens the
//! satin narrows, then (a satin can only be so narrow) opens up into a
//! looser and looser zigzag, and where the photo is lightest it's a
//! running stitch. The rows are one line of sewing, joined along the
//! picture's edge: no jumps, no trims. Seen from a little way off it
//! reads as an engraving of the photo.
//!
//! Reef ([`reef`]) is a second way to sew the same picture: one line of
//! running stitch that wanders over it.
//!
//! A photo in a design is an object ([`crate::model::PhotoStitch`]): its
//! path is the picture's frame, its picture is kept in the design, and
//! its stitches are made anew ([`sew`]) at whatever size the frame is
//! each time the design is planned.

pub mod flash;
pub mod reef;

use crate::geom::{Area, FillRule, Point, Rect};
use crate::model::{Image, PhotoStitch, PhotoStyle};
use crate::raster::RasterError;
use std::sync::Arc;

/// Lines of sewing: each one's needle points.
pub type Lines = Vec<Vec<Point>>;

/// The most stitches a photo may come to before it's refused.
pub const MOST_STITCHES: usize = 400_000;
/// A photo is sewn no smaller than this across, mm, and no bigger than
/// [`BIGGEST`].
pub const SMALLEST: f64 = 5.0;
pub const BIGGEST: f64 = 1000.0;
/// The photo's darkest tenth is all one tone: solid thread on light cloth
/// (rows that nearly touch show its small differences as blotches, not as
/// shading), bare cloth on dark (where they'd be ripples in rows that
/// should run straight).
const SOLID_FROM: f64 = 0.9;

/// Why a photo isn't sewn.
#[derive(Clone, Debug, PartialEq)]
pub enum PhotoError {
    /// Its picture isn't one the design keeps.
    NoPicture,
    /// Its picture's file can't be read.
    Unreadable(RasterError),
    /// Its path has no points.
    NoFrame,
    /// Smaller than [`SMALLEST`] or bigger than [`BIGGEST`].
    Size,
    /// More than this many stitches.
    TooManyStitches(usize),
    /// With its background gone there's nothing left.
    NothingLeft,
    /// None of the picture, or too little, is inside its frame.
    NothingInside,
    /// Too small for a Reef line with its loops this far apart.
    TooSmall,
}

impl std::fmt::Display for PhotoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PhotoError::NoPicture => write!(f, "its picture isn't in the design"),
            PhotoError::Unreadable(why) => write!(f, "its picture can't be read: {why}"),
            PhotoError::NoFrame => write!(f, "it has no frame"),
            PhotoError::Size => write!(f, "a photo is sewn {SMALLEST} to {BIGGEST} mm across"),
            PhotoError::TooManyStitches(most) => {
                write!(
                    f,
                    "that's over {most} stitches: sew it smaller, or with its stitches further apart"
                )
            }
            PhotoError::NothingLeft => write!(f, "with its background gone there's nothing of the photo left to sew"),
            PhotoError::NothingInside => write!(f, "there's too little inside its frame to sew"),
            PhotoError::TooSmall => {
                write!(
                    f,
                    "the photo is too small to sew like this: sew it bigger, or with its loops closer"
                )
            }
        }
    }
}

impl std::error::Error for PhotoError {}

/// How a photo's light and dark are read, whichever way it's sewn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shading {
    /// −100 (flat) to 100 (stark).
    pub contrast: f64,
    /// For dark cloth and a light thread: the thread is the photo's light.
    pub dark_cloth: bool,
}

impl Default for Shading {
    fn default() -> Self {
        Shading {
            contrast: 0.0,
            dark_cloth: false,
        }
    }
}

impl Shading {
    pub fn of(photo: &PhotoStitch) -> Shading {
        Shading {
            contrast: photo.contrast,
            dark_cloth: photo.dark_cloth,
        }
    }

    /// How much of what the thread can cover it should (0: the least; 1:
    /// all of it) where the picture is `dark` (0 to 1): with more or less
    /// contrast, turned round for dark cloth, and weighted by `gamma`.
    fn cover(self, dark: f64, gamma: f64) -> f64 {
        // Contrast, about the middle.
        let k = if self.contrast >= 0.0 {
            1.0 + self.contrast / 50.0
        } else {
            1.0 + self.contrast / 125.0
        };
        let dark = ((0.5 + (dark - 0.5) * k) / SOLID_FROM).clamp(0.0, 1.0);
        let d = if self.dark_cloth { 1.0 - dark } else { dark };
        // The light the cloth should still show is the photo's, as the eye
        // has it (`gamma` of 1) or as it's reflected (2.2).
        1.0 - (1.0 - d).powf(gamma.clamp(0.5, 3.0))
    }
}

/// Where a photo's picture lies over its frame: for sewing it, and for
/// showing it as it will be sewn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The picture's top left corner.
    pub corner: Point,
    /// Its top edge, and its left one, from that corner.
    pub top: Point,
    pub left: Point,
    /// The frame is the picture's four corners: all of it is the photo.
    /// Otherwise only what of it is inside the outline is.
    pub whole: bool,
}

impl Frame {
    /// A picture `aspect` times as tall as it's wide, over the outline
    /// `rings` (see [`sew`]). None for an outline with no points.
    pub fn over(rings: &[Vec<Point>], aspect: f64) -> Option<Frame> {
        if let [r] = rings
            && r.len() == 4
            && (r[0] + r[2]).distance(r[1] + r[3]) < 0.05
        {
            return Some(Frame {
                corner: r[0],
                top: r[1] - r[0],
                left: r[3] - r[0],
                whole: true,
            });
        }
        let bounds = rings.iter().flatten().fold(Rect::EMPTY, |mut b, &p| {
            b.add(p);
            b
        });
        if bounds.is_empty() {
            return None;
        }
        let w = bounds.width().max(bounds.height() / aspect);
        let h = w * aspect;
        let corner = bounds.center() - Point::new(w / 2.0, h / 2.0);
        Some(Frame {
            corner,
            top: Point::new(w, 0.0),
            left: Point::new(0.0, h),
            whole: false,
        })
    }

    /// The picture's size as it's sewn: across, and down, mm.
    pub fn size(&self) -> (f64, f64) {
        (self.top.length(), self.left.length())
    }

    /// The least way across it: a frame pushed over into a sliver has
    /// long sides and no room between them.
    fn narrowest(&self) -> f64 {
        let (across, down) = self.size();
        self.top.cross(self.left).abs() / across.max(down).max(1e-9)
    }

    /// Where on the cloth a point of the picture is, given across it and
    /// down it, 0 to 1.
    pub fn place(&self, across: f64, down: f64) -> Point {
        self.corner + self.top * across + self.left * down
    }

    /// Where in the picture a point on the cloth is: across it and down
    /// it, 0 to 1 within it.
    pub fn within(&self, p: Point) -> (f64, f64) {
        let (d, area) = (p - self.corner, self.top.cross(self.left));
        if area == 0.0 {
            return (0.0, 0.0);
        }
        (d.cross(self.left) / area, self.top.cross(d) / area)
    }
}

/// A photo object's stitches: its picture sewn over its frame the way
/// its settings say, each line of sewing's needle points on the cloth.
///
/// The frame is the object's outline, `rings`: four corners from the
/// picture's top left, clockwise, as a photo is brought in, and however
/// it's been moved, turned, stretched or flipped since. The stitches are
/// made anew at the size it is now, a Flash's angle from the frame's top
/// edge. An outline that's been made some other shape has the picture
/// upright over the whole of it, at the picture's own proportions, and
/// sews what's inside it.
pub fn sew(image: &Image, rings: &[Vec<Point>], rule: FillRule, photo: &PhotoStitch) -> Result<Lines, PhotoError> {
    let picture = image.picture().map_err(PhotoError::Unreadable)?;
    let frame = Frame::over(rings, picture.aspect()).ok_or(PhotoError::NoFrame)?;
    let size = frame.size();
    let sewable =
        size.0.is_finite() && size.1.is_finite() && frame.narrowest() >= SMALLEST && size.0.max(size.1) <= BIGGEST;
    if !sewable {
        return Err(PhotoError::Size);
    }
    let place = |p: Point| frame.place(p.x / size.0, p.y / size.1);
    let outline = (!frame.whole).then(|| Area::from_rings(rings, rule));
    let inside = |p: Point| outline.as_ref().is_some_and(|area| area.contains(place(p)));
    let inside: Option<&dyn Fn(Point) -> bool> = if outline.is_some() { Some(&inside) } else { None };
    let shading = Shading::of(photo);
    let lines: Arc<Lines> = match &photo.style {
        PhotoStyle::Flash(rows) => Arc::new(flash::over(&picture, size, shading, photo.background, rows, inside)?),
        PhotoStyle::Reef(line) => reef::over(image, &picture, size, shading, photo.background, line, inside)?,
    };
    let mut sewn: Lines = Vec::with_capacity(lines.len());
    for line in lines.iter() {
        let mut run: Vec<Point> = Vec::with_capacity(line.len());
        for &p in line {
            let q = place(p);
            if run.last().is_none_or(|&last| last.distance(q) > 1e-6) {
                run.push(q);
            }
        }
        if run.len() > 1 {
            sewn.push(run);
        }
    }
    Ok(sewn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, Transform, pt};
    use crate::model::{Color, Design, ImageId, Object, ReefLine, Stitch};
    use crate::plan::{StitchPlan, plan};
    use crate::raster::Raster;
    use crate::raster::testing::png;

    #[test]
    fn four_corners_are_the_picture_whole_and_any_other_outline_has_it_upright_over_it() {
        // Turned a quarter: its top edge runs down the right.
        let turned = vec![vec![pt(10.0, 0.0), pt(10.0, 40.0), pt(-10.0, 40.0), pt(-10.0, 0.0)]];
        let frame = Frame::over(&turned, 0.5).unwrap();
        assert!(frame.whole);
        assert_eq!(
            (frame.corner, frame.top, frame.left),
            (pt(10.0, 0.0), pt(0.0, 40.0), pt(-20.0, 0.0))
        );
        assert_eq!(frame.size(), (40.0, 20.0));
        assert_eq!(frame.place(0.5, 0.5), pt(0.0, 20.0));
        assert_eq!(frame.within(pt(0.0, 20.0)), (0.5, 0.5));
        assert_eq!(frame.within(pt(10.0, 40.0)), (1.0, 0.0));
        // A triangle: the picture upright over all of it, at its own shape.
        let triangle = vec![vec![pt(0.0, 0.0), pt(30.0, 0.0), pt(0.0, 30.0)]];
        let frame = Frame::over(&triangle, 0.5).unwrap();
        assert!(!frame.whole);
        assert_eq!(
            (frame.corner, frame.top, frame.left),
            (pt(-15.0, 0.0), pt(60.0, 0.0), pt(0.0, 30.0))
        );
        // Four corners that aren't a picture's (not a parallelogram) too.
        let kite = vec![vec![pt(0.0, 0.0), pt(30.0, 0.0), pt(40.0, 30.0), pt(0.0, 20.0)]];
        assert!(!Frame::over(&kite, 1.0).unwrap().whole);
        assert_eq!(Frame::over(&[], 1.0), None);
    }

    #[test]
    fn contrast_and_dark_cloth_change_what_the_thread_covers() {
        let plain = Shading::default();
        assert_eq!(plain.cover(0.0, 1.0), 0.0);
        assert_eq!(plain.cover(0.95, 1.0), 1.0);
        assert!((plain.cover(0.45, 1.0) - 0.5).abs() < 1e-9);
        let stark = Shading {
            contrast: 100.0,
            ..plain
        };
        let flat = Shading {
            contrast: -100.0,
            ..plain
        };
        assert!(stark.cover(0.7, 1.0) > plain.cover(0.7, 1.0) && plain.cover(0.7, 1.0) > flat.cover(0.7, 1.0));
        assert!(stark.cover(0.3, 1.0) < plain.cover(0.3, 1.0) && plain.cover(0.3, 1.0) < flat.cover(0.3, 1.0));
        let dark = Shading {
            dark_cloth: true,
            ..plain
        };
        assert_eq!((dark.cover(0.0, 1.0), dark.cover(0.95, 1.0)), (1.0, 0.0));
        // Weighted by the light it reflects, midtones sew heavier.
        assert!(plain.cover(0.45, 2.2) > 0.75);
    }

    /// A 120 by 80 image, its left half dark and its right half light,
    /// as a file.
    fn halves() -> Vec<u8> {
        png(&Raster::from_fn(120, 80, |x, _| {
            if x < 60 {
                [20, 20, 20, 255]
            } else {
                [235, 235, 235, 255]
            }
        }))
    }

    /// A 200 by 100 image as a file: `around` all round a disc of `middle`.
    fn portrait(around: [u8; 4], middle: [u8; 4]) -> Vec<u8> {
        png(&Raster::from_fn(200, 100, |x, y| {
            if (f64::from(x) - 100.0).hypot(f64::from(y) - 50.0) < 35.0 {
                middle
            } else {
                around
            }
        }))
    }

    /// How many of a plan's needle points `test` is true of.
    fn count(plan: &StitchPlan, test: impl Fn(Point) -> bool) -> usize {
        plan.runs().flat_map(|r| &r.points).filter(|&&p| test(p)).count()
    }

    fn photo_of(design: &mut Design, id: crate::model::ObjectId) -> &mut PhotoStitch {
        match &mut design.object_mut(id).unwrap().stitch {
            Stitch::Photo(p) => p,
            other => panic!("not a photo: {other:?}"),
        }
    }

    #[test]
    fn a_photo_object_is_sewn_as_rows_over_its_frame() {
        let mut d = Design::new("t");
        let id = d.add_photo("halves", halves(), 60.0).unwrap();
        // In the middle of the hoop, as wide as asked and as tall as the picture makes it.
        let frame = d.object(id).unwrap().bounds();
        assert_eq!((frame.min, frame.max), (pt(-30.0, -20.0), pt(30.0, 20.0)));
        assert_eq!(d.object(id).unwrap().thread, PhotoStitch::DARK_THREAD);
        let sewn = plan(&d);
        assert_eq!(sewn.notes, vec![]);
        // One thread, one line of sewing, all of it within the frame.
        assert_eq!((sewn.blocks.len(), sewn.runs().count()), (1, 1));
        assert!(frame.inflated(1e-6).contains_rect(&sewn.bounds()));
        assert!(sewn.bounds().width() > 59.0 && sewn.bounds().height() > 37.0);
        // Thread where the photo is dark; a running stitch where it's light.
        let (dark, light) = (count(&sewn, |p| p.x < -1.0), count(&sewn, |p| p.x > 1.0));
        assert!(dark > light * 6, "{dark} against {light}");
        // Rows 1.6 mm apart: 25 of them in 40 mm, each crossing the middle.
        let crossings = sewn
            .runs()
            .next()
            .unwrap()
            .points
            .windows(2)
            .filter(|w| (w[0].x < 0.0) != (w[1].x < 0.0))
            .count();
        assert_eq!(crossings, 25);
    }

    #[test]
    fn a_photo_made_bigger_turned_or_flipped_is_sewn_anew() {
        let mut d = Design::new("t");
        d.hoop = crate::model::Hoop::new(200.0, 200.0);
        let id = d.add_photo("halves", halves(), 60.0).unwrap();
        let small = plan(&d).stitch_count();
        // Twice the size is more rows, each longer: not the same stitches stretched.
        d.object_mut(id).unwrap().transform(Transform::scale(2.0, 2.0));
        let big = plan(&d);
        assert!(big.stitch_count() > small * 3, "{} from {small}", big.stitch_count());
        let longest = big
            .runs()
            .flat_map(|r| r.points.windows(2))
            .map(|w| w[0].distance(w[1]))
            .fold(0.0, f64::max);
        // (A running stitch's length, and at the picture's hard edge the
        // swing of the satin it comes out of.)
        assert!(longest < 3.0, "{longest}");
        // Turned a quarter, its dark half is at the top and its rows run down.
        d.object_mut(id)
            .unwrap()
            .transform(Transform::rotate(std::f64::consts::FRAC_PI_2));
        let turned = plan(&d);
        let (top, bottom) = (count(&turned, |p| p.y < -1.0), count(&turned, |p| p.y > 1.0));
        assert!(top > bottom * 6, "{top} against {bottom}");
        assert!(turned.bounds().width() > 78.0 && turned.bounds().height() > 118.0);
        // Flipped, it's at the bottom.
        d.object_mut(id).unwrap().transform(Transform::scale(1.0, -1.0));
        let flipped = plan(&d);
        let (top, bottom) = (count(&flipped, |p| p.y < -1.0), count(&flipped, |p| p.y > 1.0));
        assert!(bottom > top * 6, "{bottom} against {top}");
    }

    #[test]
    fn a_photos_settings_say_how_its_sewn() {
        let mut d = Design::new("t");
        let id = d.add_photo("halves", halves(), 60.0).unwrap();
        let plain = plan(&d);
        // Rows up and down: none crosses from the dark half to the light.
        photo_of(&mut d, id).style = PhotoStyle::Flash(crate::model::FlashRows {
            angle: 90.0,
            ..Default::default()
        });
        let upright = plan(&d);
        let crossings = upright
            .runs()
            .next()
            .unwrap()
            .points
            .windows(2)
            .filter(|w| (w[0].x < 0.0) != (w[1].x < 0.0))
            .count();
        assert_eq!(crossings, 1);
        // Rows further apart are fewer stitches.
        photo_of(&mut d, id).style = PhotoStyle::Flash(crate::model::FlashRows {
            spacing: 3.2,
            ..Default::default()
        });
        assert!(plan(&d).stitch_count() * 3 < plain.stitch_count() * 2);
        // On dark cloth the thread is the light half.
        *photo_of(&mut d, id) = PhotoStitch {
            dark_cloth: true,
            ..PhotoStitch::of(ImageId(1))
        };
        let on_dark = plan(&d);
        let (left, right) = (count(&on_dark, |p| p.x < -1.0), count(&on_dark, |p| p.x > 1.0));
        assert!(right > left * 6, "{right} against {left}");
    }

    #[test]
    fn a_frame_thats_another_shape_sews_what_of_the_picture_is_inside_it() {
        let mut d = Design::new("t");
        let id = d.add_photo("halves", halves(), 60.0).unwrap();
        let whole = plan(&d).stitch_count();
        for reef in [false, true] {
            if reef {
                photo_of(&mut d, id).style = PhotoStyle::Reef(ReefLine::default());
            }
            d.object_mut(id).unwrap().path = Path::ellipse(Point::ZERO, 30.0, 20.0);
            let sewn = plan(&d);
            assert_eq!(sewn.notes, vec![], "reef: {reef}");
            assert!(sewn.stitch_count() > 200, "reef: {reef}");
            if !reef {
                assert!(sewn.stitch_count() < whole);
            }
            // Inside the ellipse, to within a row's breadth of its edge.
            for p in sewn.runs().flat_map(|r| &r.points) {
                let from = (p.x / 30.0).hypot(p.y / 20.0);
                assert!(from < 1.06, "reef {reef}: {p:?} is outside");
            }
            // The dark half is still the left one: the picture lies upright over the shape.
            let (dark, light) = (count(&sewn, |p| p.x < -1.0), count(&sewn, |p| p.x > 1.0));
            assert!(dark > light * 3, "reef {reef}: {dark} against {light}");
            d.object_mut(id).unwrap().path = Path::rect(Rect::centered(Point::ZERO, 60.0, 40.0));
        }
    }

    #[test]
    fn a_reef_photo_is_one_line_that_ends_where_it_began() {
        let mut d = Design::new("t");
        let id = d.add_photo("halves", halves(), 60.0).unwrap();
        let rows = plan(&d).stitch_count();
        photo_of(&mut d, id).style = PhotoStyle::Reef(ReefLine::default());
        let sewn = plan(&d);
        assert_eq!((sewn.notes.len(), sewn.runs().count()), (0, 1));
        let line = &sewn.runs().next().unwrap().points;
        assert!(line[0].distance(line[line.len() - 1]) < 1e-9);
        assert!(
            sewn.stitch_count() < rows,
            "far fewer stitches than rows: {} of {rows}",
            sewn.stitch_count()
        );
        let (dark, light) = (count(&sewn, |p| p.x < -1.0), count(&sewn, |p| p.x > 1.0));
        assert!(dark > light * 3, "{dark} against {light}");
        // Planned again with nothing changed, it's the same line; a maze is another.
        assert_eq!(plan(&d).runs().next().unwrap().points, *line);
        photo_of(&mut d, id).style = PhotoStyle::Reef(ReefLine {
            winding: ReefLine::MAZE,
            ..Default::default()
        });
        assert_ne!(plan(&d).runs().next().unwrap().points, *line);
    }

    #[test]
    fn with_its_background_gone_only_the_subject_is_sewn() {
        let mut d = Design::new("t");
        let id = d
            .add_photo("portrait", portrait([235, 230, 222, 255], [120, 110, 100, 255]), 80.0)
            .unwrap();
        let whole = plan(&d);
        photo_of(&mut d, id).background = Some(PhotoStitch::BACKGROUND_TOLERANCE);
        let subject = plan(&d);
        assert_eq!((subject.notes.len(), subject.runs().count()), (0, 1));
        assert!(subject.stitch_count() > 300);
        // The disc is 28 mm across the middle of a picture 80 by 40.
        assert!(subject.runs().flat_map(|r| &r.points).all(|p| p.length() < 14.0 + 1.5));
        assert!(whole.bounds().width() > 79.0 && subject.bounds().width() < 31.0);
        // A photo that's all background has nothing left, and says so.
        let mut d = Design::new("t");
        let id = d
            .add_photo("plain", portrait([120, 110, 100, 255], [120, 110, 100, 255]), 80.0)
            .unwrap();
        photo_of(&mut d, id).background = Some(0.3);
        let nothing = plan(&d);
        assert_eq!(nothing.stitch_count(), 0);
        assert!(
            nothing.notes[0].message.contains("nothing of the photo left"),
            "{:?}",
            nothing.notes
        );
    }

    #[test]
    fn a_photo_that_cant_be_sewn_says_why() {
        let frame = || Path::rect(Rect::centered(Point::ZERO, 40.0, 40.0));
        let said = |d: &Design| {
            let sewn = plan(d);
            assert_eq!(sewn.stitch_count(), 0);
            sewn.notes
                .iter()
                .map(|n| n.message.clone())
                .collect::<Vec<_>>()
                .join(" ")
        };
        // Its picture isn't in the design.
        let mut d = Design::new("t");
        d.add(Object::new(
            frame(),
            Stitch::Photo(PhotoStitch::of(ImageId(9))),
            Color::BLACK,
        ));
        assert_eq!(said(&d), "This photo isn't sewn: its picture isn't in the design.");
        // Its picture's file isn't one.
        let mut d = Design::new("t");
        let image = d.add_image("junk", b"junk".to_vec());
        d.add(Object::new(
            frame(),
            Stitch::Photo(PhotoStitch::of(image)),
            Color::BLACK,
        ));
        assert!(
            said(&d).starts_with("This photo isn't sewn: its picture can't be read"),
            "{}",
            said(&d)
        );
        // Brought in as a photo, such a file is refused and nothing kept.
        assert!(d.add_photo("junk", b"more junk".to_vec(), 50.0).is_err());
        assert_eq!((d.images.len(), d.objects.len()), (1, 1));
        // Too small, too big, or pushed over into a sliver.
        let mut d = Design::new("t");
        let id = d.add_photo("halves", halves(), 4.0).unwrap();
        assert!(said(&d).contains("5 to 1000 mm"), "{}", said(&d));
        d.object_mut(id).unwrap().transform(Transform::scale(400.0, 400.0));
        assert!(said(&d).contains("5 to 1000 mm"));
        d.object_mut(id).unwrap().path =
            Path::polyline(&[pt(0.0, 0.0), pt(50.0, 0.0), pt(100.0, 1.0), pt(50.0, 1.0)], true);
        assert!(said(&d).contains("5 to 1000 mm"));
        // Too many stitches.
        d.object_mut(id).unwrap().path = Path::rect(Rect::centered(Point::ZERO, 900.0, 600.0));
        photo_of(&mut d, id).style = PhotoStyle::Flash(crate::model::FlashRows {
            spacing: 0.8,
            ..Default::default()
        });
        assert!(said(&d).contains("over 400000 stitches"), "{}", said(&d));
    }

    #[test]
    fn a_design_keeps_its_photo_and_its_picture_in_its_file() {
        let mut d = Design::new("t");
        let id = d.add_photo("halves", halves(), 60.0).unwrap();
        // The same file again is the same picture.
        let again = d.add_photo("halves again", halves(), 30.0).unwrap();
        assert_eq!(d.images.len(), 1);
        d.remove(again);
        *photo_of(&mut d, id) = PhotoStitch {
            style: PhotoStyle::Reef(ReefLine {
                spacing: 1.2,
                seed: 7,
                ..Default::default()
            }),
            contrast: 20.0,
            background: Some(0.4),
            ..PhotoStitch::of(ImageId(1))
        };
        let text = d.to_json();
        for part in [
            r#""kind": "photo""#,
            r#""style": "reef""#,
            r#""image": 1"#,
            r#""seed": 7"#,
            r#""data": "iVBOR"#,
        ] {
            assert!(text.contains(part), "no {part} in the file");
        }
        let back = Design::from_json(&text).unwrap();
        assert_eq!(back, d);
        assert_eq!(back.image(ImageId(1)).unwrap().data(), halves().as_slice());
        // What isn't said of a photo is as a photo first comes in.
        let brief = text.replace(r#""style": "reef""#, r#""style": "flash""#);
        let back = Design::from_json(&brief).unwrap();
        let Stitch::Photo(p) = &back.objects[0].stitch else {
            panic!()
        };
        assert_eq!(
            p.style,
            PhotoStyle::Flash(crate::model::FlashRows {
                spacing: 1.2,
                ..Default::default()
            })
        );
        // A picture no photo is sewn from any more can be let go.
        let mut d = back;
        d.remove(id);
        d.drop_unused_images();
        assert!(d.images.is_empty());
    }

    #[test]
    fn a_photo_goes_into_a_machine_file_like_anything_else() {
        use crate::formats::{Format, read, write};
        let mut d = Design::new("t");
        d.add_photo("halves", halves(), 60.0).unwrap();
        let sewn = plan(&d);
        for format in Format::ALL {
            let back = read(&write(&sewn, format, crate::model::Lock::NONE).unwrap(), format).unwrap();
            assert_eq!(back.runs().count(), 1, "{format:?}");
            // (A stitch shorter than a machine's step isn't one.)
            let lost = sewn.stitch_count() - back.stitch_count();
            assert!(
                lost * 100 < sewn.stitch_count(),
                "{format:?}: {lost} of {}",
                sewn.stitch_count()
            );
            let (a, b) = (sewn.bounds(), back.bounds());
            assert!(
                (a.width() - b.width()).abs() < 0.2 && (a.height() - b.height()).abs() < 0.2,
                "{format:?}"
            );
        }
    }
}
