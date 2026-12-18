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
//! time does. The whole of the sewing fits the strip's width, until its
//! time is zoomed about the pointer (⌘ or Control and the wheel, or a
//! pinch) as near as a stitch, and then it's moved along by a sideways
//! scroll; its head says how near, and fits the whole again.
//!
//! While the player is open, its needle is a line down the chart at the
//! time the stitch it's at is sewn ([`Schedule::when_sewn`]); zoomed in,
//! the chart goes along with it while it's in sight.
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
/// this; and how far apart they can be, seconds: from a tenth of a
/// second, a stitch's time at the speed the times are reckoned at
/// ([`SPEED`]), to two hours.
const APART: f32 = 72.0;
const EVERY: [f64; 17] = [
    0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0, 7200.0,
];
/// As near as its time is looked at, points a second: its finest marks
/// (a stitch's time) as near as marks may be, a mark at every stitch.
/// Nothing on the chart is finer than a stitch to look at nearer.
const NEAREST: f64 = APART as f64 / EVERY[0];
/// Of the line of time in sight, how far in from the side it went out
/// by the needle is had, as the chart goes along with it.
const KEPT_IN: f64 = 0.1;
/// How wide the player's needle is, and its head on the line of time.
const NEEDLE: f32 = 2.0;
const NEEDLE_HEAD: Vec2 = vec2(10.0, 7.0);
/// How large a wait's sign is, on the line of time.
const SIGN: f32 = 12.0;
/// How near the strip's top edge the pointer takes hold of it.
const EDGE: f32 = 5.0;

/// How far apart the marks along the line of time are, seconds, where
/// it's `a_second` points a second: as near as they can be, and no
/// nearer than [`APART`]; at the most, two hours.
pub fn mark_every(a_second: f64) -> f64 {
    (EVERY.iter().copied())
        .find(|every| every * a_second >= f64::from(APART) - 1e-6)
        .unwrap_or(EVERY[EVERY.len() - 1])
}

/// A mark's time along the line of time: as a clock has it; and where
/// marks are less than a second apart (`every`), with its tenth after
/// the seconds, in the language's own `point` ("0:45.5", "1:02:10,2").
pub fn mark(seconds: f64, every: f64, point: char) -> String {
    if every >= 1.0 {
        return clock(seconds);
    }
    let tenths = (seconds.max(0.0) * 10.0).round() as u64;
    format!("{}{point}{}", clock((tenths / 10) as f64), tenths % 10)
}

/// How near the chart's time is looked at: so many times nearer than
/// the whole of the sewing fitting it (one: it fits), and the time its
/// line of time begins at, 10 in from the chart's left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zoom {
    pub times: f64,
    pub from: f64,
}

impl Default for Zoom {
    fn default() -> Zoom {
        Zoom { times: 1.0, from: 0.0 }
    }
}

/// The line of time as it's drawn: where a time is across the screen,
/// and what time is where.
#[derive(Clone, Copy, Debug)]
struct Along {
    /// Where it begins, across the screen, and the time there.
    start: f32,
    from: f64,
    /// Points a second.
    a_second: f64,
}

impl Along {
    fn x(&self, seconds: f64) -> f32 {
        self.start + ((seconds - self.from) * self.a_second) as f32
    }

    fn time(&self, x: f32) -> f64 {
        self.from + f64::from(x - self.start) / self.a_second
    }
}

impl Zoom {
    /// As near as `total` seconds along a line of time `track` long can
    /// be looked at: [`NEAREST`]; or the whole, where that's nearer.
    fn most(total: f64, track: f32) -> f64 {
        (NEAREST * total / f64::from(track.max(1.0))).max(1.0)
    }

    /// Kept within what can be: no further out than the whole, no
    /// further in than [`Zoom::most`]; begun no earlier than the first
    /// stitch, nor so late that the last comes before the line's end.
    fn kept(self, total: f64, track: f32) -> Zoom {
        let times = if self.times.is_finite() { self.times } else { 1.0 };
        let times = times.clamp(1.0, Zoom::most(total, track));
        let latest = (total - total / times).max(0.0);
        let from = if self.from.is_finite() { self.from } else { 0.0 };
        Zoom {
            times,
            from: from.clamp(0.0, latest),
        }
    }

    /// The line of time looked at so: begun at `start` across the
    /// screen and `track` long, for `total` seconds of sewing.
    fn along(self, start: f32, track: f32, total: f64) -> Along {
        Along {
            start,
            from: self.from,
            a_second: f64::from(track.max(1.0)) / total * self.times,
        }
    }

    /// `factor` times as near (further, under one) about `at` across
    /// the screen: the time there stays there, as far as it's kept
    /// within what can be.
    fn about(self, factor: f64, at: f32, start: f32, track: f32, total: f64) -> Zoom {
        let there = self.along(start, track, total).time(at);
        let times = Zoom {
            times: self.times * factor,
            ..self
        }
        .kept(total, track)
        .times;
        let a_second = f64::from(track.max(1.0)) / total * times;
        let from = there - f64::from(at - start) / a_second;
        Zoom { times, from }.kept(total, track)
    }

    /// Moved along by `by` across the screen: what's drawn goes that
    /// way, so earlier times come into sight going right and later ones
    /// going left.
    fn moved(self, by: f32, track: f32, total: f64) -> Zoom {
        let a_second = f64::from(track.max(1.0)) / total * self.times;
        let from = self.from - f64::from(by) / a_second;
        Zoom { from, ..self }.kept(total, track)
    }

    /// The needle gone on to `now` from `was` (seconds; none: it's only
    /// now shown): gone out of `sight` from in it, or shown out of it,
    /// the chart goes along to have it a tenth of the way in from the
    /// side it went out by. One that was out of sight already, the chart
    /// having been moved along or zoomed away from it, is left so.
    fn following(self, was: Option<f64>, now: f64, sight: (f64, f64), total: f64, track: f32) -> Zoom {
        let seen = |time: f64| (sight.0..=sight.1).contains(&time);
        if seen(now) || was.is_some_and(|was| !seen(was)) {
            return self;
        }
        let span = total / self.times;
        let from = if now > sight.1 {
            now - span * KEPT_IN
        } else {
            now - span * (1.0 - KEPT_IN)
        };
        Zoom { from, ..self }.kept(total, track)
    }
}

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
    /// How near its time is looked at. (Not remembered: it's the whole
    /// each time the app opens.)
    zoom: Zoom,
    /// Its line of time as it was drawn last; and the marks along it,
    /// each one's time and where it is across.
    along: Option<Along>,
    marks: Vec<(f64, f32)>,
    /// The player's needle as it was drawn last: how many needle points
    /// it had sewn, when that is, and where it is across.
    needle: Option<(usize, f64, f32)>,
}

impl Gantt {
    /// How many times nearer than the whole its time is looked at.
    pub fn zoom(&self) -> f64 {
        self.zoom.times
    }

    /// The marks along its line of time as they were drawn last: each
    /// one's time, seconds, and where it is across the screen.
    pub fn marks(&self) -> &[(f64, f32)] {
        &self.marks
    }

    /// The time at a place across the screen, along its line of time as
    /// it was drawn last.
    pub fn time_at(&self, x: f32) -> Option<f64> {
        self.along.map(|along| along.time(x))
    }

    /// The player's needle as it was drawn last: its time, and where it
    /// is across the screen (out of sight, perhaps). None while the
    /// player is shut.
    pub fn needle(&self) -> Option<(f64, f32)> {
        self.needle.map(|(_, when, across)| (when, across))
    }

    /// Where each object's bar was drawn last, of those in sight: from
    /// the first of its sewing to the last (zoomed in, past the chart's
    /// edges, perhaps, where it's cut off).
    pub fn drawn(&self) -> &[(ObjectId, Rect)] {
        &self.drawn
    }

    /// The times the chart is drawn from.
    pub fn schedule(&self) -> &Schedule {
        &self.schedule
    }

    /// The strip, under the cloth: its head, and under it the names and
    /// the chart, with the player's needle on it where it's sewn
    /// `needle` needle points, while it's open. True, once it's asked to
    /// be closed.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        document: &mut Document,
        settings: &mut Settings,
        needle: Option<usize>,
    ) -> bool {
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
                self.body(ui, body, document, needle);
            });
        close
    }

    /// The strip's head: what it is, the whole of the sewing in a line
    /// (as the Sequence panel's foot has it), and at its end the button
    /// that closes it; before that, while its time is zoomed, how near,
    /// and the button that fits the whole again. True, once the one that
    /// closes it is pressed.
    fn head(&mut self, ui: &mut Ui, head: Rect, document: &Document) -> bool {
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
            let close = widgets::close_button(ui, said.close_gantt).clicked();
            if self.zoom.times > 1.0 {
                if widgets::icon_button(ui, Icon::FitHoop, said.fit_gantt, 24.0).clicked() {
                    self.zoom = Zoom::default();
                    ui.ctx().request_repaint();
                }
                let places = if self.zoom.times < 10.0 { 1 } else { 0 };
                let near = format!("{}×", said.figure(self.zoom.times, places));
                widgets::quiet(ui, near, 11.0).on_hover_text(said.zoom);
            }
            close
        })
        .inner
    }

    /// Under the head: the names down the left, and beside them the
    /// chart, under its line of time. The rows scroll, both sides as
    /// one, once they don't fit; the line of time stays. Over the
    /// chart, its time is zoomed about the pointer (⌘ or Control and
    /// the wheel, or a pinch) and, zoomed, moved along by a sideways
    /// scroll. The player's needle, while it's open, is a line down the
    /// whole of it, followed while it's in sight.
    fn body(&mut self, ui: &mut Ui, body: Rect, document: &mut Document, needle: Option<usize>) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        self.drawn.clear();
        self.marks.clear();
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
            (self.along, self.needle) = (None, None);
            return;
        }
        let names = NAMES.min(body.width() * NAMES_SHARE);
        let chart = Rect::from_min_max(pos2(body.left() + names, body.top()), body.max);
        let rows = Rect::from_min_max(pos2(body.left(), body.top() + AXIS), body.max);
        let total = self.schedule.seconds;
        let (start, track) = (chart.left() + BEFORE, chart.width() - BEFORE - AFTER);
        // (A design changed, or the strip's width, it's kept within.)
        self.zoom = self.zoom.kept(total, track);
        if ui.rect_contains_pointer(chart)
            && let Some(pointer) = ui.input(|input| input.pointer.hover_pos())
        {
            let (pinch, scroll) = ui.input(|input| (input.zoom_delta(), input.smooth_scroll_delta()));
            if pinch != 1.0 {
                self.zoom = (self.zoom).about(f64::from(pinch), pointer.x, start, track, total);
                ui.ctx().request_repaint();
            }
            // (A scroll more sideways than up and down is the chart's;
            // the rows have the rest.)
            if scroll.x != 0.0 && scroll.x.abs() > scroll.y.abs() {
                self.zoom = self.zoom.moved(scroll.x, track, total);
                ui.input_mut(|input| input.smooth_scroll_delta.x = 0.0);
                ui.ctx().request_repaint();
            }
        }
        // The needle, gone out of sight, is followed (see
        // `Zoom::following`).
        if let Some(sewn) = needle {
            let along = self.zoom.along(start, track, total);
            let sight = (along.time(chart.left()), along.time(chart.right()));
            let was = self.needle.map(|(sewn, ..)| self.schedule.when_sewn(sewn));
            let now = self.schedule.when_sewn(sewn);
            self.zoom = self.zoom.following(was, now, sight, total, track);
        }
        let along = self.zoom.along(start, track, total);
        self.along = Some(along);
        let x = |seconds: f64| along.x(seconds);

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
            // (Hovered where it's in sight: zoomed, it may be no more
            // than part of it, or none.)
            let over = over.intersect(chart);
            if over.is_positive() {
                let told = format!("{named} · {}", lasting(wait.to - wait.from));
                ui.interact(over, ui.scope_id().with(("wait", i)), Sense::hover())
                    .on_hover_text(told);
            }
        }
        // The line of time: a mark and its time, as far apart as reads
        // well, each with a faint line down the chart; those in sight,
        // from the one before its left edge.
        let every = mark_every(along.a_second);
        let point = said.decimal_point();
        let first = (along.time(chart.left()).max(0.0) / every).floor() as u64;
        let last = (along.time(chart.right()).min(total) / every + 1e-9).floor() as u64;
        for k in first..=last {
            let at = k as f64 * every;
            let across = x(at);
            self.marks.push((at, across));
            painter.vline(
                across,
                chart.top()..=chart.bottom(),
                Stroke::new(1.0, faded(colors.divider, 0.6)),
            );
            // (Its time, unless a wait's sign is where it would be.)
            let time = painter.layout_no_wrap(mark(at, every, point), theme::regular(10.5), colors.text_secondary);
            let written = Rect::from_min_size(
                pos2(across + 4.0, chart.top() + (AXIS - time.size().y) / 2.0),
                time.size(),
            );
            if !signs.iter().any(|sign| sign.intersects(written)) {
                painter.galley(written.min, time, colors.text_secondary);
            }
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

        // The player's needle: a line in the accent down the whole chart,
        // over the rows, with its head on the line of time, at the time
        // the stitch it's at is sewn.
        self.needle = needle.map(|sewn| {
            let when = self.schedule.when_sewn(sewn);
            (sewn, when, x(when))
        });
        if let Some((_, _, across)) = self.needle {
            let painter = ui.painter().with_clip_rect(chart.intersect(ui.clip_rect()));
            let top = chart.top() + 1.0;
            painter.vline(across, top..=chart.bottom(), Stroke::new(NEEDLE, colors.accent));
            let half = NEEDLE_HEAD.x / 2.0;
            let head = vec![
                pos2(across - half, top),
                pos2(across + half, top),
                pos2(across, top + NEEDLE_HEAD.y),
            ];
            painter.add(egui::Shape::convex_polygon(head, colors.accent, Stroke::NONE));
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

    #[test]
    fn marks_are_finer_the_nearer_the_time_is_looked_at_and_never_nearer_than_they_read() {
        // So many points a second: the marks as near as they can be, and
        // no nearer than 72.
        let every = [0.001, 1.0, 1.2, 14.4, 71.0, 72.0, 144.0, 360.0, 400.0, 720.0, 5000.0];
        assert_eq!(
            every.map(mark_every),
            [7200.0, 120.0, 60.0, 5.0, 2.0, 1.0, 0.5, 0.2, 0.2, 0.1, 0.1]
        );
        for a_second in [0.5, 3.0, 29.0, 100.0, 333.0, 719.0, 720.0] {
            assert!(mark_every(a_second) * a_second >= f64::from(APART) - 1e-6, "{a_second}");
        }
        // The finest is a stitch's time at the speed the chart's times
        // are reckoned at: the nearest anything on it comes.
        assert_eq!(EVERY[0], 60.0 / SPEED);
        // A mark's time as a clock has it; and where they're less than a
        // second apart, with its tenth, in the language's own point.
        assert_eq!(
            [
                mark(45.0, 1.0, '.'),
                mark(45.0, 0.5, '.'),
                mark(45.5, 0.5, '.'),
                mark(0.1 + 0.2, 0.1, '.'),
                mark(3730.2, 0.2, ','),
                mark(59.96, 0.1, '.'),
            ],
            ["0:45", "0:45.0", "0:45.5", "0:00.3", "1:02:10,2", "1:00.0"]
        );
    }

    #[test]
    fn zoomed_about_a_place_the_time_there_stays_there() {
        // A line of time begun at 110 and 500 long, for 100 seconds: 5
        // points a second, the whole of it.
        let (start, track, total) = (110.0, 500.0, 100.0);
        let whole = Zoom::default();
        let along = whole.along(start, track, total);
        assert_eq!((along.x(0.0), along.x(100.0)), (110.0, 610.0));
        assert_eq!(along.time(360.0), 50.0);
        // Four times nearer about 360: 50 seconds are still there, at 20
        // points a second.
        let near = whole.about(4.0, 360.0, start, track, total);
        assert_eq!(near.times, 4.0);
        let along = near.along(start, track, total);
        assert!((along.time(360.0) - 50.0).abs() < 1e-9);
        assert!((along.x(51.0) - 380.0).abs() < 1e-3);
        // About another place, nearer again: the time there stays there.
        let at = along.time(200.0);
        let nearer = near.about(1.5, 200.0, start, track, total);
        assert!((nearer.along(start, track, total).time(200.0) - at).abs() < 1e-9);
        assert_eq!(nearer.times, 6.0);
        // No further out than the whole, from the first stitch.
        assert_eq!(near.about(0.1, 360.0, start, track, total), whole);
        // No further in than a tenth of a second as wide as marks are
        // apart: 720 points a second, 144 times the whole here.
        let most = whole.about(1e6, 360.0, start, track, total);
        assert!((most.times - 144.0).abs() < 1e-9);
        assert!((most.along(start, track, total).time(360.0) - 50.0).abs() < 1e-9);
        // A design sewn in less time than that fits has no nearer.
        assert_eq!(whole.about(8.0, 360.0, start, track, 0.5).times, 1.0);
        // Near either end, it begins no earlier than the first stitch and
        // ends no later than the last.
        let early = whole.about(4.0, 100.0, start, track, total);
        assert_eq!(early.from, 0.0);
        let late = whole.about(4.0, 640.0, start, track, total);
        assert!((late.from - 75.0).abs() < 1e-9);

        // Moved along: what's drawn goes left, so later times are in sight,
        // 100 points being 5 seconds at 20 a second; no further than the
        // ends.
        let moved = near.moved(-100.0, track, total);
        assert!((moved.from - (near.from + 5.0)).abs() < 1e-9);
        assert!((near.moved(-1e5, track, total).from - 75.0).abs() < 1e-9);
        assert_eq!(near.moved(1e5, track, total).from, 0.0);
        assert_eq!(whole.moved(-100.0, track, total), whole);
        // A design that changed, shorter now: kept within it.
        let shorter = Zoom { times: 4.0, from: 70.0 }.kept(40.0, track);
        assert_eq!(shorter, Zoom { times: 4.0, from: 30.0 });
    }

    #[test]
    fn a_needle_in_sight_is_kept_in_sight_and_one_moved_out_of_it_is_left() {
        let (track, total) = (500.0, 100.0);
        // 25 seconds on the line of time, from 20: in sight from 19.5 to
        // 48.2 with what's kept either side of it.
        let near = Zoom { times: 4.0, from: 20.0 };
        let sight = (19.5, 48.2);
        // Gone on out of sight: the chart goes along to have it a tenth of
        // the way in.
        let on = near.following(Some(47.0), 49.0, sight, total, track);
        assert!((on.from - 46.5).abs() < 1e-9, "{on:?}");
        assert_eq!(on.times, 4.0);
        // Gone back: a tenth of the way in from the other side, no
        // earlier than the first stitch.
        let later = Zoom { times: 4.0, from: 60.0 };
        let back = later.following(Some(70.0), 40.0, (59.5, 88.2), total, track);
        assert!((back.from - 17.5).abs() < 1e-9, "{back:?}");
        assert_eq!(near.following(Some(30.0), 12.0, sight, total, track).from, 0.0);
        // In sight still, or where it was: nothing moves.
        assert_eq!(near.following(Some(30.0), 31.0, sight, total, track), near);
        assert_eq!(near.following(Some(49.0), 49.0, sight, total, track), near);
        // Out of sight before (moved out of it on purpose): left out of it.
        assert_eq!(near.following(Some(60.0), 61.0, sight, total, track), near);
        assert_eq!(near.following(Some(5.0), 70.0, sight, total, track), near);
        // Only now come (the player opened), out of sight: in sight.
        let come = near.following(None, 80.0, sight, total, track);
        assert!((come.from - 75.0).abs() < 1e-9, "{come:?}");
        assert_eq!(near.following(None, 30.0, sight, total, track), near);
    }
}
