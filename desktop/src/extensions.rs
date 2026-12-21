//! Extensions: programs of the person's own, a folder each, that work
//! on the design that's showing.
//!
//! An extension is a folder in the app's `extensions` folder with an
//! `extension.json` in it, which says what it's called, the program it
//! runs, whether it changes the design, and what it's to be asked
//! before it runs ([`Manifest`]). It's listed in the Extensions menu.
//!
//! Chosen there, its program is started with the address of the app's
//! MCP server in `BROIDY_MCP_URL`: an address of its own, which is one
//! for as long as it runs, and where the design it was run on is the
//! only one there is (see [`crate::agents::Agents::admit`]). It does
//! what it does with the server's tools, as an agent would. All it did
//! is one change of the design's once it ends well, and nothing at all
//! where it ends badly or is stopped: the app sees to that
//! ([`crate::document::Document::begin_together`]).
//!
//! What it prints on its standard output is said once it has ended
//! well; what it prints on its standard error is why, where it hasn't;
//! the last line of either is shown while it runs.

use crate::assistant;
use crate::document::Together;
use crate::extension_catalog::{Available, Files, Source};
use crate::icons::{Drawing, Icon, Picture};
use crate::settings::Settings;
use crate::settings_window::{field, row};
use crate::theme::{self, SEMIBOLD};
use crate::widgets;
use crate::words::{Language, words};
pub use broidy_engine::extensions::{Button, Kind, MANIFEST, Manifest, Param, Place};
use broidy_engine::io::zip;
use eframe::egui::{self, Align, Key, Layout, Modifiers, Sense, Stroke, vec2};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::ffi::OsString;
use std::io::{BufRead as _, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

/// The most an `extension.json` may be, and a program's file that's
/// read to tell whether the extension is the one that was let run.
const MOST_MANIFEST: u64 = 256 * 1024;
const MOST_PROGRAM: u64 = 8 * 1024 * 1024;
/// How many of the lines it printed are kept to say.
const LINES_KEPT: usize = 12;
/// How often the folder is looked in again, while the menu is asked for.
const LOOKED_FOR: Duration = Duration::from_secs(1);
/// How long what it printed is waited for once it has ended: something
/// it started and left running may have its output still.
const LAST_WORDS: Duration = Duration::from_millis(400);
/// How wide what's asked before a run is, and what's shown during one.
const WIDE: f32 = 420.0;
/// How long an extension is at work for the window it keeps before the
/// window says so: one that's quick is over first, and nothing in the
/// window flickers.
const SOON: Duration = Duration::from_millis(400);
/// The most an extension that's added may be, in all and in files:
/// more is a folder chosen by mistake.
const MOST_ADDED: u64 = 64 * 1024 * 1024;
const MOST_FILES: usize = 2000;
/// How wide the window that lists the extensions is, and how tall its
/// list may be.
const LIST_WIDE: f32 = 560.0;
const LIST_TALL: f32 = 360.0;
/// How wide the choice of its two lists is.
const LISTS_WIDE: f32 = 320.0;

// --- the ones there are ---------------------------------------------------------------

/// An extension: a folder among the extensions, and what its
/// `extension.json` says, or why that can't be gone by.
#[derive(Clone, Debug, PartialEq)]
pub struct Extension {
    /// What it goes by: its folder's name.
    pub id: String,
    pub folder: PathBuf,
    pub manifest: Result<Manifest, String>,
    /// The picture of its button, where it has a button and a picture
    /// of its own that can be drawn.
    pub icon: Option<Drawing>,
}

/// Reads up to `most` bytes of a file.
fn read_some(file: &Path, most: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(file)?.take(most + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

impl Extension {
    fn in_folder(folder: PathBuf) -> Extension {
        let id = folder
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let manifest = match read_some(&folder.join(MANIFEST), MOST_MANIFEST) {
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => Err(format!("there's no {MANIFEST} in it")),
            Err(why) => Err(why.to_string()),
            Ok(bytes) if bytes.len() as u64 > MOST_MANIFEST => Err(format!("its {MANIFEST} is too long")),
            Ok(bytes) => Manifest::read(&String::from_utf8_lossy(&bytes)),
        };
        // (Its button's picture, read with it: a drawing in its folder.)
        let icon = (manifest.as_ref().ok())
            .and_then(|manifest| manifest.button.as_ref())
            .filter(|button| !button.icon.is_empty())
            .and_then(|button| read_some(&folder.join(&button.icon), Drawing::MOST).ok())
            .filter(|bytes| bytes.len() as u64 <= Drawing::MOST)
            .and_then(|bytes| Drawing::of(&String::from_utf8_lossy(&bytes)));
        Extension {
            id,
            folder,
            manifest,
            icon,
        }
    }

    /// What it's called: by its `extension.json`, or by its folder.
    pub fn name(&self) -> &str {
        self.manifest.as_ref().map_or(&self.id, |manifest| &manifest.name)
    }

    /// Which version of it this is, as it says. None: its file can't be
    /// gone by.
    pub fn version(&self) -> Option<&str> {
        self.manifest.as_ref().ok().map(|manifest| manifest.version.trim())
    }

    /// What its files come to: its `extension.json`, and whatever of
    /// what it runs is in its folder. Another once any of them is.
    pub fn print(&self) -> String {
        // (FNV-1a: to tell a file that was changed, not one made to
        // pass for another.)
        let mut print: u64 = 0xcbf2_9ce4_8422_2325;
        let mut take = |bytes: &[u8]| {
            for byte in bytes.iter().chain(&[0xff]) {
                print = (print ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        take(&read_some(&self.folder.join(MANIFEST), MOST_MANIFEST).unwrap_or_default());
        if let Ok(manifest) = &self.manifest {
            for part in &manifest.run {
                let file = self.folder.join(part);
                if file.is_file() {
                    take(part.as_bytes());
                    take(&read_some(&file, MOST_PROGRAM).unwrap_or_default());
                }
            }
        }
        format!("{print:016x}")
    }
}

/// A button an extension has in the window: what the extension goes
/// by, what it's called, what's said of it when it's pointed at, and
/// its picture, where it has one of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Shortcut {
    pub id: String,
    pub name: String,
    pub about: String,
    pub drawing: Option<Drawing>,
}

impl Shortcut {
    /// What its button is drawn with: its own picture, or the one
    /// every extension has.
    pub fn picture(&self) -> Picture<'_> {
        match &self.drawing {
            Some(drawing) => Picture::Drawing(drawing),
            None => Picture::Icon(Icon::Extension),
        }
    }
}

/// The extensions there are in a folder, by name.
pub fn listed_in(folder: &Path) -> Vec<Extension> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut listed: Vec<Extension> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .filter(|path| (path.file_name()).is_some_and(|name| !name.to_string_lossy().starts_with(['.', '_'])))
        .map(Extension::in_folder)
        .collect();
    listed.sort_by_key(|extension| (extension.name().to_lowercase(), extension.id.clone()));
    listed
}

/// Where the extensions are kept: beside the settings. None, where
/// those are kept nowhere.
pub fn folder(settings: &Settings) -> Option<PathBuf> {
    Some(settings.folder()?.join("extensions"))
}

/// Shows a folder in the system's own file manager, made first where
/// it isn't there; or says why it couldn't.
pub fn reveal(folder: &Path) -> Result<(), String> {
    // (Never by a rehearsing copy of the app: see the rehearsal.)
    if crate::rehearsal::bars("the file manager") {
        return Err("A lesson being rehearsed opens no folder.".into());
    }
    std::fs::create_dir_all(folder).map_err(|why| why.to_string())?;
    let program = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(target_os = "windows") {
        "explorer"
    } else {
        "xdg-open"
    };
    let mut asked = assistant::command(Path::new(program), None);
    asked.arg(folder).stdout(Stdio::null()).stderr(Stdio::null());
    // (It's not waited for.)
    asked.spawn().map(|_| ()).map_err(|why| why.to_string())
}

// --- adding one -------------------------------------------------------------------------

/// Why an extension couldn't be added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotAdded {
    /// There's no `extension.json` in what was chosen.
    NoManifest,
    /// An archive with more than one in it.
    Several,
    TooBig,
    /// Neither an `extension.json` nor an archive that can be read.
    NotZip,
    /// Its `extension.json` can't be gone by: why.
    Unreadable(String),
    /// Its files couldn't be put where they go: why.
    Failed(String),
}

/// A name for an extension's folder made of what a folder's name may
/// be made of anywhere, that the list of them doesn't pass over.
fn tidy(name: &str) -> String {
    let kept: String = (name.trim().chars())
        .map(|letter| match letter {
            letter if letter.is_alphanumeric() || matches!(letter, '-' | '_' | '.') => letter,
            _ => '-',
        })
        .collect();
    let kept = kept.trim_start_matches(['.', '_', '-']).trim_end_matches(['.', '-']);
    if kept.is_empty() {
        "extension".to_string()
    } else {
        kept.to_string()
    }
}

/// How much more may be added: bytes, and files.
struct Room {
    bytes: u64,
    files: usize,
}

impl Room {
    fn take(&mut self, bytes: u64) -> Result<(), NotAdded> {
        if bytes > self.bytes || self.files == 0 {
            return Err(NotAdded::TooBig);
        }
        self.bytes -= bytes;
        self.files -= 1;
        Ok(())
    }
}

fn failed(why: std::io::Error) -> NotAdded {
    NotAdded::Failed(why.to_string())
}

/// Copies a folder's files, and its folders' within, to another: but
/// for what only points at a file somewhere else, and what a folder
/// has for whoever keeps its history.
fn copy_folder(from: &Path, to: &Path, room: &mut Room) -> Result<(), NotAdded> {
    std::fs::create_dir_all(to).map_err(failed)?;
    for entry in std::fs::read_dir(from).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let (path, name) = (entry.path(), entry.file_name());
        let kind = entry.file_type().map_err(failed)?;
        if kind.is_symlink() || name == ".git" || name == ".DS_Store" {
            continue;
        }
        if kind.is_dir() {
            copy_folder(&path, &to.join(&name), room)?;
        } else {
            room.take(entry.metadata().map_err(failed)?.len())?;
            std::fs::copy(&path, to.join(&name)).map_err(failed)?;
        }
    }
    Ok(())
}

/// Writes one of an extension's files, in a folder made for it where
/// there's none. (What it came as doesn't say which of its files are
/// programs: one that begins as a script does is one.)
fn put(file: &Path, bytes: &[u8]) -> Result<(), NotAdded> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(failed)?;
    }
    std::fs::write(file, bytes).map_err(failed)?;
    #[cfg(unix)]
    if bytes.starts_with(b"#!") {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755));
    }
    Ok(())
}

/// Puts an extension whose files are in `staged` among those in `into`,
/// by `name`: not one whose `extension.json` can't be gone by. One
/// that's there by that name is put away first with `discard`.
fn placed(staged: &Path, name: &str, into: &Path, discard: fn(&Path) -> Result<(), String>) -> Result<(), NotAdded> {
    if let Err(why) = Extension::in_folder(staged.to_path_buf()).manifest {
        return Err(NotAdded::Unreadable(why));
    }
    let place = into.join(name);
    if place.exists() {
        discard(&place).map_err(NotAdded::Failed)?;
    }
    std::fs::rename(staged, &place).map_err(failed)
}

/// Writes the one extension an archive holds into a folder: gives the
/// name of the folder it was in there, where it was in one.
fn unpack(archive: &[u8], to: &Path, room: &mut Room) -> Result<Option<String>, NotAdded> {
    let files = zip::unzip(archive).map_err(|_| NotAdded::NotZip)?;
    // (As whoever packed it named them; never one that would land
    // outside the folder, nor what a Mac adds beside each file.)
    let named: Vec<(Vec<&str>, &[u8])> = (files.iter())
        .map(|file| {
            let parts: Vec<&str> = (file.name.split(['/', '\\']))
                .filter(|part| !part.is_empty() && *part != ".")
                .collect();
            (parts, file.bytes.as_slice())
        })
        .filter(|(parts, _)| !parts.is_empty() && !parts.contains(&"..") && parts[0] != "__MACOSX")
        .filter(|(parts, _)| !parts.iter().any(|part| part.contains(':')))
        .collect();
    let mut manifests = (named.iter()).filter(|(parts, _)| parts.last().is_some_and(|last| *last == MANIFEST));
    let Some((manifest, _)) = manifests.next() else {
        return Err(NotAdded::NoManifest);
    };
    if manifests.next().is_some() {
        return Err(NotAdded::Several);
    }
    let within = &manifest[..manifest.len() - 1];
    for (parts, bytes) in &named {
        let Some(rest) = parts.strip_prefix(within) else {
            continue;
        };
        if rest.first().is_some_and(|first| *first == ".git") {
            continue;
        }
        room.take(bytes.len() as u64)?;
        let file = rest.iter().fold(to.to_path_buf(), |file, part| file.join(part));
        put(&file, bytes)?;
    }
    Ok(within.last().map(|name| (*name).to_string()))
}

/// Adds an extension to the folder they're kept in: from its folder,
/// from the `extension.json` in it, or from a zip archive that holds
/// it (at its top, or in a folder of its own). It's copied, whole, to
/// a folder there by the name it had; one that was there by that name
/// is put away first with `discard`, and so is replaced. Gives what
/// it goes by; or why it wasn't added, with nothing changed.
pub fn add(from: &Path, into: &Path, discard: fn(&Path) -> Result<(), String>) -> Result<String, NotAdded> {
    let named = |path: &Path| path.file_name().map(|name| name.to_string_lossy().into_owned());
    let folder = if from.is_dir() {
        Some(from)
    } else if named(from).is_some_and(|name| name.eq_ignore_ascii_case(MANIFEST)) {
        from.parent()
    } else {
        None
    };
    std::fs::create_dir_all(into).map_err(failed)?;
    let staged = into.join(format!(".adding-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&staged);
    let mut room = Room {
        bytes: MOST_ADDED,
        files: MOST_FILES,
    };
    let mut stage = || -> Result<String, NotAdded> {
        let name = match folder {
            Some(folder) => {
                if !folder.join(MANIFEST).is_file() {
                    return Err(NotAdded::NoManifest);
                }
                let id = tidy(&named(folder).unwrap_or_default());
                // (One that's there already, chosen where it is: it's
                // the one there is.)
                let same = |one: &Path, other: &Path| match (one.canonicalize(), other.canonicalize()) {
                    (Ok(one), Ok(other)) => one == other,
                    _ => false,
                };
                if same(folder, &into.join(&id)) {
                    return Ok(id);
                }
                copy_folder(folder, &staged, &mut room)?;
                id
            }
            None => {
                let bytes = read_some(from, MOST_ADDED).map_err(failed)?;
                if bytes.len() as u64 > MOST_ADDED {
                    return Err(NotAdded::TooBig);
                }
                let within = unpack(&bytes, &staged, &mut room)?;
                let stem = from.file_stem().map(|stem| stem.to_string_lossy().into_owned());
                tidy(&within.or(stem).unwrap_or_default())
            }
        };
        placed(&staged, &name, into, discard)?;
        Ok(name)
    };
    let added = stage();
    let _ = std::fs::remove_dir_all(&staged);
    added
}

/// Adds an extension that came as its files, each by where it goes in
/// its folder (`lib/shapes.py`), to the folder they're kept in: as the
/// one that goes by `id`, which is its folder's name there. One that
/// was there by that name is put away first with `discard`, and so is
/// replaced. Why it wasn't added, with nothing changed, where it wasn't.
pub fn add_files(
    id: &str,
    files: &Files,
    into: &Path,
    discard: fn(&Path) -> Result<(), String>,
) -> Result<(), NotAdded> {
    let named = |name: &str| NotAdded::Failed(format!("{name:?} isn't a name a file of it can have"));
    if tidy(id) != id {
        return Err(named(id));
    }
    std::fs::create_dir_all(into).map_err(failed)?;
    let staged = into.join(format!(".adding-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&staged);
    let mut room = Room {
        bytes: MOST_ADDED,
        files: MOST_FILES,
    };
    let mut stage = || -> Result<(), NotAdded> {
        for (name, bytes) in files {
            // (Never one that would land outside the folder.)
            let parts: Vec<&str> = name.split('/').collect();
            let plain = |part: &&str| !part.is_empty() && !part.starts_with('.') && !part.contains(['\\', ':']);
            if !parts.iter().all(plain) {
                return Err(named(name));
            }
            room.take(bytes.len() as u64)?;
            put(&parts.iter().fold(staged.clone(), |file, part| file.join(part)), bytes)?;
        }
        placed(&staged, id, into, discard)
    };
    let added = stage();
    let _ = std::fs::remove_dir_all(&staged);
    added
}

/// Asks for an extension to add with the system's own dialog: the
/// `extension.json` in its folder, or the zip archive it came as.
/// None: none was chosen.
pub fn asked_for() -> Option<PathBuf> {
    // (Never by a rehearsing copy of the app: see the rehearsal.)
    if crate::rehearsal::bars("a dialog") {
        return None;
    }
    rfd::FileDialog::new()
        .add_filter(words().extensions.add_kinds, &["zip", "json"])
        .pick_file()
}

// --- what it's asked before it runs ---------------------------------------------------

/// Something asked, as it's set in the window.
#[derive(Clone, Debug, PartialEq)]
enum Typed {
    On(bool),
    /// A number or a text, as it's typed.
    Text(String),
    /// Which of a choice's options.
    Chosen(usize),
}

impl Typed {
    fn at_first(kind: &Kind) -> Typed {
        match kind {
            Kind::Toggle { default } => Typed::On(*default),
            Kind::Number { default, .. } => Typed::Text(default.to_string()),
            Kind::Text { default } => Typed::Text(default.clone()),
            Kind::Choice { options, default } => Typed::Chosen(
                (default.as_ref())
                    .and_then(|default| options.iter().position(|option| option == default))
                    .unwrap_or(0),
            ),
        }
    }

    /// Whether it's something this kind is set as.
    fn fits(&self, kind: &Kind) -> bool {
        match (self, kind) {
            (Typed::On(_), Kind::Toggle { .. }) | (Typed::Text(_), Kind::Number { .. } | Kind::Text { .. }) => true,
            (Typed::Chosen(at), Kind::Choice { options, .. }) => *at < options.len(),
            _ => false,
        }
    }

    /// What the program is given for it. None: it's not what was asked
    /// (something that isn't a number, or one outside what it may be).
    fn given(&self, kind: &Kind) -> Option<Value> {
        match (self, kind) {
            (Typed::On(on), Kind::Toggle { .. }) => Some(Value::Bool(*on)),
            (Typed::Text(typed), Kind::Number { min, max, .. }) => {
                let number: f64 = typed.trim().replace(',', ".").parse().ok()?;
                let within = min.is_none_or(|min| number >= min) && max.is_none_or(|max| number <= max);
                if !number.is_finite() || !within {
                    return None;
                }
                // (A whole number as one: 12, not 12.0.)
                if number.fract() == 0.0 && number.abs() < 1e15 {
                    Some(Value::from(number as i64))
                } else {
                    Some(Value::from(number))
                }
            }
            (Typed::Text(typed), Kind::Text { .. }) => Some(Value::String(typed.clone())),
            (Typed::Chosen(at), Kind::Choice { options, .. }) => options.get(*at).cloned().map(Value::String),
            _ => None,
        }
    }

    /// How it's kept in the settings, where it's set otherwise than it
    /// is at first and is what's asked: by its kind, as it was typed or
    /// chosen (`{"number": "12,5"}`, `{"choice": "Euro (€)"}`,
    /// `{"toggle": true}`, `{"text": "…"}`). None: there's nothing to
    /// keep of it.
    fn kept(&self, param: &Param) -> Option<Value> {
        if *self == Typed::at_first(&param.kind) {
            return None;
        }
        // (Only what's of its kind is given anything.)
        let given = self.given(&param.kind)?;
        let (kind, value) = match (self, &param.kind) {
            (Typed::On(on), _) => ("toggle", Value::Bool(*on)),
            (Typed::Text(typed), Kind::Number { .. }) => ("number", Value::String(typed.clone())),
            (Typed::Text(typed), _) => ("text", Value::String(typed.clone())),
            (Typed::Chosen(_), _) => ("choice", given),
        };
        Some(Value::Object(Map::from_iter([(kind.to_string(), value)])))
    }

    /// What was kept of something asked, as it's set in the window: where
    /// it's of the kind that's asked now and is something it takes (a
    /// number between those it may be, an option it has still). None:
    /// it isn't, as it isn't where the extension was changed since, and
    /// it's as it is at first.
    fn from_kept(param: &Param, kept: &Value) -> Option<Typed> {
        let (kind, value) = kept.as_object().filter(|kept| kept.len() == 1)?.iter().next()?;
        let typed = match (kind.as_str(), &param.kind) {
            ("toggle", Kind::Toggle { .. }) => Typed::On(value.as_bool()?),
            ("number", Kind::Number { .. }) | ("text", Kind::Text { .. }) => Typed::Text(value.as_str()?.to_string()),
            ("choice", Kind::Choice { options, .. }) => Typed::Chosen(
                options
                    .iter()
                    .position(|option| Some(option.as_str()) == value.as_str())?,
            ),
            _ => return None,
        };
        typed.given(&param.kind).map(|_| typed)
    }
}

/// An extension about to be run, while what it asks is set.
struct Asking {
    extension: Extension,
    manifest: Manifest,
    values: Vec<Typed>,
    /// What it was set to as it was last run from the window it keeps.
    ran: Vec<Typed>,
    /// It wasn't let run yet as it is: what its files come to, to
    /// remember once it is.
    first: Option<String>,
    /// What it found the last time it was run from here, where it
    /// keeps its window.
    answer: Option<Answer>,
}

/// What an extension that keeps its window was last found to say.
struct Answer {
    /// It ended well: these are what it printed. (Otherwise, why it
    /// didn't finish.)
    well: bool,
    lines: Vec<String>,
    /// Something it asks was set otherwise since: it's of what was
    /// asked before.
    stale: bool,
}

/// A line an extension printed for the window it keeps: its cells as
/// plain words with a tab between them still, and its mark still
/// before them where it's the line that says what it all comes to.
fn cells(line: &str) -> String {
    let cells: Vec<String> = line.split('\t').map(assistant::plain).collect();
    let said = cells.join("\t");
    match line.starts_with('=') {
        true => format!("={said}"),
        false => said,
    }
}

/// The line of the first time an extension is run as it is, at the foot
/// of the window it asks in, before the buttons: the program it runs,
/// as it would be typed, quiet and cut short where it's long, after a
/// small mark. Pointed at, it says the rest: what an extension is and
/// that it's to be run only if it's trusted, what this one may do to
/// the design, and the program whole.
fn first_time(ui: &mut egui::Ui, colors: &theme::Palette, manifest: &Manifest) {
    let said = &words().extensions;
    let quiet = colors.text_secondary;
    let (mark, marked) = ui.allocate_exact_size(egui::Vec2::splat(13.0), Sense::hover());
    if ui.is_rect_visible(mark) {
        let painter = ui.painter();
        painter.circle_stroke(mark.center(), 6.0, Stroke::new(1.0, quiet));
        let dot = mark.center() - vec2(0.0, 3.0);
        painter.circle_filled(dot, 0.9, quiet);
        let stem = [mark.center() - vec2(0.0, 0.8), mark.center() + vec2(0.0, 3.2)];
        painter.line_segment(stem, Stroke::new(1.3, quiet));
    }
    let typed = manifest.typed();
    let mut line = egui::text::LayoutJob::default();
    let plain = egui::TextFormat::simple(theme::regular(11.5), quiet);
    line.append(&format!("{}: ", said.runs), 0.0, plain);
    line.append(&typed, 0.0, egui::TextFormat::simple(theme::code(11.0), quiet));
    let line = ui.add(egui::Label::new(line).truncate().selectable(false));
    marked.union(line).on_hover_ui(|ui| {
        ui.set_max_width(320.0);
        let told = |ui: &mut egui::Ui, text: &str| {
            let text = egui::RichText::new(text).font(theme::regular(12.0)).color(quiet);
            ui.add(egui::Label::new(text).wrap().selectable(false));
        };
        told(ui, said.trust);
        ui.add_space(6.0);
        told(ui, if manifest.changes { said.changes } else { said.reads });
        ui.add_space(6.0);
        told(ui, &format!("{}:", said.runs));
        let typed = egui::RichText::new(&typed).font(theme::code(11.5)).color(colors.text);
        ui.add(egui::Label::new(typed).wrap().selectable(false));
    });
}

/// That the extension is at work, in the window it keeps: a spinner
/// and the last line it printed of itself, at the foot before the
/// buttons, cut short where it's long.
fn working(ui: &mut egui::Ui, colors: &theme::Palette, latest: &str) {
    ui.add(egui::Spinner::new().size(13.0).color(colors.text_secondary));
    let latest = match latest {
        "" => words().extensions.starting,
        latest => latest,
    };
    let latest = egui::RichText::new(latest)
        .font(theme::regular(12.0))
        .color(colors.text_secondary);
    ui.add(egui::Label::new(latest).truncate().selectable(false));
}

/// What an extension found, in the window it keeps: a card with a row
/// for each line it printed. A line of cells with tabs between them is
/// what it is at the left, how much at the right, and a word on it
/// under that, smaller; one that begins with `=` is what it all comes
/// to, larger and past a line; any other is said as it is. Why it
/// didn't finish is said in the error's color. Fainter, where it's of
/// what was asked before.
fn found(ui: &mut egui::Ui, colors: &theme::Palette, answer: &Answer) {
    let words = |text: &str, size: f32, strong: bool, color: egui::Color32| {
        let font = match strong {
            true => theme::font(size, SEMIBOLD),
            false => theme::regular(size),
        };
        egui::Label::new(egui::RichText::new(text).font(font).color(color))
            .wrap()
            .selectable(false)
    };
    egui::Frame::new()
        .fill(colors.field)
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            if answer.stale {
                ui.set_opacity(0.45);
            }
            for (place, line) in answer.lines.iter().enumerate() {
                if place > 0 {
                    ui.add_space(9.0);
                }
                if !answer.well {
                    ui.add(words(line, 13.0, false, colors.error));
                    continue;
                }
                let (total, line) = match line.strip_prefix('=') {
                    Some(rest) => (true, rest),
                    None => (false, line.as_str()),
                };
                let mut cells = line.split('\t');
                let what = cells.next().unwrap_or_default();
                let Some(much) = cells.next() else {
                    ui.add(words(line, 13.0, false, colors.text));
                    continue;
                };
                if total && place > 0 {
                    let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(rule, 0.0, colors.divider);
                    ui.add_space(9.0);
                }
                ui.horizontal(|ui| {
                    match total {
                        true => ui.add(words(what, 14.0, true, colors.text)),
                        false => ui.add(words(what, 13.0, false, colors.text)),
                    };
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| match total {
                        true => ui.add(words(much, 18.0, true, colors.text)),
                        false => ui.add(words(much, 13.5, true, colors.text)),
                    });
                });
                if let Some(note) = cells.next().filter(|note| !note.is_empty()) {
                    ui.add_space(1.0);
                    ui.add(words(note, 11.5, false, colors.text_secondary));
                }
            }
        });
}

impl Asking {
    /// What of it isn't what was asked, in words: the first there is.
    fn wrong(&self) -> Option<String> {
        let said = &words().extensions;
        let figure = |number: f64| number.to_string();
        (self.manifest.params.iter().zip(&self.values)).find_map(|(param, value)| {
            if value.given(&param.kind).is_some() {
                return None;
            }
            Some(match &param.kind {
                Kind::Number {
                    min: Some(min),
                    max: Some(max),
                    ..
                } => (said.takes_number_between)
                    .replace("{label}", param.label())
                    .replace("{min}", &figure(*min))
                    .replace("{max}", &figure(*max)),
                _ => said.takes_number.replace("{label}", param.label()),
            })
        })
    }

    fn given(&self) -> Option<Vec<(String, Value)>> {
        (self.manifest.params.iter().zip(&self.values))
            .map(|(param, value)| Some((param.id.clone(), value.given(&param.kind)?)))
            .collect()
    }

    /// What it's set to, as it's kept in the settings: by what each
    /// thing asked goes by, of those set otherwise than at first.
    fn kept(&self) -> BTreeMap<String, Value> {
        (self.manifest.params.iter().zip(&self.values))
            .filter_map(|(param, value)| Some((param.id.clone(), value.kept(param)?)))
            .collect()
    }
}

/// An extension to run, with what it was asked.
pub struct Start {
    pub extension: Extension,
    pub manifest: Manifest,
    /// What each thing asked was set to, by its id, in their order.
    pub params: Vec<(String, Value)>,
    /// It's run from the window it keeps, which shows what it prints.
    pub windowed: bool,
}

/// What a run is told of where it runs.
pub struct With {
    /// Where the server is reached, for this run alone.
    pub address: String,
    /// The design it's run on: what it goes by, its name, and its
    /// file, where it has one.
    pub design: String,
    pub design_name: String,
    pub file: Option<PathBuf>,
    /// The design's tab.
    pub tab: u64,
}

// --- a run ----------------------------------------------------------------------------

/// What a program at work has printed.
enum Out {
    Line(String),
    /// Of itself, beside its work.
    Aside(String),
    /// One of the two it prints on has no more.
    Over,
}

fn read_lines(stream: impl Read + Send + 'static, to: Sender<Out>, aside: bool, ctx: egui::Context) {
    std::thread::spawn(move || {
        for line in BufReader::new(stream).lines().map_while(Result::ok) {
            let out = if aside { Out::Aside(line) } else { Out::Line(line) };
            if to.send(out).is_err() {
                return;
            }
            ctx.request_repaint();
        }
        let _ = to.send(Out::Over);
        ctx.request_repaint();
    });
}

/// An extension while it runs.
struct Running {
    name: String,
    changes: bool,
    /// It was run from the window it keeps.
    windowed: bool,
    /// When it was started.
    began: Instant,
    child: Child,
    out: Receiver<Out>,
    /// The last lines it printed: its work's, and its own beside it.
    printed: VecDeque<String>,
    asides: VecDeque<String>,
    /// The last line of either.
    latest: String,
    /// How many of the two it prints on are open still.
    open: u8,
    /// It has ended: well or not, and when that was seen.
    ended: Option<(bool, Instant)>,
    tab: u64,
    /// Where the design was as it began, where it changes it.
    together: Option<Together>,
}

impl Drop for Running {
    fn drop(&mut self) {
        assistant::stop(&mut self.child);
    }
}

/// How a run ended.
pub enum How {
    /// Well: what it printed.
    Done(Vec<String>),
    /// Badly: what it said of that.
    Failed(Vec<String>),
    /// The person stopped it.
    Stopped,
}

/// A run that's over.
pub struct Ended {
    pub name: String,
    pub changes: bool,
    pub tab: u64,
    pub together: Option<Together>,
    pub how: How,
}

/// Where programs are looked for.
enum Terminal {
    /// Where a terminal would: asked of the person's shell, once.
    Asked,
    /// Here. (None: where the app itself would.)
    Given(Option<OsString>),
}

/// The folders a terminal looks for programs in, asked for once.
fn terminals_path() -> Option<&'static OsString> {
    static PATH: OnceLock<Option<OsString>> = OnceLock::new();
    PATH.get_or_init(assistant::terminals_path).as_ref()
}

/// The extensions: those there are, the one about to be run, and the
/// one that's running.
pub struct Extensions {
    listed: Vec<Extension>,
    looked: Option<Instant>,
    asking: Option<Asking>,
    running: Option<Running>,
    /// What each that keeps no window was last asked, for the next time
    /// it's run until the app is closed. (What one that keeps its
    /// window is set to is kept in the settings, for good.)
    values: HashMap<String, Vec<Typed>>,
    terminal: Terminal,
    /// The terminal's folders are being asked for.
    looking: bool,
    /// The window that lists them, while it's up.
    managing: Option<Managing>,
    /// The one that's running is to be stopped: the window it keeps,
    /// which it was run from, was put away.
    stopping: bool,
}

/// The window that lists the extensions there are, and the ones there
/// are to download.
#[derive(Default)]
struct Managing {
    /// The one it's being asked whether to remove, by what it goes by.
    removing: Option<String>,
    /// Which list is showing: the ones there are (0), or the ones
    /// there are to download (1).
    list: usize,
    /// The ones there are to download, once that list has been shown.
    available: Option<Available>,
}

/// A line across the window, between two rows of a list.
pub(crate) fn rule(ui: &mut egui::Ui) {
    let colors = theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, colors.divider));
}

/// Something said in a list of the window, on as many lines as it takes.
pub(crate) fn quiet(ui: &mut egui::Ui, text: &str, size: f32, ink: egui::Color32) {
    let text = egui::RichText::new(text).font(theme::regular(size)).color(ink);
    ui.add(egui::Label::new(text).wrap().selectable(false));
}

/// What an extension may do to the design, and whose it says it is.
pub(crate) fn may(changes: bool, author: &str) -> String {
    let said = &words().extensions;
    let mut may = match changes {
        true => said.changes_short.to_string(),
        false => said.reads_short.to_string(),
    };
    if !author.trim().is_empty() {
        may += " · ";
        may += &said.by.replace("{author}", author.trim());
    }
    may
}

/// What a row of the window says of its extension, `wide`: its name,
/// with its version after it where it says one, and under it these
/// lines, each of its size and in its ink (one that says nothing isn't
/// there).
pub(crate) fn about(ui: &mut egui::Ui, wide: f32, name: &str, version: &str, lines: &[(String, f32, egui::Color32)]) {
    let colors = theme::palette(ui.ctx());
    ui.vertical(|ui| {
        ui.set_width(wide);
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            let name = egui::RichText::new(name)
                .font(theme::font(13.5, SEMIBOLD))
                .color(colors.text);
            ui.add(egui::Label::new(name).selectable(false));
            if !version.trim().is_empty() {
                quiet(ui, version.trim(), 12.0, colors.text_secondary);
            }
        });
        for (line, size, ink) in lines {
            if !line.trim().is_empty() {
                quiet(ui, line.trim(), *size, *ink);
            }
        }
    });
}

/// What the window that lists the extensions asks of the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Managed {
    /// One is to be added, from where it is on the computer.
    Add,
    /// This one is to be run on the design that's showing.
    Run(String),
    /// This one is to be removed.
    Remove(String),
    /// This one's folder is to be shown, or (None) the folder they're
    /// all kept in.
    Reveal(Option<String>),
    /// This one, downloaded, is to be put among the others: what it
    /// goes by, and its files as they came.
    Install(String, Files),
}

impl Default for Extensions {
    fn default() -> Extensions {
        Extensions {
            listed: Vec::new(),
            looked: None,
            asking: None,
            running: None,
            values: HashMap::new(),
            stopping: false,
            terminal: Terminal::Asked,
            looking: false,
            managing: None,
        }
    }
}

impl Extensions {
    /// Programs are looked for in these folders from now on (None:
    /// where the app itself would), and the person's shell isn't asked.
    pub fn search_in(&mut self, path: Option<OsString>) {
        self.terminal = Terminal::Given(path);
    }

    /// The extensions there are, by name: as the folder was a moment
    /// ago at most.
    pub fn list(&mut self, settings: &Settings) -> &[Extension] {
        if self.looked.is_none_or(|when| when.elapsed() >= LOOKED_FOR) {
            self.listed = folder(settings).map_or_else(Vec::new, |folder| listed_in(&folder));
            self.looked = Some(Instant::now());
            // (Where a terminal finds programs is asked for ahead, for
            // the first of them to start without a wait.)
            if matches!(self.terminal, Terminal::Asked) && !self.listed.is_empty() && !self.looking {
                self.looking = true;
                std::thread::spawn(|| {
                    terminals_path();
                });
            }
        }
        &self.listed
    }

    /// The buttons the extensions there are have at a place in the
    /// window, by name: of those that can be gone by, and say so.
    pub fn buttons(&mut self, settings: &Settings, place: Place) -> Vec<Shortcut> {
        let has = |extension: &Extension| {
            let manifest = extension.manifest.as_ref().ok()?;
            let button = manifest.button.as_ref().filter(|button| button.place == place)?;
            let about = match manifest.description.trim() {
                "" => manifest.name.clone(),
                about => format!("{}\n{about}", manifest.name),
            };
            Some(Shortcut {
                id: extension.id.clone(),
                name: manifest.name.clone(),
                about,
                drawing: extension.icon.clone().filter(|_| !button.icon.is_empty()),
            })
        };
        self.list(settings).iter().filter_map(has).collect()
    }

    /// The folder is looked in again the next time they're listed.
    pub fn relist(&mut self) {
        self.looked = None;
    }

    /// Shows the window that lists them.
    pub fn manage(&mut self) {
        self.managing = Some(Managing::default());
        self.relist();
    }

    /// Shows that window at the ones there are to download.
    pub fn get(&mut self) {
        self.managing = Some(Managing {
            list: 1,
            ..Managing::default()
        });
        self.relist();
    }

    /// Puts that window away.
    pub fn put_away(&mut self) {
        self.managing = None;
    }

    /// Whether the window that lists them is up.
    pub fn is_managing(&self) -> bool {
        self.managing.is_some()
    }

    /// The window that lists the extensions, while it's up. Under its
    /// name, with Add Extension at its right, the choice of two lists:
    /// the ones there are, and the ones there are to download, read
    /// from `source` the first time they're shown
    /// ([`Available::show`]). Of the ones there are, a row each: its
    /// name (and its version), what it says it does, and whether it
    /// changes the design or reads it (and whose it is); at the row's
    /// right Run (waiting unless one `can_run`), its folder shown, and
    /// Remove, which asks first, under the row. One whose file can't be
    /// gone by says why, and isn't run. At the foot, the folder they're
    /// kept in, and Done. Gives what it asks of the app.
    pub fn show_window(
        &mut self,
        ctx: &egui::Context,
        settings: &Settings,
        can_run: bool,
        source: &Source,
    ) -> Vec<Managed> {
        if self.managing.is_none() {
            return Vec::new();
        }
        let kept = folder(settings).is_some();
        let listed = self.list(settings).to_vec();
        let Some(managing) = &mut self.managing else {
            return Vec::new();
        };
        let colors = theme::palette(ctx);
        let said = words();
        let mut asked = Vec::new();
        let mut done = false;
        // (What was being downloaded comes whichever list is showing.)
        if let Some(available) = &mut managing.available {
            let came = available.take_in();
            asked.extend(came.into_iter().map(|(id, files)| Managed::Install(id, files)));
        }
        let shown = egui::Modal::new(egui::Id::unique("extensions"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(theme::TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(LIST_WIDE.min(ui.ctx().content_rect().width() - 100.0));
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(said.extensions.menu)
                            .font(theme::font(16.0, SEMIBOLD))
                            .color(colors.text),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::capsule(ui, said.extensions.add, false, kept).clicked() {
                            asked.push(Managed::Add);
                        }
                    });
                });
                ui.add_space(12.0);
                let lists = [
                    said.extensions.installed_list,
                    said.extensions.get.trim_end_matches('…'),
                ];
                let across = LISTS_WIDE.min(ui.available_width());
                if widgets::segmented(ui, "extensions-list", &lists, &mut managing.list, across) {
                    managing.removing = None;
                }
                ui.add_space(12.0);
                rule(ui);
                let tall = LIST_TALL.min(ui.ctx().content_rect().height() - 262.0).max(120.0);
                if managing.list == 1 {
                    let available = (managing.available).get_or_insert_with(|| Available::asking(source, ui.ctx()));
                    available.show(ui, source, &listed, kept, tall);
                } else {
                    // (As tall with one as with many: the window stays
                    // where it is as they're added and removed.)
                    egui::ScrollArea::vertical()
                        .id_salt("extensions-there-are")
                        .max_height(tall)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if listed.is_empty() {
                                ui.add_space(22.0);
                                quiet(ui, said.extensions.none_installed, 13.0, colors.text_secondary);
                                ui.add_space(22.0);
                            }
                            for (place, extension) in listed.iter().enumerate() {
                                if place > 0 {
                                    rule(ui);
                                }
                                ui.add_space(10.0);
                                let removing = managing.removing.as_deref() == Some(&extension.id);
                                ui.horizontal_top(|ui| {
                                    let wide = ui.available_width() - 156.0;
                                    let lines = match &extension.manifest {
                                        Ok(manifest) => vec![
                                            (manifest.description.clone(), 12.5, colors.text_secondary),
                                            (may(manifest.changes, &manifest.author), 11.5, colors.text_secondary),
                                        ],
                                        Err(why) => {
                                            vec![(
                                                said.extensions.unreadable.replace("{why}", why),
                                                12.0,
                                                colors.warning,
                                            )]
                                        }
                                    };
                                    let version = extension.version().unwrap_or_default();
                                    about(ui, wide, extension.name(), version, &lines);
                                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        if widgets::icon_button(ui, Icon::Delete, said.extensions.remove, 28.0)
                                            .clicked()
                                        {
                                            managing.removing = (!removing).then(|| extension.id.clone());
                                        }
                                        if widgets::icon_button(ui, Icon::Folder, said.extensions.show_folder, 28.0)
                                            .clicked()
                                        {
                                            asked.push(Managed::Reveal(Some(extension.id.clone())));
                                        }
                                        if extension.manifest.is_ok()
                                            && widgets::capsule(ui, said.extensions.run, false, can_run).clicked()
                                        {
                                            asked.push(Managed::Run(extension.id.clone()));
                                        }
                                    });
                                });
                                if removing {
                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        let ask = said.extensions.remove_ask.replace("{name}", extension.name());
                                        let ask =
                                            egui::RichText::new(ask).font(theme::regular(12.5)).color(colors.text);
                                        ui.add(egui::Label::new(ask).selectable(false));
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if widgets::capsule(ui, said.extensions.remove, true, true).clicked() {
                                                asked.push(Managed::Remove(extension.id.clone()));
                                                managing.removing = None;
                                            }
                                            if widgets::capsule(ui, said.cancel, false, true).clicked() {
                                                managing.removing = None;
                                            }
                                        });
                                    });
                                }
                                ui.add_space(10.0);
                            }
                        });
                }
                rule(ui);
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if widgets::capsule(ui, said.extensions.open_folder, false, kept).clicked() {
                        asked.push(Managed::Reveal(None));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::capsule(ui, said.done, true, true).clicked() {
                            done = true;
                        }
                    });
                });
            });
        // (Escape puts away what's asked of a removal first.)
        let escaped = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        if escaped && managing.removing.is_some() {
            managing.removing = None;
        } else if done || escaped || shown.should_close() {
            self.managing = None;
        }
        asked
    }

    /// Whether one is running.
    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// Whether one is about to be run, and what it asks is being set.
    pub fn is_asking(&self) -> bool {
        self.asking.is_some()
    }

    /// An extension was chosen: it's to be run as it is, where it asks
    /// nothing and was let run before; otherwise what it asks is shown
    /// first ([`Extensions::ask`]).
    pub fn choose(&mut self, id: &str, settings: &Settings) -> Option<Start> {
        if self.running.is_some() {
            return None;
        }
        // (As it is now, not as it was listed.)
        let extension = Extension::in_folder(folder(settings)?.join(id));
        let manifest = extension.manifest.clone().ok()?;
        let print = extension.print();
        let first = (settings.extensions_trusted.get(id) != Some(&print)).then_some(print);
        let values: Vec<Typed> = match manifest.window {
            // (One that keeps its window is set as it was left, the app
            // opened anew since or not: each thing asked by what it goes
            // by, where it's of the kind it was and is something it
            // takes; one that isn't, or is new, as it is at first.)
            Some(_) => {
                let kept = settings.extension_values.get(id);
                (manifest.params.iter())
                    .map(|param| {
                        (kept.and_then(|kept| kept.get(&param.id)))
                            .and_then(|kept| Typed::from_kept(param, kept))
                            .unwrap_or_else(|| Typed::at_first(&param.kind))
                    })
                    .collect()
            }
            None => {
                let kept = self.values.get(id);
                (manifest.params.iter().enumerate())
                    .map(|(place, param)| {
                        (kept.and_then(|kept| kept.get(place)))
                            .filter(|kept| kept.fits(&param.kind))
                            .cloned()
                            .unwrap_or_else(|| Typed::at_first(&param.kind))
                    })
                    .collect()
            }
        };
        let asking = Asking {
            extension,
            manifest,
            ran: values.clone(),
            values,
            first,
            answer: None,
        };
        // (One that keeps its window is run from it, whatever it asks.)
        if asking.first.is_none() && asking.manifest.params.is_empty() && asking.manifest.window.is_none() {
            return Some(Start {
                extension: asking.extension,
                manifest: asking.manifest,
                params: Vec::new(),
                windowed: false,
            });
        }
        self.asking = Some(asking);
        None
    }

    /// What's asked before an extension is run, while it is: what it's
    /// called and does, each thing it asks, and, the first time it's
    /// run as it is, the program it runs, in a line at the foot beside
    /// the buttons ([`first_time`]). Run, it's let run from then on,
    /// and is what's given to be started.
    ///
    /// One that keeps its window (its `window`) isn't put away as it's
    /// run: its button, by the name it gives it, is in Run's place and
    /// Close in Cancel's; while it runs that's said at the foot, before
    /// the buttons, once it has lasted a moment ([`SOON`]); what it found is shown under what it asks once it
    /// has ended ([`Extensions::answered`]), fainter once something it
    /// asks is set otherwise, and stays there while it's run again, as
    /// often as wanted, so the window is as tall all the while.
    /// Put away while it runs, it's stopped.
    pub fn ask(&mut self, ctx: &egui::Context, settings: &mut Settings) -> Option<Start> {
        let asking = self.asking.as_mut()?;
        let kept = asking.manifest.window.as_ref().map(|window| window.button.clone());
        // (At work for this window; and, where that has lasted long
        // enough to be said, the last line it printed.)
        let began = (self.running.as_ref())
            .filter(|_| kept.is_some())
            .map(|running| (running.began.elapsed(), running.latest.clone()));
        let busy = began.is_some();
        let at_work = match began {
            Some((lasted, latest)) if lasted >= SOON => Some(latest),
            Some((lasted, _)) => {
                ctx.request_repaint_after(SOON - lasted);
                None
            }
            None => None,
        };
        let colors = theme::palette(ctx);
        let said = words();
        let wrong = asking.wrong();
        let (mut run, mut cancel) = (false, false);
        let listed_before = egui::Popup::is_any_open(ctx);
        let shown = egui::Modal::new(egui::Id::unique("extension"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(theme::TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(WIDE);
                ui.label(
                    egui::RichText::new(&asking.manifest.name)
                        .font(theme::font(14.0, SEMIBOLD))
                        .color(colors.text),
                );
                if !asking.manifest.description.trim().is_empty() {
                    ui.add_space(4.0);
                    let about = egui::RichText::new(asking.manifest.description.trim())
                        .font(theme::regular(13.0))
                        .color(colors.text_secondary);
                    ui.add(egui::Label::new(about).wrap().selectable(false));
                }
                if !asking.manifest.params.is_empty() {
                    ui.add_space(8.0);
                }
                let before = asking.values.clone();
                // (What it asks waits while it's at work on what was set.)
                ui.add_enabled_ui(at_work.is_none(), |ui| {
                    for (param, value) in asking.manifest.params.iter().zip(&mut asking.values) {
                        let name = param.label();
                        let mut inside = row(ui, name);
                        match (&param.kind, value) {
                            (Kind::Toggle { .. }, Typed::On(on)) => {
                                if widgets::switch(&mut inside, name, *on).clicked() {
                                    *on = !*on;
                                }
                            }
                            (Kind::Number { .. }, Typed::Text(typed)) => {
                                let id = egui::Id::unique(("extension-param", &param.id));
                                field(&mut inside, 110.0, name, id, typed, "");
                            }
                            (Kind::Text { .. }, Typed::Text(typed)) => {
                                let id = egui::Id::unique(("extension-param", &param.id));
                                field(&mut inside, 220.0, name, id, typed, "");
                            }
                            (Kind::Choice { options, .. }, Typed::Chosen(chosen)) => {
                                let now = options.get(*chosen).map_or("", String::as_str);
                                let button = widgets::choice_box(&mut inside, name, now, 220.0);
                                egui::Popup::menu(&button)
                                    .align(egui::RectAlign::BOTTOM_END)
                                    .gap(4.0)
                                    .show(|ui| {
                                        ui.set_min_width(204.0);
                                        for (at, option) in options.iter().enumerate() {
                                            let named = egui::Button::new(option).selected(at == *chosen);
                                            if ui.add(named).clicked() {
                                                *chosen = at;
                                            }
                                        }
                                    });
                            }
                            _ => {}
                        }
                    }
                });
                if asking.values != before
                    && let Some(answer) = &mut asking.answer
                {
                    answer.stale = true;
                }
                if let Some(wrong) = &wrong {
                    ui.add_space(4.0);
                    let wrong = egui::RichText::new(wrong)
                        .font(theme::regular(12.0))
                        .color(colors.warning);
                    ui.add(egui::Label::new(wrong).wrap().selectable(false));
                }
                // (What was found stays while it's at work again: the
                // window isn't smaller meanwhile, to grow again after.)
                if let Some(answer) = asking.answer.as_ref().filter(|answer| !answer.lines.is_empty()) {
                    ui.add_space(12.0);
                    found(ui, colors, answer);
                }
                ui.add_space(14.0);
                let (go, away) = match kept.as_deref() {
                    Some("") => (said.extensions.run, said.close),
                    Some(button) => (button, said.close),
                    None => (said.extensions.run, said.cancel),
                };
                // (As tall as its buttons: a window that held more before
                // isn't kept that tall for them to sit in the middle of.)
                let foot = vec2(ui.available_width(), 28.0);
                ui.allocate_ui_with_layout(foot, Layout::right_to_left(Align::Center), |ui| {
                    if widgets::capsule(ui, go, true, wrong.is_none() && at_work.is_none()).clicked() {
                        run = true;
                    }
                    if widgets::capsule(ui, away, false, true).clicked() {
                        cancel = true;
                    }
                    // (That it's at work, or the first time's line, has
                    // what's left of the row, from its left.)
                    if at_work.is_some() || asking.first.is_some() {
                        ui.add_space(10.0);
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| match &at_work {
                            Some(latest) => working(ui, colors, latest),
                            None => first_time(ui, colors, &asking.manifest),
                        });
                    }
                });
            });
        // (What a window that's kept is set to is kept as it's set: it's
        // so the next time the app is opened, however it was closed.)
        if kept.is_some() {
            self.remember(settings);
        }
        // (Escape, or a press away, that puts a list away isn't the
        // window's too.)
        let escaped = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        let entered = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
        if cancel || ((escaped || shown.should_close()) && !listed_before) {
            self.remember(settings);
            self.asking = None;
            // (One at work for the window that's put away is stopped.)
            self.stopping = busy;
            return None;
        }
        if !(run || entered) || busy {
            return None;
        }
        let params = self.asking.as_ref()?.given()?;
        self.remember(settings);
        if kept.is_some() {
            let asking = self.asking.as_mut()?;
            asking.ran = asking.values.clone();
            if let Some(print) = asking.first.take() {
                settings.trusts(&asking.extension.id, &print);
            }
            return Some(Start {
                extension: asking.extension.clone(),
                manifest: asking.manifest.clone(),
                params,
                windowed: true,
            });
        }
        let asking = self.asking.take()?;
        if let Some(print) = &asking.first {
            settings.trusts(&asking.extension.id, print);
        }
        Some(Start {
            extension: asking.extension,
            manifest: asking.manifest,
            params,
            windowed: false,
        })
    }

    /// A run is over: where it was run from the window the extension
    /// keeps, and that's up still, how it ended is the window's to show
    /// (what it printed; or why it didn't finish, with that the design
    /// is as it was where it changes it), and nothing's given back.
    /// Otherwise it's given back, to be said.
    pub fn answered(&mut self, how: How, changes: bool) -> Option<How> {
        let kept = |asking: &&mut Asking| asking.manifest.window.is_some();
        let Some(asking) = self.asking.as_mut().filter(kept) else {
            return Some(how);
        };
        let said = &words().extensions;
        match how {
            How::Done(lines) => {
                asking.answer = Some(Answer {
                    well: true,
                    lines,
                    stale: asking.values != asking.ran,
                });
            }
            How::Failed(mut why) => {
                if why.is_empty() {
                    why.push(said.failed_silent.to_string());
                }
                if changes {
                    why.push(said.as_it_was.to_string());
                }
                asking.answer = Some(Answer {
                    well: false,
                    lines: why,
                    stale: asking.values != asking.ran,
                });
            }
            How::Stopped => {}
        }
        None
    }

    /// What the extension whose window is up was last found to say
    /// there: whether it ended well, whether it's of what was asked
    /// before, and its lines.
    pub fn answer(&self) -> Option<(bool, bool, &[String])> {
        let answer = self.asking.as_ref()?.answer.as_ref()?;
        Some((answer.well, answer.stale, &answer.lines))
    }

    /// Keeps what the one being asked was set to, for its next run: in
    /// the settings, by the extension, where it keeps its window, so
    /// it's set so when the app is opened again; otherwise until the
    /// app is closed.
    fn remember(&mut self, settings: &mut Settings) {
        let Some(asking) = &self.asking else {
            return;
        };
        match asking.manifest.window {
            Some(_) => settings.keeps_values(&asking.extension.id, asking.kept()),
            None => {
                self.values.insert(asking.extension.id.clone(), asking.values.clone());
            }
        }
    }

    /// Starts an extension's program, in its own folder, told where the
    /// server is and what it was asked; or says why it couldn't be.
    pub fn start(&mut self, start: &Start, with: With, ctx: &egui::Context) -> Result<(), String> {
        // (Never by a rehearsing copy of the app: see the rehearsal.)
        if crate::rehearsal::bars("an extension's program") {
            return Err("A lesson being rehearsed runs no extension.".into());
        }
        let (manifest, folder) = (&start.manifest, &start.extension.folder);
        let named = &manifest.run[0];
        let own = folder.join(named);
        let program = if own.is_file() { own } else { PathBuf::from(named) };
        let path = match &self.terminal {
            Terminal::Asked => terminals_path().cloned(),
            Terminal::Given(path) => path.clone(),
        };
        let params: Map<String, Value> = start.params.iter().cloned().collect();
        let mut command = assistant::command(&program, path.as_ref());
        command
            .args(&manifest.run[1..])
            .current_dir(folder)
            .env("BROIDY_MCP_URL", &with.address)
            .env("BROIDY_DESIGN", &with.design)
            .env("BROIDY_DESIGN_NAME", &with.design_name)
            .env("BROIDY_PARAMS", Value::Object(params).to_string())
            .env("BROIDY_LANGUAGE", Language::spoken().code())
            .env("BROIDY_VERSION", env!("CARGO_PKG_VERSION"))
            // (Not what this app was itself told, were it run by another.)
            .env_remove("BROIDY_WINDOW")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        match &with.file {
            Some(file) => command.env("BROIDY_DESIGN_FILE", file),
            None => command.env_remove("BROIDY_DESIGN_FILE"),
        };
        if start.windowed {
            command.env("BROIDY_WINDOW", "1");
        }
        for (id, value) in &start.params {
            let plain = match value {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            command.env(format!("BROIDY_PARAM_{}", id.to_ascii_uppercase()), plain);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt as _;
            command.process_group(0);
        }
        let mut child = command.spawn().map_err(|why| {
            if why.kind() == std::io::ErrorKind::NotFound {
                words().extensions.not_found.replace("{program}", named)
            } else {
                why.to_string()
            }
        })?;
        let (to, out) = channel();
        let mut open = 0;
        if let Some(stream) = child.stdout.take() {
            read_lines(stream, to.clone(), false, ctx.clone());
            open += 1;
        }
        if let Some(stream) = child.stderr.take() {
            read_lines(stream, to, true, ctx.clone());
            open += 1;
        }
        self.running = Some(Running {
            name: manifest.name.clone(),
            changes: manifest.changes,
            windowed: start.windowed,
            began: Instant::now(),
            child,
            out,
            printed: VecDeque::new(),
            asides: VecDeque::new(),
            latest: String::new(),
            open,
            ended: None,
            tab: with.tab,
            together: None,
        });
        Ok(())
    }

    /// Where the design was as the run that just started began: kept
    /// until it's over.
    pub fn began(&mut self, together: Together) {
        if let Some(running) = &mut self.running {
            running.together = Some(together);
        }
    }

    fn end(&mut self, how: impl FnOnce(&mut Running) -> How) -> Option<Ended> {
        let mut running = self.running.take()?;
        let how = how(&mut running);
        Some(Ended {
            name: running.name.clone(),
            changes: running.changes,
            tab: running.tab,
            together: running.together.take(),
            how,
        })
    }

    /// Takes in what the one that's running has printed, and sees
    /// whether it has ended: it's given, once it has.
    pub fn poll(&mut self, ctx: &egui::Context) -> Option<Ended> {
        if std::mem::take(&mut self.stopping) && self.running.is_some() {
            return self.end(|_| How::Stopped);
        }
        let running = self.running.as_mut()?;
        while let Ok(out) = running.out.try_recv() {
            let (kept, line, work) = match out {
                Out::Line(line) => (&mut running.printed, line, true),
                Out::Aside(line) => (&mut running.asides, line, false),
                Out::Over => {
                    running.open = running.open.saturating_sub(1);
                    continue;
                }
            };
            // (What's printed for a window that's kept has its cells.)
            let line = match running.windowed && work {
                true => cells(&line),
                false => assistant::plain(&line),
            };
            if line.trim_matches(['=', '\t', ' ']).is_empty() {
                continue;
            }
            running.latest.clone_from(&line);
            kept.push_back(line);
            if kept.len() > LINES_KEPT {
                kept.pop_front();
            }
        }
        if running.ended.is_none() {
            match running.child.try_wait() {
                Ok(Some(status)) => running.ended = Some((status.success(), Instant::now())),
                Ok(None) => {}
                Err(_) => running.ended = Some((false, Instant::now())),
            }
        }
        // (It ends without a word to the window: it's looked at again
        // shortly.)
        ctx.request_repaint_after(Duration::from_millis(100));
        let (well, when) = running.ended?;
        if running.open > 0 && when.elapsed() < LAST_WORDS {
            return None;
        }
        self.end(|running| {
            if well {
                How::Done(running.printed.drain(..).collect())
            } else if running.asides.is_empty() {
                How::Failed(running.printed.drain(..).collect())
            } else {
                How::Failed(running.asides.drain(..).collect())
            }
        })
    }

    /// Says that one is running, while one is: its name, the last line
    /// it printed, and Cancel, which stops it: it's given, stopped.
    pub fn show_running(&mut self, ctx: &egui::Context) -> Option<Ended> {
        // (One run from the window it keeps is said to be running there.)
        let kept = |asking: &Asking| asking.manifest.window.is_some();
        if self.asking.as_ref().is_some_and(kept) {
            return None;
        }
        let running = self.running.as_ref()?;
        let colors = theme::palette(ctx);
        let said = words();
        let mut stopped = false;
        let shown = egui::Modal::new(egui::Id::unique("extension-running"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(theme::TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(WIDE - 40.0);
                ui.label(
                    egui::RichText::new(said.extensions.running.replace("{name}", &running.name))
                        .font(theme::font(14.0, SEMIBOLD))
                        .color(colors.text),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(13.0).color(colors.text_secondary));
                    let latest = if running.latest.is_empty() {
                        said.extensions.starting
                    } else {
                        running.latest.as_str()
                    };
                    let latest = egui::RichText::new(latest)
                        .font(theme::regular(13.0))
                        .color(colors.text_secondary);
                    ui.add(egui::Label::new(latest).truncate().selectable(false));
                });
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::capsule(ui, said.cancel, true, true).clicked() {
                        stopped = true;
                    }
                });
            });
        let escaped = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
        if stopped || escaped || shown.should_close() {
            return self.end(|_| How::Stopped);
        }
        None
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
    fn an_extension_that_came_as_its_files_is_put_among_the_others() {
        fn gone(folder: &Path) -> Result<(), String> {
            std::fs::remove_dir_all(folder).map_err(|why| why.to_string())
        }
        fn kept(_: &Path) -> Result<(), String> {
            Err("the Trash is full".to_string())
        }
        let into = std::env::temp_dir().join(format!("broidy-extension-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&into);
        let file = |name: &str, text: &str| (name.to_string(), text.as_bytes().to_vec());
        let says = |version: &str| format!(r#"{{"name": "Count", "version": "{version}", "run": ["./lib/run.sh"]}}"#);
        let first = vec![
            file(MANIFEST, &says("1.0")),
            file("lib/run.sh", "#!/bin/sh\necho 3\n"),
            file("notes.txt", "kept with it"),
        ];
        add_files("count", &first, &into, gone).unwrap();
        let listed = listed_in(&into);
        assert_eq!(listed.len(), 1);
        assert_eq!((listed[0].id.as_str(), listed[0].version()), ("count", Some("1.0")));
        assert_eq!(
            std::fs::read_to_string(into.join("count/notes.txt")).unwrap(),
            "kept with it"
        );
        // (A file that begins as a script does is one that can be run.)
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = |file: &str| std::fs::metadata(into.join(file)).unwrap().permissions().mode() & 0o111;
            assert_eq!((mode("count/lib/run.sh"), mode("count/notes.txt")), (0o111, 0));
        }

        // Another by that name takes its place, whole: what the first
        // had and this hasn't is gone with it.
        let second = vec![file(MANIFEST, &says("1.1")), file("lib/run.sh", "echo 4")];
        add_files("count", &second, &into, gone).unwrap();
        assert_eq!(listed_in(&into)[0].version(), Some("1.1"));
        assert!(!into.join("count/notes.txt").exists());

        // What can't be gone by, what would land outside its folder,
        // and what can't take the place of the one there: nothing's
        // changed, and nothing's left behind.
        let torn = vec![file(MANIFEST, "{"), file("lib/run.sh", "echo 5")];
        assert!(matches!(
            add_files("count", &torn, &into, gone),
            Err(NotAdded::Unreadable(_))
        ));
        for name in [
            "../out.sh",
            "/out.sh",
            "lib/../../out.sh",
            "lib//run.sh",
            ".hidden",
            "lib\\run.sh",
            "c:run.sh",
        ] {
            let astray = vec![file(MANIFEST, &says("2.0")), file(name, "echo out")];
            assert!(
                matches!(add_files("count", &astray, &into, gone), Err(NotAdded::Failed(_))),
                "{name}"
            );
        }
        for id in ["../count", "a/b", ".count", ""] {
            assert!(
                matches!(add_files(id, &second, &into, gone), Err(NotAdded::Failed(_))),
                "{id}"
            );
        }
        let third = vec![file(MANIFEST, &says("3.0"))];
        assert_eq!(
            add_files("count", &third, &into, kept),
            Err(NotAdded::Failed("the Trash is full".into()))
        );
        assert_eq!(listed_in(&into)[0].version(), Some("1.1"));
        assert_eq!(
            std::fs::read_to_string(into.join("count/lib/run.sh")).unwrap(),
            "echo 4"
        );
        let there: Vec<_> = std::fs::read_dir(&into)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(there, ["count"]);
        assert!(!into.parent().unwrap().join("out.sh").exists());
        std::fs::remove_dir_all(into).unwrap();
    }

    #[test]
    fn whats_asked_is_given_as_it_was_set() {
        let manifest = Manifest::read(WHOLE).unwrap();
        let mut values: Vec<Typed> = manifest
            .params
            .iter()
            .map(|param| Typed::at_first(&param.kind))
            .collect();
        let given = |values: &[Typed]| -> Vec<Option<Value>> {
            (manifest.params.iter().zip(values))
                .map(|(param, value)| value.given(&param.kind))
                .collect()
        };
        // As it is until it's set: a whole number is one.
        assert_eq!(
            given(&values),
            [
                Some(Value::from(12)),
                Some(Value::from("#C8102E")),
                Some(Value::Bool(true)),
                Some(Value::from("Sparkle"))
            ]
        );
        // A number typed with a comma; one that isn't a number, and
        // one outside what it may be, aren't given.
        values[0] = Typed::Text(" 2,5 ".into());
        assert_eq!(given(&values)[0], Some(Value::from(2.5)));
        for wrong in ["twelve", "", "0", "201"] {
            values[0] = Typed::Text(wrong.into());
            assert_eq!(given(&values)[0], None, "{wrong}");
        }
        // What was set for another kind of thing isn't kept for this.
        assert!(Typed::On(true).fits(&manifest.params[2].kind));
        assert!(!Typed::On(true).fits(&manifest.params[0].kind));
        assert!(!Typed::Chosen(2).fits(&manifest.params[3].kind));
    }

    /// An extension that keeps its window, and what it asks there.
    const KEEPS: &str = r##"{
        "name": "Cost",
        "run": ["python3", "cost.py"],
        "window": {"button": "Calculate"},
        "params": [
            {"id": "price", "kind": "number", "default": 10, "min": 0, "max": 1000},
            {"id": "metres", "kind": "number", "default": 5000, "min": 1},
            {"id": "note", "kind": "text"},
            {"id": "spare", "kind": "toggle"},
            {"id": "currency", "kind": "choice", "options": ["Automatic", "Euro (€)", "Pound (£)"]}
        ]
    }"##;

    #[test]
    fn what_a_kept_window_was_set_to_is_there_when_the_app_opens_again() {
        use serde_json::json;
        let folder = std::env::temp_dir().join(format!("broidy-extensions-set-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let file = folder.join("settings.json");
        let own = folder.join("extensions/cost");
        std::fs::create_dir_all(&own).unwrap();
        // What its window asks as it's chosen, with the settings read
        // anew from their file, as they are when the app is opened.
        let asked = |manifest: &str| -> Vec<Typed> {
            std::fs::write(own.join(MANIFEST), manifest).unwrap();
            let mut extensions = Extensions::default();
            assert!(extensions.choose("cost", &Settings::kept_in(file.clone())).is_none());
            extensions.asking.expect("its window").values
        };
        let written = || -> Value { serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap() };
        let text = |text: &str| Typed::Text(text.to_string());

        // At first, as the extension has it; and nothing's kept of it.
        let at_first = vec![text("10"), text("5000"), text(""), Typed::On(false), Typed::Chosen(0)];
        assert_eq!(asked(KEEPS), at_first);

        // Set otherwise in its window, what it's set to is kept in the
        // settings, by the extension and by what each thing asked goes
        // by, with its kind: what's as it is at first isn't.
        let mut settings = Settings::kept_in(file.clone());
        let mut extensions = Extensions::default();
        extensions.choose("cost", &settings);
        let set = vec![
            text("12,5"),
            text("5000"),
            text("For Ana"),
            Typed::On(true),
            Typed::Chosen(1),
        ];
        extensions.asking.as_mut().unwrap().values = set.clone();
        extensions.remember(&mut settings);
        assert_eq!(
            written()["extension_values"],
            json!({"cost": {
                "price": {"number": "12,5"},
                "note": {"text": "For Ana"},
                "spare": {"toggle": true},
                "currency": {"choice": "Euro (€)"}
            }})
        );
        // The app opened again, it asks what it was left at.
        assert_eq!(asked(KEEPS), set);

        // Updated, it asks otherwise: what's kept is matched by what each
        // goes by and its kind, whatever their order. A choice is its
        // option wherever that is now; one asked as another kind, or as
        // a number the kept one is outside of, is at first; what's new is
        // at first; and what's no longer asked isn't.
        let updated = r##"{
            "name": "Cost",
            "run": ["python3", "cost.py"],
            "window": {"button": "Calculate"},
            "params": [
                {"id": "currency", "kind": "choice", "options": ["Automatic", "Pound (£)", "Euro (€)"]},
                {"id": "price", "kind": "number", "default": 8, "min": 0, "max": 10},
                {"id": "note", "kind": "number", "default": 3},
                {"id": "spare", "kind": "toggle"},
                {"id": "pieces", "kind": "number", "default": 1, "min": 1}
            ]
        }"##;
        assert_eq!(
            asked(updated),
            [Typed::Chosen(2), text("8"), text("3"), Typed::On(true), text("1")]
        );
        // (And as it was, as it was.)
        assert_eq!(asked(KEEPS), set);

        // What can't be gone by is at first: an option it no longer has,
        // a kind a later version knows, a number that isn't one. The rest
        // of the settings is read as ever.
        let mut later = written();
        later["extension_values"]["cost"] = json!({
            "currency": {"choice": "Yen (¥)"},
            "spare": {"switch": "on"},
            "price": {"number": "a lot"},
            "metres": "100",
            "note": {"text": "Kept"}
        });
        later["extensions_trusted"] = json!({"cost": "0123456789abcdef"});
        std::fs::write(&file, later.to_string()).unwrap();
        assert_eq!(
            asked(KEEPS),
            [
                text("10"),
                text("5000"),
                text("Kept"),
                Typed::On(false),
                Typed::Chosen(0)
            ]
        );
        assert!(Settings::kept_in(file.clone()).extensions_trusted.contains_key("cost"));

        // Set back to what it is at first, nothing's kept of it.
        let mut settings = Settings::kept_in(file.clone());
        let mut extensions = Extensions::default();
        extensions.choose("cost", &settings);
        extensions.asking.as_mut().unwrap().values = at_first.clone();
        extensions.remember(&mut settings);
        assert_eq!(written().get("extension_values"), None);
        extensions.asking.as_mut().unwrap().values = set.clone();
        extensions.remember(&mut settings);
        assert_eq!(asked(KEEPS), set);

        // Removed, it takes what it was set to with it, as it does its
        // being let run: added again, it's at first.
        settings.forgets_extension("cost");
        assert_eq!(written().get("extension_values"), None);
        assert_eq!(written().get("extensions_trusted"), None);
        assert_eq!(asked(KEEPS), at_first);

        // One that keeps no window keeps what it was set to for its next
        // run until the app is closed, as ever: not in the settings.
        let plain = KEEPS.replace(r#""window": {"button": "Calculate"},"#, "");
        std::fs::write(own.join(MANIFEST), &plain).unwrap();
        let mut extensions = Extensions::default();
        extensions.choose("cost", &settings);
        extensions.asking.as_mut().unwrap().values = set.clone();
        extensions.remember(&mut settings);
        assert_eq!(written().get("extension_values"), None);
        extensions.asking = None;
        extensions.choose("cost", &settings);
        assert_eq!(extensions.asking.expect("its window").values, set);
        assert_eq!(asked(&plain), at_first);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_extensions_of_a_folder_are_listed_by_name_each_with_what_its_files_come_to() {
        let folder = std::env::temp_dir().join(format!("broidy-extensions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        for (name, manifest) in [
            ("zebra", Some(r#"{"name": "Alpha", "run": ["./run.sh"]}"#)),
            ("apple", Some(r#"{"name": "beta", "run": ["sh", "run.sh"]}"#)),
            ("broken", Some("not json")),
            ("empty", None),
            (".hidden", Some(r#"{"name": "Hidden", "run": ["x"]}"#)),
        ] {
            std::fs::create_dir_all(folder.join(name)).unwrap();
            if let Some(manifest) = manifest {
                std::fs::write(folder.join(name).join(MANIFEST), manifest).unwrap();
            }
        }
        std::fs::write(folder.join("a file.txt"), "not an extension").unwrap();
        std::fs::write(folder.join("zebra/run.sh"), "echo one").unwrap();
        let listed = listed_in(&folder);
        let names: Vec<&str> = listed.iter().map(Extension::name).collect();
        assert_eq!(names, ["Alpha", "beta", "broken", "empty"]);
        assert_eq!(listed[0].id, "zebra");
        assert!(listed[2].manifest.is_err());
        assert_eq!(listed[3].manifest, Err(format!("there's no {MANIFEST} in it")));
        // What its files come to is the same until one of them is
        // another: the file it runs, or what it says of itself.
        let print = listed[0].print();
        assert_eq!(print, listed_in(&folder)[0].print());
        std::fs::write(folder.join("zebra/run.sh"), "echo two").unwrap();
        let changed = listed[0].print();
        assert_ne!(print, changed);
        std::fs::write(
            folder.join("zebra").join(MANIFEST),
            r#"{"name": "Alpha", "run": ["./run.sh"], "changes": true}"#,
        )
        .unwrap();
        assert_ne!(changed, listed_in(&folder)[0].print());
        // A folder that isn't there has none.
        assert!(listed_in(&folder.join("nowhere")).is_empty());
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Takes a folder away for good: what stands for the Trash here.
    fn gone(folder: &Path) -> Result<(), String> {
        std::fs::remove_dir_all(folder).map_err(|why| why.to_string())
    }

    fn kept(_: &Path) -> Result<(), String> {
        Err("the Trash is full".to_string())
    }

    fn filed(name: &str, bytes: &str) -> zip::Filed {
        zip::Filed {
            name: name.to_string(),
            bytes: bytes.as_bytes().to_vec(),
        }
    }

    #[test]
    fn an_extension_is_added_from_its_folder_its_file_or_an_archive() {
        let base = std::env::temp_dir().join(format!("broidy-extensions-added-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (from, into) = (base.join("from"), base.join("kept/extensions"));
        let manifest = r#"{"name": "Stars", "run": ["./run.sh"]}"#;
        let one = from.join("My Stars");
        std::fs::create_dir_all(one.join("lib/.git")).unwrap();
        std::fs::write(one.join(MANIFEST), manifest).unwrap();
        std::fs::write(one.join("run.sh"), "#!/bin/sh\necho one").unwrap();
        std::fs::write(one.join("lib/more.txt"), "more").unwrap();
        std::fs::write(one.join("lib/.git/config"), "history").unwrap();
        let read = |file: &str| std::fs::read_to_string(into.join(file)).ok();

        // Its folder, whole, but for what keeps its history: by the
        // folder's name, made one a folder may have anywhere.
        assert_eq!(add(&one, &into, gone), Ok("My-Stars".to_string()));
        assert_eq!(read("My-Stars/run.sh").as_deref(), Some("#!/bin/sh\necho one"));
        assert_eq!(read("My-Stars/lib/more.txt").as_deref(), Some("more"));
        assert!(!into.join("My-Stars/lib/.git").exists());
        assert_eq!(listed_in(&into)[0].name(), "Stars");
        // By the file in it; one of that name there is replaced, put
        // away first.
        std::fs::write(one.join("run.sh"), "#!/bin/sh\necho two").unwrap();
        assert_eq!(add(&one.join(MANIFEST), &into, gone), Ok("My-Stars".to_string()));
        assert_eq!(read("My-Stars/run.sh").as_deref(), Some("#!/bin/sh\necho two"));
        // Where the one there can't be put away, it stays as it was.
        std::fs::write(one.join("run.sh"), "#!/bin/sh\necho three").unwrap();
        assert_eq!(
            add(&one, &into, kept),
            Err(NotAdded::Failed("the Trash is full".to_string()))
        );
        assert_eq!(read("My-Stars/run.sh").as_deref(), Some("#!/bin/sh\necho two"));
        // One chosen where it's kept already is the one there is.
        assert_eq!(add(&into.join("My-Stars"), &into, kept), Ok("My-Stars".to_string()));

        // An archive with it at its top goes by the archive's name; one
        // with it in a folder, by the folder's. What begins as a
        // script does is a program; nothing lands outside its folder.
        let archive = from.join("comets.zip");
        let packed = zip::zip(&[
            filed(MANIFEST, r#"{"name": "Comets", "run": ["./run.sh"]}"#),
            filed("run.sh", "#!/bin/sh\necho comets"),
            filed("notes/read me.txt", "notes"),
            filed("../outside.txt", "out"),
            filed("__MACOSX/._run.sh", "a Mac's"),
        ]);
        std::fs::write(&archive, packed).unwrap();
        assert_eq!(add(&archive, &into, gone), Ok("comets".to_string()));
        assert_eq!(read("comets/notes/read me.txt").as_deref(), Some("notes"));
        assert!(!into.join("outside.txt").exists() && !into.join("comets/__MACOSX").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = |file: &str| std::fs::metadata(into.join(file)).unwrap().permissions().mode();
            assert_eq!(mode("comets/run.sh") & 0o111, 0o111);
            assert_eq!(mode("comets/notes/read me.txt") & 0o111, 0);
        }
        let packed = zip::zip(&[
            filed("broidy-main/README.md", "not of it"),
            filed(
                "broidy-main/extensions/moons/extension.json",
                r#"{"name": "Moons", "run": ["sh", "run.sh"]}"#,
            ),
            filed("broidy-main/extensions/moons/run.sh", "echo moons"),
        ]);
        std::fs::write(&archive, packed).unwrap();
        assert_eq!(add(&archive, &into, gone), Ok("moons".to_string()));
        assert_eq!(read("moons/run.sh").as_deref(), Some("echo moons"));
        assert!(!into.join("moons/README.md").exists());
        let names: Vec<String> = listed_in(&into).iter().map(|one| one.name().to_string()).collect();
        assert_eq!(names, ["Comets", "Moons", "Stars"]);

        // What isn't one isn't added, and nothing is left of the try.
        let several = zip::zip(&[filed("a/extension.json", manifest), filed("b/extension.json", manifest)]);
        let torn = zip::zip(&[filed("torn/extension.json", r#"{"name": "Torn", "run": []}"#)]);
        for (bytes, why) in [
            (zip::zip(&[filed("run.sh", "echo")]), NotAdded::NoManifest),
            (several, NotAdded::Several),
            (b"not an archive".to_vec(), NotAdded::NotZip),
            (torn, NotAdded::Unreadable("\"run\" names no program".to_string())),
        ] {
            std::fs::write(&archive, bytes).unwrap();
            assert_eq!(add(&archive, &into, gone), Err(why));
        }
        assert_eq!(add(&from, &into, gone), Err(NotAdded::NoManifest));
        let left: Vec<String> = (std::fs::read_dir(&into).unwrap())
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left.len(), 3, "{left:?}");
        for (name, tidied) in [
            (" .hidden ", "hidden"),
            ("a b/c", "a-b-c"),
            ("__", "extension"),
            ("maçã-2.", "maçã-2"),
        ] {
            assert_eq!(tidy(name), tidied);
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
