//! The player: the design sewn a stitch at a time, to watch.
//!
//! [`Player`] is how far it's got, whether it's sewing on and how fast;
//! [`show`] is its bar, under the cloth in the middle where a tool's
//! settings are otherwise: the threads the design is sewn in, one after
//! another, with where the needle is; back to the first stitch, back
//! and on by a stitch or a thread, play and pause, how far it's got and
//! how fast it sews, the cloth with nothing beside it, a way out; and
//! what else there is to see as it's sewn.

use crate::document::Document;
use crate::icons::{self, Icon};
use crate::settings_bar;
use crate::theme::{self, MEDIUM, faded};
use crate::widgets;
use crate::words::words;
use broidy_engine::model::Color;
use broidy_engine::plan::{Between, Event};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Id, Key, Layout, Modifiers, Rect, Role, Sense, Stroke, StrokeKind, Ui,
    Vec2, WidgetInfo, pos2, vec2,
};
use std::ops::RangeInclusive;

/// What the area of this bar under the cloth goes by: what's in it is
/// told by that, where the screen is listed for a teacher.
pub(crate) const AREA: &str = "player";

/// How slow and how fast it can be set, stitches a second.
pub const SPEEDS: RangeInclusive<f64> = 5.0..=2000.0;
/// It opens at a speed that sews the design in about so many seconds.
const WATCHED_IN: f64 = 15.0;
/// No more time goes by at once than this, seconds: a window that was
/// behind another doesn't find the design all sewn.
const AT_ONCE: f64 = 0.25;

/// How far the bar keeps from the foot of the work area, and from its
/// sides: it's as wide as the cloth's room is, but for that.
const FROM_EDGE: f32 = 16.0;
/// How tall the bar of threads is, and the needle over it.
const TRACK: f32 = 14.0;
const NEEDLE: Vec2 = vec2(4.0, 26.0);
/// A mark over the bar of threads, across; and no more of them than can
/// be told apart.
const MARK: f32 = 14.0;
const MOST_MARKS: usize = 240;
/// A button of the bar, across.
const BUTTON: f32 = 28.0;
/// How wide how far it's got is, at least, and how fast it sews: for
/// the bar not to move as they change.
const COUNT_WIDE: f32 = 92.0;
const SPEED_WIDE: f32 = 50.0;
const SLIDER_WIDE: f32 = 110.0;
/// Each step of the slider is as many times as fast as the last: four
/// of them double it.
const SPEED_STEP: f64 = 0.25;

/// The player, open: how many of the design's needle points it has
/// sewn, whether it's sewing on, and how many stitches a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Player {
    pub at: usize,
    pub on: bool,
    pub speed: f64,
    /// What's sewn of the next stitch.
    part: f64,
}

/// What the player can show besides the stitches, each on or off: on
/// the cloth, the way the needle goes between pieces of thread; on its
/// bar, where the thread is cut, where the machine stops, and where
/// another thread begins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shows {
    pub jumps: bool,
    pub trims: bool,
    pub stops: bool,
    pub colors: bool,
}

impl Player {
    /// The player as it opens on a design of `total` needle points: it
    /// sews it from the first, at a speed that takes about a quarter of
    /// a minute.
    pub fn open(total: usize) -> Player {
        let speed = (total as f64 / WATCHED_IN).clamp(SPEEDS.start() * 4.0, *SPEEDS.end());
        Player {
            at: 0,
            on: total > 0,
            speed,
            part: 0.0,
        }
    }

    /// Plays, or pauses. At the end, it plays again from the start.
    pub fn toggle(&mut self, total: usize) {
        if total == 0 {
            return;
        }
        if !self.on && self.at >= total {
            self.at = 0;
            self.part = 0.0;
        }
        self.on = !self.on;
    }

    /// Time went by, `seconds` of it: so many stitches more are sewn,
    /// at the speed set. At the last, it stops.
    pub fn advance(&mut self, seconds: f64, total: usize) {
        if !self.on {
            return;
        }
        self.part += self.speed * seconds.clamp(0.0, AT_ONCE);
        let whole = self.part as usize;
        self.part -= whole as f64;
        self.at = (self.at + whole).min(total);
        if self.at >= total {
            self.on = false;
        }
    }

    /// Back to the first stitch: sewing on from there, if it was
    /// sewing; waiting there, if it was waiting.
    pub fn restart(&mut self) {
        self.at = 0;
        self.part = 0.0;
    }

    /// The keys, while they're the cloth's: Space plays, or pauses;
    /// the arrows to the left and the right go a stitch back and a
    /// stitch on, as many as they're pressed, and wait there; the arrow
    /// up goes on to where the next thread begins and the arrow down
    /// back to where this one does (from there, to where the one before
    /// it does), as the buttons either side of the count do; and plus
    /// and minus sew faster and slower, a step of the slider each, and
    /// neither stops the sewing nor starts it. (Plus is `=` too, the
    /// key it's on, whether Shift is held or not.)
    pub fn hear(&mut self, ctx: &egui::Context, threads: &[(Color, usize)], total: usize) {
        let pressed = |key: Key| ctx.input_mut(|input| input.count_and_consume_key(Modifiers::NONE, key));
        if pressed(Key::Space) % 2 == 1 {
            self.toggle(total);
        }
        let (back, on) = (pressed(Key::ArrowLeft), pressed(Key::ArrowRight));
        if back + on > 0 {
            self.go_to((self.at + on).saturating_sub(back), total);
        }
        for _ in 0..pressed(Key::ArrowUp) {
            self.next_thread(threads, total);
        }
        for _ in 0..pressed(Key::ArrowDown) {
            self.previous_thread(threads, total);
        }
        let faster = pressed(Key::Plus) + pressed(Key::Equals);
        let slower = pressed(Key::Minus);
        if faster != slower {
            let steps = faster as f64 - slower as f64;
            self.set_speed((self.speed.log2() + steps * SPEED_STEP).exp2());
        }
    }

    /// Goes to needle point `at` of them all, and waits there.
    pub fn go_to(&mut self, at: usize, total: usize) {
        self.at = at.min(total);
        self.on = false;
        self.part = 0.0;
    }

    /// A stitch on, or (less than none) a stitch back; and waits there.
    pub fn step(&mut self, by: isize, total: usize) {
        self.go_to(self.at.saturating_add_signed(by), total);
    }

    /// On to where the next thread begins: the end, in the last.
    pub fn next_thread(&mut self, threads: &[(Color, usize)], total: usize) {
        let mut begins = 0;
        for (_, stitches) in threads {
            begins += stitches;
            if begins > self.at {
                break;
            }
        }
        self.go_to(begins, total);
    }

    /// Back to where the thread being sewn begins; from there, to where
    /// the one before it does.
    pub fn previous_thread(&mut self, threads: &[(Color, usize)], total: usize) {
        let (mut begins, mut before) = (0, 0);
        for (_, stitches) in threads {
            if begins + stitches >= self.at {
                break;
            }
            before = begins;
            begins += stitches;
        }
        // (Right where a thread begins, or in the first: the one before.)
        self.go_to(if begins < self.at { begins } else { before }, total);
    }

    pub fn set_speed(&mut self, speed: f64) {
        self.speed = speed.clamp(*SPEEDS.start(), *SPEEDS.end());
    }

    /// Keeps it within a design that's now `total` needle points.
    pub fn keep_within(&mut self, total: usize) {
        if self.at > total {
            self.go_to(total, total);
        }
    }
}

/// What's asked for in the player's bar that's the window's to do: the
/// player closed; or the tools and the panels put out of the cloth's
/// way, or brought back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    Close,
    HidePanels,
}

/// Shows the player's bar over the foot of the work area (`view`), and
/// does what's asked in it; what's the window's to do, it gives.
/// `clean`: the tools and the panels are out of the cloth's way.
pub(crate) fn show(
    ctx: &egui::Context,
    view: Rect,
    player: &mut Player,
    shows: &mut Shows,
    document: &Document,
    clean: bool,
) -> Option<Asked> {
    if !view.is_positive() {
        return None;
    }
    let colors = theme::palette(ctx);
    let total = document.stats.stitches;
    let threads = document.plan.threads();
    let mut asked = None;
    egui::Area::new(Id::unique(AREA))
        .order(egui::Order::Middle)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(pos2(view.center().x, view.bottom() - FROM_EDGE))
        .constrain_to(view)
        .show(ctx, |ui| {
            let frame = settings_bar::frame(colors);
            // Right across the work area: the threads run the whole of it.
            let wide = (view.width() - 2.0 * FROM_EDGE - frame.total_margin().sum().x).max(0.0);
            frame.show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                ui.set_width(wide);
                marks(ui, &document.events, *shows, total, wide);
                ui.add_space(2.0);
                if let Some(to) = timeline(ui, &threads, player.at, total, wide) {
                    player.go_to(to, total);
                }
                ui.add_space(8.0);
                centered(ui, "player-buttons", wide, BUTTON, |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    asked = controls(ui, player, &threads, total, clean);
                });
                ui.add_space(8.0);
                // What else there is to see as it's sewn, each on or off.
                centered(ui, "player-shows", wide, 26.0, |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let said = words();
                    for (on, icon, name) in [
                        (&mut shows.jumps, Icon::Jumps, said.jump_stitches),
                        (&mut shows.trims, Icon::Scissors, said.trims),
                        (&mut shows.stops, Icon::Stops, said.stops),
                        (&mut shows.colors, Icon::Colors, said.color_changes),
                    ] {
                        if widgets::show_capsule(ui, icon, name, *on).clicked() {
                            *on = !*on;
                        }
                    }
                });
            });
        });
    asked
}

/// Lays `row` out side by side in the middle of a room `wide` across
/// and `tall`: as wide as it was found to be when it was last drawn.
fn centered(ui: &mut Ui, name: &str, wide: f32, tall: f32, row: impl FnOnce(&mut Ui)) {
    let kept = Id::unique((name, "wide"));
    let last = ui.data(|data| data.get_temp::<f32>(kept)).unwrap_or(wide);
    let (room, _) = ui.allocate_exact_size(vec2(wide, tall), Sense::hover());
    let middle = Rect::from_center_size(room.center(), vec2(last.min(wide), tall));
    let within = egui::UiBuilder::new()
        .max_rect(middle)
        .layout(Layout::left_to_right(Align::Center));
    let found = ui.scope_builder(within, row).response.rect.width();
    if (found - last).abs() > 0.5 {
        ui.data_mut(|data| data.insert_temp(kept, found));
        ui.ctx().request_repaint();
    }
}

/// Back to the first stitch, back to the thread before, a stitch back,
/// play or pause, a stitch on, on to the next thread; how far it's got;
/// how fast it sews; the panels hidden, lit while they are (`clean`);
/// and the way out. Gives which of the last two was asked for.
fn controls(ui: &mut Ui, player: &mut Player, threads: &[(Color, usize)], total: usize, clean: bool) -> Option<Asked> {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let at = player.at;
    if widgets::icon_button_when(ui, Icon::BackToStart, said.back_to_start, BUTTON, at > 0).clicked() {
        player.restart();
    }
    if widgets::icon_button_when(ui, Icon::PreviousColor, said.previous_color, BUTTON, at > 0).clicked() {
        player.previous_thread(threads, total);
    }
    if widgets::icon_button_when(ui, Icon::PreviousStitch, said.previous_stitch, BUTTON, at > 0).clicked() {
        player.step(-1, total);
    }
    let (icon, name) = if player.on {
        (Icon::Pause, said.pause)
    } else {
        (Icon::Play, said.play)
    };
    if widgets::icon_button_when(ui, icon, name, BUTTON, total > 0).clicked() {
        player.toggle(total);
    }
    if widgets::icon_button_when(ui, Icon::NextStitch, said.next_stitch, BUTTON, at < total).clicked() {
        player.step(1, total);
    }
    if widgets::icon_button_when(ui, Icon::NextColor, said.next_color, BUTTON, at < total).clicked() {
        player.next_thread(threads, total);
    }

    // How far it's got, of how many: as wide as when it's got them all.
    let figures = theme::font(13.0, MEDIUM);
    let count = |at: usize| format!("{} / {}", said.number(at), said.number(total));
    let painter = ui.painter();
    let most = painter.layout_no_wrap(count(total), figures.clone(), colors.text);
    let (room, response) = ui.allocate_exact_size(vec2((most.size().x + 8.0).max(COUNT_WIDE), BUTTON), Sense::hover());
    let got_to = count(at);
    widgets::words_at(ui, room.center(), Align2::CENTER_CENTER, &got_to, figures, colors.text);
    response.widget_info(move || WidgetInfo::labeled(Role::Label, true, &got_to));

    widgets::rule(ui, 22.0);
    // Slower to the left, faster to the right: each step along it as
    // many times as fast as the last.
    picture(ui, Icon::Slow);
    let mut doubled = player.speed.log2();
    let range = SPEEDS.start().log2()..=SPEEDS.end().log2();
    let fast = said.stitches_a_second(player.speed);
    // (It comes at the speed this design is opened at.)
    let usual = Some(Player::open(total).speed.log2());
    if widgets::slider(
        ui,
        said.speed,
        &mut doubled,
        usual,
        range,
        SPEED_STEP,
        SLIDER_WIDE,
        &fast,
    )
    .changed()
    {
        player.set_speed(doubled.exp2());
    }
    picture(ui, Icon::Fast);
    let (room, _) = ui.allocate_exact_size(vec2(SPEED_WIDE, BUTTON), Sense::hover());
    let a_second = format!("{}/s", said.number(player.speed.round() as usize));
    widgets::words_at(
        ui,
        room.left_center(),
        Align2::LEFT_CENTER,
        &a_second,
        theme::regular(12.0),
        colors.text_secondary,
    );
    widgets::rule(ui, 22.0);
    let hide = widgets::icon_button_chosen(ui, Icon::CleanView, said.hide_panels, BUTTON, clean);
    let close = widgets::icon_button(ui, Icon::Close, said.close_player, BUTTON);
    if close.clicked() {
        Some(Asked::Close)
    } else {
        hide.clicked().then_some(Asked::HidePanels)
    }
}

/// A small picture beside something, in the quieter color.
fn picture(ui: &mut Ui, icon: Icon) {
    let colors = theme::palette(ui.ctx());
    let (room, _) = ui.allocate_exact_size(vec2(14.0, BUTTON), Sense::hover());
    let drawn = Rect::from_center_size(room.center(), Vec2::splat(14.0));
    icons::paint(ui.painter(), icon, drawn, colors.text_secondary);
}

/// What's marked over the bar of threads, of what `shows` has on: after
/// how many stitches, how far aside of that place, and the picture and
/// the name of what happens there. Scissors where the thread is cut, a
/// pause where the machine is stopped, a drop where another thread
/// begins: beside what ended the one before, where that's shown too.
fn marked(events: &[Event], shows: Shows) -> impl Iterator<Item = (usize, f32, Icon, &'static str)> {
    let said = words();
    events.iter().flat_map(move |event| {
        let ends = match event.kind {
            Between::Trim if shows.trims => Some((Icon::Scissors, said.trim)),
            Between::Stop if shows.stops => Some((Icon::Pause, said.stop)),
            _ => None,
        };
        let another = (event.another && shows.colors).then_some((Icon::Drop, said.color_change));
        // (Two at one place, either side of it: what ends the thread,
        // then the next.)
        let aside = if ends.is_some() && another.is_some() {
            MARK / 2.0
        } else {
            0.0
        };
        let ends = ends.map(|(icon, name)| (event.at, -aside, icon, name));
        let another = another.map(|(icon, name)| (event.at, aside, icon, name));
        ends.into_iter().chain(another)
    })
}

/// Where things happen along the bar of threads, each a small picture
/// over the place (see [`marked`]).
fn marks(ui: &mut Ui, events: &[Event], shows: Shows, total: usize, wide: f32) {
    let colors = theme::palette(ui.ctx());
    let (room, _) = ui.allocate_exact_size(vec2(wide, MARK), Sense::hover());
    if total == 0 {
        return;
    }
    for (place, (at, aside, icon, name)) in marked(events, shows).take(MOST_MARKS).enumerate() {
        let along = room.left() + wide * at as f32 / total as f32 + aside;
        let spot = Rect::from_center_size(pos2(along, room.center().y), Vec2::splat(MARK));
        let response = ui.interact(spot, Id::unique(("player-mark", place)), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, name));
        icons::paint(ui.painter(), icon, spot.shrink(1.5), colors.text_secondary);
        response.on_hover_text(name);
    }
}

/// The threads a design is sewn in, side by side, each as long as its
/// stitches are many; faint past where the needle has got to, with a
/// mark there. Pressed, or dragged along, it says where to go; with the
/// keys on it (Tab), the arrows go a stitch back and a stitch on.
fn timeline(ui: &mut Ui, threads: &[(Color, usize)], at: usize, total: usize, wide: f32) -> Option<usize> {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let (room, response) = ui.allocate_exact_size(vec2(wide, NEEDLE.y), Sense::click_and_drag());
    let track = Rect::from_center_size(room.center(), vec2(wide, TRACK));
    let mut to = None;
    if total > 0
        && response.is_pointer_button_down_on()
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let share = ((pointer.x - track.left()) / track.width()).clamp(0.0, 1.0);
        to = Some((total as f32 * share).round() as usize);
    }
    if response.has_focus() {
        // The arrows are the bar's while the keys are on it: they don't
        // take the keys on to the next thing.
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            );
        });
        let pressed = |key: Key| ui.input_mut(|input| input.count_and_consume_key(Modifiers::NONE, key));
        let (back, on) = (pressed(Key::ArrowLeft), pressed(Key::ArrowRight));
        if back + on > 0 {
            to = Some((at + on).saturating_sub(back).min(total));
        }
    }
    let got_to = format!("{}: {} / {}", said.timeline, said.number(at), said.number(total));
    response.widget_info(move || WidgetInfo::slider(true, at as f64, &got_to));

    if !ui.is_rect_visible(room) {
        return to;
    }
    let painter = ui.painter();
    let round = (TRACK / 2.0) as u8;
    let along = |sewn: usize| track.left() + wide * sewn as f32 / total.max(1) as f32;
    // (Round at the ends of the bar, square between one thread and the next.)
    let ends = |first: bool, last: bool| CornerRadius {
        nw: if first { round } else { 0 },
        sw: if first { round } else { 0 },
        ne: if last { round } else { 0 },
        se: if last { round } else { 0 },
    };
    if threads.is_empty() {
        painter.rect_filled(track, ends(true, true), colors.quiet_fill());
    }
    let mut sewn = 0;
    for (place, (thread, stitches)) in threads.iter().enumerate() {
        let from = along(sewn);
        sewn += stitches;
        let last = place + 1 == threads.len();
        let part = Rect::from_min_max(pos2(from, track.top()), pos2(along(sewn), track.bottom()));
        let ink = Color32::from_rgb(thread.r, thread.g, thread.b);
        painter.rect_filled(part, ends(place == 0, last), ink);
        // A line where one thread ends and the next begins.
        if !last {
            painter.vline(part.right() - 0.75, track.y_range(), Stroke::new(1.5, colors.bar));
        }
    }
    let edge = Stroke::new(1.0, faded(colors.text, 0.18));
    painter.rect_stroke(track, ends(true, true), edge, StrokeKind::Inside);
    // What's yet to sew, faint.
    let done = along(at.min(total));
    if done < track.right() {
        let ahead = Rect::from_min_max(pos2(done, track.top()), track.max);
        painter.rect_filled(ahead, ends(at == 0, true), faded(colors.bar, 0.66));
    }
    // The needle.
    let left = (done - NEEDLE.x / 2.0).clamp(track.left(), track.right() - NEEDLE.x);
    let needle = Rect::from_min_size(pos2(left, room.top()), NEEDLE);
    let corners = CornerRadius::same((NEEDLE.x / 2.0) as u8);
    painter.rect_filled(needle, corners, colors.text);
    painter.rect_stroke(needle, corners, Stroke::new(1.0, colors.bar), StrokeKind::Outside);
    if response.has_focus() {
        painter.rect_stroke(
            track.expand(2.0),
            CornerRadius::same(round + 2),
            Stroke::new(2.0, colors.accent),
            StrokeKind::Outside,
        );
    }
    to
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Color = Color::rgb(200, 16, 46);
    const BLUE: Color = Color::rgb(0, 80, 160);

    #[test]
    fn whats_marked_over_the_bar_is_what_happens_of_what_is_shown() {
        use broidy_engine::geom::Point;
        let event = |at: usize, kind: Between, another: bool| Event {
            at,
            kind,
            another,
            from: Point::new(0.0, 0.0),
            to: Point::new(1.0, 0.0),
        };
        let events = [
            event(10, Between::Trim, false),
            event(20, Between::Jump, false),
            event(30, Between::Trim, true),
            event(40, Between::Stop, false),
            event(50, Between::Stop, true),
        ];
        let of = |shows: Shows| -> Vec<(usize, f32, Icon)> {
            (marked(&events, shows).map(|(at, aside, icon, _)| (at, aside, icon))).collect()
        };
        let none = Shows::default();
        // Nothing, with nothing shown; and a jump is never marked.
        assert!(of(none).is_empty());
        assert!(of(Shows { jumps: true, ..none }).is_empty());
        // A cut is a cut and a stop a stop, before another thread as
        // before more of the same.
        let trims = Shows { trims: true, ..none };
        assert_eq!(of(trims), [(10, 0.0, Icon::Scissors), (30, 0.0, Icon::Scissors)]);
        let stops = Shows { stops: true, ..none };
        assert_eq!(of(stops), [(40, 0.0, Icon::Pause), (50, 0.0, Icon::Pause)]);
        // Another thread, whatever ended the one before.
        let colors = Shows { colors: true, ..none };
        assert_eq!(of(colors), [(30, 0.0, Icon::Drop), (50, 0.0, Icon::Drop)]);
        // Both shown at one place: either side of it.
        let half = MARK / 2.0;
        let all = Shows {
            jumps: true,
            trims: true,
            stops: true,
            colors: true,
        };
        assert_eq!(
            of(all),
            [
                (10, 0.0, Icon::Scissors),
                (30, -half, Icon::Scissors),
                (30, half, Icon::Drop),
                (40, 0.0, Icon::Pause),
                (50, -half, Icon::Pause),
                (50, half, Icon::Drop)
            ]
        );
    }

    #[test]
    fn it_opens_sewing_from_the_first_stitch_at_a_speed_to_watch() {
        // About a quarter of a minute for the whole of it.
        let player = Player::open(3000);
        assert_eq!((player.at, player.on, player.speed), (0, true, 200.0));
        // Never slower than a short design is worth, nor faster than it goes.
        assert_eq!(Player::open(30).speed, 20.0);
        assert_eq!(Player::open(900_000).speed, 2000.0);
        // With nothing to sew, it waits.
        assert!(!Player::open(0).on);
    }

    #[test]
    fn time_sews_stitches_at_the_speed_set_and_stops_at_the_last() {
        let mut player = Player::open(100);
        player.set_speed(40.0);
        // A tenth of a second: four stitches. Parts of a stitch add up.
        player.advance(0.1, 100);
        assert_eq!(player.at, 4);
        player.advance(0.0125, 100);
        assert_eq!(player.at, 4);
        player.advance(0.0125, 100);
        assert_eq!(player.at, 5);
        // No more than a quarter of a second at once.
        player.advance(60.0, 100);
        assert_eq!(player.at, 15);
        for _ in 0..40 {
            player.advance(0.25, 100);
        }
        assert_eq!((player.at, player.on), (100, false));
        // At the end, it plays again from the start.
        player.toggle(100);
        assert_eq!((player.at, player.on), (0, true));
        player.toggle(100);
        assert!(!player.on);
        player.advance(0.25, 100);
        assert_eq!(player.at, 0);
        // Paused part way, it plays on from there.
        player.go_to(30, 100);
        player.toggle(100);
        assert_eq!((player.at, player.on), (30, true));
    }

    #[test]
    fn back_at_the_first_stitch_it_sews_on_or_waits_as_it_was() {
        // Sewing, it sews on from the first.
        let mut player = Player::open(100);
        player.set_speed(40.0);
        player.advance(0.2, 100);
        assert_eq!((player.at, player.on), (8, true));
        player.restart();
        assert_eq!((player.at, player.on), (0, true));
        player.advance(0.1, 100);
        assert_eq!(player.at, 4);
        // Waiting, it waits there: and so it does from the last, where
        // it stopped.
        player.go_to(60, 100);
        player.restart();
        assert_eq!((player.at, player.on), (0, false));
        player.go_to(100, 100);
        player.restart();
        assert_eq!((player.at, player.on), (0, false));
        // No part of a stitch is left over from where it was.
        let mut player = Player::open(100);
        player.set_speed(40.0);
        player.advance(0.24, 100);
        player.restart();
        player.advance(0.024, 100);
        assert_eq!(player.at, 0);
    }

    #[test]
    fn it_goes_to_a_stitch_and_waits_there() {
        let mut player = Player::open(100);
        player.go_to(250, 100);
        assert_eq!((player.at, player.on), (100, false));
        player.step(1, 100);
        assert_eq!(player.at, 100);
        player.step(-1, 100);
        assert_eq!(player.at, 99);
        player.go_to(0, 100);
        player.step(-1, 100);
        assert_eq!(player.at, 0);
        // A design that's shorter now than where it had got to.
        player.go_to(80, 100);
        player.keep_within(50);
        assert_eq!(player.at, 50);
    }

    #[test]
    fn it_skips_to_where_a_thread_begins() {
        let threads = [(RED, 10), (BLUE, 20), (RED, 5)];
        let mut player = Player::open(35);
        let mut stops = Vec::new();
        for _ in 0..4 {
            player.next_thread(&threads, 35);
            stops.push(player.at);
        }
        assert_eq!(stops, [10, 30, 35, 35]);
        // Back: to where the thread being sewn begins, then the one before.
        player.go_to(33, 35);
        let mut stops = Vec::new();
        for _ in 0..4 {
            player.previous_thread(&threads, 35);
            stops.push(player.at);
        }
        assert_eq!(stops, [30, 10, 0, 0]);
    }

    #[test]
    fn its_speed_keeps_within_what_it_can_be_set_to() {
        let mut player = Player::open(100);
        player.set_speed(1.0);
        assert_eq!(player.speed, 5.0);
        player.set_speed(1e9);
        assert_eq!(player.speed, 2000.0);
    }
}
