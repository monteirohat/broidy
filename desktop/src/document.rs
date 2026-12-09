//! The design in the work area: what it is, what it sews, and the file
//! it's kept in.

use broidy_engine::geom::Rect;
use broidy_engine::io::{self, SvgOptions};
use broidy_engine::model::{Color, Design};
use broidy_engine::plan::{self, Stats, StitchPlan};
use broidy_engine::text::Fonts;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// A length of thread lying on the cloth, as it's shown: millimetres
/// from the hoop's middle.
pub struct Thread {
    pub color: Color,
    pub points: Vec<[f32; 2]>,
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
}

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
fn fonts() -> &'static Fonts {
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
        Document {
            design,
            plan,
            stats,
            threads,
            file: None,
            folder: None,
            source: None,
            unnamed: false,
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

/// A plan's thread as it lies on the cloth: each run a line, and where
/// the needle is carried to the next without a cut, the thread between.
pub fn threads(plan: &StitchPlan) -> Vec<Thread> {
    let mut threads = Vec::new();
    for block in &plan.blocks {
        let mut last = None;
        for run in &block.runs {
            let carried_from = if run.carried { last } else { None };
            let points: Vec<[f32; 2]> = carried_from
                .iter()
                .chain(&run.points)
                .map(|p| [p.x as f32, p.y as f32])
                .collect();
            last = run.points.last().copied().or(last);
            if points.len() < 2 {
                continue;
            }
            let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
            for p in &points {
                low = [low[0].min(p[0]), low[1].min(p[1])];
                high = [high[0].max(p[0]), high[1].max(p[1])];
            }
            threads.push(Thread {
                color: block.color,
                points,
                bounds: Rect::new(
                    broidy_engine::geom::pt(f64::from(low[0]), f64::from(low[1])),
                    broidy_engine::geom::pt(f64::from(high[0]), f64::from(high[1])),
                ),
            });
        }
    }
    threads
}

#[cfg(test)]
mod tests {
    use super::*;
    use broidy_engine::formats::{self, Format};
    use broidy_engine::geom::{Path as Outline, pt};
    use broidy_engine::model::{Lock, Object, RunStitch, Stitch};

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
                runs: vec![run(0.0, false), run(10.0, true), run(30.0, false)],
            }],
            notes: Vec::new(),
        };
        let threads = threads(&plan);
        assert_eq!(threads.len(), 3);
        assert_eq!(threads[1].points, vec![[2.0, 0.0], [10.0, 0.0], [12.0, 0.0]]);
        assert_eq!(threads[2].points, vec![[30.0, 0.0], [32.0, 0.0]]);
    }
}
