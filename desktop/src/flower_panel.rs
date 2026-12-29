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
//!
//! Since 0.4.0: how its petals stand (round the middle in rings, in a
//! spiral, a cup), how they bend and their edges, in the Petals section;
//! One Petal, after it, which sets a petal picked from a list by itself
//! (its length, width, turn, shape and thread), outlined on the cloth
//! while the section's open, and Reset Petal; the center's style and its
//! detail; fibers over the petals, a section with its switch; the stem's
//! lean; and how the leaves stand, lean and spread, and their veins.

use crate::document::Document;
use crate::settings::Settings;
use crate::smart_panel::{self, Coloring};
use crate::stitch::{beside, degrees, note, percent, pick_row, rule, slider_row, titled, toggle_row};
use crate::tools::Asked;
use crate::widgets;
use crate::words::words;
use broidy_engine::model::{
    CENTER_AWAY, CENTER_COUNTS, CENTER_SIZES, CUP_PETALS, CenterStyle, Color, Design, FIBRE_LENGTHS, FLOWER_LEAST,
    FLOWER_MOST, Flower, FlowerArrangement, FlowerDetail, FlowerLeft, FlowerMode, FlowerPalette, FlowerPart,
    FlowerPreset, FlowerStyle, GroupId, LEAF_ANGLES, LEAF_FROM, LEAF_SPREAD, LEAVES_MOST, LeafArrangement, LeafProfile,
    OWN_LENGTHS, OWN_TURNS, OWN_WIDTHS, PETAL_LENGTHS, PETALS, PetalDirection, PetalOverride, PetalProfile,
    RING_REACHES, RINGS, SPIRAL_TURNS, STEM_ANGLES, STEM_LENGTHS, SmartKind, Strand, VEINS_MOST, petal_key, petal_of,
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

/// Which of a flower's threads: since 0.4.0, its inner rings', its
/// fibers', its center's detail's, its leaves' veins' (each, where it
/// has none of its own, as the flower has it: the shade it's sewn in is
/// the one shown), and a petal's set by itself, by its ring and number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Strands {
    Petal,
    Center,
    Border,
    Stem,
    Leaf,
    Inner,
    Fiber,
    Detail,
    Vein,
    Own(u32, u32),
}

impl Strands {
    /// The thread it's sewn in.
    fn of(self, flower: &Flower) -> Strand {
        match self {
            Strands::Petal => flower.petal_thread.clone(),
            Strands::Center => flower.center_thread.clone(),
            Strands::Border => flower.border_thread.clone(),
            Strands::Stem => flower.stem_thread.clone(),
            Strands::Leaf => flower.leaf_thread.clone(),
            Strands::Inner => flower.inner_strand(),
            Strands::Fiber => flower.fibre_strand(),
            Strands::Detail => flower.detail_strand(),
            Strands::Vein => flower.vein_strand(),
            Strands::Own(ring, petal) => (flower.petal_set(ring, petal))
                .and_then(|own| own.thread.clone())
                .unwrap_or_else(|| match ring {
                    1 => flower.petal_thread.clone(),
                    _ => flower.inner_strand(),
                }),
        }
    }

    /// The flower with it sewn in `strand`.
    fn set(self, flower: &Flower, strand: Strand) -> Flower {
        let mut new = flower.clone();
        match self {
            Strands::Petal => new.petal_thread = strand,
            Strands::Center => new.center_thread = strand,
            Strands::Border => new.border_thread = strand,
            Strands::Stem => new.stem_thread = strand,
            Strands::Leaf => new.leaf_thread = strand,
            Strands::Inner => new.inner_thread = Some(Box::new(strand)),
            Strands::Fiber => new.fibre_thread = Some(Box::new(strand)),
            Strands::Detail => new.detail_thread = Some(Box::new(strand)),
            Strands::Vein => new.vein_thread = Some(Box::new(strand)),
            Strands::Own(ring, petal) => {
                let own = (flower.petal_set(ring, petal).cloned()).unwrap_or_else(|| PetalOverride::of(ring, petal));
                return flower.with_petal(PetalOverride {
                    thread: Some(strand),
                    ..own
                });
            }
        }
        new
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
pub struct FlowerPanel {
    /// The sections folded shut, by what they go by: One Petal, to begin
    /// with, so no petal's outlined on the cloth until it's opened.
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
    /// The petal One Petal sets by itself, of the flower it's of: its
    /// ring and number (since 0.4.0). Another flower's, the first petal.
    petal: Option<(GroupId, u32, u32)>,
    /// The petal to outline on the cloth, as the panel was last shown:
    /// whose it is and its part's key. None, with One Petal shut, or the
    /// petal not made.
    outlined: Option<(GroupId, String)>,
}

impl Default for FlowerPanel {
    fn default() -> Self {
        FlowerPanel {
            shut: vec![ONE_PETAL],
            coloring: Coloring::default(),
            trying: false,
            left_out: None,
            petal: None,
            outlined: None,
        }
    }
}

/// What One Petal's section goes by.
const ONE_PETAL: &str = "one-petal";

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
            let new = which.set(&flower, Strand::of(color));
            document.change(|design| design.set_smart(group, SmartKind::Flower(new)).then_some(()));
        }
        true
    }

    /// The petal One Petal sets by itself, to outline on the cloth: the
    /// flower's group and the petal's key, as the panel was last shown.
    pub(crate) fn outlined(&self) -> Option<(GroupId, String)> {
        self.outlined.clone()
    }

    /// No flower's picked: no petal of one is outlined.
    pub(crate) fn unshown(&mut self) {
        self.outlined = None;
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
        // (As a flower of its style comes: what each slider comes set to.)
        let usual = &Flower::of(flower.style);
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
            if let Some(width) = slider_row(
                ui,
                said.width,
                flower.width,
                usual.width,
                sizes.clone(),
                0.5,
                &length(flower.width),
            ) {
                wanted = Some(Wanted::Tried(Flower {
                    width,
                    ..flower.clone()
                }));
            }
            if let Some(height) = slider_row(
                ui,
                said.height,
                flower.height,
                usual.height,
                sizes,
                0.5,
                &length(flower.height),
            ) {
                wanted = Some(Wanted::Tried(Flower {
                    height,
                    ..flower.clone()
                }));
            }
            if let Some(turn) = slider_row(
                ui,
                said.rotation,
                flower.turn,
                usual.turn,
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

        // Its petals: how they stand (since 0.4.0), how many, their
        // shape, how long, how wide, how wide at the root, a notch's
        // depth, and how far round they're turned; round the middle, in
        // how many rings, how far out an inner one reaches, how far it's
        // turned and its thread; and, but in a spiral, how they bend and
        // their edges.
        if self.section(ui, "petals", theirs.petals, None).0 {
            let arrangement = (FlowerArrangement::ALL.iter())
                .position(|each| *each == flower.arrangement)
                .unwrap_or(0);
            if let Some(arrangement) = pick_row(ui, theirs.arrangement, &theirs.arrangements, arrangement) {
                wanted = Some(Wanted::Made(Flower {
                    arrangement: FlowerArrangement::ALL[arrangement],
                    ..flower.clone()
                }));
            }
            let (least, most) = match flower.arrangement {
                FlowerArrangement::Cup => CUP_PETALS,
                _ => PETALS,
            };
            let count = f64::from(flower.petals);
            let range = f64::from(least)..=f64::from(most);
            if let Some(count) = slider_row(
                ui,
                said.count,
                count,
                f64::from(usual.petals),
                range,
                1.0,
                &flower.petals.to_string(),
            ) {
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
                    let comes = [usual.petal_length, usual.petal_width, usual.root_width][which] * 100.0;
                    slider_row(ui, title, now, comes, range, 1.0, &shown)
                });
                if let Some(now) = row.inner {
                    let mut new = flower.clone();
                    *[&mut new.petal_length, &mut new.petal_width, &mut new.root_width][which] = now / 100.0;
                    wanted = Some(Wanted::Tried(new));
                }
            }
            if flower.profile == PetalProfile::Notched && flower.arrangement == FlowerArrangement::Radial {
                let now = flower.notch * 100.0;
                if let Some(now) = slider_row(
                    ui,
                    theirs.notch,
                    now,
                    usual.notch * 100.0,
                    0.0..=50.0,
                    1.0,
                    &percent(now),
                ) {
                    wanted = Some(Wanted::Tried(Flower {
                        notch: now / 100.0,
                        ..flower.clone()
                    }));
                }
            }
            let turned = degrees(flower.petal_turn);
            let row = ui.push_id("petal-turn", |ui| {
                slider_row(
                    ui,
                    said.rotation,
                    flower.petal_turn,
                    usual.petal_turn,
                    -180.0..=180.0,
                    1.0,
                    &turned,
                )
            });
            if let Some(petal_turn) = row.inner {
                wanted = Some(Wanted::Tried(Flower {
                    petal_turn,
                    ..flower.clone()
                }));
            }
            if flower.arrangement == FlowerArrangement::Radial {
                let (least, most) = RINGS;
                let rings = f64::from(flower.rings);
                let range = f64::from(least)..=f64::from(most);
                if let Some(rings) = slider_row(
                    ui,
                    theirs.rings,
                    rings,
                    f64::from(usual.rings),
                    range,
                    1.0,
                    &flower.rings.to_string(),
                ) {
                    wanted = Some(Wanted::Tried(Flower {
                        rings: rings.round() as u32,
                        ..flower.clone()
                    }));
                }
                if flower.rings > 1 {
                    let (least, most) = RING_REACHES;
                    let reach = flower.ring_reach * 100.0;
                    let range = least * 100.0..=most * 100.0;
                    if let Some(reach) = slider_row(
                        ui,
                        theirs.ring_reach,
                        reach,
                        usual.ring_reach * 100.0,
                        range,
                        1.0,
                        &percent(reach),
                    ) {
                        wanted = Some(Wanted::Tried(Flower {
                            ring_reach: reach / 100.0,
                            ..flower.clone()
                        }));
                    }
                    let stagger = flower.ring_stagger * 100.0;
                    if let Some(stagger) = slider_row(
                        ui,
                        theirs.stagger,
                        stagger,
                        usual.ring_stagger * 100.0,
                        0.0..=100.0,
                        1.0,
                        &percent(stagger),
                    ) {
                        wanted = Some(Wanted::Tried(Flower {
                            ring_stagger: stagger / 100.0,
                            ..flower.clone()
                        }));
                    }
                    self.color_row_called(
                        ui,
                        settings,
                        theirs.inner,
                        flower,
                        Strands::Inner,
                        coloring,
                        &mut wanted,
                    );
                }
            }
            // (A rose's petals curl round each other: their edges are
            // their own.)
            if flower.arrangement != FlowerArrangement::Spiral {
                let bent = flower.curvature * 100.0;
                let row = ui.push_id("petal-curvature", |ui| {
                    slider_row(
                        ui,
                        theirs.curvature,
                        bent,
                        usual.curvature * 100.0,
                        -100.0..=100.0,
                        1.0,
                        &percent(bent),
                    )
                });
                if let Some(bent) = row.inner {
                    wanted = Some(Wanted::Tried(Flower {
                        curvature: bent / 100.0,
                        ..flower.clone()
                    }));
                }
                let edges = [(theirs.wave, flower.wave), (theirs.scallop, flower.scallop)];
                for (which, (title, share)) in edges.into_iter().enumerate() {
                    let now = share * 100.0;
                    let row = ui.push_id(("petal-edge", which), |ui| {
                        slider_row(
                            ui,
                            title,
                            now,
                            [usual.wave, usual.scallop][which] * 100.0,
                            0.0..=100.0,
                            1.0,
                            &percent(now),
                        )
                    });
                    if let Some(now) = row.inner {
                        let mut new = flower.clone();
                        *[&mut new.wave, &mut new.scallop][which] = now / 100.0;
                        wanted = Some(Wanted::Tried(new));
                    }
                }
            }
        }

        // One petal set by itself (since 0.4.0).
        self.one_petal(ui, document, settings, group, flower, coloring, &mut wanted);

        // The center: its thread, how large and how far off the head's
        // middle (since 0.3.16: across and down, a share of the head's
        // half width and height); how it's sewn, how many seeds or
        // stamens or how many times round, and their thread (since
        // 0.4.0); and the line round it. (A cup has none.)
        let cup = flower.arrangement == FlowerArrangement::Cup;
        let (shown, on) = match cup {
            true => (false, None),
            false => self.section(ui, "center", part(FlowerPart::Center), Some(flower.center)),
        };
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
            if let Some(now) = slider_row(ui, said.size, now, usual.center_size * 100.0, sizes, 1.0, &percent(now)) {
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
                    let comes = [usual.center_offset.x, usual.center_offset.y][which] * 100.0;
                    slider_row(ui, title, now, comes, -away..=away, 1.0, &percent(now))
                });
                if let Some(now) = row.inner {
                    let mut new = flower.clone();
                    *[&mut new.center_offset.x, &mut new.center_offset.y][which] = now / 100.0;
                    wanted = Some(Wanted::Tried(new));
                }
            }
            let style = (CenterStyle::ALL.iter())
                .position(|each| *each == flower.center_style)
                .unwrap_or(0);
            let row = ui.push_id("center-style", |ui| {
                pick_row(ui, said.style, &theirs.center_styles, style)
            });
            if let Some(style) = row.inner {
                wanted = Some(Wanted::Made(Flower {
                    center_style: CenterStyle::ALL[style],
                    ..flower.clone()
                }));
            }
            match flower.center_style {
                // How many, or as many as suit it (none).
                CenterStyle::Seeds | CenterStyle::Stamens => {
                    let title = theirs.center_styles[style];
                    let (least, most) = CENTER_COUNTS;
                    let count = f64::from(flower.center_count);
                    let shown = match flower.center_count {
                        0 => theirs.details[0].to_string(),
                        count => count.to_string(),
                    };
                    let range = f64::from(least - 1)..=f64::from(most);
                    // (As many as suit it is none, kept as 0 and set at the
                    // rail's left end, one under the least: the mark is
                    // where the knob is for it.)
                    let comes = match usual.center_count {
                        0 if flower.center_count > 0 => f64::from(least - 1),
                        count => f64::from(count),
                    };
                    if let Some(count) = slider_row(ui, title, count, comes, range, 1.0, &shown) {
                        let count = count.round() as u32;
                        wanted = Some(Wanted::Tried(Flower {
                            center_count: if count < least { 0 } else { count },
                            ..flower.clone()
                        }));
                    }
                }
                CenterStyle::Spiral => {
                    let (least, most) = SPIRAL_TURNS;
                    let turns = flower.spiral_turns;
                    let shown = format!("{turns:.1}");
                    if let Some(turns) =
                        slider_row(ui, theirs.turns, turns, usual.spiral_turns, least..=most, 0.5, &shown)
                    {
                        wanted = Some(Wanted::Tried(Flower {
                            spiral_turns: turns,
                            ..flower.clone()
                        }));
                    }
                }
                CenterStyle::Solid | CenterStyle::Textured => {}
            }
            if flower.center_style != CenterStyle::Solid {
                let title = part(FlowerPart::Detail);
                self.color_row_called(ui, settings, title, flower, Strands::Detail, coloring, &mut wanted);
            }
        }
        if flower.center && !cup {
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

        // Fibers out from the petals' roots over them (since 0.4.0): how
        // far out, and their thread. (A cup has no middle for them.)
        if !cup {
            let (shown, on) = self.section(ui, "fibres", part(FlowerPart::Fibres), Some(flower.fibres));
            if let Some(fibres) = on {
                wanted = Some(Wanted::Made(Flower {
                    fibres,
                    ..flower.clone()
                }));
            }
            if shown && flower.fibres {
                self.color_row(ui, settings, flower, Strands::Fiber, coloring, &mut wanted);
                let (least, most) = FIBRE_LENGTHS;
                let long = flower.fibre_length * 100.0;
                let row = ui.push_id("fibre-length", |ui| {
                    slider_row(
                        ui,
                        said.length,
                        long,
                        usual.fibre_length * 100.0,
                        least * 100.0..=most * 100.0,
                        1.0,
                        &percent(long),
                    )
                });
                if let Some(long) = row.inner {
                    wanted = Some(Wanted::Tried(Flower {
                        fibre_length: long / 100.0,
                        ..flower.clone()
                    }));
                }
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
                slider_row(
                    ui,
                    said.length,
                    long,
                    usual.stem_length,
                    least..=most,
                    0.5,
                    &length(long),
                )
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
                slider_row(ui, said.width, wide, usual.stem_width, least..=most, 0.1, &length(wide))
            });
            if let Some(stem_width) = row.inner {
                wanted = Some(Wanted::Tried(Flower {
                    stem_width,
                    ..flower.clone()
                }));
            }
            let bow = flower.stem_curve * 100.0;
            if let Some(bow) = slider_row(
                ui,
                theirs.curve,
                bow,
                usual.stem_curve * 100.0,
                -100.0..=100.0,
                1.0,
                &percent(bow),
            ) {
                wanted = Some(Wanted::Tried(Flower {
                    stem_curve: bow / 100.0,
                    ..flower.clone()
                }));
            }
            let taper = flower.stem_taper * 100.0;
            if let Some(taper) = slider_row(
                ui,
                theirs.taper,
                taper,
                usual.stem_taper * 100.0,
                0.0..=100.0,
                1.0,
                &percent(taper),
            ) {
                wanted = Some(Wanted::Tried(Flower {
                    stem_taper: taper / 100.0,
                    ..flower.clone()
                }));
            }
            // How far it leans (since 0.4.0).
            let (least, most) = STEM_ANGLES;
            let lean = flower.stem_angle;
            let row = ui.push_id("stem-angle", |ui| {
                slider_row(
                    ui,
                    theirs.angle,
                    lean,
                    usual.stem_angle,
                    least..=most,
                    1.0,
                    &degrees(lean),
                )
            });
            if let Some(stem_angle) = row.inner {
                wanted = Some(Wanted::Tried(Flower {
                    stem_angle,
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
                    slider_row(
                        ui,
                        said.count,
                        count,
                        f64::from(usual.leaf_count),
                        1.0..=f64::from(LEAVES_MOST),
                        1.0,
                        &shown,
                    )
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
                    slider_row(
                        ui,
                        said.length,
                        long,
                        usual.leaf_length,
                        least..=most,
                        0.5,
                        &length(long),
                    )
                });
                if let Some(leaf_length) = row.inner {
                    wanted = Some(Wanted::Tried(Flower {
                        leaf_length,
                        ..flower.clone()
                    }));
                }
                let wide = flower.leaf_width * 100.0;
                let row = ui.push_id("leaf-width", |ui| {
                    slider_row(
                        ui,
                        said.width,
                        wide,
                        usual.leaf_width * 100.0,
                        15.0..=100.0,
                        1.0,
                        &percent(wide),
                    )
                });
                if let Some(wide) = row.inner {
                    wanted = Some(Wanted::Tried(Flower {
                        leaf_width: wide / 100.0,
                        ..flower.clone()
                    }));
                }
                self.leaves_placed(ui, settings, flower, coloring, &mut wanted);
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
                if let Some(margin) =
                    slider_row(ui, theirs.overlap, flower.margin, usual.margin, 0.0..=1.0, 0.05, &shown)
                {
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
                slider_row(
                    ui,
                    theirs.variation,
                    now,
                    usual.variation * 100.0,
                    0.0..=100.0,
                    1.0,
                    &percent(now),
                )
            });
            if let Some(now) = row.inner {
                wanted = Some(Wanted::Tried(Flower {
                    variation: now / 100.0,
                    ..flower.clone()
                }));
            }
            let seed = f64::from(flower.seed);
            if let Some(seed) = slider_row(
                ui,
                said.seed,
                seed,
                f64::from(usual.seed),
                0.0..=SEEDS,
                1.0,
                &format!("{seed:.0}"),
            ) {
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
        self.color_row_called(ui, settings, words().color, flower, which, coloring, wanted);
    }

    /// A part's thread as [`FlowerPanel::color_row`] has it, under a
    /// title of its own.
    #[allow(clippy::too_many_arguments)]
    fn color_row_called(
        &mut self,
        ui: &mut Ui,
        settings: &mut Settings,
        title: &str,
        flower: &Flower,
        which: Strands,
        coloring: Option<Strands>,
        wanted: &mut Option<Wanted>,
    ) {
        let now = which.of(flower);
        if let Some(chosen) = self.coloring.row_called(ui, settings, title, which, &now, coloring) {
            *wanted = Some(Wanted::Made(which.set(flower, chosen)));
        }
    }

    /// One Petal (since 0.4.0): a petal picked from a list, the flower's
    /// first to begin with, outlined on the cloth while the section's
    /// open, set by itself: how long and how wide, as a share of what the
    /// flower gives it, how far it's turned about its root, its shape and
    /// its thread, each in place of the flower's; and Reset Petal, which
    /// makes it as every petal is. A petal that isn't made, there being
    /// fewer or the flower too small, is said to be so; what it's set as
    /// is kept.
    #[allow(clippy::too_many_arguments)]
    fn one_petal(
        &mut self,
        ui: &mut Ui,
        document: &Document,
        settings: &mut Settings,
        group: GroupId,
        flower: &Flower,
        coloring: Option<Strands>,
        wanted: &mut Option<Wanted>,
    ) {
        let said = words();
        let theirs = &said.flower;
        self.outlined = None;
        if !self.section(ui, ONE_PETAL, theirs.one_petal, None).0 {
            return;
        }
        // The petals made, by their parts; and those set by themselves.
        let made: Vec<(u32, u32)> = (document.design.smart(group).into_iter())
            .flat_map(|smart| &smart.parts)
            .filter_map(|part| petal_of(&part.part))
            .collect();
        let mut listed = made.clone();
        let own = (flower.petal_overrides.iter()).map(|own| (own.ring, own.petal));
        let mut chosen = match self.petal {
            Some((of, ring, petal)) if of == group => (ring, petal),
            _ => made.iter().min().copied().unwrap_or((1, 1)),
        };
        for petal in own.chain([chosen]) {
            if !listed.contains(&petal) {
                listed.push(petal);
            }
        }
        listed.sort();
        if let Some(picked) = petal_row(ui, &listed, chosen) {
            chosen = picked;
        }
        self.petal = Some((group, chosen.0, chosen.1));
        let (ring, petal) = chosen;
        if made.contains(&chosen) {
            self.outlined = Some((group, petal_key(ring, petal)));
        } else {
            ui.add_space(4.0);
            note(ui, theirs.petal_not_made);
            ui.add_space(4.0);
        }
        let own = (flower.petal_set(ring, petal).cloned()).unwrap_or_else(|| PetalOverride::of(ring, petal));
        let shares = [
            (said.length, own.length, OWN_LENGTHS, 0),
            (said.width, own.width, OWN_WIDTHS, 1),
        ];
        for (title, share, (least, most), which) in shares {
            let said_or = |share: Option<f64>| share.unwrap_or(1.0) * 100.0;
            let now = said_or(share);
            let row = ui.push_id(("own-share", which), |ui| {
                slider_row(
                    ui,
                    title,
                    now,
                    said_or(None),
                    least * 100.0..=most * 100.0,
                    1.0,
                    &percent(now),
                )
            });
            if let Some(now) = row.inner {
                let mut set = own.clone();
                *[&mut set.length, &mut set.width][which] = Some(now / 100.0);
                *wanted = Some(Wanted::Tried(flower.with_petal(set)));
            }
        }
        let (least, most) = OWN_TURNS;
        let said_or = |turn: Option<f64>| turn.unwrap_or(0.0);
        let turn = said_or(own.turn);
        let row = ui.push_id("own-turn", |ui| {
            slider_row(
                ui,
                said.rotation,
                turn,
                said_or(None),
                least..=most,
                1.0,
                &degrees(turn),
            )
        });
        if let Some(turn) = row.inner {
            *wanted = Some(Wanted::Tried(flower.with_petal(PetalOverride {
                turn: Some(turn),
                ..own.clone()
            })));
        }
        let profile = own.profile.unwrap_or(flower.profile);
        let shape = (PetalProfile::ALL.iter())
            .position(|each| *each == profile)
            .unwrap_or(0);
        let row = ui.push_id("own-shape", |ui| pick_row(ui, theirs.shape, &theirs.profiles, shape));
        if let Some(shape) = row.inner {
            *wanted = Some(Wanted::Made(flower.with_petal(PetalOverride {
                profile: Some(PetalProfile::ALL[shape]),
                ..own.clone()
            })));
        }
        self.color_row(ui, settings, flower, Strands::Own(ring, petal), coloring, wanted);
        ui.add_space(4.0);
        if widgets::capsule(ui, theirs.reset_petal, false, !own.is_empty()).clicked() {
            *wanted = Some(Wanted::Made(flower.without_petal(ring, petal)));
        }
        ui.add_space(6.0);
        note(ui, theirs.petal_note);
        ui.add_space(6.0);
    }

    /// How its leaves stand on the stem, how far they lean out from it,
    /// where the first is and how far down they spread; and their veins,
    /// switched on, how many pairs branch from each one's middle and
    /// their thread (since 0.4.0).
    fn leaves_placed(
        &mut self,
        ui: &mut Ui,
        settings: &mut Settings,
        flower: &Flower,
        coloring: Option<Strands>,
        wanted: &mut Option<Wanted>,
    ) {
        let said = words();
        let theirs = &said.flower;
        let usual = &Flower::of(flower.style);
        let placed = (LeafArrangement::ALL.iter())
            .position(|each| *each == flower.leaf_arrangement)
            .unwrap_or(0);
        let row = ui.push_id("leaf-arrangement", |ui| {
            pick_row(ui, theirs.arrangement, &theirs.leaf_arrangements, placed)
        });
        if let Some(placed) = row.inner {
            *wanted = Some(Wanted::Made(Flower {
                leaf_arrangement: LeafArrangement::ALL[placed],
                ..flower.clone()
            }));
        }
        let (least, most) = LEAF_ANGLES;
        let lean = flower.leaf_angle;
        let row = ui.push_id("leaf-angle", |ui| {
            slider_row(
                ui,
                theirs.angle,
                lean,
                usual.leaf_angle,
                least..=most,
                1.0,
                &degrees(lean),
            )
        });
        if let Some(leaf_angle) = row.inner {
            *wanted = Some(Wanted::Tried(Flower {
                leaf_angle,
                ..flower.clone()
            }));
        }
        let shares = [
            (theirs.from, flower.leaf_from, LEAF_FROM, 0),
            (theirs.spread, flower.leaf_spread, LEAF_SPREAD, 1),
        ];
        for (title, share, (least, most), which) in shares {
            let now = share * 100.0;
            let row = ui.push_id(("leaf-place", which), |ui| {
                slider_row(
                    ui,
                    title,
                    now,
                    [usual.leaf_from, usual.leaf_spread][which] * 100.0,
                    least * 100.0..=most * 100.0,
                    1.0,
                    &percent(now),
                )
            });
            if let Some(now) = row.inner {
                let mut new = flower.clone();
                *[&mut new.leaf_from, &mut new.leaf_spread][which] = now / 100.0;
                *wanted = Some(Wanted::Tried(new));
            }
        }
        let veins = theirs.parts[FlowerPart::ALL
            .iter()
            .position(|each| *each == FlowerPart::Vein)
            .unwrap_or(0)];
        if let Some(on) = toggle_row(ui, veins, "", flower.veins) {
            *wanted = Some(Wanted::Made(Flower {
                veins: on,
                ..flower.clone()
            }));
        }
        if flower.veins {
            let count = f64::from(flower.vein_count);
            let shown = flower.vein_count.to_string();
            let range = 0.0..=f64::from(VEINS_MOST);
            if let Some(count) = slider_row(
                ui,
                theirs.branches,
                count,
                f64::from(usual.vein_count),
                range,
                1.0,
                &shown,
            ) {
                *wanted = Some(Wanted::Tried(Flower {
                    vein_count: count.round() as u32,
                    ..flower.clone()
                }));
            }
            self.color_row_called(ui, settings, veins, flower, Strands::Vein, coloring, wanted);
        }
    }
}

/// What a petal is called, by its ring and number, in the language the
/// app speaks: "Petal 3", "Inner Petal 3" (since 0.4.0).
fn petal_name(ring: u32, petal: u32) -> String {
    let key = petal_key(ring, petal);
    let names = part_names();
    match FlowerPart::of(&key) {
        Some((part, Some(number))) => {
            let name = names.get(part.key()).map_or(part.name(), String::as_str);
            format!("{name} {number}")
        }
        _ => key,
    }
}

/// Which petal One Petal sets, in a box that opens on the petals listed.
/// Gives another chosen, when one is.
fn petal_row(ui: &mut Ui, listed: &[(u32, u32)], now: (u32, u32)) -> Option<(u32, u32)> {
    let title = words().flower.parts[FlowerPart::ALL
        .iter()
        .position(|each| *each == FlowerPart::Petal)
        .unwrap_or(0)];
    let room = titled(ui, title);
    let mut inside = beside(ui, "one-petal", room, true);
    let shown = petal_name(now.0, now.1);
    let button = widgets::choice_box(&mut inside, title, &shown, room.width());
    let mut chosen = None;
    egui::Popup::menu(&button)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(4.0)
        .show(|ui| {
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for petal in listed {
                    let name = petal_name(petal.0, petal.1);
                    if (ui.add(egui::Button::new(name).selected(*petal == now))).clicked() {
                        chosen = Some(*petal);
                    }
                }
            });
        });
    chosen.filter(|chosen| *chosen != now)
}

/// What's said of what was left out of a flower: the parts not sewn,
/// in a line; and what's made simpler, in another. Nothing, of nothing.
fn left_said(left: &[FlowerLeft]) -> Vec<String> {
    let theirs = &words().flower;
    let part = |part: FlowerPart| theirs.parts[FlowerPart::ALL.iter().position(|each| *each == part).unwrap_or(0)];
    let mut parts: Vec<&str> = Vec::new();
    let mut simpler: Vec<String> = Vec::new();
    let mut own: Vec<String> = Vec::new();
    for each in left {
        match each {
            FlowerLeft::Part(FlowerPart::Leaf) => parts.push(words().leaves),
            FlowerLeft::Part(which) => parts.push(part(*which)),
            FlowerLeft::Petals(count) => simpler.push(theirs.fewer_petals.replace("{}", &count.to_string())),
            FlowerLeft::Notches => simpler.push(theirs.no_notches.to_string()),
            FlowerLeft::Variation => simpler.push(theirs.no_variation.to_string()),
            FlowerLeft::Satin => simpler.push(theirs.filled.to_string()),
            FlowerLeft::Rings(count) => simpler.push(theirs.fewer_rings.replace("{}", &count.to_string())),
            FlowerLeft::Edges => simpler.push(theirs.plain_edges.to_string()),
            FlowerLeft::Texture => simpler.push(theirs.untextured.to_string()),
            FlowerLeft::Branches => simpler.push(theirs.no_branches.to_string()),
            FlowerLeft::PetalSet(ring, petal) => own.push(petal_name(*ring, *petal)),
        }
    }
    let mut said = Vec::new();
    if !parts.is_empty() {
        said.push(theirs.not_sewn.replace("{}", &parts.join(", ")));
    }
    if !simpler.is_empty() {
        said.push(theirs.simplified.replace("{}", &simpler.join(", ")));
    }
    if !own.is_empty() {
        said.push(theirs.not_made.replace("{}", &own.join(", ")));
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
