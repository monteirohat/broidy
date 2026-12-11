//! Keeps Broidy's catalog of designs, the `designs` folder: works out
//! what's said of each design from its file (its hoop, how large it
//! sews, its stitches and its threads), writes it into the index, and
//! says what's wrong with the catalog, if anything is.
//!
//! ```text
//! cargo run -p designs -- designs
//! cargo run -p designs -- designs --check
//! ```
//!
//! The first brings `designs/index.json` up to date with the files
//! beside it; the second only says whether it is (and fails if not), as
//! the tests do. Lettering is read with the fonts Broidy comes with, the
//! `fonts` folder beside the catalog's.

use broidy_engine::designs::{Catalog, facts_of_design};
use broidy_engine::text::Fonts;
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let check = arguments.iter().any(|a| a == "--check");
    let Some(folder) = arguments.iter().find(|a| !a.starts_with("--")) else {
        eprintln!("usage: designs <the designs folder, with index.json in it> [--check]");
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

/// The fonts Broidy comes with: the ones in the folder beside the
/// catalog's.
fn fonts(folder: &Path) -> Fonts {
    let mut fonts = Fonts::new();
    let mut files: Vec<_> = std::fs::read_dir(folder.join("../fonts"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|file| file.extension().is_some_and(|kind| kind == "ttf"))
        .collect();
    files.sort();
    for file in files {
        if let Ok(font) = std::fs::read(&file) {
            fonts.add(font);
        }
    }
    fonts
}

/// The catalog in `folder` with what's said of each design worked out
/// from its file, and what's wrong with it, each in a line.
fn updated(folder: &Path) -> Result<(Catalog, Vec<String>), String> {
    let index = folder.join("index.json");
    let json = std::fs::read(&index).map_err(|e| format!("{}: {e}", index.display()))?;
    // (Read as it's written, every design kept: not as an app reads it.)
    let mut catalog: Catalog = Catalog::from_json(&json).map_err(|e| format!("{}: {e}", index.display()))?;
    let fonts = fonts(folder);
    let mut problems = Vec::new();
    for design in &mut catalog.designs {
        let file = folder.join(&design.file);
        match std::fs::read(&file) {
            Ok(svg) => match facts_of_design(&svg, &fonts) {
                Ok(facts) => {
                    design.hoop = facts.hoop;
                    design.size = facts.size;
                    design.stitches = facts.stitches;
                    design.colors = facts.colors;
                }
                Err(why) => problems.push(format!("design {:?}: {}: {why}", design.id, design.file)),
            },
            Err(e) => problems.push(format!("design {:?}: {}: {e}", design.id, design.file)),
        }
    }
    problems.extend(catalog.problems());
    Ok((catalog, problems))
}

/// Brings the index in `folder` up to date (or, `check`, says whether
/// it is): what was done, or what's wrong.
fn keep(folder: &Path, check: bool) -> Result<String, String> {
    let (catalog, problems) = updated(folder)?;
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let index = folder.join("index.json");
    let was = std::fs::read_to_string(&index).unwrap_or_default();
    let now = catalog.to_json();
    let designs = catalog.designs.len();
    if was == now {
        return Ok(format!("{designs} designs, all up to date"));
    }
    if check {
        return Err(format!(
            "{} isn't up to date with its designs: cargo run -p designs -- {}",
            index.display(),
            folder.display()
        ));
    }
    std::fs::write(&index, now).map_err(|e| format!("{}: {e}", index.display()))?;
    Ok(format!("{designs} designs: {} written", index.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The catalog in the repository is ready to publish: every design
    /// a file Broidy reads whole, named in each language, and the index
    /// up to date with the files.
    #[test]
    fn the_catalog_is_up_to_date_and_ready() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../designs");
        if let Err(why) = keep(&folder, true) {
            panic!("{why}");
        }
        let (catalog, _) = updated(&folder).unwrap();
        assert!(!catalog.designs.is_empty());
    }
}
