//! The app's version, whether there's a newer one, and the newer one
//! put in this one's place.

use crate::install::{self, Asset, Copy, Failure, Fetch, Progress, Restart, Restarts};
use crate::theme::{self, SEMIBOLD};
use crate::widgets;
use crate::words::words;
use eframe::egui::{self, Align, Key, Layout, Modifiers};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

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
/// with which version it is to hover for. Pressed, the newer version
/// is put in this one's place (see [`Updates::show`], which sees to
/// the press).
pub fn button(ui: &mut egui::Ui, release: &Release) {
    let said = crate::words::words();
    let hint = said.update_available(&release.version);
    if crate::widgets::capsule(ui, said.update, true, true)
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
}

impl Default for Means {
    fn default() -> Means {
        Means {
            copy: Copy::of_this(),
            fetch: install::fetch,
            restart: install::restart,
        }
    }
}

/// A newer version on its way to this one's place.
enum Installing {
    /// Designs have changes that aren't saved: they're named, and
    /// nothing's fetched.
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
/// what it comes to is said, whatever it is.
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
}

impl Updates {
    /// Looks for a version newer than this one. Nothing is said where
    /// there's none, or the releases can't be reached.
    pub fn look(&mut self, ctx: &egui::Context, source: Source) {
        self.look_past(ctx, source, VERSION);
    }

    /// Looks for a version newer than `version`.
    pub fn look_past(&mut self, ctx: &egui::Context, source: Source, version: &'static str) {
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
                    Looked::Newer(release) => self.found = Some(release.clone()),
                    Looked::Newest => self.found = None,
                    Looked::Unreached => {}
                }
                self.looking = None;
                if self.asked {
                    self.answer = Some(looked);
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            // (What was looking went away without a word.)
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.looking = None;
                if self.asked {
                    self.answer = Some(Looked::Unreached);
                }
            }
        }
    }

    /// The newer version there is, once it's been found.
    pub fn found(&mut self) -> Option<&Release> {
        self.take_in();
        self.found.as_ref()
    }

    /// Whether a newer version is on its way to this one's place, or
    /// something's being said of that.
    pub fn installing(&self) -> bool {
        self.installing.is_some()
    }

    /// Puts the newer version there is in this one's place, the way
    /// this copy came to be where it is (see [`Copy`]): its file is
    /// fetched from the release, checked and installed off to the side,
    /// with how far it is shown, and the app is then started again as
    /// the newer one ([`Updates::show`] says when). `unsaved`: the
    /// designs with changes that aren't saved, which are named instead,
    /// and nothing done, where there are any. A copy the Microsoft Store
    /// put there is shown the store's updates; and one that nothing can
    /// be put over, or a release without the file for it, the release's
    /// page, to get it from by hand.
    pub fn install(&mut self, ctx: &egui::Context, unsaved: &[String]) {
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
        let progress = Arc::new(Progress::default());
        let (done, coming) = channel();
        let (means, shared, ctx) = (self.means.clone(), progress.clone(), ctx.clone());
        let size = file.size;
        std::thread::spawn(move || {
            let room = std::env::temp_dir().join("broidy-update");
            let fetched = room.join(&file.name);
            let placed = (std::fs::create_dir_all(&room))
                .map_err(|why| Failure::NotPlaced(why.to_string()))
                .and_then(|()| (means.fetch)(&file, &fetched, &shared))
                .and_then(|sum| install::check(&file, &fetched, &sum))
                .and_then(|()| match shared.stop.load(Ordering::Relaxed) {
                    true => Err(Failure::Stopped),
                    false => install::place(&means.copy, &fetched),
                });
            // (The installer is run from where it was fetched.)
            if !matches!(placed, Ok(Restart::Setup(_))) {
                let _ = std::fs::remove_file(&fetched);
            }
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

    /// Says that the newer version, in place, couldn't be started.
    pub fn couldnt_restart(&mut self, why: String) {
        let page = self.found.as_ref().map(|release| release.page.clone());
        self.installing = Some(Installing::Failed {
            page: page.unwrap_or_else(|| ALL_RELEASES.to_string()),
            why: Failure::NotPlaced(why),
        });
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
                Ok(Ok(_)) => self.installing = Some(Installing::Unsaved(unsaved.to_vec())),
                Ok(Err(Failure::Stopped)) => self.installing = None,
                Ok(Err(why)) => self.couldnt(why),
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.couldnt(Failure::Unreached),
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
        went |= !goes.is_empty() && pressed(Key::Enter);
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
    /// version; that there's a newer one, with Update, which puts it in
    /// this one's place ([`Updates::install`]), and Not now; or that the
    /// releases couldn't be read. Enter is the button in the accent;
    /// Escape, or a press outside, puts it away. It sees to a press of
    /// a bar's Update too, and shows how far a newer version is on its
    /// way. `unsaved`: the designs with changes that aren't saved. What
    /// it answers with, once the newer version is in place, is how it's
    /// to be started: for the app to do, and then close.
    pub fn show(&mut self, ctx: &egui::Context, unsaved: &[String]) -> Option<Restart> {
        self.take_in();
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
                Some(said.update),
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
        went |= goes.is_some() && pressed(Key::Enter);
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
}
