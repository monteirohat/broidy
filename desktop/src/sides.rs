//! A polygon's sides and a star's points, set after they're drawn: the
//! popover the bar under the cloth opens with its Sides and Points
//! button, and the Path panel with its row of that name.
//!
//! At its head a rail, Polygon | Star (since 0.3.16): what's picked
//! made a polygon or a star, whichever it was, a polygon's corners a
//! star's points and the other way about. Under it a slider each, as the
//! tools that draw them have, for those there are among what's picked:
//! Sides for the polygons, Points and Inner radius for the stars (the
//! first of each says what they're set to). What's set is seen on the
//! cloth as it's set; it's one change to go back over, once the popover
//! is shut: by its button pressed again, Escape, a click away from it,
//! or something else picked.

use crate::document::Document;
use crate::theme::{self, MEDIUM};
use crate::tools;
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::Regular;
use broidy_engine::model::{ObjectId, RegularTo, USUAL_STAR_INNER};
use eframe::egui::{self, Align2, Margin, Response, Sense, Ui, vec2};

/// The slider, and the room what it's set to is said in.
const SIDES_SLIDER: f32 = 180.0;
const SIDES_SET: f32 = 40.0;

/// The popover, and what's set in it.
#[derive(Default)]
pub(crate) struct SidesPopover {
    /// It's open: what's set there is tried out on the cloth, not yet a
    /// change to go back over.
    open: bool,
    /// What's been set since it opened: the rest is as it is.
    sided: RegularTo,
    /// What was picked as it opened: with anything else picked, it's
    /// shut.
    of: Vec<ObjectId>,
}

impl SidesPopover {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// Opens it for what's picked, or shuts it where it's open: what its
    /// button does.
    pub(crate) fn toggle(&mut self, document: &mut Document) {
        match self.open {
            true => self.shut(document),
            false => {
                self.open = true;
                self.of = document.selection().to_vec();
            }
        }
    }

    /// The polygons and stars are as they were set: one change, where
    /// anything of them was set otherwise at all.
    pub(crate) fn shut(&mut self, document: &mut Document) {
        if std::mem::take(&mut self.open) {
            document.settle();
        }
        self.sided = RegularTo::default();
        self.of.clear();
    }

    /// Shuts it at Escape, where it's open. (To be heard before the
    /// cloth is: there, Escape lets go of what's picked.)
    pub(crate) fn hear(&mut self, ctx: &egui::Context, document: &mut Document) {
        let escaped = |input: &mut egui::InputState| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
        if self.open && ctx.input_mut(escaped) {
            self.shut(document);
        }
    }

    /// Shows it where it's open, by `button`, as `align` has it (`id`
    /// tells it from another): of the polygons and stars picked,
    /// `regulars`. Shut, where none are, or something else is picked;
    /// and at Escape, which is its alone then (shown before the cloth
    /// is, as in a panel, the cloth would hear it otherwise).
    pub(crate) fn show(
        &mut self,
        button: &Response,
        align: egui::RectAlign,
        id: &'static str,
        regulars: &[(ObjectId, Regular)],
        document: &mut Document,
    ) {
        self.hear(&button.ctx, document);
        if self.open && !regulars.is_empty() && self.of == document.selection() {
            self.popover(button, align, id, regulars, document);
        } else {
            self.shut(document);
        }
    }

    fn popover(
        &mut self,
        button: &Response,
        align: egui::RectAlign,
        id: &'static str,
        regulars: &[(ObjectId, Regular)],
        document: &mut Document,
    ) {
        let ctx = button.ctx.clone();
        let colors = theme::palette(&ctx);
        let said = words();
        // (Gone back over while it shows: as they were again.)
        if self.sided != RegularTo::default() && !document.trying() {
            self.sided = RegularTo::default();
        }
        // The first polygon and the first star among them (as they were
        // when it opened: what's tried out is made from them), each as
        // it's made where it's been made a polygon or a star here.
        let first =
            |star: bool| (regulars.iter().map(|(_, regular)| *regular)).find(|regular| regular.inner.is_some() == star);
        let (polygon, star) = match self.sided.star {
            None => (first(false), first(true)),
            Some(false) => ((first(false).or(first(true))).map(Regular::polygon), None),
            Some(true) => (
                None,
                (first(true).or(first(false))).map(|one| one.starred(USUAL_STAR_INNER)),
            ),
        };
        let mut open = true;
        let frame = egui::Frame::popup(&ctx.global_style())
            .inner_margin(Margin::same(16))
            .corner_radius(theme::TILE);
        let shown = egui::Popup::from_response(button)
            .id(egui::Id::unique(id))
            .open_bool(&mut open)
            .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
            .align(align)
            .gap(14.0)
            .frame(frame)
            .show(|ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 8.0);
                // The names in one column, as wide as the widest of them
                // all, so it's as wide whichever it's made.
                let font = theme::regular(13.0);
                let wide = [said.sides, said.star_points, said.star_inner]
                    .iter()
                    .map(|name| {
                        let laid = (ui.painter()).layout_no_wrap(name.to_string(), font.clone(), colors.text_secondary);
                        laid.size().x
                    })
                    .fold(0.0, f32::max);
                // At its head, what they are: Polygon or Star (neither,
                // of some of each). Chosen, each picked is made that, a
                // polygon's corners a star's points and the other way
                // about, as many of them; and where how many was set
                // here, as many points as sides were set, or sides as
                // points.
                let mut chosen = match (polygon, star) {
                    (Some(_), None) => 0,
                    (None, Some(_)) => 1,
                    _ => usize::MAX,
                };
                let across = wide + 12.0 + SIDES_SLIDER + 12.0 + SIDES_SET;
                let mut changed = false;
                if widgets::segmented(ui, "sides-kind", &[said.polygon, said.star], &mut chosen, across) {
                    let made_star = chosen == 1;
                    self.sided.star = Some(made_star);
                    if made_star {
                        let (least, most) = tools::STAR_POINTS;
                        if let Some(sides) = self.sided.sides {
                            self.sided.points = Some(sides.clamp(least, most));
                        }
                    } else {
                        // (A star of more points than a polygon has sides
                        // has as many as it can.)
                        let (least, most) = tools::POLYGON_SIDES;
                        let points = (self.sided.points).or(star.map(|star| star.count).filter(|count| *count > most));
                        if let Some(points) = points {
                            self.sided.sides = Some(points.clamp(least, most));
                        }
                    }
                    changed = true;
                }
                // (Each comes as the tool that draws it does when it's
                // first taken up: said after its least and its most.)
                let usual = tools::ToolSettings::default();
                let row =
                    |ui: &mut Ui, name: &str, value: &mut f64, [least, most, usual]: [f64; 3], step: f64, set: &str| {
                        let (range, usual) = (least..=most, Some(usual));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            let (room, _) = ui.allocate_exact_size(vec2(wide, 22.0), Sense::hover());
                            let at = room.left_center();
                            widgets::words_at(ui, at, Align2::LEFT_CENTER, name, font.clone(), colors.text_secondary);
                            let slider = widgets::slider(ui, name, value, usual, range, step, SIDES_SLIDER, set);
                            let (room, _) = ui.allocate_exact_size(vec2(SIDES_SET, 22.0), Sense::hover());
                            let at = room.right_center();
                            widgets::words_at(
                                ui,
                                at,
                                Align2::RIGHT_CENTER,
                                set,
                                theme::font(13.0, MEDIUM),
                                colors.text,
                            );
                            slider.changed()
                        })
                        .inner
                    };
                if let Some(polygon) = polygon {
                    let (least, most) = tools::POLYGON_SIDES;
                    let sides = self.sided.sides.unwrap_or(polygon.count).clamp(least, most);
                    let mut set = sides as f64;
                    if row(
                        ui,
                        said.sides,
                        &mut set,
                        [least as f64, most as f64, usual.polygon_sides as f64],
                        1.0,
                        &sides.to_string(),
                    ) {
                        self.sided.sides = Some((set.round() as usize).clamp(least, most));
                        changed = true;
                    }
                }
                if let Some(star) = star {
                    let (least, most) = tools::STAR_POINTS;
                    let points = self.sided.points.unwrap_or(star.count).clamp(least, most);
                    let mut set = points as f64;
                    if row(
                        ui,
                        said.star_points,
                        &mut set,
                        [least as f64, most as f64, usual.star_points as f64],
                        1.0,
                        &points.to_string(),
                    ) {
                        self.sided.points = Some((set.round() as usize).clamp(least, most));
                        changed = true;
                    }
                    let (least, most) = tools::STAR_INNER;
                    let share = (self.sided.inner).unwrap_or(star.inner_share().unwrap_or(least));
                    let mut set = (share.clamp(least, most) * 100.0).round();
                    let says = format!("{}%", set as i64);
                    let ends = [least * 100.0, most * 100.0, (usual.star_inner * 100.0).round()];
                    if row(ui, said.star_inner, &mut set, ends, 5.0, &says) {
                        self.sided.inner = Some((set / 100.0).clamp(least, most));
                        changed = true;
                    }
                }
                if changed {
                    document.reshape_regular_selection(self.sided);
                    // (What a slider is set to is said from the next
                    // drawing on.)
                    ui.ctx().request_repaint();
                }
            });
        let away = shown.is_some_and(|shown| shown.response.clicked_elsewhere()) && !button.clicked();
        if !open || away {
            self.shut(document);
        }
    }
}
