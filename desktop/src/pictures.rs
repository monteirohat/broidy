//! What each of a design's objects sews, to show in a panel's row: how
//! many stitches it is, and a picture of its thread as it lies. And of
//! one that's lettering, the same of each of its letters, for the rows
//! under its layer's. Worked out once for each working out of the
//! design's stitches, for all the panels that list the objects.

use crate::document::{self, Document, Thread};
use crate::references::Drawn;
use crate::theme::{self, faded, hex};
use broidy_engine::geom::Point;
use broidy_engine::model::{Design, Object, ObjectId};
use broidy_engine::plan::{self, StitchPlan};
use broidy_engine::text::{self, LetterBox};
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
/// How far across a letter's picture is, and the room round what's
/// drawn in it.
pub const LETTER_ACROSS: f32 = 26.0;
const LETTER_ROOM: f32 = 4.0;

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
    fn alone(empty: &Design, object: &Object) -> (Sewn, Vec<Letter>) {
        let mut design = empty.clone();
        let mut object = object.clone();
        object.hidden = false;
        object.layer = None;
        let id = object.id;
        design.objects.push(object);
        let plan = plan::plan(&design);
        let threads = document::threads(&plan);
        let sewn = Sewn::of(&threads.iter().collect::<Vec<_>>(), plan.stitch_count());
        (
            sewn,
            letters(&plan, design.objects.iter()).remove(&id).unwrap_or_default(),
        )
    }
}

/// One of a lettering's letters, for its row under the text's: what it
/// says, how many of the text's stitches are its, and its thread, stood
/// upright as it's read and fitted to its picture (from its middle).
pub struct Letter {
    pub said: String,
    pub stitches: usize,
    lines: Vec<(Color32, Vec<Pos2>)>,
}

/// A lettering whose stitches are being told apart by its letters: where
/// each letter stands, and the thread found to be each one's so far, a
/// line for each stretch of it; with the letter the last stitch was.
struct Lettered {
    words: String,
    boxes: Vec<LetterBox>,
    lines: Vec<Vec<(Color32, Vec<Point>)>>,
    last: Option<usize>,
}

impl Lettered {
    fn of(object: &Object) -> Option<Lettered> {
        let lettering = object.lettering.as_ref()?;
        let boxes = text::letters(lettering, document::fonts()).ok()?;
        (!boxes.is_empty()).then(|| Lettered {
            words: lettering.text.clone(),
            lines: vec![Vec::new(); boxes.len()],
            boxes,
            last: None,
        })
    }

    /// A stitch of the lettering's, after the last that was taken: it's
    /// the letter's whose box it's in. In the box of the letter the
    /// stitch before was, it's that letter's still; in the boxes of
    /// two others, or in none, the nearest's.
    fn take(&mut self, p: Point, color: Color32) {
        let boxes = &self.boxes;
        let near = |a: &usize, b: &usize| (boxes[*a].middle().distance(p)).total_cmp(&boxes[*b].middle().distance(p));
        let whose = (self.last.filter(|last| boxes[*last].holds(p)))
            .or_else(|| (0..boxes.len()).filter(|k| boxes[*k].holds(p)).min_by(near))
            .or_else(|| (0..boxes.len()).min_by(near));
        let Some(whose) = whose else {
            return;
        };
        // (Thread come from another letter isn't either one's line.)
        if self.last != Some(whose) {
            self.lines[whose].push((color, Vec::new()));
        }
        if let Some((_, line)) = self.lines[whose].last_mut() {
            line.push(p);
        }
        self.last = Some(whose);
    }

    /// The letters, each with its thread stood upright: turned so the
    /// line it stands on runs across and its head is up (so letters
    /// set round an arc are read as the others are), at the size that
    /// fits a line's height in the picture, or smaller where the
    /// letter is wider than that.
    fn letters(self) -> Vec<Letter> {
        let room = f64::from(LETTER_ACROSS - 2.0 * LETTER_ROOM);
        (self.boxes.iter().zip(self.lines))
            .map(|(letter, lines)| {
                let [foot, along, _, head] = letter.corners;
                let mut turn = -(along - foot).angle();
                if (head - foot).rotated(turn).y > 0.0 {
                    turn += std::f64::consts::PI;
                }
                let middle = letter.middle();
                let stood = |p: &Point| (*p - middle).rotated(turn);
                let (mut left, mut right, mut tall) = (f64::MAX, f64::MIN, (head - foot).length() / 2.0);
                for p in lines.iter().flat_map(|(_, line)| line) {
                    let p = stood(p);
                    (left, right, tall) = (left.min(p.x), right.max(p.x), tall.max(p.y.abs()));
                }
                let scale = (room / (2.0 * tall).max(0.1)).min(room / (right - left).max(0.1));
                let across = (left + right) / 2.0;
                let stitches = lines.iter().map(|(_, line)| line.len()).sum();
                let lines = (lines.iter())
                    .map(|(color, line)| {
                        // (No finer than the picture can show.)
                        let mut points: Vec<Pos2> = Vec::new();
                        for (i, p) in line.iter().enumerate() {
                            let p = stood(p);
                            let at = pos2(((p.x - across) * scale) as f32, (p.y * scale) as f32);
                            if i + 1 == line.len() || points.last().is_none_or(|before| before.distance(at) >= 0.5) {
                                points.push(at);
                            }
                        }
                        (*color, points)
                    })
                    .collect();
                Letter {
                    said: letter.said(&self.words),
                    stitches,
                    lines,
                }
            })
            .collect()
    }
}

/// The letters of those of `objects` that are lettering, as `plan` sews
/// them: none, of one that isn't, or whose words can't be set.
fn letters<'a>(plan: &StitchPlan, objects: impl Iterator<Item = &'a Object>) -> HashMap<ObjectId, Vec<Letter>> {
    let mut lettered: HashMap<ObjectId, Lettered> = objects
        .filter_map(|object| Some((object.id, Lettered::of(object)?)))
        .collect();
    if lettered.is_empty() {
        return HashMap::new();
    }
    for block in &plan.blocks {
        let color = Color32::from_rgb(block.color.r, block.color.g, block.color.b);
        for run in &block.runs {
            for (k, span) in run.spans.iter().enumerate() {
                let end = (run.spans.get(k + 1)).map_or(run.points.len(), |next| next.start);
                let Some(of) = lettered.get_mut(&span.object) else {
                    continue;
                };
                // (Thread come from elsewhere isn't a letter's line
                // going on.)
                of.last = None;
                for p in run.points.get(span.start..end).into_iter().flatten() {
                    of.take(*p, color);
                }
            }
        }
    }
    (lettered.into_iter()).map(|(id, of)| (id, of.letters())).collect()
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
    off: HashMap<ObjectId, (Object, Sewn, Vec<Letter>)>,
    /// The letters of each lettering on the cloth.
    letters: HashMap<ObjectId, Vec<Letter>>,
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
        self.letters = letters(&document.plan, design.sewn());
        let mut empty: Option<Design> = None;
        let mut off = HashMap::new();
        for object in design.objects.iter().filter(|object| !design.is_sewn(object)) {
            let kept = self.off.remove(&object.id).filter(|(was, ..)| was == object);
            let kept = kept.unwrap_or_else(|| {
                let empty = empty.get_or_insert_with(|| {
                    let mut empty = design.clone();
                    empty.objects.clear();
                    empty
                });
                let (sewn, letters) = Sewn::alone(empty, object);
                (object.clone(), sewn, letters)
            });
            off.insert(object.id, kept);
        }
        self.off = off;
    }

    /// How many stitches an object is, on the cloth or off it.
    pub fn stitches(&self, id: ObjectId) -> usize {
        (self.sewn.get(&id))
            .or(self.off.get(&id).map(|(_, sewn, _)| sewn))
            .map_or(0, |sewn| sewn.stitches)
    }

    /// The letters of an object that's lettering, on the cloth or off
    /// it, counted as the engine counts them (see [`text::letters`]):
    /// none, of an object that isn't, or whose words can't be set.
    pub fn letters(&self, id: ObjectId) -> &[Letter] {
        (self.letters.get(&id))
            .or(self.off.get(&id).map(|(.., letters)| letters))
            .map_or(&[], |letters| &letters[..])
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
        let sewn = (self.sewn.get(&object.id)).or(self.off.get(&object.id).map(|(_, sewn, _)| sewn));
        for (color, points) in sewn.iter().flat_map(|sewn| &sewn.lines) {
            let points: Vec<Pos2> = points.iter().map(|p| picture.center() + p.to_vec2()).collect();
            painter.add(Shape::line(points, Stroke::new(1.2, faded(*color, share))));
        }
        picture.right() + 10.0
    }
}

/// A letter's picture, about `middle`: its thread on the ground an
/// object's picture has, smaller. Shown at `share` of itself.
pub fn letter(ui: &Ui, middle: Pos2, letter: &Letter, share: f32) {
    let painter = ui.painter();
    let picture = Rect::from_center_size(middle, Vec2::splat(LETTER_ACROSS));
    painter.rect_filled(picture, CornerRadius::same(5), faded(GROUND, share));
    for (color, points) in &letter.lines {
        let points: Vec<Pos2> = points.iter().map(|p| middle + p.to_vec2()).collect();
        painter.add(Shape::line(points, Stroke::new(1.0, faded(*color, share))));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lettering::Next;
    use broidy_engine::geom::{Path, Rect as Box, Transform, pt};
    use broidy_engine::model::{Color, FillStitch, Stitch};

    #[test]
    fn a_letterings_stitches_are_told_apart_by_its_letters() {
        let mut document = Document::new("words");
        let mut next = Next::usual().expect("the usual font");
        next.set.text = "Bom dia".into();
        let mut words = next.at(pt(0.0, 0.0), Color::rgb(29, 47, 95)).expect("words");
        // (Turned, to be stood upright again in its pictures.)
        words.transform(Transform::rotate(0.6));
        assert!(crate::lettering::reset(&mut words));
        let id = document.add(words);
        let square = document.add(Object::new(
            Path::rect(Box::centered(pt(0.0, 30.0), 10.0, 10.0)),
            Stitch::Fill(FillStitch::default()),
            Color::rgb(200, 16, 46),
        ));
        let mut pictures = Pictures::default();
        pictures.refresh(&document);

        // A letter for each that's sewn, as they stand (a space isn't
        // one), with all of the text's stitches among them.
        let check = |pictures: &Pictures| {
            let letters = pictures.letters(id);
            let said: Vec<&str> = letters.iter().map(|letter| letter.said.as_str()).collect();
            assert_eq!(said, ["B", "o", "m", "d", "i", "a"]);
            let stitches: usize = letters.iter().map(|letter| letter.stitches).sum();
            assert_eq!(stitches, pictures.stitches(id));
            // Each has thread of its own, within its picture: and stood
            // upright there, as tall as the rest or (the wide m) as
            // wide as there's room.
            let room = LETTER_ACROSS / 2.0 - LETTER_ROOM + 0.01;
            for letter in letters {
                assert!(letter.stitches > 20, "{}: {}", letter.said, letter.stitches);
                let points = || letter.lines.iter().flat_map(|(_, line)| line);
                assert!(
                    points().all(|p| p.x.abs() <= room && p.y.abs() <= room),
                    "{}",
                    letter.said
                );
            }
            let tall = |at: usize| {
                let (mut top, mut bottom) = (f32::MAX, f32::MIN);
                for p in letters[at].lines.iter().flat_map(|(_, line)| line) {
                    (top, bottom) = (top.min(p.y), bottom.max(p.y));
                }
                bottom - top
            };
            // (The capital and the letters with a stem stand taller
            // than the o, as they do on the line.)
            assert!(
                tall(0) > tall(1) * 1.15 && tall(3) > tall(1) * 1.15,
                "{} {} {}",
                tall(0),
                tall(1),
                tall(3)
            );
        };
        check(&pictures);
        assert!(pictures.letters(square).is_empty());
        // Off the cloth, it has them still.
        document.set_hidden(id, true);
        pictures.refresh(&document);
        check(&pictures);
    }

    /// A lone upright stroke, a hyphen, in a font of single lines: a
    /// letter with no width or no height, whose picture is stood upright
    /// as any letter's is, however the words are turned.
    #[test]
    fn a_letter_of_one_straight_stroke_is_stood_upright_in_its_picture() {
        for (words, letters) in [
            ("I", &["I"][..]),
            ("-", &["-"]),
            ("I-I", &["I", "-", "I"]),
            ("I I", &["I", "I"]),
        ] {
            let mut document = Document::new("strokes");
            let mut next = Next::usual().expect("the usual font");
            next.set.font = "Hershey Sans".into();
            next.set.text = words.into();
            let mut stroke = next.at(pt(0.0, 0.0), Color::BLACK).expect("words");
            stroke.transform(Transform::rotate(0.6));
            assert!(crate::lettering::reset(&mut stroke));
            let id = document.add(stroke);
            let mut pictures = Pictures::default();
            pictures.refresh(&document);
            let shown = pictures.letters(id);
            let said: Vec<&str> = shown.iter().map(|letter| letter.said.as_str()).collect();
            assert_eq!(said, letters, "{words}");
            let room = LETTER_ACROSS / 2.0 - LETTER_ROOM + 0.01;
            for letter in shown {
                let points = || letter.lines.iter().flat_map(|(_, line)| line);
                assert!(letter.stitches > 0 && points().count() > 1, "{words}: {}", letter.said);
                assert!(
                    points().all(|p| p.x.is_finite() && p.y.is_finite() && p.x.abs() <= room && p.y.abs() <= room),
                    "{words}: {}",
                    letter.said
                );
                let (mut low, mut high) = (pos2(f32::MAX, f32::MAX), pos2(f32::MIN, f32::MIN));
                for p in points() {
                    (low, high) = (low.min(*p), high.max(*p));
                }
                let (wide, tall) = (high.x - low.x, high.y - low.y);
                let stood = match letter.said.as_str() {
                    "-" => wide > 4.0 * tall,
                    _ => tall > 4.0 * wide,
                };
                assert!(stood, "{words}: {} is {wide} × {tall}", letter.said);
            }
        }
    }
}
