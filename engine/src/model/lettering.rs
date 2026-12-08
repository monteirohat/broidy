//! Lettering: the words an object's outline was set from, kept so they
//! can be set again.

use crate::geom::{Path, Transform};
use serde::{Deserialize, Serialize};

fn line_spacing() -> f64 {
    1.2
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn is_false(v: &bool) -> bool {
    !*v
}

fn unstretched() -> (f64, f64) {
    (1.0, 1.0)
}

fn is_unstretched(v: &(f64, f64)) -> bool {
    *v == unstretched()
}

fn is_level(v: &Baseline) -> bool {
    *v == Baseline::Level
}

/// Which end of a line of lettering stays put as its words change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    /// Each line starts at the same place.
    #[default]
    Start,
    /// Each line is centred on the same place.
    Middle,
    /// Each line ends at the same place.
    End,
}

/// More room before one character than the font and the spacing give it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kern {
    /// Which character: the text's first is 0, and every character
    /// counts, a line break too.
    pub at: usize,
    /// How much more room, mm; less, when negative.
    pub by: f64,
}

/// What a lettering's lines stand on.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Baseline {
    /// A level line.
    #[default]
    Level,
    /// Round a circle, each letter upright on it. The first line touches
    /// the level line where it's set and bends away to both sides.
    Arc {
        /// The circle's radius, mm: over the top of a circle below when
        /// it's positive, round the bottom of one above when negative.
        radius: f64,
    },
    /// Along a line that was drawn (the first, when a path has several),
    /// each letter upright on it; past the ends of an open line the
    /// lettering goes straight on. Further lines of text are set beneath.
    Along {
        /// The line, where it lies before the lettering's placement.
        line: Path,
        /// Where along the line the lettering starts (or is centred, or
        /// ends, as it's aligned): 0 at the line's start to 1 at its end.
        #[serde(default, skip_serializing_if = "is_zero")]
        start: f64,
        /// When given, the lettering is spread out (or drawn together)
        /// to go from `start` to here, however it's aligned. Round a
        /// closed line it goes on from `start`, past the line's own
        /// start if this is before it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        end: Option<f64>,
        /// On the line's other side, and so read the other way along it.
        #[serde(default, skip_serializing_if = "is_false")]
        flip: bool,
    },
}

/// Words set in a font. An object that has them has their outline as its
/// path: the path is what's sewn, and these are what it's set again from
/// when the words, the font or the size change (see [`crate::text`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lettering {
    /// The words. A line break starts a new line.
    pub text: String,
    /// The font's family, by name.
    pub font: String,
    /// The font's size, mm: about the height of a line.
    pub size: f64,
    /// More room (or with a negative number, less) between letters, mm.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub letter_spacing: f64,
    /// From one line to the next, in sizes.
    #[serde(default = "line_spacing")]
    pub line_spacing: f64,
    #[serde(default)]
    pub align: Align,
    /// In the family's bold face; made bolder from the plain one when
    /// the family has none.
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
    /// In the family's italic face; slanted from the upright one when
    /// the family has none.
    #[serde(default, skip_serializing_if = "is_false")]
    pub italic: bool,
    /// How many times as wide, and as tall, the letters are as the font
    /// draws them. Lines are as much further apart as the letters are
    /// taller; the room added between letters stays as it's given.
    #[serde(default = "unstretched", skip_serializing_if = "is_unstretched")]
    pub stretch: (f64, f64),
    /// Room added or taken away before single characters.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kerning: Vec<Kern>,
    /// What the lines stand on.
    #[serde(default, skip_serializing_if = "is_level")]
    pub baseline: Baseline,
    /// Where the lettering has been put since it was set: its first
    /// line's start (or middle, or end) is set at the origin, level, and
    /// this is every move, turn and stretch after. (Turned over, it
    /// reads as in a mirror.)
    #[serde(default)]
    pub placement: Transform,
}

impl Lettering {
    /// `text` in the font `font` at `size` mm, in the middle of the hoop.
    pub fn new(text: impl Into<String>, font: impl Into<String>, size: f64) -> Lettering {
        Lettering {
            text: text.into(),
            font: font.into(),
            size,
            letter_spacing: 0.0,
            line_spacing: line_spacing(),
            align: Align::Middle,
            bold: false,
            italic: false,
            stretch: unstretched(),
            kerning: Vec::new(),
            baseline: Baseline::Level,
            placement: Transform::default(),
        }
    }
}
