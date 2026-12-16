//! The cloth a design is previewed on, as a picture: a T-shirt's knit, a
//! denim's twill, a towel's loops, each drawn from nothing but sums, in
//! any color.
//!
//! It's only to look at. What's sewn on changes the stitches through
//! [`crate::model::Fabric`]; a weave changes none.
//!
//! Every weave repeats each [`REPEAT`] mm, both ways, so one square
//! [`Tile`] of it laid side by side covers any hoop at its true size.
//! A tile is made without a color, and [`Tile::colored`] dyes it: the
//! slow part is done once for a weave, however often its color changes.

use crate::model::Color;
use std::f64::consts::{PI, TAU};

/// How far it is from one repeat of a weave to the next, mm.
pub const REPEAT: f64 = 8.0;

/// A tile is worked out on at least this many places a side, however
/// small it's asked for: its yarns are told apart at that, and a small
/// tile is the average of them, not a few of them picked out.
const FINEST: usize = 512;

/// Yarn left undyed (a denim's weft), as light as it gets.
const UNDYED: [f32; 3] = [0.86, 0.85, 0.80];

/// A kind of cloth to preview a design on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weave {
    /// A T-shirt's single knit.
    Jersey,
    /// A polo's cushioned knit.
    Pique,
    /// A sports mesh: a fine knit with holes.
    Mesh,
    /// A sweatshirt's brushed face.
    Fleece,
    /// A sweater's chunky knit.
    Sweater,
    /// A beanie's ribs.
    Rib,
    /// Denim: a dyed warp over a pale weft.
    Denim,
    /// Corduroy's wales.
    Corduroy,
    /// A fine twill, as of a cap or of work clothes.
    Twill,
    /// Canvas: a plain weave of thick yarns.
    Canvas,
    /// Linen: a plain weave of uneven ones.
    Linen,
    /// A felted wool cloth.
    Wool,
    /// Felt.
    Felt,
    /// Nylon with a ripstop grid.
    Ripstop,
    /// Satin.
    Satin,
    /// Leather's grain.
    Leather,
    /// A towel's loops.
    Terry,
}

/// What every weave has, whatever its pattern.
struct Hand {
    /// How far its yarns wander from where they'd lie, mm.
    stray: f64,
    /// How much its loose fibres show, in how light it is.
    fuzz: f64,
    /// How far they stand off it, mm.
    nap: f64,
    /// How much light it throws back: none to 1.
    shine: f64,
}

impl Weave {
    /// All of them, in the order they're offered.
    pub const ALL: [Weave; 17] = [
        Weave::Jersey,
        Weave::Pique,
        Weave::Mesh,
        Weave::Fleece,
        Weave::Sweater,
        Weave::Rib,
        Weave::Denim,
        Weave::Corduroy,
        Weave::Twill,
        Weave::Canvas,
        Weave::Linen,
        Weave::Wool,
        Weave::Felt,
        Weave::Ripstop,
        Weave::Satin,
        Weave::Leather,
        Weave::Terry,
    ];

    /// What it's kept as in a file.
    pub fn key(self) -> &'static str {
        match self {
            Weave::Jersey => "jersey",
            Weave::Pique => "pique",
            Weave::Mesh => "mesh",
            Weave::Fleece => "fleece",
            Weave::Sweater => "sweater",
            Weave::Rib => "rib",
            Weave::Denim => "denim",
            Weave::Corduroy => "corduroy",
            Weave::Twill => "twill",
            Weave::Canvas => "canvas",
            Weave::Linen => "linen",
            Weave::Wool => "wool",
            Weave::Felt => "felt",
            Weave::Ripstop => "ripstop",
            Weave::Satin => "satin",
            Weave::Leather => "leather",
            Weave::Terry => "terry",
        }
    }

    /// The weave kept as `key`, if there's one.
    pub fn of(key: &str) -> Option<Weave> {
        Weave::ALL.into_iter().find(|weave| weave.key() == key)
    }

    /// What someone choosing is shown: where the cloth is met with, more
    /// than what a weaver calls it. In English, for an app to translate.
    pub fn name(self) -> &'static str {
        match self {
            Weave::Jersey => "T-shirt",
            Weave::Pique => "Polo",
            Weave::Mesh => "Mesh",
            Weave::Fleece => "Sweatshirt",
            Weave::Sweater => "Sweater",
            Weave::Rib => "Beanie",
            Weave::Denim => "Denim",
            Weave::Corduroy => "Corduroy",
            Weave::Twill => "Twill",
            Weave::Canvas => "Canvas",
            Weave::Linen => "Linen",
            Weave::Wool => "Wool",
            Weave::Felt => "Felt",
            Weave::Ripstop => "Nylon",
            Weave::Satin => "Satin",
            Weave::Leather => "Leather",
            Weave::Terry => "Towel",
        }
    }

    /// A square of it, `side` places a side, [`REPEAT`] mm across: what
    /// repeats. Not in any color yet. Nothing, of no size.
    pub fn tile(self, side: usize) -> Tile {
        self.tile_from(side, FINEST.div_ceil(side.max(1)))
    }

    /// A tile, each place of it the average of `over` × `over` worked out.
    fn tile_from(self, side: usize, over: usize) -> Tile {
        let fine = side * over;
        if fine == 0 {
            return Tile {
                side: 0,
                shade: Vec::new(),
                bare: Vec::new(),
                gloss: Vec::new(),
                high: 1.0,
            };
        }
        let step = REPEAT / fine as f64;
        let hand = self.hand();
        let spots: Vec<Spot> = (0..fine * fine)
            .map(|at| {
                let (x, y) = ((at % fine) as f64 + 0.5, (at / fine) as f64 + 0.5);
                self.spot(x * step, y * step, &hand)
            })
            .collect();

        // Lit from the top left: a slope facing the light is lighter and
        // one facing away darker; a shiny cloth glints where it faces
        // halfway between the light and whoever's looking.
        let light = unit([-0.42, -0.55, 0.72]);
        let half = unit([light[0], light[1], light[2] + 1.0]);
        let flat_glint = half[2].powi(GLINT);
        let height = |x: usize, y: usize| spots[y % fine * fine + x % fine].height;
        let mut shade = vec![0.0f32; side * side];
        let mut bare = vec![0.0f32; side * side];
        let mut gloss = vec![0.0f32; side * side];
        for y in 0..fine {
            for x in 0..fine {
                let spot = &spots[y * fine + x];
                // (Round the edge to the other side: it repeats.)
                let across = (height(x + 1, y) - height(x + fine - 1, y)) / (2.0 * step);
                let down = (height(x, y + 1) - height(x, y + fine - 1)) / (2.0 * step);
                let facing = unit([-across, -down, 1.0]);
                let lit = dot(facing, light) / light[2];
                let glint = (dot(facing, half).max(0.0).powi(GLINT) - flat_glint).max(0.0) / (1.0 - flat_glint);
                let to = y / over * side + x / over;
                shade[to] += (spot.tone * (0.6 + 0.4 * lit.clamp(0.0, 2.0))) as f32;
                bare[to] += spot.bare as f32;
                gloss[to] += (hand.shine * glint) as f32;
            }
        }
        let each = (over * over) as f32;
        for plane in [&mut shade, &mut bare, &mut gloss] {
            plane.iter_mut().for_each(|value| *value /= each);
        }

        // As light, taken all together, as any other weave: its color
        // is what was chosen, not a darker or a lighter one.
        let mean = shade.iter().sum::<f32>() / shade.len() as f32;
        shade.iter_mut().for_each(|value| *value /= mean.max(1e-6));
        let mut sorted = shade.clone();
        sorted.sort_by(f32::total_cmp);
        let high = sorted[(sorted.len() * 97 / 100).min(sorted.len() - 1)];
        Tile {
            side,
            shade,
            bare,
            gloss,
            high,
        }
    }

    fn hand(self) -> Hand {
        let (stray, fuzz, nap, shine) = match self {
            Weave::Jersey => (0.05, 0.14, 0.020, 0.0),
            Weave::Pique => (0.03, 0.10, 0.020, 0.0),
            Weave::Mesh => (0.02, 0.06, 0.010, 0.3),
            Weave::Fleece => (0.0, 0.20, 0.035, 0.0),
            Weave::Sweater => (0.12, 0.14, 0.030, 0.0),
            Weave::Rib => (0.05, 0.12, 0.020, 0.0),
            Weave::Denim => (0.03, 0.08, 0.010, 0.0),
            Weave::Corduroy => (0.03, 0.10, 0.020, 0.0),
            Weave::Twill => (0.02, 0.06, 0.010, 0.0),
            Weave::Canvas => (0.04, 0.08, 0.015, 0.0),
            Weave::Linen => (0.08, 0.10, 0.020, 0.0),
            Weave::Wool => (0.05, 0.34, 0.045, 0.0),
            Weave::Felt => (0.0, 0.30, 0.045, 0.0),
            Weave::Ripstop => (0.01, 0.02, 0.0, 0.6),
            Weave::Satin => (0.01, 0.02, 0.0, 1.0),
            Weave::Leather => (0.0, 0.03, 0.0, 0.5),
            Weave::Terry => (0.05, 0.16, 0.035, 0.0),
        };
        Hand {
            stray,
            fuzz,
            nap,
            shine,
        }
    }

    /// The cloth at a place, mm: its pattern where its yarns have
    /// wandered to, with its loose fibres over it.
    fn spot(self, x: f64, y: f64, hand: &Hand) -> Spot {
        let wander = |seed: u32| {
            hand.stray * (2.0 * noise(x, y, 10, 10, seed) - 1.0)
                + 0.5 * hand.stray * (2.0 * noise(x, y, 20, 20, seed + 1) - 1.0)
        };
        let (wx, wy) = if hand.stray > 0.0 {
            (x + wander(11), y + wander(13))
        } else {
            (x, y)
        };
        let mut spot = self.pattern(wx, wy);
        // Fibres: fine strands lying every way. (Along a slant, a
        // repeat is still a repeat.)
        let strands = [
            noise(x, y, 128, 12, 21),
            noise(x, y, 12, 128, 22),
            noise(x + y, x - y, 90, 8, 23),
            noise(x + y, x - y, 8, 90, 24),
            noise(x + 2.0 * y, 2.0 * x - y, 60, 12, 25),
            noise(2.0 * x + y, x - 2.0 * y, 60, 12, 26),
        ];
        let fibres = strands.into_iter().map(|strand| strand - 0.5).sum::<f64>() / 2.4;
        spot.tone *= 1.0 + 1.6 * hand.fuzz * fibres;
        spot.height += hand.nap * fibres;
        spot
    }

    fn pattern(self, x: f64, y: f64) -> Spot {
        match self {
            Weave::Jersey => knit(x, y, 9, 12, 0.13),
            Weave::Pique => pique(x, y),
            Weave::Mesh => mesh(x, y),
            Weave::Fleece => Spot {
                tone: 0.97 + 0.10 * (noise(x, y, 32, 32, 31) - 0.5) + 0.03 * (noise(x, y, 6, 40, 32) - 0.5),
                height: 0.05 * (noise(x, y, 8, 8, 33) - 0.5) + 0.04 * (noise(x, y, 32, 32, 34) - 0.5),
                bare: 0.0,
            },
            Weave::Sweater => knit(x, y, 3, 4, 0.5),
            Weave::Rib => rib(x, y),
            Weave::Denim => twill(x, y, 24, 3, 0.09, true),
            Weave::Corduroy => corduroy(x, y),
            Weave::Twill => twill(x, y, 33, 2, 0.06, false),
            Weave::Canvas => plain(x, y, 14, 0.10, 0.16, 41),
            Weave::Linen => plain(x, y, 20, 0.20, 0.10, 42),
            Weave::Wool => {
                // A twill felted over: its ribs barely show through.
                let ribs = (TAU * 6.0 * (x + y) / REPEAT).sin();
                let clumps = noise(x, y, 10, 10, 51) - 0.5;
                Spot {
                    tone: 1.0 + 0.015 * ribs + 0.04 * clumps + 0.08 * (noise(x, y, 50, 10, 52) - 0.5),
                    height: 0.012 * ribs + 0.05 * clumps,
                    bare: 0.0,
                }
            }
            Weave::Felt => {
                let matted = noise(x, y, 8, 8, 61) - 0.5;
                Spot {
                    tone: 1.0 + 0.10 * (noise(x, y, 20, 20, 62) - 0.5) + 0.03 * matted,
                    height: 0.10 * (noise(x, y, 20, 20, 63) - 0.5) + 0.05 * matted,
                    bare: 0.0,
                }
            }
            Weave::Ripstop => ripstop(x, y),
            Weave::Satin => {
                // Fine yarns floating a long way down it, nearly flat.
                let (yarn, across) = cell(x, 48);
                let round = (PI * across).sin();
                Spot {
                    tone: 1.0 + 0.05 * (along(yarn, y, 4, 71) - 0.5) + 0.03 * (round - 0.64),
                    height: 0.012 * round + 0.02 * (noise(x, y, 4, 2, 72) - 0.5),
                    bare: 0.0,
                }
            }
            Weave::Leather => leather(x, y),
            Weave::Terry => terry(x, y),
        }
    }
}

/// How sharply a shiny cloth glints.
const GLINT: i32 = 24;

/// The cloth at one place.
struct Spot {
    /// How light it is there of itself: 1, or thereabouts.
    tone: f64,
    /// How far it stands up there, mm.
    height: f64,
    /// How much of it there is undyed yarn: none to 1.
    bare: f64,
}

/// A square of a weave, in no color yet: how light each place of it is,
/// and what of it a dye doesn't take.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    /// How many places it has a side.
    pub side: usize,
    /// How light each place is: 1, taken all together.
    shade: Vec<f32>,
    /// How much of each is undyed yarn.
    bare: Vec<f32>,
    /// The light each throws back, whatever its color.
    gloss: Vec<f32>,
    /// How light its lightest places are (but for a few).
    high: f32,
}

impl Tile {
    /// The tile in a cloth's color: `side` × `side` places from the top
    /// left, a row at a time, four bytes each (red, green, blue, and 255).
    pub fn colored(&self, cloth: Color) -> Vec<u8> {
        let dye = [cloth.r, cloth.g, cloth.b].map(|part| f32::from(part) / 255.0);
        // A light color hasn't the room to be as much lighter where the
        // cloth faces the light: all of it a little darker, then, and
        // its lights nearer together, to keep some of them.
        let top = dye.into_iter().fold(0.0, f32::max);
        let head = 1.0 / top.max(1e-3);
        let (room, lights) = if self.high > head {
            let kept = head.max(1.0 + 0.35 * (self.high - 1.0));
            (head / kept, (kept - 1.0) / (self.high - 1.0))
        } else {
            (1.0, 1.0)
        };
        // On a dark one there's nothing to see by darkening: its fibres
        // catch the light instead.
        let luma = 0.2126 * dye[0] + 0.7152 * dye[1] + 0.0722 * dye[2];
        let dark = 1.0 - smooth(0.0, 0.45, luma);
        let mut bytes = Vec::with_capacity(self.shade.len() * 4);
        for ((&shade, &bare), &gloss) in self.shade.iter().zip(&self.bare).zip(&self.gloss) {
            let caught = 0.22 * dark * (shade - 1.0).max(0.0);
            let lit = if shade > 1.0 {
                1.0 + (shade - 1.0) * lights
            } else {
                shade
            };
            for part in 0..3 {
                let dyed = dye[part] * lit * room + caught;
                let undyed = UNDYED[part] * shade.min(1.12);
                let shown = dyed + (undyed - dyed) * bare + 0.4 * gloss;
                bytes.push((shown.clamp(0.0, 1.0) * 255.0).round() as u8);
            }
            bytes.push(255);
        }
        bytes
    }
}

/// A knit: `wales` stitches across the repeat and `courses` down it,
/// each a V of two legs leaning in to meet at its foot, standing `lift`
/// mm off the cloth.
fn knit(x: f64, y: f64, wales: i64, courses: i64, lift: f64) -> Spot {
    let (wale, u) = cell(x, wales);
    let (course, v) = cell(y, courses);
    // How far a leg's middle is from the middle of the stitch: apart
    // at the top, together at the foot. Each leg as wide as there's
    // room for: no cloth shows between one stitch and the next.
    let side = (u - 0.5).abs();
    let leg = 0.37 - 0.24 * v;
    let strand = (1.0 - ((side - leg) / 0.24).powi(2)).max(0.0).sqrt();
    // Each stitch tucks in under the one above and into the one below.
    let tucked = 0.3 + 0.7 * (PI * v).sin();
    // The yarn's twist, across each leg.
    let twist = (TAU * (2.5 * v + 2.0 * side)).sin();
    Spot {
        tone: 0.84 + 0.16 * strand + 0.03 * twist * strand + 0.04 * (hash(wale, course, 81) - 0.5),
        height: lift * strand * tucked,
        bare: 0.0,
    }
}

/// A polo's knit: rows of small cushions, each row half a cushion along
/// from the last, each cushion with a dimple in its middle.
fn pique(x: f64, y: f64) -> Spot {
    let (row, v) = cell(y, 10);
    let (column, u) = cell(x + (row % 2) as f64 * 0.5 * REPEAT / 8.0, 8);
    let out = (2.0 * u - 1.0).powi(2) + (2.0 * v - 1.0).powi(2);
    let cushion = (1.0 - out).max(0.0);
    Spot {
        tone: 0.86 + 0.14 * cushion.sqrt() + 0.04 * (hash(column, row, 82) - 0.5),
        height: 0.16 * cushion.powf(0.6) - 0.03 * (-out / 0.08).exp(),
        bare: 0.0,
    }
}

/// A fine knit with round holes through it, each row of them half a
/// hole along from the last. (What shows through a hole is dark, not
/// what's under it.)
fn mesh(x: f64, y: f64) -> Spot {
    let mut spot = knit(x, y, 18, 24, 0.05);
    let (across, down) = (REPEAT / 5.0, REPEAT / 6.0);
    let (row, v) = cell(y, 6);
    let (_, u) = cell(x + (row % 2) as f64 * 0.5 * across, 5);
    let from = ((u - 0.5) * across).hypot((v - 0.5) * down);
    let hole = 1.0 - smooth64(0.27, 0.42, from);
    spot.tone *= 1.0 - 0.5 * hole;
    spot.height -= 0.25 * hole;
    spot
}

/// A beanie's ribs: raised wales down it with narrow furrows between,
/// each wale a column of stitches.
fn rib(x: f64, y: f64) -> Spot {
    let (wale, u) = cell(x, 7);
    let (course, v) = cell(y, 11);
    let raised = (PI * u).sin().powf(0.6);
    let stitch = (TAU * v).sin();
    // (The two legs of each stitch, faintly.)
    let legs = (TAU * 2.0 * ((u - 0.5).abs() + 0.5 * v)).sin();
    Spot {
        tone: 0.78 + 0.22 * raised + 0.04 * legs * raised + 0.04 * (hash(wale, course, 83) - 0.5),
        height: 0.30 * raised * (0.88 + 0.12 * stitch),
        bare: 0.0,
    }
}

/// Corduroy: round wales of brushed pile down it, a dark furrow between
/// each and the next.
fn corduroy(x: f64, y: f64) -> Spot {
    let (_, u) = cell(x, 4);
    let ridge = (PI * u).sin().powf(0.45);
    let pile = noise(x, y, 64, 16, 84) - 0.5;
    Spot {
        tone: 0.72 + 0.28 * ridge.sqrt() + 0.10 * pile * ridge,
        height: 0.5 * ridge + 0.05 * (noise(x, y, 10, 32, 85) - 0.5),
        bare: 0.0,
    }
}

/// A plain weave: `count` yarns each way to the repeat, each going over
/// one and under the next. `uneven`: how far one yarn is from another in
/// shade, and from itself along its length.
fn plain(x: f64, y: f64, count: i64, uneven: f64, lift: f64, seed: u32) -> Spot {
    let (i, u) = cell(x, count);
    let (j, v) = cell(y, count);
    // The yarn on top here: a warp (they run down it) or a weft (across).
    let (across, run, yarn, place) = if (i + j) % 2 == 0 {
        (u, v, i, y)
    } else {
        (v, u, j + count, x)
    };
    woven(across, run, yarn, place, uneven, lift, seed)
}

/// A twill: each warp yarn goes over `over` wefts and under one, a step
/// along from its neighbour, so its floats line up on the slant. `denim`:
/// the weft is undyed, and shows where it comes up.
fn twill(x: f64, y: f64, count: i64, over: i64, lift: f64, denim: bool) -> Spot {
    let (i, u) = cell(x, count);
    let (j, v) = cell(y, count);
    let step = (i + j) % (over + 1);
    if step == 0 {
        // The weft, up for one.
        let mut spot = woven(v, u, j + count, x, 0.05, lift, 91);
        if denim {
            spot.bare = 0.55 * (PI * v).sin() * (PI * u).sin().powf(0.5);
        } else {
            spot.tone -= 0.05;
        }
        return spot;
    }
    // The warp, this far along its float.
    let run = ((step - 1) as f64 + v) / over as f64;
    let mut spot = woven(u, run, i, y, if denim { 0.16 } else { 0.06 }, lift, 92);
    if denim {
        // Its twist, across each float.
        spot.tone += 0.04 * (TAU * (u + 3.0 * run)).sin();
    }
    spot
}

/// A yarn where it lies on top of a weave: round `across` it, and going
/// under at each end of its `run` (both none to 1). `yarn` says which it
/// is, and `place` how far along the whole of it this is, mm.
fn woven(across: f64, run: f64, yarn: i64, place: f64, uneven: f64, lift: f64, seed: u32) -> Spot {
    let round = (PI * across).sin();
    // (Level for most of its float, and down steeply at its ends: a
    // length of yarn, not a cushion.)
    let over = (PI * run).sin().powf(0.3);
    let own = hash(yarn, 0, seed) - 0.5;
    let slub = along(yarn, place, 4, seed + 1) - 0.5;
    // Its plies, slanting across it.
    let plies = (TAU * (1.5 * across + 2.0 * run)).sin();
    Spot {
        tone: (0.82 + 0.18 * round * (0.4 + 0.6 * over) + 0.03 * plies * round)
            * (1.0 + uneven * (0.6 * own + 0.8 * slub)),
        height: lift * round * (0.25 + 0.75 * over) * (1.0 + uneven * slub),
        bare: 0.0,
    }
}

/// Nylon: a very fine plain weave, with a pair of thicker yarns each
/// way every half repeat, to stop a tear.
fn ripstop(x: f64, y: f64) -> Spot {
    let mut spot = plain(x, y, 40, 0.06, 0.03, 93);
    let cord = |at: f64| {
        let within = at.rem_euclid(REPEAT / 2.0);
        let from = within.min(REPEAT / 2.0 - within);
        (1.0 - ((from - 0.13) / 0.09).powi(2)).max(0.0)
    };
    let cords = cord(x).max(cord(y));
    spot.tone += 0.05 * cords;
    spot.height += 0.10 * cords;
    spot
}

/// Leather: pebbles of grain, raised, with a darker crease round each.
fn leather(x: f64, y: f64) -> Spot {
    let (near, next) = nearest(x, y, 14, 0.9, 94);
    let inside = smooth64(0.0, 0.32, next - near);
    let dome = (1.0 - (near / 0.7).powi(2)).max(0.0);
    Spot {
        tone: 0.90 + 0.10 * inside + 0.06 * (noise(x, y, 4, 4, 95) - 0.5),
        height: 0.05 * inside * (0.5 + 0.5 * dome) + 0.03 * (noise(x, y, 5, 5, 98) - 0.5),
        bare: 0.0,
    }
}

/// A towel: loops standing off it, one to each small square but not in
/// the middle of it, in thicker and thinner clumps.
fn terry(x: f64, y: f64) -> Spot {
    let (near, _) = nearest(x, y, 20, 0.9, 96);
    let loops = (1.0 - (near / 0.66).powi(2)).max(0.0);
    let clumps = noise(x, y, 4, 4, 97) - 0.5;
    Spot {
        tone: 0.84 + 0.16 * loops + 0.08 * clumps,
        height: 0.20 * loops + 0.15 * clumps,
        bare: 0.0,
    }
}

/// Which of `count` to the repeat a place (mm, one way) is in, and how
/// far through it: none to 1.
fn cell(at: f64, count: i64) -> (i64, f64) {
    let scaled = at / REPEAT * count as f64;
    let whole = scaled.floor();
    ((whole as i64).rem_euclid(count), scaled - whole)
}

/// A number from none to 1 for a pair of whole ones: always the same for
/// the same pair and seed, and nothing to do with its neighbours'.
pub(crate) fn hash(x: i64, y: i64, seed: u32) -> f64 {
    let mut mixed = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ u64::from(seed).wrapping_mul(0x1656_67B1_9E37_79F9);
    mixed ^= mixed >> 31;
    mixed = mixed.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    mixed ^= mixed >> 32;
    mixed = mixed.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    mixed ^= mixed >> 29;
    (mixed >> 11) as f64 / (1u64 << 53) as f64
}

/// Smooth lumps, none to 1: `across` × `down` of them to the repeat, and
/// the same again in the next repeat.
fn noise(x: f64, y: f64, across: i64, down: i64, seed: u32) -> f64 {
    let (u, v) = (x / REPEAT * across as f64, y / REPEAT * down as f64);
    let (i, j) = (u.floor(), v.floor());
    let (a, b) = (ease(u - i), ease(v - j));
    let at = |di: i64, dj: i64| {
        hash(
            (i as i64 + di).rem_euclid(across),
            (j as i64 + dj).rem_euclid(down),
            seed,
        )
    };
    let (top, bottom) = (
        at(0, 0) + (at(1, 0) - at(0, 0)) * a,
        at(0, 1) + (at(1, 1) - at(0, 1)) * a,
    );
    top + (bottom - top) * b
}

/// Smooth lumps along one yarn, `lumps` to the repeat: each yarn its own.
fn along(yarn: i64, place: f64, lumps: i64, seed: u32) -> f64 {
    let scaled = place / REPEAT * lumps as f64;
    let whole = scaled.floor();
    let at = |step: i64| hash(yarn, (whole as i64 + step).rem_euclid(lumps), seed);
    at(0) + (at(1) - at(0)) * ease(scaled - whole)
}

/// How far a place is from the nearest of a scatter of points, and from
/// the next nearest, in squares: a point to each of `count` × `count`
/// squares to the repeat, as far off its square's middle as `loose` (none
/// to 1) lets it be.
fn nearest(x: f64, y: f64, count: i64, loose: f64, seed: u32) -> (f64, f64) {
    let (u, v) = (x / REPEAT * count as f64, y / REPEAT * count as f64);
    let (i, j) = (u.floor() as i64, v.floor() as i64);
    let (mut near, mut next) = (f64::MAX, f64::MAX);
    for dj in -1..=1 {
        for di in -1..=1 {
            let (ci, cj) = (i + di, j + dj);
            let (wi, wj) = (ci.rem_euclid(count), cj.rem_euclid(count));
            let px = ci as f64 + 0.5 + loose * (hash(wi, wj, seed) - 0.5);
            let py = cj as f64 + 0.5 + loose * (hash(wi, wj, seed + 1) - 0.5);
            let from = (u - px).hypot(v - py);
            if from < near {
                (near, next) = (from, near);
            } else if from < next {
                next = from;
            }
        }
    }
    (near, next)
}

fn ease(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// None below `from`, 1 above `to`, and smoothly between.
fn smooth64(from: f64, to: f64, at: f64) -> f64 {
    ease(((at - from) / (to - from)).clamp(0.0, 1.0))
}

fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let t = ((at - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let length = dot(v, v).sqrt();
    v.map(|part| part / length)
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small tile, quick to make: 64 places a side, each worked out
    /// four times over.
    fn small(weave: Weave) -> Tile {
        weave.tile_from(64, 2)
    }

    fn mean(bytes: &[u8]) -> [f64; 3] {
        let mut sum = [0.0; 3];
        for place in bytes.as_chunks::<4>().0.iter() {
            for part in 0..3 {
                sum[part] += f64::from(place[part]);
            }
        }
        sum.map(|part| part / (bytes.len() / 4) as f64)
    }

    #[test]
    fn each_weave_is_kept_by_a_name_of_its_own() {
        for weave in Weave::ALL {
            assert_eq!(Weave::of(weave.key()), Some(weave));
            assert!(!weave.name().is_empty());
        }
        let mut keys: Vec<_> = Weave::ALL.iter().map(|weave| weave.key()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), Weave::ALL.len());
        assert_eq!(Weave::of("tartan"), None);
    }

    #[test]
    fn a_tile_is_a_square_of_places_in_the_cloths_color() {
        let teal = Color::rgb(40, 120, 130);
        for weave in Weave::ALL {
            let tile = small(weave);
            let bytes = tile.colored(teal);
            assert_eq!((tile.side, bytes.len()), (64, 64 * 64 * 4), "{weave:?}");
            assert!(
                bytes.as_chunks::<4>().0.iter().all(|place| place[3] == 255),
                "{weave:?}"
            );
            // It's a picture of something: lighter here, darker there.
            let greens: Vec<u8> = bytes.as_chunks::<4>().0.iter().map(|place| place[1]).collect();
            let (low, high) = (greens.iter().min().unwrap(), greens.iter().max().unwrap());
            assert!(high - low >= 12, "{weave:?} is flat: {low} to {high}");
            // And taken all together, the color it was given (but denim,
            // whose weft is its own).
            if weave != Weave::Denim {
                let mean = mean(&bytes);
                for (part, want) in mean.into_iter().zip([40.0, 120.0, 130.0]) {
                    assert!((part - want).abs() < 10.0, "{weave:?}: {mean:?}");
                }
            }
        }
    }

    #[test]
    fn a_weave_repeats_from_one_tile_into_the_next() {
        // The cloth a repeat along, either way, is the cloth here: laid
        // side by side, tiles show no seam.
        for weave in Weave::ALL {
            let hand = weave.hand();
            for step in 0..400 {
                let (x, y) = (
                    0.137 + 0.731 * f64::from(step % 20),
                    0.291 + 0.397 * f64::from(step / 20),
                );
                let here = weave.spot(x, y, &hand);
                for (dx, dy) in [(REPEAT, 0.0), (0.0, REPEAT), (-REPEAT, 2.0 * REPEAT)] {
                    let there = weave.spot(x + dx, y + dy, &hand);
                    let apart = (here.tone - there.tone).abs()
                        + (here.height - there.height).abs()
                        + (here.bare - there.bare).abs();
                    assert!(apart < 1e-6, "{weave:?} at {x}, {y} and {dx}, {dy} along: {apart}");
                }
            }
        }
    }

    #[test]
    fn a_light_cloth_keeps_its_lights_and_a_dark_one_shows_its_weave() {
        let tile = small(Weave::Canvas);
        // White: no place brighter than white can be, and not all of
        // them at it.
        let white = tile.colored(Color::WHITE);
        let full = white.as_chunks::<4>().0.iter().filter(|place| place[0] == 255).count();
        assert!(full < white.len() / 4 / 10, "{full} places are flat white");
        assert!(mean(&white)[0] > 200.0);
        // Black: its yarns still to be seen.
        let black = tile.colored(Color::BLACK);
        let reds: Vec<u8> = black.as_chunks::<4>().0.iter().map(|place| place[0]).collect();
        assert!(reds.iter().max().unwrap() - reds.iter().min().unwrap() >= 6);
        assert!(mean(&black)[0] < 30.0);
    }

    #[test]
    fn denims_weft_stays_pale_whatever_its_warp_is_dyed() {
        let indigo = small(Weave::Denim).colored(Color::rgb(30, 45, 90));
        let pale = indigo.as_chunks::<4>().0.iter().filter(|place| place[0] > 80).count();
        let places = indigo.len() / 4;
        assert!(pale > places / 50 && pale < places / 3, "{pale} of {places}");
        // A twill of the same dye has none.
        let twill = small(Weave::Twill).colored(Color::rgb(30, 45, 90));
        assert_eq!(twill.as_chunks::<4>().0.iter().filter(|place| place[0] > 80).count(), 0);
    }

    #[test]
    fn a_tile_of_no_size_is_nothing() {
        assert!(Weave::Felt.tile(0).colored(Color::WHITE).is_empty());
    }

    #[test]
    fn a_small_tile_is_the_average_of_a_large_one() {
        // Not a few of its places picked out: a tile an eighth the size
        // is as light, taken all together, and flatter.
        let fine = Weave::Linen.tile_from(128, 1).colored(Color::rgb(150, 140, 120));
        let coarse = Weave::Linen.tile_from(16, 8).colored(Color::rgb(150, 140, 120));
        assert!((mean(&fine)[0] - mean(&coarse)[0]).abs() < 3.0);
        let spread = |bytes: &[u8]| {
            let reds: Vec<u8> = bytes.as_chunks::<4>().0.iter().map(|place| place[0]).collect();
            reds.iter().max().unwrap() - reds.iter().min().unwrap()
        };
        assert!(spread(&coarse) < spread(&fine));
    }
}
