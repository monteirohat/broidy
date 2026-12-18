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
//!
//! Since 0.3.16: the iris shaded to a second thread, the line round its
//! rim and its fibers, a slit for a pupil, the lashes under an eye of a
//! style that has them, and where it looks typed as well as slid (the
//! handle on the cloth sets it too, and the fields go with it).

use crate::document::Document;
use crate::settings::Settings;
use crate::smart_panel::{self, Coloring};
use crate::stitch::{beside, degrees, note, percent, pick_row, rule, slider_row, titled, toggle_row};
use crate::theme::{self, MEDIUM};
use crate::tools::Asked;
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::{Point, pt};
use broidy_engine::model::{
    Color, Design, Eye, EyePart, EyePreset, EyeStyle, GroupId, IrisShading, ObjectId, SmartKind, Strand,
};
use eframe::egui::{
    self, Align2, CornerRadius, Key, Margin, Modifiers, Rect, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2,
};
use std::collections::BTreeMap;

/// What the size of an eye is set between here, mm, and its lines'
/// width; how many lashes, and how long; a slider dragged past its end
/// keeps a value that's there already.
const SIZES: (f64, f64) = (2.0, 60.0);
const LINE_WIDTHS: (f64, f64) = (0.2, 3.0);
const LASHES: f64 = 12.0;
const LASH_LENGTHS: (f64, f64) = (0.5, 6.0);
/// The field where it looks is typed in: as wide as "-100%" with room.
const LOOK_FIELD: egui::Vec2 = vec2(58.0, 20.0);

/// Which of an eye's threads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Strands {
    Sclera,
    Iris,
    /// The one a shaded iris shades to.
    IrisTo,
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
            Strands::IrisTo => &eye.iris_thread_2,
            Strands::Pupil => &eye.pupil_thread,
            Strands::Highlight => &eye.highlight_thread,
            Strands::Line => &eye.outline_thread,
        }
    }

    fn of_mut(self, eye: &mut Eye) -> &mut Strand {
        match self {
            Strands::Sclera => &mut eye.sclera_thread,
            Strands::Iris => &mut eye.iris_thread,
            Strands::IrisTo => &mut eye.iris_thread_2,
            Strands::Pupil => &mut eye.pupil_thread,
            Strands::Highlight => &mut eye.highlight_thread,
            Strands::Line => &mut eye.outline_thread,
        }
    }
}

/// Where the eye looks one way, typed: as [`crate::transform`]'s fields
/// keep what's typed in them.
#[derive(Default)]
struct Typed {
    /// What the field has in it.
    text: String,
    /// What it had when the keys came to it: left as it was, nothing
    /// was typed.
    was: String,
    /// It's being typed in: what's there is the person's, not the eye's.
    typing: bool,
    /// All of it is to be selected, once the button that chose the field
    /// is let go.
    select: bool,
}

/// What's made of the eye as it's set, for what the panel says of it.
struct Made {
    left_out: Vec<EyePart>,
    solid: bool,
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
    /// What was left out of the eye as it was last shown, for its size,
    /// and whether its iris was sewn in one thread though it's shaded.
    made: Option<(Eye, Made)>,
    /// Where it looks across and down, typed.
    looks: [Typed; 2],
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
                // (Slid, or typed in the field at the head of its row:
                // the handle on the cloth sets it too, and the field and
                // the slider go with it.)
                let [typed_across, typed_down] = &mut self.looks;
                if let Some(across) = look_row(ui, theirs.look_across, eye.look.x, typed_across) {
                    wanted = Some(across.wanted(Eye {
                        look: pt(across.share(), eye.look.y),
                        ..eye.clone()
                    }));
                }
                if let Some(down) = look_row(ui, theirs.look_down, eye.look.y, typed_down) {
                    wanted = Some(down.wanted(Eye {
                        look: pt(eye.look.x, down.share()),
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
                // How it's shaded, and the thread it's shaded to; what's
                // sewn in one thread where it's too small for bands.
                let now = (IrisShading::ALL.iter())
                    .position(|shading| *shading == eye.iris_shading)
                    .unwrap_or(0);
                if let Some(shading) = pick_row(ui, theirs.shading, &theirs.shadings, now) {
                    wanted = Some(Wanted::Made(Eye {
                        iris_shading: IrisShading::ALL[shading],
                        ..eye.clone()
                    }));
                }
                if eye.iris_shading != IrisShading::Solid {
                    let which = Strands::IrisTo;
                    let to = self
                        .coloring
                        .row_called(ui, settings, theirs.shades_to, which, which.of(eye), coloring);
                    if let Some(chosen) = to {
                        wanted = Some(Wanted::Made(Eye {
                            iris_thread_2: chosen,
                            ..eye.clone()
                        }));
                    }
                    if self.made(eye).solid {
                        note(ui, theirs.solid_here);
                        ui.add_space(6.0);
                    }
                }
                // The line round its rim, and its fibers: each where the
                // eye's large enough for it (said under the panel where
                // it isn't).
                if let Some(limbus) = toggle_row(ui, part(EyePart::Limbus), "", eye.limbus) {
                    wanted = Some(Wanted::Made(Eye { limbus, ..eye.clone() }));
                }
                if let Some(fibers) = toggle_row(ui, part(EyePart::Fibers), "", eye.fibers) {
                    wanted = Some(Wanted::Made(Eye { fibers, ..eye.clone() }));
                }
            }
            // The pupil, the same; its shape a slit besides.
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
                let shapes = [theirs.round_oval[0], theirs.round_oval[1], theirs.slit];
                let now = match (eye.pupil_slit, eye.pupil_round) {
                    (true, _) => 2,
                    (false, round) => usize::from(!round),
                };
                let shaped = ui.push_id("pupil-shape", |ui| pick_row(ui, theirs.shape, &shapes, now));
                if let Some(shape) = shaped.inner {
                    wanted = Some(Wanted::Made(Eye {
                        pupil_round: match shape {
                            2 => eye.pupil_round,
                            _ => shape == 0,
                        },
                        pupil_slit: shape == 2,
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
            // The crease over the upper lid, of a style that has one: the
            // lid's own, sewn with its line (said under the panel where
            // the eye's too small for it).
            if open
                && eye.style.crease()
                && let Some(crease) = toggle_row(ui, part(EyePart::Crease), "", eye.crease)
            {
                wanted = Some(Wanted::Made(Eye { crease, ..eye.clone() }));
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

        // The lashes under it, of a style that has them: whether, how
        // many, and how long.
        if eye.style.lower_lashes() {
            let title = part(EyePart::LowerLashes);
            let (shown, on) = self.section(ui, "lower_lashes", title, Some(eye.lower_lashes));
            if let Some(lower_lashes) = on {
                wanted = Some(Wanted::Made(Eye {
                    lower_lashes,
                    ..eye.clone()
                }));
            }
            if shown && eye.lower_lashes {
                let count = f64::from(eye.lower_lash_count);
                let shown = eye.lower_lash_count.to_string();
                let counted = ui.push_id("lower-lash-count", |ui| {
                    slider_row(ui, said.count, count, 1.0..=LASHES, 1.0, &shown)
                });
                if let Some(count) = counted.inner {
                    wanted = Some(Wanted::Tried(Eye {
                        lower_lash_count: count.round().max(1.0) as u32,
                        ..eye.clone()
                    }));
                }
                let (least, most) = LASH_LENGTHS;
                let long = eye.lower_lash_length;
                let lengthened = ui.push_id("lower-lash-length", |ui| {
                    slider_row(ui, said.length, long, least..=most, 0.1, &length(long))
                });
                if let Some(long) = lengthened.inner {
                    wanted = Some(Wanted::Tried(Eye {
                        lower_lash_length: long,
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
        let left_out = self.made(eye).left_out.clone();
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

    /// What of the eye isn't sewn at its size, and whether its iris is
    /// sewn in one thread though it's shaded: worked out again only when
    /// it's set otherwise.
    fn made(&mut self, eye: &Eye) -> &Made {
        if self.made.as_ref().is_some_and(|(was, _)| was != eye) {
            self.made = None;
        }
        let (_, made) = self.made.get_or_insert_with(|| {
            let made = eye.made();
            let found = Made {
                left_out: made.left_out,
                solid: made.solid,
            };
            (eye.clone(), found)
        });
        made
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

/// Where the eye looks one way, as it's asked for: slid, to be tried
/// out until it's let go of; or typed, one change.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Look {
    Slid(f64),
    Typed(f64),
}

impl Look {
    /// The share of the way to the side it can go, -1 to 1.
    fn share(self) -> f64 {
        match self {
            Look::Slid(share) | Look::Typed(share) => share,
        }
    }

    /// The change asked for, the eye looking so.
    fn wanted(self, eye: Eye) -> Wanted {
        match self {
            Look::Slid(_) => Wanted::Tried(eye),
            Look::Typed(_) => Wanted::Made(eye),
        }
    }
}

/// How far the eye looks one way, `share` of the way to that side, as
/// its field says it: in whole percent, with a minus to the left and up.
fn look_shown(share: f64) -> String {
    percent(share * 100.0)
}

/// Where an eye looks, as it's said beside the pointer while its handle
/// on the cloth is dragged (since 0.3.16): the names of the two rows
/// that set it here, each with what its field says ("Look across 25% ·
/// Look down -7%").
pub(crate) fn where_it_looks(look: Point) -> String {
    let theirs = &words().eye;
    format!(
        "{} {} · {} {}",
        theirs.look_across,
        look_shown(look.x),
        theirs.look_down,
        look_shown(look.y)
    )
}

/// Where the eye looks one way, `share` of the way to that side: its
/// name with what it's at in a field at its right, to type in, over a
/// slider. Gives where it's asked to look, slid or typed (Enter, or the
/// keys leaving the field with something else in it; Escape leaves it).
fn look_row(ui: &mut Ui, title: &str, share: f64, typed: &mut Typed) -> Option<Look> {
    let colors = theme::palette(ui.ctx());
    let shown = look_shown(share);
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), LOOK_FIELD.y + 2.0), Sense::hover());
    if ui.is_rect_visible(line) {
        let name = theme::regular(12.5);
        widgets::words_at(
            ui,
            line.left_center(),
            Align2::LEFT_CENTER,
            title,
            name,
            colors.text_secondary,
        );
    }
    let field = Rect::from_min_size(
        pos2(line.right() - LOOK_FIELD.x, line.center().y - LOOK_FIELD.y / 2.0),
        LOOK_FIELD,
    );
    let mut asked = look_field(ui, field, title, &shown, typed).map(Look::Typed);
    let mut now = share * 100.0;
    let wide = ui.available_width();
    let slider = widgets::slider(ui, title, &mut now, -100.0..=100.0, 1.0, wide, &shown);
    ui.add_space(6.0);
    let now = (now * 1e4).round() / 1e4 / 100.0;
    if slider.changed() && now != share {
        asked = Some(Look::Slid(now));
    }
    asked
}

/// The field where the eye looks one way is read in and typed in, in
/// percent: as the Transform panel's fields are. Gives the share typed,
/// -1 to 1, once Enter is pressed or the keys leave it with something
/// else in it than there was.
fn look_field(ui: &mut Ui, at: Rect, name: &str, shown: &str, typed: &mut Typed) -> Option<f64> {
    let colors = theme::palette(ui.ctx());
    let id = egui::Id::unique(("eye-look", name));
    let keyed = ui.memory(|memory| memory.has_focus(id));
    if !typed.typing {
        typed.text = shown.to_string();
    }
    let corners = CornerRadius::same(6);
    ui.painter().rect_filled(at, corners, colors.field);
    let edge = match keyed {
        true => Stroke::new(1.5, colors.accent),
        false => Stroke::new(1.0, colors.divider),
    };
    ui.painter().rect_stroke(at, corners, edge, StrokeKind::Inside);
    let room = at.shrink2(vec2(6.0, 0.0));
    let within = egui::UiBuilder::new()
        .max_rect(room)
        .layout(egui::Layout::left_to_right(egui::Align::Center));
    // (A child of its own, for the field not to move where the next thing goes.)
    let mut inside = ui.new_child(within);
    inside.spacing_mut().interact_size.y = room.height();
    // (At its right, where a slider's row says what it's at.)
    let output = egui::TextEdit::singleline(&mut typed.text)
        .id(id)
        .font(theme::font(12.5, MEDIUM))
        .text_color(colors.text)
        .frame(egui::Frame::NONE)
        .margin(Margin::ZERO)
        .desired_width(room.width())
        .min_size(room.size())
        .align(Align2::RIGHT_CENTER)
        .show(&mut inside);
    let response = output.response.response.clone();
    response.widget_info(|| {
        // (Told by its name, as what it's the field of.)
        let mut told = WidgetInfo::text_edit(true, &typed.text, &typed.text, "");
        told.label = Some(name.to_string());
        told
    });
    if response.gained_focus() {
        typed.typing = true;
        typed.select = true;
        typed.was = typed.text.clone();
    }
    if typed.select && !ui.input(|input| input.pointer.any_down()) {
        // What's typed takes the place of what's there.
        let mut state = output.state;
        let all = egui::text_selection::CCursorRange::select_all_str(&typed.text);
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), id);
        typed.select = false;
        ui.ctx().request_repaint();
    }
    if !response.lost_focus() {
        // (The keys went while it wasn't shown: nothing's typed in it.)
        if typed.typing && !response.has_focus() {
            typed.typing = false;
            typed.select = false;
        }
        return None;
    }
    // (Escape gives up what was typed; the cloth doesn't hear it, and
    // what's picked stays picked.)
    let escaped = ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
    typed.typing = false;
    typed.select = false;
    ui.ctx().request_repaint();
    (!escaped && typed.text != typed.was)
        .then(|| look_typed(&typed.text))
        .flatten()
}

/// A share of the way to one side, read from what's typed: a percent,
/// its sign "-" or "−", with "%" or not, a decimal comma or point; no
/// further than all the way either side.
fn look_typed(text: &str) -> Option<f64> {
    let text = text
        .trim()
        .trim_end_matches('%')
        .trim()
        .replace('−', "-")
        .replace(',', ".");
    let number: f64 = text.parse().ok().filter(|number: &f64| number.is_finite())?;
    Some((number.clamp(-100.0, 100.0) / 100.0 * 1e4).round() / 1e4)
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

    /// The parts of every smart object picked whole, an eye or a flower,
    /// with anything else or not (since 0.3.16): it's set as itself and
    /// never part by part, so none of them has a line or a ball of its
    /// own on the cloth, which would set a part by itself and make it an
    /// ordinary group. (A part picked by itself, as Nodes picks one, isn't
    /// among them.)
    pub(crate) fn picked_whole_smart(&self) -> Vec<ObjectId> {
        let design = &self.design;
        let picked = self.selection();
        let mut groups: Vec<GroupId> = (picked.iter()).filter_map(|id| design.smart_of(*id)).collect();
        groups.sort_unstable();
        groups.dedup();
        let mut parts: Vec<ObjectId> = Vec::new();
        for group in groups {
            let members = design.smart_members(group);
            if members.iter().all(|member| picked.contains(member)) {
                parts.extend(members);
            }
        }
        parts
    }
}
