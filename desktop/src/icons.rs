//! The icons: Lucide's, and Broidy's own, drawn from SVG at the
//! screen's own sharpness and tinted as they're painted.

use eframe::egui::{self, Color32, ColorImage, Id, Painter, Rect, TextureHandle, TextureOptions};
use resvg::{tiny_skia, usvg};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// An icon, by what it's for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    New,
    Open,
    Gallery,
    Save,
    Undo,
    Redo,
    ZoomIn,
    ZoomOut,
    FitHoop,
    Folder,
    Home,
    Drive,
    Shut,
    Opened,
    Close,
    Up,
    /// To download; what there is already, and what's been downloaded.
    Download,
    Check,
    CheckCircle,
    /// How the design is shown: as shapes, as thread, as the lines of
    /// its stitches.
    ViewShapes,
    ViewThread,
    ViewLines,
    /// How the cloth is looked at, and what there is to turn on and
    /// off of it.
    Eye,
    Grid,
    Rulers,
    NeedlePoints,
    Jumps,
    RealisticThread,
    Back,
    /// The player: the design sewn a stitch at a time. Back to the
    /// thread before and on to the next, a stitch back and a stitch on,
    /// play and pause, slower and faster; and what it marks along its
    /// bar: where the machine stops, where another thread begins (to
    /// turn on, and at its place).
    Player,
    PreviousColor,
    NextColor,
    PreviousStitch,
    NextStitch,
    Play,
    Pause,
    Slow,
    Fast,
    Stops,
    Colors,
    Drop,
    /// And back to its first stitch.
    BackToStart,
    /// The tools' bar, to two columns and back to one.
    TwoColumns,
    OneColumn,
    // The tools: Lucide's, and (from Run on) Broidy's own.
    Select,
    Hand,
    BlobBrush,
    Brush,
    /// What the pointer is with a brush in hand while Alt is held, to
    /// take a thread from the cloth with.
    Eyedropper,
    Eraser,
    Scissors,
    Shapes,
    Type,
    Run,
    Line,
    /// The tools that draw a shape out: each its own figure, which the
    /// pointer has beside it too while the tool's in hand.
    Rectangle,
    Ellipse,
    Polygon,
    Star,
    Border,
    Satin,
    SatinColumn,
    Fill,
    Pen,
    Curvature,
    /// Satin Column's figure by the pen the pointer is, while it's in
    /// hand: a column bending, its two sides with rungs across, to be
    /// read at a pointer's size. Broidy's own.
    BendingColumn,
    /// The marks by the pen the pointer is, in the place of the tool's
    /// figure, that say what a press there would do: close the line (a
    /// ring), end it (a tick), take the line picked up again (an arrow
    /// on from a bar), make the point a corner (a square corner) or
    /// smooth again (a rounded one). Broidy's own.
    PenClose,
    PenEnd,
    PenGoOn,
    PenCorner,
    PenSmooth,
    TypeOnPath,
    /// A tape measure.
    Measure,
    /// The designs of the start screen, shown as a list. (As cards,
    /// it's the gallery's.)
    List,
    Export,
    /// A design sent to a machine: the paper plane; and the two ways
    /// it goes, over the network and onto a USB drive; and looking
    /// again for where it can go.
    Send,
    Wifi,
    Usb,
    Refresh,
    /// What's done to what's picked, in the bar under the cloth: its
    /// outline's points shown, and one of them made a corner; another
    /// of it made; into the middle of the hoop; turned over, left to
    /// right and top to bottom; turned a quarter, either way; taken away.
    Nodes,
    Split,
    RoundCorners,
    /// A polygon's sides and a star's points, set after it's drawn.
    SidesAndPoints,
    Copy,
    CenterInHoop,
    /// Into the hoop's middle one way alone: left to right, and top to
    /// bottom.
    CenterAcrossHoop,
    CenterDownHoop,
    /// The Repeat tool; and what's picked reflected both ways.
    Repeat,
    /// The Rotate tool: an arrow going round a point.
    Rotate,
    /// The Eye Generator: an eye with its lashes.
    EyeGenerator,
    /// The Flower Generator: five round petals round a center.
    FlowerGenerator,
    SmartObjects,
    MirrorBoth,
    /// What's picked made one group, and let out of its groups.
    Group,
    Ungroup,
    /// What's picked sewn last, in front of all the rest; after the
    /// next; before the one before; and first, at the back (the menu
    /// over the cloth).
    BringToFront,
    BringForward,
    SendBackward,
    SendToBack,
    /// The Agent panel and its button; the chats there were; the guide
    /// to setting an agent up; and what stops one at work.
    Assistant,
    History,
    Guide,
    Stop,
    Requests,
    /// Annotate, beside Send: a comment pinned on the cloth.
    Annotate,
    /// Teaching Mode, beside Annotate: a graduation cap. And asking the
    /// teacher, on a lesson's bar: a speech bubble with a question.
    Cap,
    AskTeacher,
    /// Split, on a lesson's bar: the cloth in two halves side by side.
    SplitView,
    FlipHorizontal,
    FlipVertical,
    TurnLeft,
    TurnRight,
    Delete,
    /// A pencil: to change a pattern's drawing.
    EditPattern,
    /// The panels down the right of the work area: put away, and
    /// brought back.
    HidePanel,
    ShowPanel,
    /// The same, of panels docked at the left.
    HidePanelLeft,
    ShowPanelLeft,
    /// In the head of the layers' panel: listed in the order they're
    /// sewn, and the panel's menu.
    SewingOrder,
    SewingArea,
    /// The eye's: the density heatmap.
    Density,
    /// The Gantt chart: in the Sequence panel's head, and in its own.
    Gantt,
    Menu,
    /// The clean view: the cloth without the tools or the panels.
    CleanView,
    /// The layers' panel: in its head, and in the bar the docked
    /// panels are put away into.
    Layers,
    /// In a panel's head: let float, and (the same pin, filled) docked.
    Pin,
    PinFilled,
    /// The sequence's panel, as the layers' has its own; and what one
    /// of its rows is dragged by, to be sewn elsewhere in the order.
    Sequence,
    Grip,
    /// The Stitch panel: a needle and its thread.
    Needle,
    /// The Transform panel, and the Document panel. (The Lettering
    /// panel's is the Type tool's.)
    Transform,
    DocumentSettings,
    /// In the Transform panel: what's picked made the size that just
    /// goes in the hoop; its sides kept in proportion, and each free of
    /// the other; and shapes made from the shapes picked, ten ways.
    FitInHoop,
    Proportions,
    FreeProportions,
    Unite,
    MinusFront,
    Intersect,
    Exclude,
    Divide,
    Trim,
    Merge,
    Crop,
    Outline,
    MinusBack,
    /// The Path panel, and those of its ways of making objects from
    /// the ones picked that have no picture above: cut by the one in
    /// front, lines cut by its outline, made one, taken apart line by
    /// line, and piece by piece.
    PathPanel,
    Division,
    CutPath,
    Combine,
    BreakApart,
    SplitPath,
    SplitColumns,
    /// Lettering made a shape like any other: a letter that's its
    /// outline. Broidy's own.
    CreateOutlines,
    /// What the thread does after a letter, left to Broidy.
    Automatic,
    /// The Settings window, and those of its parts that have no
    /// picture above: General, and Machines.
    Settings,
    General,
    Machines,
    /// In the Lettering panel: where the lines of words line up, at
    /// their left, their middle or their right.
    AlignLeft,
    AlignCenter,
    AlignRight,
    /// A layer: not picked (picked, it's the check in its circle), off
    /// the cloth (on it, it's the eye), locked and free.
    Unchecked,
    Hidden,
    Locked,
    Unlocked,
    /// To add to the layers; and how strongly a picture laid on the
    /// cloth to draw over shows.
    Add,
    Opacity,
    /// The MCP server, an agent's way in.
    Plug,
    /// An extension that has no picture of its own.
    Extension,
    /// Something's likely to go wrong when the design is sewn; and
    /// something's worth knowing of it.
    Issue,
    Note,
    /// Broidy's capybara, flat: the shape alone, to tint.
    Capybara,
    /// The mark: the capybara in its thread on its cloth.
    Mark,
}

impl Icon {
    fn drawing(self) -> &'static str {
        match self {
            Icon::New => include_str!("../assets/icons/plus.svg"),
            Icon::Open => include_str!("../assets/icons/folder-open.svg"),
            Icon::Gallery => include_str!("../assets/icons/layout-grid.svg"),
            Icon::Save => include_str!("../assets/icons/save.svg"),
            Icon::Undo => include_str!("../assets/icons/undo-2.svg"),
            Icon::Redo => include_str!("../assets/icons/redo-2.svg"),
            Icon::ZoomIn => include_str!("../assets/icons/zoom-in.svg"),
            Icon::ZoomOut => include_str!("../assets/icons/zoom-out.svg"),
            Icon::FitHoop => include_str!("../assets/icons/maximize-2.svg"),
            Icon::Folder => include_str!("../assets/icons/folder.svg"),
            Icon::Home => include_str!("../assets/icons/house.svg"),
            Icon::Drive => include_str!("../assets/icons/hard-drive.svg"),
            Icon::Shut => include_str!("../assets/icons/chevron-right.svg"),
            Icon::Opened => include_str!("../assets/icons/chevron-down.svg"),
            Icon::Close => include_str!("../assets/icons/x.svg"),
            Icon::Up => include_str!("../assets/icons/arrow-up.svg"),
            Icon::Download => include_str!("../assets/icons/circle-arrow-down.svg"),
            Icon::Check => include_str!("../assets/icons/check.svg"),
            Icon::CheckCircle => include_str!("../assets/icons/circle-check.svg"),
            Icon::ViewShapes => include_str!("../assets/icons/badge.svg"),
            Icon::ViewThread => include_str!("../assets/icons/line-squiggle.svg"),
            Icon::ViewLines => include_str!("../assets/icons/spline.svg"),
            Icon::Eye => include_str!("../assets/icons/eye.svg"),
            Icon::Grid => include_str!("../assets/icons/grid-3x3.svg"),
            Icon::Rulers => include_str!("../assets/icons/ruler.svg"),
            Icon::NeedlePoints => include_str!("../assets/icons/circle-dot-dashed.svg"),
            Icon::Jumps => include_str!("../assets/icons/spline.svg"),
            Icon::RealisticThread => include_str!("../assets/icons/wand-sparkles.svg"),
            Icon::Back => include_str!("../assets/icons/chevron-left.svg"),
            Icon::Player => include_str!("../assets/icons/circle-play.svg"),
            Icon::PreviousColor => include_str!("../assets/icons/skip-back.svg"),
            Icon::NextColor => include_str!("../assets/icons/skip-forward.svg"),
            Icon::PreviousStitch => include_str!("../assets/icons/minus.svg"),
            Icon::NextStitch => include_str!("../assets/icons/plus.svg"),
            Icon::Play => include_str!("../assets/icons/play.svg"),
            Icon::Pause => include_str!("../assets/icons/pause.svg"),
            Icon::Slow => include_str!("../assets/icons/turtle.svg"),
            Icon::Fast => include_str!("../assets/icons/rabbit.svg"),
            Icon::Stops => include_str!("../assets/icons/circle-pause.svg"),
            Icon::Colors => include_str!("../assets/icons/palette.svg"),
            Icon::Drop => include_str!("../assets/icons/droplet.svg"),
            Icon::BackToStart => include_str!("../assets/icons/rotate-ccw.svg"),
            Icon::TwoColumns => include_str!("../assets/icons/chevrons-right.svg"),
            Icon::OneColumn => include_str!("../assets/icons/chevrons-left.svg"),
            Icon::Select => include_str!("../assets/icons/mouse-pointer-2.svg"),
            Icon::Hand => include_str!("../assets/icons/hand.svg"),
            Icon::BlobBrush => include_str!("../assets/icons/paintbrush.svg"),
            Icon::Brush => include_str!("../assets/icons/brush.svg"),
            Icon::Eyedropper => include_str!("../assets/icons/pipette.svg"),
            Icon::Eraser => include_str!("../assets/icons/eraser.svg"),
            Icon::Scissors => include_str!("../assets/icons/scissors.svg"),
            Icon::Shapes => include_str!("../assets/icons/shapes.svg"),
            Icon::Type => include_str!("../assets/icons/type.svg"),
            Icon::Run => include_str!("../assets/icons/tool-run.svg"),
            Icon::Line => include_str!("../assets/icons/tool-line.svg"),
            Icon::Rectangle => include_str!("../assets/icons/tool-rectangle.svg"),
            Icon::Ellipse => include_str!("../assets/icons/tool-ellipse.svg"),
            Icon::Polygon => include_str!("../assets/icons/tool-polygon.svg"),
            Icon::Star => include_str!("../assets/icons/tool-star.svg"),
            Icon::Border => include_str!("../assets/icons/tool-border.svg"),
            Icon::Satin => include_str!("../assets/icons/tool-satin.svg"),
            Icon::SatinColumn => include_str!("../assets/icons/tool-satin-column.svg"),
            Icon::Fill => include_str!("../assets/icons/tool-fill.svg"),
            Icon::Pen => include_str!("../assets/icons/tool-pen.svg"),
            Icon::Curvature => include_str!("../assets/icons/tool-curvature.svg"),
            Icon::BendingColumn => include_str!("../assets/icons/bending-column.svg"),
            Icon::PenClose => include_str!("../assets/icons/pen-close.svg"),
            Icon::PenEnd => include_str!("../assets/icons/pen-end.svg"),
            Icon::PenGoOn => include_str!("../assets/icons/pen-go-on.svg"),
            Icon::PenCorner => include_str!("../assets/icons/pen-corner.svg"),
            Icon::PenSmooth => include_str!("../assets/icons/pen-smooth.svg"),
            Icon::TypeOnPath => include_str!("../assets/icons/tool-type-on-path.svg"),
            Icon::Measure => include_str!("../assets/icons/tool-measure.svg"),
            Icon::List => include_str!("../assets/icons/list.svg"),
            Icon::Export => include_str!("../assets/icons/share.svg"),
            Icon::Send => include_str!("../assets/icons/send.svg"),
            Icon::Wifi => include_str!("../assets/icons/wifi.svg"),
            Icon::Usb => include_str!("../assets/icons/usb.svg"),
            Icon::Refresh => include_str!("../assets/icons/refresh-cw.svg"),
            Icon::Nodes => include_str!("../assets/icons/waypoints.svg"),
            Icon::Split => include_str!("../assets/icons/split.svg"),
            Icon::RoundCorners => include_str!("../assets/icons/square-round-corner.svg"),
            Icon::SidesAndPoints => include_str!("../assets/icons/sides-points.svg"),
            Icon::Copy => include_str!("../assets/icons/copy.svg"),
            Icon::CenterInHoop => include_str!("../assets/icons/crosshair.svg"),
            Icon::CenterAcrossHoop => include_str!("../assets/icons/center-across.svg"),
            Icon::CenterDownHoop => include_str!("../assets/icons/center-down.svg"),
            Icon::Repeat => include_str!("../assets/icons/tool-repeat.svg"),
            Icon::Rotate => include_str!("../assets/icons/tool-rotate.svg"),
            Icon::EyeGenerator => include_str!("../assets/icons/tool-eye.svg"),
            Icon::FlowerGenerator => include_str!("../assets/icons/tool-flower.svg"),
            Icon::SmartObjects => include_str!("../assets/icons/smart-objects.svg"),
            Icon::MirrorBoth => include_str!("../assets/icons/mirror-both.svg"),
            Icon::Group => include_str!("../assets/icons/group.svg"),
            Icon::Ungroup => include_str!("../assets/icons/ungroup.svg"),
            Icon::BringToFront => include_str!("../assets/icons/order-to-front.svg"),
            Icon::BringForward => include_str!("../assets/icons/order-forward.svg"),
            Icon::SendBackward => include_str!("../assets/icons/order-backward.svg"),
            Icon::SendToBack => include_str!("../assets/icons/order-to-back.svg"),
            Icon::Assistant => include_str!("../assets/icons/sparkles.svg"),
            Icon::History => include_str!("../assets/icons/history.svg"),
            Icon::Guide => include_str!("../assets/icons/book-open.svg"),
            Icon::Stop => include_str!("../assets/icons/square.svg"),
            Icon::Requests => include_str!("../assets/icons/square-slash.svg"),
            Icon::Annotate => include_str!("../assets/icons/annotate.svg"),
            Icon::Cap => include_str!("../assets/icons/cap.svg"),
            Icon::AskTeacher => include_str!("../assets/icons/ask-teacher.svg"),
            Icon::SplitView => include_str!("../assets/icons/split-view.svg"),
            // (Lucide names the two by the line they're turned over
            // across; here it's by which way what's picked goes: left to
            // right is the one with a shape either side of an upright line.)
            Icon::FlipHorizontal => include_str!("../assets/icons/flip-vertical-2.svg"),
            Icon::FlipVertical => include_str!("../assets/icons/flip-horizontal-2.svg"),
            Icon::TurnLeft => include_str!("../assets/icons/rotate-ccw-square.svg"),
            Icon::TurnRight => include_str!("../assets/icons/rotate-cw-square.svg"),
            Icon::Delete => include_str!("../assets/icons/trash-2.svg"),
            Icon::EditPattern => include_str!("../assets/icons/pencil.svg"),
            Icon::HidePanel => include_str!("../assets/icons/panel-right-close.svg"),
            Icon::ShowPanel => include_str!("../assets/icons/panel-right-open.svg"),
            Icon::HidePanelLeft => include_str!("../assets/icons/panel-left-close.svg"),
            Icon::ShowPanelLeft => include_str!("../assets/icons/panel-left-open.svg"),
            Icon::SewingOrder => include_str!("../assets/icons/arrow-down-0-1.svg"),
            Icon::SewingArea => include_str!("../assets/icons/square-dashed.svg"),
            Icon::Gantt => include_str!("../assets/icons/chart-gantt.svg"),
            Icon::Density => include_str!("../assets/icons/flame.svg"),
            Icon::Menu => include_str!("../assets/icons/menu.svg"),
            Icon::CleanView => include_str!("../assets/icons/scan.svg"),
            Icon::Layers => include_str!("../assets/icons/layers.svg"),
            Icon::Pin => include_str!("../assets/icons/pin.svg"),
            Icon::PinFilled => include_str!("../assets/icons/pin-filled.svg"),
            Icon::Sequence => include_str!("../assets/icons/list-ordered.svg"),
            Icon::Grip => include_str!("../assets/icons/grip-vertical.svg"),
            Icon::Needle => include_str!("../assets/icons/needle.svg"),
            Icon::Transform => include_str!("../assets/icons/scaling.svg"),
            Icon::DocumentSettings => include_str!("../assets/icons/file-sliders.svg"),
            Icon::FitInHoop => include_str!("../assets/icons/expand.svg"),
            Icon::Proportions => include_str!("../assets/icons/link-2.svg"),
            Icon::FreeProportions => include_str!("../assets/icons/unlink-2.svg"),
            // (Of Lucide's two squares, the one that's whole in its
            // copy's drawing is in front: so the one taken from is the
            // one at the back.)
            Icon::Unite => include_str!("../assets/icons/squares-unite.svg"),
            Icon::MinusFront => include_str!("../assets/icons/squares-subtract.svg"),
            Icon::Intersect => include_str!("../assets/icons/squares-intersect.svg"),
            Icon::Exclude => include_str!("../assets/icons/squares-exclude.svg"),
            Icon::Divide => include_str!("../assets/icons/tool-divide.svg"),
            Icon::Trim => include_str!("../assets/icons/tool-trim.svg"),
            Icon::Merge => include_str!("../assets/icons/merge.svg"),
            Icon::Crop => include_str!("../assets/icons/crop.svg"),
            Icon::Outline => include_str!("../assets/icons/tool-outline.svg"),
            Icon::MinusBack => include_str!("../assets/icons/squares-subtract-back.svg"),
            Icon::PathPanel => include_str!("../assets/icons/vector-square.svg"),
            Icon::Division => include_str!("../assets/icons/slice.svg"),
            Icon::CutPath => include_str!("../assets/icons/scissors-line-dashed.svg"),
            Icon::Combine => include_str!("../assets/icons/combine.svg"),
            Icon::CreateOutlines => include_str!("../assets/icons/create-outlines.svg"),
            Icon::BreakApart => include_str!("../assets/icons/component.svg"),
            Icon::SplitPath => include_str!("../assets/icons/square-split-horizontal.svg"),
            Icon::SplitColumns => include_str!("../assets/icons/split-columns.svg"),
            Icon::Automatic => include_str!("../assets/icons/circle-dashed.svg"),
            Icon::Settings => include_str!("../assets/icons/settings.svg"),
            Icon::General => include_str!("../assets/icons/sliders-horizontal.svg"),
            Icon::Machines => include_str!("../assets/icons/spool.svg"),
            Icon::AlignLeft => include_str!("../assets/icons/text-align-start.svg"),
            Icon::AlignCenter => include_str!("../assets/icons/text-align-center.svg"),
            Icon::AlignRight => include_str!("../assets/icons/text-align-end.svg"),
            Icon::Unchecked => include_str!("../assets/icons/circle.svg"),
            Icon::Hidden => include_str!("../assets/icons/eye-off.svg"),
            Icon::Locked => include_str!("../assets/icons/lock.svg"),
            Icon::Unlocked => include_str!("../assets/icons/lock-open.svg"),
            Icon::Add => include_str!("../assets/icons/plus.svg"),
            Icon::Plug => include_str!("../assets/icons/plug.svg"),
            Icon::Extension => include_str!("../assets/icons/extension.svg"),
            Icon::Opacity => include_str!("../assets/icons/blend.svg"),
            Icon::Issue => include_str!("../assets/icons/triangle-alert.svg"),
            Icon::Note => include_str!("../assets/icons/info.svg"),
            Icon::Capybara => include_str!("../assets/capybara.svg"),
            Icon::Mark => include_str!("../assets/mark.svg"),
        }
    }

    /// Whether it's painted in its own colors, not tinted.
    fn in_color(self) -> bool {
        self == Icon::Mark
    }
}

/// An icon's drawing as pixels, `width` across: as it's drawn, or (to
/// tint) white wherever it has ink.
pub fn pixels(icon: Icon, width: u32) -> Option<ColorImage> {
    drawn(icon.drawing(), width, icon.in_color(), f32::INFINITY)
}

/// An SVG as pixels, `width` across: in its own colors, or (to tint)
/// white wherever it has ink. None, of what isn't an SVG, or is more
/// than `tallest` times as tall as it's wide.
fn drawn(svg: &str, width: u32, in_color: bool, tallest: f32) -> Option<ColorImage> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).ok()?;
    let scale = width as f32 / tree.size().width();
    if !scale.is_finite() || tree.size().height() > tree.size().width() * tallest {
        return None;
    }
    let height = (tree.size().height() * scale).round().max(1.0) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width.max(1), height)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let mut rgba = pixmap.take();
    if !in_color {
        for pixel in rgba.as_chunks_mut::<4>().0 {
            let ink = pixel[3];
            pixel.copy_from_slice(&[ink; 4]);
        }
    }
    Some(ColorImage::from_rgba_premultiplied(
        [width.max(1) as usize, height as usize],
        &rgba,
    ))
}

/// A drawing that isn't one of the app's own icons, to paint as one is:
/// an extension's picture, an SVG that came with it. It's tinted as an
/// icon is, wherever it has ink.
#[derive(Clone, Debug)]
pub struct Drawing {
    svg: Arc<str>,
    /// What tells it from another: what its text comes to.
    key: u64,
}

impl PartialEq for Drawing {
    fn eq(&self, other: &Drawing) -> bool {
        self.key == other.key && self.svg == other.svg
    }
}

impl Drawing {
    /// The most a drawing's file may be.
    pub const MOST: u64 = 64 * 1024;

    /// The drawing an SVG's text is. None, of what isn't one that can
    /// be painted in a button: not an SVG, one with nothing in it, or
    /// one more than twice as tall as it's wide.
    pub fn of(svg: &str) -> Option<Drawing> {
        use std::hash::{Hash as _, Hasher as _};
        let image = drawn(svg, 32, false, 2.0)?;
        if !image.pixels.iter().any(|pixel| pixel.a() > 40) {
            return None;
        }
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        svg.hash(&mut hasher);
        Some(Drawing {
            svg: svg.into(),
            key: hasher.finish(),
        })
    }
}

/// What a button is drawn with: one of the app's icons, or a drawing
/// that came from elsewhere.
#[derive(Clone, Copy, Debug)]
pub enum Picture<'a> {
    Icon(Icon),
    Drawing(&'a Drawing),
}

impl From<Icon> for Picture<'_> {
    fn from(icon: Icon) -> Self {
        Picture::Icon(icon)
    }
}

/// The icons drawn so far, each at the sizes it's been asked for.
#[derive(Default)]
struct Drawn {
    textures: HashMap<(Icon, u32), Option<TextureHandle>>,
    /// Drawings from elsewhere, each by what its text comes to.
    others: HashMap<(u64, u32), Option<TextureHandle>>,
}

/// The most drawings from elsewhere kept drawn: past it they're all let
/// go, and drawn again as they're asked for.
const MOST_OTHERS: usize = 256;

fn texture_of(ctx: &egui::Context, drawing: &Drawing, width: u32) -> Option<TextureHandle> {
    let kept = ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Arc<Mutex<Drawn>>>(Id::unique("broidy-icons"))
            .clone()
    });
    let mut kept = kept.lock().ok()?;
    if kept.others.len() >= MOST_OTHERS && !kept.others.contains_key(&(drawing.key, width)) {
        kept.others.clear();
    }
    kept.others
        .entry((drawing.key, width))
        .or_insert_with(|| {
            let image = drawn(&drawing.svg, width, false, 2.0)?;
            let name = format!("drawing-{:016x}-{width}", drawing.key);
            Some(ctx.load_texture(name, image, TextureOptions::LINEAR))
        })
        .clone()
}

/// Paints what a button is drawn with to fill `rect`, in `tint`: an
/// icon, or a drawing from elsewhere, kept whole in the room there is
/// (and, where it can't be drawn after all, nothing).
pub fn paint_picture(painter: &Painter, picture: Picture<'_>, rect: Rect, tint: Color32) {
    let drawing = match picture {
        Picture::Icon(icon) => return paint(painter, icon, rect, tint),
        Picture::Drawing(drawing) => drawing,
    };
    let ctx = painter.ctx();
    let width = (rect.width() * ctx.pixels_per_point()).round().max(1.0) as u32;
    let Some(texture) = texture_of(ctx, drawing, width) else {
        return;
    };
    let whole = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    // (As wide as the room, unless it's taller than it's wide: then as
    // tall as the room.)
    let tall = texture.size()[1] as f32 / texture.size()[0] as f32;
    let size = if tall > 1.0 {
        egui::vec2(rect.height() / tall, rect.height())
    } else {
        egui::vec2(rect.width(), rect.width() * tall)
    };
    painter.image(texture.id(), Rect::from_center_size(rect.center(), size), whole, tint);
}

fn texture(ctx: &egui::Context, icon: Icon, width: u32) -> Option<TextureHandle> {
    let drawn = ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Arc<Mutex<Drawn>>>(Id::unique("broidy-icons"))
            .clone()
    });
    let mut drawn = drawn.lock().ok()?;
    drawn
        .textures
        .entry((icon, width))
        .or_insert_with(|| {
            let image = pixels(icon, width)?;
            Some(ctx.load_texture(format!("icon-{icon:?}-{width}"), image, TextureOptions::LINEAR))
        })
        .clone()
}

/// Paints an icon to fill `rect`, in `tint` (which an icon in its own
/// colors takes no notice of, but for how much it lets through).
pub fn paint(painter: &Painter, icon: Icon, rect: Rect, tint: Color32) {
    let ctx = painter.ctx();
    let width = (rect.width() * ctx.pixels_per_point()).round().max(1.0) as u32;
    let Some(texture) = texture(ctx, icon, width) else {
        return;
    };
    let tint = if icon.in_color() {
        Color32::WHITE.gamma_multiply(tint.a() as f32 / 255.0)
    } else {
        tint
    };
    let whole = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    // Kept to the height its drawing has, in the middle of the room.
    let height = rect.width() * texture.size()[1] as f32 / texture.size()[0] as f32;
    let fitted = Rect::from_center_size(rect.center(), egui::vec2(rect.width(), height));
    painter.image(texture.id(), fitted, whole, tint);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_a_drawing_with_ink_in_it() {
        for icon in [
            Icon::New,
            Icon::Open,
            Icon::Gallery,
            Icon::Save,
            Icon::ZoomIn,
            Icon::ZoomOut,
            Icon::FitHoop,
            Icon::Folder,
            Icon::Home,
            Icon::Drive,
            Icon::Shut,
            Icon::Opened,
            Icon::Close,
            Icon::Up,
            Icon::Undo,
            Icon::Redo,
            Icon::Download,
            Icon::Check,
            Icon::CheckCircle,
            Icon::ViewShapes,
            Icon::ViewThread,
            Icon::ViewLines,
            Icon::Eye,
            Icon::Grid,
            Icon::Rulers,
            Icon::NeedlePoints,
            Icon::Jumps,
            Icon::RealisticThread,
            Icon::Back,
            Icon::Player,
            Icon::PreviousColor,
            Icon::NextColor,
            Icon::PreviousStitch,
            Icon::NextStitch,
            Icon::Play,
            Icon::Pause,
            Icon::Slow,
            Icon::Fast,
            Icon::Stops,
            Icon::Colors,
            Icon::Drop,
            Icon::BackToStart,
            Icon::TwoColumns,
            Icon::OneColumn,
            Icon::Select,
            Icon::Hand,
            Icon::BlobBrush,
            Icon::Brush,
            Icon::Eyedropper,
            Icon::Eraser,
            Icon::Scissors,
            Icon::Shapes,
            Icon::Type,
            Icon::Run,
            Icon::Line,
            Icon::Rectangle,
            Icon::Ellipse,
            Icon::Polygon,
            Icon::Star,
            Icon::Border,
            Icon::Satin,
            Icon::SatinColumn,
            Icon::Fill,
            Icon::Pen,
            Icon::Curvature,
            Icon::BendingColumn,
            Icon::PenClose,
            Icon::PenEnd,
            Icon::PenGoOn,
            Icon::PenCorner,
            Icon::PenSmooth,
            Icon::TypeOnPath,
            Icon::Measure,
            Icon::List,
            Icon::Export,
            Icon::Send,
            Icon::Wifi,
            Icon::Usb,
            Icon::Refresh,
            Icon::Nodes,
            Icon::Split,
            Icon::RoundCorners,
            Icon::SidesAndPoints,
            Icon::Copy,
            Icon::CenterInHoop,
            Icon::CenterAcrossHoop,
            Icon::CenterDownHoop,
            Icon::Repeat,
            Icon::Rotate,
            Icon::EyeGenerator,
            Icon::FlowerGenerator,
            Icon::SmartObjects,
            Icon::MirrorBoth,
            Icon::Group,
            Icon::Ungroup,
            Icon::BringToFront,
            Icon::BringForward,
            Icon::SendBackward,
            Icon::SendToBack,
            Icon::Assistant,
            Icon::History,
            Icon::Guide,
            Icon::Stop,
            Icon::Requests,
            Icon::Annotate,
            Icon::Cap,
            Icon::AskTeacher,
            Icon::SplitView,
            Icon::FlipHorizontal,
            Icon::FlipVertical,
            Icon::TurnLeft,
            Icon::TurnRight,
            Icon::Delete,
            Icon::EditPattern,
            Icon::HidePanel,
            Icon::ShowPanel,
            Icon::HidePanelLeft,
            Icon::ShowPanelLeft,
            Icon::SewingOrder,
            Icon::SewingArea,
            Icon::Gantt,
            Icon::Density,
            Icon::Menu,
            Icon::CleanView,
            Icon::Layers,
            Icon::Pin,
            Icon::PinFilled,
            Icon::Sequence,
            Icon::Grip,
            Icon::Needle,
            Icon::Transform,
            Icon::DocumentSettings,
            Icon::FitInHoop,
            Icon::Proportions,
            Icon::FreeProportions,
            Icon::Unite,
            Icon::MinusFront,
            Icon::Intersect,
            Icon::Exclude,
            Icon::Divide,
            Icon::Trim,
            Icon::Merge,
            Icon::Crop,
            Icon::Outline,
            Icon::MinusBack,
            Icon::PathPanel,
            Icon::Division,
            Icon::CutPath,
            Icon::Combine,
            Icon::BreakApart,
            Icon::SplitPath,
            Icon::SplitColumns,
            Icon::CreateOutlines,
            Icon::Automatic,
            Icon::Settings,
            Icon::General,
            Icon::Machines,
            Icon::AlignLeft,
            Icon::AlignCenter,
            Icon::AlignRight,
            Icon::Unchecked,
            Icon::Hidden,
            Icon::Locked,
            Icon::Unlocked,
            Icon::Add,
            Icon::Opacity,
            Icon::Plug,
            Icon::Extension,
            Icon::Issue,
            Icon::Note,
            Icon::Capybara,
            Icon::Mark,
        ] {
            let image = pixels(icon, 32).unwrap_or_else(|| panic!("{icon:?} isn't a drawing"));
            assert_eq!(image.size[0], 32, "{icon:?}");
            assert!(image.pixels.iter().any(|p| p.a() > 200), "{icon:?} has no ink");
        }
    }

    #[test]
    fn the_filled_pin_is_the_pin_with_its_body_inked_in() {
        // The same drawing: where the pin has ink, the filled one has;
        // and the filled one has a good deal more, inside its body.
        let (pin, filled) = (pixels(Icon::Pin, 32).unwrap(), pixels(Icon::PinFilled, 32).unwrap());
        assert_eq!(pin.size, filled.size);
        assert!(
            pin.pixels
                .iter()
                .zip(&filled.pixels)
                .all(|(pin, filled)| filled.a() >= pin.a())
        );
        let ink = |image: &ColorImage| image.pixels.iter().filter(|p| p.a() > 200).count();
        assert!(ink(&filled) > ink(&pin) * 3 / 2, "{} {}", ink(&filled), ink(&pin));
        // (The middle of its body: bare in the one, inked in the other.)
        let middle = 14 * 32 + 16;
        assert!(pin.pixels[middle].a() < 30 && filled.pixels[middle].a() > 200);
    }

    #[test]
    fn the_satin_columns_icon_is_a_column_alike_at_both_ends_not_a_horn() {
        // A column as wide all along, bending one way and back, closed
        // at both ends: turned end for end (a half turn about its middle)
        // it's the same drawing. (Until 0.3.17 its two sides drew apart
        // from one upright end to the other, and in the bar it read as
        // a loudspeaker.) How much of an icon's ink is otherwise so
        // turned, in fiftieths:
        let otherwise = |icon: Icon| {
            let size = 36;
            let drawn = pixels(icon, size as u32).unwrap();
            let ink = |x: usize, y: usize| i32::from(drawn.pixels[y * size + x].a());
            let every = || (0..size).flat_map(|y| (0..size).map(move |x| (x, y)));
            let all: i32 = every().map(|(x, y)| ink(x, y)).sum();
            let turned: i32 = every()
                .map(|(x, y)| (ink(x, y) - ink(size - 1 - x, size - 1 - y)).abs())
                .sum();
            turned * 50 / all
        };
        assert_eq!(otherwise(Icon::SatinColumn), 0);
        // Which tells it from the satin's zigzag and from the column by
        // the pen the pointer is, which bends the once.
        for other in [Icon::Satin, Icon::BendingColumn] {
            assert!(otherwise(other) >= 10, "{other:?}: {}", otherwise(other));
        }
    }

    #[test]
    fn an_icon_to_tint_is_white_where_it_has_ink() {
        let image = pixels(Icon::Save, 48).unwrap();
        assert!(
            image
                .pixels
                .iter()
                .all(|p| p.r() == p.a() && p.g() == p.a() && p.b() == p.a())
        );
        // The mark keeps its cloth's blue.
        let mark = pixels(Icon::Mark, 48).unwrap();
        let middle_left = mark.pixels[24 * 48 + 4];
        assert!(middle_left.b() > middle_left.r(), "{middle_left:?}");
    }

    #[test]
    fn a_drawing_from_elsewhere_is_one_that_can_be_painted_in_a_button() {
        let star = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="red" stroke-width="2">
            <path d="M12 3 L15 21 L3 9 H21 L9 21 Z"/></svg>"#;
        let drawing = Drawing::of(star).expect("a drawing");
        // The same text is the same drawing; another is another.
        assert_eq!(drawing, Drawing::of(star).unwrap());
        assert_ne!(drawing, Drawing::of(&star.replace("red", "blue")).unwrap());
        // It's white wherever it has ink, whatever its own colors: to tint.
        let image = drawn(star, 32, false, 2.0).unwrap();
        assert_eq!(image.size, [32, 32]);
        let inked: Vec<_> = image.pixels.iter().filter(|pixel| pixel.a() > 200).collect();
        assert!(
            !inked.is_empty()
                && inked
                    .iter()
                    .all(|pixel| pixel.r() == pixel.a() && pixel.g() == pixel.a())
        );
        // What isn't an SVG, has nothing in it, or is far taller than
        // it's wide isn't one.
        for wrong in [
            "",
            "not a drawing",
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"></svg>"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="90000"><rect width="1" height="90000"/></svg>"#,
        ] {
            assert_eq!(Drawing::of(wrong), None, "{wrong}");
        }
    }
}
