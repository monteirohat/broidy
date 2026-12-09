//! What the app remembers from one run to the next: the files opened
//! lately, the folder the gallery was left in, and the unit sizes are
//! shown in.

use crate::unit::Unit;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// How many files Open Recent lists.
pub const MOST_RECENT: usize = 10;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// The files opened or saved lately, the latest first.
    #[serde(default)]
    pub recent: Vec<PathBuf>,
    /// The folder the gallery last showed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gallery_folder: Option<PathBuf>,
    /// The unit sizes are shown in.
    #[serde(default)]
    pub unit: Unit,
    /// The file these are kept in. None: they're kept nowhere.
    #[serde(skip)]
    kept_in: Option<PathBuf>,
}

/// The folder the app keeps its own files in, as each system has it.
fn own_folder() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
    if cfg!(target_os = "macos") {
        Some(var("HOME")?.join("Library/Application Support/Broidy"))
    } else if cfg!(target_os = "windows") {
        Some(var("APPDATA")?.join("Broidy"))
    } else {
        Some(
            var("XDG_CONFIG_HOME")
                .or_else(|| Some(var("HOME")?.join(".config")))?
                .join("broidy"),
        )
    }
}

impl Settings {
    /// What was remembered, or nothing where nothing was.
    pub fn load() -> Settings {
        match own_folder() {
            Some(folder) => Settings::kept_in(folder.join("settings.json")),
            None => Settings::default(),
        }
    }

    /// The settings kept in a file, to be saved back to it.
    pub fn kept_in(file: PathBuf) -> Settings {
        let mut settings: Settings = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        settings.kept_in = Some(file);
        settings
    }

    /// Writes them down. Not being able to isn't worth stopping for.
    fn save(&self) {
        let Some(file) = &self.kept_in else {
            return;
        };
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(file, text);
        }
    }

    /// A file was opened or saved: it's the latest.
    pub fn opened(&mut self, file: &Path) {
        self.recent.retain(|other| other != file);
        self.recent.insert(0, file.to_path_buf());
        self.recent.truncate(MOST_RECENT);
        self.save();
    }

    /// A file that's no longer there to open.
    pub fn forget(&mut self, file: &Path) {
        self.recent.retain(|other| other != file);
        self.save();
    }

    /// Sizes are to be shown in this unit from now on.
    pub fn shows_in(&mut self, unit: Unit) {
        if self.unit != unit {
            self.unit = unit;
            self.save();
        }
    }

    pub fn gallery_shows(&mut self, folder: &Path) {
        if self.gallery_folder.as_deref() != Some(folder) {
            self.gallery_folder = Some(folder.to_path_buf());
            self.save();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latest_file_comes_first_and_each_is_listed_once() {
        let mut settings = Settings::default();
        settings.opened(Path::new("/a.svg"));
        settings.opened(Path::new("/b.pes"));
        settings.opened(Path::new("/a.svg"));
        assert_eq!(settings.recent, [PathBuf::from("/a.svg"), PathBuf::from("/b.pes")]);
        for i in 0..20 {
            settings.opened(&PathBuf::from(format!("/{i}.dst")));
        }
        assert_eq!(settings.recent.len(), MOST_RECENT);
        assert_eq!(settings.recent[0], PathBuf::from("/19.dst"));
        settings.forget(Path::new("/19.dst"));
        assert_eq!(settings.recent[0], PathBuf::from("/18.dst"));
    }

    #[test]
    fn what_was_remembered_is_there_the_next_time() {
        let folder = std::env::temp_dir().join(format!("broidy-desktop-settings-{}", std::process::id()));
        let file = folder.join("deep").join("settings.json");
        let mut settings = Settings::kept_in(file.clone());
        assert!(settings.recent.is_empty());
        settings.opened(Path::new("/designs/rose.svg"));
        settings.gallery_shows(Path::new("/designs"));

        let again = Settings::kept_in(file.clone());
        assert_eq!(again.recent, [PathBuf::from("/designs/rose.svg")]);
        assert_eq!(again.gallery_folder, Some(PathBuf::from("/designs")));
        // A file that isn't settings is as good as none.
        std::fs::write(&file, "not json").unwrap();
        assert!(Settings::kept_in(file).recent.is_empty());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
