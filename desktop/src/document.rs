//! The design in the work area: what it is, what it sews, and the file
//! it's kept in.

use broidy_engine::geom::{Point, Rect, Transform};
use broidy_engine::io::{self, SvgOptions};
use broidy_engine::model::{AsDrawn, Color, Design, History, Object, ObjectId, Stitch};
use broidy_engine::plan::{self, Event, Stats, StitchPlan};
use broidy_engine::text::Fonts;
use broidy_engine::weave::Weave;
use std::cell::OnceCell;
use std::path::{Path, PathBuf};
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

/// The design being worked on.
pub struct Document {
    pub design: Design,
    pub plan: StitchPlan,
    pub stats: Stats,
    /// The plan's thread, to draw.
    pub threads: Vec<Thread>,
    /// The design's objects as shapes, to draw: worked out when they're
    /// first asked for, and again after the design has changed.
    flat: OnceCell<Vec<Flat>>,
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
    /// The objects that are picked, in the order they're sewn.
    selection: Vec<ObjectId>,
    /// What the design was before each change, to go back to.
    history: History,
    /// The design as it was opened or last saved: what's different
    /// from it would be lost.
    kept: Design,
    /// The design is different from it. (Told again whenever the design
    /// changes, not each time it's asked: a tab asks at every drawing.)
    unsaved: bool,
}

/// How many changes can be gone back over.
const REMEMBERED: usize = 50;

/// Why a file wasn't opened or saved, in words to show.
pub type Refusal = String;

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
    static FONTS: OnceLock<Fonts> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut fonts = Fonts::new();
        for file in OWN {
            fonts.add(file.to_vec());
        }
        fonts.add_system();
        fonts
    })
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

/// A file read as a design, with what's to be said of the reading.
pub fn read(file: &Path) -> Result<(Design, Kind, Vec<String>), Refusal> {
    let kind = Kind::by_name(file).ok_or_else(|| crate::words::words().not_an_embroidery_file.to_string())?;
    let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
    let name = stem(file);
    match kind {
        Kind::MachineFile => {
            let mut design = io::open_machine_file(&bytes, &extension(file)).map_err(|e| e.to_string())?;
            design.name = name;
            Ok((design, kind, Vec::new()))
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

impl Document {
    /// A new design, with nothing in it, called `name` until it's saved.
    pub fn new(name: &str) -> Document {
        let mut document = Document::of(Design::new(name));
        document.unnamed = true;
        document
    }

    /// A design, planned and ready to show.
    pub fn of(design: Design) -> Document {
        let plan = plan::plan(&design);
        let stats = plan.stats();
        let threads = threads(&plan);
        let jumps = jumps(&plan);
        let events = plan.events();
        Document {
            kept: design.clone(),
            unsaved: false,
            design,
            plan,
            stats,
            threads,
            flat: OnceCell::new(),
            jumps,
            events,
            grid_shown: None,
            planned: planning(),
            file: None,
            folder: None,
            source: None,
            unnamed: false,
            selection: Vec::new(),
            history: History::new(REMEMBERED),
        }
    }

    /// Whether the design has changed since it was opened or last saved,
    /// so that leaving it would lose something. A change gone back over
    /// isn't one.
    pub fn unsaved(&self) -> bool {
        self.unsaved
    }

    /// Works the design's stitches out again, after it's changed. What
    /// was picked and is gone isn't picked any more.
    fn replan(&mut self) {
        self.plan = plan::plan(&self.design);
        self.stats = self.plan.stats();
        self.threads = threads(&self.plan);
        self.flat = OnceCell::new();
        self.jumps = jumps(&self.plan);
        self.events = self.plan.events();
        self.planned = planning();
        let design = &self.design;
        self.selection.retain(|id| design.object(*id).is_some());
        self.unsaved = self.design != self.kept;
    }

    /// Changes the design: one change, to go back over as one. What the
    /// change gives is handed on; where it gives nothing, nothing was
    /// changed, and the design is as it was.
    pub fn change<R>(&mut self, change: impl FnOnce(&mut Design) -> Option<R>) -> Option<R> {
        let before = self.design.clone();
        match change(&mut self.design) {
            Some(done) => {
                self.history.record(before);
                self.replan();
                Some(done)
            }
            None => {
                self.design = before;
                None
            }
        }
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
        let view = self.design.view;
        let undone = self.history.undo(&mut self.design);
        if undone {
            self.design.view = view;
            self.replan();
        }
        undone
    }

    /// Makes the change last gone back over again.
    pub fn redo(&mut self) -> bool {
        let view = self.design.view;
        let redone = self.history.redo(&mut self.design);
        if redone {
            self.design.view = view;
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

    /// The objects that are picked, in the order they're sewn.
    pub fn selection(&self) -> &[ObjectId] {
        &self.selection
    }

    /// Picks these objects, and no others: those of them there are.
    pub fn select(&mut self, ids: &[ObjectId]) {
        self.selection = (self.design.objects.iter())
            .map(|object| object.id)
            .filter(|id| ids.contains(id))
            .collect();
    }

    /// The object a click at a place on the cloth picks, with `reach`
    /// mm to spare: the one in front of those with thread there.
    pub fn object_at(&self, at: Point, reach: f64) -> Option<ObjectId> {
        self.design.object_at(&self.plan, at, reach)
    }

    /// The objects with thread in a box drawn over the cloth.
    pub fn objects_within(&self, within: Rect) -> Vec<ObjectId> {
        self.design.objects_within(&self.plan, within)
    }

    /// The box round what the picked objects sew. None, with nothing
    /// picked, or nothing sewn of it.
    pub fn extent(&self) -> Option<Rect> {
        let round = self.plan.extent_of(&self.selection);
        (!self.selection.is_empty() && !round.is_empty()).then_some(round)
    }

    /// The thread of what's picked: the first of the picked objects'
    /// that isn't locked.
    pub fn thread_picked(&self) -> Option<Color> {
        (self.selection.iter())
            .filter_map(|id| self.design.object(*id))
            .find(|object| !self.design.is_locked(object))
            .map(|object| object.thread)
    }

    /// Sews what's picked in another thread: one change. False, with
    /// nothing picked that isn't in it already.
    pub fn rethread(&mut self, thread: Color) -> bool {
        let picked = self.selection.clone();
        self.change(|design| {
            let mut changed = false;
            for id in &picked {
                let locked = design.object(*id).is_none_or(|object| design.is_locked(object));
                if let Some(object) = design
                    .object_mut(*id)
                    .filter(|object| !locked && object.thread != thread)
                {
                    object.thread = thread;
                    object.spool = None;
                    changed = true;
                }
            }
            changed.then_some(())
        })
        .is_some()
    }

    /// Moves, turns or resizes what's picked: one change.
    pub fn transform_selection(&mut self, by: Transform) -> bool {
        let picked = self.selection.clone();
        self.change(|design| {
            let mut changed = false;
            for id in &picked {
                let locked = design.object(*id).is_none_or(|object| design.is_locked(object));
                if let Some(object) = design.object_mut(*id).filter(|_| !locked) {
                    object.transform(by);
                    changed = true;
                }
            }
            changed.then_some(())
        })
        .is_some()
    }

    /// Takes what's picked out of the design: one change. False, with
    /// nothing picked.
    pub fn delete_selection(&mut self) -> bool {
        let picked = self.selection.clone();
        self.change(|design| {
            let gone = picked.iter().filter(|id| design.remove(**id).is_some()).count();
            (gone > 0).then_some(())
        })
        .is_some()
    }

    /// Adds an object, to be sewn last: one change. It's named after
    /// its stitch where it has no name: the second satin is "Satin 2".
    pub fn add(&mut self, mut object: Object) -> ObjectId {
        if object.name.is_empty() {
            object.name = self.name_for(&object.stitch);
        }
        (self.change(|design| Some(design.add(object)))).expect("an object added is a change")
    }

    /// What a new object sewn with `stitch` is called: numbered among
    /// its own kind, past any number still in use.
    pub fn name_for(&self, stitch: &Stitch) -> String {
        let said = crate::words::words();
        let alike = |object: &&Object| object.stitch.kind() == stitch.kind();
        let mut number = self.design.objects.iter().filter(alike).count() + 1;
        loop {
            let name = said.object_name(stitch.kind(), number);
            if !self.design.objects.iter().any(|object| object.name == name) {
                return name;
            }
            number += 1;
        }
    }

    /// Opens a file: a design, a machine file, or a drawing to make a
    /// design of. With it comes what was left out in the reading.
    pub fn open(file: &Path) -> Result<(Document, Vec<String>), Refusal> {
        let (design, kind, notes) = read(file)?;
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
        if self.unnamed || self.design.name.is_empty() {
            self.design.name = stem(file);
        }
        std::fs::write(file, io::design_to_svg(&self.design)).map_err(|e| e.to_string())?;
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
    use broidy_engine::geom::{Path as Outline, pt};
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
        std::fs::write(&file, formats::write(&sewn, Format::Pes, Lock::NONE)).unwrap();

        let (document, _) = Document::open(&file).unwrap();
        assert_eq!(document.title(), "Leaf");
        // Save has nowhere to write yet: the machine file is left alone.
        assert_eq!(document.file, None);
        assert_eq!(document.folder.as_deref(), Some(folder.as_path()));
        assert_eq!(document.stats.stitches, sewn.stitch_count());
        assert_eq!(document.colors().len(), 2);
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
        assert!(document.rethread(Color::BLACK));
        assert_eq!(document.colors(), [Color::BLACK]);
        assert!(!document.rethread(Color::BLACK));
        assert!(document.undo() && document.undo());
        assert_eq!(document.design, sample());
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
}
