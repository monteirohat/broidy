//! The tools at work on the cloth: what the one in hand does with the
//! pointer and the keys, and what it shows while it does.

use crate::canvas::Canvas;
use crate::document::{self, ColumnShown, Document, Flat, OwnLine, Thread};
use crate::ends::Marker;
use crate::eye_panel::Picked;
use crate::icons::{self, Icon};
use crate::lettering::{self, Next, OnCloth, Room};
use crate::theme::{self, MEDIUM, Palette, faded};
use crate::tools::{POLYGON_SIDES, PenMark, RepeatWay, STAR_POINTS, Tool, ToolSettings, Tools};
use crate::turn::LetGo;
use crate::unit::Unit;
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::{
    Anchor, CornerAt, FLATTEN_TOLERANCE, Nodes, Path, Point, Rect, Segment, Subpath, Transform, pt,
};
use broidy_engine::model::layout::{self, Mirror};
use broidy_engine::model::{
    self, Baseline, Color, Design, Eye, EyePair, EyeSide, FillStitch, Flower, GroupId, Lettering, Measure, Object,
    ObjectId, PatternMode, PenPoint, Ruled, SmartKind, Snip, Stitch, column,
};
use broidy_engine::text::Caret;
use broidy_engine::{plan, text};
use eframe::egui::{
    self, Align, Color32, CursorIcon, Key, Layout, Modifiers, Painter, PointerButton, Pos2, Response, Shape, Stroke,
    StrokeKind, Ui, Vec2, pos2, vec2,
};
use std::rc::Rc;

mod flower_handles;

// On the screen, in points.
/// How near an object's thread a click picks it.
const PICK: f32 = 6.0;
/// How near one of the frame's handles a press takes hold of it.
const GRAB: f32 = 7.0;
/// A handle's square, across.
const HANDLE: f32 = 8.0;
/// The room between what's picked and the frame round it.
const FRAME_ROOM: f32 = 8.0;
/// The angles a line, and the pen's points and handles, are kept to with
/// Shift held: an eighth of a turn apart.
const KEPT_ANGLES: f64 = std::f64::consts::FRAC_PI_4;
/// How far above the frame the knob that turns it is.
const KNOB_ABOVE: f32 = 24.0;
/// A side of the frame shorter than this has no handle in its middle.
const LEAST_SIDE: f32 = 30.0;
/// A band smaller than this picks nothing: it was a click.
const LEAST_BAND: f32 = 4.0;
/// How near a placed point a press is on it.
const NEAR_POINT: f32 = 8.0;
/// How far the pointer goes before a press is a drag.
const DRAGGED: f32 = 4.0;
/// How near the ball at the end of a node's handle a press takes hold of it.
const NEAR_HANDLE: f32 = 9.0;
/// Two clicks no further apart than this, on the screen and in seconds,
/// are one place clicked twice.
const TWICE: (f32, f64) = (6.0, 0.4);
/// The room between words being typed and the box round them: across,
/// and up and down.
const TYPING_ROOM: (f32, f32) = (6.0, 3.0);
/// The box round words being typed is never narrower than so many
/// times as it's tall: there's a box to see before there's a word in it.
const LEAST_TYPING: f64 = 3.0;
/// The caret among them shows for this long, seconds, and is gone for
/// as long.
const BLINK: f64 = 0.5;
/// How near an outline the scissors cut it.
const SNIP: f32 = 10.0;
/// How near a point or a line of the design, or of the hoop, an end of
/// a measure is taken to it.
const MEASURE_REACH: f32 = 8.0;
/// A measure's ends are marked by a stroke across it, this far either
/// side of it.
const MEASURE_END: f32 = 5.0;
/// How far from a measure's line what it says is, at the nearest.
const MEASURE_SAID: f32 = 8.0;
/// Paint and rubbing are taken this far apart.
const PAINT_STEP: f32 = 0.75;
/// What the eraser leaves of a line is at least this long.
const LEAST_LEFT: f32 = 2.0;
/// The node picked, among the others in the accent: an orange, solid,
/// the same in light and dark.
const NODE_PICKED: Color32 = Color32::from_rgb(0xF2, 0x8C, 0x28);
/// The line that says what's being moved, or resized, is lined up with
/// another object: a red, the same in light and dark, apart from the accent of
/// the frame it runs along.
const LINED_UP: Color32 = Color32::from_rgb(0xFF, 0x3B, 0x30);
/// How near a side or the middle of another object what's being moved
/// is taken to it, on the screen.
const LINED_REACH: f32 = 6.0;
/// The marks at the ends of a line that says the pointer with a shape
/// tool is level or upright with a point of another object: how far
/// each arm of the cross goes. And the tag that says so: how far from
/// the pointer it is, right and up, and the room its word has in it.
const IN_LINE_MARK: f32 = 4.0;
const IN_LINE_TAG: (f32, f32) = (14.0, 14.0);
const IN_LINE_ROOM: (f32, f32) = (6.0, 3.0);
/// The figure of the shape tool in hand, beside the pointer: how far
/// right and down of it its plate is, how large the plate, and the
/// figure in it.
const BADGE_AT: (f32, f32) = (10.0, 10.0);
const BADGE: f32 = 18.0;
const BADGE_FIGURE: f32 = 13.0;

// On the cloth, in millimetres.
/// A click picks thread at least this near, however far the zoom is out.
/// How far a bracket of lettering along a line reaches, in points: up
/// from the line on the letters' side, down across it, and along it
/// into the lettering's room at each of its ends.
const BRACKET: (f32, f32, f32) = (16.0, 5.0, 5.0);
/// How near one a press takes it, and how far across the line the
/// middle one is taken before the lettering is on its other side.
const NEAR_BRACKET: f32 = 7.0;
const BRACKET_ACROSS: f32 = 6.0;
const LEAST_PICK: f64 = 0.75;
/// What's picked moves only when it's dragged further than this.
const LEAST_MOVE: f64 = 0.2;
/// The pen's path is taken where it moves at least this far.
const LEAST_SAMPLE: f64 = 0.05;
/// What's picked is resized to no smaller and no larger than this, its
/// longer side.
const SIZES: (f64, f64) = (3.0, 1000.0);
/// A side is stretched to no less than this share of what it was.
const LEAST_STRETCH: f64 = 0.05;

/// One of the frame's handles: a corner (from the top left, clockwise),
/// the middle of a side (from the top, clockwise), or the knob above it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Handle {
    Corner(usize),
    Side(usize),
    Turn,
}

/// What's held of the outline whose nodes show.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hold {
    /// One of its nodes.
    Node(usize),
    /// A node's handle: the one the outline leaves it by, or (not `out`)
    /// the one it comes in by.
    Handle(usize, bool),
    /// The stretch after a node, so far along it (0 to 1).
    Stretch(usize, f64),
}

/// The nodes that show: the points of the outline of the one object
/// picked, to reshape it by.
#[derive(Clone, Debug, PartialEq)]
struct Shown {
    object: ObjectId,
    /// Which of the lines the object is drawn with they're the nodes
    /// of: its outline, or one side of a satin column between two.
    line: usize,
    /// That line as it was when they were taken from it: once it's
    /// another, they're taken again.
    outline: Subpath,
    nodes: Nodes,
    /// The one picked: its handles show.
    picked: Option<usize>,
    /// The others picked with it, with Shift held, in the order they
    /// were: Delete takes them all. None of them is `picked`.
    also: Vec<usize>,
    /// The object's other lines that have nodes (a column's other
    /// side): which, as it was, and its nodes. They show too, and one
    /// pressed is the line that's reshaped from then on.
    others: Vec<(usize, Subpath, Nodes)>,
}

/// One of the three marks on the line of the lettering picked that's
/// along one: where its room on the line starts, its middle, and where
/// it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bracket {
    Start,
    Middle,
    End,
}

/// The brackets of the lettering picked: the lettering, its room on
/// its line as its words read along it, whether the line goes back to
/// its start, and whether the letters are on its other side.
#[derive(Clone, Debug, PartialEq)]
struct Brackets {
    lettering: Lettering,
    room: Room,
    closed: bool,
    flip: bool,
}

impl Brackets {
    /// How far along the line, as its words read, a bracket is.
    fn at(&self, bracket: Bracket) -> f64 {
        match bracket {
            Bracket::Start => self.room.start,
            Bracket::Middle => self.room.middle(self.closed),
            Bracket::End => self.room.ends(),
        }
    }

    /// How far along the line as the words read a part of it as it was
    /// drawn is, and the other way about: from its other end, of words
    /// on its other side.
    fn read(&self, part: f64) -> f64 {
        if self.flip { 1.0 - part } else { part }
    }
}

/// Of the joins of a satin's columns, those set by hand.
fn by_hand(joins: &[(model::Join, bool)]) -> Vec<model::Join> {
    (joins.iter())
        .filter(|(_, by_hand)| *by_hand)
        .map(|(join, _)| *join)
        .collect()
}

/// Sets the joins of the columns of `id` set by hand to `joins`, in the
/// design (see [`Design::set_satin_joins`]): of lettering, they're kept
/// with its letters too, to be where they were in them when its words
/// are set again.
pub(crate) fn joins_set(design: &mut Design, id: ObjectId, joins: &[model::Join]) {
    design.set_satin_joins(id, joins);
    if let Some(object) = design.object_mut(id).filter(|object| object.lettering.is_some()) {
        // (In a font that isn't here, they're kept as they are.)
        let _ = text::keep_joins(object, document::fonts());
    }
}

/// What of a join of a satin's columns is held: one of its ends, which
/// goes along the outline, or the whole of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum JoinPart {
    End(usize),
    Whole,
}

/// What a handle an eye is made to look by is of (see
/// [`Canvas::gaze_handles`]): an eye; or (since 0.4.0) one eye of a
/// pair of eyes, the pair and which.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Gazed {
    Eye(Eye),
    Pair(EyePair, EyeSide),
}

impl Gazed {
    /// What it's made from with the eye whose handle it is looking toward
    /// `at` on the cloth: of a pair, the other too, as they're set to.
    fn looking_at(&self, at: Point) -> SmartKind {
        match self {
            Gazed::Eye(eye) => SmartKind::Eye(eye.looking_at(at)),
            Gazed::Pair(pair, side) => SmartKind::EyePair(pair.looking_at(*side, at)),
        }
    }

    /// The eye whose handle it is, where it is on the cloth.
    fn eye(&self) -> Eye {
        match self {
            Gazed::Eye(eye) => eye.clone(),
            Gazed::Pair(pair, side) => side.of(&pair.placed()).clone(),
        }
    }

    /// Where it looks, as the Stitch panel says it: an eye's own; of a
    /// pair's, the eye's the panel sets while they're linked (the right,
    /// which they're both set as), else the one's whose handle it is.
    fn look(&self) -> Point {
        match self {
            Gazed::Eye(eye) => eye.look,
            Gazed::Pair(pair, _) if pair.linked => pair.settings(EyeSide::Right).look,
            Gazed::Pair(pair, side) => pair.settings(*side).look,
        }
    }

    /// The handle of the same eye as `other`'s: an eye's, or the same of
    /// a pair's two, however either is set now.
    fn same_eye(&self, other: &Gazed) -> bool {
        match (self, other) {
            (Gazed::Eye(_), Gazed::Eye(_)) => true,
            (Gazed::Pair(_, side), Gazed::Pair(_, other)) => side == other,
            _ => false,
        }
    }
}

/// What the pointer, held down, is in the middle of.
#[derive(Clone, Debug, Default, PartialEq)]
enum Gesture {
    #[default]
    None,
    /// Drawing by hand: a running stitch, a line, a satin, a fill.
    Drawing { pen: Vec<PenPoint> },
    /// Drawing a shape out with one of the shape tools: from where it
    /// was pressed to where the pointer is, each taken into line with
    /// what it's level or upright with.
    Figuring { from: Point, to: Point },
    /// Painting with the blob brush, or rubbing with the eraser.
    Painting { line: Vec<Point> },
    /// Moving what's picked.
    Moving { from: Point, to: Point },
    /// Drawing a band round what's to be picked: in place of what's
    /// picked, or (`also`, begun with Shift held) along with it. With
    /// `nodes` showing, it's those of them it goes round that are
    /// picked, where it goes round any.
    Banding {
        from: Point,
        to: Point,
        also: bool,
        nodes: bool,
    },
    /// Holding one of the frame's handles.
    Shaping {
        handle: Handle,
        frame: Rect,
        from: Point,
        to: Point,
    },
    /// On one of the points being placed.
    Placed {
        index: usize,
        /// Where it was pressed, on the screen.
        pressed: Pos2,
        dragged: bool,
        /// It was placed by this press.
        made: bool,
        /// Letting go ends the placing.
        ends: bool,
    },
    /// Holding a node of what's picked, one of its handles, or a
    /// stretch of its outline.
    Reshaping {
        hold: Hold,
        /// Where it was pressed, on the screen.
        pressed: Pos2,
        from: Point,
        to: Point,
        dragged: bool,
    },
    /// Holding a bracket of the lettering picked, on its line.
    Bracketing {
        bracket: Bracket,
        /// Where it was pressed, on the screen.
        pressed: Pos2,
        /// The lettering's room on its line when it was pressed, and
        /// whether the letters were on its other side.
        room: Room,
        flip: bool,
        /// How far along the line, as the words read, it was pressed.
        from: f64,
        dragged: bool,
    },
    /// Holding the mark of where the one object picked starts or ends
    /// sewing (just put, where it was put by the press): it goes along
    /// the outline.
    Marking {
        marker: Marker,
        /// Where it was pressed, on the screen, and where the pointer is.
        pressed: Pos2,
        to: Point,
        dragged: bool,
    },
    /// Aiming the scissors.
    Aiming,
    /// Measuring: from where it was pressed to where the pointer is.
    Measuring,
    /// Pressed, with nothing to do until it's let go.
    Pressing,
    /// Rounding the corners of what's picked by a ball in one of them:
    /// the corner as it was when the ball was pressed, and whose it is;
    /// whose corners are rounded; where it was pressed on the screen and
    /// where the pointer is on the cloth. With Option (Alt) held as it's
    /// dragged, that corner alone is rounded.
    Cornering {
        corner: CornerAt,
        of: ObjectId,
        whose: Vec<ObjectId>,
        pressed: Pos2,
        to: Point,
        dragged: bool,
    },
    /// Making the eye picked look elsewhere, by the handle where its
    /// iris is (since 0.3.16; an eye of a pair, since 0.4.0, and the
    /// other with it): whose eye it is and how it was set when the
    /// handle was pressed, how far from the press the handle was, where
    /// it was pressed on the screen and where the pointer is on the
    /// cloth.
    Gazing {
        group: GroupId,
        gazed: Box<Gazed>,
        grab: Point,
        pressed: Pos2,
        to: Point,
        dragged: bool,
    },
    /// Setting the flower picked by one of its handles on the cloth
    /// (since 0.3.16): see [`flower_handles`].
    Flowering(Box<flower_handles::Held>),
    /// Moving where the columns of the satin picked meet: whose they
    /// are, the joins as they were when it was pressed, each with
    /// whether it was set by hand, which of them is held and what of
    /// it, where it was pressed on the screen, and on the cloth where
    /// it was pressed and where the pointer is.
    Joining {
        id: ObjectId,
        joins: Vec<(model::Join, bool)>,
        which: usize,
        part: JoinPart,
        pressed: Pos2,
        from: Point,
        to: Point,
        dragged: bool,
    },
    /// Drawing copies of what's picked out, with the Repeat tool: from
    /// where it was pressed to where the pointer is.
    Repeating {
        /// Where it was pressed, on the screen.
        pressed: Pos2,
        from: Point,
        to: Point,
        dragged: bool,
        /// It was pressed on something: let go where it was, that stays
        /// picked.
        on: bool,
    },
    /// Turning what's picked about a point, with the Rotate tool: the
    /// point, where it was pressed and where the pointer is. Let go
    /// where it was pressed, it's a click, which puts the point there.
    Turning {
        /// Where it was pressed, on the screen.
        pressed: Pos2,
        about: Point,
        from: Point,
        to: Point,
        dragged: bool,
        /// Shift is held: it's turned in eighths of a turn.
        stepped: bool,
    },
}

/// What a move, or a resizing by the frame, is lined up with: the box
/// round what's picked, where it was when it was taken, and the box
/// round each of the other objects that show.
#[derive(Clone, Debug, PartialEq)]
struct LiningUp {
    frame: Rect,
    others: Vec<Rect>,
    /// The guides ruled across the cloth: a side or the middle of
    /// what's moved is taken to one as to another object's.
    ruled: Vec<Ruled>,
}

/// A box's three places across (its left, its middle, its right) or
/// down (its top, its middle, its bottom).
fn places(of: Rect, down: bool) -> [f64; 3] {
    match down {
        false => [of.min.x, of.center().x, of.max.x],
        true => [of.min.y, of.center().y, of.max.y],
    }
}

impl LiningUp {
    /// What's lined up with, for a move of what's picked in a design:
    /// none, with nothing of it to see.
    fn of(document: &Document, ruled: Vec<Ruled>) -> Option<LiningUp> {
        let frame = document.extent()?;
        let (picked, design) = (document.selection(), &document.design);
        let shows = |id: &ObjectId| design.object(*id).is_some_and(|object| design.is_sewn(object));
        let others = (document.plan.extents().into_iter())
            .filter(|(id, round)| !picked.contains(id) && shows(id) && !round.is_empty())
            .map(|(_, round)| round)
            .collect();
        Some(LiningUp { frame, others, ruled })
    }

    /// The places across (or `down`) there are to be in line with: the
    /// other objects' sides and middles, and the guides that way.
    fn there(&self, down: bool) -> impl Iterator<Item = f64> + '_ {
        let ruled = (self.ruled.iter())
            .filter(move |ruled| ruled.upright != down)
            .map(|ruled| ruled.at);
        (self.others.iter())
            .flat_map(move |other| places(*other, down))
            .chain(ruled)
    }

    /// A move by `by`, lined up: where a side or the middle of what's
    /// moved comes within `reach` of a side or the middle of another
    /// object, across or down, the move is that much more or less, so
    /// that they're in line (the nearest, each way). With it, a line
    /// for each such place: along it, from the far side of the one box
    /// to the far side of the other.
    fn lined_up(&self, by: Point, reach: f64) -> (Point, Vec<(Point, Point)>) {
        let mut by = by;
        let mut lines = Vec::new();
        for down in [false, true] {
            let carried = |by: Point| Rect::new(self.frame.min + by, self.frame.max + by);
            let moved = places(carried(by), down);
            let nearest = (self.there(down))
                .flat_map(|there| moved.map(|here| there - here))
                .filter(|off| off.abs() <= reach)
                .min_by(|a, b| a.abs().total_cmp(&b.abs()));
            let Some(off) = nearest else {
                continue;
            };
            match down {
                false => by.x += off,
                true => by.y += off,
            }
            let now = carried(by);
            for here in places(now, down) {
                // (One line where two of its places are the same: a
                // line straight across has no height.)
                let line = self.line(now, here, down).filter(|line| !lines.contains(line));
                lines.extend(line);
            }
        }
        (by, lines)
    }

    /// The line that says a place across (or `down`) of the box round
    /// what's picked, as it is now, is one of another object's: along
    /// it, from the far side of the one box to the far side of the
    /// other, or of all the others in line there. None, where it's no
    /// other's place.
    fn line(&self, now: Rect, here: f64, down: bool) -> Option<(Point, Point)> {
        let there = |other: &&Rect| places(**other, down).iter().any(|place| (place - here).abs() < 1e-6);
        let with = self.others.iter().filter(there).copied();
        // (A guide's: along it, as far as what's moved goes.)
        let on_ruled = (self.ruled.iter()).any(|ruled| ruled.upright != down && (ruled.at - here).abs() < 1e-6);
        let along = match with.reduce(|all, other| all.union(other)) {
            Some(all) => all.union(now),
            None if on_ruled => now,
            None => return None,
        };
        Some(match down {
            false => (pt(here, along.min.y), pt(here, along.max.y)),
            true => (pt(along.min.x, here), pt(along.max.x, here)),
        })
    }

    /// A handle of the frame taken from one place to another, lined up:
    /// where a side it takes with it comes within `reach` of a side or
    /// the middle of another object, the pointer is taken to be where
    /// that side is in line with it (the nearest; by a corner, which
    /// resizes whole, of the two sides it takes). With where that is, a
    /// line for each of those sides that's in line then. The knob that
    /// turns lines nothing up.
    fn shaped(&self, handle: Handle, from: Point, to: Point, reach: f64) -> (Point, Vec<(Point, Point)>) {
        // The sides the handle takes with it: each down or across, and
        // the far one (right, bottom) or the near.
        let sides: Vec<(bool, bool)> = match handle {
            Handle::Turn => return (to, Vec::new()),
            Handle::Side(i) => vec![[(true, false), (false, true), (true, true), (false, false)][i % 4]],
            Handle::Corner(i) => vec![(false, matches!(i % 4, 1 | 2)), (true, matches!(i % 4, 2 | 3))],
        };
        let side = |of: Rect, (down, far): (bool, bool)| places(of, down)[if far { 2 } else { 0 }];
        // The frame, with the handle taken to a place.
        let shaped = |to: Point| {
            let by = shaping(handle, self.frame, from, to);
            Rect::of(&corners(self.frame).map(|corner| by.apply(corner)))
        };
        let now = shaped(to);
        let nearest = (sides.iter())
            .flat_map(|held| {
                let here = side(now, *held);
                (self.there(held.0)).map(move |there| (*held, there, there - here))
            })
            .filter(|(_, _, off)| off.abs() <= reach)
            .min_by(|a, b| a.2.abs().total_cmp(&b.2.abs()));
        let Some((held, there, off)) = nearest else {
            return (to, Vec::new());
        };
        let taken = match handle {
            // (Whole: as much larger along its diagonal as has that
            // side there.)
            Handle::Corner(i) => {
                let (corner, across) = (corners(self.frame)[i % 4], corners(self.frame)[(i + 2) % 4]);
                let diagonal = corner - across;
                let (long, stays) = match held.0 {
                    false => (diagonal.x, across.x),
                    true => (diagonal.y, across.y),
                };
                if long.abs() < 1e-9 {
                    return (to, Vec::new());
                }
                from + diagonal * ((there - stays) / long - 1.0)
            }
            _ if held.0 => pt(to.x, to.y + off),
            _ => pt(to.x + off, to.y),
        };
        // (Not where it's as small, or as large, as it gets.)
        let now = shaped(taken);
        if (side(now, held) - there).abs() > 1e-6 {
            return (to, Vec::new());
        }
        let lines = (sides.iter())
            .filter_map(|held| self.line(now, side(now, *held), held.0))
            .collect();
        (taken, lines)
    }
}

/// What the pointer with a shape tool in hand can be in line with: the
/// points the outlines of the objects that show go through, the middle
/// of each, and the guides ruled across the cloth.
#[derive(Clone, Debug, Default, PartialEq)]
struct Marks {
    points: Vec<Point>,
    ruled: Vec<Ruled>,
}

impl Marks {
    fn of(document: &Document, ruled: Vec<Ruled>) -> Marks {
        let mut points: Vec<Point> = Vec::new();
        for object in document.design.sewn() {
            for line in &object.path.subpaths {
                points.push(line.start);
                points.extend(line.segments.iter().map(Segment::end));
            }
        }
        // (The middle of the box round each, as it's shown flat.)
        points.extend(
            (document.flat().iter())
                .filter(|flat| !flat.bounds.is_empty())
                .map(|flat| flat.bounds.center()),
        );
        points.retain(|point| point.is_finite());
        Marks { points, ruled }
    }

    /// A place taken into line: where it's within `reach` of being
    /// upright with one of the points, or level with one, it's taken
    /// to be (the nearest, each way; of several as near, the one
    /// nearest the place). With where that is, a line for each such
    /// point, from the point to the place. A guide nearer than any
    /// point takes the place to itself, and has no line: it's there
    /// to see.
    fn take(&self, place: Point, reach: f64) -> (Point, Vec<(Point, Point)>) {
        let mut at = place;
        let mut with: Vec<Point> = Vec::new();
        for down in [false, true] {
            let off = |mark: Point| if down { mark.y - place.y } else { mark.x - place.x };
            let point = (self.points.iter().copied())
                .filter(|mark| off(*mark).abs() <= reach)
                .min_by(|a, b| {
                    (off(*a).abs().total_cmp(&off(*b).abs())).then(a.distance(place).total_cmp(&b.distance(place)))
                });
            let guide = (self.ruled.iter())
                .filter(|ruled| ruled.is_straight() && ruled.upright != down)
                .map(|ruled| ruled.at - if down { place.y } else { place.x })
                .filter(|off| off.abs() <= reach)
                .min_by(|a, b| a.abs().total_cmp(&b.abs()));
            let by = match (point, guide) {
                (Some(mark), Some(guide)) if guide.abs() < off(mark).abs() => guide,
                (Some(mark), _) => {
                    with.push(mark);
                    off(mark)
                }
                (None, Some(guide)) => guide,
                (None, None) => continue,
            };
            match down {
                false => at.x += by,
                true => at.y += by,
            }
        }
        // (A point the place is on is no line.)
        let lines = (with.into_iter())
            .filter(|mark| mark.distance(at) > 1e-6)
            .map(|mark| (mark, at))
            .collect();
        (at, lines)
    }
}

impl Gesture {
    /// How what's picked is being moved, turned or resized, before it is.
    fn moving(&self) -> Option<Transform> {
        match self {
            Gesture::Moving { from, to } => Some(Transform::translate(*to - *from)),
            Gesture::Shaping {
                handle,
                frame,
                from,
                to,
            } => Some(shaping(*handle, *frame, *from, *to)),
            Gesture::Turning {
                about,
                from,
                to,
                dragged: true,
                stepped,
                ..
            } => crate::turn::turned(*about, *from, *to, *stepped),
            _ => None,
        }
    }
}

/// A point of a path placed with the pen, with the two handles its
/// curves leave and reach it by: neither, at a corner.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Knot {
    at: Point,
    reaches: Option<Point>,
    leaves: Option<Point>,
}

impl Knot {
    /// The stretch of the line from this point to the next: straight
    /// between two corners, a curve by the handles otherwise.
    fn to(&self, next: &Knot) -> Segment {
        match (self.leaves, next.reaches) {
            (None, None) => Segment::Line(next.at),
            (leaves, reaches) => Segment::Cubic(leaves.unwrap_or(self.at), reaches.unwrap_or(next.at), next.at),
        }
    }
}

/// The stretches of the line through `points` (as Curvature draws it,
/// and a column's sides) that a point placed after its last would add
/// or bend, as they'd be: the stretch from its last point to `next`, and
/// before it the one into its last point, which the point after it
/// gives handles to, where that changes it (not where the last is a
/// corner). One line, from where they begin. None, of none placed.
fn curve_to_come(points: &[Anchor], next: Anchor) -> Option<Subpath> {
    let n = points.len();
    let with: Vec<Anchor> = points.iter().copied().chain([next]).collect();
    let after = Subpath::through(&with, false)?;
    // (Through one point there's no line yet, so nothing to bend.)
    let bent = Subpath::through(points, false).is_some_and(|now| now.segments[n - 2] != after.segments[n - 2]);
    let from = if bent { n - 2 } else { n - 1 };
    Some(Subpath {
        start: points[from].at,
        segments: after.segments[from..].to_vec(),
        closed: false,
    })
}

/// The stretches of the line through `points` that closing it would
/// add or bend, as they'd be: the stretch from its last point back to
/// its first, with the one into its last before it and the one out of
/// its first after it, where closing changes them. One line, from where
/// they begin. None, of fewer than three.
fn curve_closing(points: &[Anchor]) -> Option<Subpath> {
    let n = points.len();
    let (now, after) = (Subpath::through(points, false)?, Subpath::through(points, true)?);
    let bent = |i: usize| now.segments[i] != after.segments[i];
    let from = if bent(n - 2) { n - 2 } else { n - 1 };
    let mut segments = after.segments[from..].to_vec();
    if bent(0) {
        segments.push(after.segments[0]);
    }
    Some(Subpath {
        start: points[from].at,
        segments,
        closed: false,
    })
}

/// What a press placing `next` would make of a column being placed
/// (`points`, pair by pair), as it would be. With a point placed that
/// has none across from it yet: the pair's rung, from that point to
/// `next`, and each side on from the pair before to its point of the
/// pair, the pair turned about as the press would turn it. With every
/// pair whole: the side `next` is nearer, on from its last point to it,
/// the side it most likely goes on (its partner settles which). Each
/// side as [`curve_to_come`] has it. None, of none placed.
fn column_to_come(points: &[Anchor], next: Anchor) -> Option<Path> {
    let pairs = Placing::pairs(points);
    let side = |k: usize| -> Vec<Anchor> { pairs.iter().map(|pair| pair[k]).collect() };
    let mut subpaths = Vec::new();
    if let Some(waiting) = points.last().filter(|_| points.len() % 2 == 1) {
        let pair = match pairs.last() {
            Some(before) => column::onward(before, [*waiting, next]),
            None => [*waiting, next],
        };
        for (k, end) in pair.into_iter().enumerate() {
            subpaths.extend(curve_to_come(&side(k), end));
        }
        subpaths.extend(Path::line(waiting.at, next.at).subpaths);
    } else {
        let last = pairs.last()?;
        let k = usize::from(last[1].at.distance(next.at) < last[0].at.distance(next.at));
        subpaths.extend(curve_to_come(&side(k), next));
    }
    Some(Path { subpaths })
}

/// A line the pen has taken up again, to go on with: the object it
/// is, and how many points it had, fewer than which it's let go of.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Going {
    id: ObjectId,
    from: usize,
}

/// The pen's points of the line picked alone, to go on with: an open
/// line, one alone, not locked and not lettering. Its straight
/// stretches have corners at their ends; its curves, their handles.
fn going_on_with(document: &Document) -> Option<(ObjectId, Vec<Knot>)> {
    let object = document.lone_picked()?;
    if document.design.is_locked(object) || object.lettering.is_some() {
        return None;
    }
    let [line] = &object.path.subpaths[..] else {
        return None;
    };
    if line.closed || line.segments.is_empty() {
        return None;
    }
    let mut knots = vec![Knot {
        at: line.start,
        reaches: None,
        leaves: None,
    }];
    for segment in &line.segments {
        let from = knots[knots.len() - 1].at;
        let (leaves, reaches, at) = match *segment {
            Segment::Line(to) => (None, None, to),
            // (A quadratic curve, as the cubic it is.)
            Segment::Quad(c, to) => (
                Some(from + (c - from) * (2.0 / 3.0)),
                Some(to + (c - to) * (2.0 / 3.0)),
                to,
            ),
            Segment::Cubic(a, b, to) => (Some(a), Some(b), to),
        };
        if let Some(last) = knots.last_mut() {
            last.leaves = leaves;
        }
        knots.push(Knot {
            at,
            reaches,
            leaves: None,
        });
    }
    Some((object.id, knots))
}

/// The same points the other way round: the last of them first.
fn turned_round(knots: Vec<Knot>) -> Vec<Knot> {
    (knots.into_iter().rev())
        .map(|knot| Knot {
            at: knot.at,
            reaches: knot.leaves,
            leaves: knot.reaches,
        })
        .collect()
}

/// A line gone on with: the object it was, along what's placed now. A
/// running stitch closed round room of its own is a shape, filled, as a
/// line placed and closed is, and named for it.
fn gone_on(was: &Object, made: &Object, design: &Design) -> Object {
    let mut object = was.clone();
    object.path = made.path.clone();
    if matches!(was.stitch, Stitch::Run(_)) && matches!(made.stitch, Stitch::Fill(_)) {
        object.stitch = made.stitch.clone();
        object.name = document::name_among(design, &object.stitch, Some(was.id));
    }
    object
}

/// Points being placed one by one, from one press to the next.
#[derive(Clone, Debug, PartialEq)]
enum Placing {
    /// The pen's: each a corner, or smooth with its handles.
    Pen { knots: Vec<Knot>, closed: bool },
    /// The curvature tool's: a curve through them all.
    Curve { points: Vec<Anchor>, closed: bool },
    /// A satin column's: one on a side, then the one across from it.
    Column { points: Vec<Anchor> },
}

impl Placing {
    fn count(&self) -> usize {
        match self {
            Placing::Pen { knots, .. } => knots.len(),
            Placing::Curve { points, .. } | Placing::Column { points } => points.len(),
        }
    }

    fn with(tool: Tool) -> Placing {
        match tool {
            Tool::Curvature => Placing::Curve {
                points: Vec::new(),
                closed: false,
            },
            Tool::SatinColumn => Placing::Column { points: Vec::new() },
            _ => Placing::Pen {
                knots: Vec::new(),
                closed: false,
            },
        }
    }

    /// Where its points are, in the order they were placed.
    fn places(&self) -> Vec<Point> {
        match self {
            Placing::Pen { knots, .. } => knots.iter().map(|knot| knot.at).collect(),
            Placing::Curve { points, .. } | Placing::Column { points } => points.iter().map(|p| p.at).collect(),
        }
    }

    /// The point no further than `reach` from a place: the nearest, and
    /// of two as near, the one placed last.
    fn near(&self, p: Point, reach: f64) -> Option<usize> {
        (self.places().iter().enumerate().rev())
            .map(|(i, at)| (i, at.distance(p)))
            .filter(|(_, far)| *far <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// The pairs of a column: each a point on one side and the one
    /// across from it. A point with none across from it yet isn't one.
    fn pairs(points: &[Anchor]) -> Vec<[Anchor; 2]> {
        points.as_chunks::<2>().0.to_vec()
    }

    /// The line through the points, as it's drawn.
    fn path(&self) -> Option<Path> {
        let line = match self {
            Placing::Pen { knots, closed } => {
                if knots.len() < 2 {
                    return None;
                }
                let stretch = |a: &Knot, b: &Knot| a.to(b);
                let mut segments: Vec<Segment> = knots.windows(2).map(|w| stretch(&w[0], &w[1])).collect();
                // (Straight back to the start is what closing it does.)
                let (first, last) = (&knots[0], &knots[knots.len() - 1]);
                if *closed && (last.leaves.is_some() || first.reaches.is_some()) {
                    segments.push(stretch(last, first));
                }
                Subpath {
                    start: first.at,
                    segments,
                    closed: *closed,
                }
            }
            Placing::Curve { points, closed } => Subpath::through(points, *closed)?,
            Placing::Column { points } => return column::rails(&Placing::pairs(points)),
        };
        Some(Path { subpaths: vec![line] })
    }

    /// What the points make, finished: a closed line a fill (a running
    /// stitch, where it goes round nothing), an open one a running
    /// stitch, and a column a satin between its sides. None, of too few.
    fn object(&self, thread: Color, set: &ToolSettings) -> Option<Object> {
        let closed = match self {
            Placing::Column { points } => {
                return Object::column(&Placing::pairs(points), set.satin(), thread);
            }
            Placing::Pen { closed, .. } | Placing::Curve { closed, .. } => *closed,
        };
        let path = self.path()?;
        if closed {
            let fill = Object::new(path.clone(), Stitch::Fill(FillStitch::default()), thread);
            if !fill.area().is_empty() {
                return Some(fill);
            }
        }
        Some(Object::new(path, Stitch::Run(set.run()), thread))
    }

    /// Takes the point placed last away. False, where there's none left.
    fn take_back(&mut self) -> bool {
        match self {
            Placing::Pen { knots, closed } => {
                *closed = false;
                knots.pop();
                !knots.is_empty()
            }
            Placing::Curve { points, closed } => {
                *closed = false;
                points.pop();
                !points.is_empty()
            }
            Placing::Column { points } => {
                points.pop();
                !points.is_empty()
            }
        }
    }

    /// Makes a point a corner, or smooth again. (Not the pen's: those
    /// are what they were drawn as.)
    fn turn(&mut self, index: usize) {
        if let Placing::Curve { points, .. } | Placing::Column { points } = self
            && let Some(point) = points.get_mut(index)
        {
            point.corner = !point.corner;
        }
    }

    /// The pointer dragged to `to` on point `index`. The pen's point,
    /// just placed, is made smooth, with one handle where the pointer is
    /// and the other across from it; any other point goes where the
    /// pointer does.
    fn drag(&mut self, index: usize, to: Point, made: bool, straight: bool) {
        match self {
            Placing::Pen { knots, .. } => {
                if let Some(knot) = knots.get_mut(index).filter(|_| made) {
                    // (With Shift held, its handles keep to the angles.)
                    let to = if straight {
                        to.kept_to_angles(knot.at, KEPT_ANGLES)
                    } else {
                        to
                    };
                    knot.leaves = Some(to);
                    knot.reaches = Some(knot.at * 2.0 - to);
                }
            }
            Placing::Curve { points, .. } | Placing::Column { points } => {
                if let Some(point) = points.get_mut(index) {
                    point.at = to;
                }
            }
        }
    }
}

/// Words being typed onto the cloth, where they're to be.
#[derive(Clone, Debug, PartialEq)]
struct Typing {
    /// Where new ones are set from: where a caret stands before any of
    /// them is typed, as far above the place as below it. Their lines
    /// start there, or are centred there, or end there, as the next
    /// words are set to in the Lettering panel.
    at: Point,
    text: String,
    /// The lettering whose words they are, where it's there already.
    editing: Option<ObjectId>,
    /// What new ones are typed along, with the Type on a Path tool:
    /// something that was drawn, and what they stand on, its line from
    /// where it was clicked. They take its place in the design.
    on: Option<(ObjectId, Baseline)>,
    /// Whether they can be of several lines, Enter starting another:
    /// not along a line that was drawn, where they're one line and
    /// Enter sews them.
    lines: bool,
    /// They haven't been given the keys yet.
    fresh: bool,
    /// Where the caret stands among them, and where what's chosen of
    /// them was begun: how many characters come before each. The same,
    /// with nothing chosen.
    caret: (usize, usize),
    /// Where the caret is to be put, and where what's chosen is to
    /// begin from (the same, for none chosen): a press among the words
    /// asked for the caret there, or two for them all.
    aim: Option<(usize, usize)>,
    /// How many times they've been pressed among since they were begun:
    /// clicked twice among them, they're all chosen, and the click that
    /// began them isn't one of the two.
    presses: u8,
    /// A press among the words is down, or just let go: the keys stay
    /// with them, though a click anywhere takes the keys away.
    held: bool,
    /// When the words or the caret last changed, seconds: the caret
    /// shows then, and blinks from there.
    stirred: f64,
}

impl Typing {
    /// What's typed so far as it's set, spaces and all: new words, as
    /// the `next` are set.
    fn lettering(&self, document: &Document, next: &Next) -> Option<Lettering> {
        match self.editing {
            Some(id) => {
                let mut lettering = document.design.object(id)?.lettering.clone()?;
                lettering.reword(&self.text);
                Some(lettering)
            }
            None => match &self.on {
                Some((_, baseline)) => Some(next.set_along(&self.text, baseline)),
                None => next.set_at(&self.text, self.at),
            },
        }
    }

    /// What's typed, as it would be sewn. None, of no words.
    fn object(&self, document: &Document, thread: Color, next: &Next) -> Option<Object> {
        if self.text.trim().is_empty() {
            return None;
        }
        match self.editing {
            Some(id) => {
                let mut object = document.design.object(id)?.clone();
                worded(&mut object, &self.text).then_some(object)
            }
            None => match &self.on {
                Some((_, baseline)) => next.object(next.set_along(&self.text, baseline), thread),
                None => lettered(&self.text, self.at, thread, next),
            },
        }
    }
}

/// Where words being typed stand on the cloth: each place a caret can
/// stand among them, and the box round them all, lying as they lie.
#[derive(Clone, Debug, PartialEq)]
struct Written {
    carets: Vec<Caret>,
    /// The box's corner over where the first line starts.
    corner: Point,
    /// The way the lines run, and the way from one down to the next:
    /// each a millimetre long.
    along: Point,
    down: Point,
    /// How far the box goes each of those ways, mm.
    size: (f64, f64),
}

impl Written {
    fn of(lettering: &Lettering) -> Option<Written> {
        let carets = text::carets(lettering, document::fonts()).ok()?;
        let first = *carets.first()?;
        let along = pt(lettering.placement.a, lettering.placement.b);
        let along = if along.length() > 1e-9 {
            along / along.length()
        } else {
            pt(1.0, 0.0)
        };
        // (Down is the way a caret goes from its head to its foot.)
        let across = pt(-along.y, along.x);
        let down = if (first.foot - first.head).dot(across) < 0.0 {
            across * -1.0
        } else {
            across
        };
        let (mut low, mut high) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        for end in carets.iter().flat_map(|caret| [caret.foot, caret.head]) {
            let (x, y) = (end.dot(along), end.dot(down));
            low = (low.0.min(x), low.1.min(y));
            high = (high.0.max(x), high.1.max(y));
        }
        let tall = high.1 - low.1;
        // (Of several lines, as tall as the first: a line more makes
        // the box taller, not wider.)
        let (mut head, mut foot) = (f64::MAX, f64::MIN);
        let of_first = carets.iter().filter(|caret| caret.line == first.line);
        for end in of_first.flat_map(|caret| [caret.foot, caret.head]) {
            (head, foot) = (head.min(end.dot(down)), foot.max(end.dot(down)));
        }
        // (Along a line the words go where it goes: the box is round
        // them as they are, with no room kept for more.)
        let least = match lettering.baseline {
            Baseline::Along { .. } => 0.0,
            _ => (foot - head) * LEAST_TYPING,
        };
        let wide = (high.0 - low.0).max(least);
        // (What it's wider by than the words is on the side they grow to.)
        let more = wide - (high.0 - low.0);
        let from = match lettering.align {
            model::Align::Start => low.0,
            model::Align::Middle => low.0 - more / 2.0,
            model::Align::End => low.0 - more,
        };
        Some(Written {
            carets,
            corner: along * from + down * low.1,
            along,
            down,
            size: (wide, tall),
        })
    }

    /// The box's corners, with so much room more each way: from over
    /// where the first line starts, round the way a clock's hands go.
    fn corners(&self, room: (f64, f64)) -> [Point; 4] {
        let (left, top) = (self.along * -room.0, self.down * -room.1);
        let (right, bottom) = (self.along * (self.size.0 + room.0), self.down * (self.size.1 + room.1));
        [left + top, right + top, right + bottom, left + bottom].map(|corner| self.corner + corner)
    }

    /// Whether a place is in the box, with so much room more each way.
    fn holds(&self, p: Point, room: (f64, f64)) -> bool {
        let (x, y) = ((p - self.corner).dot(self.along), (p - self.corner).dot(self.down));
        (-room.0..=self.size.0 + room.0).contains(&x) && (-room.1..=self.size.1 + room.1).contains(&y)
    }

    /// Where the caret stands with so many characters before it.
    fn caret(&self, at: usize) -> Option<Caret> {
        (self.carets.iter().find(|caret| caret.at == at))
            .or(self.carets.last())
            .copied()
    }

    /// Where the caret goes from `at` to the line over it (`up`) or the
    /// one under it: the place on that line nearest where it stands, as
    /// the lines lie on the cloth. From the first line up, the start of
    /// the words; from the last down, their end.
    fn a_line_from(&self, at: usize, up: bool) -> Option<usize> {
        let stands = self.caret(at)?;
        let middle = |caret: &Caret| (caret.foot + caret.head) / 2.0;
        let away = |caret: &&Caret| middle(caret).distance(middle(&stands));
        let line = match up {
            true => stands.line.checked_sub(1),
            false => Some(stands.line + 1),
        };
        let near = line.and_then(|line| {
            (self.carets.iter().filter(|caret| caret.line == line)).min_by(|a, b| away(a).total_cmp(&away(b)))
        });
        match (near, up) {
            (Some(caret), _) => Some(caret.at),
            (None, true) => Some(0),
            (None, false) => self.carets.iter().map(|caret| caret.at).max(),
        }
    }
}

/// What the tool in hand is in the middle of, on one design's cloth.
/// How far a press of an arrow key moves what's picked, with the arrow
/// in hand, mm; and with Shift. (At the cloth's usual size, about a
/// point of the screen, and ten.)
pub const NUDGE: (f64, f64) = (0.1, 1.0);

/// The arrow keys, and which way each moves what's picked.
pub(crate) const ARROWS: [(Key, f64, f64); 4] = [
    (Key::ArrowLeft, -1.0, 0.0),
    (Key::ArrowRight, 1.0, 0.0),
    (Key::ArrowUp, 0.0, -1.0),
    (Key::ArrowDown, 0.0, 1.0),
];

#[derive(Default)]
pub(crate) struct Work {
    gesture: Gesture,
    placing: Option<Placing>,
    /// The line picked that what's being placed goes on with.
    continuing: Option<Going>,
    typing: Option<Typing>,
    /// The thread of what's being made, to show before it's made.
    preview: Vec<Thread>,
    /// What's being made, as a shape.
    sketch: Vec<Flat>,
    /// The preview isn't of what's being made any more.
    stale: bool,
    /// The tool that was in hand when it was last shown.
    tool: Option<Tool>,
    /// Where the scissors would cut.
    aim: Option<Snip>,
    /// What was measured last, with the measure tool: it stays until
    /// another is, until Escape, or until another tool is taken.
    measured: Option<Measure>,
    /// The line words are typed along, lit up: the one a click with the
    /// Type on a Path tool would take, or the one being typed on.
    lit: Option<Path>,
    /// Where the pointer last was while held down.
    last: Pos2,
    /// Shift is held: a line, and the pen's points and handles, are kept
    /// to the angles; and what the arrow is pressed on is picked along
    /// with what's picked already.
    straight: bool,
    /// Command (Ctrl) is held: the middle bracket of lettering along a
    /// line only slides it, and doesn't take it across the line; and
    /// what's moved or resized goes where it's taken, lined up with
    /// nothing.
    only_slides: bool,
    /// What the move being made is lined up with, and the lines that
    /// say what it's in line with now.
    lining: Option<LiningUp>,
    lined: Vec<(Point, Point)>,
    /// With a shape tool in hand: what the shape being drawn out is
    /// taken into line with, as of when it was pressed; the lines that
    /// say what the pointer is in line with now, each from a point of
    /// another object to where the pointer's taken to be; and where
    /// the pointer is over the cloth, for the tool's figure beside it.
    marks: Option<Marks>,
    in_line: Vec<(Point, Point)>,
    pointing: Option<Pos2>,
    /// With the Pen, Curvature or Satin Column in hand and points being
    /// placed: what a press where the pointer is would add to them.
    onward: Option<Path>,
    /// With one of the three in hand: where the pointer is over the
    /// cloth, drawn there as a pen; and what a press there would do,
    /// where it would place no point, said by a mark by the pen.
    nib: Option<Pos2>,
    mark: Option<PenMark>,
    /// While a ball in a corner is dragged: the radius its corner has.
    cornered: Option<f64>,
    /// The handle of the flower picked the pointer's over.
    flower_hover: Option<broidy_engine::model::FlowerHandle>,
    /// The petal the Stitch panel sets by itself, to outline: its
    /// flower's group and its part's key (since 0.4.0).
    petal: Option<(GroupId, String)>,
    /// The joins of the satin picked as they were last found, with
    /// whether they're set by hand: see [`JoinsSeen`]. (Found where none are set, they're worked
    /// out from its shape: not done again every time it's drawn.)
    joins_seen: std::cell::RefCell<Option<JoinsSeen>>,
    /// The join of the satin picked that's picked itself, by a click on
    /// it or a drag of it: whose, and its two ends as it was let go.
    /// It's picked while it's one of those that show, until the pointer
    /// is pressed anywhere else or Escape lets go of it. (Delete takes
    /// it away, in place of the object.)
    join_picked: Option<(ObjectId, model::Join)>,
    /// Delete took a join away, and the pointer hasn't been pressed
    /// since: pressed again, or held, it takes nothing more.
    unjoined: bool,
    /// Alt (Option) is held: a rectangle and an ellipse are drawn out
    /// from their middle; what the Rotate tool turns, let go of so, is
    /// a copy; and a ball in a corner dragged so rounds that corner
    /// alone.
    from_middle: bool,
    /// How many more sides, or points, the up and down arrows asked a
    /// polygon or a star being drawn out to have, until the app takes
    /// it.
    more_sides: i32,
    /// The Eyedropper is in hand, or Alt (Option) is held with a brush
    /// in hand and nothing's being drawn: the pointer is an eyedropper,
    /// and a press takes the thread it's on in place of drawing.
    dropper: bool,
    /// The thread the eyedropper took, its color and the spool the
    /// design says it is, until the app takes it.
    taken: Option<(Color, Option<model::Spool>)>,
    /// How far the arrow keys have moved what's picked since they were
    /// pressed, tried out until they're let go (see [`NUDGE`]).
    nudged: Option<Point>,
    /// How the tools are set, as of when the tool in hand was last shown.
    set: ToolSettings,
    /// Where the words being typed stand.
    written: Option<Written>,
    /// What the Lettering panel has to say to the cloth: how the next
    /// words typed here are set, and whether the lettering in hand
    /// waits for the path it's to go on.
    lettering: OnCloth,
    /// Something was clicked for the lettering that waited for a path:
    /// it waits no more.
    path_clicked: bool,
    /// The nodes that show: with Nodes in hand, the points of the
    /// outline of the one object picked, to reshape it by, in place of
    /// the frame that resizes it.
    shown: Option<Shown>,
    /// Delete took a node away, and the pointer hasn't been pressed
    /// since: pressed again, or held, it takes nothing more.
    unnoded: bool,
    /// The nodes as they were when what's held of them was pressed: what
    /// it's dragged from, so nothing drifts.
    held: Option<Nodes>,
    /// How many changes there had been to the design
    /// ([`Document::changes`]) when it was last attended to here.
    changes: u64,
    /// When the frame being shown began, seconds.
    now: f64,
    /// The last click on what's held of them, not dragged: when, and
    /// where on the screen. Another soon after, there, is the second of
    /// two.
    clicked: Option<(f64, Pos2)>,
}

impl Canvas {
    /// How many points the tool in hand is in the middle of placing.
    pub(crate) fn placing_points(&self) -> usize {
        self.work.placing.as_ref().map_or(0, Placing::count)
    }
}

impl Work {
    /// The thread of what's being made.
    pub(crate) fn preview(&self) -> &[Thread] {
        &self.preview
    }

    /// What's being made, as a shape, flat.
    pub(crate) fn sketch(&self) -> &[Flat] {
        &self.sketch
    }

    fn forget_preview(&mut self) {
        self.preview.clear();
        self.sketch.clear();
        self.written = None;
        self.lit = None;
    }

    /// How what's picked is being moved, turned or resized, to show it
    /// so before it's let go.
    pub(crate) fn moving(&self) -> Option<Transform> {
        self.gesture.moving()
    }

    /// What's picked is being turned with the Rotate tool: the point
    /// it's turned about, where the pointer began from and where it is.
    pub(crate) fn turning(&self) -> Option<(Point, Point, Point)> {
        match self.gesture {
            Gesture::Turning {
                about,
                from,
                to,
                dragged: true,
                ..
            } => Some((about, from, to)),
            _ => None,
        }
    }

    /// How far what's picked is being turned with the Rotate tool,
    /// degrees the way a clock's hands go, from −180 to 180: in eighths
    /// of a turn with Shift held. None while it isn't, or while the
    /// pointer's on the point.
    pub(crate) fn turned_by(&self) -> Option<f64> {
        match self.gesture {
            Gesture::Turning {
                about,
                from,
                to,
                dragged: true,
                stepped,
                ..
            } => crate::turn::turned_degrees(about, from, to, stepped),
            _ => None,
        }
    }

    /// Whether what the Rotate tool is turning is to be a copy: it's
    /// being dragged with Option (Alt) held.
    pub(crate) fn turns_a_copy(&self) -> bool {
        self.turning().is_some() && self.from_middle
    }

    /// The object not to show: the lettering whose words are being typed
    /// again, which what's typed stands in for; or what words are being
    /// typed along, which is theirs once they're typed.
    pub(crate) fn hidden(&self) -> Option<ObjectId> {
        let typing = self.typing.as_ref()?;
        typing.editing.or(typing.on.as_ref().map(|(line, _)| *line))
    }

    /// Whether words are being typed.
    pub(crate) fn is_typing(&self) -> bool {
        self.typing.is_some()
    }

    /// The words being typed, where the caret stands among them and
    /// where what's chosen of them was begun.
    pub(crate) fn typed(&self) -> Option<(String, usize, usize)> {
        (self.typing.as_ref()).map(|typing| (typing.text.clone(), typing.caret.0, typing.caret.1))
    }

    /// What's measured, with the measure tool: as far as it's got,
    /// while it's being.
    pub(crate) fn measured(&self) -> Option<Measure> {
        self.measured
    }
}

/// A rectangle's corners, from the top left, clockwise.
fn corners(frame: Rect) -> [Point; 4] {
    [
        frame.min,
        pt(frame.max.x, frame.min.y),
        frame.max,
        pt(frame.min.x, frame.max.y),
    ]
}

/// What holding a handle of the frame and taking the pointer from one
/// place to another does to what's in it. A corner resizes it, the
/// corner across staying where it is; the middle of a side stretches it
/// that way, the side across staying; the knob turns it about its middle.
pub(crate) fn shaping(handle: Handle, frame: Rect, from: Point, to: Point) -> Transform {
    let by = to - from;
    let middle = frame.center();
    match handle {
        Handle::Turn => {
            let (was, now) = (from - middle, to - middle);
            if was.length() < 1e-9 || now.length() < 1e-9 {
                return Transform::IDENTITY;
            }
            Transform::rotate(now.angle() - was.angle()).about(middle)
        }
        Handle::Corner(i) => {
            let (held, across) = (corners(frame)[i % 4], corners(frame)[(i + 2) % 4]);
            let diagonal = held - across;
            let longer = frame.width().max(frame.height());
            if diagonal.length_squared() < 1e-12 || longer < 1e-9 {
                return Transform::IDENTITY;
            }
            // As far as the pointer has gone along the diagonal.
            let times = (held + by - across).dot(diagonal) / diagonal.length_squared();
            let times = times.clamp(SIZES.0 / longer, SIZES.1 / longer);
            Transform::scale(times, times).about(across)
        }
        Handle::Side(i) => {
            let down = i % 2 == 0;
            let (held, across) = match i % 4 {
                0 => (frame.min.y, frame.max.y),
                1 => (frame.max.x, frame.min.x),
                2 => (frame.max.y, frame.min.y),
                _ => (frame.min.x, frame.max.x),
            };
            let size = held - across;
            if size.abs() < 1e-9 {
                return Transform::IDENTITY;
            }
            let times = ((size + if down { by.y } else { by.x }) / size).max(LEAST_STRETCH);
            if down {
                Transform::scale(1.0, times).about(pt(middle.x, across))
            } else {
                Transform::scale(times, 1.0).about(pt(across, middle.y))
            }
        }
    }
}

/// What a tool that draws by hand makes of the pen's path. None, of a
/// tap, or of a tool that doesn't draw.
fn drawn(tool: Tool, pen: &[PenPoint], thread: Color, set: &ToolSettings) -> Option<Object> {
    match tool {
        Tool::Run => Object::drawn(pen, Stitch::Run(set.run()), thread),
        Tool::Line => {
            let (from, to) = (pen.first()?.at, pen.last()?.at);
            (from.distance(to) > LEAST_SAMPLE)
                .then(|| Object::new(Path::line(from, to), Stitch::Run(set.run()), thread))
        }
        Tool::Satin => Object::pressed(pen, set.satin(), thread),
        Tool::Fill => Object::drawn(pen, Stitch::Fill(set.fill()), thread),
        Tool::Brush => set.paintbrush().stroke(pen, thread),
        _ => None,
    }
}

/// The outline a shape tool draws out from where it was pressed to where
/// the pointer is. A rectangle and an ellipse fill the box between the
/// two (`middle`: the box about the first, as far each way), a square
/// and a circle with `even`, as far across as the longer way and down.
/// A polygon and a star have their middle at the first and a corner at
/// the second (`even`: as far out, their first corner straight up).
/// None, of a tool that draws none, or where the two are too near to
/// make a shape of.
fn figure(tool: Tool, from: Point, to: Point, even: bool, middle: bool, set: &ToolSettings) -> Option<Path> {
    let mut reach = to - from;
    match tool {
        Tool::Rectangle | Tool::Ellipse | Tool::Eye | Tool::Flower => {
            if even {
                let side = reach.x.abs().max(reach.y.abs());
                let toward = |way: f64| if way < 0.0 { -side } else { side };
                reach = pt(toward(reach.x), toward(reach.y));
            }
            if reach.x.abs() < LEAST_SAMPLE || reach.y.abs() < LEAST_SAMPLE {
                return None;
            }
            let (one, other) = if middle {
                (from - reach, from + reach)
            } else {
                (from, from + reach)
            };
            let round = Rect::of(&[one, other]);
            Some(match tool {
                Tool::Rectangle => Path::rect(round),
                _ => Path::ellipse(round.center(), round.width() / 2.0, round.height() / 2.0),
            })
        }
        Tool::Polygon | Tool::Star => {
            let out = reach.length();
            if out < LEAST_SAMPLE {
                return None;
            }
            let first = if even {
                -std::f64::consts::FRAC_PI_2
            } else {
                reach.angle()
            };
            let (corners, inner) = match tool {
                Tool::Polygon => (set.polygon_sides.clamp(POLYGON_SIDES.0, POLYGON_SIDES.1), out),
                _ => (
                    2 * set.star_points.clamp(STAR_POINTS.0, STAR_POINTS.1),
                    out * set.star_inner.clamp(0.0, 1.0),
                ),
            };
            let points: Vec<Point> = (0..corners)
                .map(|i| {
                    let turn = first + std::f64::consts::TAU * i as f64 / corners as f64;
                    from + Point::from_angle(turn) * if i % 2 == 0 { out } else { inner }
                })
                .collect();
            Some(Path::polyline(&points, true))
        }
        _ => None,
    }
}

/// The points round the outside of some points of the screen, in order
/// (a gift wrapping: they're few).
fn hull(points: Vec<Pos2>) -> Vec<Pos2> {
    let Some(start) = (points.iter().copied()).min_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y))) else {
        return points;
    };
    let mut round = vec![start];
    loop {
        let from = round[round.len() - 1];
        let mut next = points[0];
        for &other in &points {
            let turn = (next - from).x * (other - from).y - (next - from).y * (other - from).x;
            let further = (other - from).length_sq() > (next - from).length_sq();
            if next == from || turn < 0.0 || (turn == 0.0 && further) {
                next = other;
            }
        }
        if next == start || round.len() > points.len() {
            return round;
        }
        round.push(next);
    }
}

/// An object's thread as it would lie, sewn on its own on the
/// document's cloth.
fn sewn_alone(document: &Document, object: Object) -> Vec<Thread> {
    sewn_together(document, vec![object])
}

/// Objects' thread as it would lie, sewn on their own on the document's
/// cloth, in the order they're given.
fn sewn_together(document: &Document, objects: Vec<Object>) -> Vec<Thread> {
    let mut alone = Design::new("");
    alone.fabric = document.design.fabric;
    alone.settings = document.design.settings;
    for object in objects {
        alone.add(object);
    }
    document::threads(&plan::plan(&alone))
}

/// The eye the Eye Generator draws out from `from` to `to`: in the box
/// between them, as an ellipse is drawn out (as tall as it's wide, with
/// `even`; about the first, with `middle`). Clicked, with nothing
/// drawn out, it's as large as its bar says, its middle where it was
/// clicked.
fn eye_drawn(from: Point, to: Point, even: bool, middle: bool, set: &ToolSettings) -> Eye {
    match figure(Tool::Eye, from, to, even, middle, set) {
        Some(drawn) => {
            let round = drawn.tight_bounds();
            set.eye(round.center(), Some((round.width(), round.height())))
        }
        None => set.eye(from, None),
    }
}

/// The flower the Flower Generator draws out from `from` to `to`: its
/// head in the box between them, as the eye's is. Clicked, with nothing
/// drawn out, it's as large as its bar says, its head's middle where it
/// was clicked.
fn flower_drawn(from: Point, to: Point, even: bool, middle: bool, set: &ToolSettings) -> Flower {
    match figure(Tool::Flower, from, to, even, middle, set) {
        Some(drawn) => {
            let round = drawn.tight_bounds();
            set.flower(round.center(), Some((round.width(), round.height())))
        }
        None => set.flower(from, None),
    }
}

/// The line a baseline along one is along. None, of any other.
fn line_of(baseline: &Baseline) -> Option<Path> {
    match baseline {
        Baseline::Along { line, .. } => Some(line.clone()),
        _ => None,
    }
}

/// New words to sew, set from `at` as the `next` are set in the
/// Lettering panel (see [`Next::set_at`]), in the stitch chosen for
/// them there. None, of no words.
fn lettered(words: &str, at: Point, thread: Color, next: &Next) -> Option<Object> {
    if words.trim().is_empty() {
        return None;
    }
    next.object(next.set_at(words, at)?, thread)
}

/// Sets a lettering's words anew, just as they're given, the room given
/// between two of its letters staying with the two (see
/// [`Lettering::reword`]). False, with the object as it was, where it
/// isn't lettering or they can't be set.
fn worded(object: &mut Object, words: &str) -> bool {
    let Some(lettering) = object.lettering.as_mut() else {
        return false;
    };
    let (was, kerned) = (lettering.text.clone(), lettering.kerning.clone());
    lettering.reword(words);
    if !lettering::reset(object) {
        if let Some(lettering) = object.lettering.as_mut() {
            (lettering.text, lettering.kerning) = (was, kerned);
        }
        return false;
    }
    true
}

/// Sets a lettering's words anew, without the room before and after
/// them, and calls it by them. False, with the object as it was, where
/// it isn't lettering or the words are none.
fn reworded(object: &mut Object, words: &str) -> bool {
    let words = words.trim();
    if words.is_empty() || !worded(object, words) {
        return false;
    }
    object.name = lettering::name_of(words);
    true
}

/// What the pointer did, in the order it did it.
#[derive(Clone, Copy)]
enum Did {
    Press(Pos2),
    Move(Pos2),
    Release(Pos2),
}

fn color(of: Color) -> Color32 {
    Color32::from_rgb(of.r, of.g, of.b)
}

/// How wide the line of a shape is shown, where it's shown round a
/// pattern that doesn't reach it everywhere.
const SHAPE_LINE: f32 = 1.0;
/// The ball in a corner of what's picked: how wide it is and the dot in
/// its middle, how far in from a sharp corner it is, how near a press
/// takes it, and how large on the screen an object is at the least to
/// have them.
const CORNER_BALL: f32 = 10.0;
const CORNER_DOT: f32 = 3.0;
const CORNER_IN: f32 = 13.0;
const CORNER_REACH: f32 = 8.0;
const CORNER_LEAST: f32 = 30.0;
/// The handle an eye picked is made to look by, where its iris is: how
/// wide its ring is, the dot in its middle and the ticks out from it (a
/// sight, told from a corner's ball), how near a press takes it, and
/// how large on the screen an eye is at the least (the smaller way) to
/// have one.
const GAZE_RING: f32 = 14.0;
const GAZE_DOT: f32 = 3.0;
const GAZE_TICK: f32 = 4.0;
const GAZE_REACH: f32 = 9.0;
const GAZE_LEAST: f32 = 36.0;
/// The dashes of the line round where the eye can look, while its
/// handle's held, and the gap after each.
const GAZE_DASH: (f32, f32) = (4.0, 3.0);
/// Where the columns of a satin picked meet: how wide the diamond at
/// each end of a join is, how near a press takes an end, and the join
/// itself, on the screen; and a dash of a join found and the gap after.
const JOIN_DIAMOND: f32 = 10.0;
const JOIN_REACH: f32 = 8.0;
const JOIN_LINE_REACH: f32 = 5.0;
const JOIN_DASH: (f32, f32) = (5.0, 3.0);

/// With the nodes showing, a press within reach of a node and of a
/// join's end takes the end only where it's nearer than the node by more
/// than this, on the screen: where they're as near (an end on a node, as
/// where a T's stem meets its bar), it's the node, drawn over the end.
const NODE_OVER_JOIN: f32 = 1.0;
/// How wide a join's diamond is while the join is picked.
const JOIN_PICKED: f32 = 12.0;

/// The joins of the satin picked, as they were last found (see
/// [`Work::joins_seen`]): whose, of what outline and stitch, whether it
/// was free to change, and they, each with whether it's set by hand.
type JoinsSeen = (ObjectId, Path, Stitch, bool, Option<Vec<(model::Join, bool)>>);

/// A join of the satin picked that a press takes or that's picked:
/// whose, the joins that show (each with whether it's set by hand), and
/// which of them it is.
type JoinOf = (ObjectId, Vec<(model::Join, bool)>, usize);

/// How far right of the pointer and over it the radius is said while
/// a corner's ball is held (and how far what's picked is turned, with
/// the Rotate tool).
const CORNER_SAID: (f32, f32) = (14.0, 10.0);

/// A figure beside the pointer, right of it and under it, on a white
/// plate with a hairline round it: the shape tool's own, or the plus
/// that says the Rotate tool turns a copy.
pub(crate) fn badge_beside(painter: &Painter, pointer: Pos2, icon: Icon) {
    let plate = egui::Rect::from_min_size(pointer + vec2(BADGE_AT.0, BADGE_AT.1), Vec2::splat(BADGE));
    painter.rect(
        plate,
        4.0,
        Color32::WHITE,
        Stroke::new(1.0, Color32::from_black_alpha(40)),
        StrokeKind::Outside,
    );
    let figure = egui::Rect::from_center_size(plate.center(), Vec2::splat(BADGE_FIGURE));
    icons::paint(painter, icon, figure, Color32::from_gray(24));
}

/// What's said beside the pointer as something's dragged: in a capsule
/// in the cloth's blue up and right of it, white, 12 medium.
pub(crate) fn said_beside(painter: &Painter, pointer: Pos2, said: String) {
    let colors = theme::palette(painter.ctx());
    let words = painter.layout_no_wrap(said, theme::font(12.0, MEDIUM), colors.on_accent);
    let capsule = words.size() + vec2(16.0, 6.0);
    let middle = pointer + vec2(CORNER_SAID.0 + capsule.x / 2.0, -CORNER_SAID.1 - capsule.y / 2.0);
    painter.rect_filled(
        egui::Rect::from_center_size(middle, capsule),
        capsule.y / 2.0,
        theme::ON_CLOTH,
    );
    painter.galley(middle - words.size() / 2.0, words, colors.on_accent);
}

/// How thick the line of the frame round what's picked is.
const FRAME_LINE: f32 = 1.0;
/// The own line of an object picked with the arrow: how thick it's
/// drawn, its dashes and the gaps between them; how wide the square at
/// each of its points is, and how far apart on the screen two of them
/// are at the least.
const OWN_LINE: (f32, f32, f32) = (1.0, 6.0, 4.0);
const OWN_POINT: f32 = 5.0;
const OWN_POINT_APART: f32 = 7.0;
/// What the Pen, Curvature or Satin Column would add, before it's
/// pressed: how thick its line is, and its dashes and the gaps between
/// them.
const PEN_ONWARD: (f32, f32, f32) = (1.0, 5.0, 4.0);
/// A satin's path, where it's shown over lettering: how wide a column's
/// sides are drawn and the lines across it, and the dashes and gaps of
/// the line across each of its ends.
const SATIN_SIDE: f32 = 1.5;
const SATIN_ACROSS: f32 = 1.0;
const SATIN_END: (f32, f32) = (4.0, 3.0);

/// Draws a line through points a stretch at a time: a sharp corner of
/// it doesn't throw a spike, as one drawn all in one does.
/// A dashed line through points of the screen, round to the first of
/// them where it's `closed`: only as much of it as is within `room`,
/// the dashes where they'd be were it all drawn.
pub(crate) fn dashes(
    painter: &Painter,
    points: &[Pos2],
    closed: bool,
    room: egui::Rect,
    stroke: Stroke,
    dash: f32,
    gap: f32,
) {
    let every = dash + gap;
    let back = (closed && points.len() > 2).then(|| [points[points.len() - 1], points[0]]);
    let mut gone = 0.0_f32;
    for [a, b] in points.windows(2).map(|two| [two[0], two[1]]).chain(back) {
        let long = a.distance(b);
        if long < 1e-6 {
            continue;
        }
        if let Some((from, to)) = stretch_within(a, b, room) {
            let (from, to) = (gone + from * long, gone + to * long);
            let mut k = (from / every).floor();
            while k * every < to {
                let (start, end) = ((k * every).max(from), (k * every + dash).min(to));
                if end > start {
                    let on = |along: f32| a + (b - a) * ((along - gone) / long);
                    painter.line_segment([on(start), on(end)], stroke);
                }
                k += 1.0;
            }
        }
        gone += long;
    }
}

/// How much of the stretch from `a` to `b` is within `room`: from what
/// share of the way along it to what share. None, where none of it is.
fn stretch_within(a: Pos2, b: Pos2, room: egui::Rect) -> Option<(f32, f32)> {
    let (mut from, mut to) = (0.0_f32, 1.0_f32);
    let way = b - a;
    for (toward, left) in [
        (-way.x, a.x - room.min.x),
        (way.x, room.max.x - a.x),
        (-way.y, a.y - room.min.y),
        (way.y, room.max.y - a.y),
    ] {
        if toward == 0.0 {
            if left < 0.0 {
                return None;
            }
        } else if toward < 0.0 {
            from = from.max(left / toward);
        } else {
            to = to.min(left / toward);
        }
    }
    (from <= to).then_some((from, to))
}

pub(crate) fn stretches(painter: &Painter, points: &[Pos2], closed: bool, stroke: Stroke) {
    for two in points.windows(2) {
        painter.line_segment([two[0], two[1]], stroke);
    }
    if let (true, Some(first), Some(last)) = (closed && points.len() > 2, points.first(), points.last()) {
        painter.line_segment([*last, *first], stroke);
    }
}

impl Canvas {
    /// The place on the cloth, mm, under a point of the screen.
    pub(crate) fn place(&self, at: Pos2) -> Point {
        let on = self.on_cloth(at);
        pt(f64::from(on.x), f64::from(on.y))
    }

    /// Where on the screen a place on the cloth is.
    pub(crate) fn spot(&self, p: Point) -> Pos2 {
        self.on_screen(vec2(p.x as f32, p.y as f32))
    }

    /// So many points of the screen, in millimetres of the cloth.
    pub(crate) fn mm(&self, points: f32) -> f64 {
        f64::from(points / self.scale())
    }

    /// How near thread a click picks an object, mm.
    pub(crate) fn pick_reach(&self) -> f64 {
        self.mm(PICK).max(LEAST_PICK)
    }

    /// The frame's handles, each with where it is on the screen: the
    /// knob, the corners, and (with `sides`) the middle of each side
    /// long enough to have one and with something to stretch. Without:
    /// what's in the frame is resized only whole, at its proportions.
    fn handles(&self, frame: Rect, sides: bool) -> Vec<(Handle, Pos2)> {
        let shown = egui::Rect::from_min_max(self.spot(frame.min), self.spot(frame.max)).expand(FRAME_ROOM);
        let mut handles = vec![(Handle::Turn, pos2(shown.center().x, shown.top() - KNOB_ABOVE))];
        let at = [
            shown.left_top(),
            shown.right_top(),
            shown.right_bottom(),
            shown.left_bottom(),
        ];
        handles.extend(at.into_iter().enumerate().map(|(i, at)| (Handle::Corner(i), at)));
        if !sides {
            return handles;
        }
        if shown.width() >= LEAST_SIDE && frame.height() > 1e-6 {
            handles.push((Handle::Side(0), shown.center_top()));
            handles.push((Handle::Side(2), shown.center_bottom()));
        }
        if shown.height() >= LEAST_SIDE && frame.width() > 1e-6 {
            handles.push((Handle::Side(1), shown.right_center()));
            handles.push((Handle::Side(3), shown.left_center()));
        }
        handles
    }

    /// The handle of the frame a point of the screen is on.
    fn handle_at(&self, frame: Rect, at: Pos2, sides: bool) -> Option<Handle> {
        (self.handles(frame, sides).into_iter())
            .map(|(handle, on)| (handle, (on - at).length()))
            .filter(|(_, far)| *far <= GRAB)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(handle, _)| handle)
    }

    /// Does what the pointer and the keys ask of the tool in hand.
    pub(crate) fn attend(&mut self, ui: &Ui, response: &Response, document: &mut Document, tools: &Tools) {
        let (tool, thread) = (tools.in_hand(), tools.thread());
        if self.work.set != tools.set {
            // Set another way: what's being made is shown as it'll be now.
            self.work.set = tools.set;
            self.work.stale = true;
        }
        if self.work.tool != Some(tool) {
            // Another tool in hand: what the last was at is finished.
            self.put_down(document, thread);
            self.work.tool = Some(tool);
        }
        // While Annotate is on, the pointer puts comments on the cloth
        // for the agent, whatever tool is in hand, and does nothing else.
        if self.noting() {
            self.work.shown = None;
            self.note(ui, response, document);
            self.work.changes = document.changes();
            return;
        }
        // With an object's stitches being set by hand, the pointer and
        // the keys are its needle points', and nothing else's; another
        // tool taken in hand puts them away.
        if self.sets_stitches().is_some() {
            if tool == Tool::Nodes {
                self.work.shown = None;
                self.edit_stitches(ui, response, document);
                self.work.changes = document.changes();
                return;
            }
            self.close_stitches(document, false);
        }
        self.keys(ui, document, thread, tool);
        if std::mem::replace(&mut self.work.changes, document.changes()) != document.changes()
            && matches!(
                self.work.gesture,
                Gesture::Moving { .. }
                    | Gesture::Shaping { .. }
                    | Gesture::Reshaping { .. }
                    | Gesture::Bracketing { .. }
                    | Gesture::Marking { .. }
                    | Gesture::Flowering(_)
            )
        {
            // The design was changed under what the arrow holds of it
            // (an agent at work on it; Undo itself gives up what's held,
            // since 0.4.1, and changes nothing else): it's let go of
            // there. Dragged on, it would be put back as it was when it
            // was pressed, over the change.
            self.work.gesture = Gesture::None;
            self.work.held = None;
        }
        // With the fill angle tool on, the arrow sets which way the
        // rows of the fill picked run, and does nothing else.
        if self.aiming_rows(tool) {
            self.work.shown = None;
            self.aim_rows(ui, response, document);
            self.work.changes = document.changes();
            return;
        }
        // So with a Flow Run's guides: it draws them and moves their
        // points, or puts the point strokes go from.
        if self.guiding(tool) {
            self.work.shown = None;
            self.edit_guides(ui, response, document);
            self.work.changes = document.changes();
            return;
        }
        // So with Set Order: it puts the parts of the object picked in
        // order, and does nothing else.
        if self.ordering() && tool == Tool::Select {
            self.work.shown = None;
            self.order_parts(ui, response, document);
            self.work.changes = document.changes();
            return;
        }
        self.take_nodes(tool, document);

        self.work.only_slides = ui.input(|input| input.modifiers.command);
        let alt = ui.input(|input| input.modifiers.alt);
        let brush = matches!(tool, Tool::Brush | Tool::BlobBrush);
        self.work.dropper = tool == Tool::Eyedropper || (alt && brush && self.work.gesture == Gesture::None);
        if alt != self.work.from_middle {
            // (Alt pressed or let go with a shape being drawn out: it's
            // about its middle, or from its corner again, where it is.)
            self.work.from_middle = alt;
            self.work.stale |= matches!(self.work.gesture, Gesture::Figuring { .. });
        }
        let shift = ui.input(|input| input.modifiers.shift);
        if shift != self.work.straight {
            self.work.straight = shift;
            // Shift pressed or let go with a line or a pen's handle held:
            // it turns to where it's kept, or back, without the pointer
            // moving.
            if self.work.gesture != Gesture::None {
                self.drag(self.work.last, tool);
            }
        }
        self.work.now = ui.input(|input| input.time);
        let (stream, down, twice, space) = ui.input(|input| {
            let stream: Vec<Did> = (input.events.iter())
                .filter_map(|event| match event {
                    egui::Event::PointerMoved(at) => Some(Did::Move(*at)),
                    egui::Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        ..
                    } => Some(if *pressed { Did::Press(*pos) } else { Did::Release(*pos) }),
                    _ => None,
                })
                .collect();
            (
                stream,
                input.pointer.primary_down(),
                input.pointer.button_double_clicked(PointerButton::Primary),
                input.key_down(Key::Space),
            )
        });
        // (The Hand drags the cloth, as Space held does: nothing of the
        // design is pressed on.)
        let space = space || tool == Tool::Hand;
        // (Pressed and let go within the one frame, it's a click.)
        let ours = response.is_pointer_button_down_on() || response.clicked();
        // (A press that's the menu's over the cloth, which it closes or
        // asks for, isn't the tool's.)
        let menus = self.menu_has_press(ui, tool);
        for did in stream {
            match did {
                Did::Press(at) => {
                    if ours && !space && !menus && self.view.contains(at) && self.work.gesture == Gesture::None {
                        self.press(at, tool, thread, document);
                    }
                }
                Did::Move(at) => self.drag(at, tool),
                Did::Release(at) => {
                    self.drag(at, tool);
                    self.release(at, tool, thread, document);
                }
            }
        }
        if !down && self.work.gesture != Gesture::None {
            // Let go of out of sight.
            self.release(self.work.last, tool, thread, document);
        }
        if self.work.gesture == Gesture::Measuring {
            // As far as the pointer is now.
            self.measure_to(self.work.last, document);
        }
        if let Gesture::Reshaping {
            hold,
            from,
            to,
            dragged: true,
            ..
        } = self.work.gesture
        {
            // The outline as it is with what's held where the pointer is.
            self.reshape(hold, from, to, document);
        }
        if let Gesture::Joining { id, dragged: true, .. } = &self.work.gesture {
            // The joins with the one held where the pointer is, sewn so.
            let (id, moved) = (*id, by_hand(&self.joins_moved(document)));
            document.try_out(|design| {
                design.set_satin_joins(id, &moved);
            });
        }
        if let Gesture::Cornering {
            corner,
            of,
            whose,
            to,
            dragged: true,
            ..
        } = &self.work.gesture
        {
            // The corners as round as the ball is far in, or with Option
            // (Alt) held that one alone; and how round the one whose
            // ball it is has come to be.
            let (at, radius) = (corner.at, self.radius_by(corner, *to));
            match self.work.from_middle {
                true => document.round_one_by_hand(*of, at, radius),
                false => document.round_by_hand(whose, radius),
            }
            self.work.cornered = (document.corners().iter())
                .find(|(_, other)| other.at.distance(at) < 1e-3)
                .map(|(_, other)| other.radius);
        } else {
            self.work.cornered = None;
        }
        if let Gesture::Gazing {
            group,
            gazed,
            grab,
            to,
            dragged: true,
            ..
        } = &self.work.gesture
        {
            // The eye looking where the handle's been taken (and the
            // other of a pair as it's set to), made again as it goes
            // (from the eye as it was when it was pressed); a frame more
            // where it's moved, for the panel, drawn before the cloth, to
            // say where it looks with the pointer held still.
            let (group, looking) = (*group, gazed.looking_at(*to + *grab));
            let was = document.design.smart(group).map(|smart| &smart.of);
            if was != Some(&looking) {
                ui.ctx().request_repaint();
            }
            document.try_out(|design| {
                design.set_smart(group, looking);
            });
        }
        // The flower picked as its handle held sets it.
        self.flower_try(ui, document);
        if let Gesture::Bracketing {
            bracket,
            room,
            flip,
            from,
            dragged: true,
            ..
        } = self.work.gesture
        {
            // The lettering as it is with the bracket where the pointer is.
            self.bracket_to(bracket, room, flip, from, document);
        }
        if let Gesture::Marking {
            marker,
            to,
            dragged: true,
            ..
        } = self.work.gesture
        {
            // The point where the pointer is, on the outline.
            self.put_point(marker, to, document);
        }
        // (What was done may have left another outline to show them of.)
        self.take_nodes(tool, document);
        if twice && self.work.placing.is_some() && self.work.gesture == Gesture::None {
            self.finish_placing(document, thread);
        } else if twice && ours && !space {
            self.clicked_twice(tool, document);
        }

        let hover = response.hover_pos().filter(|at| self.view.contains(*at));
        self.flower_hover(hover, document, tool);
        self.work.aim = match (tool, hover) {
            (Tool::Scissors, Some(at)) => {
                (document.design).snip_at(self.place(at), self.mm(SNIP), document.selection())
            }
            _ => None,
        };
        if self.work.stale {
            self.refresh(tool, thread, document);
        }
        if self.work.typing.is_none() {
            // (While words are typed, it's the line they're on.)
            self.work.lit = match (tool, hover) {
                (Tool::TypeOnPath, Some(at)) if !self.work.lettering.picking_path => {
                    (self.line_to_type_on(self.place(at), document)).and_then(|(_, baseline)| line_of(&baseline))
                }
                (Tool::Type, Some(at)) if !self.work.lettering.picking_path => {
                    (self.open_line_to_type_on(self.place(at), document)).and_then(|(_, baseline)| line_of(&baseline))
                }
                _ => None,
            };
        }
        self.work.nib = None;
        if let Some(at) = hover.filter(|_| !space) {
            let cursor = self.cursor(tool, at, document);
            ui.ctx().set_cursor_icon(cursor);
            self.work.nib = (tool.places_points() && cursor == CursorIcon::None).then_some(at);
        }
        // With a shape tool in hand: its figure beside the pointer, and
        // before anything's drawn, what the pointer is in line with
        // (unless Command is held).
        self.work.pointing = hover.filter(|_| tool.shapes() && !space);
        // With the Pen, Curvature or Satin Column in hand and the button
        // up: the point a press where the pointer is would place, taken
        // into line the same, and what it would add to what's placed.
        let free = self.work.gesture == Gesture::None;
        let pressed = (hover.filter(|_| tool.places_points() && free && !space)).map(|at| self.place(at));
        let point = pressed.and_then(|p| self.point_to_place(tool, p, document));
        self.work.onward = pressed.and_then(|p| self.stretch_to_come(p, point.as_ref().map(|(at, _)| *at)));
        // And by the pen, what a press there would do where it would place
        // no point; held down on a point, what letting go would do.
        self.work.mark = match (self.work.nib, pressed) {
            (None, _) => None,
            (Some(_), Some(p)) => self.press_mark(tool, p, document),
            (Some(_), None) => self.held_mark(),
        };
        if !matches!(self.work.gesture, Gesture::Figuring { .. }) {
            self.work.marks = None;
            self.work.in_line = match self.work.pointing {
                Some(at) if free && !self.unlined() => {
                    let marks = Marks::of(document, self.ruled.in_force(document));
                    marks.take(self.place(at), self.mm(LINED_REACH)).1
                }
                _ => point.map(|(_, lines)| lines).unwrap_or_default(),
            };
        }
        // (What was done here isn't a change from under it.)
        self.work.changes = document.changes();
    }

    /// Where the Repeat tool's copies go, drawn out from `from` to `to`:
    /// what takes what's picked to each. In a row, a copy for each step
    /// that way; round a circle, `to` is its middle. None, reflected
    /// (that's its bar's buttons'), or with nothing picked.
    fn repeat_steps(&self, from: Point, to: Point, document: &Document) -> Vec<Transform> {
        let set = &self.work.set;
        let Some(round) = repeated_round(document) else {
            return Vec::new();
        };
        match set.repeat_way {
            RepeatWay::Line => layout::row(round, to - from, set.repeat_gap, set.repeat_turn.to_radians()),
            RepeatWay::Circle => {
                let count = (!set.repeat_fits).then_some(set.repeat_count);
                layout::ring(round, to, count, set.repeat_gap, set.repeat_turned)
            }
            RepeatWay::Kaleidoscope => {
                let count = (!set.repeat_fits).then_some(set.repeat_count);
                layout::kaleidoscope(round, to, count, set.repeat_gap)
            }
            RepeatWay::Mirror => Vec::new(),
        }
    }

    /// The copies being drawn out with the Repeat tool, while they
    /// are: what takes what's picked to each.
    fn repeating(&self, document: &Document) -> Option<Vec<Transform>> {
        match self.work.gesture {
            Gesture::Repeating {
                from,
                to,
                dragged: true,
                ..
            } => Some(self.repeat_steps(from, to, document)),
            _ => None,
        }
    }

    /// How many copies are being drawn out with the Repeat tool, and
    /// how many stitches they are, while some are.
    pub(crate) fn repeat_said(&self, document: &Document) -> Option<(usize, usize)> {
        let copies = self.repeating(document)?.len();
        let sewn = document.plan.object_stitches();
        let each: usize = (document.selection().iter()).filter_map(|id| sewn.get(id)).sum();
        Some((copies, copies * each))
    }

    /// What's picked reflected, as the Repeat tool's bar asks: as far
    /// from it as the bar has set. One change; in one group with what
    /// they're of, all picked. False, with nothing picked.
    pub(crate) fn repeat_mirrored(&mut self, way: Mirror, apart: f64, document: &mut Document) -> bool {
        let Some(round) = repeated_round(document) else {
            return false;
        };
        document.repeat_selection(&layout::mirrored(round, way, apart), words().a_group)
    }

    /// A place on the cloth clicked twice. Lettering, with the arrow in
    /// hand: its words are typed again there, as the Type tool types
    /// them at one click, the caret among them where they were clicked;
    /// the arrow stays in hand. Among words being typed, both clicks:
    /// they're all chosen, and what's typed next is in their place. Any
    /// other object, with the arrow in hand: its stitches are opened to
    /// be set by hand (see [`crate::by_hand`]).
    fn clicked_twice(&mut self, tool: Tool, document: &mut Document) {
        let p = self.place(self.work.last);
        let room = self.typing_room();
        if let Some(typing) = &mut self.work.typing {
            let among = (self.work.written.as_ref()).is_some_and(|written| written.holds(p, room));
            if among && typing.presses >= 2 {
                typing.aim = Some((typing.text.chars().count(), 0));
                typing.held = true;
            }
            return;
        }
        if tool != Tool::Select || self.work.gesture != Gesture::None || self.work.shown.is_some() {
            return;
        }
        let words = document.object_at(p, self.pick_reach()).filter(|id| {
            (document.design.object(*id)).is_some_and(|object| object.lettering.is_some() && !object.locked)
        });
        if let Some(id) = words {
            self.begin_typing(p, Some(id), None, document);
            return;
        }
        // Any other object: its stitches, to set by hand.
        if let Some(id) = document.object_at(p, self.pick_reach()) {
            self.open_stitches(id, tool, document);
        }
    }

    /// What the pointer looks like over a point of the cloth.
    fn cursor(&self, tool: Tool, at: Pos2, document: &Document) -> CursorIcon {
        if self.work.dropper {
            // (The eyedropper is drawn over the cloth in its place.)
            return CursorIcon::None;
        }
        // (Among words being typed it's the one that types, whatever
        // tool began them.)
        if self.work.typing.is_some()
            && (self.work.written.as_ref()).is_some_and(|written| written.holds(self.place(at), self.typing_room()))
        {
            return CursorIcon::Text;
        }
        if let Some(icon) = self.flower_cursor(at, document, tool) {
            return icon;
        }
        match tool {
            Tool::Select | Tool::Nodes if matches!(self.work.gesture, Gesture::Marking { .. }) => CursorIcon::Grabbing,
            Tool::Select if self.ends.putting.is_some() && document.lone_picked().is_some() => CursorIcon::Crosshair,
            Tool::Select | Tool::Nodes if self.marker_at(at, document).is_some() => CursorIcon::Grab,
            Tool::Select | Tool::Nodes if matches!(self.work.gesture, Gesture::Reshaping { .. }) => {
                CursorIcon::Grabbing
            }
            Tool::Select | Tool::Nodes if matches!(self.work.gesture, Gesture::Bracketing { .. }) => {
                CursorIcon::Grabbing
            }
            Tool::Select | Tool::Nodes if matches!(self.work.gesture, Gesture::Joining { .. }) => CursorIcon::Grabbing,
            // (With the nodes showing, a join's end before the node under
            // it where the end is nearer, and its line before the outline.)
            Tool::Nodes if self.join_among_nodes(document, tool, at).is_some() => CursorIcon::Grab,
            Tool::Select | Tool::Nodes if self.hold_at(at).is_some() || self.other_line_at(at).is_some() => {
                CursorIcon::PointingHand
            }
            Tool::Select | Tool::Nodes if self.bracket_at(at, document).is_some() => CursorIcon::Grab,
            Tool::Select if matches!(self.work.gesture, Gesture::Cornering { .. }) => CursorIcon::Grabbing,
            Tool::Select if matches!(self.work.gesture, Gesture::Gazing { .. }) => CursorIcon::Grabbing,
            Tool::Select if self.gaze_at(at, document, tool).is_some() => CursorIcon::Grab,
            Tool::Select | Tool::Nodes
                if (self.joins_shown(document, tool)).is_some_and(|(_, joins)| self.join_at(&joins, at).is_some()) =>
            {
                CursorIcon::Grab
            }
            Tool::Select
                if (self.corner_balls(document, tool).iter())
                    .any(|(_, _, ball)| self.spot(*ball).distance(at) <= CORNER_REACH) =>
            {
                CursorIcon::Grab
            }
            Tool::Select | Tool::Nodes => {
                // (The frame's handles aren't there while nodes show.)
                let handle = (document.extent())
                    .filter(|_| self.work.shown.is_none())
                    .and_then(|frame| self.handle_at(frame, at, !document.keeps_proportions()));
                match handle {
                    Some(Handle::Turn) => CursorIcon::Grab,
                    Some(Handle::Corner(i)) if i % 2 == 0 => CursorIcon::ResizeNwSe,
                    Some(Handle::Corner(_)) => CursorIcon::ResizeNeSw,
                    Some(Handle::Side(i)) if i % 2 == 0 => CursorIcon::ResizeVertical,
                    Some(Handle::Side(_)) => CursorIcon::ResizeHorizontal,
                    None if matches!(self.work.gesture, Gesture::Moving { .. }) => CursorIcon::Move,
                    None => {
                        // (Over what's picked: thread, or else a
                        // picture to draw over.)
                        let p = self.place(at);
                        let picked = match document.object_at(p, self.pick_reach()) {
                            Some(id) => document.selection().contains(&id),
                            None => {
                                (document.reference_at(p)).is_some_and(|id| document.picked_references().contains(&id))
                            }
                        };
                        if picked { CursorIcon::Move } else { CursorIcon::Default }
                    }
                }
            }
            Tool::Shapes => CursorIcon::Default,
            Tool::Repeat if document.selection().is_empty() => CursorIcon::Default,
            Tool::Repeat => CursorIcon::Copy,
            // (With nothing picked a click picks, as the arrow's does.)
            Tool::Rotate if !document.has_picked() => CursorIcon::Default,
            Tool::Type | Tool::TypeOnPath => CursorIcon::Text,
            Tool::Border => CursorIcon::PointingHand,
            // (The pen is drawn over the cloth in its place, for each
            // tool that places points.)
            Tool::Pen | Tool::Curvature | Tool::SatinColumn => CursorIcon::None,
            _ => CursorIcon::Crosshair,
        }
    }

    /// Ends what's being placed or typed, as another tool taken does:
    /// it's in the design. Nothing else of the tool in hand is put by
    /// where there's neither.
    pub fn finish(&mut self, document: &mut Document, thread: Color) {
        if self.work.placing.is_some() || self.work.typing.is_some() {
            self.put_down(document, thread);
        }
    }

    /// Finishes what the tool was in the middle of.
    fn put_down(&mut self, document: &mut Document, thread: Color) {
        self.finish_placing(document, thread);
        self.commit_typing(document, thread);
        self.work.gesture = Gesture::None;
        self.work.held = None;
        self.work.forget_preview();
        self.work.aim = None;
        self.work.lit = None;
        self.work.measured = None;
        self.work.marks = None;
        self.work.in_line.clear();
        self.work.onward = None;
        self.work.nib = None;
        self.work.mark = None;
    }

    /// Whether the pointer, held down on the cloth, is in the middle of
    /// something that Undo gives up ([`Canvas::give_up`]): anything but
    /// a point of a line being placed, whose own Undo is.
    fn holds(&self) -> bool {
        !matches!(self.work.gesture, Gesture::None | Gesture::Placed { .. })
            || self.holds_stitches()
            || self.holds_rows()
            || self.holds_guide()
            || self.holds_ruled()
    }

    /// Gives up what the pointer, held down on the cloth, is in the
    /// middle of, as Undo does while it's held (since 0.4.1): the stroke
    /// or the shape being drawn isn't made; what's picked isn't moved,
    /// resized, turned or repeated; nothing's rubbed out, cut, measured
    /// or banded; a click that waits to be let go does nothing; and a
    /// node, a handle, a bracket, a mark, a join, a needle point, a
    /// fill's line or a flow's guide that was being dragged is where it
    /// was pressed. The design is as it was when the pointer was
    /// pressed: nothing of what was held is a change to go back over,
    /// no change before it is gone back over, and one gone back over is
    /// still there to make again. What the press itself picked stays
    /// picked. The button, still down, does nothing more until it's
    /// pressed again. False, with nothing held: and with a point of a
    /// line being placed held, which Undo takes back as ever.
    pub(crate) fn give_up(&mut self, document: &mut Document) -> bool {
        // (Whether anything was held, and whether the design was tried
        // out with it somewhere else, to be put back.)
        let (mut held, mut tried) = match std::mem::take(&mut self.work.gesture) {
            Gesture::None => (false, false),
            placed @ Gesture::Placed { .. } => {
                self.work.gesture = placed;
                (false, false)
            }
            Gesture::Measuring => {
                self.work.measured = None;
                (true, false)
            }
            Gesture::Bracketing { room, dragged, .. } => {
                if dragged {
                    document.lettering_room = Some(room);
                }
                (true, dragged)
            }
            Gesture::Reshaping { dragged, .. }
            | Gesture::Marking { dragged, .. }
            | Gesture::Cornering { dragged, .. }
            | Gesture::Gazing { dragged, .. }
            | Gesture::Joining { dragged, .. } => (true, dragged),
            Gesture::Flowering(flower) => (true, flower.dragged()),
            _ => (true, false),
        };
        for dropped in [self.drop_stitches(), self.drop_rows(), self.drop_guide()] {
            held |= dropped.is_some();
            tried |= dropped == Some(true);
        }
        held |= self.drop_ruled();
        if !held {
            return false;
        }
        if tried {
            document.give_up();
        }
        self.work.held = None;
        self.work.forget_preview();
        self.work.lining = None;
        self.work.lined.clear();
        self.work.marks = None;
        self.work.in_line.clear();
        self.work.cornered = None;
        self.work.stale = true;
        true
    }

    /// Whether there's something to go back over: a change to the
    /// design, a point of what's being placed, or (since 0.4.1) what
    /// the pointer holds on the cloth, which Undo gives up.
    pub fn can_undo(&self, document: &Document) -> bool {
        self.work.placing.is_some() || self.holds() || document.can_undo()
    }

    /// Whether there's a change gone back over to make again: not while
    /// points are being placed, nor (since 0.4.1) while the pointer
    /// holds something on the cloth.
    pub fn can_redo(&self, document: &Document) -> bool {
        self.work.placing.is_none() && !self.holds() && document.can_redo()
    }

    /// Goes back over the last change. While points are placed, the last
    /// of them is what's taken back; and while the pointer holds
    /// something on the cloth, that's given up and no change is gone
    /// back over (since 0.4.1: see [`Canvas::give_up`]).
    pub fn undo(&mut self, document: &mut Document) {
        if self.give_up(document) {
            return;
        }
        let Some(placing) = &mut self.work.placing else {
            document.undo();
            return;
        };
        let left = placing.take_back();
        // (Taken back past where a line taken up again ended, it's let
        // go of: it's as it was.)
        let short = (self.work.continuing).is_some_and(|going| placing.places().len() < going.from);
        if !left || short {
            self.work.placing = None;
            self.work.continuing = None;
        }
        self.work.stale = true;
    }

    /// Makes the change last gone back over again: not while points are
    /// being placed, nor (since 0.4.1) while the pointer holds something
    /// on the cloth, which goes on as it was. (Made again under what's
    /// held, the change would be one the hand hadn't seen when it
    /// pressed, and what's held would be put over it.)
    pub fn redo(&mut self, document: &mut Document) {
        if self.work.placing.is_none() && !self.holds() {
            document.redo();
        }
    }

    /// Whether the keys are the cloth's. A field that's being typed in
    /// has them, and so do the words typed onto the cloth (Escape is
    /// theirs to be given up by); nor are they the cloth's while
    /// something waits for an answer, or the menu over the cloth is
    /// open.
    pub(crate) fn has_the_keys(&self, ui: &Ui) -> bool {
        self.work.typing.is_none()
            && !(ui.ctx()).memory(|memory| memory.focused().is_some() || memory.top_modal_layer().is_some())
            && !self.menu_open()
    }

    /// The keys: going back over a change and making it again, taking
    /// away what's picked (or, while its nodes show, the node picked),
    /// moving it with the arrow keys, and ending what's being placed.
    fn keys(&mut self, ui: &Ui, document: &mut Document, thread: Color, tool: Tool) {
        // Where the arrow keys moved what's picked, it's kept as they're
        // let go of (or as the pointer's pressed): one change.
        let arrows_down = ui.input(|input| ARROWS.iter().any(|(key, ..)| input.key_down(*key)));
        let pressing = ui.input(|input| input.pointer.any_pressed());
        if self.work.nudged.is_some() && (!arrows_down || pressing) {
            document.settle();
            self.work.nudged = None;
        }
        if pressing {
            self.work.unnoded = false;
            self.work.unjoined = false;
        }
        if !self.has_the_keys(ui) {
            return;
        }
        let pressed = |modifiers: Modifiers, key: Key| ui.input_mut(|input| input.consume_key(modifiers, key));
        // While a polygon or a star is drawn out, the up and down
        // arrows give it a side, or a point, more or fewer (with Shift
        // held too, which keeps it upright).
        if matches!(self.work.gesture, Gesture::Figuring { .. }) && matches!(tool, Tool::Polygon | Tool::Star) {
            for (key, more) in [(Key::ArrowUp, 1), (Key::ArrowDown, -1)] {
                let times = ui.input_mut(|input| {
                    let held = input.modifiers;
                    input.count_and_consume_key(held, key)
                });
                self.work.more_sides += more * times as i32;
            }
        }
        // (The one with Shift first: without it, it's the other's too.)
        let redo = pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
        let undo = pressed(Modifiers::COMMAND, Key::Z);
        let away = pressed(Modifiers::NONE, Key::Delete) || pressed(Modifiers::NONE, Key::Backspace);
        if self.work.placing.is_some() {
            // While points are placed, the last of them is what's taken back.
            if undo || away {
                self.undo(document);
            }
            if pressed(Modifiers::NONE, Key::Enter) || pressed(Modifiers::NONE, Key::Escape) {
                self.finish_placing(document, thread);
            }
            return;
        }
        if redo {
            self.redo(document);
        } else if undo {
            self.undo(document);
        }
        if tool.picks() {
            self.nudge(ui, document);
        }
        // A join of the satin picked that's picked itself is taken away
        // where it's set by hand, as Delete Join over it does, and the
        // object stays; one found, where the columns meet by themselves,
        // stays too. (Just after a join went, the key pressed again or
        // held takes nothing more, till the pointer's pressed.)
        // While the nodes of what's picked show, the node picked is
        // taken away, while that leaves a line (or, of a shape, a shape),
        // as it is clicked twice, and the object stays, whatever's left
        // of it; with none picked, the object is, as the selection's
        // Delete takes it. (Just after a node went, the same.)
        if away {
            if let Some((id, joins, which)) = self.join_picked(document, tool) {
                if joins[which].1 {
                    let set: Vec<model::Join> = (joins.iter().enumerate())
                        .filter(|(other, (_, by_hand))| *other != which && *by_hand)
                        .map(|(_, (join, _))| *join)
                        .collect();
                    document.change(|design| {
                        joins_set(design, id, &set);
                        Some(())
                    });
                    self.work.join_picked = None;
                    self.work.unjoined = true;
                }
            } else if !self.work.unjoined {
                match self.work.shown.as_ref().map(|shown| shown.picked) {
                    Some(Some(_)) => {
                        self.unnode(document);
                        self.work.unnoded = true;
                    }
                    Some(None) if self.work.unnoded => {}
                    _ => {
                        document.delete_selection();
                    }
                }
            }
        }
        // What's picked made one group, or let out of its groups. (The
        // one with Shift first, as above.)
        if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::G) {
            document.ungroup_picked();
        } else if pressed(Modifiers::COMMAND, Key::G) {
            document.group_picked(words().a_group);
        }
        // Escape takes what was measured off the cloth, and lets go of
        // the join picked, before it lets go of what's picked.
        if self.work.measured.is_some() && pressed(Modifiers::NONE, Key::Escape) {
            self.work.measured = None;
            self.work.gesture = Gesture::None;
            return;
        }
        if self.join_picked(document, tool).is_some() && pressed(Modifiers::NONE, Key::Escape) {
            self.work.join_picked = None;
            return;
        }
        if document.has_picked() && pressed(Modifiers::NONE, Key::Escape) {
            document.select(&[]);
        }
    }

    /// The arrow keys, with the arrow in hand: what's picked moves a
    /// tenth of a millimetre at a press, or a millimetre with Shift
    /// (see [`NUDGE`]), and on while the key's held, as it repeats; all
    /// it moves until the keys are let go is tried out, one change.
    /// With nothing picked, or while something's dragged, they're left
    /// alone.
    fn nudge(&mut self, ui: &Ui, document: &mut Document) {
        // (What was tried out was kept another way: a change of the
        // design's, gone back over. The arrows start from here.)
        if !document.trying() {
            self.work.nudged = None;
        }
        if self.work.gesture != Gesture::None || !document.has_picked() {
            return;
        }
        let (near, far) = NUDGE;
        let mut by = Point::ZERO;
        for (key, x, y) in ARROWS {
            // (The one with Shift first: without it, it's the other's too.)
            let (long, short) = ui.input_mut(|input| {
                (
                    input.count_and_consume_key(Modifiers::SHIFT, key),
                    input.count_and_consume_key(Modifiers::NONE, key),
                )
            });
            by += pt(x, y) * (far * long as f64 + near * short as f64);
        }
        if by == Point::ZERO {
            return;
        }
        let total = self.work.nudged.unwrap_or(Point::ZERO) + by;
        document.try_move_selection(total);
        self.work.nudged = Some(total);
    }

    fn press(&mut self, at: Pos2, tool: Tool, thread: Color, document: &mut Document) {
        self.work.last = at;
        // (A join is picked by the press that holds it, let go of.)
        self.work.join_picked = None;
        // A press among the words being typed puts the caret there;
        // anywhere else on the cloth ends the typing: what's typed is kept.
        if self.work.typing.is_some() {
            let (p, room) = (self.place(at), self.typing_room());
            let among = (self.work.written.as_ref())
                .filter(|written| written.holds(p, room))
                .and_then(|written| text::caret_near(&written.carets, p));
            match (among, &mut self.work.typing) {
                (Some(caret), Some(typing)) => {
                    typing.aim = Some((caret, caret));
                    typing.held = true;
                    typing.presses = typing.presses.saturating_add(1);
                }
                _ => self.commit_typing(document, thread),
            }
            return;
        }
        let p = self.place(at);
        if self.work.dropper {
            // The eyedropper takes the thread in front where it's
            // pressed, and nothing's drawn; on the cloth alone, nothing.
            if let Some(block) = document.plan.block_at(p, self.pick_reach()) {
                self.work.taken = Some((block.color, block.spool.clone()));
            }
            return;
        }
        self.work.lined.clear();
        self.work.gesture = match tool {
            Tool::Select | Tool::Nodes => {
                let gesture = self.press_select(tool, p, at, document);
                // (Of what's picked by the press itself.)
                self.work.lining = match gesture {
                    Gesture::Moving { .. } | Gesture::Shaping { .. } => {
                        LiningUp::of(document, self.ruled.in_force(document))
                    }
                    _ => None,
                };
                gesture
            }
            Tool::Run | Tool::Line | Tool::Satin | Tool::Fill | Tool::Brush => Gesture::Drawing {
                pen: vec![PenPoint::new(p, 1.0)],
            },
            // A shape is drawn out from where the press is taken to be:
            // in line with what it's level or upright with.
            Tool::Rectangle | Tool::Ellipse | Tool::Polygon | Tool::Star | Tool::Eye | Tool::Flower => {
                let marks = Marks::of(document, self.ruled.in_force(document));
                let (from, lines) = match self.unlined() {
                    false => marks.take(p, self.mm(LINED_REACH)),
                    true => (p, Vec::new()),
                };
                self.work.marks = Some(marks);
                self.work.in_line = lines;
                Gesture::Figuring { from, to: from }
            }
            Tool::BlobBrush | Tool::Eraser => Gesture::Painting { line: vec![p] },
            // (With the words of the lettering in hand being typed in the
            // Lettering panel, a press on the cloth is done typing them:
            // it isn't a place for other words.)
            Tool::Type | Tool::TypeOnPath if self.work.lettering.typing => Gesture::None,
            Tool::Border | Tool::Type | Tool::TypeOnPath => Gesture::Pressing,
            Tool::Scissors => Gesture::Aiming,
            Tool::Measure => {
                // From here: what was measured before is gone.
                let from = self.measure_end(p, document);
                self.work.measured = Some(Measure::new(from, from));
                Gesture::Measuring
            }
            Tool::Pen | Tool::Curvature | Tool::SatinColumn => self.press_point(tool, p, at, document),
            // (The eyedropper's press is taken above: it never comes here.)
            Tool::Shapes | Tool::Hand | Tool::Eyedropper => Gesture::None,
            Tool::Repeat => {
                // What's pressed on is what's repeated, where it wasn't
                // picked already, with all it's grouped with.
                let under = document.object_at(p, self.pick_reach());
                if let Some(id) = under.filter(|id| !document.selection().contains(id)) {
                    document.select_whole(&[id]);
                }
                Gesture::Repeating {
                    pressed: at,
                    from: p,
                    to: p,
                    dragged: false,
                    on: under.is_some(),
                }
            }
            // What's picked is turned about its point, or the point is
            // put: which, is known when it's let go.
            Tool::Rotate => match self.turn_pressed(p, document) {
                Some(about) => Gesture::Turning {
                    pressed: at,
                    about,
                    from: p,
                    to: p,
                    dragged: false,
                    stepped: self.work.straight,
                },
                None => Gesture::None,
            },
        };
        self.work.stale = true;
    }

    /// Select, pressed: on a handle of the frame, it's held; on an
    /// object, it's picked (if it wasn't) and what's picked is moved;
    /// so is a picture laid on the cloth to draw over, where no
    /// object's thread is over it; on nothing, nothing's picked any
    /// more and a band is begun.
    ///
    /// An object is picked with all it's grouped with; but with Nodes
    /// in hand it's picked alone, out of its group, since the nodes
    /// that show are one object's (and one of several picked, clicked
    /// without being moved, is the one picked from then on).
    ///
    /// With Shift held, what's picked already stays picked: an object
    /// pressed on, or a picture, is picked along with it, or let go
    /// where it was picked (and then nothing's moved); and on nothing,
    /// the band begun picks what it reaches besides.
    fn press_select(&mut self, tool: Tool, p: Point, at: Pos2, document: &mut Document) -> Gesture {
        // A point of the one object picked that waits for its press is
        // put there, and held on from; or a mark of one is held.
        if let Some(marker) = self.ends.putting
            && document.lone_picked().is_some()
        {
            self.put_point(marker, p, document);
            self.ends.put = true;
            return Gesture::Marking {
                marker,
                pressed: at,
                to: p,
                dragged: true,
            };
        }
        if let Some(marker) = self.marker_at(at, document) {
            return Gesture::Marking {
                marker,
                pressed: at,
                to: p,
                dragged: false,
            };
        }
        // With the nodes of what's picked showing, where the columns of
        // the satin meet: a join's end nearer the pointer than a node
        // (on one, as near, it's the node's), or the join away from them,
        // before the outline's stretches. The join's picked, and the
        // nodes are let go of.
        if tool == Tool::Nodes
            && let Some(((id, joins, which), part)) = self.join_among_nodes(document, tool, at)
        {
            if let Some(shown) = &mut self.work.shown {
                shown.picked = None;
                shown.also.clear();
            }
            return Gesture::Joining {
                id,
                joins,
                which,
                part,
                pressed: at,
                from: p,
                to: p,
                dragged: false,
            };
        }
        // With the nodes of what's picked showing: one of them, a handle
        // of the one picked, or a stretch between two is what's held.
        // (Of a column between two sides, on the side that's pressed.)
        self.take_line_at(at);
        if let Some(hold) = self.hold_at(at) {
            if let Some(shown) = &mut self.work.shown {
                match hold {
                    // With Shift held, a node is picked besides those
                    // that are, the one whose handles show from then
                    // on; and one that's picked is let go.
                    Hold::Node(index) if self.work.straight => {
                        if shown.picked == Some(index) {
                            shown.picked = shown.also.pop();
                        } else if let Some(among) = shown.also.iter().position(|other| *other == index) {
                            shown.also.remove(among);
                        } else {
                            shown.also.extend(shown.picked.replace(index));
                        }
                    }
                    // Without, one of several that are picked is the
                    // one whose handles show, the others staying picked
                    // to go with it where it's dragged (let go where it
                    // was, it's picked alone).
                    Hold::Node(index) if shown.also.contains(&index) => {
                        shown.also.retain(|other| *other != index);
                        shown.also.extend(shown.picked.replace(index));
                    }
                    Hold::Node(index) if shown.picked == Some(index) => {}
                    // Another is the one picked, alone.
                    Hold::Node(index) => {
                        shown.picked = Some(index);
                        shown.also.clear();
                    }
                    Hold::Stretch(..) if !self.work.straight => shown.also.clear(),
                    _ => {}
                }
                self.work.held = Some(shown.nodes.clone());
            }
            return Gesture::Reshaping {
                hold,
                pressed: at,
                from: p,
                to: p,
                dragged: false,
            };
        }
        // A bracket of the lettering picked, on its line, before the
        // frame round it.
        if let Some((bracket, brackets)) = self.bracket_at(at, document)
            && let Some((part, _)) = text::part_along(&brackets.lettering, p)
        {
            return Gesture::Bracketing {
                bracket,
                pressed: at,
                room: brackets.room,
                flip: brackets.flip,
                from: brackets.read(part),
                dragged: false,
            };
        }
        // A handle of the flower picked, where it's nearer than one of
        // the frame's.
        if let Some(held) = self.flower_press(at, p, document, tool) {
            return held;
        }
        // (They show in place of the frame: it has no handles then.)
        if self.work.shown.is_none()
            && let Some(frame) = document.extent()
            && let Some(handle) = self.handle_at(frame, at, !document.keeps_proportions())
        {
            return Gesture::Shaping {
                handle,
                frame,
                from: p,
                to: p,
            };
        }
        // Where the columns of the satin picked meet: an end of a join,
        // to go along the outline, or the join, to go whole.
        if let Some((id, joins)) = self.joins_shown(document, tool)
            && let Some((which, part)) = self.join_at(&joins, at)
        {
            return Gesture::Joining {
                id,
                joins,
                which,
                part,
                pressed: at,
                from: p,
                to: p,
                dragged: false,
            };
        }
        // The handle of the eye picked, where its iris is: it's made to
        // look where it's dragged (before a ball in a corner of one of
        // its parts, which is the eye's to make again).
        if let Some((group, gazed, handle)) = self.gaze_at(at, document, tool) {
            return Gesture::Gazing {
                group,
                gazed: Box::new(gazed),
                grab: handle - p,
                pressed: at,
                to: p,
                dragged: false,
            };
        }
        // A ball in a corner of what's picked: the corners are rounded
        // by it, all of them, of every object that has a ball (with
        // Option held as it's dragged, its own alone).
        let balls = self.corner_balls(document, tool);
        if let Some((of, corner, _)) = (balls.iter())
            .map(|ball| (ball, self.spot(ball.2).distance(at)))
            .filter(|(_, far)| *far <= CORNER_REACH)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(ball, _)| ball)
        {
            let mut whose: Vec<ObjectId> = balls.iter().map(|(id, ..)| *id).collect();
            whose.dedup();
            return Gesture::Cornering {
                corner: *corner,
                of: *of,
                whose,
                pressed: at,
                to: p,
                dragged: false,
            };
        }
        let also = self.work.straight;
        let moving = |picked: bool| match picked {
            true => Gesture::Moving { from: p, to: p },
            false => Gesture::None,
        };
        match document.object_at(p, self.pick_reach()) {
            // (With all it's grouped with: a group is picked whole.)
            Some(id) if also => moving(document.toggle_whole(id)),
            Some(id) => {
                if !document.selection().contains(&id) {
                    // (Nodes are one object's: with Nodes in hand it's
                    // picked alone, out of a group too.)
                    match tool {
                        Tool::Nodes => document.select(&[id]),
                        _ => document.select_whole(&[id]),
                    }
                }
                moving(true)
            }
            None => match document.reference_at(p) {
                Some(id) if also => {
                    document.toggle_reference_picked(id);
                    moving(document.picked_references().contains(&id))
                }
                Some(id) => {
                    if !document.picked_references().contains(&id) {
                        document.pick(&[], &[id]);
                    }
                    moving(true)
                }
                None => {
                    // (With nodes showing, what's picked is let go of
                    // once it's known the band goes round none of them.)
                    let nodes = self.work.shown.is_some();
                    if !also && !nodes {
                        document.select(&[]);
                    }
                    Gesture::Banding {
                        from: p,
                        to: p,
                        also,
                        nodes,
                    }
                }
            },
        }
    }

    /// Whether what's placed, moved or resized goes where it's taken,
    /// lined up with nothing: with Command held, and for a lesson's
    /// teacher, whose steps say where each thing goes.
    fn unlined(&self) -> bool {
        self.work.only_slides || crate::teacher::acting()
    }

    /// The pen, the curvature tool or the satin column, pressed: on a
    /// point placed already, or to place another.
    fn press_point(&mut self, tool: Tool, p: Point, at: Pos2, document: &Document) -> Gesture {
        let reach = self.mm(NEAR_POINT);
        // With nothing being placed, a press on either end of the line
        // picked takes it up again: its points are placed again, that
        // end the last of them, for those placed next to go on from.
        if tool == Tool::Pen
            && self.work.placing.is_none()
            && let Some((id, knots)) = going_on_with(document)
        {
            let (first, last) = (knots[0].at, knots[knots.len() - 1].at);
            let knots = if last.distance(p) <= reach {
                Some(knots)
            } else if first.distance(p) <= reach {
                Some(turned_round(knots))
            } else {
                None
            };
            if let Some(knots) = knots {
                let index = knots.len() - 1;
                self.work.continuing = Some(Going { id, from: knots.len() });
                self.work.placing = Some(Placing::Pen { knots, closed: false });
                return Gesture::Placed {
                    index,
                    pressed: at,
                    dragged: false,
                    made: false,
                    ends: false,
                };
            }
        }
        // (A point is placed where it's taken to be: in line with what
        // it's level or upright with.)
        let taken = self.point_to_place(tool, p, document);
        let at_taken = taken.map_or(p, |(at, _)| at);
        let placing = self.work.placing.get_or_insert_with(|| Placing::with(tool));
        let near = placing.near(p, reach);
        let on = |index: usize, made: bool, ends: bool| Gesture::Placed {
            index,
            pressed: at,
            dragged: false,
            made,
            ends,
        };
        match placing {
            Placing::Pen { knots, closed } => match near {
                // On the first, the line is closed; on the last, it ends there.
                Some(0) if knots.len() >= 2 => {
                    *closed = true;
                    on(0, false, true)
                }
                Some(i) if i + 1 == knots.len() => on(i, false, true),
                _ => {
                    knots.push(Knot {
                        at: at_taken,
                        reaches: None,
                        leaves: None,
                    });
                    on(knots.len() - 1, true, false)
                }
            },
            Placing::Curve { points, .. } => match near {
                Some(i) => on(i, false, false),
                None => {
                    points.push(Anchor {
                        at: at_taken,
                        corner: false,
                    });
                    on(points.len() - 1, true, false)
                }
            },
            Placing::Column { points } => match near {
                Some(i) => on(i, false, false),
                None => {
                    points.push(Anchor {
                        at: at_taken,
                        corner: false,
                    });
                    let n = points.len();
                    let mut index = n - 1;
                    // A pair placed the other way round from the one
                    // before is turned about: the column doesn't cross.
                    if n % 2 == 0 && n >= 4 {
                        let before = [points[n - 4], points[n - 3]];
                        let pair = [points[n - 2], points[n - 1]];
                        let onward = column::onward(&before, pair);
                        if onward != pair {
                            points[n - 2] = onward[0];
                            points[n - 1] = onward[1];
                            index = n - 2;
                        }
                    }
                    on(index, true, false)
                }
            },
        }
    }

    fn drag(&mut self, at: Pos2, tool: Tool) {
        if self.work.gesture == Gesture::None {
            return;
        }
        self.work.last = at;
        let p = self.place(at);
        let apart = self.mm(PAINT_STEP);
        let straight = self.work.straight;
        let unlined = self.unlined();
        let reach = self.mm(LINED_REACH);
        let in_a_row = self.work.set.repeat_way == RepeatWay::Line;
        let on_the_point = self.mm(DRAGGED);
        match &mut self.work.gesture {
            // Copies drawn out: in a row, with Shift held, level,
            // upright or half way between.
            Gesture::Repeating {
                pressed,
                from,
                to,
                dragged,
                ..
            } => {
                if *dragged || at.distance(*pressed) >= DRAGGED {
                    *dragged = true;
                    *to = if straight && in_a_row {
                        p.kept_to_angles(*from, KEPT_ANGLES)
                    } else {
                        p
                    };
                }
            }
            // What's moved is taken into line with the other objects
            // it comes near, unless Command is held.
            Gesture::Moving { from, to } => {
                *to = p;
                self.work.lined.clear();
                if let Some(lining) = self.work.lining.as_ref().filter(|_| !unlined) {
                    let (by, lines) = lining.lined_up(p - *from, reach);
                    *to = *from + by;
                    self.work.lined = lines;
                }
            }
            Gesture::Drawing { pen } => {
                if tool == Tool::Line {
                    // From where it was pressed, straight to where it is:
                    // with Shift held, level, upright or half way between.
                    pen.truncate(1);
                    let to = match pen.first() {
                        Some(first) if straight => p.kept_to_angles(first.at, KEPT_ANGLES),
                        _ => p,
                    };
                    pen.push(PenPoint::new(to, 1.0));
                } else if (pen.last()).is_none_or(|last| {
                    (last.at.x - p.x).abs() >= LEAST_SAMPLE || (last.at.y - p.y).abs() >= LEAST_SAMPLE
                }) {
                    pen.push(PenPoint::new(p, 1.0));
                }
                self.work.stale = true;
            }
            Gesture::Painting { line } => {
                if line.last().is_none_or(|last| last.distance(p) >= apart) {
                    line.push(p);
                }
            }
            // The corner of a shape being drawn out, the same. (Not of
            // a square or a circle, whose corner isn't where the
            // pointer is.)
            Gesture::Figuring { to, .. } => {
                let even = straight && matches!(tool, Tool::Rectangle | Tool::Ellipse | Tool::Eye | Tool::Flower);
                let marks = self.work.marks.as_ref().filter(|_| !unlined && !even);
                let (taken, lines) = match marks {
                    Some(marks) => marks.take(p, reach),
                    None => (p, Vec::new()),
                };
                *to = taken;
                self.work.in_line = lines;
                self.work.stale = true;
            }
            // What's resized by a handle of the frame, the same.
            Gesture::Shaping { handle, from, to, .. } => {
                *to = p;
                self.work.lined.clear();
                if let Some(lining) = self.work.lining.as_ref().filter(|_| !unlined) {
                    let (taken, lines) = lining.shaped(*handle, *from, p, reach);
                    *to = taken;
                    self.work.lined = lines;
                }
            }
            Gesture::Banding { to, .. } => *to = p,
            Gesture::Reshaping {
                pressed, to, dragged, ..
            } => {
                *dragged |= (at - *pressed).length() >= DRAGGED;
                *to = p;
            }
            Gesture::Bracketing { pressed, dragged, .. } => *dragged |= (at - *pressed).length() >= DRAGGED,
            Gesture::Marking {
                pressed, to, dragged, ..
            } => {
                *dragged |= (at - *pressed).length() >= DRAGGED;
                *to = p;
            }
            Gesture::Placed {
                index,
                pressed,
                dragged,
                made,
                ends,
            } => {
                *dragged |= (at - *pressed).length() >= DRAGGED;
                if *dragged
                    && !*ends
                    && let Some(placing) = &mut self.work.placing
                {
                    placing.drag(*index, p, *made, straight);
                    self.work.stale = true;
                }
            }
            Gesture::Cornering {
                pressed, to, dragged, ..
            }
            | Gesture::Joining {
                pressed, to, dragged, ..
            }
            | Gesture::Gazing {
                pressed, to, dragged, ..
            } => {
                *dragged |= (at - *pressed).length() >= DRAGGED;
                *to = p;
            }
            Gesture::Flowering(held) => held.drag(at, p),
            // What's turned about a point goes round it as the pointer
            // does, from where the pointer was when it began to (begun
            // on the point itself, that's where it has first gone to):
            // with Shift held, in eighths of a turn from there.
            Gesture::Turning {
                pressed,
                about,
                from,
                to,
                dragged,
                stepped,
            } => {
                if !*dragged && (at - *pressed).length() >= DRAGGED {
                    *dragged = true;
                    if from.distance(*about) < on_the_point {
                        *from = p;
                    }
                }
                *to = p;
                *stepped = straight;
            }
            Gesture::Aiming | Gesture::Pressing | Gesture::Measuring | Gesture::None => {}
        }
    }

    /// Where an end of a measure at a place is taken to: the point or
    /// the line of the design, or of the hoop, that's near enough it
    /// on the screen; else where it is.
    fn measure_end(&self, p: Point, document: &Document) -> Point {
        (document.design.measure_at(p, self.mm(MEASURE_REACH))).unwrap_or(p)
    }

    /// Takes the measure being made as far as a point of the screen.
    /// With Shift held it's kept level, upright or half way between,
    /// and its end is where that leaves it.
    fn measure_to(&mut self, at: Pos2, document: &Document) {
        let Some(from) = self.work.measured.map(|measure| measure.from) else {
            return;
        };
        let p = self.place(at);
        let to = if self.work.straight {
            p.kept_to_angles(from, KEPT_ANGLES)
        } else {
            self.measure_end(p, document)
        };
        self.work.measured = Some(Measure::new(from, to));
    }

    fn release(&mut self, at: Pos2, tool: Tool, thread: Color, document: &mut Document) {
        let p = self.place(at);
        self.work.stale = true;
        match std::mem::take(&mut self.work.gesture) {
            Gesture::None => {}
            Gesture::Repeating {
                from, to, dragged, on, ..
            } => {
                if dragged {
                    // The copies it was drawn out to, one change: in
                    // one group with what they're of, all picked.
                    let steps = self.repeat_steps(from, to, document);
                    document.repeat_selection(&steps, words().a_group);
                } else if !on {
                    // (A click on nothing lets go of what's picked.)
                    document.select(&[]);
                }
            }
            // (Dragged, a copy is what's turned where Option is held as
            // it's let go.)
            Gesture::Turning {
                about,
                from,
                to,
                dragged,
                stepped,
                ..
            } => {
                let let_go = match dragged {
                    true => LetGo::Dragged {
                        degrees: crate::turn::turned_degrees(about, from, to, stepped),
                        copy: self.work.from_middle,
                    },
                    false => LetGo::Clicked(to),
                };
                self.turn_let_go(about, let_go, document);
            }
            Gesture::Drawing { pen } => {
                self.work.forget_preview();
                if let Some(mut object) = drawn(tool, &pen, thread, &self.work.set) {
                    // Sewn from where the pen went down. (Less than a stitch isn't kept.)
                    object.start = pen.first().map(|first| first.at);
                    let stitches: usize = (sewn_alone(document, object.clone()).iter())
                        .map(|thread| thread.points.len())
                        .sum();
                    if stitches >= 2 {
                        document.add(object);
                        document.select(&[]);
                    }
                }
            }
            // An eye, in the box drawn out; or, clicked, one as large
            // as its bar says, its middle where it was clicked: picked.
            Gesture::Figuring { from, to } if tool == Tool::Eye => {
                self.work.forget_preview();
                self.work.in_line.clear();
                let (even, middle) = (self.work.straight, self.work.from_middle);
                crate::eye_panel::add_eye(document, eye_drawn(from, to, even, middle, &self.work.set));
            }
            // A flower, the same.
            Gesture::Figuring { from, to } if tool == Tool::Flower => {
                self.work.forget_preview();
                self.work.in_line.clear();
                let (even, middle) = (self.work.straight, self.work.from_middle);
                crate::flower_panel::add_flower(document, flower_drawn(from, to, even, middle, &self.work.set));
            }
            Gesture::Figuring { from, to } => {
                self.work.forget_preview();
                self.work.in_line.clear();
                let (even, middle) = (self.work.straight, self.work.from_middle);
                let fill = Stitch::Fill(self.work.set.fill());
                let object =
                    (figure(tool, from, to, even, middle, &self.work.set)).map(|path| Object::new(path, fill, thread));
                // (Less than a stitch isn't kept.)
                if let Some(object) = object {
                    let stitches: usize = (sewn_alone(document, object.clone()).iter())
                        .map(|thread| thread.points.len())
                        .sum();
                    if stitches >= 2 {
                        document.add(object);
                        document.select(&[]);
                    }
                }
            }
            Gesture::Painting { line } => {
                if tool == Tool::BlobBrush {
                    let pen: Vec<PenPoint> = line.iter().map(|at| PenPoint::new(*at, 1.0)).collect();
                    let fill = Stitch::Fill(FillStitch::default());
                    let brush = self.work.set.brush(f64::from(self.scale()));
                    let name = document.name_for(&fill);
                    let painted = document.change(|design| {
                        let had = design.objects.len();
                        let id = design.brush(&pen, &brush, fill, thread)?;
                        // (Named, where it's new and not paint on another.)
                        if design.objects.len() > had {
                            design.object_mut(id)?.name = name;
                        }
                        Some(id)
                    });
                    if painted.is_some() {
                        document.select(&[]);
                    }
                } else {
                    // What's picked is rubbed, or everything, with nothing picked.
                    let eraser = self.work.set.eraser(self.mm(LEAST_LEFT));
                    let only = document.selection().to_vec();
                    if let Some(left) = document.change(|design| design.erase(&line, &eraser, &only))
                        && !only.is_empty()
                    {
                        let picked: Vec<ObjectId> = only.into_iter().chain(left).collect();
                        document.select(&picked);
                    }
                }
            }
            Gesture::Cornering {
                corner,
                of,
                whose,
                to,
                dragged,
                ..
            } => {
                // However far it was dragged, it's one change: of that
                // corner alone, let go with Option (Alt) held. (Clicked
                // and not dragged, nothing's changed.)
                if dragged {
                    let radius = self.radius_by(&corner, to);
                    match self.work.from_middle {
                        true => document.round_one_by_hand(of, corner.at, radius),
                        false => document.round_by_hand(&whose, radius),
                    }
                    document.settle();
                }
            }
            Gesture::Gazing {
                group,
                gazed,
                grab,
                to,
                dragged,
                ..
            } => {
                // However far it was dragged, it's one change. (Clicked
                // and not dragged, nothing's changed.)
                if dragged {
                    let looking = gazed.looking_at(to + grab);
                    document.try_out(|design| {
                        design.set_smart(group, looking);
                    });
                    document.settle();
                }
            }
            gesture @ Gesture::Joining { id, dragged, which, .. } => {
                // However far it was dragged, it's one change; and the
                // one moved is set by hand where it's been taken, with
                // those that were (the others are found again between
                // them). Clicked and not dragged, nothing's changed.
                // Either way it's the join picked, where it's let go.
                let held = match dragged {
                    true => {
                        let joins = self.joins_moved_by(&gesture, document);
                        let moved = by_hand(&joins);
                        document.try_out(|design| joins_set(design, id, &moved));
                        document.settle();
                        joins.get(which).map(|(join, _)| *join)
                    }
                    false => match &gesture {
                        Gesture::Joining { joins, .. } => joins.get(which).map(|(join, _)| *join),
                        _ => None,
                    },
                };
                self.work.join_picked = held.map(|join| (id, join));
            }
            Gesture::Moving { from, to } => {
                if from.distance(to) > LEAST_MOVE {
                    document.transform_selection(Transform::translate(to - from));
                } else if tool == Tool::Nodes
                    && !self.work.straight
                    && let Some(id) = document.object_at(from, self.pick_reach())
                    && document.selection().contains(&id)
                    && document.selection() != [id]
                {
                    // One of several picked (a letter of a group, say),
                    // clicked with Nodes in hand: it alone is picked,
                    // for its nodes to show.
                    document.select(&[id]);
                }
            }
            Gesture::Banding { from, to, also, nodes } => {
                let across = self.spot(to) - self.spot(from);
                let banded = across.x.abs().max(across.y.abs()) >= LEAST_BAND;
                let round = Rect::of(&[from, to]);
                // The nodes it goes round, of those that show: they're
                // picked, in place of those that are or besides them,
                // and the object stays the one picked.
                let within: Vec<usize> = match &self.work.shown {
                    Some(shown) if nodes && banded => (shown.nodes.points.iter().enumerate())
                        .filter(|(_, node)| round.contains(node.at))
                        .map(|(index, _)| index)
                        .collect(),
                    _ => Vec::new(),
                };
                if let (Some(shown), false) = (&mut self.work.shown, within.is_empty()) {
                    let mut all: Vec<usize> = match also {
                        true => shown.picked.into_iter().chain(shown.also.iter().copied()).collect(),
                        false => Vec::new(),
                    };
                    for index in within {
                        if !all.contains(&index) {
                            all.push(index);
                        }
                    }
                    shown.picked = all.first().copied();
                    shown.also = all.split_off(1);
                } else {
                    // (Round none of them, it's as it is with none
                    // showing: what was picked is let go of.)
                    if nodes && !also {
                        document.select(&[]);
                    }
                    if banded {
                        let found = document.objects_within(round);
                        if also {
                            document.select_whole_also(&found);
                        } else {
                            document.select_whole(&found);
                        }
                    }
                }
            }
            Gesture::Shaping {
                handle,
                frame,
                from,
                to,
            } => {
                let by = shaping(handle, frame, from, to);
                if by != Transform::IDENTITY {
                    document.transform_selection(by);
                }
            }
            Gesture::Placed {
                index,
                dragged,
                made,
                ends,
                ..
            } => {
                let Some(placing) = &mut self.work.placing else {
                    return;
                };
                if ends {
                    self.finish_placing(document, thread);
                } else if !dragged && !made {
                    // A click on a point: on the first of a curve, it's
                    // closed there; on any other, it's a corner or not.
                    match placing {
                        Placing::Curve { points, closed } if index == 0 && points.len() >= 3 => {
                            *closed = true;
                            self.finish_placing(document, thread);
                        }
                        _ => placing.turn(index),
                    }
                }
            }
            Gesture::Reshaping {
                hold,
                from,
                to,
                dragged,
                ..
            } => {
                let before = self.work.clicked.take();
                // (With Shift held a click picks, or lets go: it's no
                // half of two that take a node away.)
                let picking = self.work.straight && matches!(hold, Hold::Node(_));
                if dragged {
                    // However far it was dragged, it's one change.
                    self.reshape(hold, from, to, document);
                    document.settle();
                } else if picking {
                } else if let (Hold::Node(index), Some(shown)) = (hold, &mut self.work.shown)
                    && !shown.also.is_empty()
                {
                    // One of several picked, clicked: it alone is.
                    shown.picked = Some(index);
                    shown.also.clear();
                    self.work.clicked = Some((self.work.now, at));
                } else if before
                    .is_some_and(|(when, there)| self.work.now - when <= TWICE.1 && (at - there).length() <= TWICE.0)
                {
                    self.renode(hold, document);
                } else {
                    self.work.clicked = Some((self.work.now, at));
                }
                self.work.held = None;
            }
            Gesture::Measuring => {
                // (Pressed and let go where it was, nothing's measured.)
                self.measure_to(at, document);
                let long = |measure: Measure| (self.spot(measure.to) - self.spot(measure.from)).length();
                if self.work.measured.is_none_or(|measure| long(measure) < DRAGGED) {
                    self.work.measured = None;
                }
            }
            Gesture::Bracketing {
                bracket,
                room,
                flip,
                from,
                dragged,
                ..
            } => {
                if dragged {
                    // However far it was dragged, it's one change.
                    self.bracket_to(bracket, room, flip, from, document);
                    document.settle();
                }
            }
            Gesture::Marking {
                marker, to, dragged, ..
            } => {
                if dragged {
                    // However far it was dragged, it's one change.
                    self.put_point(marker, to, document);
                    document.settle();
                }
            }
            Gesture::Flowering(held) => self.flower_let_go(&held, document),
            Gesture::Aiming => {
                let snip = (document.design).snip_at(p, self.mm(SNIP), document.selection());
                if let Some(snip) = snip
                    && let Some(pieces) = document.change(|design| design.snip(&snip))
                {
                    document.select(&pieces);
                }
            }
            Gesture::Pressing => {
                let under = document.object_at(p, self.pick_reach());
                match (tool, under) {
                    (Tool::Border, Some(id)) => {
                        document.add_border(id);
                    }
                    (Tool::Type | Tool::TypeOnPath, under) if self.work.lettering.picking_path => {
                        // The lettering in hand waited for its path: what's
                        // clicked is it, where it's something that was drawn.
                        // Whatever's clicked, it waits no more.
                        self.work.path_clicked = true;
                        if let Some(line) = under {
                            document.put_lettering_along(line);
                        }
                    }
                    // On lettering, its words are typed again; on a line
                    // that was drawn and left open, new ones along it;
                    // anywhere else, new ones from there.
                    (Tool::Type, under) => {
                        let on = self.open_line_to_type_on(p, document);
                        let under = under.filter(|_| on.is_none());
                        self.begin_typing(p, under, on, document);
                    }
                    (Tool::TypeOnPath, under) => {
                        // On lettering, its words are typed again, as with
                        // the Type tool; on a line that was drawn, new ones
                        // along it. Anywhere else there's nothing to type on.
                        let words = under.filter(|id| {
                            (document.design.object(*id)).is_some_and(|object| object.lettering.is_some())
                        });
                        let on = self.line_to_type_on(p, document);
                        if words.is_some() || on.is_some() {
                            self.begin_typing(p, words, on, document);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// The brackets of the lettering picked, where it's along a line
    /// and they show: with Select in hand (or Nodes, of which lettering
    /// has none), it the one thing picked, in sight and not locked, and
    /// no nodes showing in their place.
    fn brackets(&self, document: &Document) -> Option<Brackets> {
        if !self.work.tool.is_some_and(Tool::picks) || self.work.shown.is_some() || self.work.typing.is_some() {
            return None;
        }
        let object = (document.lettering_picked())
            .filter(|object| document.design.is_sewn(object) && document.picked_references().is_empty())?;
        let lettering = object.lettering.clone()?;
        let Baseline::Along { flip, .. } = lettering.baseline else {
            return None;
        };
        // (What's kept of its room is the panel's too: here it's only read.)
        let mut kept = document.lettering_room;
        let (room, closed) = lettering::room_on(&mut kept, Some(object.id), &lettering)?;
        Some(Brackets {
            lettering,
            room,
            closed,
            flip,
        })
    }

    /// Where a bracket is on the screen: the place on the line it marks,
    /// and from there the way the words read and the way the letters
    /// stand, each 1 long.
    fn bracket_stand(&self, brackets: &Brackets, bracket: Bracket) -> Option<(Pos2, Vec2, Vec2)> {
        let stand = text::stand_along(&brackets.lettering, brackets.read(brackets.at(bracket)))?;
        let at = self.spot(stand.at);
        let way = |v: Point| (self.spot(stand.at + v) - at).normalized();
        Some((at, way(stand.reads), way(stand.up)))
    }

    /// The lines a bracket is drawn with, on the screen: its stem
    /// first, across the line and up on the letters' side; then, of the
    /// one at each end of the room, its two feet into the room.
    fn bracket_lines(&self, brackets: &Brackets, bracket: Bracket) -> Vec<[Pos2; 2]> {
        let Some((at, reads, up)) = self.bracket_stand(brackets, bracket) else {
            return Vec::new();
        };
        let (head, foot) = (at + up * BRACKET.0, at - up * BRACKET.1);
        let into = match bracket {
            Bracket::Start => reads * BRACKET.2,
            Bracket::End => -reads * BRACKET.2,
            Bracket::Middle => return vec![[foot, head]],
        };
        vec![[foot, head], [head, head + into], [foot, foot + into]]
    }

    /// The bracket of the lettering picked that's at a point of the
    /// screen: the nearest of those near enough, the middle one first
    /// where they're as near.
    fn bracket_at(&self, at: Pos2, document: &Document) -> Option<(Bracket, Brackets)> {
        let brackets = self.brackets(document)?;
        let far = |bracket: Bracket| {
            let stem = *self.bracket_lines(&brackets, bracket).first()?;
            let (along, long) = (stem[1] - stem[0], (stem[1] - stem[0]).length_sq());
            let part = if long > 0.0 {
                ((at - stem[0]).dot(along) / long).clamp(0.0, 1.0)
            } else {
                0.0
            };
            Some((at - (stem[0] + along * part)).length())
        };
        let nearest = [Bracket::Middle, Bracket::Start, Bracket::End]
            .into_iter()
            .filter_map(|bracket| Some((bracket, far(bracket)?)))
            .filter(|(_, far)| *far <= NEAR_BRACKET)
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        Some((nearest.0, brackets))
    }

    /// The lettering picked as it is with a bracket of it brought to
    /// where the pointer is: tried out, from its `room` on its line and
    /// its side of it (`flip`) when the bracket was pressed, `from` so
    /// far along it. The one at either end of the room is taken there;
    /// the middle one slides the room along the line and, taken across
    /// it, puts the lettering on its other side (it only slides, with
    /// Command or Ctrl held).
    fn bracket_to(&mut self, bracket: Bracket, room: Room, flip: bool, from: f64, document: &mut Document) {
        let Some(lettering) = (document.lettering_picked())
            .filter(|object| object.id == room.of)
            .and_then(|object| object.lettering.clone())
        else {
            return;
        };
        let Baseline::Along { line, flip: now, .. } = &lettering.baseline else {
            return;
        };
        let closed = line.subpaths.first().is_some_and(|line| line.closed);
        let Some((part, off)) = text::part_along(&lettering, self.place(self.work.last)) else {
            return;
        };
        // (As it read when the bracket was pressed, on the side the
        // letters were then.)
        let to = if flip { 1.0 - part } else { part };
        let off = if *now == flip { off } else { -off };
        let (room, flip) = match bracket {
            Bracket::Start => (room.started(to, closed), flip),
            Bracket::End => (room.ended(to, closed), flip),
            Bracket::Middle => {
                // (Round a closed line, the shorter way there.)
                let by = if closed {
                    (to - from + 0.5).rem_euclid(1.0) - 0.5
                } else {
                    to - from
                };
                let slid = room.slid(by, closed);
                if !self.work.only_slides && off < -self.mm(BRACKET_ACROSS) {
                    (slid.turned(), !flip)
                } else {
                    (slid, flip)
                }
            }
        };
        let onto = lettering::along_start(room.start, room.end, lettering.align, closed, flip);
        document.lettering_room = Some(room);
        document.adjust_picked(|object| {
            lettering::set_again(object, &|lettering| {
                if let Baseline::Along { start, flip: side, .. } = &mut lettering.baseline {
                    (*start, *side) = (onto, flip);
                }
            });
        });
    }

    /// What a click at `p` with the Type on a Path tool types new words
    /// along: something that was drawn whose line is there, and what
    /// the words stand on. None, where lettering is clicked (its words
    /// are typed again), or no line is.
    fn line_to_type_on(&self, p: Point, document: &Document) -> Option<(ObjectId, Baseline)> {
        let reach = self.pick_reach();
        let words = (document.object_at(p, reach))
            .and_then(|id| document.design.object(id))
            .is_some_and(|object| object.lettering.is_some());
        if words { None } else { document.line_at(p, reach) }
    }

    /// What a click at `p` with the Type tool types new words along: a
    /// line that was drawn and left open, as Type on a Path takes one.
    /// None, of a shape that's closed (the words are put where it's
    /// clicked, over it), of lettering, or where no line is.
    fn open_line_to_type_on(&self, p: Point, document: &Document) -> Option<(ObjectId, Baseline)> {
        self.line_to_type_on(p, document).filter(|(_, baseline)| {
            line_of(baseline).is_some_and(|line| line.subpaths.first().is_some_and(|line| !line.closed))
        })
    }

    /// Begins the typing of words where the cloth was clicked, at `p`:
    /// those of the lettering `under` there, again; or new ones, along
    /// the line of `on` where one was clicked for them, else from `p`.
    fn begin_typing(
        &mut self,
        p: Point,
        under: Option<ObjectId>,
        on: Option<(ObjectId, Baseline)>,
        document: &mut Document,
    ) {
        let words = under.and_then(|id| {
            let lettering = document.design.object(id)?.lettering.as_ref()?;
            Some((id, lettering.text.clone()))
        });
        match &words {
            Some((id, _)) => document.select(&[*id]),
            // (New words: the Lettering panel has how the next are set
            // in hand, not what was picked.)
            None => document.select(&[]),
        }
        // (The caret's where it was clicked among them.)
        let aim = words.as_ref().and_then(|(id, _)| {
            let lettering = document.design.object(*id)?.lettering.as_ref()?;
            text::caret_near(&text::carets(lettering, document::fonts()).ok()?, p)
        });
        // (New ones begin as the words typed for them in the panel,
        // where some were.)
        let begun = self.next().map(|next| next.begun().to_string());
        let text = match &words {
            Some((_, text)) => text.clone(),
            None => begun.unwrap_or_default(),
        };
        let end = text.chars().count();
        // (After the last of the ones they begin as.)
        let aim = aim.or((end > 0).then_some(end)).map(|at| (at, at));
        // (Along a line that was drawn they're one line: new ones typed
        // along it, and a lettering's own that's on one.)
        let along = match &words {
            Some((id, _)) => (document.design.object(*id))
                .and_then(|object| object.lettering.as_ref())
                .is_some_and(|lettering| matches!(lettering.baseline, Baseline::Along { .. })),
            None => on.is_some(),
        };
        self.work.stale = true;
        self.work.typing = Some(Typing {
            at: p,
            on: on.filter(|_| words.is_none()),
            editing: words.map(|(id, _)| id),
            text,
            lines: !along,
            fresh: true,
            caret: (end, end),
            aim,
            presses: 0,
            held: false,
            stirred: self.work.now,
        });
    }

    /// Told what the Lettering panel has to say to the cloth: how the
    /// next words typed here are set (what's being typed is shown so),
    /// whether the lettering in hand waits for a path, and whether its
    /// words are being typed there.
    pub(crate) fn set_lettering(&mut self, said: OnCloth) {
        if said != self.work.lettering {
            self.work.stale |= said.next != self.work.lettering.next;
            self.work.lettering = said;
        }
    }

    /// Told which petal the Stitch panel sets by itself, of the flower
    /// picked: it's outlined (since 0.4.0).
    pub(crate) fn set_petal(&mut self, petal: Option<(GroupId, String)>) {
        self.work.petal = petal;
    }

    /// The thread the eyedropper took since this was last asked: its
    /// color, and the spool the design says it is.
    pub(crate) fn thread_taken(&mut self) -> Option<(Color, Option<model::Spool>)> {
        self.work.taken.take()
    }

    /// Whether something was clicked for the lettering that waited for
    /// a path, since this was last asked.
    pub(crate) fn path_clicked(&mut self) -> bool {
        std::mem::take(&mut self.work.path_clicked)
    }

    /// How the next words typed onto the cloth are set: as the
    /// Lettering panel says, or as they're set to begin with. None, with
    /// no font to set them in.
    fn next(&self) -> Option<Next> {
        self.work.lettering.next.clone().or_else(Next::usual)
    }

    /// Turns the fill angle tool on or off: the arrow then sets which
    /// way the rows of the fill picked run, on the cloth (see
    /// [`crate::rows`]). What it was in the middle of is let go.
    pub(crate) fn set_aiming(&mut self, on: bool) {
        if on != self.rows.on {
            self.work.gesture = Gesture::None;
            self.work.held = None;
            self.rows = crate::rows::Rows::turned(on);
        }
    }

    /// Turns a Flow Run's guide editing on or off: the arrow then
    /// draws the lines its strokes follow, or puts the point they go
    /// from, on the cloth (see [`crate::guides`]). What it was in the
    /// middle of is let go.
    pub(crate) fn set_guiding(&mut self, on: bool) {
        if on != self.guides.on {
            self.work.gesture = Gesture::None;
            self.work.held = None;
            self.guides = crate::guides::Guides::turned(on);
        }
    }

    /// Whether a Flow Run's guide editing has the cloth: it's on, with
    /// the arrow in hand.
    fn guiding(&self, tool: Tool) -> bool {
        self.guides.on && tool == Tool::Select
    }

    /// What the arrow was in the middle of is let go: something else
    /// has the cloth.
    pub(crate) fn let_go(&mut self) {
        self.work.gesture = Gesture::None;
        self.work.held = None;
    }

    /// Whether the fill angle tool has the cloth: it's on, with the
    /// arrow in hand.
    fn aiming_rows(&self, tool: Tool) -> bool {
        self.rows.on && tool == Tool::Select
    }

    /// Nothing's held by the pointer on the cloth, and no words are
    /// being typed there.
    pub(crate) fn is_idle(&self) -> bool {
        self.work.gesture == Gesture::None && self.work.typing.is_none()
    }

    /// Whether the tool in hand is in the middle of nothing at all:
    /// nothing held, no words being typed, no line begun, and nothing
    /// the cloth's next press is waited for (a path for lettering, a
    /// point of the object picked, a fill's rows, a flow's guides, the
    /// order of an object's parts), and no object's stitches showing
    /// to be set by hand.
    pub(crate) fn at_rest(&self, tool: Tool) -> bool {
        self.is_idle()
            && (self.work.placing.as_ref()).is_none_or(|placing| placing.places().is_empty())
            && !self.work.lettering.picking_path
            && !self.work.lettering.typing
            && self.ends.putting.is_none()
            && !self.aiming_rows(tool)
            && !self.guiding(tool)
            && !(self.ordering() && tool == Tool::Select)
            && self.sets_stitches().is_none()
    }

    /// A press of the arrow at a place of the screen would take nothing
    /// of the design: no object or picture, no handle of the frame
    /// round what's picked, no node, bracket or mark of it; and the
    /// arrow has no other job just now (the fill angle, a flow's
    /// guides, Set Order, a point to put).
    pub(crate) fn on_bare_cloth(&self, at: Pos2, document: &Document) -> bool {
        if self.rows.on || self.guiding(Tool::Select) || self.ordering() || self.ends.putting.is_some() {
            return false;
        }
        if self.sets_stitches().is_some() {
            return false;
        }
        if self.marker_at(at, document).is_some()
            || self.hold_at(at).is_some()
            || self.other_line_at(at).is_some()
            || self.bracket_at(at, document).is_some()
        {
            return false;
        }
        let handle = (document.extent())
            .filter(|_| self.work.shown.is_none())
            .and_then(|frame| self.handle_at(frame, at, !document.keeps_proportions()));
        let p = self.place(at);
        handle.is_none() && document.object_at(p, self.pick_reach()).is_none() && document.reference_at(p).is_none()
    }

    /// The lines that say what's being moved, or resized, is in line
    /// with, while it's held: each from one end to the other, mm.
    pub(crate) fn lined_up(&self) -> Vec<(Point, Point)> {
        match self.work.gesture {
            Gesture::Moving { .. } | Gesture::Shaping { .. } => self.work.lined.clone(),
            _ => Vec::new(),
        }
    }

    /// The lines that say what the pointer with a shape tool in hand is
    /// in line with, before it draws and while it does: each from a
    /// point of another object to where the pointer is taken to be.
    pub(crate) fn in_line(&self) -> Vec<(Point, Point)> {
        self.work.in_line.clone()
    }

    /// Where the scissors in hand show they'd cut: the object, the
    /// point, and of a satin column between two sides the line across
    /// it, from one side to the other.
    pub(crate) fn scissors_shown(&self) -> Option<(ObjectId, Point, Option<[Point; 2]>)> {
        (self.work.aim.as_ref()).map(|snip| (snip.object, snip.at, snip.across.map(|across| across.ends)))
    }

    /// What a press where the pointer is would add to the points the
    /// Pen, Curvature or Satin Column is placing, as it's shown before
    /// the press.
    pub(crate) fn onward(&self) -> Option<Path> {
        self.work.onward.clone()
    }

    /// Where a press of the Pen, Curvature or Satin Column at a place
    /// would put a new point, and the lines that say what the point is
    /// in line with there, each from a point of another object to it.
    /// With Shift held the pen's is kept to the angles from the point
    /// before, and taken nowhere else (Shift keeps nothing to the angles
    /// with the other two); with Command held it's where it's pressed.
    /// None, where the press places no point: the pen's on the first
    /// point of the line being placed, which closes it, on its last,
    /// which ends it, or on an end of the line picked, which takes that
    /// up again; the others' on any point placed, which the press makes
    /// a corner or smooth again, moves, or closes the line on.
    fn point_to_place(&self, tool: Tool, p: Point, document: &Document) -> Option<(Point, Vec<(Point, Point)>)> {
        let reach = self.mm(NEAR_POINT);
        match &self.work.placing {
            None => {
                if tool == Tool::Pen
                    && let Some((_, knots)) = going_on_with(document)
                    && [knots[0].at, knots[knots.len() - 1].at]
                        .iter()
                        .any(|end| end.distance(p) <= reach)
                {
                    return None;
                }
            }
            Some(placing @ Placing::Pen { knots, closed: false }) => {
                match placing.near(p, reach) {
                    Some(0) if knots.len() >= 2 => return None,
                    Some(i) if i + 1 == knots.len() => return None,
                    _ => {}
                }
                if let Some(before) = knots.last().filter(|_| self.work.straight) {
                    return Some((p.kept_to_angles(before.at, KEPT_ANGLES), Vec::new()));
                }
            }
            Some(placing @ (Placing::Curve { closed: false, .. } | Placing::Column { .. })) => {
                if placing.near(p, reach).is_some() {
                    return None;
                }
            }
            Some(_) => return None,
        }
        if self.unlined() {
            return Some((p, Vec::new()));
        }
        let marks = Marks::of(document, self.ruled.in_force(document));
        Some(marks.take(p, self.mm(LINED_REACH)))
    }

    /// What a press of the Pen, Curvature or Satin Column at a place
    /// would do, where it would do other than place a point, as
    /// [`Canvas::press_point`] and letting go have it. The pen's: on the
    /// first point of the line being placed, of two or more, it closes
    /// the line; on its last (a point alone too), it ends it; with
    /// nothing being placed, on an end of the line picked, it takes that
    /// up again. Curvature's on its first point, of three or more, closes
    /// the line; its click on any other point placed, and a column's on
    /// any, makes it a corner, or smooth again where it's one (dragged,
    /// it's moved). None where the press places a point: the pen's on a
    /// point between, which places another there.
    fn press_mark(&self, tool: Tool, p: Point, document: &Document) -> Option<PenMark> {
        let reach = self.mm(NEAR_POINT);
        let Some(placing) = &self.work.placing else {
            let (_, knots) = going_on_with(document).filter(|_| tool == Tool::Pen)?;
            let ends = [knots[0].at, knots[knots.len() - 1].at];
            return ends.iter().any(|end| end.distance(p) <= reach).then_some(PenMark::GoOn);
        };
        let near = placing.near(p, reach)?;
        match placing {
            Placing::Pen { knots, closed: false } => match near {
                0 if knots.len() >= 2 => Some(PenMark::Close),
                i if i + 1 == knots.len() => Some(PenMark::End),
                _ => None,
            },
            Placing::Curve { points, closed: false } if near == 0 && points.len() >= 3 => Some(PenMark::Close),
            Placing::Curve { points, closed: false } | Placing::Column { points } => {
                points.get(near).map(|point| turned(point.corner))
            }
            _ => None,
        }
    }

    /// What letting go would do, held down on a point placed: the pen's
    /// first, closing the line, and its last, ending it, however far it's
    /// dragged; Curvature's first, of three or more, closing the line,
    /// and its other points and a column's, made a corner or smooth, till
    /// it's dragged and the point's moved instead. None anywhere else,
    /// and once a line picked is taken up again, the press having done
    /// that.
    fn held_mark(&self) -> Option<PenMark> {
        let Gesture::Placed {
            index,
            dragged,
            made: false,
            ends,
            ..
        } = self.work.gesture
        else {
            return None;
        };
        match self.work.placing.as_ref()? {
            Placing::Pen { closed, .. } if ends => Some(if *closed { PenMark::Close } else { PenMark::End }),
            Placing::Pen { .. } => None,
            _ if dragged => None,
            Placing::Curve { points, .. } if index == 0 && points.len() >= 3 => Some(PenMark::Close),
            Placing::Curve { points, .. } | Placing::Column { points } => {
                points.get(index).map(|point| turned(point.corner))
            }
        }
    }

    /// What a press at a place would add to the points being placed, as
    /// it would be (`taken`: the point the press would place, where it
    /// places one). The pen's: the stretch from the point placed last to
    /// that point, or to the first point, where the press would close
    /// the line; a curve where the point it's from, or the first, has a
    /// handle. Curvature's: the curve as it would be with that point, or
    /// closed (see [`curve_to_come`] and [`curve_closing`]). A column's:
    /// see [`column_to_come`]. None where the press adds nothing: on the
    /// pen's point placed last, which ends the line, and on any point
    /// of the others'.
    fn stretch_to_come(&self, p: Point, taken: Option<Point>) -> Option<Path> {
        let placing = self.work.placing.as_ref()?;
        let near = placing.near(p, self.mm(NEAR_POINT));
        let line = match placing {
            Placing::Pen { knots, closed: false } => {
                let last = knots.last()?;
                let next = match (taken, near) {
                    (Some(at), _) => Knot {
                        at,
                        reaches: None,
                        leaves: None,
                    },
                    (None, Some(0)) if knots.len() >= 2 => knots[0],
                    (None, _) => return None,
                };
                Subpath {
                    start: last.at,
                    segments: vec![last.to(&next)],
                    closed: false,
                }
            }
            Placing::Curve { points, closed: false } => match (taken, near) {
                (Some(at), _) => curve_to_come(points, Anchor { at, corner: false })?,
                (None, Some(0)) if points.len() >= 3 => curve_closing(points)?,
                (None, _) => return None,
            },
            Placing::Column { points } => {
                return column_to_come(
                    points,
                    Anchor {
                        at: taken?,
                        corner: false,
                    },
                );
            }
            _ => return None,
        };
        Some(Path { subpaths: vec![line] })
    }

    /// Whether the pointer is drawn as a pen: with the Pen, Curvature or
    /// Satin Column in hand, over the cloth.
    pub(crate) fn pen_pointer(&self) -> bool {
        self.work.nib.is_some()
    }

    /// The tool whose own figure is by the pen the pointer is drawn as:
    /// Curvature or Satin Column, while it's in hand and the pointer's
    /// over the cloth. None with the Pen, whose pen is alone, where a
    /// mark is in the figure's place, or where the pointer's no pen.
    pub(crate) fn pen_figure(&self, tool: Tool) -> Option<Tool> {
        let shown = self.work.mark.is_none();
        self.work.nib.and(tool.pen_figure()).filter(|_| shown).map(|_| tool)
    }

    /// The mark by the pen the pointer is drawn as, in the place of the
    /// tool's figure, that says what a press would do there where it
    /// would place no point (see [`Canvas::press_mark`]); held down on a
    /// point, what letting go would do. None where the pointer's no pen.
    pub(crate) fn pen_mark(&self) -> Option<PenMark> {
        self.work.nib.and(self.work.mark)
    }

    /// The shape tool whose figure is shown beside the pointer, while
    /// one's in hand and the pointer's over the cloth.
    pub(crate) fn pointer_figure(&self, tool: Tool) -> Option<Tool> {
        self.work.pointing.map(|_| tool).filter(|tool| tool.shapes())
    }

    /// How many more sides, or points, the arrows asked for while a
    /// polygon or a star was drawn out, since this was last asked.
    pub(crate) fn more_sides(&mut self) -> i32 {
        std::mem::take(&mut self.work.more_sides)
    }

    /// Whether nodes show: Nodes is in hand, and the one object picked
    /// has the points of its outline to reshape it by.
    pub(crate) fn shows_nodes(&self) -> bool {
        self.work.shown.is_some()
    }

    /// The node picked is one the outline goes smoothly through: there's
    /// it to split.
    /// The nodes picked of those that show: the one whose handles show
    /// first, then the others.
    pub(crate) fn nodes_picked(&self) -> Vec<usize> {
        (self.work.shown.as_ref()).map_or_else(Vec::new, |shown| {
            shown.picked.into_iter().chain(shown.also.iter().copied()).collect()
        })
    }

    /// The corners Round Corners in the Nodes tool's bar takes off:
    /// where those of the nodes picked that are corners of the outline
    /// are; none, with no node picked, and it takes every corner off.
    /// None, where nodes are picked and none of them is a corner: it has
    /// nothing to take off.
    pub(crate) fn corners_picked(&self, document: &Document) -> Option<Vec<Point>> {
        let picked = self.nodes_picked();
        let Some(shown) = self.work.shown.as_ref().filter(|_| !picked.is_empty()) else {
            return Some(Vec::new());
        };
        let corners = document.design.object(shown.object)?.path.corner_points();
        let at: Vec<Point> = (picked.iter())
            .filter_map(|&index| shown.nodes.points.get(index))
            .map(|node| node.at)
            .filter(|at| corners.iter().any(|corner| corner.distance(*at) < 1e-6))
            .collect();
        (!at.is_empty()).then_some(at)
    }

    pub(crate) fn can_split_node(&self) -> bool {
        (self.work.shown.as_ref())
            .and_then(|shown| shown.nodes.points.get(shown.picked?))
            .is_some_and(|node| node.is_smooth())
    }

    /// Splits the node picked: a corner from now on, its handles where
    /// they are but each going its own way.
    pub(crate) fn split_node(&mut self) {
        if !self.can_split_node() {
            return;
        }
        if let Some(shown) = &mut self.work.shown
            && let Some(picked) = shown.picked
        {
            shown.nodes = shown.nodes.split(picked);
        }
    }

    /// Takes the nodes that are to show: with Nodes in hand, those of
    /// the one object picked, where it has a line of
    /// points to move and is neither locked nor hidden. They're the ones
    /// there were while its outline is as it was. (A picture to draw
    /// over has no outline: with one picked, there are none.)
    fn take_nodes(&mut self, tool: Tool, document: &Document) {
        let design = &document.design;
        let of = match document.selection() {
            [only] if tool == Tool::Nodes && document.picked_references().is_empty() => design.object(*only),
            _ => None,
        };
        // (Of a column between two sides, the side they were of.)
        let outline = of
            .filter(|object| design.is_sewn(object) && !design.is_locked(object))
            .and_then(|object| {
                let was = (self.work.shown.as_ref()).filter(|shown| shown.object == object.id);
                let line = was
                    .map_or(0, |shown| shown.line)
                    .min(object.node_lines().saturating_sub(1));
                Some((object, line, object.path.subpaths.get(line)?))
            });
        let Some((object, line, outline)) = outline else {
            self.work.shown = None;
            return;
        };
        let lines = object.node_lines();
        let as_it_was = |shown: &Shown| {
            shown.object == object.id
                && shown.line == line
                && shown.outline == *outline
                && shown.others.len() + 1 == lines
                && (shown.others.iter()).all(|(line, was, _)| object.path.subpaths.get(*line) == Some(was))
        };
        if self.work.shown.as_ref().is_some_and(as_it_was) {
            return;
        }
        let was = self.work.shown.take().filter(|was| was.object == object.id);
        self.work.shown = object.nodes_of(line).map(|mut nodes| {
            // Another object's nodes, or more or fewer of them: none is
            // picked. As many, they're the ones there were, moved: the
            // one picked still is, and one that was split still is.
            let same = was.filter(|was| was.line == line && was.nodes.points.len() == nodes.points.len());
            if let Some(was) = &same {
                for (node, before) in nodes.points.iter_mut().zip(&was.nodes.points) {
                    node.split = before.split;
                }
            }
            let (picked, also) = same.map_or((None, Vec::new()), |was| (was.picked, was.also));
            let others = (0..lines)
                .filter(|other| *other != line)
                .filter_map(|other| Some((other, object.path.subpaths.get(other)?.clone(), object.nodes_of(other)?)))
                .collect();
            Shown {
                object: object.id,
                line,
                outline: outline.clone(),
                nodes,
                picked,
                also,
                others,
            }
        });
    }

    /// Which of the other lines whose nodes show (a column's other
    /// side) a point of the screen is on: at one of its nodes, or on
    /// the line between two. Its place among them.
    fn other_line_at(&self, at: Pos2) -> Option<usize> {
        let shown = self.work.shown.as_ref()?;
        let far = |place: Point| (self.spot(place) - at).length();
        (shown.others.iter().enumerate())
            .filter_map(|(place, (_, _, nodes))| {
                let node = (nodes.points.iter().map(|node| far(node.at)))
                    .min_by(|a, b| a.total_cmp(b))
                    .filter(|far| *far <= NEAR_POINT);
                let stretch = || {
                    let (_, _, away) = nodes.nearest(self.place(at))?;
                    (away <= self.mm(GRAB)).then_some(NEAR_POINT + 1.0)
                };
                Some((place, node.or_else(stretch)?))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(place, _)| place)
    }

    /// Where the pointer is pressed on another of the lines whose nodes
    /// show, and on nothing of the one that's being reshaped, that
    /// line is the one reshaped from then on: none of its nodes picked.
    fn take_line_at(&mut self, at: Pos2) {
        if self.hold_at(at).is_some() {
            return;
        }
        let Some(place) = self.other_line_at(at) else {
            return;
        };
        if let Some(shown) = &mut self.work.shown {
            let (line, outline, nodes) = shown.others.remove(place);
            let was = (
                std::mem::replace(&mut shown.line, line),
                std::mem::replace(&mut shown.outline, outline),
                std::mem::replace(&mut shown.nodes, nodes),
            );
            shown.others.insert(place, was);
            shown.picked = None;
            shown.also.clear();
        }
    }

    /// The nodes that show are these, of the outline as it is now.
    fn keep_nodes(&mut self, document: &Document, nodes: Nodes, picked: Option<usize>) {
        let Some(shown) = &mut self.work.shown else {
            return;
        };
        let outline = (document.design.object(shown.object)).and_then(|object| object.path.subpaths.get(shown.line));
        if let Some(outline) = outline {
            // (More or fewer of them: the others picked were other
            // nodes.)
            if shown.nodes.points.len() != nodes.points.len() {
                shown.also.clear();
            }
            shown.outline = outline.clone();
            shown.nodes = nodes;
            shown.picked = picked;
        }
    }

    /// What a point of the screen is on of the outline whose nodes show:
    /// a handle of the node picked, a node, or a stretch between two.
    fn hold_at(&self, at: Pos2) -> Option<Hold> {
        let shown = self.work.shown.as_ref()?;
        let far = |place: Point| (self.spot(place) - at).length();
        // The handles first: they're small, and over the rest.
        if let Some(picked) = shown.picked {
            let nearest = [false, true]
                .into_iter()
                .filter_map(|out| Some((out, far(shown.nodes.handle(picked, out)?))))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((out, _)) = nearest.filter(|(_, far)| *far <= NEAR_HANDLE) {
                return Some(Hold::Handle(picked, out));
            }
        }
        let nearest = (shown.nodes.points.iter().enumerate())
            .map(|(index, node)| (index, far(node.at)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((index, _)) = nearest.filter(|(_, far)| *far <= NEAR_POINT) {
            return Some(Hold::Node(index));
        }
        let (after, along, away) = shown.nodes.nearest(self.place(at))?;
        (away <= self.mm(GRAB)).then_some(Hold::Stretch(after, along))
    }

    /// The outline whose nodes show, with what's held of it taken as far
    /// as the pointer has gone since it was pressed: a node moves, its
    /// handles with it; a handle turns the outline through its node; a
    /// stretch bends, a straight one into a curve. Tried out in the
    /// design, to be seen: one change, once it's let go.
    fn reshape(&mut self, hold: Hold, from: Point, to: Point, document: &mut Document) {
        let (Some(shown), Some(held)) = (&self.work.shown, &self.work.held) else {
            return;
        };
        let by = to - from;
        let nodes = match hold {
            // (With the others that are picked, where it's one of
            // several: they all go as far.)
            Hold::Node(index) => (held.points.get(index)).map(|_| {
                let with = shown.picked.into_iter().chain(shown.also.iter().copied());
                let mut going: Vec<usize> = with.filter(|other| *other < held.points.len()).collect();
                if !going.contains(&index) {
                    going = vec![index];
                }
                going.iter().fold(held.clone(), |nodes, &node| {
                    nodes.moved(node, held.points[node].at + by)
                })
            }),
            Hold::Handle(index, out) => (held.handle(index, out)).map(|was| held.with_handle(index, out, was + by)),
            Hold::Stretch(after, along) => (held.place(after, along)).map(|was| held.bent(after, along, was + by)),
        };
        let Some(nodes) = nodes else {
            return;
        };
        let (id, line, picked) = (shown.object, shown.line, shown.picked);
        document.try_out(|design| {
            if let Some(object) = design.object_mut(id) {
                object.set_nodes_of(line, &nodes);
            }
        });
        self.keep_nodes(document, nodes, picked);
    }

    /// A node clicked twice is taken away, while that leaves a line (or,
    /// of a shape, a shape); a place on the outline clicked twice gets
    /// one, picked, with its handles to bend the outline by. One change.
    fn renode(&mut self, hold: Hold, document: &mut Document) {
        let Some(shown) = &self.work.shown else {
            return;
        };
        let (nodes, picked) = match hold {
            Hold::Node(index) => (shown.nodes.without(index), None),
            Hold::Stretch(after, along) => (shown.nodes.inserted(after, along), Some(after + 1)),
            Hold::Handle(..) => return,
        };
        let Some(nodes) = nodes else {
            return;
        };
        let (id, line) = (shown.object, shown.line);
        if (document.change(|design| design.object_mut(id)?.set_nodes_of(line, &nodes).then_some(()))).is_some() {
            self.keep_nodes(document, nodes, picked);
        }
    }

    /// Delete, with nodes picked: they're all taken away in one change,
    /// as many of them as leave a line (or, of a shape, a shape), from
    /// the last along the outline back; none is picked after.
    fn unnode(&mut self, document: &mut Document) {
        let Some(shown) = &self.work.shown else {
            return;
        };
        let mut going: Vec<usize> = shown.picked.into_iter().chain(shown.also.iter().copied()).collect();
        going.sort_unstable_by(|one, other| other.cmp(one));
        going.dedup();
        let mut nodes = shown.nodes.clone();
        for index in going {
            match nodes.without(index) {
                Some(fewer) => nodes = fewer,
                None => break,
            }
        }
        if nodes.points.len() == shown.nodes.points.len() {
            return;
        }
        let (id, line) = (shown.object, shown.line);
        if (document.change(|design| design.object_mut(id)?.set_nodes_of(line, &nodes).then_some(()))).is_some() {
            self.keep_nodes(document, nodes, None);
        }
    }

    /// Works the preview out again, of what's being made now.
    fn refresh(&mut self, tool: Tool, thread: Color, document: &Document) {
        let next = (self.work.typing.as_ref()).and_then(|_| self.next());
        let object = match (&self.work.gesture, &self.work.placing, &self.work.typing) {
            (Gesture::Drawing { pen }, _, _) => drawn(tool, pen, thread, &self.work.set),
            (Gesture::Figuring { .. }, _, _) if matches!(tool, Tool::Eye | Tool::Flower) => None,
            (Gesture::Figuring { from, to }, _, _) => {
                let (even, middle) = (self.work.straight, self.work.from_middle);
                (figure(tool, *from, *to, even, middle, &self.work.set))
                    .map(|path| Object::new(path, Stitch::Fill(self.work.set.fill()), thread))
            }
            (_, Some(placing), _) => {
                let made = placing.object(thread, &self.work.set);
                let was = (self.work.continuing).and_then(|going| document.design.object(going.id));
                match (made, was) {
                    (Some(made), Some(was)) => Some(gone_on(was, &made, &document.design)),
                    (made, _) => made,
                }
            }
            (_, _, Some(typing)) => (next.as_ref()).and_then(|next| typing.object(document, thread, next)),
            _ => None,
        };
        let mut objects: Vec<Object> = object.into_iter().collect();
        // (An eye or a flower drawn out is shown as it's made: all its
        // parts.)
        if let Gesture::Figuring { from, to } = self.work.gesture {
            let (even, middle) = (self.work.straight, self.work.from_middle);
            if tool == Tool::Eye {
                let eye = eye_drawn(from, to, even, middle, &self.work.set);
                objects = eye.made().parts.into_iter().map(|(_, object)| object).collect();
            } else if tool == Tool::Flower {
                let flower = flower_drawn(from, to, even, middle, &self.work.set);
                objects = flower.made().parts.into_iter().map(|(_, object)| object).collect();
            }
        }
        self.work.sketch = objects.iter().map(document::flat).collect();
        self.work.preview = sewn_together(document, objects);
        let lettering = (self.work.typing.as_ref())
            .zip(next.as_ref())
            .and_then(|(typing, next)| typing.lettering(document, next));
        if self.work.typing.is_some() {
            // (The line the words being typed are on, where it lies.)
            self.work.lit = (lettering.as_ref())
                .and_then(|lettering| Some(line_of(&lettering.baseline)?.transformed(lettering.placement)));
        }
        self.work.written = lettering.and_then(|lettering| Written::of(&lettering));
        self.work.stale = false;
    }

    /// The room between words being typed and the box round them, mm.
    fn typing_room(&self) -> (f64, f64) {
        (self.mm(TYPING_ROOM.0), self.mm(TYPING_ROOM.1))
    }

    /// The box round the words being typed, as it's drawn: its corners
    /// on the cloth, from over where the first line starts round the
    /// way a clock's hands go; and where the caret stands among them,
    /// from its foot to its head. None while none are typed.
    pub(crate) fn typed_in(&self) -> Option<([Point; 4], [Point; 2])> {
        let (typing, written) = (self.work.typing.as_ref()?, self.work.written.as_ref()?);
        let stands = written.caret(typing.caret.0)?;
        Some((written.corners(self.typing_room()), [stands.foot, stands.head]))
    }

    /// Ends the placing of points: what they make is in the design,
    /// picked; or, gone on with, the line taken up again is longer, one
    /// change. Too few of them make nothing.
    fn finish_placing(&mut self, document: &mut Document, thread: Color) {
        let going = self.work.continuing.take();
        let Some(placing) = self.work.placing.take() else {
            return;
        };
        self.work.gesture = Gesture::None;
        self.work.forget_preview();
        let Some(made) = placing.object(thread, &self.work.set) else {
            return;
        };
        match going.filter(|going| document.design.object(going.id).is_some()) {
            Some(Going { id, .. }) => {
                document.change(|design| {
                    let now = gone_on(design.object(id)?, &made, design);
                    let object = design.object_mut(id)?;
                    (*object != now).then(|| *object = now)
                });
                document.select(&[id]);
            }
            None => {
                let id = document.add(made);
                document.select(&[id]);
            }
        }
    }

    /// Ends the typing: the words are in the design, picked. None typed
    /// add nothing, and leave lettering's words as they were.
    fn commit_typing(&mut self, document: &mut Document, thread: Color) {
        let Some(typing) = self.work.typing.take() else {
            return;
        };
        self.work.forget_preview();
        match typing.editing {
            Some(id) => {
                document.change(|design| {
                    let object = design.object_mut(id)?;
                    let same = object.lettering.as_ref()?.text == typing.text.trim();
                    (!same && reworded(object, &typing.text)).then_some(())
                });
                document.select(&[id]);
            }
            None => {
                let words = typing.text.trim();
                let object = (self.next()).and_then(|next| match &typing.on {
                    Some(_) if words.is_empty() => None,
                    Some((_, baseline)) => next.object(next.set_along(words, baseline), thread),
                    None => lettered(words, typing.at, thread, &next),
                });
                match (object, &typing.on) {
                    // (Typed along something that was drawn: it's theirs.)
                    (Some(object), Some((line, _))) => {
                        document.add_along(object, *line);
                    }
                    (Some(object), None) => {
                        let id = document.add(object);
                        document.select(&[id]);
                    }
                    (None, _) => {}
                }
            }
        }
    }

    /// The lettering picked whose satin's path is shown on the cloth,
    /// with the arrow in hand: each sewn as satin, with the columns it's
    /// sewn as. None while the nodes of what's picked show or words are
    /// typed, and none of lettering that's sewn another way.
    pub(crate) fn satin_paths(&self, document: &Document, tool: Tool) -> Vec<(ObjectId, Rc<Vec<ColumnShown>>)> {
        if tool != Tool::Select || self.work.shown.is_some() || self.work.typing.is_some() {
            return Vec::new();
        }
        (document.selection().iter())
            .filter(|id| {
                (document.design.object(**id)).is_some_and(|object| {
                    object.lettering.is_some() && !object.hidden && matches!(object.stitch, Stitch::Satin(_))
                })
            })
            .map(|id| (*id, document.satin_path(*id)))
            .filter(|(_, path)| !path.is_empty())
            .collect()
    }

    /// The shapes picked whose own line is shown on the cloth: those
    /// whose thread doesn't say where the shape is. One sewn with a
    /// pattern in a running stitch, or as a flow of strokes: its copies
    /// end short of the edge, here more and there less, and differently
    /// as the pattern is set, so the frame round what's sewn goes in
    /// and out as if the shape were resized. And an appliqué: its cover
    /// lies over the edge of the piece, as far to each side as its
    /// Position says, and the line is the edge, where the piece is cut.
    /// And a fill whose rows' ends are feathered: they end short of the
    /// outline or go past it, each as far as chance has it.
    /// None while the nodes of what's picked show, which have the line
    /// through them, or while words are typed. None of the parts of a
    /// smart object picked whole (since 0.4.0: a flower's fibres are a
    /// flow, its petals a texture), which is set as itself.
    pub(crate) fn shape_lines<'a>(&self, document: &'a Document) -> impl Iterator<Item = &'a Flat> {
        let shows = self.work.shown.is_none() && self.work.typing.is_none();
        let whole = document.picked_whole_smart();
        let open = |id: ObjectId| {
            (document.design.object(id)).is_some_and(|object| {
                // (A flow's strokes end short of it too, each where it
                // does.)
                matches!(
                    object.stitch.patterned(),
                    Some((_, PatternMode::Motif | PatternMode::Outline))
                ) || matches!(object.stitch, Stitch::Flow(_) | Stitch::Applique(_))
                    || matches!(&object.stitch, Stitch::Fill(fill) if fill.feather > 0.0)
            })
        };
        (document.flat().iter()).filter(move |flat| {
            shows && document.selection().contains(&flat.object) && !whole.contains(&flat.object) && open(flat.object)
        })
    }

    /// The balls in the corners of what's picked, to round them by:
    /// each with whose corner it is, the corner, and where on the cloth
    /// the ball is.
    /// With the arrow in hand and nothing else held: a ball for every
    /// corner of what's picked that can be redrawn, sharp or rounded
    /// already, on the line between its two sides, a little way in
    /// from it and as much further as the middle of its round is. None
    /// of an object too small on the screen for them, nor of the parts
    /// of a smart object picked whole (see [`Document::corners`]), nor
    /// while the nodes show or words are typed.
    pub(crate) fn corner_balls(&self, document: &Document, tool: Tool) -> Vec<(ObjectId, CornerAt, Point)> {
        let free = matches!(self.work.gesture, Gesture::None | Gesture::Cornering { .. });
        if tool != Tool::Select || !free || self.work.shown.is_some() || self.work.typing.is_some() {
            return Vec::new();
        }
        let least = self.mm(CORNER_LEAST);
        (document.corners().into_iter())
            .filter(|(id, _)| {
                (document.design.object(*id)).is_some_and(|object| {
                    let round = object.path.tight_bounds();
                    round.width().max(round.height()) >= least
                })
            })
            .map(|(id, corner)| (id, corner, self.ball_of(&corner)))
            .collect()
    }

    /// The handles an eye picked is made to look by (since 0.3.16), and
    /// a pair of eyes picked (since 0.4.0), one on each of its eyes:
    /// with the arrow in hand, an eye or a pair picked whole and nothing
    /// else, each eye open and large enough on the screen, nothing else
    /// held, no nodes showing, no words typed and no stitches open to set
    /// by hand. Whose eye each is, what of it, and where the handle is on
    /// the cloth: where it looks from, its iris's middle (its pupil's,
    /// with no iris). A pair's left eye's first.
    pub(crate) fn gaze_handles(&self, document: &Document, tool: Tool) -> Vec<(GroupId, Gazed, Point)> {
        let free = matches!(self.work.gesture, Gesture::None | Gesture::Gazing { .. });
        if tool != Tool::Select
            || !free
            || self.work.shown.is_some()
            || self.work.typing.is_some()
            || self.sets_stitches().is_some()
        {
            return Vec::new();
        }
        let Some((group, picked)) = crate::eye_panel::picked_eyes(document) else {
            return Vec::new();
        };
        let gazed = match picked {
            Picked::Eye(eye) => vec![Gazed::Eye(eye)],
            Picked::Pair(pair) => EyeSide::BOTH.map(|side| Gazed::Pair(pair.clone(), side)).to_vec(),
        };
        (gazed.into_iter())
            .filter_map(|gazed| {
                let eye = gazed.eye();
                if eye.width.min(eye.height) < self.mm(GAZE_LEAST) {
                    return None;
                }
                let handle = eye.gaze()?;
                Some((group, gazed, handle))
            })
            .collect()
    }

    /// What's said beside the pointer while the handle of the eye picked
    /// is dragged (since 0.3.16): where it looks, as the Stitch panel's
    /// Look across and Look down say it ("Look across 25% · Look down
    /// -7%"), of the eye as it's made on the cloth (of a pair's, as the
    /// panel says it: see [`Gazed::look`]). None over the handle, pressed
    /// on it and not dragged, or let go.
    pub(crate) fn gaze_said(&self, document: &Document, tool: Tool) -> Option<String> {
        let Gesture::Gazing {
            gazed: held,
            dragged: true,
            ..
        } = &self.work.gesture
        else {
            return None;
        };
        let (_, gazed, _) =
            (self.gaze_handles(document, tool).into_iter()).find(|(_, gazed, _)| gazed.same_eye(held))?;
        Some(crate::eye_panel::where_it_looks(gazed.look()))
    }

    /// The handle of the eye picked, where a press at `at` on the
    /// screen takes it: of a pair's, the nearer.
    fn gaze_at(&self, at: Pos2, document: &Document, tool: Tool) -> Option<(GroupId, Gazed, Point)> {
        (self.gaze_handles(document, tool).into_iter())
            .map(|handle| (self.spot(handle.2).distance(at), handle))
            .filter(|(far, _)| *far <= GAZE_REACH)
            .min_by(|(one, _), (other, _)| one.total_cmp(other))
            .map(|(_, handle)| handle)
    }

    /// Where the columns of the satin picked meet, to drag (see
    /// [`Design::satin_joins`]): with the arrow in hand and nothing else
    /// held, one object picked that has them, large enough on the
    /// screen to have them, its stitches not open: whose they are, and
    /// each join's two ends with whether it's set by hand. While one's
    /// dragged, as they are with it where it's been taken. With Nodes in
    /// hand too (since 0.3.16), its nodes showing or not.
    pub(crate) fn joins_shown(&self, document: &Document, tool: Tool) -> Option<(ObjectId, Vec<(model::Join, bool)>)> {
        if let Gesture::Joining { id, joins, dragged, .. } = &self.work.gesture {
            return Some(match dragged {
                true => (*id, self.joins_moved(document)),
                false => (*id, joins.clone()),
            });
        }
        let nodes = tool == Tool::Nodes;
        let at_rest =
            self.work.gesture == Gesture::None && (nodes || self.work.shown.is_none()) && self.work.typing.is_none();
        if !matches!(tool, Tool::Select | Tool::Nodes) || !at_rest || self.sets_stitches().is_some() {
            return None;
        }
        let [id] = document.selection() else {
            return None;
        };
        let object = document.design.object(*id)?;
        let round = object.path.tight_bounds();
        if round.width().max(round.height()) < self.mm(CORNER_LEAST) || !object.has_joins() {
            return None;
        }
        // (Found again only once its outline or its stitch has changed,
        // it's been hidden or locked, or another's picked.)
        let free = document.design.is_sewn(object) && !document.design.is_locked(object);
        let mut seen = self.work.joins_seen.borrow_mut();
        if let Some((whose, path, stitch, was_free, joins)) = &*seen
            && *whose == *id
            && *was_free == free
            && *path == object.path
            && *stitch == object.stitch
        {
            return joins.clone().map(|joins| (*id, joins));
        }
        let found = document.design.satin_joins(*id);
        *seen = Some((*id, object.path.clone(), object.stitch.clone(), free, found.clone()));
        found.map(|joins| (*id, joins))
    }

    /// The join under `at` on the screen, of `joins`, and what of it:
    /// an end within reach (the nearest), or the line between them.
    pub(crate) fn join_at(&self, joins: &[(model::Join, bool)], at: Pos2) -> Option<(usize, JoinPart)> {
        let ends = (joins.iter().enumerate())
            .flat_map(|(which, ((a, b), _))| [(which, 0, *a), (which, 1, *b)])
            .map(|(which, end, p)| (which, end, self.spot(p).distance(at)))
            .filter(|(.., far)| *far <= JOIN_REACH)
            .min_by(|one, other| one.2.total_cmp(&other.2));
        if let Some((which, end, _)) = ends {
            return Some((which, JoinPart::End(end)));
        }
        (joins.iter().enumerate())
            .map(|(which, ((a, b), _))| {
                let (a, b) = (self.spot(*a), self.spot(*b));
                let across = b - a;
                let share = ((at - a).dot(across) / across.length_sq().max(1e-6)).clamp(0.0, 1.0);
                (which, (a + across * share).distance(at))
            })
            .filter(|(_, far)| *far <= JOIN_LINE_REACH)
            .min_by(|one, other| one.1.total_cmp(&other.1))
            .map(|(which, _)| (which, JoinPart::Whole))
    }

    /// The join a press at `at` takes with the nodes of what's picked
    /// showing (see [`Canvas::joins_shown`]): whose, the joins that show,
    /// which and what of it. An end nearer the pointer than any node by
    /// more than [`NODE_OVER_JOIN`] (where it's as near, an end on a
    /// node, the node's taken, drawn over it), or the join's line away
    /// from the nodes; before a stretch of the outline. None, where a
    /// handle of the node picked is under the pointer, or with no nodes
    /// showing.
    pub(crate) fn join_among_nodes(&self, document: &Document, tool: Tool, at: Pos2) -> Option<(JoinOf, JoinPart)> {
        let shown = self.work.shown.as_ref()?;
        let (id, joins) = self.joins_shown(document, tool)?;
        let (which, part) = self.join_at(&joins, at)?;
        match self.hold_at(at) {
            Some(Hold::Handle(..)) => return None,
            Some(Hold::Node(index)) => {
                let JoinPart::End(end) = part else {
                    return None;
                };
                let ((a, b), _) = joins[which];
                let to_end = self.spot(if end == 0 { a } else { b }).distance(at);
                let to_node = self.spot(shown.nodes.points.get(index)?.at).distance(at);
                if to_end + NODE_OVER_JOIN >= to_node {
                    return None;
                }
            }
            Some(Hold::Stretch(..)) | None => {}
        }
        Some(((id, joins, which), part))
    }

    /// The join picked (see [`Work::join_picked`]), where it's one of
    /// those that show: whose, the joins that show (each with whether
    /// it's set by hand), and which of them it is.
    pub(crate) fn join_picked(&self, document: &Document, tool: Tool) -> Option<JoinOf> {
        let (whose, (a, b)) = self.work.join_picked?;
        let (id, joins) = self.joins_shown(document, tool).filter(|(id, _)| *id == whose)?;
        let same = |p: Point, q: Point| p.distance(q) < 1e-6;
        let which =
            (joins.iter()).position(|((c, d), _)| (same(a, *c) && same(b, *d)) || (same(a, *d) && same(b, *c)))?;
        Some((id, joins, which))
    }

    /// The joins as they are with the one held where it's been taken.
    fn joins_moved(&self, document: &Document) -> Vec<(model::Join, bool)> {
        self.joins_moved_by(&self.work.gesture, document)
    }

    /// The joins as `gesture` has them: the one it holds by an end with
    /// that end where the pointer is, or held whole moved as far as the
    /// pointer has, each end taken to the nearest point of the outline,
    /// and set by hand.
    fn joins_moved_by(&self, gesture: &Gesture, document: &Document) -> Vec<(model::Join, bool)> {
        let Gesture::Joining {
            id,
            joins,
            which,
            part,
            from,
            to,
            ..
        } = gesture
        else {
            return Vec::new();
        };
        let onto = |p: Point| document.design.onto_outline(*id, p).unwrap_or(p);
        let mut moved = joins.clone();
        if let Some((join, by_hand)) = moved.get_mut(*which) {
            *join = match part {
                JoinPart::End(0) => (onto(*to), join.1),
                JoinPart::End(_) => (join.0, onto(*to)),
                JoinPart::Whole => {
                    let by = *to - *from;
                    (onto(join.0 + by), onto(join.1 + by))
                }
            };
            *by_hand = true;
        }
        moved
    }

    /// Where the ball of a corner is, on the cloth.
    fn ball_of(&self, corner: &CornerAt) -> Point {
        corner.at + corner.inward * (self.mm(CORNER_IN) + corner.radius / corner.half.sin().max(1e-6))
    }

    /// The radius a corner's ball asks for, taken to a place: that
    /// which has the ball there, as near as it's on its line. None, at
    /// the corner's side of where a sharp one's ball is.
    fn radius_by(&self, corner: &CornerAt, to: Point) -> f64 {
        let far = (to - corner.at).dot(corner.inward) - self.mm(CORNER_IN);
        far.max(0.0) * corner.half.sin()
    }

    /// The radius the corners are being rounded to by the ball that's
    /// held, mm: as the corner it's in has it, which is as near what's
    /// asked for as its sides have the length for.
    pub(crate) fn cornering(&self) -> Option<f64> {
        match &self.work.gesture {
            Gesture::Cornering { dragged: true, .. } => self.work.cornered,
            _ => None,
        }
    }

    /// What's said beside the pointer while a ball is dragged: the
    /// radius its corner has come to, and, with Option (Alt) held, that
    /// it's that corner alone ("4 mm · One corner").
    pub(crate) fn corner_said(&self, unit: Unit) -> Option<String> {
        let radius = self.cornering()?;
        let said = words();
        let radius = said.setting(radius, 1, unit);
        Some(match self.work.from_middle {
            true => format!("{radius} · {}", said.one_corner),
            false => radius,
        })
    }

    /// The objects picked whose own line is shown dashed on the cloth,
    /// with the points it goes through: each with that line.
    /// With the arrow in hand, every object picked that isn't hidden,
    /// but for lettering whose satin's path shows in its place, and the
    /// parts of a smart object picked whole (since 0.3.16: it's set as
    /// itself, not part by part). None while the nodes of what's picked
    /// show, which have the line through them, or while words are typed.
    pub(crate) fn own_lines(&self, document: &Document, tool: Tool) -> Vec<(ObjectId, Rc<OwnLine>)> {
        if tool != Tool::Select || self.work.shown.is_some() || self.work.typing.is_some() {
            return Vec::new();
        }
        let satin: Vec<ObjectId> = (self.satin_paths(document, tool).iter()).map(|(id, _)| *id).collect();
        let smart = document.picked_whole_smart();
        (document.selection().iter())
            .filter(|id| !satin.contains(id) && !smart.contains(id))
            .filter(|id| document.design.object(**id).is_some_and(|object| !object.hidden))
            .map(|id| (*id, document.own_line(*id)))
            .filter(|(_, own)| !own.lines.is_empty())
            .collect()
    }

    /// Where the columns of the satin picked meet: a thin violet line
    /// across it, dashed while they're as they're found, a diamond at
    /// each end, white with a violet ring; the join picked has its
    /// diamonds solid violet, larger, edged in white, as the node picked
    /// is solid in a color of its own.
    fn joins_overlay(&self, painter: &Painter, document: &Document, tool: Tool) {
        let Some((_, joins)) = self.joins_shown(document, tool) else {
            return;
        };
        let picked = self.join_picked(document, tool).map(|(_, _, which)| which);
        let thin = Stroke::new(1.0, theme::JOIN);
        let ring = Stroke::new(1.5, theme::JOIN);
        let edge = Stroke::new(1.5, Color32::WHITE);
        let room = painter.clip_rect();
        for (which, ((a, b), by_hand)) in joins.iter().enumerate() {
            let (a, b) = (self.spot(*a), self.spot(*b));
            match *by_hand {
                true => {
                    painter.line_segment([a, b], thin);
                }
                false => dashes(painter, &[a, b], false, room, thin, JOIN_DASH.0, JOIN_DASH.1),
            }
            let (wide, fill, stroke) = match picked == Some(which) {
                true => (JOIN_PICKED, theme::JOIN, edge),
                false => (JOIN_DIAMOND, Color32::WHITE, ring),
            };
            for end in [a, b] {
                let half = wide / 2.0;
                let corners = vec![
                    end - vec2(0.0, half),
                    end + vec2(half, 0.0),
                    end + vec2(0.0, half),
                    end - vec2(half, 0.0),
                ];
                painter.add(Shape::convex_polygon(corners, fill, stroke));
            }
        }
    }

    /// Draws what the tool in hand shows over the cloth: the frame
    /// round what's picked, the band, the points being placed, the
    /// paint, and where the scissors would cut.
    pub(crate) fn overlay(
        &self,
        painter: &Painter,
        document: &Document,
        tools: &Tools,
        colors: &Palette,
        hover: Option<Pos2>,
        unit: Unit,
    ) {
        let tool = tools.in_hand();
        if self.sets_stitches().is_some() {
            // (The needle points of the object whose stitches are set
            // by hand, in place of the frame.)
            self.stitches_overlay(painter, document);
            return;
        }
        if self.aiming_rows(tool) {
            // (The line across the fill, in place of the frame.)
            self.rows_overlay(painter, document);
            return;
        }
        if self.guiding(tool) {
            // (The flow's guide lines, or its point, in place of the
            // frame.)
            self.guides_overlay(painter, document);
            return;
        }
        if self.ordering() && tool == Tool::Select {
            // (Each part's number, in place of the frame.)
            self.order_overlay(painter, document, theme::ON_CLOTH);
            return;
        }
        // (Over the cloth, as light in the dark look as in the light,
        // it's the cloth's own blue, stronger than either's accent.)
        let accent = theme::ON_CLOTH;
        let line = Stroke::new(1.5, accent);
        let paper = Color32::WHITE;

        // The line of a shape sewn with a pattern in a running stitch,
        // under the frame: where the shape is, whatever of it is sewn.
        // (Moved, it goes along.)
        // (With the arrow in hand it's the dashed line every object
        // picked has, further on.)
        let by = self.work.gesture.moving().unwrap_or(Transform::IDENTITY);
        let own = self.own_lines(document, tool);
        for flat in (self.shape_lines(document)).filter(|flat| own.iter().all(|(id, _)| *id != flat.object)) {
            for (edge, closed) in &flat.lines {
                let points: Vec<Pos2> = (edge.iter())
                    .map(|at| self.spot(by.apply(pt(f64::from(at[0]), f64::from(at[1])))))
                    .collect();
                stretches(painter, &points, *closed, Stroke::new(SHAPE_LINE, accent));
            }
        }

        // The path of a lettering's satin, over its thread: each column
        // it's sewn as by its two sides, thin lines across it as its
        // stitches lie, and a dashed line across each of its ends.
        // (Moved, it goes along.)
        for (_, path) in self.satin_paths(document, tool) {
            let spot = |p: Point| self.spot(by.apply(p));
            let side = Stroke::new(SATIN_SIDE, accent);
            for column in path.iter() {
                for [a, b] in &column.across {
                    let across = Stroke::new(SATIN_ACROSS, faded(accent, 0.55));
                    painter.line_segment([spot(*a), spot(*b)], across);
                }
                for line in &column.sides {
                    let points: Vec<Pos2> = line.iter().map(|p| spot(*p)).collect();
                    stretches(painter, &points, false, side);
                }
                if let ([Some(first), Some(other)], false) = (column.sides.each_ref().map(|s| s.first()), column.closed)
                    && let [Some(last), Some(far)] = column.sides.each_ref().map(|s| s.last())
                {
                    for end in [[spot(*first), spot(*other)], [spot(*last), spot(*far)]] {
                        painter.extend(Shape::dashed_line(&end, side, SATIN_END.0, SATIN_END.1));
                    }
                }
            }
        }

        // The own line of each object picked with the arrow, dashed
        // along its path, whatever is sewn of it, and a small square
        // at each point it goes through (of points too close to tell
        // apart, the first). Only what's in sight is drawn. (Moved, it
        // goes along.)
        let room = painter.clip_rect().expand(OWN_POINT);
        for (id, own) in &own {
            let spot = |p: Point| self.spot(by.apply(p));
            // (A thin line, in the blue that's told from the thread it
            // lies on: the pale one, over a thread near the cloth's own.)
            let ink = match document.design.object(*id) {
                Some(object) => theme::over_thread(color(object.thread)),
                None => accent,
            };
            for (line, closed) in &own.lines {
                let points: Vec<Pos2> = line.iter().map(|p| spot(*p)).collect();
                let stroke = Stroke::new(OWN_LINE.0, ink);
                dashes(painter, &points, *closed, room, stroke, OWN_LINE.1, OWN_LINE.2);
            }
            let mut last: Option<Pos2> = None;
            for at in own.points.iter().map(|p| spot(*p)) {
                if room.contains(at) && last.is_none_or(|last| last.distance(at) >= OWN_POINT_APART) {
                    painter.rect_filled(egui::Rect::from_center_size(at, Vec2::splat(OWN_POINT)), 0.0, ink);
                    last = Some(at);
                }
            }
        }

        if let Some(shown) = &self.work.shown {
            // The outline through the nodes of what's picked, a ball at
            // each it goes smoothly through and a square at each corner;
            // and the handles of the one picked, a line either side of
            // it with a ball at its end. (Moved, they go along.)
            let by = self.work.gesture.moving().unwrap_or(Transform::IDENTITY);
            let spot = |p: Point| self.spot(by.apply(p));
            let nodes = &shown.nodes;
            // (A column's other side under it: its line and its nodes,
            // none of them picked.)
            let lines = shown.others.iter().map(|(_, _, nodes)| nodes).chain([nodes]);
            for flat in (Path {
                subpaths: lines.map(Nodes::subpath).collect(),
            })
            .flatten(FLATTEN_TOLERANCE)
            {
                let points: Vec<Pos2> = flat.points.iter().map(|p| spot(*p)).collect();
                stretches(painter, &points, flat.closed, line);
            }
            // (Where the satin's columns meet, over the outline and under
            // the nodes: a node on a join's end is over it, as it's
            // pressed before it.)
            self.joins_overlay(painter, document, tool);
            for node in shown.others.iter().flat_map(|(_, _, nodes)| &nodes.points) {
                let edge = Stroke::new(1.5, accent);
                if node.is_smooth() {
                    painter.circle(spot(node.at), 4.5, paper, edge);
                } else {
                    let square = egui::Rect::from_center_size(spot(node.at), Vec2::splat(8.0));
                    painter.rect(square, 0.0, paper, edge, StrokeKind::Middle);
                }
            }
            if let Some(node) = shown.picked.and_then(|picked| nodes.points.get(picked)) {
                let picked = shown.picked.unwrap_or_default();
                for out in [false, true] {
                    if let Some(end) = nodes.handle(picked, out) {
                        painter.line_segment([spot(node.at), spot(end)], Stroke::new(1.0, accent));
                        painter.circle(spot(end), 3.5, paper, line);
                    }
                }
            }
            for (index, node) in nodes.points.iter().enumerate() {
                let picked = shown.picked == Some(index) || shown.also.contains(&index);
                let at = spot(node.at);
                // (The one picked solid in a color of its own, edged in
                // white, apart from the rest in the accent.)
                let (fill, edge) = if picked {
                    (NODE_PICKED, Stroke::new(1.5, paper))
                } else {
                    (paper, Stroke::new(1.5, accent))
                };
                if node.is_smooth() {
                    painter.circle(at, if picked { 5.5 } else { 4.5 }, fill, edge);
                } else {
                    let square = egui::Rect::from_center_size(at, Vec2::splat(if picked { 10.0 } else { 8.0 }));
                    painter.rect(square, 0.0, fill, edge, StrokeKind::Middle);
                }
            }
        } else if let Some(frame) = document.extent()
            // (Words being typed are in their own box, below: the frame
            // round what's picked, and its handles, wait until they're
            // done.)
            && self.work.typing.is_none()
        {
            let by = self.work.gesture.moving().unwrap_or(Transform::IDENTITY);
            let grown = frame.inflated(self.mm(FRAME_ROOM));
            let round: Vec<Pos2> = corners(grown).iter().map(|c| self.spot(by.apply(*c))).collect();
            painter.add(Shape::convex_polygon(round.clone(), faded(accent, 0.06), Stroke::NONE));
            // (A thin solid line: it's what's inside that's dashed, the
            // own line of each object picked.)
            stretches(painter, &round, true, Stroke::new(FRAME_LINE, accent));
            if tool.picks() && self.work.gesture == Gesture::None {
                for (handle, at) in self.handles(frame, !document.keeps_proportions()) {
                    match handle {
                        Handle::Turn => {
                            let foot = at + vec2(0.0, KNOB_ABOVE);
                            painter.line_segment([at, foot], Stroke::new(1.0, accent));
                            painter.circle_filled(at, HANDLE / 2.0 + 1.0, accent);
                        }
                        Handle::Corner(_) => {
                            let square = egui::Rect::from_center_size(at, Vec2::splat(HANDLE));
                            painter.rect(square, 1.0, paper, line, StrokeKind::Middle);
                        }
                        Handle::Side(_) => {
                            painter.circle(at, HANDLE / 2.0, paper, line);
                        }
                    }
                }
            }
        }

        // A ball in each corner of what's picked, to round them by:
        // white with a ring and a dot in the cloth's blue. (Of two too
        // near to tell apart, the first.) While one's held, the radius
        // its corner has, in a capsule beside the pointer.
        let mut drawn: Vec<Pos2> = Vec::new();
        for (_, _, ball) in self.corner_balls(document, tool) {
            let at = self.spot(ball);
            if drawn.iter().all(|other| other.distance(at) >= CORNER_BALL) {
                painter.circle(at, CORNER_BALL / 2.0, paper, line);
                painter.circle_filled(at, CORNER_DOT / 2.0, accent);
                drawn.push(at);
            }
        }
        // The handle the eye picked looks by, where its iris is: a sight,
        // a ring with a dot in it and four ticks out from it, its lines
        // 1 wide, in the cloth's blue (the pale one over a thread near
        // it). While it's dragged, the line round where it can look,
        // dashed, and where it looks in a capsule beside the pointer
        // (drawn with the corner's, over the rest).
        // (Of a pair, a sight on each eye; the line round where it can
        // look of the one dragged alone.)
        let held = match &self.work.gesture {
            Gesture::Gazing {
                gazed, dragged: true, ..
            } => Some(gazed.as_ref()),
            _ => None,
        };
        for (_, gazed, handle) in self.gaze_handles(document, tool) {
            let eye = gazed.eye();
            let under = if eye.iris {
                eye.iris_thread.color
            } else {
                eye.pupil_thread.color
            };
            let line = Stroke::new(1.0, theme::over_thread(color(under)));
            if held.is_some_and(|held| held.same_eye(&gazed)) {
                let reach: Vec<Pos2> = eye.gaze_reach().into_iter().map(|p| self.spot(p)).collect();
                let (dash, gap) = GAZE_DASH;
                dashes(painter, &reach, true, self.view, line, dash, gap);
            }
            let at = self.spot(handle);
            let ring = GAZE_RING / 2.0;
            painter.circle_stroke(at, ring, line);
            painter.circle_filled(at, GAZE_DOT / 2.0, line.color);
            for way in [vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0), vec2(0.0, -1.0)] {
                painter.line_segment([at + way * ring, at + way * (ring + GAZE_TICK)], line);
            }
        }
        // Where the columns of the satin picked meet, over the rest; but
        // under the nodes, where they show (drawn before them).
        if self.work.shown.is_none() {
            self.joins_overlay(painter, document, tool);
        }
        if let (Some(said), Gesture::Cornering { to, .. }) = (self.corner_said(unit), &self.work.gesture) {
            said_beside(painter, self.spot(*to), said);
        }
        if let (Some(said), Gesture::Gazing { to, .. }) = (self.gaze_said(document, tool), &self.work.gesture) {
            said_beside(painter, self.spot(*to), said);
        }
        self.flower_overlay(painter, document, tool, hover, unit);

        if matches!(self.work.gesture, Gesture::None | Gesture::Bracketing { .. })
            && let Some(brackets) = self.brackets(document)
        {
            // The line the lettering picked is along, and on it the
            // brackets of its room there: one at each end, their feet
            // into it, and between them the one that slides it, a ball
            // at its head.
            if let Some(along) = line_of(&brackets.lettering.baseline) {
                for flat in along
                    .transformed(brackets.lettering.placement)
                    .flatten(FLATTEN_TOLERANCE)
                {
                    let points: Vec<Pos2> = flat.points.iter().map(|p| self.spot(*p)).collect();
                    stretches(painter, &points, flat.closed, Stroke::new(1.0, faded(accent, 0.6)));
                }
            }
            let held = match self.work.gesture {
                Gesture::Bracketing { bracket, .. } => Some(bracket),
                _ => None,
            };
            for bracket in [Bracket::Start, Bracket::End, Bracket::Middle] {
                let lines = self.bracket_lines(&brackets, bracket);
                let wide = if held == Some(bracket) { 2.5 } else { 1.5 };
                for ends in &lines {
                    painter.line_segment(*ends, Stroke::new(wide + 2.0, paper));
                }
                for ends in &lines {
                    painter.line_segment(*ends, Stroke::new(wide, accent));
                }
                if let (Bracket::Middle, Some(stem)) = (bracket, lines.first()) {
                    painter.circle(stem[1], 3.5, paper, Stroke::new(wide, accent));
                }
            }
        }

        if let (Some(typing), Some(written)) = (&self.work.typing, &self.work.written) {
            // The words being typed are in a box that's nothing but its
            // edge, the caret blinking among them where the next goes;
            // what's chosen of them is washed in the accent.
            let round: Vec<Pos2> = (written.corners(self.typing_room()).iter())
                .map(|corner| self.spot(*corner))
                .collect();
            stretches(painter, &round, true, Stroke::new(1.0, accent));
            let (caret, from) = typing.caret;
            let ends = (written.caret(caret.min(from)), written.caret(caret.max(from)));
            if let (Some(a), Some(b)) = ends
                && caret != from
            {
                // (Line by line: of the lines between its ends, all.)
                for line in a.line..=b.line {
                    let on = |caret: &&Caret| caret.line == line && (a.at..=b.at).contains(&caret.at);
                    let ends = (written.carets.iter().find(on), written.carets.iter().rfind(on));
                    if let (Some(a), Some(b)) = ends
                        && a.at != b.at
                    {
                        let chosen = [a.foot, b.foot, b.head, a.head].map(|p| self.spot(p)).to_vec();
                        painter.add(Shape::convex_polygon(chosen, faded(accent, 0.25), Stroke::NONE));
                    }
                }
            }
            let shown = (self.work.now - typing.stirred).rem_euclid(2.0 * BLINK) < BLINK;
            if let Some(stands) = written.caret(caret).filter(|_| shown) {
                painter.line_segment(
                    [self.spot(stands.foot), self.spot(stands.head)],
                    Stroke::new(1.5, accent),
                );
            }
        }

        // The copies the Repeat tool is drawing out, as shapes in their
        // own thread, faint, with what they're laid out by: the row's
        // line, or the circle and its middle.
        if let Some(steps) = self.repeating(document)
            && let Gesture::Repeating { to, .. } = self.work.gesture
            && let Some(round) = repeated_round(document)
        {
            let own = round.center();
            let guide = Stroke::new(1.0, faded(accent, 0.6));
            match self.work.set.repeat_way {
                RepeatWay::Circle | RepeatWay::Kaleidoscope => {
                    let middle = self.spot(to);
                    let radius = self.spot(own).distance(middle);
                    painter.circle_stroke(middle, radius, guide);
                    painter.circle_filled(middle, 3.0, accent);
                }
                _ => {
                    if let Some(last) = steps.last() {
                        painter.line_segment([self.spot(own), self.spot(last.apply(own))], guide);
                    }
                }
            }
            let picked = document.selection();
            let mut shapes = Vec::new();
            for flat in document.flat().iter().filter(|flat| picked.contains(&flat.object)) {
                let ink = Color32::from_rgb(flat.color.r, flat.color.g, flat.color.b);
                for step in &steps {
                    let spot = |p: &[f32; 2]| self.spot(step.apply(pt(f64::from(p[0]), f64::from(p[1]))));
                    if !flat.triangles.is_empty() {
                        let corners = flat.corners.iter().map(|p| egui::epaint::Vertex {
                            pos: spot(p),
                            uv: egui::epaint::WHITE_UV,
                            color: faded(ink, 0.35),
                        });
                        shapes.push(Shape::mesh(egui::Mesh {
                            indices: flat.triangles.clone(),
                            vertices: corners.collect(),
                            ..egui::Mesh::default()
                        }));
                    }
                    for (line, closed) in &flat.lines {
                        let points: Vec<Pos2> = line.iter().map(spot).collect();
                        let stroke = Stroke::new(1.0, faded(ink, 0.8));
                        shapes.push(if *closed {
                            Shape::closed_line(points, stroke)
                        } else {
                            Shape::line(points, stroke)
                        });
                    }
                }
            }
            painter.extend(shapes);
        }

        // What's being moved, or resized, is in line with another
        // object: a line along where they are.
        for (from, to) in self.lined_up() {
            painter.line_segment([self.spot(from), self.spot(to)], Stroke::new(1.0, LINED_UP));
        }

        // The pointer with a shape tool is level or upright with a
        // point of another object: a line from the point to it, a
        // cross at each end, and a word beside the pointer that says so.
        let in_line = &self.work.in_line;
        for (from, to) in in_line {
            let stroke = Stroke::new(1.0, LINED_UP);
            painter.line_segment([self.spot(*from), self.spot(*to)], stroke);
            for at in [self.spot(*from), self.spot(*to)] {
                for way in [vec2(1.0, 1.0), vec2(1.0, -1.0)] {
                    painter.line_segment([at - way * IN_LINE_MARK, at + way * IN_LINE_MARK], stroke);
                }
            }
        }
        if let Some((_, to)) = in_line.first() {
            let at = self.spot(*to) + vec2(IN_LINE_TAG.0, -IN_LINE_TAG.1);
            let said = painter.layout_no_wrap(words().in_line.to_string(), theme::font(11.5, MEDIUM), Color32::WHITE);
            let room = vec2(IN_LINE_ROOM.0, IN_LINE_ROOM.1);
            let tag = egui::Rect::from_min_size(at - vec2(0.0, said.size().y + 2.0 * room.y), said.size() + 2.0 * room);
            painter.rect_filled(tag, 5.0, LINED_UP);
            painter.galley(tag.min + room, said, Color32::WHITE);
        }
        // The shape tool's own figure beside the pointer, on a plate.
        if let Some(at) = self.work.pointing.filter(|_| tool.shapes()) {
            badge_beside(painter, at, tool.icon());
        }

        if let Gesture::Banding { from, to, .. } = &self.work.gesture {
            let band = egui::Rect::from_two_pos(self.spot(*from), self.spot(*to));
            painter.rect(
                band,
                0.0,
                faded(accent, 0.1),
                Stroke::new(1.0, accent),
                StrokeKind::Middle,
            );
        }

        // With the pen in hand and nothing being placed, the points of
        // the line picked that it can go on with, from either end.
        if tool == Tool::Pen
            && self.work.placing.is_none()
            && let Some((_, knots)) = going_on_with(document)
        {
            for knot in &knots {
                let at = self.spot(knot.at);
                if knot.leaves.is_none() && knot.reaches.is_none() {
                    let square = egui::Rect::from_center_size(at, Vec2::splat(7.0));
                    painter.rect(square, 0.0, paper, line, StrokeKind::Middle);
                } else {
                    painter.circle(at, 4.0, paper, line);
                }
            }
        }

        if let Some(placing) = &self.work.placing {
            if let Some(path) = placing.path() {
                for flat in path.flatten(FLATTEN_TOLERANCE) {
                    let points: Vec<Pos2> = flat.points.iter().map(|p| self.spot(*p)).collect();
                    stretches(painter, &points, flat.closed, line);
                }
            }
            // Where the line would go on to, were it pressed here (and a
            // stretch placed that the press would bend, as it would be).
            if let Some(path) = &self.work.onward {
                for flat in path.flatten(FLATTEN_TOLERANCE) {
                    let points: Vec<Pos2> = flat.points.iter().map(|p| self.spot(*p)).collect();
                    let dashes = Stroke::new(PEN_ONWARD.0, accent);
                    painter.extend(Shape::dashed_line(&points, dashes, PEN_ONWARD.1, PEN_ONWARD.2));
                }
            }
            // The point placed last is the one that's solid.
            let dot = |at: Pos2, corner: bool, last: bool| {
                let inside = if last { accent } else { paper };
                if corner {
                    let square = egui::Rect::from_center_size(at, Vec2::splat(7.0));
                    painter.rect(square, 0.0, inside, line, StrokeKind::Middle);
                } else {
                    painter.circle(at, 4.0, inside, line);
                }
            };
            match placing {
                Placing::Pen { knots, .. } => {
                    for (i, knot) in knots.iter().enumerate() {
                        let at = self.spot(knot.at);
                        for handle in [knot.reaches, knot.leaves].into_iter().flatten() {
                            let end = self.spot(handle);
                            painter.line_segment([at, end], Stroke::new(1.0, accent));
                            painter.circle_filled(end, 2.5, accent);
                        }
                        let corner = knot.leaves.is_none() && knot.reaches.is_none();
                        dot(at, corner, i + 1 == knots.len());
                    }
                }
                Placing::Curve { points, .. } => {
                    for (i, point) in points.iter().enumerate() {
                        dot(self.spot(point.at), point.corner, i + 1 == points.len());
                    }
                }
                Placing::Column { points } => {
                    // Each point joined to the one across from it.
                    for pair in points.as_chunks::<2>().0 {
                        let across = [self.spot(pair[0].at), self.spot(pair[1].at)];
                        painter.line_segment(across, Stroke::new(1.0, faded(accent, 0.55)));
                    }
                    for (i, point) in points.iter().enumerate() {
                        dot(self.spot(point.at), point.corner, i + 1 == points.len());
                    }
                }
            }
        }

        // (As wide as it's set, and the eraser square where it's set so.)
        let brush = match tool {
            Tool::BlobBrush => Some((tools.set.brush_size, false, faded(color(tools.thread()), 0.55))),
            // (The paintbrush's stroke is seen sewn as it's drawn: the
            // ring alone says how wide it is.)
            Tool::Brush => Some((tools.set.paint_size, false, Color32::TRANSPARENT)),
            Tool::Eraser => Some((
                tools.set.eraser_size,
                tools.set.eraser_square,
                faded(colors.text_secondary, 0.35),
            )),
            _ => None,
        };
        if let Some((size, square, ink)) = brush {
            let wide = size as f32 * self.scale();
            let upright = |at: Pos2| egui::Rect::from_center_size(at, Vec2::splat(wide));
            if let Gesture::Painting { line } = &self.work.gesture {
                let points: Vec<Pos2> = line.iter().map(|p| self.spot(*p)).collect();
                if square {
                    // An upright square taken along the line covers, from
                    // one place to the next, the two squares and all
                    // between them.
                    if let [only] = points.as_slice() {
                        painter.rect_filled(upright(*only), 0.0, ink);
                    }
                    for pair in points.windows(2) {
                        let corners: Vec<Pos2> = pair
                            .iter()
                            .flat_map(|at| {
                                let square = upright(*at);
                                [
                                    square.left_top(),
                                    square.right_top(),
                                    square.right_bottom(),
                                    square.left_bottom(),
                                ]
                            })
                            .collect();
                        painter.add(Shape::convex_polygon(hull(corners), ink, Stroke::NONE));
                    }
                } else {
                    for end in [points.first(), points.last()].into_iter().flatten() {
                        painter.circle_filled(*end, wide / 2.0, ink);
                    }
                    if points.len() > 1 {
                        painter.add(Shape::line(points, Stroke::new(wide, ink)));
                    }
                }
            }
            // How much it covers, round the pointer. (Not while it's an
            // eyedropper.)
            if let Some(at) = hover.filter(|_| !self.work.dropper) {
                let edge = Stroke::new(1.0, colors.text_secondary);
                if square {
                    painter.rect_stroke(upright(at), 0.0, edge, StrokeKind::Middle);
                } else {
                    painter.circle_stroke(at, wide / 2.0, edge);
                }
            }
        }

        if let Some(at) = hover.filter(|_| self.work.dropper) {
            eyedropper(painter, at);
        }
        if let Some(at) = self.work.nib {
            // (What a press would do, where it's said, in the place of
            // the tool's figure.)
            let beside = self.work.mark.map(PenMark::icon).or(tool.pen_figure());
            pen_nib(painter, at, beside);
        }
        self.turn_overlay(painter, document, tool);

        if let Some(aim) = &self.work.aim {
            if let Some(path) = document.design.object(aim.object).map(|object| &object.path) {
                for flat in path.flatten(FLATTEN_TOLERANCE) {
                    let points: Vec<Pos2> = flat.points.iter().map(|p| self.spot(*p)).collect();
                    stretches(painter, &points, flat.closed, line);
                }
            }
            match &aim.across {
                // A satin column between two sides: the cut right across
                // it, from one side to the other, as a rung would lie there.
                Some(across) => {
                    let ends = across.ends.map(|end| self.spot(end));
                    painter.line_segment(ends, line);
                    for end in ends {
                        painter.circle(end, 6.0, paper, line);
                    }
                }
                None => {
                    painter.circle(self.spot(aim.at), 6.0, paper, line);
                }
            }
        }

        // The line words are typed along: the one a click would take,
        // or the one they're being typed on.
        if let Some(lit) = &self.work.lit {
            for flat in lit.flatten(FLATTEN_TOLERANCE) {
                let points: Vec<Pos2> = flat.points.iter().map(|p| self.spot(*p)).collect();
                stretches(painter, &points, flat.closed, line);
            }
        }

        // Where the one object picked starts and ends sewing, with the
        // arrow in hand (or Nodes): moved as it is, and the mark held
        // larger.
        if tool.picks() {
            let by = self.work.gesture.moving().unwrap_or(Transform::IDENTITY);
            let held = match self.work.gesture {
                Gesture::Marking { marker, .. } => Some(marker),
                _ => None,
            };
            self.ends_overlay(painter, document, by, held, hover);
        }

        if tool == Tool::Measure {
            self.measure_overlay(painter, document, colors, hover, unit);
        }
    }

    /// What the measure tool shows over the cloth: the line measured,
    /// a stroke across each of its ends, and how long it is, said
    /// beside its middle; and, before a press, a ring where the end
    /// would be taken to, if the pointer's near something it would be.
    fn measure_overlay(
        &self,
        painter: &Painter,
        document: &Document,
        colors: &Palette,
        hover: Option<Pos2>,
        unit: Unit,
    ) {
        let line = Stroke::new(1.5, theme::ON_CLOTH);
        if self.work.gesture == Gesture::None
            && let Some(at) = hover
            && let Some(taken) = document.design.measure_at(self.place(at), self.mm(MEASURE_REACH))
        {
            painter.circle(self.spot(taken), 4.5, Color32::WHITE, line);
        }
        let Some(measure) = self.work.measured else {
            return;
        };
        let (from, to) = (self.spot(measure.from), self.spot(measure.to));
        let along = to - from;
        if along.length() < 0.5 {
            return;
        }
        let across = along.normalized().rot90();
        painter.line_segment([from, to], line);
        for end in [from, to] {
            painter.line_segment([end - across * MEASURE_END, end + across * MEASURE_END], line);
        }
        // How long it is, in a capsule beside its middle: over it, or
        // to its right where it's upright.
        let said = words().setting(measure.distance(), 1, unit);
        let ink = colors.on_accent;
        let words = painter.layout_no_wrap(said, theme::font(12.0, MEDIUM), ink);
        let capsule = words.size() + vec2(16.0, 6.0);
        let aside = if across.y > 0.0 || (across.y == 0.0 && across.x < 0.0) {
            -across
        } else {
            across
        };
        let far = MEASURE_SAID + (aside.x.abs() * capsule.x + aside.y.abs() * capsule.y) / 2.0;
        let middle = from + along / 2.0 + aside * far;
        let ground = egui::Rect::from_center_size(middle, capsule);
        painter.rect_filled(ground, capsule.y / 2.0, theme::ON_CLOTH);
        painter.galley(middle - words.size() / 2.0, words, ink);
    }

    /// The pieces that are pressed and typed in over the cloth: the
    /// button that ends the placing of points, and the field words are
    /// typed in.
    pub(crate) fn pieces(&mut self, ui: &mut Ui, document: &mut Document, tools: &Tools) {
        let thread = tools.thread();
        if let Some(placing) = &self.work.placing {
            let ready = placing.object(thread, &tools.set).is_some();
            let room =
                egui::Rect::from_center_size(pos2(self.view.center().x, self.view.top() + 26.0), vec2(160.0, 28.0));
            let within = egui::UiBuilder::new()
                .max_rect(room)
                .layout(Layout::top_down(Align::Center));
            let mut inside = ui.new_child(within);
            if widgets::capsule(&mut inside, words().finish, true, ready).clicked() {
                self.finish_placing(document, thread);
            }
        }

        // The words are typed where they're to be: they show on the
        // cloth, sewn, in their box (see the overlay). The keys go to a
        // field with nothing of it to see, where the caret stands.
        let Some(caret) = self.work.typing.as_ref().map(|typing| typing.caret.0) else {
            return;
        };
        let stands = (self.work.written.as_ref())
            .and_then(|written| written.caret(caret))
            .map(|stands| egui::Rect::from_two_pos(self.spot(stands.foot), self.spot(stands.head)))
            .unwrap_or(egui::Rect::from_center_size(self.view.center(), Vec2::ZERO));
        let field = egui::Rect::from_center_size(stands.center(), vec2(2.0, stands.height().max(8.0)));
        let id = ui.scope_id().with("typing");
        let within = egui::UiBuilder::new()
            .max_rect(field)
            .layout(Layout::left_to_right(Align::Center));
        let mut inside = ui.new_child(within);
        inside.set_clip_rect(field.intersect(self.view));
        inside.spacing_mut().interact_size.y = field.height();
        let visuals = inside.visuals_mut();
        visuals.selection.bg_fill = Color32::TRANSPARENT;
        visuals.selection.stroke = Stroke::NONE;
        visuals.text_cursor.stroke = Stroke::NONE;
        let now = self.work.now;
        // The keys that sew them, wherever they're typed: Ctrl+Enter
        // (⌘Enter on a Mac), since Enter by itself starts a line of
        // them. (Taken before the field hears of them; and sewn once
        // it has taken what was typed with them.)
        let keyed = ui.memory(|memory| memory.has_focus(id));
        let sewn = keyed && ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::Enter));
        let Some(typing) = &mut self.work.typing else {
            return;
        };
        // The arrows up and down take the caret to the line over it or
        // under it, by where the lines lie on the cloth (the field's
        // own lines aren't the ones that show); with Shift held, what's
        // between is chosen.
        if keyed && typing.lines {
            let (up, down, chosen) = ui.input_mut(|input| {
                let held = input.modifiers;
                // (With another key held they're the field's, as ever.)
                if !(held.is_none() || held.shift_only()) {
                    return (0, 0, false);
                }
                let up = input.count_and_consume_key(held, Key::ArrowUp);
                let down = input.count_and_consume_key(held, Key::ArrowDown);
                (up, down, held.shift)
            });
            let (mut caret, from) = typing.aim.unwrap_or(typing.caret);
            for step in 0..up + down {
                let over = (self.work.written.as_ref()).and_then(|written| written.a_line_from(caret, step < up));
                caret = over.unwrap_or(caret);
            }
            if up + down > 0 {
                typing.aim = Some((caret, if chosen { from } else { caret }));
            }
        }
        if let Some((caret, from)) = typing.aim.take() {
            // The caret, put where it was pressed for among the words;
            // and what's chosen of them, from where it's to begin.
            let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
            let there = egui::text::CCursorRange {
                primary: egui::text::CCursor::new(caret),
                secondary: egui::text::CCursor::new(from),
                h_pos: None,
            };
            state.cursor.set_char_range(Some(there));
            state.store(ui.ctx(), id);
            // (So it is, whether or not the field has the keys to say so.)
            typing.caret = (caret, from);
            typing.stirred = now;
        }
        // (Of several lines, a field of lines: Enter starts one there,
        // and what's pasted keeps its own. Its lines are never broken
        // to the field's width, which is next to nothing: they're the
        // words' own.)
        let font = theme::font(13.0, MEDIUM);
        let mut unbroken = |ui: &Ui, words: &dyn egui::TextBuffer, _: f32| {
            let said = words.as_str().to_owned();
            let mut job = egui::text::LayoutJob::simple(said, font.clone(), Color32::TRANSPARENT, f32::INFINITY);
            // (As any field has them: the spaces a line ends in are its.)
            job.keep_trailing_whitespace = true;
            ui.fonts_mut(|fonts| fonts.layout_job(job))
        };
        let lines = typing.lines;
        let typed = match lines {
            true => egui::TextEdit::multiline(&mut typing.text)
                .desired_rows(1)
                .layouter(&mut unbroken),
            false => egui::TextEdit::singleline(&mut typing.text),
        };
        let output = typed
            .id(id)
            .font(font.clone())
            .text_color(Color32::TRANSPARENT)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .desired_width(field.width())
            .min_size(field.size())
            .show(&mut inside);
        let response = output.response.response.clone();
        // (What the system shows of words as they're made, an accent's
        // or another script's, goes where the caret shows: a field of
        // lines has its own caret lines down from there.)
        if lines && response.has_focus() {
            let shown = (ui.ctx().layer_transform_to_global(ui.layer_id())).unwrap_or_default() * field;
            ui.ctx().output_mut(|output| {
                if let Some(made) = &mut output.ime {
                    (made.rect, made.cursor_rect) = (shown, shown);
                }
            });
        }
        // (Pressed on itself, the field has put its caret where its own
        // words are, which aren't the ones that show.)
        let on_field = (response.is_pointer_button_down_on())
            .then(|| response.interact_pointer_pos())
            .flatten();
        let end = typing.text.chars().count();
        let caret = match output.cursor_range {
            Some(range) => (range.primary.index.0.min(end), range.secondary.index.0.min(end)),
            None => (typing.caret.0.min(end), typing.caret.1.min(end)),
        };
        if caret != typing.caret || response.changed() {
            typing.caret = caret;
            typing.stirred = now;
        }
        if typing.fresh {
            response.request_focus();
            typing.fresh = false;
        }
        if response.changed() {
            self.work.stale = true;
            ui.ctx().request_repaint();
        }
        if sewn {
            self.commit_typing(document, thread);
            return;
        }
        // The caret blinks.
        let left = BLINK - (now - typing.stirred).rem_euclid(BLINK);
        (ui.ctx()).request_repaint_after(std::time::Duration::from_secs_f64(left.max(0.01)));
        let pointer = ui.input(|input| input.pointer.any_down() || input.pointer.any_released());
        if response.lost_focus() {
            // Escape gives the words up; a press among them keeps the
            // keys with them; anything else keeps what's typed.
            if ui.input(|input| input.key_pressed(Key::Escape)) {
                self.work.typing = None;
                self.work.forget_preview();
            } else if std::mem::take(&mut typing.held) {
                typing.aim = Some(typing.caret);
                response.request_focus();
            } else {
                self.commit_typing(document, thread);
            }
        } else if !pointer {
            typing.held = false;
        }
        let pressed = on_field.map(|at| self.place(at));
        if let (Some(at), Some(written), Some(typing)) = (pressed, &self.work.written, &mut self.work.typing) {
            typing.aim = text::caret_near(&written.carets, at).map(|at| (at, at));
        }
    }
}

/// The box round what the Repeat tool makes copies of: the thread of
/// the objects picked. None, with none picked.
fn repeated_round(document: &Document) -> Option<Rect> {
    let picked = document.selection();
    let round = document.plan.extent_of(picked);
    (!picked.is_empty() && !round.is_empty()).then_some(round)
}

/// Where a pointer the app draws is drawn in white under itself, for a
/// light edge round it.
const HALO: [(f32, f32); 8] = [
    (-1.0, 0.0),
    (1.0, 0.0),
    (0.0, -1.0),
    (0.0, 1.0),
    (-0.7, -0.7),
    (0.7, 0.7),
    (-0.7, 0.7),
    (0.7, -0.7),
];

/// The eyedropper the pointer is, with the Eyedropper in hand, or a
/// brush while Alt is held: its tip where the pointer is, dark with a light edge round it,
/// to be seen on any thread.
fn eyedropper(painter: &Painter, at: Pos2) {
    const SIDE: f32 = 22.0;
    // (Its tip is at the bottom left of its drawing, 2 and 22 of 24.)
    let room = egui::Rect::from_min_size(at - vec2(2.0, 22.0) * (SIDE / 24.0), Vec2::splat(SIDE));
    for (x, y) in HALO {
        icons::paint(painter, Icon::Eyedropper, room.translate(vec2(x, y)), Color32::WHITE);
    }
    icons::paint(painter, Icon::Eyedropper, room, Color32::from_gray(24));
}

/// The figure by the pen the pointer is, with Curvature or Satin Column
/// in hand, and the mark of what a press would do in its place: how far
/// right of the pen's tip its middle is, and how far up, and how large
/// it is.
const PEN_FIGURE_AT: (f32, f32) = (23.0, 1.0);
const PEN_FIGURE: f32 = 15.0;

/// What a press on a point of Curvature's or a column's makes of it:
/// a corner smooth again, and a smooth point a corner.
fn turned(corner: bool) -> PenMark {
    if corner { PenMark::Smooth } else { PenMark::Corner }
}

/// The pen the pointer is, with the Pen, Curvature or Satin Column in
/// hand: its tip where the pointer is, dark with a light edge round it,
/// to be seen on any thread. Up and right of its tip, drawn the same,
/// the mark of what a press would do where it would place no point;
/// or else, with Curvature or Satin Column, the tool's own figure,
/// which says which of the three it is.
fn pen_nib(painter: &Painter, at: Pos2, figure: Option<Icon>) {
    const SIDE: f32 = 22.0;
    // (Its tip is at the top left of its drawing, 1.92 of 24 each way.)
    let room = egui::Rect::from_min_size(at - Vec2::splat(1.92) * (SIDE / 24.0), Vec2::splat(SIDE));
    let beside = |icon| {
        let middle = at + vec2(PEN_FIGURE_AT.0, -PEN_FIGURE_AT.1);
        (icon, egui::Rect::from_center_size(middle, Vec2::splat(PEN_FIGURE)))
    };
    let drawn: Vec<(Icon, egui::Rect)> = std::iter::once((Icon::Pen, room)).chain(figure.map(beside)).collect();
    // (Every light edge first, so none is drawn over the other's dark.)
    for (x, y) in HALO {
        for &(icon, room) in &drawn {
            icons::paint(painter, icon, room.translate(vec2(x, y)), Color32::WHITE);
        }
    }
    for &(icon, room) in &drawn {
        icons::paint(painter, icon, room, Color32::from_gray(24));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAVY: Color = Color::rgb(0x1D, 0x2F, 0x5F);

    fn frame() -> Rect {
        Rect::new(pt(-10.0, -5.0), pt(10.0, 5.0))
    }

    fn near(a: Point, b: Point) -> bool {
        a.distance(b) < 1e-9
    }

    /// A side of the frame taken near a guide is on it, and one taken
    /// nowhere near is where it was taken; a guide isn't a place for a
    /// side that lies the other way.
    #[test]
    fn a_side_of_the_frame_is_taken_to_a_guide() {
        let lining = LiningUp {
            frame: Rect::new(pt(0.0, 0.0), pt(20.0, 10.0)),
            others: Vec::new(),
            ruled: vec![Ruled::straight(true, 30.0), Ruled::straight(false, -5.0)],
        };
        // Its right side, to a third of a mm short of the upright one.
        let (taken, lines) = lining.shaped(Handle::Side(1), pt(20.0, 5.0), pt(29.7, 5.0), 0.5);
        assert!(
            (taken.x - 30.0).abs() < 1e-9 && (taken.y - 5.0).abs() < 1e-9,
            "{taken:?}"
        );
        assert!(lines.len() == 1 && near(lines[0].0, pt(30.0, 0.0)) && near(lines[0].1, pt(30.0, 10.0)));
        let (taken, lines) = lining.shaped(Handle::Side(1), pt(20.0, 5.0), pt(27.0, 5.0), 0.5);
        assert!(taken == pt(27.0, 5.0) && lines.is_empty());
        // Its top, to the level one.
        let (taken, lines) = lining.shaped(Handle::Side(0), pt(10.0, 0.0), pt(10.0, -4.8), 0.5);
        assert!((taken.y + 5.0).abs() < 1e-9, "{taken:?}");
        assert!(lines.len() == 1 && near(lines[0].0, pt(0.0, -5.0)) && near(lines[0].1, pt(20.0, -5.0)));
        // (Its right side taken to where the level one is, across: on.)
        let (taken, _) = lining.shaped(Handle::Side(1), pt(20.0, 5.0), pt(-5.2, 5.0), 0.5);
        assert!(taken == pt(-5.2, 5.0), "{taken:?}");
        // And moved whole, its middle to the upright one.
        let (by, lines) = lining.lined_up(pt(20.2, 40.0), 0.5);
        assert!((by.x - 20.0).abs() < 1e-9 && (by.y - 40.0).abs() < 1e-9, "{by:?}");
        assert_eq!(lines.len(), 1);
    }

    #[test]
    fn a_corner_resizes_with_the_corner_across_staying_where_it_is() {
        // The bottom right corner, taken out along the diagonal to twice the size.
        let by = shaping(Handle::Corner(2), frame(), pt(10.0, 5.0), pt(30.0, 15.0));
        assert!(near(by.apply(pt(-10.0, -5.0)), pt(-10.0, -5.0)));
        assert!(near(by.apply(pt(10.0, 5.0)), pt(30.0, 15.0)));
        // Off the diagonal, it's as far along it as the pointer went: the shape is kept.
        let by = shaping(Handle::Corner(2), frame(), pt(10.0, 5.0), pt(30.0, 5.0));
        let corner = by.apply(pt(10.0, 5.0));
        assert!(((corner.x + 10.0) / (corner.y + 5.0) - 2.0).abs() < 1e-9, "{corner:?}");
        // Never smaller than can be sewn: its longer side stays 3 mm.
        let by = shaping(Handle::Corner(2), frame(), pt(10.0, 5.0), pt(-40.0, -40.0));
        assert!((by.apply(pt(10.0, 5.0)).x + 10.0 - 3.0).abs() < 1e-9);
    }

    #[test]
    fn a_side_stretches_one_way_with_the_side_across_staying() {
        // The right side, taken 10 mm further out.
        let by = shaping(Handle::Side(1), frame(), pt(10.0, 0.0), pt(20.0, 3.0));
        assert!(near(by.apply(pt(-10.0, 5.0)), pt(-10.0, 5.0)));
        assert!(near(by.apply(pt(10.0, 5.0)), pt(20.0, 5.0)));
        // The top, taken down past the bottom: it isn't turned over.
        let by = shaping(Handle::Side(0), frame(), pt(0.0, -5.0), pt(0.0, 40.0));
        assert!(near(by.apply(pt(10.0, 5.0)), pt(10.0, 5.0)));
        assert!(near(by.apply(pt(10.0, -5.0)), pt(10.0, 4.5)));
        // What has no height has none to stretch.
        let flat = Rect::new(pt(0.0, 0.0), pt(10.0, 0.0));
        assert_eq!(
            shaping(Handle::Side(2), flat, pt(5.0, 0.0), pt(5.0, 9.0)),
            Transform::IDENTITY
        );
    }

    #[test]
    fn the_knob_turns_about_the_middle_by_as_much_as_the_pointer_goes_round() {
        // From above the middle to its right: a quarter turn, clockwise.
        let by = shaping(Handle::Turn, frame(), pt(0.0, -20.0), pt(20.0, 0.0));
        assert!(near(by.apply(pt(0.0, 0.0)), pt(0.0, 0.0)));
        assert!(near(by.apply(pt(0.0, -5.0)), pt(5.0, 0.0)));
        assert!(near(by.apply(pt(10.0, 0.0)), pt(0.0, 10.0)));
    }

    #[test]
    fn a_place_is_taken_into_line_with_the_nearest_point_each_way_and_with_a_guide() {
        let marks = Marks {
            points: vec![pt(10.0, 10.0), pt(30.0, 10.0), pt(-5.0, 40.0), pt(49.0, 0.0)],
            ruled: vec![
                Ruled::straight(true, 50.0),
                Ruled::straight(false, 60.2),
                // (One that's turned takes nothing to it.)
                Ruled {
                    turn: 30.0,
                    ..Ruled::straight(false, 25.0)
                },
            ],
        };
        // Nothing within reach: where it is, and no line.
        assert_eq!(marks.take(pt(20.0, 25.0), 1.0), (pt(20.0, 25.0), Vec::new()));
        // Level with two points: a line from the nearer.
        let (at, lines) = marks.take(pt(26.0, 10.4), 1.0);
        assert!(near(at, pt(26.0, 10.0)));
        assert_eq!(lines, [(pt(30.0, 10.0), at)]);
        // Upright with one and level with another: a line each way.
        let (at, lines) = marks.take(pt(-5.3, 9.6), 1.0);
        assert!(near(at, pt(-5.0, 10.0)));
        assert_eq!(lines, [(pt(-5.0, 40.0), at), (pt(10.0, 10.0), at)]);
        // On a point: there, and no line to itself.
        let (at, lines) = marks.take(pt(10.1, 9.9), 1.0);
        assert!(near(at, pt(10.0, 10.0)));
        assert!(lines.is_empty(), "{lines:?}");
        // A guide nearer than any point takes the place to itself, with
        // no line of its own: an upright one across, a level one down.
        let (at, lines) = marks.take(pt(49.6, 60.15), 1.0);
        assert!(near(at, pt(50.0, 60.2)));
        assert!(lines.is_empty(), "{lines:?}");
        // (A point nearer than the guide is what it's in line with.)
        let (at, lines) = marks.take(pt(49.4, 30.0), 1.0);
        assert!(near(at, pt(49.0, 30.0)));
        assert_eq!(lines, [(pt(49.0, 0.0), at)]);
        assert_eq!(marks.take(pt(20.0, 25.3), 1.0).0, pt(20.0, 25.3));
    }

    #[test]
    fn a_shape_tool_draws_its_own_outline_between_two_places() {
        let set = ToolSettings::default();
        let boxed = |tool: Tool, to: (f64, f64), even: bool, middle: bool| {
            let round = figure(tool, pt(10.0, 20.0), pt(to.0, to.1), even, middle, &set)
                .unwrap()
                .tight_bounds();
            [round.min.x, round.min.y, round.max.x, round.max.y].map(|v| (v * 1e6).round() / 1e6)
        };
        for tool in [Tool::Rectangle, Tool::Ellipse] {
            assert_eq!(boxed(tool, (30.0, 26.0), false, false), [10.0, 20.0, 30.0, 26.0]);
            assert_eq!(boxed(tool, (4.0, 26.0), false, false), [4.0, 20.0, 10.0, 26.0]);
            assert_eq!(boxed(tool, (30.0, 26.0), true, false), [10.0, 20.0, 30.0, 40.0]);
            assert_eq!(boxed(tool, (30.0, 14.0), true, false), [10.0, 0.0, 30.0, 20.0]);
            assert_eq!(boxed(tool, (30.0, 26.0), false, true), [-10.0, 14.0, 30.0, 26.0]);
            assert_eq!(boxed(tool, (30.0, 26.0), true, true), [-10.0, 0.0, 30.0, 40.0]);
            // (With no room across, or down, there's none.)
            assert!(figure(tool, pt(10.0, 20.0), pt(10.0, 30.0), false, false, &set).is_none());
        }
        // A polygon and a star: about the first place, a corner at the
        // second; upright, their first corner straight up.
        let corners = |tool: Tool, even: bool, set: &ToolSettings| {
            let path = figure(tool, pt(10.0, 20.0), pt(22.0, 20.0), even, false, set).unwrap();
            let line = &path.subpaths[0];
            assert!(line.closed);
            let mut all = vec![line.start];
            all.extend(line.segments.iter().map(Segment::end));
            all
        };
        let six = corners(Tool::Polygon, false, &set);
        assert_eq!(six.len(), 6);
        assert!(near(six[0], pt(22.0, 20.0)) && near(six[3], pt(-2.0, 20.0)));
        assert!(near(corners(Tool::Polygon, true, &set)[0], pt(10.0, 8.0)));
        let star = corners(Tool::Star, true, &set);
        assert_eq!(star.len(), 10);
        assert!(near(star[0], pt(10.0, 8.0)) && near(star[5], pt(10.0, 26.0)));
        // As many sides and points as are set, within what there can be.
        let many = ToolSettings {
            polygon_sides: 400,
            star_points: 1,
            star_inner: 0.25,
            ..set
        };
        assert_eq!(corners(Tool::Polygon, false, &many).len(), 20);
        let three = corners(Tool::Star, false, &many);
        assert_eq!(three.len(), 6);
        assert!((three[1].distance(pt(10.0, 20.0)) - 3.0).abs() < 1e-9);
        assert!(figure(Tool::Star, pt(1.0, 1.0), pt(1.0, 1.0), false, false, &set).is_none());
        assert!(figure(Tool::Line, pt(1.0, 1.0), pt(9.0, 9.0), false, false, &set).is_none());
    }

    fn knot(x: f64, y: f64) -> Knot {
        Knot {
            at: pt(x, y),
            reaches: None,
            leaves: None,
        }
    }

    #[test]
    fn the_pens_points_make_a_line_or_closed_a_fill() {
        let mut placing = Placing::Pen {
            knots: vec![knot(0.0, 0.0)],
            closed: false,
        };
        assert!(placing.object(NAVY, &ToolSettings::default()).is_none());
        let Placing::Pen { knots, .. } = &mut placing else {
            unreachable!()
        };
        knots.extend([knot(20.0, 0.0), knot(20.0, 20.0)]);
        let open = placing.object(NAVY, &ToolSettings::default()).unwrap();
        assert!(matches!(open.stitch, Stitch::Run(_)));
        assert!(!open.path.subpaths[0].closed);
        let Placing::Pen { closed, .. } = &mut placing else {
            unreachable!()
        };
        *closed = true;
        let shut = placing.object(NAVY, &ToolSettings::default()).unwrap();
        assert!(matches!(shut.stitch, Stitch::Fill(_)));
        assert!((shut.area().area() - 200.0).abs() < 1e-6);
    }

    #[test]
    fn a_pens_point_dragged_as_its_placed_is_smooth() {
        let mut placing = Placing::Pen {
            knots: vec![knot(0.0, 0.0), knot(20.0, 0.0)],
            closed: false,
        };
        placing.drag(1, pt(25.0, 5.0), true, false);
        let Placing::Pen { knots, .. } = &placing else {
            unreachable!()
        };
        assert_eq!(
            (knots[1].leaves, knots[1].reaches),
            (Some(pt(25.0, 5.0)), Some(pt(15.0, -5.0)))
        );
        let path = placing.path().unwrap();
        assert!(matches!(path.subpaths[0].segments[0], Segment::Cubic(..)));
        // One placed before isn't bent by a drag on it.
        placing.drag(0, pt(9.0, 9.0), false, false);
        let Placing::Pen { knots, .. } = &placing else {
            unreachable!()
        };
        assert_eq!(knots[0], knot(0.0, 0.0));
    }

    #[test]
    fn a_column_is_sewn_once_it_has_two_pairs() {
        let at = |x: f64, y: f64| Anchor {
            at: pt(x, y),
            corner: false,
        };
        let mut placing = Placing::Column {
            points: vec![at(0.0, -2.0), at(0.0, 2.0), at(20.0, -2.0)],
        };
        // The third point has none across from it yet.
        assert!(placing.object(NAVY, &ToolSettings::default()).is_none());
        let Placing::Column { points } = &mut placing else {
            unreachable!()
        };
        points.push(at(20.0, 2.0));
        assert!(matches!(
            placing.object(NAVY, &ToolSettings::default()).unwrap().stitch,
            Stitch::Satin(_)
        ));
        assert_eq!(placing.near(pt(19.5, 2.2), 1.0), Some(3));
        assert_eq!(placing.near(pt(10.0, 0.0), 1.0), None);
        placing.turn(3);
        let Placing::Column { points } = &placing else {
            unreachable!()
        };
        assert!(points[3].corner);
        assert!(placing.take_back() && placing.take_back() && placing.take_back());
        assert!(!placing.take_back());
    }

    #[test]
    fn whats_to_come_leaves_out_a_stretch_the_press_wouldnt_bend() {
        let at = |x: f64, y: f64, corner: bool| Anchor { at: pt(x, y), corner };
        let next = at(20.0, 0.0, false);
        // The last point a corner: the new point gives it no handles, so
        // the stretch into it stays as it is, and only the new one comes.
        let cornered = [at(-20.0, 0.0, false), at(0.0, -10.0, true)];
        let to_come = curve_to_come(&cornered, next).unwrap();
        assert_eq!((to_come.start, to_come.segments.len()), (pt(0.0, -10.0), 1));
        // Smooth, it's bent: both come, from the point before.
        let smooth = [at(-20.0, 0.0, false), at(0.0, -10.0, false)];
        let to_come = curve_to_come(&smooth, next).unwrap();
        assert_eq!((to_come.start, to_come.segments.len()), (pt(-20.0, 0.0), 2));
        // Closed where every point's a corner, the line back is all.
        let corners = [at(-20.0, 0.0, true), at(0.0, -10.0, true), at(20.0, 0.0, true)];
        let closing = curve_closing(&corners).unwrap();
        assert_eq!(closing.start, pt(20.0, 0.0));
        assert_eq!(closing.segments, [Segment::Line(pt(-20.0, 0.0))]);
        assert!(curve_closing(&smooth).is_none());
        // A column with nothing placed has nothing to come; with one
        // point, the rung alone.
        assert!(column_to_come(&[], next).is_none());
        let rung = column_to_come(&[at(0.0, -3.0, false)], at(0.0, 3.0, false)).unwrap();
        assert_eq!(rung.subpaths.len(), 1);
        assert_eq!(rung.subpaths[0].segments, [Segment::Line(pt(0.0, 3.0))]);
    }

    #[test]
    fn each_tool_that_draws_by_hand_makes_its_own_stitch() {
        let pen: Vec<PenPoint> = (0..=60)
            .map(|i| {
                let turn = f64::from(i) / 60.0 * std::f64::consts::TAU;
                PenPoint::new(Point::from_angle(turn) * 15.0, 1.0)
            })
            .collect();
        assert!(matches!(
            drawn(Tool::Run, &pen, NAVY, &ToolSettings::default()).unwrap().stitch,
            Stitch::Run(_)
        ));
        assert!(matches!(
            drawn(Tool::Fill, &pen, NAVY, &ToolSettings::default()).unwrap().stitch,
            Stitch::Fill(_)
        ));
        assert!(matches!(
            drawn(Tool::Satin, &pen, NAVY, &ToolSettings::default()).unwrap().stitch,
            Stitch::Satin(_)
        ));
        // A line is straight from where the pen went down to where it is.
        let line = drawn(Tool::Line, &pen[..20], NAVY, &ToolSettings::default()).unwrap();
        assert_eq!(line.path, Path::line(pen[0].at, pen[19].at));
        // A tap draws nothing, and the other tools don't draw.
        assert!(drawn(Tool::Run, &pen[..1], NAVY, &ToolSettings::default()).is_none());
        assert!(drawn(Tool::Line, &pen[..1], NAVY, &ToolSettings::default()).is_none());
        assert!(drawn(Tool::Select, &pen, NAVY, &ToolSettings::default()).is_none());
        // The brush, in the style it's set to: a satin to begin with.
        let mut set = ToolSettings::default();
        assert!(matches!(
            drawn(Tool::Brush, &pen, NAVY, &set).unwrap().stitch,
            Stitch::Satin(_)
        ));
        set.paint_style = broidy_engine::model::BrushStyle::Grass;
        assert!(matches!(
            drawn(Tool::Brush, &pen, NAVY, &set).unwrap().stitch,
            Stitch::Run(_)
        ));
        assert!(drawn(Tool::Brush, &pen[..1], NAVY, &set).is_none());
        set.paint_style = broidy_engine::model::BrushStyle::Stars;
        assert!(drawn(Tool::Brush, &pen[..1], NAVY, &set).is_some());
    }

    #[test]
    fn new_words_are_set_from_where_they_were_asked_for() {
        // As the next words are set to begin with: centred on the place.
        let next = Next::usual().unwrap();
        let words = lettered("Oi", pt(12.0, -7.0), NAVY, &next).unwrap();
        assert_eq!(words.lettering.as_ref().unwrap().text, "Oi");
        assert!(matches!(words.stitch, Stitch::Satin(_)));
        // As far to its left as to its right, as far above it as below.
        let round = words.path.tight_bounds();
        assert!(
            (round.center().x - 12.0).abs() < 1.0 && (round.center().y + 7.0).abs() < 1.0,
            "{round:?}"
        );
        // The caret stands there before any are typed, and the box
        // round them is there to be seen, wider than it's tall.
        let none = Written::of(&next.set_at("", pt(12.0, -7.0)).unwrap()).unwrap();
        let stands = none.caret(0).unwrap();
        assert!(near((stands.foot + stands.head) / 2.0, pt(12.0, -7.0)), "{stands:?}");
        assert!(none.size.0 > 2.0 * none.size.1 && none.size.1 > 8.0);
        assert!(none.holds(pt(13.0, -7.0), (0.0, 0.0)) && none.holds(pt(11.0, -7.0), (0.0, 0.0)));
        // Among words, the box holds them all and the carets run along them.
        let some = Written::of(words.lettering.as_ref().unwrap()).unwrap();
        assert_eq!(some.carets.len(), 3);
        assert!(some.holds(round.center(), (0.0, 0.0)));
        assert!(some.caret(2).unwrap().foot.x > round.max.x - 1.0);
        // Capitals 8 mm tall, more or less: the O reaches a little past the line.
        assert!((round.height() - 8.0).abs() < 1.5, "{}", round.height());
        assert!(lettered("  ", pt(0.0, 0.0), NAVY, &next).is_none());
        // Set to start at their left, they start at the place and go
        // on to the right from there; and they're sewn as they're set to be.
        let mut left = next.clone();
        left.set.align = model::Align::Start;
        left.set.italic = true;
        left.kind = lettering::Kind::Fill;
        let from = lettered("Oi", pt(12.0, -7.0), NAVY, &left).unwrap();
        let round = from.path.tight_bounds();
        assert!(
            (round.min.x - 12.0).abs() < 1.5 && (round.center().y + 7.0).abs() < 1.0,
            "{round:?}"
        );
        assert!(matches!(from.stitch, Stitch::Fill(_)) && from.lettering.as_ref().unwrap().italic);
        let none = Written::of(&left.set_at("", pt(12.0, -7.0)).unwrap()).unwrap();
        assert!(none.holds(pt(13.0, -7.0), (0.0, 0.0)) && !none.holds(pt(11.0, -7.0), (0.0, 0.0)));
        // Their words changed, they stay lettering.
        let mut again = words.clone();
        assert!(reworded(&mut again, "Olá"));
        assert_eq!(again.lettering.as_ref().unwrap().text, "Olá");
        assert!(again.path != words.path);
        assert!(!reworded(&mut again, " "));
        assert_eq!(again.lettering.as_ref().unwrap().text, "Olá");
        // Room given between two of their letters stays between the
        // two, words typed before them and after.
        let kerned = |object: &Object| {
            let lettering = object.lettering.as_ref().unwrap();
            (lettering.kerning.iter())
                .map(|kern| (kern.at, kern.by))
                .collect::<Vec<_>>()
        };
        again.lettering.as_mut().unwrap().set_kern(2, -0.6);
        assert!(reworded(&mut again, " Diz Olá! "));
        assert_eq!(again.lettering.as_ref().unwrap().text, "Diz Olá!");
        assert_eq!(kerned(&again), [(6, -0.6)]);
        assert!(!reworded(&mut again, " "));
        assert_eq!(kerned(&again), [(6, -0.6)]);
    }
}
