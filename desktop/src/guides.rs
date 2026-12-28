//! A Flow Run's direction, set on the cloth: the guide lines its strokes
//! follow (the first of them a feather's stem), or the point they go
//! out from. It's on from the Stitch panel, with the arrow in hand.
//!
//! Guide lines: a drag across the cloth draws one, and the strokes
//! follow it from where it was begun; a point of one dragged bends it;
//! a click on one picks it, to be turned round or taken away (Delete).
//! Each ends in an arrowhead, the way strokes go along it. They're
//! never sewn.
//!
//! The point: dragged, or put where the cloth is clicked.

use crate::canvas::Canvas;
use crate::document::Document;
use crate::settings_bar;
use crate::theme;
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::{FLATTEN_TOLERANCE, Point};
use broidy_engine::model::{FlowStitch, Object, Stitch};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, Key, Modifiers, PointerButton, Pos2, Rect, Response, Shape, Stroke, StrokeKind,
    Ui, Vec2, pos2, vec2,
};

/// What the area of this bar under the cloth goes by: what's in it is
/// told by that, where the screen is listed for a teacher.
pub(crate) const AREA: &str = "flow-guides-bar";

/// The lines' color, over any thread: yellow, on a darker shade.
const LINE: Color32 = Color32::from_rgb(255, 200, 60);
/// How near a point or a line is taken, on the screen.
const NEAR: f32 = 10.0;
/// How far a press is dragged before it's a drag and not a click.
const LEAST: f32 = 8.0;
/// How far the bar keeps from the foot of the work area.
const FROM_EDGE: f32 = 16.0;
/// How far a line kept may stray from the one drawn, on the screen and
/// on the cloth (mm) at least.
const TRUE_TO: (f32, f64) = (3.0, 0.2);

/// What was pressed on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Grip {
    /// A point of a guide line: which line, which point.
    Point(usize, usize),
    /// The point strokes go from.
    Centre,
    /// The cloth.
    Cloth,
}

/// What's held with the tool.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Held {
    /// Where it was pressed, on the screen.
    from: Pos2,
    grip: Grip,
    /// It's been dragged far enough to be a drag.
    moved: bool,
}

/// What a flow has to set on the cloth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Led {
    Guides,
    Centre,
}

/// The tool, on one design's cloth.
#[derive(Default)]
pub(crate) struct Guides {
    /// It's on.
    pub(crate) on: bool,
    held: Option<Held>,
    /// The guide line that's picked.
    picked: Option<usize>,
    /// The line being drawn, on the screen.
    trail: Vec<Pos2>,
}

impl Guides {
    /// The tool turned on or off, with nothing held.
    pub(crate) fn turned(on: bool) -> Guides {
        Guides {
            on,
            ..Guides::default()
        }
    }
}

/// What the bar asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    Done,
    Reverse,
    Delete,
}

/// The flow in hand, and what of it is set on the cloth.
fn led(document: &Document) -> Option<(&Object, &FlowStitch, Led)> {
    let object = document.led_flow()?;
    let Stitch::Flow(flow) = &object.stitch else {
        return None;
    };
    let what = if flow.takes_guides() { Led::Guides } else { Led::Centre };
    Some((object, flow, what))
}

/// Where the point strokes go from is: where it was put, or the middle
/// of the shape.
fn centre(object: &Object, flow: &FlowStitch) -> Point {
    flow.centre.unwrap_or(object.bounds().center())
}

impl Canvas {
    /// The guide line picked, of the flow in hand.
    pub(crate) fn guide_picked(&self, document: &Document) -> Option<usize> {
        let (_, flow, what) = led(document)?;
        (self.guides.picked).filter(|which| what == Led::Guides && *which < flow.guides.len())
    }

    /// Takes the guide line picked away: one change. False, with none.
    pub(crate) fn delete_guide(&mut self, document: &mut Document) -> bool {
        let Some(which) = self.guide_picked(document) else {
            return false;
        };
        self.guides.picked = None;
        document.change_picked(|object| {
            if let Stitch::Flow(flow) = &mut object.stitch {
                flow.remove_guide(which);
            }
        })
    }

    /// Turns the guide line picked round: one change. False, with none.
    pub(crate) fn reverse_guide(&mut self, document: &mut Document) -> bool {
        let Some(which) = self.guide_picked(document) else {
            return false;
        };
        document.change_picked(|object| {
            if let Stitch::Flow(flow) = &mut object.stitch {
                flow.reverse_guides(Some(which));
            }
        })
    }

    /// The keys that are the tool's, heard before the cloth hears them:
    /// Delete takes the guide line picked away, where there the cloth
    /// would take the object.
    pub(crate) fn hear_guides(&mut self, ctx: &egui::Context, document: &mut Document) {
        if !self.guides.on || self.guide_picked(document).is_none() {
            return;
        }
        let away = ctx.input_mut(|input| {
            input.consume_key(Modifiers::NONE, Key::Delete) || input.consume_key(Modifiers::NONE, Key::Backspace)
        });
        if away {
            self.delete_guide(document);
        }
    }

    /// Whether the pointer holds a point of a guide line or the point
    /// strokes go from, or is drawing a guide.
    pub(crate) fn holds_guide(&self) -> bool {
        self.guides.held.is_some()
    }

    /// What's held of the flow's guides is given up (see
    /// [`Canvas::give_up`]): the guide being drawn isn't one. None, with
    /// nothing held; else whether a point had been dragged, the flow
    /// tried out with it elsewhere.
    pub(crate) fn drop_guide(&mut self) -> Option<bool> {
        let held = self.guides.held.take()?;
        self.guides.trail.clear();
        Some(held.moved && held.grip != Grip::Cloth)
    }

    /// Does what the pointer asks of the tool.
    pub(crate) fn edit_guides(&mut self, ui: &Ui, response: &Response, document: &mut Document) {
        let (stream, down, space) = ui.input(|input| {
            let stream: Vec<(Pos2, Option<bool>)> = (input.events.iter())
                .filter_map(|event| match event {
                    egui::Event::PointerMoved(at) => Some((*at, None)),
                    egui::Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        ..
                    } => Some((*pos, Some(*pressed))),
                    _ => None,
                })
                .collect();
            (stream, input.pointer.primary_down(), input.key_down(Key::Space))
        });
        // (Pressed and let go within the one frame, it's a click.)
        let ours = response.is_pointer_button_down_on() || response.clicked();
        for (at, pressed) in stream {
            match pressed {
                Some(true) => {
                    if ours && !space && self.view.contains(at) && self.guides.held.is_none() {
                        let grip = self.guide_grip_at(at, document);
                        if let Grip::Point(which, _) = grip {
                            self.guides.picked = Some(which);
                        }
                        self.guides.trail = vec![at];
                        self.guides.held = Some(Held {
                            from: at,
                            grip,
                            moved: false,
                        });
                    }
                }
                None => self.drag_guides(at, document),
                Some(false) => {
                    self.drag_guides(at, document);
                    self.let_go_of_guides(document, true);
                }
            }
        }
        if !down && self.guides.held.is_some() {
            // Let go of out of sight.
            self.let_go_of_guides(document, false);
        }
        let hover = response.hover_pos().filter(|at| self.view.contains(*at));
        if let Some(at) = hover.filter(|_| !space) {
            let held = self.guides.held.map(|held| held.grip);
            let over = held.is_none() && self.guide_grip_at(at, document) != Grip::Cloth;
            let on_line = held.is_none() && !over && self.guide_at(at, document).is_some();
            ui.ctx().set_cursor_icon(match (held, over || on_line) {
                (Some(Grip::Point(..) | Grip::Centre), _) => CursorIcon::Grabbing,
                (None, true) => CursorIcon::PointingHand,
                _ => CursorIcon::Crosshair,
            });
        }
    }

    /// What of the flow in hand a place on the screen is on: a point
    /// of one of its guide lines, the point its strokes go from, or
    /// neither.
    fn guide_grip_at(&self, at: Pos2, document: &Document) -> Grip {
        let Some((object, flow, what)) = led(document) else {
            return Grip::Cloth;
        };
        let near = |point: Point| (self.spot(point) - at).length();
        match what {
            Led::Centre if near(centre(object, flow)) <= NEAR => Grip::Centre,
            Led::Centre => Grip::Cloth,
            Led::Guides => (0..flow.guides.len())
                .flat_map(|which| {
                    (flow.guide_points(which).into_iter())
                        .enumerate()
                        .map(move |(index, point)| (which, index, point))
                })
                .map(|(which, index, point)| (which, index, near(point)))
                .filter(|(.., far)| *far <= NEAR)
                // (Of two as near, the picked line's.)
                .min_by(|a, b| {
                    let picked = |which: usize| self.guides.picked != Some(which);
                    a.2.total_cmp(&b.2).then(picked(a.0).cmp(&picked(b.0)))
                })
                .map_or(Grip::Cloth, |(which, index, _)| Grip::Point(which, index)),
        }
    }

    /// The guide line of the flow in hand that goes by a place on the
    /// screen.
    fn guide_at(&self, at: Pos2, document: &Document) -> Option<usize> {
        let (_, flow, what) = led(document)?;
        if what != Led::Guides {
            return None;
        }
        let place = self.place(at);
        let reach = self.mm(NEAR);
        (flow.guides.iter().enumerate())
            .filter_map(|(which, guide)| {
                let far = (guide.flatten(FLATTEN_TOLERANCE).iter())
                    .flat_map(|flat| flat.points.windows(2))
                    .map(|pair| broidy_engine::geom::distance_to_segment(place, pair[0], pair[1]).0)
                    .fold(f64::INFINITY, f64::min);
                (far <= reach).then_some((which, far))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(which, _)| which)
    }

    /// The pointer moved to `at` with something held: a point goes
    /// there, or the line being drawn goes on to there.
    fn drag_guides(&mut self, at: Pos2, document: &mut Document) {
        let Some(held) = &mut self.guides.held else {
            return;
        };
        held.moved |= (at - held.from).length() >= LEAST;
        let held = *held;
        if !held.moved || led(document).is_none() {
            return;
        }
        let to = self.place(at);
        match held.grip {
            Grip::Point(which, index) => document.adjust_picked(|object| {
                if let Stitch::Flow(flow) = &mut object.stitch {
                    flow.drag_guide(which, index, to);
                }
            }),
            Grip::Centre => document.adjust_picked(|object| {
                if let Stitch::Flow(flow) = &mut object.stitch {
                    flow.centre = Some(to);
                }
            }),
            Grip::Cloth => {
                if self.guides.trail.last().is_none_or(|last| (*last - at).length() >= 1.0) {
                    self.guides.trail.push(at);
                }
            }
        }
    }

    /// What was held is let go. A point dragged was one change; a line
    /// drawn is one more guide, picked. A click with no flow in hand
    /// picks what's under it; on a guide line, picks that; and where
    /// it's the point that's set, puts it there. (`clicked`: not let
    /// go of out of sight.)
    fn let_go_of_guides(&mut self, document: &mut Document, clicked: bool) {
        let Some(held) = self.guides.held.take() else {
            return;
        };
        let trail = std::mem::take(&mut self.guides.trail);
        let what = led(document).map(|(.., what)| what);
        if held.moved {
            match (held.grip, what) {
                (Grip::Point(..) | Grip::Centre, _) => {
                    document.settle();
                }
                (Grip::Cloth, Some(Led::Guides)) => {
                    let drawn: Vec<Point> = trail.iter().map(|at| self.place(*at)).collect();
                    let true_to = self.mm(TRUE_TO.0).max(TRUE_TO.1);
                    let added = document.change_picked(|object| {
                        if let Stitch::Flow(flow) = &mut object.stitch {
                            flow.add_guide(&drawn, true_to);
                        }
                    });
                    if added {
                        self.guides.picked = led(document).and_then(|(_, flow, _)| flow.guides.len().checked_sub(1));
                    }
                }
                _ => {}
            }
            return;
        }
        if !clicked {
            return;
        }
        let at = self.place(held.from);
        match (what, held.grip) {
            (None, _) => {
                if let Some(id) = document.object_at(at, self.pick_reach()) {
                    document.select(&[id]);
                }
            }
            (Some(Led::Guides), Grip::Cloth) => self.guides.picked = self.guide_at(held.from, document),
            (Some(Led::Centre), Grip::Cloth) => {
                document.change_picked(|object| {
                    if let Stitch::Flow(flow) = &mut object.stitch {
                        flow.centre = Some(at);
                    }
                });
            }
            _ => {}
        }
    }

    /// Draws the guide lines of the flow in hand, each with a dot at
    /// its points (its first square) and an arrowhead where it ends,
    /// the picked one bolder, and the line being drawn; or the point
    /// its strokes go from.
    pub(crate) fn guides_overlay(&self, painter: &egui::Painter, document: &Document) {
        let Some((object, flow, what)) = led(document) else {
            return;
        };
        let shade = Color32::from_black_alpha(115);
        let edge = Stroke::new(1.5, Color32::from_black_alpha(153));
        if what == Led::Centre {
            let at = self.spot(centre(object, flow));
            let held = self.guides.held.is_some_and(|held| held.grip == Grip::Centre);
            let half = if held { 10.0 } else { 8.0 };
            painter.circle(at, half, LINE, edge);
            for arm in [vec2(1.0, 0.0), vec2(0.0, 1.0)] {
                let reach = arm * (half + 6.0);
                painter.line_segment(
                    [at - reach, at + reach],
                    Stroke::new(1.5, Color32::from_black_alpha(190)),
                );
            }
            return;
        }
        let picked = self.guide_picked(document);
        for (which, guide) in flow.guides.iter().enumerate() {
            let bold = picked == Some(which);
            let wide = if bold { 3.5 } else { 2.5 };
            let ink = if bold { LINE } else { LINE.gamma_multiply(0.85) };
            let mut last: Option<(Pos2, Pos2)> = None;
            for flat in guide.flatten(FLATTEN_TOLERANCE) {
                let along: Vec<Pos2> = flat.points.iter().map(|p| self.spot(*p)).collect();
                // (The way it ends: from a little back, so a short last
                // piece doesn't turn the arrowhead.)
                if let Some(tip) = along.last().copied() {
                    let back = (along.iter().rev())
                        .find(|at| (**at - tip).length() >= 6.0)
                        .or(along.first())
                        .copied()
                        .unwrap_or(tip);
                    last = Some((back, tip));
                }
                painter.add(Shape::line(along.clone(), Stroke::new(wide + 2.0, shade)));
                painter.add(Shape::line(along, Stroke::new(wide, ink)));
            }
            if let Some((back, tip)) = last.filter(|(back, tip)| (*tip - *back).length() > 0.5) {
                let way = (tip - back).normalized();
                let across = vec2(-way.y, way.x);
                let head = vec![
                    tip + way * 11.0,
                    tip - way * 3.0 + across * 7.0,
                    tip - way * 3.0 - across * 7.0,
                ];
                painter.add(Shape::convex_polygon(head, ink, edge));
            }
            let points = flow.guide_points(which);
            let ends = points.len().saturating_sub(1);
            for (index, point) in points.iter().enumerate() {
                let held = (self.guides.held).is_some_and(|held| held.grip == Grip::Point(which, index));
                let half = match (held, bold) {
                    (true, _) => 8.0,
                    (false, true) => 6.0,
                    (false, false) => 4.5,
                };
                let at = self.spot(*point);
                if index == 0 {
                    let square = Rect::from_center_size(at, Vec2::splat(2.0 * half));
                    painter.rect(square, 3.0, ink, edge, StrokeKind::Middle);
                } else if index < ends {
                    painter.circle(at, half, ink, edge);
                }
            }
        }
        // The line being drawn.
        let drawing = self
            .guides
            .held
            .is_some_and(|held| held.grip == Grip::Cloth && held.moved);
        if drawing && self.guides.trail.len() >= 2 {
            painter.add(Shape::line(self.guides.trail.clone(), Stroke::new(4.5, shade)));
            painter.add(Shape::line(self.guides.trail.clone(), Stroke::new(2.5, LINE)));
        }
    }
}

/// The bar under the cloth while the tool is on: what there is to do
/// with it, what turns the guide line picked round or takes it away,
/// and Done. What was pressed, if anything was.
pub(crate) fn bar(ctx: &egui::Context, view: Rect, document: &Document, picked: Option<usize>) -> Option<Asked> {
    if !view.is_positive() {
        return None;
    }
    let said = words();
    let colors = theme::palette(ctx);
    let what = led(document).map(|(.., what)| what);
    let told = match what {
        Some(Led::Guides) => said.guides_hint,
        Some(Led::Centre) => said.centre_hint,
        None => said.pick_a_flow,
    };
    let mut asked = None;
    egui::Area::new(egui::Id::unique(AREA))
        .order(egui::Order::Middle)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(pos2(view.center().x, view.bottom() - FROM_EDGE))
        .constrain_to(view)
        .show(ctx, |ui| {
            settings_bar::frame(colors).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let words = egui::RichText::new(told).font(theme::regular(13.0)).color(colors.text);
                    let buttons = if what == Some(Led::Guides) { 360.0 } else { 180.0 };
                    let wide = (view.width() - buttons).clamp(160.0, 460.0);
                    ui.allocate_ui(vec2(wide, 0.0), |ui| {
                        ui.add(egui::Label::new(words).wrap().selectable(false));
                    });
                    if what == Some(Led::Guides) {
                        if widgets::capsule(ui, said.reverse, false, picked.is_some()).clicked() {
                            asked = Some(Asked::Reverse);
                        }
                        if widgets::capsule(ui, said.delete, false, picked.is_some()).clicked() {
                            asked = Some(Asked::Delete);
                        }
                    }
                    if widgets::capsule(ui, said.done, true, true).clicked() {
                        asked = Some(Asked::Done);
                    }
                });
            });
        });
    asked
}
