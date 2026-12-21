//! Lessons rehearsed before they're shown: what the app hands a copy of
//! itself to play a lesson through out of sight, and what it does with
//! what comes of it (see [`crate::rehearsal`]).
//!
//! A lesson of its own and a draft are rehearsed from the window as it
//! is; steps that join a lesson being shown, from the window as it was
//! when that lesson began, behind what's watched. What a rehearsal can
//! do is find a step that can't be carried out: then the agent is told
//! which and why with nothing of that step shown. Whatever else comes
//! of one (it didn't finish in its time, the copy reached for something
//! a copy never does, it couldn't be made) is no rehearsal, and the
//! lesson is shown as if there had been none, for the window to judge;
//! and so is a lesson refused twice running for the very same reason.

use super::{App, Tab};
use crate::clipboard::Clipboard;
use crate::document::Document;
use crate::lesson::{self, Given};
use crate::rehearsal::{self, Asked, Rehearsed, Running, Seen, Staged, bars};
use crate::teacher::{self, Answer, Caller, Draft, Purpose, Rehearsing};
use eframe::egui;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// The network and the drives a rehearsing copy has: none.
struct Nowhere;

/// What a copy is told of what it never does, having reached for it.
fn never(what: &'static str) -> String {
    bars(what);
    format!("A lesson being rehearsed doesn't reach {what}.")
}

impl crate::wifi::Network for Nowhere {
    fn get(&self, _: &str, _: &str, _: Duration) -> Result<crate::wifi::Answer, String> {
        Err(never("a machine"))
    }

    fn post(&self, _: &str, _: &str, _: &crate::wifi::Asked, _: Duration) -> Result<crate::wifi::Answer, String> {
        Err(never("a machine"))
    }

    fn answering(&self, _: &AtomicBool) -> Vec<String> {
        Vec::new()
    }
}

impl crate::drives::Drives for Nowhere {
    fn plugged(&self) -> Vec<crate::drives::Drive> {
        Vec::new()
    }

    fn mounted(&self) -> String {
        String::new()
    }

    fn eject(&self, _: &crate::drives::Drive) -> Result<(), String> {
        Err(never("a drive"))
    }
}

/// What's picked, by where each object is among the rest.
fn places(document: &Document) -> Vec<usize> {
    (document.selection().iter())
        .filter_map(|id| document.design.objects.iter().position(|object| object.id == *id))
        .collect()
}

/// What an agent is told a design has, after `lead`; with the picture
/// it's told by, where there's one, put with the answer.
fn told(objects: &[Seen], picture: Option<Vec<u8>>, caller: &Caller, lead: &str) -> String {
    let listed = rehearsal::listed(objects);
    // (What the picture can't show: it has only what's on top.)
    let laid = match objects.iter().any(|object| object.over.is_some()) {
        true => {
            " A part said to be laid over another sews on top of it, twice as thick: unless it's a small detail or \
             what the lesson is about, put that right with `from`, the parts drawn side by side."
        }
        false => "",
    };
    match picture {
        Some(png) => {
            caller.picture(png);
            format!(" {lead}, as the picture with this answer shows: {listed}.{laid}")
        }
        None => format!(" {lead}: {listed}.{laid}"),
    }
}

/// What a failure is, apart from what's listed with it: a control that
/// isn't there is told with what's there once, and is the same failure
/// the second time, told without.
fn gist(why: &str) -> &str {
    why.split(" What's ").next().unwrap_or(why)
}

impl App {
    // --- for a copy -------------------------------------------------------------------

    /// The window as it is, for a copy of the app to rehearse a lesson
    /// on: the design in front with what isn't saved of it, what's
    /// picked, the tools, how the cloth is looked at, the window's
    /// size, and the settings with where they're kept taken out.
    pub fn staged(&self, ctx: &egui::Context) -> Staged {
        let tab = &self.tabs[self.current];
        Staged {
            design: tab.document.design.clone(),
            picked: places(&tab.document),
            tools: self.tools.staged(),
            settings: self.settings.apart(),
            menu_bar: self.menu_bar,
            view: self.view,
            looked: tab.canvas.looked(),
            clean: self.clean,
            size: ctx.viewport_rect().size(),
            pixels_per_point: ctx.native_pixels_per_point().unwrap_or(ctx.pixels_per_point()),
            theme: ctx.theme(),
            os: ctx.os(),
            listed: self.teacher.listed,
            pictures: self.teacher.pictures.clone(),
        }
    }

    /// A copy of the app to rehearse a lesson on: the staged design in
    /// its one tab, a design of no file; settings kept nowhere; and
    /// nothing to reach outside with. Whatever asks the person, prints,
    /// sends, or takes a file away refuses, and says it was reached for.
    pub(crate) fn rehearsing(ctx: &egui::Context, staged: &Staged) -> App {
        let mut app = App::new(ctx, staged.settings.clone(), staged.menu_bar);
        // (A copy rehearses nothing itself; and has no update to see to.)
        app.rehearsal.on = false;
        app.update_settled = true;
        // (What its agent was last told is on the screen isn't listed
        // by the copy a second time.)
        app.teacher.listed = staged.listed;
        app.discards = |_| Err(never("the Trash"));
        app.reveals = |_| Err(never("the file manager"));
        app.export_folder = |_| {
            bars("a dialog");
            None
        };
        app.export_archive = |_, _| {
            bars("a dialog");
            None
        };
        app.import_file = |_| {
            bars("a dialog");
            None
        };
        app.template_file = |_, _| {
            bars("a dialog");
            None
        };
        app.adds_extension = || {
            bars("a dialog");
            None
        };
        app.template_print = |_, _| Err(never("a printer"));
        app.worksheet_print = |_, _| Err(never("a printer"));
        app.send_means = crate::send::Means {
            network: Arc::new(Nowhere),
            drives: Arc::new(Nowhere),
            files: |_| {
                bars("a dialog");
                Vec::new()
            },
        };
        app.clipboard = Clipboard::Handed(None);
        // The design, in the one tab, as it's looked at.
        let mut document = Document::of(staged.design.clone());
        let picked: Vec<_> = (staged.picked.iter())
            .filter_map(|place| document.design.objects.get(*place).map(|object| object.id))
            .collect();
        document.select(&picked);
        let mut tab = Tab::of(document);
        tab.canvas.look_as(staged.looked);
        app.tabs = vec![tab];
        (app.current, app.at_home, app.spare) = (0, false, false);
        (app.view, app.clean) = (staged.view, staged.clean);
        app.tools.stage(&staged.tools);
        // (The pictures a lesson lays: in memory, with no file to read.)
        app.teacher.pictures = staged.pictures.clone();
        app
    }

    /// Draws the app, with no window to draw it in: a rehearsing copy,
    /// or a test's own frames.
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        self.show(ui);
        self.teacher.showing = false;
    }

    /// Hands a copy the whole of a lesson, however many steps it has:
    /// in as many calls as it takes.
    pub(crate) fn teach_whole(&mut self, whole: &Value) -> Vec<Receiver<Answer>> {
        let steps = (whole.get("steps").and_then(Value::as_array).cloned()).unwrap_or_default();
        let parts: Vec<&[Value]> = steps.chunks(lesson::MOST_STEPS_A_CALL).collect();
        let mut calls = Vec::new();
        for (at, part) in parts.iter().enumerate() {
            let mut call = json!({"steps": part});
            if at == 0 {
                call["title"] = whole.get("title").cloned().unwrap_or(Value::Null);
            }
            if at + 1 < parts.len() {
                call["more"] = json!(true);
            }
            calls.push(self.teach(call));
        }
        calls
    }

    // --- a rehearsal begun ----------------------------------------------------------------

    /// How many rehearsals have been begun. (For a test.)
    pub fn rehearsals(&self) -> usize {
        self.teacher.rehearsals
    }

    /// Whether a lesson is being rehearsed that the person is told of:
    /// one of its own, or a draft. (Steps that join a lesson being
    /// shown are rehearsed behind it, with nothing said.)
    pub fn preparing(&self) -> bool {
        (self.teacher.rehearsing.as_ref()).is_some_and(|rehearsing| !matches!(rehearsing.purpose, Purpose::Join(_)))
    }

    /// Has a lesson rehearsed, its call waiting meanwhile. `staged`:
    /// the window as it was when the lesson these steps join began;
    /// none, for a lesson of its own, which is rehearsed from the
    /// window as it is. `whole`: the whole of a picture's plan, where
    /// the call shows a part of one.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn rehearse(
        &mut self,
        purpose: Purpose,
        given: Given,
        raw: Value,
        panels: Option<u64>,
        caller: Caller,
        staged: Option<Arc<Staged>>,
        whole: Option<Vec<Value>>,
    ) {
        let ctx = self.teacher.ctx.clone();
        let tab = self.tabs[self.current].id;
        let staged = staged.unwrap_or_else(|| Arc::new(self.staged(&ctx)));
        let given_steps = given.steps.iter().map(|step| step.given.clone());
        let (steps, before): (Vec<Value>, usize) = match (purpose, &self.teacher.lesson) {
            // (The whole of a picture's plan, whatever part of it the
            // call shows.)
            (Purpose::Fresh, _) if whole.is_some() => (whole.clone().unwrap_or_default(), 0),
            (Purpose::Join(before), Some(open)) => {
                let shown = open.steps.iter().take(before).map(|step| step.given.clone());
                (shown.chain(given_steps).collect(), before)
            }
            _ => (given_steps.collect(), 0),
        };
        if purpose == Purpose::Fresh {
            self.tell_from(tab);
        }
        // (A picture's plan is given two seconds a step more.)
        let longer = match &whole {
            Some(whole) => Duration::from_secs(2 * whole.len() as u64),
            None => Duration::ZERO,
        };
        let asked = Asked {
            staged: staged.clone(),
            lesson: json!({"title": given.title, "steps": steps}),
            before,
            longer,
        };
        self.teacher.rehearsals += 1;
        self.teacher.rehearsing = Some(Rehearsing {
            running: Running::start(asked, &self.rehearsal),
            purpose,
            given,
            raw,
            panels,
            caller,
            tab,
            staged,
            whole,
        });
        ctx.request_repaint();
    }

    /// From here on, what an agent is told is new on a design is told
    /// against the design as it is now, where nothing has been told of
    /// it yet.
    pub(super) fn tell_from(&mut self, tab: u64) {
        if self.teacher.told.as_ref().is_some_and(|(of, _)| *of == tab) {
            return;
        }
        if let Some(there) = self.tabs.iter().find(|there| there.id == tab) {
            self.teacher.told = Some((tab, rehearsal::seen(&there.document.design)));
        }
    }

    /// What steps tried out of sight were seen to leave, as their
    /// caller is told of it: said, with the picture, where it's another
    /// thing than the agent was last told the design has.
    pub(super) fn whats_new(&mut self, tab: u64, seen: &Rehearsed, caller: &Caller, lead: &str) -> String {
        let last = (self.teacher.told.as_ref()).filter(|(of, _)| *of == tab);
        if last.is_some_and(|(_, last)| !rehearsal::differs(&seen.objects, last)) {
            return String::new();
        }
        self.teacher.told = Some((tab, seen.objects.clone()));
        told(&seen.objects, seen.picture.clone(), caller, lead)
    }

    /// What a design has now, as a lesson's caller is told of it once
    /// the lesson was shown: said, with a picture, where something was
    /// drawn, moved, resized, renamed or taken away since the agent was
    /// last told.
    pub(super) fn whats_there(&mut self, tab: u64, caller: &Caller) -> String {
        let Some(there) = self.tabs.iter().find(|there| there.id == tab) else {
            return String::new();
        };
        let objects = rehearsal::seen(&there.document.design);
        let last = (self.teacher.told.as_ref()).filter(|(of, _)| *of == tab);
        if last.is_none_or(|(_, last)| !rehearsal::differs(&objects, last)) {
            return String::new();
        }
        let picture = rehearsal::picture(&there.document.design, &there.document.plan);
        self.teacher.told = Some((tab, objects.clone()));
        told(&objects, picture, caller, "The design now has")
    }

    /// Whether the window is another thing than it was staged as: not
    /// that design in front, or its objects, what's picked, the tool
    /// in hand or how the cloth is looked at changed since.
    fn changed_since(&self, staged: &Staged, tab: u64) -> bool {
        if !self.at_work() || self.tabs[self.current].id != tab {
            return true;
        }
        let document = &self.tabs[self.current].document;
        document.design != staged.design
            || places(document) != staged.picked
            || self.tools.in_hand() != staged.tools.in_hand
            || self.settings.look != staged.settings.look
            || self.view != staged.view
    }

    // --- a rehearsal over -------------------------------------------------------------------

    /// Sees to the lesson being rehearsed: each frame, and while the
    /// window isn't drawn.
    pub(crate) fn tend_rehearsal(&mut self, ctx: &egui::Context) {
        let Some(rehearsing) = self.teacher.rehearsing.take() else {
            return;
        };
        // The Agent panel's own teacher's, whose turn is over (stopped
        // by the person, or ended): its copy is ended at once, and
        // nothing of its lesson is shown.
        if rehearsing.panels.is_some() && !self.panels.assistant.teachers_turn() {
            let _ = rehearsing.caller.send(Err(
                "The teacher's turn has ended while its lesson was being prepared: nothing of it was shown.".into(),
            ));
            return;
        }
        let joins = matches!(rehearsing.purpose, Purpose::Join(_));
        let open = (self.teacher.lesson.as_ref()).is_some_and(|lesson| lesson.tab == rehearsing.tab);
        if joins && !open {
            let _ = rehearsing.caller.send(Ok(ENDED_FIRST.into()));
            return;
        }
        let Some(result) = rehearsing.running.over(&self.rehearsal.clock) else {
            self.teacher.rehearsing = Some(rehearsing);
            ctx.request_repaint_after(Duration::from_millis(40));
            return;
        };
        // (Not in the middle of something the person is doing with the
        // button held: once they've let go.)
        if !joins && !teacher::acting() && ctx.input(|input| input.pointer.any_down()) {
            self.teacher.rehearsing = Some(rehearsing);
            ctx.request_repaint();
            return;
        }
        self.rehearsed(rehearsing, result);
        ctx.request_repaint();
    }

    /// Steps that were to join a lesson, still being rehearsed as the
    /// lesson closes: their call is told so, plainly.
    pub(super) fn joins_no_more(&mut self, tab: u64) {
        let theirs =
            |rehearsing: &mut Rehearsing| matches!(rehearsing.purpose, Purpose::Join(_)) && rehearsing.tab == tab;
        if let Some(rehearsing) = self.teacher.rehearsing.take_if(theirs) {
            let _ = rehearsing.caller.send(Ok(ENDED_FIRST.into()));
        }
    }

    fn rehearsed(&mut self, rehearsing: Rehearsing, result: Option<Rehearsed>) {
        let Rehearsing {
            purpose,
            mut given,
            raw,
            panels,
            mut caller,
            tab,
            staged,
            whole,
            ..
        } = rehearsing;
        // (What the copy listed of its screen, the agent has been told.)
        if let Some(listed) = result.as_ref().and_then(|result| result.listed) {
            self.teacher.listed = Some(listed);
        }
        // What it found: a step that can't be shown, after so many that
        // can; or every step carried out. (Anything else is no
        // rehearsal.)
        let failed = (result.as_ref()).and_then(|result| Some((result.shown, result.failed.clone()?)));
        let passed = (result.as_ref()).is_some_and(|result| result.failed.is_none() && result.reached.is_none());
        let mut seen = result.filter(|_| passed);
        // The whole of a picture's plan was tried, and these steps are
        // the first of it: a part that can't be drawn shows nothing of
        // it; and where every part can, the answer has the whole
        // drawing to look at.
        if let Some(whole) = &whole {
            if let Some((shown, why)) = &failed
                && !self.changed_since(&staged, tab)
            {
                let part = whole.get(*shown).and_then(|step| step["part"]["n"].as_u64());
                let which = match part {
                    Some(0) | None => "A step of the drawing".to_string(),
                    Some(n) => format!("The drawing of part {n}"),
                };
                let _ = caller.send(Err(format!(
                    "{which} can't be carried out: {why} That was found out of sight, trying the whole picture before showing any of it. Nothing has been shown, and the design is as it was. Read the picture again                      more simply (reference_shapes with a lower `most`, or fewer `colors`) and give the new plan; or                      draw it with steps of your own."
                )));
                return;
            }
            if let Some(tried) = seen.take() {
                self.teacher.told = Some((tab, tried.objects.clone()));
                let left = told(
                    &tried.objects,
                    tried.picture.clone(),
                    &caller,
                    "The whole drawing was tried out of sight, and every part can be drawn. Once all of it is shown the design has",
                );
                caller = caller.noted(left.trim());
            }
        }
        let said = |what: Answer| {
            let _ = caller.send(what);
        };
        if passed {
            self.teacher.refused_last = None;
        }
        // The very same failure as the last rehearsal's: the lesson is
        // shown, and the window judges.
        let again = (failed.as_ref()).is_some_and(|(_, why)| self.teacher.refused_last.as_deref() == Some(gist(why)));
        let found = "That was found out of sight, trying the lesson before showing it";
        if let Purpose::Join(before) = purpose {
            // A step that failed in the window since, after its call
            // was answered, is told first.
            if let Some(why) = self.untold() {
                return said(Err(why));
            }
            return match failed.filter(|(shown, _)| *shown >= before && !again) {
                // A step of these can't be shown.
                Some((shown, why)) => {
                    self.teacher.refused_last = Some(gist(&why).to_string());
                    let step = shown + 1;
                    if shown == before {
                        // (More is still expected of its agent.)
                        let now = self.teacher.last;
                        if let Some(lesson) = &mut self.teacher.lesson {
                            lesson.more = lesson.more.map(|_| now);
                        }
                        return said(Err(format!(
                            "{why} {found}, behind the steps being shown, which go on. None of the steps just given was \
                             taken: put the step right and send them again, from step {step} on."
                        )));
                    }
                    given.steps.truncate(shown - before);
                    given.more = true;
                    self.join(given, false, None, None);
                    let showing = match shown - before {
                        1 => format!("Step {shown} is being shown now"),
                        _ => format!("Steps {} to {shown} are being shown now", before + 1),
                    };
                    said(Err(format!(
                        "{why} {found}, behind the steps being shown. {showing}, where the others end, and the lesson \
                         waits for the rest: put the step right and call teach again with only the steps from step \
                         {step} on."
                    )))
                }
                // Every step can be; or it's one of those before that
                // can't, which the window has shown or will judge; or
                // there was no rehearsal.
                None => {
                    if again {
                        self.teacher.refused_last = None;
                    }
                    self.join(given, false, Some(caller), seen.as_ref());
                }
            };
        }
        if self.changed_since(&staged, tab) {
            return said(Err(
                "The design, what's picked, the tool in hand or how the cloth is looked at changed while the lesson was \
                 being prepared. None of it was shown: read the design again, and give the lesson again if it still fits."
                    .into(),
            ));
        }
        if purpose == Purpose::Draft {
            return match (failed, seen) {
                (Some((shown, why)), _) => {
                    let done = match shown {
                        0 => "None of its steps could be carried out before that one".to_string(),
                        1 => "Step 1 can be carried out".to_string(),
                        shown => format!("Steps 1 to {shown} can be carried out"),
                    };
                    said(Err(format!(
                        "{why} That was found out of sight, in the draft: nothing has been shown, and the design is as \
                         it was. {done}. Put the step right and draft the whole lesson again."
                    )))
                }
                (None, Some(seen)) => {
                    let steps = match given.steps.len() {
                        1 => "The 1 step can be carried out".to_string(),
                        count => format!("All {count} steps can be carried out"),
                    };
                    let left = told(
                        &seen.objects,
                        seen.picture.clone(),
                        &caller,
                        "Once it's shown the design has",
                    );
                    self.teacher.draft = Some(Draft {
                        given,
                        raw,
                        panels,
                        tab,
                        staged,
                    });
                    said(Ok(format!(
                        "{steps}: the draft was tried out of sight, on a copy of the design. Nothing has been shown yet, \
                         and the design is as it was.{left} To show the lesson as drafted, call teach with \
                         {{\"show_draft\": true}} and nothing else; to change it, draft it again."
                    )))
                }
                (None, None) => said(Err(
                    "The draft couldn't be tried out of sight this time: the rehearsal didn't finish. Nothing has been \
                     shown. Draft it again, or give the steps without `draft` to have them shown as they're given."
                        .into(),
                )),
            };
        }
        match failed.filter(|_| !again) {
            Some((shown, why)) => {
                self.teacher.refused_last = Some(gist(&why).to_string());
                if shown == 0 {
                    return said(Err(format!(
                        "{why} {found}. None of the lesson has been shown, and the design is as it was. Put the step \
                         right and give the whole lesson again."
                    )));
                }
                // The steps before it are shown, as a lesson with more
                // to come.
                given.steps.truncate(shown);
                given.more = true;
                self.begin(given, panels, None, Some(staged), None);
                let showing = match shown {
                    1 => "Step 1 is being shown now".to_string(),
                    shown => format!("Steps 1 to {shown} are being shown now"),
                };
                let step = shown + 1;
                said(Err(format!(
                    "{why} {found}. {showing}, and the lesson waits for the rest: put the step right and call teach \
                     again with only the steps from step {step} on (with `more` again while still more follow); they \
                     join where these end."
                )))
            }
            None => {
                if again {
                    self.teacher.refused_last = None;
                }
                self.begin(given, panels, Some(caller), Some(staged), seen.as_ref());
            }
        }
    }

    /// `teach` with `show_draft`, or the drafted steps given again: the
    /// lesson drafted last is shown as it was drafted, with no second
    /// rehearsal; where it's still the window it was drafted for.
    pub(super) fn show_draft(&mut self, draft: Option<Draft>, caller: Caller) {
        let Some(draft) = draft.filter(|draft| !self.changed_since(&draft.staged, draft.tab)) else {
            let _ = caller.send(Err(
                "There's no draft to show: none was made for this design, or the design, what's picked, the tool in hand \
                 or how the cloth is looked at has changed since, or another call came in between. To go on, draft \
                 afresh, or give the steps without `draft`."
                    .into(),
            ));
            return;
        };
        self.tell_from(draft.tab);
        self.begin(draft.given, draft.panels, Some(caller), Some(draft.staged), None);
    }
}

/// What steps that were to join a lesson are told where the lesson
/// ended first.
const ENDED_FIRST: &str = "The lesson ended before those steps were shown: they weren't taken, and there's nothing more to \
                           do with them. Don't call again unless the person asks.";
