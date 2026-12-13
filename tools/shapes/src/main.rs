//! Keeps Broidy's catalog of shapes, the `shapes` folder: works out each
//! shape's outline from its drawing (or its lines, of a drawing of
//! lines), writes it into the index, and says
//! what's wrong with the catalog, if anything is. The shapes the engine
//! has ready (see `broidy_engine::shapes::ready`) keep the engine's
//! titles and groups there.
//!
//! ```text
//! cargo run -p shapes -- shapes
//! cargo run -p shapes -- shapes --check
//! ```
//!
//! The first brings `shapes/index.json` up to date with the drawings
//! beside it; the second only says whether it is (and fails if not), as
//! the tests do.

use broidy_engine::shapes::catalog::{Catalog, outline_of_drawing};
use broidy_engine::shapes::{Group, lines_of_drawing};
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let check = arguments.iter().any(|a| a == "--check");
    let Some(folder) = arguments.iter().find(|a| !a.starts_with("--")) else {
        eprintln!("usage: shapes <the shapes folder, with index.json in it> [--check]");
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

/// The catalog in `folder` with each shape's outline worked out from its
/// drawing (or, of a drawing of lines, its lines and the size they're
/// drawn at), and what's wrong with it, each in a line.
fn updated(folder: &Path) -> Result<(Catalog, Vec<String>), String> {
    let index = folder.join("index.json");
    let json = std::fs::read(&index).map_err(|e| format!("{}: {e}", index.display()))?;
    // (Read as it's written, every shape kept: not as an app reads it.)
    let mut catalog: Catalog = Catalog::from_json(&json).map_err(|e| format!("{}: {e}", index.display()))?;
    // The shapes an app has without downloading them, and their groups,
    // are named and grouped as the engine has them.
    for group in &mut catalog.groups {
        if let Some(ready) = Group::from_id(&group.id) {
            group.title = ready.titles();
        }
    }
    let ready = broidy_engine::shapes::ready();
    let mut problems = Vec::new();
    for shape in &mut catalog.shapes {
        if let Some(ready) = ready.iter().find(|ready| ready.id == shape.id) {
            shape.group = ready.group.id().to_string();
            shape.title = ready.titles.clone();
        }
        let drawing = folder.join(&shape.file);
        match std::fs::read(&drawing) {
            // (A drawing of lines is said to be one by `lines` there, if
            // only `{}`: it has no outline.)
            Ok(svg) if shape.lines.is_some() => match lines_of_drawing(&svg) {
                Ok(lines) => {
                    shape.lines = Some(lines);
                    shape.outline.clear();
                }
                Err(why) => problems.push(format!("shape {:?}: {}: {why}", shape.id, shape.file)),
            },
            Ok(svg) => match outline_of_drawing(&svg) {
                // (An emblem's drawing is of its line: it has no outline.)
                Ok(outline) => match &mut shape.emblem {
                    Some(emblem) => {
                        emblem.line = outline;
                        shape.outline.clear();
                    }
                    None => shape.outline = outline,
                },
                Err(why) => problems.push(format!("shape {:?}: {}: {why}", shape.id, shape.file)),
            },
            Err(e) => problems.push(format!("shape {:?}: {}: {e}", shape.id, shape.file)),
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
    let shapes = catalog.shapes.len();
    if was == now {
        return Ok(format!("{shapes} shapes, all up to date"));
    }
    if check {
        return Err(format!(
            "{} isn't up to date with its drawings: cargo run -p shapes -- {}",
            index.display(),
            folder.display()
        ));
    }
    std::fs::write(&index, now).map_err(|e| format!("{}: {e}", index.display()))?;
    Ok(format!("{shapes} shapes: {} written", index.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The catalog in the repository is ready to publish: every drawing
    /// one shape, every shape named in each language, and the index up
    /// to date with the drawings.
    #[test]
    fn the_catalog_is_up_to_date_and_ready() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shapes");
        if let Err(why) = keep(&folder, true) {
            panic!("{why}");
        }
        let (catalog, _) = updated(&folder).unwrap();
        // The shapes an app has without downloading them are all in it.
        for shape in broidy_engine::shapes::ready() {
            assert!(catalog.shape(&shape.id).is_some(), "{} isn't in the catalog", shape.id);
        }
    }
}
