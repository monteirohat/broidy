//! What the app remembers from one run to the next: the files opened
//! lately, the folder the gallery was left in, the unit sizes are shown
//! in; of the threads: the ones chosen lately, the person's own colors
//! and the chart last browsed; and of the shapes: the ones added lately,
//! the person's own and the ones downloaded; and the designs downloaded.

use crate::designs::DownloadedDesign;
use crate::document::HOOP_SIDES;
use crate::machines::{self, OwnMachine};
use crate::shapes::{DownloadedShape, OwnShape};
use crate::threads::{self, NoTable, OwnChart, Thread};
use crate::unit::Unit;
use broidy_engine::io::template::{Pages as TemplatePages, Shape as TemplateShape};
use broidy_engine::io::{Paper, Template};
use broidy_engine::machines::{Machine, same_hoop};
use broidy_engine::model::{Eye, Hoop, OwnPattern};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// What Print Template's sheet is made with, as it's kept: the line
/// round the design and the paper by their names; and "several" where
/// a design larger than the paper was had on several pages (none: one).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct TemplateKept {
    shape: String,
    margin: f64,
    paper: String,
    color: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pages: Option<String>,
}

/// An eye kept as a preset of the person's own (since 0.3.17): what
/// they called it, and the eye as it was set. Put on an eye, it's that
/// eye's settings where the eye is and as large (see [`Eye::set_as`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnEyePreset {
    pub name: String,
    pub eye: Eye,
}

/// How many files Open Recent lists.
pub const MOST_RECENT: usize = 10;
/// How many of the files opened or saved lately are kept: the designs
/// the start screen has.
pub const MOST_KEPT: usize = 60;
/// How many of the threads chosen lately are kept: a row of the threads'
/// popover.
pub const RECENT_THREADS: usize = 8;
/// How many of the shapes added lately are kept: a row of the shapes'
/// popover.
pub const RECENT_SHAPES: usize = 4;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// The files opened or saved lately, the latest first.
    #[serde(default)]
    pub recent: Vec<PathBuf>,
    /// The folder the gallery last showed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gallery_folder: Option<PathBuf>,
    /// The unit sizes are shown in.
    #[serde(default)]
    pub unit: Unit,
    /// The threads chosen lately, the latest first: a few, to offer
    /// again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_threads: Vec<Thread>,
    /// The colors the person added to the app's own, the latest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub own_threads: Vec<Thread>,
    /// The chart of threads last browsed. None: the app's own colors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    thread_chart: Option<String>,
    /// The color tables the person added, each a chart: the files in
    /// the folder beside the settings, as they were last read (and,
    /// with no such folder, the ones added since the app was opened).
    #[serde(skip)]
    own_charts: Vec<OwnChart>,
    /// The shapes added to a design lately (what each goes by), the
    /// latest first: a few, to offer again before the rest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_shapes: Vec<String>,
    /// The shapes the person added, the latest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub own_shapes: Vec<OwnShape>,
    /// The shapes downloaded from the catalog, the latest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub downloaded_shapes: Vec<DownloadedShape>,
    /// The patterns the person drew or changed, for every design: the
    /// gallery of patterns offers them in a design that hasn't them yet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub patterns: Vec<OwnPattern>,
    /// The designs downloaded from the catalog, each with the file
    /// it was kept in, the latest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub downloaded_designs: Vec<DownloadedDesign>,
    /// The eyes kept as presets of the person's own (since 0.3.17), in
    /// the order they were kept: the Stitch panel offers them after the
    /// app's own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub own_eye_presets: Vec<OwnEyePreset>,
    /// How the cloth is looked at, whatever the design.
    #[serde(default, skip_serializing_if = "Look::is_usual")]
    pub look: Look,
    /// The designs of the start screen are shown as a list, not as
    /// cards.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub home_list: bool,
    /// The panels docked down a side of the work area are put away.
    /// (Those that float aren't.)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub panels_hidden: bool,
    /// How fast a lesson is shown: one of [`crate::teacher::SPEEDS`],
    /// 1 until another is chosen in the lesson's bar (since 0.3.17).
    /// (0 where none was: 1.)
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub lesson_speed: f32,
    /// The shape a lesson's video was last made in: as the window,
    /// until another is chosen from Video… (since 0.3.17).
    #[serde(default, skip_serializing_if = "crate::film::Shape::is_window")]
    pub video_shape: crate::film::Shape,
    /// Whether the pointer of a lesson's video goes the whole way from
    /// one place to the next: Quick Cuts, which is on until it's
    /// unticked under Video…, off (since 0.3.17).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub video_whole_trips: bool,
    /// Where each panel is, by the panel's name: docked down a side
    /// of the work area, or floating over it. One that isn't here is
    /// docked at the right, and never was anywhere else.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub placed: BTreeMap<String, Placed>,
    /// The layers are listed in the order they're sewn, not the last
    /// sewn first, as they lie on the cloth.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub layers_in_sewing_order: bool,
    /// Where each panel floats and how tall it is there, by the
    /// panel's name: as it was last dragged.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub floating: BTreeMap<String, Floating>,
    /// The panels folded to their heads alone, by name.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub collapsed: BTreeSet<String>,
    /// The panels that aren't shown at all, by name: closed in the
    /// View menu, which shows them again.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub closed: BTreeSet<String>,
    /// Of the panels that are closed until they're asked for (see
    /// [`CLOSED_AT_FIRST`]), those that have been, and are shown.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub opened: BTreeSet<String>,
    /// The rulers along the top and the left of the work area aren't
    /// shown.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rulers_hidden: bool,
    /// The guides ruled across the cloth aren't shown, the rulers shown
    /// or not: View › Guides is off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub guides_hidden: bool,
    /// The Gantt chart is shown under the cloth; and how tall it is
    /// there, once its top edge was dragged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gantt: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gantt_tall: Option<f32>,
    /// The order the panels come in down a side, by name, where they
    /// were ever put in another than their own: those that aren't here
    /// come after those that are, in their own order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panel_order: Vec<String>,
    /// The MCP server is to run while the app is open.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mcp_server: bool,
    /// What its address ends in: what only an agent told the address
    /// knows. None: it never ran.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_code: Option<String>,
    /// The kinds of file Export writes, each by its key, as they were
    /// last chosen. None: never chosen, and a DST is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    export_formats: Option<Vec<String>>,
    /// The hoops Export Sizes makes a design for, each its width and
    /// height in mm, as they were last chosen. None: never chosen, and
    /// the three most sold are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    export_sizes: Option<Vec<[f64; 2]>>,
    /// What Print Template's sheet is made with, as it was last chosen.
    /// None: never chosen, and it's as it is at first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    print_template: Option<TemplateKept>,
    /// The agent the Agent panel talks to, by its key. None: none was
    /// ever chosen, and the panel shows how to set one up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assistant: Option<String>,
    /// The model and the effort the Agent panel asks each agent for, by
    /// the agent's key: of an agent with none here, its own choice.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub assistant_models: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub assistant_efforts: BTreeMap<String, String>,
    /// The extensions that were let run, each by its folder's name: what
    /// its files came to then (see [`crate::extensions::Extension::print`]).
    /// One that's another since is asked about again.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extensions_trusted: BTreeMap<String, String>,
    /// What the window of each extension that keeps its window was last
    /// set to, by its folder's name, and in it by what each thing asked
    /// goes by, with its kind: `{"number": "12,5"}`. Only what's set
    /// otherwise than at first (see `Typed::kept` in
    /// [`crate::extensions`]). Kept as JSON, so that what a later
    /// version keeps is passed over here, not the settings.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extension_values: BTreeMap<String, BTreeMap<String, serde_json::Value>>,
    /// Everything for AI agents is put away: the Agent panel, its
    /// button, and the MCP server with its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ai_off: bool,
    /// The language the app speaks, by its code (see
    /// [`crate::words::Language::code`]). None: the computer's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Whether the window is light or dark, or as the computer is.
    #[serde(default, skip_serializing_if = "Appearance::is_usual")]
    pub appearance: Appearance,
    /// How large everything in the window is drawn, as a percentage
    /// (one of [`INTERFACE_SIZES`]). None: as it is, 100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interface_size: Option<u16>,
    /// A newer version of the app isn't looked for as it opens.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub updates_unasked: bool,
    /// A newer version found isn't downloaded by itself as the app is
    /// used: only once Update is pressed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub updates_undownloaded: bool,
    /// The machine a new design is made for, by what it goes by.
    /// None: any machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    /// The hoop a new design is in. None: that machine's usual one, or
    /// of any machine the one a design has until it's given another.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoop: Option<Hoop>,
    /// The machines the person made, in the order they were.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub own_machines: Vec<OwnMachine>,
    /// The address of the machine designs were last sent to over the
    /// network: asked first, the next time there's something to send.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent_to: Option<String>,
    /// The file these are kept in. None: they're kept nowhere.
    #[serde(skip)]
    kept_in: Option<PathBuf>,
    /// Something was changed that isn't written down yet (see
    /// [`Settings::keep`]).
    #[serde(skip)]
    unkept: bool,
}

/// The panels that are closed until they're asked for, in the View
/// menu or by what they're for being taken up (the Type tool shows the
/// lettering): by name. The others are shown from the first; and so
/// is the Document panel the first time the app is opened
/// ([`Settings::at_first`]).
pub const CLOSED_AT_FIRST: [&str; 5] = ["lettering", "transform", "path", "document", "assistant"];
/// The panels that float until they're docked: the others are docked
/// at the right until they're put elsewhere.
const FLOATS_AT_FIRST: [&str; 1] = ["assistant"];

/// How large everything in the window can be drawn, as percentages.
pub const INTERFACE_SIZES: [u16; 5] = [90, 100, 110, 125, 150];

/// Whether the window is light or dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Appearance {
    /// As the computer is.
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub const ALL: [Appearance; 3] = [Appearance::System, Appearance::Light, Appearance::Dark];

    fn is_usual(&self) -> bool {
        *self == Appearance::default()
    }
}

/// How the cloth is looked at: what the eye in the foot turns on and off
/// that isn't the design's own, and how thread is drawn: how thick, and
/// lit from where.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Look {
    /// A dot shows where the needle goes down, at each stitch.
    #[serde(default)]
    pub needle_points: bool,
    /// The way the needle goes without sewing, from one piece of thread
    /// to the next, shows on the cloth.
    #[serde(default)]
    pub jumps: bool,
    /// Thread is drawn as yarn: each stitch a length of it, with its
    /// plies, darker where it goes down into the cloth. Off, it's a
    /// line with the light along it.
    #[serde(default)]
    pub realistic_thread: bool,
    /// Each object has its number over it: where it comes in the
    /// sewing, as the Sequence panel counts them.
    #[serde(default)]
    pub sewing_order: bool,
    /// A line goes round all the design sews: the embroidery's own
    /// size, which the foot says and a machine goes by, whatever the
    /// hoop.
    #[serde(default)]
    pub sewing_area: bool,
    /// Where the design is heavy with thread shows over its stitches:
    /// the density heatmap.
    #[serde(default)]
    pub density: bool,
    /// How thick thread is drawn on the cloth, hundredths of a
    /// millimetre: only as it's seen, not as it's sewn (see
    /// [`Look::thickness_mm`]).
    #[serde(default = "Look::usual_thickness")]
    pub thickness: u8,
    /// Where the light on thread comes from, as it's drawn.
    #[serde(default)]
    pub light: Light,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            needle_points: false,
            jumps: false,
            realistic_thread: false,
            sewing_order: false,
            sewing_area: false,
            density: false,
            thickness: Look::usual_thickness(),
            light: Light::default(),
        }
    }
}

impl Look {
    /// How thick thread can be drawn, hundredths of a millimetre, and
    /// the step it's set by.
    pub const THICKNESSES: (u8, u8) = (20, 80);
    pub const THICKNESS_STEP: u8 = 5;

    fn is_usual(&self) -> bool {
        *self == Look::default()
    }

    /// As thick as the engine has thread lie on the cloth.
    fn usual_thickness() -> u8 {
        (broidy_engine::plan::THREAD_WIDTH * 100.0).round() as u8
    }

    /// How thick thread is drawn, millimetres.
    pub fn thickness_mm(&self) -> f64 {
        let (thinnest, thickest) = Look::THICKNESSES;
        f64::from(self.thickness.clamp(thinnest, thickest)) / 100.0
    }

    /// Thread drawn so thick, millimetres: to the nearest step, and no
    /// thinner or thicker than it can be.
    pub fn set_thickness(&mut self, mm: f64) {
        let (thinnest, thickest) = Look::THICKNESSES;
        let step = f64::from(Look::THICKNESS_STEP);
        let hundredths = ((mm * 100.0 / step).round() * step).clamp(f64::from(thinnest), f64::from(thickest));
        self.thickness = hundredths as u8;
    }
}

/// Where the light on thread comes from, as it's drawn on the cloth:
/// straight on, from where it's looked at, or from one of its sides or
/// corners, the screen's way up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Light {
    TopLeft,
    Top,
    TopRight,
    Left,
    #[default]
    StraightOn,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl Light {
    /// As they're set out to choose from: three rows of three, straight
    /// on in the middle.
    pub const ALL: [Light; 9] = [
        Light::TopLeft,
        Light::Top,
        Light::TopRight,
        Light::Left,
        Light::StraightOn,
        Light::Right,
        Light::BottomLeft,
        Light::Bottom,
        Light::BottomRight,
    ];

    /// Which of the nine it is, in the order they're set out.
    pub fn index(self) -> usize {
        Light::ALL.iter().position(|light| *light == self).unwrap_or(4)
    }

    /// The way across the cloth to where the light is, a step long, to
    /// the right and down as the screen goes: none straight on.
    pub fn toward(self) -> [f32; 2] {
        let at = self.index();
        let (x, y) = ((at % 3) as f32 - 1.0, (at / 3) as f32 - 1.0);
        let long = (x * x + y * y).sqrt();
        if long == 0.0 { [0.0, 0.0] } else { [x / long, y / long] }
    }
}

/// Where a panel is: docked down the work area's right, or its left,
/// or floating over it, to be dragged about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Dock {
    #[default]
    Right,
    Left,
    Float,
}

impl Dock {
    fn is_usual(&self) -> bool {
        *self == Dock::default()
    }
}

/// Where a panel is, and the side it was last docked at: where the pin
/// in its head puts it back from floating.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    #[serde(default, skip_serializing_if = "Dock::is_usual")]
    pub at: Dock,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub last_left: bool,
}

/// Where a panel floats, and how tall it is there. What's None hasn't
/// been dragged: the panel is where, and as tall as, it's first put.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Floating {
    /// Its top left corner, in the window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tall: Option<f32>,
    /// How wide it is, where it's one that's made wider by its sides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wide: Option<f32>,
}

/// The folder the app keeps its own files in, as each system has it.
fn own_folder() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
    if cfg!(target_os = "macos") {
        Some(var("HOME")?.join("Library/Application Support/Broidy"))
    } else if cfg!(target_os = "windows") {
        Some(var("APPDATA")?.join("Broidy"))
    } else {
        Some(
            var("XDG_CONFIG_HOME")
                .or_else(|| Some(var("HOME")?.join(".config")))?
                .join("broidy"),
        )
    }
}

impl Settings {
    /// What was remembered, or nothing where nothing was.
    pub fn load() -> Settings {
        match own_folder() {
            Some(folder) => Settings::kept_in(folder.join("settings.json")),
            None => Settings::default(),
        }
    }

    /// The settings the first time the app is opened, with nothing
    /// kept yet: the Document panel is shown, though it's one of those
    /// closed until they're asked for, so that the machine and the hoop
    /// are there to see. Closed since, or anything else set, that's
    /// what's kept and read the next time: this is never put over it.
    pub fn at_first() -> Settings {
        Settings {
            opened: BTreeSet::from(["document".to_string()]),
            ..Settings::default()
        }
    }

    /// The settings kept in a file, to be saved back to it. Where
    /// there's no file yet, the app is opened for the first time, and
    /// they're as it is then ([`Settings::at_first`]).
    pub fn kept_in(file: PathBuf) -> Settings {
        let mut settings: Settings = match std::fs::read_to_string(&file) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => Settings::at_first(),
            Err(_) => Settings::default(),
        };
        settings.kept_in = Some(file);
        settings.read_charts();
        settings
    }

    /// The folder the person's color tables are kept in, beside the
    /// settings: a GIMP palette put there is a chart of threads. None
    /// where the settings aren't kept anywhere.
    pub fn charts_folder(&self) -> Option<PathBuf> {
        Some(self.kept_in.as_ref()?.parent()?.join("palettes"))
    }

    /// Reads the color tables there are in their folder now: one put
    /// there since is a chart from here on, and one taken away isn't.
    pub fn read_charts(&mut self) {
        if let Some(folder) = self.charts_folder() {
            self.own_charts = threads::read_tables(&folder);
        }
    }

    /// The person's color tables, each a chart.
    pub fn own_charts(&self) -> &[OwnChart] {
        &self.own_charts
    }

    /// Adds a color table from its file: it's copied to the folder of
    /// them (over one of the same file name), and is the chart browsed.
    /// Gives what it goes by.
    pub fn add_chart(&mut self, file: &Path) -> Result<String, NoTable> {
        // (Read first: what isn't a table isn't copied.)
        threads::read_table(file, &[])?;
        let kept = match (self.charts_folder(), file.file_name()) {
            (Some(folder), Some(name)) => {
                let kept = folder.join(name);
                let there = kept
                    .canonicalize()
                    .ok()
                    .is_some_and(|there| Some(there) == file.canonicalize().ok());
                if !there {
                    std::fs::create_dir_all(&folder).map_err(|_| NoTable::NotOne)?;
                    std::fs::copy(file, &kept).map_err(|_| NoTable::NotOne)?;
                }
                self.read_charts();
                kept
            }
            // (Nowhere to keep it: it's a chart until the app is closed.)
            _ => {
                self.own_charts.retain(|chart| chart.file != file);
                let table = threads::read_table(file, &self.own_charts)?;
                self.own_charts.push(table);
                file.to_path_buf()
            }
        };
        let name = (self.own_charts.iter())
            .find(|chart| chart.file == kept)
            .map(|chart| chart.name.clone())
            .ok_or(NoTable::NotOne)?;
        self.browses(&name);
        Ok(name)
    }

    /// Writes them down. Not being able to isn't worth stopping for.
    fn save(&self) {
        let Some(file) = &self.kept_in else {
            return;
        };
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        // (Whole or not at all: cut short, they'd be read as none the
        // next time, and one's own threads, shapes and machines with
        // them.)
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = crate::files::write_whole(file, text.as_bytes());
        }
    }

    /// A file was opened or saved: it's the latest.
    pub fn opened(&mut self, file: &Path) {
        self.recent.retain(|other| other != file);
        self.recent.insert(0, file.to_path_buf());
        self.recent.truncate(MOST_KEPT);
        self.save();
    }

    /// The latest of the files opened or saved lately: as many as Open
    /// Recent lists.
    pub fn recent_listed(&self) -> &[PathBuf] {
        &self.recent[..self.recent.len().min(MOST_RECENT)]
    }

    /// A file that's no longer there to open.
    pub fn forget(&mut self, file: &Path) {
        self.recent.retain(|other| other != file);
        self.save();
    }

    /// The rulers are shown along the work area, or aren't, from now
    /// on.
    pub fn shows_rulers(&mut self, shown: bool) {
        if self.rulers_hidden == shown {
            self.rulers_hidden = !shown;
            self.save();
        }
    }

    /// The guides ruled across the cloth are shown, or aren't, from now
    /// on: the rulers as they are.
    pub fn shows_guides(&mut self, shown: bool) {
        if self.guides_hidden == shown {
            self.guides_hidden = !shown;
            self.save();
        }
    }

    /// The Gantt chart is shown under the cloth, or isn't, from now on.
    pub fn shows_gantt(&mut self, shown: bool) {
        if self.gantt != shown {
            self.gantt = shown;
            self.save();
        }
    }

    /// The Gantt chart is this tall from now on.
    pub fn gantt_is_tall(&mut self, tall: f32) {
        if self.gantt_tall != Some(tall) {
            self.gantt_tall = Some(tall);
            self.save();
        }
    }

    /// The MCP server is to run, or not, from now on.
    pub fn runs_mcp(&mut self, on: bool) {
        if self.mcp_server != on {
            self.mcp_server = on;
            self.save();
        }
    }

    /// The Agent panel talks to this agent from now on.
    pub fn assists_with(&mut self, agent: &str) {
        if self.assistant.as_deref() != Some(agent) {
            self.assistant = Some(agent.to_string());
            self.save();
        }
    }

    /// An extension is let run from now on, for as long as its files
    /// come to this.
    pub fn trusts(&mut self, extension: &str, print: &str) {
        if self.extensions_trusted.get(extension).map(String::as_str) != Some(print) {
            self.extensions_trusted.insert(extension.to_string(), print.to_string());
            self.save();
        }
    }

    /// What an extension's window that's kept is set to, from now on:
    /// what's set otherwise than at first, by what each thing asked
    /// goes by (none: it's all as it is at first).
    pub fn keeps_values(&mut self, extension: &str, values: BTreeMap<String, serde_json::Value>) {
        if self
            .extension_values
            .get(extension)
            .map_or(values.is_empty(), |kept| *kept == values)
        {
            return;
        }
        if values.is_empty() {
            self.extension_values.remove(extension);
        } else {
            self.extension_values.insert(extension.to_string(), values);
        }
        self.save();
    }

    /// An extension that's gone: it's asked about again, added again,
    /// and its window is as it is at first.
    pub fn forgets_extension(&mut self, extension: &str) {
        let trusted = self.extensions_trusted.remove(extension).is_some();
        let set = self.extension_values.remove(extension).is_some();
        if trusted || set {
            self.save();
        }
    }

    /// The Agent panel asks an agent for this model from now on, or
    /// (None) leaves the agent its own choice; and likewise how hard
    /// it's to think.
    pub fn assists_on(&mut self, agent: &str, model: Option<&str>) {
        let was = self.assistant_models.get(agent).map(String::as_str);
        if was != model {
            match model {
                Some(model) => self.assistant_models.insert(agent.to_string(), model.to_string()),
                None => self.assistant_models.remove(agent),
            };
            self.save();
        }
    }

    pub fn assists_at(&mut self, agent: &str, effort: Option<&str>) {
        let was = self.assistant_efforts.get(agent).map(String::as_str);
        if was != effort {
            match effort {
                Some(effort) => self.assistant_efforts.insert(agent.to_string(), effort.to_string()),
                None => self.assistant_efforts.remove(agent),
            };
            self.save();
        }
    }

    /// Everything for AI agents is put away, or brought back.
    pub fn turns_ai(&mut self, off: bool) {
        if self.ai_off != off {
            self.ai_off = off;
            self.save();
        }
    }

    /// The app speaks this language from now on, by its code; or
    /// (none) the computer's.
    pub fn speaks(&mut self, language: Option<&str>) {
        if self.language.as_deref() != language {
            self.language = language.map(str::to_string);
            self.save();
        }
    }

    /// The window is light, dark or as the computer is from now on.
    pub fn appears(&mut self, appearance: Appearance) {
        if self.appearance != appearance {
            self.appearance = appearance;
            self.save();
        }
    }

    /// How large everything in the window is drawn, as a percentage:
    /// one of [`INTERFACE_SIZES`], or 100.
    pub fn interface_size(&self) -> u16 {
        (self.interface_size)
            .filter(|size| INTERFACE_SIZES.contains(size))
            .unwrap_or(100)
    }

    /// Everything in the window is drawn this large from now on.
    pub fn sizes_interface(&mut self, percent: u16) {
        let size = (percent != 100 && INTERFACE_SIZES.contains(&percent)).then_some(percent);
        if self.interface_size != size {
            self.interface_size = size;
            self.save();
        }
    }

    /// A newer version is looked for as the app opens, or isn't.
    pub fn asks_for_updates(&mut self, asks: bool) {
        if self.updates_unasked == asks {
            self.updates_unasked = !asks;
            self.save();
        }
    }

    /// Whether a newer version found is downloaded by itself as the app
    /// is used, to be put in place by Relaunch to Update: so to begin
    /// with.
    pub fn downloads_updates_by_themselves(&self) -> bool {
        !self.updates_undownloaded
    }

    /// A newer version found is downloaded by itself as the app is used,
    /// or only once Update is pressed.
    pub fn downloads_updates(&mut self, by_themselves: bool) {
        if self.updates_undownloaded == by_themselves {
            self.updates_undownloaded = !by_themselves;
            self.save();
        }
    }

    /// A new design is made for this machine from now on, by what it
    /// goes by; or (none) for any. In its usual hoop, until another is
    /// chosen: the hoop chosen for the machine before isn't this one's.
    pub fn makes_for(&mut self, machine: Option<&str>) {
        if self.machine.as_deref() != machine {
            self.machine = machine.map(str::to_string);
            self.hoop = None;
            self.save();
        }
    }

    /// Designs were sent to the machine at this address: it's the one
    /// asked first from now on.
    pub fn sends_to(&mut self, address: &str) {
        if self.sent_to.as_deref() != Some(address) {
            self.sent_to = Some(address.to_string());
            self.save();
        }
    }

    /// A new design is in a hoop of this size from now on.
    pub fn makes_in(&mut self, hoop: Hoop) {
        if !self.hoop.is_some_and(|now| same_hoop(now, hoop)) {
            self.hoop = Some(hoop);
            self.save();
        }
    }

    /// The hoop a new design is in: the one chosen (where it's a size a
    /// hoop can be), or the usual one of the machine new designs are
    /// made for, or of any machine the one a design has at first.
    pub fn new_designs_hoop(&self) -> Hoop {
        let can_be = |hoop: &Hoop| [hoop.width, hoop.height].iter().all(|side| HOOP_SIDES.contains(side));
        (self.hoop.filter(can_be))
            .or_else(|| self.new_designs_machine()?.hoops.first().copied())
            .unwrap_or_default()
    }

    /// The machine a new design is made for, where it's one there is.
    pub fn new_designs_machine(&self) -> Option<Machine> {
        machines::find(&self.own_machines, self.machine.as_deref()?)
    }

    /// The person's machines are these from now on. One that new
    /// designs were made for and isn't among them any more: they're
    /// made for any machine.
    pub fn keeps_machines(&mut self, own: Vec<OwnMachine>) {
        if self.own_machines == own {
            return;
        }
        self.own_machines = own;
        if self.machine.is_some() && self.new_designs_machine().is_none() {
            (self.machine, self.hoop) = (None, None);
        }
        self.save();
    }

    /// The folder the app keeps its own files in, beside these: none,
    /// where these are kept nowhere.
    pub fn folder(&self) -> Option<PathBuf> {
        Some(self.kept_in.as_ref()?.parent()?.to_path_buf())
    }

    /// These settings as a rehearsing copy of the app is given them
    /// (see [`crate::rehearsal`]): kept nowhere, so nothing set there
    /// is written anywhere and nothing is kept beside them; with no
    /// agent server, no file opened lately, no update looked for, and
    /// lessons at the pace a copy plays them. (Whether everything for
    /// agents is put away is as the person has it, for the copy's
    /// window to have the controls theirs has: a copy starts no agent
    /// either way, see [`crate::assistant`].)
    pub fn apart(&self) -> Settings {
        Settings {
            kept_in: None,
            unkept: false,
            mcp_server: false,
            mcp_code: None,
            recent: Vec::new(),
            gallery_folder: None,
            updates_unasked: true,
            updates_undownloaded: true,
            sent_to: None,
            lesson_speed: crate::rehearsal::PACE,
            ..self.clone()
        }
    }

    /// The MCP server's address ends in this from now on.
    pub fn mcp_coded(&mut self, code: &str) {
        if self.mcp_code.as_deref() != Some(code) {
            self.mcp_code = Some(code.to_string());
            self.save();
        }
    }

    /// The kinds of file Export writes, each by its key.
    pub fn exported(&self) -> Vec<String> {
        match &self.export_formats {
            Some(kinds) => kinds.clone(),
            None => vec!["dst".to_string()],
        }
    }

    /// Export writes a kind of file, or doesn't, from now on.
    pub fn exports(&mut self, kind: &str, on: bool) {
        let mut kinds = self.exported();
        kinds.retain(|other| other != kind);
        if on {
            kinds.push(kind.to_string());
        }
        if self.export_formats.as_ref() != Some(&kinds) {
            self.export_formats = Some(kinds);
            self.save();
        }
    }

    /// What Print Template's sheet is made with: as it was last chosen;
    /// and at first the design's contour 2 mm from its stitches, in
    /// color, on the paper of the unit sizes are shown in (Letter with
    /// inches, A4 with any other, as the worksheet is).
    pub fn template(&self) -> Template {
        let paper = match self.unit {
            Unit::Inches => Paper::Letter,
            _ => Paper::A4,
        };
        match &self.print_template {
            Some(kept) => Template {
                shape: match kept.shape.as_str() {
                    "rectangle" => TemplateShape::Rectangle,
                    _ => TemplateShape::Contour,
                },
                margin: if kept.margin.is_finite() {
                    kept.margin.clamp(0.0, Template::WIDEST)
                } else {
                    Template::MARGIN
                },
                paper: match kept.paper.as_str() {
                    "letter" => Paper::Letter,
                    "a4" => Paper::A4,
                    _ => paper,
                },
                color: kept.color,
                pages: match kept.pages.as_deref() {
                    Some("several") => TemplatePages::Several,
                    _ => TemplatePages::One,
                },
            },
            None => Template {
                paper,
                ..Template::default()
            },
        }
    }

    /// Print Template's sheet is made with this from now on.
    pub fn set_template(&mut self, template: Template) {
        if self.template() == template {
            return;
        }
        self.print_template = Some(TemplateKept {
            shape: match template.shape {
                TemplateShape::Contour => "contour",
                TemplateShape::Rectangle => "rectangle",
            }
            .to_string(),
            margin: template.margin,
            paper: match template.paper {
                Paper::A4 => "a4",
                Paper::Letter => "letter",
            }
            .to_string(),
            color: template.color,
            pages: (template.pages == TemplatePages::Several).then(|| "several".to_string()),
        });
        self.save();
    }

    /// The hoops Export Sizes makes a design for, smallest first.
    pub fn sizes_exported(&self) -> Vec<Hoop> {
        let chosen = match &self.export_sizes {
            Some(sizes) => sizes.clone(),
            None => vec![[100.0, 100.0], [130.0, 180.0], [160.0, 260.0]],
        };
        let is = |hoop: &Hoop| {
            chosen
                .iter()
                .any(|[wide, tall]| *wide == hoop.width && *tall == hoop.height)
        };
        Hoop::SIZES.into_iter().filter(is).collect()
    }

    /// Export Sizes makes a design for a hoop, or doesn't, from now on.
    pub fn exports_size(&mut self, hoop: Hoop, on: bool) {
        let mut sizes: Vec<[f64; 2]> = (self.sizes_exported().iter())
            .filter(|other| **other != hoop)
            .map(|other| [other.width, other.height])
            .collect();
        if on {
            sizes.push([hoop.width, hoop.height]);
        }
        if self.export_sizes.as_ref() != Some(&sizes) {
            self.export_sizes = Some(sizes);
            self.save();
        }
    }

    /// The designs of the start screen are shown as a list, or as
    /// cards, from now on.
    pub fn lists_designs(&mut self, list: bool) {
        if self.home_list != list {
            self.home_list = list;
            self.save();
        }
    }

    /// The cloth is looked at this way from now on.
    pub fn looks(&mut self, look: Look) {
        if self.look != look {
            self.look = look;
            self.save();
        }
    }

    /// The panels down the right of the work area are put away, or
    /// brought back, from now on.
    pub fn hides_panels(&mut self, hidden: bool) {
        if self.panels_hidden != hidden {
            self.panels_hidden = hidden;
            self.save();
        }
    }

    /// Where a panel is: docked at the window's left or at its right,
    /// or floating.
    pub fn at(&self, panel: &str) -> Dock {
        let first = if FLOATS_AT_FIRST.contains(&panel) {
            Dock::Float
        } else {
            Dock::default()
        };
        self.placed.get(panel).map_or(first, |placed| placed.at)
    }

    /// A panel is docked at the window's left, or at its right, or
    /// floats, from now on. Docked, it's there to see: the docked
    /// panels aren't put away any more.
    pub fn docks_panel(&mut self, panel: &str, at: Dock) {
        let mut placed = self.placed.get(panel).copied().unwrap_or_default();
        let shown = at != Dock::Float && self.panels_hidden;
        // (Where it is now may be where its kind is at first.)
        if self.at(panel) != at || shown {
            placed.at = at;
            if at != Dock::Float {
                placed.last_left = at == Dock::Left;
                self.panels_hidden = false;
            }
            self.placed.insert(panel.to_owned(), placed);
            self.save();
        }
    }

    /// A panel is pinned, docked at the side it was last docked at
    /// (the right, if it never was), or let float, from now on.
    pub fn pins_panel(&mut self, panel: &str, pinned: bool) {
        let last_left = self.placed.get(panel).is_some_and(|placed| placed.last_left);
        let at = match (pinned, last_left) {
            (false, _) => Dock::Float,
            (true, true) => Dock::Left,
            (true, false) => Dock::Right,
        };
        self.docks_panel(panel, at);
    }

    /// Where a panel floats, and how tall: as it was last dragged.
    pub fn floating(&self, panel: &str) -> Floating {
        self.floating.get(panel).copied().unwrap_or_default()
    }

    /// A panel is being dragged, or made taller or shorter: where it
    /// is now. It's written down once it's let go, or as the app
    /// closes (see [`Settings::keep`]), not at every move.
    pub fn floats(&mut self, panel: &str, floating: Floating) {
        if self.floating(panel) != floating {
            self.floating.insert(panel.to_owned(), floating);
            self.unkept = true;
        }
    }

    /// Whether a panel is folded to its head alone.
    pub fn is_collapsed(&self, panel: &str) -> bool {
        self.collapsed.contains(panel)
    }

    /// A panel is folded to its head alone, or opened again, from now
    /// on.
    pub fn collapses(&mut self, panel: &str, collapsed: bool) {
        if self.is_collapsed(panel) != collapsed {
            if collapsed {
                self.collapsed.insert(panel.to_owned());
            } else {
                self.collapsed.remove(panel);
            }
            self.save();
        }
    }

    /// The panels come in this order down a side from now on.
    pub fn orders_panels(&mut self, order: Vec<String>) {
        if self.panel_order != order {
            self.panel_order = order;
            self.save();
        }
    }

    /// Whether a panel isn't shown at all: closed in the View menu, or
    /// one of those that are until they're asked for, and never asked
    /// for.
    pub fn is_closed(&self, panel: &str) -> bool {
        if CLOSED_AT_FIRST.contains(&panel) {
            !self.opened.contains(panel)
        } else {
            self.closed.contains(panel)
        }
    }

    /// A panel is closed, or shown again, from now on. Shown again
    /// where it's docked, it's there to see: the docked panels aren't
    /// put away any more.
    pub fn closes_panel(&mut self, panel: &str, closed: bool) {
        if self.is_closed(panel) == closed {
            return;
        }
        // (Each kind is kept by what it isn't at first.)
        let (kept, kept_while) = if CLOSED_AT_FIRST.contains(&panel) {
            (&mut self.opened, !closed)
        } else {
            (&mut self.closed, closed)
        };
        if kept_while {
            kept.insert(panel.to_owned());
        } else {
            kept.remove(panel);
        }
        if !closed && self.at(panel) != Dock::Float {
            self.panels_hidden = false;
        }
        self.save();
    }

    /// Writes down what was changed and isn't written down yet.
    pub fn keep(&mut self) {
        if self.unkept {
            self.unkept = false;
            self.save();
        }
    }

    /// The layers are listed in the order they're sewn, or the last
    /// sewn first, from now on.
    pub fn lists_layers(&mut self, in_sewing_order: bool) {
        if self.layers_in_sewing_order != in_sewing_order {
            self.layers_in_sewing_order = in_sewing_order;
            self.save();
        }
    }

    /// Sizes are to be shown in this unit from now on.
    pub fn shows_in(&mut self, unit: Unit) {
        if self.unit != unit {
            self.unit = unit;
            self.save();
        }
    }

    /// The chart of threads to browse: the one last browsed, if it's
    /// still one there is, or the app's own colors.
    pub fn thread_chart(&self) -> &str {
        let last = self.thread_chart.as_deref().unwrap_or(threads::BASIC);
        let own = self.own_charts.iter().map(|chart| chart.name.as_str());
        (threads::charts().iter().map(|(name, _)| *name))
            .chain(own)
            .find(|name| *name == last)
            .unwrap_or(threads::BASIC)
    }

    /// The one of the person's color tables that goes by `chart`.
    pub fn own_chart(&self, chart: &str) -> Option<&OwnChart> {
        self.own_charts.iter().find(|own| own.name == chart)
    }

    /// Another chart of threads is browsed from now on.
    pub fn browses(&mut self, chart: &str) {
        if self.thread_chart() != chart {
            self.thread_chart = Some(chart.to_string());
            self.save();
        }
    }

    /// A thread was chosen to sew with: it's the latest of the few.
    pub fn used(&mut self, thread: &Thread) {
        if self.recent_threads.first() != Some(thread) {
            self.recent_threads.retain(|other| other != thread);
            self.recent_threads.insert(0, thread.clone());
            self.recent_threads.truncate(RECENT_THREADS);
            self.save();
        }
    }

    /// A color of the person's own, kept with the app's from now on.
    pub fn add_thread(&mut self, thread: Thread) {
        self.own_threads.retain(|other| *other != thread);
        self.own_threads.insert(0, thread);
        self.save();
    }

    /// One of the person's own colors is no longer wanted: not among
    /// the ones chosen lately either.
    pub fn remove_thread(&mut self, thread: &Thread) {
        self.own_threads.retain(|other| other != thread);
        self.recent_threads.retain(|other| other != thread);
        self.save();
    }

    /// A shape (by what it goes by) was added to a design: it's the
    /// latest of the few.
    pub fn used_shape(&mut self, shape: &str) {
        if self.recent_shapes.first().map(String::as_str) != Some(shape) {
            self.recent_shapes.retain(|other| other != shape);
            self.recent_shapes.insert(0, shape.to_string());
            self.recent_shapes.truncate(RECENT_SHAPES);
            self.save();
        }
    }

    /// Shapes of the person's own to keep.
    pub fn add_shapes(&mut self, shapes: Vec<OwnShape>) {
        if !shapes.is_empty() {
            self.own_shapes.splice(0..0, shapes);
            self.save();
        }
    }

    /// One of the person's own shapes isn't wanted any more.
    pub fn remove_shape(&mut self, shape: &str) {
        self.own_shapes.retain(|other| other.id != shape);
        self.recent_shapes.retain(|other| other != shape);
        self.save();
    }

    /// An eye as it's set, kept as a preset of the person's own (since
    /// 0.3.17), after those there are: called as a new one is, `named`
    /// with the first number none of them has in place of its `{}`
    /// ("Preset 2"). Its place among them.
    pub fn keep_eye_preset(&mut self, named: &str, eye: Eye) -> usize {
        let name = (1..)
            .map(|n| named.replace("{}", &n.to_string()))
            .find(|name| self.own_eye_presets.iter().all(|own| own.name != *name))
            .unwrap_or_else(|| named.to_string());
        self.own_eye_presets.push(OwnEyePreset { name, eye });
        self.save();
        self.own_eye_presets.len() - 1
    }

    /// One of the person's own eye presets, by its place, called
    /// otherwise. (Nothing but spaces leaves it as it was.)
    pub fn rename_eye_preset(&mut self, at: usize, name: &str) {
        let name = name.trim();
        if let Some(own) = self.own_eye_presets.get_mut(at)
            && !name.is_empty()
            && own.name != name
        {
            own.name = name.to_string();
            self.save();
        }
    }

    /// One of the person's own eye presets, by its place, isn't wanted
    /// any more.
    pub fn remove_eye_preset(&mut self, at: usize) {
        if at < self.own_eye_presets.len() {
            self.own_eye_presets.remove(at);
            self.save();
        }
    }

    /// A pattern of the person's own to keep for every design, as it
    /// is now: in place of the one called `was`, or of one called the
    /// same, or with the rest.
    pub fn keep_pattern(&mut self, was: Option<&str>, pattern: OwnPattern) {
        let place = |name: &str| self.patterns.iter().position(|other| other.name == name);
        match was.and_then(place).or_else(|| place(&pattern.name)) {
            Some(at) => {
                // (Called as another is now, that one gives way.)
                let name = pattern.name.clone();
                self.patterns[at] = pattern;
                let mut index = 0;
                self.patterns.retain(|other| {
                    index += 1;
                    other.name != name || index == at + 1
                });
            }
            None => self.patterns.push(pattern),
        }
        self.save();
    }

    /// One of the person's own patterns isn't wanted any more.
    pub fn drop_pattern(&mut self, name: &str) {
        let before = self.patterns.len();
        self.patterns.retain(|other| other.name != name);
        if self.patterns.len() != before {
            self.save();
        }
    }

    /// A shape of the catalog to keep, downloaded. (Once: again, it's
    /// what it is now.)
    pub fn download(&mut self, shape: DownloadedShape) {
        self.downloaded_shapes.retain(|other| other.id != shape.id);
        self.downloaded_shapes.insert(0, shape);
        self.save();
    }

    /// A shape downloaded isn't wanted any more: it's there to download
    /// again.
    pub fn remove_downloaded(&mut self, shape: &str) {
        self.downloaded_shapes.retain(|other| other.id != shape);
        self.recent_shapes.retain(|other| other != shape);
        self.save();
    }

    /// A design of the catalog was downloaded, and kept in `file`: it's
    /// among the designs there are, the latest of them.
    pub fn downloaded_design(&mut self, design: &str, file: &Path) {
        self.downloaded_designs.retain(|other| other.id != design);
        self.downloaded_designs.insert(
            0,
            DownloadedDesign {
                id: design.to_string(),
                file: file.to_path_buf(),
            },
        );
        self.opened(file);
    }

    /// The file a design of the catalog was downloaded to, while it's
    /// still there: one deleted since is there to download again.
    pub fn design_kept(&self, design: &str) -> Option<&Path> {
        (self.downloaded_designs.iter())
            .find(|other| other.id == design)
            .map(|other| other.file.as_path())
            .filter(|file| file.is_file())
    }

    pub fn gallery_shows(&mut self, folder: &Path) {
        if self.gallery_folder.as_deref() != Some(folder) {
            self.gallery_folder = Some(folder.to_path_buf());
            self.save();
        }
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_nothing(speed: &f32) -> bool {
    *speed == 0.0
}

impl Settings {
    /// How fast lessons are shown: 1, until another speed is chosen.
    pub fn lesson_speed(&self) -> f32 {
        match self.lesson_speed {
            speed if speed > 0.0 => crate::teacher::snapped(speed),
            _ => 1.0,
        }
    }

    /// Has a lesson's video made in this shape the next time, unless
    /// another is chosen.
    pub fn films_as(&mut self, shape: crate::film::Shape) {
        if self.video_shape != shape {
            self.video_shape = shape;
            self.save();
        }
    }

    /// Whether the pointer of a lesson's video jumps from one place to
    /// the next: Quick Cuts.
    pub fn quick_cuts(&self) -> bool {
        !self.video_whole_trips
    }

    /// Has Quick Cuts on or off from now on.
    pub fn cuts_quick(&mut self, on: bool) {
        if self.quick_cuts() != on {
            self.video_whole_trips = !on;
            self.save();
        }
    }

    /// Has lessons shown at this speed from now on: the nearest of the
    /// speeds there are.
    pub fn shows_lessons_at(&mut self, speed: f32) {
        self.lesson_speed = crate::teacher::snapped(speed);
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use broidy_engine::geom::pt;
    use broidy_engine::model::Color;

    #[test]
    fn what_a_template_is_made_with_is_remembered_and_the_paper_at_first_is_the_units() {
        // At first: the contour 2 mm away, in color, on A4; on Letter
        // where sizes are shown in inches. Nothing's kept of it.
        let mut settings = Settings::default();
        assert_eq!(settings.template(), Template::default());
        assert!(!serde_json::to_string(&settings).unwrap().contains("print_template"));
        settings.unit = Unit::Inches;
        assert_eq!(settings.template().paper, Paper::Letter);
        // Chosen, it's kept and read back; and the paper chosen stays
        // whatever the unit is then.
        let chosen = Template {
            shape: TemplateShape::Rectangle,
            margin: 4.5,
            paper: Paper::A4,
            color: false,
            pages: TemplatePages::One,
        };
        settings.set_template(chosen);
        assert_eq!(settings.template(), chosen);
        let kept = serde_json::to_string(&settings).unwrap();
        assert!(
            kept.contains(r#""print_template":{"shape":"rectangle","margin":4.5,"paper":"a4","color":false}"#),
            "{kept}"
        );
        let read: Settings = serde_json::from_str(&kept).unwrap();
        assert_eq!(read.template(), chosen);
        // Several pages, where a design larger than the paper was had on
        // them, is kept too; one, as it was, isn't said.
        let several = Template {
            pages: TemplatePages::Several,
            ..chosen
        };
        settings.set_template(several);
        let kept = serde_json::to_string(&settings).unwrap();
        assert!(kept.contains(r#""color":false,"pages":"several"}"#), "{kept}");
        let read: Settings = serde_json::from_str(&kept).unwrap();
        assert_eq!(read.template(), several);
        // What a file says that isn't a choice is read as the first.
        let odd: Settings =
            serde_json::from_str(r#"{"print_template":{"shape":"star","margin":900.0,"paper":"a0","color":true}}"#)
                .unwrap();
        assert_eq!(
            odd.template(),
            Template {
                margin: Template::WIDEST,
                ..Template::default()
            }
        );
    }

    #[test]
    fn the_shape_a_lessons_video_was_last_made_in_is_kept() {
        // As the window at first, which a file doesn't say; a file from
        // before reads so.
        let mut settings = Settings::default();
        assert_eq!(settings.video_shape, crate::film::Shape::Window);
        assert!(!serde_json::to_string(&settings).unwrap().contains("video_shape"));
        let before: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(before.video_shape, crate::film::Shape::Window);
        // Another, once a video is made in it, is kept and read back.
        settings.films_as(crate::film::Shape::Vertical);
        let kept = serde_json::to_string(&settings).unwrap();
        assert!(kept.contains(r#""video_shape":"vertical""#), "{kept}");
        let read: Settings = serde_json::from_str(&kept).unwrap();
        assert_eq!(read.video_shape, crate::film::Shape::Vertical);
    }

    #[test]
    fn how_thick_thread_is_drawn_and_where_its_light_is_from_are_kept_once_set() {
        // At first, as the engine has thread, lit straight on; nothing's
        // kept of it, and a file from before them reads so.
        let mut settings = Settings::default();
        assert_eq!(settings.look.thickness_mm(), broidy_engine::plan::THREAD_WIDTH);
        assert_eq!(settings.look.light, Light::StraightOn);
        assert!(!serde_json::to_string(&settings).unwrap().contains("look"));
        let before: Settings = serde_json::from_str(r#"{"look":{"realistic_thread":true}}"#).unwrap();
        assert!(before.look.realistic_thread);
        assert_eq!(before.look.thickness_mm(), 0.4);
        assert_eq!(before.look.light, Light::StraightOn);
        // Set, they're kept and read back.
        let mut look = settings.look;
        look.set_thickness(0.65);
        look.light = Light::BottomLeft;
        settings.looks(look);
        let kept = serde_json::to_string(&settings).unwrap();
        assert!(
            kept.contains(r#""thickness":65"#) && kept.contains(r#""light":"bottom-left""#),
            "{kept}"
        );
        let read: Settings = serde_json::from_str(&kept).unwrap();
        assert_eq!(read.look.thickness_mm(), 0.65);
        assert_eq!(read.look.light, Light::BottomLeft);
        // To the nearest step, and no further than the ends.
        for (asked, set) in [(0.63, 0.65), (0.01, 0.2), (3.0, 0.8), (0.42, 0.4)] {
            look.set_thickness(asked);
            assert_eq!(look.thickness_mm(), set, "{asked}");
        }
        let odd: Settings = serde_json::from_str(r#"{"look":{"thickness":250}}"#).unwrap();
        assert_eq!(odd.look.thickness_mm(), 0.8);
        // The light's way across the cloth: none straight on, and one
        // step's length from anywhere else, to the right and down as the
        // screen goes.
        assert_eq!(Light::StraightOn.toward(), [0.0, 0.0]);
        assert_eq!(Light::Top.toward(), [0.0, -1.0]);
        assert_eq!(Light::Right.toward(), [1.0, 0.0]);
        let [x, y] = Light::TopLeft.toward();
        assert!((x - y).abs() < 1e-6 && x < 0.0 && (x * x + y * y - 1.0).abs() < 1e-6);
        assert_eq!(Light::ALL[4], Light::StraightOn);
    }

    #[test]
    fn the_latest_file_comes_first_and_each_is_listed_once() {
        let mut settings = Settings::default();
        settings.opened(Path::new("/a.svg"));
        settings.opened(Path::new("/b.pes"));
        settings.opened(Path::new("/a.svg"));
        assert_eq!(settings.recent, [PathBuf::from("/a.svg"), PathBuf::from("/b.pes")]);
        for i in 0..80 {
            settings.opened(&PathBuf::from(format!("/{i}.dst")));
        }
        // As many are kept as the start screen has; Open Recent lists
        // the latest of them.
        assert_eq!(settings.recent.len(), MOST_KEPT);
        assert_eq!(settings.recent[0], PathBuf::from("/79.dst"));
        assert_eq!(settings.recent_listed().len(), MOST_RECENT);
        assert_eq!(settings.recent_listed()[9], PathBuf::from("/70.dst"));
        settings.forget(Path::new("/79.dst"));
        assert_eq!(settings.recent[0], PathBuf::from("/78.dst"));
    }

    #[test]
    fn the_threads_chosen_lately_are_a_few_with_the_latest_first() {
        let mut settings = Settings::default();
        let basic = threads::basic();
        for thread in basic {
            settings.used(thread);
        }
        settings.used(&basic[5]);
        assert_eq!(settings.recent_threads.len(), RECENT_THREADS);
        assert_eq!(settings.recent_threads[0], basic[5]);
        assert_eq!(settings.recent_threads[1], basic[12]);
        assert_eq!(
            settings
                .recent_threads
                .iter()
                .filter(|thread| **thread == basic[5])
                .count(),
            1
        );
    }

    #[test]
    fn a_color_of_ones_own_is_kept_until_its_removed() {
        let mut settings = Settings::default();
        let (rose, moss) = (
            Thread::own(Color::rgb(200, 30, 58)),
            Thread::own(Color::rgb(90, 110, 40)),
        );
        settings.add_thread(rose.clone());
        settings.add_thread(moss.clone());
        settings.add_thread(rose.clone());
        assert_eq!(settings.own_threads, [rose.clone(), moss.clone()]);
        settings.used(&rose);
        settings.used(&moss);
        settings.remove_thread(&rose);
        assert_eq!(settings.own_threads, std::slice::from_ref(&moss));
        assert_eq!(settings.recent_threads, [moss]);
    }

    #[test]
    fn the_shapes_added_lately_are_a_few_and_a_shape_removed_isnt_among_them() {
        let mut settings = Settings::default();
        for shape in ["circle", "star", "heart", "plus", "moon", "star"] {
            settings.used_shape(shape);
        }
        assert_eq!(settings.recent_shapes, ["star", "moon", "plus", "heart"]);
        let square = [pt(-0.5, -0.5), pt(0.5, -0.5), pt(0.5, 0.5), pt(-0.5, 0.5)].to_vec();
        let leaves = OwnShape::named("leaves", &[square.clone(), square.clone()]);
        let bud = OwnShape::named("bud", &[square]);
        settings.add_shapes(leaves.clone());
        settings.add_shapes(bud.clone());
        settings.add_shapes(Vec::new());
        let names: Vec<&str> = settings.own_shapes.iter().map(|shape| shape.name.as_str()).collect();
        assert_eq!(names, ["bud", "leaves 1", "leaves 2"]);
        settings.used_shape(&bud[0].id);
        settings.remove_shape(&bud[0].id);
        assert_eq!(settings.own_shapes, leaves);
        assert_eq!(settings.recent_shapes, ["star", "moon", "plus"]);
    }

    #[test]
    fn ones_own_patterns_are_kept_for_every_design_as_they_are_now() {
        let drawn = |name: &str, to: f64| OwnPattern {
            name: name.to_string(),
            folder: String::new(),
            figure: broidy_engine::geom::Path::polyline(&[pt(0.0, 0.0), pt(to, 2.0)], false),
            tile: None,
            layout: None,
        };
        let mut settings = Settings::default();
        settings.keep_pattern(None, drawn("Hills", 4.0));
        settings.keep_pattern(None, drawn("Waves", 5.0));
        // Changed, it's in its place as it is now; called another way,
        // too, and one called so already gives way.
        settings.keep_pattern(Some("Hills"), drawn("Hills", 6.0));
        assert_eq!(settings.patterns, [drawn("Hills", 6.0), drawn("Waves", 5.0)]);
        settings.keep_pattern(None, drawn("Waves", 7.0));
        assert_eq!(settings.patterns, [drawn("Hills", 6.0), drawn("Waves", 7.0)]);
        settings.keep_pattern(Some("Hills"), drawn("Waves", 8.0));
        assert_eq!(settings.patterns, [drawn("Waves", 8.0)]);
        // They're read back as they were written, and none are no word
        // in the file.
        let text = serde_json::to_string(&settings).unwrap();
        assert_eq!(
            serde_json::from_str::<Settings>(&text).unwrap().patterns,
            settings.patterns
        );
        settings.drop_pattern("Waves");
        assert!(settings.patterns.is_empty());
        assert!(!serde_json::to_string(&settings).unwrap().contains("patterns"));
    }

    #[test]
    fn ones_own_eye_presets_are_kept_in_order_named_renamed_and_removed() {
        use broidy_engine::model::{Eye, EyeStyle};
        let mut settings = Settings::default();
        let (cat, cute) = (Eye::of(EyeStyle::Cat), Eye::of(EyeStyle::Cute));
        // Each new one called with the first number none has.
        assert_eq!(settings.keep_eye_preset("Preset {}", cat.clone()), 0);
        assert_eq!(settings.keep_eye_preset("Preset {}", cute.clone()), 1);
        let names = |settings: &Settings| -> Vec<String> {
            (settings.own_eye_presets.iter()).map(|own| own.name.clone()).collect()
        };
        assert_eq!(names(&settings), ["Preset 1", "Preset 2"]);
        settings.rename_eye_preset(0, "  Cat's  ");
        settings.rename_eye_preset(1, "   ");
        assert_eq!(names(&settings), ["Cat's", "Preset 2"]);
        assert_eq!(settings.keep_eye_preset("Preset {}", cat.clone()), 2);
        assert_eq!(names(&settings), ["Cat's", "Preset 2", "Preset 1"]);
        // Read back as they were written, and none are no word in the
        // file.
        let text = serde_json::to_string(&settings).unwrap();
        let read = serde_json::from_str::<Settings>(&text).unwrap();
        assert_eq!(read.own_eye_presets, settings.own_eye_presets);
        assert_eq!(read.own_eye_presets[1].eye, cute);
        for at in [2, 0, 0, 5] {
            settings.remove_eye_preset(at);
        }
        assert!(settings.own_eye_presets.is_empty());
        assert!(!serde_json::to_string(&settings).unwrap().contains("eye_presets"));
    }

    #[test]
    fn the_chart_browsed_is_the_apps_own_until_another_is() {
        let mut settings = Settings::default();
        assert_eq!(settings.thread_chart(), threads::BASIC);
        settings.browses("Madeira Polyneon");
        assert_eq!(settings.thread_chart(), "Madeira Polyneon");
        // (One there no longer is, is as good as none.)
        settings.thread_chart = Some("Gone".to_string());
        assert_eq!(settings.thread_chart(), threads::BASIC);
    }

    #[test]
    fn where_a_panel_floats_is_written_down_once_its_let_go() {
        let folder = std::env::temp_dir().join(format!("broidy-desktop-floating-{}", std::process::id()));
        let file = folder.join("settings.json");
        let mut settings = Settings::kept_in(file.clone());
        assert_eq!(settings.floating("layers"), Floating::default());
        settings.docks_panel("layers", Dock::Float);
        // Dragged, it's where it is, but not written down at each move.
        let dragged = Floating {
            at: Some([120.0, 64.5]),
            tall: None,
            wide: None,
        };
        settings.floats("layers", dragged);
        assert_eq!(settings.floating("layers"), dragged);
        assert_eq!(Settings::kept_in(file.clone()).floating("layers"), Floating::default());
        // Let go, or as the app closes, it is.
        let taller = Floating {
            tall: Some(380.0),
            ..dragged
        };
        settings.floats("layers", taller);
        settings.keep();
        let again = Settings::kept_in(file.clone());
        assert_eq!(again.at("layers"), Dock::Float);
        assert_eq!(again.floating("layers"), taller);
        // (Each panel is where it is: another isn't moved with it.)
        assert_eq!(again.at("sequence"), Dock::Right);
        assert_eq!(again.floating("sequence"), Floating::default());
        // Pinned, a panel is docked where it last was: at the right
        // at first, then at the left once it's been there.
        settings.pins_panel("layers", true);
        assert_eq!(settings.at("layers"), Dock::Right);
        settings.docks_panel("layers", Dock::Left);
        settings.pins_panel("layers", false);
        assert_eq!(Settings::kept_in(file.clone()).at("layers"), Dock::Float);
        settings.pins_panel("layers", true);
        assert_eq!(Settings::kept_in(file.clone()).at("layers"), Dock::Left);
        assert_eq!(Settings::kept_in(file.clone()).at("sequence"), Dock::Right);
        settings.docks_panel("layers", Dock::Float);
        // Put away, the docked panels are back once one is docked;
        // one let float leaves them away.
        settings.hides_panels(true);
        settings.docks_panel("sequence", Dock::Float);
        assert!(settings.panels_hidden);
        settings.docks_panel("sequence", Dock::Left);
        assert!(!settings.panels_hidden);
        // Folded to its head, it's folded the next time too.
        assert!(!again.is_collapsed("layers"));
        settings.collapses("layers", true);
        assert!(Settings::kept_in(file.clone()).is_collapsed("layers"));
        settings.collapses("layers", false);
        assert!(!Settings::kept_in(file.clone()).is_collapsed("layers"));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn what_was_remembered_is_there_the_next_time() {
        let folder = std::env::temp_dir().join(format!("broidy-desktop-settings-{}", std::process::id()));
        let file = folder.join("deep").join("settings.json");
        let mut settings = Settings::kept_in(file.clone());
        assert!(settings.recent.is_empty());
        settings.opened(Path::new("/designs/rose.svg"));
        settings.gallery_shows(Path::new("/designs"));
        let rose = Thread::own(Color::rgb(200, 30, 58));
        settings.add_thread(rose.clone());
        settings.used(&threads::basic()[3]);
        settings.browses("Janome");

        let again = Settings::kept_in(file.clone());
        assert_eq!(again.recent, [PathBuf::from("/designs/rose.svg")]);
        assert_eq!(again.gallery_folder, Some(PathBuf::from("/designs")));
        assert_eq!(again.own_threads, [rose]);
        assert_eq!(again.recent_threads, [threads::basic()[3].clone()]);
        assert_eq!(again.thread_chart(), "Janome");
        // A file that isn't settings is as good as none.
        std::fs::write(&file, "not json").unwrap();
        assert!(Settings::kept_in(file).recent.is_empty());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
