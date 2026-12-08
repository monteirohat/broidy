//! Makes Broidy's single-line fonts.
//!
//! A single-line font draws each letter in strokes, as a pen would: it
//! sews as a running stitch, where a font of shapes needs a fill or a
//! satin. They're published as SVG fonts, the one kind of font that can
//! hold an open stroke. Text is set from TrueType fonts, so each is
//! written as one here (see [`ttf`]).
//!
//! ```text
//! cargo run -p linefont -- fonts
//! ```
//!
//! makes every font that `fonts/fonts.json` lists with a `from`: the
//! SVG font it comes from, beside the list. The same SVG font always
//! comes to the same file.

mod svgfont;
mod ttf;

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(folder) = std::env::args().nth(1) else {
        eprintln!("usage: linefont <the fonts folder, with fonts.json in it>");
        return ExitCode::FAILURE;
    };
    match make(Path::new(&folder)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("linefont: {why}");
            ExitCode::FAILURE
        }
    }
}

fn make(folder: &Path) -> Result<(), String> {
    let list = folder.join("fonts.json");
    let text = std::fs::read_to_string(&list).map_err(|e| format!("{}: {e}", list.display()))?;
    let list: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("fonts.json: {e}"))?;
    let fonts = list["fonts"].as_array().ok_or("fonts.json has no list of fonts")?;
    let mut made = 0;
    for entry in fonts {
        let Some(from) = entry["from"].as_str() else {
            continue;
        };
        let said = |key: &str| entry[key].as_str().unwrap_or_default();
        let (family, file) = (said("family"), said("file"));
        if family.is_empty() || file.is_empty() {
            return Err(format!("the font from {from} has no family or file"));
        }
        let source = folder.join(from);
        let svg = std::fs::read_to_string(&source).map_err(|e| format!("{}: {e}", source.display()))?;
        let font = svgfont::read(&svg).map_err(|e| format!("{from}: {e}"))?;
        let description = format!(
            "A single-line font: each stroke of a letter is an outline that goes out along it and back. Made for Broidy from {}.",
            said("source")
        );
        let bytes = ttf::write(
            &font,
            &ttf::Names {
                family,
                copyright: said("copyright"),
                description: &description,
                license: said("licenseNote"),
                license_url: said("licenseUrl"),
            },
        );
        let to = folder.join(file);
        std::fs::write(&to, &bytes).map_err(|e| format!("{}: {e}", to.display()))?;
        println!(
            "{file}: {family}, {} letters, {} bytes{}",
            font.glyphs.len(),
            bytes.len(),
            if font.dots > 0 {
                format!(" ({} strokes no longer than a point left out)", font.dots)
            } else {
                String::new()
            }
        );
        made += 1;
    }
    if made == 0 {
        return Err("fonts.json lists no font with a `from`".into());
    }
    Ok(())
}
