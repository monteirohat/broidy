//! Lettering: the words an object's outline was set from, kept so they
//! can be set again.

use crate::geom::Transform;
use serde::{Deserialize, Serialize};

fn line_spacing() -> f64 {
    1.2
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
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
    /// Where the lettering has been put since it was set: its first
    /// line's start (or middle, or end) is set at the origin, level, and
    /// this is every move, turn and stretch after.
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
            placement: Transform::default(),
        }
    }
}
