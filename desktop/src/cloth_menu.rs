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
//! It comes up whatever tool is in hand, but not while the tool is in
//! the middle of something: a line being placed, words being typed, a
//! point or a path waited for. On a Mac a click with Control held is
//! the secondary button's. While it's open the cloth's keys aren't
//! heard, and a press on the cloth closes it and does no more.

use crate::app::{COPY, CUT, PASTE};
use crate::by_hand::MenuAsked;
use crate::canvas::Canvas;
use crate::document::Document;
use crate::stitch;
use crate::tools::Tool;
use crate::widgets;
use crate::widgets::RowPicture;
use crate::words::words;
use crate::work::joins_set;
use broidy_engine::model::{Join, ObjectId};
use eframe::egui::os::OperatingSystem;
use eframe::egui::{self, Color32, Key, Modifiers, Painter, PointerButton, Rect, Response, Stroke, Ui, vec2};

/// How wide the menu is, and a needle point's.
const WIDE: f32 = 200.0;
const STITCHES_WIDE: f32 = 230.0;
/// How thick the lines of a stitch's picture are in its row.
const PICTURE_LINE: f32 = 1.2;

/// What was chosen in the menu that's the app's to do: the Edit menu's
/// commands of the same names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAsk {
    Cut,
    Copy,
    Paste,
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
            match document.object_at(self.place(at), self.pick_reach()) {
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
        let over = self.menu.over;
        let of_stitches = self.stitch_menu_shows();
        let wide = if over == Over::Stitches { STITCHES_WIDE } else { WIDE };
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
                    _ => (chosen, of_joins) = rows(ui, document, over == Over::Object, joins),
                }
            });
        if let Some(asked) = of_points {
            self.stitch_menu_asked(asked, document);
        }
        if let Some(asked) = of_joins {
            self.join_asked(asked, document);
        }
        self.menu.asked = chosen.or(self.menu.asked);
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

/// The menu's rows: over an object, the stitches and under a line Cut,
/// Copy and Paste; over a satin whose joins show, Add Join and Delete
/// Join between them, as `joins` says they can be had; over the cloth
/// alone, Paste. Gives what was chosen that's the app's to do, and what
/// was of the joins.
fn rows(
    ui: &mut Ui,
    document: &mut Document,
    over_object: bool,
    joins: Option<(bool, bool)>,
) -> (Option<MenuAsk>, Option<JoinAsk>) {
    let said = words();
    let mut chosen = None;
    let mut row = |ui: &mut Ui, name: &str, keys: &egui::KeyboardShortcut, can: bool, ask: MenuAsk| {
        let keys = ui.ctx().format_shortcut(keys);
        let row = ui.add_enabled_ui(can, |ui| {
            // (Its name in line with the stitches' over an object.)
            match over_object {
                true => widgets::menu_row_pictured(ui, name, Some(&keys), None, None),
                false => widgets::menu_row(ui, name, Some(&keys), None),
            }
        });
        if row.inner.clicked() {
            chosen = Some(ask);
            ui.close();
        }
    };
    if !over_object {
        row(ui, said.paste, &PASTE, true, MenuAsk::Paste);
        return (chosen, None);
    }
    stitches(ui, document);
    ui.add_space(3.0);
    ui.separator();
    ui.add_space(3.0);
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
        ui.add_space(3.0);
        ui.separator();
        ui.add_space(3.0);
    }
    // (As the Edit menu has them: the first two wait for something
    // picked.)
    let picked = !document.selection().is_empty();
    row(ui, said.cut, &CUT, picked, MenuAsk::Cut);
    row(ui, said.copy, &COPY, picked, MenuAsk::Copy);
    row(ui, said.paste, &PASTE, true, MenuAsk::Paste);
    (chosen, of_joins)
}

/// The rows of a needle point's menu, while an object's stitches are
/// set by hand: a point more before the one picked and after it, and
/// that one taken out, which wait with none picked (and the last, of a
/// length of thread's last two); then under a line Underlay, checked
/// while what's under the stitching on top shows, and Done. `shows`:
/// see [`Canvas::stitch_menu_shows`]. Gives what was chosen.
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
