//! The window a pattern is drawn and changed in: opened from the pencil
//! beside the Stitch panel's Pattern row (the pattern what's picked is
//! sewn with) and from the plus after it (a new one), over the window.
//!
//! What's changed is a copy: of one of the engine's patterns, or of a
//! drawing used as one, kept among the design's own under a name, in a
//! folder, and what's picked is sewn with it. One of the design's own is
//! changed itself, wherever the design uses it. A sashiko is drawn by
//! rule, and has no points to move. A new one is drawn from nothing, a
//! click a point; or begun from a shape (one of the usual ones, or any
//! of the gallery's, which the app shows for it), or from a drawing in
//! an SVG file.
//!
//! A point is dragged; a line clicked twice has a point more there, and
//! a point clicked twice is taken away. For more than points, the
//! pattern is drawn on the cloth, in a tab of its own: the app does
//! that, with what the window hands it ([`Asked::Canvas`]).
//!
//! What's kept is kept in the design and, for every other design, with
//! the app's own ([`crate::settings::Settings::patterns`]).

use crate::document::Document;
use crate::patterns;
use crate::settings::Settings;
use crate::settings_window::field;
use crate::shape_picker::{self, ShapePicker};
use crate::shapes;
use crate::stitch::note;
use crate::theme::{self, BOLD};
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::{FLATTEN_TOLERANCE, Node, Nodes, Path, Point, Rect as Box, pt};
use broidy_engine::io::{self, SvgOptions};
use broidy_engine::model::{Color, Design, FillTexture, MotifLayout, ObjectId, OwnPattern};
use eframe::egui::{
    self, Align, CornerRadius, CursorIcon, Key, Layout, Modifiers, Pos2, Rect, Role, Sense, Shape, Stroke, Ui, Vec2,
    WidgetInfo, vec2,
};

/// How wide the window is inside, and how tall the room its drawing is
/// in.
const WIDE: f32 = 460.0;
const ROOM: f32 = 280.0;
/// How much of the room the drawing takes as the window opens: the
/// rest is room to take its points out to.
const TAKEN: f32 = 0.6;
/// How wide what a field is called is, before it.
const CALLED: f32 = 64.0;
/// How large a point is drawn, how large in hand, and how far round it
/// it's taken hold of.
const POINT: f32 = 4.5;
const HELD: f32 = 6.0;
const REACH: f32 = 18.0;

/// How far from a line a click is still on it, points.
const ON_LINE: f32 = 7.0;
/// How tall the room of a new pattern is, mm: a pattern is a few
/// millimetres.
const NEW_TALL: f32 = 12.0;
/// How long the longer side of a shape or a drawing brought in is, mm,
/// whatever size it comes.
const BROUGHT: f64 = 8.0;
/// How many points a pattern has at most in the window: past that it's
/// no pattern to move by its points.
const MOST_POINTS: usize = 400;
/// How long after a point is put a second click on it is still the
/// click that put it, seconds.
const JUST: f64 = 0.6;

/// What was answered in the window.
enum Done {
    Cancel,
    Save,
    Remove,
    Canvas,
}

/// What the window asks of the app, each time it's shown.
pub(crate) enum Asked {
    /// Nothing: it stays as it is.
    Nothing,
    /// It's answered, and done with.
    Done,
    /// An SVG file to begin from: it stays, and is given what's in the
    /// file ([`Editor::bring_svg`]).
    Svg,
    /// The gallery of every shape, to begin from one of them: it
    /// stays, out of sight while the gallery is up, and is given the
    /// shape chosen there ([`Editor::bring_shape`]).
    Shapes,
    /// The pattern drawn on the cloth, in a tab of its own: it's done
    /// with, and this is what was in it.
    Canvas(Draft),
}

/// A pattern as it was in the window, to go on with on the cloth.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Draft {
    /// The pattern of the design's own that's being changed, as it's
    /// called. None: it's one more.
    pub was: Option<String>,
    /// As it's drawn so far (its figure with no line, of a new one not
    /// begun), called and kept as the window had it.
    pub pattern: OwnPattern,
    /// What's sewn with it once it's kept, where it's one more: what
    /// was picked.
    pub targets: Vec<ObjectId>,
}

/// The window, and what it keeps while it's open.
pub(crate) struct Editor {
    /// The pattern of the design's own that's being changed, as it was
    /// called. None: a copy is.
    was: Option<String>,
    name: String,
    folder: String,
    /// A new folder's name, while it's typed where the Folder box is.
    naming: Option<Naming>,
    /// The drawing's lines, each by the points it goes through.
    lines: Vec<Nodes>,
    tile: Option<(f64, f64)>,
    layout: Option<MotifLayout>,
    /// Where the drawing lies in its room: what of it is at the room's
    /// middle, mm, and how many points a millimetre is. As it was when
    /// the window opened: its points move, not the page under them.
    middle: Point,
    per_mm: f32,
    /// A new one: not one there was, changed.
    fresh: bool,
    /// Drawn by hand so far, a click a point: until a shape or a
    /// drawing is brought in.
    by_hand: bool,
    /// The shapes to begin from, beside their button.
    shapes: ShapePicker,
    /// What couldn't be done, said under the drawing.
    trouble: Option<&'static str>,
    /// The point put last, and when: the second click of two isn't one
    /// to take it away.
    put: Option<(usize, usize, f64)>,
}

/// A new folder's name being typed: what's typed so far, and whether
/// its field has yet to be given the keys.
struct Naming {
    typed: String,
    fresh: bool,
}

/// A name for a pattern that neither the design nor the patterns kept
/// for every design have: `wanted`, or numbered on from it.
fn free_name(design: &Design, library: &[OwnPattern], wanted: &str) -> String {
    let mut name = design.free_pattern_name(wanted, None);
    while library.iter().any(|kept| kept.name == name) {
        let next = match name.rsplit_once(' ').map(|(stem, n)| (stem, n.parse::<u32>())) {
            Some((stem, Ok(n))) => format!("{stem} {}", n.saturating_add(1)),
            _ => format!("{name} 2"),
        };
        name = design.free_pattern_name(&next, None);
    }
    name
}

impl Editor {
    /// The window for the pattern what's picked is sewn with. None, of
    /// a sashiko, or of a figure with no line to it.
    pub(crate) fn of(document: &Document, texture: &FillTexture, library: &[OwnPattern]) -> Option<Editor> {
        let FillTexture::Motif(set) = texture else {
            return None;
        };
        let said = words();
        let design = &document.design;
        let own = set.named.as_deref().and_then(|name| design.own_pattern(name));
        let (was, pattern) = match own {
            Some(own) => (Some(own.name.clone()), own.clone()),
            None => {
                // A copy: called as what it's a copy of, and numbered.
                let wanted = match (texture.pattern(), &set.named) {
                    (Some(pattern), _) => format!("{} 2", said.pattern_name(pattern.name)),
                    (None, Some(named)) => named.clone(),
                    (None, None) => format!("{} 1", said.pattern_row),
                };
                let copy = OwnPattern {
                    name: free_name(design, library, &wanted),
                    ..OwnPattern::of(set)
                };
                (None, copy)
            }
        };
        let mut editor = Editor {
            was,
            name: pattern.name,
            folder: pattern.folder,
            naming: None,
            lines: Vec::new(),
            tile: pattern.tile,
            layout: pattern.layout,
            middle: Point::ZERO,
            per_mm: ROOM / NEW_TALL,
            fresh: false,
            by_hand: false,
            shapes: ShapePicker::default(),
            trouble: None,
            put: None,
        };
        editor.lay(&pattern.figure).then_some(editor)
    }

    /// The window for a new pattern, with nothing drawn yet: called
    /// "Pattern 1", or by the first number that's free.
    pub(crate) fn new(document: &Document, library: &[OwnPattern]) -> Editor {
        let wanted = format!("{} 1", words().pattern_row);
        Editor {
            was: None,
            name: free_name(&document.design, library, &wanted),
            folder: String::new(),
            naming: None,
            lines: Vec::new(),
            tile: None,
            layout: None,
            middle: Point::ZERO,
            per_mm: ROOM / NEW_TALL,
            fresh: true,
            by_hand: true,
            shapes: ShapePicker::default(),
            trouble: None,
            put: None,
        }
    }

    /// Lays a figure in the room, in place of what's drawn: its lines
    /// by their points, the whole of it in the room's middle. False,
    /// and nothing changed, of a figure with no line to it or with more
    /// points than can be moved one by one.
    fn lay(&mut self, figure: &Path) -> bool {
        let lines: Vec<Nodes> = figure.subpaths.iter().filter_map(Nodes::of).collect();
        let all: Vec<Point> = (figure.flatten(FLATTEN_TOLERANCE).into_iter())
            .flat_map(|line| line.points)
            .collect();
        let points: usize = lines.iter().map(|line| line.points.len()).sum();
        if lines.is_empty() || all.is_empty() || points > MOST_POINTS {
            return false;
        }
        let bounds = Box::of(&all);
        let across = (WIDE / bounds.width().max(0.5) as f32).min(ROOM / bounds.height().max(0.5) as f32);
        self.lines = lines;
        self.middle = bounds.center();
        self.per_mm = TAKEN * across;
        self.put = None;
        true
    }

    /// Begins from drawings: every line of them the pattern's, its
    /// longer side a few millimetres. Says what's wrong where there's
    /// nothing to begin from.
    fn bring(&mut self, paths: &[&Path]) {
        let said = words();
        let figure = OwnPattern::figure_sized(paths.iter().copied(), BROUGHT);
        self.trouble = match figure {
            None => Some(said.pattern_nothing_in),
            Some(figure) if !self.lay(&figure) => Some(said.pattern_too_many),
            Some(_) => {
                self.by_hand = false;
                None
            }
        };
    }

    /// Begins from a shape: its outline, or of an emblem or a drawing
    /// of lines, its lines.
    pub(crate) fn bring_shape(&mut self, shape: &shapes::ShapeItem) {
        let objects = shapes::objects(shape, BROUGHT, Color::BLACK);
        let paths: Vec<&Path> = objects.iter().map(|object| &object.path).collect();
        self.bring(&paths);
    }

    /// Begins from the drawing in an SVG file, given what's in the
    /// file: every line of it.
    pub(crate) fn bring_svg(&mut self, data: &[u8]) {
        match io::import_svg(data, &SvgOptions::default()) {
            Ok(brought) => {
                let paths: Vec<&Path> = brought.objects.iter().map(|object| &object.path).collect();
                self.bring(&paths);
            }
            Err(_) => self.trouble = Some(words().pattern_nothing_in),
        }
    }

    /// Whether there's enough drawn to keep: a line, and not next to
    /// nothing.
    fn is_drawn(&self) -> bool {
        self.drawn().is_drawn()
    }

    /// What's in the window, to go on with on the cloth.
    fn draft(&self, document: &Document) -> Draft {
        Draft {
            was: self.was.clone(),
            pattern: self.drawn(),
            targets: document.selection().to_vec(),
        }
    }

    /// The pattern as it's drawn in the window now.
    fn drawn(&self) -> OwnPattern {
        OwnPattern {
            name: self.name.clone(),
            folder: self.folder.clone(),
            figure: Path {
                subpaths: (self.lines.iter())
                    .filter(|line| line.points.len() >= 2)
                    .map(Nodes::subpath)
                    .collect(),
            },
            tile: self.tile,
            layout: self.layout,
        }
    }

    /// The folders there are to put the pattern in: none first, then
    /// each one the person's own patterns are in, in the order the
    /// gallery has them, and after them the one the pattern is in now,
    /// where no other pattern is in it.
    fn folders<'a>(&'a self, design: &'a Design, library: &'a [OwnPattern]) -> Vec<&'a str> {
        let own = patterns::own(design, library);
        let mut folders = vec![""];
        folders.extend((patterns::own_folders(&own).into_iter()).filter(|folder| !folder.is_empty()));
        if !folders.contains(&self.folder.as_str()) {
            folders.push(&self.folder);
        }
        folders
    }

    /// The name typed for a new folder is the pattern's folder, with no
    /// space before or after it. One a folder there is has, whatever
    /// its letters' case (the gallery says them all in capitals), is
    /// that folder, and what those in no folder are called is no
    /// folder. No name at all leaves the folder as it was.
    fn name_folder(&mut self, design: &Design, library: &[OwnPattern]) {
        let Some(naming) = self.naming.take() else {
            return;
        };
        let name = naming.typed.trim();
        if name.is_empty() {
            return;
        }
        let same = |folder: &&str| patterns::own_folder(folder).to_lowercase() == name.to_lowercase();
        let there = self.folders(design, library).into_iter().find(same);
        self.folder = there.unwrap_or(name).to_string();
    }

    /// The folder the pattern is in: since 0.4.1 a box that says it
    /// and opens on the folders there are, the one it's in shown as
    /// chosen, and under a line New Folder, whose name is typed where
    /// the box is, the keys its own at once: Enter, or the keys given
    /// elsewhere, and it's the pattern's folder; Escape, and the folder
    /// is as it was. (Until then a field, the folder's name typed.)
    fn folder_row(&mut self, ui: &mut Ui, design: &Design, library: &[OwnPattern]) {
        let said = words();
        let wide = WIDE - CALLED;
        // What's asked in it: a folder there is, a new one to name, or
        // a name's field left (by Escape, which gives the name up).
        let (mut chosen, mut new, mut left) = (None, false, None);
        ui.horizontal(|ui| {
            called(ui, said.a_folder);
            if let Some(naming) = &mut self.naming {
                let id = ui.scope_id().with("pattern_new_folder");
                let typed = field(ui, wide, said.new_folder, id, &mut naming.typed, said.new_folder);
                if std::mem::take(&mut naming.fresh) {
                    typed.request_focus();
                } else if typed.lost_focus() {
                    left = Some(ui.input(|input| input.key_pressed(Key::Escape)));
                }
                return;
            }
            let button = widgets::choice_box(ui, said.a_folder, patterns::own_folder(&self.folder), wide);
            egui::Popup::menu(&button)
                .align(egui::RectAlign::BOTTOM_END)
                .gap(4.0)
                .show(|ui| {
                    ui.set_min_width(wide - 16.0);
                    for folder in self.folders(design, library) {
                        let row = egui::Button::new(patterns::own_folder(folder)).selected(folder == self.folder);
                        if ui.add(row).clicked() {
                            chosen = Some(folder.to_string());
                        }
                    }
                    ui.separator();
                    new = ui.button(format!("{}…", said.new_folder)).clicked();
                });
        });
        if let Some(folder) = chosen {
            self.folder = folder;
        }
        if new {
            self.naming = Some(Naming {
                typed: String::new(),
                fresh: true,
            });
        }
        match left {
            Some(true) => self.naming = None,
            Some(false) => self.name_folder(design, library),
            None => {}
        }
    }

    /// Shows the window over the app's, and does what's answered in it:
    /// the pattern kept (in the design, and for every other with the
    /// app's own), taken from the gallery, or left as it was. Gives
    /// what's asked of the app.
    pub(crate) fn show(&mut self, ctx: &egui::Context, document: &mut Document, settings: &mut Settings) -> Asked {
        let said = words();
        let colors = theme::palette(ctx);
        let mut answer = None;
        let mut asked = Asked::Nothing;
        // (While the shapes are open over it, Escape and a click away
        // shut them, not the window.)
        let choosing = self.shapes.is_open();
        // (Nor while the folders are listed: Escape and a click away
        // shut the list. And while a new one's name is typed, Escape
        // and Enter are the name's; a click away is the window's, as it
        // is while the pattern's name is typed.)
        let listed = egui::Popup::is_any_open(ctx);
        let naming = self.naming.is_some();
        let shown = egui::Modal::new(egui::Id::unique("edit_pattern"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(theme::TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(WIDE);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let title = if self.fresh {
                    said.new_pattern
                } else {
                    said.edit_pattern
                };
                let title = egui::RichText::new(title)
                    .font(theme::font(16.0, BOLD))
                    .color(colors.text);
                ui.add(egui::Label::new(title).selectable(false));
                ui.add_space(6.0);
                note(
                    ui,
                    if self.fresh {
                        said.new_pattern_note
                    } else {
                        said.edit_pattern_notes[usize::from(self.was.is_some())]
                    },
                );
                ui.add_space(10.0);
                typed(ui, said.name, &mut self.name, "");
                ui.add_space(6.0);
                self.folder_row(ui, &document.design, &settings.patterns);
                ui.add_space(10.0);
                self.room(ui);
                ui.add_space(6.0);
                note(ui, self.trouble.unwrap_or(said.pattern_points_note));
                ui.add_space(10.0);
                // What it's begun from, of a new one; and the way to
                // the cloth, where there are the tools to draw with.
                // (Onto a line more, in a language whose words are
                // longer than the window is wide.)
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    if self.fresh {
                        let from = widgets::capsule(ui, said.pattern_from_shape, false, true);
                        match self.shapes.show(&from, settings) {
                            Some(shape_picker::Chosen::Shape(shape)) => self.bring_shape(&shape),
                            Some(shape_picker::Chosen::More) => asked = Asked::Shapes,
                            None => {}
                        }
                        if widgets::capsule(ui, said.pattern_import_svg, false, true).clicked() {
                            asked = Asked::Svg;
                        }
                    }
                    let canvas = widgets::capsule(ui, said.pattern_on_canvas, false, true);
                    if canvas.on_hover_text(said.pattern_on_canvas_hint).clicked() {
                        answer = Some(Done::Canvas);
                    }
                });
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if self.was.is_some() && widgets::capsule(ui, said.remove_from_gallery, false, true).clicked() {
                        answer = Some(Done::Remove);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::capsule(ui, said.save, true, self.is_drawn()).clicked() {
                            answer = Some(Done::Save);
                        }
                        if widgets::capsule(ui, said.cancel, false, true).clicked() {
                            answer = Some(Done::Cancel);
                        }
                    });
                });
            });
        let pressed = |key: Key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        let escaped = pressed(Key::Escape);
        if escaped || shown.should_close() {
            if !(choosing || listed || (escaped && naming)) {
                answer = Some(Done::Cancel);
            }
        } else if widgets::enter_goes_ahead(ctx) && self.is_drawn() && !(listed || naming) {
            answer = Some(Done::Save);
        }
        if matches!(answer, Some(Done::Save | Done::Canvas)) {
            // (A new folder's name still in its field is the folder
            // it's kept in.)
            self.name_folder(&document.design, &settings.patterns);
        }
        match answer {
            None => return asked,
            Some(Done::Cancel) => {}
            Some(Done::Save) => {
                let mut pattern = self.drawn();
                if self.fresh {
                    // (A new one from its own top left corner: where it
                    // was drawn in the room is nothing to it.)
                    pattern.figure = OwnPattern::figure_of([&pattern.figure], 1.0).unwrap_or(pattern.figure);
                }
                let kept = document.keep_pattern(self.was.as_deref(), pattern);
                if let Some(kept) = kept.and_then(|name| document.design.own_pattern(&name).cloned()) {
                    settings.keep_pattern(self.was.as_deref(), kept);
                }
            }
            Some(Done::Remove) => {
                if let Some(was) = &self.was {
                    document.drop_pattern(was);
                    settings.drop_pattern(was);
                }
            }
            Some(Done::Canvas) => return Asked::Canvas(self.draft(document)),
        }
        Asked::Done
    }

    /// The drawing in its room. Each point of it is taken hold of and
    /// moved: the points at the same place go together, so lines that
    /// meet stay met. A line clicked twice has a point more there, and
    /// a point clicked twice is taken away. Of a new one drawn by hand,
    /// a click where there's nothing is the line's next point.
    fn room(&mut self, ui: &mut Ui) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let (room, ground) = ui.allocate_exact_size(vec2(WIDE, ROOM), Sense::click());
        ground.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, said.pattern_drawing));
        ui.painter()
            .rect_filled(room, CornerRadius::same(10), colors.quiet_fill());
        let (middle, per_mm) = (self.middle, self.per_mm);
        let place =
            |at: Point| -> Pos2 { room.center() + vec2((at.x - middle.x) as f32, (at.y - middle.y) as f32) * per_mm };
        let back = |at: Pos2| -> Point {
            let from = (at - room.center()) / per_mm;
            pt(middle.x + f64::from(from.x), middle.y + f64::from(from.y))
        };
        let within = room.shrink(HELD + 2.0);
        let now = ui.input(|input| input.time);

        // Its points first, so the drawing is as they leave it.
        let mut count = 0;
        let mut held = Vec::new();
        let mut gone = None;
        for line in 0..self.lines.len() {
            for index in 0..self.lines[line].points.len() {
                count += 1;
                let at = self.lines[line].points[index].at;
                let spot = Rect::from_center_size(place(at), Vec2::splat(REACH));
                let id = ui.scope_id().with(("pattern_point", line, index));
                let response = ui.interact(spot, id, Sense::click_and_drag());
                let called = format!("{} {count}", said.pattern_point);
                response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &called));
                let in_hand = response.dragged();
                if in_hand || response.hovered() {
                    ui.ctx().set_cursor_icon(if in_hand {
                        CursorIcon::Grabbing
                    } else {
                        CursorIcon::Grab
                    });
                }
                if in_hand && response.drag_delta() != Vec2::ZERO {
                    // (No further than the room goes.)
                    let to = within.clamp(place(at) + response.drag_delta());
                    let by = (to - place(at)) / per_mm;
                    self.move_from(at, pt(f64::from(by.x), f64::from(by.y)));
                }
                // (The click that put it, and the next right after,
                // are one: it isn't taken away by them.)
                let just_put = (self.put).is_some_and(|(l, i, when)| (l, i) == (line, index) && now - when < JUST);
                if response.double_clicked() && !just_put {
                    gone = Some((line, index));
                }
                held.push((line, index, in_hand || response.hovered()));
            }
        }
        if let Some((line, index)) = gone {
            self.take_away(line, index);
            held.clear();
        } else if let Some(at) = ground.interact_pointer_pos().filter(|_| ground.clicked()) {
            let at = back(within.clamp(at));
            // The line it's on, where it's on one.
            let on = (self.lines.iter().enumerate())
                .filter_map(|(line, nodes)| nodes.nearest(at).map(|(after, along, far)| (line, after, along, far)))
                .filter(|(.., far)| *far as f32 * per_mm <= ON_LINE)
                .min_by(|a, b| a.3.total_cmp(&b.3));
            match on {
                Some((line, after, along, _)) if ground.double_clicked() => {
                    // (Not on a point there is: that's the point's.)
                    let apart =
                        (self.lines[line].points.iter()).all(|point| (place(point.at) - place(at)).length() > HELD);
                    if let Some(more) = self.lines[line].inserted(after, along).filter(|_| apart) {
                        self.lines[line] = more;
                        self.put = Some((line, after + 1, now));
                        self.trouble = None;
                    }
                }
                Some(_) => {}
                None if self.by_hand => {
                    match self.lines.last_mut() {
                        Some(line) => line.points.push(Node::corner(at)),
                        None => self.lines.push(Nodes {
                            points: vec![Node::corner(at)],
                            closed: false,
                        }),
                    }
                    let line = self.lines.len() - 1;
                    self.put = Some((line, self.lines[line].points.len() - 1, now));
                    self.trouble = None;
                }
                None => {}
            }
            held.clear();
        }

        let painter = ui.painter_at(room);
        if self.lines.is_empty() {
            let font = theme::regular(12.5);
            let at = room.center();
            painter.text(
                at,
                egui::Align2::CENTER_CENTER,
                said.nothing_drawn,
                font,
                colors.text_secondary,
            );
        }
        let figure = self.drawn().figure;
        for line in figure.flatten(FLATTEN_TOLERANCE) {
            let mut points: Vec<Pos2> = line.points.iter().map(|at| place(*at)).collect();
            if line.closed {
                points.extend(points.first().copied());
            }
            if points.len() >= 2 {
                painter.add(Shape::line(points, Stroke::new(1.5, colors.text)));
            }
        }
        if held.is_empty() {
            // (Changed at this drawing: its points as they are now.)
            for line in &self.lines {
                for point in &line.points {
                    painter.circle_filled(place(point.at), POINT, colors.accent);
                }
            }
            ui.ctx().request_repaint();
        }
        for (line, index, in_hand) in held {
            let at = place(self.lines[line].points[index].at);
            let size = if in_hand { HELD } else { POINT };
            painter.circle_filled(at, size, colors.accent);
        }
    }

    /// Takes a point away, where that leaves a line (of a shape, a
    /// shape). Of a line that would be none: the whole line goes, where
    /// there are others; and drawn by hand, the point does, down to
    /// nothing.
    fn take_away(&mut self, line: usize, index: usize) {
        let Some(nodes) = self.lines.get(line) else {
            return;
        };
        if let Some(less) = nodes.without(index) {
            self.lines[line] = less;
        } else if self.by_hand && nodes.points.len() > 1 {
            self.lines[line].points.remove(index);
        } else if self.by_hand || self.lines.len() > 1 {
            self.lines.remove(line);
        }
        self.put = None;
    }

    /// Moves every point that's at `from` by `by`, mm, its handles with
    /// it.
    fn move_from(&mut self, from: Point, by: Point) {
        for line in &mut self.lines {
            for index in 0..line.points.len() {
                let at = line.points[index].at;
                if at.distance(from) < 1e-9 {
                    *line = line.moved(index, at + by);
                }
            }
        }
    }
}

/// A field with what it's called before it.
fn typed(ui: &mut Ui, name: &str, text: &mut String, hint: &str) {
    ui.horizontal(|ui| {
        called(ui, name);
        let id = ui.scope_id().with(("pattern_field", name));
        field(ui, WIDE - CALLED, name, id, text, hint);
    });
}

/// What a field or a box of the window is called, before it.
fn called(ui: &mut Ui, name: &str) {
    let colors = theme::palette(ui.ctx());
    let (label, _) = ui.allocate_exact_size(vec2(CALLED, 26.0), Sense::hover());
    widgets::words_at(
        ui,
        label.left_center(),
        egui::Align2::LEFT_CENTER,
        name,
        theme::regular(12.5),
        colors.text_secondary,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use broidy_engine::model::MotifStitch;

    #[test]
    fn a_new_pattern_begins_from_the_drawing_in_an_svg_file_a_few_millimetres_across() {
        let document = Document::new("d");
        let mut editor = Editor::new(&document, &[]);
        assert_eq!(editor.name, "Pattern 1");
        assert!(editor.by_hand && !editor.is_drawn());

        // A line and a box, a hundred across: both its lines, eight.
        let drawing = br#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="50mm" viewBox="0 0 100 50">
            <path d="M0 0 L100 50" fill="none" stroke="black"/>
            <rect x="10" y="10" width="20" height="20"/>
        </svg>"#;
        editor.bring_svg(drawing);
        assert_eq!(editor.trouble, None);
        assert!(!editor.by_hand && editor.is_drawn());
        assert_eq!(editor.lines.len(), 2);
        let (wide, tall) = MotifStitch::drawn(editor.drawn().figure).figure_size();
        assert!(
            (wide - 8.0).abs() < 0.01 && (tall - 4.0).abs() < 0.01,
            "{wide} × {tall}"
        );

        // One with nothing drawn in it, or that's no drawing, says so,
        // and what's there stays.
        let before = editor.lines.clone();
        for nothing in [
            &br#"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm"/>"#[..],
            b"no drawing",
        ] {
            editor.bring_svg(nothing);
            assert_eq!(editor.trouble, Some(words().pattern_nothing_in));
            assert_eq!(editor.lines, before);
        }
        // And one with more points than can be moved one by one.
        let many: String = (0..=MOST_POINTS).map(|i| format!("L{} {}", i, i % 2)).collect();
        let dense = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="500mm" height="5mm" viewBox="0 0 500 5"><path d="M0 0 {many}" fill="none" stroke="black"/></svg>"#
        );
        editor.bring_svg(dense.as_bytes());
        assert_eq!(editor.trouble, Some(words().pattern_too_many));
        assert_eq!(editor.lines, before);
    }

    #[test]
    fn a_new_pattern_is_called_by_a_number_neither_the_design_nor_the_ones_kept_have() {
        let document = Document::new("d");
        let kept = |name: &str| OwnPattern {
            name: name.to_string(),
            folder: String::new(),
            figure: Path::polyline(&[pt(0.0, 0.0), pt(4.0, 2.0)], false),
            tile: None,
            layout: None,
        };
        let library = [kept("Pattern 1"), kept("Pattern 2")];
        assert_eq!(Editor::new(&document, &library).name, "Pattern 3");
    }

    #[test]
    fn a_point_is_taken_away_down_to_a_line_or_drawn_by_hand_to_nothing() {
        let document = Document::new("d");
        let mut editor = Editor::new(&document, &[]);
        let corner = |x: f64| Node::corner(pt(x, 0.0));
        editor.lines = vec![Nodes {
            points: vec![corner(0.0), corner(2.0), corner(4.0)],
            closed: false,
        }];
        // By hand: one by one, to none.
        for left in [2, 1] {
            editor.take_away(0, 0);
            assert_eq!(editor.lines[0].points.len(), left);
        }
        assert!(!editor.is_drawn());
        editor.take_away(0, 0);
        assert!(editor.lines.is_empty());

        // Of a pattern there was: a line stays a line, where it's the
        // only one; one of several goes whole.
        let two = Nodes {
            points: vec![corner(0.0), corner(2.0)],
            closed: false,
        };
        editor.by_hand = false;
        editor.lines = vec![two.clone()];
        editor.take_away(0, 1);
        assert_eq!(editor.lines, std::slice::from_ref(&two));
        editor.lines = vec![two.clone(), two.clone()];
        editor.take_away(1, 0);
        assert_eq!(editor.lines, [two]);
    }
}
