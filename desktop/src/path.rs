//! The Path panel: objects made from the ones picked, in a panel of
//! the work area (see [`crate::panels`] for what a panel does).
//!
//! Down the panel, a row each with its picture and its name, in four
//! groups with a line between them, as a drawing program's Path menu
//! has them: shapes made of shapes (Union, Difference, Intersection,
//! Exclusion, Division, Cut Path); objects made one and taken apart
//! (Combine, Break Apart, Split Path, Split into Columns); what
//! overlaps made what
//! doesn't (Fracture, Flatten); and lettering made a shape, and
//! lettering again (Create Outlines, Restore Lettering, which the Edit
//! menu has too). The shape in front is the one sewn last. A row pressed does it to what's picked, as one change to go
//! back over, and what's made is what's picked. Under a last line,
//! Sides and Points opens the popover the bar under the cloth opens
//! with its button of that name, beside the row: a polygon's sides and
//! a star's points, set again (see [`crate::sides`]).
//!
//! All fifteen are always there. One that can't be done with what's
//! picked is faint, and says what it wants picked when the pointer
//! rests on it, under what it makes. One that found nothing to do (two
//! shapes that don't overlap have nothing in common) changes nothing,
//! and the panel's foot says so for a while; otherwise the foot says
//! how many layers are picked.

use crate::document::Document;
use crate::icons::{self, Icon};
use crate::panels;
use crate::sides::SidesPopover;
use crate::stitch::rule;
use crate::theme::{self, faded};
use crate::widgets;
use crate::words::words;
use broidy_engine::model::{ObjectId, Pathfinder};
use eframe::egui::{
    self, Align2, CornerRadius, Margin, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};

/// How far in from the panel's sides its rows are, and how far in
/// from a row's left its picture is.
const SIDE: i8 = 8;
const BEFORE: f32 = 6.0;
/// How tall a row is, and its picture across.
const ROW: f32 = 30.0;
const PICTURE: f32 = 17.0;
/// How wide what a row says of itself is, at most.
const TIP_WIDE: f32 = 260.0;
/// How long the foot says that nothing was changed, seconds.
const SAID_FOR: f64 = 4.0;

/// A way of making objects from the ones picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Way {
    /// All the shapes as one, the one in front's.
    Union,
    /// The shape at the back, less what the others cover.
    Difference,
    /// Where the shapes all overlap.
    Intersection,
    /// What the shapes cover, less where they overlap.
    Exclusion,
    /// Each shape cut in pieces by the one in front, which goes.
    Division,
    /// Outlines and lines cut where the outline of the shape in front
    /// crosses them.
    CutPath,
    /// The objects as one, drawn with the lines of them all.
    Combine,
    /// Each line an object is drawn with, an object.
    BreakApart,
    /// Each separate piece of an object, an object, its holes in it.
    SplitPath,
    /// Each satin column found in a shape or a letter, an object.
    SplitColumns,
    /// Every part the shapes' outlines cut each other into, a shape.
    Fracture,
    /// Each shape less what's hidden under the ones in front of it.
    Flatten,
    /// The lettering picked, shapes like any other.
    CreateOutlines,
    /// The shapes picked that were made of lettering, lettering again.
    RestoreLettering,
}

/// What a way wants picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Needs {
    Shapes,
    Cut,
    Objects,
    Lines,
    Pieces,
    Columns,
    Lettering,
    Outlines,
}

impl Way {
    /// All of them, in the panel's order.
    pub const ALL: [Way; 14] = [
        Way::Union,
        Way::Difference,
        Way::Intersection,
        Way::Exclusion,
        Way::Division,
        Way::CutPath,
        Way::Combine,
        Way::BreakApart,
        Way::SplitPath,
        Way::SplitColumns,
        Way::Fracture,
        Way::Flatten,
        Way::CreateOutlines,
        Way::RestoreLettering,
    ];

    /// The groups they're in down the panel, a line between.
    const GROUPS: [&'static [Way]; 4] = [
        &[
            Way::Union,
            Way::Difference,
            Way::Intersection,
            Way::Exclusion,
            Way::Division,
            Way::CutPath,
        ],
        &[Way::Combine, Way::BreakApart, Way::SplitPath, Way::SplitColumns],
        &[Way::Fracture, Way::Flatten],
        &[Way::CreateOutlines, Way::RestoreLettering],
    ];

    fn place(self) -> usize {
        Way::ALL.iter().position(|other| *other == self).unwrap_or(0)
    }

    /// What it's called.
    pub fn name(self) -> &'static str {
        match self {
            Way::CreateOutlines => words().create_outlines,
            Way::RestoreLettering => words().restore_lettering,
            _ => words().path_ways[self.place()].0,
        }
    }

    /// What it makes, in a line.
    pub fn makes(self) -> &'static str {
        match self {
            Way::CreateOutlines => words().outlines_make[0],
            Way::RestoreLettering => words().outlines_make[1],
            _ => words().path_ways[self.place()].1,
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Way::Union => Icon::Unite,
            Way::Difference => Icon::MinusFront,
            Way::Intersection => Icon::Intersect,
            Way::Exclusion => Icon::Exclude,
            Way::Division => Icon::Division,
            Way::CutPath => Icon::CutPath,
            Way::Combine => Icon::Combine,
            Way::BreakApart => Icon::BreakApart,
            Way::SplitPath => Icon::SplitPath,
            Way::SplitColumns => Icon::SplitColumns,
            Way::Fracture => Icon::Divide,
            Way::Flatten => Icon::Trim,
            Way::CreateOutlines => Icon::CreateOutlines,
            Way::RestoreLettering => Icon::Type,
        }
    }

    fn needs(self) -> Needs {
        match self {
            Way::CutPath => Needs::Cut,
            Way::Combine => Needs::Objects,
            Way::BreakApart => Needs::Lines,
            Way::SplitPath => Needs::Pieces,
            Way::SplitColumns => Needs::Columns,
            Way::CreateOutlines => Needs::Lettering,
            Way::RestoreLettering => Needs::Outlines,
            _ => Needs::Shapes,
        }
    }

    /// What it wants picked, said.
    fn wants(self) -> &'static str {
        match self.needs() {
            Needs::Lettering => words().outlines_need[0],
            Needs::Outlines => words().outlines_need[1],
            needs => words().path_needs[needs as usize],
        }
    }

    /// Does it to what's picked: one change, and what's made is what's
    /// picked. False, with nothing changed, where there's nothing for
    /// it to do.
    pub fn make(self, document: &mut Document) -> bool {
        match self {
            Way::Union => document.combine_selection(Pathfinder::Unite),
            Way::Difference => document.combine_selection(Pathfinder::MinusFront),
            Way::Intersection => document.combine_selection(Pathfinder::Intersect),
            Way::Exclusion => document.combine_selection(Pathfinder::Exclude),
            Way::Division => document.cut_selection_by_front(),
            Way::CutPath => document.cut_selection_outlines(),
            Way::Combine => document.unite_selection_lines(),
            Way::BreakApart => document.take_selection_apart(false),
            Way::SplitPath => document.take_selection_apart(true),
            Way::SplitColumns => document.split_columns_picked(),
            Way::Fracture => document.combine_selection(Pathfinder::Divide),
            Way::Flatten => document.combine_selection(Pathfinder::Trim),
            Way::CreateOutlines => document.create_outlines_picked(),
            Way::RestoreLettering => document.restore_lettering_picked(),
        }
    }
}

/// What there is among the objects picked for the ways to work on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Room {
    /// Two shapes or more that others can be made from.
    shapes: bool,
    /// A shape, and something for its outline to cut.
    cut: bool,
    /// Two objects or more that can be made one.
    objects: bool,
    /// An object drawn with more than one line.
    lines: bool,
    /// An object in separate pieces.
    pieces: bool,
    /// A satin with more than one column found in it.
    columns: bool,
    /// Lettering, to make outlines of.
    lettering: bool,
    /// A shape that was made of lettering, in a font there is.
    outlines: bool,
}

impl Room {
    fn of(document: &Document) -> Room {
        let (design, picked) = (&document.design, document.selection());
        Room {
            shapes: design.shapes_of(picked).len() >= 2,
            cut: design.cut_with(picked).is_some(),
            objects: design.combinable(picked).len() >= 2,
            lines: picked.iter().any(|id| design.comes_apart(*id, false) > 0),
            pieces: picked.iter().any(|id| design.comes_apart(*id, true) > 0),
            columns: document.can_split_columns(),
            lettering: document.can_create_outlines(),
            outlines: document.can_restore_lettering(),
        }
    }

    fn has(self, needs: Needs) -> bool {
        match needs {
            Needs::Shapes => self.shapes,
            Needs::Cut => self.cut,
            Needs::Objects => self.objects,
            Needs::Lines => self.lines,
            Needs::Pieces => self.pieces,
            Needs::Columns => self.columns,
            Needs::Lettering => self.lettering,
            Needs::Outlines => self.outlines,
        }
    }
}

/// The Path panel, and what it keeps from one drawing to the next.
#[derive(Default)]
pub struct PathPanel {
    /// What there is to work on among the objects picked, and the
    /// design and the picking that's so of.
    room: Option<((u64, Vec<ObjectId>), Room)>,
    /// A way found nothing to do: the foot says so until then, by the
    /// window's clock.
    unchanged_until: Option<f64>,
    /// The sides of the polygons picked and the points of the stars,
    /// where they're being set.
    sides: SidesPopover,
}

impl PathPanel {
    /// What there is to work on: looked for again when the design or
    /// what's picked is another.
    fn room(&mut self, document: &Document) -> Room {
        let of = (document.planned(), document.selection().to_vec());
        match &self.room {
            Some((looked, room)) if *looked == of => *room,
            _ => {
                let room = Room::of(document);
                self.room = Some((of, room));
                room
            }
        }
    }

    /// Shuts the popover of sides and points at Escape, where it's open.
    /// (To be heard before the cloth is: there, Escape lets go of
    /// what's picked.)
    pub(crate) fn hear(&mut self, ctx: &egui::Context, document: &mut Document) {
        self.sides.hear(ctx, document);
    }

    /// Whether a way can be done with what's picked.
    pub fn can(&mut self, document: &Document, way: Way) -> bool {
        self.room(document).has(way.needs())
    }

    /// The panel under its head, in the room it's given: its rows,
    /// and its foot.
    pub fn show(&mut self, ui: &mut Ui, document: &mut Document) {
        let now = ui.input(|input| input.time);
        if self.unchanged_until.is_some_and(|until| now >= until) {
            self.unchanged_until = None;
        }
        let said = words();
        let picked = document.selection().len() + document.picked_references().len();
        let foot = match self.unchanged_until {
            Some(until) => {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64((until - now).max(0.0)));
                said.path_unchanged.to_string()
            }
            None if picked == 0 => String::new(),
            None => said.layer_count(picked),
        };
        let room = panels::foot(ui, foot);
        let there = self.room(document);
        let regulars = document.regulars();
        let (mut pressed, mut sides) = (None, None);
        let mut list = panels::list(ui, room);
        egui::ScrollArea::vertical().auto_shrink(false).show(&mut list, |ui| {
            egui::Frame::new()
                .inner_margin(Margin::symmetric(SIDE, 8))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    ui.set_width(ui.available_width());
                    for (at, group) in Way::GROUPS.iter().enumerate() {
                        if at > 0 {
                            ui.add_space(6.0);
                            rule(ui);
                            ui.add_space(6.0);
                        }
                        for &way in *group {
                            let (name, makes, wants) = (way.name(), way.makes(), way.wants());
                            if row(ui, (name, way.icon()), (makes, wants), there.has(way.needs()), false).clicked() {
                                pressed = Some(way);
                            }
                        }
                    }
                    ui.add_space(6.0);
                    rule(ui);
                    ui.add_space(6.0);
                    let said = (said.sides_and_points, Icon::SidesAndPoints);
                    let tip = (words().sides_points_makes, words().sides_points_wants);
                    sides = Some(row(ui, said, tip, !regulars.is_empty(), self.sides.is_open()));
                });
        });
        if let Some(way) = pressed {
            self.sides.shut(document);
            self.unchanged_until = (!way.make(document)).then_some(now + SAID_FOR);
        }
        if let Some(sides) = sides {
            if sides.clicked() {
                self.sides.toggle(document);
            }
            (self.sides).show(&sides, egui::RectAlign::LEFT, "path-sides", &regulars, document);
        }
    }
}

/// A row of the panel: its name and picture, pressed to do what it
/// does. One that can't be done with what's picked is at 35%; one
/// that's `on` (its popover open) is filled. The pointer resting on it,
/// what it makes; and, where it can't be done, what it wants picked.
fn row(ui: &mut Ui, (name, icon): (&str, Icon), (makes, wants): (&str, &str), enabled: bool, on: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(7);
        if enabled && response.is_pointer_button_down_on() {
            ui.painter().rect_filled(rect, corners, colors.pressed_fill());
        } else if enabled && (on || response.hovered()) {
            ui.painter().rect_filled(rect, corners, colors.quiet_fill());
        }
        if response.has_focus() {
            let ring = Stroke::new(2.0, colors.accent);
            ui.painter().rect_stroke(rect, corners, ring, StrokeKind::Inside);
        }
        let share = if enabled { 1.0 } else { 0.35 };
        let middle = pos2(rect.left() + BEFORE + PICTURE / 2.0, rect.center().y);
        let picture = egui::Rect::from_center_size(middle, Vec2::splat(PICTURE));
        icons::paint(ui.painter(), icon, picture, faded(colors.icon(), share));
        widgets::words_at(
            ui,
            pos2(picture.right() + 10.0, rect.center().y),
            Align2::LEFT_CENTER,
            name,
            theme::regular(13.0),
            faded(colors.text, share),
        );
    }
    response.on_hover_ui(|ui| {
        ui.set_max_width(TIP_WIDE);
        ui.add(egui::Label::new(makes).wrap());
        if !enabled {
            let wants = egui::RichText::new(wants).color(colors.text_secondary);
            ui.add(egui::Label::new(wants).wrap());
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use broidy_engine::geom::{self, FillRule, Path, pt};
    use broidy_engine::model::{Color, Design, FillStitch, Hoop, Object, RunStitch, SatinColumn, SatinStitch, Stitch};

    fn boxed(x: f64, y: f64, side: f64) -> Object {
        let path = Path::rect(geom::Rect::new(pt(x, y), pt(x + side, y + side)));
        Object::new(path, Stitch::Fill(FillStitch::default()), Color::BLACK)
    }

    fn line(y: f64) -> Object {
        let path = Path::line(pt(-5.0, y), pt(40.0, y));
        Object::new(path, Stitch::Run(RunStitch::default()), Color::BLACK)
    }

    /// A design in a hoop 100 by 100, with these in it.
    fn document(objects: Vec<Object>) -> (Document, Vec<ObjectId>) {
        let mut design = Design::new("path");
        design.hoop = Hoop {
            width: 100.0,
            height: 100.0,
        };
        let ids = objects.into_iter().map(|object| design.add(object)).collect();
        (Document::of(design), ids)
    }

    /// Two squares 20 mm a side, the second over a corner of the first.
    fn two() -> Vec<Object> {
        vec![boxed(0.0, 0.0, 20.0), boxed(10.0, 10.0, 20.0)]
    }

    #[test]
    fn each_way_is_done_to_whats_picked_as_one_change_and_whats_made_is_picked() {
        // How many objects each leaves of two squares that overlap.
        for (way, left) in [
            (Way::Union, 1),
            (Way::Difference, 1),
            (Way::Intersection, 1),
            (Way::Exclusion, 1),
            (Way::Division, 2),
            (Way::CutPath, 2),
            (Way::Combine, 1),
            (Way::Fracture, 3),
            (Way::Flatten, 2),
        ] {
            let (mut document, ids) = document(two());
            document.select(&ids);
            assert!(PathPanel::default().can(&document, way), "{way:?}");
            assert!(way.make(&mut document), "{way:?}");
            assert_eq!(document.design.objects.len(), left, "{way:?}");
            assert_eq!(document.selection().len(), left, "{way:?}");
            assert!(document.can_undo());
            document.undo();
            assert_eq!(document.design.objects.len(), 2, "{way:?}");
        }
    }

    #[test]
    fn an_object_made_one_is_taken_apart_again_line_by_line_or_piece_by_piece() {
        // A square with a hole in it, and a square beside it, made one.
        let mut ring = boxed(0.0, 0.0, 20.0);
        ring.path.subpaths.extend(boxed(5.0, 5.0, 10.0).path.subpaths);
        ring.fill_rule = FillRule::EvenOdd;
        let (mut document, ids) = document(vec![ring, boxed(40.0, 0.0, 10.0)]);
        document.select(&ids);
        let mut panel = PathPanel::default();
        assert!(panel.can(&document, Way::Combine) && !panel.can(&document, Way::SplitPath));
        assert!(Way::Combine.make(&mut document));
        assert_eq!(document.selection(), &ids[1..]);
        // Piece by piece: the ring, its hole still in it, and the square.
        assert!(panel.can(&document, Way::SplitPath) && panel.can(&document, Way::BreakApart));
        assert!(Way::SplitPath.make(&mut document));
        assert_eq!((document.design.objects.len(), document.selection().len()), (2, 2));
        assert!(!panel.can(&document, Way::SplitPath) && panel.can(&document, Way::BreakApart));
        // Line by line: the hole is a square of its own.
        assert!(Way::BreakApart.make(&mut document));
        assert_eq!((document.design.objects.len(), document.selection().len()), (3, 3));
        assert!(!panel.can(&document, Way::BreakApart));
        // Each new one is named as a new object of its stitch is.
        let names: Vec<&str> = document.design.objects.iter().map(|o| o.name.as_str()).collect();
        assert!(
            names[1..].iter().all(|name| !name.is_empty()) && names[1] != names[2],
            "{names:?}"
        );
    }

    #[test]
    fn a_satin_with_columns_found_in_it_is_split_into_them_each_an_object() {
        // An H drawn as a shape and sewn in satin: two stems and a bar.
        let mut h = Path::new();
        for (x, y) in [
            (0.0, 0.0),
            (4.0, 0.0),
            (4.0, 13.0),
            (16.0, 13.0),
            (16.0, 0.0),
            (20.0, 0.0),
            (20.0, 30.0),
            (16.0, 30.0),
            (16.0, 17.0),
            (4.0, 17.0),
            (4.0, 30.0),
            (0.0, 30.0),
        ] {
            if h.subpaths.is_empty() {
                h.move_to(pt(x, y));
            } else {
                h.line_to(pt(x, y));
            }
        }
        h.close();
        let mut letter = Object::new(h, Stitch::Satin(SatinStitch::auto()), Color::BLACK);
        letter.name = "H".into();
        let (mut document, ids) = document(vec![letter, boxed(60.0, 60.0, 10.0), line(50.0)]);
        let mut panel = PathPanel::default();
        // Not a fill's nor a line's to do, nor with nothing picked.
        assert!(!panel.can(&document, Way::SplitColumns));
        document.select(&ids[1..]);
        assert!(!panel.can(&document, Way::SplitColumns) && !Way::SplitColumns.make(&mut document));
        assert!(!document.can_undo());
        // The satin, with the fill: its columns are objects, the first
        // of them the object there was, in a group by its name, each
        // by its name and number, and they're what's picked with the
        // fill left as it was.
        document.select(&ids[..2]);
        let parts = document.parts_of(ids[0]).len();
        assert!(parts >= 3, "{parts}");
        assert!(panel.can(&document, Way::SplitColumns) && Way::SplitColumns.make(&mut document));
        let picked = document.selection().to_vec();
        assert_eq!((picked.len(), picked[0], picked[parts]), (parts + 1, ids[0], ids[1]));
        let group = document.design.object(ids[0]).unwrap().group.expect("a group");
        assert_eq!(document.design.group_info(group).unwrap().name, "H");
        for (k, id) in picked[..parts].iter().enumerate() {
            let column = document.design.object(*id).unwrap();
            assert!(matches!(&column.stitch, Stitch::Satin(satin) if satin.column == SatinColumn::Rails));
            assert_eq!(
                (column.group, column.name.clone()),
                (Some(group), format!("H {}", k + 1))
            );
            // (One column has no parts to put in order.)
            assert!(document.parts_of(*id).is_empty());
        }
        // Nothing left to split, and one change to take back.
        assert!(!panel.can(&document, Way::SplitColumns));
        document.undo();
        assert_eq!(document.design.objects.len(), 3);
        assert!(!document.can_undo());
    }

    #[test]
    fn a_way_that_cant_be_done_with_whats_picked_says_so_and_changes_nothing() {
        // One shape alone, and a line that misses it.
        let (mut document, ids) = document(vec![boxed(0.0, 0.0, 20.0), line(50.0), boxed(60.0, 60.0, 10.0)]);
        let mut panel = PathPanel::default();
        assert!(Way::ALL.iter().all(|way| !panel.can(&document, *way)));
        document.select(&ids[..1]);
        assert!(Way::ALL.iter().all(|way| !panel.can(&document, *way)));
        // With the line: there's something to cut, and two to make one.
        document.select(&ids[..2]);
        let can: Vec<Way> = (Way::ALL.into_iter())
            .filter(|way| panel.can(&document, *way))
            .collect();
        assert_eq!(can, vec![Way::CutPath, Way::Combine]);
        // The shape's outline doesn't cross the line: nothing's cut.
        assert!(!Way::CutPath.make(&mut document) && !document.can_undo());
        // Two shapes apart have nothing in common, and neither cuts the other.
        document.select(&[ids[0], ids[2]]);
        assert!(panel.can(&document, Way::Intersection) && panel.can(&document, Way::Division));
        assert!(!Way::Intersection.make(&mut document) && !Way::Division.make(&mut document));
        assert!(!document.can_undo());
        assert_eq!(document.design.objects.len(), 3);
    }

    #[test]
    fn a_line_cut_by_a_shapes_outline_is_in_pieces_sewn_as_it_was() {
        let (mut document, ids) = document(vec![line(10.0), boxed(0.0, 0.0, 20.0)]);
        document.select(&ids);
        assert!(Way::CutPath.make(&mut document));
        // The line in three, and the shape gone.
        assert_eq!(document.design.objects.len(), 3);
        assert!(
            (document.design.objects.iter()).all(|object| matches!(object.stitch, Stitch::Run(_))),
            "{:?}",
            document.design.objects
        );
        assert!(document.design.object(ids[1]).is_none());
        assert_eq!(document.selection().len(), 3);
    }
}
