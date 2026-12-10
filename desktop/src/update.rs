//! The app's version, and whether there's a newer one to get.

use eframe::egui;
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
    fn list(&self) -> Option<Vec<u8>> {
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

/// Whether there's a newer version: looked for off to the side, once,
/// so the window never waits; and what was found.
#[derive(Default)]
pub struct Updates {
    found: Option<Release>,
    looking: Option<Receiver<Option<Release>>>,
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
            let found = source.list().and_then(|json| newest(&json, version));
            if find.send(found).is_ok() {
                ctx.request_repaint();
            }
        });
        self.looking = Some(looking);
    }

    /// The newer version there is, once it's been found.
    pub fn found(&mut self) -> Option<&Release> {
        if let Some(looking) = &self.looking
            && let Ok(found) = looking.try_recv()
        {
            (self.found, self.looking) = (found, None);
        }
        self.found.as_ref()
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
}
