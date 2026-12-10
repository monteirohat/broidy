//! The tools at work on the cloth: what the one in hand does with the
//! pointer and the keys, and what it shows while it does.

use crate::canvas::Canvas;
use crate::document::{self, Document, Flat, Thread};
use crate::theme::{self, MEDIUM, Palette, faded};
use crate::tools::{Tool, ToolSettings, Tools};
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::{Anchor, FLATTEN_TOLERANCE, Nodes, Path, Point, Rect, Segment, Subpath, Transform, pt};
use broidy_engine::model::{
    Color, Design, FillStitch, Lettering, Object, ObjectId, PenPoint, SatinStitch, Snip, Stitch, column,
};
use broidy_engine::{plan, text};
use eframe::egui::{
    self, Align, Color32, CursorIcon, Key, Layout, Modifiers, Painter, PointerButton, Pos2, Response, Shape, Stroke,
    StrokeKind, Ui, Vec2, pos2, vec2,
};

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
/// How near an outline the scissors cut it.
const SNIP: f32 = 10.0;
/// Paint and rubbing are taken this far apart.
const PAINT_STEP: f32 = 0.75;
/// What the eraser leaves of a line is at least this long.
const LEAST_LEFT: f32 = 2.0;

// On the cloth, in millimetres.
/// A click picks thread at least this near, however far the zoom is out.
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
/// How tall new words' capitals are.
const TEXT_TALL: f64 = 8.0;
/// The room added between their letters.
const LETTER_SPACING: f64 = 0.4;
/// From one line of them to the next, in capitals.
const LEADING: f64 = 1.5;
/// The fonts new words are set in, the first there is.
const LIKED: [&str; 7] = [
    "Poppins",
    "Inter",
    "Arial",
    "Helvetica",
    "Liberation Sans",
    "DejaVu Sans",
    "FreeSans",
];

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
    /// Its outline as it was when they were taken from it: once it's
    /// another, they're taken again.
    outline: Subpath,
    nodes: Nodes,
    /// The one picked: its handles show.
    picked: Option<usize>,
}

/// What the pointer, held down, is in the middle of.
#[derive(Clone, Debug, Default, PartialEq)]
enum Gesture {
    #[default]
    None,
    /// Drawing by hand: a running stitch, a line, a satin, a fill.
    Drawing { pen: Vec<PenPoint> },
    /// Painting with the blob brush, or rubbing with the eraser.
    Painting { line: Vec<Point> },
    /// Moving what's picked.
    Moving { from: Point, to: Point },
    /// Drawing a band round what's to be picked.
    Banding { from: Point, to: Point },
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
    /// Aiming the scissors.
    Aiming,
    /// Pressed, with nothing to do until it's let go.
    Pressing,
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
                let stretch = |a: &Knot, b: &Knot| match (a.leaves, b.reaches) {
                    (None, None) => Segment::Line(b.at),
                    (leaves, reaches) => Segment::Cubic(leaves.unwrap_or(a.at), reaches.unwrap_or(b.at), b.at),
                };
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

/// Words being typed onto the cloth.
#[derive(Clone, Debug, PartialEq)]
struct Typing {
    /// Where they're to be, their middle.
    at: Point,
    text: String,
    /// The lettering whose words they are, where it's there already.
    editing: Option<ObjectId>,
    /// The field hasn't been given the keys yet.
    fresh: bool,
}

impl Typing {
    /// What's typed, as it would be sewn.
    fn object(&self, document: &Document, thread: Color) -> Option<Object> {
        match self.editing {
            Some(id) => {
                let mut object = document.design.object(id)?.clone();
                reworded(&mut object, &self.text).then_some(object)
            }
            None => lettered(&self.text, self.at, thread),
        }
    }
}

/// What the tool in hand is in the middle of, on one design's cloth.
#[derive(Default)]
pub(crate) struct Work {
    gesture: Gesture,
    placing: Option<Placing>,
    typing: Option<Typing>,
    /// The thread of what's being made, to show before it's made.
    preview: Vec<Thread>,
    /// What's being made, as a shape.
    sketch: Option<Flat>,
    /// The preview isn't of what's being made any more.
    stale: bool,
    /// The tool that was in hand when it was last shown.
    tool: Option<Tool>,
    /// Where the scissors would cut.
    aim: Option<Snip>,
    /// Where the pointer last was while held down.
    last: Pos2,
    /// Shift is held: a line, and the pen's points and handles, are kept
    /// to the angles.
    straight: bool,
    /// How the tools are set, as of when the tool in hand was last shown.
    set: ToolSettings,
    /// Nodes are on: the one object picked shows the points of its
    /// outline, to reshape it by, in place of the frame that resizes it.
    nodes: bool,
    /// The nodes that show.
    shown: Option<Shown>,
    /// The nodes as they were when what's held of them was pressed: what
    /// it's dragged from, so nothing drifts.
    held: Option<Nodes>,
    /// When the frame being shown began, seconds.
    now: f64,
    /// The last click on what's held of them, not dragged: when, and
    /// where on the screen. Another soon after, there, is the second of
    /// two.
    clicked: Option<(f64, Pos2)>,
}

impl Work {
    /// The thread of what's being made.
    pub(crate) fn preview(&self) -> &[Thread] {
        &self.preview
    }

    /// What's being made, as a shape, flat.
    pub(crate) fn sketch(&self) -> &[Flat] {
        self.sketch.as_slice()
    }

    fn forget_preview(&mut self) {
        self.preview.clear();
        self.sketch = None;
    }

    /// How what's picked is being moved, turned or resized, to show it
    /// so before it's let go.
    pub(crate) fn moving(&self) -> Option<Transform> {
        self.gesture.moving()
    }

    /// The object not to show: the lettering whose words are being typed
    /// again, which the preview stands in for.
    pub(crate) fn hidden(&self) -> Option<ObjectId> {
        (self.typing.as_ref())
            .filter(|typing| !typing.text.trim().is_empty())
            .and_then(|typing| typing.editing)
    }

    /// Whether words are being typed.
    pub(crate) fn is_typing(&self) -> bool {
        self.typing.is_some()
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
    let mut alone = Design::new("");
    alone.fabric = document.design.fabric;
    alone.settings = document.design.settings;
    alone.add(object);
    document::threads(&plan::plan(&alone))
}

/// How tall a font's capitals are, as a share of its size.
fn capitals(family: &str) -> f64 {
    (text::outline(&Lettering::new("H", family, 100.0), document::fonts()).ok())
        .map(|outline| outline.tight_bounds().height() / 100.0)
        .filter(|tall| *tall > 0.05)
        .unwrap_or(0.7)
}

/// New words to sew, their middle at `at`: in bold, their capitals
/// [`TEXT_TALL`] tall, in satin where the font has strokes to sew across.
/// None, of no words.
fn lettered(words: &str, at: Point, thread: Color) -> Option<Object> {
    let fonts = document::fonts();
    let family = fonts.first_of(&LIKED)?;
    let tall = capitals(&family);
    let mut lettering = Lettering::new(words.trim(), family, TEXT_TALL / tall);
    lettering.letter_spacing = LETTER_SPACING;
    lettering.line_spacing = LEADING * tall;
    lettering.bold = true;
    let mut object = text::object(lettering, fonts, thread).ok()?;
    let round = object.path.tight_bounds();
    if round.is_empty() {
        return None;
    }
    object.transform(Transform::translate(at - round.center()));
    if matches!(object.stitch, Stitch::Fill(_)) {
        object.stitch = Stitch::Satin(SatinStitch::auto());
    }
    Some(object)
}

/// Sets a lettering's words anew. False, with the object as it was,
/// where it isn't lettering or the words are none.
fn reworded(object: &mut Object, words: &str) -> bool {
    let words = words.trim();
    let Some(lettering) = object.lettering.as_mut().filter(|_| !words.is_empty()) else {
        return false;
    };
    let was = std::mem::replace(&mut lettering.text, words.to_string());
    if text::reset(object, document::fonts()).is_err() {
        if let Some(lettering) = object.lettering.as_mut() {
            lettering.text = was;
        }
        return false;
    }
    object.name = words.lines().next().unwrap_or_default().to_string();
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

/// Draws a line through points a stretch at a time: a sharp corner of
/// it doesn't throw a spike, as one drawn all in one does.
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
    fn place(&self, at: Pos2) -> Point {
        let on = self.on_cloth(at);
        pt(f64::from(on.x), f64::from(on.y))
    }

    /// Where on the screen a place on the cloth is.
    fn spot(&self, p: Point) -> Pos2 {
        self.on_screen(vec2(p.x as f32, p.y as f32))
    }

    /// So many points of the screen, in millimetres of the cloth.
    fn mm(&self, points: f32) -> f64 {
        f64::from(points / self.scale())
    }

    /// How near thread a click picks an object, mm.
    fn pick_reach(&self) -> f64 {
        self.mm(PICK).max(LEAST_PICK)
    }

    /// The frame's handles, each with where it is on the screen: the
    /// knob, the corners, and the middle of each side long enough to
    /// have one and with something to stretch.
    fn handles(&self, frame: Rect) -> Vec<(Handle, Pos2)> {
        let shown = egui::Rect::from_min_max(self.spot(frame.min), self.spot(frame.max)).expand(FRAME_ROOM);
        let mut handles = vec![(Handle::Turn, pos2(shown.center().x, shown.top() - KNOB_ABOVE))];
        let at = [
            shown.left_top(),
            shown.right_top(),
            shown.right_bottom(),
            shown.left_bottom(),
        ];
        handles.extend(at.into_iter().enumerate().map(|(i, at)| (Handle::Corner(i), at)));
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
    fn handle_at(&self, frame: Rect, at: Pos2) -> Option<Handle> {
        (self.handles(frame).into_iter())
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
        self.keys(ui, document, thread);
        self.take_nodes(tool, document);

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
        for did in stream {
            match did {
                Did::Press(at) => {
                    if ours && !space && self.view.contains(at) && self.work.gesture == Gesture::None {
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
        // (What was done may have left another outline to show them of.)
        self.take_nodes(tool, document);
        if twice && self.work.placing.is_some() && self.work.gesture == Gesture::None {
            self.finish_placing(document, thread);
        }

        let hover = response.hover_pos().filter(|at| self.view.contains(*at));
        self.work.aim = match (tool, hover) {
            (Tool::Scissors, Some(at)) => {
                (document.design).snip_at(self.place(at), self.mm(SNIP), document.selection())
            }
            _ => None,
        };
        if self.work.stale {
            self.refresh(tool, thread, document);
        }
        if let Some(at) = hover.filter(|_| !space) {
            ui.ctx().set_cursor_icon(self.cursor(tool, at, document));
        }
    }

    /// What the pointer looks like over a point of the cloth.
    fn cursor(&self, tool: Tool, at: Pos2, document: &Document) -> CursorIcon {
        match tool {
            Tool::Select if matches!(self.work.gesture, Gesture::Reshaping { .. }) => CursorIcon::Grabbing,
            Tool::Select if self.hold_at(at).is_some() => CursorIcon::PointingHand,
            Tool::Select => {
                // (The frame's handles aren't there while nodes show.)
                let handle = (document.extent())
                    .filter(|_| self.work.shown.is_none())
                    .and_then(|frame| self.handle_at(frame, at));
                match handle {
                    Some(Handle::Turn) => CursorIcon::Grab,
                    Some(Handle::Corner(i)) if i % 2 == 0 => CursorIcon::ResizeNwSe,
                    Some(Handle::Corner(_)) => CursorIcon::ResizeNeSw,
                    Some(Handle::Side(i)) if i % 2 == 0 => CursorIcon::ResizeVertical,
                    Some(Handle::Side(_)) => CursorIcon::ResizeHorizontal,
                    None if matches!(self.work.gesture, Gesture::Moving { .. }) => CursorIcon::Move,
                    None => match document.object_at(self.place(at), self.pick_reach()) {
                        Some(id) if document.selection().contains(&id) => CursorIcon::Move,
                        _ => CursorIcon::Default,
                    },
                }
            }
            Tool::Shapes => CursorIcon::Default,
            Tool::Type => CursorIcon::Text,
            Tool::Border => CursorIcon::PointingHand,
            _ => CursorIcon::Crosshair,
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
    }

    /// Whether there's something to go back over: a change to the
    /// design, or a point of what's being placed.
    pub fn can_undo(&self, document: &Document) -> bool {
        self.work.placing.is_some() || document.can_undo()
    }

    /// Whether there's a change gone back over to make again: not while
    /// points are being placed.
    pub fn can_redo(&self, document: &Document) -> bool {
        self.work.placing.is_none() && document.can_redo()
    }

    /// Goes back over the last change. While points are placed, the last
    /// of them is what's taken back.
    pub fn undo(&mut self, document: &mut Document) {
        let Some(placing) = &mut self.work.placing else {
            document.undo();
            return;
        };
        if !placing.take_back() {
            self.work.placing = None;
        }
        self.work.stale = true;
    }

    /// Makes the change last gone back over again.
    pub fn redo(&mut self, document: &mut Document) {
        if self.work.placing.is_none() {
            document.redo();
        }
    }

    /// The keys: going back over a change and making it again, taking
    /// away what's picked, and ending what's being placed.
    fn keys(&mut self, ui: &Ui, document: &mut Document, thread: Color) {
        // (A field that's being typed in has the keys, and so do the
        // words typed onto the cloth: Escape is theirs to be given up by.)
        if self.work.typing.is_some() || ui.ctx().memory(|memory| memory.focused().is_some()) {
            return;
        }
        // (Nor are they the cloth's while something waits for an answer.)
        if ui.ctx().memory(|memory| memory.top_modal_layer().is_some()) {
            return;
        }
        let pressed = |modifiers: Modifiers, key: Key| ui.input_mut(|input| input.consume_key(modifiers, key));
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
        if away {
            document.delete_selection();
        }
        if !document.selection().is_empty() && pressed(Modifiers::NONE, Key::Escape) {
            document.select(&[]);
        }
    }

    fn press(&mut self, at: Pos2, tool: Tool, thread: Color, document: &mut Document) {
        self.work.last = at;
        // A press on the cloth ends the typing: what's typed is kept.
        if self.work.typing.is_some() {
            self.commit_typing(document, thread);
            return;
        }
        let p = self.place(at);
        self.work.gesture = match tool {
            Tool::Select => self.press_select(p, at, document),
            Tool::Run | Tool::Line | Tool::Satin | Tool::Fill => Gesture::Drawing {
                pen: vec![PenPoint::new(p, 1.0)],
            },
            Tool::BlobBrush | Tool::Eraser => Gesture::Painting { line: vec![p] },
            Tool::Border | Tool::Type => Gesture::Pressing,
            Tool::Scissors => Gesture::Aiming,
            Tool::Pen | Tool::Curvature | Tool::SatinColumn => self.press_point(tool, p, at),
            Tool::Shapes | Tool::Hand => Gesture::None,
        };
        self.work.stale = true;
    }

    /// Select, pressed: on a handle of the frame, it's held; on an
    /// object, it's picked (if it wasn't) and what's picked is moved;
    /// on nothing, nothing's picked any more and a band is begun.
    fn press_select(&mut self, p: Point, at: Pos2, document: &mut Document) -> Gesture {
        // With the nodes of what's picked showing: one of them, a handle
        // of the one picked, or a stretch between two is what's held.
        if let Some(hold) = self.hold_at(at) {
            if let Some(shown) = &mut self.work.shown {
                if let Hold::Node(index) = hold {
                    shown.picked = Some(index);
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
        // (They show in place of the frame: it has no handles then.)
        if self.work.shown.is_none()
            && let Some(frame) = document.extent()
            && let Some(handle) = self.handle_at(frame, at)
        {
            return Gesture::Shaping {
                handle,
                frame,
                from: p,
                to: p,
            };
        }
        match document.object_at(p, self.pick_reach()) {
            Some(id) => {
                if !document.selection().contains(&id) {
                    document.select(&[id]);
                }
                Gesture::Moving { from: p, to: p }
            }
            None => {
                document.select(&[]);
                Gesture::Banding { from: p, to: p }
            }
        }
    }

    /// The pen, the curvature tool or the satin column, pressed: on a
    /// point placed already, or to place another.
    fn press_point(&mut self, tool: Tool, p: Point, at: Pos2) -> Gesture {
        let reach = self.mm(NEAR_POINT);
        let straight = self.work.straight;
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
                    // With Shift held, it keeps to the angles from the
                    // point before it.
                    let at = match knots.last() {
                        Some(before) if straight => p.kept_to_angles(before.at, KEPT_ANGLES),
                        _ => p,
                    };
                    knots.push(Knot {
                        at,
                        reaches: None,
                        leaves: None,
                    });
                    on(knots.len() - 1, true, false)
                }
            },
            Placing::Curve { points, .. } => match near {
                Some(i) => on(i, false, false),
                None => {
                    points.push(Anchor { at: p, corner: false });
                    on(points.len() - 1, true, false)
                }
            },
            Placing::Column { points } => match near {
                Some(i) => on(i, false, false),
                None => {
                    points.push(Anchor { at: p, corner: false });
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
        match &mut self.work.gesture {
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
            Gesture::Moving { to, .. } | Gesture::Banding { to, .. } | Gesture::Shaping { to, .. } => *to = p,
            Gesture::Reshaping {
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
            Gesture::Aiming | Gesture::Pressing | Gesture::None => {}
        }
    }

    fn release(&mut self, at: Pos2, tool: Tool, thread: Color, document: &mut Document) {
        let p = self.place(at);
        self.work.stale = true;
        match std::mem::take(&mut self.work.gesture) {
            Gesture::None => {}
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
            Gesture::Moving { from, to } => {
                if from.distance(to) > LEAST_MOVE {
                    document.transform_selection(Transform::translate(to - from));
                }
            }
            Gesture::Banding { from, to } => {
                let across = self.spot(to) - self.spot(from);
                if across.x.abs().max(across.y.abs()) >= LEAST_BAND {
                    let found = document.objects_within(Rect::of(&[from, to]));
                    document.select(&found);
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
                if dragged {
                    // However far it was dragged, it's one change.
                    self.reshape(hold, from, to, document);
                    document.settle();
                } else if before
                    .is_some_and(|(when, there)| self.work.now - when <= TWICE.1 && (at - there).length() <= TWICE.0)
                {
                    self.renode(hold, document);
                } else {
                    self.work.clicked = Some((self.work.now, at));
                }
                self.work.held = None;
            }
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
                        // A border it has already is picked, not sewn again.
                        let mut border = None;
                        document.change(|design| {
                            let had = design.objects.len();
                            border = design.add_border(id);
                            (design.objects.len() > had).then_some(())
                        });
                        if let Some(border) = border {
                            document.select(&[border]);
                        }
                    }
                    (Tool::Type, under) => {
                        // On lettering, its words are typed again; anywhere
                        // else, new ones.
                        let words = under.and_then(|id| {
                            let lettering = document.design.object(id)?.lettering.as_ref()?;
                            Some((id, lettering.text.clone()))
                        });
                        if let Some((id, _)) = &words {
                            document.select(&[*id]);
                        }
                        self.work.typing = Some(Typing {
                            at: p,
                            editing: words.as_ref().map(|(id, _)| *id),
                            text: words.map(|(_, text)| text).unwrap_or_default(),
                            fresh: true,
                        });
                    }
                    _ => {}
                }
            }
        }
    }

    /// Whether nodes are on: the one object picked shows the points of
    /// its outline, to reshape it by.
    pub(crate) fn nodes(&self) -> bool {
        self.work.nodes
    }

    /// Turns nodes on or off.
    pub(crate) fn set_nodes(&mut self, on: bool) {
        self.work.nodes = on;
    }

    /// The node picked is one the outline goes smoothly through: there's
    /// it to split.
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

    /// Takes the nodes that are to show: with nodes on and the arrow in
    /// hand, those of the one object picked, where it has a line of
    /// points to move and is neither locked nor hidden. They're the ones
    /// there were while its outline is as it was.
    fn take_nodes(&mut self, tool: Tool, document: &Document) {
        let design = &document.design;
        let of = match document.selection() {
            [only] if self.work.nodes && tool == Tool::Select => design.object(*only),
            _ => None,
        };
        let outline = of
            .filter(|object| design.is_sewn(object) && !design.is_locked(object))
            .and_then(|object| Some((object, object.path.subpaths.first()?)));
        let Some((object, outline)) = outline else {
            self.work.shown = None;
            return;
        };
        if (self.work.shown.as_ref()).is_some_and(|shown| shown.object == object.id && shown.outline == *outline) {
            return;
        }
        let was = self.work.shown.take().filter(|was| was.object == object.id);
        self.work.shown = object.nodes().map(|mut nodes| {
            // Another object's nodes, or more or fewer of them: none is
            // picked. As many, they're the ones there were, moved: the
            // one picked still is, and one that was split still is.
            let same = was.filter(|was| was.nodes.points.len() == nodes.points.len());
            if let Some(was) = &same {
                for (node, before) in nodes.points.iter_mut().zip(&was.nodes.points) {
                    node.split = before.split;
                }
            }
            Shown {
                object: object.id,
                outline: outline.clone(),
                nodes,
                picked: same.and_then(|was| was.picked),
            }
        });
    }

    /// The nodes that show are these, of the outline as it is now.
    fn keep_nodes(&mut self, document: &Document, nodes: Nodes, picked: Option<usize>) {
        let Some(shown) = &mut self.work.shown else {
            return;
        };
        let outline = (document.design.object(shown.object)).and_then(|object| object.path.subpaths.first());
        if let Some(outline) = outline {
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
            Hold::Node(index) => (held.points.get(index)).map(|node| held.moved(index, node.at + by)),
            Hold::Handle(index, out) => (held.handle(index, out)).map(|was| held.with_handle(index, out, was + by)),
            Hold::Stretch(after, along) => (held.place(after, along)).map(|was| held.bent(after, along, was + by)),
        };
        let Some(nodes) = nodes else {
            return;
        };
        let (id, picked) = (shown.object, shown.picked);
        document.try_out(|design| {
            if let Some(object) = design.object_mut(id) {
                object.set_nodes(&nodes);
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
        let id = shown.object;
        if (document.change(|design| design.object_mut(id)?.set_nodes(&nodes).then_some(()))).is_some() {
            self.keep_nodes(document, nodes, picked);
        }
    }

    /// Works the preview out again, of what's being made now.
    fn refresh(&mut self, tool: Tool, thread: Color, document: &Document) {
        let object = match (&self.work.gesture, &self.work.placing, &self.work.typing) {
            (Gesture::Drawing { pen }, _, _) => drawn(tool, pen, thread, &self.work.set),
            (_, Some(placing), _) => placing.object(thread, &self.work.set),
            (_, _, Some(typing)) => typing.object(document, thread),
            _ => None,
        };
        self.work.sketch = object.as_ref().map(document::flat);
        self.work.preview = object.map(|object| sewn_alone(document, object)).unwrap_or_default();
        self.work.stale = false;
    }

    /// Ends the placing of points: what they make is in the design,
    /// picked. Too few of them make nothing.
    fn finish_placing(&mut self, document: &mut Document, thread: Color) {
        let Some(placing) = self.work.placing.take() else {
            return;
        };
        self.work.gesture = Gesture::None;
        self.work.forget_preview();
        if let Some(object) = placing.object(thread, &self.work.set) {
            let id = document.add(object);
            document.select(&[id]);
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
                if let Some(object) = lettered(&typing.text, typing.at, thread) {
                    let id = document.add(object);
                    document.select(&[id]);
                }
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
    ) {
        let tool = tools.in_hand();
        let accent = colors.accent;
        let line = Stroke::new(1.5, accent);
        let paper = Color32::WHITE;

        if let Some(shown) = &self.work.shown {
            // The outline through the nodes of what's picked, a ball at
            // each it goes smoothly through and a square at each corner;
            // and the handles of the one picked, a line either side of
            // it with a ball at its end. (Moved, they go along.)
            let by = self.work.gesture.moving().unwrap_or(Transform::IDENTITY);
            let spot = |p: Point| self.spot(by.apply(p));
            let nodes = &shown.nodes;
            for flat in (Path {
                subpaths: vec![nodes.subpath()],
            })
            .flatten(FLATTEN_TOLERANCE)
            {
                let points: Vec<Pos2> = flat.points.iter().map(|p| spot(*p)).collect();
                stretches(painter, &points, flat.closed, line);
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
                let (at, picked) = (spot(node.at), shown.picked == Some(index));
                let edge = Stroke::new(if picked { 2.0 } else { 1.5 }, accent);
                if node.is_smooth() {
                    painter.circle(at, if picked { 5.5 } else { 4.5 }, paper, edge);
                } else {
                    let square = egui::Rect::from_center_size(at, Vec2::splat(if picked { 10.0 } else { 8.0 }));
                    painter.rect(square, 0.0, paper, edge, StrokeKind::Middle);
                }
            }
        } else if let Some(frame) = document.extent() {
            let by = self.work.gesture.moving().unwrap_or(Transform::IDENTITY);
            let grown = frame.inflated(self.mm(FRAME_ROOM));
            let mut round: Vec<Pos2> = corners(grown).iter().map(|c| self.spot(by.apply(*c))).collect();
            painter.add(Shape::convex_polygon(round.clone(), faded(accent, 0.06), Stroke::NONE));
            round.push(round[0]);
            painter.extend(Shape::dashed_line(&round, line, 6.0, 4.0));
            if tool == Tool::Select && self.work.gesture == Gesture::None {
                for (handle, at) in self.handles(frame) {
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

        if let Gesture::Banding { from, to } = &self.work.gesture {
            let band = egui::Rect::from_two_pos(self.spot(*from), self.spot(*to));
            painter.rect(
                band,
                0.0,
                faded(accent, 0.1),
                Stroke::new(1.0, accent),
                StrokeKind::Middle,
            );
        }

        if let Some(placing) = &self.work.placing {
            if let Some(path) = placing.path() {
                for flat in path.flatten(FLATTEN_TOLERANCE) {
                    let points: Vec<Pos2> = flat.points.iter().map(|p| self.spot(*p)).collect();
                    stretches(painter, &points, flat.closed, line);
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
            // How much it covers, round the pointer.
            if let Some(at) = hover {
                let edge = Stroke::new(1.0, colors.text_secondary);
                if square {
                    painter.rect_stroke(upright(at), 0.0, edge, StrokeKind::Middle);
                } else {
                    painter.circle_stroke(at, wide / 2.0, edge);
                }
            }
        }

        if let Some(aim) = &self.work.aim {
            if let Some(path) = document.design.object(aim.object).map(|object| &object.path) {
                for flat in path.flatten(FLATTEN_TOLERANCE) {
                    let points: Vec<Pos2> = flat.points.iter().map(|p| self.spot(*p)).collect();
                    stretches(painter, &points, flat.closed, line);
                }
            }
            painter.circle(self.spot(aim.at), 6.0, paper, line);
        }
    }

    /// The pieces that are pressed and typed in over the cloth: the
    /// button that ends the placing of points, and the field words are
    /// typed in.
    pub(crate) fn pieces(&mut self, ui: &mut Ui, document: &mut Document, tools: &Tools) {
        let colors = theme::palette(ui.ctx());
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

        let Some(at) = self.work.typing.as_ref().map(|typing| typing.at) else {
            return;
        };
        // Under where the words are to be, and never out of the view.
        let size = vec2(200.0, 28.0);
        let under = self.spot(at) + vec2(-size.x / 2.0, TEXT_TALL as f32 * self.scale() / 2.0 + 14.0);
        let room = self.view.shrink(6.0);
        let min = pos2(
            under.x.min(room.right() - size.x).max(room.left()),
            under.y.min(room.bottom() - size.y).max(room.top()),
        );
        let field = egui::Rect::from_min_size(min, size);
        let corners = egui::CornerRadius::same(6);
        ui.painter().rect_filled(field, corners, colors.field);
        ui.painter()
            .rect_stroke(field, corners, Stroke::new(1.5, colors.accent), StrokeKind::Inside);
        let id = ui.scope_id().with("typing");
        // (With room either side of the words.)
        let words_in = field.shrink2(vec2(8.0, 0.0));
        let within = egui::UiBuilder::new()
            .max_rect(words_in)
            .layout(Layout::left_to_right(Align::Center));
        let mut inside = ui.new_child(within);
        inside.spacing_mut().interact_size.y = field.height();
        let Some(typing) = &mut self.work.typing else {
            return;
        };
        let output = egui::TextEdit::singleline(&mut typing.text)
            .id(id)
            .hint_text(words().text)
            .font(theme::font(13.0, MEDIUM))
            .text_color(colors.text)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .desired_width(words_in.width())
            .min_size(words_in.size())
            .align(egui::Align2::LEFT_CENTER)
            .show(&mut inside);
        let response = output.response.response.clone();
        if typing.fresh {
            response.request_focus();
            typing.fresh = false;
        }
        if response.changed() {
            self.work.stale = true;
            ui.ctx().request_repaint();
        }
        if response.lost_focus() {
            // Escape gives the words up; anything else keeps them.
            if ui.input(|input| input.key_pressed(Key::Escape)) {
                self.work.typing = None;
                self.work.forget_preview();
            } else {
                self.commit_typing(document, thread);
            }
        }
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
    }

    #[test]
    fn new_words_are_set_about_where_they_were_asked_for() {
        let words = lettered("Oi", pt(12.0, -7.0), NAVY).unwrap();
        assert_eq!(words.lettering.as_ref().unwrap().text, "Oi");
        let round = words.path.tight_bounds();
        assert!(near(round.center(), pt(12.0, -7.0)), "{round:?}");
        // Capitals 8 mm tall, more or less: the O reaches a little past the line.
        assert!((round.height() - TEXT_TALL).abs() < 1.5, "{}", round.height());
        assert!(lettered("  ", pt(0.0, 0.0), NAVY).is_none());
        // Their words changed, they stay lettering.
        let mut again = words.clone();
        assert!(reworded(&mut again, "Olá"));
        assert_eq!(again.lettering.as_ref().unwrap().text, "Olá");
        assert!(again.path != words.path);
        assert!(!reworded(&mut again, " "));
        assert_eq!(again.lettering.as_ref().unwrap().text, "Olá");
    }
}
