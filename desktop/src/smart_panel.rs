//! What the settings of a smart object picked are made of in the Stitch
//! panel, an eye's or a flower's: sections whose heads fold them shut
//! and open again, a part's switched on and off by a switch beside its
//! head; and a part's thread, a dab of its color with its name, which
//! opens the threads to choose another from.

use crate::icons::{self, Icon};
use crate::settings::Settings;
use crate::stitch::{beside, rule, titled};
use crate::theme::{self, SEMIBOLD};
use crate::thread_picker::{Chosen, ThreadPicker};
use crate::threads::Thread;
use crate::tools::Asked;
use crate::widgets;
use crate::words::words;
use broidy_engine::model::Strand;
use eframe::egui::{Align2, Color32, CornerRadius, Rect, Role, Sense, Stroke, Ui, Vec2, WidgetInfo, pos2, vec2};
use std::fmt::Debug;

/// How tall a section's head is, and the dab of a part's thread across.
const HEAD: f32 = 30.0;
const DAB: f32 = 30.0;

/// A section's head: a line over it, then an arrow and its name, which
/// fold it shut and open it again (`shut`: the sections folded shut, by
/// what they go by); and, of a part that's sewn or not, a switch at the
/// right that says which. Gives whether what's in it shows, and what the
/// switch is switched to, when it is.
pub(crate) fn section(
    ui: &mut Ui,
    shut: &mut Vec<&'static str>,
    key: &'static str,
    title: &str,
    switch: Option<bool>,
) -> (bool, Option<bool>) {
    let colors = theme::palette(ui.ctx());
    ui.add_space(4.0);
    rule(ui);
    ui.add_space(2.0);
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEAD), Sense::hover());
    let room = if switch.is_some() { 48.0 } else { 0.0 };
    let fold = Rect::from_min_max(row.min, pos2(row.right() - room, row.bottom()));
    let response = ui.interact(fold, ui.scope_id().with(("smart-section", key)), Sense::click());
    let mut open = !shut.contains(&key);
    let named = title.to_string();
    response.widget_info(move || WidgetInfo::selected(Role::Button, true, open, &named));
    if response.clicked() {
        if open {
            shut.push(key);
        } else {
            shut.retain(|each| *each != key);
        }
        open = !open;
    }
    if ui.is_rect_visible(row) {
        if response.hovered() || response.has_focus() {
            ui.painter()
                .rect_filled(fold, CornerRadius::same(6), colors.quiet_fill());
        }
        let arrow = if open { Icon::Opened } else { Icon::Shut };
        let at = Rect::from_center_size(pos2(row.left() + 9.0, row.center().y), Vec2::splat(14.0));
        icons::paint(ui.painter(), arrow, at, colors.icon());
        let name = theme::font(12.5, SEMIBOLD);
        widgets::words_at(
            ui,
            pos2(row.left() + 22.0, row.center().y),
            Align2::LEFT_CENTER,
            title,
            name,
            colors.text,
        );
    }
    let mut switched = None;
    if let Some(on) = switch {
        let mut inside = beside(ui, title, row, true);
        if widgets::switch(&mut inside, title, on).clicked() {
            switched = Some(!on);
        }
    }
    (open, switched)
}

/// The threads a part's thread is chosen from, and the part `K` they're
/// open for; the part a color of the person's own was asked for, until
/// that's answered; and what was asked for that the app does.
pub(crate) struct Coloring<K> {
    threads: ThreadPicker,
    open_for: Option<K>,
    awaited: Option<K>,
    asked: Option<Asked>,
}

impl<K> Default for Coloring<K> {
    fn default() -> Self {
        Coloring {
            threads: ThreadPicker::default(),
            open_for: None,
            awaited: None,
            asked: None,
        }
    }
}

impl<K: Copy + PartialEq + Debug> Coloring<K> {
    /// What was asked for that's the app's to do, if anything was.
    pub(crate) fn asked(&mut self) -> Option<Asked> {
        self.asked.take()
    }

    /// The part a color of the person's own was asked for, once: it's
    /// been answered.
    pub(crate) fn awaited(&mut self) -> Option<K> {
        self.awaited.take()
    }

    /// The part the threads are open for, as the settings are shown
    /// again: open only as long as its row shows.
    pub(crate) fn begin(&mut self) -> Option<K> {
        self.open_for.take()
    }

    /// A part's thread, `strand`: a dab of its color with what it's
    /// called, which opens the threads to choose another from. `open`:
    /// the part they were open for. Gives the thread chosen, when one is.
    pub(crate) fn row(
        &mut self,
        ui: &mut Ui,
        settings: &mut Settings,
        which: K,
        strand: &Strand,
        open: Option<K>,
    ) -> Option<Strand> {
        self.row_called(ui, settings, words().color, which, strand, open)
    }

    /// A part's thread as [`Coloring::row`] has it, under a title of its
    /// own: a second thread of the part's, the one it shades to.
    pub(crate) fn row_called(
        &mut self,
        ui: &mut Ui,
        settings: &mut Settings,
        title: &str,
        which: K,
        strand: &Strand,
        open: Option<K>,
    ) -> Option<Strand> {
        let colors = theme::palette(ui.ctx());
        let thread = thread_of(strand, settings);
        let room = titled(ui, title);
        let salt = format!("smart-thread-{which:?}");
        let mut inside = beside(ui, &salt, room, false);
        let (dot, dab) = inside.allocate_exact_size(Vec2::splat(DAB), Sense::click());
        let called = format!("{title}: {}", thread.title());
        dab.widget_info(|| WidgetInfo::labeled(Role::Button, true, &called));
        if inside.is_rect_visible(dot) {
            let ground = if dab.is_pointer_button_down_on() {
                colors.pressed_fill()
            } else if dab.hovered() || dab.has_focus() || open == Some(which) {
                colors.quiet_fill()
            } else {
                Color32::TRANSPARENT
            };
            inside.painter().rect_filled(dot, CornerRadius::same(7), ground);
            let color = strand.color;
            inside
                .painter()
                .circle_filled(dot.center(), 10.0, Color32::from_rgb(color.r, color.g, color.b));
            let edge = Stroke::new(1.0, Color32::from_black_alpha(46));
            inside.painter().circle_stroke(dot.center(), 9.5, edge);
            let wide = (room.right() - dot.right() - 8.0).max(0.0);
            let name = widgets::fitted(&inside, &thread.title(), theme::regular(12.5), colors.text, wide);
            let at = pos2(dot.right() + 8.0, dot.center().y - name.size().y / 2.0);
            inside.painter().galley(at, name, colors.text);
        }
        if dab.clicked() && open != Some(which) {
            // (Perhaps while another part's are open: these are shown
            // from the next drawing on, when those are gone.)
            self.threads = ThreadPicker::default();
            self.threads.open(settings);
            self.open_for = Some(which);
            ui.ctx().request_repaint();
            return None;
        }
        if open != Some(which) {
            return None;
        }
        let mut chosen = None;
        match self.threads.show(&dab, &thread, settings) {
            Some(Chosen::Thread(picked)) => {
                settings.used(&picked);
                chosen = Some(Strand {
                    color: picked.color,
                    spool: picked.spool(),
                });
            }
            Some(Chosen::NewColor) => {
                self.awaited = Some(which);
                self.asked = Some(Asked::NewColor);
            }
            Some(Chosen::AddTable) => self.asked = Some(Asked::ColorTable),
            Some(Chosen::ShowTables) => self.asked = Some(Asked::ColorTables),
            None => {}
        }
        if self.threads.is_open() {
            self.open_for = Some(which);
        }
        chosen
    }
}

/// The thread a part is sewn in: its spool's, where it's one; else one
/// chosen lately of its color, or the color alone.
pub(crate) fn thread_of(strand: &Strand, settings: &Settings) -> Thread {
    match &strand.spool {
        Some(spool) => Thread {
            chart: spool.chart.clone(),
            code: spool.number.clone(),
            name: spool.name.clone(),
            color: strand.color,
        },
        None => (settings.recent_threads.iter())
            .find(|thread| thread.color == strand.color && thread.spool().is_none())
            .cloned()
            .unwrap_or_else(|| Thread::of(strand.color)),
    }
}
