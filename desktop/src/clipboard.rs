//! What's on the system's clipboard for Paste to take: a drawing
//! copied in another program, or what was copied of a design here,
//! which is put there as a drawing too.
//!
//! A drawing program puts what's copied there in several kinds at once,
//! for whatever is pasted into to take the one it knows. The one taken
//! here is SVG, which Inkscape gives (as `image/svg+xml` and under its
//! own names) and so do the others that draw with lines; and text that
//! is an SVG, which is how a drawing's code is copied.

use broidy_engine::io;
use clipboard_rs::{Clipboard as _, ClipboardContent, ClipboardContext};

/// The kinds a drawing is on the clipboard as, the likeliest to be read
/// whole first: the standard one, the Mac's name for it, and Inkscape's
/// own, which has more in it that's Inkscape's alone.
const DRAWINGS: [&str; 4] = [
    "image/svg+xml",
    "public.svg-image",
    "image/x-inkscape-svg",
    "org.inkscape.svg",
];

/// The kinds a drawing copied here is put on the clipboard as, beside
/// its text: the standard one, and on a Mac its name there too.
#[cfg(target_os = "macos")]
const COPIED_AS: [&str; 2] = ["image/svg+xml", "public.svg-image"];
#[cfg(not(target_os = "macos"))]
const COPIED_AS: [&str; 1] = ["image/svg+xml"];

/// Where Paste takes what it pastes from, and Copy puts what it
/// copies.
#[derive(Default)]
pub enum Clipboard {
    /// The system's clipboard, reached the first time it's asked.
    #[default]
    Systems,
    /// The system's, once reached, kept for the next time.
    Reached(ClipboardContext),
    /// What would have been on it, handed over, for what mustn't touch
    /// the clipboard of whoever runs it: the tests.
    Handed(Option<Vec<u8>>),
}

impl Clipboard {
    /// Puts a drawing on the clipboard, an SVG: as the drawing it is,
    /// for whatever draws to take, and as text, its code (which is
    /// also what has the key that pastes reach the window: it comes as
    /// what the clipboard has, a text or a picture). False, where the
    /// clipboard couldn't be reached or wouldn't take it.
    pub fn copy(&mut self, drawing: &str) -> bool {
        if let Clipboard::Handed(held) = self {
            *held = Some(drawing.as_bytes().to_vec());
            return true;
        }
        if let Clipboard::Systems = self {
            let Ok(reached) = ClipboardContext::new() else {
                return false;
            };
            *self = Clipboard::Reached(reached);
        }
        let Clipboard::Reached(clipboard) = self else {
            return false;
        };
        let mut kinds = vec![ClipboardContent::Text(drawing.to_string())];
        for kind in COPIED_AS {
            kinds.push(ClipboardContent::Other(kind.to_string(), drawing.as_bytes().to_vec()));
        }
        clipboard.set(kinds).is_ok()
    }

    /// The drawing on the clipboard, if there's one: an SVG's bytes.
    /// Only the kinds that may be a drawing are asked for, so nothing
    /// else that was copied (a picture, files) is made ready for it.
    pub fn drawing(&mut self) -> Option<Vec<u8>> {
        if let Clipboard::Handed(drawing) = self {
            return drawing.clone().filter(|drawing| io::is_svg(drawing));
        }
        if let Clipboard::Systems = self {
            *self = Clipboard::Reached(ClipboardContext::new().ok()?);
        }
        let Clipboard::Reached(clipboard) = self else {
            return None;
        };
        let kinds = clipboard.available_formats().unwrap_or_default();
        among(&kinds)
            .into_iter()
            .filter_map(|kind| clipboard.get_buffer(kind).ok())
            .chain(clipboard.get_text().ok().map(String::into_bytes))
            .map(whole)
            .find(|drawing| io::is_svg(drawing))
    }
}

/// Of the kinds a clipboard has, the ones that may be a drawing, in the
/// order to try them: the known ones, then any other that says SVG.
/// (One that's compressed isn't read: what gives it gives it plain too.)
fn among(kinds: &[String]) -> Vec<&str> {
    let known = DRAWINGS
        .into_iter()
        .filter(|known| kinds.iter().any(|kind| kind == known));
    let others = (kinds.iter().map(String::as_str)).filter(|kind| {
        let said = kind.to_lowercase();
        said.contains("svg") && !said.contains("compressed") && !DRAWINGS.contains(kind)
    });
    known.chain(others).collect()
}

/// What was read without the zeros some systems end it with.
fn whole(mut read: Vec<u8>) -> Vec<u8> {
    while read.last() == Some(&0) {
        read.pop();
    }
    read
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kinds_that_may_be_a_drawing_are_tried_the_standard_one_first() {
        // (What Inkscape has on the Mac's clipboard, among forty more.)
        let kinds: Vec<String> = [
            "public.png",
            "image/x-inkscape-svg",
            "text/plain",
            "image/svg+xml-compressed",
            "com.adobe.pdf",
            "public.svg-image",
            "image/svg+xml",
            "org.inkscape.svg",
            "com.other.SVG-drawing",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        assert_eq!(
            among(&kinds),
            [
                "image/svg+xml",
                "public.svg-image",
                "image/x-inkscape-svg",
                "org.inkscape.svg",
                "com.other.SVG-drawing"
            ]
        );
        assert!(among(&["public.png".to_string(), "public.utf8-plain-text".to_string()]).is_empty());
    }

    #[test]
    fn whats_handed_is_a_drawing_only_if_its_an_svg() {
        let svg = b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec();
        assert_eq!(Clipboard::Handed(Some(svg.clone())).drawing(), Some(svg));
        assert_eq!(Clipboard::Handed(Some(b"a note".to_vec())).drawing(), None);
        assert_eq!(Clipboard::Handed(None).drawing(), None);
        assert_eq!(whole(b"<svg/>\0\0".to_vec()), b"<svg/>");
    }

    #[test]
    fn whats_copied_is_whats_there_to_paste() {
        let mut clipboard = Clipboard::Handed(None);
        assert!(clipboard.copy("<svg xmlns='http://www.w3.org/2000/svg'/>"));
        assert_eq!(
            clipboard.drawing(),
            Some(b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec())
        );
    }

    /// (It writes the clipboard of whoever runs it, so it's asked for by
    /// name, not run with the rest; and only where what's there is text
    /// and no more, which it keeps and puts back.)
    #[test]
    #[ignore = "writes the system's clipboard"]
    fn whats_copied_here_is_read_back_off_the_systems_clipboard() {
        let systems = ClipboardContext::new().expect("the clipboard");
        let kinds = systems.available_formats().unwrap_or_default();
        let plain = |kind: &String| {
            let kind = kind.to_lowercase();
            (kind.contains("plain-text") || kind.contains("string")) && !kind.contains("rtf")
        };
        if !kinds.iter().all(plain) {
            println!(
                "left alone: the clipboard has more than text on it ({} kinds)",
                kinds.len()
            );
            return;
        }
        let was = systems.get_text().ok();
        let drawing = "<svg xmlns='http://www.w3.org/2000/svg'><path d='M0 0 L10 0'/></svg>";
        let mut clipboard = Clipboard::default();
        let copied = clipboard.copy(drawing);
        let read = clipboard.drawing();
        // (As text too: that's what has the key that pastes reach the
        // window.)
        let text = systems.get_text().ok();
        let now = systems.available_formats().unwrap_or_default();
        let _ = match was {
            Some(was) => systems.set_text(was),
            None => systems.clear(),
        };
        assert!(copied);
        assert_eq!(read.as_deref(), Some(drawing.as_bytes()));
        assert_eq!(text.as_deref(), Some(drawing));
        assert!(
            COPIED_AS.iter().all(|kind| now.iter().any(|has| has == kind)),
            "{now:?}"
        );
        println!("copied and read back; what was there is back");
    }

    /// A field's Paste (the words typed with the Type tool, a name, what
    /// an agent is asked) is the window's: it reads the system's
    /// clipboard only where the app is built with it, and otherwise
    /// pastes only what was copied in the app itself.
    #[test]
    fn the_app_is_built_with_the_systems_clipboard_for_what_a_field_pastes() {
        let manifest = include_str!("../Cargo.toml");
        let from = manifest.find("\neframe = {").expect("the window's library");
        let asked = &manifest[from..from + manifest[from..].find("] }").expect("its features")];
        assert!(asked.contains("\"clipboard\""), "{asked}");
    }

    /// (It writes the clipboard of whoever runs it, so it's asked for by
    /// name, not run with the rest; and only where what's there is text
    /// and no more, which it keeps and puts back. With more than text
    /// there, it's read and left: the window is to read the text the
    /// system has, which is never said.)
    #[test]
    #[ignore = "writes the system's clipboard"]
    fn text_copied_in_another_program_is_what_a_field_pastes() {
        let systems = ClipboardContext::new().expect("the clipboard");
        let kinds = systems.available_formats().unwrap_or_default();
        let plain = |kind: &String| {
            let kind = kind.to_lowercase();
            (kind.contains("plain-text") || kind.contains("string")) && !kind.contains("rtf")
        };
        if !kinds.iter().all(plain) {
            let has = systems.get_text().ok().filter(|text| !text.is_empty());
            // SAFETY: no display handle is given, so there's none to outlive.
            let read = unsafe { egui_winit::clipboard::Clipboard::new(None) }.get();
            match has {
                Some(has) => {
                    assert!(
                        read.as_deref() == Some(has.as_str()),
                        "the window reads another text than the system has"
                    );
                    println!("left alone, and read: the window reads the text the system has");
                }
                None => println!("left alone: the clipboard has no text on it ({} kinds)", kinds.len()),
            }
            return;
        }
        let was = systems.get_text().ok();
        let copied = "Bordado de outro lugar";
        let put = systems.set_text(copied.to_string()).is_ok();
        // (As the window reads it when the key that pastes is pressed.)
        // SAFETY: no display handle is given, so there's none to outlive.
        let read = unsafe { egui_winit::clipboard::Clipboard::new(None) }.get();
        let _ = match was {
            Some(was) => systems.set_text(was),
            None => systems.clear(),
        };
        assert!(put);
        assert_eq!(read.as_deref(), Some(copied));
        println!("read as the window reads it; what was there is back");
    }

    /// (It reads the clipboard of whoever runs it: asked for by name,
    /// with shapes copied in Inkscape, not run with the rest.)
    #[test]
    #[ignore = "reads the system's clipboard"]
    fn a_drawing_copied_in_another_program_is_read_off_the_clipboard() {
        let drawing = Clipboard::default().drawing().expect("a drawing on the clipboard");
        let design = &mut broidy_engine::model::Design::new("pasted");
        let (ids, _) = io::add_svg(design, &drawing, &io::SvgOptions::default()).unwrap();
        println!("{} bytes of SVG, {} objects", drawing.len(), ids.len());
    }
}
