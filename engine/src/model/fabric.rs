//! Cloth presets: the densities and stitch lengths an object falls back
//! on when it doesn't set its own.

use serde::{Deserialize, Serialize};

/// What's being sewn on. Each kind of cloth has its own starting
/// densities, lengths and pull compensation (see [`Fabric::preset`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fabric {
    /// Stable woven cloth: twill, denim, canvas, patches.
    #[default]
    Woven,
    /// Thin woven cloth that puckers: shirting, quilting cotton.
    LightWoven,
    /// Knits with some stretch: T-shirt jersey, fleece, beanies.
    Knit,
    /// Thin, very stretchy knits: polos, sportswear.
    StretchKnit,
    /// The stiff front of a structured cap.
    Cap,
    /// A soft cap with nothing behind its front: thin cotton that
    /// gives under the needle and can't be hooped flat.
    SoftCap,
    /// Cloth with a pile the stitches sink into: towels, sherpa.
    Pile,
    /// Leather and vinyl, where every needle hole stays.
    Leather,
}

/// A cloth's numbers. All in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FabricPreset {
    /// Between a fill's rows.
    pub fill_spacing: f64,
    /// A fill's longest stitch.
    pub fill_length: f64,
    /// How far each end of a fill's rows is carried past the outline, to
    /// make up for the cloth drawing in.
    pub fill_pull: f64,
    /// Whether a fill's outline is walked first, to hold its edge flat.
    pub fill_edge_walk: bool,
    /// Between the rows of a fill's underlay.
    pub fill_underlay_spacing: f64,
    /// Between a satin's stitches, along the column.
    pub satin_spacing: f64,
    /// How far each end of a satin's stitches is carried past the rail.
    pub satin_pull: f64,
    /// The narrowest satin that gets underlay when it's left to the
    /// engine to choose.
    pub satin_underlay_from: f64,
    /// A running stitch's length.
    pub run_length: f64,
}

impl Fabric {
    pub const ALL: [Fabric; 8] = [
        Fabric::Woven,
        Fabric::LightWoven,
        Fabric::Knit,
        Fabric::StretchKnit,
        Fabric::Cap,
        Fabric::SoftCap,
        Fabric::Pile,
        Fabric::Leather,
    ];

    pub fn preset(self) -> FabricPreset {
        // The usual digitizing starting points: denser and shorter on
        // stable cloth, more open with more compensation as it stretches
        // or as stitches sink in, and as few holes as will do on leather.
        let p = |fill_spacing,
                 fill_length,
                 fill_pull,
                 fill_edge_walk,
                 fill_underlay_spacing,
                 satin_spacing,
                 satin_pull,
                 satin_underlay_from,
                 run_length| {
            FabricPreset {
                fill_spacing,
                fill_length,
                fill_pull,
                fill_edge_walk,
                fill_underlay_spacing,
                satin_spacing,
                satin_pull,
                satin_underlay_from,
                run_length,
            }
        };
        match self {
            Fabric::Woven => p(0.25, 3.0, 0.2, false, 1.5, 0.4, 0.15, 1.5, 2.5),
            Fabric::LightWoven => p(0.32, 3.0, 0.25, true, 2.0, 0.42, 0.2, 1.5, 2.3),
            Fabric::Knit => p(0.3, 2.8, 0.3, true, 1.2, 0.38, 0.3, 1.0, 2.0),
            Fabric::StretchKnit => p(0.38, 3.0, 0.35, true, 1.5, 0.42, 0.35, 1.0, 2.2),
            Fabric::Cap => p(0.3, 3.5, 0.15, true, 1.8, 0.4, 0.2, 1.5, 2.5),
            Fabric::SoftCap => p(0.34, 3.0, 0.22, true, 2.0, 0.42, 0.22, 1.5, 2.2),
            Fabric::Pile => p(0.3, 3.5, 0.35, true, 1.0, 0.36, 0.35, 1.0, 2.5),
            Fabric::Leather => p(0.45, 4.0, 0.1, false, 2.5, 0.5, 0.1, 2.0, 3.0),
        }
    }
}
