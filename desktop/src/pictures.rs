//! What each of a design's objects sews, to show in a panel's row: how
//! many stitches it is, and a picture of its thread as it lies. Worked
//! out once for each working out of the design's stitches, for all the
//! panels that list the objects.

use crate::document::{self, Document, Thread};
use crate::references::Drawn;
use crate::theme::{self, faded, hex};
use broidy_engine::model::{Design, Object, ObjectId};
use broidy_engine::plan;
use eframe::egui::epaint::RectShape;
use eframe::egui::{Align2, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, Vec2, pos2};
use std::collections::HashMap;

/// How far across an object's picture is.
pub const ACROSS: f32 = 36.0;
/// The room round what's drawn in a picture, and round a picture
/// that's laid on the cloth to draw over.
const ROOM: f32 = 5.0;
const REFERENCE_ROOM: f32 = 3.0;
/// What a picture is drawn on, light or dark: a cloth's color.
const GROUND: Color32 = hex(0xF1EFEA);
/// How much of itself an object that's off the cloth is shown at.
pub const OFF: f32 = 0.4;

/// What an object sews: how many stitches, and its thread as it lies,
/// fitted to the picture (from its middle).
struct Sewn {
    stitches: usize,
    lines: Vec<(Color32, Vec<Pos2>)>,
}

impl Sewn {
    fn of(threads: &[&Thread], stitches: usize) -> Sewn {
        let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
        for thread in threads {
            low = [low[0].min(thread.bounds.min.x), low[1].min(thread.bounds.min.y)];
            high = [high[0].max(thread.bounds.max.x), high[1].max(thread.bounds.max.y)];
        }
        let room = f64::from(ACROSS - 2.0 * ROOM);
        let scale = (room / (high[0] - low[0]).max(0.1)).min(room / (high[1] - low[1]).max(0.1));
        let middle = [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0];
        let lines = (threads.iter())
            .map(|thread| {
                let place = |p: &[f32; 2]| {
                    pos2(
                        ((f64::from(p[0]) - middle[0]) * scale) as f32,
                        ((f64::from(p[1]) - middle[1]) * scale) as f32,
                    )
                };
                // (No finer than the picture can show.)
                let mut points: Vec<Pos2> = Vec::new();
                for (i, p) in thread.points.iter().enumerate() {
                    let at = place(p);
                    let last = i + 1 == thread.points.len();
                    if last || points.last().is_none_or(|before| before.distance(at) >= 0.5) {
                        points.push(at);
                    }
                }
                let color = Color32::from_rgb(thread.color.r, thread.color.g, thread.color.b);
                (color, points)
            })
            .collect();
        Sewn { stitches, lines }
    }

    /// What an object that's off the cloth would sew, were it the only
    /// one on it: `empty` is its design, with nothing in it.
    fn alone(empty: &Design, object: &Object) -> Sewn {
        let mut design = empty.clone();
        let mut object = object.clone();
        object.hidden = false;
        object.layer = None;
        design.objects.push(object);
        let plan = plan::plan(&design);
        let threads = document::threads(&plan);
        Sewn::of(&threads.iter().collect::<Vec<_>>(), plan.stitch_count())
    }
}

/// The objects' pictures and stitches, as they were last worked out.
#[derive(Default)]
pub struct Pictures {
    /// Which working out of the design's stitches they were made from
    /// (see [`Document::planned`]).
    planned: Option<u64>,
    /// What each object on the cloth sews.
    sewn: HashMap<ObjectId, Sewn>,
    /// What each object off it would: with the object as it was when
    /// that was worked out, not to work it out again until it changes.
    off: HashMap<ObjectId, (Object, Sewn)>,
}

impl Pictures {
    /// Works out what each object shows, once for each working out of
    /// the design's stitches.
    pub fn refresh(&mut self, document: &Document) {
        if self.planned == Some(document.planned()) {
            return;
        }
        self.planned = Some(document.planned());
        let counts = document.plan.object_stitches();
        let mut of: HashMap<ObjectId, Vec<&Thread>> = HashMap::new();
        for thread in &document.threads {
            if let Some(object) = thread.object {
                of.entry(object).or_default().push(thread);
            }
        }
        self.sewn = (of.iter())
            .map(|(id, threads)| (*id, Sewn::of(threads, counts.get(id).copied().unwrap_or(0))))
            .collect();
        let design = &document.design;
        let mut empty: Option<Design> = None;
        let mut off = HashMap::new();
        for object in design.objects.iter().filter(|object| !design.is_sewn(object)) {
            let kept = self.off.remove(&object.id).filter(|(was, _)| was == object);
            let kept = kept.unwrap_or_else(|| {
                let empty = empty.get_or_insert_with(|| {
                    let mut empty = design.clone();
                    empty.objects.clear();
                    empty
                });
                (object.clone(), Sewn::alone(empty, object))
            });
            off.insert(object.id, kept);
        }
        self.off = off;
    }

    /// How many stitches an object is, on the cloth or off it.
    pub fn stitches(&self, id: ObjectId) -> usize {
        (self.sewn.get(&id))
            .or(self.off.get(&id).map(|(_, sewn)| sewn))
            .map_or(0, |sewn| sewn.stitches)
    }

    /// What a row begins with, for the object it's of, in `rect`: its
    /// thread, down the row's left; where it comes in the sewing; and
    /// a picture of it, its thread as it lies. Faded while it's off
    /// the cloth. Gives where the row's words go from.
    pub fn lead(&self, ui: &Ui, rect: Rect, object: &Object, number: usize) -> f32 {
        let colors = theme::palette(ui.ctx());
        let painter = ui.painter();
        let share = if object.hidden { OFF } else { 1.0 };
        let middle = rect.center().y;

        let thread = Color32::from_rgb(object.thread.r, object.thread.g, object.thread.b);
        let strip = Rect::from_min_max(
            pos2(rect.left() + 8.0, middle - 17.0),
            pos2(rect.left() + 12.0, middle + 17.0),
        );
        painter.rect_filled(strip, CornerRadius::same(2), thread);
        let edge = Stroke::new(0.5, Color32::from_black_alpha(38));
        painter.rect_stroke(strip, CornerRadius::same(2), edge, StrokeKind::Inside);

        painter.text(
            pos2(rect.left() + 38.0, middle),
            Align2::RIGHT_CENTER,
            number.to_string(),
            theme::regular(12.0),
            colors.text_secondary,
        );

        let picture = Rect::from_center_size(pos2(rect.left() + 46.0 + ACROSS / 2.0, middle), Vec2::splat(ACROSS));
        painter.rect_filled(picture, CornerRadius::same(7), faded(GROUND, share));
        let sewn = (self.sewn.get(&object.id)).or(self.off.get(&object.id).map(|(_, sewn)| sewn));
        for (color, points) in sewn.iter().flat_map(|sewn| &sewn.lines) {
            let points: Vec<Pos2> = points.iter().map(|p| picture.center() + p.to_vec2()).collect();
            painter.add(Shape::line(points, Stroke::new(1.2, faded(*color, share))));
        }
        picture.right() + 10.0
    }
}

/// What the row of a picture laid on the cloth to draw over begins
/// with, in `rect`: the picture, small, where an object's picture is,
/// whole in its room at its proportions; nothing but the ground, of
/// one that couldn't be read. Shown at `share` of itself. Gives where
/// the row's words go from.
pub fn reference(ui: &Ui, rect: Rect, drawn: Option<Drawn>, share: f32) -> f32 {
    let painter = ui.painter();
    let picture = Rect::from_center_size(
        pos2(rect.left() + 46.0 + ACROSS / 2.0, rect.center().y),
        Vec2::splat(ACROSS),
    );
    painter.rect_filled(picture, CornerRadius::same(7), faded(GROUND, share));
    if let Some(drawn) = drawn {
        let room = ACROSS - 2.0 * REFERENCE_ROOM;
        let size = drawn.size * (room / drawn.size.max_elem().max(1.0));
        let laid = Rect::from_center_size(picture.center(), size);
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let tint = Color32::WHITE.gamma_multiply(share);
        painter.add(RectShape::filled(laid, CornerRadius::same(4), tint).with_texture(drawn.small, whole));
    }
    picture.right() + 10.0
}
