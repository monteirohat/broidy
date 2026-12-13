//! The Gantt chart: the sequence against the time it takes to sew, in a
//! strip under the cloth, as wide as the work area.
//!
//! Down its left side, what the Sequence panel lists, in the order it's
//! sewn: each color block, with its number at the machine and its
//! thread, and under it its objects. Beside each, along a line of time
//! that starts at the first stitch and ends at the last: an object's
//! bar, in its thread, from when it's begun to when it's done, with how
//! long that is; and a block's line, over all its objects. What the
//! machine waits for between them (a cut of the thread, a change of
//! thread, a stop) is a band down the whole chart, since nothing is
//! sewn then, with its sign on the line of time.
//!
//! The times are the engine's ([`broidy_engine::plan::Schedule`]), at
//! the speed the design's time is reckoned at everywhere else
//! ([`crate::document::SPEED`]), so the chart ends where the foot's
//! time does. The whole of the sewing fits the strip's width.
//!
//! A row that's clicked picks its object on the cloth; the rows of
//! what's picked are lit. The strip's top edge is dragged to make it
//! taller or shorter, and the app remembers.

use crate::document::{Document, SPEED};
use crate::icons::{self, Icon};
use crate::pictures;
use crate::sequence;
use crate::settings::Settings;
use crate::theme::{self, BOLD, MEDIUM, SEMIBOLD, faded};
use crate::threads::Thread;
use crate::widgets;
use crate::words::words;
use broidy_engine::model::{Color, ObjectId};
use broidy_engine::plan::{Schedule, SequenceBlock, SequenceStep, Waited};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Layout, Rect, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
    pos2, vec2,
};

/// How tall the strip is until it's dragged, and no shorter than this;
/// and no taller than this share of the room it and the cloth have.
pub const TALL: f32 = 200.0;
pub const SHORTEST: f32 = 112.0;
const SHARE: f32 = 0.6;
/// How tall its head is, the line of time under it, an object's row
/// and a color block's.
const HEAD: f32 = 32.0;
const AXIS: f32 = 22.0;
const ROW: f32 = 24.0;
const BLOCK: f32 = 26.0;
/// How wide the names down its left are, at most; and of the strip's
/// width, no more than this share.
const NAMES: f32 = 220.0;
const NAMES_SHARE: f32 = 0.38;
/// How far the line of time keeps from the chart's left, and the room
/// kept at its right for how long the last bar is.
const BEFORE: f32 = 10.0;
const AFTER: f32 = 64.0;
/// How tall a bar is, and no narrower than this, however short its
/// sewing.
const BAR: f32 = 14.0;
const NARROWEST: f32 = 2.0;
/// The marks along the line of time are no nearer one another than
/// this; and how far apart they can be, seconds.
const APART: f32 = 72.0;
const EVERY: [f64; 14] = [
    1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0, 7200.0,
];
/// How large a wait's sign is, on the line of time.
const SIGN: f32 = 12.0;
/// How near the strip's top edge the pointer takes hold of it.
const EDGE: f32 = 5.0;

/// A time on the line: "0:45", "12:05", "1:02:10".
pub fn clock(seconds: f64) -> String {
    let seconds = seconds.max(0.0).round() as u64;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// How long something takes: "45 s", "1 min 20 s", "3 min", "1 h 05 min".
pub fn lasting(seconds: f64) -> String {
    let seconds = seconds.max(0.0).round() as u64;
    let (hours, minutes, left) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours} h {minutes:02} min")
    } else if minutes > 0 && left > 0 {
        format!("{minutes} min {left} s")
    } else if minutes > 0 {
        format!("{minutes} min")
    } else {
        format!("{left} s")
    }
}

fn paint(color: Color) -> Color32 {
    Color32::from_rgb(color.r, color.g, color.b)
}

/// A row of the chart.
enum Line<'a> {
    /// A color block: when its first object is begun and its last
    /// done; and the object it's over.
    Block(&'a SequenceBlock, Option<(f64, f64)>, ObjectId),
    /// An object, where it comes in the sewing.
    Object(&'a SequenceStep),
}

/// The chart, and what it keeps from one drawing to the next.
#[derive(Default)]
pub struct Gantt {
    /// Which working out of the design's stitches the rows and the
    /// times are of (see [`Document::planned`]).
    planned: Option<u64>,
    steps: Vec<SequenceStep>,
    schedule: Schedule,
    /// How tall the strip is while its top edge is dragged.
    dragged: Option<f32>,
    /// Where each object's bar was drawn last, of those in sight.
    drawn: Vec<(ObjectId, Rect)>,
}

impl Gantt {
    /// Where each object's bar was drawn last, of those in sight: from
    /// the first of its sewing to the last.
    pub fn drawn(&self) -> &[(ObjectId, Rect)] {
        &self.drawn
    }

    /// The times the chart is drawn from.
    pub fn schedule(&self) -> &Schedule {
        &self.schedule
    }

    /// The strip, under the cloth: its head, and under it the names and
    /// the chart. True, once it's asked to be closed.
    pub fn show(&mut self, ui: &mut Ui, document: &mut Document, settings: &mut Settings) -> bool {
        let colors = theme::palette(ui.ctx());
        if self.planned != Some(document.planned()) {
            self.planned = Some(document.planned());
            self.steps = document.plan.sequence(&document.design);
            self.schedule = document.plan.schedule(SPEED);
        }
        let tallest = (ui.available_height() * SHARE).max(SHORTEST);
        let tall = (self.dragged.or(settings.gantt_tall))
            .unwrap_or(TALL)
            .clamp(SHORTEST, tallest);
        let mut close = false;
        egui::Panel::bottom("gantt")
            .exact_size(tall)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(colors.bar))
            .show(ui, |ui| {
                let whole = ui.max_rect();
                ui.painter()
                    .hline(whole.x_range(), whole.top() + 0.5, Stroke::new(1.0, colors.divider));
                // Its top edge, dragged, makes it taller or shorter.
                let edge = Rect::from_min_max(whole.min, pos2(whole.right(), whole.top() + EDGE));
                let held = ui
                    .interact(edge, ui.scope_id().with("edge"), Sense::drag())
                    .on_hover_and_drag_cursor(egui::CursorIcon::ResizeVertical);
                held.widget_info(|| WidgetInfo::labeled(Role::Splitter, true, words().resize_gantt));
                if held.dragged() {
                    let to = self.dragged.unwrap_or(tall) - held.drag_delta().y;
                    self.dragged = Some(to.clamp(SHORTEST, tallest));
                    ui.ctx().request_repaint();
                }
                if held.drag_stopped()
                    && let Some(to) = self.dragged.take()
                {
                    settings.gantt_is_tall(to);
                }
                let head = Rect::from_min_max(whole.min, pos2(whole.right(), whole.top() + HEAD));
                close = self.head(ui, head, document);
                let body = Rect::from_min_max(head.left_bottom(), whole.max);
                self.body(ui, body, document);
            });
        close
    }

    /// The strip's head: what it is, the whole of the sewing in a line
    /// (as the Sequence panel's foot has it), and at its end the button
    /// that closes it. True, once that's pressed.
    fn head(&self, ui: &mut Ui, head: Rect, document: &Document) -> bool {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let within = egui::UiBuilder::new()
            .max_rect(head.shrink2(vec2(12.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center));
        let mut inside = ui.new_child(within);
        let ui = &mut inside;
        ui.spacing_mut().item_spacing.x = 8.0;
        let (sign, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
        icons::paint(ui.painter(), Icon::Gantt, sign, colors.icon());
        ui.label(
            egui::RichText::new(said.gantt_chart)
                .font(theme::font(13.0, SEMIBOLD))
                .color(colors.text),
        );
        if document.stats.stitches > 0 {
            let summary = crate::sequence::summary(document);
            widgets::quiet(ui, summary, 11.0).on_hover_text(said.sewn_at(SPEED));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            widgets::close_button(ui, said.close_gantt).clicked()
        })
        .inner
    }

    /// Under the head: the names down the left, and beside them the
    /// chart, under its line of time. The rows scroll, both sides as
    /// one, once they don't fit; the line of time stays.
    fn body(&mut self, ui: &mut Ui, body: Rect, document: &mut Document) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        self.drawn.clear();
        let line = Stroke::new(1.0, colors.divider);
        ui.painter().hline(body.x_range(), body.top() + 0.5, line);
        if self.steps.is_empty() || self.schedule.seconds <= 0.0 {
            ui.painter().text(
                body.center(),
                Align2::CENTER_CENTER,
                said.nothing_drawn,
                theme::regular(13.0),
                colors.text_secondary,
            );
            return;
        }
        let names = NAMES.min(body.width() * NAMES_SHARE);
        let chart = Rect::from_min_max(pos2(body.left() + names, body.top()), body.max);
        let rows = Rect::from_min_max(pos2(body.left(), body.top() + AXIS), body.max);
        let total = self.schedule.seconds;
        let scale = f64::from((chart.width() - BEFORE - AFTER).max(1.0)) / total;
        let x = |seconds: f64| chart.left() + BEFORE + (seconds * scale) as f32;

        // What the machine waits for: a band down the whole chart. On
        // the line of time over it, at the band's end, its sign, where
        // there's room for one; and hovered, what it waits for and how
        // long.
        let painter = ui.painter().with_clip_rect(chart.intersect(ui.clip_rect()));
        let mut signs: Vec<Rect> = Vec::new();
        for (i, wait) in self.schedule.waits.iter().enumerate() {
            let band = Rect::from_min_max(pos2(x(wait.from), chart.top()), pos2(x(wait.to), chart.bottom()));
            let (share, named, icon) = match wait.kind {
                Waited::Cut => (0.04, said.gantt_cut, Icon::Scissors),
                Waited::Change => (0.08, said.color_change, Icon::Colors),
                Waited::Stop => (0.08, said.stop, Icon::Stops),
            };
            painter.rect_filled(band, CornerRadius::ZERO, faded(colors.text, share));
            let over = Rect::from_min_max(band.min, pos2(band.right(), chart.top() + AXIS));
            if band.width() >= SIGN + 6.0 {
                let sign = Rect::from_center_size(
                    pos2(band.right() - 3.0 - SIGN / 2.0, over.center().y),
                    Vec2::splat(SIGN),
                );
                icons::paint(&painter, icon, sign, colors.text_secondary);
                signs.push(sign.expand(3.0));
            }
            let told = format!("{named} · {}", lasting(wait.to - wait.from));
            ui.interact(over, ui.scope_id().with(("wait", i)), Sense::hover())
                .on_hover_text(told);
        }
        // The line of time: a mark and its time, as far apart as reads
        // well, each with a faint line down the chart.
        let every = (EVERY.iter().copied())
            .find(|every| (every * scale) as f32 >= APART)
            .unwrap_or(EVERY[EVERY.len() - 1]);
        let mut at = 0.0;
        while at <= total {
            let mark = x(at);
            painter.vline(
                mark,
                chart.top()..=chart.bottom(),
                Stroke::new(1.0, faded(colors.divider, 0.6)),
            );
            // (Its time, unless a wait's sign is where it would be.)
            let time = painter.layout_no_wrap(clock(at), theme::regular(10.5), colors.text_secondary);
            let written = Rect::from_min_size(
                pos2(mark + 4.0, chart.top() + (AXIS - time.size().y) / 2.0),
                time.size(),
            );
            if !signs.iter().any(|sign| sign.intersects(written)) {
                painter.galley(written.min, time, colors.text_secondary);
            }
            at += every;
        }
        ui.painter().hline(body.x_range(), rows.top() + 0.5, line);
        ui.painter().vline(chart.left() + 0.5, body.y_range(), line);

        // The rows: a block's, then its objects'.
        let mut lines: Vec<Line<'_>> = Vec::with_capacity(self.steps.len() + 8);
        for (i, step) in self.steps.iter().enumerate() {
            if let Some(block) = &step.block {
                let its = (self.steps[i..].iter())
                    .enumerate()
                    .take_while(|(k, step)| *k == 0 || step.block.is_none())
                    .map(|(_, step)| step.object);
                let mut during: Option<(f64, f64)> = None;
                for object in its {
                    for stretch in self.schedule.stretches.iter().filter(|s| s.object == object) {
                        let (from, to) = during.unwrap_or((stretch.from, stretch.to));
                        during = Some((from.min(stretch.from), to.max(stretch.to)));
                    }
                }
                lines.push(Line::Block(block, during, step.object));
            }
            lines.push(Line::Object(step));
        }
        let within = egui::UiBuilder::new()
            .max_rect(rows)
            .layout(Layout::top_down(Align::Min));
        let mut list = ui.new_child(within);
        list.set_clip_rect(rows.intersect(ui.clip_rect()));
        list.spacing_mut().item_spacing = Vec2::ZERO;
        let mut pick = None;
        let mut drawn = Vec::new();
        egui::ScrollArea::vertical().auto_shrink(false).show(&mut list, |ui| {
            for line in &lines {
                match line {
                    Line::Block(block, during, first) => block_row(ui, block, *first, *during, chart, &x),
                    Line::Object(step) => {
                        let Some(object) = document.design.object(step.object) else {
                            continue;
                        };
                        let stretches: Vec<(f64, f64, Color, usize)> = (self.schedule.stretches.iter())
                            .filter(|stretch| stretch.object == step.object)
                            .map(|stretch| (stretch.from, stretch.to, stretch.color, stretch.stitches))
                            .collect();
                        let picked = document.selection().contains(&step.object);
                        let shown = Shown {
                            number: step.number,
                            name: &object.name,
                            hidden: object.hidden,
                            picked,
                            stretches: &stretches,
                        };
                        let (clicked, bar) = object_row(ui, &shown, chart, &x);
                        if clicked {
                            pick = Some(step.object);
                        }
                        if let Some(bar) = bar {
                            drawn.push((step.object, bar));
                        }
                    }
                }
            }
            ui.add_space(6.0);
        });
        self.drawn = drawn;
        if let Some(object) = pick {
            document.select(&[object]);
        }
    }
}

/// A color block's row: at the left its number at the machine, white
/// on the accent, a dot of its thread and what that's called; in the
/// chart, a line in its thread over all its objects, and after it how
/// long the block takes. A block that isn't sewn, its objects all
/// hidden, has no number, the rest at 40%, and nothing in the chart.
/// (`first`: the object it's over.)
fn block_row(
    ui: &mut Ui,
    block: &SequenceBlock,
    first: ObjectId,
    during: Option<(f64, f64)>,
    chart: Rect,
    x: &dyn Fn(f64) -> f32,
) {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), BLOCK), Sense::hover());
    let number = sequence::number(block);
    let thread = match &block.spool {
        Some(spool) => Thread {
            chart: spool.chart.clone(),
            code: spool.number.clone(),
            name: spool.name.clone(),
            color: block.color,
        },
        None => Thread::of(block.color),
    };
    let title = thread.title();
    let told = ui.interact(rect, ui.scope_id().with(("block", first.0)), Sense::hover());
    told.widget_info(|| {
        let taken = during.map(|(from, to)| lasting(to - from)).unwrap_or_default();
        let stop = if block.stop { said.stop } else { "" };
        let parts = [number.as_deref().unwrap_or(""), title.as_str(), stop, taken.as_str()];
        let all: Vec<&str> = parts.into_iter().filter(|part| !part.is_empty()).collect();
        WidgetInfo::labeled(Role::Label, true, all.join(" · "))
    });
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    let middle = rect.center().y + 2.0;
    let share = if block.sewn { 1.0 } else { pictures::OFF };
    let lead = match number {
        Some(number) => {
            let figures = painter.layout_no_wrap(number, theme::font(11.0, BOLD), colors.on_accent);
            let wide = (figures.size().x + 12.0).max(20.0);
            let capsule = Rect::from_min_size(pos2(rect.left() + 10.0, middle - 9.0), vec2(wide, 18.0));
            painter.rect_filled(capsule, CornerRadius::same(9), colors.accent);
            painter.galley(capsule.center() - figures.size() / 2.0, figures, colors.on_accent);
            capsule.right() + 7.0
        }
        None => rect.left() + 10.0,
    };
    let dot = pos2(lead + 6.0, middle);
    painter.circle_filled(dot, 6.0, faded(paint(block.color), share));
    painter.circle_stroke(dot, 5.5, Stroke::new(1.0, faded(Color32::from_black_alpha(46), share)));
    let from = dot.x + 6.0 + 7.0;
    let room = (chart.left() - 8.0 - from).max(0.0);
    let ink = faded(colors.text, share);
    let name = widgets::fitted(ui, &title, theme::font(12.5, SEMIBOLD), ink, room);
    painter.galley(pos2(from, middle - name.size().y / 2.0), name, ink);

    // In the chart: a line over all the block sews, an end turned down
    // at each side, and how long it takes after it.
    let Some((began, done)) = during else {
        return;
    };
    let painter = painter.with_clip_rect(chart.intersect(ui.clip_rect()));
    let (left, right) = (x(began), x(done).max(x(began) + NARROWEST));
    let ink = paint(block.color);
    let over = Rect::from_min_max(pos2(left, middle - 2.0), pos2(right, middle + 2.0));
    painter.rect_filled(over, CornerRadius::same(2), ink);
    painter.rect_stroke(
        over,
        CornerRadius::same(2),
        Stroke::new(1.0, Color32::from_black_alpha(46)),
        StrokeKind::Inside,
    );
    painter.text(
        pos2(right + 6.0, middle),
        Align2::LEFT_CENTER,
        lasting(done - began),
        theme::font(10.5, MEDIUM),
        colors.text,
    );
}

/// What an object's row shows.
struct Shown<'a> {
    number: usize,
    name: &'a str,
    hidden: bool,
    picked: bool,
    /// Its stretches of sewing: from when to when, in which thread, and
    /// how many stitches.
    stretches: &'a [(f64, f64, Color, usize)],
}

/// An object's row: at the left where it comes in the sewing and its
/// name; in the chart a bar for each stretch of its sewing, in that
/// stretch's thread, and after the last how long they take. Lit while
/// it's picked. Whether it was clicked, and where its bars are, the
/// first to the last, if it has any.
fn object_row(ui: &mut Ui, shown: &Shown<'_>, chart: Rect, x: &dyn Fn(f64) -> f32) -> (bool, Option<Rect>) {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let (rect, pressed) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let span = (shown.stretches.first()).zip(shown.stretches.last());
    let during = span.map(|(first, last)| (first.0, last.1));
    let stitches: usize = shown.stretches.iter().map(|stretch| stretch.3).sum();
    let sewing: f64 = shown.stretches.iter().map(|stretch| stretch.1 - stretch.0).sum();
    let label = match during {
        Some((from, to)) => format!("{}, {}–{}", shown.name, clock(from), clock(to)),
        None => shown.name.to_string(),
    };
    pressed.widget_info(|| WidgetInfo::selected(Role::Button, true, shown.picked, &label));
    let pressed = match during {
        Some((from, to)) => pressed.on_hover_text(format!(
            "{}\n{} – {} · {} · {}",
            shown.name,
            clock(from),
            clock(to),
            lasting(sewing),
            said.stitches(stitches)
        )),
        None => pressed,
    };
    let bars = during.map(|(from, to)| {
        Rect::from_min_max(
            pos2(x(from), rect.center().y - BAR / 2.0),
            pos2(x(to).max(x(from) + NARROWEST), rect.center().y + BAR / 2.0),
        )
    });
    if !ui.is_rect_visible(rect) {
        return (pressed.clicked(), None);
    }
    let painter = ui.painter();
    if shown.picked {
        painter.rect_filled(rect, CornerRadius::ZERO, colors.accent_wash_soft());
    } else if pressed.hovered() {
        painter.rect_filled(rect, CornerRadius::ZERO, colors.quiet_fill());
    }
    let share = if shown.hidden || during.is_none() { 0.45 } else { 1.0 };
    let middle = rect.center().y;
    painter.text(
        pos2(rect.left() + 30.0, middle),
        Align2::RIGHT_CENTER,
        shown.number.to_string(),
        theme::regular(11.0),
        faded(colors.text_secondary, share),
    );
    let from = rect.left() + 38.0;
    let room = (chart.left() - 8.0 - from).max(0.0);
    let ink = faded(colors.text, share);
    let name = widgets::fitted(ui, shown.name, theme::regular(12.5), ink, room);
    painter.galley(pos2(from, middle - name.size().y / 2.0), name, ink);

    let painter = painter.with_clip_rect(chart.intersect(ui.clip_rect()));
    for (from, to, color, _) in shown.stretches {
        let bar = Rect::from_min_max(
            pos2(x(*from), middle - BAR / 2.0),
            pos2(x(*to).max(x(*from) + NARROWEST), middle + BAR / 2.0),
        );
        let corner = CornerRadius::same(if bar.width() >= 6.0 { 3 } else { 1 });
        painter.rect_filled(bar, corner, paint(*color));
        painter.rect_stroke(
            bar,
            corner,
            Stroke::new(1.0, Color32::from_black_alpha(46)),
            StrokeKind::Inside,
        );
    }
    if let Some(bars) = bars {
        painter.text(
            pos2(bars.right() + 6.0, middle),
            Align2::LEFT_CENTER,
            lasting(sewing),
            theme::regular(10.5),
            colors.text_secondary,
        );
    }
    (pressed.clicked(), bars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_said_as_a_clock_has_it_and_as_long_as_it_lasts() {
        assert_eq!(
            [clock(0.0), clock(45.4), clock(725.0), clock(3730.0)],
            ["0:00", "0:45", "12:05", "1:02:10"]
        );
        assert_eq!(
            [
                lasting(0.4),
                lasting(45.0),
                lasting(80.0),
                lasting(180.0),
                lasting(3900.0)
            ],
            ["0 s", "45 s", "1 min 20 s", "3 min", "1 h 05 min"]
        );
    }
}
