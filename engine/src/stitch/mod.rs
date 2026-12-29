//! The stitch generators: an outline and its settings in, needle points
//! out.
//!
//! Each generator is a plain function of geometry and numbers. None of
//! them knows about objects, thread colors or the order things are sewn
//! in: [`crate::plan`] calls them and joins what they return.

pub mod applique;
pub mod blanket;
pub mod border;
pub mod columns;
pub mod contour;
pub mod couching;
pub mod cross;
pub mod fill;
pub mod flow;
pub mod meander;
pub mod motif;
pub mod photo;
pub mod running;
pub mod sashiko;
pub mod satin;
pub mod satin_pattern;
pub mod strokes;
pub mod tartan;

use crate::geom::{Area, Point};
use crate::model::Color;

/// What a stretch of stitches is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layer {
    /// Sewn first, to hold the cloth and lift what's sewn on top.
    Underlay,
    /// What's meant to be seen.
    Top,
    /// Thread carried from one place to the next, where it won't show.
    Travel,
}

/// The ways a piece can be sewn other than as it's written.
#[derive(Clone, Debug, PartialEq)]
pub enum Ends {
    /// Only as written, first point to last.
    Fixed,
    /// From either end: backwards is the same points in reverse.
    Reversible,
    /// A closed loop: it can be started at any of its points (it's
    /// written with its first point repeated at the end).
    Ring,
    /// From either end, but backwards isn't simply the reverse (a satin
    /// with underlay): these are its points when begun from the far end.
    Flipped(Vec<Point>),
}

/// One unbroken length of thread: needle points, in the order they're
/// sewn.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub points: Vec<Point>,
    /// How many of the leading points are underlay (all of them, for a
    /// piece that is nothing else).
    pub underlay: usize,
    pub ends: Ends,
    /// The satin column it is, and how it's sewn, where it can be sewn
    /// in stretches as well, entered at one place along it and left at
    /// another (see [`satin::satin_between`]).
    pub column: Option<Box<(satin::Rails, satin::SatinParams)>>,
    /// The section of a fill's rows it is, where it can be sewn to end
    /// at the end of any of its rows, or part way along one (see
    /// [`fill::Rows`]): of an object told where to end.
    pub rows: Option<Box<fill::Rows>>,
}

impl Piece {
    pub fn top(points: Vec<Point>, ends: Ends) -> Piece {
        Piece {
            points,
            underlay: 0,
            ends,
            column: None,
            rows: None,
        }
    }

    pub fn underlay(points: Vec<Point>, ends: Ends) -> Piece {
        Piece {
            underlay: points.len(),
            points,
            ends,
            column: None,
            rows: None,
        }
    }

    pub fn start(&self) -> Option<Point> {
        self.points.first().copied()
    }

    pub fn end(&self) -> Option<Point> {
        self.points.last().copied()
    }
}

/// What the thread does from one of a group's pieces to the next,
/// where the group says so itself (a flow's strokes) and it isn't left
/// to what the design and the cloth there say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Joins {
    /// Cut, every time.
    Cut,
    /// Cut, but for a hop, sewn across as anywhere (see
    /// [`crate::plan::HOP`]): a cut there would leave more of a mark
    /// than the stitch does.
    Close,
    /// The needle carried across with the thread uncut where the way is
    /// no longer than this, mm, and the thread lies loose there (see
    /// [`crate::plan::Run::carried`]); cut where it's longer. (A hop is
    /// sewn across as anywhere: see [`crate::plan::HOP`].)
    Carried(f64),
}

/// Pieces that may be sewn in any order among themselves. An object's
/// groups are sewn in the order given: underlay before what it lies
/// under.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Group {
    pub pieces: Vec<Piece>,
    /// The machine pauses before this group (an appliqué's steps).
    pub stop_before: bool,
    /// Sewn in this thread and not the object's own (a tartan's
    /// stripes).
    pub thread: Option<Color>,
    /// The cloth this group's own stitches cover, when that's less than
    /// the object's: thread carried between its pieces keeps to it.
    pub ground: Option<Area>,
    /// What the thread does between its pieces, where the group says.
    pub between: Option<Joins>,
}

impl Group {
    pub fn of(pieces: Vec<Piece>) -> Group {
        Group {
            pieces,
            stop_before: false,
            thread: None,
            ground: None,
            between: None,
        }
    }
}
