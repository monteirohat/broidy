//! An eye, made from how it's set: the first of the smart objects (see
//! [`super::smart`]).
//!
//! An [`Eye`] says what the eye is (its style, how large it is and
//! where, its white, its iris, its pupil, the light on it, the line
//! round it and its lashes), and [`Eye::made`] makes of that the
//! objects it's sewn as, each an object like any other: a fill, a satin
//! between two sides, a running stitch. Nothing of what it's set as is
//! changed by the making: an eye too small to have its iris sewn has it
//! again when it's made larger.
//!
//! What's made is worked out in the eye's own frame, its middle at the
//! origin, level and unflipped, in this order:
//!
//! 1. **What's drawn.** The opening between the lids, the iris and the
//!    pupil as ellipses, each kept inside what holds it: the iris in
//!    the opening, the pupil in the iris.
//! 2. **What's sewn at this size.** By how large each thing is on the
//!    cloth, not by a scale: a white of which too little shows isn't
//!    sewn, an iris too thin a ring round its pupil is left to the
//!    pupil, a highlight too small to be more than a needle's hole is
//!    left out, and so are lashes with no room between them.
//! 3. **What's under.** A part that's covered by a large one sewn
//!    after it is cut back to reach only a little way under it; under a
//!    small one it's sewn whole, which is less to go wrong than a hole
//!    cut for it. A highlight is always sewn over what it's on.
//! 4. **How each is sewn.** A part narrow enough is a satin between its
//!    two sides, a ring narrow enough a satin round it, anything else a
//!    fill; a line is a satin where it's wide enough to be one, and a
//!    running stitch, three times over or once, where it isn't.
//!
//! Then the whole is put where the eye is: flipped, turned, moved. The
//! light is the page's and not the eye's: a highlight stays to the side
//! the light comes from however the eye is turned or flipped.
//!
//! Since 0.3.16 (the Eye Generator's second phase):
//!
//! - **Seven styles**: a person's eye (Realistic), an anime eye and a
//!   cat's (its pupil a slit) besides the four there were. A person's
//!   and an anime eye have their upper lid's line heavier, thinner to
//!   its ends, and a thin line under the eye in place of the line all
//!   round it.
//! - **Detail by level** ([`EyeDetail`]): micro and small as they were,
//!   then standard, detailed from 12 mm (a line round the iris's rim,
//!   [`EyePart::Limbus`]) and advanced from 18 mm (the iris's fibers,
//!   [`EyePart::Fibers`]); a shaded iris has more bands at each.
//! - **A shaded iris** ([`IrisShading`]): rings of thread from the
//!   pupil out to the rim, from one thread to another through the
//!   colors between, as many as there's room for at its level; solid
//!   where two wouldn't fit.
//! - **Lashes under the eye**, for the styles that have them.
//! - **Where it looks taken toward a point** ([`Eye::looking_at`]), as
//!   the pupil's dragged on the cloth.
//!
//! An eye kept by 0.3.15 has none of these fields: read, it's made as it
//! was.

use serde::{Deserialize, Serialize};

use super::color::{Color, Spool};
use super::copies::Placed;
use super::design::Object;
use super::flower::grained;
use super::stitch::{
    FillStitch, FillUnderlay, FlowJoin, FlowPattern, FlowStitch, RunStitch, SatinStitch, SatinUnderlay, Stitch,
};
use crate::geom::{Area, FillRule, Fit, Path, Point, Transform, polyline, pt};
use crate::stitch::columns::columns;
use crate::stitch::satin::Rails;

/// The least an eye is across, and the most, mm.
pub const EYE_LEAST: f64 = 1.0;
pub const EYE_MOST: f64 = 400.0;
/// What else an eye's settings are kept between (see [`Eye::sound`]),
/// the least and the most of each: how far it's turned, degrees; how
/// large its iris and pupil are, shares; where the light comes from,
/// degrees; how large its highlights are, shares; how wide its line is,
/// mm; and how long its lashes are, mm. (Named since 0.3.17, for what's
/// asked of an eye by an agent to be held to them.)
pub const EYE_TURNS: (f64, f64) = (-360.0, 360.0);
pub const IRIS_SIZES: (f64, f64) = (0.1, 1.0);
pub const PUPIL_SIZES: (f64, f64) = (0.05, 1.0);
pub const LIGHTS: (f64, f64) = (-360.0, 720.0);
pub const HIGHLIGHT_SIZES: (f64, f64) = (0.0, 0.6);
pub const HIGHLIGHT_2_SIZES: (f64, f64) = (0.0, 0.3);
pub const OUTLINE_WIDTHS: (f64, f64) = (0.2, 3.0);
pub const LASH_LENGTHS: (f64, f64) = (0.5, 15.0);
/// The least across a part is sewn at, mm: less than this of it
/// showing, and it's left out.
pub(super) const FEATURE: f64 = 1.0;
/// The least across a highlight is sewn at, mm: under it, its satin
/// would be narrower than a satin sews cleanly at, and it would be a
/// needle's hole in white and no light.
const HIGHLIGHT_LEAST: f64 = 1.3;
/// The narrowest a satin is made, on the average along it, mm: what
/// the checks say a satin narrower than is better as another stitch
/// (see [`super::Settings::narrow_satin`]).
pub(super) const NARROWEST: f64 = 1.0;
/// How near its outlines are fitted to what's worked out, mm: well
/// under a thread's width, so a part kept inside another is inside it
/// still in curves.
pub(super) const FIT: Fit = Fit {
    tolerance: 0.02,
    corner: Some(40.0),
};
/// An eye under this across, mm, is its dark part alone; one under
/// [`SMALL`] has no white and one highlight at most.
const MICRO: f64 = 4.0;
const SMALL: f64 = 8.0;
/// The widest a part is sewn as satin, mm: a longer stitch lies loose.
pub(super) const SATIN_MOST: f64 = 6.0;
/// The widest a round part is sewn as satin, mm, and how much longer
/// than it's wide a part is to be long and not round: a round part's
/// column ends in a pile of short stitches at each end, so a larger
/// one is a fill.
const ROUND_SATIN_MOST: f64 = 3.5;
const LONG: f64 = 1.5;
/// A line this wide or wider, mm, is a satin; under [`TRIPLE_FROM`]
/// it's a running stitch sewn once, and between them three times over.
pub(super) const SATIN_LINE: f64 = 1.0;
pub(super) const TRIPLE_FROM: f64 = 0.45;
/// How far a part reaches under the one sewn over it, mm.
pub(super) const OVERLAP: f64 = 0.25;
/// What's this far across or more, mm, has what's under it cut back.
pub(super) const CUT_LEAST: f64 = 2.5;
/// The least between two lashes at the lid, mm, and the shortest lash.
const LASH_APART: f64 = 0.8;
const LASH_LEAST: f64 = 0.8;
/// How far before and after a lash's root the lid's way there is taken
/// from, in mm: far less than a stretch of the lid's line is long.
const LASH_WAY: f64 = 1e-3;
/// How many lashes under it as they come, and how long, mm (since
/// 0.3.16: a person's and an anime eye's are set in their style).
const LOWER_LASHES: (u32, f64) = (5, 2.0);
/// The crease over a person's upper lid (since 0.3.16): from where to
/// where along the lid's line it goes (shares of it, from the inner
/// corner), how far over the line's edge it is at its ends, mm, and how
/// much higher over the lid's middle, as a share of half the eye's
/// height; and how wide a line it's sewn as (a running stitch once: a
/// fold in the skin, softer than the lid's own line).
const CREASE_ALONG: (f64, f64) = (0.18, 0.9);
const CREASE_CLEAR: f64 = 0.6;
const CREASE_RISE: f64 = 0.17;
const CREASE_WIDE: f64 = 0.3;
/// A stitch of a line of the eye's, mm: short, to follow its curves.
pub(super) const LINE_STITCH: f64 = 1.2;
/// How wide a closed lid is at its ends, as a share of its middle.
const TAPER: f64 = 0.45;
/// How many straight pieces the opening's edge is worked out in.
const RIM: usize = 96;
/// An eye this far across or more, mm, the smaller way, is made with
/// more detail: from [`DETAILED`] a usual iris has a ring 2 mm wide or
/// more round its pupil, room for a line half a millimetre wide on its
/// rim with a millimetre and a half of its color still showing; from
/// [`ADVANCED`] the ring is 3 mm or more, room for fibers two stitches
/// long between the pupil and that line.
const DETAILED: f64 = 12.0;
const ADVANCED: f64 = 18.0;
/// The narrowest band of a shaded iris, mm: a satin ring sews cleanly
/// from a millimetre, and a band shows a millimetre and more of itself
/// with the quarter of one the band before reaches under it.
const BAND: f64 = 1.35;
/// Where two bands of a shaded iris meet (since 0.3.16): how far apart
/// its teeth are halfway out the ring round the pupil, mm, a long stitch
/// and a short; and how far each reaches out of the ring between the
/// bands and in, mm. (A tooth is as long as two or three of a satin's
/// stitches are apart, and in and out together half a band and more,
/// to be seen; the bands, toothed alike one under the other, are as
/// wide all the way round as they were.)
const TOOTH: f64 = 2.4;
const TOOTH_DEEP: f64 = 0.3;
/// How much farther short of the lids each band of a shaded iris stops
/// than the one before, where an expression moves them, mm (since 0.3.17).
const BAND_SHADOW: f64 = 0.5;
/// How far round a light the edge between two bands has no teeth, mm,
/// and how far on from there they grow to their depth.
const CALM_NEAR: f64 = 0.3;
const CALM_FADE: f64 = 1.0;
/// How much taller than the opening a person's iris is, round: its
/// lids cut it, top and bottom.
const PERSON_IRIS: f64 = 1.1;
/// How tall a slit is, as a share of what it's in; and the least half
/// of it is across where it's a satin, mm, for its satin to be as wide
/// as one is made on the average (a slit averages two thirds of its
/// widest): narrower, it's a line down its middle (since 0.3.16).
const SLIT_TALL: f64 = 0.9;
const SLIT_LEAST: f64 = 0.85;
/// A pupil that's a rounded bar (since 0.3.17): how tall it is, as a
/// share of how wide; and how much of its smaller half its corners are
/// rounded by.
const BAR_TALL: f64 = 0.62;
const BAR_ROUND: f64 = 0.55;
/// How far inside what it's in a slit sewn as a line stops, mm: under
/// the edge of the line round the eye, where that's a satin.
const SLIT_IN: f64 = OVERLAP;
/// The line round the iris's rim: how wide, as a share of the eye's
/// smaller way across, and the least and most; and how many times its
/// width the ring round the pupil is to be, for it.
const LIMBUS: (f64, f64, f64) = (0.04, TRIPLE_FROM, 1.2);
const LIMBUS_ROOM: f64 = 3.0;
/// The iris's fibers: the least ring round the pupil they're sewn in,
/// how far apart they are halfway out, the shortest that shows, how far
/// under the pupil each begins, and how far from the iris's edge they
/// stay, mm.
const FIBER_RING: f64 = 2.8;
const FIBER_APART: f64 = 1.4;
const FIBER_LEAST: f64 = 1.5;
const FIBER_UNDER: f64 = 0.35;
const FIBER_EDGE: f64 = 0.3;
/// How long each fiber reaches toward the rim, as a share of the way,
/// one after another.
const FIBER_REACH: [f64; 4] = [0.9, 0.78, 0.86, 0.74];
/// How far 0.3.16's fibers reach on the average, and how unlike they
/// are, as a texture's variation says it (since 0.3.17).
const FIBER_REACH_MEAN: f64 = 0.82;
const FIBER_VARIATION: f64 = 0.3;
/// A two-tone iris's collar: how much nearer its fibers are than 0.3.16's
/// are, and how far out they reach (since 0.3.17).
const COLLAR_APART: f64 = 0.55;
const COLLAR_REACH: f64 = 0.4;
/// How near fibers out from under the pupil and back come to one another
/// at its edge at the most, as a texture sets them, mm: nearer, two
/// passes of each over the iris went over the checks' density there
/// (since 0.3.17; 0.3.16's are as they were, farther apart).
const FIBER_EDGE_APART: f64 = 0.7;
/// A Flow Run's fibres: how far apart, mm; how long, natural and
/// irregular ones, as a share of the ring; how unlike irregular ones are;
/// how far a spiral turns, degrees, as it comes and at most (since 0.3.17).
const FLOW_APART: f64 = 0.9;
const FLOW_LONG: f64 = 0.6;
const FLOW_SHORT: f64 = 0.3;
const IRREGULAR_VARIATION: f64 = 0.7;
const SPIRAL_TURN: f64 = 35.0;
pub const SPIRAL_MOST: f64 = 80.0;
/// How far a Flow Run's fibres keep from the pupil, mm; the least room
/// there is for them, mm²; the shortest a stroke is, and a stitch, mm;
/// and the longest way from one stroke to the next sewn across, mm.
const FLOW_CLEAR: f64 = 0.3;
const FLOW_LEAST: f64 = 4.0;
const FLOW_STROKE_LEAST: f64 = 1.0;
const FLOW_SHORTEST: f64 = 0.6;
const FLOW_JUMP: f64 = 5.0;
/// How narrow a Flow Run's room may be and still have strokes sewn
/// across it, either side of its middle, mm.
const FLOW_NECK: f64 = 0.4;
/// How far apart a Flow Run's strokes are as its amount comes to none,
/// mm: no farther than one is sewn across to the next, so none is left a
/// run too short by itself.
const FLOW_SPARSE: f64 = 2.0;
/// What fibres can be set to: how much of them there is, how unlike
/// they are, how far apart, mm, and how long, as a share of the ring
/// (since 0.3.17).
pub const TEXTURE_AMOUNT: (f64, f64) = (0.1, 1.0);
pub const TEXTURE_VARIATION: (f64, f64) = (0.0, 1.0);
pub const FIBRE_SPACING: (f64, f64) = (0.4, 4.0);
pub const FIBRE_LENGTH: (f64, f64) = (0.1, 1.0);
/// The line round the rim: how wide it can be set, mm (since 0.3.17).
pub const LIMBUS_WIDTH: (f64, f64) = (0.1, 3.0);
/// The shadow under an upper lid: how far apart its strokes are along
/// the lid, mm; from and to how far along it; how far across the opening
/// the long ones reach and the short ones as a share of that; the
/// longest, mm; and the fewest there are (since 0.3.17).
const LID_SHADE_APART: f64 = 1.5;
const LID_SHADE_ALONG: (f64, f64) = (0.14, 0.86);
const LID_SHADE_DEPTH: f64 = 0.22;
const LID_SHADE_SHORT: f64 = 0.55;
const LID_SHADE_MOST: f64 = 3.0;
const LID_SHADE_LEAST: usize = 6;
/// How far under the lid's line a stroke begins, mm: under where the
/// line's edge, what's in the opening and the lid meet, which is as much
/// thread as a square millimetre takes.
const LID_SHADE_UNDER: f64 = 1.0;
/// How far a stroke keeps from the iris's edge, mm, looked at in so many
/// places along it: where the iris's edge meets the lid, its line, the
/// iris's ends and the white's are as much thread as a square millimetre
/// takes.
const LID_SHADE_CLEAR: f64 = 0.6;
const LID_SHADE_LOOKS: usize = 6;
/// How far an expression's lids keep from a pupil, mm, or as a share of
/// the ring round it, the farther; and how many halvings the most they
/// can be moved is found in (since 0.3.17).
const LID_PUPIL_CLEAR: f64 = 0.6;
const LID_PUPIL_SHARE: f64 = 0.3;
const LID_PUPIL_STEPS: usize = 16;
/// The least a piece of an expressed eye's white is, mm², and a hole in
/// it: less is dust (since 0.3.17).
const WHITE_LEAST: f64 = 0.05;
/// The least an expression makes a pupil across, mm (since 0.3.17).
const PUPIL_LEAST: f64 = 2.6;
/// An expression's intensity where none is set, and what it can be set
/// to (since 0.3.17).
pub const EXPRESSION_USUAL: f64 = 0.5;
pub const EXPRESSION_INTENSITY: (f64, f64) = (0.0, 1.0);
/// An eyebrow: how thick it can be, mm, and as it comes; how high over
/// the eye, as a share of its height, and as it comes; how far along the
/// eye it goes, as shares of half its width either side of its middle;
/// and how thin at its outer end, as a share of its thickest (since
/// 0.3.17).
pub const BROW_THICK: (f64, f64, f64) = (0.4, 4.0, 1.6);
pub const BROW_RISE: (f64, f64, f64) = (0.1, 1.0, 0.3);
const BROW_ALONG: (f64, f64) = (-0.95, 1.1);
const BROW_TAPER: f64 = 0.3;
/// The inner ring: how far out of the pupil at the least, mm, and as a
/// share of the ring round the pupil, the farther (far enough for the
/// pupil's edge, fibers out from under it and the ring not to be in one
/// square millimetre, which went over the checks' density); how far
/// inside the iris's edge and a light's, and the least ring it's sewn in,
/// mm.
const INNER_RING_OUT: f64 = 0.8;
const INNER_RING_SHARE: f64 = 0.1;
const INNER_RING_IN: f64 = 0.3;
const INNER_RING_ROOM: f64 = 2.0;

/// The styles of eye there are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EyeStyle {
    /// Round and dark, with its light: a teddy bear's.
    #[default]
    Cute,
    /// An iris from lid to lid round a pupil, in a dark line: a dog's.
    Animal,
    /// Tall, with its white showing round a large iris.
    Cartoon,
    /// A person's: wide and low, its lids not alike, the upper one's
    /// line heavier, an iris the lids cut, shaded, with the line of its
    /// rim (since 0.3.16).
    Realistic,
    /// An anime character's: taller than wide, a tall oval iris shaded
    /// to its rim, the upper lid heavy with a flick past its outer
    /// corner, large lights (since 0.3.16).
    Anime,
    /// A cat's, or a reptile's: an iris from lid to lid, shaded, and a
    /// slit for a pupil, its corners raised (since 0.3.16).
    Cat,
    /// Closed: the line of its lid, and its lashes.
    Sleeping,
}

impl EyeStyle {
    pub const ALL: [EyeStyle; 7] = [
        EyeStyle::Cute,
        EyeStyle::Animal,
        EyeStyle::Cartoon,
        EyeStyle::Realistic,
        EyeStyle::Anime,
        EyeStyle::Cat,
        EyeStyle::Sleeping,
    ];

    /// Whether it's an open eye: one with something between its lids.
    pub fn open(self) -> bool {
        self != EyeStyle::Sleeping
    }

    /// The size an eye of the style has where none is said, mm: a
    /// closed one as wide as an open one, and lower, its lid a gentle
    /// curve; a person's wide and low; an anime one tall.
    pub fn usual(self) -> (f64, f64) {
        match self {
            EyeStyle::Sleeping => (Eye::USUAL.0, 4.5),
            EyeStyle::Realistic => (28.0, 14.0),
            EyeStyle::Anime => (14.0, 16.0),
            _ => Eye::USUAL,
        }
    }

    /// Whether an eye of the style has lashes under it where they're
    /// asked for: a cartoon's, a person's, an anime one. (A bear's, a
    /// dog's and a cat's have none, and a closed eye has its own.)
    pub fn lower_lashes(self) -> bool {
        matches!(self, EyeStyle::Cartoon | EyeStyle::Realistic | EyeStyle::Anime)
    }

    /// Whether an eye of the style has a crease over its upper lid where
    /// it's asked for: a person's (since 0.3.16).
    pub fn crease(self) -> bool {
        self == EyeStyle::Realistic
    }

    /// Whether its line round the eye is its upper lid's, heavier and
    /// thinner to its ends, with a thin line under the eye.
    pub fn lidded(self) -> bool {
        matches!(self, EyeStyle::Realistic | EyeStyle::Anime)
    }
}

/// How much detail an eye is made with: by how large it is the smaller
/// way across, never by what it's set as, so a small eye made large
/// again has all of it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EyeDetail {
    /// Under 4 mm: its dark part alone.
    Micro,
    /// Under 8 mm: no white, one highlight at most, a solid iris.
    Small,
    /// Under 12 mm: all it's set as; a shaded iris in two bands.
    Standard,
    /// Under 18 mm: a line round the iris's rim; three bands.
    Detailed,
    /// From 18 mm: the iris's fibers; four bands.
    Advanced,
}

impl EyeDetail {
    /// The detail an eye `across` mm the smaller way is made with.
    pub fn of(across: f64) -> EyeDetail {
        if across < MICRO {
            EyeDetail::Micro
        } else if across < SMALL {
            EyeDetail::Small
        } else if across < DETAILED {
            EyeDetail::Standard
        } else if across < ADVANCED {
            EyeDetail::Detailed
        } else {
            EyeDetail::Advanced
        }
    }

    /// The most bands a shaded iris is sewn in at this detail.
    fn bands(self) -> usize {
        match self {
            EyeDetail::Micro | EyeDetail::Small => 0,
            EyeDetail::Standard => 2,
            EyeDetail::Detailed => 3,
            EyeDetail::Advanced => 4,
        }
    }
}

/// How an iris is shaded: in its own thread, or from it to another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IrisShading {
    /// All in its own thread.
    #[default]
    Solid,
    /// Its own thread at the pupil, shading out to the other at its rim.
    Outward,
    /// Its own thread at its rim, shading in to the other at the pupil.
    Inward,
}

impl IrisShading {
    pub const ALL: [IrisShading; 3] = [IrisShading::Solid, IrisShading::Outward, IrisShading::Inward];
}

/// What an iris's texture is, over how it's shaded (since 0.3.17: 0.3.16
/// had its fibers or none, which an eye keeps as [`Eye::fibers`] says,
/// and four more are kept in [`Eye::iris_pattern`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IrisPattern {
    /// None: the iris as its shading makes it.
    Solid,
    /// 0.3.16's fibers: each out from under the pupil toward the rim and
    /// back, in a shade of the iris's own thread.
    Radial,
    /// Long fibres all over the ring, out from the pupil, side by side as
    /// rows are, each moved a little off its even place: a Flow Run.
    NaturalFibres,
    /// Natural fibres turned about the pupil, the way its turn says.
    Spiral,
    /// A collar round the pupil: short fibres close together, out from
    /// under it and back.
    TwoTone,
    /// Short fibres of unlike lengths and ways, begun and ended all over
    /// the ring: a Flow Run.
    IrregularFibres,
}

impl IrisPattern {
    pub const ALL: [IrisPattern; 6] = [
        IrisPattern::Solid,
        IrisPattern::Radial,
        IrisPattern::NaturalFibres,
        IrisPattern::Spiral,
        IrisPattern::TwoTone,
        IrisPattern::IrregularFibres,
    ];

    /// Whether it's kept as an eye of 0.3.16 keeps it, in [`Eye::fibers`].
    fn kept_before(self) -> bool {
        matches!(self, IrisPattern::Solid | IrisPattern::Radial)
    }

    /// Whether it's sewn as a Flow Run: strokes laid over the ring, clear
    /// of the pupil, and not out from under it and back.
    pub fn flowing(self) -> bool {
        matches!(
            self,
            IrisPattern::NaturalFibres | IrisPattern::Spiral | IrisPattern::IrregularFibres
        )
    }

    /// Whether it's sewn in the iris's second thread (the one a shaded
    /// iris shades to): all but 0.3.16's fibers, in a shade of its own.
    pub fn second_thread(self) -> bool {
        !self.kept_before()
    }
}

/// An iris's texture as it's sewn: what's set of it, and the pattern's
/// own where nothing is (since 0.3.17).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IrisTexture {
    /// How much of it there is, 0 to 1: of 0.3.16's fibers and a collar,
    /// the share of them sewn; of a Flow Run, how close its strokes are
    /// set, all of them at 1.
    pub amount: f64,
    /// How unlike its fibres are in length and way, 0 to 1.
    pub variation: f64,
    /// How far apart its fibres are, mm.
    pub spacing: f64,
    /// How long they are, as a share of the ring from the pupil out.
    pub length: f64,
    /// How far a spiral's fibres are turned from straight out, degrees.
    pub turn: f64,
}

/// The shapes a pupil has (since 0.3.17 five: 0.3.16's three, which an
/// eye keeps as [`Eye::pupil_round`] and [`Eye::pupil_slit`] say, and two
/// more, kept in [`Eye::pupil_shape`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PupilShape {
    Round,
    /// As the eye is shaped, wider than tall or taller than wide.
    Oval,
    /// Upright and pointed at its ends: a cat's or a snake's.
    Slit,
    /// Lying level and pointed at its ends: a goat's.
    HorizontalSlit,
    /// A bar wider than tall with its corners rounded: a sheep's, an
    /// octopus's.
    RoundedRectangle,
}

impl PupilShape {
    pub const ALL: [PupilShape; 5] = [
        PupilShape::Round,
        PupilShape::Oval,
        PupilShape::Slit,
        PupilShape::HorizontalSlit,
        PupilShape::RoundedRectangle,
    ];

    /// Whether it's kept as an eye of 0.3.16 keeps its pupil, in
    /// [`Eye::pupil_round`] and [`Eye::pupil_slit`].
    fn kept_before(self) -> bool {
        matches!(self, PupilShape::Round | PupilShape::Oval | PupilShape::Slit)
    }

    /// Whether it's a slit, upright or level: sewn as a line down its
    /// middle where it's too narrow for a satin, and nothing's cut from
    /// what it's on for it.
    fn slit(self) -> bool {
        matches!(self, PupilShape::Slit | PupilShape::HorizontalSlit)
    }
}

/// What an eye's face says (since 0.3.17): its lids, its opening, its
/// pupil, its lights and lashes, and its eyebrow, where it has one, each
/// as far from how it is as the expression's intensity says. Neutral, at
/// any intensity, is the eye as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Expression {
    #[default]
    Neutral,
    /// Its lower lid pushed up into a smile, its pupil and lights larger.
    Happy,
    /// Its upper lid drooping toward its outer corner, its lights larger;
    /// its eyebrow's inner end raised.
    Sad,
    /// Its upper lid low at its inner corner, its lower raised, its pupil
    /// and lights smaller; its eyebrow's inner end down.
    Angry,
    /// Opened wide, its pupil small; its eyebrow raised and arched.
    Surprised,
    /// Its upper lid low all along, its lashes shorter; its eyebrow low.
    Sleepy,
    /// Opened a little more above and less below, its pupil larger; its
    /// eyebrow's outer end raised.
    Curious,
    /// Its lower lid pushed up a little, its lights larger; its eyebrow a
    /// little raised.
    Friendly,
}

impl Expression {
    pub const ALL: [Expression; 8] = [
        Expression::Neutral,
        Expression::Happy,
        Expression::Sad,
        Expression::Angry,
        Expression::Surprised,
        Expression::Sleepy,
        Expression::Curious,
        Expression::Friendly,
    ];
}

/// How an eyebrow's line is shaped (since 0.3.17).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowShape {
    /// Highest past its middle, well curved.
    #[default]
    Arched,
    /// A gentle curve.
    Soft,
    /// All but straight.
    Straight,
    /// Rising straight to a corner past its middle, and down from it.
    Angled,
}

impl BrowShape {
    pub const ALL: [BrowShape; 4] = [
        BrowShape::Arched,
        BrowShape::Soft,
        BrowShape::Straight,
        BrowShape::Angled,
    ];
}

/// How an eyebrow is sewn: a satin thinner toward its outer end, or a
/// line along its middle three times over (since 0.3.17).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowStitch {
    #[default]
    Satin,
    Run,
}

impl BrowStitch {
    pub const ALL: [BrowStitch; 2] = [BrowStitch::Satin, BrowStitch::Run];
}

/// An eye's eyebrow (since 0.3.17): whether it's sewn, its shape, how
/// thick it is at its thickest (mm), how high over the eye (a share of
/// how high the eye is, from the top of its opening to the brow's
/// middle line), how it's sewn and its thread.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Eyebrow {
    pub on: bool,
    pub shape: BrowShape,
    pub thickness: f64,
    pub rise: f64,
    pub stitch: BrowStitch,
    pub thread: Strand,
}

impl Default for Eyebrow {
    fn default() -> Eyebrow {
        Eyebrow {
            on: false,
            shape: BrowShape::Arched,
            thickness: BROW_THICK.2,
            rise: BROW_RISE.2,
            stitch: BrowStitch::Satin,
            thread: Strand::of(Color::rgb(0x3B, 0x26, 0x18)),
        }
    }
}

/// How far an expression moves an eye's lids, at an intensity (since
/// 0.3.17): how far each of its lids is from the line between its
/// corners, as a share of how far it is as it is, `u` of the way from its
/// inner corner to its outer. (`k`, the intensity it's set to, for how
/// large the pupil, lights and lashes are and how the brow moves; `lid`,
/// as much of it as the lids are moved, no more than `k`: see
/// [`Eye::warp`].)
#[derive(Clone, Copy, Debug)]
struct Warp {
    expression: Expression,
    k: f64,
    lid: f64,
}

impl Warp {
    fn upper(&self, u: f64) -> f64 {
        let (k, u) = (self.lid, u.clamp(0.0, 1.0));
        match self.expression {
            Expression::Neutral => 1.0,
            Expression::Happy => 1.0 - 0.05 * k,
            Expression::Sad => 1.0 - 0.25 * k * u * u,
            Expression::Angry => 1.0 - 0.45 * k * (1.0 - u).powi(3),
            Expression::Surprised => 1.0 + 0.2 * k,
            Expression::Sleepy => 1.0 - 0.3 * k,
            Expression::Curious => 1.0 + 0.08 * k,
            Expression::Friendly => 1.0,
        }
    }

    fn lower(&self, u: f64) -> f64 {
        let (k, u) = (self.lid, u.clamp(0.0, 1.0));
        let middle = (std::f64::consts::PI * u).sin();
        match self.expression {
            Expression::Neutral | Expression::Sad | Expression::Sleepy => 1.0,
            Expression::Happy => 1.0 - 0.18 * k * middle,
            Expression::Angry => 1.0 - 0.1 * k,
            Expression::Surprised => 1.0 + 0.03 * k,
            Expression::Curious => 1.0 - 0.06 * k,
            Expression::Friendly => 1.0 - 0.14 * k * middle,
        }
    }

    /// How much larger the pupil, the lights and the lashes are.
    fn sizes(&self) -> (f64, f64, f64) {
        let k = self.k;
        match self.expression {
            Expression::Neutral => (1.0, 1.0, 1.0),
            Expression::Happy => (1.0 + 0.1 * k, 1.0 + 0.2 * k, 1.0),
            Expression::Sad => (1.0, 1.0 + 0.15 * k, 1.0),
            Expression::Angry => (1.0 - 0.25 * k, 1.0 - 0.3 * k, 1.0),
            Expression::Surprised => (1.0 - 0.35 * k, 1.0, 1.0 + 0.1 * k),
            Expression::Sleepy => (1.0, 1.0 - 0.2 * k, 1.0 - 0.25 * k),
            Expression::Curious => (1.0 + 0.15 * k, 1.0, 1.0),
            Expression::Friendly => (1.0 + 0.05 * k, 1.0 + 0.1 * k, 1.0),
        }
    }

    /// How far an eyebrow is moved up (as a share of half the eye's
    /// height) `s` of the way along it from its inner end, and how much
    /// more it's arched.
    fn brow(&self, s: f64) -> (f64, f64) {
        let k = self.k;
        match self.expression {
            Expression::Neutral => (0.0, 1.0),
            Expression::Happy => (0.15 * k, 1.0 + 0.1 * k),
            Expression::Sad => (0.45 * k * (1.0 - s) - 0.1 * k * s, 1.0),
            Expression::Angry => (-0.45 * k * (1.0 - s) + 0.1 * k * s, 1.0),
            Expression::Surprised => (0.4 * k, 1.0 + 0.6 * k),
            Expression::Sleepy => (-0.2 * k, 1.0 - 0.5 * k),
            Expression::Curious => (0.35 * k * s, 1.0 + 0.2 * k),
            Expression::Friendly => (0.1 * k, 1.0 + 0.2 * k),
        }
    }

    /// A point of an eye's rim that's alike above and below, about its
    /// middle, its corners level with that: moved as its lid is.
    fn rim(&self, p: Point, a: f64) -> Point {
        let u = (p.x / a + 1.0) / 2.0;
        let share = if p.y < 0.0 { self.upper(u) } else { self.lower(u) };
        pt(p.x, p.y * share)
    }
}

/// The parts an eye is sewn as, each an object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EyePart {
    Sclera,
    Iris,
    Pupil,
    Lashes,
    /// The line round an open eye.
    Outline,
    /// The line of a closed one.
    Lid,
    Highlight,
    Highlight2,
    /// Lashes under an open eye (since 0.3.16).
    LowerLashes,
    /// The thin line under a person's or an anime eye (since 0.3.16).
    LowerLid,
    /// The line round the iris's rim (since 0.3.16).
    Limbus,
    /// The iris's fibers, from the pupil out (since 0.3.16).
    Fibers,
    /// The crease over a person's upper lid (since 0.3.16).
    Crease,
    /// A line round the pupil, in the iris's second thread (since 0.3.17).
    InnerRing,
    /// Over the eye (since 0.3.17).
    Eyebrow,
    /// The shadow under the upper lid (since 0.3.17).
    LidShading,
}

/// What a shaded iris's bands go by, from its rim in: the first as an
/// iris in one thread does, the rest numbered.
const BAND_KEYS: [&str; 4] = ["iris", "iris-2", "iris-3", "iris-4"];

impl EyePart {
    pub const ALL: [EyePart; 16] = [
        EyePart::Sclera,
        EyePart::Iris,
        EyePart::Pupil,
        EyePart::Lashes,
        EyePart::Outline,
        EyePart::Lid,
        EyePart::Highlight,
        EyePart::Highlight2,
        EyePart::LowerLashes,
        EyePart::LowerLid,
        EyePart::Limbus,
        EyePart::Fibers,
        EyePart::Crease,
        EyePart::InnerRing,
        EyePart::Eyebrow,
        EyePart::LidShading,
    ];

    /// What it goes by where the eye is kept.
    pub fn key(self) -> &'static str {
        match self {
            EyePart::Sclera => "sclera",
            EyePart::Iris => "iris",
            EyePart::Pupil => "pupil",
            EyePart::Lashes => "lashes",
            EyePart::Outline => "outline",
            EyePart::Lid => "lid",
            EyePart::Highlight => "highlight",
            EyePart::Highlight2 => "highlight_2",
            EyePart::LowerLashes => "lower_lashes",
            EyePart::LowerLid => "lower_lid",
            EyePart::Limbus => "limbus",
            EyePart::Fibers => "fibers",
            EyePart::Crease => "crease",
            EyePart::InnerRing => "inner_ring",
            EyePart::Eyebrow => "eyebrow",
            EyePart::LidShading => "lid_shading",
        }
    }

    pub fn of(key: &str) -> Option<EyePart> {
        EyePart::ALL.into_iter().find(|part| part.key() == key)
    }

    /// The part a key is of, and which of its kind it is from 1, where
    /// it's numbered ("iris-2": the iris's second band).
    pub fn numbered(key: &str) -> Option<(EyePart, Option<u32>)> {
        if let Some(part) = EyePart::of(key) {
            return Some((part, None));
        }
        let (base, number) = key.rsplit_once('-')?;
        let number: u32 = number.parse().ok().filter(|number| *number >= 2)?;
        Some((EyePart::of(base)?, Some(number)))
    }

    /// What the `nth` of the part made (from 0) goes by: the bands of a
    /// shaded iris after its first numbered.
    fn nth_key(self, nth: usize) -> &'static str {
        match self {
            EyePart::Iris => BAND_KEYS[nth.min(BAND_KEYS.len() - 1)],
            _ => self.key(),
        }
    }

    /// What it's called where it's said in no other language.
    pub fn name(self) -> &'static str {
        match self {
            EyePart::Sclera => "Sclera",
            EyePart::Iris => "Iris",
            EyePart::Pupil => "Pupil",
            EyePart::Lashes => "Lashes",
            EyePart::Outline => "Outline",
            EyePart::Lid => "Lid",
            EyePart::Highlight => "Highlight",
            EyePart::Highlight2 => "Highlight 2",
            EyePart::LowerLashes => "Lower Lashes",
            EyePart::LowerLid => "Lower Lid",
            EyePart::Limbus => "Iris Rim",
            EyePart::Fibers => "Iris Fibers",
            EyePart::Crease => "Lid Crease",
            EyePart::InnerRing => "Inner Ring",
            EyePart::Eyebrow => "Eyebrow",
            EyePart::LidShading => "Lid Shading",
        }
    }
}

/// What a part of an eye is called by its key, where it's said in no
/// other language: a numbered one with its number ("iris-2", "Iris 2").
pub fn part_name(key: &str) -> String {
    match EyePart::numbered(key) {
        Some((part, Some(number))) => format!("{} {number}", part.name()),
        Some((part, None)) => part.name().to_string(),
        None => key.to_string(),
    }
}

/// The thread a part is sewn in: its color, and which spool that is,
/// where it was picked from a maker's chart.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Strand {
    pub color: Color,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spool: Option<Spool>,
}

impl Strand {
    pub const fn of(color: Color) -> Strand {
        Strand { color, spool: None }
    }
}

/// An eye, as it's set. Lengths are millimetres; shares are 0 to 1.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Eye {
    pub style: EyeStyle,
    /// Its middle, on the cloth.
    pub at: Point,
    /// How far it is from corner to corner, and from lid to lid (a
    /// closed one: how far its lid dips).
    pub width: f64,
    pub height: f64,
    /// How far it's turned, degrees, the way a clock's hands go.
    pub turn: f64,
    /// Turned over left to right, and top to bottom.
    pub flip: bool,
    pub flop: bool,
    /// How round the opening is: 1 an ellipse, 0 an almond with a
    /// point at each corner. Of a closed eye, how round its lid dips.
    pub roundness: f64,
    /// The white: whether it has one, and its thread.
    pub sclera: bool,
    pub sclera_thread: Strand,
    pub iris: bool,
    pub iris_thread: Strand,
    /// How large the iris is, as a share of the opening: across the
    /// smaller way where it's round, both ways where it's oval.
    pub iris_size: f64,
    pub iris_round: bool,
    /// How the iris is shaded, and the thread it's shaded to from its
    /// own (since 0.3.16; an eye kept before is solid).
    pub iris_shading: IrisShading,
    pub iris_thread_2: Strand,
    /// A line round the iris's rim, in the pupil's thread, and the
    /// iris's fibers: each sewn where the eye's large enough for it
    /// (since 0.3.16).
    pub limbus: bool,
    pub fibers: bool,
    /// Where it looks: -1 to 1 across (to its outer corner) and down.
    pub look: Point,
    pub pupil: bool,
    pub pupil_thread: Strand,
    /// How large the pupil is, as a share of the iris (of the opening,
    /// with no iris); a slit's, how wide it is.
    pub pupil_size: f64,
    pub pupil_round: bool,
    /// The pupil an upright slit, a cat's or a snake's (since 0.3.16).
    pub pupil_slit: bool,
    /// How many highlights: none, one or two.
    pub highlights: u32,
    pub highlight_thread: Strand,
    /// Where the light comes from, on the page: degrees from the right,
    /// the way a clock's hands don't go (135: from the upper left).
    pub light: f64,
    /// How large the first highlight is, and the second, as shares of
    /// what they're on.
    pub highlight_size: f64,
    pub highlight_2_size: f64,
    /// The line round it: whether it has one, its thread (the lashes'
    /// too, and a closed lid's) and how wide it is.
    pub outline: bool,
    pub outline_thread: Strand,
    pub outline_width: f64,
    /// How many lashes, and how long they are.
    pub lashes: u32,
    pub lash_length: f64,
    /// Lashes under it, of the styles that have them: whether, how many
    /// and how long (since 0.3.16).
    pub lower_lashes: bool,
    pub lower_lash_count: u32,
    pub lower_lash_length: f64,
    /// The crease over its upper lid, of a style that has one, in the
    /// line's thread where the line is sewn (since 0.3.16; an eye kept
    /// before has none).
    pub crease: bool,
    // Since 0.3.17: each written only where it's set otherwise than as
    // an eye kept before has it, so an eye with none of it set is kept
    // as 0.3.16 kept it.
    /// The pupil's shape, where it's one of those since 0.3.17 (a level
    /// slit, a rounded bar): whatever `pupil_round` and `pupil_slit`
    /// say. None, as those say (see [`Eye::pupil_shape`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pupil_shape: Option<PupilShape>,
    // The iris's pattern and its rings (since 0.3.17, item 82).
    /// The iris's pattern, where it's one of those since 0.3.17: whatever
    /// `fibers` says. None, as that says (see [`Eye::iris_pattern_sewn`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iris_pattern: Option<IrisPattern>,
    /// How much texture, how unlike its fibres, how far apart (mm) and how
    /// long (a share of the ring), and how far a spiral turns (degrees):
    /// each None as the pattern has it (see [`Eye::texture`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub texture_amount: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub texture_variation: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fibre_spacing: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fibre_length: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spiral_turn: Option<f64>,
    /// A line round the pupil in the iris's second thread.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub inner_ring: bool,
    /// How wide the line round the iris's rim is, mm. None, as 0.3.16 had
    /// it, by the eye's size (see [`Eye::limbus_width_sewn`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limbus_width: Option<f64>,
    // Its expression and eyebrow (since 0.3.17, items 80 and 81).
    /// What its face says, and how strongly, 0 to 1. None: Neutral, and
    /// half way.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expression: Option<Expression>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expression_intensity: Option<f64>,
    /// Its eyebrow, as it's set. None: none, and one as it comes where
    /// it's switched on (see [`Eye::eyebrow_sewn`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eyebrow: Option<Eyebrow>,
    // The shading under its upper lid (since 0.3.17, item 83).
    /// Strokes down from the upper lid into the opening, long and short
    /// by turns, sewn with the line round the eye; and their thread. None:
    /// the line's, which is no change of thread more.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lid_shading: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lid_shade_thread: Option<Strand>,
}

impl Default for Eye {
    fn default() -> Self {
        Eye::of(EyeStyle::Cute)
    }
}

/// What an eye is sewn as, and what of it was left out for its size.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EyeMade {
    /// Its parts, in the order they're sewn: a shaded iris is several,
    /// its bands from its rim in.
    pub parts: Vec<(EyePart, Object)>,
    /// What's asked for and isn't sewn at this size.
    pub left_out: Vec<EyePart>,
    /// Its iris is asked to be shaded and is sewn in one thread: it's
    /// too small for two bands.
    pub solid: bool,
}

impl EyeMade {
    /// The part, the first of it where there are several.
    pub fn part(&self, part: EyePart) -> Option<&Object> {
        (self.parts.iter()).find_map(|(made, object)| (*made == part).then_some(object))
    }

    /// Every object of the part, in the order they're sewn.
    pub fn parts_of(&self, part: EyePart) -> Vec<&Object> {
        (self.parts.iter())
            .filter_map(|(made, object)| (*made == part).then_some(object))
            .collect()
    }

    /// What each part goes by, in the order they're sewn: the bands of a
    /// shaded iris after its first numbered ("iris-2").
    pub fn keys(&self) -> Vec<&'static str> {
        let mut seen: Vec<EyePart> = Vec::new();
        (self.parts.iter())
            .map(|(part, _)| {
                let nth = seen.iter().filter(|before| *before == part).count();
                seen.push(*part);
                part.nth_key(nth)
            })
            .collect()
    }
}

impl Eye {
    /// The size a new eye has where none is said, mm.
    pub const USUAL: (f64, f64) = (12.0, 10.0);
    /// The most highlights and lashes an eye has.
    pub const MOST_HIGHLIGHTS: u32 = 2;
    pub const MOST_LASHES: u32 = 30;

    /// An eye of a style as it comes: at the middle of the cloth, the
    /// style's usual size.
    pub fn of(style: EyeStyle) -> Eye {
        let (width, height) = style.usual();
        let eye = Eye {
            style,
            at: Point::ZERO,
            width,
            height,
            turn: 0.0,
            flip: false,
            flop: false,
            roundness: 1.0,
            sclera: false,
            sclera_thread: Strand::of(Color::rgb(0xF4, 0xF1, 0xE8)),
            iris: false,
            iris_thread: Strand::of(Color::rgb(0x8A, 0x5A, 0x2B)),
            iris_size: 0.8,
            iris_round: true,
            iris_shading: IrisShading::Solid,
            iris_thread_2: Strand::of(Color::rgb(0x4E, 0x32, 0x19)),
            limbus: false,
            fibers: false,
            look: Point::ZERO,
            pupil: true,
            pupil_thread: Strand::of(Color::rgb(0x1F, 0x1F, 0x1F)),
            pupil_size: 0.6,
            pupil_round: true,
            pupil_slit: false,
            highlights: 2,
            highlight_thread: Strand::of(Color::rgb(0xFF, 0xFF, 0xFF)),
            light: 135.0,
            highlight_size: 0.3,
            highlight_2_size: 0.15,
            outline: false,
            outline_thread: Strand::of(Color::rgb(0x3B, 0x26, 0x18)),
            outline_width: 0.6,
            lashes: 0,
            lash_length: 2.0,
            lower_lashes: false,
            lower_lash_count: LOWER_LASHES.0,
            lower_lash_length: LOWER_LASHES.1,
            crease: false,
            pupil_shape: None,
            iris_pattern: None,
            texture_amount: None,
            texture_variation: None,
            fibre_spacing: None,
            fibre_length: None,
            spiral_turn: None,
            inner_ring: false,
            limbus_width: None,
            expression: None,
            expression_intensity: None,
            eyebrow: None,
            lid_shading: false,
            lid_shade_thread: None,
        };
        let mut eye = eye.styled(style);
        // The styles since 0.3.16 come in threads of their own: a
        // person's brown eye, an anime one's blue, a cat's green to amber.
        let threads = match style {
            EyeStyle::Realistic => Some((0x8A5A2B, 0x4A2C14, 0x161210, 0x2B1D16)),
            EyeStyle::Anime => Some((0x5DA9E9, 0x1E4D9B, 0x14203A, 0x1E1A24)),
            EyeStyle::Cat => Some((0xA9C23F, 0xE0A12C, 0x111111, 0x1C1C1C)),
            _ => None,
        };
        if let Some((iris, to, pupil, outline)) = threads {
            (eye.iris_thread, eye.iris_thread_2) = (thread(iris), thread(to));
            (eye.pupil_thread, eye.outline_thread) = (thread(pupil), thread(outline));
        }
        eye
    }

    /// The eye in another style: where it is and as large, in its own
    /// threads, with everything else as the style comes. (Of a style
    /// whose eye comes otherwise shaped, it's as wide, and as high as an
    /// eye of the style is for that width: a lid isn't as deep as an
    /// open eye is high, and a person's eye is lower than a cartoon's.)
    pub fn styled(&self, style: EyeStyle) -> Eye {
        let mut eye = Eye { style, ..self.clone() };
        let shape = |style: EyeStyle| {
            let (wide, high) = style.usual();
            high / wide
        };
        if shape(style) != shape(self.style) {
            let (wide, high) = style.usual();
            eye.height = (self.width * high / wide).clamp(EYE_LEAST, EYE_MOST);
        }
        (eye.look, eye.light) = (Point::ZERO, 135.0);
        (eye.highlights, eye.highlight_size, eye.highlight_2_size) = (2, 0.3, 0.15);
        (eye.lashes, eye.lash_length) = (0, 2.0);
        (eye.iris_shading, eye.limbus, eye.fibers, eye.pupil_slit) = (IrisShading::Solid, false, false, false);
        eye.pupil_shape = None;
        (eye.iris_pattern, eye.inner_ring, eye.limbus_width) = (None, false, None);
        (eye.texture_amount, eye.texture_variation, eye.spiral_turn) = (None, None, None);
        (eye.fibre_spacing, eye.fibre_length) = (None, None);
        (eye.expression, eye.expression_intensity, eye.eyebrow) = (None, None, None);
        (eye.lid_shading, eye.lid_shade_thread) = (false, None);
        // (Lashes under it as they come, where they're asked for: long
        // enough to reach well past the line round the eye, and enough of
        // them to read as lashes once sewn. Since 0.3.16; a cartoon eye's
        // these, a person's and an anime one's below.)
        (eye.lower_lashes, eye.lower_lash_count, eye.lower_lash_length) = (false, LOWER_LASHES.0, LOWER_LASHES.1);
        eye.crease = false;
        match style {
            EyeStyle::Cute => {
                eye.roundness = 1.0;
                (eye.sclera, eye.iris, eye.pupil) = (false, false, true);
                (eye.iris_size, eye.iris_round) = (1.0, false);
                (eye.pupil_size, eye.pupil_round) = (1.0, false);
                (eye.outline, eye.outline_width) = (false, 0.6);
            }
            EyeStyle::Animal => {
                eye.roundness = 0.6;
                (eye.sclera, eye.iris, eye.pupil) = (false, true, true);
                (eye.iris_size, eye.iris_round) = (1.0, false);
                (eye.pupil_size, eye.pupil_round) = (0.55, true);
                (eye.outline, eye.outline_width) = (true, 1.2);
            }
            EyeStyle::Cartoon => {
                eye.roundness = 1.0;
                (eye.sclera, eye.iris, eye.pupil) = (true, true, true);
                (eye.iris_size, eye.iris_round) = (0.75, true);
                (eye.pupil_size, eye.pupil_round) = (0.55, true);
                (eye.outline, eye.outline_width) = (true, 1.0);
            }
            // A person's: its white, an iris the lids cut, shaded out to a
            // darker rim with a line round it, one light.
            EyeStyle::Realistic => {
                eye.roundness = 0.45;
                (eye.sclera, eye.iris, eye.pupil) = (true, true, true);
                (eye.iris_size, eye.iris_round) = (1.0, true);
                (eye.pupil_size, eye.pupil_round) = (0.4, true);
                (eye.outline, eye.outline_width) = (true, 1.5);
                (eye.highlights, eye.highlight_size) = (1, 0.22);
                (eye.iris_shading, eye.limbus) = (IrisShading::Outward, true);
                (eye.lower_lash_count, eye.lower_lash_length) = (6, 2.4);
                eye.crease = true;
                // (Since 0.3.17.)
                eye.lid_shading = true;
            }
            // An anime one's: a tall oval iris shaded to its rim, a tall
            // pupil, two large lights.
            EyeStyle::Anime => {
                eye.roundness = 0.75;
                (eye.sclera, eye.iris, eye.pupil) = (true, true, true);
                (eye.iris_size, eye.iris_round) = (0.8, false);
                (eye.pupil_size, eye.pupil_round) = (0.45, false);
                (eye.outline, eye.outline_width) = (true, 1.8);
                (eye.highlight_size, eye.highlight_2_size) = (0.32, 0.18);
                (eye.iris_shading, eye.limbus) = (IrisShading::Outward, true);
                (eye.lower_lash_count, eye.lower_lash_length) = (3, 2.2);
            }
            // A cat's: an iris from lid to lid, shaded, round a slit.
            EyeStyle::Cat => {
                eye.roundness = 0.45;
                (eye.sclera, eye.iris, eye.pupil) = (false, true, true);
                (eye.iris_size, eye.iris_round) = (1.0, false);
                (eye.pupil_size, eye.pupil_round, eye.pupil_slit) = (0.45, false, true);
                (eye.outline, eye.outline_width) = (true, 1.0);
                (eye.highlights, eye.highlight_size) = (1, 0.25);
                eye.iris_shading = IrisShading::Outward;
            }
            EyeStyle::Sleeping => {
                eye.roundness = 0.6;
                (eye.sclera, eye.iris, eye.pupil) = (false, false, false);
                eye.highlights = 0;
                // (A lid thinner to its ends is a satin from 1 mm on
                // the average: this, at its middle.)
                (eye.outline, eye.outline_width) = (true, 1.4);
                (eye.lashes, eye.lash_length) = (3, 2.0);
            }
        }
        eye
    }

    /// The eye a style comes as, in a box of the cloth: the size it's
    /// drawn out to.
    pub fn in_box(style: EyeStyle, at: Point, width: f64, height: f64) -> Eye {
        Eye {
            at,
            width,
            height,
            ..Eye::of(style)
        }
        .sound()
    }

    /// The eye with everything it's set as within what it can be.
    pub fn sound(&self) -> Eye {
        let within = |value: f64, least: f64, most: f64, usual: f64| {
            if value.is_finite() {
                value.clamp(least, most)
            } else {
                usual
            }
        };
        let mut eye = self.clone();
        if !eye.at.is_finite() {
            eye.at = Point::ZERO;
        }
        let (turns, irises, pupils, lights) = (EYE_TURNS, IRIS_SIZES, PUPIL_SIZES, LIGHTS);
        let (firsts, seconds, lines, lashes) = (HIGHLIGHT_SIZES, HIGHLIGHT_2_SIZES, OUTLINE_WIDTHS, LASH_LENGTHS);
        eye.width = within(eye.width, EYE_LEAST, EYE_MOST, Eye::USUAL.0);
        eye.height = within(eye.height, EYE_LEAST, EYE_MOST, Eye::USUAL.1);
        eye.turn = within(eye.turn, turns.0, turns.1, 0.0);
        eye.roundness = within(eye.roundness, 0.0, 1.0, 1.0);
        eye.iris_size = within(eye.iris_size, irises.0, irises.1, 0.8);
        eye.pupil_size = within(eye.pupil_size, pupils.0, pupils.1, 0.6);
        eye.look = pt(within(eye.look.x, -1.0, 1.0, 0.0), within(eye.look.y, -1.0, 1.0, 0.0));
        eye.highlights = eye.highlights.min(Eye::MOST_HIGHLIGHTS);
        eye.light = within(eye.light, lights.0, lights.1, 135.0);
        eye.highlight_size = within(eye.highlight_size, firsts.0, firsts.1, 0.3);
        eye.highlight_2_size = within(eye.highlight_2_size, seconds.0, seconds.1, 0.15);
        eye.outline_width = within(eye.outline_width, lines.0, lines.1, 0.6);
        eye.lashes = eye.lashes.min(Eye::MOST_LASHES);
        eye.lash_length = within(eye.lash_length, lashes.0, lashes.1, 2.0);
        eye.lower_lash_count = eye.lower_lash_count.min(Eye::MOST_LASHES);
        eye.lower_lash_length = within(eye.lower_lash_length, lashes.0, lashes.1, LOWER_LASHES.1);
        // (A shape kept as 0.3.16 keeps it, kept so: in its own fields.)
        if let Some(shape) = eye.pupil_shape.filter(|shape| shape.kept_before()) {
            eye = eye.with_pupil_shape(shape);
        }
        if let Some(pattern) = eye.iris_pattern.filter(|pattern| pattern.kept_before()) {
            eye = eye.with_iris_pattern(pattern);
        }
        // (What's set of an iris's texture, within what it can be; what
        // can't be read, as the pattern has it.)
        let set = |value: Option<f64>, least: f64, most: f64| {
            value
                .filter(|value| value.is_finite())
                .map(|value| value.clamp(least, most))
        };
        eye.texture_amount = set(eye.texture_amount, TEXTURE_AMOUNT.0, TEXTURE_AMOUNT.1);
        eye.texture_variation = set(eye.texture_variation, TEXTURE_VARIATION.0, TEXTURE_VARIATION.1);
        eye.fibre_spacing = set(eye.fibre_spacing, FIBRE_SPACING.0, FIBRE_SPACING.1);
        eye.fibre_length = set(eye.fibre_length, FIBRE_LENGTH.0, FIBRE_LENGTH.1);
        eye.spiral_turn = set(eye.spiral_turn, -SPIRAL_MOST, SPIRAL_MOST);
        eye.limbus_width = set(eye.limbus_width, LIMBUS_WIDTH.0, LIMBUS_WIDTH.1);
        let intensities = EXPRESSION_INTENSITY;
        eye.expression_intensity = set(eye.expression_intensity, intensities.0, intensities.1);
        if let Some(brow) = &mut eye.eyebrow {
            brow.thickness = within(brow.thickness, BROW_THICK.0, BROW_THICK.1, BROW_THICK.2);
            brow.rise = within(brow.rise, BROW_RISE.0, BROW_RISE.1, BROW_RISE.2);
        }
        eye
    }

    /// What its face says, and how strongly.
    pub fn expression_sewn(&self) -> (Expression, f64) {
        (
            self.expression.unwrap_or_default(),
            self.expression_intensity.unwrap_or(EXPRESSION_USUAL),
        )
    }

    /// How its expression asks for its lids to be moved: none, where it's
    /// Neutral or not at all, or the eye is closed, or too small for more
    /// than its main parts (under [`EyeDetail::Standard`]'s size, where
    /// its parts are too few and too near one another to be moved
    /// cleanly).
    fn asked_warp(&self) -> Option<Warp> {
        let (expression, k) = self.expression_sewn();
        let shows = EyeDetail::of(self.width.min(self.height)) >= EyeDetail::Standard;
        (expression != Expression::Neutral && k > 0.0 && self.style.open() && shows).then_some(Warp {
            expression,
            k,
            lid: k,
        })
    }

    /// How its expression moves its lids: as far as it asks, or as far as
    /// keeps them [`LID_PUPIL_CLEAR`] from a round, oval or bar pupil, or
    /// [`LID_PUPIL_SHARE`] of the ring round it, the farther, and never
    /// nearer than they are with no expression (a lid brought in over a
    /// pupil cuts it, and the iris's stitches crowd into the corner it's
    /// cut to). On a grain of 1/1024 of the intensity, for the same lids
    /// on every system. A slit isn't kept clear of: a lid cuts across its
    /// satin, as across a column.
    fn warp(&self) -> Option<Warp> {
        let asked = self.asked_warp()?;
        let shape = self.pupil_shape_sewn();
        if !self.pupil || shape.slit() {
            return Some(asked);
        }
        let (a, b) = (self.width / 2.0, self.height / 2.0);
        let drawn = self.drawn(a, b);
        let (at, radii) = (drawn.pupil_at, drawn.pupil_radii);
        let ring = if self.iris {
            (drawn.iris_radii.1 - radii.1).max(0.0)
        } else {
            0.0
        };
        let wanted = LID_PUPIL_CLEAR.max(LID_PUPIL_SHARE * ring) + self.lid_line_under();
        let bar = shape == PupilShape::RoundedRectangle;
        let clear = |lid: f64| clear_of_pupil(&self.rim_by(a, b, Some(Warp { lid, ..asked })), at, radii, bar);
        let least = wanted.min(clear(0.0));
        if clear(asked.k) >= least {
            return Some(asked);
        }
        let (mut near, mut far) = (0.0, asked.k);
        for _ in 0..LID_PUPIL_STEPS {
            let halfway = (near + far) / 2.0;
            if clear(halfway) >= least {
                near = halfway;
            } else {
                far = halfway;
            }
        }
        Some(Warp {
            lid: (near * 1024.0).floor() / 1024.0,
            ..asked
        })
    }

    /// The thread its lid's shading is sewn in: its own, or the line's.
    pub fn lid_shade_thread_sewn(&self) -> &Strand {
        self.lid_shade_thread.as_ref().unwrap_or(&self.outline_thread)
    }

    /// Its eyebrow as it's set, or as one comes: in its line's thread.
    pub fn eyebrow_sewn(&self) -> Eyebrow {
        self.eyebrow.clone().unwrap_or_else(|| Eyebrow {
            thread: self.outline_thread.clone(),
            ..Eyebrow::default()
        })
    }

    /// The eye with its pupil, lights and lashes as large as its
    /// expression makes them: what it's made as.
    fn expressed(&self) -> Eye {
        let Some(warp) = self.asked_warp() else {
            return self.clone();
        };
        let (pupil, light, lash) = warp.sizes();
        let mut eye = self.clone();
        eye.pupil_size = (eye.pupil_size * pupil).clamp(0.05, 1.0);
        // (A round, oval or bar pupil made smaller is no smaller than
        // PUPIL_LEAST across, or than it is with no expression where that's
        // less: smaller, the iris's stitches crowd round it, or it's too
        // small a fill to sew.)
        if eye.pupil_size < self.pupil_size && !self.pupil_shape_sewn().slit() {
            let (a, b) = (self.width / 2.0, self.height / 2.0);
            let across = |eye: &Eye| {
                let radii = eye.drawn(a, b).pupil_radii;
                2.0 * radii.0.min(radii.1)
            };
            let (now, least) = (across(&eye), across(self).min(PUPIL_LEAST));
            if now < least {
                eye.pupil_size = (eye.pupil_size * least / now.max(1e-9)).min(self.pupil_size);
            }
        }
        eye.highlight_size = (eye.highlight_size * light).clamp(0.0, 0.6);
        eye.highlight_2_size = (eye.highlight_2_size * light).clamp(0.0, 0.3);
        eye.lash_length = (eye.lash_length * lash).clamp(0.5, 15.0);
        eye.lower_lash_length = (eye.lower_lash_length * lash).clamp(0.5, 15.0);
        eye
    }

    /// The lids of a style whose lids aren't alike, as its expression
    /// moves them.
    fn lids(&self, a: f64, b: f64) -> Option<Lids> {
        let mut lids = Lids::of(self.style, a, b, self.roundness)?;
        lids.warp = self.warp();
        Some(lids)
    }

    /// The iris's pattern: one since 0.3.17 where it's set as one, else
    /// 0.3.16's fibers or none, as `fibers` says.
    pub fn iris_pattern_sewn(&self) -> IrisPattern {
        match self.iris_pattern.filter(|pattern| !pattern.kept_before()) {
            Some(pattern) => pattern,
            None if self.fibers => IrisPattern::Radial,
            None => IrisPattern::Solid,
        }
    }

    /// The eye with its iris in another pattern: none or 0.3.16's fibers
    /// kept as 0.3.16 keeps them, the others in [`Eye::iris_pattern`].
    pub fn with_iris_pattern(&self, pattern: IrisPattern) -> Eye {
        let mut eye = self.clone();
        eye.iris_pattern = (!pattern.kept_before()).then_some(pattern);
        eye.fibers = pattern == IrisPattern::Radial;
        eye
    }

    /// The iris's texture as it's sewn: what's set of it, and where
    /// nothing is, its pattern's own.
    pub fn texture(&self) -> IrisTexture {
        let pattern = self.iris_pattern_sewn();
        let (spacing, length) = match pattern {
            IrisPattern::Solid | IrisPattern::Radial => (FIBER_APART, FIBER_REACH_MEAN),
            IrisPattern::TwoTone => (FIBER_APART * COLLAR_APART, COLLAR_REACH),
            IrisPattern::NaturalFibres | IrisPattern::Spiral => (FLOW_APART, FLOW_LONG),
            IrisPattern::IrregularFibres => (FLOW_APART, FLOW_SHORT),
        };
        let variation = match pattern {
            IrisPattern::IrregularFibres => IRREGULAR_VARIATION,
            _ => FIBER_VARIATION,
        };
        IrisTexture {
            amount: self.texture_amount.unwrap_or(1.0),
            variation: self.texture_variation.unwrap_or(variation),
            spacing: self.fibre_spacing.unwrap_or(spacing),
            length: self.fibre_length.unwrap_or(length),
            turn: self.spiral_turn.unwrap_or(SPIRAL_TURN),
        }
    }

    /// Whether anything of its iris's texture is set: where nothing is,
    /// 0.3.16's fibers are as they were.
    fn texture_set(&self) -> bool {
        [
            self.texture_amount,
            self.texture_variation,
            self.fibre_spacing,
            self.fibre_length,
        ]
        .iter()
        .any(Option::is_some)
    }

    /// How wide the line round its iris's rim is, mm: as it's set, or as
    /// 0.3.16 had it, by how large the eye is.
    pub fn limbus_width_sewn(&self) -> f64 {
        let eye = self.sound();
        let across = eye.width.min(eye.height);
        (eye.limbus_width).unwrap_or_else(|| (LIMBUS.0 * across).clamp(LIMBUS.1, LIMBUS.2))
    }

    /// The pupil's shape: one since 0.3.17 where it's set as one, else
    /// round, oval or a slit as `pupil_round` and `pupil_slit` say.
    pub fn pupil_shape_sewn(&self) -> PupilShape {
        match self.pupil_shape.filter(|shape| !shape.kept_before()) {
            Some(shape) => shape,
            None if self.pupil_slit => PupilShape::Slit,
            None if self.pupil_round => PupilShape::Round,
            None => PupilShape::Oval,
        }
    }

    /// The eye with its pupil in another shape: round, oval or upright
    /// slit kept as 0.3.16 keeps them (a slit keeps whether it was round
    /// for when it's another shape again), the others in
    /// [`Eye::pupil_shape`].
    pub fn with_pupil_shape(&self, shape: PupilShape) -> Eye {
        let mut eye = self.clone();
        eye.pupil_shape = (!shape.kept_before()).then_some(shape);
        eye.pupil_slit = shape == PupilShape::Slit;
        match shape {
            PupilShape::Round => eye.pupil_round = true,
            PupilShape::Oval => eye.pupil_round = false,
            _ => {}
        }
        eye
    }

    /// An eye set as `other` is, where this one is and as large: in its
    /// style and with all else it has, as a preset is put on an eye (see
    /// [`EyePreset::on`]). For a preset of one's own (since 0.3.17), an
    /// eye as it was set, kept under a name.
    pub fn set_as(&self, other: &Eye) -> Eye {
        let placed = self.styled(other.style);
        Eye {
            at: placed.at,
            width: placed.width,
            height: placed.height,
            turn: placed.turn,
            flip: placed.flip,
            flop: placed.flop,
            ..other.clone()
        }
        .sound()
    }

    /// How far its iris's middle (with no iris, its pupil's) goes from
    /// its own middle each way, in its own frame, looking as far as it
    /// does (a `look` of 1). Nothing, of a closed eye.
    pub(super) fn look_room(&self) -> (f64, f64) {
        let eye = self.sound();
        if !eye.style.open() {
            return (0.0, 0.0);
        }
        eye.drawn(eye.width / 2.0, eye.height / 2.0).room(eye.iris)
    }

    /// How much detail it's made with, by how large it is.
    pub fn detail(&self) -> EyeDetail {
        let eye = self.sound();
        EyeDetail::of(eye.width.min(eye.height))
    }

    /// Where it looks from, on the cloth: its iris's middle, or with no
    /// iris its pupil's. None, of a closed eye.
    pub fn gaze(&self) -> Option<Point> {
        let eye = self.sound();
        if !eye.style.open() {
            return None;
        }
        let drawn = eye.drawn(eye.width / 2.0, eye.height / 2.0);
        Some(eye.frame().apply(drawn.looks_from(eye.iris)))
    }

    /// The eye looking toward a place on the cloth: its iris (or with
    /// none its pupil) there, where it can reach it; on the way there as
    /// far as the opening lets it, where it can't. Nothing else of it
    /// changes. (Kept as where it looks, so it's there still however the
    /// eye's moved, turned or resized.)
    pub fn looking_at(&self, at: Point) -> Eye {
        let eye = self.sound();
        let Some(back) = eye.frame().inverse().filter(|_| eye.style.open()) else {
            return self.clone();
        };
        let drawn = eye.drawn(eye.width / 2.0, eye.height / 2.0);
        let room = drawn.room(eye.iris);
        let to = back.apply(at);
        let raw = pt(to.x / room.0, to.y / room.1);
        if !raw.is_finite() {
            return self.clone();
        }
        let far = raw.length();
        let look = if far > 1.0 { raw * (1.0 / far) } else { raw };
        Eye { look, ..self.clone() }
    }

    /// The line round where it can look from, on the cloth: as far as
    /// its iris's middle (with no iris, its pupil's) goes from its own
    /// middle, each way, as [`Eye::looking_at`] takes it. None, of a
    /// closed eye.
    pub fn gaze_reach(&self) -> Vec<Point> {
        let eye = self.sound();
        if !eye.style.open() {
            return Vec::new();
        }
        let room = eye.drawn(eye.width / 2.0, eye.height / 2.0).room(eye.iris);
        let frame = eye.frame();
        (0..RIM)
            .map(|i| {
                let t = std::f64::consts::TAU * i as f64 / RIM as f64;
                frame.apply(pt(room.0 * t.cos(), room.1 * t.sin()))
            })
            .collect()
    }

    /// Where its iris and pupil are drawn, in its own frame, and how
    /// large, before anything's cut from them.
    fn drawn(&self, a: f64, b: f64) -> Drawn {
        let sized = |share: f64, round: bool, within: (f64, f64)| {
            if round {
                let r = share * within.0.min(within.1);
                (r, r)
            } else {
                (share * within.0, share * within.1)
            }
        };
        // (A person's iris is larger than the opening, cut by its lids;
        // an anime one's narrower and taller.)
        let room = match self.style {
            EyeStyle::Realistic => (PERSON_IRIS * a, PERSON_IRIS * b),
            EyeStyle::Anime => (0.9 * a, 1.08 * b),
            _ => (a, b),
        };
        let iris_radii = sized(self.iris_size, self.iris_round, room);
        // A slit: as tall as nearly all of what it's in, and as wide as
        // its share of half of that. (Too narrow for a satin, it's sewn
        // as a line down its middle: since 0.3.16, see `slit_line`.)
        // (Since 0.3.17 a level slit, as long across as an upright one
        // is tall, and a bar with its corners rounded, as wide as its
        // share of what it's in and, an anime iris taller than wide too,
        // never more than BAR_TALL as tall.)
        let shape = self.pupil_shape_sewn();
        let pupil = |within: (f64, f64)| match shape {
            PupilShape::Slit => (0.4 * self.pupil_size * within.0, SLIT_TALL * within.1),
            PupilShape::HorizontalSlit => (SLIT_TALL * within.0, 0.4 * self.pupil_size * within.1),
            PupilShape::RoundedRectangle => (
                self.pupil_size * within.0,
                BAR_TALL * self.pupil_size * within.0.min(within.1),
            ),
            PupilShape::Round | PupilShape::Oval => sized(self.pupil_size, self.pupil_round, within),
        };
        let looking = |r: (f64, f64)| {
            pt(
                self.look.x * (a - r.0).max(0.25 * a),
                self.look.y * (b - r.1).max(0.25 * b),
            )
        };
        let iris_at = looking(iris_radii);
        let (pupil_at, pupil_radii) = if self.iris {
            (iris_at, pupil(iris_radii))
        } else {
            let radii = pupil((a, b));
            (looking(radii), radii)
        };
        Drawn {
            a,
            b,
            iris_at,
            iris_radii,
            pupil_at,
            pupil_radii,
        }
    }

    /// What takes the eye's own frame (its middle at the origin, level,
    /// unflipped) to where it is on the cloth.
    pub fn frame(&self) -> Transform {
        let over = |flipped: bool| if flipped { -1.0 } else { 1.0 };
        Transform::scale(over(self.flip), over(self.flop))
            .then(Transform::rotate(self.turn.to_radians()))
            .then(Transform::translate(self.at))
    }

    /// The eye moved, turned, flipped or resized by `by`: the same eye
    /// there, as large as that makes it across and from lid to lid.
    /// (Leaned over, it's upright still: an eye has no lean.)
    pub fn transformed(&self, by: Transform) -> Eye {
        let Some(there) = Turned::by(self.frame().then(by), self.turn, self.flip) else {
            return self.clone();
        };
        let mut eye = self.clone();
        eye.at = there.at;
        eye.width = self.width * there.wider;
        eye.height = self.height * there.taller;
        (eye.turn, eye.flip, eye.flop) = (there.turn, there.flip, there.flop);
        eye.sound()
    }

    /// The opening between its lids, where it is on the cloth: the
    /// line of a closed one's lid.
    pub fn opening(&self) -> Path {
        let eye = self.sound().expressed();
        let (a, b) = (eye.width / 2.0, eye.height / 2.0);
        let path = if eye.style.open() {
            eye.edge(&eye.rim(a, b))
        } else {
            Path::polyline(&dip(a, b, eye.roundness), false)
        };
        path.transformed(eye.frame())
    }

    /// The objects the eye is sewn as, where it is on the cloth, in
    /// the order they're sewn, and what was left out for its size.
    pub fn made(&self) -> EyeMade {
        let eye = self.sound().expressed();
        let mut made = EyeMade::default();
        if eye.style.open() {
            eye.open(&mut made);
        } else {
            eye.closed(&mut made);
        }
        let frame = eye.frame();
        for (_, object) in &mut made.parts {
            object.transform(frame);
            // (How far the eye is turned is how far each of them is;
            // and none has been moved since it was made.)
            object.angle = eye.turn;
            object.placed = Placed::default();
        }
        made
    }

    /// Where the light comes from, in the eye's own frame.
    fn lit_from(&self) -> Point {
        let page = Point::from_angle(-self.light.to_radians());
        let level = page.rotated(-self.turn.to_radians());
        let over = |flipped: bool| if flipped { -1.0 } else { 1.0 };
        pt(level.x * over(self.flip), level.y * over(self.flop))
    }

    /// The edge of its opening, about its middle in its own frame: from
    /// its inner corner over the top to its outer corner, and back under.
    fn rim(&self, a: f64, b: f64) -> Vec<Point> {
        self.rim_by(a, b, self.warp())
    }

    /// How far under its rim a person's, an anime or a cat's upper lid's
    /// line reaches at most, where it's sewn: what's inside the eye stops
    /// there.
    fn lid_line_under(&self) -> f64 {
        let lidded = Lids::of(self.style, 1.0, 1.0, self.roundness).is_some();
        if lidded && self.outline {
            self.outline_width / 2.0
        } else {
            0.0
        }
    }

    /// [`Eye::rim`], its lids moved as `warp` says.
    fn rim_by(&self, a: f64, b: f64, warp: Option<Warp>) -> Vec<Point> {
        match Lids::of(self.style, a, b, self.roundness) {
            Some(lids) => Lids { warp, ..lids }.rim(),
            None => match warp {
                Some(warp) => (rim(a, b, self.roundness).into_iter())
                    .map(|p| warp.rim(p, a))
                    .collect(),
                None => rim(a, b, self.roundness),
            },
        }
    }

    /// The opening's edge as a drawn line.
    fn edge(&self, rim: &[Point]) -> Path {
        // (An opening its expression moves is no longer alike at its two
        // ends: drawn through all of it, as lids are. Since 0.3.17. But
        // where the expression moves its lids the same all along, it's
        // alike from left to right still, its own mirror image: cut where
        // it's cut on every system, see [`Fit::line_steady`].)
        match Lids::of(self.style, 1.0, 1.0, self.roundness) {
            Some(_) => Path {
                subpaths: FIT.line(rim, true).into_iter().collect(),
            },
            None if self.warp().is_some() => Path {
                subpaths: FIT.line_steady(rim, true).into_iter().collect(),
            },
            None => edge(rim, self.roundness),
        }
    }

    /// An open eye's parts, in its own frame.
    fn open(&self, made: &mut EyeMade) {
        let (a, b) = (self.width / 2.0, self.height / 2.0);
        let lids = self.lids(a, b);
        let rim = self.rim(a, b);
        let whole = Area::from_rings(std::slice::from_ref(&rim), FillRule::NonZero);
        let across = self.width.min(self.height);
        let detail = EyeDetail::of(across);
        let (micro, small) = (detail == EyeDetail::Micro, detail <= EyeDetail::Small);
        // The line round it, where it's sewn (not round an eye too small
        // for more than its dark): what's inside it stops a little way
        // under it, where it's a satin, and doesn't go on under all of it.
        // (A person's and an anime eye: its upper lid's line, heavier,
        // and what's inside stops under that.)
        let asked_inside = self.sclera || self.iris || self.pupil;
        let lined = self.outline && !(micro && asked_inside);
        let upper = (lids.as_ref())
            .filter(|_| lined && self.style.lidded())
            .map(|lids| self.upper_lid(lids));
        let opening = match &upper {
            Some(UpperLid { cut: Some(cut), .. }) => whole.difference(cut),
            Some(UpperLid { cut: None, .. }) => whole.clone(),
            None if lined && self.outline_width >= SATIN_LINE => {
                whole.offset(-(self.outline_width / 2.0 - OVERLAP).max(0.0))
            }
            None => whole.clone(),
        };
        // 1. What's drawn: the iris in the opening, the pupil in the iris.
        // (Where its middle goes when it looks aside: as far as there's
        // room, and a little way even where there's none.)
        let Drawn {
            iris_at,
            iris_radii,
            pupil_at,
            pupil_radii,
            ..
        } = self.drawn(a, b);
        // (A cat's iris is the whole opening: looking aside with no white
        // round it, it's as much larger, for none of the opening to be
        // left bare at the corner it looks away from.)
        let iris_radii = match self.style {
            EyeStyle::Cat if !self.sclera => {
                let aside = iris_at.length();
                (iris_radii.0 + aside, iris_radii.1 + aside)
            }
            _ => iris_radii,
        };
        let mut iris = (self.iris).then(|| round(iris_at, iris_radii).intersection(&opening));
        let shaped = self.pupil_shape_sewn();
        // (An upright slit an expression brings a lid over is shorter,
        // since 0.3.17: its ends as clear of the lids as they are with no
        // expression, or LID_PUPIL_CLEAR, the nearer. Cut across by the
        // lid, its satin's last stitches would crowd under the lid's line.
        // See [`Eye::warp`] for the other pupils, which the lids keep
        // clear of.)
        let pupil_radii = match self.warp() {
            Some(_) if shaped == PupilShape::Slit && self.pupil => {
                let clear = |rim: &[Point], tall: f64| clear_of_pupil(rim, pupil_at, (pupil_radii.0, tall), false);
                let wanted = LID_PUPIL_CLEAR + self.lid_line_under();
                let least = wanted.min(clear(&self.rim_by(a, b, None), pupil_radii.1));
                let (mut short, mut tall) = (0.0, pupil_radii.1);
                if clear(&rim, tall) < least {
                    for _ in 0..LID_PUPIL_STEPS {
                        let halfway = (short + tall) / 2.0;
                        if clear(&rim, halfway) >= least {
                            short = halfway;
                        } else {
                            tall = halfway;
                        }
                    }
                    tall = grained(pt(0.0, short)).y;
                }
                (pupil_radii.0, tall)
            }
            _ => pupil_radii,
        };
        let pupil_shape = |at: Point, radii: (f64, f64)| match shaped {
            PupilShape::Slit => slit(at, radii),
            PupilShape::HorizontalSlit => level_slit(at, radii),
            PupilShape::RoundedRectangle => rounded_bar(at, radii),
            PupilShape::Round | PupilShape::Oval => round(at, radii),
        };
        let mut pupil = (self.pupil).then(|| {
            let within = iris.as_ref().unwrap_or(&opening);
            pupil_shape(pupil_at, pupil_radii).intersection(within)
        });
        // A slit narrower than a satin sews cleanly at is sewn as a line
        // down its middle, where it's the slit still (and not, at this
        // size, the whole of what's dark). Since 0.3.16.
        // (Since 0.3.17 a level slit, and a bar as thin: a line along it.)
        let mut thin_slit = match shaped {
            PupilShape::Slit => pupil_radii.0 < SLIT_LEAST,
            PupilShape::HorizontalSlit | PupilShape::RoundedRectangle => pupil_radii.1 < SLIT_LEAST,
            _ => false,
        };
        // What the highlights are on: the iris, or with none the pupil.
        let mut lit = if self.iris {
            Some((iris_at, iris_radii))
        } else if self.pupil {
            Some((pupil_at, pupil_radii))
        } else {
            None
        };

        // 2. What's sewn at this size. The white, where enough shows.
        let mut sclera = (self.sclera).then(|| opening.clone());
        if sclera.is_some() {
            let shows = match iris.as_ref().or(pupil.as_ref()) {
                Some(dark) => thick(&opening.difference(dark), FEATURE),
                None => true,
            };
            if small || !shows {
                sclera = None;
                made.left_out.push(EyePart::Sclera);
                // (With no white, what's inmost of the rest is the whole
                // eye, and its light is on the whole eye.)
                if iris.is_some() {
                    iris = Some(opening.clone());
                } else if pupil.is_some() {
                    pupil = Some(opening.clone());
                    thin_slit = false;
                }
                lit = lit.map(|_| (Point::ZERO, (a, b)));
            }
        }
        // The iris, where it's a ring wide enough round its pupil: or
        // the pupil has all of it, and the eye is dark.
        if let (Some(ring), Some(dark)) = (&iris, &pupil)
            && (micro || !thick(&ring.difference(dark), FEATURE))
        {
            pupil = iris.take();
            thin_slit = false;
            made.left_out.push(EyePart::Iris);
        }
        let slit_line = (pupil.as_ref().filter(|_| thin_slit)).map(|_| {
            let within = iris.as_ref().unwrap_or(&opening);
            match shaped {
                PupilShape::HorizontalSlit | PupilShape::RoundedRectangle => {
                    level_slit_line(pupil_at, pupil_radii.0, within)
                }
                _ => slit_line(pupil_at, pupil_radii.1, within),
            }
        });
        let unsewn = match &slit_line {
            Some(line) => line.is_none(),
            None => pupil.as_ref().is_some_and(|dark| !thick(dark, FEATURE)),
        };
        if unsewn {
            pupil = None;
            made.left_out.push(EyePart::Pupil);
        }
        let slit_line = slit_line.flatten();
        let dark = iris.as_ref().or(pupil.as_ref()).cloned();

        // The highlights, on what they're on: the first toward the
        // light, the second across from it.
        let from = self.lit_from();
        let asked = [
            (EyePart::Highlight, self.highlight_size, 0.42_f64),
            (EyePart::Highlight2, self.highlight_2_size, -0.48),
        ];
        let mut lights: Vec<(EyePart, Area)> = Vec::new();
        // (And the round each is cut from, its middle and how far it
        // reaches: where a shaded iris's bands meet under one, their
        // edge isn't toothed.)
        let mut lit_rounds: Vec<(Point, f64)> = Vec::new();
        for (nth, (part, size, out)) in asked.into_iter().enumerate() {
            if nth as u32 >= self.highlights {
                break;
            }
            let on = lit.zip(dark.as_ref());
            let sewn = on
                .filter(|_| !micro && !(small && nth > 0))
                .and_then(|((at, radii), dark)| {
                    let r = size * radii.0.min(radii.1);
                    if 2.0 * r < HIGHLIGHT_LEAST {
                        return None;
                    }
                    // (Where its expression makes a round or oval pupil
                    // smaller or larger, a light on an iris lies over the
                    // pupil's edge as it does with none: as far past it
                    // as it was, for its own size. Since 0.3.17: it'd
                    // otherwise cut a sliver from the pupil's edge, and
                    // the iris's stitches crowd into it.)
                    let round_pupil = !shaped.slit() && shaped != PupilShape::RoundedRectangle;
                    let out = match self.asked_warp().filter(|_| self.iris && self.pupil && round_pupil) {
                        Some(warp) => {
                            let (pupil_by, light_by, _) = warp.sizes();
                            let was = self.pupil_size / pupil_by;
                            out.signum() * (self.pupil_size + light_by * (out.abs() - was))
                        }
                        None => out,
                    };
                    let middle = pt(at.x + from.x * out * radii.0, at.y + from.y * out * radii.1);
                    // (Beside a bar, a light large enough to be a fill all
                    // but touching its edge is drawn onto it, since 0.3.17:
                    // a sliver of iris between the two reads as a gap. A
                    // smaller one, a satin, is left where it is: over the
                    // inmost band's edge by the pupil it'd be too dense; and
                    // by a slit, whose satin the light's sewn over, three
                    // layers would be.)
                    let large = 2.0 * r > ROUND_SATIN_MOST;
                    let bar = shaped == PupilShape::RoundedRectangle;
                    let middle = match pupil.as_ref().filter(|_| bar && large) {
                        Some(pupil) => onto_edge(middle, r, pupil),
                        None => middle,
                    };
                    // (Where its expression brings a lid near a light, the
                    // light keeps clear of the opening's edge, moved in
                    // toward the middle of what it's on: a sliver between
                    // the two reads as a gap. Since 0.3.17.)
                    let middle = match self.warp() {
                        Some(_) => clear_of_edge(middle, r, at, &opening),
                        None => middle,
                    };
                    let light = round(middle, (r, r)).intersection(dark);
                    thick(&light, FEATURE).then_some((light, (middle, r)))
                });
            match sewn {
                Some((light, lit_round)) => {
                    lights.push((part, light));
                    lit_rounds.push(lit_round);
                }
                None => made.left_out.push(part),
            }
        }

        // 3. What's under a large part is cut back, to reach a little
        // way under it (a large highlight's too: a small one is sewn
        // over what it's on, and nothing's cut for it); 4. and each is
        // sewn as suits how wide it is.
        let under = |whole: &Area, over: &[Option<&Area>]| {
            let mut left = whole.clone();
            for over in over.iter().flatten().filter(|over| thick(over, CUT_LEAST)) {
                left = left.difference(&over.offset(-OVERLAP));
            }
            left
        };
        let lit_over: Vec<Option<&Area>> = lights.iter().map(|(_, light)| Some(light)).collect();
        // A part a large light is cut from is sewn as it would be with no
        // cut: a satin isn't cut, and the light's sewn over it (a satin's
        // stitches would pile into the notch or round the hole the light
        // left); a fill is, its rows stopping at the hole, where what's
        // left is wide enough for a fill. (Since 0.3.17: before, what was
        // left was sewn as suited it, a satin round the hole where it
        // could be one, and too densely there at some sizes.)
        // (`fill_first`: a fill wherever one isn't too narrow, as an iris
        // round a level slit or a bar is, a satin there gathering into a
        // knot of strokes, and a bar too thick for a satin's blunt ends;
        // `uncut`: not cut for a light even as a fill, the light sewn over
        // it, as a bar is, whose fill would leave a sliver by a light at
        // its edge. Since 0.3.17. What's cut away for the lights is kept:
        // a light none of it is under is all sewn over what it's on.)
        let bared = std::cell::RefCell::new(Vec::<Area>::new());
        let lit_cover = |area: &Area, thread: &Strand, angle: f64, (fill_first, uncut): (bool, bool)| {
            let first = (fill_first && !area.is_empty())
                .then(|| fill_of(area, thread, angle))
                .filter(|fill| !narrow_fill(fill));
            let mut whole = match first {
                Some(fill) => fill,
                None => cover(area, thread, angle)?,
            };
            if !matches!(whole.stitch, Stitch::Fill(_)) {
                return Some(whole);
            }
            // (A fill left whole under a light is kept so: the planner
            // would cut it there.)
            if uncut {
                whole.keep = true;
                return Some(whole);
            }
            let cut = under(area, &lit_over);
            if cut.is_empty() {
                return None;
            }
            let shrunk = cut.area() < area.area() - 1e-6;
            let fill = fill_of(&cut, thread, angle);
            if !narrow_fill(&fill) {
                if shrunk {
                    bared.borrow_mut().push(area.difference(&cut));
                }
                return Some(fill);
            }
            // (Too narrow a fill once cut, and no satin either: not cut, and
            // the light's sewn over it. Since 0.3.17.)
            match cover(&cut, thread, angle).filter(|cut| !narrow_fill(cut)) {
                Some(cut_cover) => {
                    if shrunk {
                        bared.borrow_mut().push(area.difference(&cut));
                    }
                    Some(cut_cover)
                }
                None => {
                    whole.keep = true;
                    Some(whole)
                }
            }
        };
        if let Some(white) = &sclera {
            let white = under(white, &[dark.as_ref()]);
            let object = match (self.warp(), &dark) {
                // (Where an expression moves its lids, since 0.3.17, with
                // what of it's too narrow left out, and a fill wherever it
                // isn't too narrow for one: satin strokes across a white
                // a lid narrows to a point crowd there. See
                // `expressed_white`.)
                (Some(_), Some(_)) => {
                    let white = expressed_white(white, &self.sclera_thread);
                    let fill = (!white.is_empty()).then(|| fill_of(&white, &self.sclera_thread, 0.0));
                    match fill.filter(|fill| !narrow_fill(fill)) {
                        Some(fill) => Some(fill),
                        None => cover(&white, &self.sclera_thread, 0.0),
                    }
                }
                _ => cover(&white, &self.sclera_thread, 0.0),
            };
            if let Some(object) = object {
                made.parts.push((EyePart::Sclera, object));
            }
        }
        // How wide a ring the iris is round its pupil, the narrower way:
        // what there's room for in it.
        let inner = match &pupil {
            None => 0.0,
            Some(_) if shaped == PupilShape::Slit => pupil_radii.0 / iris_radii.0,
            Some(_) if shaped == PupilShape::HorizontalSlit => pupil_radii.1 / iris_radii.1,
            Some(_) => (pupil_radii.0 / iris_radii.0).max(pupil_radii.1 / iris_radii.1),
        };
        let ring_wide = (1.0 - inner).max(0.0) * iris_radii.0.min(iris_radii.1);
        // The iris: in bands from its rim in, where it's shaded, each over
        // the one before; the last under the pupil. (A band is a narrow
        // ring: a light is sewn over it, and nothing's cut for it, which
        // would leave slivers of the band either side. Nor for a slit,
        // which would leave two half moons with points.)
        // (Nor for a pupil sewn as a line, which wouldn't cover the hole.)
        let cut_for_pupil = pupil.as_ref().filter(|_| !shaped.slit() && slit_line.is_none());
        let bar_cut = cut_for_pupil.is_some() && shaped == PupilShape::RoundedRectangle;
        if let Some(ring) = &iris {
            // (As many as fit, and fewer where one of them would be a fill
            // too narrow to sew cleanly: where the lids cut a band to a
            // sliver.)
            let most = match self.iris_shading {
                IrisShading::Solid => 1,
                _ => ((ring_wide / BAND + 1e-9).floor() as usize).min(detail.bands()),
            };
            // (Under a light, where their edge doesn't show, a band stops
            // where the next begins and doesn't reach under it: what's
            // there is sewn over by the light, and three layers would be
            // too dense. Since 0.3.16, the bands' edges being toothed.)
            let lit_area = (lights.iter()).fold(Area::empty(), |all, (_, light)| all.union(light));
            // (`teeth`: whether each band's outer edge is toothed, the
            // first's, the iris's own edge, never.)
            // (Nor where a level slit lies over it, since 0.3.17: a slit's
            // satin is sewn over the bands with nothing cut for it, and over
            // their teeth too it would be too dense.)
            let mut calm = lit_rounds.clone();
            if shaped == PupilShape::HorizontalSlit && pupil.is_some() {
                let steps = (2.0 * pupil_radii.0).ceil().max(1.0) as usize;
                calm.extend((0..=steps).map(|i| {
                    let x = -pupil_radii.0 + 2.0 * pupil_radii.0 * i as f64 / steps as f64;
                    (pt(pupil_at.x + x, pupil_at.y), pupil_radii.1)
                }));
            }
            // (Where an expression moves its lids, since 0.3.17, each band
            // stops BAND_SHADOW farther short of the lids than the one
            // before, the rim's thread nearest them: a lid brought in over
            // the iris runs along the bands' edges, and every band ending
            // on it there would be too dense.)
            let shadows = self.warp().map(|_| {
                (1..most.max(1))
                    .map(|nth| opening.offset(-BAND_SHADOW * nth as f64))
                    .collect::<Vec<Area>>()
            });
            let sewn = |count: usize, teeth: &[bool]| {
                let mut bands = self.bands(ring, iris_at, iris_radii, inner, count, teeth, &calm);
                if let Some(shadows) = &shadows {
                    for (band, shadow) in bands.iter_mut().skip(1).zip(shadows) {
                        band.0 = band.0.intersection(shadow);
                    }
                }
                (bands.iter().enumerate())
                    .map(|(nth, (band, thread))| {
                        let toothed = teeth.get(nth + 1).is_some_and(|toothed| *toothed);
                        let next = bands.get(nth + 1).map(|(next, _)| next);
                        let left = under(band, &[next, cut_for_pupil]);
                        // (The inmost band round a bar a fill wherever one
                        // isn't too narrow, as an iris in one thread round
                        // it is, since 0.3.17: a satin round the bar's
                        // straight edges gathers its stitches into a knot
                        // under them. Not where it comes near the lids,
                        // the white's fill reaching under the band outside
                        // it there: two fills with a satin's width of cloth
                        // between them, which the checks take for a gap.)
                        let clear_of_lids = || left.difference(&opening.offset(-crate::checks::GAP)).is_empty();
                        let round_bar = next.is_none() && bar_cut && !left.is_empty() && clear_of_lids();
                        let first = (round_bar.then(|| fill_of(&left, thread, 45.0))).filter(|fill| !narrow_fill(fill));
                        let mut object = match first {
                            Some(fill) => fill,
                            None => cover(&left, thread, 45.0).filter(|object| !narrow_fill(object))?,
                        };
                        // (A fill, not a satin, since 0.3.17: a satin's
                        // stitches would twist round the step where it
                        // stops, and the light over it holds it as it is.
                        // And the inmost band so under the pupil, a slit's
                        // too, since 0.3.17.)
                        let over = match next {
                            Some(next) => (toothed.then_some(next), false),
                            None => (pupil.as_ref(), true),
                        };
                        object = stopped_under(object, &left, over, &lit_area, thread, 45.0);
                        if let Stitch::Satin(satin) = &mut object.stitch
                            && (toothed || teeth[nth])
                        {
                            satin.even = true;
                        }
                        Some(object)
                    })
                    .collect::<Option<Vec<Object>>>()
            };
            // (Toothed where the bands are sewn as they'd be with no teeth:
            // where the teeth would have one sewn otherwise, a narrow lens
            // found as strokes and not from end to end, the edges are
            // left smooth. And since 0.3.17 an edge is toothed only between
            // two bands sewn as satins, long and short stitches being a
            // satin's: a fill's rows would end in the teeth in pieces of a
            // stitch or two, each sewn by itself.)
            let banded = (2..=most).rev().find_map(|count| {
                let smooth = sewn(count, &vec![false; count])?;
                let satin = |object: &Object| matches!(object.stitch, Stitch::Satin(_));
                let teeth: Vec<bool> = (0..count)
                    .map(|nth| nth > 0 && satin(&smooth[nth - 1]) && satin(&smooth[nth]))
                    .collect();
                let toothed = (teeth.iter().any(|toothed| *toothed))
                    .then(|| sewn(count, &teeth))
                    .flatten()
                    .filter(|toothed| (toothed.iter().zip(&smooth)).all(|(one, other)| sewn_alike(one, other)));
                Some(toothed.unwrap_or(smooth))
            });
            made.solid = self.iris_shading != IrisShading::Solid && banded.is_none();
            match banded {
                // (A band sewn as a fill is cut under a large light where
                // what's left of it has no sliver a row or two wide; where it
                // would, it's sewn whole under the light. Either way it's
                // kept as it is (`Object::keep`): the planner would cut it
                // under the light, leaving rows too short to sew. Since
                // 0.3.17.)
                Some(bands) => made.parts.extend(bands.into_iter().map(|mut band| {
                    if let Stitch::Fill(fill) = &band.stitch {
                        let whole = band.area();
                        let cut = under(&whole, &lit_over);
                        let shrunk = cut.area() < whole.area() - 1e-6;
                        let refilled = fill_of(&cut, &Strand::of(band.thread), fill.angle);
                        if shrunk && !narrow_fill(&refilled) && unsplintered(&cut) {
                            bared.borrow_mut().push(whole.difference(&cut));
                            let spool = band.spool.take();
                            band = refilled;
                            band.spool = spool;
                        }
                    }
                    band.keep = matches!(band.stitch, Stitch::Fill(_));
                    (EyePart::Iris, band)
                })),
                None => {
                    let left = under(ring, &[cut_for_pupil]);
                    let level = matches!(shaped, PupilShape::HorizontalSlit | PupilShape::RoundedRectangle);
                    if let Some(object) = lit_cover(&left, &self.iris_thread, 45.0, (level, false)) {
                        // (Where it's a fill, it stops under a light where
                        // the pupil begins, since 0.3.17, as a band does.)
                        let left = match &object.stitch {
                            Stitch::Fill(_) => under(&left, &lit_over),
                            _ => left,
                        };
                        let object = stopped_under(
                            object,
                            &left,
                            (pupil.as_ref(), true),
                            &lit_area,
                            &self.iris_thread,
                            45.0,
                        );
                        made.parts.push((EyePart::Iris, object));
                    }
                }
            }
        }
        // Its fibers and the line round its rim, where the eye is large
        // enough for them and the iris a ring wide enough: over the iris,
        // under the pupil.
        let limbus_wide = (self.limbus_width).unwrap_or_else(|| (LIMBUS.0 * across).clamp(LIMBUS.1, LIMBUS.2));
        let limbus = (self.limbus && self.iris).then(|| {
            let room = detail >= EyeDetail::Detailed && ring_wide >= LIMBUS_ROOM * limbus_wide;
            let within = opening.offset(-(limbus_wide / 2.0 + 0.15));
            (iris.as_ref())
                .filter(|_| room)
                .and_then(|_| rim_line(iris_at, iris_radii, limbus_wide, &within))
        });
        // (Its pattern since 0.3.17: 0.3.16's fibers as they were, a
        // collar the same way in the second thread, and the rest as a Flow
        // Run in it, each sewn where the fibers were, and as large an eye.)
        let pattern = self.iris_pattern_sewn();
        let texture = self.texture();
        if pattern != IrisPattern::Solid && self.iris {
            let room = detail >= EyeDetail::Advanced && ring_wide >= FIBER_RING;
            // (Not round a slit sewn as a line, which wouldn't cover the
            // thread from one to the next.)
            let sewn = iris
                .as_ref()
                .zip(pupil.as_ref())
                .filter(|_| room && slit_line.is_none())
                .and_then(|(ring, dark)| {
                    let mut shows = ring.clone();
                    for (_, light) in &lights {
                        shows = shows.difference(light);
                    }
                    let shows = shows.offset(-FIBER_EDGE);
                    let less = if matches!(limbus, Some(Some(_))) {
                        limbus_wide + 0.2
                    } else {
                        0.0
                    };
                    match pattern {
                        IrisPattern::Radial => {
                            let laid = if self.texture_set() {
                                Laid::of(&texture)
                            } else {
                                Laid::FIBERS
                            };
                            let line = fibers(iris_at, iris_radii, inner, dark, &shows, less, &laid)?;
                            Some(run_of(&line, &Strand::of(shade_of(self.iris_thread.color))))
                        }
                        IrisPattern::TwoTone => {
                            let line = fibers(iris_at, iris_radii, inner, dark, &shows, less, &Laid::of(&texture))?;
                            Some(run_of(&line, &self.iris_thread_2))
                        }
                        _ => {
                            let within = shows
                                .intersection(&ring.offset(-less))
                                .difference(&dark.offset(FLOW_CLEAR));
                            flowed(&within, iris_at, ring_wide, pattern, &texture, &self.iris_thread_2)
                        }
                    }
                });
            match sewn {
                Some(object) => made.parts.push((EyePart::Fibers, object)),
                None => made.left_out.push(EyePart::Fibers),
            }
        }
        // A line round the pupil, a little way out of it, in the second
        // thread three times over, where the iris shows (since 0.3.17).
        if self.inner_ring && self.iris {
            let room = detail >= EyeDetail::Detailed && ring_wide >= INNER_RING_ROOM;
            let sewn = iris
                .as_ref()
                .zip(pupil.as_ref())
                .filter(|_| room && slit_line.is_none())
                .and_then(|(ring, dark)| {
                    let mut shows = ring.offset(-INNER_RING_IN);
                    for (_, light) in &lights {
                        shows = shows.difference(&light.offset(INNER_RING_IN));
                    }
                    let round = dark.offset(INNER_RING_OUT.max(INNER_RING_SHARE * ring_wide));
                    let rings: Vec<Path> = (round.rings())
                        .filter_map(|ring| {
                            let ring: Vec<Point> = ring.iter().map(|p| grained(*p)).collect();
                            arcs_within(&ring, &shows)
                        })
                        .collect();
                    let subpaths: Vec<_> = rings.into_iter().flat_map(|path| path.subpaths).collect();
                    (!subpaths.is_empty()).then_some(Path { subpaths })
                });
            match sewn {
                Some(path) => made
                    .parts
                    .push((EyePart::InnerRing, line(path, TRIPLE_FROM, &self.iris_thread_2))),
                None => made.left_out.push(EyePart::InnerRing),
            }
        }
        match limbus {
            Some(Some(path)) => {
                made.parts
                    .push((EyePart::Limbus, line(path, limbus_wide, &self.pupil_thread)));
            }
            Some(None) => made.left_out.push(EyePart::Limbus),
            None => {}
        }
        if let Some(path) = slit_line {
            made.parts
                .push((EyePart::Pupil, line(path, TRIPLE_FROM, &self.pupil_thread)));
        } else if let Some(pupil) = &pupil
            // (A bar too thick for a satin's ends to be clean, its ends
            // blunt, is a fill, as a round pupil too large for a satin is.
            // Since 0.3.17.)
            && let Some(mut object) = lit_cover(
                pupil,
                &self.pupil_thread,
                90.0,
                (
                    shaped == PupilShape::RoundedRectangle && pupil.bounds().height() > ROUND_SATIN_MOST,
                    shaped == PupilShape::RoundedRectangle,
                ),
            )
        {
            // (A slit, which nothing's cut for, is sewn over the iris with
            // no underlay of its own, since 0.3.17: the iris under it holds
            // it, and an underlay would be a layer more over the iris's
            // own and its fibers'. Nor is a level one's satin made wider for
            // the pull, as a light's isn't: it isn't drawn in as bare cloth
            // is, and its edge lies on the bands' and under a light.)
            if shaped.slit() && iris.is_some() {
                let level = shaped == PupilShape::HorizontalSlit;
                match &mut object.stitch {
                    Stitch::Fill(fill) => fill.underlay = Some(FillUnderlay::NONE),
                    Stitch::Satin(satin) if level => {
                        (satin.underlay, satin.pull) = (Some(SatinUnderlay::NONE), Some(0.0))
                    }
                    Stitch::Satin(satin) => satin.underlay = Some(SatinUnderlay::NONE),
                    _ => {}
                }
            }
            made.parts.push((EyePart::Pupil, object));
        }
        // The shadow under its upper lid, where its line is sewn and the
        // eye's large enough for it (since 0.3.17): strokes down from the
        // lid, from one to the next along it under the line, which is
        // sewn after.
        if self.lid_shading && self.outline {
            let iris_edge = iris.as_ref().map(|_| (iris_at, iris_radii));
            match lid_shade(&rim[..=RIM / 2], &rim[RIM / 2..], iris_edge).filter(|_| lined && !small) {
                Some(strokes) => made
                    .parts
                    .push((EyePart::LidShading, run_of(&strokes, self.lid_shade_thread_sewn()))),
                None => made.left_out.push(EyePart::LidShading),
            }
        }
        // Lashes under it, of a style that has them, from the lower lid
        // toward the outer corner: before the lower lid's line.
        if self.lower_lashes && self.style.lower_lashes() && self.lower_lash_count > 0 {
            let lower: Vec<Point> = (rim[RIM / 2..].iter().chain(std::iter::once(&rim[0])).rev())
                .copied()
                .collect();
            let sewn = lashes(&lower, (0.5, 0.8), self.lower_lash_count, self.lower_lash_length, 1.0);
            match sewn.filter(|_| !micro) {
                Some(line) => made
                    .parts
                    .push((EyePart::LowerLashes, run_of(&line, &self.outline_thread))),
                None => made.left_out.push(EyePart::LowerLashes),
            }
        }
        // A person's and an anime eye: a thin line under it.
        if let Some(lids) = lids.as_ref().filter(|_| upper.is_some()) {
            let path = Path {
                subpaths: FIT.line(&lids.lower_line(self.style), false).into_iter().collect(),
            };
            let wide = self.outline_width.min(TRIPLE_FROM);
            made.parts
                .push((EyePart::LowerLid, line(path, wide, &self.outline_thread)));
        }
        // The lashes, from the upper lid toward the outer corner: sewn
        // before the line round the eye, which covers the thread that
        // goes from one to the next.
        if self.lashes > 0 {
            let lid = &rim[..=RIM / 2];
            // (An anime eye's stop short of the flick past its outer
            // corner, which they'd lie along.)
            let between = match self.style {
                EyeStyle::Anime => (0.42, 0.78),
                _ => (0.5, 0.92),
            };
            match lashes(lid, between, self.lashes, self.lash_length, -1.0).filter(|_| !micro) {
                Some(line) => {
                    let run = RunStitch {
                        length: Some(LINE_STITCH),
                        ..RunStitch::default()
                    };
                    let object = Object::new(
                        Path::polyline(&line, false),
                        Stitch::Run(run),
                        self.outline_thread.color,
                    );
                    made.parts
                        .push((EyePart::Lashes, spooled(object, &self.outline_thread)));
                }
                None => made.left_out.push(EyePart::Lashes),
            }
        }
        // A person's eye: the crease over its upper lid, the lid's own,
        // where its line is sewn and the eye is large enough for it
        // (since 0.3.16).
        if self.crease && self.style.crease() && self.outline {
            match lids.as_ref().filter(|_| upper.is_some() && !small) {
                Some(lids) => {
                    let path = Path {
                        subpaths: FIT
                            .line(&lids.crease(self.style, self.outline_width), false)
                            .into_iter()
                            .collect(),
                    };
                    made.parts
                        .push((EyePart::Crease, line(path, CREASE_WIDE, &self.outline_thread)));
                }
                None => made.left_out.push(EyePart::Crease),
            }
        }
        if self.outline {
            if !lined {
                made.left_out.push(EyePart::Outline);
            } else if let Some(upper) = upper {
                made.parts.push((EyePart::Outline, upper.object));
            } else {
                let object = line(self.edge(&rim), self.outline_width, &self.outline_thread);
                made.parts.push((EyePart::Outline, object));
            }
        }
        // Its eyebrow, over it, where it has one and it's large enough
        // for one (since 0.3.17).
        let brow = self.eyebrow_sewn();
        if brow.on {
            match (!small).then(|| self.brow(a, b, &brow)).flatten() {
                Some(object) => made.parts.push((EyePart::Eyebrow, object)),
                None => made.left_out.push(EyePart::Eyebrow),
            }
        }
        // The highlights last, over everything. (A light sewn as a satin
        // has no underlay of its own and isn't made wider for the pull,
        // since 0.3.17: it's sewn over what it's on, which holds it and
        // isn't drawn in as bare cloth is, and an underlay would be one
        // layer more where the satin's ends already gather.)
        // (Nor one sewn as a fill where nothing was cut for it, since
        // 0.3.17: it's all sewn over what it's on, as a satin is. Where
        // something was, its underlay is held to its middle, which is bare,
        // and not by its edge, where it's over what's round it.)
        let bared = bared.into_inner();
        for (part, light) in &lights {
            let on_bare = (bared.iter()).any(|gone| gone.intersection(light).area() > 1e-6);
            // (A light the opening cuts into a fill too small to sew, as a
            // lid an expression raises can, is left out and said: since
            // 0.3.17.)
            match cover(light, &self.highlight_thread, 0.0).filter(|object| !narrow_fill(object)) {
                Some(mut object) => {
                    match &mut object.stitch {
                        Stitch::Satin(satin) => {
                            (satin.underlay, satin.pull) = (Some(SatinUnderlay::NONE), Some(0.0));
                        }
                        Stitch::Fill(fill) if !on_bare => fill.underlay = Some(FillUnderlay::NONE),
                        Stitch::Fill(fill) => fill.underlay_inset = Some(LIGHT_UNDERLAY_INSET),
                        _ => {}
                    }
                    made.parts.push((*part, object));
                }
                None => made.left_out.push(*part),
            }
        }
        // An eye too thin for anything inside it is the line round it,
        // sewn three times over: in its pupil's dark, where it has no
        // line of its own.
        if made.parts.is_empty() {
            let thread = if self.outline || !self.pupil {
                &self.outline_thread
            } else {
                &self.pupil_thread
            };
            made.left_out.retain(|part| *part != EyePart::Outline);
            made.parts
                .push((EyePart::Outline, line(self.edge(&rim), TRIPLE_FROM, thread)));
        }
    }

    /// The `count` bands a shaded iris is sewn in, from its rim in, each
    /// in its thread: each is the iris within an ellipse about its middle
    /// smaller than the one before, all as wide, and is sewn over the one
    /// before. (A light is sewn over them, and nothing's cut from a band
    /// for it: a band is a narrow ring, and what was left of it either
    /// side would be slivers.) Since 0.3.16 each band's edge is toothed,
    /// as many teeth round each, one under the other: where two meet, the
    /// inner one's stitches reach out into the one before and stop short
    /// of it by turns, and the one before reaches in under it between
    /// them, long and short stitches, as a shade is blended by hand.
    /// (Toothed where `teeth` says, each band's outer edge, and not under
    /// the lights' rounds, `calm`, where the edge doesn't show and the
    /// light over it would make it too dense: see [`toothed`]. Elsewhere
    /// a band's edge is the ellipse's.)
    #[allow(clippy::too_many_arguments)]
    fn bands(
        &self,
        iris: &Area,
        at: Point,
        radii: (f64, f64),
        inner: f64,
        count: usize,
        teeth: &[bool],
        calm: &[(Point, f64)],
    ) -> Vec<(Area, Strand)> {
        // (Outward: its own thread at the pupil, the other at the rim.)
        let (rim, middle) = match self.iris_shading {
            IrisShading::Inward => (&self.iris_thread, &self.iris_thread_2),
            _ => (&self.iris_thread_2, &self.iris_thread),
        };
        // (As many teeth as are TOOTH apart halfway out the ring.)
        let halfway = (1.0 + inner) / 2.0 * (radii.0 + radii.1) / 2.0;
        let how_many = ((std::f64::consts::TAU * halfway / TOOTH).round() as usize).max(8);
        (0..count)
            .map(|nth| {
                let share = 1.0 - nth as f64 * (1.0 - inner) / count as f64;
                let band = match nth {
                    0 => iris.clone(),
                    _ => {
                        let radii = (share * radii.0, share * radii.1);
                        if teeth.get(nth).is_some_and(|toothed| *toothed) {
                            toothed(at, radii, how_many, calm)
                        } else {
                            round(at, radii)
                        }
                        .intersection(iris)
                    }
                };
                let thread = match nth {
                    0 => rim.clone(),
                    _ if nth == count - 1 => middle.clone(),
                    _ => Strand::of(mixed(rim.color, middle.color, nth as f64 / (count - 1) as f64)),
                };
                (band, thread)
            })
            .collect()
    }

    /// Its eyebrow, in its own frame: a line over the eye from over its
    /// inner corner to a little past its outer, shaped as it's set and as
    /// its expression moves it, a satin thinner toward its outer end where
    /// it's set as one and wide enough, else a line three times over.
    fn brow(&self, a: f64, b: f64, brow: &Eyebrow) -> Option<Object> {
        const STEPS: usize = 48;
        let (from, to) = BROW_ALONG;
        let thick = brow.thickness;
        let (shape_arch, peak) = match brow.shape {
            BrowShape::Arched => (0.4, 0.6),
            BrowShape::Soft => (0.2, 0.55),
            BrowShape::Straight => (0.04, 0.5),
            BrowShape::Angled => (0.4, 0.65),
        };
        let skew = 0.5_f64.ln() / f64::ln(peak);
        let along: Vec<Point> = (0..=STEPS)
            .map(|i| {
                let s = i as f64 / STEPS as f64;
                let x = a * (from + (to - from) * s);
                let (up, more) = self.asked_warp().map_or((0.0, 1.0), |warp| warp.brow(s));
                let arch = match brow.shape {
                    BrowShape::Angled if s <= peak => s / peak,
                    BrowShape::Angled => (1.0 - s) / (1.0 - peak),
                    _ => (std::f64::consts::PI * s.powf(skew)).sin().max(0.0),
                };
                let over = b + brow.rise * 2.0 * b + thick / 2.0;
                grained(pt(x, -over - (shape_arch * arch * more + up) * b))
            })
            .collect();
        let halves: Vec<f64> = (0..=STEPS)
            .map(|i| {
                let s = i as f64 / STEPS as f64;
                // (Thickest a third of the way along, rounded at its inner
                // end, thin at its outer.)
                let swell = (1.0 - s).powf(0.8) * (0.55 + 0.45 * (3.0 * s).min(1.0));
                thick * (BROW_TAPER + (1.0 - BROW_TAPER) * swell) / 2.0
            })
            .collect();
        let sides = (brow.stitch == BrowStitch::Satin && thick >= SATIN_LINE)
            .then(|| banded(&along, &halves))
            .flatten()
            .filter(wide_enough);
        let object = match sides {
            Some(sides) => spooled(
                Object::new(sides, Stitch::Satin(SatinStitch::between_rails()), brow.thread.color),
                &brow.thread,
            ),
            None => {
                let path = Path {
                    subpaths: FIT.line(&along, false).into_iter().collect(),
                };
                line(path, TRIPLE_FROM, &brow.thread)
            }
        };
        Some(object)
    }

    /// The upper lid's line of a person's or an anime eye, and what
    /// inside the eye stops under it: a satin thinner to its ends where
    /// it's as wide as one is made, or a line.
    fn upper_lid(&self, lids: &Lids) -> UpperLid {
        let wide = self.outline_width;
        let (along, halves) = lids.upper_line(self.style, wide);
        let sides = banded(&along, &halves).filter(|sides| wide >= SATIN_LINE && wide_enough(sides));
        match sides {
            Some(sides) => {
                let satin = Stitch::Satin(SatinStitch::between_rails());
                let object = spooled(
                    Object::new(sides, satin, self.outline_thread.color),
                    &self.outline_thread,
                );
                UpperLid {
                    object,
                    cut: Some(under_line(&along, &halves)),
                }
            }
            None => {
                let path = Path {
                    subpaths: FIT.line(&along, false).into_iter().collect(),
                };
                let cut = (wide >= SATIN_LINE).then(|| under_line(&along, &vec![wide / 2.0; along.len()]));
                UpperLid {
                    object: line(path, wide, &self.outline_thread),
                    cut,
                }
            }
        }
    }

    /// A closed eye's parts, in its own frame: its lashes, hanging from
    /// the lid, and the lid over where they begin.
    fn closed(&self, made: &mut EyeMade) {
        let (a, b) = (self.width / 2.0, self.height / 2.0);
        let lid = dip(a, b, self.roundness);
        if self.lashes > 0 {
            match lashes(&lid, (0.14, 0.86), self.lashes, self.lash_length, 1.0) {
                Some(line) => {
                    let run = RunStitch {
                        length: Some(LINE_STITCH),
                        ..RunStitch::default()
                    };
                    let object = Object::new(
                        Path::polyline(&line, false),
                        Stitch::Run(run),
                        self.outline_thread.color,
                    );
                    made.parts
                        .push((EyePart::Lashes, spooled(object, &self.outline_thread)));
                }
                None => made.left_out.push(EyePart::Lashes),
            }
        }
        let wide = self.outline_width;
        // (Tapered, where it's as wide on the average as a satin is
        // made: or a line as wide all along.)
        let object = match tapered(&lid, wide).filter(|sides| wide >= SATIN_LINE && wide_enough(sides)) {
            Some(sides) => {
                let satin = Stitch::Satin(SatinStitch::between_rails());
                spooled(
                    Object::new(sides, satin, self.outline_thread.color),
                    &self.outline_thread,
                )
            }
            None => {
                let path = Path {
                    subpaths: FIT.line(&lid, false).into_iter().collect(),
                };
                line(path, wide, &self.outline_thread)
            }
        };
        made.parts.push((EyePart::Lid, object));
    }
}

/// Where something set by its middle, its size, how far it's turned and
/// whether it's turned over (an eye, a flower) comes to, where its own
/// frame (its middle at the origin, level, unflipped) is taken to the
/// cloth by `frame`: there, as many times wider and taller, turned and
/// flipped. (Leaned over, it's upright still: it has no lean.)
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Turned {
    pub at: Point,
    pub wider: f64,
    pub taller: f64,
    pub turn: f64,
    pub flip: bool,
    pub flop: bool,
}

impl Turned {
    /// From how it was turned and flipped before: of the two ways there
    /// are to say how it is, the one that turns it the less from that.
    /// None, where `frame` makes it nothing.
    pub fn by(frame: Transform, was_turned: f64, was_flipped: bool) -> Option<Turned> {
        let (across, down) = (frame.apply_vector(pt(1.0, 0.0)), frame.apply_vector(pt(0.0, 1.0)));
        let (wider, taller) = (across.length(), down.length());
        if !(wider.is_finite() && taller.is_finite()) || wider < 1e-9 || taller < 1e-9 {
            return None;
        }
        let turned = |flip: bool| {
            let level = if flip { -across } else { across };
            let turn = level.angle().to_degrees();
            let mut off = (turn - was_turned) % 360.0;
            if off > 180.0 {
                off -= 360.0;
            }
            if off < -180.0 {
                off += 360.0;
            }
            (off.abs(), turn)
        };
        let (kept, other) = (turned(was_flipped), turned(!was_flipped));
        let (flip, turn) = if other.0 + 1e-6 < kept.0 {
            (!was_flipped, other.1)
        } else {
            (was_flipped, kept.1)
        };
        let over = across.cross(down) < 0.0;
        // (A hair either side of a whole degree is the whole degree.)
        let whole = turn.round();
        let mut turn = if (turn - whole).abs() < 1e-7 { whole } else { turn };
        if turn <= -180.0 {
            turn += 360.0;
        }
        Some(Turned {
            at: frame.apply(Point::ZERO),
            wider,
            taller,
            turn,
            flip,
            flop: over != flip,
        })
    }
}

/// Eyes ready to pick: a style at a size, set as suits what it's an
/// eye of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EyePreset {
    TinyTeddyBear,
    ClassicTeddyBear,
    CuteBunny,
    BabyAnimal,
    GoldenRetriever,
    RealisticDog,
    FriendlyCartoon,
    PrincessEye,
    /// A person's brown eye (since 0.3.16).
    RealisticBrown,
    /// A person's blue eye, large, with its fibers and lashes above and
    /// under it (since 0.3.16).
    RealisticBlue,
    /// An anime girl's: violet, lashes above and under (since 0.3.16).
    MagicalGirl,
    /// An anime hero's: teal, wider than tall (since 0.3.16).
    AnimeHero,
    /// A tabby cat's: green to amber round a slit (since 0.3.16).
    TabbyCat,
    /// A snake's: golden to rust, almond, a thin slit (since 0.3.16).
    Snake,
    SleepingBaby,
    SleepingBunny,
}

impl EyePreset {
    pub const ALL: [EyePreset; 16] = [
        EyePreset::TinyTeddyBear,
        EyePreset::ClassicTeddyBear,
        EyePreset::CuteBunny,
        EyePreset::BabyAnimal,
        EyePreset::GoldenRetriever,
        EyePreset::RealisticDog,
        EyePreset::FriendlyCartoon,
        EyePreset::PrincessEye,
        EyePreset::RealisticBrown,
        EyePreset::RealisticBlue,
        EyePreset::MagicalGirl,
        EyePreset::AnimeHero,
        EyePreset::TabbyCat,
        EyePreset::Snake,
        EyePreset::SleepingBaby,
        EyePreset::SleepingBunny,
    ];

    /// What it goes by, where it's said in no other language.
    pub fn name(self) -> &'static str {
        match self {
            EyePreset::TinyTeddyBear => "Tiny Teddy Bear",
            EyePreset::ClassicTeddyBear => "Classic Teddy Bear",
            EyePreset::CuteBunny => "Cute Bunny",
            EyePreset::BabyAnimal => "Baby Animal",
            EyePreset::GoldenRetriever => "Golden Retriever",
            EyePreset::RealisticDog => "Realistic Dog",
            EyePreset::FriendlyCartoon => "Friendly Cartoon",
            EyePreset::PrincessEye => "Princess Eye",
            EyePreset::RealisticBrown => "Realistic Brown",
            EyePreset::RealisticBlue => "Realistic Blue",
            EyePreset::MagicalGirl => "Magical Girl",
            EyePreset::AnimeHero => "Anime Hero",
            EyePreset::TabbyCat => "Tabby Cat",
            EyePreset::Snake => "Snake",
            EyePreset::SleepingBaby => "Sleeping Baby",
            EyePreset::SleepingBunny => "Sleeping Bunny",
        }
    }

    pub fn style(self) -> EyeStyle {
        match self {
            EyePreset::TinyTeddyBear | EyePreset::ClassicTeddyBear | EyePreset::CuteBunny | EyePreset::BabyAnimal => {
                EyeStyle::Cute
            }
            EyePreset::GoldenRetriever | EyePreset::RealisticDog => EyeStyle::Animal,
            EyePreset::FriendlyCartoon | EyePreset::PrincessEye => EyeStyle::Cartoon,
            EyePreset::RealisticBrown | EyePreset::RealisticBlue => EyeStyle::Realistic,
            EyePreset::MagicalGirl | EyePreset::AnimeHero => EyeStyle::Anime,
            EyePreset::TabbyCat | EyePreset::Snake => EyeStyle::Cat,
            EyePreset::SleepingBaby | EyePreset::SleepingBunny => EyeStyle::Sleeping,
        }
    }

    /// How large it is, mm: across, and from lid to lid (a closed one:
    /// how far its lid dips).
    pub fn size(self) -> (f64, f64) {
        match self {
            EyePreset::TinyTeddyBear => (4.0, 5.0),
            EyePreset::ClassicTeddyBear => (6.0, 8.0),
            EyePreset::CuteBunny => (5.0, 7.0),
            EyePreset::BabyAnimal => (7.0, 9.0),
            EyePreset::GoldenRetriever => (12.0, 9.0),
            EyePreset::RealisticDog => (18.0, 13.0),
            EyePreset::FriendlyCartoon => (15.0, 20.0),
            EyePreset::PrincessEye => (12.0, 17.0),
            EyePreset::RealisticBrown => (30.0, 14.0),
            EyePreset::RealisticBlue => (40.0, 19.0),
            EyePreset::MagicalGirl => (15.0, 18.0),
            EyePreset::AnimeHero => (16.0, 13.0),
            EyePreset::TabbyCat => (13.0, 11.0),
            EyePreset::Snake => (16.0, 10.0),
            EyePreset::SleepingBaby => (16.0, 6.0),
            EyePreset::SleepingBunny => (8.0, 3.0),
        }
    }

    /// The eye it is, its middle `at`, at its own size.
    pub fn eye(self, at: Point) -> Eye {
        let (width, height) = self.size();
        let from = Eye {
            at,
            width,
            height,
            ..Eye::of(self.style())
        };
        self.on(&from)
    }

    /// An eye set as it: where `eye` is, as large and as turned, in the
    /// style and threads and with all else it has.
    pub fn on(self, eye: &Eye) -> Eye {
        let mut set = eye.styled(self.style());
        let lights = |set: &mut Eye, count: u32, first: f64, second: f64| {
            (set.highlights, set.highlight_size, set.highlight_2_size) = (count, first, second);
            set.highlight_thread = thread(0xFFFFFF);
        };
        match self {
            // A bear's and a bunny's: dark, in a warm black, with one
            // light, as large as there's room for at their size.
            EyePreset::TinyTeddyBear => {
                set.pupil_thread = thread(0x2B1D16);
                lights(&mut set, 1, 0.38, 0.15);
            }
            EyePreset::ClassicTeddyBear => {
                set.pupil_thread = thread(0x2B1D16);
                lights(&mut set, 1, 0.3, 0.15);
            }
            EyePreset::CuteBunny => {
                set.pupil_thread = thread(0x4A2C2A);
                lights(&mut set, 1, 0.32, 0.15);
            }
            EyePreset::BabyAnimal => {
                set.pupil_thread = thread(0x23180F);
                lights(&mut set, 1, 0.33, 0.15);
            }
            // A dog's: a brown iris from lid to lid, in a dark line.
            EyePreset::GoldenRetriever => {
                set.roundness = 0.7;
                (set.iris_thread, set.pupil_thread) = (thread(0x9B6A2F), thread(0x1F1F1F));
                (set.outline_thread, set.outline_width) = (thread(0x2E1E12), 1.2);
                lights(&mut set, 1, 0.28, 0.15);
            }
            EyePreset::RealisticDog => {
                set.roundness = 0.55;
                (set.iris_thread, set.pupil_thread) = (thread(0x5E3B1D), thread(0x141414));
                set.pupil_size = 0.5;
                (set.outline_thread, set.outline_width) = (thread(0x24170E), 1.4);
                lights(&mut set, 1, 0.3, 0.15);
            }
            // A cartoon's: a large iris in its white; a princess's with
            // lashes.
            EyePreset::FriendlyCartoon => {
                (set.iris_thread, set.pupil_thread) = (thread(0x3C7DD9), thread(0x1A1A1A));
                set.pupil_size = 0.5;
                (set.outline_thread, set.outline_width) = (thread(0x1F1F1F), 1.0);
                lights(&mut set, 2, 0.32, 0.15);
            }
            EyePreset::PrincessEye => {
                (set.iris_thread, set.pupil_thread) = (thread(0x7B4FB8), thread(0x1A1A1A));
                (set.iris_size, set.pupil_size) = (0.8, 0.5);
                (set.outline_thread, set.outline_width) = (thread(0x2B1B2E), 1.0);
                (set.lashes, set.lash_length) = (3, 2.5);
                lights(&mut set, 2, 0.34, 0.16);
            }
            // A person's: brown shaded out to a darker rim; blue, large
            // enough for its fibers, with lashes above and under.
            EyePreset::RealisticBrown => {
                (set.iris_thread, set.iris_thread_2) = (thread(0x7A4A22), thread(0x3E230F));
                set.pupil_thread = thread(0x120D0A);
                (set.outline_thread, set.outline_width) = (thread(0x2A1B12), 1.5);
                lights(&mut set, 1, 0.22, 0.15);
            }
            EyePreset::RealisticBlue => {
                (set.iris_thread, set.iris_thread_2) = (thread(0x7FB2DA), thread(0x2F5F8F));
                set.pupil_thread = thread(0x141414);
                set.fibers = true;
                (set.outline_thread, set.outline_width) = (thread(0x2A2420), 1.6);
                (set.lashes, set.lash_length) = (6, 2.6);
                (set.lower_lashes, set.lower_lash_count, set.lower_lash_length) = (true, 7, 2.8);
                lights(&mut set, 1, 0.2, 0.15);
            }
            // An anime girl's and hero's: shaded to a deep rim, two
            // lights; hers with lashes.
            EyePreset::MagicalGirl => {
                (set.iris_thread, set.iris_thread_2) = (thread(0xD58AE6), thread(0x5E2A8C));
                set.pupil_thread = thread(0x2A1036);
                (set.outline_thread, set.outline_width) = (thread(0x24142C), 1.8);
                (set.lashes, set.lash_length) = (3, 2.2);
                (set.lower_lashes, set.lower_lash_count, set.lower_lash_length) = (true, 3, 2.0);
                lights(&mut set, 2, 0.32, 0.18);
            }
            EyePreset::AnimeHero => {
                set.roundness = 0.55;
                (set.iris_thread, set.iris_thread_2) = (thread(0x4CC2B4), thread(0x15615A));
                set.pupil_thread = thread(0x0F2624);
                (set.outline_thread, set.outline_width) = (thread(0x18202A), 1.7);
                lights(&mut set, 2, 0.3, 0.16);
            }
            // A cat's and a snake's: round a slit.
            EyePreset::TabbyCat => {
                (set.iris_thread, set.iris_thread_2) = (thread(0xB5C93E), thread(0xE3A12F));
                (set.pupil_thread, set.pupil_size) = (thread(0x111111), 0.45);
                (set.outline_thread, set.outline_width) = (thread(0x1E1E1E), 1.0);
                lights(&mut set, 1, 0.28, 0.15);
            }
            EyePreset::Snake => {
                set.roundness = 0.3;
                (set.iris_thread, set.iris_thread_2) = (thread(0xE9B83A), thread(0xA4551A));
                (set.pupil_thread, set.pupil_size) = (thread(0x16120A), 0.3);
                (set.outline_thread, set.outline_width) = (thread(0x2B2410), 1.0);
                lights(&mut set, 1, 0.22, 0.15);
            }
            // Shut, in a soft dark line, with lashes.
            EyePreset::SleepingBaby => {
                set.roundness = 0.6;
                (set.outline_thread, set.outline_width) = (thread(0x4A3426), 1.4);
                (set.lashes, set.lash_length) = (5, 2.5);
            }
            EyePreset::SleepingBunny => {
                set.roundness = 0.7;
                (set.outline_thread, set.outline_width) = (thread(0x3B2A2A), 1.0);
                (set.lashes, set.lash_length) = (3, 1.6);
            }
        }
        set.sound()
    }

    /// The preset an eye is set as, where it's set as one: as large as
    /// it is, wherever it is.
    pub fn of(eye: &Eye) -> Option<EyePreset> {
        // (What its face says and its eyebrow are set over a preset, and
        // it's that preset still: since 0.3.17.)
        let bare = Eye {
            expression: None,
            expression_intensity: None,
            eyebrow: None,
            ..eye.clone()
        };
        EyePreset::ALL.into_iter().find(|preset| preset.on(&bare) == bare)
    }
}

/// A thread of a color, as `0xRRGGBB`.
fn thread(rgb: u32) -> Strand {
    Strand::of(Color::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8))
}

/// The edge of the opening an eye `2a` across and `2b` from lid to lid
/// has, about the origin: from its inner corner over the top to its
/// outer corner, and back under. Round, it's an ellipse; not at all
/// round, two bows that meet in a point at each corner.
fn rim(a: f64, b: f64, roundness: f64) -> Vec<Point> {
    let power = 2.0 - roundness;
    (0..RIM)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / RIM as f64;
            let rise = t.sin();
            pt(-a * t.cos(), -b * rise.signum() * rise.abs().powf(power))
        })
        .collect()
}

/// The line of a closed lid `2a` across that dips `2b`: from its inner
/// end down and up to its outer one.
fn dip(a: f64, b: f64, roundness: f64) -> Vec<Point> {
    let power = 2.0 - roundness;
    let steps = RIM / 2;
    (0..=steps)
        .map(|i| {
            let t = std::f64::consts::PI * i as f64 / steps as f64;
            pt(-a * t.cos(), -b + 2.0 * b * t.sin().powf(power))
        })
        .collect()
}

/// Where an open eye's iris and pupil are drawn in its own frame, and
/// how large, before anything's cut from them.
#[derive(Clone, Copy, Debug)]
struct Drawn {
    a: f64,
    b: f64,
    iris_at: Point,
    iris_radii: (f64, f64),
    pupil_at: Point,
    pupil_radii: (f64, f64),
}

impl Drawn {
    /// Where it looks from: its iris's middle, or with none its pupil's.
    fn looks_from(&self, iris: bool) -> Point {
        if iris { self.iris_at } else { self.pupil_at }
    }

    /// How far that goes from the middle, each way, as far as it looks.
    fn room(&self, iris: bool) -> (f64, f64) {
        let r = if iris { self.iris_radii } else { self.pupil_radii };
        ((self.a - r.0).max(0.25 * self.a), (self.b - r.1).max(0.25 * self.b))
    }
}

/// The lids of an eye of a style whose lids aren't alike (a person's,
/// an anime one, a cat's): how high its inner and outer corners are
/// (below its middle, down), and for each lid how far along it's
/// highest (its peak, 0 at the inner corner to 1 at the outer) and how
/// round it is (its power: 2 a point at each corner, 1 an ellipse).
#[derive(Clone, Copy, Debug)]
struct Lids {
    a: f64,
    b: f64,
    inner: f64,
    outer: f64,
    upper: (f64, f64),
    lower: (f64, f64),
    /// How an expression moves them (since 0.3.17).
    warp: Option<Warp>,
}

impl Lids {
    fn of(style: EyeStyle, a: f64, b: f64, roundness: f64) -> Option<Lids> {
        let power = 2.0 - roundness;
        let lids = |inner: f64, outer: f64, upper: (f64, f64), lower: (f64, f64)| Lids {
            a,
            b,
            inner: inner * b,
            outer: outer * b,
            upper,
            lower,
            warp: None,
        };
        match style {
            // A person's: its corners low, the outer higher; its upper lid
            // highest toward the inner corner, the lower lowest toward the
            // outer.
            EyeStyle::Realistic => Some(lids(0.145, 0.095, (0.42, power), (0.6, power))),
            // An anime one's: its upper lid squarer than the lower.
            EyeStyle::Anime => Some(lids(0.1, 0.1, (0.45, 0.5 * power), (0.55, power))),
            // A cat's: its outer corner raised.
            EyeStyle::Cat => Some(lids(0.08, -0.08, (0.5, power), (0.5, power))),
            _ => None,
        }
    }

    /// How high the corners are `u` of the way from the inner one.
    fn corner(&self, u: f64) -> f64 {
        self.inner + (self.outer - self.inner) * u
    }

    /// How far a lid rises from its corners `u` of the way along, as a
    /// share of the most it does.
    fn rise((peak, power): (f64, f64), u: f64) -> f64 {
        let skewed = u.clamp(0.0, 1.0).powf(0.5_f64.ln() / peak.ln());
        (2.0 * (skewed * (1.0 - skewed)).max(0.0).sqrt()).powf(power)
    }

    fn upper(&self, u: f64) -> Point {
        let corner = self.corner(u);
        let share = self.warp.map_or(1.0, |warp| warp.upper(u));
        pt(
            self.a * (2.0 * u - 1.0),
            corner - (self.b + corner) * Lids::rise(self.upper, u) * share,
        )
    }

    fn lower(&self, u: f64) -> Point {
        let corner = self.corner(u);
        let share = self.warp.map_or(1.0, |warp| warp.lower(u));
        pt(
            self.a * (2.0 * u - 1.0),
            corner + (self.b - corner) * Lids::rise(self.lower, u) * share,
        )
    }

    /// The opening's edge: as an eye's rim goes, from the inner corner
    /// over the top to the outer, and back under.
    fn rim(&self) -> Vec<Point> {
        (0..RIM)
            .map(|i| {
                let t = std::f64::consts::TAU * i as f64 / RIM as f64;
                let u = (1.0 - t.cos()) / 2.0;
                if i <= RIM / 2 { self.upper(u) } else { self.lower(u) }
            })
            .collect()
    }

    /// The upper lid's line, and how far it reaches either side of
    /// itself at each point: a person's along the lid from near one
    /// corner to near the other, widest a little past its middle; an
    /// anime one's heavier toward the outer corner and on past it in a
    /// flick, up and out.
    fn upper_line(&self, style: EyeStyle, wide: f64) -> (Vec<Point>, Vec<f64>) {
        const STEPS: usize = 64;
        let anime = style == EyeStyle::Anime;
        let (from, to, peak, taper) = if anime {
            (0.05, 0.86, 0.7, 0.3)
        } else {
            (0.03, 0.97, 0.55, 0.35)
        };
        let mut line: Vec<Point> = (0..=STEPS)
            .map(|i| self.upper(from + (to - from) * i as f64 / STEPS as f64))
            .collect();
        if anime {
            // (A curve from where it leaves the lid, bending up to its tip.)
            let start = line[STEPS];
            let tip = pt(1.2 * self.a, self.outer - 0.2 * self.b);
            let bend = pt(start.x + 0.6 * (tip.x - start.x), start.y + 0.25 * (tip.y - start.y));
            let on = |t: f64| start.lerp(bend, t).lerp(bend.lerp(tip, t), t);
            line.extend((1..=16).map(|i| on(f64::from(i) / 16.0)));
        }
        let measured = polyline::Measured::new(&line);
        let long = measured.length().max(1e-9);
        let skew = 0.5_f64.ln() / f64::ln(peak);
        let halves = (0..line.len())
            .map(|i| {
                let share = (measured.along(i) / long).clamp(0.0, 1.0);
                let swell = (std::f64::consts::PI * share.powf(skew)).sin().max(0.0).powf(0.7);
                wide * (taper + (1.0 - taper) * swell) / 2.0
            })
            .collect();
        (line, halves)
    }

    /// The crease over a person's upper lid, its line `wide`: along the
    /// lid from a little way out of its inner corner to near its outer,
    /// [`CREASE_CLEAR`] over the line's edge at its ends and higher over
    /// the middle of the lid, by a share of how high the eye is.
    fn crease(&self, style: EyeStyle, wide: f64) -> Vec<Point> {
        let (along, halves) = self.upper_line(style, wide);
        let measured = polyline::Measured::new(&along);
        let long = measured.length().max(1e-9);
        let (from, to) = CREASE_ALONG;
        (0..along.len())
            .filter_map(|i| {
                let share = measured.along(i) / long;
                let s = (share - from) / (to - from);
                if !(0.0..=1.0).contains(&s) {
                    return None;
                }
                let up = -measured.tangent(measured.along(i)).perp();
                let rise = (std::f64::consts::PI * s).sin().max(0.0).powf(0.8);
                Some(along[i] + up * (halves[i] + CREASE_CLEAR + CREASE_RISE * self.b * rise))
            })
            .collect()
    }

    /// The thin line under a person's eye, from near one corner to near
    /// the other; under an anime one's, toward its outer corner.
    fn lower_line(&self, style: EyeStyle) -> Vec<Point> {
        const STEPS: usize = 48;
        let (from, to) = if style == EyeStyle::Anime {
            (0.4, 0.94)
        } else {
            (0.06, 0.94)
        };
        (0..=STEPS)
            .map(|i| self.lower(from + (to - from) * i as f64 / STEPS as f64))
            .collect()
    }
}

/// A person's or an anime eye's upper lid as it's sewn, and what inside
/// the eye stops a little way under it, where it's a satin.
struct UpperLid {
    object: Object,
    cut: Option<Area>,
}

/// What's under a line `halves` wide either side of it at each point and
/// beyond it upward, less [`OVERLAP`]: what inside the eye is cut back
/// to, to reach a little way under it.
fn under_line(line: &[Point], halves: &[f64]) -> Area {
    let measured = polyline::Measured::new(line);
    let mut ring: Vec<Point> = Vec::with_capacity(2 * line.len());
    let away = |i: usize| -measured.tangent(measured.along(i)).perp();
    for i in 0..line.len() {
        ring.push(line[i] + away(i) * (halves[i] + 2.0));
    }
    for i in (0..line.len()).rev() {
        ring.push(line[i] - away(i) * (halves[i] - OVERLAP).max(0.0));
    }
    Area::from_rings(&[ring], FillRule::NonZero)
}

/// The two sides of a line `halves` wide either side of it at each
/// point. None, of no line.
fn banded(line: &[Point], halves: &[f64]) -> Option<Path> {
    let measured = polyline::Measured::new(line);
    if line.len() < 3 || measured.length() < 1e-6 {
        return None;
    }
    let side = |way: f64| -> Vec<Point> {
        (0..line.len())
            .map(|i| line[i] + measured.tangent(measured.along(i)).perp() * (way * halves[i]))
            .collect()
    };
    Some(Path {
        subpaths: vec![FIT.line(&side(1.0), false)?, FIT.line(&side(-1.0), false)?],
    })
}

/// What an upright slit about `at` covers, half as wide as `radii.0` and
/// half as tall as `radii.1`: two arcs that meet in a point top and
/// bottom.
fn slit(at: Point, (wide, tall): (f64, f64)) -> Area {
    let (wide, tall) = (wide.max(1e-3), tall.max(1e-3));
    // (Each side an arc of a circle through the slit's ends and the far
    // side of its middle.)
    let r = (tall * tall + wide * wide) / (2.0 * wide);
    let reach = (tall / r).clamp(-1.0, 1.0).asin();
    let steps = RIM / 2;
    let side = |way: f64| {
        (0..=steps).map(move |i| {
            let angle = -reach + 2.0 * reach * i as f64 / steps as f64;
            pt(at.x + way * (r * angle.cos() - (r - wide)), at.y + r * angle.sin())
        })
    };
    let mut ring: Vec<Point> = side(1.0).collect();
    ring.extend(side(-1.0).collect::<Vec<_>>().into_iter().rev().skip(1));
    ring.pop();
    Area::from_rings(&[ring], FillRule::NonZero)
}

/// What a level slit about `at` covers, half as long as `radii.0` and
/// half as thick as `radii.1`: a goat's, an upright slit laid on its
/// side (since 0.3.17), on the grain (see [`grained`]), so it's the same
/// on every system.
fn level_slit(at: Point, (long, thick): (f64, f64)) -> Area {
    let upright = slit(Point::ZERO, (thick, long));
    let rings: Vec<Vec<Point>> = (upright.rings())
        .map(|ring| ring.iter().map(|p| grained(pt(at.x + p.y, at.y + p.x))).collect())
        .collect();
    Area::from_rings(&rings, FillRule::NonZero)
}

/// What a bar about `at` covers, half as wide as `radii.0` and half as
/// tall as `radii.1`, its corners rounded by [`BAR_ROUND`] of its
/// smaller half (since 0.3.17), on the grain.
fn rounded_bar(at: Point, (wide, tall): (f64, f64)) -> Area {
    let (wide, tall) = (wide.max(1e-3), tall.max(1e-3));
    let r = BAR_ROUND * wide.min(tall);
    const EACH: usize = RIM / 4;
    let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
    let ring: Vec<Point> = (corners.iter().enumerate())
        .flat_map(|(nth, (sx, sy))| {
            let middle = pt(at.x + sx * (wide - r), at.y + sy * (tall - r));
            (0..=EACH).map(move |i| {
                let t = std::f64::consts::FRAC_PI_2 * (nth as f64 + i as f64 / EACH as f64);
                grained(pt(middle.x + r * t.cos(), middle.y + r * t.sin()))
            })
        })
        .collect();
    Area::from_rings(&[ring], FillRule::NonZero)
}

/// In how many steps a slit `long` mm from end to end is tried for where
/// its line is inside what it's in: one every twentieth of a millimetre,
/// and one more where that isn't a whole number of them. (As many as go
/// into it to a part in a thousand million is that many: a slit 5.4 mm
/// long is tried in 108, and so is one a hair longer, which until 0.3.17
/// was tried in 109, each a little shorter, its line ending 0.002 mm
/// further on.)
fn slit_steps(long: f64) -> usize {
    const STEP: f64 = 0.05;
    (((long / STEP) * (1.0 - 1e-9)).ceil() as usize).max(1)
}

/// A level slit too narrow for a satin, as a line along its middle, as
/// [`slit_line`] has an upright one: from near one end to near the other,
/// the longest stretch of that inside `within` by [`SLIT_IN`] (since
/// 0.3.17). None, where less than [`FEATURE`] of it is.
fn level_slit_line(at: Point, long: f64, within: &Area) -> Option<Path> {
    let inside = within.offset(-SLIT_IN);
    let steps = slit_steps(2.0 * long);
    let on = |i: usize| pt(at.x - long + 2.0 * long * i as f64 / steps as f64, at.y);
    let (mut longest, mut from): (Option<(usize, usize)>, Option<usize>) = (None, None);
    for i in 0..=steps + 1 {
        let shows = i <= steps && inside.contains(on(i));
        match (shows, from) {
            (true, None) => from = Some(i),
            (false, Some(first)) => {
                if longest.is_none_or(|(one, other)| i - 1 - first > other - one) {
                    longest = Some((first, i - 1));
                }
                from = None;
            }
            _ => {}
        }
    }
    let (left, right) = longest?;
    let (left, right) = (on(left), on(right));
    (left.distance(right) >= FEATURE).then(|| Path::polyline(&[left, right], false))
}

/// A slit too narrow for a satin, as a line down its middle: upright
/// through `at`, from near one of its ends to near the other, the
/// longest stretch of that inside `within` (what it's in, cut by the
/// lids where they cut it) by [`SLIT_IN`]. None, where less than
/// [`FEATURE`] of it is.
fn slit_line(at: Point, tall: f64, within: &Area) -> Option<Path> {
    let inside = within.offset(-SLIT_IN);
    let steps = slit_steps(2.0 * tall);
    let on = |i: usize| pt(at.x, at.y - tall + 2.0 * tall * i as f64 / steps as f64);
    let (mut longest, mut from): (Option<(usize, usize)>, Option<usize>) = (None, None);
    for i in 0..=steps + 1 {
        let shows = i <= steps && inside.contains(on(i));
        match (shows, from) {
            (true, None) => from = Some(i),
            (false, Some(first)) => {
                if longest.is_none_or(|(one, other)| i - 1 - first > other - one) {
                    longest = Some((first, i - 1));
                }
                from = None;
            }
            _ => {}
        }
    }
    let (top, bottom) = longest?;
    let (top, bottom) = (on(top), on(bottom));
    (top.distance(bottom) >= FEATURE).then(|| Path::polyline(&[top, bottom], false))
}

/// The line round an iris's rim, `wide` across, just inside its edge:
/// all round where it shows all round, or the arcs of it that are
/// `within` (where the lids cut the iris). None, where none of it is.
fn rim_line(at: Point, radii: (f64, f64), wide: f64, within: &Area) -> Option<Path> {
    let steps = 2 * RIM;
    let (rx, ry) = (radii.0 - wide / 2.0, radii.1 - wide / 2.0);
    if rx <= 0.0 || ry <= 0.0 {
        return None;
    }
    let ring: Vec<Point> = (0..steps)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / steps as f64;
            pt(at.x + rx * t.cos(), at.y + ry * t.sin())
        })
        .collect();
    arcs_within(&ring, within)
}

/// A closed line all round where it's all `within`, or the arcs of it
/// that are, each at least 2 mm long. None, where none of it is.
/// (A round and an arc of one are their own mirror images, and their
/// curves are cut where they're cut on every system: see
/// [`Fit::line_steady`]. Until 0.3.17 an arc that had to be cut in two
/// was cut near one of its ends or near the other as the last place of
/// its points' sines fell, and the handles of the rim's curves reached
/// a tenth of a millimetre and more another way from one system to
/// another.)
fn arcs_within(ring: &[Point], within: &Area) -> Option<Path> {
    const LEAST: f64 = 2.0;
    let steps = ring.len();
    let inside: Vec<bool> = ring.iter().map(|p| within.contains(*p)).collect();
    let Some(out) = inside.iter().position(|inside| !inside) else {
        return Some(Path {
            subpaths: FIT.line_steady(ring, true).into_iter().collect(),
        });
    };
    let mut arcs: Vec<Vec<Point>> = Vec::new();
    let mut arc: Vec<Point> = Vec::new();
    for k in 1..=steps {
        let i = (out + k) % steps;
        if inside[i] {
            arc.push(ring[i]);
        } else if !arc.is_empty() {
            arcs.push(std::mem::take(&mut arc));
        }
    }
    let subpaths: Vec<_> = (arcs.iter())
        .filter(|arc| arc.len() >= 3 && polyline::length(arc) >= LEAST)
        .filter_map(|arc| FIT.line_steady(arc, false))
        .collect();
    (!subpaths.is_empty()).then_some(Path { subpaths })
}

/// How far each of an iris's fibers is turned from where it would be
/// were they all as far apart, as a share of how far apart they are:
/// for them not to look ruled.
const FIBER_WOBBLE: [f64; 7] = [0.0, 0.31, -0.22, 0.12, -0.34, 0.24, -0.08];

/// An iris's fibers, as one line of thread: each out from under the
/// pupil toward the rim and back, and on to the next under the pupil
/// (where the pupil, sewn after, covers the thread between them). Each
/// reaches its own way toward the rim, stops short of `less` from it and
/// wherever the iris doesn't show, and is left out where less than
/// [`FIBER_LEAST`] of it would show. None, where none would.
fn fibers(
    at: Point,
    radii: (f64, f64),
    inner: f64,
    pupil: &Area,
    shows: &Area,
    less: f64,
    laid: &Laid,
) -> Option<Vec<Point>> {
    const STEP: f64 = 0.05;
    let halfway = (1.0 + inner) / 2.0 * (radii.0 + radii.1) / 2.0;
    let even = |apart: f64| (std::f64::consts::TAU * halfway / apart).round() as usize;
    let mut most = laid.most;
    if laid.edge_apart > 0.0 {
        // (No nearer at the pupil's edge than that, where they'd be
        // nearer one another than 0.3.16's are.)
        let edge = inner * (radii.0 + radii.1) / 2.0;
        let near = (std::f64::consts::TAU * edge / laid.edge_apart).floor() as usize;
        most = most.min(near.max(even(FIBER_APART)));
    }
    let count = even(laid.apart).clamp(12, most.max(12));
    let mut line: Vec<Point> = Vec::new();
    for nth in 0..count {
        // (As much of them as is asked, spread evenly round.)
        if (((nth + 1) as f64 * laid.kept).floor() - (nth as f64 * laid.kept).floor()) < 0.5 {
            continue;
        }
        let angle = std::f64::consts::TAU * (nth as f64 + laid.wobble[nth % laid.wobble.len()]) / count as f64;
        let way = pt(angle.cos(), angle.sin());
        let rim = 1.0 / ((way.x / radii.0).powi(2) + (way.y / radii.1).powi(2)).sqrt();
        // Where it leaves the pupil.
        let mut edge = 0.0;
        while edge < rim && pupil.contains(at + way * (edge + STEP)) {
            edge += STEP;
        }
        if edge <= FIBER_UNDER || edge >= rim {
            continue;
        }
        let reach = edge + laid.reach[nth % laid.reach.len()] * (rim - less - edge);
        let mut tip = edge;
        while tip + 2.0 * STEP <= reach && shows.contains(at + way * (tip + 2.0 * STEP)) {
            tip += 2.0 * STEP;
        }
        if tip - edge < FIBER_LEAST {
            continue;
        }
        let root = at + way * (edge - FIBER_UNDER);
        line.extend([root, at + way * tip, root]);
    }
    (line.len() >= 3).then_some(line)
}

/// How fibers out from under the pupil and back are laid: how far apart
/// round it halfway to the rim (mm) and how many at most; how far each
/// in turn reaches toward the rim, as a share of the way; how far each in
/// turn is turned from its even place, as a share of how far apart they
/// are; the share of them sewn; and how near one another they come at the
/// pupil's edge at the most, mm (none, nothing said of it).
struct Laid {
    apart: f64,
    most: usize,
    reach: [f64; 4],
    wobble: [f64; 7],
    kept: f64,
    edge_apart: f64,
}

impl Laid {
    /// 0.3.16's, as they were.
    const FIBERS: Laid = Laid {
        apart: FIBER_APART,
        most: 48,
        reach: FIBER_REACH,
        wobble: FIBER_WOBBLE,
        kept: 1.0,
        edge_apart: 0.0,
    };

    /// As a texture is set: 0.3.16's lengths and turns about their mean,
    /// as far from it as its variation is from theirs.
    fn of(texture: &IrisTexture) -> Laid {
        let unlike = texture.variation / FIBER_VARIATION;
        Laid {
            apart: texture.spacing,
            most: ((48.0 * FIBER_APART / texture.spacing).round() as usize).max(12),
            reach: FIBER_REACH.map(|reach| (texture.length + (reach - FIBER_REACH_MEAN) * unlike).clamp(0.05, 1.0)),
            wobble: FIBER_WOBBLE.map(|wobble| wobble * unlike),
            kept: texture.amount,
            edge_apart: FIBER_EDGE_APART,
        }
    }
}

/// An iris's texture as a Flow Run over `within` (the ring as it shows,
/// clear of the pupil), its strokes out from `at`: long and alike for
/// natural fibres, turned about it for a spiral, short and unlike for
/// irregular ones; in `thread`. None, where there's no room for any.
fn flowed(
    within: &Area,
    at: Point,
    ring_wide: f64,
    pattern: IrisPattern,
    texture: &IrisTexture,
    thread: &Strand,
) -> Option<Object> {
    // Where it's too narrow for one stroke to be sewn across to the next,
    // or a piece of it too small for more than one or two, it's left
    // out: a stroke alone there, in a pocket between a light and the
    // pupil, was a run too short.
    let opened = within.offset(-FLOW_NECK).offset(FLOW_NECK);
    let within = Area {
        polygons: (opened.polygons.into_iter())
            .filter(|piece| piece.area() >= FLOW_LEAST)
            .collect(),
    };
    // (On the grain, so it's the same on every system.)
    let rings: Vec<Vec<Point>> = (within.rings())
        .map(|ring| ring.iter().map(|p| grained(*p)).collect())
        .collect();
    let within = Area::from_rings(&rings, FillRule::EvenOdd);
    if within.area() < FLOW_LEAST {
        return None;
    }
    let irregular = pattern == IrisPattern::IrregularFibres;
    let unlike = texture.variation * 100.0;
    let flow = FlowStitch {
        pattern: FlowPattern::Radial,
        stroke: Some((texture.length * ring_wide).max(FLOW_STROKE_LEAST)),
        stroke_variation: Some(unlike),
        // (Less of it, farther apart, up to as far as is sewn across, and
        // never farther.)
        spacing: Some(
            texture.spacing.min(FLOW_SPARSE) + (FLOW_SPARSE - texture.spacing).max(0.0) * (1.0 - texture.amount),
        ),
        spacing_variation: Some(unlike / 2.0),
        angle_variation: Some((if irregular { 25.0 } else { 8.0 }) * texture.variation),
        curvature: Some(if irregular { 30.0 } else { 10.0 }),
        curvature_variation: Some(unlike),
        jitter: Some((if irregular { 100.0 } else { 30.0 }) * texture.variation.max(0.1)),
        padding: Some(0.0),
        length: Some(LINE_STITCH),
        shortest: Some(FLOW_SHORTEST),
        connection: FlowJoin::Connected,
        jump: Some(FLOW_JUMP),
        centre: Some(grained(at)),
        turn: if pattern == IrisPattern::Spiral {
            texture.turn
        } else {
            0.0
        },
        ..FlowStitch::default()
    };
    let made = crate::stitch::flow::flow(&within, &flow.params());
    if made.pieces.is_empty() {
        return None;
    }
    let mut object = Object::new(FIT.outline(&within), Stitch::Flow(flow), thread.color);
    object.fill_rule = FillRule::EvenOdd;
    Some(spooled(object, thread))
}

/// The white of an eye whose expression moves its lids (since 0.3.17):
/// a piece of it too narrow for a part, or for anything but a fill too
/// narrow, is left out, and so is the dust going in and out again leaves;
/// and where what's left would be a fill too narrow all the same, its
/// smallest pieces, as many as that takes. Sewn, they were runs too short
/// or fills too narrow.
fn expressed_white(mut white: Area, thread: &Strand) -> Area {
    let alone = |piece: &crate::geom::Polygon| Area {
        polygons: vec![piece.clone()],
    };
    white.polygons.retain(|piece| {
        piece.area() >= WHITE_LEAST
            && thick(&alone(piece), FEATURE)
            && cover(&alone(piece), thread, 0.0).is_some_and(|piece| !narrow_fill(&piece))
    });
    for piece in &mut white.polygons {
        piece
            .holes
            .retain(|hole| polyline::signed_area(hole).abs() >= WHITE_LEAST);
    }
    while white.polygons.len() > 1 && cover(&white, thread, 0.0).is_some_and(|white| narrow_fill(&white)) {
        let least = (0..white.polygons.len())
            .min_by(|i, j| white.polygons[*i].area().total_cmp(&white.polygons[*j].area()))
            .unwrap_or(0);
        white.polygons.remove(least);
    }
    white
}

/// How far a rim's lids are from a pupil about `at` (`radii`, a bar's
/// half width and height where `bar`, else an ellipse's), mm: the least
/// of how far the upper lid is over its top and the lower under its
/// bottom, straight up and down, where they're over and under it.
/// (Negative where a lid cuts it.)
fn clear_of_pupil(rim: &[Point], at: Point, radii: (f64, f64), bar: bool) -> f64 {
    const LOOKS: usize = 24;
    let (upper, lower) = (&rim[..=RIM / 2], &rim[RIM / 2..]);
    let at_x = |line: &[Point], x: f64| -> Option<f64> {
        (line.windows(2)).find_map(|pair| {
            let (p, q) = (pair[0], pair[1]);
            let (least, most) = (p.x.min(q.x), p.x.max(q.x));
            (x >= least && x <= most && most - least > 1e-9).then(|| p.y + (q.y - p.y) * (x - p.x) / (q.x - p.x))
        })
    };
    (1..LOOKS)
        .flat_map(|i| {
            let t = i as f64 / LOOKS as f64;
            let (x, half) = if bar {
                (at.x + radii.0 * (2.0 * t - 1.0), radii.1)
            } else {
                let angle = std::f64::consts::PI * t;
                (at.x + radii.0 * angle.cos(), radii.1 * angle.sin())
            };
            let over = at_x(upper, x).map(|lid| at.y - half - lid);
            let under = at_x(lower, x).map(|lid| lid - (at.y + half));
            [over, under]
        })
        .flatten()
        .fold(f64::INFINITY, f64::min)
}

/// The shadow under an upper lid (`upper`, from the inner corner over
/// the top to the outer; `lower`, from the outer corner under to the
/// inner): strokes from the lid down toward the lower, [`LID_SHADE_APART`]
/// apart along it, from a little way in from each corner, reaching
/// [`LID_SHADE_DEPTH`] of the way across, long and short by turns, as one
/// line, each down and back up and on along the lid to the next. On the
/// grain. None, where it's too small for [`LID_SHADE_LEAST`] of them.
fn lid_shade(upper: &[Point], lower: &[Point], iris: Option<(Point, (f64, f64))>) -> Option<Vec<Point>> {
    // (How far a point is from the iris's edge, near enough: the iris's
    // edge where it meets the lid is the lid's line, the iris's ends and
    // the white's under it, as much as a square millimetre takes.)
    let off_edge = |p: Point| -> f64 {
        let Some((at, (rx, ry))) = iris else {
            return f64::INFINITY;
        };
        let (x, y) = (p.x - at.x, p.y - at.y);
        let level = (x / rx).powi(2) + (y / ry).powi(2) - 1.0;
        let slope = 2.0 * ((x / (rx * rx)).powi(2) + (y / (ry * ry)).powi(2)).sqrt();
        level.abs() / slope.max(1e-9)
    };
    let lid = polyline::Measured::new(upper);
    let long = lid.length();
    let (from, to) = LID_SHADE_ALONG;
    let count = ((long * (to - from) / LID_SHADE_APART).floor() as usize).max(1);
    if count < LID_SHADE_LEAST {
        return None;
    }
    // (Across the opening, straight down from the lid to the lower.)
    let under = |x: f64| -> Option<f64> {
        (lower.windows(2)).find_map(|pair| {
            let (p, q) = (pair[0], pair[1]);
            let (least, most) = (p.x.min(q.x), p.x.max(q.x));
            (x >= least && x <= most && most - least > 1e-9).then(|| p.y + (q.y - p.y) * (x - p.x) / (q.x - p.x))
        })
    };
    let mut line: Vec<Point> = Vec::new();
    for nth in 0..=count {
        let along = long * (from + (to - from) * nth as f64 / count as f64);
        let root = lid.at(along);
        let Some(floor) = under(root.x) else { continue };
        let across = floor - root.y;
        if across <= 0.0 {
            continue;
        }
        let reach = across * LID_SHADE_DEPTH * if nth % 2 == 0 { 1.0 } else { LID_SHADE_SHORT };
        let under = LID_SHADE_UNDER.min(reach / 2.0);
        let root = grained(pt(root.x, root.y + under));
        let tip = grained(pt(root.x, root.y - under + reach.min(LID_SHADE_MOST)));
        let along_it = (0..=LID_SHADE_LOOKS).map(|step| root.lerp(tip, step as f64 / LID_SHADE_LOOKS as f64));
        if along_it.map(off_edge).fold(f64::INFINITY, f64::min) < LID_SHADE_CLEAR {
            continue;
        }
        line.extend([root, tip]);
    }
    (line.len() >= 2 * LID_SHADE_LEAST).then_some(line)
}

/// Whether an object is a fill too narrow or too small to sew cleanly:
/// what the checks would say of it.
fn narrow_fill(object: &Object) -> bool {
    if !matches!(object.stitch, Stitch::Fill(_)) {
        return false;
    }
    let bounds = object.bounds();
    if bounds.width().min(bounds.height()) < crate::checks::SMALLEST_FILL {
        return true;
    }
    let found = columns(&object.area());
    !found.rails.is_empty() && found.widest < crate::checks::NARROW_FILL
}

/// How narrow a piece of a fill cut under a light may be, either side of
/// its middle, mm, and how much of the fill all such pieces may be, mm²:
/// a narrower piece is a row or two, in stitches too short to sew cleanly
/// (since 0.3.17).
const SLIVER: f64 = 0.5;
const SLIVERS: f64 = 0.5;

/// Whether an area has no more than [`SLIVERS`] of it in pieces narrower
/// than twice [`SLIVER`].
fn unsplintered(area: &Area) -> bool {
    let core = area.offset(-SLIVER).offset(SLIVER);
    area.difference(&core).area() < SLIVERS
}

/// How far inside a light's edge its underlay keeps, mm, where something
/// was cut away under it: by its edge it's over what's round it, which
/// holds it (since 0.3.17).
const LIGHT_UNDERLAY_INSET: f64 = 1.0;

/// How far clear of the opening's edge a light stays where an expression
/// brings a lid near it, mm (since 0.3.17).
const LIGHT_CLEAR: f64 = 1.2;

/// Where a light of radius r about `middle` goes where an expression
/// moves the lids: where it is, if it's [`LIGHT_CLEAR`] inside the
/// opening all round, else as little of the way toward `toward` as
/// leaves it so, on the grain; where none does, where it is.
fn clear_of_edge(middle: Point, r: f64, toward: Point, opening: &Area) -> Point {
    const STEPS: usize = 24;
    let clear = |at: Point| {
        let reach = r + LIGHT_CLEAR;
        round(at, (reach, reach)).difference(opening).area() < 1e-6
    };
    if clear(middle) {
        return middle;
    }
    (1..=STEPS)
        .map(|step| grained(middle.lerp(toward, step as f64 / STEPS as f64)))
        .find(|at| clear(*at))
        .unwrap_or(middle)
}

/// How near a bar's edge a light of radius r about its middle
/// may come from outside it and stay where it is, in radii, and how far
/// over its edge one nearer is drawn, its middle that far from the edge
/// (since 0.3.17).
const LIGHT_NEAR: f64 = 1.6;
const LIGHT_ONTO: f64 = 0.7;

/// Where a light of radius r about `middle` goes beside a pupil: drawn
/// onto its edge, its middle [`LIGHT_ONTO`] radii outside it, where it
/// would come nearer than [`LIGHT_NEAR`] radii without reaching over it
/// so far; left where it is otherwise.
fn onto_edge(middle: Point, r: f64, pupil: &Area) -> Point {
    if pupil.contains(middle) {
        return middle;
    }
    let near = (pupil.rings())
        .filter_map(|ring| polyline::nearest(&polyline::closed(ring), middle))
        .min_by(|one, other| one.distance.total_cmp(&other.distance));
    match near {
        Some(near) if near.distance > LIGHT_ONTO * r && near.distance < LIGHT_NEAR * r => {
            middle.lerp(near.point, (near.distance - LIGHT_ONTO * r) / near.distance)
        }
        _ => middle,
    }
}

/// A line of thread as a running stitch sewn once, as lashes are.
fn run_of(line: &[Point], thread: &Strand) -> Object {
    let run = RunStitch {
        length: Some(LINE_STITCH),
        ..RunStitch::default()
    };
    spooled(
        Object::new(Path::polyline(line, false), Stitch::Run(run), thread.color),
        thread,
    )
}

/// A color `share` of the way from one to the other.
fn mixed(from: Color, to: Color, share: f64) -> Color {
    let mix = |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * share).round() as u8;
    Color::rgb(mix(from.r, to.r), mix(from.g, to.g), mix(from.b, to.b))
}

/// A shade of a color that shows on it: lighter, of a dark one; darker,
/// of a light one.
fn shade_of(color: Color) -> Color {
    let light = 0.299 * f64::from(color.r) + 0.587 * f64::from(color.g) + 0.114 * f64::from(color.b);
    if light < 110.0 {
        mixed(color, Color::rgb(0xFF, 0xFF, 0xFF), 0.45)
    } else {
        mixed(color, Color::rgb(0, 0, 0), 0.4)
    }
}

/// The opening's edge as a drawn line: in curves, its corners kept.
fn edge(rim: &[Point], roundness: f64) -> Path {
    if roundness >= 1.0 - 1e-9 {
        let bounds = polyline::bounds(rim);
        return Path::ellipse(bounds.center(), bounds.width() / 2.0, bounds.height() / 2.0);
    }
    Path {
        subpaths: FIT.line(rim, true).into_iter().collect(),
    }
}

/// What an ellipse about `at` covers.
fn round(at: Point, radii: (f64, f64)) -> Area {
    let ring: Vec<Point> = (0..RIM)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / RIM as f64;
            pt(at.x + radii.0 * t.cos(), at.y + radii.1 * t.sin())
        })
        .collect();
    Area::from_rings(&[ring], FillRule::NonZero)
}

/// What's within an ellipse about `at` whose edge is toothed, `teeth`
/// times round from its outer side: out of the ellipse by
/// [`TOOTH_DEEP`] and in by as much, by turns, in straight slopes from
/// one to the other. (A satin's stitches end along a slope one after
/// another, each a little longer or shorter than the one before; an
/// edge going straight out and in would gather several of them on the
/// same place, too densely.) The edge where two bands of a shaded iris
/// meet (since 0.3.16), on the grain (see [`grained`]), so it's the
/// same on every system. Under a light (each round in `calm`, its middle
/// and how far it reaches) and a little way round it, it's the ellipse's
/// own edge, the teeth growing to their depth over [`CALM_FADE`] from
/// there: the light covers the edge, and teeth under it would be sewn
/// more densely than a light can be sewn over.
fn toothed(at: Point, radii: (f64, f64), teeth: usize, calm: &[(Point, f64)]) -> Area {
    const EACH: usize = 8;
    let steps = teeth * EACH;
    let ring: Vec<Point> = (0..steps)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / steps as f64;
            let (cos, sin) = (t.cos(), t.sin());
            let out = pt(cos / radii.0, sin / radii.1).normalized();
            // (Out, back and in, a quarter of the way at a time.)
            let quarter = (4 * (i % EACH)) as f64 / EACH as f64;
            let reach = match quarter {
                q if q < 1.0 => q,
                q if q < 3.0 => 2.0 - q,
                q => q - 4.0,
            };
            let on = pt(at.x + radii.0 * cos, at.y + radii.1 * sin);
            let away = (calm.iter()).fold(f64::INFINITY, |least, (middle, r)| least.min(on.distance(*middle) - r));
            let depth = TOOTH_DEEP * ((away - CALM_NEAR) / CALM_FADE).clamp(0.0, 1.0);
            grained(on + out * (depth * reach))
        })
        .collect();
    Area::from_rings(&[ring], FillRule::NonZero)
}

/// Whether two objects are sewn alike: in the same stitch, and a satin
/// in the same kind of column.
fn sewn_alike(one: &Object, other: &Object) -> bool {
    match (&one.stitch, &other.stitch) {
        (Stitch::Satin(one), Stitch::Satin(other)) => one.column == other.column,
        (one, other) => std::mem::discriminant(one) == std::mem::discriminant(other),
    }
}

/// Whether an area is `across` mm wide anywhere: whether there's room
/// in it for a part that wide.
pub(super) fn thick(area: &Area, across: f64) -> bool {
    !area.is_empty() && area.offset(-across / 2.0).area() > 1e-4
}

pub(super) fn spooled(mut object: Object, thread: &Strand) -> Object {
    object.spool.clone_from(&thread.spool);
    object
}

/// An area as an object that covers it, sewn as suits how wide it is:
/// a satin between its two sides where it's one piece no wider than a
/// satin's stitch is long, a satin round it where it's a ring no wider
/// than that, and otherwise a fill with its rows at `angle`; and a
/// round piece larger than a round satin is made, a fill. None, of no
/// area.
pub(super) fn cover(area: &Area, thread: &Strand, angle: f64) -> Option<Object> {
    if area.is_empty() {
        return None;
    }
    let solid = round_and_large(area) && area.polygons.iter().all(|piece| piece.holes.is_empty());
    // (A satin round a ring is spaced along its middle, since 0.3.17:
    // spaced along its outside, its stitches would crowd on its inside,
    // which is shorter, and too densely where a light is sewn over it.)
    let sides = (!solid)
        .then(|| (between(area).map(|sides| (sides, false))).or_else(|| around(area).map(|sides| (sides, true))))
        .flatten();
    let sides = sides.filter(|(sides, _)| wide_enough(sides));
    if let Some((sides, ring)) = sides {
        let mut satin = SatinStitch::between_rails();
        satin.even = ring;
        let object = Object::new(sides, Stitch::Satin(satin), thread.color);
        return Some(spooled(object, thread));
    }
    let mut object = fill_of(area, thread, angle);
    // Narrow all over, in pieces no pair of sides goes along (a white
    // cut by its iris into two crescents, say): satin along the
    // strokes the engine finds in it, where they're all wide enough.
    let found = columns(&object.area());
    let strokes = !solid && !found.rails.is_empty() && found.widest <= SATIN_MOST;
    if strokes && found.rails.iter().all(|rails| rails.mean_width() >= NARROWEST) {
        object.stitch = Stitch::Satin(SatinStitch::auto());
    }
    Some(spooled(object, thread))
}

/// An area as a fill with its rows at `angle`.
fn fill_of(area: &Area, thread: &Strand, angle: f64) -> Object {
    let fill = FillStitch {
        angle,
        ..FillStitch::default()
    };
    let mut object = Object::new(FIT.outline(area), Stitch::Fill(fill), thread.color);
    object.fill_rule = FillRule::EvenOdd;
    spooled(object, thread)
}

/// A fill a light is sewn over, stopped where what's sewn over it next
/// begins, under the light (`lit`), and not reaching under it there: the
/// light covers the seam, and three layers would be too dense (since
/// 0.3.17; a shaded iris's bands since 0.3.16). Where that would leave it
/// too narrow a fill, and anything but a fill, as it is.
fn stopped_under(
    object: Object,
    left: &Area,
    (over, satin): (Option<&Area>, bool),
    lit: &Area,
    thread: &Strand,
    angle: f64,
) -> Object {
    let Some(over) = over.filter(|_| !lit.is_empty()) else {
        return object;
    };
    if !matches!(object.stitch, Stitch::Fill(_)) {
        if !satin {
            return object;
        }
        let even = matches!(&object.stitch, Stitch::Satin(satin) if satin.even);
        return match cover(&left.difference(&over.intersection(lit)), thread, angle) {
            Some(mut ring) if sewn_alike(&ring, &object) => {
                if let Stitch::Satin(satin) = &mut ring.stitch {
                    satin.even |= even;
                }
                ring
            }
            _ => object,
        };
    }
    let fill = fill_of(&left.difference(&over.intersection(lit)), thread, angle);
    if narrow_fill(&fill) { object } else { fill }
}

/// Whether a satin between two sides is as wide as a satin is made,
/// on the average along it.
pub(super) fn wide_enough(sides: &Path) -> bool {
    let flat = sides.flatten(crate::geom::FLATTEN_TOLERANCE);
    let [a, b] = &flat[..] else {
        return false;
    };
    Rails::from_pair(&a.points, &b.points, a.closed && b.closed).is_some_and(|rails| rails.mean_width() >= NARROWEST)
}

/// Whether an area is a round one too large for satin: about as long
/// as it's wide, and wider than [`ROUND_SATIN_MOST`].
fn round_and_large(area: &Area) -> bool {
    let bounds = area.bounds();
    let (long, across) = (bounds.width().max(bounds.height()), bounds.width().min(bounds.height()));
    across > ROUND_SATIN_MOST && long < LONG * across
}

/// The two sides of an area that's one piece with no hole, where it's
/// narrow enough for satin: from one end of its longer way to the
/// other, either side of it. None, where it isn't such a piece, or a
/// side turns back on itself.
fn between(area: &Area) -> Option<Path> {
    let [piece] = &area.polygons[..] else {
        return None;
    };
    if !piece.holes.is_empty() || piece.outer.len() < 4 {
        return None;
    }
    let ring = &piece.outer;
    let bounds = polyline::bounds(ring);
    let level = bounds.width() >= bounds.height();
    let across = if level { bounds.height() } else { bounds.width() };
    if across > SATIN_MOST {
        return None;
    }
    let along = |p: &Point| if level { p.x } else { p.y };
    let n = ring.len();
    let first = (0..n).min_by(|&i, &j| along(&ring[i]).total_cmp(&along(&ring[j])))?;
    let last = (0..n).max_by(|&i, &j| along(&ring[i]).total_cmp(&along(&ring[j])))?;
    let side = |step: usize| {
        let mut side = vec![ring[first]];
        let mut at = first;
        while at != last {
            at = (at + step) % n;
            side.push(ring[at]);
        }
        side
    };
    let (one, other) = (side(1), side(n - 1));
    let onward = |side: &[Point]| side.windows(2).all(|pair| along(&pair[1]) >= along(&pair[0]) - 1e-9);
    if one.len() < 3 || other.len() < 3 || !onward(&one) || !onward(&other) {
        return None;
    }
    Some(Path {
        subpaths: vec![FIT.line(&one, false)?, FIT.line(&other, false)?],
    })
}

/// The two sides of an area that's a ring, where it's narrow enough
/// all the way round for satin (and nowhere too narrow to be sewn):
/// its outer edge and its inner. None, of anything else.
fn around(area: &Area) -> Option<Path> {
    let [piece] = &area.polygons[..] else {
        return None;
    };
    let [hole] = &piece.holes[..] else {
        return None;
    };
    let closed = |ring: &[Point]| polyline::closed(ring);
    let (outer, inner) = (closed(&piece.outer), closed(hole));
    let apart = |from: &[Point], to: &[Point]| {
        let far = from
            .iter()
            .filter_map(|p| polyline::nearest(to, *p).map(|near| near.distance));
        far.fold((f64::INFINITY, 0.0_f64), |(least, most), d| (least.min(d), most.max(d)))
    };
    let (in_least, in_most) = apart(&inner, &outer);
    let (_, out_most) = apart(&outer, &inner);
    if in_least < FEATURE || in_most.max(out_most) > SATIN_MOST {
        return None;
    }
    Some(Path {
        subpaths: vec![FIT.line(&piece.outer, true)?, FIT.line(hole, true)?],
    })
}

/// A line of the eye's as an object: a satin of its width where it's
/// wide enough for one; a running stitch three times over where it's
/// narrower; and sewn once where it's a hair.
pub(super) fn line(path: Path, wide: f64, thread: &Strand) -> Object {
    let stitch = if wide >= SATIN_LINE {
        Stitch::Satin(SatinStitch::of_width(wide))
    } else {
        Stitch::Run(RunStitch {
            length: Some(LINE_STITCH),
            bean: if wide >= TRIPLE_FROM { 3 } else { 1 },
            ..RunStitch::default()
        })
    };
    spooled(Object::new(path, stitch, thread.color), thread)
}

/// The two sides of a closed lid `wide` mm at its middle, thinner to
/// its ends. None, of no line.
fn tapered(lid: &[Point], wide: f64) -> Option<Path> {
    let line = polyline::Measured::new(lid);
    let long = line.length();
    if lid.len() < 3 || long < 1e-6 {
        return None;
    }
    let side = |way: f64| -> Vec<Point> {
        (0..lid.len())
            .map(|i| {
                let along = line.along(i);
                let swell = (std::f64::consts::PI * along / long).sin().max(0.0).powf(0.7);
                let half = wide * (TAPER + (1.0 - TAPER) * swell) / 2.0;
                lid[i] + line.tangent(along).perp() * (way * half)
            })
            .collect()
    };
    Some(Path {
        subpaths: vec![FIT.line(&side(1.0), false)?, FIT.line(&side(-1.0), false)?],
    })
}

/// Lashes along a lid, as one line of thread: out along each lash and
/// back, and along the lid from one to the next. They stand between
/// two places of the lid (shares of its length), as many as are asked
/// or as there's room for, leaning the way the lid goes and bowed;
/// `side`: which side of the lid they grow from, 1 its right as it
/// goes. None, where there's room for none.
fn lashes(lid: &[Point], between: (f64, f64), count: u32, long: f64, side: f64) -> Option<Vec<Point>> {
    let line = polyline::Measured::new(lid);
    let (from, to) = (line.length() * between.0, line.length() * between.1);
    if long < LASH_LEAST || to - from < 1e-6 {
        return None;
    }
    let room = ((to - from) / LASH_APART).floor() as u32 + 1;
    let count = count.min(room);
    if count == 0 {
        return None;
    }
    let root = |nth: u32| match count {
        1 => (from + to) / 2.0,
        _ => from + (to - from) * f64::from(nth) / f64::from(count - 1),
    };
    let mut out: Vec<Point> = Vec::new();
    for nth in 0..count {
        let at = root(nth);
        if nth > 0 {
            // (Along the lid from the lash before.)
            out.extend(line.slice(root(nth - 1), at).into_iter().skip(1));
        } else {
            out.push(line.at(at));
        }
        // The way the lid goes there, from a hair before the root to a
        // hair after it: where the root is on a bend of the lid's line
        // (a sleeping eye's middle one is), the two stretches each side
        // of it alike, and not the one its place's last figure falls in,
        // which isn't the same on every system; elsewhere the stretch
        // it's on, as before.
        let way = (line.at(at + LASH_WAY) - line.at(at - LASH_WAY)).normalized();
        let way = if way == Point::ZERO { line.tangent(at) } else { way };
        let base = line.at(at);
        let outward = way.perp() * side;
        // The middle ones longest; each leans on the way the lid goes.
        let swell = (std::f64::consts::PI * (f64::from(nth) + 0.5) / f64::from(count)).sin();
        let reach = long * (0.75 + 0.25 * swell);
        let tip = base + (outward * 0.87 + way * 0.5).normalized() * reach;
        let bow = base + outward * (reach * 0.55);
        let on = |t: f64| base.lerp(bow, t).lerp(bow.lerp(tip, t), t);
        let lash = [on(1.0 / 3.0), on(2.0 / 3.0), tip];
        out.extend(lash);
        out.extend([lash[1], lash[0], base]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Rect, Segment};
    use crate::model::{Design, SatinColumn};
    use crate::{checks, plan};

    fn eye(style: EyeStyle, width: f64, height: f64) -> Eye {
        Eye::in_box(style, pt(3.0, -2.0), width, height)
    }

    fn fill(object: &Object) -> bool {
        matches!(object.stitch, Stitch::Fill(_))
    }

    fn satin(object: &Object, column: SatinColumn) -> bool {
        matches!(&object.stitch, Stitch::Satin(satin) if satin.column == column)
    }

    fn beans(object: &Object) -> Option<u32> {
        match &object.stitch {
            Stitch::Run(run) => Some(run.bean),
            _ => None,
        }
    }

    /// What an eye's part covers.
    fn covered(made: &EyeMade, part: EyePart) -> Area {
        made.part(part)
            .and_then(Object::covered)
            .expect("a part that covers cloth")
    }

    fn opening(eye: &Eye) -> Area {
        Area::from_path(&eye.opening(), FillRule::NonZero, 0.01)
    }

    #[test]
    fn each_style_makes_its_own_parts_in_the_order_theyre_sewn() {
        // Cute: dark, with its two lights.
        let cute = eye(EyeStyle::Cute, 12.0, 10.0);
        let made = cute.made();
        assert_eq!(made.keys(), ["pupil", "highlight", "highlight_2"]);
        assert!(made.left_out.is_empty());
        assert_eq!(made.part(EyePart::Pupil).unwrap().thread, cute.pupil_thread.color);
        assert_eq!(
            made.part(EyePart::Highlight).unwrap().thread,
            cute.highlight_thread.color
        );
        // (The dark is the whole opening, with the first light, 3
        // across, cut out of it and sewn there.)
        let whole = opening(&cute);
        let dark = covered(&made, EyePart::Pupil);
        let lit = dark.union(&covered(&made, EyePart::Highlight));
        assert!(
            (lit.area() - whole.area()).abs() < 0.5,
            "{} {}",
            lit.area(),
            whole.area()
        );
        assert!(dark.area() < whole.area() - 3.0);

        // Animal: an iris from lid to lid round its pupil, in a line.
        let animal = eye(EyeStyle::Animal, 12.0, 9.0);
        let made = animal.made();
        assert_eq!(made.keys(), ["iris", "pupil", "outline", "highlight", "highlight_2"]);
        assert_eq!(made.part(EyePart::Iris).unwrap().thread, animal.iris_thread.color);
        assert_eq!(made.part(EyePart::Outline).unwrap().thread, animal.outline_thread.color);

        // Cartoon: its white under all of it.
        let cartoon = eye(EyeStyle::Cartoon, 12.0, 16.0);
        let made = cartoon.made();
        assert_eq!(
            made.keys(),
            ["sclera", "iris", "pupil", "outline", "highlight", "highlight_2"]
        );
        assert_eq!(made.part(EyePart::Sclera).unwrap().thread, cartoon.sclera_thread.color);

        // Sleeping: its lashes and its lid, and nothing of an open eye,
        // whatever is asked of it.
        let mut asleep = eye(EyeStyle::Sleeping, 12.0, 4.0);
        assert_eq!(asleep.made().keys(), ["lashes", "lid"]);
        (asleep.sclera, asleep.iris, asleep.pupil, asleep.highlights) = (true, true, true, 2);
        let made = asleep.made();
        assert_eq!(made.keys(), ["lashes", "lid"]);
        assert!(made.left_out.is_empty());
        assert!(
            made.parts
                .iter()
                .all(|(_, object)| object.thread == asleep.outline_thread.color)
        );
        // The four are each unlike the others.
        let styles: Vec<Vec<&str>> = EyeStyle::ALL
            .iter()
            .map(|style| Eye::of(*style).made().keys())
            .collect();
        for (i, one) in styles.iter().enumerate() {
            assert!(!one.is_empty() && !styles[..i].contains(one), "{styles:?}");
        }
    }

    #[test]
    fn the_iris_the_pupil_and_the_highlights_stay_inside_what_shows() {
        // Looking as far to its outer corner and down as it can, with
        // an iris nearly as large as the eye.
        let mut looking = eye(EyeStyle::Cartoon, 20.0, 16.0);
        looking.roundness = 0.3;
        looking.look = pt(1.0, 1.0);
        looking.iris_size = 0.9;
        let made = looking.made();
        let whole = opening(&looking);
        let outside = |inner: &Area, outer: &Area| inner.difference(&outer.offset(0.06)).area();
        let (iris, pupil) = (covered(&made, EyePart::Iris), covered(&made, EyePart::Pupil));
        // (The iris was cut by the lids: it isn't the ellipse it's set as.)
        assert!(
            iris.area() > 10.0 && outside(&iris, &whole) < 1e-3,
            "{}",
            outside(&iris, &whole)
        );
        let r = 0.9 * 8.0;
        assert!(iris.union(&pupil).area() < std::f64::consts::PI * r * r * 0.9);
        assert!(outside(&pupil, &whole) < 1e-3);
        // The lights are on the iris and pupil: those of the same eye
        // with none, where nothing's cut for them.
        let unlit = Eye {
            highlights: 0,
            ..looking.clone()
        }
        .made();
        let dark = covered(&unlit, EyePart::Iris).union(&covered(&unlit, EyePart::Pupil));
        assert!(outside(&pupil, &dark) < 1e-3);
        for part in [EyePart::Highlight, EyePart::Highlight2] {
            let light = covered(&made, part);
            assert!(light.area() > 0.5 && outside(&light, &dark) < 1e-3, "{part:?}");
            assert!(outside(&light, &whole) < 1e-3, "{part:?}");
        }
        // A pupil set larger than its iris is the iris's size.
        looking.look = Point::ZERO;
        looking.pupil_size = 5.0;
        let dark = looking.made();
        assert_eq!(dark.part(EyePart::Iris), None);
        assert!(dark.left_out.contains(&EyePart::Iris));
        assert!(outside(&covered(&dark, EyePart::Pupil), &whole) < 1e-3);
    }

    #[test]
    fn a_small_eye_is_sewn_simpler_and_a_large_one_has_it_all_again() {
        let large = eye(EyeStyle::Cartoon, 20.0, 26.0);
        let all = ["sclera", "iris", "pupil", "outline", "highlight", "highlight_2"];
        assert_eq!(large.made().keys(), all);
        let about = |times: f64| Transform::scale(times, times).about(large.at);

        // A quarter the size, 5 by 6.5: no white, one light.
        let small = large.transformed(about(0.25));
        assert_eq!((small.width, small.height), (5.0, 6.5));
        let made = small.made();
        assert_eq!(made.keys(), ["iris", "pupil", "outline", "highlight"]);
        assert_eq!(made.left_out, [EyePart::Sclera, EyePart::Highlight2]);
        // (With no white, the iris is the whole eye: inside the satin
        // line round it, and a quarter of a millimetre under it.)
        let whole = opening(&small).offset(-(small.outline_width / 2.0 - 0.25));
        let colored = covered(&made, EyePart::Iris).union(&covered(&made, EyePart::Pupil));
        assert!(
            (colored.area() - whole.area()).abs() < 0.3,
            "{} {}",
            colored.area(),
            whole.area()
        );

        // 3 by 3.9: its dark alone.
        let tiny = large.transformed(about(0.15));
        let made = tiny.made();
        assert_eq!(made.keys(), ["pupil"]);
        assert_eq!(made.part(EyePart::Pupil).unwrap().thread, large.pupil_thread.color);
        assert!((covered(&made, EyePart::Pupil).area() - opening(&tiny).area()).abs() < 0.2);
        // Nothing of what it's set as was changed: only its size.
        assert_eq!(
            Eye {
                width: 20.0,
                height: 26.0,
                ..tiny.clone()
            },
            large
        );
        // Made large again, it has everything again.
        let again = tiny.transformed(about(1.0 / 0.15));
        assert!((again.width - 20.0).abs() < 1e-9 && (again.height - 26.0).abs() < 1e-9);
        assert_eq!(again.made().keys(), all);
        assert!(again.made().left_out.is_empty());

        // By each part's own size, not the eye's alone: a large eye
        // whose second light is set small has none, and one whose
        // pupil leaves a hair of iris is dark.
        let mut dim = large.clone();
        dim.highlight_2_size = 0.02;
        assert_eq!(dim.made().left_out, [EyePart::Highlight2]);
        let mut wide = large.clone();
        wide.pupil_size = 0.97;
        assert_eq!(wide.made().left_out, [EyePart::Iris]);
        // Lashes with no room between them are fewer; too short, none.
        let mut lashed = eye(EyeStyle::Cute, 5.0, 6.0);
        (lashed.lashes, lashed.lash_length) = (30, 2.0);
        let few = lashed.made().part(EyePart::Lashes).unwrap().path.clone();
        lashed.lashes = 2;
        let two = lashed.made().part(EyePart::Lashes).unwrap().path.clone();
        let long = |path: &Path| polyline::length(&path.flatten(0.01)[0].points);
        assert!(long(&few) > long(&two) && long(&few) < long(&two) * 4.0);
    }

    #[test]
    fn whats_under_a_large_part_is_cut_back_and_whats_under_a_small_one_isnt() {
        let large = eye(EyeStyle::Cartoon, 20.0, 26.0);
        let made = large.made();
        let (white, iris, pupil) = (
            covered(&made, EyePart::Sclera),
            covered(&made, EyePart::Iris),
            covered(&made, EyePart::Pupil),
        );
        // The white stops a little way under the iris, 7.5 across: it
        // reaches a quarter of a millimetre in, and not to the middle.
        let r = 0.75 * 10.0;
        assert!(!white.contains(large.at));
        assert!(white.contains(large.at + pt(r - 0.15, 0.0)));
        assert!(!white.contains(large.at + pt(r - 0.4, 0.0)));
        assert!(white.intersection(&iris).area() > 5.0);
        // So the iris under its pupil.
        let dark = 0.55 * r;
        assert!(!iris.contains(large.at));
        assert!(iris.contains(large.at + pt(dark - 0.15, 0.0)));
        assert!(!iris.contains(large.at + pt(dark - 0.4, 0.0)));
        // The first highlight, 4.5 across, has what's under it cut back
        // as well, and reaches a little way over it; the second, 2.25
        // across, is sewn over what it's on, with nothing cut for it.
        let (first, second) = (covered(&made, EyePart::Highlight), covered(&made, EyePart::Highlight2));
        let dark = iris.union(&pupil);
        assert!(!dark.contains(first.bounds().center()));
        assert!(dark.intersection(&first).area() > 0.5);
        assert!(dark.contains(second.bounds().center()));
        assert!(second.difference(&dark).area() < 1e-3);

        // A small pupil, 2.1 across, is sewn over an iris that's whole
        // under it.
        let mut small = eye(EyeStyle::Animal, 9.0, 7.0);
        small.pupil_size = 0.3;
        let made = small.made();
        assert_eq!(made.keys()[..2], ["iris", "pupil"]);
        assert!(covered(&made, EyePart::Iris).contains(small.at));
    }

    #[test]
    fn each_part_is_sewn_as_suits_how_wide_it_is() {
        // A dark 3 across is satin between its two sides; one 3.5 across
        // and longer than it's round, too; a round one 6 across, a fill.
        let teddy = eye(EyeStyle::Cute, 3.0, 4.0).made();
        assert!(satin(teddy.part(EyePart::Pupil).unwrap(), SatinColumn::Rails));
        let long = eye(EyeStyle::Cute, 3.5, 6.0).made();
        assert!(satin(long.part(EyePart::Pupil).unwrap(), SatinColumn::Rails));
        let round = eye(EyeStyle::Cute, 6.0, 8.0).made();
        assert!(fill(round.part(EyePart::Pupil).unwrap()));
        let large = eye(EyeStyle::Cute, 12.0, 10.0).made();
        assert!(fill(large.part(EyePart::Pupil).unwrap()));
        assert!(satin(large.part(EyePart::Highlight).unwrap(), SatinColumn::Rails));
        // An iris that's a narrow ring round its pupil is satin round
        // it: its two sides are the ring's two edges.
        let animal = eye(EyeStyle::Animal, 12.0, 9.0).made();
        let ring = animal.part(EyePart::Iris).unwrap();
        assert!(satin(ring, SatinColumn::Rails));
        assert!(ring.path.subpaths.len() == 2 && ring.path.subpaths.iter().all(|side| side.closed));
        // (Its middle is the pupil's, not the ring's.)
        let at = ring.path.tight_bounds().center();
        assert!(ring.covered().is_some_and(|ring| !ring.contains(at)));
        // So is a wider iris round a wider pupil, 4.3 across; and one
        // too wide for satin, and a white with its iris cut out of it,
        // are fills.
        let ring = eye(EyeStyle::Cartoon, 24.0, 32.0).made();
        assert!(satin(ring.part(EyePart::Iris).unwrap(), SatinColumn::Rails));
        let cartoon = eye(EyeStyle::Cartoon, 40.0, 52.0).made();
        assert!(fill(cartoon.part(EyePart::Sclera).unwrap()));
        assert!(fill(cartoon.part(EyePart::Iris).unwrap()));
        assert!(fill(cartoon.part(EyePart::Pupil).unwrap()));

        // The line round it: a satin from 1 mm, a running stitch three
        // times over under it, and once where it's a hair.
        let mut lined = eye(EyeStyle::Animal, 12.0, 9.0);
        let outline = |eye: &Eye| eye.made().part(EyePart::Outline).unwrap().clone();
        lined.outline_width = 1.2;
        assert!(matches!(&outline(&lined).stitch, Stitch::Satin(satin)
            if satin.column == SatinColumn::Centerline && satin.width == 1.2));
        lined.outline_width = 0.6;
        assert_eq!(beans(&outline(&lined)), Some(3));
        lined.outline_width = 0.3;
        assert_eq!(beans(&outline(&lined)), Some(1));
        // A closed lid: a satin thinner to its ends, or a running stitch.
        let mut asleep = eye(EyeStyle::Sleeping, 14.0, 4.0);
        let lid = |eye: &Eye| eye.made().part(EyePart::Lid).unwrap().clone();
        assert!(satin(&lid(&asleep), SatinColumn::Rails));
        let sides = lid(&asleep).path.flatten(0.01);
        let apart = |at: usize| sides[0].points[at].distance(sides[1].points[at]);
        assert!(apart(0) < 0.7 && apart(0) > 0.3, "{}", apart(0));
        asleep.outline_width = 0.6;
        assert_eq!(beans(&lid(&asleep)), Some(3));
        assert_eq!(beans(asleep.made().part(EyePart::Lashes).unwrap()), Some(1));
    }

    #[test]
    fn lashes_grow_from_the_lid_out_and_back_as_one_line() {
        let mut lashed = eye(EyeStyle::Cute, 12.0, 10.0);
        (lashed.lashes, lashed.lash_length) = (4, 2.0);
        let made = lashed.made();
        assert_eq!(made.keys(), ["pupil", "lashes", "highlight", "highlight_2"]);
        let lashes = made.part(EyePart::Lashes).unwrap();
        assert_eq!(lashes.thread, lashed.outline_thread.color);
        let [line] = &lashes.path.flatten(0.01)[..] else {
            panic!("one line of thread")
        };
        // It begins and ends on the lid, and goes out from it four
        // times, about as far as a lash is long.
        let lid = polyline::closed(&lashed.opening().flatten(0.01)[0].points);
        let off = |p: &Point| polyline::nearest(&lid, *p).unwrap().distance;
        assert!(off(&line.points[0]) < 0.05 && off(line.points.last().unwrap()) < 0.05);
        let whole = opening(&lashed);
        let mut tips = 0;
        for trio in line.points.windows(3) {
            // (A tip: as far from the lid as the line goes there, and
            // well off it.)
            if off(&trio[1]) > 0.3 && off(&trio[1]) > off(&trio[0]) + 1e-6 && off(&trio[1]) > off(&trio[2]) + 1e-6 {
                tips += 1;
                assert!(off(&trio[1]) > 1.2 && off(&trio[1]) <= 2.0 + 1e-6, "{}", off(&trio[1]));
                // (Out from the eye, above its middle, toward its outer corner.)
                assert!(!whole.contains(trio[1]) && trio[1].y < lashed.at.y && trio[1].x > lashed.at.x);
            }
        }
        assert_eq!(tips, 4);
        // A closed eye's hang down from its lid.
        let asleep = eye(EyeStyle::Sleeping, 12.0, 4.0);
        let made = asleep.made();
        let low = made.part(EyePart::Lashes).unwrap().path.bounds().max.y;
        assert!(low > asleep.at.y + 2.0 + 1.0, "{low}");
    }

    /// A lash rooted where the lid's line bends (a sleeping eye's middle
    /// one is, at every size) leans the same whichever side of the bend
    /// the last figure of its place falls: an eye a hair larger or
    /// smaller has the same lashes, so an eye is sewn alike on every
    /// system, whose sines and powers differ in their last figures.
    #[test]
    fn a_lash_rooted_where_the_lid_bends_leans_the_same_a_hair_either_side() {
        for (style, width, height, lashes) in [
            (EyeStyle::Sleeping, 3.0, 1.125, 3),
            (EyeStyle::Sleeping, 16.0, 6.0, 3),
            (EyeStyle::Sleeping, 34.0, 12.75, 3),
            (EyeStyle::Cute, 12.0, 10.0, 4),
            (EyeStyle::Cartoon, 15.0, 20.0, 5),
        ] {
            let lashes_of = |by: f64| {
                let mut lashed = eye(style, width * (1.0 + by), height * (1.0 + by));
                (lashed.lashes, lashed.lash_length) = (lashes, 2.0);
                lashed.made().part(EyePart::Lashes).unwrap().path.bounds()
            };
            let (at, under, over) = (lashes_of(0.0), lashes_of(-1e-12), lashes_of(1e-12));
            for other in [under, over] {
                assert!(
                    at.min.distance(other.min) < 1e-6 && at.max.distance(other.max) < 1e-6,
                    "{style:?} {width} x {height}: {at:?} and, a hair otherwise, {other:?}"
                );
            }
        }
    }

    #[test]
    fn an_eye_moved_turned_flipped_and_resized_is_the_same_eye_there() {
        let cute = eye(EyeStyle::Cute, 12.0, 10.0);
        let box_of = |eye: &Eye| eye.made().part(EyePart::Pupil).unwrap().path.tight_bounds();
        // Moved.
        let moved = cute.transformed(Transform::translate(pt(10.0, 5.0)));
        assert_eq!(moved.at, pt(13.0, 3.0));
        assert!(box_of(&moved).center().distance(pt(13.0, 3.0)) < 1e-6);
        assert!((box_of(&moved).width() - box_of(&cute).width()).abs() < 1e-6);
        // Turned a quarter: as wide as it was tall.
        let turned = cute.transformed(Transform::rotate(std::f64::consts::FRAC_PI_2).about(cute.at));
        assert_eq!(
            (turned.turn, turned.width, turned.height, turned.at),
            (90.0, 12.0, 10.0, cute.at)
        );
        assert!((box_of(&turned).width() - 10.0).abs() < 0.05 && (box_of(&turned).height() - 12.0).abs() < 0.05);
        assert_eq!(turned.made().part(EyePart::Pupil).unwrap().angle, 90.0);
        // Resized, each way by itself.
        let sized = cute.transformed(Transform::scale(2.0, 1.5).about(cute.at));
        assert_eq!((sized.width, sized.height, sized.turn), (24.0, 15.0, 0.0));
        assert!(!sized.flip && !sized.flop);
        // Turned over: flipped, and not turned.
        let over = cute.transformed(Transform::scale(-1.0, 1.0).about(pt(20.0, 0.0)));
        assert_eq!(
            (over.flip, over.flop, over.turn, over.at),
            (true, false, 0.0, pt(37.0, -2.0))
        );
        let under = cute.transformed(Transform::scale(1.0, -1.0).about(cute.at));
        assert_eq!((under.flip, under.flop, under.turn), (false, true, 0.0));
        // The light is the page's: however the eye is turned or
        // flipped, its first highlight is up and to the left of its
        // middle, and its second down and to the right.
        for eye in [&cute, &moved, &turned, &over, &under] {
            let made = eye.made();
            let first = made.part(EyePart::Highlight).unwrap().path.tight_bounds().center();
            let second = made.part(EyePart::Highlight2).unwrap().path.tight_bounds().center();
            assert!(first.x < eye.at.x - 0.5 && first.y < eye.at.y - 0.5, "{eye:?}");
            assert!(second.x > eye.at.x + 0.5 && second.y > eye.at.y + 0.5, "{eye:?}");
        }
        // Looking aside, the eye turned over looks the other way.
        let mut aside = eye(EyeStyle::Cartoon, 16.0, 20.0);
        aside.look = pt(1.0, 0.0);
        let iris = |eye: &Eye| eye.made().part(EyePart::Iris).unwrap().path.tight_bounds().center();
        assert!(iris(&aside).x > aside.at.x + 0.5);
        let mirrored = aside.transformed(Transform::scale(-1.0, 1.0).about(aside.at));
        assert!(iris(&mirrored).x < aside.at.x - 0.5);
    }

    #[test]
    fn an_eye_is_sewn_in_real_stitches_with_nothing_to_tell_of() {
        for style in EyeStyle::ALL {
            for times in [0.5, 1.0, 2.2] {
                let usual = Eye::of(style);
                let eye = usual.transformed(Transform::scale(times, times));
                let mut design = Design::new("eye");
                let made = eye.made();
                assert!(!made.parts.is_empty(), "{style:?} {times}");
                for (_, object) in made.parts {
                    design.add(object);
                }
                let sewn = plan::plan(&design);
                let stats = sewn.stats();
                assert!(stats.stitches > 20, "{style:?} {times}: {}", stats.stitches);
                assert!(sewn.notes.is_empty(), "{style:?} {times}: {:?}", sewn.notes);
                let issues = checks::check(&design, &sewn);
                assert!(issues.is_empty(), "{style:?} {times}: {issues:?}");
                // Twice made, it's the same to the last stitch.
                let mut again = Design::new("eye");
                for (_, object) in eye.made().parts {
                    again.add(object);
                }
                assert_eq!(plan::plan(&again), sewn);
            }
        }
    }

    #[test]
    fn an_eye_is_kept_as_its_set_and_read_with_whats_missing_as_it_comes() {
        let mut eye = eye(EyeStyle::Cartoon, 15.0, 20.0);
        eye.look = pt(0.3, -0.2);
        eye.iris_thread.spool = Some(Spool {
            chart: "Madeira Polyneon".into(),
            number: "1842".into(),
            name: "Blue".into(),
        });
        let kept = serde_json::to_string(&eye).unwrap();
        assert!(kept.contains(r#""style":"cartoon""#) && kept.contains("1842"), "{kept}");
        assert_eq!(serde_json::from_str::<Eye>(&kept).unwrap(), eye);
        // (A part's spool goes with its thread onto its object.)
        assert_eq!(eye.made().part(EyePart::Iris).unwrap().spool, eye.iris_thread.spool);
        let bare: Eye = serde_json::from_str(r#"{"style":"sleeping","width":8.0}"#).unwrap();
        assert_eq!((bare.style, bare.width, bare.height), (EyeStyle::Sleeping, 8.0, 10.0));
        // Whatever it's set as, it's made of what it can be: nothing
        // here is a size, and it's still an eye.
        let wild = Eye {
            width: f64::NAN,
            height: -4.0,
            iris_size: 40.0,
            outline_width: 0.0,
            lashes: 9000,
            ..Eye::of(EyeStyle::Cartoon)
        };
        assert!(!wild.made().parts.is_empty());
        assert_eq!((wild.sound().width, wild.sound().height), (12.0, 1.0));
    }
    #[test]
    fn each_preset_is_an_eye_of_its_own_and_sews_cleanly() {
        let mut seen: Vec<Eye> = Vec::new();
        for preset in EyePreset::ALL {
            let eye = preset.eye(pt(4.0, 6.0));
            assert_eq!((eye.width, eye.height), preset.size(), "{preset:?}");
            assert_eq!((eye.style, eye.at), (preset.style(), pt(4.0, 6.0)), "{preset:?}");
            assert_eq!(EyePreset::of(&eye), Some(preset));
            // (No two alike, at any size.)
            for other in &seen {
                assert_ne!(preset.on(other), *other, "{preset:?}");
            }
            seen.push(eye.clone());
            // Sewn, with nothing to tell of.
            let mut design = Design::new("preset");
            let made = eye.made();
            assert!(!made.parts.is_empty(), "{preset:?}");
            for (_, object) in made.parts {
                design.add(object);
            }
            let sewn = plan::plan(&design);
            assert!(sewn.notes.is_empty(), "{preset:?}: {:?}", sewn.notes);
            let issues = checks::check(&design, &sewn);
            assert!(issues.is_empty(), "{preset:?}: {issues:?}");
            // Put on an eye that's somewhere else, larger and turned,
            // it's that eye, set as the preset.
            let there = Eye {
                at: pt(-20.0, 3.0),
                width: 30.0,
                height: 25.0,
                turn: 30.0,
                flip: true,
                ..Eye::of(EyeStyle::Cartoon)
            };
            let set = preset.on(&there);
            // (A closed eye lower than the open one was; one of a style
            // whose eye comes otherwise shaped, as high as that style's
            // is for its width.)
            let (wide, high) = preset.style().usual();
            let high = if (wide, high) == EyeStyle::Cartoon.usual() {
                25.0
            } else {
                30.0 * high / wide
            };
            assert_eq!(
                (set.at, set.width, set.height, set.turn, set.flip),
                (pt(-20.0, 3.0), 30.0, high, 30.0, true)
            );
            assert_eq!(set.style, preset.style());
            assert_eq!(EyePreset::of(&set), Some(preset));
        }
        // The styles that are open have their own kinds of eye: a bear's
        // dark, a dog's in an iris, a cartoon's in its white; and the
        // sleeping ones are shut.
        let styles: Vec<EyeStyle> = EyePreset::ALL.iter().map(|preset| preset.style()).collect();
        for style in EyeStyle::ALL {
            assert!(styles.contains(&style), "{style:?}");
        }
        assert_eq!(EyePreset::TinyTeddyBear.size(), (4.0, 5.0));
        assert_eq!(EyePreset::FriendlyCartoon.style(), EyeStyle::Cartoon);
        assert_eq!(EyePreset::of(&Eye::of(EyeStyle::Cute)), None);
    }

    #[test]
    fn a_closed_eye_is_lower_than_an_open_one_and_as_wide_from_one_to_the_other() {
        // As it comes: a closed eye as wide as an open one, and lower.
        assert_eq!(EyeStyle::Cartoon.usual(), (12.0, 10.0));
        let asleep = Eye::of(EyeStyle::Sleeping);
        assert_eq!((asleep.width, asleep.height), (12.0, 4.5));
        // Closed, an open eye is as wide, and as low as a closed eye is
        // for that width: not a lid as deep as the eye was high.
        let open = Eye {
            width: 24.0,
            height: 20.0,
            ..Eye::of(EyeStyle::Cartoon)
        };
        let closed = open.styled(EyeStyle::Sleeping);
        assert_eq!((closed.width, closed.height), (24.0, 9.0));
        // Open again, it's as high as it was.
        let again = closed.styled(EyeStyle::Cartoon);
        assert_eq!((again.width, again.height), (24.0, 20.0));
        // One open style for another, or a closed one for another: as
        // large as it was.
        assert_eq!(open.styled(EyeStyle::Animal).height, 20.0);
        assert_eq!(closed.styled(EyeStyle::Sleeping).height, 9.0);
        // A closed eye's preset on an open eye likewise.
        let baby = EyePreset::SleepingBaby.on(&open);
        assert_eq!((baby.width, baby.height), (24.0, 9.0));
        // (No lower than an eye can be.)
        let narrow = Eye {
            width: 2.0,
            ..open.clone()
        };
        assert_eq!(narrow.styled(EyeStyle::Sleeping).height, EYE_LEAST);
    }

    /// What every part of a kind covers together: all the bands of a
    /// shaded iris.
    fn all_of(made: &EyeMade, part: EyePart) -> Area {
        (made.parts_of(part).into_iter())
            .filter_map(Object::covered)
            .fold(Area::empty(), |all, one| all.union(&one))
    }

    /// Whether some of the keys are among them in that order.
    fn in_order(keys: &[&str], wanted: &[&str]) -> bool {
        let mut from = 0;
        for want in wanted {
            match keys[from..].iter().position(|key| key == want) {
                Some(at) => from += at + 1,
                None => return false,
            }
        }
        true
    }

    #[test]
    fn the_realistic_the_anime_and_the_cat_eye_are_each_their_own() {
        // As they come: a person's eye wide and low, an anime eye taller
        // than it's wide, a cat's as the others are.
        assert_eq!(EyeStyle::Realistic.usual(), (28.0, 14.0));
        assert_eq!(EyeStyle::Anime.usual(), (14.0, 16.0));
        assert_eq!(EyeStyle::Cat.usual(), (12.0, 10.0));
        assert_eq!(EyeStyle::ALL.len(), 7);

        // Realistic: its white; its iris shaded from the pupil out to a
        // darker rim, with a line round the rim; its pupil; a thin line
        // under it, and over it the upper lid's heavier one, thinner to
        // its ends; one light.
        let real = eye(EyeStyle::Realistic, 28.0, 14.0);
        let made = real.made();
        let keys = made.keys();
        let wanted = [
            "sclera",
            "iris",
            "iris-2",
            "limbus",
            "pupil",
            "lower_lid",
            "outline",
            "highlight",
        ];
        assert!(in_order(&keys, &wanted), "{keys:?}");
        assert!(!keys.contains(&"highlight_2"), "{keys:?}");
        assert!(made.left_out.is_empty(), "{:?}", made.left_out);
        let lid = made.part(EyePart::Outline).unwrap();
        assert!(satin(lid, SatinColumn::Rails));
        assert_eq!(lid.thread, real.outline_thread.color);
        assert!(lid.path.bounds().max.y < real.at.y + 1.0, "{:?}", lid.path.bounds());
        let under = made.part(EyePart::LowerLid).unwrap();
        assert_eq!(beans(under), Some(3));
        assert_eq!(under.thread, real.outline_thread.color);
        assert!(under.path.bounds().min.y > real.at.y, "{:?}", under.path.bounds());
        // (Its lids aren't alike: the upper is highest toward the inner
        // corner, the lower lowest toward the outer.)
        let rim = real.opening().flatten(0.01)[0].points.clone();
        let top = rim.iter().min_by(|p, q| p.y.total_cmp(&q.y)).unwrap();
        let bottom = rim.iter().max_by(|p, q| p.y.total_cmp(&q.y)).unwrap();
        assert!(
            top.x < real.at.x - 0.5 && bottom.x > real.at.x + 0.5,
            "{top:?} {bottom:?}"
        );
        // (Its iris as tall as the opening and more: the lids cut it.)
        let iris = all_of(&made, EyePart::Iris).union(&covered(&made, EyePart::Pupil));
        assert!(iris.bounds().height() > 12.5, "{:?}", iris.bounds());

        // Anime: taller, a tall oval iris shaded, its rim's line, an oval
        // pupil, the upper lid heavy with a flick past its outer corner, a
        // thin line under, two lights.
        let anime = eye(EyeStyle::Anime, 14.0, 16.0);
        let made = anime.made();
        let keys = made.keys();
        let wanted = [
            "sclera",
            "iris",
            "iris-2",
            "limbus",
            "pupil",
            "lower_lid",
            "outline",
            "highlight",
            "highlight_2",
        ];
        assert!(in_order(&keys, &wanted), "{keys:?}");
        let dark = all_of(&made, EyePart::Iris).union(&covered(&made, EyePart::Pupil));
        let round = dark.bounds();
        assert!(round.height() > 1.15 * round.width(), "{round:?}");
        let pupil = covered(&made, EyePart::Pupil).bounds();
        assert!(pupil.height() > 1.15 * pupil.width(), "{pupil:?}");
        let flick = made.part(EyePart::Outline).unwrap().path.bounds();
        assert!(flick.max.x > anime.at.x + 7.0 + 0.8, "{flick:?}");
        assert!(made.part(EyePart::LowerLid).is_some());

        // Cat: an iris from lid to lid, shaded, a slit for its pupil, a
        // dark line round it, one light.
        let cat = eye(EyeStyle::Cat, 12.0, 10.0);
        let made = cat.made();
        assert_eq!(made.keys(), ["iris", "iris-2", "pupil", "outline", "highlight"]);
        let slit = covered(&made, EyePart::Pupil).bounds();
        assert!(slit.height() > 3.0 * slit.width(), "{slit:?}");
        assert!(satin(made.part(EyePart::Pupil).unwrap(), SatinColumn::Rails));
        assert!(cat.pupil_slit);
    }

    #[test]
    fn a_slit_pupil_stays_inside_its_iris_and_the_opening() {
        let outside = |inner: &Area, outer: &Area| inner.difference(&outer.offset(0.06)).area();
        // A cat's, looking as far to its outer corner and down as it can,
        // its slit opened wide.
        let mut cat = eye(EyeStyle::Cat, 20.0, 16.0);
        cat.look = pt(1.0, 1.0);
        cat.pupil_size = 0.6;
        let made = cat.made();
        let slit = covered(&made, EyePart::Pupil);
        assert!(slit.area() > 5.0, "{}", slit.area());
        assert!(outside(&slit, &opening(&cat)) < 1e-3);
        // (Inside what's dark of it, with no light cut out of that.)
        let unlit = Eye {
            highlights: 0,
            ..cat.clone()
        }
        .made();
        let dark = all_of(&unlit, EyePart::Iris).union(&covered(&unlit, EyePart::Pupil));
        assert!(outside(&slit, &dark) < 1e-3);
        // In an iris smaller than the opening it stays in the iris: nearly
        // as tall as it, and no taller.
        let mut cartoon = eye(EyeStyle::Cartoon, 20.0, 24.0);
        (cartoon.pupil_slit, cartoon.highlights) = (true, 0);
        cartoon.look = pt(-1.0, -1.0);
        let made = cartoon.made();
        let slit = covered(&made, EyePart::Pupil);
        let iris = all_of(&made, EyePart::Iris).union(&slit);
        assert!(outside(&slit, &iris) < 1e-3 && outside(&slit, &opening(&cartoon)) < 1e-3);
        let tall = slit.bounds();
        let r = 0.75 * 10.0;
        assert!(
            tall.height() > 1.6 * r && tall.height() < 2.0 * r && tall.height() > 3.0 * tall.width(),
            "{tall:?}"
        );
        // With no iris, in the opening.
        cartoon.iris = false;
        let slit = covered(&cartoon.made(), EyePart::Pupil);
        assert!(outside(&slit, &opening(&cartoon)) < 1e-3);
        assert!(slit.bounds().height() > 3.0 * slit.bounds().width());
        // A slit too thin for a satin is a line down its middle (since
        // 0.3.16; a slit sewn as a line, below).
        let mut thin = eye(EyeStyle::Cat, 8.0, 7.0);
        thin.pupil_size = 0.05;
        let made = thin.made();
        assert!(made.part(EyePart::Pupil).is_some_and(|line| beans(line) == Some(3)));
        assert!(!made.left_out.contains(&EyePart::Pupil));
    }

    #[test]
    fn a_cats_iris_looking_aside_leaves_none_of_the_opening_bare() {
        // Its iris is the whole opening, with no white round it: looking
        // any way, there's nothing but iris and slit between its lids.
        for look in [pt(0.5, 0.3), pt(-1.0, 0.0), pt(0.0, 1.0), pt(-0.6, -0.6)] {
            let mut cat = eye(EyeStyle::Cat, 36.0, 30.0);
            (cat.look, cat.highlights) = (look, 0);
            let made = cat.made();
            let dark = all_of(&made, EyePart::Iris).union(&covered(&made, EyePart::Pupil));
            // (Inside the line round it, which covers its edge.)
            let inner = opening(&cat).offset(-(cat.outline_width / 2.0));
            let bare = inner.difference(&dark.offset(0.06)).area();
            assert!(bare < 0.05, "{look:?}: {bare}");
        }
    }

    #[test]
    fn detail_comes_by_size_micro_small_standard_detailed_advanced() {
        use EyeDetail::*;
        for (across, level) in [
            (3.99, Micro),
            (4.0, Small),
            (7.99, Small),
            (8.0, Standard),
            (11.99, Standard),
            (12.0, Detailed),
            (17.99, Detailed),
            (18.0, Advanced),
            (60.0, Advanced),
        ] {
            assert_eq!(EyeDetail::of(across), level, "{across}");
        }
        // By its smaller way across.
        assert_eq!(eye(EyeStyle::Realistic, 40.0, 11.9).detail(), Standard);
        assert_eq!(eye(EyeStyle::Cartoon, 11.9, 40.0).detail(), Standard);
        assert_eq!(eye(EyeStyle::Cartoon, 18.0, 40.0).detail(), Advanced);

        // The line round the iris's rim from 12 mm, its fibers from 18;
        // under that each is said not to be sewn at this size.
        let mut set = eye(EyeStyle::Cartoon, 18.0, 21.6);
        (set.limbus, set.fibers, set.pupil_size) = (true, true, 0.5);
        let sized = |wide: f64| Eye {
            width: wide,
            height: 1.2 * wide,
            ..set.clone()
        };
        let standard = sized(11.9).made();
        let keys = standard.keys();
        assert!(!keys.contains(&"limbus") && !keys.contains(&"fibers"), "{keys:?}");
        assert!(standard.left_out.contains(&EyePart::Limbus) && standard.left_out.contains(&EyePart::Fibers));
        let detailed = sized(12.0).made();
        let keys = detailed.keys();
        assert!(keys.contains(&"limbus") && !keys.contains(&"fibers"), "{keys:?}");
        assert_eq!(detailed.left_out, [EyePart::Fibers]);
        let advanced = sized(18.0).made();
        let keys = advanced.keys();
        assert!(in_order(&keys, &["iris", "fibers", "limbus", "pupil"]), "{keys:?}");
        assert!(advanced.left_out.is_empty(), "{:?}", advanced.left_out);
        // The fibers and the rim's line in their own threads: the rim in
        // the pupil's dark, the fibers in a shade of the iris's own.
        let fibers = advanced.part(EyePart::Fibers).unwrap();
        assert!(matches!(&fibers.stitch, Stitch::Run(run) if run.bean == 1));
        assert_ne!(fibers.thread, set.iris_thread.color);
        assert_eq!(advanced.part(EyePart::Limbus).unwrap().thread, set.pupil_thread.color);
        // Made small, the eye is as it's set still: made large again, it
        // has them back.
        let large = sized(18.0);
        let small = large.transformed(Transform::scale(0.5, 0.5).about(large.at));
        assert!(small.limbus && small.fibers);
        assert!(small.made().left_out.contains(&EyePart::Limbus));
        let again = small.transformed(Transform::scale(2.0, 2.0).about(large.at));
        assert!(again.made().keys().contains(&"fibers"));

        // A shaded iris has as many bands as its level lets it, where
        // there's room: two, three, four.
        let bands = |high: f64| {
            let mut eye = eye(EyeStyle::Realistic, 2.0 * high, high);
            eye.iris_shading = IrisShading::Outward;
            eye.made().parts_of(EyePart::Iris).len()
        };
        assert_eq!([bands(10.0), bands(14.0), bands(24.0)], [2, 3, 4]);
    }

    #[test]
    fn a_shaded_iris_goes_from_one_thread_to_the_other_in_bands_and_is_solid_where_it_cant_show() {
        let blue = Strand {
            color: Color::rgb(20, 60, 140),
            spool: Some(Spool {
                chart: "Madeira Polyneon".into(),
                number: "1842".into(),
                name: "Blue".into(),
            }),
        };
        let mut eye = eye(EyeStyle::Realistic, 40.0, 20.0);
        (eye.iris_shading, eye.highlights) = (IrisShading::Outward, 0);
        eye.iris_thread = Strand::of(Color::rgb(200, 160, 40));
        eye.iris_thread_2 = blue.clone();
        let made = eye.made();
        assert!(!made.solid);
        let bands = made.parts_of(EyePart::Iris);
        assert_eq!(bands.len(), 4);
        // Sewn from the rim in: the first in the thread it shades to,
        // the last in the iris's own, those between in colors between
        // them, each nearer the iris's own.
        assert_eq!((bands[0].thread, &bands[0].spool), (blue.color, &blue.spool));
        assert_eq!((bands[3].thread, &bands[3].spool), (eye.iris_thread.color, &None));
        for pair in bands.windows(2) {
            let (a, b) = (pair[0].thread, pair[1].thread);
            assert!(a.r < b.r && a.g < b.g && a.b > b.b, "{a:?} {b:?}");
        }
        assert!(bands[1].spool.is_none() && bands[2].spool.is_none());
        // Each band nearer the middle than the one before, and together
        // they're the iris a solid one is.
        for pair in bands.windows(2) {
            let (outer, inner) = (pair[0].path.bounds(), pair[1].path.bounds());
            assert!(outer.width() > inner.width() + 1.0, "{outer:?} {inner:?}");
        }
        let solid = Eye {
            iris_shading: IrisShading::Solid,
            ..eye.clone()
        }
        .made();
        assert!(!solid.solid);
        assert_eq!(solid.parts_of(EyePart::Iris).len(), 1);
        let whole = covered(&solid, EyePart::Iris).union(&covered(&solid, EyePart::Pupil));
        let banded = all_of(&made, EyePart::Iris).union(&covered(&made, EyePart::Pupil));
        assert!(
            (whole.area() - banded.area()).abs() < 0.02 * whole.area(),
            "{} {}",
            whole.area(),
            banded.area()
        );
        assert!(banded.difference(&whole.offset(0.06)).area() < 1e-3);
        // Inward: the other way, the iris's own at its rim.
        let inward = Eye {
            iris_shading: IrisShading::Inward,
            ..eye.clone()
        }
        .made();
        let bands = inward.parts_of(EyePart::Iris);
        assert_eq!(bands.len(), 4);
        assert_eq!((bands[0].thread, bands[3].thread), (eye.iris_thread.color, blue.color));

        // Where it can't show, it's solid in the iris's own thread, and
        // that's said: under 8 mm across...
        let small = Eye {
            width: 14.0,
            height: 7.0,
            ..eye.clone()
        }
        .made();
        let bands = small.parts_of(EyePart::Iris);
        assert_eq!(bands.len(), 1);
        assert_eq!(bands[0].thread, eye.iris_thread.color);
        assert!(small.solid);
        // ... and where its ring round the pupil is narrower than two
        // bands are.
        let narrow = Eye {
            pupil_size: 0.85,
            ..eye.clone()
        }
        .made();
        assert_eq!(narrow.parts_of(EyePart::Iris).len(), 1);
        assert!(narrow.solid);
        // Shaded, each style sews cleanly at the sizes it's shaded at.
        for style in [
            EyeStyle::Cartoon,
            EyeStyle::Animal,
            EyeStyle::Realistic,
            EyeStyle::Anime,
            EyeStyle::Cat,
        ] {
            for times in [1.0, 1.6, 3.0] {
                let mut shaded = Eye::of(style).transformed(Transform::scale(times, times));
                shaded.iris_shading = IrisShading::Inward;
                shaded.iris = true;
                sews_cleanly(&shaded, &format!("{style:?} {times}"));
            }
        }
    }

    /// An eye's parts sewn as a design, with nothing to tell of, and the
    /// same to the last stitch made twice.
    fn sews_cleanly(eye: &Eye, said: &str) {
        let sewn = checks_clean(eye, said);
        assert!(sewn.stats().stitches > 20, "{said}: {}", sewn.stats().stitches);
    }

    /// An eye's parts sewn as a design, however few its stitches (an eye
    /// a millimetre or two across), with nothing to tell of, and the same
    /// to the last stitch made twice: how it's sewn.
    fn checks_clean(eye: &Eye, said: &str) -> plan::StitchPlan {
        let mut design = Design::new("eye");
        let made = eye.made();
        assert!(!made.parts.is_empty(), "{said}");
        for (_, object) in made.parts {
            design.add(object);
        }
        let sewn = plan::plan(&design);
        assert!(sewn.notes.is_empty(), "{said}: {:?}", sewn.notes);
        let issues = checks::check(&design, &sewn);
        assert!(issues.is_empty(), "{said}: {issues:?}");
        let mut again = Design::new("eye");
        for (_, object) in eye.made().parts {
            again.add(object);
        }
        assert_eq!(plan::plan(&again), sewn, "{said}");
        sewn
    }

    #[test]
    fn lashes_under_the_eye_hang_from_the_lower_lid_where_the_style_has_them() {
        let mut lashed = eye(EyeStyle::Cartoon, 16.0, 20.0);
        (lashed.lower_lashes, lashed.lower_lash_count, lashed.lower_lash_length) = (true, 4, 1.5);
        let made = lashed.made();
        let keys = made.keys();
        assert!(
            in_order(&keys, &["pupil", "lower_lashes", "outline", "highlight"]),
            "{keys:?}"
        );
        let lashes = made.part(EyePart::LowerLashes).unwrap();
        assert_eq!(lashes.thread, lashed.outline_thread.color);
        assert_eq!(beans(lashes), Some(1));
        let [line] = &lashes.path.flatten(0.01)[..] else {
            panic!("one line of thread")
        };
        // It begins and ends on the lid, and goes out from it four times,
        // down, below the eye's middle and toward its outer corner, no
        // further than a lash is long.
        let lid = polyline::closed(&lashed.opening().flatten(0.01)[0].points);
        let off = |p: &Point| polyline::nearest(&lid, *p).unwrap().distance;
        assert!(off(&line.points[0]) < 0.05 && off(line.points.last().unwrap()) < 0.05);
        let whole = opening(&lashed);
        let mut tips = 0;
        for trio in line.points.windows(3) {
            if off(&trio[1]) > 0.3 && off(&trio[1]) > off(&trio[0]) + 1e-6 && off(&trio[1]) > off(&trio[2]) + 1e-6 {
                tips += 1;
                assert!(off(&trio[1]) > 0.9 && off(&trio[1]) <= 1.5 + 1e-6, "{}", off(&trio[1]));
                assert!(
                    !whole.contains(trio[1]) && trio[1].y > lashed.at.y + 5.0 && trio[1].x > lashed.at.x,
                    "{:?} from {:?}",
                    trio[1],
                    lashed.at
                );
            }
        }
        assert_eq!(tips, 4);
        // Off, none.
        let bare = Eye {
            lower_lashes: false,
            ..lashed.clone()
        };
        assert!(bare.made().part(EyePart::LowerLashes).is_none());
        // A style with no lashes under its eye has none, whatever is
        // asked: a bear's, a dog's, a cat's, and a closed eye, which has
        // its own lashes.
        for style in [EyeStyle::Cute, EyeStyle::Animal, EyeStyle::Cat, EyeStyle::Sleeping] {
            assert!(!style.lower_lashes(), "{style:?}");
            let mut asked = Eye::of(style).transformed(Transform::scale(2.0, 2.0));
            asked.lower_lashes = true;
            assert!(!asked.made().keys().contains(&"lower_lashes"), "{style:?}");
        }
        for style in [EyeStyle::Cartoon, EyeStyle::Realistic, EyeStyle::Anime] {
            assert!(style.lower_lashes(), "{style:?}");
        }
        // A person's eye has them before its lower lid's line, which goes
        // over the thread between them.
        let mut real = eye(EyeStyle::Realistic, 28.0, 14.0);
        real.lower_lashes = true;
        let keys = real.made().keys();
        assert!(
            in_order(&keys, &["pupil", "lower_lashes", "lower_lid", "outline"]),
            "{keys:?}"
        );
        sews_cleanly(&real, "realistic with lashes under it");
        sews_cleanly(&lashed, "cartoon with lashes under it");
    }

    #[test]
    fn where_an_eye_looks_is_taken_toward_a_point_kept_inside_the_opening_and_kept_in_its_file() {
        let mut ahead = eye(EyeStyle::Cartoon, 20.0, 24.0);
        ahead.highlights = 0;
        let outside = |inner: &Area, outer: &Area| inner.difference(&outer.offset(0.06)).area();
        let dark = |eye: &Eye| {
            let made = eye.made();
            all_of(&made, EyePart::Iris).union(&covered(&made, EyePart::Pupil))
        };
        // Looking ahead, where it looks from is its iris's middle, the
        // eye's own.
        assert_eq!(ahead.gaze(), Some(ahead.at));
        // Taken toward a point it can reach: its iris's middle is there,
        // and nothing else of it has changed.
        let to = ahead.at + pt(1.5, 1.0);
        let looking = ahead.looking_at(to);
        assert!(looking.gaze().unwrap().distance(to) < 1e-6, "{:?}", looking.gaze());
        assert!(dark(&looking).bounds().center().distance(to) < 0.05);
        assert_eq!(
            Eye {
                look: ahead.look,
                ..looking.clone()
            },
            ahead
        );
        // Toward one far off: on the way there, as far as the opening
        // lets it, its iris inside the opening.
        let far = ahead.looking_at(ahead.at + pt(100.0, 100.0));
        assert!((far.look.length() - 1.0).abs() < 1e-9, "{:?}", far.look);
        let went = far.gaze().unwrap() - ahead.at;
        assert!((went.x - went.y).abs() < 1e-6 && went.x > 1.0, "{went:?}");
        assert!(outside(&dark(&far), &opening(&far)) < 1e-3);
        // Turned and flipped, it's the same on the cloth.
        let turned = ahead
            .transformed(Transform::rotate(std::f64::consts::FRAC_PI_2).about(ahead.at))
            .transformed(Transform::scale(-1.0, 1.0).about(ahead.at));
        let to = turned.at + pt(-1.0, 2.0);
        let looking = turned.looking_at(to);
        assert!(looking.gaze().unwrap().distance(to) < 1e-6, "{:?}", looking.gaze());
        assert!(dark(&looking).bounds().center().distance(to) < 0.05);
        // With no iris, it's the pupil's middle; closed, it looks nowhere.
        let cute = eye(EyeStyle::Cute, 12.0, 10.0);
        let to = cute.at + pt(0.5, -0.4);
        assert!(cute.looking_at(to).gaze().unwrap().distance(to) < 1e-6);
        let asleep = eye(EyeStyle::Sleeping, 12.0, 4.0);
        assert_eq!(asleep.gaze(), None);
        assert_eq!(asleep.looking_at(pt(50.0, 50.0)), asleep);
        // Kept in the design's file, and read back as it was.
        let mut design = Design::new("gaze");
        let group = design
            .add_smart(
                super::super::SmartKind::Eye(far.clone()),
                "Eye",
                std::collections::BTreeMap::new(),
            )
            .unwrap();
        let svg = crate::io::design_to_svg(&design);
        let options = crate::io::SvgOptions::default();
        let (read, _) = crate::io::design_from_svg(svg.as_bytes(), "gaze", &options).unwrap();
        assert_eq!(read.smart(group).and_then(|smart| smart.of.eye()), Some(&far));
    }

    #[test]
    fn the_line_round_where_an_eye_can_look_is_where_it_goes_looking_far_off() {
        // Every way it's taken far off, where it looks from is on that
        // line: turned and flipped too, as it is on the cloth.
        let turned = eye(EyeStyle::Realistic, 28.0, 14.0)
            .transformed(Transform::rotate(0.4).about(pt(0.0, 0.0)))
            .transformed(Transform::scale(-1.0, 1.0));
        for ahead in [
            eye(EyeStyle::Cartoon, 20.0, 24.0),
            eye(EyeStyle::Cat, 12.0, 10.0),
            turned,
        ] {
            let reach = ahead.gaze_reach();
            assert!(reach.len() >= 24, "{}", reach.len());
            let round = Path::polyline(&reach, true);
            for way in 0..16 {
                let t = std::f64::consts::TAU * f64::from(way) / 16.0;
                let far = ahead.looking_at(ahead.at + pt(t.cos(), t.sin()) * 500.0);
                let from = far.gaze().unwrap();
                let near = (reach.iter()).map(|p| p.distance(from)).fold(f64::INFINITY, f64::min);
                assert!(near < 0.4, "{:?} {way}: {near}", ahead.style);
                assert!(round.bounds().inflated(1e-6).contains(from));
            }
        }
        // Closed, it looks nowhere.
        assert!(eye(EyeStyle::Sleeping, 12.0, 4.0).gaze_reach().is_empty());
    }

    #[test]
    fn an_eye_set_as_another_is_that_one_where_it_is_and_as_large() {
        // An eye kept as it was set (a preset of one's own): put on an eye
        // elsewhere, larger and turned, it's that eye, set as the kept one.
        let mut kept = EyePreset::MagicalGirl.eye(pt(1.0, 2.0));
        (kept.look, kept.light, kept.lashes, kept.roundness) = (pt(0.3, -0.1), 100.0, 4, 0.6);
        let there = Eye {
            at: pt(-20.0, 3.0),
            width: 30.0,
            height: 34.0,
            turn: 30.0,
            flip: true,
            ..Eye::of(EyeStyle::Anime)
        };
        let set = there.set_as(&kept);
        assert_eq!(
            (set.at, set.width, set.height, set.turn, set.flip, set.flop),
            (there.at, 30.0, 34.0, 30.0, true, false)
        );
        assert_eq!(
            Eye {
                at: kept.at,
                width: kept.width,
                height: kept.height,
                turn: kept.turn,
                flip: kept.flip,
                ..set.clone()
            },
            kept
        );
        // Put on itself, it's itself.
        assert_eq!(kept.set_as(&kept), kept);
        // Of another style's shape, as high as that style is for its width,
        // as a preset is.
        let asleep = EyePreset::SleepingBaby.eye(Point::ZERO);
        let closed = there.set_as(&asleep);
        assert_eq!((closed.style, closed.width), (EyeStyle::Sleeping, 30.0));
        assert!((closed.height - 30.0 * 4.5 / 12.0).abs() < 1e-9, "{}", closed.height);
        assert_eq!(
            (closed.lashes, closed.outline_width),
            (asleep.lashes, asleep.outline_width)
        );
    }

    #[test]
    fn whats_new_is_kept_in_the_file_and_read_as_it_comes_where_it_isnt_there() {
        let mut eye = EyePreset::MagicalGirl.eye(pt(1.0, 2.0));
        (eye.lower_lashes, eye.lower_lash_count, eye.fibers) = (true, 5, true);
        let kept = serde_json::to_string(&eye).unwrap();
        for said in [
            r#""style":"anime""#,
            r#""iris_shading":"outward""#,
            r#""lower_lashes":true"#,
            r#""pupil_slit":false"#,
        ] {
            assert!(kept.contains(said), "{said} in {kept}");
        }
        assert_eq!(serde_json::from_str::<Eye>(&kept).unwrap(), eye);
        let cat: Eye = serde_json::from_str(r#"{"style":"cat","width":10.0,"height":8.0,"pupil_slit":true}"#).unwrap();
        assert!(cat.pupil_slit && !cat.lower_lashes);
        assert_eq!(cat.iris_shading, IrisShading::Solid);
    }

    #[test]
    fn each_new_style_and_preset_sews_cleanly_at_its_sizes() {
        for style in [EyeStyle::Realistic, EyeStyle::Anime, EyeStyle::Cat] {
            for times in [0.5, 1.0, 1.5, 2.5] {
                let eye = Eye::of(style).transformed(Transform::scale(times, times));
                sews_cleanly(&eye, &format!("{style:?} {times}"));
            }
        }
        let new = [
            EyePreset::RealisticBrown,
            EyePreset::RealisticBlue,
            EyePreset::MagicalGirl,
            EyePreset::AnimeHero,
            EyePreset::TabbyCat,
            EyePreset::Snake,
        ];
        for preset in new {
            assert!(EyePreset::ALL.contains(&preset));
            let eye = preset.eye(pt(2.0, 1.0));
            assert!(eye.made().left_out.is_empty(), "{preset:?}: {:?}", eye.made().left_out);
            for times in [0.5, 1.0, 2.0] {
                let sized = eye.transformed(Transform::scale(times, times).about(eye.at));
                sews_cleanly(&sized, &format!("{preset:?} {times}"));
            }
        }
        assert_eq!(EyePreset::ALL.len(), 16);
        assert_eq!(EyePreset::RealisticBlue.style(), EyeStyle::Realistic);
        assert_eq!(EyePreset::MagicalGirl.style(), EyeStyle::Anime);
        assert_eq!(EyePreset::Snake.style(), EyeStyle::Cat);
        // A cat's are slits; the magical girl's has lashes under it; the
        // realistic blue eye has its fibers.
        assert!(EyePreset::Snake.eye(Point::ZERO).pupil_slit);
        assert!(EyePreset::MagicalGirl.eye(Point::ZERO).lower_lashes);
        let blue = EyePreset::RealisticBlue.eye(Point::ZERO);
        assert!(blue.made().keys().contains(&"fibers"));
    }

    /// Where a part is along the way `degrees` from `at` (from the right,
    /// turning down, as the cloth's y goes): where it begins and where it
    /// ends, by steps of a fiftieth of a millimetre out to `most`. None,
    /// where none of it is that way.
    fn along_way(area: &Area, at: Point, degrees: f64, most: f64) -> Option<(f64, f64)> {
        const STEP: f64 = 0.02;
        let way = Point::from_angle(degrees.to_radians());
        let steps = (most / STEP).ceil() as usize;
        let inside: Vec<f64> = (0..=steps)
            .map(|k| k as f64 * STEP)
            .filter(|r| area.contains(at + way * *r))
            .collect();
        Some((*inside.first()?, *inside.last()?))
    }

    /// How far an edge goes in and out, way after way: its spread (the
    /// farthest less the nearest) and how many times it crosses halfway
    /// between them.
    fn in_and_out(reach: &[f64]) -> (f64, usize) {
        let (least, most) = (reach.iter()).fold((f64::MAX, f64::MIN), |(least, most), r| (least.min(*r), most.max(*r)));
        let half = (least + most) / 2.0;
        let crossed = (reach.windows(2))
            .filter(|pair| (pair[0] > half) != (pair[1] > half))
            .count();
        (most - least, crossed)
    }

    #[test]
    fn a_shaded_iriss_bands_meet_in_long_and_short_stitches() {
        // A person's eye at 28 x 14 (three bands), and at 40 x 20 (four),
        // and a cartoon one shaded: no lights, for nothing to be over the
        // bands.
        let real = |width: f64, height: f64| {
            let mut eye = eye(EyeStyle::Realistic, width, height);
            eye.highlights = 0;
            eye
        };
        let mut cartoon = eye(EyeStyle::Cartoon, 20.0, 26.0);
        (cartoon.iris_shading, cartoon.highlights, cartoon.pupil_size) = (IrisShading::Outward, 0, 0.4);
        // (Either side of the iris, where the lids don't cut its bands.)
        let sides: [Vec<f64>; 2] = [
            (-35..=35).map(f64::from).collect(),
            (145..=215).map(f64::from).collect(),
        ];
        for (eye, count) in [(real(28.0, 14.0), 3), (real(40.0, 20.0), 4), (cartoon, 3)] {
            let made = eye.made();
            let bands: Vec<Area> = (made.parts_of(EyePart::Iris).into_iter())
                .filter_map(Object::covered)
                .collect();
            assert_eq!(bands.len(), count, "{:?}", eye.style);
            for (nth, pair) in bands.windows(2).enumerate() {
                let (outer, inner) = (&pair[0], &pair[1]);
                for ways in &sides {
                    let said = format!(
                        "{:?} {} x {}, bands {nth} and {}",
                        eye.style,
                        eye.width,
                        eye.height,
                        nth + 1
                    );
                    let edges = |area: &Area| -> Vec<(f64, f64)> {
                        (ways.iter())
                            .map(|way| along_way(area, eye.at, *way, 12.0).expect("a band all round"))
                            .collect()
                    };
                    // The inner band reaches out into the one before it
                    // further and less far by turns, half a millimetre and
                    // more apart; and the one before reaches in between,
                    // under it: their edge is toothed, not a ring.
                    let out: Vec<f64> = edges(inner).into_iter().map(|(_, to)| to).collect();
                    let back: Vec<f64> = edges(outer).into_iter().map(|(from, _)| from).collect();
                    let (spread, crossed) = in_and_out(&out);
                    assert!(spread >= 0.5 && crossed >= 4, "{said}: out {spread} {crossed}");
                    let (spread, crossed) = in_and_out(&back);
                    assert!(spread >= 0.4 && crossed >= 4, "{said}: back {spread} {crossed}");
                    // (Under it all the way, so no cloth shows between.)
                    for (back, out) in back.iter().zip(&out) {
                        assert!(back + 0.1 < *out, "{said}: {back} {out}");
                    }
                }
            }
        }
    }

    #[test]
    fn lashes_under_the_eye_come_long_and_many_enough_to_read_when_sewn() {
        // As each style that has them comes, switched on: more of them and
        // longer than a millimetre and a bit, each sewn out from the lid
        // nearly as far as it's long.
        for (style, count, long) in [
            (EyeStyle::Cartoon, 4, 1.8),
            (EyeStyle::Realistic, 6, 2.2),
            (EyeStyle::Anime, 3, 2.0),
        ] {
            let mut lashed = Eye::of(style);
            lashed.lower_lashes = true;
            assert!(
                lashed.lower_lash_count >= count && lashed.lower_lash_length >= long,
                "{style:?}: {} of {}",
                lashed.lower_lash_count,
                lashed.lower_lash_length
            );
            let made = lashed.made();
            let lashes = made.part(EyePart::LowerLashes).expect("lashes under it");
            let lid = polyline::closed(&lashed.opening().flatten(0.01)[0].points);
            let off = |p: &Point| polyline::nearest(&lid, *p).unwrap().distance;
            let line = &lashes.path.flatten(0.01)[0].points;
            let tips: Vec<f64> = (line.windows(3))
                .filter(|trio| off(&trio[1]) > 0.3 && off(&trio[1]) > off(&trio[0]) && off(&trio[1]) > off(&trio[2]))
                .map(|trio| off(&trio[1]))
                .collect();
            assert_eq!(tips.len() as u32, lashed.lower_lash_count, "{style:?}");
            assert!(tips.iter().all(|tip| *tip >= 0.7 * long), "{style:?}: {tips:?}");
            sews_cleanly(&lashed, &format!("{style:?} with lashes under it"));
        }
        // The presets that have them, likewise.
        for (preset, count, long) in [(EyePreset::RealisticBlue, 7, 2.6), (EyePreset::MagicalGirl, 3, 1.8)] {
            let eye = preset.eye(Point::ZERO);
            assert!(eye.lower_lashes, "{preset:?}");
            assert!(
                eye.lower_lash_count >= count && eye.lower_lash_length >= long,
                "{preset:?}: {} of {}",
                eye.lower_lash_count,
                eye.lower_lash_length
            );
        }
        // An eye kept with its own keeps them.
        let kept: Eye = serde_json::from_str(
            r#"{"style":"realistic","width":28.0,"height":14.0,"lower_lashes":true,"lower_lash_count":4,"lower_lash_length":1.2}"#,
        )
        .unwrap();
        assert_eq!((kept.lower_lash_count, kept.lower_lash_length), (4, 1.2));
    }

    #[test]
    fn a_slit_too_narrow_for_satin_is_sewn_as_a_line_down_its_middle() {
        // A cat's slit set as thin as a hair, and a snake's at half its
        // size: neither left out, each a running stitch sewn three times
        // over down the slit's middle, in the pupil's thread, nearly as
        // tall as the slit would be and inside the opening.
        let mut hair = eye(EyeStyle::Cat, 8.0, 7.0);
        hair.pupil_size = 0.05;
        let snake = EyePreset::Snake.eye(pt(3.0, -2.0));
        let small = snake.transformed(Transform::scale(0.5, 0.5).about(snake.at));
        for (eye, said) in [(&hair, "hair"), (&small, "small snake")] {
            let made = eye.made();
            assert!(!made.left_out.contains(&EyePart::Pupil), "{said}: {:?}", made.left_out);
            let pupil = made.part(EyePart::Pupil).expect("a pupil");
            assert_eq!(beans(pupil), Some(3), "{said}");
            assert_eq!(pupil.thread, eye.pupil_thread.color);
            let line = pupil.path.tight_bounds();
            let tall = 2.0 * SLIT_TALL * eye.height / 2.0;
            assert!(line.width() < 0.05 && line.height() > 0.6 * tall, "{said}: {line:?}");
            assert!((line.center().x - eye.at.x).abs() < 0.05, "{said}: {line:?}");
            let points = &pupil.path.flatten(0.01)[0].points;
            let whole = opening(eye).offset(-0.2);
            assert!(points.iter().all(|p| whole.contains(*p)), "{said}");
            sews_cleanly(eye, said);
        }
        // Looking aside, it goes with the iris and stays inside.
        let mut aside = hair.clone();
        aside.look = pt(0.8, -0.5);
        let line = aside.made().part(EyePart::Pupil).expect("a pupil").path.clone();
        assert!(line.tight_bounds().center().x > aside.at.x + 0.5);
        let whole = opening(&aside).offset(-0.2);
        assert!(line.flatten(0.01)[0].points.iter().all(|p| whole.contains(*p)));
        // Where it's as wide as a satin sews cleanly, from 1.7 mm (a slit
        // averages two thirds of its widest, and a satin a millimetre and
        // more), it's a satin as wide as it's set; under that, a line.
        let mut cat = eye(EyeStyle::Cat, 16.0, 12.0);
        let wide = |eye: &Eye| 2.0 * 0.4 * eye.pupil_size * eye.width / 2.0;
        cat.pupil_size = 1.75 / (0.4 * 16.0);
        assert!((wide(&cat) - 1.75).abs() < 1e-9);
        let made = cat.made();
        let slit = made.part(EyePart::Pupil).unwrap();
        assert!(satin(slit, SatinColumn::Rails), "{:?}", slit.stitch);
        assert!(
            (slit.path.tight_bounds().width() - 1.75).abs() < 0.05,
            "{:?}",
            slit.path.tight_bounds()
        );
        sews_cleanly(&cat, "a slit 1.75 wide");
        cat.pupil_size = 1.65 / (0.4 * 16.0);
        assert_eq!(beans(cat.made().part(EyePart::Pupil).unwrap()), Some(3));
        sews_cleanly(&cat, "a slit 1.65 wide");
    }

    #[test]
    fn a_persons_eye_has_a_crease_over_its_upper_lid() {
        // As it comes: a line in the line's thread, over the upper lid's
        // line and clear of it, along most of the eye and within its
        // width, not far above it; sewn after the lashes, before the
        // lid's line.
        let real = eye(EyeStyle::Realistic, 28.0, 14.0);
        assert!(real.crease);
        let made = real.made();
        let keys = made.keys();
        assert!(in_order(&keys, &["lower_lid", "crease", "outline"]), "{keys:?}");
        assert!(made.left_out.is_empty(), "{:?}", made.left_out);
        let crease = made.part(EyePart::Crease).expect("a crease");
        assert_eq!(crease.thread, real.outline_thread.color);
        assert!(beans(crease).is_some(), "{:?}", crease.stitch);
        let points = &crease.path.flatten(0.01)[0].points;
        let lid = covered(&made, EyePart::Outline);
        assert!(
            points.iter().all(|p| !lid.offset(0.5).contains(*p)),
            "on the lid's line"
        );
        let top = lid.bounds().min.y;
        let line = crease.path.tight_bounds();
        assert!(line.max.y < real.at.y, "{line:?}");
        assert!(
            line.min.y > top - 0.3 * real.height && line.min.y < top,
            "{line:?}, the lid's top at {top}"
        );
        assert!(line.width() > 0.6 * real.width, "{line:?}");
        assert!(line.min.x > real.at.x - real.width / 2.0 && line.max.x < real.at.x + real.width / 2.0);
        sews_cleanly(&real, "a person's eye");
        // Its presets have it.
        for preset in [EyePreset::RealisticBrown, EyePreset::RealisticBlue] {
            assert!(
                preset.eye(Point::ZERO).made().part(EyePart::Crease).is_some(),
                "{preset:?}"
            );
        }
        // Turned over top to bottom, it's under the eye, as the lid is.
        let flopped = Eye {
            flop: true,
            ..real.clone()
        };
        let line = flopped.made().part(EyePart::Crease).unwrap().path.tight_bounds();
        assert!(line.min.y > real.at.y, "{line:?}");
        // Switched off, none; with no line round the eye, none, as it's
        // the lid's (and nothing's said of it).
        let off = Eye {
            crease: false,
            ..real.clone()
        };
        assert!(!off.made().keys().contains(&"crease"));
        let unlined = Eye {
            outline: false,
            ..real.clone()
        };
        let made = unlined.made();
        assert!(!made.keys().contains(&"crease") && !made.left_out.contains(&EyePart::Crease));
        // Too small for it (under 8 mm the smaller way), left out and said.
        let small = eye(EyeStyle::Realistic, 14.0, 7.0);
        let made = small.made();
        assert!(!made.keys().contains(&"crease") && made.left_out.contains(&EyePart::Crease));
        assert!(
            eye(EyeStyle::Realistic, 16.0, 8.0)
                .made()
                .part(EyePart::Crease)
                .is_some()
        );
        // No other style has one, asked or not.
        for style in EyeStyle::ALL.into_iter().filter(|style| *style != EyeStyle::Realistic) {
            assert!(!Eye::of(style).crease, "{style:?}");
            let asked = Eye {
                crease: true,
                ..Eye::of(style)
            };
            assert!(!asked.made().keys().contains(&"crease"), "{style:?}");
        }
        // Kept, it's read back; an eye kept before it is read with none.
        let kept = serde_json::to_string(&real).unwrap();
        assert!(kept.contains(r#""crease":true"#), "{kept}");
        let before: Eye = serde_json::from_str(r#"{"style":"realistic","width":28.0,"height":14.0}"#).unwrap();
        assert!(!before.crease && !before.made().keys().contains(&"crease"));
        assert_eq!(EyePart::of("crease"), Some(EyePart::Crease));
        assert_eq!(part_name("crease"), "Lid Crease");
    }

    #[test]
    fn every_new_preset_and_shaded_style_sews_cleanly_from_small_to_large() {
        // (The presets of a person's, an anime and a cat's eye, which have
        // what's since 0.3.16; those before it are as 0.3.15 made them.
        // Each at its size, smaller and larger: at some sizes between
        // these, one of them has a fill a hair over what the checks call
        // dense, as it had before its iris's bands were toothed.)
        let presized = [0.4, 0.5, 1.0, 1.5, 2.0];
        let sizes = [0.4, 0.55, 0.7, 0.85, 1.0, 1.2, 1.5, 2.0, 2.6, 3.2];
        let new = [
            EyePreset::RealisticBrown,
            EyePreset::RealisticBlue,
            EyePreset::MagicalGirl,
            EyePreset::AnimeHero,
            EyePreset::TabbyCat,
            EyePreset::Snake,
        ];
        for preset in new {
            let eye = preset.eye(pt(2.0, 1.0));
            for times in presized {
                let sized = eye.transformed(Transform::scale(times, times).about(eye.at));
                checks_clean(&sized, &format!("{preset:?} {times}"));
            }
        }
        for style in [EyeStyle::Realistic, EyeStyle::Anime, EyeStyle::Cat] {
            for shading in [IrisShading::Outward, IrisShading::Inward] {
                let mut eye = Eye::of(style);
                (eye.iris_shading, eye.lower_lashes, eye.fibers) = (shading, true, true);
                for times in sizes {
                    let sized = eye.transformed(Transform::scale(times, times).about(eye.at));
                    checks_clean(&sized, &format!("{style:?} {shading:?} {times}"));
                }
            }
        }
    }

    // Since 0.3.17: a pupil's level slit and rounded bar (item 84).

    /// An eye of a style the smaller way `across` mm, its pupil in a shape.
    fn pupilled(style: EyeStyle, across: f64, shape: PupilShape) -> Eye {
        let (wide, high) = style.usual();
        let times = across / wide.min(high);
        eye(style, wide * times, high * times).with_pupil_shape(shape)
    }

    #[test]
    fn a_level_slit_and_a_rounded_bar_pupil_are_their_shapes_inside_the_iris() {
        for style in [
            EyeStyle::Cat,
            EyeStyle::Animal,
            EyeStyle::Cartoon,
            EyeStyle::Realistic,
            EyeStyle::Anime,
        ] {
            for across in [9.0, 14.0, 24.0] {
                let said = format!("{style:?} {across}");
                // A level slit: lying level, much longer than thick, about
                // the iris's middle and inside it.
                // (One too thin for a satin is a level line, as a hair-thin
                // upright slit is a line.)
                let level = pupilled(style, across, PupilShape::HorizontalSlit);
                let made = level.made();
                let sewn = made.part(EyePart::Pupil).expect("a pupil");
                let drawn = level.drawn(level.width / 2.0, level.height / 2.0);
                let bounds = sewn.path.tight_bounds();
                assert!(bounds.width() > 3.0 * bounds.height(), "{said} level: {bounds:?}");
                let iris_at = level.at + drawn.iris_at;
                assert!(bounds.center().distance(iris_at) < 0.1, "{said} level: {bounds:?}");
                let iris = round(iris_at, drawn.iris_radii).offset(0.05);
                if beans(sewn) == Some(3) {
                    let line = &sewn.path.flatten(0.01)[0].points;
                    assert!(line.iter().all(|p| iris.contains(*p)), "{said} level line");
                } else {
                    let pupil = covered(&made, EyePart::Pupil);
                    assert!(pupil.difference(&iris).area() < 1e-3, "{said} level");
                }
                sews_cleanly(&level, &format!("{said} level"));
                // A rounded bar: wider than tall, its sides straight and its
                // corners rounded off.
                let bar = pupilled(style, across, PupilShape::RoundedRectangle);
                let made = bar.made();
                let pupil = covered(&made, EyePart::Pupil);
                let bounds = pupil.bounds();
                assert!(bounds.width() > 1.3 * bounds.height(), "{said} bar: {bounds:?}");
                let (half_w, half_h) = (bounds.width() / 2.0, bounds.height() / 2.0);
                let c = bounds.center();
                for (x, y) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                    let side = pt(c.x + x * (half_w - 0.15), c.y + y * (half_h - 0.15));
                    assert!(pupil.contains(side), "{said} bar: its side at {side:?}");
                }
                // (A side straight: inside near its end, where an oval's
                // edge has long turned in.)
                let straight = pt(c.x + half_w - 0.15, c.y + 0.4 * half_h);
                assert!(pupil.contains(straight), "{said} bar: straight at {straight:?}");
                for (x, y) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
                    let corner = pt(c.x + x * (half_w - 0.1), c.y + y * (half_h - 0.1));
                    assert!(!pupil.contains(corner), "{said} bar: its corner at {corner:?}");
                }
                let iris = round(iris_at, drawn.iris_radii).offset(0.05);
                assert!(pupil.difference(&iris).area() < 1e-3, "{said} bar");
                sews_cleanly(&bar, &format!("{said} bar"));
            }
        }
    }

    #[test]
    fn a_level_slit_and_a_rounded_bar_go_with_the_iris_where_the_eye_looks() {
        for shape in [PupilShape::HorizontalSlit, PupilShape::RoundedRectangle] {
            for style in [EyeStyle::Cat, EyeStyle::Cartoon, EyeStyle::Cute] {
                let ahead = pupilled(style, 14.0, shape);
                let mut aside = ahead.clone();
                aside.look = pt(0.8, -0.5);
                let at = |eye: &Eye| covered(&eye.made(), EyePart::Pupil).bounds().center();
                let drawn = |eye: &Eye| eye.drawn(eye.width / 2.0, eye.height / 2.0).pupil_at;
                let moved = at(&aside) - at(&ahead);
                let meant = drawn(&aside) - drawn(&ahead);
                assert!(meant.x > 0.5, "{shape:?} {style:?}: {meant:?}");
                // (Moved the way the iris goes, and, where the opening cuts
                // off its far end, not as far: its middle is then nearer.)
                assert!(
                    moved.x > 0.25 * meant.x && moved.x < meant.x + 0.35 && (moved.y - meant.y).abs() < 0.35,
                    "{shape:?} {style:?}: {moved:?}, {meant:?}"
                );
                let whole = opening(&aside).offset(0.05);
                let pupil = covered(&aside.made(), EyePart::Pupil);
                assert!(pupil.contains(aside.at + drawn(&aside)), "{shape:?} {style:?}");
                assert!(pupil.difference(&whole).area() < 1e-3, "{shape:?} {style:?}");
                sews_cleanly(&aside, &format!("{shape:?} {style:?} aside"));
            }
        }
    }

    #[test]
    fn a_level_slit_too_narrow_for_satin_is_sewn_as_a_level_line() {
        // As thin as a hair: a running stitch three times over along the
        // slit's middle, level, nearly as long as the slit, in the pupil's
        // thread and inside the opening; and so where it's 1.65 mm thick,
        // and a satin from 1.7, as an upright slit is.
        let mut hair = pupilled(EyeStyle::Cat, 7.0, PupilShape::HorizontalSlit);
        hair.pupil_size = 0.05;
        let made = hair.made();
        assert!(!made.left_out.contains(&EyePart::Pupil), "{:?}", made.left_out);
        let pupil = made.part(EyePart::Pupil).expect("a pupil");
        assert_eq!(beans(pupil), Some(3));
        assert_eq!(pupil.thread, hair.pupil_thread.color);
        let line = pupil.path.tight_bounds();
        let long = 2.0 * SLIT_TALL * hair.width / 2.0;
        assert!(line.height() < 0.05 && line.width() > 0.6 * long, "{line:?}");
        let whole = opening(&hair).offset(-0.2);
        assert!(pupil.path.flatten(0.01)[0].points.iter().all(|p| whole.contains(*p)));
        sews_cleanly(&hair, "hair");
        // A bar as thin, the same (a fill too small to hold a row, or a
        // satin too narrow, otherwise).
        for across in [4.0, 9.0] {
            let mut bar = pupilled(EyeStyle::Cartoon, across, PupilShape::RoundedRectangle);
            bar.pupil_size = if across < 5.0 { bar.pupil_size } else { 0.2 };
            let line = bar.made().part(EyePart::Pupil).cloned().expect("a pupil");
            assert_eq!(beans(&line), Some(3), "{across}");
            assert!(line.path.tight_bounds().height() < 0.05, "{across}");
            checks_clean(&bar, &format!("a thin bar {across}"));
        }
        let mut cat = pupilled(EyeStyle::Cat, 12.0, PupilShape::HorizontalSlit);
        let thick = |eye: &Eye| 2.0 * 0.4 * eye.pupil_size * eye.height / 2.0;
        cat.pupil_size = 1.75 / (0.4 * cat.height);
        assert!((thick(&cat) - 1.75).abs() < 1e-9);
        let slit = cat.made().part(EyePart::Pupil).cloned().unwrap();
        assert!(satin(&slit, SatinColumn::Rails), "{:?}", slit.stitch);
        assert!(
            (slit.path.tight_bounds().height() - 1.75).abs() < 0.05,
            "{:?}",
            slit.path.tight_bounds()
        );
        sews_cleanly(&cat, "a level slit 1.75 thick");
        cat.pupil_size = 1.65 / (0.4 * cat.height);
        assert_eq!(beans(cat.made().part(EyePart::Pupil).unwrap()), Some(3));
        sews_cleanly(&cat, "a level slit 1.65 thick");
    }

    #[test]
    fn a_pupils_shape_since_0_3_17_is_kept_in_the_file_and_the_others_as_they_were() {
        for (shape, key) in [
            (PupilShape::HorizontalSlit, "horizontal_slit"),
            (PupilShape::RoundedRectangle, "rounded_rectangle"),
        ] {
            let eye = pupilled(EyeStyle::Cat, 12.0, shape);
            assert_eq!(eye.pupil_shape_sewn(), shape);
            let kept = serde_json::to_value(&eye).unwrap();
            assert_eq!(kept["pupil_shape"], key);
            let read: Eye = serde_json::from_value(kept).unwrap();
            assert_eq!(read, eye);
            assert_eq!(read.pupil_shape_sewn(), shape);
        }
        // Round, oval and an upright slit are kept as 0.3.16 kept them,
        // with nothing more written; so is every style as it comes.
        for shape in [PupilShape::Round, PupilShape::Oval, PupilShape::Slit] {
            for style in [EyeStyle::Cat, EyeStyle::Cartoon] {
                let eye = pupilled(style, 12.0, shape);
                let kept = serde_json::to_value(&eye).unwrap();
                assert!(kept.get("pupil_shape").is_none(), "{shape:?} {style:?}: {kept}");
                assert_eq!(kept["pupil_slit"], shape == PupilShape::Slit);
                let read: Eye = serde_json::from_value(kept).unwrap();
                assert_eq!(read.pupil_shape_sewn(), shape, "{style:?}");
            }
        }
        for style in EyeStyle::ALL {
            let kept = serde_json::to_value(Eye::of(style)).unwrap();
            assert!(kept.get("pupil_shape").is_none(), "{style:?}");
        }
        // One of 0.3.16's set in the new field is read as 0.3.16 keeps it.
        let mut odd = Eye::of(EyeStyle::Cartoon);
        odd.pupil_shape = Some(PupilShape::Slit);
        let sound = odd.sound();
        assert_eq!((sound.pupil_shape, sound.pupil_slit), (None, true));
        // A slit made level and round again is as it was.
        let cartoon = Eye::of(EyeStyle::Cartoon);
        let back = (cartoon.with_pupil_shape(PupilShape::HorizontalSlit)).with_pupil_shape(PupilShape::Round);
        assert_eq!(back, cartoon);
    }

    #[test]
    fn a_level_slit_and_a_rounded_bar_are_sewn_the_same_a_hair_larger_or_smaller() {
        for shape in [PupilShape::HorizontalSlit, PupilShape::RoundedRectangle] {
            for (style, across) in [
                (EyeStyle::Cat, 9.0),
                (EyeStyle::Cartoon, 16.0),
                (EyeStyle::Realistic, 31.0),
            ] {
                let sewn = |by: f64| {
                    let mut design = Design::new("eye");
                    let eye = pupilled(style, across * (1.0 + by), shape);
                    design.add(eye.made().part(EyePart::Pupil).cloned().unwrap());
                    let plan = plan::plan(&design);
                    plan.runs().flat_map(|run| run.points.clone()).collect::<Vec<Point>>()
                };
                let at = sewn(0.0);
                for by in [-1e-12, 1e-12] {
                    let other = sewn(by);
                    assert_eq!(at.len(), other.len(), "{shape:?} {style:?} {by}");
                    let off = (at.iter().zip(&other)).map(|(a, b)| a.distance(*b)).fold(0.0, f64::max);
                    assert!(off < 1e-6, "{shape:?} {style:?} {by}: {off}");
                }
            }
        }
    }

    // Since 0.3.17: an iris's patterns, its inner ring and how wide its
    // rim is (item 82), the Flow Run's among them (item 85).

    /// An eye of a style the smaller way `across` mm, its iris in a
    /// pattern.
    fn patterned(style: EyeStyle, across: f64, pattern: IrisPattern) -> Eye {
        let (wide, high) = style.usual();
        let times = across / wide.min(high);
        eye(style, wide * times, high * times).with_iris_pattern(pattern)
    }

    /// The points a part is sewn through, sewn by itself.
    fn sewn_points(object: &Object) -> Vec<Point> {
        let mut design = Design::new("eye");
        design.add(object.clone());
        plan::plan(&design).runs().flat_map(|run| run.points.clone()).collect()
    }

    const TEXTURED: [IrisPattern; 5] = [
        IrisPattern::Radial,
        IrisPattern::NaturalFibres,
        IrisPattern::Spiral,
        IrisPattern::TwoTone,
        IrisPattern::IrregularFibres,
    ];

    #[test]
    fn an_iris_pattern_since_0_3_17_is_kept_in_the_file_and_0_3_16s_fibers_as_they_were() {
        // Radial is 0.3.16's fibers, kept as they were; the others in
        // their own field.
        let radial = patterned(EyeStyle::Cartoon, 24.0, IrisPattern::Radial);
        assert!(radial.fibers && radial.iris_pattern.is_none());
        let kept = serde_json::to_value(&radial).unwrap();
        assert!(kept.get("iris_pattern").is_none(), "{kept}");
        assert_eq!(kept["fibers"], true);
        for (pattern, key) in [
            (IrisPattern::NaturalFibres, "natural_fibres"),
            (IrisPattern::Spiral, "spiral"),
            (IrisPattern::TwoTone, "two_tone"),
            (IrisPattern::IrregularFibres, "irregular_fibres"),
        ] {
            let eye = patterned(EyeStyle::Cartoon, 24.0, pattern);
            assert_eq!(eye.iris_pattern_sewn(), pattern);
            assert!(!eye.fibers);
            let kept = serde_json::to_value(&eye).unwrap();
            assert_eq!(kept["iris_pattern"], key);
            let read: Eye = serde_json::from_value(kept).unwrap();
            assert_eq!(read, eye);
        }
        let solid = radial.with_iris_pattern(IrisPattern::Solid);
        assert_eq!(solid.iris_pattern_sewn(), IrisPattern::Solid);
        assert!(!solid.fibers && solid.iris_pattern.is_none());
        // What's set of it is kept, and nothing's written where nothing's
        // set: every style as it comes, and an eye read with none of it.
        let mut set = patterned(EyeStyle::Realistic, 30.0, IrisPattern::Spiral);
        (set.texture_amount, set.texture_variation) = (Some(0.6), Some(0.5));
        (set.fibre_spacing, set.fibre_length, set.spiral_turn) = (Some(1.1), Some(0.7), Some(-40.0));
        (set.inner_ring, set.limbus_width) = (true, Some(0.8));
        let read: Eye = serde_json::from_value(serde_json::to_value(&set).unwrap()).unwrap();
        assert_eq!(read, set);
        let new = [
            "iris_pattern",
            "texture_amount",
            "texture_variation",
            "fibre_spacing",
            "fibre_length",
            "spiral_turn",
            "inner_ring",
            "limbus_width",
        ];
        for style in EyeStyle::ALL {
            let kept = serde_json::to_value(Eye::of(style)).unwrap();
            for key in new {
                assert!(kept.get(key).is_none(), "{style:?}: {key}");
            }
        }
        for preset in EyePreset::ALL {
            let kept = serde_json::to_value(preset.eye(pt(0.0, 0.0))).unwrap();
            for key in new {
                assert!(kept.get(key).is_none(), "{preset:?}: {key}");
            }
        }
        // One of 0.3.16's set in the new field is read as 0.3.16 keeps it.
        let mut odd = Eye::of(EyeStyle::Cartoon);
        odd.iris_pattern = Some(IrisPattern::Radial);
        let sound = odd.sound();
        assert_eq!((sound.iris_pattern, sound.fibers), (None, true));
    }

    #[test]
    fn a_radial_iris_set_to_0_3_16s_own_numbers_is_its_fibers_as_they_were() {
        for (style, across) in [
            (EyeStyle::Cartoon, 24.0),
            (EyeStyle::Realistic, 30.0),
            (EyeStyle::Anime, 40.0),
            (EyeStyle::Cat, 26.0),
        ] {
            let radial = patterned(style, across, IrisPattern::Radial);
            assert!(radial.fibers && radial.iris_pattern.is_none());
            let fibers = radial.made().part(EyePart::Fibers).cloned().expect("fibers");
            assert_eq!(fibers.thread, shade_of(radial.iris_thread.color));
            let texture = radial.texture();
            assert_eq!(
                (texture.amount, texture.variation, texture.spacing, texture.length),
                (1.0, FIBER_VARIATION, FIBER_APART, FIBER_REACH_MEAN)
            );
            let set = Eye {
                texture_amount: Some(1.0),
                texture_variation: Some(FIBER_VARIATION),
                fibre_spacing: Some(FIBER_APART),
                fibre_length: Some(FIBER_REACH_MEAN),
                ..radial.clone()
            };
            let again = set.made().part(EyePart::Fibers).cloned().expect("fibers");
            let (one, other) = (fibers.path.flatten(0.001), again.path.flatten(0.001));
            assert_eq!(one[0].points.len(), other[0].points.len(), "{style:?}");
            let off = (one[0].points.iter().zip(&other[0].points))
                .map(|(a, b)| a.distance(*b))
                .fold(0.0, f64::max);
            assert!(off < 1e-9, "{style:?}: {off}");
        }
    }

    #[test]
    fn each_iris_pattern_is_sewn_inside_the_iris_and_clear_of_the_pupil() {
        for pattern in TEXTURED {
            for (style, across) in [
                (EyeStyle::Cartoon, 24.0),
                (EyeStyle::Realistic, 30.0),
                (EyeStyle::Anime, 28.0),
                (EyeStyle::Animal, 22.0),
            ] {
                let said = format!("{pattern:?} {style:?} {across}");
                let eye = patterned(style, across, pattern);
                let made = eye.made();
                assert!(!made.left_out.contains(&EyePart::Fibers), "{said}: {:?}", made.left_out);
                let texture = made.part(EyePart::Fibers).expect("a texture");
                // In the Flow Run where it fits; 0.3.16's fibers, and a
                // collar's, out from under the pupil and back.
                assert_eq!(matches!(texture.stitch, Stitch::Flow(_)), pattern.flowing(), "{said}");
                let thread = match pattern {
                    IrisPattern::Radial => shade_of(eye.iris_thread.color),
                    _ => eye.iris_thread_2.color,
                };
                assert_eq!(texture.thread, thread, "{said}");
                let drawn = eye.drawn(eye.width / 2.0, eye.height / 2.0);
                let iris = round(eye.at + drawn.iris_at, drawn.iris_radii).offset(0.05);
                let pupil = covered(&made, EyePart::Pupil);
                let points = sewn_points(texture);
                assert!(points.len() > 30, "{said}: {}", points.len());
                assert!(points.iter().all(|p| iris.contains(*p)), "{said}: out of the iris");
                if pattern.flowing() {
                    // (Not into the pupil: none of it within a hair of its
                    // edge, where the needle would go in over and over.)
                    let near = pupil.offset(0.2);
                    assert!(points.iter().all(|p| !near.contains(*p)), "{said}: at the pupil");
                } else {
                    // (Out from under it, the thread between them under it.)
                    let under = pupil.offset(-0.1);
                    assert!(points.iter().any(|p| under.contains(*p)), "{said}");
                }
                sews_cleanly(&eye, &said);
            }
        }
    }

    #[test]
    fn a_spirals_fibers_turn_round_the_pupil_the_way_its_turn_says() {
        let way = |turn: f64| {
            let mut eye = patterned(EyeStyle::Cartoon, 30.0, IrisPattern::Spiral);
            eye.spiral_turn = Some(turn);
            let made = eye.made();
            let at = eye.at + eye.drawn(eye.width / 2.0, eye.height / 2.0).iris_at;
            let texture = made.part(EyePart::Fibers).expect("a spiral");
            let Stitch::Flow(flow) = &texture.stitch else {
                panic!("a Flow Run");
            };
            assert_eq!(flow.turn, turn);
            // Each stitch's way across the way out from the middle: on
            // the whole, one way round.
            let points = sewn_points(texture);
            let across: f64 = (points.windows(2))
                .map(|pair| {
                    let (out, going) = ((pair[0] - at).normalized(), (pair[1] - pair[0]).normalized());
                    // (How far it goes round, the way a clock's hands go
                    // on the cloth, where it goes out at all.)
                    let round = out.x * going.y - out.y * going.x;
                    if going.dot(out) > 0.0 { round } else { 0.0 }
                })
                .sum();
            across / points.len() as f64
        };
        let (one, other, none) = (way(40.0), way(-40.0), way(0.0));
        assert!(one > 0.1 && other < -0.1, "{one} {other}");
        assert!(none.abs() < one.abs() / 2.0, "{none} {one}");
    }

    #[test]
    fn irregular_fibres_begin_and_end_at_different_distances_from_the_pupil() {
        // Where each stroke of the Flow Run begins, as far out of the
        // pupil as a share of the ring: natural fibres from near the
        // pupil, irregular ones from all over it.
        let begun = |pattern: IrisPattern| {
            let eye = patterned(EyeStyle::Realistic, 34.0, pattern);
            let made = eye.made();
            let drawn = eye.drawn(eye.width / 2.0, eye.height / 2.0);
            let at = eye.at + drawn.iris_at;
            let texture = made.part(EyePart::Fibers).expect("a texture");
            let Stitch::Flow(flow) = &texture.stitch else {
                panic!("a Flow Run");
            };
            let params = flow.params();
            let (strokes, _) = crate::stitch::flow::drawn(&texture.area(), &params);
            assert!(strokes.len() > 20, "{pattern:?}: {}", strokes.len());
            let inner = drawn.pupil_radii.0.min(drawn.pupil_radii.1);
            let outer = drawn.iris_radii.0.min(drawn.iris_radii.1);
            let from: Vec<f64> = (strokes.iter())
                .map(|piece| (piece[0].distance(at) - inner) / (outer - inner))
                .collect();
            let mean = from.iter().sum::<f64>() / from.len() as f64;
            let spread = (from.iter().map(|d| (d - mean).powi(2)).sum::<f64>() / from.len() as f64).sqrt();
            (params.stroke, params.stroke_variation, spread)
        };
        let natural = begun(IrisPattern::NaturalFibres);
        let irregular = begun(IrisPattern::IrregularFibres);
        assert!(
            irregular.0 < natural.0 && irregular.1 > natural.1,
            "{natural:?} {irregular:?}"
        );
        assert!(irregular.2 > 0.1, "{irregular:?}");
    }

    #[test]
    fn how_much_texture_how_unlike_how_far_apart_and_how_long_change_the_fibers() {
        // 0.3.16's fibers, counted by their tips, and how far out they
        // reach.
        let tips = |eye: &Eye| {
            let made = eye.made();
            let at = eye.at + eye.drawn(eye.width / 2.0, eye.height / 2.0).iris_at;
            let fibers = made.part(EyePart::Fibers).expect("fibers");
            let line = &fibers.path.flatten(0.001)[0].points;
            let far: Vec<f64> = (1..line.len()).step_by(3).map(|i| line[i].distance(at)).collect();
            far
        };
        let base = Eye {
            highlights: 0,
            ..patterned(EyeStyle::Cartoon, 30.0, IrisPattern::Radial)
        };
        let all = tips(&base);
        let some = tips(&Eye {
            texture_amount: Some(0.5),
            ..base.clone()
        });
        assert!(
            (some.len() as f64 - all.len() as f64 / 2.0).abs() <= 1.0,
            "{} {}",
            some.len(),
            all.len()
        );
        let apart = tips(&Eye {
            fibre_spacing: Some(2.8),
            ..base.clone()
        });
        assert!(apart.len() < all.len() * 2 / 3, "{} {}", apart.len(), all.len());
        let mean = |far: &[f64]| far.iter().sum::<f64>() / far.len() as f64;
        let short = tips(&Eye {
            fibre_length: Some(0.4),
            ..base.clone()
        });
        assert!(mean(&short) < mean(&all) - 0.5, "{} {}", mean(&short), mean(&all));
        let spread = |far: &[f64]| {
            let m = mean(far);
            (far.iter().map(|d| (d - m).powi(2)).sum::<f64>() / far.len() as f64).sqrt()
        };
        let even = tips(&Eye {
            texture_variation: Some(0.0),
            ..base.clone()
        });
        let unlike = tips(&Eye {
            texture_variation: Some(1.0),
            ..base.clone()
        });
        let (even, all, unlike) = (spread(&even), spread(&all), spread(&unlike));
        assert!(even < all / 3.0 && unlike > 2.0 * all, "{even} {all} {unlike}");
        // A Flow Run's: closer, more strokes.
        let strokes = |eye: &Eye| {
            let made = eye.made();
            let texture = made.part(EyePart::Fibers).expect("a texture");
            let Stitch::Flow(flow) = &texture.stitch else {
                panic!("a Flow Run");
            };
            crate::stitch::flow::flow(&texture.area(), &flow.params()).strokes
        };
        let natural = patterned(EyeStyle::Cartoon, 30.0, IrisPattern::NaturalFibres);
        let closer = Eye {
            fibre_spacing: Some(0.6),
            ..natural.clone()
        };
        assert!(
            strokes(&closer) > strokes(&natural),
            "{} {}",
            strokes(&closer),
            strokes(&natural)
        );
        let less = Eye {
            texture_amount: Some(0.4),
            ..natural.clone()
        };
        assert!(
            strokes(&less) < strokes(&natural),
            "{} {}",
            strokes(&less),
            strokes(&natural)
        );
    }

    #[test]
    fn a_two_tone_iris_has_a_collar_of_its_second_thread_round_its_pupil() {
        let eye = patterned(EyeStyle::Realistic, 32.0, IrisPattern::TwoTone);
        let made = eye.made();
        let drawn = eye.drawn(eye.width / 2.0, eye.height / 2.0);
        let at = eye.at + drawn.iris_at;
        let collar = made.part(EyePart::Fibers).expect("a collar");
        assert_eq!(collar.thread, eye.iris_thread_2.color);
        let inner = drawn.pupil_radii.0.min(drawn.pupil_radii.1);
        let outer = drawn.iris_radii.0.min(drawn.iris_radii.1);
        let line = &collar.path.flatten(0.001)[0].points;
        let reach: Vec<f64> = (1..line.len())
            .step_by(3)
            .map(|i| (line[i].distance(at) - inner) / (outer - inner))
            .collect();
        assert!(reach.len() > 30, "{}", reach.len());
        assert!(reach.iter().all(|r| *r < 0.6), "{reach:?}");
        // More than a radial iris's, nearer each other, but no nearer at
        // the pupil's edge than two passes of each over the iris can be.
        let radial = patterned(EyeStyle::Realistic, 32.0, IrisPattern::Radial).made();
        let fibers = &radial.part(EyePart::Fibers).unwrap().path.flatten(0.001)[0].points;
        assert!(line.len() > fibers.len() * 5 / 4, "{} {}", line.len(), fibers.len());
        let edge = drawn.pupil_radii.0.max(drawn.pupil_radii.1);
        let most = std::f64::consts::TAU * edge / FIBER_EDGE_APART;
        assert!((line.len() / 3) as f64 <= most, "{} {most}", line.len() / 3);
        sews_cleanly(&eye, "two tone");
    }

    #[test]
    fn an_inner_ring_is_a_line_round_the_pupil_in_the_second_thread_where_theres_room() {
        let mut eye = patterned(EyeStyle::Cartoon, 24.0, IrisPattern::Solid);
        eye.inner_ring = true;
        let made = eye.made();
        let ring = made.part(EyePart::InnerRing).expect("an inner ring");
        assert_eq!(ring.thread, eye.iris_thread_2.color);
        assert_eq!(beans(ring), Some(3));
        // Sewn after the iris and before the pupil, a little way out of it.
        let keys = made.keys();
        assert!(in_order(&keys, &["iris", "inner_ring", "pupil"]), "{keys:?}");
        let pupil = covered(&made, EyePart::Pupil);
        let line = &ring.path.flatten(0.01)[0].points;
        assert!(
            line.iter()
                .all(|p| !pupil.contains(*p) && pupil.offset(INNER_RING_OUT + 0.1).contains(*p))
        );
        sews_cleanly(&eye, "an inner ring");
        // Too small for it: left out, and said.
        let small = Eye {
            inner_ring: true,
            ..patterned(EyeStyle::Cartoon, 10.0, IrisPattern::Solid)
        };
        let made = small.made();
        assert!(made.part(EyePart::InnerRing).is_none());
        assert!(made.left_out.contains(&EyePart::InnerRing), "{:?}", made.left_out);
    }

    #[test]
    fn the_rims_line_is_as_wide_as_its_set_or_as_0_3_16_had_it() {
        let wide = |eye: &Eye| {
            let made = eye.made();
            let rim = made.part(EyePart::Limbus).cloned().expect("a rim");
            match &rim.stitch {
                Stitch::Satin(satin) => satin.width,
                Stitch::Run(run) => f64::from(run.bean) * 0.1,
                _ => panic!("{:?}", rim.stitch),
            }
        };
        let mut eye = patterned(EyeStyle::Realistic, 34.0, IrisPattern::Solid);
        let was = eye.made();
        eye.limbus_width = Some(1.6);
        assert!((wide(&eye) - 1.6).abs() < 0.2, "{}", wide(&eye));
        eye.limbus_width = Some(0.3);
        assert_eq!(beans(eye.made().part(EyePart::Limbus).unwrap()), Some(1));
        eye.limbus_width = None;
        assert_eq!(eye.made(), was);
        sews_cleanly(
            &Eye {
                limbus_width: Some(1.6),
                ..eye.clone()
            },
            "a rim 1.6 wide",
        );
    }

    /// Each of an eye's parts by its key, the eye a part in `by` larger:
    /// where it reaches, its curves' handles too, and each point its
    /// line is drawn by (where its curves begin and end, and their
    /// handles).
    fn lines_of(eye: &Eye, by: f64) -> Vec<(&'static str, Rect, Vec<Point>)> {
        let eye = Eye {
            width: eye.width * (1.0 + by),
            height: eye.height * (1.0 + by),
            ..eye.clone()
        };
        let made = eye.made();
        (made.keys().into_iter())
            .zip(&made.parts)
            .map(|(key, (_, object))| {
                let mut points = Vec::new();
                for subpath in &object.path.subpaths {
                    points.push(subpath.start);
                    for segment in &subpath.segments {
                        match *segment {
                            Segment::Line(to) => points.push(to),
                            Segment::Quad(by, to) => points.extend([by, to]),
                            Segment::Cubic(out, back, to) => points.extend([out, back, to]),
                        }
                    }
                }
                (key, object.path.bounds(), points)
            })
            .collect()
    }

    /// What of an eye's `parts` is drawn another way a hair larger or
    /// smaller (`hairs`, each a part of the eye's size), by other points
    /// or reaching elsewhere: each said, with where and how far off.
    fn moved_by_a_hair(said: &str, eye: &Eye, parts: &[EyePart], hairs: &[f64]) -> Vec<String> {
        let at = lines_of(eye, 0.0);
        let mut moved = Vec::new();
        for by in hairs {
            let other = lines_of(eye, *by);
            let keys = |all: &[(&'static str, Rect, Vec<Point>)]| all.iter().map(|each| each.0).collect::<Vec<_>>();
            assert_eq!(keys(&at), keys(&other), "{said} {by}");
            for ((key, one, points), (_, two, others)) in at.iter().zip(&other) {
                let off = one.min.distance(two.min).max(one.max.distance(two.max));
                // (As many points, each where it is: or its curves are
                // cut at another place, and it's all another line.)
                let apart = match points.len() == others.len() {
                    true => (points.iter().zip(others)).fold(0.0, |far: f64, (a, b)| far.max(a.distance(*b))),
                    false => f64::INFINITY,
                };
                if parts.iter().any(|part| part.key() == *key) && apart >= 1e-6 {
                    let drawn = match apart.is_finite() {
                        true => format!("the points it's drawn by up to {apart:.4} mm from where they are"),
                        false => format!("drawn by {} points and not {}", others.len(), points.len()),
                    };
                    moved.push(format!(
                        "{said}, larger by {by:e} of its size: its {key} from {:.4?} to {:.4?} and not as it is, from \
                         {:.4?} to {:.4?}, {off:.4} mm off, {drawn}",
                        (two.min.x, two.min.y),
                        (two.max.x, two.max.y),
                        (one.min.x, one.min.y),
                        (one.max.x, one.max.y),
                    ));
                }
            }
        }
        moved
    }

    /// The line round an iris's rim is an arc of a round, or all of one:
    /// alike from either end. The curve first fitted to it strays as far
    /// at two places, one the other's mirror image, and it was cut at
    /// whichever the last place of a sine made the further: its curves
    /// then met at another point, and their handles reached a tenth of a
    /// millimetre and more another way, on the Mac, on Linux and on
    /// Windows each its own. Cut at the first of the two, an eye a hair
    /// larger or smaller has the same rim, and the same ring round its
    /// pupil. (The sampler's person's eye at 18 mm, which showed it; a
    /// preset's; a large one's; and a cartoon's, round all of its iris.)
    #[test]
    fn the_line_round_an_iriss_rim_is_the_same_a_hair_larger_or_smaller() {
        let sampled = Eye {
            width: 36.0,
            height: 18.0,
            ..Eye::of(EyeStyle::Realistic)
        };
        let mut ringed = patterned(EyeStyle::Cartoon, 31.9, IrisPattern::Radial);
        (ringed.limbus, ringed.inner_ring) = (true, true);
        let mut moved = Vec::new();
        // (Larger alone at 18 mm: a hair under, it's rightly made with a
        // band less, as its size says alike everywhere.)
        let (larger, either) = ([1e-12, 1e-13], [1e-12, -1e-12, 1e-13, -1e-13]);
        for (said, eye, hairs) in [
            ("a person's eye of 36 by 18 mm", sampled, &larger[..]),
            (
                "Realistic Blue",
                EyePreset::RealisticBlue.eye(pt(0.0, 0.0)),
                &either[..],
            ),
            (
                "a person's eye 55.7 mm high",
                patterned(EyeStyle::Realistic, 55.7, IrisPattern::Solid),
                &either[..],
            ),
            ("a cartoon's eye 31.9 mm across", ringed, &either[..]),
        ] {
            assert!(eye.made().part(EyePart::Limbus).is_some(), "{said}");
            moved.extend(moved_by_a_hair(
                said,
                &eye,
                &[EyePart::Limbus, EyePart::InnerRing],
                hairs,
            ));
        }
        assert!(moved.is_empty(), "{} moved:\n{}", moved.len(), moved.join("\n"));
    }

    /// A slit too narrow for a satin is a line along its middle, tried
    /// every twentieth of a millimetre of its length for where it's
    /// inside the opening: in as many steps as go into its length, and
    /// one more where that isn't a whole number of them. The sampler's
    /// cat's eye of 6 mm has a slit 5.4 mm long, 108 steps to the last
    /// place: a hair larger it was tried in 109, each a little shorter,
    /// and its line ended 0.002 mm further on. As many steps as go into
    /// it to a part in a thousand million is that many, a hair larger or
    /// smaller: the same line. (A level slit as long, since 0.3.17, too.)
    #[test]
    fn a_slit_sewn_as_a_line_is_the_same_a_hair_larger_or_smaller() {
        let cat = Eye::of(EyeStyle::Cat);
        let times = 6.0 / cat.width.min(cat.height);
        let upright = Eye {
            width: cat.width * times,
            height: cat.height * times,
            ..cat
        };
        let level = eye(EyeStyle::Cat, 6.0, 5.0).with_pupil_shape(PupilShape::HorizontalSlit);
        let mut moved = Vec::new();
        for (said, eye) in [
            ("a cat's eye 6 mm high", upright),
            ("a cat's eye 6 mm across, its slit level", level),
        ] {
            let made = eye.made();
            let pupil = made.part(EyePart::Pupil).expect("a pupil");
            assert_eq!(beans(pupil), Some(3), "{said}: a line");
            moved.extend(moved_by_a_hair(
                said,
                &eye,
                &[EyePart::Pupil],
                &[1e-12, -1e-12, 1e-13, -1e-13],
            ));
        }
        assert!(moved.is_empty(), "{} moved:\n{}", moved.len(), moved.join("\n"));
    }

    #[test]
    fn an_iris_pattern_is_left_out_and_said_where_the_eye_is_too_small_for_it() {
        for pattern in TEXTURED {
            let eye = patterned(EyeStyle::Cartoon, 14.0, pattern);
            let made = eye.made();
            assert!(made.part(EyePart::Fibers).is_none(), "{pattern:?}");
            assert!(made.left_out.contains(&EyePart::Fibers), "{pattern:?}");
        }
    }

    #[test]
    fn an_iris_pattern_is_sewn_the_same_a_hair_larger_or_smaller() {
        for pattern in TEXTURED {
            for (style, across) in [(EyeStyle::Cartoon, 26.0), (EyeStyle::Realistic, 33.0)] {
                let sewn = |by: f64| {
                    let eye = patterned(style, across * (1.0 + by), pattern);
                    sewn_points(eye.made().part(EyePart::Fibers).unwrap())
                };
                let at = sewn(0.0);
                for by in [-1e-12, 1e-12] {
                    let other = sewn(by);
                    assert_eq!(at.len(), other.len(), "{pattern:?} {style:?} {by}");
                    let off = (at.iter().zip(&other)).map(|(a, b)| a.distance(*b)).fold(0.0, f64::max);
                    assert!(off < 1e-6, "{pattern:?} {style:?} {by}: {off}");
                }
            }
        }
    }

    // Since 0.3.17: an eye's expression (item 80) and its eyebrow (item
    // 81).

    /// An eye of a style the smaller way `across` mm, with five lashes,
    /// set to an expression at an intensity.
    fn expressed(style: EyeStyle, across: f64, expression: Expression, k: f64) -> Eye {
        let (wide, high) = style.usual();
        let times = across / wide.min(high);
        let mut eye = eye(style, wide * times, high * times);
        (eye.lashes, eye.expression, eye.expression_intensity) = (5, Some(expression), Some(k));
        eye
    }

    /// How high the opening's upper and lower edges are `u` of the way
    /// from its inner corner to its outer, in its own frame.
    fn lids_at(eye: &Eye, u: f64) -> (f64, f64) {
        let x = eye.width / 2.0 * (2.0 * u - 1.0);
        let flat = eye.opening().flatten(0.001);
        let points: Vec<Point> = flat[0].points.iter().map(|p| *p - eye.at).collect();
        let mut ys: Vec<f64> = (points.windows(2))
            .filter_map(|pair| {
                let (p, q) = (pair[0], pair[1]);
                let (least, most) = (p.x.min(q.x), p.x.max(q.x));
                (x >= least && x <= most && most - least > 1e-9).then(|| p.y + (q.y - p.y) * (x - p.x) / (q.x - p.x))
            })
            .collect();
        ys.sort_by(f64::total_cmp);
        (ys[0], ys[ys.len() - 1])
    }

    /// How large a part is across, the wider way.
    fn across_of(made: &EyeMade, part: EyePart) -> f64 {
        let bounds = made.part(part).expect("the part").bounds();
        bounds.width().max(bounds.height())
    }

    #[test]
    fn neutral_at_any_intensity_is_the_eye_as_it_is() {
        let mut eyes: Vec<Eye> = EyeStyle::ALL.iter().map(|style| eye(*style, 30.0, 20.0)).collect();
        eyes.extend(EyePreset::ALL.iter().map(|preset| preset.eye(pt(1.0, 2.0))));
        for eye in eyes {
            let made = eye.made();
            for k in [0.0, 0.3, 0.5, 1.0] {
                let neutral = Eye {
                    expression: Some(Expression::Neutral),
                    expression_intensity: Some(k),
                    ..eye.clone()
                };
                assert_eq!(neutral.made(), made, "{:?} {k}", eye.style);
                assert_eq!(neutral.opening(), eye.opening());
            }
            // And any expression at none at all.
            for expression in Expression::ALL {
                let none = Eye {
                    expression: Some(expression),
                    expression_intensity: Some(0.0),
                    ..eye.clone()
                };
                assert_eq!(none.made(), made, "{:?} {expression:?}", eye.style);
            }
        }
    }

    #[test]
    fn each_expression_moves_the_lids_the_pupil_the_lights_and_the_lashes_its_own_way() {
        for style in [
            EyeStyle::Cartoon,
            EyeStyle::Realistic,
            EyeStyle::Anime,
            EyeStyle::Animal,
        ] {
            let at = |expression: Expression, k: f64| expressed(style, 30.0, expression, k);
            let neutral = at(Expression::Neutral, 0.5);
            let (made, said) = (neutral.made(), format!("{style:?}"));
            let pupil = across_of(&made, EyePart::Pupil);
            let light = across_of(&made, EyePart::Highlight);
            let lashes = across_of(&made, EyePart::Lashes);
            let lids = |eye: &Eye| [0.2, 0.5, 0.8].map(|u| lids_at(eye, u));
            let still = lids(&neutral);
            // (Up is less: the cloth's y goes down.)
            let higher = |a: f64, b: f64| a < b - 0.05;
            for k in [0.5, 1.0] {
                let happy = at(Expression::Happy, k);
                let moved = lids(&happy);
                assert!(higher(moved[1].1, still[1].1), "{said} happy {k}: {moved:?} {still:?}");
                assert!(across_of(&happy.made(), EyePart::Pupil) > pupil, "{said} happy");
                assert!(across_of(&happy.made(), EyePart::Highlight) > light, "{said} happy");
                let sad = lids(&at(Expression::Sad, k));
                assert!(higher(still[2].0, sad[2].0), "{said} sad {k}: {sad:?} {still:?}");
                assert!(
                    (sad[0].0 - still[0].0).abs() < (sad[2].0 - still[2].0).abs() / 3.0,
                    "{said} sad"
                );
                let angry = at(Expression::Angry, k);
                let moved = lids(&angry);
                assert!(higher(still[0].0, moved[0].0), "{said} angry {k}: {moved:?} {still:?}");
                assert!(higher(moved[1].1, still[1].1), "{said} angry");
                assert!(across_of(&angry.made(), EyePart::Pupil) < pupil, "{said} angry");
                let surprised = at(Expression::Surprised, k);
                let moved = lids(&surprised);
                assert!(
                    higher(moved[1].0, still[1].0) && higher(still[1].1, moved[1].1),
                    "{said} surprised"
                );
                assert!(across_of(&surprised.made(), EyePart::Pupil) < pupil, "{said} surprised");
                assert!(
                    across_of(&surprised.made(), EyePart::Lashes) > lashes,
                    "{said} surprised"
                );
                let sleepy = at(Expression::Sleepy, k);
                let moved = lids(&sleepy);
                assert!(higher(still[1].0, moved[1].0), "{said} sleepy {k}: {moved:?} {still:?}");
                assert!(across_of(&sleepy.made(), EyePart::Lashes) < lashes, "{said} sleepy");
                let curious = at(Expression::Curious, k);
                let moved = lids(&curious);
                assert!(
                    higher(moved[1].0, still[1].0) && higher(moved[1].1, still[1].1),
                    "{said} curious"
                );
                assert!(across_of(&curious.made(), EyePart::Pupil) > pupil, "{said} curious");
                let friendly = at(Expression::Friendly, k);
                let moved = lids(&friendly);
                assert!(higher(moved[1].1, still[1].1), "{said} friendly");
                assert!(higher(lids(&happy)[1].1, moved[1].1), "{said} friendly less than happy");
            }
            // Stronger, further.
            let half = lids(&at(Expression::Sleepy, 0.5))[1].0;
            let whole = lids(&at(Expression::Sleepy, 1.0))[1].0;
            assert!(higher(half, whole), "{said}: {half} {whole}");
        }
    }

    #[test]
    fn an_eye_sews_cleanly_with_every_expression() {
        for expression in Expression::ALL {
            for style in EyeStyle::ALL.into_iter().filter(|style| style.open()) {
                for (across, k) in [(10.0, 1.0), (20.0, 0.5), (34.0, 1.0)] {
                    let mut eye = expressed(style, across, expression, k);
                    // (In the hoop's middle: a surprised eye's lashes are
                    // higher.)
                    let made = eye.made();
                    let bounds = (made.parts.iter())
                        .fold(crate::geom::Rect::EMPTY, |all, (_, object)| all.union(object.bounds()));
                    eye.at -= bounds.center();
                    sews_cleanly(&eye, &format!("{expression:?} {style:?} {across} {k}"));
                }
            }
        }
    }

    #[test]
    fn an_expression_and_an_eyebrow_are_kept_in_the_file_and_nothing_where_theyre_not_set() {
        let mut eye = expressed(EyeStyle::Cartoon, 24.0, Expression::Curious, 0.7);
        eye.eyebrow = Some(Eyebrow {
            on: true,
            shape: BrowShape::Angled,
            thickness: 2.2,
            rise: 0.5,
            stitch: BrowStitch::Run,
            thread: Strand::of(Color::rgb(0x22, 0x11, 0x00)),
        });
        let kept = serde_json::to_value(&eye).unwrap();
        assert_eq!(kept["expression"], "curious");
        assert_eq!(kept["eyebrow"]["shape"], "angled");
        let read: Eye = serde_json::from_value(kept).unwrap();
        assert_eq!(read, eye);
        for style in EyeStyle::ALL {
            let kept = serde_json::to_value(Eye::of(style)).unwrap();
            for key in ["expression", "expression_intensity", "eyebrow"] {
                assert!(kept.get(key).is_none(), "{style:?}: {key}");
            }
        }
        // A preset applied, and its expression set after: the preset's
        // eye with it.
        let preset = EyePreset::FriendlyCartoon.on(&eye);
        assert_eq!((preset.expression, preset.eyebrow.clone()), (None, None));
        let happy = Eye {
            expression: Some(Expression::Happy),
            ..preset.clone()
        };
        assert_eq!(EyePreset::of(&happy), EyePreset::of(&preset));
        // A brow switched off keeps how it was set.
        let mut off = eye.clone();
        off.eyebrow.as_mut().unwrap().on = false;
        let read: Eye = serde_json::from_value(serde_json::to_value(&off).unwrap()).unwrap();
        assert_eq!(read.eyebrow.unwrap().shape, BrowShape::Angled);
        assert!(off.made().part(EyePart::Eyebrow).is_none());
    }

    /// An eye with its eyebrow on, set as it comes but for `set`; a little
    /// low, so it and its brow are about the hoop's middle.
    fn browed(style: EyeStyle, across: f64, set: impl Fn(&mut Eyebrow)) -> Eye {
        let mut eye = expressed(style, across, Expression::Neutral, 0.5);
        eye.at = pt(0.0, across * 0.25);
        let mut brow = eye.eyebrow_sewn();
        brow.on = true;
        set(&mut brow);
        eye.eyebrow = Some(brow);
        eye
    }

    #[test]
    fn an_eyebrow_is_off_as_an_eye_comes_and_over_it_shaped_and_sewn_as_its_set() {
        for style in EyeStyle::ALL {
            assert!(!Eye::of(style).eyebrow_sewn().on, "{style:?}");
        }
        for preset in EyePreset::ALL {
            assert!(preset.eye(pt(0.0, 0.0)).eyebrow.is_none(), "{preset:?}");
        }
        for style in [EyeStyle::Cartoon, EyeStyle::Realistic, EyeStyle::Anime, EyeStyle::Cute] {
            let eye = browed(style, 24.0, |_| {});
            let made = eye.made();
            let brow = made.part(EyePart::Eyebrow).expect("an eyebrow");
            // Over the opening, in the line's thread, a satin as it comes.
            let opening = Area::from_rings(&[eye.opening().flatten(0.01)[0].points.clone()], FillRule::NonZero);
            assert!(brow.bounds().max.y < opening.bounds().min.y, "{style:?}");
            assert_eq!(brow.thread, eye.outline_thread.color);
            assert!(matches!(brow.stitch, Stitch::Satin(_)), "{style:?}: {:?}", brow.stitch);
            // (After the line round it, before the lights.)
            let keys = made.keys();
            let place = |key: &str| keys.iter().position(|each| *each == key);
            let brow_at = place("eyebrow").unwrap();
            assert!(place("outline").is_none_or(|at| at < brow_at), "{keys:?}");
            assert!(place("highlight").is_none_or(|at| at > brow_at), "{keys:?}");
            sews_cleanly(&eye, &format!("{style:?} with a brow"));
        }
        // Sewn as a line where it's set so, or too thin for a satin.
        let sets: [fn(&mut Eyebrow); 2] = [|brow| brow.stitch = BrowStitch::Run, |brow| brow.thickness = 0.6];
        for set in sets {
            let eye = browed(EyeStyle::Cartoon, 24.0, set);
            assert_eq!(beans(eye.made().part(EyePart::Eyebrow).unwrap()), Some(3));
            sews_cleanly(&eye, "a brow as a line");
        }
        // Its own thread; higher; thicker; and its shapes.
        let own = Strand::of(Color::rgb(0x55, 0x33, 0x11));
        let threaded = browed(EyeStyle::Cartoon, 24.0, |brow| brow.thread = own.clone());
        assert_eq!(threaded.made().part(EyePart::Eyebrow).unwrap().thread, own.color);
        let at = |eye: &Eye| eye.made().part(EyePart::Eyebrow).unwrap().bounds();
        let usual = at(&browed(EyeStyle::Cartoon, 24.0, |_| {}));
        let high = at(&browed(EyeStyle::Cartoon, 24.0, |brow| brow.rise = 0.8));
        assert!(high.max.y < usual.max.y - 2.0, "{high:?} {usual:?}");
        let thick = at(&browed(EyeStyle::Cartoon, 24.0, |brow| brow.thickness = 3.0));
        assert!(thick.height() > usual.height() + 0.5, "{thick:?} {usual:?}");
        let arched = usual.height();
        let straight = at(&browed(EyeStyle::Cartoon, 24.0, |brow| {
            brow.shape = BrowShape::Straight
        }))
        .height();
        assert!(straight < arched - 2.0, "{straight} {arched}");
        for shape in BrowShape::ALL {
            sews_cleanly(
                &browed(EyeStyle::Cartoon, 24.0, |brow| brow.shape = shape),
                &format!("{shape:?}"),
            );
        }
    }

    #[test]
    fn an_eyebrow_goes_with_the_expression() {
        // Its inner end, and its outer: how high, in the eye's frame.
        let ends = |expression: Expression| {
            let mut eye = browed(EyeStyle::Cartoon, 24.0, |_| {});
            eye.expression = Some(expression);
            let brow = eye.made().part(EyePart::Eyebrow).cloned().unwrap();
            let flat = brow.path.flatten(0.01);
            let side = &flat[0].points;
            let (inner, outer) = (side[0], side[side.len() - 1]);
            let (inner, outer) = if inner.x < outer.x {
                (inner, outer)
            } else {
                (outer, inner)
            };
            (inner.y, outer.y, brow.bounds().min.y)
        };
        let still = ends(Expression::Neutral);
        let angry = ends(Expression::Angry);
        assert!(angry.0 > still.0 + 0.5, "{angry:?} {still:?}");
        let sad = ends(Expression::Sad);
        assert!(sad.0 < still.0 - 0.5, "{sad:?} {still:?}");
        let surprised = ends(Expression::Surprised);
        assert!(surprised.2 < still.2 - 0.5, "{surprised:?} {still:?}");
        let curious = ends(Expression::Curious);
        assert!(
            curious.1 < still.1 - 0.5 && (curious.0 - still.0).abs() < 0.3,
            "{curious:?} {still:?}"
        );
    }

    #[test]
    fn an_eyebrow_is_left_out_and_said_where_the_eye_is_too_small_for_it() {
        let eye = browed(EyeStyle::Cartoon, 6.0, |_| {});
        let made = eye.made();
        assert!(made.part(EyePart::Eyebrow).is_none());
        assert!(made.left_out.contains(&EyePart::Eyebrow), "{:?}", made.left_out);
        let large = browed(EyeStyle::Cartoon, 8.5, |_| {});
        assert!(large.made().part(EyePart::Eyebrow).is_some());
    }

    #[test]
    fn an_expression_and_an_eyebrow_are_sewn_the_same_a_hair_larger_or_smaller() {
        for expression in [Expression::Happy, Expression::Angry, Expression::Surprised] {
            let sewn = |by: f64| {
                let eye = browed(EyeStyle::Realistic, 30.0 * (1.0 + by), |_| {});
                let eye = Eye {
                    expression: Some(expression),
                    ..eye
                };
                let made = eye.made();
                // (The line round the iris's rim too, which was left out
                // of this until its arcs were cut at the same place a
                // hair larger or smaller.)
                let all = made.parts.iter();
                (made.keys(), all.map(|(_, object)| object.bounds()).collect::<Vec<_>>())
            };
            let (keys, at) = sewn(0.0);
            for by in [-1e-12, 1e-12] {
                let (other_keys, other) = sewn(by);
                assert_eq!(keys, other_keys, "{expression:?} {by}");
                for ((key, one), two) in keys.iter().zip(&at).zip(&other) {
                    assert!(
                        one.min.distance(two.min) < 1e-6 && one.max.distance(two.max) < 1e-6,
                        "{expression:?} {by}: its {key} at {two:?} and not {one:?}"
                    );
                }
            }
        }
    }

    /// An opening alike at both its corners (a cartoon's, an animal's) is
    /// alike still where an expression moves its lids the same all along
    /// (happy, surprised, sleepy): the line round it, from one corner to
    /// the other over the top and back under, is its own mirror image,
    /// and where its curve has to be cut, two places are as far off. As
    /// the line round an iris's rim, it's cut at the first of them: the
    /// line is the same a hair larger or smaller. (The sampler's sleepy
    /// cartoon's eye, whose line's handles swapped sides, 0.012 mm.)
    #[test]
    fn the_line_round_an_opening_an_expression_moves_is_the_same_a_hair_larger_or_smaller() {
        let mut moved = Vec::new();
        for (style, across, expression) in [
            (EyeStyle::Cartoon, 12.0, Expression::Sleepy),
            (EyeStyle::Cartoon, 9.1, Expression::Surprised),
            (EyeStyle::Animal, 55.7, Expression::Happy),
            (EyeStyle::Animal, 19.3, Expression::Surprised),
        ] {
            let eye = expressed(style, across, expression, 1.0);
            assert!(eye.made().part(EyePart::Outline).is_some(), "{style:?} {expression:?}");
            let said = format!("{style:?} {across} mm {expression:?}");
            let hairs = [1e-12, -1e-12, 1e-13, -1e-13];
            moved.extend(moved_by_a_hair(&said, &eye, &[EyePart::Outline], &hairs));
        }
        assert!(moved.is_empty(), "{} moved:\n{}", moved.len(), moved.join("\n"));
    }

    // Since 0.3.17: the shading under the upper lid (item 83).

    #[test]
    fn a_persons_eye_comes_with_its_upper_lid_shaded_and_the_others_dont() {
        for style in EyeStyle::ALL {
            assert_eq!(Eye::of(style).lid_shading, style == EyeStyle::Realistic, "{style:?}");
        }
        for preset in EyePreset::ALL {
            let eye = preset.eye(pt(0.0, 0.0));
            assert_eq!(eye.lid_shading, eye.style == EyeStyle::Realistic, "{preset:?}");
        }
        let eye = eye(EyeStyle::Realistic, 28.0, 14.0);
        let made = eye.made();
        let shade = made.part(EyePart::LidShading).expect("the lid shaded");
        // In the line's thread, sewn once, before the line round the eye,
        // which covers where it goes from one stroke to the next.
        assert_eq!(shade.thread, eye.outline_thread.color);
        assert_eq!(beans(shade), Some(1));
        let keys = made.keys();
        assert!(in_order(&keys, &["pupil", "lid_shading", "outline"]), "{keys:?}");
        // Strokes down from under the upper lid into the opening, from one
        // to the next along under the line, long and short by turns (a
        // stroke that'd lie along the iris's edge left out).
        let opening = Area::from_rings(&[eye.opening().flatten(0.01)[0].points.clone()], FillRule::NonZero);
        let line = &shade.path.flatten(0.001)[0].points;
        assert!(line.iter().all(|p| opening.offset(0.05).contains(*p)));
        let mut depth: Vec<f64> = (0..line.len() / 2)
            .map(|nth| line[2 * nth + 1].y - line[2 * nth].y)
            .collect();
        assert!(depth.len() >= 10, "{}", depth.len());
        assert!(
            depth.iter().all(|d| *d > 0.0 && *d <= LID_SHADE_MOST + 1e-9),
            "{depth:?}"
        );
        depth.sort_by(f64::total_cmp);
        let (short, long) = depth.split_at(depth.len() / 2);
        let mean = |strokes: &[f64]| strokes.iter().sum::<f64>() / strokes.len() as f64;
        assert!(mean(short) < 0.7 * mean(long), "{} {}", mean(short), mean(long));
        sews_cleanly(&eye, "a person's eye, its lid shaded");
        // Off, none.
        let plain = Eye {
            lid_shading: false,
            ..eye.clone()
        };
        assert!(plain.made().part(EyePart::LidShading).is_none());
    }

    #[test]
    fn a_lids_shading_has_its_own_thread_where_its_set_and_any_open_style_has_it_where_its_switched_on() {
        let mut eye = eye(EyeStyle::Realistic, 30.0, 15.0);
        let own = Strand::of(Color::rgb(0x50, 0x3A, 0x30));
        eye.lid_shade_thread = Some(own.clone());
        assert_eq!(eye.made().part(EyePart::LidShading).unwrap().thread, own.color);
        for style in [EyeStyle::Cartoon, EyeStyle::Anime, EyeStyle::Cat, EyeStyle::Animal] {
            for across in [9.0, 16.0, 30.0] {
                let (wide, high) = style.usual();
                let times = across / wide.min(high);
                let mut shaded = self::eye(style, wide * times, high * times);
                shaded.lid_shading = true;
                let made = shaded.made();
                // (At 9 mm, left out and said where its strokes, kept off
                // the iris's edge, would be too few.)
                let said = made.left_out.contains(&EyePart::LidShading) && across < 12.0;
                assert!(made.part(EyePart::LidShading).is_some() || said, "{style:?} {across}");
                sews_cleanly(&shaded, &format!("{style:?} {across} shaded"));
            }
        }
    }

    #[test]
    fn a_lids_shading_is_left_out_and_said_where_the_eye_is_too_small_and_none_with_no_line() {
        let small = eye(EyeStyle::Realistic, 12.0, 6.0);
        let made = small.made();
        assert!(made.part(EyePart::LidShading).is_none());
        assert!(made.left_out.contains(&EyePart::LidShading), "{:?}", made.left_out);
        let unlined = Eye {
            outline: false,
            ..eye(EyeStyle::Realistic, 28.0, 14.0)
        };
        let made = unlined.made();
        assert!(made.part(EyePart::LidShading).is_none() && !made.left_out.contains(&EyePart::LidShading));
        for across in [8.5, 12.0, 20.0, 30.0, 40.0] {
            sews_cleanly(
                &eye(EyeStyle::Realistic, across * 2.0, across),
                &format!("Realistic {across}"),
            );
        }
    }

    #[test]
    fn a_lids_shading_is_kept_in_the_file_and_an_eye_of_0_3_16_has_none() {
        let eye = eye(EyeStyle::Realistic, 28.0, 14.0);
        let mut kept = serde_json::to_value(&eye).unwrap();
        assert_eq!(kept["lid_shading"], true);
        assert!(kept.get("lid_shade_thread").is_none());
        let read: Eye = serde_json::from_value(kept.clone()).unwrap();
        assert_eq!(read, eye);
        // A person's eye of 0.3.16 has no such field: none.
        kept.as_object_mut().unwrap().remove("lid_shading");
        let before: Eye = serde_json::from_value(kept).unwrap();
        assert!(!before.lid_shading);
        assert!(before.made().part(EyePart::LidShading).is_none());
        let off = Eye {
            lid_shading: false,
            ..eye.clone()
        };
        assert!(serde_json::to_value(&off).unwrap().get("lid_shading").is_none());
    }
}
