//! The design in the work area: what it is, what it sews, and the file
//! it's kept in.

use crate::issues::Issue;
use crate::transform::Spot;
use broidy_engine::geom::{Corner, CornerAt, FLATTEN_TOLERANCE, Point, Rect, Regular, Segment, Transform, pt};
use broidy_engine::io::{self, SvgOptions};
use broidy_engine::model::layout::{self, Mirror};
use broidy_engine::model::{
    After, AsDrawn, Baseline, Color, Design, GroupId, History, Hoop, LayerId, Link, Object, ObjectId, OwnPattern,
    Pathfinder, PatternMode, Reference, ReferenceId, RegularTo, Ruled, Spool, Stitch,
};
use broidy_engine::patterns::{self, Pattern};
use broidy_engine::plan::{self, Event, Stats, StitchPlan};
use broidy_engine::text::Fonts;
use broidy_engine::weave::Weave;
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

/// A length of thread lying on the cloth, as it's shown: millimetres
/// from the hoop's middle.
pub struct Thread {
    pub color: Color,
    pub points: Vec<[f32; 2]>,
    /// The box round it.
    pub bounds: Rect,
    /// The object whose stitches it is, where it's known.
    pub object: Option<ObjectId>,
    /// Which of the design's needle points its first point is, counted
    /// from none in the order they're sewn: the rest follow it one by
    /// one.
    pub first: usize,
}

impl Thread {
    /// How many of its points are in, once `sewn` of the design's
    /// needle points are sewn.
    pub fn sewn(&self, sewn: usize) -> usize {
        sewn.saturating_sub(self.first).min(self.points.len())
    }
}

/// An object as a shape, flat, as it's shown without its stitches:
/// millimetres from the hoop's middle.
pub struct Flat {
    pub color: Color,
    pub object: ObjectId,
    /// What it covers, as triangles: their corners, and which three of
    /// them each is between. None, of what's only a line.
    pub corners: Vec<[f32; 2]>,
    pub triangles: Vec<u32>,
    /// The edge of what it covers, or the lines it's sewn along: each
    /// with whether it comes back round to where it starts.
    pub lines: Vec<(Vec<[f32; 2]>, bool)>,
    /// The box round it.
    pub bounds: Rect,
}

/// An object's own line as it's shown on the cloth while the object is
/// picked: the lines of its path, each with whether it comes back
/// round to where it starts, and the points the path goes through.
/// Millimetres from the hoop's middle.
pub struct OwnLine {
    pub lines: Vec<(Vec<Point>, bool)>,
    pub points: Vec<Point>,
}

/// A satin column as it's shown on the cloth, not its stitches: its
/// two sides, whether it's a loop, and lines across it as its stitches
/// lie. Millimetres from the hoop's middle.
pub struct ColumnShown {
    pub sides: [Vec<Point>; 2],
    pub closed: bool,
    pub across: Vec<[Point; 2]>,
}

/// How far apart, mm, the lines across a column that's shown are.
const ACROSS_EVERY: f64 = 6.0;
/// An outline of more points than this has no corners to round by hand:
/// it's no shape drawn, a machine file's stitches or a tracing's edge.
const CORNERS_MOST: usize = 64;

/// The design being worked on.
pub struct Document {
    pub design: Design,
    pub plan: StitchPlan,
    /// The parts of each object sewn in more than one, as they're sewn
    /// (see [`Document::parts_of`]).
    parts: Vec<plan::Part>,
    /// What was planned of each of its objects the last times (since
    /// 0.4.1): what a change leaves as it was isn't planned again.
    memory: plan::Memory,
    pub stats: Stats,
    /// The plan's thread, to draw.
    pub threads: Vec<Thread>,
    /// The design's objects as shapes, to draw: worked out when they're
    /// first asked for, and again after the design has changed.
    flat: OnceCell<Vec<Flat>>,
    /// The columns of the satins asked about since the design was last
    /// planned (see [`Document::satin_path`]).
    satin_paths: RefCell<HashMap<ObjectId, Rc<Vec<ColumnShown>>>>,
    /// The objects' own lines, each worked out when it's first shown
    /// and kept until the design is planned again (see
    /// [`Document::own_line`]).
    own_lines: RefCell<HashMap<ObjectId, Rc<OwnLine>>>,
    /// Where each object comes in the sewing, and the middle of what
    /// it sews, to number it there: worked out when it's first asked
    /// for, and again after the design has changed.
    numbered: OnceCell<Vec<(usize, [f32; 2])>>,
    /// Where the needle goes without sewing, from one piece of thread to
    /// the next: from where, to where.
    pub jumps: Vec<[[f32; 2]; 2]>,
    /// What happens between one piece of thread and the next, and once
    /// how many needle points are sewn: for the player.
    pub events: Vec<Event>,
    /// How far apart the grid was ruled when it was taken off the cloth:
    /// what it's ruled at when it's put back.
    grid_shown: Option<f64>,
    /// Which working out of its stitches this is, of all there have been
    /// of any design: another number whenever they're worked out again.
    planned: u64,
    /// The file Save writes to: none for a new design, and none for one
    /// opened from a machine file, which is saved as a design first.
    pub file: Option<PathBuf>,
    /// The folder its file was opened from, to start Save as in.
    pub folder: Option<PathBuf>,
    /// The file it was opened from or last saved to, whatever kind it
    /// is: what it's known by among the designs that are open.
    pub source: Option<PathBuf>,
    /// A new design, not yet given a name: it takes its file's when
    /// it's first saved.
    unnamed: bool,
    /// Where on its path the lettering picked has its room, while
    /// that's said in the Lettering panel or by its brackets on the
    /// cloth: the design keeps only where that leaves the lettering.
    pub lettering_room: Option<crate::lettering::Room>,
    /// The thread in hand, where it's a maker's: its color, and which
    /// spool of the maker's chart it is. What's made in that color is
    /// that spool, in the design (see [`Document::change`]).
    in_hand: Option<(Color, Spool)>,
    /// The objects that are picked, in the order they're sewn.
    selection: Vec<ObjectId>,
    /// The pictures laid on the cloth to draw over that are picked
    /// with them, or by themselves, in the order they lie.
    picked_references: Vec<ReferenceId>,
    /// What the design was before each change, to go back to.
    history: History,
    /// How many changes there have been to it: see [`Document::changes`].
    changes: u64,
    /// The design as it was opened or last saved: what's different
    /// from it would be lost.
    kept: Design,
    /// The design is different from it. (Told again whenever the design
    /// changes, not each time it's asked: a tab asks at every drawing.)
    unsaved: bool,
    /// The design as it was before a change began to be tried out: what
    /// each try starts from, and what's gone back to once it's settled.
    trying: Option<Design>,
    /// Where the changes had got to when a slider was last pressed: the
    /// first, it may be, of two clicks (see
    /// [`Document::slider_put_back`]).
    slider_pressed: Option<usize>,
    /// What's likely to go wrong when it's sewn, the most serious
    /// first, as last found; and which working out of its stitches that
    /// was found for.
    issues: Vec<Issue>,
    checked: Option<u64>,
    /// The spacings its objects had either side of being couched, for
    /// as long as it's open (see [`Document::resew`]).
    spacings: HashMap<ObjectId, Spacings>,
}

/// What's remembered of an object that's been couched: a yarn's
/// triangles are several times further apart than a fill's rows or a
/// satin's stitches, and neither spacing is any use to the other.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Spacings {
    /// The spacing it last had couched, where one was set.
    couched: Option<f64>,
    /// The kind it was when it was last couched, and the spacing set of
    /// it then.
    before: Option<(&'static str, Option<f64>)>,
}

/// The spacing a stitch keeps, where its kind has one and it's set.
fn spacing_kept(stitch: &Stitch) -> Option<f64> {
    serde_json::to_value(stitch).ok()?.get("spacing")?.as_f64()
}

/// Sets a stitch's spacing, of a kind that has one.
fn keep_spacing(stitch: &mut Stitch, spacing: f64) {
    if let Ok(serde_json::Value::Object(mut kept)) = serde_json::to_value(&*stitch) {
        kept.insert("spacing".into(), spacing.into());
        if let Ok(set) = serde_json::from_value(serde_json::Value::Object(kept)) {
            *stitch = set;
        }
    }
}

/// How many changes can be gone back over.
const REMEMBERED: usize = 50;

/// How far from an object its copy is put, mm each way: down and to the
/// right, so it shows.
const COPY_ASIDE: f64 = 5.0;

/// How far inside the hoop's sides a reference picture is laid, mm.
pub(crate) const REFERENCE_SPARE: f64 = 5.0;

/// Why a file wasn't opened or saved, in words to show.
pub type Refusal = String;

/// A design's file (what Save writes to), the folder it was opened from
/// and the file it's known by among those open (see [`Document::file`]).
pub type Files = (Option<PathBuf>, Option<PathBuf>, Option<PathBuf>);

/// The speed a design's time is reckoned at, stitches a minute: what
/// the engine's worksheet takes a machine to sew at.
pub const SPEED: f64 = 600.0;

/// The extension of a design's own file.
pub const DESIGN_EXTENSION: &str = "svg";

fn extension(file: &Path) -> String {
    file.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn stem(file: &Path) -> String {
    file.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Broidy's own fonts and the computer's, for the words of a drawing.
/// Found the first time a drawing is opened.
pub fn fonts() -> &'static Fonts {
    &shelf().0
}

/// The families among Broidy's own that are drawn in single lines, to
/// be sewn along them: the ones made for embroidery.
pub fn line_fonts() -> &'static [String] {
    &shelf().1
}

/// The fonts there are, and which of them are drawn in single lines.
fn shelf() -> &'static (Fonts, Vec<String>) {
    macro_rules! own {
        ($($file:literal),* $(,)?) => {
            [$(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../fonts/", $file)).as_slice()),*]
        };
    }
    const OWN: [&[u8]; 17] = own![
        "bebas-neue.ttf",
        "cookie.ttf",
        "dancing-script.ttf",
        "fredoka.ttf",
        "graduate.ttf",
        "oswald.ttf",
        "righteous.ttf",
        "sacramento.ttf",
        "satisfy.ttf",
        "staatliches.ttf",
        "yellowtail.ttf",
        "ems-allure.ttf",
        "ems-readability.ttf",
        "ems-tech.ttf",
        "hershey-sans.ttf",
        "hershey-script.ttf",
        "relief-singleline.ttf",
    ];
    /// The first of them that's drawn in single lines: so are the rest.
    const LINES_FROM: usize = 11;
    static FONTS: OnceLock<(Fonts, Vec<String>)> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut fonts = Fonts::new();
        let mut lines = Vec::new();
        for (place, file) in OWN.into_iter().enumerate() {
            let families = fonts.add(file.to_vec());
            if place >= LINES_FROM {
                lines.extend(families);
            }
        }
        fonts.add_system();
        (fonts, lines)
    })
}

/// Which group the objects whose rows were let go among the layers'
/// are in from then on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grouping {
    /// The ones they were in.
    Kept,
    /// None.
    Loose,
    /// This one, and no group inside it.
    In(GroupId),
}

/// What a file is, by its name and, for an SVG, by what's in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A design saved by Broidy.
    Design,
    /// Any other SVG drawing: opened as a new design.
    Drawing,
    /// A machine's file: its stitches are all it has.
    MachineFile,
}

impl Kind {
    /// What the file is, without reading it: a machine file by its
    /// extension, and an SVG a drawing until it's looked into.
    pub fn by_name(file: &Path) -> Option<Kind> {
        let extension = extension(file);
        if extension == DESIGN_EXTENSION {
            Some(Kind::Drawing)
        } else if io::machine_file_extensions().contains(&extension.as_str()) {
            Some(Kind::MachineFile)
        } else {
            None
        }
    }
}

/// What's picked, as objects with the reflections of them the Repeat
/// tool made (see [`Document::reflection`]).
struct Reflected {
    /// Each reflection, with what takes its object to it.
    copies: Vec<(ObjectId, Transform)>,
    /// The box the objects' thread is in.
    round: Rect,
    way: Mirror,
    apart: f64,
}

/// Where a design was when a stretch of changes to be made one began
/// (see [`Document::begin_together`]).
pub struct Together {
    mark: usize,
    before: Design,
}

/// A file read as a design, with what's to be said of the reading.
pub fn read(file: &Path) -> Result<(Design, Kind, Vec<String>), Refusal> {
    read_as(file, std::fs::read(file))
}

/// The thread list kept beside a machine file, as its file has it: of
/// an EXP, which names no threads, the `.inf` of its name (Export
/// writes one beside every EXP), as it's written or in the capitals a
/// machine's stick has (looked for where the engine says, as an agent's
/// `import_design` looks for it). None, of any other file, and where
/// there's no list.
fn thread_list(file: &Path) -> Option<Vec<u8>> {
    (io::thread_lists_beside(file).iter()).find_map(|list| std::fs::read(list).ok())
}

/// Calls the groups a machine file's designs are in (`groups`, in the
/// file's order) by `word`, the word for a design, and each one's
/// number: "Design 2" in English, "Desenho 2" in Portuguese.
fn designs_called(design: &mut Design, groups: &[GroupId], word: &str) {
    for (k, group) in groups.iter().enumerate() {
        if let Some(info) = design.group_info_mut(*group) {
            info.name = format!("{word} {}", k + 1);
        }
    }
}

/// What was read of a file, as a design: the file's bytes, or why
/// there are none. (Reading them is what a file can be slow at, and
/// can be done apart: see `App::open`.)
pub fn read_as(file: &Path, bytes: std::io::Result<Vec<u8>>) -> Result<(Design, Kind, Vec<String>), Refusal> {
    read_for(file, bytes, &[])
}

/// What was read of a file ([`read_as`]), as a design for a machine
/// with these hoops: a machine file is in the smallest of them that
/// holds it (none, or none that does: of the usual sizes), and one cut
/// short is read as far as it goes, with a note that it ends early. A
/// design of Broidy's own and a drawing have their own.
pub fn read_for(
    file: &Path,
    bytes: std::io::Result<Vec<u8>>,
    hoops: &[Hoop],
) -> Result<(Design, Kind, Vec<String>), Refusal> {
    let kind = Kind::by_name(file).ok_or_else(|| crate::words::words().not_an_embroidery_file.to_string())?;
    let bytes = bytes.map_err(|e| e.to_string())?;
    let name = stem(file);
    match kind {
        Kind::MachineFile => {
            let threads = thread_list(file);
            let beside = io::Beside {
                threads: threads.as_deref(),
                hoops,
            };
            let opened = io::open_machine_file_with(&bytes, &extension(file), beside).map_err(|e| e.to_string())?;
            let mut design = opened.design;
            design.name = name;
            // A file of several designs (a VP3 can hold them) has each in
            // a group of its own, called in the app's words.
            designs_called(&mut design, &opened.designs, crate::words::words().a_design);
            // One that ends before it should is opened as far as it goes,
            // and that's said: nothing's made up for what's missing.
            let notes = (opened.cut_short).then(|| crate::words::words().file_ends_early.to_string());
            Ok((design, kind, notes.into_iter().collect()))
        }
        Kind::Design | Kind::Drawing => {
            let kind = if io::is_design_svg(&bytes) {
                Kind::Design
            } else {
                Kind::Drawing
            };
            let options = SvgOptions {
                fonts: fonts().clone(),
                ..SvgOptions::default()
            };
            let (design, notes) = io::design_from_svg(&bytes, &name, &options).map_err(|e| e.to_string())?;
            Ok((design, kind, notes))
        }
    }
}

/// A design as Save keeps it in its file, read back: with the fonts
/// there are, for its lettering.
pub fn design_of(svg: &[u8], name: &str) -> Result<Design, Refusal> {
    let options = SvgOptions {
        fonts: fonts().clone(),
        ..SvgOptions::default()
    };
    io::design_from_svg(svg, name, &options)
        .map(|(design, _)| design)
        .map_err(|why| why.to_string())
}

impl Document {
    /// A new design, with nothing in it, called `name` until it's saved.
    pub fn new(name: &str) -> Document {
        let mut document = Document::of(Design::new(name));
        document.unnamed = true;
        document
    }

    /// A new design made for a machine, with its shortest stitch (or
    /// for any machine), in a hoop. Nothing of it is a change yet.
    pub fn new_for(
        name: &str,
        machine: Option<&broidy_engine::machines::Machine>,
        hoop: broidy_engine::model::Hoop,
    ) -> Document {
        let mut design = Design::new(name);
        design.set_machine(machine);
        design.hoop = hoop;
        let mut document = Document::of(design);
        document.unnamed = true;
        document
    }

    /// A drawing to go on with that's no design to keep in a file (a
    /// pattern's, drawn on the cloth): called as `design` is until it's
    /// saved somewhere, and nothing of it a change yet.
    pub fn drawing(design: Design) -> Document {
        let mut document = Document::of(design);
        document.unnamed = true;
        document
    }

    /// What's drawn is kept somewhere that isn't the design's file (a
    /// pattern's drawing, as the pattern): nothing of it is unsaved,
    /// and it's called `name` from now on.
    pub fn kept_as(&mut self, name: &str) {
        self.settle();
        self.design.name = name.to_string();
        self.kept = self.design.clone();
        self.unsaved = false;
    }

    /// The fonts this design's lettering is set in that the computer
    /// hasn't, by family: that lettering sews as it is, and can't be
    /// set again until it's given another font.
    pub fn fonts_missing(&self) -> Vec<String> {
        broidy_engine::text::missing(&self.design, fonts())
    }

    /// A design made of something brought in (a picture, sewn as a
    /// photo), not yet saved anywhere: all of it would be lost.
    pub fn brought_in(design: Design) -> Document {
        let mut document = Document::of(design);
        document.kept = Design::new(document.design.name.clone());
        document.unsaved = true;
        document
    }

    /// A design, planned and ready to show.
    pub fn of(design: Design) -> Document {
        let mut memory = plan::Memory::new();
        let (plan, parts) = plan::planned_with(&design, &mut memory);
        let stats = plan.stats();
        let threads = threads(&plan);
        let jumps = jumps(&plan);
        let events = plan.events();
        Document {
            kept: design.clone(),
            unsaved: false,
            design,
            plan,
            parts,
            memory,
            stats,
            threads,
            flat: OnceCell::new(),
            satin_paths: RefCell::default(),
            own_lines: RefCell::default(),
            numbered: OnceCell::new(),
            jumps,
            events,
            grid_shown: None,
            planned: planning(),
            file: None,
            folder: None,
            source: None,
            unnamed: false,
            lettering_room: None,
            in_hand: None,
            selection: Vec::new(),
            picked_references: Vec::new(),
            history: History::new(REMEMBERED),
            changes: 0,
            trying: None,
            slider_pressed: None,
            issues: Vec::new(),
            checked: None,
            spacings: HashMap::new(),
        }
    }

    /// Whether the design has changed since it was opened or last saved,
    /// so that leaving it would lose something. A change gone back over
    /// isn't one.
    pub fn unsaved(&self) -> bool {
        self.unsaved
    }

    /// The design as it was opened or last saved, where it's changed
    /// since: what its changes are set against.
    pub fn saved(&self) -> Option<&Design> {
        self.unsaved.then_some(&self.kept)
    }

    /// Whether it's a new design not yet given a name: it takes its
    /// file's when it's first saved.
    pub fn is_unnamed(&self) -> bool {
        self.unnamed
    }

    /// A design opened again as it was kept (see [`crate::relaunch`]):
    /// with its file, its folder and the file it's known by; and, where
    /// it had changes that weren't saved, what they're set against, so
    /// that they're unsaved still. Nothing of it is a change to go back
    /// over.
    pub fn reopened(design: Design, saved: Option<Design>, files: Files, unnamed: bool) -> Document {
        let mut document = Document::of(design);
        if let Some(saved) = saved {
            document.kept = saved;
            document.unsaved = true;
        }
        (document.file, document.folder, document.source) = files;
        document.unnamed = unnamed;
        document
    }

    /// Settles what's being tried out, as saving does: what's kept of it
    /// is what's there.
    pub fn settled(&mut self) -> &Document {
        self.settle();
        self
    }

    /// How many of the design's objects were worked out when its
    /// stitches last were, and how many were taken as they'd been
    /// worked out before (see [`plan::Memory`]).
    pub fn worked_out(&self) -> (usize, usize) {
        (self.memory.anew(), self.memory.taken())
    }

    /// Works the design's stitches out again, after it's changed. What
    /// was picked and is gone isn't picked any more.
    fn replan(&mut self) {
        (self.plan, self.parts) = plan::planned_with(&self.design, &mut self.memory);
        self.stats = self.plan.stats();
        self.threads = threads(&self.plan);
        self.flat = OnceCell::new();
        self.satin_paths = RefCell::default();
        self.own_lines = RefCell::default();
        self.numbered = OnceCell::new();
        self.jumps = jumps(&self.plan);
        self.events = self.plan.events();
        self.planned = planning();
        let design = &self.design;
        self.selection.retain(|id| design.object(*id).is_some());
        (self.picked_references).retain(|id| design.reference(*id).is_some());
        self.unsaved = self.design != self.kept;
    }

    /// Changes the design: one change, to go back over as one. What the
    /// change gives is handed on; where it gives nothing, nothing was
    /// changed, and the design is as it was.
    pub fn change<R>(&mut self, change: impl FnOnce(&mut Design) -> Option<R>) -> Option<R> {
        self.settle();
        let before = self.design.clone();
        match change(&mut self.design) {
            Some(done) => {
                // (The copies of what was changed are made of it again,
                // and a smart object picked is picked whole still.)
                self.design.follow(&before);
                self.keep_smart_picked(&before);
                self.spool_new(&before);
                self.history.record(before);
                self.changes += 1;
                self.replan();
                Some(done)
            }
            None => {
                self.design = before;
                None
            }
        }
    }

    /// From here on, until [`Document::end_together`], the changes made
    /// to the design are to be one: what a program working on it does
    /// in many steps. What's given is handed back to end it.
    pub fn begin_together(&mut self) -> Together {
        self.settle();
        Together {
            mark: self.history.mark(),
            before: self.design.clone(),
        }
    }

    /// Ends what [`Document::begin_together`] began. Kept, the changes
    /// made since are one change, to go back over as one; not kept,
    /// the design is as it was then, with nothing to go back over.
    /// Whether the design is any different from what it was then.
    pub fn end_together(&mut self, together: Together, keep: bool) -> bool {
        self.settle();
        let Together { mark, before } = together;
        if self.design == before {
            self.history.forget_since(mark);
            return false;
        }
        if keep {
            if !self.history.join_since(mark, before.clone()) {
                // (Gone back over on the way: still one, from here.)
                self.history.record(before);
            }
            return true;
        }
        self.history.forget_since(mark);
        let view = self.design.view.clone();
        self.design = before;
        self.design.view = view;
        self.changes += 1;
        self.replan();
        false
    }

    /// Tries a change out, to be seen before it's kept: made over and
    /// over while something is dragged, each time to the design as it
    /// was before the first, so nothing drifts. It's one change to go
    /// back over, once it's settled ([`Document::settle`]).
    pub fn try_out(&mut self, change: impl FnOnce(&mut Design)) {
        let from = self.trying.get_or_insert_with(|| self.design.clone());
        let mut tried = from.clone();
        change(&mut tried);
        tried.follow(from);
        if tried != self.design {
            let before = std::mem::replace(&mut self.design, tried);
            self.keep_smart_picked(&before);
            self.replan();
        }
    }

    /// What was tried out is kept: one change. False, where nothing was
    /// being tried, or the design is as it was before.
    pub fn settle(&mut self) -> bool {
        match self.trying.take() {
            Some(before) if before != self.design => {
                self.history.record(before);
                true
            }
            _ => false,
        }
    }

    /// What was being tried out is given up (since 0.4.1): the design is
    /// as it was before the first try, with nothing of the try to go
    /// back over, and what had been gone back over is still there to
    /// make again. (How the design is shown stays as it is.) False,
    /// where nothing was being tried, or the design is as it was before.
    pub fn give_up(&mut self) -> bool {
        let Some(mut before) = self.trying.take() else {
            return false;
        };
        before.view = self.design.view.clone();
        if before == self.design {
            return false;
        }
        let smart = self.smart_before();
        self.design = before;
        self.keep_smart_picked_from(smart);
        self.replan();
        true
    }

    /// A slider was pressed (since 0.4.1): the first, it may be, of two
    /// clicks that put it back where it comes set. Told after whatever
    /// the press did was tried out, and before it's settled.
    pub fn slider_pressed(&mut self) {
        self.slider_pressed = Some(self.history.mark());
    }

    /// Two clicks put a slider back where it comes set (since 0.4.1):
    /// told once whoever has the slider has done with both. The first
    /// click set it where it landed, as any click does, and the second
    /// where it comes set, which is two changes to go back over where
    /// each was settled as it was let go of: they're made one, from the
    /// design as it was before the first click. Where the slider was
    /// set there already before the first (`as_it_was`), the design is
    /// put back as it was then, with nothing of either to go back over.
    /// Nothing is done where the changes since the press aren't the two
    /// clicks' (none, as in a tool's bar, or what's still being tried
    /// out, which is settled as one by whoever tries it).
    pub fn slider_put_back(&mut self, as_it_was: bool) {
        let Some(mark) = self.slider_pressed.take() else {
            return;
        };
        let made = self.history.mark().saturating_sub(mark);
        if self.trying.is_some() || !(1..=2).contains(&made) {
            return;
        }
        if as_it_was {
            for _ in 0..made {
                self.undo();
            }
            self.history.forget_since(mark);
            return;
        }
        let mut before = self.design.clone();
        for _ in 0..made {
            self.history.undo(&mut before);
        }
        self.history.forget_since(mark);
        before.view = self.design.view.clone();
        if before != self.design {
            self.history.record(before);
        }
    }

    /// How many changes there have been to the design: each one made
    /// whole, gone back over or made again, whoever made it. (One that's
    /// only being tried out isn't among them.) Whatever holds something
    /// of the design as it was, to drag it by, lets go when there's been
    /// another.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    /// Whether there's a change to go back over, and one gone back over
    /// to make again.
    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Goes back over the last change. False, with none to go back over.
    /// (How the design is shown isn't a change to go back over: it stays
    /// as it is.)
    pub fn undo(&mut self) -> bool {
        self.settle();
        let view = self.design.view.clone();
        let smart = self.smart_before();
        let undone = self.history.undo(&mut self.design);
        if undone {
            self.changes += 1;
            self.design.view = view;
            self.keep_smart_picked_from(smart);
            self.replan();
        }
        undone
    }

    /// Makes the change last gone back over again.
    pub fn redo(&mut self) -> bool {
        self.settle();
        let view = self.design.view.clone();
        let smart = self.smart_before();
        let redone = self.history.redo(&mut self.design);
        if redone {
            self.changes += 1;
            self.design.view = view;
            self.keep_smart_picked_from(smart);
            self.replan();
        }
        redone
    }

    /// Which working out of the design's stitches the ones there are
    /// come from: to tell whether they're the ones last looked at.
    pub fn planned(&self) -> u64 {
        self.planned
    }

    /// Whether a grid is ruled on the cloth.
    pub fn has_grid(&self) -> bool {
        self.design.view.grid != Some(0.0)
    }

    /// Takes the grid off the cloth, or rules it again as far apart as
    /// it was. It's kept with the design, and isn't a change to go back
    /// over.
    pub fn toggle_grid(&mut self) {
        if self.has_grid() {
            self.grid_shown = self.design.view.grid;
            self.design.view.grid = Some(0.0);
        } else {
            self.design.view.grid = self.grid_shown.take();
        }
        self.unsaved = self.design != self.kept;
    }

    /// Shows the design on a cloth of another color; none, the app's
    /// own. What's sewn stays as it is, but for the thread that's
    /// blended with what it lies on.
    pub fn set_cloth(&mut self, cloth: Option<Color>) {
        if self.design.view.cloth != cloth {
            self.design.view.cloth = cloth;
            self.replan();
        }
    }

    /// Shows the design on a cloth of another weave; none, a cloth of
    /// its color and nothing more. What's sewn stays as it is.
    pub fn set_weave(&mut self, weave: Option<Weave>) {
        self.design.view.weave = weave;
        self.unsaved = self.design != self.kept;
    }

    /// Rules a guide across the cloth the design is shown on. As how
    /// the design is shown, it's kept with it and isn't a change to go
    /// back over.
    pub fn rule(&mut self, ruled: Ruled) {
        self.design.view.ruled.push(ruled);
        self.unsaved = self.design != self.kept;
    }

    /// One of the guides, put another way: elsewhere, or turned.
    pub fn rule_again(&mut self, which: usize, ruled: Ruled) {
        if let Some(was) = self.design.view.ruled.get_mut(which) {
            *was = ruled;
            self.unsaved = self.design != self.kept;
        }
    }

    /// Takes one of the guides away.
    pub fn unrule(&mut self, which: usize) {
        if which < self.design.view.ruled.len() {
            self.design.view.ruled.remove(which);
            self.unsaved = self.design != self.kept;
        }
    }

    /// Takes all the guides away.
    pub fn clear_ruled(&mut self) {
        self.design.view.ruled.clear();
        self.unsaved = self.design != self.kept;
    }

    /// What's likely to go wrong when the design is sewn, the most
    /// serious first: as last found, which may be a moment behind the
    /// design (see [`Document::is_checked`]).
    ///
    /// The ones the person asked not to be told of again aren't among
    /// them (see [`Document::ignored_issues`]).
    pub fn issues(&self) -> Vec<&Issue> {
        (self.issues.iter()).filter(|issue| !self.ignores(issue)).collect()
    }

    /// The issues found that aren't told of: each was ignored, of its
    /// kind about its object, however much of it there is now.
    pub fn ignored_issues(&self) -> Vec<&Issue> {
        (self.issues.iter()).filter(|issue| self.ignores(issue)).collect()
    }

    fn ignores(&self, issue: &Issue) -> bool {
        self.design.ignores(issue.object, issue.problem.kind())
    }

    /// Has an issue not told of again: one change, which the design's
    /// file keeps. False, of one that's ignored already.
    pub fn ignore_issue(&mut self, object: Option<ObjectId>, kind: &str) -> bool {
        self.change(|design| design.ignore_issue(object, kind).then_some(()))
            .is_some()
    }

    /// Has an ignored issue told of again: one change.
    pub fn restore_issue(&mut self, object: Option<ObjectId>, kind: &str) -> bool {
        self.change(|design| design.restore_issue(object, kind).then_some(()))
            .is_some()
    }

    /// Fills the slivers of cloth between a fill and the fills sewn
    /// before it (see [`Design::close_gaps`]): one change. False, where
    /// there's none to fill.
    pub fn close_gaps(&mut self, id: ObjectId) -> bool {
        self.change(|design| design.close_gaps(id).then_some(())).is_some()
    }

    /// Whether the issues are those of the design as it is now.
    pub fn is_checked(&self) -> bool {
        self.checked == Some(self.planned)
    }

    /// The issues found for a working out of the design's stitches:
    /// kept, if it's still the one there is.
    pub fn checked(&mut self, planned: u64, issues: Vec<Issue>) {
        if planned == self.planned {
            self.issues = issues;
            self.checked = Some(planned);
        }
    }

    /// The objects that are picked, in the order they're sewn.
    pub fn selection(&self) -> &[ObjectId] {
        &self.selection
    }

    /// Picks these objects, and nothing else: those of them there are.
    pub fn select(&mut self, ids: &[ObjectId]) {
        self.pick(ids, &[]);
    }

    /// The pictures laid on the cloth to draw over that are picked, in
    /// the order they lie.
    pub fn picked_references(&self) -> &[ReferenceId] {
        &self.picked_references
    }

    /// Whether anything is picked: an object, or a picture to draw
    /// over.
    pub fn has_picked(&self) -> bool {
        !self.selection.is_empty() || !self.picked_references.is_empty()
    }

    /// Picks these objects and these pictures to draw over, and
    /// nothing else: those of them there are.
    pub fn pick(&mut self, ids: &[ObjectId], references: &[ReferenceId]) {
        self.selection = (self.design.objects.iter())
            .map(|object| object.id)
            .filter(|id| ids.contains(id))
            .collect();
        self.picked_references = (self.design.references.iter())
            .map(|reference| reference.id)
            .filter(|id| references.contains(id))
            .collect();
    }

    /// Whether what's picked is resized only whole, at its proportions:
    /// a picture to draw over is among it, which isn't stretched.
    pub fn keeps_proportions(&self) -> bool {
        !self.picked_references.is_empty()
    }

    /// Picks a picture to draw over with what's picked already; or,
    /// one that is, lets it go.
    pub fn toggle_reference_picked(&mut self, id: ReferenceId) {
        let mut picked = self.picked_references.clone();
        match picked.iter().position(|other| *other == id) {
            Some(at) => {
                picked.remove(at);
            }
            None => picked.push(id),
        }
        let objects = self.selection.clone();
        self.pick(&objects, &picked);
    }

    /// Picks an object with the ones picked already; or, one of them,
    /// lets it go.
    pub fn toggle_picked(&mut self, id: ObjectId) {
        let mut picked = self.selection.clone();
        match picked.iter().position(|other| *other == id) {
            Some(at) => {
                picked.remove(at);
            }
            None => picked.push(id),
        }
        let references = self.picked_references.clone();
        self.pick(&picked, &references);
    }

    /// Calls an object something else: one change. False, of no name,
    /// or the one it has.
    pub fn rename(&mut self, id: ObjectId, name: &str) -> bool {
        let name = name.trim();
        self.change(|design| {
            let object = (design.object_mut(id)).filter(|object| !name.is_empty() && object.name != name)?;
            object.name = name.to_string();
            Some(())
        })
        .is_some()
    }

    /// Takes an object off the cloth, or puts it back: one change. It
    /// stays in the design, and isn't sewn while it's off.
    pub fn set_hidden(&mut self, id: ObjectId, hidden: bool) -> bool {
        self.change(|design| {
            let object = design.object_mut(id).filter(|object| object.hidden != hidden)?;
            object.hidden = hidden;
            Some(())
        })
        .is_some()
    }

    /// What the thread does once an object is sewn, before the next;
    /// or, none, nothing said of it, and it's the plan's to choose: one
    /// change. (A cut said is a change from nothing said.)
    pub fn set_after(&mut self, id: ObjectId, after: Option<After>) -> bool {
        self.change(|design| {
            let object = design.object_mut(id).filter(|object| object.said_after() != after)?;
            match after {
                Some(after) => object.set_after(after),
                None => object.plan_after(),
            }
            Some(())
        })
        .is_some()
    }

    /// What the thread does after one of a lettering's letters, on its
    /// way to the next (none said: left to the planner again): one
    /// change, the lettering set again where it is for it. Letters are
    /// counted from none, as the engine counts them (see
    /// [`broidy_engine::text::letters`]). False, with the design as it
    /// was, of an object that isn't lettering or is locked, or where
    /// that's what its thread does there already.
    pub fn link_letter(&mut self, id: ObjectId, after: usize, how: Option<Link>) -> bool {
        self.change(|design| {
            let locked = design.object(id).is_none_or(|object| design.is_locked(object));
            let object = design.object_mut(id).filter(|_| !locked)?;
            let lettering = object.lettering.as_mut()?;
            (lettering.linked(after) != how).then_some(())?;
            lettering.link(after, how);
            // (Its place is found as the lettering is set: with no such
            // letter, or none after it, nothing came of it.)
            crate::lettering::reset(object).then_some(())?;
            (object.lettering.as_ref()?.linked(after) == how).then_some(())
        })
        .is_some()
    }

    /// Sews an object at another place in the order, counted from
    /// none: one change, where that's another order than there was.
    pub fn resequence(&mut self, id: ObjectId, to: usize) -> bool {
        self.change(|design| resequenced(design, id, to)).is_some()
    }

    /// Sews objects one after another, in the order they're named, just
    /// before another, or (before none) last: one change, where that's
    /// another order than there was. As [`Document::resequence_before`]
    /// does with one; refused where the one they'd go before is one of
    /// them.
    pub fn resequence_all_before(&mut self, ids: &[ObjectId], before: Option<ObjectId>) -> bool {
        if ids.is_empty() || before.is_some_and(|before| ids.contains(&before)) {
            return false;
        }
        self.change(|design| {
            let order = |design: &Design| {
                (design.objects.iter())
                    .map(|object| (object.id, object.layer))
                    .collect::<Vec<_>>()
            };
            let was = order(design);
            for &id in ids {
                let others = || design.objects.iter().filter(|object| object.id != id);
                let to = match before {
                    Some(before) => others().position(|object| object.id == before)?,
                    None => others().count(),
                };
                // (Where one of them is where it'd go already, the next
                // still goes after it.)
                resequenced(design, id, to);
            }
            (order(design) != was).then_some(())
        })
        .is_some()
    }

    /// Whether objects let go among the layers' rows would be in
    /// another group for it than they are.
    pub fn would_regroup(&self, ids: &[ObjectId], grouping: Grouping) -> bool {
        match grouping {
            Grouping::Kept => false,
            Grouping::Loose => self.design.would_regroup(ids, None),
            Grouping::In(group) => self.design.would_regroup(ids, Some(group)),
        }
    }

    /// Sews objects one after another just before another, or (before
    /// none) last, as [`Document::resequence_all_before`] does, and has
    /// them in the group they were let go in, or in none: the layers'
    /// rows, dragged. A group that's wholly among them goes whole. In a
    /// group, they're in the folder of the group's objects beside them.
    /// One change, where the order or a group is another than it was.
    pub fn resequence_all_grouped(&mut self, ids: &[ObjectId], before: Option<ObjectId>, grouping: Grouping) -> bool {
        if ids.is_empty() || before.is_some_and(|before| ids.contains(&before)) {
            return false;
        }
        self.change(|design| {
            let state = |design: &Design| {
                let objects: Vec<_> = (design.objects.iter())
                    .map(|object| (object.id, object.layer, object.group))
                    .collect();
                (objects, design.groups.clone())
            };
            let was = state(design);
            for &id in ids {
                let others = || design.objects.iter().filter(|object| object.id != id);
                let to = match before {
                    Some(before) => others().position(|object| object.id == before)?,
                    None => others().count(),
                };
                resequenced(design, id, to);
            }
            match grouping {
                Grouping::Kept => {}
                Grouping::Loose => {
                    design.regroup(ids, None);
                }
                Grouping::In(group) => {
                    design.regroup(ids, Some(group));
                    // (Sewn right before them or right after.)
                    let theirs = design.group_objects(group);
                    let places = || (design.objects.iter()).filter(|object| ids.contains(&object.id));
                    let at = |id: ObjectId| design.objects.iter().position(|object| object.id == id);
                    let first = places().next().and_then(|object| at(object.id));
                    let last = places().next_back().and_then(|object| at(object.id));
                    let beside = [first.and_then(|first| first.checked_sub(1)), last.map(|last| last + 1)];
                    let folder = (beside.into_iter().flatten())
                        .filter_map(|at| design.objects.get(at))
                        .find(|object| theirs.contains(&object.id))
                        .map(|object| object.layer);
                    if let Some(folder) = folder {
                        for id in ids {
                            if let Some(object) = design.object_mut(*id) {
                                object.layer = folder;
                            }
                        }
                        design.arrange();
                    }
                }
            }
            (state(design) != was).then_some(())
        })
        .is_some()
    }

    /// The objects named, and with each all it's grouped with: every
    /// object of the outermost group it's in. In the order they're
    /// sewn.
    pub fn with_their_groups(&self, ids: &[ObjectId]) -> Vec<ObjectId> {
        let design = &self.design;
        let groups: Vec<GroupId> = ids.iter().filter_map(|id| design.outermost_group(*id)).collect();
        (design.objects.iter())
            .filter(|object| {
                ids.contains(&object.id) || design.outermost_group(object.id).is_some_and(|of| groups.contains(&of))
            })
            .map(|object| object.id)
            .collect()
    }

    /// Picks objects as a click on the cloth does: each with all it's
    /// grouped with, and nothing else.
    pub fn select_whole(&mut self, ids: &[ObjectId]) {
        let whole = self.with_their_groups(ids);
        self.select(&whole);
    }

    /// Picks objects along with what's picked already, each with all
    /// it's grouped with: as a band drawn with Shift held does.
    pub fn select_whole_also(&mut self, ids: &[ObjectId]) {
        let mut picked = self.selection.clone();
        picked.extend(self.with_their_groups(ids));
        let references = self.picked_references.clone();
        self.pick(&picked, &references);
    }

    /// Picks an object, with all it's grouped with, along with what's
    /// picked already; or, where it's picked already, lets it and all
    /// it's grouped with go: as a click on it with Shift held does.
    /// Whether it's picked now.
    pub fn toggle_whole(&mut self, id: ObjectId) -> bool {
        let whole = self.with_their_groups(&[id]);
        let was = self.selection.contains(&id);
        let mut picked = self.selection.clone();
        picked.retain(|other| !whole.contains(other));
        if !was {
            picked.extend(whole);
        }
        let references = self.picked_references.clone();
        self.pick(&picked, &references);
        !was
    }

    /// The groups what's picked is in: the outermost of each, once.
    pub fn picked_groups(&self) -> Vec<GroupId> {
        let mut groups = Vec::new();
        for id in &self.selection {
            if let Some(group) = self.design.outermost_group(*id)
                && !groups.contains(&group)
            {
                groups.push(group);
            }
        }
        groups
    }

    /// Whether what's picked can be made a group: two things or more,
    /// each an object in no group or a whole group.
    pub fn can_group(&self) -> bool {
        let loose = (self.selection.iter())
            .filter(|id| self.design.outermost_group(**id).is_none())
            .count();
        loose + self.picked_groups().len() >= 2
    }

    /// Whether something picked is in a group, to be let out of it.
    pub fn can_ungroup(&self) -> bool {
        !self.picked_groups().is_empty()
    }

    /// What a new group or folder is called: `word` and a number, past
    /// any still in use among `names`.
    fn named_next<'a>(word: &str, names: impl Iterator<Item = &'a str>) -> String {
        let taken = names
            .filter_map(|name| name.strip_prefix(word)?.trim().parse::<usize>().ok())
            .max()
            .unwrap_or(0);
        format!("{word} {}", taken + 1)
    }

    /// Makes one group of what's picked, called `word` and a number:
    /// picked, moved and turned as one from then on. One change. None,
    /// with less than two things picked.
    pub fn group_picked(&mut self, word: &str) -> Option<GroupId> {
        if !self.can_group() {
            return None;
        }
        let picked = self.with_their_groups(&self.selection.clone());
        let name = Document::named_next(word, self.design.groups.iter().map(|group| group.name.as_str()));
        let made = self.change(|design| design.group(&picked, name))?;
        self.select(&picked);
        Some(made)
    }

    /// Makes a copy of what's picked for each of `steps`, moved, turned
    /// or turned over by it (the Repeat tool's: see the engine's
    /// `layout`), sewn right after what they're of, copy by copy: one
    /// change. They're in one group with what they're of, called `word`
    /// and a number, where they aren't in one already (copies of a
    /// group are in it), and all of them are what's picked. False, with
    /// nothing picked or no steps.
    pub fn repeat_selection(&mut self, steps: &[Transform], word: &str) -> bool {
        let own = self.with_their_groups(&self.selection.clone());
        if own.is_empty() || steps.is_empty() {
            return false;
        }
        let name = Document::named_next(word, self.design.groups.iter().map(|group| group.name.as_str()));
        let all = self.change(|design| {
            let copies = design.repeated(&own, steps);
            if copies.is_empty() {
                return None;
            }
            let all: Vec<ObjectId> = own.iter().chain(&copies).copied().collect();
            let outer = design.outermost_group(all[0]);
            if outer.is_none() || all.iter().any(|id| design.outermost_group(*id) != outer) {
                design.group(&all, name);
            }
            Some(all)
        });
        match all {
            Some(all) => {
                self.select(&all);
                true
            }
            None => false,
        }
    }

    /// What's picked, where it's objects and the reflections of them
    /// the Repeat tool made (see [`layout::mirrored`]) and nothing
    /// else: each reflection with what takes its object to it, the box
    /// the objects' thread is in, which way they were reflected, and
    /// how far from them.
    fn picked_reflection(&self) -> Option<Reflected> {
        let picked = self.with_their_groups(&self.selection);
        let follows = |object: &Object| object.copy_of.filter(|copy| picked.contains(&copy.of));
        let among = || (self.design.objects.iter()).filter(|object| picked.contains(&object.id));
        let own: Vec<ObjectId> = (among().filter(|object| follows(object).is_none()))
            .map(|object| object.id)
            .collect();
        let copies: Vec<(ObjectId, Transform)> = among()
            .filter_map(|object| Some((object.id, follows(object)?.by)))
            .collect();
        // The ways they're turned over, each once: every object has
        // one of each.
        let near = |a: &Transform, b: &Transform| {
            let (a, b): ([f64; 6], [f64; 6]) = ((*a).into(), (*b).into());
            a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 1e-6)
        };
        let mut steps: Vec<Transform> = Vec::new();
        for (_, by) in &copies {
            if !steps.iter().any(|step| near(step, by)) {
                steps.push(*by);
            }
        }
        if own.is_empty() || copies.is_empty() || copies.len() != steps.len() * own.len() {
            return None;
        }
        let round = self.plan.extent_of(&own);
        let (way, apart) = layout::reflection(round, &steps)?;
        Some(Reflected {
            copies,
            round,
            way,
            apart,
        })
    }

    /// How far what's picked is from its reflections, and which way
    /// they were made, where it's objects with their reflections (see
    /// [`Document::set_reflection`]).
    pub fn reflection(&self) -> Option<(Mirror, f64)> {
        self.picked_reflection().map(|found| (found.way, found.apart))
    }

    /// Sets how far what's picked is from its reflections, where it's
    /// objects with the reflections of them the Repeat tool made: they
    /// are moved, and the objects stay. Tried out, to be settled
    /// ([`Document::settle`]) once it's set: one change. False, where
    /// what's picked isn't that.
    pub fn set_reflection(&mut self, apart: f64) -> bool {
        let Some(found) = self.picked_reflection() else {
            return false;
        };
        let to = layout::mirrored(found.round, found.way, apart.max(0.0));
        // (Each goes from where it is to where the reflection that's
        // turned over as it is would be.)
        let over = |by: &Transform| (by.a < 0.0, by.d < 0.0);
        let moves: Vec<(ObjectId, Transform)> = (found.copies.iter())
            .filter_map(|(id, by)| {
                let there = to.iter().find(|step| over(step) == over(by))?;
                Some((*id, by.inverse()?.then(*there)))
            })
            .collect();
        self.try_out(|design| {
            for (id, by) in &moves {
                if let Some(object) = design.object_mut(*id) {
                    object.transform(*by);
                }
            }
        });
        true
    }

    /// Lets what's picked out of its groups, the outermost of each:
    /// what they held is loose again, and still picked. One change.
    pub fn ungroup_picked(&mut self) -> bool {
        let groups = self.picked_groups();
        let picked = self.with_their_groups(&self.selection.clone());
        let done = (self.change(|design| {
            let undone = groups.iter().filter(|group| design.ungroup(**group)).count();
            (undone > 0).then_some(())
        }))
        .is_some();
        if done {
            self.select(&picked);
        }
        done
    }

    /// Whether something picked is lettering, to make outlines of.
    pub fn can_create_outlines(&self) -> bool {
        (self.selection.iter())
            .filter_map(|id| self.design.object(*id))
            .any(|object| object.lettering.is_some())
    }

    /// Makes the lettering picked shapes like any other: each is taken
    /// apart into its letters, a letter (with its hole, its dot, its
    /// accent) an object of its own, in a group by the words' name, to
    /// be reshaped by its nodes, cut and joined as shapes are, and no
    /// longer set from its words (nor in need of their font). All the
    /// letters are picked. Each keeps its own letter
    /// ([`Document::restore_lettering_picked`]). Lettering in a font
    /// that isn't here can't be told letter from letter: it's made the
    /// one shape, its words kept whole. One change.
    pub fn create_outlines_picked(&mut self) -> bool {
        let picked = self.selection.clone();
        let made = self.change(|design| {
            let mut now = Vec::new();
            let mut made = false;
            for id in &picked {
                match broidy_engine::text::letters_apart(design, *id, fonts()) {
                    Ok(letters) if !letters.is_empty() => {
                        now.extend(letters);
                        made = true;
                    }
                    Ok(_) => now.push(*id),
                    Err(_) => {
                        made |= design.object_mut(*id).is_some_and(|object| object.create_outlines());
                        now.push(*id);
                    }
                }
            }
            made.then_some(now)
        });
        match made {
            Some(now) => {
                self.select(&now);
                true
            }
            None => false,
        }
    }

    /// Whether something picked is sewn in satin with more than one
    /// column found in it: a letter, say, to split into them.
    pub fn can_split_columns(&self) -> bool {
        self.selection.iter().any(|id| splits(&self.design, *id))
    }

    /// Splits each satin picked into the columns found in it (see
    /// [`Design::break_into_columns`]): each column an object, in a
    /// group by the satin's name, in the order its parts were asked
    /// for, to be put in order among the layers, cut after, started
    /// and ended on its own. One change, and the columns are what's
    /// picked, with what had none to split into. False, where nothing
    /// picked has.
    pub fn split_columns_picked(&mut self) -> bool {
        let picked = self.selection.clone();
        let made = self.change(|design| {
            let mut now = Vec::with_capacity(picked.len());
            let mut any = false;
            for &id in &picked {
                let columns = (splits(design, id).then(|| design.break_into_columns(id))).flatten();
                any |= columns.is_some();
                now.extend(columns.unwrap_or_else(|| vec![id]));
            }
            any.then_some(now)
        });
        match made {
            Some(now) => {
                self.select(&now);
                true
            }
            None => false,
        }
    }

    /// Whether something picked is a shape that was made of lettering
    /// (a letter of it, or the whole of it), in a font there is here:
    /// one whose words can be set again.
    pub fn can_restore_lettering(&self) -> bool {
        (self.selection.iter())
            .filter_map(|id| self.design.object(*id))
            .filter_map(|object| object.outlined.as_ref())
            .any(|words| fonts().has(&words.font))
    }

    /// Makes lettering again of the shapes picked that were made of
    /// lettering: each is set anew from its words (a letter from its
    /// own letter), where it now is, and what was done to the shape
    /// since is gone. One change.
    pub fn restore_lettering_picked(&mut self) -> bool {
        let picked = self.selection.clone();
        (self.change(|design| {
            let made = (picked.iter())
                .filter(|id| {
                    (design.object_mut(**id))
                        .is_some_and(|object| matches!(broidy_engine::text::restore(object, fonts()), Ok(true)))
                })
                .count();
            (made > 0).then_some(())
        }))
        .is_some()
    }

    /// Undoes one group: one change.
    pub fn ungroup(&mut self, group: GroupId) -> bool {
        self.change(|design| design.ungroup(group).then_some(())).is_some()
    }

    /// Calls a group something else: one change.
    pub fn rename_group(&mut self, group: GroupId, name: &str) -> bool {
        self.change(|design| {
            let info = (design.group_info_mut(group)).filter(|info| !name.is_empty() && info.name != name)?;
            info.name = name.to_string();
            Some(())
        })
        .is_some()
    }

    /// Takes everything in a group off the cloth, or puts it back; and
    /// locks it all where it is, or lets it go. One change each.
    pub fn set_group_hidden(&mut self, group: GroupId, hidden: bool) -> bool {
        self.change(|design| {
            let mut changed = false;
            for id in design.group_objects(group) {
                if let Some(object) = design.object_mut(id).filter(|object| object.hidden != hidden) {
                    (object.hidden, changed) = (hidden, true);
                }
            }
            changed.then_some(())
        })
        .is_some()
    }

    pub fn set_group_locked(&mut self, group: GroupId, locked: bool) -> bool {
        self.change(|design| {
            let mut changed = false;
            for id in design.group_objects(group) {
                if let Some(object) = design.object_mut(id).filter(|object| object.locked != locked) {
                    (object.locked, changed) = (locked, true);
                }
            }
            changed.then_some(())
        })
        .is_some()
    }

    /// A new folder, sewn after the others, called `word` and a
    /// number: what's picked that isn't locked goes into it. One
    /// change.
    pub fn add_folder(&mut self, word: &str) -> LayerId {
        let name = Document::named_next(word, self.design.layers.iter().map(|layer| layer.name.as_str()));
        let picked = self.selection.clone();
        (self.change(|design| {
            let folder = design.add_layer(name);
            for id in picked {
                if design.object(id).is_some_and(|object| !design.is_locked(object)) {
                    design.set_layer(id, Some(folder));
                }
            }
            Some(folder)
        }))
        .expect("a folder added is a change")
    }

    /// Calls a folder something else: one change.
    pub fn rename_folder(&mut self, folder: LayerId, name: &str) -> bool {
        self.change(|design| {
            let layer = (design.layer_mut(folder)).filter(|layer| !name.is_empty() && layer.name != name)?;
            layer.name = name.to_string();
            Some(())
        })
        .is_some()
    }

    /// Takes all that's in a folder off the cloth, or puts it back: one
    /// change. What's in it isn't sewn while it's off.
    pub fn set_folder_hidden(&mut self, folder: LayerId, hidden: bool) -> bool {
        self.change(|design| {
            let layer = design.layer_mut(folder).filter(|layer| layer.hidden != hidden)?;
            layer.hidden = hidden;
            Some(())
        })
        .is_some()
    }

    /// Locks all that's in a folder where it is, or lets it go: one
    /// change.
    pub fn set_folder_locked(&mut self, folder: LayerId, locked: bool) -> bool {
        self.change(|design| {
            let layer = design.layer_mut(folder).filter(|layer| layer.locked != locked)?;
            layer.locked = locked;
            Some(())
        })
        .is_some()
    }

    /// Takes a folder away and keeps what was in it, in no folder: one
    /// change.
    pub fn remove_folder(&mut self, folder: LayerId) -> bool {
        self.change(|design| design.merge_layer(folder, None).then_some(()))
            .is_some()
    }

    /// Takes a folder away with all that was in it: one change.
    pub fn delete_folder(&mut self, folder: LayerId) -> bool {
        self.change(|design| {
            design.layer(folder)?;
            design.remove_layer(folder);
            Some(())
        })
        .is_some()
    }

    /// Has a folder sewn later (`later`), after the one that came after
    /// it, or earlier: one change, where there's another to pass.
    pub fn move_folder(&mut self, folder: LayerId, later: bool) -> bool {
        self.change(|design| {
            let at = design.layers.iter().position(|layer| layer.id == folder)?;
            let to = if later {
                (at + 1 < design.layers.len()).then_some(at + 1)?
            } else {
                at.checked_sub(1)?
            };
            design.move_layer(folder, to).then_some(())
        })
        .is_some()
    }

    /// Puts objects in a folder (or in none), after what's there: one
    /// change, where one of them wasn't there already. Locked ones
    /// stay where they are.
    pub fn move_to_folder(&mut self, ids: &[ObjectId], folder: Option<LayerId>) -> bool {
        self.change(|design| {
            let mut moved = false;
            for id in ids {
                let free =
                    (design.object(*id)).is_some_and(|object| object.layer != folder && !design.is_locked(object));
                moved |= free && design.set_layer(*id, folder);
            }
            moved.then_some(())
        })
        .is_some()
    }

    /// Locks an object where it is, or lets it go: one change.
    pub fn set_locked(&mut self, id: ObjectId, locked: bool) -> bool {
        self.change(|design| {
            let object = design.object_mut(id).filter(|object| object.locked != locked)?;
            object.locked = locked;
            Some(())
        })
        .is_some()
    }

    /// Locks what's picked where it is, each object as its lock in the
    /// Layers panel locks it: one change. False, with it all locked
    /// already.
    pub fn lock_picked(&mut self) -> bool {
        self.switch_on_picked(|object| &mut object.locked)
    }

    /// Takes what's picked off the cloth, each object as its eye in the
    /// Layers panel does: one change. It stays in the design, and isn't
    /// sewn while it's off. False, with it all off already.
    pub fn hide_picked(&mut self) -> bool {
        self.switch_on_picked(|object| &mut object.hidden)
    }

    /// Whether something picked isn't locked, to lock.
    pub fn can_lock_picked(&self) -> bool {
        self.any_picked(|object| !object.locked)
    }

    /// Whether something picked is on the cloth, to take off.
    pub fn can_hide_picked(&self) -> bool {
        self.any_picked(|object| !object.hidden)
    }

    /// Whether one of the objects picked is so.
    fn any_picked(&self, is: impl Fn(&Object) -> bool) -> bool {
        (self.selection.iter()).filter_map(|id| self.design.object(*id)).any(is)
    }

    /// Turns one of the switches each object picked has (its lock, its
    /// eye's) on: one change, where it was off of one of them.
    fn switch_on_picked(&mut self, switch: fn(&mut Object) -> &mut bool) -> bool {
        let picked = self.selection.clone();
        self.change(|design| {
            let mut changed = false;
            for id in &picked {
                if let Some(on) = design.object_mut(*id).map(switch).filter(|on| !**on) {
                    (*on, changed) = (true, true);
                }
            }
            changed.then_some(())
        })
        .is_some()
    }

    /// Sews what's picked elsewhere in the order, as it lies on the
    /// cloth, where what's sewn last is in front (see [`Stack`]): one
    /// change. Each object stays among its folder's, and what's picked
    /// keeps its own order. A step forward or back passes the next that
    /// isn't picked, or the one before: with the rest of its group, of
    /// one that isn't what's picked's own. False, where it's all where
    /// it would go already, or the order isn't the person's to change
    /// (sewn as a cap is).
    pub fn restack(&mut self, way: Stack) -> bool {
        if !self.can_restack(way) {
            return false;
        }
        let picked = self.selection.clone();
        self.change(|design| {
            let order = restacked(design, &picked, way);
            design.set_order(&order).then_some(())
        })
        .is_some()
    }

    /// Whether what's picked would be sewn elsewhere going that way.
    pub fn can_restack(&self, way: Stack) -> bool {
        let now = self.design.objects.iter().map(|object| object.id);
        self.design.settings.order_by_hand()
            && !self.selection.is_empty()
            && !restacked(&self.design, &self.selection, way).into_iter().eq(now)
    }

    /// The object a click at a place on the cloth picks, with `reach`
    /// mm to spare: the one in front of those with thread there.
    pub fn object_at(&self, at: Point, reach: f64) -> Option<ObjectId> {
        self.design.object_at(&self.plan, at, reach)
    }

    /// What a click at a place on the cloth takes to type words along,
    /// with `reach` mm to spare: something that was drawn whose line is
    /// there, and what the words stand on, from there along it (see
    /// [`Design::line_at`]).
    pub fn line_at(&self, at: Point, reach: f64) -> Option<(ObjectId, Baseline)> {
        self.design.line_at(at, reach)
    }

    /// Puts new words in the design in the place of what they were
    /// typed along, which is theirs from then on: one change. They're
    /// what's picked.
    pub fn add_along(&mut self, mut words: Object, line: ObjectId) -> ObjectId {
        if words.name.is_empty() {
            words.name = self.name_for(&words.stitch);
        }
        let id = (self.change(|design| {
            design.remove(line);
            Some(design.add(words))
        }))
        .expect("an object added is a change");
        self.select(&[id]);
        id
    }

    /// The objects with thread in a box drawn over the cloth.
    pub fn objects_within(&self, within: Rect) -> Vec<ObjectId> {
        self.design.objects_within(&self.plan, within)
    }

    /// The box round what's picked: what the picked objects sew, and
    /// the pictures to draw over picked with them that are on the
    /// cloth. None, with nothing picked, or nothing of it to see.
    pub fn extent(&self) -> Option<Rect> {
        let sewn = if self.selection.is_empty() {
            Rect::EMPTY
        } else {
            self.plan.extent_of(&self.selection)
        };
        let round = (self.design.references.iter())
            .filter(|reference| self.picked_references.contains(&reference.id) && !reference.hidden)
            .fold(sewn, |all, reference| all.union(reference.bounds()));
        (!round.is_empty()).then_some(round)
    }

    /// The thread of what's picked: the first of the picked objects'
    /// that isn't locked.
    pub fn thread_picked(&self) -> Option<Color> {
        (self.selection.iter())
            .filter_map(|id| self.design.object(*id))
            .find(|object| !self.design.is_locked(object))
            .map(|object| object.thread)
    }

    /// The thread in hand is this color, and this spool of a maker's
    /// chart, where it's one: what's made in that color from now on is
    /// known in the design as that spool.
    pub fn set_thread_in_hand(&mut self, color: Color, spool: Option<Spool>) {
        self.in_hand = spool.map(|spool| (color, spool));
    }

    /// What a change made that wasn't there `before`, in the color of
    /// the thread in hand and not said to be any spool, is the spool in
    /// hand: a stroke drawn, a shape added, words typed.
    fn spool_new(&mut self, before: &Design) {
        let Some((color, spool)) = &self.in_hand else {
            return;
        };
        let new = |object: &Object| object.thread == *color && object.spool.is_none();
        if !self.design.objects.iter().any(new) {
            return;
        }
        let were: std::collections::HashSet<ObjectId> = before.objects.iter().map(|object| object.id).collect();
        for object in (self.design.objects.iter_mut()).filter(|object| !were.contains(&object.id)) {
            if new(object) {
                object.spool = Some(spool.clone());
            }
        }
    }

    /// Sews what's picked in another thread, which is a spool of a
    /// maker's chart where it's said to be one: one change. False, with
    /// nothing picked that isn't that already.
    pub fn rethread(&mut self, thread: Color, spool: Option<Spool>) -> bool {
        let picked = self.selection.clone();
        self.change(|design| {
            let mut changed = false;
            for id in &picked {
                let locked = design.object(*id).is_none_or(|object| design.is_locked(object));
                if let Some(object) = design
                    .object_mut(*id)
                    .filter(|object| !locked && (object.thread != thread || object.spool != spool))
                {
                    object.thread = thread;
                    object.spool = spool.clone();
                    changed = true;
                }
            }
            changed.then_some(())
        })
        .is_some()
    }

    /// The objects picked that aren't locked: what's picked that can
    /// be changed, in the order it's sewn.
    fn free(&self) -> impl Iterator<Item = &Object> {
        (self.design.objects.iter())
            .filter(|object| self.selection.contains(&object.id) && !self.design.is_locked(object))
    }

    /// The kind of stitch what's picked is sewn in, as the engine names
    /// it, where it's all of one kind.
    pub fn selection_kind(&self) -> Option<&'static str> {
        let mut picked = (self.selection.iter()).filter_map(|id| self.design.object(*id));
        let kind = picked.next()?.stitch.kind();
        picked.all(|object| object.stitch.kind() == kind).then_some(kind)
    }

    /// Whether what's picked is all rings following the outline inward,
    /// which is the one kind in the Stitch panel (Contour) whether they
    /// cover the cloth or stand open: whether they're open, then, or
    /// nothing of that where some are and some aren't. None, with
    /// anything else picked, or nothing.
    pub fn selection_rings(&self) -> Option<Option<bool>> {
        let mut picked = (self.selection.iter()).filter_map(|id| self.design.object(*id));
        let first = picked.next()?.stitch.open_rings()?;
        let mut alike = true;
        for object in picked {
            alike &= object.stitch.open_rings()? == first;
        }
        Some(alike.then_some(first))
    }

    /// Has the rings picked stand open, or cover the cloth (see
    /// [`Stitch::with_rings`]): one change. They keep their names.
    /// False, where they're all so already.
    pub fn set_rings(&mut self, open: bool) -> bool {
        self.change_picked(|object| {
            if let Some(stitch) = object.stitch.with_rings(open) {
                object.stitch = stitch;
            }
        })
    }

    /// How what's picked is sewn, if it's all of one kind: the first of
    /// them that isn't locked speaks for them all.
    pub fn selection_sewn(&self) -> Option<&Object> {
        self.selection_kind()?;
        self.free().next()
    }

    /// The parts of an object that's sewn in more than one length of
    /// thread (a letter in satin: its columns), in the order they're
    /// sewn: what its order is set of ([`Object::order`]). None, of an
    /// object sewn in one.
    pub fn parts_of(&self, id: ObjectId) -> &[plan::Part] {
        let Some(from) = self.parts.iter().position(|part| part.object == id) else {
            return &[];
        };
        let own = self.parts[from..].iter().take_while(|part| part.object == id).count();
        &self.parts[from..from + own]
    }

    /// The one object picked, where it's picked alone, isn't locked and
    /// is on the cloth: the one a point where its sewing starts or ends
    /// is put for.
    pub fn lone_picked(&self) -> Option<&Object> {
        let [id] = self.selection[..] else {
            return None;
        };
        self.free().find(|object| object.id == id && !object.hidden)
    }

    /// Something picked is a photo: it isn't sewn as another kind.
    pub fn photo_picked(&self) -> bool {
        (self.selection.iter())
            .filter_map(|id| self.design.object(*id))
            .any(|object| matches!(object.stitch, Stitch::Photo(_)))
    }

    /// Sews what's picked as another kind of stitch, set as that kind
    /// usually is: one change. Each is named for what it is now, but
    /// for lettering, which is called what it says. False, where
    /// nothing of it can be.
    ///
    /// A spacing is kept through a time as couching, for as long as
    /// the design is open: what's couched again has the spacing it
    /// last had couched, and what's sewn again as the kind it was
    /// before the yarn has the spacing it had then.
    pub fn resew(&mut self, kind: &str) -> bool {
        let picked = self.selection.clone();
        let mut spacings = std::mem::take(&mut self.spacings);
        let done = self
            .change(|design| {
                let before: Vec<(ObjectId, &'static str, Option<f64>)> = (picked.iter())
                    .filter_map(|id| design.object(*id))
                    .map(|object| (object.id, object.stitch.kind(), spacing_kept(&object.stitch)))
                    .collect();
                let sewn = design.resew(&picked, kind);
                for (id, was, spacing) in before {
                    let Some(object) = design.object_mut(id).filter(|_| sewn.contains(&id)) else {
                        continue;
                    };
                    let kept = spacings.entry(id).or_default();
                    if let Stitch::Couching(yarn) = &mut object.stitch {
                        kept.before = Some((was, spacing));
                        yarn.spacing = kept.couched;
                    } else if was == "couching" {
                        kept.couched = spacing;
                        if let Some((before, Some(spacing))) = kept.before
                            && before == object.stitch.kind()
                        {
                            keep_spacing(&mut object.stitch, spacing);
                        }
                    }
                }
                rename(design, &sewn);
                (!sewn.is_empty()).then_some(())
            })
            .is_some();
        self.spacings = spacings;
        done
    }

    /// Changes each object picked that isn't locked, tried out: called
    /// over and over as a setting is, it's one change once it's settled
    /// ([`Document::settle`]).
    pub fn adjust_picked(&mut self, edit: impl Fn(&mut Object)) {
        let picked = self.selection.clone();
        self.try_out(|design| {
            edit_each(design, &picked, &edit);
        });
    }

    /// Changes each object picked that isn't locked: one change. False,
    /// where none of them is any different for it.
    pub fn change_picked(&mut self, edit: impl Fn(&mut Object)) -> bool {
        let picked = self.selection.clone();
        (self.change(|design| edit_each(design, &picked, &edit).then_some(()))).is_some()
    }

    /// Sews what's picked as is usual for its kind again: one change.
    pub fn reset_stitch(&mut self) -> bool {
        self.change_picked(|object| object.stitch = object.stitch.reset())
    }

    /// Whether what's picked is a drawing and the shapes to use it on
    /// as their motif (see [`Design::motif_pair`]).
    pub fn can_use_as_motif(&self) -> bool {
        self.design.motif_pair(&self.selection).is_some()
    }

    /// Use as Motif: the drawing picked becomes the motif of the shapes
    /// picked with it, which are sewn as motif fills, and goes. One
    /// change; the shapes stay picked, to set the motif's size and
    /// layout.
    pub fn use_as_motif(&mut self) -> bool {
        let picked = self.selection.clone();
        let made = self.change(|design| {
            let made = design.use_as_motif(&picked)?;
            let new: Vec<ObjectId> = made.iter().filter(|(_, new)| *new).map(|(id, _)| *id).collect();
            rename(design, &new);
            Some(made)
        });
        if let Some(made) = &made {
            let shapes: Vec<ObjectId> = made.iter().map(|(id, _)| *id).collect();
            self.select(&shapes);
        }
        made.is_some()
    }

    /// Whether all that's picked is sewn as a pattern fill: a pattern
    /// in a running stitch (a motif fill, a sashiko), or one worked
    /// into a fill.
    pub fn selection_patterned(&self) -> bool {
        let mut picked = (self.selection.iter()).filter_map(|id| self.design.object(*id));
        let all = picked.clone().all(|object| object.stitch.patterned().is_some());
        picked.next().is_some() && all
    }

    /// Sews what's picked as a pattern fill: what isn't one yet, with
    /// the pattern they start from (diamonds, in a running stitch).
    /// One change; each is named for what it is now. False, where
    /// nothing of it can be, or all of it is one already.
    pub fn pattern_fill(&mut self) -> bool {
        let Some(first) = patterns::named("diamonds") else {
            return false;
        };
        let plain: Vec<ObjectId> = (self.free())
            .filter(|object| object.stitch.patterned().is_none())
            .map(|object| object.id)
            .collect();
        self.set_pattern_of(&plain, first)
    }

    /// Sews what's picked with one of the engine's patterns, the way
    /// each is sewn now (in a running stitch, where it isn't a pattern
    /// fill yet): one change. Each that's another kind of stitch for
    /// it is named for what it is now.
    pub fn set_pattern(&mut self, pattern: &Pattern) -> bool {
        let picked = self.selection.clone();
        self.set_pattern_of(&picked, pattern)
    }

    fn set_pattern_of(&mut self, ids: &[ObjectId], pattern: &Pattern) -> bool {
        self.change(|design| {
            let made = design.set_pattern(ids, pattern);
            let new: Vec<ObjectId> = made.iter().filter(|(_, new)| *new).map(|(id, _)| *id).collect();
            rename(design, &new);
            (!made.is_empty()).then_some(())
        })
        .is_some()
    }

    /// Sews what's picked with one of the design's own patterns, as
    /// [`Document::set_pattern`] does with one of the engine's: one
    /// change.
    pub fn set_own_pattern(&mut self, name: &str) -> bool {
        let picked = self.selection.clone();
        self.change(|design| {
            let made = design.set_own_pattern(&picked, name);
            let new: Vec<ObjectId> = made.iter().filter(|(_, new)| *new).map(|(id, _)| *id).collect();
            rename(design, &new);
            (!made.is_empty()).then_some(())
        })
        .is_some()
    }

    /// Sews what's picked with a pattern kept for every design
    /// ([`crate::settings::Settings::patterns`]): taken among the
    /// design's own first, where it hasn't one called so (which is the
    /// one it's sewn with, where it has). One change.
    pub fn set_pattern_kept(&mut self, pattern: &OwnPattern) -> bool {
        let picked = self.selection.clone();
        self.change(|design| {
            design.pattern_targets(&picked)?;
            design.adopt_pattern(pattern);
            let made = design.set_own_pattern(&picked, &pattern.name);
            let new: Vec<ObjectId> = made.iter().filter(|(_, new)| *new).map(|(id, _)| *id).collect();
            rename(design, &new);
            (!made.is_empty()).then_some(())
        })
        .is_some()
    }

    /// Keeps a pattern among the design's own, under the name it's
    /// given: which may be another, where that one's taken. In place of
    /// the one called `was`, every object sewn with that one changes
    /// with it; with none, it's one more, and what's picked is sewn
    /// with it. One change.
    pub fn keep_pattern(&mut self, was: Option<&str>, pattern: OwnPattern) -> Option<String> {
        let picked = self.selection.clone();
        self.keep_pattern_for(was, pattern, &picked)
    }

    /// Keeps a pattern as [`Document::keep_pattern`] does, where it's
    /// one more, for `ids` to be sewn with: what was picked when it was
    /// begun, whatever is now.
    pub fn keep_pattern_for(&mut self, was: Option<&str>, pattern: OwnPattern, ids: &[ObjectId]) -> Option<String> {
        self.change(|design| Some(design.keep_pattern(was, pattern, ids)))
    }

    /// Takes a pattern from the design's own: what's sewn with it stays
    /// as it's sewn. One change.
    pub fn drop_pattern(&mut self, name: &str) -> bool {
        self.change(|design| design.drop_pattern(name).then_some(())).is_some()
    }

    /// Sews the pattern fills picked the other way: their patterns in a
    /// running stitch, or worked into a fill. One change; each is
    /// named for what it is now.
    pub fn set_pattern_mode(&mut self, mode: PatternMode) -> bool {
        let picked = self.selection.clone();
        self.change(|design| {
            let made = design.set_pattern_mode(&picked, mode);
            rename(design, &made);
            (!made.is_empty()).then_some(())
        })
        .is_some()
    }

    /// Sews what's picked as a plain fill: a fill with a pattern worked
    /// into it, without; anything else, as [`Document::resew`] has it.
    /// One change.
    pub fn plain_fill(&mut self) -> bool {
        let picked = self.selection.clone();
        self.change(|design| {
            let sewn = design.resew(&picked, "fill");
            rename(design, &sewn);
            let mut any = !sewn.is_empty();
            for &id in &picked {
                let free = design.object(id).is_some_and(|object| !design.is_locked(object));
                if let Some(Stitch::Fill(fill)) =
                    design.object_mut(id).filter(|_| free).map(|object| &mut object.stitch)
                {
                    any |= fill.texture.take().is_some();
                }
            }
            any.then_some(())
        })
        .is_some()
    }

    /// The fill whose rows are set on the cloth: the one object picked,
    /// if it's a fill (or a shape filled with yarn back and forth,
    /// whose rows are set as a fill's), and neither lettering, locked
    /// nor hidden.
    pub fn aimed_fill(&self) -> Option<&Object> {
        let [only] = self.selection[..] else {
            return None;
        };
        (self.design.object(only)).filter(|object| {
            object.has_rows()
                && object.lettering.is_none()
                && self.design.is_sewn(object)
                && !self.design.is_locked(object)
        })
    }

    /// The flow whose direction is set on the cloth: the one object
    /// picked, if it's a flow that guide lines or a point say the way
    /// of, and neither lettering, locked nor hidden.
    pub fn led_flow(&self) -> Option<&Object> {
        let [only] = self.selection[..] else {
            return None;
        };
        (self.design.object(only)).filter(|object| {
            matches!(&object.stitch, Stitch::Flow(flow) if flow.takes_guides() || flow.has_centre())
                && object.lettering.is_none()
                && self.design.is_sewn(object)
                && !self.design.is_locked(object)
        })
    }

    /// Changes what's picked: one change, to go back over as one. With
    /// no object picked, what's picked is pictures to draw over, which
    /// aren't sewn: the stitches are left as they are.
    fn change_whats_picked<R>(&mut self, change: impl FnOnce(&mut Design) -> Option<R>) -> Option<R> {
        if self.selection.is_empty() {
            self.change_references(change)
        } else {
            self.change(change)
        }
    }

    /// Moves, turns or resizes what's picked: one change.
    pub fn transform_selection(&mut self, by: Transform) -> bool {
        let (picked, pictures) = (self.selection.clone(), self.picked_references.clone());
        self.change_whats_picked(|design| {
            let mut changed = false;
            for id in &picked {
                let locked = design.object(*id).is_none_or(|object| design.is_locked(object));
                if let Some(object) = design.object_mut(*id).filter(|_| !locked) {
                    object.transform(by);
                    changed = true;
                }
            }
            let free = |reference: &&mut Reference| pictures.contains(&reference.id) && !reference.locked;
            for reference in design.references.iter_mut().filter(free) {
                reference.transform(by);
                changed = true;
            }
            changed.then_some(())
        })
        .is_some()
    }

    /// Takes what's picked out of the design: one change. What's locked
    /// stays. False, with nothing picked to take.
    pub fn delete_selection(&mut self) -> bool {
        let (picked, pictures) = (self.selection.clone(), self.picked_references.clone());
        if pictures.is_empty() {
            return self.delete(&picked);
        }
        self.change_whats_picked(|design| {
            let free =
                |design: &Design, id: ObjectId| design.object(id).is_some_and(|object| !design.is_locked(object));
            let gone = (picked.iter())
                .filter(|id| free(design, **id) && design.remove(**id).is_some())
                .count();
            // (A picture's file goes with it, where nothing else is
            // made from that.)
            let had = design.references.len();
            (design.references).retain(|reference| !pictures.contains(&reference.id) || reference.locked);
            let taken = had - design.references.len();
            if taken > 0 {
                design.drop_unused_images();
            }
            (gone + taken > 0).then_some(())
        })
        .is_some()
    }

    /// Takes objects out of the design: one change. What's locked
    /// stays. False, with none of them to take.
    pub fn delete(&mut self, picked: &[ObjectId]) -> bool {
        self.change(|design| {
            let free =
                |design: &Design, id: ObjectId| design.object(id).is_some_and(|object| !design.is_locked(object));
            let gone = (picked.iter())
                .filter(|id| free(design, **id) && design.remove(**id).is_some())
                .count();
            (gone > 0).then_some(())
        })
        .is_some()
    }

    /// Whether there's something picked to change: one of them that
    /// isn't locked. (A locked object can only be copied, and so can a
    /// locked picture.)
    pub fn can_change_selection(&self) -> bool {
        let object = (self.selection.iter())
            .filter_map(|id| self.design.object(*id))
            .any(|object| !self.design.is_locked(object));
        let picture = (self.picked_references.iter())
            .filter_map(|id| self.design.reference(*id))
            .any(|reference| !reference.locked);
        object || picture
    }

    /// Makes another of each object picked: one change. Each is sewn
    /// right after the one it's of, a little down and to the right, and
    /// the copies are what's picked, ready to be moved. A copy is called
    /// as a new object of its stitch is; lettering's, what it says.
    ///
    /// A picture to draw over that's picked is copied with them: laid
    /// right over the one it's of, as far aside, and called the same.
    pub fn copy_selection(&mut self) -> bool {
        let (picked, pictures) = (self.selection.clone(), self.picked_references.clone());
        self.copy_both(&picked, &pictures, Self::aside())
    }

    /// Makes another of each object picked and of each picture, as
    /// [`Document::copy_selection`] does, but laid where `by` takes the
    /// one it's of, in place of a little aside: one change, and the
    /// copies are what's picked. (The Rotate tool's copy, turned about
    /// its point.)
    pub fn copy_selection_by(&mut self, by: Transform) -> bool {
        let (picked, pictures) = (self.selection.clone(), self.picked_references.clone());
        self.copy_both(&picked, &pictures, by)
    }

    /// Makes another of each of these objects, as [`Document::copy_selection`]
    /// does of the ones picked: one change, and the copies are what's
    /// picked.
    pub fn copy(&mut self, picked: &[ObjectId]) -> bool {
        self.copy_both(picked, &[], Self::aside())
    }

    /// Where a copy is laid from the one it's of: a little down and to
    /// the right.
    fn aside() -> Transform {
        Transform::translate(pt(COPY_ASIDE, COPY_ASIDE))
    }

    /// Makes another of each of these objects and of each of these
    /// pictures to draw over, laid where `by` takes the one it's of: one
    /// change, and the copies are what's picked.
    fn copy_both(&mut self, picked: &[ObjectId], pictures: &[ReferenceId], by: Transform) -> bool {
        let change = |design: &mut Design| {
            let copies = design.copies(picked, Point::ZERO);
            for &id in &copies {
                if let Some(copy) = design.object_mut(id) {
                    copy.transform(by);
                }
                let Some(stitch) = (design.object(id))
                    .filter(|object| object.lettering.is_none())
                    .map(|object| object.stitch.clone())
                else {
                    continue;
                };
                let name = name_among(design, &stitch, Some(id));
                if let Some(copy) = design.object_mut(id) {
                    copy.name = name;
                }
            }
            let laid = design.reference_copies(pictures, Point::ZERO);
            for &id in &laid {
                if let Some(copy) = design.reference_mut(id) {
                    copy.transform(by);
                }
            }
            (!copies.is_empty() || !laid.is_empty()).then_some((copies, laid))
        };
        // (Pictures alone aren't sewn: the stitches are left as they are.)
        let copies = if picked.is_empty() {
            self.change_references(change)
        } else {
            self.change(change)
        };
        if let Some((copies, laid)) = &copies {
            self.pick(copies, laid);
        }
        copies.is_some()
    }

    /// Puts what's picked, together as it is, in the middle of the hoop:
    /// one change. False, where it's there already.
    pub fn center_selection(&mut self) -> bool {
        let (picked, pictures) = (self.selection.clone(), self.picked_references.clone());
        (self.change_whats_picked(|design| design.center_in_hoop_with(&picked, &pictures).then_some(()))).is_some()
    }

    /// Puts what's picked, together as it is, in the hoop's middle one
    /// way alone: left to right (`across`), no further up or down than
    /// it was, or top to bottom. One change. False, where it's there
    /// already.
    pub fn center_selection_along(&mut self, across: bool) -> bool {
        let (picked, pictures) = (self.selection.clone(), self.picked_references.clone());
        (self.change_whats_picked(|design| design.center_in_hoop_along(&picked, &pictures, across).then_some(())))
            .is_some()
    }

    /// Turns what's picked over, about the middle of the box round it
    /// all: left to right (`across`), or top to bottom. One change.
    pub fn flip_selection(&mut self, across: bool) -> bool {
        let (picked, pictures) = (self.selection.clone(), self.picked_references.clone());
        (self.change_whats_picked(|design| design.flip_with(&picked, &pictures, across).then_some(()))).is_some()
    }

    /// Turns what's picked by so many degrees, the way a clock's hands
    /// go (less than none, the other way): one change.
    pub fn turn_selection(&mut self, degrees: f64) -> bool {
        let (picked, pictures) = (self.selection.clone(), self.picked_references.clone());
        (self.change_whats_picked(|design| design.turn_with(&picked, &pictures, degrees).then_some(()))).is_some()
    }

    /// How far what's picked has been turned, degrees: the first of them
    /// that isn't locked speaks for them all (of the objects; with none
    /// picked, of the pictures to draw over).
    pub fn selection_angle(&self) -> Option<f64> {
        (self.design).angle_with(&self.selection, &self.picked_references)
    }

    /// Turns what's picked until it's turned `degrees` (as
    /// [`Document::selection_angle`] has it). An angle tried out: called
    /// over and over as one is chosen, it's one change once it's settled
    /// ([`Document::settle`]).
    pub fn turn_selection_to(&mut self, degrees: f64) {
        let (picked, pictures) = (self.selection.clone(), self.picked_references.clone());
        let turn = |design: &mut Design| {
            let from = design.angle_with(&picked, &pictures).unwrap_or(0.0);
            design.turn_with(&picked, &pictures, degrees - from);
        };
        if picked.is_empty() {
            self.try_out_references(turn);
        } else {
            self.try_out(turn);
        }
    }

    /// How far the corners of what's picked can be taken off, mm (see
    /// [`Design::corner_reach`]): of the outlines as they were before
    /// anything began to be tried out. None, where nothing picked has
    /// a corner to take off.
    pub fn corner_reach(&self, kind: Corner) -> Option<f64> {
        self.corner_reach_at(kind, &[])
    }

    /// How far the corners of what's picked at `at` can be taken off,
    /// mm, taken off together and no others (see
    /// [`Design::corner_reach_at`]): of the outlines as they were before
    /// anything began to be tried out. None said: of every corner, as
    /// [`Document::corner_reach`]. None, where nothing picked has a
    /// corner there to take off.
    pub fn corner_reach_at(&self, kind: Corner, at: &[Point]) -> Option<f64> {
        let design = self.trying.as_ref().unwrap_or(&self.design);
        design.corner_reach_at(&self.selection, kind, at)
    }

    /// The corners of what's picked that are rounded by hand, sharp
    /// and rounded, each with whose it is (see [`Design::corners_at`]):
    /// of the design as it's shown, a change being tried out and all.
    /// None of the parts of a smart object picked whole (since 0.3.16):
    /// it's set as itself, never a part by hand.
    pub fn corners(&self) -> Vec<(ObjectId, CornerAt)> {
        let whole = self.picked_whole_smart();
        if whole.is_empty() {
            return self.design.corners_at(&self.selection, CORNERS_MOST);
        }
        let ids: Vec<ObjectId> = (self.selection.iter())
            .filter(|id| !whole.contains(id))
            .copied()
            .collect();
        self.design.corners_at(&ids, CORNERS_MOST)
    }

    /// Rounds every corner of `ids` to `radius`, mm, by hand (see
    /// [`Design::round_by_hand`]). Tried out: called over and over as
    /// a ball in a corner is dragged, each time from the outlines as
    /// they were before the first, it's one change once it's settled
    /// ([`Document::settle`]).
    pub fn round_by_hand(&mut self, ids: &[ObjectId], radius: f64) {
        self.try_out(|design| {
            design.round_by_hand(ids, radius);
        });
    }

    /// Rounds the one corner of `id` at `at` to `radius`, mm, by hand,
    /// its others as they are (see [`Design::round_one_by_hand`]). Tried
    /// out as [`Document::round_by_hand`] is: one change once settled.
    pub fn round_one_by_hand(&mut self, id: ObjectId, at: Point, radius: f64) {
        self.try_out(|design| {
            design.round_one_by_hand(id, at, radius);
        });
    }

    /// The regular polygons and stars among what's picked, each as its
    /// outline is found to be (see [`Design::regulars`]): of the
    /// outlines as they were before anything began to be tried out.
    pub fn regulars(&self) -> Vec<(ObjectId, Regular)> {
        let design = self.trying.as_ref().unwrap_or(&self.design);
        design.regulars(&self.selection)
    }

    /// Makes the regular polygons and stars among what's picked again
    /// as `to` has them (see [`Design::reshape_regular`]). Tried out:
    /// called over and over as sides and points are set, each time
    /// from the outlines as they were before the first, it's one
    /// change once it's settled ([`Document::settle`]).
    pub fn reshape_regular_selection(&mut self, to: RegularTo) {
        let picked = self.selection.clone();
        self.try_out(|design| {
            design.reshape_regular(&picked, to);
        });
    }

    /// Takes the corners off what's picked, each by `radius`, mm, or as
    /// near it as its lines have the length for. Tried out: called
    /// over and over as a radius and a way are chosen, each time from
    /// the outlines as they were before the first, it's one change
    /// once it's settled ([`Document::settle`]).
    pub fn round_selection_to(&mut self, radius: f64, kind: Corner) {
        self.round_selection_at(radius, kind, &[]);
    }

    /// Takes the corners of what's picked at `at` off, and no others
    /// (see [`Design::round_corners_at`]); none said, every one, as
    /// [`Document::round_selection_to`]. Tried out as that is: one
    /// change once it's settled.
    pub fn round_selection_at(&mut self, radius: f64, kind: Corner, at: &[Point]) {
        let picked = self.selection.clone();
        self.try_out(|design| {
            design.round_corners_at(&picked, radius, kind, at);
        });
    }

    /// Whether a change is being tried out, and isn't yet kept.
    pub fn trying(&self) -> bool {
        self.trying.is_some()
    }

    /// How much room what's sized to the hoop leaves at each of its
    /// sides, mm.
    const FIT_SPARE: f64 = 2.0;
    /// How many times a size is tried before the nearest of them is
    /// kept, and how near the size asked for is near enough, mm.
    const SIZE_TRIES: usize = 4;
    const SIZE_NEAR: f64 = 0.02;

    /// Moves, turns or resizes what's picked, tried out: called over
    /// and over, each time from the design as it was before the first,
    /// it's one change once it's settled ([`Document::settle`]).
    fn try_transform_selection(&mut self, by: Transform) {
        let (picked, pictures) = (self.selection.clone(), self.picked_references.clone());
        let change = |design: &mut Design| {
            for id in &picked {
                let locked = design.object(*id).is_none_or(|object| design.is_locked(object));
                if let Some(object) = design.object_mut(*id).filter(|_| !locked) {
                    object.transform(by);
                }
            }
            let free = |reference: &&mut Reference| pictures.contains(&reference.id) && !reference.locked;
            for reference in design.references.iter_mut().filter(free) {
                reference.transform(by);
            }
        };
        if picked.is_empty() {
            self.try_out_references(change);
        } else {
            self.try_out(change);
        }
    }

    /// Moves what's picked `by` from where it was before the first of
    /// these, tried out: called again as the arrow keys go on moving
    /// it, it's one change once it's settled ([`Document::settle`]).
    pub fn try_move_selection(&mut self, by: Point) {
        self.try_transform_selection(Transform::translate(by));
    }

    /// Moves what's picked until a point of the box round it
    /// ([`Document::extent`]) is at `to`: its `held` one, of the nine
    /// there are. One change. False, where it's there already, or
    /// nothing picked can be moved.
    pub fn move_selection_to(&mut self, held: Spot, to: Point) -> bool {
        let Some(round) = self.extent() else {
            return false;
        };
        let by = to - held.of(round);
        by.length() > 1e-6 && self.transform_selection(Transform::translate(by))
    }

    /// Resizes what's picked until the box round it
    /// ([`Document::extent`]) is `long` mm across, or (`down`) from top
    /// to bottom, the `held` point of the box staying where it is.
    /// `whole`, the other way grows or shrinks as much, so what's picked
    /// keeps its proportions; with a picture to draw over picked, it
    /// always does. One change. False, where it's that size already, or
    /// nothing picked can be resized.
    ///
    /// What's sewn is worked out again at each size, and isn't the
    /// outline's size exactly (a fill is pulled in, a satin's width has
    /// its own say): so the size is tried a few times, each nearer, and
    /// the nearest is the one kept.
    pub fn size_selection(&mut self, down: bool, long: f64, whole: bool, held: Spot) -> bool {
        self.settle();
        let Some(round) = self.extent().filter(|_| self.can_change_selection()) else {
            return false;
        };
        let side = |round: Rect| if down { round.height() } else { round.width() };
        let was = side(round);
        if was < 1e-6 || long <= 0.0 || (long - was).abs() < 1e-6 {
            return false;
        }
        let whole = whole || self.keeps_proportions();
        let at = held.of(round);
        let by = |times: f64| {
            let (across, updown) = match (whole, down) {
                (true, _) => (times, times),
                (false, false) => (times, 1.0),
                (false, true) => (1.0, times),
            };
            Transform::scale(across, updown).about(at)
        };
        // Each size tried: so many times what it was, and how far off
        // that came out. (The next is where the last two say it should
        // be, were what's sewn to grow evenly.)
        let mut tried: Vec<(f64, f64)> = vec![(1.0, was)];
        let mut times = long / was;
        let mut best = (f64::INFINITY, times);
        for _ in 0..Self::SIZE_TRIES {
            self.try_transform_selection(by(times));
            let got = self.extent().map_or(was, side);
            let off = (got - long).abs();
            if off < best.0 {
                best = (off, times);
            }
            let (before, had) = tried[tried.len() - 1];
            tried.push((times, got));
            let grows = (got - had) / (times - before);
            if off < Self::SIZE_NEAR || !grows.is_finite() || grows < 1e-6 {
                break;
            }
            let next = (times + (long - got) / grows).clamp(times / 2.0, times * 2.0);
            if (next - times).abs() < 1e-9 {
                break;
            }
            times = next;
        }
        if best.1 != times {
            times = best.1;
            self.try_transform_selection(by(times));
        }
        // The point held is where it was: what's sewn may have grown a
        // little more one way than the other.
        if let Some(now) = self.extent() {
            let back = at - held.of(now);
            if back.length() > Self::SIZE_NEAR {
                self.try_transform_selection(Transform::translate(back).then_first(by(times)));
            }
        }
        self.settle()
    }

    /// Makes what's picked, together as it is, the size that just goes
    /// in the hoop, with 2 mm to spare at each side, and puts it in the
    /// hoop's middle: bigger or smaller, the same shape. One change.
    /// False, where it's that size and there already.
    pub fn fit_selection(&mut self) -> bool {
        let (picked, pictures) = (self.selection.clone(), self.picked_references.clone());
        let fit = |design: &mut Design| (design.fit_in_hoop_with(&picked, &pictures, Self::FIT_SPARE)).then_some(());
        self.change_whats_picked(fit).is_some()
    }

    /// The objects picked that others can be made from (see
    /// [`Document::combine_selection`]), from the back to the front:
    /// what covers cloth, and isn't lettering, a photo, hidden or
    /// locked.
    pub fn shapes_picked(&self) -> Vec<ObjectId> {
        self.design.shapes_of(&self.selection)
    }

    /// Makes the shapes picked into others, one of the engine's ten
    /// ways ([`Pathfinder`]): one change, and what's made is what's
    /// picked. A piece that's a new object is named as a new object of
    /// its stitch is, and so is each line an outline was cut into.
    /// False, with nothing changed, where there aren't the shapes for
    /// it, or nothing would be left of them.
    pub fn combine_selection(&mut self, how: Pathfinder) -> bool {
        let picked = self.selection.clone();
        let made = self.change(|design| {
            let made = design.pathfinder(&picked, how)?;
            let new: Vec<ObjectId> = (made.iter().copied())
                .filter(|id| how == Pathfinder::Outline || !picked.contains(id))
                .collect();
            rename(design, &new);
            Some(made)
        });
        if let Some(made) = &made {
            self.select(made);
        }
        made.is_some()
    }

    /// Sews a border round object `id` ([`Design::add_border`]): one
    /// change, the border named as a new object of its stitch is
    /// ("Border 2"), and picked. A border it has already is picked, not
    /// sewn again, and nothing changes. Its id; None, of an object
    /// there's no border to sew round.
    pub fn add_border(&mut self, id: ObjectId) -> Option<ObjectId> {
        let mut border = None;
        self.change(|design| {
            let had = design.objects.len();
            border = design.add_border(id);
            let sewn = border.filter(|_| design.objects.len() > had)?;
            rename(design, &[sewn]);
            Some(())
        });
        if let Some(border) = border {
            self.select(&[border]);
        }
        border
    }

    /// Makes others of the objects picked, as `remake` does of them:
    /// one change, and what it gives is what's picked. Whatever of it
    /// is a new object, or is sewn another way than it was, is named
    /// as a new object of its stitch is. False, with nothing changed,
    /// where `remake` gives nothing.
    fn remake_selection(&mut self, remake: impl FnOnce(&mut Design, &[ObjectId]) -> Option<Vec<ObjectId>>) -> bool {
        let picked = self.selection.clone();
        let made = self.change(|design| {
            let sewn = |design: &Design, id: ObjectId| design.object(id).map(|object| object.stitch.kind());
            let was: Vec<_> = picked.iter().map(|id| sewn(design, *id)).collect();
            let made = remake(design, &picked)?;
            let new: Vec<ObjectId> = (made.iter().copied())
                .filter(|id| match picked.iter().position(|other| other == id) {
                    Some(at) => was[at] != sewn(design, *id),
                    None => true,
                })
                .collect();
            rename(design, &new);
            Some(made)
        });
        if let Some(made) = &made {
            self.select(made);
        }
        made.is_some()
    }

    /// Cuts the shapes picked in pieces with the one in front of them,
    /// which is gone (see [`Design::cut_by_front`]): one change, and
    /// what's left is what's picked. False, where it cuts none of them.
    pub fn cut_selection_by_front(&mut self) -> bool {
        self.remake_selection(|design, picked| design.cut_by_front(picked))
    }

    /// Cuts the lines of what's picked with the outline of the shape
    /// in front, which is gone (see [`Design::cut_outlines`]): one
    /// change, and what's left is what's picked. False, where it
    /// crosses none of them.
    pub fn cut_selection_outlines(&mut self) -> bool {
        self.remake_selection(|design, picked| design.cut_outlines(picked))
    }

    /// Makes the objects picked one, drawn with the lines of them all
    /// (see [`Design::combine`]): one change, and the one made is
    /// what's picked. False, with fewer than two that can be.
    pub fn unite_selection_lines(&mut self) -> bool {
        self.remake_selection(|design, picked| design.combine(picked).map(|one| vec![one]))
    }

    /// Takes each object picked apart: piece by piece, its holes in
    /// each (`whole`, see [`Design::release`]), or line by line (see
    /// [`Design::break_lines`]). One change, and the pieces are what's
    /// picked, with what was all one already. False, where every one
    /// of them is.
    pub fn take_selection_apart(&mut self, whole: bool) -> bool {
        self.remake_selection(|design, picked| {
            let mut any = false;
            let mut made = Vec::with_capacity(picked.len());
            for &id in picked {
                let pieces = if whole {
                    design.release(id)
                } else {
                    design.break_lines(id)
                };
                any |= pieces.is_some();
                made.extend(pieces.unwrap_or_else(|| vec![id]));
            }
            any.then_some(made)
        })
    }

    /// Adds an object, to be sewn last: one change. It's named after
    /// its stitch where it has no name: the second satin is "Satin 2".
    pub fn add(&mut self, mut object: Object) -> ObjectId {
        if object.name.is_empty() {
            object.name = self.name_for(&object.stitch);
        }
        (self.change(|design| Some(design.add(object)))).expect("an object added is a change")
    }

    /// Adds objects that come together (a ready shape's), to be sewn
    /// last in the order they're given: one change. Each is named as
    /// one added alone is, and more than one are a group called `name`.
    pub fn add_together(&mut self, objects: Vec<Object>, name: &str) -> Vec<ObjectId> {
        (self.change(|design| {
            let ids: Vec<ObjectId> = (objects.into_iter())
                .map(|mut object| {
                    if object.name.is_empty() {
                        object.name = name_among(design, &object.stitch, None);
                    }
                    design.add(object)
                })
                .collect();
            if ids.len() > 1 {
                design.group(&ids, name);
            }
            (!ids.is_empty()).then_some(ids)
        }))
        .unwrap_or_default()
    }

    /// What's picked, as a drawing to put on the clipboard: a design of
    /// those objects alone, as the design's own file is written, so
    /// that pasted here they're all they were, and pasted in another
    /// program they're their shapes. None, with no object picked.
    pub fn copied(&self) -> Option<String> {
        if self.selection.is_empty() {
            return None;
        }
        Some(io::design_to_svg(&self.design.copied(&self.selection)))
    }

    /// Cuts what's picked: gives it as [`Document::copied`] does, and
    /// takes it out of the design, one change. What's locked is copied
    /// and stays. None, with no object picked.
    pub fn cut(&mut self) -> Option<String> {
        let copied = self.copied()?;
        let picked = self.selection.clone();
        self.delete(&picked);
        Some(copied)
    }

    /// Pastes what was copied of a design (see [`Document::copied`]),
    /// as the engine's [`Design::paste`] does: copies sewn last, where
    /// they were, or beside what they'd lie exactly over; all of them
    /// picked. One change. False, of a design with nothing in it.
    pub fn paste_copied(&mut self, copied: &Design) -> bool {
        self.paste_copied_at(copied, None)
    }

    /// Pastes what was copied of a design as [`Document::paste_copied`]
    /// does; with `at`, the middle of what's pasted there.
    fn paste_copied_at(&mut self, copied: &Design, at: Option<Point>) -> bool {
        // (A copy is sewn in the spool what it's a copy of is, not in
        // the one in hand.)
        let in_hand = self.in_hand.take();
        let pasted = self.change(|design| {
            let ids = design.paste(copied);
            if let Some(at) = at {
                put_middle_at(design, &ids, at);
            }
            (!ids.is_empty()).then_some(ids)
        });
        self.in_hand = in_hand;
        match pasted {
            Some(ids) => {
                self.select(&ids);
                true
            }
            None => false,
        }
    }

    /// Pastes what's on the clipboard, an SVG. What was copied of a
    /// design here (see [`Document::copied`]) is pasted as it was
    /// ([`Document::paste_copied`]), with nothing left out to say. A
    /// drawing copied in another program has its shapes
    /// added as the engine brings a drawing in ([`io::add_svg`]), sewn
    /// last, the middle of what's drawn at the middle of the hoop and at
    /// the size it was drawn, each called what the drawing calls it or
    /// as a new object of its stitch is, and all of them picked: one
    /// change. Gives what of the drawing was left out; or, with nothing
    /// changed, why none of it could be pasted.
    pub fn paste(&mut self, drawing: &[u8]) -> Result<Vec<String>, Refusal> {
        self.paste_at(drawing, None)
    }

    /// Pastes what's on the clipboard as [`Document::paste`] does; with
    /// `at`, a place on the cloth (mm from the hoop's middle), the middle
    /// of the box round all that's pasted is there, in the same change:
    /// the menu over the cloth's Paste, where it was opened.
    pub fn paste_at(&mut self, drawing: &[u8], at: Option<Point>) -> Result<Vec<String>, Refusal> {
        let options = SvgOptions {
            fonts: fonts().clone(),
            ..SvgOptions::default()
        };
        // What was copied of a design here is a design of its own: its
        // objects are pasted as they are.
        if io::is_design_svg(drawing)
            && let Ok((copied, _)) = io::design_from_svg(drawing, "", &options)
            && self.paste_copied_at(&copied, at)
        {
            return Ok(Vec::new());
        }
        let mut refused = Refusal::new();
        let pasted = self.change(|design| match io::add_svg(design, drawing, &options) {
            Ok((ids, notes)) => {
                if let Some(at) = at {
                    put_middle_at(design, &ids, at);
                }
                for &id in &ids {
                    let unnamed = design.object(id).filter(|object| object.name.is_empty());
                    let Some(stitch) = unnamed.map(|object| object.stitch.clone()) else {
                        continue;
                    };
                    let name = name_among(design, &stitch, Some(id));
                    if let Some(object) = design.object_mut(id) {
                        object.name = name;
                    }
                }
                Some((ids, notes))
            }
            Err(why) => {
                refused = why.to_string();
                None
            }
        });
        let (ids, notes) = pasted.ok_or(refused)?;
        self.select(&ids);
        Ok(notes)
    }

    /// Adds a file of which this was read (see [`read_for`]) to the
    /// design, as File › Import does. It's read as it's opened: a
    /// machine file in its threads, each the spool the file names it as
    /// (an EXP's from the list beside it), a drawing sewn as its shapes
    /// or Ink/Stitch's settings say. Its objects are added as what's
    /// pasted is ([`Design::paste`]): sewn last in the file's order,
    /// where the file has them in the hoop (a machine file's stitches
    /// and a drawing with their middle at the hoop's middle, a design
    /// where it lay in its own), beside anything they'd lie exactly
    /// over, each called what the file calls it or as a new object of
    /// its stitch is. More than one are a group by the file's name, the
    /// outermost: but for a file of several designs (a VP3), each of
    /// which is a group of its own, as it opens; and for those all in
    /// one group already, which they stay. One alone the file gives no
    /// name is called by the file's. All of it picked; one change, and
    /// the design's sizes and settings as they were. Gives what was left
    /// out of it, as opening it does, and the fonts its lettering is set
    /// in that the computer hasn't; or, with nothing changed, why it
    /// couldn't be added.
    pub fn import(
        &mut self,
        file: &Path,
        bytes: std::io::Result<Vec<u8>>,
    ) -> Result<(Vec<String>, Vec<String>), Refusal> {
        let (imported, kind, notes) = read_for(file, bytes, &[])?;
        let fonts = broidy_engine::text::missing(&imported, fonts());
        let name = stem(file);
        // (A machine file has groups only where it holds several designs.)
        let designs = kind == Kind::MachineFile && !imported.groups.is_empty();
        // (What comes is in the file's threads, not in the spool in hand.)
        let in_hand = self.in_hand.take();
        let added = self.change(|design| {
            let ids = design.paste(&imported);
            for &id in &ids {
                let unnamed = design.object(id).filter(|object| object.name.is_empty());
                let Some(stitch) = unnamed.map(|object| object.stitch.clone()) else {
                    continue;
                };
                let called = match ids.len() {
                    1 => name.clone(),
                    _ => name_among(design, &stitch, Some(id)),
                };
                if let Some(object) = design.object_mut(id) {
                    object.name = called;
                }
            }
            let outermost: Vec<Option<GroupId>> = ids.iter().map(|id| design.outermost_group(*id)).collect();
            let one_already = outermost.first().is_some_and(|first| first.is_some())
                && outermost.windows(2).all(|two| two[0] == two[1]);
            if ids.len() > 1 && !designs && !one_already {
                design.group(&ids, name.clone());
            }
            (!ids.is_empty()).then_some(ids)
        });
        self.in_hand = in_hand;
        let ids = added.ok_or_else(|| io::SvgError::Empty.to_string())?;
        self.select(&ids);
        Ok((notes, fonts))
    }

    /// What a new object sewn with `stitch` is called: numbered among
    /// its own kind, past any number still in use.
    pub fn name_for(&self, stitch: &Stitch) -> String {
        name_among(&self.design, stitch, None)
    }

    /// Changes the pictures laid on the cloth to draw over: one change,
    /// to go back over as one. They aren't sewn, so the stitches are
    /// left as they are. Where the change gives nothing, nothing was
    /// changed, and the design is as it was.
    fn change_references<R>(&mut self, change: impl FnOnce(&mut Design) -> Option<R>) -> Option<R> {
        self.settle();
        let before = self.design.clone();
        match change(&mut self.design) {
            Some(done) => {
                self.history.record(before);
                self.changes += 1;
                let design = &self.design;
                (self.picked_references).retain(|id| design.reference(*id).is_some());
                self.unsaved = self.design != self.kept;
                Some(done)
            }
            None => {
                self.design = before;
                None
            }
        }
    }

    /// Tries a change to the pictures laid on the cloth out, as
    /// [`Document::try_out`] does one to what's sewn: each time to the
    /// design as it was before the first, and one change once it's
    /// settled. The stitches are left as they are.
    fn try_out_references(&mut self, change: impl FnOnce(&mut Design)) {
        let from = self.trying.get_or_insert_with(|| self.design.clone());
        let mut tried = from.clone();
        change(&mut tried);
        if tried != self.design {
            self.design = tried;
            self.unsaved = self.design != self.kept;
        }
    }

    /// Lays a picture (a PNG, JPEG, BMP or GIF file's bytes) on the
    /// cloth to draw over, called `name`: in the middle of the hoop, as
    /// large as goes in it, under everything that's sewn and over the
    /// pictures there already. One change. It isn't sewn, and no
    /// machine file has it. A file that isn't a picture is refused.
    pub fn add_reference(&mut self, name: &str, file: Vec<u8>) -> Result<ReferenceId, Refusal> {
        let mut refused = None;
        let added = self.change_references(|design| {
            (design.add_reference_in_hoop(name, file, REFERENCE_SPARE))
                .map_err(|why| refused = Some(why.to_string()))
                .ok()
        });
        added.ok_or_else(|| refused.unwrap_or_default())
    }

    /// What a reference picture is called: its file's name, until it's
    /// called something else.
    pub fn reference_name(&self, id: ReferenceId) -> &str {
        self.design.reference_name(id)
    }

    /// Calls a reference picture something else: one change. False, of
    /// no name, or the one it has.
    pub fn rename_reference(&mut self, id: ReferenceId, name: &str) -> bool {
        (self.change_references(|design| design.rename_reference(id, name).then_some(()))).is_some()
    }

    /// Locks a reference picture where it lies, or lets it go: one
    /// change. Locked, it isn't picked on the cloth, nor moved, nor
    /// taken out.
    pub fn set_reference_locked(&mut self, id: ReferenceId, locked: bool) -> bool {
        self.change_references(|design| {
            let reference = (design.reference_mut(id)).filter(|reference| reference.locked != locked)?;
            reference.locked = locked;
            Some(())
        })
        .is_some()
    }

    /// Makes another of a reference picture, as [`Document::copy_selection`]
    /// does of one that's picked: one change, and the copy is what's
    /// picked.
    pub fn copy_reference(&mut self, id: ReferenceId) -> bool {
        self.copy_both(&[], &[id], Self::aside())
    }

    /// Lays a reference picture at another place among the reference
    /// pictures, counted from none, the one under the others first:
    /// one change, where that's another order than there was. They
    /// stay under everything that's sewn.
    pub fn move_reference(&mut self, id: ReferenceId, to: usize) -> bool {
        self.change_references(|design| {
            let order = |design: &Design| design.references.iter().map(|r| r.id).collect::<Vec<_>>();
            let before = order(design);
            (design.reorder_reference(id, to) && order(design) != before).then_some(())
        })
        .is_some()
    }

    /// The reference picture a click at a place on the cloth picks,
    /// where no object's thread is: the topmost that's shown there and
    /// isn't locked.
    pub fn reference_at(&self, at: Point) -> Option<ReferenceId> {
        self.design.reference_to_pick(at)
    }

    /// Takes a reference picture off the cloth, or puts it back: one
    /// change. It stays in the design.
    pub fn set_reference_hidden(&mut self, id: ReferenceId, hidden: bool) -> bool {
        self.change_references(|design| {
            let reference = (design.reference_mut(id)).filter(|reference| reference.hidden != hidden)?;
            reference.hidden = hidden;
            Some(())
        })
        .is_some()
    }

    /// Shows a reference picture more strongly or less, from 0 (not at
    /// all) to 1 (as it is). A strength tried out: called over and over
    /// as one is chosen, it's one change once it's settled
    /// ([`Document::settle`]).
    pub fn try_reference_strength(&mut self, id: ReferenceId, strength: f64) {
        if self.design.reference(id).is_none() {
            return;
        }
        self.trying.get_or_insert_with(|| self.design.clone());
        if let Some(reference) = self.design.reference_mut(id) {
            reference.set_strength(strength);
        }
        self.unsaved = self.design != self.kept;
    }

    /// Takes a reference picture out of the design, and its file with
    /// it where nothing else is made from that: one change. False, of
    /// one that isn't there.
    pub fn remove_reference(&mut self, id: ReferenceId) -> bool {
        self.change_references(|design| {
            design.remove_reference(id)?;
            design.drop_unused_images();
            Some(())
        })
        .is_some()
    }

    /// Opens a file: a design, a machine file, or a drawing to make a
    /// design of. With it comes what was left out in the reading.
    pub fn open(file: &Path) -> Result<(Document, Vec<String>), Refusal> {
        Document::open_as(file, std::fs::read(file))
    }

    /// Opens a file of which this was read (see [`read_as`]).
    pub fn open_as(file: &Path, bytes: std::io::Result<Vec<u8>>) -> Result<(Document, Vec<String>), Refusal> {
        Document::open_for(file, bytes, &[])
    }

    /// Opens a file of which this was read, for a machine with these
    /// hoops (see [`read_for`]).
    pub fn open_for(
        file: &Path,
        bytes: std::io::Result<Vec<u8>>,
        hoops: &[Hoop],
    ) -> Result<(Document, Vec<String>), Refusal> {
        let (design, kind, notes) = read_for(file, bytes, hoops)?;
        let mut document = Document::of(design);
        document.folder = file.parent().map(Path::to_path_buf);
        document.source = Some(file.to_path_buf());
        // Only a design is saved back where it came from: a machine file
        // and a drawing are left as they are.
        document.file = (kind == Kind::Design).then(|| file.to_path_buf());
        Ok((document, notes))
    }

    /// Saves the design to a file, which is its file from then on.
    pub fn save(&mut self, file: &Path) -> Result<(), Refusal> {
        self.settle();
        if self.unnamed || self.design.name.is_empty() {
            self.design.name = stem(file);
        }
        // (Whole or not at all: what was saved before is there until
        // this is.)
        crate::files::write_whole(file, io::design_to_svg(&self.design).as_bytes()).map_err(|e| e.to_string())?;
        self.kept = self.design.clone();
        self.unsaved = false;
        self.unnamed = false;
        self.file = Some(file.to_path_buf());
        self.folder = file.parent().map(Path::to_path_buf);
        self.source = Some(file.to_path_buf());
        Ok(())
    }

    /// The name to show: the file's, or the design's.
    pub fn title(&self) -> String {
        match &self.file {
            Some(file) => stem(file),
            None if self.design.name.is_empty() => crate::words::words().untitled.to_string(),
            None => self.design.name.clone(),
        }
    }

    /// The name Save as offers.
    pub fn file_name(&self) -> String {
        format!("{}.{DESIGN_EXTENSION}", self.title())
    }

    /// How long it takes to sew, in seconds, at [`SPEED`]. Nothing where
    /// there's nothing to sew.
    /// The objects that are sewn, each as a shape, in the order they're
    /// sewn: what's sewn later lies over what's sewn before.
    pub fn flat(&self) -> &[Flat] {
        (self.flat).get_or_init(|| self.design.sewn().map(flat).collect())
    }

    /// An object's own line: its path, as the nodes go along it,
    /// whatever is sewn of it, with the points it goes through (one
    /// that's where another is, a closed line's last on its first,
    /// once). Worked out once for a design as it's planned.
    pub fn own_line(&self, id: ObjectId) -> Rc<OwnLine> {
        if let Some(known) = self.own_lines.borrow().get(&id) {
            return known.clone();
        }
        let mut own = OwnLine {
            lines: Vec::new(),
            points: Vec::new(),
        };
        if let Some(object) = self.design.object(id) {
            for flat in object.path.flatten(FLATTEN_TOLERANCE) {
                own.lines.push((flat.points, flat.closed));
            }
            for line in &object.path.subpaths {
                let from = own.points.len();
                for at in [line.start].into_iter().chain(line.segments.iter().map(Segment::end)) {
                    if at.is_finite() && own.points[from..].iter().all(|other| other.distance(at) > 1e-6) {
                        own.points.push(at);
                    }
                }
            }
        }
        let own = Rc::new(own);
        self.own_lines.borrow_mut().insert(id, own.clone());
        own
    }

    /// The path of an object's satin: the columns it's sewn as, each
    /// with its sides and lines across it. None, of an object that's no
    /// satin, or one no columns are found in (which is sewn as a fill).
    /// Worked out once for a design as it's planned.
    pub fn satin_path(&self, id: ObjectId) -> Rc<Vec<ColumnShown>> {
        if let Some(known) = self.satin_paths.borrow().get(&id) {
            return known.clone();
        }
        let columns = match self.design.object(id) {
            Some(object) => match &object.stitch {
                Stitch::Satin(satin) => plan::satin_rails(object, satin).unwrap_or_default(),
                _ => Vec::new(),
            },
            None => Vec::new(),
        };
        let shown: Vec<ColumnShown> = (columns.into_iter())
            .map(|rails| ColumnShown {
                across: rails.across(ACROSS_EVERY),
                closed: rails.closed,
                sides: [rails.a, rails.b],
            })
            .collect();
        let shown = Rc::new(shown);
        self.satin_paths.borrow_mut().insert(id, shown.clone());
        shown
    }

    /// The objects that sew something, in the order they're sewn: each
    /// one's number in the sewing, as the Sequence panel counts them
    /// (from 1), and the middle of the box round its thread, mm from
    /// the hoop's middle.
    pub fn numbered(&self) -> &[(usize, [f32; 2])] {
        (self.numbered).get_or_init(|| {
            let mut round: HashMap<ObjectId, Rect> = HashMap::new();
            for thread in &self.threads {
                if let Some(object) = thread.object {
                    let all = round.entry(object).or_insert(thread.bounds);
                    *all = all.union(thread.bounds);
                }
            }
            (self.plan.sequence(&self.design).iter())
                .filter_map(|step| {
                    let middle = round.get(&step.object)?.center();
                    Some((step.number, [middle.x as f32, middle.y as f32]))
                })
                .collect()
        })
    }

    pub fn seconds(&self) -> Option<f64> {
        (self.stats.stitches > 0).then(|| self.stats.seconds(SPEED))
    }

    /// The threads in the order they're first sewn, each once.
    pub fn colors(&self) -> Vec<Color> {
        let mut colors: Vec<Color> = Vec::new();
        for color in &self.stats.colors {
            if !colors.contains(color) {
                colors.push(*color);
            }
        }
        colors
    }

    /// The lettering in hand: the one object picked, where it's
    /// lettering and isn't locked. It's what the Lettering panel sets.
    pub fn lettering_picked(&self) -> Option<&Object> {
        let [id] = self.selection.as_slice() else {
            return None;
        };
        (self.design.object(*id)).filter(|object| object.lettering.is_some() && !self.design.is_locked(object))
    }

    /// Puts the lettering in hand along something that was drawn: its
    /// letters stand on that outline where it lies (the first line of
    /// it), from where it starts, and what was drawn is gone from the
    /// design, the lettering in its place. One change. False, with the
    /// design as it was, where no lettering is in hand, or `line` is
    /// lettering itself, a photo, locked or hidden.
    pub fn put_lettering_along(&mut self, line: ObjectId) -> bool {
        let Some(words) = self.lettering_picked().map(|object| object.id) else {
            return false;
        };
        self.change(|design| {
            let drawn = (design.object(line)).filter(|object| {
                object.id != words
                    && object.lettering.is_none()
                    && !matches!(object.stitch, Stitch::Photo(_))
                    && design.is_sewn(object)
                    && !design.is_locked(object)
            })?;
            let path = drawn.path.clone();
            crate::lettering::put_along(design.object_mut(words)?, &path).then_some(())?;
            design.remove(line).map(|_| ())
        })
        .is_some()
    }

    /// Makes the design for a machine, or (none) for any: one change.
    /// Its hoop and its shortest stitch follow as the engine has them
    /// ([`Design::set_machine`]). False, where nothing is any different
    /// for it.
    pub fn set_machine(&mut self, machine: Option<&broidy_engine::machines::Machine>) -> bool {
        self.change(|design| {
            let was = (design.machine.clone(), design.hoop, design.settings);
            design.set_machine(machine);
            (was != (design.machine.clone(), design.hoop, design.settings)).then_some(())
        })
        .is_some()
    }

    /// Sews the design for another cloth: one change. What isn't set
    /// of an object is as that cloth usually has it, so the design is
    /// sewn again. False, of the cloth it's for already.
    pub fn set_fabric(&mut self, fabric: broidy_engine::model::Fabric) -> bool {
        self.change(|design| {
            (design.fabric != fabric).then_some(())?;
            design.fabric = fabric;
            Some(())
        })
        .is_some()
    }

    /// Holds the cloth in a hoop of another size, each side of it
    /// within [`HOOP_SIDES`]: one change. Nothing sewn is moved. False,
    /// of the size it has already.
    pub fn set_hoop(&mut self, hoop: broidy_engine::model::Hoop) -> bool {
        let side = |side: f64| side.clamp(*HOOP_SIDES.start(), *HOOP_SIDES.end());
        if !hoop.width.is_finite() || !hoop.height.is_finite() {
            return false;
        }
        let hoop = broidy_engine::model::Hoop::new(side(hoop.width), side(hoop.height));
        self.change(|design| {
            (!broidy_engine::machines::same_hoop(design.hoop, hoop)).then_some(())?;
            design.hoop = hoop;
            Some(())
        })
        .is_some()
    }

    /// Sets what holds for the whole design otherwise: one change, and
    /// the design is sewn again. False, where it's set so already.
    pub fn set_sewing(&mut self, set: impl FnOnce(&mut broidy_engine::model::Settings)) -> bool {
        self.change(|design| {
            let was = design.settings;
            set(&mut design.settings);
            (design.settings != was).then_some(())
        })
        .is_some()
    }

    /// Tries out a setting of the whole design, over and over while a
    /// slider is dragged: one change, once it's settled
    /// ([`Document::settle`]).
    pub fn try_sewing(&mut self, set: impl FnOnce(&mut broidy_engine::model::Settings)) {
        self.try_out(|design| set(&mut design.settings));
    }

    /// Sews an object just before another in the order, or (before
    /// none) last: one change, where that's another order than there
    /// was. The two are found by what they are, not by where they're
    /// listed: where the design isn't sewn in the order its objects are
    /// listed in, a row's place down the sequence isn't its object's
    /// place in the list.
    pub fn resequence_before(&mut self, id: ObjectId, before: Option<ObjectId>) -> bool {
        let others = || self.design.objects.iter().filter(|object| object.id != id);
        let to = match before {
            Some(before) if before == id => return false,
            Some(before) => match others().position(|object| object.id == before) {
                Some(to) => to,
                None => return false,
            },
            None => others().count(),
        };
        self.resequence(id, to)
    }
}

/// Sews an object at another place in the order, counted from none:
/// something, where that's another order than there was, or another
/// folder it's in.
fn resequenced(design: &mut Design, id: ObjectId, to: usize) -> Option<()> {
    let order = |design: &Design| design.objects.iter().map(|object| object.id).collect::<Vec<_>>();
    let before = order(design);
    // Put among a folder's objects, it's that folder's from then on;
    // among those in none, in none. (Between two folders, it stays in
    // its own where that's one of them.)
    let was = design.object(id)?.layer;
    let others: Vec<Option<LayerId>> = (design.objects.iter())
        .filter(|object| object.id != id)
        .map(|object| object.layer)
        .collect();
    let (earlier, later) = (to.checked_sub(1).and_then(|at| others.get(at)), others.get(to));
    let folder = match (earlier, later) {
        (Some(earlier), Some(later)) if earlier == later => *earlier,
        (earlier, later) if earlier == Some(&was) || later == Some(&was) => was,
        (_, Some(later)) => *later,
        (Some(earlier), None) => *earlier,
        (None, None) => was,
    };
    design.object_mut(id)?.layer = folder;
    (design.reorder(id, to) && (order(design) != before || folder != was)).then_some(())
}

/// Which way what's picked goes in the order it's sewn in, as it lies
/// on the cloth: what's sewn last is in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stack {
    /// Sewn last, in front of all the rest.
    ToFront,
    /// Sewn after the next.
    Forward,
    /// Sewn before the one before.
    Backward,
    /// Sewn first, at the back.
    ToBack,
}

/// The order the objects would be sewn in with `picked` gone `way` (see
/// [`Document::restack`]).
fn restacked(design: &Design, picked: &[ObjectId], way: Stack) -> Vec<ObjectId> {
    let mut order: Vec<ObjectId> = design.objects.iter().map(|object| object.id).collect();
    // (Which folder each is in, as the design keeps them: none first.)
    let folder = |id: ObjectId| {
        let layer = design.object(id).and_then(|object| object.layer);
        layer.and_then(|layer| design.layers.iter().position(|folder| folder.id == layer))
    };
    let is = |id: ObjectId| picked.contains(&id);
    // What one passes along with `other`, beside it: the rest of the
    // group `other` is in, where that isn't the group `id` is in.
    let with = |id: ObjectId, other: ObjectId, more: ObjectId| {
        let group = design
            .outermost_group(other)
            .filter(|group| design.outermost_group(id) != Some(*group));
        !is(more) && folder(more) == folder(other) && group.is_some() && design.outermost_group(more) == group
    };
    match way {
        Stack::ToFront => order.sort_by_key(|id| (folder(*id), is(*id))),
        Stack::ToBack => order.sort_by_key(|id| (folder(*id), !is(*id))),
        // (The one in front first, so what's picked keeps its order.)
        Stack::Forward => {
            for at in (0..order.len()).rev() {
                let id = order[at];
                let Some(&next) = order.get(at + 1) else {
                    continue;
                };
                if !is(id) || is(next) || folder(next) != folder(id) {
                    continue;
                }
                let mut last = at + 1;
                while order.get(last + 1).is_some_and(|more| with(id, next, *more)) {
                    last += 1;
                }
                order.remove(at);
                order.insert(last, id);
            }
        }
        Stack::Backward => {
            for at in 1..order.len() {
                let (id, before) = (order[at], order[at - 1]);
                if !is(id) || is(before) || folder(before) != folder(id) {
                    continue;
                }
                let mut first = at - 1;
                while first > 0 && with(id, before, order[first - 1]) {
                    first -= 1;
                }
                order.remove(at);
                order.insert(first, id);
            }
        }
    }
    order
}

/// Moves objects together so that the middle of the box round their
/// outlines is at `at`, mm from the hoop's middle.
fn put_middle_at(design: &mut Design, ids: &[ObjectId], at: Point) {
    let round = (ids.iter())
        .filter_map(|id| design.object(*id))
        .fold(Rect::EMPTY, |all, object| all.union(object.bounds()));
    if round.is_empty() {
        return;
    }
    let by = Transform::translate(at - round.center());
    for id in ids {
        if let Some(object) = design.object_mut(*id) {
            object.transform(by);
        }
    }
}

/// How short and how long a hoop's side can be, mm.
pub const HOOP_SIDES: std::ops::RangeInclusive<f64> = 10.0..=1000.0;

/// Changes each of `picked` that isn't locked. Whether any of them is
/// any different for it.
fn edit_each(design: &mut Design, picked: &[ObjectId], edit: &impl Fn(&mut Object)) -> bool {
    let mut changed = false;
    for id in picked {
        let locked = design.object(*id).is_none_or(|object| design.is_locked(object));
        if let Some(object) = design.object_mut(*id).filter(|_| !locked) {
            let before = object.clone();
            edit(object);
            changed |= *object != before;
        }
    }
    changed
}

/// Whether an object is a satin with more than one column found in it.
fn splits(design: &Design, id: ObjectId) -> bool {
    (design.object(id)).is_some_and(|object| matches!(object.stitch, Stitch::Satin(_))) && design.columns_in(id) > 1
}

/// Names each of `sewn` for the stitch it's sewn in now, as a new
/// object of that stitch is named; but for lettering, which is called
/// what it says.
fn rename(design: &mut Design, sewn: &[ObjectId]) {
    for &id in sewn {
        let Some(stitch) = (design.object(id))
            .filter(|object| object.lettering.is_none())
            .map(|object| object.stitch.clone())
        else {
            continue;
        };
        let name = name_among(design, &stitch, Some(id));
        if let Some(object) = design.object_mut(id) {
            object.name = name;
        }
    }
}

/// What a new object sewn with `stitch` is called among a design's:
/// numbered among its own kind, past any number still in use. `but` is
/// the object itself, where it's in the design already (a copy, still
/// called what it's a copy of).
pub(crate) fn name_among(design: &Design, stitch: &Stitch, but: Option<ObjectId>) -> String {
    let said = crate::words::words();
    let others = || design.objects.iter().filter(|object| Some(object.id) != but);
    let mut number = others().filter(|object| object.stitch.kind() == stitch.kind()).count() + 1;
    loop {
        let name = said.object_name(stitch.kind(), number);
        if !others().any(|object| object.name == name) {
            return name;
        }
        number += 1;
    }
}

/// An object as a shape, to draw: filled where its stitches cover what
/// its outline goes round, a line where they follow it.
pub fn flat(object: &Object) -> Flat {
    let place = |p: &Point| [p.x as f32, p.y as f32];
    let (corners, triangles, lines, bounds) = match object.as_drawn() {
        AsDrawn::Area(area) => {
            let (corners, triangles) = area.triangles();
            let edge = area.rings().map(|ring| (ring.iter().map(place).collect(), true));
            (
                corners.iter().map(place).collect(),
                triangles,
                edge.collect(),
                area.bounds(),
            )
        }
        AsDrawn::Lines(lines) => {
            let lines = (lines.iter().filter(|line| line.points.len() >= 2))
                .map(|line| (line.points.iter().map(place).collect(), line.closed));
            (Vec::new(), Vec::new(), lines.collect(), object.bounds())
        }
    };
    Flat {
        color: object.thread,
        object: object.id,
        corners,
        triangles,
        lines,
        bounds,
    }
}

/// A number for a working out of a design's stitches that none before
/// had.
fn planning() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Where a plan's needle goes without sewing, to draw.
fn jumps(plan: &StitchPlan) -> Vec<[[f32; 2]; 2]> {
    let place = |p: Point| [p.x as f32, p.y as f32];
    plan.jumps()
        .into_iter()
        .map(|(from, to)| [place(from), place(to)])
        .collect()
}

/// A plan's thread as it lies on the cloth: each run a line, and where
/// the needle is carried to the next without a cut, the thread between.
pub fn threads(plan: &StitchPlan) -> Vec<Thread> {
    let mut threads = Vec::new();
    let mut lay = |color: Color, object: Option<ObjectId>, points: Vec<[f32; 2]>, first: usize| {
        if points.len() < 2 {
            return;
        }
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in &points {
            low = [low[0].min(p[0]), low[1].min(p[1])];
            high = [high[0].max(p[0]), high[1].max(p[1])];
        }
        threads.push(Thread {
            color,
            points,
            bounds: Rect::new(
                broidy_engine::geom::pt(f64::from(low[0]), f64::from(low[1])),
                broidy_engine::geom::pt(f64::from(high[0]), f64::from(high[1])),
            ),
            object,
            first,
        });
    };
    let place = |p: &Point| [p.x as f32, p.y as f32];
    // How many needle points are sewn before the run.
    let mut sewn = 0;
    for block in &plan.blocks {
        let mut last = None;
        for run in &block.runs {
            let before = sewn;
            sewn += run.points.len();
            let carried_from = if run.carried { last } else { None };
            // (The point it's carried from is the one sewn just before.)
            let lead = usize::from(carried_from.is_some());
            last = run.points.last().copied().or(last);
            // A stretch for each object in the run, as far as the first
            // stitch of the next: where one object's thread goes on to
            // another's, it's the first one's.
            let mut starts: Vec<(usize, ObjectId)> = Vec::new();
            for span in &run.spans {
                if starts.last().is_none_or(|(_, object)| *object != span.object) && span.start < run.points.len() {
                    starts.push((span.start, span.object));
                }
            }
            if starts.is_empty() {
                let points = carried_from.iter().chain(&run.points).map(place).collect();
                lay(block.color, None, points, before - lead);
                continue;
            }
            for (k, (start, object)) in starts.iter().enumerate() {
                let end = (starts.get(k + 1)).map_or(run.points.len(), |(next, _)| next + 1);
                let from = if k == 0 { carried_from } else { None };
                let start = if k == 0 { 0 } else { *start };
                let points = from.iter().chain(&run.points[start..end]).map(place).collect();
                let lead = if k == 0 { lead } else { 0 };
                lay(block.color, Some(*object), points, before + start - lead);
            }
        }
    }
    threads
}

#[cfg(test)]
mod tests {
    use super::*;
    use broidy_engine::formats::{self, Format};
    use broidy_engine::geom::Path as Outline;
    use broidy_engine::model::{FillStitch, Lock, Object, RunStitch, Stitch};

    fn sample() -> Design {
        let mut design = Design::new("leaf");
        design.add(Object::new(
            Outline::line(pt(-20.0, 0.0), pt(20.0, 0.0)),
            Stitch::Run(RunStitch::default()),
            Color::rgb(46, 139, 87),
        ));
        design.add(Object::new(
            Outline::line(pt(-20.0, 10.0), pt(20.0, 10.0)),
            Stitch::Run(RunStitch::default()),
            Color::rgb(200, 16, 46),
        ));
        design
    }

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("broidy-desktop-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// A design of a square fill and a short line by it, and their ids.
    fn square_and_line() -> (Document, ObjectId, ObjectId) {
        let mut document = Document::new("t");
        let square = document.add(Object::new(
            Outline::rect(Rect::centered(pt(0.0, 0.0), 30.0, 30.0)),
            Stitch::Fill(FillStitch::default()),
            Color::rgb(27, 42, 73),
        ));
        let line = document.add(Object::new(
            Outline::line(pt(-30.0, -30.0), pt(-26.0, -28.0)),
            Stitch::Run(RunStitch::default()),
            Color::rgb(27, 42, 73),
        ));
        (document, square, line)
    }

    /// A picture as a BMP file's bytes: so many pixels across and
    /// down, red at its left going to blue at its right.
    fn picture(across: u32, down: u32) -> Vec<u8> {
        let row = (across as usize * 3).div_ceil(4) * 4;
        let mut file = b"BM".to_vec();
        file.extend_from_slice(&((54 + row * down as usize) as u32).to_le_bytes());
        file.extend_from_slice(&[0; 4]);
        file.extend_from_slice(&54u32.to_le_bytes());
        file.extend_from_slice(&40u32.to_le_bytes());
        file.extend_from_slice(&(across as i32).to_le_bytes());
        // (Less than nothing tall: its top row first.)
        file.extend_from_slice(&(-(down as i32)).to_le_bytes());
        file.extend_from_slice(&1u16.to_le_bytes());
        file.extend_from_slice(&24u16.to_le_bytes());
        file.extend_from_slice(&[0; 24]);
        for _ in 0..down {
            for x in 0..across {
                let along = (x * 255 / across.max(2).saturating_sub(1)) as u8;
                file.extend_from_slice(&[along, 0, 255 - along]);
            }
            file.resize(file.len() + row - across as usize * 3, 0);
        }
        file
    }

    #[test]
    fn a_picture_is_laid_on_the_cloth_to_draw_over_and_isnt_sewn() {
        let (mut document, ..) = square_and_line();
        let file = std::env::temp_dir().join(format!("broidy-reference-{}.svg", std::process::id()));
        document.save(&file).unwrap();
        let (sewn, planned) = (document.stats.stitches, document.planned());
        let steps = document.can_undo();
        // In the middle of the hoop, as large as goes in it with 5 to
        // spare: pale enough to draw over, called by its file's name.
        let id = document.add_reference("sketch", picture(8, 4)).unwrap();
        let laid = document.design.reference(id).unwrap().clone();
        let round = laid.bounds();
        assert!((round.width() - 90.0).abs() < 1e-9 && (round.height() - 45.0).abs() < 1e-9);
        assert!(round.center().length() < 1e-9);
        assert_eq!((laid.strength, laid.hidden), (0.5, false));
        assert_eq!(document.reference_name(id), "sketch");
        // It's a change to the design, and none to what's sewn: the
        // stitches are the ones there were.
        assert!(document.unsaved() && document.can_undo());
        assert_eq!((document.stats.stitches, document.planned()), (sewn, planned));
        assert_eq!(document.design.objects.len(), 2);
        // One change, to go back over: nothing of it is left then.
        assert!(document.undo());
        assert!(document.design.references.is_empty() && document.design.images.is_empty());
        assert!(!document.unsaved());
        assert_eq!(document.can_undo(), steps);
        assert!(document.redo());
        assert_eq!(document.design.reference(id), Some(&laid));

        // What isn't a picture is refused in words, and nothing changes.
        let before = document.design.clone();
        let refused = document.add_reference("notes", b"not a picture".to_vec()).unwrap_err();
        assert!(refused.contains("PNG"), "{refused}");
        assert_eq!(document.design, before);

        // Saved and opened again, it's there as it was.
        document.set_reference_hidden(id, true);
        document.try_reference_strength(id, 0.8);
        document.save(&file).unwrap();
        let (opened, notes) = Document::open(&file).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(opened.design.references, document.design.references);
        assert_eq!(opened.reference_name(id), "sketch");
        assert_eq!(
            (opened.design.references[0].strength, opened.design.references[0].hidden),
            (0.8, true)
        );
        assert_eq!(opened.stats.stitches, sewn);
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn a_reference_picture_is_shown_hidden_faded_and_taken_out_as_one_change_each() {
        let mut document = Document::new("t");
        let id = document.add_reference("sketch", picture(8, 4)).unwrap();
        let strength = |document: &Document| document.design.reference(id).map(|reference| reference.strength);
        let hidden = |document: &Document| document.design.reference(id).map(|reference| reference.hidden);

        // Off the cloth and back: a change each, and none where it's
        // there already.
        assert!(document.set_reference_hidden(id, true));
        assert!(!document.set_reference_hidden(id, true));
        assert_eq!(hidden(&document), Some(true));
        assert!(document.undo());
        assert_eq!(hidden(&document), Some(false));

        // How strongly it shows, tried out over and over: it's seen at
        // each, and it's one change once it's settled.
        for tried in [0.6, 0.75, 0.9] {
            document.try_reference_strength(id, tried);
            assert_eq!(strength(&document), Some(tried));
        }
        assert!(document.settle() && !document.settle());
        assert!(document.undo());
        assert_eq!(strength(&document), Some(0.5));
        assert!(document.redo());
        assert_eq!(strength(&document), Some(0.9));
        // No further than not at all, nor than as it is; and tried and
        // left as it was, it's no change.
        document.try_reference_strength(id, 7.0);
        assert_eq!(strength(&document), Some(1.0));
        assert!(document.settle());
        document.try_reference_strength(id, 0.2);
        document.try_reference_strength(id, 1.0);
        assert!(!document.settle());
        // What comes after settles it first.
        document.try_reference_strength(id, 0.3);
        assert!(document.set_reference_hidden(id, true));
        assert!(document.undo() && document.undo());
        assert_eq!((strength(&document), hidden(&document)), (Some(1.0), Some(false)));
        // (Of one that isn't there, nothing's tried.)
        document.try_reference_strength(ReferenceId(99), 0.1);
        assert!(!document.settle());

        // Taken out, it's gone with its file; and back, gone back over.
        assert!(document.remove_reference(id));
        assert!(document.design.references.is_empty() && document.design.images.is_empty());
        assert!(!document.remove_reference(id));
        assert!(document.undo());
        assert_eq!(strength(&document), Some(1.0));
        assert_eq!(document.design.images.len(), 1);
    }

    #[test]
    fn a_reference_picture_is_picked_and_changed_as_an_object_is() {
        let (mut document, square, _) = square_and_line();
        let id = document.add_reference("sketch", picture(8, 4)).unwrap();
        let (sewn, planned) = (document.stats.stitches, document.planned());
        let round = |document: &Document, id| document.design.reference(id).unwrap().bounds();
        let lie = |document: &Document| document.design.references.iter().map(|r| r.id).collect::<Vec<_>>();

        // Picked by itself: the box round what's picked is the box
        // round it, and it's resized only whole.
        assert!(!document.has_picked() && document.extent().is_none());
        document.pick(&[], &[id]);
        assert!(document.has_picked() && document.selection().is_empty());
        assert_eq!(document.picked_references(), [id]);
        assert_eq!(document.extent(), Some(round(&document, id)));
        assert!(document.can_change_selection() && document.keeps_proportions());

        // Moved: one change, and none to what's sewn. Gone back over,
        // it's where it was, and picked still.
        assert!(document.transform_selection(Transform::translate(pt(10.0, -4.0))));
        assert!((round(&document, id).center() - pt(10.0, -4.0)).length() < 1e-9);
        assert_eq!((document.stats.stitches, document.planned()), (sewn, planned));
        assert!(document.undo());
        assert!(round(&document, id).center().length() < 1e-9);
        assert_eq!(document.picked_references(), [id]);

        // Turned a quarter, it says so; turned to an angle, tried out
        // over and over, it's one change.
        let planned = document.planned();
        assert!(document.turn_selection(90.0));
        assert_eq!(document.selection_angle(), Some(90.0));
        assert!(
            (round(&document, id).width() - 45.0).abs() < 1e-9 && (round(&document, id).height() - 90.0).abs() < 1e-9
        );
        for angle in [100.0, 120.0, 135.0] {
            document.turn_selection_to(angle);
            assert_eq!(document.selection_angle(), Some(angle));
        }
        assert!(document.settle());
        assert_eq!((document.stats.stitches, document.planned()), (sewn, planned));
        assert!(document.undo());
        assert_eq!(document.selection_angle(), Some(90.0));
        assert!(document.undo());
        assert_eq!(document.selection_angle(), Some(0.0));

        // Into the middle of the hoop from where it was taken, and
        // turned over where it lies.
        assert!(!document.center_selection());
        assert!(document.transform_selection(Transform::translate(pt(-12.0, 7.0))));
        assert!(document.center_selection());
        assert!(round(&document, id).center().length() < 1e-9);
        let left = document.design.reference(id).unwrap().corners()[0];
        assert!(document.flip_selection(true));
        assert!((document.design.reference(id).unwrap().corners()[1] - left).length() < 1e-9);
        assert!(document.flip_selection(true));

        // An object picked lets it go; picked with one, the box is
        // round both, and both move as one change.
        document.select(&[square]);
        assert!(document.picked_references().is_empty() && !document.keeps_proportions());
        document.toggle_reference_picked(id);
        assert_eq!(
            (document.selection(), document.picked_references()),
            (&[square][..], &[id][..])
        );
        let planned = document.planned();
        let both = document.extent().unwrap();
        assert!(both.contains_rect(&round(&document, id)) && both.width() >= 90.0);
        let was = document.design.object(square).unwrap().bounds().center();
        assert!(document.transform_selection(Transform::translate(pt(3.0, 0.0))));
        assert!((document.design.object(square).unwrap().bounds().center() - was - pt(3.0, 0.0)).length() < 1e-9);
        assert!((round(&document, id).center() - pt(3.0, 0.0)).length() < 1e-9);
        assert_ne!(document.planned(), planned);
        assert!(document.undo());
        assert!(round(&document, id).center().length() < 1e-9);
        document.toggle_picked(square);
        assert_eq!(
            (document.selection(), document.picked_references()),
            (&[][..], &[id][..])
        );

        // Locked, it's neither moved nor taken out; it can be copied.
        assert!(document.set_reference_locked(id, true) && !document.set_reference_locked(id, true));
        assert!(!document.can_change_selection());
        assert!(!document.transform_selection(Transform::translate(pt(5.0, 5.0))));
        assert!(!document.turn_selection(90.0) && !document.flip_selection(false) && !document.delete_selection());
        assert!(document.reference_at(pt(0.0, 0.0)).is_none());
        // The copy lies right over it, a little down and to the right,
        // free, called the same; and it's what's picked.
        assert!(document.copy_selection());
        let copy = document.picked_references()[0];
        assert_eq!(lie(&document), [id, copy]);
        assert!((round(&document, copy).center() - pt(5.0, 5.0)).length() < 1e-9);
        assert!(!document.design.reference(copy).unwrap().locked);
        assert_eq!(
            (document.reference_name(copy), document.design.images.len()),
            ("sketch", 1)
        );
        assert_eq!(document.reference_at(pt(0.0, 0.0)), Some(copy));

        // Called something else: it alone, as one change.
        assert!(document.rename_reference(copy, " Tracing ") && !document.rename_reference(copy, "Tracing"));
        assert!(!document.rename_reference(copy, " "));
        assert_eq!(
            (document.reference_name(copy), document.reference_name(id)),
            ("Tracing", "sketch")
        );
        assert!(document.undo());
        assert_eq!(document.reference_name(copy), "sketch");
        assert!(document.redo());

        // Laid under the other, and back over it: a change each, and
        // none where it lies already.
        assert!(document.move_reference(copy, 0));
        assert_eq!(lie(&document), [copy, id]);
        assert!(!document.move_reference(copy, 0));
        assert!(document.undo());
        assert_eq!(lie(&document), [id, copy]);

        // Kept in the design's file as it is: its place, how far it's
        // turned, its name, and that it's locked.
        assert!(document.turn_selection(30.0));
        let file = std::env::temp_dir().join(format!("broidy-reference-picked-{}.svg", std::process::id()));
        document.save(&file).unwrap();
        let (opened, notes) = Document::open(&file).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(opened.design.references, document.design.references);
        assert_eq!(
            (opened.reference_name(copy), opened.reference_name(id)),
            ("Tracing", "sketch")
        );
        let (first, second) = (&opened.design.references[0], &opened.design.references[1]);
        assert_eq!((first.locked, second.locked, second.angle), (true, false, 30.0));
        std::fs::remove_file(file).unwrap();

        // Taken out: what's picked that isn't locked, its file staying
        // while the other is laid from it. Nothing's picked then.
        document.pick(&[], &[id, copy]);
        assert!(document.delete_selection());
        assert_eq!((lie(&document), document.design.images.len()), (vec![id], 1));
        assert_eq!(document.picked_references(), [id]);
        assert!(document.undo());
        assert_eq!(lie(&document), [id, copy]);

        // Off the cloth, there's nothing of it to put a box round.
        document.pick(&[], &[copy]);
        assert!(document.set_reference_hidden(copy, true));
        assert!(document.extent().is_none() && document.reference_at(pt(20.0, 20.0)).is_none());
        // And one that's gone isn't picked any more.
        assert!(document.remove_reference(copy));
        assert!(!document.has_picked());
    }

    #[test]
    fn whats_picked_is_sewn_as_another_kind_and_named_for_it() {
        let (mut document, square, line) = square_and_line();
        let kind = |document: &Document, id| document.design.object(id).unwrap().stitch.kind();
        // Nothing picked: nothing to sew otherwise.
        assert_eq!(document.selection_kind(), None);
        assert!(!document.resew("contour"));
        document.select(&[square]);
        assert_eq!(document.selection_kind(), Some("fill"));
        assert!(document.resew("contour"));
        assert_eq!(kind(&document, square), "contour");
        assert_eq!(document.design.object(square).unwrap().name, "Contour 1");
        // One change; and as the kind it is already, none.
        assert!(!document.resew("contour"));
        assert!(document.undo());
        assert_eq!(kind(&document, square), "fill");

        // Of two kinds picked, neither speaks for both; a line sewn as
        // a fill is closed to be one.
        document.select(&[square, line]);
        assert_eq!(document.selection_kind(), None);
        assert!(document.selection_sewn().is_none());
        assert!(document.resew("satin"));
        assert_eq!((kind(&document, square), kind(&document, line)), ("satin", "satin"));
        assert_eq!(document.selection_kind(), Some("satin"));

        // Locked, an object isn't sewn otherwise, nor set, nor reset.
        document.select(&[square]);
        document.set_locked(square, true);
        assert!(!document.resew("fill"));
        assert!(!document.change_picked(|object| object.stitch = Stitch::Manual));
        assert!(!document.reset_stitch());
        assert_eq!(kind(&document, square), "satin");
        assert!(document.selection_sewn().is_none());
    }

    #[test]
    fn a_setting_tried_out_over_and_over_is_one_change() {
        let (mut document, square, _) = square_and_line();
        document.select(&[square]);
        let spacing = |document: &Document| match &document.design.object(square).unwrap().stitch {
            Stitch::Fill(fill) => fill.spacing,
            other => panic!("{other:?}"),
        };
        let steps = document.can_undo();
        for wide in [0.3, 0.4, 0.5] {
            document.adjust_picked(|object| {
                if let Stitch::Fill(fill) = &mut object.stitch {
                    fill.spacing = Some(wide);
                }
            });
            assert_eq!(spacing(&document), Some(wide));
        }
        assert!(document.settle());
        assert!(document.undo());
        assert_eq!(spacing(&document), None);
        assert_eq!(document.can_undo(), steps);
        // Reset to Defaults is one too, and nothing where it's as usual.
        assert!(document.redo());
        assert_eq!(spacing(&document), Some(0.5));
        assert!(document.reset_stitch());
        assert_eq!(spacing(&document), None);
        assert!(!document.reset_stitch());
    }

    #[test]
    fn two_clicks_that_put_a_slider_back_are_one_change_or_none_where_it_was_there() {
        let (mut document, square, _) = square_and_line();
        document.select(&[square]);
        let spacing = |document: &Document| match &document.design.object(square).unwrap().stitch {
            Stitch::Fill(fill) => fill.spacing,
            other => panic!("{other:?}"),
        };
        // (What a slider does as it's pressed or dragged, and as it's
        // let go of.)
        let slid = |document: &mut Document, wide: f64| {
            document.adjust_picked(|object| {
                if let Stitch::Fill(fill) = &mut object.stitch {
                    fill.spacing = Some(wide);
                }
            });
        };
        let steps = document.history.mark();
        // Where it was there already, two clicks leave the design as it
        // was, with nothing to go back over: not even the number written
        // where none was said.
        slid(&mut document, 0.3);
        document.slider_pressed();
        document.settle();
        slid(&mut document, 0.25);
        document.settle();
        assert_eq!(document.history.mark(), steps + 2);
        document.slider_put_back(true);
        assert_eq!(spacing(&document), None);
        assert_eq!(document.history.mark(), steps);
        assert!(!document.can_redo());
        // Dragged elsewhere, then put back by two clicks: the drag is a
        // change and the two clicks are one, from where it was dragged
        // to and not from where the first of them landed.
        slid(&mut document, 0.5);
        document.settle();
        slid(&mut document, 0.3);
        document.slider_pressed();
        document.settle();
        slid(&mut document, 0.25);
        document.settle();
        document.slider_put_back(false);
        assert_eq!(spacing(&document), Some(0.25));
        assert_eq!(document.history.mark(), steps + 2);
        assert!(document.undo());
        assert_eq!(spacing(&document), Some(0.5));
        assert!(document.redo());
        assert_eq!(spacing(&document), Some(0.25));
        assert!(document.undo() && document.undo());
        assert_eq!(spacing(&document), None);
        assert_eq!(document.history.mark(), steps);
        // Told of with nothing changed since the press (a slider that
        // isn't the design's), nothing is done; nor is it told of twice.
        slid(&mut document, 0.5);
        document.settle();
        document.slider_pressed();
        document.slider_put_back(false);
        document.slider_put_back(true);
        assert_eq!((spacing(&document), document.history.mark()), (Some(0.5), steps + 1));
        // While what the clicks did is still being tried out, it's left
        // to whoever settles it: one change then, as it would be.
        document.slider_pressed();
        slid(&mut document, 0.3);
        slid(&mut document, 0.25);
        document.slider_put_back(false);
        assert_eq!(document.history.mark(), steps + 1);
        assert!(document.settle());
        assert_eq!(document.history.mark(), steps + 2);
        assert!(document.undo());
        assert_eq!(spacing(&document), Some(0.5));
    }

    #[test]
    fn a_line_picked_with_a_shape_is_used_as_its_motif() {
        let (mut document, square, line) = square_and_line();
        document.select(&[square]);
        assert!(!document.can_use_as_motif() && !document.use_as_motif());
        document.select(&[square, line]);
        assert!(document.can_use_as_motif());
        assert!(document.use_as_motif());
        // The line is gone, and the shape, a motif fill of it, is picked.
        assert!(document.design.object(line).is_none());
        let shape = document.design.object(square).unwrap();
        assert_eq!((shape.stitch.kind(), shape.name.as_str()), ("motif", "Motif 1"));
        assert_eq!(document.selection(), [square]);
        assert!(document.stats.stitches > 0);
        assert!(document.undo());
        assert!(document.design.object(line).is_some());
        assert_eq!(document.design.object(square).unwrap().stitch.kind(), "fill");
    }

    #[test]
    fn whats_picked_is_sewn_with_a_pattern_either_way_and_as_a_plain_fill_again() {
        let (mut document, square, _) = square_and_line();
        document.select(&[square]);
        assert!(!document.selection_patterned());
        // As a pattern fill it starts from diamonds, in a running
        // stitch: and is one already when it's asked for again.
        assert!(document.pattern_fill());
        let object = |document: &Document| document.design.object(square).unwrap().clone();
        assert_eq!(
            (object(&document).stitch.kind(), object(&document).name.as_str()),
            ("motif", "Motif 1")
        );
        assert!(document.selection_patterned() && !document.pattern_fill());
        // Another pattern, of sashiko: sewn the same way, named for it.
        assert!(document.set_pattern(patterns::named("asanoha").unwrap()));
        assert_eq!(object(&document).name, "Sashiko 1");
        // The other way it's worked into a fill, and is a pattern fill
        // still; as a plain fill again, it's one with nothing set.
        assert!(document.set_pattern_mode(PatternMode::Texture));
        assert_eq!(object(&document).stitch.kind(), "fill");
        assert!(document.selection_patterned());
        assert!(!document.set_pattern_mode(PatternMode::Texture));
        assert!(document.plain_fill());
        assert!(!document.selection_patterned());
        assert_eq!(object(&document).stitch, Stitch::Fill(FillStitch::default()));
        assert!(document.undo());
        assert!(document.selection_patterned());
    }

    #[test]
    fn a_shape_filled_with_yarn_back_and_forth_has_its_rows_set_on_the_cloth_as_a_fills_are() {
        use broidy_engine::model::YarnRows;
        let (mut document, square, _) = square_and_line();
        document.select(&[square]);
        assert!(document.resew("couching"));
        // Round its outline, and round and round: no rows to aim.
        assert!(document.aimed_fill().is_none());
        let lay = |document: &mut Document, fill: bool, rows: YarnRows| {
            document.change_picked(|object| {
                if let Stitch::Couching(yarn) = &mut object.stitch {
                    (yarn.fill, yarn.rows) = (fill, rows);
                }
            })
        };
        assert!(lay(&mut document, true, YarnRows::Spiral));
        assert!(document.aimed_fill().is_none());
        assert!(lay(&mut document, true, YarnRows::Zigzag));
        assert_eq!(document.aimed_fill().map(|fill| fill.id), Some(square));
        assert!(lay(&mut document, false, YarnRows::Zigzag));
        assert!(document.aimed_fill().is_none());
    }

    #[test]
    fn a_spacing_is_kept_through_a_time_as_couching_and_couchings_through_a_time_as_another_kind() {
        let (mut document, square, _) = square_and_line();
        document.select(&[square]);
        let spacing = |document: &Document| {
            let stitch = &document.design.object(square).unwrap().stitch;
            let kept = serde_json::to_value(stitch).unwrap();
            (stitch.kind(), kept.get("spacing").and_then(serde_json::Value::as_f64))
        };
        document.change_picked(|object| {
            if let Stitch::Fill(fill) = &mut object.stitch {
                fill.spacing = Some(0.6);
            }
        });
        // Couched, it's as couching usually is: a fill's rows are
        // several times closer than a yarn's triangles.
        assert!(document.resew("couching"));
        assert_eq!(spacing(&document), ("couching", None));
        document.change_picked(|object| {
            if let Stitch::Couching(yarn) = &mut object.stitch {
                yarn.spacing = Some(4.0);
            }
        });
        // A fill again, its rows are as far apart as they were; and
        // couched again, its triangles.
        assert!(document.resew("fill"));
        assert_eq!(spacing(&document), ("fill", Some(0.6)));
        assert!(document.resew("couching"));
        assert_eq!(spacing(&document), ("couching", Some(4.0)));
        // Sewn as a kind it wasn't before the yarn, it's as that kind
        // usually is, as between any two kinds: a fill's spacing is no
        // satin's.
        assert!(document.resew("satin"));
        assert_eq!(spacing(&document), ("satin", None));
        assert!(document.resew("couching"));
        assert_eq!(spacing(&document), ("couching", Some(4.0)));
        assert!(document.resew("fill"));
        assert_eq!(spacing(&document), ("fill", None));
        // Taken back, each is as it was; and what's remembered is the
        // design's own: another's objects have none of it.
        assert!(document.undo() && document.undo());
        assert_eq!(spacing(&document), ("satin", None));
        let (mut other, square, _) = square_and_line();
        other.select(&[square]);
        assert!(other.resew("couching"));
        assert_eq!(
            other.design.object(square).unwrap().stitch,
            Stitch::Couching(broidy_engine::model::CouchingStitch::default())
        );
    }

    #[test]
    fn the_fill_whose_rows_are_set_on_the_cloth_is_the_one_picked() {
        let (mut document, square, line) = square_and_line();
        assert!(document.aimed_fill().is_none());
        document.select(&[square]);
        assert_eq!(document.aimed_fill().map(|fill| fill.id), Some(square));
        document.select(&[square, line]);
        assert!(document.aimed_fill().is_none());
        document.select(&[line]);
        assert!(document.aimed_fill().is_none());
        document.select(&[square]);
        document.set_hidden(square, true);
        assert!(document.aimed_fill().is_none());
        document.set_hidden(square, false);
        document.set_locked(square, true);
        assert!(document.aimed_fill().is_none());
    }

    #[test]
    fn the_objects_as_shapes_follow_the_design() {
        let mut document = Document::of(sample());
        // A running stitch is its line.
        assert_eq!(document.flat().len(), 2);
        assert!(document.flat()[0].triangles.is_empty());
        assert_eq!(document.flat()[0].lines, vec![(vec![[-20.0, 0.0], [20.0, 0.0]], false)]);
        // A fill is what it covers, with its edge round it.
        let id = document.add(Object::new(
            Outline::rect(Rect::centered(pt(0.0, 0.0), 20.0, 10.0)),
            Stitch::Fill(FillStitch::default()),
            Color::rgb(27, 42, 73),
        ));
        let flat = document.flat();
        assert_eq!((flat.len(), flat[2].object), (3, id));
        assert_eq!((flat[2].corners.len(), flat[2].triangles.len()), (4, 6));
        assert!(flat[2].lines.len() == 1 && flat[2].lines[0].1);
        assert!((flat[2].bounds.width() - 20.0).abs() < 1e-6);
        // What's hidden isn't shown.
        document.change(|design| {
            design.object_mut(id)?.hidden = true;
            Some(())
        });
        assert_eq!(document.flat().len(), 2);
    }

    #[test]
    fn a_new_design_has_no_file_and_nothing_to_sew() {
        let document = Document::new("Untitled");
        assert_eq!(document.file, None);
        assert_eq!(document.stats.stitches, 0);
        assert!(document.threads.is_empty());
        assert_eq!(document.title(), "Untitled");
        assert_eq!(document.file_name(), "Untitled.svg");
    }

    #[test]
    fn a_design_saved_opens_as_it_was_and_saves_back_to_its_file() {
        let folder = folder("saved");
        let file = folder.join("my leaf.svg");
        let mut document = Document::of(sample());
        document.save(&file).unwrap();
        assert_eq!(document.file.as_deref(), Some(file.as_path()));
        assert_eq!(document.title(), "my leaf");

        let (opened, notes) = Document::open(&file).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(opened.design, document.design);
        assert_eq!(opened.file.as_deref(), Some(file.as_path()));
        assert_eq!(opened.stats.stitches, document.stats.stitches);
        assert_eq!(opened.colors().len(), 2);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_machine_file_opens_by_its_name_and_is_saved_as_a_design_elsewhere() {
        let folder = folder("machine");
        let file = folder.join("Leaf.PES");
        let sewn = plan::plan(&sample());
        // (Written without ties, which would be read back as stitches.)
        std::fs::write(&file, formats::write(&sewn, Format::Pes, Lock::NONE).unwrap()).unwrap();

        let (document, _) = Document::open(&file).unwrap();
        assert_eq!(document.title(), "Leaf");
        // Save has nowhere to write yet: the machine file is left alone.
        assert_eq!(document.file, None);
        assert_eq!(document.folder.as_deref(), Some(folder.as_path()));
        assert_eq!(document.stats.stitches, sewn.stitch_count());
        assert_eq!(document.colors().len(), 2);
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// A VP3 of the sample twice, the second 80 mm right of the first,
    /// as the software of a machine that sews several designs from one
    /// file writes it (the engine writes one design to a file): the
    /// second design's block after the first's, the file saying it has
    /// two.
    fn two_designs() -> Vec<u8> {
        let one = formats::write(&plan::plan(&sample()), Format::Vp3, Lock::NONE).unwrap();
        // The design's block starts 98 bytes in, and runs to the end.
        assert_eq!(one[98..101], [0, 3, 0]);
        let mut second = one[98..].to_vec();
        // Its middle, in thousandths of a millimetre, 7 bytes into it.
        let x = i32::from_be_bytes(second[7..11].try_into().unwrap()) + 80_000;
        second[7..11].copy_from_slice(&x.to_be_bytes());
        let mut file = one;
        file.extend(second);
        // The file's own block, from 71 bytes in, runs to its end; how
        // many designs it has is said 97 bytes in.
        let length = (file.len() - 71) as u32;
        file[67..71].copy_from_slice(&length.to_be_bytes());
        file[97] = 2;
        file
    }

    #[test]
    fn a_machine_file_of_several_designs_opens_with_each_a_group_called_in_the_apps_words() {
        let folder = folder("designs");
        let file = folder.join("Pair.vp3");
        std::fs::write(&file, two_designs()).unwrap();
        let (document, notes) = Document::open(&file).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(document.title(), "Pair");
        // Both designs' stitches, in their threads.
        let sewn = plan::plan(&sample());
        assert_eq!(document.stats.stitches, 2 * sewn.stitch_count());
        assert_eq!(document.colors().len(), 2);
        // Each a group of its own, called by the app's word for a design
        // and its number; in another language, by that language's.
        let names = |design: &Design| -> Vec<String> { design.groups.iter().map(|group| group.name.clone()).collect() };
        let word = crate::words::words().a_design;
        assert_eq!(names(&document.design), [format!("{word} 1"), format!("{word} 2")]);
        let mut design = document.design.clone();
        let groups: Vec<GroupId> = design.groups.iter().map(|group| group.id).collect();
        designs_called(
            &mut design,
            &groups,
            crate::words::Language::Portuguese.words().a_design,
        );
        assert_eq!(names(&design), ["Desenho 1", "Desenho 2"]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_machine_file_cut_short_opens_with_what_it_has_and_says_so() {
        let folder = folder("cut-short");
        let sewn = plan::plan(&sample());
        let whole = formats::write(&sewn, Format::Dst, Lock::NONE).unwrap();
        // A download that stopped part way: the end of its stitches gone
        // (its last ten records, of three bytes each).
        let file = folder.join("Leaf.dst");
        std::fs::write(&file, &whole[..whole.len() - 30]).unwrap();
        let (document, notes) = Document::open(&file).unwrap();
        assert_eq!(notes, [crate::words::words().file_ends_early]);
        assert!(document.stats.stitches > 0 && document.stats.stitches < sewn.stitch_count());
        // Nothing to be said of a whole one.
        std::fs::write(&file, &whole).unwrap();
        let (document, notes) = Document::open(&file).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(document.stats.stitches, sewn.stitch_count());
        // One that ends before anything can be placed is still refused.
        std::fs::write(&file, &whole[..100]).unwrap();
        assert!(Document::open(&file).is_err());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn an_exp_opens_in_the_threads_of_the_list_beside_it() {
        // An EXP names no threads: they're in the .inf of its name,
        // which Export writes beside it. Opened, it's in them.
        let folder = folder("exp-inf");
        let sewn = plan::plan(&sample());
        let own = [Color::rgb(46, 139, 87), Color::rgb(200, 16, 46)];
        let exp = formats::write(&sewn, Format::Exp, Lock::NONE).unwrap();
        let alone = folder.join("Alone.exp");
        std::fs::write(&alone, &exp).unwrap();
        let (document, _) = Document::open(&alone).unwrap();
        assert_eq!(document.colors().len(), 2);
        assert_ne!(document.colors(), own);
        let file = folder.join("Leaf.EXP");
        std::fs::write(&file, &exp).unwrap();
        let list = formats::inf::write(&formats::inf::threads(&sewn, None));
        std::fs::write(folder.join("Leaf.inf"), list).unwrap();
        let (document, notes) = Document::open(&file).unwrap();
        assert_eq!(document.colors(), own);
        assert!(notes.is_empty());
        assert_eq!(document.stats.stitches, sewn.stitch_count());
        // So is the picture of it among the designs.
        let (design, _, _) = read(&file).unwrap();
        assert_eq!(design.objects[0].thread, own[0]);
        // A list that can't be read: as with none.
        std::fs::write(folder.join("Alone.inf"), "not a list").unwrap();
        let (document, _) = Document::open(&alone).unwrap();
        assert_ne!(document.colors(), own);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_that_isnt_embroidery_is_refused_in_words() {
        let folder = folder("refused");
        let notes = folder.join("notes.txt");
        std::fs::write(&notes, "hello").unwrap();
        assert!(Document::open(&notes).is_err());
        let broken = folder.join("broken.pes");
        std::fs::write(&broken, "hello").unwrap();
        assert!(Document::open(&broken).is_err());
        assert!(Document::open(&folder.join("missing.dst")).is_err());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn saving_an_untitled_design_names_it_after_its_file() {
        let folder = folder("named");
        let mut document = Document::new("Untitled");
        document.save(&folder.join("rose.svg")).unwrap();
        assert_eq!(document.design.name, "rose");
        // A design with a name of its own keeps it.
        let mut named = Document::of(sample());
        named.save(&folder.join("copy.svg")).unwrap();
        assert_eq!(named.design.name, "leaf");
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// With several things in a design, a change to one of them, and
    /// its being moved a step at a time as the arrow keys move it,
    /// works out that one's stitches again and not everything's (since
    /// 0.4.1: until then all of it, each time, and slowly with several
    /// lines of lettering).
    #[test]
    fn a_change_works_out_again_only_what_it_touches() {
        let mut design = Design::new("squares");
        let ids: Vec<ObjectId> = (0..6)
            .map(|k| {
                let x = -45.0 + 15.0 * k as f64;
                let square = broidy_engine::geom::Path::rect(Rect::new(pt(x, -5.0), pt(x + 10.0, 5.0)));
                design.add(Object::new(
                    square,
                    Stitch::Fill(FillStitch::default()),
                    Color::rgb(200, 30, 30),
                ))
            })
            .collect();
        let mut document = Document::of(design);
        assert_eq!(document.worked_out(), (6, 0), "all of it, the first time");
        // The last sewn, moved a step at a time, tried out: itself alone.
        document.select(&[ids[5]]);
        for step in 1..=3 {
            document.try_move_selection(pt(0.1 * step as f64, 0.0));
            assert_eq!(document.worked_out(), (1, 5), "step {step}");
            assert_eq!(document.plan, plan::planned(&document.design).0);
        }
        assert!(document.settle());
        // One in the middle, its rows set further apart: itself, and at
        // the most the one sewn after it.
        document.change(|design| {
            let Stitch::Fill(fill) = &mut design.object_mut(ids[2])?.stitch else {
                return None;
            };
            fill.spacing = Some(0.6);
            Some(())
        });
        let (anew, taken) = document.worked_out();
        assert!(
            anew <= 2 && anew + taken == 6,
            "{anew} worked out again, {taken} taken as they were"
        );
        assert_eq!(document.plan, plan::planned(&document.design).0);
        // Gone back over: as it was before, and nothing worked out.
        assert!(document.undo());
        assert_eq!(document.worked_out(), (0, 6));
        assert_eq!(document.plan, plan::planned(&document.design).0);
    }

    #[test]
    fn a_change_is_gone_back_over_and_made_again() {
        let mut document = Document::of(sample());
        let stitches = document.stats.stitches;
        let first = document.design.objects[0].id;
        document.select(&[first]);
        assert!(document.delete_selection());
        assert_eq!(document.design.objects.len(), 1);
        assert!(document.selection().is_empty());
        assert!(document.stats.stitches < stitches);
        // A change that changes nothing isn't one to go back over.
        assert!(!document.delete_selection());
        assert!(document.undo());
        assert_eq!((document.design.objects.len(), document.stats.stitches), (2, stitches));
        assert!(!document.undo());
        assert!(document.redo());
        assert_eq!(document.design.objects.len(), 1);
        assert!(!document.redo());
    }

    #[test]
    fn whats_picked_is_moved_and_threaded_as_one_change_each() {
        let mut document = Document::of(sample());
        let ids: Vec<ObjectId> = document.design.objects.iter().map(|o| o.id).collect();
        assert_eq!(document.object_at(pt(0.0, 0.3), 1.0), Some(ids[0]));
        assert_eq!(document.object_at(pt(0.0, 5.0), 1.0), None);
        // (Picked in the order they're sewn, however they're given.)
        document.select(&[ids[1], ids[0], ObjectId(99)]);
        assert_eq!(document.selection(), ids);
        let round = document.extent().unwrap();
        assert!((round.width() - 40.0).abs() < 0.01 && (round.height() - 10.0).abs() < 0.01);
        assert!(document.transform_selection(Transform::translate(pt(5.0, 0.0))));
        assert!((document.extent().unwrap().min.x + 15.0).abs() < 0.01);
        assert_eq!(document.thread_picked(), Some(Color::rgb(46, 139, 87)));
        assert!(document.rethread(Color::BLACK, None));
        assert_eq!(document.colors(), [Color::BLACK]);
        assert!(!document.rethread(Color::BLACK, None));
        // The same color as a spool of a maker's chart: it's that spool
        // from then on, and one change more.
        let spool = Spool {
            chart: "Madeira Polyneon".into(),
            number: "1800".into(),
            name: "Black".into(),
        };
        assert!(document.rethread(Color::BLACK, Some(spool.clone())));
        assert!(
            document
                .design
                .objects
                .iter()
                .all(|object| object.spool == Some(spool.clone()))
        );
        assert!(!document.rethread(Color::BLACK, Some(spool)));
        assert!(document.undo());
        assert!(document.undo() && document.undo());
        assert_eq!(document.design, sample());
    }

    #[test]
    fn whats_picked_is_copied_centred_turned_over_and_turned() {
        let mut document = Document::of(sample());
        let ids: Vec<ObjectId> = document.design.objects.iter().map(|o| o.id).collect();
        let start = |document: &Document, id: ObjectId| document.design.object(id).unwrap().path.subpaths[0].start;
        // A copy: sewn right after what it's of, aside, picked, and
        // called as a new one of its stitch is.
        document.select(&[ids[0]]);
        assert!(document.copy_selection());
        let now: Vec<ObjectId> = document.design.objects.iter().map(|o| o.id).collect();
        assert_eq!((now.len(), now[0], now[2]), (3, ids[0], ids[1]));
        let copy = now[1];
        assert_eq!(document.selection(), [copy]);
        assert!(start(&document, copy).distance(start(&document, ids[0]) + pt(5.0, 5.0)) < 1e-9);
        let (named, of) = (
            document.design.object(copy).unwrap().name.clone(),
            document.design.object(ids[0]).unwrap().name.clone(),
        );
        assert!(named != of && !named.is_empty(), "{named} {of}");
        // Into the middle of the hoop, and there already the next time.
        assert!(document.center_selection());
        assert!(start(&document, copy).distance(pt(-20.0, 0.0)) < 1e-6);
        assert!(!document.center_selection());
        // Turned over left to right, about its own middle; a quarter
        // turn, the way a clock's hands go; and how far it's turned.
        assert!(document.flip_selection(true));
        assert!(start(&document, copy).distance(pt(20.0, 0.0)) < 1e-6);
        assert!(document.turn_selection(90.0));
        assert!(start(&document, copy).distance(pt(0.0, 20.0)) < 1e-6);
        assert_eq!(document.selection_angle(), Some(90.0));
        // Each was one change.
        for _ in 0..4 {
            assert!(document.undo());
        }
        assert_eq!(document.design, sample());
    }

    #[test]
    fn an_angle_tried_out_over_and_over_is_one_change() {
        let mut document = Document::of(sample());
        let id = document.design.objects[0].id;
        document.select(&[id]);
        let end = |document: &Document| document.design.object(id).unwrap().path.subpaths[0].end();
        for degrees in [10.0, 45.0, 90.0] {
            document.turn_selection_to(degrees);
        }
        // From what it was at first each time: a quarter turn, no more.
        assert!(end(&document).distance(pt(0.0, 20.0)) < 1e-6, "{:?}", end(&document));
        assert_eq!(document.selection_angle(), Some(90.0));
        assert!(!document.can_undo() && document.unsaved());
        assert!(document.settle() && !document.settle());
        assert!(document.undo() && !document.can_undo());
        assert_eq!(document.design, sample());
        // Tried and left as it was: no change at all.
        document.turn_selection_to(30.0);
        document.turn_selection_to(0.0);
        assert!(!document.settle() && !document.can_undo());
        // What comes after settles it first.
        document.turn_selection_to(30.0);
        assert!(document.flip_selection(false));
        assert!(document.undo() && document.undo() && !document.can_undo());
        assert_eq!(document.design, sample());
    }

    #[test]
    fn whats_tried_out_is_given_up_with_nothing_to_go_back_over_and_what_was_gone_back_over_kept() {
        let (mut document, square, line) = square_and_line();
        // A change to go back over, and one gone back over to make again.
        document.select(&[line]);
        let first = document.design.clone();
        assert!(document.transform_selection(Transform::translate(pt(0.0, 3.0))));
        let moved = document.design.clone();
        assert!(document.transform_selection(Transform::translate(pt(0.0, 5.0))));
        let again = document.design.clone();
        assert!(document.undo());
        assert!(document.can_undo() && document.can_redo());
        // With nothing tried out, there's nothing to give up.
        let changes = document.changes();
        assert!(!document.give_up());
        assert_eq!(document.design, moved);
        // The square's corners tried round, and the grid taken off the
        // cloth meanwhile: given up, the square is as it was, picked
        // still, the grid stays off, and there's nothing of it to go
        // back over or to settle.
        document.select(&[square]);
        let reach = document.corner_reach(Corner::Round).expect("the square's corners");
        document.round_selection_to(reach * 0.5, Corner::Round);
        document.toggle_grid();
        assert!(document.trying() && document.design.objects != moved.objects);
        assert!(document.give_up());
        assert!(!document.trying() && !document.settle());
        assert_eq!(document.design.objects, moved.objects);
        assert!(!document.has_grid());
        assert_eq!(document.selection(), [square]);
        assert_eq!(document.changes(), changes);
        // The stitches are the design's as it is again.
        assert_eq!(document.plan, plan::planned(&document.design).0);
        // What had been gone back over is made again, and the change
        // before it is the one gone back over.
        assert!(document.can_undo() && document.can_redo());
        assert!(document.redo());
        assert_eq!(document.design.objects, again.objects);
        assert!(document.undo() && document.undo());
        assert_eq!(document.design.objects, first.objects);
        // Tried and set back to how it was: nothing to give up.
        document.round_selection_to(reach * 0.5, Corner::Round);
        document.round_selection_to(0.0, Corner::Round);
        assert!(!document.give_up() && !document.trying());
    }

    #[test]
    fn corners_tried_off_over_and_over_are_one_change() {
        let (mut document, square, line) = square_and_line();
        let was = document.design.clone();
        let segments = |document: &Document| document.design.object(square).unwrap().path.subpaths[0].segments.len();
        // A line has no corner to take off, nor has nothing picked.
        document.select(&[line]);
        assert_eq!(document.corner_reach(Corner::Round), None);
        document.select(&[]);
        assert_eq!(document.corner_reach(Corner::Round), None);
        document.select(&[square]);
        let reach = document.corner_reach(Corner::Round).expect("the square's corners");
        // Each radius tried is from the square as it was: its four
        // sides and an arc at each corner, however many are tried.
        for radius in [reach * 0.2, reach * 0.6, reach * 0.4] {
            document.round_selection_to(radius, Corner::Round);
            assert_eq!(segments(&document), 8);
        }
        // (And how far they go is still said of the square as it was.)
        assert_eq!(document.corner_reach(Corner::Round), Some(reach));
        assert!(document.trying());
        // Another way, tried: of the same square.
        document.round_selection_to(reach * 0.4, Corner::Chamfer);
        let cut = &document.design.object(square).unwrap().path.subpaths[0];
        assert_eq!(cut.segments.len(), 8);
        assert!(
            cut.segments
                .iter()
                .all(|segment| matches!(segment, broidy_engine::geom::Segment::Line(_)))
        );
        assert!(document.settle() && !document.trying());
        assert!(document.undo());
        assert_eq!(document.design, was);
        // Tried, and set back to none: no change at all.
        document.round_selection_to(reach * 0.5, Corner::Inverted);
        document.round_selection_to(0.0, Corner::Inverted);
        assert!(!document.settle());
        assert_eq!(document.design, was);
    }

    #[test]
    fn whats_locked_is_only_copied() {
        let mut document = Document::of(sample());
        let ids: Vec<ObjectId> = document.design.objects.iter().map(|o| o.id).collect();
        document.design.object_mut(ids[0]).unwrap().locked = true;
        let locked = document.design.clone();
        document.select(&[ids[0]]);
        assert!(!document.can_change_selection());
        assert!(!document.delete_selection() && !document.flip_selection(true));
        assert!(!document.turn_selection(90.0) && !document.center_selection());
        assert_eq!(document.design, locked);
        // Its copy isn't locked.
        assert!(document.copy_selection());
        assert!(document.can_change_selection());
        // With one that isn't, that one is what's changed and taken.
        document.select(&ids);
        assert!(document.can_change_selection());
        assert!(document.delete_selection());
        assert_eq!(document.design.objects.len(), 2);
        assert!(document.design.object(ids[0]).is_some());
    }

    #[test]
    fn a_new_object_is_numbered_among_its_own_kind() {
        let mut document = Document::new("Untitled");
        let line = || {
            Object::new(
                Outline::line(pt(0.0, 0.0), pt(9.0, 0.0)),
                Stitch::Run(RunStitch::default()),
                Color::BLACK,
            )
        };
        let first = document.add(line());
        let second = document.add(line());
        let name = |document: &Document, id| document.design.object(id).unwrap().name.clone();
        assert_eq!(
            (name(&document, first).as_str(), name(&document, second).as_str()),
            ("Run 1", "Run 2")
        );
        // With the first gone, the next is past the number still in use.
        document.select(&[first]);
        document.delete_selection();
        let third = document.add(line());
        assert_eq!(name(&document, third), "Run 3");
    }

    #[test]
    fn each_objects_thread_is_its_own_to_show() {
        let document = Document::of(sample());
        let ids: Vec<Option<ObjectId>> = document.design.objects.iter().map(|o| Some(o.id)).collect();
        let whose: Vec<Option<ObjectId>> = document.threads.iter().map(|thread| thread.object).collect();
        assert_eq!(whose, ids);
    }

    #[test]
    fn thread_carried_to_the_next_run_is_shown_lying_between_them() {
        use broidy_engine::plan::{ColorBlock, Run};
        let run = |from: f64, carried: bool| Run {
            points: vec![pt(from, 0.0), pt(from + 2.0, 0.0)],
            spans: Vec::new(),
            carried,
        };
        let plan = StitchPlan {
            name: String::new(),
            blocks: vec![ColorBlock {
                color: Color::BLACK,
                spool: None,
                stop_before: false,
                stop_asked: false,
                runs: vec![run(0.0, false), run(10.0, true), run(30.0, false)],
            }],
            notes: Vec::new(),
        };
        let threads = threads(&plan);
        assert_eq!(threads.len(), 3);
        assert_eq!(threads[1].points, vec![[2.0, 0.0], [10.0, 0.0], [12.0, 0.0]]);
        assert_eq!(threads[2].points, vec![[30.0, 0.0], [32.0, 0.0]]);
        // Where each falls in the sewing: the thread carried across is
        // in once the stitch it's carried to is.
        let first: Vec<usize> = threads.iter().map(|thread| thread.first).collect();
        assert_eq!(first, [0, 1, 4]);
        let sewn = |so_far: usize| -> Vec<usize> { threads.iter().map(|thread| thread.sewn(so_far)).collect() };
        assert_eq!(sewn(0), [0, 0, 0]);
        assert_eq!(sewn(2), [2, 1, 0]);
        assert_eq!(sewn(3), [2, 2, 0]);
        assert_eq!(sewn(4), [2, 3, 0]);
        assert_eq!(sewn(6), [2, 3, 2]);
    }

    #[test]
    fn the_threads_of_a_design_follow_one_another_in_the_sewing() {
        let document = Document::of(sample());
        // Each thread's last point is the needle point before the next's
        // first, and the last of them all is the last of the design.
        let mut sewn = 0;
        for thread in &document.threads {
            assert_eq!(thread.first, sewn);
            sewn += thread.points.len();
        }
        assert_eq!(sewn, document.stats.stitches);
        // Between the two, another thread.
        assert_eq!(document.events.len(), 1);
        assert_eq!(document.events[0].at, document.threads[0].points.len());
    }

    #[test]
    fn a_design_is_unsaved_while_it_differs_from_what_was_opened_or_saved() {
        let mut document = Document::of(sample());
        assert!(!document.unsaved());
        // (What's picked is no part of the design.)
        let first = document.design.objects[0].id;
        document.select(&[first]);
        assert!(!document.unsaved());
        assert!(document.delete_selection());
        assert!(document.unsaved());
        // A change gone back over leaves nothing to lose.
        assert!(document.undo());
        assert!(!document.unsaved());
        assert!(document.redo());
        assert!(document.unsaved());
        let file = std::env::temp_dir().join(format!("broidy-unsaved-{}.svg", std::process::id()));
        document.save(&file).unwrap();
        assert!(!document.unsaved());
        // (Back to before it was saved is a change from what's in the file.)
        assert!(document.undo());
        assert!(document.unsaved());
        std::fs::remove_file(file).unwrap();
    }

    /// Four squares side by side, clear of each other, in red, blue,
    /// red and blue; and their ids.
    fn squares() -> (Document, Vec<ObjectId>) {
        let mut document = Document::new("squares");
        let threads = [Color::rgb(200, 16, 46), Color::rgb(43, 108, 196)];
        let ids = (0..4)
            .map(|i| {
                document.add(Object::new(
                    Outline::rect(Rect::centered(pt(-30.0 + 20.0 * f64::from(i), 0.0), 10.0, 10.0)),
                    Stitch::Fill(FillStitch::default()),
                    threads[i as usize % 2],
                ))
            })
            .collect();
        (document, ids)
    }

    #[test]
    fn the_machine_the_cloth_and_the_hoop_are_one_change_each() {
        use broidy_engine::machines;
        use broidy_engine::model::{Fabric, Hoop};
        let (mut document, _, _) = square_and_line();
        let stitches = document.stats.stitches;

        // A machine: the design is made for it, in a hoop of its own
        // (it has none the design's size), with its shortest stitch.
        let machine = machines::find("melco-summit").unwrap();
        assert!(document.set_machine(Some(machine)));
        assert_eq!(document.design.machine(), Some(machine));
        assert_eq!(document.design.hoop, Hoop::new(410.0, 393.0));
        assert_eq!(document.design.settings.min_stitch, 0.4);
        assert!(!document.set_machine(Some(machine)), "it's made for that one already");
        assert!(document.undo());
        assert_eq!(
            (document.design.machine(), document.design.hoop),
            (None, Hoop::default())
        );
        assert_eq!(document.design.settings.min_stitch, 0.3);
        assert!(!document.set_machine(None));

        // Another cloth: what isn't set of the fill is that cloth's, so
        // it's sewn again.
        assert!(document.set_fabric(Fabric::Leather));
        assert_eq!(document.design.fabric, Fabric::Leather);
        assert!(
            document.stats.stitches < stitches,
            "{} {stitches}",
            document.stats.stitches
        );
        assert!(!document.set_fabric(Fabric::Leather));
        assert!(document.undo());
        assert_eq!(
            (document.design.fabric, document.stats.stitches),
            (Fabric::Woven, stitches)
        );

        // Another hoop, each side no shorter or longer than one can be.
        assert!(document.set_hoop(Hoop::new(130.0, 180.0)));
        assert_eq!(document.design.hoop, Hoop::new(130.0, 180.0));
        assert!(!document.set_hoop(Hoop::new(130.0, 180.0)));
        assert!(document.set_hoop(Hoop::new(4.0, 5000.0)));
        assert_eq!(document.design.hoop, Hoop::new(10.0, 1000.0));
        assert!(!document.set_hoop(Hoop::new(f64::NAN, 100.0)));
        assert!(document.undo() && document.undo());
        assert_eq!(document.design.hoop, Hoop::default());
    }

    #[test]
    fn how_the_whole_design_is_sewn_is_one_change_and_the_plan_follows() {
        let (mut document, ids) = squares();
        // As listed: red, blue, red, blue, a thread change between each.
        assert_eq!(document.stats.color_changes, 3);
        let listed = document.design.objects.clone();

        // Its threads grouped, each is sewn once: one change, which
        // leaves the objects listed as they were.
        assert!(document.set_sewing(|settings| settings.group_threads = true));
        assert_eq!(document.stats.color_changes, 1);
        assert_eq!(document.colors().len(), 2);
        assert_eq!(document.design.objects, listed);
        let sewn: Vec<ObjectId> = (document.plan.sequence(&document.design).iter())
            .map(|step| step.object)
            .collect();
        assert_eq!(sewn, [ids[0], ids[2], ids[1], ids[3]]);
        assert!(
            !document.set_sewing(|settings| settings.group_threads = true),
            "set so already"
        );
        assert!(document.undo());
        assert_eq!(document.stats.color_changes, 3);
        assert!(document.redo());
        assert_eq!(document.stats.color_changes, 1);

        // A setting tried out over and over, as a slider is dragged, is
        // one change once it's settled.
        for narrow in [1.2, 1.6, 2.0] {
            document.try_sewing(|settings| settings.narrow_satin = narrow);
        }
        assert!(document.settle());
        assert_eq!(document.design.settings.narrow_satin, 2.0);
        assert!(document.undo());
        assert_eq!(document.design.settings.narrow_satin, 1.0);
        assert!(document.design.settings.group_threads);
    }

    #[test]
    fn an_object_is_sewn_before_another_whatever_order_the_rows_are_in() {
        let (mut document, ids) = squares();
        let listed = |document: &Document| document.design.objects.iter().map(|o| o.id).collect::<Vec<_>>();
        // Sewn as listed, it's the place down the list.
        assert!(document.resequence_before(ids[3], Some(ids[1])));
        assert_eq!(listed(&document), [ids[0], ids[3], ids[1], ids[2]]);
        assert!(document.resequence_before(ids[3], None));
        assert_eq!(listed(&document), ids);
        // Where it is already, before itself, or before one that isn't
        // there: nothing changes.
        assert!(!document.resequence_before(ids[1], Some(ids[2])));
        assert!(!document.resequence_before(ids[1], Some(ids[1])));
        assert!(!document.resequence_before(ids[1], Some(ObjectId(9999))));
        assert!(!document.resequence_before(ids[3], None));

        // Its threads grouped, the rows are red, red, blue, blue: the
        // second blue dragged over the first is listed before it, which
        // is where a thread's objects keep their order.
        assert!(document.set_sewing(|settings| settings.group_threads = true));
        let sewn = |document: &Document| {
            (document.plan.sequence(&document.design).iter())
                .map(|step| step.object)
                .collect::<Vec<_>>()
        };
        assert_eq!(sewn(&document), [ids[0], ids[2], ids[1], ids[3]]);
        assert!(document.resequence_before(ids[3], Some(ids[1])));
        assert_eq!(listed(&document), [ids[0], ids[3], ids[1], ids[2]]);
        assert_eq!(sewn(&document), [ids[0], ids[2], ids[3], ids[1]]);
    }

    #[test]
    fn what_the_thread_does_after_a_letter_is_a_change_to_a_text_that_isnt_locked() {
        let mut document = Document::new("words");
        let next = crate::lettering::Next::usual().expect("the usual font");
        let id = document.add(next.at(pt(0.0, 0.0), Color::rgb(29, 47, 95)).expect("words"));
        let links = |document: &Document| -> Vec<(usize, Link, bool)> {
            let lettering = document.design.object(id).unwrap().lettering.as_ref().unwrap();
            (lettering.links.iter())
                .map(|link| (link.after, link.how, link.gate.is_some()))
                .collect()
        };
        let letters =
            broidy_engine::text::letters(document.design.object(id).unwrap().lettering.as_ref().unwrap(), fonts())
                .unwrap()
                .len();
        assert!(letters >= 3, "{letters}");
        let outline = document.design.object(id).unwrap().path.clone();

        // Said of a letter with another after it: it has its place
        // between the two, and the text is where it was.
        assert!(document.link_letter(id, 0, Some(Link::Trim)));
        assert!(document.link_letter(id, 1, Some(Link::Run)));
        assert_eq!(links(&document), [(0, Link::Trim, true), (1, Link::Run, true)]);
        assert_eq!(document.design.object(id).unwrap().path, outline);
        // The same again is no change; nor is it of the last letter, of
        // one that isn't there, or of a text that's locked.
        let before = document.design.clone();
        assert!(!document.link_letter(id, 0, Some(Link::Trim)));
        assert!(!document.link_letter(id, letters - 1, Some(Link::Jump)));
        assert!(!document.link_letter(id, letters + 5, Some(Link::Jump)));
        assert!(!document.link_letter(id, letters - 1, None));
        assert_eq!(document.design, before);
        document.set_locked(id, true);
        assert!(!document.link_letter(id, 0, Some(Link::Jump)));
        document.set_locked(id, false);
        // Left to the planner again, nothing's said of it; and each
        // was one change.
        assert!(document.link_letter(id, 0, None));
        assert_eq!(links(&document), [(1, Link::Run, true)]);
        assert!(document.undo());
        assert_eq!(document.design, before);
        // What isn't lettering has no letters.
        let square = document.add(Object::new(
            Outline::rect(Rect::centered(pt(0.0, 30.0), 10.0, 10.0)),
            Stitch::Fill(FillStitch::default()),
            Color::rgb(200, 16, 46),
        ));
        assert!(!document.link_letter(square, 0, Some(Link::Trim)));
    }

    #[test]
    fn an_object_is_picked_along_with_whats_picked_or_let_go_with_its_group() {
        let (mut document, ids) = squares();
        // One, then another with it; and the first let go again.
        document.select(&[ids[1]]);
        assert!(document.toggle_whole(ids[0]));
        assert_eq!(document.selection(), [ids[0], ids[1]]);
        assert!(!document.toggle_whole(ids[1]));
        assert_eq!(document.selection(), [ids[0]]);
        // A group goes whole, either way.
        document.select(&[ids[0], ids[2]]);
        document.group_picked("Group").expect("a group");
        document.select(&[ids[1]]);
        assert!(document.toggle_whole(ids[2]));
        assert_eq!(document.selection(), &ids[..3]);
        assert!(!document.toggle_whole(ids[0]));
        assert_eq!(document.selection(), [ids[1]]);
        // And so it does with what a band reaches, besides what's picked.
        document.select_whole_also(&[ids[0]]);
        assert_eq!(document.selection(), &ids[..3]);
        document.select_whole_also(&[]);
        assert_eq!(document.selection(), &ids[..3]);
    }

    #[test]
    fn objects_are_grouped_put_in_folders_and_sewn_among_a_folders_own() {
        let (mut document, ids) = squares();
        let listed = |document: &Document| document.design.objects.iter().map(|o| o.id).collect::<Vec<_>>();
        let folder_of = |document: &Document, id: ObjectId| document.design.object(id).unwrap().layer;

        // One thing picked is no group; two are, and a click on either
        // then picks both. Ungrouped, they're loose and still picked.
        document.select(&[ids[0]]);
        assert!(!document.can_group() && document.group_picked("Group").is_none());
        document.select(&[ids[0], ids[2]]);
        let group = document.group_picked("Group").expect("a group");
        assert_eq!(document.design.group_info(group).unwrap().name, "Group 1");
        assert_eq!(document.with_their_groups(&[ids[2]]), [ids[0], ids[2]]);
        document.select_whole(&[ids[2]]);
        assert_eq!(document.selection(), [ids[0], ids[2]]);
        // (A group and one more thing make a group of the two.)
        document.select_whole(&[ids[0], ids[1]]);
        assert!(document.can_group());
        let outer = document.group_picked("Group").expect("a group round it");
        assert_eq!(document.design.group_info(outer).unwrap().name, "Group 2");
        assert_eq!(document.with_their_groups(&[ids[1]]), [ids[0], ids[1], ids[2]]);
        assert!(document.ungroup_picked());
        assert_eq!(document.with_their_groups(&[ids[1]]), [ids[1]]);
        assert_eq!(document.with_their_groups(&[ids[0]]), [ids[0], ids[2]]);
        assert!(document.ungroup(group) && !document.can_ungroup());
        assert!(document.undo() && document.undo() && document.undo() && document.undo());
        assert!(document.design.groups.is_empty());

        // A new folder has what's picked in it, sewn after what's in
        // none; another is sewn after it.
        document.select(&[ids[1]]);
        let back = document.add_folder("Folder");
        assert_eq!(document.design.layer(back).unwrap().name, "Folder 1");
        assert_eq!(listed(&document), [ids[0], ids[2], ids[3], ids[1]]);
        document.select(&[ids[3]]);
        let front = document.add_folder("Folder");
        assert_eq!(document.design.layer(front).unwrap().name, "Folder 2");
        assert_eq!(listed(&document), [ids[0], ids[2], ids[1], ids[3]]);

        // Sewn among a folder's own, an object is that folder's; among
        // those in none, in none.
        assert!(document.resequence_before(ids[0], Some(ids[3])));
        assert_eq!(listed(&document), [ids[2], ids[1], ids[0], ids[3]]);
        assert_eq!(folder_of(&document, ids[0]), Some(front));
        assert!(document.resequence_before(ids[0], None));
        assert_eq!(
            (listed(&document), folder_of(&document, ids[0])),
            (vec![ids[2], ids[1], ids[3], ids[0]], Some(front))
        );
        assert!(document.resequence_before(ids[3], Some(ids[2])));
        assert_eq!(
            (listed(&document), folder_of(&document, ids[3])),
            (vec![ids[3], ids[2], ids[1], ids[0]], None)
        );

        // Put in a folder by name, and in none; a folder sewn earlier
        // takes what's in it along.
        assert!(document.move_to_folder(&[ids[2], ids[3]], Some(back)));
        assert_eq!(listed(&document), [ids[1], ids[2], ids[3], ids[0]]);
        assert!(!document.move_to_folder(&[ids[2]], Some(back)));
        assert!(document.move_folder(front, false) && !document.move_folder(front, false));
        assert_eq!(listed(&document), [ids[0], ids[1], ids[2], ids[3]]);
        assert!(document.move_to_folder(&[ids[1]], None));
        assert_eq!(listed(&document), [ids[1], ids[0], ids[2], ids[3]]);

        // Hidden, a folder's objects aren't sewn; removed, they stay;
        // deleted, they go with it.
        let sewn = document.stats.stitches;
        assert!(document.set_folder_hidden(back, true) && document.stats.stitches < sewn);
        assert!(document.set_folder_hidden(back, false) && document.stats.stitches == sewn);
        assert!(document.set_folder_locked(back, true));
        assert!(!document.move_to_folder(&[ids[2]], None), "it's locked there");
        assert!(document.set_folder_locked(back, false));
        assert!(document.rename_folder(back, "Back") && !document.rename_folder(back, "Back"));
        assert!(document.remove_folder(front));
        assert_eq!((document.design.layers.len(), document.design.objects.len()), (1, 4));
        assert_eq!(folder_of(&document, ids[0]), None);
        assert!(document.delete_folder(back));
        assert_eq!(
            (document.design.layers.len(), listed(&document)),
            (0, vec![ids[1], ids[0]])
        );
        assert!(document.undo());
        assert_eq!(document.design.objects.len(), 4);
    }

    #[test]
    fn the_machine_and_how_its_sewn_are_kept_in_the_designs_file() {
        use broidy_engine::machines;
        use broidy_engine::model::{Fabric, Hoop};
        let folder = folder("made-for");
        let file = folder.join("cap.svg");
        let (mut document, _) = squares();
        assert!(document.set_machine(machines::find("janome-550e")));
        assert!(document.set_hoop(Hoop::new(140.0, 200.0)));
        assert!(document.set_fabric(Fabric::Cap));
        assert!(document.set_sewing(|settings| {
            settings.remove_overlaps = false;
            settings.group_threads = true;
            settings.cap_order = true;
            settings.sew_over_fill = true;
            settings.narrow_satin = 1.4;
        }));
        document.save(&file).unwrap();

        let (opened, notes) = Document::open(&file).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(
            opened.design.machine().map(|machine| machine.id.as_str()),
            Some("janome-550e")
        );
        assert_eq!(opened.design.hoop, Hoop::new(140.0, 200.0));
        assert_eq!(opened.design.fabric, Fabric::Cap);
        let set = opened.design.settings;
        assert!(!set.remove_overlaps && set.group_threads && set.cap_order && set.sew_over_fill);
        assert_eq!(set.narrow_satin, 1.4);
        assert_eq!(opened.design, document.design);
        // And it's sewn as it was: the plan follows what was kept.
        assert_eq!(opened.stats.stitches, document.stats.stitches);
        assert_eq!(opened.stats.color_changes, document.stats.color_changes);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
