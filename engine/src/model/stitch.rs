//! How an object is sewn: the kind of stitch and its settings.
//!
//! A setting left as `None` follows the design's cloth (see
//! [`crate::model::Fabric`]), so changing the cloth changes every object
//! that hasn't been told otherwise.

use super::color::Color;
use super::fabric::FabricPreset;
use super::image::ImageId;
use crate::geom::{Path, Point, Rect, Segment, Subpath, Transform, pt};
use serde::{Deserialize, Serialize};

fn is_false(v: &bool) -> bool {
    !*v
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn one() -> u32 {
    1
}

fn is_one(v: &u32) -> bool {
    *v == 1
}

fn two() -> u32 {
    2
}

fn is_two(v: &u32) -> bool {
    *v == 2
}

/// The kind of stitch an object is sewn with, and that kind's settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Stitch {
    /// A line of stitches along the path.
    Run(RunStitch),
    /// A column of stitches side to side across the path.
    Satin(SatinStitch),
    /// Rows of stitches covering what the path encloses.
    Fill(FillStitch),
    /// Rings of running stitch following the outline inward.
    Contour(ContourStitch),
    /// A line along the path with a prong off it at every step.
    Blanket(BlanketStitch),
    /// A grid of crosses over what the path encloses.
    Cross(CrossStitch),
    /// Cloth sewn on: a placement line, a tack-down and a satin cover,
    /// with a stop of the machine between them.
    Applique(AppliqueStitch),
    /// A photograph sewn from its light and dark, in one thread: the
    /// path is the picture's frame.
    Photo(PhotoStitch),
    /// One wandering line over what the path encloses, as quilting is
    /// sewn.
    Meander(MeanderStitch),
    /// Open lines of running stitch following the outline inward, like
    /// ripples.
    Ripple(RippleStitch),
    /// Stripes of several threads woven across each other.
    Tartan(TartanStitch),
    /// Strokes of running stitch over what the path encloses, each a
    /// short line of its own with cloth between them: fur, hair, grass.
    Flow(FlowStitch),
    /// A small figure repeated in rows over what the path encloses.
    Motif(MotifStitch),
    /// The path gone over twice through the same holes: the outline a
    /// shape is finished with.
    Border(BorderStitch),
    /// One of the patterns of Japanese hand-stitching over what the path
    /// encloses, in a running stitch along its lines.
    Sashiko(SashikoStitch),
    /// A yarn laid along the path and held down by small triangles of
    /// the needle's thread, as a couching foot sews it.
    Couching(CouchingStitch),
    /// The needle goes down at every point of the path, and nowhere else.
    Manual,
}

impl Stitch {
    /// The kind's name, as it's kept in a file.
    pub fn kind(&self) -> &'static str {
        match self {
            Stitch::Run(_) => "run",
            Stitch::Satin(_) => "satin",
            Stitch::Fill(_) => "fill",
            Stitch::Contour(_) => "contour",
            Stitch::Blanket(_) => "blanket",
            Stitch::Cross(_) => "cross",
            Stitch::Applique(_) => "applique",
            Stitch::Photo(_) => "photo",
            Stitch::Meander(_) => "meander",
            Stitch::Ripple(_) => "ripple",
            Stitch::Tartan(_) => "tartan",
            Stitch::Flow(_) => "flow",
            Stitch::Motif(_) => "motif",
            Stitch::Border(_) => "border",
            Stitch::Sashiko(_) => "sashiko",
            Stitch::Couching(_) => "couching",
            Stitch::Manual => "manual",
        }
    }

    /// Whether this kind sews the area a path encloses (the others sew
    /// along the path itself).
    pub fn covers_area(&self) -> bool {
        match self {
            Stitch::Fill(_)
            | Stitch::Contour(_)
            | Stitch::Cross(_)
            | Stitch::Applique(_)
            | Stitch::Meander(_)
            | Stitch::Ripple(_)
            | Stitch::Tartan(_)
            | Stitch::Flow(_)
            | Stitch::Motif(_)
            | Stitch::Sashiko(_) => true,
            Stitch::Satin(s) => s.column != SatinColumn::Centerline,
            Stitch::Run(_)
            | Stitch::Blanket(_)
            | Stitch::Photo(_)
            | Stitch::Border(_)
            | Stitch::Couching(_)
            | Stitch::Manual => false,
        }
    }
}

/// A running stitch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunStitch {
    /// The stitch length, mm. None: the cloth's (or for lettering sewn
    /// along its lines, a tenth of the letters' size where that's
    /// shorter).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// How many times the whole line is sewn: there, back, there again.
    /// An odd number ends at the far end.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub passes: u32,
    /// How many times each stitch is sewn before the next (a bean
    /// stitch: 3 goes forward, back and forward). Even numbers are
    /// rounded up to the next odd one.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub bean: u32,
    /// Lines of the path that touch are sewn as one length of thread,
    /// going back over a line where there's no other way on (lettering
    /// in a single-line font: a letter's strokes without a cut between
    /// them).
    #[serde(default, skip_serializing_if = "is_false")]
    pub joined: bool,
}

impl Default for RunStitch {
    fn default() -> Self {
        RunStitch {
            length: None,
            passes: 1,
            bean: 1,
            joined: false,
        }
    }
}

/// What a satin's path means.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SatinColumn {
    /// The path is the column's middle line, and `width` its width.
    #[default]
    Centerline,
    /// The path's first two subpaths are the column's two sides. Any
    /// after them are rungs: lines across both, each saying which two
    /// places face each other, so a stitch there lies along it.
    Rails,
    /// The path is a filled shape (a letter, say): its strokes are
    /// found, and each is sewn as a column.
    Auto,
}

/// What a satin column does at a sharp corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SatinCorners {
    /// Its stitches turn with it, fanning round the corner.
    #[default]
    Auto,
    /// It's divided there into straight pieces, each with its own
    /// stitch direction, that meet on a straight line: one piece runs
    /// straight on to the outline, its inside edge continued past the
    /// corner, and the other ends on that edge, a little under it, as
    /// a point where the edge lies at a slant across it. Nothing is
    /// mitred. The one that runs on is the wider, of two as wide the
    /// longer, of two as long the one the other lies clockwise of: the
    /// same however the column is turned on the cloth. A piece that
    /// comes to the outline where that's cut a
    /// little aslant to its stitches ends on it, its last stitches
    /// turned to lie along it (since 0.4.0). No stitch of the turn
    /// shares a hole with the next, as they all do at the inside of a
    /// corner turned round.
    Divided,
    /// It's two columns that meet along the line from the inside of the
    /// corner to the outside: each one's stitches stay square to it,
    /// shorter and shorter into the corner.
    Mitred,
    /// Two columns: the first runs square right out to the corner, and
    /// the second starts square against its side.
    Cut,
    /// Two columns that both run square right out to the corner, the
    /// second over the first.
    Overlap,
}

impl SatinCorners {
    fn is_auto(&self) -> bool {
        *self == SatinCorners::Auto
    }
}

/// The pattern a satin's top stitches make.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SatinStyle {
    /// Close stitches side to side: a solid, glossy column.
    #[default]
    Satin,
    /// The same path three times as open: the zigzag shows as a zigzag.
    Zigzag,
    /// Each stitch across in three, as a shallow S: the needle goes down
    /// twice on its way over, so a wide column has no long loose stitch,
    /// and its holes make two lines along it.
    SStitch,
}

/// A figure the needle's holes draw over a satin: each stitch across is
/// sewn in parts where the figure's lines cross it, and the holes there
/// show as grooves in the column's shine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SatinPattern {
    /// A line waving from side to side along the column.
    Wave,
    /// Arrowheads one after another along the column: two lines from its
    /// sides meeting in its middle, further along.
    Chevron,
    /// Hearts one after another along the column, each pointing on
    /// along it.
    Hearts,
    /// Leaves one after another along the column, each with a vein down
    /// its middle from a stalk, and pointing on along it.
    Leaves,
    /// Diamonds point to point along the column, as wide as it is.
    Diamonds,
    /// Five-pointed stars one after another along the column, each
    /// pointing to its first side (on its left, as it's drawn: upright
    /// along a column drawn left to right).
    Stars,
    /// Two lines waving side by side, one in each half of the column.
    DoubleWave,
}

impl SatinPattern {
    pub const ALL: [SatinPattern; 7] = [
        SatinPattern::Wave,
        SatinPattern::DoubleWave,
        SatinPattern::Chevron,
        SatinPattern::Hearts,
        SatinPattern::Leaves,
        SatinPattern::Diamonds,
        SatinPattern::Stars,
    ];

    /// How long one of the figure's repeats is along the column, as a
    /// share of the column's width, where it isn't said: a wave's line
    /// and a chevron's never lie nearer to across the column than to
    /// along it (each of a double wave's half as far across, over half
    /// as long), a heart and a diamond are about as long as they're
    /// wide, a leaf half as long again, and a star a little shorter: as
    /// long as it's wide inside the margins of a column some 6 mm wide.
    pub fn usual_length(self) -> f64 {
        match self {
            SatinPattern::Wave => 2.5,
            SatinPattern::Chevron | SatinPattern::Hearts | SatinPattern::Diamonds => 1.0,
            SatinPattern::Leaves => 1.6,
            SatinPattern::DoubleWave => 1.25,
            SatinPattern::Stars => 0.9,
        }
    }
}

/// Which underlay goes under a satin.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SatinUnderlay {
    /// A running stitch down the middle.
    #[serde(default, skip_serializing_if = "is_false")]
    pub center: bool,
    /// A running stitch just inside each edge.
    #[serde(default, skip_serializing_if = "is_false")]
    pub edge: bool,
    /// An open zigzag from edge to edge.
    #[serde(default, skip_serializing_if = "is_false")]
    pub zigzag: bool,
}

impl SatinUnderlay {
    pub const NONE: SatinUnderlay = SatinUnderlay {
        center: false,
        edge: false,
        zigzag: false,
    };
}

/// A satin column.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SatinStitch {
    #[serde(default)]
    pub column: SatinColumn,
    /// The column's width, mm, when the path is its middle line.
    pub width: f64,
    /// Between stitches along the column, mm. None: the cloth's,
    /// opened a little for a narrow column and closed for a wide one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    #[serde(default)]
    pub style: SatinStyle,
    /// None: chosen by the column's width.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay: Option<SatinUnderlay>,
    /// How far inside the column's edges its underlay runs, mm, up to
    /// 3. None: 0.4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay_inset: Option<f64>,
    /// Between the needle points of its zigzag underlay, along the
    /// column, mm, from 0.5 to 6: smaller, and there's more under it.
    /// None: 1.5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay_spacing: Option<f64>,
    /// How far each end of a stitch is carried past the rail, mm. None:
    /// the cloth's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<f64>,
    /// A stitch longer than this, mm, is sewn in parts. None: 7 mm, the
    /// most most machines and cloths take; 0: never split.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<f64>,
    /// Where the column bends tightly, shorten some of the stitches on
    /// the inside of the bend so they don't pile up. None: yes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_stitches: Option<bool>,
    /// How far the stitches lean from straight across, degrees: more
    /// than none, their end on the second side is further along the
    /// column than their end on the first.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lean: f64,
    /// Stitches spaced evenly along the column's middle. Left out,
    /// they're spaced along the outside of each bend: never further
    /// apart than asked there, and closer on the inside.
    #[serde(default, skip_serializing_if = "is_false")]
    pub even: bool,
    /// Where across the column its `spacing` is measured, as a share of
    /// the way from the outside of each bend to the inside (fractional
    /// spacing): at 0 the stitches are that far apart along the
    /// outside, and closer on the inside, where they pile up round a
    /// tight bend; further in, they're that far apart there, a little
    /// further apart on the outside and less piled on the inside. From
    /// 0 to [`defaults::SPACING_AT_MOST`]. None: 0, or the middle (0.5)
    /// where `even` is said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing_at: Option<f64>,
    /// Every stitch over goes straight across the column, and the one
    /// back takes the whole step along it. Left out, the two share the
    /// step: each leans half as much.
    #[serde(default, skip_serializing_if = "is_false")]
    pub square: bool,
    /// What the column does at a sharp corner.
    #[serde(default, skip_serializing_if = "SatinCorners::is_auto")]
    pub corners: SatinCorners,
    /// More threads, up to three: the column is sewn in strips side by
    /// side along it, the first in the object's own thread (on the
    /// column's first side) and one in each of these.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<Color>,
    /// A figure the needle's holes draw over the column: a satin's, and
    /// not an S-stitch's or a zigzag's. None: there's none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<SatinPattern>,
    /// How long one of the figure's repeats is along the column, mm.
    /// None: as long as suits the figure on a column as wide.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern_length: Option<f64>,
    /// The shortest part the figure leaves of a stitch, mm: a hole that
    /// would be nearer a side, or another hole, than this is left out.
    /// None: [`defaults::PATTERN_MARGIN`], or less where the column is
    /// too narrow to have a figure inside that (see
    /// [`SatinStitch::figure_margin`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern_margin: Option<f64>,
    /// The figure turned to point back along the column: a chevron's
    /// arrowheads and a heart's point and a leaf's toward where it
    /// starts, a wave going to the other side first.
    #[serde(default, skip_serializing_if = "is_false")]
    pub pattern_flip: bool,
    /// Of columns found in a shape ([`SatinColumn::Auto`]): where they
    /// meet, set by hand, each a straight line across the shape from a
    /// point of its outline to another. The shape is cut at them and
    /// the columns of each part found. None: where the columns found in
    /// it meet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joins: Vec<Path>,
}

impl SatinStitch {
    /// A satin of `width` mm along the path.
    pub fn of_width(width: f64) -> SatinStitch {
        SatinStitch {
            column: SatinColumn::Centerline,
            width,
            spacing: None,
            style: SatinStyle::Satin,
            underlay: None,
            underlay_inset: None,
            underlay_spacing: None,
            pull: None,
            split: None,
            short_stitches: None,
            lean: 0.0,
            even: false,
            spacing_at: None,
            square: false,
            corners: SatinCorners::Auto,
            colors: Vec::new(),
            pattern: None,
            pattern_length: None,
            pattern_margin: None,
            pattern_flip: false,
            joins: Vec::new(),
        }
    }

    /// Its joins set by hand, each as its two ends (see
    /// [`SatinStitch::joins`]).
    pub fn joins_at(&self) -> Vec<(Point, Point)> {
        (self.joins.iter())
            .filter_map(|join| join.subpaths.first())
            .map(|line| (line.start, line.end()))
            .collect()
    }

    /// How long one of its figure's repeats is along a column `width`
    /// mm wide, mm: as it's asked, or as suits the figure (0 with none).
    pub fn figure_length(&self, width: f64) -> f64 {
        let Some(figure) = self.pattern else {
            return 0.0;
        };
        let usual = figure.usual_length() * width;
        let asked = self.pattern_length.unwrap_or(usual);
        asked.clamp(defaults::PATTERN_SHORTEST, defaults::PATTERN_LONGEST)
    }

    /// The shortest part its figure leaves of a stitch across a column
    /// `width` mm wide, mm: as it's asked, or the usual one, less on a
    /// column too narrow to have a figure inside that (a share of its
    /// width then, [`defaults::PATTERN_MARGIN_SHARE`], so there's room
    /// between the margins for the figure to be drawn in).
    pub fn figure_margin(&self, width: f64) -> f64 {
        let usual = defaults::PATTERN_MARGIN.min(width * defaults::PATTERN_MARGIN_SHARE);
        let asked = self.pattern_margin.unwrap_or(usual);
        asked.clamp(defaults::PATTERN_MARGIN_LEAST, defaults::PATTERN_MARGIN_MOST)
    }

    /// The most threads a satin is sewn in.
    pub const MOST_THREADS: usize = 4;

    /// The threads the column's strips are sewn in, from its first side
    /// to its second, where `own` is the object's.
    pub fn threads(&self, own: Color) -> Vec<Color> {
        let more = self.colors.iter().copied().take(SatinStitch::MOST_THREADS - 1);
        std::iter::once(own).chain(more).collect()
    }

    /// A satin between the path's first two subpaths.
    pub fn between_rails() -> SatinStitch {
        SatinStitch {
            column: SatinColumn::Rails,
            ..SatinStitch::of_width(0.0)
        }
    }

    /// Where across the column its spacing is measured, from the outside
    /// of each bend (0) toward the inside: as `spacing_at` says, within
    /// what may be; left out, the middle where `even` is said, and the
    /// outside.
    pub fn measured_at(&self) -> f64 {
        match self.spacing_at {
            Some(at) if at.is_finite() => at.clamp(0.0, defaults::SPACING_AT_MOST),
            _ if self.even => 0.5,
            _ => 0.0,
        }
    }

    /// A satin along each stroke of the shape the path encloses.
    pub fn auto() -> SatinStitch {
        SatinStitch {
            column: SatinColumn::Auto,
            ..SatinStitch::of_width(0.0)
        }
    }
}

/// Which underlay goes under a fill.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FillUnderlay {
    /// A running stitch just inside the outline.
    #[serde(default, skip_serializing_if = "is_false")]
    pub edge: bool,
    /// Open rows square to the fill's own.
    #[serde(default, skip_serializing_if = "is_false")]
    pub rows: bool,
}

impl FillUnderlay {
    pub const NONE: FillUnderlay = FillUnderlay {
        edge: false,
        rows: false,
    };
}

/// A fill in rows (tatami).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FillStitch {
    /// The direction of the rows, degrees clockwise from level.
    #[serde(default)]
    pub angle: f64,
    /// Between rows, mm. None: the cloth's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    /// The longest stitch along a row, mm. None: the cloth's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// None: the cloth's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay: Option<FillUnderlay>,
    /// How far inside the outline the underlay runs, mm, up to 3. None:
    /// 0.5 for the edge walk, 0.4 for the rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay_inset: Option<f64>,
    /// Between the rows of its underlay, mm, from 0.5 to 6: smaller,
    /// and there's more under it. None: the cloth's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay_spacing: Option<f64>,
    /// How far each end of a row is carried past the outline, mm. None:
    /// the cloth's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<f64>,
    /// After how many rows the needle points line up again. None: 4.
    /// Higher spreads them more evenly; 1 lines them all up, in ribs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stagger: Option<u32>,
    /// The rows open up across the shape, percent: 100 fades to bare
    /// cloth at the far side, −100 fades from the other side. A fading
    /// fill has no underlay unless it's asked for: it would show.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fade: f64,
    /// A line the rows follow, in place of running straight at `angle`:
    /// an arc, a peak, a wave, a line bent by hand. Each row is the line
    /// again, moved over sideways. Where it is on the cloth: its first
    /// subpath, from one end to the other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guide: Option<Path>,
    /// The figure the needle points make, row after row. It repeats
    /// every `stagger` rows; left to the engine, about as far down the
    /// rows as two stitches are long.
    #[serde(default, skip_serializing_if = "FillPattern::is_plain")]
    pub pattern: FillPattern,
    /// The rows turn with the shape, square to the way through it, as
    /// a satin's do: for a wide stroke that bends. They're sewn in
    /// stitches of `length`, and neither fade nor follow a line. A
    /// shape with no way through it is filled in straight rows, and a
    /// note says so.
    #[serde(default, skip_serializing_if = "is_false")]
    pub turning: bool,
    /// A pattern worked into the fill: the needle goes down wherever a
    /// row crosses one of its lines, so it shows in the fill as lines
    /// of needle points, the cloth covered all the same. Not in rows
    /// that turn with the shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<FillTexture>,
    /// How far the needle points along a row wander from the places
    /// the stagger gives them, percent, 0 to 100: none, and the rows'
    /// needle points make the lines a tatami has; more, and the lines
    /// break up into a grain with none to follow. The stitches are
    /// shorter for it, none longer than `length`, so there are more of
    /// them. The same every time the fill is sewn. Not in rows that
    /// turn with the shape.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub randomness: f64,
    /// The rows end unevenly, each turn of the thread as far short of
    /// the outline (or past it, `outside`) as chance has it, up to
    /// this, mm, 0 to [`Self::FEATHER_MOST`]: a ragged edge, as fur
    /// has, in place of a clean one. Not in rows that turn with the
    /// shape.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub feather: f64,
    /// Which ends of the rows are feathered, where `feather` is over
    /// zero.
    #[serde(default, skip_serializing_if = "FeatherEdges::is_both")]
    pub edges: FeatherEdges,
    /// The feathered ends go past the outline, the shape filled whole
    /// under them; false, they stop short of it and the shape's edge is
    /// thin.
    #[serde(default, skip_serializing_if = "is_false")]
    pub outside: bool,
}

/// Which ends of a fill's rows are feathered ([`FillStitch::feather`]):
/// where the rows start, going the way the fill's angle says (the left
/// of rows that lie level), where they end, or both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeatherEdges {
    Start,
    End,
    #[default]
    Both,
}

impl FeatherEdges {
    /// Every one, in the order they're offered.
    pub const ALL: [FeatherEdges; 3] = [FeatherEdges::Start, FeatherEdges::End, FeatherEdges::Both];

    pub(crate) fn is_both(&self) -> bool {
        *self == FeatherEdges::Both
    }

    /// Whether the rows' starts are feathered, and their ends.
    pub fn sides(self) -> (bool, bool) {
        (self != FeatherEdges::End, self != FeatherEdges::Start)
    }
}

/// A fill's style: how its needle points are scattered and its rows'
/// ends feathered, set together to a look. What a fill's own settings
/// say, not something kept beside them: a fill set by hand to what a
/// style has is that style.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FillStyle {
    /// Even rows, the needle points in lines, a clean edge.
    Tatami,
    /// The needle points a little off their lines: no grain to see.
    Natural,
    /// Scattered needle points and both ends of the rows ragged.
    Fur,
    /// Half scattered, the rows' far ends long and ragged, to run into
    /// the color beside.
    ThreadPainting,
}

impl FillStyle {
    /// Every one, in the order they're offered.
    pub const ALL: [FillStyle; 4] = [
        FillStyle::Tatami,
        FillStyle::Natural,
        FillStyle::Fur,
        FillStyle::ThreadPainting,
    ];

    /// After how many rows a style's needle points come round again.
    pub const STAGGER: u32 = 4;

    /// Its randomness, percent, how deep its feather, mm, and at which
    /// ends.
    pub fn settings(self) -> (f64, f64, FeatherEdges) {
        match self {
            FillStyle::Tatami => (0.0, 0.0, FeatherEdges::Both),
            FillStyle::Natural => (30.0, 0.0, FeatherEdges::Both),
            FillStyle::Fur => (75.0, 1.5, FeatherEdges::Both),
            FillStyle::ThreadPainting => (50.0, 2.5, FeatherEdges::End),
        }
    }

    /// As it's written for agents and read from them.
    pub fn name(self) -> &'static str {
        match self {
            FillStyle::Tatami => "tatami",
            FillStyle::Natural => "natural",
            FillStyle::Fur => "fur",
            FillStyle::ThreadPainting => "thread_painting",
        }
    }

    /// The style of that name, however it's spaced and cased.
    pub fn named(name: &str) -> Option<FillStyle> {
        let name: String = (name.chars())
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect();
        (FillStyle::ALL.into_iter()).find(|style| style.name().replace('_', "") == name)
    }
}

/// A pattern worked into a fill ([`FillStitch::texture`]): the same
/// that's sewn by itself in a running stitch as a motif fill or a
/// sashiko, set the same way, read for where its lines are. (How long
/// its own stitches would be, and how many times sewn, isn't read: the
/// fill's stitches are the fill's.)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FillTexture {
    /// A figure, its copies laid out over the area.
    Motif(MotifStitch),
    /// One of the patterns of sashiko.
    Sashiko(SashikoStitch),
}

/// A pattern of one's own, kept in the design that uses it
/// ([`crate::model::Design::patterns`]): a figure with a name, in a
/// folder, chosen as the engine's patterns are. What's sewn with it has
/// its figure (a motif's `figure`, as large as that one is set) and is
/// `named` for it: changed, the pattern is changed wherever the design
/// uses it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnPattern {
    /// What it's called: no other of the design's is, nor one of the
    /// engine's.
    pub name: String,
    /// The folder it's in. Empty: with those in no folder.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub folder: String,
    /// Its lines, mm, as large as it's sewn when it's first chosen.
    pub figure: Path,
    /// How far apart its copies are, and how they're laid out, when
    /// it's first chosen (as a motif's `tile` and `layout`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tile: Option<(f64, f64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<MotifLayout>,
}

/// The ways a pattern is sewn of a shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PatternMode {
    /// Its lines, in a running stitch: an open cover ([`Stitch::Motif`],
    /// [`Stitch::Sashiko`]).
    Motif,
    /// Worked into a fill, as lines of needle points
    /// ([`FillStitch::texture`]).
    Texture,
    /// Along the shape's outline, in a running stitch, in place of
    /// over all of it: a figure's copies one after another round it
    /// ([`MotifStitch::outline`]), a sashiko in a band inside it
    /// ([`SashikoStitch::band`]).
    Outline,
}

/// The figure a fill's needle points make.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FillPattern {
    /// None to speak of: each row's are a step along from the last's.
    #[default]
    Plain,
    /// Every other row's half a stitch along, as bricks are laid.
    Brick,
    /// Lines that zigzag across the rows.
    Chevron,
    /// Lines that wave across the rows.
    Wave,
    /// Diamonds.
    Diamond,
    /// Scattered: no line the eye can follow.
    Scatter,
}

impl FillPattern {
    /// Every one, in the order they're offered.
    pub const ALL: [FillPattern; 6] = [
        FillPattern::Plain,
        FillPattern::Brick,
        FillPattern::Chevron,
        FillPattern::Wave,
        FillPattern::Diamond,
        FillPattern::Scatter,
    ];

    pub(crate) fn is_plain(&self) -> bool {
        *self == FillPattern::Plain
    }

    /// Where row `k`'s needle points fall, as shares of a stitch along
    /// the row from where a plain row's would be; `every`: after how
    /// many rows the figure comes round again.
    pub fn shifts(self, k: usize, every: usize) -> (f64, Option<f64>) {
        let every = every.max(1);
        let t = (k % every) as f64 / every as f64;
        // Up to 1 and back down, once round.
        let peak = 1.0 - (2.0 * t - 1.0).abs();
        match self {
            FillPattern::Plain => (t, None),
            FillPattern::Brick => ((k % 2) as f64 * 0.5, None),
            FillPattern::Chevron => (peak * 0.5, None),
            FillPattern::Wave => (0.25 * (1.0 - (t * std::f64::consts::TAU).cos()), None),
            FillPattern::Diamond => (peak * 0.5, Some(1.0 - peak * 0.5)),
            FillPattern::Scatter => {
                // (The same for the same row, whatever else is sewn.)
                let mut x = (k as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
                x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                x ^= x >> 31;
                ((x >> 11) as f64 / (1u64 << 53) as f64, None)
            }
        }
    }
}

/// The lines a fill's rows can be given to follow, to start from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RowShape {
    /// Part of a circle.
    Arc,
    /// Two straight lines to a point in the middle.
    Peak,
    /// Up and down once.
    Wave,
}

impl RowShape {
    pub const ALL: [RowShape; 3] = [RowShape::Arc, RowShape::Peak, RowShape::Wave];

    /// How far down a peak's ends are from its point, of half its width.
    const PEAK_FALL: f64 = 0.5;
    /// How high a wave goes, of half its width.
    const WAVE_HEIGHT: f64 = 0.25;
    /// How much of a circle an arc is, degrees. Its ends lean a little
    /// under 60° from the way the rows run: rows follow a line no
    /// steeper and stay well apart.
    const ARC_DEGREES: f64 = 119.0;

    /// A line of this shape across `bounds`, for rows at `angle`
    /// degrees clockwise from level: [`RowShape::over`] its corners.
    pub fn across(self, bounds: Rect, angle: f64) -> Path {
        self.laid(bounds, angle, false)
    }

    /// The same (see [`RowShape::across`]), the other way up where it's
    /// `over`.
    pub fn laid(self, bounds: Rect, angle: f64, over: bool) -> Path {
        if bounds.is_empty() {
            return Path::new();
        }
        let (min, max) = (bounds.min, bounds.max);
        self.over(&[min, pt(max.x, min.y), max, pt(min.x, max.y)], angle, over)
    }

    /// A line of this shape across what `ring` goes round, for rows at
    /// `angle` degrees clockwise from level: from one side of it to the
    /// other the way the rows run, through its middle, bulging up the
    /// cloth (`over`: down it). It's what `FillStitch::guide` takes, to
    /// be bent further by hand: an arc and a peak have their ends and
    /// their top, a wave its ends, its middle and its two crests. Empty,
    /// across nothing wide enough.
    pub fn over(self, ring: &[Point], angle: f64, over: bool) -> Path {
        let along = Point::from_angle(angle.to_radians());
        let up = if over { along.perp() } else { -along.perp() };
        let reach = |way: Point| {
            (ring.iter().map(|at| at.dot(way))).fold(None, |ends: Option<(f64, f64)>, far| {
                Some(ends.map_or((far, far), |(least, most)| (least.min(far), most.max(far))))
            })
        };
        let (Some(side), Some(height)) = (reach(along), reach(up)) else {
            return Path::new();
        };
        let half = (side.1 - side.0) / 2.0;
        if !half.is_finite() || half < 0.1 {
            return Path::new();
        }
        let middle = along * ((side.0 + side.1) / 2.0) + up * ((height.0 + height.1) / 2.0);
        // So far along and so far up, in half widths: a step that far,
        // and the place it is from the middle.
        let step = |x: f64, y: f64| (along * x + up * y) * half;
        let place = |x: f64, y: f64| middle + step(x, y);
        // A line through posts: each a place and the handle the line
        // leaves it by (it comes in by the same, the other way).
        let through = |posts: &[(Point, Point)]| Subpath {
            start: posts[0].0,
            segments: (posts.windows(2))
                .map(|pair| Segment::Cubic(pair[0].0 + pair[0].1, pair[1].0 - pair[1].1, pair[1].0))
                .collect(),
            closed: false,
        };
        let line = match self {
            // Straight down to either side from a point at the middle.
            RowShape::Peak => Subpath {
                start: place(-1.0, -RowShape::PEAK_FALL),
                segments: vec![
                    Segment::Line(place(0.0, 0.0)),
                    Segment::Line(place(1.0, -RowShape::PEAK_FALL)),
                ],
                closed: false,
            },
            // One turn of a sine: a point at each quarter of it, and
            // handles a third of a quarter long that leave each at the
            // sine's own slope there.
            RowShape::Wave => {
                let posts: Vec<(Point, Point)> = (0..=4)
                    .map(|quarter| {
                        let turn = f64::from(quarter) * std::f64::consts::FRAC_PI_2;
                        let x = f64::from(quarter) / 2.0 - 1.0;
                        let slope = RowShape::WAVE_HEIGHT * std::f64::consts::PI * turn.cos();
                        (
                            place(x, RowShape::WAVE_HEIGHT * turn.sin()),
                            step(1.0 / 6.0, slope / 6.0),
                        )
                    })
                    .collect();
                through(&posts)
            }
            // Part of a circle whose top is the middle: its two ends
            // and its top, each half of it one curve.
            RowShape::Arc => {
                let half_turn = RowShape::ARC_DEGREES.to_radians() / 2.0;
                let radius = 1.0 / half_turn.sin();
                // (How long a handle is, for a curve to be so much of a
                // circle.)
                let handle = radius * 4.0 / 3.0 * (half_turn / 4.0).tan();
                let posts = [-half_turn, 0.0, half_turn].map(|turn: f64| {
                    let at = place(radius * turn.sin(), radius * (turn.cos() - 1.0));
                    (at, step(handle * turn.cos(), -handle * turn.sin()))
                });
                through(&posts)
            }
        };
        Path { subpaths: vec![line] }
    }
}

impl FillStitch {
    /// The deepest a feather is, mm.
    pub const FEATHER_MOST: f64 = 5.0;
    /// The most rows a fill's stagger is set to with its style.
    pub const STAGGER_MOST: u32 = 8;

    /// After how many rows the needle points come round again where
    /// that's left to the engine and the points make no figure.
    fn stagger_said(&self) -> Option<u32> {
        match (self.stagger, self.pattern) {
            (Some(rows), _) => Some(rows.max(1)),
            (None, FillPattern::Plain) => Some(FillStyle::STAGGER),
            (None, _) => None,
        }
    }

    /// After how many rows the needle points come round again, in rows
    /// `spacing` apart of stitches `length` long, mm: what's said; or,
    /// left to the engine, four for plain rows, two for bricks, and for
    /// a figure about as many as two stitches are long.
    pub fn stagger_rows(&self, spacing: f64, length: f64) -> u32 {
        let usual = match self.pattern {
            FillPattern::Plain => FillStyle::STAGGER,
            FillPattern::Brick => 2,
            _ => ((2.0 * length / spacing).round() as u32).clamp(4, 96),
        };
        self.stagger.map_or(usual, |rows| rows.max(1))
    }

    /// The style its settings are: None, of ones that are no style's
    /// (Custom). Whether its feather is inside the outline or outside
    /// is no part of a style, nor which ends would be feathered of a
    /// fill with no feather.
    pub fn style(&self) -> Option<FillStyle> {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        (FillStyle::ALL.into_iter()).find(|style| {
            let (randomness, feather, edges) = style.settings();
            self.stagger_said() == Some(FillStyle::STAGGER)
                && near(self.randomness, randomness)
                && near(self.feather, feather)
                && (feather == 0.0 || self.edges == edges)
        })
    }

    /// Makes it of a style: the stagger, the randomness, the feather
    /// and its ends. Everything else stays: the thread's the object's,
    /// and the angle, the spacing, the stitch length, the fade, what's
    /// under it and whether a feather is inside or outside are as they
    /// were.
    pub fn set_style(&mut self, style: FillStyle) {
        let (randomness, feather, edges) = style.settings();
        self.stagger = (self.pattern != FillPattern::Plain).then_some(FillStyle::STAGGER);
        self.randomness = randomness;
        self.feather = feather;
        self.edges = edges;
    }

    /// The longest a stitch is left to be, mm, where a pattern is worked
    /// into a fill that doesn't say its own length.
    pub const WORKED_LENGTH_MOST: f64 = 7.0;

    /// The longest stitch along a row on this cloth, mm: the length
    /// that's said, or the cloth's. With a pattern worked into rows that
    /// don't say theirs, twice the cloth's and [`Self::WORKED_LENGTH_MOST`]
    /// at most: the fill's own needle points, a stitch apart, would hide
    /// the pattern's among them.
    pub fn length_on(&self, cloth: &FabricPreset) -> f64 {
        self.length.unwrap_or_else(|| {
            // (A turning fill is sewn in columns: no pattern is worked in.)
            if self.texture.is_some() && !self.turning {
                (2.0 * cloth.fill_length).min(Self::WORKED_LENGTH_MOST.max(cloth.fill_length))
            } else {
                cloth.fill_length
            }
        })
    }

    /// How near a guide's points are to a laid line's, mm, to be it:
    /// what a line kept in a file and read again is within.
    const SAME_LINE: f64 = 0.05;

    /// Which line the guide is, as [`RowShape::over`] lays one across
    /// `ring` (the points the fill's outline goes through) at the
    /// fill's angle, and whether it's the other way up. None: no guide,
    /// or one bent by hand.
    pub fn rows(&self, ring: &[Point]) -> Option<(RowShape, bool)> {
        let has = self.guide.as_ref()?.subpaths.first()?.anchors();
        let last = has.len().saturating_sub(1);
        // (From either end: rows run neither way along themselves.)
        let same = |laid: &Path| {
            laid.subpaths.first().is_some_and(|line| {
                let laid = line.anchors();
                let matches = |back: bool| {
                    (0..laid.len()).all(|i| {
                        let (a, b) = (&laid[i], &has[if back { last - i } else { i }]);
                        a.at.distance(b.at) <= FillStitch::SAME_LINE && (i == 0 || i == last || a.corner == b.corner)
                    })
                };
                laid.len() == has.len() && (matches(false) || matches(true))
            })
        };
        RowShape::ALL.into_iter().find_map(|shape| {
            [false, true]
                .into_iter()
                .find(|over| same(&shape.over(ring, self.angle, *over)))
                .map(|over| (shape, over))
        })
    }

    /// Has the rows follow a line of `shape` across `ring` (the points
    /// the fill's outline goes through); and, where they do already,
    /// one the other way up.
    pub fn lay(&mut self, shape: RowShape, ring: &[Point]) {
        let over = self.rows(ring) == Some((shape, false));
        let line = shape.over(ring, self.angle, over);
        self.guide = (!line.is_empty()).then_some(line);
    }

    /// Turns the rows of a fill whose outline goes through `ring` to
    /// run at `angle`, and their guide with them. An arc, a peak or a
    /// wave is laid again across the fill that way, the same way up;
    /// any other line is turned about the middle of its ends (see
    /// [`FillStitch::turn_to`]).
    pub fn turn_over(&mut self, ring: &[Point], angle: f64) {
        let Some((shape, over)) = self.rows(ring) else {
            self.turn_to(angle);
            return;
        };
        // (Rows half a turn on are the same rows, and a shape laid for
        // them is the other way up.)
        let asked = angle - self.angle;
        let halves = if asked.abs() <= 90.0 {
            0.0
        } else {
            (asked / 180.0).round()
        };
        let other = halves.rem_euclid(2.0) == 1.0;
        let line = shape.over(ring, angle, over != other);
        self.angle = angle;
        if !line.is_empty() {
            self.guide = Some(line);
        }
    }

    /// Turns the rows to run at `angle`, and their guide round with
    /// them, about the middle of its ends. Rows run neither way along
    /// themselves, so the guide takes the shorter turn there: a quarter
    /// turn at the most.
    pub fn turn_to(&mut self, angle: f64) {
        let by = (angle - self.angle + 90.0).rem_euclid(180.0) - 90.0;
        self.angle = angle;
        if let Some(guide) = &mut self.guide
            && let Some(line) = guide.subpaths.first()
        {
            let middle = line.start.midpoint(line.end());
            *guide = guide.transformed(Transform::rotate(by.to_radians()).about(middle));
        }
    }

    /// Moves point `index` of the guide to `to` (see
    /// [`Subpath::dragged`]): the rows bend through it. False: there's
    /// no such point.
    pub fn drag_guide(&mut self, index: usize, to: Point) -> bool {
        let Some(line) = self.guide.as_mut().and_then(|guide| guide.subpaths.first_mut()) else {
            return false;
        };
        match line.dragged(index, to) {
            Some(bent) => {
                *line = bent;
                true
            }
            None => false,
        }
    }
}

/// Rings of running stitch following the outline inward.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ContourStitch {
    /// Between rings, mm. None: 0.45.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    /// The stitch length, mm. None: the cloth's running stitch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// One line from the outline in to the middle, in place of rings.
    #[serde(default, skip_serializing_if = "is_false")]
    pub spiral: bool,
}

/// One wandering line through an area, in one of the meander's
/// patterns: the classic one never crosses itself.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MeanderStitch {
    /// The pattern the line makes.
    #[serde(default, skip_serializing_if = "is_default")]
    pub pattern: MeanderPattern,
    /// How large the pattern's forms are, mm. None: the pattern's own
    /// ([`MeanderPattern::usual`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
    /// How far the line keeps from itself, mm. None: the pattern's own
    /// (3, of the classic one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    /// The stitch length, mm. None: the cloth's running stitch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// How round the line's bends are, percent. None: the pattern's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smoothness: Option<f64>,
    /// How unlike one another the pattern's forms and bends are,
    /// percent. None: the pattern's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub randomness: Option<f64>,
    /// The pattern turned, degrees.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rotation: f64,
    /// Which of the lines there could be: another number, another line,
    /// the same number the same line.
    #[serde(default, skip_serializing_if = "is_default")]
    pub seed: u32,
    /// The line may cross itself: a loop is a loop, a figure is closed
    /// where the line crosses at its foot, and bends go further. None:
    /// as the pattern comes (the one with loops crosses, the others
    /// don't).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crossings: Option<bool>,
    /// How far the line keeps from the shape's edge, mm. None: the
    /// pattern's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub padding: Option<f64>,
}

/// The patterns a meander's line makes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeanderPattern {
    /// Round, uneven bends that never cross.
    #[default]
    Classic,
    /// A line with small loops along it.
    Loopy,
    /// Straight lines and corners.
    Geometric,
    /// Spirals, one after another.
    Spiral,
    /// Small hearts along the line.
    Heart,
    /// Leaves along the line.
    Leaf,
    /// Small flowers along the line.
    Floral,
    /// Rounds like pebbles, side by side.
    Pebble,
    /// Stars along the line.
    Star,
    /// Waves, one line under another.
    Wave,
    /// Curved drops.
    Paisley,
    /// The classic one, small and close.
    Micro,
}

/// Strokes of running stitch over an area, each a line of its own: the
/// cloth shows between them, as between the hairs of a coat drawn with
/// a pen. What's left as `None` is the pattern's own (see
/// [`FlowPattern::usual`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlowStitch {
    /// How the strokes are laid and drawn.
    #[serde(default, skip_serializing_if = "is_default")]
    pub pattern: FlowPattern,
    /// Which of the textures there could be: another number, other
    /// strokes, the same number the same strokes.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub seed: u32,
    /// How long a stroke is along its own line, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<f64>,
    /// How unlike in length the strokes are, percent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_variation: Option<f64>,
    /// How far a stroke is from the ones beside it, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    /// How unlike that distance is from one to the next, percent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing_variation: Option<f64>,
    /// The way the strokes go, degrees: 0 to the right, 90 down the
    /// cloth.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub angle: f64,
    /// How far a stroke may turn from that way, degrees to either side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle_variation: Option<f64>,
    /// How much a stroke bends along its length, percent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curvature: Option<f64>,
    /// How unlike in their bend the strokes are, percent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curvature_variation: Option<f64>,
    /// How far a stroke is moved from its even place, percent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jitter: Option<f64>,
    /// How far the strokes keep from the shape's edge, mm. None: 0.3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub padding: Option<f64>,
    /// A stroke may cross another, or come as near as it will. Off: one
    /// that would is cut short where it would, or left out.
    #[serde(default, skip_serializing_if = "is_false")]
    pub overlap: bool,
    /// The stitch length, mm: a stroke is cut into stitches no longer.
    /// None: 2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// The shortest stitch a stroke is cut into, mm. None: 0.5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortest: Option<f64>,
    /// How many times each stroke is sewn: there, back, there again.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub passes: u32,
    /// What the thread does from one stroke to the next.
    #[serde(default, skip_serializing_if = "is_default")]
    pub connection: FlowJoin,
    /// The longest way from one stroke to the next that's sewn across
    /// or carried, mm: the thread is cut for a longer one. None: 3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jump: Option<f64>,
    /// What says which way the strokes go at each place. (A feather, a
    /// radial flow and curls have their own way, whatever this says.)
    #[serde(default, skip_serializing_if = "is_default")]
    pub direction: FlowDirection,
    /// Lines the strokes follow, each from its first point to its
    /// last: they're drawn on the cloth to say a way, and never sewn.
    /// With [`FlowDirection::Guides`] the strokes go the way of the
    /// lines near them; a feather's stem is the first of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guides: Vec<Path>,
    /// The point strokes go from, or to ([`FlowDirection::Radial`],
    /// [`FlowPattern::Radial`]). None: the middle of the shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub centre: Option<Point>,
    /// Strokes go to that point, not from it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub inward: bool,
    /// How far the strokes are turned from the way a point or the
    /// outline gives them, degrees: a quarter turn from the outline's
    /// way is in from the edge.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub turn: f64,
    /// The angle a feather's barbs leave its stem at, degrees. None: 45.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<f64>,
    /// A feather's barbs leave the stem by turns, one side then the
    /// other, each its own length; off, in pairs alike.
    #[serde(default, skip_serializing_if = "is_false")]
    pub staggered: bool,
    /// How many times round a curl goes. None: 1.25.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns: Option<f64>,
}

impl Default for FlowStitch {
    fn default() -> FlowStitch {
        FlowStitch {
            pattern: FlowPattern::default(),
            seed: 1,
            stroke: None,
            stroke_variation: None,
            spacing: None,
            spacing_variation: None,
            angle: 0.0,
            angle_variation: None,
            curvature: None,
            curvature_variation: None,
            jitter: None,
            padding: None,
            overlap: false,
            length: None,
            shortest: None,
            passes: 1,
            connection: FlowJoin::default(),
            jump: None,
            direction: FlowDirection::default(),
            guides: Vec::new(),
            centre: None,
            inward: false,
            turn: 0.0,
            branch: None,
            staggered: false,
            turns: None,
        }
    }
}

/// How a flow's strokes are laid and drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowPattern {
    /// Short strokes, a little bent, all much the same way: a coat.
    #[default]
    Fur,
    /// Long strands that go the same way side by side, in waves.
    Hair,
    /// A stem with barbs leaving it to both sides: a feather, a fern.
    Feather,
    /// Strokes in rings about a point, going from it or to it: a
    /// flower, a sunburst.
    Radial,
    /// Small curls, each turned its own way: wool.
    Curly,
    /// Short strokes each its own way, spread evenly: grass, a sketch.
    Scatter,
}

/// What says which way a flow's strokes go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowDirection {
    /// The same way everywhere: the flow's angle.
    #[default]
    Angle,
    /// The way of the guide lines near each place, one or many; with
    /// none drawn yet, the angle.
    Guides,
    /// From a point, or to it.
    Radial,
    /// Along the shape's outline.
    Boundary,
}

/// What the thread does from one of a flow's strokes to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowJoin {
    /// Sewn on to the next only where the way is short, inside the
    /// shape and lies along both strokes, and cut between the rest: no
    /// thread is left across the strokes.
    #[default]
    Auto,
    /// The needle is carried across with the thread uncut, and nothing
    /// is sewn between strokes: the thread lies loose there, to snip.
    Jump,
    /// Sewn across where the way is short and inside the shape, and
    /// cut otherwise: no thread is left loose.
    Connected,
    /// Cut after every stroke.
    Trim,
}

/// Open lines following the outline inward.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RippleStitch {
    /// Between lines, mm. None: 2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    /// The stitch length, mm. None: the cloth's running stitch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// One line from the outline in to the middle, in place of rings.
    #[serde(default, skip_serializing_if = "is_false")]
    pub spiral: bool,
}

/// One stripe of a tartan's sett.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stripe {
    pub color: Color,
    /// mm.
    pub width: f64,
}

/// A tartan. Its threads are its stripes': the object's own thread
/// isn't sewn.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TartanStitch {
    /// The stripes, from a turning point of the pattern to the next:
    /// they're laid out and then back again, over and over.
    #[serde(default)]
    pub sett: Vec<Stripe>,
    /// How far the cloth is turned, degrees clockwise.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub angle: f64,
    /// Between rows where a thread crosses itself, mm. None: the
    /// cloth's fill spacing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    /// The longest stitch along a row, mm. None: the cloth's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// The stripes are laid one way only, along the angle, as a fill's
    /// rows run: a striped cloth and not a check. Else they're laid
    /// both ways, across each other (as a tartan from before this was
    /// is).
    #[serde(default, skip_serializing_if = "is_false")]
    pub one_way: bool,
}

impl TartanStitch {
    /// The threads, in the order they're sewn: each once, as the sett
    /// first names it.
    pub fn threads(&self) -> Vec<Color> {
        let mut out: Vec<Color> = Vec::new();
        for stripe in &self.sett {
            if !out.contains(&stripe.color) {
                out.push(stripe.color);
            }
        }
        out
    }
}

/// The figures a motif fill can repeat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motif {
    #[default]
    Wave,
    Chevron,
    Scallop,
    Loop,
    Steps,
}

/// How the copies of a motif are laid out over an area.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotifLayout {
    /// Rows and columns.
    #[default]
    Grid,
    /// Every other row half a copy across.
    Brick,
    /// Every other column half a copy down.
    BrickColumn,
    /// As bricks, the rows closer: as hexagons are packed.
    Hex,
    /// And as bricks by columns, the columns closer.
    HexColumn,
}

/// A figure repeated in rows of running stitch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MotifStitch {
    /// One of the engine's own figures (sewn unless `figure` has one
    /// drawn by hand).
    #[serde(default)]
    pub motif: Motif,
    /// The direction of the rows, degrees clockwise from level.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub angle: f64,
    /// The width of one figure, mm. None: 5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    /// Between rows, mm. None: the figure's width.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    /// The stitch length, mm. None: the cloth's running stitch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// A figure drawn by hand, sewn in place of `motif`: its lines, mm,
    /// at the size they're sewn (wherever they were drawn: it's copied
    /// from its own top left corner). A copy is sewn from the start of
    /// its first line to the end of its last, and on to the next copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub figure: Option<Path>,
    /// How far apart the copies of a drawn figure are, across and down,
    /// mm. None: as far as it's wide and tall (they touch).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tile: Option<(f64, f64)>,
    /// How the copies are laid out. None: the engine's own figures in
    /// rows, each over the one below; a drawn one as bricks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<MotifLayout>,
    /// Which of the engine's patterns ([`crate::patterns`]) `figure`
    /// is, by its name. None: one drawn by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named: Option<String>,
    /// Along the object's lines, in place of rows over its area: the
    /// figure's copies one after another, bent to follow each line,
    /// the middle of their height on it and their top outside a shape
    /// (see [`crate::stitch::motif::along`]). They're as far apart as
    /// `tile` says across; the rest of the layout says nothing then.
    #[serde(default, skip_serializing_if = "is_false")]
    pub outline: bool,
    /// How many times each stitch is sewn before the next: 1, or 3 or 5
    /// (a bean stitch), as a sashiko's.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub bean: u32,
}

impl Default for MotifStitch {
    fn default() -> Self {
        MotifStitch {
            motif: Motif::default(),
            angle: 0.0,
            size: None,
            spacing: None,
            length: None,
            figure: None,
            tile: None,
            layout: None,
            named: None,
            outline: false,
            bean: 1,
        }
    }
}

impl MotifStitch {
    /// A motif fill of a figure drawn by hand (see `figure`).
    pub fn drawn(figure: Path) -> MotifStitch {
        MotifStitch {
            figure: Some(figure),
            ..MotifStitch::default()
        }
    }
}

/// A border: a running stitch that goes over its own holes, its stitches
/// shorter round a curve and a hole in every corner. Along the path;
/// round it, where it's closed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BorderStitch {
    /// How long its stitches are on the straight, mm. None: 2.4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// How many times it goes over its line, 1 to 5.
    #[serde(default = "two", skip_serializing_if = "is_two")]
    pub passes: u32,
}

impl Default for BorderStitch {
    fn default() -> Self {
        BorderStitch {
            length: None,
            passes: 2,
        }
    }
}

/// The patterns of sashiko.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SashikoPattern {
    /// Hemp leaf: six-pointed stars of triangles, each with lines from
    /// its middle to its corners.
    #[default]
    Asanoha,
    /// Scales: triangles.
    Uroko,
    /// Tortoise shell: hexagons.
    Kikko,
    /// Well curb: pairs of lines across and down.
    Igeta,
    /// Linked manji: a key fret, on the slant.
    Sayagata,
    /// Blue ocean waves: arcs, each on the tops of the two under it.
    Seigaiha,
    /// Fishing net: waves that touch.
    Amime,
    /// Seven treasures: circles, each over a quarter of the next.
    Shippo,
    /// Arrow feathers: lines with slants between them, one way and the
    /// other by turns.
    Yabane,
    /// Rising steam: waves that swell apart and draw together.
    Tatewaku,
}

impl SashikoPattern {
    /// In the order they're offered.
    pub const ALL: [SashikoPattern; 10] = [
        SashikoPattern::Asanoha,
        SashikoPattern::Uroko,
        SashikoPattern::Kikko,
        SashikoPattern::Igeta,
        SashikoPattern::Sayagata,
        SashikoPattern::Seigaiha,
        SashikoPattern::Amime,
        SashikoPattern::Shippo,
        SashikoPattern::Yabane,
        SashikoPattern::Tatewaku,
    ];
}

/// A sashiko: an area sewn over with a pattern, in a running stitch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SashikoStitch {
    #[serde(default)]
    pub pattern: SashikoPattern,
    /// How large the pattern is, mm (3 to 40). None: 8.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    /// The stitch length, mm (1 to 6). None: the cloth's running stitch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// How far the pattern is turned, degrees clockwise.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub angle: f64,
    /// How many times each stitch is sewn before the next: 1, or 3 or 5
    /// (a bean stitch).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub bean: u32,
    /// Sewn only this far in from the shape's outline, mm: a band of
    /// the pattern along it, in place of the whole shape. None: over
    /// all of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub band: Option<f64>,
}

impl Default for SashikoStitch {
    fn default() -> Self {
        SashikoStitch {
            pattern: SashikoPattern::Asanoha,
            size: None,
            length: None,
            angle: 0.0,
            bean: 1,
            band: None,
        }
    }
}

/// A blanket stitch (an E stitch): for the edge of an appliqué or a patch.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BlanketStitch {
    /// Between prongs, mm. None: 2.5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    /// How long the prongs are, mm. None: 2.5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    /// Prongs on the other side of the line. (A closed path's point
    /// inward unless this is set.)
    #[serde(default, skip_serializing_if = "is_false")]
    pub flip: bool,
}

/// How yarn is laid over what a shape encloses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum YarnRows {
    /// Round and round, following the outline.
    #[default]
    Spiral,
    /// Back and forth, in straight rows.
    Zigzag,
}

/// The corner zigzag rows of yarn begin in: of the rows as they're
/// turned by their angle, so that with level rows it's the shape's own
/// corner, the top being its first row and the left that row's left end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum YarnCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl YarnCorner {
    /// Every one, in the order they're offered.
    pub const ALL: [YarnCorner; 4] = [
        YarnCorner::TopLeft,
        YarnCorner::TopRight,
        YarnCorner::BottomLeft,
        YarnCorner::BottomRight,
    ];
}

/// Couching: a yarn laid on the cloth along the path and tacked down
/// by the needle's thread, in small triangles that point the way it's
/// sewn (see [`crate::stitch::couching`]). The yarn comes from the
/// couching foot, not from the design: the person lays it where each
/// line starts and cuts it where the line ends, so the machine is
/// stopped before every line and after the object.
///
/// Along the path as it comes: each subpath a line of yarn. Or, of a
/// closed outline, over what it encloses (`fill`): rows of yarn a
/// triangle's width apart, in as few lines as they can be laid in.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CouchingStitch {
    /// From one triangle to the next along the line, mm. None: 3. Sewn
    /// no closer than 1.5 and no further apart than 6, whatever's kept
    /// (see [`CouchingStitch::spacing_sewn`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    /// How far a triangle reaches across the yarn, mm: a little wider
    /// than the yarn. None: 1.8. Sewn from 0.8 to 4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    /// The yarn fills what the outline encloses, where it's a closed
    /// one (see [`CouchingStitch::fills`]). False: it's laid along the
    /// outline.
    #[serde(default, skip_serializing_if = "is_false")]
    pub fill: bool,
    /// Filling: round and round, or back and forth.
    #[serde(default, skip_serializing_if = "is_default")]
    pub rows: YarnRows,
    /// Round and round, from the middle outward. False: from the
    /// outline inward. (Kept through a time in zigzag rows, which don't
    /// read it.)
    #[serde(default, skip_serializing_if = "is_false")]
    pub center: bool,
    /// Back and forth, the corner the first row begins in. None: the
    /// one that lays the least yarn between the shape's parts. (Kept
    /// through a time as a spiral, which doesn't read it.)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner: Option<YarnCorner>,
    /// Filling, the yarn ends on the point it began at: some rows laid
    /// on the way in and the rest on the way back. False: at the far
    /// end of its rows.
    #[serde(default, skip_serializing_if = "is_false")]
    pub back: bool,
    /// The direction of zigzag rows, degrees clockwise from level, as
    /// a fill's.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub angle: f64,
    /// A line zigzag rows follow in place of running straight, as a
    /// fill's (see [`FillStitch::guide`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guide: Option<Path>,
}

impl CouchingStitch {
    /// The closest and the furthest apart its triangles are sewn, mm:
    /// closer, the needle would go back over the yarn too often for
    /// the foot.
    pub const SPACINGS: (f64, f64) = (1.5, 6.0);
    /// The narrowest and the widest its triangles are sewn, mm.
    pub const WIDTHS: (f64, f64) = (0.8, 4.0);

    /// From one triangle to the next as it's sewn, mm: what's kept, or
    /// the usual 3, within [`CouchingStitch::SPACINGS`].
    pub fn spacing_sewn(&self) -> f64 {
        (self.spacing.filter(|spacing| spacing.is_finite()))
            .unwrap_or(defaults::COUCHING_SPACING)
            .clamp(Self::SPACINGS.0, Self::SPACINGS.1)
    }

    /// How wide its triangles are as they're sewn, mm: what's kept, or
    /// the usual 1.8, within [`CouchingStitch::WIDTHS`].
    pub fn width_sewn(&self) -> f64 {
        (self.width.filter(|width| width.is_finite()))
            .unwrap_or(defaults::COUCHING_WIDTH)
            .clamp(Self::WIDTHS.0, Self::WIDTHS.1)
    }

    /// How far apart rows of yarn are laid over a shape, mm: a
    /// triangle's width, so that the triangles of one row meet the
    /// next's, and never under a millimetre.
    pub fn row_gap(&self) -> f64 {
        self.width_sewn().max(1.0)
    }

    /// Whether the yarn fills what `path` encloses: it's set to, and
    /// the path has a closed outline. (Set to fill, a line is couched
    /// along itself all the same.)
    pub fn fills(&self, path: &Path) -> bool {
        self.fill && path.subpaths.iter().any(|outline| outline.closed)
    }

    /// Whether the yarn fills what `path` encloses in zigzag rows:
    /// rows with a direction, set as a fill's is.
    pub fn zigzags(&self, path: &Path) -> bool {
        self.rows == YarnRows::Zigzag && self.fills(path)
    }

    /// Its rows' direction set the way a fill's is: `set` is given a
    /// fill with this stitch's angle and guide, and what it leaves
    /// them as is kept.
    pub fn aim<T>(&mut self, set: impl FnOnce(&mut FillStitch) -> T) -> T {
        let mut rows = self.aimed();
        let done = set(&mut rows);
        self.angle = rows.angle;
        self.guide = rows.guide;
        done
    }

    /// A fill whose rows run as this stitch's zigzag rows do.
    pub fn aimed(&self) -> FillStitch {
        FillStitch {
            angle: self.angle,
            guide: self.guide.clone(),
            ..FillStitch::default()
        }
    }
}

/// A grid of crosses.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CrossStitch {
    /// The side of each cross, mm. None: 2.5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cell: Option<f64>,
}

/// An appliqué.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AppliqueStitch {
    /// The width of the satin that covers the cloth's edge, mm. None: 3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    /// Between the cover's stitches, mm. None: the cloth's satin spacing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    /// A line of running stitch under the cover, along its middle. None:
    /// yes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay: Option<bool>,
    /// How much of the cover's width is inside the piece's edge, %.
    /// None: 50, half of it each side. It's sewn no further in or out
    /// than keeps the edge and the tack-down under it
    /// ([`AppliqueStitch::position_range`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<f64>,
}

/// A photograph sewn from its light and dark, in one thread.
///
/// The object's path is the picture's frame: four corners from the
/// picture's top left, clockwise, however it's been moved, turned,
/// stretched or flipped since. A path made some other shape has the
/// picture upright over the whole of it and sews what's inside.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhotoStitch {
    /// Which of the design's pictures.
    pub image: ImageId,
    /// The way it's sewn.
    #[serde(flatten)]
    pub style: PhotoStyle,
    /// −100 to 100: flatter, or starker, than the photo's own light and
    /// dark (which are stretched to the whole range first).
    #[serde(default)]
    pub contrast: f64,
    /// Sewn on dark cloth in a light thread: the thread is the photo's
    /// light, where on light cloth it's its dark.
    #[serde(default, skip_serializing_if = "is_false")]
    pub dark_cloth: bool,
    /// Some: the photo's background is left bare, its subject sewn alone
    /// (what's see-through in it or, when nothing is, the plain surround
    /// its edges are in). The number is how unlike its edges the photo
    /// can be and still be background, 0 to 1: more takes more away.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<f64>,
}

impl PhotoStitch {
    /// The thread a photo is sewn in until it's given another: a dark
    /// one, or on dark cloth a light one.
    pub const DARK_THREAD: Color = Color::rgb(0x1d, 0x22, 0x38);
    pub const LIGHT_THREAD: Color = Color::rgb(0xf0, 0xf0, 0xf0);
    /// How much of the photo is taken for background when that's first
    /// asked (see [`PhotoStitch::background`]).
    pub const BACKGROUND_TOLERANCE: f64 = 0.3;

    /// A photo of the picture `image`, as one first comes in: Flash rows.
    pub fn of(image: ImageId) -> PhotoStitch {
        PhotoStitch {
            image,
            style: PhotoStyle::Flash(FlashRows::default()),
            contrast: 0.0,
            dark_cloth: false,
            background: None,
        }
    }
}

/// The ways a photo is sewn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "style", rename_all = "snake_case")]
pub enum PhotoStyle {
    /// Parallel rows across the picture, wide where it's dark.
    Flash(FlashRows),
    /// One line of running stitch wandering over the picture, its loops
    /// close where it's dark.
    Reef(ReefLine),
}

/// Flash: where the photo is dark a row is a satin as wide as the rows
/// are apart, so the rows close up into solid thread; as it lightens the
/// satin narrows, then opens into a looser and looser zigzag, and where
/// the photo is lightest it's a running stitch. Lengths are mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FlashRows {
    /// Which way the rows run, degrees (0 = across, 90 = up and down),
    /// from the frame's top edge.
    pub angle: f64,
    /// How far apart the rows are: closer shows more of the photo, in
    /// more stitches.
    pub spacing: f64,
    /// A zigzag's stitches, one side to the next along the row: a
    /// satin's spacing.
    pub density: f64,
    /// A running stitch's length, where the photo is light.
    pub run: f64,
    /// A zigzag is never narrower than this: where the photo is lighter
    /// than that sews, its stitches are further apart instead.
    pub min_width: f64,
    /// How much cloth a thread hides, across it.
    pub thread_width: f64,
    /// How thread on cloth darkens with coverage: 1 covers in proportion
    /// to the photo's (gamma-encoded) darkness, 2.2 in proportion to the
    /// light it should reflect. More sews midtones heavier.
    pub gamma: f64,
}

impl Default for FlashRows {
    fn default() -> Self {
        FlashRows {
            angle: 0.0,
            spacing: 1.6,
            density: 0.45,
            run: 2.5,
            min_width: 0.5,
            thread_width: 0.35,
            gamma: 1.0,
        }
    }
}

/// Reef: one thread wandering over the picture like coral, in a running
/// stitch that never crosses itself and ends where it began. Lengths are
/// mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReefLine {
    /// How far apart the line's loops lie where the photo is darkest.
    pub spacing: f64,
    /// And where it's lightest.
    pub open: f64,
    /// The longest stitch (they're shorter where the loops are close).
    pub stitch: f64,
    /// How much what's darker or lighter than its surroundings is made
    /// more so, 0 (as the photo) to 2: features stand out of their
    /// shading.
    pub detail: f64,
    /// How the line goes: 0 in short twigs branching every way
    /// ([`ReefLine::CORAL`]), towards 1 in long winding passages
    /// ([`ReefLine::MAZE`]).
    pub winding: f64,
    /// Which of the many lines that would do: the same number, the same
    /// line.
    pub seed: u64,
}

impl ReefLine {
    pub const CORAL: f64 = 0.0;
    pub const MAZE: f64 = 0.9;
}

impl Default for ReefLine {
    fn default() -> Self {
        ReefLine {
            spacing: 0.8,
            open: 10.0,
            stitch: 2.0,
            detail: 1.0,
            winding: ReefLine::CORAL,
            seed: 1,
        }
    }
}

/// The settings that don't depend on the cloth, mm.
pub mod defaults {
    pub const SATIN_SPLIT: f64 = 7.0;
    /// The shortest and longest a satin's figure may be asked to be
    /// along the column (one of its repeats).
    pub const PATTERN_SHORTEST: f64 = 1.0;
    pub const PATTERN_LONGEST: f64 = 100.0;
    /// The shortest part a satin's figure leaves of a stitch, and the
    /// least and most it may be asked to be.
    pub const PATTERN_MARGIN: f64 = 0.8;
    pub const PATTERN_MARGIN_LEAST: f64 = 0.3;
    pub const PATTERN_MARGIN_MOST: f64 = 3.0;
    /// The most of a column's width the margin is where it isn't said:
    /// a figure is drawn where a stitch is three margins long or more,
    /// so on a column narrower than 2.7 mm the margin is less than the
    /// usual one, and the figure has room.
    pub const PATTERN_MARGIN_SHARE: f64 = 0.3;
    /// Lines whose ends come this near each other, mm, touch (for a
    /// running stitch that joins the lines it's given).
    pub const LINES_TOUCH: f64 = 0.25;
    /// In lettering the same, as a part of the letters' size where
    /// that's more.
    pub const LETTERS_TOUCH: f64 = 0.03;
    /// The stitch length of lettering sewn along its lines, as a part
    /// of the letters' size: no longer than the cloth's running stitch,
    /// and no shorter than `LETTERS_SHORTEST`, mm.
    pub const LETTERS_LENGTH: f64 = 0.1;
    pub const LETTERS_SHORTEST: f64 = 1.0;
    /// A shape whose strokes get wider than this, mm, isn't sewn as
    /// satin columns found for it: it's a fill.
    pub const AUTO_SATIN_WIDEST: f64 = 12.0;
    pub const CONTOUR_SPACING: f64 = 0.45;
    pub const MEANDER_SPACING: f64 = 3.0;
    pub const RIPPLE_SPACING: f64 = 2.0;
    pub const MOTIF_SIZE: f64 = 5.0;
    /// A border's stitches on the straight.
    pub const BORDER_LENGTH: f64 = 2.4;
    pub const SASHIKO_SIZE: f64 = 8.0;
    pub const BLANKET_SPACING: f64 = 2.5;
    pub const BLANKET_WIDTH: f64 = 2.5;
    /// From one of a couching's triangles to the next, and how wide
    /// they are.
    pub const COUCHING_SPACING: f64 = 3.0;
    pub const COUCHING_WIDTH: f64 = 1.8;
    pub const CROSS_CELL: f64 = 2.5;
    pub const APPLIQUE_WIDTH: f64 = 3.0;
    /// How far inside an edge its underlay runs.
    pub const UNDERLAY_INSET: f64 = 0.4;
    /// The furthest it may be asked to.
    pub const UNDERLAY_INSET_MOST: f64 = 3.0;
    /// The stitch length of underlay and of thread carried out of sight.
    pub const UNDERLAY_LENGTH: f64 = 2.5;
    /// Between the needle points of a satin's zigzag underlay, along
    /// the column.
    pub const UNDERLAY_SPACING: f64 = 1.5;
    /// The closest and the furthest apart an underlay's rows, or its
    /// zigzag's points, may be asked to be.
    pub const UNDERLAY_SPACING_LEAST: f64 = 0.5;
    pub const UNDERLAY_SPACING_MOST: f64 = 6.0;
    /// The furthest toward the inside of a bend a satin's spacing may
    /// be asked to be measured, as a share of the way across the column
    /// from the outside (see `SatinStitch::spacing_at`): further in,
    /// the outside of a tight bend is left too open to cover the cloth.
    pub const SPACING_AT_MOST: f64 = 0.75;
    /// The closest two rows or stitches may be asked to be.
    pub const MIN_SPACING: f64 = 0.1;
    /// The shortest stitch length that may be asked for.
    pub const MIN_LENGTH: f64 = 0.4;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_satins_figure_is_as_long_as_suits_its_width_unless_its_asked() {
        let plain = SatinStitch::of_width(4.0);
        assert_eq!(plain.figure_length(4.0), 0.0);
        let figured = |pattern, length| SatinStitch {
            pattern: Some(pattern),
            pattern_length: length,
            ..SatinStitch::of_width(4.0)
        };
        assert_eq!(figured(SatinPattern::Wave, None).figure_length(4.0), 10.0);
        assert_eq!(figured(SatinPattern::Chevron, None).figure_length(6.0), 6.0);
        assert_eq!(figured(SatinPattern::Hearts, Some(7.5)).figure_length(4.0), 7.5);
        assert_eq!(figured(SatinPattern::Leaves, None).figure_length(5.0), 8.0);
        assert_eq!(figured(SatinPattern::Diamonds, None).figure_length(5.0), 5.0);
        assert_eq!(figured(SatinPattern::Stars, None).figure_length(5.0), 4.5);
        assert_eq!(figured(SatinPattern::DoubleWave, None).figure_length(4.0), 5.0);
        assert_eq!(
            figured(SatinPattern::Hearts, Some(0.1)).figure_length(4.0),
            defaults::PATTERN_SHORTEST
        );
        assert_eq!(plain.figure_margin(4.0), defaults::PATTERN_MARGIN);
        let tight = SatinStitch {
            pattern_margin: Some(0.0),
            ..plain.clone()
        };
        assert_eq!(tight.figure_margin(4.0), defaults::PATTERN_MARGIN_LEAST);
        // Not said, it's less on a column too narrow for a figure inside
        // the usual one: a share of its width, and never under the least.
        assert_eq!(plain.figure_margin(2.7), defaults::PATTERN_MARGIN);
        assert!((plain.figure_margin(1.8) - 0.54).abs() < 1e-9);
        assert_eq!(plain.figure_margin(0.5), defaults::PATTERN_MARGIN_LEAST);
        // Said, it's as it's said, however narrow the column.
        let said = SatinStitch {
            pattern_margin: Some(0.8),
            ..plain
        };
        assert_eq!(said.figure_margin(1.8), 0.8);
    }

    #[test]
    fn a_fills_rows_are_laid_turned_and_bent() {
        let bounds = Rect::new(pt(0.0, 0.0), pt(40.0, 30.0));
        let ring = [pt(0.0, 0.0), pt(40.0, 0.0), pt(40.0, 30.0), pt(0.0, 30.0)];
        let mut fill = FillStitch::default();
        assert_eq!(fill.rows(&ring), None);
        // Each from side to side of the fill, through its middle: an
        // arc's ends and a peak's lower than their top, a wave's level
        // with its middle.
        for (shape, points, fall) in [
            (
                RowShape::Arc,
                3,
                20.0 * (1.0 - 59.5f64.to_radians().cos()) / 59.5f64.to_radians().sin(),
            ),
            (RowShape::Peak, 3, 10.0),
            (RowShape::Wave, 5, 0.0),
        ] {
            let line = shape.over(&ring, 0.0, false).subpaths[0].clone();
            let anchors = line.anchors();
            assert_eq!(anchors.len(), points, "{shape:?}");
            assert!(
                line.start.distance(pt(0.0, 15.0 + fall)) < 1e-9,
                "{shape:?}: {:?}",
                line.start
            );
            assert!(line.end().distance(pt(40.0, 15.0 + fall)) < 1e-9, "{shape:?}");
            assert!(anchors[points / 2].at.distance(bounds.center()) < 1e-9, "{shape:?}");
            // The other way up, its ends are as far over the middle.
            let over = shape.over(&ring, 0.0, true).subpaths[0].clone();
            assert!(
                over.end().distance(pt(40.0, 15.0 - fall)) < 1e-9,
                "{shape:?}: {:?}",
                over.end()
            );
            // (And across a box, it's across its corners.)
            assert_eq!(shape.across(bounds, 0.0).subpaths[0], line);
        }
        // An arc is 119° of a circle: as far from its centre at its
        // quarters as at its ends and its top.
        let arc = RowShape::Arc.over(&ring, 0.0, false).subpaths[0].clone();
        let radius = 20.0 / 59.5f64.to_radians().sin();
        let centre = pt(20.0, 15.0 + radius);
        for at in arc.flatten(0.01) {
            assert!((at.distance(centre) - radius).abs() < 0.02, "{at:?}");
        }
        // A wave's crests are an eighth of its length up and down, and a
        // peak's point is a corner.
        let wave = RowShape::Wave.over(&ring, 0.0, false).subpaths[0].anchors();
        assert!(wave[1].at.distance(pt(10.0, 10.0)) < 1e-9 && wave[3].at.distance(pt(30.0, 20.0)) < 1e-9);
        assert!(RowShape::Peak.over(&ring, 0.0, false).subpaths[0].anchors()[1].corner);
        // Across nothing, there's no line.
        assert!(RowShape::Arc.over(&[], 0.0, false).is_empty());
        assert!(RowShape::Arc.over(&[pt(1.0, 1.0), pt(1.0, 9.0)], 0.0, false).is_empty());

        fill.angle = 20.0;
        for shape in RowShape::ALL {
            fill.lay(shape, &ring);
            assert_eq!(fill.rows(&ring), Some((shape, false)));
            // Laid again it's the other way up, and once more as it was.
            fill.lay(shape, &ring);
            assert_eq!(fill.rows(&ring), Some((shape, true)));
            fill.lay(shape, &ring);
            assert_eq!(fill.rows(&ring), Some((shape, false)));
        }
        // It's still that line as a file keeps it.
        let kept = FillStitch {
            guide: Some(Path::from_svg(&fill.guide.as_ref().unwrap().to_svg(4)).unwrap()),
            ..fill.clone()
        };
        assert_eq!(kept.rows(&ring), Some((RowShape::Wave, false)));

        // Turned with the rows, it's laid again across the fill at the
        // new angle: from side to side of it that way.
        fill.lay(RowShape::Arc, &ring);
        fill.turn_over(&ring, 65.0);
        assert_eq!((fill.angle, fill.rows(&ring)), (65.0, Some((RowShape::Arc, false))));
        let line = fill.guide.as_ref().unwrap().subpaths[0].clone();
        let along = (line.end() - line.start).angle().to_degrees();
        assert!((along - 65.0).abs() < 1e-9, "{along}");
        let way = Point::from_angle(65f64.to_radians());
        let reach = ring.iter().map(|at| at.dot(way)).fold(f64::MIN, f64::max);
        assert!((line.end().dot(way) - reach).abs() < 1e-9);
        // Past upright the rows are 35° on, not 145° back: it's the arc
        // the other way up, which bulges the way it did.
        let bulge = line.anchors()[1].at - line.start.midpoint(line.end());
        fill.turn_over(&ring, -80.0);
        assert_eq!((fill.angle, fill.rows(&ring)), (-80.0, Some((RowShape::Arc, true))));
        let turned = fill.guide.as_ref().unwrap().subpaths[0].clone();
        let now = turned.anchors()[1].at - turned.start.midpoint(turned.end());
        let by = (now.angle() - bulge.angle()).to_degrees();
        assert!((by - 35.0).abs() < 1e-6, "{by}");
        // A line of straight rows has nothing to turn.
        let mut straight = FillStitch::default();
        straight.turn_over(&ring, 30.0);
        assert_eq!((straight.angle, &straight.guide), (30.0, &None));

        // Its middle dragged, the line bends through where it's put, its
        // ends where they were: no longer an arc as it's laid, and
        // turned about the middle of its ends from then on.
        fill.turn_over(&ring, 65.0);
        let line = fill.guide.as_ref().unwrap().subpaths[0].clone();
        let ends = (line.start, line.end());
        let to = pt(25.0, 2.0);
        assert!(fill.drag_guide(1, to));
        assert_eq!(fill.rows(&ring), None);
        let bent = fill.guide.as_ref().unwrap().subpaths[0].clone();
        assert_eq!(bent.anchors()[1].at, to);
        assert!(bent.start.distance(ends.0) < 1e-9 && bent.end().distance(ends.1) < 1e-9);
        assert!(!fill.drag_guide(3, to) && !straight.drag_guide(0, to));
        fill.turn_over(&ring, 75.0);
        let turned = fill.guide.as_ref().unwrap().subpaths[0].clone();
        assert!(turned.start.midpoint(turned.end()).distance(ends.0.midpoint(ends.1)) < 1e-9);
        let along = (turned.end() - turned.start).angle().to_degrees();
        assert!((along - 75.0).abs() < 1e-6, "{along}");
        // A peak's point is a corner still, wherever it's put.
        fill.lay(RowShape::Peak, &ring);
        assert!(fill.drag_guide(1, pt(10.0, 5.0)));
        let peak = &fill.guide.as_ref().unwrap().subpaths[0];
        assert!(peak.anchors()[1].corner && peak.anchors()[1].at == pt(10.0, 5.0));
        assert!(peak.segments.iter().all(|s| matches!(s, crate::geom::Segment::Line(_))));
    }

    #[test]
    fn unset_settings_stay_out_of_the_file() {
        let s = Stitch::Run(RunStitch::default());
        assert_eq!(serde_json::to_string(&s).unwrap(), r#"{"kind":"run"}"#);
        let s = Stitch::Satin(SatinStitch::of_width(3.0));
        assert_eq!(
            serde_json::to_string(&s).unwrap(),
            r#"{"kind":"satin","column":"centerline","width":3.0,"style":"satin"}"#
        );
        let s = Stitch::Satin(SatinStitch::auto());
        assert_eq!(
            serde_json::to_string(&s).unwrap(),
            r#"{"kind":"satin","column":"auto","width":0.0,"style":"satin"}"#
        );
        assert!(s.covers_area());
        assert_eq!(serde_json::to_string(&Stitch::Manual).unwrap(), r#"{"kind":"manual"}"#);
        let leaning = Stitch::Satin(SatinStitch {
            style: SatinStyle::SStitch,
            lean: 20.0,
            even: true,
            ..SatinStitch::of_width(3.0)
        });
        assert_eq!(
            serde_json::to_string(&leaning).unwrap(),
            r#"{"kind":"satin","column":"centerline","width":3.0,"style":"s_stitch","lean":20.0,"even":true}"#
        );
        // Where its spacing is measured is kept only where it's set;
        // a satin saved before there was such a setting reads as it
        // was, `even` the middle.
        let plain = SatinStitch::of_width(3.0);
        assert_eq!((plain.spacing_at, plain.measured_at()), (None, 0.0));
        let third = SatinStitch {
            spacing_at: Some(0.33),
            ..plain.clone()
        };
        let kept = serde_json::to_string(&Stitch::Satin(third.clone())).unwrap();
        assert_eq!(
            kept,
            r#"{"kind":"satin","column":"centerline","width":3.0,"style":"satin","spacing_at":0.33}"#
        );
        assert_eq!(serde_json::from_str::<Stitch>(&kept).unwrap(), Stitch::Satin(third));
        let Stitch::Satin(old) = &leaning else { unreachable!() };
        assert_eq!((old.spacing_at, old.measured_at()), (None, 0.5));
        let beyond = SatinStitch {
            spacing_at: Some(2.0),
            even: true,
            ..plain.clone()
        };
        assert_eq!(beyond.measured_at(), defaults::SPACING_AT_MOST);
        let outside = SatinStitch {
            spacing_at: Some(0.0),
            even: true,
            ..plain
        };
        assert_eq!(outside.measured_at(), 0.0);
        let hearts = Stitch::Satin(SatinStitch {
            pattern: Some(SatinPattern::Hearts),
            pattern_length: Some(5.0),
            pattern_margin: Some(0.6),
            ..SatinStitch::of_width(4.0)
        });
        let said = r#"{"kind":"satin","column":"centerline","width":4.0,"style":"satin","pattern":"hearts","pattern_length":5.0,"pattern_margin":0.6}"#;
        assert_eq!(serde_json::to_string(&hearts).unwrap(), said);
        assert_eq!(serde_json::from_str::<Stitch>(said).unwrap(), hearts);
        for (pattern, named) in [
            (SatinPattern::Leaves, "leaves"),
            (SatinPattern::Diamonds, "diamonds"),
            (SatinPattern::Stars, "stars"),
            (SatinPattern::DoubleWave, "double_wave"),
        ] {
            let flipped = Stitch::Satin(SatinStitch {
                pattern: Some(pattern),
                pattern_flip: true,
                ..SatinStitch::of_width(4.0)
            });
            let said = format!(
                r#"{{"kind":"satin","column":"centerline","width":4.0,"style":"satin","pattern":"{named}","pattern_flip":true}}"#
            );
            assert_eq!(serde_json::to_string(&flipped).unwrap(), said);
            assert_eq!(serde_json::from_str::<Stitch>(&said).unwrap(), flipped);
        }
        let border = Stitch::Border(BorderStitch::default());
        assert_eq!(serde_json::to_string(&border).unwrap(), r#"{"kind":"border"}"#);
        assert_eq!(serde_json::from_str::<Stitch>(r#"{"kind":"border"}"#).unwrap(), border);
        assert!(!border.covers_area());
        let once = Stitch::Border(BorderStitch {
            length: Some(1.5),
            passes: 1,
        });
        assert_eq!(
            serde_json::to_string(&once).unwrap(),
            r#"{"kind":"border","length":1.5,"passes":1}"#
        );
        let sashiko = Stitch::Sashiko(SashikoStitch::default());
        assert_eq!(
            serde_json::to_string(&sashiko).unwrap(),
            r#"{"kind":"sashiko","pattern":"asanoha"}"#
        );
        assert_eq!(
            serde_json::from_str::<Stitch>(r#"{"kind":"sashiko"}"#).unwrap(),
            sashiko
        );
        assert!(sashiko.covers_area());
        let waves = Stitch::Sashiko(SashikoStitch {
            pattern: SashikoPattern::Seigaiha,
            size: Some(12.0),
            angle: 45.0,
            bean: 3,
            ..SashikoStitch::default()
        });
        let json = serde_json::to_string(&waves).unwrap();
        assert_eq!(
            json,
            r#"{"kind":"sashiko","pattern":"seigaiha","size":12.0,"angle":45.0,"bean":3}"#
        );
        assert_eq!(serde_json::from_str::<Stitch>(&json).unwrap(), waves);
        assert_eq!(
            serde_json::to_string(&Stitch::Meander(MeanderStitch::default())).unwrap(),
            r#"{"kind":"meander"}"#
        );
        assert_eq!(
            serde_json::to_string(&Stitch::Ripple(RippleStitch::default())).unwrap(),
            r#"{"kind":"ripple"}"#
        );
        assert_eq!(
            serde_json::to_string(&Stitch::Motif(MotifStitch::default())).unwrap(),
            r#"{"kind":"motif","motif":"wave"}"#
        );
        let tartan = Stitch::Tartan(TartanStitch {
            sett: vec![
                Stripe {
                    color: Color::rgb(0, 80, 40),
                    width: 6.0,
                },
                Stripe {
                    color: Color::rgb(20, 20, 90),
                    width: 4.0,
                },
                Stripe {
                    color: Color::rgb(0, 80, 40),
                    width: 1.0,
                },
            ],
            ..TartanStitch::default()
        });
        let json = serde_json::to_string(&tartan).unwrap();
        assert_eq!(
            json,
            r##"{"kind":"tartan","sett":[{"color":"#005028","width":6.0},{"color":"#14145a","width":4.0},{"color":"#005028","width":1.0}]}"##
        );
        assert_eq!(serde_json::from_str::<Stitch>(&json).unwrap(), tartan);
        let Stitch::Tartan(t) = &tartan else { panic!() };
        assert_eq!(t.threads(), vec![Color::rgb(0, 80, 40), Color::rgb(20, 20, 90)]);
        assert!(tartan.covers_area());
        // Its stripes one way only are said; both ways, as a tartan
        // always was, isn't: one kept before is read as both ways.
        assert!(!t.one_way);
        let one_way = Stitch::Tartan(TartanStitch {
            one_way: true,
            ..t.clone()
        });
        let json = serde_json::to_string(&one_way).unwrap();
        assert!(json.ends_with(r#""width":1.0}],"one_way":true}"#), "{json}");
        assert_eq!(serde_json::from_str::<Stitch>(&json).unwrap(), one_way);
        let before = r##"{"kind":"tartan","sett":[{"color":"#c8102e","width":4.0}],"angle":45.0}"##;
        let Ok(Stitch::Tartan(before)) = serde_json::from_str::<Stitch>(before) else {
            panic!("a tartan")
        };
        assert!(!before.one_way && before.angle == 45.0);
    }

    #[test]
    fn reads_back_what_it_wrote() {
        let fill = Stitch::Fill(FillStitch {
            angle: 45.0,
            spacing: Some(0.3),
            underlay: Some(FillUnderlay {
                edge: true,
                rows: false,
            }),
            ..FillStitch::default()
        });
        let json = serde_json::to_string(&fill).unwrap();
        assert_eq!(serde_json::from_str::<Stitch>(&json).unwrap(), fill);
        // A file may leave out everything but the kind.
        assert_eq!(
            serde_json::from_str::<Stitch>(r#"{"kind":"fill"}"#).unwrap(),
            Stitch::Fill(FillStitch::default())
        );
    }
}
