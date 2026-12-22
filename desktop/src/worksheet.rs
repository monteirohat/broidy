//! Print Worksheet: a design's production worksheet printed, the pages
//! Export's worksheet PDF has, with no file kept for it.
//!
//! Where the system's printing asks first what's printed and where (a
//! Mac's print panel, with a picture of every page), File › Print ›
//! Worksheet… goes straight to it. Where it doesn't (Linux's `lp`
//! prints at once, on the printer set as the default; the program that
//! prints PDF files on Windows may too), this window says first what's
//! to be printed: the worksheet of which design, what's on it, its paper
//! and how many pages, and where Print sends it. Nothing's printed till
//! Print is pressed.

use crate::document::Document;
use crate::export::{self, Kind};
use crate::settings::Settings;
use crate::theme::{self, SEMIBOLD, TILE};
use crate::widgets;
use crate::words::words;
use broidy_engine::io::{Paper, Worksheet};
use broidy_engine::model::Hoop;
use eframe::egui::{self, Align, Key, Layout, Modifiers, vec2};

/// How wide the window's contents are.
const WIDE: f32 = 420.0;

/// The design's worksheet to print, the pages the Export window writes
/// as its worksheet PDF with the same settings, and what it's called
/// while it's printed: the design's name and "worksheet". None, where
/// nothing's sewn.
pub fn to_print(document: &Document, settings: &Settings) -> Option<(String, Vec<u8>)> {
    let (files, _) = export::files(document, &[Kind::WorksheetPdf], &export::sheet(settings));
    let (_, pages) = files.into_iter().next()?;
    Some((format!("{} worksheet", export::name_of(document)), pages))
}

/// How many pages a PDF the engine wrote has, as its pages' list counts
/// them.
pub fn pages(pdf: &[u8]) -> usize {
    let said = String::from_utf8_lossy(pdf);
    (said.split("/Type /Pages").nth(1))
        .and_then(|pages| pages.split("/Count ").nth(1))
        .map(|count| count.chars().take_while(char::is_ascii_digit).collect::<String>())
        .and_then(|count| count.parse().ok())
        .unwrap_or(0)
}

/// The window, and the worksheet it's to print.
#[derive(Default)]
pub struct Window {
    laid: Option<Laid>,
}

/// A worksheet, and what it was made of.
struct Laid {
    planned: u64,
    name: String,
    hoop: Hoop,
    sheet: Worksheet,
    /// What's printed, and what it's called while it is.
    printed: Option<(String, Vec<u8>)>,
}

/// What came of showing the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// It's still open.
    Stay,
    /// It's to be put away, with nothing printed.
    Close,
    /// The worksheet is to be printed.
    Print,
}

impl Window {
    /// The worksheet that's showing, to print, with what it's called
    /// while it's printed. None, where there's none.
    pub fn to_print(&self) -> Option<(String, Vec<u8>)> {
        self.laid.as_ref()?.printed.clone()
    }

    /// Makes the worksheet again, where the design or what it's made
    /// with isn't what the one there is was made of: never for a frame
    /// of its own.
    fn lay(&mut self, document: &Document, settings: &Settings) {
        let (planned, name, hoop) = (document.planned(), export::name_of(document), document.design.hoop);
        let sheet = export::sheet(settings);
        let same =
            |laid: &Laid| laid.planned == planned && laid.name == name && laid.hoop == hoop && laid.sheet == sheet;
        if self.laid.as_ref().is_some_and(same) {
            return;
        }
        self.laid = Some(Laid {
            planned,
            name,
            hoop,
            printed: to_print(document, settings),
            sheet,
        });
    }

    /// Shows the window over the app, for the design that's showing.
    /// `covered`: something else is asked over it, and it takes no keys.
    pub fn show(&mut self, ctx: &egui::Context, document: &Document, settings: &Settings, covered: bool) -> Outcome {
        self.lay(document, settings);
        let colors = theme::palette(ctx);
        let said = words();
        let own = &said.template;
        let (paper, count) = match &self.laid {
            Some(laid) => (
                laid.sheet.paper,
                laid.printed.as_ref().map_or(0, |(_, printed)| pages(printed)),
            ),
            None => (Paper::default(), 0),
        };
        let can = count > 0;
        let (mut close, mut print) = (false, false);
        let shown = egui::Modal::new(egui::Id::unique("print-worksheet"))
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
                        egui::RichText::new(own.worksheet_title)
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
                ui.add_space(12.0);
                // What's on it; under that, its paper and how many pages,
                // each under its name; and what Print does with it here.
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(own.worksheet_has)
                            .font(theme::regular(13.0))
                            .color(colors.text),
                    )
                    .wrap(),
                );
                ui.add_space(14.0);
                let paper = match paper {
                    Paper::A4 => "A4",
                    Paper::Letter => "Letter",
                };
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 32.0;
                    for (name, value) in [(own.paper, paper.to_string()), (own.pages, count.to_string())] {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            widgets::quiet(ui, name, 11.0);
                            ui.label(
                                egui::RichText::new(value)
                                    .font(theme::font(13.0, SEMIBOLD))
                                    .color(colors.text),
                            );
                        });
                    }
                });
                ui.add_space(14.0);
                let goes = match cfg!(windows) {
                    true => own.to_pdf_program,
                    false => own.straight_to_printer,
                };
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(goes)
                            .font(theme::regular(12.0))
                            .color(colors.text_secondary),
                    )
                    .wrap(),
                );
                ui.add_space(16.0);
                ui.allocate_ui_with_layout(vec2(WIDE, 28.0), Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    print = widgets::capsule(ui, own.print_it, true, can).clicked();
                    close |= widgets::capsule(ui, said.cancel, false, true).clicked();
                });
            });
        if covered {
            return Outcome::Stay;
        }
        let pressed = |key: Key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        if (print || widgets::enter_goes_ahead(ctx)) && can {
            Outcome::Print
        } else if close || pressed(Key::Escape) || shown.should_close() {
            Outcome::Close
        } else {
            Outcome::Stay
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use broidy_engine::geom::{Path, pt};
    use broidy_engine::model::{Color, Design, Object, RunStitch, Stitch};

    /// A design of so many threads, each a line of its own color.
    fn threads(many: u8) -> Document {
        let mut design = Design::new("Lines");
        for i in 0..many {
            let y = f64::from(i) * 3.0;
            design.add(Object::new(
                Path::line(pt(0.0, y), pt(40.0, y)),
                Stitch::Run(RunStitch::default()),
                Color::rgb(9 * i, 200 - 7 * i, 90),
            ));
        }
        Document::of(design)
    }

    #[test]
    fn the_worksheet_to_print_is_the_export_windows_pdf_and_its_pages_are_counted() {
        let settings = Settings::default();
        for (many, count) in [(3, 1), (24, 2)] {
            let document = threads(many);
            let (name, printed) = to_print(&document, &settings).expect("it sews");
            assert_eq!(name, "Lines worksheet");
            let (files, _) = export::files(&document, &[Kind::WorksheetPdf], &export::sheet(&settings));
            assert_eq!(files, [("Lines-worksheet.pdf".to_string(), printed.clone())]);
            assert_eq!(pages(&printed), count);
        }
        // With nothing sewn there's nothing to print.
        assert!(to_print(&Document::new("Empty"), &settings).is_none());
        assert_eq!(pages(b"not a PDF"), 0);
    }
}
