//! The layers: what's in the design, in the order it's sewn, in a panel
//! of the work area (see [`crate::panels`] for what a panel does). A
//! click on one picks it out on the cloth, alone; with Ctrl (or ⌘)
//! held, with the others picked, or lets it go; with Shift held, with
//! all from the one last clicked to it. Its check picks it with the
//! others checked, or lets it go; its eye takes it off the cloth, and
//! its lock keeps the arrow from moving it. Clicked twice, or with F2,
//! or from its menu, it's given another name; its menu copies it too,
//! or deletes it unless it's locked. Its row dragged up or down the
//! list has it sewn earlier or later, and with it the others picked,
//! where it's one of them.
//!
//! Layers that are a group, picked and moved as one, have a row over
//! them, and so have those kept in a folder, which is a stretch of the
//! sewing with a name (what the engine calls a layer): the row says
//! what it is and how many it holds, folds them away, and picks, hides
//! and locks them all. A folder is made from Add, with what's picked
//! in it; a layer goes into one from its menu, or dragged among its
//! rows. A layer dragged among a group's rows, or onto the group's own
//! row, is the group's from then on, with the others picked; dragged
//! out from among them, it has left it. A group's menu lets its objects
//! go; a folder's moves it up or
//! down the list, takes it away leaving what's in it, or deletes it
//! and all it holds.
//!
//! A layer that something's likely to go wrong with when the design is
//! sewn has the sign of it after its stitches (see [`crate::issues`]).
//!
//! A layer that's a text has an arrow before its three buttons, which
//! lists its letters under it, a row each, as they stand on their
//! lines: a picture of the letter's thread, what it says and how many
//! stitches it is; and, of each but the last, a button for what the
//! thread does after it on its way to the next: left to Broidy, cut,
//! carried over, or sewn along. The text stays a text.
//!
//! Under the layers that are sewn, the pictures laid on the cloth to
//! draw over, which aren't: a row each, and a layer like the others in
//! all a row does. It's picked, checked, hidden, locked, named, copied
//! and deleted as they are, and dragged up or down among the pictures
//! it lies over another of them or under it. Where a layer that's sewn
//! has its thread, down the row's left, it has the button that opens
//! the slider it's shown more strongly or less by; and it has no place
//! in the sewing to say.
//!
//! The panel's head has two buttons of the layers' own, before its
//! menu and its pin. The first, Add, offers what there is to bring
//! into the design from elsewhere, a reference image, and makes a
//! folder. The other lists
//! the layers in the order they're sewn (off, as it is at first, the
//! last sewn is first, as they lie on the cloth). Its foot says how
//! many layers there are.

use crate::document::{Document, Grouping};
use crate::icons::{self, Icon};
use crate::issues::{self, Issue};
use crate::panels::{self, Placed};
use crate::pictures::{self, Letter, Pictures};
use crate::references;
use crate::sequence;
use crate::settings::Settings;
use crate::theme::{self, MEDIUM, SEMIBOLD, faded};
use crate::widgets;
use crate::words::words;
use broidy_engine::model::{After, Design, GroupId, LayerId, Link, Object, ObjectId, Reference, ReferenceId};
use broidy_engine::plan::order;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Key, Layout, Margin, Modifiers, Rect, Response, Role, Sense, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use std::collections::HashMap;

/// How tall a layer's row is.
const ROW: f32 = 48.0;
/// How wide each of a row's three buttons is.
const SWITCH: f32 = 28.0;
/// How tall a folder's or a group's row is, and how far what's in one
/// is set in from the row's left.
const HEAD: f32 = 34.0;
const INDENT: f32 = 14.0;
/// How wide the arrow that lists a text's letters under it is; and
/// what the thread can do after a letter, on its way to the next: left
/// to Broidy, or what's said of it.
const LETTERS: f32 = 22.0;
const LINKS: [Option<Link>; 4] = [None, Some(Link::Trim), Some(Link::Jump), Some(Link::Run)];
/// How wide the slider a reference picture is shown more strongly or
/// less by is, and what's said at each of its ends; and how far from
/// its row's left the button that opens it is.
const OPACITY: f32 = 150.0;
const OPACITY_ENDS: f32 = 40.0;
const OPACITY_FROM: f32 = 10.0;

/// Something to bring into the design from elsewhere, asked for with
/// Add in the panel's head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Addition {
    /// A picture laid on the cloth to draw over, from a file.
    ReferenceImage,
}

/// What a row of the panel is of: an object, which is sewn, or a
/// picture laid on the cloth to draw over, which isn't.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layer {
    Object(ObjectId),
    Picture(ReferenceId),
}

/// A row that stands for several layers: a folder, which is a stretch
/// of the sewing order with a name (what's in one is sewn before what's
/// in the next, and hidden or locked together); or a group, which is
/// objects picked, moved and turned as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Head {
    Folder(LayerId),
    Group(GroupId),
}

/// What a name is being typed for: a layer, or a folder or a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Named {
    Layer(Layer),
    Head(Head),
}

/// A row of the list of what's sewn: a folder's or a group's, or an
/// object's (which, of the design's), each set in so many steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Entry {
    Head(Head, usize),
    Object(usize, usize),
}

/// The rows of what's sewn, down the list: the objects as they're
/// `listed`, and over each run of them that's in a folder the folder's
/// row, and over each run that's in a group (the outermost it's in) the
/// group's. What's in one that's `folded` has no row. A folder with
/// nothing in it has its row too, where it comes among the others.
fn entries(design: &Design, listed: &[usize], ordered: bool, folded: &[Head]) -> Vec<Entry> {
    let place = |folder: Option<LayerId>| {
        folder
            .and_then(|id| design.layers.iter().position(|layer| layer.id == id))
            .map_or(0, |at| at + 1)
    };
    let mut rows: Vec<(usize, Entry)> = Vec::new();
    let (mut in_folder, mut in_group): (Option<LayerId>, Option<GroupId>) = (None, None);
    let mut seen: Vec<LayerId> = Vec::new();
    for &index in listed {
        let object = &design.objects[index];
        let folder = object.layer.filter(|id| design.layer(*id).is_some());
        let group = design.outermost_group(object.id);
        let at = place(folder);
        if folder != in_folder {
            (in_folder, in_group) = (folder, None);
            if let Some(folder) = folder {
                rows.push((at, Entry::Head(Head::Folder(folder), 0)));
                seen.push(folder);
            }
        }
        let shut = folder.is_some_and(|folder| folded.contains(&Head::Folder(folder)));
        let level = usize::from(folder.is_some());
        if group != in_group {
            in_group = group;
            if let (Some(group), false) = (group, shut) {
                rows.push((at, Entry::Head(Head::Group(group), level)));
            }
        }
        if shut || group.is_some_and(|group| folded.contains(&Head::Group(group))) {
            continue;
        }
        rows.push((at, Entry::Object(index, level + usize::from(group.is_some()))));
    }
    for (k, layer) in design.layers.iter().enumerate() {
        if seen.contains(&layer.id) {
            continue;
        }
        let at = k + 1;
        let before = (rows.iter())
            .position(|(other, _)| if ordered { *other > at } else { *other < at })
            .unwrap_or(rows.len());
        rows.insert(before, (at, Entry::Head(Head::Folder(layer.id), 0)));
    }
    rows.into_iter().map(|(_, entry)| entry).collect()
}

/// A folder's or a group's row, as it's drawn: where, and how many of
/// the layers' rows are over it.
struct HeadRow {
    head: Head,
    rect: Rect,
    over: usize,
}

/// Where a layer's row that's held would be let go, among the groups:
/// which group it would be in, and, where that's by a group's own row
/// with its rows folded away, that group, to be sewn after its last.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Landing {
    grouping: Grouping,
    folded: Option<(GroupId, Rect)>,
}

/// Where the rows `going` would be let go with the pointer where it is.
/// On a group's own row, or between that row and the first under it,
/// they're that group's. Between two rows of one group, they're in the
/// innermost group the two are both in. Just under a group's last row,
/// or just over its own row, they're in none: but there under its last,
/// what's the group's already stays so.
fn landing(
    design: &Design,
    placed: &[Placed],
    heads: &[HeadRow],
    going: &[ObjectId],
    folded: &[Head],
    pointer: egui::Pos2,
) -> Landing {
    // The rows that stay, over where it is and under.
    let stay = || (placed.iter().enumerate()).filter(|(_, placed)| !going.contains(&placed.id));
    let above = stay().rfind(|(_, placed)| placed.row.center().y < pointer.y);
    let below = stay().find(|(_, placed)| placed.row.center().y >= pointer.y);
    // The folders' and groups' rows between those two, and the one the
    // pointer is on or has just passed.
    let rows = above.map_or(0, |(at, _)| at + 1)..=below.map_or(placed.len(), |(at, _)| at);
    let between = || heads.iter().filter(|head| rows.contains(&head.over));
    let on = between().rfind(|head| head.rect.top() <= pointer.y);
    let loose = Landing {
        grouping: Grouping::Loose,
        folded: None,
    };
    match on {
        Some(HeadRow {
            head: Head::Group(group),
            rect,
            ..
        }) => Landing {
            grouping: Grouping::In(*group),
            folded: folded.contains(&Head::Group(*group)).then_some((*group, *rect)),
        },
        // (Under a folder's row: the first of the folder, in no group.)
        Some(_) => loose,
        None => {
            let outermost = |id: ObjectId| design.outermost_group(id);
            let over = above.and_then(|(_, placed)| outermost(placed.id));
            let under = below.and_then(|(_, placed)| outermost(placed.id));
            let grouping = match (above, below, over) {
                (Some((_, above)), Some((_, below)), Some(group)) if under == over && between().next().is_none() => {
                    Grouping::In(design.common_group(above.id, below.id).unwrap_or(group))
                }
                (_, _, Some(group)) if going.iter().all(|id| outermost(*id) == Some(group)) => Grouping::Kept,
                _ => Grouping::Loose,
            };
            Landing { grouping, folded: None }
        }
    }
}

/// The layers that go where one whose row is held is let go: the others
/// picked with it, where it's one of them, as they're sewn; or it alone.
fn going_with(document: &Document, id: ObjectId) -> Vec<ObjectId> {
    let picked = document.selection();
    if picked.len() > 1 && picked.contains(&id) {
        (document.design.objects.iter())
            .map(|object| object.id)
            .filter(|object| picked.contains(object))
            .collect()
    } else {
        vec![id]
    }
}

/// A layer being given another name.
struct Renaming {
    id: Named,
    typed: String,
    /// It hasn't been given the keys yet.
    fresh: bool,
}

/// Where a layer comes in the list: counted from none, whether it's
/// the last, whether its row is held to be moved, and the issues that
/// are about it.
struct Place<'a> {
    /// Where it comes in the sewing, counted from 1.
    number: usize,
    /// How many steps its row is set in: one for the folder it's in,
    /// one for its group.
    level: usize,
    last: bool,
    held: bool,
    flagged: &'a [&'a Issue],
}

/// What came of a layer's row: where it is, what was asked for in it,
/// and whether it was taken just now, to be moved.
struct Row {
    rect: Rect,
    ask: Option<Ask>,
    taken: bool,
}

/// What was asked for in the panel.
enum Ask {
    Pick(Layer),
    Toggle(Layer),
    /// All from the one last clicked through to this one: and with
    /// what's picked already, or in its place.
    Through(Layer, bool),
    Hide(Layer, bool),
    Lock(Layer, bool),
    Rename(Layer),
    Name(Layer, String),
    Copy(Layer),
    Delete(Layer),
    /// Sewn just before another, or (before none) last: with the others
    /// picked, where it's one of them. And in the group its row was let
    /// go in.
    Before(ObjectId, Option<ObjectId>, Landing),
    /// Of a folder's or a group's row: all that's in it picked, alone;
    /// or with what's picked, or let go where it all was.
    PickAll(Head),
    ToggleAll(Head),
    /// What's in it shown under it, or not.
    Fold(Head),
    HideAll(Head, bool),
    LockAll(Head, bool),
    RenameHead(Head),
    NameHead(Head, String),
    /// What's picked made one group; a group undone, or (none said)
    /// the groups what's picked is in.
    Group,
    Ungroup(Option<GroupId>),
    /// A new folder, with what's picked in it.
    NewFolder,
    /// An object (with the others picked, where it's one of them) put
    /// in a folder, or in none.
    MoveTo(ObjectId, Option<LayerId>),
    /// A folder taken away, what's in it kept; taken away with what's
    /// in it; sewn later than the next, or earlier.
    RemoveFolder(LayerId),
    DeleteFolder(LayerId),
    MoveFolder(LayerId, bool),
    /// A reference picture, laid at another place among the pictures,
    /// counted from none, the one under the others first.
    Lay(ReferenceId, usize),
    /// Of a reference picture: the slider it's shown more strongly or
    /// less by opened, or put away; and shown this strongly, tried out.
    Opacity(Option<ReferenceId>),
    Fade(ReferenceId, f64),
    /// Of a text: its letters listed under it, or not; and what the
    /// thread does after one of them (counted from none) on its way
    /// to the next, or (none said) that left to Broidy.
    Letters(ObjectId),
    Link(ObjectId, usize, Option<Link>),
}

/// One of the three buttons at a row's right.
enum Switch {
    Check,
    Eye,
    Lock,
}

/// The layers, and what their list keeps from one drawing to the next.
#[derive(Default)]
pub struct Layers {
    renaming: Option<Renaming>,
    /// The layer last clicked, or checked: where a click with Shift
    /// held picks from.
    from: Option<Layer>,
    /// The layer an issue was about, to bring into sight.
    reveal: Option<ObjectId>,
    /// The layer whose row is held, to be sewn where it's let go.
    dragging: Option<ObjectId>,
    /// The reference picture whose row is held, to lie where it's let
    /// go among the pictures.
    laying: Option<ReferenceId>,
    /// A row that was held was given up by Undo's keys.
    given_up: panels::GivenUp,
    /// What Add in the panel's head was asked for, until it's heard.
    adding: Option<Addition>,
    /// The folders and groups whose rows are folded: what's in them
    /// isn't listed under them.
    folded: Vec<Head>,
    /// The texts whose letters are listed under them.
    lettered: Vec<ObjectId>,
    /// A new folder was asked for with Add, until it's made.
    new_folder: bool,
    /// The reference picture whose slider is open.
    opacity_of: Option<ReferenceId>,
    /// How strongly it shows is being tried out with the slider.
    fading: bool,
    /// The order the design is sewn in, where that isn't the order its
    /// objects are listed in (its threads grouped, or sewn as a cap
    /// is), and which working out of its stitches that's of.
    sewing: Option<(u64, Vec<ObjectId>)>,
}

impl Layers {
    /// An issue chosen in the list was about this layer: its row is
    /// brought into sight, and it's where a click with Shift held
    /// picks from.
    pub fn reveal(&mut self, id: ObjectId) {
        (self.reveal, self.from) = (Some(id), Some(Layer::Object(id)));
    }

    /// The panel is folded to its head: a name being typed is given
    /// up, a row that was held is let go where it was, and a slider
    /// that was open is put away.
    pub fn put_by(&mut self, document: &mut Document) {
        (self.renaming, self.dragging, self.laying) = (None, None, None);
        self.shut_opacity(document);
    }

    /// What Add was asked for since it was last heard, if anything: the
    /// window's to do, which has the system's dialogs.
    pub fn asked_to_add(&mut self) -> Option<Addition> {
        self.adding.take()
    }

    /// The slider a reference picture is shown more strongly or less by
    /// is put away; what was being tried out with it is what's kept.
    fn shut_opacity(&mut self, document: &mut Document) {
        self.opacity_of = None;
        if std::mem::take(&mut self.fading) {
            document.settle();
        }
    }

    /// The layers' own buttons in the panel's head, laid from the
    /// panel's menu back toward its title: so the first of them, read
    /// from the left, is Add, and after it the order the layers are
    /// listed in: as they're sewn, the first at the top; or, off, the
    /// last at the top, as they lie on the cloth. Add has a menu under
    /// it of what there is to bring into the design from elsewhere.
    pub fn head(&mut self, ui: &mut Ui, settings: &mut Settings) {
        let said = words();
        let ordered = settings.layers_in_sewing_order;
        let order = widgets::icon_button_chosen(ui, Icon::SewingOrder, said.list_in_sewing_order, 28.0, ordered);
        if order.clicked() {
            settings.lists_layers(!ordered);
        }
        let add = widgets::icon_button(ui, Icon::Add, said.add, 28.0);
        egui::Popup::menu(&add)
            .align(egui::RectAlign::BOTTOM_END)
            .gap(4.0)
            .show(|ui| {
                if ui.button(said.reference_image).clicked() {
                    self.adding = Some(Addition::ReferenceImage);
                }
                if ui.button(said.new_folder).clicked() {
                    self.new_folder = true;
                }
            });
    }

    /// What the panel shows under its head: the layers, and under them
    /// the pictures laid on the cloth to draw over, scrolled once they
    /// don't fit; and its foot, with how many layers there are.
    pub fn show(&mut self, ui: &mut Ui, document: &mut Document, settings: &mut Settings, pictures: &Pictures) {
        let said = words();
        let ordered = settings.layers_in_sewing_order;
        let room = panels::foot(ui, said.layer_count(document.design.objects.len()));
        let mut list = panels::list(ui, room);
        let ui = &mut list;
        let bare = document.design.objects.is_empty() && document.design.references.is_empty();
        if bare && document.design.layers.is_empty() && !self.new_folder {
            (self.renaming, self.dragging, self.laying) = (None, None, None);
            self.shut_opacity(document);
            ui.add_space(20.0);
            ui.vertical_centered(|ui| widgets::quiet(ui, said.nothing_drawn, 13.0));
            return;
        }
        // Where each comes in the sewing: where it's listed, unless the
        // design is sewn in another order than its objects are listed
        // in. That order is worked out once for each working out of the
        // stitches, and again if the objects aren't the ones it's of.
        let design = &document.design;
        if design.settings.sewn_as_listed() {
            self.sewing = None;
        } else {
            let of = |(planned, sewing): &(u64, Vec<ObjectId>)| {
                *planned == document.planned()
                    && sewing.len() == design.objects.len()
                    && (design.objects.iter()).all(|object| sewing.contains(&object.id))
            };
            if !self.sewing.as_ref().is_some_and(of) {
                self.sewing = Some((document.planned(), order::sewing(design)));
            }
        }
        let sewing: Vec<usize> = match &self.sewing {
            Some((_, sewing)) => (sewing.iter())
                .filter_map(|id| design.objects.iter().position(|object| object.id == *id))
                .collect(),
            None => (0..design.objects.len()).collect(),
        };
        let mut numbers = vec![0; sewing.len()];
        for (at, index) in sewing.iter().enumerate() {
            numbers[*index] = at + 1;
        }
        // (Sewn as a cap is, the order isn't the person's to change:
        // listed as they're sewn, the rows stay where they are.)
        let by_hand = !ordered || design.settings.order_by_hand();
        if !by_hand {
            self.dragging = None;
        }
        // Undo's keys let go of a row that's held, where it was: it's
        // sewn, or lies, where it did, and nothing's gone back over.
        if (self.given_up).heard(ui, self.dragging.is_some() || self.laying.is_some()) {
            (self.dragging, self.laying) = (None, None);
        }
        let given_up = self.given_up.still();

        // (What each layer's issues are, for its row.)
        let mut flags: HashMap<ObjectId, Vec<&Issue>> = HashMap::new();
        for issue in document.issues() {
            if let Some(object) = issue.object {
                flags.entry(object).or_default().push(issue);
            }
        }

        // F2 names the one that's picked, while the keys are no field's.
        let elsewhere = ui.memory(|memory| memory.focused().is_some() || memory.top_modal_layer().is_some());
        let mut ask = None;
        if std::mem::take(&mut self.new_folder) {
            ask = Some(Ask::NewFolder);
        }
        let one = match (document.selection(), document.picked_references()) {
            ([one], []) => Some(Layer::Object(*one)),
            ([], [one]) => Some(Layer::Picture(*one)),
            _ => None,
        };
        if let Some(one) = one
            && self.renaming.is_none()
            && !elsewhere
            && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::F2))
        {
            ask = Some(Ask::Rename(one));
        }
        // Escape puts the slider away, where one is open. (Heard before
        // the cloth is: there, Escape lets go of what's picked.)
        if self.opacity_of.is_some() && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
            ask = Some(Ask::Opacity(None));
        }

        let mut renaming = self.renaming.take();
        let (mut dragging, mut laying) = (self.dragging, self.laying);
        // (Whether the picture whose slider is open still has a row, and
        // whether the slider is to be put away for a press elsewhere.)
        let (mut sliding, mut away) = (false, false);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let (objects, references) = (&document.design.objects, &document.design.references);
            if !by_hand {
                sequence::set_for_you(ui);
            }
            let listed: Vec<usize> = if ordered {
                sewing
            } else {
                (0..objects.len()).rev().collect()
            };
            let mut placed: Vec<Placed> = Vec::with_capacity(objects.len());
            // (Over each run of them in a folder, and each in a group,
            // its row; under one that's folded, none.)
            let entries = entries(&document.design, &listed, ordered, &self.folded);
            let rows = entries.len() + references.len();
            // (A group whose objects aren't all sewn one after another
            // has a row over each run of them: its name is typed in the
            // first.)
            let mut headed: Vec<Head> = Vec::new();
            // (Where each folder's and group's row is, for a row that's
            // held to be let go on it; and the tops of the groups' rows
            // since the last layer's.)
            let held_at = ui
                .input(|input| input.pointer.latest_pos())
                .filter(|_| dragging.is_some());
            let mut heads: Vec<HeadRow> = Vec::new();
            let mut since: Vec<f32> = Vec::new();
            for (row, entry) in entries.into_iter().enumerate() {
                let (index, level) = match entry {
                    Entry::Head(head, level) => {
                        let run = headed.iter().filter(|other| **other == head).count();
                        headed.push(head);
                        let top = ui.cursor().top();
                        let asked = self.head_row(ui, document, head, (level, run), ordered, &mut renaming);
                        ask = asked.or(ask.take());
                        let rect = Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=ui.cursor().top());
                        if rect.is_positive() {
                            heads.push(HeadRow {
                                head,
                                rect,
                                over: placed.len(),
                            });
                            if matches!(head, Head::Group(_)) {
                                since.push(top);
                            }
                        }
                        continue;
                    }
                    Entry::Object(index, level) => (index, level),
                };
                let object = &objects[index];
                // (Under a text whose letters are listed, their rows.)
                let letters = match self.lettered.contains(&object.id) {
                    true => pictures.letters(object.id),
                    false => &[],
                };
                let last = row + 1 == rows;
                let place = Place {
                    number: numbers[index],
                    level,
                    last: last && letters.is_empty(),
                    held: dragging == Some(object.id),
                    flagged: flags.get(&object.id).map_or(&[][..], |flagged| &flagged[..]),
                };
                let row = self.row(ui, document, pictures, object, place, &mut renaming);
                if row.taken && by_hand && !given_up {
                    dragging = Some(object.id);
                }
                ask = row.ask.or(ask.take());
                // (The line that shows where a held row would go is
                // over the row it would go before: and over the groups'
                // rows above that one which the pointer hasn't reached,
                // let go before which it's in none of them.)
                let top = held_at
                    .and_then(|pointer| (since.iter().copied().chain([row.rect.top()])).find(|top| *top > pointer.y))
                    .unwrap_or(row.rect.top());
                since.clear();
                placed.push(Placed {
                    id: object.id,
                    top,
                    row: row.rect,
                });
                for (at, letter) in letters.iter().enumerate() {
                    let of = (at, letters.len());
                    let asked = letter_row(ui, document, object, letter, of, level, last && at + 1 == letters.len());
                    ask = asked.or(ask.take());
                }
            }
            // A row that's held is sewn where it's let go: listed as
            // they're sewn, before the object whose row it's let go
            // over; or (the last listed first) before the one whose row
            // is over where it's let go, and last where none is. (Among
            // a folder's rows, it's that folder's from then on.) And
            // it's in the group it's let go in, which it may be without
            // being sewn anywhere else: the one over a group's row,
            // let go on that row.
            let going = dragging.map_or(Vec::new(), |id| going_with(document, id));
            let lands = |pointer: egui::Pos2| landing(&document.design, &placed, &heads, &going, &self.folded, pointer);
            let regroups = |pointer: egui::Pos2| document.would_regroup(&going, lands(pointer).grouping);
            if let Some((id, to)) = panels::held_row_where(ui, &mut dragging, &placed, regroups) {
                let others: Vec<ObjectId> = (placed.iter().map(|placed| placed.id))
                    .filter(|other| *other != id)
                    .collect();
                let before = if ordered { Some(to) } else { to.checked_sub(1) };
                if let Some(pointer) = held_at {
                    let before = before.and_then(|at| others.get(at).copied());
                    ask = Some(Ask::Before(id, before, lands(pointer)));
                }
            } else if let Some((_, row)) = (held_at.filter(|_| dragging.is_some())).and_then(|at| lands(at).folded) {
                // (Held over the row of a group whose rows are folded
                // away: the row is ringed, for there to go into.)
                let ring = Stroke::new(2.0, theme::palette(ui.ctx()).accent);
                let room = row.shrink2(vec2(4.0, 2.0));
                (ui.painter()).rect_stroke(room, CornerRadius::same(6), ring, StrokeKind::Inside);
            }
            // Under them, whichever way they're listed, what lies under
            // them all: the pictures to draw over, the one over the
            // others first.
            let mut lie: Vec<Placed<ReferenceId>> = Vec::with_capacity(references.len());
            for (row, reference) in references.iter().rev().enumerate() {
                let last = objects.len() + row + 1 == rows;
                let held = laying == Some(reference.id);
                sliding |= self.opacity_of == Some(reference.id);
                let (row, press_elsewhere) = self.reference_row(ui, document, reference, last, held, &mut renaming);
                if row.taken && !given_up {
                    laying = Some(reference.id);
                }
                // (A press elsewhere puts the slider away, and does
                // what it does where it is besides.)
                away |= press_elsewhere;
                ask = row.ask.or(ask.take());
                lie.push(Placed {
                    id: reference.id,
                    top: row.rect.top(),
                    row: row.rect,
                });
            }
            // One that's held lies where it's let go among them: as far
            // up from the one under them all as it's up the list.
            if let Some((id, to)) = panels::held_row(ui, &mut laying, &lie) {
                ask = Some(Ask::Lay(id, lie.len() - 1 - to));
            }
        });
        self.renaming = renaming;
        (self.dragging, self.laying) = (dragging, laying);
        self.reveal = None;
        drop(flags);
        if (away || !sliding) && self.opacity_of.is_some() {
            self.shut_opacity(document);
        }

        match ask {
            Some(Ask::Pick(layer)) => {
                match layer {
                    Layer::Object(id) => document.select(&[id]),
                    Layer::Picture(id) => document.pick(&[], &[id]),
                }
                self.from = Some(layer);
            }
            Some(Ask::Toggle(layer)) => {
                match layer {
                    Layer::Object(id) => document.toggle_picked(id),
                    Layer::Picture(id) => document.toggle_reference_picked(id),
                }
                self.from = Some(layer);
            }
            Some(Ask::Through(layer, with)) => {
                // The rows as they're listed: the layers that are sewn,
                // and under them the pictures, the one over the others
                // first.
                let design = &document.design;
                let sewn = design.objects.iter().map(|object| Layer::Object(object.id));
                let sewn: Vec<Layer> = match (&self.sewing, ordered) {
                    (Some((_, sewing)), true) => sewing.iter().map(|id| Layer::Object(*id)).collect(),
                    (None, true) => sewn.collect(),
                    (_, false) => sewn.rev().collect(),
                };
                let under = (design.references.iter().rev()).map(|reference| Layer::Picture(reference.id));
                let listed: Vec<Layer> = sewn.into_iter().chain(under).collect();
                // From the one last clicked, while it's picked still;
                // or else from the first that is; or this one alone.
                let (picked, pictures) = (document.selection(), document.picked_references());
                let is_picked = |layer: &Layer| match layer {
                    Layer::Object(id) => picked.contains(id),
                    Layer::Picture(id) => pictures.contains(id),
                };
                let first =
                    (picked.first().copied().map(Layer::Object)).or(pictures.first().copied().map(Layer::Picture));
                let from = self.from.filter(is_picked).or(first).unwrap_or(layer);
                let place = |layer: Layer| listed.iter().position(|other| *other == layer);
                if let (Some(a), Some(b)) = (place(from), place(layer)) {
                    let (mut objects, mut references) = if with {
                        (picked.to_vec(), pictures.to_vec())
                    } else {
                        (Vec::new(), Vec::new())
                    };
                    for through in &listed[a.min(b)..=a.max(b)] {
                        match through {
                            Layer::Object(id) => objects.push(*id),
                            Layer::Picture(id) => references.push(*id),
                        }
                    }
                    document.pick(&objects, &references);
                    self.from = Some(from);
                }
            }
            Some(Ask::Hide(Layer::Object(id), hidden)) => {
                document.set_hidden(id, hidden);
            }
            Some(Ask::Hide(Layer::Picture(id), hidden)) => {
                document.set_reference_hidden(id, hidden);
            }
            Some(Ask::Lock(Layer::Object(id), locked)) => {
                document.set_locked(id, locked);
            }
            Some(Ask::Lock(Layer::Picture(id), locked)) => {
                document.set_reference_locked(id, locked);
            }
            Some(Ask::Rename(layer)) => {
                let name = match layer {
                    Layer::Object(id) => document.design.object(id).map(|object| object.name.clone()),
                    Layer::Picture(id) => {
                        (document.design.reference(id)).map(|_| document.reference_name(id).to_string())
                    }
                };
                self.renaming = name.map(|typed| Renaming {
                    id: Named::Layer(layer),
                    typed,
                    fresh: true,
                });
            }
            Some(Ask::Name(layer, name)) => {
                match layer {
                    Layer::Object(id) => document.rename(id, &name),
                    Layer::Picture(id) => document.rename_reference(id, &name),
                };
                self.renaming = None;
            }
            Some(Ask::Copy(Layer::Object(id))) => {
                document.copy(&[id]);
            }
            Some(Ask::Copy(Layer::Picture(id))) => {
                document.copy_reference(id);
            }
            Some(Ask::Delete(Layer::Object(id))) => {
                document.delete(&[id]);
            }
            Some(Ask::Delete(Layer::Picture(id))) => {
                self.shut_opacity(document);
                document.remove_reference(id);
            }
            Some(Ask::Before(id, before, landing)) => {
                // Held among others picked, they all go, one after
                // another as they're sewn; let go over one of them,
                // before the first sewn after it that isn't.
                let going = going_with(document, id);
                let objects = &document.design.objects;
                let first_after = |at: usize| {
                    (objects[at..].iter())
                        .map(|object| object.id)
                        .find(|object| !going.contains(object))
                };
                let before = match landing.folded {
                    // (On the row of a group whose rows are folded
                    // away: after the last of the group's.)
                    Some((group, _)) => (document.design.group_objects(group).iter())
                        .filter(|member| !going.contains(member))
                        .filter_map(|member| objects.iter().position(|object| object.id == *member))
                        .max()
                        .and_then(|last| first_after(last + 1)),
                    None => before.and_then(|before| {
                        let at = objects.iter().position(|object| object.id == before)?;
                        first_after(at)
                    }),
                };
                document.resequence_all_grouped(&going, before, landing.grouping);
            }
            Some(Ask::PickAll(head)) => {
                let all = held_by(&document.design, head);
                document.select(&all);
            }
            Some(Ask::ToggleAll(head)) => {
                // All of it with what's picked; or, where it all was,
                // none of it.
                let all = held_by(&document.design, head);
                let mut picked = document.selection().to_vec();
                if all.iter().all(|id| picked.contains(id)) {
                    picked.retain(|id| !all.contains(id));
                } else {
                    picked.extend(all);
                }
                let references = document.picked_references().to_vec();
                document.pick(&picked, &references);
            }
            Some(Ask::Fold(head)) => match self.folded.iter().position(|folded| *folded == head) {
                Some(at) => {
                    self.folded.remove(at);
                }
                None => self.folded.push(head),
            },
            Some(Ask::HideAll(Head::Folder(id), hidden)) => {
                document.set_folder_hidden(id, hidden);
            }
            Some(Ask::HideAll(Head::Group(id), hidden)) => {
                document.set_group_hidden(id, hidden);
            }
            Some(Ask::LockAll(Head::Folder(id), locked)) => {
                document.set_folder_locked(id, locked);
            }
            Some(Ask::LockAll(Head::Group(id), locked)) => {
                document.set_group_locked(id, locked);
            }
            Some(Ask::RenameHead(head)) => {
                let name = match head {
                    Head::Folder(id) => document.design.layer(id).map(|layer| layer.name.clone()),
                    Head::Group(id) => document.design.group_info(id).map(|group| group.name.clone()),
                };
                self.renaming = name.map(|typed| Renaming {
                    id: Named::Head(head),
                    typed,
                    fresh: true,
                });
            }
            Some(Ask::NameHead(head, name)) => {
                match head {
                    Head::Folder(id) => document.rename_folder(id, &name),
                    Head::Group(id) => document.rename_group(id, &name),
                };
                self.renaming = None;
            }
            Some(Ask::Group) => {
                document.group_picked(said.a_group);
            }
            Some(Ask::Ungroup(Some(group))) => {
                document.ungroup(group);
            }
            Some(Ask::Ungroup(None)) => {
                document.ungroup_picked();
            }
            Some(Ask::NewFolder) => {
                // Named at once, where it is.
                let folder = Head::Folder(document.add_folder(said.a_folder));
                let typed = (document.design.layers.last()).map_or(String::new(), |layer| layer.name.clone());
                self.folded.retain(|folded| *folded != folder);
                self.renaming = Some(Renaming {
                    id: Named::Head(folder),
                    typed,
                    fresh: true,
                });
            }
            Some(Ask::MoveTo(id, folder)) => {
                let picked = document.selection();
                let all = if picked.contains(&id) {
                    picked.to_vec()
                } else {
                    vec![id]
                };
                document.move_to_folder(&all, folder);
            }
            Some(Ask::RemoveFolder(id)) => {
                document.remove_folder(id);
            }
            Some(Ask::DeleteFolder(id)) => {
                document.delete_folder(id);
            }
            Some(Ask::MoveFolder(id, later)) => {
                document.move_folder(id, later);
            }
            Some(Ask::Lay(id, to)) => {
                document.move_reference(id, to);
            }
            Some(Ask::Opacity(of)) => {
                self.shut_opacity(document);
                self.opacity_of = of;
            }
            Some(Ask::Fade(id, strength)) => {
                document.try_reference_strength(id, strength);
                self.fading = true;
                // (For the slider to say what it's set to now.)
                ui.ctx().request_repaint();
            }
            Some(Ask::Letters(id)) => match self.lettered.iter().position(|text| *text == id) {
                Some(at) => {
                    self.lettered.remove(at);
                }
                None => self.lettered.push(id),
            },
            Some(Ask::Link(id, after, how)) => {
                document.link_letter(id, after, how);
            }
            None => {}
        }
        // The slider let go of: however far it was dragged, it was one
        // change.
        if self.fading && !ui.input(|input| input.pointer.any_down()) {
            document.settle();
            self.fading = false;
        }
    }

    /// A folder's row, or a group's, over the rows of what's in it: the
    /// arrow that folds them away, what it is, its name and how many
    /// objects it holds; then, as a layer has them, its check (all in
    /// it picked, or let go), its eye and its lock, which are those of
    /// all that's in it. A click picks all that's in it; clicked twice,
    /// it's given another name. Its menu: another name; of a group, to
    /// undo it; of a folder, a place up or down among the folders, and
    /// to take it away, with what's in it or without. (`run`: which of
    /// its rows this is, of a group that has one over each run of its
    /// objects in the sewing.)
    fn head_row(
        &self,
        ui: &mut Ui,
        document: &Document,
        head: Head,
        (level, run): (usize, usize),
        ordered: bool,
        renaming: &mut Option<Renaming>,
    ) -> Option<Ask> {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let design = &document.design;
        let ids = held_by(design, head);
        let all = |is: fn(&Object) -> bool| !ids.is_empty() && ids.iter().all(|id| design.object(*id).is_some_and(is));
        let (name, within, hidden, locked, icon) = match head {
            Head::Folder(id) => {
                let folder = design.layer(id)?;
                (
                    folder.name.as_str(),
                    ("folder", id.0, run),
                    folder.hidden,
                    folder.locked,
                    Icon::Folder,
                )
            }
            Head::Group(id) => {
                let group = design.group_info(id)?;
                let (hidden, locked) = (all(|object| object.hidden), all(|object| object.locked));
                (group.name.as_str(), ("group", id.0, run), hidden, locked, Icon::Group)
            }
        };
        let name = match (name.is_empty(), head) {
            (false, _) => name,
            (true, Head::Folder(_)) => said.a_folder,
            (true, Head::Group(_)) => said.a_group,
        };
        let folded = self.folded.contains(&head);
        let picked = !ids.is_empty() && ids.iter().all(|id| document.selection().contains(id));

        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEAD), Sense::hover());
        let switches = rect.right() - 4.0 - 3.0 * SWITCH;
        let left = rect.left() + level as f32 * INDENT + 4.0;
        let arrow = Rect::from_min_max(pos2(left, rect.top()), pos2(left + 22.0, rect.bottom()));
        let main = Rect::from_min_max(pos2(arrow.right(), rect.top()), pos2(switches, rect.bottom()));
        let within = ui.scope_id().with(within);
        let response = ui.interact(main, within, Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, picked, name));
        let keys = ui.input(|input| input.modifiers);
        let also = keys.command || keys.ctrl;
        let mut ask = None;
        if response.clicked() {
            ask = Some(if also { Ask::ToggleAll(head) } else { Ask::PickAll(head) });
        }
        if response.double_clicked() && !also {
            ask = Some(Ask::RenameHead(head));
        }
        response.context_menu(|ui| {
            if ui.button(said.rename).clicked() {
                ask = Some(Ask::RenameHead(head));
            }
            match head {
                Head::Group(id) => {
                    if ui.button(said.ungroup).clicked() {
                        ask = Some(Ask::Ungroup(Some(id)));
                    }
                }
                Head::Folder(id) => {
                    // (Up the list is sewn later, unless they're listed
                    // as they're sewn.)
                    let at = design.layers.iter().position(|folder| folder.id == id);
                    let (first, last) = (at == Some(0), at.is_some_and(|at| at + 1 == design.layers.len()));
                    let (top, bottom) = if ordered { (first, last) } else { (last, first) };
                    if ui.add_enabled(!top, egui::Button::new(said.move_up)).clicked() {
                        ask = Some(Ask::MoveFolder(id, !ordered));
                    }
                    if ui.add_enabled(!bottom, egui::Button::new(said.move_down)).clicked() {
                        ask = Some(Ask::MoveFolder(id, ordered));
                    }
                    ui.separator();
                    if ui.button(said.remove_folder).clicked() {
                        ask = Some(Ask::RemoveFolder(id));
                    }
                    if ui.button(said.delete_folder).clicked() {
                        ask = Some(Ask::DeleteFolder(id));
                    }
                }
            }
        });

        let named = run == 0
            && renaming
                .as_ref()
                .is_some_and(|renaming| renaming.id == Named::Head(head));
        if named && renaming.as_ref().is_some_and(|renaming| renaming.fresh) {
            // (Where it can be seen, to be typed.)
            ui.scroll_to_rect(rect, None);
        }
        if ui.is_rect_visible(rect) || named {
            let painter = ui.painter();
            if picked {
                painter.rect_filled(rect, CornerRadius::ZERO, colors.accent_wash_soft());
            } else if response.hovered() {
                painter.rect_filled(rect, CornerRadius::ZERO, colors.quiet_fill());
            }
            let under = Stroke::new(1.0, colors.divider);
            painter.hline((rect.left() + 14.0)..=rect.right(), rect.bottom() - 0.5, under);
            let share = if hidden { pictures::OFF } else { 1.0 };
            let middle = rect.center().y;
            let sign = Rect::from_center_size(pos2(arrow.right() + 9.0, middle), Vec2::splat(15.0));
            icons::paint(painter, icon, sign, faded(colors.text_secondary, share));
            let words_from = sign.right() + 8.0;
            if named {
                let field = Rect::from_min_max(
                    pos2(words_from - 6.0, middle - 13.0),
                    pos2(switches - 2.0, middle + 13.0),
                );
                match name_field(ui, field, within.with("name"), renaming) {
                    Some(Some(name)) => ask = Some(Ask::NameHead(head, name)),
                    // (Given up: the name it has stays.)
                    Some(None) => *renaming = None,
                    None => {}
                }
            } else {
                // Its name and, after it, how many objects it holds.
                let count = said.object_count(ids.len());
                let counted = ui
                    .painter()
                    .layout_no_wrap(count, theme::regular(11.0), colors.text_secondary);
                let room = (switches - 4.0 - words_from - counted.size().x - 8.0).max(20.0);
                let ink = faded(colors.text, share);
                let called = widgets::fitted(ui, name, theme::font(13.0, SEMIBOLD), ink, room);
                let after = words_from + called.size().x + 8.0;
                ui.painter()
                    .galley(pos2(words_from, middle - called.size().y / 2.0), called, ink);
                let ink = faded(colors.text_secondary, share);
                ui.painter()
                    .galley(pos2(after, middle - counted.size().y / 2.0), counted, ink);
            }
        }
        // The arrow: what's in it listed under it, or folded away.
        let (way, does) = if folded {
            (Icon::Shut, said.unfold)
        } else {
            (Icon::Opened, said.fold)
        };
        let does = format!("{does} {name}");
        let ink = colors.text_secondary;
        if switch(ui, arrow, within.with("fold"), way, 14.0, ink, does, !folded).clicked() {
            ask = Some(Ask::Fold(head));
        }
        let at = Rect::from_min_max(pos2(switches, rect.top()), rect.right_bottom());
        (switches_of(ui, at, within, name, picked, hidden, locked))
            .map(|switch| match switch {
                Switch::Check => Ask::ToggleAll(head),
                Switch::Eye => Ask::HideAll(head, !hidden),
                Switch::Lock => Ask::LockAll(head, !locked),
            })
            .or(ask)
    }

    /// A layer's row: its thread, where it comes in the sewing, a
    /// picture of it, its name and how many stitches it is; then, of a
    /// text, the arrow that lists its letters under it; and its check,
    /// its eye and its lock. Faded while it's off the cloth. Pressed
    /// and dragged, it's taken to be moved.
    fn row(
        &self,
        ui: &mut Ui,
        document: &Document,
        pictures: &Pictures,
        object: &Object,
        place: Place<'_>,
        renaming: &mut Option<Renaming>,
    ) -> Row {
        let Place {
            number,
            level,
            last,
            held,
            flagged,
        } = place;
        let colors = theme::palette(ui.ctx());
        let said = words();
        let (id, name) = (object.id, object.name.as_str());
        let layer = Layer::Object(id);
        let picked = document.selection().contains(&id);

        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
        let switches = rect.right() - 4.0 - 3.0 * SWITCH;
        // (Before them, of a text with letters to list, the arrow that
        // lists them.)
        let lettered = object.lettering.is_some() && !pictures.letters(id).is_empty();
        let ends = if lettered { switches - LETTERS } else { switches };
        let main = Rect::from_min_max(rect.min, pos2(ends, rect.bottom()));
        let within = ui.scope_id().with(("layer", id.0));
        let response = ui.interact(main, within, Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, picked, name));
        // (Dragged: pulled from where it was pressed, not held there.)
        let taken = !held && panels::pulled(ui, &response);
        // Its menu has, under what every layer's has: what's picked made
        // one group, or let out of its groups; and the folder it's put
        // in (with the others picked, where it's one of them).
        let design = &document.design;
        let grouped = design.outermost_group(id).is_some();
        let mut ask = pressed(ui, &response, layer, object.locked, |ui, ask| {
            ui.separator();
            if ui
                .add_enabled(picked && document.can_group(), egui::Button::new(said.group))
                .clicked()
            {
                *ask = Some(Ask::Group);
            }
            if ui.add_enabled(grouped, egui::Button::new(said.ungroup)).clicked() {
                *ask = Some(Ask::Ungroup(design.outermost_group(id)));
            }
            ui.menu_button(said.move_to_folder, |ui| {
                let here = object.layer.filter(|folder| design.layer(*folder).is_some());
                for folder in design.layers.iter().rev() {
                    let there = here == Some(folder.id);
                    if ui
                        .add_enabled(!there, egui::Button::new(folder.name.as_str()))
                        .clicked()
                    {
                        *ask = Some(Ask::MoveTo(id, Some(folder.id)));
                    }
                }
                if !design.layers.is_empty() {
                    ui.separator();
                }
                if ui
                    .add_enabled(here.is_some(), egui::Button::new(said.no_folder))
                    .clicked()
                {
                    *ask = Some(Ask::MoveTo(id, None));
                }
            });
        });

        let named = renaming
            .as_ref()
            .is_some_and(|renaming| renaming.id == Named::Layer(layer));
        if named && renaming.as_ref().is_some_and(|renaming| renaming.fresh) {
            // (Where it can be seen, to be typed.)
            ui.scroll_to_rect(rect, None);
        }
        if self.reveal == Some(id) {
            ui.scroll_to_rect(rect, Some(Align::Center));
        }
        if !ui.is_rect_visible(rect) && !named {
            return Row { rect, ask, taken };
        }

        let painter = ui.painter();
        if picked || held {
            painter.rect_filled(rect, CornerRadius::ZERO, colors.accent_wash_soft());
        } else if response.hovered() {
            painter.rect_filled(rect, CornerRadius::ZERO, colors.quiet_fill());
        }
        if !last {
            let under = Stroke::new(1.0, colors.divider);
            painter.hline((rect.left() + 14.0)..=rect.right(), rect.bottom() - 0.5, under);
        }
        let share = if object.hidden { pictures::OFF } else { 1.0 };
        let middle = rect.center().y;

        // Its thread, where it comes in the sewing, and a picture of it:
        // set in, under the row of the folder or the group it's in.
        let set_in = rect.with_min_x(rect.left() + level as f32 * INDENT);
        let words_from = pictures.lead(ui, set_in, object, number);

        // Its name, and under it how many stitches it is; or the field
        // its name is typed in.
        let room = ends - 4.0 - words_from;
        if named {
            let field = Rect::from_min_max(pos2(words_from - 6.0, middle - 13.0), pos2(ends - 2.0, middle + 13.0));
            match name_field(ui, field, within.with("name"), renaming) {
                Some(Some(name)) => ask = Some(Ask::Name(layer, name)),
                // (Given up: the name it has stays.)
                Some(None) => *renaming = None,
                None => {}
            }
        } else {
            let ink = faded(colors.text, share);
            let called = widgets::fitted(ui, name, theme::font(14.0, SEMIBOLD), ink, room);
            ui.painter().galley(pos2(words_from, middle - 17.0), called, ink);
            let counted = ui.painter().text(
                pos2(words_from, middle + 10.0),
                Align2::LEFT_CENTER,
                said.stitches(pictures.stitches(id)),
                theme::regular(11.0),
                faded(colors.text_secondary, share),
            );
            // Its sign, where something's likely to go wrong with it:
            // in the color of the worst of it, with what to hover for.
            if let Some(worst) = issues::worst(flagged.iter().copied()) {
                let sign = Rect::from_center_size(pos2(counted.right() + 5.0 + 6.0, middle + 10.0), Vec2::splat(12.0));
                icons::paint(ui.painter(), Icon::Issue, sign, issues::ink(worst, colors));
                let flag = ui.interact(sign.expand(3.0), within.with("flag"), Sense::hover());
                flag.widget_info(|| WidgetInfo::labeled(Role::Image, true, said.has_issues));
                let titles: Vec<&str> = flagged.iter().map(|issue| issue.title()).collect();
                flag.on_hover_text(titles.join("\n"));
            }
        }

        if lettered {
            let opened = self.lettered.contains(&id);
            let (way, does) = if opened {
                (Icon::Opened, said.hide_letters)
            } else {
                (Icon::Shut, said.show_letters)
            };
            let arrow = Rect::from_min_max(pos2(ends, rect.top()), pos2(switches, rect.bottom()));
            let does = format!("{does} {name}");
            let ink = faded(colors.text_secondary, share);
            if switch(ui, arrow, within.with("letters"), way, 14.0, ink, does, opened).clicked() {
                ask = Some(Ask::Letters(id));
            }
        }
        let at = Rect::from_min_max(pos2(switches, rect.top()), rect.right_bottom());
        ask = (switches_of(ui, at, within, name, picked, object.hidden, object.locked))
            .map(|switch| match switch {
                Switch::Check => Ask::Toggle(layer),
                Switch::Eye => Ask::Hide(layer, !object.hidden),
                Switch::Lock => Ask::Lock(layer, !object.locked),
            })
            .or(ask);
        Row { rect, ask, taken }
    }

    /// The row of a picture laid on the cloth to draw over: a layer's
    /// row in all but what it begins with. Where a layer that's sewn
    /// has its thread and its place in the sewing, it has the button
    /// that opens the slider it's shown more strongly or less by; then
    /// a small picture of it, its name over what it is, and its check,
    /// its eye and its lock. Faded while it's off the cloth. Pressed
    /// and dragged, it's taken to be laid elsewhere among the pictures.
    /// With its row, whether its slider is to be put away, for a press
    /// elsewhere.
    fn reference_row(
        &self,
        ui: &mut Ui,
        document: &Document,
        reference: &Reference,
        last: bool,
        held: bool,
        renaming: &mut Option<Renaming>,
    ) -> (Row, bool) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let id = reference.id;
        let layer = Layer::Picture(id);
        let name = document.reference_name(id);
        let picked = document.picked_references().contains(&id);

        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
        let switches = rect.right() - 4.0 - 3.0 * SWITCH;
        let main = Rect::from_min_max(rect.min, pos2(switches, rect.bottom()));
        let within = ui.scope_id().with(("reference", id.0));
        let response = ui.interact(main, within, Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, picked, name));
        // (Dragged: pulled from where it was pressed, not held there.)
        let taken = !held && panels::pulled(ui, &response);
        let mut ask = pressed(ui, &response, layer, reference.locked, |_, _| {});

        let named = renaming
            .as_ref()
            .is_some_and(|renaming| renaming.id == Named::Layer(layer));
        if named && renaming.as_ref().is_some_and(|renaming| renaming.fresh) {
            // (Where it can be seen, to be typed.)
            ui.scroll_to_rect(rect, None);
        }
        let open = self.opacity_of == Some(id);
        if !ui.is_rect_visible(rect) && !open && !named {
            return (Row { rect, ask, taken }, false);
        }

        let painter = ui.painter();
        if picked || held {
            painter.rect_filled(rect, CornerRadius::ZERO, colors.accent_wash_soft());
        } else if response.hovered() {
            painter.rect_filled(rect, CornerRadius::ZERO, colors.quiet_fill());
        }
        if !last {
            let under = Stroke::new(1.0, colors.divider);
            painter.hline((rect.left() + 14.0)..=rect.right(), rect.bottom() - 0.5, under);
        }
        let share = if reference.hidden { pictures::OFF } else { 1.0 };
        let middle = rect.center().y;

        // Where a layer that's sewn has its thread and its place in
        // the sewing: how strongly it shows. Pressed, the slider that's
        // set by; pressed again, it's put away.
        let percent = (reference.strength * 100.0).round();
        let ink = if open { colors.accent } else { colors.text_secondary };
        let lead = Rect::from_min_max(
            pos2(rect.left() + OPACITY_FROM, rect.top()),
            pos2(rect.left() + OPACITY_FROM + SWITCH, rect.bottom()),
        );
        let opacity = switch(
            ui,
            lead,
            within.with("opacity"),
            Icon::Opacity,
            15.0,
            ink,
            format!("{} {name}", said.opacity),
            open,
        );
        if opacity.clicked() {
            ask = Some(Ask::Opacity((!open).then_some(id)));
        }
        let mut press_elsewhere = false;
        if open {
            let (set, away) = opacity_slider(&opacity, percent);
            if let Some(percent) = set {
                ask = Some(Ask::Fade(id, percent / 100.0));
            } else if away && !opacity.clicked() {
                press_elsewhere = true;
            }
        }

        // A picture of it; its name, and under it what it is; or the
        // field its name is typed in.
        let drawn = (document.design.image(reference.image)).and_then(|image| references::drawn(ui.ctx(), image));
        let words_from = pictures::reference(ui, rect, drawn, share);
        let room = switches - 4.0 - words_from;
        if named {
            let field = Rect::from_min_max(
                pos2(words_from - 6.0, middle - 13.0),
                pos2(switches - 2.0, middle + 13.0),
            );
            match name_field(ui, field, within.with("name"), renaming) {
                Some(Some(name)) => ask = Some(Ask::Name(layer, name)),
                // (Given up: the name it has stays.)
                Some(None) => *renaming = None,
                None => {}
            }
        } else {
            let ink = faded(colors.text, share);
            let called = widgets::fitted(ui, name, theme::font(14.0, SEMIBOLD), ink, room);
            ui.painter().galley(pos2(words_from, middle - 17.0), called, ink);
            ui.painter().text(
                pos2(words_from, middle + 10.0),
                Align2::LEFT_CENTER,
                said.a_reference_image,
                theme::regular(11.0),
                faded(colors.text_secondary, share),
            );
        }

        let at = Rect::from_min_max(pos2(switches, rect.top()), rect.right_bottom());
        ask = (switches_of(ui, at, within, name, picked, reference.hidden, reference.locked))
            .map(|switch| match switch {
                Switch::Check => Ask::Toggle(layer),
                Switch::Eye => Ask::Hide(layer, !reference.hidden),
                Switch::Lock => Ask::Lock(layer, !reference.locked),
            })
            .or(ask);
        (Row { rect, ask, taken }, press_elsewhere)
    }
}

/// What the thread does after a letter is called: left to Broidy, or
/// as the Sequence panel calls it after an object.
fn link_called(how: Option<Link>) -> &'static str {
    let said = words();
    match how {
        None => said.automatic,
        Some(Link::Trim) => said.trim_after,
        Some(Link::Jump) => said.jump_to_next,
        Some(Link::Run) => said.run_to_next,
    }
}

/// A picture of it, about `middle`: a ring of dashes, left to Broidy;
/// or the Sequence panel's picture of it.
fn link_picture(ui: &Ui, how: Option<Link>, middle: egui::Pos2, ink: Color32) {
    let after = match how {
        None => {
            let sign = Rect::from_center_size(middle, Vec2::splat(15.0));
            return icons::paint(ui.painter(), Icon::Automatic, sign, ink);
        }
        Some(Link::Trim) => After::Trim,
        Some(Link::Jump) => After::Jump,
        Some(Link::Run) => After::Run,
    };
    sequence::picture(ui, after, middle, ink);
}

/// The row of one of a text's letters (`at` of so many, counted from
/// none), under the text's and set in from it: a picture of its thread,
/// what it says and how many stitches it is; and, unless it's the last,
/// the button for what the thread does after it on its way to the
/// next, with a menu of what it can: in the accent, once that's said,
/// and not to be pressed while the text is locked. A click on the row
/// picks the text. Faded while the text is off the cloth.
fn letter_row(
    ui: &mut Ui,
    document: &Document,
    object: &Object,
    letter: &Letter,
    (at, of): (usize, usize),
    level: usize,
    last: bool,
) -> Option<Ask> {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let id = object.id;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEAD), Sense::hover());
    let within = ui.scope_id().with(("letter", id.0, at));
    let middle = rect.center().y;
    let mut ask = None;

    let button = Rect::from_center_size(pos2(rect.right() - 4.0 - SWITCH / 2.0, middle), Vec2::splat(26.0));
    let how = object.lettering.as_ref().and_then(|lettering| lettering.linked(at));
    let locked = document.design.is_locked(object);
    let pressed = (at + 1 < of).then(|| {
        let pressed = ui.interact(button, within.with("after"), Sense::click());
        pressed.widget_info(|| WidgetInfo::labeled(Role::Button, !locked, said.after_letter(at + 1)));
        let pressed = pressed.on_hover_text(format!("{}: {}", said.after_this_letter, link_called(how)));
        if !locked {
            egui::Popup::menu(&pressed)
                .align(egui::RectAlign::BOTTOM_END)
                .gap(4.0)
                .show(|ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
                    for way in LINKS {
                        let drawn = |ui: &Ui, middle, ink| link_picture(ui, way, middle, ink);
                        if sequence::choice(ui, link_called(way), way == how, drawn).clicked() {
                            ask = Some(Ask::Link(id, at, way));
                            ui.close();
                        }
                    }
                });
        }
        pressed
    });
    let ends = pressed.as_ref().map_or(rect.right(), |_| button.left() - 2.0);
    let body = Rect::from_min_max(rect.min, pos2(ends, rect.bottom()));
    let body = ui.interact(body, within, Sense::click());
    let picked = document.selection().contains(&id);
    body.widget_info(|| WidgetInfo::selected(Role::Button, true, picked, &letter.said));
    if body.clicked() {
        ask = Some(Ask::Pick(Layer::Object(id)));
    }
    if !ui.is_rect_visible(rect) {
        return ask;
    }

    let painter = ui.painter();
    if picked {
        painter.rect_filled(rect, CornerRadius::ZERO, colors.accent_wash_soft());
    } else if body.hovered() {
        painter.rect_filled(rect, CornerRadius::ZERO, colors.quiet_fill());
    }
    if !last {
        let under = Stroke::new(1.0, colors.divider);
        painter.hline((rect.left() + 14.0)..=rect.right(), rect.bottom() - 0.5, under);
    }
    let share = if object.hidden { pictures::OFF } else { 1.0 };
    // Its picture, set in under the text's; what it says and, after
    // that, how many stitches it is.
    let left = rect.left() + (level + 1) as f32 * INDENT + 46.0;
    pictures::letter(ui, pos2(left + pictures::LETTER_ACROSS / 2.0, middle), letter, share);
    let words_from = left + pictures::LETTER_ACROSS + 10.0;
    let count = said.stitches(letter.stitches);
    let counted = painter.layout_no_wrap(count, theme::regular(11.0), colors.text_secondary);
    let room = (ends - 4.0 - words_from - counted.size().x - 8.0).max(20.0);
    let ink = faded(colors.text, share);
    let called = widgets::fitted(ui, &letter.said, theme::font(13.0, SEMIBOLD), ink, room);
    let after = words_from + called.size().x + 8.0;
    painter.galley(pos2(words_from, middle - called.size().y / 2.0), called, ink);
    let ink = faded(colors.text_secondary, share);
    painter.galley(pos2(after, middle - counted.size().y / 2.0), counted, ink);

    if let Some(pressed) = pressed {
        let ground = if !locked && (pressed.is_pointer_button_down_on() || pressed.hovered()) {
            colors.pressed_fill()
        } else {
            colors.quiet_fill()
        };
        painter.rect_filled(button, CornerRadius::same(7), ground);
        // (In the accent, once it's said what the thread does here.)
        let ink = if how.is_some() { colors.accent } else { colors.icon() };
        let ink = faded(ink, if locked { 0.35 } else { share });
        link_picture(ui, how, button.center(), ink);
    }
    ask
}

/// What a press on a layer's row asks for: a click picks it, alone;
/// with Ctrl (or ⌘) held, with the others picked, or lets it go; with
/// Shift held, with all from the one last clicked to it. Clicked
/// twice, it's given another name. And its menu: another name for it;
/// another of it; or none of it, unless it's locked.
fn pressed(
    ui: &Ui,
    row: &Response,
    layer: Layer,
    locked: bool,
    more: impl FnOnce(&mut Ui, &mut Option<Ask>),
) -> Option<Ask> {
    let said = words();
    let mut ask = None;
    // (Ctrl on a Mac too, beside its own ⌘.)
    let keys = ui.input(|input| input.modifiers);
    let (also, through) = (keys.command || keys.ctrl, keys.shift);
    if row.clicked() {
        ask = Some(match (through, also) {
            (true, _) => Ask::Through(layer, also),
            (false, true) => Ask::Toggle(layer),
            (false, false) => Ask::Pick(layer),
        });
    }
    if row.double_clicked() && !also && !through {
        ask = Some(Ask::Rename(layer));
    }
    row.context_menu(|ui| {
        if ui.button(said.rename).clicked() {
            ask = Some(Ask::Rename(layer));
        }
        if ui.button(said.copy).clicked() {
            ask = Some(Ask::Copy(layer));
        }
        if !locked && ui.button(said.delete).clicked() {
            ask = Some(Ask::Delete(layer));
        }
        more(ui, &mut ask);
    });
    ask
}

/// The objects a folder or a group holds, in the order they're sewn.
fn held_by(design: &Design, head: Head) -> Vec<ObjectId> {
    match head {
        Head::Folder(id) => design.layer_objects(Some(id)),
        Head::Group(id) => design.group_objects(id),
    }
}

/// The three buttons at a row's right, in `at`, for the layer called
/// `name`. Its check: on, it's one of the ones picked; off, it isn't.
/// Its eye and its lock: plain while they're off, in the accent on.
/// Gives the one that was pressed.
#[allow(clippy::too_many_arguments)]
fn switches_of(
    ui: &mut Ui,
    at: Rect,
    within: egui::Id,
    name: &str,
    picked: bool,
    hidden: bool,
    locked: bool,
) -> Option<Switch> {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let place = |k: f32| {
        Rect::from_min_max(
            pos2(at.left() + k * SWITCH, at.top()),
            pos2(at.left() + (k + 1.0) * SWITCH, at.bottom()),
        )
    };
    let on = |on: bool| if on { colors.accent } else { colors.text_secondary };
    let mut asked = None;
    let (icon, ink, does) = if picked {
        (Icon::CheckCircle, colors.accent, said.deselect_layer)
    } else {
        (Icon::Unchecked, faded(colors.text, 0.3), said.select_layer)
    };
    let does = format!("{does} {name}");
    if switch(ui, place(0.0), within.with("check"), icon, 18.0, ink, does, picked).clicked() {
        asked = Some(Switch::Check);
    }
    let (icon, does) = if hidden {
        (Icon::Hidden, said.show_layer)
    } else {
        (Icon::Eye, said.hide_layer)
    };
    let does = format!("{does} {name}");
    if switch(ui, place(1.0), within.with("eye"), icon, 15.0, on(hidden), does, hidden).clicked() {
        asked = Some(Switch::Eye);
    }
    let (icon, does) = if locked {
        (Icon::Locked, said.unlock_layer)
    } else {
        (Icon::Unlocked, said.lock_layer)
    };
    let does = format!("{does} {name}");
    if switch(
        ui,
        place(2.0),
        within.with("lock"),
        icon,
        15.0,
        on(locked),
        does,
        locked,
    )
    .clicked()
    {
        asked = Some(Switch::Lock);
    }
    asked
}

/// How strongly something shows, as it's said: "50%".
fn percentage(percent: f64) -> String {
    format!("{}%", percent.round() as i64)
}

/// The slider a reference picture is shown more strongly or less by,
/// in a popover under its button: from not at all, at the left, to as
/// it is. Gives what it's set to, where it's set otherwise; and whether
/// it's to be put away, for a press elsewhere.
fn opacity_slider(button: &Response, percent: f64) -> (Option<f64>, bool) {
    let ctx = button.ctx.clone();
    let colors = theme::palette(&ctx);
    let said = words();
    let mut open = true;
    let mut set = None;
    let frame = egui::Frame::popup(&ctx.global_style())
        .inner_margin(Margin::same(16))
        .corner_radius(theme::TILE);
    let shown = egui::Popup::from_response(button)
        .id(egui::Id::unique("reference-opacity"))
        .open_bool(&mut open)
        .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
        .align(egui::RectAlign::BOTTOM_START)
        .gap(6.0)
        .frame(frame)
        .show(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 8.0);
            let set_to = percentage(percent);
            let across = OPACITY_ENDS + OPACITY + OPACITY_ENDS;
            let (title, _) = ui.allocate_exact_size(vec2(across, 22.0), Sense::hover());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let end = |ui: &mut Ui, words: &str| {
                    let (room, _) = ui.allocate_exact_size(vec2(OPACITY_ENDS, 22.0), Sense::hover());
                    widgets::words_at(
                        ui,
                        room.center(),
                        Align2::CENTER_CENTER,
                        words,
                        theme::regular(11.0),
                        colors.text_secondary,
                    );
                };
                end(ui, "0%");
                let mut value = percent;
                let usual = Some(broidy_engine::model::Reference::USUAL_STRENGTH * 100.0);
                if widgets::slider(ui, said.opacity, &mut value, usual, 0.0..=100.0, 1.0, OPACITY, &set_to).changed() {
                    set = Some(value);
                }
                end(ui, "100%");
            });
            // Over it, what it's set to: as it is now, where it was
            // set otherwise just now.
            widgets::words_at(
                ui,
                title.center(),
                Align2::CENTER_CENTER,
                &format!("{} {}", said.opacity, percentage(set.unwrap_or(percent))),
                theme::font(15.0, SEMIBOLD),
                colors.text,
            );
        });
    let away = shown.is_some_and(|shown| shown.response.clicked_elsewhere()) && !button.clicked();
    (set, !open || away)
}

/// One of a row's buttons: its icon alone, with what it does to hover
/// for. (The Sequence panel's eye is one too.)
#[allow(clippy::too_many_arguments)]
pub(crate) fn switch(
    ui: &mut Ui,
    rect: Rect,
    id: egui::Id,
    icon: Icon,
    across: f32,
    ink: Color32,
    does: String,
    on: bool,
) -> Response {
    let colors = theme::palette(ui.ctx());
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, &does));
    if ui.is_rect_visible(rect) {
        let ground = Rect::from_center_size(rect.center(), Vec2::splat(26.0));
        if response.is_pointer_button_down_on() {
            ui.painter()
                .rect_filled(ground, CornerRadius::same(6), colors.pressed_fill());
        } else if response.hovered() {
            ui.painter()
                .rect_filled(ground, CornerRadius::same(6), colors.quiet_fill());
        }
        icons::paint(
            ui.painter(),
            icon,
            Rect::from_center_size(rect.center(), Vec2::splat(across)),
            ink,
        );
    }
    response.on_hover_text(does)
}

/// The field a layer's name is typed in, in its row. Once it's left:
/// what was typed, or nothing where Escape gave it up.
fn name_field(ui: &mut Ui, field: Rect, id: egui::Id, renaming: &mut Option<Renaming>) -> Option<Option<String>> {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let renaming = renaming.as_mut()?;
    let corners = CornerRadius::same(5);
    ui.painter().rect_filled(field, corners, colors.field);
    (ui.painter()).rect_stroke(field, corners, Stroke::new(1.0, colors.accent), StrokeKind::Inside);
    // (What's typed keeps clear of the field's edge.)
    let typed = field.shrink2(vec2(6.0, 0.0));
    let within = egui::UiBuilder::new()
        .max_rect(typed)
        .layout(Layout::left_to_right(Align::Center));
    let mut inside = ui.new_child(within);
    inside.spacing_mut().interact_size.y = typed.height();
    let output = egui::TextEdit::singleline(&mut renaming.typed)
        .id(id)
        .font(theme::font(13.0, MEDIUM))
        .text_color(colors.text)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .desired_width(typed.width())
        .min_size(typed.size())
        .align(Align2::LEFT_CENTER)
        .show(&mut inside);
    let response = output.response.response.clone();
    response.widget_info(|| WidgetInfo::text_edit(true, "", &renaming.typed, said.name));
    if renaming.fresh {
        // The keys are its own, and what's typed takes the place of
        // the name there is.
        response.request_focus();
        let mut state = output.state;
        let all = egui::text_selection::CCursorRange::select_all_str(&renaming.typed);
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), id);
        renaming.fresh = false;
        ui.ctx().request_repaint();
        return None;
    }
    if response.lost_focus() {
        let left = ui.input(|input| input.key_pressed(Key::Escape));
        return Some((!left).then(|| renaming.typed.clone()));
    }
    None
}
