//! Geometry: points, transforms, straight and curved lines, areas.
//!
//! Everything is in millimetres, x to the right and y down. Nothing here
//! knows about thread: this is the layer the rest of the engine stands on.

mod area;
mod corners;
pub mod delaunay;
mod distort;
mod fit;
mod nodes;
mod path;
mod point;
pub mod polyline;
mod regular;
mod transform;

pub use area::{Area, FillRule, Polygon};
pub use corners::{Corner, CornerAt};
pub use distort::Distort;
pub use fit::Fit;
pub use nodes::{NO_HANDLE, Node, Nodes};
pub use path::{
    Anchor, FLATTEN_TOLERANCE, Flat, Path, PathError, Place, Segment, Subpath, flatten_cubic, flatten_quad,
};
pub use point::{Point, distance_to_segment, pt, segment_intersection};
pub use regular::Regular;
pub use transform::{Rect, Transform};
