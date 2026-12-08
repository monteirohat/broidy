//! A design: the objects drawn on the cloth, in the order they're sewn,
//! with the hoop and the cloth they're for.

use super::color::Color;
use super::fabric::Fabric;
use super::image::{Image, ImageId};
use super::stitch::{PhotoStitch, Stitch};
use crate::geom::{Area, FLATTEN_TOLERANCE, FillRule, Path, Point, Rect, Transform};
use crate::raster::RasterError;
use serde::{Deserialize, Serialize};

fn is_false(v: &bool) -> bool {
    !*v
}

/// An object's name within its design: it stays the same however the
/// object is moved, reshaped or reordered, and is never given to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ObjectId(pub u64);

/// One thing drawn on the cloth: an outline, and how it's sewn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Object {
    /// Given by the design when the object is added (see [`Design::add`]).
    pub id: ObjectId,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The outline, mm, measured from the middle of the hoop.
    pub path: Path,
    /// Which parts of the outline are inside, for the stitches that
    /// cover an area.
    #[serde(default)]
    pub fill_rule: FillRule,
    pub stitch: Stitch,
    pub thread: Color,
    /// Not shown and not sewn.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// Not to be picked or moved on the canvas. It sews as usual.
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
    /// Cut the thread after this object, wherever the next one is.
    #[serde(default, skip_serializing_if = "is_false")]
    pub trim_after: bool,
    /// Pause the machine after this object (to lay down appliqué cloth,
    /// or foam).
    #[serde(default, skip_serializing_if = "is_false")]
    pub stop_after: bool,
}

impl Object {
    /// An object not yet in a design: [`Design::add`] gives it its id.
    pub fn new(path: Path, stitch: Stitch, thread: Color) -> Object {
        Object {
            id: ObjectId(0),
            name: String::new(),
            path,
            fill_rule: FillRule::default(),
            stitch,
            thread,
            hidden: false,
            locked: false,
            trim_after: false,
            stop_after: false,
        }
    }

    pub fn named(mut self, name: impl Into<String>) -> Object {
        self.name = name.into();
        self
    }

    /// What the outline encloses.
    pub fn area(&self) -> Area {
        Area::from_path(&self.path, self.fill_rule, FLATTEN_TOLERANCE)
    }

    pub fn bounds(&self) -> Rect {
        self.path.tight_bounds()
    }

    /// Moves, turns or resizes the outline. A fill's rows turn with it.
    pub fn transform(&mut self, t: Transform) {
        self.path = self.path.transformed(t);
        if let Stitch::Fill(fill) = &mut self.stitch {
            // Where a level row points after the transform.
            let turned = t.apply_vector(crate::geom::Point::from_angle(fill.angle.to_radians()));
            if turned.length() > 1e-9 {
                fill.angle = turned.angle().to_degrees();
            }
        }
        if let Stitch::Satin(satin) = &mut self.stitch {
            satin.width *= t.mean_scale();
        }
    }
}

/// The frame the cloth is held in: what there's room to sew. Millimetres.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hoop {
    pub width: f64,
    pub height: f64,
}

impl Default for Hoop {
    fn default() -> Self {
        Hoop {
            width: 100.0,
            height: 100.0,
        }
    }
}

impl Hoop {
    /// The sizes hoops usually come in, smallest first.
    pub const SIZES: [Hoop; 10] = [
        Hoop::new(20.0, 60.0),
        Hoop::new(70.0, 70.0),
        Hoop::new(100.0, 100.0),
        Hoop::new(110.0, 110.0),
        Hoop::new(130.0, 180.0),
        Hoop::new(140.0, 200.0),
        Hoop::new(160.0, 260.0),
        Hoop::new(200.0, 200.0),
        Hoop::new(200.0, 300.0),
        Hoop::new(240.0, 360.0),
    ];

    pub const fn new(width: f64, height: f64) -> Hoop {
        Hoop { width, height }
    }

    /// The sewing field, centred on the origin.
    pub fn rect(&self) -> Rect {
        Rect::centered(crate::geom::Point::ZERO, self.width, self.height)
    }
}

/// How the thread is tied where it starts and before it's cut.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LockStyle {
    /// No tie: the machine's own, or none.
    None,
    /// A few short stitches forward and back along the line.
    #[default]
    Back,
    /// A few short stitches round a small triangle.
    Triangle,
}

/// The tie stitches (see [`LockStyle`]).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lock {
    pub style: LockStyle,
    /// The length of each tie stitch, mm.
    pub length: f64,
    /// How many stitches the tie has.
    pub stitches: u32,
}

impl Default for Lock {
    fn default() -> Self {
        Lock {
            style: LockStyle::Back,
            length: 0.4,
            stitches: 4,
        }
    }
}

impl Lock {
    pub const NONE: Lock = Lock {
        style: LockStyle::None,
        length: 0.4,
        stitches: 0,
    };
}

/// The settings that hold for the whole design.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Stitches shorter than this, mm, are merged into their neighbours.
    pub min_stitch: f64,
    pub lock: Lock,
    /// Don't fill what a fill sewn later will cover.
    pub remove_overlaps: bool,
    /// How far a fill still reaches under the one that covers it, mm, so
    /// no cloth shows between them.
    pub overlap: f64,
    /// A gap up to this long, mm, is sewn straight across, in the open,
    /// rather than cut. 0: only the shortest hops are.
    pub connect: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            min_stitch: 0.2,
            lock: Lock::default(),
            remove_overlaps: true,
            overlap: 0.5,
            connect: 0.0,
        }
    }
}

/// The version of the design file this engine writes.
pub const FILE_VERSION: u32 = 1;

fn file_version() -> u32 {
    FILE_VERSION
}

/// A design.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Design {
    /// The file's version (see [`FILE_VERSION`]).
    #[serde(rename = "broidy", default = "file_version")]
    pub version: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub hoop: Hoop,
    #[serde(default)]
    pub fabric: Fabric,
    #[serde(default)]
    pub settings: Settings,
    /// The objects, in the order they're sewn: the last is on top.
    #[serde(default)]
    pub objects: Vec<Object>,
    /// The pictures its photos are sewn from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<Image>,
    /// The id the next object added will get.
    #[serde(default)]
    next_id: u64,
}

impl Default for Design {
    fn default() -> Self {
        Design::new("")
    }
}

/// A design file that couldn't be read.
#[derive(Debug)]
pub enum DesignError {
    /// Not a design file, or a damaged one.
    Malformed(serde_json::Error),
    /// Written by a later engine than this one.
    TooNew(u32),
}

impl std::fmt::Display for DesignError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DesignError::Malformed(e) => write!(f, "not a design file: {e}"),
            DesignError::TooNew(v) => write!(f, "this design was saved by a newer version (file version {v})"),
        }
    }
}

impl std::error::Error for DesignError {}

impl Design {
    pub fn new(name: impl Into<String>) -> Design {
        Design {
            version: FILE_VERSION,
            name: name.into(),
            hoop: Hoop::default(),
            fabric: Fabric::default(),
            settings: Settings::default(),
            objects: Vec::new(),
            images: Vec::new(),
            next_id: 1,
        }
    }

    /// Adds an object, to be sewn last, and gives it its id.
    pub fn add(&mut self, mut object: Object) -> ObjectId {
        // A file edited by hand may hold ids past the counter.
        let taken = self.objects.iter().map(|o| o.id.0).max().unwrap_or(0);
        let id = ObjectId(self.next_id.max(taken + 1).max(1));
        self.next_id = id.0 + 1;
        object.id = id;
        self.objects.push(object);
        id
    }

    pub fn index_of(&self, id: ObjectId) -> Option<usize> {
        self.objects.iter().position(|o| o.id == id)
    }

    pub fn object(&self, id: ObjectId) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id)
    }

    pub fn object_mut(&mut self, id: ObjectId) -> Option<&mut Object> {
        self.objects.iter_mut().find(|o| o.id == id)
    }

    pub fn remove(&mut self, id: ObjectId) -> Option<Object> {
        self.index_of(id).map(|i| self.objects.remove(i))
    }

    /// A copy of an object, moved by `offset` and sewn last.
    pub fn duplicate(&mut self, id: ObjectId, offset: crate::geom::Point) -> Option<ObjectId> {
        let mut copy = self.object(id)?.clone();
        copy.path = copy.path.transformed(Transform::translate(offset));
        Some(self.add(copy))
    }

    /// Moves an object to place `to` in the sewing order (0 is sewn first).
    pub fn reorder(&mut self, id: ObjectId, to: usize) -> bool {
        let Some(from) = self.index_of(id) else { return false };
        let object = self.objects.remove(from);
        self.objects.insert(to.min(self.objects.len()), object);
        true
    }

    /// Keeps a picture (a PNG or JPEG file's bytes) in the design, for
    /// photos to be sewn from. A file it already has is the same picture.
    pub fn add_image(&mut self, name: impl Into<String>, file: Vec<u8>) -> ImageId {
        self.keep_image(Image::new(name, file))
    }

    fn keep_image(&mut self, mut image: Image) -> ImageId {
        if let Some(same) = self.images.iter().find(|i| i.data() == image.data()) {
            return same.id;
        }
        image.id = ImageId(self.images.iter().map(|i| i.id.0).max().unwrap_or(0) + 1);
        self.images.push(image);
        self.images[self.images.len() - 1].id
    }

    pub fn image(&self, id: ImageId) -> Option<&Image> {
        self.images.iter().find(|i| i.id == id)
    }

    /// Lets go of the pictures no photo is sewn from any more.
    pub fn drop_unused_images(&mut self) {
        let objects = &self.objects;
        self.images.retain(|i| {
            objects
                .iter()
                .any(|o| matches!(&o.stitch, Stitch::Photo(p) if p.image == i.id))
        });
    }

    /// Brings a photo in: the picture is kept in the design, and an
    /// object added in the middle of the hoop, `width` mm wide and as
    /// tall as the picture's proportions make it, to be sewn as Flash
    /// rows in a dark thread. A file that isn't a picture is refused, and
    /// nothing kept.
    pub fn add_photo(&mut self, name: impl Into<String>, file: Vec<u8>, width: f64) -> Result<ObjectId, RasterError> {
        let name = name.into();
        let image = Image::new(name.clone(), file);
        let aspect = image.picture()?.aspect();
        // (Kept as it was read: its file isn't read again.)
        let id = self.keep_image(image);
        let frame = Path::rect(Rect::centered(Point::ZERO, width, width * aspect));
        let photo = Object::new(frame, Stitch::Photo(PhotoStitch::of(id)), PhotoStitch::DARK_THREAD);
        Ok(self.add(photo.named(name)))
    }

    /// The box round everything that's sewn.
    pub fn bounds(&self) -> Rect {
        self.objects
            .iter()
            .filter(|o| !o.hidden)
            .fold(Rect::EMPTY, |r, o| r.union(o.bounds()))
    }

    /// The threads the design uses, in the order they're first sewn.
    pub fn threads(&self) -> Vec<Color> {
        let mut out: Vec<Color> = Vec::new();
        for o in self.objects.iter().filter(|o| !o.hidden) {
            if !out.contains(&o.thread) {
                out.push(o.thread);
            }
        }
        out
    }

    /// The design as the text of a design file.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a design is always writable")
    }

    /// Reads a design file's text.
    pub fn from_json(text: &str) -> Result<Design, DesignError> {
        // The version first, on its own: a newer file may hold things
        // this engine can't read at all.
        #[derive(Deserialize)]
        struct Version {
            #[serde(rename = "broidy")]
            version: Option<u32>,
        }
        let v: Version = serde_json::from_str(text).map_err(DesignError::Malformed)?;
        if let Some(v) = v.version
            && v > FILE_VERSION
        {
            return Err(DesignError::TooNew(v));
        }
        let mut design: Design = serde_json::from_str(text).map_err(DesignError::Malformed)?;
        design.version = FILE_VERSION;
        // No two objects may share an id, whatever the file says.
        let mut seen = std::collections::HashSet::new();
        let mut next = design
            .objects
            .iter()
            .map(|o| o.id.0)
            .max()
            .unwrap_or(0)
            .max(design.next_id.saturating_sub(1))
            + 1;
        for o in &mut design.objects {
            if o.id.0 == 0 || !seen.insert(o.id) {
                o.id = ObjectId(next);
                next += 1;
                seen.insert(o.id);
            }
        }
        design.next_id = next;
        Ok(design)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;
    use crate::model::{FillStitch, RunStitch};

    fn sample() -> Design {
        let mut d = Design::new("Sample");
        d.add(
            Object::new(
                Path::rect(Rect::centered(pt(0.0, 0.0), 20.0, 10.0)),
                Stitch::Fill(FillStitch::default()),
                Color::rgb(200, 30, 30),
            )
            .named("Box"),
        );
        d.add(Object::new(
            Path::line(pt(-10.0, 8.0), pt(10.0, 8.0)),
            Stitch::Run(RunStitch::default()),
            Color::BLACK,
        ));
        d
    }

    #[test]
    fn ids_are_given_once() {
        let mut d = sample();
        let ids: Vec<u64> = d.objects.iter().map(|o| o.id.0).collect();
        assert_eq!(ids, vec![1, 2]);
        d.remove(ObjectId(2));
        let again = d.add(Object::new(Path::new(), Stitch::Manual, Color::BLACK));
        assert_eq!(again, ObjectId(3));
        let copy = d.duplicate(ObjectId(1), pt(5.0, 0.0)).unwrap();
        assert_eq!(copy, ObjectId(4));
        assert_eq!(d.object(copy).unwrap().bounds().center(), pt(5.0, 0.0));
    }

    #[test]
    fn a_file_round_trips() {
        let d = sample();
        let text = d.to_json();
        assert_eq!(Design::from_json(&text).unwrap(), d);
        assert!(text.contains("\"broidy\": 1"));
    }

    #[test]
    fn a_newer_file_is_refused_and_a_bare_one_read() {
        assert!(matches!(
            Design::from_json(r#"{"broidy": 99}"#),
            Err(DesignError::TooNew(99))
        ));
        let d = Design::from_json("{}").unwrap();
        assert_eq!(d.hoop, Hoop::default());
        assert!(matches!(Design::from_json("nonsense"), Err(DesignError::Malformed(_))));
    }

    #[test]
    fn shared_ids_in_a_file_are_told_apart() {
        let text = r##"{"objects":[
            {"id":1,"path":"M 0 0 L 1 0","stitch":{"kind":"run"},"thread":"#000000"},
            {"id":1,"path":"M 0 1 L 1 1","stitch":{"kind":"run"},"thread":"#000000"}]}"##;
        let mut d = Design::from_json(text).unwrap();
        assert_eq!(d.objects[0].id, ObjectId(1));
        assert_eq!(d.objects[1].id, ObjectId(2));
        assert_eq!(
            d.add(Object::new(Path::new(), Stitch::Manual, Color::BLACK)),
            ObjectId(3)
        );
    }

    #[test]
    fn reorders_and_lists_threads() {
        let mut d = sample();
        assert!(d.reorder(ObjectId(2), 0));
        assert_eq!(d.objects[0].id, ObjectId(2));
        assert_eq!(d.threads(), vec![Color::BLACK, Color::rgb(200, 30, 30)]);
    }

    #[test]
    fn a_fill_turns_with_its_object() {
        let mut d = sample();
        let o = d.object_mut(ObjectId(1)).unwrap();
        o.transform(Transform::rotate(std::f64::consts::FRAC_PI_2));
        let Stitch::Fill(f) = &o.stitch else { panic!() };
        assert!((f.angle - 90.0).abs() < 1e-9);
    }
}
