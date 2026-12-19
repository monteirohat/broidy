//! The designs open as the app closes for a newer version (Relaunch to
//! Update), kept as they are, saved or not, for the newer version to
//! open again in their tabs.
//!
//! They're kept in a folder of the app's own (`update/designs`, beside
//! the settings), never in a design's own file: each as Save writes a
//! design (an SVG, which every version reads), by its place among them
//! (`0.svg`), with what its changes are set against beside it, where it
//! has any (`0-saved.svg`), and a list of them last (`designs.json`):
//! its file, where it was, and whether it was saved. They stay there
//! until the version that opens them has started; and so, where it
//! doesn't, the one put back opens them.

use crate::document::{self, Document};
use broidy_engine::io;
use broidy_engine::model::Design;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What's kept of a design beside it: what it's called, its file, and
/// whether it was saved.
#[derive(Serialize, Deserialize)]
struct Kept {
    name: String,
    /// What Save writes to; the folder it was opened from; the file it's
    /// known by among those open (see [`Document::file`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source: Option<PathBuf>,
    /// A new design not yet given a name, to take its file's.
    #[serde(default)]
    unnamed: bool,
    /// It had changes that weren't saved.
    #[serde(default)]
    unsaved: bool,
}

/// The list of what's kept, in the order of the tabs, and which tab was
/// showing.
#[derive(Serialize, Deserialize)]
struct Listed {
    designs: Vec<Kept>,
    showing: usize,
}

/// The list's file, in the folder.
const LIST: &str = "designs.json";

/// Keeps designs in a folder of their own, as they are, saved or not:
/// what's being tried out settled, as saving does, but nothing written
/// to a design's own file. What was kept there before is gone first;
/// with nothing to keep, nothing's kept. Where it can't all be, nothing
/// is, and why is said.
pub fn keep(folder: &Path, documents: &mut [&mut Document], showing: usize) -> Result<(), String> {
    forget(folder);
    if documents.is_empty() {
        return Ok(());
    }
    let kept = keep_all(folder, documents, showing).map_err(|why| why.to_string());
    if kept.is_err() {
        forget(folder);
    }
    kept
}

fn keep_all(folder: &Path, documents: &mut [&mut Document], showing: usize) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let write = |name: String, design: &Design| {
        crate::files::write_whole(&folder.join(name), io::design_to_svg(design).as_bytes())
    };
    let mut designs = Vec::new();
    for (at, document) in documents.iter_mut().enumerate() {
        let document = document.settled();
        write(format!("{at}.svg"), &document.design)?;
        if let Some(saved) = document.saved() {
            write(format!("{at}-saved.svg"), saved)?;
        }
        designs.push(Kept {
            name: document.design.name.clone(),
            file: document.file.clone(),
            folder: document.folder.clone(),
            source: document.source.clone(),
            unnamed: document.is_unnamed(),
            unsaved: document.unsaved(),
        });
    }
    let listed = serde_json::to_string_pretty(&Listed { designs, showing }).map_err(std::io::Error::other)?;
    crate::files::write_whole(&folder.join(LIST), listed.as_bytes())
}

/// The designs kept in a folder ([`keep`]), opened again as they were,
/// and which of them was showing. One that can't be read back is passed
/// over (the one before it shows, where it was showing); what its
/// changes are set against, where that can't be, is nothing at all.
/// They're kept still, until they're let go of ([`forget`]).
pub fn take(folder: &Path) -> (Vec<Document>, usize) {
    let listed = (std::fs::read_to_string(folder.join(LIST)).ok())
        .and_then(|listed| serde_json::from_str::<Listed>(&listed).ok());
    let Some(listed) = listed else {
        return (Vec::new(), 0);
    };
    let (mut documents, mut showing) = (Vec::new(), 0);
    for (at, kept) in listed.designs.into_iter().enumerate() {
        let read = |name: String| {
            let svg = std::fs::read(folder.join(name)).ok()?;
            document::design_of(&svg, &kept.name).ok()
        };
        let Some(mut design) = read(format!("{at}.svg")) else {
            continue;
        };
        design.name = kept.name.clone();
        let saved = (kept.unsaved).then(|| read(format!("{at}-saved.svg")).unwrap_or_else(|| Design::new(&kept.name)));
        if at <= listed.showing {
            showing = documents.len();
        }
        let files = (kept.file, kept.folder, kept.source);
        documents.push(Document::reopened(design, saved, files, kept.unnamed));
    }
    (documents, showing)
}

/// Lets go of the designs kept in a folder: it's taken away.
pub fn forget(folder: &Path) {
    let _ = std::fs::remove_dir_all(folder);
}

#[cfg(test)]
mod tests {
    use super::*;
    use broidy_engine::geom::{Path as Outline, Rect, pt};
    use broidy_engine::io::{self, SvgOptions};
    use broidy_engine::model::{Color, Design, FillStitch, Object, Stitch};

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("broidy-relaunch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// A square drawn in a design, from a corner: one change.
    fn drawn(document: &mut Document, from: f64) {
        document.change(|design| {
            Some(design.add(Object::new(
                Outline::rect(Rect::new(pt(from, from), pt(from + 10.0, from + 10.0))),
                Stitch::Fill(FillStitch::default()),
                Color::rgb(0xC8, 0x10, 0x2E),
            )))
        });
    }

    /// A design as it's read back from its file, Save's and Open's
    /// way: as an SVG.
    fn as_opened(design: &Design) -> String {
        let (back, _) = io::design_from_svg(io::design_to_svg(design).as_bytes(), "", &SvgOptions::default()).unwrap();
        io::design_to_svg(&back)
    }

    #[test]
    fn the_designs_open_are_kept_as_they_are_and_opened_again_so() {
        let folder = folder("kept");
        // A design saved in its file, and changed since.
        let rose_file = folder.join("Rose.svg");
        let mut rose = Document::new("Untitled");
        drawn(&mut rose, 0.0);
        rose.save(&rose_file).unwrap();
        let saved = std::fs::read(&rose_file).unwrap();
        drawn(&mut rose, 20.0);
        assert!(rose.unsaved());
        // One saved, as it was.
        let mut violet = Document::new("Untitled 2");
        drawn(&mut violet, 5.0);
        violet.save(&folder.join("Violet.svg")).unwrap();
        // One never saved.
        let mut untitled = Document::new("Untitled 3");
        drawn(&mut untitled, -30.0);
        // A drawing opened, which has no file of its own until it's
        // saved as a design.
        let drawing = folder.join("Leaf.svg");
        std::fs::write(
            &drawing,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="40mm" height="40mm" viewBox="0 0 40 40"><path d="M5 5 L35 5 L35 35 Z" fill="#2E8B57"/></svg>"##,
        )
        .unwrap();
        let (mut leaf, _) = Document::open(&drawing).unwrap();
        let drawn_as = std::fs::read(&drawing).unwrap();

        let kept = folder.join("update/designs");
        keep(&kept, &mut [&mut rose, &mut violet, &mut untitled, &mut leaf], 2).unwrap();
        // Nothing's written over a design's own file, nor a drawing's.
        assert_eq!(std::fs::read(&rose_file).unwrap(), saved);
        assert_eq!(std::fs::read(&drawing).unwrap(), drawn_as);

        let (opened, showing) = take(&kept);
        assert_eq!((opened.len(), showing), (4, 2));
        for (now, was) in opened.iter().zip([&rose, &violet, &untitled, &leaf]) {
            let title = was.title();
            assert_eq!(io::design_to_svg(&now.design), as_opened(&was.design), "{title}");
            assert_eq!(now.title(), title);
            assert_eq!(now.unsaved(), was.unsaved(), "{title}");
            assert_eq!(
                (&now.file, &now.folder, &now.source),
                (&was.file, &was.folder, &was.source)
            );
        }
        let [rose, violet, untitled, leaf] = <[Document; 4]>::try_from(opened).ok().unwrap();
        assert!(rose.unsaved() && untitled.unsaved());
        assert!(!violet.unsaved() && !leaf.unsaved());
        assert_eq!(rose.file.as_deref(), Some(rose_file.as_path()));
        assert_eq!(leaf.file, None);
        // What a design unsaved is set against is what was saved: the
        // rose's file as it is, a design never saved nothing at all.
        assert_eq!(
            rose.saved().map(io::design_to_svg),
            Some(as_opened(&Document::open(&rose_file).unwrap().0.design))
        );
        assert_eq!(untitled.saved().map(|saved| saved.objects.len()), Some(0));
        assert_eq!(violet.saved(), None);
        // A design never saved is still to take its file's name.
        let mut untitled = untitled;
        untitled.save(&folder.join("Daisy.svg")).unwrap();
        assert_eq!(
            (untitled.title(), untitled.design.name.as_str()),
            ("Daisy".to_string(), "Daisy")
        );

        // Taken, they're there still, to be taken again (by the version
        // before, where it's put back), until they're forgotten.
        assert_eq!(take(&kept).0.len(), 4);
        forget(&kept);
        assert!(!kept.exists());
        assert!(take(&kept).0.is_empty());
        // Nothing to keep: nothing's kept, and nothing kept before stays.
        keep(&kept, &mut [&mut untitled], 0).unwrap();
        keep(&kept, &mut [], 0).unwrap();
        assert!(!kept.exists());
        assert!(take(&kept).0.is_empty());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn what_cant_be_read_back_is_passed_over() {
        let folder = folder("unread");
        let kept = folder.join("update/designs");
        let mut untitled = Document::new("Untitled");
        drawn(&mut untitled, 0.0);
        let mut other = Document::new("Untitled 2");
        drawn(&mut other, 30.0);
        keep(&kept, &mut [&mut untitled, &mut other], 1).unwrap();
        // The first of them spoilt: the other is opened, showing still.
        let spoilt = kept.join("0.svg");
        assert!(spoilt.is_file());
        std::fs::write(&spoilt, "not a design").unwrap();
        let (opened, showing) = take(&kept);
        assert_eq!(opened.len(), 1);
        assert_eq!((opened[0].title(), showing), ("Untitled 2".to_string(), 0));
        // A list that can't be read is nothing kept.
        std::fs::write(kept.join("designs.json"), "{").unwrap();
        assert!(take(&kept).0.is_empty());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
