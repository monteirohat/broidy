//! The design as it's drawn and kept: objects, each an outline with a
//! thread and the way it's sewn, on a cloth, in a hoop.
//!
//! Nothing here makes stitches. That's [`crate::plan`], which reads a
//! [`Design`] and never changes it.

pub mod arrange;
mod color;
mod design;
mod edited;
mod erase;
mod fabric;
mod image;
mod lettering;
pub mod pen;
mod place;
mod reference;
mod reshape;
mod shape;
mod simplify;
mod stitch;
mod swatch;
mod trace;

pub use arrange::{GroupId, Layer, LayerId, ObjectGroup};
pub use color::{Color, Spool};
pub use design::{
    Carry, Design, DesignError, FILE_VERSION, Hoop, Lock, LockStyle, Object, ObjectId, Settings, Unit, View,
};
pub use edited::{NoStitchEdit, StitchRun, Stitches};
pub use erase::Eraser;
pub use fabric::{Fabric, FabricPreset};
pub use image::{Image, ImageId};
pub use lettering::{Align, Baseline, Case, Kern, LetterLink, Lettering, Link};
pub use pen::PenPoint;
pub use place::{AlignBy, AlignTo, Distribute};
pub use reference::{Reference, ReferenceId};
pub use reshape::{CleanUp, Cleaned};
pub use shape::{Built, Pathfinder, Region};
pub use simplify::{Simplified, Simplify, Unite};
pub use stitch::{
    AppliqueStitch, BlanketStitch, BorderStitch, ContourStitch, CrossStitch, FillPattern, FillStitch, FillUnderlay,
    FlashRows, MeanderStitch, Motif, MotifLayout, MotifStitch, PhotoStitch, PhotoStyle, ReefLine, RippleStitch,
    RowShape, RunStitch, SashikoPattern, SashikoStitch, SatinColumn, SatinCorners, SatinStitch, SatinStyle,
    SatinUnderlay, Stitch, Stripe, TartanStitch, defaults,
};
pub use trace::{Trace, trace};
