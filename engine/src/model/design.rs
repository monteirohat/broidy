//! A design: the objects drawn on the cloth, in the order they're sewn,
//! with the hoop and the cloth they're for.

use super::arrange::{GroupId, Layer, LayerId, ObjectGroup};
use super::color::{Color, Spool};
use super::copies::{CopyOf, Placed};
use super::edited::Stitches;
use super::fabric::{Fabric, FabricPreset};
use super::image::{Image, ImageId};
use super::lettering::Lettering;
use super::reference::Reference;
use super::stitch::{BorderStitch, OwnPattern, PhotoStitch, SatinColumn, Stitch};
use crate::geom::{Area, FLATTEN_TOLERANCE, FillRule, Flat, Path, Point, Rect, Transform, polyline};
use crate::raster::RasterError;
use crate::weave::Weave;
use serde::{Deserialize, Serialize};

fn is_false(v: &bool) -> bool {
    !*v
}

pub(super) fn is_nought(v: &f64) -> bool {
    *v == 0.0
}

/// An angle turned by as much as `t` turns what it moves, degrees, -180
/// to 180. Turned over (flipped), it's as far the other way.
pub(super) fn turned_by(angle: f64, t: Transform) -> f64 {
    let turned = if t.determinant() < 0.0 {
        -angle
    } else {
        angle + t.b.atan2(t.a).to_degrees()
    };
    let mut kept = turned % 360.0;
    if kept > 180.0 {
        kept -= 360.0;
    }
    if kept <= -180.0 {
        kept += 360.0;
    }
    // (A hair either side of a whole degree is the whole degree.)
    let whole = kept.round();
    if (kept - whole).abs() < 1e-9 { whole } else { kept }
}

/// How near the outline of what an object covers keeps to its curves,
/// mm (a border sewn along it reads how it bends).
const OUTLINE_TOLERANCE: f64 = 0.01;
/// The least there is of an outline for a border to go round it, mm:
/// less, and its few stitches would only be a knot.
const LEAST_ROUND: f64 = 4.0;

/// How the thread gets from an object to the next one, where it isn't
/// cut or changed between them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Carry {
    /// The needle is carried there without sewing: a loose thread
    /// across the cloth, to snip by hand.
    Jump,
    /// It's sewn straight there, in running stitches.
    Run,
    /// It's sewn there in running stitches by a way drawn by hand:
    /// through these points, in order (where it can be hidden under
    /// what's sewn later, or along an edge).
    Along(Vec<crate::geom::Point>),
}

/// What the thread does once an object is sewn, on its way to the next:
/// the one thing said of it, of all an object can say (see
/// [`Object::after`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum After {
    /// It's cut.
    Trim,
    /// It isn't cut: the needle is carried to the next object without
    /// sewing, a loose thread across the cloth to snip by hand.
    Jump,
    /// It isn't cut: it's sewn on to the next object, in running
    /// stitches.
    Run,
    /// The machine stops there, though the next object is in the same
    /// thread.
    Stop,
}

/// An object's name within its design: it stays the same however the
/// object is moved, reshaped or reordered, and is never given to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ObjectId(pub u64);

/// An object as a shape, with no stitch on it (see [`Object::as_drawn`]).
#[derive(Clone, Debug, PartialEq)]
pub enum AsDrawn {
    /// What it covers.
    Area(Area),
    /// The lines it's sewn along.
    Lines(Vec<Flat>),
}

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
    /// Which spool that is, where it was picked from a maker's chart or
    /// given a name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spool: Option<Spool>,
    /// Not shown and not sewn.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// Not to be picked or moved on the canvas. It sews as usual.
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
    /// How far it's been turned since it was drawn, degrees, the way a
    /// clock's hands go: -180 to 180. Turned over, it's turned as far
    /// the other way (see [`Object::transform`]).
    #[serde(default, skip_serializing_if = "is_nought")]
    pub angle: f64,
    /// Cut the thread before this object, however near the one before
    /// it ends.
    #[serde(default, skip_serializing_if = "is_false")]
    pub trim_before: bool,
    /// Cut the thread after this object, wherever the next one is.
    #[serde(default, skip_serializing_if = "is_false")]
    pub trim_after: bool,
    /// Pause the machine after this object (to lay down appliqué cloth,
    /// or foam).
    #[serde(default, skip_serializing_if = "is_false")]
    pub stop_after: bool,
    /// How the thread goes on to the next object, where that's in the
    /// same thread and neither a cut nor a pause is asked for. None:
    /// sewn straight on where the next is a hop away, cut otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carry_after: Option<Carry>,
    /// Sewn whole, even where a fill sewn later covers it (see
    /// [`Settings::remove_overlaps`]): for what's meant to stand up
    /// under the fill, or to show through it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub keep: bool,
    /// Where the thread comes in: sewing starts at the place nearest
    /// this point that the object can be started from. None: nearest
    /// where the needle already is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<crate::geom::Point>,
    /// Where the thread leaves: sewing ends as near this point as the
    /// object can be ended, so what's sewn next is close by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<crate::geom::Point>,
    /// The order its parts are sewn in, where that's said, of an
    /// object sewn in more than one (the columns of a satin found in a
    /// shape, a letter's say; see [`crate::plan::Part`]): each place
    /// names the part whose thread is nearest it, and the parts named
    /// are sewn one after another as they're named, a later one over an
    /// earlier where they meet. Parts that aren't named are left to
    /// the plan, among them; a place that's on no part any more names
    /// none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<crate::geom::Point>,
    /// The words the outline was set from, when it's lettering.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lettering: Option<Lettering>,
    /// The words its outline was made from, where it was lettering and
    /// has been made a shape like any other: kept so it can be made
    /// lettering again (see [`Object::create_outlines`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outlined: Option<Lettering>,
    /// Its stitches as set by hand, sewn in place of what the engine
    /// would make of it for as long as it's the object they were made
    /// of (see [`Design::set_stitches`] and [`Object::own_stitches`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stitches: Option<Stitches>,
    /// The layer it's in (see [`Design::set_layer`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<LayerId>,
    /// The group it's part of (see [`Design::group`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<GroupId>,
    /// What it's a copy of, where it follows another object: made of
    /// it again whenever that one is changed (see [`Design::follow`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_of: Option<CopyOf>,
    /// All it's been moved, turned and resized by since the design was
    /// opened, one after another (see [`Object::transform`]): how its
    /// copies know it was moved and not reshaped. Not kept in a file.
    #[serde(skip)]
    pub placed: Placed,
}

impl Object {
    /// What the thread does once this object is sewn: the machine
    /// stops, where that's asked; or else the thread is cut, where
    /// that is; or else it's carried or sewn on to the next. With
    /// nothing asked, it's a cut (but for a next object a hop away,
    /// which is sewn straight on to: see [`Object::carry_after`]).
    pub fn after(&self) -> After {
        match (self.stop_after, self.trim_after, &self.carry_after) {
            (true, _, _) => After::Stop,
            (false, true, _) | (false, false, None) => After::Trim,
            (false, false, Some(Carry::Jump)) => After::Jump,
            (false, false, Some(Carry::Run | Carry::Along(_))) => After::Run,
        }
    }

    /// Says what the thread does once this object is sewn, in place of
    /// whatever was said. (A way drawn by hand to the next is kept
    /// where it's still sewn on to.)
    pub fn set_after(&mut self, after: After) {
        self.stop_after = after == After::Stop;
        self.trim_after = after == After::Trim;
        self.carry_after = match (after, self.carry_after.take()) {
            (After::Jump, _) => Some(Carry::Jump),
            (After::Run, Some(along @ Carry::Along(_))) => Some(along),
            (After::Run, _) => Some(Carry::Run),
            (After::Trim | After::Stop, _) => None,
        };
    }

    /// What's said of the thread once this object is sewn (see
    /// [`Object::after`]): None, where nothing is, and it's the plan's
    /// to choose. A cut said is said, though it's what the plan does
    /// where the next object is far.
    pub fn said_after(&self) -> Option<After> {
        (self.stop_after || self.trim_after || self.carry_after.is_some()).then(|| self.after())
    }

    /// Leaves what the thread does once this object is sewn to the plan
    /// again, with nothing said of it: sewn straight on to a next
    /// object a hop away, or where the thread blends into what's there,
    /// and cut elsewhere.
    pub fn plan_after(&mut self) {
        self.stop_after = false;
        self.trim_after = false;
        self.carry_after = None;
    }

    /// The place on its outline nearest `p`: where a point that says
    /// where its sewing starts or ends is put (see [`Object::start`]).
    /// None, of an outline with nothing to it.
    pub fn on_outline(&self, p: crate::geom::Point) -> Option<crate::geom::Point> {
        (self.path.subpaths.iter())
            .filter_map(|subpath| subpath.nearest(p))
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(_, at, _)| at)
    }

    /// An object not yet in a design: [`Design::add`] gives it its id.
    pub fn new(path: Path, stitch: Stitch, thread: Color) -> Object {
        Object {
            id: ObjectId(0),
            name: String::new(),
            path,
            fill_rule: FillRule::default(),
            stitch,
            thread,
            spool: None,
            hidden: false,
            locked: false,
            angle: 0.0,
            trim_before: false,
            trim_after: false,
            stop_after: false,
            carry_after: None,
            keep: false,
            start: None,
            end: None,
            order: Vec::new(),
            lettering: None,
            outlined: None,
            stitches: None,
            layer: None,
            group: None,
            copy_of: None,
            placed: Placed::default(),
        }
    }

    pub fn named(mut self, name: impl Into<String>) -> Object {
        self.name = name.into();
        self
    }

    /// Makes lettering a shape like any other: its outline is the
    /// object's own from now on, to be reshaped, cut and joined as
    /// shapes are, and no longer set from its words. It's sewn as it
    /// was. The words are kept (see [`Object::outlined`]), and
    /// [`crate::text::restore`] makes it lettering again. False, of an
    /// object that isn't lettering.
    pub fn create_outlines(&mut self) -> bool {
        match self.lettering.take() {
            Some(lettering) => {
                self.outlined = Some(lettering);
                true
            }
            None => false,
        }
    }

    /// The words the object's outline is of: its lettering, or what it
    /// was before it was made a shape.
    pub fn letters(&self) -> Option<&Lettering> {
        self.lettering.as_ref().or(self.outlined.as_ref())
    }

    /// What the outline encloses.
    pub fn area(&self) -> Area {
        Area::from_path(&self.path, self.fill_rule, FLATTEN_TOLERANCE)
    }

    pub fn bounds(&self) -> Rect {
        self.path.tight_bounds()
    }

    /// The cloth the object's stitches cover, as a shape: what a fill's
    /// outline encloses, a satin's column from edge to edge, the letters
    /// of a text, a photo's frame. None, of what's sewn along a line and
    /// has no width (a running stitch, a blanket stitch, a border,
    /// lettering in a single-line font).
    pub fn covered(&self) -> Option<Area> {
        let enclosed = || Area::from_path(&self.path, self.fill_rule, OUTLINE_TOLERANCE);
        let area = match &self.stitch {
            Stitch::Satin(satin) => match satin.column {
                SatinColumn::Auto => enclosed(),
                // Between its two sides: along one and back along the
                // other; or, where both go round, what's between them.
                SatinColumn::Rails => {
                    let flat = self.path.flatten(OUTLINE_TOLERANCE);
                    let [a, b, ..] = &flat[..] else {
                        return None;
                    };
                    if a.closed && b.closed {
                        let area = Area::from_rings(&[a.points.clone(), b.points.clone()], FillRule::EvenOdd);
                        return (!area.is_empty()).then_some(area);
                    }
                    let (Some(&end), Some(&first), Some(&last)) = (a.points.last(), b.points.first(), b.points.last())
                    else {
                        return None;
                    };
                    let mut ring = a.points.clone();
                    if end.distance(last) <= end.distance(first) {
                        ring.extend(b.points.iter().rev());
                    } else {
                        ring.extend(b.points.iter());
                    }
                    Area::from_rings(&[ring], FillRule::NonZero)
                }
                // Half its width either side of its line, its ends square.
                SatinColumn::Centerline => {
                    let mut all = Area::empty();
                    for line in self.path.flatten(OUTLINE_TOLERANCE) {
                        let side = |d: f64| polyline::offset(&line.points, d, line.closed, 2.0);
                        let (a, b) = (side(satin.width / 2.0), side(-satin.width / 2.0));
                        let column = if line.closed {
                            Area::from_rings(&[a, b], FillRule::EvenOdd)
                        } else {
                            let ring: Vec<Point> = a.into_iter().chain(b.into_iter().rev()).collect();
                            Area::from_rings(&[ring], FillRule::NonZero)
                        };
                        all = all.union(&column);
                    }
                    all
                }
            },
            Stitch::Photo(_) => enclosed(),
            stitch if stitch.covers_area() => enclosed(),
            _ => return None,
        };
        (!area.is_empty()).then_some(area)
    }

    /// The object as a shape, flat, whatever its stitches are: what it
    /// covers, where it's sewn solid over what its outline goes round (a
    /// fill, a contour, an appliqué, a meander, ripples, cross stitch, a
    /// tartan), where it's a satin, from edge to edge of its column,
    /// and where it's filled with yarn; of anything else (a running stitch, a border, a pattern of lines
    /// or of figures, a photo's frame), the outline itself, as lines.
    pub fn as_drawn(&self) -> AsDrawn {
        let solid = matches!(
            self.stitch,
            Stitch::Fill(_)
                | Stitch::Contour(_)
                | Stitch::Applique(_)
                | Stitch::Meander(_)
                | Stitch::Ripple(_)
                | Stitch::Cross(_)
                | Stitch::Tartan(_)
                | Stitch::Satin(_)
        );
        // (Yarn laid over a shape covers nothing that's cut from under
        // it, and is drawn as the shape it fills all the same.)
        let yarn = matches!(&self.stitch, Stitch::Couching(couching) if couching.fills(&self.path));
        let filled = || {
            let area = Area::from_path(&self.path, self.fill_rule, OUTLINE_TOLERANCE);
            (!area.is_empty()).then_some(area)
        };
        match self.covered().filter(|_| solid).or_else(|| yarn.then(filled).flatten()) {
            Some(area) => AsDrawn::Area(area),
            None => AsDrawn::Lines(self.path.flatten(OUTLINE_TOLERANCE)),
        }
    }

    /// How far past its outline the object's stitches are carried on
    /// `cloth`, mm, for the pull: a fill's rows and a tartan's past their
    /// ends, a satin's stitches past its edges. Nothing, of what's sewn
    /// within its outline.
    pub fn pull(&self, cloth: &FabricPreset) -> f64 {
        match &self.stitch {
            Stitch::Fill(fill) => fill.pull.unwrap_or(cloth.fill_pull).max(0.0),
            Stitch::Tartan(_) => cloth.fill_pull.max(0.0),
            Stitch::Satin(satin) => satin.pull.unwrap_or(cloth.satin_pull).max(0.0),
            _ => 0.0,
        }
    }

    /// A border round the object: a new object, the outline of what this
    /// one covers (round a fill and round each hole in it, round a
    /// satin's column, round each letter of a text and what's inside it,
    /// round a photo's frame), sewn as a border in a dark tone of this
    /// one's thread. None, of what has no outline (see
    /// [`Object::covered`]) or too little of one to sew round.
    pub fn border(&self) -> Option<Object> {
        self.border_past(0.0)
    }

    /// The border round the object (see [`Object::border`]) `past` mm
    /// outside what it covers all round, its corners as sharp as the
    /// outline's: with the object's pull on the cloth it's sewn on (see
    /// [`Object::pull`]), round the outside of its stitches, where the
    /// border on the outline itself would lie under their ends.
    pub fn border_past(&self, past: f64) -> Option<Object> {
        let covered = self.covered()?;
        let covered = if past > 0.0 {
            covered.offset_sharp(past)
        } else {
            covered
        };
        let mut path = Path::new();
        for polygon in &covered.polygons {
            // A part's outside, then the lines round the holes in it.
            for ring in polygon.rings() {
                let round = polyline::length(&polyline::closed(ring));
                if ring.len() >= 3 && round >= LEAST_ROUND {
                    path.subpaths.extend(Path::polyline(ring, true).subpaths);
                }
            }
        }
        if path.is_empty() {
            return None;
        }
        let mut border = Object::new(path, Stitch::Border(BorderStitch::default()), self.thread.dark_tone());
        border.layer = self.layer;
        Some(border)
    }

    /// Moves, turns or resizes the outline. A fill's rows and a
    /// sashiko's pattern turn with it.
    ///
    /// A copy that follows another object is from then on what that
    /// object is with this done to it as well ([`Object::copy_of`]).
    pub fn transform(&mut self, t: Transform) {
        self.placed.0 = self.placed.0.then(t);
        if let Some(copy) = &mut self.copy_of {
            copy.by = copy.by.then(t);
        }
        self.angle = turned_by(self.angle, t);
        let was = self.stitches.as_ref().map(|_| self.stitch_key());
        self.transform_drawn(t);
        if let Some(was) = was {
            self.carry_stitches(t, &was);
        }
    }

    fn transform_drawn(&mut self, t: Transform) {
        self.path = self.path.transformed(t);
        let turned = |angle: f64| {
            // Where a level row points after the transform.
            let turned = t.apply_vector(crate::geom::Point::from_angle(angle.to_radians()));
            (turned.length() > 1e-9).then(|| turned.angle().to_degrees())
        };
        if let Stitch::Fill(fill) = &mut self.stitch {
            fill.angle = turned(fill.angle).unwrap_or(fill.angle);
            fill.guide = fill.guide.take().map(|guide| guide.transformed(t));
            if t.determinant() < 0.0 {
                // (Turned over, the side its rows open up towards is
                // their other side: the fade stays on the part of the
                // shape it was on.)
                fill.fade = -fill.fade;
            }
        }
        if let Stitch::Sashiko(sashiko) = &mut self.stitch {
            sashiko.angle = turned(sashiko.angle).unwrap_or(sashiko.angle);
        }
        // Where a satin's columns meet, set by hand, goes with the shape.
        if let Stitch::Satin(satin) = &mut self.stitch {
            for join in &mut satin.joins {
                *join = join.transformed(t);
            }
        }
        // A flow's strokes go the way they went, round with the shape,
        // and what was drawn to say which way goes with it.
        if let Stitch::Flow(flow) = &mut self.stitch {
            flow.angle = turned(flow.angle).unwrap_or(flow.angle);
            for guide in &mut flow.guides {
                *guide = guide.transformed(t);
            }
            flow.centre = flow.centre.map(|at| t.apply(at));
            if t.determinant() < 0.0 {
                // (Turned over, what was to one side is to the other.)
                flow.turn = -flow.turn;
            }
        }
        if let Stitch::Satin(satin) = &mut self.stitch {
            satin.width *= t.mean_scale();
        }
        for lettering in self.lettering.iter_mut().chain(&mut self.outlined) {
            lettering.placement = lettering.placement.then(t);
        }
        if let Some(Carry::Along(way)) = &mut self.carry_after {
            for p in way {
                *p = t.apply(*p);
            }
        }
        self.start = self.start.map(|p| t.apply(p));
        self.end = self.end.map(|p| t.apply(p));
        for at in &mut self.order {
            *at = t.apply(*at);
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

    /// The room left round a design in the hoop chosen for it, mm.
    const SPARE: f64 = 5.0;

    /// A hoop for a design `width` by `height` mm: the smallest of
    /// [`Hoop::SIZES`] it goes in with a little to spare all round, or
    /// one of its own, to the next centimetre, for a design larger than
    /// them all.
    pub fn fitting(width: f64, height: f64) -> Hoop {
        let (w, h) = (width.max(0.0) + 2.0 * Hoop::SPARE, height.max(0.0) + 2.0 * Hoop::SPARE);
        Hoop::SIZES
            .into_iter()
            .filter(|hoop| hoop.width >= w && hoop.height >= h)
            .min_by(|a, b| (a.width * a.height).total_cmp(&(b.width * b.height)))
            .unwrap_or_else(|| Hoop::new((w / 10.0).ceil() * 10.0, (h / 10.0).ceil() * 10.0))
    }

    /// The sewing field, centred on the origin.
    pub fn rect(&self) -> Rect {
        Rect::centered(crate::geom::Point::ZERO, self.width, self.height)
    }

    /// The narrowest and the shortest a photo is sewn, mm.
    pub const LEAST_PHOTO: f64 = 5.0;

    /// How wide a photo can be sewn in the hoop, mm, the narrowest and
    /// the widest: from where its shorter side is the least a photo can
    /// be, to where it fills the hoop one way. `aspect` is how tall its
    /// picture is for its width.
    pub fn photo_widths(&self, aspect: f64) -> (f64, f64) {
        let aspect = if aspect.is_finite() && aspect > 0.0 {
            aspect
        } else {
            1.0
        };
        let least = (Hoop::LEAST_PHOTO / aspect.min(1.0)).ceil();
        let most = self.width.min(self.height / aspect).floor();
        (least, most.max(least))
    }

    /// How wide a photo is sewn until it's said: as large as fits four
    /// fifths of the hoop both ways, to the half mm.
    pub fn photo_width(&self, aspect: f64) -> f64 {
        let (least, most) = self.photo_widths(aspect);
        let aspect = if aspect.is_finite() && aspect > 0.0 {
            aspect
        } else {
            1.0
        };
        let fits = (self.width * 0.8).min(self.height * 0.8 / aspect);
        ((fits * 2.0).round() / 2.0).clamp(least, most)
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
    /// A gap up to this long, mm, is sewn across where the thread is
    /// close in color to what it would lie on (stitches sewn before, or
    /// the cloth): the more it would stand out, the less far, down to
    /// `connect` where it would show in full. 0: never.
    pub blend: f64,
    /// A satin narrower than this, mm, is said by the checks to be
    /// better as a running stitch: how narrow a column still sews
    /// cleanly depends on the cloth and the thread. (Stitches don't
    /// depend on it.)
    pub narrow_satin: f64,
    /// Each thread is sewn in as few goes as the layering allows, so
    /// there are fewer thread changes: the order it's sewn in isn't
    /// the order the objects are listed in, where that saves one (see
    /// [`crate::plan::order::sewing`]). The list itself stays as it
    /// is. Off: sewn in the order listed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub group_threads: bool,
    /// Sewn as a cap needs: from the middle out and from the brim up,
    /// changing thread only where that costs less than going back
    /// ([`crate::plan::order::for_cap`]), and a fill's rows and its
    /// underlay's from the brim up too. While it's on the order is the
    /// cap's, whatever order the objects are listed in, and grouping
    /// threads says nothing.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cap_order: bool,
    /// Where the thread can't get from one part of an object to the
    /// next out of sight, and there's a fill sewn already all the way
    /// between the two, it's sewn across over that fill, and shows on
    /// it. Off: it's cut. (Under an object's own stitches it's carried
    /// either way, and from one object to the next it's as it is
    /// either way.)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sew_over_fill: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            min_stitch: 0.3,
            lock: Lock::default(),
            remove_overlaps: true,
            overlap: 0.5,
            connect: 0.0,
            blend: 0.0,
            narrow_satin: 1.0,
            group_threads: false,
            cap_order: false,
            sew_over_fill: false,
        }
    }
}

/// The version of the design file this engine writes.
pub const FILE_VERSION: u32 = 1;

fn file_version() -> u32 {
    FILE_VERSION
}

/// The unit a design's sizes are shown in. They're kept in millimetres
/// whichever it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    #[default]
    Mm,
    Inch,
}

/// How a design is shown while it's worked on. None of it changes what
/// is sewn: it's kept so the design opens as it was left.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct View {
    #[serde(default)]
    pub unit: Unit,
    /// Between the lines of the grid it's drawn on, mm. None: as far as
    /// the app rules one where nothing's said. Nothing between them (0):
    /// no grid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<f64>,
    /// The color of the cloth it's shown on. None: the app's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<Color>,
    /// The weave of the cloth it's shown on (see [`crate::weave`]).
    /// None: a cloth of its color and nothing more. Kept as the weave's
    /// key; one this version hasn't is read as none.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "weave_kept",
        deserialize_with = "weave_read"
    )]
    pub weave: Option<Weave>,
    /// The guides ruled across the cloth it's shown on, to put things
    /// by: in the order they were put there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ruled: Vec<Ruled>,
}

/// A guide: a line ruled straight across the cloth a design is shown
/// on, level or upright, to put things by. It isn't sewn.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ruled {
    /// It goes up and down the cloth; or else it's level, across it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub upright: bool,
    /// Where it is, mm from the hoop's middle: across the cloth for an
    /// upright one, down it for a level one.
    pub at: f64,
    /// Where along itself the place it's turned about is, mm from the
    /// hoop's middle: down the cloth for an upright one, across it for
    /// a level one. (Of one that isn't turned, it's where it was last
    /// let go.)
    #[serde(default, skip_serializing_if = "is_zero")]
    pub about: f64,
    /// How far it's turned from level, or from upright, about that
    /// place, degrees: the way the hands of a clock go, as the cloth
    /// is looked at. From over −90 to 90.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub turn: f64,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

impl Ruled {
    /// A level one so far down the cloth, or an `upright` one so far
    /// across it, not turned.
    pub fn straight(upright: bool, at: f64) -> Ruled {
        Ruled {
            upright,
            at,
            about: 0.0,
            turn: 0.0,
        }
    }

    /// The place it goes through, and is turned about.
    pub fn through(&self) -> Point {
        match self.upright {
            true => Point::new(self.at, self.about),
            false => Point::new(self.about, self.at),
        }
    }

    /// The way it goes, a step of 1 mm along it.
    pub fn way(&self) -> Point {
        let level = if self.upright { self.turn + 90.0 } else { self.turn };
        Point::new(level.to_radians().cos(), level.to_radians().sin())
    }

    /// It's level, or upright: not turned.
    pub fn is_straight(&self) -> bool {
        self.turn == 0.0
    }

    /// How far from it a place is, mm.
    pub fn distance(&self, to: Point) -> f64 {
        let (off, way) = (to - self.through(), self.way());
        (off.x * way.y - off.y * way.x).abs()
    }
}

fn weave_kept<S: serde::Serializer>(weave: &Option<Weave>, to: S) -> Result<S::Ok, S::Error> {
    weave.map(Weave::key).serialize(to)
}

fn weave_read<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<Weave>, D::Error> {
    Ok(Option::<String>::deserialize(from)?.and_then(|key| Weave::of(&key)))
}

impl View {
    fn is_usual(&self) -> bool {
        *self == View::default()
    }
}

/// A design.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Design {
    /// The file's version (see [`FILE_VERSION`]).
    #[serde(rename = "broidy", default = "file_version")]
    pub version: u32,
    #[serde(default)]
    pub name: String,
    /// Who made it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    /// Anything worth remembering about it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    #[serde(default)]
    pub hoop: Hoop,
    #[serde(default)]
    pub fabric: Fabric,
    /// The machine it's made for, by what the machine goes by (see
    /// [`crate::machines`]). None: any machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    #[serde(default)]
    pub settings: Settings,
    #[serde(default, skip_serializing_if = "View::is_usual")]
    pub view: View,
    /// The objects, in the order they're sewn: the last is on top.
    #[serde(default)]
    pub objects: Vec<Object>,
    /// The layers, bottom up (see [`crate::model::arrange`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<Layer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<ObjectGroup>,
    /// The pictures its photos are sewn from, and those laid on the
    /// page.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<Image>,
    /// The pictures laid on the page to draw over, bottom up: under
    /// everything that's sewn, and never sewn themselves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<Reference>,
    /// The patterns of its own, in the order they were kept: figures
    /// to sew over an area, chosen with the engine's (see
    /// [`crate::patterns`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub patterns: Vec<OwnPattern>,
    /// The issues not to be told of again, each of a kind about an
    /// object (see [`Design::ignore_issue`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ignored: Vec<Ignored>,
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
/// An issue the person asked not to be told of again: which kind of
/// problem, about which object.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ignored {
    /// The object it's about: none, the design as a whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object: Option<ObjectId>,
    /// The kind of problem, as [`crate::checks::Problem::kind`] says it.
    pub kind: String,
}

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
            author: String::new(),
            notes: String::new(),
            hoop: Hoop::default(),
            fabric: Fabric::default(),
            machine: None,
            settings: Settings::default(),
            view: View::default(),
            objects: Vec::new(),
            layers: Vec::new(),
            groups: Vec::new(),
            images: Vec::new(),
            references: Vec::new(),
            patterns: Vec::new(),
            ignored: Vec::new(),
            next_id: 1,
        }
    }

    /// Whether an issue of this kind ([`crate::checks::Problem::kind`])
    /// about this object (None: the design as a whole) isn't to be
    /// told of.
    pub fn ignores(&self, object: Option<ObjectId>, kind: &str) -> bool {
        (self.ignored.iter()).any(|ignored| ignored.object == object && ignored.kind == kind)
    }

    /// Has an issue of this kind about this object not told of from
    /// now on, however much of it is found. False, of one that's
    /// ignored already, and of an object that isn't there. (What was
    /// ignored of objects that are gone since is forgotten with it.)
    pub fn ignore_issue(&mut self, object: Option<ObjectId>, kind: &str) -> bool {
        if self.ignores(object, kind) || object.is_some_and(|id| self.object(id).is_none()) {
            return false;
        }
        let there: Vec<ObjectId> = self.objects.iter().map(|object| object.id).collect();
        (self.ignored).retain(|ignored| ignored.object.is_none_or(|id| there.contains(&id)));
        self.ignored.push(Ignored {
            object,
            kind: kind.to_string(),
        });
        true
    }

    /// Has an issue that was ignored told of again. False, of one that
    /// wasn't.
    pub fn restore_issue(&mut self, object: Option<ObjectId>, kind: &str) -> bool {
        let had = self.ignored.len();
        (self.ignored).retain(|ignored| !(ignored.object == object && ignored.kind == kind));
        self.ignored.len() < had
    }

    /// An id nothing in the design has: objects, layers and groups
    /// are numbered from the one count.
    pub(super) fn fresh_id(&mut self) -> u64 {
        // A file edited by hand may hold ids past the counter.
        let taken = (self.objects.iter().map(|o| o.id.0))
            .chain(self.layers.iter().map(|l| l.id.0))
            .chain(self.groups.iter().map(|g| g.id.0))
            .max()
            .unwrap_or(0);
        let id = self.next_id.max(taken + 1).max(1);
        self.next_id = id + 1;
        id
    }

    /// Has every id up to `id` taken, whether anything goes by it or
    /// not: what's added from now on is numbered past them. (For a
    /// design made of another program's objects: an id one of them had
    /// and lost mustn't come back as another's.)
    pub fn keep_ids_past(&mut self, id: u64) {
        self.next_id = self.next_id.max(id.saturating_add(1));
    }

    /// Adds an object, to be sewn last (the last of its layer, if it's
    /// in one), and gives it its id.
    pub fn add(&mut self, mut object: Object) -> ObjectId {
        let id = ObjectId(self.fresh_id());
        object.id = id;
        self.objects.push(object);
        self.arrange();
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
        let gone = self.index_of(id).map(|i| self.objects.remove(i));
        if gone.as_ref().is_some_and(|o| o.group.is_some()) {
            self.prune_groups();
        }
        gone
    }

    /// A copy of an object, moved by `offset` and sewn last. (Of an
    /// object that follows another, one more that follows it.)
    pub fn duplicate(&mut self, id: ObjectId, offset: crate::geom::Point) -> Option<ObjectId> {
        let mut copy = self.object(id)?.clone();
        copy.path = copy.path.transformed(Transform::translate(offset));
        if let Some(follows) = &mut copy.copy_of {
            follows.by = follows.by.then(Transform::translate(offset));
        }
        Some(self.add(copy))
    }

    /// Moves an object to place `to` in the sewing order (0 is sewn first).
    pub fn reorder(&mut self, id: ObjectId, to: usize) -> bool {
        let Some(from) = self.index_of(id) else { return false };
        let object = self.objects.remove(from);
        self.objects.insert(to.min(self.objects.len()), object);
        // (Within its layer: it can't be put among another's.)
        self.arrange();
        true
    }

    /// Puts the objects in the order `ids` gives. Refused, and nothing
    /// changed, unless `ids` is every object's id exactly once.
    pub fn set_order(&mut self, ids: &[ObjectId]) -> bool {
        let mut places: Vec<Option<usize>> = ids.iter().map(|&id| self.index_of(id)).collect();
        places.sort();
        if ids.len() != self.objects.len() || places.iter().enumerate().any(|(i, p)| *p != Some(i)) {
            return false;
        }
        let mut old: Vec<Option<Object>> = std::mem::take(&mut self.objects).into_iter().map(Some).collect();
        let place =
            |id: ObjectId, old: &[Option<Object>]| old.iter().position(|o| o.as_ref().is_some_and(|o| o.id == id));
        for &id in ids {
            let at = place(id, &old).expect("checked above");
            self.objects.push(old[at].take().expect("checked above"));
        }
        self.arrange();
        true
    }

    /// Keeps a picture (a PNG, JPEG, BMP or GIF file's bytes) in the
    /// design, for photos to be sewn from or to draw over. A file it
    /// already has is the same picture.
    pub fn add_image(&mut self, name: impl Into<String>, file: Vec<u8>) -> ImageId {
        self.keep_image(Image::new(name, file))
    }

    pub(super) fn keep_image(&mut self, mut image: Image) -> ImageId {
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

    /// Lets go of the pictures no photo is sewn from any more, and
    /// that aren't on the page to draw over.
    pub fn drop_unused_images(&mut self) {
        let (objects, references) = (&self.objects, &self.references);
        self.images.retain(|i| {
            references.iter().any(|r| r.image == i.id)
                || objects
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

    /// Sews a border round object `id`, round the outside of its
    /// stitches (see [`Object::border_past`]: as far past what it covers
    /// as its stitches are carried on the design's cloth): a new object
    /// in the same layer, sewn after everything else in it. Its id; or,
    /// where the object has that border already, that one's. None, of an
    /// object that isn't sewn or has no outline.
    pub fn add_border(&mut self, id: ObjectId) -> Option<ObjectId> {
        let object = self.object(id)?;
        if !self.is_sewn(object) {
            return None;
        }
        let border = object.border_past(object.pull(&self.fabric.preset()))?;
        let there = self
            .objects
            .iter()
            .find(|o| matches!(o.stitch, Stitch::Border(_)) && o.path == border.path);
        Some(match there {
            Some(there) => there.id,
            None => self.add(border),
        })
    }

    /// The box round everything that's sewn.
    pub fn bounds(&self) -> Rect {
        self.sewn().fold(Rect::EMPTY, |r, o| r.union(o.bounds()))
    }

    /// The threads the design uses, in the order they're first sewn.
    pub fn threads(&self) -> Vec<Color> {
        let mut out: Vec<Color> = Vec::new();
        for o in self.sewn() {
            // (A tartan's threads are its stripes'.)
            let own = match &o.stitch {
                Stitch::Tartan(t) => t.threads(),
                Stitch::Satin(s) => s.threads(o.thread),
                _ => vec![o.thread],
            };
            for thread in own {
                if !out.contains(&thread) {
                    out.push(thread);
                }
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
        // Nor may an object sit among another layer's, or name a group
        // there isn't.
        design.arrange();
        design.prune_groups();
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
    fn the_cloth_a_design_is_shown_on_is_kept_with_it() {
        let mut d = sample();
        d.view.grid = Some(0.0);
        d.view.cloth = Some(Color::rgb(209, 230, 247));
        d.view.weave = Some(Weave::Denim);
        let kept = serde_json::to_string(&d).unwrap();
        assert!(kept.contains(r#""weave":"denim""#), "{kept}");
        let read: Design = serde_json::from_str(&kept).unwrap();
        assert_eq!(read.view, d.view);
        // A weave this version hasn't is none, and the rest is read.
        let read: Design = serde_json::from_str(&kept.replace("denim", "tweed")).unwrap();
        assert_eq!((read.view.weave, read.view.cloth), (None, d.view.cloth));
        // With no weave, nothing's said of one.
        assert!(!serde_json::to_string(&sample()).unwrap().contains("weave"));
    }

    /// A fill that fades is close on one part of its shape and bare on
    /// another: flipped or turned, it's still close on that part and
    /// bare on the other, wherever the two have gone.
    #[test]
    fn a_fills_fade_stays_on_its_part_of_the_shape_when_its_flipped_or_turned() {
        // Where its stitches are, taken together: the middle of all its
        // needle points, which a fade draws to its close side.
        let middle = |object: &Object| {
            let mut d = Design::new("t");
            d.add(object.clone());
            let p = crate::plan::plan(&d);
            let points: Vec<crate::geom::Point> = p.runs().flat_map(|run| run.points.iter().copied()).collect();
            assert!(points.len() > 100, "{}", points.len());
            let sum = points.iter().fold(crate::geom::Point::ZERO, |sum, &q| sum + q);
            pt(sum.x / points.len() as f64, sum.y / points.len() as f64)
        };
        let rect = |x: f64, y: f64, w: f64, h: f64| Path::rect(Rect::new(pt(x, y), pt(x + w, y + h)));
        let about = pt(9.0, 12.0);
        let quarter = std::f64::consts::FRAC_PI_2;
        let ways = [
            ("flipped left to right", Transform::scale(-1.0, 1.0).about(about)),
            ("flipped top to bottom", Transform::scale(1.0, -1.0).about(about)),
            ("turned a quarter", Transform::rotate(quarter).about(about)),
            ("turned half round", Transform::rotate(2.0 * quarter).about(about)),
            ("turned 100° back", Transform::rotate(-100f64.to_radians()).about(about)),
            ("turned 20°", Transform::rotate(20f64.to_radians()).about(about)),
            (
                "turned 40° and flipped",
                Transform::rotate(40f64.to_radians())
                    .then(Transform::scale(-1.0, 1.0))
                    .about(about),
            ),
        ];
        let bent = Path::polyline(&[pt(-2.0, 8.0), pt(10.0, 14.0), pt(22.0, 8.0)], false);
        for (fade, angle, guide) in [
            (100.0, 0.0, None),
            (-70.0, 0.0, None),
            (100.0, 35.0, None),
            (60.0, -80.0, None),
            (100.0, 0.0, Some(bent.clone())),
            (-80.0, 0.0, Some(bent)),
        ] {
            let lined = guide.is_some();
            let fill = FillStitch {
                fade,
                angle,
                guide,
                ..FillStitch::default()
            };
            let object = Object::new(rect(0.0, 0.0, 20.0, 26.0), Stitch::Fill(fill), Color::rgb(200, 30, 30));
            let was = middle(&object);
            // (The fade does draw its stitches to a side: by 1 mm and more.)
            let plain = {
                let mut plain = object.clone();
                let Stitch::Fill(fill) = &mut plain.stitch else {
                    unreachable!()
                };
                fill.fade = 0.0;
                middle(&plain)
            };
            assert!(was.distance(plain) > 1.0, "{fade} {angle}: {was:?} {plain:?}");
            for (how, way) in ways {
                let mut moved = object.clone();
                moved.transform(way);
                let (is, should) = (middle(&moved), way.apply(was));
                assert!(
                    is.distance(should) < 0.6,
                    "a fill fading {fade}% with rows at {angle}°{}, {how}: its stitches are about ({:.1}, {:.1}), \
                     and the part of the shape they were on is now about ({:.1}, {:.1})",
                    if lined { " along a line" } else { "" },
                    is.x,
                    is.y,
                    should.x,
                    should.y
                );
            }
        }
    }

    /// A feathered fill is ragged at its own edge. Where a shape on top
    /// covers part of it, its rows run right up to that shape (under
    /// its edge, as far as overlaps are kept): no ragged gap is left
    /// round the shape on top.
    ///
    /// (The fill is handed what's left of its area once the shapes on
    /// top are cut out of it, and feathered every edge of that, the cut
    /// ones as its own: the plan now hands it its whole outline too,
    /// and a row's end is feathered only where it's on that outline,
    /// `FillParams::own`.)
    #[test]
    fn a_feathered_fill_under_a_shape_on_top_is_ragged_at_its_own_edge_alone() {
        use crate::stitch::Layer;
        let rect = |x: f64, y: f64, w: f64, h: f64| Path::rect(Rect::new(pt(x, y), pt(x + w, y + h)));
        // A fill of 40 by 40 with a feather so deep, a square of 16 on
        // top of its middle: how ragged its own left edge is (how many
        // of every ten rows start inside it), how many ends its rows have at
        // the square, and which of those stop short of where the square
        // covers them from (the row, and by how much); and how much of
        // an overlap is kept.
        let sewn = |feather: f64| {
            let mut d = Design::new("t");
            let under = d.add(Object::new(
                rect(0.0, 0.0, 40.0, 40.0),
                Stitch::Fill(FillStitch {
                    feather,
                    ..FillStitch::default()
                }),
                Color::rgb(200, 30, 30),
            ));
            d.add(Object::new(
                rect(12.0, 12.0, 16.0, 16.0),
                Stitch::Fill(FillStitch::default()),
                Color::BLACK,
            ));
            assert!(d.settings.remove_overlaps);
            let kept = d.settings.overlap;
            let p = crate::plan::plan(&d);
            // The needle points of its rows (not its underlay's, nor of
            // thread carried under it), by the row they're in.
            let mut rows: std::collections::BTreeMap<i64, Vec<f64>> = std::collections::BTreeMap::new();
            for run in p.runs() {
                for (i, q) in run.points.iter().enumerate() {
                    if run
                        .span_at(i)
                        .is_some_and(|span| span.object == under && span.layer == Layer::Top)
                    {
                        rows.entry((q.y * 100.0).round() as i64).or_default().push(q.x);
                    }
                }
            }
            let lefts: Vec<f64> = (rows.values())
                .map(|xs| xs.iter().copied().fold(f64::MAX, f64::min))
                .collect();
            assert!(lefts.len() > 40, "{}", lefts.len());
            // (Of every ten rows, how many start more than half a
            // millimetre inside the edge.)
            let ragged = 10 * lefts.iter().filter(|left| **left > 0.5).count() / lefts.len();
            // The rows that go under the square on top, each in two
            // parts: where the left part ends and the right one starts.
            let mut short: Vec<(f64, f64)> = Vec::new();
            let mut ends = 0;
            for (y, xs) in &rows {
                let y = *y as f64 / 100.0;
                if !(14.0..=26.0).contains(&y) {
                    continue;
                }
                let end = xs.iter().copied().filter(|x| *x < 20.0).fold(f64::MIN, f64::max);
                let start = xs.iter().copied().filter(|x| *x > 20.0).fold(f64::MAX, f64::min);
                ends += 2;
                short.extend([(y, 12.0 + kept - end), (y, start - (28.0 - kept))]);
            }
            assert!(ends > 40, "{ends}");
            short.retain(|&(_, short)| short > 0.05);
            (ragged, ends, short, kept)
        };
        // With no feather, every row runs to where the square covers it
        // from, and the fill's own edge is even.
        let (ragged, _, short, _) = sewn(0.0);
        assert!(ragged == 0 && short.is_empty(), "{ragged} {short:?}");
        // Feathered, its own edge is ragged, most rows starting inside
        // it; and at the square nothing has changed.
        let (ragged, ends, short, kept) = sewn(3.0);
        assert!(ragged >= 5, "{ragged}");
        let worst = short
            .iter()
            .copied()
            .fold((0.0, 0.0), |a, b| if b.1 > a.1 { b } else { a });
        assert!(
            short.is_empty(),
            "{} of the {ends} ends of rows at the square on top stop short of where it covers them from, the one at {} \
             mm by {:.2} mm: the square begins {:.2} mm past it, with bare cloth between",
            short.len(),
            worst.0,
            worst.1,
            worst.1 - kept
        );
    }

    #[test]
    fn an_object_is_drawn_as_what_it_covers_or_as_its_line() {
        use crate::model::{SashikoStitch, SatinColumn, SatinStitch};
        let d = sample();
        // A fill: what its outline goes round.
        let AsDrawn::Area(area) = d.objects[0].as_drawn() else {
            panic!("a fill is drawn as its area");
        };
        assert!((area.area() - 200.0).abs() < 1e-6);
        // A running stitch: its line.
        let AsDrawn::Lines(lines) = d.objects[1].as_drawn() else {
            panic!("a running stitch is drawn as its line");
        };
        assert_eq!(lines.len(), 1);
        assert_eq!(
            (lines[0].points.clone(), lines[0].closed),
            (vec![pt(-10.0, 8.0), pt(10.0, 8.0)], false)
        );
        // A satin along a line: as wide as its column.
        let satin = SatinStitch {
            column: SatinColumn::Centerline,
            ..SatinStitch::of_width(4.0)
        };
        let satin = Object::new(
            Path::line(pt(0.0, 0.0), pt(20.0, 0.0)),
            Stitch::Satin(satin),
            Color::BLACK,
        );
        let AsDrawn::Area(area) = satin.as_drawn() else {
            panic!("a satin is drawn as its column");
        };
        assert!((area.area() - 80.0).abs() < 1e-6, "{}", area.area());
        // A pattern of lines over a box: the box's outline.
        let outline = Path::rect(Rect::centered(pt(0.0, 0.0), 20.0, 10.0));
        let sashiko = Object::new(outline, Stitch::Sashiko(SashikoStitch::default()), Color::BLACK);
        let AsDrawn::Lines(lines) = sashiko.as_drawn() else {
            panic!("a pattern of lines is drawn as its outline");
        };
        assert!(lines.len() == 1 && lines[0].closed);
    }

    #[test]
    fn a_design_gets_the_smallest_hoop_it_goes_in() {
        assert_eq!(Hoop::fitting(40.0, 40.0), Hoop::new(70.0, 70.0));
        // (With room to spare: 62 mm doesn't go in 70.)
        assert_eq!(Hoop::fitting(62.0, 30.0), Hoop::new(100.0, 100.0));
        assert_eq!(Hoop::fitting(8.0, 45.0), Hoop::new(20.0, 60.0));
        assert_eq!(Hoop::fitting(120.0, 150.0), Hoop::new(130.0, 180.0));
        assert_eq!(Hoop::fitting(180.0, 185.0), Hoop::new(200.0, 200.0));
        // Past the largest, one of its own.
        assert_eq!(Hoop::fitting(300.0, 421.0), Hoop::new(310.0, 440.0));
        assert_eq!(Hoop::fitting(0.0, 0.0), Hoop::new(20.0, 60.0));
    }

    #[test]
    fn a_photo_is_as_wide_as_fits_most_of_the_hoop_and_no_wider_than_it() {
        let hoop = Hoop::new(100.0, 100.0);
        // Square: four fifths of the hoop, and from 5 mm to all of it.
        assert_eq!(hoop.photo_width(1.0), 80.0);
        assert_eq!(hoop.photo_widths(1.0), (5.0, 100.0));
        // Twice as tall as it's wide: its height is what has to fit.
        assert_eq!(hoop.photo_width(2.0), 40.0);
        assert_eq!(hoop.photo_widths(2.0), (5.0, 50.0));
        // Twice as wide as it's tall: its shorter side is never under 5.
        assert_eq!(hoop.photo_width(0.5), 80.0);
        assert_eq!(hoop.photo_widths(0.5), (10.0, 100.0));
        // To the half millimetre.
        assert_eq!(Hoop::new(130.0, 180.0).photo_width(1.5), 96.0);
        assert_eq!(Hoop::new(110.0, 110.0).photo_width(3.0 / 4.0), 88.0);
        // A hoop too small for the least of it has it at its least.
        assert_eq!(Hoop::new(20.0, 60.0).photo_widths(0.2), (25.0, 25.0));
        assert_eq!(Hoop::new(20.0, 60.0).photo_width(0.2), 25.0);
        // And a picture of no size is taken for a square one.
        assert_eq!(hoop.photo_width(0.0), 80.0);
        assert_eq!(hoop.photo_width(f64::NAN), 80.0);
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
