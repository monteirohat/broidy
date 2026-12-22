//! How a lesson's video looks: its shape, the band over it with the
//! step's words, the card it opens on, the line it closes on, and the
//! teacher's pointer.
//!
//! A frame is the copy's window, or the part of it the camera is on,
//! with a dark band above it that's as tall for the whole video: tall
//! enough for the longest of the lesson's sentences. On a phone's
//! shapes the window is looked at from closer, a part of it at a time.

use crate::theme::{self, MEDIUM, SEMIBOLD};
use eframe::egui::{self, Color32, Pos2, Rect, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};

/// The band's color, and the ground of a phone's frame.
pub const GROUND: Color32 = Color32::from_rgb(12, 12, 14);

/// The ground of the card a video opens on.
pub const NAVY: Color32 = Color32::from_rgb(18, 32, 64);

/// The words under a step's sentence.
const GREY: Color32 = Color32::from_rgb(158, 160, 170);

/// A video's shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// As the window is.
    #[default]
    Window,
    /// 1:1.
    Square,
    /// 4:5.
    Portrait,
    /// 9:16.
    Vertical,
}

impl Shape {
    pub const ALL: [Shape; 4] = [Shape::Window, Shape::Square, Shape::Portrait, Shape::Vertical];

    /// One of a phone's: the window is looked at a part at a time.
    pub fn phone(self) -> bool {
        self != Shape::Window
    }

    /// Whether it's the default, which a settings file doesn't say.
    pub fn is_window(&self) -> bool {
        *self == Shape::Window
    }

    /// How large its frame is, in dots, for a window so large in points
    /// drawn at so many dots a point: the window's own ([`super::frame_of`]);
    /// or, of a phone's, 1080 across, 720 where the window hasn't 800
    /// dots across to show.
    pub fn frame(self, window: Vec2, pixels_per_point: f32) -> [u32; 2] {
        let across = if window.x * pixels_per_point < 800.0 { 720 } else { 1080 };
        match self {
            Shape::Window => super::frame_of(window, pixels_per_point),
            Shape::Square => [across, across],
            Shape::Portrait => [across, across * 5 / 4],
            Shape::Vertical => [across, across * 16 / 9],
        }
    }
}

/// How wide a phone's frame is, in points: the words are as large in
/// each of them.
const PHONE: f32 = 540.0;

/// What a step's sentence is shown as: its first clause, where enough
/// is left of it (four words), cut at the first full stop, semicolon or
/// colon that a space follows, or at the first bracket; else the whole
/// of it. Never with a full stop at its end.
pub fn caption(say: &str) -> String {
    let say = say.trim();
    let whole = say.strip_suffix('.').unwrap_or(say).trim_end();
    let cut = ([". ", "; ", ": ", "("].iter())
        .filter_map(|mark| whole.find(mark))
        .min();
    match cut {
        Some(at) if whole[..at].split_whitespace().count() >= 4 => whole[..at].trim_end().to_string(),
        _ => whole.to_string(),
    }
}

/// Those of the names a step uses (its tools, commands and panels)
/// that its sentence doesn't name: each once, in the order they're
/// used.
pub fn unnamed(say: &str, names: &[String]) -> Vec<String> {
    let said = say.to_lowercase();
    let mut left: Vec<String> = Vec::new();
    for name in names {
        if !name.is_empty() && !said.contains(&name.to_lowercase()) && !left.contains(name) {
            left.push(name.clone());
        }
    }
    left
}

/// How long the card stays whole, for a title of so many words:
/// 0.6 s and 0.12 s a word, between 0.9 and 1.5.
pub fn stay(title: &str) -> f64 {
    (0.6 + 0.12 * title.split_whitespace().count() as f64).clamp(0.9, 1.5)
}

/// The card's times: it comes in, stays, its words go, its ground
/// clears.
const CARD_IN: f64 = 0.3;
const CARD_OUT: f64 = 0.25;
const CARD_CLEARS: f64 = 0.3;

/// How long the card is there in all.
pub fn card_lasts(title: &str) -> f64 {
    card_clears(title) + CARD_CLEARS
}

/// When the card's ground begins to clear, and the first step's words
/// to show under it.
pub fn card_clears(title: &str) -> f64 {
    CARD_IN + stay(title) + CARD_OUT
}

/// How much of the card's words and of its ground there is, 0 to 1, so
/// long after the video began.
pub fn card_at(title: &str, at: f64) -> (f32, f32) {
    let stays = CARD_IN + stay(title);
    let words = match at {
        at if at < CARD_IN => at / CARD_IN,
        at if at < stays => 1.0,
        at => 1.0 - (at - stays) / CARD_OUT,
    };
    let ground = match at - stays - CARD_OUT {
        clearing if clearing <= 0.0 => 1.0,
        clearing => 1.0 - clearing / CARD_CLEARS,
    };
    (words.clamp(0.0, 1.0) as f32, ground.clamp(0.0, 1.0) as f32)
}

/// Which of the closing lines a lesson's video ends on: the same one
/// each time for the same lesson.
pub fn closing_of(title: &str, steps: usize, lines: usize) -> usize {
    // (Each letter turned in with the ones before it, and the number
    // of steps with them.)
    let mut turned = 0xcbf2_9ce4_8422_2325u64;
    for byte in title.bytes().chain((steps as u64).to_le_bytes()) {
        turned = (turned ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    ((turned >> 20) % lines.max(1) as u64) as usize
}

/// What a step is shown with, in the band.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Words {
    pub main: String,
    /// The tools, commands and panels it uses that the sentence doesn't
    /// name, with a dot between them.
    pub under: String,
}

impl Words {
    pub fn of(say: &str, names: &[String]) -> Words {
        Words {
            main: caption(say),
            under: unnamed(say, names).join(" · "),
        }
    }
}

/// The sizes a sentence is tried at, the largest it goes in at being
/// taken; how many lines it may take; and how much of the frame's
/// width.
fn type_of(shape: Shape) -> ([f32; 4], usize, f32) {
    match shape {
        Shape::Window => ([40.0, 34.0, 29.0, 26.0], 3, 0.74),
        Shape::Vertical => ([34.0, 30.0, 27.0, 24.0], 4, 0.88),
        Shape::Square | Shape::Portrait => ([34.0, 30.0, 27.0, 24.0], 3, 0.88),
    }
}

/// A sentence laid out for the band: at the largest size it goes in at.
fn laid(
    painter: &egui::Painter,
    text: &str,
    shape: Shape,
    wide: f32,
    weight: &str,
    color: Color32,
) -> std::sync::Arc<egui::Galley> {
    let (sizes, lines, across) = type_of(shape);
    let lay = |size: f32, most: usize| {
        let mut job = egui::text::LayoutJob::simple(text.to_string(), theme::font(size, weight), color, wide * across);
        job.halign = egui::Align::Center;
        job.wrap.max_rows = most;
        painter.layout_job(job)
    };
    for size in sizes {
        let galley = lay(size, usize::MAX);
        if galley.rows.len() <= lines {
            return galley;
        }
    }
    // (Longer than goes in at the smallest: cut short there.)
    lay(sizes[3], lines)
}

/// The smaller line under a sentence.
fn laid_under(painter: &egui::Painter, text: &str, shape: Shape, wide: f32) -> std::sync::Arc<egui::Galley> {
    let size = if shape.phone() { 15.0 } else { 18.0 };
    let mut job = egui::text::LayoutJob::simple(text.to_string(), theme::font(size, MEDIUM), GREY, wide * 0.88);
    job.halign = egui::Align::Center;
    job.wrap.max_rows = 1;
    painter.layout_job(job)
}

/// The room between the sentence and the line under it.
const BETWEEN: f32 = 6.0;

/// How a video is laid out: the same for the whole of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub shape: Shape,
    /// The frame, in dots, and in points.
    pub frame: [u32; 2],
    pub points: Vec2,
    /// The band's height, from the frame's top.
    pub band: f32,
    /// Where the band's words begin, from the frame's top: under what
    /// a phone's own controls cover, on the tallest shape.
    pub words_from: f32,
    /// The part of the frame the window shows in.
    pub stage: Rect,
    /// How large the copy's window is, in points.
    pub window: Vec2,
}

impl Layout {
    /// How many dots a point of the frame is.
    pub fn dense(&self) -> f32 {
        self.frame[0] as f32 / self.points.x
    }

    /// The frame's size in points, for a shape and a window, before
    /// anything is laid out in it.
    pub fn points_of(shape: Shape, window: Vec2, frame: [u32; 2]) -> Vec2 {
        match shape.phone() {
            false => window,
            true => vec2(PHONE, PHONE * frame[1] as f32 / frame[0] as f32),
        }
    }

    /// Lays a video out: for its shape, the person's window, and every
    /// sentence it will show (the steps' and the closing line), the
    /// band being as tall as the tallest of them needs with 16 points
    /// above and below, and never over four tenths of the frame.
    pub fn of(painter: &egui::Painter, shape: Shape, window: Vec2, frame: [u32; 2], all: &[Words]) -> Layout {
        let points = Layout::points_of(shape, window, frame);
        let mut tallest = 0.0f32;
        for words in all {
            let mut tall = laid(painter, &words.main, shape, points.x, SEMIBOLD, Color32::WHITE)
                .size()
                .y;
            if !words.under.is_empty() {
                tall += BETWEEN + laid_under(painter, &words.under, shape, points.x).size().y;
            }
            tallest = tallest.max(tall);
        }
        // (The tallest shape keeps its top 8 % and its foot 17 % clear
        // of anything to read: a phone's own controls are over them.)
        let (top, foot) = match shape {
            Shape::Vertical => (0.08 * points.y, 0.17 * points.y),
            _ => (0.0, 0.0),
        };
        let band = (top + tallest + 32.0).min(0.4 * points.y).round();
        let stage = Rect::from_min_max(pos2(0.0, band), pos2(points.x, points.y - foot.round()));
        let window = match shape.phone() {
            // (As the window: the copy's is as much lower as the band is
            // tall, and shows whole under it.)
            false => vec2(window.x, (window.y - band).max(200.0)),
            true => window,
        };
        Layout {
            shape,
            frame,
            points,
            band,
            words_from: top,
            stage,
            window,
        }
    }

    /// The part of the copy's window that shows at rest: all of it, as
    /// the window; of a phone's shapes, as much as goes in the stage at
    /// the window's whole height (or its whole width), about a point
    /// across it.
    pub fn rest(&self, about: Pos2) -> Rect {
        let whole = Rect::from_min_size(Pos2::ZERO, self.window);
        if !self.shape.phone() {
            return whole;
        }
        let across = self.stage.width() / self.stage.height();
        let size = match self.window.y * across <= self.window.x {
            true => vec2(self.window.y * across, self.window.y),
            false => vec2(self.window.x, self.window.x / across),
        };
        within(Rect::from_center_size(about, size), whole)
    }

    /// The part of the copy's window the camera is to be on: at rest
    /// while the teacher is on the cloth (`cloth`, in the window; a
    /// phone's part of it moved to hold where the teacher is headed,
    /// where that's out of it), and in on a control off the cloth where
    /// the teacher is headed for one, by 1.6 as the window, and on a
    /// phone until 340 points fill the frame's width, by 1.3 at least
    /// and 2 at most. `now` is where it was to be until now: it stays
    /// while what it's headed for is still well within it.
    pub fn aim(&self, cloth: Rect, headed: Option<Pos2>, now: Rect) -> Rect {
        let whole = Rect::from_min_size(Pos2::ZERO, self.window);
        let on_cloth = cloth.is_positive() && cloth.is_finite();
        let rest = self.rest(if on_cloth { cloth.center() } else { whole.center() });
        let Some(headed) = headed else {
            return rest;
        };
        let same = |size: Vec2| (now.size() - size).length() < 0.5;
        if !on_cloth || cloth.contains(headed) {
            if rest.contains(headed) {
                return rest;
            }
            if same(rest.size()) && now.contains(headed) {
                return now;
            }
            return within(
                Rect::from_center_size(pos2(headed.x, rest.center().y), rest.size()),
                whole,
            );
        }
        let closer = match self.shape.phone() {
            true => (rest.width() / NEAR).clamp(CLOSER.0, CLOSER.1),
            false => WIDE_CLOSER,
        };
        let size = rest.size() / closer;
        let there = within(Rect::from_center_size(headed, size), whole);
        // (A move of under 12 % of what shows isn't made.)
        let moved = (there.center() - now.center()).length();
        if same(size) && moved < 0.12 * size.x && now.shrink(4.0).contains(headed) {
            return now;
        }
        there
    }

    /// Where a point of the copy's window is in the frame, the camera
    /// being on `seen` of the window.
    pub fn placed(&self, seen: Rect, at: Pos2) -> Pos2 {
        let by = self.stage.width() / seen.width();
        self.stage.min + (at - seen.min) * by
    }
}

/// A part of the window moved, not resized, to lie within it.
pub fn within(part: Rect, whole: Rect) -> Rect {
    let by = vec2(
        (whole.left() - part.left()).max(0.0) - (part.right() - whole.right()).max(0.0),
        (whole.top() - part.top()).max(0.0) - (part.bottom() - whole.bottom()).max(0.0),
    );
    part.translate(by)
}

/// A video's camera: the part of the copy's window it's on, and how
/// fast that's changing. It goes to where it's sent as something heavy
/// on a spring that never swings past: there in about 1.2 s.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    /// Its middle and its width, and how fast each changes a second.
    at: [f32; 3],
    going: [f32; 3],
    tall: f32,
}

impl Camera {
    pub fn at(seen: Rect) -> Camera {
        Camera {
            at: [seen.center().x, seen.center().y, seen.width()],
            going: [0.0; 3],
            tall: seen.height() / seen.width(),
        }
    }

    pub fn seen(&self) -> Rect {
        let [x, y, wide] = self.at;
        Rect::from_center_size(pos2(x, y), vec2(wide, wide * self.tall))
    }

    /// A moment passes (`passed` seconds) on its way to `to`, within
    /// the window (`whole`).
    pub fn goes(&mut self, to: Rect, whole: Rect, passed: f32) {
        let to = [to.center().x, to.center().y, to.width()];
        let was = self.seen().center();
        let eased = (-SPRING * passed).exp();
        for part in 0..3 {
            // (A spring that just doesn't swing, worked out exactly
            // for the moment that passed: it can't go past.)
            let away = self.at[part] - to[part];
            let pull = self.going[part] + SPRING * away;
            self.at[part] = to[part] + (away + pull * passed) * eased;
            self.going[part] = (self.going[part] - pull * SPRING * passed) * eased;
        }
        // Its middle no faster than half the window's width a second.
        let most = 0.5 * whole.width();
        let moved = pos2(self.at[0], self.at[1]) - was;
        if moved.length() > most * passed {
            let held = was + moved.normalized() * most * passed;
            (self.at[0], self.at[1]) = (held.x, held.y);
            let going = moved.normalized() * most;
            (self.going[0], self.going[1]) = (going.x, going.y);
        }
        // And never out of the window.
        let seen = within(self.seen(), whole);
        (self.at[0], self.at[1]) = (seen.center().x, seen.center().y);
    }
}

/// How fast the camera's spring pulls: there, to a hundredth, in 1.2 s.
const SPRING: f32 = 6.0;

/// How close the camera comes in on a control off the cloth: on a
/// phone, until so many points of the window fill the frame's width,
/// by so much at least and at most; as the window, by so much.
const NEAR: f32 = 340.0;
const CLOSER: (f32, f32) = (1.3, 2.0);
const WIDE_CLOSER: f32 = 1.6;

/// What a frame shows over the window, at one moment.
#[derive(Clone, Debug, Default)]
pub struct Told<'a> {
    /// The step's words, and how long they've been up.
    pub words: Option<(&'a Words, f64)>,
    /// The card: its words, and how much of them and of its ground
    /// there is.
    pub card: Option<(&'a str, f32, f32)>,
    /// The teacher's pointer, in the copy's window, and how strong.
    pub pointer: Option<(Pos2, f32)>,
    /// The keys just pressed.
    pub keys: Option<&'a str>,
}

/// Draws a frame: the window as the camera has it (`seen`, of the
/// copy's window, which is the picture `window`), the pointer and the
/// keys over it, the band with its words, and the card.
pub fn paint(painter: &egui::Painter, layout: &Layout, window: egui::TextureId, seen: Rect, told: &Told<'_>) {
    let whole = Rect::from_min_size(Pos2::ZERO, layout.points);
    painter.rect_filled(whole, 0.0, GROUND);
    let part = Rect::from_min_max(
        (seen.min.to_vec2() / layout.window).to_pos2(),
        (seen.max.to_vec2() / layout.window).to_pos2(),
    );
    painter.image(window, layout.stage, part, Color32::WHITE);
    let staged = painter.with_clip_rect(layout.stage);
    if let Some((at, strength)) = told.pointer {
        crate::teacher::arrow(&staged, layout.placed(seen, at), 1.7, strength);
    }
    if let Some(keys) = told.keys {
        let words = staged.layout_no_wrap(keys.to_string(), theme::font(17.0, SEMIBOLD), Color32::WHITE);
        let size = words.size() + vec2(28.0, 16.0);
        let at = pos2(layout.stage.center().x, layout.stage.bottom() - 26.0 - size.y / 2.0);
        let chip = Rect::from_center_size(at, size);
        staged.rect_filled(chip, 9.0, Color32::from_rgba_unmultiplied(12, 12, 14, 225));
        staged.galley(chip.min + vec2(14.0, 8.0), words, Color32::WHITE);
    }
    // The band, and the ground under a phone's stage.
    painter.rect_filled(
        Rect::from_min_max(whole.min, pos2(whole.right(), layout.band)),
        0.0,
        GROUND,
    );
    if layout.stage.bottom() < whole.bottom() {
        let foot = Rect::from_min_max(pos2(0.0, layout.stage.bottom()), whole.max);
        painter.rect_filled(foot, 0.0, GROUND);
    }
    if let Some((words, age)) = told.words {
        // (They come in over 0.3 s, rising 7 points.)
        let come = (age / 0.3).clamp(0.0, 1.0) as f32;
        let rise = 7.0 * (1.0 - come);
        let main = laid(
            painter,
            &words.main,
            layout.shape,
            layout.points.x,
            SEMIBOLD,
            Color32::WHITE,
        );
        let under = (!words.under.is_empty()).then(|| laid_under(painter, &words.under, layout.shape, layout.points.x));
        let tall = main.size().y + under.as_ref().map_or(0.0, |under| BETWEEN + under.size().y);
        let room = layout.band - layout.words_from;
        let top = layout.words_from + ((room - tall) / 2.0).max(0.0) + rise;
        let middle = layout.points.x / 2.0;
        let down = main.size().y;
        painter.galley_with_override_text_color(pos2(middle, top), main, Color32::WHITE.gamma_multiply(come));
        if let Some(under) = under {
            painter.galley_with_override_text_color(
                pos2(middle, top + down + BETWEEN),
                under,
                GREY.gamma_multiply(come),
            );
        }
    }
    if let Some((title, words, ground)) = told.card
        && ground > 0.0
    {
        painter.rect_filled(whole, 0.0, NAVY.gamma_multiply(ground));
        let sizes = if layout.shape.phone() {
            [40.0, 34.0, 30.0, 26.0]
        } else {
            [56.0, 48.0, 40.0, 34.0]
        };
        let lay = |size: f32, most: usize| {
            let font = theme::font(size, SEMIBOLD);
            let mut job = egui::text::LayoutJob::simple(title.to_string(), font, Color32::WHITE, 0.8 * layout.points.x);
            job.halign = egui::Align::Center;
            job.wrap.max_rows = most;
            painter.layout_job(job)
        };
        let fits = sizes
            .iter()
            .map(|size| lay(*size, usize::MAX))
            .find(|laid| laid.rows.len() <= 4);
        let laid = fits.unwrap_or_else(|| lay(sizes[3], 4));
        let at = pos2(whole.center().x, whole.center().y - laid.size().y / 2.0);
        painter.galley_with_override_text_color(at, laid, Color32::WHITE.gamma_multiply(words * ground));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_steps_sentence_is_shown_by_its_first_clause_where_enough_is_left_of_it() {
        // Whole, without its full stop.
        assert_eq!(caption("Draw a square."), "Draw a square");
        assert_eq!(caption("  Draw a square  "), "Draw a square");
        // Cut at the first full stop, semicolon or colon a space
        // follows, and at a bracket, four words or more being left.
        assert_eq!(
            caption("Take the Rectangle tool now. Then drag across the cloth."),
            "Take the Rectangle tool now"
        );
        assert_eq!(
            caption("Pick the square you drew; its settings show at the right."),
            "Pick the square you drew"
        );
        assert_eq!(
            caption("Set the angle to 45: the rows turn with it."),
            "Set the angle to 45"
        );
        assert_eq!(
            caption("Drag from corner to corner (hold Shift for a square)."),
            "Drag from corner to corner"
        );
        // Fewer than four words before the cut: the whole of it.
        assert_eq!(
            caption("Now this. Then drag across the cloth."),
            "Now this. Then drag across the cloth"
        );
        assert_eq!(caption("Fill (tatami): the usual one."), "Fill (tatami): the usual one");
        // (A stop inside a number is no end of a clause.)
        assert_eq!(caption("Set the spacing to 0.4 mm."), "Set the spacing to 0.4 mm");
        assert_eq!(caption(""), "");
    }

    #[test]
    fn the_line_under_a_sentence_names_what_the_sentence_doesnt() {
        let names = |these: &[&str]| these.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        let used = names(&["Rectangle", "Stitch", "Rectangle", "Zoom to Fit"]);
        assert_eq!(
            unnamed("Draw a square.", &used),
            names(&["Rectangle", "Stitch", "Zoom to Fit"])
        );
        // (However it's written there.)
        assert_eq!(
            unnamed("Take the rectangle tool, then zoom to fit.", &used),
            names(&["Stitch"])
        );
        assert!(unnamed("Rectangle, Stitch, Zoom to Fit.", &used).is_empty());
        let words = Words::of("Draw a square. Like this.", &used);
        assert_eq!(words.main, "Draw a square. Like this");
        assert_eq!(words.under, "Rectangle · Stitch · Zoom to Fit");
    }

    #[test]
    fn the_card_stays_longer_for_a_longer_title_within_its_limits() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(near(stay("Square"), 0.9), "{}", stay("Square"));
        assert!(
            near(stay("How to draw a square"), 1.2),
            "{}",
            stay("How to draw a square")
        );
        assert!(near(stay("A lesson with a title of a great many words in it"), 1.5));
        // In over 0.3 s, whole while it stays, its words out over 0.25,
        // its ground cleared over 0.3 more.
        let title = "How to draw a square";
        assert!(near(card_lasts(title), 0.3 + 1.2 + 0.25 + 0.3));
        assert_eq!(card_at(title, 0.0), (0.0, 1.0));
        assert_eq!(card_at(title, 0.15), (0.5, 1.0));
        assert_eq!(card_at(title, 1.0), (1.0, 1.0));
        assert_eq!(card_at(title, 1.5 + 0.25), (0.0, 1.0));
        assert_eq!(card_at(title, 1.5 + 0.25 + 0.15), (0.0, 0.5));
        assert_eq!(card_at(title, 9.0), (0.0, 0.0));
    }

    #[test]
    fn a_shapes_frame_is_the_windows_or_a_phones_1080_across() {
        let window = vec2(1180.0, 760.0);
        assert_eq!(Shape::Window.frame(window, 2.0), [1180, 760]);
        assert_eq!(Shape::Window.frame(window, 1.0), [1180, 760]);
        assert_eq!(Shape::Square.frame(window, 2.0), [1080, 1080]);
        assert_eq!(Shape::Portrait.frame(window, 2.0), [1080, 1350]);
        assert_eq!(Shape::Vertical.frame(window, 2.0), [1080, 1920]);
        assert_eq!(Shape::Vertical.frame(window, 1.0), [1080, 1920]);
        // A window with fewer than 800 dots across to show: 720.
        let small = vec2(700.0, 500.0);
        assert_eq!(Shape::Square.frame(small, 1.0), [720, 720]);
        assert_eq!(Shape::Portrait.frame(small, 1.0), [720, 900]);
        assert_eq!(Shape::Vertical.frame(small, 1.0), [720, 1280]);
        assert_eq!(Shape::Square.frame(small, 2.0), [1080, 1080]);
        assert_eq!(Shape::Window.frame(small, 1.0), [700, 500]);
    }

    #[test]
    fn a_lesson_closes_on_the_same_line_each_time_and_lessons_on_different_ones() {
        let lines = 16;
        let one = closing_of("A square", 3, lines);
        assert!(one < lines);
        assert_eq!(one, closing_of("A square", 3, lines));
        let others: std::collections::BTreeSet<usize> =
            (["A square", "A star", "Satin by hand", "Fill angles", "Leaf"].iter())
                .flat_map(|title| (1..6).map(|steps| closing_of(title, steps, lines)))
                .collect();
        assert!(others.len() >= 8, "{others:?}");
        assert!(others.iter().all(|line| *line < lines));
    }

    /// A drawing with the app's fonts in it, to lay words out in.
    fn drawn<T>(size: Vec2, dense: f32, draw: impl FnOnce(&egui::Painter) -> T) -> T {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut draw = Some(draw);
        let mut made = None;
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..egui::RawInput::default()
        };
        if let Some(viewport) = input.viewports.get_mut(&egui::ViewportId::ROOT) {
            viewport.native_pixels_per_point = Some(dense);
        }
        let mut out = ctx.run_ui(input, |ui| {
            if let Some(draw) = draw.take() {
                made = Some(draw(ui.painter()));
            }
        });
        out.textures_delta.clear();
        made.expect("drawn once")
    }

    #[test]
    fn the_band_is_as_tall_as_the_longest_sentence_needs_and_the_window_shows_under_it() {
        let window = vec2(1180.0, 760.0);
        let short = [Words::of("Draw a square.", &[])];
        let long = [
            Words::of("Draw a square.", &[]),
            Words::of(
                "Take the Rectangle tool from the tools' bar at the left of the window and drag it across the middle of the cloth from one corner to the other",
                &["Stitch".to_string()],
            ),
        ];
        let frame = Shape::Window.frame(window, 2.0);
        let (low, tall) = drawn(window, 1.0, |painter| {
            (
                Layout::of(painter, Shape::Window, window, frame, &short),
                Layout::of(painter, Shape::Window, window, frame, &long),
            )
        });
        // As the window: the frame is the window's, a point a point;
        // one line of 40 points with 16 above and below; and the copy's
        // window is as much lower, showing whole under the band.
        assert_eq!((low.points, low.dense()), (window, 1.0));
        assert!((70.0..=90.0).contains(&low.band), "{}", low.band);
        assert_eq!(low.window, vec2(1180.0, 760.0 - low.band));
        assert_eq!(low.stage, Rect::from_min_max(pos2(0.0, low.band), pos2(1180.0, 760.0)));
        assert_eq!(
            low.rest(pos2(300.0, 300.0)),
            Rect::from_min_size(Pos2::ZERO, low.window)
        );
        // The longest sentence sets it: more lines, and the line under.
        assert!(tall.band > low.band + 40.0, "{} and {}", tall.band, low.band);
        assert!(tall.band <= 0.4 * 760.0);
        // A phone's: 540 points across, two dots a point; the copy's
        // window as the person's; a part of it showing, as tall as the
        // window, within it, about the point it's asked about.
        let frame = Shape::Vertical.frame(window, 2.0);
        let phone = drawn(vec2(540.0, 960.0), 2.0, |painter| {
            Layout::of(painter, Shape::Vertical, window, frame, &short)
        });
        assert_eq!(
            (phone.points, phone.dense(), phone.window),
            (vec2(540.0, 960.0), 2.0, window)
        );
        // (Its top 8 % and its foot 17 % clear.)
        assert!((phone.words_from - 0.08 * 960.0).abs() < 0.01);
        assert!((phone.stage.bottom() - 0.83 * 960.0).abs() <= 1.0, "{:?}", phone.stage);
        assert!(phone.band >= phone.words_from + 34.0 + 32.0 - 1.0 && phone.band <= 0.4 * 960.0);
        let rest = phone.rest(pos2(500.0, 380.0));
        assert_eq!((rest.top(), rest.height()), (0.0, 760.0));
        assert!((rest.width() / rest.height() - phone.stage.width() / phone.stage.height()).abs() < 1e-4);
        assert!((rest.center().x - 500.0).abs() < 0.01);
        // (Never past the window's edge.)
        assert_eq!(phone.rest(pos2(10.0, 380.0)).left(), 0.0);
        assert_eq!(phone.rest(pos2(1170.0, 380.0)).right(), 1180.0);
        // A point of the window is in the frame where the camera has it.
        let at = phone.placed(rest, rest.center());
        assert!((at - phone.stage.center()).length() < 0.01);
    }

    #[test]
    fn the_camera_rests_on_the_cloth_and_comes_in_on_a_control_off_it() {
        let window = vec2(1180.0, 760.0);
        let words = [Words::of("Draw a square.", &[])];
        // The cloth: between the tools at the left and the panels at the right.
        let cloth = Rect::from_min_max(pos2(66.0, 120.0), pos2(880.0, 730.0));
        let (tool, row) = (pos2(22.0, 312.0), pos2(1030.0, 230.0));
        let frame = Shape::Vertical.frame(window, 2.0);
        let phone = drawn(vec2(540.0, 960.0), 2.0, |painter| {
            Layout::of(painter, Shape::Vertical, window, frame, &words)
        });
        let whole = Rect::from_min_size(Pos2::ZERO, phone.window);
        let rest = phone.rest(cloth.center());
        // Nothing shown, or the teacher on the cloth: at rest.
        assert_eq!(phone.aim(cloth, None, rest), rest);
        assert_eq!(phone.aim(cloth, Some(cloth.center()), rest), rest);
        // Off the cloth, on a control: in on it, by 1.3 at least and 2 at
        // most, in the picture's own shape, within the window.
        for control in [tool, row] {
            let seen = phone.aim(cloth, Some(control), rest);
            assert!(seen.contains(control) && whole.contains_rect(seen), "{seen:?}");
            let closer = rest.width() / seen.width();
            assert!((1.3..=2.0).contains(&closer), "{closer}");
            assert!((seen.width() / seen.height() - rest.width() / rest.height()).abs() < 1e-3);
            // A little further along the same bar: the camera stays.
            assert_eq!(phone.aim(cloth, Some(control + vec2(0.0, 30.0)), seen), seen);
            // Back on the cloth: out again.
            assert_eq!(phone.aim(cloth, Some(cloth.center()), seen), rest);
        }
        // On the cloth but out of the part that shows: the part moves to
        // hold it, no closer.
        let far = pos2(cloth.right() - 10.0, 400.0);
        let moved = phone.aim(cloth, Some(far), rest);
        assert!(
            moved.contains(far) && (moved.size() - rest.size()).length() < 0.01,
            "{moved:?}"
        );
        // As the window: all of it while on the cloth, and in by 1.6 on a
        // control off it.
        let frame = Shape::Window.frame(window, 2.0);
        let wide = drawn(window, 1.0, |painter| {
            Layout::of(painter, Shape::Window, window, frame, &words)
        });
        let all = Rect::from_min_size(Pos2::ZERO, wide.window);
        assert_eq!(wide.aim(cloth, Some(cloth.center()), all), all);
        let seen = wide.aim(cloth, Some(tool), all);
        assert!((all.width() / seen.width() - 1.6).abs() < 1e-3, "{seen:?}");
        assert!(seen.contains(tool) && all.contains_rect(seen));
    }

    #[test]
    fn the_camera_gets_where_its_going_in_about_a_second_and_never_past_it() {
        let whole = Rect::from_min_size(Pos2::ZERO, vec2(1180.0, 760.0));
        let rest = Rect::from_min_size(pos2(200.0, 0.0), vec2(660.0, 760.0));
        let near = Rect::from_min_size(pos2(0.0, 100.0), vec2(340.0, 391.5));
        let mut camera = Camera::at(rest);
        assert_eq!(camera.seen(), rest);
        let (mut widths, mut fastest) = (vec![rest.width()], 0.0f32);
        for _ in 0..36 {
            let before = camera.seen().center();
            camera.goes(near, whole, 1.0 / 30.0);
            widths.push(camera.seen().width());
            fastest = fastest.max((camera.seen().center() - before).length() * 30.0);
            assert!(whole.expand(0.01).contains_rect(camera.seen()));
        }
        // After 1.2 s it's there, to within a fiftieth; it never went
        // past; and its middle never moved faster than half the window's
        // width a second.
        let seen = camera.seen();
        assert!((seen.width() - 340.0).abs() < 0.02 * 320.0, "{seen:?}");
        assert!((seen.center() - near.center()).length() < 8.0, "{seen:?}");
        assert!(widths.windows(2).all(|pair| pair[1] <= pair[0] + 0.01), "{widths:?}");
        assert!(widths.iter().all(|width| *width >= 340.0 - 0.5));
        assert!(fastest <= 590.0 + 1.0, "{fastest}");
        // Half way, it's on its way: neither there nor where it was.
        assert!(widths[9] < 640.0 && widths[9] > 360.0, "{}", widths[9]);
    }
}
