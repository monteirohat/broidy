//! A lesson's video recorded in the window: what the app does of it
//! (see [`crate::film::here`] for how its frames are made).
//!
//! Where a copy of the app finds, within ten seconds, that it can't
//! make a lesson's video out of sight, the lesson is taken back to its
//! start and played by itself in the person's own window, a frame made
//! of each picture the window takes of itself. The window says so for a
//! moment first, which isn't in the video. Meanwhile the lesson's bar
//! isn't drawn, nor anything else that's over the window for the
//! person alone, and the person's input is set aside; Escape gives the
//! video up, keeps nothing, and leaves the lesson open where it was.

use super::App;
use crate::film::here::{Recorder, Stood};
use crate::film::{self, Failed};
use crate::teacher::{Lesson, State, VideoSaid};
use crate::words::words;
use eframe::egui;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

/// How long the window says a video is being recorded in it, before
/// the first frame: seconds.
pub(crate) const NOTICE: f64 = 1.6;

/// A video being recorded in the window.
pub(crate) struct Recording {
    recorder: Recorder,
    /// When the window began to say so, by its own clock; and when
    /// that was.
    pub(crate) since: f64,
    began: std::time::Instant,
    /// Where the pictures asked of the window come, each with how the
    /// lesson stood in it.
    send: Sender<(Stood, Arc<egui::ColorImage>)>,
    came: Receiver<(Stood, Arc<egui::ColorImage>)>,
    /// How many pictures were asked for: a thirtieth of a second of the
    /// video each.
    asked: u64,
    /// The window's picture it last went on for, by its number, and
    /// whether the window is being drawn for that one again: a window
    /// draws itself twice over for one picture where something is first
    /// laid out, and the video has one frame of it.
    frame: Option<u64>,
    again: bool,
    /// The card is over, and the lesson was set playing.
    begun: bool,
    /// The step the pace was last set for, and that pace.
    step: usize,
    pace: f32,
    /// The part of the window the camera is on, where it isn't all of
    /// it and the camera is at rest: for the line round it.
    pub(crate) seen: Option<egui::Rect>,
    /// The part of the window the camera is on, and for how many of the
    /// window's pictures it has been on that part.
    on: Option<(egui::Rect, u32)>,
}

impl Recording {
    /// How far the video has come, 0 to 1.
    pub(crate) fn share(&self) -> f32 {
        self.recorder.share(self.step)
    }
}

impl App {
    /// Whether a video of the open lesson is being made, out of sight
    /// or in the window.
    pub(super) fn video_being_made(&self) -> bool {
        self.teacher.filming.is_some() || self.teacher.recording.is_some()
    }

    /// (For tests.) Of a video being recorded in the window, once its
    /// first frame is asked for: the part of the window its camera is
    /// on, and whether the line round that part is drawn now.
    pub fn video_in_window(&self) -> Option<(egui::Rect, bool)> {
        let recording = self.teacher.recording.as_ref()?;
        let (on, _) = recording.on?;
        Some((on, recording.seen.is_some()))
    }

    /// The video that couldn't be made out of sight is recorded in the
    /// window: the lesson is taken back to its start, where it waits
    /// while the window says so, and for the card.
    pub(super) fn record_here(&mut self, ctx: &egui::Context, asked: &film::Asked) -> Result<(), Failed> {
        // (In Split the window holds two designs: not recorded.)
        if self.teacher.split.is_some() {
            return Err(Failed::Why(words().teach.video.no_screen.to_string()));
        }
        let Some(mut lesson) = self.teacher.lesson.take() else {
            return Err(Failed::Stopped);
        };
        let window = ctx.content_rect().size();
        let bars = self.settings.lesson_speed();
        let recorder = match Recorder::new(asked, window, ctx.pixels_per_point(), bars, &self.film) {
            Ok(recorder) => recorder,
            Err(why) => {
                self.teacher.lesson = Some(lesson);
                return Err(why);
            }
        };
        self.let_go(&mut lesson);
        lesson.ops.clear();
        if let Some(before) = lesson.befores.first().cloned() {
            self.restore(&before);
        }
        lesson.befores.clear();
        (lesson.shown, lesson.done_at, lesson.failed) = (0, None, None);
        (lesson.state, lesson.playing, lesson.one_more) = (State::Waiting, false, false);
        (lesson.glide, lesson.note, lesson.outline) = (None, None, None);
        self.teacher.lesson = Some(lesson);
        let (send, came) = channel();
        let pace = recorder.pace(1, 0);
        self.teacher.recording = Some(Recording {
            recorder,
            since: self.teacher.last,
            began: std::time::Instant::now(),
            send,
            came,
            asked: 0,
            frame: None,
            again: false,
            begun: false,
            step: 0,
            pace,
            seen: None,
            on: None,
        });
        (self.teacher.filmed, self.teacher.quick) = (true, asked.quick);
        // (Its camera has no stays: nothing is known ahead here.)
        self.teacher.video_camera = (0, 0);
        self.teacher.asking.open = false;
        self.teacher.video_said = None;
        ctx.request_repaint();
        Ok(())
    }

    /// The video recorded in the window is over, or given up: the
    /// window is drawn as ever again, and the lesson goes at its bar's
    /// speed.
    pub(super) fn recording_over(&mut self) {
        self.teacher.recording = None;
        (self.teacher.filmed, self.teacher.quick) = (false, false);
        (self.teacher.pace, self.teacher.stay) = (None, false);
    }

    /// Before the lesson goes on by a frame: a frame of the video is
    /// made of each picture of the window that came; the lesson is set
    /// playing once the card is over; and how long the lesson goes on
    /// by is said: a thirtieth of a second for each picture, whatever
    /// time it took.
    pub(super) fn record_before(&mut self, ctx: &egui::Context, lesson: &mut Lesson, passed: f32) -> f32 {
        let Some(mut recording) = self.teacher.recording.take() else {
            return passed;
        };
        let mut over = None;
        while let Ok((stood, picture)) = recording.came.try_recv() {
            match recording.recorder.frame(&picture, &stood) {
                Ok(false) => {}
                Ok(true) => over = Some(Ok(())),
                Err(why) => over = Some(Err(why)),
            }
            if over.is_some() {
                break;
            }
        }
        // (How it stands, for whoever asks.)
        self.teacher.video_told = Some(recording.recorder.told(recording.asked));
        self.teacher.video_went = recording.asked + recording.recorder.made();
        let said = &words().teach.video;
        if let Some(over) = over {
            let saved = over.and_then(|()| recording.recorder.finish());
            self.recording_over();
            self.teacher.video_said = Some(match saved {
                Ok(file) => VideoSaid::Saved(file),
                Err(why) => VideoSaid::Failed(said.not_saved.replacen("{}", &why, 1)),
            });
            self.teacher.collapsed = false;
            ctx.request_repaint();
            return passed;
        }
        // A step that couldn't be shown in the window either, or a video
        // that has taken too long: given up, and said as it's said of
        // one made out of sight.
        let gave_up = match lesson.state {
            State::Stopped if recording.begun => {
                Some(said.step_not_shown.replacen("{}", &lesson.on_bar().to_string(), 1))
            }
            _ if recording.began.elapsed() > film::GIVES_UP => Some(said.too_long.to_string()),
            _ => None,
        };
        if let Some(why) = gave_up {
            drop(recording);
            self.recording_over();
            self.teacher.video_said = Some(VideoSaid::Failed(said.not_saved.replacen("{}", &why, 1)));
            self.teacher.collapsed = false;
            ctx.request_repaint();
            return passed;
        }
        if self.teacher.last - recording.since < NOTICE {
            self.teacher.recording = Some(recording);
            ctx.request_repaint();
            return passed;
        }
        // (Drawn again for the same picture: the lesson has gone on for
        // it already.)
        let picture = ctx.cumulative_frame_nr();
        recording.again = recording.frame == Some(picture);
        recording.frame = Some(picture);
        if recording.again {
            self.teacher.recording = Some(recording);
            return 0.0;
        }
        // The card first; then the lesson, by itself.
        if !recording.begun && recording.asked as f64 / film::RATE >= recording.recorder.card_lasts() {
            recording.begun = true;
            lesson.playing = true;
            self.begin_step(lesson);
        }
        // Each step at the pace that would bring the video to a minute.
        let step = lesson.on_bar();
        if recording.begun && step != recording.step {
            recording.step = step;
            recording.pace = recording.recorder.pace(step, recording.asked);
        }
        self.teacher.pace = Some(recording.pace);
        self.teacher.recording = Some(recording);
        ctx.request_repaint();
        // (What the teacher waits for isn't in the video: that goes by
        // the window's own time, and no picture is taken of it.)
        match Self::waits(lesson) {
            true => passed,
            false => (1.0 / film::RATE) as f32,
        }
    }

    /// Whether the teacher is looking for something that isn't there
    /// yet.
    fn waits(lesson: &Lesson) -> bool {
        lesson.state == State::Showing && lesson.glide.is_none() && lesson.waited > 0.0
    }

    /// After the lesson has gone on: a picture is asked of the window as
    /// it's drawn now, to make a frame of, with how the lesson stands
    /// in it and where the camera is.
    pub(super) fn record_after(&mut self, ctx: &egui::Context, lesson: &Lesson) {
        let (now, room) = (self.teacher.last, self.teacher.room);
        let Some(recording) = &mut self.teacher.recording else {
            return;
        };
        if now - recording.since < NOTICE || recording.again {
            return;
        }
        if Self::waits(lesson) {
            self.teacher.stay = false;
            return;
        }
        let showing = recording.begun && lesson.state == State::Showing;
        let headed = showing.then(|| lesson.glide.as_ref().map_or(lesson.pointer, |glide| glide.to));
        let (seen, stay) = recording.recorder.looks(room, headed);
        let all = egui::Rect::from_min_size(egui::Pos2::ZERO, ctx.content_rect().size());
        let still = match recording.on {
            Some((before, still)) if before == seen => still + 1,
            _ => 0,
        };
        recording.on = Some((seen, still));
        // (The line only while the camera is at rest, and has been for
        // two pictures: a picture the window takes of itself may be of
        // the drawing after the one it was asked in, and a line drawn
        // for where the camera had got to by then would be in the frame.)
        recording.seen = Some(seen)
            .filter(|seen| (seen.size() - all.size()).length() > 1.0)
            .filter(|_| still >= 2);
        self.teacher.stay = stay;
        let stood = Stood {
            step: if recording.begun { lesson.on_bar() } else { 0 },
            pointer: recording.begun.then_some(lesson.pointer),
            pressing: lesson.down.is_some(),
            seen,
            done: recording.begun && lesson.state == State::Done,
        };
        recording.asked += 1;
        let send = recording.send.clone();
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(
            move |picture| {
                let _ = send.send((stood, picture));
            },
        )));
        ctx.request_repaint();
    }
}
