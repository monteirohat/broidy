//! The work area: the table, the hoop on it with its cloth and grid,
//! the pictures laid on it to draw over, the design on it (as shapes,
//! as thread or as the lines of its stitches), and the rulers along
//! the top and the left.

use crate::document::{Document, Flat, Thread};
use crate::fabric::{self, Fabrics};
use crate::references;
use crate::settings::Look;
use crate::theme::{self, BOLD, HOOP_EDGE, MEDIUM, Palette, faded};
use crate::tools::{Tool, Tools};
use crate::unit::Unit;
use crate::words::words;
use crate::work::Work;
use crate::yarn;
use broidy_engine::geom::{self, Transform, pt};
use broidy_engine::model::{Color, ObjectId};
use broidy_engine::weave;
use eframe::egui::epaint::{Mesh, RectShape, Vertex, WHITE_UV};
use eframe::egui::{
    self, Color32, CornerRadius, Key, Modifiers, Painter, PointerButton, Pos2, Rect, Sense, Shape, Stroke, StrokeKind,
    Ui, Vec2, pos2, vec2,
};

/// How the design is shown on the cloth.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClothView {
    /// As it's drawn: each object its shape, flat, with no stitch on it.
    Shapes,
    /// As it's sewn: the thread of each stitch.
    #[default]
    Thread,
    /// A thin line from each needle point to the next, and a dot at
    /// each.
    Lines,
}

/// Points on the screen to a millimetre when the design is shown at its
/// real size: a screen's usual 96 to the inch.
pub const REAL_SIZE: f32 = 96.0 / 25.4;

/// The zooms the buttons step through: 1 is the real size.
pub const STOPS: [f32; 18] = [
    0.2, 0.25, 0.33, 0.5, 0.67, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 15.0, 24.0, 32.0,
];

/// How wide a ruler is.
const RULER: f32 = 22.0;
/// The room left round the hoop when it's fitted to the view.
const ROOM: f32 = 36.0;
/// How wide a thread lies, mm: the engine's width, which every picture
/// of the stitches draws it as, the one an agent is shown among them.
const THREAD: f32 = broidy_engine::plan::THREAD_WIDTH as f32;
/// How far off a thread's middle its light is, of how wide it's drawn,
/// where it's lit from a side.
const SHINE_OFF: f32 = 0.2;
/// How wide the line through the needle points is, and the edge of a
/// shape shown flat.
const THIN: f32 = 1.0;
/// A thread turns straight back along itself where its way on is the
/// opposite of its way there to within this, the sine of the angle
/// between them: a seventeenth of a degree, far over what the rounding
/// of its places on the screen comes to and far under the turn between
/// two stitches of the widest satin.
const TURNS_BACK: f32 = 0.001;
/// How wide an object that's a line alone is shown, as a shape.
const LINE: f32 = 1.5;
/// A needle point's dot, across its half.
const NEEDLE: f32 = 1.7;
/// The needle points are marked from this many points to a millimetre:
/// closer, they run together.
const NEEDLES_FROM: f32 = 3.0;
/// The way the needle goes without sewing: a dashed line, so wide, so
/// long its dashes and so far apart.
const JUMP: Color32 = Color32::from_rgba_premultiplied(80, 80, 80, 230);
const JUMP_WIDE: f32 = 1.5;
const JUMP_DASH: (f32, f32) = (5.0, 4.0);
/// The line round the embroidery's area: a color of its own, that
/// isn't the accent's (what's picked has that) nor the player's red.
const AREA: Color32 = theme::hex(0xD6249F);
/// What shows an agent at work on the design: a violet of its own.
/// (The comments put on the cloth for it are in it too.)
pub(crate) const AGENT: Color32 = theme::hex(0x7C4DFF);
/// How far out from what it's changed its line goes round.
const AGENT_OUT: f32 = 6.0;
/// How long the band of light takes to pass across, in seconds; and
/// how fast the line's dashes go round, a second.
const AGENT_PASS: f64 = 1.6;
const AGENT_MARCH: f64 = 24.0;
/// Broidy's capybara in the agent's tag: this large, as wide to tall
/// as it's drawn.
const AGENT_SIGN: Vec2 = vec2(20.0, 12.0);
/// The dashes of the line round the embroidery's area, and the gaps between.
const AREA_DASH: (f32, f32) = (6.0, 4.0);
/// An object's number in the sewing order: light figures in a dark
/// pill so tall, with a light line round it, to be read over any
/// thread and any cloth; and how far apart two of them are kept.
const ORDER_FILL: Color32 = Color32::from_rgba_premultiplied(26, 26, 30, 240);
const ORDER_INK: Color32 = Color32::WHITE;
const ORDER_TALL: f32 = 20.0;
const ORDER_APART: f32 = 3.0;
/// Where the player's needle is: a ring round it and a cross through
/// it, so wide a line, the ring so far across its half, and the arms of
/// the cross from so far out to so far.
const PLAYED: Color32 = Color32::from_rgb(255, 60, 60);
const PLAYED_WIDE: f32 = 2.0;
const PLAYED_RING: f32 = 9.0;
const PLAYED_ARMS: (f32, f32) = (4.0, 16.0);

/// How the cloth is shown, for one drawing of it.
pub struct Seen<'a> {
    pub view: ClothView,
    /// What the eye in the foot has on. (Thread is drawn as yarn only
    /// where the window can: see [`crate::yarn::ready`].)
    pub look: Look,
    pub fabrics: &'a mut Fabrics,
    /// The rulers are shown along the top and the left.
    pub rulers: bool,
    /// The guides ruled across the cloth are shown, the rulers shown or
    /// not.
    pub guides: bool,
    /// The player is sewing the design: how far it's got.
    pub played: Option<Played>,
    /// An agent is at work on the design: what on, and what it's doing.
    pub agent: Option<AtWork>,
}

/// An agent at work on a design: the part of it the agent has just
/// changed (mm; the whole hoop, with none), and what it's doing, in a word.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtWork {
    pub area: Option<geom::Rect>,
    pub doing: &'static str,
}

/// How far the player has got with a design: how many of its needle
/// points are sewn, and whether the ways the needle went without sewing
/// are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Played {
    pub sewn: usize,
    pub jumps: bool,
}

/// What of a thread is laid: itself, as thread or as a thin line, and a
/// dot at each of its needle points.
#[derive(Clone, Copy)]
struct Laid {
    body: Option<ClothView>,
    needles: bool,
}

/// The stitches last drawn as yarn: of which plan, with what moved and
/// hidden, as the shader has them, and the number they go by.
struct Spun {
    planned: u64,
    moved: Option<(Vec<ObjectId>, Transform)>,
    hidden: Option<ObjectId>,
    /// How thick the thread was, mm.
    thick: f32,
    stitches: std::sync::Arc<Vec<u8>>,
    version: u64,
}
/// One object's thread, apart from the rest of the design's: drawn
/// again over what's gone dark, while its stitches are set by hand.
struct Standing {
    planned: u64,
    object: ObjectId,
    /// How thick the thread was, mm.
    thick: f32,
    threads: Vec<Thread>,
    /// As the shader that draws yarn has it.
    stitches: std::sync::Arc<Vec<u8>>,
    version: u64,
}

/// The hoop's corners, mm.
const HOOP_CORNER: f32 = 6.0;
/// The grid where the design doesn't say, mm between its lines.
const USUAL_GRID: f64 = 10.0;
/// Lines of the grid closer than this aren't drawn.
const CLOSEST_GRID: f32 = 6.0;
/// The cloth where the design doesn't say: Natural.
pub const NATURAL_CLOTH: Color = Color::rgb(0xFB, 0xF9, 0xF4);
const NATURAL: Color32 = theme::hex(0xFBF9F4);

/// Where the cloth is in the window, and how large.
pub struct Canvas {
    /// How many times the real size it's shown at.
    zoom: f32,
    /// The point of the cloth in the middle of the view: millimetres
    /// from the hoop's middle.
    middle: Vec2,
    /// The hoop is to be fitted to the view when it's next drawn.
    fit: bool,
    /// The view as it was last drawn, to zoom about its middle.
    pub(crate) view: Rect,
    /// What the tool in hand is in the middle of.
    pub(crate) work: Work,
    /// The fill angle tool: which way the rows of the fill picked run,
    /// set on the cloth.
    pub(crate) rows: crate::rows::Rows,
    /// A Flow Run's direction set on the cloth: its guide lines drawn,
    /// or the point its strokes go from put.
    pub(crate) guides: crate::guides::Guides,
    /// The guides ruled across the cloth: whether they're shown, and
    /// the one the pointer holds.
    pub(crate) ruled: crate::ruled::Ruling,
    /// Set Order: the parts of the object picked, clicked in the order
    /// they're to be sewn.
    pub(crate) parts_order: crate::order::Ordering,
    /// The point of the one object picked that a press on the cloth is
    /// to put, where sewing starts or ends.
    pub(crate) ends: crate::ends::Ends,
    /// The Rotate tool: the point what's picked turns about, where it
    /// was put by hand.
    pub(crate) turn: crate::turn::Turning,
    /// The menu a click of the secondary button brings up over the
    /// cloth.
    pub(crate) menu: crate::cloth_menu::ClothMenu,
    /// An object's stitches set by hand on the cloth: its needle
    /// points shown, to be moved.
    pub(crate) by_hand: crate::by_hand::ByHand,
    /// The design's stitches as yarn, as they were last drawn.
    spun: Option<Spun>,
    /// The thread of the object that stands out over the rest, while
    /// its stitches are set by hand, as it was last drawn.
    standing: Option<Standing>,
    /// The density heatmap of the design, as it was last drawn.
    pub(crate) heat: crate::heat::Heat,
    /// Annotate: the comments put on the cloth for the agent, and the
    /// one being written.
    pub(crate) notes: crate::annotate::Noting,
    /// Which of the shader's places its yarn is kept in: its own, where
    /// two cloths are drawn in the one window (a lesson in Split).
    yarns: u64,
    /// A picture shown early (see [`crate::drawing`]): drawn faintly
    /// where it will be laid, over the design's own, and no part of the
    /// design. Said by the app before each drawing.
    pub(crate) early: Option<(broidy_engine::model::Image, Transform)>,
    /// How thread is drawn, as the eye in the foot has it: how thick,
    /// and the way to its light.
    strand: Strand,
}

/// How thread is drawn: how thick (mm), and the way across the cloth to
/// where its light is, a step long (none, lit straight on).
#[derive(Clone, Copy, PartialEq)]
struct Strand {
    thick: f32,
    toward: Vec2,
}

impl Strand {
    fn of(look: Look) -> Strand {
        let [x, y] = look.light.toward();
        Strand {
            thick: look.thickness_mm() as f32,
            toward: vec2(x, y),
        }
    }
}

impl Default for Canvas {
    fn default() -> Self {
        Canvas {
            zoom: 1.0,
            middle: Vec2::ZERO,
            fit: true,
            view: Rect::NOTHING,
            work: Work::default(),
            rows: crate::rows::Rows::default(),
            guides: crate::guides::Guides::default(),
            ruled: crate::ruled::Ruling::default(),
            parts_order: crate::order::Ordering::default(),
            ends: crate::ends::Ends::default(),
            turn: crate::turn::Turning::default(),
            menu: crate::cloth_menu::ClothMenu::default(),
            by_hand: crate::by_hand::ByHand::default(),
            spun: None,
            standing: None,
            heat: crate::heat::Heat::default(),
            notes: crate::annotate::Noting::default(),
            yarns: 0,
            early: None,
            strand: Strand::of(Look::default()),
        }
    }
}

/// The grid's lines on a cloth: as (color, how much of it shows).
fn grid_color(cloth: Option<Color>) -> (Color32, f32) {
    let Some(cloth) = cloth else {
        return (Color32::BLACK, 0.07);
    };
    let luminance = (0.2126 * f32::from(cloth.r) + 0.7152 * f32::from(cloth.g) + 0.0722 * f32::from(cloth.b)) / 255.0;
    if luminance < 0.45 {
        (Color32::WHITE, 0.24)
    } else {
        (Color32::BLACK, (0.08 + (1.0 - luminance) * 0.65).clamp(0.08, 0.30))
    }
}

fn color(of: Color) -> Color32 {
    Color32::from_rgb(of.r, of.g, of.b)
}

/// Thread as the shader that draws it as yarn has it: a stitch from each
/// needle point to the next. That of the objects in `moved` where their
/// move, turn or resizing takes it, and none of the one `hidden`.
fn spun(threads: &[Thread], moved: Option<(&[ObjectId], Transform)>, hidden: Option<ObjectId>, thick: f32) -> Vec<u8> {
    let mut stitches = Vec::new();
    for thread in threads {
        if thread.object.is_some() && thread.object == hidden {
            continue;
        }
        let by = moved
            .filter(|(ids, _)| thread.object.is_some_and(|object| ids.contains(&object)))
            .map(|(_, by)| by);
        let place = |p: &[f32; 2]| match by {
            Some(by) => {
                let p = by.apply(pt(f64::from(p[0]), f64::from(p[1])));
                [p.x as f32, p.y as f32]
            }
            None => *p,
        };
        for ends in thread.points.windows(2) {
            yarn::stitch(&mut stitches, place(&ends[0]), place(&ends[1]), thread.color, thick);
        }
    }
    stitches
}

/// A thread's color for the dots at its needle points: darker, to tell
/// them from the line through them.
fn shade(of: Color) -> Color32 {
    let dim = |c: u8| (f32::from(c) * 0.45).round() as u8;
    Color32::from_rgba_unmultiplied(dim(of.r), dim(of.g), dim(of.b), 230)
}

/// A thread's color where the light catches it.
fn shine(of: Color) -> Color32 {
    let lift = |c: u8| (f32::from(c) + (255.0 - f32::from(c)) * 0.32) as u8;
    Color32::from_rgb(lift(of.r), lift(of.g), lift(of.b))
}

/// How far in from a rounded rectangle's side a line across it starts,
/// when it's `along` from the nearer of the two sides it runs beside.
fn rounded_inset(along: f32, corner: f32) -> f32 {
    if along >= corner {
        return 0.0;
    }
    let short = corner - along;
    corner - (corner * corner - short * short).max(0.0).sqrt()
}

/// How far apart a ruler's numbers may be in a unit, the nearest first,
/// each with how many ticks lie between two of them.
fn ruler_steps(unit: Unit) -> &'static [(f32, u32)] {
    match unit {
        Unit::Millimeters => &[
            (1.0, 1),
            (2.0, 2),
            (5.0, 5),
            (10.0, 10),
            (20.0, 4),
            (50.0, 5),
            (100.0, 10),
            (200.0, 4),
            (500.0, 5),
        ],
        // The millimetre's marks, counted in tens.
        Unit::Centimeters => &[
            (0.1, 1),
            (0.2, 2),
            (0.5, 5),
            (1.0, 10),
            (2.0, 4),
            (5.0, 5),
            (10.0, 10),
            (20.0, 4),
            (50.0, 5),
        ],
        // An inch is halved, and halved again, down to its sixteenths.
        Unit::Inches => &[
            (0.125, 2),
            (0.25, 4),
            (0.5, 4),
            (1.0, 8),
            (2.0, 4),
            (5.0, 5),
            (10.0, 10),
            (20.0, 4),
            (50.0, 5),
        ],
        Unit::Points | Unit::Pixels => &[
            (5.0, 5),
            (10.0, 10),
            (20.0, 4),
            (50.0, 5),
            (100.0, 10),
            (200.0, 4),
            (500.0, 5),
            (1000.0, 10),
            (2000.0, 4),
        ],
    }
}

/// How far apart a ruler's numbers are, in its unit, when one of the
/// unit is `scale` points: far enough to read, and how many ticks lie
/// between.
fn ruler_step(scale: f32, unit: Unit) -> (f32, u32) {
    let steps = ruler_steps(unit);
    let (step, parts) = (steps.iter().copied())
        .find(|(step, _)| step * scale >= 48.0)
        .unwrap_or(steps[steps.len() - 1]);
    // Ticks never closer than 4 apart.
    let parts = if step / parts as f32 * scale >= 4.0 {
        parts
    } else if parts % 2 == 0 {
        2
    } else {
        1
    };
    (step, parts)
}

/// The sizes offered to zoom to, as percentages of the real size.
pub const SIZES: [u32; 9] = [800, 600, 400, 300, 200, 150, 100, 50, 25];

/// The percentage someone typed for the zoom: a number, with or without
/// its sign, and with a comma or a point in it.
pub fn percent_typed(typed: &str) -> Option<f32> {
    let figures = typed.trim().trim_end_matches('%').trim_end().replace(',', ".");
    let percent: f32 = figures.parse().ok()?;
    (percent.is_finite() && percent > 0.0).then_some(percent)
}

impl Canvas {
    /// Points to a millimetre, as it's shown now.
    pub(crate) fn scale(&self) -> f32 {
        self.zoom * REAL_SIZE
    }

    /// The zoom, as the percentage shown: 100 is the real size.
    pub fn percent(&self) -> u32 {
        (self.zoom * 100.0).round() as u32
    }

    /// Has the hoop fill the view the next time it's drawn.
    pub fn fit_hoop(&mut self) {
        self.fit = true;
    }

    /// Zooms to a percentage of the real size, about the middle of the
    /// view: as near it as the zoom goes.
    pub fn zoom_to(&mut self, percent: f32) {
        self.zoom_about(self.view.center(), percent / 100.0);
    }

    /// To the next stop up.
    pub fn zoom_in(&mut self) {
        let next = STOPS.into_iter().find(|stop| *stop > self.zoom * 1.001);
        self.zoom_about(self.view.center(), next.unwrap_or(STOPS[STOPS.len() - 1]));
    }

    /// To the next stop down.
    pub fn zoom_out(&mut self) {
        let next = STOPS.into_iter().rev().find(|stop| *stop < self.zoom * 0.999);
        self.zoom_about(self.view.center(), next.unwrap_or(STOPS[0]));
    }

    /// Zooms to `zoom`, keeping the point of the cloth under `at` where
    /// it is on the screen.
    fn zoom_about(&mut self, at: Pos2, zoom: f32) {
        let zoom = zoom.clamp(STOPS[0], STOPS[STOPS.len() - 1]);
        if self.view.is_positive() {
            let held = self.on_cloth(at);
            self.zoom = zoom;
            let now = self.on_cloth(at);
            self.middle += held - now;
        } else {
            self.zoom = zoom;
        }
        self.fit = false;
    }

    /// The view as it is: how far it's zoomed, and the point of the
    /// cloth in its middle.
    pub(crate) fn look(&self) -> (f32, Vec2) {
        (self.zoom, self.middle)
    }

    /// The same, with whether the hoop is still to be fitted to the
    /// view: for a rehearsing copy to look at its cloth the same way.
    pub(crate) fn looked(&self) -> (f32, Vec2, bool) {
        (self.zoom, self.middle, self.fit)
    }

    pub(crate) fn look_as(&mut self, (zoom, middle, fit): (f32, Vec2, bool)) {
        (self.zoom, self.middle, self.fit) = (zoom, middle, fit);
    }

    /// Has the view be as it was.
    pub(crate) fn look_at(&mut self, zoom: f32, middle: Vec2) {
        (self.zoom, self.middle, self.fit) = (zoom, middle, false);
    }

    /// Slides the cloth by so many points of the screen.
    pub(crate) fn slide(&mut self, by: Vec2) {
        self.middle -= by / self.scale();
        self.fit = false;
    }

    /// Zooms until so many points go to a millimetre (as near it as the
    /// zoom goes), the point of the cloth under `at` staying there.
    pub(crate) fn scale_to(&mut self, at: Pos2, scale: f32) {
        self.zoom_about(at, scale / REAL_SIZE);
    }

    /// The point of the cloth, mm, under a point of the screen.
    pub(crate) fn on_cloth(&self, at: Pos2) -> Vec2 {
        self.middle + (at - self.view.center()) / self.scale()
    }

    /// Where on the screen a point of the cloth, mm, is.
    pub(crate) fn on_screen(&self, at: Vec2) -> Pos2 {
        self.view.center() + (at - self.middle) * self.scale()
    }

    /// A cloth of its own beside another's in the one window: its yarn
    /// is kept apart from the other's.
    pub(crate) fn beside() -> Canvas {
        Canvas {
            yarns: 16,
            ..Canvas::default()
        }
    }

    /// Has the room it's drawn in be this, before it's next drawn
    /// there: for what's worked out meanwhile from where the cloth is
    /// on the screen.
    pub(crate) fn put_in(&mut self, whole: Rect, rulers: bool) {
        let ruler = if rulers { RULER } else { 0.0 };
        self.view = Rect::from_min_max(whole.min + vec2(ruler, ruler), whole.max);
    }

    /// Whether the hoop is fitted to the view, or is still to be.
    pub(crate) fn fitted(&self, document: &Document) -> bool {
        if self.fit || !self.view.is_positive() {
            return true;
        }
        let hoop = vec2(document.design.hoop.width as f32, document.design.hoop.height as f32);
        let zoom = Self::fit_of(self.view, hoop);
        self.middle.length() < 0.01 && (self.zoom / zoom - 1.0).abs() < 0.001
    }

    /// How far a hoop is zoomed to fill a view.
    fn fit_of(view: Rect, hoop: Vec2) -> f32 {
        let fitted = ((view.width() - 2.0 * ROOM) / hoop.x).min((view.height() - 2.0 * ROOM) / hoop.y);
        (fitted / REAL_SIZE).clamp(STOPS[0], STOPS[STOPS.len() - 1])
    }

    /// Draws the cloth to be looked at and not worked on, in the room
    /// there is: a design beside the one that's in front (a lesson in
    /// Split). A scroll or a drag moves it, a pinch zooms it about the
    /// pointer and a double click fits its hoop to its room again; no
    /// tool does anything to it, and it's a little fainter than the one
    /// that's worked on.
    pub(crate) fn look_on(&mut self, ui: &mut Ui, document: &Document, unit: Unit, seen: Seen<'_>) {
        let (shown, look) = (seen.view, seen.look);
        self.strand = Strand::of(look);
        let colors = theme::palette(ui.ctx());
        let whole = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(whole, Sense::click_and_drag());
        let ruler = if seen.rulers { RULER } else { 0.0 };
        let view = Rect::from_min_max(whole.min + vec2(ruler, ruler), whole.max);
        self.view = view;
        let hoop = vec2(document.design.hoop.width as f32, document.design.hoop.height as f32);
        if self.fit && view.is_positive() {
            self.zoom = Self::fit_of(view, hoop);
            self.middle = Vec2::ZERO;
            self.fit = false;
        }
        if response.hovered() {
            let (scroll, pinch, pointer) = ui.input(|input| {
                (
                    input.smooth_scroll_delta(),
                    input.zoom_delta(),
                    input.pointer.hover_pos(),
                )
            });
            if pinch != 1.0 {
                self.zoom_about(pointer.unwrap_or(view.center()), self.zoom * pinch);
            } else if scroll != Vec2::ZERO {
                self.middle -= scroll / self.scale();
                self.fit = false;
            }
        }
        if response.double_clicked() {
            self.fit_hoop();
            ui.ctx().request_repaint();
        } else if response.dragged() {
            self.middle -= response.drag_delta() / self.scale();
            self.fit = false;
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        let reach = (hoop + view.size() / self.scale()) / 2.0 - Vec2::splat(24.0 / self.scale());
        self.middle = self.middle.clamp(-reach.max(Vec2::ZERO), reach.max(Vec2::ZERO));

        let painter = ui.painter_at(view);
        painter.rect_filled(view, 0.0, colors.table);
        self.hoop(&painter, document, hoop, seen.fabrics);
        self.references(&painter, document, None);
        if shown == ClothView::Shapes {
            self.flat(&painter, document.flat(), None, None);
        } else {
            let yarn = shown == ClothView::Thread && look.realistic_thread;
            let laid = Laid {
                body: (!yarn).then_some(shown),
                needles: shown == ClothView::Lines || look.needle_points,
            };
            if yarn {
                self.spin(&painter, document, None, None, None);
            }
            self.lay(&painter, &document.threads, None, None, laid, None);
        }
        if look.jumps {
            self.jumps(&painter, document);
        }
        // (As it was left: a little fainter than the one worked on.)
        painter.rect_filled(view, 0.0, faded(colors.table, 0.28));
        if seen.rulers {
            self.rulers(&ui.painter_at(whole), whole, colors, unit);
        }
    }

    /// Draws the work area in the room there is, moves and zooms the
    /// cloth as the pointer and the keys ask, and has the tool in hand
    /// do its work on the design.
    ///
    /// The rulers count in `unit`, and the design is shown as `seen`
    /// has it.
    pub fn show(&mut self, ui: &mut Ui, document: &mut Document, tools: &Tools, unit: Unit, seen: Seen<'_>) {
        let (shown, look, played) = (seen.view, seen.look, seen.played);
        self.strand = Strand::of(look);
        // (It's stitches the player sews: shapes have none to show.)
        let shown = if played.is_some() && shown == ClothView::Shapes {
            ClothView::Thread
        } else {
            shown
        };
        let colors = theme::palette(ui.ctx());
        let whole = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(whole, Sense::click_and_drag());
        // The cloth has the room the rulers leave: all of it, where
        // they aren't shown.
        let ruler = if seen.rulers { RULER } else { 0.0 };
        let view = Rect::from_min_max(whole.min + vec2(ruler, ruler), whole.max);
        self.view = view;
        let hoop = vec2(document.design.hoop.width as f32, document.design.hoop.height as f32);
        if self.fit && view.is_positive() {
            self.zoom = Self::fit_of(view, hoop);
            self.middle = Vec2::ZERO;
            self.fit = false;
        }
        // (While Annotate is on, a drag marks a box, whatever's in hand.)
        let hand = tools.in_hand() == Tool::Hand && !self.noting();
        self.listen(ui, &response, hand, played.is_some());
        // Never so far that the hoop is lost from view.
        let reach = (hoop + view.size() / self.scale()) / 2.0 - Vec2::splat(24.0 / self.scale());
        self.middle = self.middle.clamp(-reach.max(Vec2::ZERO), reach.max(Vec2::ZERO));
        // (While the player sews the design, the tools do nothing to it.)
        // (A guide drawn out of a ruler, or held by the arrow, has the
        // pointer before the tool in hand.)
        let free = played.is_none() && !self.rule(ui, &response, document, tools.in_hand(), seen.guides);
        if free {
            self.attend(ui, &response, document, tools);
            self.point_at_ruled(ui, &response, document, tools.in_hand());
        }
        // (The menu over the cloth, at a click of the secondary button:
        // not while the player sews, nor with a guide in the pointer.)
        self.cloth_menu(ui, &response, document, tools.in_hand(), free);

        let painter = ui.painter_at(view);
        painter.rect_filled(view, 0.0, colors.table);
        self.hoop(&painter, document, hoop, seen.fabrics);
        // What's picked is shown where it's being taken, before it's let go.
        let taken = self.work.moving().filter(|_| played.is_none());
        self.references(&painter, document, taken);
        let moved = taken.map(|by| (document.selection(), by));
        let hidden = self.work.hidden().filter(|_| played.is_none());
        let sewn = played.map(|played| played.sewn);
        if shown == ClothView::Shapes {
            self.flat(&painter, document.flat(), moved, hidden);
            self.flat(&painter, self.work.sketch(), None, None);
        } else {
            // As yarn, the thread itself is the shader's to draw.
            let yarn = shown == ClothView::Thread && look.realistic_thread;
            let laid = Laid {
                body: (!yarn).then_some(shown),
                needles: shown == ClothView::Lines || look.needle_points,
            };
            if yarn {
                self.spin(&painter, document, moved, hidden, sewn);
            }
            self.lay(&painter, &document.threads, moved, hidden, laid, sewn);
            if played.is_none() {
                self.lay(&painter, self.work.preview(), None, None, laid, None);
            }
        }
        // An object whose stitches are set by hand stands out: all else
        // a little darker, and it over that as it's shown.
        match self.sets_stitches().filter(|_| played.is_none()) {
            Some(object) => self.stand_out(&painter, document, object, shown, look.realistic_thread),
            None => self.standing = None,
        }
        match played {
            // The player's own, as far as it's got; and its needle.
            Some(played) => {
                if played.jumps {
                    self.jumped(&painter, document, played.sewn);
                }
                self.needle(&painter, document, played.sewn);
            }
            None if look.jumps => self.jumps(&painter, document),
            None => {}
        }
        // Where the design is heavy with thread, over its stitches:
        // of the whole of it, so not while the player sews it.
        let heat = played.is_none() && look.density;
        if heat {
            let (center, middle, scale) = (view.center(), self.middle, self.scale());
            let on_screen = |at: geom::Point| center + (vec2(at.x as f32, at.y as f32) - middle) * scale;
            self.heat.show(&painter, document, on_screen);
        }
        // (The player counts the sewing its own way.)
        if played.is_none() && look.sewing_order {
            self.order(&painter, document);
        }
        if look.sewing_area {
            self.area(&painter, document, unit);
        }
        if let Some(at_work) = seen.agent.filter(|_| played.is_none()) {
            self.agent(ui, &painter, at_work, hoop);
        }
        if played.is_none() {
            self.ruled_lines(&painter, document, colors, unit);
            let hover = response.hover_pos().filter(|at| view.contains(*at));
            self.overlay(&painter, document, tools, colors, hover, unit);
            // The comments put on the cloth for the agent, over it all.
            self.notes(ui, &painter, moved);
        }
        // Its legend, with the thread there is under the pointer.
        if heat {
            let here = (response.hover_pos())
                .filter(|at| view.contains(*at))
                .map(|at| self.on_cloth(at))
                .map(|at| self.heat.at(pt(f64::from(at.x), f64::from(at.y))))
                .filter(|thread| *thread > 0.0);
            self.heat.legend(&painter, view, here);
        } else {
            self.heat.put_away();
        }
        if seen.rulers {
            self.rulers(&ui.painter_at(whole), whole, colors, unit);
        }
        if played.is_none() {
            self.pieces(ui, document, tools);
            self.note_field(ui);
        }
    }

    /// `hand`: the Hand is the tool in hand, which drags the cloth as
    /// Space held does. `played`: the player is open, and Space is its
    /// own, to play and to pause.
    fn listen(&mut self, ui: &Ui, response: &egui::Response, hand: bool, played: bool) {
        let (scroll, pinch, pointer, space) = ui.input(|input| {
            (
                input.smooth_scroll_delta(),
                input.zoom_delta(),
                input.pointer.hover_pos(),
                input.key_down(Key::Space),
            )
        });
        if response.hovered() {
            if pinch != 1.0 {
                self.zoom_about(pointer.unwrap_or(self.view.center()), self.zoom * pinch);
            } else if scroll != Vec2::ZERO {
                self.middle -= scroll / self.scale();
                self.fit = false;
            }
        }
        // The cloth is moved with the middle button, or with Space held,
        // or with the Hand. (Not with Space while words are typed, when
        // it's one of them.)
        let hand = hand || space && !played && !self.work.is_typing();
        let moving = response.dragged_by(PointerButton::Middle) || hand && response.dragged_by(PointerButton::Primary);
        if moving {
            self.middle -= response.drag_delta() / self.scale();
            self.fit = false;
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if hand && response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        let pressed = |key: Key| ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, key));
        if pressed(Key::Plus) || pressed(Key::Equals) {
            self.zoom_in();
        }
        if pressed(Key::Minus) {
            self.zoom_out();
        }
        if pressed(Key::Num0) {
            self.fit_hoop();
            ui.ctx().request_repaint();
        }
        if pressed(Key::Num1) {
            self.zoom_to(100.0);
        }
    }

    /// The hoop on the table, with its cloth and its grid.
    fn hoop(&self, painter: &Painter, document: &Document, hoop: Vec2, fabrics: &mut Fabrics) {
        let scale = self.scale();
        let rect = Rect::from_min_max(self.on_screen(-hoop / 2.0), self.on_screen(hoop / 2.0));
        let corner = HOOP_CORNER * scale;
        let corners = CornerRadius::same(corner.round().min(255.0) as u8);
        let shadow = egui::Shadow {
            offset: [0, 3],
            blur: 10,
            spread: 0,
            color: Color32::from_black_alpha(31),
        };
        painter.add(shadow.as_shape(rect, corners));
        let cloth = document.design.view.cloth;
        painter.rect_filled(rect, corners, cloth.map_or(NATURAL, color));
        // The cloth's weave, at its true size: tiles as fine as there's
        // any seeing at the size the cloth is shown.
        let woven = document.design.view.weave.and_then(|weave| {
            let across = weave::REPEAT as f32 * scale * painter.ctx().pixels_per_point();
            let side = (fabric::SIDES.into_iter()).find(|side| *side as f32 >= 0.75 * across);
            let side = side.unwrap_or(fabric::SIDES[fabric::SIDES.len() - 1]);
            fabrics.tile(painter.ctx(), weave, cloth.unwrap_or(NATURAL_CLOTH), side)
        });
        if let Some(tile) = woven {
            let repeats = hoop / weave::REPEAT as f32;
            let laid = RectShape::filled(rect, corners, Color32::WHITE)
                .with_texture(tile, Rect::from_min_max(Pos2::ZERO, repeats.to_pos2()));
            painter.add(laid);
        }

        let spacing = document.design.view.grid.unwrap_or(USUAL_GRID) as f32;
        if spacing > 0.0 && spacing * scale >= CLOSEST_GRID {
            let (ink, share) = grid_color(cloth);
            // (Stronger over a weave, which has lines of its own.)
            let share = if woven.is_some() { (2.0 * share).min(0.5) } else { share };
            let line = |strong: bool| Stroke::new(1.0, faded(ink, if strong { (share * 3.2).min(1.0) } else { share }));
            let middle = self.on_screen(Vec2::ZERO);
            // Counted from the hoop's middle, out to each side.
            let across = (hoop.x / 2.0 / spacing).floor() as i32;
            for i in -across..=across {
                let x = middle.x + i as f32 * spacing * scale;
                let inset = rounded_inset((x - rect.left()).min(rect.right() - x), corner);
                if x - rect.left() > 0.5 && rect.right() - x > 0.5 {
                    painter.vline(
                        x.round() + 0.5,
                        (rect.top() + inset)..=(rect.bottom() - inset),
                        line(i == 0),
                    );
                }
            }
            let down = (hoop.y / 2.0 / spacing).floor() as i32;
            for i in -down..=down {
                let y = middle.y + i as f32 * spacing * scale;
                let inset = rounded_inset((y - rect.top()).min(rect.bottom() - y), corner);
                if y - rect.top() > 0.5 && rect.bottom() - y > 0.5 {
                    painter.hline(
                        (rect.left() + inset)..=(rect.right() - inset),
                        y.round() + 0.5,
                        line(i == 0),
                    );
                }
            }
        }
        painter.rect_stroke(rect, corners, Stroke::new(1.5, HOOP_EDGE), StrokeKind::Outside);
    }

    /// The pictures laid on the cloth to draw over, the first under the
    /// rest: over the cloth and its grid, under everything that's sewn,
    /// however the design is shown, each as strongly as it's set to
    /// show and where it's been put. One that's off the cloth isn't
    /// drawn. Those picked are where `taken` takes them, while they're
    /// being moved, turned or resized, but for one that's locked.
    fn references(&self, painter: &Painter, document: &Document, taken: Option<Transform>) {
        let design = &document.design;
        // (The picture's corners, as its texture has them.)
        let within = [pos2(0.0, 0.0), pos2(1.0, 0.0), pos2(1.0, 1.0), pos2(0.0, 1.0)];
        for reference in design.references.iter().filter(|reference| !reference.hidden) {
            let image = design.image(reference.image);
            let Some(drawn) = image.and_then(|image| references::drawn(painter.ctx(), image)) else {
                continue;
            };
            let strength = (reference.strength.clamp(0.0, 1.0) * 255.0).round() as u8;
            let ink = Color32::from_white_alpha(strength);
            let by = taken.filter(|_| !reference.locked && document.picked_references().contains(&reference.id));
            let mut laid = Mesh::with_texture(drawn.whole);
            for (corner, uv) in reference.corners().iter().zip(within) {
                laid.vertices.push(Vertex {
                    pos: self.placed(&[corner.x as f32, corner.y as f32], by),
                    uv,
                    color: ink,
                });
            }
            laid.indices = vec![0, 1, 2, 0, 2, 3];
            painter.add(Shape::mesh(laid));
        }
        // The picture shown early, before a lesson has laid it.
        if let Some((image, place)) = &self.early
            && let Some(drawn) = references::drawn(painter.ctx(), image)
        {
            let ink = Color32::from_white_alpha((crate::drawing::EARLY * 255.0).round() as u8);
            let mut laid = Mesh::with_texture(drawn.whole);
            for uv in within {
                let corner = place.apply(pt(f64::from(uv.x), f64::from(uv.y)));
                laid.vertices.push(Vertex {
                    pos: self.placed(&[corner.x as f32, corner.y as f32], None),
                    uv,
                    color: ink,
                });
            }
            laid.indices = vec![0, 1, 2, 0, 2, 3];
            painter.add(Shape::mesh(laid));
        }
    }

    /// Whether any of what's within `bounds` on the cloth is in view.
    fn in_view(&self, bounds: geom::Rect) -> bool {
        let seen = Rect::from_min_max(
            self.on_cloth(self.view.min).to_pos2(),
            self.on_cloth(self.view.max).to_pos2(),
        )
        .expand(THREAD.max(self.strand.thick));
        seen.intersects(Rect::from_min_max(
            pos2(bounds.min.x as f32, bounds.min.y as f32),
            pos2(bounds.max.x as f32, bounds.max.y as f32),
        ))
    }

    /// Where a point of the cloth is on the screen, once it's been
    /// taken where `by` takes it.
    fn placed(&self, p: &[f32; 2], by: Option<Transform>) -> Pos2 {
        match by {
            Some(by) => {
                let p = by.apply(pt(f64::from(p[0]), f64::from(p[1])));
                self.on_screen(vec2(p.x as f32, p.y as f32))
            }
            None => self.on_screen(vec2(p[0], p[1])),
        }
    }

    /// The objects as shapes, flat: what each covers in its thread's
    /// color, or the line along it. Those in `moved` are where their
    /// move, turn or resizing takes them, and the one `hidden` isn't
    /// shown.
    fn flat(
        &self,
        painter: &Painter,
        objects: &[Flat],
        moved: Option<(&[ObjectId], Transform)>,
        hidden: Option<ObjectId>,
    ) {
        let mut shapes = Vec::new();
        for object in objects {
            if hidden == Some(object.object) {
                continue;
            }
            let by = moved.filter(|(ids, _)| ids.contains(&object.object)).map(|(_, by)| by);
            if by.is_none() && !self.in_view(object.bounds) {
                continue;
            }
            let ink = color(object.color);
            let covered = !object.triangles.is_empty();
            if covered {
                let corners = object.corners.iter().map(|p| Vertex {
                    pos: self.placed(p, by),
                    uv: WHITE_UV,
                    color: ink,
                });
                shapes.push(Shape::mesh(Mesh {
                    indices: object.triangles.clone(),
                    vertices: corners.collect(),
                    ..Mesh::default()
                }));
            }
            // Round what it covers, a line to smooth its edge.
            let stroke = Stroke::new(if covered { THIN } else { LINE }, ink);
            for (line, closed) in &object.lines {
                let points: Vec<Pos2> = line.iter().map(|p| self.placed(p, by)).collect();
                shapes.push(if *closed {
                    Shape::closed_line(points, stroke)
                } else {
                    Shape::line(points, stroke)
                });
            }
        }
        painter.extend(shapes);
    }

    /// The design's thread as yarn: its stitches handed to the shader,
    /// worked out again only when they aren't the ones it has. What's
    /// being made is drawn over it, afresh each time.
    ///
    /// With `sewn` said, only the stitches there are once so many of the
    /// design's needle points are sewn.
    fn spin(
        &mut self,
        painter: &Painter,
        document: &Document,
        moved: Option<(&[ObjectId], Transform)>,
        hidden: Option<ObjectId>,
        sewn: Option<usize>,
    ) {
        let thick = self.strand.thick;
        let same = self.spun.as_ref().is_some_and(|spun| {
            spun.planned == document.planned()
                && spun.hidden == hidden
                && spun.thick == thick
                && spun.moved.as_ref().map(|(ids, by)| (ids.as_slice(), *by)) == moved
        });
        if !same {
            self.spun = Some(Spun {
                planned: document.planned(),
                moved: moved.map(|(ids, by)| (ids.to_vec(), by)),
                hidden,
                thick,
                stitches: std::sync::Arc::new(spun(&document.threads, moved, hidden, thick)),
                version: yarn::version(),
            });
        }
        // (A stitch between each of a thread's points and the next, in
        // the order they're sewn: the first so many are the ones sewn.)
        let only = sewn.map(|sewn| {
            let stitches = |thread: &Thread| thread.sewn(sewn).saturating_sub(1);
            document.threads.iter().map(stitches).sum()
        });
        let placed = |of: u64, stitches: std::sync::Arc<Vec<u8>>, version: u64, only: Option<usize>| yarn::Drawn {
            of,
            stitches,
            version,
            only,
            origin: self.on_screen(Vec2::ZERO) - self.view.min,
            scale: self.scale(),
            size: self.view.size(),
            light: self.strand.toward,
        };
        if let Some(spun) = &self.spun {
            painter.add(placed(self.yarns, spun.stitches.clone(), spun.version, only).shape(self.view));
        }
        let preview = self.work.preview();
        if !preview.is_empty() && sewn.is_none() {
            let stitches = std::sync::Arc::new(spun(preview, None, None, thick));
            painter.add(placed(self.yarns + 1, stitches, yarn::version(), None).shape(self.view));
        }
    }

    /// Lays a little dark over the cloth and all that's on it, and one
    /// object over that as the design is shown: flat, in thread, or as
    /// yarn. Its thread is set apart from the rest's only when the
    /// design's been sewn again.
    fn stand_out(&mut self, painter: &Painter, document: &Document, object: ObjectId, shown: ClothView, yarn: bool) {
        painter.rect_filled(self.view, 0.0, crate::by_hand::VEIL);
        if shown == ClothView::Shapes {
            if let Some(flat) = document.flat().iter().find(|flat| flat.object == object) {
                self.flat(painter, std::slice::from_ref(flat), None, None);
            }
            return;
        }
        let thick = self.strand.thick;
        let same = (self.standing.as_ref()).is_some_and(|standing| {
            standing.planned == document.planned() && standing.object == object && standing.thick == thick
        });
        if !same {
            let threads: Vec<Thread> = (document.threads.iter())
                .filter(|thread| thread.object == Some(object))
                .map(|thread| Thread {
                    color: thread.color,
                    points: thread.points.clone(),
                    bounds: thread.bounds,
                    object: thread.object,
                    first: thread.first,
                })
                .collect();
            self.standing = Some(Standing {
                planned: document.planned(),
                object,
                thick,
                stitches: std::sync::Arc::new(spun(&threads, None, None, thick)),
                threads,
                version: yarn::version(),
            });
        }
        let Some(standing) = &self.standing else {
            return;
        };
        let yarn = shown == ClothView::Thread && yarn;
        if yarn {
            let drawn = yarn::Drawn {
                of: self.yarns + 2,
                stitches: standing.stitches.clone(),
                version: standing.version,
                only: None,
                origin: self.on_screen(Vec2::ZERO) - self.view.min,
                scale: self.scale(),
                size: self.view.size(),
                light: self.strand.toward,
            };
            painter.add(drawn.shape(self.view));
        }
        let laid = Laid {
            body: (!yarn).then_some(shown),
            needles: shown == ClothView::Lines,
        };
        self.lay(painter, &standing.threads, None, None, laid, None);
    }

    /// Where the needle goes without sewing, from one piece of thread
    /// to the next: a dashed line each.
    fn jumps(&self, painter: &Painter, document: &Document) {
        let stroke = Stroke::new(JUMP_WIDE, JUMP);
        let near = self.view.expand(JUMP_WIDE);
        for [from, to] in &document.jumps {
            let ends = [self.placed(from, None), self.placed(to, None)];
            if near.intersects(Rect::from_two_pos(ends[0], ends[1])) {
                painter.extend(Shape::dashed_line(&ends, stroke, JUMP_DASH.0, JUMP_DASH.1));
            }
        }
    }

    /// Each object's number in the sewing order, over the middle of
    /// what it sews. Those that would lie over one another (shapes one
    /// inside another have the same middle) stand side by side, the
    /// earlier sewn at the left.
    /// Where on the screen all the design sews is: the embroidery's
    /// own size, whatever the hoop. None, with nothing sewn.
    pub(crate) fn sewn_area(&self, document: &Document) -> Option<Rect> {
        let sewn = document.stats.bounds;
        let corner = |at: geom::Point| self.on_screen(vec2(at.x as f32, at.y as f32));
        (document.stats.stitches > 0).then(|| Rect::from_min_max(corner(sewn.min), corner(sewn.max)))
    }

    /// Where on the screen an agent is at work: round the part of the
    /// design it's just changed, a little out from it; or the hoop.
    pub(crate) fn agent_area(&self, at_work: AtWork, hoop: Vec2) -> Rect {
        let corner = |at: geom::Point| self.on_screen(vec2(at.x as f32, at.y as f32));
        match at_work.area {
            Some(area) => Rect::from_min_max(corner(area.min), corner(area.max)).expand(AGENT_OUT),
            None => Rect::from_min_max(self.on_screen(-hoop / 2.0), self.on_screen(hoop / 2.0)),
        }
    }

    /// An agent at work on the design: round what it's just changed, a
    /// dashed line whose dashes go round it; over that, a wash and a
    /// slanted band of light that passes across it, again and again;
    /// and hung under its lower left corner, a tag with Broidy's
    /// capybara that says what the agent is doing. It moves for as long
    /// as it's shown.
    fn agent(&self, ui: &Ui, painter: &Painter, at_work: AtWork, hoop: Vec2) {
        let area = self.agent_area(at_work, hoop);
        if !self.view.intersects(area) {
            return;
        }
        let time = ui.input(|input| input.time);
        ui.ctx().request_repaint();
        let within = painter.with_clip_rect(area.intersect(self.view));
        within.rect_filled(area, 0.0, faded(AGENT, 0.05));
        // The band: as wide as a third of what it crosses (no narrower
        // than 48), leaning as far as half the height, from out of
        // sight at the left to out of sight at the right.
        let wide = (area.width() / 3.0).max(48.0);
        let lean = area.height() / 2.0;
        let passed = ((time / AGENT_PASS).fract()) as f32;
        let from = area.left() - wide + passed * (area.width() + wide + lean);
        let light = faded(AGENT, 0.22);
        let mut band = Mesh::default();
        for (across, ink) in [(0.0, Color32::TRANSPARENT), (0.5, light), (1.0, Color32::TRANSPARENT)] {
            let x = from + across * wide;
            for (x, y) in [(x, area.top()), (x - lean, area.bottom())] {
                band.vertices.push(Vertex {
                    pos: pos2(x, y),
                    uv: WHITE_UV,
                    color: ink,
                });
            }
        }
        band.indices.extend([0, 1, 2, 2, 1, 3, 2, 3, 4, 4, 3, 5]);
        within.add(Shape::mesh(band));
        // The line, its dashes going round.
        let round = [
            area.left_top(),
            area.right_top(),
            area.right_bottom(),
            area.left_bottom(),
            area.left_top(),
        ];
        let gone = -((time * AGENT_MARCH) % f64::from(AREA_DASH.0 + AREA_DASH.1)) as f32;
        painter.extend(Shape::dashed_line_with_offset(
            &round,
            Stroke::new(1.5, AGENT),
            &[AREA_DASH.0],
            &[AREA_DASH.1],
            gone,
        ));
        // The tag: Broidy's capybara, and what the agent is doing.
        let doing = painter.layout_no_wrap(at_work.doing.to_string(), theme::font(11.0, MEDIUM), Color32::WHITE);
        let tag = vec2(
            6.0 + AGENT_SIGN.x + 5.0 + doing.size().x + 7.0,
            doing.size().y.max(AGENT_SIGN.y) + 5.0,
        );
        let under = area.bottom() + tag.y <= self.view.bottom();
        let top = if under { area.bottom() } else { area.bottom() - tag.y };
        let tag = Rect::from_min_size(pos2(area.left() - 0.75, top), tag);
        let corners = match under {
            true => CornerRadius {
                nw: 0,
                ne: 0,
                sw: 3,
                se: 3,
            },
            false => CornerRadius {
                nw: 0,
                ne: 3,
                sw: 0,
                se: 0,
            },
        };
        painter.rect_filled(tag, corners, AGENT);
        let sign = Rect::from_min_size(pos2(tag.left() + 6.0, tag.center().y - AGENT_SIGN.y / 2.0), AGENT_SIGN);
        crate::icons::paint(painter, crate::icons::Icon::Capybara, sign, Color32::WHITE);
        painter.galley(
            pos2(sign.right() + 5.0, tag.center().y - doing.size().y / 2.0),
            doing,
            Color32::WHITE,
        );
    }

    /// The embroidery's area: a dashed line round all the design sews,
    /// and on it, over its top left corner, a tag that says its size
    /// (inside the corner, where there's no room over it).
    fn area(&self, painter: &Painter, document: &Document, unit: Unit) {
        let Some(area) = self.sewn_area(document).filter(|area| self.view.intersects(*area)) else {
            return;
        };
        let round = [
            area.left_top(),
            area.right_top(),
            area.right_bottom(),
            area.left_bottom(),
            area.left_top(),
        ];
        painter.extend(Shape::dashed_line(
            &round,
            Stroke::new(1.5, AREA),
            AREA_DASH.0,
            AREA_DASH.1,
        ));
        let sewn = document.stats.bounds;
        let size = words().size(sewn.width(), sewn.height(), unit);
        let size = painter.layout_no_wrap(size, theme::font(11.0, MEDIUM), Color32::WHITE);
        let tag = size.size() + vec2(12.0, 5.0);
        // (Its side is the line's own, which is half out of the area.)
        let left = area.left() - 0.75;
        let over = area.top() - tag.y >= self.view.top();
        let top = if over { area.top() - tag.y } else { area.top() };
        let tag = Rect::from_min_size(pos2(left, top), tag);
        let corners = match over {
            true => CornerRadius {
                nw: 3,
                ne: 3,
                sw: 0,
                se: 0,
            },
            false => CornerRadius {
                nw: 0,
                ne: 0,
                sw: 0,
                se: 3,
            },
        };
        painter.rect_filled(tag, corners, AREA);
        painter.galley(tag.center() - size.size() / 2.0, size, Color32::WHITE);
    }

    fn order(&self, painter: &Painter, document: &Document) {
        let mut stood: Vec<Rect> = Vec::new();
        for (number, at) in document.numbered() {
            let figures = painter.layout_no_wrap(number.to_string(), theme::font(11.5, BOLD), ORDER_INK);
            let size = vec2((figures.size().x + 10.0).max(ORDER_TALL), ORDER_TALL);
            let mut pill = Rect::from_center_size(self.placed(at, None), size);
            // (Each move is to the right, past one that's there: it
            // ends.)
            while let Some(over) = stood.iter().find(|other| other.expand(ORDER_APART).intersects(pill)) {
                pill = pill.translate(vec2(over.right() + ORDER_APART + 0.5 - pill.left(), 0.0));
            }
            stood.push(pill);
            if !self.view.intersects(pill) {
                continue;
            }
            let corners = CornerRadius::same((ORDER_TALL / 2.0) as u8);
            painter.rect(
                pill,
                corners,
                ORDER_FILL,
                Stroke::new(1.5, ORDER_INK),
                StrokeKind::Outside,
            );
            painter.galley(pill.center() - figures.size() / 2.0, figures, ORDER_INK);
        }
    }

    /// The ways the needle has gone without sewing, once `sewn` of the
    /// design's needle points are sewn: a dashed line each, from where
    /// the thread was to where it's sewn next.
    fn jumped(&self, painter: &Painter, document: &Document, sewn: usize) {
        let stroke = Stroke::new(JUMP_WIDE, JUMP);
        let near = self.view.expand(JUMP_WIDE);
        let place = |p: geom::Point| self.placed(&[p.x as f32, p.y as f32], None);
        for event in &document.events {
            let past = event.at < sewn || (event.at == sewn && sewn > 0);
            if !past || event.from == event.to {
                continue;
            }
            let ends = [place(event.from), place(event.to)];
            if near.intersects(Rect::from_two_pos(ends[0], ends[1])) {
                painter.extend(Shape::dashed_line(&ends, stroke, JUMP_DASH.0, JUMP_DASH.1));
            }
        }
    }

    /// Where the player's needle is, once `sewn` of the design's needle
    /// points are sewn: a ring round the last of them, and a cross
    /// through it. Nowhere, before the first.
    fn needle(&self, painter: &Painter, document: &Document, sewn: usize) {
        let Some(at) = document.plan.needle(sewn) else {
            return;
        };
        let at = self.placed(&[at.x as f32, at.y as f32], None);
        let stroke = Stroke::new(PLAYED_WIDE, PLAYED);
        painter.circle_stroke(at, PLAYED_RING, stroke);
        for way in [vec2(1.0, 0.0), vec2(0.0, 1.0)] {
            for side in [-1.0, 1.0] {
                let arm = [at + way * side * PLAYED_ARMS.0, at + way * side * PLAYED_ARMS.1];
                painter.line_segment(arm, stroke);
            }
        }
    }

    /// Thread, as `laid` has it: each stitch as it lies, or a thin line
    /// through the needle points, and a dot at each of them or none.
    /// That of the objects in `moved` lies where their move, turn or
    /// resizing takes it, and that of the one `hidden` isn't shown.
    /// With `sewn` said, only what there is of it once so many of the
    /// design's needle points are sewn.
    fn lay(
        &self,
        painter: &Painter,
        threads: &[Thread],
        moved: Option<(&[ObjectId], Transform)>,
        hidden: Option<ObjectId>,
        laid: Laid,
        sewn: Option<usize>,
    ) {
        let scale = self.scale();
        // The needle points, once they can be told apart.
        let needles = laid.needles && scale >= NEEDLES_FROM;
        if laid.body.is_none() && !needles {
            return;
        }
        let width = (self.strand.thick * scale).max(0.75);
        // (Where the light catches it: toward the light, as far as it's
        // round there.)
        let lit_by = self.strand.toward * width * SHINE_OFF;
        // (As wide as on thread as the engine has it, however thick it's
        // drawn: wider, it'd cover the rows of a fill it overlaps.)
        let shine_wide = 0.3 * width.min((THREAD * scale).max(0.75));
        let mut shapes = Vec::new();
        for thread in threads {
            if thread.object.is_some() && thread.object == hidden {
                continue;
            }
            let by = moved
                .filter(|(ids, _)| thread.object.is_some_and(|object| ids.contains(&object)))
                .map(|(_, by)| by);
            if by.is_none() && !self.in_view(thread.bounds) {
                continue;
            }
            let so_far = sewn.map_or(thread.points.len(), |sewn| thread.sewn(sewn));
            if so_far < 2 {
                continue;
            }
            let points: Vec<Pos2> = (thread.points[..so_far].iter()).map(|p| self.placed(p, by)).collect();
            let dots: Vec<Pos2> = if needles {
                let near = self.view.expand(NEEDLE);
                points.iter().copied().filter(|p| near.contains(*p)).collect()
            } else {
                Vec::new()
            };
            match laid.body {
                Some(ClothView::Lines) => {
                    lines(points, Stroke::new(THIN, color(thread.color)), &mut shapes);
                }
                // With room for it, the light along the thread, on its
                // side toward the light.
                Some(_) if width >= 1.6 => {
                    let lit: Vec<Pos2> = points.iter().map(|p| *p + lit_by).collect();
                    lines(points, Stroke::new(width, color(thread.color)), &mut shapes);
                    lines(lit, Stroke::new(shine_wide, shine(thread.color)), &mut shapes);
                }
                Some(_) => lines(points, Stroke::new(width, color(thread.color)), &mut shapes),
                None => {}
            }
            let ink = shade(thread.color);
            shapes.extend(dots.into_iter().map(|at| Shape::circle_filled(at, NEEDLE, ink)));
        }
        painter.extend(shapes);
    }

    /// The rulers, in millimetres from the hoop's middle.
    fn rulers(&self, painter: &Painter, whole: Rect, colors: &Palette, unit: Unit) {
        // How many millimetres one of the unit is, and how many points.
        let one = unit.mm() as f32;
        let scale = self.scale() * one;
        let top = Rect::from_min_max(whole.min, pos2(whole.right(), whole.top() + RULER));
        let left = Rect::from_min_max(whole.min, pos2(whole.left() + RULER, whole.bottom()));
        painter.rect_filled(top, 0.0, colors.ruler);
        painter.rect_filled(left, 0.0, colors.ruler);
        let edge = Stroke::new(1.0, colors.divider);
        let tick = Stroke::new(1.0, faded(colors.text_secondary, 0.7));
        let (step, parts) = ruler_step(scale, unit);
        // Between two ticks, in the unit and on the cloth.
        let small = step / parts as f32;
        let apart = small * one;
        let number = |n: f32| if n == 0.0 { colors.accent } else { colors.text_secondary };
        let figure = |n: f32| words().figure(f64::from(n), 3);
        let figures = theme::font(9.0, MEDIUM);

        // Along the top.
        let first = (self.on_cloth(self.view.min).x / apart).floor() as i32;
        let last = (self.on_cloth(self.view.max).x / apart).ceil() as i32;
        let clipped = painter.with_clip_rect(Rect::from_min_max(pos2(self.view.left(), top.top()), top.max));
        for i in first..=last {
            let x = (self.on_screen(vec2(i as f32 * apart, 0.0)).x).round() + 0.5;
            let whole_step = i.rem_euclid(parts as i32) == 0;
            let long = if whole_step {
                RULER
            } else if parts % 2 == 0 && i.rem_euclid(parts as i32 / 2) == 0 {
                8.0
            } else {
                5.0
            };
            clipped.vline(x, (top.bottom() - long)..=top.bottom(), tick);
            if whole_step {
                let value = (i / parts as i32) as f32 * step;
                clipped.text(
                    pos2(x + 3.0, top.top() + 2.0),
                    egui::Align2::LEFT_TOP,
                    figure(value),
                    figures.clone(),
                    number(value),
                );
            }
        }

        // Down the left, its numbers reading upward.
        let first = (self.on_cloth(self.view.min).y / apart).floor() as i32;
        let last = (self.on_cloth(self.view.max).y / apart).ceil() as i32;
        let clipped = painter.with_clip_rect(Rect::from_min_max(pos2(left.left(), self.view.top()), left.max));
        for i in first..=last {
            let y = (self.on_screen(vec2(0.0, i as f32 * apart)).y).round() + 0.5;
            let whole_step = i.rem_euclid(parts as i32) == 0;
            let long = if whole_step {
                RULER
            } else if parts % 2 == 0 && i.rem_euclid(parts as i32 / 2) == 0 {
                8.0
            } else {
                5.0
            };
            clipped.hline((left.right() - long)..=left.right(), y, tick);
            if whole_step {
                let value = (i / parts as i32) as f32 * step;
                let galley = clipped.layout_no_wrap(figure(value), figures.clone(), number(value));
                let text = egui::epaint::TextShape::new(pos2(left.left() + 2.0, y - 3.0), galley, number(value))
                    .with_angle(-std::f32::consts::FRAC_PI_2);
                clipped.add(text);
            }
        }

        // The corner where they meet, and the line each ends in.
        let corner = Rect::from_min_size(whole.min, Vec2::splat(RULER));
        painter.rect_filled(corner, 0.0, colors.ruler);
        painter.hline(whole.x_range(), top.bottom() - 0.5, edge);
        painter.vline(left.right() - 0.5, whole.y_range(), edge);
    }
}

/// A thread's line on the screen, among the `shapes` to draw: one line,
/// but ended and begun again wherever it turns straight back along
/// itself. (A line's corner is drawn out along the way halfway between
/// its two sides, and of a turn straight back there's no such way: the
/// two cancel to what's left of their rounding, and by which way that
/// points the corner is at the turn or thrown many times the thread's
/// width out along the stitch, a line across the cloth no stitch sews.
/// Ended there, the thread is as wide at the turn as anywhere.)
fn lines(points: Vec<Pos2>, stroke: Stroke, shapes: &mut Vec<Shape>) {
    let (mut from, mut before) = (0, 0);
    for at in 1..points.len().saturating_sub(1) {
        // (Two places on one another are no turn: it's told by the last
        // place that was somewhere else.)
        if points[at] != points[at - 1] {
            before = at - 1;
        }
        let (came, goes) = (points[at] - points[before], points[at + 1] - points[at]);
        let across = came.x * goes.y - came.y * goes.x;
        if came.dot(goes) < 0.0 && across.abs() <= TURNS_BACK * came.length() * goes.length() {
            shapes.push(Shape::line(points[from..=at].to_vec(), stroke));
            (from, before) = (at, at);
        }
    }
    if from == 0 {
        shapes.push(Shape::line(points, stroke));
    } else {
        shapes.push(Shape::line(points[from..].to_vec(), stroke));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far from a thread the furthest of what's drawn of it lies:
    /// the corners of the triangles its `lines` are made into, each
    /// against the nearest of the thread's own places on the screen.
    fn furthest_drawn(thread: &[Pos2], stroke: Stroke) -> f32 {
        use eframe::egui::epaint::tessellator::Path;
        let mut shapes = Vec::new();
        lines(thread.to_vec(), stroke, &mut shapes);
        let mut furthest = 0.0_f32;
        for shape in shapes {
            let Shape::Path(line) = shape else {
                panic!("a thread is drawn as lines");
            };
            let mut path = Path::default();
            path.add_open_points(&line.points);
            let mut mesh = Mesh::default();
            path.stroke_open(1.0, &line.stroke, &mut mesh);
            for corner in &mesh.vertices {
                let off = (thread.iter().map(|p| p.distance(corner.pos))).fold(f32::MAX, f32::min);
                furthest = furthest.max(off);
            }
        }
        furthest
    }

    #[test]
    fn thread_that_turns_straight_back_is_drawn_no_further_than_it_goes() {
        // A stitch of 3 mm, one of 0.86 mm straight back along it and
        // on from there to the side, as a piece of a divided satin
        // begins on the last stitch of the piece it ends against: at
        // every slant, every zoom and a score of places on the screen,
        // which is what decides how the three places round.
        let (mut tried, mut thrown, mut worst) = (0, 0, 0.0_f32);
        for slant in 0..90 {
            let along = Vec2::angled((slant as f32 * 2.0 + 0.7).to_radians());
            for zoom in STOPS {
                for place in 0..20 {
                    let canvas = Canvas {
                        middle: vec2(place as f32 * 0.37, place as f32 * -0.21),
                        ..canvas(zoom)
                    };
                    let wide = (THREAD * canvas.scale()).max(0.75);
                    let thread = [
                        canvas.on_screen(along * -1.0 + along.rot90() * 2.0),
                        canvas.on_screen(Vec2::ZERO),
                        canvas.on_screen(along * 3.0),
                        canvas.on_screen(along * 2.14),
                        canvas.on_screen(along * 2.14 + along.rot90() * 3.0),
                    ];
                    let furthest = furthest_drawn(&thread, Stroke::new(wide, Color32::BLACK));
                    tried += 1;
                    // (Half its width to its side and the soft edge, and
                    // as much again for the corner of a turn.)
                    if furthest > wide + 1.0 {
                        thrown += 1;
                        worst = worst.max(furthest / canvas.scale());
                    }
                }
            }
        }
        assert_eq!(
            thrown, 0,
            "of {tried} turns straight back, {thrown} are drawn further from the thread than it's wide, the worst {worst:.1} mm from it"
        );
    }

    #[test]
    fn thread_that_doesnt_turn_straight_back_is_one_line_as_it_lies() {
        // A satin's stitches, to and fro across 7 mm and 0.4 mm apart,
        // and a line of running stitches: each one line, its places as
        // they were given.
        let canvas = canvas(2.0);
        let satin: Vec<Pos2> = (0..40)
            .map(|i| canvas.on_screen(vec2(i as f32 * 0.4, if i % 2 == 0 { 0.0 } else { 7.0 })))
            .collect();
        let run: Vec<Pos2> = (0..40).map(|i| canvas.on_screen(vec2(i as f32 * 2.5, 1.0))).collect();
        for thread in [satin, run] {
            let mut shapes = Vec::new();
            lines(thread.clone(), Stroke::new(3.0, Color32::BLACK), &mut shapes);
            let [Shape::Path(line)] = &shapes[..] else {
                panic!("{} lines", shapes.len());
            };
            assert_eq!(line.points, thread);
        }
    }

    fn canvas(zoom: f32) -> Canvas {
        Canvas {
            zoom,
            middle: Vec2::ZERO,
            fit: false,
            view: Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0)),
            ..Canvas::default()
        }
    }

    #[test]
    fn the_thread_is_as_wide_as_the_engine_says_it_lies() {
        // The one width of a thread, the engine's, which the picture an
        // agent is shown draws its thread at too.
        assert_eq!(THREAD, broidy_engine::plan::THREAD_WIDTH as f32);
        assert_eq!(THREAD, 0.4);
    }

    #[test]
    fn the_buttons_step_through_the_stops() {
        let mut canvas = canvas(1.0);
        canvas.zoom_in();
        assert_eq!(canvas.percent(), 125);
        canvas.zoom_out();
        canvas.zoom_out();
        assert_eq!(canvas.percent(), 75);
        // From between two stops, to the nearest one that way.
        let mut between = self::canvas(1.1);
        between.zoom_in();
        assert_eq!(between.percent(), 125);
        let mut between = self::canvas(1.1);
        between.zoom_out();
        assert_eq!(between.percent(), 100);
    }

    #[test]
    fn a_percentage_typed_is_read_with_or_without_its_sign() {
        assert_eq!(percent_typed("300"), Some(300.0));
        assert_eq!(percent_typed(" 62,5 % "), Some(62.5));
        assert_eq!(percent_typed("147%"), Some(147.0));
        for typed in ["", "%", "big", "-50", "0", "inf", "1e99"] {
            assert_eq!(percent_typed(typed), None, "{typed}");
        }
    }

    #[test]
    fn the_zoom_goes_to_a_percentage_and_no_further_than_its_ends() {
        let mut canvas = canvas(1.0);
        canvas.zoom_to(300.0);
        assert_eq!(canvas.percent(), 300);
        canvas.zoom_to(1.0);
        assert_eq!(canvas.zoom, STOPS[0]);
        canvas.zoom_to(90000.0);
        assert_eq!(canvas.zoom, STOPS[STOPS.len() - 1]);
        // Each size offered is one it goes to.
        for size in SIZES {
            canvas.zoom_to(size as f32);
            assert_eq!(canvas.percent(), size);
        }
    }

    #[test]
    fn the_zoom_stops_at_its_ends() {
        let mut canvas = canvas(15.0);
        canvas.zoom_in();
        assert_eq!(canvas.percent(), 2400);
        canvas.zoom_in();
        canvas.zoom_in();
        assert_eq!(canvas.percent(), 3200);
        let mut canvas = self::canvas(0.2);
        canvas.zoom_out();
        assert_eq!(canvas.percent(), 20);
    }

    #[test]
    fn zooming_keeps_the_cloth_under_the_pointer_where_it_is() {
        let mut canvas = canvas(1.0);
        let pointer = pos2(650.0, 120.0);
        let held = canvas.on_cloth(pointer);
        canvas.zoom_about(pointer, 3.0);
        let now = canvas.on_cloth(pointer);
        assert!((held - now).length() < 1e-3, "{held:?} {now:?}");
        assert!((canvas.on_screen(held) - pointer).length() < 1e-2);
    }

    #[test]
    fn a_rulers_numbers_keep_apart_as_the_zoom_changes() {
        for unit in Unit::ALL {
            let steps = ruler_steps(unit);
            for zoom in STOPS {
                // How many points one of the unit is.
                let scale = zoom * REAL_SIZE * unit.mm() as f32;
                let (step, parts) = ruler_step(scale, unit);
                assert!(step * scale >= 48.0, "{unit:?} {zoom}");
                assert!(step / parts as f32 * scale >= 4.0 || parts == 1, "{unit:?} {zoom}");
                // And no further than they need be: the step before is too near.
                let before = steps.iter().rev().find(|(other, _)| *other < step);
                assert!(before.is_none_or(|(other, _)| other * scale < 48.0), "{unit:?} {zoom}");
                // At neither end of the zoom is the last step what's left.
                assert!(step * scale < 400.0, "{unit:?} {zoom}: {step}");
            }
        }
        assert_eq!(ruler_step(REAL_SIZE, Unit::Millimeters), (20.0, 4));
    }

    #[test]
    fn a_ruler_counts_in_the_unit_chosen() {
        // At the real size, a number each 20 mm, 2 cm, half an inch, 50 pt and 50 px.
        let at_real_size: Vec<(f32, u32)> = (Unit::ALL.iter())
            .map(|unit| ruler_step(REAL_SIZE * unit.mm() as f32, *unit))
            .collect();
        assert_eq!(at_real_size, [(20.0, 4), (2.0, 4), (0.5, 4), (50.0, 5), (50.0, 5)]);
        // The centimetre's marks are the millimetre's.
        for zoom in STOPS {
            let (mm, parts) = ruler_step(zoom * REAL_SIZE, Unit::Millimeters);
            let (cm, same) = ruler_step(zoom * REAL_SIZE * 10.0, Unit::Centimeters);
            assert!((mm - cm * 10.0).abs() < 1e-4 && parts == same, "{zoom}");
        }
    }

    #[test]
    fn the_grid_is_light_on_a_dark_cloth_and_dark_on_a_light_one() {
        assert_eq!(grid_color(None), (Color32::BLACK, 0.07));
        assert_eq!(grid_color(Some(Color::rgb(0x1C, 0x1C, 0x1F))).0, Color32::WHITE);
        let (ink, share) = grid_color(Some(Color::rgb(0xD1, 0xE6, 0xF7)));
        assert_eq!(ink, Color32::BLACK);
        assert!((0.08..=0.30).contains(&share));
    }

    #[test]
    fn a_grid_line_near_a_corner_starts_where_the_corner_lets_it() {
        assert_eq!(rounded_inset(10.0, 6.0), 0.0);
        assert_eq!(rounded_inset(6.0, 6.0), 0.0);
        assert!((rounded_inset(0.0, 6.0) - 6.0).abs() < 1e-4);
        let part = rounded_inset(3.0, 6.0);
        assert!(part > 0.0 && part < 6.0);
    }
}
