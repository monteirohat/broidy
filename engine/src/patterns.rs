//! The engine's patterns: ready drawings to sew over an area, in
//! folders, and the patterns of sashiko with them.
//!
//! A pattern is sewn one of two ways ([`PatternMode`]): its lines in a
//! running stitch, an open cover (a motif fill, or a sashiko); or worked
//! into a fill, the needle going down wherever a row crosses one of its
//! lines, so it shows as lines of needle points in a fill that covers
//! the cloth all the same ([`FillStitch::texture`]).
//!
//! A drawing is one line from the left of its box to the right, ending
//! as high as it starts, so its copies in a row are one line of thread:
//! what stands on the row's line (a tulip on its stem, a heart on its
//! point) or hangs from it (a star, a drop) is gone round and left by
//! the place it was come to. Lattices come of the layout: a zigzag laid
//! as bricks is diamonds.
//!
//! A design has patterns of its own beside these ([`OwnPattern`], in
//! [`Design::patterns`]): a figure kept under a name, in a folder. One
//! is made of a pattern that's sewn, its points moved; what's sewn with
//! it is named for it, and changes with it.

use crate::geom::{Path, Point, Rect, Transform, pt};
use crate::model::{
    Design, FillStitch, FillTexture, Motif, MotifLayout, MotifStitch, Object, ObjectId, OwnPattern, PatternMode,
    SashikoPattern, SashikoStitch, Stitch,
};
use crate::stitch::{motif, sashiko};

/// The folders the patterns are in, in the order they're offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Folder {
    Lines,
    Geometric,
    Decorative,
    Floral,
    Nature,
    Texture,
    Sashiko,
}

impl Folder {
    pub const ALL: [Folder; 7] = [
        Folder::Lines,
        Folder::Geometric,
        Folder::Decorative,
        Folder::Floral,
        Folder::Nature,
        Folder::Texture,
        Folder::Sashiko,
    ];

    /// What it's asked for by.
    pub fn name(self) -> &'static str {
        match self {
            Folder::Lines => "lines",
            Folder::Geometric => "geometric",
            Folder::Decorative => "decorative",
            Folder::Floral => "floral",
            Folder::Nature => "nature",
            Folder::Texture => "texture",
            Folder::Sashiko => "sashiko",
        }
    }
}

/// One of the engine's patterns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pattern {
    /// What it's kept and asked for by: "hearts", "asanoha".
    pub name: &'static str,
    pub folder: Folder,
    drawing: Drawing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Drawing {
    /// One of the figures the engine has always had: how wide it's
    /// sewn to begin with, mm, and how far apart its rows are, in
    /// widths (0: as far as it's tall).
    Own(Motif, f64, f64),
    /// A drawing: its line as path data, in units of its own.
    Tile {
        d: &'static str,
        /// How wide it's sewn to begin with, mm.
        size: f64,
        layout: MotifLayout,
        /// How far apart its copies are, across and down, in the
        /// drawing's units. (0, 0): as far as it's wide and tall.
        step: (f64, f64),
    },
    Sashiko(SashikoPattern),
}

const fn own(name: &'static str, figure: Motif, size: f64, rows: f64) -> Pattern {
    Pattern {
        name,
        folder: Folder::Lines,
        drawing: Drawing::Own(figure, size, rows),
    }
}

const fn tile(
    name: &'static str,
    folder: Folder,
    size: f64,
    layout: MotifLayout,
    step: (f64, f64),
    d: &'static str,
) -> Pattern {
    Pattern {
        name,
        folder,
        drawing: Drawing::Tile { d, size, layout, step },
    }
}

const fn of_sashiko(name: &'static str, pattern: SashikoPattern) -> Pattern {
    Pattern {
        name,
        folder: Folder::Sashiko,
        drawing: Drawing::Sashiko(pattern),
    }
}

use Folder::{Decorative, Floral, Geometric, Lines, Nature, Texture};
use MotifLayout::{Brick, Grid};

/// As far apart as it's wide and tall.
const OWN: (f64, f64) = (0.0, 0.0);

/// Every pattern, folder by folder.
pub static PATTERNS: [Pattern; 56] = [
    own("wave", Motif::Wave, 6.0, 0.0),
    own("zigzag", Motif::Chevron, 6.0, 0.0),
    own("scallop", Motif::Scallop, 6.0, 0.0),
    own("loop", Motif::Loop, 6.0, 0.0),
    own("steps", Motif::Steps, 6.0, 1.2),
    tile("arches", Lines, 5.0, Grid, OWN, "M0 6 C0 3 1.5 1 3 0 C4.5 1 6 3 6 6"),
    tile("pickets", Lines, 4.0, Grid, (4.0, 8.0), "M0 7 H1 V2 L2 0 L3 2 V7 H4"),
    tile(
        "vine",
        Lines,
        10.0,
        Grid,
        (10.0, 8.0),
        "M0 2.5 C1 2.5 1.5 1 2.5 1 C2.2 0 3 -1 3.8 -0.6 C4 0.2 3.4 0.9 2.5 1 C3.5 1 4 2.5 5 2.5 \
         C6 2.5 6.5 4 7.5 4 C7.2 5 8 6 8.8 5.6 C9 4.8 8.4 4.1 7.5 4 C8.5 4 9 2.5 10 2.5",
    ),
    tile("diamonds", Geometric, 6.0, Brick, OWN, "M0 3 L3 0 L6 3"),
    tile(
        "hexagons",
        Geometric,
        6.0,
        Brick,
        OWN,
        "M0 1.732 L1 0 L3 0 L4 1.732 L6 1.732",
    ),
    tile(
        "triangles",
        Geometric,
        6.0,
        Brick,
        OWN,
        "M0 4 L2.31 0 L4.62 4 L0 4 L4.62 4",
    ),
    tile("squares", Geometric, 6.0, Grid, OWN, "M0 2 V0 H2 V2 H4"),
    tile(
        "pyramids",
        Geometric,
        7.0,
        Brick,
        OWN,
        "M0 3 V2 H1 V1 H2 V0 H3 V1 H4 V2 H5 V3 H6",
    ),
    tile(
        "arrows",
        Geometric,
        6.0,
        Grid,
        (6.0, 5.0),
        "M0 3 H5 L3 1 L5 3 L3 5 L5 3 H6",
    ),
    tile(
        "crosses",
        Geometric,
        6.0,
        Brick,
        (5.0, 4.0),
        "M0 3 H1 V2.5 H2 V1.5 H3 V2.5 H4 V3.5 H3 V4.5 H2 V3.5 H1 V3 H5",
    ),
    tile(
        "hearts",
        Decorative,
        8.0,
        Brick,
        (8.0, 8.4),
        "M0 7 H4 C4 7 0.6 4.6 0.6 2.4 C0.6 0.2 3.4 -0.2 4 2 C4.6 -0.2 7.4 0.2 7.4 2.4 C7.4 4.6 4 7 4 7 H8",
    ),
    tile(
        "stars",
        Decorative,
        8.0,
        Brick,
        (8.0, 7.8),
        "M0 0.2 H4 L4.88 2.59 L7.42 2.69 L5.43 4.26 L6.12 6.71 L4 5.3 L1.88 6.71 L2.57 4.26 L0.58 2.69 \
         L3.12 2.59 L4 0.2 H8",
    ),
    tile(
        "bows",
        Decorative,
        9.0,
        Brick,
        (8.0, 6.4),
        "M0 3 H4 C3 1 1.5 0.5 1 1 C0.5 1.6 0.5 4.4 1 5 C1.5 5.5 3 5 4 3 C5 1 6.5 0.5 7 1 C7.5 1.6 7.5 4.4 7 5 \
         C6.5 5.5 5 5 4 3 H8",
    ),
    tile(
        "sparkles",
        Decorative,
        7.0,
        Brick,
        (7.0, 7.2),
        "M0 0.5 H3.5 Q3.9 2.9 6.5 3.5 Q3.9 4.1 3.5 6.5 Q3.1 4.1 0.5 3.5 Q3.1 2.9 3.5 0.5 H7",
    ),
    tile(
        "crowns",
        Decorative,
        8.0,
        Brick,
        (10.0, 6.8),
        "M0 6 H8 L8.6 1.8 L6.6 3.8 L5 1 L3.4 3.8 L1.4 1.8 L2 6 H10",
    ),
    tile(
        "moons",
        Decorative,
        7.0,
        Brick,
        (7.0, 6.6),
        "M0 0.9 H5 A3 3 0 1 0 5 6.1 A2.864 2.864 0 0 1 5 0.9 H7",
    ),
    tile(
        "drops",
        Decorative,
        6.0,
        Brick,
        (6.0, 7.8),
        "M0 0.5 H3 C3 0.5 0.8 3.6 0.8 5 C0.8 6.3 1.8 7.2 3 7.2 C4.2 7.2 5.2 6.3 5.2 5 C5.2 3.6 3 0.5 3 0.5 H6",
    ),
    tile(
        "bells",
        Decorative,
        7.0,
        Brick,
        (7.0, 6.4),
        "M0 0.6 H3.5 C2.4 0.6 2 1.6 2 3 C2 4.6 1.4 5.4 0.8 5.9 H6.2 C5.6 5.4 5 4.6 5 3 C5 1.6 4.6 0.6 3.5 0.6 H7",
    ),
    tile(
        "daisies",
        Floral,
        8.0,
        Brick,
        (8.0, 9.6),
        "M0 9 H4 V4.8 A1 1 0 1 1 2.61 4 A1 1 0 1 1 2.61 2.4 A1 1 0 1 1 4 1.6 A1 1 0 1 1 5.39 2.4 \
         A1 1 0 1 1 5.39 4 A1 1 0 1 1 4 4.8 V9 H8",
    ),
    tile(
        "tulips",
        Floral,
        7.0,
        Brick,
        (7.0, 8.8),
        "M0 9 H3.5 V5.5 C1.6 5.5 1 3.6 1.2 1.2 L2.35 2.7 L3.5 0.8 L4.65 2.7 L5.8 1.2 C6 3.6 5.4 5.5 3.5 5.5 V9 H7",
    ),
    tile(
        "buds",
        Floral,
        6.0,
        Brick,
        (6.0, 9.0),
        "M0 9 H3 V7.4 C3.2 6.5 4.2 6 5 6 C4.9 6.8 4 7.4 3 7.4 V5.5 C1.6 4.8 1.4 2.6 3 0.6 C4.6 2.6 4.4 4.8 3 5.5 \
         V9 H6",
    ),
    tile(
        "lotus",
        Floral,
        8.0,
        Brick,
        (8.0, 6.2),
        "M0 6 H4 Q1.4 6 0.2 3.4 Q1.6 3.4 2.4 4.4 Q2.6 2.4 4 0.5 Q5.4 2.4 5.6 4.4 Q6.4 3.4 7.8 3.4 Q6.6 6 4 6 H8",
    ),
    tile(
        "lavender",
        Floral,
        5.0,
        Brick,
        (5.0, 9.2),
        "M0 9 H2.5 V5 Q1 4.6 1.4 3.6 Q1.8 3.4 2 3.6 Q1 2.9 1.5 2 Q2 1.8 2.2 2.1 Q1.8 1.2 2.5 0.4 Q3.2 1.2 2.8 2.1 \
         Q3 1.8 3.5 2 Q4 2.9 3 3.6 Q3.2 3.4 3.6 3.6 Q4 4.6 2.5 5 V9 H5",
    ),
    tile(
        "clover",
        Floral,
        8.0,
        Brick,
        (8.0, 9.0),
        "M0 9 H4 V5.2 C2.6 6.4 0.4 5.6 0.6 3.9 C0.8 2.4 3 2.6 4 5.2 C2 3 2.4 0.6 4 0.6 C5.6 0.6 6 3 4 5.2 \
         C5 2.6 7.2 2.4 7.4 3.9 C7.6 5.6 5.4 6.4 4 5.2 V9 H8",
    ),
    tile(
        "roses",
        Floral,
        8.0,
        Brick,
        (8.0, 7.4),
        "M0 4 A3.5 3.5 0 0 1 7 4 A2.5 2.5 0 0 1 2 4 A1.5 1.5 0 0 1 5 4 A0.5 0.5 0 0 1 4 4 A0.5 0.5 0 0 0 3 4 \
         A1.5 1.5 0 0 0 6 4 A2.5 2.5 0 0 0 1 4 A3.5 3.5 0 0 0 8 4",
    ),
    tile(
        "sprigs",
        Floral,
        7.0,
        Brick,
        (7.0, 9.4),
        "M0 9 H3.5 V7 C2.4 7 1.2 6.2 1 5 C2.2 5 3.3 5.8 3.5 7 V4.6 C2.4 4.6 1.2 3.8 1 2.6 C2.2 2.6 3.3 3.4 3.5 4.6 \
         V3 C2.7 2.2 2.7 1 3.5 0.2 C4.3 1 4.3 2.2 3.5 3 V4.6 C3.7 3.4 4.8 2.6 6 2.6 C5.8 3.8 4.6 4.6 3.5 4.6 \
         V7 C3.7 5.8 4.8 5 6 5 C5.8 6.2 4.6 7 3.5 7 V9 H7",
    ),
    tile(
        "leaves",
        Nature,
        8.0,
        Brick,
        (8.0, 5.0),
        "M0 3 H0.5 C2.5 0.2 5.5 0.2 7.5 3 C5.5 5.8 2.5 5.8 0.5 3 H8",
    ),
    tile(
        "mountains",
        Nature,
        10.0,
        Brick,
        (10.0, 6.4),
        "M0 6 L2.6 1.8 L3.8 3.6 L5.8 0.4 L9.4 6 H10",
    ),
    tile(
        "pines",
        Nature,
        8.0,
        Brick,
        (8.0, 9.4),
        "M0 9 H3.6 V7.6 H1 L2.8 5.4 H1.8 L3.3 3.2 H2.5 L4 0.4 L5.5 3.2 H4.7 L6.2 5.4 H5.2 L7 7.6 H4.4 V9 H8",
    ),
    tile(
        "mushrooms",
        Nature,
        8.0,
        Brick,
        (9.5, 8.0),
        "M0 7 H3 V4 H0.8 C0.8 1.6 2.4 0.5 4 0.5 C5.6 0.5 7.2 1.6 7.2 4 H5 V7 H8",
    ),
    tile(
        "crests",
        Nature,
        8.0,
        Grid,
        (8.0, 5.4),
        "M0 5 C2 5 3 3.5 3.6 2 C4.2 0.5 6 0.4 6.4 1.6 C6.7 2.5 5.8 3 5.4 2.4 C6 4 7 5 8 5",
    ),
    tile(
        "suns",
        Nature,
        9.0,
        Brick,
        (9.0, 4.2),
        "M0 5 H1.1 L2.09 4.35 L1.56 3.3 L2.73 3.23 L2.8 2.06 L3.85 2.59 L4.5 1.6 L5.15 2.59 L6.2 2.06 \
         L6.27 3.23 L7.44 3.3 L6.91 4.35 L7.9 5 H6.2 A1.7 1.7 0 0 0 2.8 5 H9",
    ),
    tile(
        "clouds",
        Nature,
        10.0,
        Brick,
        (11.0, 6.4),
        "M0 6 H8.6 C10.2 6 10.2 3.8 8.4 3.6 C8.6 1.8 6 1.2 5.2 2.6 C4.4 1.2 2 1.6 2.2 3.4 C0.6 3.4 0.4 6 2 6 H11",
    ),
    tile(
        "fish",
        Nature,
        8.0,
        Brick,
        (8.0, 5.8),
        "M0 5.6 H3.4 C2 5.6 1 4.6 0.5 3.2 C1.6 0.6 4.6 0.4 6.2 3.2 L7.7 1.5 V4.9 L6.2 3.2 C5.4 4.8 4.4 5.6 3.4 5.6 H8",
    ),
    tile(
        "pebbles",
        Texture,
        8.0,
        Brick,
        (8.0, 5.2),
        "M0 5 H2.5 A2.3 2.3 0 1 1 2.5 0.4 A2.3 2.3 0 1 1 2.5 5 H6.4 A1.4 1.4 0 1 1 6.4 2.2 A1.4 1.4 0 1 1 6.4 5 H8",
    ),
    tile("ripples", Texture, 5.0, Grid, (4.0, 1.2), "M0 1 Q1 0 2 1 Q3 2 4 1"),
    tile("herringbone", Texture, 5.0, Grid, (4.0, 1.0), "M0 2 L2 0 L4 2"),
    tile(
        "basket",
        Texture,
        7.0,
        Brick,
        (6.0, 3.0),
        "M0 0.5 H2.5 V1.5 H0.5 V2.5 H3.5 V0.5 H4.5 V2.5 H5.5 V0.5 H6",
    ),
    tile(
        "stipple",
        Texture,
        9.0,
        Grid,
        (8.0, 6.0),
        "M0 3 C1 1 2 1 2 2.5 C2 4 0.8 4.4 1.4 5.4 C2 6.4 3.6 5.6 3.6 4.4 C3.6 3 3 2.2 3.8 1.2 C4.6 0.2 6 1 5.6 2.4 \
         C5.2 3.8 6.4 4.4 6.2 5.2 C6 6 7.4 5.6 7.4 4.4 C7.4 3.6 7.4 3 8 3",
    ),
    tile("scales", Texture, 5.0, Brick, OWN, "M0 0 A2 2 0 0 0 4 0"),
    tile("bricks", Texture, 7.0, Brick, OWN, "M0 2 H3 V0 V2 H6"),
    of_sashiko("asanoha", SashikoPattern::Asanoha),
    of_sashiko("uroko", SashikoPattern::Uroko),
    of_sashiko("kikko", SashikoPattern::Kikko),
    of_sashiko("igeta", SashikoPattern::Igeta),
    of_sashiko("sayagata", SashikoPattern::Sayagata),
    of_sashiko("seigaiha", SashikoPattern::Seigaiha),
    of_sashiko("amime", SashikoPattern::Amime),
    of_sashiko("shippo", SashikoPattern::Shippo),
    of_sashiko("yabane", SashikoPattern::Yabane),
    of_sashiko("tatewaku", SashikoPattern::Tatewaku),
];

/// The pattern called `name`.
pub fn named(name: &str) -> Option<&'static Pattern> {
    PATTERNS.iter().find(|pattern| pattern.name == name)
}

/// The patterns in a folder, in the order they're offered.
pub fn in_folder(folder: Folder) -> impl Iterator<Item = &'static Pattern> {
    PATTERNS.iter().filter(move |pattern| pattern.folder == folder)
}

impl Pattern {
    /// The pattern of sashiko it is, if it's one.
    pub fn sashiko(&self) -> Option<SashikoPattern> {
        match self.drawing {
            Drawing::Sashiko(pattern) => Some(pattern),
            _ => None,
        }
    }

    /// The pattern a pattern of sashiko is.
    pub fn of_sashiko(pattern: SashikoPattern) -> &'static Pattern {
        (PATTERNS.iter())
            .find(|other| other.sashiko() == Some(pattern))
            .unwrap_or(&PATTERNS[0])
    }

    /// As a motif fill is set to sew it, as it first comes: its figure
    /// at its own size, its copies as far apart and laid out as suits
    /// it. None, of a pattern of sashiko.
    pub fn motif(&self) -> Option<MotifStitch> {
        let (figure, tile, layout) = match self.drawing {
            Drawing::Sashiko(_) => return None,
            Drawing::Own(figure, size, rows) => {
                let places: Vec<Point> = (motif::figure(figure).into_iter()).map(|at| at * size).collect();
                let corner = Rect::of(&places).min;
                let placed: Vec<Point> = places.iter().map(|&at| at - corner).collect();
                let tile = (rows > 0.0).then_some((size, size * rows));
                (Path::polyline(&placed, false), tile, MotifLayout::Grid)
            }
            Drawing::Tile { d, size, layout, step } => {
                let drawn = Path::from_svg(d).ok()?;
                let bounds = drawn.bounds();
                if bounds.width() < 1e-6 {
                    return None;
                }
                let by = size / bounds.width();
                let placed = drawn
                    .transformed(Transform::translate(pt(-bounds.min.x, -bounds.min.y)))
                    .transformed(Transform::scale(by, by));
                let tile = (step != OWN).then_some((step.0 * by, step.1 * by));
                (placed, tile, layout)
            }
        };
        // (As it's kept in a file, to the last place: so that one read
        // back is the same.)
        let figure = Path::from_svg(&figure.to_svg(5)).ok()?;
        Some(MotifStitch {
            figure: Some(figure),
            tile,
            layout: Some(layout),
            named: Some(self.name.to_string()),
            ..MotifStitch::default()
        })
    }

    /// The pattern as it's sewn to begin with, to be set from there.
    pub fn texture(&self) -> FillTexture {
        match self.drawing {
            Drawing::Sashiko(pattern) => FillTexture::Sashiko(SashikoStitch {
                pattern,
                ..SashikoStitch::default()
            }),
            _ => FillTexture::Motif(self.motif().unwrap_or_default()),
        }
    }

    /// The lines of the pattern over a box `width` by `height` mm, from
    /// the box's top left corner, as it first comes but `scale` times as
    /// large: for a picture of it to choose it by. (They may go past
    /// the box.)
    pub fn drawn_over(&self, width: f64, height: f64, scale: f64) -> Vec<Vec<Point>> {
        self.texture().drawn_over(width, height, scale)
    }
}

impl FillTexture {
    /// Which of the engine's patterns it is. None, of a figure drawn by
    /// hand.
    pub fn pattern(&self) -> Option<&'static Pattern> {
        match self {
            FillTexture::Sashiko(sashiko) => Some(Pattern::of_sashiko(sashiko.pattern)),
            FillTexture::Motif(motif) => motif.named.as_deref().and_then(named),
        }
    }

    /// Its lines over a box `width` by `height` mm, from the box's top
    /// left corner, `scale` times as large as it's set: for a picture of
    /// it. (They may go past the box.)
    pub fn drawn_over(&self, width: f64, height: f64, scale: f64) -> Vec<Vec<Point>> {
        match self {
            FillTexture::Sashiko(set) => {
                let size = set.size.unwrap_or(crate::model::defaults::SASHIKO_SIZE) * scale;
                sashiko::drawn_over(set.pattern, width, height, size)
            }
            FillTexture::Motif(set) => {
                let lines: Vec<Vec<Point>> = (set.lines().iter())
                    .map(|line| line.iter().map(|&at| at * scale).collect())
                    .collect();
                let tile = set.tile_laid();
                let bounds = Rect::new(pt(0.0, 0.0), pt(width, height));
                motif::laid(
                    &lines,
                    (tile.0 * scale, tile.1 * scale),
                    set.layout_laid(),
                    0.0,
                    bounds.center(),
                    bounds,
                )
            }
        }
    }

    /// Its lines where they are on the cloth over an object: laid out
    /// from `origin` (the middle of the object) and turned about it as
    /// the pattern is set, over `bounds` and some way past.
    pub fn lines_over(&self, origin: Point, bounds: Rect) -> Vec<Vec<Point>> {
        match self {
            FillTexture::Sashiko(set) => sashiko::laid(
                set.pattern,
                set.size.unwrap_or(crate::model::defaults::SASHIKO_SIZE),
                set.angle.to_radians(),
                origin,
                bounds,
            ),
            FillTexture::Motif(set) => motif::laid(
                &set.lines(),
                set.tile_laid(),
                set.layout_laid(),
                set.angle.to_radians(),
                origin,
                bounds,
            ),
        }
    }
}

impl FillTexture {
    /// Whether the pattern is set to be sewn along a shape's outline,
    /// in place of over all of it.
    pub fn along_outline(&self) -> bool {
        match self {
            FillTexture::Motif(motif) => motif.outline,
            FillTexture::Sashiko(sashiko) => sashiko.band.is_some(),
        }
    }

    /// The pattern set to be sewn along a shape's outline, or over all
    /// of it again: a figure's copies one after another round it; a
    /// sashiko in a band as wide as the pattern is large, where it has
    /// none said yet. Everything else of it stays.
    pub fn outlined(self, outline: bool) -> FillTexture {
        match self {
            FillTexture::Motif(motif) => FillTexture::Motif(MotifStitch { outline, ..motif }),
            FillTexture::Sashiko(sashiko) => {
                let usual = sashiko.size.unwrap_or(crate::model::defaults::SASHIKO_SIZE);
                let band = outline.then(|| sashiko.band.unwrap_or(usual));
                FillTexture::Sashiko(SashikoStitch { band, ..sashiko })
            }
        }
    }
}

impl Stitch {
    /// The pattern something sewn as a pattern fill is sewn with, and
    /// which way: a motif fill's figure or a sashiko's pattern in a
    /// running stitch, or the one worked into a fill. None, of anything
    /// else.
    pub fn patterned(&self) -> Option<(FillTexture, PatternMode)> {
        let texture = match self {
            Stitch::Motif(motif) => FillTexture::Motif(motif.clone()),
            Stitch::Sashiko(sashiko) => FillTexture::Sashiko(sashiko.clone()),
            Stitch::Fill(fill) => return fill.texture.clone().map(|texture| (texture, PatternMode::Texture)),
            _ => return None,
        };
        let mode = if texture.along_outline() {
            PatternMode::Outline
        } else {
            PatternMode::Motif
        };
        Some((texture, mode))
    }

    /// The same sewn with `texture`, the way it's sewn now: a fill it's
    /// worked into keeps its rows as they're set. Of anything that
    /// isn't a pattern fill yet, the pattern in a running stitch.
    pub fn with_texture(&self, texture: FillTexture) -> Stitch {
        match self {
            Stitch::Fill(fill) if fill.texture.is_some() => Stitch::Fill(FillStitch {
                texture: Some(texture),
                ..fill.clone()
            }),
            _ => match texture {
                FillTexture::Motif(motif) => Stitch::Motif(motif),
                FillTexture::Sashiko(sashiko) => Stitch::Sashiko(sashiko),
            },
        }
    }

    /// Sets the pattern something is sewn with otherwise, the way it's
    /// sewn staying: `edit` is given the pattern as it's set. False, of
    /// what isn't a pattern fill.
    pub fn tune_pattern(&mut self, edit: impl FnOnce(&mut FillTexture)) -> bool {
        let Some((mut texture, _)) = self.patterned() else {
            return false;
        };
        edit(&mut texture);
        *self = self.with_texture(texture);
        true
    }

    /// The same pattern sewn the other way, set as it is. None, of what
    /// isn't a pattern fill, or is sewn that way already.
    pub fn in_mode(&self, mode: PatternMode) -> Option<Stitch> {
        let (texture, now) = self.patterned()?;
        if now == mode {
            return None;
        }
        let texture = texture.outlined(mode == PatternMode::Outline);
        Some(match mode {
            PatternMode::Texture => Stitch::Fill(FillStitch {
                texture: Some(texture),
                ..FillStitch::default()
            }),
            PatternMode::Motif | PatternMode::Outline => match texture {
                FillTexture::Motif(motif) => Stitch::Motif(motif),
                FillTexture::Sashiko(sashiko) => Stitch::Sashiko(sashiko),
            },
        })
    }

    /// The same sewn with another of the engine's patterns, the way
    /// it's sewn now. What the two have in common stays as it's set:
    /// how far it's turned, how long its stitches are and how often
    /// each is sewn, and between two patterns of sashiko, everything
    /// but the pattern.
    pub fn with_pattern(&self, pattern: &Pattern) -> Stitch {
        self.with_pattern_set(pattern.texture())
    }

    /// The same sewn with another pattern, given as it first comes
    /// (`new`): see [`Stitch::with_pattern`] for what stays.
    pub fn with_pattern_set(&self, new: FillTexture) -> Stitch {
        let was = self.patterned().map(|(texture, _)| texture);
        let (angle, length, bean) = match &was {
            Some(FillTexture::Motif(motif)) => (motif.angle, motif.length, motif.bean),
            Some(FillTexture::Sashiko(sashiko)) => (sashiko.angle, sashiko.length, sashiko.bean),
            None => (0.0, None, 1),
        };
        let texture = match (new, was) {
            (FillTexture::Sashiko(new), Some(FillTexture::Sashiko(set))) => FillTexture::Sashiko(SashikoStitch {
                pattern: new.pattern,
                ..set
            }),
            (FillTexture::Sashiko(new), _) => FillTexture::Sashiko(SashikoStitch {
                angle,
                length,
                bean,
                ..new
            }),
            (FillTexture::Motif(new), _) => FillTexture::Motif(MotifStitch {
                angle,
                length,
                bean,
                ..new
            }),
        };
        // (Along the outline still, where that's how it's sewn.)
        let outline = matches!(self.patterned(), Some((_, PatternMode::Outline)));
        self.with_texture(texture.outlined(outline))
    }
}

impl Design {
    /// What of `ids` can be sewn as a pattern fill: every one that
    /// isn't locked. None, where there's none, or where one of them
    /// can't be: lettering, a photo.
    pub fn pattern_targets(&self, ids: &[ObjectId]) -> Option<Vec<ObjectId>> {
        let free: Vec<&Object> = (self.objects.iter())
            .filter(|object| ids.contains(&object.id) && !self.is_locked(object))
            .collect();
        let can = |object: &&Object| object.lettering.is_none() && !matches!(object.stitch, Stitch::Photo(_));
        (!free.is_empty() && free.iter().all(can)).then(|| free.iter().map(|object| object.id).collect())
    }

    /// Sews each of `ids` with one of the engine's patterns
    /// ([`Stitch::with_pattern`]): those that can be
    /// ([`Design::pattern_targets`]), and that leaves something to sew
    /// of. Gives the ones sewn another way now, each with whether it's
    /// another kind of stitch than it was.
    pub fn set_pattern(&mut self, ids: &[ObjectId], pattern: &Pattern) -> Vec<(ObjectId, bool)> {
        self.sew_with(ids, &pattern.texture())
    }

    /// Sews each of `ids` with one of the design's own patterns, as
    /// [`Design::set_pattern`] does with one of the engine's. None are,
    /// where it has none called `name`.
    pub fn set_own_pattern(&mut self, ids: &[ObjectId], name: &str) -> Vec<(ObjectId, bool)> {
        match self.own_pattern(name).map(OwnPattern::texture) {
            Some(texture) => self.sew_with(ids, &texture),
            None => Vec::new(),
        }
    }

    fn sew_with(&mut self, ids: &[ObjectId], pattern: &FillTexture) -> Vec<(ObjectId, bool)> {
        let mut made = Vec::new();
        for id in self.pattern_targets(ids).unwrap_or_default() {
            let Some(object) = self.object(id) else {
                continue;
            };
            let stitch = object.stitch.with_pattern_set(pattern.clone());
            if stitch == object.stitch {
                continue;
            }
            let new = stitch.kind() != object.stitch.kind();
            let sewn = if new {
                object.resewn(stitch)
            } else {
                Some(Object {
                    stitch,
                    ..object.clone()
                })
            };
            if let (Some(sewn), Some(object)) = (sewn, self.object_mut(id)) {
                *object = sewn;
                made.push((id, new));
            }
        }
        made
    }

    /// Sews each pattern fill of `ids` the other way
    /// ([`Stitch::in_mode`]). Gives the ones that were.
    pub fn set_pattern_mode(&mut self, ids: &[ObjectId], mode: PatternMode) -> Vec<ObjectId> {
        let mut made = Vec::new();
        for id in self.pattern_targets(ids).unwrap_or_default() {
            let sewn = self.object(id).and_then(|object| object.stitch.in_mode(mode));
            if let (Some(stitch), Some(object)) = (sewn, self.object_mut(id)) {
                object.stitch = stitch;
                made.push(id);
            }
        }
        made
    }
}

/// A figure as a design's file keeps it, to the last place: so that
/// one read back is the same.
fn as_kept(figure: &Path) -> Path {
    Path::from_svg(&figure.to_svg(5)).unwrap_or_else(|_| figure.clone())
}

/// Every line of `paths` as one drawing, and the box round them all.
/// None, where there's no line.
fn gathered<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Option<(Path, Rect)> {
    let drawn = Path {
        subpaths: (paths.into_iter())
            .flat_map(|path| path.subpaths.iter())
            .filter(|line| !line.segments.is_empty())
            .cloned()
            .collect(),
    };
    let all: Vec<Point> = (drawn.flatten(crate::geom::FLATTEN_TOLERANCE).into_iter())
        .flat_map(|line| line.points)
        .collect();
    (!all.is_empty()).then(|| (drawn, Rect::of(&all)))
}

/// The longer side of a figure, mm.
fn longer(figure: &Path) -> f64 {
    let (wide, tall) = MotifStitch::drawn(figure.clone()).figure_size();
    wide.max(tall)
}

impl OwnPattern {
    /// The pattern a motif fill is sewn with, as it's set: its figure
    /// as large as it is, its copies as far apart and laid out the
    /// same. Not yet called anything, nor in a folder.
    pub fn of(set: &MotifStitch) -> OwnPattern {
        let drawn = set.as_drawn();
        OwnPattern {
            name: String::new(),
            folder: String::new(),
            figure: drawn.figure.unwrap_or_default(),
            tile: drawn.tile,
            layout: drawn.layout,
        }
    }

    /// The smallest a pattern's figure is on its longer side, mm.
    pub const LEAST: f64 = 0.5;

    /// The figure drawings make together, for a pattern of them: every
    /// line of `paths`, in order, `by` times as large, from the top
    /// left corner of them all. None, where nothing is drawn, or it's
    /// smaller than [`OwnPattern::LEAST`].
    pub fn figure_of<'a>(paths: impl IntoIterator<Item = &'a Path>, by: f64) -> Option<Path> {
        let (drawn, bounds) = gathered(paths)?;
        let figure = drawn
            .transformed(Transform::translate(pt(-bounds.min.x, -bounds.min.y)))
            .transformed(Transform::scale(by, by));
        (bounds.width().max(bounds.height()) * by >= Self::LEAST).then(|| as_kept(&figure))
    }

    /// The figure drawings make together ([`OwnPattern::figure_of`]),
    /// its longer side `side` mm, whatever size they're drawn. None,
    /// where nothing is drawn, or no more than a dot.
    pub fn figure_sized<'a>(paths: impl IntoIterator<Item = &'a Path>, side: f64) -> Option<Path> {
        let (drawn, bounds) = gathered(paths)?;
        let longer = bounds.width().max(bounds.height());
        (longer > 1e-6)
            .then(|| Self::figure_of([&drawn], side / longer))
            .flatten()
    }

    /// Whether there's enough drawn of it to sew: a line, and at least
    /// [`OwnPattern::LEAST`] across.
    pub fn is_drawn(&self) -> bool {
        Self::figure_of([&self.figure], 1.0).is_some()
    }

    /// As a motif fill is set to sew it, as it first comes.
    pub fn motif(&self) -> MotifStitch {
        MotifStitch {
            figure: Some(self.figure.clone()),
            tile: self.tile,
            layout: self.layout,
            named: Some(self.name.clone()),
            ..MotifStitch::default()
        }
    }

    /// The pattern as it's sewn to begin with, to be set from there.
    pub fn texture(&self) -> FillTexture {
        FillTexture::Motif(self.motif())
    }
}

impl Design {
    /// The pattern of the design's own called `name`.
    pub fn own_pattern(&self, name: &str) -> Option<&OwnPattern> {
        self.patterns.iter().find(|pattern| pattern.name == name)
    }

    /// A name for a pattern of the design's own, as near `wanted` as is
    /// free: none of the engine's patterns is called it, and none of
    /// the design's but the one called `but` (the one being renamed).
    /// One that's taken is numbered ("Pines 2", then "Pines 3"); with
    /// nothing wanted, it's "Pattern".
    pub fn free_pattern_name(&self, wanted: &str, but: Option<&str>) -> String {
        let wanted = match wanted.trim() {
            "" => "Pattern",
            wanted => wanted,
        };
        let taken = |name: &str| named(name).is_some() || (Some(name) != but && self.own_pattern(name).is_some());
        if !taken(wanted) {
            return wanted.to_string();
        }
        // (Numbered already, it counts on from there.)
        let (stem, from) = match wanted.rsplit_once(' ') {
            Some((stem, number)) if !stem.is_empty() => match number.parse::<u32>() {
                Ok(number) => (stem, number.saturating_add(1)),
                Err(_) => (wanted, 2),
            },
            _ => (wanted, 2),
        };
        (from..)
            .map(|number| format!("{stem} {number}"))
            .find(|name| !taken(name))
            .unwrap_or_else(|| wanted.to_string())
    }

    /// Keeps a pattern among the design's own, under a name that's free
    /// ([`Design::free_pattern_name`]): which is given.
    ///
    /// In place of the one called `was`, where there's one: every
    /// object sewn with that one is sewn with this, its figure as large
    /// beside the pattern's as it was, and named for it. Otherwise it's
    /// one more, and those of `ids` that can be are sewn with it
    /// ([`Design::set_own_pattern`]).
    pub fn keep_pattern(&mut self, was: Option<&str>, pattern: OwnPattern, ids: &[ObjectId]) -> String {
        let at = was.and_then(|was| self.patterns.iter().position(|kept| kept.name == was));
        let name = self.free_pattern_name(&pattern.name, was.filter(|_| at.is_some()));
        let kept = OwnPattern {
            name: name.clone(),
            folder: pattern.folder.trim().to_string(),
            figure: as_kept(&pattern.figure),
            ..pattern
        };
        let Some(at) = at else {
            self.patterns.push(kept);
            self.set_own_pattern(ids, &name);
            return name;
        };
        let old = std::mem::replace(&mut self.patterns[at], kept.clone());
        let was_long = longer(&old.figure);
        for object in &mut self.objects {
            object.stitch.tune_pattern(|texture| {
                let FillTexture::Motif(set) = texture else {
                    return;
                };
                if set.named.as_deref() != Some(old.name.as_str()) {
                    return;
                }
                let now_long = set.figure.as_ref().map_or(was_long, longer);
                let by = if was_long > 1e-6 { now_long / was_long } else { 1.0 };
                set.figure = Some(as_kept(&kept.figure.transformed(Transform::scale(by, by))));
                set.named = Some(name.clone());
            });
        }
        name
    }

    /// Takes a pattern kept somewhere else (in another design, or with
    /// the app's own) among the design's own, as it is: unless it has
    /// one called the same already, which stays. True, if it was taken.
    pub fn adopt_pattern(&mut self, pattern: &OwnPattern) -> bool {
        if self.own_pattern(&pattern.name).is_some() || named(&pattern.name).is_some() {
            return false;
        }
        self.patterns.push(pattern.clone());
        true
    }

    /// Takes a pattern from the design's own. What's sewn with it stays
    /// as it's sewn, its figure a drawing of its own from then on.
    /// False, where the design has none called `name`.
    pub fn drop_pattern(&mut self, name: &str) -> bool {
        let before = self.patterns.len();
        self.patterns.retain(|pattern| pattern.name != name);
        if self.patterns.len() == before {
            return false;
        }
        for object in &mut self.objects {
            object.stitch.tune_pattern(|texture| {
                if let FillTexture::Motif(set) = texture
                    && set.named.as_deref() == Some(name)
                {
                    set.named = None;
                }
            });
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Nodes;
    use crate::geom::polyline;
    use crate::model::Color;

    #[test]
    fn every_pattern_is_a_line_from_the_left_of_its_box_to_the_right_at_one_height() {
        let mut names: Vec<&str> = PATTERNS.iter().map(|pattern| pattern.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), PATTERNS.len(), "no two called the same");
        for pattern in PATTERNS.iter().filter(|pattern| pattern.sashiko().is_none()) {
            let set = pattern.motif().unwrap_or_else(|| panic!("{} is drawn", pattern.name));
            assert_eq!(set.named.as_deref(), Some(pattern.name));
            let lines = set.lines();
            assert_eq!(lines.len(), 1, "{}: one line", pattern.name);
            let (wide, tall) = set.figure_size();
            assert!(
                (3.0..=12.0).contains(&wide) && tall >= 1.0,
                "{}: {wide} × {tall}",
                pattern.name
            );
            let (first, last) = (lines[0][0], lines[0][lines[0].len() - 1]);
            assert!(first.x.abs() < 1e-6, "{} starts at the left: {first:?}", pattern.name);
            assert!(
                (last.x - wide).abs() < 1e-6,
                "{} ends at the right: {last:?}",
                pattern.name
            );
            assert!(
                (first.y - last.y).abs() < 1e-6,
                "{} ends as high as it starts",
                pattern.name
            );
            assert!(polyline::length(&lines[0]) < 40.0 * wide, "{}", pattern.name);
            // And it's found again by what's kept of it.
            assert_eq!(FillTexture::Motif(set).pattern(), Some(pattern));
        }
        for folder in Folder::ALL {
            assert!(in_folder(folder).count() >= 5, "{}", folder.name());
        }
        assert_eq!(in_folder(Folder::Sashiko).count(), SashikoPattern::ALL.len());
    }

    /// A 40 × 30 mm fill worked with a pattern, its length as given: how
    /// many stitches it's sewn in, with no underlay.
    fn stitches_of(pattern: &str, length: Option<f64>) -> usize {
        use crate::geom::{Path, Rect, pt};
        use crate::model::{FillUnderlay, Object};
        let mut design = Design::new("t");
        let id = design.add(Object::new(
            Path::rect(Rect::new(pt(0.0, 0.0), pt(40.0, 30.0))),
            Stitch::Fill(FillStitch {
                length,
                underlay: Some(FillUnderlay::NONE),
                texture: named(pattern).map(Pattern::texture),
                ..FillStitch::default()
            }),
            Color::rgb(27, 42, 73),
        ));
        assert!(design.object(id).is_some());
        crate::plan::plan(&design).runs().map(|run| run.points.len()).sum()
    }

    #[test]
    fn a_fill_worked_with_a_pattern_has_longer_stitches_of_its_own_where_its_length_isnt_said() {
        // The fill's own needle points, a stitch apart, hide the pattern's
        // among them: left to the engine they stand twice as far apart,
        // and the pattern is what's seen.
        let cloth = Design::new("t").fabric.preset();
        assert!((cloth.fill_length - 3.0).abs() < 1e-9, "this cloth's stitch is 3 mm");
        for pattern in ["hearts", "asanoha"] {
            let (left, said, long) = (
                stitches_of(pattern, None),
                stitches_of(pattern, Some(3.0)),
                stitches_of(pattern, Some(6.0)),
            );
            assert_eq!(left, long, "{pattern}: left to the engine, as at 6 mm");
            assert!(
                said > left + 200,
                "{pattern}: at 3 mm as it's said, {said} against {left}"
            );
        }
        // A plain fill is as it was, and so is the length a fill says.
        let plain = FillStitch::default();
        assert_eq!(plain.length_on(&cloth), 3.0);
        let worked = FillStitch {
            texture: named("hearts").map(Pattern::texture),
            ..FillStitch::default()
        };
        assert_eq!(worked.length_on(&cloth), 6.0);
        assert_eq!(
            FillStitch {
                length: Some(2.5),
                ..worked.clone()
            }
            .length_on(&cloth),
            2.5
        );
        // (A turning fill is sewn in columns: no pattern is worked in.)
        assert_eq!(
            FillStitch {
                turning: true,
                ..worked
            }
            .length_on(&cloth),
            3.0
        );
    }

    #[test]
    fn a_pattern_of_ones_own_is_kept_in_the_design_and_changed_wherever_its_used() {
        use crate::geom::Transform;
        use crate::model::Object;
        let mut design = Design::new("t");
        let square = |design: &mut Design, at: f64| {
            design.add(Object::new(
                Path::rect(Rect::new(pt(at, 0.0), pt(at + 30.0, 30.0))),
                Stitch::Fill(FillStitch::default()),
                Color::rgb(27, 42, 73),
            ))
        };
        let (a, b, c) = (
            square(&mut design, 0.0),
            square(&mut design, 40.0),
            square(&mut design, 80.0),
        );
        design.set_pattern(&[a, b, c], named("pines").unwrap());
        design.set_pattern_mode(&[b], PatternMode::Texture);
        let set = |design: &Design, id| match design.object(id).unwrap().stitch.patterned() {
            Some((FillTexture::Motif(set), mode)) => (set, mode),
            other => panic!("a figure: {other:?}"),
        };
        let (pines, _) = set(&design, a);

        // A copy of one of the engine's, a point of it moved: kept under
        // a name of its own (the engine's are taken), and what's named
        // with it is sewn with it, the way each is sewn.
        assert_eq!(design.free_pattern_name("pines", None), "pines 2");
        assert_eq!(design.free_pattern_name("  ", None), "Pattern");
        let mut figure = pines.figure.clone().unwrap();
        let nodes = Nodes::of(&figure.subpaths[0]).unwrap();
        let top = (0..nodes.points.len())
            .min_by(|i, j| nodes.points[*i].at.y.total_cmp(&nodes.points[*j].at.y))
            .unwrap();
        let moved = nodes.points[top].at + pt(0.0, -2.0);
        figure.subpaths[0] = nodes.moved(top, moved).subpath();
        let mine = OwnPattern {
            name: "Pines 2".into(),
            folder: " Trees ".into(),
            ..OwnPattern::of(&MotifStitch {
                figure: Some(figure),
                ..pines.clone()
            })
        };
        assert_eq!(design.keep_pattern(None, mine.clone(), &[a, b]), "Pines 2");
        let kept = design.own_pattern("Pines 2").unwrap().clone();
        assert_eq!(
            (kept.folder.as_str(), kept.layout, kept.tile),
            ("Trees", pines.layout, pines.tile)
        );
        for (id, mode) in [(a, PatternMode::Motif), (b, PatternMode::Texture)] {
            let (now, sewn) = set(&design, id);
            assert_eq!((now.named.as_deref(), sewn), (Some("Pines 2"), mode));
            assert_eq!(now.figure.as_ref(), Some(&kept.figure));
            assert!(
                now.figure_size().1 > pines.figure_size().1 + 1.9,
                "taller by the point moved"
            );
        }
        // The engine's own is as it was, where it's still used.
        assert_eq!(set(&design, c).0, pines);
        // Another kept under the same name gets the next.
        assert_eq!(design.keep_pattern(None, mine.clone(), &[]), "Pines 3");
        assert_eq!(design.patterns.len(), 2);
        assert!(design.drop_pattern("Pines 3") && !design.drop_pattern("Pines 3"));

        // It's chosen for another, at the size it's kept.
        let made = design.set_own_pattern(&[c], "Pines 2");
        assert_eq!(made, vec![(c, false)]);
        assert_eq!(set(&design, c).0.figure.as_ref(), Some(&kept.figure));
        assert!(design.set_own_pattern(&[c], "Firs").is_empty());

        // One of them made twice as large; then the pattern changed
        // again, under another name: every use is the new drawing, each
        // at the size it was, called what the pattern is now.
        design.object_mut(b).unwrap().stitch.tune_pattern(|texture| {
            if let FillTexture::Motif(set) = texture {
                set.resize(2.0 * set.figure_size().0.max(set.figure_size().1));
            }
        });
        let level = kept.figure.transformed(Transform::scale(1.0, 0.5));
        let changed = OwnPattern {
            name: "Low pines".into(),
            figure: level.clone(),
            ..kept.clone()
        };
        assert_eq!(design.keep_pattern(Some("Pines 2"), changed, &[]), "Low pines");
        assert!(design.own_pattern("Pines 2").is_none());
        assert_eq!(design.patterns.len(), 1);
        let (wide, tall) = MotifStitch::drawn(level).figure_size();
        for (id, by) in [(a, 1.0), (b, 2.0), (c, 1.0)] {
            let (now, _) = set(&design, id);
            assert_eq!(now.named.as_deref(), Some("Low pines"));
            let (w, h) = now.figure_size();
            assert!(
                (w - by * wide).abs() < 1e-3 && (h - by * tall).abs() < 1e-3,
                "{id:?}: {w} × {h}"
            );
        }

        // The design's file keeps them, and they come back.
        let file = crate::io::design_to_svg(&design);
        let (back, notes) =
            crate::io::design_from_svg(file.as_bytes(), "t", &crate::io::SvgOptions::default()).expect("read again");
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(back.patterns, design.patterns);
        assert_eq!(back.objects, design.objects);

        // One kept elsewhere is taken among another design's own as it
        // is, once.
        let mut other = Design::new("other");
        let low = design.own_pattern("Low pines").unwrap().clone();
        assert!(other.adopt_pattern(&low) && !other.adopt_pattern(&low));
        assert_eq!(other.patterns, vec![low.clone()]);

        // A figure is made of drawings: their lines in order, from the
        // top left corner of them all, as large as asked; nothing, of
        // nothing drawn or next to nothing.
        let far = Path::polyline(&[pt(30.0, -12.0), pt(38.0, -7.0)], false);
        let stroke = Path::polyline(&[pt(50.0, 0.0), pt(50.0, 4.0)], false);
        let made = OwnPattern::figure_of([&far, &stroke], 0.5).unwrap();
        assert_eq!(made.subpaths.len(), 2);
        let (w, h) = MotifStitch::drawn(made.clone()).figure_size();
        assert!((w - 10.0).abs() < 0.01 && (h - 8.0).abs() < 0.01, "{w} × {h}");
        let corner = Rect::of(
            &made
                .flatten(0.01)
                .into_iter()
                .flat_map(|l| l.points)
                .collect::<Vec<_>>(),
        )
        .min;
        assert!(corner.x.abs() < 1e-6 && corner.y.abs() < 1e-6, "{corner:?}");
        // Or of a size: its longer side as long as asked, whatever
        // size it was drawn.
        let sized = OwnPattern::figure_sized([&far, &stroke], 8.0).unwrap();
        let (w, h) = MotifStitch::drawn(sized).figure_size();
        assert!((w - 8.0).abs() < 0.01 && (h - 6.4).abs() < 0.01, "{w} × {h}");
        assert!(OwnPattern::figure_sized([&Path::default()], 8.0).is_none());
        assert!(OwnPattern::figure_of([&Path::default()], 1.0).is_none());
        assert!(OwnPattern::figure_of([&stroke], 0.1).is_none());
        assert!(
            low.is_drawn()
                && !OwnPattern {
                    figure: Path::default(),
                    ..low.clone()
                }
                .is_drawn()
        );

        // Taken from the gallery, what's sewn with it stays as it's
        // sewn, a drawing of its own.
        let before = set(&design, a).0.figure;
        assert!(design.drop_pattern("Low pines"));
        assert!(design.patterns.is_empty());
        let (now, _) = set(&design, a);
        assert_eq!((now.named, now.figure), (None, before));
    }

    #[test]
    fn a_pattern_is_sewn_along_the_outline_and_stays_so_with_another() {
        use crate::geom::{Rect, pt};
        use crate::model::Color;
        use crate::plan::plan;
        let hearts = named("hearts").unwrap();
        let Stitch::Motif(set) = Stitch::Fill(FillStitch::default()).with_pattern(hearts) else {
            panic!("a motif fill");
        };
        let rows = Stitch::Motif(set.clone());
        assert_eq!(rows.patterned().map(|(_, mode)| mode), Some(PatternMode::Motif));
        // Along the outline: the same figure, set as it was, and said
        // to be sewn so. Back again, or worked into a fill, it isn't.
        let round = rows.in_mode(PatternMode::Outline).unwrap();
        assert_eq!(
            round,
            Stitch::Motif(MotifStitch {
                outline: true,
                ..set.clone()
            })
        );
        assert_eq!(round.patterned().map(|(_, mode)| mode), Some(PatternMode::Outline));
        assert_eq!(round.in_mode(PatternMode::Outline), None);
        assert_eq!(round.in_mode(PatternMode::Motif), Some(rows.clone()));
        let worked = round.in_mode(PatternMode::Texture).unwrap();
        assert_eq!(
            worked.patterned(),
            Some((FillTexture::Motif(set.clone()), PatternMode::Texture))
        );
        assert_eq!(worked.in_mode(PatternMode::Outline), Some(round.clone()));
        // What's set of it stays along the outline, and so does another
        // pattern chosen: a sashiko in a band as wide as it's large.
        let mut sized = round.clone();
        assert!(sized.tune_pattern(|texture| {
            if let FillTexture::Motif(motif) = texture {
                motif.length = Some(2.0);
            }
        }));
        assert_eq!(sized.patterned().map(|(_, mode)| mode), Some(PatternMode::Outline));
        let asanoha = round.with_pattern(named("asanoha").unwrap());
        let Stitch::Sashiko(sashiko) = &asanoha else {
            panic!("a sashiko");
        };
        assert_eq!(sashiko.band, Some(crate::model::defaults::SASHIKO_SIZE));
        assert_eq!(asanoha.patterned().map(|(_, mode)| mode), Some(PatternMode::Outline));
        let banded = Stitch::Sashiko(SashikoStitch {
            band: Some(5.0),
            size: Some(6.0),
            ..sashiko.clone()
        });
        let Stitch::Sashiko(other) = banded.with_pattern(named("seigaiha").unwrap()) else {
            panic!("a sashiko");
        };
        assert_eq!((other.band, other.size), (Some(5.0), Some(6.0)));
        // And back to a figure, along the outline still; over the whole
        // shape again, the sashiko has no band.
        let back = banded.with_pattern(hearts);
        assert!(matches!(&back, Stitch::Motif(motif) if motif.outline));
        assert!(matches!(banded.in_mode(PatternMode::Motif), Some(Stitch::Sashiko(sashiko)) if sashiko.band.is_none()));
        // It's kept with the design's file only where it's said.
        assert!(!serde_json::to_string(&rows).unwrap().contains("outline"));
        let kept = serde_json::to_string(&round).unwrap();
        assert!(kept.contains(r#""outline":true"#), "{kept}");
        assert_eq!(serde_json::from_str::<Stitch>(&kept).unwrap(), round);
        let kept = serde_json::to_string(&banded).unwrap();
        assert!(kept.contains(r#""band":5.0"#), "{kept}");
        assert_eq!(serde_json::from_str::<Stitch>(&kept).unwrap(), banded);

        // Sewn: round a square of 40, the figure's copies are on its
        // outline, half in and half out, and nowhere near its middle;
        // a sashiko's band keeps within its width of the edge, inside.
        let navy = Color::rgb(0x1d, 0x2f, 0x5f);
        let square = Path::rect(Rect::new(pt(0.0, 0.0), pt(40.0, 40.0)));
        let inside = |q: &crate::geom::Point| q.x.min(q.y).min(40.0 - q.x).min(40.0 - q.y);
        let sewn = |stitch: Stitch| {
            let mut design = Design::new("round");
            design.add(Object::new(square.clone(), stitch, navy));
            let plan = plan(&design);
            assert!(plan.notes.is_empty(), "{:?}", plan.notes);
            let far: Vec<f64> = plan.runs().flat_map(|run| run.points.iter()).map(inside).collect();
            assert!(far.len() > 40, "{}", far.len());
            (
                far.iter().copied().fold(f64::INFINITY, f64::min),
                far.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            )
        };
        let (_, tall) = set.figure_size();
        let (out, into) = sewn(round);
        assert!(out < -0.3 * tall && out > -0.5 * tall - 0.2, "{out} of {tall}");
        assert!(into > 0.3 * tall && into < 0.5 * tall + 0.2, "{into} of {tall}");
        let (out, into) = sewn(banded);
        assert!(out > -0.5 && into < 5.5 && into > 3.0, "{out} {into}");
        let (_, into) = sewn(asanoha.in_mode(PatternMode::Motif).unwrap());
        assert!(into > 15.0, "{into}");
    }

    #[test]
    fn a_pattern_is_sewn_either_way_and_stays_as_its_set() {
        let hearts = named("hearts").unwrap();
        let plain = Stitch::Fill(FillStitch {
            angle: 30.0,
            ..FillStitch::default()
        });
        // Of a plain fill, it's the pattern in a running stitch.
        let Stitch::Motif(set) = plain.with_pattern(hearts) else {
            panic!("a motif fill");
        };
        assert_eq!(set.named.as_deref(), Some("hearts"));
        let larger = Stitch::Motif(MotifStitch {
            angle: 20.0,
            ..set.clone()
        });
        // The other way it's worked into a fill, set as it was; and
        // back again the same.
        let worked = larger.in_mode(PatternMode::Texture).unwrap();
        assert_eq!(worked.kind(), "fill");
        assert_eq!(
            worked.patterned(),
            Some((
                FillTexture::Motif(MotifStitch { angle: 20.0, ..set }),
                PatternMode::Texture
            ))
        );
        assert_eq!(worked.in_mode(PatternMode::Texture), None);
        assert_eq!(worked.in_mode(PatternMode::Motif), Some(larger));
        // Another pattern is sewn the way this one is: a sashiko's,
        // worked into the same fill, turned as far.
        let asanoha = worked.with_pattern(named("asanoha").unwrap());
        let Some((FillTexture::Sashiko(sashiko), PatternMode::Texture)) = asanoha.patterned() else {
            panic!("a sashiko worked into the fill");
        };
        assert_eq!((sashiko.pattern, sashiko.angle), (SashikoPattern::Asanoha, 20.0));
        // Between two of sashiko everything else stays.
        let sized = Stitch::Sashiko(SashikoStitch {
            size: Some(12.0),
            bean: 3,
            ..SashikoStitch::default()
        });
        assert_eq!(
            sized.with_pattern(named("kikko").unwrap()),
            Stitch::Sashiko(SashikoStitch {
                pattern: SashikoPattern::Kikko,
                size: Some(12.0),
                bean: 3,
                ..SashikoStitch::default()
            })
        );
        // How often each stitch is sewn stays from a figure to a
        // figure, and to a sashiko and back.
        let beans = Stitch::Motif(MotifStitch {
            bean: 3,
            ..named("hearts").unwrap().motif().unwrap()
        });
        let Stitch::Motif(daisies) = beans.with_pattern(named("daisies").unwrap()) else {
            panic!("a figure");
        };
        assert_eq!((daisies.named.as_deref(), daisies.bean), (Some("daisies"), 3));
        let Stitch::Sashiko(kikko) = beans.with_pattern(named("kikko").unwrap()) else {
            panic!("a sashiko");
        };
        assert_eq!(kikko.bean, 3);
        let Stitch::Motif(back) = Stitch::Sashiko(kikko).with_pattern(named("hearts").unwrap()) else {
            panic!("a figure");
        };
        assert_eq!(back.bean, 3);
        assert_eq!(plain.patterned(), None);
    }

    #[test]
    fn a_designs_shapes_are_sewn_with_a_pattern_and_the_other_way() {
        let mut design = Design::new("patterns");
        let square = design.add(Object::new(
            Path::rect(Rect::new(pt(0.0, 0.0), pt(40.0, 40.0))),
            Stitch::Fill(FillStitch::default()),
            Color::rgb(27, 42, 73),
        ));
        let made = design.set_pattern(&[square], named("stars").unwrap());
        assert_eq!(made, vec![(square, true)]);
        assert_eq!(design.object(square).unwrap().stitch.kind(), "motif");
        // The same again changes nothing; another one isn't a new kind.
        assert!(design.set_pattern(&[square], named("stars").unwrap()).is_empty());
        assert_eq!(
            design.set_pattern(&[square], named("moons").unwrap()),
            vec![(square, false)]
        );
        assert_eq!(design.set_pattern_mode(&[square], PatternMode::Texture), vec![square]);
        assert_eq!(design.object(square).unwrap().stitch.kind(), "fill");
        assert!(design.set_pattern_mode(&[square], PatternMode::Texture).is_empty());
        // And what's kept of it comes back as it was.
        let kept = Design::from_json(&design.to_json()).unwrap();
        assert_eq!(
            kept.object(square).unwrap().stitch,
            design.object(square).unwrap().stitch
        );
    }
}
