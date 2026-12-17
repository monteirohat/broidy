//! Print Template: a design's placement template, a sheet to print at
//! actual size and lay on the cloth to put the hoop by. The window
//! shows the sheet as it will be printed, beside what it's made with
//! (the line round the design, how far from the stitches it is, the
//! paper, and color or black alone), and saves it as a PDF. Where the
//! design doesn't fit the paper, it says what would, with a button that
//! sets it.
//!
//! The sheet itself is the engine's ([`broidy_engine::io::template`]):
//! the window lays it out again when the design or a choice changes,
//! never for a frame of its own.

use crate::document::Document;
use crate::export;
use crate::settings::Settings;
use crate::template_words::TemplateWords;
use crate::theme::{self, SEMIBOLD, TILE};
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::Point;
use broidy_engine::io::template::{self, Instead, NoSheet, Shape, Sheet, Side};
use broidy_engine::io::{Paper, Silhouette, Template};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Key, Layout, Modifiers, Pos2, Rect, Sense, Stroke, Ui, Vec2, vec2,
};

/// How wide the window's contents are; how large the picture of the
/// sheet is, and how far the choices are from it.
const WIDE: f32 = 640.0;
const PICTURE: Vec2 = vec2(350.0, 410.0);
const BETWEEN: f32 = 20.0;
/// A printer's point, mm.
const POINT: f64 = 25.4 / 72.0;
/// The sheet's ink, and the grey of a design printed in black alone.
const INK: Color32 = Color32::from_rgb(17, 17, 17);
const QUIET: Color32 = Color32::from_rgb(102, 102, 102);
const GREY: Color32 = Color32::from_rgb(190, 190, 190);

/// The window, and the sheet it shows.
#[derive(Default)]
pub struct Window {
    laid: Option<Laid>,
    /// The design's silhouette, the long part of a sheet: kept for the
    /// plan it's of, whatever's chosen.
    body: Option<(u64, Silhouette)>,
    /// How many times a sheet was laid out.
    times: usize,
}

/// A sheet, and what it was laid out of.
struct Laid {
    planned: u64,
    name: String,
    template: Template,
    sheet: Result<Sheet, NoSheet>,
}

/// What came of showing the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// It's still open.
    Stay,
    /// It's to be put away.
    Close,
    /// The sheet is to be saved, where it's asked.
    Save,
    /// The sheet is to be printed, with no file saved.
    Print,
}

impl Window {
    /// The sheet that's showing, or why there's none. None: it hasn't
    /// been shown yet.
    pub fn sheet(&self) -> Option<&Result<Sheet, NoSheet>> {
        self.laid.as_ref().map(|laid| &laid.sheet)
    }

    /// How many times a sheet was laid out since the window was opened:
    /// once, and once more for each change.
    pub fn times_laid(&self) -> usize {
        self.times
    }

    /// The sheet that's showing as a PDF, and the name its file is
    /// offered under. None, where there's no sheet.
    pub fn file(&self, document: &Document) -> Option<(String, Vec<u8>)> {
        let laid = self.laid.as_ref()?;
        let sheet = laid.sheet.as_ref().ok()?;
        Some((format!("{}-template.pdf", laid.name), sheet.pdf(&document.plan)))
    }

    /// The sheet that's showing, to print, with what it's called while
    /// it's printed: the design's name and "template". None, where
    /// there's none.
    pub fn to_print(&self, document: &Document) -> Option<(String, Vec<u8>)> {
        let laid = self.laid.as_ref()?;
        let sheet = laid.sheet.as_ref().ok()?;
        Some((format!("{} template", laid.name), sheet.pdf(&document.plan)))
    }

    /// Lays the sheet out, where the design or what it's made with
    /// isn't what the one there is was laid out of.
    fn lay(&mut self, document: &Document, template: &Template) {
        let (planned, name) = (document.planned(), export::name_of(document));
        let same = |laid: &Laid| laid.planned == planned && laid.name == name && laid.template == *template;
        if self.laid.as_ref().is_some_and(same) {
            return;
        }
        // (A rectangle round a design in color needs no silhouette.)
        let sheet = if template.shape == Shape::Contour || !template.color {
            let body = match self.body.take() {
                Some((of, body)) if of == planned => body,
                _ => Silhouette::of(&document.plan),
            };
            let sheet = template::sheet_of(&document.plan, &body, template);
            self.body = Some((planned, body));
            sheet
        } else {
            template::sheet(&document.plan, template)
        };
        // (Headed by the name the design's files have.)
        let sheet = sheet.map(|sheet| Sheet {
            name: name.clone(),
            ..sheet
        });
        self.times += 1;
        self.laid = Some(Laid {
            planned,
            name,
            template: *template,
            sheet,
        });
    }

    /// Shows the window over the app, for the design that's showing.
    /// What's chosen in it is remembered. `covered`: something else is
    /// asked over it, and it takes no keys.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        document: &Document,
        settings: &mut Settings,
        covered: bool,
    ) -> Outcome {
        let colors = theme::palette(ctx);
        let said = words();
        let own = &said.template;
        let mut template = settings.template();
        self.lay(document, &template);
        let sheet = self.laid.as_ref().map(|laid| &laid.sheet);
        let can = matches!(sheet, Some(Ok(_)));
        let (mut close, mut save, mut print) = (false, false, false);
        let shown = egui::Modal::new(egui::Id::unique("print-template"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(WIDE);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(
                        egui::RichText::new(own.title)
                            .font(theme::font(14.0, SEMIBOLD))
                            .color(colors.text),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close = widgets::close_button(ui, said.close).clicked();
                        // Which design it is, after the window's name:
                        // cut short where it's longer than the room.
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(export::name_of(document))
                                        .font(theme::regular(14.0))
                                        .color(colors.text_secondary),
                                )
                                .truncate(),
                            );
                        });
                    });
                });
                ui.add_space(14.0);
                // The sheet as it will be printed; and beside it, what
                // it's made with.
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = BETWEEN;
                    picture(ui, document, sheet, template.paper);
                    let wide = WIDE - PICTURE.x - BETWEEN;
                    ui.vertical(|ui| {
                        ui.set_width(wide);
                        ui.spacing_mut().item_spacing.y = 6.0;
                        widgets::quiet(ui, own.shape, 12.0);
                        let mut at = usize::from(template.shape == Shape::Rectangle);
                        if widgets::segmented(ui, "template-shape", &[own.contour, said.rectangle], &mut at, wide) {
                            template.shape = [Shape::Contour, Shape::Rectangle][at];
                        }
                        ui.add_space(10.0);
                        // How far from the stitches, said over its
                        // slider's right end.
                        let set_to = format!("{} mm", millimetres(template.margin));
                        let row = widgets::quiet(ui, said.margin, 12.0).rect;
                        widgets::words_at(
                            ui,
                            egui::pos2(ui.max_rect().left() + wide, row.center().y),
                            Align2::RIGHT_CENTER,
                            &set_to,
                            theme::regular(12.0),
                            colors.text,
                        );
                        let widest = 0.0..=Template::WIDEST;
                        let step = Template::STEP;
                        widgets::slider(ui, said.margin, &mut template.margin, widest, step, wide, &set_to);
                        ui.add_space(10.0);
                        widgets::quiet(ui, own.paper, 12.0);
                        let mut at = usize::from(template.paper == Paper::Letter);
                        if widgets::segmented(ui, "template-paper", &["A4", "Letter"], &mut at, wide) {
                            template.paper = [Paper::A4, Paper::Letter][at];
                        }
                        ui.add_space(10.0);
                        widgets::quiet(ui, own.print, 12.0);
                        let mut at = usize::from(!template.color);
                        if widgets::segmented(ui, "template-print", &[own.in_color, own.black_white], &mut at, wide) {
                            template.color = at == 0;
                        }
                        // Under them: how it's to be printed, and what
                        // was done for the design to fit; or why
                        // there's no sheet.
                        ui.add_space(14.0);
                        match sheet {
                            Some(Ok(sheet)) => {
                                widgets::quiet(ui, own.actual_size, 11.0);
                                if sheet.turned {
                                    widgets::quiet(ui, own.on_its_side, 11.0);
                                }
                                if sheet.rulers.len() < 2 {
                                    widgets::quiet(ui, own.one_ruler, 11.0);
                                }
                            }
                            Some(Err(NoSheet::TooBig(instead))) => {
                                ui.label(
                                    egui::RichText::new(own.too_big)
                                        .font(theme::regular(11.0))
                                        .color(colors.error),
                                );
                                // What would fit, and a button that sets
                                // it where there's something to set.
                                let (fits, set) = instead_said(own, *instead, &template);
                                widgets::quiet(ui, fits, 11.0);
                                if let Some((what, instead)) = set {
                                    ui.add_space(4.0);
                                    let called = own.use_instead.replace("{what}", &what);
                                    if widgets::capsule(ui, &called, false, true).clicked() {
                                        template = instead;
                                    }
                                }
                            }
                            Some(Err(NoSheet::NothingSewn)) | None => {
                                widgets::quiet(ui, said.nothing_drawn, 11.0);
                            }
                        }
                    });
                });
                ui.add_space(16.0);
                let row = vec2(WIDE, 28.0);
                ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    save = widgets::capsule(ui, own.save_pdf, true, can).clicked();
                    print = widgets::capsule(ui, own.print_now, false, can).clicked();
                    close |= widgets::capsule(ui, said.cancel, false, true).clicked();
                });
            });
        if template != settings.template() {
            settings.set_template(template);
        }
        if covered {
            return Outcome::Stay;
        }
        let pressed = |key: Key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        if (save || pressed(Key::Enter)) && can {
            Outcome::Save
        } else if print && can {
            Outcome::Print
        } else if close || pressed(Key::Escape) || shown.should_close() {
            Outcome::Close
        } else {
            Outcome::Stay
        }
    }
}

/// A margin as it's said, mm: to a tenth, with no tenths where it has
/// none ("2", "1.5").
fn millimetres(margin: f64) -> String {
    ((margin * 10.0).round() / 10.0).to_string()
}

/// What would fit where the design doesn't, in words; and, where there's
/// something to set, what its button says it sets and what the sheet is
/// then made with.
fn instead_said(own: &TemplateWords, instead: Instead, asked: &Template) -> (String, Option<(String, Template)>) {
    match instead {
        Instead::Margin(margin) => (
            own.fits_margin.replace("{mm}", &millimetres(margin)),
            Some((format!("{} mm", millimetres(margin)), Template { margin, ..*asked })),
        ),
        Instead::Paper(paper) => (
            own.fits_paper.replace("{paper}", template::paper_name(paper)),
            Some((template::paper_name(paper).into(), Template { paper, ..*asked })),
        ),
        Instead::PaperAndMargin(paper, margin) => {
            let (paper_is, mm) = (template::paper_name(paper), millimetres(margin));
            (
                (own.fits_paper_margin)
                    .replace("{paper}", paper_is)
                    .replace("{mm}", &mm),
                Some((
                    format!("{paper_is}, {mm} mm"),
                    Template {
                        paper,
                        margin,
                        ..*asked
                    },
                )),
            )
        }
        Instead::Neither => (own.fits_neither.into(), None),
    }
}

/// The sheet as it will be printed, small: its page, white whatever the
/// window's look, with the design, the line round it, the cross, the
/// rulers and the words where they are on it. With no sheet, the paper
/// bare.
fn picture(ui: &mut Ui, document: &Document, sheet: Option<&Result<Sheet, NoSheet>>, paper: Paper) {
    let colors = theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(PICTURE, Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(10), colors.field);
    let sheet = sheet.and_then(|sheet| sheet.as_ref().ok());
    let (wide, tall) = match (sheet, paper) {
        (Some(sheet), _) => sheet.page,
        (None, Paper::A4) => (210.0, 297.0),
        (None, Paper::Letter) => (215.9, 279.4),
    };
    let room = rect.shrink(16.0);
    let scale = (room.width() / wide as f32).min(room.height() / tall as f32);
    let page = Rect::from_center_size(rect.center(), vec2(wide as f32, tall as f32) * scale);
    painter.rect_filled(page.translate(vec2(0.0, 1.5)), 1.0, Color32::from_black_alpha(40));
    painter.rect_filled(page, 1.0, Color32::WHITE);
    let Some(sheet) = sheet else {
        return;
    };
    let painter = ui.painter_at(page);
    let at = |p: Point| -> Pos2 { page.min + vec2(p.x as f32, p.y as f32) * scale };
    // The design: its stitches, in their threads as wide as the sheet
    // prints them, as they lie; or in grey, the silhouette's own width.
    let thread = if sheet.color {
        broidy_engine::plan::THREAD_WIDTH as f32
    } else {
        0.6
    };
    let thread = (thread * scale).max(0.75);
    for block in &document.plan.blocks {
        let ink = match sheet.color {
            true => Color32::from_rgb(block.color.r, block.color.g, block.color.b),
            false => GREY,
        };
        for run in block.runs.iter().filter(|run| run.points.len() >= 2) {
            let points: Vec<Pos2> = run.points.iter().map(|&p| at(p + sheet.shift)).collect();
            painter.add(egui::Shape::line(points, Stroke::new(thread, ink)));
        }
    }
    // The line round it, in dashes; and the cross.
    for ring in &sheet.outline {
        let mut points: Vec<Pos2> = ring.iter().map(|&p| at(p)).collect();
        points.extend(points.first().copied());
        painter.extend(egui::Shape::dashed_line(
            &points,
            Stroke::new(1.0, INK),
            2.0 * scale,
            1.2 * scale,
        ));
    }
    for (from, to) in sheet.cross {
        painter.line_segment([at(from), at(to)], Stroke::new(0.75, INK));
    }
    // The rulers: every mark where there's room to tell them apart, the
    // fives and tens otherwise; their numbers where they can be read.
    let figures = (Sheet::FIGURES * POINT) as f32 * scale;
    for ruler in &sheet.rulers {
        let (from, to) = ruler.line();
        painter.line_segment([at(from), at(to)], Stroke::new(0.75, INK));
        for (mm, tick) in ruler.ticks().iter().enumerate() {
            if scale < 3.0 && mm % 5 != 0 {
                continue;
            }
            painter.line_segment([at(tick.from), at(tick.to)], Stroke::new(0.5, INK));
            if let Some(number) = tick.number
                && figures >= 5.0
            {
                let anchor = match ruler.side {
                    Side::Top => Align2::CENTER_BOTTOM,
                    Side::Left => Align2::RIGHT_CENTER,
                };
                let by = match ruler.side {
                    Side::Top => vec2(0.0, -0.5),
                    Side::Left => vec2(-1.0, 0.0),
                };
                painter.text(
                    at(tick.to) + by,
                    anchor,
                    number.to_string(),
                    theme::regular(figures),
                    QUIET,
                );
            }
        }
    }
    // The words, where they're large enough to be more than a smudge.
    for said in sheet.said() {
        let size = (said.size * POINT) as f32 * scale;
        if size < 3.0 {
            continue;
        }
        let (font, ink) = match said.heading {
            true => (theme::font(size, SEMIBOLD), INK),
            false => (theme::regular(size), QUIET),
        };
        painter.text(at(said.at), Align2::LEFT_BOTTOM, &said.words, font, ink);
    }
}
