//! The Stitch panel: how what's picked is sewn, in a panel of the work
//! area (see [`crate::panels`] for what a panel does).
//!
//! At its top, a tile for each kind of stitch, four to a row: the one
//! that's the kind of all that's picked is lit, and another pressed
//! sews what's picked as that kind, set as it usually is. Under them,
//! where a drawing is picked with shapes, Use as Motif; and, where
//! what's picked is all of one kind, everything there is to set of
//! that kind, down to Reset to Defaults. A slider dragged is one
//! change to go back over, however far it's dragged.
//!
//! Pattern Fill is one tile for the two ways a pattern is sewn over an
//! area: in a running stitch (a motif fill, a sashiko) or worked into
//! a fill. Under it are the pattern, chosen from the gallery (see
//! [`crate::patterns`]), the way it's sewn, and all that's set of it,
//! each seen on the cloth as it's set.
//!
//! Under them, Start and End: where what's picked starts and ends,
//! and what the thread does either side of it (see [`crate::ends`]).
//!
//! The panel's foot says what's picked in a line: its kind, and how
//! many layers.

use crate::document::Document;
use crate::ends::{self, Marker};
use crate::icons::Icon;
use crate::panels;
use crate::pattern_editor::{Asked, Editor};
use crate::patterns::{self, Chosen};
use crate::settings::Settings;
use crate::theme::{self, MEDIUM, SEMIBOLD, faded};
use crate::thread_picker::{self, ThreadPicker};
use crate::threads::{self, Thread};
use crate::unit::Unit;
use crate::widgets;
use crate::words::words;
use broidy_engine::model::Color;
use broidy_engine::model::{
    AppliqueStitch, CouchingStitch, FabricPreset, FeatherEdges, FillStitch, FillStyle, FillTexture, FillUnderlay,
    FlowDirection, FlowJoin, FlowPattern, FlowPreset, FlowStitch, MotifLayout, MotifStitch, Object, OwnPattern,
    PatternMode, PatternRun, PhotoStitch, PhotoStyle, ReefLine, RowShape, SashikoStitch, SatinColumn, SatinCorners,
    SatinPattern, SatinStitch, SatinStyle, SatinUnderlay, Sett, Stitch, Stripe, TartanStitch, YarnCorner, YarnRows,
    defaults,
};
use broidy_engine::plan::satin_rails;
use broidy_engine::stitch::photo::reef;
use broidy_engine::stitch::satin::{Rails, underlay_for_width};
use eframe::egui::epaint::{CubicBezierShape, QuadraticBezierShape};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Layout, Margin, Painter, Pos2, Rect, Response, Role, Sense, Shape,
    Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use std::ops::RangeInclusive;

/// The kinds there are to give what's picked, as the engine names
/// them, in the order of their tiles: four to a row. `pattern` is the
/// panel's own: a pattern fill, which the engine sews as a motif fill,
/// a sashiko, or a fill with a pattern worked into it.
pub const KINDS: [&str; 13] = [
    "fill", "satin", "run", "contour", "blanket", "applique", "meander", "cross", "tartan", "pattern", "couching",
    "manual", "flow",
];
/// What a flow's settings can be set to: a stroke's length, the
/// spacing, the padding, the stitch, the shortest stitch and the
/// longest jump, mm; and the seeds there are to choose from.
const FLOW_STROKES: (f64, f64) = (0.5, 50.0);
const FLOW_SPACINGS: (f64, f64) = (0.2, 10.0);
const FLOW_PADDING: f64 = 5.0;
const FLOW_LENGTHS: (f64, f64) = (0.5, 5.0);
const FLOW_SHORTEST: (f64, f64) = (0.2, 2.0);
const FLOW_JUMPS: (f64, f64) = (0.5, 20.0);
const FLOW_SEEDS: (u32, u32) = (1, 99);
/// How many times round a curl can be set to go, and the angles a
/// feather's barbs can be set to leave its stem at, degrees.
const FLOW_TURNS: (f64, f64) = (0.25, 4.0);
const FLOW_BRANCHES: (f64, f64) = (10.0, 90.0);
/// How large a pattern of sashiko can be set, mm, and how long its
/// stitches.
const SASHIKO_SIZES: (f64, f64) = (3.0, 20.0);
/// How large a meander's forms can be set, mm; the seeds there are to
/// choose from; and how far from the edge its line can be kept, mm.
const MEANDER_SCALES: (f64, f64) = (1.0, 20.0);
const MEANDER_SEEDS: u32 = 99;
const MEANDER_PADDING: f64 = 10.0;
const SASHIKO_LENGTHS: (f64, f64) = (1.0, 5.0);
/// How wide a stripe of a tartan can be set, mm, and to what part of
/// one; how many stripes a tartan can be given here, and how wide one
/// added to them is.
const STRIPE_WIDTHS: (f64, f64) = (0.5, 30.0);
const STRIPE_STEP: f64 = 0.1;
const MOST_STRIPES: usize = 8;
const NEW_STRIPE: f64 = 2.0;
/// How many ready-made setts to a row, how tall each one's tile is,
/// how tall the swatch in it, and how much of a sett the swatch shows
/// across, mm: the same for each, so they're seen at their sizes.
const SETTS_ACROSS: usize = 3;
const SETT_TALL: f32 = 64.0;
const SETT_SWATCH: f32 = 36.0;
const SETT_SHOWN: f32 = 26.0;
/// How tall a kind's tile is, how far apart the tiles are, and how
/// large the picture in one is.
const TILE: f32 = 56.0;
const BETWEEN: f32 = 6.0;
const PICTURE: Vec2 = vec2(30.0, 22.0);
/// How far in from the panel's sides what it shows is.
const SIDE: i8 = 14;
/// How wide the name of a setting is, where what it's set by is beside
/// it, and how tall such a row is.
const TITLE: f32 = 92.0;
const ROW: f32 = 34.0;
/// A button that's a small picture, across.
const SMALL: f32 = 30.0;
/// How tall the picture of a motif fill's motif is.
const MOTIF: f32 = 52.0;
/// The lines a picture is drawn in.
const LINE: f32 = 1.7;

/// The Stitch panel, and what it keeps from one drawing to the next.
#[derive(Default)]
pub struct StitchPanel {
    /// The fill angle tool is on: which way the rows of the fill picked
    /// run is set on the cloth.
    pub aiming: bool,
    /// A Flow Run's direction is being set on the cloth: its guide
    /// lines drawn, or the point its strokes go from put (see
    /// [`crate::guides`]).
    pub guiding: bool,
    /// A point of the one object picked waits to be put on the cloth:
    /// where its sewing starts, or ends.
    pub marking: Option<Marker>,
    /// The order the parts of the one object picked are sewn in is
    /// being set on the cloth (see [`crate::order`]).
    pub ordering: bool,
    /// One of them was turned on just now: the arrow is to be taken in
    /// hand.
    arrow_asked: bool,
    /// A setting is being tried out with a slider: not yet a change to
    /// go back over.
    trying: bool,
    /// The picture of the pattern what's picked is sewn with, as it
    /// was last drawn: the pattern, the room it was drawn for, and its
    /// lines over the box they're of, mm.
    pictured: Option<Pictured>,
    /// The window a pattern's points are moved in, while it's open.
    editor: Option<Editor>,
    /// The threads a stripe of the tartan picked is given its color
    /// from, and the stripe they're open for, by its place.
    threads: ThreadPicker,
    coloring: Option<usize>,
    /// The stripe a color of the person's own was asked for, until
    /// that's answered.
    awaited: Option<usize>,
    /// What was asked for here that the app does: a color of one's
    /// own, a color table, the folder they're kept in.
    asked: Option<crate::tools::Asked>,
    /// What a fill's style sets is in sight, to be set by hand.
    styling: bool,
    /// An eye's settings, shown in place of the rest with one picked;
    /// and a flower's.
    eye: crate::eye_panel::EyePanel,
    flower: crate::flower_panel::FlowerPanel,
}

type Pictured = (FillTexture, [u32; 2], (f64, f64), Vec<Vec<broidy_engine::geom::Point>>);

impl StitchPanel {
    /// Whether the fill angle tool was turned on since this was last
    /// asked, or a point is to be put: it's the arrow that does both on
    /// the cloth.
    pub fn takes_arrow(&mut self) -> bool {
        std::mem::take(&mut self.arrow_asked)
    }

    /// Shows the window a pattern's points are moved in, while it's
    /// open: over the app's window, until it's answered.
    ///
    /// Gives what it asks of the app: an SVG file to begin a pattern
    /// from (handed back with [`StitchPanel::bring_svg`]), or the
    /// pattern to be drawn on the cloth, in a tab of its own.
    pub(crate) fn edit(&mut self, ctx: &egui::Context, document: &mut Document, settings: &mut Settings) -> Asked {
        let Some(editor) = &mut self.editor else {
            return Asked::Nothing;
        };
        let asked = editor.show(ctx, document, settings);
        if matches!(asked, Asked::Done | Asked::Canvas(_)) {
            self.editor = None;
        }
        asked
    }

    /// What's in the SVG file the pattern's window asked for: the
    /// drawing in it is what the new pattern begins from.
    pub fn bring_svg(&mut self, data: &[u8]) {
        if let Some(editor) = &mut self.editor {
            editor.bring_svg(data);
        }
    }

    /// The shape chosen in the gallery the pattern's window asked for:
    /// it's what the new pattern begins from.
    pub fn bring_shape(&mut self, shape: &crate::shapes::ShapeItem) {
        if let Some(editor) = &mut self.editor {
            editor.bring_shape(shape);
        }
    }

    /// Whether the window a pattern is drawn in is open.
    pub fn editing_pattern(&self) -> bool {
        self.editor.is_some()
    }

    /// The petal of the flower picked that the panel sets by itself, to
    /// outline on the cloth (since 0.4.0): the flower's group and the
    /// petal's key, as the panel was last shown.
    pub fn petal_outlined(&self) -> Option<(broidy_engine::model::GroupId, String)> {
        self.flower.outlined()
    }

    /// What was asked for here that's the app's to do, if anything was.
    pub fn asked(&mut self) -> Option<crate::tools::Asked> {
        (self.asked.take())
            .or_else(|| self.eye.asked())
            .or_else(|| self.flower.asked())
    }

    /// The color of the person's own that was asked for from a stripe's
    /// threads has been answered: with a color, it's that stripe's, in
    /// each tartan picked, one change. False, where it wasn't a stripe
    /// that asked: the color is the app's to sew with, then.
    pub fn answered(&mut self, document: &mut Document, color: Option<Color>) -> bool {
        if self.eye.answered(document, color) || self.flower.answered(document, color) {
            return true;
        }
        let Some(stripe) = self.awaited.take() else {
            return false;
        };
        if let Some(color) = color {
            document.change_picked(|object| color_stripe(object, stripe, color));
        }
        true
    }

    /// What the panel shows under its head: the kinds of stitch, and
    /// how what's picked is set; and its foot, with what's picked in a
    /// line.
    pub fn show(&mut self, ui: &mut Ui, document: &mut Document, settings: &mut Settings) {
        let room = panels::foot(ui, summary(document));
        let mut list = panels::list(ui, room);
        // (An eye picked is set as an eye, in place of the kinds, and a
        // pair of eyes too; a flower as a flower.)
        let eye = crate::eye_panel::picked_eyes(document);
        let flower = crate::flower_panel::picked_flower(document);
        if flower.is_none() {
            self.flower.unshown();
        }
        egui::ScrollArea::vertical().auto_shrink(false).show(&mut list, |ui| {
            egui::Frame::new()
                .inner_margin(Margin::symmetric(SIDE, 12))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    ui.set_width(ui.available_width());
                    if let Some((group, eye)) = &eye {
                        self.eye.show(ui, document, settings, *group, eye);
                        return;
                    }
                    if let Some((group, flower)) = &flower {
                        self.flower.show(ui, document, settings, *group, flower);
                        return;
                    }
                    kinds(ui, document);
                    self.under(ui, document, settings);
                });
        });
        // A slider let go of: however far it was dragged, it was one
        // change.
        if self.trying && !ui.input(|input| input.pointer.any_down()) {
            document.settle();
            self.trying = false;
        }
    }

    /// Under the kinds: Use as Motif, where a drawing is picked with
    /// shapes; a line that says to pick something, with nothing picked;
    /// and how what's picked is set, where it's all of one kind.
    fn under(&mut self, ui: &mut Ui, document: &mut Document, settings: &mut Settings) {
        let unit = settings.unit;
        let said = words();
        // (A stripe's threads are open only as long as its row shows.)
        let coloring = self.coloring.take();
        // Contours: Coverage is the tile's own, right under the tiles,
        // before Use as Motif, which several shapes picked are offered.
        let rings = document.selection_rings();
        if let Some(open) = rings {
            ui.add_space(8.0);
            rule(ui);
            ui.add_space(8.0);
            if let Some(open) = coverage_row(ui, open) {
                document.set_rings(open);
            }
        }
        let offered = document.can_use_as_motif();
        if offered {
            ui.add_space(8.0);
            if widgets::capsule(ui, said.use_as_motif, true, true).clicked() {
                document.use_as_motif();
            }
            ui.add_space(6.0);
            note(ui, said.use_as_motif_hint);
        }
        if document.selection().is_empty() {
            ui.add_space(10.0);
            note(ui, said.select_to_change_stitch);
            return;
        }
        // Some covering the cloth and some open: Coverage, to have them
        // all one, and no more: the rest they set differently.
        if rings == Some(None) {
            return;
        }
        let Some(sewn) = document.selection_sewn() else {
            return;
        };
        let (stitch, laid, ending) = (sewn.stitch.clone(), sewn.rows_laid(), ends::Said::of(sewn));
        // (A shape, to couch round or to fill with yarn; not a line.)
        let closed = sewn.path.subpaths.iter().any(|outline| outline.closed);
        // (A tartan's ready-made setts are shown in its thread.)
        let main = sewn.thread;
        if stitch == Stitch::Manual {
            return;
        }
        // (What a satin's figure is as long as, and how far in from the
        // sides, where they aren't said.)
        let column = match &stitch {
            Stitch::Satin(satin)
                if satin.pattern.is_some() && (satin.pattern_length.is_none() || satin.pattern_margin.is_none()) =>
            {
                column_width(sewn, satin)
            }
            _ => 0.0,
        };
        // (A contour's line is over its Coverage already.)
        if rings.is_none() || offered {
            ui.add_space(8.0);
            rule(ui);
            ui.add_space(8.0);
        }
        let cloth = document.design.fabric.preset();
        let patterned = stitch.patterned();
        let mut form = Form {
            document,
            unit,
            tried: false,
        };
        // A pattern fill: its pattern, the way it's sewn, and all that's
        // set of the pattern. Worked into a fill, the fill's own under
        // them, past a line.
        if let Some((texture, mode)) = &patterned {
            let kept = (&mut self.pictured, &mut self.editor);
            pattern_rows(ui, &mut form, texture, *mode, &cloth, kept, &settings.patterns);
            if mode == &PatternMode::Texture {
                ui.add_space(8.0);
                rule(ui);
                ui.add_space(8.0);
            }
        }
        match &stitch {
            Stitch::Fill(fill) => {
                style_rows(ui, &mut form, fill, &cloth, &mut self.styling);
                if rows_of(ui, &mut form, fill.guide.is_none(), laid, self.aiming) {
                    self.aiming = !self.aiming;
                    self.arrow_asked = self.aiming;
                    self.guiding = false;
                    self.marking = None;
                    self.ordering = false;
                }
                fill_rows(ui, &mut form, fill, &cloth);
            }
            Stitch::Couching(yarn) => {
                if yarn_rows(ui, &mut form, yarn, closed, laid, self.aiming) {
                    self.aiming = !self.aiming;
                    self.arrow_asked = self.aiming;
                    self.guiding = false;
                    self.marking = None;
                    self.ordering = false;
                }
                plain_rows(ui, &mut form, &stitch, &cloth);
            }
            Stitch::Sashiko(_) | Stitch::Motif(_) => {}
            Stitch::Satin(satin) => satin_rows(ui, &mut form, satin, column, &cloth),
            Stitch::Photo(photo) => photo_rows(ui, &mut form, photo),
            Stitch::Tartan(tartan) => {
                sett_rows(ui, &mut form, tartan, main);
                self.stripes(ui, &mut form, tartan, coloring, settings);
                if let Some(way) = pick_row(ui, said.direction, &said.ways, usize::from(tartan.one_way)) {
                    form.change(|object| {
                        if let Stitch::Tartan(tartan) = &mut object.stitch {
                            tartan.one_way = way == 1;
                        }
                    });
                }
                ui.add_space(4.0);
                plain_rows(ui, &mut form, &stitch, &cloth);
            }
            Stitch::Flow(flow) => {
                if flow_rows(ui, &mut form, flow, self.guiding) {
                    self.guiding = !self.guiding;
                    self.arrow_asked = self.guiding;
                    self.aiming = false;
                    self.marking = None;
                    self.ordering = false;
                }
            }
            other => plain_rows(ui, &mut form, other, &cloth),
        }
        ui.add_space(10.0);
        if widgets::capsule(ui, said.reset_to_defaults, false, true).clicked() {
            form.document.reset_stitch();
        }
        self.trying |= form.tried;

        // Where it starts and ends, under a line.
        ui.add_space(12.0);
        rule(ui);
        ui.add_space(4.0);
        let document = form.document;
        let one = document.lone_picked().is_some();
        let parts = document
            .lone_picked()
            .is_some_and(|object| document.parts_of(object.id).len() > 1);
        match ends::rows(ui, ending, one, self.marking, parts, self.ordering) {
            Some(ends::Chosen::Put(marker)) => {
                self.marking = Some(marker);
                self.arrow_asked = true;
                self.aiming = false;
                self.guiding = false;
                self.ordering = false;
            }
            Some(ends::Chosen::Order) => {
                self.ordering = true;
                self.arrow_asked = true;
                self.aiming = false;
                self.guiding = false;
                self.marking = None;
            }
            Some(ends::Chosen::OrderPlanned) => {
                self.ordering = false;
                document.change_picked(|object| object.order.clear());
            }
            Some(ends::Chosen::TrimBefore(on)) => {
                document.change_picked(|object| object.trim_before = on);
            }
            Some(ends::Chosen::After(Some(after))) => {
                document.change_picked(|object| object.set_after(after));
            }
            Some(ends::Chosen::After(None)) => {
                document.change_picked(Object::plan_after);
            }
            Some(ends::Chosen::Planned(Marker::Start)) => {
                document.change_picked(|object| {
                    object.start = None;
                    object.trim_before = false;
                });
            }
            Some(ends::Chosen::Planned(Marker::End)) => {
                document.change_picked(|object| {
                    object.end = None;
                    object.plan_after();
                });
            }
            None => {}
        }
    }
}

/// What's picked, in a line: its kind, where it's all of one, and how
/// many layers.
fn summary(document: &Document) -> String {
    let said = words();
    let picked = document.selection().len();
    if picked == 0 {
        return String::new();
    }
    if crate::eye_panel::picked_eyes(document).is_some() {
        return format!("{} · {}", said.eye.tool, said.layer_count(picked));
    }
    if crate::flower_panel::picked_flower(document).is_some() {
        return format!("{} · {}", said.flower.tool, said.layer_count(picked));
    }
    match document.selection_kind() {
        Some(_) if document.selection_patterned() => {
            format!("{} · {}", said.pattern_fill, said.layer_count(picked))
        }
        Some(kind) => format!("{} · {}", said.kind_name(kind), said.layer_count(picked)),
        // (Rings, some open and some not: a contour each.)
        None if document.selection_rings().is_some() => {
            format!("{} · {}", said.kind_name("contour"), said.layer_count(picked))
        }
        None => said.layer_count(picked),
    }
}

/// The kinds of stitch, a tile each, four to a row: the kind of all
/// that's picked is lit, and another pressed sews what's picked as it.
/// They can't be pressed with nothing picked that can be changed, nor
/// with a photo picked.
fn kinds(ui: &mut Ui, document: &mut Document) {
    let can = kinds_free(document);
    let shown = kinds_shown(document);
    let each = ((ui.available_width() - 3.0 * BETWEEN) / 4.0).floor();
    for row in shown.chunks(4) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = BETWEEN;
            for (kind, name, lit) in row {
                let tile = tile(ui, kind, name, *lit, can, vec2(each, TILE));
                // (Couching wants a foot of its own on the machine: its
                // tile says so.)
                let tile = match *kind {
                    "couching" => tile.on_hover_text(words().couching.about),
                    _ => tile,
                };
                if tile.clicked() {
                    sew_as(document, kind);
                }
            }
        });
        ui.add_space(BETWEEN);
    }
}

/// Whether what's picked can be given another kind of stitch: there's
/// something picked that can be changed, and it's no photo.
pub(crate) fn kinds_free(document: &Document) -> bool {
    document.can_change_selection() && !document.photo_picked()
}

/// The kinds there are to give what's picked, in the order of their
/// tiles: each as the engine names it, what it's called, and whether
/// it's the kind of all that's picked.
pub(crate) fn kinds_shown(document: &Document) -> [(&'static str, &'static str, bool); KINDS.len()] {
    let said = words();
    let now = document.selection_kind();
    // (A pattern fill is one whatever the engine sews it as: a fill
    // with a pattern worked into it isn't a plain fill.)
    let patterned = document.selection_patterned();
    // (And a contour is one whether its lines cover the cloth or stand
    // open, which the engine sews as a ripple.)
    let rings = document.selection_rings().is_some();
    KINDS.map(|kind| match kind {
        "pattern" => (kind, said.pattern_fill, patterned),
        "contour" => (kind, said.kind_name(kind), rings),
        kind => (kind, said.kind_name(kind), now == Some(kind) && !patterned),
    })
}

/// Sews what's picked as a kind of stitch, as its tile pressed does:
/// one change.
pub(crate) fn sew_as(document: &mut Document, kind: &str) {
    match kind {
        "pattern" => document.pattern_fill(),
        "fill" => document.plain_fill(),
        // (Open or not, it's a contour already.)
        "contour" if document.selection_rings().is_some() => false,
        kind => document.resew(kind),
    };
}

/// A kind's tile: its picture, and its name under it. Lit, it's on the
/// accent's wash with a line round it; what can't be pressed is at 40%.
fn tile(ui: &mut Ui, kind: &str, name: &str, chosen: bool, enabled: bool, size: Vec2) -> Response {
    let colors = theme::palette(ui.ctx());
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let said = name.to_string();
    response.widget_info(move || WidgetInfo::selected(Role::Button, enabled, chosen, &said));
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(10);
        let fill = match (chosen, enabled && response.hovered()) {
            (true, _) => colors.accent_wash(),
            (false, true) => colors.pressed_fill(),
            (false, false) => colors.quiet_fill(),
        };
        let share = if enabled { 1.0 } else { 0.4 };
        ui.painter().rect_filled(rect, corners, faded(fill, share));
        if chosen {
            let edge = Stroke::new(1.5, faded(colors.accent, share));
            ui.painter().rect_stroke(rect, corners, edge, StrokeKind::Inside);
        }
        if response.has_focus() {
            let ring = Stroke::new(2.0, colors.accent);
            ui.painter().rect_stroke(rect, corners, ring, StrokeKind::Outside);
        }
        let ink = faded(if chosen { colors.accent } else { colors.text }, share);
        let picture = Rect::from_center_size(pos2(rect.center().x, rect.top() + 20.0), PICTURE);
        kind_picture(ui.painter(), kind, picture, Stroke::new(LINE, ink));
        // (A name too long for its tile is set a little smaller.)
        let room = size.x - 4.0;
        let mut words = (ui.painter()).layout_no_wrap(name.to_string(), theme::font(10.5, MEDIUM), ink);
        if words.size().x > room {
            words = widgets::fitted(ui, name, theme::font(9.5, MEDIUM), ink, room);
        }
        let at = pos2(
            rect.center().x - words.size().x / 2.0,
            rect.bottom() - 7.0 - words.size().y,
        );
        ui.painter().galley(at, words, ink);
    }
    response
}

/// A kind of stitch, drawn in lines: what it looks like sewn.
pub(crate) fn kind_picture(painter: &Painter, kind: &str, rect: Rect, stroke: Stroke) {
    let at = |x: f32, y: f32| pos2(rect.left() + rect.width() * x, rect.top() + rect.height() * y);
    let unit = rect.width().min(rect.height());
    let line = |points: &[Pos2]| {
        painter.add(Shape::line(points.to_vec(), stroke));
    };
    let curve = |points: [Pos2; 4]| {
        painter.add(CubicBezierShape::from_points_stroke(
            points,
            false,
            Color32::TRANSPARENT,
            stroke,
        ));
    };
    match kind {
        // Rows of stitches, each row's set off from the last, as bricks are.
        "fill" => {
            for (row, y) in [0.14, 0.38, 0.62, 0.86].into_iter().enumerate() {
                let dashes: &[(f32, f32)] = if row % 2 == 0 {
                    &[(0.04, 0.30), (0.38, 0.62), (0.70, 0.96)]
                } else {
                    &[(0.04, 0.13), (0.21, 0.46), (0.54, 0.79), (0.87, 0.96)]
                };
                for (from, to) in dashes {
                    line(&[at(*from, y), at(*to, y)]);
                }
            }
        }
        // Stitches side to side across a column.
        "satin" => {
            let turns: Vec<Pos2> = (0..=6)
                .map(|i| at(0.06 + 0.88 * i as f32 / 6.0, if i % 2 == 0 { 0.14 } else { 0.86 }))
                .collect();
            line(&turns);
        }
        // Each stitch a dash, with a gap before the next, along a wave.
        "run" => {
            let along = |t: f32| at(0.04 + 0.92 * t, 0.5 - 0.3 * (t * std::f32::consts::TAU).sin());
            for i in 0..4 {
                line(&[along(i as f32 / 4.0), along((i as f32 + 0.62) / 4.0)]);
            }
        }
        // Rings, one inside the next, to the middle.
        "contour" => {
            for radius in [0.46, 0.28, 0.09] {
                painter.circle_stroke(at(0.5, 0.5), radius * unit, stroke);
            }
        }
        // An edge, with a stitch standing off it every so far.
        "blanket" => {
            line(&[at(0.06, 0.82), at(0.94, 0.82)]);
            for x in [0.06, 0.28, 0.5, 0.72, 0.94] {
                line(&[at(x, 0.82), at(x, 0.18)]);
            }
        }
        // A patch, sewn down inside its edge.
        "applique" => {
            let patch = Rect::from_min_max(at(0.14, 0.04), at(0.86, 0.96));
            painter.rect_stroke(patch, 3.0, stroke, StrokeKind::Middle);
            let inside = Rect::from_min_max(at(0.32, 0.28), at(0.68, 0.72));
            painter.rect_stroke(inside, 0.0, stroke, StrokeKind::Middle);
        }
        // A line that wanders.
        "meander" => {
            curve([at(0.05, 0.85), at(0.02, 0.05), at(0.36, 0.0), at(0.36, 0.5)]);
            curve([at(0.36, 0.5), at(0.36, 1.0), at(0.62, 1.0), at(0.62, 0.45)]);
            curve([at(0.62, 0.45), at(0.62, -0.1), at(0.95, 0.0), at(0.95, 0.75)]);
        }
        "cross" => {
            let arm = 0.15 * unit;
            for (x, y) in [(0.3, 0.27), (0.7, 0.27), (0.3, 0.73), (0.7, 0.73)] {
                let center = at(x, y);
                line(&[center - vec2(arm, arm), center + vec2(arm, arm)]);
                line(&[center + vec2(-arm, arm), center + vec2(arm, -arm)]);
            }
        }
        // Bands across and bands down.
        "tartan" => {
            for band in [0.24, 0.4, 0.74] {
                line(&[at(0.1, band), at(0.9, band)]);
                line(&[at(0.14 + band * 0.72, 0.04), at(0.14 + band * 0.72, 0.96)]);
            }
        }
        // The same small shape, over and over, in rows.
        "pattern" => {
            for (top, bottom) in [(0.14, 0.4), (0.6, 0.86)] {
                let row: Vec<Pos2> = (0..=6)
                    .map(|i| at(0.05 + 0.15 * i as f32, if i % 2 == 0 { bottom } else { top }))
                    .collect();
                line(&row);
            }
        }
        // Strokes side by side, each a little bent.
        "flow" => {
            for (x, y, long) in [
                (0.04, 0.3, 0.44),
                (0.52, 0.22, 0.44),
                (0.16, 0.66, 0.4),
                (0.6, 0.78, 0.36),
            ] {
                curve([
                    at(x, y),
                    at(x + long * 0.3, y - 0.2),
                    at(x + long * 0.7, y - 0.2),
                    at(x + long, y),
                ]);
            }
        }
        // A yarn's line, and the triangles that hold it down, each
        // pointing the way it's sewn.
        "couching" => {
            line(&[at(0.04, 0.5), at(0.96, 0.5)]);
            for x in [0.1, 0.4, 0.7] {
                line(&[at(x + 0.2, 0.5), at(x, 0.2), at(x, 0.8), at(x + 0.2, 0.5)]);
            }
        }
        // Each stitch put where it's wanted.
        _ => {
            let stitches = [at(0.1, 0.78), at(0.36, 0.3), at(0.62, 0.68), at(0.9, 0.2)];
            line(&stitches);
            for stitch in stitches {
                painter.circle_stroke(stitch, 0.09 * unit, stroke);
            }
        }
    }
}

/// A line across the panel, between its parts.
pub(crate) fn rule(ui: &mut Ui) {
    let colors = theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, colors.divider));
}

/// Words that say something about what's over them, small and quiet,
/// on as many lines as they take.
pub(crate) fn note(ui: &mut Ui, text: &str) {
    let colors = theme::palette(ui.ctx());
    let words = egui::RichText::new(text)
        .font(theme::regular(11.5))
        .color(colors.text_secondary);
    ui.add(egui::Label::new(words).wrap().selectable(false));
}

/// A setting that's a number: its name with what it's at over a slider
/// as wide as the room. Dragged past the ends it usually has, a value
/// that's there already keeps them that far apart. Gives what it's set
/// to, when it's set otherwise. `usual` is what it comes set to, where
/// it comes set to anything: what a new object's is, the one this kind,
/// this cloth and this object make it (see [`widgets::slider_by`]).
pub(crate) fn slider_row(
    ui: &mut Ui,
    title: &str,
    value: f64,
    usual: impl Into<Option<f64>>,
    range: RangeInclusive<f64>,
    step: f64,
    shown: &str,
) -> Option<f64> {
    let usual = usual.into();
    slider_head(ui, title, shown);
    let range = range.start().min(value)..=range.end().max(value);
    let mut now = value;
    let wide = ui.available_width();
    let slider = widgets::slider(ui, title, &mut now, usual, range, step, wide, shown);
    ui.add_space(6.0);
    // (To what a step can say, and no further.)
    let now = stepped(now, usual);
    (slider.changed() && now != value).then_some(now)
}

/// What a slider is set to, to what a step can say and no further:
/// where that's what it comes set to (`usual`), that exactly.
fn stepped(now: f64, usual: Option<f64>) -> f64 {
    if usual == Some(now) {
        return now;
    }
    (now * 1e4).round() / 1e4
}

/// A setting that's a number, as [`slider_row`] has it, on a rail that
/// isn't read evenly from one end to the other: by `scale`.
pub(crate) fn slider_row_by(
    ui: &mut Ui,
    title: &str,
    value: f64,
    usual: impl Into<Option<f64>>,
    scale: &widgets::Scale<'_>,
    shown: &str,
) -> Option<f64> {
    let usual = usual.into();
    slider_head(ui, title, shown);
    let mut now = value;
    let wide = ui.available_width();
    let slider = widgets::slider_by(ui, title, &mut now, usual, scale, wide, shown);
    ui.add_space(6.0);
    let now = stepped(now, usual);
    (slider.changed() && now != value).then_some(now)
}

/// A slider's row's first line: the setting's name, with what it's at.
fn slider_head(ui: &mut Ui, title: &str, shown: &str) -> Response {
    let colors = theme::palette(ui.ctx());
    let (line, response) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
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
        let figure = theme::font(12.5, MEDIUM);
        widgets::words_at(
            ui,
            line.right_center(),
            Align2::RIGHT_CENTER,
            shown,
            figure,
            colors.text,
        );
    }
    response
}

/// A row with a setting's name at its left: gives the room beside the
/// name, for what it's set by. With no name, the whole row.
pub(crate) fn titled(ui: &mut Ui, title: &str) -> Rect {
    let colors = theme::palette(ui.ctx());
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    if title.is_empty() {
        return row;
    }
    if ui.is_rect_visible(row) {
        let words = widgets::fitted(ui, title, theme::regular(12.5), colors.text_secondary, TITLE - 6.0);
        let at = pos2(row.left(), row.center().y - words.size().y / 2.0);
        ui.painter().galley(at, words, colors.text_secondary);
    }
    Rect::from_min_max(pos2(row.left() + TITLE, row.top()), row.max)
}

/// Somewhere to put what a row's setting is set by: in `room`, from
/// its right, or from its left.
pub(crate) fn beside(ui: &mut Ui, title: &str, room: Rect, from_right: bool) -> Ui {
    let layout = if from_right {
        Layout::right_to_left(Align::Center)
    } else {
        Layout::left_to_right(Align::Center)
    };
    let within = egui::UiBuilder::new().id_salt(title).max_rect(room).layout(layout);
    let mut inside = ui.new_child(within);
    inside.spacing_mut().item_spacing = vec2(4.0, 0.0);
    inside
}

/// A setting that's on or off: its name, what it does in a word or
/// two (where its name doesn't say), and a switch at the right. Gives
/// what it's switched to, when it is.
pub(crate) fn toggle_row(ui: &mut Ui, title: &str, label: &str, on: bool) -> Option<bool> {
    let colors = theme::palette(ui.ctx());
    if label.is_empty() {
        let room = titled(ui, "");
        let words = widgets::fitted(
            ui,
            title,
            theme::regular(12.5),
            colors.text_secondary,
            room.width() - 44.0,
        );
        let at = pos2(room.left(), room.center().y - words.size().y / 2.0);
        ui.painter().galley(at, words, colors.text_secondary);
        let mut inside = beside(ui, title, room, true);
        return widgets::switch(&mut inside, title, on).clicked().then_some(!on);
    }
    let room = titled(ui, title);
    let words = widgets::fitted(ui, label, theme::font(12.5, MEDIUM), colors.text, room.width() - 44.0);
    let at = pos2(room.left(), room.center().y - words.size().y / 2.0);
    ui.painter().galley(at, words, colors.text);
    let mut inside = beside(ui, label, room, true);
    widgets::switch(&mut inside, label, on).clicked().then_some(!on)
}

/// A setting that's one of a few: its name, and the few side by side
/// in a rail (under the name, where they're too long to stand beside
/// it). Gives the one chosen, when another is.
pub(crate) fn pick_row(ui: &mut Ui, title: &str, choices: &[&str], chosen: usize) -> Option<usize> {
    pick_row_hinted(ui, title, choices, &[], chosen)
}

/// That setting, with what each of the few is said over it: `hints`
/// has one for each of `choices`, or none.
fn pick_row_hinted(ui: &mut Ui, title: &str, choices: &[&str], hints: &[&str], chosen: usize) -> Option<usize> {
    let colors = theme::palette(ui.ctx());
    let font = theme::font(12.0, SEMIBOLD);
    let widest = (choices.iter())
        .map(|choice| {
            let words = ui
                .painter()
                .layout_no_wrap(choice.to_string(), font.clone(), colors.text);
            words.size().x
        })
        .fold(0.0, f32::max);
    let mut now = chosen;
    let needed = (widest + 14.0) * choices.len() as f32 + 4.0;
    let changed = if needed <= ui.available_width() - TITLE {
        let room = titled(ui, title);
        let mut inside = beside(ui, title, room, true);
        let wide = room.width();
        widgets::segmented_hinted(&mut inside, title, choices, hints, &mut now, wide)
    } else if needed > ui.available_width() {
        // More than a whole line holds side by side (their names ran
        // into one another): a list, in a box that says the one chosen.
        let room = titled(ui, title);
        let mut inside = beside(ui, title, room, true);
        let shown = choices.get(chosen).copied().unwrap_or("");
        let button = widgets::choice_box(&mut inside, title, shown, room.width());
        let mut asked = None;
        egui::Popup::menu(&button)
            .align(egui::RectAlign::BOTTOM_END)
            .gap(4.0)
            .show(|ui| {
                for (place, choice) in choices.iter().enumerate() {
                    let button = ui.add(egui::Button::new(*choice).selected(place == chosen));
                    let button = match hints.get(place) {
                        Some(hint) => button.on_hover_text(*hint),
                        None => button,
                    };
                    if button.clicked() {
                        asked = Some(place);
                    }
                }
            });
        match asked {
            Some(place) if place != chosen => {
                now = place;
                true
            }
            _ => false,
        }
    } else {
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        let name = theme::regular(12.5);
        widgets::words_at(
            ui,
            line.left_center(),
            Align2::LEFT_CENTER,
            title,
            name,
            colors.text_secondary,
        );
        let wide = ui.available_width();
        let changed = widgets::segmented_hinted(ui, title, choices, hints, &mut now, wide);
        ui.add_space(6.0);
        changed
    };
    changed.then_some(now)
}

/// The settings of what's picked, and the design they're set in.
struct Form<'a> {
    document: &'a mut Document,
    /// The unit lengths are shown in.
    unit: Unit,
    /// A setting was tried out with a slider at this drawing.
    tried: bool,
}

impl Form<'_> {
    /// Tries a setting out on each object picked: over and over, as a
    /// slider is dragged.
    fn adjust(&mut self, edit: impl Fn(&mut Object)) {
        self.document.adjust_picked(edit);
        self.tried = true;
    }

    /// Sets each object picked otherwise: one change.
    fn change(&mut self, edit: impl Fn(&mut Object)) {
        self.document.change_picked(edit);
    }

    /// A length to set, shown in the unit: to two places of a
    /// millimetre where its steps are finer than a tenth. `usual` is
    /// what it comes set to (see [`slider_row`]).
    fn length(
        &mut self,
        ui: &mut Ui,
        title: &str,
        mm: f64,
        usual: impl Into<Option<f64>>,
        range: RangeInclusive<f64>,
        step: f64,
    ) -> Option<f64> {
        let places = if step < 0.1 { 2 } else { 1 };
        let shown = words().setting(mm, places, self.unit);
        slider_row(ui, title, mm, usual, range, step, &shown)
    }

    /// A length to set (see [`Form::length`]), with what it sets said
    /// over its name and its slider.
    fn length_hinted(
        &mut self,
        ui: &mut Ui,
        (title, hint): (&str, &str),
        (mm, usual): (f64, Option<f64>),
        range: RangeInclusive<f64>,
        step: f64,
    ) -> Option<f64> {
        let shown = words().setting(mm, 1, self.unit);
        slider_head(ui, title, &shown).on_hover_text(hint);
        let mut now = mm;
        let wide = ui.available_width();
        let slider = widgets::slider(ui, title, &mut now, usual, range, step, wide, &shown).on_hover_text(hint);
        ui.add_space(6.0);
        let now = stepped(now, usual);
        (slider.changed() && now != mm).then_some(now)
    }
}

/// How far something is turned, in whole degrees, as it's shown.
pub(crate) fn degrees(angle: f64) -> String {
    format!("{}°", angle.round() as i64)
}

/// A share of the whole, as it's shown.
pub(crate) fn percent(share: f64) -> String {
    format!("{}%", share.round() as i64)
}

/// Tries a setting out on each object picked that's sewn as a kind.
macro_rules! adjust {
    ($form:expr, $kind:ident, |$stitch:ident| $set:expr) => {
        $form.adjust(|object| {
            if let Stitch::$kind($stitch) = &mut object.stitch {
                $set;
            }
        })
    };
}

/// Sets each object picked that's sewn as a kind otherwise: one change.
macro_rules! change {
    ($form:expr, $kind:ident, |$stitch:ident| $set:expr) => {
        $form.change(|object| {
            if let Stitch::$kind($stitch) = &mut object.stitch {
                $set;
            }
        })
    };
}

/// Tries a setting of the pattern out on each pattern fill picked
/// that's sewn with that kind of pattern, whichever way it's sewn.
macro_rules! tune {
    ($form:expr, $kind:ident, |$set:ident| $to:expr) => {
        $form.adjust(|object| {
            object.stitch.tune_pattern(|texture| {
                if let FillTexture::$kind($set) = texture {
                    $to;
                }
            });
        })
    };
}

/// Sets the pattern of each pattern fill picked that's sewn with that
/// kind of pattern otherwise: one change.
macro_rules! retune {
    ($form:expr, $kind:ident, |$set:ident| $to:expr) => {
        $form.change(|object| {
            object.stitch.tune_pattern(|texture| {
                if let FillTexture::$kind($set) = texture {
                    $to;
                }
            });
        })
    };
}

/// Which way a fill's rows go (or those of a shape filled with yarn
/// back and forth): straight, as they are where `straight`, or along a
/// line laid across it as an arc, a peak or a wave (pressed again, the
/// other way over); and the fill angle tool, which sets it on the
/// cloth. True, when the tool's button is pressed.
fn rows_of(ui: &mut Ui, form: &mut Form<'_>, straight: bool, laid: Option<(RowShape, bool)>, aiming: bool) -> bool {
    let said = words();
    let room = titled(ui, said.direction);
    let mut inside = beside(ui, said.direction, room, false);
    if rows_button(&mut inside, said.sew_straight, None, false, straight).clicked() {
        form.change(|object| match &mut object.stitch {
            Stitch::Fill(fill) => fill.guide = None,
            Stitch::Couching(yarn) => yarn.guide = None,
            _ => {}
        });
    }
    for (shape, name) in [
        (RowShape::Arc, said.arc),
        (RowShape::Peak, said.peak),
        (RowShape::Wave, said.wave),
    ] {
        let over = laid == Some((shape, true));
        let lit = laid.is_some_and(|(laid, _)| laid == shape);
        if rows_button(&mut inside, name, Some(shape), over, lit).clicked() {
            form.change(|object| {
                object.lay_rows(shape);
            });
        }
    }
    let mut at_right = beside(ui, said.fill_angle, room, true);
    aim_button(&mut at_right, said.fill_angle, aiming)
        .on_hover_text(said.fill_angle_hint)
        .clicked()
}

/// One of the ways a fill's rows can go, to pick: a few rows drawn
/// that way, lit while it's the fill's.
fn rows_button(ui: &mut Ui, name: &str, shape: Option<RowShape>, over: bool, lit: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(SMALL), Sense::click());
    let said = name.to_string();
    response.widget_info(move || WidgetInfo::selected(Role::Button, true, lit, &said));
    if ui.is_rect_visible(rect) {
        small_ground(ui, &response, rect, lit);
        let ink = if lit { colors.accent } else { colors.icon() };
        let stroke = Stroke::new(1.5, ink);
        let picture = Rect::from_center_size(rect.center(), vec2(18.0, 14.0));
        // How far a row rises from its ends to its middle (down, the
        // other way over).
        let rise = picture.height() * 0.2 * if over { -1.0 } else { 1.0 };
        for step in [-1.0, 0.0, 1.0] {
            let y = picture.center().y + step * picture.height() * 0.3;
            let (left, right, middle) = (picture.left(), picture.right(), picture.center().x);
            match shape {
                None => {
                    ui.painter().line_segment([pos2(left, y), pos2(right, y)], stroke);
                }
                Some(RowShape::Arc) => {
                    let points = [
                        pos2(left, y + rise / 2.0),
                        pos2(middle, y - 1.5 * rise),
                        pos2(right, y + rise / 2.0),
                    ];
                    ui.painter().add(QuadraticBezierShape::from_points_stroke(
                        points,
                        false,
                        Color32::TRANSPARENT,
                        stroke,
                    ));
                }
                Some(RowShape::Peak) => {
                    let points = vec![
                        pos2(left, y + rise / 2.0),
                        pos2(middle, y - rise / 2.0),
                        pos2(right, y + rise / 2.0),
                    ];
                    ui.painter().add(Shape::line(points, stroke));
                }
                Some(RowShape::Wave) => {
                    let third = picture.width() / 3.0;
                    let points = [
                        pos2(left, y),
                        pos2(left + third, y - 2.0 * rise),
                        pos2(right - third, y + 2.0 * rise),
                        pos2(right, y),
                    ];
                    ui.painter().add(CubicBezierShape::from_points_stroke(
                        points,
                        false,
                        Color32::TRANSPARENT,
                        stroke,
                    ));
                }
            }
        }
    }
    response.on_hover_text(name)
}

/// The fill angle tool's button: an angle, lit while the tool is on.
fn aim_button(ui: &mut Ui, name: &str, on: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(SMALL), Sense::click());
    let said = name.to_string();
    response.widget_info(move || WidgetInfo::selected(Role::Button, true, on, &said));
    if ui.is_rect_visible(rect) {
        small_ground(ui, &response, rect, on);
        let ink = if on { colors.accent } else { colors.icon() };
        let stroke = Stroke::new(1.5, ink);
        let picture = Rect::from_center_size(rect.center(), Vec2::splat(16.0));
        // Two lines from a corner, and the arc between them.
        let corner = pos2(picture.left() + 1.0, picture.bottom() - 2.0);
        let open = 52f32.to_radians();
        let far = picture.width() - 1.0;
        let up = corner + vec2(open.cos(), -open.sin()) * far;
        let points = vec![up, corner, pos2(corner.x + far, corner.y)];
        ui.painter().add(Shape::line(points, stroke));
        let arc: Vec<Pos2> = (0..=8)
            .map(|i| {
                let turn = open * i as f32 / 8.0;
                corner + vec2(turn.cos(), -turn.sin()) * far * 0.55
            })
            .collect();
        ui.painter().add(Shape::line(arc, stroke));
    }
    response
}

/// What a small picture button stands on: the accent's wash while it's
/// lit, and what the pointer makes of it otherwise.
fn small_ground(ui: &Ui, response: &Response, rect: Rect, lit: bool) {
    let colors = theme::palette(ui.ctx());
    let corners = CornerRadius::same(7);
    let fill = if lit {
        colors.accent_wash()
    } else if response.is_pointer_button_down_on() {
        colors.pressed_fill()
    } else if response.hovered() {
        colors.quiet_fill()
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, corners, fill);
    if response.has_focus() {
        let ring = Stroke::new(2.0, colors.accent);
        ui.painter().rect_stroke(rect, corners, ring, StrokeKind::Outside);
    }
}

/// What's sewn under: Automatic, which leaves it to the engine, and
/// each part of it there is, on or off. Gives what's chosen, when
/// something is: none, for Automatic.
fn underlay_row<const N: usize>(ui: &mut Ui, set: bool, parts: [(&str, bool); N]) -> Option<Option<[bool; N]>> {
    let said = words();
    let room = titled(ui, said.underlay);
    let on: Vec<&str> = parts.iter().filter(|(_, on)| *on).map(|(name, _)| *name).collect();
    let shown = match (set, on.is_empty()) {
        (false, _) => said.automatic.to_string(),
        (true, true) => said.none.to_string(),
        (true, false) => on.join(", "),
    };
    let mut inside = beside(ui, said.underlay, room, true);
    let wide = room.width();
    let chosen = widgets::choice_box(&mut inside, said.underlay, &shown, wide);
    let now = parts.map(|(_, on)| on);
    let mut asked = None;
    egui::Popup::menu(&chosen)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(4.0)
        .show(|ui| {
            if ui.add(egui::Button::new(said.automatic).selected(!set)).clicked() {
                // (Left to the engine; or, from that, as it is now.)
                asked = Some(if set { None } else { Some(now) });
            }
            ui.separator();
            for (place, (name, on)) in parts.into_iter().enumerate() {
                if ui.add(egui::Button::new(name).selected(on)).clicked() {
                    let mut to = now;
                    to[place] = !on;
                    asked = Some(Some(to));
                }
            }
        });
    asked
}

/// How far apart an underlay's rows, and its zigzag's points, are set.
const UNDERLAY_GAPS: RangeInclusive<f64> = defaults::UNDERLAY_SPACING_LEAST..=defaults::UNDERLAY_SPACING_MOST;

/// A style's button, across and down, and the picture in it.
const STYLE: Vec2 = vec2(44.0, SMALL);
const STYLE_PICTURE: Vec2 = vec2(32.0, 17.0);
/// The most rows a fill's stagger is set to here, and how deep a
/// feather, mm.
const STAGGERS: (f64, f64) = (1.0, FillStitch::STAGGER_MOST as f64);
const FEATHERS: (f64, f64) = (0.0, FillStitch::FEATHER_MOST);

/// A fill's style: the four there are, each a button with a few rows
/// drawn as it sews them, the one the fill is of lit and named over
/// them (Custom, of settings that are no style's); and an arrow at
/// their right that brings out what a style sets, to set by hand: the
/// stagger, how far the needle points wander, how deep the rows' ragged
/// ends are and, of a fill that has them, at which ends and on which
/// side of the outline.
fn style_rows(ui: &mut Ui, form: &mut Form<'_>, fill: &FillStitch, cloth: &FabricPreset, open: &mut bool) {
    let said = words();
    let style = fill.style();
    let name = style.map_or(said.custom_pattern, |style| said.fill_style_name(style));
    let whole = format!("{}: {name}", said.fill_style);
    slider_head(ui, said.fill_style, name).widget_info(|| WidgetInfo::labeled(Role::Label, true, &whole));
    let room = titled(ui, "");
    let mut inside = beside(ui, said.fill_style, room, false);
    for each in FillStyle::ALL {
        if style_button(&mut inside, said.fill_style_name(each), each, style == Some(each)).clicked() {
            change!(form, Fill, |fill| fill.set_style(each));
        }
    }
    let mut at_right = beside(ui, said.adjust_style, room, true);
    if widgets::icon_button_switched(&mut at_right, Icon::Opened, Icon::Shut, said.adjust_style, 26.0, *open).clicked()
    {
        *open = !*open;
    }
    if !*open {
        return;
    }
    let spacing = fill.spacing.unwrap_or(cloth.fill_spacing);
    let rows = f64::from(fill.stagger_rows(spacing, fill.length_on(cloth)));
    let shown = format!("{}", rows as u32);
    let unsaid = FillStitch {
        stagger: None,
        ..fill.clone()
    };
    let comes = f64::from(unsaid.stagger_rows(spacing, fill.length_on(cloth)));
    if let Some(rows) = slider_row(ui, said.stagger, rows, comes, STAGGERS.0..=STAGGERS.1, 1.0, &shown) {
        adjust!(form, Fill, |fill| fill.stagger = Some(rows.round().max(1.0) as u32));
    }
    let wander = fill.randomness;
    if let Some(wander) = slider_row(
        ui,
        said.randomness,
        wander,
        FillStitch::default().randomness,
        0.0..=100.0,
        1.0,
        &percent(wander),
    ) {
        adjust!(form, Fill, |fill| fill.randomness = wander);
    }
    if let Some(deep) = form.length(
        ui,
        said.feather,
        fill.feather,
        FillStitch::default().feather,
        FEATHERS.0..=FEATHERS.1,
        0.1,
    ) {
        adjust!(form, Fill, |fill| fill.feather = deep);
    }
    // (With no feather there are no ragged ends to say anything of.)
    if fill.feather <= 0.0 {
        return;
    }
    let ends = FeatherEdges::ALL
        .iter()
        .position(|ends| *ends == fill.edges)
        .unwrap_or(0);
    if let Some(ends) = pick_row(ui, said.feather_edges, &said.feather_ends, ends) {
        let ends = FeatherEdges::ALL[ends];
        change!(form, Fill, |fill| fill.edges = ends);
    }
    let side = usize::from(fill.outside);
    if let Some(side) = pick_row(ui, said.position, &said.feather_sides, side) {
        change!(form, Fill, |fill| fill.outside = side == 1);
    }
    note(ui, said.feather_side_notes[side]);
    ui.add_space(6.0);
}

/// One of a fill's styles, to pick: a few rows drawn as it sews them,
/// each stitch a dash, lit while it's the fill's.
fn style_button(ui: &mut Ui, name: &str, style: FillStyle, lit: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(STYLE, Sense::click());
    let said = name.to_string();
    response.widget_info(move || WidgetInfo::selected(Role::Button, true, lit, &said));
    if ui.is_rect_visible(rect) {
        small_ground(ui, &response, rect, lit);
        let ink = if lit { colors.accent } else { colors.icon() };
        let stroke = Stroke::new(1.4, ink);
        let picture = Rect::from_center_size(rect.center(), STYLE_PICTURE);
        let (wander, deep, ends) = style.settings();
        let (at_start, at_end) = ends.sides();
        // (A number from none to one for a place, the same every time.)
        let chance = |row: usize, place: usize| ((row * 37 + place * 53 + 11) % 17) as f32 / 16.0;
        // A stitch, the hole between two, and how far a millimetre of
        // feather is here: further than to scale, the picture being
        // what tells the styles apart.
        let (stitch, hole, mm) = (9.0, 2.0, 6.0);
        let wander = (wander as f32 / 100.0 * 2.2).min(1.0);
        const ROWS: usize = 5;
        for row in 0..ROWS {
            let y = picture.top() + picture.height() * row as f32 / (ROWS - 1) as f32;
            // A turn of the thread is one tip: two rows end as far in.
            const TIPS: [f32; 6] = [0.3, 1.0, 0.1, 0.7, 0.45, 0.9];
            let short = |turn: usize, on: bool| if on { TIPS[turn % 6] * deep as f32 * mm } else { 0.0 };
            let left = picture.left() + short(row.div_ceil(2), at_start);
            let right = picture.right() - short(row / 2 + 3, at_end);
            // The needle points: a quarter of a stitch along from the
            // row before's, and as far off that as the style wanders.
            let shift = (row % 4) as f32 / 4.0 * stitch;
            let mut holes: Vec<f32> = (0..6)
                .map(|place| {
                    let off = (chance(row, place) - 0.5) * wander * stitch * 0.9;
                    picture.left() - stitch + shift + place as f32 * stitch + off
                })
                .filter(|x| *x > left + 2.5 && *x < right - 2.5)
                .collect();
            holes.push(right + hole / 2.0);
            let mut from = left;
            for at in holes {
                let to = at - hole / 2.0;
                if to > from {
                    ui.painter().line_segment([pos2(from, y), pos2(to, y)], stroke);
                }
                from = at + hole / 2.0;
            }
        }
    }
    response.on_hover_text(name)
}

/// How a shape's yarn is laid: round its outline or over it; and over
/// it, round and round or back and forth, where it begins and where it
/// ends, and (back and forth) which way its rows run, set as a fill's
/// are. Nothing of it for a line, which has only the yarn along it.
/// True, when the fill angle tool's button is pressed.
fn yarn_rows(
    ui: &mut Ui,
    form: &mut Form<'_>,
    yarn: &CouchingStitch,
    closed: bool,
    laid: Option<(RowShape, bool)>,
    aiming: bool,
) -> bool {
    if !closed {
        return false;
    }
    let said = words();
    let of = &said.couching;
    if let Some(fill) = pick_row_hinted(ui, of.shape, &of.shapes, &of.shape_hints, usize::from(yarn.fill)) {
        change!(form, Couching, |yarn| yarn.fill = fill == 1);
    }
    if !yarn.fill {
        return false;
    }
    let zigzag = yarn.rows == YarnRows::Zigzag;
    if let Some(rows) = pick_row_hinted(ui, of.rows, &of.row_kinds, &of.row_hints, usize::from(zigzag)) {
        let rows = if rows == 1 { YarnRows::Zigzag } else { YarnRows::Spiral };
        change!(form, Couching, |yarn| yarn.rows = rows);
    }
    let mut pressed = false;
    if zigzag {
        // Whichever corner suits, then the four.
        let now = (yarn.corner).map_or(0, |corner| {
            1 + YarnCorner::ALL.iter().position(|other| *other == corner).unwrap_or(0)
        });
        let hints = [
            of.auto_hint,
            of.corner_hint,
            of.corner_hint,
            of.corner_hint,
            of.corner_hint,
        ];
        if let Some(corner) = pick_row_hinted(ui, of.start, &of.corners, &hints, now) {
            let corner = corner
                .checked_sub(1)
                .and_then(|place| YarnCorner::ALL.get(place).copied());
            change!(form, Couching, |yarn| yarn.corner = corner);
        }
        if let Some(angle) = slider_row(
            ui,
            said.angle,
            yarn.angle,
            CouchingStitch::default().angle,
            -90.0..=90.0,
            1.0,
            &degrees(yarn.angle),
        ) {
            form.adjust(|object| {
                object.turn_rows(angle);
            });
        }
        pressed = rows_of(ui, form, yarn.guide.is_none(), laid, aiming);
    } else if let Some(center) = pick_row_hinted(
        ui,
        of.start,
        &of.spiral_starts,
        &of.spiral_start_hints,
        usize::from(yarn.center),
    ) {
        change!(form, Couching, |yarn| yarn.center = center == 1);
    }
    // (The far end of its rows: of a spiral, its middle or its outline.)
    let far = if zigzag { 2 } else { usize::from(yarn.center) };
    let hints = [of.opposite_hints[far], of.at_start_hint];
    if let Some(back) = pick_row_hinted(ui, of.end, &of.ends, &hints, usize::from(yarn.back)) {
        change!(form, Couching, |yarn| yarn.back = back == 1);
    }
    pressed
}

/// A fill in rows: which way they run and how far apart, how it fades,
/// how long its stitches are, how far it's carried past its outline,
/// and what's sewn under it.
fn fill_rows(ui: &mut Ui, form: &mut Form<'_>, fill: &FillStitch, cloth: &FabricPreset) {
    let said = words();
    if let Some(angle) = slider_row(
        ui,
        said.angle,
        fill.angle,
        FillStitch::default().angle,
        -90.0..=90.0,
        1.0,
        &degrees(fill.angle),
    ) {
        form.adjust(|object| {
            object.turn_rows(angle);
        });
    }
    let spacing = fill.spacing.unwrap_or(cloth.fill_spacing);
    if let Some(spacing) = form.length(ui, said.spacing, spacing, cloth.fill_spacing, 0.15..=0.8, 0.01) {
        adjust!(form, Fill, |fill| fill.spacing = Some(spacing));
    }
    // Thinning out toward one side: and, with Flip, toward the other.
    let fade = fill.fade.abs();
    let toward = if fill.fade < 0.0 { -1.0 } else { 1.0 };
    if let Some(fade) = slider_row(
        ui,
        said.fade,
        fade,
        FillStitch::default().fade.abs(),
        0.0..=100.0,
        1.0,
        &percent(fade),
    ) {
        adjust!(form, Fill, |fill| fill.fade = toward * fade);
    }
    if fill.fade != 0.0 {
        let room = titled(ui, "");
        let mut inside = beside(ui, said.flip, room, true);
        if widgets::capsule(&mut inside, said.flip, false, true).clicked() {
            change!(form, Fill, |fill| fill.fade = -fill.fade);
        }
    }
    let length = fill.length_on(cloth);
    let unsaid = FillStitch {
        length: None,
        ..fill.clone()
    };
    if let Some(length) = form.length(ui, said.length, length, unsaid.length_on(cloth), 1.5..=7.0, 0.1) {
        adjust!(form, Fill, |fill| fill.length = Some(length));
    }
    let pull = fill.pull.unwrap_or(cloth.fill_pull);
    if let Some(pull) = form.length(ui, said.pull_comp, pull, cloth.fill_pull, 0.0..=0.6, 0.05) {
        adjust!(form, Fill, |fill| fill.pull = Some(pull));
    }
    // (A fill that fades has nothing under it to show through.)
    if fill.fade != 0.0 {
        return;
    }
    let usual = FillUnderlay {
        edge: cloth.fill_edge_walk,
        rows: true,
    };
    let sewn = fill.underlay.unwrap_or(usual);
    let parts = [(said.edge_walk, sewn.edge), (said.rows, sewn.rows)];
    if let Some(asked) = underlay_row(ui, fill.underlay.is_some(), parts) {
        let under = asked.map(|[edge, rows]| FillUnderlay { edge, rows });
        change!(form, Fill, |fill| fill.underlay = under);
    }
    if sewn.edge || sewn.rows {
        let inset = fill.underlay_inset.unwrap_or(defaults::UNDERLAY_INSET);
        if let Some(inset) = form.length(
            ui,
            said.inset,
            inset,
            defaults::UNDERLAY_INSET,
            0.0..=defaults::UNDERLAY_INSET_MOST,
            0.05,
        ) {
            adjust!(form, Fill, |fill| fill.underlay_inset = Some(inset));
        }
    }
    // How far apart the rows under it are: closer, and there's more
    // under it.
    if sewn.rows {
        let gap = fill.underlay_spacing.unwrap_or(cloth.fill_underlay_spacing);
        if let Some(gap) = form.length(ui, said.row_gap, gap, cloth.fill_underlay_spacing, UNDERLAY_GAPS, 0.1) {
            adjust!(form, Fill, |fill| fill.underlay_spacing = Some(gap));
        }
    }
}

/// How wide a satin's columns are, as a whole, mm: what its figure is
/// as long as goes by, where it isn't said.
fn column_width(object: &Object, satin: &SatinStitch) -> f64 {
    let widths: Vec<f64> = (satin_rails(object, satin).unwrap_or_default().iter())
        .map(Rails::mean_width)
        .collect();
    if widths.is_empty() {
        satin.width
    } else {
        widths.iter().sum::<f64>() / widths.len() as f64
    }
}

/// A satin: its stitch and the figure its holes draw, how wide and how
/// close, how far it's carried past its edges, what's sewn under it,
/// and how its stitches lie and are split. `column`: how wide its
/// columns are, where its figure's length goes by that.
fn satin_rows(ui: &mut Ui, form: &mut Form<'_>, satin: &SatinStitch, column: f64, cloth: &FabricPreset) {
    let said = words();
    let styles = [SatinStyle::Satin, SatinStyle::SStitch, SatinStyle::Zigzag];
    let style = styles.iter().position(|style| *style == satin.style).unwrap_or(0);
    let names = [said.plain_satin, said.s_stitch, said.zig_zag];
    if let Some(style) = pick_row(ui, said.satin_style, &names, style) {
        let style = styles[style];
        change!(form, Satin, |satin| satin.style = style);
    }
    // (An S-stitch's holes and a zigzag's are where they are.)
    if satin.style == SatinStyle::Satin {
        figure_rows(ui, form, satin, column);
    }
    // (A column drawn as its sides, or found in a shape, is as wide as
    // that makes it.)
    let along = satin.column == SatinColumn::Centerline;
    if along && let Some(width) = form.length(ui, said.width, satin.width, SatinStitch::USUAL_WIDTH, 1.0..=10.0, 0.1) {
        adjust!(form, Satin, |satin| satin.width = width);
    }
    // What it does at a sharp corner: its stitches turn round it, or
    // it's two columns there, meeting in a point, one square against
    // the other, one over the other, or one run through and the other
    // ended on its side with its own stitches (as letters are sewn).
    let ways = [
        SatinCorners::Auto,
        SatinCorners::Mitred,
        SatinCorners::Cut,
        SatinCorners::Overlap,
        SatinCorners::Divided,
    ];
    let way = ways.iter().position(|way| *way == satin.corners).unwrap_or(0);
    if let Some(way) = pick_row(ui, said.satin_corners, &said.satin_corner_names, way) {
        let corners = ways[way];
        change!(form, Satin, |satin| satin.corners = corners);
    }
    // Where its columns meet, moved by hand on the cloth: found again.
    if satin.column == SatinColumn::Auto && !satin.joins.is_empty() {
        let room = titled(ui, said.joins);
        let mut inside = beside(ui, said.reset_joins, room, true);
        if widgets::capsule(&mut inside, said.reset_joins, false, true).clicked() {
            // (Lettering's, kept with its letters, too.)
            form.change(|object| {
                if let Stitch::Satin(satin) = &mut object.stitch {
                    satin.joins.clear();
                }
                if let Some(words) = &mut object.lettering {
                    words.joins.clear();
                }
            });
        }
    }
    let spacing = satin.spacing.unwrap_or(cloth.satin_spacing);
    if let Some(spacing) = form.length(ui, said.density, spacing, cloth.satin_spacing, 0.2..=1.0, 0.01) {
        adjust!(form, Satin, |satin| satin.spacing = Some(spacing));
    }
    // Where across the column that's measured, from the outside of each
    // bend toward the inside. (At the outside it's not kept at all, nor
    // the older word for the middle with it.)
    let at = satin.measured_at();
    let shown = percent(at * 100.0);
    let comes = SatinStitch::of_width(SatinStitch::USUAL_WIDTH);
    if let Some(at) = slider_row(
        ui,
        said.spacing_at,
        at,
        comes.measured_at(),
        0.0..=defaults::SPACING_AT_MOST,
        0.01,
        &shown,
    ) {
        adjust!(form, Satin, |satin| {
            satin.spacing_at = (at > 0.0).then_some(at);
            satin.even = false;
        });
    }
    let pull = satin.pull.unwrap_or(cloth.satin_pull);
    if let Some(pull) = form.length(ui, said.pull_comp, pull, cloth.satin_pull, 0.0..=0.6, 0.05) {
        adjust!(form, Satin, |satin| satin.pull = Some(pull));
    }
    let width = if along { satin.width } else { SatinStitch::USUAL_WIDTH };
    let sewn = (satin.underlay).unwrap_or_else(|| underlay_for_width(width, cloth.satin_underlay_from));
    let parts = [
        (said.center, sewn.center),
        (said.kind_name("contour"), sewn.edge),
        (said.zigzag, sewn.zigzag),
    ];
    if let Some(asked) = underlay_row(ui, satin.underlay.is_some(), parts) {
        let under = asked.map(|[center, edge, zigzag]| SatinUnderlay { center, edge, zigzag });
        change!(form, Satin, |satin| satin.underlay = under);
    }
    if sewn.edge || sewn.zigzag {
        let inset = satin.underlay_inset.unwrap_or(defaults::UNDERLAY_INSET);
        if let Some(inset) = form.length(
            ui,
            said.inset,
            inset,
            defaults::UNDERLAY_INSET,
            0.0..=defaults::UNDERLAY_INSET_MOST,
            0.05,
        ) {
            adjust!(form, Satin, |satin| satin.underlay_inset = Some(inset));
        }
    }
    // How far apart the zigzag's points under it are, along the column.
    if sewn.zigzag {
        let gap = satin.underlay_spacing.unwrap_or(defaults::UNDERLAY_SPACING);
        if let Some(gap) = form.length(ui, said.zigzag_gap, gap, defaults::UNDERLAY_SPACING, UNDERLAY_GAPS, 0.1) {
            adjust!(form, Satin, |satin| satin.underlay_spacing = Some(gap));
        }
    }
    let short = satin.short_stitches.unwrap_or(true);
    if let Some(short) = toggle_row(ui, said.curves, said.short_stitches, short) {
        change!(form, Satin, |satin| satin.short_stitches = (!short).then_some(false));
    }
    if let Some(even) = toggle_row(ui, said.stitches_row, said.even, !satin.square) {
        change!(form, Satin, |satin| satin.square = !even);
    }
    if let Some(lean) = slider_row(
        ui,
        said.lean,
        satin.lean,
        SatinStitch::of_width(SatinStitch::USUAL_WIDTH).lean,
        -60.0..=60.0,
        1.0,
        &degrees(satin.lean),
    ) {
        adjust!(form, Satin, |satin| satin.lean = lean);
    }
    // A stitch longer than this is sewn in parts: or never, with it off.
    let splits = satin.split != Some(0.0);
    if let Some(splits) = toggle_row(ui, said.auto_split, "", splits) {
        change!(form, Satin, |satin| satin.split = (!splits).then_some(0.0));
    }
    if splits {
        let over = satin.split.unwrap_or(defaults::SATIN_SPLIT);
        if let Some(over) = form.length(ui, said.split_over, over, defaults::SATIN_SPLIT, 3.0..=12.0, 0.1) {
            adjust!(form, Satin, |satin| satin.split = Some(over));
        }
    }
}

/// A satin's figure, drawn by its needle holes: none, or one of those
/// there are, in a box that opens on them; and with one, how long each
/// of its repeats is along the column, how far in from the sides it's
/// drawn, and whether it's turned to point back along the column. A
/// figure picked is as long as suits it, again.
fn figure_rows(ui: &mut Ui, form: &mut Form<'_>, satin: &SatinStitch, column: f64) {
    let said = words();
    let room = titled(ui, said.satin_pattern);
    let mut inside = beside(ui, said.satin_pattern, room, true);
    let wide = inside.available_width();
    let chosen = widgets::choice_box(&mut inside, said.satin_pattern, said.satin_figure(satin.pattern), wide);
    let mut asked = None;
    egui::Popup::menu(&chosen)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(4.0)
        .show(|ui| {
            for each in std::iter::once(None).chain(SatinPattern::ALL.map(Some)) {
                let named = egui::Button::new(said.satin_figure(each)).selected(each == satin.pattern);
                if ui.add(named).clicked() {
                    asked = Some(each);
                }
            }
        });
    if let Some(figure) = asked.filter(|figure| *figure != satin.pattern) {
        change!(form, Satin, |satin| {
            satin.pattern = figure;
            satin.pattern_length = None;
        });
    }
    if satin.pattern.is_none() {
        return;
    }
    let length = satin.figure_length(column);
    let suits = SatinStitch {
        pattern_length: None,
        pattern_margin: None,
        ..satin.clone()
    };
    if let Some(length) = form.length(ui, said.size, length, suits.figure_length(column), 1.0..=40.0, 0.1) {
        adjust!(form, Satin, |satin| satin.pattern_length = Some(length));
    }
    let margin = satin.figure_margin(column);
    let range = defaults::PATTERN_MARGIN_LEAST..=defaults::PATTERN_MARGIN_MOST;
    if let Some(margin) = form.length(ui, said.margin, margin, suits.figure_margin(column), range, 0.05) {
        adjust!(form, Satin, |satin| satin.pattern_margin = Some(margin));
    }
    if let Some(flip) = toggle_row(ui, said.flip, "", satin.pattern_flip) {
        change!(form, Satin, |satin| satin.pattern_flip = flip);
    }
}

/// A pattern fill: a picture of its pattern as it's laid out; the
/// pattern, chosen from the gallery; the way it's sewn, in a running
/// stitch or worked into a fill; and all that's set of the pattern.
fn pattern_rows(
    ui: &mut Ui,
    form: &mut Form<'_>,
    texture: &FillTexture,
    mode: PatternMode,
    cloth: &FabricPreset,
    (pictured, editor): (&mut Option<Pictured>, &mut Option<Editor>),
    library: &[OwnPattern],
) {
    let said = words();
    pattern_picture(ui, texture, pictured);
    ui.add_space(8.0);
    let room = titled(ui, said.pattern_row);
    let mut inside = beside(ui, said.pattern_row, room, true);
    // The pencil at the row's end: the pattern's points, to move in a
    // window. (A sashiko has none: it's drawn by rule.)
    // (Before it, at the very end: a new one, drawn from nothing or
    // begun from a shape or an SVG file.)
    if widgets::icon_button_when(&mut inside, Icon::Add, said.new_pattern, 26.0, true).clicked() {
        *editor = Some(Editor::new(form.document, library));
    }
    let drawn = matches!(texture, FillTexture::Motif(_));
    let pencil = if drawn {
        said.edit_pattern
    } else {
        said.sashiko_no_points
    };
    if widgets::icon_button_when(&mut inside, Icon::EditPattern, pencil, 26.0, drawn).clicked() {
        *editor = Editor::of(form.document, texture, library);
    }
    let wide = inside.available_width();
    let opener = widgets::choice_box(&mut inside, said.pattern_row, &patterns::name_of(texture), wide);
    match patterns::gallery(&opener, &form.document.design, library, texture) {
        Some(Chosen::Engine(pattern)) => {
            form.document.set_pattern(pattern);
        }
        // One of the design's own; or one kept for every design, which
        // is the design's too from now on.
        Some(Chosen::Own(name)) => match library.iter().find(|kept| kept.name == name) {
            Some(kept) if form.document.design.own_pattern(&name).is_none() => {
                form.document.set_pattern_kept(kept);
            }
            _ => {
                form.document.set_own_pattern(&name);
            }
        },
        None => {}
    }
    const MODES: [PatternMode; 3] = [PatternMode::Motif, PatternMode::Texture, PatternMode::Outline];
    let at = MODES.iter().position(|other| *other == mode).unwrap_or(0);
    if let Some(chosen) = pick_row(ui, said.pattern_mode, &said.pattern_modes, at) {
        form.document.set_pattern_mode(MODES[chosen]);
    }
    note(ui, said.pattern_mode_notes[at]);
    ui.add_space(8.0);
    match texture {
        FillTexture::Motif(motif) => motif_rows(ui, form, motif, mode, cloth),
        FillTexture::Sashiko(sashiko) => sashiko_rows(ui, form, sashiko, mode, cloth),
    }
}

/// A pattern that's a figure: how large it is (its longer side), how
/// far apart its copies are and how they're laid out; and, in a
/// running stitch, the kind of running stitch it's sewn in and how
/// long its stitches are.
fn motif_rows(ui: &mut Ui, form: &mut Form<'_>, motif: &MotifStitch, mode: PatternMode, cloth: &FabricPreset) {
    let said = words();
    // In a running stitch: which, of the five a sashiko has too.
    if mode != PatternMode::Texture {
        let runs = PatternRun::ALL.map(|run| said.pattern_run(run));
        let run = motif.run();
        let at = PatternRun::ALL.iter().position(|other| *other == run).unwrap_or(0);
        if let Some(chosen) = pick_row(ui, said.run_row, &runs, at) {
            let run = PatternRun::ALL[chosen];
            retune!(form, Motif, |motif| motif.set_run(run));
        }
    }
    let (wide, tall) = motif.figure_size();
    let longer = wide.max(tall);
    // (One of the engine's patterns comes as large, its copies as far
    // apart, as the pattern has it; one drawn here comes as it was drawn.)
    let comes = (motif.named.as_deref()).and_then(broidy_engine::patterns::named);
    let comes = comes.and_then(|pattern| pattern.motif());
    let size = comes
        .as_ref()
        .map(|comes| comes.figure_size())
        .map(|(wide, tall)| wide.max(tall));
    let apart = comes.as_ref().map(|comes| comes.tile_laid());
    if longer > 0.001
        && let Some(longer) = form.length(ui, said.size, longer, size, 1.0..=30.0, 0.1)
    {
        tune!(form, Motif, |motif| motif.resize(longer));
    }
    let tile = motif.tile_laid();
    if let Some(across) = form.length(ui, said.tile_width, tile.0, apart.map(|tile| tile.0), 1.0..=50.0, 0.1) {
        tune!(form, Motif, |motif| {
            *motif = motif.as_drawn();
            motif.tile = Some((across, motif.tile_laid().1));
        });
    }
    // Along the outline there's one row of copies, bent to follow it:
    // how far apart they are along it is all there is to lay out.
    if mode == PatternMode::Outline {
        let length = motif.length.unwrap_or(cloth.run_length);
        if let Some(length) = form.length(ui, said.length, length, cloth.run_length, 1.0..=5.0, 0.1) {
            tune!(form, Motif, |motif| motif.length = Some(length));
        }
        return;
    }
    if let Some(down) = form.length(ui, said.tile_height, tile.1, apart.map(|tile| tile.1), 1.0..=50.0, 0.1) {
        tune!(form, Motif, |motif| {
            *motif = motif.as_drawn();
            motif.tile = Some((motif.tile_laid().0, down));
        });
    }
    let room = titled(ui, said.layout);
    let layout = motif.layout_laid();
    // The copies touching again: as far apart as the motif is wide and
    // tall.
    let tiled = motif.as_drawn().tile.is_some();
    let mut inside = beside(ui, said.layout, room, true);
    if tiled && widgets::capsule(&mut inside, said.fit, false, true).clicked() {
        retune!(form, Motif, |motif| {
            *motif = motif.as_drawn();
            motif.tile = None;
        });
    }
    let wide = inside.available_width();
    let chosen = widgets::choice_box(&mut inside, said.layout, said.motif_layout(layout), wide);
    let mut asked = None;
    egui::Popup::menu(&chosen)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(4.0)
        .show(|ui| {
            for each in MotifLayout::ALL {
                let named = egui::Button::new(said.motif_layout(each)).selected(each == layout);
                if ui.add(named).clicked() {
                    asked = Some(each);
                }
            }
        });
    if let Some(layout) = asked {
        retune!(form, Motif, |motif| {
            *motif = motif.as_drawn();
            motif.layout = Some(layout);
        });
    }
    if mode == PatternMode::Motif {
        let length = motif.length.unwrap_or(cloth.run_length);
        if let Some(length) = form.length(ui, said.length, length, cloth.run_length, 1.0..=5.0, 0.1) {
            tune!(form, Motif, |motif| motif.length = Some(length));
        }
    }
    note(ui, said.motif_note);
}

/// A pattern of sashiko: in a running stitch, the kind of running
/// stitch it's sewn in and how long its stitches are; and either way,
/// how large it is and how far it's turned.
fn sashiko_rows(ui: &mut Ui, form: &mut Form<'_>, sashiko: &SashikoStitch, mode: PatternMode, cloth: &FabricPreset) {
    let said = words();
    let running = mode != PatternMode::Texture;
    // Along the outline: how far in from it the band of the pattern
    // goes.
    if let Some(band) = sashiko.band
        && let Some(band) = form.length(
            ui,
            said.pattern_band,
            band,
            sashiko.size.unwrap_or(defaults::SASHIKO_SIZE),
            1.0..=30.0,
            0.5,
        )
    {
        tune!(form, Sashiko, |sashiko| sashiko.band = Some(band));
    }
    if running {
        let runs = PatternRun::ALL.map(|run| said.pattern_run(run));
        let run = sashiko.run();
        let at = PatternRun::ALL.iter().position(|other| *other == run).unwrap_or(0);
        if let Some(chosen) = pick_row(ui, said.run_row, &runs, at) {
            let run = PatternRun::ALL[chosen];
            retune!(form, Sashiko, |sashiko| sashiko.set_run(run));
        }
    }
    let size = sashiko.size.unwrap_or(defaults::SASHIKO_SIZE);
    if let Some(size) = form.length(
        ui,
        said.scale,
        size,
        defaults::SASHIKO_SIZE,
        SASHIKO_SIZES.0..=SASHIKO_SIZES.1,
        0.5,
    ) {
        tune!(form, Sashiko, |sashiko| sashiko.size = Some(size));
    }
    if running {
        let length = sashiko.length.unwrap_or(cloth.run_length);
        let lengths = SASHIKO_LENGTHS.0..=SASHIKO_LENGTHS.1;
        if let Some(length) = form.length(ui, said.stitch_length, length, cloth.run_length, lengths, 0.1) {
            tune!(form, Sashiko, |sashiko| sashiko.length = Some(length));
        }
    }
    let angle = sashiko.angle;
    if let Some(angle) = slider_row(
        ui,
        said.pattern_angle,
        angle,
        SashikoStitch::default().angle,
        0.0..=360.0,
        1.0,
        &degrees(angle),
    ) {
        tune!(form, Sashiko, |sashiko| sashiko.angle = angle);
    }
}

/// A pattern as it's sewn over an area: its lines, laid out, in a
/// window. About two rows of it, however large it is.
fn pattern_picture(ui: &mut Ui, texture: &FillTexture, pictured: &mut Option<Pictured>) {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), MOTIF), Sense::hover());
    let said = format!("{}: {}", words().pattern_fill, patterns::name_of(texture));
    response.widget_info(move || WidgetInfo::labeled(Role::Image, true, &said));
    if !ui.is_rect_visible(rect) {
        return;
    }
    ui.painter()
        .rect_filled(rect, CornerRadius::same(8), colors.quiet_fill());
    // (Drawn again only when the pattern or the room for it changes.)
    let room = [rect.width().round() as u32, rect.height().round() as u32];
    let kept = pictured
        .as_ref()
        .is_some_and(|(of, at, _, _)| of == texture && *at == room);
    if !kept {
        // As large as shows about two of it down the window.
        let one = match texture {
            FillTexture::Motif(motif) => {
                let tile = motif.tile_laid();
                tile.0.max(tile.1)
            }
            FillTexture::Sashiko(sashiko) => sashiko.size.unwrap_or(defaults::SASHIKO_SIZE),
        };
        let tall = (one * 2.2).clamp(2.0, 200.0);
        let across = tall * f64::from(rect.width() / rect.height().max(1.0));
        let lines = texture.drawn_over(across, tall, 1.0);
        *pictured = Some((texture.clone(), room, (across, tall), lines));
    }
    if let Some((_, _, of, lines)) = pictured {
        patterns::drawn(ui, rect.shrink(1.0), lines, *of, Stroke::new(1.2, colors.text));
    }
}

/// The two ways a photo is sewn, by their own names in any language:
/// Flash's rows, and Reef's one wandering line.
pub(crate) const PHOTO_STYLES: [&str; 2] = ["Flash", "Reef"];
/// How far apart Flash's rows can be set, mm.
pub(crate) const FLASH_SPACINGS: (f64, f64) = (0.8, 4.0);

/// Which of a Reef line's two ways of going one is nearer: in short
/// twigs (coral, the first) or in long winding passages (a maze).
pub(crate) fn reef_line(winding: f64) -> usize {
    usize::from(winding > (ReefLine::CORAL + ReefLine::MAZE) / 2.0)
}

/// A photo: the way it's sewn, and what there is to set of that way (of
/// Flash which way its rows run and how far apart, of Reef how its line
/// goes, how close its loops lie and how its features stand out); how
/// stark it is, the cloth it's for, and whether its background is left
/// bare.
fn photo_rows(ui: &mut Ui, form: &mut Form<'_>, photo: &PhotoStitch) {
    let said = words();
    let is_reef = matches!(photo.style, PhotoStyle::Reef(_));
    if let Some(style) = pick_row(ui, said.style, &PHOTO_STYLES, usize::from(is_reef)) {
        form.change(|object| {
            object.set_photo_style(style == 1);
        });
    }
    if let PhotoStyle::Reef(line) = &photo.style {
        let lines = [said.coral, said.maze];
        if let Some(chosen) = pick_row(ui, said.line, &lines, reef_line(line.winding)) {
            let winding = if chosen == 1 { ReefLine::MAZE } else { ReefLine::CORAL };
            change!(form, Photo, |photo| {
                if let PhotoStyle::Reef(line) = &mut photo.style {
                    line.winding = winding;
                }
            });
        }
        if let Some(spacing) = form.length(
            ui,
            said.spacing,
            line.spacing,
            ReefLine::default().spacing,
            reef::SPACING,
            0.05,
        ) {
            adjust!(form, Photo, |photo| {
                if let PhotoStyle::Reef(line) = &mut photo.style {
                    line.spacing = spacing;
                }
            });
        }
        let detail = said.figure(line.detail, 1);
        if let Some(detail) = slider_row(
            ui,
            said.detail,
            line.detail,
            ReefLine::default().detail,
            reef::DETAIL,
            0.1,
            &detail,
        ) {
            adjust!(form, Photo, |photo| {
                if let PhotoStyle::Reef(line) = &mut photo.style {
                    line.detail = detail;
                }
            });
        }
    }
    if let PhotoStyle::Flash(rows) = &photo.style {
        if let Some(angle) = slider_row(
            ui,
            said.angle,
            rows.angle,
            broidy_engine::model::FlashRows::default().angle,
            -90.0..=90.0,
            1.0,
            &degrees(rows.angle),
        ) {
            adjust!(form, Photo, |photo| {
                if let PhotoStyle::Flash(rows) = &mut photo.style {
                    rows.angle = angle;
                }
            });
        }
        let spacings = FLASH_SPACINGS.0..=FLASH_SPACINGS.1;
        if let Some(spacing) = form.length(
            ui,
            said.spacing,
            rows.spacing,
            broidy_engine::model::FlashRows::default().spacing,
            spacings,
            0.05,
        ) {
            adjust!(form, Photo, |photo| {
                if let PhotoStyle::Flash(rows) = &mut photo.style {
                    rows.spacing = spacing;
                }
            });
        }
    }
    let contrast = words().figure(photo.contrast, 0);
    if let Some(contrast) = slider_row(
        ui,
        said.contrast,
        photo.contrast,
        PhotoStitch::of(photo.image).contrast,
        -100.0..=100.0,
        1.0,
        &contrast,
    ) {
        adjust!(form, Photo, |photo| photo.contrast = contrast);
    }
    let cloths = [said.light, said.dark];
    if let Some(dark) = pick_row(ui, said.cloth, &cloths, usize::from(photo.dark_cloth)) {
        form.change(|object| {
            object.set_photo_cloth(dark == 1);
        });
    }
    // (Turned on again, it's as tolerant as it was when it was last on.)
    let kept = egui::Id::unique("stitch-photo-tolerance");
    let bare = photo.background.is_some();
    if let Some(tolerance) = photo.background {
        ui.data_mut(|data| data.insert_temp(kept, tolerance));
    }
    if let Some(bare) = toggle_row(ui, said.remove_background, "", bare) {
        let last = ui.data(|data| data.get_temp::<f64>(kept));
        let tolerance = last.unwrap_or(PhotoStitch::BACKGROUND_TOLERANCE);
        change!(form, Photo, |photo| photo.background = bare.then_some(tolerance));
    }
    if let Some(tolerance) = photo.background {
        let share = tolerance * 100.0;
        if let Some(share) = slider_row(
            ui,
            said.tolerance,
            share,
            PhotoStitch::BACKGROUND_TOLERANCE * 100.0,
            0.0..=100.0,
            1.0,
            &percent(share),
        ) {
            adjust!(form, Photo, |photo| photo.background = Some(share / 100.0));
        }
    }
    note(ui, if is_reef { said.reef_note } else { said.photo_note });
}

/// A tartan's ready-made setts: under a "Sett" head, with the one its
/// stripes and direction are at its right (Custom, where they're no
/// sett's), a tile for each, three to a row as wide as the panel, with
/// a swatch of it in the thread of what's picked and its name. One
/// pressed sets the stripes and their direction of each tartan picked,
/// in its own thread: one change; the rows under them are its stripes,
/// to change as any.
fn sett_rows(ui: &mut Ui, form: &mut Form<'_>, tartan: &TartanStitch, main: Color) {
    let said = words();
    let now = tartan.ready_sett();
    let name = now.map_or(said.custom_pattern, |sett| said.sett_name(sett));
    let whole = format!("{}: {name}", said.sett);
    slider_head(ui, said.sett, name).widget_info(|| WidgetInfo::labeled(Role::Label, true, &whole));
    ui.add_space(4.0);
    let between = (SETTS_ACROSS - 1) as f32 * BETWEEN;
    let each = ((ui.available_width() - between) / SETTS_ACROSS as f32).floor();
    for (row, setts) in Sett::ALL.chunks(SETTS_ACROSS).enumerate() {
        if row > 0 {
            ui.add_space(BETWEEN);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = BETWEEN;
            for &sett in setts {
                if sett_tile(ui, sett, main, now == Some(sett), vec2(each, SETT_TALL)).clicked() {
                    form.change(|object| {
                        let main = object.thread;
                        if let Stitch::Tartan(tartan) = &mut object.stitch {
                            tartan.set_sett(sett, main);
                        }
                    });
                }
            }
        });
    }
    ui.add_space(12.0);
}

/// A ready-made sett, to choose: a swatch of it, and its name under it.
/// On the accent's wash, with a line round it, while it's the tartan's.
fn sett_tile(ui: &mut Ui, sett: Sett, main: Color, lit: bool, size: Vec2) -> Response {
    let colors = theme::palette(ui.ctx());
    let called = words().sett_name(sett);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, lit, called));
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(10);
        let fill = match (lit, response.hovered()) {
            (true, _) => colors.accent_wash(),
            (false, true) => colors.pressed_fill(),
            (false, false) => colors.quiet_fill(),
        };
        ui.painter().rect_filled(rect, corners, fill);
        if lit {
            let edge = Stroke::new(1.5, colors.accent);
            ui.painter().rect_stroke(rect, corners, edge, StrokeKind::Inside);
        }
        if response.has_focus() {
            let ring = Stroke::new(2.0, colors.accent);
            ui.painter().rect_stroke(rect, corners, ring, StrokeKind::Outside);
        }
        let swatch = Rect::from_min_size(rect.min + vec2(7.0, 7.0), vec2(size.x - 14.0, SETT_SWATCH));
        woven(ui, swatch, &sett.stripes(main), sett.one_way());
        let ink = if lit { colors.accent } else { colors.text };
        let words = widgets::fitted(ui, called, theme::font(10.5, MEDIUM), ink, size.x - 8.0);
        let at = pos2(
            rect.center().x - words.size().x / 2.0,
            rect.bottom() - 6.0 - words.size().y,
        );
        ui.painter().galley(at, words, ink);
    }
    response
}

/// A swatch of a sett over `room`: its stripes laid out and back from
/// the middle as the engine lays them, level, and, both ways, upright
/// too, each showing through the other where they cross.
fn woven(ui: &Ui, room: Rect, stripes: &[Stripe], one_way: bool) {
    let order = broidy_engine::stitch::tartan::repeat(stripes.len());
    let whole: f32 = order.iter().map(|&i| stripes[i].width as f32).sum();
    if stripes.is_empty() || whole <= 0.0 || room.width() < 1.0 {
        return;
    }
    let scale = room.width() / SETT_SHOWN;
    // Each stripe's stretch along a side from `low` to `high`, pixels,
    // the first about `middle`.
    let laid = |low: f32, high: f32, middle: f32| -> Vec<(Color32, f32, f32)> {
        let mut out = Vec::new();
        let mut at = middle - stripes[0].width as f32 * scale / 2.0;
        at -= ((at - low) / (whole * scale)).ceil().max(0.0) * whole * scale;
        while at < high {
            for &i in &order {
                let wide = stripes[i].width as f32 * scale;
                let c = stripes[i].color;
                out.push((Color32::from_rgb(c.r, c.g, c.b), at, at + wide));
                at += wide;
            }
        }
        out
    };
    let painter = ui.painter_at(room);
    for (color, from, to) in laid(room.top(), room.bottom(), room.center().y) {
        let band = Rect::from_x_y_ranges(room.x_range(), from..=to);
        painter.rect_filled(band, CornerRadius::ZERO, color);
    }
    if !one_way {
        for (color, from, to) in laid(room.left(), room.right(), room.center().x) {
            let band = Rect::from_x_y_ranges(from..=to, room.y_range());
            painter.rect_filled(band, CornerRadius::ZERO, color.gamma_multiply(0.5));
        }
    }
    let edge = Stroke::new(1.0, Color32::from_black_alpha(46));
    ui.painter()
        .rect_stroke(room, CornerRadius::ZERO, edge, StrokeKind::Inside);
}

impl StitchPanel {
    /// A tartan's stripes, a row each: what it goes by and how wide it
    /// is, over a dab of its color, which opens the threads to choose
    /// another from, the rail its width is set on, and, while there's
    /// more than one, a button that takes it away. Under them, a button
    /// that adds one, until there are [`MOST_STRIPES`], and how they
    /// repeat. With several tartans picked, the rows are the first's,
    /// and what's set is set of that stripe in each that has it.
    fn stripes(
        &mut self,
        ui: &mut Ui,
        form: &mut Form<'_>,
        tartan: &TartanStitch,
        coloring: Option<usize>,
        settings: &mut Settings,
    ) {
        let said = words();
        let colors = theme::palette(ui.ctx());
        let (line, head) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        head.widget_info(|| WidgetInfo::labeled(Role::Label, true, said.stripes));
        if ui.is_rect_visible(line) {
            let font = theme::font(12.5, SEMIBOLD);
            widgets::words_at(
                ui,
                line.left_center(),
                Align2::LEFT_CENTER,
                said.stripes,
                font,
                colors.text,
            );
        }
        ui.add_space(2.0);
        let scale = widgets::Scale {
            share: &stripe_share,
            value: &|share| stripe_stepped(stripe_at(share), 0.0),
            stepped: &stripe_stepped,
        };
        let several = tartan.sett.len() > 1;
        let mut coloring = coloring;
        for (at, stripe) in tartan.sett.iter().enumerate() {
            let name = said.stripe(at + 1);
            let shown = said.setting(stripe.width, 1, form.unit);
            slider_head(ui, &name, &shown);
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), SMALL), Sense::hover());
            let mut inside = beside(ui, &name, row, false);

            // Its color: the threads open beside the dab.
            let (dot, dab) = inside.allocate_exact_size(Vec2::splat(SMALL), Sense::click());
            let called = said.stripe_color(at + 1);
            dab.widget_info(|| WidgetInfo::labeled(Role::Button, true, &called));
            if dab.clicked() && coloring != Some(at) {
                // (Perhaps while another stripe's threads are open:
                // these are shown from the next drawing on, when those
                // are gone.)
                self.threads = ThreadPicker::default();
                self.threads.open(settings);
                self.coloring = Some(at);
                coloring = None;
                ui.ctx().request_repaint();
            }
            if inside.is_rect_visible(dot) {
                let ground = if dab.is_pointer_button_down_on() {
                    colors.pressed_fill()
                } else if dab.hovered() || dab.has_focus() || coloring == Some(at) {
                    colors.quiet_fill()
                } else {
                    Color32::TRANSPARENT
                };
                inside.painter().rect_filled(dot, CornerRadius::same(7), ground);
                let fill = Color32::from_rgb(stripe.color.r, stripe.color.g, stripe.color.b);
                inside.painter().circle_filled(dot.center(), 10.0, fill);
                let edge = Stroke::new(1.0, Color32::from_black_alpha(46));
                inside.painter().circle_stroke(dot.center(), 9.5, edge);
            }
            if coloring == Some(at) {
                let in_use = (settings.recent_threads.iter())
                    .find(|recent| recent.color == stripe.color)
                    .cloned()
                    .unwrap_or_else(|| Thread::of(stripe.color));
                match self.threads.show(&dab, &in_use, settings) {
                    Some(thread_picker::Chosen::Thread(thread)) => {
                        settings.used(&thread);
                        let color = thread.color;
                        form.change(|object| color_stripe(object, at, color));
                    }
                    Some(thread_picker::Chosen::NewColor) => {
                        self.awaited = Some(at);
                        self.asked = Some(crate::tools::Asked::NewColor);
                    }
                    Some(thread_picker::Chosen::AddTable) => self.asked = Some(crate::tools::Asked::ColorTable),
                    Some(thread_picker::Chosen::ShowTables) => self.asked = Some(crate::tools::Asked::ColorTables),
                    None => {}
                }
                if self.threads.is_open() {
                    self.coloring = Some(at);
                }
            }

            // How wide it is, and the button that takes it away.
            let takes = if several { 26.0 } else { 0.0 };
            let wide = (inside.available_width() - takes).max(40.0);
            let mut now = stripe.width;
            // (A stripe is as wide as its sett has it: it comes at no
            // width of its own.)
            let slider = widgets::slider_by(&mut inside, &name, &mut now, None, &scale, wide, &shown);
            let now = (now * 1e4).round() / 1e4;
            if slider.changed() && now != stripe.width {
                adjust!(form, Tartan, |tartan| if let Some(stripe) = tartan.sett.get_mut(at) {
                    stripe.width = now;
                });
            }
            if several && widgets::icon_button(&mut inside, Icon::Close, &said.remove_stripe(at + 1), 22.0).clicked() {
                change!(
                    form,
                    Tartan,
                    |tartan| if tartan.sett.len() > 1 && at < tartan.sett.len() {
                        tartan.sett.remove(at);
                    }
                );
            }
            ui.add_space(6.0);
        }
        if tartan.sett.len() < MOST_STRIPES {
            ui.add_space(2.0);
            if widgets::capsule(ui, said.add_stripe, false, true).clicked() {
                change!(form, Tartan, |tartan| if tartan.sett.len() < MOST_STRIPES {
                    let color = unlike(&tartan.sett);
                    tartan.sett.push(Stripe {
                        color,
                        width: NEW_STRIPE,
                    });
                });
            }
            ui.add_space(8.0);
        }
        note(ui, said.stripes_note);
        ui.add_space(8.0);
    }
}

/// Gives a stripe of an object sewn as a tartan a color, where it has
/// that stripe.
fn color_stripe(object: &mut Object, stripe: usize, color: Color) {
    if let Stitch::Tartan(tartan) = &mut object.stitch
        && let Some(stripe) = tartan.sett.get_mut(stripe)
    {
        stripe.color = color;
    }
}

/// The color of a stripe added to those there are: of the app's own
/// colors, the one least like any of them.
fn unlike(sett: &[Stripe]) -> Color {
    let apart = |one: Color, other: Color| {
        let part = |one: u8, other: u8| (i32::from(one) - i32::from(other)).pow(2);
        part(one.r, other.r) + part(one.g, other.g) + part(one.b, other.b)
    };
    let nearest = |color: Color| sett.iter().map(|stripe| apart(color, stripe.color)).min();
    (threads::basic().iter())
        .map(|thread| thread.color)
        .max_by_key(|color| nearest(*color))
        .unwrap_or(Color::rgb(0, 0, 0))
}

/// How far along its rail a stripe's width is, from 0 to 1: the rail
/// is read by the square of how far along it, so the narrow widths,
/// which most stripes have, are the ones with the most room.
fn stripe_share(width: f64) -> f64 {
    let (least, most) = STRIPE_WIDTHS;
    ((width - least) / (most - least)).clamp(0.0, 1.0).sqrt()
}

/// The width that far along the rail.
fn stripe_at(share: f64) -> f64 {
    let (least, most) = STRIPE_WIDTHS;
    least + (most - least) * share * share
}

/// A width so many steps on, to the nearest it can be set to and no
/// further than the rail's ends.
fn stripe_stepped(width: f64, steps: f64) -> f64 {
    let (least, most) = STRIPE_WIDTHS;
    (((width + steps * STRIPE_STEP) / STRIPE_STEP).round() * STRIPE_STEP).clamp(least, most)
}

/// Coverage, of a contour: Solid, its lines covering the cloth, or
/// Open, the cloth showing between them, with what the one it has is
/// in a line under them. Neither is lit of contours picked together
/// that are some of each. Gives whether it's to be open, when one of
/// the two is chosen.
fn coverage_row(ui: &mut Ui, open: Option<bool>) -> Option<bool> {
    let said = words();
    let now = open.map_or(usize::MAX, usize::from);
    let chosen = pick_row(ui, said.coverage, &said.coverage_choices, now);
    if let Some(open) = open {
        note(ui, said.coverage_notes[usize::from(open)]);
        ui.add_space(8.0);
    }
    chosen.map(|chosen| chosen == 1)
}

/// A part of a kind's settings that has many: a line across the panel,
/// and what the part is under it, small and quiet.
fn part(ui: &mut Ui, title: &str) {
    let colors = theme::palette(ui.ctx());
    ui.add_space(8.0);
    rule(ui);
    ui.add_space(8.0);
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
    widgets::words_at(
        ui,
        line.left_center(),
        Align2::LEFT_CENTER,
        title,
        theme::font(11.5, SEMIBOLD),
        colors.text_secondary,
    );
    ui.add_space(4.0);
}

/// What's set of a flow of strokes: its pattern, a preset and its seed;
/// then, each under its name, how the strokes are drawn, how they're
/// cut into stitches, and what the thread does between them.
/// A flow's rows: only those that say something of its pattern and of
/// what gives its strokes their way. True, when the button that sets
/// its direction on the cloth (its guide lines, or its point) is
/// pressed.
fn flow_rows(ui: &mut Ui, form: &mut Form<'_>, flow: &FlowStitch, guiding: bool) -> bool {
    let said = words();
    let mut edit = false;
    // The pattern: another comes with its own strokes.
    let patterns = FlowPattern::ALL.map(|pattern| said.flow_pattern(pattern));
    let now = (FlowPattern::ALL.iter())
        .position(|pattern| *pattern == flow.pattern)
        .unwrap_or(0);
    if let Some(chosen) = pick_row(ui, said.pattern_row, &patterns, now) {
        let pattern = FlowPattern::ALL[chosen];
        change!(form, Flow, |flow| *flow = flow.with_pattern(pattern));
    }
    // A preset: the one it's set as still, or that it's its own.
    let room = titled(ui, said.preset);
    let mut inside = beside(ui, said.preset, room, true);
    let set = flow.preset();
    let called = set.map_or(said.custom_pattern, |preset| said.flow_preset(preset));
    let opener = widgets::choice_box(&mut inside, said.preset, called, room.width());
    let mut asked = None;
    egui::Popup::menu(&opener)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(4.0)
        .show(|ui| {
            for preset in FlowPreset::ALL {
                let name = said.flow_preset(preset);
                if ui.add(egui::Button::new(name).selected(set == Some(preset))).clicked() {
                    asked = Some(preset);
                }
            }
        });
    if let Some(preset) = asked.filter(|preset| set != Some(*preset)) {
        change!(form, Flow, |flow| *flow = preset.applied(flow));
    }
    // (Another number, other strokes of the same pattern.)
    // (As its pattern comes, for what each slider comes set to.)
    let comes = FlowStitch {
        pattern: flow.pattern,
        ..FlowStitch::default()
    };
    let seed = f64::from(flow.seed.clamp(FLOW_SEEDS.0, FLOW_SEEDS.1));
    let seeds = f64::from(FLOW_SEEDS.0)..=f64::from(FLOW_SEEDS.1);
    if let Some(seed) = slider_row(
        ui,
        said.seed,
        seed,
        f64::from(comes.seed),
        seeds,
        1.0,
        &format!("{seed:.0}"),
    ) {
        adjust!(form, Flow, |flow| flow.seed = seed.round() as u32);
    }
    if widgets::capsule(ui, said.regenerate, false, true).clicked() {
        // (The next of them, and round to the first.)
        change!(form, Flow, |flow| flow.seed = if flow.seed >= FLOW_SEEDS.1 {
            FLOW_SEEDS.0
        } else {
            flow.seed.max(FLOW_SEEDS.0) + 1
        });
    }

    // What gives the strokes their way. (Curls go round where they
    // stand: nothing does.)
    let curls = flow.pattern == FlowPattern::Curly;
    let (guided, pointed) = (flow.takes_guides(), flow.has_centre());
    let drawn = guided && !flow.guides.is_empty();
    let outlined = flow.direction_sewn() == FlowDirection::Boundary;
    if !curls {
        part(ui, said.direction);
        if flow.pattern.directed() {
            let ways = said.flow_directions();
            let names = ways.map(|(_, name)| name);
            let now = (ways.iter()).position(|(way, _)| *way == flow.direction).unwrap_or(0);
            if let Some(chosen) = pick_row(ui, said.pattern_mode, &names, now) {
                let way = ways[chosen].0;
                change!(form, Flow, |flow| flow.direction = way);
            }
        }
        if guided && !drawn {
            let stem = flow.pattern == FlowPattern::Feather;
            note(ui, if stem { said.no_stem_note } else { said.no_guides_note });
            ui.add_space(6.0);
        }
        let (mut reverse, mut clear, mut middle) = (false, false, false);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            if guided {
                edit |= widgets::capsule(ui, said.edit_guides, guiding, true).clicked();
            }
            if pointed {
                edit |= widgets::capsule(ui, said.move_centre, guiding, true).clicked();
                middle = widgets::capsule(ui, said.reset_centre, false, flow.centre.is_some()).clicked();
            } else {
                reverse = widgets::capsule(ui, said.reverse_direction, false, true).clicked();
            }
            if guided {
                clear = widgets::capsule(ui, said.clear_guides, false, drawn).clicked();
            }
        });
        ui.add_space(8.0);
        if reverse {
            // (Its lines turned round; or, with none, the way itself.)
            change!(form, Flow, |flow| {
                let half = |angle: f64| (angle + 180.0).rem_euclid(360.0);
                if !(flow.takes_guides() && flow.reverse_guides(None)) {
                    if flow.direction_sewn() == FlowDirection::Boundary {
                        // (From half a turn back to half a turn on.)
                        let turn = half(flow.turn);
                        flow.turn = if turn > 180.0 { turn - 360.0 } else { turn };
                    } else {
                        flow.angle = half(flow.angle);
                    }
                }
            });
        }
        if clear {
            change!(form, Flow, |flow| flow.guides.clear());
        }
        if middle {
            change!(form, Flow, |flow| flow.centre = None);
        }
        if pointed && let Some(inward) = toggle_row(ui, said.inward, "", flow.inward) {
            change!(form, Flow, |flow| flow.inward = inward);
        }
        // (The angle, where nothing else says the way.)
        if !pointed && !outlined && !drawn {
            let angle = flow.angle;
            if let Some(angle) = slider_row(ui, said.angle, angle, comes.angle, 0.0..=360.0, 1.0, &degrees(angle)) {
                adjust!(form, Flow, |flow| flow.angle = angle);
            }
        }
        // (How far strokes are turned from the way a point or the
        // outline gives.)
        if pointed || outlined {
            let turn = flow.turn.clamp(-180.0, 180.0);
            if let Some(turn) = slider_row(
                ui,
                said.angular_offset,
                turn,
                comes.turn,
                -180.0..=180.0,
                1.0,
                &degrees(turn),
            ) {
                adjust!(form, Flow, |flow| flow.turn = turn);
            }
        }
    }

    part(ui, said.geometry);
    let stroke = flow.stroke_sewn();
    let long = if curls { said.curl_size } else { said.stroke_length };
    if let Some(stroke) = form.length(
        ui,
        long,
        stroke,
        comes.stroke_sewn(),
        FLOW_STROKES.0..=FLOW_STROKES.1,
        0.5,
    ) {
        adjust!(form, Flow, |flow| flow.stroke = Some(stroke));
    }
    let varies = flow.stroke_variation_sewn();
    if let Some(varies) = slider_row(
        ui,
        said.length_variation,
        varies,
        comes.stroke_variation_sewn(),
        0.0..=100.0,
        1.0,
        &percent(varies),
    ) {
        adjust!(form, Flow, |flow| flow.stroke_variation = Some(varies));
    }
    // A pattern's own.
    if curls {
        let turns = flow.turns_sewn().clamp(FLOW_TURNS.0, FLOW_TURNS.1);
        if let Some(turns) = slider_row(
            ui,
            said.turns,
            turns,
            comes.turns_sewn(),
            FLOW_TURNS.0..=FLOW_TURNS.1,
            0.25,
            &format!("{turns:.2}"),
        ) {
            adjust!(form, Flow, |flow| flow.turns = Some(turns));
        }
    }
    if flow.pattern == FlowPattern::Feather {
        let branch = flow.branch_sewn().clamp(FLOW_BRANCHES.0, FLOW_BRANCHES.1);
        if let Some(branch) = slider_row(
            ui,
            said.branch_angle,
            branch,
            comes.branch_sewn(),
            FLOW_BRANCHES.0..=FLOW_BRANCHES.1,
            1.0,
            &degrees(branch),
        ) {
            adjust!(form, Flow, |flow| flow.branch = Some(branch));
        }
        if let Some(alike) = toggle_row(ui, said.symmetric, "", !flow.staggered) {
            change!(form, Flow, |flow| flow.staggered = !alike);
        }
    }
    let spacing = flow.spacing_sewn();
    if let Some(spacing) = form.length(
        ui,
        said.spacing,
        spacing,
        comes.spacing_sewn(),
        FLOW_SPACINGS.0..=FLOW_SPACINGS.1,
        0.1,
    ) {
        adjust!(form, Flow, |flow| flow.spacing = Some(spacing));
    }
    let varies = flow.spacing_variation_sewn();
    if let Some(varies) = slider_row(
        ui,
        said.spacing_variation,
        varies,
        comes.spacing_variation_sewn(),
        0.0..=100.0,
        1.0,
        &percent(varies),
    ) {
        adjust!(form, Flow, |flow| flow.spacing_variation = Some(varies));
    }
    if !curls {
        let varies = flow.angle_variation_sewn();
        if let Some(varies) = slider_row(
            ui,
            said.angle_variation,
            varies,
            comes.angle_variation_sewn(),
            0.0..=180.0,
            1.0,
            &degrees(varies),
        ) {
            adjust!(form, Flow, |flow| flow.angle_variation = Some(varies));
        }
    }
    let curvature = flow.curvature_sewn();
    if let Some(curvature) = slider_row(
        ui,
        said.curvature,
        curvature,
        comes.curvature_sewn(),
        0.0..=100.0,
        1.0,
        &percent(curvature),
    ) {
        adjust!(form, Flow, |flow| flow.curvature = Some(curvature));
    }
    let varies = flow.curvature_variation_sewn();
    if let Some(varies) = slider_row(
        ui,
        said.curvature_variation,
        varies,
        comes.curvature_variation_sewn(),
        0.0..=100.0,
        1.0,
        &percent(varies),
    ) {
        adjust!(form, Flow, |flow| flow.curvature_variation = Some(varies));
    }
    let jitter = flow.jitter_sewn();
    if let Some(jitter) = slider_row(
        ui,
        said.position_jitter,
        jitter,
        comes.jitter_sewn(),
        0.0..=100.0,
        1.0,
        &percent(jitter),
    ) {
        adjust!(form, Flow, |flow| flow.jitter = Some(jitter));
    }
    let padding = flow.padding_sewn();
    if let Some(padding) = form.length(
        ui,
        said.edge_padding,
        padding,
        comes.padding_sewn(),
        0.0..=FLOW_PADDING,
        0.1,
    ) {
        adjust!(form, Flow, |flow| flow.padding = Some(padding));
    }
    if let Some(overlap) = toggle_row(ui, said.allow_overlap, "", flow.overlap) {
        change!(form, Flow, |flow| flow.overlap = overlap);
    }

    part(ui, said.stitch_part);
    let length = flow.length_sewn();
    if let Some(length) = form.length(
        ui,
        said.stitch_length,
        length,
        comes.length_sewn(),
        FLOW_LENGTHS.0..=FLOW_LENGTHS.1,
        0.1,
    ) {
        adjust!(form, Flow, |flow| flow.length = Some(length));
    }
    let shortest = flow.shortest_sewn();
    if let Some(shortest) = form.length(
        ui,
        said.min_stitch_length,
        shortest,
        comes.shortest_sewn(),
        FLOW_SHORTEST.0..=FLOW_SHORTEST.1,
        0.1,
    ) {
        adjust!(form, Flow, |flow| flow.shortest = Some(shortest));
    }
    // (As a running stitch's: once along, there and back, three times.)
    let passes = [said.single, said.double, said.triple];
    let now = (flow.passes.clamp(1, 3) - 1) as usize;
    if let Some(passes) = pick_row(ui, said.run_style, &passes, now) {
        change!(form, Flow, |flow| flow.passes = passes as u32 + 1);
    }

    part(ui, said.connections);
    let joins = said.flow_joins();
    let names = joins.map(|(_, name, _)| name);
    let now = (joins.iter())
        .position(|(join, ..)| *join == flow.connection)
        .unwrap_or(0);
    if let Some(chosen) = pick_row(ui, said.connection, &names, now) {
        let join = joins[chosen].0;
        change!(form, Flow, |flow| flow.connection = join);
    }
    note(ui, joins[now].2);
    ui.add_space(8.0);
    // (Cut after every stroke, no way is jumped.)
    if flow.connection != FlowJoin::Trim {
        let jump = flow.jump_sewn();
        if let Some(jump) = form.length(
            ui,
            said.max_jump,
            jump,
            comes.jump_sewn(),
            FLOW_JUMPS.0..=FLOW_JUMPS.1,
            0.5,
        ) {
            adjust!(form, Flow, |flow| flow.jump = Some(jump));
        }
    }
    edit
}

/// The kinds with a few numbers and a choice or two to set: a running
/// stitch, a border, a contour (solid, or open: the engine's ripple),
/// a blanket stitch, an appliqué, a meander, cross stitch, a tartan
/// and couching.
fn plain_rows(ui: &mut Ui, form: &mut Form<'_>, stitch: &Stitch, cloth: &FabricPreset) {
    let said = words();
    let ways = [said.rings, said.spiral];
    match stitch {
        Stitch::Run(run) => {
            let length = run.length.unwrap_or(cloth.run_length);
            if let Some(length) = form.length(ui, said.length, length, cloth.run_length, 1.0..=5.0, 0.1) {
                adjust!(form, Run, |run| run.length = Some(length));
            }
            // (As a border's: once along, there and back, or three times.)
            let passes = [said.single, said.double, said.triple];
            let now = (run.passes.clamp(1, 3) - 1) as usize;
            if let Some(passes) = pick_row(ui, said.passes, &passes, now) {
                change!(form, Run, |run| run.passes = passes as u32 + 1);
            }
        }
        Stitch::Border(border) => {
            let length = border.length.unwrap_or(defaults::BORDER_LENGTH);
            if let Some(length) = form.length(ui, said.length, length, defaults::BORDER_LENGTH, 1.0..=5.0, 0.1) {
                adjust!(form, Border, |border| border.length = Some(length));
            }
            let passes = [said.single, said.double, said.triple];
            let now = (border.passes.clamp(1, 3) - 1) as usize;
            if let Some(passes) = pick_row(ui, said.passes, &passes, now) {
                change!(form, Border, |border| border.passes = passes as u32 + 1);
            }
            note(ui, said.border_note);
        }
        Stitch::Contour(contour) => {
            if let Some(spiral) = pick_row(ui, said.style, &ways, usize::from(contour.spiral)) {
                change!(form, Contour, |contour| contour.spiral = spiral == 1);
            }
            let spacing = contour.spacing.unwrap_or(defaults::CONTOUR_SPACING);
            if let Some(spacing) = form.length(ui, said.spacing, spacing, defaults::CONTOUR_SPACING, 0.25..=1.5, 0.05) {
                adjust!(form, Contour, |contour| contour.spacing = Some(spacing));
            }
            let length = contour.length.unwrap_or(cloth.run_length);
            if let Some(length) = form.length(ui, said.length, length, cloth.run_length, 1.0..=5.0, 0.1) {
                adjust!(form, Contour, |contour| contour.length = Some(length));
            }
        }
        Stitch::Blanket(blanket) => {
            let spacing = blanket.spacing.unwrap_or(defaults::BLANKET_SPACING);
            if let Some(spacing) = form.length(ui, said.spacing, spacing, defaults::BLANKET_SPACING, 1.0..=6.0, 0.1) {
                adjust!(form, Blanket, |blanket| blanket.spacing = Some(spacing));
            }
            let prong = blanket.width.unwrap_or(defaults::BLANKET_WIDTH);
            if let Some(prong) = form.length(ui, said.prong, prong, defaults::BLANKET_WIDTH, 0.8..=6.0, 0.1) {
                adjust!(form, Blanket, |blanket| blanket.width = Some(prong));
            }
        }
        Stitch::Couching(couching) => {
            // As they're sewn: what's kept from elsewhere outside what
            // the foot takes is shown within it, and stays as it's kept
            // until it's set here.
            let (closest, furthest) = CouchingStitch::SPACINGS;
            let spacing = couching.spacing_sewn();
            let named = (said.spacing, said.couching.spacing_hint);
            let comes = CouchingStitch::default();
            let spacing = (spacing, Some(comes.spacing_sewn()));
            if let Some(spacing) = form.length_hinted(ui, named, spacing, closest..=furthest, 0.1) {
                adjust!(form, Couching, |couching| couching.spacing = Some(spacing));
            }
            let (narrowest, widest) = CouchingStitch::WIDTHS;
            let width = couching.width_sewn();
            let named = (said.width, said.couching.width_hint);
            let width = (width, Some(comes.width_sewn()));
            if let Some(width) = form.length_hinted(ui, named, width, narrowest..=widest, 0.1) {
                adjust!(form, Couching, |couching| couching.width = Some(width));
            }
            note(ui, said.couching.hint);
        }
        Stitch::Applique(applique) => {
            let cover = applique.width.unwrap_or(defaults::APPLIQUE_WIDTH);
            if let Some(cover) = form.length(ui, said.cover, cover, defaults::APPLIQUE_WIDTH, 1.5..=6.0, 0.1) {
                adjust!(form, Applique, |applique| applique.width = Some(cover));
            }
            // Where the cover sits on the edge: as far in or out as
            // one this wide can go (a cover that can't be moved has no
            // such row).
            let (least, most) = AppliqueStitch::position_range(applique.cover());
            if most > least {
                let position = applique.position_sewn();
                let shown = percent(position);
                let unsaid = AppliqueStitch {
                    position: None,
                    ..applique.clone()
                };
                if let Some(position) = slider_row(
                    ui,
                    said.position,
                    position,
                    unsaid.position_sewn(),
                    least..=most,
                    1.0,
                    &shown,
                ) {
                    adjust!(form, Applique, |applique| applique.position = Some(position));
                }
                note(ui, said.applique_position_note);
                ui.add_space(8.0);
            }
            let spacing = applique.spacing.unwrap_or(cloth.satin_spacing);
            if let Some(spacing) = form.length(ui, said.density, spacing, cloth.satin_spacing, 0.2..=1.0, 0.01) {
                adjust!(form, Applique, |applique| applique.spacing = Some(spacing));
            }
            let under = applique.underlay.unwrap_or(true);
            if let Some(under) = toggle_row(ui, said.underlay, said.under_the_cover, under) {
                change!(form, Applique, |applique| applique.underlay = Some(under));
            }
        }
        Stitch::Meander(meander) => {
            // Its pattern, chosen from the gallery: with the scale, the
            // spacing, the smoothness and the randomness that one comes
            // with.
            let room = titled(ui, said.pattern_row);
            let mut inside = beside(ui, said.pattern_row, room, true);
            let called = said.meander_pattern(meander.pattern);
            let opener = widgets::choice_box(&mut inside, said.pattern_row, called, room.width());
            if let Some(pattern) = patterns::meander_gallery(&opener, meander.pattern)
                && pattern != meander.pattern
            {
                change!(form, Meander, |meander| *meander = meander.with_pattern(pattern));
            }
            let comes = broidy_engine::model::MeanderStitch::default().with_pattern(meander.pattern);
            let scale = meander.scale_sewn();
            if let Some(scale) = form.length(
                ui,
                said.scale,
                scale,
                comes.scale_sewn(),
                MEANDER_SCALES.0..=MEANDER_SCALES.1,
                0.5,
            ) {
                adjust!(form, Meander, |meander| meander.scale = Some(scale));
            }
            let spacing = meander.spacing_sewn();
            if let Some(spacing) = form.length(ui, said.spacing, spacing, comes.spacing_sewn(), 1.0..=8.0, 0.1) {
                adjust!(form, Meander, |meander| meander.spacing = Some(spacing));
            }
            let length = meander.length.unwrap_or(cloth.run_length);
            if let Some(length) = form.length(ui, said.stitch_length, length, cloth.run_length, 1.0..=5.0, 0.1) {
                adjust!(form, Meander, |meander| meander.length = Some(length));
            }
            let smoothness = meander.smoothness_sewn();
            let shown = percent(smoothness);
            if let Some(smoothness) = slider_row(
                ui,
                said.smoothness,
                smoothness,
                comes.smoothness_sewn(),
                0.0..=100.0,
                1.0,
                &shown,
            ) {
                adjust!(form, Meander, |meander| meander.smoothness = Some(smoothness));
            }
            let randomness = meander.randomness_sewn();
            let shown = percent(randomness);
            if let Some(randomness) = slider_row(
                ui,
                said.randomness,
                randomness,
                comes.randomness_sewn(),
                0.0..=100.0,
                1.0,
                &shown,
            ) {
                adjust!(form, Meander, |meander| meander.randomness = Some(randomness));
            }
            let rotation = meander.rotation;
            if let Some(rotation) = slider_row(
                ui,
                said.rotation,
                rotation,
                comes.rotation,
                0.0..=360.0,
                1.0,
                &degrees(rotation),
            ) {
                adjust!(form, Meander, |meander| meander.rotation = rotation);
            }
            // (Another number, another line of the same pattern.)
            let seed = f64::from(meander.seed.min(MEANDER_SEEDS));
            let shown = format!("{seed:.0}");
            if let Some(seed) = slider_row(
                ui,
                said.seed,
                seed,
                comes.seed as f64,
                0.0..=f64::from(MEANDER_SEEDS),
                1.0,
                &shown,
            ) {
                adjust!(form, Meander, |meander| meander.seed = seed.round() as u32);
            }
            if let Some(crossings) = toggle_row(ui, said.allow_crossings, "", meander.crossings_sewn()) {
                change!(form, Meander, |meander| meander.crossings = Some(crossings));
            }
            let padding = meander.padding_sewn();
            if let Some(padding) = form.length(
                ui,
                said.edge_padding,
                padding,
                comes.padding_sewn(),
                0.0..=MEANDER_PADDING,
                0.1,
            ) {
                adjust!(form, Meander, |meander| meander.padding = Some(padding));
            }
        }
        Stitch::Ripple(ripple) => {
            if let Some(spiral) = pick_row(ui, said.style, &ways, usize::from(ripple.spiral)) {
                change!(form, Ripple, |ripple| ripple.spiral = spiral == 1);
            }
            let spacing = ripple.spacing.unwrap_or(defaults::RIPPLE_SPACING);
            // (A ripple comes with its lines as far apart as said, not unsaid.)
            let comes = broidy_engine::model::RippleStitch::USUAL_SPACING;
            if let Some(spacing) = form.length(ui, said.spacing, spacing, comes, 0.5..=6.0, 0.1) {
                adjust!(form, Ripple, |ripple| ripple.spacing = Some(spacing));
            }
            let length = ripple.length.unwrap_or(cloth.run_length);
            if let Some(length) = form.length(ui, said.length, length, cloth.run_length, 1.0..=5.0, 0.1) {
                adjust!(form, Ripple, |ripple| ripple.length = Some(length));
            }
        }
        Stitch::Cross(cross) => {
            let cell = cross.cell.unwrap_or(defaults::CROSS_CELL);
            if let Some(cell) = form.length(ui, said.cell, cell, defaults::CROSS_CELL, 1.0..=8.0, 0.1) {
                adjust!(form, Cross, |cross| cross.cell = Some(cell));
            }
        }
        Stitch::Tartan(tartan) => {
            let shown = degrees(tartan.angle);
            if let Some(angle) = slider_row(
                ui,
                said.angle,
                tartan.angle,
                TartanStitch::default().angle,
                -90.0..=90.0,
                1.0,
                &shown,
            ) {
                adjust!(form, Tartan, |tartan| tartan.angle = angle);
            }
            let spacing = tartan.spacing.unwrap_or(cloth.fill_spacing);
            if let Some(spacing) = form.length(ui, said.spacing, spacing, cloth.fill_spacing, 0.2..=0.8, 0.01) {
                adjust!(form, Tartan, |tartan| tartan.spacing = Some(spacing));
            }
        }
        _ => {}
    }
}
