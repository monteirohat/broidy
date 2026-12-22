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

    /// The part of the window the camera is on for something off the
    /// cloth that spans `about`: as close as it comes (on a phone until
    /// 340 points fill the frame's width; as the window, by 2), or less
    /// close where `about` with 40 points round it wouldn't go in; none
    /// where that would be by less than 1.3.
    fn near(&self, rest: Rect, about: Rect) -> Option<Rect> {
        let whole = Rect::from_min_size(Pos2::ZERO, self.window);
        let closest = match self.shape.phone() {
            true => (rest.width() / NEAR).clamp(CLOSER.0, CLOSER.1),
            false => CLOSER.1,
        };
        let room = about.size() + Vec2::splat(2.0 * ROUND);
        let closer = closest.min(rest.width() / room.x).min(rest.height() / room.y);
        (closer >= CLOSER.0).then(|| within(Rect::from_center_size(about.center(), rest.size() / closer), whole))
    }

    /// Where the camera comes in, for a lesson played ahead: see
    /// [`Stay`].
    pub fn stays(&self, cloth: Rect, track: &[Moment]) -> Vec<Stay> {
        let whole = Rect::from_min_size(Pos2::ZERO, self.window);
        let on_cloth = cloth.is_positive() && cloth.is_finite();
        let rest = self.rest(if on_cloth { cloth.center() } else { whole.center() });
        // Each visit off the cloth: from when to when, how long it
        // lasts in the video, what it spans, whether it begins in the
        // lesson's last action, and how long before it the teacher was
        // on the cloth.
        struct Visit {
            from: f64,
            to: f64,
            lasts: f64,
            about: Rect,
            last: bool,
            after: f64,
            /// All of it with a menu or a list open.
            menu: bool,
            /// Where the teacher was on the cloth since the visit
            /// before.
            since: Option<Rect>,
        }
        let mut visits: Vec<Visit> = Vec::new();
        let (mut open, mut after, mut since) = (None::<Visit>, f64::MAX, None::<Rect>);
        for moment in track {
            // (Somewhere else off the cloth, too far to show with
            // where it was: another visit, with no time between.)
            let point = moment.headed.filter(|_| moment.off);
            if let (Some(at), Some(visit)) = (point, &open)
                && self.near(rest, visit.about.union(Rect::from_min_max(at, at))).is_none()
            {
                visits.extend(open.take());
                after = 0.0;
            }
            match (point, &mut open) {
                (Some(at), Some(visit)) => {
                    (visit.to, visit.lasts) = (moment.at, visit.lasts + moment.lasts);
                    visit.about.extend_with(at);
                    visit.menu &= moment.menu;
                }
                (Some(at), None) => {
                    open = Some(Visit {
                        from: moment.at,
                        to: moment.at,
                        lasts: moment.lasts,
                        about: Rect::from_min_max(at, at),
                        last: moment.last,
                        after,
                        menu: moment.menu,
                        since: since.take(),
                    });
                }
                (None, _) => {
                    if let Some(visit) = open.take() {
                        visits.push(visit);
                        after = 0.0;
                    }
                    after = (after + moment.lasts).min(f64::MAX);
                    if let Some(at) = moment.headed {
                        since = Some(since.map_or(Rect::from_min_max(at, at), |since| {
                            since.union(Rect::from_min_max(at, at))
                        }));
                    }
                }
            }
        }
        visits.extend(open);
        // Two visits close together are one stay, where they show
        // together with wherever the teacher was between them, as close
        // as either would be shown by itself.
        let mut stays: Vec<Visit> = Vec::new();
        for visit in visits {
            let with = |before: &Visit| {
                let both = before.about.union(visit.about);
                visit.since.map_or(both, |since| both.union(since))
            };
            let as_close = |before: &Visit| {
                let alone = [before.about, visit.about].map(|about| self.near(rest, about).map(|seen| seen.width()));
                let (Some(together), [Some(one), Some(other)]) = (self.near(rest, with(before)), alone) else {
                    return false;
                };
                together.width() <= one.max(other) + 0.5
            };
            if let Some(before) = stays.last_mut()
                && visit.after < STAY
                && as_close(before)
            {
                before.to = visit.to;
                before.lasts += visit.after + visit.lasts;
                before.about = with(before);
                before.menu &= visit.menu;
            } else {
                stays.push(visit);
            }
        }
        // (A phone's picture comes in on an open menu too, short as
        // that is, for its rows to be read: the lesson waits for it.)
        let phone = self.shape.phone();
        (stays.iter())
            .filter(|stay| (stay.lasts >= STAY || (phone && stay.menu && stay.lasts >= MENU_STAY)) && !stay.last)
            .filter_map(|stay| {
                let seen = self.near(rest, stay.about)?;
                Some(Stay {
                    from: stay.from,
                    to: stay.to,
                    seen,
                    waits: stay.menu && stay.lasts < STAY,
                })
            })
            .collect()
    }

    /// The part of the copy's window the camera is to be on out of a
    /// stay: at rest (`cloth` is the cloth, in the window), never
    /// closer; and where the teacher is headed out of what shows there,
    /// a part as large that holds it, which a phone's shapes have and
    /// the window's hasn't. `now` is where it was to be until now: it
    /// stays while what the teacher is headed for is in it.
    pub fn aim(&self, cloth: Rect, headed: Option<Pos2>, now: Rect) -> Rect {
        let whole = Rect::from_min_size(Pos2::ZERO, self.window);
        let on_cloth = cloth.is_positive() && cloth.is_finite();
        let rest = self.rest(if on_cloth { cloth.center() } else { whole.center() });
        let Some(headed) = headed else {
            return rest;
        };
        // (It moves only when there's reason: where it is holds what
        // the teacher is headed for, it stays.)
        if (now.size() - rest.size()).length() < 0.5 && now.contains(headed) {
            return now;
        }
        if rest.contains(headed) {
            return rest;
        }
        within(Rect::from_center_size(headed, rest.size()), whole)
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

/// A moment of a lesson played ahead of its video, with no frame drawn:
/// when it is, by the lesson's own time (which goes at the lesson's
/// pace, and not while the camera is waited for); how long it lasts in
/// the video; where the teacher's pointer is headed; whether that's off
/// the cloth (a tool, a panel's control, a menu or a list that's open);
/// and whether it's in the lesson's last action.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    pub at: f64,
    pub lasts: f64,
    pub headed: Option<Pos2>,
    pub off: bool,
    /// A menu or a list is open, or a command is being chosen from the
    /// menus.
    pub menu: bool,
    pub last: bool,
}

/// A stay of the camera off the cloth: from when to when, by the
/// lesson's own time, and the part of the window it's on meanwhile.
/// The camera comes in only where the teacher will be off the cloth
/// for 1.6 s of the video or more, long enough for it to arrive and
/// rest; two visits less than that apart, near enough to show
/// together, are one stay; and it never comes in for the lesson's last
/// action.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stay {
    pub from: f64,
    pub to: f64,
    pub seen: Rect,
    /// The lesson waits for the camera to be there: a menu's rows are
    /// chosen from too soon to be read otherwise.
    pub waits: bool,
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
        // And never out of the window: no wider than goes in about
        // where its middle is (its middle is never pushed along faster
        // to make room).
        let (x, y) = (self.at[0], self.at[1]);
        let across = 2.0 * (x - whole.left()).min(whole.right() - x);
        let down = 2.0 * (y - whole.top()).min(whole.bottom() - y) / self.tall;
        let most_wide = across.min(down).max(1.0);
        if self.at[2] > most_wide {
            (self.at[2], self.going[2]) = (most_wide, 0.0);
        }
    }
}

/// How fast the camera's spring pulls: there, to a hundredth, in 1.2 s.
const SPRING: f32 = 6.0;

/// How close the camera comes in on a control off the cloth: on a
/// phone, until so many points of the window fill the frame's width,
/// by so much at least and at most; as the window, by so much.
const NEAR: f32 = 340.0;
const CLOSER: (f32, f32) = (1.3, 2.0);
/// How much room is kept round what a stay shows; and how long the
/// teacher is off the cloth for the camera to come in, seconds of the
/// video: long enough for it to arrive and rest.
const ROUND: f32 = 40.0;
const STAY: f64 = 1.6;

/// How long a menu or a list is open, at the least, for a phone's
/// picture to come in on it: longer than a title pressed and left.
const MENU_STAY: f64 = 0.5;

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
}

/// Draws a frame: the window as the camera has it (`seen`, of the
/// copy's window, which is the picture `window`), the pointer and the
/// band with its words, and the card.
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

    /// A lesson played ahead: the teacher so long (seconds of the video)
    /// at each place in turn, off the cloth or on it, at the pace of 1.25.
    fn played(visits: &[(f64, Pos2, bool)], last_is_the_last: bool) -> Vec<Moment> {
        let mut track = Vec::new();
        let mut at = 0.0;
        for (which, (seconds, place, off)) in visits.iter().enumerate() {
            for _ in 0..(seconds * 60.0).round() as usize {
                track.push(Moment {
                    at,
                    lasts: 1.0 / 60.0,
                    headed: Some(*place),
                    off: *off,
                    menu: *off && place.y < 60.0,
                    last: last_is_the_last && which + 1 == visits.len(),
                });
                at += 1.25 / 60.0;
            }
        }
        track
    }

    #[test]
    fn the_camera_comes_in_only_where_the_teacher_stays_off_the_cloth_and_once_for_two_visits_close_together() {
        let window = vec2(1180.0, 760.0);
        let words = [Words::of("Draw a square.", &[])];
        // The cloth: between the tools at the left and the panels at the right.
        let cloth = Rect::from_min_max(pos2(66.0, 120.0), pos2(880.0, 730.0));
        let (tool, width, height) = (pos2(22.0, 312.0), pos2(1010.0, 640.0), pos2(1100.0, 640.0));
        let (menu, far) = (pos2(110.0, 20.0), pos2(cloth.right() - 10.0, 400.0));
        let middle = cloth.center();
        let frame = Shape::Vertical.frame(window, 2.0);
        let phone = drawn(vec2(540.0, 960.0), 2.0, |painter| {
            Layout::of(painter, Shape::Vertical, window, frame, &words)
        });
        let whole = Rect::from_min_size(Pos2::ZERO, phone.window);
        let rest = phone.rest(middle);
        // A tool taken on the way (half a second), a stay at the Width
        // field, on the cloth beside the panel for half a second, the
        // Height field beside it for a second, the cloth again, and a
        // menu's title pressed and left.
        let beside = pos2(cloth.right() - 10.0, 600.0);
        let track = played(
            &[
                (1.0, middle, false),
                (0.5, tool, true),
                (2.0, middle, false),
                (2.0, width, true),
                (0.5, beside, false),
                (1.0, height, true),
                (2.0, middle, false),
                (0.4, menu, true),
                (1.0, middle, false),
            ],
            false,
        );
        let stays = phone.stays(cloth, &track);
        // One stay: from the Width field to the Height field, the two
        // visits one; not the tool, and not the menu.
        assert_eq!(stays.len(), 1, "{stays:?}");
        let stay = &stays[0];
        assert!(
            (stay.from - 3.5 * 1.25).abs() < 0.05 && (stay.to - 7.0 * 1.25).abs() < 0.05,
            "{stay:?}"
        );
        // In on both, by 1.3 at least and 2 at most, in the picture's own
        // shape, within the window.
        assert!(stay.seen.contains(width) && stay.seen.contains(height) && whole.contains_rect(stay.seen));
        let closer = rest.width() / stay.seen.width();
        assert!((1.3..=2.0).contains(&closer), "{closer}");
        assert!((stay.seen.width() / stay.seen.height() - rest.width() / rest.height()).abs() < 1e-3);
        // Two visits further apart than the camera takes to rest are two
        // stays; a stay of under 1.6 s is none; and neither is one that's
        // the lesson's last thing.
        let apart = [
            (2.0, width, true),
            (2.0, middle, false),
            (2.0, tool, true),
            (1.0, middle, false),
        ];
        assert_eq!(phone.stays(cloth, &played(&apart, false)).len(), 2);
        let brief = [(1.0, middle, false), (1.5, width, true), (1.0, middle, false)];
        assert_eq!(phone.stays(cloth, &played(&brief, false)), []);
        let ends = [(1.0, middle, false), (3.0, width, true)];
        assert_eq!(phone.stays(cloth, &played(&ends, true)), []);
        assert_eq!(phone.stays(cloth, &played(&ends, false)).len(), 1);
        // Two visits with the teacher between them somewhere that
        // doesn't show with them aren't one stay: a tool taken, the
        // design clicked across the cloth, and a button above the tools
        // pressed, each too short for a stay of its own, are none; and
        // two fields with the middle of the cloth clicked between them
        // are a stay each where each is long enough, and only the one
        // that is where the other isn't.
        let above = pos2(92.0, 80.0);
        let on_the_way = [
            (1.0, middle, false),
            (0.9, tool, true),
            (1.4, middle, false),
            (0.9, above, true),
            (1.0, middle, false),
        ];
        assert_eq!(phone.stays(cloth, &played(&on_the_way, false)), []);
        let there_and_back = |second: f64| {
            let track = [
                (1.0, middle, false),
                (2.0, width, true),
                (0.5, middle, false),
                (second, height, true),
                (1.0, middle, false),
            ];
            phone.stays(cloth, &played(&track, false))
        };
        assert_eq!(there_and_back(2.0).len(), 2);
        let one = there_and_back(1.0);
        assert_eq!(one.len(), 1, "{one:?}");
        assert!((one[0].to - 3.0 * 1.25).abs() < 0.05, "{one:?}");
        // A command chosen from the menus on the way to a field far from
        // it, with no time on the cloth between: the field's stay is its
        // own, after the menu's (which a phone's picture comes in on).

        let across = [
            (1.0, middle, false),
            (1.2, menu, true),
            (2.0, width, true),
            (1.0, middle, false),
        ];
        let stays = phone.stays(cloth, &played(&across, false));
        assert_eq!(stays.len(), 2, "{stays:?}");
        assert!(
            (stays[1].from - 2.2 * 1.25).abs() < 0.05 && stays[1].seen.contains(width),
            "{stays:?}"
        );
        assert!(stays[0].waits && !stays[1].waits);

        // Out of a stay the picture is at rest, never closer: on the
        // cloth, with nothing shown, and for a control off the cloth
        // that's in what shows. Where the teacher is headed out of what
        // shows, the part that shows goes along, as large.
        assert_eq!(phone.aim(cloth, None, rest), rest);
        assert_eq!(phone.aim(cloth, Some(middle), stay.seen), rest);
        for out in [far, tool, width] {
            let moved = phone.aim(cloth, Some(out), rest);
            assert!(
                moved.contains(out) && (moved.size() - rest.size()).length() < 0.01,
                "{moved:?}"
            );
            assert_eq!(phone.aim(cloth, Some(out + vec2(0.0, 30.0)), moved), moved);
        }
        // And it stays where it went while what the teacher does next
        // is in it: back on the cloth after the tool, no move.
        {
            let moved = phone.aim(cloth, Some(tool), rest);
            assert_eq!(phone.aim(cloth, Some(middle), moved), moved);
            assert_eq!(phone.aim(cloth, None, moved), rest);
        }
        // As the window: all of it out of a stay, wherever the teacher
        // is; and in by no more than 2 for one.
        let frame = Shape::Window.frame(window, 2.0);
        let wide = drawn(window, 1.0, |painter| {
            Layout::of(painter, Shape::Window, window, frame, &words)
        });
        let all = Rect::from_min_size(Pos2::ZERO, wide.window);
        for anywhere in [middle, tool, pos2(1010.0, 600.0)] {
            assert_eq!(wide.aim(cloth, Some(anywhere), all), all);
        }
        let stays = wide.stays(
            cloth,
            &played(
                &[
                    (1.0, middle, false),
                    (2.5, pos2(1010.0, 600.0), true),
                    (1.0, middle, false),
                ],
                false,
            ),
        );
        assert_eq!(stays.len(), 1);
        let closer = all.width() / stays[0].seen.width();
        assert!((1.3..=2.0).contains(&closer), "{closer}");
        assert!(stays[0].seen.contains(pos2(1010.0, 600.0)) && all.contains_rect(stays[0].seen));
        // A row of a list chosen on the way, well across the window from
        // the field that's stayed at, isn't one stay with it: the field
        // is shown as close as it would be by itself, and not from
        // further off for the row to be in the picture too.
        let (row, field) = (pos2(231.0, 552.0), pos2(1030.0, 610.0));
        let stays = wide.stays(
            cloth,
            &played(
                &[
                    (1.0, middle, false),
                    (0.8, row, true),
                    (0.5, row, false),
                    (2.5, field, true),
                    (1.0, middle, false),
                ],
                false,
            ),
        );
        assert_eq!(stays.len(), 1, "{stays:?}");
        let closer = all.width() / stays[0].seen.width();
        assert!(
            (closer - 2.0).abs() < 0.01 && !stays[0].seen.contains(row),
            "{closer} {stays:?}"
        );
        assert!((stays[0].from - 2.3 * 1.25).abs() < 0.05, "{stays:?}");
    }

    /// A phone's picture comes in on a menu that's open long enough for
    /// a row to be chosen, however short that is against a stay, and
    /// the lesson waits for it there; as the window, where a menu's rows
    /// are read as they are, it doesn't.
    #[test]
    fn a_phones_camera_comes_in_on_an_open_menu_and_the_lesson_waits_for_it() {
        let window = vec2(1180.0, 760.0);
        let words = [Words::of("Draw a square.", &[])];
        let cloth = Rect::from_min_max(pos2(66.0, 120.0), pos2(880.0, 730.0));
        let (title, row, middle) = (pos2(110.0, 20.0), pos2(170.0, 58.0), cloth.center());
        let track = played(
            &[
                (1.0, middle, false),
                (0.4, title, true),
                (0.5, row, true),
                (2.0, middle, false),
            ],
            false,
        );
        let frame = Shape::Vertical.frame(window, 2.0);
        let phone = drawn(vec2(540.0, 960.0), 2.0, |painter| {
            Layout::of(painter, Shape::Vertical, window, frame, &words)
        });
        let stays = phone.stays(cloth, &track);
        assert_eq!(stays.len(), 1, "{stays:?}");
        assert!(stays[0].waits && stays[0].seen.contains(title) && stays[0].seen.contains(row));
        assert!(phone.rest(middle).width() / stays[0].seen.width() >= 1.3);
        // A stay in a panel isn't waited for: the camera gets there
        // while the teacher is at work in it.
        let panel = played(
            &[
                (1.0, middle, false),
                (2.0, pos2(1010.0, 640.0), true),
                (1.0, middle, false),
            ],
            false,
        );
        assert!(!phone.stays(cloth, &panel)[0].waits);
        let frame = Shape::Window.frame(window, 2.0);
        let wide = drawn(window, 1.0, |painter| {
            Layout::of(painter, Shape::Window, window, frame, &words)
        });
        assert_eq!(wide.stays(cloth, &track), []);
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
