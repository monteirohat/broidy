//! The design as it's drawn and kept: objects, each an outline with a
//! thread and the way it's sewn, on a cloth, in a hoop.
//!
//! Nothing here makes stitches. That's [`crate::plan`], which reads a
//! [`Design`] and never changes it.

pub mod arrange;
mod color;
mod design;
mod erase;
mod fabric;
mod image;
mod lettering;
pub mod pen;
mod stitch;

pub use arrange::{GroupId, Layer, LayerId, ObjectGroup};
pub use color::Color;
pub use design::{Carry, Design, DesignError, FILE_VERSION, Hoop, Lock, LockStyle, Object, ObjectId, Settings};
pub use erase::Eraser;
pub use fabric::{Fabric, FabricPreset};
pub use image::{Image, ImageId};
pub use lettering::{Align, Baseline, Kern, Lettering};
pub use pen::PenPoint;
pub use stitch::{
    AppliqueStitch, BlanketStitch, BorderStitch, ContourStitch, CrossStitch, FillStitch, FillUnderlay, FlashRows,
    MeanderStitch, Motif, MotifLayout, MotifStitch, PhotoStitch, PhotoStyle, ReefLine, RippleStitch, RowShape,
    RunStitch, SashikoPattern, SashikoStitch, SatinColumn, SatinStitch, SatinStyle, SatinUnderlay, Stitch, Stripe,
    TartanStitch, defaults,
};
