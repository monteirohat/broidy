//! The design an agent is working on, and what each tool does to it.

use crate::args::{self, Args, mm};
use crate::picture;
use crate::role::Role;
use broidy_engine::checks::{self, Issue, Problem, Severity};
use broidy_engine::formats::{self, Format};
use broidy_engine::geom::{Path, Point, Rect, Transform};
use broidy_engine::io::{self, Bundle, Paper, SvgOptions, Worksheet};
use broidy_engine::machines;
use broidy_engine::model::{
    AlignBy, AlignTo, Color, Design, Distribute, Fabric, FillStitch, FillStyle, GroupId, Hoop, LayerId, Lettering,
    Object, ObjectId, PhotoStitch, RegularTo, Sett, Spool, Stitch,
};
use broidy_engine::patterns;
use broidy_engine::plan::{self, StitchPlan};
use broidy_engine::raster::Raster;
use broidy_engine::shapes::{self, catalog::CatalogShape};
use broidy_engine::stitch::couching;
use broidy_engine::text::{self, Fonts};
use broidy_engine::threads::Chart;
use serde_json::{Map, Value, json};
use std::path::{Path as FilePath, PathBuf};

mod art;
mod more;
mod reshape;
mod smart;

/// What a tool answers with: the blocks of its result.
pub type Said = Result<Vec<Value>, String>;

/// What a design says to an agent from outside while the person has
/// teaching mode on.
const TEACHING_MODE: &str = "The person has Teaching Mode on: they want to be shown how it's done, not to have it done. \
Show it in the window with teach, a step at a time, rather than change the design with the other tools.";

/// How many changes to a design can be taken back.
const UNDO: usize = 30;

/// How many designs are kept read at once.
const KEPT: usize = 8;

/// How many objects a design's listing names before it says how many
/// more there are.
const LISTED: usize = 300;

/// An outline longer than this, as text, is left out of what's said of
/// an object unless it's asked for.
const OUTLINE_SAID: usize = 4000;

/// A satin's width where none is given, mm.
const SATIN_WIDTH: f64 = 3.0;

/// The settings each kind of stitch has, by the names they're given in.
const SETTINGS: [(&str, &[&str]); 17] = [
    ("run", &["length", "passes", "bean", "joined"]),
    (
        "satin",
        &[
            "column",
            "width",
            "spacing",
            "style",
            "underlay",
            "underlay_inset",
            "underlay_spacing",
            "pull",
            "split",
            "short_stitches",
            "lean",
            "even",
            "spacing_at",
            "square",
            "corners",
            "colors",
            "pattern",
            "pattern_length",
            "pattern_margin",
            "pattern_flip",
            "joins",
        ],
    ),
    (
        "fill",
        &[
            "angle",
            "spacing",
            "length",
            "underlay",
            "underlay_inset",
            "underlay_spacing",
            "pull",
            "stagger",
            "fade",
            "guide",
            "pattern",
            "turning",
            "texture",
            "style",
            "randomness",
            "feather",
            "edges",
            "outside",
        ],
    ),
    ("contour", &["spacing", "length", "spiral"]),
    ("blanket", &["spacing", "width", "flip"]),
    ("cross", &["cell"]),
    ("applique", &["width", "spacing", "underlay", "position"]),
    ("photo", &["style", "contrast", "dark_cloth", "background"]),
    (
        "meander",
        &[
            "pattern",
            "scale",
            "spacing",
            "length",
            "smoothness",
            "randomness",
            "rotation",
            "seed",
            "crossings",
            "padding",
        ],
    ),
    ("ripple", &["spacing", "length", "spiral"]),
    (
        "flow",
        &[
            "pattern",
            "seed",
            "stroke",
            "stroke_variation",
            "spacing",
            "spacing_variation",
            "angle",
            "angle_variation",
            "curvature",
            "curvature_variation",
            "jitter",
            "padding",
            "overlap",
            "length",
            "shortest",
            "passes",
            "connection",
            "jump",
            "direction",
            "guides",
            "centre",
            "inward",
            "turn",
            "branch",
            "staggered",
            "turns",
        ],
    ),
    ("tartan", &["sett", "angle", "spacing", "length", "one_way"]),
    (
        "motif",
        &[
            "motif", "angle", "size", "spacing", "length", "figure", "tile", "layout", "named", "outline", "bean",
        ],
    ),
    ("border", &["length", "passes"]),
    ("sashiko", &["pattern", "size", "length", "angle", "bean", "band"]),
    ("manual", &[]),
    (
        "couching",
        &[
            "spacing", "width", "fill", "rows", "center", "corner", "back", "angle", "guide",
        ],
    ),
];

/// The settings each way of sewing a photo has, besides those every
/// photo has.
const PHOTO_STYLES: [(&str, &[&str]); 2] = [
    (
        "flash",
        &[
            "angle",
            "spacing",
            "density",
            "run",
            "min_width",
            "thread_width",
            "gamma",
        ],
    ),
    ("reef", &["spacing", "open", "stitch", "detail", "winding", "seed"]),
];

/// What export writes besides a machine's file, by the path's ending.
/// A place of the cloth counts as sewn in a density map from this much
/// thread round it, mm to the square millimetre.
const SEWN: f64 = 0.5;
const ALSO_WRITTEN: [&str; 5] = ["html", "pdf", "png", "svg", "zip"];

/// The biggest picture file a photo is made of.
const MOST_PICTURE: u64 = 40 * 1024 * 1024;

/// What of lettering can be set by name.
const LETTERING: [&str; 9] = [
    "text",
    "font",
    "size",
    "letter_spacing",
    "line_spacing",
    "align",
    "bold",
    "italic",
    "baseline",
];

/// Broidy's own fonts: each file, and whether it's drawn in single
/// lines, to be sewn along them.
#[cfg(feature = "own-fonts")]
macro_rules! own_fonts {
    ($(($file:literal, $lines:literal)),* $(,)?) => {
        [$((include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../fonts/", $file)).as_slice(), $lines)),*]
    };
}

#[cfg(feature = "own-fonts")]
const OWN_FONTS: [(&[u8], bool); 17] = own_fonts![
    ("bebas-neue.ttf", false),
    ("cookie.ttf", false),
    ("dancing-script.ttf", false),
    ("fredoka.ttf", false),
    ("graduate.ttf", false),
    ("oswald.ttf", false),
    ("righteous.ttf", false),
    ("sacramento.ttf", false),
    ("satisfy.ttf", false),
    ("staatliches.ttf", false),
    ("yellowtail.ttf", false),
    ("ems-allure.ttf", true),
    ("ems-readability.ttf", true),
    ("ems-tech.ttf", true),
    ("hershey-sans.ttf", true),
    ("hershey-script.ttf", true),
    ("relief-singleline.ttf", true),
];

/// The font words are set in where none is asked for.
const USUAL_FONT: &str = "Oswald";

/// The fonts there are to set words in.
struct Library {
    fonts: Fonts,
    /// Broidy's own families, and those of them drawn in single lines.
    own: Vec<String>,
    lines: Vec<String>,
    /// Whether the computer's fonts have been added.
    computers: bool,
}

impl Library {
    fn new() -> Library {
        #[allow(unused_mut)]
        let mut library = Library {
            fonts: Fonts::new(),
            own: Vec::new(),
            lines: Vec::new(),
            computers: false,
        };
        #[cfg(feature = "own-fonts")]
        for (file, lines) in OWN_FONTS {
            let families = library.fonts.add(file.to_vec());
            if lines {
                library.lines.extend(families.iter().cloned());
            }
            library.own.extend(families);
        }
        library.own.sort();
        library.lines.sort();
        library
    }

    /// A host's fonts: all there are to set words in, and which of
    /// them are drawn in single lines.
    fn of(fonts: Fonts, lines: &[String]) -> Library {
        let mut own = fonts.families();
        own.sort();
        let mut lines: Vec<String> = own.iter().filter(|family| lines.contains(family)).cloned().collect();
        lines.sort();
        Library {
            fonts,
            own,
            lines,
            computers: true,
        }
    }

    /// Adds the computer's fonts, where they aren't there yet.
    fn with_computers(&mut self) -> &Fonts {
        if !self.computers {
            self.fonts.add_system();
            self.computers = true;
        }
        &self.fonts
    }

    /// The family that goes by `name`, as the fonts have it: Broidy's
    /// own first, then the computer's.
    fn family(&mut self, name: &str) -> Result<String, String> {
        let named = |fonts: &Fonts| {
            fonts
                .families()
                .into_iter()
                .find(|family| family.eq_ignore_ascii_case(name))
        };
        if let Some(family) = named(&self.fonts) {
            return Ok(family);
        }
        named(self.with_computers())
            .ok_or_else(|| format!("There's no font called \"{name}\". list_fonts says which there are."))
    }
}

/// When a file was last written, and how long it is: what a change made
/// to it by another program is told by.
/// (Of a host's design: no time, and the number the host gives it.)
type Stamp = (Option<std::time::SystemTime>, u64);

/// The stamp nothing has: what's kept under it is read again.
const UNREAD: Stamp = (None, u64::MAX);

fn stamp(file: &std::path::Path) -> std::io::Result<Stamp> {
    let about = std::fs::metadata(file)?;
    Ok((about.modified().ok(), about.len()))
}

/// A design that's being worked on: what its file holds, read once and
/// kept until the file changes under it.
struct Open {
    /// The SVG it's kept in.
    file: PathBuf,
    design: Design,
    /// The file as it was when it was last read or written here.
    stamp: Stamp,
    /// Its stitches, once they've been asked for, until it changes.
    plan: Option<StitchPlan>,
    /// The design as it was before each of the last changes made here.
    undo: Vec<Design>,
    /// And as it was before each of those taken back since the last
    /// change: to make again.
    redo: Vec<Design>,
}

impl Open {
    fn plan(&mut self) -> &StitchPlan {
        let design = &self.design;
        self.plan.get_or_insert_with(|| plan::plan(design))
    }

    /// Has the design kept as it is now: written to its file or, of a
    /// host's, handed to the host. (What a host makes of it is the
    /// host's to say: it's read again before anything else is done.)
    fn save(&mut self, host: Option<&dyn Host>) -> Result<(), String> {
        if let Some(host) = host {
            host.write(&self.file.to_string_lossy(), &self.design)?;
            self.stamp = UNREAD;
            return Ok(());
        }
        write_whole(&self.file, io::design_to_svg(&self.design).as_bytes())?;
        self.stamp = stamp(&self.file).map_err(|e| format!("{} couldn't be read back: {e}", self.file.display()))?;
        Ok(())
    }
}

/// A design a host has.
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    /// What it goes by, for as long as it's there.
    pub id: String,
    pub name: String,
    /// It's the one on the screen, being worked on.
    pub in_front: bool,
    /// How many objects are in it.
    pub objects: usize,
    /// Its hoop, mm: across and down.
    pub hoop: (f64, f64),
}

/// What a host's designs hold, and what can be done with them there,
/// beyond the least: objects with their outlines, stitches and threads,
/// in a hoop. A tool that needs more is offered only where it's there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Holds {
    /// The whole of a design as the engine has it: its name, cloth,
    /// machine and settings, pictures, and every kind of object and
    /// everything about each.
    pub whole: bool,
    /// Files an agent names by their paths, to read and to write: the
    /// host is on a computer. (It opens and saves designs there too:
    /// [`Host::open`], [`Host::save`].)
    pub files: bool,
    /// Layers and groups, to name objects by.
    pub arranged: bool,
    /// Objects picked on its screen ([`Host::picked`], [`Host::pick`]).
    pub picks: bool,
    /// A window an agent can have a lesson shown in ([`Host::teach`])
    /// and be told of ([`Host::guide`]).
    pub window: bool,
}

/// A program that keeps designs of its own (an app, with one of them on
/// its screen), for the server to work on in place of files. An agent's
/// calls then say which design by what it goes by there, or by its
/// name; each change is handed to the host, to make of it one change
/// of its own.
pub trait Host: Send {
    /// The designs there are.
    fn designs(&self) -> Vec<Listed>;
    /// A number that's another whenever the design has changed, by
    /// anyone. None: there's no such design.
    fn revision(&self, id: &str) -> Option<u64>;
    /// The design as it is, and its revision.
    fn read(&self, id: &str) -> Result<(Design, u64), String>;
    /// Has the design be this from now on.
    fn write(&self, id: &str, design: &Design) -> Result<(), String>;
    /// Starts a design, with what's in this one: what it goes by.
    fn create(&self, design: &Design) -> Result<String, String>;
    /// Takes back the last change made to it, whoever made it.
    fn undo(&self, id: &str) -> Result<(), String>;
    /// What its designs hold: the least, unless it says more.
    fn holds(&self) -> Holds {
        Holds::default()
    }
    /// Shows a lesson in its window, as `teach` was called: what the
    /// agent is told of how it went.
    fn teach(&self, _lesson: &Args) -> Said {
        Err("There's no window here to show a lesson in.".into())
    }
    /// What its window has, as `gui_guide` was called.
    fn guide(&self, _asked: &Args) -> Said {
        Err("There's no window here to tell of.".into())
    }
    /// Reads a picture into the parts a lesson would draw and a plan
    /// to draw them by, as `reference_shapes` was called: which file
    /// it may be is the host's to say, and nothing is changed.
    fn drawing(&self, _asked: &Args) -> Said {
        Err("There's no window here to draw a picture in.".into())
    }
    /// While a lesson has its window: how it stands, in a sentence
    /// ("A lesson is playing (step 2 of 5)."). The design is the
    /// lesson's then.
    fn lesson(&self) -> Option<String> {
        None
    }
    /// Whether the person has asked to be shown how things are done
    /// rather than have them done (its teaching mode is on): said to an
    /// agent from outside in the design it reads.
    fn teaching(&self) -> bool {
        false
    }
    /// Puts the choice to the person in its own conversation, as
    /// `ask_teach_or_do` was called: to be shown how `task` is done, or
    /// to have it done. What the agent is told: whether it was asked.
    fn offer(&self, _task: &str) -> Said {
        Err("There's no conversation here to ask the person in.".into())
    }
    /// Makes the change last taken back again.
    fn redo(&self, _id: &str) -> Result<(), String> {
        Err("Nothing can be made again here.".into())
    }
    /// The objects picked in a design on its screen, in sewing order.
    fn picked(&self, _id: &str) -> Result<Vec<ObjectId>, String> {
        Err("Nothing's picked here.".into())
    }
    /// Picks these objects in a design, and nothing else.
    fn pick(&self, _id: &str, _ids: &[ObjectId]) -> Result<(), String> {
        Err("Nothing's picked here.".into())
    }
    /// Opens a file as a design of its own: what it goes by, and what
    /// of the file was left out in the reading. (An EXP in the threads
    /// of the list beside it, where [`io::thread_lists_beside`] says, as
    /// `import_design` makes a design of one.)
    fn open(&self, _file: &FilePath) -> Result<(String, Vec<String>), String> {
        Err("No files are opened here.".into())
    }
    /// Saves a design to its file or, with one given, to that, its
    /// file from then on: where it was saved.
    fn save(&self, _id: &str, _to: Option<&FilePath>) -> Result<PathBuf, String> {
        Err("No files are saved here.".into())
    }
    /// The shapes downloaded in it from the catalog (see
    /// [`shapes::catalog`]), to add as the ready ones are: none, unless
    /// it says.
    fn shapes(&self) -> Vec<CatalogShape> {
        Vec::new()
    }
    /// What object `id`, new in the design, is called among the
    /// others, as the host names a new object of its stitch, in its own
    /// words ("Border 2"): none, unless it says.
    fn name_for(&self, _design: &Design, _id: ObjectId) -> Option<String> {
        None
    }
    /// What a smart object of this kind ("flower"), new in the design,
    /// is called, and what each kind of its parts is ("petal": each is
    /// that and its number), as the host names its own, in its own
    /// words ("Flower 2", "Petal"): none, unless it says.
    fn smart_names(
        &self,
        _design: &Design,
        _kind: &str,
    ) -> Option<(String, std::collections::BTreeMap<String, String>)> {
        None
    }
}

/// What the server keeps between one call and the next. Nothing an
/// agent has to know of: every call says which design it's about, by
/// the design's file, and the file is the design. (Or, with a [`Host`],
/// by what the design goes by there.)
pub struct Session {
    /// The designs worked on lately, the latest last.
    open: Vec<Open>,
    library: Option<Library>,
    /// Whose the designs are, where they aren't files.
    host: Option<Box<dyn Host>>,
    /// Which of the host's own two agents is calling, where it's one of
    /// them: said with each message ([`Session::acts_as`]).
    role: Option<Role>,
}

impl Default for Session {
    fn default() -> Session {
        Session::new()
    }
}

// --- files ------------------------------------------------------------------

/// Where a path an agent gives is: `~` is the home folder, and a path
/// that doesn't start at the root starts where the server was started.
fn place(text: &str) -> Result<PathBuf, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("`path` is empty.".into());
    }
    let path = match (text.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => PathBuf::from(text),
    };
    if path.is_absolute() {
        return Ok(path);
    }
    let here = std::env::current_dir().map_err(|e| format!("Give the whole path, from the root: {e}"))?;
    Ok(here.join(path))
}

fn extension(path: &std::path::Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn stem(path: &std::path::Path) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("design")
        .to_string()
}

/// Writes a file whole or not at all: beside where it goes, onto the
/// disk, then moved over what was there.
fn write_whole(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write as _;
    let mut beside = path.as_os_str().to_owned();
    beside.push(format!(".{}.part", std::process::id()));
    let beside = PathBuf::from(beside);
    let written = std::fs::File::create(&beside)
        .and_then(|mut part| part.write_all(bytes).and_then(|()| part.sync_all()))
        .and_then(|()| std::fs::rename(&beside, path));
    written.map_err(|e| {
        let _ = std::fs::remove_file(&beside);
        format!("{} couldn't be written: {e}", path.display())
    })
}

/// Refuses to write over a file that's there unless it was asked for.
fn free(path: &std::path::Path, replace: bool) -> Result<(), String> {
    if path.exists() && !replace {
        return Err(format!(
            "{} is there already. Say `replace: true` to write over it.",
            path.display()
        ));
    }
    Ok(())
}

// --- what's said back ---------------------------------------------------------

fn said(value: Value) -> Vec<Value> {
    vec![json!({"type": "text", "text": value.to_string()})]
}

fn bounds(r: Rect) -> Value {
    if r.is_empty() {
        return Value::Null;
    }
    json!([mm(r.min.x), mm(r.min.y), mm(r.max.x), mm(r.max.y)])
}

/// An object in a line: enough to tell it from the others and to know
/// where it is.
/// Names object `id`, just added to `design`, as a new object of its
/// stitch is called: as the host calls it ([`Host::name_for`]), or,
/// with no host that says, by its kind and a number past any in use
/// among that kind ("Border 2"). One with a name keeps it.
fn name_new(host: Option<&dyn Host>, design: &mut Design, id: ObjectId) {
    let Some(object) = design.object(id).filter(|object| object.name.is_empty()) else {
        return;
    };
    let kind = object.stitch.kind();
    let name = host.and_then(|host| host.name_for(design, id)).unwrap_or_else(|| {
        let mut letters = kind.chars();
        let called: String = (letters.next().into_iter())
            .flat_map(char::to_uppercase)
            .chain(letters)
            .collect();
        let others = || design.objects.iter().filter(|other| other.id != id);
        let mut number = others().filter(|other| other.stitch.kind() == kind).count() + 1;
        loop {
            let name = format!("{called} {number}");
            if !others().any(|other| other.name == name) {
                return name;
            }
            number += 1;
        }
    });
    if let Some(object) = design.object_mut(id) {
        object.name = name;
    }
}

fn row(object: &Object, stitches: Option<usize>) -> Value {
    let mut row = json!({
        "id": object.id.0,
        "kind": object.stitch.kind(),
        "thread": object.thread.to_hex(),
        "bounds": bounds(object.bounds()),
    });
    let mut put = |key: &str, value: Value| {
        row[key] = value;
    };
    if !object.name.is_empty() {
        put("name", json!(object.name));
    }
    if let Some(spool) = &object.spool {
        put("spool", json!(spool.label()));
    }
    if let Some(lettering) = &object.lettering {
        put(
            "text",
            json!({"text": lettering.text, "font": lettering.font, "size": mm(lettering.size)}),
        );
    }
    for (key, set) in [("hidden", object.hidden), ("locked", object.locked)] {
        if set {
            put(key, json!(true));
        }
    }
    if let Some(layer) = object.layer {
        put("layer", json!(layer.0));
    }
    if let Some(copy) = object.copy_of {
        put("copy_of", json!({"of": copy.of.0}));
    }
    if let Some(group) = object.group {
        put("group", json!(group.0));
    }
    if let Some(stitches) = stitches {
        put("stitches", json!(stitches));
    }
    row
}

fn severity(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Note => "note",
    }
}

/// What's wrong, by a name to tell it by and in a sentence.
fn problem(problem: &Problem) -> (&'static str, String) {
    let n = |v: f64| mm(v).to_string();
    match problem {
        Problem::TooBigForHoop {
            width,
            height,
            hoop_width,
            hoop_height,
        } => (
            "too_big_for_hoop",
            format!(
                "The design is {} × {} mm: bigger than its {} × {} mm hoop.",
                n(*width),
                n(*height),
                n(*hoop_width),
                n(*hoop_height)
            ),
        ),
        Problem::OutsideHoop => (
            "outside_hoop",
            "The design would fit the hoop, but reaches past its edge where it is.".into(),
        ),
        Problem::LongStitch { length } => (
            "long_stitch",
            format!("A stitch {} mm long: longer than machines sew.", n(*length)),
        ),
        Problem::ShortRun { stitches, length } => (
            "short_run",
            format!(
                "A length of only {stitches} stitches ({} mm): too short to hold, it may pull out.",
                n(*length)
            ),
        ),
        Problem::Dense { thread_per_mm2 } => (
            "dense",
            format!(
                "Too much thread in one place ({} mm of it to the mm²): the cloth puckers and needles break.",
                n(*thread_per_mm2)
            ),
        ),
        Problem::NarrowSatin { width } => (
            "narrow_satin",
            format!(
                "A satin {} mm wide: too narrow to sew cleanly. A running stitch does better.",
                n(*width)
            ),
        ),
        Problem::WideSatin { width } => (
            "wide_satin",
            format!(
                "A satin {} mm wide whose stitches aren't split: they'd snag.",
                n(*width)
            ),
        ),
        Problem::TinyFill { size } => (
            "tiny_fill",
            format!("A fill {} mm across: too small to hold a row of stitches.", n(*size)),
        ),
        Problem::TooManyThreads { threads } => (
            "too_many_threads",
            format!("{threads} threads: more than a machine file can name."),
        ),
        Problem::OffCenter { by } => (
            "off_center",
            format!("The design sits {} mm from the middle of the hoop.", n(*by)),
        ),
        Problem::SmallLettering { height } => (
            "small_lettering",
            format!(
                "Lettering whose capitals are {} mm tall: too small to read once it's sewn.",
                n(*height)
            ),
        ),
        Problem::NarrowFill { width } => (
            "narrow_fill",
            format!(
                "A fill of a shape {} mm wide at its widest: satin along it would sew cleaner.",
                n(*width)
            ),
        ),
        Problem::Gap { width } => (
            "gap",
            format!(
                "A sliver of cloth {} mm wide shows between this fill and one sewn before it.",
                n(*width)
            ),
        ),
        Problem::TravelShows { length } => (
            "travel_shows",
            format!(
                "{} mm of its thread is sewn across the open, where nothing sewn after covers it.",
                n(*length)
            ),
        ),
        Problem::Knot { stitches } => (
            "knot",
            format!(
                "{stitches} needle holes in a row in all but the same place: the cloth is cut there and the thread knots."
            ),
        ),
        Problem::SmallMotif { size } => (
            "small_motif",
            format!(
                "A motif {} mm across: too small for its figure to be made out.",
                n(*size)
            ),
        ),
        Problem::ShortStitch { stitches, shortest } => (
            "short_stitch",
            format!(
                "{stitches} of its stitches are shorter than the design's shortest (down to {} mm): a machine that drops short stitches would drop them.",
                n(*shortest)
            ),
        ),
        Problem::TinyStitches { stitches, mean } => (
            "tiny_stitches",
            format!(
                "{stitches} stitches one after another that average {} mm: so little thread moves with each that it frays at the needle and breaks.",
                n(*mean)
            ),
        ),
        Problem::Covered => (
            "covered",
            "All of it is under fills sewn after it: none of it shows.".into(),
        ),
        Problem::NoRoomForYarn => ("no_room_for_yarn", couching::NO_ROOM.into()),
        Problem::Planner(said) => ("planner", said.clone()),
    }
}

fn issue(issue: &Issue) -> Value {
    let (name, sentence) = problem(&issue.problem);
    let mut said = json!({"severity": severity(issue.severity), "problem": name, "message": sentence});
    if let Some(object) = issue.object {
        said["object"] = json!(object.0);
    }
    if let Some(at) = issue.at {
        said["at"] = json!([mm(at.x), mm(at.y)]);
    }
    said
}

/// A design's layers, bottom up, and its groups: each with what's in it.
fn arrangement(design: &Design) -> (Value, Value) {
    let ids = |ids: Vec<ObjectId>| ids.into_iter().map(|id| id.0).collect::<Vec<_>>();
    let layers: Vec<Value> = design
        .layers
        .iter()
        .map(|layer| {
            let mut said =
                json!({"id": layer.id.0, "name": layer.name, "objects": ids(design.layer_objects(Some(layer.id)))});
            for (key, set) in [("hidden", layer.hidden), ("locked", layer.locked)] {
                if set {
                    said[key] = json!(true);
                }
            }
            said
        })
        .collect();
    let groups: Vec<Value> = design
        .groups
        .iter()
        .map(|group| {
            let mut said =
                json!({"id": group.id.0, "name": group.name, "objects": ids(design.group_objects(group.id))});
            if let Some(parent) = group.parent {
                said["in_group"] = json!(parent.0);
            }
            if let Some(made) = &group.smart {
                said["smart"] = json!(smart::kind(&made.of));
            }
            said
        })
        .collect();
    (json!(layers), json!(groups))
}

// --- reading what's asked for ---------------------------------------------------

fn positive(args: &Args, key: &str) -> Result<f64, String> {
    let value = args::need_number(args, key)?;
    if value > 0.0 {
        Ok(value)
    } else {
        Err(format!("`{key}` is more than nothing"))
    }
}

fn count(args: &Args, key: &str) -> Result<usize, String> {
    let value = args.get(key).and_then(Value::as_u64).filter(|n| (3..=200).contains(n));
    value
        .map(|n| n as usize)
        .ok_or_else(|| format!("`{key}` is needed: a whole number from 3 to 200"))
}

fn hoop(value: &Value) -> Result<Hoop, String> {
    let wrong = "`hoop` is its width and height in mm, each from 10 to 2000: {\"width\": 100, \"height\": 100}";
    let side = |key: &str| {
        value
            .get(key)
            .and_then(Value::as_f64)
            .filter(|mm| (10.0..=2000.0).contains(mm))
    };
    match (side("width"), side("height")) {
        (Some(width), Some(height)) => Ok(Hoop::new(width, height)),
        _ => Err(wrong.into()),
    }
}

const FABRICS: &str = "woven, light_woven, knit, stretch_knit, cap, soft_cap, pile, leather";

/// A cloth, by the name it's kept under.
fn fabric(name: &str) -> Result<Fabric, String> {
    serde_json::from_value(json!(name)).map_err(|_| format!("`{name}` isn't a cloth. There are: {FABRICS}."))
}

/// A machine, by what it goes by.
fn machine(id: &str) -> Result<&'static machines::Machine, String> {
    machines::find(id.trim())
        .ok_or_else(|| format!("There's no machine `{id}`. list_machines says which there are, by maker."))
}

/// The charts there are, by what an agent calls each.
pub fn chart_keys() -> Vec<&'static str> {
    Chart::ALL.into_iter().map(Chart::key).collect()
}

fn chart(key: &str) -> Result<Chart, String> {
    let found = Chart::ALL
        .into_iter()
        .find(|chart| chart.key().eq_ignore_ascii_case(key.trim()));
    found.ok_or_else(|| format!("`{key}` isn't a thread chart. There are: {}.", chart_keys().join(", ")))
}

fn color(text: &str) -> Result<Color, String> {
    Color::from_hex(text).ok_or_else(|| format!("`{text}` isn't a color: write it as \"#rrggbb\""))
}

/// A thread as it's asked for: a color (`"#c8102e"`), or a spool of a
/// maker's chart, by its number (`{"chart": "madeira", "number": "1838"}`)
/// or as the nearest to a color (`{"chart": "madeira", "near": "#c8102e"}`).
fn thread(value: &Value) -> Result<(Color, Option<Spool>), String> {
    let wrong = "`thread` is a color (\"#rrggbb\"), or a spool of a chart: {\"chart\": \"madeira\", \"number\": \"1838\"} or {\"chart\": \"madeira\", \"near\": \"#rrggbb\"}";
    match value {
        Value::String(text) => Ok((color(text)?, None)),
        Value::Object(spool) => {
            let chart = chart(spool.get("chart").and_then(Value::as_str).ok_or(wrong)?)?;
            if let Some(near) = spool.get("near").and_then(Value::as_str) {
                let (thread, _) = chart.nearest(color(near)?);
                return Ok((thread.color, Some(thread.spool())));
            }
            let number = match spool.get("number") {
                Some(Value::String(number)) => number.trim().to_string(),
                Some(Value::Number(number)) => number.to_string(),
                _ => return Err(wrong.into()),
            };
            let plain = |number: &str| number.trim_start_matches('0').to_string();
            let threads = chart.threads();
            let found = threads
                .iter()
                .find(|t| t.number.is_some_and(|n| n == number || plain(n) == plain(&number)));
            let found = found.ok_or_else(|| format!("{} has no thread numbered {number}.", chart.name()))?;
            Ok((found.color, Some(found.spool())))
        }
        _ => Err(wrong.into()),
    }
}

/// How many sides a polygon may be given, and points a star; and how far
/// out a star's notches may be, as a share of how far out its points
/// are: as the app has them.
const SIDES: (usize, usize) = (3, 20);
const POINTS: (usize, usize) = (3, 30);
const INNER: (f64, f64) = (0.1, 0.9);

/// Sets the sides of a regular polygon, or the points of a star and how
/// far out its notches are, mm, as asked (`sides`, `points`, `inner`):
/// it's made again about its middle, as large, turned the same way and
/// its corners as round. A polygon given a star's (`points`, `inner`)
/// is made a star, its corners its points, and a star given `sides` a
/// polygon. Nothing asked, nothing done.
fn regular_asked(design: &mut Design, id: ObjectId, args: &Args) -> Result<(), String> {
    let (sides, points, inner) = (
        args::number(args, "sides")?,
        args::number(args, "points")?,
        args::number(args, "inner")?,
    );
    if sides.is_none() && points.is_none() && inner.is_none() {
        return Ok(());
    }
    let Some((_, regular)) = design.regulars(&[id]).into_iter().next() else {
        return Err(
            "It isn't a regular polygon or a star (drawn as add_shape draws them, and not stretched or \
                    reshaped since): it has no sides or points to set."
                .into(),
        );
    };
    let whole = |asked: f64, (least, most): (usize, usize), what: &str| match asked.fract() == 0.0
        && (least as f64..=most as f64).contains(&asked)
    {
        true => Ok(asked as usize),
        false => Err(format!("`{what}` is a whole number from {least} to {most}.")),
    };
    // (A polygon's sides, or a star's points and notches: either, which
    // it's made if it isn't.)
    let to = match sides {
        Some(_) if points.is_some() || inner.is_some() => {
            return Err(
                "A polygon has `sides`, a star `points` and `inner`: one or the other, which it's made if it \
                 isn't."
                    .into(),
            );
        }
        Some(asked) => RegularTo {
            sides: Some(whole(asked, SIDES, "sides")?),
            star: Some(false),
            ..RegularTo::default()
        },
        None => {
            let (least, most) = (regular.radius * INNER.0, regular.radius * INNER.1);
            let inner = (inner.map(|asked| match (least..=most).contains(&asked) {
                true => Ok(asked / regular.radius),
                false => Err(format!(
                    "A star's `inner` is how far out its notches are, mm: from {least:.1} to {most:.1}, a tenth to nine \
                     tenths of how far out its points are ({:.1}).",
                    regular.radius
                )),
            }))
            .transpose()?;
            RegularTo {
                points: points.map(|asked| whole(asked, POINTS, "points")).transpose()?,
                inner,
                star: Some(true),
                ..RegularTo::default()
            }
        }
    };
    design.reshape_regular(&[id], to);
    Ok(())
}

/// A kind of stitch and its settings, from what's asked: laid over
/// `now` where it's the same kind (what isn't named stays as it is, and
/// what's named `null` goes back to the cloth's), and a stitch of its
/// own where it's another. `main` is the thread of what it's for: a
/// tartan's ready-made sett is in it.
fn stitch(now: Option<&Stitch>, asked: &Value, main: Color) -> Result<Stitch, String> {
    let wrong = "`stitch` is a kind and its settings: {\"kind\": \"fill\", \"angle\": 45}";
    let asked = asked.as_object().ok_or(wrong)?;
    let kind = match (asked.get("kind"), now) {
        (Some(Value::String(kind)), _) => kind.as_str(),
        (None, Some(now)) => now.kind(),
        _ => return Err(wrong.into()),
    };
    let Some((_, settings)) = SETTINGS.iter().find(|(name, _)| *name == kind) else {
        let kinds: Vec<&str> = SETTINGS
            .iter()
            .map(|(name, _)| *name)
            .filter(|name| *name != "photo")
            .collect();
        return Err(format!(
            "`{kind}` isn't a kind of stitch. There are: {}.",
            kinds.join(", ")
        ));
    };
    let same = now.is_some_and(|now| now.kind() == kind);
    if kind == "photo" && !same {
        return Err("A photo is sewn from a picture: add_photo brings one in.".into());
    }
    let mut whole = match now.filter(|_| same).map(serde_json::to_value) {
        Some(Ok(Value::Object(whole))) => whole,
        _ => Map::new(),
    };
    // A photo has the settings of the way it's sewn, too; sewn another
    // way, it starts from that way's own.
    let mut settings = settings.to_vec();
    if kind == "photo" {
        let style = asked.get("style").or(whole.get("style")).and_then(Value::as_str);
        let Some((style, its)) = PHOTO_STYLES.iter().find(|(name, _)| Some(*name) == style) else {
            return Err(
                "A photo's `style` is \"flash\" (rows, wide where it's dark) or \"reef\" (one wandering line).".into(),
            );
        };
        if whole.get("style").and_then(Value::as_str) != Some(style) {
            for (_, others) in PHOTO_STYLES {
                whole.retain(|key, _| !others.contains(&key.as_str()));
            }
        }
        settings.extend(its.iter());
    }
    if let Some(unknown) = asked
        .keys()
        .find(|key| *key != "kind" && !settings.contains(&key.as_str()))
    {
        let has = if settings.is_empty() {
            "none".to_string()
        } else {
            settings.join(", ")
        };
        return Err(format!(
            "A {kind} stitch has no setting `{unknown}`. Its settings: {has}."
        ));
    }
    whole.insert("kind".into(), json!(kind));
    // A fill's style, by its name: what it sets is set, and the name
    // isn't kept. And its own settings, within what they may be.
    let style = match asked.get("style").filter(|_| kind == "fill") {
        Some(Value::String(name)) => Some(FillStyle::named(name).ok_or_else(|| {
            let names: Vec<&str> = FillStyle::ALL.iter().map(|style| style.name()).collect();
            format!("`{name}` isn't a fill's style. There are: {}.", names.join(", "))
        })?),
        Some(Value::Null) | None => None,
        Some(_) => return Err("A fill's `style` is a name: tatami, natural, fur or thread_painting.".into()),
    };
    if kind == "fill" {
        for (key, most, unit) in [
            ("randomness", 100.0, "percent"),
            ("feather", FillStitch::FEATHER_MOST, "mm"),
        ] {
            match asked.get(key) {
                None | Some(Value::Null) => {}
                Some(value) if value.as_f64().is_some_and(|v| (0.0..=most).contains(&v)) => {}
                Some(_) => return Err(format!("A fill's `{key}` is from 0 to {most}, {unit}.")),
            }
        }
    }
    // One of the engine's patterns, by its name: sewn in a running
    // stitch (a motif's `named`) it comes with its figure, how far apart
    // its copies are and how they're laid out; worked into a fill (its
    // `texture`), as it's first set.
    // (A motif named as it is already, or given with its figure, is one
    // of the design's own patterns: left as it is.)
    let named_now = whole.get("named").and_then(Value::as_str).map(str::to_string);
    let own = |key: &str, name: &str| {
        key == "named" && (asked.get("figure").is_some_and(Value::is_string) || named_now.as_deref() == Some(name))
    };
    let library = |key: &str| match asked.get(key) {
        Some(Value::String(name)) if patterns::named(name).is_none() && own(key, name) => Ok(None),
        Some(Value::String(name)) => patterns::named(name).map(Some).ok_or_else(|| {
            let names: Vec<&str> = patterns::PATTERNS.iter().map(|pattern| pattern.name).collect();
            format!("`{name}` isn't a pattern. There are: {}.", names.join(", "))
        }),
        _ => Ok(None),
    };
    let named = library("named").and_then(|pattern| match pattern {
        Some(pattern) if kind == "motif" => match pattern.motif() {
            Some(set) => Ok(Some(set)),
            None => Err(format!(
                "`{0}` is a pattern of sashiko: {{\"kind\": \"sashiko\", \"pattern\": \"{0}\"}} sews it.",
                pattern.name
            )),
        },
        _ => Ok(None),
    })?;
    if let Some(set) = &named {
        whole.retain(|key, _| key == "kind" || key == "angle" || key == "length" || key == "bean");
        if let Ok(Value::Object(its)) = serde_json::to_value(set) {
            whole.extend(its);
        }
    } else if kind == "motif" && (asked.contains_key("figure") || asked.contains_key("motif")) {
        // (A figure of the agent's own is no longer the pattern's.)
        whole.remove("named");
    }
    let worked = library("texture")?;
    // A tartan's ready-made sett, by its name: its stripes, in `main`
    // where they're of the shape's own thread, and the way they're laid,
    // unless `one_way` says otherwise. Nothing of the name is kept.
    let sett = match asked.get("sett").filter(|_| kind == "tartan") {
        Some(Value::String(name)) => Some(Sett::named(name).ok_or_else(|| {
            let names: Vec<&str> = Sett::ALL.iter().map(|sett| sett.name()).collect();
            format!(
                "`{name}` isn't a ready-made sett. There are: {}; or the stripes: [{{\"color\": \"#rrggbb\", \"width\": 4}}, …].",
                names.join(", ")
            )
        })?),
        _ => None,
    };
    for (key, value) in asked {
        if value.is_null() {
            whole.remove(key);
        } else if (key == "named" && named.is_some())
            || (key == "style" && kind == "fill")
            || (key == "sett" && sett.is_some())
        {
            // (Set by what it names, and not itself kept.)
        } else if let ("texture", Some(pattern)) = (key.as_str(), worked) {
            let texture = serde_json::to_value(pattern.texture()).map_err(|e| format!("`texture`: {e}"))?;
            whole.insert(key.clone(), texture);
        } else {
            whole.insert(key.clone(), value.clone());
        }
    }
    if let Some(style) = style
        && let Ok(Stitch::Fill(mut fill)) = serde_json::from_value(Value::Object(whole.clone()))
    {
        fill.set_style(style);
        if let Ok(Value::Object(mut set)) = serde_json::to_value(Stitch::Fill(fill)) {
            // (What's said beside the style is over what the style sets.)
            for key in ["stagger", "randomness", "feather", "edges"] {
                match asked.get(key) {
                    Some(Value::Null) | None => {}
                    Some(value) => {
                        set.insert(key.into(), value.clone());
                    }
                }
            }
            whole = set;
        }
    }
    if let Some(sett) = sett {
        let stripes = serde_json::to_value(sett.stripes(main)).map_err(|e| format!("`sett`: {e}"))?;
        whole.insert("sett".into(), stripes);
        if asked.get("one_way").is_none_or(Value::is_null) {
            whole.insert("one_way".into(), json!(sett.one_way()));
        }
    }
    if kind == "satin" && !whole.contains_key("width") {
        whole.insert("width".into(), json!(SATIN_WIDTH));
    }
    // A figure that's drawn is as large as it's drawn: `size` makes it
    // so, its copies as far apart with it.
    let size = (kind == "motif" && whole.get("figure").is_some_and(|figure| !figure.is_null()))
        .then(|| asked.get("size").and_then(Value::as_f64))
        .flatten();
    if size.is_some() {
        whole.remove("size");
    }
    let mut stitch: Stitch = serde_json::from_value(Value::Object(whole)).map_err(|e| format!("`stitch`: {e}"))?;
    if let (Stitch::Motif(set), Some(size)) = (&mut stitch, size) {
        set.resize(size);
    }
    Ok(stitch)
}

/// The outline a shape is asked for as: one of the `downloaded` ones
/// too, by its id, where it's an outline.
fn outline(shape: &Value, downloaded: &[CatalogShape]) -> Result<Path, String> {
    let wrong =
        "`shape` is a kind and its measures: {\"kind\": \"rect\", \"center\": [0, 0], \"width\": 40, \"height\": 20}";
    let shape = shape.as_object().ok_or(wrong)?;
    let center = args::point(shape, "center")?.unwrap_or(Point::ZERO);
    let path = match args::need_string(shape, "kind")? {
        "path" => Path::from_svg(args::need_string(shape, "d")?).map_err(|e| format!("`d`: {e}"))?,
        "rect" => Path::rect(Rect::centered(
            center,
            positive(shape, "width")?,
            positive(shape, "height")?,
        )),
        "ellipse" => Path::ellipse(
            center,
            positive(shape, "width")? / 2.0,
            positive(shape, "height")? / 2.0,
        ),
        "circle" => Path::circle(center, positive(shape, "radius")?),
        "polygon" => {
            let wrong = "`points` is the corners, two or more: [[0, 0], [10, 0], [5, 8]]";
            let points = shape
                .get("points")
                .and_then(Value::as_array)
                .filter(|p| p.len() >= 2)
                .ok_or(wrong)?;
            let points: Vec<Point> = points
                .iter()
                .map(|p| args::point_of(p, "points"))
                .collect::<Result<_, _>>()?;
            let open = shape.get("closed").and_then(Value::as_bool) == Some(false);
            Path::polyline(&points, !open)
        }
        "regular_polygon" => Path::regular_polygon(center, positive(shape, "radius")?, count(shape, "sides")?),
        "star" => Path::star(
            center,
            positive(shape, "outer")?,
            positive(shape, "inner")?,
            count(shape, "points")?,
        ),
        "line" => {
            let end = |key: &str| args::point(shape, key)?.ok_or_else(|| format!("`{key}` is needed: [x, y]"));
            Path::line(end("from")?, end("to")?)
        }
        "ready" => {
            let id = args::need_string(shape, "id")?;
            let outline = (shapes::find(id).map(|ready| ready.outline))
                .or_else(|| {
                    (downloaded.iter())
                        .find(|downloaded| downloaded.id == id)
                        .map(CatalogShape::outline)
                })
                .filter(|outline| !outline.is_empty())
                .ok_or_else(|| format!("There's no ready shape called `{id}`. list_shapes says which there are."))?;
            shapes::path(&outline, positive(shape, "size")?, center)
        }
        other => {
            return Err(format!(
                "`{other}` isn't a kind of shape. There are: path, rect, ellipse, circle, polygon, regular_polygon, star, line, ready."
            ));
        }
    };
    if path.is_empty() {
        return Err("That shape has nothing in it.".into());
    }
    Ok(path)
}

/// Lays `asked` over `kept`, a level at a time: what isn't named stays.
fn merge(kept: &mut Value, asked: &Value) {
    match (kept, asked) {
        (Value::Object(kept), Value::Object(asked)) => {
            for (key, value) in asked {
                merge(kept.entry(key.clone()).or_insert(Value::Null), value);
            }
        }
        (kept, asked) => *kept = asked.clone(),
    }
}

// --- the tools ----------------------------------------------------------------

impl Session {
    pub fn new() -> Session {
        Session {
            open: Vec::new(),
            library: None,
            host: None,
            role: None,
        }
    }

    /// A server for a host's designs, with the host's fonts to set
    /// words in: `lines` are the families of them drawn in single lines.
    pub fn hosted(host: Box<dyn Host>, fonts: Fonts, lines: &[String]) -> Session {
        Session {
            open: Vec::new(),
            library: Some(Library::of(fonts, lines)),
            host: Some(host),
            role: None,
        }
    }

    /// Says who the messages after this are from: one of the host's own
    /// two agents, or (None) an agent from outside. Its tools are that
    /// one's, listed and called.
    pub fn acts_as(&mut self, role: Option<Role>) {
        self.role = role;
    }

    /// Who's calling, as last said.
    pub fn role(&self) -> Option<Role> {
        self.role
    }

    pub(crate) fn ask_teach_or_do(&mut self, args: &Args) -> Said {
        let task = args::need_string(args, "task")?.trim();
        if task.is_empty() {
            return Err("`task` is empty: say what was asked, in a few words.".into());
        }
        self.host()?.offer(task)
    }

    /// Whether the designs are a host's, and not files.
    pub fn is_hosted(&self) -> bool {
        self.host.is_some()
    }

    /// What the host's designs hold. None: the designs are files.
    pub fn holds(&self) -> Option<Holds> {
        self.host.as_deref().map(Host::holds)
    }

    /// How the lesson that has the host's window stands, while one has.
    pub(crate) fn lesson(&self) -> Option<String> {
        self.host.as_deref().and_then(Host::lesson)
    }

    pub(crate) fn teach(&mut self, args: &Args) -> Said {
        self.host()?.teach(args)
    }

    pub(crate) fn gui_guide(&mut self, args: &Args) -> Said {
        self.host()?.guide(args)
    }

    pub(crate) fn reference_shapes(&mut self, args: &Args) -> Said {
        self.host()?.drawing(args)
    }

    fn host(&self) -> Result<&dyn Host, String> {
        self.host
            .as_deref()
            .ok_or_else(|| "There are no designs kept here.".to_string())
    }

    fn library(&mut self) -> &mut Library {
        self.library.get_or_insert_with(Library::new)
    }

    /// Starts on a design just written to its file.
    fn keep(&mut self, file: PathBuf, design: Design) -> Result<(), String> {
        self.open.retain(|open| open.file != file);
        let mut open = Open {
            file,
            design,
            stamp: (None, 0),
            plan: None,
            undo: Vec::new(),
            redo: Vec::new(),
        };
        open.save(None)?;
        self.hold(open);
        Ok(())
    }

    /// Has a design in hand: the latest worked on.
    fn hold(&mut self, open: Open) -> &mut Open {
        self.open.push(open);
        if self.open.len() > KEPT {
            self.open.remove(0);
        }
        self.open.last_mut().expect("just put there")
    }

    /// Which of the host's designs a call is about: what it goes by.
    /// The call says that, or the design's name.
    fn held(&self, args: &Args) -> Result<String, String> {
        let host = self.host.as_deref().ok_or("There are no designs kept here.")?;
        let said = args::need_string(args, "design")?.trim();
        let designs = host.designs();
        if let Some(design) = designs.iter().find(|design| design.id == said) {
            return Ok(design.id.clone());
        }
        let named: Vec<&Listed> = designs.iter().filter(|design| design.name == said).collect();
        match named.as_slice() {
            [one] => Ok(one.id.clone()),
            [] => Err(format!(
                "There's no design \"{said}\". list_designs says which there are; new_design starts one."
            )),
            several => Err(format!(
                "There are {} designs called \"{said}\". Say which by its id: list_designs gives them.",
                several.len()
            )),
        }
    }

    /// The host's design a call is about, read again where it has
    /// changed since.
    fn at_hosts(&mut self, args: &Args) -> Result<&mut Open, String> {
        let id = self.held(args)?;
        let host = self.host.as_deref().ok_or("There are no designs kept here.")?;
        let gone = format!("The design {id} isn't there any more. list_designs says which there are.");
        let now: Stamp = (None, host.revision(&id).ok_or(gone)?);
        let file = PathBuf::from(&id);
        let kept = self.open.iter().position(|open| open.file == file);
        let kept = kept.map(|at| self.open.remove(at)).filter(|open| open.stamp == now);
        let open = match kept {
            Some(open) => open,
            None => {
                let (design, revision) = host.read(&id)?;
                Open {
                    file,
                    design,
                    stamp: (None, revision),
                    plan: None,
                    undo: Vec::new(),
                    redo: Vec::new(),
                }
            }
        };
        Ok(self.hold(open))
    }

    /// The design a call is about: the one kept in the file it names,
    /// read again where the file has changed since.
    fn at(&mut self, args: &Args) -> Result<&mut Open, String> {
        if self.host.is_some() {
            return self.at_hosts(args);
        }
        let file = place(args::need_string(args, "design")?)?;
        let unread = |e: std::io::Error| {
            format!(
                "{} couldn't be read: {e}. new_design starts a design; import_design makes one of a drawing or of a machine's file.",
                file.display()
            )
        };
        let now = stamp(&file).map_err(unread)?;
        let kept = self.open.iter().position(|open| open.file == file);
        let kept = kept.map(|at| self.open.remove(at)).filter(|open| open.stamp == now);
        let open = match kept {
            Some(open) => open,
            None => {
                let bytes = std::fs::read(&file).map_err(unread)?;
                let read = (extension(&file) == "svg").then(|| io::import_svg(&bytes, &SvgOptions::default()));
                let design = match read {
                    Some(Ok(drawing)) => drawing.design,
                    Some(Err(io::SvgError::TooNew(version))) => return Err(io::SvgError::TooNew(version).to_string()),
                    _ => None,
                };
                let design = design.ok_or_else(|| {
                    format!(
                        "{} isn't a Broidy design. import_design makes a design of a drawing or of a machine's file.",
                        file.display()
                    )
                })?;
                Open {
                    file,
                    design,
                    stamp: now,
                    plan: None,
                    undo: Vec::new(),
                    redo: Vec::new(),
                }
            }
        };
        Ok(self.hold(open))
    }

    /// The objects a call is about: those it names under `key`, those
    /// of the group it names and, where `layers` says a layer can be
    /// named too, those of that layer. Each once, in that order. (A
    /// group or a layer with nothing in it is refused, so that naming
    /// one is never taken for naming nothing: the whole design.)
    fn chosen(&mut self, args: &Args, key: &str, layers: bool) -> Result<Vec<ObjectId>, String> {
        let mut chosen = args::ids(args, key)?;
        let design = &self.at(args)?.design;
        if let Some(missing) = chosen.iter().find(|id| design.object(**id).is_none()) {
            return Err(format!("There's no object {}.", missing.0));
        }
        let one = |key: &str, what: &str| match args.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(id) => id.as_u64().map(Some).ok_or_else(|| format!("`{key}` is a {what}'s id")),
        };
        if let Some(group) = one("group", "group")?.map(GroupId) {
            if design.group_info(group).is_none() {
                return Err(format!("There's no group {}.", group.0));
            }
            let held = design.group_objects(group);
            if held.is_empty() {
                return Err(format!("There's nothing in group {}.", group.0));
            }
            chosen.extend(held);
        }
        // (Where a layer can't be named, `layer` is the call's own: the
        // one the objects go to.)
        if let Some(layer) = if layers {
            one("layer", "layer")?.map(LayerId)
        } else {
            None
        } {
            if design.layer(layer).is_none() {
                return Err(format!("There's no layer {}.", layer.0));
            }
            let held = design.layer_objects(Some(layer));
            if held.is_empty() {
                return Err(format!("There's nothing in layer {}.", layer.0));
            }
            chosen.extend(held);
        }
        let mut once = Vec::with_capacity(chosen.len());
        for id in chosen {
            if !once.contains(&id) {
                once.push(id);
            }
        }
        Ok(once)
    }

    /// Changes a design, and writes it to its file. What can't be done,
    /// or can't be written, leaves it as it was.
    fn change<T>(&mut self, args: &Args, edit: impl FnOnce(&mut Design) -> Result<T, String>) -> Result<T, String> {
        self.change_hosted(args, |design, _| edit(design))
    }

    /// As [`Session::change`], `edit` given the host as well, where
    /// there's one: to ask it what a new object is called.
    fn change_hosted<T>(
        &mut self,
        args: &Args,
        edit: impl FnOnce(&mut Design, Option<&dyn Host>) -> Result<T, String>,
    ) -> Result<T, String> {
        self.at(args)?;
        let host = self.host.as_deref();
        let open = self.open.last_mut().expect("just put there");
        let before = open.design.clone();
        let done = edit(&mut open.design, host).and_then(|done| {
            // (The copies of what was changed are made of it again.)
            open.design.follow(&before);
            // (A photo taken out, or sewn some other way: its picture goes.)
            open.design.drop_unused_images();
            if open.design != before {
                open.save(host)?;
            }
            Ok(done)
        });
        match done {
            Ok(done) => {
                if open.design != before {
                    open.plan = None;
                    open.redo.clear();
                    open.undo.push(before);
                    if open.undo.len() > UNDO {
                        open.undo.remove(0);
                    }
                }
                Ok(done)
            }
            Err(why) => {
                open.design = before;
                Err(why)
            }
        }
    }

    /// A design in brief: what it is, and each object in a line.
    fn design(&mut self, args: &Args) -> Result<Value, String> {
        // (What a host's designs have no place for isn't said to be there.)
        let whole = self.holds().is_none_or(|holds| holds.whole);
        let open = self.at(args)?;
        let stitches = open.plan().object_stitches();
        let total = open.plan().stitch_count();
        let design = &open.design;
        let listed: Vec<Value> = design
            .objects
            .iter()
            .take(LISTED)
            .map(|object| row(object, Some(stitches.get(&object.id).copied().unwrap_or(0))))
            .collect();
        let mut said = json!({
            "design": open.file.display().to_string(),
            "name": design.name,
            "hoop": {"width": mm(design.hoop.width), "height": mm(design.hoop.height)},
            "fabric": design.fabric,
            "stitches": total,
            "threads": design.threads().iter().map(|thread| thread.to_hex()).collect::<Vec<_>>(),
            "objects": listed,
        });
        if design.objects.len() > LISTED {
            said["more_objects"] = json!(design.objects.len() - LISTED);
        }
        for (key, text) in [("author", &design.author), ("notes", &design.notes)] {
            if !text.is_empty() {
                said[key] = json!(text);
            }
        }
        if let Some(machine) = &design.machine {
            said["machine"] = json!(machine);
        }
        if whole && !design.references.is_empty() {
            said["references"] = json!(more::references(design));
        }
        let (layers, groups) = arrangement(design);
        if !design.layers.is_empty() {
            said["layers"] = layers;
        }
        if !design.groups.is_empty() {
            said["groups"] = groups;
        }
        Ok(said)
    }

    /// The objects that go by `ids`, each in a line.
    fn rows(&mut self, args: &Args, ids: &[ObjectId]) -> Result<Value, String> {
        let design = &self.at(args)?.design;
        let rows: Vec<Value> = ids
            .iter()
            .filter_map(|id| design.object(*id))
            .map(|object| row(object, None))
            .collect();
        Ok(json!({"objects": rows}))
    }

    /// Where a new design is to be kept: an SVG, and not over a file
    /// that's there unless that's asked for.
    fn new_file(args: &Args) -> Result<PathBuf, String> {
        let file = place(args::need_string(args, "design")?)?;
        if extension(&file) != "svg" {
            return Err("A design is kept as an SVG: give a path that ends in .svg".into());
        }
        free(&file, args::flag(args, "replace")?)?;
        Ok(file)
    }

    pub fn new_design(&mut self, args: &Args) -> Said {
        let file = Session::new_file(args)?;
        let mut design = Design::new(args::string(args, "name")?.map_or_else(|| stem(&file), str::to_string));
        if let Some(asked) = args.get("hoop") {
            design.hoop = hoop(asked)?;
        }
        if let Some(asked) = args::string(args, "fabric")? {
            design.fabric = fabric(asked)?;
        }
        self.keep(file, design)?;
        Ok(said(self.design(args)?))
    }

    /// The host's designs, for an agent to say which.
    pub fn list_designs(&mut self, _: &Args) -> Said {
        let host = self.host.as_deref().ok_or("There are no designs kept here.")?;
        let designs: Vec<Value> = host
            .designs()
            .iter()
            .map(|design| {
                let mut row = json!({
                    "design": design.id,
                    "name": design.name,
                    "objects": design.objects,
                    "hoop": {"width": mm(design.hoop.0), "height": mm(design.hoop.1)},
                });
                if design.in_front {
                    row["in_front"] = json!(true);
                }
                row
            })
            .collect();
        Ok(said(json!({"designs": designs})))
    }

    /// Starts a design of the host's.
    pub fn start_design(&mut self, args: &Args) -> Said {
        let name = args::need_string(args, "name")?.trim();
        if name.is_empty() {
            return Err("`name` is what the design is called: it's empty.".into());
        }
        let mut design = Design::new(name);
        if let Some(asked) = args.get("hoop") {
            design.hoop = hoop(asked)?;
        }
        if let Some(asked) = args::string(args, "fabric")? {
            design.fabric = fabric(asked)?;
        }
        let host = self.host.as_deref().ok_or("There are no designs kept here.")?;
        let id = host.create(&design)?;
        let mut about = Args::new();
        about.insert("design".into(), json!(id));
        Ok(said(self.design(&about)?))
    }

    pub fn import_design(&mut self, args: &Args) -> Said {
        let from = place(args::need_string(args, "from")?)?;
        let file = Session::new_file(args)?;
        if file == from {
            return Err("`design` is where the new design is kept: another file than the one it's made from.".into());
        }
        let bytes = std::fs::read(&from).map_err(|e| format!("{} couldn't be read: {e}", from.display()))?;
        let (design, notes) = if extension(&from) == "svg" {
            // A drawing's words are set in the fonts there are here.
            let options = SvgOptions {
                fonts: self.library().with_computers().clone(),
                ..SvgOptions::default()
            };
            io::design_from_svg(&bytes, &stem(&file), &options).map_err(|e| format!("{}: {e}", from.display()))?
        } else {
            // An EXP names no threads: they're in the .inf of its name
            // beside it, read where the app reads it; without one, or
            // one that can't be read, it's in stand-ins, as in the app.
            let threads = (io::thread_lists_beside(&from).iter()).find_map(|list| std::fs::read(list).ok());
            let beside = io::Beside {
                threads: threads.as_deref(),
                ..io::Beside::default()
            };
            let opened = io::open_machine_file_with(&bytes, &extension(&from), beside).map_err(|e| {
                format!(
                    "{} couldn't be read: {e}. A design is made of an SVG drawing, or of a machine's file: {}.",
                    from.display(),
                    io::machine_file_extensions().join(", ")
                )
            })?;
            let mut design = opened.design;
            design.name = stem(&file);
            // One that ends before it should is made of the stitches it
            // has, as the app opens it, and that's said.
            let notes = (opened.cut_short).then(|| "The file ends early: stitches may be missing.".to_string());
            (design, notes.into_iter().collect())
        };
        self.keep(file, design)?;
        let mut design = self.design(args)?;
        if !notes.is_empty() {
            design["left_out"] = json!(notes);
        }
        Ok(said(design))
    }

    pub fn get_design(&mut self, args: &Args) -> Said {
        let mut design = self.design(args)?;
        // (The host's own agents are told with each message.)
        if self.role.is_none() && self.host.as_deref().is_some_and(Host::teaching) {
            design["teaching_mode"] = json!(TEACHING_MODE);
        }
        Ok(said(design))
    }

    pub fn set_design(&mut self, args: &Args) -> Said {
        self.change(args, |design| {
            for (key, text) in [("name", &mut design.name), ("author", &mut design.author), ("notes", &mut design.notes)] {
                if let Some(asked) = args::string(args, key)? {
                    *text = asked.to_string();
                }
            }
            match args.get("machine") {
                None => {}
                Some(Value::Null) => design.set_machine(None),
                Some(Value::String(id)) => design.set_machine(Some(machine(id)?)),
                Some(_) => return Err("`machine` is a machine's id (list_machines), or null for any".into()),
            }
            if let Some(asked) = args.get("hoop") {
                design.hoop = hoop(asked)?;
            }
            if let Some(asked) = args::string(args, "fabric")? {
                design.fabric = fabric(asked)?;
            }
            match args.get("cloth_color") {
                None => {}
                Some(Value::Null) => design.view.cloth = None,
                Some(Value::String(asked)) => design.view.cloth = Some(color(asked)?),
                Some(_) => return Err("`cloth_color` is a color: \"#rrggbb\"".into()),
            }
            if let Some(asked) = args.get("settings") {
                let mut kept = serde_json::to_value(design.settings).map_err(|e| e.to_string())?;
                let known = |kept: &Value, asked: &Value| -> Option<String> {
                    let (kept, asked) = (kept.as_object()?, asked.as_object()?);
                    asked.keys().find(|key| !kept.contains_key(*key)).cloned()
                };
                let unknown = known(&kept, asked).or_else(|| known(&kept["lock"], asked.get("lock")?));
                if let Some(unknown) = unknown {
                    return Err(format!(
                        "There's no setting `{unknown}`. A design's settings: min_stitch, lock (style, length, stitches), remove_overlaps, overlap, connect, blend, narrow_satin."
                    ));
                }
                if !asked.is_object() {
                    return Err("`settings` is the settings to change: {\"min_stitch\": 0.3}".into());
                }
                merge(&mut kept, asked);
                design.settings = serde_json::from_value(kept).map_err(|e| format!("`settings`: {e}"))?;
            }
            Ok(())
        })?;
        Ok(said(self.design(args)?))
    }

    /// The shapes downloaded in the host, where there's one.
    fn downloaded(&self) -> Vec<CatalogShape> {
        self.host.as_deref().map(Host::shapes).unwrap_or_default()
    }

    pub fn add_shape(&mut self, args: &Args) -> Said {
        let asked = args.get("shape").ok_or("`shape` is needed: what to draw")?;
        let downloaded = self.downloaded();
        // One downloaded that isn't an outline: an emblem, or a drawing
        // of lines.
        let whole = (asked.get("kind").and_then(Value::as_str) == Some("ready"))
            .then(|| asked.get("id").and_then(Value::as_str))
            .flatten()
            .filter(|id| shapes::find(id).is_none())
            .and_then(|id| downloaded.iter().find(|shape| shape.id == id))
            .filter(|shape| shape.emblem.is_some() || shape.drawn_lines().is_some());
        if let Some(shape) = whole {
            return self.add_downloaded(args, asked, shape);
        }
        let path = outline(asked, &downloaded)?;
        let asked_stitch = args.get("stitch").ok_or("`stitch` is needed: how it's sewn")?;
        let (color, spool) = thread(args.get("thread").ok_or("`thread` is needed: its color")?)?;
        let stitch = stitch(None, asked_stitch, color)?;
        let mut object = Object::new(path, stitch, color);
        object.spool = spool;
        if let Some(name) = args::string(args, "name")? {
            object.name = name.to_string();
        }
        let id = self.change(args, |design| Ok(design.add(object)))?;
        Ok(said(self.rows(args, &[id])?))
    }

    /// Adds a shape downloaded in the host that's more than an outline,
    /// as the app adds it: a drawing of lines as its lines, sewn where
    /// they're drawn (unless `stitch` says another way), at the size
    /// drawn or as much of the hoop as has room for it; an emblem as
    /// its circles and its ring in satin, and its words on their arcs
    /// (`text`, or YOUR TEXT, in `font` or the usual one, bold), seven
    /// tenths of the hoop across, a group by its name.
    fn add_downloaded(&mut self, args: &Args, asked: &Value, shape: &CatalogShape) -> Said {
        let measures = asked.as_object().ok_or("`shape` is a kind and its measures")?;
        let center = args::point(measures, "center")?.unwrap_or(Point::ZERO);
        let size = match measures.get("size") {
            None | Some(Value::Null) => None,
            Some(_) => Some(positive(measures, "size")?),
        };
        let (color, spool) = thread(args.get("thread").ok_or("`thread` is needed: its color")?)?;
        let name = args::string(args, "name")?.map(str::to_string);
        if let Some(lines) = shape.drawn_lines().cloned() {
            let stitch = match args.get("stitch") {
                Some(asked) => stitch(None, asked, color)?,
                None => Stitch::Manual,
            };
            let id = self.change(args, |design| {
                let size = size.unwrap_or_else(|| lines.size_within(design.hoop.width, design.hoop.height));
                let mut object = lines.object(size, center, color);
                object.stitch = stitch;
                object.spool = spool;
                if let Some(name) = name {
                    object.name = name;
                }
                Ok(design.add(object))
            })?;
            return Ok(said(self.rows(args, &[id])?));
        }
        let emblem = shape.emblem.clone().ok_or("That shape has nothing in it.")?;
        let words = args::string(measures, "text")?.unwrap_or("YOUR TEXT").to_string();
        let library = self.library();
        let family = match args::string(measures, "font")? {
            Some(font) => library.family(font)?,
            // (With no fonts at all, the emblem is without its words.)
            None => (library.family(USUAL_FONT).ok())
                .or_else(|| library.fonts.families().into_iter().next())
                .unwrap_or_default(),
        };
        let fonts = library.fonts.clone();
        let mut set = Lettering::new("", family, 10.0);
        set.bold = true;
        let title = name.unwrap_or_else(|| shape.title_in(shapes::catalog::FIRST_LANGUAGE).to_string());
        let ids = self.change(args, |design| {
            let size = size.unwrap_or_else(|| (0.7 * design.hoop.width.min(design.hoop.height)).round());
            let ids: Vec<ObjectId> = (emblem.objects(size, center, color, &words, &set, &fonts).into_iter())
                .map(|mut object| {
                    object.spool = spool.clone();
                    design.add(object)
                })
                .collect();
            if ids.len() > 1 {
                design.group(&ids, title);
            }
            Ok(ids)
        })?;
        Ok(said(self.rows(args, &ids)?))
    }

    pub fn add_text(&mut self, args: &Args) -> Said {
        let words = args::need_string(args, "text")?;
        if words.trim().is_empty() {
            return Err("`text` has no words in it.".into());
        }
        let size = positive(args, "size")?;
        let (color, spool) = thread(args.get("thread").ok_or("`thread` is needed: its color")?)?;
        let family = self
            .library()
            .family(args::string(args, "font")?.unwrap_or(USUAL_FONT))?;
        let fonts = self.library().fonts.clone();
        let mut lettering = serde_json::to_value(Lettering::new(words, family, size)).map_err(|e| e.to_string())?;
        for key in LETTERING {
            if let (Some(asked), false) = (args.get(key), matches!(key, "text" | "font" | "size")) {
                lettering[key] = asked.clone();
            }
        }
        let mut lettering: Lettering =
            serde_json::from_value(lettering).map_err(|e| format!("The text's settings: {e}"))?;
        let at = args::point(args, "at")?.unwrap_or(Point::ZERO);
        let turned = args::number(args, "angle")?.unwrap_or(0.0).to_radians();
        lettering.placement = Transform::rotate(turned).then(Transform::translate(at));
        let mut object = text::object(lettering, &fonts, color).map_err(|e| e.to_string())?;
        object.spool = spool;
        if let Some(asked) = args.get("stitch") {
            object.stitch = stitch(Some(&object.stitch), asked, object.thread)?;
            text::keep_joins(&mut object, &fonts).map_err(|e| e.to_string())?;
        }
        if let Some(name) = args::string(args, "name")? {
            object.name = name.to_string();
        }
        let id = self.change(args, |design| Ok(design.add(object)))?;
        Ok(said(self.rows(args, &[id])?))
    }

    pub fn list_fonts(&mut self, args: &Args) -> Said {
        let computers = args::flag(args, "computer")?;
        let library = self.library();
        let mut fonts = json!({
            "broidy": library.own,
            "single_line": library.lines,
            "note": "Single-line fonts are drawn in strokes and sewn along them: for small lettering. The others are sewn as fills or satin.",
        });
        if computers {
            let own = library.own.clone();
            let all = library.with_computers().families();
            fonts["computer"] = json!(
                all.into_iter()
                    .filter(|family| !own.contains(family))
                    .collect::<Vec<_>>()
            );
        }
        Ok(said(fonts))
    }

    pub fn get_object(&mut self, args: &Args) -> Said {
        let id = args::id(args, "id")?;
        let whole = args::flag(args, "outline")?;
        let open = self.at(args)?;
        let counted = open.plan().object_stitches();
        let stitches = counted.get(&id).copied().unwrap_or(0);
        let Some(object) = open.design.object(id) else {
            // A smart object, by its group: said whole. (Ids are never
            // both an object's and a group's.)
            if let Some(said_of) = smart::smart_said(&open.design, GroupId(id.0), Some(&counted)) {
                return Ok(said(said_of));
            }
            return Err(
                smart::not_an_object(&open.design, id).unwrap_or_else(|| format!("There's no object {}.", id.0))
            );
        };
        // Its parts, where it's sewn in more than one: a place on each,
        // in the order they're sewn.
        let parts: Vec<Value> = (plan::planned(&open.design).1.iter())
            .filter(|part| part.object == id)
            .map(|part| json!([args::mm(part.at.x), args::mm(part.at.y)]))
            .collect();
        let mut kept = serde_json::to_value(object).map_err(|e| e.to_string())?;
        let length = kept["path"].as_str().map_or(0, str::len);
        if length > OUTLINE_SAID && !whole {
            kept["path"] = json!(format!(
                "(left out: {length} characters. Ask with `outline: true` to have it.)"
            ));
        }
        // Stitches set by hand are many: how many is enough to know.
        if let Some(runs) = kept
            .get("stitches")
            .and_then(|s| s.get("runs"))
            .and_then(Value::as_array)
        {
            kept["stitches"] = json!(format!("(set by hand: {} runs)", runs.len()));
        }
        kept["bounds"] = bounds(object.bounds());
        kept["closed"] = json!(object.path.is_closed());
        // A regular polygon or a star: what it is, to be set again.
        if let Some((_, regular)) = open.design.regulars(&[id]).into_iter().next() {
            kept["regular"] = match regular.inner {
                None => json!({"sides": regular.count, "radius": mm(regular.radius)}),
                Some(inner) => json!({"points": regular.count, "outer": mm(regular.radius), "inner": mm(inner)}),
            };
        }
        kept["stitch_count"] = json!(stitches);
        if !parts.is_empty() {
            kept["parts"] = json!(parts);
        }
        // A part of a smart object: what it's a part of, and what that's
        // set as.
        smart::part_said(&open.design, id, &mut kept);
        Ok(said(kept))
    }

    pub fn update_object(&mut self, args: &Args) -> Said {
        let id = args::id(args, "id")?;
        // Its words may be set in another font: the fonts are found first.
        let mut family = None;
        if let Some(asked) = args.get("text").and_then(|text| text.get("font")) {
            let asked = asked.as_str().ok_or("A text's `font` is its family's name")?;
            family = Some(self.library().family(asked)?);
        }
        // (Joins set on lettering are kept with its letters, by its font.)
        let joined = args.get("stitch").is_some_and(|asked| asked.get("joins").is_some());
        let fonts = (args.get("text").is_some() || joined).then(|| self.library().fonts.clone());
        self.change(args, |design| {
            regular_asked(design, id, args)?;
            let object = design
                .object_mut(id)
                .ok_or_else(|| format!("There's no object {}.", id.0))?;
            if let Some(name) = args::string(args, "name")? {
                object.name = name.to_string();
            }
            if let Some(asked) = args.get("thread") {
                (object.thread, object.spool) = thread(asked)?;
            }
            if let Some(asked) = args.get("stitch") {
                object.stitch = stitch(Some(&object.stitch), asked, object.thread)?;
                if let (true, Some(fonts)) = (joined, &fonts) {
                    text::keep_joins(object, fonts).map_err(|e| e.to_string())?;
                }
            }
            if let Some(d) = args::string(args, "path")? {
                if object.lettering.is_some() {
                    return Err("It's lettering: its outline comes from its words. Change those with `text`.".into());
                }
                let path = Path::from_svg(d).map_err(|e| format!("`path`: {e}"))?;
                if path.is_empty() {
                    return Err("`path` has nothing in it.".into());
                }
                object.path = path;
            }
            // Where sewing starts and ends: at the place on the outline
            // nearest what's asked; or, null, where the plan sees fit.
            for key in ["start", "end"] {
                if !args.contains_key(key) {
                    continue;
                }
                let on = match args::point(args, key)? {
                    Some(asked) => Some(
                        (object.on_outline(asked))
                            .ok_or_else(|| format!("It has no outline to put its `{key}` on."))?,
                    ),
                    None => None,
                };
                match key {
                    "start" => object.start = on,
                    _ => object.end = on,
                }
            }
            // The order its parts are sewn in: each place names the part
            // nearest it; or, null, as the plan sees fit.
            if args.contains_key("order") {
                let wrong = "`order` is a list of places, one on each part in the order they're sewn: [[x, y], [x, y]]";
                object.order = match args.get("order") {
                    None | Some(Value::Null) => Vec::new(),
                    Some(Value::Array(places)) => (places.iter())
                        .map(|place| args::point_of(place, "order").map_err(|_| wrong.to_string()))
                        .collect::<Result<_, _>>()?,
                    Some(_) => return Err(wrong.into()),
                };
            }
            for (key, set) in [
                ("hidden", &mut object.hidden),
                ("locked", &mut object.locked),
                ("trim_before", &mut object.trim_before),
                ("trim_after", &mut object.trim_after),
                ("stop_after", &mut object.stop_after),
                ("keep", &mut object.keep),
            ] {
                if args.contains_key(key) {
                    *set = args::flag(args, key)?;
                }
            }
            if let (Some(asked), Some(fonts)) = (args.get("text"), &fonts) {
                let wrong = "`text` is what of the lettering to change: {\"text\": \"New words\", \"size\": 12}";
                let asked = asked.as_object().ok_or(wrong)?;
                let Some(lettering) = &object.lettering else {
                    return Err("It isn't lettering: it has no words to change.".into());
                };
                if let Some(unknown) = asked.keys().find(|key| !LETTERING.contains(&key.as_str())) {
                    return Err(format!(
                        "Lettering has no setting `{unknown}`. Its settings: {}.",
                        LETTERING.join(", ")
                    ));
                }
                let mut kept = serde_json::to_value(lettering).map_err(|e| e.to_string())?;
                for (key, value) in asked {
                    kept[key.as_str()] = value.clone();
                }
                if let Some(family) = &family {
                    kept["font"] = json!(family);
                }
                let lettering: Lettering = serde_json::from_value(kept).map_err(|e| format!("`text`: {e}"))?;
                if lettering.text.trim().is_empty() || lettering.size <= 0.0 {
                    return Err("Lettering has words, and a size that's more than nothing.".into());
                }
                object.lettering = Some(lettering);
                text::reset(object, fonts).map_err(|e| e.to_string())?;
            }
            Ok(())
        })?;
        Ok(said(self.rows(args, &[id])?))
    }

    pub fn transform_objects(&mut self, args: &Args) -> Said {
        let ids = self.chosen(args, "ids", true)?;
        if ids.is_empty() {
            return Err("Say which objects to move, turn or resize: `ids`, `group` or `layer`".into());
        }
        let by = args::point(args, "move")?.unwrap_or(Point::ZERO);
        let turn = args::number(args, "rotate")?.unwrap_or(0.0);
        let (wider, taller) = match args.get("scale") {
            None | Some(Value::Null) => (1.0, 1.0),
            Some(Value::Number(times)) => (times.as_f64().unwrap_or(1.0), times.as_f64().unwrap_or(1.0)),
            Some(pair) => {
                let pair = args::point_of(pair, "scale")
                    .map_err(|_| "`scale` is how many times as big: 1.5, or [across, down]")?;
                (pair.x, pair.y)
            }
        };
        if wider == 0.0 || taller == 0.0 {
            return Err("`scale` can't be nothing: the objects would be gone.".into());
        }
        let about = args::point(args, "about")?;
        self.change(args, |design| {
            let mut round = Rect::EMPTY;
            for id in &ids {
                let object = design
                    .object(*id)
                    .ok_or_else(|| format!("There's no object {}.", id.0))?;
                round = round.union(object.bounds());
            }
            let about = about.unwrap_or_else(|| round.center());
            let t = Transform::scale(wider, taller)
                .about(about)
                .then(Transform::rotate(turn.to_radians()).about(about))
                .then(Transform::translate(by));
            for id in &ids {
                if let Some(object) = design.object_mut(*id) {
                    object.transform(t);
                }
            }
            Ok(())
        })?;
        Ok(said(self.rows(args, &ids)?))
    }

    pub fn remove_objects(&mut self, args: &Args) -> Said {
        let ids = self.chosen(args, "ids", true)?;
        if ids.is_empty() {
            return Err("Say which objects to remove: `ids`, `group` or `layer`".into());
        }
        let left = self.change(args, |design| {
            for id in &ids {
                design
                    .remove(*id)
                    .ok_or_else(|| format!("There's no object {}.", id.0))?;
            }
            Ok(design.objects.len())
        })?;
        Ok(said(
            json!({"removed": ids.iter().map(|id| id.0).collect::<Vec<_>>(), "objects_left": left}),
        ))
    }

    pub fn duplicate_objects(&mut self, args: &Args) -> Said {
        let ids = self.chosen(args, "ids", true)?;
        if ids.is_empty() {
            return Err("Say which objects to copy: `ids`, `group` or `layer`".into());
        }
        let offset = args::point(args, "offset")?.unwrap_or(Point::new(5.0, 5.0));
        let copies = self.change(args, |design| {
            let copy = |id: &ObjectId| {
                design
                    .duplicate(*id, offset)
                    .ok_or_else(|| format!("There's no object {}.", id.0))
            };
            ids.iter().map(copy).collect::<Result<Vec<ObjectId>, String>>()
        })?;
        Ok(said(self.rows(args, &copies)?))
    }

    pub fn reorder_objects(&mut self, args: &Args) -> Said {
        let order = args::ids(args, "order")?;
        let one = args.get("id").map(|_| args::id(args, "id")).transpose()?;
        let to = args.get("to").and_then(Value::as_u64);
        self.change(args, |design| match (one, to, order.is_empty()) {
            (Some(id), Some(to), true) => {
                let moved = design.reorder(id, to as usize);
                moved
                    .then_some(())
                    .ok_or_else(|| format!("There's no object {}.", id.0))
            }
            (None, None, false) => {
                let set = design.set_order(&order);
                set.then_some(()).ok_or_else(|| {
                    "`order` is every object's id, each once, in the order they're to be sewn.".to_string()
                })
            }
            _ => Err(
                "Give `id` and `to` (its place in the sewing order, from 0), or `order` (every object's id).".into(),
            ),
        })?;
        let design = &self.at(args)?.design;
        Ok(said(
            json!({"order": design.objects.iter().map(|object| object.id.0).collect::<Vec<_>>()}),
        ))
    }

    pub fn arrange_objects(&mut self, args: &Args) -> Said {
        let ids = self.chosen(args, "ids", true)?;
        let by = args::string(args, "align")?;
        let by = by.map(|by| match by {
            "left" => Ok(AlignBy::Left),
            "center" => Ok(AlignBy::Center),
            "right" => Ok(AlignBy::Right),
            "top" => Ok(AlignBy::Top),
            "middle" => Ok(AlignBy::Middle),
            "bottom" => Ok(AlignBy::Bottom),
            other => Err(format!(
                "`{other}` isn't a way to line up. There are: left, center, right, top, middle, bottom."
            )),
        });
        let to = match args.get("to") {
            None | Some(Value::Null) => AlignTo::Selection,
            Some(Value::String(to)) if to == "selection" => AlignTo::Selection,
            Some(Value::String(to)) if to == "hoop" => AlignTo::Hoop,
            Some(Value::Number(id)) if id.is_u64() => AlignTo::Object(ObjectId(id.as_u64().unwrap_or(0))),
            Some(_) => return Err("`to` is \"selection\", \"hoop\", or an object's id".into()),
        };
        let spread = args::string(args, "distribute")?;
        let spread = spread.map(|spread| match spread {
            "lefts" => Ok(Distribute::Lefts),
            "centers" => Ok(Distribute::Centers),
            "rights" => Ok(Distribute::Rights),
            "tops" => Ok(Distribute::Tops),
            "middles" => Ok(Distribute::Middles),
            "bottoms" => Ok(Distribute::Bottoms),
            "gaps_across" => Ok(Distribute::GapsAcross),
            "gaps_down" => Ok(Distribute::GapsDown),
            other => Err(format!(
                "`{other}` isn't a way to spread out. There are: lefts, centers, rights, tops, middles, bottoms, gaps_across, gaps_down."
            )),
        });
        let (by, spread) = (by.transpose()?, spread.transpose()?);
        let center = args::flag(args, "center_in_hoop")?;
        if by.is_none() && spread.is_none() && !center {
            return Err("Say what to do: `align`, `distribute` or `center_in_hoop`.".into());
        }
        if ids.is_empty() && (by.is_some() || spread.is_some()) {
            return Err("Say which objects to line up or spread out: `ids`, `group` or `layer`".into());
        }
        let moved = self.change(args, |design| {
            if let Some(missing) = ids.iter().find(|id| design.object(**id).is_none()) {
                return Err(format!("There's no object {}.", missing.0));
            }
            let mut moved = false;
            if let Some(by) = by {
                moved |= design.align(&ids, by, to);
            }
            if let Some(spread) = spread {
                moved |= design.distribute(&ids, spread);
            }
            if center {
                moved |= design.center_in_hoop(&ids);
            }
            Ok(moved)
        })?;
        let design = &self.at(args)?.design;
        let ids = if ids.is_empty() {
            design.objects.iter().map(|object| object.id).collect()
        } else {
            ids
        };
        let mut rows = self.rows(args, &ids)?;
        rows["moved"] = json!(moved);
        Ok(said(rows))
    }

    pub fn check_design(&mut self, args: &Args) -> Said {
        let open = self.at(args)?;
        let plan = open.plan().clone();
        let design = &open.design;
        let mut issues = checks::check(design, &plan);
        issues.sort_by_key(|issue| issue.severity);
        let stats = plan.stats();
        let size = stats.bounds;
        let counts = plan.object_stitches();
        let objects: Vec<Value> = design
            .objects
            .iter()
            .take(LISTED)
            .map(|object| json!({"id": object.id.0, "stitches": counts.get(&object.id).copied().unwrap_or(0)}))
            .collect();
        let width = if size.is_empty() { 0.0 } else { size.width() };
        let height = if size.is_empty() { 0.0 } else { size.height() };
        Ok(said(json!({
            "stitches": stats.stitches,
            "size": {"width": mm(width), "height": mm(height)},
            "bounds": bounds(size),
            "hoop": {"width": mm(design.hoop.width), "height": mm(design.hoop.height)},
            "threads": stats.colors.iter().map(|thread| thread.to_hex()).collect::<Vec<_>>(),
            "thread_changes": stats.color_changes,
            "trims": stats.trims,
            "stops": stats.stops,
            "thread_metres": mm(stats.thread_length / 1000.0),
            "minutes_at_600_a_minute": mm(stats.seconds(600.0) / 60.0),
            "issues": issues.iter().map(issue).collect::<Vec<_>>(),
            "objects": objects,
        })))
    }

    /// What a picture is asked to show: how long its longer side is, in
    /// pixels, and which part of the cloth it takes in (the one that's
    /// said; or round the objects named, with a little cloth round
    /// them; or the whole hoop); with the design's plan, its hoop and
    /// the cloth's color.
    fn pictured(&mut self, args: &Args) -> Result<(u32, Rect, StitchPlan, Hoop, Color), String> {
        let (fewest, most, usual) = picture::PIXELS;
        let pixels = match args.get("pixels") {
            None | Some(Value::Null) => usual,
            Some(asked) => {
                let asked = asked
                    .as_u64()
                    .filter(|n| (u64::from(fewest)..=u64::from(most)).contains(n));
                asked.ok_or_else(|| {
                    format!("`pixels` is the picture's longer side: a whole number from {fewest} to {most}")
                })? as u32
            }
        };
        let around = self.chosen(args, "around", true)?;
        let asked = match args.get("view") {
            None | Some(Value::Null) => None,
            Some(view) => {
                let wrong = "`view` is the part of the cloth to show, mm: [left, top, right, bottom]";
                let sides = view.as_array().filter(|sides| sides.len() == 4).ok_or(wrong)?;
                let sides: Vec<f64> = sides.iter().filter_map(Value::as_f64).collect();
                if sides.len() != 4 || sides[2] <= sides[0] || sides[3] <= sides[1] {
                    return Err(wrong.into());
                }
                Some(Rect::new(
                    Point::new(sides[0], sides[1]),
                    Point::new(sides[2], sides[3]),
                ))
            }
        };
        let cloth = args::string(args, "cloth_color")?.map(color).transpose()?;
        let open = self.at(args)?;
        let plan = open.plan().clone();
        let design = &open.design;
        let view = match asked {
            Some(view) => view,
            None if around.is_empty() => design.hoop.rect(),
            None => {
                let mut round = Rect::EMPTY;
                for id in &around {
                    let object = design
                        .object(*id)
                        .ok_or_else(|| format!("There's no object {}.", id.0))?;
                    round = round.union(object.bounds());
                }
                // A little cloth round them, to tell their edges by.
                round.inflated(2.0)
            }
        };
        let cloth = cloth.or(design.view.cloth).unwrap_or(picture::CLOTH);
        Ok((pixels, view, plan, design.hoop, cloth))
    }

    pub fn preview(&mut self, args: &Args) -> Said {
        let (pixels, view, plan, hoop, cloth) = self.pictured(args)?;
        // The pictures laid on the design to draw over, where they're
        // asked for: under the stitches, as they lie, but for the ones
        // that are hidden.
        let mut under = Vec::new();
        if args::flag(args, "references")? {
            let design = &self.at(args)?.design;
            for laid in design.references.iter().filter(|laid| !laid.hidden) {
                let read = design.image(laid.image).map(|image| Raster::decode(image.data()));
                if let Some(Ok(raster)) = read {
                    under.push((raster, laid.place));
                }
            }
        }
        let png = picture::png_over(&plan, hoop, view, pixels, cloth, &under)?;
        let note = match under.len() {
            0 => "Every stitch as it's sewn, in its thread's color. The dashed line is the hoop's edge.",
            _ => {
                "Every stitch as it's sewn, in its thread's color, over the pictures laid on the design to draw over. The dashed line is the hoop's edge."
            }
        };
        let about = json!({
            "view": bounds(view),
            "stitches": plan.stitch_count(),
            "references": under.len(),
            "note": note,
        });
        Ok(vec![
            json!({"type": "image", "data": picture::base64(&png), "mimeType": "image/png"}),
            json!({"type": "text", "text": about.to_string()}),
        ])
    }

    /// Where the design is heavy with thread: a picture of it, and in
    /// words the heaviest place and how much of what's sewn is how
    /// heavy.
    pub fn density_map(&mut self, args: &Args) -> Said {
        let (pixels, view, plan, hoop, cloth) = self.pictured(args)?;
        let map = checks::density_map_fine(&plan);
        let heaviest = map.heaviest().filter(|(_, thread)| *thread > 0.0);
        let png = picture::density_png(&map, heaviest.map(|(at, _)| at), hoop, view, pixels, cloth)?;
        // How much of the cloth that's sewn has how much thread: by the
        // ramp's amounts, each band with the color it begins at.
        let a_square = map.side * map.side;
        let sewn = map.thread.iter().filter(|thread| **thread >= SEWN).count() as f64 * a_square;
        let ramp = checks::DENSITY_RAMP;
        let bands: Vec<Value> = (ramp.iter().enumerate())
            .map(|(k, (from, color))| {
                let to = ramp.get(k + 1).map(|(to, _)| *to);
                let within = |thread: &&f64| **thread >= from.max(SEWN) && to.is_none_or(|to| **thread < to);
                let area = map.thread.iter().filter(within).count() as f64 * a_square;
                let share = if sewn > 0.0 { area / sewn } else { 0.0 };
                json!({
                    "from": mm(*from),
                    "to": to.map(mm),
                    "color": color.to_hex(),
                    "mm2": mm(area),
                    "share": (share * 1000.0).round() / 1000.0,
                })
            })
            .collect();
        let about = json!({
            "view": bounds(view),
            "measured": "mm of thread in the square millimetre round each place",
            "square_mm": map.side,
            "too_dense_from": mm(checks::DENSE),
            "heaviest": heaviest.map(|(at, thread)| json!({
                "thread": mm(thread),
                "at": [mm(at.x), mm(at.y)],
                "object": checks::densest_object(&plan, at).map(|id| id.0),
                "too_dense": thread > checks::DENSE,
            })),
            "sewn_mm2": mm(sewn),
            "bands": bands,
            "note": "Each place is in the color of the thread round it: pale with little, darker with more, dark red from where it's too dense to sew well (a layer of fill or satin is about 5). The ring is round the heaviest place. The dashed line is the hoop's edge.",
        });
        Ok(vec![
            json!({"type": "image", "data": picture::base64(&png), "mimeType": "image/png"}),
            json!({"type": "text", "text": about.to_string()}),
        ])
    }

    pub fn export(&mut self, args: &Args) -> Said {
        let file = place(args::need_string(args, "path")?)?;
        let ending = extension(&file);
        let machines: Vec<&str> = Format::ALL.into_iter().map(Format::extension).collect();
        let format = Format::from_extension(&ending);
        if format.is_none() && !ALSO_WRITTEN.contains(&ending.as_str()) {
            return Err(format!(
                "The path's ending says which file to write. A machine's: {}. To go with it: {}.",
                machines.join(", "),
                ALSO_WRITTEN.join(", ")
            ));
        }
        let sheet = Worksheet {
            chart: match args::string(args, "chart")? {
                Some(key) => Some(chart(key)?),
                None => Worksheet::default().chart,
            },
            paper: match args::string(args, "paper")? {
                None | Some("a4") => Paper::A4,
                Some("letter") => Paper::Letter,
                Some(other) => return Err(format!("`{other}` isn't a paper. There are: a4, letter.")),
            },
            ..Worksheet::default()
        };
        // The placement template, where a pdf is asked to be one: on the
        // paper the worksheet would be on.
        let template = match args.get("template") {
            None | Some(Value::Null) => None,
            Some(asked) => {
                let asked = asked.as_object().ok_or(
                    "`template` is what the placement template is made with: {\"shape\": \"contour\" or \"rectangle\", \"margin\": mm, \"color\": true or false, \"pages\": \"one\" or \"several\"}, each as it is at first where it isn't said ({} for all of them)",
                )?;
                let known = ["shape", "margin", "color", "pages"];
                if let Some(other) = (asked.keys()).find(|key| !known.contains(&key.as_str())) {
                    return Err(format!(
                        "`template` has no `{other}`. It has: shape, margin, color, pages."
                    ));
                }
                if ending != "pdf" {
                    return Err("`template` goes with a pdf: the placement template is pages to print.".into());
                }
                Some(io::Template {
                    shape: match asked.get("shape") {
                        None | Some(Value::Null) => io::template::Shape::Contour,
                        Some(shape) => match shape.as_str() {
                            Some("contour") => io::template::Shape::Contour,
                            Some("rectangle") => io::template::Shape::Rectangle,
                            _ => return Err(format!("{shape} isn't a shape. There are: contour, rectangle.")),
                        },
                    },
                    margin: match asked.get("margin") {
                        None | Some(Value::Null) => io::Template::MARGIN,
                        Some(margin) => (margin.as_f64())
                            .filter(|mm| (0.0..=io::Template::WIDEST).contains(mm))
                            .ok_or("`margin` is how far the outline is from the stitches, mm: from 0 to 20")?,
                    },
                    paper: sheet.paper,
                    color: match asked.get("color") {
                        None | Some(Value::Null) => true,
                        Some(color) => color
                            .as_bool()
                            .ok_or("`color` is true for the design in its threads' colors, false for a grey shape")?,
                    },
                    pages: match asked.get("pages") {
                        None | Some(Value::Null) => io::template::Pages::One,
                        Some(pages) => match pages.as_str() {
                            Some("one") => io::template::Pages::One,
                            Some("several") => io::template::Pages::Several,
                            _ => {
                                return Err(format!(
                                    "{pages} isn't what `pages` is: one page, or several where the design is larger than either paper at any margin. There are: one, several."
                                ));
                            }
                        },
                    },
                })
            }
        };
        let pixels = match args.get("pixels") {
            None | Some(Value::Null) => 2048,
            Some(asked) => asked
                .as_u64()
                .filter(|n| (256..=4096).contains(n))
                .ok_or("`pixels` is the picture's longer side: a whole number from 256 to 4096")?
                as u32,
        };
        // The hoops to make it for, where it's written in several sizes.
        let hoops: Vec<Hoop> = match args.get("hoops") {
            None | Some(Value::Null) => Vec::new(),
            Some(asked) => {
                let wrong = "`hoops` is the hoops to make the design for, each [width, height] in mm, from 10 to 1000: [[100, 100], [130, 180]]";
                let side = |side: &Value| side.as_f64().filter(|mm| (10.0..=1000.0).contains(mm));
                let hoop = |hoop: &Value| match hoop.as_array().map(Vec::as_slice) {
                    Some([wide, tall]) => Some(Hoop::new(side(wide)?, side(tall)?)),
                    _ => None,
                };
                let hoops: Option<Vec<Hoop>> = asked.as_array().and_then(|hoops| hoops.iter().map(hoop).collect());
                match hoops {
                    Some(hoops) if !hoops.is_empty() && hoops.len() <= 12 => hoops,
                    _ => return Err(wrong.into()),
                }
            }
        };
        if !hoops.is_empty() && ending != "zip" {
            return Err("`hoops` goes with a zip: the design in several sizes is written as one archive.".into());
        }
        free(&file, args::flag(args, "replace")?)?;
        let open = self.at(args)?;
        let mut plan = open.plan().clone();
        let design = &open.design;
        // A copy of the design itself is written whatever's in it.
        if ending == "svg" {
            write_whole(&file, io::design_to_svg(design).as_bytes())?;
            return Ok(said(json!({"written": [file.display().to_string()]})));
        }
        if plan.is_empty() {
            return Err("There's nothing in the design to sew.".into());
        }
        // In several sizes: each as large as its hoop takes, worked out
        // again, with its picture, and what's wrong at that size.
        if !hoops.is_empty() {
            let sized: Vec<io::sizes::Sized> = (hoops.iter())
                .filter_map(|hoop| io::sizes::sized(design, *hoop))
                .collect();
            let what = Bundle {
                pages: Some(sheet),
                ..Bundle::default()
            };
            let mut files = io::sizes::sizes(&stem(&file), &sized.iter().collect::<Vec<_>>(), &what);
            let cloth = design.view.cloth.unwrap_or(picture::CLOTH);
            let mut sizes = Vec::new();
            for size in &sized {
                let folder = io::sizes::folder(size.hoop);
                let stats = size.plan.stats();
                let within = format!("{folder}/");
                let drawing = |file: &io::zip::Filed| file.name.starts_with(&within) && file.name.ends_with(".svg");
                if let Some(after) = files.iter().position(drawing) {
                    let name = format!("{}.png", files[after].name.trim_end_matches(".svg"));
                    let bytes = picture::png(&size.plan, size.design.hoop, stats.bounds.inflated(2.0), pixels, cloth)?;
                    files.insert(after + 1, io::zip::Filed { name, bytes });
                }
                let issues: Vec<Value> = (checks::check(&size.design, &size.plan).iter())
                    .filter(|issue| issue.severity != Severity::Note)
                    .map(issue)
                    .collect();
                sizes.push(json!({
                    "hoop": [mm(size.hoop.width), mm(size.hoop.height)],
                    "folder": folder,
                    "size": [mm(stats.bounds.width()), mm(stats.bounds.height())],
                    "times": (size.scale * 1000.0).round() / 1000.0,
                    "across": size.turned,
                    "stitches": stats.stitches,
                    "issues": issues,
                }));
            }
            write_whole(&file, &io::zip::zip(&files))?;
            return Ok(said(json!({
                "written": [file.display().to_string()],
                "sizes": sizes,
                "holds": files.iter().map(|file| file.name.clone()).collect::<Vec<_>>(),
                "note": "Each size's stitches were worked out for it. `across`: the design lies across that hoop, which is turned a quarter for it. `issues` are of that size alone: mend them in the design, and write the sizes again.",
            })));
        }
        // (What's headed by the design's name is headed by the file's.)
        plan.name = stem(&file);
        let (hoop, lock) = (design.hoop, design.settings.lock);
        let mut written = vec![file.display().to_string()];
        let mut held = Vec::new();
        let mut placed = None;
        match (format, ending.as_str()) {
            (Some(format), _) => {
                // (A format that can't hold the design is written as
                // nothing, and it's said why.)
                let bytes = formats::write(&plan, format, lock)
                    .map_err(|why| format!("A .{ending} file can't hold this design: {why}."))?;
                write_whole(&file, &bytes)?;
                // An EXP names no threads: they go in the .inf beside it.
                if format == Format::Exp {
                    let beside = file.with_extension("inf");
                    write_whole(&beside, &formats::inf::write(&formats::inf::threads(&plan, None)))?;
                    written.push(beside.display().to_string());
                }
            }
            (None, "html") => write_whole(&file, io::worksheet(&plan, hoop, &sheet).as_bytes())?,
            (None, "pdf") => match &template {
                // The placement template: at the design's own size, or
                // not at all.
                Some(template) => {
                    let paper_is = |paper: Paper| if paper == Paper::Letter { "letter" } else { "a4" };
                    let laid = io::template::sheet(&plan, template).map_err(|why| match why {
                        // What would fit, and how to ask for it.
                        io::template::NoSheet::TooBig(instead) => format!(
                            "The design at its own size doesn't fit the page. It's printed at actual size, never smaller, on one page: {} paper is too small for {} x {} mm of stitches with their outline, whichever way it's turned. {}",
                            paper_is(template.paper),
                            mm(plan.bounds().width()),
                            mm(plan.bounds().height()),
                            match instead {
                                io::template::Instead::Margin(margin) => format!(
                                    "It fits with a margin of {margin} mm: ask again with `template`'s `margin` at {margin}."
                                ),
                                io::template::Instead::Paper(paper) => format!(
                                    "It fits on {0} paper: ask again with `paper` at \"{0}\".",
                                    paper_is(paper)
                                ),
                                io::template::Instead::PaperAndMargin(paper, margin) => format!(
                                    "It fits on {0} paper with a margin of {margin} mm: ask again with `paper` at \"{0}\" and `template`'s `margin` at {margin}.",
                                    paper_is(paper)
                                ),
                                io::template::Instead::Pages(paper, pages) => format!(
                                    "It's larger than a4 and letter paper at any margin: it takes {pages} pages of {}, to cut and tape together; ask again with `template`'s `pages` at \"several\".",
                                    paper_is(paper)
                                ),
                                io::template::Instead::Neither => format!(
                                    "It's larger than a4 and letter paper at any margin, and would take more than {} pages.",
                                    io::template::Tiles::MOST
                                ),
                            }
                        ),
                        io::template::NoSheet::NothingSewn => why.to_string(),
                    })?;
                    write_whole(&file, &laid.pdf(&plan))?;
                    let rulers: Vec<&str> = (laid.rulers.iter())
                        .map(|ruler| match ruler.side {
                            io::template::Side::Top => "top",
                            io::template::Side::Left => "left",
                        })
                        .collect();
                    placed = Some(match &laid.tiles {
                        None => json!({
                            "page": [laid.page.0, laid.page.1],
                            "turned": laid.turned,
                            "rulers": rulers,
                        }),
                        // On several pages: each page as it's printed, how
                        // many and how they lie, and which are printed.
                        Some(tiles) => {
                            let names = |printed: bool| {
                                (tiles.pages.iter())
                                    .filter(|tile| tile.printed == printed)
                                    .map(|tile| tile.name.clone())
                                    .collect::<Vec<String>>()
                            };
                            json!({
                                "page": [tiles.paper.0, tiles.paper.1],
                                "turned": tiles.turned,
                                "rulers": rulers,
                                "pages": tiles.count(),
                                "across": tiles.across,
                                "down": tiles.down,
                                "printed": names(true),
                                "left_out": names(false),
                            })
                        }
                    });
                }
                None => write_whole(&file, &io::worksheet_pdf(&plan, hoop, &sheet))?,
            },
            (None, "png") => {
                // All of it, with a little cloth round it.
                let view = plan.stats().bounds.inflated(2.0);
                let cloth = design.view.cloth.unwrap_or(picture::CLOTH);
                write_whole(&file, &picture::png(&plan, hoop, view, pixels, cloth)?)?;
            }
            (None, _) => {
                let what = Bundle {
                    pages: Some(sheet),
                    ..Bundle::default()
                };
                let files = io::bundle(&plan, hoop, lock, &what);
                held = files.iter().map(|file| file.name.clone()).collect();
                write_whole(&file, &io::zip::zip(&files))?;
            }
        }
        let stats = plan.stats();
        let wrong: Vec<Value> = checks::check(design, &plan)
            .iter()
            .filter(|issue| issue.severity == Severity::Error)
            .map(issue)
            .collect();
        let mut done = json!({
            "written": written,
            "stitches": stats.stitches,
            "threads": stats.colors.iter().map(|thread| thread.to_hex()).collect::<Vec<_>>(),
        });
        if !held.is_empty() {
            done["holds"] = json!(held);
        }
        if format.is_some_and(|format| !format.keeps_colors()) {
            done["note"] = json!("This format doesn't say its threads' colors: whoever sews it needs the list above.");
        }
        if let Some(placed) = placed {
            done["note"] = match placed["pages"].as_u64() {
                None => json!(
                    "One page, to print at actual size (100%, no fitting to the page): the rulers on it are as long as the design, to hold a real one against. `page` is the paper as it's printed, mm, on its side where `turned`; a ruler that had no room isn't in `rulers`."
                ),
                Some(pages) => json!(format!(
                    "{pages} pages, to print at actual size (100%, no fitting to the page), then cut and tape together into one sheet: each page is named by its row's letter and its column's number (A1 at the top left, A2 to its right, B1 under it), goes 10 mm over the next, and is cut along its solid lines and taped on the dotted lines with its name on the pages before it. The rulers along the top and down the left are as long as the design, to hold a real one against. `page` is each page as it's printed, mm, on its side where `turned` (for fewer of them); `across` and `down` are the grid's, and a page with nothing of the design, its outline or its cross on it is left out (`left_out`)."
                )),
            };
            done["template"] = placed;
        }
        if !wrong.is_empty() {
            done["errors"] = json!(wrong);
        }
        Ok(said(done))
    }

    pub fn find_thread(&mut self, args: &Args) -> Said {
        let near = color(args::need_string(args, "color")?)?;
        let charts = match args::string(args, "chart")? {
            Some(key) => vec![chart(key)?],
            None => Chart::ALL.to_vec(),
        };
        let nearest: Vec<Value> = charts
            .into_iter()
            .map(|chart| {
                let (thread, far) = chart.nearest(near);
                json!({
                    "chart": chart.key(),
                    "number": thread.number,
                    "name": thread.name,
                    "label": thread.label(),
                    "color": thread.color.to_hex(),
                    "difference": mm(far),
                })
            })
            .collect();
        Ok(said(json!({
            "nearest": nearest,
            "note": "`difference` is how unlike the two colors are (ΔE): under 3 can't be told apart at a glance.",
        })))
    }

    pub fn list_shapes(&mut self, args: &Args) -> Said {
        let asked = args::string(args, "group")?;
        let mut groups = Map::new();
        for group in shapes::Group::ALL {
            if asked.is_some_and(|asked| !asked.eq_ignore_ascii_case(group.title())) {
                continue;
            }
            let ids: Vec<String> = shapes::ready()
                .into_iter()
                .filter(|shape| shape.group == group)
                .map(|shape| shape.id)
                .collect();
            groups.insert(group.title().to_ascii_lowercase(), json!(ids));
        }
        // The ones downloaded in the app: what each is called, its group
        // in the catalog, and what it is.
        let downloaded: Vec<Value> = (self.downloaded().iter())
            .filter_map(|shape| {
                let mut said = json!({
                    "id": shape.id,
                    "name": shape.title_in(shapes::catalog::FIRST_LANGUAGE),
                    "group": shape.group,
                });
                if let Some(lines) = shape.drawn_lines() {
                    said["kind"] = json!("lines");
                    said["drawn_size"] = json!(lines.size);
                } else if shape.emblem.is_some() && !shape.line().is_empty() {
                    said["kind"] = json!("emblem");
                } else if !shape.outline().is_empty() {
                    said["kind"] = json!("outline");
                } else {
                    return None;
                }
                Some(said)
            })
            .collect();
        if asked.is_none_or(|asked| asked.eq_ignore_ascii_case("downloaded"))
            && (!downloaded.is_empty() || asked.is_some())
        {
            groups.insert("downloaded".into(), json!(downloaded));
        }
        if groups.is_empty() {
            let titles: Vec<String> = shapes::Group::ALL
                .into_iter()
                .map(|g| g.title().to_ascii_lowercase())
                .collect();
            return Err(format!(
                "There's no such group of shapes. There are: {}.",
                titles.join(", ")
            ));
        }
        Ok(said(Value::Object(groups)))
    }

    pub fn add_photo(&mut self, args: &Args) -> Said {
        let picture = place(args::need_string(args, "picture")?)?;
        let width = positive(args, "width")?;
        let center = args::point(args, "center")?.unwrap_or(Point::ZERO);
        let asked = args.get("thread").map(thread).transpose()?;
        let unread = |e: std::io::Error| format!("{} couldn't be read: {e}", picture.display());
        if std::fs::metadata(&picture).map_err(unread)?.len() > MOST_PICTURE {
            return Err(format!(
                "{} is bigger than {} MB: too big a file to sew a photo from.",
                picture.display(),
                MOST_PICTURE / (1024 * 1024)
            ));
        }
        let file = std::fs::read(&picture).map_err(unread)?;
        let name = args::string(args, "name")?.map_or_else(|| stem(&picture), str::to_string);
        let id = self.change(args, |design| {
            let id = design
                .add_photo(name, file, width)
                .map_err(|e| format!("{} can't be sewn as a photo: {e}.", picture.display()))?;
            let object = design.object_mut(id).ok_or("The photo wasn't added.")?;
            object.transform(Transform::translate(center));
            if let Some(settings) = args.get("stitch") {
                object.stitch = stitch(Some(&object.stitch), settings, object.thread)?;
            }
            match asked {
                Some((color, spool)) => (object.thread, object.spool) = (color, spool),
                // On dark cloth it's the photo's light that's sewn.
                None if matches!(&object.stitch, Stitch::Photo(photo) if photo.dark_cloth) => {
                    object.thread = PhotoStitch::LIGHT_THREAD;
                }
                None => {}
            }
            Ok(id)
        })?;
        Ok(said(self.rows(args, &[id])?))
    }

    /// The layers and groups, as they are after a change to them.
    fn arranged(&mut self, args: &Args, mut said: Value) -> Said {
        let design = &self.at(args)?.design;
        let (layers, groups) = arrangement(design);
        said["layers"] = layers;
        said["groups"] = groups;
        said["order"] = json!(design.objects.iter().map(|object| object.id.0).collect::<Vec<_>>());
        Ok(vec![json!({"type": "text", "text": said.to_string()})])
    }

    pub fn add_layer(&mut self, args: &Args) -> Said {
        let name = args::need_string(args, "name")?;
        let ids = self.chosen(args, "objects", false)?;
        let layer = self.change(args, |design| {
            if let Some(missing) = ids.iter().find(|id| design.object(**id).is_none()) {
                return Err(format!("There's no object {}.", missing.0));
            }
            let layer = design.add_layer(name);
            for id in &ids {
                design.set_layer(*id, Some(layer));
            }
            Ok(layer)
        })?;
        self.arranged(args, json!({"layer": layer.0}))
    }

    pub fn update_layer(&mut self, args: &Args) -> Said {
        let id = LayerId(args::id(args, "id")?.0);
        let to = match args.get("to") {
            None | Some(Value::Null) => None,
            Some(to) => Some(
                to.as_u64()
                    .ok_or("`to` is the layer's place among the layers: 0 is the bottom")? as usize,
            ),
        };
        self.change(args, |design| {
            let layer = design
                .layer_mut(id)
                .ok_or_else(|| format!("There's no layer {}.", id.0))?;
            if let Some(name) = args::string(args, "name")? {
                layer.name = name.to_string();
            }
            for (key, set) in [("hidden", &mut layer.hidden), ("locked", &mut layer.locked)] {
                if args.contains_key(key) {
                    *set = args::flag(args, key)?;
                }
            }
            if let Some(to) = to {
                design.move_layer(id, to);
            }
            Ok(())
        })?;
        self.arranged(args, json!({"layer": id.0}))
    }

    pub fn remove_layer(&mut self, args: &Args) -> Said {
        let id = LayerId(args::id(args, "id")?.0);
        let with = args::flag(args, "with_objects")?;
        let into = args.get("into").filter(|into| !into.is_null());
        let into = into
            .map(|into| into.as_u64().map(LayerId).ok_or("`into` is a layer's id"))
            .transpose()?;
        let removed = self.change(args, |design| {
            if design.layer(id).is_none() {
                return Err(format!("There's no layer {}.", id.0));
            }
            if with {
                return Ok(design.remove_layer(id).into_iter().map(|object| object.id.0).collect());
            }
            let merged = design.merge_layer(id, into);
            merged
                .then(Vec::new)
                .ok_or_else(|| "`into` is another layer there is, or left out.".to_string())
        })?;
        self.arranged(args, json!({"removed_layer": id.0, "removed_objects": removed}))
    }

    pub fn move_to_layer(&mut self, args: &Args) -> Said {
        let ids = self.chosen(args, "ids", false)?;
        if ids.is_empty() {
            return Err("Say which objects to move: `ids` or `group`".into());
        }
        let layer = args.get("layer").filter(|layer| !layer.is_null());
        let layer = layer
            .map(|layer| {
                layer
                    .as_u64()
                    .map(LayerId)
                    .ok_or("`layer` is a layer's id, or null for none")
            })
            .transpose()?;
        self.change(args, |design| {
            if let Some(missing) = ids.iter().find(|id| design.object(**id).is_none()) {
                return Err(format!("There's no object {}.", missing.0));
            }
            if let Some(layer) = layer.filter(|layer| design.layer(*layer).is_none()) {
                return Err(format!("There's no layer {}.", layer.0));
            }
            for id in &ids {
                design.set_layer(*id, layer);
            }
            Ok(())
        })?;
        self.arranged(args, json!({"layer": layer.map(|layer| layer.0)}))
    }

    pub fn group_objects(&mut self, args: &Args) -> Said {
        let ids = self.chosen(args, "ids", true)?;
        if ids.len() < 2 {
            return Err("Say which objects to make a group of, two or more: `ids`, `group` or `layer`".into());
        }
        let name = args::string(args, "name")?.unwrap_or_default();
        let group = self.change(args, |design| {
            if let Some(missing) = ids.iter().find(|id| design.object(**id).is_none()) {
                return Err(format!("There's no object {}.", missing.0));
            }
            design
                .group(&ids, name)
                .ok_or_else(|| "The group couldn't be made.".to_string())
        })?;
        self.arranged(args, json!({"group": group.0}))
    }

    pub fn update_group(&mut self, args: &Args) -> Said {
        let id = GroupId(args::id(args, "id")?.0);
        let name = args::need_string(args, "name")?;
        self.change(args, |design| {
            let group = design
                .group_info_mut(id)
                .ok_or_else(|| format!("There's no group {}.", id.0))?;
            group.name = name.to_string();
            Ok(())
        })?;
        self.arranged(args, json!({"group": id.0}))
    }

    pub fn ungroup_objects(&mut self, args: &Args) -> Said {
        let id = GroupId(args::id(args, "group")?.0);
        self.change(args, |design| {
            let undone = design.ungroup(id);
            undone
                .then_some(())
                .ok_or_else(|| format!("There's no group {}.", id.0))
        })?;
        self.arranged(args, json!({"ungrouped": id.0}))
    }

    pub fn undo(&mut self, args: &Args) -> Said {
        // A host's design: the last change there, whoever made it.
        if let Some(host) = self.host.as_deref() {
            host.undo(&self.held(args)?)?;
            return Ok(said(self.design(args)?));
        }
        let open = self.at(args)?;
        let before = open.undo.pop().ok_or(
            "There's nothing to take back: only changes made here, since the server started and since the file was last changed by another program, can be.",
        )?;
        let now = std::mem::replace(&mut open.design, before);
        if let Err(why) = open.save(None) {
            open.undo.push(std::mem::replace(&mut open.design, now));
            return Err(why);
        }
        open.redo.push(now);
        open.plan = None;
        Ok(said(self.design(args)?))
    }

    pub fn redo(&mut self, args: &Args) -> Said {
        // A host's design: what was last taken back there.
        if let Some(host) = self.host.as_deref() {
            host.redo(&self.held(args)?)?;
            return Ok(said(self.design(args)?));
        }
        let open = self.at(args)?;
        let again = open
            .redo
            .pop()
            .ok_or("There's nothing to make again: only what undo took back, until something else is changed.")?;
        let now = std::mem::replace(&mut open.design, again);
        if let Err(why) = open.save(None) {
            open.redo.push(std::mem::replace(&mut open.design, now));
            return Err(why);
        }
        open.undo.push(now);
        open.plan = None;
        Ok(said(self.design(args)?))
    }

    pub fn list_machines(&mut self, args: &Args) -> Said {
        let Some(asked) = args::string(args, "brand")? else {
            let brands: Vec<Value> = machines::brands()
                .into_iter()
                .map(|brand| {
                    let count = machines::all().iter().filter(|machine| machine.brand == brand).count();
                    json!({"brand": brand, "machines": count})
                })
                .collect();
            return Ok(said(json!({
                "brands": brands,
                "note": "Ask again with `brand` for a maker's machines.",
            })));
        };
        let of: Vec<Value> = machines::all()
            .iter()
            .filter(|machine| machine.brand.eq_ignore_ascii_case(asked.trim()))
            .map(|machine| {
                let hoops: Vec<Value> = (machine.hoops.iter())
                    .map(|hoop| json!({"width": mm(hoop.width), "height": mm(hoop.height)}))
                    .collect();
                let mut said = json!({"id": machine.id, "brand": machine.brand, "name": machine.name, "hoops": hoops});
                if let Some(format) = machine.format {
                    said["file"] = json!(format.extension());
                }
                if let Some(least) = machine.min_stitch {
                    said["min_stitch"] = mm(least);
                }
                said
            })
            .collect();
        if of.is_empty() {
            return Err(format!(
                "There's no maker `{asked}`. There are: {}.",
                machines::brands().join(", ")
            ));
        }
        Ok(said(json!({"machines": of})))
    }

    /// Opens a file as a design of the host's.
    pub fn open_design(&mut self, args: &Args) -> Said {
        let from = place(args::need_string(args, "path")?)?;
        let ending = extension(&from);
        if ending != "svg" && !io::machine_file_extensions().contains(&ending.as_str()) {
            return Err(format!(
                "{} isn't a design, a drawing or a machine's file: those end in svg, {}. A picture is sewn with add_photo.",
                from.display(),
                io::machine_file_extensions().join(", ")
            ));
        }
        if !from.is_file() {
            return Err(format!("There's no file {}.", from.display()));
        }
        let (id, notes) = self.host()?.open(&from)?;
        let mut about = Args::new();
        about.insert("design".into(), json!(id));
        let mut design = self.design(&about)?;
        if !notes.is_empty() {
            design["left_out"] = json!(notes);
        }
        Ok(said(design))
    }

    /// Saves a host's design to its file, or to another.
    pub fn save_design(&mut self, args: &Args) -> Said {
        let id = self.held(args)?;
        let to = args::string(args, "path")?.map(place).transpose()?;
        if let Some(to) = &to {
            if extension(to) != "svg" {
                return Err("A design is kept as an SVG: give a path that ends in .svg".into());
            }
            free(to, args::flag(args, "replace")?)?;
        }
        let saved = self.host()?.save(&id, to.as_deref())?;
        Ok(said(json!({"design": id, "saved": saved.display().to_string()})))
    }

    /// What's picked on the host's screen, each in a line.
    fn picked(&mut self, args: &Args) -> Said {
        let id = self.held(args)?;
        let picked = self.host()?.picked(&id)?;
        let mut rows = self.rows(args, &picked)?;
        rows["selected"] = json!(picked.iter().map(|id| id.0).collect::<Vec<_>>());
        Ok(said(rows))
    }

    pub fn get_selection(&mut self, args: &Args) -> Said {
        self.picked(args)
    }

    pub fn select_objects(&mut self, args: &Args) -> Said {
        let ids = self.chosen(args, "ids", false)?;
        let id = self.held(args)?;
        self.host()?.pick(&id, &ids)?;
        self.picked(args)
    }
}
