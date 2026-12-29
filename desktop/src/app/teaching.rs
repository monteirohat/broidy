//! A lesson carried out on the app: what the teacher does with the
//! tools, the menus, the panels and the cloth, a step at a time.
//!
//! Each frame, before the window is drawn, [`App::teach_on`] has the
//! open lesson go on by as long as the frame took by the lesson's
//! clock (the window's own time, times the lesson's speed): it looks
//! the next control up among those last drawn, moves the teacher's
//! pointer, and hands the window the presses and keys to take in with
//! its next input. After the window is drawn, [`App::teach_over`]
//! draws the lesson's bar and the pointer over it.
//!
//! A lesson stays within the design: see [`App::lesson_takes`], which
//! every command passes while the window is the teacher's, and
//! [`App::may_press`], which every press does.

use super::{App, Command, MenuBar, MenuRow, menus_in};
use crate::lesson::{self, Action, Call, Does, Given, Held, Kind, Place, Which, ZoomTo};
use crate::panels::Panel;
use crate::rehearsal::{Rehearsed, Staged};
use crate::smart_picker::GENERATORS;
use crate::teacher::{
    self, Aim, Answer, AskBar, Asked, Asking, Bar, Before, Caller, Check, Glide, Kept, Lesson, Missing, Node, Note, Op,
    Pictured, Purpose, Region, Seek, Sought, Standing, State, Then, Tree,
};
use crate::tools::{PLACES, Tool};
use crate::words::words;
use broidy_engine::geom::pt;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, Vec2, vec2};
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

/// How a lesson is closed.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Closed {
    /// End, in its bar: the window as the person had it.
    Ended,
    /// Escape, while the window was the teacher's.
    Escaped,
    /// Its agent stopped it.
    Stopped,
    /// Its design's tab was closed.
    Gone,
    /// Another lesson takes its place.
    Replaced,
}

/// What a picture of steps tried out of sight is said to show; and
/// where they're shown on a copy, in Split.
const LEFT_BY_THESE: &str = "Once these are shown the design has";
const LEFT_ON_THE_COPY: &str = "Once these are shown the copy has";

/// What an agent is told of a lesson shown in Split.
const ON_A_COPY: &str = "carried out on a copy beside the person's own design, which is unchanged by it";

/// Whether two calls give the same lesson: the same steps, under the
/// same title.
fn same_steps(one: &Value, other: &Value) -> bool {
    let of = |lesson: &Value| {
        (
            lesson.get("steps").cloned(),
            lesson.get("title").cloned().filter(|title| !title.is_null()),
        )
    };
    of(one) == of(other)
}

fn outside(what: &str) -> String {
    format!(
        "{what} reaches outside the design, and a lesson never does: it opens, saves, prints and sends nothing, and leaves \
         the designs, the settings, the extensions, the update and the Agent panel alone. Use `point` to show where it is \
         and say what it does, or tell the person to press it themselves."
    )
}

/// A click this near where the teacher's button was last let go, and
/// sooner after it by the window's clock than the window takes two
/// clicks for one place clicked twice, would be taken so: it waits, that
/// long and this much more. (How long that is, is the window's to say:
/// half a second as the app sets it, where this once waited four tenths
/// whatever it was.)
const APART: (f32, f64) = (8.0, 0.1);

/// What a field holds, or what's typed, as the two are compared: in
/// small letters, the spaces out.
fn bare(words: &str) -> String {
    words.to_lowercase().split_whitespace().collect()
}

fn click(button: PointerButton) -> [Op; 7] {
    [
        Op::Apart,
        Op::Wait(0.22),
        Op::Clicking(true),
        Op::Press(button),
        Op::Wait(0.13),
        Op::Release(button),
        Op::Clicking(false),
    ]
}

impl App {
    // --- what an agent's calls come through -----------------------------------------

    /// Hands the app a lesson, as the `teach` tool was called: answered
    /// at once where the call is refused, once it has been rehearsed
    /// where more steps follow or it can't be shown, and otherwise once
    /// the lesson is over or the person has taken it over.
    pub fn teach(&mut self, lesson: Value) -> Receiver<Answer> {
        self.teach_pictured(lesson).0
    }

    /// The same, with where the picture that goes with the answer is
    /// put, where one does.
    pub fn teach_pictured(&mut self, lesson: Value) -> (Receiver<Answer>, Pictured) {
        let (caller, answered, picture) = Caller::new();
        self.taught(lesson, false, caller);
        (answered, picture)
    }

    /// The same, as the Agent panel's own teacher hands one over.
    pub fn teach_from_the_panel(&mut self, lesson: Value) -> Receiver<Answer> {
        let (caller, answered, _) = Caller::new();
        self.taught(lesson, true, caller);
        answered
    }

    /// The lesson that's open on the design in front, as the Agent
    /// panel is told of it: for a message sent meanwhile to be the
    /// teacher's, with a note of the lesson.
    pub(crate) fn lesson_seen(&self) -> Option<crate::tutor::Open> {
        use crate::tutor::Standing;
        let lesson = self.teacher.lesson.as_ref()?;
        if !self.at_work() || self.tabs[self.current].id != lesson.tab {
            return None;
        }
        let standing = match lesson.state {
            State::Done => Standing::Shown,
            State::Stopped => Standing::Stopped,
            State::Showing if lesson.playing => Standing::Playing,
            _ => Standing::Paused,
        };
        Some(crate::tutor::Open {
            id: lesson.id.clone(),
            title: lesson.title.clone(),
            step: lesson.on_bar(),
            standing,
            steps: lesson.steps.iter().map(|step| step.given.clone()).collect(),
        })
    }

    /// Asks the app what its window has, as `gui_guide` was called.
    pub fn guide(&mut self, topic: Option<&str>) -> Receiver<Answer> {
        let (answer, answered) = channel();
        self.guided(topic.map(str::to_string), answer);
        answered
    }

    /// How the open lesson stands.
    pub fn lesson(&self) -> Option<Standing> {
        let lesson = self.teacher.lesson.as_ref()?;
        Some(Standing {
            step: lesson.at(),
            steps: lesson.steps.len(),
            state: lesson.state,
            more: lesson.more.is_some(),
            pointer: lesson.pointer,
            pressing: lesson.down.is_some(),
            acting: lesson.acting(),
            collapsed: self.teacher.collapsed,
            outlined: lesson.outline,
            note: lesson.note.as_ref().map(|note| note.text.clone()),
            stopped: lesson.failed.as_ref().map(|(told, _)| told.clone()),
        })
    }

    /// Where the teacher's pointer is headed while a step is shown:
    /// where it's going, or where it is. (For a video's camera.)
    pub(crate) fn lesson_headed(&self) -> Option<Pos2> {
        let lesson = (self.teacher.lesson.as_ref()).filter(|lesson| lesson.state == State::Showing)?;
        Some(lesson.glide.as_ref().map_or(lesson.pointer, |glide| glide.to))
    }

    /// Whether where the teacher is headed is off the cloth: a tool, a
    /// panel's control, or anything while a menu or a list is open or a
    /// command is being chosen from the menus; whether it's the menus
    /// or a list that make it so; and whether the lesson
    /// is in its last action. (For a video's camera.)
    pub(crate) fn lesson_off_cloth(&self, ctx: &egui::Context) -> (bool, bool, bool) {
        let Some(lesson) = (self.teacher.lesson.as_ref()).filter(|lesson| lesson.state == State::Showing) else {
            return (false, false, false);
        };
        let headed = lesson.glide.as_ref().map_or(lesson.pointer, |glide| glide.to);
        let step = lesson.steps.get(lesson.shown);
        let action = step.and_then(|step| step.actions.get(lesson.action));
        let in_menus = action.is_some_and(|action| matches!(action.does, Does::Menu { .. }));
        let menu = in_menus;
        let off = menu || ctx.any_popup_open() || !self.teacher.room.contains(headed);
        let last =
            lesson.shown + 1 == lesson.steps.len() && step.is_some_and(|step| lesson.action + 1 >= step.actions.len());
        (off, menu, last)
    }

    /// Whether the teacher is looking for something that isn't there
    /// yet: what a video leaves out.
    pub(crate) fn lesson_waits(&self) -> bool {
        (self.teacher.lesson.as_ref())
            .is_some_and(|lesson| lesson.state == State::Showing && lesson.glide.is_none() && lesson.waited > 0.0)
    }

    /// What an agent's other tools are told while a lesson has the
    /// window: that one is playing, and where it is.
    pub fn lesson_playing(&self) -> Option<String> {
        let lesson = self.teacher.lesson.as_ref().filter(|lesson| lesson.acting())?;
        Some(format!("A lesson is playing in Broidy's window ({}).", lesson.place()))
    }

    fn now(&self) -> f64 {
        self.teacher.last
    }

    pub(crate) fn taught(&mut self, raw: Value, panels: bool, answer: Caller) {
        let said = |answer: Caller, what: Answer| {
            let _ = answer.send(what);
        };
        if !self.at_work() {
            return said(
                answer,
                Err(
                    "Broidy is showing its start screen, not a design: a lesson is shown on a design. \
                     Ask the person to open one, or start one with new_design."
                        .into(),
                ),
            );
        }
        // A lesson still being rehearsed gives way to what's asked now;
        // and a draft is for the call right after it.
        if let Some(waiting) = self.teacher.rehearsing.take() {
            let _ = waiting.caller.send(Err(
                "teach was asked again before that lesson was shown: it was let go, with nothing of it shown. \
                 The call made after it is the one that counts."
                    .into(),
            ));
        }
        let draft = self.teacher.draft.take();
        // A picture's plan, given by its captions, is made the steps it
        // stands for; and its answer says what's left of it.
        let (raw, drawing) = match self.drawn_out(raw) {
            Ok(out) => out,
            Err(why) => return said(answer, Err(why)),
        };
        let answer = match &drawing {
            Some(drawing) => answer.noted(&drawing.left),
            None => answer,
        };
        let here = self.tabs[self.current].id;
        let open = (self.teacher.lesson.as_ref()).filter(|lesson| lesson.tab == here);
        // (The person has written to the Agent panel's teacher since it
        // gave the open lesson: what it gives now is a lesson of its own.)
        let asked = self.panels.assistant.asks();
        let anew = panels && open.is_some_and(|lesson| lesson.panels.is_some_and(|then| then != asked));
        // More of the open lesson: its steps go on where they end. Or
        // the steps from one that couldn't be shown, given again.
        let joining = !anew && open.is_some_and(|lesson| lesson.more.is_some() && lesson.state != State::Stopped);
        let going_on = !anew && open.is_some_and(|lesson| lesson.state == State::Stopped);
        // (In Split the open lesson's steps are carried out on its copy.)
        let in_split = self.split_here().is_some();
        let pictures = self.pictures_read();
        let window = lesson::Window {
            design: self.lessons_design(),
            joining: joining || going_on,
            pictures: &pictures,
            // (The app's own: a plan's steps, and whatever a rehearsing
            // copy is handed, which the app read before it.)
            own: drawing.is_some() || crate::rehearsal::on(),
        };
        let given = match lesson::read(&raw, &window) {
            Ok(Call::Stop) => {
                let what = match self.teacher.lesson.take() {
                    Some(lesson) => {
                        let at = lesson.place();
                        let left = match self.teacher.split.is_some() {
                            true => "It was shown on a copy beside the person's design, which is unchanged by it.",
                            false => "The design is as it left it.",
                        };
                        self.close(lesson, Closed::Stopped);
                        format!("The lesson was closed at {at}. {left}")
                    }
                    None => "There's no lesson open: nothing to close.".to_string(),
                };
                return said(answer, Ok(what));
            }
            Ok(Call::ShowDraft) => return self.show_draft(draft, answer),
            Ok(Call::Steps(given)) => given,
            Err(why) => return said(answer, Err(why)),
        };
        // A step that failed once its call was answered is told now.
        if let Some(why) = self.untold() {
            return said(answer, Err(why));
        }
        // `practice` is a lesson's own, from its first step: steps that
        // go on with a lesson shown on the design itself can't have it.
        if given.practice && (joining || going_on) && !in_split {
            return said(
                answer,
                Err(
                    "`practice` opens a lesson on a copy beside the design from its first step, so it goes with the first                      call of a lesson (or its draft), and these steps go on with the lesson that's open, which is shown on                      the design itself. None was taken. Give them again without `practice`; or close that lesson first                      with {\"stop\": true} and give a lesson of its own with `practice`."
                        .into(),
                ),
            );
        }
        if let Some(from) = given.from {
            return self.changed_from(given, from, answer);
        }
        let under_way = joining || going_on || self.teacher.lesson.as_ref().is_some_and(Lesson::acting);
        if given.draft {
            // Tried out of sight, with nothing shown: where there's a
            // lesson to go on with, or nothing is rehearsed, there's no
            // drafting.
            if under_way || !self.rehearsal.on {
                let why = match under_way {
                    true => {
                        "A lesson is under way on this design, and a draft is a lesson of its own: nothing was tried."
                    }
                    false => "Lessons aren't tried out of sight here, so there's no drafting one.",
                };
                return said(
                    answer,
                    Err(format!(
                        "{why} Give the steps without `draft`: they're shown as they're given."
                    )),
                );
            }
            return self.rehearse(Purpose::Draft, given, raw, panels.then_some(asked), answer, None, None);
        }
        // The steps drafted, given again as they were without `draft`:
        // the draft is shown.
        if !under_way && draft.as_ref().is_some_and(|draft| same_steps(&draft.raw, &raw)) {
            return self.show_draft(draft, answer);
        }
        if joining || going_on {
            let Some(lesson) = self.teacher.lesson.as_mut() else {
                return;
            };
            let kept = if going_on { lesson.shown } else { lesson.steps.len() };
            let room = lesson::MOST_STEPS.saturating_sub(kept);
            if given.steps.len() > room {
                let why = if room == 0 {
                    lesson.more = None;
                    format!(
                        "The lesson is done: it has the {} steps a lesson holds, and nothing was added. Call no more for it, and sum up.",
                        lesson::MOST_STEPS
                    )
                } else {
                    format!(
                        "A lesson holds {} steps and this one has {kept}: {room} more fit, and none of these {} was taken. \
                         Give only what finishes it, without `more`.",
                        lesson::MOST_STEPS,
                        given.steps.len()
                    )
                };
                return said(answer, Err(why));
            }
            // Steps that join a lesson that's being shown are rehearsed
            // behind it, from its beginning. (Not those that go on from
            // a step the window couldn't show: they go on from the
            // window as it is, with whatever is open left open. Nor
            // those of a lesson in Split, whose copy is no longer the
            // design the lesson began on once the person has made it
            // theirs or theirs it.)
            // (Nor more of a picture's plan, all of which was rehearsed
            // with its first steps: unless steps of the agent's own
            // come with it.)
            let tried = drawing.as_ref().is_some_and(|drawing| !drawing.own);
            let staged = (lesson.staged.clone()).filter(|_| joining && self.rehearsal.on && !in_split && !tried);
            return match staged {
                Some(staged) => self.rehearse(Purpose::Join(kept), given, raw, None, answer, Some(staged), None),
                None => self.join(given, going_on, Some(answer), None),
            };
        }
        // A lesson of its own.
        if let Some(why) = self.cant_begin() {
            return said(answer, Err(why));
        }
        if self.rehearsal.on {
            // (Of a picture's plan, the whole of it is rehearsed.)
            let whole = drawing.map(|drawing| drawing.whole);
            return self.rehearse(Purpose::Fresh, given, raw, panels.then_some(asked), answer, None, whole);
        }
        self.begin(given, panels.then_some(asked), Some(answer), None, None);
    }

    /// A step that failed once its call was answered, as the next call
    /// is told of it, the once.
    pub(super) fn untold(&mut self) -> Option<String> {
        let why = self.teacher.untold.take()?;
        // (Told here, its teacher isn't shown the same in a turn after.)
        self.panels.assistant.look_dropped();
        let from = self.teacher.lesson.as_ref().map_or(1, |lesson| lesson.shown + 1);
        Some(format!(
            "{why} That was after the last call was answered: the steps just given weren't taken. \
             Call teach again with the steps from step {from} on."
        ))
    }

    /// Why a lesson of its own can't begin now, where it can't: the
    /// open one has the window.
    fn cant_begin(&self) -> Option<String> {
        let open = self.teacher.lesson.as_ref().filter(|open| open.acting())?;
        Some(match open.state {
            State::Paused => format!(
                "The open lesson is paused in the middle of {}: this one wasn't taken. Change the open one \
                 with `from`, answer in words, or ask the person to press End first.",
                open.place()
            ),
            _ => format!(
                "A lesson is being shown ({}): this one wasn't taken. Call again once it's over, \
                 or close it first with {{\"stop\": true}}.",
                open.place()
            ),
        })
    }

    /// More steps join the open lesson, where its own end (or, where a
    /// step couldn't be shown, from that step on), and are shown from
    /// there. `answer`: who's told, where they haven't been already.
    /// `seen`: what the steps were seen to leave, out of sight.
    pub(super) fn join(&mut self, given: Given, going_on: bool, answer: Option<Caller>, seen: Option<&Rehearsed>) {
        let Some(mut lesson) = self.teacher.lesson.take() else {
            return;
        };
        let now = self.now();
        let kept = if going_on { lesson.shown } else { lesson.steps.len() };
        lesson.steps.truncate(kept);
        lesson.steps.extend(given.steps);
        lesson.title = lesson.title.or(given.title);
        lesson.menus |= self.menu_bar == MenuBar::Systems && menus_wanted(&lesson.steps);
        lesson.more = given.more.then_some(now);
        lesson.failed = None;
        // (A look at how it came out that waited for its teacher's turn
        // to be over is let go: the lesson goes on.)
        self.panels.assistant.look_dropped();
        // (Whoever waited for the part before is told it goes on.)
        lesson.answer(Ok("The lesson goes on with more steps, given in another call.".into()));
        if matches!(lesson.state, State::Stopped | State::Done) {
            lesson.playing = true;
            lesson.done_at = None;
            self.begin_step(&mut lesson);
        }
        let (from, to) = (kept + 1, lesson.steps.len());
        self.keep_lesson(&mut lesson);
        if let Some(answer) = answer {
            self.hold_or_answer(&mut lesson, answer, from, to, seen);
        }
        self.teacher.lesson = Some(lesson);
    }

    /// A lesson of its own begins in the window. `panels`: it's the
    /// Agent panel's own teacher's, and how many messages the person
    /// had sent when it was given. `answer`: who's told how it went,
    /// where they haven't been already. `staged`: the window as it was
    /// rehearsed from, where it was.
    pub(super) fn begin(
        &mut self,
        given: Given,
        panels: Option<u64>,
        answer: Option<Caller>,
        staged: Option<Arc<Staged>>,
        seen: Option<&Rehearsed>,
    ) {
        if let Some(why) = self.cant_begin() {
            if let Some(answer) = answer {
                let _ = answer.send(Err(why));
            }
            return;
        }
        if let Some(open) = self.teacher.lesson.take() {
            self.close(open, Closed::Replaced);
        }
        let here = self.tabs[self.current].id;
        let now = self.now();
        let more = given.more.then_some(now);
        let practice = given.practice;
        // (As the design is before its first step, for one that's kept.)
        let began = self.began();
        let mut lesson = self.open_lesson(given, here);
        lesson.more = more;
        lesson.staged = staged;
        lesson.practice = practice;
        if let Some(asked) = panels {
            // The Agent panel's own teacher's: it has a card in the
            // chat, and is kept from here on.
            let id = (self.panels.assistant).lesson_began(lesson.title.as_deref(), &self.settings);
            lesson.id = Some(id.clone());
            lesson.panels = Some(asked);
            lesson.keeping = Some(crate::lessons::Kept { id, practice, ..began });
            self.keep_lesson(&mut lesson);
        }
        // For practice: beside the design, from its first step.
        if practice {
            self.split_on(&mut lesson);
        }
        self.begin_step(&mut lesson);
        let to = lesson.steps.len();
        if let Some(answer) = answer {
            self.hold_or_answer(&mut lesson, answer, 1, to, seen);
        }
        self.teacher.lesson = Some(lesson);
    }

    /// With more steps to come the call is answered at once (with what
    /// the steps were seen to leave, where they were rehearsed); else
    /// it waits for the lesson.
    fn hold_or_answer(
        &mut self,
        lesson: &mut Lesson,
        answer: Caller,
        from: usize,
        to: usize,
        seen: Option<&Rehearsed>,
    ) {
        if lesson.more.is_none() {
            lesson.call = Some(answer);
            return;
        }
        let steps = if from == to {
            format!("step {from}")
        } else {
            format!("steps {from} to {to}")
        };
        let split = self.teacher.split.is_some();
        let left = match seen {
            Some(seen) if split => self.whats_new(lesson.tab, seen, &answer, LEFT_ON_THE_COPY),
            Some(seen) => self.whats_new(lesson.tab, seen, &answer, LEFT_BY_THESE),
            None => String::new(),
        };
        let beside = match split {
            true => " They're shown in Split: on a copy beside the person's own design, which they leave as it is.",
            false => "",
        };
        // (A picture's plan: what's still to send is captions, and the
        // app says `more` itself. Which are left is said after this.)
        let next = match lesson.steps.last().is_some_and(|step| step.part.is_some()) {
            true => "write the captions that follow now and send only those.",
            false => {
                "write the steps that follow now and send only those, with `more` again while there are more still \
                 to come; they join where these end."
            }
        };
        let _ = answer.send(Ok(format!(
            "Taken: {steps}, shown from now (the lesson is at {}).{beside} Don't watch them or wait for them, and read \
             nothing meanwhile: {next} If one of these can't be shown, the next call is told.{left}",
            lesson.place()
        )));
    }

    fn open_lesson(&mut self, given: Given, tab: u64) -> Lesson {
        // As the person has things, for End: kept from the first of
        // the lessons given one after another.
        let assistant = self.panel_shown(Panel::Assistant);
        match &mut self.teacher.kept {
            Some(kept) => kept.assistant |= assistant,
            None => {
                self.teacher.kept = Some(Kept {
                    tool: self.tools.in_hand(),
                    settings: self.settings.clone(),
                    assistant,
                });
            }
        }
        // The Agent panel is put away for as long.
        if assistant {
            self.settings.closes_panel(Panel::Assistant.name(), true);
        }
        let view = self.tabs[self.current].canvas.view;
        let pointer = (self.teacher.left_at)
            .filter(|at| view.contains(*at))
            .unwrap_or(view.center());
        let menus = self.menu_bar == MenuBar::Systems && menus_wanted(&given.steps);
        let given_video_title = given.video_title.clone();
        Lesson {
            tab,
            title: given.title,
            steps: given.steps,
            shown: 0,
            state: State::Showing,
            playing: true,
            more: None,
            ops: VecDeque::new(),
            action: 0,
            glide: None,
            waited: 0.0,
            befores: Vec::new(),
            floor: 0,
            practice: false,
            call: None,
            failed: None,
            pointer,
            down: None,
            let_go: None,
            held: Held::default(),
            note: None,
            outline: None,
            rings: Vec::new(),
            hurry: false,
            one_more: false,
            by_hand: false,
            theirs: false,
            clicking: false,
            pausing: false,
            hops: 0,
            tile: None,
            gap: 0.0,
            done_at: None,
            away: false,
            view_was: None,
            view_set: false,
            menus,
            id: None,
            panels: None,
            keeping: None,
            look: None,
            staged: None,
            video_title: given_video_title,
        }
    }

    // --- lessons kept, changed and opened again ---------------------------------------

    /// As things are on the design in front, for a lesson that begins
    /// here to be kept with.
    fn began(&self) -> crate::lessons::Kept {
        let document = &self.tabs[self.current].document;
        let picked = (document.selection().iter())
            .filter_map(|id| document.design.objects.iter().position(|object| object.id == *id))
            .collect();
        crate::lessons::Kept {
            id: String::new(),
            title: None,
            steps: Vec::new(),
            start: crate::lessons::drawn(&document.design),
            picked,
            tool: (self.tools.in_hand())
                .name_in(crate::words::Language::English.words())
                .to_string(),
            look: self.settings.look,
            end: None,
            changed: 0,
            practice: false,
            pictures: Vec::new(),
            video_title: None,
        }
    }

    /// Keeps the lesson as it is now, where it's one that's kept.
    fn keep_lesson(&mut self, lesson: &mut Lesson) {
        let Some(kept) = &mut lesson.keeping else {
            return;
        };
        kept.title = lesson.title.clone();
        kept.video_title = lesson.video_title.clone();
        kept.steps = lesson.steps.iter().map(|step| step.given.clone()).collect();
        // The pictures its steps lay are kept with it.
        let laid = (lesson.steps.iter())
            .flat_map(|step| &step.actions)
            .filter_map(|action| match &action.does {
                Does::Click { file: Some(file), .. } => Some(file),
                _ => None,
            });
        for file in laid {
            if kept.pictures.iter().any(|picture| picture.path == *file) {
                continue;
            }
            if let Some(read) = self.teacher.pictures.iter().find(|picture| picture.path == *file) {
                kept.pictures
                    .push(crate::lessons::KeptPicture::of(read, kept.pictures.len() + 1));
            }
        }
        self.lessons.keep(kept.clone());
    }

    /// The same, with the design as the lesson has left it, to know it
    /// again by.
    /// (A lesson in Split leaves the design as it was: it has no such
    /// mark, and is known again by the design it began on.)
    fn keep_lesson_left(&mut self, lesson: &mut Lesson) {
        let left = (self.tabs.iter())
            .find(|tab| tab.id == lesson.tab)
            .map(|tab| crate::lessons::fingerprint(&crate::lessons::drawn(&tab.document.design)));
        let split = (self.teacher.split.as_ref()).is_some_and(|split| split.tab == lesson.tab);
        if let (Some(kept), Some(left)) = (&mut lesson.keeping, left) {
            kept.end = (!split).then_some(left);
        }
        self.keep_lesson(lesson);
    }

    /// Waits for the lessons that are kept to be written where they're
    /// kept. (For a test.)
    pub fn lessons_settled(&self) {
        self.lessons.settle();
    }

    /// `teach` with `from`: the open lesson's steps from that one on
    /// are these. Later than the step being shown, only what's still
    /// to come changes; at it or before it, the design is put back as
    /// it was before that step, and the lesson plays from there.
    fn changed_from(&mut self, given: Given, from: usize, answer: Caller) {
        let said = |answer: Caller, why: String| {
            let _ = answer.send(Err(why));
        };
        let here = self.tabs[self.current].id;
        let open_here = (self.teacher.lesson.as_ref()).is_some_and(|lesson| lesson.tab == here && !lesson.away);
        if !open_here {
            return said(
                answer,
                "There's no lesson open here to change: `from` replaces steps of the lesson that's open on the design \
                 in front. Give the lesson without `from`."
                    .into(),
            );
        }
        if self.video_being_made() {
            return said(
                answer,
                "A video of the open lesson is being made, so its steps can't be changed now: `from` replaces steps \
                 of the lesson that's open. Give it again once the video is saved, or give the lesson without `from`."
                    .into(),
            );
        }
        let Some(mut lesson) = self.teacher.lesson.take() else {
            return;
        };
        let steps = lesson.steps.len();
        let refuse = |this: &mut App, lesson: Lesson, answer: Caller, why: String| {
            this.teacher.lesson = Some(lesson);
            said(answer, why);
        };
        if from < 1 || from > steps + 1 {
            let why = format!(
                "`from` is the number of a step of the open lesson, a whole number from 1 to {} ({} adds after its \
                 last step): nothing was changed.",
                steps + 1,
                steps + 1
            );
            return refuse(self, lesson, answer, why);
        }
        if lesson.state == State::Stopped && from > lesson.shown + 1 {
            let at = lesson.shown + 1;
            let why = format!(
                "The lesson stopped at step {at}, which couldn't be shown: `from` may not be later than {at}. Put that \
                 step right first, or one before it."
            );
            return refuse(self, lesson, answer, why);
        }
        if from - 1 + given.steps.len() > lesson::MOST_STEPS {
            let why = format!(
                "A lesson holds {} steps: {} fit from step {from} on, and none of these {} was taken.",
                lesson::MOST_STEPS,
                lesson::MOST_STEPS - (from - 1),
                given.steps.len()
            );
            return refuse(self, lesson, answer, why);
        }
        // How many of its steps have begun: shown, or under way.
        let begun = lesson.shown + usize::from(lesson.under_way());
        if from <= begun && (lesson.befores.len() < from || from <= lesson.floor) {
            let why = format!(
                "The design as it was before step {from} isn't kept any more, so the lesson can't go back there. \
                 Give the changed steps from step {} on.",
                begun + 1
            );
            return refuse(self, lesson, answer, why);
        }
        let now = self.now();
        lesson.steps.truncate(from - 1);
        lesson.steps.extend(given.steps);
        lesson.title = lesson.title.take().or(given.title);
        lesson.menus |= self.menu_bar == MenuBar::Systems && menus_wanted(&lesson.steps);
        lesson.more = given.more.then_some(now);
        lesson.failed = None;
        self.teacher.untold = None;
        self.panels.assistant.look_dropped();
        lesson.answer(Ok(format!(
            "The lesson was changed from step {from} on, in another call."
        )));
        if from > begun {
            // Only what's still to come: where it is, what it holds and
            // a step paused half way are as they were. One that had
            // nothing more to show, or had stopped there, goes on.
            if matches!(lesson.state, State::Stopped | State::Done) {
                lesson.playing = true;
                lesson.done_at = None;
                self.begin_step(&mut lesson);
            }
        } else {
            // As it was before that step, and played from there.
            (lesson.playing, lesson.one_more, lesson.done_at) = (true, false, None);
            self.back_to_before(&mut lesson, Then::At(from - 1));
        }
        self.keep_lesson(&mut lesson);
        let to = lesson.steps.len();
        self.hold_or_answer(&mut lesson, answer, from, to, None);
        self.teacher.lesson = Some(lesson);
    }

    /// Opens a kept lesson again, from its card. On the design as the
    /// lesson left it, it's open at its end, to be played again; on the
    /// design as it was before the lesson, it plays from its first
    /// step; on anything else, in a tab of its own, named after it, on
    /// the design it began from. Nothing, while it's the one open or
    /// another waits behind a tab; one that can't be read any more is
    /// let go of, and its card says so. One that was given for
    /// practice is shown beside the design again where that's the
    /// design it began on; in a tab of its own it's shown on the design
    /// there, which is the lesson's own to change.
    pub fn reopen_lesson(&mut self, id: &str) {
        self.reopen(id, true);
    }

    /// Opens a kept lesson again, playing from its first step where it
    /// begins there, or waiting before it (`playing` false: for its
    /// video). True: it's the lesson that's open now. Nothing while a
    /// video of the open lesson is being made.
    pub(super) fn reopen(&mut self, id: &str, playing: bool) -> bool {
        if !self.at_work() || self.video_being_made() {
            return false;
        }
        let here = self.tabs[self.current].id;
        if let Some(open) = &self.teacher.lesson
            && (open.id.as_deref() == Some(id) || open.tab != here || open.acting())
        {
            return false;
        }
        let Some(kept) = self.lessons.get(id) else {
            return false;
        };
        let title = kept.title.clone();
        // (The pictures its steps lay, kept with it: held again.)
        for picture in &kept.pictures {
            self.hold_picture(crate::drawing::Picture {
                path: picture.path.clone(),
                name: picture.name.clone(),
                bytes: picture.bytes.clone(),
            });
        }
        let pictures = self.pictures_read();
        let name = title.clone().unwrap_or_else(|| words().teach.lesson_word.to_string());
        let start = crate::document::design_of(kept.start.as_bytes(), &name);
        let read = start.ok().and_then(|start| {
            let window = lesson::Window {
                design: &start,
                joining: false,
                pictures: &pictures,
                own: true,
            };
            let given = serde_json::json!({"title": title, "steps": kept.steps});
            match lesson::read(&given, &window) {
                Ok(Call::Steps(given)) => Some((start, given)),
                _ => None,
            }
        });
        let Some((mut start, given)) = read else {
            self.lessons.forget(id);
            return false;
        };
        if let Some(open) = self.teacher.lesson.take() {
            self.close(open, Closed::Replaced);
        }
        let front = crate::lessons::drawn(&self.tabs[self.current].document.design);
        let as_before = front == kept.start;
        let as_left = !as_before && kept.end.as_deref() == Some(crate::lessons::fingerprint(&front).as_str());
        if as_before || as_left {
            start.name = self.tabs[self.current].document.design.name.clone();
        } else {
            // A tab of its own, on the design it began from.
            start.name = name;
            let document = crate::document::Document::reopened(start.clone(), None, (None, None, None), true);
            let mut tab = super::Tab::of(document);
            // (Where the cloth is, until the new one has been drawn.)
            tab.canvas.view = self.tabs[self.current].canvas.view;
            self.tabs.push(tab);
            self.show_tab(self.tabs.len() - 1);
            self.spare = false;
        }
        let tab = self.tabs[self.current].id;
        let picked: Vec<_> = (kept.picked.iter())
            .filter_map(|place| start.objects.get(*place).map(|object| object.id))
            .collect();
        let tool = lesson::tool_named(&kept.tool, words()).unwrap_or(Tool::Select);
        // The cloth looked at as it was for the lesson, for as long; the
        // thread as thick and lit as the person has it.
        let persons = self.settings.look;
        let mut lesson = self.open_lesson(given, tab);
        let lessons = crate::settings::Look {
            thickness: persons.thickness,
            light: persons.light,
            ..kept.look
        };
        self.settings.look = lessons;
        lesson.id = Some(id.to_string());
        lesson.video_title = kept.video_title.clone();
        lesson.look = Some((persons, lessons));
        if as_left {
            // At its end, with where it began to go back to.
            lesson.befores = vec![Before {
                design: start,
                picked,
                tool,
            }];
            lesson.shown = lesson.steps.len();
            (lesson.state, lesson.playing) = (State::Done, false);
            lesson.done_at = Some(self.now());
            // (Nothing's being shown: the Agent panel stays.)
            if self.teacher.kept.as_ref().is_some_and(|kept| kept.assistant) {
                self.settings.closes_panel(Panel::Assistant.name(), false);
            }
        } else {
            self.tabs[self.current].document.select(&picked);
            self.tools.take(tool);
            lesson.practice = kept.practice;
            if !playing {
                // (Before its first step, for whoever plays it.)
                (lesson.state, lesson.playing) = (State::Waiting, false);
            } else {
                if kept.practice && as_before {
                    self.split_on(&mut lesson);
                }
                self.begin_step(&mut lesson);
            }
        }
        self.teacher.lesson = Some(lesson);
        true
    }

    /// The field for a question on the lesson's bar, shown or put
    /// away, where a lesson's bar is up on the design in front and
    /// there's an agent to ask: in place of the Agent panel. True:
    /// that's what was done.
    pub(crate) fn asks_on_bar(&mut self) -> bool {
        let here = self.at_work().then(|| self.tabs[self.current].id);
        let up = (self.teacher.lesson.as_ref()).is_some_and(|lesson| Some(lesson.tab) == here && !lesson.away);
        if !up || self.settings.ai_off || self.panels.assistant.agent(&self.settings).is_none() {
            return false;
        }
        self.teacher.asking.wanted = true;
        true
    }

    /// Whether there's a teacher to ask from a lesson's bar: an agent
    /// set up in the Agent panel, with its program on the computer.
    fn can_ask(&mut self, ctx: &egui::Context) -> bool {
        let assistant = &mut self.panels.assistant;
        !self.settings.ai_off
            && assistant.agent(&self.settings).is_some()
            && assistant.ready(ctx, &self.settings).is_some()
    }

    /// The lesson stops where it is, in the middle of a step too.
    fn pause(lesson: &mut Lesson) {
        (lesson.playing, lesson.one_more) = (false, false);
        if lesson.state != State::Showing {
            return;
        }
        if lesson.ops.is_empty() {
            (lesson.state, lesson.gap) = (State::Waiting, 0.0);
        } else if lesson.clicking {
            // (In the middle of a click: once it's over.)
            lesson.pausing = true;
        } else {
            lesson.state = State::Paused;
        }
    }

    fn before(&self) -> Before {
        let tab = &self.tabs[self.current];
        Before {
            design: tab.document.design.clone(),
            picked: tab.document.selection().to_vec(),
            tool: self.tools.in_hand(),
        }
    }

    /// Begins the step after the ones shown: in Split, on the teacher's
    /// copy, which is in front from here on.
    pub(super) fn begin_step(&mut self, lesson: &mut Lesson) {
        let Some(step) = lesson.steps.get(lesson.shown) else {
            return;
        };
        if !lesson.away {
            self.front(true);
        }
        lesson.befores.truncate(lesson.shown);
        lesson.befores.push(self.before());
        let letters = step.say.chars().count() as f32;
        lesson.ops.clear();
        if step.actions.is_empty() {
            lesson.ops.push_back(Op::Wait((1.2 + 0.045 * letters).min(9.0)));
        } else {
            // (In a video the sentence is over the picture for the whole
            // step: 0.6 s at most before the step begins.)
            let most = if self.teacher.filmed { 0.6 } else { 2.0 };
            lesson.ops.push_back(Op::Wait((0.35 + 0.02 * letters).min(most)));
            lesson.ops.extend((0..step.actions.len()).map(Op::Act));
        }
        (lesson.state, lesson.failed, lesson.done_at) = (State::Showing, None, None);
        (lesson.action, lesson.waited, lesson.hops, lesson.gap) = (0, 0.0, 0, 0.0);
        (lesson.glide, lesson.note, lesson.outline) = (None, None, None);
    }

    // --- each frame, before the window is drawn -----------------------------------------

    /// Has the open lesson go on by a frame.
    pub(crate) fn teach_on(&mut self, ctx: &egui::Context) {
        self.teacher.frame += 1;
        self.teacher.showing = true;
        self.teacher.regions = teacher::marks_taken(ctx);
        let now = ctx.input(|input| input.time);
        let passed = ((now - self.teacher.last) as f32).clamp(0.0, 0.5);
        self.teacher.last = now;
        self.read_screens(ctx);
        self.hear(ctx);
        self.tend_rehearsal(ctx);
        self.tend_video(ctx);
        self.tend_early_picture(self.panels.assistant.teachers_turn());
        self.show_early();
        self.glance(true);
        self.break_in(ctx);
        let Some(mut lesson) = self.teacher.lesson.take() else {
            self.hand_back();
            return;
        };
        // Its design's tab closed: it's over.
        let Some(place) = self.tabs.iter().position(|tab| tab.id == lesson.tab) else {
            self.close(lesson, Closed::Gone);
            self.hand_back();
            return;
        };
        // The person went to another design, or away from the work
        // area: it waits there out of sight.
        let away = place != self.current || !self.at_work();
        if away != lesson.away {
            lesson.away = away;
            if away {
                if lesson.state == State::Showing || lesson.state == State::Paused {
                    // (The step under way is let go of where it is: it
                    // is shown again from what's there, once asked.)
                    self.let_go(&mut lesson);
                    lesson.ops.clear();
                    lesson.state = State::Waiting;
                }
                (lesson.playing, lesson.theirs) = (false, true);
                let at = lesson.place();
                lesson.answer(Ok(format!(
                    "The person went to another design at {at}. The lesson is kept on its own design, paused, \
                     and goes on when they come back and ask it to. Don't call again unless asked."
                )));
            }
        }
        if away {
            // (In Split, its design has the person's own in front.)
            self.turn(&lesson);
            self.teacher.lesson = Some(lesson);
            self.hand_back();
            return;
        }
        // Escape, while the window was the teacher's, closes it.
        // (While a video is recorded in the window it gives the video
        // up instead, and the lesson stays open, stopped where it is.)
        let escaped = std::mem::take(&mut self.teacher.wire().escaped);
        if escaped && self.teacher.recording.is_some() {
            self.recording_over();
            Self::pause(&mut lesson);
        } else if escaped && lesson.acting() {
            self.close(lesson, Closed::Escaped);
            self.hand_back();
            return;
        }
        // More steps that never come: it's what was given.
        let left = lesson.panels.is_some() && !self.panels.assistant.teachers_turn();
        if lesson.more.is_some_and(|since| left || now - since > 240.0) {
            lesson.more = None;
        }
        if let Some(why) = self.teacher.refused.take() {
            self.fail(&mut lesson, why);
        }
        // The Agent panel is put away for as long as the window is the
        // teacher's (and brought back as the lesson closes).
        if lesson.acting() && self.panel_shown(Panel::Assistant) {
            if let Some(kept) = &mut self.teacher.kept {
                kept.assistant = true;
            }
            self.settings.closes_panel(Panel::Assistant.name(), true);
        }
        // (On a copy a video is made of: at the video's pace, and not at
        // all while its camera is on its way to where the teacher goes.)
        // (And in a window a video is recorded in: by a thirtieth of a
        // second for each picture taken of it.)
        let passed = self.record_before(ctx, &mut lesson, passed);
        if lesson.state == State::Showing && !self.teacher.stay {
            let speed = self.teacher.pace.unwrap_or_else(|| self.settings.lesson_speed());
            let speed = speed * if lesson.hurry { teacher::HURRY } else { 1.0 };
            self.advance(ctx, &mut lesson, passed * speed);
        }
        self.record_after(ctx, &lesson);
        lesson.rings.retain(|(_, since)| now - since < 0.5);
        // In Split: the teacher's copy in front while the window is the
        // teacher's, the person's own design the rest of the time. (The
        // window is the teacher's for as long as its copy is in front.)
        // (And for the whole of a video recorded in it.)
        let taken = self.turn(&lesson) || lesson.acting() || self.teacher.recording.is_some();
        {
            let mut wire = self.teacher.wire();
            wire.taken = taken;
            wire.at = lesson.pointer;
            wire.down = lesson.down.is_some();
            wire.held = lesson.held.modifiers();
        }
        teacher::set_acting(taken);
        self.teacher.lesson = Some(lesson);
        ctx.request_repaint();
    }

    /// Tells the server how the lesson stands, for the calls that wait
    /// and for an agent's other tools: as the window is drawn, and
    /// (`drawn` false) while it isn't.
    pub(crate) fn glance(&self, drawn: bool) {
        let open = self.teacher.lesson.as_ref().map(Lesson::place);
        let preparing = self.teacher.rehearsing.is_some();
        self.agents.glance(self.lesson_playing(), open, preparing, drawn);
    }

    /// A command of the person's own, on their files or designs, chosen
    /// from the system's menus while the window was the teacher's: the
    /// step under way is taken back to its start and the lesson waits
    /// there; then the command is theirs, on their design.
    fn break_in(&mut self, ctx: &egui::Context) {
        let Some((command, begun)) = self.teacher.theirs.take() else {
            return;
        };
        if self.teacher.acting() {
            if !begun && let Some(mut lesson) = self.teacher.lesson.take() {
                (lesson.playing, lesson.one_more) = (false, false);
                if lesson.befores.len() > lesson.shown {
                    self.back_to_before(&mut lesson, Then::Wait);
                } else {
                    // (Between two steps: there's none to take back.)
                    self.let_go(&mut lesson);
                    lesson.ops.clear();
                    (lesson.state, lesson.gap) = (State::Waiting, 0.0);
                }
                self.teacher.lesson = Some(lesson);
            }
            self.teacher.theirs = Some((command, true));
            return;
        }
        // (In Split their own design is in front first: nothing on
        // their files or designs is ever done to the teacher's copy.)
        self.theirs_in_front();
        teacher::set_acting(false);
        self.teacher.wire().taken = false;
        self.teacher.showing = false;
        self.run(command, ctx);
        self.teacher.showing = true;
        // (Gone to another design with it, its agent is told that.)
        let here = self.tabs.get(self.current).map(|tab| tab.id).filter(|_| self.at_work());
        if let Some(lesson) = &mut self.teacher.lesson
            && here == Some(lesson.tab)
        {
            let at = lesson.place();
            lesson.answer(Ok(format!(
                "The person broke in with a command of their own at {at}: the step was taken back to its start and the \
                 lesson waits there, paused, for them to go on. Don't call again unless they ask."
            )));
        }
    }

    /// Has the window say what's in it for as long as a lesson is open
    /// or its screen is to be read, and no longer: at each drawing, by
    /// what that drawing itself says (see [`Tree`]). Where it says so
    /// already as the teacher comes to want it, something else reads the
    /// window, and it's left on once the teacher is done; where that
    /// stops reading in the middle of a lesson, the teacher asks itself
    /// from then on.
    fn hear(&mut self, ctx: &egui::Context) {
        let wanted = self.teacher.lesson.is_some() || !self.teacher.readings.is_empty();
        let said = teacher::said(ctx);
        self.teacher.tree = match (wanted, self.teacher.tree) {
            (true, Tree::Unasked | Tree::Theirs) if said => Tree::Theirs,
            (true, _) => {
                // (Asked again at every drawing: whatever turns it off
                // meanwhile, a reader of the screen that goes, doesn't
                // leave the lesson with nothing to find.)
                ctx.enable_accesskit();
                ctx.request_repaint();
                Tree::Ours
            }
            (false, Tree::Ours) => {
                ctx.disable_accesskit();
                Tree::Unasked
            }
            (false, _) => Tree::Unasked,
        };
    }

    /// The window is the person's: nothing is set aside.
    fn hand_back(&mut self) {
        teacher::set_acting(false);
        let closed = self.teacher.lesson.is_none();
        let mut wire = self.teacher.wire();
        wire.taken = false;
        if closed {
            (wire.bar, wire.typing) = (None, false);
        }
    }

    fn send(&mut self, event: Event) {
        if !matches!(event, Event::PointerMoved(_)) {
            self.teacher.sent = self.teacher.frame;
        }
        self.teacher.wire().events.push(event);
    }

    fn tap(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.send(Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            });
        }
    }

    fn button(&mut self, lesson: &mut Lesson, button: PointerButton, pressed: bool) {
        let modifiers = lesson.held.modifiers();
        self.send(Event::PointerMoved(lesson.pointer));
        self.send(Event::PointerButton {
            pos: lesson.pointer,
            button,
            pressed,
            modifiers,
        });
        lesson.down = pressed.then_some(button);
        if pressed {
            lesson.rings.push((lesson.pointer, self.now()));
        }
    }

    /// Lets go of whatever the teacher holds.
    pub(super) fn let_go(&mut self, lesson: &mut Lesson) {
        if let Some(button) = lesson.down {
            self.button(lesson, button, false);
        }
        (lesson.held, lesson.glide, lesson.note, lesson.outline) = (Held::default(), None, None, None);
        (lesson.hurry, lesson.clicking, lesson.pausing) = (false, false, false);
    }

    /// The step couldn't be shown: everything is let go of, what it
    /// had done is taken back, and the lesson stops there.
    fn fail(&mut self, lesson: &mut Lesson, why: String) {
        let step = lesson.shown + 1;
        let told = format!("Step {step}, action {}: {why}", lesson.action + 1);
        let line: String = why
            .split_inclusive(['.', ':'])
            .next()
            .unwrap_or(&why)
            .chars()
            .take(200)
            .collect();
        let line = line.trim_end_matches(':').trim().to_string();
        if lesson.panels.is_some() {
            self.panels.assistant.step_failed(step, &line);
        }
        lesson.failed = Some((told, line));
        lesson.playing = false;
        lesson.one_more = false;
        self.back_to_before(lesson, Then::Stop);
    }

    /// Has things be as they were before the step under way (or, with
    /// none, the last one shown), once what's half done is let go.
    fn back_to_before(&mut self, lesson: &mut Lesson, then: Then) {
        // (In Split it's the teacher's copy that's taken back: in front
        // from here on.)
        if !lesson.away {
            self.front(true);
        }
        self.let_go(lesson);
        lesson.ops.clear();
        // (Escape puts away a menu or a list that's open and gives up
        // what's half drawn, as it does for a hand.)
        if lesson.befores.len() > lesson.shown || then != Then::Stop {
            lesson.ops.push_back(Op::Tap(Key::Escape, Modifiers::NONE));
        }
        lesson.ops.push_back(Op::Wait(0.0));
        lesson.ops.push_back(Op::Restore(then));
        lesson.state = State::Showing;
    }

    pub(super) fn restore(&mut self, before: &Before) {
        let tab = &mut self.tabs[self.current];
        if tab.document.design != before.design {
            let was = before.design.clone();
            tab.document.change(|design| {
                *design = was;
                Some(())
            });
        }
        tab.document.select(&before.picked);
        self.tools.take(before.tool);
    }

    /// A step was shown through.
    fn step_shown(&mut self, lesson: &mut Lesson) {
        lesson.shown += 1;
        lesson.hurry = false;
        lesson.held = Held::default();
        lesson.outline = None;
        if !lesson.by_hand || lesson.playing {
            lesson.note = None;
        }
        if lesson.shown < lesson.steps.len() {
            if lesson.playing {
                // (Half as long between two steps of a video.)
                lesson.gap = if self.teacher.filmed { 0.35 } else { 0.7 };
            } else if std::mem::take(&mut lesson.one_more) {
                self.begin_step(lesson);
            } else {
                lesson.state = State::Waiting;
            }
            return;
        }
        // The last it has.
        lesson.state = State::Done;
        lesson.one_more = false;
        lesson.done_at = Some(self.now());
        self.keep_lesson_left(lesson);
        if let Some((zoom, middle)) = lesson.view_was.take().filter(|_| !lesson.view_set) {
            self.tabs[self.current].canvas.look_at(zoom, middle);
        }
        let count = lesson.steps.len();
        let steps = if count == 1 {
            "1 step".to_string()
        } else {
            format!("{count} steps")
        };
        let heard = match lesson.call.take() {
            None => false,
            // (Their design hasn't changed: there's no picture of it.)
            Some(call) if self.teacher.split.is_some() => (call.send(Ok(format!(
                "The lesson was shown in Split: {steps}, {ON_A_COPY}. It's theirs to try each step on. Say in a \
                 line what they saw: don't go through the steps again."
            ))))
            .is_ok(),
            Some(call) => {
                let left = self.whats_there(lesson.tab, &call);
                (call.send(Ok(format!(
                    "The lesson was shown: {steps}, carried out in Broidy's window as the person watched. The design is as \
                     the lesson left it. Say in a line what they saw: don't go through the steps again.{left}"
                ))))
                .is_ok()
            }
        };
        // Nobody heard that: the call that gave it was answered before
        // (let go, the lesson outlasting what a call is held; or taken
        // with more to come that never came). The panel's teacher is
        // shown how it came out, in a turn of its own.
        if !heard {
            self.look_back(lesson, None);
        }
    }

    /// The lesson is over, or has stopped on a step, and its teacher
    /// wasn't told: the Agent panel's own is given a turn to see how it
    /// came out, with a picture of the design as it's sewn, and to put
    /// it right. False, and nothing comes of it, where it isn't the
    /// teacher's to take: the lesson is another agent's, the person has
    /// written since it was given, has taken it a step at a time or
    /// played it again, has left it and come back, has it in Split, or
    /// is writing a question on its bar; and where the panel says no
    /// ([`crate::assistant::AssistantPanel::look_back`]).
    fn look_back(&mut self, lesson: &Lesson, stopped: Option<(usize, String)>) -> bool {
        let asking = &self.teacher.asking;
        let theirs = lesson.theirs
            || lesson.by_hand
            || lesson.away
            || asking.typing
            // (A question of theirs that waits for its answer: not the
            // bar waiting for the teacher's word on the lesson as it
            // was, in the turn that has just put it right.)
            || (asking.waiting.is_some() && !asking.looked_at)
            || !asking.draft.trim().is_empty();
        if lesson.panels != Some(self.panels.assistant.asks()) || theirs || self.teacher.split.is_some() {
            return false;
        }
        let Some(tab) = self.tabs.iter().find(|tab| tab.id == lesson.tab) else {
            return false;
        };
        let document = &tab.document;
        let picture = match document.design.objects.is_empty() {
            true => None,
            false => crate::rehearsal::picture(&document.design, &document.plan),
        };
        let laid = (crate::rehearsal::laid_over(&document.design).into_iter())
            .zip(&document.design.objects)
            .filter_map(|(under, object)| Some((object.name.clone(), under?)))
            .collect();
        let shown = crate::tutor::Looked {
            laid,
            title: lesson.title.clone(),
            says: lesson.steps.iter().map(|step| step.say.clone()).collect(),
            stopped,
        };
        self.panels.assistant.look_back(shown, picture)
    }

    fn advance(&mut self, ctx: &egui::Context, lesson: &mut Lesson, mut passed: f32) {
        // What was handed to the window at the last frame is the
        // window's to answer in this one: nothing more until it has.
        // (The time isn't lost: it counts toward what's waited for next.)
        if self.teacher.sent != 0 && self.teacher.frame <= self.teacher.sent + 1 {
            self.teacher.owed += passed;
            return;
        }
        // (So with the sides of a lesson in Split just changed: the
        // window is drawn with the teacher's copy in front first.)
        if self.just_turned() {
            self.teacher.owed += passed;
            return;
        }
        passed += std::mem::take(&mut self.teacher.owed);
        if lesson.gap > 0.0 {
            lesson.gap -= passed;
            if lesson.gap > 0.0 {
                return;
            }
            self.begin_step(lesson);
            return;
        }
        // (One thing that reaches the window a frame: it answers it
        // before the next.)
        for _ in 0..64 {
            let Some(op) = lesson.ops.pop_front() else {
                // (A part of a picture, once its last step is through:
                // what was drawn is the outline that was planned.)
                if let Err(why) = self.part_drawn(lesson) {
                    self.fail(lesson, why);
                    return;
                }
                self.step_shown(lesson);
                return;
            };
            let over = match self.carry_out(ctx, lesson, op, &mut passed) {
                Ok(over) => over,
                Err(why) => {
                    self.fail(lesson, why);
                    return;
                }
            };
            if over {
                return;
            }
        }
    }

    /// Carries one thing out. True: the frame is over (it waits, or
    /// something was handed to the window).
    fn carry_out(
        &mut self,
        ctx: &egui::Context,
        lesson: &mut Lesson,
        op: Op,
        passed: &mut f32,
    ) -> Result<bool, String> {
        match op {
            Op::Apart => {
                let now = ctx.input(|input| input.time);
                let soon = ctx.options(|options| options.input_options.max_double_click_delay) + APART.1;
                let twice = lesson.let_go.is_some_and(|(at, when)| {
                    at.distance(lesson.pointer) < APART.0 && (0.0..soon).contains(&(now - when))
                });
                if twice {
                    lesson.ops.push_front(Op::Apart);
                    return Ok(true);
                }
                Ok(false)
            }
            Op::Wait(left) => {
                if left > *passed {
                    lesson.ops.push_front(Op::Wait(left - *passed));
                    return Ok(true);
                }
                *passed -= left;
                Ok(false)
            }
            Op::Act(which) => {
                lesson.action = which;
                (lesson.waited, lesson.hops) = (0.0, 0);
                let action = lesson.steps[lesson.shown].actions[which].clone();
                let last = which + 1 == lesson.steps[lesson.shown].actions.len();
                let mut ops = self.plan(ctx, lesson, &action)?;
                // (A thread's note goes up with its name, once the
                // pointer is on it: see [`App::seek`].)
                if let Some(tip) = (action.tip.as_ref()).filter(|_| !matches!(action.does, Does::Thread(_))) {
                    // (Beside what the action uses: up once it's there.)
                    let at = ops
                        .iter()
                        .rposition(|op| matches!(op, Op::Go { .. }))
                        .map_or(0, |at| at + 1);
                    ops.insert(
                        at,
                        Op::Note {
                            title: None,
                            text: tip.clone(),
                        },
                    );
                }
                ops.push(Op::Wait(0.25));
                ops.push(Op::Read { last });
                for op in ops.into_iter().rev() {
                    lesson.ops.push_front(op);
                }
                Ok(false)
            }
            Op::Read { last } => {
                let Some(note) = &lesson.note else {
                    return Ok(false);
                };
                if last && !lesson.playing && !lesson.hurry {
                    // Taken by hand, the step's last note stays up.
                    lesson.by_hand = true;
                    return Ok(false);
                }
                // (A video has no notes: the pointer rests there 1.1 s.)
                let takes = match self.teacher.filmed {
                    true => 1.1,
                    false => teacher::reading(&note.text, note.title.is_some()),
                };
                lesson.ops.push_front(Op::Unnote);
                lesson.ops.push_front(Op::Wait(takes));
                Ok(false)
            }
            Op::Note { title, text } => {
                let about = lesson
                    .outline
                    .unwrap_or(Rect::from_center_size(lesson.pointer, Vec2::splat(28.0)));
                lesson.note = Some(Note { title, text, about });
                Ok(false)
            }
            Op::Unnote => {
                lesson.note = None;
                Ok(false)
            }
            Op::Hold(held) => {
                lesson.held = held;
                Ok(false)
            }
            Op::LetGo => {
                lesson.held = Held::default();
                Ok(false)
            }
            Op::File(file) => {
                self.teacher.file = file;
                Ok(false)
            }
            Op::Take(tool) => {
                self.tools.take(tool);
                lesson.rings.push((lesson.pointer, self.now()));
                Ok(true)
            }
            Op::Check(check) => self.took(ctx, lesson, check),
            Op::Thread(seek) => self.seek(ctx, lesson, *seek),
            Op::Press(button) => {
                self.may_press(ctx, lesson)?;
                self.button(lesson, button, true);
                Ok(true)
            }
            Op::Release(button) => {
                self.button(lesson, button, false);
                lesson.let_go = Some((lesson.pointer, ctx.input(|input| input.time)));
                // (A click that ends here is over with it.)
                if matches!(lesson.ops.front(), Some(Op::Clicking(false))) {
                    lesson.ops.pop_front();
                    lesson.clicking = false;
                    if std::mem::take(&mut lesson.pausing) && !lesson.playing {
                        lesson.state = State::Paused;
                    }
                }
                Ok(true)
            }
            Op::Clicking(clicking) => {
                lesson.clicking = clicking;
                if !clicking && std::mem::take(&mut lesson.pausing) && !lesson.playing {
                    lesson.state = State::Paused;
                    return Ok(true);
                }
                Ok(false)
            }
            Op::Tap(key, modifiers) => {
                self.may_type(ctx, key == Key::Escape)?;
                self.tap(key, modifiers);
                Ok(true)
            }
            Op::SelectAll => {
                if ctx.memory(|memory| memory.focused().is_some()) {
                    self.tap(Key::A, Modifiers::COMMAND);
                    return Ok(true);
                }
                Ok(false)
            }
            Op::Text(text) => {
                self.may_type(ctx, false)?;
                self.send(Event::Text(text));
                Ok(true)
            }
            Op::Run(command, file) => {
                self.teacher.file = file;
                lesson.rings.push((lesson.pointer, self.now()));
                lesson.view_set |= sets_view(&command);
                self.run(command, ctx);
                Ok(true)
            }
            Op::Restore(then) => {
                // (As it was before the step under way; or, with none
                // under way, before the last one shown.)
                if lesson.befores.len() <= lesson.shown && lesson.shown > 0 && then == Then::Wait {
                    lesson.shown -= 1;
                }
                let to = match then {
                    Then::Begin => 0,
                    Then::At(to) => to,
                    _ => lesson.shown,
                };
                // (A step that goes on with a line begun in the step
                // before it can't be shown by itself: back to where its
                // part of the picture begins.)
                let to = super::drawing::part_begins(lesson, to);
                if let Some(before) = lesson.befores.get(to).cloned() {
                    self.restore(&before);
                }
                lesson.befores.truncate(to);
                lesson.shown = to;
                lesson.done_at = None;
                match then {
                    Then::Wait => lesson.state = State::Waiting,
                    Then::Begin | Then::At(_) => self.begin_step(lesson),
                    // Split, pressed in the middle of the step: put on,
                    // or off, now that what the step had done is taken
                    // back; and the step shown again on the side the
                    // lesson is on.
                    Then::Split => {
                        match self.teacher.split.is_some() {
                            true => self.split_off(lesson),
                            false => self.split_on(lesson),
                        }
                        self.begin_step(lesson);
                    }
                    Then::Stop => {
                        lesson.state = State::Stopped;
                        if let Some((told, _)) = lesson.failed.clone() {
                            let step = lesson.shown + 1;
                            let done = match lesson.shown {
                                0 => "None of the steps is done".to_string(),
                                1 => "Step 1 is done".to_string(),
                                shown => format!("Steps 1 to {shown} are done"),
                            };
                            let told = format!(
                                "{told} {done}, and what step {step} had done was taken back; the lesson waits there, \
                                 with whatever is open left open. Put the step right and call teach again with the steps \
                                 from step {step} on only (they go on from here, counted on), or tell the person in words."
                            );
                            // (Whoever waits is told; where nobody does,
                            // the panel's teacher is shown where it
                            // stopped in a turn of its own, or else the
                            // next call is told.)
                            let call = lesson.call.take();
                            let heard = call.is_some_and(|call| call.send(Err(told.clone())).is_ok());
                            if !heard {
                                self.look_back(lesson, Some((step, told.clone())));
                                self.teacher.untold = Some(told);
                            }
                        }
                    }
                }
                Ok(true)
            }
            Op::Go { to, dragging } => self.go(ctx, lesson, to, dragging, *passed),
            Op::Reach(aim, hops) => self.reach(ctx, lesson, aim, hops),
            Op::Clear(aims) => self.clear(ctx, lesson, aims),
            Op::Slide { by, left } => {
                let share = if left <= *passed { 1.0 } else { *passed / left };
                self.tabs[self.current].canvas.slide(by * share);
                if share < 1.0 {
                    lesson.ops.push_front(Op::Slide {
                        by: by * (1.0 - share),
                        left: left - *passed,
                    });
                }
                Ok(true)
            }
            Op::Scroll { to, since, turned } => {
                let room = match &to {
                    Aim::Control { panel: Some(panel), .. } => self.teacher.region(Region::PanelBody(*panel)),
                    _ => None,
                };
                // (What the last turn did isn't drawn yet: a frame more.)
                if let Some(turn) = turned.filter(|turn| !turn.seen) {
                    lesson.ops.push_front(Op::Scroll {
                        to,
                        since: since + *passed,
                        turned: Some(teacher::Turned { seen: true, ..turn }),
                    });
                    return Ok(true);
                }
                match (self.control_of(ctx, &to), room) {
                    (Some(Ok((node, ..))), Some(room)) if since < 7.5 => {
                        // How far it is from the middle of what its
                        // panel shows: there, or as near as the panel
                        // scrolls (the last turn moved nothing), the
                        // wheel is left.
                        let at = node.rect.center().y;
                        let off = room.center().y - at;
                        let stuck = turned.is_some_and(|turn| (turn.was - at).abs() < 0.25);
                        if off.abs() < 1.0 || stuck {
                            return Ok(false);
                        }
                        // So far and no farther, a notch at a time: each
                        // is taken whole by the window at its next
                        // frame, with nothing left to run on after.
                        let since = since + *passed;
                        let took = turned.map_or(*passed, |turn| since - turn.since);
                        let far = off.abs().min(teacher::WHEEL * took);
                        if far < 0.5 {
                            lesson.ops.push_front(Op::Scroll { to, since, turned });
                            return Ok(true);
                        }
                        self.send(Event::PointerMoved(lesson.pointer));
                        let mut left = far;
                        while left > 0.0 {
                            let notch = left.min(teacher::NOTCH);
                            left -= notch;
                            self.send(Event::MouseWheel {
                                unit: egui::MouseWheelUnit::Point,
                                delta: vec2(0.0, notch.copysign(off)),
                                phase: egui::TouchPhase::Move,
                                source: egui::MouseWheelSource::Unknown,
                                modifiers: Modifiers::NONE,
                            });
                        }
                        lesson.ops.push_front(Op::Scroll {
                            to,
                            since,
                            turned: Some(teacher::Turned {
                                was: at,
                                since,
                                seen: false,
                            }),
                        });
                        Ok(true)
                    }
                    _ => Ok(false),
                }
            }
            Op::Zoom { scale, since } => {
                let canvas = &mut self.tabs[self.current].canvas;
                let now = canvas.scale();
                let near = (now / scale - 1.0).abs() < 0.04;
                if near || since > 6.0 {
                    return Ok(false);
                }
                let by = (2.4 * *passed).exp();
                let next = if scale > now {
                    (now * by).min(scale)
                } else {
                    (now / by).max(scale)
                };
                canvas.scale_to(lesson.pointer, next);
                if (canvas.scale() - now).abs() < 1e-6 {
                    // (As far as the view goes.)
                    return Ok(false);
                }
                lesson.ops.push_front(Op::Zoom {
                    scale,
                    since: since + *passed,
                });
                Ok(true)
            }
        }
    }

    // --- whether what was done took ------------------------------------------------------

    /// The field that has the keys, as the window last said it.
    fn keyed(&self, ctx: &egui::Context) -> Option<Node> {
        let keys = ctx.memory(|memory| memory.focused())?.value();
        let wire = self.teacher.wire();
        wire.nodes.iter().find(|node| node.id == keys && node.field).cloned()
    }

    /// Looks at what a step has just done, before it's said to be shown:
    /// an error where it didn't take, which stops the lesson there as a
    /// control that isn't found does. True: the frame is over (it's
    /// looked at again at the next).
    fn took(&mut self, ctx: &egui::Context, lesson: &mut Lesson, check: Check) -> Result<bool, String> {
        let document = &self.tabs[self.current].document;
        let objects_now = document.design.objects.len();
        let named = |id: &broidy_engine::model::ObjectId| {
            (document.design.object(*id)).map_or("an object".to_string(), |object| format!("\"{}\"", object.name))
        };
        match check {
            Check::InHand(tool) => match self.tools.in_hand() == tool {
                true => Ok(false),
                false => Err(format!(
                    "The {} tool wasn't taken: its button didn't answer the press.",
                    tool.name()
                )),
            },
            Check::Threaded(thread) => match !self.tools.choosing_thread() && self.tools.thread() == thread.color {
                true => Ok(false),
                false => Err(format!(
                    "The thread {} wasn't taken: the click on it among the threads didn't answer.",
                    thread.title()
                )),
            },
            Check::Typed(text) => {
                if ctx.memory(|memory| memory.focused()).is_none() {
                    return Err(format!(
                        "No field has the keys, so \"{text}\" was typed nowhere: nothing took it. Click the field in the \
                         action before ({{\"click\": {{\"label\": its name, \"kind\": \"field\"}}}}, with `panel` where \
                         more than one goes by that name), then type."
                    ));
                }
                // (What has the keys and isn't a field the window tells
                // of, the words being typed on the cloth for one, can't
                // be read: it's left at that.)
                let Some(field) = self.keyed(ctx) else {
                    return Ok(false);
                };
                let (holds, typed) = (bare(&field.value), bare(&text));
                if holds.contains(&typed) || (!holds.is_empty() && typed.contains(&holds)) {
                    return Ok(false);
                }
                let which = match field.name.is_empty() {
                    true => "The field".to_string(),
                    false => format!("\"{}\"", field.name),
                };
                Err(format!(
                    "{which} holds \"{}\" after \"{text}\" was typed into it: it didn't take what was typed. Type what \
                     the field takes (a number alone where it's a measure), or tell the person in words.",
                    field.value
                ))
            }
            Check::Entered {
                field,
                held,
                typed,
                changes,
                frames,
            } => {
                if frames > 0 {
                    lesson.ops.push_front(Op::Check(Check::Entered {
                        field,
                        held,
                        typed,
                        changes,
                        frames: frames - 1,
                    }));
                    return Ok(true);
                }
                let wire = self.teacher.wire();
                let back = (wire.nodes.iter()).find(|node| node.id == field && node.value == held);
                match back.filter(|_| document.changes() == changes) {
                    None => Ok(false),
                    Some(node) => Err(format!(
                        "\"{}\" went back to \"{held}\" once Enter was pressed, and the design is as it was: \"{typed}\" \
                         wasn't taken as its value. Type what the field takes (a number alone where it's a measure, within \
                         what it goes from and to), or tell the person in words.",
                        node.name
                    )),
                }
            }
            Check::Drew { tool, objects, changes } => {
                // (The Blob Brush adds to what's there as well as making
                // something new: the design is another, at least.)
                let drew = match tool {
                    Tool::BlobBrush => document.changes() != changes,
                    _ => objects_now > objects,
                };
                match drew {
                    true => Ok(false),
                    false => Err(format!(
                        "The drag with the {} tool drew nothing: nothing new is in the design. Drag from one clear place \
                         of the cloth to another some millimetres from it.",
                        tool.name()
                    )),
                }
            }
            Check::Placed { tool, objects } => {
                match self.tabs[self.current].canvas.placing_points() > 0 || objects_now > objects {
                    true => Ok(false),
                    false => Err(format!(
                        "The line being placed with the {} tool ended with nothing drawn: it had too few points to be \
                         one. A point clicked twice at once (`double`) and Enter both end it; place two points or more \
                         first, a click each, and click a point just placed once more only to make a corner there.",
                        tool.name()
                    )),
                }
            }
            Check::Bordered { objects } => match objects_now > objects {
                true => Ok(false),
                false => Err(
                    "The click with the Border tool made no border: nothing new is in the design. Click on \
                              the object itself ({\"click\": {\"object\": its name}}), not beside it; one that has its \
                              border already isn't given another."
                        .to_string(),
                ),
            },
            Check::Picked(id) => {
                let picked = document.selection();
                if picked.contains(&id) {
                    return Ok(false);
                }
                let instead = match picked {
                    [] => "nothing is picked".to_string(),
                    [other] => format!("it picked {}, which is what's there to click", named(other)),
                    others => format!("{} other objects are picked", others.len()),
                };
                Err(format!(
                    "The click didn't pick {}: {instead}. Leave `at` out for a spot of it that picks it, or click its \
                     row in the Layers panel ({{\"click\": {{\"layer\": its name}}}}).",
                    named(&id)
                ))
            }
            Check::Tile(aim) => {
                let stitches = self.teacher.region(Region::Panel(Panel::Stitch));
                let pressed = self.control_of(ctx, &aim).and_then(Result::ok);
                lesson.tile = pressed.and_then(|(node, ..)| {
                    if node.on != Some(false) || !stitches?.contains(node.rect.center()) {
                        return None;
                    }
                    (crate::stitch::kinds_shown(document).into_iter())
                        .find(|(_, name, _)| *name == node.name)
                        .map(|(kind, name, _)| (kind, name))
                });
                Ok(false)
            }
            Check::Sewn => {
                let Some((kind, name)) = lesson.tile.take() else {
                    return Ok(false);
                };
                let shown = crate::stitch::kinds_shown(document);
                if shown.iter().any(|(other, _, lit)| *other == kind && *lit) {
                    return Ok(false);
                }
                let now = match document.selection_kind() {
                    Some(now) => format!("it's sewn as \"{}\" still", words().kind_name(now)),
                    None => "not all of it is".to_string(),
                };
                Err(format!(
                    "What's picked isn't sewn as \"{name}\" after the click on that stitch: {now}. It can't be given \
                     that stitch as it is (a line that encloses nothing has nothing to fill, for one), or some of \
                     what's picked can't. Pick what can be sewn so, or choose another stitch."
                ))
            }
        }
    }

    // --- what an action is made of ------------------------------------------------------

    fn aim_of(place: &Place) -> Aim {
        match place {
            Place::Control { label, panel, kind, at } => Aim::Control {
                name: label.clone(),
                panel: *panel,
                kind: *kind,
                offered: false,
                region: None,
                at: *at,
            },
            Place::Object { which, at } => Aim::Object {
                which: which.clone(),
                at: *at,
            },
            Place::Mm(x, y) => Aim::Mm(*x, *y),
            Place::Layer(name) => Aim::Control {
                name: name.clone(),
                panel: Some(Panel::Layers),
                kind: None,
                offered: false,
                region: None,
                at: None,
            },
        }
    }

    fn on_cloth(aim: &Aim) -> bool {
        matches!(aim, Aim::Mm(..) | Aim::Object { .. })
    }

    /// The window's own menus are there to press.
    fn menus_drawn(&self) -> bool {
        self.teacher.region(Region::Menus).is_some()
    }

    fn menu_ops(&self, path: &[String], note: Option<String>, file: Option<std::path::PathBuf>) -> Vec<Op> {
        let mut ops = Vec::new();
        let row = |name: &String, offered: bool| Aim::Control {
            name: name.clone(),
            panel: None,
            kind: None,
            offered,
            region: (!offered).then_some(Region::Menus),
            at: None,
        };
        for (level, name) in path.iter().enumerate() {
            let last = level + 1 == path.len();
            if level > 1 {
                // (Straight across into the menu beside, then to its row.)
                ops.push(Op::Go {
                    to: Aim::Across(name.clone()),
                    dragging: true,
                });
            }
            ops.push(Op::Go {
                to: row(name, level > 0),
                dragging: false,
            });
            if last && level > 0 {
                if let Some(title) = &note {
                    ops.push(Op::Note {
                        title: Some(title.clone()),
                        text: String::new(),
                    });
                }
                ops.push(Op::Wait(0.55 - 0.22));
                ops.push(Op::File(file.clone()));
            }
            ops.extend(click(PointerButton::Primary));
            ops.push(Op::Wait(if level == 0 { 0.35 } else { 0.3 }));
            if last && note.is_some() {
                ops.push(Op::Unnote);
            }
        }
        ops
    }

    /// What an action is made of, as the window is now.
    fn plan(&mut self, ctx: &egui::Context, lesson: &mut Lesson, action: &Action) -> Result<Vec<Op>, String> {
        let said = words();
        let primary = PointerButton::Primary;
        let mut ops = Vec::new();
        match &action.does {
            Does::Tool(tool) => {
                let tool = *tool;
                let button = |name: &str| Aim::Control {
                    name: name.to_string(),
                    panel: None,
                    kind: None,
                    offered: false,
                    region: Some(Region::Tools),
                    at: None,
                };
                let nodes = self.teacher.wire().nodes.clone();
                let bar = self.teacher.region(Region::Tools);
                let there = |name: &str| {
                    bar.is_some_and(|bar| {
                        (nodes.iter()).any(|node| {
                            bar.contains(node.rect.center()) && teacher::goes_by(&node.name, name) == Some(true)
                        })
                    })
                };
                let place = PLACES.iter().position(|place| place.contains(&tool));
                let front = place.map(|place| self.tools.shown()[place]);
                let behind = place.is_some_and(|place| self.tools.buttons(place).contains(&tool));
                let offered = |name: &str| Aim::Control {
                    name: name.to_string(),
                    panel: None,
                    kind: None,
                    offered: true,
                    region: None,
                    at: None,
                };
                // A generator is in Smart Objects' list: its button's
                // where there is one, and behind Shapes' where not.
                let smart = said.eye.smart_objects;
                let listed = self.control(ctx, tool.name(), None, None, true, None).is_ok();
                let shapes = front.filter(|front| !GENERATORS.contains(front) && there(front.name()));
                if GENERATORS.contains(&tool) && (listed || there(smart) || shapes.is_some()) {
                    if listed {
                        // (Its list is open already.)
                    } else if there(smart) {
                        ops.push(Op::Go {
                            to: button(smart),
                            dragging: false,
                        });
                        ops.extend(click(primary));
                        ops.push(Op::Wait(0.3));
                    } else if let Some(front) = shapes {
                        ops.push(Op::Go {
                            to: button(front.name()),
                            dragging: false,
                        });
                        ops.extend(click(PointerButton::Secondary));
                        ops.push(Op::Wait(0.3));
                        ops.push(Op::Go {
                            to: offered(smart),
                            dragging: false,
                        });
                        ops.extend(click(primary));
                        ops.push(Op::Wait(0.3));
                    }
                    ops.push(Op::Go {
                        to: offered(tool.name()),
                        dragging: false,
                    });
                    ops.extend(click(primary));
                } else if there(tool.name()) {
                    ops.push(Op::Go {
                        to: button(tool.name()),
                        dragging: false,
                    });
                    ops.extend(click(primary));
                } else if let Some(front) = front.filter(|front| behind && there(front.name())) {
                    // Behind another's button: that one pressed with the
                    // other button offers it.
                    ops.push(Op::Go {
                        to: button(front.name()),
                        dragging: false,
                    });
                    ops.extend(click(PointerButton::Secondary));
                    ops.push(Op::Wait(0.3));
                    ops.push(Op::Go {
                        to: offered(tool.name()),
                        dragging: false,
                    });
                    ops.extend(click(primary));
                } else {
                    // No button of its own to press now (the tools'
                    // bar isn't drawn): taken as its key takes it,
                    // which the note says.
                    if let Some(front) = front.filter(|front| there(front.name())) {
                        ops.push(Op::Go {
                            to: button(front.name()),
                            dragging: false,
                        });
                    }
                    ops.push(Op::Note {
                        title: Some(tool.name().to_string()),
                        text: said.teach.by_key.replacen("{}", tool.key().name(), 1),
                    });
                    ops.push(Op::Wait(0.9));
                    ops.push(Op::Take(tool));
                }
                ops.push(Op::Wait(0.1));
                ops.push(Op::Check(Check::InHand(tool)));
            }
            Does::Menu { path, command, file } => {
                let keys = command.as_ref().and_then(|command| keys_of(command, &menus_in(said)));
                let title = match keys {
                    Some(keys) => format!("{}   {keys}", path.join(" › ")),
                    None => path.join(" › "),
                };
                if self.menus_drawn() {
                    let note = command.as_ref().map(|_| title);
                    ops = self.menu_ops(path, note, file.clone());
                } else if let Some(command) = command {
                    // (Where the menus are the system's and the window
                    // hasn't drawn its own yet: said, and run.)
                    ops.push(Op::Note {
                        title: Some(title),
                        text: String::new(),
                    });
                    ops.push(Op::Wait(1.1));
                    ops.push(Op::Run(command.clone(), file.clone()));
                    ops.push(Op::Unnote);
                }
                lesson.view_set |= command.as_ref().is_some_and(sets_view);
            }
            Does::Panel(panel) => {
                ops.push(Op::Reach(Aim::PanelHead(*panel), 0));
                ops.push(Op::Go {
                    to: Aim::PanelHead(*panel),
                    dragging: false,
                });
                ops.push(Op::Wait(0.6));
            }
            Does::Click {
                at,
                double,
                right,
                file,
            } => {
                let aim = Self::aim_of(at);
                let button = if *right { PointerButton::Secondary } else { primary };
                ops.push(Op::Hold(action.held));
                if file.is_some() {
                    ops.push(Op::File(file.clone()));
                }
                ops.push(Op::Reach(aim.clone(), 0));
                ops.push(Op::Go {
                    to: aim.clone(),
                    dragging: false,
                });
                // What the click is looked at for, once it's made: only
                // what a plain click with the tool in hand always does.
                let tool = self.tools.in_hand();
                let design = &self.tabs[self.current].document.design;
                let objects = design.objects.len();
                let plain = !*right && !*double && action.held == lesson::Held::default();
                let cloth = Self::on_cloth(&aim);
                let after = match at {
                    _ if cloth && !*right && tool.places_points() => Some(Check::Placed { tool, objects }),
                    _ if cloth && plain && tool == Tool::Border => Some(Check::Bordered { objects }),
                    Place::Object { which, .. } if plain && tool.picks() => {
                        self.object(which).map(|object| Check::Picked(object.id))
                    }
                    Place::Layer(name) if plain => {
                        let mut called = design.objects.iter().filter(|object| object.name == *name);
                        match (called.next(), called.next()) {
                            (Some(object), None) => Some(Check::Picked(object.id)),
                            _ => None,
                        }
                    }
                    Place::Control { .. } if plain => {
                        ops.push(Op::Check(Check::Tile(aim)));
                        Some(Check::Sewn)
                    }
                    _ => None,
                };
                if *double {
                    ops.extend([Op::Wait(0.22), Op::Clicking(true)]);
                    for _ in 0..2 {
                        ops.extend([Op::Press(button), Op::Wait(0.06), Op::Release(button), Op::Wait(0.06)]);
                    }
                    ops.push(Op::Clicking(false));
                } else {
                    ops.extend(click(button));
                }
                ops.push(Op::LetGo);
                ops.extend(after.map(Op::Check));
            }
            Does::Point(at) => {
                let aim = Self::aim_of(at);
                ops.push(Op::Reach(aim.clone(), 0));
                ops.push(Op::Go {
                    to: aim,
                    dragging: false,
                });
                ops.push(Op::Wait(0.6));
            }
            Does::Drag { from, via, to } => {
                let aims: Vec<Aim> = (std::iter::once(from).chain(via).chain(std::iter::once(to)))
                    .map(Self::aim_of)
                    .collect();
                ops.push(Op::Hold(action.held));
                // (Every place of it in view before the button goes
                // down: the view can't change while it's held.)
                let cloth: Vec<Aim> = aims.iter().filter(|aim| Self::on_cloth(aim)).cloned().collect();
                if cloth.is_empty() {
                    ops.push(Op::Reach(aims[0].clone(), 0));
                } else {
                    ops.push(Op::Clear(cloth));
                }
                ops.push(Op::Go {
                    to: aims[0].clone(),
                    dragging: false,
                });
                ops.extend([Op::Wait(0.22), Op::Press(primary), Op::Wait(0.25)]);
                for aim in &aims[1..] {
                    ops.push(Op::Go {
                        to: aim.clone(),
                        dragging: true,
                    });
                }
                ops.extend([Op::Wait(0.3), Op::Release(primary), Op::LetGo]);
                // Pressed on the cloth with a tool that draws: something
                // is drawn once it's let go.
                let tool = self.tools.in_hand();
                let document = &self.tabs[self.current].document;
                let objects = document.design.objects.len();
                let draws = tool.shapes()
                    || GENERATORS.contains(&tool)
                    || matches!(
                        tool,
                        Tool::Run | Tool::Line | Tool::Satin | Tool::Fill | Tool::Brush | Tool::BlobBrush
                    );
                let after = match Self::on_cloth(&aims[0]) {
                    true if tool.places_points() => Some(Check::Placed { tool, objects }),
                    true if draws => Some(Check::Drew {
                        tool,
                        objects,
                        changes: document.changes(),
                    }),
                    _ => None,
                };
                ops.extend(after.map(Op::Check));
            }
            Does::Type { text, enter } => {
                ops.push(Op::SelectAll);
                let beat = 0.085 + 0.05 * ((text.len() * 37 % 100) as f32 / 100.0);
                for letter in text.chars() {
                    ops.push(Op::Text(letter.to_string()));
                    ops.push(Op::Wait(beat));
                }
                ops.push(Op::Check(Check::Typed(text.clone())));
                if *enter {
                    ops.push(Op::Wait(0.25));
                    // (Words typed onto the cloth are entered by the
                    // keys that sew them: Enter alone starts a line of
                    // them there.)
                    let on_cloth = self.tabs[self.current].canvas.work.is_typing();
                    let held = match on_cloth {
                        true => Modifiers::COMMAND,
                        false => Modifiers::NONE,
                    };
                    ops.push(Op::Tap(Key::Enter, held));
                    // A field that held something else, which what's
                    // typed isn't a part of, nor it of what's typed: it
                    // going back to that says the typing wasn't taken.
                    let field = self.keyed(ctx).filter(|field| {
                        let (held, typed) = (bare(&field.value), bare(text));
                        !held.is_empty() && !held.contains(&typed) && !typed.contains(&held)
                    });
                    if let Some(field) = field {
                        ops.push(Op::Check(Check::Entered {
                            field: field.id,
                            held: field.value,
                            typed: text.clone(),
                            changes: self.tabs[self.current].document.changes(),
                            frames: 2,
                        }));
                    }
                }
            }
            Does::Key { key } => {
                ops.push(Op::Wait(0.3));
                ops.push(Op::Tap(*key, action.held.modifiers()));
                // Enter ends a line that's being placed point by point.
                let tool = self.tools.in_hand();
                let canvas = &self.tabs[self.current].canvas;
                if *key == Key::Enter && tool.places_points() && canvas.placing_points() > 0 {
                    ops.push(Op::Check(Check::Placed {
                        tool,
                        objects: self.tabs[self.current].document.design.objects.len(),
                    }));
                }
            }
            Does::Shortcut { command, keys, file } => {
                let named = name_of(command, &menus_in(said)).unwrap_or_default();
                ops.push(Op::Note {
                    title: Some(keys.clone()),
                    text: named,
                });
                ops.push(Op::Wait(0.9));
                ops.push(Op::Run(command.clone(), file.clone()));
                ops.push(Op::Unnote);
            }
            Does::Zoom(to) => {
                let view = self.tabs[self.current].canvas.view;
                let side = view.width().min(view.height());
                let (aim, scale) = match to {
                    ZoomTo::Spot { mm, across } => (Aim::Mm(mm.0, mm.1), side / *across as f32),
                    ZoomTo::Object(which) => {
                        let design = &self.tabs[self.current].document.design;
                        lesson::object_named(design, which)?;
                        let bounds = self.object(which).map(|object| object.bounds());
                        let larger = bounds.map_or(10.0, |bounds| bounds.width().max(bounds.height()).max(0.5));
                        (
                            Aim::Object {
                                which: which.clone(),
                                at: Some((0.5, 0.5)),
                            },
                            0.5 * side / larger as f32,
                        )
                    }
                };
                ops.push(Op::Clear(vec![aim.clone()]));
                ops.push(Op::Go {
                    to: aim,
                    dragging: false,
                });
                ops.push(Op::Note {
                    title: None,
                    text: said.teach.zoom_note.to_string(),
                });
                ops.push(Op::Wait(0.3));
                ops.push(Op::Zoom { scale, since: 0.0 });
                ops.push(Op::Wait(0.4));
                lesson.view_set = true;
            }
            Does::Thread(asked) => {
                // Which thread that is, in the chart the person has
                // now: found as the step comes.
                let listed = self.threads_listed();
                let Some(thread) = crate::threads::meant(asked, &listed).cloned() else {
                    let chart = crate::threads::chart_title(self.settings.thread_chart());
                    let own: Vec<String> = crate::threads::basic().iter().map(|thread| thread.title()).collect();
                    return Err(format!(
                        "No thread of the chart in use ({chart}) goes by \"{asked}\". Say its color instead, as \
                         {{\"thread\": \"#1f7a2e\"}}: the thread of that chart nearest it is taken. Or one of {}; or a \
                         thread's number or name as that chart has it.",
                        own.join(", ")
                    ));
                };
                ops.push(Op::Thread(Box::new(Seek {
                    thread,
                    tip: action.tip.clone(),
                    opened: 0,
                    searched: false,
                    turns: 0,
                    missed: 0,
                    seen: None,
                })));
            }
        }
        Ok(ops)
    }

    /// The threads the person chooses from now, as their list has them:
    /// the app's own colors with the person's before them, a maker's
    /// chart, or a color table of theirs.
    fn threads_listed(&self) -> Vec<crate::threads::Thread> {
        let chart = self.settings.thread_chart();
        if chart == crate::threads::BASIC {
            return (self.settings.own_threads.iter())
                .chain(crate::threads::basic())
                .cloned()
                .collect();
        }
        match self.settings.own_chart(chart) {
            Some(own) => own.threads.to_vec(),
            None => crate::threads::threads_of(chart).to_vec(),
        }
    }

    /// A thread chosen among the threads, as a hand does it, one thing
    /// at a time: the threads opened from their button under the tools;
    /// the thread clicked where it's in sight; where it isn't, a maker's
    /// chart searched for its number, and the list wheeled toward it.
    fn seek(&mut self, ctx: &egui::Context, lesson: &mut Lesson, mut seek: Seek) -> Result<bool, String> {
        let said = words();
        let primary = PointerButton::Primary;
        let title = seek.thread.title();
        let again = |lesson: &mut Lesson, mut ops: Vec<Op>, seek: Seek| {
            ops.push(Op::Thread(Box::new(seek)));
            for op in ops.into_iter().rev() {
                lesson.ops.push_front(op);
            }
        };
        if !self.tools.choosing_thread() {
            if seek.opened >= 3 {
                return Err(format!(
                    "The threads didn't open from \"{}\", their button under the tools.",
                    said.thread_color
                ));
            }
            let button = Aim::Control {
                name: said.thread_color.to_string(),
                panel: None,
                kind: None,
                offered: false,
                region: Some(Region::Tools),
                at: None,
            };
            let mut ops = Vec::new();
            if matches!(self.control_of(ctx, &button), Some(Ok(_))) {
                ops.push(Op::Go {
                    to: button,
                    dragging: false,
                });
                ops.extend(click(primary));
            } else {
                // (The tools' bar isn't drawn: opened as the menu over
                // the cloth opens them.)
                self.tools.choose_thread(&mut self.settings);
            }
            ops.push(Op::Wait(0.35));
            let seek = Seek {
                opened: seek.opened + 1,
                missed: 0,
                seen: None,
                ..seek
            };
            again(lesson, ops, seek);
            return Ok(false);
        }
        let target = Aim::Control {
            name: title.clone(),
            panel: None,
            kind: Some(Kind::Button),
            offered: true,
            region: None,
            at: None,
        };
        let found = self.control_of(ctx, &target).and_then(Result::ok);
        if let Some((node, false, false)) = &found {
            // In sight: gone to once it's still, and clicked.
            let at = node.rect.center();
            if seek.seen.is_some_and(|seen| seen.distance(at) < 0.5) {
                let mut ops = vec![
                    Op::Go {
                        to: target,
                        dragging: false,
                    },
                    Op::Note {
                        title: Some(title),
                        text: seek.tip.clone().unwrap_or_default(),
                    },
                    Op::Wait(0.5),
                ];
                ops.extend(click(primary));
                ops.extend([Op::Wait(0.3), Op::Check(Check::Threaded(seek.thread))]);
                for op in ops.into_iter().rev() {
                    lesson.ops.push_front(op);
                }
                return Ok(false);
            }
            (seek.seen, seek.missed) = (Some(at), 0);
            again(lesson, Vec::new(), seek);
            return Ok(true);
        }
        seek.seen = None;
        // (For a drawing or two the threads are still being laid out.)
        if seek.missed < 3 {
            seek.missed += 1;
            again(lesson, Vec::new(), seek);
            return Ok(true);
        }
        let lost = || {
            format!(
                "The thread {title} couldn't be brought into sight among the threads. Say it by its color \
                 ({{\"thread\": \"#1f7a2e\"}}), or tell the person in words."
            )
        };
        // A maker's chart is searched: the thread's number typed in
        // its field, or its name where it has no number.
        let sought = match seek.thread.code.is_empty() {
            true => seek.thread.name.clone(),
            false => seek.thread.code.clone(),
        };
        if !seek.searched && !sought.is_empty() && self.teacher.region(Region::ThreadSearch).is_some() {
            let mut ops = vec![Op::Go {
                to: Aim::Middle(Region::ThreadSearch),
                dragging: false,
            }];
            ops.extend(click(primary));
            ops.extend([Op::Wait(0.25), Op::SelectAll]);
            for letter in sought.chars() {
                ops.extend([Op::Text(letter.to_string()), Op::Wait(0.11)]);
            }
            ops.push(Op::Wait(0.4));
            let seek = Seek {
                searched: true,
                missed: 0,
                ..seek
            };
            again(lesson, ops, seek);
            return Ok(false);
        }
        // The list wheeled toward it, with the pointer over the list:
        // by as much as it's away, where that's known, and never more
        // than most of what the list shows at a time.
        let Some(list) = self.teacher.region(Region::Threads) else {
            return Err(lost());
        };
        if seek.turns >= 400 {
            return Err(lost());
        }
        if !list.shrink(2.0).contains(lesson.pointer) {
            let over = Op::Go {
                to: Aim::Middle(Region::Threads),
                dragging: false,
            };
            again(lesson, vec![over], seek);
            return Ok(false);
        }
        let by = match &found {
            // (Drawn, at the list's edge: a row's worth.)
            Some((node, ..)) => (list.center().y - node.rect.center().y).clamp(-60.0, 60.0),
            // Further down the chart than what's in sight, or further
            // up: by the rows between.
            None => {
                let listed = self.threads_listed();
                let place = |name: &str| listed.iter().position(|thread| thread.title() == name);
                let nodes = self.teacher.wire().nodes.clone();
                let in_sight: Vec<(usize, f32)> = (nodes.iter())
                    .filter(|node| list.contains(node.rect.center()))
                    .filter_map(|node| Some((place(&node.name)?, node.rect.center().y)))
                    .collect();
                let first = in_sight.iter().min_by_key(|(place, _)| *place);
                let last = in_sight.iter().max_by_key(|(place, _)| *place);
                let (Some(at), Some((first, top)), Some((last, bottom))) = (place(&title), first, last) else {
                    return Err(lost());
                };
                // (Four across, as the list has them.)
                let rows = |from: usize, to: usize| (to / 4) as f32 - (from / 4) as f32;
                let pitch = match rows(*first, *last) {
                    between if between >= 1.0 => (bottom - top) / between,
                    _ => 60.0,
                };
                let most = 0.8 * list.height();
                if at > *last {
                    -(rows(*last, at) * pitch).clamp(40.0, most)
                } else {
                    (rows(at, *first) * pitch).clamp(40.0, most)
                }
            }
        };
        self.send(Event::PointerMoved(lesson.pointer));
        self.send(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, by),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        });
        // (And a few drawings for the list to come to rest.)
        (seek.turns, seek.missed) = (seek.turns + 1, 0);
        again(lesson, Vec::new(), seek);
        Ok(true)
    }

    fn object(&self, which: &Which) -> Option<&broidy_engine::model::Object> {
        let objects = &self.tabs[self.current].document.design.objects;
        match which {
            Which::Name(name) => objects.iter().find(|object| object.name == *name),
            Which::Index(index) => objects.get(*index),
        }
    }

    // --- finding what a step means ---------------------------------------------------------

    /// The control an aim is at, as [`App::control`] finds it. None:
    /// the aim isn't at a control.
    fn control_of(&self, ctx: &egui::Context, aim: &Aim) -> Option<Result<(Node, bool, bool), Missing>> {
        let Aim::Control {
            name,
            panel,
            kind,
            offered,
            region,
            ..
        } = aim
        else {
            return None;
        };
        Some(self.control(ctx, name, *kind, *region, *offered, *panel))
    }

    /// Whether something is over a place of the cloth: a bar, a panel
    /// that floats, a window.
    fn cloth_covered(&self, ctx: &egui::Context, at: Pos2) -> bool {
        let bar = self.teacher.wire().bar;
        bar.is_some_and(|bar| bar.expand(6.0).contains(at))
            || ctx
                .layer_id_at(at)
                .is_some_and(|layer| layer.order != egui::Order::Background)
    }

    /// Where an aim is on the screen now, with what's outlined there.
    /// None: it isn't there (yet).
    fn aim(&self, ctx: &egui::Context, lesson: &Lesson, aim: &Aim) -> Result<Option<(Pos2, Option<Rect>)>, String> {
        let tab = &self.tabs[self.current];
        let view = tab.canvas.view;
        match aim {
            Aim::Mm(x, y) => Ok(Some((tab.canvas.on_screen(vec2(*x as f32, *y as f32)), None))),
            Aim::PanelHead(panel) => Ok((self.teacher.region(Region::Panel(*panel)))
                .map(|room| (room.left_top() + vec2((room.width() / 2.0).min(90.0), 16.0), None))),
            Aim::PanelMiddle(panel) => {
                Ok((self.teacher.region(Region::PanelBody(*panel))).map(|room| (room.center(), None)))
            }
            Aim::Middle(region) => Ok(self.teacher.region(*region).map(|room| (room.center(), None))),
            Aim::Across(name) => {
                let found = self.control(ctx, name, None, None, true, None);
                Ok(found
                    .ok()
                    .map(|(node, ..)| (egui::pos2(node.rect.left() + 14.0, lesson.pointer.y), None)))
            }
            Aim::Object { which, at } => {
                lesson::object_named(&tab.document.design, which)?;
                let Some(object) = self.object(which) else {
                    return Ok(None);
                };
                let bounds = object.bounds();
                if bounds.is_empty() {
                    return Ok(None);
                }
                let spot = |across: f64, down: f64| {
                    pt(
                        bounds.min.x + bounds.width() * across,
                        bounds.min.y + bounds.height() * down,
                    )
                };
                let screen = |at: broidy_engine::geom::Point| tab.canvas.on_screen(vec2(at.x as f32, at.y as f32));
                if let Some((across, down)) = at {
                    return Ok(Some((screen(spot(*across, *down)), None)));
                }
                // A spot where a click takes it and no other: its
                // middle, then outward over a grid of nine by nine.
                // (As near as a click takes an object for the one under
                // it: the cloth's own reach, where this once looked half
                // as far and chose spots whose click took a neighbour.)
                let reach = tab.canvas.pick_reach();
                let mut shares: Vec<(f64, f64)> = (0..9)
                    .flat_map(|row| (0..9).map(move |column| ((column as f64 + 0.5) / 9.0, (row as f64 + 0.5) / 9.0)))
                    .collect();
                let off = |share: &(f64, f64)| (share.0 - 0.5).hypot(share.1 - 0.5);
                shares.sort_by(|a, b| off(a).total_cmp(&off(b)));
                let id = object.id;
                let found = shares.into_iter().map(|(across, down)| spot(across, down)).find(|at| {
                    let on = screen(*at);
                    tab.document.object_at(*at, reach) == Some(id)
                        && view.shrink(4.0).contains(on)
                        && !self.cloth_covered(ctx, on)
                });
                Ok(found.map(|at| (screen(at), None)))
            }
            Aim::Control { at, .. } => match self.control_of(ctx, aim) {
                Some(Ok((node, covered, clipped))) => {
                    if covered && !clipped && ctx.memory(|memory| memory.top_modal_layer().is_some()) {
                        return Err(window_open());
                    }
                    // (A point of it that's asked for, a hair inside
                    // its edges; along a slider, of its rail, which is
                    // what its knob goes along: so far along it is that
                    // share of what the slider can be set to.)
                    let spot = match at {
                        Some((across, down)) => {
                            let inside = match node.kind {
                                Some(Kind::Slider) => node.rect.shrink2(vec2(crate::widgets::SLIDER_KNOB, 0.5)),
                                _ => node.rect.shrink(0.5),
                            };
                            inside.lerp_inside(egui::vec2(*across as f32, *down as f32))
                        }
                        None => node.rect.center(),
                    };
                    Ok((!covered && !clipped).then_some((spot, Some(node.rect))))
                }
                _ => Ok(None),
            },
        }
    }

    /// A control among those last drawn, whether something is over it,
    /// and whether it's out of sight where it is (scrolled away in its
    /// panel).
    fn control(
        &self,
        ctx: &egui::Context,
        name: &str,
        kind: Option<Kind>,
        region: Option<Region>,
        offered: bool,
        panel: Option<Panel>,
    ) -> Result<(Node, bool, bool), Missing> {
        // (A part of the window that isn't drawn has nothing in it.)
        let room = match region {
            Some(region) => Some(self.teacher.region(region).ok_or_else(Missing::default)?),
            None => None,
        };
        let owner = match panel {
            Some(panel) => Some(self.teacher.owner(Region::Panel(panel)).ok_or_else(Missing::default)?),
            None => None,
        };
        // A menu's row is called by its name and its keys.
        let mut also = Vec::new();
        let mut rows: Vec<&MenuRow> = Vec::new();
        let menus = menus_in(words());
        rows.extend(&menus);
        while let Some(row) = rows.pop() {
            rows.extend(&row.rows);
            if let Some(keys) = row.keys.filter(|_| lesson::plain(&row.name) == lesson::plain(name)) {
                also.push(format!("{} {}", row.name, ctx.format_shortcut(&keys)));
            }
        }
        let nodes = self.teacher.wire().nodes.clone();
        let layers: std::collections::HashMap<u64, egui::LayerId> = ctx.memory(|memory| {
            (memory.areas().visible_layer_ids().into_iter())
                .map(|layer| (layer.id.value(), layer))
                .collect()
        });
        let own = |node: &Node| node.within.iter().find_map(|id| layers.get(id).copied());
        let under = |node: &Node| match (ctx.layer_id_at(node.rect.center()), own(node)) {
            (None, _) => false,
            (Some(over), None) => over.order != egui::Order::Background,
            (Some(over), Some(own)) => over != own,
        };
        let clipped = |node: &Node| self.teacher.clipped(node);
        let covered = |node: &Node| under(node) || clipped(node);
        let popup = |node: &Node| own(node).is_some_and(|layer| layer.order == egui::Order::Foreground);
        // (Never the lesson's own bar, nor anything of the Agent panel.)
        let mut outside = vec![teacher::bar_id().value()];
        outside.extend(self.teacher.owner(Region::Panel(Panel::Assistant)));
        let sought = Sought {
            name,
            kind,
            also: &also,
            within: room,
            owner,
            outside: &outside,
        };
        let offered_only: Vec<Node>;
        let among = if offered {
            offered_only = nodes.iter().filter(|node| popup(node)).cloned().collect();
            &offered_only
        } else {
            &nodes
        };
        teacher::find(among, &sought, &covered, &popup).map(|node| (node.clone(), under(node), clipped(node)))
    }

    /// Why a control wasn't found, as the agent is told.
    fn not_found(&mut self, ctx: &egui::Context, aim: &Aim) -> String {
        let Aim::Control {
            name,
            panel,
            kind,
            offered,
            ..
        } = aim
        else {
            return match aim {
                Aim::Object { which, .. } => {
                    let named = match which {
                        Which::Name(name) => format!("\"{name}\""),
                        Which::Index(index) => format!("at {index}"),
                    };
                    format!(
                        "No spot of the object {named} could be clicked on the cloth: it's under others, locked, hidden \
                         or out of sight. Click its row in the Layers panel instead ({{\"layer\": its name}}), or zoom to it first."
                    )
                }
                Aim::PanelHead(panel) => format!("The {} panel couldn't be brought into view.", panel.title()),
                _ => "That place isn't on the screen.".to_string(),
            };
        };
        let within = match panel {
            Some(panel) => format!(" in the {} panel", panel.title()),
            None if *offered => " in the menu or list that's open".to_string(),
            None => String::new(),
        };
        let missing = match self.control_of(ctx, aim).unwrap_or_else(|| Err(Missing::default())) {
            Ok((.., true)) => {
                return format!(
                    "\"{name}\" is there{within}, but out of sight where it is, and scrolling didn't bring it into \
                     view: the panel is too short for it now. Fold another panel in a step first ({{\"click\": \
                     \"Collapse ...\"}} with that panel's title), or tell the person in words."
                );
            }
            Ok(_) => {
                return format!(
                    "\"{name}\" is there{within}, but something that's open is over it. Close that in a step first \
                     (its own button, or {{\"key\": \"Escape\"}})."
                );
            }
            Err(missing) => missing,
        };
        if let (Some(asked), Some(found)) = (kind, missing.as_kind) {
            return format!(
                "\"{name}\" is there{within}, but as a {}, not a {}: leave `kind` out.",
                found.name(),
                asked.name()
            );
        }
        // In few words: the names nearest what was asked for first,
        // then a few of those there are (what's open, where a menu or
        // a list is), and never the same few a second time.
        let mut told = format!("Nothing called \"{name}\" is on the screen{within}.");
        if !missing.near.is_empty() {
            told += &format!(" Nearest: {}.", missing.near.join(", "));
        }
        if missing.there.is_empty() {
            told += " Nothing there can be pressed now.";
        } else {
            use std::hash::{Hash as _, Hasher as _};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            (&missing.there, missing.more, &within).hash(&mut hasher);
            let these = Some(hasher.finish());
            if self.teacher.listed == these {
                told += " What's there is as the answer before this one listed it (gui_guide's `screen` topic \
                         has all of it).";
            } else {
                self.teacher.listed = these;
                let place = match missing.open && panel.is_none() && !*offered {
                    true => "What's open there",
                    false => "What's there",
                };
                // (Few names, and few letters too: a maker's threads
                // have long names.)
                let mut letters = 0;
                let few = (missing.there.iter().enumerate())
                    .take_while(|(place, name)| {
                        letters += name.chars().count() + 2;
                        *place < 4 || letters <= teacher::LETTERS
                    })
                    .count();
                told += &format!(" {place}: {}", missing.there[..few].join(", "));
                told += &match missing.more + missing.there.len() - few {
                    0 => ".".to_string(),
                    more => format!(", and {more} more (gui_guide's `screen` topic has them all)."),
                };
            }
        }
        if panel.is_some() {
            told += " A panel's settings are those of what's picked: pick the object in a step before this one.";
        }
        if self.tools.choosing_thread() {
            told += " The threads are open, and only those in sight are on the screen: a thread is chosen with \
                     {\"thread\": its color, name or number}, which finds it in the chart.";
        }
        told
    }

    fn go(
        &mut self,
        ctx: &egui::Context,
        lesson: &mut Lesson,
        to: Aim,
        dragging: bool,
        passed: f32,
    ) -> Result<bool, String> {
        let found = self.aim(ctx, lesson, &to)?;
        // (A control may be on the move, its list being scrolled: the
        // pointer is there once it's been seen twice in a place.)
        let settles = matches!(to, Aim::Control { .. });
        if let Some((target, _)) = found {
            match &mut lesson.glide {
                // (What it's going to is followed, where it moves.)
                Some(glide) => {
                    glide.still = glide.to.distance(target) <= 0.5;
                    glide.to = target;
                }
                None => {
                    let far = lesson.pointer.distance(target);
                    let takes = if dragging {
                        teacher::travel_dragging(far)
                    } else if self.teacher.filmed && self.teacher.quick {
                        // (Quick Cuts: there in 0.14 s of the video
                        // at most, whatever its pace.)
                        teacher::travel(far).min(0.14 * self.teacher.pace.unwrap_or(1.0))
                    } else {
                        teacher::travel(far)
                    };
                    lesson.glide = Some(Glide {
                        from: lesson.pointer,
                        to: target,
                        takes,
                        gone: 0.0,
                        still: !settles,
                    });
                    lesson.outline = None;
                }
            }
        }
        let Some(glide) = &mut lesson.glide else {
            // Not there: looked for again, for as long as there's patience.
            lesson.waited += passed;
            if lesson.waited > teacher::PATIENCE {
                // An object no spot of which can be clicked has its
                // row in the Layers panel.
                if let Aim::Object { which, at: None } = &to
                    && let Some(name) = self.object(which).map(|object| object.name.clone())
                    && lesson.hops < 9
                {
                    lesson.hops = 9;
                    lesson.waited = 0.0;
                    let row = Aim::Control {
                        name,
                        panel: Some(Panel::Layers),
                        kind: None,
                        offered: false,
                        region: None,
                        at: None,
                    };
                    lesson.ops.push_front(Op::Go {
                        to: row.clone(),
                        dragging: false,
                    });
                    lesson.ops.push_front(Op::Reach(row, 0));
                    return Ok(false);
                }
                return Err(self.not_found(ctx, &to));
            }
            lesson.ops.push_front(Op::Go { to, dragging });
            return Ok(true);
        };
        glide.gone += passed;
        let share = (glide.gone / glide.takes.max(0.001)).min(1.0);
        lesson.pointer = teacher::along(glide.from, glide.to, teacher::eased(share), dragging);
        self.send(Event::PointerMoved(lesson.pointer));
        // (On its way; or there, with what it went to still on the move:
        // it stays on it until that's still.)
        if share < 1.0 || (found.is_some() && !glide.still) {
            lesson.ops.push_front(Op::Go { to, dragging });
            return Ok(true);
        }
        lesson.glide = None;
        if found.is_none() {
            // (It went where the control was: looked for again there.)
            lesson.ops.push_front(Op::Go { to, dragging });
            return Ok(true);
        }
        lesson.waited = 0.0;
        lesson.outline = found.and_then(|(_, rect)| rect);
        Ok(true)
    }

    /// What a place needs before the pointer sets off for it.
    fn reach(&mut self, ctx: &egui::Context, lesson: &mut Lesson, aim: Aim, hops: u8) -> Result<bool, String> {
        let said = words();
        if Self::on_cloth(&aim) {
            lesson.ops.push_front(Op::Clear(vec![aim]));
            return Ok(false);
        }
        let panel = match &aim {
            Aim::Control { panel: Some(panel), .. } | Aim::PanelHead(panel) => *panel,
            _ => return Ok(false),
        };
        let again = |lesson: &mut Lesson, mut ops: Vec<Op>| {
            ops.push(Op::Wait(0.5));
            ops.push(Op::Reach(aim.clone(), hops + 1));
            for op in ops.into_iter().rev() {
                lesson.ops.push_front(op);
            }
        };
        let name = panel.name();
        let drawn = self.teacher.region(Region::Panel(panel)).is_some();
        if !self.panel_shown(panel) || (!drawn && hops > 0) {
            // Closed: its item in the View menu; or, where the window
            // has no menus of its own to press, shown outright.
            let path = path_of(&Command::Panel(panel), &menus_in(said));
            match path.filter(|_| self.menus_drawn() && hops < 2 && !self.panel_shown(panel)) {
                Some(path) => {
                    let ops = self.menu_ops(&path, None, None);
                    again(lesson, ops);
                }
                None => {
                    self.panels.bring(panel, &mut self.settings);
                    if hops > 3 {
                        // (Put away with the rest: they're shown again.)
                        self.settings.hides_panels(false);
                    }
                    if hops > 6 {
                        return Err(self.not_found(ctx, &Aim::PanelHead(panel)));
                    }
                    again(lesson, Vec::new());
                }
            }
            return Ok(true);
        }
        if !drawn {
            // (Shown, and not drawn yet; or put away with the rest.)
            again(lesson, Vec::new());
            return Ok(true);
        }
        if self.settings.is_collapsed(name) {
            if hops > 6 {
                return Err(self.not_found(ctx, &Aim::PanelHead(panel)));
            }
            // Folded to its head: its arrow.
            let arrow = Aim::Control {
                name: format!("{} {}", said.expand, panel.title()),
                panel: Some(panel),
                kind: None,
                offered: false,
                region: None,
                at: None,
            };
            let mut ops = vec![Op::Go {
                to: arrow,
                dragging: false,
            }];
            ops.extend(click(PointerButton::Primary));
            again(lesson, ops);
            return Ok(false);
        }
        // Scrolled out of sight in its panel: wheeled into view, with
        // the pointer over what the panel shows.
        if let Some(Ok((.., true))) = self.control_of(ctx, &aim) {
            lesson.ops.push_front(Op::Scroll {
                to: aim.clone(),
                since: 0.0,
                turned: None,
            });
            lesson.ops.push_front(Op::Go {
                to: Aim::PanelMiddle(panel),
                dragging: false,
            });
        }
        Ok(false)
    }

    /// Has the cloth's places all be in view and clear of what's over
    /// it, sliding the cloth, or drawing the view out, as it takes.
    fn clear(&mut self, ctx: &egui::Context, lesson: &mut Lesson, aims: Vec<Aim>) -> Result<bool, String> {
        let mut spots = Vec::new();
        for aim in &aims {
            match self.aim(ctx, lesson, aim)? {
                Some((at, _)) => spots.push(at),
                // (An object with no spot to click is looked for by
                // the pointer, which says what's wrong.)
                None if matches!(aim, Aim::Object { at: None, .. }) => return Ok(false),
                None => {}
            }
        }
        let Some(first) = spots.first().copied() else {
            return Ok(false);
        };
        let canvas = &self.tabs[self.current].canvas;
        let view = canvas.view;
        let around = spots.iter().fold(Rect::from_min_max(first, first), |around, at| {
            around.union(Rect::from_min_max(*at, *at))
        });
        // Where a spot is clear: in the view, under the lesson's bar's
        // foot where they'd meet, and off what floats along its foot.
        let mut free = view.shrink(14.0);
        let bar = self.teacher.wire().bar;
        if let Some(bar) = bar.filter(|bar| bar.x_range().intersects(around.x_range().expand(18.0))) {
            free.min.y = free.min.y.max(bar.bottom() + 18.0);
        }
        let under = spots.iter().any(|at| {
            at.y > view.center().y
                && ctx
                    .layer_id_at(*at)
                    .is_some_and(|layer| layer.order != egui::Order::Background)
        });
        if under {
            free.max.y -= 70.0;
        }
        if free.contains_rect(around) && !spots.iter().any(|at| self.cloth_covered(ctx, *at)) || lesson.hops >= 4 {
            return Ok(false);
        }
        lesson.hops += 1;
        if lesson.view_was.is_none() {
            lesson.view_was = Some(canvas.look());
        }
        if around.width() <= free.width() && around.height() <= free.height() {
            // Slid until they're in, the zoom kept.
            let by = vec2(
                (free.left() - around.left()).max(0.0) + (free.right() - around.right()).min(0.0),
                (free.top() - around.top()).max(0.0) + (free.bottom() - around.bottom()).min(0.0),
            );
            if by.length() < view.width().max(view.height()) {
                lesson.ops.push_front(Op::Clear(aims));
                lesson.ops.push_front(Op::Slide { by, left: 0.35 });
                return Ok(false);
            }
        }
        // Too far, or too far apart: the view drawn out until they fit.
        let fits = (free.width() / around.width().max(1.0)).min(free.height() / around.height().max(1.0));
        let canvas = &mut self.tabs[self.current].canvas;
        if fits < 1.0 {
            let scale = canvas.scale() * fits * 0.92;
            canvas.scale_to(around.center(), scale);
        }
        let by = free.center() - around.center();
        lesson.ops.push_front(Op::Clear(aims));
        lesson.ops.push_front(Op::Slide { by, left: 0.35 });
        lesson.ops.push_front(Op::Wait(0.05));
        Ok(true)
    }

    // --- what a lesson may do --------------------------------------------------------------

    /// Whether the teacher may press where its pointer is.
    fn may_press(&self, ctx: &egui::Context, lesson: &Lesson) -> Result<(), String> {
        let at = lesson.pointer;
        if ctx.memory(|memory| memory.top_modal_layer().is_some()) {
            return Err(window_open());
        }
        let said = words();
        // (A copy: the lock isn't held while the rest is asked.)
        let nodes = self.teacher.wire().nodes.clone();
        let named = |name: &str| {
            (nodes.iter()).any(|node| node.rect.contains(at) && teacher::goes_by(&node.name, name).is_some())
        };
        let over = || {
            (nodes.iter())
                .filter(|node| node.rect.contains(at) && !node.name.is_empty())
                .min_by(|a, b| a.rect.area().total_cmp(&b.rect.area()))
                .map_or("That control".to_string(), |node| format!("\"{}\"", node.name))
        };
        // (A menu or a list that's open is over the rest: what's pressed
        // is its row, whatever's under it.)
        let top = ctx.layer_id_at(at);
        if top.is_some_and(|layer| layer.order == egui::Order::Foreground) {
            return Ok(());
        }
        if self.teacher.region(Region::Bar).is_some_and(|bar| bar.contains(at))
            && !named(said.undo)
            && !named(said.redo)
        {
            return Err(outside(&format!(
                "{} is in the window's top bar, with what goes to the designs, the files, the machine and the update: it",
                over()
            )));
        }
        if (self.teacher.region(Region::Panel(Panel::Assistant))).is_some_and(|panel| panel.contains(at)) {
            return Err(outside("The Agent panel is the agent's own: pressing in it"));
        }
        if nodes.iter().any(|node| node.rect.contains(at) && self.agents_own(node)) {
            return Err(outside(&format!(
                "{} is the agent's own (its panel, its server and its setup): pressing it",
                over()
            )));
        }
        if top.is_some_and(|layer| layer.id == teacher::bar_id()) {
            return Err("That's the lesson's own bar, which is the person's to press.".into());
        }
        if let Some(rect) = lesson.outline {
            let greyed = (nodes.iter()).any(|node| node.rect == rect && node.disabled);
            if greyed {
                return Err(format!(
                    "{} is greyed: what it works on isn't picked, or isn't of the kind it's for.",
                    over()
                ));
            }
        } else if self.tabs[self.current].canvas.view.contains(at)
            && ctx
                .layer_id_at(at)
                .is_some_and(|layer| layer.order != egui::Order::Background)
            && lesson.down.is_none()
            && !nodes
                .iter()
                .any(|node| node.rect.contains(at) && node.kind.is_some_and(|kind| kind != Kind::Text))
        {
            return Err(
                "That spot of the cloth is under something that floats over it (a bar, a panel or a list): \
                 close it or move the view in a step first."
                    .into(),
            );
        }
        Ok(())
    }

    /// Whether a control is the agent's own: its panel's button and its
    /// server's, at the foot of the tools' bar.
    fn agents_own(&self, node: &Node) -> bool {
        let said = words();
        (self.teacher.region(Region::Tools)).is_some_and(|tools| tools.contains(node.rect.center()))
            && (teacher::goes_by(&node.name, said.assistant.panel) == Some(true)
                || teacher::goes_by(&node.name, said.mcp_server).is_some())
    }

    /// Whether the teacher may press a key, or type: with a window open
    /// over Broidy's, Escape alone.
    fn may_type(&self, ctx: &egui::Context, escape: bool) -> Result<(), String> {
        if !escape && ctx.memory(|memory| memory.top_modal_layer().is_some()) {
            return Err(window_open());
        }
        Ok(())
    }

    /// A command asked for while the window is the teacher's: whether
    /// the lesson has it (true: nothing more is to be done with it).
    /// What's asked for in the window is the teacher's own hand's (the
    /// person's is set aside): run where a lesson may, and refused
    /// where it would reach outside the design. What's asked for
    /// between two drawings of the window is the person's, from the
    /// system's menus: on their files or designs it breaks into the
    /// step, which is taken back first (see [`App::teach_on`]); any
    /// other is let drop.
    pub(crate) fn lesson_takes(&mut self, command: &Command) -> bool {
        if !teacher::acting() {
            return false;
        }
        if !self.teacher.showing {
            // (Ask Agent… is the bar's own field, which stops the
            // lesson where it is.)
            if *command == Command::AskAgent {
                self.asks_on_bar();
                return true;
            }
            if !command.in_a_lesson() && self.teacher.theirs.is_none() {
                self.teacher.theirs = Some((command.clone(), false));
            }
            return true;
        }
        if *command == Command::Import
            && let Some(file) = self.teacher.file.take()
        {
            self.import(&file);
            return true;
        }
        if command.in_a_lesson() {
            if let Some(lesson) = &mut self.teacher.lesson {
                lesson.view_set |= sets_view(command);
            }
            return false;
        }
        self.teacher.refused = Some(outside("That command"));
        true
    }

    /// Something asked for outside a command while the window is the
    /// teacher's, which reaches outside the design: refused. True:
    /// nothing more is to be done with it.
    pub(crate) fn lesson_refuses(&mut self, what: &str) -> bool {
        if !teacher::acting() {
            return false;
        }
        self.teacher.refused = Some(outside(what));
        true
    }

    // --- closing ----------------------------------------------------------------------

    fn close(&mut self, mut lesson: Lesson, how: Closed) {
        let at = lesson.place();
        // (A look at how it came out that still waited is let go.)
        self.panels.assistant.look_dropped();
        // (A picture shown early for it goes with it.)
        if self.teacher.early.as_ref().is_some_and(|early| early.tab == lesson.tab) {
            self.teacher.early = None;
        }
        // Whatever the teacher holds is let go, for the person.
        if let Some(button) = lesson.down {
            self.button(&mut lesson, button, false);
        }
        // (In Split the key would be the person's own cloth's, which
        // is in front from here on: what they were in the middle of
        // there is theirs to finish.)
        let in_split = self.teacher.split.is_some();
        if lesson.acting() && lesson.state != State::Done && !in_split {
            self.tap(Key::Escape, Modifiers::NONE);
        }
        let here = self.tabs.iter().any(|tab| tab.id == lesson.tab) && !lesson.away;
        if here && let Some((zoom, middle)) = lesson.view_was.take().filter(|_| !lesson.view_set && !in_split) {
            self.tabs[self.current].canvas.look_at(zoom, middle);
        }
        self.teacher.left_at = Some(lesson.pointer);
        self.teacher.untold = None;
        self.video_over();
        self.teacher.refused = None;
        self.joins_no_more(lesson.tab);
        // Kept as it was given, with how it left the design; what was
        // asked of the teacher from its bar goes with it; and the cloth
        // is looked at as the person had it, but for what's changed since.
        self.keep_lesson_left(&mut lesson);
        // In Split the copy goes, and the person's own design is in
        // front as they left it, with the tool they have there.
        let was_split = self.split_over();
        self.teacher.asking = Asking::default();
        self.teacher.wire().typing = false;
        if let Some((persons, lessons)) = lesson.look.take() {
            let look = &mut self.settings.look;
            for (now, (mine, its)) in [
                (&mut look.needle_points, (persons.needle_points, lessons.needle_points)),
                (&mut look.jumps, (persons.jumps, lessons.jumps)),
                (
                    &mut look.realistic_thread,
                    (persons.realistic_thread, lessons.realistic_thread),
                ),
                (&mut look.sewing_order, (persons.sewing_order, lessons.sewing_order)),
                (&mut look.sewing_area, (persons.sewing_area, lessons.sewing_area)),
                (&mut look.density, (persons.density, lessons.density)),
            ] {
                if *now == its {
                    *now = mine;
                }
            }
        }
        let kept = match how {
            Closed::Replaced => None,
            _ => self.teacher.kept.take(),
        };
        if let Some(kept) = kept {
            if how == Closed::Ended {
                // The window as the person had it: their tool (in Split
                // the one they have in hand on their own side), and
                // their panels where they were, as they were.
                if !was_split {
                    self.tools.take(kept.tool);
                }
                for panel in Panel::ALL {
                    let name = panel.name();
                    self.settings.closes_panel(name, kept.settings.is_closed(name));
                    self.settings.collapses(name, kept.settings.is_collapsed(name));
                }
                self.settings.hides_panels(kept.settings.panels_hidden);
                if kept.assistant {
                    self.settings.closes_panel(Panel::Assistant.name(), false);
                }
            } else if kept.assistant && !self.panel_shown(Panel::Assistant) {
                // (The Agent panel, put away for the lesson, is back.)
                self.settings.closes_panel(Panel::Assistant.name(), false);
            }
        }
        let left = match was_split {
            true => "their design is unchanged by the lesson, which was shown on a copy beside it",
            false => "the design is as the lesson left it",
        };
        let told = match how {
            Closed::Ended => format!(
                "The person ended the lesson at {at}. The window is theirs again, with their tool and their panels; \
                 {left}. Don't call again or go on with it unless they ask."
            ),
            Closed::Escaped => {
                format!("The person closed the lesson at {at}, with Escape: {left}. Don't call again unless they ask.")
            }
            Closed::Stopped if was_split => {
                format!("The lesson was closed at {at} by its agent: the copy it was shown on is gone, and {left}.")
            }
            Closed::Stopped => format!("The lesson was closed at {at} by its agent."),
            Closed::Gone => format!("The lesson is over: its design was closed at {at}."),
            Closed::Replaced => format!("Another lesson was given in this one's place, at {at}."),
        };
        lesson.answer(Ok(told));
    }

    // --- each frame, after the window is drawn ---------------------------------------------

    /// The lesson's bar over the cloth, and the teacher's pointer over
    /// the window.
    pub(crate) fn teach_over(&mut self, ctx: &egui::Context) {
        // A lesson being tried out of sight is said to be on its way,
        // where its bar will be.
        let preparing = self.preparing() && self.at_work();
        let over_cloth = |app: &App| app.lessons_room();
        // (An Update asked for at the foot of the person's own half.)
        self.updated();
        let Some(mut lesson) = self.teacher.lesson.take() else {
            if preparing {
                let view = over_cloth(self);
                teacher::preparing(ctx, view, view.top() + 10.0);
            }
            return;
        };
        if lesson.away || !self.at_work() {
            self.teacher.lesson = Some(lesson);
            if preparing {
                let view = over_cloth(self);
                teacher::preparing(ctx, view, view.top() + 10.0);
            }
            return;
        }
        let said = words();
        // (In Split the bar is over the middle of both halves.)
        let view = self.lessons_room();
        // The side that's the teacher's, in Split, and the tool in hand there.
        let split = self.split_here().map(|split| (split.teachers, split.other.tool));
        let now = ctx.input(|input| input.time);
        let whole = lesson.state == State::Done && lesson.more.is_none();
        let step = lesson.on_bar();
        // In Split, a step shown, it's the person's turn to try it.
        let their_turn = split.is_some() && lesson.state == State::Waiting && lesson.shown > 0;
        let (says, under) = match (lesson.state, &lesson.failed) {
            (State::Stopped, Some(_)) if lesson.more.is_some() => (said.teach.another_way.to_string(), None),
            (State::Stopped, Some((_, line))) => (said.teach.couldnt.to_string(), Some(line.clone())),
            (State::Done, _) if whole => (said.teach.whole.to_string(), None),
            (State::Done, _) => (said.teach.part.to_string(), None),
            _ => (
                lesson
                    .steps
                    .get(step - 1)
                    .map(|step| step.say.clone())
                    .unwrap_or_default(),
                their_turn.then(|| said.teach.your_turn.to_string()),
            ),
        };
        let teachers_tool = match split {
            Some((false, tool)) => tool,
            _ => self.tools.in_hand(),
        };
        // The teacher has been given a turn to see how it came out: the
        // bar says so as it does of a question sent from it, and shows
        // what the teacher says of it.
        if self.panels.assistant.look_began() {
            let asking = &mut self.teacher.asking;
            (asking.waiting, asking.showing) = (Some(said.teach.looking_back.to_string()), None);
            asking.looked_at = true;
            // (It's told there where the lesson stopped, if it did: the
            // call it makes next isn't told again.)
            self.teacher.untold = None;
        }
        let mut bar = Bar {
            step,
            steps: lesson.steps.len(),
            more: lesson.more.is_some(),
            tool: (lesson.state != State::Done).then_some(teachers_tool),
            says,
            under,
            amber: lesson.state == State::Stopped,
            whole,
            playing: lesson.playing && lesson.state == State::Showing,
            finished: lesson.state == State::Done,
            can_go_back: lesson.can_go_back(),
            can_step_back: lesson.can_step_back(),
            speed: self.settings.lesson_speed(),
            collapsed: self.teacher.collapsed,
            ask: self.can_ask(ctx).then(|| AskBar {
                thinking: self.teacher.asking.waiting.is_some(),
                go_on: lesson.state != State::Done,
            }),
            split: split.is_some(),
            video: self.video_bar(&lesson),
        };
        // What the teacher answered to a question from here.
        if self.teacher.asking.waiting.is_some() {
            let asking = &mut self.teacher.asking;
            match self.panels.assistant.bars_answer() {
                Some(answer) => {
                    let question = asking.waiting.take().unwrap_or_default();
                    asking.showing = answer.map(|answer| {
                        asking.answers.push((question, answer));
                        asking.answers.len() - 1
                    });
                }
                None if !self.panels.assistant.bar_waits() => asking.waiting = None,
                None => {}
            }
            if let Some(ask) = &mut bar.ask {
                ask.thinking = self.teacher.asking.waiting.is_some();
            }
        }
        // (A copy a video is made on has no bar, nor anything else that
        // is over the window for the person alone.)
        let filmed = self.teacher.filmed;
        let (asked, drawn) = match filmed {
            true => (None, Rect::NOTHING),
            false => teacher::bar(ctx, view, &bar, &mut self.teacher.asking),
        };
        // (Asked for from the tools' bar, or with Ask Agent….)
        let asked = match std::mem::take(&mut self.teacher.asking.wanted) && bar.ask.is_some() {
            true => Some(Asked::Ask),
            false => asked,
        };
        {
            let mut wire = self.teacher.wire();
            (wire.bar, wire.typing) = ((!filmed).then_some(drawn), self.teacher.asking.typing);
        }
        // (Under the bar of the lesson still open, which it takes the
        // place of.)
        if preparing {
            teacher::preparing(ctx, view, drawn.bottom() + 6.0);
        }
        // A video recorded in the window: the window says so first, for
        // a moment; then a thin line just outside what's filmed, where
        // that isn't all of the window.
        if let Some(recording) = &self.teacher.recording {
            match self.teacher.last - recording.since < super::recording::NOTICE {
                true => teacher::recording_here(ctx, view),
                false => {
                    if let Some(seen) = recording.seen {
                        teacher::filmed_part(ctx, seen);
                    }
                }
            }
        }

        // Over the window: what the teacher is at, and its pointer.
        let acting = lesson.acting();
        if acting && !filmed {
            // (In Split, round the teacher's half.)
            let half = split.map(|_| teacher::halves(self.teacher.room).0);
            teacher::frame(ctx, half, drawn);
        }
        // (The outline goes with what it was round: a row of a list
        // that has closed has none where it was.)
        let still_there = |rect: Rect| {
            let nodes = &self.teacher.wire().nodes;
            nodes
                .iter()
                .any(|node| node.rect.expand(0.5).contains_rect(rect) && rect.expand(0.5).contains_rect(node.rect))
        };
        lesson.outline = lesson.outline.filter(|rect| still_there(*rect));
        if let Some(rect) = lesson.outline {
            teacher::outline(ctx, rect, lesson.state == State::Showing, now);
        }
        for (at, since) in &lesson.rings {
            let on_cloth = view.contains(*at) && !drawn.contains(*at);
            teacher::ring(ctx, *at, (now - since) as f32, on_cloth);
        }
        let person = self.teacher.wire().person;
        if let Some(note) = lesson.note.as_ref().filter(|_| !filmed) {
            let titled = Note {
                // (A note that's only a command's name is its title.)
                title: note.title.clone().filter(|_| !note.text.is_empty()),
                text: if note.text.is_empty() {
                    note.title.clone().unwrap_or_default()
                } else {
                    note.text.clone()
                },
                about: note.about,
            };
            teacher::note(ctx, &titled, Some(drawn), person);
        }
        let strength = match (lesson.state, lesson.done_at) {
            (State::Done, Some(since)) => 0.5 * (1.0 - ((now - since) as f32 / 0.35)).max(0.0),
            (State::Showing, _) => 1.0,
            _ => 0.5,
        };
        let tool = self.tools.in_hand();
        let ring = view.contains(lesson.pointer)
            && !tool.picks()
            && tool != Tool::Hand
            && !self.cloth_covered(ctx, lesson.pointer);
        // (In a video the pointer is the video's own to draw, as large at
        // any closeness.)
        if !filmed {
            teacher::pointer(ctx, lesson.pointer, strength, ring);
        }
        // (Nor is the person's own pointer said in a window a video is
        // recorded in.)
        if acting
            && !filmed
            && let Some(person) = person.filter(|at| !drawn.contains(*at))
        {
            teacher::you(ctx, person);
        }

        match asked {
            Some(Asked::Speed) => {
                let next = teacher::next_speed(self.settings.lesson_speed());
                self.settings.shows_lessons_at(next);
            }
            Some(Asked::Collapse(collapsed)) => {
                self.teacher.collapsed = collapsed;
                self.teacher.asking.open &= !collapsed;
            }
            // The field for a question: shown, the lesson stops where
            // it is and the bar is opened out; the same again puts it
            // away, the lesson still stopped.
            // (The teacher isn't asked while a video of the lesson is
            // made.)
            Some(Asked::Ask) if self.video_being_made() => {}
            Some(Asked::Ask) => {
                let asking = &mut self.teacher.asking;
                asking.open = !asking.open;
                if asking.open {
                    asking.focus = true;
                    self.teacher.collapsed = false;
                    Self::pause(&mut lesson);
                }
            }
            Some(Asked::PutAway) => self.teacher.asking.open = false,
            Some(Asked::Send) => {
                let question = std::mem::take(&mut self.teacher.asking.draft).trim().to_string();
                Self::pause(&mut lesson);
                self.panels.assistant.ask_teacher(&question, ctx, &mut self.settings);
                let asking = &mut self.teacher.asking;
                (asking.waiting, asking.showing, asking.focus) = (Some(question), None, true);
                asking.looked_at = false;
            }
            Some(Asked::Answer(at)) => self.teacher.asking.showing = Some(at),
            // Split, put on or off. In the middle of a step, the step is
            // taken back first, and shown again from its start on the
            // side the lesson is on then, playing as it was.
            Some(Asked::Split) => {
                self.teacher.collapsed = false;
                let on = self.teacher.split.is_none();
                if lesson.acting() && lesson.under_way() {
                    lesson.pausing = false;
                    self.back_to_before(&mut lesson, Then::Split);
                } else if on {
                    self.split_on(&mut lesson);
                    if lesson.acting() {
                        self.front(true);
                    }
                } else {
                    self.split_off(&mut lesson);
                }
            }
            // A video of the lesson, made out of sight; and the one being
            // made given up, with nothing kept of it.
            Some(Asked::Video(shape)) => self.video_wanted(ctx, &lesson, shape),
            Some(Asked::VideoCancel) => self.video_over(),
            Some(Asked::VideoCuts(on)) => self.settings.cuts_quick(on),
            Some(Asked::GoOn) => {
                self.teacher.asking.showing = None;
                (lesson.playing, lesson.pausing) = (true, false);
                match lesson.state {
                    State::Paused => lesson.state = State::Showing,
                    State::Waiting | State::Stopped => self.begin_step(&mut lesson),
                    State::Showing | State::Done => {}
                }
            }
            Some(Asked::End) => {
                // (The teacher still giving it is stopped, and the chat
                // says the lesson ended; one that's said all it had is
                // left to say its last line.)
                let said_all = lesson.state == State::Done && lesson.more.is_none();
                if lesson.panels.is_some() && (!said_all || self.panels.assistant.looking()) {
                    self.panels.assistant.lesson_ended(&self.settings);
                }
                self.close(lesson, Closed::Ended);
                teacher::set_acting(false);
                let mut wire = self.teacher.wire();
                (wire.taken, wire.bar) = (false, None);
                return;
            }
            Some(by_hand) => {
                let at = lesson.place();
                // (An answer that was up is put away.)
                self.teacher.asking.showing = None;
                match by_hand {
                    Asked::Toggle if lesson.playing && lesson.state == State::Showing => {
                        // Pause: where it is, in the middle of a step;
                        // between two, it waits.
                        lesson.playing = false;
                        if lesson.ops.is_empty() {
                            (lesson.state, lesson.gap) = (State::Waiting, 0.0);
                        } else if lesson.clicking {
                            // (In the middle of a click: once it's over.)
                            lesson.pausing = true;
                        } else {
                            lesson.state = State::Paused;
                        }
                    }
                    Asked::Toggle => {
                        (lesson.playing, lesson.pausing) = (true, false);
                        match lesson.state {
                            State::Paused => lesson.state = State::Showing,
                            State::Waiting | State::Stopped => self.begin_step(&mut lesson),
                            State::Showing | State::Done => {}
                        }
                    }
                    Asked::Next => {
                        lesson.playing = false;
                        lesson.by_hand = true;
                        match lesson.state {
                            State::Showing | State::Paused if !lesson.ops.is_empty() => {
                                // The step is finished at once, and the
                                // one after it shown.
                                (lesson.state, lesson.hurry, lesson.one_more) = (State::Showing, true, true);
                            }
                            State::Done => {}
                            _ => self.begin_step(&mut lesson),
                        }
                    }
                    Asked::Previous | Asked::Replay => {
                        lesson.playing = by_hand == Asked::Replay;
                        lesson.by_hand = true;
                        lesson.one_more = false;
                        let then = if by_hand == Asked::Replay {
                            Then::Begin
                        } else {
                            Then::Wait
                        };
                        if lesson.state == State::Stopped {
                            // (What the step had done is taken back already.)
                            lesson.failed = None;
                            lesson.state = State::Waiting;
                        }
                        let can = match by_hand {
                            Asked::Replay => lesson.can_go_back(),
                            _ => lesson.befores.len() > lesson.floor,
                        };
                        if can {
                            self.back_to_before(&mut lesson, then);
                        }
                    }
                    _ => {}
                }
                if matches!(by_hand, Asked::Next | Asked::Previous | Asked::Replay) {
                    // (The lesson is the person's from here on: nobody
                    // looks at how it came out.)
                    self.panels.assistant.look_dropped();
                    let left = match self.teacher.split.is_some() {
                        true => {
                            "It's in Split: each step is shown on a copy beside their own design, which is theirs to try \
                             the step on and is unchanged by the lesson."
                        }
                        false => "The design is as the steps shown so far left it.",
                    };
                    lesson.answer(Ok(format!(
                        "The person is taking the lesson a step at a time (it was at {at}) and will finish it themselves. \
                         {left} Don't call again unless they ask."
                    )));
                }
            }
            None => {}
        }
        self.teacher.lesson = Some(lesson);
    }

    // --- the guide ----------------------------------------------------------------------

    pub(crate) fn guided(&mut self, topic: Option<String>, answer: Sender<Answer>) {
        match topic.as_deref() {
            Some("screen") => {
                // (Read once the window has been drawn saying what's in
                // it: see `hear`.)
                self.teacher.readings.push((answer, 0));
            }
            topic => {
                let _ = answer.send(crate::guide::topic(topic, self.menu_bar == MenuBar::InWindow));
            }
        }
    }

    fn read_screens(&mut self, ctx: &egui::Context) {
        if self.teacher.readings.is_empty() {
            return;
        }
        ctx.request_repaint();
        for reading in &mut self.teacher.readings {
            reading.1 += 1;
        }
        if self.teacher.readings.iter().all(|(_, frames)| *frames < 3) {
            return;
        }
        let screen = self.screen(ctx);
        for (answer, _) in self.teacher.readings.drain(..) {
            let _ = answer.send(Ok(screen.clone()));
        }
    }

    /// What's on the screen now, by the names a step uses.
    fn screen(&self, ctx: &egui::Context) -> String {
        let mut told = String::new();
        if !self.at_work() {
            return "Broidy is showing its start screen: no design is in front. A lesson is shown on a design.".into();
        }
        let tab = &self.tabs[self.current];
        let design = &tab.document.design;
        told += &format!(
            "The design in front: {} ({} objects). The tool in hand: {}. Zoom: {}%.\n",
            tab.document.title(),
            design.objects.len(),
            self.tools.in_hand().name(),
            tab.canvas.percent()
        );
        // (In Split what's listed here is the side in front's.)
        match self.split().map(|halves| halves.teachers) {
            Some(true) => {
                told += "In Split: the teacher's copy is in front, at the left, and what's listed here is the copy's. The \
                         person's own design is beside it at the right, unchanged by the lesson.\n";
            }
            Some(false) => {
                told += "In Split: the person's own design is in front, at the right, theirs to try the step on, and \
                         what's listed here is theirs. The teacher's copy, which the next step is shown on, is at the \
                         left and may hold other objects.\n";
            }
            None => {}
        }
        let picked: Vec<&str> = (tab.document.selection().iter())
            .filter_map(|id| design.object(*id))
            .map(|object| object.name.as_str())
            .collect();
        told += &match picked.len() {
            0 => "Nothing is picked.\n".to_string(),
            _ => format!("Picked: {}.\n", picked.join(", ")),
        };
        // (What's picked would have its bar under the cloth, and in
        // teaching mode that bar isn't there: said so further down.)
        let unbarred = self.panels.assistant.teaching()
            && crate::selection_bar::has(self.tools.in_hand(), &tab.canvas, &tab.document);
        if !design.objects.is_empty() {
            let names: Vec<&str> = (design.objects.iter().rev().take(40).rev())
                .map(|object| object.name.as_str())
                .collect();
            told += &format!("Objects, in sewing order (the last 40): {}.\n", names.join(", "));
        }
        // The pictures laid on the cloth to draw over; one shown early;
        // and the plan that's held for one.
        let laid: Vec<String> = (design.references.iter())
            .map(|reference| {
                let name = design.image(reference.image).map_or("", |image| image.name.as_str());
                let (from, to) = (
                    reference.place.apply(broidy_engine::geom::pt(0.0, 0.0)),
                    reference.place.apply(broidy_engine::geom::pt(1.0, 1.0)),
                );
                format!(
                    "{name} (reference {}, {:.1} × {:.1} mm{})",
                    reference.id.0,
                    (to.x - from.x).abs(),
                    (to.y - from.y).abs(),
                    if reference.hidden { ", hidden" } else { "" }
                )
            })
            .collect();
        if !laid.is_empty() {
            told += &format!(
                "Reference pictures laid on the cloth, to draw over: {}.\n",
                laid.join(", ")
            );
        }
        if self.early_picture().is_some() {
            told += "A picture that's been read is shown faintly where it will be laid: it isn't in the design until a \
                     lesson lays it.\n";
        }
        if let Some(plan) = self.teacher.plan.as_ref().filter(|plan| plan.tab == tab.id) {
            told += &format!(
                "A picture's plan is held for this design (reference_drawing id \"{}\": {} steps, {} captions).\n",
                plan.id,
                plan.steps.len(),
                plan.captioned(0).len()
            );
        }
        if ctx.memory(|memory| memory.top_modal_layer().is_some()) {
            told += "A window is open over Broidy's: a lesson presses nothing in it or under it until it's closed (Escape).\n";
        }
        let nodes = self.teacher.wire().nodes.clone();
        let line = |node: &Node| {
            let kind = node.kind.map_or("", Kind::name);
            let mut said = format!("{} ({kind}", node.name);
            if !node.value.is_empty() && node.kind != Some(Kind::Text) {
                said += &format!(": {}", node.value);
            }
            // (A slider's range: a place along it is that share of the
            // way from the one to the other.)
            if let Some((least, most)) = node.range {
                said += &format!(", from {least} to {most}");
            }
            if node.on == Some(true) {
                said += ", on";
            }
            if node.disabled {
                said += ", greyed";
            }
            said + ")"
        };
        let listed = |room: Rect, owner: Option<u64>| -> String {
            let mut had: Vec<String> = Vec::new();
            for node in nodes.iter().filter(|node| room.contains(node.rect.center())) {
                if node.name.trim().is_empty()
                    || node.kind.is_none()
                    || node.kind == Some(Kind::Text) && node.name.len() > 60
                {
                    continue;
                }
                if owner.is_some_and(|owner| !node.within.contains(&owner)) || self.agents_own(node) {
                    continue;
                }
                // (What's scrolled out of sight is there, and said so.)
                let away = self.teacher.clipped(node);
                let mut said = line(node);
                if away {
                    said.insert_str(said.len() - 1, ", scrolled out of sight");
                }
                if !had.contains(&said) {
                    had.push(said);
                }
            }
            let more = had.len().saturating_sub(80);
            had.truncate(80);
            let mut said = had.join("; ");
            if more > 0 {
                said += &format!("; and {more} more");
            }
            said
        };
        if let Some(tools) = self.teacher.region(Region::Tools) {
            told += &format!("\nThe tools' bar: {}.\n", listed(tools, None));
        }
        // The bar under the cloth: the tool in hand's, with how the next
        // thing is drawn; the one of what's picked; or the one of a way
        // of working that's on. Told by the area it's drawn in.
        let whose = [
            (
                crate::settings_bar::AREA,
                format!(" (the {} tool's)", self.tools.in_hand().name()),
            ),
            (crate::selection_bar::AREA, " (of what's picked)".to_string()),
            (crate::order::AREA, String::new()),
            (crate::ends::AREA, String::new()),
            (crate::rows::AREA, String::new()),
            (crate::guides::AREA, String::new()),
            (crate::by_hand::AREA, String::new()),
            (crate::player::AREA, " (the Player's)".to_string()),
        ];
        let mut under = false;
        for (area, whose) in whose {
            let area = egui::Id::unique(area).value();
            let had = listed(ctx.content_rect(), Some(area));
            if !had.is_empty() {
                told += &format!("\nThe bar under the cloth{whose}: {had}.\n");
                under = true;
            }
        }
        if !under && unbarred {
            told += "\nNo bar is under the cloth now: what's picked has its bar only out of Teaching Mode, where a thing \
                     is done at a press and not shown how.\n";
        } else if !under {
            told += "\nNo bar is under the cloth now: the tool in hand has nothing to set there, and nothing's picked \
                     that has one.\n";
        }
        for panel in Panel::ALL {
            if panel == Panel::Assistant {
                continue;
            }
            let title = panel.title();
            match self.teacher.region(Region::Panel(panel)) {
                _ if !self.panel_shown(panel) => told += &format!("\nThe {title} panel is closed.\n"),
                Some(_) if self.settings.is_collapsed(panel.name()) => {
                    told += &format!("\nThe {title} panel is folded to its head.\n");
                }
                Some(_) => {
                    let owner = self.teacher.owner(Region::Panel(panel));
                    told += &format!("\nThe {title} panel: {}.\n", listed(ctx.content_rect(), owner));
                }
                None => told += &format!("\nThe {title} panel is put away.\n"),
            }
        }
        // What's open over the rest: a menu, a list.
        let layers: std::collections::HashMap<u64, egui::LayerId> = ctx.memory(|memory| {
            (memory.areas().visible_layer_ids().into_iter())
                .map(|layer| (layer.id.value(), layer))
                .collect()
        });
        let offered: Vec<String> = (nodes.iter())
            .filter(|node| {
                (node.within.iter().find_map(|id| layers.get(id)))
                    .is_some_and(|layer| layer.order == egui::Order::Foreground)
            })
            .filter(|node| !node.name.trim().is_empty() && node.kind.is_some())
            .map(line)
            .take(40)
            .collect();
        if !offered.is_empty() {
            told += &format!("\nOpen over the rest (a menu or a list): {}.\n", offered.join("; "));
        }
        told += &match &self.teacher.lesson {
            None => "\nNo lesson is open.".to_string(),
            Some(lesson) => {
                let how = match (lesson.state, &lesson.failed) {
                    (State::Showing, _) => "being shown".to_string(),
                    (State::Paused, _) => "paused in the middle of a step".to_string(),
                    (State::Waiting, _) if lesson.away => "waiting on another design's tab".to_string(),
                    (State::Waiting, _) => "waiting for the person to go on".to_string(),
                    (State::Stopped, Some((why, _))) => format!("stopped at a step that couldn't be shown: {why}"),
                    (State::Stopped, None) => "stopped".to_string(),
                    (State::Done, _) if lesson.more.is_some() => {
                        "shown as far as it was given, with more expected".to_string()
                    }
                    (State::Done, _) => "shown through".to_string(),
                };
                format!("\nThe lesson: {}, {how}.", lesson.place())
            }
        };
        told
    }
}

fn window_open() -> String {
    "A window is open over Broidy's, and a lesson presses nothing in it or under it. Close it in a step first \
     ({\"key\": \"Escape\"}), or ask the person to."
        .to_string()
}

/// Whether a command sets the view: one the teacher changed by itself
/// isn't put back after it.
fn sets_view(command: &Command) -> bool {
    matches!(
        command,
        Command::ZoomIn | Command::ZoomOut | Command::ZoomToFit | Command::ActualSize
    )
}

fn menus_wanted(steps: &[lesson::Step]) -> bool {
    (steps.iter().flat_map(|step| &step.actions)).any(|action| matches!(action.does, Does::Menu { .. }))
}

fn rows<'a>(
    menus: &'a [MenuRow],
    path: &mut Vec<String>,
    found: &mut Option<(Vec<String>, &'a MenuRow)>,
    command: &Command,
) {
    for row in menus {
        if found.is_some() {
            return;
        }
        path.push(row.name.clone());
        if row.command.as_ref() == Some(command) {
            *found = Some((path.clone(), row));
        } else {
            rows(&row.rows, path, found, command);
        }
        path.pop();
    }
}

/// The path of the menus a command is at.
fn path_of(command: &Command, menus: &[MenuRow]) -> Option<Vec<String>> {
    let mut found = None;
    rows(menus, &mut Vec::new(), &mut found, command);
    found.map(|(path, _)| path)
}

fn name_of(command: &Command, menus: &[MenuRow]) -> Option<String> {
    if let Some((_, named)) = super::undo_keys().into_iter().find(|(_, undo)| undo == command) {
        return Some(match named {
            Command::Undo => words().undo.to_string(),
            _ => words().redo.to_string(),
        });
    }
    path_of(command, menus).map(|path| path.join(" › "))
}

/// A command's keys, as the screen writes them.
fn keys_of(command: &Command, menus: &[MenuRow]) -> Option<String> {
    let mut found = None;
    rows(menus, &mut Vec::new(), &mut found, command);
    let keys = found?.1.keys?;
    Some(crate::guide::keys_said(&keys))
}
