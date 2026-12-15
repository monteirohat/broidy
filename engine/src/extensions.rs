//! Extensions: programs of someone's own that work on a design through
//! an app's MCP server, a folder each. What's here is what an extension
//! says of itself, and the catalog of the ones there are to download.
//! (Running one is an app's: the engine starts nothing.)
//!
//! An extension's folder has an `extension.json` in it ([`Manifest`]):
//! what it's called, the program it runs, whether it changes the design,
//! and what it's to be asked before it runs.
//!
//! The catalog is the `extensions` folder of Broidy's repository, read
//! by an app from there, so an extension added to it is there to
//! download without a new app: a folder for each extension, as it's
//! kept on a computer, and an index, `index.json` ([`Catalog`]), which
//! says of each what it goes by (its folder's name), what its
//! `extension.json` says of it, and its files, each to be downloaded
//! from beside the index:
//!
//! ```json
//! {
//!   "version": 1,
//!   "extensions": [{
//!     "id": "scatter-stars", "name": "Scatter Stars",
//!     "description": "Scatters stars over the hoop.",
//!     "version": "1.0", "author": "The Broidy authors", "changes": true,
//!     "files": ["extension.json", "scatter.py"]
//!   }]
//! }
//! ```
//!
//! The index is written from the folders ([`CatalogExtension::of`]), not
//! by hand. A catalog of a later version than this engine knows is read
//! for what it can be: what's new in it is passed over.

pub use crate::shapes::catalog::CatalogError;
use serde::{Deserialize, Serialize};

/// The file that makes a folder an extension.
pub const MANIFEST: &str = "extension.json";
/// The most an extension may ask before it runs.
pub const MOST_PARAMS: usize = 24;
/// The version of the catalog this engine writes.
pub const VERSION: u32 = 1;
/// The most an extension of the catalog may be: in files, and in all.
pub const MOST_FILES: usize = 64;
pub const MOST_BYTES: u64 = 2 * 1024 * 1024;

// --- what an extension says of itself -----------------------------------------------

/// An extension's `extension.json`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Manifest {
    /// What it's called in the menu.
    pub name: String,
    /// What it does, in a sentence or two: said before it's run.
    #[serde(default)]
    pub description: String,
    /// Which version of it this is, and whose it is: said where the
    /// extensions there are are listed.
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub author: String,
    /// The program it runs, and what the program is given: the
    /// program is looked for in the extension's own folder first, then
    /// where a terminal would find it.
    pub run: Vec<String>,
    /// It changes the design. (Otherwise it reads it alone, and is
    /// refused anything else.)
    #[serde(default)]
    pub changes: bool,
    /// What it's to be asked before it runs.
    #[serde(default)]
    pub params: Vec<Param>,
    /// A button of its own in the app's window, that runs it as its
    /// item in the menu does. (None: it's in the menu alone.)
    #[serde(default)]
    pub button: Option<Button>,
    /// It keeps its window: run from there, by a button of its own
    /// name, with what it prints shown in the window, under what it
    /// asks, and run again from there as often as wanted. (None: what
    /// it asks is put away as it's run, and what it prints is said
    /// once it has ended.)
    #[serde(default)]
    pub window: Option<Window>,
}

/// The window an extension keeps while it's used.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Window {
    /// What the button that runs it is called there. (Empty: as any
    /// extension's is, Run.)
    #[serde(default)]
    pub button: String,
}

/// How long the name of a kept window's button may be.
const MOST_BUTTON: usize = 32;

/// A button an extension has in the app's window.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Button {
    /// Where it is.
    pub place: Place,
    /// Its picture: an SVG file in the extension's folder, drawn in the
    /// color the bar's own icons are, wherever it has ink. (None, or
    /// one that can't be drawn: the picture every extension has.)
    #[serde(default)]
    pub icon: String,
}

/// Where an extension's button is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// In the bar over the work area, after the player's, past a line.
    Bar,
    /// In the tools' bar, under the thread, past a line.
    Tools,
    /// Somewhere a later version knows of: nowhere, in this one.
    #[serde(other)]
    Elsewhere,
}

/// Something an extension is to be asked before it runs.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Param {
    /// What it goes by, for the program: small letters, digits and `_`.
    pub id: String,
    /// What it's asked as. (None: by its `id`.)
    #[serde(default)]
    pub label: String,
    #[serde(flatten)]
    pub kind: Kind,
}

/// What kind of thing is asked, and what it is until it's set.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Kind {
    /// On or off.
    Toggle {
        #[serde(default)]
        default: bool,
    },
    /// A number, between two where they're said.
    Number {
        #[serde(default)]
        default: f64,
        #[serde(default)]
        min: Option<f64>,
        #[serde(default)]
        max: Option<f64>,
    },
    /// Something typed.
    Text {
        #[serde(default)]
        default: String,
    },
    /// One of a few. (Until it's set: the one said, or the first.)
    Choice {
        options: Vec<String>,
        #[serde(default)]
        default: Option<String>,
    },
}

impl Param {
    /// What it's asked as.
    pub fn label(&self) -> &str {
        if self.label.trim().is_empty() {
            &self.id
        } else {
            self.label.trim()
        }
    }
}

impl Manifest {
    /// What an `extension.json` says, or why it can't be gone by.
    pub fn read(text: &str) -> Result<Manifest, String> {
        let mut manifest: Manifest = serde_json::from_str(text).map_err(|why| why.to_string())?;
        manifest.name = manifest.name.trim().to_string();
        if manifest.name.is_empty() {
            return Err("\"name\" is empty".to_string());
        }
        if manifest.name.chars().count() > 80 {
            return Err("\"name\" is longer than 80 characters".to_string());
        }
        if manifest.run.first().is_none_or(|program| program.trim().is_empty()) {
            return Err("\"run\" names no program".to_string());
        }
        if let Some(button) = &mut manifest.button {
            button.icon = button.icon.trim().to_string();
            let drawing = button.icon.to_ascii_lowercase().ends_with(".svg") && good_file(&button.icon);
            if !button.icon.is_empty() && !drawing {
                return Err(format!(
                    "the \"icon\" of its \"button\", \"{}\", isn't an SVG file in its folder, named in letters, digits, dashes, dots and underlines",
                    button.icon
                ));
            }
        }
        if let Some(window) = &mut manifest.window {
            window.button = window.button.trim().to_string();
            if window.button.chars().count() > MOST_BUTTON {
                return Err(format!(
                    "the \"button\" of its \"window\" is longer than {MOST_BUTTON} characters"
                ));
            }
        }
        if manifest.params.len() > MOST_PARAMS {
            return Err(format!("there are more than {MOST_PARAMS} \"params\""));
        }
        for (place, param) in manifest.params.iter().enumerate() {
            let id = &param.id;
            let mut letters = id.chars();
            let begins = letters.next().is_some_and(|first| first.is_ascii_lowercase());
            let goes_on = letters.all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '_');
            if !begins || !goes_on || id.len() > 32 {
                return Err(format!(
                    "the id \"{id}\" isn't a small letter followed by small letters, digits and _ (32 at most)"
                ));
            }
            if manifest.params[..place].iter().any(|other| other.id == *id) {
                return Err(format!("two of the \"params\" have the id \"{id}\""));
            }
            match &param.kind {
                Kind::Number { default, min, max } => {
                    let all = [Some(*default), *min, *max];
                    if all.iter().flatten().any(|number| !number.is_finite()) {
                        return Err(format!("\"{id}\" has a number that isn't one"));
                    }
                    if let (Some(min), Some(max)) = (min, max)
                        && min > max
                    {
                        return Err(format!("\"{id}\" has a \"min\" over its \"max\""));
                    }
                }
                Kind::Choice { options, default } => {
                    if options.is_empty() || options.len() > 64 {
                        return Err(format!("\"{id}\" has to have from 1 to 64 \"options\""));
                    }
                    if let Some(default) = default
                        && !options.contains(default)
                    {
                        return Err(format!("\"{id}\" has no option \"{default}\" to start at"));
                    }
                }
                Kind::Toggle { .. } | Kind::Text { .. } => {}
            }
        }
        Ok(manifest)
    }

    /// The program it runs, as it would be typed.
    pub fn typed(&self) -> String {
        let quoted = |part: &String| {
            if part.is_empty() || part.contains(char::is_whitespace) {
                format!("\"{part}\"")
            } else {
                part.clone()
            }
        };
        self.run.iter().map(quoted).collect::<Vec<_>>().join(" ")
    }
}

// --- the ones there are to download ---------------------------------------------------

/// The catalog of extensions: its index.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Catalog {
    pub version: u32,
    /// The extensions, in the order they're shown.
    #[serde(default)]
    pub extensions: Vec<CatalogExtension>,
}

/// An extension of the catalog: what's said of it before it's
/// downloaded, as its `extension.json` says it, and its files.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CatalogExtension {
    /// What it goes by, for good: its folder's name, in the catalog and
    /// on a computer. `scatter-stars`.
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Which version of it the catalog has: another than the one on a
    /// computer, and there's that one to bring up to date.
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub author: String,
    /// It changes the design. (Otherwise it reads it alone.)
    #[serde(default)]
    pub changes: bool,
    /// Its files, each by where it is in its folder: `extension.json`,
    /// `lib/shapes.py`.
    #[serde(default)]
    pub files: Vec<String>,
}

/// What an extension can go by: small letters and digits, with dashes
/// between, 48 at most.
pub fn good_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && !id.starts_with('-')
        && !id.ends_with('-')
        && (id.chars()).all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// A file an extension of the catalog can have: in its folder or under
/// it, named in letters, digits, dashes, dots and underlines, with
/// nothing in its way that leads out of the folder or that's hidden.
pub fn good_file(file: &str) -> bool {
    let named = |part: &str| {
        !part.is_empty()
            && !part.starts_with('.')
            && !part.ends_with('.')
            && (part.chars()).all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    file.len() <= 200 && file.split('/').all(named)
}

impl CatalogExtension {
    /// What the catalog says of the extension in the folder `id`, with
    /// this `extension.json` and these files.
    pub fn of(id: &str, manifest: &Manifest, files: Vec<String>) -> CatalogExtension {
        CatalogExtension {
            id: id.to_string(),
            name: manifest.name.clone(),
            description: manifest.description.trim().to_string(),
            version: manifest.version.trim().to_string(),
            author: manifest.author.trim().to_string(),
            changes: manifest.changes,
            files,
        }
    }

    /// What's wrong with its files, if anything is: none of them its
    /// `extension.json`, one that isn't a file it can have, one said
    /// twice (however it's capitalized), or too many.
    fn files_wrong(&self) -> Option<String> {
        if !self.files.iter().any(|file| file == MANIFEST) {
            return Some(format!("there's no {MANIFEST} among its files"));
        }
        if self.files.len() > MOST_FILES {
            return Some(format!("it has more than {MOST_FILES} files"));
        }
        let mut seen = std::collections::HashSet::new();
        for file in &self.files {
            if !good_file(file) {
                return Some(format!(
                    "its file {file:?} isn't named in letters, digits, dashes, dots and underlines alone"
                ));
            }
            if !seen.insert(file.to_ascii_lowercase()) {
                return Some(format!("its file {file:?} is said twice"));
            }
        }
        None
    }

    /// Whether it's one there is to download: with something to go by,
    /// a name, and files it can have.
    fn usable(&self) -> bool {
        good_id(&self.id) && !self.name.trim().is_empty() && self.files_wrong().is_none()
    }
}

impl Catalog {
    /// A catalog as an app downloads it, with only the extensions there
    /// are to use: each with an id not taken by one before it, a name,
    /// and files in its own folder. (One that isn't is passed over, not
    /// the catalog.)
    pub fn read(json: &[u8]) -> Result<Catalog, CatalogError> {
        let mut catalog = Catalog::from_json(json)?;
        let mut seen = std::collections::HashSet::new();
        catalog
            .extensions
            .retain(|extension| extension.usable() && seen.insert(extension.id.clone()));
        Ok(catalog)
    }

    /// A catalog as it's written, every extension in it as it is (see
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

    /// The extension that goes by `id`.
    pub fn extension(&self, id: &str) -> Option<&CatalogExtension> {
        self.extensions.iter().find(|extension| extension.id == id)
    }

    /// What's in the way of publishing the catalog as it is, each said
    /// in a line: ids that aren't ones or are said twice, an extension
    /// that doesn't say what it does, which version it is or whose it
    /// is, files it can't have. None, where it's ready.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let mut ids = std::collections::HashSet::new();
        for extension in &self.extensions {
            let id = &extension.id;
            if !good_id(id) {
                problems.push(format!(
                    "extension {id:?}: its folder's name is small letters, digits and dashes, 48 at most"
                ));
            }
            if !ids.insert(id.as_str()) {
                problems.push(format!("extension {id:?}: said twice"));
            }
            for (said, what) in [
                (&extension.name, "name"),
                (&extension.description, "description"),
                (&extension.version, "version"),
                (&extension.author, "author"),
            ] {
                if said.trim().is_empty() {
                    problems.push(format!("extension {id:?}: its {MANIFEST} has no \"{what}\""));
                }
            }
            if let Some(wrong) = extension.files_wrong() {
                problems.push(format!("extension {id:?}: {wrong}"));
            }
        }
        problems
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE: &str = r##"{
        "name": " Scatter ",
        "description": "Scatters stars over the hoop.",
        "run": ["python3", "scatter.py"],
        "changes": true,
        "params": [
            {"id": "count", "label": "Stars", "kind": "number", "default": 12, "min": 1, "max": 200},
            {"id": "color", "kind": "text", "default": "#C8102E"},
            {"id": "outline", "label": "Outline", "kind": "toggle", "default": true},
            {"id": "style", "label": "Style", "kind": "choice", "options": ["Plain", "Sparkle"], "default": "Sparkle"}
        ],
        "something of a later version": 1
    }"##;

    #[test]
    fn an_extension_says_what_it_is_in_its_file() {
        let manifest = Manifest::read(WHOLE).unwrap();
        assert_eq!(manifest.name, "Scatter");
        assert_eq!(manifest.run, ["python3", "scatter.py"]);
        assert!(manifest.changes);
        assert_eq!(manifest.typed(), "python3 scatter.py");
        let labels: Vec<&str> = manifest.params.iter().map(Param::label).collect();
        assert_eq!(labels, ["Stars", "color", "Outline", "Style"]);
        assert_eq!(
            manifest.params[0].kind,
            Kind::Number {
                default: 12.0,
                min: Some(1.0),
                max: Some(200.0)
            }
        );
        // The least there is to say: a name, and what to run. It reads
        // the design alone, unless it says it changes it.
        let least = Manifest::read(r#"{"name": "Count", "run": ["./count.sh"]}"#).unwrap();
        assert!(!least.changes && least.params.is_empty() && least.description.is_empty());
        assert_eq!((least.button, manifest.button), (None, None));
    }

    #[test]
    fn an_extension_says_where_it_has_a_button_and_its_picture() {
        let with = |button: &str| {
            Manifest::read(&format!(
                r#"{{"name": "Count", "run": ["./count.sh"], "button": {button}}}"#
            ))
        };
        let button = |button: &str| with(button).unwrap().button.unwrap();
        assert_eq!(
            button(r#"{"place": "bar", "icon": " art/count.svg "}"#),
            Button {
                place: Place::Bar,
                icon: "art/count.svg".into()
            }
        );
        // With no picture of its own; and somewhere a later version
        // knows of, which is nowhere here.
        assert_eq!(
            button(r#"{"place": "tools"}"#),
            Button {
                place: Place::Tools,
                icon: String::new()
            }
        );
        assert_eq!(button(r#"{"place": "panel", "wide": 280}"#).place, Place::Elsewhere);
        // A picture that isn't a drawing in its folder; and a button
        // that doesn't say where.
        for icon in ["count.png", "../count.svg", "/count.svg", "my count.svg", ".svg"] {
            let said = with(&format!(r#"{{"place": "bar", "icon": "{icon}"}}"#)).unwrap_err();
            assert!(said.contains("isn't an SVG file in its folder"), "{icon}: {said}");
        }
        assert!(with(r#"{"icon": "count.svg"}"#).unwrap_err().contains("place"));
    }

    #[test]
    fn an_extension_says_that_it_keeps_its_window_and_what_its_button_is_called() {
        let with = |window: &str| {
            Manifest::read(&format!(
                r#"{{"name": "Cost", "run": ["./cost.sh"], "window": {window}}}"#
            ))
        };
        assert_eq!(
            with(r#"{"button": " Calculate "}"#).unwrap().window,
            Some(Window {
                button: "Calculate".into()
            })
        );
        // With no word for its button; and one too long to be one.
        assert_eq!(
            with(r#"{"tall": 300}"#).unwrap().window,
            Some(Window { button: String::new() })
        );
        let long = "Calculate ".repeat(5);
        let said = with(&format!(r#"{{"button": "{long}"}}"#)).unwrap_err();
        assert!(said.contains("longer than 32 characters"), "{said}");
        // One that doesn't say keeps none.
        let least = Manifest::read(r#"{"name": "Count", "run": ["./count.sh"]}"#).unwrap();
        assert_eq!(least.window, None);
    }

    #[test]
    fn a_file_that_cant_be_gone_by_is_said_why() {
        for (text, why) in [
            ("{", "EOF"),
            (r#"{"run": ["x"]}"#, "name"),
            (r#"{"name": " ", "run": ["x"]}"#, "\"name\" is empty"),
            (r#"{"name": "A", "run": []}"#, "names no program"),
            (
                r#"{"name": "A", "run": ["x"], "params": [{"id": "Count", "kind": "number"}]}"#,
                "the id \"Count\"",
            ),
            (
                r#"{"name": "A", "run": ["x"], "params": [{"id": "a", "kind": "text"}, {"id": "a", "kind": "toggle"}]}"#,
                "two of the \"params\"",
            ),
            (
                r#"{"name": "A", "run": ["x"], "params": [{"id": "a", "kind": "slider"}]}"#,
                "slider",
            ),
            (
                r#"{"name": "A", "run": ["x"], "params": [{"id": "a", "kind": "number", "min": 3, "max": 2}]}"#,
                "over its \"max\"",
            ),
            (
                r#"{"name": "A", "run": ["x"], "params": [{"id": "a", "kind": "choice", "options": []}]}"#,
                "from 1 to 64",
            ),
            (
                r#"{"name": "A", "run": ["x"], "params": [{"id": "a", "kind": "choice", "options": ["b"], "default": "c"}]}"#,
                "no option \"c\"",
            ),
        ] {
            let said = Manifest::read(text).unwrap_err();
            assert!(said.contains(why), "{text}: {said}");
        }
    }

    fn extension(id: &str, files: &[&str]) -> CatalogExtension {
        let manifest = Manifest::read(
            r#"{"name": "Scatter Stars", "description": " Scatters stars. ", "version": "1.0",
                "author": "The Broidy authors", "run": ["python3", "scatter.py"], "changes": true}"#,
        )
        .unwrap();
        CatalogExtension::of(id, &manifest, files.iter().map(|file| (*file).to_string()).collect())
    }

    #[test]
    fn the_catalog_says_of_an_extension_what_its_file_says() {
        let stars = extension("scatter-stars", &["extension.json", "scatter.py"]);
        assert_eq!(stars.name, "Scatter Stars");
        assert_eq!(stars.description, "Scatters stars.");
        assert_eq!(
            (stars.version.as_str(), stars.author.as_str()),
            ("1.0", "The Broidy authors")
        );
        assert!(stars.changes);
        let catalog = Catalog {
            version: VERSION,
            extensions: vec![stars.clone()],
        };
        assert_eq!(catalog.problems(), Vec::<String>::new());
        // Kept and read again, it's the same; and ends in a line.
        let json = catalog.to_json();
        assert!(json.ends_with("}\n"));
        assert_eq!(Catalog::read(json.as_bytes()).unwrap(), catalog);
        assert_eq!(catalog.extension("scatter-stars"), Some(&stars));
        assert_eq!(catalog.extension("nothing"), None);
        assert!(matches!(Catalog::read(b"[]"), Err(CatalogError::Unreadable(_))));
    }

    #[test]
    fn a_catalog_is_read_for_the_extensions_there_are_to_use() {
        let good = extension("count", &["extension.json", "lib/count_1.py"]);
        let mut unnamed = extension("unnamed", &["extension.json"]);
        unnamed.name = " ".into();
        let catalog = Catalog {
            version: VERSION + 1,
            extensions: vec![
                good.clone(),
                // Said twice; a name no folder is to have; nothing to
                // call it by; files that lead out of its folder, that
                // are hidden, or that aren't there.
                good.clone(),
                extension("Count", &["extension.json"]),
                extension("../count", &["extension.json"]),
                extension("-count", &["extension.json"]),
                unnamed,
                extension("out", &["extension.json", "../../settings.json"]),
                extension("rooted", &["extension.json", "/etc/passwd"]),
                extension("slashed", &["extension.json", "a\\b.py"]),
                extension("hidden", &["extension.json", ".git/config"]),
                extension("twice", &["extension.json", "Extension.json"]),
                extension("empty", &[]),
                extension("headless", &["scatter.py"]),
            ],
        };
        assert_eq!(catalog.problems().len(), 12, "{:#?}", catalog.problems());
        let read = Catalog::read(catalog.to_json().as_bytes()).unwrap();
        assert_eq!(read.extensions, [good]);
        // What a later version adds to it is passed over.
        let later = br#"{"version": 9, "stars": 5, "extensions": [
            {"id": "count", "name": "Count", "files": ["extension.json"], "needs": "python"}]}"#;
        assert_eq!(Catalog::read(later).unwrap().extensions[0].name, "Count");
        // And too many files are more than an extension of it may be.
        let many: Vec<String> = (0..MOST_FILES).map(|i| format!("f{i}.py")).collect();
        let mut names: Vec<&str> = many.iter().map(String::as_str).collect();
        names.push("extension.json");
        let big = Catalog {
            version: VERSION,
            extensions: vec![extension("big", &names)],
        };
        assert_eq!(big.problems().len(), 1);
        assert!(Catalog::read(big.to_json().as_bytes()).unwrap().extensions.is_empty());
    }

    #[test]
    fn an_extensions_folder_and_files_are_named_plainly() {
        for id in ["scatter-stars", "a", "x2"] {
            assert!(good_id(id), "{id}");
        }
        for id in [
            "",
            "Scatter",
            "scatter stars",
            "scatter_stars",
            "-a",
            "a-",
            "a/b",
            ".a",
            &"a".repeat(49),
        ] {
            assert!(!good_id(id), "{id}");
        }
        for file in ["extension.json", "scatter.py", "lib/shapes_2.py", "README.md", "run"] {
            assert!(good_file(file), "{file}");
        }
        for file in [
            "",
            "/run",
            "lib/",
            "lib//a.py",
            "../a.py",
            "a/../b.py",
            ".hidden",
            "lib/.x",
            "a b.py",
            "a:b",
            "a.",
            "é.py",
        ] {
            assert!(!good_file(file), "{file}");
        }
    }
}
