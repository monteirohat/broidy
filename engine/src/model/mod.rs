//! The design as it's drawn and kept: objects, each an outline with a
//! thread and the way it's sewn, on a cloth, in a hoop.
//!
//! Nothing here makes stitches. That's [`crate::plan`], which reads a
//! [`Design`] and never changes it.

pub mod arrange;
mod color;
pub mod column;
mod column_cut;
mod copies;
mod design;
mod edited;
mod erase;
mod eye;
mod eye_pair;
mod fabric;
mod flower;
mod history;
mod image;
mod joins;
pub mod layout;
mod lettering;
mod line_trace;
mod measure;
mod paintbrush;
mod parts;
pub mod pen;
mod place;
mod reference;
mod resew;
mod reshape;
mod scissors;
mod sett;
mod shape;
mod simplify;
pub mod smart;
mod stitch;
mod swatch;
mod trace;

pub use arrange::{GroupId, Layer, LayerId, ObjectGroup};
pub use color::{Color, Spool};
pub use column_cut::Across;
pub use copies::{CopyOf, Placed};
pub use design::{
    After, AsDrawn, Carry, Design, DesignError, FILE_VERSION, Hoop, Ignored, Lock, LockStyle, Object, ObjectId, Ruled,
    Settings, Unit, View,
};
pub use edited::{NoStitchEdit, StitchRun, Stitches};
pub use erase::Eraser;
pub use eye::{
    BROW_RISE, BROW_THICK, BrowShape, BrowStitch, EXPRESSION_INTENSITY, EXPRESSION_USUAL, EYE_LEAST, EYE_MOST,
    EYE_TURNS, Expression, Eye, EyeDetail, EyeMade, EyePart, EyePreset, EyeStyle, Eyebrow, FIBRE_LENGTH, FIBRE_SPACING,
    HIGHLIGHT_2_SIZES, HIGHLIGHT_SIZES, IRIS_SIZES, IrisPattern, IrisShading, IrisTexture, LASH_LENGTHS, LIGHTS,
    LIMBUS_WIDTH, OUTLINE_WIDTHS, PUPIL_SIZES, PupilShape, SPIRAL_MOST, Strand, TEXTURE_AMOUNT, TEXTURE_VARIATION,
};
pub use eye_pair::{EyePair, EyeSide, PAIR_TURNS, SEPARATION};
pub use fabric::{Fabric, FabricPreset};
pub use flower::{
    CENTER_AWAY, CENTER_COUNTS, CENTER_SIZES, CUP_PETALS, CenterStyle, FIBRE_LENGTHS, FLOWER_LEAST, FLOWER_MOST,
    Flower, FlowerArrangement, FlowerDetail, FlowerHandle, FlowerLeft, FlowerMade, FlowerMode, FlowerPalette,
    FlowerPart, FlowerPreset, FlowerStyle, LEAF_ANGLES, LEAF_FROM, LEAF_SPREAD, LEAVES_MOST, LeafArrangement,
    LeafProfile, OWN_LENGTHS, OWN_TURNS, OWN_WIDTHS, PETAL_LENGTHS, PETALS, PetalDirection, PetalOverride,
    PetalProfile, RING_REACHES, RINGS, SPIRAL_TURNS, STEM_ANGLES, STEM_LENGTHS, VEINS_MOST, petal_key, petal_of,
};
pub use history::History;
pub use image::{Image, ImageId};
pub use joins::Join;
pub use lettering::{Align, Baseline, Case, Kern, LetterJoin, LetterLink, Lettering, Link};
pub use line_trace::{LineSource, LineStitch, LineTrace, trace_lines};
pub use measure::Measure;
pub use paintbrush::{BrushStyle, Paintbrush};
pub use parts::{Draw, Flip, MEASURE, MOST_PARTS, MOST_POINTS, Part, Read, Reading, USUAL_PARTS, read};
pub use pen::{Brush, PenPoint};
pub use place::{AlignBy, AlignTo, Distribute};
pub use reference::{Reference, ReferenceId};
pub use resew::{FlowPreset, FlowUsual, MeanderUsual, PatternRun, row_angle};
pub use reshape::{CleanUp, Cleaned, RegularTo, USUAL_STAR_INNER};
pub use scissors::Snip;
pub use sett::Sett;
pub use shape::{Built, Pathfinder, Region};
pub use simplify::{Simplified, Simplify, Unite};
pub use smart::{SMART_VERSION, Smart, SmartKind, SmartPart};
pub use stitch::{
    AppliqueStitch, BlanketStitch, BorderStitch, ContourStitch, CouchingStitch, CrossStitch, FeatherEdges, FillPattern,
    FillStitch, FillStyle, FillTexture, FillUnderlay, FlashRows, FlowDirection, FlowJoin, FlowPattern, FlowStitch,
    MeanderPattern, MeanderStitch, Motif, MotifLayout, MotifStitch, OwnPattern, PatternMode, PhotoStitch, PhotoStyle,
    ReefLine, RippleStitch, RowShape, RunStitch, SashikoPattern, SashikoStitch, SatinColumn, SatinCorners,
    SatinPattern, SatinStitch, SatinStyle, SatinUnderlay, Stitch, Stripe, TartanStitch, YarnCorner, YarnRows, defaults,
};
pub use trace::{Trace, trace};
