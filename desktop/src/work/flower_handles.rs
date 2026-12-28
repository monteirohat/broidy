//! The handles a flower picked has on the cloth (since 0.3.16).
//!
//! With Select in hand and one flower picked whole, large enough on the
//! screen (its head 36 points across the smaller way, as an eye must be
//! to have its own), small handles on it each set one thing it's made
//! as: how large its head is, about its middle (a square on its edge, up
//! and right, as the frame's corners resize); how long its petals are (a
//! diamond where the first one begins, along it); how large its center
//! is (a diamond on its edge, across it from the petal's) and where it
//! is (a sight in its middle, as where an eye looks); how long its stem
//! is (a diamond at its foot) and how it bows (a diamond half way down
//! it, across it). A diamond goes along a line, as where a satin's
//! columns meet; the sight goes anywhere. The stem's only with a stem,
//! the center's only with a center. Each is white, edged in a line 1
//! wide in the cloth's blue (the pale one over a thread near it), with a
//! dot of it at the point it's at, as a ball in a corner is; the sight
//! is an eye's, its lines alone.
//!
//! Dragged, the flower is made again as it goes, from the flower as it
//! was pressed, set as far as the handle's been taken and held to what
//! the Stitch panel sets it between ([`Flower::handled`]): the panel says
//! so as it's dragged. Let go, it's one change. While one's dragged it
//! alone shows, the line it goes along dashed, and what it sets is said
//! beside the pointer, as it is over one before it's pressed. Of handles
//! that would crowd each other on the screen, those further out show
//! ([`FlowerHandle::ALL`]), the others as it's shown larger.
//!
//! A flower set by its handles is a flower still: it's set as the panel
//! sets it, never changed part by part.
//!
//! The petal the Stitch panel's One Petal sets by itself (since 0.4.0)
//! is outlined, under the handles: its line, 1 wide, in the blue that's
//! told from its thread, with the arrow in hand and the flower picked
//! whole, the section open and the petal made.

use super::{DRAGGED, GRAB, Gesture, color, dashes, said_beside, stretches};
use crate::canvas::Canvas;
use crate::document::Document;
use crate::stitch::percent;
use crate::theme;
use crate::tools::Tool;
use crate::unit::Unit;
use crate::words::words;
use broidy_engine::geom::{FLATTEN_TOLERANCE, Point};
use broidy_engine::model::{Flower, FlowerHandle, GroupId, ObjectId, SmartKind};
use eframe::egui::{self, Color32, CursorIcon, Painter, Pos2, Shape, Stroke, StrokeKind, Ui, Vec2, vec2};

/// How large on the screen a flower's head is at the least, the smaller
/// way, to have handles.
const LEAST: f32 = 36.0;
/// How near a press takes a handle, and how far apart two are on the
/// screen at the least to both show.
const REACH: f32 = 8.0;
const APART: f32 = 16.0;
/// How wide each is drawn: the head's square, a diamond, and the dot in
/// the middle of each. (A diamond at the stem's foot just meets the
/// frame's handle under it.) The center's sight is as an eye's: its
/// ring, and its ticks out from it.
const SQUARE: f32 = 9.0;
const DIAMOND: f32 = 9.0;
const DOT: f32 = 3.0;
const SIGHT: f32 = 14.0;
const TICK: f32 = 4.0;
/// The line a handle held goes along, dashed: its dashes and the gaps
/// between them.
const DASH: (f32, f32) = (4.0, 3.0);

/// A handle of the flower picked, held.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Held {
    group: GroupId,
    /// The flower as it was set when the handle was pressed: it's made
    /// again from that, as far as the handle's been taken.
    was: Flower,
    which: FlowerHandle,
    /// How far the handle was from where it was pressed, on the cloth.
    grab: Point,
    /// Where it was pressed, on the screen; where the pointer is, on the
    /// cloth.
    pressed: Pos2,
    to: Point,
    dragged: bool,
}

impl Held {
    /// The flower as the handle sets it where it's been taken.
    fn set(&self) -> Flower {
        self.was.handled(self.which, self.to + self.grab)
    }

    /// Whether it's been dragged: the flower tried out set another way.
    pub(super) fn dragged(&self) -> bool {
        self.dragged
    }

    /// The pointer's at `at` on the screen, `to` on the cloth.
    pub(super) fn drag(&mut self, at: Pos2, to: Point) {
        self.dragged |= (at - self.pressed).length() >= DRAGGED;
        self.to = to;
    }
}

/// The flower picked whose handles show: its group, how it's set, and
/// each handle that shows with where it is on the cloth.
struct Shown {
    group: GroupId,
    flower: Flower,
    handles: Vec<(FlowerHandle, Point)>,
}

impl Canvas {
    /// The flower picked, with its handles that show: with the arrow in
    /// hand, a flower picked whole and nothing else, its head large
    /// enough on the screen, nothing else held, no nodes showing, no words
    /// typed and no stitches open to set by hand. While one's held, that
    /// one alone; else each that isn't too near one before it.
    fn flower_shown(&self, document: &Document, tool: Tool) -> Option<Shown> {
        let free = matches!(self.work.gesture, Gesture::None | Gesture::Flowering(_));
        if tool != Tool::Select
            || !free
            || self.work.shown.is_some()
            || self.work.typing.is_some()
            || self.sets_stitches().is_some()
        {
            return None;
        }
        let (group, flower) = crate::flower_panel::picked_flower(document)?;
        if flower.width.min(flower.height) < self.mm(LEAST) {
            return None;
        }
        let mut shown: Vec<(FlowerHandle, Point)> = Vec::new();
        for (which, at) in flower.handles() {
            let room = match &self.work.gesture {
                Gesture::Flowering(held) => which == held.which,
                _ => (shown.iter()).all(|(_, other)| self.spot(*other).distance(self.spot(at)) >= APART),
            };
            if room {
                shown.push((which, at));
            }
        }
        Some(Shown {
            group,
            flower,
            handles: shown,
        })
    }

    /// The handles of the flower picked that show: which each is, and
    /// where it is on the cloth.
    pub(crate) fn flower_handles(&self, document: &Document, tool: Tool) -> Vec<(FlowerHandle, Point)> {
        (self.flower_shown(document, tool)).map_or_else(Vec::new, |shown| shown.handles)
    }

    /// The handle of the flower picked a press at `at` on the screen
    /// takes, with whose it is, how it's set and where the handle is: the
    /// nearest, within reach, where no handle of the frame round it is
    /// nearer. (The stem's foot is near the middle of the frame's foot.)
    fn flower_handle_at(
        &self,
        at: Pos2,
        document: &Document,
        tool: Tool,
    ) -> Option<(GroupId, Flower, FlowerHandle, Point)> {
        let Shown { group, flower, handles } = self.flower_shown(document, tool)?;
        let (which, handle, far) = (handles.into_iter())
            .map(|(which, handle)| (which, handle, self.spot(handle).distance(at)))
            .filter(|(_, _, far)| *far <= REACH)
            .min_by(|a, b| a.2.total_cmp(&b.2))?;
        let framed = (document.extent()).is_some_and(|frame| {
            (self.handles(frame, !document.keeps_proportions()).iter())
                .map(|(_, on)| on.distance(at))
                .any(|near| near <= GRAB && near < far)
        });
        (!framed).then_some((group, flower, which, handle))
    }

    /// A press at `at` on the screen, `p` on the cloth, on a handle of
    /// the flower picked: it's held.
    pub(super) fn flower_press(&self, at: Pos2, p: Point, document: &Document, tool: Tool) -> Option<Gesture> {
        let (group, was, which, handle) = self.flower_handle_at(at, document, tool)?;
        Some(Gesture::Flowering(Box::new(Held {
            group,
            was,
            which,
            grab: handle - p,
            pressed: at,
            to: p,
            dragged: false,
        })))
    }

    /// Which handle of the flower picked the pointer's over, kept for
    /// what's said of it.
    pub(super) fn flower_hover(&mut self, hover: Option<Pos2>, document: &Document, tool: Tool) {
        self.work.flower_hover = hover
            .and_then(|at| self.flower_handle_at(at, document, tool))
            .map(|(_, _, which, _)| which);
    }

    /// The flower as the handle held sets it, made again where it's
    /// moved; and a frame more, for the panel, drawn before the cloth, to
    /// say so with the pointer held still.
    pub(super) fn flower_try(&self, ui: &Ui, document: &mut Document) {
        let Gesture::Flowering(held) = &self.work.gesture else {
            return;
        };
        if !held.dragged {
            return;
        }
        let (group, set) = (held.group, held.set());
        let now = (document.design.smart(group)).and_then(|smart| smart.of.flower());
        if now == Some(&set) {
            return;
        }
        ui.ctx().request_repaint();
        document.try_out(|design| {
            design.set_smart(group, SmartKind::Flower(set));
        });
    }

    /// A handle let go of: however far it was dragged, one change.
    /// (Clicked and not dragged, nothing's changed.)
    pub(super) fn flower_let_go(&self, held: &Held, document: &mut Document) {
        if held.dragged {
            let (group, set) = (held.group, held.set());
            document.try_out(|design| {
                design.set_smart(group, SmartKind::Flower(set));
            });
            document.settle();
        }
    }

    /// What the pointer looks like over a handle of the flower picked, or
    /// holding one: the way it goes (the center's middle, a hand).
    pub(super) fn flower_cursor(&self, at: Pos2, document: &Document, tool: Tool) -> Option<CursorIcon> {
        let (flower, which, held) = match &self.work.gesture {
            Gesture::Flowering(held) => (held.was.clone(), held.which, true),
            _ => {
                let (_, flower, which, _) = self.flower_handle_at(at, document, tool)?;
                (flower, which, false)
            }
        };
        if which == FlowerHandle::CenterAt {
            return Some(if held { CursorIcon::Grabbing } else { CursorIcon::Grab });
        }
        let reach = flower.handle_reach(which);
        let (from, to) = (reach.first()?, reach.last()?);
        Some(resizing(self.spot(*to) - self.spot(*from)))
    }

    /// What's said beside the pointer over a handle of the flower picked,
    /// and holding one: what it sets; dragged, and what to.
    pub(crate) fn flower_said(&self, document: &Document, tool: Tool, unit: Unit) -> Option<String> {
        match &self.work.gesture {
            Gesture::Flowering(held) if held.dragged => {
                let said = value(&held.set(), held.which, unit);
                Some(format!("{} · {said}", name(held.which)))
            }
            Gesture::Flowering(held) => Some(name(held.which).to_string()),
            _ => {
                let which = self.work.flower_hover?;
                (self.flower_handles(document, tool).iter())
                    .any(|(shown, _)| *shown == which)
                    .then(|| name(which).to_string())
            }
        }
    }

    /// The petal of the flower picked that the Stitch panel sets by
    /// itself, outlined: its object. None, with no flower picked whole,
    /// another tool in hand, the nodes showing or words typed, or the
    /// petal not made (since 0.4.0).
    pub(crate) fn petal_outlined(&self, document: &Document, tool: Tool) -> Option<ObjectId> {
        let (group, key) = self.work.petal.as_ref()?;
        if tool != Tool::Select || self.work.shown.is_some() || self.work.typing.is_some() {
            return None;
        }
        let (picked, _) = crate::flower_panel::picked_flower(document)?;
        let smart = document.design.smart(*group).filter(|_| picked == *group)?;
        (smart.parts.iter()).find_map(|part| (part.part == *key).then_some(part.id))
    }

    /// The handles of the flower picked that show; the line the one held
    /// goes along, dashed; and what's said of the one the pointer's over
    /// or holds, beside it. Under them, the petal set by itself in the
    /// panel, outlined.
    pub(super) fn flower_overlay(
        &self,
        painter: &Painter,
        document: &Document,
        tool: Tool,
        hover: Option<Pos2>,
        unit: Unit,
    ) {
        let outlined = self.petal_outlined(document, tool);
        if let Some(petal) = outlined.and_then(|id| document.design.object(id)) {
            let line = Stroke::new(1.0, theme::over_thread(color(petal.thread)));
            for flat in petal.path.flatten(FLATTEN_TOLERANCE) {
                let points: Vec<Pos2> = flat.points.iter().map(|p| self.spot(*p)).collect();
                stretches(painter, &points, flat.closed, line);
            }
        }
        let Some(Shown { flower, handles, .. }) = self.flower_shown(document, tool) else {
            return;
        };
        let dragged = matches!(&self.work.gesture, Gesture::Flowering(held) if held.dragged);
        for (which, at) in handles {
            // (In the blue that's told from the thread it's on.)
            let under = match which {
                FlowerHandle::Head | FlowerHandle::Petal => flower.petal_thread.color,
                FlowerHandle::CenterSize | FlowerHandle::CenterAt => flower.center_thread.color,
                FlowerHandle::StemEnd | FlowerHandle::StemCurve => flower.stem_thread.color,
            };
            let line = Stroke::new(1.0, theme::over_thread(color(under)));
            if dragged {
                let reach: Vec<Pos2> = (flower.handle_reach(which).into_iter()).map(|p| self.spot(p)).collect();
                let (dash, gap) = DASH;
                dashes(
                    painter,
                    &reach,
                    which == FlowerHandle::CenterAt,
                    self.view,
                    line,
                    dash,
                    gap,
                );
            }
            drawn(painter, which, self.spot(at), line);
        }
        let pointer = match &self.work.gesture {
            Gesture::Flowering(held) => Some(self.spot(held.to)),
            _ => hover,
        };
        if let (Some(pointer), Some(said)) = (pointer, self.flower_said(document, tool, unit)) {
            said_beside(painter, pointer, said);
        }
    }
}

/// A handle drawn at `at` on the screen: the head's a square, as the
/// frame's corners that resize; where the center is, a sight, as where an
/// eye looks, that goes anywhere; the rest, which go along a line, a
/// diamond, as where a satin's columns meet. White, edged, and a dot at
/// the point each is at (the sight, its lines alone).
fn drawn(painter: &Painter, which: FlowerHandle, at: Pos2, line: Stroke) {
    let paper = Color32::WHITE;
    match which {
        FlowerHandle::Head => {
            let square = egui::Rect::from_center_size(at, Vec2::splat(SQUARE));
            painter.rect(square, 0.0, paper, line, StrokeKind::Middle);
        }
        FlowerHandle::CenterAt => {
            let ring = SIGHT / 2.0;
            painter.circle_stroke(at, ring, line);
            for way in [vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0), vec2(0.0, -1.0)] {
                painter.line_segment([at + way * ring, at + way * (ring + TICK)], line);
            }
        }
        FlowerHandle::Petal | FlowerHandle::CenterSize | FlowerHandle::StemEnd | FlowerHandle::StemCurve => {
            let half = DIAMOND / 2.0;
            let corners = vec![
                at - vec2(0.0, half),
                at + vec2(half, 0.0),
                at + vec2(0.0, half),
                at - vec2(half, 0.0),
            ];
            painter.add(Shape::convex_polygon(corners, paper, line));
        }
    }
    painter.circle_filled(at, DOT / 2.0, line.color);
}

/// The pointer that resizes along a way on the screen: level or upright
/// within about an eighth of a half turn, else slanting as it goes.
fn resizing(way: Vec2) -> CursorIcon {
    // (The tangent of 22.5°.)
    const SLANT: f32 = 0.414;
    let (across, down) = (way.x.abs(), way.y.abs());
    if down <= across * SLANT {
        CursorIcon::ResizeHorizontal
    } else if across <= down * SLANT {
        CursorIcon::ResizeVertical
    } else if (way.x > 0.0) == (way.y < 0.0) {
        CursorIcon::ResizeNeSw
    } else {
        CursorIcon::ResizeNwSe
    }
}

/// What a handle sets, in the language the app speaks.
fn name(which: FlowerHandle) -> &'static str {
    let theirs = &words().flower;
    match which {
        FlowerHandle::Head => theirs.head_size,
        FlowerHandle::Petal => theirs.petal_length,
        FlowerHandle::CenterSize => theirs.center_size,
        FlowerHandle::CenterAt => theirs.center_position,
        FlowerHandle::StemEnd => theirs.stem_length,
        FlowerHandle::StemCurve => theirs.stem_curve,
    }
}

/// What a handle has set a flower to, as the Stitch panel says it.
fn value(flower: &Flower, which: FlowerHandle, unit: Unit) -> String {
    let said = words();
    match which {
        FlowerHandle::Head => said.size(flower.width, flower.height, unit),
        FlowerHandle::Petal => percent(flower.petal_length * 100.0),
        FlowerHandle::CenterSize => percent(flower.center_size * 100.0),
        FlowerHandle::CenterAt => {
            let at = flower.center_offset;
            format!("{}, {}", percent(at.x * 100.0), percent(at.y * 100.0))
        }
        FlowerHandle::StemEnd => said.setting(flower.stem_length, 1, unit),
        FlowerHandle::StemCurve => percent(flower.stem_curve * 100.0),
    }
}
