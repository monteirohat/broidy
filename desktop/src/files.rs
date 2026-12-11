//! Writing a file so that it's there whole or as it was.

use std::io::Write as _;
use std::path::{Path, PathBuf};

/// Writes a file whole or not at all: beside where it goes, onto the
/// disk, then moved over what was there. Written straight onto a file,
/// what's there is emptied first, and a crash or the power going just
/// then leaves it empty or cut short: a design lost, or the settings
/// (one's own threads, shapes and machines) read as none the next time
/// and written over for good.
///
/// Where nothing can be written beside it (a folder that only lets the
/// file itself be changed), it's written straight onto it, as before.
pub fn write_whole(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut beside = file.as_os_str().to_owned();
    beside.push(format!(".{}.part", std::process::id()));
    let beside = PathBuf::from(beside);
    let Ok(mut part) = std::fs::File::create(&beside) else {
        return std::fs::write(file, bytes);
    };
    let written = (part.write_all(bytes)).and_then(|()| part.sync_all()).and_then(|()| {
        drop(part);
        std::fs::rename(&beside, file)
    });
    if written.is_err() {
        let _ = std::fs::remove_file(&beside);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("broidy-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_file_is_written_beside_itself_and_moved_over_what_was_there() {
        let folder = folder("whole");
        let file = folder.join("kept.json");
        write_whole(&file, b"one").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"one");
        write_whole(&file, b"two, and longer").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"two, and longer");
        // Nothing of the writing is left beside it.
        let left: Vec<_> = std::fs::read_dir(&folder)
            .unwrap()
            .flatten()
            .map(|f| f.file_name())
            .collect();
        assert_eq!(left, ["kept.json"]);
        // Where it can't go (a folder is in its place), that's said,
        // what's there is left as it was, and nothing is left beside it.
        let taken = folder.join("taken");
        std::fs::create_dir_all(taken.join("inside")).unwrap();
        assert!(write_whole(&taken, b"three").is_err());
        assert!(taken.join("inside").is_dir());
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// (A file moved into place is another file on the disk: one
    /// written onto is the same one, emptied first.)
    #[cfg(unix)]
    #[test]
    fn a_design_saved_again_and_the_settings_are_each_a_file_moved_into_place() {
        use std::os::unix::fs::MetadataExt as _;
        let folder = folder("moved");
        let which = |file: &Path| std::fs::metadata(file).unwrap().ino();
        let file = folder.join("Rose.svg");
        let mut document = Document::new("Rose");
        document.save(&file).unwrap();
        let first = which(&file);
        document.save(&file).unwrap();
        assert_ne!(which(&file), first);
        assert!(Document::open(&file).is_ok());

        let kept = folder.join("settings.json");
        let mut settings = crate::settings::Settings::kept_in(kept.clone());
        settings.opened(&file);
        let first = which(&kept);
        settings.opened(&folder.join("Violet.svg"));
        assert_ne!(which(&kept), first);
        assert_eq!(crate::settings::Settings::kept_in(kept).recent_listed().len(), 2);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
