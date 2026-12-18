//! Smart objects as an agent sets them: each setting of a flower, by
//! the name the engine keeps it under, and what it takes, for the tools
//! to be told of (their schema) and for what's asked to be read.
//!
//! A setting the engine keeps and the table doesn't name yet is still
//! one an agent can give: taken as the flower keeps it, its kind checked
//! by the engine's reading and its value brought within what it can be
//! ([`Flower::sound`]).

use broidy_engine::model::{
    CENTER_AWAY, FLOWER_LEAST, FLOWER_MOST, Flower, FlowerDetail, FlowerMode, FlowerPalette, FlowerPreset, FlowerStyle,
    LEAVES_MOST, LeafProfile, PETALS, PetalDirection, PetalProfile,
};
use serde_json::Value;

/// What a setting takes.
#[derive(Clone, Copy)]
pub enum Takes {
    /// A length, mm, from the least to the most.
    Length(f64, f64),
    /// A share, from the least to the most.
    Share(f64, f64),
    /// Degrees, clockwise, from the least to the most.
    Degrees(f64, f64),
    /// A whole number, from the least to the most.
    Whole(u32, u32),
    /// True or false.
    Switch,
    /// One of these names.
    Named(fn() -> Vec<String>),
    /// A thread, as a thread is asked for wherever one is.
    Thread,
    /// A place on the cloth, mm: `[x, y]`.
    Place,
    /// A pair of shares, across and down, each from the least to the
    /// most: `[0, 0]` where it's nothing.
    Offset(f64, f64),
}

/// A setting: the name it's kept under, what it takes, and what it is.
pub struct Setting {
    pub key: &'static str,
    pub takes: Takes,
    pub about: &'static str,
}

impl Takes {
    /// What's said where it's given otherwise.
    pub fn wanted(self, key: &str) -> String {
        match self {
            Takes::Length(least, most) => format!("`{key}` is a length in mm from {least} to {most}"),
            Takes::Share(least, most) => format!("`{key}` is a share from {least} to {most}"),
            Takes::Degrees(least, most) => format!("`{key}` is degrees from {least} to {most}"),
            Takes::Whole(least, most) => format!("`{key}` is a whole number from {least} to {most}"),
            Takes::Switch => format!("`{key}` is true or false"),
            Takes::Named(names) => format!("`{key}` is one of: {}", names().join(", ")),
            Takes::Thread => format!("`{key}` is a thread"),
            Takes::Place => format!("`{key}` is a pair of numbers: [x, y]"),
            Takes::Offset(least, most) => {
                format!("`{key}` is a pair of shares from {least} to {most}: [across, down]")
            }
        }
    }
}

/// The names a kind's values are kept under.
fn kept_names(all: impl IntoIterator<Item = serde_json::Result<Value>>) -> Vec<String> {
    (all.into_iter())
        .filter_map(|each| each.ok()?.as_str().map(str::to_string))
        .collect()
}

pub fn styles() -> Vec<String> {
    kept_names(FlowerStyle::ALL.iter().map(serde_json::to_value))
}

fn profiles() -> Vec<String> {
    kept_names(PetalProfile::ALL.iter().map(serde_json::to_value))
}

fn leaf_profiles() -> Vec<String> {
    kept_names(LeafProfile::ALL.iter().map(serde_json::to_value))
}

fn modes() -> Vec<String> {
    kept_names(FlowerMode::ALL.iter().map(serde_json::to_value))
}

fn directions() -> Vec<String> {
    kept_names(PetalDirection::ALL.iter().map(serde_json::to_value))
}

fn details() -> Vec<String> {
    kept_names(FlowerDetail::ALL.iter().map(serde_json::to_value))
}

/// What a name goes by in an agent's call: in small letters, words
/// joined by `_` ("Forget-me-not": "forget_me_not").
fn key_of(name: &str) -> String {
    name.to_lowercase().replace([' ', '-'], "_")
}

pub fn preset_key(preset: FlowerPreset) -> String {
    key_of(preset.name())
}

pub fn palette_key(palette: FlowerPalette) -> String {
    key_of(palette.name())
}

pub fn presets() -> Vec<String> {
    FlowerPreset::ALL.into_iter().map(preset_key).collect()
}

pub fn palettes() -> Vec<String> {
    FlowerPalette::ALL.into_iter().map(palette_key).collect()
}

/// What a style's flower is like, in a few words.
pub fn style_about(style: FlowerStyle) -> &'static str {
    match style {
        FlowerStyle::Daisy => "narrow round-tipped petals, a dozen, round a yellow center",
        FlowerStyle::Wildflower => "six pointed petals as lines, a small center",
        FlowerStyle::ForgetMeNot => "five round petals, a small center",
        FlowerStyle::CherryBlossom => "five broad petals with a notch at the tip",
        FlowerStyle::Sunflower => "many pointed petals round a large dark center with a border",
    }
}

/// A flower's settings, in the order the flower keeps them.
pub const FLOWER: [Setting; 40] = [
    Setting {
        key: "style",
        takes: Takes::Named(styles),
        about: "The style: the flower's petals and its center as the style has them, its threads, stem and leaves kept (the tool's description says each style). Set before the other settings given with it.",
    },
    Setting {
        key: "at",
        takes: Takes::Place,
        about: "The middle of its head, mm: [x, y], from the middle of the hoop.",
    },
    Setting {
        key: "width",
        takes: Takes::Length(FLOWER_LEAST, FLOWER_MOST),
        about: "How wide its head is, mm: from the tip of one petal to the tip of the one across (its stem and leaves aren't counted). Given without `height`, the head keeps its proportions.",
    },
    Setting {
        key: "height",
        takes: Takes::Length(FLOWER_LEAST, FLOWER_MOST),
        about: "How tall its head is, mm. Given without `width`, the head keeps its proportions.",
    },
    Setting {
        key: "turn",
        takes: Takes::Degrees(-360.0, 360.0),
        about: "How far it's turned, degrees, the way a clock's hands go.",
    },
    Setting {
        key: "flip",
        takes: Takes::Switch,
        about: "Turned over left to right.",
    },
    Setting {
        key: "flop",
        takes: Takes::Switch,
        about: "Turned over top to bottom.",
    },
    Setting {
        key: "petals",
        takes: Takes::Whole(PETALS.0, PETALS.1),
        about: "How many petals. (A small flower is made with fewer, where they'd be too narrow to sew: `left_out` says so.)",
    },
    Setting {
        key: "profile",
        takes: Takes::Named(profiles),
        about: "A petal's shape: round (broad, a round tip), oval, pointed, or notched (broad, a notch at its tip; made notched with a notch of nothing, and none given, its notch is 0.16, as the app's panel gives it).",
    },
    Setting {
        key: "petal_length",
        takes: Takes::Share(0.2, 1.0),
        about: "How far in from the head's edge a petal begins, as a share of how far its edge is from the middle: 1, from the middle.",
    },
    Setting {
        key: "petal_width",
        takes: Takes::Share(0.2, 2.0),
        about: "How wide a petal is at its widest, as a share of the room each has round the head there: 1, side by side; more, one over the next.",
    },
    Setting {
        key: "root_width",
        takes: Takes::Share(0.05, 1.0),
        about: "How wide a petal is at its root, as a share of its widest.",
    },
    Setting {
        key: "notch",
        takes: Takes::Share(0.0, 0.5),
        about: "How deep a notched petal's notch is, as a share of its length.",
    },
    Setting {
        key: "petal_turn",
        takes: Takes::Degrees(-360.0, 360.0),
        about: "How far the petals are turned round the middle, degrees: with none, the first is straight up.",
    },
    Setting {
        key: "variation",
        takes: Takes::Share(0.0, 1.0),
        about: "How much its petals vary in length, width and where they stand: 0, all alike and evenly round.",
    },
    Setting {
        key: "seed",
        takes: Takes::Whole(0, 999),
        about: "What the variation is made from: another seed, another flower of the same kind; the same seed, the same flower.",
    },
    Setting {
        key: "mode",
        takes: Takes::Named(modes),
        about: "How its petals and leaves are sewn: auto (a satin where a petal is narrow enough for one, a fill where it's wider, a running stitch where it's too narrow for satin), outline (each one's line in a running stitch, the cloth showing inside), satin (a satin across each, from its root to its tip; one too wide or too round for it is filled, and `left_out` says so) or fill.",
    },
    Setting {
        key: "direction",
        takes: Takes::Named(directions),
        about: "Which way a fill's rows go in a petal or a leaf: along (from its root to its tip) or across (from side to side, as a satin's stitches go).",
    },
    Setting {
        key: "petal_thread",
        takes: Takes::Thread,
        about: "The petals' thread.",
    },
    Setting {
        key: "center",
        takes: Takes::Switch,
        about: "Whether it has a center.",
    },
    Setting {
        key: "center_size",
        takes: Takes::Share(0.05, 0.8),
        about: "How large its center is, as a share of the head, across both ways.",
    },
    Setting {
        key: "center_offset",
        takes: Takes::Offset(-CENTER_AWAY, CENTER_AWAY),
        about: "Where the center's middle is, from the head's, as a share of the way to the head's edge: [across, down], each from -0.5 to 0.5, so [0.2, -0.1] is a fifth of the way to the right and a tenth of the way up; [0, 0], in the middle. (In the app, the center's handle on the cloth and the Stitch panel's Offset X and Y.)",
    },
    Setting {
        key: "center_thread",
        takes: Takes::Thread,
        about: "The center's thread.",
    },
    Setting {
        key: "border",
        takes: Takes::Switch,
        about: "A line round the center (it needs `center`).",
    },
    Setting {
        key: "border_thread",
        takes: Takes::Thread,
        about: "The border's thread.",
    },
    Setting {
        key: "stem",
        takes: Takes::Switch,
        about: "Whether it has a stem, down from its head.",
    },
    Setting {
        key: "stem_length",
        takes: Takes::Length(2.0, 150.0),
        about: "How long its stem is below the head, mm.",
    },
    Setting {
        key: "stem_width",
        takes: Takes::Length(0.2, 5.0),
        about: "How wide its stem is where it meets the head, mm.",
    },
    Setting {
        key: "stem_curve",
        takes: Takes::Share(-1.0, 1.0),
        about: "How far its stem bows: -1 to the left, 1 to the right, 0 straight.",
    },
    Setting {
        key: "stem_taper",
        takes: Takes::Share(0.0, 1.0),
        about: "How much narrower its stem is at its foot, as a share.",
    },
    Setting {
        key: "stem_thread",
        takes: Takes::Thread,
        about: "The stem's thread.",
    },
    Setting {
        key: "leaves",
        takes: Takes::Switch,
        about: "Leaves on the stem, one side then the other (they need `stem`).",
    },
    Setting {
        key: "leaf_count",
        takes: Takes::Whole(1, LEAVES_MOST),
        about: "How many leaves.",
    },
    Setting {
        key: "leaf_profile",
        takes: Takes::Named(leaf_profiles),
        about: "A leaf's shape: oval or pointed.",
    },
    Setting {
        key: "leaf_length",
        takes: Takes::Length(1.0, 60.0),
        about: "How long a leaf is, mm.",
    },
    Setting {
        key: "leaf_width",
        takes: Takes::Share(0.15, 1.0),
        about: "How wide a leaf is, as a share of its length.",
    },
    Setting {
        key: "leaf_thread",
        takes: Takes::Thread,
        about: "The leaves' thread.",
    },
    Setting {
        key: "detail",
        takes: Takes::Named(details),
        about: "How much detail it's made with: auto (as its size suits: the least under 8 mm across, all of it over 40 mm, between them the usual), minimal (a few petals, regular, no notches, a center with no border), standard (petals no narrower than 1.2 mm at their widest) or detailed (no narrower than 0.9 mm).",
    },
    Setting {
        key: "optimize",
        takes: Takes::Switch,
        about: "What's under a large part sewn over it is cut back to reach only `margin` under it, and a sliver of cloth between two filled petals too narrow to show cleanly is filled. False: every part is sewn whole, as it's drawn.",
    },
    Setting {
        key: "margin",
        takes: Takes::Length(0.0, 1.0),
        about: "How far what's cut back still reaches under what's sewn over it, mm.",
    },
];

/// The setting kept under `key`, where the table names it.
pub fn setting(key: &str) -> Option<&'static Setting> {
    FLOWER.iter().find(|setting| setting.key == key)
}

/// The names a flower's settings are kept under: the table's, in its
/// order, then any other a flower as it comes is kept with. (A setting
/// kept only where it's otherwise than it comes is offered by its row
/// in the table alone.)
pub fn flower_keys() -> Vec<String> {
    let kept = serde_json::to_value(Flower::default()).unwrap_or_default();
    let kept = kept.as_object().map(|kept| kept.keys().cloned().collect::<Vec<_>>());
    let mut keys: Vec<String> = FLOWER.iter().map(|setting| setting.key.to_string()).collect();
    keys.extend((kept.unwrap_or_default().into_iter()).filter(|key| setting(key).is_none()));
    keys
}
