//! An object's stitches set by hand, on the cloth.
//!
//! What the engine makes of an object is a start: a needle point that
//! lands badly is moved. An object clicked twice with the arrow has its
//! stitches to set so: all else on the cloth goes a little dark and it
//! stands out, Nodes is the tool in hand, and its needle points show,
//! those of the stitching on top, each a small dot, a thin line along
//! the thread from one to the next, its own outline dashed round them.
//! A point dragged goes where it's taken, the design sewn so as it
//! goes; let go, it's one change. Escape, Done in the bar under the
//! cloth, a click away from the object or another tool taken in hand
//! puts the stitches away, and the tool there was is in hand again.
//!
//! The object stays what it was, a fill or a satin with its outline and
//! its settings: the stitches set by hand are kept with it (see
//! [`broidy_engine::model::Stitches`]), go along when it's moved,
//! turned or resized, and are what's sewn for as long as it's the
//! object they were made of. Reshaped or set another way, it's sewn as
//! the engine makes it again. Reset Stitches, in the bar, gives it back
//! to the engine on purpose.

use crate::canvas::Canvas;
use crate::document::Document;
use crate::settings_bar;
use crate::theme;
use crate::tools::Tool;
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::Point;
use broidy_engine::model::{ObjectId, StitchRun, Stitches};
use broidy_engine::plan;
use broidy_engine::stitch::Layer;
use eframe::egui::{
    self, Align2, Color32, CursorIcon, Key, Modifiers, Painter, PointerButton, Pos2, Rect, Response, Shape, Stroke, Ui,
    pos2, vec2,
};
use std::cell::RefCell;
use std::collections::HashMap;

/// What's laid over the cloth and all else on it while an object's
/// stitches are set by hand: a little dark, so the object stands out.
pub(crate) const VEIL: Color32 = Color32::from_black_alpha(80);
/// A needle point: how far out its dot goes, and how thick the ring
/// round it is.
const POINT: f32 = 2.5;
const RING: f32 = 1.0;
/// The one that's picked, the one last pressed: a little larger, in a
/// color of its own, as a node picked is.
const PICKED_POINT: f32 = 3.5;
const PICKED: Color32 = Color32::from_rgb(0xF2, 0x8C, 0x28);
/// Needle points nearer one another than this on the screen aren't all
/// shown: the one picked, or else the first sewn of them, is. (Closer
/// in, they all are.)
const APART: f32 = 11.0;
/// How near a needle point a press takes it.
const REACH: f32 = 7.0;
/// How far the pointer goes before a point pressed is one dragged.
const DRAGGED: f32 = 4.0;
/// The line along the thread from one needle point to the next: how
/// thick, and what it's drawn in over a dark thread and over a light.
const ALONG: f32 = 1.0;
const ALONG_PALE: Color32 = Color32::from_rgba_premultiplied(100, 100, 100, 100);
const ALONG_DARK: Color32 = Color32::from_black_alpha(90);
/// The object's own outline: how thick, its dashes and the gaps
/// between them.
const OUTLINE: (f32, f32, f32) = (1.0, 6.0, 4.0);
/// How much of themselves the points and the lines under the stitching
/// on top are drawn with, where they show.
const UNDER: f32 = 0.5;
/// How far the bar keeps from the foot of the work area.
const FROM_EDGE: f32 = 16.0;

/// An object's stitches being set by hand, on one design's cloth.
#[derive(Default)]
pub(crate) struct ByHand {
    on: Option<On>,
    /// The tool the app is to take in hand: Nodes as the stitches are
    /// opened, the one there was as they're put away.
    wants: Option<Tool>,
}

/// What it's at.
struct On {
    object: ObjectId,
    /// The tool that was in hand when they were opened.
    before: Tool,
    /// The object's lengths of thread as they're sewn now.
    runs: Vec<StitchRun>,
    /// Which working out of the design's stitches they're of: another
    /// since that wasn't made here, and they're read again.
    planned: u64,
    /// The needle point the pointer holds.
    held: Option<Held>,
    /// The needle point picked, the one last pressed: which run it's
    /// of, and which of its points. It shows whatever's near it.
    picked: Option<(usize, usize)>,
    /// The point held has been taken somewhere the design hasn't been
    /// sewn with yet.
    stale: bool,
    /// The needle points under the stitching on top show too, the
    /// underlay's and those of thread carried out of sight: fainter,
    /// and moved, put in and taken out as the others are.
    under: bool,
    /// How many times the runs have been changed here or read again.
    edits: u64,
    /// The needle points that show, as they were last worked out.
    shown: RefCell<Option<Shown>>,
}

#[derive(Clone, Copy, PartialEq)]
struct Held {
    run: usize,
    point: usize,
    /// Where the pointer pressed, and where the point was then.
    pressed: Pos2,
    was: Point,
    dragged: bool,
}

/// The needle points that show: which run each is of and which of its
/// points, and where it is, mm.
struct Shown {
    /// What they were worked out of: the runs as they were then, how
    /// far in the cloth was shown, and the point picked.
    of: (u64, u32, Option<(usize, usize)>, bool),
    points: Vec<(usize, usize, Point)>,
}

/// What the bar was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    Done,
    Reset,
}

/// What a needle point's own menu was asked: a point more before the
/// one picked or after it, that one taken out, the points under the
/// stitching on top shown or not, and the stitches put away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuAsked {
    Before,
    After,
    Delete,
    Underlay,
    Done,
}

/// What the pointer did.
enum Did {
    Press(Pos2),
    Move(Pos2),
    Release(Pos2),
}

/// The line along a thread, in what's told from the thread under it.
fn along(under: Color32) -> Color32 {
    let light = 0.299 * f32::from(under.r()) + 0.587 * f32::from(under.g()) + 0.114 * f32::from(under.b());
    if light < 140.0 { ALONG_PALE } else { ALONG_DARK }
}

impl Canvas {
    /// The object whose stitches are being set by hand.
    pub(crate) fn sets_stitches(&self) -> Option<ObjectId> {
        self.by_hand.on.as_ref().map(|on| on.object)
    }

    /// The tool the app is to take in hand, asked once: Nodes as an
    /// object's stitches are opened, the tool there was as they're put
    /// away.
    pub(crate) fn tool_wanted(&mut self) -> Option<Tool> {
        self.by_hand.wants.take()
    }

    /// Opens an object's stitches to be set by hand, as two clicks on
    /// it do: it alone is picked, and Nodes is asked for. False, of one
    /// whose stitches aren't set so: lettering, what's sewn in more
    /// than one thread or in steps, what's hidden, locked, or has
    /// nothing sewn.
    pub(crate) fn open_stitches(&mut self, id: ObjectId, tool: Tool, document: &mut Document) -> bool {
        let design = &document.design;
        if design.object(id).is_none_or(|object| design.is_locked(object)) {
            return false;
        }
        let Ok(runs) = plan::stitches_in(&document.plan, design, id) else {
            return false;
        };
        self.let_go();
        document.select(&[id]);
        self.by_hand.on = Some(On {
            object: id,
            before: tool,
            runs,
            planned: document.planned(),
            held: None,
            picked: None,
            stale: false,
            under: false,
            edits: 0,
            shown: RefCell::new(None),
        });
        self.by_hand.wants = Some(Tool::Nodes);
        true
    }

    /// Puts the stitches away. `back`: the tool there was when they
    /// were opened is asked for again (not where another was taken in
    /// hand, which is what put them away).
    pub(crate) fn close_stitches(&mut self, document: &mut Document, back: bool) {
        let Some(on) = self.by_hand.on.take() else {
            return;
        };
        if on.held.is_some() {
            document.settle();
        }
        if back {
            self.by_hand.wants = Some(on.before);
        }
    }

    /// Whether the object in hand has stitches set by hand: there's
    /// something for Reset Stitches to give back.
    pub(crate) fn stitches_set(&self, document: &Document) -> bool {
        (self.sets_stitches())
            .and_then(|id| document.design.object(id))
            .is_some_and(|object| object.stitches.is_some())
    }

    /// Reset Stitches: the object is the engine's to sew again, as its
    /// outline and its settings say. One change.
    pub(crate) fn reset_stitches(&mut self, document: &mut Document) {
        let Some(on) = &mut self.by_hand.on else {
            return;
        };
        if on.held.take().is_some() {
            document.settle();
        }
        let id = on.object;
        document.change(|design| design.clear_stitches(id).then_some(()));
    }

    /// The stitches as they are in the design now, where it's been
    /// sewn again by something else since they were read (a change gone
    /// back over, a setting, an agent). False: they're put away, the
    /// object being gone, no longer the one picked, or no longer one
    /// whose stitches are set by hand.
    fn keep_up_stitches(&mut self, document: &mut Document) -> bool {
        let Some(on) = &mut self.by_hand.on else {
            return false;
        };
        let id = on.object;
        let still = document.selection() == [id]
            && (document.design.object(id)).is_some_and(|object| !document.design.is_locked(object));
        if still && document.planned() == on.planned {
            return true;
        }
        let read = still.then(|| plan::stitches_in(&document.plan, &document.design, id).ok());
        match read.flatten() {
            Some(runs) => {
                on.runs = runs;
                on.planned = document.planned();
                on.held = None;
                on.picked = None;
                on.stale = false;
                on.edits += 1;
                true
            }
            None => {
                self.close_stitches(document, true);
                false
            }
        }
    }

    /// Does what the pointer and the keys ask while an object's
    /// stitches are set by hand: a needle point pressed and dragged
    /// goes where it's taken; a press away from the object, or Escape,
    /// puts the stitches away. Changes are gone back over and made
    /// again as ever; Delete takes nothing away.
    pub(crate) fn edit_stitches(&mut self, ui: &Ui, response: &Response, document: &mut Document) {
        // (A field that's being typed in has the keys, and so has
        // something waiting for an answer.)
        let theirs = ui
            .ctx()
            .memory(|memory| memory.focused().is_some() || memory.top_modal_layer().is_some());
        // (With the menu over the cloth open, the keys and the press
        // that closes it are the menu's.)
        let menus = self.menu_has_press(ui, Tool::Nodes);
        if !theirs && !self.menu_open() {
            let pressed = |modifiers: Modifiers, key: Key| ui.input_mut(|input| input.consume_key(modifiers, key));
            // (The one with Shift first: without it, it's the other's too.)
            let redo = pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
            let undo = pressed(Modifiers::COMMAND, Key::Z);
            // (Not the object's to be taken away by, here: the needle
            // point's that's picked.)
            if pressed(Modifiers::NONE, Key::Delete) | pressed(Modifiers::NONE, Key::Backspace) {
                self.take_stitch_out(document);
            }
            if pressed(Modifiers::NONE, Key::Escape) {
                self.close_stitches(document, true);
                return;
            }
            if redo || undo {
                self.let_stitch_go(document);
                if redo {
                    self.redo(document);
                } else {
                    self.undo(document);
                }
            }
        }
        if !self.keep_up_stitches(document) {
            return;
        }
        let (stream, down, space) = ui.input(|input| {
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
            (stream, input.pointer.primary_down(), input.key_down(Key::Space))
        });
        // (Pressed and let go within the one frame, it's a click.)
        let ours = response.is_pointer_button_down_on() || response.clicked();
        for did in stream {
            match did {
                Did::Press(at) => {
                    if ours && !space && !menus && self.view.contains(at) && !self.press_stitch(at, document) {
                        return;
                    }
                }
                Did::Move(at) => self.drag_stitch(at),
                Did::Release(at) => {
                    self.drag_stitch(at);
                    self.sew_stitches(document);
                    self.let_stitch_go(document);
                }
            }
        }
        if !down {
            // Let go of out of sight.
            self.sew_stitches(document);
            self.let_stitch_go(document);
        }
        self.sew_stitches(document);
        let hover = response.hover_pos().filter(|at| self.view.contains(*at));
        if let Some(at) = hover.filter(|_| !space) {
            let held = (self.by_hand.on.as_ref()).is_some_and(|on| on.held.is_some());
            ui.ctx().set_cursor_icon(if held {
                CursorIcon::Grabbing
            } else if self.stitch_at(at).is_some() {
                CursorIcon::Grab
            } else {
                CursorIcon::Default
            });
        }
    }

    /// A press on the cloth: the needle point there is picked, and
    /// held; with none there, on the object, none is picked; away from
    /// it, the stitches are put away. False, where they were.
    fn press_stitch(&mut self, at: Pos2, document: &mut Document) -> bool {
        let taken = self.stitch_at(at);
        let (p, reach) = (self.place(at), self.pick_reach());
        let Some(on) = &mut self.by_hand.on else {
            return false;
        };
        if on.held.is_some() {
            return true;
        }
        on.picked = taken.map(|(run, point, _)| (run, point));
        if let Some((run, point, was)) = taken {
            on.held = Some(Held {
                run,
                point,
                pressed: at,
                was,
                dragged: false,
            });
            return true;
        }
        // (On the object: within the box round its outline and its
        // stitches.)
        let mut on_it = (document.design.object(on.object)).is_some_and(|object| {
            let bounds = object.bounds().inflated(reach);
            bounds.contains(p)
        });
        on_it |= (on.runs.iter())
            .flat_map(|run| run.points.iter())
            .any(|other| other.distance(p) <= reach);
        if !on_it {
            self.close_stitches(document, true);
            return false;
        }
        true
    }

    /// The point held goes as far as the pointer has since it pressed.
    fn drag_stitch(&mut self, at: Pos2) {
        let Some(mut held) = self.by_hand.on.as_ref().and_then(|on| on.held) else {
            return;
        };
        held.dragged |= (at - held.pressed).length() >= DRAGGED;
        let to = held.was + (self.place(at) - self.place(held.pressed));
        let Some(on) = &mut self.by_hand.on else {
            return;
        };
        on.held = Some(held);
        if !held.dragged {
            return;
        }
        if let Some(point) = (on.runs.get_mut(held.run)).and_then(|run| run.points.get_mut(held.point))
            && *point != to
        {
            *point = to;
            on.stale = true;
            on.edits += 1;
        }
    }

    /// The design sewn with the stitches as they are here, where the
    /// point held has been taken somewhere since: tried out, to be kept
    /// when it's let go.
    fn sew_stitches(&mut self, document: &mut Document) {
        let Some(on) = (self.by_hand.on.as_mut()).filter(|on| on.stale) else {
            return;
        };
        on.stale = false;
        let (id, runs) = (on.object, on.runs.clone());
        document.try_out(|design| {
            let _ = design.set_stitches(id, runs);
        });
        on.planned = document.planned();
    }

    /// The point held is let go: where it was dragged to, the object is
    /// sewn so from now on, one change.
    fn let_stitch_go(&mut self, document: &mut Document) {
        let Some(on) = &mut self.by_hand.on else {
            return;
        };
        if on.held.take().is_some_and(|held| held.dragged) {
            document.settle();
        }
    }

    /// Whether a needle point's own menu can be had: an object's
    /// stitches are being set by hand, and no point is held.
    pub(crate) fn stitch_menu_may(&self) -> bool {
        (self.by_hand.on.as_ref()).is_some_and(|on| on.held.is_none())
    }

    /// The menu asked for at a place on the screen: the needle point
    /// there is the one picked, and with none there, none is.
    pub(crate) fn stitch_menu_at(&mut self, at: Pos2) {
        let taken = self.stitch_at(at).map(|(run, point, _)| (run, point));
        if let Some(on) = &mut self.by_hand.on {
            on.picked = taken;
        }
    }

    /// What a needle point's menu has to say of itself: whether there's
    /// a point picked to put another beside, whether it can be taken
    /// out, and whether what's under the stitching on top shows.
    pub(crate) fn stitch_menu_shows(&self) -> (bool, bool, bool) {
        let Some(on) = &self.by_hand.on else {
            return (false, false, false);
        };
        let run = on
            .picked
            .and_then(|(run, point)| on.runs.get(run).filter(|sewn| point < sewn.points.len()));
        // (A length of thread keeps the two points it's a stitch with.)
        (run.is_some(), run.is_some_and(|sewn| sewn.points.len() > 2), on.under)
    }

    /// Does what a needle point's menu was asked.
    pub(crate) fn stitch_menu_asked(&mut self, asked: MenuAsked, document: &mut Document) {
        match asked {
            MenuAsked::Before => self.put_stitch_in(false, document),
            MenuAsked::After => self.put_stitch_in(true, document),
            MenuAsked::Delete => self.take_stitch_out(document),
            MenuAsked::Underlay => {
                if let Some(on) = &mut self.by_hand.on {
                    on.under = !on.under;
                    // (One picked that's out of sight now isn't picked.)
                    let hidden = |(run, point): (usize, usize)| {
                        (on.runs.get(run)).is_none_or(|sewn| sewn.layer_at(point) != Layer::Top)
                    };
                    if !on.under && on.picked.is_some_and(hidden) {
                        on.picked = None;
                    }
                }
            }
            MenuAsked::Done => self.close_stitches(document, true),
        }
    }

    /// The object sewn with the stitches as `runs` has them, one
    /// change, and they're the ones here, with `picked` the point
    /// picked.
    fn set_stitches_to(&mut self, runs: Vec<StitchRun>, picked: Option<(usize, usize)>, document: &mut Document) {
        let Some(on) = &mut self.by_hand.on else {
            return;
        };
        if on.held.take().is_some_and(|held| held.dragged) {
            document.settle();
        }
        let (id, sewn) = (on.object, runs.clone());
        if document.change(|design| design.set_stitches(id, sewn).ok()).is_some() {
            on.runs = runs;
            on.planned = document.planned();
            on.picked = picked;
            on.stale = false;
            on.edits += 1;
        }
    }

    /// A needle point more, before the one picked or after it: half
    /// way along the stitch between it and the next that way, or, of
    /// the first or the last of a length of thread, half a stitch
    /// further out along it. It's the one picked then. One change.
    fn put_stitch_in(&mut self, after: bool, document: &mut Document) {
        let Some(on) = &self.by_hand.on else {
            return;
        };
        let Some((run, point)) = on.picked else {
            return;
        };
        let Some(points) = on.runs.get(run).map(|sewn| &sewn.points) else {
            return;
        };
        let Some(&here) = points.get(point) else {
            return;
        };
        let (next, back) = match after {
            true => (points.get(point + 1), point.checked_sub(1).and_then(|i| points.get(i))),
            false => (point.checked_sub(1).and_then(|i| points.get(i)), points.get(point + 1)),
        };
        let at = match (next, back) {
            (Some(next), _) => here + (*next - here) * 0.5,
            (None, Some(back)) => here + (here - *back) * 0.5,
            (None, None) => return,
        };
        let to = if after { point + 1 } else { point };
        let mut stitches = Stitches {
            runs: on.runs.clone(),
            ..Stitches::default()
        };
        if stitches.insert_point(run, to, at) {
            self.set_stitches_to(stitches.runs, Some((run, to)), document);
        }
    }

    /// The needle point picked taken out, the stitches either side of
    /// it one stitch: one change, and none is picked. Not of a length
    /// of thread's last two.
    fn take_stitch_out(&mut self, document: &mut Document) {
        if !self.stitch_menu_shows().1 {
            return;
        }
        let Some(on) = &self.by_hand.on else {
            return;
        };
        let Some((run, point)) = on.picked else {
            return;
        };
        let mut stitches = Stitches {
            runs: on.runs.clone(),
            ..Stitches::default()
        };
        if stitches.remove_point(run, point) {
            self.set_stitches_to(stitches.runs, None, document);
        }
    }

    /// The needle point a place on the screen is on: the nearest of
    /// those that show, within reach. Which run it's of, which of its
    /// points, and where it is.
    fn stitch_at(&self, at: Pos2) -> Option<(usize, usize, Point)> {
        let (p, reach) = (self.place(at), self.mm(REACH));
        (self.stitch_points().into_iter())
            .map(|shown| (shown, shown.2.distance(p)))
            .filter(|(_, far)| *far <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(shown, _)| shown)
    }

    /// The needle points that show: those of the stitching on top, the
    /// underlay and the thread carried out of sight staying as they
    /// are unless they're asked for too; and of those nearer one
    /// another than [`APART`] on the screen, the first sewn, with the
    /// one picked besides. Worked out
    /// once for the stitches as they are and the cloth as far in as
    /// it's shown.
    fn stitch_points(&self) -> Vec<(usize, usize, Point)> {
        let Some(on) = &self.by_hand.on else {
            return Vec::new();
        };
        let picked = on.picked;
        let of = (on.edits, self.scale().to_bits(), picked, on.under);
        if let Some(shown) = (on.shown.borrow().as_ref()).filter(|shown| shown.of == of) {
            return shown.points.clone();
        }
        let apart = self.mm(APART);
        let cell = |p: Point| ((p.x / apart).floor() as i64, (p.y / apart).floor() as i64);
        // (Those of the stitching on top are told from one another, and
        // those under it from one another: the ones under, sewn first,
        // don't hide the ones on top.)
        let mut there: HashMap<(bool, i64, i64), Vec<Point>> = HashMap::new();
        let mut points = Vec::new();
        let under = on.under;
        // (The one picked shows whatever's near it, and hides none of
        // the others: which of them show doesn't change as one's picked.)
        let first = picked.and_then(|(run, point)| Some((run, point, *on.runs.get(run)?.points.get(point)?)));
        points.extend(first);
        let rest = (on.runs.iter().enumerate()).flat_map(|(run, sewn)| {
            (sewn.sewn().enumerate())
                .filter(move |(_, (_, layer))| under || *layer == Layer::Top)
                .map(move |(point, (p, layer))| (run, point, p, layer == Layer::Top))
        });
        let rest = rest.filter(|(run, point, ..)| picked != Some((*run, *point)));
        for (run, point, p, top) in rest {
            let (x, y) = cell(p);
            let crowded = (-1..=1)
                .flat_map(|across| (-1..=1).map(move |down| (top, x + across, y + down)))
                .filter_map(|near| there.get(&near))
                .any(|others| others.iter().any(|other| other.distance(p) < apart));
            if !crowded {
                there.entry((top, x, y)).or_default().push(p);
                points.push((run, point, p));
            }
        }
        *on.shown.borrow_mut() = Some(Shown {
            of,
            points: points.clone(),
        });
        points
    }

    /// The object whose stitches are being set by hand, with where each
    /// of its needle points that show is, mm.
    pub(crate) fn stitches_shown(&self) -> Option<(ObjectId, Vec<Point>)> {
        let id = self.sets_stitches()?;
        Some((id, self.stitch_points().into_iter().map(|(_, _, p)| p).collect()))
    }

    /// Draws the stitches being set by hand over the object: its own
    /// outline dashed, a thin line along the thread of the stitching on
    /// top, and a dot at each needle point that shows, the one picked
    /// in a color of its own.
    pub(crate) fn stitches_overlay(&self, painter: &Painter, document: &Document) {
        let Some(on) = &self.by_hand.on else {
            return;
        };
        let Some(object) = document.design.object(on.object) else {
            return;
        };
        let under = Color32::from_rgb(object.thread.r, object.thread.g, object.thread.b);
        let blue = theme::over_thread(under);
        let room = painter.clip_rect();
        for (line, closed) in &document.own_line(on.object).lines {
            let points: Vec<Pos2> = line.iter().map(|p| self.spot(*p)).collect();
            let stroke = Stroke::new(OUTLINE.0, blue);
            crate::work::dashes(painter, &points, *closed, room, stroke, OUTLINE.1, OUTLINE.2);
        }
        let line = Stroke::new(ALONG, along(under));
        let mut shapes = Vec::new();
        for run in &on.runs {
            let mut last: Option<Pos2> = None;
            for (p, layer) in run.sewn() {
                if layer != Layer::Top && !on.under {
                    last = None;
                    continue;
                }
                let at = self.spot(p);
                if let Some(from) = last
                    && room.intersects(Rect::from_two_pos(from, at))
                {
                    let line = match layer {
                        Layer::Top => line,
                        _ => Stroke::new(line.width, line.color.gamma_multiply(UNDER)),
                    };
                    shapes.push(Shape::line_segment([from, at], line));
                }
                last = Some(at);
            }
        }
        let near = room.expand(PICKED_POINT + RING);
        let mut over = None;
        for (run, point, p) in self.stitch_points() {
            let at = self.spot(p);
            if !near.contains(at) {
                continue;
            }
            if on.picked == Some((run, point)) {
                over = Some(at);
                continue;
            }
            // (What's under the stitching on top is fainter.)
            let top = on.runs.get(run).is_none_or(|sewn| sewn.layer_at(point) == Layer::Top);
            let share = if top { 1.0 } else { UNDER };
            shapes.push(Shape::circle_filled(at, POINT, Color32::WHITE.gamma_multiply(share)));
            let ring = Stroke::new(RING, blue.gamma_multiply(share));
            shapes.push(Shape::circle_stroke(at, POINT, ring));
        }
        if let Some(at) = over {
            shapes.push(Shape::circle_filled(at, PICKED_POINT, PICKED));
            shapes.push(Shape::circle_stroke(
                at,
                PICKED_POINT,
                Stroke::new(RING, Color32::WHITE),
            ));
        }
        painter.extend(shapes);
    }
}

/// The bar under the cloth while an object's stitches are set by hand:
/// what to do, then Reset Stitches (waiting, with none set by hand) and
/// Done. What was pressed.
pub(crate) fn bar(ctx: &egui::Context, view: Rect, set: bool) -> Option<Asked> {
    if !view.is_positive() {
        return None;
    }
    let said = words();
    let colors = theme::palette(ctx);
    let mut asked = None;
    egui::Area::new(egui::Id::unique("stitches-by-hand-bar"))
        .order(egui::Order::Middle)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(pos2(view.center().x, view.bottom() - FROM_EDGE))
        .constrain_to(view)
        .show(ctx, |ui| {
            settings_bar::frame(colors).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    let words = egui::RichText::new(said.drag_needle_points)
                        .font(theme::regular(13.0))
                        .color(colors.text);
                    let wide = (view.width() - 320.0).clamp(140.0, 360.0);
                    ui.allocate_ui(vec2(wide, 0.0), |ui| {
                        ui.add(egui::Label::new(words).wrap().selectable(false));
                    });
                    if widgets::capsule(ui, said.reset_stitches, false, set).clicked() {
                        asked = Some(Asked::Reset);
                    }
                    if widgets::capsule(ui, said.done, true, true).clicked() {
                        asked = Some(Asked::Done);
                    }
                });
            });
        });
    asked
}
