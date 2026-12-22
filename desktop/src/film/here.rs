//! A lesson's video recorded in the window: for a lesson that a copy
//! of the app can't carry out out of sight.
//!
//! The lesson plays in the person's own window, and each frame of the
//! video is made of a picture of that window, which the window itself
//! takes: the band, the card, the words and the teacher's pointer are
//! drawn over it as they are over a copy's (see [`super::look`]). As the
//! window, the frame is as much taller than the window as the band is
//! tall, the window not being made lower for it; a phone's shapes show
//! the part of the window they would of a copy's.
//!
//! Nothing is known ahead of where the teacher will stay, so the camera
//! never comes in: it's at rest, a phone's going along where the teacher
//! is headed out of what shows.

use super::look::{self, Camera, Layout, Words};
use super::{Asked, Failed, Frames, Making, Means, RATE, Shot, Sink, TAIL, Told, screen};
use eframe::egui;
use serde_json::Value;
use std::path::PathBuf;

/// How the lesson stands in a picture of the window: the step being
/// shown (0 before the first), where the teacher's pointer is, whether
/// it's pressing, the part of the window the camera is on, and whether
/// the lesson is over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stood {
    pub step: usize,
    pub pointer: Option<egui::Pos2>,
    pub pressing: bool,
    pub seen: egui::Rect,
    pub done: bool,
}

/// What makes a video of pictures of the window, a frame of each.
pub struct Recorder {
    screen: screen::Screen,
    over: egui::Context,
    /// The window's picture, as the frame's own drawing knows it.
    picture: Option<egui::TextureHandle>,
    layout: Layout,
    words: Vec<Words>,
    card: Option<String>,
    card_lasts: f64,
    closing: Words,
    theme: egui::Theme,
    sink: Option<Sink>,
    making: Making,
    to: PathBuf,
    frames: Option<Frames>,
    steps: Vec<Value>,
    /// The speed the lesson's bar is set to: the pace is never under it.
    bars: f32,
    camera: Option<Camera>,
    aim: egui::Rect,
    stayed: f64,
    /// How many frames it has made.
    made: u64,
    worded_since: (usize, f64),
    tail: Option<f64>,
    /// How its making stands, for whoever asks ([`Told`]): what draws
    /// and writes it, since when, and the computer's seconds its frames
    /// took to draw and to write.
    drawn_by: String,
    written_by: String,
    since: std::time::Instant,
    drawn_for: f64,
    looked_for: f64,
    written_for: f64,
}

impl Recorder {
    /// Begins a video of the window: so large, in points, and drawn at
    /// so many dots a point; its lessons played at `bars` by their bar.
    pub fn new(
        asked: &Asked,
        window: egui::Vec2,
        pixels_per_point: f32,
        bars: f32,
        means: &Means,
    ) -> Result<Recorder, Failed> {
        let mut screen = screen::Screen::new().map_err(Failed::NoScreen)?;
        let said = &crate::words::words().teach.video;
        let words = super::worded(&asked.staged, &asked.lesson);
        let card = (asked.card.as_deref().map(str::trim))
            .filter(|card| !card.is_empty())
            .map(str::to_string);
        let card_lasts = card.as_deref().map_or(0.0, look::card_lasts);
        let line = look::closing_of(card.as_deref().unwrap_or_default(), words.len(), said.closing.len());
        let closing = Words {
            main: said.closing[line].to_string(),
            under: String::new(),
        };
        let (shape, theme) = (asked.shape, asked.staged.theme);
        let over = egui::Context::default();
        crate::theme::apply(&over);
        // Laid out for the window as it is, which says how tall the band
        // is; and then, as the window, for one as much taller, so that
        // the window shows whole under the band.
        let frame = shape.frame(window, pixels_per_point);
        let points = Layout::points_of(shape, window, frame);
        let mut all = words.clone();
        all.push(closing.clone());
        let mut laid = None;
        // (Told from its first drawing how large a picture this computer
        // draws at once: the window's is larger than a drawing takes
        // unless it's told.)
        let first = egui::RawInput {
            max_texture_side: Some(screen.state().device.limits().max_texture_dimension_2d as usize),
            ..super::input(0.0, points, frame[0] as f32 / points.x, theme)
        };
        let egui::FullOutput {
            shapes,
            textures_delta: mut its,
            pixels_per_point: fine,
            ..
        } = over.run_ui(first, |ui| {
            let first = Layout::of(ui.painter(), shape, window, frame, &all);
            laid = Some(match shape.phone() {
                true => first,
                false => {
                    let taller = egui::vec2(window.x, window.y + first.band);
                    Layout::of(ui.painter(), shape, taller, shape.frame(taller, pixels_per_point), &all)
                }
            });
        });
        let layout = laid.ok_or_else(|| Failed::Why("The video couldn't be laid out.".into()))?;
        let warmed = screen.frame(
            screen::Drawn {
                ctx: &over,
                shapes,
                pixels_per_point: fine,
                size: layout.frame,
            },
            &its,
        );
        its.clear();
        warmed.map_err(Failed::Why)?;
        let making = Making(super::making_beside(&asked.to));
        let _ = std::fs::remove_file(&making.0);
        let sink = Sink::new(asked.kind, &means.way, layout.frame, &making.0).map_err(Failed::Why)?;
        let steps = (asked.lesson.get("steps").and_then(Value::as_array).cloned()).unwrap_or_default();
        Ok(Recorder {
            drawn_by: screen.drawn_by(),
            written_by: super::written_by(asked.kind, &means.way),
            since: std::time::Instant::now(),
            drawn_for: 0.0,
            looked_for: 0.0,
            written_for: 0.0,
            screen,
            over,
            picture: None,
            layout,
            words,
            worded_since: (1, card.as_deref().map_or(0.0, look::card_clears)),
            card,
            card_lasts,
            closing,
            theme,
            sink: Some(sink),
            making,
            to: asked.to.clone(),
            frames: means.frames.clone(),
            steps,
            bars,
            camera: None,
            aim: egui::Rect::from_min_size(egui::Pos2::ZERO, window),
            stayed: 0.0,
            made: 0,
            tail: None,
        })
    }

    /// How its making stands, `pictures` of the window asked for so
    /// far. (For a test's message.)
    pub fn told(&self, pictures: u64) -> Told {
        Told {
            drawn_by: self.drawn_by.clone(),
            written_by: self.written_by.clone(),
            ahead: false,
            drawings: pictures,
            frames: self.made,
            clock: self.made as f64 / RATE,
            tail: self.tail,
            laid: 0.0,
            drawn: self.drawn_for,
            looked: self.looked_for,
            written: self.written_for,
            lasted: self.since.elapsed().as_secs_f64(),
        }
    }

    /// How many frames it has made.
    pub fn made(&self) -> u64 {
        self.made
    }

    /// How long the card it opens on lasts: the lesson begins after it.
    pub fn card_lasts(&self) -> f64 {
        self.card_lasts
    }

    /// How far the video has come, 0 to 1: by the steps shown, as one
    /// made out of sight says it.
    pub fn share(&self, step: usize) -> f32 {
        if self.tail.is_some() {
            return 0.96;
        }
        let through = step.saturating_sub(1) as f32 / self.steps.len().max(1) as f32;
        0.02 + 0.93 * through.clamp(0.0, 1.0)
    }

    /// The pace the lesson is shown at from a step on (1 the first),
    /// the video being as long as `frames` of it are.
    pub fn pace(&self, from: usize, frames: u64) -> f32 {
        let left: f64 = (self.steps.iter().skip(from.saturating_sub(1))).map(super::guess).sum();
        super::pace(left, frames as f64 / RATE, self.bars)
    }

    /// The camera a frame's time on: at rest, or, of a phone's shapes,
    /// along where the teacher is headed out of what shows (`room`: the
    /// cloth, in the window). The part of the window it's on, and
    /// whether the lesson is to stay where it is until what it's headed
    /// for is in the picture (two and a half seconds at most).
    pub fn looks(&mut self, room: egui::Rect, headed: Option<egui::Pos2>) -> (egui::Rect, bool) {
        let whole = egui::Rect::from_min_size(egui::Pos2::ZERO, self.layout.window);
        let mut now = match self.camera {
            Some(camera) => camera,
            None => {
                let camera = Camera::at(self.layout.aim(room, None, whole));
                self.aim = camera.seen();
                camera
            }
        };
        self.aim = self.layout.aim(room, headed, self.aim);
        now.goes(self.aim, whole, (1.0 / RATE) as f32);
        if self.there_from(&now) {
            now = Camera::at(self.aim);
        }
        self.camera = Some(now);
        let seen = now.seen();
        let out = headed.is_some_and(|to| !seen.contains(to));
        let waits = out && !self.there_from(&now) && self.stayed < 2.5;
        self.stayed = if waits { self.stayed + 1.0 / RATE } else { 0.0 };
        (seen, waits)
    }

    /// (Within a point of where it's going, it's there.)
    fn there_from(&self, camera: &Camera) -> bool {
        let near = camera.seen();
        (near.center() - self.aim.center()).length() < 1.0 && (near.width() - self.aim.width()).abs() < 1.0
    }

    /// A frame, of a picture of the window and how the lesson stood in
    /// it. True: that was the video's last, the closing line held for
    /// as long as it's held.
    pub fn frame(&mut self, picture: &egui::ColorImage, stood: &Stood) -> Result<bool, String> {
        let clock = self.made as f64 / RATE;
        if stood.step != 0 && stood.step != self.worded_since.0 {
            self.worded_since = (stood.step, clock);
        }
        // (Over: the video stays on what the lesson left, once the
        // camera is back at rest.)
        let rests = self.camera.is_none_or(|camera| self.there_from(&camera));
        if stood.done && self.tail.is_none() && rests {
            self.tail = Some(clock);
        }
        // (A picture larger than this computer draws at once can't be
        // drawn into a frame.)
        let side = self.screen.state().device.limits().max_texture_dimension_2d as usize;
        if picture.size[0].max(picture.size[1]) > side {
            return Err(format!(
                "The window's picture, {} by {}, is larger than can be drawn.",
                picture.size[0], picture.size[1]
            ));
        }
        let drawing = std::time::Instant::now();
        let options = egui::TextureOptions::LINEAR;
        match &mut self.picture {
            Some(held) => held.set(picture.clone(), options),
            None => self.picture = Some(self.over.load_texture("the window", picture.clone(), options)),
        }
        let seen = self.picture.as_ref().map(egui::TextureHandle::id);
        let Some(seen) = seen else {
            return Err("The window's picture couldn't be kept.".into());
        };
        let (tail, since) = (self.tail, self.worded_since.1);
        let told = look::Told {
            words: match tail {
                Some(ended) => Some((&self.closing, clock - ended)),
                None if stood.step > 0 => self.words.get(stood.step - 1).map(|words| (words, clock - since)),
                None => (self.words.first())
                    .filter(|_| clock >= since)
                    .map(|words| (words, clock - since)),
            },
            card: self.card.as_deref().filter(|_| clock < self.card_lasts).map(|card| {
                let (words, ground) = look::card_at(card, clock);
                (card, words, ground)
            }),
            pointer: stood.pointer.map(|at| {
                let strength = match tail {
                    Some(ended) => 1.0 - ((clock - ended) / super::POINTER_GOES).clamp(0.0, 1.0) as f32,
                    None => 1.0,
                };
                (at, strength)
            }),
        };
        let layout = &self.layout;
        let egui::FullOutput {
            shapes,
            textures_delta: mut its,
            pixels_per_point,
            ..
        } = self.over.run_ui(
            egui::RawInput {
                max_texture_side: Some(side),
                ..super::input(clock, layout.points, layout.dense(), self.theme)
            },
            |ui| look::paint(ui.painter(), layout, seen, stood.seen, &told),
        );
        let drawn = screen::Drawn {
            ctx: &self.over,
            shapes,
            pixels_per_point,
            size: layout.frame,
        };
        let rgba = self.screen.frame(drawn, &its);
        its.clear();
        self.drawn_for += drawing.elapsed().as_secs_f64();
        let rgba = rgba?;
        let looking = std::time::Instant::now();
        if let Some(frames) = &self.frames {
            frames(&Shot {
                rgba: &rgba,
                size: self.layout.frame,
                at: clock,
                seen: stood.seen,
                pointer: stood.pointer,
                pressing: stood.pressing,
            });
        }
        self.looked_for += looking.elapsed().as_secs_f64();
        let writing = std::time::Instant::now();
        if let Some(sink) = &mut self.sink {
            sink.frame(&rgba, clock)?;
        }
        self.written_for += writing.elapsed().as_secs_f64();
        self.made += 1;
        Ok(self.tail.is_some_and(|ended| self.made as f64 / RATE - ended >= TAIL))
    }

    /// The video is whole: written out, and where it was to go.
    pub fn finish(mut self) -> Result<PathBuf, String> {
        let end = self.made as f64 / RATE;
        if let Some(sink) = self.sink.take() {
            sink.finish(end)?;
        }
        std::fs::rename(&self.making.0, &self.to).map_err(|why| why.to_string())?;
        Ok(self.to.clone())
    }
}
