//! A lesson in Split: shown on the teacher's copy of the design, at the
//! left of the room the cloth has, beside the person's own design, at
//! the right (see [`crate::teacher::Split`]).
//!
//! One of the two is in front at a time, in the design's tab, where the
//! tools, the panels, the keys and the player of a lesson find a
//! design: the teacher's copy while the window is the teacher's, the
//! person's own the rest of the time. The other is kept beside it, with
//! how its cloth is looked at, what its tool was in the middle of and
//! the tool that's in hand there, and is drawn to be looked at.
//!
//! The copy is a design of no file, made in memory and let go of with
//! the lesson. Nothing on the person's files or designs is ever done to
//! it: while it's in front the window is the teacher's, which runs only
//! what stays within a design ([`App::lesson_takes`]); and whatever
//! saves, opens, closes or keeps a design brings the person's own to
//! the front first ([`App::theirs_in_front`]).

use super::App;
use crate::canvas::Canvas;
use crate::document::Document;
use crate::teacher::{self, Halves, Lesson, Side, Split, State};
use broidy_engine::model::Design;
use eframe::egui;

impl App {
    // --- as it stands -----------------------------------------------------------------

    /// The lesson in Split on the design that's showing: which side is
    /// in front, and where each is. None, with no lesson in Split
    /// there.
    pub fn split(&self) -> Option<Halves> {
        let split = self.split_here()?;
        let tab = &self.tabs[self.current];
        let (copy, own) = match split.teachers {
            true => (&tab.canvas, &split.other.canvas),
            false => (&split.other.canvas, &tab.canvas),
        };
        Some(Halves {
            teachers: split.teachers,
            teacher: copy.view,
            yours: own.view,
            looks: [copy.look(), own.look()],
        })
    }

    /// The lesson's split, where it's on the design that's showing.
    pub(super) fn split_here(&self) -> Option<&Split> {
        let split = self.teacher.split.as_ref()?;
        (self.at_work() && self.tabs[self.current].id == split.tab).then_some(split)
    }

    /// The teacher's copy of the design, while a lesson is in Split.
    pub fn teachers_copy(&self) -> Option<&Design> {
        let split = self.teacher.split.as_ref()?;
        match split.teachers {
            true => (self.tabs.iter())
                .find(|tab| tab.id == split.tab)
                .map(|tab| &tab.document.design),
            false => Some(&split.other.document.design),
        }
    }

    /// The person's own design in the tab that's showing: the one in
    /// front, but while a lesson's copy is.
    pub fn persons_design(&self) -> &Design {
        match self.split_here() {
            Some(split) if split.teachers => &split.other.document.design,
            _ => &self.tabs[self.current].document.design,
        }
    }

    /// The design a lesson's steps are carried out on, in the tab
    /// that's showing: the teacher's copy in Split, the design itself
    /// otherwise.
    pub(super) fn lessons_design(&self) -> &Design {
        match self.split_here() {
            Some(split) if !split.teachers => &split.other.document.design,
            _ => &self.tabs[self.current].document.design,
        }
    }

    /// The room on the screen a lesson's bar is laid out over: the
    /// cloth's, and in Split both halves'.
    pub(super) fn lessons_room(&self) -> egui::Rect {
        let view = self.tabs[self.current].canvas.view;
        match self.split_here() {
            Some(split) => view.union(split.other.canvas.view),
            None => view,
        }
    }

    // --- put on, and off ----------------------------------------------------------------

    /// Puts the lesson in Split: a copy of the design as it is now, with
    /// what's picked of it and the tool in hand, is the teacher's, at
    /// the left; the design stays the person's, at the right, and is
    /// the one in front until the teacher works. Where the hoop was
    /// fitted to the room, each is fitted to its half.
    pub(super) fn split_on(&mut self, lesson: &mut Lesson) {
        if self.teacher.split.is_some() {
            return;
        }
        let rulers = !self.settings.rulers_hidden;
        let room = self.teacher.room;
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == lesson.tab) else {
            return;
        };
        let mut copy = Document::of(tab.document.design.clone());
        copy.pick(tab.document.selection(), tab.document.picked_references());
        let mut canvas = Canvas::beside();
        canvas.look_as(tab.canvas.looked());
        if tab.canvas.fitted(&tab.document) {
            canvas.fit_hoop();
            tab.canvas.fit_hoop();
        }
        // (Each in its half at once, for what's worked out from where
        // the cloth is on the screen before it's next drawn; and the
        // teacher's pointer at the same place across its own.)
        if room.is_positive() {
            let was = tab.canvas.view;
            let (left, right) = teacher::halves(room);
            canvas.put_in(left, rulers);
            tab.canvas.put_in(right, rulers);
            if was.is_positive() && was.contains(lesson.pointer) {
                let across = (lesson.pointer - was.min) / was.size();
                lesson.pointer = canvas.view.min + across * canvas.view.size();
            }
        }
        lesson.view_was = None;
        self.teacher.split = Some(Split {
            tab: lesson.tab,
            other: Side {
                document: copy,
                canvas,
                tool: self.tools.in_hand(),
            },
            teachers: false,
            untouched: tab.document.changes(),
            update: false,
            turned: self.teacher.frame,
        });
    }

    /// Puts Split off, the lesson going on, on the design itself. Where
    /// the person hasn't worked on their side, what the teacher did
    /// comes over into their design as one change of theirs to go back
    /// over, with what the teacher had picked and the tool it held, and
    /// the lesson's steps are still there to go back to. Where they
    /// have, their work stays, the copy is let go of, and there's no
    /// step to go back to.
    pub(super) fn split_off(&mut self, lesson: &mut Lesson) {
        self.front(false);
        let Some(split) = self.teacher.split.take() else {
            return;
        };
        self.teacher.wire().update = None;
        lesson.view_was = None;
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == split.tab) else {
            return;
        };
        if tab.canvas.fitted(&tab.document) {
            tab.canvas.fit_hoop();
        }
        if tab.document.changes() != split.untouched {
            lesson.floor = lesson.shown;
            lesson.befores.truncate(lesson.shown);
            return;
        }
        let copy = split.other.document;
        if tab.document.design != copy.design {
            let theirs = copy.design.clone();
            tab.document.change(|design| {
                *design = theirs;
                Some(())
            });
        }
        tab.document.pick(copy.selection(), copy.picked_references());
        self.tools.take(split.other.tool);
    }

    /// The lesson is over: the copy goes, and the person's own design
    /// is in front as they left it, with their own changes to go back
    /// over and no other. Whether it was in Split.
    pub(super) fn split_over(&mut self) -> bool {
        if self.teacher.split.is_none() {
            return false;
        }
        self.front(false);
        let Some(split) = self.teacher.split.take() else {
            return false;
        };
        self.teacher.wire().update = None;
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == split.tab)
            && tab.canvas.fitted(&tab.document)
        {
            tab.canvas.fit_hoop();
        }
        true
    }

    // --- whose turn it is -------------------------------------------------------------------

    /// Has the teacher's copy be the design in front (`teachers`), or
    /// the person's own: the two change places in the design's tab,
    /// each with how its cloth is looked at, what its tool was in the
    /// middle of and the tool in hand there. With the copy in front the
    /// window is the teacher's from then on; with the person's own,
    /// an Update that waited for it is done.
    pub(super) fn front(&mut self, teachers: bool) {
        let Some(split) = &mut self.teacher.split else {
            return;
        };
        if split.teachers != teachers
            && let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == split.tab)
        {
            // (What a bar over the cloth was trying out there is kept.)
            self.selection_bar.shut(&mut tab.document);
            std::mem::swap(&mut tab.document, &mut split.other.document);
            std::mem::swap(&mut tab.canvas, &mut split.other.canvas);
            let tool = std::mem::replace(&mut split.other.tool, self.tools.in_hand());
            self.tools.take(tool);
            split.teachers = teachers;
            split.turned = self.teacher.frame;
            // (What was being set on the cloth for the one object picked
            // there is given up: it's another design's cloth now.)
            let stitch = &mut self.panels.stitch;
            (stitch.aiming, stitch.guiding, stitch.marking, stitch.ordering) = (false, false, None, false);
        }
        if teachers {
            teacher::set_acting(true);
            self.teacher.wire().taken = true;
        } else {
            self.updated();
        }
    }

    /// Has the side in front be the one the lesson is on now: the
    /// teacher's copy while the window is the teacher's, the person's
    /// own the rest of the time. (Their own, only once the window has
    /// answered what the teacher last handed it, on the copy.) Whether
    /// the copy is the one in front.
    pub(super) fn turn(&mut self, lesson: &Lesson) -> bool {
        let Some(split) = &self.teacher.split else {
            return false;
        };
        let teachers = lesson.acting();
        if split.teachers == teachers {
            return teachers;
        }
        let answering = self.teacher.sent != 0 && self.teacher.frame <= self.teacher.sent + 1;
        if !teachers && answering && !lesson.away {
            return true;
        }
        self.front(teachers);
        teachers
    }

    /// Whether the sides changed so lately that the window hasn't been
    /// drawn with the one that's in front since: the teacher waits for
    /// it, to find its controls where they are.
    pub(super) fn just_turned(&self) -> bool {
        (self.teacher.split.as_ref()).is_some_and(|split| split.turned + 1 >= self.teacher.frame)
    }

    /// The person's own design is in front, whatever the lesson was
    /// at: before anything is done to their files or designs. A lesson
    /// that was in the middle of a step there has the step taken back
    /// on the copy, and waits.
    pub(crate) fn theirs_in_front(&mut self) {
        let Some(tab) = (self.teacher.split.as_ref())
            .filter(|split| split.teachers)
            .map(|split| split.tab)
        else {
            return;
        };
        if let Some(mut lesson) = self.teacher.lesson.take() {
            if matches!(lesson.state, State::Showing | State::Paused) {
                self.let_go(&mut lesson);
                lesson.ops.clear();
                if lesson.under_way() && self.tabs[self.current].id == tab {
                    if let Some(before) = lesson.befores.get(lesson.shown).cloned() {
                        self.restore(&before);
                    }
                    lesson.befores.truncate(lesson.shown);
                }
                (lesson.state, lesson.playing, lesson.one_more, lesson.gap) = (State::Waiting, false, false, 0.0);
            }
            self.teacher.lesson = Some(lesson);
        }
        self.front(false);
        teacher::set_acting(false);
        self.teacher.wire().taken = false;
    }

    // --- Update -----------------------------------------------------------------------------

    /// Update, at the foot of the person's own half: their design is
    /// made the teacher's copy as it is now, one change of theirs to go
    /// back over. Asked for while the copy is in front, it's done when
    /// theirs next is.
    pub(super) fn updated(&mut self) {
        let Some(split) = &mut self.teacher.split else {
            return;
        };
        if split.teachers || !std::mem::take(&mut split.update) {
            return;
        }
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == split.tab) else {
            return;
        };
        if tab.document.design != split.other.document.design {
            let theirs = split.other.document.design.clone();
            tab.document.change(|design| {
                *design = theirs;
                Some(())
            });
        }
        split.untouched = tab.document.changes();
    }
}
