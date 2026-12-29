//! What's likely to go wrong when the design is sewn, as the engine's
//! checks find it, and how each is said: what it is in a few words, and
//! all there is to say of it (what was found, why it matters, what to
//! do about it). They're found a moment after each change to the
//! design, and told in a list that the sign in the window's foot opens.

use crate::document::Document;
use crate::icons::{self, Icon};
use crate::theme::{self, BOLD, MEDIUM, Palette, SEMIBOLD, faded};
use crate::widgets;
use crate::words::{Words, words};
use broidy_engine::checks::{self, Problem, Severity};
use broidy_engine::model::{Design, ObjectId};
use broidy_engine::plan::StitchPlan;
use eframe::egui::{
    self, Align, Color32, CornerRadius, Key, Layout, Modifiers, Rect, Role, Sense, Stroke, Ui, Vec2, WidgetInfo, pos2,
    vec2,
};
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// Something likely to go wrong: said once of an object, however many
/// places of it it's found in.
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub severity: Severity,
    pub problem: Problem,
    /// The object it's about: none, the design as a whole.
    pub object: Option<ObjectId>,
    /// In how many places of the object it was found: the one said is
    /// the worst of them.
    pub places: usize,
}

/// Which of the kinds that are said a problem is, counted from none in
/// the order the words have them, and what's measured of it, as it's
/// said in `words`' language. None: not one that's said (a design
/// drawn off the middle of its hoop is where its drawer put it).
fn said(problem: &Problem, words: &Words) -> Option<(usize, Vec<String>)> {
    let mm = |length: &f64| words.figure(*length, 1);
    let count = |n: &usize| words.number(*n);
    Some(match problem {
        Problem::TooBigForHoop {
            width,
            height,
            hoop_width,
            hoop_height,
        } => (0, vec![mm(width), mm(height), mm(hoop_width), mm(hoop_height)]),
        Problem::OutsideHoop => (1, Vec::new()),
        Problem::LongStitch { length } => (2, vec![mm(length)]),
        Problem::ShortRun { length, .. } => (3, vec![mm(length)]),
        Problem::Dense { thread_per_mm2 } => (4, vec![mm(thread_per_mm2)]),
        Problem::NarrowSatin { width } => (5, vec![mm(width)]),
        Problem::WideSatin { width } => (6, vec![mm(width)]),
        Problem::TinyFill { size } => (7, vec![mm(size)]),
        Problem::TooManyThreads { threads } => (8, vec![count(threads)]),
        Problem::SmallLettering { height } => (9, vec![mm(height)]),
        Problem::NarrowFill { width } => (10, vec![mm(width)]),
        Problem::Gap { width } => (11, vec![mm(width)]),
        Problem::TravelShows { length } => (12, vec![mm(length)]),
        Problem::Knot { stitches } => (13, vec![count(stitches)]),
        Problem::SmallMotif { size } => (14, vec![mm(size)]),
        Problem::ShortStitch { stitches, shortest } => (15, vec![count(stitches), mm(shortest)]),
        Problem::TinyStitches { stitches, mean } => (16, vec![count(stitches), mm(mean)]),
        Problem::Covered => (17, Vec::new()),
        Problem::NoRoomForYarn => (NO_ROOM, Vec::new()),
        Problem::OffCenter { .. } | Problem::Planner(_) => return None,
    })
}

/// The kind after the last the words list: a shape with no room for
/// yarn, whose words are with couching's own.
const NO_ROOM: usize = 18;

/// What a kind of problem is in a few words, and all there is to say
/// of it with what's measured still to fill in.
fn worded(kind: usize, words: &Words) -> (&'static str, &'static str) {
    if kind == NO_ROOM {
        (words.couching.no_room_title, words.couching.no_room)
    } else {
        (words.issue_titles[kind], words.issue_details[kind])
    }
}

/// What's likely to go wrong when a design is sewn, the most serious
/// first: one of a kind for each object, however many places it's found
/// in. `plan` is the design's.
pub fn found(design: &Design, plan: &StitchPlan) -> Vec<Issue> {
    let mut found: Vec<Issue> = Vec::new();
    for issue in checks::check(design, plan) {
        let Some((kind, _)) = said(&issue.problem, words()) else {
            continue;
        };
        // (Said once of an object: the first found is the worst, or as
        // bad as any.)
        let same = (found.iter_mut()).find(|other| {
            other.object == issue.object && said(&other.problem, words()).is_some_and(|(other, _)| other == kind)
        });
        match same {
            Some(same) => same.places += 1,
            None => found.push(Issue {
                severity: issue.severity,
                problem: issue.problem,
                object: issue.object,
                places: 1,
            }),
        }
    }
    found
}

impl Issue {
    /// What it is, in a few words.
    pub fn title(&self) -> &'static str {
        self.title_in(words())
    }

    /// All there is to say of it.
    pub fn detail(&self) -> String {
        self.detail_in(words())
    }

    /// What it is, in the words of a language.
    pub fn title_in(&self, words: &Words) -> &'static str {
        said(&self.problem, words).map_or("", |(kind, _)| worded(kind, words).0)
    }

    /// All there is to say of it, in the words of a language.
    pub fn detail_in(&self, words: &Words) -> String {
        let Some((kind, values)) = said(&self.problem, words) else {
            return String::new();
        };
        let mut detail = worded(kind, words).1.to_string();
        for (place, value) in values.iter().enumerate() {
            detail = detail.replace(&format!("{{{place}}}"), value);
        }
        if self.places > 1 {
            detail.push(' ');
            detail += &(words.found_in_places).replace("{}", &words.number(self.places));
        }
        detail
    }
}

/// How serious the worst of some issues is: none, of none.
pub fn worst<'a>(issues: impl IntoIterator<Item = &'a Issue>) -> Option<Severity> {
    issues.into_iter().map(|issue| issue.severity).min()
}

/// The color an issue's sign is in: red for what can't be sewn, orange
/// for what's likely to come out badly, grey for what's worth knowing.
pub fn ink(severity: Severity, colors: &Palette) -> Color32 {
    match severity {
        Severity::Error => colors.error,
        Severity::Warning => colors.warning,
        Severity::Note => colors.text_secondary,
    }
}

/// How wide and tall the button that asks the agent of an issue is.
const ASK: f32 = 28.0;

/// The finding of a design's issues, off to one side, where it doesn't
/// hold the window up.
#[derive(Default)]
pub struct Check {
    /// The issues being found, and which working out of the design's
    /// stitches they're being found for.
    finding: Option<(u64, Receiver<Vec<Issue>>)>,
}

impl Check {
    /// Has the design's issues found again once it's changed, and
    /// keeps what's found with it. (Not while something's held down: a
    /// design that's being dragged about changes at every drawing.)
    pub fn run(&mut self, ctx: &egui::Context, document: &mut Document) {
        if let Some((planned, found)) = &self.finding {
            match found.try_recv() {
                Ok(issues) => {
                    document.checked(*planned, issues);
                    self.finding = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.finding = None,
            }
        }
        let held = ctx.input(|input| input.pointer.any_down());
        if document.is_checked() || self.finding.is_some() || held {
            return;
        }
        let (design, plan) = (document.design.clone(), document.plan.clone());
        let (sent, finding) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = sent.send(found(&design, &plan));
            ctx.request_repaint();
        });
        self.finding = Some((document.planned(), finding));
    }
}

/// The issues there are to tell of, the most serious first, each with
/// the layer it's about (where it comes in the sewing, and its name):
/// none, the design as a whole. (One about a layer that's gone since
/// isn't told.)
pub fn told(document: &Document) -> Vec<(&Issue, Option<(usize, &str)>)> {
    with_layers(document, document.issues())
}

/// The issues found that were ignored, each with its layer as those
/// told of are (see [`told`]).
pub fn ignored(document: &Document) -> Vec<(&Issue, Option<(usize, &str)>)> {
    with_layers(document, document.ignored_issues())
}

fn with_layers<'a>(document: &'a Document, issues: Vec<&'a Issue>) -> Vec<(&'a Issue, Option<(usize, &'a str)>)> {
    let objects = &document.design.objects;
    (issues.into_iter())
        .filter_map(|issue| match issue.object {
            None => Some((issue, None)),
            Some(id) => {
                let index = objects.iter().position(|object| object.id == id)?;
                Some((issue, Some((index + 1, objects[index].name.as_str()))))
            }
        })
        .collect()
}

/// What was done in the list of issues.
pub enum Listed {
    /// One about a layer was chosen.
    Layer(ObjectId),
    /// The agent is to put one right: which of those told.
    Fix(usize),
    /// The agent is to put every one of those told right, at once.
    FixAll,
    /// One of those told isn't to be told of again.
    Ignore(usize),
    /// One of the ignored is to be told of again.
    Restore(usize),
    /// The sliver one of those told is about is to be filled.
    CloseGap(usize),
    Done,
}

/// The agent there is to ask to put an issue right: what it's called,
/// and whether it's at work (and can't be asked just now).
pub struct Asking<'a> {
    pub agent: &'a str,
    pub busy: bool,
}

/// What a row of the list was pressed for.
#[derive(PartialEq)]
enum Pressed {
    Nothing,
    Row,
    Fix,
    /// Ignore, or of one that's ignored, Restore.
    Ignore,
    CloseGap,
}

/// How tall the buttons under an issue are, and how far under what's
/// said of it.
const ACTION: f32 = 22.0;
const ACTION_UNDER: f32 = 6.0;

/// An issue as an agent is asked to put it right: what's shown in the
/// chat as asked, in the app's language, and what the agent is asked,
/// with what's wrong as the list says it, of which object (`layer`:
/// where it comes in the sewing, and its name) of which design (what
/// the design goes by with the agent, and its title).
pub fn asked_to_fix(issue: &Issue, layer: Option<(usize, &str)>, design: &str, title: &str) -> (String, String) {
    let said = words();
    let mut shown = said.assistant.fix_issue.replace("{issue}", issue.title());
    if let Some((number, name)) = layer {
        shown += &format!(" ({number} · {name})");
    }
    let english = crate::words::Language::English.words();
    let about = match (issue.object, layer) {
        (Some(id), Some((number, name))) => format!(
            "It's about the object {} (\"{name}\"), number {number} in the sewing order, which is selected in the app.",
            id.0
        ),
        _ => "It's about the design as a whole.".to_string(),
    };
    let asked = format!(
        "Fix this issue, which Broidy's checks found in the design {design} (\"{title}\"): {}. {} {about} \
         Change only what it takes to put this one right, then check the design again (check_design) and say in a \
         line or two what you changed. If it can't be put right without changing how the design looks, say what \
         you'd do and ask first.",
        issue.title_in(english),
        issue.detail_in(english),
    );
    (shown, asked)
}

/// Every issue told of (`told`, each with its layer as [`told`] has
/// it), as an agent is asked to put them all right at once: what's shown
/// in the chat as asked, in the app's language, shortly; and what the
/// agent is asked, each issue as the list says it and of which object
/// (or of the design as a whole), of which design (what the design goes
/// by with the agent, and its title), with how it's to go about them.
pub fn asked_to_fix_all(told: &[(&Issue, Option<(usize, &str)>)], design: &str, title: &str) -> (String, String) {
    let shown = words().assistant.fix_these(told.len());
    let english = crate::words::Language::English.words();
    let mut asked = format!(
        "{}, which Broidy's checks found in the design {design} (\"{title}\"):",
        english.assistant.fix_these(told.len())
    );
    for (at, (issue, layer)) in told.iter().enumerate() {
        let about = match (issue.object, layer) {
            (Some(id), Some((number, name))) => format!(
                "It's about the object {} (\"{name}\"), number {number} in the sewing order.",
                id.0
            ),
            _ => "It's about the design as a whole.".to_string(),
        };
        asked += &format!(
            "\n{}. {}. {} {about}",
            at + 1,
            issue.title_in(english),
            issue.detail_in(english)
        );
    }
    if (told.iter()).any(|(issue, layer)| issue.object.is_some() && layer.is_some()) {
        asked += "\nThe objects they're about are selected in the app.";
    }
    asked += "\nPut them right one by one, changing only what it takes to put each one right. Wherever putting one \
              right would change how the design looks, say what you'd do and ask first, and go on with the others. \
              When you've been through them all, check the design again (check_design), then say in a few lines \
              what you changed for each, and why for any you couldn't put right.";
    (shown, asked)
}

/// How wide the list is.
const WIDE: f32 = 420.0;

/// How far apart the capsules at the list's foot are, where they're
/// side by side.
const FOOT_GAP: f32 = 8.0;

/// The words on the button at the list's foot that asks the agent to
/// put every issue told of right: its name, "Fix All with Claude Code",
/// where the foot has room for it beside Done and, with `some_ignored`,
/// the way to show them (as wide as the wider of its two words, so these
/// don't change as it's pressed); where it hasn't, fewer: "Fix All".
fn fix_all_words(ui: &Ui, said: &Words, agent: &str, some_ignored: bool) -> String {
    let mut beside = widgets::capsule_wide(ui, said.done) + FOOT_GAP;
    if some_ignored {
        let show = widgets::capsule_wide(ui, said.show_ignored).max(widgets::capsule_wide(ui, said.hide_ignored));
        beside += show + FOOT_GAP;
    }
    let name = said.assistant.fix_all_with.replace("{agent}", agent);
    if beside + widgets::capsule_word(ui, &name) + widgets::PICTURED <= WIDE {
        name
    } else {
        said.assistant.fix_all.to_string()
    }
}

/// The list of what's likely to go wrong when the design is sewn, until
/// it's closed: what each is, the layer it's about, and what to do
/// about it. With an agent to ask (`asking`), each has a button that
/// asks it to put that one right, and with more than one told of, the
/// list's foot has one that asks it to put them all right. Under each,
/// Ignore has it not told of again; with some ignored, the list's foot
/// has the way to show them after the rest (`showing`), each with
/// Restore.
pub fn list(
    ctx: &egui::Context,
    told: &[(&Issue, Option<(usize, &str)>)],
    ignored: &[(&Issue, Option<(usize, &str)>)],
    showing: &mut bool,
    asking: Option<&Asking<'_>>,
) -> Option<Listed> {
    let colors = theme::palette(ctx);
    let said = words();
    let mut listed = None;
    let shown = egui::Modal::new(egui::Id::unique("issues"))
        .frame(
            egui::Frame::popup(&ctx.global_style())
                .inner_margin(egui::Margin::same(20))
                .corner_radius(theme::TILE),
        )
        .show(ctx, |ui| {
            ui.set_width(WIDE);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.label(
                egui::RichText::new(said.issues)
                    .font(theme::font(16.0, BOLD))
                    .color(colors.text),
            );
            ui.add_space(10.0);
            let shown = if *showing { ignored } else { &[] };
            if told.is_empty() {
                // (The last of them was put right with the list open.)
                ui.add_space(18.0);
                ui.vertical_centered(|ui| widgets::quiet(ui, said.no_issues, 14.0));
                ui.add_space(18.0);
            }
            if !told.is_empty() || !shown.is_empty() {
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    let rows = told.len() + shown.len();
                    for (index, (issue, layer)) in told.iter().enumerate() {
                        match (
                            issue_row(ui, issue, *layer, index + 1 == rows, asking, false),
                            issue.object,
                        ) {
                            (Pressed::Fix, _) => listed = Some(Listed::Fix(index)),
                            (Pressed::Ignore, _) => listed = Some(Listed::Ignore(index)),
                            (Pressed::CloseGap, _) => listed = Some(Listed::CloseGap(index)),
                            (Pressed::Row, Some(id)) => listed = Some(Listed::Layer(id)),
                            _ => {}
                        }
                    }
                    // The ignored ones after them, quieter: each can be
                    // chosen as any, and told of again.
                    for (index, (issue, layer)) in shown.iter().enumerate() {
                        match (
                            issue_row(ui, issue, *layer, told.len() + index + 1 == rows, None, true),
                            issue.object,
                        ) {
                            (Pressed::Ignore, _) => listed = Some(Listed::Restore(index)),
                            (Pressed::Row, Some(id)) => listed = Some(Listed::Layer(id)),
                            _ => {}
                        }
                    }
                });
            }
            ui.add_space(14.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::capsule(ui, said.done, true, true).clicked() {
                    listed = Some(Listed::Done);
                }
                // Before Done, with an agent to ask and more than one told
                // of (one has its own), the way to ask it to put them all
                // right: the agent's sparkles in the accent, as each one's.
                if let Some(asking) = asking.filter(|_| told.len() > 1) {
                    ui.add_space(FOOT_GAP);
                    let name = said.assistant.fix_all_with.replace("{agent}", asking.agent);
                    let words = fix_all_words(ui, said, asking.agent, !ignored.is_empty());
                    let enabled = !asking.busy;
                    let ink = colors.accent;
                    if widgets::capsule_pictured(ui, Icon::Assistant, ink, &words, &name, enabled).clicked() {
                        listed = Some(Listed::FixAll);
                    }
                }
                // At the left, with some ignored: the way to see them.
                if !ignored.is_empty() {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let word = if *showing { said.hide_ignored } else { said.show_ignored };
                        if widgets::capsule(ui, word, false, true).clicked() {
                            *showing = !*showing;
                        }
                    });
                }
            });
        });
    let keyed =
        widgets::enter_goes_ahead(ctx) || ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
    if listed.is_none() && (keyed || shown.should_close()) {
        listed = Some(Listed::Done);
    }
    listed
}

/// An issue in the list: its sign, what it is, whose it is, and all
/// there is to say of it; at its right, with an agent to ask, the
/// button that asks it to put the issue right. Under what's said of
/// it, small: the fix there is for it (a gap's, Close Gap) and Ignore;
/// of one that's ignored (`ignored`), drawn quieter, Restore alone.
/// What it was pressed for: one about a layer can be chosen.
fn issue_row(
    ui: &mut Ui,
    issue: &Issue,
    layer: Option<(usize, &str)>,
    last: bool,
    asking: Option<&Asking<'_>>,
    ignored: bool,
) -> Pressed {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let wide = ui.available_width();
    let arrow = if layer.is_some() { 22.0 } else { 0.0 };
    let room = wide - 30.0 - arrow - if asking.is_some() { ASK + 4.0 } else { 0.0 };
    let set = |text: String, font: egui::FontId, ink: Color32| ui.painter().layout(text, font, ink, room);
    let quieter = |ink: Color32| if ignored { faded(ink, 0.55) } else { ink };
    let title = set(
        issue.title().to_string(),
        theme::font(14.0, SEMIBOLD),
        quieter(colors.text),
    );
    let whose = match layer {
        Some((number, name)) => set(
            format!("{number} · {name}"),
            theme::font(13.0, MEDIUM),
            quieter(colors.accent),
        ),
        None => set(
            said.whole_design.to_string(),
            theme::font(13.0, MEDIUM),
            colors.text_secondary,
        ),
    };
    let detail = set(issue.detail(), theme::regular(13.0), quieter(colors.text_secondary));
    let said_tall = title.size().y + 2.0 + whose.size().y + 3.0 + detail.size().y;
    let tall = 9.0 + said_tall + ACTION_UNDER + ACTION + 9.0;
    let sense = if layer.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(wide, tall), sense);
    let role = if layer.is_some() { Role::Button } else { Role::Label };
    response.widget_info(|| WidgetInfo::labeled(role, true, issue.title()));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if layer.is_some() && response.is_pointer_button_down_on() {
            painter.rect_filled(rect, CornerRadius::same(8), colors.pressed_fill());
        } else if layer.is_some() && response.hovered() {
            painter.rect_filled(rect, CornerRadius::same(8), colors.quiet_fill());
        }
        if !last {
            let under = Stroke::new(1.0, colors.divider);
            painter.hline((rect.left() + 30.0)..=rect.right(), rect.bottom() - 0.5, under);
        }
        let icon = match issue.severity {
            Severity::Note => Icon::Note,
            _ => Icon::Issue,
        };
        let sign = Rect::from_min_size(pos2(rect.left() + 5.0, rect.top() + 10.0), Vec2::splat(16.0));
        icons::paint(painter, icon, sign, quieter(ink(issue.severity, colors)));
        let mut at = pos2(rect.left() + 30.0, rect.top() + 9.0);
        for (words, gap) in [(title, 2.0), (whose, 3.0), (detail, 0.0)] {
            let tall = words.size().y;
            painter.galley(at, words, colors.text);
            at.y += tall + gap;
        }
        if layer.is_some() {
            let arrow = Rect::from_center_size(pos2(rect.right() - 10.0, rect.center().y), Vec2::splat(12.0));
            icons::paint(painter, Icon::Shut, arrow, faded(colors.text, 0.3));
        }
    }
    // (Over the row, which is pressed everywhere else.)
    let mut fix = false;
    if let Some(asking) = asking {
        let at = Rect::from_center_size(
            pos2(rect.right() - arrow - ASK / 2.0 - 2.0, rect.center().y),
            Vec2::splat(ASK),
        );
        let within = egui::UiBuilder::new()
            .max_rect(at)
            .layout(Layout::left_to_right(Align::Center));
        let mut inside = ui.new_child(within);
        let name = said.assistant.fix_with.replace("{agent}", asking.agent);
        // (In the accent: of all the row, the one thing that does something about it.)
        fix = widgets::icon_button_tinted(&mut inside, Icon::Assistant, &name, ASK, colors.accent, !asking.busy)
            .clicked();
    }
    // Under what's said, from its left: what can be done about it
    // here. (Over the row too.)
    let mut actions: Vec<(&str, Pressed)> = Vec::new();
    if ignored {
        actions.push((said.restore_issue, Pressed::Ignore));
    } else {
        if matches!(issue.problem, Problem::Gap { .. }) && issue.object.is_some() {
            actions.push((said.close_gap, Pressed::CloseGap));
        }
        actions.push((said.ignore_issue, Pressed::Ignore));
    }
    let mut pressed = Pressed::Nothing;
    let mut left = rect.left() + 30.0;
    let top = rect.top() + 9.0 + said_tall + ACTION_UNDER;
    for (word, what) in actions {
        let font = theme::font(12.0, MEDIUM);
        let words = (ui.painter()).layout_no_wrap(word.to_string(), font, colors.text);
        let at = Rect::from_min_size(pos2(left, top), vec2(words.size().x + 20.0, ACTION));
        let id = response.id.with(("issue-action", word));
        let button = ui.interact(at, id, Sense::click());
        button.widget_info(|| WidgetInfo::labeled(Role::Button, true, word));
        let fill = if button.is_pointer_button_down_on() {
            colors.pressed_fill()
        } else {
            colors.quiet_fill()
        };
        let painter = ui.painter();
        painter.rect_filled(at, CornerRadius::same((ACTION / 2.0) as u8), fill);
        painter.galley(at.center() - words.size() / 2.0, words, colors.text);
        if button.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            pressed = what;
        }
        left = at.right() + 6.0;
    }
    match (fix, pressed, response.clicked()) {
        (true, _, _) => Pressed::Fix,
        (false, Pressed::Nothing, true) => Pressed::Row,
        (false, pressed, _) => pressed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::Language;

    fn issue(problem: Problem, places: usize) -> Issue {
        Issue {
            severity: Severity::Warning,
            problem,
            object: None,
            places,
        }
    }

    #[test]
    fn an_issue_is_said_with_what_was_measured_of_it() {
        let (english, portuguese) = (Language::English.words(), Language::Portuguese.words());
        let long = issue(Problem::LongStitch { length: 13.04 }, 1);
        assert_eq!(long.title_in(english), "Stitch too long");
        assert_eq!(
            long.detail_in(english),
            "A stitch 13 mm long: more than a machine sews as one. Shorten the stitch length."
        );
        let short = issue(
            Problem::ShortStitch {
                stitches: 1200,
                shortest: 0.26,
            },
            3,
        );
        assert_eq!(
            short.detail_in(english),
            "Stitches too short for a machine to keep: 1,200 of them, the shortest 0.3 mm. A machine that drops \
             short stitches drops them. Found in 3 places; this is the worst."
        );
        let big = issue(
            Problem::TooBigForHoop {
                width: 120.5,
                height: 80.0,
                hoop_width: 100.0,
                hoop_height: 100.0,
            },
            1,
        );
        assert_eq!(
            big.detail_in(english),
            "The design is 120.5 × 80 mm, and its hoop sews 100 × 100 mm."
        );
        // Every kind has its words, with nothing left to fill in.
        for problem in [
            Problem::OutsideHoop,
            Problem::ShortRun {
                stitches: 2,
                length: 1.0,
            },
            Problem::Dense { thread_per_mm2: 25.0 },
            Problem::NarrowSatin { width: 0.5 },
            Problem::WideSatin { width: 9.0 },
            Problem::TinyFill { size: 1.0 },
            Problem::TooManyThreads { threads: 300 },
            Problem::SmallLettering { height: 3.0 },
            Problem::NarrowFill { width: 2.0 },
            Problem::Gap { width: 0.5 },
            Problem::TravelShows { length: 4.0 },
            Problem::Knot { stitches: 9 },
            Problem::SmallMotif { size: 1.0 },
            Problem::TinyStitches {
                stitches: 12,
                mean: 0.2,
            },
            Problem::Covered,
        ] {
            for words in [english, portuguese] {
                let said = issue(problem.clone(), 2);
                assert!(!said.title_in(words).is_empty(), "{problem:?}");
                let detail = said.detail_in(words);
                assert!(detail.len() > 20 && !detail.contains('{'), "{detail}");
            }
        }
        assert_eq!(long.title_in(portuguese), "Ponto longo demais");
        let detail = short.detail_in(portuguese);
        assert!(detail.contains("1.200 deles, o menor com 0,3 mm"), "{detail}");
        assert!(detail.ends_with("Encontrado em 3 lugares; este é o pior."), "{detail}");
        // What isn't said of a design.
        assert_eq!(issue(Problem::OffCenter { by: 20.0 }, 1).title_in(english), "");
    }

    #[test]
    fn a_shape_with_no_room_for_yarn_is_said_in_every_language_and_found_once() {
        use broidy_engine::geom::{Path as Outline, Rect, pt};
        use broidy_engine::model::{Color, CouchingStitch, Object, Stitch};
        let none = issue(Problem::NoRoomForYarn, 1);
        assert_eq!(none.title_in(Language::English.words()), "No room for yarn");
        assert_eq!(
            none.detail_in(Language::English.words()),
            "A part of this shape is too small to hold a line of yarn, and nothing is sewn there. Couch it along \
             its outline, or make it bigger."
        );
        let mut said = std::collections::HashSet::new();
        for language in Language::ALL {
            let words = language.words();
            assert!(!none.title_in(words).is_empty(), "{language:?}");
            let detail = none.detail_in(words);
            assert!(detail.chars().count() > 40 && !detail.contains('{'), "{detail}");
            said.insert((none.title_in(words), detail));
        }
        assert_eq!(said.len(), Language::ALL.len());
        // In a design: of the speck, which sews nothing, a warning; of
        // a shape with two specks beside it, once, as worth knowing.
        let yarn = || {
            Stitch::Couching(CouchingStitch {
                fill: true,
                ..CouchingStitch::default()
            })
        };
        let square = |x: f64, side: f64| Outline::rect(Rect::new(pt(x, 0.0), pt(x + side, side)));
        let mut design = Design::new("Specks");
        let speck = design.add(Object::new(square(-20.0, 1.0), yarn(), Color::rgb(0x1F, 0x2A, 0x5C)));
        let mut parts = square(-10.0, 20.0);
        parts.subpaths.extend(square(14.0, 1.0).subpaths);
        parts.subpaths.extend(square(18.0, 1.0).subpaths);
        let shape = design.add(Object::new(parts, yarn(), Color::rgb(0x1F, 0x2A, 0x5C)));
        let told: Vec<Issue> = (found(&design, &broidy_engine::plan::plan(&design)).into_iter())
            .filter(|issue| issue.problem == Problem::NoRoomForYarn)
            .collect();
        let told: Vec<_> = told
            .iter()
            .map(|issue| (issue.object, issue.severity, issue.places))
            .collect();
        assert_eq!(
            told,
            [(Some(speck), Severity::Warning, 1), (Some(shape), Severity::Note, 1)]
        );
    }

    #[test]
    fn every_issue_told_is_asked_of_the_agent_at_once_and_none_ignored() {
        use broidy_engine::geom::{Path as Outline, pt};
        use broidy_engine::model::{Color, Object, RunStitch, Stitch};
        // Four runs, three of them with something found, and something
        // of the design as a whole; what's found of the fourth is
        // ignored.
        let mut design = Design::new("Patch");
        let mut run = |name: &str, x: f64| {
            let mut object = Object::new(
                Outline::line(pt(x, 0.0), pt(x + 1.2, 0.0)),
                Stitch::Run(RunStitch::default()),
                Color::rgb(0x1F, 0x2A, 0x5C),
            );
            object.name = name.to_string();
            design.add(object)
        };
        let (rose, leaf, stem, bud) = (
            run("Rose", -30.0),
            run("Leaf", -10.0),
            run("Stem", 10.0),
            run("Bud", 30.0),
        );
        assert!(design.ignore_issue(Some(bud), "short_run"));
        let mut document = Document::of(design);
        let of = |severity, problem, object| Issue {
            severity,
            problem,
            object,
            places: 1,
        };
        let short = Problem::ShortRun {
            stitches: 2,
            length: 1.2,
        };
        let planned = document.planned();
        document.checked(
            planned,
            vec![
                of(Severity::Error, Problem::OutsideHoop, None),
                of(Severity::Warning, Problem::LongStitch { length: 13.04 }, Some(rose)),
                Issue {
                    places: 3,
                    ..of(Severity::Warning, short.clone(), Some(leaf))
                },
                of(Severity::Note, Problem::Knot { stitches: 9 }, Some(stem)),
                of(Severity::Warning, short, Some(bud)),
            ],
        );
        let told = told(&document);
        assert_eq!(told.len(), 4);
        let (shown, asked) = asked_to_fix_all(&told, "design-4", "Patch");

        // In the chat, shortly, as the person's.
        assert_eq!(shown, "Fix these 4 issues");
        // Of the agent, in full: every one told of, as the list says it,
        // in its order, of its object (its id, where it comes in the
        // sewing and its name) or of the design as a whole.
        assert!(
            asked.starts_with("Fix these 4 issues, which Broidy's checks found in the design design-4 (\"Patch\")"),
            "{asked}"
        );
        let english = Language::English.words();
        let said = |at: usize| format!("{}. {}", told[at].0.title_in(english), told[at].0.detail_in(english));
        let each = [
            format!("1. {} It's about the design as a whole.", said(0)),
            format!(
                "2. {} It's about the object {} (\"Rose\"), number 1 in the sewing order.",
                said(1),
                rose.0
            ),
            format!(
                "3. {} It's about the object {} (\"Leaf\"), number 2 in the sewing order.",
                said(2),
                leaf.0
            ),
            format!(
                "4. {} It's about the object {} (\"Stem\"), number 3 in the sewing order.",
                said(3),
                stem.0
            ),
        ];
        for one in &each {
            assert!(asked.contains(one.as_str()), "{one}\n isn't in\n{asked}");
        }
        assert!(said(2).ends_with("Found in 3 places; this is the worst."));
        assert!(asked.contains("Stitch too long. A stitch 13 mm long"), "{asked}");
        // The ignored one isn't asked about, nor its object.
        assert_eq!(asked.matches("It's about").count(), 4, "{asked}");
        assert!(!asked.contains("5. ") && !asked.contains("\"Bud\""), "{asked}");
        assert!(!asked.contains(&format!("the object {} ", bud.0)), "{asked}");
        // What it's to do: put them right one by one, changing only what
        // it takes; ask first where it would change how the design looks;
        // check the design again at the end; and say what it changed of
        // each, and why of any it couldn't put right.
        for told in [
            "The objects they're about are selected in the app.",
            "one by one",
            "only what it takes",
            "how the design looks",
            "ask first",
            "check the design again (check_design)",
            "what you changed for each",
            "why",
        ] {
            assert!(asked.contains(told), "{told} isn't in {asked}");
        }

        // Of the design as a whole alone, nothing's said to be selected.
        let whole = [told[0]];
        let (shown, asked) = asked_to_fix_all(&whole, "design-4", "Patch");
        assert_eq!(shown, "Fix this issue");
        assert!(!asked.contains("selected"), "{asked}");
        assert!(asked.contains("1. Past the hoop's edge. "), "{asked}");
    }

    #[test]
    fn the_foot_has_room_for_fix_all_in_every_language() {
        // Words measured as a capsule has them, in the app's font: in a
        // drawing of the window's, its fonts there from the first.
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut feet = Vec::new();
        for _ in 0..2 {
            feet.clear();
            let mut drawn = ctx.run_ui(egui::RawInput::default(), |ui| {
                for language in crate::words::Language::ALL {
                    let said = language.words();
                    for agent in ["Claude Code", "Codex", "Antigravity"] {
                        for some_ignored in [false, true] {
                            let words = fix_all_words(ui, said, agent, some_ignored);
                            // Its words and Done, with what shows the ignored.
                            let wide = |word: &str| widgets::capsule_wide(ui, word);
                            let mut foot =
                                widgets::capsule_word(ui, &words) + widgets::PICTURED + FOOT_GAP + wide(said.done);
                            if some_ignored {
                                foot += wide(said.show_ignored).max(wide(said.hide_ignored)) + FOOT_GAP;
                            }
                            feet.push((language, agent, some_ignored, words, foot));
                        }
                    }
                }
            });
            drawn.textures_delta.clear();
        }
        for (language, agent, some_ignored, words, foot) in &feet {
            let said = language.words();
            let name = said.assistant.fix_all_with.replace("{agent}", agent);
            assert!(*foot <= WIDE, "{language:?}, {agent}, {some_ignored}: {words} ({foot})");
            assert!(*words == name || words == said.assistant.fix_all, "{words}");
            // With none ignored, it's always called by its name.
            if !some_ignored {
                assert_eq!(*words, name, "{language:?}");
            }
        }
        // In English there's room for its name beside Show Ignored too;
        // in German, fewer words.
        let said = |language, agent| {
            (feet.iter())
                .find(|(other, by, some_ignored, _, _)| *other == language && *by == agent && *some_ignored)
                .map(|(_, _, _, words, _)| words.as_str())
                .unwrap()
        };
        assert_eq!(said(Language::English, "Claude Code"), "Fix All with Claude Code");
        assert_eq!(said(Language::German, "Claude Code"), "Alle beheben");
    }

    #[test]
    fn the_worst_of_some_issues_is_the_most_serious() {
        let of = |severity| Issue {
            severity,
            ..issue(Problem::Covered, 1)
        };
        assert_eq!(worst(&[]), None);
        assert_eq!(
            worst(&[of(Severity::Note), of(Severity::Warning)]),
            Some(Severity::Warning)
        );
        assert_eq!(
            worst(&[of(Severity::Warning), of(Severity::Error)]),
            Some(Severity::Error)
        );
    }
}
