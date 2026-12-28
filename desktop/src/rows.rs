//! The fill angle tool: which way the rows of the fill picked run, set
//! on the cloth. It's on from the Stitch panel, with the arrow in hand.
//!
//! A line shows across the fill: the one its rows follow, where it has
//! one; or a straight one of three points through its middle at its
//! angle. A drag across the cloth sets the angle, the way it goes, an
//! arrow and the angle showing as it's dragged. A point of the line
//! dragged turns it (an end of a straight one) or bends it; and a click
//! on the line puts a point more there, to bend it by. A click with no
//! fill in hand picks what's under it.

use crate::canvas::Canvas;
use crate::document::Document;
use crate::settings_bar;
use crate::theme::{self, SEMIBOLD};
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::{FLATTEN_TOLERANCE, Path, pt};
use broidy_engine::model::{Object, Stitch, row_angle};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, Key, PointerButton, Pos2, Rect, Response, Shape, Stroke, StrokeKind, Ui, Vec2,
    pos2, vec2,
};

/// What the area of this bar under the cloth goes by: what's in it is
/// told by that, where the screen is listed for a teacher.
pub(crate) const AREA: &str = "fill-angle-bar";

/// The line's color, over any thread: yellow, on a darker shade.
const LINE: Color32 = Color32::from_rgb(255, 200, 60);
/// How near a point of the line is taken, on the screen, and how near
/// the line a click puts a point more.
const NEAR: f32 = 10.0;
/// How far a press is dragged before it's a drag and not a click.
const LEAST: f32 = 8.0;
/// How far the bar keeps from the foot of the work area.
const FROM_EDGE: f32 = 16.0;

/// What's held with the tool.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Held {
    /// Where it was pressed, on the screen, and where the pointer is.
    from: Pos2,
    to: Pos2,
    /// The point of the line that was pressed on, if one was.
    point: Option<usize>,
    /// It's been dragged far enough to be a drag.
    moved: bool,
}

/// The tool, on one design's cloth.
#[derive(Default)]
pub(crate) struct Rows {
    /// It's on.
    pub(crate) on: bool,
    held: Option<Held>,
}

impl Rows {
    /// The tool turned on or off, with nothing held.
    pub(crate) fn turned(on: bool) -> Rows {
        Rows { on, held: None }
    }
}

/// The line shown across a fill, as the points it's dragged by.
fn points(object: &Object) -> Vec<broidy_engine::geom::Point> {
    match &object.stitch {
        Stitch::Fill(fill) => (fill.aim_line(object.bounds()).0.anchors().iter())
            .map(|anchor| anchor.at)
            .collect(),
        _ => Vec::new(),
    }
}

impl Canvas {
    /// Whether the pointer holds the fill's line, or is dragging across
    /// the fill.
    pub(crate) fn holds_rows(&self) -> bool {
        self.rows.held.is_some()
    }

    /// What the fill angle tool holds is given up (see
    /// [`Canvas::give_up`]). None, with nothing held; else whether it
    /// had been dragged, the fill's rows tried out another way.
    pub(crate) fn drop_rows(&mut self) -> Option<bool> {
        self.rows.held.take().map(|held| held.moved)
    }

    /// Does what the pointer asks of the fill angle tool.
    pub(crate) fn aim_rows(&mut self, ui: &Ui, response: &Response, document: &mut Document) {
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
                    if ours && !space && self.view.contains(at) && self.rows.held.is_none() {
                        self.rows.held = Some(Held {
                            from: at,
                            to: at,
                            point: self.rows_point_at(at, document),
                            moved: false,
                        });
                    }
                }
                None => self.drag_rows(at, document),
                Some(false) => {
                    self.drag_rows(at, document);
                    self.let_go_of_rows(document, true);
                }
            }
        }
        if !down && self.rows.held.is_some() {
            // Let go of out of sight.
            self.let_go_of_rows(document, false);
        }
        let hover = response.hover_pos().filter(|at| self.view.contains(*at));
        if let Some(at) = hover.filter(|_| !space) {
            let over = self.rows.held.is_none() && self.rows_point_at(at, document).is_some();
            let held = self.rows.held.is_some_and(|held| held.point.is_some());
            ui.ctx().set_cursor_icon(match (held, over) {
                (true, _) => CursorIcon::Grabbing,
                (false, true) => CursorIcon::PointingHand,
                (false, false) => CursorIcon::Crosshair,
            });
        }
    }

    /// The point of the line across the fill in hand that's nearest a
    /// place on the screen, if it's near one.
    fn rows_point_at(&self, at: Pos2, document: &Document) -> Option<usize> {
        let line = points(document.aimed_fill()?);
        (line.iter().enumerate())
            .map(|(index, point)| (index, (self.spot(*point) - at).length()))
            .filter(|(_, far)| *far <= NEAR)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| index)
    }

    /// The pointer moved to `at` with something held: a point of the
    /// line goes there, or the rows run the way it's been dragged.
    fn drag_rows(&mut self, at: Pos2, document: &mut Document) {
        let Some(held) = &mut self.rows.held else {
            return;
        };
        held.to = at;
        held.moved |= (at - held.from).length() >= LEAST;
        let held = *held;
        if !held.moved || document.aimed_fill().is_none() {
            return;
        }
        match held.point {
            Some(index) => {
                let to = self.place(at);
                document.adjust_picked(|object| {
                    let bounds = object.bounds();
                    if let Stitch::Fill(fill) = &mut object.stitch {
                        fill.drag_aim(bounds, index, to);
                    }
                });
            }
            None => {
                let way = at - held.from;
                let angle = row_angle(pt(f64::from(way.x), f64::from(way.y)), 1.0);
                document.adjust_picked(|object| {
                    object.turn_rows(angle);
                });
            }
        }
    }

    /// What was held is let go: a drag was one change; a click with no
    /// fill in hand picks what's under it, and one on the line puts a
    /// point more there. (`clicked`: not let go of out of sight.)
    fn let_go_of_rows(&mut self, document: &mut Document, clicked: bool) {
        let Some(held) = self.rows.held.take() else {
            return;
        };
        if held.moved {
            document.settle();
            return;
        }
        if !clicked {
            return;
        }
        let at = self.place(held.from);
        if document.aimed_fill().is_none() {
            if let Some(id) = document.object_at(at, self.pick_reach()) {
                document.select(&[id]);
            }
        } else if held.point.is_none() {
            let reach = self.mm(NEAR);
            document.change_picked(|object| {
                let bounds = object.bounds();
                if let Stitch::Fill(fill) = &mut object.stitch {
                    fill.split_aim(bounds, at, reach);
                }
            });
        }
    }

    /// Draws the line across the fill in hand, a dot at each of its
    /// points (its ends square), and, while a drag across the cloth is
    /// setting its angle, an arrow the way it's going and the angle it
    /// makes.
    pub(crate) fn rows_overlay(&self, painter: &egui::Painter, document: &Document) {
        let Some(object) = document.aimed_fill() else {
            return;
        };
        let Stitch::Fill(fill) = &object.stitch else {
            return;
        };
        let (line, _) = fill.aim_line(object.bounds());
        let shade = Color32::from_black_alpha(115);
        for flat in (Path { subpaths: vec![line] }).flatten(FLATTEN_TOLERANCE) {
            let across: Vec<Pos2> = flat.points.iter().map(|p| self.spot(*p)).collect();
            painter.add(Shape::line(across.clone(), Stroke::new(5.0, shade)));
            painter.add(Shape::line(across, Stroke::new(3.0, LINE)));
        }
        let ends = points(object);
        let last = ends.len().saturating_sub(1);
        let edge = Stroke::new(1.5, Color32::from_black_alpha(153));
        for (index, point) in ends.iter().enumerate() {
            let held = self.rows.held.is_some_and(|held| held.point == Some(index));
            let half = if held { 9.0 } else { 7.0 };
            let at = self.spot(*point);
            if index == 0 || index == last {
                let square = Rect::from_center_size(at, Vec2::splat(2.0 * half));
                painter.rect(square, 3.0, LINE, edge, StrokeKind::Middle);
            } else {
                painter.circle(at, half, LINE, edge);
            }
        }
        // A drag across the fill: an arrow from where it began, and the
        // angle beside where it's got to.
        let Some(held) = self.rows.held.filter(|held| held.point.is_none() && held.moved) else {
            return;
        };
        let way = held.to - held.from;
        let along = way.normalized();
        let arrow = Stroke::new(2.5, LINE);
        painter.line_segment([held.from, held.to], Stroke::new(4.5, shade));
        painter.line_segment([held.from, held.to], arrow);
        for side in [1.0, -1.0] {
            let barb = held.to - along * 12.0 + vec2(-along.y, along.x) * 6.0 * side;
            painter.line_segment([held.to, barb], arrow);
        }
        let angle = row_angle(pt(f64::from(way.x), f64::from(way.y)), 1.0);
        let view = self.view;
        let at = pos2(
            (held.to.x + 40.0).clamp(view.left() + 34.0, view.right() - 34.0),
            (held.to.y - 34.0).max(view.top() + 18.0),
        );
        let label = Rect::from_center_size(at, vec2(54.0, 22.0));
        painter.rect_filled(label, 7.0, LINE);
        painter.text(
            at,
            Align2::CENTER_CENTER,
            format!("{}°", angle.round() as i64),
            theme::font(13.0, SEMIBOLD),
            Color32::BLACK,
        );
    }
}

/// The bar under the cloth while the tool is on: what there is to do
/// with it, and Done. True, when Done is pressed.
pub(crate) fn bar(ctx: &egui::Context, view: Rect, document: &Document) -> bool {
    if !view.is_positive() {
        return false;
    }
    let said = words();
    let colors = theme::palette(ctx);
    let told = if document.aimed_fill().is_some() {
        said.aim_hint
    } else {
        said.pick_a_fill
    };
    let mut done = false;
    egui::Area::new(egui::Id::unique(AREA))
        .order(egui::Order::Middle)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(pos2(view.center().x, view.bottom() - FROM_EDGE))
        .constrain_to(view)
        .show(ctx, |ui| {
            settings_bar::frame(colors).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    let words = egui::RichText::new(told).font(theme::regular(13.0)).color(colors.text);
                    let wide = (view.width() - 180.0).clamp(160.0, 460.0);
                    ui.allocate_ui(vec2(wide, 0.0), |ui| {
                        ui.add(egui::Label::new(words).wrap().selectable(false));
                    });
                    done = widgets::capsule(ui, said.done, true, true).clicked();
                });
            });
        });
    done
}
