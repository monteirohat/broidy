//! The window a pattern's points are moved in: opened from the pencil
//! beside the Stitch panel's Pattern row, over the window.
//!
//! What's changed is a copy: of one of the engine's patterns, or of a
//! drawing used as one, kept among the design's own under a name, in a
//! folder, and what's picked is sewn with it. One of the design's own is
//! changed itself, wherever the design uses it. A sashiko is drawn by
//! rule, and has no points to move.

use crate::document::Document;
use crate::settings_window::field;
use crate::stitch::note;
use crate::theme::{self, BOLD};
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::{FLATTEN_TOLERANCE, Nodes, Path, Point, Rect as Box, pt};
use broidy_engine::model::{FillTexture, MotifLayout, OwnPattern};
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

/// What was answered in the window.
enum Done {
    Cancel,
    Save,
    Remove,
}

/// The window, and what it keeps while it's open.
pub(crate) struct Editor {
    /// The pattern of the design's own that's being changed, as it was
    /// called. None: a copy is.
    was: Option<String>,
    name: String,
    folder: String,
    /// The drawing's lines, each by the points it goes through.
    lines: Vec<Nodes>,
    tile: Option<(f64, f64)>,
    layout: Option<MotifLayout>,
    /// Where the drawing lies in its room: what of it is at the room's
    /// middle, mm, and how many points a millimetre is. As it was when
    /// the window opened: its points move, not the page under them.
    middle: Point,
    per_mm: f32,
}

impl Editor {
    /// The window for the pattern what's picked is sewn with. None, of
    /// a sashiko, or of a figure with no line to it.
    pub(crate) fn of(document: &Document, texture: &FillTexture) -> Option<Editor> {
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
                    name: design.free_pattern_name(&wanted, None),
                    ..OwnPattern::of(set)
                };
                (None, copy)
            }
        };
        let lines: Vec<Nodes> = pattern.figure.subpaths.iter().filter_map(Nodes::of).collect();
        let all: Vec<Point> = (pattern.figure.flatten(FLATTEN_TOLERANCE).into_iter())
            .flat_map(|line| line.points)
            .collect();
        if lines.is_empty() || all.is_empty() {
            return None;
        }
        let bounds = Box::of(&all);
        let across = (WIDE / bounds.width().max(0.5) as f32).min(ROOM / bounds.height().max(0.5) as f32);
        Some(Editor {
            was,
            name: pattern.name,
            folder: pattern.folder,
            lines,
            tile: pattern.tile,
            layout: pattern.layout,
            middle: bounds.center(),
            per_mm: TAKEN * across,
        })
    }

    /// The pattern as it's drawn in the window now.
    fn drawn(&self) -> OwnPattern {
        OwnPattern {
            name: self.name.clone(),
            folder: self.folder.clone(),
            figure: Path {
                subpaths: self.lines.iter().map(Nodes::subpath).collect(),
            },
            tile: self.tile,
            layout: self.layout,
        }
    }

    /// Shows the window over the app's, and does what's answered in it:
    /// the pattern kept, taken from the gallery, or left as it was.
    /// False, once it's answered: the window is done with.
    pub(crate) fn show(&mut self, ctx: &egui::Context, document: &mut Document) -> bool {
        let said = words();
        let colors = theme::palette(ctx);
        let mut answer = None;
        let shown = egui::Modal::new(egui::Id::unique("edit_pattern"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(theme::TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(WIDE);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let title = egui::RichText::new(said.edit_pattern)
                    .font(theme::font(16.0, BOLD))
                    .color(colors.text);
                ui.add(egui::Label::new(title).selectable(false));
                ui.add_space(6.0);
                note(ui, said.edit_pattern_notes[usize::from(self.was.is_some())]);
                ui.add_space(10.0);
                typed(ui, said.name, &mut self.name, "");
                ui.add_space(6.0);
                typed(ui, said.a_folder, &mut self.folder, said.my_patterns);
                ui.add_space(10.0);
                self.room(ui);
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if self.was.is_some() && widgets::capsule(ui, said.remove_from_gallery, false, true).clicked() {
                        answer = Some(Done::Remove);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::capsule(ui, said.save, true, true).clicked() {
                            answer = Some(Done::Save);
                        }
                        if widgets::capsule(ui, said.cancel, false, true).clicked() {
                            answer = Some(Done::Cancel);
                        }
                    });
                });
            });
        let pressed = |key: Key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        if pressed(Key::Escape) || shown.should_close() {
            answer = Some(Done::Cancel);
        } else if pressed(Key::Enter) {
            answer = Some(Done::Save);
        }
        match answer {
            None => return true,
            Some(Done::Cancel) => {}
            Some(Done::Save) => {
                document.keep_pattern(self.was.as_deref(), self.drawn());
            }
            Some(Done::Remove) => {
                if let Some(was) = &self.was {
                    document.drop_pattern(was);
                }
            }
        }
        false
    }

    /// The drawing in its room, each point of it to take hold of and
    /// move: the points at the same place go together, so lines that
    /// meet stay met.
    fn room(&mut self, ui: &mut Ui) {
        let colors = theme::palette(ui.ctx());
        let (room, _) = ui.allocate_exact_size(vec2(WIDE, ROOM), Sense::hover());
        ui.painter()
            .rect_filled(room, CornerRadius::same(10), colors.quiet_fill());
        let (middle, per_mm) = (self.middle, self.per_mm);
        let place =
            |at: Point| -> Pos2 { room.center() + vec2((at.x - middle.x) as f32, (at.y - middle.y) as f32) * per_mm };
        let within = room.shrink(HELD + 2.0);

        // Its points first, so the drawing is as they leave it.
        let mut count = 0;
        let mut held = Vec::new();
        for line in 0..self.lines.len() {
            for index in 0..self.lines[line].points.len() {
                count += 1;
                let at = self.lines[line].points[index].at;
                let spot = Rect::from_center_size(place(at), Vec2::splat(REACH));
                let id = ui.scope_id().with(("pattern_point", line, index));
                let response = ui.interact(spot, id, Sense::drag());
                let called = format!("{} {count}", words().pattern_point);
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
                held.push((line, index, in_hand || response.hovered()));
            }
        }

        let painter = ui.painter_at(room);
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
        for (line, index, in_hand) in held {
            let at = place(self.lines[line].points[index].at);
            let size = if in_hand { HELD } else { POINT };
            painter.circle_filled(at, size, colors.accent);
        }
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
fn typed(ui: &mut Ui, called: &str, text: &mut String, hint: &str) {
    let colors = theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        let (label, _) = ui.allocate_exact_size(vec2(CALLED, 26.0), Sense::hover());
        widgets::words_at(
            ui,
            label.left_center(),
            egui::Align2::LEFT_CENTER,
            called,
            theme::regular(12.5),
            colors.text_secondary,
        );
        let id = ui.scope_id().with(("pattern_field", called));
        field(ui, WIDE - CALLED, called, id, text, hint);
    });
}
