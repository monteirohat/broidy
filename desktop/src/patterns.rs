//! The patterns of a pattern fill, to choose from: the gallery, a
//! popup under the Stitch panel's Pattern row with every one of the
//! engine's patterns in its folder, each a small picture with its name
//! under it. One pressed is what's picked's pattern at once, and the
//! gallery stays open until somewhere else is pressed: so one after
//! another can be tried, each seen on the cloth as it is.
//!
//! The design's own patterns (made in the window a pattern's points
//! are moved in: see [`crate::pattern_editor`]) come first, in their
//! folders.

use crate::theme::{self, MEDIUM, SEMIBOLD};
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::{Area, Point, pt};
use broidy_engine::model::{Design, FillTexture, MeanderPattern, MeanderStitch, OwnPattern, SashikoPattern};
use broidy_engine::patterns::{self, Folder, PATTERNS, Pattern};
use broidy_engine::stitch::meander;
use eframe::egui::{
    self, CornerRadius, Pos2, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use std::sync::OnceLock;

/// How many patterns to a row of the gallery, how large each one's
/// tile is, the picture in it, and how far apart the tiles are.
const ACROSS: usize = 4;
const TILE: Vec2 = vec2(78.0, 64.0);
const PICTURE: f32 = 38.0;
const BETWEEN: f32 = 6.0;
/// How tall the gallery is at most: past that, it's scrolled.
const TALL: f32 = 380.0;
/// The box a pattern's picture is of, mm: a few copies of it across.
const PICTURED: (f64, f64) = (24.0, 13.0);

/// What a pattern of sashiko is called: its own name, in any language.
pub(crate) fn sashiko_name(pattern: SashikoPattern) -> &'static str {
    match pattern {
        SashikoPattern::Asanoha => "Asanoha",
        SashikoPattern::Uroko => "Uroko",
        SashikoPattern::Kikko => "Kikko",
        SashikoPattern::Igeta => "Igeta",
        SashikoPattern::Sayagata => "Sayagata",
        SashikoPattern::Seigaiha => "Seigaiha",
        SashikoPattern::Amime => "Amime",
        SashikoPattern::Shippo => "Shippo",
        SashikoPattern::Yabane => "Yabane",
        SashikoPattern::Tatewaku => "Tatewaku",
    }
}

/// What a pattern is called.
pub(crate) fn name(pattern: &Pattern) -> &'static str {
    match pattern.sashiko() {
        Some(sashiko) => sashiko_name(sashiko),
        None => words().pattern_name(pattern.name),
    }
}

/// What the pattern something is sewn with is called: its own name
/// (one of the design's own is called what it was named), or that it's
/// one drawn by hand.
pub(crate) fn name_of(texture: &FillTexture) -> String {
    match (texture.pattern(), texture) {
        (Some(pattern), _) => name(pattern).to_string(),
        (None, FillTexture::Motif(set)) => (set.named.clone()).unwrap_or_else(|| words().custom_pattern.to_string()),
        (None, FillTexture::Sashiko(_)) => words().custom_pattern.to_string(),
    }
}

/// What a folder of the design's own patterns is called: its name, or,
/// of those in no folder, that they're one's own.
pub(crate) fn own_folder(folder: &str) -> &str {
    if folder.is_empty() { words().my_patterns } else { folder }
}

/// The person's own patterns, as the gallery has them: the design's
/// first, then those kept for every design that it hasn't one called
/// as (its own is the one it's sewn with).
pub(crate) fn own<'a>(design: &'a Design, library: &'a [OwnPattern]) -> Vec<&'a OwnPattern> {
    let kept = (library.iter()).filter(|pattern| design.own_pattern(&pattern.name).is_none());
    design.patterns.iter().chain(kept).collect()
}

/// The folders they're in, a folder after another as they were first
/// kept: the one with no name is of those in no folder.
pub(crate) fn own_folders<'a>(own: &[&'a OwnPattern]) -> Vec<&'a str> {
    let mut folders: Vec<&str> = Vec::new();
    for pattern in own {
        if !folders.contains(&pattern.folder.as_str()) {
            folders.push(&pattern.folder);
        }
    }
    folders
}

/// A pattern pressed in the gallery: one of the engine's, or one of the
/// design's own, by its name.
pub(crate) enum Chosen {
    Engine(&'static Pattern),
    Own(String),
}

/// How wide a pattern of one's own is drawn in its picture, mm, however
/// large it's kept: about as the engine's are.
const OWN_PICTURED: f64 = 7.0;

/// One of the design's own patterns drawn over a small box, for its
/// picture.
fn own_picture(pattern: &OwnPattern) -> Vec<Vec<Point>> {
    let set = pattern.motif();
    let tile = set.tile_laid();
    let one = tile.0.max(tile.1);
    let scale = if one > 1e-6 { OWN_PICTURED / one } else { 1.0 };
    FillTexture::Motif(set).drawn_over(PICTURED.0, PICTURED.1, scale)
}

/// Each pattern drawn over a small box, for its picture: in the order
/// the engine has them. (They don't change: drawn once.)
fn pictures() -> &'static [Vec<Vec<Point>>] {
    static DRAWN: OnceLock<Vec<Vec<Vec<Point>>>> = OnceLock::new();
    DRAWN.get_or_init(|| {
        (PATTERNS.iter())
            .map(|pattern| pattern.drawn_over(PICTURED.0, PICTURED.1, 1.0))
            .collect()
    })
}

/// The gallery, under what opens it, while it's open: gives the
/// pattern pressed. `now` is the pattern what's picked is sewn with,
/// and `design` the design, for the patterns of its own.
pub(crate) fn gallery(opener: &Response, design: &Design, library: &[OwnPattern], now: &FillTexture) -> Option<Chosen> {
    let chosen = now.pattern();
    let named_own = match now {
        FillTexture::Motif(set) if chosen.is_none() => set.named.as_deref(),
        _ => None,
    };
    let mut pressed = None;
    egui::Popup::menu(opener)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(4.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let wide = ACROSS as f32 * TILE.x + (ACROSS - 1) as f32 * BETWEEN;
            ui.set_width(wide + 12.0);
            egui::ScrollArea::vertical().max_height(TALL).show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                ui.set_width(wide);
                // The design's own, a folder after another as they
                // were first kept.
                let own = own(design, library);
                for folder in own_folders(&own) {
                    heading(ui, own_folder(folder));
                    let inside: Vec<&OwnPattern> = (own.iter().copied())
                        .filter(|pattern| pattern.folder == folder)
                        .collect();
                    for row in inside.chunks(ACROSS) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = BETWEEN;
                            for pattern in row {
                                let lit = named_own == Some(pattern.name.as_str());
                                if tile(ui, &pattern.name, &own_picture(pattern), lit).clicked() {
                                    pressed = Some(Chosen::Own(pattern.name.clone()));
                                }
                            }
                        });
                        ui.add_space(BETWEEN);
                    }
                }
                for folder in Folder::ALL {
                    heading(ui, words().pattern_folder(folder));
                    let inside: Vec<&'static Pattern> = patterns::in_folder(folder).collect();
                    for row in inside.chunks(ACROSS) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = BETWEEN;
                            for pattern in row {
                                let lit = chosen.is_some_and(|chosen| chosen.name == pattern.name);
                                let at = PATTERNS.iter().position(|other| other.name == pattern.name);
                                let lines = at.and_then(|at| pictures().get(at)).map_or(&[][..], Vec::as_slice);
                                if tile(ui, name(pattern), lines, lit).clicked() {
                                    pressed = Some(Chosen::Engine(pattern));
                                }
                            }
                        });
                        ui.add_space(BETWEEN);
                    }
                }
            });
        });
    pressed
}

/// A meander's pattern drawn: its lines, and the box they're over, mm.
type MeanderPicture = (Vec<Vec<Point>>, (f64, f64));

/// A meander's patterns drawn, each over a box that shows a few of its
/// forms: the lines, and the box they're over. (They don't change:
/// drawn once.)
fn meander_pictures() -> &'static [MeanderPicture] {
    static DRAWN: OnceLock<Vec<MeanderPicture>> = OnceLock::new();
    DRAWN.get_or_init(|| {
        let shape = f64::from((TILE.x - 12.0) / PICTURE);
        (MeanderPattern::ALL.iter())
            .map(|&pattern| {
                let stitch = MeanderStitch {
                    pattern,
                    padding: Some(0.0),
                    ..MeanderStitch::default()
                };
                let params = stitch.params(2.0);
                // As tall as shows a few passes of a line, or two rows
                // of figures.
                // (The small one over as much as the classic one, to be
                // seen smaller.)
                let tall = match pattern {
                    MeanderPattern::Wave => 9.0 * params.spacing,
                    pattern if pattern.has_figures() => {
                        let through = matches!(pattern, MeanderPattern::Pebble | MeanderPattern::Spiral);
                        let room = params.scale * if through { 1.0 } else { 1.25 } + params.spacing;
                        2.3 * room
                    }
                    _ => 5.0 * MeanderPattern::Classic.usual().spacing,
                };
                let of = (tall * shape, tall);
                let area = Area::rect(broidy_engine::geom::Rect::new(Point::ZERO, pt(of.0, of.1)));
                (meander::drawn(&area, &params), of)
            })
            .collect()
    })
}

/// The gallery of a meander's patterns, under what opens it, while
/// it's open: gives the pattern pressed. `now` is the pattern what's
/// picked is sewn in. It stays open until somewhere else is pressed,
/// so one after another can be tried.
pub(crate) fn meander_gallery(opener: &Response, now: MeanderPattern) -> Option<MeanderPattern> {
    let mut pressed = None;
    egui::Popup::menu(opener)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(4.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let wide = ACROSS as f32 * TILE.x + (ACROSS - 1) as f32 * BETWEEN;
            ui.set_width(wide);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            for (row, patterns) in MeanderPattern::ALL.chunks(ACROSS).enumerate() {
                if row > 0 {
                    ui.add_space(BETWEEN);
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = BETWEEN;
                    for (place, &pattern) in patterns.iter().enumerate() {
                        let (lines, of) = &meander_pictures()[row * ACROSS + place];
                        if tile_of(ui, words().meander_pattern(pattern), lines, *of, pattern == now).clicked() {
                            pressed = Some(pattern);
                        }
                    }
                });
            }
        });
    pressed
}

/// What a folder of the gallery is called: small, in capitals.
fn heading(ui: &mut Ui, title: &str) {
    let colors = theme::palette(ui.ctx());
    ui.add_space(6.0);
    let title = egui::RichText::new(crate::words::capitals(title))
        .font(theme::font(11.0, SEMIBOLD))
        .color(colors.text_secondary);
    ui.add(egui::Label::new(title).selectable(false));
    ui.add_space(6.0);
}

/// A pattern, to choose: its picture and its name. On the accent's
/// wash, with a line round it, while it's the one chosen.
fn tile(ui: &mut Ui, called: &str, lines: &[Vec<Point>], chosen: bool) -> Response {
    tile_of(ui, called, lines, PICTURED, chosen)
}

/// The same, its picture's lines drawn over a box `of` mm.
fn tile_of(ui: &mut Ui, called: &str, lines: &[Vec<Point>], of: (f64, f64), chosen: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(TILE, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, called));
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(10);
        let fill = match (chosen, response.hovered()) {
            (true, _) => colors.accent_wash(),
            (false, true) => colors.pressed_fill(),
            (false, false) => colors.quiet_fill(),
        };
        ui.painter().rect_filled(rect, corners, fill);
        if chosen {
            let edge = Stroke::new(1.5, colors.accent);
            ui.painter().rect_stroke(rect, corners, edge, StrokeKind::Inside);
        }
        if response.has_focus() {
            let ring = Stroke::new(2.0, colors.accent);
            ui.painter().rect_stroke(rect, corners, ring, StrokeKind::Outside);
        }
        let ink = if chosen { colors.accent } else { colors.text };
        let room = Rect::from_min_size(rect.min + vec2(6.0, 6.0), vec2(TILE.x - 12.0, PICTURE));
        drawn(ui, room, lines, of, Stroke::new(1.0, ink));
        let words = widgets::fitted(ui, called, theme::font(10.5, MEDIUM), ink, TILE.x - 8.0);
        let at = pos2(
            rect.center().x - words.size().x / 2.0,
            rect.bottom() - 6.0 - words.size().y,
        );
        ui.painter().galley(at, words, ink);
    }
    response
}

/// Lines drawn over a box `of` mm, as large as fills `room`: what's
/// past the room isn't shown.
pub(crate) fn drawn(ui: &Ui, room: Rect, lines: &[Vec<Point>], of: (f64, f64), stroke: Stroke) {
    let scale = (room.width() / of.0 as f32).max(room.height() / of.1 as f32);
    let from = room.center() - vec2(of.0 as f32, of.1 as f32) * scale / 2.0;
    let painter = ui.painter_at(room);
    for line in lines.iter().filter(|line| line.len() >= 2) {
        let points: Vec<Pos2> = (line.iter())
            .map(|at| from + vec2(at.x as f32, at.y as f32) * scale)
            .collect();
        painter.add(Shape::line(points, stroke));
    }
}
