//! Annotate: comments put on the cloth for the agent. It's turned on
//! by its button in the Agent panel, beside Send; while it's on, a
//! click on the cloth pins a comment there and a drag marks a box,
//! and a small field by it takes what the comment says: Return keeps
//! it, Escape drops it. A comment on an object is that object's, and
//! goes where it goes. Each is a small numbered marker in the agent's
//! violet; those waiting are listed over the panel's field, where
//! they're taken away, and go with the next message, the agent told
//! what each says, where it is and what it's on. Once sent, they're
//! faded until the agent is done, then gone.

use crate::canvas::{AGENT, Canvas};
use crate::document::Document;
use crate::theme::{self, BOLD, faded};
use crate::words::words;
use broidy_engine::geom::{Point, Rect, Transform, pt};
use broidy_engine::model::{Design, Object, ObjectId};
use eframe::egui::{
    self, Align, Color32, CursorIcon, Key, Layout, Response, Role, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo,
    pos2, vec2,
};

/// Where a comment is on the cloth, mm from the hoop's middle: a point,
/// or a box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    Pin(Point),
    Area(Rect),
}

impl Mark {
    /// Where it is once what it's on is moved, turned or resized so: a
    /// box is the one round its corners where they've gone.
    fn through(self, by: Transform) -> Mark {
        match self {
            Mark::Pin(at) => Mark::Pin(by.apply(at)),
            Mark::Area(area) => {
                let corners = [
                    area.min,
                    pt(area.max.x, area.min.y),
                    area.max,
                    pt(area.min.x, area.max.y),
                ];
                Mark::Area(Rect::of(&corners.map(|corner| by.apply(corner))))
            }
        }
    }

    /// The point its marker stands on: a pin's, a box's top left corner.
    pub fn at(self) -> Point {
        match self {
            Mark::Pin(at) => at,
            Mark::Area(area) => area.min,
        }
    }

    /// The place the object under it is looked for at: a pin's, a box's
    /// middle.
    fn middle(self) -> Point {
        match self {
            Mark::Pin(at) => at,
            Mark::Area(area) => area.center(),
        }
    }
}

/// A comment put on the cloth.
#[derive(Clone, Debug, PartialEq)]
pub struct Comment {
    /// What it says.
    pub text: String,
    /// The tab of the design it's on, by what that goes by.
    pub tab: u64,
    /// Where it was put, on the cloth as it was then.
    pub mark: Mark,
    /// The object it's on, with all that object had been moved, turned
    /// and resized by when it was put (its `placed`): what it's been
    /// moved by since is what the comment goes by.
    pub on: Option<(ObjectId, Transform)>,
    /// Gone with a message, as that message's number for it.
    pub sent: Option<usize>,
}

impl Comment {
    /// A comment put on a design, `on` an object of it or on none.
    pub fn new(text: impl Into<String>, tab: u64, mark: Mark, on: Option<ObjectId>, design: &Design) -> Comment {
        let on = on
            .and_then(|id| design.object(id))
            .map(|object| (object.id, object.placed.0));
        Comment {
            text: text.into(),
            tab,
            mark,
            on,
            sent: None,
        }
    }

    /// The object it was put on.
    pub fn object(&self) -> Option<ObjectId> {
        self.on.map(|(id, _)| id)
    }

    /// Where it is now, and the object it's on with that object's number
    /// in the sewing order: where it was put, on none, where the object
    /// is gone.
    pub fn now<'a>(&self, design: &'a Design) -> (Mark, Option<(usize, &'a Object)>) {
        let Some((id, then)) = self.on else {
            return (self.mark, None);
        };
        let Some((at, object)) = (design.objects.iter().enumerate()).find(|(_, object)| object.id == id) else {
            return (self.mark, None);
        };
        let since = then.inverse().map(|back| back.then(object.placed.0));
        (
            since.map_or(self.mark, |by| self.mark.through(by)),
            Some((at + 1, object)),
        )
    }
}

/// Each comment's number: the one it went with in its message, or its
/// number in the next for those that wait, in their order.
pub fn numbers(comments: &[Comment]) -> Vec<usize> {
    let mut waiting = 0;
    (comments.iter())
        .map(|comment| {
            comment.sent.unwrap_or_else(|| {
                waiting += 1;
                waiting
            })
        })
        .collect()
}

/// The comments that wait for the next message, each with its number
/// there.
pub fn waiting(comments: &[Comment]) -> Vec<(usize, &Comment)> {
    (numbers(comments).into_iter().zip(comments))
        .filter(|(_, comment)| comment.sent.is_none())
        .collect()
}

/// A design comments are on, as an agent knows it.
pub struct Where<'a> {
    pub tab: u64,
    /// What an agent calls it, and its name.
    pub goes_by: String,
    pub title: String,
    pub design: &'a Design,
}

/// What the agent is told of the comments going with a message, after
/// what's written (each by its number, on a design that's there): where
/// each is, how large a box is, and the object it's on by its id, its
/// number in the sewing order and its name. In English, as all the
/// agent is told. Nothing, with none.
pub fn told(comments: &[(usize, &Comment)], designs: &[Where]) -> String {
    let mut lines = Vec::new();
    for (number, comment) in comments {
        let Some(design) = designs.iter().find(|design| design.tab == comment.tab) else {
            continue;
        };
        let (mark, on) = comment.now(design.design);
        let place = match mark {
            Mark::Pin(at) => format!("at {} in the design", point(at)),
            Mark::Area(area) => format!(
                "the box from {} to {}, {} mm wide and {} mm tall, in the design",
                point(area.min),
                point(area.max),
                mm(area.width()),
                mm(area.height())
            ),
        };
        let on = match on {
            Some((number, object)) => format!(
                "on the object {} ({:?}), number {number} in the sewing order",
                object.id.0, object.name
            ),
            None => "on no object".to_string(),
        };
        lines.push(format!(
            "{number}. {:?}: {place} {} ({:?}), {on}.",
            comment.text, design.goes_by, design.title
        ));
    }
    if lines.is_empty() {
        return String::new();
    }
    format!(
        "\n\n[The person put these comments on the canvas for this message, numbered as they see them. \
         Places are millimetres from the middle of the hoop, x to the right and y down.\n{}\n\
         Do what each asks, and say what you did about each by its number.]",
        lines.join("\n")
    )
}

/// So many mm, to a tenth: never "-0.0".
fn mm(at: f64) -> String {
    let tenths = (at * 10.0).round() / 10.0;
    format!("{:.1}", if tenths == 0.0 { 0.0 } else { tenths })
}

fn point(at: Point) -> String {
    format!("({}, {})", mm(at.x), mm(at.y))
}

// --- on the cloth ---------------------------------------------------------------------

/// A comment as the cloth shows it: its number, where it is now, the
/// object it's on, whether it's gone with a message, and what it says.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub number: usize,
    pub mark: Mark,
    pub on: Option<ObjectId>,
    pub sent: bool,
    pub text: String,
}

/// The comments on one tab's design, as its cloth shows them.
pub fn shown(comments: &[Comment], tab: u64, design: &Design) -> Vec<Shown> {
    (numbers(comments).into_iter().zip(comments))
        .filter(|(_, comment)| comment.tab == tab)
        .map(|(number, comment)| {
            let (mark, on) = comment.now(design);
            Shown {
                number,
                mark,
                on: on.map(|(_, object)| object.id),
                sent: comment.sent.is_some(),
                text: comment.text.clone(),
            }
        })
        .collect()
}

/// A comment kept on the cloth, for the app to hand on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Made {
    pub mark: Mark,
    pub on: Option<ObjectId>,
    pub text: String,
}

/// A comment being written: where it is, what it's on, what's written.
struct Draft {
    mark: Mark,
    on: Option<ObjectId>,
    text: String,
    /// Just put: its field is to have the keys.
    fresh: bool,
}

/// Annotate, on one design's cloth.
#[derive(Default)]
pub(crate) struct Noting {
    on: bool,
    /// The number the next comment kept will have.
    next: usize,
    /// The comments on this design, as they're to be shown.
    shown: Vec<Shown>,
    /// Where the pointer was pressed on the cloth, while it's held, and
    /// where it is now.
    pressed: Option<(Point, Point)>,
    draft: Option<Draft>,
    made: Vec<Made>,
}

/// A press and a let go no further apart than this, points of the
/// screen, are a click: a pin.
const CLICK: f32 = 4.0;
/// A marker: its round head, how far its middle is over the point it
/// stands on, and its figures.
const HEAD: f32 = 9.0;
const STANDS: f32 = 15.0;
const FIGURES: f32 = 10.5;
/// A box's ground: the agent's violet, this faint.
const WASH: f32 = 0.08;
/// A comment that's gone with a message: this faint, until the agent's
/// done.
const SENT: f32 = 0.4;
/// The field a comment is written in: how wide.
const FIELD: f32 = 240.0;

impl Canvas {
    /// Turns Annotate on or off; and has the cloth show these comments,
    /// the next to be kept numbered so. Off, what's being written is
    /// kept, where something is.
    pub(crate) fn set_noting(&mut self, on: bool, next: usize, shown: Vec<Shown>) {
        if self.notes.on && !on {
            self.notes.keep();
            self.notes.pressed = None;
        }
        if on && !self.notes.on {
            self.let_go();
        }
        let notes = &mut self.notes;
        (notes.on, notes.next, notes.shown) = (on, next, shown);
    }

    /// Whether Annotate is on.
    pub(crate) fn noting(&self) -> bool {
        self.notes.on
    }

    /// Whether a comment is being written on the cloth: its Escape is
    /// the comment's, to drop it.
    pub(crate) fn writing_note(&self) -> bool {
        self.notes.draft.is_some()
    }

    /// The comments kept since it was last asked.
    pub(crate) fn noted(&mut self) -> Vec<Made> {
        std::mem::take(&mut self.notes.made)
    }

    /// Does what the pointer asks of Annotate: a click pins a comment,
    /// a drag marks a box, and either opens the field it's written in
    /// (what was being written in another is kept).
    pub(crate) fn note(&mut self, ui: &Ui, response: &Response, document: &Document) {
        let space = ui.input(|input| input.key_down(Key::Space));
        let hover = response.hover_pos().filter(|at| self.view.contains(*at));
        if hover.is_some() && !space {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
        if space {
            self.notes.pressed = None;
            return;
        }
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let primary = egui::PointerButton::Primary;
        if response.drag_started_by(primary)
            && let Some(from) = ui
                .input(|input| input.pointer.press_origin())
                .filter(|at| self.view.contains(*at))
        {
            let from = self.place(from);
            self.notes.pressed = Some((from, from));
        }
        if let Some(at) = pointer {
            let here = self.place(at);
            if let Some((_, to)) = &mut self.notes.pressed {
                *to = here;
            }
        }
        let mark = if response.clicked_by(primary) {
            self.notes.pressed = None;
            (pointer.filter(|at| self.view.contains(*at))).map(|at| Mark::Pin(self.place(at)))
        } else if response.drag_stopped_by(primary)
            && let Some((from, to)) = self.notes.pressed.take()
        {
            Some(if self.spot(from).distance(self.spot(to)) <= CLICK {
                Mark::Pin(from)
            } else {
                Mark::Area(Rect::of(&[from, to]))
            })
        } else {
            None
        };
        if let Some(mark) = mark {
            self.notes.keep();
            let on = self.object_under(mark, document);
            self.notes.draft = Some(Draft {
                mark,
                on,
                text: String::new(),
                fresh: true,
            });
        }
    }

    /// The object a comment put there is on: the one sewn last of those
    /// whose thread is within reach of a pin, or of a box's middle.
    fn object_under(&self, mark: Mark, document: &Document) -> Option<ObjectId> {
        let near = document.plan.objects_near(mark.middle(), self.pick_reach());
        (document.design.objects.iter().rev())
            .find(|object| near.contains(&object.id))
            .map(|object| object.id)
    }

    /// Draws the comments on the cloth, the one being written among
    /// them, and a box as it's drawn: each a numbered marker, named for
    /// screen readers and saying what it says when it's hovered. Those
    /// on what's picked go with it while it's being moved (`moved`).
    pub(crate) fn notes(&self, ui: &Ui, painter: &egui::Painter, moved: Option<(&[ObjectId], Transform)>) {
        let said = &words().assistant;
        let notes = &self.notes;
        let follows = |mark: Mark, on: Option<ObjectId>| match (moved, on) {
            (Some((picked, by)), Some(on)) if picked.contains(&on) => mark.through(by),
            _ => mark,
        };
        for shown in &notes.shown {
            let mark = follows(shown.mark, shown.on);
            let ink = if shown.sent { faded(AGENT, SENT) } else { AGENT };
            let head = self.marker(painter, mark, shown.number, ink);
            if !self.view.intersects(head) {
                continue;
            }
            let id = egui::Id::unique(("comment-marker", shown.number, shown.sent, shown.text.as_str()));
            let hovered = ui.interact(head, id, Sense::hover());
            let name = said.comment_called(shown.number, &shown.text);
            hovered.widget_info(|| WidgetInfo::labeled(Role::Comment, true, &name));
            hovered.on_hover_text(&shown.text);
        }
        if let Some(draft) = &notes.draft {
            self.marker(painter, draft.mark, notes.next, AGENT);
        }
        if let Some((from, to)) = notes.pressed
            && self.spot(from).distance(self.spot(to)) > CLICK
        {
            let band = egui::Rect::from_two_pos(self.spot(from), self.spot(to));
            painter.rect(
                band,
                0.0,
                faded(AGENT, WASH),
                Stroke::new(1.0, AGENT),
                StrokeKind::Middle,
            );
        }
    }

    /// Draws a marker: a box's line, then a round head on a point over
    /// where it stands, its number in it. Where its head is.
    fn marker(&self, painter: &egui::Painter, mark: Mark, number: usize, ink: Color32) -> egui::Rect {
        if let Mark::Area(area) = mark {
            let band = egui::Rect::from_two_pos(self.spot(area.min), self.spot(area.max));
            painter.rect(band, 0.0, faded(ink, WASH), Stroke::new(1.0, ink), StrokeKind::Middle);
        }
        let tip = self.spot(mark.at());
        let middle = tip - vec2(0.0, STANDS);
        let head = egui::Rect::from_center_size(middle, egui::Vec2::splat(2.0 * HEAD))
            .union(egui::Rect::from_min_max(tip, tip));
        if !self.view.intersects(head) {
            return head;
        }
        // (The point's sides meet the head where they touch it.)
        let reach = (HEAD / STANDS).acos();
        let down = std::f32::consts::FRAC_PI_2;
        let steps = 28;
        let mut round = vec![tip];
        for step in 0..=steps {
            let turn = down + reach + (std::f32::consts::TAU - 2.0 * reach) * step as f32 / steps as f32;
            round.push(middle + HEAD * vec2(turn.cos(), turn.sin()));
        }
        painter.add(Shape::convex_polygon(round, ink, Stroke::NONE));
        let white = Color32::WHITE.gamma_multiply(f32::from(ink.a()) / 255.0);
        let figures = painter.layout_no_wrap(number.to_string(), theme::font(FIGURES, BOLD), white);
        painter.galley(middle - figures.size() / 2.0, figures, white);
        head
    }

    /// The field the comment being written is written in, beside its
    /// marker: Return keeps it, Escape drops it, and a press elsewhere
    /// keeps what's written.
    pub(crate) fn note_field(&mut self, ui: &mut Ui) {
        let said = &words().assistant;
        let colors = theme::palette(ui.ctx());
        let view = self.view;
        let Some(at) = self.notes.draft.as_ref().map(|draft| draft.mark.at()) else {
            return;
        };
        let tip = self.spot(at);
        let from = pos2(tip.x + HEAD + 6.0, tip.y - STANDS - 17.0);
        let room = egui::Rect::from_min_size(from, vec2(FIELD, 34.0));
        // (Kept within the view, as far as it goes.)
        let room = room.translate(vec2(
            (view.right() - 8.0 - room.right()).min(0.0),
            (view.bottom() - 8.0 - room.bottom()).min(0.0),
        ));
        let room = room.translate(vec2(
            (view.left() + 8.0 - room.left()).max(0.0),
            (view.top() + 8.0 - room.top()).max(0.0),
        ));
        let within = egui::UiBuilder::new()
            .max_rect(room)
            .layout(Layout::left_to_right(Align::Center));
        let mut inside = ui.new_child(within);
        let Some(draft) = &mut self.notes.draft else {
            return;
        };
        let typed = egui::Frame::new()
            .fill(colors.popover)
            .stroke(Stroke::new(1.0, colors.divider))
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(10, 7))
            .shadow(egui::Shadow {
                offset: [0, 3],
                blur: 10,
                spread: 0,
                color: Color32::from_black_alpha(26),
            })
            .show(&mut inside, |ui| {
                egui::TextEdit::singleline(&mut draft.text)
                    .id(egui::Id::unique("comment-field"))
                    .font(theme::regular(13.0))
                    .text_color(colors.text)
                    .hint_text(egui::RichText::new(said.comment_hint).color(colors.text_secondary))
                    .frame(egui::Frame::NONE)
                    .margin(egui::Margin::ZERO)
                    .desired_width(FIELD - 20.0)
                    .show(ui)
                    .response
                    .response
            })
            .inner;
        typed.widget_info(|| {
            let mut told = WidgetInfo::text_edit(true, &draft.text, &draft.text, said.comment_hint);
            told.label = Some(said.comment.to_string());
            told
        });
        if std::mem::take(&mut draft.fresh) {
            typed.request_focus();
            return;
        }
        if typed.lost_focus() {
            if ui.input(|input| input.key_pressed(Key::Escape)) {
                self.notes.draft = None;
            } else {
                self.notes.keep();
            }
        } else {
            let _ = typed.on_hover_text(said.comment_tip);
        }
    }
}

impl Noting {
    /// What's being written is kept, where something is; given up,
    /// where nothing is.
    fn keep(&mut self) {
        let Some(draft) = self.draft.take() else {
            return;
        };
        let text = draft.text.trim();
        if !text.is_empty() {
            self.made.push(Made {
                mark: draft.mark,
                on: draft.on,
                text: text.to_string(),
            });
            self.next += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use broidy_engine::geom::{Path, Rect, Transform, pt};
    use broidy_engine::model::{Color, Design, FillStitch, Object, RunStitch, Stitch};

    /// A design of two: a square of fill 20 mm across about the middle,
    /// then a line of running stitch under it, sewn after.
    fn design() -> (Design, ObjectId, ObjectId) {
        let mut design = Design::new("Rose");
        let mut square = Object::new(
            Path::rect(Rect::centered(pt(0.0, 0.0), 20.0, 20.0)),
            Stitch::Fill(FillStitch::default()),
            Color::rgb(200, 30, 60),
        );
        square.name = "Square".into();
        let square = design.add(square);
        let mut stem = Object::new(
            Path::line(pt(0.0, 20.0), pt(0.0, 40.0)),
            Stitch::Run(RunStitch::default()),
            Color::rgb(40, 140, 80),
        );
        stem.name = "Stem".into();
        let stem = design.add(stem);
        (design, square, stem)
    }

    fn told_of(comments: &[(usize, &Comment)], design: &Design) -> String {
        told(
            comments,
            &[Where {
                tab: 7,
                goes_by: "design-7".into(),
                title: "Rose".into(),
                design,
            }],
        )
    }

    #[test]
    fn a_pin_on_an_object_is_told_with_its_place_and_the_object_by_its_id_number_and_name() {
        let (design, square, stem) = design();
        let pin = Comment::new("Make it red", 7, Mark::Pin(pt(2.0, 3.0)), Some(square), &design);
        let on_stem = Comment::new("Longer", 7, Mark::Pin(pt(0.0, 30.0)), Some(stem), &design);
        let told = told_of(&[(1, &pin), (2, &on_stem)], &design);
        assert!(told.starts_with("\n\n["), "{told}");
        assert!(told.ends_with(']'), "{told}");
        assert!(told.contains("millimetres from the middle of the hoop"), "{told}");
        assert!(
            told.contains(&format!(
                "1. \"Make it red\": at (2.0, 3.0) in the design design-7 (\"Rose\"), on the object {} (\"Square\"), \
                 number 1 in the sewing order.",
                square.0
            )),
            "{told}"
        );
        assert!(
            told.contains(&format!(
                "2. \"Longer\": at (0.0, 30.0) in the design design-7 (\"Rose\"), on the object {} (\"Stem\"), \
                 number 2 in the sewing order.",
                stem.0
            )),
            "{told}"
        );
        // (One under the other, in their order.)
        assert!(told.find("1. ").unwrap() < told.find("2. ").unwrap());
    }

    #[test]
    fn a_box_is_told_with_its_corners_and_how_large_it_is() {
        let (design, ..) = design();
        let area = Comment::new(
            "Denser here",
            7,
            Mark::Area(Rect::new(pt(-30.0, -12.5), pt(-10.0, -2.5))),
            None,
            &design,
        );
        let told = told_of(&[(1, &area)], &design);
        assert!(
            told.contains(
                "1. \"Denser here\": the box from (-30.0, -12.5) to (-10.0, -2.5), 20.0 mm wide and 10.0 mm tall, \
                 in the design design-7 (\"Rose\"), on no object."
            ),
            "{told}"
        );
    }

    #[test]
    fn a_comment_goes_where_its_object_goes_moved_turned_or_resized() {
        let (mut design, square, _) = design();
        let pin = Comment::new("Here", 7, Mark::Pin(pt(5.0, 5.0)), Some(square), &design);
        let area = Comment::new(
            "And here",
            7,
            Mark::Area(Rect::new(pt(-5.0, -5.0), pt(5.0, 0.0))),
            Some(square),
            &design,
        );
        // Moved 10 right and 5 up.
        let moved = Transform::translate(pt(10.0, -5.0));
        design.object_mut(square).unwrap().transform(moved);
        assert_eq!(pin.now(&design).0, Mark::Pin(pt(15.0, 0.0)));
        assert_eq!(
            area.now(&design).0,
            Mark::Area(Rect::new(pt(5.0, -10.0), pt(15.0, -5.0)))
        );
        let told = told_of(&[(1, &pin), (2, &area)], &design);
        assert!(told.contains("1. \"Here\": at (15.0, 0.0)"), "{told}");
        assert!(
            told.contains("2. \"And here\": the box from (5.0, -10.0) to (15.0, -5.0), 10.0 mm wide and 5.0 mm tall"),
            "{told}"
        );
        // Then made twice as large about its middle: the pin stays on
        // the same spot of it.
        let larger = Transform::scale(2.0, 2.0).about(pt(10.0, -5.0));
        design.object_mut(square).unwrap().transform(larger);
        let Mark::Pin(at) = pin.now(&design).0 else {
            panic!("a pin");
        };
        assert!(at.distance(pt(20.0, 5.0)) < 1e-9, "{at:?}");
        // And turned a quarter about its middle: so is the pin, and the
        // box is the one round the turned box.
        let turned = Transform::rotate(std::f64::consts::FRAC_PI_2).about(pt(10.0, -5.0));
        design.object_mut(square).unwrap().transform(turned);
        let Mark::Pin(at) = pin.now(&design).0 else {
            panic!("a pin");
        };
        assert!(at.distance(pt(0.0, 5.0)) < 1e-9, "{at:?}");
        let Mark::Area(round) = area.now(&design).0 else {
            panic!("a box");
        };
        assert!(
            (round.width() - 10.0).abs() < 1e-9 && (round.height() - 20.0).abs() < 1e-9,
            "{round:?}"
        );
        // The object it's on is still said, by its number now too.
        let (_, on) = pin.now(&design);
        assert_eq!(on.map(|(number, object)| (number, object.id)), Some((1, square)));
    }

    #[test]
    fn a_comment_whose_object_is_gone_stays_where_it_was_put_on_no_object() {
        let (mut design, square, stem) = design();
        let pin = Comment::new("Here", 7, Mark::Pin(pt(1.0, 1.0)), Some(square), &design);
        design.remove(square);
        assert_eq!(pin.now(&design), (Mark::Pin(pt(1.0, 1.0)), None));
        let told = told_of(&[(1, &pin)], &design);
        assert!(
            told.contains("1. \"Here\": at (1.0, 1.0) in the design design-7 (\"Rose\"), on no object."),
            "{told}"
        );
        // The one after it is first in the sewing order now.
        let on_stem = Comment::new("Longer", 7, Mark::Pin(pt(0.0, 30.0)), Some(stem), &design);
        assert!(told_of(&[(1, &on_stem)], &design).contains("number 1 in the sewing order"));
    }

    #[test]
    fn what_a_comment_says_is_quoted_whole_and_a_message_without_any_is_told_nothing() {
        let (design, ..) = design();
        let quoted = Comment::new("Say \"hi\"\nthen ação", 7, Mark::Pin(pt(-0.01, 0.04)), None, &design);
        let told = told_of(&[(3, &quoted)], &design);
        assert!(told.contains(r#"3. "Say \"hi\"\nthen ação": at (0.0, 0.0)"#), "{told}");
        assert_eq!(told_of(&[], &design), "");
        // On a design that isn't there to say (closed), it isn't told.
        let elsewhere = Comment::new("Gone", 9, Mark::Pin(pt(0.0, 0.0)), None, &design);
        assert_eq!(told_of(&[(1, &elsewhere)], &design), "");
    }
}
