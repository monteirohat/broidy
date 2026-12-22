//! A lesson saved as a video: what the app does of it in its window
//! (see [`crate::film`] for how one is made).
//!
//! Video… on the lesson's bar asks where the video goes, and has it
//! made out of sight, from the lesson's first step, on a copy of the
//! app; the bar says how far it has come, with Cancel, and then what
//! came of it. The lesson stays open as it was meanwhile, and the
//! window the person's.

use super::App;
use crate::film::{self, Failed, Filming, Left};
use crate::panels::Panel;
use crate::rehearsal::Staged;
use crate::teacher::{Lesson, State, VideoBar, VideoSaid};
use crate::words::words;
use eframe::egui;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// How the video of the open lesson stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Video {
    /// None is being made, and nothing is said of one.
    None,
    /// One is being made: how far it has come, 0 to 1.
    Making(f32),
    /// The last one made is where it was to go.
    Saved(PathBuf),
    /// The last one couldn't be saved: as the bar says it.
    Failed(String),
}

/// Asks where to save a lesson's video with the system's own dialog,
/// which starts in `at` and offers `name`: as an MP4 or a GIF where an
/// MP4 can be made here (`mp4`), as a GIF where not. None: nowhere was
/// chosen.
pub(super) fn video_asked(at: Option<&Path>, name: &str, mp4: bool) -> Option<PathBuf> {
    // (Never by a copy of the app: see the rehearsal.)
    if crate::rehearsal::bars("a dialog") {
        return None;
    }
    let said = &words().teach.video;
    let mut dialog = rfd::FileDialog::new();
    if mp4 {
        dialog = dialog.add_filter(said.mp4, &["mp4"]);
    }
    dialog = dialog.add_filter(said.gif, &["gif"]);
    dialog = dialog.set_file_name(format!("{name}.{}", if mp4 { "mp4" } else { "gif" }));
    if let Some(at) = at {
        dialog = dialog.set_directory(at);
    }
    dialog.save_file()
}

impl App {
    /// How the video of the open lesson stands. (For a test.)
    pub fn video(&self) -> Video {
        if let Some(filming) = &self.teacher.filming {
            return Video::Making(filming.share());
        }
        if let Some(recording) = &self.teacher.recording {
            return Video::Making(recording.share());
        }
        match &self.teacher.video_said {
            Some(VideoSaid::Saved(file)) => Video::Saved(file.clone()),
            Some(VideoSaid::Failed(why)) => Video::Failed(why.clone()),
            None => Video::None,
        }
    }

    /// Makes this a copy of the app a video is made on, drawn by
    /// `state` with no window: thread as yarn there too, and nothing
    /// of what's over the window for the person alone.
    pub(crate) fn filmed(&mut self, state: &eframe::egui_wgpu::RenderState) {
        crate::yarn::ready(state);
        self.yarn = true;
        self.teacher.filmed = true;
    }

    /// Whether a video of the lesson can be asked for now: not while
    /// the teacher is moving, nor where the lesson can't be taken back
    /// to its start, stopped on a step that couldn't be shown, or has
    /// more steps on their way.
    pub(super) fn can_film(lesson: &Lesson) -> bool {
        // (One that hasn't begun is at its start as it is.)
        let from_its_start = lesson.can_go_back() || (lesson.shown == 0 && lesson.floor == 0);
        !lesson.acting() && from_its_start && lesson.state != State::Stopped && lesson.more.is_none()
    }

    /// How the lesson's video stands, for its bar.
    pub(super) fn video_bar(&self, lesson: &Lesson) -> VideoBar {
        let said = &words().teach.video;
        let making = self.teacher.filming.as_ref().map(|filming| {
            let left = filming.left().map(|left| match left {
                Left::Few => said.left_few.to_string(),
                Left::Seconds(seconds) => said.left_seconds.replacen("{}", &seconds.to_string(), 1),
                Left::Minute => said.left_minute.to_string(),
                Left::Minutes(minutes) => said.left_minutes.replacen("{}", &minutes.to_string(), 1),
            });
            (filming.share(), left)
        });
        let last = self.teacher.video_said.as_ref().map(|last| match last {
            VideoSaid::Saved(file) => {
                let name = file.file_name().unwrap_or_default().to_string_lossy();
                (said.saved.replacen("{}", &name, 1), false)
            }
            VideoSaid::Failed(why) => (why.clone(), true),
        });
        VideoBar {
            can: Self::can_film(lesson),
            making,
            said: last,
            shape: self.settings.video_shape,
            quick: self.settings.quick_cuts(),
        }
    }

    /// The window as it was when the lesson began, for a copy to play
    /// it from its first step: the design, what was picked and the tool
    /// as they were before that step; the panels as the person had them
    /// before the lesson, the Agent panel put away; the cloth looked at
    /// as it was then; and lessons played at the speed the bar is set to.
    fn staged_for_video(&self, ctx: &egui::Context, lesson: &Lesson) -> Staged {
        let mut staged = self.staged(ctx);
        if let Some(began) = &lesson.staged {
            staged.tools = began.tools.clone();
            staged.looked = began.looked;
        } else if let Some((zoom, middle)) = lesson.view_was {
            staged.looked = (zoom, middle, false);
        }
        if let Some(before) = lesson.befores.first() {
            let place = |id| before.design.objects.iter().position(|object| object.id == id);
            staged.picked = before.picked.iter().filter_map(|id| place(*id)).collect();
            staged.design = before.design.clone();
            staged.tools.in_hand = before.tool;
        }
        if let Some(kept) = &self.teacher.kept {
            let look = match lesson.look {
                Some((_, lessons)) => lessons,
                None => kept.settings.look,
            };
            staged.settings = kept.settings.apart();
            staged.settings.look = look;
        }
        staged.settings.closes_panel(Panel::Assistant.name(), true);
        staged.settings.lesson_speed = self.settings.lesson_speed();
        staged
    }

    /// Of the lesson's video made last, or being made: how many stays
    /// its camera has off the cloth, and how often the camera set off
    /// for somewhere else.
    pub fn video_camera(&self) -> (u32, u32) {
        self.teacher.video_camera
    }

    /// As choosing a shape under the bar's Video… does, for whoever
    /// drives a window from outside it (a trial of a lesson in a real
    /// window): where the video goes is asked as it is there. False
    /// where none is being made after it.
    pub fn video_of_lesson(&mut self, ctx: &egui::Context, shape: film::Shape) -> bool {
        let Some(lesson) = self.teacher.lesson.take() else {
            return false;
        };
        self.video_wanted(ctx, &lesson, shape);
        self.teacher.lesson = Some(lesson);
        self.teacher.filming.is_some()
    }

    /// Video… on a kept lesson's card: the lesson is opened as Open
    /// opens it, but not playing, and where its video goes is asked at
    /// once, in the shape used last.
    pub fn video_of_kept_lesson(&mut self, ctx: &egui::Context, id: &str) {
        if !self.reopen(id, false) {
            return;
        }
        let Some(lesson) = self.teacher.lesson.take() else {
            return;
        };
        self.video_wanted(ctx, &lesson, self.settings.video_shape);
        self.teacher.lesson = Some(lesson);
    }

    /// (For a test's message.) How the making of the open lesson's
    /// video stands, or stood when it was over: what draws it and what
    /// writes it, how many drawings and frames in how long.
    pub fn video_told(&self) -> Option<String> {
        self.teacher.video_told.as_ref().map(ToString::to_string)
    }

    /// (For a test's wait.) A number that's another whenever the video
    /// being made has gone on: by a drawing of the copy, a picture
    /// asked of the window or a frame made of one.
    pub fn video_went(&self) -> u64 {
        self.teacher.video_went
    }

    /// The pace a copy's lesson is shown at for a video. (None, as in
    /// any window: at the speed its bar is set to.)
    pub fn lesson_pace(&self) -> Option<f32> {
        self.teacher.pace
    }

    /// A shape was chosen under Video…: it's the one remembered, where
    /// the video goes is asked, and it's made out of sight. (Nowhere
    /// chosen: nothing is made, and the shape stays remembered.)
    pub(super) fn video_wanted(&mut self, ctx: &egui::Context, lesson: &Lesson, shape: film::Shape) {
        if self.video_being_made() || !Self::can_film(lesson) {
            return;
        }
        self.settings.films_as(shape);
        let title = lesson.video_title.as_deref().or(lesson.title.as_deref());
        let name = film::name_for(title, words().teach.lesson_word);
        let folder = self.tabs[self.current].document.folder.clone();
        let mp4 = self.film.way.makes_mp4();
        let Some(chosen) = (self.video_file)(folder.as_deref(), &name, mp4) else {
            return;
        };
        let (to, kind) = film::kind_for(&chosen, &self.film.way);
        let steps: Vec<Value> = lesson.steps.iter().map(|step| step.given.clone()).collect();
        let asked = film::Asked {
            staged: Arc::new(self.staged_for_video(ctx, lesson)),
            lesson: json!({"title": lesson.title, "steps": steps}),
            to,
            kind,
            shape,
            card: title.map(str::to_string),
            quick: self.settings.quick_cuts(),
        };
        // (Said on the bar, which is opened out for it.)
        self.teacher.video_said = None;
        self.teacher.collapsed = false;
        // (And the field for a question put away: the teacher isn't
        // asked meanwhile.)
        self.teacher.asking.open = false;
        // (Kept, for it to be recorded in the window where the copy
        // finds it can't make it.)
        self.teacher.video_asked = Some(asked.clone());
        self.teacher.filming = Some(Filming::start(asked, &self.film));
        ctx.request_repaint();
    }

    /// The video being made is given up, and nothing more is said of
    /// the last: Cancel, or the lesson closing.
    pub(super) fn video_over(&mut self) {
        (self.teacher.filming, self.teacher.video_said) = (None, None);
        self.teacher.video_asked = None;
        if self.teacher.recording.is_some() {
            self.recording_over();
        }
    }

    /// Sees to the video being made: each frame.
    pub(super) fn tend_video(&mut self, ctx: &egui::Context) {
        let Some(filming) = &self.teacher.filming else {
            return;
        };
        self.teacher.video_camera = filming.camera();
        // (How it stands, for whoever asks.)
        (self.teacher.video_told, self.teacher.video_went) = (Some(filming.told()), filming.went());
        let Some(over) = filming.over() else {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        };
        let soon = filming.lasted() < Duration::from_secs(10);
        self.teacher.filming = None;
        // The copy found it can't make it out of sight: recorded in the
        // window, where that was learned soon enough for the window not
        // to be taken from the person long after they asked.
        let asked = self.teacher.video_asked.take();
        if matches!(over, Err(Failed::NoScreen(_) | Failed::Reached(_)))
            && soon
            && let Some(asked) = asked
            && self.record_here(ctx, &asked).is_ok()
        {
            return;
        }
        let said = &words().teach.video;
        let failed = |why: &str| Some(VideoSaid::Failed(said.not_saved.replacen("{}", why, 1)));
        self.teacher.video_said = match over {
            Ok(file) => Some(VideoSaid::Saved(file)),
            Err(Failed::Stopped) => None,
            Err(Failed::Step(step, _)) => failed(&said.step_not_shown.replacen("{}", &step.to_string(), 1)),
            Err(Failed::NoScreen(_) | Failed::Reached(_)) => failed(said.no_screen),
            Err(Failed::TooLong) => failed(said.too_long),
            Err(Failed::Why(why)) => failed(&why),
        };
        self.teacher.collapsed = false;
        ctx.request_repaint();
    }
}
