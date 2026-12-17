//! The menu over the cloth: what a click of the secondary button brings
//! up where the pointer is.
//!
//! Over an object it's that object's: one that wasn't picked is picked
//! first, with all it's grouped with, as a click with the arrow picks
//! it, and one of those picked leaves them all picked. The menu has the
//! stitches what's picked can be sewn with, the Stitch panel's kinds a
//! row each with its tile's picture, the one in use checked, and under
//! a line Cut, Copy and Paste, which are the Edit menu's. Over a satin
//! whose joins show (where its columns meet), Add Join and Delete Join
//! are between them: one put in across it where the pointer is, and the
//! one set by hand under the pointer taken away. With an
//! object's stitches being set by hand it's the needle points' menu in
//! its place: a point more before the one under the pointer or after
//! it, that one taken out, the underlay's points shown or not, and
//! Done. Over the cloth where nothing is,
//! it's Paste alone, and what's picked stays as it is.
//!
//! Since 0.3.16, under Paste over an object: Duplicate, as the bar under
//! the cloth makes a copy, and Delete, as the Delete key takes what's
//! picked out; under a line, Group (or, where what's picked is a group,
//! Ungroup) as the Edit menu has it, and Lock and Hide, as a layer's
//! lock and eye in the Layers panel; under a line, the order it's sewn
//! in as it lies on the cloth, a row of four buttons (Bring to Front,
//! Bring Forward, Send Backward, Send to Back); and under a line, the
//! design's own threads, a dab each, the one what's picked is sewn in
//! ringed, one clicked sewing what's picked in it as a thread chosen in
//! the tools' bar does, with Thread color at their right opening the
//! threads to choose from there. Paste from the menu, over an object or
//! the cloth alone, puts the middle of what's pasted where the menu was
//! opened. Locked and hidden objects aren't picked by a click on the
//! cloth, so the menu is never theirs, and has no Unlock or Show.
//!
//! It comes up whatever tool is in hand, but not while the tool is in
//! the middle of something: a line being placed, words being typed, a
//! point or a path waited for. On a Mac a click with Control held is
//! the secondary button's. While it's open the cloth's keys aren't
//! heard, and a press on the cloth closes it and does no more.

use crate::app::{COPY, CUT, PASTE};
use crate::by_hand::MenuAsked;
use crate::canvas::Canvas;
use crate::document::{Document, Stack};
use crate::icons::Icon;
use crate::selection_bar::{GROUP, UNGROUP};
use crate::stitch;
use crate::thread_picker;
use crate::threads::Thread;
use crate::tools::Tool;
use crate::widgets;
use crate::widgets::RowPicture;
use crate::words::words;
use crate::work::joins_set;
use broidy_engine::geom::Point;
use broidy_engine::model::{Color, Join, ObjectId, Spool};
use eframe::egui::os::OperatingSystem;
use eframe::egui::{
    self, Color32, Key, Modifiers, Painter, PointerButton, Rect, Response, Role, Sense, Stroke, Ui, Vec2, WidgetInfo,
    pos2, vec2,
};

/// How wide the menu is over the cloth alone, and over an object or a
/// needle point.
const WIDE: f32 = 200.0;
const OBJECT_WIDE: f32 = 230.0;
/// How thick the lines of a stitch's picture are in its row.
const PICTURE_LINE: f32 = 1.2;
/// The order's buttons, and the threads' row: how tall it is, a dab's
/// place across in it, and how many rows of dabs there are at most.
const BUTTON: f32 = 28.0;
const DAB_ROW: f32 = 28.0;
const DAB: f32 = 26.0;
const DAB_ROWS: usize = 2;

/// What was chosen in the menu that's the app's to do: the Edit menu's
/// commands of the same names, and the thread chosen.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuAsk {
    Cut,
    Copy,
    /// Paste, the middle of what's pasted where the menu was opened, mm
    /// from the hoop's middle.
    Paste(Point),
    Group,
    Ungroup,
    /// What's picked sewn in this thread, as one chosen in the tools'
    /// bar is.
    Thread(Thread),
    /// The threads to choose from, opened as the tools' bar's thread
    /// opens them.
    Threads,
}

/// The joins of the satin a menu was opened over, where they show: whose
/// they are, they as they showed, each with whether it's set by hand,
/// the one put in where the pointer was if there can be one, and which
/// of them was under the pointer.
#[derive(Clone)]
struct JoinsThere {
    id: ObjectId,
    shown: Vec<(Join, bool)>,
    put: Option<Join>,
    under: Option<usize>,
}

/// What was chosen in the menu of the joins.
#[derive(Clone, Copy, PartialEq, Eq)]
enum JoinAsk {
    Add,
    Delete,
}

/// What the menu was opened over: the cloth alone, where it's Paste and
/// no more; an object, where it's for what's picked; or, with an
/// object's stitches being set by hand, its needle points, where it's
/// theirs (see [`crate::by_hand`]).
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Over {
    #[default]
    Cloth,
    Object,
    Stitches,
}

/// The menu over the cloth, between one showing of the cloth and the
/// next.
#[derive(Default)]
pub(crate) struct ClothMenu {
    /// It's open, as of when the cloth was last shown.
    open: bool,
    /// What it was opened over.
    over: Over,
    /// The primary button went down with Control held, on a Mac: let go
    /// where it was pressed, that's a click of the secondary one.
    control: bool,
    /// What was chosen in it, until the app asks.
    asked: Option<MenuAsk>,
    /// The joins of the satin it was opened over, where they show.
    joins: Option<JoinsThere>,
    /// Where on the cloth it was opened, mm from the hoop's middle:
    /// where Paste puts what's pasted.
    at: Point,
}

/// Whether the primary button went down with Control held, on a Mac,
/// since the cloth was last shown.
fn control_pressed(ui: &Ui) -> bool {
    ui.ctx().os() == OperatingSystem::Mac
        && ui.input(|input| {
            input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::PointerButton {
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers,
                        ..
                    } if modifiers.ctrl && !modifiers.command
                )
            })
        })
}

impl Canvas {
    /// Whether the menu over the cloth is open.
    pub(crate) fn menu_open(&self) -> bool {
        self.menu.open
    }

    /// Whether a press of the primary button on the cloth is the
    /// menu's and not the tool's: the one that closes it, or one with
    /// Control held on a Mac, which asks for it where it can be had.
    pub(crate) fn menu_has_press(&self, ui: &Ui, tool: Tool) -> bool {
        self.menu.open || (control_pressed(ui) && (self.at_rest(tool) || self.stitch_menu_may()))
    }

    /// What was chosen in the menu for the app to do, since this was
    /// last asked.
    pub(crate) fn menu_asked(&mut self) -> Option<MenuAsk> {
        self.menu.asked.take()
    }

    /// Shows the menu over the cloth while it's open, and opens it at
    /// the pointer at a click of the secondary button on the cloth,
    /// picking what's under it first. `free`: the cloth is the tools'
    /// to work on; where it isn't there's no menu, and one that's open
    /// is closed.
    pub(crate) fn cloth_menu(&mut self, ui: &Ui, response: &Response, document: &mut Document, tool: Tool, free: bool) {
        let id = egui::Popup::default_response_id(response);
        let was_open = egui::Popup::is_id_open(ui.ctx(), id);
        let may = free && !was_open && (self.at_rest(tool) || self.stitch_menu_may());
        // (A click with Control held, on a Mac, is the secondary
        // button's: pressed, and let go where it was pressed.)
        self.menu.control |= may && control_pressed(ui);
        let controlled = self.menu.control && response.clicked();
        self.menu.control &= ui.input(|input| input.pointer.primary_down());
        // (With the menu open, a click on the cloth only closes it.)
        let asked = may && (response.secondary_clicked() || controlled);
        let at = ui.input(|input| input.pointer.interact_pos());
        let mut open = (was_open && !free).then_some(egui::SetOpenCommand::Bool(false));
        if asked && let Some(at) = at.filter(|at| self.view.contains(*at)) {
            self.menu.at = self.place(at);
            match document.object_at(self.menu.at, self.pick_reach()) {
                // (With an object's stitches being set by hand it's
                // the needle points' menu, for the one that's there.)
                _ if self.sets_stitches().is_some() => {
                    self.stitch_menu_at(at);
                    self.menu.over = Over::Stitches;
                }
                Some(id) => {
                    if !document.selection().contains(&id) {
                        // (As a click with the arrow picks it: whole,
                        // but with Nodes in hand, which are one object's.)
                        match tool {
                            Tool::Nodes => document.select(&[id]),
                            _ => document.select_whole(&[id]),
                        }
                    }
                    self.menu.over = Over::Object;
                }
                None => self.menu.over = Over::Cloth,
            }
            self.menu.joins = (self.menu.over == Over::Object)
                .then(|| self.joins_there(document, tool, at))
                .flatten();
            open = Some(egui::SetOpenCommand::Bool(true));
        }
        let (over, put_at) = (self.menu.over, self.menu.at);
        let of_stitches = self.stitch_menu_shows();
        let wide = if over == Over::Cloth { WIDE } else { OBJECT_WIDE };
        let (mut chosen, mut of_points, mut of_joins) = (None, None, None);
        let joins = (self.menu.joins.as_ref()).map(|there| {
            let under = there.under.filter(|k| there.shown[*k].1);
            (there.put.is_some(), under.is_some())
        });
        egui::Popup::menu(response)
            .open_memory(open)
            .at_pointer_fixed()
            .width(wide)
            .show(|ui| {
                ui.set_width(wide);
                ui.spacing_mut().item_spacing.y = 0.0;
                match over {
                    Over::Stitches => of_points = stitch_rows(ui, of_stitches),
                    _ => (chosen, of_joins) = rows(ui, document, over == Over::Object, joins, put_at),
                }
            });
        if let Some(asked) = of_points {
            self.stitch_menu_asked(asked, document);
        }
        if let Some(asked) = of_joins {
            self.join_asked(asked, document);
        }
        if chosen.is_some() {
            self.menu.asked = chosen;
        }
        self.menu.open = egui::Popup::is_id_open(ui.ctx(), id);
    }
}

impl Canvas {
    /// The joins of the satin picked, where they show (see
    /// [`Canvas::joins_shown`]), for the menu opened at `at` on the
    /// screen.
    fn joins_there(&self, document: &Document, tool: Tool, at: egui::Pos2) -> Option<JoinsThere> {
        let (id, shown) = self.joins_shown(document, tool)?;
        Some(JoinsThere {
            id,
            put: document.design.join_across(id, self.place(at)),
            under: self.join_at(&shown, at).map(|(which, _)| which),
            shown,
        })
    }

    /// Does what was chosen in the menu of the joins: one put in where
    /// the menu was opened, or the one set by hand under it taken away,
    /// with the others set by hand as they are (those found are found
    /// again between them). One change.
    fn join_asked(&mut self, asked: JoinAsk, document: &mut Document) {
        let Some(there) = self.menu.joins.take() else {
            return;
        };
        let mut set: Vec<Join> = (there.shown.iter())
            .filter(|(_, by_hand)| *by_hand)
            .map(|(join, _)| *join)
            .collect();
        match asked {
            JoinAsk::Add => set.extend(there.put),
            JoinAsk::Delete => {
                let Some(gone) = there
                    .under
                    .and_then(|k| there.shown.get(k))
                    .filter(|(_, by_hand)| *by_hand)
                else {
                    return;
                };
                set.retain(|join| *join != gone.0);
            }
        }
        document.change(|design| {
            joins_set(design, there.id, &set);
            Some(())
        });
    }
}

/// A plus or a minus, as the tiles' pictures are drawn: lines.
fn sign(plus: bool) -> impl Fn(&Painter, Rect, Color32) {
    move |painter: &Painter, room: Rect, ink: Color32| {
        let (middle, arm) = (room.center(), 5.5);
        let line = Stroke::new(PICTURE_LINE + 0.3, ink);
        painter.line_segment([middle - vec2(arm, 0.0), middle + vec2(arm, 0.0)], line);
        if plus {
            painter.line_segment([middle - vec2(0.0, arm), middle + vec2(0.0, arm)], line);
        }
    }
}

/// A line across the menu, between its parts.
fn line(ui: &mut Ui) {
    ui.add_space(3.0);
    ui.separator();
    ui.add_space(3.0);
}

/// A row of the menu that's the name of what it does, with the keys
/// that do it too at its right: its name in line with the stitches'
/// over an object (`pictured`). It waits where it `can`'t be chosen.
/// Whether it was chosen, the menu closed then.
fn row(ui: &mut Ui, name: &str, keys: Option<&egui::KeyboardShortcut>, can: bool, pictured: bool) -> bool {
    let keys = keys.map(|keys| ui.ctx().format_shortcut(keys));
    let row = ui.add_enabled_ui(can, |ui| match pictured {
        true => widgets::menu_row_pictured(ui, name, keys.as_deref(), None, None),
        false => widgets::menu_row(ui, name, keys.as_deref(), None),
    });
    let chosen = row.inner.clicked();
    if chosen {
        ui.close();
    }
    chosen
}

/// The menu's rows: over an object, the stitches and under a line Cut,
/// Copy, Paste, Duplicate and Delete; over a satin whose joins show, Add
/// Join and Delete Join between them, as `joins` says they can be had;
/// then Group (or Ungroup), Lock and Hide, the order, and the threads,
/// a line before each. Over the cloth alone, Paste. Paste puts what's
/// pasted `at` the place the menu was opened. Gives what was chosen
/// that's the app's to do, and what was of the joins.
fn rows(
    ui: &mut Ui,
    document: &mut Document,
    over_object: bool,
    joins: Option<(bool, bool)>,
    at: Point,
) -> (Option<MenuAsk>, Option<JoinAsk>) {
    let said = words();
    let mut chosen = None;
    if !over_object {
        if row(ui, said.paste, Some(&PASTE), true, false) {
            chosen = Some(MenuAsk::Paste(at));
        }
        return (chosen, None);
    }
    stitches(ui, document);
    line(ui);
    let mut of_joins = None;
    if let Some((can_add, can_delete)) = joins {
        let (plus, minus) = (sign(true), sign(false));
        for (name, picture, can, asked) in [
            (said.add_join, &plus as RowPicture<'_>, can_add, JoinAsk::Add),
            (said.delete_join, &minus, can_delete, JoinAsk::Delete),
        ] {
            let row = ui.add_enabled_ui(can, |ui| {
                widgets::menu_row_pictured(ui, name, None, None, Some(picture))
            });
            if row.inner.clicked() {
                of_joins = Some(asked);
                ui.close();
            }
        }
        line(ui);
    }
    // (As the Edit menu has them: the first two wait for something
    // picked.)
    let picked = !document.selection().is_empty();
    for (name, keys, can, ask) in [
        (said.cut, &CUT, picked, MenuAsk::Cut),
        (said.copy, &COPY, picked, MenuAsk::Copy),
        (said.paste, &PASTE, true, MenuAsk::Paste(at)),
    ] {
        if row(ui, name, Some(keys), can, true) {
            chosen = Some(ask);
        }
    }
    // A copy of what's picked, as the bar under the cloth makes one, and
    // what's picked taken out, as the Delete key takes it, which waits
    // where it's all locked as that bar's Delete does. (Its key is the
    // one a needle point's Delete has.)
    if row(ui, said.settings.duplicate, None, picked, true) {
        document.copy_selection();
    }
    let delete = egui::KeyboardShortcut::new(Modifiers::NONE, Key::Backspace);
    if row(ui, said.delete, Some(&delete), document.can_change_selection(), true) {
        document.delete_selection();
    }
    line(ui);
    // What's picked made one group, as the Edit menu does; or, where it's
    // a group with none to make, let out of it.
    if document.can_ungroup() && !document.can_group() {
        if row(ui, said.ungroup, Some(&UNGROUP), true, true) {
            chosen = Some(MenuAsk::Ungroup);
        }
    } else if row(ui, said.group, Some(&GROUP), document.can_group(), true) {
        chosen = Some(MenuAsk::Group);
    }
    // Locked and taken off the cloth, as a layer's lock and eye do. (The
    // Layers panel's words for them, which some languages say before a
    // layer's name with a colon after.)
    let bare = |said: &'static str| said.trim_end_matches(':');
    if row(ui, bare(said.lock_layer), None, document.can_lock_picked(), true) {
        document.lock_picked();
    }
    if row(ui, bare(said.hide_layer), None, document.can_hide_picked(), true) {
        document.hide_picked();
    }
    line(ui);
    order(ui, document);
    line(ui);
    if let Some(asked) = threads(ui, document) {
        chosen = Some(asked);
    }
    (chosen, of_joins)
}

/// The order what's picked is sewn in, as it lies on the cloth, where
/// what's sewn last is in front: a row of four buttons, the first in
/// line with the stitches' pictures, each named to hover for. Each sews
/// what's picked so (see [`Document::restack`]), one change, and waits
/// where nothing would move for it.
fn order(ui: &mut Ui, document: &mut Document) {
    let said = words();
    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.add_space(5.0);
        for (icon, name, way) in [
            (Icon::BringToFront, said.bring_to_front, Stack::ToFront),
            (Icon::BringForward, said.bring_forward, Stack::Forward),
            (Icon::SendBackward, said.send_backward, Stack::Backward),
            (Icon::SendToBack, said.send_to_back, Stack::ToBack),
        ] {
            if widgets::icon_button_when(ui, icon, name, BUTTON, document.can_restack(way)).clicked() {
                chosen = Some(way);
            }
        }
    });
    if let Some(way) = chosen {
        document.restack(way);
        ui.close();
    }
}

/// The threads the design is sewn in, in the order they're first sewn
/// (as the Sequence panel's bars have them): each its color and the
/// spool it is, where the design says one.
fn sewn_in(document: &Document) -> Vec<(Color, Option<Spool>)> {
    let mut threads: Vec<(Color, Option<Spool>)> = Vec::new();
    for block in document.plan.blocks.iter().filter(|block| !block.runs.is_empty()) {
        let thread = (block.color, block.spool.clone());
        if !threads.contains(&thread) {
            threads.push(thread);
        }
    }
    threads
}

/// The thread a color and a spool are, to choose: the spool the design
/// says, or the one its color is known as.
fn thread_of((color, spool): &(Color, Option<Spool>)) -> Thread {
    match spool {
        Some(spool) => Thread {
            chart: spool.chart.clone(),
            code: spool.number.clone(),
            name: spool.name.clone(),
            color: *color,
        },
        None => Thread::of(*color),
    }
}

/// The design's own threads, a dab each (as the threads to choose from
/// have them) in the order they're first sewn, as many as `DAB_ROWS`
/// rows hold, the one of what's picked among them and ringed; and at
/// the first row's right end, Thread color, which opens the threads to
/// choose from as the tools' bar's thread does. A dab clicked sews
/// what's picked in its thread. They wait where what's picked is all
/// locked, as rethreading leaves what's locked. Gives what was chosen.
fn threads(ui: &mut Ui, document: &Document) -> Option<MenuAsk> {
    let said = words();
    // The thread of what's picked: the first of it that isn't locked.
    let design = &document.design;
    let in_use = (document.selection().iter())
        .filter_map(|id| design.object(*id))
        .find(|object| !design.is_locked(object))
        .map(|object| (object.thread, object.spool.clone()));
    let can = in_use.is_some();
    let across = ((ui.available_width() - 5.0 - BUTTON - 4.0) / DAB).floor().max(1.0) as usize;
    let most = across * DAB_ROWS;
    let mut shown = sewn_in(document);
    if shown.len() > most {
        let theirs = in_use
            .as_ref()
            .and_then(|in_use| shown.iter().position(|thread| thread == in_use));
        let kept = theirs.filter(|at| *at >= most).map(|at| shown[at].clone());
        shown.truncate(if kept.is_some() { most - 1 } else { most });
        shown.extend(kept);
    }
    let rows = shown.len().div_ceil(across).max(1);
    let mut chosen = None;
    ui.add_enabled_ui(can, |ui| {
        let (room, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows as f32 * DAB_ROW), Sense::hover());
        let sense = if can { Sense::click() } else { Sense::hover() };
        for (at, thread) in shown.iter().enumerate() {
            let (row, column) = (at / across, at % across);
            let middle = pos2(
                room.left() + 5.0 + DAB * (column as f32 + 0.5),
                room.top() + DAB_ROW * (row as f32 + 0.5),
            );
            let rect = Rect::from_center_size(middle, Vec2::splat(DAB));
            let response = ui.interact(rect, ui.scope_id().with(("menu-thread", at)), sense);
            let on = in_use.as_ref() == Some(thread);
            let thread = thread_of(thread);
            let title = thread.title();
            response.widget_info(|| WidgetInfo::selected(Role::Button, can, on, &title));
            thread_picker::dab(ui, middle, 9.0, thread.color, on, &response);
            if response.clicked() {
                chosen = Some(MenuAsk::Thread(thread));
            }
            response.on_hover_text(title);
        }
        let button = Rect::from_min_size(pos2(room.right() - BUTTON - 2.0, room.top()), Vec2::splat(BUTTON));
        let more = ui.put(button, |ui: &mut Ui| {
            widgets::icon_button_when(ui, Icon::Colors, said.thread_color, BUTTON, can)
        });
        if more.clicked() {
            chosen = Some(MenuAsk::Threads);
        }
    });
    if chosen.is_some() {
        ui.close();
    }
    chosen
}

/// The rows of a needle point's menu, while an object's stitches are
/// set by hand: a point more before the one picked and after it, which
/// wait with none picked or several, and those picked taken out, which
/// waits with none that can go (a length of thread keeps its last two);
/// then under a line Underlay, checked while what's under the stitching
/// on top shows, and Done. `shows`: see [`Canvas::stitch_menu_shows`].
/// Gives what was chosen.
fn stitch_rows(ui: &mut Ui, (picked, takes, under): (bool, bool, bool)) -> Option<MenuAsked> {
    let said = words();
    let mut chosen = None;
    let key = |ui: &Ui, key: Key| {
        ui.ctx()
            .format_shortcut(&egui::KeyboardShortcut::new(Modifiers::NONE, key))
    };
    let (plus, minus) = (sign(true), sign(false));
    let backspace = key(ui, Key::Backspace);
    let escape = key(ui, Key::Escape);
    let mut row = |ui: &mut Ui, name: &str, keys: Option<&str>, picture: Option<RowPicture<'_>>, can: bool, ask| {
        // (Underlay has its check while what's under shows.)
        let on = (ask == MenuAsked::Underlay).then_some(under);
        let row = ui.add_enabled_ui(can, |ui| widgets::menu_row_pictured(ui, name, keys, on, picture));
        if row.inner.clicked() {
            chosen = Some(ask);
            ui.close();
        }
    };
    row(ui, said.add_point_before, None, Some(&plus), picked, MenuAsked::Before);
    row(ui, said.add_point_after, None, Some(&plus), picked, MenuAsked::After);
    row(
        ui,
        said.delete_point,
        Some(&backspace),
        Some(&minus),
        takes,
        MenuAsked::Delete,
    );
    ui.add_space(3.0);
    ui.separator();
    ui.add_space(3.0);
    row(ui, said.underlay, None, None, true, MenuAsked::Underlay);
    row(ui, said.done, Some(&escape), None, true, MenuAsked::Done);
    chosen
}

/// The stitches there are, a row each, the Stitch panel's kinds in the
/// order of its tiles and with its tiles' pictures: the kind of all
/// that's picked is in the accent with a check, and one chosen sews
/// what's picked as it, as its tile does. They wait where the tiles do:
/// with nothing picked that can be changed, or a photo.
fn stitches(ui: &mut Ui, document: &mut Document) {
    let can = stitch::kinds_free(document);
    for (kind, name, lit) in stitch::kinds_shown(document) {
        let picture = |painter: &Painter, room: Rect, ink: Color32| {
            stitch::kind_picture(painter, kind, room, Stroke::new(PICTURE_LINE, ink));
        };
        let row = ui.add_enabled_ui(can, |ui| {
            widgets::menu_row_pictured(ui, name, None, Some(lit), Some(&picture))
        });
        if row.inner.clicked() {
            stitch::sew_as(document, kind);
            ui.close();
        }
    }
}
