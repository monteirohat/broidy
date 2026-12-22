//! The lessons that are kept: each one the Agent panel's teacher gave,
//! as it was given, with the design it began from, to be opened again
//! from its card in the chat (since 0.3.17).
//!
//! They're kept in the app's own folder, beside the settings and the
//! chats (`lessons`, a folder for each by the lesson's id: `lesson.json`
//! and `start.svg`), never in a design's file or beside one. The fifty
//! last changed are kept, in memory and there, and the others' folders
//! taken away: only ever a lesson's own, named as its id is with its
//! lesson in it, whatever else may lie in that folder. With no folder of
//! the app's own they're kept for as long as the app runs. What's written
//! is written off to the side, by one thread, each file whole.

use crate::settings::Look;
use broidy_engine::model::Design;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};

/// How many lessons are kept: the last changed.
pub const MOST: usize = 50;

/// A lesson that's kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// What a video of it opens on, where that's another thing than
    /// its title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_title: Option<String>,
    /// Each step exactly as the agent gave it.
    pub steps: Vec<Value>,
    /// The design as it was before the first step, as Save writes one:
    /// kept in a file of its own beside the lesson's.
    #[serde(skip)]
    pub start: String,
    /// What was picked then, by where each object is in the design.
    #[serde(default)]
    pub picked: Vec<usize>,
    /// The tool in hand then, by its English name.
    #[serde(default)]
    pub tool: String,
    /// How the cloth was looked at then.
    #[serde(default)]
    pub look: Look,
    /// The design as the lesson left it, in short: to know it again.
    /// None until the lesson was shown through or closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<String>,
    /// When it last changed: larger, later.
    #[serde(default)]
    pub changed: u64,
    /// It was given to be shown in Split, on a copy beside the design:
    /// opened again on the design it began on, it's shown so again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub practice: bool,
    /// The pictures its steps lay on the design (see
    /// [`crate::drawing`]): each kept in a file of its own beside the
    /// lesson's, so that it plays again once the picture's own file is
    /// gone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<KeptPicture>,
}

/// A picture kept with a lesson.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeptPicture {
    /// The path the lesson's steps name it by.
    pub path: PathBuf,
    /// What it's called on the design.
    #[serde(default)]
    pub name: String,
    /// The file it's kept in, in the lesson's folder: "picture-1.png".
    pub file: String,
    #[serde(skip)]
    pub bytes: std::sync::Arc<Vec<u8>>,
}

impl KeptPicture {
    /// A picture that's been read, as the lesson's so many'th.
    pub fn of(picture: &crate::drawing::Picture, number: usize) -> KeptPicture {
        let ending = (picture.path.extension())
            .map(|ending| ending.to_string_lossy().to_lowercase())
            .filter(|ending| broidy_engine::raster::FILE_EXTENSIONS.contains(&ending.as_str()))
            .unwrap_or_else(|| "png".into());
        KeptPicture {
            path: picture.path.clone(),
            name: picture.name.clone(),
            file: format!("picture-{number}.{ending}"),
            bytes: picture.bytes.clone(),
        }
    }

    /// Whether its file's name is one written here: "picture-", a
    /// number, and a picture's ending. Nothing else is read as one, or
    /// written.
    fn named(&self) -> bool {
        let Some((number, ending)) = (self.file.strip_prefix("picture-")).and_then(|rest| rest.split_once('.')) else {
            return false;
        };
        !number.is_empty()
            && number.chars().all(|c| c.is_ascii_digit())
            && broidy_engine::raster::FILE_EXTENSIONS.contains(&ending)
    }
}

/// A design as it's told from another: what it holds, as Save would
/// write it, whatever it's called.
pub fn drawn(design: &Design) -> String {
    let mut unnamed = design.clone();
    unnamed.name = String::new();
    broidy_engine::io::design_to_svg(&unnamed)
}

/// That, in short: sixteen hexadecimal digits.
pub fn fingerprint(drawn: &str) -> String {
    // (FNV-1a, 64 bits: the same on every computer and in every version.)
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in drawn.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// A new lesson's id: sixteen hexadecimal digits, no two alike.
pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static MADE: AtomicU64 = AtomicU64::new(0);
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let nanos = since.map_or(0, |since| since.as_nanos() as u64);
    let made = MADE.fetch_add(1, Ordering::Relaxed);
    fingerprint(&format!("{nanos}-{made}-{}", std::process::id()))
}

enum Job {
    Keep(Box<Kept>),
    Forget(String),
    Settled(Sender<()>),
}

/// The lessons that are kept.
pub struct Lessons {
    folder: Option<PathBuf>,
    /// The last changed, the latest last.
    kept: Vec<Kept>,
    /// What's known of one that isn't among those: how many steps it
    /// has where it's kept, or that it isn't.
    known: HashMap<String, Option<usize>>,
    last: u64,
    jobs: Option<Sender<Job>>,
}

impl Default for Lessons {
    fn default() -> Lessons {
        Lessons::kept_in(None)
    }
}

const LESSON: &str = "lesson.json";
const START: &str = "start.svg";

/// Whether an id is one this module made: sixteen hexadecimal digits
/// ([`new_id`]), so nothing that names another folder, nor anything
/// someone put in the lessons' folder under a name of their own.
fn ours(id: &str) -> bool {
    id.len() == 16 && id.chars().all(|c| c.is_ascii_hexdigit())
}

/// Whether a folder in the lessons' is a lesson's own, written here:
/// named as a lesson's id is, with the lesson's file in it. Nothing
/// else there is ever taken away.
fn written_here(folder: &Path, id: &str) -> bool {
    ours(id) && folder.join(id).join(LESSON).is_file()
}

/// Takes a lesson's own folder away, and nothing that isn't one.
fn take_away(folder: &Path, id: &str) {
    if written_here(folder, id) {
        let _ = std::fs::remove_dir_all(folder.join(id));
    }
}

fn read(folder: &Path, id: &str) -> Option<Kept> {
    if !ours(id) {
        return None;
    }
    let at = folder.join(id);
    let text = std::fs::read_to_string(at.join(LESSON)).ok()?;
    let mut kept: Kept = serde_json::from_str(&text).ok()?;
    kept.start = std::fs::read_to_string(at.join(START)).ok()?;
    for picture in &mut kept.pictures {
        if !picture.named() {
            return None;
        }
        // (A file of its own folder, and no larger than a picture is
        // ever read.)
        let file = at.join(&picture.file);
        let about = std::fs::symlink_metadata(&file).ok()?;
        if !about.is_file() || about.len() > crate::drawing::MOST_FILE {
            return None;
        }
        picture.bytes = std::sync::Arc::new(std::fs::read(file).ok()?);
    }
    (kept.id == id && !kept.steps.is_empty()).then_some(kept)
}

fn write(folder: &Path, kept: &Kept) -> std::io::Result<()> {
    let at = folder.join(&kept.id);
    std::fs::create_dir_all(&at)?;
    // (Where it began doesn't change: written the once.)
    if !at.join(START).is_file() {
        crate::files::write_whole(&at.join(START), kept.start.as_bytes())?;
    }
    // (Nor does a picture: each is written the once.)
    for picture in kept.pictures.iter().filter(|picture| picture.named()) {
        if !at.join(&picture.file).is_file() {
            crate::files::write_whole(&at.join(&picture.file), &picture.bytes)?;
        }
    }
    let text = serde_json::to_string_pretty(kept).map_err(std::io::Error::other)?;
    crate::files::write_whole(&at.join(LESSON), text.as_bytes())
}

/// When each lesson kept in a folder last changed.
fn listed(folder: &Path) -> HashMap<String, u64> {
    let Ok(folders) = std::fs::read_dir(folder) else {
        return HashMap::new();
    };
    (folders.flatten())
        .map(|each| each.file_name().to_string_lossy().into_owned())
        // (What isn't a lesson's own folder is none of these: it's
        // neither counted nor, ever, taken away.)
        .filter(|id| written_here(folder, id))
        .map(|id| {
            let text = std::fs::read_to_string(folder.join(&id).join(LESSON)).ok();
            let changed = text
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                .and_then(|kept| kept["changed"].as_u64());
            // (A lesson that can't be read any more is the oldest there is.)
            (id, changed.unwrap_or(0))
        })
        .collect()
}

/// The thread that writes: one lesson at a time, and after each only
/// the last changed are left there.
fn worker(folder: PathBuf) -> Sender<Job> {
    let (jobs, waiting) = channel::<Job>();
    std::thread::spawn(move || {
        let mut there: Option<HashMap<String, u64>> = None;
        for job in waiting {
            match job {
                Job::Keep(kept) => {
                    let there = there.get_or_insert_with(|| listed(&folder));
                    if write(&folder, &kept).is_ok() {
                        there.insert(kept.id.clone(), kept.changed);
                    }
                    let mut all: Vec<(String, u64)> = there.iter().map(|(id, at)| (id.clone(), *at)).collect();
                    all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                    for (id, _) in all.into_iter().skip(MOST) {
                        take_away(&folder, &id);
                        there.remove(&id);
                    }
                }
                Job::Forget(id) => {
                    take_away(&folder, &id);
                    if let Some(there) = &mut there {
                        there.remove(&id);
                    }
                }
                Job::Settled(told) => {
                    let _ = told.send(());
                }
            }
        }
    });
    jobs
}

impl Lessons {
    /// The lessons kept in a folder; with none, for as long as the app
    /// runs. (Nothing is read or made there until a lesson is kept or
    /// asked for.)
    pub fn kept_in(folder: Option<PathBuf>) -> Lessons {
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        Lessons {
            folder,
            kept: Vec::new(),
            known: HashMap::new(),
            last: since.map_or(0, |since| since.as_millis() as u64),
            jobs: None,
        }
    }

    fn job(&mut self, job: Job) {
        let Some(folder) = &self.folder else {
            return;
        };
        let jobs = self.jobs.get_or_insert_with(|| worker(folder.clone()));
        let _ = jobs.send(job);
    }

    /// Keeps a lesson, as it is now: the latest changed.
    pub fn keep(&mut self, mut kept: Kept) {
        if !ours(&kept.id) {
            return;
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        self.last = (self.last + 1).max(now.map_or(0, |now| now.as_millis() as u64));
        kept.changed = self.last;
        self.kept.retain(|other| other.id != kept.id);
        self.known.remove(&kept.id);
        self.kept.push(kept.clone());
        let over = self.kept.len().saturating_sub(MOST);
        for gone in self.kept.drain(..over) {
            self.known.insert(gone.id, None);
        }
        self.job(Job::Keep(Box::new(kept)));
    }

    /// A lesson that's kept, by its id.
    pub fn get(&mut self, id: &str) -> Option<Kept> {
        if let Some(kept) = self.kept.iter().find(|kept| kept.id == id) {
            return Some(kept.clone());
        }
        if self.known.get(id) == Some(&None) {
            return None;
        }
        // (What's being written is written first.)
        self.settle();
        let read = self.folder.as_ref().and_then(|folder| read(folder, id));
        self.known
            .insert(id.to_string(), read.as_ref().map(|kept| kept.steps.len()));
        read
    }

    /// How many steps a kept lesson has; none, where it's no longer kept.
    pub fn steps(&mut self, id: &str) -> Option<usize> {
        if let Some(kept) = self.kept.iter().find(|kept| kept.id == id) {
            return Some(kept.steps.len());
        }
        if let Some(known) = self.known.get(id) {
            return *known;
        }
        self.get(id).map(|kept| kept.steps.len())
    }

    /// A lesson that can't be read any more is let go of.
    pub fn forget(&mut self, id: &str) {
        self.kept.retain(|kept| kept.id != id);
        self.known.insert(id.to_string(), None);
        if ours(id) {
            self.job(Job::Forget(id.to_string()));
        }
    }

    /// Waits for what was to be written to be written.
    pub fn settle(&self) {
        let Some(jobs) = &self.jobs else {
            return;
        };
        let (told, settled) = channel();
        if jobs.send(Job::Settled(told)).is_ok() {
            let _ = settled.recv_timeout(std::time::Duration::from_secs(20));
        }
    }
}

#[cfg(test)]
mod tests;
