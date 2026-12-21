//! The tools, in a bar down the left of the work area: one in hand at a
//! time, some sharing a place in the bar with others behind them.

use crate::agents;
use crate::extensions::Shortcut;
use crate::icons::{self, Icon};
use crate::settings::Settings;
use crate::shape_picker::{self, ShapePicker};
use crate::shapes::ShapeItem;
use crate::smart_picker::{GENERATORS, SmartPicker};
use crate::theme::{self, MEDIUM};
use crate::thread_picker::{Chosen, ThreadPicker};
use crate::threads::Thread;
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::Point;
use broidy_engine::model::{
    Brush, BrushStyle, Color, Eraser, Eye, EyePreset, EyeStyle, FillStitch, Flower, FlowerPreset, FlowerStyle,
    Paintbrush, RunStitch, SatinPattern, SatinStitch, SatinStyle,
};
use eframe::egui::{self, Color32, CornerRadius, Key, Modifiers, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};

/// A tool to work on the cloth with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    Select,
    /// The arrow with the points of the one object picked showing, to
    /// reshape it by, in place of the frame that resizes it.
    Nodes,
    /// Drags the cloth about, and does nothing to the design.
    Hand,
    Run,
    Line,
    /// Draw a shape out, from where they're pressed to where they're
    /// let go: a rectangle and an ellipse from corner to corner of the
    /// box they fill, a polygon and a star from their middle to a
    /// corner. Each comes in as a fill.
    Rectangle,
    Ellipse,
    Polygon,
    Star,
    Border,
    Satin,
    SatinColumn,
    Fill,
    BlobBrush,
    /// Draws a stroke by hand in the style of a brush: a satin that
    /// swells and thins, bristles, grass, figures along it.
    Brush,
    Pen,
    Curvature,
    Eraser,
    Scissors,
    Shapes,
    /// The Eye Generator: an eye drawn out, or clicked for, made of its
    /// parts as its style and size have them (the first of the smart
    /// objects).
    Eye,
    /// The Flower Generator: a flower drawn out, its head as large as
    /// the box, or clicked for, made of its petals, its center, and a
    /// stem and leaves where it has them.
    Flower,
    Type,
    /// Types words along something that was drawn: the line clicked.
    TypeOnPath,
    /// Says how far it is from one place on the cloth to another, and
    /// which way: nothing of the design is changed with it.
    Measure,
    /// Takes the thread that's clicked: what's picked is sewn in it,
    /// and so is what's drawn from then on.
    Eyedropper,
    /// Makes copies of what's picked: drawn out in a row, round a
    /// circle, or reflected.
    Repeat,
    /// Turns what's picked about a point of the cloth: a click puts the
    /// point, a drag takes what's picked round it.
    Rotate,
}

/// How the Repeat tool lays its copies out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RepeatWay {
    /// In a row, drawn out from what's picked.
    #[default]
    Line,
    /// Round a circle whose middle is where it's dragged to.
    Circle,
    /// Round a circle as Circle's, every other copy turned over.
    Kaleidoscope,
    /// Reflected, at a press of one of its bar's buttons.
    Mirror,
}

impl RepeatWay {
    pub const ALL: [RepeatWay; 4] = [
        RepeatWay::Line,
        RepeatWay::Circle,
        RepeatWay::Kaleidoscope,
        RepeatWay::Mirror,
    ];
}

/// The places in the bar, top to bottom, each with the tools that share
/// it: the first is the one it shows until another is taken. Shapes'
/// has the generators behind it too, as one, Smart Objects (since
/// 0.3.16; a place of their own under it until then).
pub const PLACES: [&[Tool]; 15] = [
    &[Tool::Select],
    &[Tool::Nodes],
    &[Tool::Hand],
    &[
        Tool::Run,
        Tool::Line,
        Tool::Rectangle,
        Tool::Ellipse,
        Tool::Polygon,
        Tool::Star,
        Tool::Border,
    ],
    &[Tool::Satin, Tool::SatinColumn],
    &[Tool::Fill, Tool::BlobBrush],
    &[Tool::Brush],
    &[Tool::Pen, Tool::Curvature],
    &[Tool::Eraser, Tool::Scissors],
    &[Tool::Shapes, Tool::Eye, Tool::Flower],
    &[Tool::Repeat],
    &[Tool::Rotate],
    &[Tool::Type, Tool::TypeOnPath],
    &[Tool::Measure],
    &[Tool::Eyedropper],
];

/// The thread a new stroke is sewn in until another is chosen: navy.
pub const FIRST_THREAD: Color = Color::rgb(0x1D, 0x2F, 0x5F);

/// Something asked for in the bar, for the design that's showing.
#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    /// A shape, to add in the middle of the hoop.
    Shape(ShapeItem),
    /// The gallery of every shape there is, to choose one from.
    MoreShapes,
    /// A thread, for what's drawn from now on and for what's picked.
    Thread(Thread),
    /// A color of one's own, to be asked for and then sewn with.
    NewColor,
    /// A color table, to be asked for as a file and added to the charts
    /// of threads.
    ColorTable,
    /// The folder the color tables are kept in, to be shown.
    ColorTables,
    /// The MCP server's window, to be brought up.
    Agents,
    /// The Agent panel, to be shown or closed.
    Assistant,
    /// An extension, by what it goes by, to be run on the design
    /// that's showing: its button in the bar was pressed.
    Extension(String),
}

/// An extension's button in the bar, as a tool's is that isn't in hand:
/// its picture, with its name (and what it does) to hover for. Where it
/// can't be run now, it's shown at 35% and does nothing.
fn extension_button(ui: &mut Ui, extension: &Shortcut, enabled: bool) -> egui::Response {
    let colors = theme::palette(ui.ctx());
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(BUTTON), sense);
    let name = extension.name.clone();
    response.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, enabled, &name));
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(8);
        let ground = if !enabled {
            Color32::TRANSPARENT
        } else if response.is_pointer_button_down_on() {
            colors.pressed_fill()
        } else if response.hovered() || response.has_focus() {
            colors.quiet_fill()
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, corners, ground);
        if response.has_focus() {
            let ring = Stroke::new(2.0, colors.accent);
            ui.painter().rect_stroke(rect, corners, ring, egui::StrokeKind::Outside);
        }
        let ink = if enabled {
            colors.icon()
        } else {
            theme::faded(colors.icon(), 0.35)
        };
        let room = Rect::from_center_size(rect.center(), Vec2::splat(18.0));
        icons::paint_picture(ui.painter(), extension.picture(), room, ink);
    }
    response.on_hover_text(&extension.about)
}

/// How the AI features are, for their buttons at the bar's end: the
/// MCP server, whether the Agent panel is showing, whether an agent is
/// at work, and whether it's answered out of sight.
pub struct Ai<'a> {
    pub server: &'a agents::State,
    pub panel_shown: bool,
    pub working: bool,
    pub unread: bool,
}

/// How wide the bar is, and a tool's button in it.
pub const WIDE: f32 = 44.0;
const BUTTON: f32 = 32.0;
/// How wide it is with its tools in two columns, 2 apart.
pub const WIDE_IN_TWO: f32 = WIDE + BUTTON + 2.0;
/// How long a tool is held before the ones behind it are offered, seconds.
const HELD: f64 = 0.4;

impl Tool {
    pub fn icon(self) -> Icon {
        match self {
            Tool::Select => Icon::Select,
            Tool::Nodes => Icon::Nodes,
            Tool::Hand => Icon::Hand,
            Tool::Run => Icon::Run,
            Tool::Line => Icon::Line,
            Tool::Rectangle => Icon::Rectangle,
            Tool::Ellipse => Icon::Ellipse,
            Tool::Polygon => Icon::Polygon,
            Tool::Star => Icon::Star,
            Tool::Border => Icon::Border,
            Tool::Satin => Icon::Satin,
            Tool::SatinColumn => Icon::SatinColumn,
            Tool::Fill => Icon::Fill,
            Tool::BlobBrush => Icon::BlobBrush,
            Tool::Brush => Icon::Brush,
            Tool::Pen => Icon::Pen,
            Tool::Curvature => Icon::Curvature,
            Tool::Eraser => Icon::Eraser,
            Tool::Scissors => Icon::Scissors,
            Tool::Shapes => Icon::Shapes,
            Tool::Eye => Icon::EyeGenerator,
            Tool::Flower => Icon::FlowerGenerator,
            Tool::Type => Icon::Type,
            Tool::TypeOnPath => Icon::TypeOnPath,
            Tool::Measure => Icon::Measure,
            Tool::Eyedropper => Icon::Eyedropper,
            Tool::Repeat => Icon::Repeat,
            Tool::Rotate => Icon::Rotate,
        }
    }

    /// What it's called, in the language the app speaks.
    pub fn name(self) -> &'static str {
        self.name_in(words())
    }

    /// What it's called in these words.
    pub fn name_in(self, said: &crate::words::Words) -> &'static str {
        match self {
            Tool::Select => said.select,
            Tool::Nodes => said.nodes,
            Tool::Hand => said.hand,
            Tool::Run => said.run,
            Tool::Line => said.line,
            Tool::Rectangle => said.rectangle,
            Tool::Ellipse => said.ellipse,
            Tool::Polygon => said.polygon,
            Tool::Star => said.star,
            Tool::Border => said.border,
            Tool::Satin => said.satin,
            Tool::SatinColumn => said.satin_column,
            Tool::Fill => said.fill,
            Tool::BlobBrush => said.blob_brush,
            Tool::Brush => said.brush,
            Tool::Pen => said.pen,
            Tool::Curvature => said.curvature,
            Tool::Eraser => said.eraser,
            Tool::Scissors => said.scissors,
            Tool::Shapes => said.shapes,
            Tool::Eye => said.eye.tool,
            Tool::Flower => said.flower.tool,
            Tool::Type => said.type_tool,
            Tool::TypeOnPath => said.type_on_a_path,
            Tool::Measure => said.measure,
            Tool::Eyedropper => said.eyedropper,
            Tool::Repeat => said.repeat,
            Tool::Rotate => said.rotate,
        }
    }

    /// The key that takes it in hand: a letter of its own, with nothing
    /// held. The ones drawing programs have for the tool, where they
    /// have one (V, N, H, P, B, E, T, I); else a letter of its name (the
    /// first that's free), or of what it does (X cuts; a border is an
    /// outline; A adds a shape; the brush draws, every letter of its
    /// own name being another's; Repeat makes a wreath, every letter of
    /// its own being another's too; a rectangle is a quadrilateral, and
    /// an ellipse, a polygon and a star have what was left over: K, as
    /// a circle is said, J, and Z, as a star's outline goes; and what's
    /// turned gyrates, G being the one letter left, a tool's once that
    /// isn't in the bar any more). Every letter being a tool's, the Eye
    /// Generator has 1, the first of the digits, and the Flower
    /// Generator 2, as the smart objects that come after them are to
    /// have the others (⌘1 is the zoom's).
    pub fn key(self) -> Key {
        match self {
            Tool::Select => Key::V,
            Tool::Nodes => Key::N,
            Tool::Hand => Key::H,
            Tool::Run => Key::R,
            Tool::Line => Key::L,
            Tool::Rectangle => Key::Q,
            Tool::Ellipse => Key::K,
            Tool::Polygon => Key::J,
            Tool::Star => Key::Z,
            Tool::Border => Key::O,
            Tool::Satin => Key::S,
            Tool::SatinColumn => Key::C,
            Tool::Fill => Key::F,
            Tool::BlobBrush => Key::B,
            Tool::Brush => Key::D,
            Tool::Pen => Key::P,
            Tool::Curvature => Key::U,
            Tool::Eraser => Key::E,
            Tool::Scissors => Key::X,
            Tool::Shapes => Key::A,
            Tool::Eye => Key::Num1,
            Tool::Flower => Key::Num2,
            Tool::Type => Key::T,
            Tool::TypeOnPath => Key::Y,
            Tool::Measure => Key::M,
            Tool::Eyedropper => Key::I,
            Tool::Repeat => Key::W,
            Tool::Rotate => Key::G,
        }
    }

    /// Its name to hover for, with its key.
    pub fn hint(self) -> String {
        format!("{} ({})", self.name(), self.key().name())
    }

    /// Whether it picks what's on the cloth and moves it: the arrow,
    /// and Nodes, which is the arrow with the points of what's picked
    /// showing.
    pub fn picks(self) -> bool {
        matches!(self, Tool::Select | Tool::Nodes)
    }

    /// Whether it draws a shape out: a rectangle, an ellipse, a
    /// polygon, a star.
    pub fn shapes(self) -> bool {
        matches!(self, Tool::Rectangle | Tool::Ellipse | Tool::Polygon | Tool::Star)
    }

    /// Whether it places points one by one, a press at a time: the Pen,
    /// Curvature and Satin Column.
    pub fn places_points(self) -> bool {
        matches!(self, Tool::Pen | Tool::Curvature | Tool::SatinColumn)
    }

    /// The figure by the pen the pointer is, while it's in hand, that
    /// says which tool it is: Curvature's own, the curve through its
    /// points that its button has; and for Satin Column a column
    /// bending, its two sides with rungs across: a quarter of a ring,
    /// which bends the once, in the lines of its button's column, which
    /// bends one way and back and reads less well that small. None
    /// for the Pen, whose pen is its own figure, nor any tool that
    /// places no points.
    pub fn pen_figure(self) -> Option<Icon> {
        match self {
            Tool::Curvature => Some(Icon::Curvature),
            Tool::SatinColumn => Some(Icon::BendingColumn),
            _ => None,
        }
    }

    /// Whether words are typed onto the cloth with it: where they're
    /// clicked for, or along the line that's clicked.
    pub fn types(self) -> bool {
        matches!(self, Tool::Type | Tool::TypeOnPath)
    }

    /// Which place in the bar it has.
    pub fn place(self) -> usize {
        (PLACES.iter().position(|tools| tools.contains(&self))).expect("every tool has its place")
    }
}

/// What a press of the Pen, Curvature or Satin Column where the pointer
/// is would do, where it would do other than place a point: said by a
/// mark by the pen the pointer is, in the place of the tool's figure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PenMark {
    /// It closes the line: on its first point (the Pen's of two or more,
    /// Curvature's of three or more).
    Close,
    /// It ends the line where it is: on the Pen's point placed last.
    End,
    /// It takes the line picked up again, to go on from there: on an end
    /// of the open line picked alone, the Pen in hand and nothing being
    /// placed.
    GoOn,
    /// It makes the point a corner: on a smooth point of Curvature's or
    /// of a column's.
    Corner,
    /// It makes the point smooth again: on a corner of theirs.
    Smooth,
}

impl PenMark {
    /// What it's drawn as: a ring for the line closed, a tick for the
    /// line done, an arrow on from a bar for the line gone on with, a
    /// square corner and a rounded one for what the point's made.
    pub fn icon(self) -> Icon {
        match self {
            PenMark::Close => Icon::PenClose,
            PenMark::End => Icon::PenEnd,
            PenMark::GoOn => Icon::PenGoOn,
            PenMark::Corner => Icon::PenCorner,
            PenMark::Smooth => Icon::PenSmooth,
        }
    }
}

/// A satin ready to pick, in the satin tool's bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SatinPreset {
    pub width: f64,
    pub spacing: f64,
    pub style: SatinStyle,
}

/// The ones there are: three solid satins, narrow to wide, and a column
/// left open, as a zigzag. (A zigzag is sewn three times as far apart as
/// it's set: this one's peaks are about 2 mm apart.)
pub const SATINS: [SatinPreset; 4] = [
    SatinPreset {
        width: 2.0,
        spacing: 0.4,
        style: SatinStyle::Satin,
    },
    SatinPreset {
        width: 3.0,
        spacing: 0.4,
        style: SatinStyle::Satin,
    },
    SatinPreset {
        width: 5.0,
        spacing: 0.4,
        style: SatinStyle::Satin,
    },
    SatinPreset {
        width: 3.0,
        spacing: 0.65,
        style: SatinStyle::Zigzag,
    },
];

/// How the tools are set: what the bar under the cloth sets of the one
/// in hand. Lengths are millimetres whatever unit they're shown in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolSettings {
    /// Of a running stitch, and of a line.
    pub stitch_length: f64,
    pub satin_width: f64,
    /// Between a satin's stitches, along it.
    pub satin_spacing: f64,
    /// What a satin's stitches look like: one ready to pick sets it.
    pub satin_style: SatinStyle,
    /// The figure a satin's needle holes draw (a satin's alone, not a
    /// zigzag's), and whether it's turned to point back along it; how
    /// long each of its repeats is and how far in from the sides it's
    /// drawn, mm, none till they're set: as suits the satin.
    pub satin_pattern: Option<SatinPattern>,
    pub satin_flip: bool,
    pub satin_pattern_length: Option<f64>,
    pub satin_pattern_margin: Option<f64>,
    /// Which way a fill's rows run, degrees the way a clock's hands go
    /// from level, and how far apart they are.
    pub fill_angle: f64,
    pub fill_spacing: f64,
    /// How wide the eraser rubs out, and whether it's a square that
    /// stays upright on the cloth: not, a disc.
    pub eraser_size: f64,
    pub eraser_square: bool,
    /// How wide the blob brush paints, and how much of the hand's tremor
    /// it takes out, 0 to 100.
    pub brush_size: f64,
    pub brush_smoothness: f64,
    /// The paintbrush's style, and how wide it paints.
    pub paint_style: BrushStyle,
    pub paint_size: f64,
    /// How Repeat lays its copies out, and how far one is from the
    /// next, box to box, in a row or round a circle.
    pub repeat_way: RepeatWay,
    pub repeat_gap: f64,
    /// In a row: how much more each copy is turned than the one before
    /// it, in degrees, the way a clock's hands go.
    pub repeat_turn: f64,
    /// Round a circle: whether as many as go round it stand on it
    /// (not: `repeat_count` of them, what's picked counted), and
    /// whether each is turned as it goes round.
    pub repeat_fits: bool,
    pub repeat_count: usize,
    pub repeat_turned: bool,
    /// Reflected: how far what's picked is from its reflection.
    pub mirror_apart: f64,
    /// How far the Rotate tool's bar turns what's picked, or a copy of
    /// it, degrees the way a clock's hands go (the other way less than
    /// none), from −180 to 180: what's typed there, or how far the last
    /// drag of the tool turned what was picked.
    pub rotate_angle: f64,
    /// How many sides a polygon drawn next has, how many points a
    /// star, and how far in the notches between a star's points are,
    /// as a part of how far out its points are.
    pub polygon_sides: usize,
    pub star_points: usize,
    pub star_inner: f64,
    /// The style of eye the Eye Generator makes, and the preset, where
    /// one is chosen: the size a click makes one, and all it's set as.
    pub eye_style: EyeStyle,
    pub eye_preset: Option<EyePreset>,
    /// The style of flower the Flower Generator makes, and the preset,
    /// the same.
    pub flower_style: FlowerStyle,
    pub flower_preset: Option<FlowerPreset>,
}

/// How many sides a polygon can be drawn with, how many points a star,
/// and how far in a star's notches can be set, as a part of how far
/// out its points are.
pub const POLYGON_SIDES: (usize, usize) = (3, 20);
pub const STAR_POINTS: (usize, usize) = (3, 30);
pub const STAR_INNER: (f64, f64) = (0.1, 0.9);

/// How far apart Repeat's copies can be set, mm; how many can be asked
/// to stand on a circle; how much more each of a row can be turned
/// than the one before, in degrees; and how far a reflection can be
/// set from what it's of.
pub const REPEAT_GAPS: std::ops::RangeInclusive<f64> = 0.0..=30.0;
pub const REPEAT_COUNTS: std::ops::RangeInclusive<f64> = 2.0..=72.0;
pub const REPEAT_TURNS: std::ops::RangeInclusive<f64> = -180.0..=180.0;
pub const MIRROR_APARTS: std::ops::RangeInclusive<f64> = 0.0..=60.0;

impl Default for ToolSettings {
    fn default() -> Self {
        ToolSettings {
            stitch_length: 2.5,
            satin_width: 4.0,
            satin_spacing: 0.4,
            satin_style: SatinStyle::Satin,
            satin_pattern: None,
            satin_flip: false,
            satin_pattern_length: None,
            satin_pattern_margin: None,
            fill_angle: 0.0,
            fill_spacing: 0.25,
            eraser_size: 3.0,
            eraser_square: false,
            brush_size: 4.0,
            brush_smoothness: 40.0,
            paint_style: BrushStyle::default(),
            paint_size: 4.0,
            repeat_way: RepeatWay::default(),
            repeat_gap: 2.0,
            repeat_turn: 0.0,
            repeat_fits: true,
            repeat_count: 8,
            repeat_turned: true,
            mirror_apart: 4.0,
            rotate_angle: 45.0,
            polygon_sides: 6,
            star_points: 5,
            star_inner: 0.5,
            eye_style: EyeStyle::default(),
            eye_preset: None,
            flower_style: FlowerStyle::default(),
            flower_preset: None,
        }
    }
}

impl ToolSettings {
    /// The eye the Eye Generator makes, its middle `at`: of the preset
    /// chosen, or of the style as it comes; as large as `size`, where
    /// it's drawn out, or as the preset or the style is (12 × 10 mm, a
    /// closed eye 12 × 4.5).
    pub fn eye(&self, at: Point, size: Option<(f64, f64)>) -> Eye {
        let mut eye = match self.eye_preset {
            Some(preset) => preset.eye(at),
            None => Eye {
                at,
                ..Eye::of(self.eye_style)
            },
        };
        if let Some((width, height)) = size {
            (eye.width, eye.height) = (width, height);
        }
        eye.sound()
    }

    /// How large an eye a click makes, mm.
    pub fn eye_clicked(&self) -> (f64, f64) {
        self.eye_preset.map_or(self.eye_style.usual(), EyePreset::size)
    }

    /// The flower the Flower Generator makes, the middle of its head
    /// `at`: of the preset chosen, or of the style as it comes; its head
    /// as large as `size`, where it's drawn out, or as the preset or the
    /// style has it (a daisy's 18 mm across).
    pub fn flower(&self, at: Point, size: Option<(f64, f64)>) -> Flower {
        let mut flower = match self.flower_preset {
            Some(preset) => preset.flower(at),
            None => Flower {
                at,
                ..Flower::of(self.flower_style)
            },
        };
        if let Some((width, height)) = size {
            (flower.width, flower.height) = (width, height);
        }
        flower.sound()
    }

    /// How large a flower's head a click makes, mm.
    pub fn flower_clicked(&self) -> (f64, f64) {
        match self.flower_preset {
            Some(preset) => preset.size(),
            None => (self.flower_style.usual(), self.flower_style.usual()),
        }
    }

    /// How a line drawn next is sewn.
    pub fn run(&self) -> RunStitch {
        RunStitch {
            length: Some(self.stitch_length),
            ..RunStitch::default()
        }
    }

    /// How a satin drawn next is sewn.
    pub fn satin(&self) -> SatinStitch {
        let pattern = self.satin_pattern.filter(|_| self.satin_style == SatinStyle::Satin);
        SatinStitch {
            spacing: Some(self.satin_spacing),
            style: self.satin_style,
            pattern,
            pattern_flip: pattern.is_some() && self.satin_flip,
            pattern_length: pattern.and(self.satin_pattern_length),
            pattern_margin: pattern.and(self.satin_pattern_margin),
            ..SatinStitch::of_width(self.satin_width)
        }
    }

    /// How a fill drawn next is sewn.
    pub fn fill(&self) -> FillStitch {
        FillStitch {
            angle: self.fill_angle,
            spacing: Some(self.fill_spacing),
            ..FillStitch::default()
        }
    }

    /// The eraser as it's set, leaving nothing of a line shorter than `least`.
    pub fn eraser(&self, least: f64) -> Eraser {
        Eraser {
            size: self.eraser_size,
            square: self.eraser_square,
            least,
        }
    }

    /// The blob brush as it's set, where `per_mm` points of the screen
    /// are a millimetre.
    pub fn brush(&self, per_mm: f64) -> Brush {
        Brush::new(self.brush_size).steadying(self.brush_smoothness / 100.0, per_mm)
    }

    /// The paintbrush as it's set.
    pub fn paintbrush(&self) -> Paintbrush {
        Paintbrush::new(self.paint_style, self.paint_size)
    }

    /// The satin ready to pick the satin tool is set as, if it's set as
    /// one of them: none, once its width or spacing is set to another.
    pub fn satin_preset(&self) -> Option<usize> {
        SATINS.iter().position(|preset| {
            preset.style == self.satin_style
                && (preset.width - self.satin_width).abs() < 0.001
                && (preset.spacing - self.satin_spacing).abs() < 0.001
        })
    }

    /// Sets the satin tool as a satin ready to pick.
    pub fn use_satin(&mut self, preset: &SatinPreset) {
        self.satin_width = preset.width;
        self.satin_spacing = preset.spacing;
        self.satin_style = preset.style;
    }
}

/// The bar of tools: which is in hand, and which each place is showing.
pub struct Tools {
    in_hand: Tool,
    /// The tool each place shows: of those that share it, the one taken last.
    shown: [Tool; PLACES.len()],
    /// The place whose other tools are being offered.
    offered: Option<usize>,
    /// They came out as its button was held: let go, it's no press of
    /// it (Shapes' and Smart Objects' would open over them).
    held_out: bool,
    /// The bar is two columns wide, with every tool in it: none behind
    /// another.
    in_two: bool,
    /// The thread a new stroke is sewn in.
    thread: Thread,
    /// Where another is chosen, beside the thread's button.
    picker: ThreadPicker,
    /// Where a shape is chosen, beside the shapes' button.
    shape_picker: ShapePicker,
    /// Where a generator is chosen, beside Smart Objects' button.
    smart_picker: SmartPicker,
    /// How the tools are set.
    pub set: ToolSettings,
}

impl Default for Tools {
    fn default() -> Self {
        Tools {
            in_hand: Tool::Select,
            shown: PLACES.map(|tools| tools[0]),
            offered: None,
            held_out: false,
            in_two: false,
            thread: Thread::first(),
            picker: ThreadPicker::default(),
            shape_picker: ShapePicker::default(),
            smart_picker: SmartPicker::default(),
            set: ToolSettings::default(),
        }
    }
}

/// The tools as they stand, for a rehearsing copy of the app to have
/// them so (see [`crate::rehearsal`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Staged {
    pub(crate) in_hand: Tool,
    shown: [Tool; PLACES.len()],
    in_two: bool,
    thread: Thread,
    set: ToolSettings,
}

impl Tools {
    /// The tool in hand.
    pub fn in_hand(&self) -> Tool {
        self.in_hand
    }

    /// As they stand, for a copy.
    pub(crate) fn staged(&self) -> Staged {
        Staged {
            in_hand: self.in_hand,
            shown: self.shown,
            in_two: self.in_two,
            thread: self.thread.clone(),
            set: self.set,
        }
    }

    /// Has them stand as another app's did.
    pub(crate) fn stage(&mut self, staged: &Staged) {
        (self.shown, self.in_two, self.set) = (staged.shown, staged.in_two, staged.set);
        self.thread = staged.thread.clone();
        self.take(staged.in_hand);
    }

    /// The thread a new stroke is sewn in.
    pub fn thread(&self) -> Color {
        self.thread.color
    }

    /// Which spool of a maker's chart that thread is, where it's one.
    pub fn spool(&self) -> Option<broidy_engine::model::Spool> {
        self.thread.spool()
    }

    /// Sews what's drawn from now on in another thread.
    pub fn set_thread(&mut self, thread: Thread) {
        self.thread = thread;
    }

    /// Whether the threads to choose from are showing.
    pub fn choosing_thread(&self) -> bool {
        self.picker.is_open()
    }

    /// Opens the threads to choose from beside the thread's button, as
    /// a press on it does: for Thread color in the menu over the cloth.
    pub fn choose_thread(&mut self, settings: &mut Settings) {
        self.picker.open(settings);
    }

    /// The thread of a color `picked`, as far as it's known which it
    /// is: the one a new stroke is sewn in, or one chosen lately, of
    /// that color; else the app's own of that color, or the color alone.
    pub(crate) fn in_use(&self, picked: Color, settings: &Settings) -> Thread {
        if self.thread.color == picked {
            return self.thread.clone();
        }
        (settings.recent_threads.iter())
            .find(|thread| thread.color == picked)
            .cloned()
            .unwrap_or_else(|| Thread::of(picked))
    }

    /// Whether the bar is two columns wide, with every tool in it.
    pub fn in_two_columns(&self) -> bool {
        self.in_two
    }

    /// How wide the bar is, as it stands.
    pub fn wide(&self) -> f32 {
        if self.in_two { WIDE_IN_TWO } else { WIDE }
    }

    /// The tool each place in the bar is showing, top to bottom.
    pub fn shown(&self) -> [Tool; PLACES.len()] {
        self.shown
    }

    /// The buttons a place has: in two columns, one after another; in
    /// one, what's offered beside it. A button for each of its tools,
    /// and the generators' one, Smart Objects, standing for the one the
    /// place shows, else the first of them.
    pub(crate) fn buttons(&self, place: usize) -> Vec<Tool> {
        let mut buttons: Vec<Tool> = Vec::new();
        for &tool in PLACES[place] {
            if !GENERATORS.contains(&tool) {
                buttons.push(tool);
            } else if !buttons.iter().any(|had| GENERATORS.contains(had)) {
                let shown = self.shown[place];
                buttons.push(if GENERATORS.contains(&shown) { shown } else { tool });
            }
        }
        buttons
    }

    /// Takes a tool in hand: its place in the bar shows it from now on.
    pub fn take(&mut self, tool: Tool) {
        self.in_hand = tool;
        self.shown[tool.place()] = tool;
    }

    /// Takes the tool whose key is pressed, if one is: a key of its own
    /// with nothing held. (Asked for only while the keys are the
    /// cloth's: not a field's, nor those of words being typed.) The
    /// shapes' key opens the shapes beside their button, as a press on
    /// it does, and shuts them again.
    pub fn take_by_key(&mut self, ctx: &egui::Context) {
        // (With Ctrl, Alt or ⌘ held it's something else's: a menu's.)
        let held = ctx.input(|input| input.modifiers);
        if held.alt || held.ctrl || held.command || held.mac_cmd {
            return;
        }
        for tool in PLACES.iter().flat_map(|tools| tools.iter().copied()) {
            if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, tool.key())) {
                self.take(tool);
                self.offered = None;
                if tool == Tool::Shapes {
                    self.shape_picker.ask();
                }
            }
        }
    }

    /// The bar, down the left of the room there is. Its dot shows the
    /// thread `picked`: that of what's picked in the design, or the one
    /// a new stroke is sewn in; pressed, it opens the threads to choose
    /// from. At the bar's end, the MCP server's plug, which says how
    /// the `server` is and brings its window up. Gives what's asked for
    /// in the bar, if anything is.
    ///
    /// Under the thread, past a line, are the buttons `extensions` have
    /// here, as many of them as there's room for down the bar (two to a
    /// row, where it's two columns wide): each runs its extension, and
    /// they wait unless one `runs` now.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        picked: Color,
        settings: &mut Settings,
        ai: Option<Ai>,
        extensions: &[Shortcut],
        runs: bool,
    ) -> Option<Asked> {
        let colors = theme::palette(ui.ctx());
        let mut asked = None;
        egui::Panel::left("tools")
            .exact_size(self.wide())
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(colors.bar))
            .show(ui, |ui| {
                let room = ui.max_rect();
                crate::teacher::mark(ui.ctx(), crate::teacher::Region::Tools, room);
                let line = Stroke::new(1.0, colors.divider);
                ui.painter().vline(room.right() - 0.5, room.y_range(), line);
                ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
                ui.vertical_centered(|ui| {
                    // The arrows that widen the bar to two columns and
                    // back, and a line under them.
                    ui.add_space(4.0);
                    self.columns_button(ui);
                    ui.add_space(3.0);
                    let across = self.wide() - 22.0;
                    let (rule, _) = ui.allocate_exact_size(vec2(across, 1.0), Sense::hover());
                    ui.painter().hline(rule.x_range(), rule.center().y, line);
                    ui.add_space(5.0);
                    if self.in_two {
                        // Every tool, two to a row, in the places' order;
                        // the generators once, as Smart Objects.
                        let every: Vec<Tool> = (0..PLACES.len()).flat_map(|place| self.buttons(place)).collect();
                        let row = vec2(2.0 * BUTTON + 2.0, BUTTON);
                        for pair in every.chunks(2) {
                            ui.allocate_ui_with_layout(row, egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
                                for tool in pair {
                                    asked = self.button(ui, *tool, settings).or(asked.take());
                                }
                            });
                        }
                    } else {
                        for place in 0..PLACES.len() {
                            asked = self.button(ui, self.shown[place], settings).or(asked.take());
                        }
                    }
                    // A line, then the thread.
                    ui.add_space(5.0);
                    let (rule, _) = ui.allocate_exact_size(vec2(across, 1.0), Sense::hover());
                    ui.painter().hline(rule.x_range(), rule.center().y, line);
                    ui.add_space(7.0);
                    let (dot, response) = ui.allocate_exact_size(Vec2::splat(BUTTON), Sense::click());
                    let said = words().thread_color;
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, said));
                    let open = self.picker.is_open();
                    if ui.is_rect_visible(dot) {
                        let ground = if response.is_pointer_button_down_on() {
                            colors.pressed_fill()
                        } else if response.hovered() || response.has_focus() || open {
                            colors.quiet_fill()
                        } else {
                            Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(dot, CornerRadius::same(8), ground);
                        thread_dot(ui, dot.center(), 10.0, picked);
                    }
                    // The threads there are, to the right of it.
                    let in_use = self.in_use(picked, settings);
                    match self.picker.show(&response, &in_use, settings) {
                        Some(Chosen::Thread(thread)) => asked = Some(Asked::Thread(thread)),
                        Some(Chosen::NewColor) => asked = Some(Asked::NewColor),
                        Some(Chosen::AddTable) => asked = Some(Asked::ColorTable),
                        Some(Chosen::ShowTables) => asked = Some(Asked::ColorTables),
                        None => {}
                    }
                    if !self.picker.is_open() {
                        response.on_hover_text(format!("{said}: {}", in_use.title()));
                    }
                    // Where the bar's own buttons end: over what's for
                    // AI agents, where that's there.
                    let end = match ai {
                        Some(_) => room.bottom() - 6.0 - 2.0 * BUTTON - 2.0,
                        None => room.bottom() - 6.0,
                    };
                    // Past another line, the buttons extensions have
                    // here: as many rows of them as there's room for.
                    let across = if self.in_two { 2 } else { 1 };
                    let room_for = ((end - 7.0 - ui.cursor().top() - 13.0) / (BUTTON + 2.0))
                        .floor()
                        .max(0.0) as usize;
                    let theirs = &extensions[..extensions.len().min(room_for * across)];
                    if !theirs.is_empty() {
                        ui.add_space(5.0);
                        let (rule, _) = ui.allocate_exact_size(vec2(self.wide() - 22.0, 1.0), Sense::hover());
                        ui.painter().hline(rule.x_range(), rule.center().y, line);
                        ui.add_space(5.0);
                        let row = vec2(across as f32 * BUTTON + (across - 1) as f32 * 2.0, BUTTON);
                        for some in theirs.chunks(across) {
                            ui.allocate_ui_with_layout(row, egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
                                for extension in some {
                                    if extension_button(ui, extension, runs).clicked() {
                                        asked = Some(Asked::Extension(extension.id.clone()));
                                    }
                                }
                            });
                        }
                    }
                    // At the bar's end, what's for AI agents, unless
                    // that's turned off: the Agent panel's button, and
                    // under it the MCP server, whose plug says how it is.
                    let Some(ai) = ai else {
                        return;
                    };
                    let server = ai.server;
                    ui.add_space((end - ui.cursor().top()).max(7.0));
                    let agent = crate::assistant::button(ui, BUTTON, ai.panel_shown, ai.working, ai.unread);
                    if agent.clicked() {
                        asked = Some(Asked::Assistant);
                    }
                    let (plug, response) = ui.allocate_exact_size(Vec2::splat(BUTTON), Sense::click());
                    let (how, _) = agents::said_of(server, ui);
                    let said = format!("{}: {how}", words().mcp_server);
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &said));
                    if ui.is_rect_visible(plug) {
                        let ground = if response.is_pointer_button_down_on() {
                            colors.pressed_fill()
                        } else if response.hovered() || response.has_focus() {
                            colors.quiet_fill()
                        } else {
                            Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(plug, CornerRadius::same(8), ground);
                        agents::plug(ui, plug, server);
                    }
                    if response.clicked() {
                        asked = Some(Asked::Agents);
                    }
                    response.on_hover_text(said);
                });
            });
        asked
    }

    /// The arrows at the head of the bar: to the right, they widen it to
    /// two columns with every tool in it; then, to the left, they put it
    /// back to one, with the tools that share a place behind one another.
    fn columns_button(&mut self, ui: &mut Ui) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let (icon, name) = if self.in_two {
            (Icon::OneColumn, said.tools_in_one_column)
        } else {
            (Icon::TwoColumns, said.tools_in_two_columns)
        };
        let (rect, response) = ui.allocate_exact_size(vec2(self.wide() - 12.0, 16.0), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        if ui.is_rect_visible(rect) {
            let corners = CornerRadius::same(5);
            let ground = if response.is_pointer_button_down_on() {
                colors.pressed_fill()
            } else if response.hovered() || response.has_focus() {
                colors.quiet_fill()
            } else {
                Color32::TRANSPARENT
            };
            ui.painter().rect_filled(rect, corners, ground);
            if response.has_focus() {
                let ring = Stroke::new(2.0, colors.accent);
                ui.painter().rect_stroke(rect, corners, ring, egui::StrokeKind::Outside);
            }
            let picture = Rect::from_center_size(rect.center(), Vec2::splat(14.0));
            icons::paint(ui.painter(), icon, picture, colors.icon());
        }
        if response.clicked() {
            self.in_two = !self.in_two;
            self.offered = None;
        }
        response.on_hover_text(name);
    }

    /// A tool's button, to take it in hand. In one column it stands for
    /// its place: held, or with the other button, it offers what's
    /// behind it. The shapes' button opens the shapes there are beside
    /// it, to add one: it gives the one chosen, or the gallery asked for.
    /// A generator's button is Smart Objects': it opens their list beside
    /// it, and takes none in hand itself; it's lit while one of them is
    /// in hand. In one column Smart Objects is behind Shapes.
    fn button(&mut self, ui: &mut Ui, tool: Tool, settings: &Settings) -> Option<Asked> {
        let colors = theme::palette(ui.ctx());
        let mut asked = None;
        let place = tool.place();
        let smart = GENERATORS.contains(&tool);
        // A press of it opens something beside it: the shapes, or the
        // generators' list.
        let opens = smart || tool == Tool::Shapes;
        let more = !self.in_two && self.buttons(place).len() > 1;
        let chosen = match smart {
            true => GENERATORS.contains(&self.in_hand),
            false => self.in_hand == tool,
        };
        // (An id of its own for what it stands for: the shapes and the
        // generators' list, beside one place, aren't taken for each other.)
        let (id, rect) = ui.allocate_space(Vec2::splat(BUTTON));
        let response = ui.interact(rect, id.with(smart), Sense::click());
        let (name, icon) = called(tool);
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen, name));
        if ui.is_rect_visible(rect) {
            let corners = CornerRadius::same(8);
            // The one in hand is white on the accent.
            let (ground, ink) = if chosen {
                (colors.accent, colors.on_accent)
            } else if response.is_pointer_button_down_on() {
                (colors.pressed_fill(), colors.icon())
            } else if response.hovered() || response.has_focus() || self.offered == Some(place) {
                (colors.quiet_fill(), colors.icon())
            } else {
                (Color32::TRANSPARENT, colors.icon())
            };
            ui.painter().rect_filled(rect, corners, ground);
            if response.has_focus() {
                let ring = Stroke::new(2.0, colors.accent);
                ui.painter().rect_stroke(rect, corners, ring, egui::StrokeKind::Outside);
            }
            icons::paint(
                ui.painter(),
                icon,
                Rect::from_center_size(rect.center(), Vec2::splat(18.0)),
                ink,
            );
            if more {
                // Its corner turned up: there are more behind it.
                let corner = rect.max - Vec2::splat(4.0);
                let mark = vec![corner, corner - vec2(5.0, 0.0), corner - vec2(0.0, 5.0)];
                ui.painter().add(egui::Shape::convex_polygon(mark, ink, Stroke::NONE));
            }
        }
        // In one column, what the other of Shapes' place opens isn't left
        // open behind the one it shows.
        if !self.in_two {
            if smart {
                self.shape_picker.shut();
            }
            if tool == Tool::Shapes {
                self.smart_picker.shut();
            }
        }
        let mut pressed = response.clicked();
        if pressed && opens && self.offered == Some(place) {
            if std::mem::take(&mut self.held_out) {
                // Let go after the hold that offered what's behind it:
                // that's to choose from, and nothing opens over it.
                pressed = false;
            } else {
                // Pressed while it's offered: it goes, and the press
                // opens what it opens.
                self.offered = None;
            }
        }
        if pressed && !smart {
            self.take(tool);
        }
        let mut listed = false;
        // (Nothing's opened beside it while what's behind it is offered.)
        if self.offered != Some(place) {
            if smart {
                if let Some(generator) = self.smart_picker.show(&response) {
                    self.take(generator);
                }
                listed = self.smart_picker.is_open();
            }
            if tool == Tool::Shapes {
                asked = match self.shape_picker.show(&response, settings) {
                    Some(shape_picker::Chosen::Shape(shape)) => Some(Asked::Shape(shape)),
                    Some(shape_picker::Chosen::More) => Some(Asked::MoreShapes),
                    None => None,
                };
                listed = self.shape_picker.is_open();
            }
        }
        if more {
            // Held long enough, or asked for with the other button.
            let held = response.is_pointer_button_down_on()
                && ui.input(|input| {
                    input.pointer.primary_down()
                        && (input.pointer.press_start_time()).is_some_and(|since| input.time - since >= HELD)
                });
            if response.is_pointer_button_down_on() && !held {
                ui.ctx().request_repaint();
            }
            if held || response.secondary_clicked() {
                if opens {
                    // What it opened is put away for what's offered.
                    self.shape_picker.shut();
                    self.smart_picker.shut();
                }
                self.offered = Some(place);
                self.held_out = held;
            }
            if self.offered == Some(place) {
                // (Let go with no click, held too long for one.)
                if !response.clicked() && !ui.input(|input| input.pointer.any_down()) {
                    self.held_out = false;
                }
                self.offer(ui, place, rect);
            }
        }
        if self.offered != Some(place) && !listed {
            response.on_hover_text(if smart { name.to_string() } else { tool.hint() });
        }
        asked
    }

    /// What shares a place, to the right of it, to take one: its tools,
    /// and in Shapes' place Smart Objects.
    fn offer(&mut self, ui: &mut Ui, place: usize, beside: Rect) {
        let colors = theme::palette(ui.ctx());
        let mut taken = None;
        let id = ui.scope_id().with(("tools behind", place));
        let offered = self.buttons(place);
        let shown = egui::Popup::new(id, ui.ctx().clone(), beside, ui.layer_id())
            .open(true)
            .align(egui::RectAlign::RIGHT_START)
            .gap(6.0)
            .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
            .show(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let font = theme::font(12.0, MEDIUM);
                // As wide as the longest of their names.
                let names: Vec<_> = (offered.iter())
                    .map(|tool| widgets::fitted(ui, called(*tool).0, font.clone(), colors.text, 220.0))
                    .collect();
                // (And room for its key, at the row's right.)
                let wide = names.iter().map(|name| name.size().x).fold(0.0, f32::max) + 52.0 + 26.0;
                for (tool, name) in offered.iter().zip(names) {
                    let (row, response) = ui.allocate_exact_size(vec2(wide, 28.0), Sense::click());
                    let ((said, icon), chosen) = (called(*tool), self.shown[place] == *tool);
                    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen, said));
                    if ui.is_rect_visible(row) {
                        let ground = if chosen {
                            colors.accent_wash()
                        } else if response.hovered() {
                            colors.quiet_fill()
                        } else {
                            Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(row, CornerRadius::same(6), ground);
                        let ink = if chosen { colors.accent } else { colors.icon() };
                        let picture =
                            Rect::from_center_size(pos2(row.left() + 16.0, row.center().y), Vec2::splat(16.0));
                        icons::paint(ui.painter(), icon, picture, ink);
                        let at = pos2(row.left() + 34.0, row.center().y - name.size().y / 2.0);
                        ui.painter().galley(at, name, colors.text);
                        // (Smart Objects has no key: its generators have
                        // theirs.)
                        if !GENERATORS.contains(tool) {
                            widgets::words_at(
                                ui,
                                pos2(row.right() - 12.0, row.center().y),
                                egui::Align2::RIGHT_CENTER,
                                tool.key().name(),
                                theme::font(12.0, MEDIUM),
                                colors.text_secondary,
                            );
                        }
                    }
                    if response.clicked() {
                        taken = Some(*tool);
                    }
                }
            });
        if let Some(tool) = taken {
            self.offered = None;
            self.held_out = false;
            if GENERATORS.contains(&tool) {
                // Smart Objects: the place shows it, and its list opens
                // beside it as a press of it opens it, nothing taken in
                // hand until a generator's chosen; where Shapes was in
                // hand, the arrow is, for the bar to have it lit.
                self.shown[place] = tool;
                if self.in_hand == Tool::Shapes {
                    self.take(Tool::Select);
                }
                self.smart_picker.ask();
            } else {
                self.take(tool);
                // Shapes, in hand, opens its shapes as a press of it does.
                if tool == Tool::Shapes {
                    self.shape_picker.ask();
                }
            }
            return;
        }
        // Put away by Escape, or by a press anywhere but on them or on
        // the button they're behind.
        let over = shown.map(|shown| shown.response.rect);
        let away = ui.input(|input| {
            input.key_pressed(egui::Key::Escape)
                || input.pointer.any_pressed()
                    && (input.pointer.interact_pos())
                        .is_some_and(|at| !beside.contains(at) && !over.is_some_and(|over| over.contains(at)))
        });
        if away {
            self.offered = None;
            self.held_out = false;
        }
    }
}

/// What a button of the bar is called, and its picture: a tool's own,
/// or, for a generator's, Smart Objects'.
fn called(tool: Tool) -> (&'static str, Icon) {
    match GENERATORS.contains(&tool) {
        true => (words().eye.smart_objects, Icon::SmartObjects),
        false => (tool.name(), tool.icon()),
    }
}

/// A thread's dot: its color, with a faint edge for the light ones.
fn thread_dot(ui: &Ui, middle: Pos2, radius: f32, thread: Color) {
    let colors = theme::palette(ui.ctx());
    let fill = Color32::from_rgb(thread.r, thread.g, thread.b);
    ui.painter().circle_filled(middle, radius, fill);
    let edge = Stroke::new(1.0, theme::faded(colors.text, 0.3));
    ui.painter().circle_stroke(middle, radius - 0.5, edge);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_one_place_in_the_bar() {
        let all: Vec<Tool> = PLACES.iter().flat_map(|tools| tools.iter().copied()).collect();
        assert_eq!(all.len(), 28);
        // The shape tools behind the Line, in the running stitch's place.
        assert_eq!(
            PLACES[Tool::Run.place()],
            [
                Tool::Run,
                Tool::Line,
                Tool::Rectangle,
                Tool::Ellipse,
                Tool::Polygon,
                Tool::Star,
                Tool::Border
            ]
        );
        // Select first, Nodes under it, and the hand under them; the Brush in a place of
        // its own after the Blob Brush's; Shapes with the Smart Objects
        // behind it, the Eye and the Flower Generator (since 0.3.16, in
        // Shapes' place; a place of their own under it until then),
        // Repeat under them, in its own, and Rotate
        // under Repeat, in its own; Type on a Path
        // behind Type; and Measure under them, in a place of its own,
        // and the Eyedropper last, in its own: fifteen places.
        assert_eq!(PLACES.len(), 15);
        assert_eq!(all[..3], [Tool::Select, Tool::Nodes, Tool::Hand]);
        assert_eq!(PLACES[Tool::Nodes.place()], [Tool::Nodes]);
        assert!(Tool::Select.picks() && Tool::Nodes.picks() && !Tool::Hand.picks());
        assert_eq!(PLACES[Tool::Brush.place()], [Tool::Brush]);
        assert_eq!(Tool::Brush.place(), Tool::BlobBrush.place() + 1);
        assert_eq!(
            all[24..],
            [Tool::Type, Tool::TypeOnPath, Tool::Measure, Tool::Eyedropper]
        );
        assert_eq!(PLACES[Tool::Shapes.place()], [Tool::Shapes, Tool::Eye, Tool::Flower]);
        assert_eq!(Tool::Eye.place(), Tool::Shapes.place());
        assert_eq!(Tool::Flower.place(), Tool::Eye.place());
        assert!(!Tool::Eye.picks() && !Tool::Eye.types() && !Tool::Eye.shapes());
        assert!(!Tool::Flower.picks() && !Tool::Flower.types() && !Tool::Flower.shapes());
        assert_eq!(crate::smart_picker::GENERATORS, [Tool::Eye, Tool::Flower]);
        assert_eq!(PLACES[Tool::Repeat.place()], [Tool::Repeat]);
        assert_eq!(Tool::Repeat.place(), Tool::Shapes.place() + 1);
        assert!(!Tool::Repeat.picks() && !Tool::Repeat.types());
        assert_eq!(PLACES[Tool::Rotate.place()], [Tool::Rotate]);
        assert_eq!(Tool::Rotate.place(), Tool::Repeat.place() + 1);
        assert!(!Tool::Rotate.picks() && !Tool::Rotate.types());
        assert_eq!(PLACES[Tool::Eyedropper.place()], [Tool::Eyedropper]);
        assert_eq!(Tool::Eyedropper.place(), Tool::Measure.place() + 1);
        assert_eq!(PLACES[Tool::Measure.place()], [Tool::Measure]);
        assert_eq!(Tool::Measure.place(), Tool::Type.place() + 1);
        assert_eq!(Tool::Type.place(), Tool::Rotate.place() + 1);
        assert_eq!(Tool::Type.place(), Tool::TypeOnPath.place());
        assert!(Tool::Type.types() && Tool::TypeOnPath.types() && !Tool::Select.types());
        for (i, tool) in all.iter().enumerate() {
            assert!(!all[..i].contains(tool), "{tool:?}");
            assert!(PLACES[tool.place()].contains(tool));
        }
    }

    #[test]
    fn a_place_shows_the_tool_taken_last_of_those_that_share_it() {
        let mut tools = Tools::default();
        assert_eq!(tools.in_hand(), Tool::Select);
        let place = Tool::Run.place();
        assert_eq!(tools.shown()[place], Tool::Run);
        tools.take(Tool::Border);
        assert_eq!((tools.in_hand(), tools.shown()[place]), (Tool::Border, Tool::Border));
        // Another place's tool in hand, and the border is still what its place shows.
        tools.take(Tool::Pen);
        assert_eq!((tools.in_hand(), tools.shown()[place]), (Tool::Pen, Tool::Border));
    }

    #[test]
    fn shapes_place_has_a_button_for_shapes_and_one_for_the_smart_objects() {
        let mut tools = Tools::default();
        let place = Tool::Shapes.place();
        // Shapes to begin with; behind it Smart Objects, the generators
        // once, standing for the one the place showed last, else the first.
        assert_eq!(tools.shown()[place], Tool::Shapes);
        assert_eq!(tools.buttons(place), [Tool::Shapes, Tool::Eye]);
        tools.take(Tool::Flower);
        assert_eq!(tools.shown()[place], Tool::Flower);
        assert_eq!(tools.buttons(place), [Tool::Shapes, Tool::Flower]);
        // Put down, the place still shows it.
        tools.take(Tool::Select);
        assert_eq!(tools.shown()[place], Tool::Flower);
        tools.take(Tool::Shapes);
        assert_eq!(tools.buttons(place), [Tool::Shapes, Tool::Eye]);
        // Every other place has a button for each of its tools.
        for other in (0..PLACES.len()).filter(|other| *other != place) {
            assert_eq!(tools.buttons(other), PLACES[other]);
        }
    }

    #[test]
    fn every_tool_has_a_key_of_its_own_and_says_so_to_hover_for() {
        let all: Vec<Tool> = PLACES.iter().flat_map(|tools| tools.iter().copied()).collect();
        for (i, tool) in all.iter().enumerate() {
            let same = all[..i].iter().find(|other| other.key() == tool.key());
            assert!(same.is_none(), "{tool:?} and {same:?} have one key");
            // A letter, for nothing held to be needed with it; or, the
            // letters being all taken, a digit: the generators'.
            assert_eq!(tool.key().name().len(), 1, "{tool:?}");
            if *tool == Tool::Eye {
                assert_eq!(tool.key(), Key::Num1);
            } else if *tool == Tool::Flower {
                assert_eq!(tool.key(), Key::Num2);
            } else {
                assert!(tool.key().name().chars().all(|letter| letter.is_ascii_uppercase()));
            }
        }
        // The ones drawing programs have.
        let usual = [
            (Tool::Select, Key::V),
            (Tool::Nodes, Key::N),
            (Tool::Hand, Key::H),
            (Tool::Pen, Key::P),
            (Tool::BlobBrush, Key::B),
            (Tool::Eraser, Key::E),
            (Tool::Type, Key::T),
            (Tool::Eyedropper, Key::I),
        ];
        for (tool, key) in usual {
            assert_eq!(tool.key(), key, "{tool:?}");
        }
        assert_eq!(Tool::Measure.key(), Key::M);
        assert_eq!(Tool::Hand.hint(), "Hand (H)");
        assert_eq!(Tool::Select.hint(), "Select (V)");
        assert_eq!(Tool::Measure.hint(), "Measure (M)");
        assert_eq!(Tool::Eye.hint(), "Eye Generator (1)");
        assert_eq!(Tool::Flower.hint(), "Flower Generator (2)");
    }

    #[test]
    fn the_flower_generator_makes_its_style_or_its_preset_as_large_as_its_drawn() {
        let mut set = ToolSettings::default();
        assert_eq!(set.flower_style, FlowerStyle::Daisy);
        // Clicked: a daisy 18 mm across, its head's middle where it's
        // clicked.
        let at = Point::new(3.0, -4.0);
        let flower = set.flower(at, None);
        assert_eq!(
            (flower.style, flower.at, flower.width, flower.height),
            (FlowerStyle::Daisy, at, 18.0, 18.0)
        );
        assert_eq!(set.flower_clicked(), (18.0, 18.0));
        // Drawn out: its head as large as the box.
        set.flower_style = FlowerStyle::Sunflower;
        let flower = set.flower(at, Some((40.0, 30.0)));
        assert_eq!(
            (flower.style, flower.width, flower.height),
            (FlowerStyle::Sunflower, 40.0, 30.0)
        );
        assert_eq!(set.flower_clicked(), (30.0, 30.0));
        // A preset: as it is, at its own size, and drawn out larger.
        set.flower_preset = Some(FlowerPreset::TinyBabyFlower);
        let flower = set.flower(at, None);
        assert_eq!((flower.width, flower.height), (6.0, 6.0));
        assert_eq!(FlowerPreset::of(&flower), Some(FlowerPreset::TinyBabyFlower));
        assert_eq!(set.flower_clicked(), (6.0, 6.0));
        let flower = set.flower(at, Some((12.0, 12.0)));
        assert_eq!(
            (flower.width, FlowerPreset::of(&flower)),
            (12.0, Some(FlowerPreset::TinyBabyFlower))
        );
        // Too small a box: as small as a flower's made.
        let flower = set.flower(at, Some((0.5, 0.5)));
        assert_eq!((flower.width, flower.height), (3.0, 3.0));
    }

    #[test]
    fn the_eye_generator_makes_its_style_or_its_preset_as_large_as_its_drawn() {
        let mut set = ToolSettings::default();
        assert_eq!(set.eye_style, EyeStyle::Cute);
        // Clicked: 12 × 10 mm, its middle where it's clicked.
        let at = Point::new(3.0, -4.0);
        let eye = set.eye(at, None);
        assert_eq!(
            (eye.style, eye.at, eye.width, eye.height),
            (EyeStyle::Cute, at, 12.0, 10.0)
        );
        assert_eq!(set.eye_clicked(), (12.0, 10.0));
        // Drawn out: that size.
        set.eye_style = EyeStyle::Cartoon;
        let eye = set.eye(at, Some((20.0, 26.0)));
        assert_eq!((eye.style, eye.width, eye.height), (EyeStyle::Cartoon, 20.0, 26.0));
        // A closed eye clicked: as wide, and lower.
        set.eye_style = EyeStyle::Sleeping;
        assert_eq!((set.eye(at, None).width, set.eye(at, None).height), (12.0, 4.5));
        assert_eq!(set.eye_clicked(), (12.0, 4.5));
        // A preset: its style and all it sets, clicked at its own size.
        set.eye_preset = Some(EyePreset::TinyTeddyBear);
        let eye = set.eye(at, None);
        assert_eq!((eye.width, eye.height), (4.0, 5.0));
        assert_eq!(EyePreset::of(&eye), Some(EyePreset::TinyTeddyBear));
        assert_eq!(set.eye_clicked(), (4.0, 5.0));
        let eye = set.eye(at, Some((9.0, 11.0)));
        assert_eq!(
            (eye.width, eye.height, EyePreset::of(&eye)),
            (9.0, 11.0, Some(EyePreset::TinyTeddyBear))
        );
    }
}
