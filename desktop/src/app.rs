//! The window: its menu and bars, the start screen, the work area, the
//! gallery, and what each command does.

use crate::agents::{self, Agents};
use crate::annotate;
use crate::assistant::{Card, Laid, Wanted};
use crate::canvas::{self, Canvas, ClothView, NATURAL_CLOTH, Played, Seen};
use crate::clipboard::Clipboard;
use crate::cloth_menu::MenuAsk;
use crate::designs::{self, GetDesigns};
use crate::document::{self, DESIGN_EXTENSION, Document};
use crate::export;
use crate::extension_catalog;
use crate::extensions::{self, Extensions, How, Managed, NotAdded, Place};
use crate::fabric::Fabrics;
use crate::gallery::{Gallery, Outcome};
use crate::gantt::Gantt;
use crate::help::Help;
use crate::home::{self, Home, Which};
use crate::icons::{self, Icon};
use crate::issues::{self, Listed};
use crate::layers::Addition;
use crate::look::{self, LookMenu};
use crate::panels::{self, Panel, Panels};
use crate::pattern_editor;
use crate::photo;
use crate::player::{self, Player, Shows};
use crate::references;
use crate::selection_bar::{self, SelectionBar};
use crate::send;
use crate::settings::{Appearance, Dock, Settings};
use crate::settings_window::{self, Section, SettingsWindow};
use crate::shape_picker::{self, ShapeGallery};
use crate::shapes::{self, Source};
use crate::subject;
use crate::theme::{self, MEDIUM, SEMIBOLD};
use crate::thread_picker::{Answered, NewColor};
use crate::threads;
use crate::tools::{self, Asked, PenMark, RepeatWay, Tool, Tools};
use crate::unit::Unit;
use crate::update::{self, Updates};
use crate::widgets;
use crate::words::{Language, words};
use broidy_engine::geom::{FLATTEN_TOLERANCE, Point, Transform, pt};
use broidy_engine::io;
use broidy_engine::model::{Hoop, Join, MotifLayout, Object, ObjectId, OwnPattern, RunStitch, Stitch};
use broidy_engine::raster;
use eframe::egui::{self, Align, Key, KeyboardShortcut, Layout, Modifiers, Rect, Stroke, Ui, Vec2, vec2};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

/// Something the menus do: the File menu, and the View menu.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// A new design in the work area.
    New,
    /// Asks for a file, and opens it.
    Open,
    /// Opens this file.
    OpenFile(PathBuf),
    /// Asks for a drawing or a machine file, and adds it to the design
    /// that's showing: File › Import….
    Import,
    /// Shows the gallery, or leaves it.
    Gallery,
    /// Goes back to the start screen: the designs there are.
    Designs,
    /// Saves the design to its file, asking where the first time.
    Save,
    /// Saves it to a new file.
    SaveAs,
    /// Shows Export's window: the design that's showing written out
    /// as files for a machine, a picture or the drawing.
    Export,
    /// Shows the Send to Machine window, with the design that's
    /// showing in its list: sent over the network or onto a USB drive.
    Send,
    /// Shows the Print Template window for the design that's showing:
    /// a sheet to print at actual size, to place the hoop by. Not with
    /// nothing sewn.
    PrintTemplate,
    /// Prints the production worksheet of the design that's showing,
    /// the pages Export's worksheet PDF has: straight to the system's
    /// print panel where that asks first (a Mac's), and after the Print
    /// Worksheet window where it doesn't. Not with nothing sewn.
    PrintWorksheet,
    /// Goes back over the last change to the design that's showing.
    Undo,
    /// Makes the change last gone back over again.
    Redo,
    /// Takes what's picked out of the design that's showing, and has
    /// it on the clipboard to paste.
    Cut,
    /// Has what's picked there on the clipboard to paste, as a drawing.
    Copy,
    /// Adds what's on the clipboard to the design that's showing: what
    /// was copied or cut of a design here, or a drawing copied in
    /// another program.
    Paste,
    /// Pastes as Paste does, the middle of what's pasted at this place
    /// on the cloth, mm from the hoop's middle: the menu over the
    /// cloth's Paste, where it was opened.
    PasteAt(Point),
    /// Makes one group of what's picked in the design that's showing.
    Group,
    /// Lets what's picked there out of its groups.
    Ungroup,
    /// Makes the lettering picked there shapes like any other.
    CreateOutlines,
    /// Makes lettering again of the shapes picked there that were made
    /// of lettering.
    RestoreLettering,
    /// The cloth of the design that's showing a stop nearer, or a stop
    /// further off.
    ZoomIn,
    ZoomOut,
    /// Its hoop whole in the view.
    ZoomToFit,
    /// The cloth at the size it is: 100%.
    ActualSize,
    /// Shows a panel, or closes it.
    Panel(Panel),
    /// The Agent panel shown, its field with the keys for a message.
    AskAgent,
    /// Rules the grid on the cloth of the design that's showing, or
    /// takes it off.
    Grid,
    /// Shows the rulers along the work area, or hides them.
    Rulers,
    /// Shows the guides ruled across the cloth, or hides them: apart
    /// from the rulers.
    Guides,
    /// Takes the guides off the cloth of the design that's showing.
    ClearGuides,
    /// Shows a dot where the needle goes down at each stitch, or takes
    /// the dots off.
    NeedlePoints,
    /// Shows the way the needle goes without sewing, or hides it.
    JumpStitches,
    /// Draws thread as yarn, or as a line again.
    RealisticThread,
    /// Numbers the objects on the cloth in the order they're sewn, or
    /// takes the numbers off.
    SewingOrder,
    /// Draws a line round all the design sews, or takes it off.
    SewingArea,
    /// Shows where the design is heavy with thread, over its stitches,
    /// or takes that off.
    DensityHeatmap,
    /// Shows the Gantt chart under the cloth, or closes it.
    Gantt,
    /// Has the window fill the screen, or takes it back out of that.
    FullScreen,
    /// Looks for a newer version of the app now, and says what it
    /// finds.
    CheckForUpdates,
    /// Says what the app is: its version, whose it is.
    About,
    /// Shows what's new in this version of the app.
    WhatsNew,
    /// Begins a message to the people who make the app.
    ContactSupport,
    /// Shows the Settings window: what's set once for this computer.
    Settings,
    /// Runs an extension, by its folder's name, on the design that's
    /// showing: what it asks is asked first.
    Extension(String),
    /// Shows the folder the extensions are kept in.
    ExtensionsFolder,
    /// Asks for an extension where it is on the computer (its zip
    /// archive, or the `extension.json` in its folder), and adds it.
    AddExtension,
    /// Shows the window that lists the extensions there are.
    ManageExtensions,
    /// Shows that window at the extensions there are to download.
    GetExtensions,
    /// Quits the app: its window is asked to close, as its close button
    /// asks it, and the designs whose changes aren't saved are asked
    /// about first.
    Quit,
}

const NEW: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
/// The Settings window: the comma, as the systems have it.
pub const SETTINGS: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Comma);
const FULL_SCREEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F11);
const OPEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
/// Create Outlines, as drawing programs have it.
const CREATE_OUTLINES: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::O);
/// File › Import…: no other command's (I alone is the Eyedropper's).
const IMPORT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::I);
const SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
const SAVE_AS: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::S);
const EXPORT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::E);
/// File › Print › Worksheet…, as programs have Print.
const PRINT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::P);
const UNDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
const REDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z);
/// Paste, as the menu says it. (The key itself comes as what was
/// pasted, not as a key: see [`App::show`].)
pub(crate) const PASTE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::V);
/// And Cut and Copy, which come the same way.
pub(crate) const CUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::X);
pub(crate) const COPY: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::C);
/// The View menu's Ask Agent…: the Agent panel, to write in.
const ASK_AGENT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::K);
/// The View menu's Guides, as drawing programs have it: no other
/// command's.
const GUIDES: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Semicolon);

/// The zoom while it's being typed.
#[derive(Default)]
struct ZoomTyped {
    /// What the field has in it.
    text: String,
    /// It's being typed in: what's there is the person's, not the zoom.
    typing: bool,
    /// All of it is to be selected, once the button that chose the field
    /// is let go.
    select: bool,
}

/// What a picture to lay on the cloth is chosen among: the files the
/// engine reads as pictures.
const REFERENCE_EXTENSIONS: [&str; 5] = raster::FILE_EXTENSIONS;

/// Fits the hoop in the view, from the list of sizes and from the
/// View menu; and what else the View menu does to the zoom. (The keys
/// are the cloth's own to hear: see [`Canvas::show`].)
const FIT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Num0);
const ZOOM_IN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Plus);
const ZOOM_OUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Minus);
const ACTUAL_SIZE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Num1);

/// The zoom, to read and to type: a field with the percentage in it and,
/// joined to its right, an arrow that opens the sizes to choose from.
fn zoom_field(ui: &mut Ui, canvas: &mut Canvas, typed: &mut ZoomTyped) {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let (whole, _) = ui.allocate_exact_size(vec2(64.0, 22.0), egui::Sense::hover());
    let (field, arrow) = whole.split_left_right_at_x(whole.right() - 18.0);
    let corners = egui::CornerRadius::same(5);
    ui.painter().rect_filled(whole, corners, colors.field);

    if !typed.typing {
        typed.text = format!("{}%", canvas.percent());
    }
    let id = ui.scope_id().with("zoom");
    let within = egui::UiBuilder::new()
        .max_rect(field)
        .layout(Layout::left_to_right(Align::Center));
    // (A child of its own, for the field not to move where the next thing goes.)
    let mut inside = ui.new_child(within);
    // (No taller than its box, or its words sit low in it.)
    inside.spacing_mut().interact_size.y = field.height();
    let output = egui::TextEdit::singleline(&mut typed.text)
        .id(id)
        .font(theme::font(11.0, MEDIUM))
        .text_color(colors.text)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::symmetric(4, 0))
        .desired_width(field.width())
        .min_size(field.size())
        .align(egui::Align2::CENTER_CENTER)
        .show(&mut inside);
    let response = output.response.response.clone().on_hover_text(said.zoom);
    if response.gained_focus() {
        typed.typing = true;
        typed.select = true;
    }
    if typed.select && !ui.input(|input| input.pointer.any_down()) {
        // What's typed takes the place of what's there.
        let mut state = output.state;
        let all = egui::text_selection::CCursorRange::select_all_str(&typed.text);
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), id);
        typed.select = false;
        ui.ctx().request_repaint();
    }
    if response.lost_focus() {
        // Escape leaves the zoom as it was; anything else takes what was typed.
        let left = ui.input(|input| input.key_pressed(Key::Escape));
        if let Some(percent) = canvas::percent_typed(&typed.text)
            && !left
            && percent.round() as u32 != canvas.percent()
        {
            canvas.zoom_to(percent);
        }
        typed.typing = false;
        typed.select = false;
    }

    let sizes = ui.interact(arrow, id.with("sizes"), egui::Sense::click());
    sizes.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, said.zoom_sizes));
    if sizes.hovered() || sizes.is_pointer_button_down_on() {
        let right = egui::CornerRadius {
            nw: 0,
            sw: 0,
            ..corners
        };
        let ground = if sizes.is_pointer_button_down_on() {
            colors.pressed_fill()
        } else {
            colors.quiet_fill()
        };
        ui.painter().rect_filled(arrow, right, ground);
    }
    let line = Stroke::new(1.0, colors.divider);
    ui.painter().vline(arrow.left(), whole.y_range(), line);
    ui.painter().rect_stroke(whole, corners, line, egui::StrokeKind::Inside);
    if response.has_focus() {
        ui.painter().rect_stroke(
            whole,
            corners,
            Stroke::new(1.5, colors.accent),
            egui::StrokeKind::Inside,
        );
    }
    let picture = Rect::from_center_size(arrow.center(), Vec2::splat(10.0));
    icons::paint(ui.painter(), Icon::Opened, picture, colors.icon());

    egui::Popup::menu(&sizes)
        .anchor(whole)
        .align(egui::RectAlign::TOP_START)
        .gap(4.0)
        .show(|ui| {
            ui.set_min_width(132.0);
            for size in canvas::SIZES {
                if ui.button(format!("{size}%")).clicked() {
                    canvas.zoom_to(size as f32);
                }
            }
            ui.separator();
            let fit = egui::Button::new(said.fit_hoop).shortcut_text(ui.ctx().format_shortcut(&FIT));
            if ui.add(fit).clicked() {
                canvas.fit_hoop();
            }
        });
    sizes.on_hover_text(said.zoom_sizes);
}

/// The unit sizes are shown in, as a box to choose another from: what
/// follows a number in it, and an arrow that opens the units by name.
/// Gives the one chosen, when one is.
fn unit_box(ui: &mut Ui, unit: Unit) -> Option<Unit> {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let symbol = said.unit_symbol(unit);
    let name = widgets::fitted(ui, symbol, theme::font(11.0, MEDIUM), colors.text, 80.0);
    let (rect, response) = ui.allocate_exact_size(vec2(name.size().x + 29.0, 20.0), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, symbol));
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    if ui.is_rect_visible(rect) {
        let corners = egui::CornerRadius::same(5);
        ui.painter().rect_filled(rect, corners, colors.field);
        if response.is_pointer_button_down_on() || open {
            ui.painter().rect_filled(rect, corners, colors.pressed_fill());
        } else if response.hovered() {
            ui.painter().rect_filled(rect, corners, colors.quiet_fill());
        }
        let edge = if response.has_focus() {
            Stroke::new(1.5, colors.accent)
        } else {
            Stroke::new(1.0, colors.divider)
        };
        ui.painter().rect_stroke(rect, corners, edge, egui::StrokeKind::Inside);
        let at = egui::pos2(rect.left() + 8.0, rect.center().y - name.size().y / 2.0);
        ui.painter().galley(at, name, colors.text);
        let picture = Rect::from_center_size(egui::pos2(rect.right() - 11.0, rect.center().y), Vec2::splat(10.0));
        icons::paint(ui.painter(), Icon::Opened, picture, colors.icon());
    }
    let mut chosen = None;
    egui::Popup::menu(&response)
        .align(egui::RectAlign::TOP_START)
        .gap(4.0)
        .show(|ui| {
            for each in Unit::ALL {
                let named = egui::Button::new(said.unit_name(each)).selected(each == unit);
                if ui.add(named).clicked() {
                    chosen = Some(each);
                }
            }
        });
    response.on_hover_text(said.unit);
    chosen
}

/// The room the buttons at the right end of the work area's bar take:
/// the two that are always there, and the one to a newer version, when
/// there's one. (The buttons extensions have in the bar keep clear of it.)
const RIGHT_END: f32 = 84.0;
const UPDATE_ROOM: f32 = 150.0;
/// How tall the strip of tabs is.
const TAB_TALL: f32 = 30.0;
/// The dot on the tab of a design with changes that aren't saved, across.
const UNSAVED_DOT: f32 = 8.0;

/// Export's window, and the design it writes out.
struct Exporting {
    window: export::Window,
    of: Exported,
    /// Of each file the design can't be written as, why: said once
    /// the others are written.
    left_out: Vec<String>,
}

/// The design Export writes out: the one in a tab; or one read from
/// its file for this, which isn't open in any.
enum Exported {
    Tab(usize),
    Read(Box<Document>),
}

/// Something to tell the person, that waits for their OK.
/// What an agent has just done to a design, through the MCP server.
#[derive(Clone, Debug, PartialEq)]
struct AgentWork {
    /// The design's tab, where it was one design's.
    tab: Option<u64>,
    /// The part of the design that was changed, mm: none, where it's
    /// the design as a whole, or nothing of it.
    area: Option<broidy_engine::geom::Rect>,
    /// The tool that was called: not known until its call is over.
    tool: String,
    /// When, by the window's clock: not known until it's next drawn.
    since: Option<f64>,
    /// A design was written since the last call that's over.
    written: bool,
}

/// How long what an agent has just done is shown on the cloth, in seconds.
const AGENT_SHOWN: f64 = 2.5;

/// The part of a design that a change is to: the box round the objects
/// that are new or other than they were; or, with none, round those
/// that are gone. None, where the objects are as they were.
fn touched(
    was: &broidy_engine::model::Design,
    now: &broidy_engine::model::Design,
) -> Option<broidy_engine::geom::Rect> {
    use broidy_engine::geom::Rect;
    let round = |objects: &mut dyn Iterator<Item = &Object>| {
        let all = objects.fold(Rect::EMPTY, |all, object| all.union(object.bounds()));
        (!all.is_empty()).then_some(all)
    };
    let other = |object: &&Object| !was.objects.iter().any(|before| before == *object);
    let gone = |object: &&Object| !now.objects.iter().any(|after| after.id == object.id);
    round(&mut now.objects.iter().filter(other)).or_else(|| round(&mut was.objects.iter().filter(gone)))
}

struct Notice {
    title: String,
    lines: Vec<String>,
}

/// A file that's being read, to open: apart from the window, which one
/// that's slow to come (kept somewhere else, and fetched when it's
/// read) would hold up until it was all there.
struct Opening {
    file: PathBuf,
    /// The file's bytes, once they're read, or why there are none.
    read: Receiver<std::io::Result<Vec<u8>>>,
}

/// How long a file that's asked for is waited for before the window
/// goes on without it: one that's on the computer is read well within
/// it, and is opened as it's asked for.
const SOON: Duration = Duration::from_millis(200);

/// Where the menu bar is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuBar {
    /// In the window, under its title: Windows and Linux.
    InWindow,
    /// The system's own, along the top of the screen: the Mac. The app
    /// is told its commands with [`App::run`].
    Systems,
}

/// A design open in the work area, with where its cloth was left.
struct Tab {
    /// What tells it from every other there has been, wherever it
    /// stands among the rest.
    id: u64,
    document: Document,
    canvas: Canvas,
    /// The player, while it's open on the design.
    player: Option<Player>,
    /// The pattern it's the drawing of, where it's no design but a
    /// pattern drawn on the cloth: saved, it's kept as the pattern.
    pattern: Option<PatternTab>,
}

/// A pattern drawn on the cloth, in a tab of its own: whose it is, and
/// how its drawing there stands to the pattern.
#[derive(Clone, Debug)]
struct PatternTab {
    /// The tab of the design it was begun in, which it's kept in (and
    /// with the app's own, for every design: there alone, once that
    /// tab is closed).
    owner: u64,
    /// The pattern of that design's own it's kept in place of. None:
    /// it's one more, until it's kept once.
    was: Option<String>,
    name: String,
    folder: String,
    tile: Option<(f64, f64)>,
    layout: Option<MotifLayout>,
    /// What's sewn with it once it's kept, where it's one more.
    targets: Vec<ObjectId>,
    /// How many times the pattern's size it's drawn, to be drawn at a
    /// size the tools are for.
    by: f64,
    /// Where the pattern's own corner is on the cloth. None, of one
    /// with nothing drawn yet: it's from the corner of what's drawn.
    origin: Option<Point>,
}

/// How much of the hoop's narrower side a pattern's drawing takes, and
/// how many patterns tall the hoop is taken to be for one not begun.
const PATTERN_TAKES: f64 = 0.6;
const PATTERN_ROOM: f64 = 12.0;

impl Tab {
    fn of(document: Document) -> Tab {
        static LAST: AtomicU64 = AtomicU64::new(0);
        Tab {
            id: LAST.fetch_add(1, Ordering::Relaxed) + 1,
            document,
            canvas: Canvas::default(),
            player: None,
            pattern: None,
        }
    }

    /// What its design goes by, for an agent to say which.
    fn goes_by(&self) -> String {
        format!("design-{}", self.id)
    }
}

pub struct App {
    /// The designs that are open, each in a tab: never none.
    tabs: Vec<Tab>,
    /// The tab that's showing.
    current: usize,
    /// How many new designs have been made, to tell them apart by name.
    made: usize,
    /// The tab that's showing is to be scrolled into view among the rest.
    reveal_tab: bool,
    /// The tab that's held, to be dragged to another place among the
    /// rest: where it is now.
    tab_held: Option<usize>,
    /// The gallery, while it's showing in place of the work area.
    gallery: Option<Gallery>,
    /// The start screen, the designs there are; and whether it's
    /// showing, in place of the work area: it is as the app starts.
    home: Home,
    at_home: bool,
    /// The one tab there is wasn't asked for: it's there for there
    /// never to be none. It's the new design once one's asked for, and
    /// gone once a file is opened.
    spare: bool,
    /// The design that was in the work area last, for the start screen
    /// to say which.
    last_shown: Option<Which>,
    /// Whether there's a newer version of the app to get.
    pub updates: Updates,
    /// How the newer version was started, once this one was asked to
    /// close for it.
    restarting: Option<crate::install::Restart>,
    /// What an update left has been seen to, as the window was first
    /// drawn ([`App::settle_update`]); and this version, a newer one
    /// given up on before it said it started, is closing for the one
    /// before, put back.
    update_settled: bool,
    giving_way: bool,
    /// The Settings window, while it's open; and whether the language
    /// was set in it since that was last asked (see
    /// [`App::speaks_anew`]).
    settings_window: Option<SettingsWindow>,
    spoke_anew: bool,
    /// What the Help menu has up; and where this version's notes are
    /// read from.
    help: Help,
    pub notes_source: update::Source,
    /// The MCP server, an agent's way to the designs that are open.
    pub agents: Agents,
    /// What plays a lesson in the window, and the lesson that's open.
    pub(crate) teacher: crate::teacher::Teacher,
    /// The lessons that are kept, to open again from their cards in the
    /// chat: in the app's own folder, beside the settings.
    pub(crate) lessons: crate::lessons::Lessons,
    /// How a lesson is rehearsed out of sight before it's shown.
    pub rehearsal: crate::rehearsal::Means,
    /// How a lesson is made a video, out of sight (see [`crate::film`]);
    /// and what asks where to save one, starting in the folder given and
    /// offering the name given, as an MP4 where one can be made (true):
    /// the system's own dialog.
    pub film: crate::film::Means,
    pub video_file: fn(Option<&Path>, &str, bool) -> Option<PathBuf>,
    pub settings: Settings,
    /// What takes a design's file away when it's deleted from the
    /// start screen: into the system's Trash.
    pub discards: fn(&Path) -> Result<(), String>,
    /// Export's window, while it's open, and the design it writes;
    /// and what asks for the folder its files go in, starting in the
    /// one given: the system's own dialog.
    export: Option<Exporting>,
    pub export_folder: fn(Option<&Path>) -> Option<PathBuf>,
    /// What asks where to keep a zip archive of everything, starting in
    /// the folder given and offering the name given: the system's own
    /// dialog.
    pub export_archive: fn(Option<&Path>, &str) -> Option<PathBuf>,
    /// What asks for the file File › Import adds to the design that's
    /// showing, starting in the folder given: the system's own dialog.
    pub import_file: fn(Option<&Path>) -> Option<PathBuf>,
    /// The Send to Machine window, while it's open; and what designs
    /// are sent with: the computer's network and drives.
    send: Option<send::Window>,
    pub send_means: send::Means,
    /// The Print Template window, while it's open, with the tab of the
    /// design it's of; and what asks where to save its sheet, starting
    /// in the folder given and offering the name given: the system's
    /// own dialog.
    template: Option<(crate::template::Window, usize)>,
    pub template_file: fn(Option<&Path>, &str) -> Option<PathBuf>,
    /// What prints a template's sheet, a PDF of one page or of several,
    /// called by the name given (see [`crate::printing`]): whether it
    /// was printed (not, where it was given up in the system's print
    /// panel), or why it couldn't be.
    pub template_print: fn(&[u8], &str) -> Result<bool, String>,
    /// The Print Worksheet window, while it's open, with the tab of the
    /// design it's of; and what prints a worksheet, a PDF of as many
    /// pages as it has, called by the name given (see
    /// [`crate::printing`]), as `template_print` does.
    worksheet: Option<(crate::worksheet::Window, usize)>,
    pub worksheet_print: fn(&[u8], &str) -> Result<bool, String>,
    /// The system's printing asks itself what's printed and where, as
    /// the Mac's print panel does: the worksheet goes straight to it.
    /// Where it doesn't (Linux's `lp` prints at once), the Print
    /// Worksheet window says first what's to be printed.
    pub printing_asks: bool,
    notice: Option<Notice>,
    /// The files asked for that are still being read, to open.
    opening: Vec<Opening>,
    /// What an agent has just done to a design, to show on its cloth;
    /// and how many of the agents' calls that's from.
    agent_work: Option<AgentWork>,
    calls_seen: usize,
    /// The tab being closed with changes that aren't saved, while it's
    /// asked whether to save them; or, while the app's being quit, the
    /// one being asked about.
    leaving: Option<usize>,
    /// While the app's being quit, and the designs with changes that
    /// aren't saved are asked about one after another: the tabs (by
    /// what tells each from the rest) whose changes were let go, Don't
    /// save answered. None: it isn't being quit.
    quitting: Option<Vec<u64>>,
    /// The color of one's own being asked for, while it is.
    new_color: Option<NewColor>,
    /// The gallery of shapes, while one is being chosen in it.
    shape_gallery: Option<ShapeGallery>,
    /// The gallery of shapes is up for the window a pattern is drawn
    /// in, which is out of sight meanwhile: the shape chosen is what
    /// the pattern begins from, and isn't added to the design.
    shapes_for_pattern: bool,
    /// Where the catalog of shapes is read from.
    pub shape_source: Source,
    /// Where Paste takes a drawing copied in another program from: the
    /// system's clipboard.
    pub clipboard: Clipboard,
    /// The extensions: those there are, and the one that's running;
    /// and what shows their folder, in the system's file manager.
    pub extensions: Extensions,
    pub reveals: fn(&Path) -> Result<(), String>,
    /// What asks for an extension to add: the system's own dialog.
    pub adds_extension: fn() -> Option<PathBuf>,
    /// Where the extensions there are to download are read from.
    pub extensions_source: extension_catalog::Source,
    /// The window of the designs there are to download, while it's
    /// open; and where their catalog is read from.
    get_designs: Option<GetDesigns>,
    pub designs_source: designs::Source,
    menu_bar: MenuBar,
    /// The window's title as it was last set.
    titled: String,
    /// How wide what the foot says of the design was when last drawn,
    /// to set it in the middle.
    said_wide: f32,
    /// The zoom as it's being typed in the foot.
    zoom_typed: ZoomTyped,
    /// The tools, and the one in hand.
    pub tools: Tools,
    /// How the design is shown on the cloth.
    pub view: ClothView,
    /// What comes up from the eye in the foot: how the cloth is looked
    /// at.
    look_menu: LookMenu,
    /// The Gantt chart under the cloth, while it's shown.
    pub gantt: Gantt,
    /// The color of the cloth being asked for, while it is.
    fabric_color: Option<NewColor>,
    /// A picture's file opened, being set to be sewn as a photo or made
    /// shapes.
    photo: Option<photo::Converter>,
    /// How a picture's subject is found there, for its background to be
    /// removed: the system's way, or a model downloaded.
    pub subjects: subject::Means,
    /// The weaves a design is previewed on, as pictures.
    fabrics: Fabrics,
    /// The window can draw thread as yarn.
    yarn: bool,
    /// The clean view is on: the cloth without the tools or the
    /// panels, which are back as they were once it's off.
    pub clean: bool,
    /// It was the player's own button that turned it on: it's off
    /// again once the player is closed.
    clean_for_player: bool,
    /// What the player shows besides the stitches.
    pub player_shows: Shows,
    /// The bar for what the arrow has picked, and what's open of it.
    selection_bar: SelectionBar,
    /// Whether the Repeat tool's Distance is moving the reflections
    /// picked: tried out, to be one change once it's let go.
    reflecting: bool,
    /// The panels of the work area: the layers, and the sequence.
    pub panels: Panels,
    /// The finding of what's likely to go wrong when the design that's
    /// showing is sewn; and the list of it, while it's open.
    issue_check: issues::Check,
    listing_issues: bool,
    /// In that list, the ignored ones are shown after the rest.
    showing_ignored: bool,
    /// The comments put on the cloth for the agent, of every design
    /// open, in the order they were put: those that went with the
    /// message the agent is at work on first, then those waiting.
    comments: Vec<annotate::Comment>,
    /// The tool that was in hand as Annotate was turned on: another
    /// taken turns it off.
    annotating_with: Option<Tool>,
}

impl App {
    /// The app as it starts: on the start screen, the designs there are.
    pub fn new(ctx: &egui::Context, settings: Settings, menu_bar: MenuBar) -> App {
        theme::apply(ctx);
        // The keys that would resize the whole window's contents zoom
        // the cloth instead.
        ctx.options_mut(|options| options.zoom_with_keyboard = false);
        // Two clicks are a double click as far apart as the systems
        // have them by default: half a second, not egui's three tenths.
        ctx.options_mut(|options| options.input_options.max_double_click_delay = 0.5);
        let mut settings = settings;
        let agents = Agents::new(ctx, &mut settings);
        let subjects = subject::Means::of(&settings);
        let lessons_folder = settings.folder().map(|folder| folder.join("lessons"));
        let mut app = App {
            tabs: Vec::new(),
            current: 0,
            made: 0,
            reveal_tab: false,
            tab_held: None,
            gallery: None,
            home: Home::new(ctx),
            at_home: true,
            spare: true,
            last_shown: settings.recent.first().cloned().map(Which::File),
            updates: Updates::default(),
            restarting: None,
            update_settled: false,
            giving_way: false,
            settings_window: None,
            spoke_anew: false,
            help: Help::default(),
            notes_source: update::Source::default(),
            agents,
            teacher: crate::teacher::Teacher::new(ctx),
            lessons: crate::lessons::Lessons::kept_in(lessons_folder),
            rehearsal: crate::rehearsal::Means::default(),
            film: crate::film::Means::default(),
            video_file: filming::video_asked,
            settings,
            discards: to_trash,
            export: None,
            export_folder: folder_asked,
            export_archive: archive_asked,
            import_file: import_asked,
            send: None,
            send_means: send::Means::default(),
            template: None,
            template_file: template_asked,
            template_print: crate::printing::print_template,
            worksheet: None,
            worksheet_print: crate::printing::print_pages,
            printing_asks: crate::printing::ASKS,
            notice: None,
            opening: Vec::new(),
            agent_work: None,
            calls_seen: 0,
            leaving: None,
            quitting: None,
            new_color: None,
            shape_gallery: None,
            shapes_for_pattern: false,
            shape_source: Source::default(),
            clipboard: Clipboard::default(),
            extensions: Extensions::default(),
            reveals: extensions::reveal,
            adds_extension: extensions::asked_for,
            extensions_source: extension_catalog::Source::default(),
            get_designs: None,
            designs_source: designs::Source::default(),
            menu_bar,
            titled: String::new(),
            said_wide: 0.0,
            zoom_typed: ZoomTyped::default(),
            tools: Tools::default(),
            view: ClothView::default(),
            look_menu: LookMenu::default(),
            gantt: Gantt::default(),
            fabric_color: None,
            photo: None,
            subjects,
            fabrics: Fabrics::default(),
            yarn: false,
            player_shows: Shows::default(),
            selection_bar: SelectionBar::default(),
            reflecting: false,
            panels: Panels::default(),
            issue_check: issues::Check::default(),
            listing_issues: false,
            showing_ignored: false,
            clean: false,
            clean_for_player: false,
            comments: Vec::new(),
            annotating_with: None,
        };
        // (As the computer is, the window is already: what it's in
        // says which that is.)
        if app.settings.appearance != Appearance::System || app.settings.interface_size() != 100 {
            app.look_as_set(ctx);
        }
        app.new_design();
        app.spare = true;
        // What an update keeps across the restart for the newer version
        // is kept in the app's own folder, beside the settings; and the
        // designs it kept as the app closed for this version are open.
        app.updates.means.marks = (app.settings.folder()).map(|folder| crate::install::Marks(folder.join("update")));
        app.updates.downloads = app.settings.downloads_updates_by_themselves();
        app.reopen_kept();
        app
    }

    /// Has the window light or dark, and its contents as large, as
    /// the settings say.
    fn look_as_set(&self, ctx: &egui::Context) {
        ctx.set_theme(match self.settings.appearance {
            Appearance::System => egui::ThemePreference::System,
            Appearance::Light => egui::ThemePreference::Light,
            Appearance::Dark => egui::ThemePreference::Dark,
        });
        let size = f32::from(self.settings.interface_size()) / 100.0;
        if (ctx.zoom_factor() - size).abs() > 0.001 {
            ctx.set_zoom_factor(size);
        }
    }

    /// The part of the Settings window that's showing, while it's open.
    pub fn settings_shown(&self) -> Option<Section> {
        self.settings_window.as_ref().map(SettingsWindow::section)
    }

    /// Shows the Settings window at one of its parts.
    pub fn show_settings(&mut self, section: Section) {
        self.settings_window = Some(SettingsWindow::at(section));
    }

    /// Whether the window of the designs there are to download is open.
    pub fn getting_designs(&self) -> bool {
        self.get_designs.is_some()
    }

    /// Shows the designs there are to download, their catalog asked
    /// for.
    pub fn show_designs(&mut self, ctx: &egui::Context) {
        self.get_designs = Some(GetDesigns::asking(&self.designs_source, ctx));
    }

    /// The window of the designs there are to download, while it's
    /// open: one downloaded is among the start screen's from then on,
    /// and one opened from it is opened in the work area.
    fn tend_designs(&mut self, ctx: &egui::Context) {
        let Some(window) = &mut self.get_designs else {
            return;
        };
        let unit = self.settings.unit;
        match window.show(ctx, &mut self.settings, &self.designs_source, unit) {
            designs::Outcome::Stay => {}
            designs::Outcome::Close => self.get_designs = None,
            designs::Outcome::Open(file) => {
                self.get_designs = None;
                self.run(Command::OpenFile(file), ctx);
            }
        }
    }

    /// Whether the language was set since this was last asked: what
    /// says things once (the system's menu bar) is to say them again.
    pub fn speaks_anew(&mut self) -> bool {
        std::mem::take(&mut self.spoke_anew)
    }

    /// The Settings window, while it's open, and what it asks of the
    /// app.
    fn tend_settings(&mut self, ctx: &egui::Context) {
        let Some(window) = &mut self.settings_window else {
            return;
        };
        let shown = settings_window::Shown {
            server: self.agents.state(),
            address: self.agents.address(),
            rulers: !self.settings.rulers_hidden,
            hoop: self.tabs[self.current].document.design.hoop,
        };
        let (asked, done) = window.show(ctx, &mut self.settings, &shown);
        if done {
            self.settings_window = None;
        }
        for asked in asked {
            match asked {
                settings_window::Asked::Run(command) => self.run(command, ctx),
                settings_window::Asked::Speak => {
                    Language::chosen(self.settings.language.as_deref()).speak();
                    // (Its writing's font ahead of the others', in the
                    // windows there are.)
                    crate::script_fonts::give(ctx);
                    self.spoke_anew = true;
                }
                settings_window::Asked::Look => self.look_as_set(ctx),
                settings_window::Asked::Ai(true) => self.settings.turns_ai(false),
                settings_window::Asked::Ai(false) => self.turn_ai_off(),
                settings_window::Asked::Server(on) => self.agents.turn(on, &mut self.settings),
                // (Its own window, in place of this one.)
                settings_window::Asked::Connect => {
                    self.settings_window = None;
                    self.agents.open();
                }
            }
        }
    }

    /// Puts everything for AI agents away: the agent at work stopped,
    /// its panel closed, the MCP server off, and their buttons out of
    /// the tools' bar.
    fn turn_ai_off(&mut self) {
        self.panels.assistant.stop_all();
        self.comments.clear();
        self.settings.closes_panel(Panel::Assistant.name(), true);
        self.agents.turn(false, &mut self.settings);
        self.settings.turns_ai(true);
    }

    /// The start screen, with the design that's picked there.
    pub fn home(&self) -> &Home {
        &self.home
    }

    /// The design in the tab that's showing.
    pub fn document(&self) -> &Document {
        &self.tabs[self.current].document
    }

    /// The words being typed onto the cloth of the tab that's showing,
    /// while some are: what they are so far, where the caret stands
    /// among them and where what's chosen of them was begun (how many
    /// characters come before each: the same, with none chosen).
    pub fn typing(&self) -> Option<(String, usize, usize)> {
        self.tabs[self.current].canvas.work.typed()
    }

    /// The box round the words being typed onto the cloth of the tab
    /// that's showing, while some are: its corners on the cloth, from
    /// over where the first line starts round the way a clock's hands
    /// go; and where the caret stands, from its foot to its head.
    pub fn typing_box(&self) -> Option<([Point; 4], [Point; 2])> {
        self.tabs[self.current].canvas.typed_in()
    }

    /// The copies being drawn out with the Repeat tool on the cloth of
    /// the tab that's showing, while some are: how many, and how many
    /// stitches they are.
    pub fn repeating(&self) -> Option<(usize, usize)> {
        let tab = &self.tabs[self.current];
        tab.canvas.repeat_said(&tab.document)
    }

    /// What's measured on the cloth of the tab that's showing, with the
    /// measure tool: none, until something is.
    pub fn measured(&self) -> Option<broidy_engine::model::Measure> {
        self.tabs[self.current].canvas.work.measured()
    }

    /// The player, while it's open on the design that's showing.
    pub fn player(&self) -> Option<&Player> {
        self.tabs[self.current].player.as_ref()
    }

    /// Opens the player on the design that's showing: it sews it from
    /// the first stitch. Nothing's picked or drawn while it's open. Or,
    /// open, closes it.
    pub fn toggle_player(&mut self) {
        if self.tabs[self.current].player.is_some() {
            self.close_player();
            return;
        }
        let tab = &mut self.tabs[self.current];
        tab.document.select(&[]);
        self.tools.take(Tool::Select);
        // (It's stitches it sews: shapes have none to show.)
        if self.view == ClothView::Shapes {
            self.view = ClothView::Thread;
        }
        tab.player = Some(Player::open(tab.document.stats.stitches));
    }

    /// Closes the player on the design that's showing. The tools and
    /// the panels are back, where it was its own button that hid them.
    fn close_player(&mut self) {
        self.tabs[self.current].player = None;
        self.players_panels_are_back();
    }

    /// A player is gone: where it was its button that turned the clean
    /// view on, the clean view is off again.
    fn players_panels_are_back(&mut self) {
        if std::mem::take(&mut self.clean_for_player) {
            self.clean = false;
        }
    }

    /// Hides the tools and the panels for the player, or brings them
    /// back: the clean view, turned on or off by the player's button.
    /// Turned on by it, it's off again once the player is closed; on
    /// already, it's left as it is then.
    fn toggle_players_panels(&mut self) {
        self.clean = !self.clean;
        self.clean_for_player = self.clean;
    }

    /// Which nodes of the object picked are picked on the cloth of the
    /// tab that's showing, with Nodes in hand: where each is along the
    /// outline, the one whose handles show first.
    pub fn nodes_picked(&self) -> Vec<usize> {
        self.tabs[self.current].canvas.nodes_picked()
    }

    /// Which guide line of the Flow Run in hand is picked on the cloth
    /// of the tab that's showing, while its guides are edited.
    pub fn guide_picked(&self) -> Option<usize> {
        let tab = &self.tabs[self.current];
        tab.canvas.guide_picked(&tab.document)
    }

    /// The design that's showing has guides ruled across its cloth.
    pub fn has_guides(&self) -> bool {
        self.at_work() && !self.tabs[self.current].document.design.view.ruled.is_empty()
    }

    /// The guide the pointer holds on the cloth of the tab that's
    /// showing, dragged out of a ruler or taken with the arrow, where
    /// it has it: none, with none held, or with it over a ruler.
    pub fn ruling(&self) -> Option<broidy_engine::model::Ruled> {
        self.tabs[self.current].canvas.ruling()
    }

    /// The room on the screen the cloth of the tab that's showing has,
    /// as it was last drawn: the work area, less the rulers.
    pub fn cloth_room(&self) -> egui::Rect {
        self.tabs[self.current].canvas.view
    }

    /// Where on the screen a place on the cloth of the tab that's
    /// showing is: millimetres from the hoop's middle.
    pub fn on_screen(&self, at: Point) -> egui::Pos2 {
        (self.tabs[self.current].canvas).on_screen(vec2(at.x as f32, at.y as f32))
    }

    /// The families the Lettering panel's list of fonts shows each in
    /// the font itself, as it was last drawn: none, while it's shut.
    pub fn fonts_in_their_own(&self) -> Vec<String> {
        self.panels.lettering.fonts_in_their_own()
    }

    /// The lettering as the fonts' window has it set, while it's open.
    pub fn fonts_browsed(&self) -> Option<broidy_engine::model::Lettering> {
        self.panels.lettering.fonts_browsed().cloned()
    }

    /// The fonts the fonts' window finds missing letters of the words
    /// tried there, each with the letters it's missing: none, with the
    /// window shut, or until that's found for the words as they are.
    pub fn fonts_lacking(&mut self) -> Option<Vec<(String, Vec<String>)>> {
        self.panels.lettering.fonts_lacking()
    }

    /// The words the fonts' window pictures: how many points of the
    /// screen to the millimetre, and the box round the words, mm.
    pub fn fonts_previewed(&self) -> Option<(f64, broidy_engine::geom::Rect)> {
        self.panels.lettering.fonts_previewed()
    }

    /// The lines that say what's being moved on the cloth is in line
    /// with, in the tab that's showing: each from end to end, mm.
    pub fn lined_up(&self) -> Vec<(Point, Point)> {
        self.tabs[self.current].canvas.lined_up()
    }

    /// The lines that say what the pointer with a shape tool in hand is
    /// in line with, on the cloth of the tab that's showing: each from
    /// a point of another object to where the pointer is taken to be.
    pub fn in_line(&self) -> Vec<(Point, Point)> {
        self.tabs[self.current].canvas.in_line()
    }

    /// Where the scissors in hand show they'd cut, on the cloth of the
    /// tab that's showing: the object, the point, and of a satin column
    /// between two sides the line across it, from one side to the other.
    pub fn scissors_shown(&self) -> Option<(ObjectId, Point, Option<[Point; 2]>)> {
        self.tabs[self.current].canvas.scissors_shown()
    }

    /// What a press where the pointer is would add to the points the
    /// Pen, Curvature or Satin Column is placing, shown on the cloth of
    /// the tab that's showing before it's pressed: none, with nothing
    /// placed yet, the pointer where a press places no point (bar the
    /// first, where it closes a line) or off the cloth, or another tool.
    pub fn pen_onward(&self) -> Option<broidy_engine::geom::Path> {
        self.tabs[self.current].canvas.onward()
    }

    /// Whether the pointer is drawn as a pen, its tip where the pointer
    /// is: with the Pen, Curvature or Satin Column in hand over the
    /// cloth of the tab that's showing.
    pub fn pen_pointer(&self) -> bool {
        self.tabs[self.current].canvas.pen_pointer()
    }

    /// The tool whose own figure is by the pen the pointer is drawn as,
    /// over the cloth of the tab that's showing: Curvature or Satin
    /// Column. None with the Pen, whose pen is alone, with another tool
    /// in hand, or with the pointer elsewhere.
    pub fn pen_figure(&self) -> Option<Tool> {
        self.tabs[self.current].canvas.pen_figure(self.tools.in_hand())
    }

    /// The mark by the pen the pointer is drawn as, over the cloth of the
    /// tab that's showing, that says what a press there would do where
    /// it would place no point: close the line, end it, take it up
    /// again, or make the point a corner or smooth. None where a press
    /// places a point, with another tool in hand, or with the pointer
    /// elsewhere.
    pub fn pen_mark(&self) -> Option<PenMark> {
        self.tabs[self.current].canvas.pen_mark()
    }

    /// The point what's picked turns about, shown on the cloth of the
    /// tab that's showing with the Rotate tool in hand: none with
    /// another tool, nothing picked, or all of it locked.
    pub fn rotate_point(&self) -> Option<Point> {
        let tab = &self.tabs[self.current];
        tab.canvas.turn_point(&tab.document, self.tools.in_hand())
    }

    /// How far round, in degrees the way a clock's hands go (the other
    /// way with a minus, to a half turn), the Rotate tool has what's
    /// picked while it's held and dragged: in eighths of a turn with
    /// Shift held.
    pub fn turning(&self) -> Option<f64> {
        self.tabs[self.current].canvas.work.turned_by()
    }

    /// What's said beside the pointer while the Rotate tool turns
    /// what's picked, on the cloth of the tab that's showing: how far.
    pub fn turn_said(&self) -> Option<String> {
        self.tabs[self.current].canvas.turn_said()
    }

    /// Whether the plus is beside the pointer while the Rotate tool
    /// turns what's picked, Option (Alt) held: a copy is what's turned.
    pub fn turns_a_copy(&self) -> bool {
        self.tabs[self.current].canvas.turns_a_copy()
    }

    /// The shape tool whose figure is shown beside the pointer over
    /// the cloth of the tab that's showing: none, with another tool in
    /// hand or the pointer elsewhere.
    pub fn pointer_figure(&self) -> Option<Tool> {
        self.tabs[self.current].canvas.pointer_figure(self.tools.in_hand())
    }

    /// The zoom of the tab that's showing, as a percentage of the real size.
    pub fn zoom_percent(&self) -> u32 {
        self.tabs[self.current].canvas.percent()
    }

    /// The names on the tabs, left to right.
    pub fn tab_names(&self) -> Vec<String> {
        self.tabs.iter().map(|tab| tab.document.title()).collect()
    }

    /// Which tab is showing, counted from 0.
    pub fn current_tab(&self) -> usize {
        self.current
    }

    /// Shows another tab.
    pub fn show_tab(&mut self, tab: usize) {
        if tab < self.tabs.len() {
            self.current = tab;
            self.reveal_tab = true;
        }
    }

    /// Puts a tab at another place among the rest, counted from 0 as
    /// they'll stand: the one showing stays showing.
    pub fn move_tab(&mut self, from: usize, to: usize) {
        if from == to || from.max(to) >= self.tabs.len() {
            return;
        }
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        // (Where each of the rest is, once it's gone from one place to
        // the other.)
        let moved = |at: usize| match at {
            at if at == from => to,
            at if from < at && at <= to => at - 1,
            at if to <= at && at < from => at + 1,
            at => at,
        };
        (self.current, self.leaving) = (moved(self.current), self.leaving.map(moved));
        self.reveal_tab = true;
    }

    /// Whether a panel is shown: not closed in the View menu. (Where
    /// it's docked, floating or put away is another matter.)
    pub fn panel_shown(&self, panel: Panel) -> bool {
        // (The agent's isn't, while the AI features are off.)
        let off = panel == Panel::Assistant && self.settings.ai_off;
        !off && !self.settings.is_closed(panel.name())
    }

    /// Shows a panel that's closed, and closes one that's shown. The
    /// agent's, shown, turns the AI features on again where they were
    /// off, and has the keys for a message.
    fn toggle_panel(&mut self, panel: Panel) {
        if self.panel_shown(panel) {
            self.settings.closes_panel(panel.name(), true);
            return;
        }
        if panel == Panel::Assistant {
            self.settings.turns_ai(false);
            self.panels.assistant.focus();
        }
        self.panels.bring(panel, &mut self.settings);
        (self.clean, self.clean_for_player) = (false, false);
    }

    /// Ask Agent…: the Agent panel shown wherever it is (opened out
    /// where it's folded, taken out where the panels are put away, the
    /// clean view left), its field with the keys for a message. With no
    /// agent set up, the panel shows how one is.
    fn ask_agent(&mut self, ctx: &egui::Context) {
        if !self.can_ask_agent(ctx) || self.asks_on_bar() {
            return;
        }
        self.panels.bring(Panel::Assistant, &mut self.settings);
        (self.clean, self.clean_for_player) = (false, false);
        self.panels.assistant.focus();
        ctx.request_repaint();
    }

    /// Has the Agent panel know how the MCP server is, takes what the
    /// agent at work has done since the last drawing, and does what the
    /// panel asks of the app.
    fn tend_assistant(&mut self, ctx: &egui::Context) {
        // (What it asked as it was last drawn comes first: the server
        // it asked for is running by the time it looks for it.)
        self.give_assistant(ctx);
        self.panels.assistant.address = self.agents.address();
        self.panels.assistant.server_failed = match self.agents.state() {
            agents::State::Failed(why) => Some(why),
            _ => None,
        };
        // What it tells an agent with a message: the objects picked on
        // the design in front, by their names.
        let picked = match self.at_work() {
            true => {
                let document = &self.tabs[self.current].document;
                (document.selection().iter())
                    .filter_map(|id| document.design.object(*id))
                    .map(|object| match object.name.is_empty() {
                        true => format!("object {}", object.id.0),
                        false => format!("\"{}\" (object {})", object.name, object.id.0),
                    })
                    .collect()
            }
            false => Vec::new(),
        };
        self.panels.assistant.sees(self.lesson_seen(), picked);
        self.panels.assistant.menus_in_window = self.menu_bar == MenuBar::InWindow;
        // And the design itself, as the teacher is told of it.
        let tab = self.at_work().then(|| &self.tabs[self.current]);
        let key = tab.map(|tab| (tab.id, tab.document.changes(), tab.document.title()));
        self.panels.assistant.sees_design(key, || match tab {
            Some(tab) => crate::tutor::design_note(&tab.document.title(), &tab.goes_by(), &tab.document.design),
            None => String::new(),
        });
        // How each lesson's card in the chat stands.
        let showing = self.teacher.lesson.as_ref().and_then(|lesson| lesson.id.clone());
        let cards = (self.panels.assistant.carded().into_iter())
            .map(|id| {
                let stands = match (showing.as_deref() == Some(id.as_str()), self.lessons.steps(&id)) {
                    (true, _) => Card::Showing,
                    (false, Some(steps)) => Card::Kept(steps),
                    (false, None) => Card::Gone,
                };
                (id, stands)
            })
            .collect();
        self.panels.assistant.cards_are(cards);
        self.agents.teaching(self.panels.assistant.teaching());
        self.panels.assistant.tend(ctx, &mut self.settings);
        self.give_assistant(ctx);
        self.tend_comments();
    }

    /// The comments on the cloth: those that went with a message are
    /// gone once the agent's done with it, and those of a design that's
    /// closed with it. The Agent panel is told those that wait, to list
    /// them, and what the agent is to be told of them with the next.
    fn tend_comments(&mut self) {
        if !self.panels.assistant.glance().0 {
            self.comments.retain(|comment| comment.sent.is_none());
        }
        // (A design that's no longer showing leaves off: what was being
        // written on it is kept.)
        for (at, tab) in self.tabs.iter_mut().enumerate() {
            if at != self.current && tab.canvas.noting() {
                tab.canvas.set_noting(false, 0, Vec::new());
                for made in tab.canvas.noted() {
                    let design = &tab.document.design;
                    (self.comments).push(annotate::Comment::new(made.text, tab.id, made.mark, made.on, design));
                }
            }
        }
        let tabs = &self.tabs;
        (self.comments).retain(|comment| tabs.iter().any(|tab| tab.id == comment.tab));
        let waiting = annotate::waiting(&self.comments);
        let designs: Vec<annotate::Where> = (self.tabs.iter())
            .map(|tab| annotate::Where {
                tab: tab.id,
                goes_by: tab.goes_by(),
                title: tab.document.title(),
                design: &tab.document.design,
            })
            .collect();
        let told = annotate::told(&waiting, &designs);
        let listed = (waiting.iter())
            .map(|(number, comment)| (*number, comment.text.clone()))
            .collect();
        self.panels.assistant.comments_are(listed, told);
    }

    /// Does what the Agent panel asks of the app.
    fn give_assistant(&mut self, ctx: &egui::Context) {
        let said = words();
        for wanted in self.panels.assistant.wanted() {
            match wanted {
                // (For as long as the app runs: whether it's on when
                // the app is opened stays as it was set.)
                Wanted::Server => {
                    self.agents.lend(&mut self.settings);
                    ctx.request_repaint();
                }
                // The pictures attached to a message: laid on the
                // design that's showing, each one change, for the
                // agent to look at and draw over.
                Wanted::Lay(files) => {
                    let tab = &mut self.tabs[self.current];
                    let (design, title) = (tab.goes_by(), tab.document.title());
                    let laid = (files.iter())
                        .map(|file| {
                            let name =
                                (file.file_stem()).map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
                            std::fs::read(file)
                                .map_err(|why| why.to_string())
                                .and_then(|bytes| tab.document.add_reference(&name, bytes))
                                .map(|reference| Laid {
                                    design: design.clone(),
                                    title: title.clone(),
                                    reference: reference.0,
                                    name,
                                })
                                .map_err(|why| (name_of(file), why))
                        })
                        .collect();
                    self.spare = false;
                    self.panels.assistant.laid(laid);
                    ctx.request_repaint();
                }
                // Everything for AI agents is put away: the agent at
                // work stopped, its panel closed, the MCP server off,
                // and their buttons out of the tools' bar. It's said
                // how they're turned on again.
                Wanted::TurnOff => {
                    self.turn_ai_off();
                    self.notice = Some(Notice {
                        title: said.assistant.off_title.to_string(),
                        lines: vec![said.assistant.off_about.to_string()],
                    });
                }
                // The first so many comments that waited went with the
                // message just sent, numbered as they were: faded on
                // the cloth until the agent's done.
                Wanted::CommentsSent(sent) => {
                    let waiting = (self.comments.iter_mut()).filter(|comment| comment.sent.is_none());
                    for (number, comment) in waiting.take(sent).enumerate() {
                        comment.sent = Some(number + 1);
                    }
                    ctx.request_repaint();
                }
                // One that waits taken away, by its number.
                Wanted::Reopen(id) => {
                    self.reopen_lesson(&id);
                    ctx.request_repaint();
                }
                Wanted::Film(id) => {
                    self.video_of_kept_lesson(ctx, &id);
                    ctx.request_repaint();
                }
                Wanted::Uncomment(number) => {
                    let at = (self.comments.iter().enumerate())
                        .filter(|(_, comment)| comment.sent.is_none())
                        .nth(number.saturating_sub(1))
                        .map(|(at, _)| at);
                    if let Some(at) = at {
                        self.comments.remove(at);
                    }
                    ctx.request_repaint();
                }
            }
        }
    }

    /// Which of the panels are shown, in their order.
    /// Whether the Edit menu's Group has a group to make: of what's
    /// picked in the design that's showing, in the work area, with
    /// nothing waiting for an answer over it.
    pub fn can_group(&self, ctx: &egui::Context) -> bool {
        self.edits(ctx) && self.document().can_group()
    }

    /// Whether its Ungroup has one to let go.
    pub fn can_ungroup(&self, ctx: &egui::Context) -> bool {
        self.edits(ctx) && self.document().can_ungroup()
    }

    /// Whether its Create Outlines has lettering picked to make shapes
    /// of.
    pub fn can_create_outlines(&self, ctx: &egui::Context) -> bool {
        self.edits(ctx) && self.document().can_create_outlines()
    }

    /// Whether its Restore Lettering has a shape picked that was made
    /// of lettering, in a font there is here.
    pub fn can_restore_lettering(&self, ctx: &egui::Context) -> bool {
        self.edits(ctx) && self.document().can_restore_lettering()
    }

    /// Whether the key that pastes is the design's: there's one to
    /// change, and no field is being typed in, whose key it is then.
    pub fn can_paste(&self, ctx: &egui::Context) -> bool {
        self.edits(ctx) && ctx.memory(|memory| memory.focused().is_none())
    }

    /// Whether the keys that copy and cut are the design's: there's one
    /// to change with an object picked in it, and no field is being
    /// typed in, whose keys they are then.
    pub fn can_copy(&self, ctx: &egui::Context) -> bool {
        self.can_paste(ctx) && !self.tabs[self.current].document.selection().is_empty()
    }

    /// Has what's picked in the design that's showing on the clipboard,
    /// as a drawing; `cut`: and takes it out of the design. Where the
    /// clipboard won't take it, that's said, and nothing's taken out.
    fn copy(&mut self, cut: bool) {
        let document = &mut self.tabs[self.current].document;
        let Some(copied) = document.copied() else {
            return;
        };
        if !self.clipboard.copy(&copied) {
            self.notice = Some(Notice {
                title: words().couldnt_copy.to_string(),
                lines: Vec::new(),
            });
            return;
        }
        if cut {
            document.cut();
        }
    }

    /// Pastes what's on the clipboard into the design that's showing,
    /// with the arrow in hand for what came, all of it picked: what was
    /// copied or cut of a design here, as it was; or a drawing copied
    /// in another program, of which it says what was left out. Or says
    /// that there was nothing to paste, or why it couldn't be. With a
    /// place on the cloth (`at`, mm), the middle of what came is there.
    fn paste(&mut self, at: Option<Point>) {
        let said = words();
        let Some(drawing) = self.clipboard.drawing() else {
            self.notice = Some(Notice {
                title: said.nothing_to_paste.to_string(),
                lines: vec![said.no_drawing_copied.to_string()],
            });
            return;
        };
        match self.tabs[self.current].document.paste_at(&drawing, at) {
            Ok(notes) => {
                self.tools.take(Tool::Select);
                if !notes.is_empty() {
                    self.notice = Some(Notice {
                        title: said.pasted_with_notes.to_string(),
                        lines: notes,
                    });
                }
            }
            Err(why) => {
                self.notice = Some(Notice {
                    title: said.couldnt_paste.to_string(),
                    lines: vec![why],
                });
            }
        }
    }

    /// Whether the Edit menu has a design to change: the one showing
    /// in the work area, with nothing waiting for an answer over it.
    fn edits(&self, ctx: &egui::Context) -> bool {
        self.at_work() && ctx.memory(|memory| memory.top_modal_layer().is_none())
    }

    /// Whether the rulers are shown along the work area.
    pub fn rulers_shown(&self) -> bool {
        !self.settings.rulers_hidden
    }

    /// Whether the guides ruled across the cloth are shown.
    pub fn guides_shown(&self) -> bool {
        !self.settings.guides_hidden
    }

    /// Where on the screen all the design sews is, in the design
    /// that's showing: the embroidery's area. None, with nothing sewn.
    pub fn sewn_area_on_screen(&self) -> Option<egui::Rect> {
        let tab = &self.tabs[self.current];
        tab.canvas.sewn_area(&tab.document)
    }

    /// The shapes whose own line the cloth shows round what's picked,
    /// in the design that's showing: each with the box round it, mm.
    pub fn shape_lines_shown(&self) -> Vec<(ObjectId, broidy_engine::geom::Rect)> {
        let tab = &self.tabs[self.current];
        (tab.canvas.shape_lines(&tab.document))
            .map(|flat| (flat.object, flat.bounds))
            .collect()
    }

    /// Where the columns of the satin picked meet, on the cloth of the
    /// design that's showing, to drag: whose they are, and each join's
    /// two ends with whether it's set by hand. None, where none show.
    pub fn satin_joins_shown(&self) -> Option<(ObjectId, Vec<(Join, bool)>)> {
        let tab = &self.tabs[self.current];
        tab.canvas.joins_shown(&tab.document, self.tools.in_hand())
    }

    /// The join picked by a click on it, or a drag of it, of those that
    /// show (see [`App::satin_joins_shown`]): its place among them. None,
    /// with none picked.
    pub fn satin_join_picked(&self) -> Option<usize> {
        let tab = &self.tabs[self.current];
        (tab.canvas.join_picked(&tab.document, self.tools.in_hand())).map(|(_, _, which)| which)
    }

    /// Where the handle is that an eye picked is made to look by, on
    /// the cloth of the design that's showing (of a pair of eyes, its
    /// left eye's). None, with none.
    pub fn gaze_handle(&self) -> Option<Point> {
        self.gaze_handles().first().copied()
    }

    /// Where the handles are that the eye or the pair of eyes picked is
    /// made to look by, on the cloth of the design that's showing: an
    /// eye's one; a pair's two (since 0.4.0), its left eye's first.
    pub fn gaze_handles(&self) -> Vec<Point> {
        let tab = &self.tabs[self.current];
        (tab.canvas.gaze_handles(&tab.document, self.tools.in_hand()).into_iter())
            .map(|(_, _, handle)| handle)
            .collect()
    }

    /// What's said beside the pointer while the handle an eye picked is
    /// made to look by is dragged (since 0.3.16): where it looks, as the
    /// Stitch panel's Look across and Look down say it. None, but while
    /// it's dragged.
    pub fn gaze_said(&self) -> Option<String> {
        let tab = &self.tabs[self.current];
        tab.canvas.gaze_said(&tab.document, self.tools.in_hand())
    }

    /// The balls in the corners of what's picked, on the cloth of the
    /// design that's showing: where each is, and the radius its corner
    /// is rounded by (none, of a sharp one).
    pub fn corner_balls(&self) -> Vec<(Point, f64)> {
        let tab = &self.tabs[self.current];
        (tab.canvas.corner_balls(&tab.document, self.tools.in_hand()).iter())
            .map(|(_, corner, at)| (*at, corner.radius))
            .collect()
    }

    /// The radius the corners are being rounded to by the ball that's
    /// held, mm. None, with none held.
    pub fn cornering(&self) -> Option<f64> {
        self.tabs[self.current].canvas.cornering()
    }

    /// What's said beside the pointer while a ball in a corner is
    /// dragged: the radius, and whether that corner is rounded alone.
    /// None, with none held.
    pub fn corner_said(&self) -> Option<String> {
        self.tabs[self.current].canvas.corner_said(self.settings.unit)
    }

    /// The handles of the flower picked that show on the cloth of the
    /// design that's showing (since 0.3.16): which each is, and where it
    /// is, mm from the hoop's middle. None, with no flower picked, or one
    /// too small on the screen for them.
    pub fn flower_handles(&self) -> Vec<(broidy_engine::model::FlowerHandle, Point)> {
        let tab = &self.tabs[self.current];
        tab.canvas.flower_handles(&tab.document, self.tools.in_hand())
    }

    /// The petal of the flower picked that the Stitch panel sets by
    /// itself, outlined on the cloth of the design that's showing (since
    /// 0.4.0): its object. None, with none outlined.
    pub fn petal_outlined(&self) -> Option<ObjectId> {
        let tab = &self.tabs[self.current];
        tab.canvas.petal_outlined(&tab.document, self.tools.in_hand())
    }

    /// What's said beside the pointer over a handle of the flower picked,
    /// or while one's dragged: what it sets, and, dragged, what to. None,
    /// over none.
    pub fn flower_handle_said(&self) -> Option<String> {
        let tab = &self.tabs[self.current];
        (tab.canvas).flower_said(&tab.document, self.tools.in_hand(), self.settings.unit)
    }

    /// Whether the nodes of the outline of the object picked show on
    /// the cloth of the tab that's showing.
    pub fn shows_nodes(&self) -> bool {
        self.tabs[self.current].canvas.shows_nodes()
    }

    /// The object whose stitches are being set by hand on the cloth of
    /// the tab that's showing, with the needle points of it that show
    /// there, mm from the hoop's middle. None, while none is.
    pub fn stitches_shown(&self) -> Option<(ObjectId, Vec<Point>)> {
        self.tabs[self.current].canvas.stitches_shown()
    }

    /// Where the needle points picked are, mm from the hoop's middle,
    /// while an object's stitches are set by hand on the cloth of the
    /// tab that's showing: the one last pressed first. None, with none
    /// picked.
    pub fn needle_points_picked(&self) -> Vec<Point> {
        self.tabs[self.current].canvas.stitches_picked()
    }

    /// The objects whose own line the cloth shows dashed, in the design
    /// that's showing: each with how many lines its path is of and how
    /// many points it goes through.
    pub fn own_lines_shown(&self) -> Vec<(ObjectId, usize, usize)> {
        let tab = &self.tabs[self.current];
        (tab.canvas.own_lines(&tab.document, self.tools.in_hand()).iter())
            .map(|(id, own)| (*id, own.lines.len(), own.points.len()))
            .collect()
    }

    /// The lettering whose satin's path the cloth shows, in the design
    /// that's showing: each with how many columns it's sewn as and how
    /// many lines are drawn across them.
    pub fn satin_paths_shown(&self) -> Vec<(ObjectId, usize, usize)> {
        let tab = &self.tabs[self.current];
        (tab.canvas.satin_paths(&tab.document, self.tools.in_hand()).iter())
            .map(|(id, path)| (*id, path.len(), path.iter().map(|column| column.across.len()).sum()))
            .collect()
    }

    /// Whether the grid is ruled on the cloth of the design that's
    /// showing. None, where no design is showing.
    pub fn grid_shown(&self) -> Option<bool> {
        self.at_work().then(|| self.tabs[self.current].document.has_grid())
    }

    /// How much thread the density heatmap last drawn has on the square
    /// millimetre a point of the cloth is in, mm; and on the heaviest
    /// square of all, if anything's sewn.
    pub fn density_at(&self, at: Point) -> f64 {
        self.tabs[self.current].canvas.heat.at(at)
    }

    pub fn density_heaviest(&self) -> Option<(Point, f64)> {
        self.tabs[self.current].canvas.heat.heaviest()
    }

    /// How long a side of that map's squares is, mm; and where on the
    /// screen the mark round its heaviest place is, while it's shown.
    pub fn density_side(&self) -> Option<f64> {
        self.tabs[self.current].canvas.heat.side()
    }

    pub fn density_mark_on_screen(&self) -> Option<egui::Pos2> {
        self.tabs[self.current].canvas.heat.mark_shown()
    }

    /// Where the density heatmap's legend is on the screen, while it's
    /// shown.
    pub fn density_legend_on_screen(&self) -> Option<egui::Rect> {
        self.tabs[self.current].canvas.heat.legend_shown()
    }

    /// Whether the objects on the cloth have their numbers in the
    /// sewing order over them.
    pub fn sewing_order_shown(&self) -> bool {
        self.settings.look.sewing_order
    }

    /// The comments put on the cloth for the agent, of every design
    /// open: those that went with the message it's at work on, then
    /// those that wait for the next.
    pub fn comments(&self) -> &[annotate::Comment] {
        &self.comments
    }

    /// Whether View › Ask Agent… (and its keys) has the Agent panel to
    /// bring: in the work area, with nothing waiting for an answer over
    /// it, and the AI features on (View › Agent turns them on again).
    pub fn can_ask_agent(&self, ctx: &egui::Context) -> bool {
        self.edits(ctx) && !self.settings.ai_off
    }

    pub fn panels_shown(&self) -> [bool; Panel::ALL.len()] {
        Panel::ALL.map(|panel| self.panel_shown(panel))
    }

    /// A new design as the settings have new designs: made for the
    /// machine they're made for, if one is, in the hoop they're in.
    fn new_document(&self, name: &str) -> Document {
        let machine = self.settings.new_designs_machine();
        Document::new_for(name, machine.as_ref(), self.settings.new_designs_hoop())
    }

    /// A new design in a tab of its own: "Untitled", and from the second
    /// on "Untitled 2", "Untitled 3".
    fn new_design(&mut self) {
        self.made += 1;
        let name = match self.made {
            1 => words().untitled.to_string(),
            n => format!("{} {n}", words().untitled),
        };
        let document = self.new_document(&name);
        self.tabs.push(Tab::of(document));
        self.show_tab(self.tabs.len() - 1);
        self.spare = false;
    }

    /// Opens a pattern on the cloth, in a tab of its own, to be drawn
    /// with the tools: each of its lines an object (a line, in a
    /// running stitch), many times its size, in the middle of the hoop;
    /// all of them picked, with the nodes' tool in hand. Saved there,
    /// it's kept as the pattern ([`App::keep_drawn_pattern`]).
    fn draw_pattern(&mut self, draft: pattern_editor::Draft) {
        let owner = self.tabs[self.current].id;
        let pattern = draft.pattern;
        let mut design = self.new_document(&words().pattern_tab(&pattern.name)).design;
        let hoop = design.hoop.width.min(design.hoop.height);
        let lines: Vec<Point> = (pattern.figure.flatten(FLATTEN_TOLERANCE).into_iter())
            .flat_map(|line| line.points)
            .collect();
        let (by, origin) = if lines.is_empty() {
            (hoop / PATTERN_ROOM, None)
        } else {
            let bounds = broidy_engine::geom::Rect::of(&lines);
            let by = PATTERN_TAKES * hoop / bounds.width().max(bounds.height()).max(0.1);
            let middle = bounds.center();
            (by, Some(pt(-middle.x * by, -middle.y * by)))
        };
        let thread = self.tools.thread();
        let mut ids = Vec::new();
        for line in &pattern.figure.subpaths {
            let at = origin.unwrap_or(Point::ZERO);
            let path = broidy_engine::geom::Path {
                subpaths: vec![line.clone()],
            }
            .transformed(Transform::scale(by, by))
            .transformed(Transform::translate(at));
            ids.push(design.add(Object::new(path, Stitch::Run(RunStitch::default()), thread)));
        }
        let mut tab = Tab::of(Document::drawing(design));
        tab.document.select(&ids);
        tab.pattern = Some(PatternTab {
            owner,
            was: draft.was,
            name: pattern.name,
            folder: pattern.folder,
            tile: pattern.tile,
            layout: pattern.layout,
            targets: draft.targets,
            by,
            origin,
        });
        self.tabs.push(tab);
        self.show_tab(self.tabs.len() - 1);
        self.spare = false;
        self.tools.take(if ids.is_empty() { Tool::Pen } else { Tool::Nodes });
    }

    /// Whether the tab that's showing is a pattern's drawing, not a
    /// design: Save there keeps the pattern, and asks for no file.
    pub fn drawing_pattern(&self) -> bool {
        self.tabs[self.current].pattern.is_some()
    }

    /// Whether the window a pattern is drawn in is open.
    pub fn editing_pattern(&self) -> bool {
        self.panels.stitch.editing_pattern()
    }

    /// The patterns kept for every design.
    pub fn kept_patterns(&self) -> &[OwnPattern] {
        &self.settings.patterns
    }

    /// Keeps the pattern drawn in the tab that's showing: every line of
    /// what's drawn there, in the order it's sewn, at the pattern's own
    /// size. In the design it was begun in (in place of the pattern it
    /// was, wherever that's used; or one more, what was picked then
    /// sewn with it) and with the app's own, for every design; with
    /// those alone, where that design's tab is closed. False, and it's
    /// said, where nothing is drawn.
    fn keep_drawn_pattern(&mut self) -> bool {
        self.finish_work(self.current);
        let Some(link) = self.tabs[self.current].pattern.clone() else {
            return false;
        };
        let design = &self.tabs[self.current].document.design;
        let paths: Vec<&broidy_engine::geom::Path> = design.objects.iter().map(|object| &object.path).collect();
        let figure = match link.origin {
            // (As it stood to its own corner, so its copies are as far
            // from it as they were.)
            Some(origin) => OwnPattern::figure_of(paths.iter().copied(), 1.0).map(|_| {
                broidy_engine::geom::Path {
                    subpaths: (paths.iter())
                        .flat_map(|path| path.subpaths.iter())
                        .filter(|line| !line.segments.is_empty())
                        .cloned()
                        .collect(),
                }
                .transformed(Transform::translate(pt(-origin.x, -origin.y)))
                .transformed(Transform::scale(1.0 / link.by, 1.0 / link.by))
            }),
            None => OwnPattern::figure_of(paths.iter().copied(), 1.0 / link.by),
        };
        let pattern = figure.map(|figure| OwnPattern {
            name: link.name.clone(),
            folder: link.folder.clone(),
            figure,
            tile: link.tile,
            layout: link.layout,
        });
        let Some(pattern) = pattern.filter(OwnPattern::is_drawn) else {
            self.notice = Some(Notice {
                title: self.tabs[self.current].document.title(),
                lines: vec![words().pattern_nothing_drawn.to_string()],
            });
            return false;
        };
        let was = link.was.as_deref();
        let kept = (self.tabs.iter_mut())
            .find(|tab| tab.id == link.owner)
            .and_then(|owner| {
                let name = owner.document.keep_pattern_for(was, pattern.clone(), &link.targets)?;
                owner.document.design.own_pattern(&name).cloned()
            })
            .unwrap_or(pattern);
        self.settings.keep_pattern(was, kept.clone());
        let tab = &mut self.tabs[self.current];
        tab.document.kept_as(&words().pattern_tab(&kept.name));
        if let Some(link) = &mut tab.pattern {
            link.was = Some(kept.name.clone());
            link.name = kept.name;
        }
        true
    }

    /// Closes a tab. One with changes that aren't saved is shown, and
    /// it's asked first whether to save them.
    pub fn close_tab(&mut self, tab: usize) {
        if tab >= self.tabs.len() {
            return;
        }
        // (It's the person's own design that's closed, and asked about:
        // never the copy a lesson in Split is shown on.)
        self.theirs_in_front();
        // (What's being placed or typed there is a change too: asked
        // about, not closed away.)
        self.finish_work(tab);
        if self.tabs[tab].document.unsaved() {
            self.show_tab(tab);
            self.leaving = Some(tab);
        } else {
            self.drop_tab(tab);
        }
    }

    /// Heeds the window being asked to close, which is the app quit: by
    /// its close button, by the system (the window closed, on Windows
    /// and Linux) or by the Mac's Quit, which asks it so. With designs
    /// whose changes aren't saved it's kept open, and they're asked
    /// about one after another, each shown as it's asked about, as a
    /// tab closed is (the one being asked about already, first); with
    /// none, it closes. Whatever window is open stays as it was, the
    /// question over it. (Heard before each drawing, and while nothing
    /// is drawn, the window down in the Dock or the taskbar: it's
    /// brought back up then, for the question to be seen.)
    pub fn heed_close(&mut self, ctx: &egui::Context) {
        // (Closed for the newer version, which has been started; or, the
        // newer version given up on, for the one before, put back.)
        if !ctx.input(|input| input.viewport().close_requested()) || self.restarting.is_some() || self.giving_way {
            return;
        }
        let let_go = self.quitting.take().unwrap_or_default();
        // (The designs asked about are the person's own: never the copy
        // a lesson in Split is shown on.)
        self.theirs_in_front();
        // (What's being placed or typed is a change too, as it is for a
        // tab closed.)
        for tab in 0..self.tabs.len() {
            self.finish_work(tab);
        }
        let Some(tab) = self.leaving.or_else(|| self.unsaved_left(&let_go)) else {
            return;
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        if ctx.input(|input| input.viewport().minimized == Some(true)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        }
        self.quitting = Some(let_go);
        self.show_tab(tab);
        self.leaving = Some(tab);
    }

    /// The first tab whose changes aren't saved, of those whose changes
    /// weren't let go.
    fn unsaved_left(&self, let_go: &[u64]) -> Option<usize> {
        (self.tabs.iter()).position(|tab| tab.document.unsaved() && !let_go.contains(&tab.id))
    }

    /// Goes on quitting the app, where it's being quit: the next design
    /// whose changes aren't saved is shown and asked about; with none
    /// left, the window's asked to close again, and closes.
    fn quit_on(&mut self, ctx: &egui::Context) {
        let Some(let_go) = &self.quitting else {
            return;
        };
        match self.unsaved_left(let_go) {
            Some(tab) => {
                self.show_tab(tab);
                self.leaving = Some(tab);
            }
            None => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }

    /// The name of the design it's being asked whether to save, while
    /// it's asked.
    pub fn asking_to_save(&self) -> Option<String> {
        let tab = self.tabs.get(self.leaving?)?;
        Some(tab.document.title())
    }

    /// Deletes one of the start screen's designs, which was asked and
    /// answered there. One kept in a file: the file goes to the
    /// system's Trash, it's no longer among the files opened lately,
    /// and where it's open its tab is closed; if the file couldn't be
    /// taken away that's said, and it stays. One that has no file yet:
    /// its tab is closed, and that's the end of it.
    fn delete_design(&mut self, which: Which) {
        let gone: Vec<usize> = match &which {
            Which::Tab(tab) => (self.tabs.get(*tab))
                .filter(|tab| tab.document.source.is_none())
                .map(|_| *tab)
                .into_iter()
                .collect(),
            Which::File(file) => {
                if let Err(why) = (self.discards)(file) {
                    self.notice = Some(Notice {
                        title: words().couldnt_delete.to_string(),
                        lines: vec![why],
                    });
                    return;
                }
                self.settings.forget(file);
                (self.tabs.iter().enumerate())
                    .filter(|(_, tab)| tab.document.source.as_deref() == Some(file.as_path()))
                    .map(|(i, _)| i)
                    .collect()
            }
        };
        if self.last_shown.as_ref() == Some(&which) {
            self.last_shown = None;
        }
        // (From the last, so the others keep their places.)
        for tab in gone.into_iter().rev() {
            if self.leaving == Some(tab) {
                self.leaving = None;
            }
            // (The design left in the place of the last one taken is
            // one nobody asked for.)
            let only = self.tabs.len() == 1;
            self.drop_tab(tab);
            self.spare |= only;
        }
    }

    /// Takes a tab away, whatever's in it. The last one taken leaves a
    /// new design in its place.
    fn drop_tab(&mut self, tab: usize) {
        // (Its player goes with it.)
        if self.tabs.remove(tab).player.is_some() {
            self.players_panels_are_back();
        }
        if self.tabs.is_empty() {
            self.made = 0;
            self.new_design();
        } else if tab < self.current || self.current == self.tabs.len() {
            // The one showing stays showing; closed itself, its
            // neighbour takes its place.
            self.current -= 1;
        }
        self.reveal_tab = true;
    }

    /// Answers what the MCP server asks of the designs that are open,
    /// for an agent: which there are, one as it is, and what an agent
    /// made of one, which is one change of the design's to go back
    /// over. (Asked from the server's own threads, which wait: this is
    /// where the designs are.)
    pub fn answer_agents(&mut self) {
        use agents::What;
        let mut asked = false;
        while let Some(what) = self.agents.asked() {
            asked = true;
            let found = |tabs: &[Tab], id: &str| tabs.iter().position(|tab| tab.goes_by() == id);
            // (Whoever asked may have stopped waiting: nothing to do
            // about it here.)
            match what {
                What::Designs(answer) => {
                    let in_front = self.at_work().then_some(self.current);
                    let listed = |(place, tab): (usize, &Tab)| broidy_mcp::Listed {
                        id: tab.goes_by(),
                        name: tab.document.title(),
                        in_front: in_front == Some(place),
                        objects: tab.document.design.objects.len(),
                        hoop: (tab.document.design.hoop.width, tab.document.design.hoop.height),
                    };
                    let _ = answer.send(self.tabs.iter().enumerate().map(listed).collect());
                }
                What::Revision(id, answer) => {
                    let tab = found(&self.tabs, &id).map(|place| &self.tabs[place]);
                    let _ = answer.send(tab.map(|tab| self.agents.revision(tab.id, &tab.document.design)));
                }
                What::Read(id, answer) => {
                    let tab = found(&self.tabs, &id).map(|place| &self.tabs[place]);
                    let read = tab.map(|tab| {
                        let design = tab.document.design.clone();
                        let revision = self.agents.revision(tab.id, &design);
                        (design, revision)
                    });
                    let _ = answer.send(read);
                }
                What::Write(id, design, answer) => {
                    let place = found(&self.tabs, &id);
                    if let Some(place) = place {
                        let tab = self.tabs[place].id;
                        let document = &mut self.tabs[place].document;
                        if document.design != *design {
                            // (What of it is changed shows on the cloth.)
                            self.agent_work = Some(AgentWork {
                                tab: Some(tab),
                                area: touched(&document.design, &design),
                                tool: String::new(),
                                since: None,
                                written: true,
                            });
                            document.change(|was| {
                                *was = *design;
                                Some(())
                            });
                            // (It's a design someone drew in now.)
                            self.spare = false;
                        }
                    }
                    let _ = answer.send(place.is_some());
                }
                What::Create(design, answer) => {
                    // Beside the rest, without leaving the one that's
                    // showing; but for the one that was only there for
                    // there to be one, whose place it takes.
                    let tab = Tab::of(Document::of(*design));
                    let id = tab.goes_by();
                    self.tabs.push(tab);
                    if std::mem::take(&mut self.spare) {
                        self.tabs.remove(0);
                        (self.made, self.current) = (0, 0);
                    }
                    self.reveal_tab = true;
                    let _ = answer.send(id);
                }
                What::Undo(id, answer) => {
                    let document = found(&self.tabs, &id).map(|place| &mut self.tabs[place].document);
                    let _ = answer.send(document.map(Document::undo));
                }
                What::Redo(id, answer) => {
                    let document = found(&self.tabs, &id).map(|place| &mut self.tabs[place].document);
                    let _ = answer.send(document.map(Document::redo));
                }
                What::Picked(id, answer) => {
                    let document = found(&self.tabs, &id).map(|place| &self.tabs[place].document);
                    let _ = answer.send(document.map(|document| document.selection().to_vec()));
                }
                What::Shapes(answer) => {
                    let downloaded = &self.settings.downloaded_shapes;
                    let _ = answer.send(downloaded.iter().map(shapes::DownloadedShape::catalog).collect());
                }
                // A lesson, and what the window has: the teacher's.
                What::Teach(lesson, panels, answer) => self.taught(lesson, panels, answer),
                What::Offer(task, answer) => {
                    let _ = answer.send(self.panels.assistant.offer(&task));
                }
                What::Guide(topic, answer) => self.guided(topic, answer),
                What::Drawing(asked, picture, teachers, answer) => {
                    let _ = answer.send(self.shapes_of(&asked, picture, teachers));
                }
                What::Pick(id, ids, answer) => {
                    let document = found(&self.tabs, &id).map(|place| &mut self.tabs[place].document);
                    let _ = answer.send(document.map(|document| document.select(&ids)).is_some());
                }
                What::Open(file, bytes, answer) => {
                    // Beside the rest, like one that's started; one
                    // that's open already is that one. What couldn't
                    // be read is said to whoever asked, not here.
                    let open = (self.tabs.iter()).position(|tab| tab.document.source.as_deref() == Some(&*file));
                    let opened = match open {
                        Some(place) => Ok((self.tabs[place].goes_by(), Vec::new())),
                        None => {
                            Document::open_for(&file, bytes, &self.machines_hoops()).map(|(document, mut notes)| {
                                notes.extend(fonts_missing(&document));
                                let tab = Tab::of(document);
                                let id = tab.goes_by();
                                self.tabs.push(tab);
                                if std::mem::take(&mut self.spare) {
                                    self.tabs.remove(0);
                                    (self.made, self.current) = (0, 0);
                                }
                                self.reveal_tab = true;
                                (id, notes)
                            })
                        }
                    };
                    if opened.is_ok() {
                        self.settings.opened(&file);
                    }
                    let _ = answer.send(opened);
                }
                What::Save(id, to, answer) => {
                    let saved = found(&self.tabs, &id).map(|place| {
                        let document = &mut self.tabs[place].document;
                        let file = to
                            .or_else(|| document.file.clone())
                            .ok_or("It has no file yet: say where to keep it, with `path`.")?;
                        document.save(&file)?;
                        Ok(file)
                    });
                    if let Some(Ok(file)) = &saved {
                        self.settings.opened(file);
                    }
                    let _ = answer.send(saved);
                }
            }
        }
        if asked {
            let tabs: Vec<u64> = self.tabs.iter().map(|tab| tab.id).collect();
            self.agents.keep_only(&tabs);
        }
        // A call that's over says which tool it was: of what was just
        // written, or, with nothing written, of the design it names
        // (or of none: then it's shown on the one that's showing).
        let (calls, _) = self.agents.counts();
        if calls != std::mem::replace(&mut self.calls_seen, calls)
            && let Some(call) = self.agents.calls().into_iter().next()
        {
            match &mut self.agent_work {
                Some(work) if work.written => (work.tool, work.since, work.written) = (call.tool, None, false),
                _ => {
                    let named = |tab: &&Tab| Some(tab.document.title()) == call.design;
                    self.agent_work = Some(AgentWork {
                        tab: self.tabs.iter().find(named).map(|tab| tab.id),
                        area: None,
                        tool: call.tool,
                        since: None,
                        written: false,
                    });
                }
            }
        }
    }

    /// What's shown on the cloth of the design that's showing while an
    /// agent is at work: what it's just done there, for a moment; and
    /// while the Agent panel's is at it with nothing just done, that
    /// it's working, on the whole of the hoop.
    fn agent_at_work(&mut self, ctx: &egui::Context) -> Option<canvas::AtWork> {
        use crate::assistant_words::Doing;
        let said = &words().assistant;
        let now = ctx.input(|input| input.time);
        if let Some(work) = &mut self.agent_work {
            let since = *work.since.get_or_insert(now);
            if now - since >= AGENT_SHOWN {
                self.agent_work = None;
            }
        }
        let here = self.tabs[self.current].id;
        match &self.agent_work {
            Some(work) if work.tab.is_none_or(|tab| tab == here) => Some(canvas::AtWork {
                area: work.area,
                doing: said.doing(Doing::with(&work.tool)),
            }),
            Some(_) => None,
            None => (self.panels.assistant.glance().0).then(|| canvas::AtWork {
                area: None,
                doing: said.doing(Doing::Working),
            }),
        }
    }

    /// Where on the screen an agent is shown at work, and what it's
    /// said to be doing, in the design that's showing: none, with no
    /// agent at it.
    pub fn agent_shown(&mut self, ctx: &egui::Context) -> Option<(egui::Rect, &'static str)> {
        let at_work = self.agent_at_work(ctx)?;
        let tab = &self.tabs[self.current];
        let hoop = &tab.document.design.hoop;
        let hoop = vec2(hoop.width as f32, hoop.height as f32);
        Some((tab.canvas.agent_area(at_work, hoop), at_work.doing))
    }

    /// Whether the gallery is showing.
    pub fn in_gallery(&self) -> bool {
        self.gallery.is_some()
    }

    /// Whether it's the start screen that's in place of the work area:
    /// the designs there are. (The gallery may be showing over it.)
    pub fn at_home(&self) -> bool {
        self.at_home
    }

    /// Whether the work area is showing: neither the start screen nor
    /// the gallery in its place.
    fn at_work(&self) -> bool {
        self.gallery.is_none() && !self.at_home
    }

    /// The gallery, while it's showing.
    pub fn gallery_mut(&mut self) -> Option<&mut Gallery> {
        self.gallery.as_mut()
    }

    /// What's waiting to be read and answered with OK, if anything.
    pub fn notice(&self) -> Option<(&str, &[String])> {
        self.notice
            .as_ref()
            .map(|notice| (notice.title.as_str(), notice.lines.as_slice()))
    }

    /// Does what a command asks.
    pub fn run(&mut self, command: Command, ctx: &egui::Context) {
        // (A rehearsing copy of the app has no person: there, only what
        // a lesson may choose is run, and what its teacher chooses in
        // its window is taken as the window takes it.)
        let teachers = self.teacher.showing && crate::teacher::acting();
        if crate::rehearsal::on() && !teachers && !command.in_a_lesson() {
            crate::rehearsal::bars("a command that leaves the design");
            return;
        }
        // (While the window is a lesson's teacher's, a lesson's own
        // commands alone: see the app's teaching.)
        if self.lesson_takes(&command) {
            return;
        }
        // (Nor is anything on the person's files or designs ever done to
        // the copy a lesson in Split is shown on: their own design is
        // in front first.)
        if !command.in_a_lesson() {
            self.theirs_in_front();
        }
        match command {
            // (The design that's only there for there to be one is the
            // new one asked for.)
            Command::New => {
                if std::mem::take(&mut self.spare) {
                    // (For the machine new designs are made for now, in
                    // the hoop they're in now, which may not be what it
                    // was made with.)
                    let new = self.new_document(&self.tabs[0].document.design.name);
                    let spare = &mut self.tabs[0].document;
                    let as_new = spare.design.machine == new.design.machine
                        && broidy_engine::machines::same_hoop(spare.design.hoop, new.design.hoop);
                    if !as_new {
                        *spare = new;
                    }
                    self.show_tab(0);
                } else {
                    self.new_design();
                }
                (self.gallery, self.at_home) = (None, false);
            }
            Command::Open => {
                let mut dialog = crate::dialog::new();
                for (name, kinds) in open_filters() {
                    dialog = dialog.add_filter(name, &kinds);
                }
                if let Some(folder) = &self.document().folder {
                    dialog = dialog.set_directory(folder);
                }
                if let Some(file) = dialog.pick_file() {
                    self.open(&file);
                }
            }
            Command::OpenFile(file) => self.open(&file),
            // (Into the design in the work area, as Paste: there's none
            // to add to on the start screen or in the gallery, nor while
            // a window is up over the work area.)
            Command::Import if self.can_import(ctx) => {
                let folder = self.document().folder.clone();
                if let Some(file) = (self.import_file)(folder.as_deref()) {
                    self.import(&file);
                }
            }
            Command::Import => {}
            Command::Gallery => match self.gallery {
                Some(_) => self.gallery = None,
                None => {
                    let folder = (self.settings.gallery_folder.clone()).or(self.document().folder.clone());
                    self.gallery = Some(Gallery::new(ctx, folder.as_deref()));
                }
            },
            // The design that was showing is the one the start screen
            // says was opened last.
            Command::Designs => {
                if !self.at_home {
                    let document = self.document();
                    self.last_shown = Some(match &document.source {
                        Some(file) => Which::File(file.clone()),
                        None => Which::Tab(self.current),
                    });
                }
                (self.gallery, self.at_home) = (None, true);
            }
            // (Of the design that's showing: there's none on the start
            // screen.)
            // (A pattern's drawing is kept as the pattern either way,
            // and the design it's of is shown: there it's seen sewn.)
            Command::Save | Command::SaveAs if !self.at_home && self.drawing_pattern() => {
                let owner = self.tabs[self.current].pattern.as_ref().map(|link| link.owner);
                if self.keep_drawn_pattern()
                    && let Some(owner) = self.tabs.iter().position(|tab| Some(tab.id) == owner)
                {
                    self.show_tab(owner);
                }
            }
            Command::Save if !self.at_home => {
                self.save_showing();
            }
            Command::SaveAs if !self.at_home => {
                self.save_as();
            }
            Command::Save | Command::SaveAs => {}
            // (Of the design in the work area; on the start screen, of
            // the one that's picked there. The gallery has none.)
            Command::Export if self.at_work() => self.export_design(Which::Tab(self.current)),
            Command::Export if self.at_home => {
                if let Some(picked) = self.home.picked().cloned() {
                    self.export_design(picked);
                }
            }
            Command::Export => {}
            // (The same of Send: the design in the work area, or the
            // one picked on the start screen, is the first in its list.)
            Command::Send if self.at_work() => self.send_design(ctx, Which::Tab(self.current)),
            Command::Send if self.at_home => {
                if let Some(picked) = self.home.picked().cloned() {
                    self.send_design(ctx, picked);
                }
            }
            Command::Send => {}
            Command::PrintTemplate => self.show_template(),
            Command::PrintWorksheet => self.show_worksheet(),
            // (Of the design that's showing: not from the gallery.)
            // (Not under an extension that's running: what it does is
            // one change, once it's done.)
            Command::Undo | Command::Redo if self.extensions.is_running() => {}
            Command::Undo if self.at_work() => {
                let tab = &mut self.tabs[self.current];
                tab.canvas.undo(&mut tab.document);
            }
            Command::Redo if self.at_work() => {
                let tab = &mut self.tabs[self.current];
                tab.canvas.redo(&mut tab.document);
            }
            Command::Undo | Command::Redo => {}
            // (Into the design that's showing.)
            Command::Paste if self.edits(ctx) => self.paste(None),
            Command::PasteAt(at) if self.edits(ctx) => self.paste(Some(at)),
            Command::Paste | Command::PasteAt(_) => {}
            // (Of what's picked there.)
            Command::Copy if self.edits(ctx) => self.copy(false),
            Command::Cut if self.edits(ctx) => self.copy(true),
            Command::Copy | Command::Cut => {}
            // (Of what's picked in the design that's showing, while
            // there's a group to make of it, or one to let go.)
            Command::Group if self.can_group(ctx) => {
                self.tabs[self.current].document.group_picked(words().a_group);
            }
            Command::Ungroup if self.can_ungroup(ctx) => {
                self.tabs[self.current].document.ungroup_picked();
            }
            Command::Group | Command::Ungroup => {}
            // (Of the lettering picked there; and of the shapes picked
            // that were made of lettering.)
            Command::CreateOutlines if self.can_create_outlines(ctx) => {
                self.tabs[self.current].document.create_outlines_picked();
            }
            Command::RestoreLettering if self.can_restore_lettering(ctx) => {
                self.tabs[self.current].document.restore_lettering_picked();
            }
            Command::CreateOutlines | Command::RestoreLettering => {}
            // (Of the cloth that's showing: the gallery has none.)
            Command::ZoomIn | Command::ZoomOut | Command::ZoomToFit | Command::ActualSize if self.at_work() => {
                let canvas = &mut self.tabs[self.current].canvas;
                match command {
                    Command::ZoomIn => canvas.zoom_in(),
                    Command::ZoomOut => canvas.zoom_out(),
                    Command::ZoomToFit => canvas.fit_hoop(),
                    _ => canvas.zoom_to(100.0),
                }
                ctx.request_repaint();
            }
            Command::ZoomIn | Command::ZoomOut | Command::ZoomToFit | Command::ActualSize => {}
            // A panel that's shown is closed; one that's closed is
            // shown where and as it was, and to be seen: out of the
            // clean view, if that was on.
            Command::Panel(panel) => self.toggle_panel(panel),
            Command::AskAgent => self.ask_agent(ctx),
            Command::Rulers => {
                let shown = self.rulers_shown();
                self.settings.shows_rulers(!shown);
            }
            Command::Guides => {
                let shown = self.guides_shown();
                self.settings.shows_guides(!shown);
            }
            // (Of the design that's showing: the guides are its own.)
            Command::ClearGuides if self.at_work() => self.tabs[self.current].document.clear_ruled(),
            Command::ClearGuides => {}
            Command::Gantt => self.settings.shows_gantt(!self.settings.gantt),
            // (Of the design that's showing: the grid is its own.)
            Command::Grid if self.at_work() => self.tabs[self.current].document.toggle_grid(),
            Command::Grid => {}
            Command::NeedlePoints
            | Command::JumpStitches
            | Command::RealisticThread
            | Command::SewingOrder
            | Command::SewingArea
            | Command::DensityHeatmap => {
                let mut look = self.settings.look;
                let turned = match command {
                    Command::NeedlePoints => &mut look.needle_points,
                    Command::JumpStitches => &mut look.jumps,
                    Command::RealisticThread => &mut look.realistic_thread,
                    Command::SewingOrder => &mut look.sewing_order,
                    Command::SewingArea => &mut look.sewing_area,
                    _ => &mut look.density,
                };
                *turned = !*turned;
                self.settings.looks(look);
            }
            Command::FullScreen => {
                let full = ctx.input(|input| input.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
            }
            // (A copy the Microsoft Store put there is the store's to
            // update: its own list of updates is shown.)
            Command::CheckForUpdates if self.updates.means.copy == crate::install::Copy::Store => {
                ctx.open_url(egui::OpenUrl::new_tab(update::STORE_UPDATES));
            }
            Command::CheckForUpdates => self.updates.ask(ctx, self.notes_source.clone()),
            Command::About => self.help.about(),
            Command::Settings => self.show_settings(Section::default()),
            Command::WhatsNew => (self.help).whats_new(ctx, self.notes_source.clone(), update::VERSION),
            Command::ContactSupport => self.help.contact(),
            // (On the design that's showing, with nothing else asked.)
            Command::Extension(id) if self.runs_extensions(ctx) => {
                if let Some(start) = self.extensions.choose(&id, &self.settings) {
                    self.start_extension(&start, ctx);
                }
            }
            Command::Extension(_) => {}
            Command::ExtensionsFolder => self.reveal_extension(None),
            // (Not under a window that's up over the rest.)
            Command::AddExtension | Command::ManageExtensions | Command::GetExtensions
                if ctx.memory(|memory| memory.top_modal_layer().is_some()) => {}
            Command::AddExtension => self.add_extension(),
            Command::ManageExtensions => self.extensions.manage(),
            Command::GetExtensions => self.extensions.get(),
            Command::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }

    /// Shows an extension's folder, or (None) the folder they're all
    /// kept in, in the system's file manager; or says why it couldn't.
    fn reveal_extension(&mut self, id: Option<&str>) {
        let Some(mut folder) = extensions::folder(&self.settings) else {
            return;
        };
        if let Some(id) = id {
            folder.push(id);
        }
        if let Err(why) = (self.reveals)(&folder) {
            let said = &words().extensions;
            self.notice = Some(Notice {
                title: said.open_folder.to_string(),
                lines: vec![said.no_folder.replace("{why}", &why)],
            });
        }
    }

    /// Asks for an extension where it is on the computer, and adds it
    /// to those there are: it's copied to the folder they're kept in
    /// (one there by its name goes to the Trash first, and so is
    /// replaced), and the window that lists them is shown, with it in
    /// it. Where it couldn't be added, why is said.
    fn add_extension(&mut self) {
        let Some(into) = extensions::folder(&self.settings) else {
            return;
        };
        let Some(from) = (self.adds_extension)() else {
            return;
        };
        match extensions::add(&from, &into, self.discards) {
            Ok(_) => self.extensions.manage(),
            Err(why) => self.not_added(why),
        }
    }

    /// Says why an extension couldn't be added.
    fn not_added(&mut self, why: NotAdded) {
        let said = &words().extensions;
        let why = match why {
            NotAdded::NoManifest => said.no_manifest.to_string(),
            NotAdded::Several => said.several.to_string(),
            NotAdded::TooBig => said.too_big.to_string(),
            NotAdded::NotZip => said.not_zip.to_string(),
            NotAdded::Unreadable(why) => said.bad_manifest.replace("{why}", &why),
            NotAdded::Failed(why) => why,
        };
        self.notice = Some(Notice {
            title: said.not_added.to_string(),
            lines: vec![why],
        });
    }

    /// Does what the window that lists the extensions asks.
    fn manage_extensions(&mut self, asked: Vec<Managed>, ctx: &egui::Context) {
        for asked in asked {
            match asked {
                Managed::Add => self.add_extension(),
                Managed::Reveal(id) => self.reveal_extension(id.as_deref()),
                // (The window is put away for what the extension asks.)
                Managed::Run(id) if self.at_work() => {
                    self.extensions.put_away();
                    if let Some(start) = self.extensions.choose(&id, &self.settings) {
                        self.start_extension(&start, ctx);
                    }
                }
                Managed::Run(_) => {}
                // One downloaded, put among the others: in the place
                // of the one that was there by its name, which goes to
                // the Trash first.
                Managed::Install(id, files) => {
                    let Some(folder) = extensions::folder(&self.settings) else {
                        continue;
                    };
                    match extensions::add_files(&id, &files, &folder, self.discards) {
                        Ok(()) => self.extensions.relist(),
                        Err(why) => self.not_added(why),
                    }
                }
                // Into the Trash, its folder and all: and it's no
                // longer one that was let run, nor is what its window
                // was set to kept.
                Managed::Remove(id) => {
                    let Some(folder) = extensions::folder(&self.settings) else {
                        continue;
                    };
                    match (self.discards)(&folder.join(&id)) {
                        Ok(()) => {
                            self.settings.forgets_extension(&id);
                            self.extensions.relist();
                        }
                        Err(why) => {
                            self.notice = Some(Notice {
                                title: words().extensions.not_removed.to_string(),
                                lines: vec![why],
                            });
                        }
                    }
                }
            }
        }
    }

    /// Whether an extension can be run now: on the design that's
    /// showing, with nothing else asked and none running.
    pub fn runs_extensions(&self, ctx: &egui::Context) -> bool {
        self.edits(ctx) && !self.extensions.is_running()
    }

    /// The extensions there are, for a menu: what each goes by, what
    /// it's called, and whether it can be gone by (one whose file
    /// couldn't be read is said to be so, and can't be run).
    pub fn extensions_listed(&mut self) -> Vec<(String, String, bool)> {
        let said = &words().extensions;
        (self.extensions.list(&self.settings).iter())
            .map(|extension| match &extension.manifest {
                // (With three dots where it asks something first.)
                // (And where it keeps a window, which it's run from.)
                Ok(manifest) if manifest.params.is_empty() && manifest.window.is_none() => {
                    (extension.id.clone(), manifest.name.clone(), true)
                }
                Ok(manifest) => (extension.id.clone(), format!("{}…", manifest.name), true),
                Err(_) => (
                    extension.id.clone(),
                    said.cant_be_read.replace("{name}", &extension.id),
                    false,
                ),
            })
            .collect()
    }

    /// Starts an extension on the design that's showing: it's let in
    /// to the server, to that design alone, and its program started;
    /// from here until it ends, what's changed of the design is one
    /// change. Where it couldn't be started, that's said.
    fn start_extension(&mut self, start: &extensions::Start, ctx: &egui::Context) {
        // (Never by a rehearsing copy of the app: see the rehearsal.)
        if crate::rehearsal::bars("an extension's program") {
            return;
        }
        let said = &words().extensions;
        let name = &start.manifest.name;
        let tab = &self.tabs[self.current];
        let with = |address: String| extensions::With {
            address,
            design: tab.goes_by(),
            design_name: tab.document.title(),
            file: tab.document.file.clone(),
            tab: tab.id,
        };
        let started = (self.agents)
            .admit(&tab.goes_by(), name, start.manifest.changes, &mut self.settings)
            .map_err(|why| said.no_server.replace("{why}", &why))
            .and_then(|address| self.extensions.start(start, with(address), ctx));
        match started {
            Ok(()) if start.manifest.changes => {
                let together = self.tabs[self.current].document.begin_together();
                self.extensions.began(together);
            }
            Ok(()) => {}
            Err(why) => {
                self.agents.dismiss();
                self.notice = Some(Notice {
                    title: said.couldnt_start.replace("{name}", name),
                    lines: vec![why],
                });
            }
        }
    }

    /// What's asked before an extension is run, while it is; and the
    /// one that's running, while one is: said to be, with Cancel
    /// (where the window is `drawn`), and seen to once it's over. It's
    /// let out of the server; what it changed of the design is one
    /// change where it ended well, and nothing where it didn't or was
    /// stopped; and what it printed is said, or why it didn't finish.
    fn tend_extensions(&mut self, ctx: &egui::Context, drawn: bool) {
        // (The window that lists them, while it's up and nothing's
        // being said over it.)
        if drawn && self.notice.is_none() {
            let (can, source) = (self.at_work(), &self.extensions_source);
            let asked = (self.extensions).show_window(ctx, &self.settings, can, source);
            self.manage_extensions(asked, ctx);
        }
        if drawn && let Some(start) = self.extensions.ask(ctx, &mut self.settings) {
            // (Whatever else came up while it was asked: not under that.)
            if self.at_work() {
                self.start_extension(&start, ctx);
            }
        }
        let mut ended = self.extensions.poll(ctx);
        if ended.is_none() && drawn && self.notice.is_none() {
            ended = self.extensions.show_running(ctx);
        }
        let Some(ended) = ended else {
            return;
        };
        self.agents.dismiss();
        let said = &words().extensions;
        let kept = matches!(ended.how, How::Done(_));
        if let Some(together) = ended.together
            && let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == ended.tab)
        {
            tab.document.end_together(together, kept);
        }
        // (What it was last seen doing on the cloth isn't being done.)
        self.agent_work = None;
        // (Run from the window it keeps, that's where how it ended is
        // shown.)
        let Some(how) = self.extensions.answered(ended.how, ended.changes) else {
            return;
        };
        match how {
            How::Done(printed) if !printed.is_empty() => {
                self.notice = Some(Notice {
                    title: ended.name,
                    lines: printed,
                });
            }
            How::Failed(mut why) => {
                if why.is_empty() {
                    why.push(said.failed_silent.to_string());
                }
                if ended.changes {
                    why.push(said.as_it_was.to_string());
                }
                self.notice = Some(Notice {
                    title: said.failed.replace("{name}", &ended.name),
                    lines: why,
                });
            }
            How::Done(_) | How::Stopped => {}
        }
    }

    /// Saves the design that's showing to its file, asking where the
    /// first time. False if it wasn't saved.
    fn save_showing(&mut self) -> bool {
        // (A pattern's drawing is kept as the pattern, in no file.)
        if self.drawing_pattern() {
            return self.keep_drawn_pattern();
        }
        match self.document().file.clone() {
            Some(file) => self.save(&file),
            None => self.save_as(),
        }
    }

    /// Asks for a file, and saves the design that's showing to it. False
    /// if none was given, or it wasn't saved.
    fn save_as(&mut self) -> bool {
        // (Never a dialog of the system's by a lesson's hand; nor by a
        // rehearsing copy of the app.)
        if crate::teacher::acting() || crate::rehearsal::bars("a dialog") {
            return false;
        }
        let mut dialog = crate::dialog::new()
            .add_filter(words().designs, &[DESIGN_EXTENSION])
            .set_file_name(self.document().file_name());
        if let Some(folder) = &self.document().folder {
            dialog = dialog.set_directory(folder);
        }
        let Some(file) = dialog.save_file() else {
            return false;
        };
        // (A name typed without its ending gets it.)
        let file = match file.extension() {
            Some(_) => file,
            None => file.with_extension(DESIGN_EXTENSION),
        };
        self.save(&file)
    }

    /// Opens a file in a tab of its own, and says so if it couldn't. One
    /// that's open already is shown, not opened again. A picture's file
    /// is no design yet: it's set first, in a window of its own, to be
    /// sewn as a photo or made shapes (see [`photo::Converter`]).
    pub fn open(&mut self, file: &Path) {
        // (Never by a rehearsing copy of the app: see the rehearsal.)
        if crate::rehearsal::bars("another design's file") {
            return;
        }
        // (A file that's open already is found by the person's own
        // designs: never by the copy a lesson in Split is shown on.)
        self.theirs_in_front();
        if photo::is_picture(file) {
            self.photo = Some(photo::Converter::of(file, self.subjects.clone()));
            return;
        }
        if let Some(open) = self
            .tabs
            .iter()
            .position(|tab| tab.document.source.as_deref() == Some(file))
        {
            self.show_tab(open);
            self.settings.opened(file);
            (self.gallery, self.at_home) = (None, false);
            return;
        }
        if self.opening.iter().any(|opening| opening.file == file) {
            return;
        }
        // Read apart from the window, which a file that's slow to come
        // would hold up; one that's on the computer is there at once,
        // and is opened as it's asked for.
        let (give, read) = std::sync::mpsc::channel();
        let from = file.to_path_buf();
        std::thread::spawn(move || {
            let _ = give.send(std::fs::read(from));
        });
        match read.recv_timeout(SOON) {
            Ok(bytes) => self.opened(file, bytes),
            Err(_) => self.opening.push(Opening {
                file: file.to_path_buf(),
                read,
            }),
        }
    }

    /// The files that are still being read, to open: by name.
    pub fn opening(&self) -> Vec<String> {
        self.opening.iter().map(|opening| name_of(&opening.file)).collect()
    }

    /// The hoops of the machine new designs are made for (Settings):
    /// a machine file is opened in the smallest of them that holds it.
    /// None, where they're made for any machine.
    fn machines_hoops(&self) -> Vec<Hoop> {
        (self.settings.new_designs_machine()).map_or_else(Vec::new, |machine| machine.hoops)
    }

    /// Opens a file that's been read (its bytes, or why there are none)
    /// in a tab of its own, and says so if it couldn't.
    fn opened(&mut self, file: &Path, bytes: std::io::Result<Vec<u8>>) {
        match Document::open_for(file, bytes, &self.machines_hoops()) {
            Ok((document, notes)) => {
                self.tabs.push(Tab::of(document));
                // (The design that was only there for there to be one
                // is gone.)
                if std::mem::take(&mut self.spare) {
                    self.tabs.remove(0);
                    self.made = 0;
                }
                self.show_tab(self.tabs.len() - 1);
                self.settings.opened(file);
                (self.gallery, self.at_home) = (None, false);
                // What was left out of it, and lettering whose font
                // the computer hasn't: said once, as it's opened.
                let fonts = fonts_missing(&self.tabs[self.current].document);
                if !notes.is_empty() {
                    self.notice = Some(Notice {
                        title: words().opened_with_notes.to_string(),
                        lines: notes.into_iter().chain(fonts).collect(),
                    });
                } else if !fonts.is_empty() {
                    self.notice = Some(Notice {
                        title: words().font_missing.to_string(),
                        lines: fonts,
                    });
                }
            }
            Err(why) => {
                // One that's gone isn't offered again.
                if !file.exists() {
                    self.settings.forget(file);
                }
                self.notice = Some(Notice {
                    title: format!("{} “{}”", words().couldnt_open, name_of(file)),
                    lines: vec![why],
                });
            }
        }
    }

    /// Whether File › Import has a design to add to: the one showing in
    /// the work area, with nothing waiting for an answer over it, as
    /// the Edit menu's Paste has.
    pub fn can_import(&self, ctx: &egui::Context) -> bool {
        self.edits(ctx)
    }

    /// Adds a file (a drawing, a design, a machine file) to the design
    /// that's showing, as File › Import does (see [`Document::import`]),
    /// with the arrow in hand for what came, all of it picked. What was
    /// left out of it is said as opening it says it, and lettering in a
    /// font the computer hasn't; and why it couldn't be, where it
    /// couldn't, the design as it was.
    pub fn import(&mut self, file: &Path) {
        let said = words();
        match self.tabs[self.current].document.import(file, std::fs::read(file)) {
            Ok((notes, fonts)) => {
                self.tools.take(Tool::Select);
                // (It's a design someone's working on now.)
                self.spare = false;
                let fonts: Vec<String> = (fonts.iter())
                    .map(|font| said.font_missing_line.replace("{font}", font))
                    .collect();
                if !notes.is_empty() {
                    self.notice = Some(Notice {
                        title: said.imported_with_notes.to_string(),
                        lines: notes.into_iter().chain(fonts).collect(),
                    });
                } else if !fonts.is_empty() {
                    self.notice = Some(Notice {
                        title: said.font_missing.to_string(),
                        lines: fonts,
                    });
                }
            }
            Err(why) => {
                self.notice = Some(Notice {
                    title: format!("{} “{}”", said.couldnt_import, name_of(file)),
                    lines: vec![why],
                });
            }
        }
    }

    /// Asks for a picture's file, and lays it on the cloth of the
    /// design that's showing, to draw over.
    fn ask_for_reference_image(&mut self) {
        if crate::teacher::acting() || crate::rehearsal::bars("a dialog") {
            return;
        }
        let mut dialog = crate::dialog::new().add_filter(words().pictures, &REFERENCE_EXTENSIONS);
        if let Some(folder) = &self.document().folder {
            dialog = dialog.set_directory(folder);
        }
        if let Some(file) = dialog.pick_file() {
            self.add_reference_image(&file);
        }
    }

    /// Lays a picture (a PNG, JPEG, BMP or GIF file) on the cloth of
    /// the design that's showing, to draw over: called by its file's
    /// name, in the middle of the hoop, under everything that's sewn.
    /// It says so if it couldn't.
    pub fn add_reference_image(&mut self, file: &Path) {
        let name = (file.file_stem()).map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
        let document = &mut self.tabs[self.current].document;
        let added = std::fs::read(file)
            .map_err(|why| why.to_string())
            .and_then(|bytes| document.add_reference(&name, bytes));
        if let Err(why) = added {
            self.notice = Some(Notice {
                title: format!("{} “{}”", words().couldnt_open, name_of(file)),
                lines: vec![why],
            });
        }
    }

    /// Shows what's said of a newer version (what a look for one came
    /// to, how far it is on its way to this one's place), and sees to
    /// its file downloaded off to the side, as Settings says; and once
    /// it's in place, keeps the designs open as they are, saved or not,
    /// for it to open again, starts it and closes this one. A pattern's
    /// drawing whose changes aren't kept is no design to keep, and is
    /// named instead, before anything's put in place; and so is every
    /// design with changes not saved, where there's nowhere to keep them
    /// (the settings are kept nowhere): closing would lose them.
    fn tend_updates(&mut self, ctx: &egui::Context) {
        self.updates.downloads = self.settings.downloads_updates_by_themselves();
        let keeps = self.updates.means.marks.is_some();
        let unsaved: Vec<String> = (self.tabs.iter())
            .filter(|tab| tab.document.unsaved() && (tab.pattern.is_some() || !keeps))
            .map(|tab| tab.document.title())
            .collect();
        let Some(restart) = self.updates.show(ctx, &unsaved) else {
            return;
        };
        // The designs, kept for the newer version to open; where they
        // can't be, the one before is put back, and that's said.
        if let Err(why) = self.keep_designs() {
            self.updates.put_back();
            self.updates.couldnt_keep(why);
            return;
        }
        // (What's kept between runs is written before the newer one
        // reads it.)
        self.settings.keep();
        let restart = self.updates.watched(restart);
        match (self.updates.means.restart)(&restart) {
            Ok(()) => {
                self.restarting = Some(restart);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(why) => {
                self.updates.put_back();
                if let Some(marks) = &self.updates.means.marks {
                    crate::relaunch::forget(&marks.designs());
                }
                self.updates.couldnt_restart(why);
            }
        }
    }

    /// How the newer version was started, once this one has been asked
    /// to close for it.
    pub fn restarting(&self) -> Option<&crate::install::Restart> {
        self.restarting.as_ref()
    }

    /// Ends what's being made in a tab's work area with the tool in
    /// hand, as taking another tool does: points being placed for a
    /// line, a curve or a column, and words being typed, are in the
    /// design. So that they're saved with it, and asked about with it.
    fn finish_work(&mut self, tab: usize) {
        let thread = self.tools.thread();
        if let Some(Tab { document, canvas, .. }) = self.tabs.get_mut(tab) {
            canvas.finish(document, thread);
        }
    }

    /// Saves the design that's showing to a file, and says so if it
    /// couldn't. False if it wasn't saved. What's being placed or typed
    /// in it is ended first, and saved with it.
    pub fn save(&mut self, file: &Path) -> bool {
        // (Never by a rehearsing copy of the app: see the rehearsal.)
        if crate::rehearsal::bars("a design's file") {
            return false;
        }
        // (Never the copy a lesson in Split is shown on.)
        self.theirs_in_front();
        self.finish_work(self.current);
        match self.tabs[self.current].document.save(file) {
            Ok(()) => {
                self.settings.opened(file);
                true
            }
            Err(why) => {
                self.notice = Some(Notice {
                    title: format!("{} “{}”", words().couldnt_save, name_of(file)),
                    lines: vec![why],
                });
                false
            }
        }
    }

    /// Draws the window, and does what's asked in it. (Shown by eframe,
    /// as an `eframe::App`: there it learns what draws the window.)
    fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.answer_agents();
        self.teach_on(&ctx);
        self.tend_assistant(&ctx);
        let mut commands = Vec::new();
        let mut adding = None;
        // Where the Gantt chart is drawn: how far the player had sewn
        // then, for its needle (none, while it's shut).
        let mut charted = None;
        if self.menu_bar == MenuBar::InWindow {
            // Where the menu is the system's, the keys are its too.
            let pressed = |shortcut: &KeyboardShortcut| ctx.input_mut(|input| input.consume_shortcut(shortcut));
            for (shortcut, command) in [
                (&SAVE_AS, Command::SaveAs),
                (&SAVE, Command::Save),
                (&NEW, Command::New),
                (&SETTINGS, Command::Settings),
                // (The one with Shift first: without it, it's Open's too.)
                (&CREATE_OUTLINES, Command::CreateOutlines),
                (&OPEN, Command::Open),
                (&IMPORT, Command::Import),
                (&EXPORT, Command::Export),
                (&PRINT, Command::PrintWorksheet),
                (&FULL_SCREEN, Command::FullScreen),
                (&ASK_AGENT, Command::AskAgent),
                (&GUIDES, Command::Guides),
            ] {
                if pressed(shortcut) {
                    commands.push(command);
                }
            }
            // (The key that pastes comes as what the clipboard has, a
            // text or a picture, not as a key: a drawing program gives
            // what it copies as a picture too.)
            let pasted = ctx.input(|input| {
                (input.events.iter()).any(|event| matches!(event, egui::Event::Paste(_) | egui::Event::PasteImage(_)))
            });
            if pasted && self.can_paste(&ctx) {
                commands.push(Command::Paste);
            }
            // (And so do the keys that copy and cut.)
            let (copied, cut) = ctx.input(|input| {
                let asked = |what: &egui::Event| input.events.contains(what);
                (asked(&egui::Event::Copy), asked(&egui::Event::Cut))
            });
            if self.can_copy(&ctx) {
                commands.extend(copied.then_some(Command::Copy));
                commands.extend(cut.then_some(Command::Cut));
            }
            self.menu(ui, &mut commands);
        } else if (self.teacher.lesson.as_ref()).is_some_and(|lesson| lesson.menus && !lesson.away) {
            // (Where the menus are the system's, a lesson that chooses
            // from them has the window's own drawn while it's open.)
            self.menu(ui, &mut commands);
        }
        // The bar is the work area's: the start screen and the gallery
        // each have their own.
        if self.at_work() {
            self.bar(ui, &mut commands);
        }
        // Whether to save a design's changes, as its tab's closed or the
        // app's quit, is asked over any window that's up: its keys are
        // its own, not the window's.
        self.ask(&ctx);
        // What's being told is answered first: its keys aren't the
        // gallery's while it's up.
        self.choose_shape(&ctx);
        self.tend_settings(&ctx);
        self.tend_designs(&ctx);
        self.help.show(&ctx);
        self.tend_updates(&ctx);
        self.agents.show(&ctx, &mut self.settings);
        self.tell(&ctx);
        self.tend_extensions(&ctx, true);
        self.await_files(&ctx);
        self.ask_color(&ctx);
        self.ask_fabric_color(&ctx);
        self.ask_photo(&ctx);
        self.ask_export(&ctx);
        self.ask_send(&ctx);
        self.ask_template(&ctx);
        self.ask_worksheet(&ctx);

        if let Some(gallery) = &mut self.gallery {
            gallery.shows_in(self.settings.unit);
            let outcome = gallery.show(ui, self.updates.found());
            self.settings.gallery_shows(gallery.folder());
            match outcome {
                Outcome::Stay => {}
                Outcome::Close => self.gallery = None,
                Outcome::Open(file) => commands.push(Command::OpenFile(file)),
            }
        } else if self.at_home {
            // The designs there are: the ones open that have no file
            // yet (but for the one nobody asked for), then the files
            // opened lately.
            let spare = self.spare;
            let open: Vec<(usize, &Document)> = (self.tabs.iter().enumerate())
                .filter(|(_, tab)| tab.document.source.is_none() && !spare)
                .map(|(i, tab)| (i, &tab.document))
                .collect();
            let (files, last, unit) = (&self.settings.recent, self.last_shown.as_ref(), self.settings.unit);
            let mut list = self.settings.home_list;
            let outcome = (self.home).show(ui, &open, files, last, unit, self.updates.found(), &mut list);
            self.settings.lists_designs(list);
            match outcome {
                home::Outcome::Stay => {}
                home::Outcome::Delete(which) => self.delete_design(which),
                home::Outcome::Export(which) => self.export_design(which),
                home::Outcome::Send(which) => self.send_design(&ctx, which),
                home::Outcome::New => commands.push(Command::New),
                home::Outcome::Settings => commands.push(Command::Settings),
                home::Outcome::GetDesigns => self.show_designs(&ctx),
                home::Outcome::Gallery => commands.push(Command::Gallery),
                home::Outcome::Open(file) => commands.push(Command::OpenFile(file)),
                home::Outcome::Show(tab) => {
                    self.show_tab(tab);
                    self.at_home = false;
                }
            }
        } else {
            // A tool's key takes it in hand while the keys are the
            // cloth's: not a field's, nor those of words typed onto it,
            // nor while something waits for an answer.
            let typing = self.tabs[self.current].canvas.work.is_typing();
            let elsewhere = ctx.memory(|memory| memory.focused().is_some() || memory.top_modal_layer().is_some());
            if !typing && !elsewhere {
                self.tools.take_by_key(&ctx);
            }
            // The Lettering panel is told the tool in hand (the Type
            // tool taken shows it) and the thread new words are sewn
            // in; and what was typed in its field is one change, before
            // a press elsewhere does anything.
            let (tool, thread) = (self.tools.in_hand(), self.tools.thread());
            // (And every design is told it: what's made in a thread of
            // a maker's chart is known in the design as that spool.)
            let spool = self.tools.spool();
            for tab in &mut self.tabs {
                tab.document.set_thread_in_hand(thread, spool.clone());
            }
            (self.panels.lettering).attend(tool, thread, &mut self.settings);
            (self.panels.lettering).settle_words(&ctx, &mut self.tabs[self.current].document);
            // The Transform panel is told how what's picked is being
            // moved or resized on the cloth, to say where it is and how
            // large as it goes.
            (self.panels.transform).follow(self.tabs[self.current].canvas.work.moving());
            // The tools run down the whole left side, the tabs beside
            // them: unless the view is clean, which has neither them
            // nor the panels.
            if !self.clean {
                let picked = (self.document().thread_picked()).unwrap_or(self.tools.thread());
                let server = self.agents.state();
                let (working, unread) = self.panels.assistant.glance();
                let ai = (!self.settings.ai_off).then_some(tools::Ai {
                    server: &server,
                    panel_shown: self.panel_shown(Panel::Assistant),
                    working,
                    unread,
                });
                // (With the buttons extensions have among the tools.)
                let theirs = self.extensions.buttons(&self.settings, Place::Tools);
                let runs = self.runs_extensions(&ctx);
                match (self.tools).show(ui, picked, &mut self.settings, ai, &theirs, runs) {
                    Some(Asked::Extension(id)) => self.run(Command::Extension(id), &ctx),
                    Some(asked) => self.give(asked),
                    None => {}
                }
            }
            // What's likely to go wrong when it's sewn is found again
            // a moment after the design changes.
            (self.issue_check).run(&ctx, &mut self.tabs[self.current].document);
            // The foot runs from the tools to the window's right edge;
            // the panels stand on it, down the side they're docked at,
            // unless they're put away, the tabs beside them; or they
            // float over what's left, the work area.
            self.foot(ui);
            let document = &mut self.tabs[self.current].document;
            (self.panels).docked(ui, document, &mut self.settings, self.clean);
            self.tab_strip(ui);
            // Under the cloth, over the foot, between the tools and the
            // panels: the Gantt chart, while it's shown, with the
            // player's needle on it while the player's open. The clean
            // view hasn't it.
            if self.settings.gantt && !self.clean {
                let tab = &mut self.tabs[self.current];
                let needle = tab.player.map(|player| player.at);
                if self.gantt.show(ui, &mut tab.document, &mut self.settings, needle) {
                    self.settings.shows_gantt(false);
                }
                charted = Some(needle);
            }
            let document = &mut self.tabs[self.current].document;
            (self.panels).floating(ui, document, &mut self.settings, self.clean);
            // The Stitch panel's own: the window a pattern's points are
            // moved in, while it's open; and the fill angle tool, and a
            // point to put where sewing starts or ends, which are the
            // arrow's (it's taken in hand as either is turned on, and
            // another tool taken turns it off).
            // (Out of sight while the gallery of shapes is up for it,
            // and until that's been put away a whole drawing: the key
            // or the press that put it away isn't the window's too.)
            let asked = if self.shapes_for_pattern {
                self.shapes_for_pattern = self.shape_gallery.is_some();
                if !self.shapes_for_pattern {
                    ctx.request_repaint();
                }
                pattern_editor::Asked::Nothing
            } else {
                (self.panels.stitch).edit(&ctx, document, &mut self.settings)
            };
            match asked {
                pattern_editor::Asked::Nothing | pattern_editor::Asked::Done => {}
                pattern_editor::Asked::Shapes => {
                    self.shape_gallery = Some(ShapeGallery::new(&self.settings));
                    self.shapes_for_pattern = true;
                }
                // An SVG file to begin a pattern from: what's in it is
                // handed to the window, which says so if there's
                // nothing in it to begin from.
                pattern_editor::Asked::Svg => {
                    let barred = crate::rehearsal::bars("a dialog");
                    let asked = (!barred)
                        .then(|| crate::dialog::new().add_filter(words().drawings, &["svg"]).pick_file())
                        .flatten();
                    if let Some(file) = asked {
                        let data = std::fs::read(&file).unwrap_or_default();
                        self.panels.stitch.bring_svg(&data);
                    }
                }
                pattern_editor::Asked::Canvas(draft) => self.draw_pattern(draft),
            }
            let document = &mut self.tabs[self.current].document;
            // The Lettering panel's own: the fonts' window, while it's
            // open.
            (self.panels.lettering).browse(&ctx, document, self.settings.unit);
            // (What the layers' Add was asked for is done once the
            // window is drawn.)
            adding = self.panels.layers.asked_to_add();
            if self.panels.stitch.takes_arrow() {
                self.tools.take(Tool::Select);
            }
            if self.tools.in_hand() != Tool::Select || self.clean || !self.panel_shown(Panel::Stitch) {
                self.panels.stitch.aiming = false;
                self.panels.stitch.guiding = false;
                self.panels.stitch.marking = None;
                self.panels.stitch.ordering = false;
            }
            // The petal the Stitch panel sets by itself, to outline on
            // the cloth, while the panel shows (since 0.4.0).
            let petal = (!self.clean && self.panel_shown(Panel::Stitch))
                .then(|| self.panels.stitch.petal_outlined())
                .flatten();
            // The Lettering panel's own: the thread chosen there is the
            // app's to sew with, as one chosen in the tools' bar is; and
            // lettering told to wait for its path is clicked onto it
            // with the Type tool, taken in hand then.
            if let Some(asked) = self.panels.lettering.asked() {
                self.give(asked);
            }
            // The Stitch panel's own: a color of one's own for a stripe
            // of a tartan, a color table, the folder they're kept in.
            if let Some(asked) = self.panels.stitch.asked() {
                self.give(asked);
            }
            if self.panels.lettering.takes_type() && !self.tools.in_hand().types() {
                self.tools.take(Tool::Type);
            }
            if self.clean || !self.panel_shown(Panel::Lettering) {
                self.panels.lettering.path_picked();
            }
            // (After the foot, where the unit is chosen.)
            let unit = self.settings.unit;
            let mut look = self.settings.look;
            look.realistic_thread &= self.yarn;
            let agent = self.agent_at_work(&ctx);
            let (tab, tools) = (&mut self.tabs[self.current], &self.tools);
            // Time goes by while the player's sewing.
            let total = tab.document.stats.stitches;
            let shows = self.player_shows;
            let played = tab.player.as_mut().map(|player| {
                player.keep_within(total);
                // (Its keys, while they're the cloth's: not a field's,
                // nor a button's the keys are on, nor an answer's.)
                if !elsewhere {
                    player.hear(&ctx, &tab.document.plan.threads(), total);
                }
                if player.on {
                    player.advance(f64::from(ctx.input(|input| input.stable_dt)), total);
                    ctx.request_repaint();
                }
                Played {
                    sewn: player.at,
                    jumps: shows.jumps,
                }
            });
            let seen = Seen {
                view: self.view,
                look,
                fabrics: &mut self.fabrics,
                rulers: !self.settings.rulers_hidden,
                guides: !self.settings.guides_hidden,
                played,
                agent,
            };
            self.selection_bar.hear(&ctx, &mut tab.document);
            self.panels.path.hear(&ctx, &mut tab.document);
            // Annotate, from the Agent panel: Escape puts it off (with
            // nothing being written: that Escape drops the comment), and
            // so do another tool taken and the player. The cloth is told
            // whether it's on, and the comments on its design; the
            // others' leave off.
            let assistant = &mut self.panels.assistant;
            let mut noting = assistant.annotating();
            if noting
                && !typing
                && !elsewhere
                && !tab.canvas.writing_note()
                && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
            {
                noting = false;
            }
            let in_hand = tools.in_hand();
            noting &= tab.player.is_none() && self.annotating_with.is_none_or(|was| was == in_hand);
            self.annotating_with = noting.then_some(in_hand);
            assistant.annotates(noting);
            let shown = annotate::shown(&self.comments, tab.id, &tab.document.design);
            let next = annotate::waiting(&self.comments).len() + 1;
            tab.canvas.set_noting(noting, next, shown);
            // (Escape puts the fill angle tool down, before the cloth
            // hears it: there, it lets go of what's picked.)
            let aiming = &mut self.panels.stitch.aiming;
            if *aiming && !typing && !elsewhere {
                *aiming = !ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
            }
            *aiming &= tab.player.is_none();
            tab.canvas.set_aiming(*aiming);
            // So with a Flow Run's guides, whose Delete is the picked
            // guide's and not the object's.
            let guiding = &mut self.panels.stitch.guiding;
            if *guiding && !typing && !elsewhere {
                *guiding = !ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
            }
            *guiding &= tab.player.is_none();
            tab.canvas.set_guiding(*guiding);
            if *guiding && !typing && !elsewhere {
                tab.canvas.hear_guides(&ctx, &mut tab.document);
            }
            // So does it give up a point waiting for its press, which is
            // for the one object picked.
            let marking = &mut self.panels.stitch.marking;
            if marking.is_some()
                && !typing
                && !elsewhere
                && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
            {
                *marking = None;
            }
            if tab.player.is_some() || tab.document.lone_picked().is_none() {
                *marking = None;
            }
            tab.canvas.set_putting(*marking);
            // And it gives up the parts' order being set, which is for
            // the one object picked too: that's sewn as it was.
            let ordering = &mut self.panels.stitch.ordering;
            if *ordering
                && !typing
                && !elsewhere
                && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
            {
                *ordering = false;
            }
            *ordering &= tab.player.is_none();
            *ordering = tab.canvas.set_ordering(*ordering, &mut tab.document);
            // (And Escape gives up the wait for a path, the same way.)
            let lettering = &mut self.panels.lettering;
            if lettering.picking_path()
                && !typing
                && !elsewhere
                && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
            {
                lettering.path_picked();
            }
            tab.canvas.set_lettering(lettering.on_cloth());
            tab.canvas.set_petal(petal);
            // A lesson in Split has the room in two: the teacher's copy
            // at the left, the person's own design at the right, a line
            // between them. The one in front is worked on, in its half;
            // the other is looked at, in its own.
            let split = (self.teacher.split.as_mut()).filter(|split| split.tab == tab.id);
            let in_split = split.is_some();
            let mut room = egui::Rect::NOTHING;
            let mut update = None;
            egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
                room = ui.available_rect_before_wrap();
                let Some(split) = split else {
                    return tab.canvas.show(ui, &mut tab.document, tools, unit, seen);
                };
                let Seen {
                    view,
                    look,
                    fabrics,
                    rulers,
                    guides,
                    played,
                    agent,
                } = seen;
                let (left, right) = crate::teacher::halves(room);
                let (front, beside) = if split.teachers { (left, right) } else { (right, left) };
                let mut half = ui.new_child(egui::UiBuilder::new().max_rect(front).id_salt("in front"));
                let seen = Seen {
                    view,
                    look,
                    fabrics: &mut *fabrics,
                    rulers,
                    guides,
                    played,
                    agent,
                };
                tab.canvas.show(&mut half, &mut tab.document, tools, unit, seen);
                let mut half = ui.new_child(egui::UiBuilder::new().max_rect(beside).id_salt("beside it"));
                let seen = Seen {
                    view,
                    look,
                    fabrics,
                    rulers,
                    guides,
                    played: None,
                    agent: None,
                };
                (split.other.canvas).look_on(&mut half, &split.other.document, unit, seen);
                let line = Stroke::new(1.0, theme::palette(ui.ctx()).divider);
                ui.painter().vline(room.center().x.round(), room.y_range(), line);
                // Whose each half is, at its foot; and Update.
                let (teachers, yours) = match split.teachers {
                    true => (tab.canvas.view, split.other.canvas.view),
                    false => (split.other.canvas.view, tab.canvas.view),
                };
                let (asked, button) = crate::teacher::tags(ui, teachers, yours);
                split.update |= asked.is_some();
                update = button;
            });
            self.teacher.room = room;
            self.teacher.wire().update = update;
            if tab.canvas.path_clicked() {
                lettering.path_picked();
            }
            // The comments kept on the cloth, for the next message.
            for made in tab.canvas.noted() {
                let design = &tab.document.design;
                (self.comments).push(annotate::Comment::new(made.text, tab.id, made.mark, made.on, design));
                ctx.request_repaint();
            }
            // What was chosen in the menu over the cloth that the Edit
            // menu has too: done as it's done from there. (Paste, where
            // the menu was opened.) A thread chosen there is as one
            // chosen in the tools' bar, and Thread color opens the
            // threads to choose from there.
            let mut threaded = None;
            match tab.canvas.menu_asked() {
                Some(MenuAsk::Cut) => commands.push(Command::Cut),
                Some(MenuAsk::Copy) => commands.push(Command::Copy),
                Some(MenuAsk::Paste(at)) => commands.push(Command::PasteAt(at)),
                Some(MenuAsk::Group) => commands.push(Command::Group),
                Some(MenuAsk::Ungroup) => commands.push(Command::Ungroup),
                Some(MenuAsk::Thread(thread)) => threaded = Some(Asked::Thread(thread)),
                Some(MenuAsk::Threads) => self.tools.choose_thread(&mut self.settings),
                None => {}
            }
            // An object's stitches opened to be set by hand have Nodes
            // taken in hand; put away, the tool there was.
            if let Some(tool) = tab.canvas.tool_wanted() {
                self.tools.take(tool);
            }
            if tab.canvas.point_put() {
                self.panels.stitch.marking = None;
            }
            // How far a drag of the Rotate tool turned what was picked:
            // its bar's angle from then on.
            if let Some(degrees) = tab.canvas.turned_by_hand() {
                self.tools.set.rotate_angle = degrees;
            }
            // The sides, or points, the arrows asked for while a polygon
            // or a star was drawn out: the next is drawn with as many.
            let more = tab.canvas.more_sides();
            if more != 0 {
                let in_hand = self.tools.in_hand();
                let set = &mut self.tools.set;
                let count = |now: usize, (least, most): (usize, usize)| {
                    (now as i64 + i64::from(more)).clamp(least as i64, most as i64) as usize
                };
                match in_hand {
                    Tool::Polygon => set.polygon_sides = count(set.polygon_sides, tools::POLYGON_SIDES),
                    Tool::Star => set.star_points = count(set.star_points, tools::STAR_POINTS),
                    _ => {}
                }
            }
            // The thread the eyedropper took: what's drawn from now on
            // is sewn in it, and it's the latest of those used lately.
            // Taken with the Eyedropper in hand, what's picked is sewn
            // in it too, as in a thread chosen from the threads; with
            // Alt held with a brush, what's picked stays as it is.
            if let Some((color, spool)) = tab.canvas.thread_taken() {
                if self.tools.in_hand() == Tool::Eyedropper {
                    tab.document.rethread(color, spool.clone());
                }
                let thread = match spool {
                    Some(spool) => threads::Thread {
                        chart: spool.chart,
                        code: spool.number,
                        name: spool.name,
                        color,
                    },
                    None => self.tools.in_use(color, &self.settings),
                };
                self.settings.used(&thread);
                self.tools.set_thread(thread);
            }
            // Under the cloth, in the middle: the player's bar while
            // it's open, whatever the tool; or how the tool in hand is
            // set; or, with the arrow, what's done to what it has picked.
            // The clean view has the player's alone: the tool's bars
            // are tools, and gone with the rest. (In Split, over the
            // tag at the foot of the half.)
            let mut view = tab.canvas.view;
            if in_split {
                view.max.y -= crate::teacher::TAGS;
            }
            if let Some(player) = &mut tab.player {
                self.selection_bar.shut(&mut tab.document);
                let shows = &mut self.player_shows;
                match player::show(&ctx, view, player, shows, &tab.document, self.clean) {
                    Some(player::Asked::Close) => self.close_player(),
                    Some(player::Asked::HidePanels) => self.toggle_players_panels(),
                    None => {}
                }
            } else if tab.canvas.sets_stitches().is_some() {
                // (An object's stitches set by hand have the bar while
                // they show.)
                self.selection_bar.shut(&mut tab.document);
                let set = tab.canvas.stitches_set(&tab.document);
                match crate::by_hand::bar(&ctx, view, set) {
                    Some(crate::by_hand::Asked::Done) => tab.canvas.close_stitches(&mut tab.document, true),
                    Some(crate::by_hand::Asked::Reset) => tab.canvas.reset_stitches(&mut tab.document),
                    None => {}
                }
                // (Done has the tool there was taken in hand again.)
                if let Some(tool) = tab.canvas.tool_wanted() {
                    self.tools.take(tool);
                }
            } else if self.panels.stitch.aiming {
                // (The fill angle tool has the bar while it's on.)
                self.selection_bar.shut(&mut tab.document);
                if crate::rows::bar(&ctx, view, &tab.document) {
                    self.panels.stitch.aiming = false;
                }
            } else if self.panels.stitch.guiding {
                // (So do a Flow Run's guides.)
                self.selection_bar.shut(&mut tab.document);
                let picked = tab.canvas.guide_picked(&tab.document);
                match crate::guides::bar(&ctx, view, &tab.document, picked) {
                    Some(crate::guides::Asked::Done) => self.panels.stitch.guiding = false,
                    Some(crate::guides::Asked::Reverse) => {
                        tab.canvas.reverse_guide(&mut tab.document);
                    }
                    Some(crate::guides::Asked::Delete) => {
                        tab.canvas.delete_guide(&mut tab.document);
                    }
                    None => {}
                }
            } else if let Some(marker) = self.panels.stitch.marking {
                // (And a point, while it waits for its press.)
                self.selection_bar.shut(&mut tab.document);
                if crate::ends::bar(&ctx, view, marker) {
                    self.panels.stitch.marking = None;
                }
            } else if self.panels.stitch.ordering {
                // (And Set Order, while the parts are clicked.)
                self.selection_bar.shut(&mut tab.document);
                match crate::order::bar(&ctx, view) {
                    Some(crate::order::Asked::Done) => {
                        tab.canvas.keep_order(&mut tab.document);
                        self.panels.stitch.ordering = false;
                    }
                    Some(crate::order::Asked::Cancel) => {
                        tab.canvas.give_up_order(&mut tab.document);
                        self.panels.stitch.ordering = false;
                    }
                    None => {}
                }
            } else if self.clean {
                self.selection_bar.shut(&mut tab.document);
            } else {
                let tool = self.tools.in_hand();
                let measured = tab.canvas.work.measured();
                let repeating = crate::settings_bar::Repeating {
                    picked: !tab.document.selection().is_empty(),
                    going: tab.canvas.repeat_said(&tab.document),
                };
                let rotating = crate::settings_bar::Rotating {
                    can: tab.canvas.turn_point(&tab.document, tool).is_some(),
                    turning: tab.canvas.work.turned_by(),
                };
                // What's picked being objects with their reflections,
                // the Repeat tool's Distance is how far apart they are,
                // and moves the reflections where it's set: one change,
                // once it's let go.
                let reflected = (tool == Tool::Repeat && self.tools.set.repeat_way == RepeatWay::Mirror)
                    .then(|| tab.document.reflection())
                    .flatten();
                if let Some((_, apart)) = reflected {
                    self.tools.set.mirror_apart = apart;
                }
                let set = &mut self.tools.set;
                let asked = crate::settings_bar::show(&ctx, view, tool, set, unit, measured, repeating, rotating);
                if let Some((_, apart)) = reflected
                    && (self.tools.set.mirror_apart - apart).abs() > 1e-6
                {
                    self.reflecting = tab.document.set_reflection(self.tools.set.mirror_apart);
                } else if self.reflecting && !ctx.input(|input| input.pointer.any_down()) {
                    self.reflecting = false;
                    tab.document.settle();
                }
                match asked {
                    Some(crate::settings_bar::Asked::Mirror(way)) => {
                        let apart = self.tools.set.mirror_apart;
                        tab.canvas.repeat_mirrored(way, apart, &mut tab.document);
                    }
                    // What's picked, or a copy of it, turned by the
                    // Rotate tool's angle about its point.
                    Some(crate::settings_bar::Asked::Turn { copy }) => {
                        let degrees = self.tools.set.rotate_angle;
                        tab.canvas.turn_by(degrees, copy, &mut tab.document);
                    }
                    None => {}
                }
                if tab.canvas.work.is_typing() || self.panels.assistant.teaching() {
                    // (While its words are typed, lettering isn't
                    // turned, copied or taken away by the arrow's bar.
                    // Nor is the bar there in teaching mode, where
                    // things are shown how, not done at a press.)
                    self.selection_bar.shut(&mut tab.document);
                } else {
                    (self.selection_bar).show(&ctx, view, tool, &mut tab.canvas, &mut tab.document, unit);
                }
            }
            if let Some(asked) = threaded {
                self.give(asked);
            }
            self.list_issues(&ctx);
        }
        self.teach_over(&ctx);
        for command in commands {
            self.run(command, &ctx);
        }
        match adding {
            // (The teacher's own hand, with the picture its step names:
            // laid from memory, with nothing asked.)
            Some(Addition::ReferenceImage) if self.lesson_lays() => {}
            Some(Addition::ReferenceImage) if self.lesson_refuses("A picture asked for as a file") => {}
            Some(Addition::ReferenceImage) => self.ask_for_reference_image(),
            None => {}
        }
        // The Gantt chart is drawn before the player sews on, or is
        // stepped, or opened or closed: where it's gone since, the chart
        // is drawn again, its needle there.
        if let Some(drawn) = charted
            && drawn != self.tabs[self.current].player.map(|player| player.at)
        {
            ctx.request_repaint();
        }
        // The pictures laid on the cloths of the designs that are open
        // are the ones kept to draw.
        references::keep_only(
            &ctx,
            self.tabs.iter().map(|tab| &tab.document.design),
            self.early_image(),
        );
        let title = match self.at_home {
            true => "Broidy".to_string(),
            false => format!("{} — Broidy", self.document().title()),
        };
        if title != self.titled {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.titled = title;
        }
        // (Drawn whole once: it's started.)
        self.settle_update(&ctx);
    }

    /// Once, as the window has first been drawn: says this version has
    /// started, where it's a newer one put in place and waited for (the
    /// one before is taken away then), and sees to what an update left
    /// (see [`crate::install::settle`]). The version before, put back
    /// where a newer one didn't start, says so, once. A newer version
    /// given up on before it said it started closes at once, with
    /// nothing asked: the one before is back. The designs an update
    /// kept, open since the app started, are let go of.
    fn settle_update(&mut self, ctx: &egui::Context) {
        if std::mem::replace(&mut self.update_settled, true) {
            return;
        }
        let marks = self.updates.means.marks.clone();
        let settled = crate::install::settle(marks.as_ref(), &self.updates.means.copy, update::VERSION);
        match &settled {
            crate::install::Settled::GivenUp => {
                self.giving_way = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            crate::install::Settled::PutBack(newer) => {
                self.notice = Some(Notice {
                    title: words().didnt_start(newer),
                    lines: vec![words().put_back.to_string()],
                });
            }
            crate::install::Settled::AsEver | crate::install::Settled::Started => {}
        }
        // (What was downloaded for an update that's over is old now.)
        let over = matches!(
            settled,
            crate::install::Settled::Started | crate::install::Settled::PutBack(_)
        );
        if over && self.updates.means.copy.updates_itself() {
            let _ = std::fs::remove_dir_all(&self.updates.means.room);
        }
        if let Some(marks) = marks {
            crate::relaunch::forget(&marks.designs());
        }
    }

    /// Opens the designs an update kept as the app closed for this
    /// version (or for a newer one that didn't start), in their tabs, in
    /// place of the new design it starts with: each as it was, saved or
    /// not, the one that was showing showing, in the work area.
    fn reopen_kept(&mut self) {
        let Some(marks) = &self.updates.means.marks else {
            return;
        };
        let (documents, showing) = crate::relaunch::take(&marks.designs());
        if documents.is_empty() {
            return;
        }
        // (A new design is called after those that are open.)
        let untitled = words().untitled;
        self.made = (documents.iter())
            .filter(|document| document.is_unnamed())
            .filter_map(|document| match document.design.name.strip_prefix(untitled)?.trim() {
                "" => Some(1),
                number => number.parse::<usize>().ok(),
            })
            .max()
            .unwrap_or(0);
        self.tabs = documents.into_iter().map(Tab::of).collect();
        self.current = showing.min(self.tabs.len() - 1);
        (self.spare, self.at_home, self.reveal_tab) = (false, false, true);
    }

    /// Keeps the designs open, as they are, saved or not, for the newer
    /// version to open again ([`crate::relaunch::keep`]): all but a
    /// pattern's drawing, and the new design that's there for there to
    /// be one, which nobody asked for. What's being placed or typed is
    /// in them, as it is when one is saved.
    fn keep_designs(&mut self) -> Result<(), String> {
        let Some(marks) = self.updates.means.marks.clone() else {
            return Ok(());
        };
        // (The designs kept are the person's own: never the copy a
        // lesson in Split is shown on.)
        self.theirs_in_front();
        for tab in 0..self.tabs.len() {
            self.finish_work(tab);
        }
        let spare = self.spare;
        let kept: Vec<usize> = (0..self.tabs.len())
            .filter(|at| self.tabs[*at].pattern.is_none() && !(spare && !self.tabs[*at].document.unsaved()))
            .collect();
        let showing = kept.iter().position(|at| *at == self.current).unwrap_or(0);
        let mut documents: Vec<&mut Document> = (self.tabs.iter_mut().enumerate())
            .filter(|(at, _)| kept.contains(at))
            .map(|(_, tab)| &mut tab.document)
            .collect();
        crate::relaunch::keep(&marks.designs(), &mut documents, showing)
    }

    /// Adds a color table from its file (a GIMP palette) to the charts
    /// of threads, and has it be the one browsed. One that isn't a
    /// table, or has no colors, is said so.
    pub fn add_color_table(&mut self, file: &Path) {
        let said = words();
        let why = match self.settings.add_chart(file) {
            Ok(_) => return,
            Err(threads::NoTable::NotOne) => said.not_a_color_table,
            Err(threads::NoTable::Empty) => said.color_table_empty,
        };
        self.notice = Some(Notice {
            title: format!("{} “{}”", said.couldnt_add, name_of(file)),
            lines: vec![why.to_string()],
        });
    }

    /// Does what was asked for in the tools' bar, in the design that's
    /// showing.
    pub fn give(&mut self, asked: Asked) {
        // (A lesson stays within the design.)
        let leaves = matches!(
            asked,
            Asked::Agents
                | Asked::Assistant
                | Asked::ColorTable
                | Asked::ColorTables
                | Asked::MoreShapes
                | Asked::Extension(_)
        );
        if leaves && self.lesson_refuses("That button") {
            return;
        }
        let document = &mut self.tabs[self.current].document;
        match asked {
            // The thread of what's drawn from now on, and of what's picked.
            // (And the latest of the ones chosen lately.)
            // (A thread of a maker's chart is that spool in the design.)
            Asked::Thread(thread) => {
                self.settings.used(&thread);
                document.rethread(thread.color, thread.spool());
                document.set_thread_in_hand(thread.color, thread.spool());
                self.tools.set_thread(thread);
            }
            Asked::NewColor => self.new_color = Some(NewColor::default()),
            Asked::Agents => self.agents.open(),
            // (While a lesson's bar is up, it's the bar's field for a
            // question to the teacher.)
            Asked::Assistant => {
                if !self.asks_on_bar() {
                    self.toggle_panel(Panel::Assistant);
                }
            }
            // (Run where the bar is shown, as its item in the menu is.)
            Asked::Extension(_) => {}
            // A color table's file is asked for, and added to the
            // charts of threads.
            Asked::ColorTable => {
                let said = words();
                let barred = crate::rehearsal::bars("a dialog");
                let asked = (!barred)
                    .then(|| {
                        crate::dialog::new()
                            .add_filter(said.color_tables, &[threads::TABLE_EXTENSION])
                            .pick_file()
                    })
                    .flatten();
                if let Some(file) = asked {
                    self.add_color_table(&file);
                }
            }
            // The folder they're kept in, made where there's none yet,
            // in the system's own window of files.
            Asked::ColorTables => {
                if let Some(folder) = self.settings.charts_folder() {
                    let _ = std::fs::create_dir_all(&folder);
                    update::show_page(&folder.to_string_lossy());
                }
            }
            // A shape in the middle of the hoop, as large as suits it
            // (see shapes::side), picked, with Select in hand to move
            // it: filled; an emblem all it's made of, a group; a drawing
            // of lines its lines, sewn where they're drawn. (And the
            // latest of the ones added lately.)
            Asked::Shape(shape) => {
                self.settings.used_shape(&shape.id);
                let hoop = document.design.hoop;
                let side = shapes::side(&shape, hoop.width, hoop.height);
                let objects = shapes::objects(&shape, side, self.tools.thread());
                let ids = document.add_together(objects, shape.title());
                document.select(&ids);
                self.tools.take(Tool::Select);
            }
            Asked::MoreShapes => self.shape_gallery = Some(ShapeGallery::new(&self.settings)),
        }
    }

    /// The list of what's likely to go wrong when the design is sewn,
    /// while it's open: one about a layer, chosen, picks that layer out
    /// with the arrow in hand (the cloth shows what's picked best with
    /// it), brings its row into sight and closes the list.
    fn list_issues(&mut self, ctx: &egui::Context) {
        if !self.listing_issues {
            return;
        }
        // (The agent the Agent panel is set up for, if it's there to
        // ask: not while the AI features are off.)
        let agent = if self.settings.ai_off {
            None
        } else {
            self.panels.assistant.ready(ctx, &self.settings)
        };
        let asking = agent.map(|agent| issues::Asking {
            agent: agent.name(),
            busy: self.panels.assistant.glance().0,
        });
        let tab = &mut self.tabs[self.current];
        let design = tab.goes_by();
        let document = &mut tab.document;
        let listed = issues::list(
            ctx,
            &issues::told(document),
            &issues::ignored(document),
            &mut self.showing_ignored,
            asking.as_ref(),
        );
        // One of the list, by where it is among those told of (or,
        // `of_ignored`, among the ignored): the object it's about and
        // its kind.
        let which = |document: &Document, of_ignored: bool, index: usize| {
            let issues = if of_ignored {
                document.ignored_issues()
            } else {
                document.issues()
            };
            (issues.get(index)).map(|issue| (issue.object, issue.problem.kind()))
        };
        match listed {
            // Under an issue: it's not told of again, or it is; or the
            // sliver it's about is filled. The list stays as it is,
            // for the next.
            Some(Listed::Ignore(index)) => {
                if let Some((object, kind)) = which(document, false, index) {
                    document.ignore_issue(object, kind);
                }
            }
            Some(Listed::Restore(index)) => {
                if let Some((object, kind)) = which(document, true, index) {
                    document.restore_issue(object, kind);
                }
            }
            Some(Listed::CloseGap(index)) => {
                if let Some((Some(id), _)) = which(document, false, index) {
                    document.close_gaps(id);
                }
            }
            Some(Listed::Layer(id)) => {
                document.select(&[id]);
                self.tools.take(Tool::Select);
                // (Out beside its icon, where the panels are put away.)
                self.panels.reveal(id, &mut self.settings);
                self.listing_issues = false;
            }
            // The agent is asked to put one right: the list is put
            // away, the layer it's about picked for the agent and the
            // person both to see which, and the Agent panel shown with
            // what's asked, as the agent sets about it.
            Some(Listed::Fix(which)) => {
                let asked = (issues::told(document).get(which)).map(|(issue, layer)| {
                    (
                        issue.object,
                        issues::asked_to_fix(issue, *layer, &design, &document.title()),
                    )
                });
                if let Some((object, (shown, asked))) = asked {
                    if let Some(id) = object {
                        document.select(&[id]);
                        self.tools.take(Tool::Select);
                    }
                    if self.settings.is_closed(Panel::Assistant.name()) {
                        self.panels.bring(Panel::Assistant, &mut self.settings);
                        (self.clean, self.clean_for_player) = (false, false);
                    }
                    (self.panels.assistant).ask(shown, asked, ctx, &mut self.settings);
                }
                self.listing_issues = false;
            }
            // The agent is asked to put every one told of right, as it's
            // asked of one: the layers they're about picked, and those
            // that are ignored left out, whether they're shown or not.
            Some(Listed::FixAll) => {
                let told = issues::told(document);
                let objects: Vec<ObjectId> = (told.iter())
                    .filter_map(|(issue, layer)| layer.and(issue.object))
                    .collect();
                let (shown, asked) = issues::asked_to_fix_all(&told, &design, &document.title());
                if !objects.is_empty() {
                    document.select(&objects);
                    self.tools.take(Tool::Select);
                }
                if self.settings.is_closed(Panel::Assistant.name()) {
                    self.panels.bring(Panel::Assistant, &mut self.settings);
                    (self.clean, self.clean_for_player) = (false, false);
                }
                (self.panels.assistant).ask(shown, asked, ctx, &mut self.settings);
                // (It opens again with the ignored hidden, as after Done.)
                (self.listing_issues, self.showing_ignored) = (false, false);
            }
            Some(Listed::Done) => (self.listing_issues, self.showing_ignored) = (false, false),
            None => {}
        }
    }

    /// The menu bar, where it's in the window.
    fn menu(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        let colors = theme::palette(ui.ctx());
        egui::Panel::top("menu")
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(colors.bar)
                    .inner_margin(egui::Margin::symmetric(6, 2)),
            )
            .show(ui, |ui| {
                crate::teacher::mark(ui.ctx(), crate::teacher::Region::Menus, ui.max_rect());
                egui::MenuBar::new().ui(ui, |ui| {
                    ui.menu_button(words().file, |ui| {
                        ui.set_min_width(220.0);
                        let item = |ui: &mut Ui, name: &str, shortcut: Option<&KeyboardShortcut>| {
                            let mut button = egui::Button::new(name);
                            if let Some(shortcut) = shortcut {
                                button = button.shortcut_text(ui.ctx().format_shortcut(shortcut));
                            }
                            ui.add(button).clicked()
                        };
                        if item(ui, words().new, Some(&NEW)) {
                            commands.push(Command::New);
                        }
                        if item(ui, &format!("{}…", words().open), Some(&OPEN)) {
                            commands.push(Command::Open);
                        }
                        ui.menu_button(words().open_recent, |ui| {
                            ui.set_min_width(240.0);
                            if self.settings.recent.is_empty() {
                                ui.add_enabled(false, egui::Button::new(words().nothing_opened_lately));
                            }
                            for file in self.settings.recent_listed() {
                                let shown = ui.button(name_of(file)).on_hover_text(file.to_string_lossy());
                                if shown.clicked() {
                                    commands.push(Command::OpenFile(file.clone()));
                                }
                            }
                        });
                        // A file added to the design that's showing,
                        // waiting where there's none to add to.
                        let import = egui::Button::new(format!("{}…", words().import))
                            .shortcut_text(ui.ctx().format_shortcut(&IMPORT));
                        if ui.add_enabled(self.can_import(ui.ctx()), import).clicked() {
                            commands.push(Command::Import);
                        }
                        if item(ui, words().gallery, None) {
                            commands.push(Command::Gallery);
                        }
                        ui.separator();
                        if item(ui, words().save, Some(&SAVE)) {
                            commands.push(Command::Save);
                        }
                        if item(ui, &format!("{}…", words().save_as), Some(&SAVE_AS)) {
                            commands.push(Command::SaveAs);
                        }
                        ui.separator();
                        if item(ui, &format!("{}…", words().export), Some(&EXPORT)) {
                            commands.push(Command::Export);
                        }
                        if item(ui, &format!("{}…", words().send.title), None) {
                            commands.push(Command::Send);
                        }
                        // Print, which opens as Open Recent does: the
                        // design's production worksheet, with its key,
                        // and its placement template, each waiting with
                        // no design showing or nothing sewn.
                        ui.menu_button(words().template.print_it, |ui| {
                            ui.set_min_width(200.0);
                            let said = &words().template;
                            let can = self.can_print_template();
                            let worksheet = egui::Button::new(format!("{}…", said.worksheet_item))
                                .shortcut_text(ui.ctx().format_shortcut(&PRINT));
                            if ui.add_enabled(can, worksheet).clicked() {
                                commands.push(Command::PrintWorksheet);
                            }
                            let template = egui::Button::new(format!("{}…", said.template_item));
                            if ui.add_enabled(can, template).clicked() {
                                commands.push(Command::PrintTemplate);
                            }
                        });
                    });
                    // A drawing copied in another program pasted
                    // into the design; and, under a line, what's done
                    // to what's picked: made one group, or let out of
                    // its groups, each waiting while there's none to
                    // make or to let go.
                    ui.menu_button(words().edit, |ui| {
                        let said = words();
                        ui.set_width(230.0);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let can = self.edits(ui.ctx());
                        let picked = can && !self.tabs[self.current].document.selection().is_empty();
                        for (name, keys, can, command) in [
                            (said.cut, &CUT, picked, Command::Cut),
                            (said.copy, &COPY, picked, Command::Copy),
                            (said.paste, &PASTE, can, Command::Paste),
                        ] {
                            let keys = ui.ctx().format_shortcut(keys);
                            let row = ui.add_enabled_ui(can, |ui| widgets::menu_row(ui, name, Some(&keys), None));
                            if row.inner.clicked() {
                                commands.push(command);
                            }
                        }
                        ui.add_space(3.0);
                        ui.separator();
                        ui.add_space(3.0);
                        for (name, keys, can, command) in [
                            (
                                said.group,
                                &selection_bar::GROUP,
                                self.can_group(ui.ctx()),
                                Command::Group,
                            ),
                            (
                                said.ungroup,
                                &selection_bar::UNGROUP,
                                self.can_ungroup(ui.ctx()),
                                Command::Ungroup,
                            ),
                        ] {
                            let keys = ui.ctx().format_shortcut(keys);
                            let row = ui.add_enabled_ui(can, |ui| widgets::menu_row(ui, name, Some(&keys), None));
                            if row.inner.clicked() {
                                commands.push(command);
                            }
                        }
                        // Under a line: the lettering picked made
                        // shapes like any other, and shapes made so
                        // made lettering again, each waiting while
                        // there's none picked.
                        ui.add_space(3.0);
                        ui.separator();
                        ui.add_space(3.0);
                        for (name, keys, can, command) in [
                            (
                                said.create_outlines,
                                Some(&CREATE_OUTLINES),
                                self.can_create_outlines(ui.ctx()),
                                Command::CreateOutlines,
                            ),
                            (
                                said.restore_lettering,
                                None,
                                self.can_restore_lettering(ui.ctx()),
                                Command::RestoreLettering,
                            ),
                        ] {
                            let keys = keys.map(|keys| ui.ctx().format_shortcut(keys));
                            let row = ui.add_enabled_ui(can, |ui| widgets::menu_row(ui, name, keys.as_deref(), None));
                            if row.inner.clicked() {
                                commands.push(command);
                            }
                        }
                        // Under a line, at the menu's foot: what's
                        // set once for this computer. (Where the
                        // menu is the system's, it's in the app's own.)
                        ui.add_space(3.0);
                        ui.separator();
                        ui.add_space(3.0);
                        let name = format!("{}…", said.settings.title);
                        let keys = ui.ctx().format_shortcut(&SETTINGS);
                        if widgets::menu_row(ui, &name, Some(&keys), None).clicked() {
                            commands.push(Command::Settings);
                        }
                    });
                    // What the cloth is seen at, and which of the
                    // panels are shown: each with a check while it is.
                    ui.menu_button(words().view, |ui| {
                        let said = words();
                        ui.set_width(230.0);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for (name, keys, command) in [
                            (said.view_zoom_in, &ZOOM_IN, Command::ZoomIn),
                            (said.view_zoom_out, &ZOOM_OUT, Command::ZoomOut),
                            (said.zoom_to_fit, &FIT, Command::ZoomToFit),
                            (said.actual_size, &ACTUAL_SIZE, Command::ActualSize),
                        ] {
                            let keys = ui.ctx().format_shortcut(keys);
                            if widgets::menu_row(ui, name, Some(&keys), None).clicked() {
                                commands.push(command);
                            }
                        }
                        let line = |ui: &mut Ui| {
                            ui.add_space(3.0);
                            ui.separator();
                            ui.add_space(3.0);
                        };
                        // Between two lines, what the eye in the foot
                        // turns on and off, in its order, each with a
                        // check while it's shown, and after the rulers
                        // the guides, apart from them. The grid is the
                        // design's own: it waits where none is showing.
                        line(ui);
                        let (grid, look) = (self.grid_shown(), self.settings.look);
                        for (name, shown, command) in [
                            (said.grid, grid, Command::Grid),
                            (said.rulers, Some(self.rulers_shown()), Command::Rulers),
                            (said.guides, Some(self.guides_shown()), Command::Guides),
                            (said.view_needle_points, Some(look.needle_points), Command::NeedlePoints),
                            (said.view_jump_stitches, Some(look.jumps), Command::JumpStitches),
                            (
                                said.view_realistic_thread,
                                Some(look.realistic_thread),
                                Command::RealisticThread,
                            ),
                            (said.view_sewing_order, Some(look.sewing_order), Command::SewingOrder),
                            (said.view_sewing_area, Some(look.sewing_area), Command::SewingArea),
                            (said.view_density_heatmap, Some(look.density), Command::DensityHeatmap),
                        ] {
                            // (The guides' alone have keys.)
                            let keys = (command == Command::Guides).then(|| ui.ctx().format_shortcut(&GUIDES));
                            let row = ui.add_enabled_ui(shown.is_some(), |ui| {
                                widgets::menu_row(ui, name, keys.as_deref(), Some(shown.unwrap_or(false)))
                            });
                            if row.inner.clicked() {
                                commands.push(command);
                            }
                        }
                        // The guides of the design that's showing,
                        // taken off its cloth: it waits where there's
                        // none.
                        let row = ui.add_enabled_ui(self.has_guides(), |ui| {
                            widgets::menu_row(ui, said.clear_ruled, None, None)
                        });
                        if row.inner.clicked() {
                            commands.push(Command::ClearGuides);
                        }
                        // The Gantt chart under the cloth, the same
                        // way, between two lines of its own.
                        line(ui);
                        if widgets::menu_row(ui, said.gantt_chart, None, Some(self.settings.gantt)).clicked() {
                            commands.push(Command::Gantt);
                        }
                        line(ui);
                        for panel in Panel::ALL {
                            let shown = self.panel_shown(panel);
                            if widgets::menu_row(ui, panel.title(), None, Some(shown)).clicked() {
                                commands.push(Command::Panel(panel));
                            }
                        }
                        // Under a line of its own, the Agent panel to
                        // write in, with its keys: it waits while the
                        // AI features are off.
                        line(ui);
                        let keys = ui.ctx().format_shortcut(&ASK_AGENT);
                        let can = self.can_ask_agent(ui.ctx());
                        let row = ui.add_enabled_ui(can, |ui| {
                            widgets::menu_row(ui, said.assistant.ask_agent, Some(&keys), None)
                        });
                        if row.inner.clicked() {
                            commands.push(Command::AskAgent);
                        }
                    });
                    // The extensions there are, each to run on the
                    // design that's showing, waiting where none is
                    // (and one whose file couldn't be read, always:
                    // why is said to hover for); and, under a line,
                    // the folder they're kept in.
                    ui.menu_button(words().extensions.menu, |ui| {
                        let said = &words().extensions;
                        ui.set_width(230.0);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let can = self.runs_extensions(ui.ctx());
                        let kept = extensions::folder(&self.settings).is_some();
                        let listed = self.extensions.list(&self.settings);
                        if listed.is_empty() {
                            ui.add_enabled_ui(false, |ui| widgets::menu_row(ui, said.none, None, None));
                        }
                        for extension in listed {
                            match &extension.manifest {
                                Ok(manifest) => {
                                    let row = ui.add_enabled_ui(can, |ui| {
                                        let named = match manifest.params.is_empty() {
                                            true => manifest.name.clone(),
                                            false => format!("{}…", manifest.name),
                                        };
                                        widgets::menu_row(ui, &named, None, None)
                                    });
                                    let row = match manifest.description.trim() {
                                        "" => row.inner,
                                        about => row.inner.on_hover_text(about),
                                    };
                                    if row.clicked() {
                                        commands.push(Command::Extension(extension.id.clone()));
                                    }
                                }
                                Err(why) => {
                                    let named = said.cant_be_read.replace("{name}", &extension.id);
                                    ui.add_enabled_ui(false, |ui| widgets::menu_row(ui, &named, None, None))
                                        .inner
                                        .on_disabled_hover_text(why);
                                }
                            }
                        }
                        ui.add_space(3.0);
                        ui.separator();
                        ui.add_space(3.0);
                        // The ones there are to download; one added
                        // from where it is on the computer; the window
                        // that lists them; and their folder.
                        if widgets::menu_row(ui, said.get, None, None).clicked() {
                            commands.push(Command::GetExtensions);
                        }
                        let row = ui.add_enabled_ui(kept, |ui| widgets::menu_row(ui, said.add, None, None));
                        if row.inner.clicked() {
                            commands.push(Command::AddExtension);
                        }
                        if widgets::menu_row(ui, said.manage, None, None).clicked() {
                            commands.push(Command::ManageExtensions);
                        }
                        let row = ui.add_enabled_ui(kept, |ui| widgets::menu_row(ui, said.open_folder, None, None));
                        if row.inner.clicked() {
                            commands.push(Command::ExtensionsFolder);
                        }
                    });
                    // What the window itself does: fill the screen,
                    // or come back out of that.
                    ui.menu_button(words().window, |ui| {
                        let said = words();
                        ui.set_width(230.0);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let full = ui.ctx().input(|input| input.viewport().fullscreen.unwrap_or(false));
                        let name = if full {
                            said.exit_full_screen
                        } else {
                            said.enter_full_screen
                        };
                        let keys = ui.ctx().format_shortcut(&FULL_SCREEN);
                        if widgets::menu_row(ui, name, Some(&keys), None).clicked() {
                            commands.push(Command::FullScreen);
                        }
                    });
                    // About the app: what it is, what's new in this
                    // version of it and, under a line, a message to
                    // the people who make it.
                    ui.menu_button(words().help, |ui| {
                        let said = words();
                        ui.set_width(230.0);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        if widgets::menu_row(ui, said.about, None, None).clicked() {
                            commands.push(Command::About);
                        }
                        // (Where the menu is the system's, this is in
                        // the app's own menu, under About.)
                        if widgets::menu_row(ui, said.check_for_updates, None, None).clicked() {
                            commands.push(Command::CheckForUpdates);
                        }
                        if widgets::menu_row(ui, said.whats_new, None, None).clicked() {
                            commands.push(Command::WhatsNew);
                        }
                        ui.add_space(3.0);
                        ui.separator();
                        ui.add_space(3.0);
                        if widgets::menu_row(ui, said.contact_support, None, None).clicked() {
                            commands.push(Command::ContactSupport);
                        }
                    });
                });
            });
    }

    /// The work area's bar, under the menu: the way back to the start
    /// screen, the gallery, Save and Export, as buttons with their
    /// names; then Undo and Redo, how the cloth is shown, and the
    /// player. (The start screen and the gallery have bars of their
    /// own, not this one.)
    fn bar(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let key = |shortcut: &KeyboardShortcut| ui.ctx().format_shortcut(shortcut);
        let hints = [
            said.your_designs.to_string(),
            said.gallery.to_string(),
            format!("{} ({})", said.save, key(&SAVE)),
            format!("{} ({})", said.undo, key(&UNDO)),
            format!("{} ({})", said.redo, key(&REDO)),
            format!("{} ({})", said.export, key(&EXPORT)),
        ];
        // What there is to go back over, and to make again, in the
        // design that's showing.
        let tab = &self.tabs[self.current];
        let at_work = self.at_work();
        let update = self.updates.found().cloned();
        let can_undo = at_work && tab.canvas.can_undo(&tab.document);
        let can_redo = at_work && tab.canvas.can_redo(&tab.document);
        // The buttons extensions have here, and whether one runs now.
        let theirs = self.extensions.buttons(&self.settings, Place::Bar);
        let runs = self.runs_extensions(ui.ctx());
        egui::Panel::top("bar")
            .exact_size(52.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(colors.bar)
                    .inner_margin(egui::Margin::symmetric(10, 0)),
            )
            .show(ui, |ui| {
                let room = ui.max_rect().expand2(vec2(10.0, 0.0));
                crate::teacher::mark(ui.ctx(), crate::teacher::Region::Bar, room);
                ui.painter()
                    .hline(room.x_range(), room.bottom() - 0.5, Stroke::new(1.0, colors.divider));
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    // The arrow back to the start screen, the designs
                    // there are.
                    if widgets::bar_button(ui, Icon::Back, said.to_designs, &hints[0], false).clicked() {
                        commands.push(Command::Designs);
                    }
                    if widgets::bar_button(ui, Icon::Gallery, said.gallery, &hints[1], false).clicked() {
                        commands.push(Command::Gallery);
                    }
                    if widgets::bar_button(ui, Icon::Save, said.save, &hints[2], false).clicked() {
                        commands.push(Command::Save);
                    }
                    if widgets::bar_button(ui, Icon::Export, said.export, &hints[5], false).clicked() {
                        commands.push(Command::Export);
                    }
                    // (Told by its name in full: the Agent panel has a
                    // Send of its own.)
                    if widgets::bar_button_called(ui, Icon::Send, said.send.send, said.send.title).clicked() {
                        commands.push(Command::Send);
                    }
                    // A line, then back and forth over the changes.
                    ui.add_space(4.0);
                    widgets::rule(ui, 28.0);
                    ui.add_space(4.0);
                    if widgets::bar_button_when(ui, Icon::Undo, said.undo, &hints[3], false, can_undo).clicked() {
                        commands.push(Command::Undo);
                    }
                    if widgets::bar_button_when(ui, Icon::Redo, said.redo, &hints[4], false, can_redo).clicked() {
                        commands.push(Command::Redo);
                    }
                    // Another line, then how the design is shown on the
                    // cloth: one of the three, always.
                    ui.add_space(4.0);
                    widgets::rule(ui, 28.0);
                    ui.add_space(4.0);
                    let playing = at_work && self.tabs[self.current].player.is_some();
                    for (view, icon, (name, called)) in [
                        (ClothView::Shapes, Icon::ViewShapes, said.shapes_view),
                        (ClothView::Thread, Icon::ViewThread, said.thread_view),
                        (ClothView::Lines, Icon::ViewLines, said.lines_view),
                    ] {
                        let chosen = at_work && self.view == view;
                        // (Not shapes while the player's open: it sews stitches.)
                        let enabled = at_work && !(playing && view == ClothView::Shapes);
                        if widgets::bar_choice(ui, icon, name, called, chosen, enabled).clicked() {
                            self.view = view;
                        }
                    }
                    // And the design sewn a stitch at a time, to watch.
                    if widgets::bar_choice(ui, Icon::Player, said.player, said.player, playing, at_work).clicked() {
                        self.toggle_player();
                    }
                    // Past one more line, the buttons extensions have
                    // here, each to run its extension: as many as
                    // there's room for before what's at the bar's
                    // right end. (The rest are in the menu, as all are.)
                    let kept = RIGHT_END + if update.is_some() { UPDATE_ROOM } else { 0.0 };
                    let mut room = ui.available_width() - kept - 9.0;
                    let mut lined = false;
                    for extension in &theirs {
                        room -= widgets::bar_button_wide(ui, &extension.name) + 4.0;
                        if room < 0.0 {
                            break;
                        }
                        if !std::mem::replace(&mut lined, true) {
                            ui.add_space(4.0);
                            widgets::rule(ui, 28.0);
                            ui.add_space(4.0);
                        }
                        let (picture, name) = (extension.picture(), &extension.name);
                        if widgets::bar_button_pictured(ui, picture, name, &extension.about, runs).clicked() {
                            commands.push(Command::Extension(extension.id.clone()));
                        }
                    }
                    // At the bar's right end: the panels docked down a
                    // side of the work area put away, and brought back.
                    // (Not those that float: there's nothing for it to
                    // do while they do, nor while the view is clean.)
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // (Of the panels that are shown at all.)
                        let at: Vec<Dock> = (Panel::ALL.into_iter())
                            .filter(|panel| self.panel_shown(*panel))
                            .map(|panel| self.settings.at(panel.name()))
                            .collect();
                        let docked = at.iter().any(|at| *at != Dock::Float);
                        let hidden = self.settings.panels_hidden && docked;
                        // (Its picture is of the side they're at: the
                        // left, where none is at the right.)
                        let left = docked && !at.contains(&Dock::Right);
                        let (icon, name) = match (hidden, left) {
                            (true, false) => (Icon::ShowPanel, said.show_panel),
                            (false, false) => (Icon::HidePanel, said.hide_panel),
                            (true, true) => (Icon::ShowPanelLeft, said.show_panel),
                            (false, true) => (Icon::HidePanelLeft, said.hide_panel),
                        };
                        let can = at_work && docked && !self.clean;
                        if widgets::icon_button_when(ui, icon, name, 32.0, can).clicked() {
                            self.settings.hides_panels(!hidden);
                        }
                        // Beside it, the clean view: the cloth without
                        // the tools or any of the panels, docked or
                        // floating; pressed again, they're back as
                        // they were.
                        let clean = self.clean;
                        let pressed = widgets::icon_button_chosen_when(
                            ui,
                            Icon::CleanView,
                            said.clean_view,
                            32.0,
                            clean,
                            at_work,
                        );
                        if pressed.clicked() {
                            // (Its own from now on, not the player's.)
                            self.clean = !clean;
                            self.clean_for_player = false;
                        }
                        // And beside that, once there's a newer version
                        // of the app, the way to it: its page, where
                        // it's read about and downloaded.
                        if let Some(release) = &update {
                            ui.add_space(8.0);
                            update::button(ui, release);
                        }
                    });
                });
            });
    }

    /// The designs that are open, as tabs along the top of the work
    /// area: each with its name and, on the one showing or pointed at, a
    /// cross to close it; the mouse's middle button, clicked on a tab,
    /// closes it too. One pressed and dragged along is put where
    /// it's dragged to among the rest, as it goes. After the last, a
    /// plus: a new design, in a tab of its own.
    fn tab_strip(&mut self, ui: &mut Ui) {
        let colors = theme::palette(ui.ctx());
        let (mut show, mut close, mut new) = (None, None, false);
        let mut held = self.tab_held.filter(|held| *held < self.tabs.len());
        let mut places = Vec::with_capacity(self.tabs.len());
        let reveal = std::mem::take(&mut self.reveal_tab);
        egui::Panel::top("tabs")
            .exact_size(TAB_TALL)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(colors.bar))
            .show(ui, |ui| {
                let room = ui.max_rect();
                let line = Stroke::new(1.0, colors.divider);
                // Under them all but the one showing, the line the bar ends in.
                ui.painter().hline(room.x_range(), room.bottom() - 0.5, line);
                egui::ScrollArea::horizontal()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.horizontal(|ui| {
                            for (i, tab) in self.tabs.iter().enumerate() {
                                let is_showing = i == self.current;
                                let title = tab.document.title();
                                let weight = if is_showing { SEMIBOLD } else { MEDIUM };
                                let ink = if is_showing { colors.text } else { colors.text_secondary };
                                let name = widgets::fitted(ui, &title, theme::font(12.0, weight), ink, 170.0);
                                // Changes that aren't saved: a dot before its name.
                                // (The person's own, where a lesson in
                                // Split has its copy in front.)
                                let own = (self.teacher.split.as_ref())
                                    .filter(|split| split.teachers && split.tab == tab.id)
                                    .map_or(&tab.document, |split| &split.other.document);
                                let dot = if own.unsaved() { UNSAVED_DOT + 6.0 } else { 0.0 };
                                // Its name, with room either side and for the cross.
                                let wide = (dot + name.size().x + 12.0 + 30.0).max(110.0);
                                let (rect, response) =
                                    ui.allocate_exact_size(vec2(wide, TAB_TALL), egui::Sense::click_and_drag());
                                places.push(rect);
                                // Pulled from where it was pressed, it's
                                // held, and showing.
                                if held.is_none() && panels::pulled(ui, &response) {
                                    held = Some(i);
                                    show = Some(i);
                                }
                                let cross = Rect::from_center_size(
                                    egui::pos2(rect.right() - 16.0, rect.center().y),
                                    Vec2::splat(18.0),
                                );
                                let cross_response =
                                    ui.interact(cross, response.id.with("close"), egui::Sense::click());
                                if is_showing && reveal {
                                    ui.scroll_to_rect(rect, None);
                                }
                                let said = title.clone();
                                response.widget_info(move || {
                                    egui::WidgetInfo::selected(egui::Role::Tab, true, is_showing, &said)
                                });
                                let closes = format!("{} {title}", words().close);
                                cross_response.widget_info({
                                    let closes = closes.clone();
                                    move || egui::WidgetInfo::labeled(egui::Role::Button, true, &closes)
                                });
                                let pointed_at = held == Some(i) || response.hovered() || cross_response.hovered();
                                if ui.is_rect_visible(rect) {
                                    if is_showing {
                                        // The one showing is of a piece with the rulers under it,
                                        // under a line of the accent.
                                        ui.painter().rect_filled(rect, 0.0, colors.ruler);
                                        ui.painter().hline(
                                            rect.x_range(),
                                            rect.top() + 1.0,
                                            Stroke::new(2.0, colors.accent),
                                        );
                                    } else if pointed_at {
                                        ui.painter().rect_filled(rect, 0.0, colors.quiet_fill());
                                    }
                                    ui.painter().vline(rect.right() - 0.5, rect.y_range(), line);
                                    if dot > 0.0 {
                                        let middle =
                                            egui::pos2(rect.left() + 12.0 + UNSAVED_DOT / 2.0, rect.center().y);
                                        ui.painter().circle_filled(middle, UNSAVED_DOT / 2.0, ink);
                                    }
                                    let at =
                                        egui::pos2(rect.left() + 12.0 + dot, rect.center().y - name.size().y / 2.0);
                                    ui.painter().galley(at, name, ink);
                                    if is_showing || pointed_at {
                                        if cross_response.hovered() {
                                            ui.painter().circle_filled(cross.center(), 9.0, colors.pressed_fill());
                                        }
                                        let picture = Rect::from_center_size(cross.center(), Vec2::splat(10.0));
                                        icons::paint(ui.painter(), Icon::Close, picture, colors.text_secondary);
                                    }
                                }
                                // Its cross closes it; and so does the
                                // mouse's middle button, anywhere on it.
                                let middle = response.middle_clicked() || cross_response.middle_clicked();
                                if cross_response.on_hover_text(closes).clicked() || middle {
                                    close = Some(i);
                                } else if response.clicked() {
                                    show = Some(i);
                                }
                                // The file it is, to hover for.
                                if let Some(file) = &tab.document.source {
                                    response.on_hover_text(file.to_string_lossy());
                                }
                            }
                            ui.add_space(4.0);
                            let hint = format!("{} ({})", words().new_design, ui.ctx().format_shortcut(&NEW));
                            let plus = widgets::icon_button(ui, Icon::Add, words().new_design, 24.0);
                            new = plus.on_hover_text(hint).clicked();
                            ui.add_space(4.0);
                        });
                    });
            });
        if let Some(tab) = close {
            self.close_tab(tab);
        } else if let Some(tab) = show {
            self.show_tab(tab);
        }
        // The tab that's held goes where the pointer takes it: past
        // the middle of the one beside it, it's at that one's place.
        let (pointer, down) = ui.input(|input| (input.pointer.latest_pos(), input.pointer.primary_down()));
        self.tab_held = held
            .zip(pointer)
            .filter(|_| down && close.is_none())
            .map(|(held, pointer)| {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                ui.ctx().request_repaint();
                let to = if held > 0 && pointer.x < places[held - 1].center().x {
                    held - 1
                } else if held + 1 < places.len() && pointer.x > places[held + 1].center().x {
                    held + 1
                } else {
                    held
                };
                self.move_tab(held, to);
                to
            });
        if new {
            self.new_design();
        }
    }

    /// The foot of the work area: the zoom on the left, in the middle
    /// what the design is, and at the right, while something's likely
    /// to go wrong when it's sewn, the sign that opens the list of it.
    fn foot(&mut self, ui: &mut Ui) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let Tab { document, canvas, .. } = &mut self.tabs[self.current];
        egui::Panel::bottom("foot")
            .exact_size(30.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(colors.bar)
                    .inner_margin(egui::Margin::symmetric(12, 0)),
            )
            .show(ui, |ui| {
                let room = ui.max_rect().expand2(vec2(12.0, 0.0));
                crate::teacher::mark(ui.ctx(), crate::teacher::Region::Foot, room);
                ui.painter()
                    .hline(room.x_range(), room.top() + 0.5, Stroke::new(1.0, colors.divider));
                let whole = ui.max_rect();
                // On the left, the zoom.
                let zoom = ui
                    .horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if widgets::icon_button(ui, Icon::ZoomOut, said.zoom_out, 24.0).clicked() {
                            canvas.zoom_out();
                        }
                        ui.add_space(2.0);
                        zoom_field(ui, canvas, &mut self.zoom_typed);
                        ui.add_space(2.0);
                        if widgets::icon_button(ui, Icon::ZoomIn, said.zoom_in, 24.0).clicked() {
                            canvas.zoom_in();
                        }
                        ui.add_space(4.0);
                        if widgets::icon_button(ui, Icon::FitHoop, said.fit_hoop, 24.0).clicked() {
                            canvas.fit_hoop();
                        }
                        // Beside it, the eye: how the cloth is looked at.
                        let open = self.look_menu.is_open();
                        let name = if open { said.view_options.1 } else { said.view_options.0 };
                        let eye = widgets::icon_button_chosen(ui, Icon::Eye, name, 24.0, open);
                        let seen = (self.settings.look, !self.settings.rulers_hidden, self.settings.unit);
                        match (self.look_menu).show(&eye, seen, document, &mut self.fabrics) {
                            Some(look::Asked::Grid) => document.toggle_grid(),
                            Some(look::Asked::Rulers) => self.settings.shows_rulers(self.settings.rulers_hidden),
                            Some(look::Asked::Look(look)) => self.settings.looks(look),
                            Some(look::Asked::Weave(weave)) => document.set_weave(weave),
                            Some(look::Asked::FabricColor) => {
                                let cloth = document.design.view.cloth.unwrap_or(NATURAL_CLOTH);
                                self.fabric_color = Some(NewColor::of(cloth, said.fabric_color, said.ok));
                            }
                            None => {}
                        }
                        // After the eye, how large the embroidery itself
                        // is: the box round all that's sewn, which is
                        // what a machine goes by, whatever the hoop.
                        let sewn = document.stats.bounds;
                        if document.stats.stitches > 0 {
                            ui.add_space(6.0);
                            let size = said.size(sewn.width(), sewn.height(), self.settings.unit);
                            widgets::quiet(ui, size, 12.0).on_hover_text(said.artwork_size);
                        }
                    })
                    .response
                    .rect;

                // In the right corner, the app's version.
                let version = format!("v{}", update::VERSION);
                let wide = ui
                    .painter()
                    .layout_no_wrap(version.clone(), theme::regular(11.0), colors.text_secondary)
                    .size()
                    .x;
                let corner = Rect::from_min_max(egui::pos2(whole.right() - wide, whole.top()), whole.max);
                let mut inside = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(corner)
                        .layout(Layout::right_to_left(Align::Center)),
                );
                widgets::quiet(&mut inside, version, 11.0);
                // Before it, the way to the list of what's likely to go
                // wrong: its sign in the color of the worst of it, or,
                // with nothing found, a quiet check.
                let told = issues::told(document);
                let found = told.len();
                let (sign, ink) = match issues::worst(told.iter().map(|(issue, _)| *issue)) {
                    Some(worst) => (Icon::Issue, issues::ink(worst, colors)),
                    None => (Icon::Check, colors.text_secondary),
                };
                drop(told);
                let place = Rect::from_center_size(
                    egui::pos2(corner.left() - 8.0 - 12.0, whole.center().y),
                    Vec2::splat(24.0),
                );
                // (A child of its own, for it not to move what follows.)
                let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(place));
                if widgets::icon_button_tinted(&mut inside, sign, said.issues, 24.0, ink, true).clicked() {
                    self.listing_issues = true;
                }
                // Beside the sign, how many there are, in its color:
                // before it, for the sign to stay where it is. It
                // opens the list too.
                if found > 0 {
                    let count = said.number(found);
                    let wide = (ui.painter())
                        .layout_no_wrap(count.clone(), theme::font(11.0, SEMIBOLD), ink)
                        .size()
                        .x;
                    let beside = Rect::from_min_max(
                        egui::pos2(place.left() - 2.0 - wide, whole.top()),
                        egui::pos2(place.left() - 2.0, whole.bottom()),
                    );
                    let pressed = ui.interact(beside, egui::Id::unique("issues-count"), egui::Sense::click());
                    pressed
                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, said.issues_found(found)));
                    ui.painter().text(
                        beside.right_center(),
                        egui::Align2::RIGHT_CENTER,
                        count,
                        theme::font(11.0, SEMIBOLD),
                        ink,
                    );
                    if pressed.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.listing_issues = true;
                    }
                }

                // In the middle, what the design is: as wide as it was
                // found to be when it was last drawn, and never over the
                // zoom.
                let from = (whole.center().x - self.said_wide / 2.0).max(zoom.right() + 16.0);
                let middle = Rect::from_min_size(egui::pos2(from, whole.top()), vec2(self.said_wide, whole.height()));
                let within = egui::UiBuilder::new()
                    .max_rect(middle)
                    .layout(Layout::left_to_right(Align::Center));
                let drawn = ui.scope_builder(within, |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(
                        egui::RichText::new(document.title())
                            .font(theme::font(12.0, SEMIBOLD))
                            .color(colors.text),
                    );
                    let hoop = document.design.hoop;
                    let unit = self.settings.unit;
                    widgets::quiet(ui, said.sides(hoop.width, hoop.height, unit), 12.0);
                    // The unit it's in, to choose another.
                    ui.spacing_mut().item_spacing.x = 5.0;
                    ui.add_space(-3.0);
                    if let Some(chosen) = unit_box(ui, unit) {
                        self.settings.shows_in(chosen);
                    }
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.add_space(3.0);
                    widgets::quiet(ui, "·", 12.0);
                    widgets::quiet(ui, said.stitches(document.stats.stitches), 12.0);
                    // After them, about how long they take to sew.
                    if let Some(seconds) = document.seconds() {
                        ui.add_space(-4.0);
                        widgets::quiet(ui, format!("(~{})", said.time(seconds)), 12.0)
                            .on_hover_text(said.sewn_at(document::SPEED));
                    }
                });
                let wide = drawn.response.rect.width();
                if (wide - self.said_wide).abs() > 0.5 {
                    self.said_wide = wide;
                    ui.ctx().request_repaint();
                }
            });
    }

    /// Opens the files asked for that have come since, and says of one
    /// that's still on its way that it is, over the rest of the window,
    /// until it's there or it's given up on (Cancel, or Escape). What
    /// there is to tell is answered first.
    fn await_files(&mut self, ctx: &egui::Context) {
        for opening in std::mem::take(&mut self.opening) {
            match opening.read.try_recv() {
                Ok(bytes) => self.opened(&opening.file, bytes),
                Err(TryRecvError::Empty) => self.opening.push(opening),
                // (Whatever was reading it is gone, without a word.)
                Err(TryRecvError::Disconnected) => {
                    self.opened(&opening.file, Err(std::io::ErrorKind::Interrupted.into()));
                }
            }
        }
        let Some(opening) = self.opening.first() else {
            return;
        };
        // (Nothing says it's come: it's looked for again shortly.)
        ctx.request_repaint_after(Duration::from_millis(100));
        if self.notice.is_some() {
            return;
        }
        let colors = theme::palette(ctx);
        let mut given_up = false;
        let shown = egui::Modal::new(egui::Id::unique("opening"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(theme::TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(
                    egui::RichText::new(format!("{} “{}”…", words().opening, name_of(&opening.file)))
                        .font(theme::font(14.0, SEMIBOLD))
                        .color(colors.text),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(words().slow_to_come)
                        .font(theme::regular(13.0))
                        .color(colors.text_secondary),
                );
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::capsule(ui, words().cancel, true, true).clicked() {
                        given_up = true;
                    }
                });
            });
        // (Its keys aren't the gallery's while it's up: Enter there
        // would ask for the file again.)
        let escaped = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
        if given_up || escaped || shown.should_close() {
            // (Whatever's reading it reads on, to no one.)
            self.opening.remove(0);
        }
    }

    /// Shows what there is to tell, until it's answered.
    fn tell(&mut self, ctx: &egui::Context) {
        let Some(notice) = &self.notice else {
            return;
        };
        let colors = theme::palette(ctx);
        let mut answered = false;
        let shown = egui::Modal::new(egui::Id::unique("notice"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(theme::TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(
                    egui::RichText::new(&notice.title)
                        .font(theme::font(14.0, SEMIBOLD))
                        .color(colors.text),
                );
                ui.add_space(4.0);
                for line in &notice.lines {
                    ui.label(
                        egui::RichText::new(sentence(line))
                            .font(theme::regular(13.0))
                            .color(colors.text_secondary),
                    );
                }
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::capsule(ui, words().ok, true, true).clicked() {
                        answered = true;
                    }
                });
            });
        let keyed = [Key::Enter, Key::Escape]
            .into_iter()
            .any(|key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key)));
        if answered || keyed || shown.should_close() {
            self.notice = None;
        }
    }
}

impl App {
    /// Export's window, while it's open: the kinds of file chosen in
    /// it are remembered; its button asks for a folder and writes the
    /// design that's showing into it as each, asking first where the
    /// folder has a file of one of their names already. Written, the
    /// window is put away; where they couldn't be, it's said why.
    fn ask_export(&mut self, ctx: &egui::Context) {
        let covered = self.notice.is_some();
        let Some(Exporting { window, of, left_out }) = &mut self.export else {
            return;
        };
        let document = match of {
            Exported::Read(document) => &**document,
            Exported::Tab(tab) => match self.tabs.get(*tab) {
                Some(tab) => &tab.document,
                // (Its tab was closed under it.)
                None => {
                    self.export = None;
                    return;
                }
            },
        };
        let asked = window.show(ctx, document, &mut self.settings, covered);
        let (folder, files) = match asked {
            export::Outcome::Stay => return,
            export::Outcome::Close => {
                self.export = None;
                return;
            }
            export::Outcome::Choose => {
                let Some(folder) = (self.export_folder)(document.folder.as_deref()) else {
                    return;
                };
                let sheet = export::sheet(&self.settings);
                let (files, cant) = export::files(document, &export::chosen(&self.settings), &sheet);
                *left_out = cant;
                let there = export::there(&folder, &files);
                if !there.is_empty() {
                    window.wait(folder, files, there);
                    return;
                }
                (folder, files)
            }
            // Everything at once: one archive, kept where it's asked.
            // (The system's dialog asks before it's written over one.)
            export::Outcome::Everything | export::Outcome::Sizes(_) => {
                let sheet = export::sheet(&self.settings);
                // (The design in several sizes is kept the same way.)
                let made = match &asked {
                    export::Outcome::Sizes(worked) => Some(export::sizes(document, worked, &sheet)),
                    _ => export::everything(document, &sheet),
                };
                let Some((name, archive)) = made else {
                    return;
                };
                let Some(file) = (self.export_archive)(document.folder.as_deref(), &name) else {
                    return;
                };
                // (A name typed without its ending gets it.)
                let file = match file.extension() {
                    Some(_) => file,
                    None => file.with_extension("zip"),
                };
                self.export = None;
                // (Whole or not at all, as a design is saved.)
                if let Err(why) = crate::files::write_whole(&file, &archive) {
                    self.notice = Some(Notice {
                        title: words().couldnt_export.to_string(),
                        lines: vec![why.to_string()],
                    });
                }
                return;
            }
            export::Outcome::Write(folder, files) => (folder, files),
        };
        let left_out = std::mem::take(left_out);
        self.export = None;
        let written = match files.is_empty() {
            true if left_out.is_empty() => Err(words().nothing_drawn.to_string()),
            // (Nothing but files the design doesn't fit.)
            true => Ok(()),
            false => export::write(&folder, &files),
        };
        // The files a machine's format can't hold the design in are
        // left out and said, each with why; the others are written.
        let (title, lines) = match written {
            Err(why) => (words().couldnt_export, [vec![why], left_out].concat()),
            Ok(()) if left_out.is_empty() => return,
            Ok(()) if files.is_empty() => (words().couldnt_export, left_out),
            Ok(()) => (words().not_all_exported, left_out),
        };
        self.notice = Some(Notice {
            title: title.to_string(),
            lines,
        });
    }

    /// Shows Export's window for a design: one in a tab as it is
    /// there, saved or not; and one that's a file, as it's open in a
    /// tab, or else read from the file, without a tab for it. A file
    /// that can't be read is said to be so, as when it's opened.
    fn export_design(&mut self, which: Which) {
        let of = match which {
            Which::Tab(tab) => Exported::Tab(tab),
            Which::File(file) => {
                let open = |tab: &Tab| tab.document.source.as_deref() == Some(file.as_path());
                match self.tabs.iter().position(open) {
                    Some(tab) => Exported::Tab(tab),
                    None => match Document::open_for(&file, std::fs::read(&file), &self.machines_hoops()) {
                        Ok((document, _)) => Exported::Read(Box::new(document)),
                        Err(why) => {
                            // One that's gone isn't offered again.
                            if !file.exists() {
                                self.settings.forget(&file);
                            }
                            self.notice = Some(Notice {
                                title: format!("{} “{}”", words().couldnt_open, name_of(&file)),
                                lines: vec![why],
                            });
                            return;
                        }
                    },
                }
            }
        };
        self.export = Some(Exporting {
            window: export::Window::default(),
            of,
            left_out: Vec::new(),
        });
    }

    /// The Send to Machine window, while it's open: put away by its
    /// close button, Escape or a click outside it.
    fn ask_send(&mut self, ctx: &egui::Context) {
        let covered = self.notice.is_some();
        if let Some(window) = &mut self.send
            && window.show(ctx, &mut self.settings, covered)
        {
            self.send = None;
        }
    }

    /// Shows the Send to Machine window with a design first in its
    /// list: one in a tab as it is there, saved or not; and one that's
    /// a file, as it's open in a tab, or else read from the file (which
    /// the window does, and says where it can't be).
    fn send_design(&mut self, ctx: &egui::Context, which: Which) {
        let open = |file: &Path| (self.tabs.iter()).find(|tab| tab.document.source.as_deref() == Some(file));
        let (first, folder) = match &which {
            Which::Tab(tab) => match self.tabs.get(*tab) {
                Some(tab) => (send::Design::of(&tab.document), tab.document.folder.clone()),
                None => return,
            },
            Which::File(file) => match open(file) {
                Some(tab) => (send::Design::of(&tab.document), tab.document.folder.clone()),
                None => (send::Design::File(file.clone()), file.parent().map(Path::to_path_buf)),
            },
        };
        self.send = Some(send::Window::new(
            ctx,
            self.send_means.clone(),
            &self.settings,
            Some(first),
            folder,
        ));
    }

    /// The Send to Machine window, while it's open.
    pub fn sending(&self) -> Option<&send::Window> {
        self.send.as_ref()
    }

    /// Whether Export's window is open; and whether it's asking to
    /// write over files there are already.
    pub fn exporting(&self) -> Option<bool> {
        (self.export.as_ref()).map(|exporting| exporting.window.is_waiting())
    }

    /// Whether a color of one's own is being asked for.
    pub fn asking_for_color(&self) -> bool {
        self.new_color.is_some()
    }

    /// Asks for a color of the person's own, until it's answered: one
    /// added is kept with the app's own, and is the one to sew with.
    fn ask_color(&mut self, ctx: &egui::Context) {
        let Some(asked) = &mut self.new_color else {
            return;
        };
        let Some(answer) = asked.show(ctx) else {
            return;
        };
        self.new_color = None;
        // (Asked for from a stripe of a tartan, it's that stripe's
        // color and no more.)
        let added = match &answer {
            Answered::Add(thread) => Some(thread.color),
            _ => None,
        };
        let document = &mut self.tabs[self.current].document;
        let striped = self.panels.stitch.answered(document, added);
        if let Answered::Add(thread) = answer {
            self.settings.add_thread(thread.clone());
            if striped {
                self.settings.used(&thread);
            } else {
                self.give(Asked::Thread(thread));
            }
        }
    }
}

impl App {
    /// The panel that asks for the cloth's color, until it's answered:
    /// the design that's showing is previewed on the one chosen.
    /// Shows the window a picture's file is set in to be sewn as a
    /// photo, while one is open. Placed, the photo is a new design in a
    /// tab of its own, picked there, with nothing of it saved yet; a
    /// file that's no picture after all is said to be none.
    fn ask_photo(&mut self, ctx: &egui::Context) {
        let Some(asked) = &mut self.photo else {
            return;
        };
        let answer = asked.show(ctx, &mut self.settings);
        let file = asked.file().to_path_buf();
        // (A color table added among the lines' threads, or their folder
        // shown, as the tools' bar's threads do.)
        if let Some(wish) = asked.wished() {
            self.give(wish);
        }
        let Some(answer) = answer else {
            return;
        };
        self.photo = None;
        match answer {
            photo::Answer::Cancel => {}
            photo::Answer::Refused(why) => {
                self.notice = Some(Notice {
                    title: format!("{} “{}”", words().couldnt_open, name_of(&file)),
                    lines: vec![why],
                });
            }
            // (The photo, or the shapes it was made, picked.)
            photo::Answer::Place(design, placed) => {
                let mut document = Document::brought_in(*design);
                document.folder = file.parent().map(Path::to_path_buf);
                document.select(&placed);
                self.tabs.push(Tab::of(document));
                // (The design that was only there for there to be one
                // is gone.)
                if std::mem::take(&mut self.spare) {
                    self.tabs.remove(0);
                    self.made = 0;
                }
                self.show_tab(self.tabs.len() - 1);
                (self.gallery, self.at_home) = (None, false);
            }
        }
    }

    /// Whether a picture's file is being set to be sewn as a photo or
    /// made shapes.
    pub fn setting_photo(&self) -> bool {
        self.photo.is_some()
    }

    /// How many stitches the picture being set takes: once it's been
    /// sewn the way it's set now, and shown.
    pub fn photo_stitches(&self) -> Option<usize> {
        self.photo.as_ref()?.stitches()
    }

    fn ask_fabric_color(&mut self, ctx: &egui::Context) {
        let Some(asked) = &mut self.fabric_color else {
            return;
        };
        let Some(answer) = asked.show(ctx) else {
            return;
        };
        self.fabric_color = None;
        if let Answered::Add(thread) = answer {
            self.tabs[self.current].document.set_cloth(Some(thread.color));
        }
    }

    /// Whether the color of the cloth is being asked for.
    pub fn asking_for_fabric_color(&self) -> bool {
        self.fabric_color.is_some()
    }

    /// Whether a weave's picture is still being worked out.
    pub fn making_fabrics(&self) -> bool {
        self.fabrics.is_making()
    }

    /// Whether the gallery of shapes is showing.
    pub fn choosing_shape(&self) -> bool {
        self.shape_gallery.is_some()
    }

    /// Whether files are being read for the shapes in them.
    pub fn reading_shapes(&self) -> bool {
        (self.shape_gallery.as_ref()).is_some_and(ShapeGallery::is_reading)
    }

    /// Has the gallery of shapes, where it's showing, read files for
    /// the shapes in them: what Add a shape does with the files chosen.
    pub fn add_shapes_from(&mut self, files: Vec<PathBuf>, ctx: &egui::Context) {
        if let Some(gallery) = &mut self.shape_gallery {
            gallery.read(files, ctx);
        }
    }

    /// The gallery of shapes, until it's put away: a shape chosen in it
    /// is added to the design that's showing.
    fn choose_shape(&mut self, ctx: &egui::Context) {
        let Some(gallery) = &mut self.shape_gallery else {
            return;
        };
        let covered = self.notice.is_some();
        match gallery.show(ctx, &mut self.settings, &self.shape_source, covered) {
            shape_picker::Outcome::Stay => {}
            shape_picker::Outcome::Close => self.shape_gallery = None,
            shape_picker::Outcome::Add(shape) => {
                self.shape_gallery = None;
                if self.shapes_for_pattern {
                    self.panels.stitch.bring_shape(&shape);
                } else {
                    self.give(Asked::Shape(shape));
                }
            }
            shape_picker::Outcome::NoneFound => {
                self.notice = Some(Notice {
                    title: words().no_shape_found.to_string(),
                    lines: vec![words().choose_a_drawing.to_string()],
                });
            }
        }
    }
}

/// What's answered when it's asked whether to save a design's changes.
#[derive(Clone, Copy)]
enum Answer {
    Save,
    DontSave,
    Cancel,
}

/// The kinds of file Open's dialog offers, each a filter by its name:
/// all it opens first, a picture among them (that one is set to be sewn
/// as a photo or made shapes), then designs, machines' files and
/// pictures.
pub fn open_filters() -> [(&'static str, Vec<&'static str>); 4] {
    let said = words();
    [
        (said.embroidery_files, crate::opened::kinds()),
        (said.designs, vec![DESIGN_EXTENSION]),
        (said.machine_files, io::machine_file_extensions()),
        (said.pictures, raster::FILE_EXTENSIONS.to_vec()),
    ]
}

/// The kinds of file Import's dialog offers, each a filter by its name:
/// what Open's offers but pictures (a picture is made a design of its
/// own, in the Picture window, and laid under one as a reference). All
/// it adds first, then designs and machines' files.
pub fn import_filters() -> [(&'static str, Vec<&'static str>); 3] {
    let [(_, every), designs, machines, (_, pictures)] = open_filters();
    let every = (every.into_iter()).filter(|kind| !pictures.contains(kind)).collect();
    [(words().import_files, every), designs, machines]
}

/// Asks for the file File › Import adds to the design that's showing,
/// with the system's own dialog, which starts in `at`. None: none was
/// chosen.
fn import_asked(at: Option<&Path>) -> Option<PathBuf> {
    // (Never by a rehearsing copy of the app: see the rehearsal.)
    if crate::rehearsal::bars("a dialog") {
        return None;
    }
    let mut dialog = crate::dialog::new();
    for (name, kinds) in import_filters() {
        dialog = dialog.add_filter(name, &kinds);
    }
    if let Some(at) = at {
        dialog = dialog.set_directory(at);
    }
    dialog.pick_file()
}

/// Asks for a folder with the system's own dialog, which starts in
/// `at`. None: none was chosen.
fn folder_asked(at: Option<&Path>) -> Option<PathBuf> {
    // (Never by a rehearsing copy of the app: see the rehearsal.)
    if crate::rehearsal::bars("a dialog") {
        return None;
    }
    let mut dialog = crate::dialog::new();
    if let Some(at) = at {
        dialog = dialog.set_directory(at);
    }
    dialog.pick_folder()
}

impl App {
    /// Whether there's a template to print, or a worksheet: a design
    /// showing, with something sewn.
    pub fn can_print_template(&self) -> bool {
        self.at_work() && export::sews(&self.tabs[self.current].document)
    }

    /// The Print Template window, while it's open.
    pub fn print_template(&self) -> Option<&crate::template::Window> {
        self.template.as_ref().map(|(window, _)| window)
    }

    /// The Print Worksheet window, while it's open.
    pub fn print_worksheet(&self) -> Option<&crate::worksheet::Window> {
        self.worksheet.as_ref().map(|(window, _)| window)
    }

    /// Shows the Print Template window for the design that's showing.
    fn show_template(&mut self) {
        if self.can_print_template() {
            self.template = Some((crate::template::Window::default(), self.current));
        }
    }

    /// The Print Template window, while it's open: put away by its
    /// close button, Cancel, Escape or a click outside it; its Save
    /// PDF… asks where, and the sheet is written there, the window put
    /// away; its Print… has the sheet printed with the system's own
    /// printing, and once it's printed the window's put away (given up
    /// there, it stays). Where it couldn't be, it's said why.
    fn ask_template(&mut self, ctx: &egui::Context) {
        let covered = self.notice.is_some();
        let Some((window, tab)) = &mut self.template else {
            return;
        };
        // (Its tab was closed under it.)
        let Some(document) = self.tabs.get(*tab).map(|tab| &tab.document) else {
            self.template = None;
            return;
        };
        match window.show(ctx, document, &mut self.settings, covered) {
            crate::template::Outcome::Stay => {}
            crate::template::Outcome::Close => self.template = None,
            crate::template::Outcome::Save => {
                let Some((name, sheet)) = window.file(document) else {
                    return;
                };
                let Some(file) = (self.template_file)(document.folder.as_deref(), &name) else {
                    return;
                };
                // (A name typed without its ending gets it.)
                let file = match file.extension() {
                    Some(_) => file,
                    None => file.with_extension("pdf"),
                };
                self.template = None;
                // (Whole or not at all, as a design is saved.)
                if let Err(why) = crate::files::write_whole(&file, &sheet) {
                    self.notice = Some(Notice {
                        title: words().template.couldnt_save.to_string(),
                        lines: vec![why.to_string()],
                    });
                }
            }
            crate::template::Outcome::Print => {
                let Some((name, sheet)) = window.to_print(document) else {
                    return;
                };
                match (self.template_print)(&sheet, &name) {
                    Ok(true) => self.template = None,
                    Ok(false) => {}
                    Err(why) => {
                        self.notice = Some(Notice {
                            title: words().template.couldnt_print.to_string(),
                            lines: vec![why],
                        })
                    }
                }
            }
        }
    }

    /// Prints the production worksheet of the design that's showing,
    /// the pages Export's worksheet PDF has: where the system's printing
    /// asks first what's printed and where (a Mac's print panel), it's
    /// handed straight to it; where it doesn't (Linux's `lp` prints at
    /// once), the Print Worksheet window says first what's to be
    /// printed, and it's printed from there. It waits, as Print Template
    /// does, with no design showing or nothing sewn.
    fn show_worksheet(&mut self) {
        if !self.can_print_template() {
            return;
        }
        if self.printing_asks {
            let pages = crate::worksheet::to_print(&self.tabs[self.current].document, &self.settings);
            self.hand_worksheet(pages);
        } else {
            self.worksheet = Some((crate::worksheet::Window::default(), self.current));
        }
    }

    /// Hands a worksheet to the system's printing: whether it was
    /// printed (not, where it was given up in the print panel). Where it
    /// couldn't be, it's said why, as the template's Print… says it.
    fn hand_worksheet(&mut self, pages: Option<(String, Vec<u8>)>) -> bool {
        let Some((name, pages)) = pages else {
            return false;
        };
        match (self.worksheet_print)(&pages, &name) {
            Ok(printed) => printed,
            Err(why) => {
                self.notice = Some(Notice {
                    title: words().template.worksheet_couldnt_print.to_string(),
                    lines: vec![why],
                });
                false
            }
        }
    }

    /// The Print Worksheet window, while it's open: put away by its
    /// close button, Cancel, Escape or a click outside it, with nothing
    /// printed; its Print, or Enter, has the worksheet printed with the
    /// system's own printing, and once it's printed the window's put
    /// away. Where it couldn't be, it stays, and it's said why.
    fn ask_worksheet(&mut self, ctx: &egui::Context) {
        let covered = self.notice.is_some();
        let Some((window, tab)) = &mut self.worksheet else {
            return;
        };
        // (Its tab was closed under it.)
        let Some(document) = self.tabs.get(*tab).map(|tab| &tab.document) else {
            self.worksheet = None;
            return;
        };
        match window.show(ctx, document, &self.settings, covered) {
            crate::worksheet::Outcome::Stay => {}
            crate::worksheet::Outcome::Close => self.worksheet = None,
            crate::worksheet::Outcome::Print => {
                let pages = window.to_print();
                if self.hand_worksheet(pages) {
                    self.worksheet = None;
                }
            }
        }
    }
}

/// Asks where to save a template's sheet with the system's own dialog,
/// which starts in `at` and offers `name`. None: nowhere was chosen.
fn template_asked(at: Option<&Path>, name: &str) -> Option<PathBuf> {
    // (Never by a rehearsing copy of the app: see the rehearsal.)
    if crate::rehearsal::bars("a dialog") {
        return None;
    }
    let mut dialog = crate::dialog::new()
        .add_filter(words().pdf_document, &["pdf"])
        .set_file_name(name);
    if let Some(at) = at {
        dialog = dialog.set_directory(at);
    }
    dialog.save_file()
}

/// Asks where to keep a zip archive with the system's own dialog,
/// which starts in `at` and offers `name`. None: nowhere was chosen.
fn archive_asked(at: Option<&Path>, name: &str) -> Option<PathBuf> {
    // (Never by a rehearsing copy of the app: see the rehearsal.)
    if crate::rehearsal::bars("a dialog") {
        return None;
    }
    let mut dialog = crate::dialog::new()
        .add_filter(words().zip_archives, &["zip"])
        .set_file_name(name);
    if let Some(at) = at {
        dialog = dialog.set_directory(at);
    }
    dialog.save_file()
}

/// Moves a file to the system's Trash (the Recycle Bin, on Windows),
/// or says why it couldn't.
fn to_trash(file: &Path) -> Result<(), String> {
    // (Never by a rehearsing copy of the app: see the rehearsal.)
    if crate::rehearsal::bars("the Trash") {
        return Err("A lesson being rehearsed takes no file away.".into());
    }
    #[allow(unused_mut)]
    let mut trash = trash::TrashContext::new();
    // (On a Mac, by the system's own call: asking the Finder would have
    // the person asked to let the app drive it.)
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        trash.set_delete_method(DeleteMethod::NsFileManager);
    }
    trash.delete(file).map_err(|why| why.to_string())
}

impl App {
    /// Asks whether to save the changes of the tab being closed, until
    /// it's answered: saved and closed, closed as it is, or left open.
    /// One that couldn't be saved, or wasn't given a file, is left open.
    /// While the app's being quit, the same of each design in turn:
    /// saved, or its changes let go, and on to the next, the tabs left
    /// open until the app closes after the last; Cancel, or one that
    /// isn't saved, keeps the app open, every design as it was.
    fn ask(&mut self, ctx: &egui::Context) {
        let Some(tab) = self.leaving else {
            return;
        };
        let Some(name) = self.asking_to_save() else {
            self.leaving = None;
            // (Its tab was closed under it.)
            self.quit_on(ctx);
            return;
        };
        let colors = theme::palette(ctx);
        let said = words();
        let mut answer = None;
        let shown = egui::Modal::new(egui::Id::unique("save-changes"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(theme::TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(
                    egui::RichText::new(format!("{} “{name}”?", said.save_changes_to))
                        .font(theme::font(14.0, SEMIBOLD))
                        .color(colors.text),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(said.changes_would_be_lost)
                        .font(theme::regular(13.0))
                        .color(colors.text_secondary),
                );
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::capsule(ui, said.save, true, true).clicked() {
                        answer = Some(Answer::Save);
                    }
                    if widgets::capsule(ui, said.cancel, false, true).clicked() {
                        answer = Some(Answer::Cancel);
                    }
                    if widgets::capsule(ui, said.dont_save, false, true).clicked() {
                        answer = Some(Answer::DontSave);
                    }
                });
            });
        // (Its keys while it's over the rest: what's told over it has
        // its own.)
        let pressed = |key: Key| shown.is_top_modal && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        // (Enter saves, unless a button has the keys: it presses that
        // one, and Cancel with the keys on it cancels.)
        if shown.is_top_modal && widgets::enter_goes_ahead(ctx) {
            answer = Some(Answer::Save);
        } else if pressed(Key::Escape) || shown.should_close() {
            answer = answer.or(Some(Answer::Cancel));
        }
        let Some(answer) = answer else {
            return;
        };
        self.leaving = None;
        let quitting = self.quitting.is_some();
        match answer {
            Answer::Save => {
                self.show_tab(tab);
                if !self.save_showing() {
                    self.quitting = None;
                } else if !quitting {
                    self.drop_tab(tab);
                }
            }
            // (Quitting, it's left as it is until the app closes: should
            // it be kept open after all, it's as it was.)
            Answer::DontSave => match &mut self.quitting {
                Some(let_go) => let_go.push(self.tabs[tab].id),
                None => self.drop_tab(tab),
            },
            Answer::Cancel => self.quitting = None,
        }
        self.quit_on(ctx);
    }
}

/// A row of the menus, as a lesson and the agents' guide name it: what
/// it's called on the screen, the command it runs (none: it opens a
/// menu of its own, or its rows aren't the app's to list), the keys
/// that run it too, and the rows of the menu it opens.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuRow {
    pub name: String,
    pub command: Option<Command>,
    pub keys: Option<KeyboardShortcut>,
    pub rows: Vec<MenuRow>,
}

/// The menus there are, in the words given: each a row whose rows are
/// its commands, in the order the menu bar has them. (Open Recent and
/// the extensions' own rows are as the person's computer has them, and
/// aren't listed.)
pub fn menus_in(said: &crate::words::Words) -> Vec<MenuRow> {
    let row = |name: &str, command: Command, keys: Option<KeyboardShortcut>| MenuRow {
        name: name.to_string(),
        command: Some(command),
        keys,
        rows: Vec::new(),
    };
    let dots = |name: &str| format!("{name}…");
    let menu = |name: &str, rows: Vec<MenuRow>| MenuRow {
        name: name.to_string(),
        command: None,
        keys: None,
        rows,
    };
    let print = &said.template;
    let look = [
        (said.grid, Command::Grid, None),
        (said.rulers, Command::Rulers, None),
        (said.guides, Command::Guides, Some(GUIDES)),
        (said.view_needle_points, Command::NeedlePoints, None),
        (said.view_jump_stitches, Command::JumpStitches, None),
        (said.view_realistic_thread, Command::RealisticThread, None),
        (said.view_sewing_order, Command::SewingOrder, None),
        (said.view_sewing_area, Command::SewingArea, None),
        (said.view_density_heatmap, Command::DensityHeatmap, None),
        (said.clear_ruled, Command::ClearGuides, None),
        (said.gantt_chart, Command::Gantt, None),
    ];
    let mut view = vec![
        row(said.view_zoom_in, Command::ZoomIn, Some(ZOOM_IN)),
        row(said.view_zoom_out, Command::ZoomOut, Some(ZOOM_OUT)),
        row(said.zoom_to_fit, Command::ZoomToFit, Some(FIT)),
        row(said.actual_size, Command::ActualSize, Some(ACTUAL_SIZE)),
    ];
    view.extend(look.into_iter().map(|(name, command, keys)| row(name, command, keys)));
    view.extend(Panel::ALL.map(|panel| {
        // (Each by its title in these words, not the ones spoken.)
        let title = match panel {
            Panel::Layers => said.layers,
            Panel::Sequence => said.sequence,
            Panel::Stitch => said.stitch_panel,
            Panel::Lettering => said.lettering_panel,
            Panel::Transform => said.transform_panel,
            Panel::Path => said.path_panel,
            Panel::Document => said.document_panel,
            Panel::Assistant => said.assistant.panel,
        };
        row(title, Command::Panel(panel), None)
    }));
    view.push(row(said.assistant.ask_agent, Command::AskAgent, Some(ASK_AGENT)));
    vec![
        menu(
            said.file,
            vec![
                row(said.new, Command::New, Some(NEW)),
                row(&dots(said.open), Command::Open, Some(OPEN)),
                menu(said.open_recent, Vec::new()),
                row(&dots(said.import), Command::Import, Some(IMPORT)),
                row(said.gallery, Command::Gallery, None),
                row(said.save, Command::Save, Some(SAVE)),
                row(&dots(said.save_as), Command::SaveAs, Some(SAVE_AS)),
                row(&dots(said.export), Command::Export, Some(EXPORT)),
                row(&dots(said.send.title), Command::Send, None),
                menu(
                    print.print_it,
                    vec![
                        row(&dots(print.worksheet_item), Command::PrintWorksheet, Some(PRINT)),
                        row(&dots(print.template_item), Command::PrintTemplate, None),
                    ],
                ),
            ],
        ),
        menu(
            said.edit,
            vec![
                row(said.cut, Command::Cut, Some(CUT)),
                row(said.copy, Command::Copy, Some(COPY)),
                row(said.paste, Command::Paste, Some(PASTE)),
                row(said.group, Command::Group, Some(selection_bar::GROUP)),
                row(said.ungroup, Command::Ungroup, Some(selection_bar::UNGROUP)),
                row(said.create_outlines, Command::CreateOutlines, Some(CREATE_OUTLINES)),
                row(said.restore_lettering, Command::RestoreLettering, None),
                row(&dots(said.settings.title), Command::Settings, Some(SETTINGS)),
            ],
        ),
        menu(said.view, view),
        menu(
            said.extensions.menu,
            vec![
                row(said.extensions.get, Command::GetExtensions, None),
                row(said.extensions.add, Command::AddExtension, None),
                row(said.extensions.manage, Command::ManageExtensions, None),
                row(said.extensions.open_folder, Command::ExtensionsFolder, None),
            ],
        ),
        menu(
            said.window,
            vec![row(said.enter_full_screen, Command::FullScreen, Some(FULL_SCREEN))],
        ),
        menu(
            said.help,
            vec![
                row(said.about, Command::About, None),
                row(said.check_for_updates, Command::CheckForUpdates, None),
                row(said.whats_new, Command::WhatsNew, None),
                row(said.contact_support, Command::ContactSupport, None),
            ],
        ),
    ]
}

/// The keys that go back over a change and make it again, which the
/// menus don't list (they're the bar's buttons): for a lesson's keys.
pub fn undo_keys() -> [(KeyboardShortcut, Command); 2] {
    [(UNDO, Command::Undo), (REDO, Command::Redo)]
}

impl Command {
    /// Whether a lesson's step may run it: only what stays within the
    /// design that's showing and how its cloth is looked at. Nothing
    /// that asks for a file or writes one, prints, sends to a machine,
    /// goes to another design, the gallery or the start screen, reaches
    /// the clipboard, the app's settings, its update, its extensions or
    /// the agent's own panel, or leaves the app.
    pub fn in_a_lesson(&self) -> bool {
        match self {
            Command::Undo
            | Command::Redo
            | Command::Group
            | Command::Ungroup
            | Command::CreateOutlines
            | Command::RestoreLettering
            | Command::ZoomIn
            | Command::ZoomOut
            | Command::ZoomToFit
            | Command::ActualSize
            | Command::Grid
            | Command::Rulers
            | Command::Guides
            | Command::ClearGuides
            | Command::NeedlePoints
            | Command::JumpStitches
            | Command::RealisticThread
            | Command::SewingOrder
            | Command::SewingArea
            | Command::DensityHeatmap
            | Command::Gantt => true,
            Command::Panel(panel) => *panel != Panel::Assistant,
            _ => false,
        }
    }
}

mod drawing;
mod filming;
pub use filming::Video;
pub(crate) mod recording;
mod rehearsing;
mod splitting;
mod teaching;

/// A file's name, without the folders it's in.
/// What's said of a design whose lettering names fonts the computer
/// hasn't: a line for each font.
fn fonts_missing(document: &Document) -> Vec<String> {
    (document.fonts_missing().iter())
        .map(|font| words().font_missing_line.replace("{font}", font))
        .collect()
}

fn name_of(file: &Path) -> String {
    file.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| file.to_string_lossy().into_owned())
}

/// The engine's words as a sentence: a capital first, a full stop last.
fn sentence(of: &str) -> String {
    let mut letters = of.chars();
    let mut said: String = match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => return String::new(),
    };
    if !said.ends_with(['.', '!', '?']) {
        said.push('.');
    }
    said
}

impl eframe::App for App {
    /// (Run before each drawing, and with nothing drawn while the
    /// window is hidden or covered: an agent is answered then too, and
    /// the window asked to close is heeded.)
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.answer_agents();
        // (A lesson that was being rehearsed as the window went out of
        // sight is seen to, and whoever waits for it told.)
        if self.teacher.rehearsing.is_some() {
            self.tend_rehearsal(ctx);
            self.glance(false);
        }
        self.tend_extensions(ctx, false);
        self.heed_close(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        // (The system's dialogs for files are the window's own: see
        // `dialog`.)
        crate::dialog::drawn_in(frame);
        // (Thread is drawn as yarn where the window is drawn by the
        // graphics card, as it is wherever eframe says so.)
        if let Some(state) = frame.wgpu_render_state() {
            crate::yarn::ready(state);
            self.yarn = true;
        }
        self.show(ui);
        // (Two clicks on a slider put it back where it comes set: what
        // they changed in the design is one change to go back over.)
        let slider = widgets::slider_asked(ui.ctx());
        if slider.pressed || slider.put_back.is_some() {
            let document = &mut self.tabs[self.current].document;
            if slider.pressed {
                document.slider_pressed();
            }
            if let Some(as_it_was) = slider.put_back {
                document.slider_put_back(as_it_was);
            }
        }
        // (What's asked for from here to the next drawing isn't asked
        // for in the window.)
        self.teacher.showing = false;
    }

    /// As the app closes, what was changed and isn't written down yet
    /// is: where the panels float.
    fn on_exit(&mut self) {
        self.settings.keep();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (It leaves a file in the Trash of whoever runs it: asked for by
    /// name, not run with the rest.)
    #[test]
    #[ignore = "puts a file in the system's Trash"]
    fn a_file_deleted_goes_to_the_systems_trash() {
        let file = std::env::temp_dir().join(format!("broidy-trash-trial-{}.svg", std::process::id()));
        std::fs::write(&file, "<svg/>").unwrap();
        assert_eq!(to_trash(&file), Ok(()));
        assert!(!file.exists());
        // One that isn't there can't be taken away, and that's said.
        assert!(to_trash(&file).is_err());
    }

    #[test]
    fn the_engines_words_are_made_a_sentence() {
        assert_eq!(sentence("the file is cut short"), "The file is cut short.");
        assert_eq!(sentence("Already one."), "Already one.");
        assert_eq!(sentence(""), "");
    }

    #[test]
    fn a_file_is_named_without_its_folders() {
        assert_eq!(name_of(Path::new("/designs/roses/red rose.pes")), "red rose.pes");
    }

    #[test]
    fn open_offers_a_zeng_hsing_machines_file_with_the_others() {
        let filters = open_filters();
        let names: Vec<&str> = filters.iter().map(|(name, _)| *name).collect();
        assert_eq!(
            names,
            [
                "Embroidery files and pictures",
                "Broidy designs",
                "Machine files",
                "Pictures"
            ]
        );
        // A ZHS among all it opens and among the machines' files, after
        // a Coloreel unit's CSE; not a design, nor a picture.
        for (name, kinds) in [&filters[0], &filters[2]] {
            assert!(kinds.contains(&"pes") && kinds.contains(&"cse"), "{name}");
            assert!(kinds.contains(&"zhs"), "{name}: {kinds:?}");
        }
        assert_eq!(filters[2].1.last(), Some(&"zhs"));
        assert_eq!(filters[1].1, ["svg"]);
        assert!(!filters[3].1.contains(&"zhs"));
    }

    #[test]
    fn import_offers_what_open_does_but_pictures() {
        let (open, import) = (open_filters(), import_filters());
        let names: Vec<&str> = import.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, ["Embroidery files", "Broidy designs", "Machine files"]);
        // All it adds first: every machine's file and a drawing, as Open
        // offers them, and no picture.
        let pictures = &open[3].1;
        let every: Vec<&str> = (open[0].1.iter().copied())
            .filter(|kind| !pictures.contains(kind))
            .collect();
        assert_eq!(import[0].1, every);
        assert!(import[0].1.contains(&"svg") && import[0].1.contains(&"zhs") && import[0].1.contains(&"cse"));
        assert_eq!((&import[1].1, &import[2].1), (&open[1].1, &open[2].1));
        for (name, kinds) in &import {
            assert!(!kinds.iter().any(|kind| pictures.contains(kind)), "{name}: {kinds:?}");
        }
    }
}
