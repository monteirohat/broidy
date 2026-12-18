//! A flower made with the Flower Generator, and picked: set in the
//! Stitch panel.
//!
//! A flower is a smart object (see [`broidy_engine::model::smart`]): a
//! group of ordinary objects, a petal each, its center, its border, its
//! stem and a leaf each, made from what the flower is set as. Picked
//! whole, and nothing else with it, it's set in the Stitch panel in
//! place of the kinds of stitch, in sections that fold: its style and
//! preset, its size, turn and flips; its petals; its center and border,
//! its stem and its leaves, each switched on and off at its head; how
//! it's sewn, in what threads; how simple it's made at its size and
//! what's cut back under what; and how it varies. Every change has the
//! flower made again; a slider dragged is one change to go back over,
//! however far it's dragged. Under them, what of it is made simpler at
//! its size, and Convert to Editable Paths, which leaves its parts
//! ordinary objects in an ordinary group.

use crate::document::Document;
use crate::settings::Settings;
use crate::smart_panel::{self, Coloring};
use crate::stitch::{beside, degrees, note, percent, pick_row, rule, slider_row, titled, toggle_row};
use crate::tools::Asked;
use crate::widgets;
use crate::words::words;
use broidy_engine::model::{
    CENTER_AWAY, CENTER_SIZES, Color, Design, FLOWER_LEAST, FLOWER_MOST, Flower, FlowerDetail, FlowerLeft, FlowerMode,
    FlowerPalette, FlowerPart, FlowerPreset, FlowerStyle, GroupId, LEAVES_MOST, LeafProfile, PETAL_LENGTHS, PETALS,
    PetalDirection, PetalProfile, STEM_LENGTHS, SmartKind, Strand,
};
use eframe::egui::{self, Ui};
use std::collections::BTreeMap;

/// What a stem's width is set between here, mm, and a leaf's length;
/// the most a seed is. A slider dragged past its end keeps a value
/// that's there already. (A stem's length, the petals' and the center's
/// size are the engine's, which its handles on the cloth are held to.)
const STEM_WIDTHS: (f64, f64) = (0.2, 5.0);
const LEAF_LENGTHS: (f64, f64) = (1.0, 40.0);
const SEEDS: f64 = 999.0;

/// Which of a flower's threads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Strands {
    Petal,
    Center,
    Border,
    Stem,
    Leaf,
}

impl Strands {
    fn of(self, flower: &Flower) -> &Strand {
        match self {
            Strands::Petal => &flower.petal_thread,
            Strands::Center => &flower.center_thread,
            Strands::Border => &flower.border_thread,
            Strands::Stem => &flower.stem_thread,
            Strands::Leaf => &flower.leaf_thread,
        }
    }

    fn of_mut(self, flower: &mut Flower) -> &mut Strand {
        match self {
            Strands::Petal => &mut flower.petal_thread,
            Strands::Center => &mut flower.center_thread,
            Strands::Border => &mut flower.border_thread,
            Strands::Stem => &mut flower.stem_thread,
            Strands::Leaf => &mut flower.leaf_thread,
        }
    }
}

/// A change asked for here: tried out, while a slider is dragged; or
/// made, one change.
enum Wanted {
    Tried(Flower),
    Made(Flower),
}

/// The flower's settings, and what they keep from one drawing to the
/// next.
#[derive(Default)]
pub struct FlowerPanel {
    /// The sections folded shut, by what they go by.
    shut: Vec<&'static str>,
    /// The threads a part's thread is chosen from, and what's asked
    /// there.
    coloring: Coloring<Strands>,
    /// A setting is being tried out with a slider: not yet a change to
    /// go back over.
    trying: bool,
    /// What was left out of the flower as it was last shown, for its
    /// size.
    left_out: Option<(Flower, Vec<FlowerLeft>)>,
}

impl FlowerPanel {
    /// What was asked for here that's the app's to do, if anything was.
    pub(crate) fn asked(&mut self) -> Option<Asked> {
        self.coloring.asked()
    }

    /// The color of the person's own that was asked for from a part's
    /// threads has been answered: with a color, it's that part's, in the
    /// flower picked, one change. False, where it wasn't a part that
    /// asked.
    pub(crate) fn answered(&mut self, document: &mut Document, color: Option<Color>) -> bool {
        let Some(which) = self.coloring.awaited() else {
            return false;
        };
        if let (Some(color), Some((group, flower))) = (color, picked_flower(document)) {
            let mut new = flower;
            *which.of_mut(&mut new) = Strand::of(color);
            document.change(|design| design.set_smart(group, SmartKind::Flower(new)).then_some(()));
        }
        true
    }

    /// The flower's settings, for the flower `group` is, set as `flower`.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        document: &mut Document,
        settings: &mut Settings,
        group: GroupId,
        flower: &Flower,
    ) {
        let said = words();
        let theirs = &said.flower;
        let unit = settings.unit;
        let length = |mm: f64| said.setting(mm, 1, unit);
        let part = |part: FlowerPart| theirs.parts[FlowerPart::ALL.iter().position(|each| *each == part).unwrap_or(0)];
        // (A part's threads are open only as long as its row shows.)
        let coloring = self.coloring.begin();
        let mut wanted = None;
        let mut convert = false;
        note(ui, theirs.about);

        // Its style, a preset, its head's size, how far it's turned and
        // whether it's turned over.
        if self.section(ui, "general", theirs.general, None).0 {
            let style = (FlowerStyle::ALL.iter())
                .position(|style| *style == flower.style)
                .unwrap_or(0);
            if let Some(style) = pick_row(ui, said.style, &theirs.styles, style) {
                wanted = Some(Wanted::Made(flower.styled(FlowerStyle::ALL[style])));
            }
            if let Some(preset) = preset_row(ui, flower) {
                wanted = Some(Wanted::Made(preset.on(flower)));
            }
            let sizes = FLOWER_LEAST..=FLOWER_MOST;
            if let Some(width) = slider_row(ui, said.width, flower.width, sizes.clone(), 0.5, &length(flower.width)) {
                wanted = Some(Wanted::Tried(Flower {
                    width,
                    ..flower.clone()
                }));
            }
            if let Some(height) = slider_row(ui, said.height, flower.height, sizes, 0.5, &length(flower.height)) {
                wanted = Some(Wanted::Tried(Flower {
                    height,
                    ..flower.clone()
                }));
            }
            if let Some(turn) = slider_row(
                ui,
                said.rotation,
                flower.turn,
                -180.0..=180.0,
                1.0,
                &degrees(flower.turn),
            ) {
                wanted = Some(Wanted::Tried(Flower { turn, ..flower.clone() }));
            }
            if let Some(flip) = toggle_row(ui, said.flip_horizontal, "", flower.flip) {
                wanted = Some(Wanted::Made(Flower { flip, ..flower.clone() }));
            }
            if let Some(flop) = toggle_row(ui, said.flip_vertical, "", flower.flop) {
                wanted = Some(Wanted::Made(Flower { flop, ..flower.clone() }));
            }
        }

        // Its petals: how many, their shape, how long, how wide, how
        // wide at the root, a notch's depth, and how far round they're
        // turned.
        if self.section(ui, "petals", theirs.petals, None).0 {
            let (least, most) = PETALS;
            let count = f64::from(flower.petals);
            let range = f64::from(least)..=f64::from(most);
            if let Some(count) = slider_row(ui, said.count, count, range, 1.0, &flower.petals.to_string()) {
                wanted = Some(Wanted::Tried(Flower {
                    petals: count.round() as u32,
                    ..flower.clone()
                }));
            }
            let shape = (PetalProfile::ALL.iter())
                .position(|profile| *profile == flower.profile)
                .unwrap_or(0);
            if let Some(shape) = pick_row(ui, theirs.shape, &theirs.profiles, shape) {
                let profile = PetalProfile::ALL[shape];
                // (A notched petal with no notch is given one.)
                let notch = match profile {
                    PetalProfile::Notched if flower.notch <= 0.0 => 0.16,
                    _ => flower.notch,
                };
                wanted = Some(Wanted::Made(Flower {
                    profile,
                    notch,
                    ..flower.clone()
                }));
            }
            let (shortest, longest) = PETAL_LENGTHS;
            let shares = [
                (said.length, flower.petal_length, shortest * 100.0..=longest * 100.0, 0),
                (said.width, flower.petal_width, 20.0..=200.0, 1),
                (theirs.root_width, flower.root_width, 5.0..=100.0, 2),
            ];
            for (title, share, range, which) in shares {
                let now = share * 100.0;
                let shown = percent(now);
                let row = ui.push_id(("petal-share", which), |ui| {
                    slider_row(ui, title, now, range, 1.0, &shown)
                });
                if let Some(now) = row.inner {
                    let mut new = flower.clone();
                    *[&mut new.petal_length, &mut new.petal_width, &mut new.root_width][which] = now / 100.0;
                    wanted = Some(Wanted::Tried(new));
                }
            }
            if flower.profile == PetalProfile::Notched {
                let now = flower.notch * 100.0;
                if let Some(now) = slider_row(ui, theirs.notch, now, 0.0..=50.0, 1.0, &percent(now)) {
                    wanted = Some(Wanted::Tried(Flower {
                        notch: now / 100.0,
                        ..flower.clone()
                    }));
                }
            }
            let turned = degrees(flower.petal_turn);
            let row = ui.push_id("petal-turn", |ui| {
                slider_row(ui, said.rotation, flower.petal_turn, -180.0..=180.0, 1.0, &turned)
            });
            if let Some(petal_turn) = row.inner {
                wanted = Some(Wanted::Tried(Flower {
                    petal_turn,
                    ..flower.clone()
                }));
            }
        }

        // The center: its thread, how large and how far off the head's
        // middle (since 0.3.16: across and down, a share of the head's
        // half width and height); and the line round it.
        let (shown, on) = self.section(ui, "center", part(FlowerPart::Center), Some(flower.center));
        if let Some(center) = on {
            wanted = Some(Wanted::Made(Flower {
                center,
                ..flower.clone()
            }));
        }
        if shown && flower.center {
            self.color_row(ui, settings, flower, Strands::Center, coloring, &mut wanted);
            let (smallest, largest) = CENTER_SIZES;
            let now = flower.center_size * 100.0;
            let sizes = smallest * 100.0..=largest * 100.0;
            if let Some(now) = slider_row(ui, said.size, now, sizes, 1.0, &percent(now)) {
                wanted = Some(Wanted::Tried(Flower {
                    center_size: now / 100.0,
                    ..flower.clone()
                }));
            }
            let away = CENTER_AWAY * 100.0;
            let offsets = [
                (theirs.offset_across, flower.center_offset.x),
                (theirs.offset_down, flower.center_offset.y),
            ];
            for (which, (title, share)) in offsets.into_iter().enumerate() {
                let now = share * 100.0;
                let row = ui.push_id(("center-offset", which), |ui| {
                    slider_row(ui, title, now, -away..=away, 1.0, &percent(now))
                });
                if let Some(now) = row.inner {
                    let mut new = flower.clone();
                    *[&mut new.center_offset.x, &mut new.center_offset.y][which] = now / 100.0;
                    wanted = Some(Wanted::Tried(new));
                }
            }
        }
        if flower.center {
            let (shown, on) = self.section(ui, "border", part(FlowerPart::Border), Some(flower.border));
            if let Some(border) = on {
                wanted = Some(Wanted::Made(Flower {
                    border,
                    ..flower.clone()
                }));
            }
            if shown && flower.border {
                self.color_row(ui, settings, flower, Strands::Border, coloring, &mut wanted);
            }
        }

        // The stem: its thread, how long, how wide, how it bows and how
        // much narrower it is at its foot.
        let (shown, on) = self.section(ui, "stem", part(FlowerPart::Stem), Some(flower.stem));
        if let Some(stem) = on {
            wanted = Some(Wanted::Made(Flower { stem, ..flower.clone() }));
        }
        if shown && flower.stem {
            self.color_row(ui, settings, flower, Strands::Stem, coloring, &mut wanted);
            let (least, most) = STEM_LENGTHS;
            let long = flower.stem_length;
            let row = ui.push_id("stem-length", |ui| {
                slider_row(ui, said.length, long, least..=most, 0.5, &length(long))
            });
            if let Some(stem_length) = row.inner {
                wanted = Some(Wanted::Tried(Flower {
                    stem_length,
                    ..flower.clone()
                }));
            }
            let (least, most) = STEM_WIDTHS;
            let wide = flower.stem_width;
            let row = ui.push_id("stem-width", |ui| {
                slider_row(ui, said.width, wide, least..=most, 0.1, &length(wide))
            });
            if let Some(stem_width) = row.inner {
                wanted = Some(Wanted::Tried(Flower {
                    stem_width,
                    ..flower.clone()
                }));
            }
            let bow = flower.stem_curve * 100.0;
            if let Some(bow) = slider_row(ui, theirs.curve, bow, -100.0..=100.0, 1.0, &percent(bow)) {
                wanted = Some(Wanted::Tried(Flower {
                    stem_curve: bow / 100.0,
                    ..flower.clone()
                }));
            }
            let taper = flower.stem_taper * 100.0;
            if let Some(taper) = slider_row(ui, theirs.taper, taper, 0.0..=100.0, 1.0, &percent(taper)) {
                wanted = Some(Wanted::Tried(Flower {
                    stem_taper: taper / 100.0,
                    ..flower.clone()
                }));
            }
        }

        // Its leaves, on the stem: how many, their shape, how long, how
        // wide, and their thread. (With no stem, nothing to set.)
        if flower.stem {
            let (shown, on) = self.section(ui, "leaves", said.leaves, Some(flower.leaves));
            if let Some(leaves) = on {
                wanted = Some(Wanted::Made(Flower {
                    leaves,
                    ..flower.clone()
                }));
            }
            if shown && flower.leaves {
                self.color_row(ui, settings, flower, Strands::Leaf, coloring, &mut wanted);
                let count = f64::from(flower.leaf_count);
                let shown = flower.leaf_count.to_string();
                let row = ui.push_id("leaf-count", |ui| {
                    slider_row(ui, said.count, count, 1.0..=f64::from(LEAVES_MOST), 1.0, &shown)
                });
                if let Some(count) = row.inner {
                    wanted = Some(Wanted::Tried(Flower {
                        leaf_count: count.round() as u32,
                        ..flower.clone()
                    }));
                }
                let shape = usize::from(flower.leaf_profile == LeafProfile::Pointed);
                let row = ui.push_id("leaf-shape", |ui| {
                    pick_row(ui, theirs.shape, &theirs.leaf_profiles, shape)
                });
                if let Some(shape) = row.inner {
                    wanted = Some(Wanted::Made(Flower {
                        leaf_profile: LeafProfile::ALL[shape],
                        ..flower.clone()
                    }));
                }
                let (least, most) = LEAF_LENGTHS;
                let long = flower.leaf_length;
                let row = ui.push_id("leaf-length", |ui| {
                    slider_row(ui, said.length, long, least..=most, 0.5, &length(long))
                });
                if let Some(leaf_length) = row.inner {
                    wanted = Some(Wanted::Tried(Flower {
                        leaf_length,
                        ..flower.clone()
                    }));
                }
                let wide = flower.leaf_width * 100.0;
                let row = ui.push_id("leaf-width", |ui| {
                    slider_row(ui, said.width, wide, 15.0..=100.0, 1.0, &percent(wide))
                });
                if let Some(wide) = row.inner {
                    wanted = Some(Wanted::Tried(Flower {
                        leaf_width: wide / 100.0,
                        ..flower.clone()
                    }));
                }
            }
        }

        // How the petals are sewn and which way, their thread, and the
        // threads of all of it in a palette.
        if self.section(ui, "appearance", theirs.appearance, None).0 {
            let mode = (FlowerMode::ALL.iter())
                .position(|mode| *mode == flower.mode)
                .unwrap_or(0);
            if let Some(mode) = pick_row(ui, theirs.stitch, &theirs.modes, mode) {
                wanted = Some(Wanted::Made(Flower {
                    mode: FlowerMode::ALL[mode],
                    ..flower.clone()
                }));
            }
            // (A line round each petal goes along it, whatever's set.)
            if flower.mode != FlowerMode::Outline {
                let way = usize::from(flower.direction == PetalDirection::Across);
                if let Some(way) = pick_row(ui, said.direction, &theirs.directions, way) {
                    wanted = Some(Wanted::Made(Flower {
                        direction: PetalDirection::ALL[way],
                        ..flower.clone()
                    }));
                }
            }
            self.color_row(ui, settings, flower, Strands::Petal, coloring, &mut wanted);
            if let Some(palette) = palette_row(ui, flower) {
                wanted = Some(Wanted::Made(palette.on(flower)));
            }
        }

        // How much detail at its size, and what's cut back under what's
        // sewn over it, and how far under it reaches.
        if self.section(ui, "optimization", theirs.optimization, None).0 {
            let detail = (FlowerDetail::ALL.iter())
                .position(|detail| *detail == flower.detail)
                .unwrap_or(0);
            if let Some(detail) = pick_row(ui, said.detail, &theirs.details, detail) {
                wanted = Some(Wanted::Made(Flower {
                    detail: FlowerDetail::ALL[detail],
                    ..flower.clone()
                }));
            }
            if let Some(optimize) = toggle_row(ui, theirs.cut_back, "", flower.optimize) {
                wanted = Some(Wanted::Made(Flower {
                    optimize,
                    ..flower.clone()
                }));
            }
            if flower.optimize {
                let shown = said.setting(flower.margin, 2, unit);
                if let Some(margin) = slider_row(ui, theirs.overlap, flower.margin, 0.0..=1.0, 0.05, &shown) {
                    wanted = Some(Wanted::Tried(Flower {
                        margin,
                        ..flower.clone()
                    }));
                }
            }
        }

        // How much its petals vary, and the seed they vary by: another,
        // another flower of the same kind.
        if self.section(ui, "variation", theirs.variation, None).0 {
            let now = flower.variation * 100.0;
            let row = ui.push_id("variation", |ui| {
                slider_row(ui, theirs.variation, now, 0.0..=100.0, 1.0, &percent(now))
            });
            if let Some(now) = row.inner {
                wanted = Some(Wanted::Tried(Flower {
                    variation: now / 100.0,
                    ..flower.clone()
                }));
            }
            let seed = f64::from(flower.seed);
            if let Some(seed) = slider_row(ui, said.seed, seed, 0.0..=SEEDS, 1.0, &format!("{seed:.0}")) {
                wanted = Some(Wanted::Tried(Flower {
                    seed: seed.round() as u32,
                    ..flower.clone()
                }));
            }
            ui.add_space(2.0);
            if widgets::capsule(ui, said.regenerate, false, true).clicked() {
                // (The next of them, and round to the first.)
                let seed = if f64::from(flower.seed) >= SEEDS {
                    0
                } else {
                    flower.seed + 1
                };
                wanted = Some(Wanted::Made(Flower { seed, ..flower.clone() }));
            }
            ui.add_space(6.0);
        }

        // What of it is made simpler at its size; and the flower left
        // as its parts, to change one by one.
        ui.add_space(6.0);
        rule(ui);
        ui.add_space(8.0);
        for said in left_said(&self.left_out(flower)) {
            note(ui, &said);
            ui.add_space(6.0);
        }
        ui.add_space(2.0);
        if widgets::capsule(ui, theirs.convert, false, true).clicked() {
            convert = true;
        }
        ui.add_space(6.0);
        note(ui, theirs.convert_note);
        ui.add_space(8.0);

        match wanted {
            Some(Wanted::Tried(new)) => {
                document.try_out(|design| {
                    design.set_smart(group, SmartKind::Flower(new.sound()));
                });
                self.trying = true;
            }
            Some(Wanted::Made(new)) => {
                document.change(|design| design.set_smart(group, SmartKind::Flower(new.sound())).then_some(()));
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

    /// What of the flower is made simpler at its size: worked out again
    /// only when it's set otherwise.
    fn left_out(&mut self, flower: &Flower) -> Vec<FlowerLeft> {
        match &self.left_out {
            Some((was, left)) if was == flower => left.clone(),
            _ => {
                let left = flower.made().left_out;
                self.left_out = Some((flower.clone(), left.clone()));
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
        flower: &Flower,
        which: Strands,
        coloring: Option<Strands>,
        wanted: &mut Option<Wanted>,
    ) {
        if let Some(chosen) = self.coloring.row(ui, settings, which, which.of(flower), coloring) {
            let mut new = flower.clone();
            *which.of_mut(&mut new) = chosen;
            *wanted = Some(Wanted::Made(new));
        }
    }
}

/// What's said of what was left out of a flower: the parts not sewn,
/// in a line; and what's made simpler, in another. Nothing, of nothing.
fn left_said(left: &[FlowerLeft]) -> Vec<String> {
    let theirs = &words().flower;
    let part = |part: FlowerPart| theirs.parts[FlowerPart::ALL.iter().position(|each| *each == part).unwrap_or(0)];
    let mut parts: Vec<&str> = Vec::new();
    let mut simpler: Vec<String> = Vec::new();
    for each in left {
        match each {
            FlowerLeft::Part(FlowerPart::Leaf) => parts.push(words().leaves),
            FlowerLeft::Part(which) => parts.push(part(*which)),
            FlowerLeft::Petals(count) => simpler.push(theirs.fewer_petals.replace("{}", &count.to_string())),
            FlowerLeft::Notches => simpler.push(theirs.no_notches.to_string()),
            FlowerLeft::Variation => simpler.push(theirs.no_variation.to_string()),
            FlowerLeft::Satin => simpler.push(theirs.filled.to_string()),
        }
    }
    let mut said = Vec::new();
    if !parts.is_empty() {
        said.push(theirs.not_sewn.replace("{}", &parts.join(", ")));
    }
    if !simpler.is_empty() {
        said.push(theirs.simplified.replace("{}", &simpler.join(", ")));
    }
    said
}

/// The preset a flower is set as, in a box that opens on them all:
/// Custom, where it's none. Gives another chosen, when one is.
fn preset_row(ui: &mut Ui, flower: &Flower) -> Option<FlowerPreset> {
    let said = words();
    let now = FlowerPreset::of(flower);
    let shown = now.map_or(said.custom_pattern, preset_name);
    let room = titled(ui, said.preset);
    let mut inside = beside(ui, said.preset, room, true);
    let button = widgets::choice_box(&mut inside, said.preset, shown, room.width());
    let mut chosen = None;
    egui::Popup::menu(&button)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(4.0)
        .show(|ui| {
            for preset in FlowerPreset::ALL {
                if (ui.add(egui::Button::new(preset_name(preset)).selected(now == Some(preset)))).clicked() {
                    chosen = Some(preset);
                }
            }
        });
    chosen.filter(|chosen| now != Some(*chosen))
}

/// The palette a flower's threads are, in a box that opens on them all:
/// Custom, where they're none of them. Gives another chosen, when one
/// is.
fn palette_row(ui: &mut Ui, flower: &Flower) -> Option<FlowerPalette> {
    let said = words();
    let theirs = &said.flower;
    let name = |palette: FlowerPalette| {
        let at = (FlowerPalette::ALL.iter())
            .position(|each| *each == palette)
            .unwrap_or(0);
        theirs.palettes[at]
    };
    let now = FlowerPalette::of(flower);
    let shown = now.map_or(said.custom_pattern, name);
    let room = titled(ui, theirs.palette);
    let mut inside = beside(ui, theirs.palette, room, true);
    let button = widgets::choice_box(&mut inside, theirs.palette, shown, room.width());
    let mut chosen = None;
    egui::Popup::menu(&button)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(4.0)
        .show(|ui| {
            for palette in FlowerPalette::ALL {
                if (ui.add(egui::Button::new(name(palette)).selected(now == Some(palette)))).clicked() {
                    chosen = Some(palette);
                }
            }
        });
    chosen.filter(|chosen| now != Some(*chosen))
}

/// What a preset is called, in the language the app speaks.
pub(crate) fn preset_name(preset: FlowerPreset) -> &'static str {
    let at = (FlowerPreset::ALL.iter()).position(|each| *each == preset).unwrap_or(0);
    words().flower.presets[at]
}

/// The flower that's picked, where one is and nothing else: its group,
/// and what it's set as.
pub(crate) fn picked_flower(document: &Document) -> Option<(GroupId, Flower)> {
    let design = &document.design;
    let picked = document.selection();
    let group = design.smart_of(*picked.first()?)?;
    let flower = design.smart(group)?.of.flower()?.clone();
    let members = design.smart_members(group);
    let whole = picked.len() == members.len() && members.iter().all(|member| picked.contains(member));
    (whole && document.picked_references().is_empty()).then_some((group, flower))
}

/// Adds a flower to the design, sewn last: a group of its parts, named
/// as a new flower is ("Flower 2"), its parts named in the language the
/// app speaks ("Petal 3"); one change, all of it picked. None, of a
/// flower that's nothing to sew.
pub(crate) fn add_flower(document: &mut Document, flower: Flower) -> Option<GroupId> {
    let name = flower_name(&document.design);
    let group = document.change(|design| design.add_smart(SmartKind::Flower(flower), &name, part_names()))?;
    let members = document.design.smart_members(group);
    document.select(&members);
    Some(group)
}

/// What a new flower is called: "Flower" numbered, the first number no
/// group has.
pub(crate) fn flower_name(design: &Design) -> String {
    let flower = words().flower.flower;
    (1..)
        .map(|n| format!("{flower} {n}"))
        .find(|name| design.groups.iter().all(|group| group.name != *name))
        .unwrap_or_else(|| flower.to_string())
}

/// What a flower's parts are called, in the language the app speaks, by
/// what the engine calls them: a petal's and a leaf's are numbered.
pub(crate) fn part_names() -> BTreeMap<String, String> {
    (FlowerPart::ALL.iter())
        .zip(words().flower.parts)
        .map(|(part, name)| (part.key().to_string(), name.to_string()))
        .collect()
}
