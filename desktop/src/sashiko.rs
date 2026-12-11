//! The sashiko's chooser: the fills picked about to be sewn as a
//! sashiko. Which of the patterns, the kind of running stitch it's
//! sewn in, how large it is, how long its stitches are and how far
//! it's turned; and how many stitches that takes. Applied, the fills
//! are sewn that way; one that's a sashiko already is set otherwise.

use crate::document::Document;
use crate::stitch::{note, slider_row};
use crate::theme::{self, BOLD, MEDIUM, SEMIBOLD};
use crate::unit::Unit;
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::Point;
use broidy_engine::model::{ObjectId, SashikoPattern, SashikoRun, SashikoStitch, Stitch, defaults};
use broidy_engine::plan;
use broidy_engine::stitch::sashiko::drawn_over;
use eframe::egui::{
    self, Align, CornerRadius, Key, Layout, Modifiers, Painter, Pos2, Rect, Response, Role, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// How wide the chooser is inside, and how many patterns to a row.
const WIDE: f32 = 540.0;
const ACROSS: usize = 5;
/// How tall a pattern's tile is, the picture in it, and how far apart
/// the tiles are.
const TILE: f32 = 92.0;
const PICTURE: f32 = 56.0;
const BETWEEN: f32 = 8.0;
/// The box a pattern's picture is of, mm, and how large it's drawn in
/// it: three or so of it across.
const PICTURED: (f64, f64) = (27.0, 15.0);
const PICTURED_SIZE: f64 = 8.0;
/// How large a pattern can be set, mm, and how long its stitches.
const SIZES: (f64, f64) = (3.0, 20.0);
const LENGTHS: (f64, f64) = (1.0, 5.0);

/// What a pattern is called: its own name, in any language.
pub(crate) fn name(pattern: SashikoPattern) -> &'static str {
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

/// A small picture of a sashiko: one leaf of the hemp leaf, a
/// six-sided star.
pub(crate) fn leaf(painter: &Painter, rect: Rect, stroke: Stroke) {
    let center = rect.center();
    let reach = rect.width().min(rect.height()) * 0.48;
    let out = |turn: f32, far: f32| center + vec2(turn.cos(), turn.sin()) * far;
    let sixth = std::f32::consts::FRAC_PI_3;
    let corner = |k: usize| out(k as f32 * sixth - std::f32::consts::FRAC_PI_2, reach);
    for k in 0..6 {
        // Round it, out from its middle to each corner, and from the
        // middle of each of its six triangles to the two it's between.
        painter.line_segment([corner(k), corner(k + 1)], stroke);
        painter.line_segment([center, corner(k)], stroke);
        let turn = (k as f32 + 0.5) * sixth - std::f32::consts::FRAC_PI_2;
        let middle = out(turn, reach / 3f32.sqrt());
        painter.add(Shape::line(vec![corner(k), middle, corner(k + 1)], stroke));
    }
}

/// What was answered in the chooser.
pub(crate) enum Chosen {
    Cancel,
    Apply(SashikoStitch),
}

/// The chooser, and what it keeps while it's open.
pub(crate) struct Chooser {
    /// The sashiko as it's set so far.
    stitch: SashikoStitch,
    /// What it's to be sewn over.
    targets: Vec<ObjectId>,
    /// Each pattern drawn over a small box, for its picture: in the
    /// order they're offered.
    pictures: Vec<Vec<Vec<Point>>>,
    /// How many stitches a sashiko takes over them, as it was last
    /// counted, and the sashiko that was counted.
    counted: Option<(SashikoStitch, usize)>,
    /// One being counted, off to one side.
    counting: Option<(SashikoStitch, Receiver<usize>)>,
}

impl Chooser {
    /// The chooser for what's picked: set as the first of it that's a
    /// sashiko already, or as one first comes. None, where what's
    /// picked can't be sewn as one.
    pub(crate) fn of(document: &Document) -> Option<Chooser> {
        let targets = document.sashiko_targets()?;
        let pictures = (SashikoPattern::ALL.into_iter())
            .map(|pattern| drawn_over(pattern, PICTURED.0, PICTURED.1, PICTURED_SIZE))
            .collect();
        Some(Chooser {
            stitch: document.sashiko_of(),
            targets,
            pictures,
            counted: None,
            counting: None,
        })
    }

    /// Has the stitches counted again where the sashiko is set
    /// otherwise than the one last counted: off to one side, one count
    /// at a time, where it doesn't hold the window up.
    fn count(&mut self, ctx: &egui::Context, document: &Document) {
        if let Some((of, found)) = &self.counting {
            match found.try_recv() {
                Ok(stitches) => {
                    self.counted = Some((of.clone(), stitches));
                    self.counting = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.counting = None,
            }
        }
        let counted = self.counted.as_ref().is_some_and(|(of, _)| *of == self.stitch);
        if counted || self.counting.is_some() {
            return;
        }
        let (design, targets) = (document.design.clone(), self.targets.clone());
        let stitch = Stitch::Sashiko(self.stitch.clone());
        let (sent, counting) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let sewn = plan::stitches_as(&design, &targets, &stitch);
            let _ = sent.send(sewn.iter().map(|(_, stitches)| *stitches).sum());
            ctx.request_repaint();
        });
        self.counting = Some((self.stitch.clone(), counting));
    }

    /// Shows the chooser over the window, until it's answered.
    pub(crate) fn show(&mut self, ctx: &egui::Context, document: &Document, unit: Unit) -> Option<Chosen> {
        self.count(ctx, document);
        let said = words();
        let colors = theme::palette(ctx);
        // (As counted for the sashiko as it's set: while another count
        // is on its way, the last one stands.)
        let stitches = self.counted.as_ref().map(|(_, stitches)| *stitches);
        let cloth = document.design.fabric.preset();
        let mut answer = None;
        let shown = egui::Modal::new(egui::Id::unique("sashiko"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(theme::TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(WIDE);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let title = egui::RichText::new(said.sashiko)
                    .font(theme::font(16.0, BOLD))
                    .color(colors.text);
                ui.add(egui::Label::new(title).selectable(false));
                ui.add_space(6.0);
                note(ui, said.sashiko_about);

                heading(ui, said.sashiko_pattern);
                let each = ((WIDE - (ACROSS - 1) as f32 * BETWEEN) / ACROSS as f32).floor();
                for (row, patterns) in SashikoPattern::ALL.chunks(ACROSS).enumerate() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = BETWEEN;
                        for (place, pattern) in patterns.iter().enumerate() {
                            let lines = &self.pictures[row * ACROSS + place];
                            let chosen = *pattern == self.stitch.pattern;
                            if tile(ui, *pattern, lines, chosen, vec2(each, TILE)).clicked() {
                                self.stitch.pattern = *pattern;
                            }
                        }
                    });
                    ui.add_space(BETWEEN);
                }

                heading(ui, said.run_row);
                let runs = SashikoRun::ALL.map(|run| said.sashiko_run(run));
                let run = self.stitch.run();
                let mut chosen = SashikoRun::ALL.iter().position(|other| *other == run).unwrap_or(0);
                if widgets::segmented(ui, said.run_row, &runs, &mut chosen, WIDE) {
                    self.stitch.set_run(SashikoRun::ALL[chosen]);
                }
                ui.add_space(12.0);

                let size = self.stitch.size.unwrap_or(defaults::SASHIKO_SIZE);
                let shown = said.setting(size, 1, unit);
                if let Some(size) = slider_row(ui, said.scale, size, SIZES.0..=SIZES.1, 0.5, &shown) {
                    self.stitch.size = Some(size);
                }
                let length = self.stitch.length.unwrap_or(cloth.run_length);
                let shown = said.setting(length, 1, unit);
                if let Some(length) = slider_row(ui, said.stitch_length, length, LENGTHS.0..=LENGTHS.1, 0.1, &shown) {
                    self.stitch.length = Some(length);
                }
                let angle = self.stitch.angle;
                let shown = format!("{}°", angle.round() as i64);
                if let Some(angle) = slider_row(ui, said.angle, angle, 0.0..=360.0, 1.0, &shown) {
                    self.stitch.angle = angle;
                }

                ui.add_space(4.0);
                let (told, ink) = match stitches {
                    Some(0) => (said.nothing_of_pattern.to_string(), colors.error),
                    Some(stitches) => (said.stitches(stitches), colors.text_secondary),
                    None => (String::new(), colors.text_secondary),
                };
                let told = egui::RichText::new(told).font(theme::font(13.0, MEDIUM)).color(ink);
                ui.add(egui::Label::new(told).selectable(false));
                ui.add_space(8.0);
                note(ui, said.sashiko_note);

                ui.add_space(16.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if widgets::capsule(ui, said.apply, true, stitches != Some(0)).clicked() {
                        answer = Some(Chosen::Apply(self.stitch.clone()));
                    }
                    if widgets::capsule(ui, said.cancel, false, true).clicked() {
                        answer = Some(Chosen::Cancel);
                    }
                });
            });
        let pressed = |key: Key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        if pressed(Key::Escape) || shown.should_close() {
            answer = Some(Chosen::Cancel);
        } else if pressed(Key::Enter) && stitches != Some(0) {
            answer = Some(Chosen::Apply(self.stitch.clone()));
        }
        answer
    }
}

/// What a part of the chooser is called: small, in capitals.
fn heading(ui: &mut Ui, title: &str) {
    let colors = theme::palette(ui.ctx());
    ui.add_space(12.0);
    let title = egui::RichText::new(crate::words::capitals(title))
        .font(theme::font(11.0, SEMIBOLD))
        .color(colors.text_secondary);
    ui.add(egui::Label::new(title).selectable(false));
    ui.add_space(6.0);
}

/// A pattern, to choose: its picture and its name. On the accent's
/// wash, with a line round it, while it's the one chosen.
fn tile(ui: &mut Ui, pattern: SashikoPattern, lines: &[Vec<Point>], chosen: bool, size: Vec2) -> Response {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let called = name(pattern);
    response.widget_info(move || WidgetInfo::selected(Role::Button, true, chosen, called));
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(12);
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
        let room = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(size.x - 16.0, PICTURE));
        let scale = (room.width() / PICTURED.0 as f32).min(room.height() / PICTURED.1 as f32);
        let from = room.center() - vec2(PICTURED.0 as f32, PICTURED.1 as f32) * scale / 2.0;
        let painter = ui.painter_at(room);
        for line in lines.iter().filter(|line| line.len() >= 2) {
            let points: Vec<Pos2> = (line.iter())
                .map(|at| from + vec2(at.x as f32, at.y as f32) * scale)
                .collect();
            painter.add(Shape::line(points, Stroke::new(1.0, ink)));
        }
        let at = pos2(rect.center().x, rect.bottom() - 15.0);
        widgets::words_at(
            ui,
            at,
            egui::Align2::CENTER_CENTER,
            called,
            theme::font(12.0, MEDIUM),
            ink,
        );
    }
    response
}
