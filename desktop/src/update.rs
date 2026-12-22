//! The app's version, whether there's a newer one, and the newer one
//! put in this one's place.

use crate::install::{self, Asset, Copy, Failure, Fetch, Marks, Progress, Restart, Restarts, Watch};
use crate::theme::{self, SEMIBOLD};
use crate::widgets;
use crate::words::words;
use eframe::egui::{self, Align, Key, Layout, Modifiers};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

/// The version this is: the repository's, which the engine has too.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The repository's releases, as GitHub lists them.
pub const RELEASES: &str = "https://api.github.com/repos/monteirohat/broidy/releases?per_page=50";

/// What a release is tagged with, before its version: "v0.1.1".
pub const TAG: &str = "v";

/// Where a release is read about and downloaded: its tag follows.
const PAGE: &str = "https://github.com/monteirohat/broidy/releases/tag/";

/// Where every release is read about.
pub const ALL_RELEASES: &str = "https://github.com/monteirohat/broidy/releases";

/// Where the Microsoft Store shows what it has to update: the way to
/// a newer version for a copy the store put there.
pub const STORE_UPDATES: &str = "ms-windows-store://downloadsandupdates";

/// A version of the app newer than this one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// "1.0.1".
    pub version: String,
    /// Its page, to read about it and download it from.
    pub page: String,
    /// Its files, one of which takes this copy's place.
    pub files: Vec<Asset>,
    /// Its file for this copy has been downloaded and checked off to the
    /// side, and is ready to be put in place: the bars offer Relaunch
    /// to Update.
    pub ready: bool,
}

/// A release's files, as GitHub lists them with it: those that say
/// their name, where they're downloaded from and how large they are.
fn files(release: &serde_json::Value) -> Vec<Asset> {
    let listed = release["assets"].as_array().map(Vec::as_slice).unwrap_or_default();
    (listed.iter())
        .filter_map(|file| {
            Some(Asset {
                name: file["name"].as_str()?.to_string(),
                url: file["browser_download_url"].as_str()?.to_string(),
                size: file["size"].as_u64()?,
                // ("sha256:" and the sum, where it gives one.)
                sha256: (file["digest"].as_str())
                    .and_then(|digest| digest.strip_prefix("sha256:"))
                    .map(str::to_string),
            })
        })
        .collect()
}

/// A version's three numbers: "1.0.1" is 1, 0 and 1. None for anything
/// else (a version still being tried out, "1.1.0-beta", is none).
fn numbers(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.split('.').map(|part| {
        let digits = !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
        digits.then(|| part.parse::<u64>().ok()).flatten()
    });
    let numbers = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(numbers)
}

/// Whether bytes are GitHub's list of the releases: a list, of
/// whatever. (What it says where it won't give the list isn't one.)
fn is_list(json: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(json).is_ok_and(|listed| listed.is_array())
}

/// The newest of the releases in GitHub's list of them, where it's
/// newer than the version `than`. None where there's none, or the
/// list can't be read.
pub fn newest(json: &[u8], than: &str) -> Option<Release> {
    let listed: serde_json::Value = serde_json::from_slice(json).ok()?;
    let this = numbers(than)?;
    let is_set = |release: &serde_json::Value, what: &str| release[what].as_bool().unwrap_or(false);
    (listed.as_array()?.iter())
        // (Not one that isn't out yet, nor one put out to be tried.)
        .filter(|release| !is_set(release, "draft") && !is_set(release, "prerelease"))
        .filter_map(|release| {
            let version = release["tag_name"].as_str()?.strip_prefix(TAG)?;
            Some((numbers(version)?, version, release))
        })
        .filter(|(numbers, _, _)| *numbers > this)
        .max_by_key(|(numbers, _, _)| *numbers)
        .map(|(_, version, release)| Release {
            version: version.to_string(),
            page: format!("{PAGE}{TAG}{version}"),
            files: files(release),
            ready: false,
        })
}

/// What the release of `version` says of itself, in GitHub's list of
/// the releases: its notes, as they were written (Markdown). None where
/// there's no such release, it says nothing, or the list can't be read.
pub fn notes(json: &[u8], version: &str) -> Option<String> {
    let listed: serde_json::Value = serde_json::from_slice(json).ok()?;
    let tag = format!("{TAG}{version}");
    (listed.as_array()?.iter())
        .find(|release| release["tag_name"].as_str() == Some(tag.as_str()))
        .and_then(|release| release["body"].as_str())
        .map(str::trim)
        .filter(|notes| !notes.is_empty())
        .map(str::to_string)
}

/// A line of a release's notes, read enough to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Noted {
    /// What a part of them is about.
    Heading(String),
    /// One of a list, and how far in it is: 0, or 1 for one of a list
    /// under another's.
    Point(usize, String),
    /// Anything else: a paragraph.
    Words(String),
}

/// Words as they're read, without what Markdown marks them with: a
/// link is what it says, and what's strong or code is itself alone.
fn plain(marked: &str) -> String {
    let mut read = String::new();
    let mut rest = marked;
    while let Some(open) = rest.find('[') {
        let link = rest[open..].find("](").map(|shut| open + shut);
        let end = link.and_then(|shut| rest[shut..].find(')').map(|end| shut + end));
        match (link, end) {
            (Some(shut), Some(end)) => {
                read.push_str(&rest[..open]);
                read.push_str(&rest[open + 1..shut]);
                rest = &rest[end + 1..];
            }
            _ => {
                read.push_str(&rest[..=open]);
                rest = &rest[open + 1..];
            }
        }
    }
    read.push_str(rest);
    read.replace("**", "").replace('`', "")
}

/// A release's notes, a line at a time: its headings, the points of its
/// lists and its paragraphs (each on one line, however it was broken).
pub fn read_notes(markdown: &str) -> Vec<Noted> {
    let mut read: Vec<Noted> = Vec::new();
    // (A paragraph goes on until an empty line, or something else.)
    let mut going = false;
    for line in markdown.lines() {
        let inside = line.trim_start();
        let depth = usize::from(line.len() - inside.len() >= 2);
        let text = inside.trim_end();
        if text.is_empty() {
            going = false;
        } else if let Some(heading) = text.strip_prefix('#') {
            read.push(Noted::Heading(plain(heading.trim_start_matches('#').trim())));
            going = false;
        } else if let Some(point) = text.strip_prefix("- ").or(text.strip_prefix("* ")) {
            read.push(Noted::Point(depth, plain(point.trim())));
            going = false;
        } else if let (true, Some(Noted::Words(words))) = (going, read.last_mut()) {
            words.push(' ');
            words.push_str(&plain(text));
        } else {
            read.push(Noted::Words(plain(text)));
            going = true;
        }
    }
    read
}

/// Shows a page in the browser the system opens pages with. (Asked of
/// the system itself: the app has nothing of its own to open one.)
pub fn show_page(page: &str) {
    // (Never by a rehearsing copy of the app: see the rehearsal.)
    if crate::rehearsal::bars("the browser") {
        return;
    }
    let mut asked = if cfg!(target_os = "macos") {
        std::process::Command::new("open")
    } else if cfg!(target_os = "windows") {
        let mut asked = std::process::Command::new("rundll32");
        asked.arg("url.dll,FileProtocolHandler");
        asked
    } else {
        std::process::Command::new("xdg-open")
    };
    // (It's not waited for, nor is anything said where there's no browser.)
    let _ = asked.arg(page).spawn();
}

/// Where a press of a bar's Update is kept until it's seen to.
fn pressed_in_a_bar() -> egui::Id {
    egui::Id::unique("update-pressed-in-a-bar")
}

/// The way to a newer version, in a bar: a capsule that says Update,
/// with which version it is to hover for; or, once its file has been
/// downloaded off to the side, Relaunch to Update. Pressed, the newer
/// version is put in this one's place (see [`Updates::show`], which
/// sees to the press).
pub fn button(ui: &mut egui::Ui, release: &Release) {
    let said = crate::words::words();
    let (name, hint) = match release.ready {
        true => (said.relaunch_to_update, said.update_ready(&release.version)),
        false => (said.update, said.update_available(&release.version)),
    };
    if crate::widgets::capsule(ui, name, true, true)
        .on_hover_text(hint)
        .clicked()
    {
        ui.ctx().data_mut(|kept| kept.insert_temp(pressed_in_a_bar(), true));
    }
}

/// What a newer version is put in this one's place with: the app's
/// own, or the tests'.
#[derive(Clone, Debug)]
pub struct Means {
    /// How this copy of the app is where it is.
    pub copy: Copy,
    /// What downloads a release's file.
    pub fetch: Fetch,
    /// What starts the newer version.
    pub restart: Restarts,
    /// The folder a newer version's file is downloaded into, the same
    /// each time: `broidy-update` in the system's temporary folder.
    pub room: PathBuf,
    /// The folder of the app's own where an update keeps what's to
    /// outlast the app closing for the newer version: the designs open,
    /// and the marks the two versions tell each other by (beside the
    /// settings: see `App::new`). None, where the settings are kept
    /// nowhere: the designs can't be kept then, and nothing's put back.
    pub marks: Option<Marks>,
    /// How long after a download off to the side failed it's tried
    /// again, while the app is open (and at once, where a newer version
    /// is looked for again).
    pub again_after: Duration,
}

/// How long after a download off to the side failed it's tried again.
pub const AGAIN_AFTER: Duration = Duration::from_secs(60 * 60);

impl Default for Means {
    fn default() -> Means {
        Means {
            copy: Copy::of_this(),
            fetch: install::fetch,
            restart: install::restart,
            room: std::env::temp_dir().join("broidy-update"),
            marks: None,
            again_after: AGAIN_AFTER,
        }
    }
}

/// A newer version on its way to this one's place.
enum Installing {
    /// Designs have changes that aren't saved, and can't be kept for the
    /// newer version: they're named, and nothing's fetched.
    Unsaved(Vec<String>),
    /// Its file is being fetched, checked and put in place, off to
    /// the side: how far it is, and what it comes to.
    Fetching {
        version: String,
        size: u64,
        progress: Arc<Progress>,
        coming: Receiver<Result<Restart, Failure>>,
    },
    /// It couldn't be: why, with the page it can be got from by hand.
    Failed { page: String, why: Failure },
}

/// The newer version's file, downloaded and checked off to the side as
/// the app is used, before anything is asked (unless Settings says not
/// to): Update is Relaunch to Update once it's ready.
enum Background {
    /// On its way: how far it is (to give it up by), and where it is
    /// once it's come and checked out.
    Coming {
        version: String,
        progress: Arc<Progress>,
        coming: Receiver<Result<PathBuf, Failure>>,
    },
    /// Downloaded and checked, where it is: ready to be put in place.
    Ready { version: String, at: PathBuf },
    /// It failed, or didn't check out, and was taken away (or Update took
    /// it, to put in place): tried again once [`Means::again_after`] is
    /// past since, or the newer version is found again.
    Dropped { version: String, since: Instant },
    /// A version put in place before that didn't start: not downloaded
    /// by itself again. Update still downloads it, pressed.
    Passed(String),
}

/// A release's file for this copy, fetched into the room it's downloaded
/// into ([`Means::room`]) and checked by its size and sum: where it is.
/// One that's there already and checks out (downloaded before, by this
/// run or an earlier one) is taken as it is. Otherwise it's downloaded
/// into a file of its own beside it (its name and `.part`), begun again
/// from the start whatever's there (a download cut short isn't gone on
/// with), and given its name once it checks out; what doesn't is taken
/// away. Anything else in the room is taken away first: other versions'
/// files, and what was left of them.
pub fn fetched(means: &Means, file: &Asset, progress: &Progress) -> Result<PathBuf, Failure> {
    let room = &means.room;
    std::fs::create_dir_all(room).map_err(|why| Failure::NotPlaced(why.to_string()))?;
    let at = room.join(&file.name);
    let part = room.join(format!("{}.part", file.name));
    for inside in std::fs::read_dir(room).into_iter().flatten().flatten() {
        let other = inside.path();
        if other != at && other != part {
            let _ = std::fs::remove_file(&other);
            let _ = std::fs::remove_dir_all(&other);
        }
    }
    let checks = |at: &Path| install::summed(at).is_some_and(|sum| install::check(file, at, &sum).is_ok());
    if at.is_file() && checks(&at) {
        progress.come.store(file.size, Ordering::Relaxed);
        return Ok(at);
    }
    let _ = std::fs::remove_file(&at);
    let came = (means.fetch)(file, &part, progress).and_then(|sum| install::check(file, &part, &sum));
    let named = came.and_then(|()| std::fs::rename(&part, &at).map_err(|why| Failure::NotPlaced(why.to_string())));
    if named.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    named.map(|()| at)
}

/// A release's file for this copy, downloaded and checked off to the
/// side ([`fetched`]), and what's in it looked into as it would be to
/// put it in place ([`install::verify`]), unpacked beside the room: a
/// file that doesn't hold it is taken away.
fn quietly(means: &Means, file: &Asset, progress: &Progress) -> Result<PathBuf, Failure> {
    let at = fetched(means, file, progress)?;
    let mut looking = means.room.file_name().unwrap_or_default().to_owned();
    looking.push("-looked-into");
    install::verify(&means.copy, &at, &means.room.with_file_name(looking)).inspect_err(|_| {
        let _ = std::fs::remove_file(&at);
    })?;
    Ok(at)
}

/// Where the releases are read from.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Source {
    /// The repository, at [`RELEASES`].
    #[default]
    Repository,
    /// A list handed over as it would have come, for what can't reach
    /// the repository: the tests.
    Handed(Vec<u8>),
}

impl Source {
    /// The list of releases as it is now. (It waits for the answer: not
    /// to be asked for where the window is drawn.)
    pub fn list(&self) -> Option<Vec<u8>> {
        match self {
            Source::Handed(json) => Some(json.clone()),
            Source::Repository => {
                let agent: ureq::Agent = ureq::Agent::config_builder()
                    .timeout_global(Some(Duration::from_secs(20)))
                    .build()
                    .into();
                let mut answer = (agent.get(RELEASES))
                    .header("Accept", "application/vnd.github+json")
                    .call()
                    .ok()?;
                answer.body_mut().read_to_vec().ok()
            }
        }
    }
}

/// What looking for a newer version came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Looked {
    /// There's this one.
    Newer(Release),
    /// There's none: this is the newest.
    Newest,
    /// The releases couldn't be read.
    Unreached,
}

/// Whether there's a newer version: looked for off to the side, so the
/// window never waits; and what was found. Looked for as the app
/// starts, nothing's said unless there is one (the bars have Update
/// then); looked for because it was asked for (Check for Updates…),
/// what it comes to is said, whatever it is. A newer version found is
/// downloaded and checked off to the side as the app is used, unless
/// Settings says not to ([`Updates::downloads`]): the bars' Update is
/// Relaunch to Update once it's ready.
#[derive(Default)]
pub struct Updates {
    found: Option<Release>,
    looking: Option<Receiver<Looked>>,
    /// The version it's looked past: this one's, but in the tests.
    than: Option<&'static str>,
    /// It was asked for, and what it came to is being said, or will
    /// be once it's known.
    asked: bool,
    answer: Option<Looked>,
    /// What a newer version is put in this one's place with.
    pub means: Means,
    installing: Option<Installing>,
    /// The newer version's file, downloaded off to the side.
    background: Option<Background>,
    /// A newer version found is downloaded off to the side by itself
    /// (Settings › General: Download updates automatically).
    pub downloads: bool,
}

impl Updates {
    /// Looks for a version newer than this one. Nothing is said where
    /// there's none, or the releases can't be reached.
    pub fn look(&mut self, ctx: &egui::Context, source: Source) {
        self.look_past(ctx, source, VERSION);
    }

    /// Looks for a version newer than `version`.
    pub fn look_past(&mut self, ctx: &egui::Context, source: Source, version: &'static str) {
        // (A rehearsing copy of the app reaches nothing on the network:
        // quietly, what would come from there isn't there.)
        if crate::rehearsal::on() {
            return;
        }
        let (find, looking) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let looked = match source.list() {
                Some(json) if is_list(&json) => newest(&json, version).map_or(Looked::Newest, Looked::Newer),
                _ => Looked::Unreached,
            };
            if find.send(looked).is_ok() {
                ctx.request_repaint();
            }
        });
        (self.looking, self.than) = (Some(looking), Some(version));
    }

    /// Looks for a newer version because it was asked for: what it
    /// comes to is said, in a panel of its own (see [`Updates::show`]).
    pub fn ask(&mut self, ctx: &egui::Context, source: Source) {
        self.look_past(ctx, source, self.than.unwrap_or(VERSION));
        (self.asked, self.answer) = (true, None);
    }

    /// What a look that was asked for is at: nothing asked; still
    /// looking (`Some(None)`); or what it came to.
    pub fn asked(&self) -> Option<Option<&Looked>> {
        self.asked.then_some(self.answer.as_ref())
    }

    /// Takes in what the look came to, once it's known.
    fn take_in(&mut self) {
        let Some(looking) = &self.looking else {
            return;
        };
        match looking.try_recv() {
            Ok(looked) => {
                // (A newer one found before stays found where the
                // releases can't be read now.)
                match &looked {
                    Looked::Newer(release) => {
                        // (Found again: what failed to come is tried
                        // again now.)
                        if matches!(self.background, Some(Background::Dropped { .. })) {
                            self.background = None;
                        }
                        self.found = Some(release.clone());
                    }
                    Looked::Newest => {
                        self.found = None;
                        self.forget_downloads();
                    }
                    Looked::Unreached => {}
                }
                self.looking = None;
                if self.asked {
                    self.answer = Some(looked);
                }
            }
            Err(TryRecvError::Empty) => {}
            // (What was looking went away without a word.)
            Err(TryRecvError::Disconnected) => {
                self.looking = None;
                if self.asked {
                    self.answer = Some(Looked::Unreached);
                }
            }
        }
    }

    /// Lets go of what's downloaded, and takes it away: there's nothing
    /// newer than this version. (Only of a copy that updates itself:
    /// another downloads nothing, and the room isn't its own to touch.)
    fn forget_downloads(&mut self) {
        if let Some(Background::Coming { progress, .. }) = &self.background {
            progress.stop.store(true, Ordering::Relaxed);
        }
        self.background = None;
        if self.means.copy.updates_itself() {
            let _ = std::fs::remove_dir_all(&self.means.room);
        }
    }

    /// The newer version there is, once it's been found; and whether its
    /// file is ready, downloaded off to the side.
    pub fn found(&mut self) -> Option<&Release> {
        self.take_in();
        let ready = self.ready().is_some();
        if let Some(found) = &mut self.found {
            found.ready = ready;
        }
        self.found.as_ref()
    }

    /// The newer version's file, where it's been downloaded and checked
    /// off to the side, ready to be put in place.
    pub fn ready(&self) -> Option<&Path> {
        match (&self.background, &self.found) {
            (Some(Background::Ready { version, at }), Some(found)) if *version == found.version => Some(at),
            _ => None,
        }
    }

    /// Whether the newer version's file is being downloaded off to the
    /// side.
    pub fn downloading(&self) -> bool {
        matches!(self.background, Some(Background::Coming { .. }))
    }

    /// Sees to what's off to the side, as the window is drawn: what the
    /// look for a newer version came to, and its file downloaded and
    /// checked as the app is used, where Settings says so and this copy
    /// updates itself. A download that fails, or doesn't check out, is
    /// taken away and tried again later ([`Means::again_after`], or as
    /// soon as the newer version is found again); one that's coming is
    /// given up once Settings says not to. A version that was put in
    /// place before and didn't start isn't downloaded by itself.
    pub fn tend(&mut self, ctx: &egui::Context) {
        // (A rehearsing copy of the app reaches nothing on the network:
        // quietly, what would come from there isn't there.)
        if crate::rehearsal::on() {
            return;
        }
        self.take_in();
        if let Some(Background::Coming { version, coming, .. }) = &self.background {
            let came = match coming.try_recv() {
                Ok(came) => Some(came),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err(Failure::Unreached)),
            };
            if let Some(came) = came {
                let version = version.clone();
                self.background = Some(match came {
                    Ok(at) => Background::Ready { version, at },
                    Err(_) => Background::Dropped {
                        version,
                        since: Instant::now(),
                    },
                });
            }
        }
        let Some(release) = &self.found else {
            return;
        };
        if !self.downloads {
            // (Given up; what's come stays, as ready as it was.)
            if let Some(Background::Coming { progress, .. }) = &self.background {
                progress.stop.store(true, Ordering::Relaxed);
                self.background = None;
            }
            return;
        }
        // (Not while it's on its way to this one's place: Update has it.)
        if self.installing.is_some() {
            return;
        }
        let Some(file) = self.means.copy.file(&release.version, &release.files).cloned() else {
            return;
        };
        let due = match &self.background {
            None => true,
            Some(
                Background::Coming { version, .. } | Background::Ready { version, .. } | Background::Passed(version),
            ) => *version != release.version,
            Some(Background::Dropped { version, since }) => {
                let due = *version != release.version || since.elapsed() >= self.means.again_after;
                if !due {
                    ctx.request_repaint_after(self.means.again_after.saturating_sub(since.elapsed()));
                }
                due
            }
        };
        if !due {
            return;
        }
        if let Some(Background::Coming { progress, .. }) = &self.background {
            progress.stop.store(true, Ordering::Relaxed);
        }
        let version = release.version.clone();
        if self.means.marks.as_ref().and_then(Marks::failed).as_deref() == Some(version.as_str()) {
            self.background = Some(Background::Passed(version));
            return;
        }
        let progress = Arc::new(Progress::default());
        let (done, coming) = channel();
        let (means, shared, ctx) = (self.means.clone(), progress.clone(), ctx.clone());
        std::thread::spawn(move || {
            if done.send(quietly(&means, &file, &shared)).is_ok() {
                ctx.request_repaint();
            }
        });
        self.background = Some(Background::Coming {
            version,
            progress,
            coming,
        });
    }

    /// Whether a newer version is on its way to this one's place, or
    /// something's being said of that.
    pub fn installing(&self) -> bool {
        self.installing.is_some()
    }

    /// Puts the newer version there is in this one's place, the way
    /// this copy came to be where it is (see [`Copy`]): its file, where
    /// it's been downloaded off to the side already or is on its way,
    /// or else fetched from the release now and checked, is installed
    /// off to the side, with how far it is shown, and the app is then
    /// started again as the newer one ([`Updates::show`] says when).
    /// `unsaved`: designs with changes that aren't saved and can't be
    /// kept for the newer version to open, which are named instead,
    /// and nothing done, where there are any. A copy the Microsoft Store
    /// put there is shown the store's updates; and one that nothing can
    /// be put over, or a release without the file for it, the release's
    /// page, to get it from by hand.
    pub fn install(&mut self, ctx: &egui::Context, unsaved: &[String]) {
        // (Never by a rehearsing copy of the app: see the rehearsal.)
        if crate::rehearsal::bars("an update") {
            return;
        }
        let Some(release) = self.found.clone() else {
            return;
        };
        if self.means.copy == Copy::Store {
            ctx.open_url(egui::OpenUrl::new_tab(STORE_UPDATES));
            return;
        }
        let Some(file) = self.means.copy.file(&release.version, &release.files).cloned() else {
            ctx.open_url(egui::OpenUrl::new_tab(&release.page));
            return;
        };
        if !unsaved.is_empty() {
            self.installing = Some(Installing::Unsaved(unsaved.to_vec()));
            return;
        }
        let size = file.size;
        type Got = Box<dyn FnOnce(&Means, &Progress) -> Result<PathBuf, Failure> + Send>;
        // What's downloaded already, or on its way, is what's put in
        // place: it's fetched now only where it's neither.
        let (progress, got): (Arc<Progress>, Got) = match self.background.take() {
            Some(Background::Ready { version, at }) if version == release.version && at.is_file() => {
                let progress = Arc::new(Progress::default());
                progress.come.store(size, Ordering::Relaxed);
                (progress, Box::new(move |_: &Means, _: &Progress| Ok(at)))
            }
            Some(Background::Coming {
                version,
                progress,
                coming,
            }) if version == release.version => (
                progress,
                Box::new(move |_: &Means, _: &Progress| coming.recv().unwrap_or(Err(Failure::Unreached))),
            ),
            other => {
                if let Some(Background::Coming { progress, .. }) = &other {
                    progress.stop.store(true, Ordering::Relaxed);
                }
                (
                    Arc::new(Progress::default()),
                    Box::new(move |means: &Means, progress: &Progress| fetched(means, &file, progress)),
                )
            }
        };
        // (Taken to be put in place: not downloaded by itself again, the
        // app closing for the newer one, unless that comes to nothing.)
        self.background = Some(Background::Dropped {
            version: release.version.clone(),
            since: Instant::now(),
        });
        let (done, coming) = channel();
        let (means, shared, ctx) = (self.means.clone(), progress.clone(), ctx.clone());
        std::thread::spawn(move || {
            let placed = got(&means, &shared).and_then(|at| {
                let placed = match shared.stop.load(Ordering::Relaxed) {
                    true => Err(Failure::Stopped),
                    false => install::place(&means.copy, &at),
                };
                // (The installer is run from where it was fetched.)
                if !matches!(placed, Ok(Restart::Setup(_))) {
                    let _ = std::fs::remove_file(&at);
                }
                placed
            });
            if done.send(placed).is_ok() {
                ctx.request_repaint();
            }
        });
        self.installing = Some(Installing::Fetching {
            version: release.version,
            size,
            progress,
            coming,
        });
    }

    /// How the newer version, put in place, is to be started: watched as
    /// it starts by the version before, where that's kept beside it and
    /// there's a folder of the app's own for the marks, to be put back
    /// where the newer one doesn't say it started in time
    /// ([`install::watching`]); as it is otherwise (the installer's copy,
    /// whose installer starts it).
    pub fn watched(&self, restart: Restart) -> Restart {
        let (Some(marks), Some(before), Some(release)) =
            (&self.means.marks, self.means.copy.kept_before(), &self.found)
        else {
            return restart;
        };
        if std::fs::symlink_metadata(&before).is_err() {
            return restart;
        }
        let watch = |at: PathBuf, app: bool| {
            Restart::Watched(Watch {
                at,
                app,
                before,
                marks: marks.0.clone(),
                version: release.version.clone(),
                within: install::WITHIN,
            })
        };
        match restart {
            Restart::Open(at) => watch(at, true),
            Restart::Run(at) => watch(at, false),
            other => other,
        }
    }

    /// Puts the version before back, where the newer one was put in its
    /// place but isn't to be started after all.
    pub fn put_back(&self) {
        if let (Some(at), Some(before)) = (self.means.copy.path(), self.means.copy.kept_before())
            && std::fs::symlink_metadata(&before).is_ok()
        {
            let _ = install::put_back(at, &before);
        }
    }

    /// Says that the newer version, in place, couldn't be started.
    pub fn couldnt_restart(&mut self, why: String) {
        self.couldnt(Failure::NotPlaced(why));
    }

    /// Says that the designs open couldn't be kept for the newer version
    /// to open: the one before is back.
    pub fn couldnt_keep(&mut self, why: String) {
        self.couldnt(Failure::Unkept(why));
    }

    /// Shows how far the newer version is on its way, in the panel
    /// things are told in: its file's megabytes as they come, with a
    /// bar and Cancel, then "Installing…"; the designs to save first;
    /// or why it couldn't be done, with the way to the release's page.
    /// What it answers with, once the newer version is in place, is how
    /// it's to be started: for the app to do, and close.
    fn show_installing(&mut self, ctx: &egui::Context, unsaved: &[String]) -> Option<Restart> {
        let said = words();
        if let Some(Installing::Fetching { coming, .. }) = &self.installing {
            match coming.try_recv() {
                // (In place: started, unless something changed meanwhile.)
                Ok(Ok(restart)) if unsaved.is_empty() => {
                    self.installing = None;
                    return Some(restart);
                }
                Ok(Ok(_)) => {
                    self.put_back();
                    self.installing = Some(Installing::Unsaved(unsaved.to_vec()));
                }
                Ok(Err(Failure::Stopped)) => self.installing = None,
                Ok(Err(why)) => self.couldnt(why),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.couldnt(Failure::Unreached),
            }
        }
        let colors = theme::palette(ctx);
        // What it says, how far along it is (a bar), the button in the
        // accent and the one beside it.
        let (title, under, share, goes, leaves) = match self.installing.as_ref()? {
            Installing::Unsaved(names) => (
                said.save_before_update.to_string(),
                said.unsaved_before_update(&names.join(", ")),
                None,
                said.ok,
                "",
            ),
            Installing::Fetching {
                version,
                size,
                progress,
                ..
            } => {
                let come = progress.come.load(Ordering::Relaxed);
                let under = match come < *size {
                    true => said.downloading(come, *size),
                    false => said.update_installing.to_string(),
                };
                let share = come.min(*size) as f32 / (*size).max(1) as f32;
                (said.updating_to(version), under, Some(share), "", said.cancel)
            }
            Installing::Failed { why, .. } => {
                let under = match why {
                    Failure::Unreached | Failure::Stopped => said.update_unreached.to_string(),
                    Failure::Damaged => said.update_damaged.to_string(),
                    Failure::NotSigned => said.update_not_signed.to_string(),
                    Failure::NotPlaced(why) => said.update_not_placed(why),
                    Failure::Unkept(why) => said.designs_not_kept(why),
                };
                (said.couldnt_update.to_string(), under, None, said.ok, said.release_page)
            }
        };
        let (mut went, mut left) = (false, false);
        let shown = egui::Modal::new(egui::Id::unique("installing-an-update"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(theme::TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(
                    egui::RichText::new(&title)
                        .font(theme::font(14.0, SEMIBOLD))
                        .color(colors.text),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(&under)
                        .font(theme::regular(13.0))
                        .color(colors.text_secondary),
                );
                if let Some(share) = share {
                    // How far along: a track, filled in the accent.
                    ui.add_space(10.0);
                    let (track, _) =
                        ui.allocate_exact_size(egui::vec2(ui.available_width(), 6.0), egui::Sense::hover());
                    ui.painter().rect_filled(track, 3.0, colors.divider);
                    let mut filled = track;
                    filled.set_width(track.width() * share);
                    ui.painter().rect_filled(filled, 3.0, colors.accent);
                }
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !goes.is_empty() {
                        went = widgets::capsule(ui, goes, true, true).clicked();
                    }
                    if !leaves.is_empty() {
                        left = widgets::capsule(ui, leaves, false, true).clicked();
                    }
                });
            });
        let pressed = |key: Key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        went |= !goes.is_empty() && widgets::enter_goes_ahead(ctx);
        let away = pressed(Key::Escape) || shown.should_close();
        match self.installing.as_ref()? {
            // (Given up: what's fetching stops at its next piece.)
            Installing::Fetching { progress, .. } => {
                if left || away {
                    progress.stop.store(true, Ordering::Relaxed);
                    self.installing = None;
                } else {
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
            }
            Installing::Failed { page, .. } => {
                if left {
                    ctx.open_url(egui::OpenUrl::new_tab(page));
                }
                if went || left || away {
                    self.installing = None;
                }
            }
            Installing::Unsaved(_) => {
                if went || away {
                    self.installing = None;
                }
            }
        }
        None
    }

    fn couldnt(&mut self, why: Failure) {
        let page = self.found.as_ref().map(|release| release.page.clone());
        self.installing = Some(Installing::Failed {
            page: page.unwrap_or_else(|| ALL_RELEASES.to_string()),
            why,
        });
    }

    /// Says what a look that was asked for is at, until it's answered:
    /// that it's looking (Cancel gives it up); that this is the newest
    /// version; that there's a newer one, with Update (Relaunch to
    /// Update, where it's been downloaded already), which puts it in
    /// this one's place ([`Updates::install`]), and Not now; or that the
    /// releases couldn't be read. Enter is the button in the accent;
    /// Escape, or a press outside, puts it away. It sees to a press of
    /// a bar's Update too, shows how far a newer version is on its way,
    /// and sees to what's off to the side ([`Updates::tend`]).
    /// `unsaved`: the designs with changes that aren't saved that can't
    /// be kept for the newer version. What it answers with, once the
    /// newer version is in place, is how it's to be started: for the
    /// app to do, and then close.
    pub fn show(&mut self, ctx: &egui::Context, unsaved: &[String]) -> Option<Restart> {
        self.tend(ctx);
        let pressed = ctx.data_mut(|kept| kept.remove_temp::<bool>(pressed_in_a_bar()));
        if pressed == Some(true) && self.installing.is_none() {
            self.install(ctx, unsaved);
        }
        let restart = self.show_installing(ctx, unsaved);
        if !self.asked {
            return restart;
        }
        let colors = theme::palette(ctx);
        let said = words();
        let this = self.than.unwrap_or(VERSION);
        let ready = self.ready().is_some();
        let (title, under, goes, leaves) = match &self.answer {
            None => (said.checking_for_updates.to_string(), None, None, said.cancel),
            Some(Looked::Newest) => (
                said.up_to_date.to_string(),
                Some(said.newest_there_is(this)),
                Some(said.ok),
                "",
            ),
            Some(Looked::Newer(release)) => (
                said.update_available(&release.version),
                Some(said.you_have(this)),
                Some(if ready { said.relaunch_to_update } else { said.update }),
                said.not_now,
            ),
            Some(Looked::Unreached) => (
                said.couldnt_check.to_string(),
                Some(said.releases_unreached.to_string()),
                Some(said.ok),
                "",
            ),
        };
        let (mut went, mut left) = (false, false);
        let shown = egui::Modal::new(egui::Id::unique("check-for-updates"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(theme::TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(
                    egui::RichText::new(&title)
                        .font(theme::font(14.0, SEMIBOLD))
                        .color(colors.text),
                );
                if let Some(under) = &under {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(under)
                            .font(theme::regular(13.0))
                            .color(colors.text_secondary),
                    );
                }
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(goes) = goes {
                        went = widgets::capsule(ui, goes, true, true).clicked();
                    }
                    if !leaves.is_empty() {
                        left = widgets::capsule(ui, leaves, false, true).clicked();
                    }
                });
            });
        let pressed = |key: Key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        went |= goes.is_some() && widgets::enter_goes_ahead(ctx);
        left |= pressed(Key::Escape) || shown.should_close();
        let update = went && matches!(self.answer, Some(Looked::Newer(_)));
        if went || left {
            (self.asked, self.answer) = (false, None);
        }
        if update {
            self.install(ctx, unsaved);
        }
        restart
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_apps_version_is_the_engines_and_three_numbers() {
        assert_eq!(VERSION, broidy_engine::VERSION);
        assert!(numbers(VERSION).is_some());
    }

    #[test]
    fn a_version_is_three_numbers_and_nothing_else() {
        assert_eq!(numbers("1.0.1"), Some([1, 0, 1]));
        assert_eq!(numbers("12.4.30"), Some([12, 4, 30]));
        for not in ["1.0", "1.0.1.2", "1.0.x", "1.1.0-beta", "", "v1.0.1", "1..1", "+1.0.1"] {
            assert_eq!(numbers(not), None, "{not}");
        }
    }

    #[test]
    fn the_newest_release_is_found_where_its_newer() {
        let listed = br#"[
            {"tag_name": "v1.3.0", "draft": true, "prerelease": false},
            {"tag_name": "v1.2.0", "draft": false, "prerelease": true},
            {"tag_name": "v1.0.9", "draft": false, "prerelease": false},
            {"tag_name": "v1.0.10", "draft": false, "prerelease": false},
            {"tag_name": "shapes-9.0.0", "draft": false, "prerelease": false},
            {"tag_name": "v1.1.0-beta", "draft": false, "prerelease": false},
            {"tag_name": "v1.0.0"},
            {"name": "one with no tag"}
        ]"#;
        // (By its numbers, not its letters: 1.0.10 is after 1.0.9. Not one
        // tagged some other way, nor one that isn't out or is only being
        // tried.)
        let found = newest(listed, "1.0.0").unwrap();
        assert_eq!(found.version, "1.0.10");
        assert_eq!(found.page, "https://github.com/monteirohat/broidy/releases/tag/v1.0.10");
        assert_eq!(newest(listed, "1.0.9").unwrap().version, "1.0.10");
        // None newer; and a list that can't be read finds nothing.
        assert_eq!(newest(listed, "1.0.10"), None);
        assert_eq!(newest(listed, "2.0.0"), None);
        assert_eq!(newest(b"[]", "1.0.0"), None);
        assert_eq!(newest(b"{\"message\": \"Not Found\"}", "1.0.0"), None);
        assert_eq!(newest(b"not a list", "1.0.0"), None);
        // (Those releases list no files.)
        assert!(found.files.is_empty());
    }

    #[test]
    fn a_release_comes_with_its_files_and_what_each_is_checked_against() {
        let listed = br#"[{"tag_name": "v1.0.1", "assets": [
            {"name": "Broidy-1.0.1-macos.zip", "size": 29339397,
             "digest": "sha256:b2880534875e1dff418606eadbc4689b2f1bb0813563fbc572c0ba8a822ebc31",
             "browser_download_url": "https://github.com/monteirohat/broidy/releases/download/v1.0.1/Broidy-1.0.1-macos.zip"},
            {"name": "Broidy-1.0.1-windows-x64.zip", "size": 14767770, "digest": null,
             "browser_download_url": "https://github.com/monteirohat/broidy/releases/download/v1.0.1/Broidy-1.0.1-windows-x64.zip"},
            {"name": "one that doesn't say where it is", "size": 12},
            {"size": 12, "browser_download_url": "https://example.com/one-with-no-name"}
        ]}]"#;
        let files = newest(listed, "1.0.0").unwrap().files;
        assert_eq!(files.len(), 2);
        assert_eq!(
            (files[0].name.as_str(), files[0].size),
            ("Broidy-1.0.1-macos.zip", 29_339_397)
        );
        assert!(files[0].url.starts_with(install::DOWNLOADS));
        assert_eq!(
            files[0].sha256.as_deref(),
            Some("b2880534875e1dff418606eadbc4689b2f1bb0813563fbc572c0ba8a822ebc31")
        );
        // One the list gives no check sum of.
        assert_eq!((files[1].size, files[1].sha256.as_deref()), (14_767_770, None));
    }

    #[test]
    fn a_releases_notes_are_found_by_its_version_and_read_a_line_at_a_time() {
        let listed = br#"[
            {"tag_name": "v1.0.1", "body": "Small things.\n"},
            {"tag_name": "v1.0.0", "body": "The **first** one, built on\nthe [engine](https://example.com/e).\n\n## In it\n\n- `broidy`, the app:\n  - draws\n  - sews\n* and [more\n\nSee [CREDITS.md](https://example.com/c)."},
            {"tag_name": "v0.9.0", "body": "  "},
            {"tag_name": "v0.8.0"}
        ]"#;
        assert_eq!(notes(listed, "1.0.1").as_deref(), Some("Small things."));
        // None of a release that says nothing, nor of one there isn't.
        assert_eq!(notes(listed, "0.9.0"), None);
        assert_eq!(notes(listed, "0.8.0"), None);
        assert_eq!(notes(listed, "2.0.0"), None);
        assert_eq!(notes(b"not a list", "1.0.0"), None);
        let said = |words: &str| words.to_string();
        assert_eq!(
            read_notes(&notes(listed, "1.0.0").unwrap()),
            [
                Noted::Words(said("The first one, built on the engine.")),
                Noted::Heading(said("In it")),
                Noted::Point(0, said("broidy, the app:")),
                Noted::Point(1, said("draws")),
                Noted::Point(1, said("sews")),
                Noted::Point(0, said("and [more")),
                Noted::Words(said("See CREDITS.md.")),
            ]
        );
    }

    /// A release's file as these tests fetch it: from where its address
    /// says on this computer (never the network), a mark left beside it
    /// each time, to count them by.
    fn fetched_here(file: &Asset, into: &std::path::Path, progress: &Progress) -> Result<String, Failure> {
        use std::io::Write as _;
        let from = std::path::PathBuf::from(file.url.strip_prefix("file://").ok_or(Failure::Unreached)?);
        let counted = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(from.with_extension("fetched"));
        counted.and_then(|mut counted| counted.write_all(b"x")).unwrap();
        let mut read = std::fs::File::open(&from).map_err(|_| Failure::Unreached)?;
        install::pour(&mut read, into, progress)
    }

    /// GitHub's list of the releases as these tests hand it over: one
    /// release, 9.9.9, whose file for Windows is the one at `zipped` on
    /// this computer. (Its folders parted by slashes, Windows's too:
    /// its own backslashes can't be written into the list as they are,
    /// and a list with them in is no list.)
    fn listing(zipped: &str, size: u64, sum: &str) -> String {
        let zipped = zipped.replace('\\', "/");
        format!(
            r#"[{{"tag_name": "v9.9.9", "assets": [{{"name": "Broidy-9.9.9-windows-x64.zip", "size": {size},
            "digest": "sha256:{sum}", "browser_download_url": "file://{zipped}"}}]}}]"#
        )
    }

    #[test]
    fn a_trials_release_is_found_where_folders_are_parted_by_backslashes() {
        // (As Windows gives the folder for what's kept a while, which is
        // where a trial's release is.)
        let zipped =
            r"C:\Users\someone\AppData\Local\Temp\broidy-update-quietly-1\release\Broidy-9.9.9-windows-x64.zip";
        let listed = listing(zipped, 1, "00");
        assert!(is_list(listed.as_bytes()), "not a list that can be read: {listed}");
        let found = newest(listed.as_bytes(), "1.0.0").expect("no newer version found in it");
        assert_eq!(found.version, "9.9.9");
        // And its file is fetched from there.
        let from = found.files[0].url.strip_prefix("file://").unwrap();
        assert_eq!(
            from,
            "C:/Users/someone/AppData/Local/Temp/broidy-update-quietly-1/release/Broidy-9.9.9-windows-x64.zip"
        );
    }

    /// A trial of the newer version downloaded off to the side: a copy
    /// of the app as the Windows zip leaves it, in a folder of its own,
    /// and a release with a newer one in its zip.
    struct Trial {
        folder: std::path::PathBuf,
        program: std::path::PathBuf,
        zipped: std::path::PathBuf,
        sum: String,
    }

    impl Trial {
        fn new(name: &str, holds: &[u8]) -> Trial {
            use broidy_engine::io::zip::{Filed, zip};
            let folder = std::env::temp_dir().join(format!("broidy-update-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(folder.join("release")).unwrap();
            std::fs::create_dir_all(folder.join("Broidy")).unwrap();
            let program = folder.join("Broidy/Broidy.exe");
            std::fs::write(&program, "the one before").unwrap();
            let zipped = folder.join("release/Broidy-9.9.9-windows-x64.zip");
            let filed = Filed {
                name: "Broidy-9.9.9-windows-x64/Broidy.exe".to_string(),
                bytes: holds.to_vec(),
            };
            std::fs::write(&zipped, zip(&[filed])).unwrap();
            let sum = install::pour(
                &mut std::fs::File::open(&zipped).unwrap(),
                &folder.join("summed"),
                &Progress::default(),
            )
            .unwrap();
            Trial {
                folder,
                program,
                zipped,
                sum,
            }
        }

        /// The releases, as GitHub would list them, the file's sum the one given.
        fn listed(&self, sum: &str) -> Source {
            let size = std::fs::metadata(&self.zipped).unwrap().len();
            Source::Handed(listing(&self.zipped.to_string_lossy(), size, sum).into_bytes())
        }

        /// What it's done with: this copy, fetched from the folder, into
        /// a room of the trial's own, the marks in its own folder too.
        fn means(&self, copy: Copy) -> Means {
            Means {
                copy,
                fetch: fetched_here,
                restart: |_| Ok(()),
                room: self.folder.join("room"),
                marks: Some(install::Marks(self.folder.join("update"))),
                again_after: Duration::from_secs(3600),
            }
        }

        fn updates(&self, copy: Copy) -> Updates {
            Updates {
                means: self.means(copy),
                downloads: true,
                ..Updates::default()
            }
        }

        /// How many times the release's file was fetched.
        fn fetches(&self) -> usize {
            std::fs::read(self.zipped.with_extension("fetched")).map_or(0, |marks| marks.len())
        }

        /// What's in the room it's downloaded into.
        fn in_room(&self) -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(self.folder.join("room"))
                .map(|listed| {
                    (listed.filter_map(|inside| Some(inside.ok()?.file_name().to_string_lossy().into_owned())))
                        .collect()
                })
                .unwrap_or_default();
            names.sort();
            names
        }
    }

    impl Drop for Trial {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    /// Looks for the newer version past 1.0.0 in a list handed over, and
    /// waits until it's found.
    fn found(updates: &mut Updates, ctx: &egui::Context, listed: Source) {
        updates.look_past(ctx, listed, "1.0.0");
        for _ in 0..500 {
            if updates.looking.is_none() {
                updates.found();
                return;
            }
            updates.found();
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("never found");
    }

    /// Sees to it, as each drawing of the window does, until what's
    /// downloading off to the side has come to something.
    fn tended(updates: &mut Updates, ctx: &egui::Context) {
        for _ in 0..1000 {
            updates.tend(ctx);
            if !updates.downloading() {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("it never came");
    }

    #[test]
    fn a_newer_version_found_is_downloaded_and_checked_off_to_the_side() {
        let trial = Trial::new("quietly", b"the newer one");
        let ctx = egui::Context::default();
        let mut updates = trial.updates(Copy::WindowsFile(trial.program.clone()));
        found(&mut updates, &ctx, trial.listed(&trial.sum));
        // Until it's come, the bar offers Update, which downloads it as
        // it always did.
        assert!(!updates.found().unwrap().ready);
        assert_eq!(updates.ready(), None);
        updates.tend(&ctx);
        assert!(updates.downloading() || updates.ready().is_some());
        tended(&mut updates, &ctx);
        // Once it's come and checked out, it's ready, where it was
        // downloaded, and the bar offers Relaunch to Update; nothing's
        // been put in this copy's place, and it was fetched once.
        let ready = trial.folder.join("room/Broidy-9.9.9-windows-x64.zip");
        assert_eq!(updates.ready(), Some(ready.as_path()));
        assert!(updates.found().unwrap().ready);
        assert_eq!(std::fs::read(&ready).unwrap(), std::fs::read(&trial.zipped).unwrap());
        assert_eq!(trial.in_room(), ["Broidy-9.9.9-windows-x64.zip"]);
        assert_eq!(std::fs::read_to_string(&trial.program).unwrap(), "the one before");
        for _ in 0..5 {
            updates.tend(&ctx);
        }
        assert_eq!(trial.fetches(), 1);
        // Found again, it's ready still, not downloaded again.
        found(&mut updates, &ctx, trial.listed(&trial.sum));
        tended(&mut updates, &ctx);
        assert_eq!((updates.ready(), trial.fetches()), (Some(ready.as_path()), 1));

        // One downloaded before, by an earlier run, is taken as it is
        // where it still checks out, without downloading it again.
        let mut again = trial.updates(Copy::WindowsFile(trial.program.clone()));
        found(&mut again, &ctx, trial.listed(&trial.sum));
        tended(&mut again, &ctx);
        assert_eq!((again.ready(), trial.fetches()), (Some(ready.as_path()), 1));
    }

    #[test]
    fn a_download_that_doesnt_check_out_is_dropped_and_tried_again_later() {
        let trial = Trial::new("dropped", b"the newer one");
        let ctx = egui::Context::default();
        let mut updates = trial.updates(Copy::WindowsFile(trial.program.clone()));
        // Another check sum than the file has: it's taken away, nothing
        // ready, nothing put anywhere, and the bar's Update as it was.
        found(&mut updates, &ctx, trial.listed(&"00".repeat(32)));
        updates.tend(&ctx);
        tended(&mut updates, &ctx);
        assert_eq!(trial.fetches(), 1);
        assert_eq!(updates.ready(), None);
        assert!(!updates.found().unwrap().ready);
        assert!(trial.in_room().is_empty(), "{:?}", trial.in_room());
        assert_eq!(std::fs::read_to_string(&trial.program).unwrap(), "the one before");
        // Not tried again at once...
        for _ in 0..5 {
            updates.tend(&ctx);
        }
        assert_eq!(trial.fetches(), 1);
        // ...but once the while it waits is up (and then not again until
        // it's up once more).
        updates.means.again_after = Duration::ZERO;
        updates.tend(&ctx);
        assert!(updates.downloading());
        updates.means.again_after = Duration::from_secs(3600);
        tended(&mut updates, &ctx);
        assert_eq!(trial.fetches(), 2);
        assert_eq!(updates.ready(), None);
        // And as soon as it's found again: this time it checks out.
        found(&mut updates, &ctx, trial.listed(&trial.sum));
        updates.tend(&ctx);
        tended(&mut updates, &ctx);
        assert_eq!(trial.fetches(), 3);
        assert!(updates.ready().is_some() && updates.found().unwrap().ready);

        // The size and the sum right, but no program in the zip: what's
        // in it is looked into, and it's dropped as well.
        let empty = Trial::new("dropped-empty", b"");
        let zipped = broidy_engine::io::zip::zip(&[]);
        std::fs::write(&empty.zipped, &zipped).unwrap();
        let sum = install::pour(&mut &zipped[..], &empty.folder.join("summed"), &Progress::default()).unwrap();
        let mut updates = empty.updates(Copy::WindowsFile(empty.program.clone()));
        found(&mut updates, &ctx, empty.listed(&sum));
        updates.tend(&ctx);
        tended(&mut updates, &ctx);
        assert_eq!((empty.fetches(), updates.ready()), (1, None));
        assert!(empty.in_room().is_empty(), "{:?}", empty.in_room());
    }

    #[test]
    fn a_download_cut_short_is_begun_again_and_other_versions_files_are_taken_away() {
        let trial = Trial::new("cut-short", b"the newer one");
        let room = trial.folder.join("room");
        std::fs::create_dir_all(&room).unwrap();
        std::fs::write(room.join("Broidy-9.9.8-windows-x64.zip"), "an older one").unwrap();
        std::fs::write(room.join("Broidy-9.9.9-windows-x64.zip.part"), "half of").unwrap();
        let ctx = egui::Context::default();
        let mut updates = trial.updates(Copy::WindowsFile(trial.program.clone()));
        found(&mut updates, &ctx, trial.listed(&trial.sum));
        updates.tend(&ctx);
        tended(&mut updates, &ctx);
        assert_eq!(trial.fetches(), 1);
        assert_eq!(trial.in_room(), ["Broidy-9.9.9-windows-x64.zip"]);
        let ready = room.join("Broidy-9.9.9-windows-x64.zip");
        assert_eq!(std::fs::read(&ready).unwrap(), std::fs::read(&trial.zipped).unwrap());
        // And where nothing's newer, whatever's in the room is old.
        found(
            &mut updates,
            &ctx,
            Source::Handed(br#"[{"tag_name": "v1.0.0"}]"#.to_vec()),
        );
        assert!(updates.found().is_none());
        assert!(trial.in_room().is_empty(), "{:?}", trial.in_room());
    }

    #[test]
    fn nothing_is_downloaded_by_itself_for_a_copy_that_doesnt_update_itself_or_where_its_not_to_be() {
        let trial = Trial::new("not-downloaded", b"the newer one");
        let ctx = egui::Context::default();
        let tried = |mut updates: Updates| {
            found(&mut updates, &ctx, trial.listed(&trial.sum));
            for _ in 0..5 {
                updates.tend(&ctx);
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(!updates.downloading());
            assert_eq!(updates.ready(), None);
            assert!(!updates.found().unwrap().ready);
        };
        // The store's copy, which the store updates; and one that's shown
        // the release's page, nothing being put over it.
        tried(trial.updates(Copy::Store));
        tried(trial.updates(Copy::Elsewhere));
        // Switched off in Settings: only once Update is pressed.
        tried(Updates {
            downloads: false,
            ..trial.updates(Copy::WindowsFile(trial.program.clone()))
        });
        // A version that was put in place before and didn't start.
        std::fs::create_dir_all(trial.folder.join("update")).unwrap();
        std::fs::write(trial.folder.join("update/failed"), "9.9.9").unwrap();
        tried(trial.updates(Copy::WindowsFile(trial.program.clone())));
        assert_eq!(trial.fetches(), 0);
        assert!(trial.in_room().is_empty());
    }

    #[test]
    fn switched_off_while_its_downloading_its_given_up() {
        let trial = Trial::new("switched-off", &b"the newer one ".repeat(1_000_000));
        let ctx = egui::Context::default();
        let mut updates = trial.updates(Copy::WindowsFile(trial.program.clone()));
        updates.means.fetch = |_, _, progress| {
            while !progress.stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(Failure::Stopped)
        };
        found(&mut updates, &ctx, trial.listed(&trial.sum));
        updates.tend(&ctx);
        assert!(updates.downloading());
        updates.downloads = false;
        updates.tend(&ctx);
        assert!(!updates.downloading());
        assert_eq!(updates.ready(), None);
    }
}
