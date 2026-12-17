//! An eye made with the Eye Generator, and picked: set in the Stitch
//! panel.
//!
//! An eye is a smart object (see [`broidy_engine::model::smart`]): a
//! group of ordinary objects made from what the eye is set as. Picked
//! whole, and nothing else with it, it's set in the Stitch panel in
//! place of the kinds of stitch, in sections that fold: its style and
//! preset, its size, turn and flips; its shape and where it looks; then
//! a section for each of its parts that its style has (none of the
//! white, the iris, the pupil or the lights for a closed eye), each with
//! whether it's sewn, its thread and what else it has. Every change has
//! the eye made again; a slider dragged is one change to go back over,
//! however far it's dragged. Under them, what of it isn't sewn at its
//! size, and Convert to Editable Paths, which leaves its parts ordinary
//! objects in an ordinary group.

use crate::document::Document;
use crate::settings::Settings;
use crate::smart_panel::{self, Coloring};
use crate::stitch::{beside, degrees, note, percent, pick_row, rule, slider_row, titled, toggle_row};
use crate::tools::Asked;
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::pt;
use broidy_engine::model::{Color, Design, Eye, EyePart, EyePreset, EyeStyle, GroupId, ObjectId, SmartKind, Strand};
use eframe::egui::{self, Ui};
use std::collections::BTreeMap;

/// What the size of an eye is set between here, mm, and its lines'
/// width; how many lashes, and how long; a slider dragged past its end
/// keeps a value that's there already.
const SIZES: (f64, f64) = (2.0, 60.0);
const LINE_WIDTHS: (f64, f64) = (0.2, 3.0);
const LASHES: f64 = 12.0;
const LASH_LENGTHS: (f64, f64) = (0.5, 6.0);

/// Which of an eye's threads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Strands {
    Sclera,
    Iris,
    Pupil,
    Highlight,
    /// The line round it, its lashes' and a closed lid's.
    Line,
}

impl Strands {
    fn of(self, eye: &Eye) -> &Strand {
        match self {
            Strands::Sclera => &eye.sclera_thread,
            Strands::Iris => &eye.iris_thread,
            Strands::Pupil => &eye.pupil_thread,
            Strands::Highlight => &eye.highlight_thread,
            Strands::Line => &eye.outline_thread,
        }
    }

    fn of_mut(self, eye: &mut Eye) -> &mut Strand {
        match self {
            Strands::Sclera => &mut eye.sclera_thread,
            Strands::Iris => &mut eye.iris_thread,
            Strands::Pupil => &mut eye.pupil_thread,
            Strands::Highlight => &mut eye.highlight_thread,
            Strands::Line => &mut eye.outline_thread,
        }
    }
}

/// A change asked for here: tried out, while a slider is dragged; or
/// made, one change.
enum Wanted {
    Tried(Eye),
    Made(Eye),
}

/// The eye's settings, and what they keep from one drawing to the next.
#[derive(Default)]
pub struct EyePanel {
    /// The sections folded shut, by what they go by.
    shut: Vec<&'static str>,
    /// The threads a part's thread is chosen from, and what's asked
    /// there.
    coloring: Coloring<Strands>,
    /// A setting is being tried out with a slider: not yet a change to
    /// go back over.
    trying: bool,
    /// What was left out of the eye as it was last shown, for its size.
    left_out: Option<(Eye, Vec<EyePart>)>,
}

impl EyePanel {
    /// What was asked for here that's the app's to do, if anything was.
    pub(crate) fn asked(&mut self) -> Option<Asked> {
        self.coloring.asked()
    }

    /// The color of the person's own that was asked for from a part's
    /// threads has been answered: with a color, it's that part's, in the
    /// eye picked, one change. False, where it wasn't a part that asked.
    pub(crate) fn answered(&mut self, document: &mut Document, color: Option<Color>) -> bool {
        let Some(which) = self.coloring.awaited() else {
            return false;
        };
        if let (Some(color), Some((group, eye))) = (color, picked_eye(document)) {
            let mut new = eye;
            *which.of_mut(&mut new) = Strand::of(color);
            document.change(|design| design.set_smart(group, SmartKind::Eye(new)).then_some(()));
        }
        true
    }

    /// The eye's settings, for the eye `group` is, set as `eye`.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        document: &mut Document,
        settings: &mut Settings,
        group: GroupId,
        eye: &Eye,
    ) {
        let said = words();
        let theirs = &said.eye;
        let unit = settings.unit;
        let open = eye.style.open();
        let length = |mm: f64| said.setting(mm, 1, unit);
        // (A part's threads are open only as long as its row shows.)
        let coloring = self.coloring.begin();
        let mut wanted = None;
        let mut convert = false;
        note(ui, theirs.about);

        // Its style, a preset, its size, how far it's turned and
        // whether it's turned over.
        if self.section(ui, "general", theirs.general, None).0 {
            let style = (EyeStyle::ALL.iter())
                .position(|style| *style == eye.style)
                .unwrap_or(0);
            if let Some(style) = pick_row(ui, said.style, &theirs.styles, style) {
                wanted = Some(Wanted::Made(eye.styled(EyeStyle::ALL[style])));
            }
            if let Some(preset) = preset_row(ui, eye) {
                wanted = Some(Wanted::Made(preset.on(eye)));
            }
            let (least, most) = SIZES;
            if let Some(width) = slider_row(ui, said.width, eye.width, least..=most, 0.5, &length(eye.width)) {
                wanted = Some(Wanted::Tried(Eye { width, ..eye.clone() }));
            }
            if let Some(height) = slider_row(ui, said.height, eye.height, least..=most, 0.5, &length(eye.height)) {
                wanted = Some(Wanted::Tried(Eye { height, ..eye.clone() }));
            }
            if let Some(turn) = slider_row(ui, said.rotation, eye.turn, -180.0..=180.0, 1.0, &degrees(eye.turn)) {
                wanted = Some(Wanted::Tried(Eye { turn, ..eye.clone() }));
            }
            if let Some(flip) = toggle_row(ui, said.flip_horizontal, "", eye.flip) {
                wanted = Some(Wanted::Made(Eye { flip, ..eye.clone() }));
            }
            if let Some(flop) = toggle_row(ui, said.flip_vertical, "", eye.flop) {
                wanted = Some(Wanted::Made(Eye { flop, ..eye.clone() }));
            }
        }

        // How round it is, and (open) where it looks.
        if self.section(ui, "shape", theirs.shape, None).0 {
            let round = eye.roundness * 100.0;
            if let Some(round) = slider_row(ui, theirs.roundness, round, 0.0..=100.0, 1.0, &percent(round)) {
                wanted = Some(Wanted::Tried(Eye {
                    roundness: round / 100.0,
                    ..eye.clone()
                }));
            }
            if open {
                let (across, down) = (eye.look.x * 100.0, eye.look.y * 100.0);
                let range = -100.0..=100.0;
                if let Some(across) = slider_row(ui, theirs.look_across, across, range.clone(), 1.0, &percent(across)) {
                    wanted = Some(Wanted::Tried(Eye {
                        look: pt(across / 100.0, eye.look.y),
                        ..eye.clone()
                    }));
                }
                if let Some(down) = slider_row(ui, theirs.look_down, down, range, 1.0, &percent(down)) {
                    wanted = Some(Wanted::Tried(Eye {
                        look: pt(eye.look.x, down / 100.0),
                        ..eye.clone()
                    }));
                }
            }
        }

        let part = |part: EyePart| theirs.parts[EyePart::ALL.iter().position(|each| *each == part).unwrap_or(0)];
        if open {
            // The white.
            let (shown, on) = self.section(ui, "sclera", part(EyePart::Sclera), Some(eye.sclera));
            if let Some(sclera) = on {
                wanted = Some(Wanted::Made(Eye { sclera, ..eye.clone() }));
            }
            if shown && eye.sclera {
                self.color_row(ui, settings, eye, Strands::Sclera, coloring, &mut wanted);
            }
            // The iris: its thread, how large it is and its shape.
            let (shown, on) = self.section(ui, "iris", part(EyePart::Iris), Some(eye.iris));
            if let Some(iris) = on {
                wanted = Some(Wanted::Made(Eye { iris, ..eye.clone() }));
            }
            if shown && eye.iris {
                self.color_row(ui, settings, eye, Strands::Iris, coloring, &mut wanted);
                let size = eye.iris_size * 100.0;
                if let Some(size) = slider_row(ui, said.size, size, 10.0..=100.0, 1.0, &percent(size)) {
                    wanted = Some(Wanted::Tried(Eye {
                        iris_size: size / 100.0,
                        ..eye.clone()
                    }));
                }
                // (Its row's own, apart from the pupil's of the same name.)
                let oval = usize::from(!eye.iris_round);
                let shaped = ui.push_id("iris-shape", |ui| pick_row(ui, theirs.shape, &theirs.round_oval, oval));
                if let Some(oval) = shaped.inner {
                    wanted = Some(Wanted::Made(Eye {
                        iris_round: oval == 0,
                        ..eye.clone()
                    }));
                }
            }
            // The pupil, the same.
            let (shown, on) = self.section(ui, "pupil", part(EyePart::Pupil), Some(eye.pupil));
            if let Some(pupil) = on {
                wanted = Some(Wanted::Made(Eye { pupil, ..eye.clone() }));
            }
            if shown && eye.pupil {
                self.color_row(ui, settings, eye, Strands::Pupil, coloring, &mut wanted);
                let size = eye.pupil_size * 100.0;
                if let Some(size) = slider_row(ui, said.size, size, 5.0..=100.0, 1.0, &percent(size)) {
                    wanted = Some(Wanted::Tried(Eye {
                        pupil_size: size / 100.0,
                        ..eye.clone()
                    }));
                }
                let oval = usize::from(!eye.pupil_round);
                let shaped = ui.push_id("pupil-shape", |ui| pick_row(ui, theirs.shape, &theirs.round_oval, oval));
                if let Some(oval) = shaped.inner {
                    wanted = Some(Wanted::Made(Eye {
                        pupil_round: oval == 0,
                        ..eye.clone()
                    }));
                }
            }
            // The highlights: how many, their thread, how large, and
            // where the light comes from.
            if self.section(ui, "highlights", theirs.highlights, None).0 {
                let now = (eye.highlights as usize).min(2);
                if let Some(count) = pick_row(ui, said.count, &theirs.lights, now) {
                    wanted = Some(Wanted::Made(Eye {
                        highlights: count as u32,
                        ..eye.clone()
                    }));
                }
                if eye.highlights > 0 {
                    self.color_row(ui, settings, eye, Strands::Highlight, coloring, &mut wanted);
                    let size = eye.highlight_size * 100.0;
                    if let Some(size) = slider_row(ui, said.size, size, 5.0..=60.0, 1.0, &percent(size)) {
                        wanted = Some(Wanted::Tried(Eye {
                            highlight_size: size / 100.0,
                            ..eye.clone()
                        }));
                    }
                    if eye.highlights > 1 {
                        let size = eye.highlight_2_size * 100.0;
                        if let Some(size) = slider_row(ui, theirs.second_size, size, 5.0..=30.0, 1.0, &percent(size)) {
                            wanted = Some(Wanted::Tried(Eye {
                                highlight_2_size: size / 100.0,
                                ..eye.clone()
                            }));
                        }
                    }
                    let shown = degrees(eye.light);
                    if let Some(light) = slider_row(ui, theirs.light_from, eye.light, 0.0..=360.0, 5.0, &shown) {
                        wanted = Some(Wanted::Tried(Eye { light, ..eye.clone() }));
                    }
                }
            }
        }

        // The line round it, or a closed one's lid: its thread and how
        // wide it is.
        let (shown, on) = if open {
            self.section(ui, "outline", part(EyePart::Outline), Some(eye.outline))
        } else {
            self.section(ui, "lid", part(EyePart::Lid), None)
        };
        if let Some(outline) = on {
            wanted = Some(Wanted::Made(Eye { outline, ..eye.clone() }));
        }
        if shown && (eye.outline || !open) {
            self.color_row(ui, settings, eye, Strands::Line, coloring, &mut wanted);
            let (least, most) = LINE_WIDTHS;
            let wide = eye.outline_width;
            let shown = said.setting(wide, 1, unit);
            if let Some(wide) = slider_row(ui, said.width, wide, least..=most, 0.1, &shown) {
                wanted = Some(Wanted::Tried(Eye {
                    outline_width: wide,
                    ..eye.clone()
                }));
            }
        }

        // The lashes: how many, and how long.
        if self.section(ui, "lashes", part(EyePart::Lashes), None).0 {
            let count = f64::from(eye.lashes);
            let shown = eye.lashes.to_string();
            if let Some(count) = slider_row(ui, said.count, count, 0.0..=LASHES, 1.0, &shown) {
                wanted = Some(Wanted::Tried(Eye {
                    lashes: count.round().max(0.0) as u32,
                    ..eye.clone()
                }));
            }
            if eye.lashes > 0 {
                let (least, most) = LASH_LENGTHS;
                let long = eye.lash_length;
                if let Some(long) = slider_row(ui, said.length, long, least..=most, 0.1, &length(long)) {
                    wanted = Some(Wanted::Tried(Eye {
                        lash_length: long,
                        ..eye.clone()
                    }));
                }
            }
        }

        // What of it isn't sewn at its size; and the eye left as its
        // parts, to change one by one.
        ui.add_space(6.0);
        rule(ui);
        ui.add_space(8.0);
        let left_out = self.left_out(eye);
        if !left_out.is_empty() {
            let named: Vec<&str> = left_out.iter().map(|each| part(*each)).collect();
            note(ui, &theirs.left_out.replace("{}", &named.join(", ")));
            ui.add_space(8.0);
        }
        if widgets::capsule(ui, theirs.convert, false, true).clicked() {
            convert = true;
        }
        ui.add_space(6.0);
        note(ui, theirs.convert_note);
        ui.add_space(8.0);

        match wanted {
            Some(Wanted::Tried(new)) => {
                document.try_out(|design| {
                    design.set_smart(group, SmartKind::Eye(new.sound()));
                });
                self.trying = true;
            }
            Some(Wanted::Made(new)) => {
                document.change(|design| design.set_smart(group, SmartKind::Eye(new.sound())).then_some(()));
            }
            None => {}
        }
        if convert {
            document.change(|design| design.release_smart(group).then_some(()));
        }
        // A slider let go of: however far it was dragged, it was one
        // change.
        if self.trying && !ui.input(|input| input.pointer.any_down()) {
            document.settle();
            self.trying = false;
        }
    }

    /// What of the eye isn't sewn at its size: worked out again only
    /// when it's set otherwise.
    fn left_out(&mut self, eye: &Eye) -> Vec<EyePart> {
        match &self.left_out {
            Some((was, left)) if was == eye => left.clone(),
            _ => {
                let left = eye.made().left_out;
                self.left_out = Some((eye.clone(), left.clone()));
                left
            }
        }
    }

    /// A section's head, which folds it shut and open again; and, of a
    /// part that's sewn or not, its switch (see [`smart_panel::section`]).
    fn section(&mut self, ui: &mut Ui, key: &'static str, title: &str, switch: Option<bool>) -> (bool, Option<bool>) {
        smart_panel::section(ui, &mut self.shut, key, title, switch)
    }

    /// A part's thread, which opens the threads to choose another from:
    /// one chosen is the part's, one change.
    fn color_row(
        &mut self,
        ui: &mut Ui,
        settings: &mut Settings,
        eye: &Eye,
        which: Strands,
        coloring: Option<Strands>,
        wanted: &mut Option<Wanted>,
    ) {
        if let Some(chosen) = self.coloring.row(ui, settings, which, which.of(eye), coloring) {
            let mut new = eye.clone();
            *which.of_mut(&mut new) = chosen;
            *wanted = Some(Wanted::Made(new));
        }
    }
}

/// The preset an eye is set as, in a box that opens on them all: Custom,
/// where it's none. Gives another chosen, when one is.
fn preset_row(ui: &mut Ui, eye: &Eye) -> Option<EyePreset> {
    let said = words();
    let now = EyePreset::of(eye);
    let shown = now.map_or(said.custom_pattern, preset_name);
    let room = titled(ui, said.preset);
    let mut inside = beside(ui, said.preset, room, true);
    let button = widgets::choice_box(&mut inside, said.preset, shown, room.width());
    let mut chosen = None;
    egui::Popup::menu(&button)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(4.0)
        .show(|ui| {
            for preset in EyePreset::ALL {
                if (ui.add(egui::Button::new(preset_name(preset)).selected(now == Some(preset)))).clicked() {
                    chosen = Some(preset);
                }
            }
        });
    chosen.filter(|chosen| now != Some(*chosen))
}

/// What a preset is called, in the language the app speaks.
pub(crate) fn preset_name(preset: EyePreset) -> &'static str {
    let at = (EyePreset::ALL.iter()).position(|each| *each == preset).unwrap_or(0);
    words().eye.presets[at]
}

/// The eye that's picked, where one is and nothing else: its group, and
/// what it's set as.
pub(crate) fn picked_eye(document: &Document) -> Option<(GroupId, Eye)> {
    let design = &document.design;
    let picked = document.selection();
    let group = design.smart_of(*picked.first()?)?;
    let eye = design.smart(group)?.of.eye()?.clone();
    let members = design.smart_members(group);
    let whole = picked.len() == members.len() && members.iter().all(|member| picked.contains(member));
    (whole && document.picked_references().is_empty()).then_some((group, eye))
}

/// Adds an eye to the design, sewn last: a group of its parts, named as
/// a new eye is ("Eye 2"), its parts named in the language the app
/// speaks; one change, all of it picked. None, of an eye that's nothing
/// to sew.
pub(crate) fn add_eye(document: &mut Document, eye: Eye) -> Option<GroupId> {
    let name = eye_name(&document.design);
    let group = document.change(|design| design.add_smart(SmartKind::Eye(eye), &name, part_names()))?;
    let members = document.design.smart_members(group);
    document.select(&members);
    Some(group)
}

/// What a new eye is called: "Eye" numbered, the first number no group
/// has.
fn eye_name(design: &Design) -> String {
    let eye = words().eye.eye;
    (1..)
        .map(|n| format!("{eye} {n}"))
        .find(|name| design.groups.iter().all(|group| group.name != *name))
        .unwrap_or_else(|| eye.to_string())
}

/// What an eye's parts are called, in the language the app speaks, by
/// what the engine calls them.
fn part_names() -> BTreeMap<String, String> {
    (EyePart::ALL.iter())
        .zip(words().eye.parts)
        .map(|(part, name)| (part.key().to_string(), name.to_string()))
        .collect()
}

impl Document {
    /// The design as it is, to go back or forward from, where it has a
    /// smart object to keep picked whole: none, where it has none.
    pub(crate) fn smart_before(&self) -> Option<Design> {
        (self.design.groups.iter())
            .any(|group| group.smart.is_some())
            .then(|| self.design.clone())
    }

    /// After going back or forward: what [`Self::smart_before`] kept.
    pub(crate) fn keep_smart_picked_from(&mut self, before: Option<Design>) {
        if let Some(before) = before {
            self.keep_smart_picked(&before);
        }
    }

    /// A smart object made again is picked whole still: where every
    /// part it had `before` is picked, its new parts are picked with
    /// them. (A part picked by itself, as Nodes picks one, stays the
    /// one picked.)
    pub(crate) fn keep_smart_picked(&mut self, before: &Design) {
        let picked = self.selection().to_vec();
        if picked.is_empty() {
            return;
        }
        let mut more: Vec<ObjectId> = Vec::new();
        for group in (self.design.groups.iter()).filter(|group| group.smart.is_some()) {
            let had = before.smart_members(group.id);
            if had.is_empty() || !had.iter().all(|member| picked.contains(member)) {
                continue;
            }
            let has = self.design.smart_members(group.id);
            more.extend(has.into_iter().filter(|member| !picked.contains(member)));
        }
        if more.is_empty() {
            return;
        }
        let references = self.picked_references().to_vec();
        let whole: Vec<ObjectId> = picked.into_iter().chain(more).collect();
        self.pick(&whole, &references);
    }
}
