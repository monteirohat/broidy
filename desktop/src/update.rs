//! The app's version, and whether there's a newer one to get.

use crate::theme::{self, SEMIBOLD};
use crate::widgets;
use crate::words::words;
use eframe::egui::{self, Align, Key, Layout, Modifiers};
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

/// A version of the app newer than this one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// "1.0.1".
    pub version: String,
    /// Its page, to read about it and download it from.
    pub page: String,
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
            Some((numbers(version)?, version))
        })
        .filter(|(numbers, _)| *numbers > this)
        .max_by_key(|(numbers, _)| *numbers)
        .map(|(_, version)| Release {
            version: version.to_string(),
            page: format!("{PAGE}{TAG}{version}"),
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

/// The way to a newer version, in a bar: a capsule that says Update,
/// with which version it is to hover for. Pressed, it asks for the
/// version's page to be shown, where it's read about and downloaded.
pub fn button(ui: &mut egui::Ui, release: &Release) {
    let said = crate::words::words();
    let hint = said.update_available(&release.version);
    if crate::widgets::capsule(ui, said.update, true, true)
        .on_hover_text(hint)
        .clicked()
    {
        ui.ctx().open_url(egui::OpenUrl::new_tab(&release.page));
    }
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

    /// Says what a look that was asked for is at, until it's answered:
    /// that it's looking (Cancel gives it up); that this is the newest
    /// version; that there's a newer one, with Update, which shows its
    /// page, and Not now; or that the releases couldn't be read. Enter
    /// is the button in the accent; Escape, or a press outside, puts it
    /// away.
    pub fn show(&mut self, ctx: &egui::Context) {
        self.take_in();
        if !self.asked {
            return;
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
        if went && let Some(Looked::Newer(release)) = &self.answer {
            ctx.open_url(egui::OpenUrl::new_tab(&release.page));
        }
        if went || left {
            (self.asked, self.answer) = (false, None);
        }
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
