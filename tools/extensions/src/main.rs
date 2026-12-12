//! Keeps Broidy's catalog of extensions, the `extensions` folder:
//! writes its index from the extensions' folders (what each says of
//! itself in its `extension.json`, and its files), and says what's
//! wrong with the catalog, if anything is.
//!
//! ```text
//! cargo run -p extensions -- extensions
//! cargo run -p extensions -- extensions --check
//! ```
//!
//! The first brings `extensions/index.json` up to date with the folders
//! beside it; the second only says whether it is (and fails if not), as
//! the tests do.

use broidy_engine::extensions::{Catalog, CatalogExtension, MANIFEST, MOST_BYTES, Manifest, VERSION};
use std::path::Path;
use std::process::ExitCode;

/// What's in a folder beside an extension's own files, and isn't one:
/// what a Mac leaves in a folder it has shown, and what Python leaves
/// where it has run.
const PASSED_OVER: [&str; 2] = [".DS_Store", "__pycache__"];

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let check = arguments.iter().any(|a| a == "--check");
    let Some(folder) = arguments.iter().find(|a| !a.starts_with("--")) else {
        eprintln!("usage: extensions <the extensions folder, with index.json in it> [--check]");
        return ExitCode::FAILURE;
    };
    match keep(Path::new(folder), check) {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// The files in a folder and in the folders within it, each by where it
/// is from `folder` (`lib/shapes.py`) and how large it is, in order.
fn files_in(folder: &Path, within: &str, files: &mut Vec<(String, u64)>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(folder)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if PASSED_OVER.contains(&name.as_str()) {
            continue;
        }
        let named = match within {
            "" => name,
            within => format!("{within}/{name}"),
        };
        if entry.file_type()?.is_dir() {
            files_in(&entry.path(), &named, files)?;
        } else {
            files.push((named, entry.metadata()?.len()));
        }
    }
    Ok(())
}

/// The catalog as the folders in `folder` have it, an extension for
/// each folder, by name; and what's wrong with it, each in a line.
fn written(folder: &Path) -> Result<(Catalog, Vec<String>), String> {
    let said = |e: std::io::Error| format!("{}: {e}", folder.display());
    let mut folders: Vec<_> = (std::fs::read_dir(folder).map_err(said)?)
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with(['.', '_']))
        .collect();
    folders.sort();
    let mut catalog = Catalog {
        version: VERSION,
        extensions: Vec::new(),
    };
    let mut problems = Vec::new();
    for id in folders {
        let own = folder.join(&id);
        let manifest = match std::fs::read_to_string(own.join(MANIFEST)) {
            Ok(text) => Manifest::read(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(format!("there's no {MANIFEST} in it")),
            Err(e) => Err(e.to_string()),
        };
        let manifest = match manifest {
            Ok(manifest) => manifest,
            Err(why) => {
                problems.push(format!("extension {id:?}: {why}"));
                continue;
            }
        };
        let mut files = Vec::new();
        if let Err(e) = files_in(&own, "", &mut files) {
            problems.push(format!("extension {id:?}: {e}"));
            continue;
        }
        let bytes: u64 = files.iter().map(|(_, bytes)| bytes).sum();
        if bytes > MOST_BYTES {
            problems.push(format!(
                "extension {id:?}: its files come to {bytes} bytes, over the {MOST_BYTES} one of the catalog may be"
            ));
        }
        let files = files.into_iter().map(|(file, _)| file).collect();
        catalog.extensions.push(CatalogExtension::of(&id, &manifest, files));
    }
    (catalog.extensions).sort_by_key(|extension| (extension.name.to_lowercase(), extension.id.clone()));
    problems.extend(catalog.problems());
    Ok((catalog, problems))
}

/// Brings the index in `folder` up to date (or, `check`, says whether
/// it is): what was done, or what's wrong.
fn keep(folder: &Path, check: bool) -> Result<String, String> {
    let (catalog, problems) = written(folder)?;
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let index = folder.join("index.json");
    let was = std::fs::read_to_string(&index).unwrap_or_default();
    let now = catalog.to_json();
    let extensions = catalog.extensions.len();
    if was == now {
        return Ok(format!("{extensions} extensions, all up to date"));
    }
    if check {
        return Err(format!(
            "{} isn't up to date with its extensions: cargo run -p extensions -- {}",
            index.display(),
            folder.display()
        ));
    }
    std::fs::write(&index, now).map_err(|e| format!("{}: {e}", index.display()))?;
    Ok(format!("{extensions} extensions: {} written", index.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The catalog in the repository is ready to publish: every folder
    /// an extension that says what it is, and the index up to date with
    /// the folders.
    #[test]
    fn the_catalog_is_up_to_date_and_ready() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../extensions");
        if let Err(why) = keep(&folder, true) {
            panic!("{why}");
        }
        let (catalog, _) = written(&folder).unwrap();
        assert!(!catalog.extensions.is_empty());
    }

    #[test]
    fn the_index_is_written_from_the_folders_and_whats_wrong_is_said() {
        let folder = std::env::temp_dir().join(format!("broidy-catalog-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let put = |file: &str, text: &str| {
            let file = folder.join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        };
        let says = |name: &str| {
            format!(
                r#"{{"name": "{name}", "description": "Counts.", "version": "1.0", "author": "Someone", "run": ["sh", "run.sh"]}}"#
            )
        };
        put("zebra/extension.json", &says("Alpha"));
        put("zebra/run.sh", "echo one");
        put("zebra/lib/more.sh", "echo two");
        put("zebra/.DS_Store", "a Mac's");
        put("apple/extension.json", &says("beta"));
        put("_drafts/extension.json", "not ready");
        put("README.md", "not an extension");

        // By name, each with its files; and what was there is left
        // where the index was only to be checked.
        assert!(keep(&folder, true).unwrap_err().contains("isn't up to date"));
        assert!(keep(&folder, false).unwrap().starts_with("2 extensions: "));
        assert_eq!(keep(&folder, true).unwrap(), "2 extensions, all up to date");
        let index = std::fs::read(folder.join("index.json")).unwrap();
        let catalog = Catalog::read(&index).unwrap();
        let names: Vec<&str> = catalog.extensions.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Alpha", "beta"]);
        assert_eq!(catalog.extensions[0].id, "zebra");
        assert_eq!(catalog.extensions[0].files, ["extension.json", "lib/more.sh", "run.sh"]);
        assert!(!catalog.extensions[0].changes);

        // A folder that isn't an extension, one that doesn't say whose
        // it is, a file it can't have, and one too large.
        put("empty/notes.txt", "nothing yet");
        put("apple/extension.json", &says("beta").replace("Someone", " "));
        put("zebra/my notes.txt", "a space in its name");
        put("zebra/large.bin", &"x".repeat(MOST_BYTES as usize + 1));
        let wrong = keep(&folder, false).unwrap_err();
        for said in [
            "extension \"empty\": there's no extension.json in it",
            "extension \"apple\": its extension.json has no \"author\"",
            "extension \"zebra\": its file \"my notes.txt\"",
            "extension \"zebra\": its files come to",
        ] {
            assert!(wrong.contains(said), "{said}: {wrong}");
        }
        assert_eq!(wrong.lines().count(), 4, "{wrong}");
        assert_eq!(std::fs::read(folder.join("index.json")).unwrap(), index);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
