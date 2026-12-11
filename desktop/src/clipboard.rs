//! What's on the system's clipboard for Paste to take: a drawing
//! copied in another program.
//!
//! A drawing program puts what's copied there in several kinds at once,
//! for whatever is pasted into to take the one it knows. The one taken
//! here is SVG, which Inkscape gives (as `image/svg+xml` and under its
//! own names) and so do the others that draw with lines; and text that
//! is an SVG, which is how a drawing's code is copied.

use broidy_engine::io;
use clipboard_rs::{Clipboard as _, ClipboardContext};

/// The kinds a drawing is on the clipboard as, the likeliest to be read
/// whole first: the standard one, the Mac's name for it, and Inkscape's
/// own, which has more in it that's Inkscape's alone.
const DRAWINGS: [&str; 4] = [
    "image/svg+xml",
    "public.svg-image",
    "image/x-inkscape-svg",
    "org.inkscape.svg",
];

/// Where Paste takes what it pastes from.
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
