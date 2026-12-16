//! Broidy's embroidery engine: shapes in, stitches and machine files out.
//!
//! The engine has no window and draws nothing. An app hands it a
//! [`model::Design`] and gets back a [`plan::StitchPlan`] (to show, to
//! check, to simulate) and the bytes of a machine file.
//!
//! ```
//! use broidy_engine::formats::{self, Format};
//! use broidy_engine::geom::{Path, Rect, pt};
//! use broidy_engine::model::{Color, Design, FillStitch, Object, Stitch};
//! use broidy_engine::{checks, plan};
//!
//! let mut design = Design::new("patch");
//! design.add(Object::new(
//!     Path::rect(Rect::new(pt(-20.0, -10.0), pt(20.0, 10.0))),
//!     Stitch::Fill(FillStitch::default()),
//!     Color::rgb(200, 30, 40),
//! ));
//! let stitches = plan::plan(&design);
//! assert!(checks::check(&design, &stitches).is_empty());
//! let file = formats::write(&stitches, Format::Pes, design.settings.lock).expect("a PES holds it");
//! assert!(file.starts_with(b"#PES0001"));
//! ```
//!
//! # Layers
//!
//! Each module stands on the ones before it and knows nothing of the
//! ones after:
//!
//! | module      | what it is                                                        |
//! |-------------|-------------------------------------------------------------------|
//! | [`geom`]    | points, transforms, paths, polylines, areas and their booleans     |
//! | [`raster`]  | image files read into pixels, and a picture's tones and subject    |
//! | [`model`]   | the design as it's drawn and kept: objects, threads, cloth, hoop, layers and groups |
//! | [`text`]    | fonts, and words laid out in them as outlines                      |
//! | [`stitch`]  | one generator for each kind of stitch: outlines to needle points   |
//! | [`plan`]    | the whole design in sewing order: joins, travel, cuts, threads     |
//! | [`formats`] | the command stream and the machine files written from and read to it |
//! | [`threads`] | makers' thread charts, and the nearest thread to a color           |
//! | [`machines`] | the machines a design can be made for: each one's hoops and the file it reads |
//! | [`checks`]  | what's likely to go wrong when a plan is sewn                      |
//! | [`io`]      | machine files opened as designs, SVG drawings in, SVG pictures and the worksheet out |
//! | [`shapes`]  | ready shapes to draw with, the catalog of more to download, and the shapes found in a drawing or a picture |
//! | [`designs`] | the catalog of designs to download, and what's said of each before it is |
//! | [`patterns`] | ready patterns to sew over an area, in folders, and the two ways one is sewn |
//! | [`weave`]   | the cloth a design is previewed on, as a picture: only to look at   |
//!
//! # Units
//!
//! Everything is millimetres, as `f64`, x to the right and y down, from
//! the middle of the hoop. Only [`formats`] knows a machine's tenth of a
//! millimetre, and rounds to it last of all.

/// This engine's version, as its package says it: for an app to show.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod checks;
pub mod designs;
pub mod extensions;
pub mod formats;
pub mod geom;
pub mod io;
pub mod machines;
pub mod model;
pub mod patterns;
pub mod plan;
pub mod raster;
pub mod shapes;
pub mod stitch;
pub mod text;
pub mod threads;
pub mod weave;
