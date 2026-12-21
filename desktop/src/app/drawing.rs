//! Lessons that draw a picture, in the app: a picture read into a plan
//! (`reference_shapes`), the plan made the steps `teach` shows where
//! it's given `reference_drawing`, each part looked at once it's drawn,
//! and the picture shown early, before a lesson has laid it. What a
//! picture's file may be and how its parts and plan are made is
//! [`crate::drawing`]'s.

use super::App;
use crate::drawing::{self, Asked, Ground, Picture, Plan};
use crate::lesson::PartMark;
use crate::teacher::{Early, Lesson, State};
use crate::threads;
use broidy_engine::geom::{Rect, pt};
use broidy_engine::model::{Design, Image, ObjectId};
use serde_json::{Value, json};

/// How far a part's box may be from the one planned, as a share of its
/// longer side: and no less than the first of [`OFF`] nor more than the
/// second, mm.
const OFF_SHARE: f64 = 0.05;
const OFF: (f64, f64) = (0.3, 1.2);

/// What a call that gives a picture's plan comes to, beside its steps.
pub(super) struct Drawing {
    /// What's left of the plan after this call, as its answer says it.
    pub left: String,
    /// The whole plan from where this call takes it up, each step as
    /// `teach` takes one: what's rehearsed before any of it is shown.
    pub whole: Vec<Value>,
    /// The call has steps of the agent's own after the plan's.
    pub own: bool,
}

impl App {
    // --- the picture read -------------------------------------------------------------

    /// Reads a picture into its parts and a plan, as `reference_shapes`
    /// was called by an agent from outside: what it's answered. The
    /// design isn't changed.
    pub fn reference_shapes(&mut self, asked: Value) -> Result<String, String> {
        self.shapes(asked, false)
    }

    /// The same, as the Agent panel's own teacher calls it: the picture
    /// is shown early, where it will be laid.
    pub fn reference_shapes_from_the_panel(&mut self, asked: Value) -> Result<String, String> {
        self.shapes(asked, true)
    }

    fn shapes(&mut self, args: Value, teachers: bool) -> Result<String, String> {
        let asked = drawing::asked(&args)?;
        let picture = match &asked.path {
            Some(path) => Some(drawing::door(path)?),
            None => None,
        };
        self.shapes_of(&asked, picture, teachers)
    }

    /// The same, with the picture's file read already (off the window's
    /// thread, by whoever takes the call: see [`drawing::door`]).
    pub(crate) fn shapes_of(
        &mut self,
        asked: &Asked,
        picture: Option<Picture>,
        teachers: bool,
    ) -> Result<String, String> {
        if !self.at_work() {
            return Err(
                "Broidy is showing its start screen, not a design: a picture is read for the design it's to be drawn \
                 on. Ask the person to open one, or start one with new_design."
                    .into(),
            );
        }
        let tab = self.tabs[self.current].id;
        let design = self.lessons_design();
        // Where it lies, or will: a picture laid on the design is read
        // where it is; a file's, where Reference Image… would lay it
        // (and where it's laid already, there).
        let (raster, place, laid) = match (&picture, asked.reference) {
            (Some(picture), _) => {
                let raster = drawing::decoded(&picture.bytes, &picture.path.display().to_string())?;
                let there = (design.references.iter()).find(|reference| {
                    !reference.hidden
                        && (design.image(reference.image)).is_some_and(|image| image.data() == picture.bytes.as_slice())
                });
                match there {
                    Some(there) => (raster, there.place, Some(there.id.0)),
                    None => {
                        let place = drawing::place_in((design.hoop.width, design.hoop.height), &raster);
                        (raster, place, None)
                    }
                }
            }
            (None, Some(id)) => {
                let found = (design.references.iter())
                    .find(|reference| reference.id.0 == id)
                    .and_then(|reference| Some((reference, design.image(reference.image)?)));
                let Some((reference, image)) = found else {
                    return Err(format!(
                        "There's no reference picture {id} on this design: get_design lists the ones there are, each \
                         with its id. (A picture that isn't laid yet is read from its file, with `path`.)"
                    ));
                };
                let raster = drawing::decoded(image.data(), &format!("Reference picture {id}"))?;
                (raster, reference.place, Some(id))
            }
            (None, None) => return Err("No picture was named.".into()),
        };
        let read = drawing::look(&raster, place, &asked.reading)?;
        let chart = self.settings.thread_chart().to_string();
        let own = self.settings.own_chart(&chart).map(|own| own.threads.clone());
        let listed: &[threads::Thread] = match &own {
            Some(own) => own,
            None => threads::threads_of(&chart),
        };
        let ground = Ground {
            tab,
            place,
            laid,
            threads: listed,
        };
        let id = crate::lessons::new_id().chars().take(8).collect::<String>();
        let (plan, answer) = drawing::planned(id, &ground, picture.as_ref(), &read);
        if let Some(picture) = picture {
            // Shown early for the panel's teacher, where it isn't laid
            // and no lesson is open on the design.
            let open = (self.teacher.lesson.as_ref()).is_some_and(|lesson| lesson.tab == tab);
            if teachers && laid.is_none() && !open {
                self.teacher.early = Some(Early {
                    tab,
                    image: Image::new(picture.name.clone(), picture.bytes.to_vec()),
                    place,
                    turn: false,
                });
            }
            self.hold_picture(picture);
        }
        self.teacher.plan = Some(plan);
        self.teacher.ctx.request_repaint();
        Ok(answer.to_string())
    }

    /// Holds a picture that's been read: the last few are kept.
    pub(crate) fn hold_picture(&mut self, picture: Picture) {
        let held = &mut self.teacher.pictures;
        held.retain(|had| had.path != picture.path);
        held.push(picture);
        if held.len() > drawing::MOST_HELD {
            held.remove(0);
        }
    }

    /// The pictures that have been read, by their files' paths.
    pub(super) fn pictures_read(&self) -> Vec<std::path::PathBuf> {
        (self.teacher.pictures.iter())
            .map(|picture| picture.path.clone())
            .collect()
    }

    /// The plan made last. (For a test.)
    pub fn drawing_plan(&self) -> Option<&Plan> {
        self.teacher.plan.as_ref()
    }

    /// The same, to change. (For a test: a plan that's been spoiled.)
    pub fn drawing_plan_mut(&mut self) -> Option<&mut Plan> {
        self.teacher.plan.as_mut()
    }

    // --- the picture shown early ------------------------------------------------------

    /// Where the picture shown early lies on the design in front, mm:
    /// left, top, right, bottom. None: none is shown there.
    pub fn early_picture(&self) -> Option<[f64; 4]> {
        let early = self.early_here()?;
        let (from, to) = (early.place.apply(pt(0.0, 0.0)), early.place.apply(pt(1.0, 1.0)));
        Some([from.x, from.y, to.x, to.y])
    }

    fn early_here(&self) -> Option<&Early> {
        let here = self.tabs.get(self.current)?.id;
        self.teacher.early.as_ref().filter(|early| early.tab == here)
    }

    /// Sees to the picture shown early, a frame at a time: `turn` is
    /// whether the Agent panel's teacher is at work. It goes once that
    /// turn is over with no lesson open or being prepared, and when its
    /// design is closed.
    pub fn tend_early_picture(&mut self, turn: bool) {
        let Some(early) = &mut self.teacher.early else {
            return;
        };
        early.turn |= turn;
        let tab = early.tab;
        let open = self.tabs.iter().any(|there| there.id == tab);
        let lesson =
            (self.teacher.lesson.as_ref()).is_some_and(|lesson| lesson.tab == tab) || self.teacher.rehearsing.is_some();
        if !open || (early.turn && !turn && !lesson) {
            self.teacher.early = None;
        }
    }

    /// Has the cloth in front show the picture that's shown early, or
    /// none: before it's drawn.
    pub(crate) fn show_early(&mut self) {
        let shown = self.early_here().map(|early| (early.image.clone(), early.place));
        if let Some(tab) = self.tabs.get_mut(self.current) {
            tab.canvas.early = shown;
        }
    }

    /// The picture shown early, for what's read of pictures to be kept.
    pub(crate) fn early_image(&self) -> Option<&Image> {
        self.teacher.early.as_ref().map(|early| &early.image)
    }

    // --- a picture laid by a lesson ---------------------------------------------------

    /// Reference Image… pressed by the teacher's own hand: with the
    /// picture its step names, one that's been read, the picture is laid
    /// from memory, as the row lays one (true); else nothing is done
    /// here.
    pub(crate) fn lesson_lays(&mut self) -> bool {
        if !crate::teacher::acting() {
            return false;
        }
        let Some(file) = self.teacher.file.take() else {
            return false;
        };
        let Some(picture) = (self.teacher.pictures.iter()).find(|picture| picture.path == file) else {
            self.teacher.refused = Some(format!(
                "{} isn't a picture that's been read: reference_shapes reads one.",
                file.display()
            ));
            return true;
        };
        let (name, bytes) = (picture.name.clone(), picture.bytes.to_vec());
        let tab = &mut self.tabs[self.current];
        if let Err(why) = tab.document.add_reference(&name, bytes) {
            self.teacher.refused = Some(format!("The picture couldn't be laid: {why}"));
            return true;
        }
        // (The real one is there now, where the early one was shown.)
        let here = tab.id;
        if self.teacher.early.as_ref().is_some_and(|early| early.tab == here) {
            self.teacher.early = None;
        }
        true
    }

    // --- the plan made steps ----------------------------------------------------------

    /// What `teach` was called with, where it gives a picture's plan
    /// (`reference_drawing`): the plan's steps from where the lesson has
    /// it, as many as there are captions for, each caption on its step,
    /// as a call of steps. Otherwise as it was.
    pub(super) fn drawn_out(&mut self, raw: Value) -> Result<(Value, Option<Drawing>), String> {
        let Some(asked) = raw.get("reference_drawing").filter(|asked| !asked.is_null()).cloned() else {
            return Ok((raw, None));
        };
        let form = "`reference_drawing` is {\"id\": the plan's id, as reference_shapes answered it, \"captions\": [one short \
                    sentence a step]}.";
        let lesson = raw.as_object().ok_or(form)?;
        let given = |name: &str| {
            lesson
                .get(name)
                .filter(|value| !value.is_null() && **value != json!(false))
        };
        for other in ["from", "show_draft", "stop"] {
            if given(other).is_some() {
                return Err(format!(
                    "`reference_drawing` shows a picture's plan, and isn't given with `{other}`: nothing was taken. To \
                     draw a part again, give `from_part` inside `reference_drawing`."
                ));
            }
        }
        let id = asked.get("id").and_then(Value::as_str).ok_or(form)?;
        let here = self.tabs[self.current].id;
        let Some(plan) = self.teacher.plan.as_ref().filter(|plan| plan.id == id) else {
            return Err(format!(
                "There's no plan \"{id}\": a picture's plan is the one reference_shapes answered last (another reading \
                 takes its place, and so does starting Broidy again). Call reference_shapes again, and give the `id` it \
                 answers."
            ));
        };
        if plan.tab != here {
            return Err(
                "That plan was made on another design: call reference_shapes again with this one in front, and give \
                 the `id` it answers."
                    .into(),
            );
        }
        let Some(captions) = asked.get("captions").and_then(Value::as_array) else {
            return Err(format!("`captions` is a list of sentences, one for each step. {form}"));
        };
        if captions.is_empty() {
            return Err(
                "`captions` is empty: give at least one, a short sentence for each step in order, a few a call.".into(),
            );
        }
        let mut said: Vec<&str> = Vec::new();
        for (at, caption) in captions.iter().enumerate() {
            match caption.as_str().map(str::trim).filter(|caption| !caption.is_empty()) {
                Some(caption) => said.push(caption),
                None => {
                    return Err(format!(
                        "Caption {} is empty: each is the one short sentence the person reads while its step is done.",
                        at + 1
                    ));
                }
            }
        }
        let from_part = match asked.get("from_part").filter(|part| !part.is_null()) {
            None => None,
            Some(part) => Some(
                (part.as_u64().filter(|part| *part >= 1))
                    .ok_or("`from_part` is a part's number, from 1, as reference_shapes numbers them.")?
                    as usize,
            ),
        };
        // Where the plan is taken up: at the part asked for; else after
        // the last of its steps the open lesson has (or, where one
        // couldn't be shown, at that one); else at its beginning.
        let open = (self.teacher.lesson.as_ref()).filter(|lesson| lesson.tab == here);
        let stopped = open.is_some_and(|lesson| lesson.state == State::Stopped);
        let of_plan = |step: &crate::lesson::Step| step.part.clone().filter(|mark| mark.plan == id);
        let had = |lesson: &Lesson, upto: usize| -> Option<usize> {
            (lesson.steps.iter().take(upto))
                .filter_map(of_plan)
                .map(|mark| mark.k + 1)
                .max()
        };
        let mut from_step = None;
        let start = match (from_part, open) {
            (Some(n), open) => {
                let Some(begins) = plan.begins(n) else {
                    return Err(format!(
                        "The plan draws no part {n}: its parts are {}.",
                        (plan.parts.iter())
                            .map(|part| part.n.to_string())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                };
                // (In the open lesson, where it has that part's first
                // step: the lesson is taken back to there.)
                if let Some(lesson) = open.filter(|_| !stopped) {
                    let at = (lesson.steps.iter()).position(|step| of_plan(step).is_some_and(|mark| mark.k == begins));
                    match at {
                        Some(at) => from_step = Some(at + 1),
                        None if had(lesson, lesson.steps.len()).is_some_and(|next| next == begins) => {}
                        None if lesson.more.is_some() || lesson.acting() => {
                            return Err(format!(
                                "The open lesson doesn't have part {n} as this plan draws it, so there's nothing of it \
                                 to draw again: nothing was taken. Leave `from_part` out to go on where the lesson is."
                            ));
                        }
                        None => {}
                    }
                }
                begins
            }
            (None, Some(lesson)) if stopped => match lesson.steps.get(lesson.shown).and_then(of_plan) {
                Some(mark) => mark.k,
                None => had(lesson, lesson.shown).unwrap_or(0),
            },
            (None, Some(lesson)) => had(lesson, lesson.steps.len()).unwrap_or(0),
            (None, None) => 0,
        };
        let takes = plan.captioned(start);
        if takes.is_empty() {
            return Err(
                "None are left: every step of this plan has its caption already, and nothing was taken. Go on with \
                 steps of your own, or sum up."
                    .into(),
            );
        }
        if said.len() > takes.len() {
            return Err(format!(
                "This call has {} captions and {} ({}): none was taken. Give that many at the most.",
                said.len(),
                match takes.len() {
                    1 => "1 is left".to_string(),
                    count => format!("{count} are left"),
                },
                match plan.left(start) {
                    left if left.is_empty() => "the step that lays the picture".to_string(),
                    left => format!("for {left}"),
                },
            ));
        }
        let all = said.len() == takes.len();
        if given("draft").is_some() && !all {
            return Err(format!(
                "`draft` tries a whole lesson out of sight: give all {} captions with it, or leave it out (the whole \
                 picture is tried out of sight before any of it is shown in any case).",
                takes.len()
            ));
        }
        let mut own: Vec<Value> = match lesson.get("steps").filter(|steps| !steps.is_null()) {
            None => Vec::new(),
            Some(steps) => steps.as_array().cloned().ok_or("`steps` is a list of steps.")?,
        };
        // (The mark of a picture's part is the app's own to put: these
        // go on with the plan's steps, which are read as the app's, so
        // one that came on a step of the agent's is taken off here.)
        for step in &mut own {
            if let Some(step) = step.as_object_mut() {
                step.remove("part");
            }
        }
        if !own.is_empty() && !all {
            return Err(format!(
                "Steps of your own go after the picture's last captions: this call has {} of the {} that are left, so \
                 none was taken. Give the captions first, and `steps` with the last of them.",
                said.len(),
                takes.len()
            ));
        }
        // The steps: up to the one that takes the last caption given.
        let end = takes[said.len() - 1] + 1;
        let mut captions = said.iter();
        let mut steps: Vec<Value> = Vec::new();
        let mut whole: Vec<Value> = Vec::new();
        for (k, planned) in plan.steps.iter().enumerate().skip(start) {
            let mut step = planned.step.clone();
            if planned.last {
                // (A step past those given is rehearsed with words of
                // no account.)
                let caption = if k < end { captions.next().copied() } else { None };
                step["say"] = json!(caption.unwrap_or("…"));
            }
            if k < end {
                steps.push(step.clone());
            }
            whole.push(step);
        }
        let own_steps = !own.is_empty();
        steps.extend(own.iter().cloned());
        whole.extend(own);
        let left = match all {
            true => String::new(),
            false => {
                let count = takes.len() - said.len();
                format!(
                    "Still to give: {} for {}. Send them in another call with the same `id`: they join where these end.",
                    match count {
                        1 => "1 caption".to_string(),
                        count => format!("{count} captions"),
                    },
                    plan.left(end)
                )
            }
        };
        let mut out = serde_json::Map::new();
        for kept in ["title", "practice", "draft"] {
            if let Some(value) = lesson.get(kept) {
                out.insert(kept.into(), value.clone());
            }
        }
        let more = !all || lesson.get("more").and_then(Value::as_bool).unwrap_or(false);
        out.insert("more".into(), json!(more));
        out.insert("steps".into(), json!(steps));
        if let Some(from) = from_step {
            out.insert("from".into(), json!(from));
        }
        let drawing = Drawing {
            left,
            whole,
            own: own_steps,
        };
        Ok((Value::Object(out), Some(drawing)))
    }

    // --- a part, once it's drawn ------------------------------------------------------

    /// Whether the part of a picture the step just shown finishes came
    /// out as planned: one new object, where its box was planned, and a
    /// line through as many points as were clicked. Why not, where it
    /// didn't.
    pub(super) fn part_drawn(&self, lesson: &Lesson) -> Result<(), String> {
        let Some(mark) = lesson.steps.get(lesson.shown).and_then(|step| step.part.as_ref()) else {
            return Ok(());
        };
        if !mark.last || mark.n == 0 {
            return Ok(());
        }
        let first = part_begins(lesson, lesson.shown);
        let Some(before) = lesson.befores.get(first) else {
            return Ok(());
        };
        let design = &self.tabs[self.current].document.design;
        came_out(mark, &before.design, design).map_err(|what| {
            format!(
                "The drawing of part {n} didn't make the outline that was planned: {what}. The step was taken back, and \
                 the parts before it stay. Read the picture again (reference_shapes with `reference`, now that it's \
                 laid) and go on from this part with `from_part`: {n} in `reference_drawing`; or draw it with steps of \
                 your own, zoomed in closer.",
                n = mark.n
            )
        })
    }

    /// How many points the tool in hand is in the middle of placing on
    /// the cloth in front. (For a test.)
    pub fn placing_points(&self) -> usize {
        self.tabs[self.current].canvas.placing_points()
    }
}

/// Where the part a step is of begins in its lesson: the step itself,
/// unless it goes on with a line begun in a step before it.
pub(super) fn part_begins(lesson: &Lesson, step: usize) -> usize {
    let mut first = step.min(lesson.steps.len().saturating_sub(1));
    while first > 0 && (lesson.steps[first].part.as_ref()).is_some_and(|mark| !mark.first && mark.n > 0) {
        first -= 1;
    }
    first
}

/// Whether what was drawn since `before` is the part `mark` plans.
fn came_out(mark: &PartMark, before: &Design, design: &Design) -> Result<(), String> {
    let had: Vec<ObjectId> = before.objects.iter().map(|object| object.id).collect();
    let new: Vec<_> = (design.objects.iter())
        .filter(|object| !had.contains(&object.id))
        .collect();
    let [object] = new[..] else {
        return Err(match new.len() {
            0 => "nothing new was drawn".to_string(),
            count => format!("{count} objects were drawn where one was planned"),
        });
    };
    if let Some(planned) = mark.bounds {
        let planned = Rect::new(pt(planned[0], planned[1]), pt(planned[2], planned[3]));
        let longer = planned.width().max(planned.height());
        let off = (OFF_SHARE * longer).clamp(OFF.0, OFF.1);
        let b = object.path.tight_bounds();
        let far = [
            b.min.x - planned.min.x,
            b.min.y - planned.min.y,
            b.max.x - planned.max.x,
            b.max.y - planned.max.y,
        ];
        if far.iter().any(|far| far.abs() > off) {
            return Err(format!(
                "what was drawn is {:.1} × {:.1} mm at ({:.1}, {:.1}), where {:.1} × {:.1} mm at ({:.1}, {:.1}) was planned",
                b.width(),
                b.height(),
                b.min.x,
                b.min.y,
                planned.width(),
                planned.height(),
                planned.min.x,
                planned.min.y
            ));
        }
    }
    let closed = mark.draw == "path";
    if closed || mark.draw == "line" {
        let [line] = &object.path.subpaths[..] else {
            return Err(format!("it's {} lines, not one", object.path.subpaths.len()));
        };
        let points = line.segments.len() + usize::from(!line.closed);
        if line.closed != closed || points != mark.points {
            return Err(format!(
                "it's {} line through {points} points, where {} one through {} was planned",
                if line.closed { "a closed" } else { "an open" },
                if closed { "a closed" } else { "an open" },
                mark.points
            ));
        }
    }
    Ok(())
}
