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
        // Which designs the index says otherwise of than their files
        // come to here, and what.
        let said = Catalog::from_json(was.as_bytes())
            .map(|c| c.designs)
            .unwrap_or_default();
        let differ: Vec<String> = (catalog.designs.iter())
            .filter_map(|now| {
                let was = said.iter().find(|was| was.id == now.id)?;
                let mut what = Vec::new();
                if was.stitches != now.stitches {
                    what.push(format!("{} stitches in the index, {} here", was.stitches, now.stitches));
                }
                if was.size != now.size {
                    what.push(format!("{:?} mm in the index, {:?} here", was.size, now.size));
                }
                if was.hoop != now.hoop {
                    what.push(format!("a hoop of {:?} in the index, {:?} here", was.hoop, now.hoop));
                }
                if was.colors != now.colors {
                    what.push(format!("{} threads in the index, {} here", was.colors, now.colors));
                }
                (!what.is_empty()).then(|| format!("\n  {}: {}", now.id, what.join("; ")))
            })
            .collect();
        return Err(format!(
            "{} isn't up to date with its designs: cargo run -p designs -- {}{}",
            index.display(),
            folder.display(),
            differ.concat()
        ));
    }
    std::fs::write(&index, now).map_err(|e| format!("{}: {e}", index.display()))?;
    Ok(format!("{designs} designs: {} written", index.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What each object of each design comes to here: its place in the
    /// design, its kind of stitch, its needle points in the underlay,
    /// on top and carried, and all its points' x and y added up. For
    /// telling, where one computer sews a design otherwise than
    /// another, which object it is.
    fn by_object(folder: &Path) -> String {
        use broidy_engine::io::{self, SvgOptions};
        use broidy_engine::stitch::Layer;
        let Ok(json) = std::fs::read(folder.join("index.json")) else {
            return String::new();
        };
        let Ok(catalog) = Catalog::from_json(&json) else {
            return String::new();
        };
        let options = SvgOptions {
            fonts: fonts(folder),
            ..SvgOptions::default()
        };
        let mut said = String::from("each design's objects as they're sewn here:");
        for listed in &catalog.designs {
            let Ok(svg) = std::fs::read(folder.join(&listed.file)) else {
                continue;
            };
            let Ok((design, _)) = io::design_from_svg(&svg, "design", &options) else {
                continue;
            };
            let sewn = broidy_engine::plan::plan(&design);
            said.push_str(&format!("\n{}: {} stitches", listed.id, sewn.stats().stitches));
            for (place, object) in design.objects.iter().enumerate() {
                let mut points = [0usize; 3];
                let mut sum = 0.0;
                for run in sewn.blocks.iter().flat_map(|block| &block.runs) {
                    for (k, span) in run.spans.iter().enumerate() {
                        if span.object != object.id {
                            continue;
                        }
                        let end = run.spans.get(k + 1).map_or(run.points.len(), |next| next.start);
                        let layer = match span.layer {
                            Layer::Underlay => 0,
                            Layer::Top => 1,
                            Layer::Travel => 2,
                        };
                        points[layer] += end - span.start;
                        sum += run.points[span.start..end].iter().map(|p| p.x + p.y).sum::<f64>();
                    }
                }
                let kind = format!("{:?}", object.stitch);
                let kind = kind.split(['(', ' ', '{']).next().unwrap_or_default();
                said.push_str(&format!(
                    "\n  {place} {kind}: {} under, {} top, {} carried, sum {sum:?}",
                    points[0], points[1], points[2]
                ));
            }
        }
        said
    }

    /// The catalog in the repository is ready to publish: every design
    /// a file Broidy reads whole, named in each language, and the index
    /// up to date with the files.
    #[test]
    fn the_catalog_is_up_to_date_and_ready() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../designs");
        if let Err(why) = keep(&folder, true) {
            panic!("{why}\n{}", by_object(&folder));
        }
        let (catalog, _) = updated(&folder).unwrap();
        assert!(!catalog.designs.is_empty());
    }
}
