//! A flower, made from how it's set: the second of the smart objects
//! (see [`super::smart`]), after the eye.
//!
//! A [`Flower`] says what the flower is: its style; how large its head
//! is and where; its petals (how many, their shape, how long and how
//! wide, how much they vary); its center and the border round it; a
//! stem with leaves; how its petals are sewn; and the thread of each.
//! [`Flower::made`] makes of that the objects it's sewn as, each an
//! object like any other: a petal a satin between its two sides, a fill
//! or a running stitch; the center a fill or a satin. Nothing of what
//! it's set as is changed by the making: what's left out of a small
//! flower is there again when it's made larger.
//!
//! What's made is worked out in the flower's own frame, the middle of
//! its head at the origin, level and unflipped, its stem going down:
//!
//! 1. **Where the petals are.** Round the middle, as many as asked, the
//!    first straight up: each from its root, as far in as its length
//!    says, out to the edge of the head, shaped from root to tip by its
//!    profile and as wide at its widest as its share of the room round
//!    the head there. Variation makes each a little shorter, wider or
//!    narrower and turned, by the seed: the same seed, the same flower;
//!    none, a regular one.
//! 2. **What's sewn at this size.** By how large each thing is on the
//!    cloth: petals too many to be sewn apart are fewer, a notch too
//!    small to show isn't cut, a small flower is made regular and its
//!    center has no border; a petal too narrow for satin is a running
//!    stitch out along it and back.
//! 3. **What's under.** A petal is under the next one round, and every
//!    petal under the center: where what's over it is large, it's cut
//!    back to reach only the margin under it; under a small one it's
//!    sewn whole. The stem and the leaves stop under the head.
//! 4. **How each is sewn.** As the mode says: Outline, each petal's
//!    line where it shows; Satin, a satin across each petal from its
//!    root to its tip; Fill, a fill with its rows along the petal or
//!    across it; Auto, a satin where a petal is narrow enough for one,
//!    and a fill where it's wider.
//! 5. **In what order.** The leaves, the stem, the petals round the
//!    head, the center, its border. Each petal begins and ends at its
//!    root, so the thread runs on from one to the next under the
//!    center, which is sewn over it; and from leaf to leaf along the
//!    stem, which is sewn over it.
//!
//! Then the whole is put where the flower is: flipped, turned, moved.

use serde::{Deserialize, Serialize};

use super::color::Color;
use super::copies::Placed;
use super::design::{Carry, Object};
use super::eye::{CUT_LEAST, FEATURE, FIT, LINE_STITCH, NARROWEST, OVERLAP, SATIN_LINE, SATIN_MOST, Strand, Turned};
use super::eye::{cover, line as stroke, spooled, thick, wide_enough};
use super::stitch::{FillStitch, RunStitch, SatinStitch, Stitch};
use crate::geom::{Area, FillRule, Path, Point, Transform, polyline, pt};
use crate::stitch::columns::columns;
use crate::stitch::satin::underlay_for_width;

/// The least a flower's head is across, and the most, mm.
pub const FLOWER_LEAST: f64 = 3.0;
pub const FLOWER_MOST: f64 = 150.0;
/// The fewest petals a flower has, and the most.
pub const PETALS: (u32, u32) = (3, 48);
/// The most leaves on a stem.
pub const LEAVES_MOST: u32 = 8;
/// What a petal's length is set between by hand, in the Stitch panel and
/// by its handle on the cloth (since 0.3.16), as [`Flower::petal_length`]
/// keeps it; the center's size; how far its middle is from the head's,
/// each way, at most, as a share of the way to the head's edge; and a
/// stem's length, mm (a flower resized whole may have one up to 150).
pub const PETAL_LENGTHS: (f64, f64) = (0.2, 1.0);
pub const CENTER_SIZES: (f64, f64) = (0.05, 0.8);
pub const CENTER_AWAY: f64 = 0.5;
pub const STEM_LENGTHS: (f64, f64) = (2.0, 100.0);
/// The widest a petal is sewn as satin where Satin is asked for, mm:
/// its stitches longer than 7 mm are sewn in two (see
/// [`SatinStitch::split`]).
const SATIN_WIDEST: f64 = 9.0;
/// The widest a notched petal's strokes are sewn as satin, mm, and how much longer
/// than it's wide a petal is to be long and not round (a round one's
/// satin as wide as a satin is made at most).
const NOTCHED_SATIN_MOST: f64 = 3.5;
const ROUND_LONG: f64 = 1.5;
/// A flower under this across, mm, is made with as little detail as
/// there is (see [`FlowerDetail::Auto`]), and one over [`LARGE`] with all of
/// it.
const SMALL: f64 = 8.0;
const LARGE: f64 = 40.0;
/// How many petals a flower made with the least detail has, at most.
const MINIMAL_PETALS: u32 = 6;
/// The least a notch is deep to be cut, mm.
const NOTCH_LEAST: f64 = 0.5;
/// The least a center is across to have a border, mm; and from how wide
/// its border is a satin, not a line three times over.
const BORDER_LEAST: f64 = 3.0;
const BORDER_SATIN_FROM: f64 = 8.0;
/// How far a stem bowed all the way bows its curve's middle point aside,
/// as a share of its length.
const STEM_BOW: f64 = 0.35;
/// How far a leaf leans out from its stem, degrees.
const LEAF_LEAN: f64 = 50.0;
/// How wide a leaf is at its root, as a share of its widest.
const LEAF_ROOT: f64 = 0.2;
/// A piece of a part left this small by what's over it, mm², isn't
/// sewn.
const SCRAP: f64 = 0.3;
/// A center sewn as a dot: how far in from its edge its stitches'
/// ends are (half a thread's width, so the thread reaches its edge), mm,
/// and how many points its star has.
const DOT_IN: f64 = 0.2;
const DOT_POINTS: usize = 5;

/// The styles of flower there are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowerStyle {
    /// Narrow round-tipped petals, a dozen of them, round a yellow
    /// center.
    #[default]
    Daisy,
    /// A few pointed petals in a line, a small center.
    Wildflower,
    /// Five round petals, a small center.
    ForgetMeNot,
    /// Five broad petals with a notch at the tip.
    CherryBlossom,
    /// Many pointed petals round a large dark center with a border.
    Sunflower,
}

impl FlowerStyle {
    pub const ALL: [FlowerStyle; 5] = [
        FlowerStyle::Daisy,
        FlowerStyle::Wildflower,
        FlowerStyle::ForgetMeNot,
        FlowerStyle::CherryBlossom,
        FlowerStyle::Sunflower,
    ];

    /// How large across a head of the style is where none is said, mm.
    pub fn usual(self) -> f64 {
        match self {
            FlowerStyle::Daisy | FlowerStyle::CherryBlossom => 18.0,
            FlowerStyle::Wildflower => 12.0,
            FlowerStyle::ForgetMeNot => 10.0,
            FlowerStyle::Sunflower => 30.0,
        }
    }
}

/// The shapes a petal has, from its root to its tip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PetalProfile {
    /// Broad, with a round tip.
    Round,
    /// An ellipse's.
    #[default]
    Oval,
    /// Tapered to a point.
    Pointed,
    /// Broad, with a notch at its tip.
    Notched,
}

impl PetalProfile {
    pub const ALL: [PetalProfile; 4] = [
        PetalProfile::Round,
        PetalProfile::Oval,
        PetalProfile::Pointed,
        PetalProfile::Notched,
    ];

    fn outline(self) -> Shape {
        match self {
            PetalProfile::Round => Shape::of(0.6, 2.0, 2.0),
            PetalProfile::Oval => Shape::of(0.5, 2.0, 2.0),
            PetalProfile::Pointed => Shape::of(0.4, 1.5, 1.0),
            PetalProfile::Notched => Shape::of(0.62, 2.5, 2.0),
        }
    }
}

/// The shapes a leaf has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeafProfile {
    #[default]
    Oval,
    Pointed,
}

impl LeafProfile {
    pub const ALL: [LeafProfile; 2] = [LeafProfile::Oval, LeafProfile::Pointed];

    fn outline(self) -> Shape {
        match self {
            LeafProfile::Oval => Shape::of(0.45, 2.0, 2.0),
            LeafProfile::Pointed => Shape::of(0.4, 1.6, 1.0),
        }
    }
}

/// How a flower's petals and leaves are sewn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowerMode {
    /// A satin where a petal is narrow enough for one, a fill where
    /// it's wider, a running stitch where it's too narrow for satin.
    #[default]
    Auto,
    /// Each one's line, where it shows, in a running stitch: the cloth
    /// shows inside.
    Outline,
    /// A satin across each, from its root to its tip.
    Satin,
    /// A fill, its rows as the direction says.
    Fill,
}

impl FlowerMode {
    pub const ALL: [FlowerMode; 4] = [
        FlowerMode::Auto,
        FlowerMode::Outline,
        FlowerMode::Satin,
        FlowerMode::Fill,
    ];
}

/// Which way a fill's rows go in a petal or a leaf. (A satin's stitches
/// go across it always, the column from its root to its tip.)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PetalDirection {
    /// From its root to its tip. (Its rows are sewn from one side to
    /// the other, and it ends at a side: the thread is cut on to the
    /// next where that's far.)
    Along,
    /// From side to side, as a satin's stitches go. (Its underlay goes
    /// out to its tip and its rows come back: it ends at its root,
    /// where the thread runs on under the center.)
    #[default]
    Across,
}

impl PetalDirection {
    pub const ALL: [PetalDirection; 2] = [PetalDirection::Along, PetalDirection::Across];
}

/// How much detail a flower is made with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowerDetail {
    /// As its size suits: the least under 8 mm across, all of it over
    /// 40 mm, and between them the usual.
    #[default]
    Auto,
    /// A few petals, regular, no notches, a center with no border.
    Minimal,
    /// Petals no narrower than 1.2 mm at their widest.
    Standard,
    /// Petals no narrower than 0.9 mm at their widest.
    Detailed,
}

impl FlowerDetail {
    pub const ALL: [FlowerDetail; 4] = [
        FlowerDetail::Auto,
        FlowerDetail::Minimal,
        FlowerDetail::Standard,
        FlowerDetail::Detailed,
    ];
}

/// The parts a flower is sewn as, each an object (a leaf and a petal,
/// numbered: "petal-3").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FlowerPart {
    Leaf,
    Stem,
    Petal,
    Center,
    Border,
}

impl FlowerPart {
    pub const ALL: [FlowerPart; 5] = [
        FlowerPart::Leaf,
        FlowerPart::Stem,
        FlowerPart::Petal,
        FlowerPart::Center,
        FlowerPart::Border,
    ];

    /// What it goes by where the flower is kept: numbered after it, of
    /// a leaf and a petal.
    pub fn key(self) -> &'static str {
        match self {
            FlowerPart::Leaf => "leaf",
            FlowerPart::Stem => "stem",
            FlowerPart::Petal => "petal",
            FlowerPart::Center => "center",
            FlowerPart::Border => "border",
        }
    }

    /// What it's called where it's said in no other language.
    pub fn name(self) -> &'static str {
        match self {
            FlowerPart::Leaf => "Leaf",
            FlowerPart::Stem => "Stem",
            FlowerPart::Petal => "Petal",
            FlowerPart::Center => "Center",
            FlowerPart::Border => "Border",
        }
    }

    /// The part a key is, and its number where it has one.
    pub fn of(key: &str) -> Option<(FlowerPart, Option<u32>)> {
        let (base, number) = match key.split_once('-') {
            Some((base, number)) => (base, Some(number.parse().ok()?)),
            None => (key, None),
        };
        let part = FlowerPart::ALL.into_iter().find(|part| part.key() == base)?;
        let numbered = matches!(part, FlowerPart::Leaf | FlowerPart::Petal);
        (numbered == number.is_some()).then_some((part, number))
    }

    /// The key of the `nth` of them, counted from 1.
    fn nth(self, nth: usize) -> String {
        format!("{}-{nth}", self.key())
    }
}

/// What a part's name is where it's said in no other language: a
/// leaf's and a petal's numbered ("Petal 3").
pub fn part_name(key: &str) -> String {
    match FlowerPart::of(key) {
        Some((part, Some(number))) => format!("{} {number}", part.name()),
        Some((part, None)) => part.name().to_string(),
        None => key.to_string(),
    }
}

/// What of a flower asked for isn't made at its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FlowerLeft {
    /// A part, all of it (every leaf, with Leaf).
    Part(FlowerPart),
    /// Some of its petals: as many are made as this.
    Petals(u32),
    /// The notches at its petals' tips.
    Notches,
    /// Its variation: it's made regular.
    Variation,
    /// Satin, of petals too wide or too round for it: they're filled.
    Satin,
}

/// What a flower is sewn as, and what of it was left out for its size.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FlowerMade {
    /// Its parts, by their keys, in the order they're sewn.
    pub parts: Vec<(String, Object)>,
    /// What's asked for and isn't made at this size.
    pub left_out: Vec<FlowerLeft>,
}

impl FlowerMade {
    pub fn part(&self, key: &str) -> Option<&Object> {
        (self.parts.iter()).find_map(|(made, object)| (made == key).then_some(object))
    }

    pub fn keys(&self) -> Vec<&str> {
        self.parts.iter().map(|(key, _)| key.as_str()).collect()
    }

    fn leave_out(&mut self, left: FlowerLeft) {
        if !self.left_out.contains(&left) {
            self.left_out.push(left);
        }
    }
}

/// A flower, as it's set. Lengths are millimetres; shares are 0 to 1.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Flower {
    pub style: FlowerStyle,
    /// The middle of its head, on the cloth.
    pub at: Point,
    /// How wide its head is and how tall, from the tip of one petal to
    /// the tip of the one across from it. (A stem and leaves go out
    /// from it, and aren't counted.)
    pub width: f64,
    pub height: f64,
    /// How far it's turned, degrees, the way a clock's hands go.
    pub turn: f64,
    /// Turned over left to right, and top to bottom.
    pub flip: bool,
    pub flop: bool,
    /// How many petals.
    pub petals: u32,
    pub profile: PetalProfile,
    /// How far in from the head's edge a petal begins, as a share of
    /// how far its edge is from the middle: 1, from the middle.
    pub petal_length: f64,
    /// How wide a petal is at its widest, as a share of the room each
    /// has round the head there: 1, side by side; more, one over the
    /// next.
    pub petal_width: f64,
    /// How wide a petal is at its root, as a share of its widest.
    pub root_width: f64,
    /// How deep a notched petal's notch is, as a share of its length.
    pub notch: f64,
    /// How far the petals are turned round the middle, degrees: with
    /// none, the first is straight up.
    pub petal_turn: f64,
    /// How much its petals vary in length, width and where they stand:
    /// none, all alike and evenly round.
    pub variation: f64,
    /// What the variation is made from: the same seed, the same flower.
    pub seed: u32,
    pub mode: FlowerMode,
    pub direction: PetalDirection,
    pub petal_thread: Strand,
    /// The center: whether it has one, how large, as a share of the
    /// head (across both ways), and its thread.
    pub center: bool,
    pub center_size: f64,
    /// Where the center's middle is (since 0.3.16): from the head's, as a
    /// share of the way to the head's edge, across and down; none, in the
    /// middle. At most [`CENTER_AWAY`] each way. (Kept in a file only
    /// where it's off the middle: a flower set as one of 0.3.15 is kept
    /// as it was.)
    #[serde(skip_serializing_if = "in_the_middle")]
    pub center_offset: Point,
    pub center_thread: Strand,
    /// A line round the center, and its thread.
    pub border: bool,
    pub border_thread: Strand,
    /// The stem: whether it has one, how long below the head, how wide
    /// where it meets it, how far it bows (-1 to 1, to the left and to
    /// the right), how much narrower it is at its foot (a share), and
    /// its thread.
    pub stem: bool,
    pub stem_length: f64,
    pub stem_width: f64,
    pub stem_curve: f64,
    pub stem_taper: f64,
    pub stem_thread: Strand,
    /// Leaves on the stem, one side then the other: whether it has
    /// them, how many, their shape, how long, how wide as a share of
    /// that, and their thread.
    pub leaves: bool,
    pub leaf_count: u32,
    pub leaf_profile: LeafProfile,
    pub leaf_length: f64,
    pub leaf_width: f64,
    pub leaf_thread: Strand,
    pub detail: FlowerDetail,
    /// Whether what's under a large part sewn over it is cut back, to
    /// reach only `margin` under it, and a sliver of cloth between two
    /// filled petals too narrow to show cleanly is filled; off, every
    /// part is sewn whole, as it's drawn.
    pub optimize: bool,
    pub margin: f64,
}

impl Default for Flower {
    fn default() -> Self {
        Flower::of(FlowerStyle::Daisy)
    }
}

/// A petal's or a leaf's shape from its root to its tip: where it's
/// widest (a share of its length), and how its tip is rounded: past its
/// widest, it's `(1 - s^power)^(1/round)` as wide as there, `s` from 0
/// at its widest to 1 at its tip (round 1: a point).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shape {
    widest: f64,
    power: f64,
    round: f64,
}

impl Shape {
    const fn of(widest: f64, power: f64, round: f64) -> Shape {
        Shape { widest, power, round }
    }

    /// How wide it is `t` of the way from its root to its tip, as a
    /// share of its widest, where it's `root` as wide at its root.
    fn swell(self, t: f64, root: f64) -> f64 {
        if t <= self.widest {
            root + (1.0 - root) * (std::f64::consts::FRAC_PI_2 * t / self.widest).sin()
        } else {
            let s = ((t - self.widest) / (1.0 - self.widest)).clamp(0.0, 1.0);
            (1.0 - s.powf(self.power)).max(0.0).powf(1.0 / self.round)
        }
    }
}

/// Whether a center's middle is the head's.
fn in_the_middle(offset: &Point) -> bool {
    *offset == Point::ZERO
}

/// A thread of a color, as `0xRRGGBB`.
fn thread(rgb: u32) -> Strand {
    Strand::of(Color::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8))
}

impl Flower {
    /// A flower of a style as it comes: at the middle of the cloth, the
    /// style's usual size, in the style's threads.
    pub fn of(style: FlowerStyle) -> Flower {
        let across = style.usual();
        let green = thread(0x8FA77F);
        let base = Flower {
            style,
            at: Point::ZERO,
            width: across,
            height: across,
            turn: 0.0,
            flip: false,
            flop: false,
            petals: 12,
            profile: PetalProfile::Oval,
            petal_length: 0.8,
            petal_width: 0.8,
            root_width: 0.35,
            notch: 0.0,
            petal_turn: 0.0,
            variation: 0.1,
            seed: 1,
            mode: FlowerMode::Auto,
            direction: PetalDirection::Across,
            petal_thread: thread(0xFFFFFF),
            center: true,
            center_size: 0.25,
            center_offset: Point::ZERO,
            center_thread: thread(0xE8B92F),
            border: false,
            border_thread: thread(0xB9851A),
            stem: false,
            stem_length: 25.0,
            stem_width: 0.8,
            stem_curve: 0.2,
            stem_taper: 0.3,
            stem_thread: green.clone(),
            leaves: false,
            leaf_count: 2,
            leaf_profile: LeafProfile::Oval,
            leaf_length: 8.0,
            leaf_width: 0.45,
            leaf_thread: green,
            detail: FlowerDetail::Auto,
            optimize: true,
            margin: OVERLAP,
        };
        let colored = match style {
            FlowerStyle::Daisy => FlowerPalette::ClassicWildflower.on(&base),
            FlowerStyle::Wildflower => FlowerPalette::LavenderGarden.on(&base),
            FlowerStyle::ForgetMeNot => colored(&base, [0x7FA7DD, 0xF2D04B, 0xC79A1E, 0x8FA77F]),
            FlowerStyle::CherryBlossom => colored(&base, [0xF5B8C9, 0xC8467A, 0x8E2A55, 0x8FA77F]),
            FlowerStyle::Sunflower => colored(&base, [0xF2B300, 0x5C3A1D, 0x38220F, 0x6F7E36]),
        };
        colored.styled(style)
    }

    /// The flower in another style: where it is and as large, in its
    /// own threads, with its stem and leaves, and with its petals and
    /// its center as the style has them.
    pub fn styled(&self, style: FlowerStyle) -> Flower {
        let mut flower = Flower { style, ..self.clone() };
        flower.petal_turn = 0.0;
        flower.direction = PetalDirection::Across;
        flower.notch = 0.0;
        // (Its center in the middle, as every style has it.)
        flower.center_offset = Point::ZERO;
        let petals = |flower: &mut Flower, count: u32, profile: PetalProfile, length: f64, width: f64, root: f64| {
            (flower.petals, flower.profile) = (count, profile);
            (flower.petal_length, flower.petal_width, flower.root_width) = (length, width, root);
        };
        match style {
            FlowerStyle::Daisy => {
                petals(&mut flower, 12, PetalProfile::Oval, 0.78, 0.75, 0.35);
                (flower.variation, flower.mode) = (0.08, FlowerMode::Auto);
                (flower.center, flower.center_size, flower.border) = (true, 0.26, false);
            }
            FlowerStyle::Wildflower => {
                petals(&mut flower, 6, PetalProfile::Pointed, 0.85, 0.85, 0.3);
                (flower.variation, flower.mode) = (0.25, FlowerMode::Outline);
                (flower.center, flower.center_size, flower.border) = (true, 0.2, false);
            }
            FlowerStyle::ForgetMeNot => {
                petals(&mut flower, 5, PetalProfile::Round, 0.8, 1.0, 0.4);
                (flower.variation, flower.mode) = (0.04, FlowerMode::Auto);
                (flower.center, flower.center_size, flower.border) = (true, 0.24, false);
            }
            FlowerStyle::CherryBlossom => {
                petals(&mut flower, 5, PetalProfile::Notched, 0.82, 1.0, 0.3);
                flower.notch = 0.16;
                (flower.variation, flower.mode) = (0.06, FlowerMode::Auto);
                (flower.center, flower.center_size, flower.border) = (true, 0.2, false);
            }
            FlowerStyle::Sunflower => {
                petals(&mut flower, 18, PetalProfile::Pointed, 0.6, 0.95, 0.45);
                (flower.variation, flower.mode) = (0.1, FlowerMode::Auto);
                (flower.center, flower.center_size, flower.border) = (true, 0.45, true);
            }
        }
        flower
    }

    /// The flower a style comes as, in a box of the cloth: the head as
    /// large as it's drawn out.
    pub fn in_box(style: FlowerStyle, at: Point, width: f64, height: f64) -> Flower {
        Flower {
            at,
            width,
            height,
            ..Flower::of(style)
        }
        .sound()
    }

    /// The flower with everything it's set as within what it can be.
    pub fn sound(&self) -> Flower {
        let within = |value: f64, least: f64, most: f64, usual: f64| {
            if value.is_finite() {
                value.clamp(least, most)
            } else {
                usual
            }
        };
        let mut flower = self.clone();
        if !flower.at.is_finite() {
            flower.at = Point::ZERO;
        }
        let usual = flower.style.usual();
        flower.width = within(flower.width, FLOWER_LEAST, FLOWER_MOST, usual);
        flower.height = within(flower.height, FLOWER_LEAST, FLOWER_MOST, usual);
        flower.turn = within(flower.turn, -360.0, 360.0, 0.0);
        flower.petals = flower.petals.clamp(PETALS.0, PETALS.1);
        let (shortest, longest) = PETAL_LENGTHS;
        flower.petal_length = within(flower.petal_length, shortest, longest, 0.8);
        flower.petal_width = within(flower.petal_width, 0.2, 2.0, 0.8);
        flower.root_width = within(flower.root_width, 0.05, 1.0, 0.35);
        flower.notch = within(flower.notch, 0.0, 0.5, 0.0);
        flower.petal_turn = within(flower.petal_turn, -360.0, 360.0, 0.0);
        flower.variation = within(flower.variation, 0.0, 1.0, 0.0);
        let (smallest, largest) = CENTER_SIZES;
        flower.center_size = within(flower.center_size, smallest, largest, 0.25);
        let away = |share: f64| within(share, -CENTER_AWAY, CENTER_AWAY, 0.0);
        flower.center_offset = pt(away(flower.center_offset.x), away(flower.center_offset.y));
        flower.stem_length = within(flower.stem_length, 2.0, 150.0, 25.0);
        flower.stem_width = within(flower.stem_width, 0.2, 5.0, 0.8);
        flower.stem_curve = within(flower.stem_curve, -1.0, 1.0, 0.0);
        flower.stem_taper = within(flower.stem_taper, 0.0, 1.0, 0.3);
        flower.leaf_count = flower.leaf_count.clamp(1, LEAVES_MOST);
        flower.leaf_length = within(flower.leaf_length, 1.0, 60.0, 8.0);
        flower.leaf_width = within(flower.leaf_width, 0.15, 1.0, 0.45);
        flower.margin = within(flower.margin, 0.0, 1.0, OVERLAP);
        flower
    }

    /// What takes the flower's own frame (the middle of its head at the
    /// origin, level, unflipped, its stem down) to where it is on the
    /// cloth.
    pub fn frame(&self) -> Transform {
        let over = |flipped: bool| if flipped { -1.0 } else { 1.0 };
        Transform::scale(over(self.flip), over(self.flop))
            .then(Transform::rotate(self.turn.to_radians()))
            .then(Transform::translate(self.at))
    }

    /// The flower moved, turned, flipped or resized by `by`: the same
    /// flower there, its head as large as that makes it across and
    /// down, its stem as long, and its stem and leaves as much larger
    /// as it is on the average.
    pub fn transformed(&self, by: Transform) -> Flower {
        let Some(there) = Turned::by(self.frame().then(by), self.turn, self.flip) else {
            return self.clone();
        };
        let mut flower = self.clone();
        flower.at = there.at;
        flower.width = self.width * there.wider;
        flower.height = self.height * there.taller;
        let mean = (there.wider * there.taller).sqrt();
        flower.stem_length = self.stem_length * there.taller;
        flower.stem_width = self.stem_width * mean;
        flower.leaf_length = self.leaf_length * mean;
        (flower.turn, flower.flip, flower.flop) = (there.turn, there.flip, there.flop);
        flower.sound()
    }

    /// Its head on the cloth: the edge its petals reach to.
    pub fn head(&self) -> Path {
        let flower = self.sound();
        Path::ellipse(Point::ZERO, flower.width / 2.0, flower.height / 2.0).transformed(flower.frame())
    }

    /// The objects the flower is sewn as, where it is on the cloth, in
    /// the order they're sewn, and what was left out for its size.
    pub fn made(&self) -> FlowerMade {
        let flower = self.sound();
        let mut made = FlowerMade::default();
        flower.make(&mut made);
        let frame = flower.frame();
        for (_, object) in &mut made.parts {
            object.transform(frame);
            // (How far the flower is turned is how far each part is;
            // and none has been moved since it was made.)
            object.angle = flower.turn;
            object.placed = Placed::default();
        }
        made
    }

    /// Its parts, in its own frame, in the order they're sewn.
    fn make(&self, made: &mut FlowerMade) {
        let level = self.level();
        let minimal = level == FlowerDetail::Minimal;
        let (a, b) = (self.width / 2.0, self.height / 2.0);
        let petals = self.petals_made(level, made);
        // The center, where it's large enough to sew; its border, where
        // it's large enough to have one. (Where it's moved to.)
        let radii = (self.center_size * a, self.center_size * b);
        let across = 2.0 * radii.0.min(radii.1);
        let middle = self.center_middle();
        let center = (self.center && across >= FEATURE).then(|| oval(middle, radii));
        if self.center && center.is_none() {
            made.leave_out(FlowerLeft::Part(FlowerPart::Center));
        }
        let bordered = center.is_some() && self.border && !minimal && across >= BORDER_LEAST;
        if self.center && self.border && !bordered {
            made.leave_out(FlowerLeft::Part(FlowerPart::Border));
        }
        let border_wide = if across >= BORDER_SATIN_FROM { 1.0 } else { 0.6 };
        // The head: its petals, whole, and its center.
        let head = (petals.iter()).fold(center.clone().unwrap_or_else(Area::empty), |head, petal| {
            head.union(&petal.area)
        });

        // 1. The leaves, and 2. the stem.
        self.make_stem(&head, made);

        // 3. The petals round the head, each under the next and all of
        // them under the center: cut back where what's over is large,
        // and as a line hidden where anything is.
        let outlined = self.mode == FlowerMode::Outline;
        let n = petals.len();
        let large = |area: &Area| outlined || thick(area, CUT_LEAST);
        let mut round: Vec<(usize, Sewn)> = Vec::new();
        for (k, petal) in petals.iter().enumerate() {
            let over = self.optimize.then(|| {
                let mut over = center
                    .clone()
                    .filter(|center| large(center))
                    .unwrap_or_else(Area::empty);
                for step in 1..=(n - 1) / 2 {
                    let next = &petals[(k + step) % n].area;
                    if next.bounds().intersects(&petal.area.bounds()) && large(next) {
                        over = over.union(next);
                    }
                }
                over
            });
            let next = &petals[(k + 1) % n];
            // (Next to it, the next petal and the center.)
            let beside = (self.optimize && n > 1).then_some((&next.area, center.as_ref()));
            if let Some(sewn) = self.blade_sewn(petal, over.as_ref(), beside, &self.petal_thread, next.root) {
                round.push((k, sewn));
            }
        }
        // The thread runs on from each to the next where the way between
        // is under the center, sewn over it, or on the petals, in their
        // own thread (the ends of each one's root on its edge), and
        // nowhere on the cloth.
        let center_over = (center.as_ref()).map(|center| match outlined {
            true => center.offset(0.15),
            false => center.clone(),
        });
        let hidden = (round.iter())
            .filter_map(|(_, sewn)| sewn.object.covered().map(|petal| petal.offset(0.05)))
            .chain(center_over)
            .fold(Area::empty(), |all, over| all.union(&over));
        // (A fill begins where it can best end at its root, wherever
        // that is in it: the thread's run to its root, and on over it.)
        for i in 1..round.len() {
            let from = round[i].1.from;
            if (round[i - 1].1.to.iter()).all(|to| hidden.contains_segment(*to, from, 0.2)) {
                round[i - 1].1.object.carry_after = Some(match round[i].1.object.stitch {
                    Stitch::Fill(_) => Carry::Along(vec![from]),
                    _ => Carry::Run,
                });
            }
        }
        let filled = |sewn: &Sewn| matches!(sewn.object.stitch, Stitch::Fill(_));
        if self.mode == FlowerMode::Satin && round.iter().any(|(_, sewn)| filled(sewn)) {
            made.leave_out(FlowerLeft::Satin);
        }
        for (k, sewn) in round {
            made.parts.push((FlowerPart::Petal.nth(k + 1), sewn.object));
        }

        // 4. The center, over the petals' roots: within its border where
        // that's a satin, to reach a little way under it.
        if let Some(center) = &center {
            let within = match bordered && border_wide >= SATIN_LINE {
                true => center.offset(-(border_wide / 2.0 - OVERLAP)),
                false => center.clone(),
            };
            if let Some(object) =
                cover(&within, &self.center_thread, 45.0).map(|object| dot(object, &within, &self.center_thread))
            {
                made.parts.push((FlowerPart::Center.key().to_string(), object));
            }
        }
        // 5. Its border.
        if bordered {
            let edge = Path::ellipse(middle, radii.0, radii.1);
            let object = stroke(edge, border_wide, &self.border_thread);
            made.parts.push((FlowerPart::Border.key().to_string(), object));
        }
    }

    /// The petals there's room for at this size, round the head, in its
    /// own frame: the first straight up, and the rest round the way a
    /// clock's hands go.
    fn petals_made(&self, level: FlowerDetail, made: &mut FlowerMade) -> Vec<Blade> {
        use std::f64::consts::TAU;
        let (a, b) = (self.width / 2.0, self.height / 2.0);
        let minimal = level == FlowerDetail::Minimal;
        let varied = self.varied(level);
        if minimal && self.variation > 0.0 {
            made.leave_out(FlowerLeft::Variation);
        }
        let shape = self.profile.outline();
        let reach = a.min(b);
        let count = self.petal_count(level);
        if count < self.petals {
            made.leave_out(FlowerLeft::Petals(count));
        }
        // A notch, where it's deep enough to show.
        let notched = self.profile == PetalProfile::Notched && self.notch > 0.0;
        let deep_enough = self.notch * reach * self.petal_length >= NOTCH_LEAST;
        let notch = if notched && !minimal && deep_enough {
            self.notch
        } else {
            0.0
        };
        if notched && notch == 0.0 {
            made.leave_out(FlowerLeft::Notches);
        }
        let step = TAU / f64::from(count);
        (0..count)
            .map(|k| {
                let (way, edge) = self.petal_way(k, count, varied);
                let [shorter, wider] = [1, 2].map(|which| noise(self.seed, k, which));
                // From as far in as its length says out to the head's
                // edge (a little short of it, varied).
                let from = edge * (1.0 - self.petal_length);
                let tip = edge * (1.0 - varied * 0.2 * shorter);
                let long = (tip - from).max(0.1);
                let room = step * (from + shape.widest * long);
                let wide = (self.petal_width * room * (1.0 + varied * 0.3 * (2.0 * wider - 1.0))).min(1.3 * long);
                Blade::new(way * from, way, long, wide, self.root_width, shape, notch)
            })
            .collect()
    }

    /// How much its petals vary with this much detail: not at all, with
    /// the least.
    fn varied(&self, level: FlowerDetail) -> f64 {
        match level {
            FlowerDetail::Minimal => 0.0,
            _ => self.variation,
        }
    }

    /// How many petals it's made with at this much detail: as many as
    /// there's room round the head for, at their widest, each with as much
    /// room as a petal is sewn in with this much detail. (However narrow
    /// they're asked to be: a petal too narrow for satin is a line.)
    fn petal_count(&self, level: FlowerDetail) -> u32 {
        use std::f64::consts::TAU;
        let shape = self.profile.outline();
        let least = match level {
            FlowerDetail::Minimal => 1.6,
            FlowerDetail::Detailed => 0.9,
            _ => 1.2,
        };
        let reach = (self.width / 2.0).min(self.height / 2.0);
        let widest = reach * (1.0 - self.petal_length * (1.0 - shape.widest));
        let room = TAU * widest;
        let count = self.petals.min((room / least).floor().max(f64::from(PETALS.0)) as u32);
        match level {
            FlowerDetail::Minimal => count.min(MINIMAL_PETALS),
            _ => count,
        }
    }

    /// Which way the `k`th of `count` petals goes from the head's middle,
    /// in its own frame, `varied` as much as it is; and how far the head's
    /// edge is that way.
    fn petal_way(&self, k: u32, count: u32, varied: f64) -> (Point, f64) {
        use std::f64::consts::{FRAC_PI_2, TAU};
        let (a, b) = (self.width / 2.0, self.height / 2.0);
        let step = TAU / f64::from(count);
        let turned = noise(self.seed, k, 0);
        let angle = -FRAC_PI_2
            + self.petal_turn.to_radians()
            + step * f64::from(k)
            + varied * 0.3 * step * (2.0 * turned - 1.0);
        let way = Point::from_angle(angle);
        let edge = 1.0 / ((way.x / a).powi(2) + (way.y / b).powi(2)).sqrt();
        (way, edge)
    }

    /// The first petal it's made with, as [`Flower::petal_way`] says it.
    fn first_petal(&self) -> (Point, f64) {
        let level = self.level();
        self.petal_way(0, self.petal_count(level), self.varied(level))
    }

    /// Where the center's middle is, in its own frame.
    fn center_middle(&self) -> Point {
        let (a, b) = (self.width / 2.0, self.height / 2.0);
        pt(self.center_offset.x * a, self.center_offset.y * b)
    }

    /// Half way down the stem from the head's edge, in its own frame: how
    /// far down that is, and how far its middle line is to the right
    /// there where it bows all the way (it's as far as it bows). The stem
    /// is a curve from its foot through `bow` to the head's middle (see
    /// [`Flower::stem_line`]): `t` of the way along it, it's `(1 - t)` of
    /// the way down to its foot, and `2t(1 - t)` of `bow` across.
    fn stem_middle(&self) -> (f64, f64) {
        let (b, long) = (self.height / 2.0, self.stem_length);
        let down = b + long / 2.0;
        let t = 1.0 - down / (b + long);
        (down, 2.0 * t * (1.0 - t) * STEM_BOW * long)
    }

    /// A petal or a leaf sewn as the mode asks and its size allows, in
    /// its thread, beginning and ending at its root; a line round it
    /// ending toward `toward`. `over`: what's sewn over it, that it's cut
    /// back under, to reach the margin under it (a line, to where it
    /// meets it). `beside`: the petal next round and the center, where a
    /// sliver of cloth between it and them too narrow to show cleanly is
    /// filled, where it's a fill. None, where nothing of it shows.
    fn blade_sewn(
        &self,
        blade: &Blade,
        over: Option<&Area>,
        beside: Option<(&Area, Option<&Area>)>,
        thread: &Strand,
        toward: Point,
    ) -> Option<Sewn> {
        let over = over.filter(|over| !over.is_empty());
        let toward_middle = blade.root - blade.way;
        if self.mode == FlowerMode::Outline {
            return outline_sewn(blade, over, thread, toward);
        }
        let under = over.map(|over| match self.margin > 0.0 {
            true => over.offset(-self.margin),
            false => over.clone(),
        });
        // What shows of it: its sections across it, root to tip.
        let sections = shown_sections(&blade.sections, under.as_ref());
        let shown = match &under {
            Some(under) => without_scraps(blade.area.difference(under)),
            None => blade.area.clone(),
        };
        if sections.len() < 2 || shown.is_empty() {
            return None;
        }
        // (Its root: of where it comes out from under, the end nearest
        // the middle of the flower, or of the stem.)
        let root = match sections[0].0.distance(toward_middle) < sections[0].1.distance(toward_middle) {
            true => sections[0].0,
            false => sections[0].1,
        };
        let middles: Vec<Point> = sections.iter().map(|(l, r)| l.midpoint(*r)).collect();
        let widest = (sections.iter()).map(|(l, r)| l.distance(*r)).fold(0.0, f64::max);
        let mean = shown.area() / polyline::length(&middles).max(1e-6);
        // (A round end of a satin, and a notch, piles its stitches up:
        // the wider, the more.)
        let round = polyline::length(&middles) < ROUND_LONG * widest;
        let most = match self.mode {
            _ if blade.notched => NOTCHED_SATIN_MOST,
            FlowerMode::Satin if !round => SATIN_WIDEST,
            _ => SATIN_MOST,
        };
        let along = blade.way.angle().to_degrees();
        let angle = match self.direction {
            PetalDirection::Along => along,
            PetalDirection::Across => along + 90.0,
        };
        // A fill reaches over a sliver of cloth between it and the next
        // petal, as narrow as a gap that looks a mistake.
        let filled = || {
            let slivers = beside.map(|(next, center)| {
                let all = blade.area.union(&match center {
                    Some(center) => next.union(center),
                    None => next.clone(),
                });
                let between = slivers(&blade.area, next, center);
                // Reaching under what's round it as far as it's cut
                // back to.
                let reach = (between.offset(self.margin.max(0.1))).intersection(&all.union(&between));
                match &under {
                    Some(under) => reach.difference(under),
                    None => reach,
                }
            });
            match slivers.filter(|slivers| !slivers.is_empty()) {
                Some(slivers) => filled(&without_scraps(shown.union(&slivers)), thread, angle),
                None => filled(&shown, thread, angle),
            }
        };
        let spine = || spine(&middles, thread);
        // (A fill, where it's wide enough to be sewn well as one.)
        let fill = || Some(filled()).filter(fills_well);
        let rails = || rails_satin(&sections, thread, widest).unwrap_or_else(spine);
        let mut object = match self.mode {
            // (Too narrow for a fill: as Auto has it.)
            FlowerMode::Fill if let Some(fill) = fill() => fill,
            _ if mean < NARROWEST => spine(),
            // A notched petal: satin along the strokes the engine finds
            // in it, where they're narrow enough; a fill, where it's wide
            // enough for one; and between them a satin across it as if
            // it had no notch.
            _ if blade.notched => auto_satin(&shown, thread, most).or_else(fill).unwrap_or_else(rails),
            _ if widest > most => filled(),
            // (Too narrow on the average for satin, as a satin's sides
            // have it: a line.)
            _ => rails(),
        };
        (object.start, object.end) = (Some(root), Some(root));
        Some(Sewn {
            object,
            from: root,
            to: [sections[0].0, sections[0].1],
        })
    }

    /// The leaves and the stem, sewn first: the leaves from the top
    /// down, the thread run on from each to the next along the stem and
    /// from the last down to its foot; then the stem, from its foot up
    /// under the head (a satin, there and back).
    fn make_stem(&self, head: &Area, made: &mut FlowerMade) {
        if !self.stem {
            return;
        }
        let Some(middle) = self.stem_line(head) else {
            made.leave_out(FlowerLeft::Part(FlowerPart::Stem));
            if self.leaves {
                made.leave_out(FlowerLeft::Part(FlowerPart::Leaf));
            }
            return;
        };
        let measured = polyline::Measured::new(&middle);
        let long = measured.length();
        if self.leaves {
            let count = self.leaf_count;
            let mut sewn: Vec<(usize, Object, f64)> = Vec::new();
            for k in 0..count {
                // Down the stem from under the head, one side then the
                // other, leaning up and out.
                let from_top = long * (0.3 + 0.55 * (f64::from(k) + 0.5) / f64::from(count));
                let along = long - from_top;
                let base = measured.at(along);
                let up = measured.tangent(along);
                let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                let way = up.rotated(side * LEAF_LEAN.to_radians());
                let wide = self.leaf_length * self.leaf_width;
                let leaf = Blade::new(
                    base,
                    way,
                    self.leaf_length,
                    wide,
                    LEAF_ROOT,
                    self.leaf_profile.outline(),
                    0.0,
                );
                let over = (self.optimize && head.bounds().intersects(&leaf.area.bounds())).then_some(head);
                if let Some(mut leaf) = self.blade_sewn(&leaf, over, None, &self.leaf_thread, base) {
                    (leaf.object.start, leaf.object.end) = (Some(base), Some(base));
                    sewn.push((k as usize, leaf.object, along));
                }
            }
            if sewn.is_empty() {
                made.leave_out(FlowerLeft::Part(FlowerPart::Leaf));
            }
            let last = sewn.len();
            for i in 0..last {
                let to = if i + 1 < last { sewn[i + 1].2 } else { 0.0 };
                sewn[i].1.carry_after = Some(Carry::Along(measured.slice(sewn[i].2, to)));
            }
            for (k, object, _) in sewn {
                made.parts.push((FlowerPart::Leaf.nth(k + 1), object));
            }
        }
        made.parts
            .push((FlowerPart::Stem.key().to_string(), self.stem_sewn(&middle)));
    }

    /// The stem's middle line, from its foot up to where it goes under
    /// the head (the margin under it): or, sewn whole, up to the middle
    /// of the head. None, where too little of it shows to sew.
    fn stem_line(&self, head: &Area) -> Option<Vec<Point>> {
        let b = self.height / 2.0;
        let foot = pt(0.0, b + self.stem_length);
        let bow = pt(self.stem_curve * self.stem_length * STEM_BOW, foot.y / 2.0);
        let on = |t: f64| foot.lerp(bow, t).lerp(bow.lerp(Point::ZERO, t), t);
        let steps = (foot.y / 0.5).ceil().clamp(16.0, 400.0) as usize;
        let under = self.optimize.then(|| match self.margin > 0.0 {
            true => head.offset(-self.margin),
            false => head.clone(),
        });
        let mut line = vec![foot];
        for i in 1..=steps {
            let t = i as f64 / steps as f64;
            if let Some(under) = &under
                && under.contains(on(t))
            {
                // Where it goes under, to a hair.
                let (mut out, mut inside) = ((i - 1) as f64 / steps as f64, t);
                for _ in 0..20 {
                    let half = (out + inside) / 2.0;
                    if under.contains(on(half)) {
                        inside = half;
                    } else {
                        out = half;
                    }
                }
                line.push(on(out));
                break;
            }
            line.push(on(t));
        }
        (polyline::length(&line) >= FEATURE).then_some(line)
    }

    /// The stem sewn along its middle line: a satin narrower toward its
    /// foot, where it's wide enough for one on the average; a line, where
    /// it isn't (or it's all lines). From its foot.
    fn stem_sewn(&self, middle: &[Point]) -> Object {
        let thread = &self.stem_thread;
        let wide = self.stem_width;
        let measured = polyline::Measured::new(middle);
        let long = measured.length().max(1e-6);
        let tapered = (self.mode != FlowerMode::Outline && wide * (1.0 - self.stem_taper / 2.0) >= NARROWEST)
            .then(|| {
                let side = |way: f64| -> Vec<Point> {
                    (0..middle.len())
                        .map(|i| {
                            let along = measured.along(i);
                            let half = wide * (1.0 - self.stem_taper * (1.0 - along / long)) / 2.0;
                            middle[i] + measured.tangent(along).perp() * (way * half)
                        })
                        .collect()
                };
                Some(Path {
                    subpaths: vec![FIT.line(&side(1.0), false)?, FIT.line(&side(-1.0), false)?],
                })
            })
            .flatten()
            .filter(wide_enough);
        let mut object = match tapered {
            Some(sides) => spooled(
                Object::new(sides, Stitch::Satin(SatinStitch::between_rails()), thread.color),
                thread,
            ),
            None => stroke(Path::polyline(middle, false), wide, thread),
        };
        // A satin up it on its underlay and back down: begun and ended
        // at its foot, where the thread's brought to it. A line, up.
        let foot = middle.first().copied();
        object.start = foot;
        object.end = match &mut object.stitch {
            Stitch::Satin(satin) => {
                satin.underlay = Some(underlay_for_width(wide, 0.0));
                foot
            }
            _ => middle.last().copied(),
        };
        object
    }

    /// The detail it's made with, its size saying where it's left to.
    fn level(&self) -> FlowerDetail {
        match self.detail {
            FlowerDetail::Auto => {
                let across = self.width.min(self.height);
                if across < SMALL {
                    FlowerDetail::Minimal
                } else if across > LARGE {
                    FlowerDetail::Detailed
                } else {
                    FlowerDetail::Standard
                }
            }
            chosen => chosen,
        }
    }
}

/// The handles a flower has on the cloth while it's picked (since 0.3.16,
/// the user's specification: "Canvas handles may include head size,
/// centre radius/position, stem endpoint, stem curve and petal length"):
/// each sets one thing the flower is set as, and nothing else, as far as
/// it's taken, within what the Stitch panel sets it between.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FlowerHandle {
    /// On the head's edge, up and right of its middle: how large the
    /// head is, about its middle, as it's proportioned.
    Head,
    /// Where the first petal begins, along it: how long the petals are,
    /// how far in from the head's edge they begin. (Their tips are the
    /// head's edge, which [`FlowerHandle::Head`] sets.)
    Petal,
    /// On the center's edge, across its middle from where the first petal
    /// begins: how large the center is.
    CenterSize,
    /// The center's middle: where it is in the head.
    CenterAt,
    /// The stem's foot, along the line down from the head: how long the
    /// stem is.
    StemEnd,
    /// Half way down the stem from the head's edge, across it: how far it
    /// bows, and which way.
    StemCurve,
}

impl FlowerHandle {
    pub const ALL: [FlowerHandle; 6] = [
        FlowerHandle::Head,
        FlowerHandle::StemEnd,
        FlowerHandle::StemCurve,
        FlowerHandle::Petal,
        FlowerHandle::CenterSize,
        FlowerHandle::CenterAt,
    ];
}

impl Flower {
    /// Its handles on the cloth, each where it is: those of a stem with
    /// one, and of a center with one. In the order they're given room
    /// where they'd crowd each other, from the outside in: the head's, the
    /// stem's, the petals', the center's size and where it is.
    pub fn handles(&self) -> Vec<(FlowerHandle, Point)> {
        let flower = self.sound();
        let frame = flower.frame();
        (FlowerHandle::ALL.into_iter())
            .filter(|handle| flower.has(*handle))
            .map(|handle| (handle, frame.apply(flower.handle_here(handle))))
            .collect()
    }

    /// Where a handle can be taken on the cloth: the line it goes along,
    /// from where it sets the least to where it sets the most; the
    /// center's middle, the four corners of the box it's held in.
    /// Nothing, of a handle it hasn't.
    pub fn handle_reach(&self, handle: FlowerHandle) -> Vec<Point> {
        let flower = self.sound();
        if !flower.has(handle) {
            return Vec::new();
        }
        let (a, b) = (flower.width / 2.0, flower.height / 2.0);
        let own = match handle {
            FlowerHandle::Head => {
                let (least, most) = flower.head_scales();
                let here = flower.handle_here(handle);
                vec![here * least, here * most]
            }
            FlowerHandle::Petal => {
                let (way, edge) = flower.first_petal();
                let (shortest, longest) = PETAL_LENGTHS;
                vec![way * (edge * (1.0 - shortest)), way * (edge * (1.0 - longest))]
            }
            FlowerHandle::CenterSize => {
                let ((way, edge), middle) = (flower.first_petal(), flower.center_middle());
                let (smallest, largest) = CENTER_SIZES;
                vec![middle - way * (edge * smallest), middle - way * (edge * largest)]
            }
            FlowerHandle::CenterAt => {
                let (x, y) = (a * CENTER_AWAY, b * CENTER_AWAY);
                vec![pt(-x, -y), pt(x, -y), pt(x, y), pt(-x, y)]
            }
            FlowerHandle::StemEnd => {
                let (shortest, longest) = STEM_LENGTHS;
                vec![pt(0.0, b + shortest), pt(0.0, b + longest)]
            }
            FlowerHandle::StemCurve => {
                let (down, bow) = flower.stem_middle();
                vec![pt(-bow, down), pt(bow, down)]
            }
        };
        let frame = flower.frame();
        own.into_iter().map(|p| frame.apply(p)).collect()
    }

    /// The flower with a handle taken to `to` on the cloth: what the
    /// handle sets, set as far as it's gone along its line (the center's
    /// middle, where it's taken), within what the Stitch panel sets it
    /// between; all else as it is. As it is, for a handle it hasn't or a
    /// place that's none.
    pub fn handled(&self, handle: FlowerHandle, to: Point) -> Flower {
        let flower = self.sound();
        let here = flower.frame().inverse().map(|back| back.apply(to));
        let Some(to) = here.filter(|to| to.is_finite() && flower.has(handle)) else {
            return self.clone();
        };
        let (a, b) = (flower.width / 2.0, flower.height / 2.0);
        let mut set = flower.clone();
        match handle {
            FlowerHandle::Head => {
                let here = flower.handle_here(handle);
                let (least, most) = flower.head_scales();
                let times = (to.dot(here) / here.length_squared()).clamp(least, most);
                // (Clamped again: the one way that's at its end there
                // exactly, not a last place past it.)
                set.width = (flower.width * times).clamp(FLOWER_LEAST, FLOWER_MOST);
                set.height = (flower.height * times).clamp(FLOWER_LEAST, FLOWER_MOST);
            }
            FlowerHandle::Petal => {
                let (way, edge) = flower.first_petal();
                let (shortest, longest) = PETAL_LENGTHS;
                set.petal_length = (1.0 - to.dot(way) / edge).clamp(shortest, longest);
            }
            FlowerHandle::CenterSize => {
                let (way, edge) = flower.first_petal();
                let (smallest, largest) = CENTER_SIZES;
                set.center_size = ((flower.center_middle() - to).dot(way) / edge).clamp(smallest, largest);
            }
            FlowerHandle::CenterAt => {
                let away = |share: f64| share.clamp(-CENTER_AWAY, CENTER_AWAY);
                set.center_offset = pt(away(to.x / a), away(to.y / b));
            }
            FlowerHandle::StemEnd => {
                let (shortest, longest) = STEM_LENGTHS;
                set.stem_length = (to.y - b).clamp(shortest, longest);
            }
            FlowerHandle::StemCurve => {
                let (_, bow) = flower.stem_middle();
                if bow > 1e-9 {
                    set.stem_curve = (to.x / bow).clamp(-1.0, 1.0);
                }
            }
        }
        set.sound()
    }

    /// Whether it has a handle: the stem's, with a stem; the center's,
    /// with a center.
    fn has(&self, handle: FlowerHandle) -> bool {
        match handle {
            FlowerHandle::StemEnd | FlowerHandle::StemCurve => self.stem,
            FlowerHandle::CenterSize | FlowerHandle::CenterAt => self.center,
            FlowerHandle::Head | FlowerHandle::Petal => true,
        }
    }

    /// Where a handle is, in its own frame.
    fn handle_here(&self, handle: FlowerHandle) -> Point {
        let (a, b) = (self.width / 2.0, self.height / 2.0);
        match handle {
            FlowerHandle::Head => pt(a, -b) * std::f64::consts::FRAC_1_SQRT_2,
            FlowerHandle::Petal => {
                let (way, edge) = self.first_petal();
                way * (edge * (1.0 - self.petal_length))
            }
            FlowerHandle::CenterSize => {
                let (way, edge) = self.first_petal();
                self.center_middle() - way * (edge * self.center_size)
            }
            FlowerHandle::CenterAt => self.center_middle(),
            FlowerHandle::StemEnd => pt(0.0, b + self.stem_length),
            FlowerHandle::StemCurve => {
                let (down, bow) = self.stem_middle();
                pt(bow * self.stem_curve, down)
            }
        }
    }

    /// How much smaller and larger the head can be made, as it's
    /// proportioned: until one way or the other is as small, or as large,
    /// as a head can be.
    fn head_scales(&self) -> (f64, f64) {
        let (wide, tall) = (self.width, self.height);
        (
            (FLOWER_LEAST / wide).max(FLOWER_LEAST / tall),
            (FLOWER_MOST / wide).min(FLOWER_MOST / tall),
        )
    }
}

/// A petal or a leaf, worked out in the flower's own frame: where it
/// grows from, which way, each section across it from its root to its
/// tip (its two ends), and what it covers.
#[derive(Clone, Debug)]
struct Blade {
    root: Point,
    way: Point,
    sections: Vec<(Point, Point)>,
    area: Area,
    /// Whether a notch is cut in its tip (its sections go across where
    /// the notch is).
    notched: bool,
}

impl Blade {
    /// From `root`, `long` the way `way` goes, `wide` at its widest and
    /// `root_share` of that at its root, shaped as `shape`; a notch
    /// `notch` of its length deep cut into its tip. Its points, and where
    /// it grows from and which way, on the grain (see [`grained`]).
    fn new(root: Point, way: Point, long: f64, wide: f64, root_share: f64, shape: Shape, notch: f64) -> Blade {
        let across = way.perp();
        // (Closer together toward its tip, where its sides turn.)
        let count = ((long / 0.35).ceil() as usize).clamp(16, 64);
        let sections: Vec<(Point, Point)> = (0..=count)
            .map(|k| {
                let t = (std::f64::consts::FRAC_PI_2 * k as f64 / count as f64).sin();
                let middle = root + way * (t * long);
                let half = wide / 2.0 * shape.swell(t, root_share);
                (grained(middle + across * half), grained(middle - across * half))
            })
            .collect();
        let mut ring: Vec<Point> = sections.iter().map(|section| section.0).collect();
        ring.extend(sections.iter().rev().skip(1).map(|section| section.1));
        let mut area = Area::from_rings(&[ring], FillRule::NonZero);
        let notched = notch > 0.0;
        if notched {
            let (tip, deep) = (root + way * long, notch * long);
            let v = vec![
                grained(tip - way * deep),
                grained(tip + way * deep + across * (wide * 0.3)),
                grained(tip + way * deep - across * (wide * 0.3)),
            ];
            area = area.difference(&Area::from_rings(&[v], FillRule::NonZero));
        }
        Blade {
            root: grained(root),
            way: grained(way),
            sections,
            area,
            notched,
        }
    }
}

/// What a millimetre is cut into where a flower's petals, its leaves
/// and its center are worked out (see [`grained`]).
const GRAIN: f64 = 2048.0;

/// A point put on the nearest 2048th of a millimetre: half a micrometre,
/// near enough, far finer than a thread or a machine's step (a 2048th,
/// so it's put there exactly).
///
/// The sines and powers a flower is worked out from don't come out the
/// same to the last place on every system. Where the petals are joined,
/// cut back and the gaps between them closed up, that last place can
/// keep a point along a straight edge or drop it, and move a corner a
/// few ten-thousandths of a millimetre: nothing to see, but the curves
/// fitted round a petal then go through other points and are cut in
/// other places, and their handles reach as much as half a millimetre
/// further one way or another. On the grain, every system starts from
/// the same points; and the joining, cutting and growing are done in
/// whole numbers, so what's worked out from them comes out the same
/// too. (A point would come out on another grain only where its sine
/// fell within the last place of halfway between two, once in many
/// million flowers.) An eye's shaded iris puts the toothed edges of its
/// bands on it too (since 0.3.16).
pub(super) fn grained(p: Point) -> Point {
    pt((p.x * GRAIN).round() / GRAIN, (p.y * GRAIN).round() / GRAIN)
}

/// A part too small to be sewn as a fill and too narrow for satin, a
/// star of stitches across it, twice round, reaching to half a thread's
/// width from its edge, that sews as a dot; anything else as it was.
fn dot(object: Object, area: &Area, thread: &Strand) -> Object {
    use std::f64::consts::{FRAC_PI_2, TAU};
    let bounds = area.bounds();
    let small = bounds.width().min(bounds.height()) < crate::checks::SMALLEST_FILL;
    if !small || !matches!(object.stitch, Stitch::Fill(_)) {
        return object;
    }
    // Stitches across it from edge to edge, a star of them, twice
    // round: each as long as most of the dot is across, so none is so
    // short a machine drops it (a ring round so small a dot would be
    // in stitches that short), and as many as hold the thread.
    let half = (bounds.width() / 2.0 - DOT_IN, bounds.height() / 2.0 - DOT_IN);
    let (a, b) = (half.0.max(0.1), half.1.max(0.1));
    let star: Vec<Point> = (0..DOT_POINTS)
        .map(|k| {
            let turn = -FRAC_PI_2 + TAU * ((2 * k) % DOT_POINTS) as f64 / DOT_POINTS as f64;
            bounds.center() + pt(a * turn.cos(), b * turn.sin())
        })
        .collect();
    let run = RunStitch {
        // (As long as any of its stitches, so none is cut in two.)
        length: Some(2.0 * a.max(b)),
        passes: 2,
        ..RunStitch::default()
    };
    spooled(
        Object::new(Path::polyline(&star, true), Stitch::Run(run), thread.color),
        thread,
    )
}

/// A part sewn, where the thread comes into it, and where it may leave
/// it (a satin across a petal comes back to its root on the other side
/// of it; a fill's last row ends at one side or the other).
struct Sewn {
    object: Object,
    from: Point,
    to: [Point; 2],
}

/// Each section across a blade as much of it shows from under `under`,
/// from its root to its tip: the longest stretch of them of which
/// anything shows, from just where it comes out from under to just
/// where it goes under again. All of them, with nothing over it.
fn shown_sections(sections: &[(Point, Point)], under: Option<&Area>) -> Vec<(Point, Point)> {
    let Some(under) = under.filter(|under| !under.is_empty()) else {
        return sections.to_vec();
    };
    let bounds = under.bounds();
    let inside = |p: Point| bounds.contains(p) && under.contains(p);
    let shown: Vec<Option<(Point, Point)>> = (sections.iter())
        .map(|(one, other)| shown_across(*one, *other, &inside))
        .collect();
    // The longest stretch of them that show.
    let (mut best, mut from): (Option<(usize, usize)>, Option<usize>) = (None, None);
    for (k, section) in shown.iter().enumerate() {
        if section.is_none() {
            from = None;
            continue;
        }
        let first = *from.get_or_insert(k);
        if best.is_none_or(|(a, b)| k - first > b - a) {
            best = Some((first, k));
        }
    }
    let Some((first, last)) = best else {
        return Vec::new();
    };
    // Between a section that's hidden and the next that shows: where
    // it comes out, to a hair.
    let edge = |hidden: usize, showing: usize| {
        let between = |s: f64| {
            let (a, b) = (sections[hidden], sections[showing]);
            shown_across(a.0.lerp(b.0, s), a.1.lerp(b.1, s), &inside)
        };
        let (mut out, mut at) = (0.0, 1.0);
        for _ in 0..14 {
            let half = (out + at) / 2.0;
            if between(half).is_some() {
                at = half;
            } else {
                out = half;
            }
        }
        between(at)
    };
    let mut kept: Vec<(Point, Point)> = Vec::new();
    if first > 0 {
        kept.extend(edge(first - 1, first));
    }
    kept.extend(shown[first..=last].iter().flatten());
    if last + 1 < sections.len() {
        kept.extend(edge(last + 1, last));
    }
    kept.dedup_by(|a, b| a.0.distance(b.0) < 1e-6 && a.1.distance(b.1) < 1e-6);
    kept
}

/// What shows of the line across from `one` to `other`, where `inside`
/// says what's hidden: the longest stretch of it that shows, its ends
/// found to a hair. None, where none of it does.
fn shown_across(one: Point, other: Point, inside: &impl Fn(Point) -> bool) -> Option<(Point, Point)> {
    const SAMPLES: usize = 24;
    if one.distance(other) < 1e-6 {
        return (!inside(one)).then_some((one, other));
    }
    let at = |i: usize| i as f64 / SAMPLES as f64;
    let shows: Vec<bool> = (0..=SAMPLES).map(|i| !inside(one.lerp(other, at(i)))).collect();
    let (mut best, mut from): (Option<(usize, usize)>, Option<usize>) = (None, None);
    for (i, shown) in shows.iter().enumerate() {
        if !shown {
            from = None;
            continue;
        }
        let first = *from.get_or_insert(i);
        if best.is_none_or(|(a, b)| i - first > b - a) {
            best = Some((first, i));
        }
    }
    let (first, last) = best?;
    // Between where it's hidden and where it shows.
    let edge = |hidden: f64, shown: f64| {
        let (mut hidden, mut shown) = (hidden, shown);
        for _ in 0..12 {
            let half = (hidden + shown) / 2.0;
            if inside(one.lerp(other, half)) {
                hidden = half;
            } else {
                shown = half;
            }
        }
        one.lerp(other, shown)
    };
    let start = if first > 0 { edge(at(first - 1), at(first)) } else { one };
    let end = if last < SAMPLES {
        edge(at(last + 1), at(last))
    } else {
        other
    };
    Some((start, end))
}

/// An area with the pieces too small to sew left out of it.
fn without_scraps(area: Area) -> Area {
    Area {
        polygons: (area.polygons.into_iter())
            .filter(|piece| piece.area() >= SCRAP)
            .collect(),
    }
}

/// How far in from its edges a sliver is wider than two edges touching
/// (twice this, a tenth of a millimetre), and as much of it as there
/// has to be that far in to be a sliver at all.
const SLIVER_IN: f64 = 0.05;
const SLIVER_LEAST: f64 = 0.01;

/// The slivers of cloth between a petal and the next one round (and
/// the center, where there's one) too narrow to show cleanly: what of
/// the gaps between them closes up when they're grown by half a gap
/// and shrunk again, of what touches both the petal and the next (the
/// next's other side is the one after's). Closing them up leaves
/// threads along the edges no wider than drawing them twice, whose
/// touching both is the last place of a sine, not the same on every
/// system: only what's wider than a tenth of a millimetre somewhere is
/// a sliver.
fn slivers(petal: &Area, next: &Area, center: Option<&Area>) -> Area {
    let gap = crate::checks::GAP;
    let all = petal.union(&match center {
        Some(center) => next.union(center),
        None => next.clone(),
    });
    let closed = all.offset(gap / 2.0).offset(-gap / 2.0).difference(&all);
    let touches = |piece: &Area, other: &Area| !piece.offset(0.05).intersection(other).is_empty();
    (closed.polygons.iter())
        .map(|piece| Area {
            polygons: vec![piece.clone()],
        })
        .filter(|piece| piece.offset(-SLIVER_IN).area() >= SLIVER_LEAST)
        .filter(|piece| touches(piece, petal) && touches(piece, next))
        .fold(Area::empty(), |kept, piece| kept.union(&piece))
}

/// A satin across a blade, between its two sides, from its root to its
/// tip, with an underlay that takes it out to its tip and the satin back:
/// it ends where it began. None, where it isn't wide enough for satin.
fn rails_satin(sections: &[(Point, Point)], thread: &Strand, widest: f64) -> Option<Object> {
    let one: Vec<Point> = sections.iter().map(|section| section.0).collect();
    let other: Vec<Point> = sections.iter().map(|section| section.1).collect();
    let sides = Path {
        subpaths: vec![FIT.line(&one, false)?, FIT.line(&other, false)?],
    };
    if !wide_enough(&sides) {
        return None;
    }
    let satin = SatinStitch {
        underlay: Some(underlay_for_width(widest, 0.0)),
        ..SatinStitch::between_rails()
    };
    Some(spooled(Object::new(sides, Stitch::Satin(satin), thread.color), thread))
}

/// A satin along each stroke the engine finds in an area (a notched
/// petal's, which no pair of sides goes along): None, where it finds
/// none, or one wider than `most` or narrower than a satin's made.
fn auto_satin(area: &Area, thread: &Strand, most: f64) -> Option<Object> {
    let mut object = Object::new(FIT.outline(area), Stitch::Satin(SatinStitch::auto()), thread.color);
    object.fill_rule = FillRule::EvenOdd;
    let found = columns(&object.area());
    let fits = !found.rails.is_empty()
        && found.widest <= most
        && found.rails.iter().all(|rails| rails.mean_width() >= NARROWEST);
    fits.then(|| spooled(object, thread))
}

/// Whether a fill is wide enough all over to be sewn well as one: not
/// all of it strokes narrower than a fill is sewn at.
fn fills_well(fill: &Object) -> bool {
    let found = columns(&fill.area());
    let bounds = fill.bounds();
    bounds.width().min(bounds.height()) >= crate::checks::SMALLEST_FILL
        && (found.rails.is_empty() || found.widest >= crate::checks::NARROW_FILL)
}

/// An area filled, its rows at `angle`.
fn filled(area: &Area, thread: &Strand, angle: f64) -> Object {
    let angle = (angle + 180.0).rem_euclid(360.0) - 180.0;
    let fill = FillStitch {
        angle,
        ..FillStitch::default()
    };
    let mut object = Object::new(FIT.outline(area), Stitch::Fill(fill), thread.color);
    object.fill_rule = FillRule::EvenOdd;
    spooled(object, thread)
}

/// A line out along a blade's middle and back: a petal too narrow for
/// satin.
fn spine(middles: &[Point], thread: &Strand) -> Object {
    let run = RunStitch {
        length: Some(LINE_STITCH),
        passes: 2,
        ..RunStitch::default()
    };
    spooled(
        Object::new(Path::polyline(middles, false), Stitch::Run(run), thread.color),
        thread,
    )
}

/// A blade's line, where it shows from under `over`, once round in a
/// running stitch: a stretch of it ending nearer `toward` than it
/// begins, or all of it round. None, where none of it shows.
fn outline_sewn(blade: &Blade, over: Option<&Area>, thread: &Strand, toward: Point) -> Option<Sewn> {
    let piece = (blade.area.polygons.iter()).max_by(|a, b| a.area().total_cmp(&b.area()))?;
    // Its edge, in steps short enough to find where it goes under.
    let mut ring: Vec<Point> = Vec::new();
    let closed = polyline::closed(&piece.outer);
    for pair in closed.windows(2) {
        let steps = (pair[0].distance(pair[1]) / 0.3).ceil().max(1.0) as usize;
        ring.extend((0..steps).map(|i| pair[0].lerp(pair[1], i as f64 / steps as f64)));
    }
    let hidden = |p: Point| over.is_some_and(|over| over.contains(p));
    let run = RunStitch {
        length: Some(LINE_STITCH),
        ..RunStitch::default()
    };
    let sewn = |path: Path, from: Point, to: Point| {
        let mut object = spooled(Object::new(path, Stitch::Run(run.clone()), thread.color), thread);
        (object.start, object.end) = (Some(from), Some(to));
        Sewn {
            object,
            from,
            to: [to, to],
        }
    };
    let Some(first) = ring.iter().position(|p| hidden(*p)) else {
        // All of it shows: round, from and back to its root.
        let at = *ring
            .iter()
            .min_by(|a, b| a.distance(blade.root).total_cmp(&b.distance(blade.root)))?;
        return Some(sewn(Path::polyline(&ring, true), at, at));
    };
    // The stretches that show, from where it's hidden round.
    let n = ring.len();
    let mut pieces: Vec<Vec<Point>> = Vec::new();
    let mut stretch: Vec<Point> = Vec::new();
    for i in 1..=n {
        let p = ring[(first + i) % n];
        if hidden(p) {
            if stretch.len() > 1 {
                stretch.push(ring[(first + i) % n].lerp(*stretch.last()?, 0.5));
                pieces.push(std::mem::take(&mut stretch));
            }
            stretch.clear();
        } else {
            if stretch.is_empty() {
                stretch.push(ring[(first + i - 1) % n].lerp(p, 0.5));
            }
            stretch.push(p);
        }
    }
    pieces.retain(|piece| polyline::length(piece) >= 0.5);
    let mut longest = pieces
        .into_iter()
        .max_by(|a, b| polyline::length(a).total_cmp(&polyline::length(b)))?;
    if longest[0].distance(toward) < longest[longest.len() - 1].distance(toward) {
        longest.reverse();
    }
    let (from, to) = (longest[0], longest[longest.len() - 1]);
    Some(sewn(Path::polyline(&longest, false), from, to))
}

/// What an ellipse about `at` covers, its points on the grain (see
/// [`grained`]).
fn oval(at: Point, (a, b): (f64, f64)) -> Area {
    let ring: Vec<Point> = (0..96)
        .map(|i| {
            let t = std::f64::consts::TAU * f64::from(i) / 96.0;
            grained(pt(at.x + a * t.cos(), at.y + b * t.sin()))
        })
        .collect();
    Area::from_rings(&[ring], FillRule::NonZero)
}

/// A number from 0 to 1 that's the same for the same seed, petal and
/// which number of it is asked for, and unlike any other's.
fn noise(seed: u32, nth: u32, which: u32) -> f64 {
    let mut z = (u64::from(seed) << 32 | u64::from(nth))
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(u64::from(which).wrapping_mul(0xD1B5_4A32_D192_ED03));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// A flower's threads, from `[petals, center, border, stem and leaves]`
/// as `0xRRGGBB`.
fn colored(flower: &Flower, [petals, center, border, green]: [u32; 4]) -> Flower {
    Flower {
        petal_thread: thread(petals),
        center_thread: thread(center),
        border_thread: thread(border),
        stem_thread: thread(green),
        leaf_thread: thread(green),
        ..flower.clone()
    }
}

/// Threads ready to pick for a flower: its petals', its center's and
/// its border's, and its stem's and leaves'.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FlowerPalette {
    SoftNursery,
    ClassicWildflower,
    LavenderGarden,
    VintageBotanical,
    MinimalistNeutral,
}

impl FlowerPalette {
    pub const ALL: [FlowerPalette; 5] = [
        FlowerPalette::SoftNursery,
        FlowerPalette::ClassicWildflower,
        FlowerPalette::LavenderGarden,
        FlowerPalette::VintageBotanical,
        FlowerPalette::MinimalistNeutral,
    ];

    /// What it goes by, where it's said in no other language.
    pub fn name(self) -> &'static str {
        match self {
            FlowerPalette::SoftNursery => "Soft Nursery",
            FlowerPalette::ClassicWildflower => "Classic Wildflower",
            FlowerPalette::LavenderGarden => "Lavender Garden",
            FlowerPalette::VintageBotanical => "Vintage Botanical",
            FlowerPalette::MinimalistNeutral => "Minimalist Neutral",
        }
    }

    /// Its threads: the petals' (dusty pink, ivory…), the center's, its
    /// border's, and the stem's and leaves'.
    fn threads(self) -> [u32; 4] {
        match self {
            FlowerPalette::SoftNursery => [0xE3A9B0, 0xF0DDB4, 0xC9A46A, 0x9DB08A],
            FlowerPalette::ClassicWildflower => [0xF6F1E3, 0xE7B526, 0xB3841A, 0x7B8650],
            FlowerPalette::LavenderGarden => [0xB9A5D3, 0x8E73A8, 0x6A5283, 0x9DB08A],
            FlowerPalette::VintageBotanical => [0xC98468, 0xE6CFA9, 0xA98458, 0x6E7B3A],
            FlowerPalette::MinimalistNeutral => [0x8C7F70, 0x8C7F70, 0x8C7F70, 0x8C7F70],
        }
    }

    /// The flower in the palette's threads, all else as it is.
    pub fn on(self, flower: &Flower) -> Flower {
        colored(flower, self.threads())
    }

    /// The palette a flower is in, where it's in one.
    pub fn of(flower: &Flower) -> Option<FlowerPalette> {
        FlowerPalette::ALL
            .into_iter()
            .find(|palette| palette.on(flower) == *flower)
    }
}

/// Flowers ready to pick: a style at a size, set as suits what flower
/// it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FlowerPreset {
    TinyBabyFlower,
    ClassicDaisy,
    DelicateWildflower,
    Chamomile,
    ForgetMeNot,
    CherryBlossom,
    Sunflower,
}

impl FlowerPreset {
    pub const ALL: [FlowerPreset; 7] = [
        FlowerPreset::TinyBabyFlower,
        FlowerPreset::ClassicDaisy,
        FlowerPreset::DelicateWildflower,
        FlowerPreset::Chamomile,
        FlowerPreset::ForgetMeNot,
        FlowerPreset::CherryBlossom,
        FlowerPreset::Sunflower,
    ];

    /// What it goes by, where it's said in no other language.
    pub fn name(self) -> &'static str {
        match self {
            FlowerPreset::TinyBabyFlower => "Tiny Baby Flower",
            FlowerPreset::ClassicDaisy => "Classic Daisy",
            FlowerPreset::DelicateWildflower => "Delicate Wildflower",
            FlowerPreset::Chamomile => "Chamomile",
            FlowerPreset::ForgetMeNot => "Forget-me-not",
            FlowerPreset::CherryBlossom => "Cherry Blossom",
            FlowerPreset::Sunflower => "Sunflower",
        }
    }

    pub fn style(self) -> FlowerStyle {
        match self {
            FlowerPreset::TinyBabyFlower | FlowerPreset::ForgetMeNot => FlowerStyle::ForgetMeNot,
            FlowerPreset::ClassicDaisy | FlowerPreset::Chamomile => FlowerStyle::Daisy,
            FlowerPreset::DelicateWildflower => FlowerStyle::Wildflower,
            FlowerPreset::CherryBlossom => FlowerStyle::CherryBlossom,
            FlowerPreset::Sunflower => FlowerStyle::Sunflower,
        }
    }

    /// How large its head is, mm, across and down.
    pub fn size(self) -> (f64, f64) {
        let across = match self {
            FlowerPreset::TinyBabyFlower => 6.0,
            FlowerPreset::ClassicDaisy => 20.0,
            FlowerPreset::DelicateWildflower => 12.0,
            FlowerPreset::Chamomile => 15.0,
            FlowerPreset::ForgetMeNot => 10.0,
            FlowerPreset::CherryBlossom => 18.0,
            FlowerPreset::Sunflower => 35.0,
        };
        (across, across)
    }

    /// The flower it is, its head's middle `at`, at its own size.
    pub fn flower(self, at: Point) -> Flower {
        let (width, height) = self.size();
        let from = Flower {
            at,
            width,
            height,
            ..Flower::of(self.style())
        };
        self.on(&from)
    }

    /// A flower set as it: where `flower` is, as large and as turned,
    /// with its stem and leaves, in the style, the threads and all else
    /// the preset has.
    pub fn on(self, flower: &Flower) -> Flower {
        let mut set = flower.styled(self.style());
        match self {
            // Five round petals, soft, round a small center.
            FlowerPreset::TinyBabyFlower => {
                set = FlowerPalette::SoftNursery.on(&set);
                (set.petal_width, set.center_size, set.variation) = (1.05, 0.28, 0.0);
            }
            // Oval petals in satin round a golden center.
            FlowerPreset::ClassicDaisy => {
                set = FlowerPalette::ClassicWildflower.on(&set);
                (set.petal_width, set.center_size, set.mode) = (0.7, 0.28, FlowerMode::Satin);
            }
            // Five pointed petals as lines, a small solid center.
            FlowerPreset::DelicateWildflower => {
                set = FlowerPalette::LavenderGarden.on(&set);
                set.petals = 5;
                (set.center_size, set.variation) = (0.18, 0.2);
            }
            // A dozen narrow petals, white, round a yellow center.
            FlowerPreset::Chamomile => {
                set = colored(&set, [0xFFFFFF, 0xF2C12E, 0xC2901A, 0x7B8650]);
                (set.petal_length, set.petal_width) = (0.72, 0.5);
                (set.center_size, set.variation, set.mode) = (0.32, 0.18, FlowerMode::Satin);
            }
            // Five round petals in blue round a small yellow center.
            FlowerPreset::ForgetMeNot => {
                set = colored(&set, [0x6F9BD8, 0xF4D447, 0xC79A1E, 0x8FA77F]);
                set.center_size = 0.22;
            }
            // Five notched petals in pink.
            FlowerPreset::CherryBlossom => {
                set = colored(&set, [0xF4B3C5, 0xB8336A, 0x8E2A55, 0x8FA77F]);
                set.notch = 0.18;
            }
            // Pointed petals round a large dark center, bordered.
            FlowerPreset::Sunflower => {
                set = colored(&set, [0xF5B400, 0x5A381B, 0x33200E, 0x6F7E36]);
                (set.center_size, set.petal_length) = (0.42, 0.62);
            }
        }
        set.sound()
    }

    /// The preset a flower is set as, where it's set as one: as large as
    /// it is, wherever it is.
    pub fn of(flower: &Flower) -> Option<FlowerPreset> {
        FlowerPreset::ALL
            .into_iter()
            .find(|preset| preset.on(flower) == *flower)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Design, SatinColumn};
    use crate::{checks, plan};

    const AT: Point = pt(3.0, -2.0);

    fn flower(style: FlowerStyle, across: f64) -> Flower {
        Flower::in_box(style, AT, across, across)
    }

    /// How a part is sewn, in a word.
    fn kind(object: &Object) -> &'static str {
        match &object.stitch {
            Stitch::Fill(_) => "fill",
            Stitch::Satin(satin) if satin.column == SatinColumn::Rails => "satin",
            Stitch::Satin(satin) if satin.column == SatinColumn::Auto => "auto satin",
            Stitch::Satin(_) => "line",
            Stitch::Run(_) => "run",
            _ => "other",
        }
    }

    fn petals(made: &FlowerMade) -> Vec<&Object> {
        (made.parts.iter())
            .filter(|(key, _)| key.starts_with("petal-"))
            .map(|(_, object)| object)
            .collect()
    }

    /// What a part covers: a line, as wide as a thread.
    fn covered(object: &Object) -> Area {
        object.covered().unwrap_or_else(|| {
            let lines: Vec<(Vec<Point>, bool)> = (object.path.flatten(0.01).into_iter())
                .map(|line| (line.points, line.closed))
                .collect();
            Area::stroke(&lines, 0.4)
        })
    }

    fn all(areas: &[Area]) -> Area {
        areas.iter().fold(Area::empty(), |all, area| all.union(area))
    }

    /// Where the middle of an area is.
    fn middle(area: &Area) -> Point {
        let (mut sum, mut weight) = (Point::ZERO, 0.0);
        for polygon in &area.polygons {
            let ring = &polygon.outer;
            for k in 0..ring.len() {
                let (p, q) = (ring[k], ring[(k + 1) % ring.len()]);
                let cross = p.cross(q);
                sum += (p + q) * cross;
                weight += cross;
            }
        }
        sum * (1.0 / (3.0 * weight))
    }

    fn design(made: FlowerMade) -> Design {
        let mut design = Design::new("flower");
        for (_, object) in made.parts {
            design.add(object);
        }
        design
    }

    #[test]
    fn each_style_makes_its_petals_round_its_center_in_the_order_theyre_sewn() {
        let counts = [12, 6, 5, 5, 18];
        for (style, count) in FlowerStyle::ALL.into_iter().zip(counts) {
            let flower = Flower::of(style);
            assert_eq!(flower.petals, count, "{style:?}");
            let made = flower.made();
            let mut expected: Vec<String> = (1..=count).map(|k| format!("petal-{k}")).collect();
            expected.push("center".into());
            if style == FlowerStyle::Sunflower {
                expected.push("border".into());
            }
            assert_eq!(made.keys(), expected, "{style:?}");
            assert!(made.left_out.is_empty(), "{style:?}: {:?}", made.left_out);
            for petal in petals(&made) {
                assert_eq!(petal.thread, flower.petal_thread.color, "{style:?}");
            }
            assert_eq!(made.part("center").unwrap().thread, flower.center_thread.color);
        }
        // A wildflower is lines; the rest, at their usual sizes, satins
        // or fills.
        let wild = Flower::of(FlowerStyle::Wildflower).made();
        assert!(petals(&wild).iter().all(|petal| kind(petal) == "run"));
        let daisy = Flower::of(FlowerStyle::Daisy).made();
        assert!(petals(&daisy).iter().all(|petal| kind(petal) == "satin"));
        // Named as they're said, numbered.
        assert_eq!(part_name("petal-3"), "Petal 3");
        assert_eq!(part_name("center"), "Center");
        assert_eq!(FlowerPart::of("leaf-2"), Some((FlowerPart::Leaf, Some(2))));
        assert_eq!(FlowerPart::of("petal"), None);
        assert_eq!(FlowerPart::of("stem-1"), None);
    }

    #[test]
    fn the_petals_stand_evenly_round_the_middle_out_to_the_heads_edge_and_vary_by_their_seed() {
        // Regular, whole: each the one before turned a fifth round, the
        // first straight up.
        let mut five = flower(FlowerStyle::ForgetMeNot, 20.0);
        (five.variation, five.center, five.optimize) = (0.0, false, false);
        let made = five.made();
        let middles: Vec<Point> = petals(&made).iter().map(|petal| middle(&covered(petal)) - AT).collect();
        assert_eq!(middles.len(), 5);
        for (k, at) in middles.iter().enumerate() {
            assert!((at.length() - middles[0].length()).abs() < 0.02, "{k}: {at:?}");
            let angle = at.angle().to_degrees();
            let expected = -90.0 + 72.0 * k as f64;
            let off = (angle - expected).rem_euclid(360.0);
            assert!(off.min(360.0 - off) < 0.2, "{k}: {angle} {expected}");
        }
        // The head is as large as asked: the petals reach its edge, and
        // no further.
        let mut daisy = flower(FlowerStyle::Daisy, 18.0);
        (daisy.variation, daisy.center, daisy.optimize) = (0.0, false, false);
        let reach = all(&petals(&daisy.made())
            .iter()
            .map(|petal| covered(petal))
            .collect::<Vec<_>>())
        .bounds();
        assert!((reach.width() - 18.0).abs() < 0.15, "{}", reach.width());
        assert!((reach.height() - 18.0).abs() < 0.15, "{}", reach.height());
        assert!(reach.center().distance(AT) < 0.1);
        // Varied: the same seed, the same flower; another, another; none,
        // the regular one whatever the seed.
        let mut varied = flower(FlowerStyle::Daisy, 18.0);
        varied.variation = 0.6;
        assert_eq!(varied.made(), varied.made());
        assert_ne!(
            varied.made(),
            Flower {
                seed: 2,
                ..varied.clone()
            }
            .made()
        );
        let regular = Flower {
            variation: 0.0,
            ..varied.clone()
        };
        assert_eq!(
            regular.made(),
            Flower {
                seed: 9,
                ..regular.clone()
            }
            .made()
        );
        assert_ne!(regular.made(), varied.made());
    }

    #[test]
    fn each_profile_shapes_its_petals_tip() {
        let shaped = |profile: PetalProfile, notch: f64| {
            let mut flower = flower(FlowerStyle::ForgetMeNot, 30.0);
            (flower.variation, flower.center, flower.optimize) = (0.0, false, false);
            (flower.profile, flower.notch, flower.mode) = (profile, notch, FlowerMode::Fill);
            covered(petals(&flower.made())[0])
        };
        let (round, oval, pointed, notched) = (
            shaped(PetalProfile::Round, 0.2),
            shaped(PetalProfile::Oval, 0.2),
            shaped(PetalProfile::Pointed, 0.2),
            shaped(PetalProfile::Notched, 0.2),
        );
        let whole = shaped(PetalProfile::Notched, 0.0);
        // (The first petal straight up, its tip at the top of the head.)
        let tip = AT.y - 15.0;
        let wide =
            |area: &Area, down: f64| -> f64 { area.spans_at(tip + down).iter().map(|(from, to)| to - from).sum() };
        // Near its tip, a round petal is broad, an oval one less so,
        // and a pointed one narrow.
        assert!(
            wide(&round, 1.0) > wide(&oval, 1.0),
            "{} {}",
            wide(&round, 1.0),
            wide(&oval, 1.0)
        );
        assert!(wide(&oval, 1.0) > 1.4 * wide(&pointed, 1.0));
        assert!(round.area() > pointed.area());
        // A notched one has a notch: cloth at the middle of its tip,
        // where it's broad with none.
        assert!(round.contains(pt(AT.x, tip + 0.3)) && whole.contains(pt(AT.x, tip + 0.3)));
        assert!(!notched.contains(pt(AT.x, tip + 0.3)));
        assert!(notched.contains(pt(AT.x + 2.5, tip + 0.6)));
        assert!(notched.area() < whole.area() - 2.0);
    }

    #[test]
    fn whats_under_the_next_petal_and_the_center_is_cut_back_to_reach_just_under_them() {
        let set = |optimize: bool, margin: f64| {
            let mut flower = flower(FlowerStyle::ForgetMeNot, 30.0);
            (flower.variation, flower.petal_width, flower.mode) = (0.0, 1.3, FlowerMode::Fill);
            (flower.optimize, flower.margin) = (optimize, margin);
            let made = flower.made();
            let petals: Vec<Area> = petals(&made).iter().map(|petal| covered(petal)).collect();
            (petals, covered(made.part("center").unwrap()))
        };
        let (whole, center) = set(false, OVERLAP);
        let (cut, cut_center) = set(true, OVERLAP);
        let n = whole.len();
        for k in 0..n {
            let next = (k + 1) % n;
            let overlap = |petals: &[Area]| petals[k].intersection(&petals[next]).area();
            // Whole, each is a long way under the next; cut back, a hair,
            // and nothing's lost where they meet.
            assert!(overlap(&whole) > 4.0, "{k}: {}", overlap(&whole));
            assert!(
                overlap(&cut) > 0.0 && overlap(&cut) < 0.2 * overlap(&whole),
                "{k}: {}",
                overlap(&cut)
            );
            // Just under it, by the margin, and no further.
            let deep = |under: &Area| cut[k].intersection(&under.offset(-(OVERLAP + 0.05))).area();
            assert!(deep(&whole[next]) < 0.02, "{k}: {}", deep(&whole[next]));
            // Under the center, the same.
            assert!(cut[k].intersection(&center).area() > 0.0, "{k}");
            assert!(deep(&center) < 0.02, "{k}: {}", deep(&center));
        }
        assert_eq!(center.area(), cut_center.area());
        // Nothing of the flower is lost: what was covered is covered.
        let lost = all(&whole).union(&center).difference(&all(&cut).union(&center));
        // (As near as their outlines are drawn in curves: hairs along
        // their edges, none of them wider than twice that.)
        let lost = lost.offset(-2.0 * FIT.tolerance);
        assert!(lost.area() < 0.01, "{}", lost.area());
        // The margin is how far under: none, and they only meet.
        let (none, _) = set(true, 0.0);
        let (wider, _) = set(true, 1.0);
        let overlap = |petals: &[Area]| petals[0].intersection(&petals[1]).area();
        // (As near as their outlines are drawn in curves, along the
        // edge they share.)
        assert!(overlap(&none) < 0.3, "{}", overlap(&none));
        assert!(
            overlap(&wider) > 2.0 * overlap(&cut),
            "{} {}",
            overlap(&wider),
            overlap(&cut)
        );
    }

    #[test]
    fn each_mode_sews_its_petals_as_it_says_and_along_them() {
        let mut daisy = flower(FlowerStyle::Daisy, 24.0);
        daisy.variation = 0.0;
        let made = |mode: FlowerMode, direction: PetalDirection| {
            let flower = Flower {
                mode,
                direction,
                ..daisy.clone()
            };
            flower.made()
        };
        // Outline: a line round each where it shows, once.
        let outline = made(FlowerMode::Outline, PetalDirection::Along);
        assert_eq!(petals(&outline).len(), 12);
        for petal in petals(&outline) {
            assert_eq!(kind(petal), "run");
            assert!(matches!(&petal.stitch, Stitch::Run(run) if run.bean == 1 && run.passes == 1));
        }
        // Satin: across each, the column from its root out to its tip.
        let satin = made(FlowerMode::Satin, PetalDirection::Along);
        for petal in petals(&satin) {
            assert_eq!(kind(petal), "satin");
            let side = &petal.path.subpaths[0];
            assert!(side.start.distance(AT) < side.end().distance(AT));
        }
        // Fill: its rows along each, or across it.
        for (direction, turn) in [(PetalDirection::Along, 0.0), (PetalDirection::Across, 90.0)] {
            let fill = made(FlowerMode::Fill, direction);
            for (k, petal) in petals(&fill).into_iter().enumerate() {
                let Stitch::Fill(stitch) = &petal.stitch else {
                    panic!("{k}: a fill");
                };
                let along = -90.0 + 30.0 * k as f64 + turn;
                let off = (stitch.angle - along).rem_euclid(180.0);
                assert!(off.min(180.0 - off) < 0.5, "{k}: {} {along}", stitch.angle);
            }
        }
        // Auto: narrow petals satins, broad ones fills, and those too
        // narrow for satin a line out and back.
        let auto = made(FlowerMode::Auto, PetalDirection::Along);
        assert!(petals(&auto).iter().all(|petal| kind(petal) == "satin"));
        let broad = flower(FlowerStyle::ForgetMeNot, 30.0).made();
        assert!(petals(&broad).iter().all(|petal| kind(petal) == "fill"));
        let thin = Flower {
            petal_width: 0.2,
            ..daisy.clone()
        };
        for petal in petals(&thin.made()) {
            assert!(
                matches!(&petal.stitch, Stitch::Run(run) if run.passes == 2),
                "{}",
                kind(petal)
            );
        }
    }

    #[test]
    fn a_small_flower_is_sewn_simpler_and_a_large_one_has_it_all_again() {
        let large = flower(FlowerStyle::Sunflower, 35.0);
        let made = large.made();
        assert!(made.left_out.is_empty(), "{:?}", made.left_out);
        assert_eq!(petals(&made).len(), 18);
        assert!(made.part("border").is_some());
        // A fifth the size: fewer petals, regular, no border.
        let small = large.transformed(Transform::scale(0.2, 0.2).about(AT));
        assert!((small.width - 7.0).abs() < 1e-9 && small.petals == 18 && small.border);
        let made = small.made();
        let count = petals(&made).len() as u32;
        assert!((3..=MINIMAL_PETALS).contains(&count), "{count}");
        assert!(made.left_out.contains(&FlowerLeft::Petals(count)));
        assert!(made.left_out.contains(&FlowerLeft::Part(FlowerPart::Border)));
        assert!(made.left_out.contains(&FlowerLeft::Variation));
        assert!(made.part("border").is_none());
        // With all the detail asked of it, as many petals as can be sewn.
        let detailed = Flower {
            detail: FlowerDetail::Detailed,
            ..small.clone()
        };
        let more = petals(&detailed.made()).len() as u32;
        assert!(more > count && more < 18, "{more}");
        // Made large again, it has it all again.
        let again = small.transformed(Transform::scale(5.0, 5.0).about(AT));
        assert_eq!(again.made().keys(), large.made().keys());
        // A small cherry blossom has no notches.
        let cherry = flower(FlowerStyle::CherryBlossom, 6.0).made();
        assert!(cherry.left_out.contains(&FlowerLeft::Notches));
        assert!(flower(FlowerStyle::CherryBlossom, 18.0).made().left_out.is_empty());
    }

    #[test]
    fn a_stem_and_its_leaves_grow_down_from_the_head_and_are_sewn_first() {
        let mut daisy = flower(FlowerStyle::Daisy, 18.0);
        (daisy.stem, daisy.leaves, daisy.leaf_count) = (true, true, 2);
        let made = daisy.made();
        let keys = made.keys();
        assert_eq!(keys[..3], ["leaf-1", "leaf-2", "stem"]);
        assert_eq!(keys.len(), 3 + 12 + 1);
        let stem = made.part("stem").unwrap();
        assert_eq!(stem.thread, daisy.stem_thread.color);
        let reach = stem.path.bounds();
        // From under the head down to its foot, as long as asked.
        assert!(reach.min.y < AT.y + 9.0 && reach.min.y > AT.y, "{:?}", reach);
        assert!((reach.max.y - (AT.y + 9.0 + 25.0)).abs() < 1.0, "{:?}", reach);
        // A leaf to one side and the next to the other, from the stem.
        let leaves: Vec<Point> = ["leaf-1", "leaf-2"]
            .iter()
            .map(|key| middle(&covered(made.part(key).unwrap())))
            .collect();
        let stem_x = |y: f64| {
            let flat = stem.path.flatten(0.01);
            let line = &flat[0].points;
            line.iter()
                .min_by(|a, b| (a.y - y).abs().total_cmp(&(b.y - y).abs()))
                .unwrap()
                .x
        };
        assert!((leaves[0].x - stem_x(leaves[0].y)) * (leaves[1].x - stem_x(leaves[1].y)) < 0.0);
        assert!(leaves.iter().all(|leaf| leaf.y > AT.y + 9.0));
        for key in ["leaf-1", "leaf-2"] {
            let leaf = made.part(key).unwrap();
            assert_eq!(leaf.thread, daisy.leaf_thread.color);
            assert_eq!(leaf.start, leaf.end);
            let base = leaf.start.unwrap();
            assert!((base.x - stem_x(base.y)).abs() < 0.5, "{base:?}");
        }
        // The head is as large as it was with none.
        let head =
            |made: &FlowerMade| all(&petals(made).iter().map(|petal| covered(petal)).collect::<Vec<_>>()).bounds();
        let bare = flower(FlowerStyle::Daisy, 18.0).made();
        assert!((head(&made).width() - head(&bare).width()).abs() < 1e-6);
        // Leaves with no stem: none, and said.
        let leafless = Flower {
            stem: false,
            ..daisy.clone()
        };
        assert!(leafless.made().part("leaf-1").is_none());
    }

    #[test]
    fn the_thread_runs_on_from_petal_to_petal_under_the_center() {
        for style in [FlowerStyle::Daisy, FlowerStyle::ForgetMeNot, FlowerStyle::Sunflower] {
            for across in [10.0, 20.0, 35.0] {
                let flower = flower(style, across);
                let made = flower.made();
                let shown: Vec<Area> = (made.parts.iter())
                    .filter(|(key, _)| key.starts_with("petal-") || key == "center")
                    .map(|(_, object)| covered(object))
                    .collect();
                let within = all(&shown).offset(0.6);
                let sewn = plan::plan(&design(made));
                let block = (sewn.blocks.iter())
                    .find(|block| block.color == flower.petal_thread.color)
                    .unwrap();
                // One length of thread, not cut between them.
                assert_eq!(block.runs.len(), 1, "{style:?} {across}");
                // And none of it out on the cloth between them.
                for point in &block.runs[0].points {
                    assert!(within.contains(*point), "{style:?} {across}: {point:?}");
                }
            }
        }
    }

    #[test]
    fn a_flower_is_sewn_in_real_stitches_with_nothing_to_tell_of() {
        for style in FlowerStyle::ALL {
            for mode in FlowerMode::ALL {
                for times in [0.5, 1.0, 2.0] {
                    let mut usual = Flower::of(style);
                    (usual.mode, usual.stem, usual.leaves) = (mode, true, true);
                    let flower = usual.transformed(Transform::scale(times, times));
                    let made = flower.made();
                    assert!(!made.parts.is_empty(), "{style:?} {mode:?} {times}");
                    let design = design(made);
                    let sewn = plan::plan(&design);
                    assert!(sewn.stats().stitches > 50, "{style:?} {mode:?} {times}");
                    assert!(sewn.notes.is_empty(), "{style:?} {mode:?} {times}: {:?}", sewn.notes);
                    // (Where it is in the hoop, and whether it's in it, is
                    // the design's to say.)
                    let issues: Vec<checks::Issue> = (checks::check(&design, &sewn).into_iter())
                        .filter(|issue| {
                            !matches!(
                                issue.problem,
                                checks::Problem::OffCenter { .. }
                                    | checks::Problem::OutsideHoop
                                    | checks::Problem::TooBigForHoop { .. }
                            )
                        })
                        .collect();
                    assert!(issues.is_empty(), "{style:?} {mode:?} {times}: {issues:?}");
                    // Twice made, it's the same to the last stitch.
                    assert_eq!(plan::plan(&self::design(flower.made())), sewn);
                }
            }
        }
    }

    #[test]
    fn a_flower_moved_turned_flipped_and_resized_is_the_same_flower_there() {
        let mut daisy = flower(FlowerStyle::Daisy, 18.0);
        (daisy.stem, daisy.leaves) = (true, true);
        let by = Transform::rotate(30f64.to_radians()).then(Transform::translate(pt(5.0, 4.0)));
        let there = daisy.transformed(by);
        assert!(there.at.distance(by.apply(AT)) < 1e-9);
        assert_eq!((there.turn, there.width, there.flip), (30.0, 18.0, false));
        // Its parts are the ones it had, moved and turned.
        for ((key, was), (_, now)) in daisy.made().parts.iter().zip(&there.made().parts) {
            let moved = covered(was).transformed(by);
            let off = moved.exclusion(&covered(now)).area();
            assert!(off < 0.02 * moved.area().max(1.0), "{key}: {off}");
        }
        // Twice as large: its head, its stem and its leaves.
        let twice = daisy.transformed(Transform::scale(2.0, 2.0).about(AT));
        assert_eq!(
            (
                twice.width,
                twice.height,
                twice.stem_length,
                twice.stem_width,
                twice.leaf_length
            ),
            (36.0, 36.0, 50.0, 1.6, 16.0)
        );
        assert!(twice.at.distance(AT) < 1e-9);
        // Turned over.
        let over = daisy.transformed(Transform::scale(-1.0, 1.0));
        assert!(over.flip && !over.flop);
        assert!(!over.transformed(Transform::scale(-1.0, 1.0)).flip);
    }

    #[test]
    fn a_flower_is_kept_as_its_set_and_read_with_whats_missing_as_it_comes() {
        let mut flower = flower(FlowerStyle::CherryBlossom, 20.0);
        (flower.stem, flower.seed, flower.mode) = (true, 42, FlowerMode::Fill);
        let kept = serde_json::to_string(&flower).unwrap();
        assert!(
            kept.contains(r#""style":"cherry_blossom""#) && kept.contains(r#""seed":42"#),
            "{kept}"
        );
        assert_eq!(serde_json::from_str::<Flower>(&kept).unwrap(), flower);
        let bare: Flower = serde_json::from_str(r#"{"style":"sunflower","width":20.0}"#).unwrap();
        assert_eq!(
            (bare.style, bare.width, bare.petals),
            (FlowerStyle::Sunflower, 20.0, 12)
        );
        // Whatever it's set as, it's made of what it can be.
        let wild = Flower {
            width: f64::NAN,
            height: -4.0,
            petals: 9000,
            petal_width: 40.0,
            center_size: -1.0,
            leaf_count: 0,
            ..Flower::of(FlowerStyle::Sunflower)
        };
        let sound = wild.sound();
        assert_eq!(
            (sound.width, sound.height, sound.petals),
            (30.0, FLOWER_LEAST, PETALS.1)
        );
        assert_eq!((sound.petal_width, sound.center_size, sound.leaf_count), (2.0, 0.05, 1));
        assert!(!wild.made().parts.is_empty());
    }

    #[test]
    fn each_preset_is_a_flower_of_its_own_and_sews_cleanly() {
        let mut seen: Vec<Flower> = Vec::new();
        for preset in FlowerPreset::ALL {
            let flower = preset.flower(pt(4.0, 6.0));
            assert_eq!((flower.width, flower.height), preset.size(), "{preset:?}");
            assert_eq!((flower.style, flower.at), (preset.style(), pt(4.0, 6.0)), "{preset:?}");
            assert_eq!(FlowerPreset::of(&flower), Some(preset));
            for other in &seen {
                assert_ne!(preset.on(other), *other, "{preset:?}");
            }
            seen.push(flower.clone());
            let made = flower.made();
            assert!(petals(&made).len() >= 5 && made.part("center").is_some(), "{preset:?}");
            let design = design(made);
            let sewn = plan::plan(&design);
            assert!(sewn.notes.is_empty(), "{preset:?}: {:?}", sewn.notes);
            let issues = checks::check(&design, &sewn);
            assert!(issues.is_empty(), "{preset:?}: {issues:?}");
            // Put on a flower somewhere else, larger and turned, with a
            // stem: that flower, set as the preset.
            let there = Flower {
                at: pt(-20.0, 3.0),
                width: 30.0,
                height: 26.0,
                turn: 30.0,
                stem: true,
                ..Flower::of(FlowerStyle::Sunflower)
            };
            let set = preset.on(&there);
            assert_eq!(
                (set.at, set.width, set.height, set.turn, set.stem),
                (pt(-20.0, 3.0), 30.0, 26.0, 30.0, true)
            );
            assert_eq!(FlowerPreset::of(&set), Some(preset));
        }
        // Each style has a preset of its own.
        let styles: Vec<FlowerStyle> = FlowerPreset::ALL.iter().map(|preset| preset.style()).collect();
        for style in FlowerStyle::ALL {
            assert!(styles.contains(&style), "{style:?}");
        }
        assert_eq!(FlowerPreset::TinyBabyFlower.size(), (6.0, 6.0));
        assert_eq!(FlowerPreset::Sunflower.flower(Point::ZERO).petals, 18);
        // A palette sets the threads, and nothing else.
        let daisy = Flower::of(FlowerStyle::Daisy);
        assert_eq!(FlowerPalette::of(&daisy), Some(FlowerPalette::ClassicWildflower));
        for palette in FlowerPalette::ALL {
            let set = palette.on(&daisy);
            assert_eq!(FlowerPalette::of(&set), Some(palette));
            assert_eq!(colored(&set, FlowerPalette::ClassicWildflower.threads()), daisy);
        }
        let neutral = FlowerPalette::MinimalistNeutral.on(&daisy);
        assert_eq!(neutral.petal_thread, neutral.leaf_thread);
    }

    #[test]
    fn a_sliver_filled_between_two_petals_is_one_wider_than_two_edges_touching() {
        // Closing the gaps between petals leaves threads along their
        // edges no wider than drawing them twice: whether one of them
        // touches both petals is the last place of a sine, which isn't
        // the same on every system, and one that does would widen the
        // petal. Only a sliver wider than edges that touch is one.
        for (style, across) in [
            (FlowerStyle::ForgetMeNot, 35.0),
            (FlowerStyle::CherryBlossom, 25.0),
            (FlowerStyle::Daisy, 35.0),
        ] {
            let flower = flower(style, across);
            let mut made = FlowerMade::default();
            let petals = flower.petals_made(flower.level(), &mut made);
            let radii = (flower.center_size * across / 2.0, flower.center_size * across / 2.0);
            let center = oval(Point::ZERO, radii);
            for (i, petal) in petals.iter().enumerate() {
                let next = &petals[(i + 1) % petals.len()];
                let found = slivers(&petal.area, &next.area, Some(&center));
                for piece in &found.polygons {
                    let piece = Area {
                        polygons: vec![piece.clone()],
                    };
                    assert!(
                        piece.offset(-0.05).area() >= 0.01,
                        "{style:?} petal {}: a sliver of {} mm² nowhere wider than 0.1 mm",
                        i + 1,
                        piece.area()
                    );
                }
            }
        }
    }

    #[test]
    fn a_flower_made_a_last_digit_larger_or_smaller_is_the_same_flower() {
        // The sines and powers a flower is worked out from don't come out
        // the same to the last place on every system: a flower made a
        // few last digits larger stands in for that here, each style at
        // each of the sampler's sizes, and the 35 mm forget-me-not from
        // one to forty last digits larger and smaller (on Linux and
        // Windows its petals reached up to half a millimetre further
        // than on the Mac). Each has the same parts as the flower it is,
        // each sewn the same way and reaching as far, handles and all, to
        // a fiftieth of a millimetre. (Larger, not smaller: a flower a hair
        // under 8 mm across is rightly made with the least detail, and a
        // wildflower or a cherry blossom a hair under 5 mm has a center
        // too small to sew, as its size says alike everywhere.)
        const LARGER: [i32; 5] = [1, 4, 9, 23, 37];
        let same = |style: FlowerStyle, across: f64, offs: &[i32]| -> Vec<String> {
            let made = flower(style, across).made();
            let mut off: Vec<String> = Vec::new();
            for &k in offs {
                let wobbled = flower(style, across * (1.0 + f64::from(k) * 1e-15)).made();
                let at = format!("{style:?} {across} mm, {k} last digits off");
                if wobbled.keys() != made.keys() || wobbled.left_out != made.left_out {
                    off.push(format!("{at}: {:?}, and {:?}", made.keys(), wobbled.keys()));
                    continue;
                }
                for ((key, one), (_, other)) in made.parts.iter().zip(&wobbled.parts) {
                    let (a, b) = (one.path.bounds(), other.path.bounds());
                    if kind(one) != kind(other) || a.min.distance(b.min) >= 0.02 || a.max.distance(b.max) >= 0.02 {
                        off.push(format!(
                            "{at}: {key} a {} from {:?} to {:?}, and a {} from {:?} to {:?}",
                            kind(one),
                            a.min,
                            a.max,
                            kind(other),
                            b.min,
                            b.max
                        ));
                    }
                }
            }
            off
        };
        // (A style to a thread, and the forget-me-not's forty either way
        // in one of its own.)
        let off: Vec<String> = std::thread::scope(|scope| {
            let either_way: Vec<i32> = (-40..=40).filter(|k| *k != 0).collect();
            let mut each = vec![scope.spawn(move || same(FlowerStyle::ForgetMeNot, 35.0, &either_way))];
            for style in FlowerStyle::ALL {
                each.push(scope.spawn(move || {
                    let sizes = [5.0, 8.0, 12.0, 18.0, 25.0, 35.0];
                    sizes
                        .into_iter()
                        .flat_map(|across| same(style, across, &LARGER))
                        .collect()
                }));
            }
            (each.into_iter())
                .flat_map(|flowers| flowers.join().expect("the flowers made"))
                .collect()
        });
        assert!(off.is_empty(), "{} parts not the same:\n{}", off.len(), off.join("\n"));
    }

    #[test]
    fn a_center_too_small_to_fill_is_sewn_in_stitches_that_hold() {
        // A wildflower 5 mm across has a center a millimetre across: in
        // a thread of its own, its stitches are enough, and long enough,
        // to hold, none shorter than the shortest sewn.
        for style in [FlowerStyle::Wildflower, FlowerStyle::CherryBlossom] {
            let made = flower(style, 5.0).made();
            let center = made.part("center").expect("a center").clone();
            let mut alone = Design::new("center");
            alone.add(center);
            let sewn = plan::plan(&alone);
            let runs: Vec<&plan::Run> = sewn.blocks.iter().flat_map(|block| &block.runs).collect();
            assert_eq!(runs.len(), 1, "{style:?}");
            let points = &runs[0].points;
            let length: f64 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
            assert!(
                points.len() > checks::SHORT_RUN_STITCHES && length >= checks::SHORT_RUN_LENGTH,
                "{style:?}: {} stitches, {length} mm",
                points.len() - 1
            );
            let issues = checks::check(&alone, &sewn);
            assert!(
                !(issues.iter()).any(|issue| matches!(
                    issue.problem,
                    checks::Problem::ShortRun { .. }
                        | checks::Problem::Knot { .. }
                        | checks::Problem::ShortStitch { .. }
                        | checks::Problem::TinyStitches { .. }
                )),
                "{style:?}: {issues:?}"
            );
        }
    }

    /// Where a flower's handle is on the cloth.
    fn handle(flower: &Flower, which: FlowerHandle) -> Point {
        (flower.handles().into_iter())
            .find_map(|(handle, at)| (handle == which).then_some(at))
            .unwrap_or_else(|| panic!("a handle for {which:?}"))
    }

    fn handles(flower: &Flower) -> Vec<FlowerHandle> {
        flower.handles().into_iter().map(|(handle, _)| handle).collect()
    }

    /// The flower with what's given of `now` and all else of `was`: what
    /// a handle should have changed, and nothing more.
    fn only(was: &Flower, now: &Flower, set: impl Fn(&mut Flower, &Flower)) {
        let mut expected = was.clone();
        set(&mut expected, now);
        assert_eq!(*now, expected);
    }

    #[test]
    fn a_flowers_handles_are_on_what_each_sets_and_only_where_it_has_it() {
        use std::f64::consts::FRAC_1_SQRT_2;
        let mut daisy = flower(FlowerStyle::Daisy, 18.0);
        daisy.variation = 0.0;
        // With no stem: the head's, the petals', the center's size and
        // where it is; in the order they make room for each other.
        assert_eq!(
            handles(&daisy),
            [
                FlowerHandle::Head,
                FlowerHandle::Petal,
                FlowerHandle::CenterSize,
                FlowerHandle::CenterAt
            ]
        );
        // The head's on its edge, up and right of its middle.
        let head = handle(&daisy, FlowerHandle::Head);
        assert!(head.distance(AT + pt(9.0, -9.0) * FRAC_1_SQRT_2) < 1e-9, "{head:?}");
        // The petals' where the first begins, straight up, as far in
        // from the edge as their length says.
        let petal = handle(&daisy, FlowerHandle::Petal);
        let root = AT + pt(0.0, -9.0 * (1.0 - daisy.petal_length));
        assert!(petal.distance(root) < 1e-9, "{petal:?} {root:?}");
        // The center's size on its edge across from it, and where it is
        // its middle.
        let size = handle(&daisy, FlowerHandle::CenterSize);
        assert!(size.distance(AT + pt(0.0, 9.0 * daisy.center_size)) < 1e-9, "{size:?}");
        assert!(handle(&daisy, FlowerHandle::CenterAt).distance(AT) < 1e-9);

        // Varied, it's the first petal made that the petals' handle is
        // on, where it begins; and the center's across from it still.
        let varied = Flower {
            variation: 0.6,
            seed: 7,
            ..daisy.clone()
        };
        let first = varied.petals_made(varied.level(), &mut FlowerMade::default())[0].root;
        let first = varied.frame().apply(first);
        let petal = handle(&varied, FlowerHandle::Petal);
        assert!(petal.distance(first) < 1e-3, "{petal:?} {first:?}");
        assert!(petal.x != AT.x);
        let size = handle(&varied, FlowerHandle::CenterSize);
        let (up, down) = ((petal - AT).normalized(), (size - AT).normalized());
        assert!((up.dot(down) + 1.0).abs() < 1e-9, "{up:?} {down:?}");

        // With a stem: its end, at its foot, and its curve, half way
        // down it, on it.
        let mut stemmed = daisy.clone();
        (stemmed.stem, stemmed.leaves) = (true, true);
        assert_eq!(
            handles(&stemmed),
            [
                FlowerHandle::Head,
                FlowerHandle::StemEnd,
                FlowerHandle::StemCurve,
                FlowerHandle::Petal,
                FlowerHandle::CenterSize,
                FlowerHandle::CenterAt
            ]
        );
        let made = stemmed.made();
        let stem = made.part("stem").unwrap();
        let end = handle(&stemmed, FlowerHandle::StemEnd);
        assert!(end.distance(AT + pt(0.0, 9.0 + 25.0)) < 1e-9, "{end:?}");
        assert!((stem.path.bounds().max.y - end.y).abs() < 0.05);
        let curve = handle(&stemmed, FlowerHandle::StemCurve);
        assert!((curve.y - (AT.y + 9.0 + 12.5)).abs() < 1e-9, "{curve:?}");
        assert!(covered(stem).contains(curve), "{curve:?}");
        assert!(curve.x > AT.x + 0.1, "bowed right: {curve:?}");

        // No center: none of its handles.
        let bare = Flower {
            center: false,
            ..stemmed.clone()
        };
        assert_eq!(
            handles(&bare),
            [
                FlowerHandle::Head,
                FlowerHandle::StemEnd,
                FlowerHandle::StemCurve,
                FlowerHandle::Petal
            ]
        );

        // Turned and turned over, they go with it.
        let by = Transform::rotate(40f64.to_radians())
            .then(Transform::scale(-1.0, 1.0))
            .about(AT);
        let there = stemmed.transformed(by);
        for ((which, was), (other, now)) in stemmed.handles().into_iter().zip(there.handles()) {
            assert_eq!(which, other);
            assert!(
                by.apply(was).distance(now) < 1e-6,
                "{which:?}: {:?} {now:?}",
                by.apply(was)
            );
        }
    }

    #[test]
    fn each_handle_taken_elsewhere_sets_what_it_sets_and_nothing_else() {
        let mut daisy = flower(FlowerStyle::Daisy, 18.0);
        (daisy.stem, daisy.leaves) = (true, true);
        // (Turned, so it's along its own lines that they go.)
        let turn = Transform::rotate(30f64.to_radians());
        let flower = daisy.transformed(turn.about(AT));
        let way = |from: Point, to: Point| (to - from).normalized();

        // The head, out half as far again from its middle: half as large
        // again, each way, about its middle; its stem as long.
        let head = handle(&flower, FlowerHandle::Head);
        let to = AT + (head - AT) * 1.5;
        let larger = flower.handled(FlowerHandle::Head, to);
        assert!((larger.width - 27.0).abs() < 1e-9 && (larger.height - 27.0).abs() < 1e-9);
        only(&flower, &larger, |f, now| (f.width, f.height) = (now.width, now.height));
        assert!(handle(&larger, FlowerHandle::Head).distance(to) < 1e-9);
        // (Taken aside of its line, as far as it's gone along it.)
        let aside = flower.handled(FlowerHandle::Head, to + way(AT, head).perp() * 2.0);
        assert!((aside.width - 27.0).abs() < 1e-9);
        // Not as wide as tall: as it's proportioned.
        let oval = Flower {
            height: 9.0,
            ..flower.clone()
        };
        let head = handle(&oval, FlowerHandle::Head);
        let half = oval.handled(FlowerHandle::Head, AT + (head - AT) * 0.5);
        assert!((half.width - 9.0).abs() < 1e-9 && (half.height - 4.5).abs() < 1e-9);

        // The petals', a millimetre in toward the middle: they begin a
        // ninth of the way further in; the head as large.
        let petal = handle(&flower, FlowerHandle::Petal);
        let to = petal + way(petal, AT) * 1.0;
        let longer = flower.handled(FlowerHandle::Petal, to);
        assert!((longer.petal_length - (flower.petal_length + 1.0 / 9.0)).abs() < 1e-9);
        only(&flower, &longer, |f, now| f.petal_length = now.petal_length);
        assert!(handle(&longer, FlowerHandle::Petal).distance(to) < 1e-6);

        // The center's size, 0.9 mm out: a tenth of the head larger.
        let size = handle(&flower, FlowerHandle::CenterSize);
        let to = size + way(AT, size) * 0.9;
        let wider = flower.handled(FlowerHandle::CenterSize, to);
        assert!((wider.center_size - (flower.center_size + 0.1)).abs() < 1e-9);
        only(&flower, &wider, |f, now| f.center_size = now.center_size);
        assert!(handle(&wider, FlowerHandle::CenterSize).distance(to) < 1e-6);

        // Where the center is: it's made there, its size's handle with it.
        let to = AT + turn.apply_vector(pt(1.8, -0.9));
        let moved = flower.handled(FlowerHandle::CenterAt, to);
        assert!(
            moved.center_offset.distance(pt(0.2, -0.1)) < 1e-9,
            "{:?}",
            moved.center_offset
        );
        only(&flower, &moved, |f, now| f.center_offset = now.center_offset);
        assert!(handle(&moved, FlowerHandle::CenterAt).distance(to) < 1e-9);
        let made = middle(&covered(moved.made().part("center").unwrap()));
        assert!(made.distance(to) < 0.05, "{made:?} {to:?}");
        let size = handle(&moved, FlowerHandle::CenterSize) - handle(&flower, FlowerHandle::CenterSize);
        assert!(size.distance(to - AT) < 1e-9);

        // The stem's end, 5 mm further: 5 mm longer, its foot there.
        let end = handle(&flower, FlowerHandle::StemEnd);
        let to = end + way(AT, end) * 5.0;
        let long = flower.handled(FlowerHandle::StemEnd, to);
        assert!((long.stem_length - 30.0).abs() < 1e-9);
        only(&flower, &long, |f, now| f.stem_length = now.stem_length);
        assert!(handle(&long, FlowerHandle::StemEnd).distance(to) < 1e-9);

        // Its curve, half a millimetre across: it bows as far, its handle
        // there, on it.
        let curve = handle(&flower, FlowerHandle::StemCurve);
        let to = curve + way(AT, end).perp() * 0.5;
        let bowed = flower.handled(FlowerHandle::StemCurve, to);
        assert!(bowed.stem_curve != flower.stem_curve);
        only(&flower, &bowed, |f, now| f.stem_curve = now.stem_curve);
        assert!(handle(&bowed, FlowerHandle::StemCurve).distance(to) < 1e-6);
        let stem = covered(bowed.made().part("stem").unwrap());
        assert!(stem.contains(to));

        // Each the same, taken there again.
        for (which, at) in flower.handles() {
            let to = at + pt(0.7, 0.4);
            assert_eq!(flower.handled(which, to), flower.handled(which, to), "{which:?}");
        }
    }

    #[test]
    fn a_handle_taken_too_far_is_held_to_what_the_panel_allows() {
        let mut daisy = flower(FlowerStyle::Daisy, 18.0);
        (daisy.stem, daisy.height) = (true, 9.0);
        let head = |by: f64| {
            let at = handle(&daisy, FlowerHandle::Head);
            daisy.handled(FlowerHandle::Head, AT + (at - AT) * by)
        };
        // The head from 3 to 150 mm, the larger way as far as the one and
        // the smaller as far as the other, as it's proportioned.
        let large = head(100.0);
        assert_eq!(large.width, FLOWER_MOST);
        assert!((large.height - 75.0).abs() < 1e-9, "{}", large.height);
        for small in [head(0.01), head(-1.0)] {
            assert_eq!(small.height, FLOWER_LEAST);
            assert!((small.width - 6.0).abs() < 1e-9, "{}", small.width);
        }
        // The petals from the middle to a fifth of the way in.
        let petal = handle(&daisy, FlowerHandle::Petal);
        let most = daisy.handled(FlowerHandle::Petal, AT + (AT - petal));
        assert_eq!(most.petal_length, PETAL_LENGTHS.1);
        let least = daisy.handled(FlowerHandle::Petal, AT + (petal - AT) * 50.0);
        assert_eq!(least.petal_length, PETAL_LENGTHS.0);
        // The center from 5 to 80% of the head.
        let size = handle(&daisy, FlowerHandle::CenterSize);
        assert_eq!(daisy.handled(FlowerHandle::CenterSize, AT).center_size, CENTER_SIZES.0);
        let big = daisy.handled(FlowerHandle::CenterSize, AT + (size - AT) * 50.0);
        assert_eq!(big.center_size, CENTER_SIZES.1);
        // Where it is, half the way to the head's edge at most, each way.
        let off = daisy.handled(FlowerHandle::CenterAt, AT + pt(-40.0, 30.0));
        assert_eq!(off.center_offset, pt(-CENTER_AWAY, CENTER_AWAY));
        // The stem from 2 to 100 mm: the panel's, not the 150 a flower
        // resized whole may have.
        let up = daisy.handled(FlowerHandle::StemEnd, AT);
        assert_eq!(up.stem_length, STEM_LENGTHS.0);
        let down = daisy.handled(FlowerHandle::StemEnd, AT + pt(0.0, 500.0));
        assert_eq!(down.stem_length, STEM_LENGTHS.1);
        // Its curve, all the way either way at most.
        let curve = handle(&daisy, FlowerHandle::StemCurve);
        assert_eq!(
            daisy.handled(FlowerHandle::StemCurve, curve + pt(50.0, 0.0)).stem_curve,
            1.0
        );
        assert_eq!(
            daisy.handled(FlowerHandle::StemCurve, curve - pt(50.0, 0.0)).stem_curve,
            -1.0
        );
        // Nowhere at all, nothing's changed.
        for (which, _) in daisy.handles() {
            let nowhere = pt(f64::NAN, 2.0);
            assert_eq!(daisy.handled(which, nowhere), daisy, "{which:?}");
        }
        // Where each can go: along its line, from where it sets the least
        // to where it sets the most; the center's middle within its box.
        // Taken past an end, it stays there.
        for (which, _) in daisy.handles() {
            let reach = daisy.handle_reach(which);
            let ends = match which {
                FlowerHandle::CenterAt => 4,
                _ => 2,
            };
            assert_eq!(reach.len(), ends, "{which:?}");
            let at = |to: Point| handle(&daisy.handled(which, to), which);
            for (end, from) in [(reach[0], reach[1]), (reach[1], reach[0])] {
                assert!(at(end).distance(end) < 1e-6, "{which:?}: {:?} {end:?}", at(end));
                let past = end + (end - from) * 3.0;
                assert!(at(past).distance(end) < 1e-6, "{which:?}: {:?} {end:?}", at(past));
            }
        }
        assert!((daisy.handle_reach(FlowerHandle::StemEnd)[1].y - (AT.y + 4.5 + 100.0)).abs() < 1e-9);
    }

    #[test]
    fn a_center_moved_off_the_middle_is_made_there_kept_and_set_back_by_a_style() {
        let mut sunflower = flower(FlowerStyle::Sunflower, 30.0);
        sunflower.center_offset = pt(0.2, -0.1);
        // Made there, with its border round it.
        let made = sunflower.made();
        let there = AT + pt(3.0, -1.5);
        let center = middle(&covered(made.part("center").unwrap()));
        assert!(center.distance(there) < 0.05, "{center:?}");
        let border = made.part("border").unwrap().path.bounds().center();
        assert!(border.distance(there) < 0.05, "{border:?}");
        // Sewn with nothing to tell of.
        let design = design(made);
        let sewn = plan::plan(&design);
        assert!(sewn.notes.is_empty(), "{:?}", sewn.notes);
        let issues: Vec<checks::Issue> = (checks::check(&design, &sewn).into_iter())
            .filter(|issue| {
                !matches!(
                    issue.problem,
                    checks::Problem::OffCenter { .. } | checks::Problem::OutsideHoop
                )
            })
            .collect();
        assert!(issues.is_empty(), "{issues:?}");
        // Kept where it's off the middle; in the middle, nothing's said
        // of it, and read with nothing said, it's in the middle.
        let kept = serde_json::to_string(&sunflower).unwrap();
        assert!(kept.contains("center_offset"), "{kept}");
        assert_eq!(serde_json::from_str::<Flower>(&kept).unwrap(), sunflower);
        let plain = serde_json::to_string(&flower(FlowerStyle::Sunflower, 30.0)).unwrap();
        assert!(!plain.contains("center_offset"), "{plain}");
        let bare: Flower = serde_json::from_str(r#"{"style":"daisy"}"#).unwrap();
        assert_eq!(bare.center_offset, Point::ZERO);
        // Held to half the way to the edge, each way.
        let wild = Flower {
            center_offset: pt(3.0, f64::NAN),
            ..sunflower.clone()
        };
        assert_eq!(wild.sound().center_offset, pt(CENTER_AWAY, 0.0));
        // A style, or a preset, has its center in the middle.
        assert_eq!(sunflower.styled(FlowerStyle::Daisy).center_offset, Point::ZERO);
        assert_eq!(FlowerPreset::Sunflower.on(&sunflower).center_offset, Point::ZERO);
        // Moved, turned and resized whole, it's where it was in the head.
        let by = Transform::rotate(90f64.to_radians()).about(AT);
        let turned = sunflower.transformed(by);
        assert_eq!(turned.center_offset, sunflower.center_offset);
        let center = middle(&covered(turned.made().part("center").unwrap()));
        assert!(center.distance(by.apply(there)) < 0.05, "{center:?}");
    }
}
