//! The fonts' window: words tried out in the fonts there are, before
//! any of it is set.
//!
//! The Lettering panel's button beside the font's box opens it on the
//! lettering in hand, as that's set. Down its left, the fonts, searched
//! and sorted as the font's box lists them, each named in the font
//! itself. At its right, a picture of the words in the font chosen, as
//! large as they'd be on the cloth against the hoop: the hoop's width
//! lies across the picture, its squares 10 mm, so a height in
//! millimetres is seen for what it is. Under the picture, what's set
//! here: the words, bold and slanted, how tall the capitals are, and
//! the room between the letters and between the lines.
//!
//! Nothing of it is the design's until Apply is pressed: then the
//! lettering in hand is set so, one change. Cancel, Escape or a press
//! outside the window leaves it as it was.
//!
//! The fonts missing letters of the words (that would set them in
//! another font, or not sew them) are left out of the list, the one
//! tried still in it: a row under the list says how many there are, and
//! shows them, marked, or leaves them out again. What each font is
//! missing is found off to one side, once for each change of the words,
//! as the names in their own fonts are set; until it's found, the list
//! leaves out what it last did.

use crate::document;
use crate::font_samples;
use crate::lettering::{self, FontPicker, Lacking, mark};
use crate::stitch::{beside, slider_row, titled};
use crate::theme::{self, BOLD};
use crate::unit::Unit;
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::{Rect, Transform};
use broidy_engine::model::{Baseline, Color, Lettering};
use broidy_engine::text;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Key, Layout, Modifiers, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};

/// How wide the picture and what's set under it are, and how far they
/// are from the list of fonts.
const RIGHT: f32 = 560.0;
const BETWEEN: f32 = 20.0;
/// How tall the picture is.
const PICTURE: f32 = 256.0;
/// How tall the list of fonts is: with its search and its kinds over
/// it, as tall as what's at its right.
const LIST: f32 = 388.0;
/// The room at each side of the hoop, in the picture; and the least
/// there is round the words, whatever their size.
const BESIDE: f32 = 16.0;
const ROUND: f32 = 14.0;
/// How wide the pen is that draws a font of single lines, mm: a running
/// stitch's thread, as wide as it lies on the cloth.
const THREAD: f64 = broidy_engine::plan::THREAD_WIDTH;
/// The squares on the picture's cloth, mm.
const SQUARE: f64 = 10.0;
/// The cloth with no color of its own, as the work area has it.
const NATURAL: Color32 = theme::hex(0xFBF9F4);
/// The field of words is this many lines tall.
const LINES: f32 = 3.0;

/// How the window was left.
pub(crate) enum Answer {
    /// The lettering in hand is to be set as this one is, in what the
    /// window sets.
    Apply(Box<Lettering>),
    Cancel,
}

/// The window, while it's open.
pub(crate) struct FontBrowser {
    /// The lettering as it's set here: begun as the one in hand.
    set: Lettering,
    fonts: FontPicker,
    /// The picture of the words, for as long as it's of what's set.
    shown: Option<Shown>,
    /// What the fonts are missing of the words, as it's found; whether
    /// the ones missing some are shown in the list (not, as it opens);
    /// and the fonts the list last left out for it.
    finder: Finder,
    showing_lacking: bool,
    left_out: Option<Vec<String>>,
}

/// Words tried, as what the fonts are missing of them goes by: bold and
/// italic may be set in faces of their own.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Tried {
    text: String,
    bold: bool,
    italic: bool,
}

impl Tried {
    fn of(set: &Lettering) -> Tried {
        Tried {
            text: set.text.clone(),
            bold: set.bold,
            italic: set.italic,
        }
    }
}

/// The fonts missing letters of words tried, each with the ones it's
/// missing (see [`text::lacking`]).
struct Lacked {
    of: Tried,
    fonts: HashMap<String, Vec<String>>,
}

/// What finds what the fonts are missing of the words tried, off to one
/// side: the words it's asked for last, and what it shares with the
/// finding.
struct Finder {
    asked: Option<Tried>,
    shared: Arc<(Mutex<Finding>, Condvar)>,
}

#[derive(Default)]
struct Finding {
    /// The words to find it for next.
    wanted: Option<Tried>,
    /// The words the window has now: what's found of others, finished
    /// after them, isn't its any more.
    now: Option<Tried>,
    /// What was found last, for this window.
    found: Option<Arc<Lacked>>,
    /// The window's shut: nothing's found for it any more.
    gone: bool,
}

/// What was found last, of any words, in any fonts' window: all a
/// window opened again on the same words needs, at once. (Of other
/// words, it's no use to one: another lettering's.)
fn last_found() -> MutexGuard<'static, Option<Arc<Lacked>>> {
    static LAST: OnceLock<Mutex<Option<Arc<Lacked>>>> = OnceLock::new();
    let last = LAST.get_or_init(Default::default);
    last.lock().unwrap_or_else(|e| e.into_inner())
}

impl Finder {
    /// Ready to find, for a window drawn on `ctx`: what it finds, it
    /// has drawn again.
    fn new(ctx: &egui::Context) -> Finder {
        let shared: Arc<(Mutex<Finding>, Condvar)> = Arc::default();
        let (finding, ctx) = (shared.clone(), ctx.clone());
        // (Where it can't be begun, nothing's left out of the list.)
        let _ = std::thread::Builder::new()
            .name("fonts' letters".into())
            .spawn(move || find(&finding, &ctx));
        Finder { asked: None, shared }
    }

    /// What the fonts are missing of `tried`, where it's been found;
    /// else, while it's found, what was found last for this window (of
    /// the words before, or none as it opens on new ones). And whether
    /// it's of these words.
    fn found(&mut self, tried: &Tried) -> (Option<Arc<Lacked>>, bool) {
        let mut finding = self.shared.0.lock().unwrap_or_else(|e| e.into_inner());
        if finding.now.as_ref() != Some(tried) {
            finding.now = Some(tried.clone());
        }
        let of_these = |found: &Option<Arc<Lacked>>| found.as_ref().is_some_and(|found| found.of == *tried);
        if !of_these(&finding.found) {
            let last = last_found().clone();
            if of_these(&last) {
                finding.found = last;
            }
        }
        let known = of_these(&finding.found);
        if !known && self.asked.as_ref() != Some(tried) {
            finding.wanted = Some(tried.clone());
            self.asked = Some(tried.clone());
            self.shared.1.notify_all();
        }
        (finding.found.clone(), known)
    }
}

impl Drop for Finder {
    fn drop(&mut self) {
        self.shared.0.lock().unwrap_or_else(|e| e.into_inner()).gone = true;
        self.shared.1.notify_all();
    }
}

/// Finds what the fonts are missing of the words wanted, one change of
/// them after another, until the window's shut: each font looked at in
/// turn, given up for newer words as soon as there are some.
fn find(shared: &(Mutex<Finding>, Condvar), ctx: &egui::Context) {
    let (finding, changed) = shared;
    let lock = || finding.lock().unwrap_or_else(|e| e.into_inner());
    'words: loop {
        let tried = {
            let mut finding = lock();
            loop {
                if finding.gone {
                    return;
                }
                if let Some(tried) = finding.wanted.take() {
                    break tried;
                }
                finding = changed.wait(finding).unwrap_or_else(|e| e.into_inner());
            }
        };
        let mut fonts = HashMap::new();
        for font in lettering::fonts() {
            {
                let finding = lock();
                if finding.gone {
                    return;
                }
                if finding.wanted.is_some() {
                    continue 'words;
                }
            }
            // (A font file that can't be read through is one missing
            // nothing that's said, and the rest are still looked at.)
            let missing = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                text::lacking(&tried.text, &font.family, tried.bold, tried.italic, document::fonts())
            }))
            .unwrap_or_default();
            if !missing.is_empty() {
                fonts.insert(font.family.clone(), missing);
            }
        }
        let found = Arc::new(Lacked { of: tried, fonts });
        *last_found() = Some(found.clone());
        {
            let mut finding = lock();
            if finding.gone {
                return;
            }
            // (Not where the window has other words by now, whose own
            // it may have already, from another window.)
            if finding.now.as_ref() != Some(&found.of) {
                continue;
            }
            finding.found = Some(found);
        }
        ctx.request_repaint();
    }
}

/// What a picture is of: the words as they're set, for a picture so
/// large on a screen so sharp, against a hoop so wide.
#[derive(Clone, PartialEq)]
struct Of {
    set: Lettering,
    size: [usize; 2],
    sharp: f32,
    hoop: (f64, f64),
}

struct Shown {
    of: Of,
    /// How many points of the screen there are to the millimetre.
    scale: f64,
    /// The box round the words, mm, and the words as a picture to
    /// paint in their thread: none, with nothing of them to show.
    words: Option<(Rect, egui::TextureHandle)>,
}

/// A lettering as the picture has it: level, where the font puts it,
/// whatever it stands on in the design.
fn level(set: &Lettering) -> Lettering {
    let mut level = set.clone();
    level.baseline = Baseline::Level;
    level.placement = Transform::IDENTITY;
    level.links.clear();
    level
}

/// The fonts missing letters of words, by family in the order of their
/// names: what a list leaves out for them.
fn left_out(found: &Lacked) -> Vec<String> {
    let mut out: Vec<String> = found.fonts.keys().cloned().collect();
    out.sort();
    out
}

/// What the field of words is known by.
fn words_id() -> egui::Id {
    egui::Id::unique("font-browser-words")
}

impl FontBrowser {
    /// Opened on a lettering, as it's set.
    pub(crate) fn new(set: &Lettering, ctx: &egui::Context) -> FontBrowser {
        let mut fonts = FontPicker::default();
        fonts.opened(ctx);
        let mut finder = Finder::new(ctx);
        let (found, _) = finder.found(&Tried::of(set));
        FontBrowser {
            set: set.clone(),
            fonts,
            shown: None,
            finder,
            showing_lacking: false,
            left_out: found.map(|found| left_out(&found)),
        }
    }

    /// The lettering as it's set here.
    pub(crate) fn set(&self) -> &Lettering {
        &self.set
    }

    /// The fonts missing letters of the words as they're set here, by
    /// family in the order of their names, each with the letters it's
    /// missing: none, until that's found.
    pub(crate) fn lacking(&mut self) -> Option<Vec<(String, Vec<String>)>> {
        let (found, known) = self.finder.found(&Tried::of(&self.set));
        let found = found.filter(|_| known)?;
        let mut lacking: Vec<_> = (found.fonts.iter())
            .map(|(family, missing)| (family.clone(), missing.clone()))
            .collect();
        lacking.sort();
        Some(lacking)
    }

    /// What the picture last showed: how many points of the screen to
    /// the millimetre, and the box round the words, mm.
    pub(crate) fn pictured(&self) -> Option<(f64, Rect)> {
        let shown = self.shown.as_ref()?;
        shown.words.as_ref().map(|(round, _)| (shown.scale, *round))
    }

    /// The picture of the words as they're set now, `size` pt across
    /// and down: made again where anything of it is different.
    fn picture(&mut self, ctx: &egui::Context, size: Vec2, hoop: (f64, f64)) -> &Shown {
        let sharp = ctx.pixels_per_point();
        let of = Of {
            set: level(&self.set),
            size: [(size.x * sharp).round() as usize, (size.y * sharp).round() as usize],
            sharp,
            hoop,
        };
        if self.shown.as_ref().is_none_or(|shown| shown.of != of) {
            let outline = (text::outline(&of.set, document::fonts()).ok())
                .map(|outline| (outline.tight_bounds(), outline))
                .filter(|(round, _)| round.width().max(round.height()) > 0.0);
            // The hoop's width across the picture; or as much less as
            // has all of the words in it.
            let across = f64::from(size.x - 2.0 * BESIDE) / hoop.0.max(1.0);
            let scale = outline.as_ref().map_or(across, |(round, _)| {
                let fits = |room: f32, long: f64| f64::from(room - 2.0 * ROUND) / long.max(1e-6);
                across
                    .min(fits(size.x, round.width()))
                    .min(fits(size.y, round.height()))
            });
            let lines = lettering::is_line_font(&of.set.font);
            let words = outline.and_then(|(round, outline)| {
                let (middle, to_points) = (round.center(), scale * f64::from(sharp));
                let at = |p: broidy_engine::geom::Point| {
                    (
                        (of.size[0] as f64 / 2.0 + (p.x - middle.x) * to_points) as f32,
                        (of.size[1] as f64 / 2.0 + (p.y - middle.y) * to_points) as f32,
                    )
                };
                let pen = lines.then(|| ((THREAD * to_points) as f32).max(sharp));
                let sample = font_samples::painted(&outline, pen, of.size, at)?;
                let picture = font_samples::picture(&sample);
                Some((
                    round,
                    ctx.load_texture("font-browser", picture, egui::TextureOptions::LINEAR),
                ))
            });
            self.shown = Some(Shown { of, scale, words });
        }
        self.shown.as_ref().expect("made just now")
    }

    /// Shows the window over the app's, until it's answered.
    pub(crate) fn show(
        &mut self,
        ctx: &egui::Context,
        hoop: (f64, f64),
        cloth: Option<Color>,
        thread: Color,
        unit: Unit,
    ) -> Option<Answer> {
        let said = words();
        let colors = theme::palette(ctx);
        let mut answer = None;
        let shown = egui::Modal::new(egui::Id::unique("font-browser"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(theme::TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(lettering::FONTS_WIDE + BETWEEN + RIGHT);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let title = egui::RichText::new(said.browse_fonts)
                    .font(theme::font(16.0, BOLD))
                    .color(colors.text);
                ui.add(egui::Label::new(title).selectable(false));
                ui.add_space(14.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    ui.vertical(|ui| {
                        // (The arrows are the list's, but for the
                        // field of words while the keys are in it.)
                        let wording = ui.memory(|memory| memory.has_focus(words_id()));
                        // The fonts missing letters of the words, as
                        // far as that's found: where the ones left out
                        // are others than they were, the one tried is
                        // brought in sight again.
                        let (found, _) = self.finder.found(&Tried::of(&self.set));
                        let out = found.as_deref().map(left_out);
                        if out.is_some() && out != self.left_out {
                            self.fonts.settle_again();
                            self.left_out = out;
                        }
                        let none = HashMap::new();
                        let lacking = Lacking {
                            fonts: found.as_ref().map_or(&none, |found| &found.fonts),
                            shown: &mut self.showing_lacking,
                        };
                        let tried = self
                            .fonts
                            .contents(ui, &self.set.font, Some(LIST), !wording, Some(lacking));
                        if let Some(family) = tried {
                            lettering::set_font(&mut self.set, &family);
                        }
                    });
                    ui.add_space(BETWEEN);
                    ui.vertical(|ui| {
                        ui.set_width(RIGHT);
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        self.pictured_row(ui, hoop, cloth, thread, unit);
                        self.rows(ui, unit);
                    });
                });
                ui.add_space(16.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let sews = self.pictured().is_some();
                    if widgets::capsule(ui, said.apply, true, sews).clicked() {
                        answer = Some(Answer::Apply(Box::new(self.set.clone())));
                    }
                    if widgets::capsule(ui, said.cancel, false, true).clicked() {
                        answer = Some(Answer::Cancel);
                    }
                });
            });
        if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) || shown.should_close() {
            answer = Some(Answer::Cancel);
        }
        if answer.is_some() {
            self.fonts.shut();
        }
        answer
    }

    /// The picture: the hoop on the table, its cloth squared, and on it
    /// the words in their thread; and under it, what it is in a line.
    fn pictured_row(&mut self, ui: &mut Ui, hoop: (f64, f64), cloth: Option<Color>, thread: Color, unit: Unit) {
        let said = words();
        let colors = theme::palette(ui.ctx());
        let (rect, response) = ui.allocate_exact_size(vec2(RIGHT, PICTURE), Sense::hover());
        let ctx = ui.ctx().clone();
        let shown = self.picture(&ctx, rect.size(), hoop);
        let scale = shown.scale as f32;
        let summary = match &shown.words {
            Some((round, _)) => format!(
                "{} · {} · {}",
                shown.of.set.font,
                said.setting(lettering::height(&shown.of.set), 1, unit),
                said.size(round.width(), round.height(), unit)
            ),
            None => shown.of.set.font.clone(),
        };
        let told = summary.clone();
        response.widget_info(move || WidgetInfo::labeled(egui::accesskit::Role::Image, true, &told));
        if ui.is_rect_visible(rect) {
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, CornerRadius::same(12), colors.table);
            // The hoop, its middle in the picture's: as much of it as
            // there's room for.
            let on_cloth = egui::Rect::from_center_size(rect.center(), vec2(hoop.0 as f32, hoop.1 as f32) * scale);
            let corners = CornerRadius::same((14.0 * scale).clamp(4.0, 28.0) as u8);
            let ground = cloth.map_or(NATURAL, |cloth| Color32::from_rgb(cloth.r, cloth.g, cloth.b));
            painter.rect_filled(on_cloth, corners, ground);
            let within = painter.with_clip_rect(on_cloth.intersect(rect));
            let step = SQUARE as f32 * scale;
            if step >= 4.0 {
                let line = Stroke::new(1.0, Color32::from_black_alpha(14));
                let middle = Stroke::new(1.0, Color32::from_black_alpha(40));
                let reach = |long: f32| (long / 2.0 / step).floor() as i32;
                for k in -reach(on_cloth.width())..=reach(on_cloth.width()) {
                    let x = rect.center().x + k as f32 * step;
                    within.vline(x, on_cloth.y_range(), if k == 0 { middle } else { line });
                }
                for k in -reach(on_cloth.height())..=reach(on_cloth.height()) {
                    let y = rect.center().y + k as f32 * step;
                    within.hline(on_cloth.x_range(), y, if k == 0 { middle } else { line });
                }
            }
            let edge = Stroke::new(1.0, Color32::from_black_alpha(46));
            painter.rect_stroke(on_cloth, corners, edge, StrokeKind::Inside);
            if let Some((_, words)) = &shown.words {
                // (On the screen's own points, for its letters to be
                // sharp.)
                let sharp = shown.of.sharp;
                let on_points = |v: f32| (v * sharp).round() / sharp;
                let at = pos2(on_points(rect.left()), on_points(rect.top()));
                let all = egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                let ink = Color32::from_rgb(thread.r, thread.g, thread.b);
                painter.image(
                    words.id(),
                    egui::Rect::from_min_size(at, words.size_vec2() / sharp),
                    all,
                    ink,
                );
            }
        }
        ui.add_space(6.0);
        let (line, _) = ui.allocate_exact_size(vec2(RIGHT, 18.0), Sense::hover());
        widgets::words_at(
            ui,
            line.left_center(),
            Align2::LEFT_CENTER,
            &summary,
            theme::regular(12.5),
            colors.text_secondary,
        );
        ui.add_space(8.0);
    }

    /// What's set here, top to bottom: the words; bold and slanted; how
    /// tall the capitals are; and the room between the letters, and
    /// (of more than one line) between the lines.
    fn rows(&mut self, ui: &mut Ui, unit: Unit) {
        let said = words();
        self.words_row(ui);
        let room = titled(ui, said.style);
        let mut inside = beside(ui, said.style, room, false);
        let bold = mark(&mut inside, said.bold, self.set.bold, |painter, rect, ink| {
            painter.text(rect.center(), Align2::CENTER_CENTER, "B", theme::font(15.0, BOLD), ink);
        });
        if bold.clicked() {
            self.set.bold = !self.set.bold;
        }
        let italic = mark(&mut inside, said.italic, self.set.italic, |painter, rect, ink| {
            // A serif I, leaning, as the panel has it.
            let pen = Stroke::new(1.6, ink);
            let (middle, lean, half) = (rect.center(), 2.0, 5.5);
            let (head, foot) = (middle + vec2(lean, -half), middle + vec2(-lean, half));
            painter.line_segment([head, foot], pen);
            for end in [head, foot] {
                painter.line_segment([end - vec2(3.0, 0.0), end + vec2(3.0, 0.0)], pen);
            }
        });
        if italic.clicked() {
            self.set.italic = !self.set.italic;
        }
        let tall = lettering::height(&self.set);
        let figure = said.setting(tall, 1, unit);
        if let Some(tall) = slider_row(ui, said.capital_height, tall, lettering::TALL, 3.0..=40.0, 0.5, &figure) {
            lettering::set_height(&mut self.set, tall);
        }
        let apart = self.set.letter_spacing;
        let figure = said.setting(apart, 1, unit);
        let rail = lettering::closest(&self.set)..=lettering::furthest(&self.set);
        if let Some(apart) = slider_row(ui, said.tracking, apart, lettering::TRACKING, rail, 0.1, &figure) {
            self.set.letter_spacing = apart;
        }
        if self.set.text.contains('\n') {
            let apart = lettering::leading(&self.set);
            let figure = format!("{} ×", lettering::fixed(apart, 2));
            if let Some(apart) = slider_row(ui, said.leading, apart, lettering::LEADING, 0.5..=5.0, 0.05, &figure) {
                lettering::set_leading(&mut self.set, apart);
            }
        }
    }

    /// The words: a field of a few lines, with its name at its left.
    fn words_row(&mut self, ui: &mut Ui) {
        let said = words();
        let colors = theme::palette(ui.ctx());
        let font = theme::regular(13.0);
        let line = ui.fonts_mut(|fonts| fonts.row_height(&font));
        let (row, _) = ui.allocate_exact_size(vec2(RIGHT, LINES * line + 16.0), Sense::hover());
        let name = pos2(row.left(), row.top() + 3.0 + (line + 10.0) / 2.0);
        widgets::words_at(
            ui,
            name,
            Align2::LEFT_CENTER,
            said.text,
            theme::regular(12.5),
            colors.text_secondary,
        );
        let field = egui::Rect::from_min_max(
            pos2(row.left() + lettering::TITLE, row.top() + 3.0),
            row.max - vec2(0.0, 3.0),
        );
        let id = words_id();
        let keyed = ui.memory(|memory| memory.has_focus(id));
        let corners = CornerRadius::same(7);
        ui.painter().rect_filled(field, corners, colors.field);
        let edge = if keyed {
            Stroke::new(1.5, colors.accent)
        } else {
            Stroke::new(1.0, colors.divider)
        };
        ui.painter().rect_stroke(field, corners, edge, StrokeKind::Inside);
        let within = egui::UiBuilder::new().max_rect(field.shrink2(vec2(8.0, 5.0)));
        let mut inside = ui.new_child(within);
        let text = &mut self.set.text;
        let output = egui::ScrollArea::vertical()
            .id_salt("font-browser-words")
            .max_height(LINES * line)
            .show(&mut inside, |ui| {
                egui::TextEdit::multiline(text)
                    .id(id)
                    .font(font)
                    .text_color(colors.text)
                    .hint_text(egui::RichText::new(said.your_text).color(colors.text_secondary))
                    .frame(egui::Frame::NONE)
                    .margin(egui::Margin::ZERO)
                    .desired_width(ui.available_width())
                    .desired_rows(LINES as usize)
                    .show(ui)
            })
            .inner;
        let typed = text.clone();
        output.response.response.widget_info(move || {
            // (Told by its name, as the panel's field of words is.)
            let mut told = WidgetInfo::text_edit(true, &typed, &typed, said.your_text);
            told.label = Some(said.text.to_string());
            told
        });
    }
}
