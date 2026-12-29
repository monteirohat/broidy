//! The catalog of shapes: every ready shape there is, as kept in the
//! `shapes` folder of Broidy's repository and read by an app from there,
//! so a shape added to it is there to download without a new app.
//!
//! The folder holds one drawing (SVG) for each shape and an index,
//! `index.json`: the groups the shapes are shown in, and for each shape
//! what it goes by, its drawing, its group, what it's called in each
//! language, and its outline, worked out from the drawing (see
//! [`outline_of_drawing`]) so an app has it without reading the drawing.
//!
//! ```json
//! {
//!   "version": 1,
//!   "groups": [{ "id": "animals", "title": { "en": "Animals", "pt-BR": "Animais" } }],
//!   "shapes": [{
//!     "id": "fox", "file": "animals/fox.svg", "group": "animals",
//!     "title": { "en": "Fox", "pt-BR": "Raposa" },
//!     "outline": "0,-5000 …"
//!   }]
//! }
//! ```
//!
//! A shape that's more than an outline to fill (see [`Emblem`]) has
//! `emblem` in place of an outline, and its `outline` empty:
//!
//! ```json
//! {
//!   "id": "round-badge-1", "file": "patches/round-badge-1.svg", "group": "patches",
//!   "title": { "en": "Round badge 1", "pt-BR": "Emblema redondo 1" },
//!   "outline": "",
//!   "emblem": {
//!     "line": "0,-5000 …",
//!     "parts": [
//!       { "kind": "circle", "radius": 0.3 },
//!       { "kind": "words", "radius": 0.35, "height": 0.09 }
//!     ]
//!   }
//! }
//! ```
//!
//! A shape that's a drawing of lines (see [`Lines`]) has `lines` in place
//! of an outline, and its `outline` empty: its lines, all together in
//! the box, and the size they were drawn at, mm.
//!
//! ```json
//! {
//!   "id": "pine-sprig", "file": "christmas/pine-sprig.svg", "group": "christmas",
//!   "title": { "en": "Pine sprig", "pt-BR": "Ramo de pinheiro" },
//!   "outline": "",
//!   "lines": { "size": 113.6, "paths": ["-3712,2081 …"] }
//! }
//! ```
//!
//! A catalog of a later version than this engine knows is read for what
//! it can be: what's new in it is passed over. (So an app from before
//! there were emblems, or drawings of lines, which takes a shape by its
//! outline, passes them over.)

use super::{Emblem, Lines, fitted, outline_from, outline_kept};
use crate::geom::{Point, Rect, polyline};
use crate::text::Fonts;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The version of the catalog this engine writes.
pub const VERSION: u32 = 1;

/// The language every name is said in, whatever else: an app's last
/// resort.
pub const FIRST_LANGUAGE: &str = "en";

/// The languages every name must be said in, for the catalog to be
/// published (see [`Catalog::problems`]).
pub const LANGUAGES: [&str; 2] = ["en", "pt-BR"];

/// The other languages a name may be said in: the rest of those an app
/// speaks. A name not said in one of them is said in
/// [`FIRST_LANGUAGE`] there (see [`said_in`]).
pub const MORE_LANGUAGES: [&str; 11] = ["de", "es", "fr", "it", "nl", "pl", "tr", "ru", "ja", "zh-Hans", "ko"];

/// What a name is in each language: by language tag (`en`, `pt-BR`).
pub type Names = BTreeMap<String, String>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Catalog {
    pub version: u32,
    /// The groups, in the order they're shown.
    #[serde(default)]
    pub groups: Vec<CatalogGroup>,
    /// The shapes, in the order they're shown in their groups.
    #[serde(default)]
    pub shapes: Vec<CatalogShape>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CatalogGroup {
    pub id: String,
    pub title: Names,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CatalogShape {
    /// What it goes by, for good: `whale`, `star-3`.
    pub id: String,
    /// Its drawing, from the folder the index is in.
    pub file: String,
    /// The group it's shown in.
    pub group: String,
    pub title: Names,
    /// The way round it, as an outline is kept ([`outline_kept`]): one
    /// line round, in a box one unit a side about zero, y down. Empty,
    /// of an emblem or a drawing of lines.
    #[serde(default)]
    pub outline: String,
    /// What it is where it isn't an outline to fill: its line, and
    /// what's within it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emblem: Option<Emblem>,
    /// What it is where it's a drawing of lines: they, and the size
    /// they were drawn at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<Lines>,
}

impl CatalogShape {
    /// The way round it: none, where what's kept isn't an outline (as
    /// of an emblem: see [`CatalogShape::line`]).
    pub fn outline(&self) -> Vec<Point> {
        let outline = outline_from(&self.outline);
        if usable(&outline) { outline } else { Vec::new() }
    }

    /// The line round it, whichever it is: its outline, or an emblem's
    /// line. None, where what's kept isn't one, and of a drawing of
    /// lines (see [`CatalogShape::drawn_lines`]).
    pub fn line(&self) -> Vec<Point> {
        match &self.emblem {
            Some(emblem) => Some(emblem.line()).filter(|line| usable(line)).unwrap_or_default(),
            None => self.outline(),
        }
    }

    /// Its lines, of a drawing of lines that's sound. (None, of one
    /// that isn't, and of another shape.)
    pub fn drawn_lines(&self) -> Option<&Lines> {
        self.lines.as_ref().filter(|lines| lines.problem().is_none())
    }

    /// Whether it's a shape there is to use: one with an outline, an
    /// emblem's line, or sound lines.
    fn usable(&self) -> bool {
        !self.line().is_empty() || self.drawn_lines().is_some()
    }

    /// What it's called in `language` (see [`said_in`]).
    pub fn title_in(&self, language: &str) -> &str {
        said_in(&self.title, language)
    }
}

impl CatalogGroup {
    pub fn title_in(&self, language: &str) -> &str {
        said_in(&self.title, language)
    }
}

/// What a name is in `language` (`pt-BR`): in it, or else in another of
/// its kind (`pt`), or else in [`FIRST_LANGUAGE`], or else in whichever
/// it's said in. Empty, said in none.
pub fn said_in<'a>(names: &'a Names, language: &str) -> &'a str {
    let base = |tag: &str| tag.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
    let wanted = base(language);
    (names.get(language))
        .or_else(|| {
            (names.iter())
                .find(|(tag, _)| tag.eq_ignore_ascii_case(language))
                .map(|(_, said)| said)
        })
        .or_else(|| {
            (names.iter())
                .find(|(tag, _)| base(tag) == wanted)
                .map(|(_, said)| said)
        })
        .or_else(|| names.get(FIRST_LANGUAGE))
        .or_else(|| names.values().next())
        .map_or("", String::as_str)
}

/// An outline fit to be a shape: three points or more, all of them
/// numbers, filling a box one unit a side about zero, and going round
/// something.
fn usable(outline: &[Point]) -> bool {
    if outline.len() < 3 || !outline.iter().all(|p| p.is_finite()) {
        return false;
    }
    let bounds = Rect::of(outline);
    // (Kept to ten-thousandths: as near as that.)
    let side = bounds.width().max(bounds.height());
    (side - 1.0).abs() < 2e-3 && bounds.center().length() < 2e-3 && polyline::signed_area(outline).abs() > 1e-3
}

/// What's wrong with a catalog as it's read.
#[derive(Clone, Debug, PartialEq)]
pub enum CatalogError {
    /// It isn't a catalog: not JSON, or not one like this.
    Unreadable(String),
}

impl std::fmt::Display for CatalogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CatalogError::Unreadable(why) => write!(f, "not a catalog of shapes: {why}"),
        }
    }
}

impl std::error::Error for CatalogError {}

impl Catalog {
    /// A catalog as an app downloads it, with only the shapes there are
    /// to use: each with an outline (or an emblem's line, or lines), an
    /// id, and an id not taken by one before it. (One that isn't is passed over,
    /// not the catalog.) A shape in a group the catalog doesn't name is
    /// in a group of that name.
    pub fn read(json: &[u8]) -> Result<Catalog, CatalogError> {
        let mut catalog = Catalog::from_json(json)?;
        let mut seen = std::collections::HashSet::new();
        catalog
            .shapes
            .retain(|shape| !shape.id.is_empty() && shape.usable() && seen.insert(shape.id.clone()));
        for shape in &catalog.shapes {
            if !catalog.groups.iter().any(|group| group.id == shape.group) {
                let title = Names::from([(FIRST_LANGUAGE.to_string(), shape.group.clone())]);
                catalog.groups.push(CatalogGroup {
                    id: shape.group.clone(),
                    title,
                });
            }
        }
        Ok(catalog)
    }

    /// A catalog as it's written, every shape in it as it is (see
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

    /// The shape that goes by `id`.
    pub fn shape(&self, id: &str) -> Option<&CatalogShape> {
        self.shapes.iter().find(|shape| shape.id == id)
    }

    /// What's in the way of publishing the catalog as it is, each said
    /// in a line: ids not there or said twice, groups not named, names
    /// not in every one of [`LANGUAGES`], outlines that aren't, emblems
    /// whose parts aren't within them, lines that aren't. None, where
    /// it's ready.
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
        for shape in &self.shapes {
            let id = &shape.id;
            if !good_id(id) {
                problems.push(format!("shape {id:?}: an id is letters, digits and dashes"));
            }
            if !ids.insert(id.as_str()) {
                problems.push(format!("shape {id:?}: said twice"));
            }
            if !groups.contains(shape.group.as_str()) {
                problems.push(format!(
                    "shape {id:?}: its group {:?} isn't one of the groups",
                    shape.group
                ));
            }
            for language in LANGUAGES {
                if shape.title.get(language).is_none_or(|said| said.trim().is_empty()) {
                    problems.push(format!("shape {id:?}: no title in {language}"));
                }
            }
            if shape.file.is_empty() {
                problems.push(format!("shape {id:?}: no drawing"));
            }
            if let Some(lines) = &shape.lines {
                if let Some(why) = lines.problem() {
                    problems.push(format!("shape {id:?}: {why}"));
                }
                // (An app from before there were drawings of lines takes
                // a shape by its outline: it's to pass this one over.)
                if !shape.outline.is_empty() || shape.emblem.is_some() {
                    problems.push(format!("shape {id:?}: a drawing of lines has nothing beside its lines"));
                }
                continue;
            }
            match &shape.emblem {
                None if shape.outline().is_empty() => {
                    problems.push(format!("shape {id:?}: its outline isn't one"));
                }
                None => {}
                Some(emblem) => {
                    if shape.line().is_empty() {
                        problems.push(format!("shape {id:?}: its emblem's line isn't one"));
                    }
                    // (An app from before there were emblems takes a
                    // shape by its outline: it's to pass this one over.)
                    if !shape.outline.is_empty() {
                        problems.push(format!("shape {id:?}: an emblem has no outline beside its line"));
                    }
                    if let Some(why) = emblem.problem() {
                        problems.push(format!("shape {id:?}: {why}"));
                    }
                }
            }
        }
        problems
    }
}

/// What a shape can go by: letters and digits, with dashes between
/// (`whale`, `whaleTail`, `star-3`).
fn good_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && !id.ends_with('-')
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// The outline of the one shape a drawing is of (see
/// [`super::in_drawing`]), as it's kept in a catalog: fitted to its box
/// and written to ten-thousandths. An error, of a drawing that can't be
/// read, or is of no shape, or of more than one.
pub fn outline_of_drawing(svg: &[u8]) -> Result<String, String> {
    let found = super::in_drawing(svg, &Fonts::new());
    match found.as_slice() {
        [] => Err("nothing's drawn in it, or it can't be read".to_string()),
        [one] => {
            // (Kept to ten-thousandths, and read back as it'll be used.)
            let kept = outline_kept(&fitted(one));
            if usable(&outline_from(&kept)) {
                Ok(kept)
            } else {
                Err("its outline goes round nothing".to_string())
            }
        }
        more => Err(format!(
            "it's of {} shapes apart from each other: a drawing is of one",
            more.len()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A drawing of a square `side` a side, and of a disc beside it if
    /// `and_disc`.
    fn drawing(and_disc: bool) -> Vec<u8> {
        let disc = if and_disc {
            r#"<circle cx="80" cy="20" r="10"/>"#
        } else {
            ""
        };
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><rect x="10" y="30" width="40" height="20"/>{disc}</svg>"#
        )
        .into_bytes()
    }

    fn names(en: &str, pt: &str) -> Names {
        Names::from([
            ("en".to_string(), en.to_string()),
            ("pt-BR".to_string(), pt.to_string()),
        ])
    }

    #[test]
    fn a_drawing_of_one_shape_is_its_outline_and_of_more_or_none_isnt() {
        let kept = outline_of_drawing(&drawing(false)).unwrap();
        let outline = outline_from(&kept);
        // Twice as wide as tall, filling its box.
        let b = Rect::of(&outline);
        assert!(
            (b.width() - 1.0).abs() < 1e-3 && (b.height() - 0.5).abs() < 1e-3,
            "{b:?}"
        );
        assert!(outline_of_drawing(&drawing(true)).unwrap_err().contains("2 shapes"));
        assert!(outline_of_drawing(b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>").is_err());
        assert!(outline_of_drawing(b"not a drawing").is_err());
    }

    #[test]
    fn a_catalog_is_read_for_the_shapes_there_are_to_use() {
        let square = outline_of_drawing(&drawing(false)).unwrap();
        let shape = |id: &str, group: &str, outline: &str| CatalogShape {
            id: id.to_string(),
            file: format!("{group}/{id}.svg"),
            group: group.to_string(),
            title: names("Box", "Caixa"),
            outline: outline.to_string(),
            emblem: None,
            lines: None,
        };
        // A line with a circle within it, and one whose circle is
        // outside it, with an outline beside its line.
        let emblem = |id: &str, radius: f64, outline: &str| CatalogShape {
            outline: outline.to_string(),
            emblem: Some(Emblem {
                line: square.clone(),
                parts: vec![super::super::Part::Circle { radius }],
            }),
            ..shape(id, "basic", "")
        };
        // Lines (of a V, 40 mm across), with an outline beside them or
        // not; and lines that aren't.
        let v = Lines {
            size: 40.0,
            paths: vec!["-5000,-2500 0,2500 5000,-2500".to_string()],
        };
        let drawn = |id: &str, lines: &Lines, outline: &str| CatalogShape {
            lines: Some(lines.clone()),
            ..shape(id, "basic", outline)
        };
        let catalog = Catalog {
            version: VERSION,
            groups: vec![CatalogGroup {
                id: "basic".into(),
                title: names("Basic", "Básicas"),
            }],
            shapes: vec![
                shape("box", "basic", &square),
                // Said twice: the first is kept.
                shape("box", "basic", "0,0 1,1"),
                // No outline, and one that's a line.
                shape("empty", "basic", ""),
                shape("line", "basic", "-5000,0 5000,0 0,0"),
                // In a group not named.
                shape("box-2", "boxes", &square),
                emblem("ring", 0.3, ""),
                emblem("ring-2", 0.8, &square),
                drawn("v", &v, ""),
                drawn("v-2", &v, &square),
                drawn("v-3", &Lines::default(), ""),
            ],
        };
        let json = catalog.to_json();
        assert!(json.ends_with("}\n") && json.contains("\n  \"version\": 1,"));
        let read = Catalog::read(json.as_bytes()).unwrap();
        let ids: Vec<&str> = read.shapes.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["box", "box-2", "ring", "ring-2", "v", "v-2"]);
        assert_eq!(read.shape("box").unwrap().outline().len(), 4);
        // An emblem is kept with its line and its parts, and has no
        // outline: its line is the way round it.
        assert!(json.contains("\"emblem\": {\n        \"line\": \""));
        assert_eq!(json.matches("\"emblem\"").count(), 2);
        let ring = read.shape("ring").unwrap();
        assert_eq!((ring.outline().len(), ring.line().len()), (0, 4));
        assert_eq!(ring.emblem.as_ref().unwrap().parts.len(), 1);
        assert_eq!(read.shape("box").unwrap().line().len(), 4);
        // Lines are kept with the size they were drawn at, and have no
        // outline, nor a line round them: an app that takes a shape by
        // either passes them over.
        assert!(json.contains("\"lines\": {\n        \"size\": 40.0,\n        \"paths\": ["));
        let v = read.shape("v").unwrap();
        assert_eq!((v.outline().len(), v.line().len()), (0, 0));
        assert_eq!(v.drawn_lines().map(|lines| lines.lines().len()), Some(1));
        assert!(read.shape("box").unwrap().drawn_lines().is_none());
        // The group not named is one, by its id.
        assert_eq!(read.groups.len(), 2);
        assert_eq!(read.groups[1].title_in("pt-BR"), "boxes");
        // What's wrong with it, for publishing.
        let problems = catalog.problems();
        for said in [
            "shape \"box\": said twice",
            "shape \"empty\": its outline isn't one",
            "shape \"line\": its outline isn't one",
            "shape \"box-2\": its group \"boxes\" isn't one of the groups",
            "shape \"ring-2\": an emblem has no outline beside its line",
            "shape \"ring-2\": a circle of radius 0.8 isn't within it",
            "shape \"v-2\": a drawing of lines has nothing beside its lines",
            "shape \"v-3\": its lines aren't lines",
        ] {
            assert!(problems.iter().any(|p| p == said), "{said}: {problems:?}");
        }
        assert_eq!(problems.len(), 9, "{problems:?}");
        // What isn't a catalog isn't read.
        assert!(Catalog::read(b"<html>").is_err());
        // One of a later version, with more to it, is read for what it can.
        let later = br#"{"version": 2, "sizes": [1, 2], "shapes": [{"id": "box", "file": "b.svg", "group": "basic", "title": {"en": "Box"}, "outline": "-5000,-2500 5000,-2500 5000,2500 -5000,2500", "tags": ["x"]}]}"#;
        assert_eq!(Catalog::read(later).unwrap().shapes.len(), 1);
    }

    #[test]
    fn a_name_is_said_in_the_language_asked_or_the_nearest_there_is() {
        let said = names("Fox", "Raposa");
        assert_eq!(said_in(&said, "pt-BR"), "Raposa");
        assert_eq!(said_in(&said, "pt_BR"), "Raposa");
        assert_eq!(said_in(&said, "pt-PT"), "Raposa");
        assert_eq!(said_in(&said, "pt"), "Raposa");
        assert_eq!(said_in(&said, "en-GB"), "Fox");
        assert_eq!(said_in(&said, "de"), "Fox");
        let only = Names::from([("fr".to_string(), "Renard".to_string())]);
        assert_eq!(said_in(&only, "de"), "Renard");
        assert_eq!(said_in(&Names::new(), "de"), "");
    }
}
