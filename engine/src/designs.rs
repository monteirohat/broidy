//! The catalog of designs: embroidery designs to download, as kept in
//! the `designs` folder of Broidy's repository and read by an app from
//! there, so a design added to it is there to download without a new
//! app. It's the catalog of shapes over again ([`crate::shapes::catalog`]),
//! for whole designs.
//!
//! The folder holds one file for each design (the SVG Broidy keeps a
//! design in, with everything it's made of) and an index, `index.json`:
//! the groups the designs are shown in, and for each design what it
//! goes by, its file, its group, what it's called in each language, and
//! what's said of it before it's downloaded, worked out from the file
//! (see [`facts_of_design`]): the hoop it's for, how large what's sewn
//! is, how many stitches and how many threads.
//!
//! ```json
//! {
//!   "version": 1,
//!   "groups": [{ "id": "patches", "title": { "en": "Patches", "pt-BR": "Patches" } }],
//!   "designs": [{
//!     "id": "heart-patch", "file": "patches/heart-patch.svg", "group": "patches",
//!     "title": { "en": "Heart Patch", "pt-BR": "Patch de coração" },
//!     "hoop": [100.0, 100.0], "size": [60.0, 55.2], "stitches": 4210, "colors": 2
//!   }]
//! }
//! ```
//!
//! A catalog of a later version than this engine knows is read for what
//! it can be: what's new in it is passed over.

use crate::io::{self, SvgOptions};
use crate::plan;
pub use crate::shapes::catalog::{
    CatalogError, CatalogGroup, FIRST_LANGUAGE, LANGUAGES, MORE_LANGUAGES, Names, said_in,
};
use crate::text::Fonts;
use serde::{Deserialize, Serialize};

/// The version of the catalog this engine writes.
pub const VERSION: u32 = 1;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Catalog {
    pub version: u32,
    /// The groups, in the order they're shown.
    #[serde(default)]
    pub groups: Vec<CatalogGroup>,
    /// The designs, in the order they're shown in their groups.
    #[serde(default)]
    pub designs: Vec<CatalogDesign>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CatalogDesign {
    /// What it goes by, for good: `heart-patch`.
    pub id: String,
    /// Its file, from the folder the index is in.
    pub file: String,
    /// The group it's shown in.
    pub group: String,
    pub title: Names,
    /// The hoop it's made for, across and down, mm.
    #[serde(default)]
    pub hoop: [f64; 2],
    /// How large what it sews is, across and down, mm.
    #[serde(default)]
    pub size: [f64; 2],
    /// How many stitches it sews.
    #[serde(default)]
    pub stitches: usize,
    /// How many threads it's sewn in.
    #[serde(default)]
    pub colors: usize,
}

/// What's said of a design before it's downloaded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Facts {
    pub hoop: [f64; 2],
    pub size: [f64; 2],
    pub stitches: usize,
    pub colors: usize,
}

impl CatalogDesign {
    /// What it's called in `language` (see [`said_in`]).
    pub fn title_in(&self, language: &str) -> &str {
        said_in(&self.title, language)
    }

    /// What's said of it, as the catalog has it.
    pub fn facts(&self) -> Facts {
        Facts {
            hoop: self.hoop,
            size: self.size,
            stitches: self.stitches,
            colors: self.colors,
        }
    }

    /// Whether it's one there is to download: with something to go by,
    /// a file, and something sewn.
    fn usable(&self) -> bool {
        !self.id.is_empty() && good_file(&self.file) && self.stitches > 0
    }
}

/// What a design can go by: letters and digits, with dashes between.
fn good_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && !id.ends_with('-')
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// A file a design can be kept in: an SVG in the catalog's folder or
/// under it, named in letters, digits, dashes, dots and underlines,
/// with nothing in its way that leads out of the folder.
fn good_file(file: &str) -> bool {
    let named = |part: &str| {
        !part.is_empty()
            && !part.starts_with('.')
            && (part.chars()).all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    file.to_ascii_lowercase().ends_with(".svg") && file.split('/').all(named)
}

/// Round to a tenth of a millimetre: as a size is kept.
fn tenth(mm: f64) -> f64 {
    (mm * 10.0).round() / 10.0
}

/// What's said of the design a file holds, worked out from it: read as
/// an app reads it, with `fonts` for its lettering, and its stitches
/// worked out. An error, of a file that isn't a design Broidy kept, or
/// can't be read, or sews nothing.
pub fn facts_of_design(svg: &[u8], fonts: &Fonts) -> Result<Facts, String> {
    if !io::is_design_svg(svg) {
        return Err("it isn't a design saved by Broidy".to_string());
    }
    let options = SvgOptions {
        fonts: fonts.clone(),
        ..SvgOptions::default()
    };
    let (design, notes) = io::design_from_svg(svg, "design", &options).map_err(|e| e.to_string())?;
    if let Some(note) = notes.first() {
        return Err(format!("it isn't read whole: {note}"));
    }
    let sewn = plan::plan(&design);
    let stats = sewn.stats();
    if stats.stitches == 0 {
        return Err("nothing's sewn in it".to_string());
    }
    let mut threads = stats.colors.clone();
    threads.sort_by_key(|color| (color.r, color.g, color.b));
    threads.dedup();
    Ok(Facts {
        hoop: [tenth(design.hoop.width), tenth(design.hoop.height)],
        size: [tenth(stats.bounds.width()), tenth(stats.bounds.height())],
        stitches: stats.stitches,
        colors: threads.len(),
    })
}

impl Catalog {
    /// A catalog as an app downloads it, with only the designs there
    /// are to use: each with an id not taken by one before it, a file
    /// in the catalog's folder and something sewn. (One that isn't is
    /// passed over, not the catalog.) A design in a group the catalog
    /// doesn't name is in a group of that name.
    pub fn read(json: &[u8]) -> Result<Catalog, CatalogError> {
        let mut catalog = Catalog::from_json(json)?;
        let mut seen = std::collections::HashSet::new();
        catalog
            .designs
            .retain(|design| design.usable() && seen.insert(design.id.clone()));
        for design in &catalog.designs {
            if !catalog.groups.iter().any(|group| group.id == design.group) {
                let title = Names::from([(FIRST_LANGUAGE.to_string(), design.group.clone())]);
                catalog.groups.push(CatalogGroup {
                    id: design.group.clone(),
                    title,
                });
            }
        }
        Ok(catalog)
    }

    /// A catalog as it's written, every design in it as it is (see
    /// [`Catalog::problems`] for what's wrong with them): to keep it.
    pub fn from_json(json: &[u8]) -> Result<Catalog, CatalogError> {
        serde_json::from_slice(json).map_err(|e| CatalogError::Unreadable(e.to_string()))
    }

    /// The catalog as it's kept: JSON, two spaces in, and a line at its
    /// end.
    pub fn to_json(&self) -> String {
        let mut json = serde_json::to_string_pretty(self).unwrap_or_default();
        json.push('\n');
        json
    }

    /// The design that goes by `id`.
    pub fn design(&self, id: &str) -> Option<&CatalogDesign> {
        self.designs.iter().find(|design| design.id == id)
    }

    /// What's in the way of publishing the catalog as it is, each said
    /// in a line: ids not there or said twice, groups not named, names
    /// not in every one of [`LANGUAGES`], files that aren't in the
    /// folder, designs that sew nothing. None, where it's ready.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let mut groups = std::collections::HashSet::new();
        for group in &self.groups {
            if group.id.is_empty() || !groups.insert(group.id.as_str()) {
                problems.push(format!("group {:?}: its id is empty or said twice", group.id));
            }
            for language in LANGUAGES {
                if group.title.get(language).is_none_or(|said| said.trim().is_empty()) {
                    problems.push(format!("group {:?}: no title in {language}", group.id));
                }
            }
        }
        let mut ids = std::collections::HashSet::new();
        for design in &self.designs {
            let id = &design.id;
            if !good_id(id) {
                problems.push(format!("design {id:?}: an id is letters, digits and dashes"));
            }
            if !ids.insert(id.as_str()) {
                problems.push(format!("design {id:?}: said twice"));
            }
            if !groups.contains(design.group.as_str()) {
                problems.push(format!(
                    "design {id:?}: its group {:?} isn't one of the groups",
                    design.group
                ));
            }
            for language in LANGUAGES {
                if design.title.get(language).is_none_or(|said| said.trim().is_empty()) {
                    problems.push(format!("design {id:?}: no title in {language}"));
                }
            }
            if !good_file(&design.file) {
                problems.push(format!(
                    "design {id:?}: its file {:?} isn't an SVG in the catalog's folder",
                    design.file
                ));
            }
            if design.stitches == 0 {
                problems.push(format!("design {id:?}: nothing's sewn in it"));
            }
        }
        problems
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, Rect, pt};
    use crate::model::{Color, Design, FillStitch, Object, RunStitch, Stitch};

    fn names(en: &str, pt: &str) -> Names {
        Names::from([
            ("en".to_string(), en.to_string()),
            ("pt-BR".to_string(), pt.to_string()),
        ])
    }

    /// A design of a square in one thread and a line across it in
    /// another, as Broidy keeps it.
    fn kept() -> Vec<u8> {
        let mut design = Design::new("square");
        design.add(Object::new(
            Path::rect(Rect::new(pt(-15.0, -10.0), pt(15.0, 10.0))),
            Stitch::Fill(FillStitch::default()),
            Color::rgb(27, 42, 73),
        ));
        design.add(Object::new(
            Path::line(pt(-20.0, 0.0), pt(20.0, 0.0)),
            Stitch::Run(RunStitch::default()),
            Color::rgb(200, 16, 46),
        ));
        io::design_to_svg(&design).into_bytes()
    }

    fn design(id: &str, file: &str) -> CatalogDesign {
        CatalogDesign {
            id: id.to_string(),
            file: file.to_string(),
            group: "patches".to_string(),
            title: names("Square", "Quadrado"),
            hoop: [100.0, 100.0],
            size: [40.0, 20.0],
            stitches: 900,
            colors: 2,
        }
    }

    #[test]
    fn whats_said_of_a_design_is_worked_out_from_its_file() {
        let facts = facts_of_design(&kept(), &Fonts::new()).unwrap();
        assert_eq!(facts.hoop, [100.0, 100.0]);
        assert!(
            (facts.size[0] - 40.0).abs() < 1.0 && (facts.size[1] - 20.0).abs() < 1.0,
            "{facts:?}"
        );
        assert!(facts.stitches > 100, "{facts:?}");
        assert_eq!(facts.colors, 2);
        // A drawing that Broidy didn't keep isn't a design to offer;
        // nor is one with nothing sewn, nor what's no drawing at all.
        let drawing =
            br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="5" height="5"/></svg>"#;
        assert!(facts_of_design(drawing, &Fonts::new()).is_err());
        let empty = io::design_to_svg(&Design::new("empty")).into_bytes();
        assert!(facts_of_design(&empty, &Fonts::new()).is_err());
        assert!(facts_of_design(b"not a drawing", &Fonts::new()).is_err());
    }

    #[test]
    fn a_catalog_is_read_for_the_designs_there_are_to_use() {
        let mut catalog = Catalog {
            version: VERSION,
            groups: vec![CatalogGroup {
                id: "patches".to_string(),
                title: names("Patches", "Patches"),
            }],
            designs: vec![
                design("square", "patches/square.svg"),
                // Said twice, sewing nothing, kept out of the folder,
                // or no SVG: passed over.
                design("square", "patches/square-2.svg"),
                CatalogDesign {
                    stitches: 0,
                    ..design("nothing", "patches/nothing.svg")
                },
                design("out", "../out.svg"),
                design("hidden", "patches/.hidden.svg"),
                design("picture", "patches/picture.png"),
                CatalogDesign {
                    group: "flowers".to_string(),
                    ..design("daisy", "flowers/daisy.svg")
                },
            ],
        };
        assert_eq!(catalog.problems().len(), 6, "{:?}", catalog.problems());
        let read = Catalog::read(catalog.to_json().as_bytes()).unwrap();
        let ids: Vec<&str> = read.designs.iter().map(|design| design.id.as_str()).collect();
        assert_eq!(ids, ["square", "daisy"]);
        assert_eq!(read.design("square").unwrap().file, "patches/square.svg");
        // (A group the catalog didn't name is one of that name.)
        assert_eq!(read.groups.len(), 2);
        assert_eq!(read.groups[1].title_in("pt-BR"), "flowers");
        assert_eq!(read.design("daisy").unwrap().title_in("pt-BR"), "Quadrado");
        // Ready, with only what's right in it; and what isn't a catalog
        // is said to be none.
        catalog.designs.truncate(1);
        assert!(catalog.problems().is_empty());
        assert_eq!(Catalog::from_json(catalog.to_json().as_bytes()).unwrap(), catalog);
        assert!(Catalog::read(b"[]").is_err());
        // One from a later engine is read for what it can be.
        let later = br#"{"version": 9, "new": true, "designs": [{"id": "a", "file": "a.svg", "group": "g", "title": {"en": "A"}, "stitches": 5, "thread": "x"}]}"#;
        let read = Catalog::read(later).unwrap();
        assert_eq!((read.version, read.designs.len(), read.groups.len()), (9, 1, 1));
    }
}
