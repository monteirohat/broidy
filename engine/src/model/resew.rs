//! Sewn another way: what's drawn given another kind of stitch, set as
//! that kind usually is, or set as usual again; a small drawing used as
//! the motif of the shapes picked with it; fills sewn as a sashiko; a
//! photo told which cloth it's for; and the line a fill's rows follow,
//! as it's shown across the fill to be turned and bent by hand.

use super::{
    AppliqueStitch, BlanketStitch, BorderStitch, Color, ContourStitch, CouchingStitch, CrossStitch, Design, FillStitch,
    FillTexture, FlashRows, FlowDirection, FlowPattern, FlowStitch, MeanderPattern, MeanderStitch, MotifLayout,
    MotifStitch, Object, ObjectId, PhotoStitch, PhotoStyle, ReefLine, RippleStitch, RowShape, RunStitch, SashikoStitch,
    SatinColumn, SatinCorners, SatinStitch, Stitch, Stripe, TartanStitch, defaults,
};
use crate::geom::{Anchor, FLATTEN_TOLERANCE, Path, Point, Rect, Segment, Subpath, Transform, polyline, pt};
use crate::stitch::motif;

/// How near a drawing's line a motif made of it keeps, mm: it has no
/// more points than say where it goes.
const MOTIF_TOLERANCE: f64 = 0.1;
/// How far a line sewn by hand may stray from a curve it's made of, mm:
/// it has a stitch at each corner that leaves it.
const MANUAL_TOLERANCE: f64 = 0.15;
/// How wide the stripes of a tartan are as it first comes, mm: its own
/// thread's, and the lighter one's.
const TARTAN_STRIPES: (f64, f64) = (4.0, 2.0);
/// How short a fine run's stitches are, mm, and how long a basting's;
/// and the length each is set to as it's chosen.
const FINE_UNDER: f64 = 1.75;
const BASTING_OVER: f64 = 4.0;
const FINE_LENGTH: f64 = 1.5;
const BASTING_LENGTH: f64 = 4.5;

/// The other thread of a tartan sewn in `thread`: a lighter one of the
/// same color.
fn lighter(thread: Color) -> Color {
    Color::rgb(thread.r / 2 + 128, thread.g / 2 + 128, thread.b / 2 + 128)
}

/// The angle of rows that run the way `way` goes, degrees, to the
/// nearest `step`: from -90 to 90 (a row runs both ways).
pub fn row_angle(way: Point, step: f64) -> f64 {
    let mut angle = way.y.atan2(way.x).to_degrees();
    if angle > 90.0 {
        angle -= 180.0;
    }
    if angle <= -90.0 {
        angle += 180.0;
    }
    (angle / step).round() * step
}

impl SatinStitch {
    /// How wide a satin is as it first comes, mm.
    pub const USUAL_WIDTH: f64 = 4.0;
}

impl RippleStitch {
    /// How far apart a ripple's lines are as it first comes, mm.
    pub const USUAL_SPACING: f64 = 2.5;

    /// A ripple as it first comes.
    pub fn usual() -> RippleStitch {
        RippleStitch {
            spacing: Some(RippleStitch::USUAL_SPACING),
            ..RippleStitch::default()
        }
    }
}

/// What a meander's pattern comes with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeanderUsual {
    /// How large its forms are, mm. None: as large as the line keeps
    /// from itself, whatever that's set to.
    pub scale: Option<f64>,
    /// How far the line keeps from itself, mm.
    pub spacing: f64,
    /// Percent.
    pub smoothness: f64,
    pub randomness: f64,
}

impl MeanderPattern {
    /// In the order they're offered.
    pub const ALL: [MeanderPattern; 12] = [
        MeanderPattern::Classic,
        MeanderPattern::Loopy,
        MeanderPattern::Geometric,
        MeanderPattern::Spiral,
        MeanderPattern::Heart,
        MeanderPattern::Leaf,
        MeanderPattern::Floral,
        MeanderPattern::Pebble,
        MeanderPattern::Star,
        MeanderPattern::Wave,
        MeanderPattern::Paisley,
        MeanderPattern::Micro,
    ];

    /// What it's called in a design's file and by agents.
    pub fn name(self) -> &'static str {
        match self {
            MeanderPattern::Classic => "classic",
            MeanderPattern::Loopy => "loopy",
            MeanderPattern::Geometric => "geometric",
            MeanderPattern::Spiral => "spiral",
            MeanderPattern::Heart => "heart",
            MeanderPattern::Leaf => "leaf",
            MeanderPattern::Floral => "floral",
            MeanderPattern::Pebble => "pebble",
            MeanderPattern::Star => "star",
            MeanderPattern::Wave => "wave",
            MeanderPattern::Paisley => "paisley",
            MeanderPattern::Micro => "micro",
        }
    }

    /// The scale, spacing, smoothness and randomness it's sewn with
    /// where they aren't said.
    pub fn usual(self) -> MeanderUsual {
        let usual = |scale: Option<f64>, spacing: f64, smoothness: f64, randomness: f64| MeanderUsual {
            scale,
            spacing,
            smoothness,
            randomness,
        };
        match self {
            MeanderPattern::Classic => usual(None, defaults::MEANDER_SPACING, 70.0, 50.0),
            MeanderPattern::Micro => usual(None, 1.5, 70.0, 50.0),
            MeanderPattern::Geometric => usual(None, defaults::MEANDER_SPACING, 0.0, 0.0),
            MeanderPattern::Wave => usual(Some(6.0), 2.5, 100.0, 30.0),
            MeanderPattern::Loopy => usual(Some(4.0), 2.0, 70.0, 50.0),
            MeanderPattern::Spiral => usual(Some(7.0), 1.5, 70.0, 40.0),
            MeanderPattern::Heart => usual(Some(6.0), 2.0, 70.0, 50.0),
            MeanderPattern::Leaf => usual(Some(7.0), 2.0, 70.0, 50.0),
            MeanderPattern::Floral => usual(Some(7.0), 2.0, 70.0, 50.0),
            MeanderPattern::Pebble => usual(Some(5.0), 1.0, 70.0, 60.0),
            MeanderPattern::Star => usual(Some(7.0), 2.0, 70.0, 50.0),
            MeanderPattern::Paisley => usual(Some(7.0), 2.0, 70.0, 50.0),
        }
    }

    /// Whether the line comes to figures along it, which it may be let
    /// cross itself at, or is a line and no more.
    pub fn has_figures(self) -> bool {
        !matches!(
            self,
            MeanderPattern::Classic | MeanderPattern::Micro | MeanderPattern::Geometric | MeanderPattern::Wave
        )
    }
}

impl MeanderStitch {
    /// How far the line keeps from itself, mm.
    pub fn spacing_sewn(&self) -> f64 {
        self.spacing.unwrap_or(self.pattern.usual().spacing)
    }

    /// How large the pattern's forms are, mm.
    pub fn scale_sewn(&self) -> f64 {
        (self.scale.or(self.pattern.usual().scale)).unwrap_or_else(|| self.spacing_sewn())
    }

    /// Percent, each.
    pub fn smoothness_sewn(&self) -> f64 {
        (self.smoothness.unwrap_or(self.pattern.usual().smoothness)).clamp(0.0, 100.0)
    }

    pub fn randomness_sewn(&self) -> f64 {
        (self.randomness.unwrap_or(self.pattern.usual().randomness)).clamp(0.0, 100.0)
    }

    /// Whether the line may cross itself: as it's said, or as the
    /// pattern comes, which is the one with loops alone.
    pub fn crossings_sewn(&self) -> bool {
        self.crossings.unwrap_or(self.pattern == MeanderPattern::Loopy)
    }

    /// How far the line keeps from the shape's edge, mm, where it isn't
    /// said: a quarter of the least there is between the line's passes,
    /// of a line and no more; half the spacing, of one with figures.
    pub fn padding_sewn(&self) -> f64 {
        self.padding.unwrap_or_else(|| {
            if self.pattern.has_figures() {
                self.spacing_sewn() / 2.0
            } else if self.pattern == MeanderPattern::Wave {
                self.spacing_sewn() * 0.25
            } else {
                self.spacing_sewn().min(self.scale_sewn()) * 0.25
            }
        })
    }

    /// How it's made, in stitches `length` long where its own length
    /// isn't said.
    pub fn params(&self, length: f64) -> crate::stitch::meander::MeanderParams {
        crate::stitch::meander::MeanderParams {
            pattern: self.pattern,
            scale: self.scale_sewn(),
            spacing: self.spacing_sewn(),
            length: self.length.unwrap_or(length),
            smoothness: self.smoothness_sewn() / 100.0,
            randomness: self.randomness_sewn() / 100.0,
            rotation: self.rotation,
            seed: self.seed,
            crossings: self.crossings_sewn(),
            padding: self.padding,
        }
    }

    /// Another pattern: with the scale, the spacing, the smoothness and
    /// the randomness that one comes with (a small pattern is small by
    /// those), crossing itself or not as that one does, and the rest as
    /// it's set.
    pub fn with_pattern(&self, pattern: MeanderPattern) -> MeanderStitch {
        MeanderStitch {
            pattern,
            scale: None,
            spacing: None,
            smoothness: None,
            randomness: None,
            crossings: None,
            ..self.clone()
        }
    }
}

/// What a flow's pattern comes with, where it isn't said.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlowUsual {
    /// A stroke's length, mm.
    pub stroke: f64,
    pub stroke_variation: f64,
    /// Between strokes, mm.
    pub spacing: f64,
    pub spacing_variation: f64,
    /// Degrees to either side.
    pub angle_variation: f64,
    pub curvature: f64,
    pub curvature_variation: f64,
    pub jitter: f64,
}

impl FlowPattern {
    /// The patterns, in the order they're offered.
    pub const ALL: [FlowPattern; 6] = [
        FlowPattern::Fur,
        FlowPattern::Hair,
        FlowPattern::Feather,
        FlowPattern::Radial,
        FlowPattern::Curly,
        FlowPattern::Scatter,
    ];

    /// The pattern's name, as a file keeps it.
    pub fn name(self) -> &'static str {
        match self {
            FlowPattern::Fur => "fur",
            FlowPattern::Hair => "hair",
            FlowPattern::Feather => "feather",
            FlowPattern::Radial => "radial",
            FlowPattern::Curly => "curly",
            FlowPattern::Scatter => "scatter",
        }
    }

    /// Whether the pattern's strokes go the way the flow's direction
    /// says ([`FlowDirection`]). The others have their own: a
    /// feather's barbs leave its stem, a radial flow goes from its
    /// point, and curls turn every way.
    pub fn directed(self) -> bool {
        matches!(self, FlowPattern::Fur | FlowPattern::Hair | FlowPattern::Scatter)
    }

    /// What the pattern comes with: a coat's short strokes, a little
    /// bent; long strands that keep side by side; a feather's long
    /// barbs, close together; straight rays; curls as wide as its
    /// stroke is long; short strokes every way, moved well off their
    /// even places.
    pub fn usual(self) -> FlowUsual {
        match self {
            FlowPattern::Fur => FlowUsual {
                stroke: 5.0,
                stroke_variation: 30.0,
                spacing: 1.5,
                spacing_variation: 20.0,
                angle_variation: 15.0,
                curvature: 30.0,
                curvature_variation: 20.0,
                jitter: 20.0,
            },
            FlowPattern::Hair => FlowUsual {
                stroke: 15.0,
                stroke_variation: 20.0,
                spacing: 1.2,
                spacing_variation: 15.0,
                angle_variation: 4.0,
                curvature: 30.0,
                curvature_variation: 20.0,
                jitter: 20.0,
            },
            FlowPattern::Feather => FlowUsual {
                stroke: 12.0,
                stroke_variation: 15.0,
                spacing: 1.2,
                spacing_variation: 10.0,
                angle_variation: 4.0,
                curvature: 35.0,
                curvature_variation: 15.0,
                jitter: 0.0,
            },
            FlowPattern::Radial => FlowUsual {
                stroke: 6.0,
                stroke_variation: 30.0,
                spacing: 1.5,
                spacing_variation: 20.0,
                angle_variation: 6.0,
                curvature: 10.0,
                curvature_variation: 20.0,
                jitter: 20.0,
            },
            FlowPattern::Curly => FlowUsual {
                stroke: 5.0,
                stroke_variation: 25.0,
                spacing: 1.5,
                spacing_variation: 20.0,
                angle_variation: 180.0,
                curvature: 60.0,
                curvature_variation: 20.0,
                jitter: 40.0,
            },
            FlowPattern::Scatter => FlowUsual {
                stroke: 4.0,
                stroke_variation: 30.0,
                spacing: 1.5,
                spacing_variation: 20.0,
                angle_variation: 40.0,
                curvature: 10.0,
                curvature_variation: 20.0,
                jitter: 70.0,
            },
        }
    }
}

/// A flow set for something there's a name for: a pattern with its
/// stroke, its spacing and its bend.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FlowPreset {
    ShortFur,
    LongFur,
    TeddyBear,
    GoldenRetriever,
    StraightHair,
    WavyHair,
    CurlyWool,
    FineGrass,
    Sketch,
    Sunburst,
    BirdFeather,
}

impl FlowPreset {
    /// The presets, in the order they're offered.
    pub const ALL: [FlowPreset; 11] = [
        FlowPreset::ShortFur,
        FlowPreset::LongFur,
        FlowPreset::TeddyBear,
        FlowPreset::GoldenRetriever,
        FlowPreset::StraightHair,
        FlowPreset::WavyHair,
        FlowPreset::CurlyWool,
        FlowPreset::FineGrass,
        FlowPreset::Sketch,
        FlowPreset::Sunburst,
        FlowPreset::BirdFeather,
    ];

    /// Its pattern, and its stroke (mm), spacing (mm) and curvature
    /// (percent).
    pub fn set(self) -> (FlowPattern, f64, f64, f64) {
        match self {
            FlowPreset::ShortFur => (FlowPattern::Fur, 3.0, 1.0, 20.0),
            FlowPreset::LongFur => (FlowPattern::Fur, 8.0, 1.5, 45.0),
            FlowPreset::TeddyBear => (FlowPattern::Fur, 4.0, 1.2, 40.0),
            FlowPreset::GoldenRetriever => (FlowPattern::Fur, 10.5, 1.7, 79.0),
            FlowPreset::StraightHair => (FlowPattern::Hair, 15.0, 1.0, 10.0),
            FlowPreset::WavyHair => (FlowPattern::Hair, 20.0, 1.5, 70.0),
            FlowPreset::CurlyWool => (FlowPattern::Curly, 5.0, 1.5, 85.0),
            FlowPreset::Sunburst => (FlowPattern::Radial, 8.0, 1.5, 0.0),
            FlowPreset::BirdFeather => (FlowPattern::Feather, 14.0, 1.0, 45.0),
            FlowPreset::FineGrass => (FlowPattern::Scatter, 5.0, 1.0, 15.0),
            FlowPreset::Sketch => (FlowPattern::Scatter, 4.0, 2.0, 10.0),
        }
    }

    /// `flow` set so: the preset's pattern with what that one comes
    /// with, then the preset's own stroke, spacing and curvature. The
    /// stitches, the connections, the padding, the angle and the seed
    /// stay as they're set (but of the one preset that says an angle
    /// and a seed, and how unlike its strokes are).
    pub fn applied(self, flow: &FlowStitch) -> FlowStitch {
        let (pattern, stroke, spacing, curvature) = self.set();
        let set = FlowStitch {
            stroke: Some(stroke),
            spacing: Some(spacing),
            curvature: Some(curvature),
            ..flow.with_pattern(pattern)
        };
        match self {
            // (Its strokes about half unlike one another: in length,
            // in place, and in the way they go by half a quarter turn.)
            FlowPreset::GoldenRetriever => FlowStitch {
                angle: 70.0,
                seed: 1,
                stroke_variation: Some(48.0),
                angle_variation: Some(22.0),
                jitter: Some(48.0),
                ..set
            },
            _ => set,
        }
    }
}

impl FlowStitch {
    /// The stitch length where none is said, mm.
    pub const USUAL_LENGTH: f64 = 2.0;
    /// The shortest stitch where none is said, mm.
    pub const USUAL_SHORTEST: f64 = 0.5;
    /// How far the strokes keep from the edge where it isn't said, mm.
    pub const USUAL_PADDING: f64 = 0.3;
    /// The longest way sewn across or carried where it isn't said, mm.
    pub const USUAL_JUMP: f64 = 3.0;
    /// The angle a feather's barbs leave its stem at where it isn't
    /// said, degrees.
    pub const USUAL_BRANCH: f64 = 45.0;
    /// How many times round a curl goes where it isn't said.
    pub const USUAL_TURNS: f64 = 1.25;
    /// The most guide lines a flow keeps.
    pub const MOST_GUIDES: usize = 12;

    pub fn branch_sewn(&self) -> f64 {
        self.branch.unwrap_or(FlowStitch::USUAL_BRANCH)
    }

    pub fn turns_sewn(&self) -> f64 {
        self.turns.unwrap_or(FlowStitch::USUAL_TURNS)
    }

    /// What says the way its strokes go: its direction, or the angle
    /// where its pattern has a way of its own.
    pub fn direction_sewn(&self) -> FlowDirection {
        if self.pattern.directed() {
            self.direction
        } else {
            FlowDirection::Angle
        }
    }

    /// Whether a point is what its strokes go from, or to: a radial
    /// flow's, or a flow's whose direction is one.
    pub fn has_centre(&self) -> bool {
        self.pattern == FlowPattern::Radial || self.direction_sewn() == FlowDirection::Radial
    }

    /// Whether guide lines say anything of it: the way its strokes go,
    /// or where a feather's stem is.
    pub fn takes_guides(&self) -> bool {
        self.pattern == FlowPattern::Feather || self.direction_sewn() == FlowDirection::Guides
    }

    /// The guide lines turned round, each to go from its last point to
    /// its first: `which` alone, or all of them. False, where there's
    /// none to turn.
    pub fn reverse_guides(&mut self, which: Option<usize>) -> bool {
        let mut turned = false;
        for (index, guide) in self.guides.iter_mut().enumerate() {
            if which.is_none_or(|which| which == index) {
                guide.subpaths = guide.subpaths.iter().map(Subpath::reversed).collect();
                turned = true;
            }
        }
        turned
    }

    /// One more guide line, through `points` in the order they were
    /// drawn, smooth: no more of them than keep it within `tolerance`
    /// mm of what was drawn. Gives which it is; None, of a line that's
    /// no line, or with as many as a flow keeps already.
    pub fn add_guide(&mut self, points: &[Point], tolerance: f64) -> Option<usize> {
        if self.guides.len() >= FlowStitch::MOST_GUIDES {
            return None;
        }
        let mut kept = crate::geom::polyline::simplify(points, tolerance.max(1e-3));
        kept.dedup_by(|b, a| a.distance(*b) < 1e-6);
        if kept.len() < 2 || crate::geom::polyline::length(&kept) < 1.0 {
            return None;
        }
        let anchors: Vec<Anchor> = (kept.iter()).map(|at| Anchor { at: *at, corner: false }).collect();
        let line = Subpath::through(&anchors, false)?;
        self.guides.push(Path { subpaths: vec![line] });
        Some(self.guides.len() - 1)
    }

    /// Takes guide `which` away. False, where there's none such.
    pub fn remove_guide(&mut self, which: usize) -> bool {
        if which < self.guides.len() {
            self.guides.remove(which);
            true
        } else {
            false
        }
    }

    /// A guide's points, the ones it's dragged by.
    pub fn guide_points(&self, which: usize) -> Vec<Point> {
        (self.guides.get(which))
            .and_then(|guide| guide.subpaths.first())
            .map(|line| line.anchors().iter().map(|anchor| anchor.at).collect())
            .unwrap_or_default()
    }

    /// Moves point `index` of guide `which` to `to`, the line through
    /// its points smooth still. False, where there's no such point.
    pub fn drag_guide(&mut self, which: usize, index: usize, to: Point) -> bool {
        if !to.is_finite() {
            return false;
        }
        let moved = (self.guides.get(which))
            .and_then(|guide| guide.subpaths.first())
            .and_then(|line| line.dragged(index, to));
        match moved {
            Some(line) => {
                self.guides[which] = Path { subpaths: vec![line] };
                true
            }
            None => false,
        }
    }

    pub fn stroke_sewn(&self) -> f64 {
        self.stroke.unwrap_or(self.pattern.usual().stroke)
    }

    pub fn stroke_variation_sewn(&self) -> f64 {
        self.stroke_variation.unwrap_or(self.pattern.usual().stroke_variation)
    }

    pub fn spacing_sewn(&self) -> f64 {
        self.spacing.unwrap_or(self.pattern.usual().spacing)
    }

    pub fn spacing_variation_sewn(&self) -> f64 {
        self.spacing_variation.unwrap_or(self.pattern.usual().spacing_variation)
    }

    pub fn angle_variation_sewn(&self) -> f64 {
        self.angle_variation.unwrap_or(self.pattern.usual().angle_variation)
    }

    pub fn curvature_sewn(&self) -> f64 {
        self.curvature.unwrap_or(self.pattern.usual().curvature)
    }

    pub fn curvature_variation_sewn(&self) -> f64 {
        self.curvature_variation
            .unwrap_or(self.pattern.usual().curvature_variation)
    }

    pub fn jitter_sewn(&self) -> f64 {
        self.jitter.unwrap_or(self.pattern.usual().jitter)
    }

    pub fn padding_sewn(&self) -> f64 {
        self.padding.unwrap_or(FlowStitch::USUAL_PADDING)
    }

    pub fn length_sewn(&self) -> f64 {
        self.length.unwrap_or(FlowStitch::USUAL_LENGTH)
    }

    pub fn shortest_sewn(&self) -> f64 {
        self.shortest.unwrap_or(FlowStitch::USUAL_SHORTEST)
    }

    pub fn jump_sewn(&self) -> f64 {
        self.jump.unwrap_or(FlowStitch::USUAL_JUMP)
    }

    /// How it's made: everything said or the pattern's own, within what
    /// can be sewn.
    pub fn params(&self) -> crate::stitch::flow::FlowParams {
        let share = |percent: f64| (percent / 100.0).clamp(0.0, 1.0);
        let within = |value: f64, least: f64, most: f64| {
            if value.is_finite() {
                value.clamp(least, most)
            } else {
                least
            }
        };
        crate::stitch::flow::FlowParams {
            pattern: self.pattern,
            seed: self.seed,
            stroke: within(self.stroke_sewn(), 0.5, 50.0),
            stroke_variation: share(self.stroke_variation_sewn()),
            spacing: within(self.spacing_sewn(), 0.2, 10.0),
            spacing_variation: share(self.spacing_variation_sewn()),
            angle: if self.angle.is_finite() {
                self.angle.to_radians()
            } else {
                0.0
            },
            angle_variation: within(self.angle_variation_sewn(), 0.0, 180.0).to_radians(),
            curvature: share(self.curvature_sewn()),
            curvature_variation: share(self.curvature_variation_sewn()),
            jitter: share(self.jitter_sewn()),
            padding: within(self.padding_sewn(), 0.0, 50.0),
            overlap: self.overlap,
            length: within(self.length_sewn(), 0.5, 12.0),
            shortest: within(self.shortest_sewn(), 0.1, 5.0),
            passes: self.passes.clamp(1, 3),
            connection: self.connection,
            jump: within(self.jump_sewn(), 0.0, 50.0),
            direction: self.direction_sewn(),
            guides: (self.guides.iter())
                .flat_map(|guide| guide.flatten(FLATTEN_TOLERANCE))
                .map(|line| crate::geom::polyline::simplify(&line.points, 0.03))
                .filter(|line| line.len() >= 2 && line.iter().all(|at| at.is_finite()))
                .collect(),
            centre: self.centre.filter(|at| at.is_finite()),
            inward: self.inward,
            turn: if self.turn.is_finite() {
                self.turn.to_radians()
            } else {
                0.0
            },
            branch: within(self.branch_sewn(), 10.0, 90.0).to_radians(),
            staggered: self.staggered,
            turns: within(self.turns_sewn(), 0.25, 4.0),
        }
    }

    /// Another pattern: with the stroke, the spacing, the bend and the
    /// unlikeness that one comes with, and the rest as it's set (the
    /// angle, the seed, the padding, the stitches, the connections).
    pub fn with_pattern(&self, pattern: FlowPattern) -> FlowStitch {
        FlowStitch {
            pattern,
            stroke: None,
            stroke_variation: None,
            spacing: None,
            spacing_variation: None,
            angle_variation: None,
            curvature: None,
            curvature_variation: None,
            jitter: None,
            ..self.clone()
        }
    }

    /// The preset it's set as, if it's set as one still.
    pub fn preset(&self) -> Option<FlowPreset> {
        // (What's said that's the pattern's own anyway is the same.)
        let plain = |flow: &FlowStitch| FlowStitch {
            stroke: Some(flow.stroke_sewn()),
            stroke_variation: Some(flow.stroke_variation_sewn()),
            spacing: Some(flow.spacing_sewn()),
            spacing_variation: Some(flow.spacing_variation_sewn()),
            angle_variation: Some(flow.angle_variation_sewn()),
            curvature: Some(flow.curvature_sewn()),
            curvature_variation: Some(flow.curvature_variation_sewn()),
            jitter: Some(flow.jitter_sewn()),
            ..flow.clone()
        };
        let own = plain(self);
        FlowPreset::ALL
            .into_iter()
            .find(|preset| plain(&preset.applied(self)) == own)
    }
}

impl AppliqueStitch {
    /// How wide the satin that covers the piece's edge is sewn, mm.
    pub fn cover(&self) -> f64 {
        self.width.unwrap_or(crate::model::defaults::APPLIQUE_WIDTH).max(0.5)
    }

    /// The least and the most of a cover `width` wide that can be
    /// inside the piece's edge, %: a quarter of it stays on each side,
    /// and no less than the tack-down reaches from the edge, so the
    /// edge and the tack-down are always under it. A cover no wider
    /// than the tack-down stays where it is, half each side.
    pub fn position_range(width: f64) -> (f64, f64) {
        let kept = (crate::stitch::applique::TACK_WIDTH / 2.0).max(width / 4.0);
        let least = if width > 0.0 {
            (100.0 * kept / width).min(50.0)
        } else {
            50.0
        };
        (least, 100.0 - least)
    }

    /// How much of the cover is inside the piece's edge as it's sewn,
    /// %: what's said, no further than it can be.
    pub fn position_sewn(&self) -> f64 {
        let (least, most) = AppliqueStitch::position_range(self.cover());
        self.position.unwrap_or(50.0).clamp(least, most)
    }

    /// How far inside the piece's edge the middle of the cover is, mm
    /// (outside it, when less than none).
    pub fn shift(&self) -> f64 {
        (self.position_sewn() / 100.0 - 0.5) * self.cover()
    }
}

impl Stitch {
    /// The kinds something drawn can be given, as [`Stitch::kind`] names
    /// them. (A photo is sewn of its picture, not of something drawn.)
    pub const KINDS: [&'static str; 16] = [
        "fill", "satin", "run", "contour", "blanket", "applique", "meander", "ripple", "cross", "tartan", "motif",
        "manual", "border", "sashiko", "flow", "couching",
    ];

    /// A kind of stitch as it first comes, for something sewn in
    /// `thread`: everything left to the cloth and the engine. None, of
    /// a photo, or of no kind there is.
    pub fn usual(kind: &str, thread: Color) -> Option<Stitch> {
        Some(match kind {
            "run" => Stitch::Run(RunStitch::default()),
            "satin" => Stitch::Satin(SatinStitch::of_width(SatinStitch::USUAL_WIDTH)),
            "fill" => Stitch::Fill(FillStitch::default()),
            "contour" => Stitch::Contour(ContourStitch::default()),
            "blanket" => Stitch::Blanket(BlanketStitch::default()),
            "cross" => Stitch::Cross(CrossStitch::default()),
            "applique" => Stitch::Applique(AppliqueStitch::default()),
            "meander" => Stitch::Meander(MeanderStitch::default()),
            "flow" => Stitch::Flow(FlowStitch::default()),
            "ripple" => Stitch::Ripple(RippleStitch::usual()),
            // Two threads: its own, in stripes twice as wide as the
            // other's.
            "tartan" => Stitch::Tartan(TartanStitch {
                sett: vec![
                    Stripe {
                        color: thread,
                        width: TARTAN_STRIPES.0,
                    },
                    Stripe {
                        color: lighter(thread),
                        width: TARTAN_STRIPES.1,
                    },
                ],
                ..TartanStitch::default()
            }),
            "motif" => Stitch::Motif(MotifStitch::usual()),
            "border" => Stitch::Border(BorderStitch::default()),
            "sashiko" => Stitch::Sashiko(SashikoStitch::default()),
            "couching" => Stitch::Couching(CouchingStitch::default()),
            "manual" => Stitch::Manual,
            _ => return None,
        })
    }

    /// Whether rings following the outline inward stand open, the cloth
    /// showing between them (a ripple), or cover it (a contour): the
    /// one way of sewing, which is the two kinds. None, of any other
    /// stitch.
    pub fn open_rings(&self) -> Option<bool> {
        match self {
            Stitch::Contour(_) => Some(false),
            Stitch::Ripple(_) => Some(true),
            _ => None,
        }
    }

    /// Rings following the outline inward made open, or made to cover
    /// the cloth: the other kind of the two, with the same rings or
    /// spiral and the same stitch length, its lines as far apart as
    /// that kind's first are. None, of rings that are so already and
    /// of any other stitch.
    pub fn with_rings(&self, open: bool) -> Option<Stitch> {
        match (self, open) {
            (Stitch::Contour(contour), true) => Some(Stitch::Ripple(RippleStitch {
                length: contour.length,
                spiral: contour.spiral,
                ..RippleStitch::usual()
            })),
            (Stitch::Ripple(ripple), false) => Some(Stitch::Contour(ContourStitch {
                length: ripple.length,
                spiral: ripple.spiral,
                ..ContourStitch::default()
            })),
            _ => None,
        }
    }

    /// The stitch set as is usual for its kind again. What it is stays:
    /// a motif fill's motif, a sashiko's pattern, a tartan's stripes
    /// (and whether they're laid one way), a
    /// photo's picture, the way it's sewn and the cloth it's for, and
    /// what a satin's outline is of its column.
    pub fn reset(&self) -> Stitch {
        match self {
            Stitch::Run(run) => Stitch::Run(RunStitch {
                joined: run.joined,
                ..RunStitch::default()
            }),
            Stitch::Satin(satin) => Stitch::Satin(SatinStitch {
                column: satin.column,
                colors: satin.colors.clone(),
                ..SatinStitch::of_width(SatinStitch::USUAL_WIDTH)
            }),
            // (A pattern worked into it stays, set as it first comes.)
            Stitch::Fill(fill) => Stitch::Fill(FillStitch {
                texture: fill.texture.as_ref().map(|texture| match texture {
                    FillTexture::Motif(motif) => match Stitch::Motif(motif.clone()).reset() {
                        Stitch::Motif(motif) => FillTexture::Motif(motif),
                        _ => texture.clone(),
                    },
                    FillTexture::Sashiko(sashiko) => FillTexture::Sashiko(SashikoStitch {
                        pattern: sashiko.pattern,
                        ..SashikoStitch::default()
                    }),
                }),
                ..FillStitch::default()
            }),
            Stitch::Contour(_) => Stitch::Contour(ContourStitch::default()),
            Stitch::Blanket(_) => Stitch::Blanket(BlanketStitch::default()),
            Stitch::Cross(_) => Stitch::Cross(CrossStitch::default()),
            Stitch::Applique(_) => Stitch::Applique(AppliqueStitch::default()),
            Stitch::Meander(meander) => Stitch::Meander(MeanderStitch::default().with_pattern(meander.pattern)),
            // (Its pattern and the way its strokes go are what it is:
            // the angle, or what was drawn and set to say the way.)
            Stitch::Flow(flow) => Stitch::Flow(FlowStitch {
                pattern: flow.pattern,
                angle: flow.angle,
                direction: flow.direction,
                guides: flow.guides.clone(),
                centre: flow.centre,
                inward: flow.inward,
                turn: flow.turn,
                ..FlowStitch::default()
            }),
            Stitch::Ripple(_) => Stitch::Ripple(RippleStitch::usual()),
            Stitch::Tartan(tartan) => Stitch::Tartan(TartanStitch {
                sett: tartan.sett.clone(),
                one_way: tartan.one_way,
                ..TartanStitch::default()
            }),
            Stitch::Motif(motif) => Stitch::Motif(MotifStitch {
                motif: motif.motif,
                figure: motif.figure.clone(),
                named: motif.named.clone(),
                ..MotifStitch::default()
            }),
            Stitch::Border(_) => Stitch::Border(BorderStitch::default()),
            Stitch::Sashiko(sashiko) => Stitch::Sashiko(SashikoStitch {
                pattern: sashiko.pattern,
                ..SashikoStitch::default()
            }),
            Stitch::Photo(photo) => Stitch::Photo(PhotoStitch {
                style: match photo.style {
                    PhotoStyle::Flash(_) => PhotoStyle::Flash(FlashRows::default()),
                    PhotoStyle::Reef(_) => PhotoStyle::Reef(ReefLine::default()),
                },
                dark_cloth: photo.dark_cloth,
                ..PhotoStitch::of(photo.image)
            }),
            Stitch::Couching(_) => Stitch::Couching(CouchingStitch::default()),
            Stitch::Manual => Stitch::Manual,
        }
    }
}

impl Object {
    /// The object sewn as `stitch` instead, its outline what that kind
    /// sews: a line that's given a stitch that covers an area is closed,
    /// to go round one; a column drawn as its two sides is the shape
    /// between them. Lettering stays the letters it is, a satin of it
    /// one whose columns are found in them and divided at their
    /// corners. None, where that leaves nothing to sew: an area that
    /// goes round nothing.
    pub fn resewn(&self, stitch: Stitch) -> Option<Object> {
        let mut made = self.clone();
        if self.lettering.is_some() {
            made.stitch = match stitch {
                Stitch::Satin(satin) if self.path.is_closed() => Stitch::Satin(SatinStitch {
                    column: SatinColumn::Auto,
                    corners: SatinCorners::Divided,
                    ..satin
                }),
                stitch => stitch,
            };
            return Some(made);
        }
        let sides = matches!(&self.stitch, Stitch::Satin(satin) if satin.column == SatinColumn::Rails);
        if sides {
            // (Whatever it's sewn as now, it's the shape of its column.)
            made = self.reshaped(&self.covered()?)?;
        } else if stitch.covers_area() {
            for line in &mut made.path.subpaths {
                line.closed = true;
            }
        }
        // Sewn by hand, a stitch is at each point of the outline: one
        // with curves in it is the corners of the line it follows.
        if stitch == Stitch::Manual {
            for line in &mut made.path.subpaths {
                if line.segments.iter().all(|part| matches!(part, Segment::Line(_))) {
                    continue;
                }
                let along = line.flatten(FLATTEN_TOLERANCE);
                let whole = if line.closed { polyline::closed(&along) } else { along };
                let mut corners = polyline::simplify(&whole, MANUAL_TOLERANCE);
                if line.closed {
                    corners.pop();
                }
                if let Some(straight) = Subpath::polyline(&corners, line.closed) {
                    *line = straight;
                }
            }
        }
        made.stitch = stitch;
        if made.stitch.covers_area() && made.area().is_empty() {
            return None;
        }
        Some(made)
    }

    /// The object as a motif: its outline in straight pieces from the
    /// top left corner of them all, with no more points than say where
    /// it goes. A shape goes back to where it began. None, of nothing
    /// with any length.
    pub fn as_motif(&self) -> Option<Path> {
        let lines: Vec<Vec<Point>> = (self.path.flatten(FLATTEN_TOLERANCE).into_iter())
            .map(|line| {
                let whole = if line.closed {
                    polyline::closed(&line.points)
                } else {
                    line.points
                };
                polyline::simplify(&whole, MOTIF_TOLERANCE)
            })
            .filter(|line| line.len() >= 2 && polyline::length(line) > 1e-6)
            .collect();
        if lines.is_empty() {
            return None;
        }
        let corner = Rect::of(&lines.concat()).min;
        let mut figure = Path::new();
        for line in &lines {
            let placed: Vec<Point> = line.iter().map(|&at| at - corner).collect();
            figure.subpaths.extend(Subpath::polyline(&placed, false));
        }
        Some(figure)
    }

    /// The points its outline goes through: what a fill's row line is
    /// laid across (see [`RowShape::over`]).
    pub fn ring(&self) -> Vec<Point> {
        (self.path.subpaths.iter())
            .flat_map(|outline| outline.flatten(FLATTEN_TOLERANCE))
            .collect()
    }

    /// Which line a fill's rows follow, if it's an arc, a peak or a
    /// wave as it's laid across the fill, and whether the other way up
    /// (see [`FillStitch::rows`]). A shape filled with yarn back and
    /// forth has rows as a fill has, here and in what follows.
    pub fn rows_laid(&self) -> Option<(RowShape, bool)> {
        match &self.stitch {
            Stitch::Fill(fill) => fill.rows(&self.ring()),
            Stitch::Couching(yarn) if yarn.zigzags(&self.path) => yarn.aimed().rows(&self.ring()),
            _ => None,
        }
    }

    /// Has a fill's rows follow an arc, a peak or a wave across it;
    /// and, where they do already, one the other way up. False, of what
    /// isn't a fill.
    pub fn lay_rows(&mut self, shape: RowShape) -> bool {
        let ring = self.ring();
        let path = &self.path;
        match &mut self.stitch {
            Stitch::Fill(fill) => {
                fill.lay(shape, &ring);
                true
            }
            Stitch::Couching(yarn) if yarn.zigzags(path) => {
                yarn.aim(|rows| rows.lay(shape, &ring));
                true
            }
            _ => false,
        }
    }

    /// Turns a fill's rows to run at `angle`, degrees: an arc, a peak
    /// or a wave they follow is laid again across the fill that way,
    /// and any other line turned with them (see
    /// [`FillStitch::turn_over`]). False, of what isn't a fill.
    pub fn turn_rows(&mut self, angle: f64) -> bool {
        let ring = self.ring();
        let path = &self.path;
        match &mut self.stitch {
            Stitch::Fill(fill) => {
                fill.turn_over(&ring, angle);
                true
            }
            Stitch::Couching(yarn) if yarn.zigzags(path) => {
                yarn.aim(|rows| rows.turn_over(&ring, angle));
                true
            }
            _ => false,
        }
    }

    /// Whether the object has rows whose direction is set on the cloth:
    /// a fill, and a shape filled with yarn back and forth.
    pub fn has_rows(&self) -> bool {
        match &self.stitch {
            Stitch::Fill(_) => true,
            Stitch::Couching(yarn) => yarn.zigzags(&self.path),
            _ => false,
        }
    }

    /// The line shown across the object to set which way its rows run,
    /// and whether it's one they follow (see [`FillStitch::aim_line`]).
    /// None, of what has no rows.
    pub fn aim_line(&self) -> Option<(Subpath, bool)> {
        let bounds = self.bounds();
        match &self.stitch {
            Stitch::Fill(fill) => Some(fill.aim_line(bounds)),
            Stitch::Couching(yarn) if yarn.zigzags(&self.path) => Some(yarn.aimed().aim_line(bounds)),
            _ => None,
        }
    }

    /// Point `index` of that line dragged to `to` (see
    /// [`FillStitch::drag_aim`]). False, of what has no rows too.
    pub fn drag_aim(&mut self, index: usize, to: Point) -> bool {
        let bounds = self.bounds();
        let path = &self.path;
        match &mut self.stitch {
            Stitch::Fill(fill) => fill.drag_aim(bounds, index, to),
            Stitch::Couching(yarn) if yarn.zigzags(path) => yarn.aim(|rows| rows.drag_aim(bounds, index, to)),
            _ => false,
        }
    }

    /// A point more on that line, where it's nearest `at`, within
    /// `reach` (see [`FillStitch::split_aim`]). False, of what has no
    /// rows too.
    pub fn split_aim(&mut self, at: Point, reach: f64) -> bool {
        let bounds = self.bounds();
        let path = &self.path;
        match &mut self.stitch {
            Stitch::Fill(fill) => fill.split_aim(bounds, at, reach),
            Stitch::Couching(yarn) if yarn.zigzags(path) => yarn.aim(|rows| rows.split_aim(bounds, at, reach)),
            _ => false,
        }
    }

    /// Says a photo is for dark cloth, or for light: the thread is then
    /// its picture's light, or its dark. One still in the thread photos
    /// start in goes into the other one, which shows on that cloth.
    /// False, of what isn't a photo, or is for that cloth already.
    pub fn set_photo_cloth(&mut self, dark: bool) -> bool {
        let Stitch::Photo(photo) = &mut self.stitch else {
            return false;
        };
        if photo.dark_cloth == dark {
            return false;
        }
        photo.dark_cloth = dark;
        let (was, now) = if dark {
            (PhotoStitch::DARK_THREAD, PhotoStitch::LIGHT_THREAD)
        } else {
            (PhotoStitch::LIGHT_THREAD, PhotoStitch::DARK_THREAD)
        };
        if self.thread == was {
            self.thread = now;
            self.spool = None;
        }
        true
    }

    /// Sews a photo the other way: as Reef's one wandering line, or as
    /// Flash's rows, set as that style first comes (rows 1.6 mm apart
    /// and loops 0.8 mm apart aren't the same thing). Its contrast, its
    /// cloth and its background are kept. False, of what isn't a photo,
    /// or is sewn that way already.
    pub fn set_photo_style(&mut self, reef: bool) -> bool {
        let Stitch::Photo(photo) = &mut self.stitch else {
            return false;
        };
        if matches!(photo.style, PhotoStyle::Reef(_)) == reef {
            return false;
        }
        photo.style = if reef {
            PhotoStyle::Reef(ReefLine::default())
        } else {
            PhotoStyle::Flash(FlashRows::default())
        };
        true
    }
}

impl Design {
    /// Sews each of `ids` as another kind of stitch, set as that kind
    /// usually is ([`Stitch::usual`]). Those that are locked stay as
    /// they are, and so do photos, those of that kind already, and
    /// those there'd be nothing to sew of that way. Gives the ones that
    /// were sewn again.
    pub fn resew(&mut self, ids: &[ObjectId], kind: &str) -> Vec<ObjectId> {
        let mut changed = Vec::new();
        for &id in ids {
            let Some(object) = self.object(id) else {
                continue;
            };
            if self.is_locked(object) || object.stitch.kind() == kind || matches!(object.stitch, Stitch::Photo(_)) {
                continue;
            }
            let made = Stitch::usual(kind, object.thread).and_then(|stitch| object.resewn(stitch));
            if let (Some(made), Some(object)) = (made, self.object_mut(id)) {
                *object = made;
                changed.push(id);
            }
        }
        changed
    }

    /// The drawing and the shapes for Use as Motif, of `ids`: the one
    /// line among them (or, with no line, the smallest shape) is the
    /// motif, and the shapes left are what it's used on. None, of fewer
    /// than two, more than one line, lettering, a photo, or any of them
    /// locked.
    pub fn motif_pair(&self, ids: &[ObjectId]) -> Option<(ObjectId, Vec<ObjectId>)> {
        let picked: Vec<&Object> = (self.objects.iter())
            .filter(|object| ids.contains(&object.id))
            .collect();
        let apart = |object: &&Object| {
            object.lettering.is_some() || matches!(object.stitch, Stitch::Photo(_)) || self.is_locked(object)
        };
        if picked.len() < 2 || picked.iter().any(apart) {
            return None;
        }
        // (A satin is a line here, whatever its outline is of it.)
        let covers = |object: &Object| object.stitch.covers_area() && !matches!(object.stitch, Stitch::Satin(_));
        let lines: Vec<&Object> = picked.iter().copied().filter(|object| !covers(object)).collect();
        let size = |object: &Object| {
            let bounds = object.bounds();
            bounds.width() * bounds.height()
        };
        let source = match lines[..] {
            [only] => only,
            [] => (picked.iter().copied()).min_by(|a, b| size(a).total_cmp(&size(b)))?,
            _ => return None,
        };
        let targets: Vec<ObjectId> = (picked.iter())
            .filter(|object| object.id != source.id && covers(object))
            .map(|object| object.id)
            .collect();
        (!targets.is_empty()).then_some((source.id, targets))
    }

    /// Use as Motif: the drawing among `ids` becomes the motif of the
    /// shapes with it ([`Design::motif_pair`]), which are sewn as motif
    /// fills, its copies touching; and goes. Gives the shapes, each
    /// with whether it was sewn another way until now. None, with no
    /// such pair, or a drawing with no length.
    pub fn use_as_motif(&mut self, ids: &[ObjectId]) -> Option<Vec<(ObjectId, bool)>> {
        let (source, targets) = self.motif_pair(ids)?;
        let figure = self.object(source)?.as_motif()?;
        self.remove(source);
        let mut made = Vec::new();
        for id in targets {
            let Some(object) = self.object_mut(id) else {
                continue;
            };
            let new = !matches!(object.stitch, Stitch::Motif(_));
            match &mut object.stitch {
                Stitch::Motif(motif) => {
                    motif.figure = Some(figure.clone());
                    motif.tile = None;
                    motif.named = None;
                }
                // (Worked into a fill, where a pattern is already.)
                Stitch::Fill(fill) if fill.texture.is_some() => {
                    fill.texture = Some(FillTexture::Motif(MotifStitch::drawn(figure.clone())));
                }
                stitch => *stitch = Stitch::Motif(MotifStitch::drawn(figure.clone())),
            }
            made.push((id, new));
        }
        Some(made)
    }

    /// What of `ids` a sashiko is sewn over: the fills, and the ones
    /// that are sashiko already. None, where there's none, or where one
    /// of them that isn't locked can't be: lettering, a photo, another
    /// kind of stitch.
    pub fn sashiko_targets(&self, ids: &[ObjectId]) -> Option<Vec<ObjectId>> {
        let free: Vec<&Object> = (self.objects.iter())
            .filter(|object| ids.contains(&object.id) && !self.is_locked(object))
            .collect();
        let can = |object: &&Object| {
            object.lettering.is_none() && matches!(object.stitch, Stitch::Fill(_) | Stitch::Sashiko(_))
        };
        (!free.is_empty() && free.iter().all(can)).then(|| free.iter().map(|object| object.id).collect())
    }

    /// How a sashiko over `ids` is set to begin with: as the first of
    /// them that's one already; as the usual, with none.
    pub fn sashiko_of(&self, ids: &[ObjectId]) -> SashikoStitch {
        (self.objects.iter())
            .filter(|object| ids.contains(&object.id) && !self.is_locked(object))
            .find_map(|object| match &object.stitch {
                Stitch::Sashiko(sashiko) => Some(sashiko.clone()),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// Sews each of `ids` as this sashiko. Gives the ones that are sewn
    /// another way now, each with whether it was another kind until
    /// now.
    pub fn set_sashiko(&mut self, ids: &[ObjectId], sashiko: &SashikoStitch) -> Vec<(ObjectId, bool)> {
        let mut made = Vec::new();
        for &id in ids {
            let Some(object) = self.object_mut(id) else {
                continue;
            };
            let stitch = Stitch::Sashiko(sashiko.clone());
            if object.stitch != stitch {
                let new = !matches!(object.stitch, Stitch::Sashiko(_));
                object.stitch = stitch;
                made.push((id, new));
            }
        }
        made
    }
}

impl MotifStitch {
    /// What an area is given when it's first sewn as a motif fill: a
    /// zigzag 4 mm across and 2 mm tall, as bricks. (A drawing of one's
    /// own takes its place with Use as Motif.)
    pub fn usual() -> MotifStitch {
        MotifStitch::drawn(Path::polyline(&[pt(0.0, 2.0), pt(2.0, 0.0), pt(4.0, 2.0)], false))
    }

    /// The same motif fill, its figure one drawn by hand: one of the
    /// engine's own as the lines it's sewn in, its copies as far apart
    /// and laid out as they were. As it is, where it has a drawn one.
    pub fn as_drawn(&self) -> MotifStitch {
        if self.figure.is_some() {
            return self.clone();
        }
        let size = self.size.unwrap_or(defaults::MOTIF_SIZE).max(1.0);
        let places: Vec<Point> = (motif::figure(self.motif).into_iter()).map(|at| at * size).collect();
        let corner = Rect::of(&places).min;
        let placed: Vec<Point> = places.iter().map(|&at| at - corner).collect();
        MotifStitch {
            figure: Some(Path::polyline(&placed, false)),
            tile: Some((size, self.spacing.unwrap_or(size).max(defaults::MIN_LENGTH))),
            layout: Some(self.layout.unwrap_or(MotifLayout::Grid)),
            size: None,
            spacing: None,
            ..self.clone()
        }
    }

    /// The figure's lines as they're sewn, mm, from the top left corner
    /// of them all.
    pub fn lines(&self) -> Vec<Vec<Point>> {
        let drawn = self.as_drawn();
        let lines: Vec<Vec<Point>> = (drawn.figure.iter())
            .flat_map(|figure| figure.flatten(FLATTEN_TOLERANCE))
            .map(|line| {
                if line.closed {
                    polyline::closed(&line.points)
                } else {
                    line.points
                }
            })
            .filter(|line| line.len() >= 2)
            .collect();
        if lines.is_empty() {
            return lines;
        }
        let corner = Rect::of(&lines.concat()).min;
        (lines.iter())
            .map(|line| line.iter().map(|&at| at - corner).collect())
            .collect()
    }

    /// How wide and tall the figure is, mm.
    pub fn figure_size(&self) -> (f64, f64) {
        let places = self.lines().concat();
        if places.is_empty() {
            return (0.0, 0.0);
        }
        let bounds = Rect::of(&places);
        (bounds.width(), bounds.height())
    }

    /// How far apart its copies are with nothing set, across and down:
    /// as far as the figure is wide and tall, so they touch (a
    /// millimetre, across a figure with no width to speak of).
    pub fn own_tile(&self) -> (f64, f64) {
        let (wide, tall) = self.figure_size();
        let least = |own: f64| if own < 0.5 { 1.0 } else { own };
        (least(wide), least(tall))
    }

    /// And as it's set.
    pub fn tile_laid(&self) -> (f64, f64) {
        self.as_drawn().tile.unwrap_or(self.own_tile())
    }

    /// How its copies are laid out, as it's set: a drawn figure's as
    /// bricks, until it's said.
    pub fn layout_laid(&self) -> MotifLayout {
        self.as_drawn().layout.unwrap_or(MotifLayout::Brick)
    }

    /// Makes the figure as large as `longer` mm on its longer side: its
    /// lines, and how far apart its copies are with them.
    pub fn resize(&mut self, longer: f64) {
        let (wide, tall) = self.figure_size();
        let was = wide.max(tall);
        if was <= 0.001 || longer <= 0.1 {
            return;
        }
        let by = longer / was;
        *self = self.as_drawn();
        if let Some(figure) = &mut self.figure {
            *figure = figure.transformed(Transform::scale(by, by));
        }
        self.tile = self.tile.map(|(across, down)| (across * by, down * by));
    }
}

impl MotifLayout {
    /// The layouts, in the order they're offered.
    pub const ALL: [MotifLayout; 5] = [
        MotifLayout::Grid,
        MotifLayout::Brick,
        MotifLayout::BrickColumn,
        MotifLayout::Hex,
        MotifLayout::HexColumn,
    ];

    /// Where the copy in column `column` of row `row` goes, the copies
    /// `tile` apart: as they're laid out when they're sewn.
    pub fn offset(self, tile: (f64, f64), column: i64, row: i64) -> Point {
        let (across, down) = (column as f64, row as f64);
        let odd = |n: i64| if n.rem_euclid(2) == 0 { 0.0 } else { 0.5 };
        match self {
            MotifLayout::Grid => pt(across * tile.0, down * tile.1),
            MotifLayout::Brick => pt((across + odd(row)) * tile.0, down * tile.1),
            MotifLayout::BrickColumn => pt(across * tile.0, (down + odd(column)) * tile.1),
            MotifLayout::Hex => pt((across + odd(row)) * tile.0, down * tile.1 * 0.866),
            MotifLayout::HexColumn => pt(across * tile.0 * 0.866, (down + odd(column)) * tile.1),
        }
    }
}

/// The kinds of running stitch a pattern is sewn in: a sashiko's, and
/// a figure's copies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PatternRun {
    /// Each stitch once.
    Running,
    /// Once, in short stitches.
    Fine,
    /// Each stitch three times: there, back and there again.
    Bean,
    /// Five times.
    HeavyBean,
    /// Once, in long stitches.
    Basting,
}

impl PatternRun {
    /// In the order they're offered.
    pub const ALL: [PatternRun; 5] = [
        PatternRun::Running,
        PatternRun::Fine,
        PatternRun::Bean,
        PatternRun::HeavyBean,
        PatternRun::Basting,
    ];
}

impl PatternRun {
    /// Which of them stitches `length` long (None: the cloth's), each
    /// sewn `bean` times, are: by how often each is sewn and, sewn
    /// once, how long it is.
    fn of(length: Option<f64>, bean: u32) -> PatternRun {
        if bean >= 5 {
            return PatternRun::HeavyBean;
        }
        if bean >= 2 {
            return PatternRun::Bean;
        }
        match length {
            Some(length) if length <= FINE_UNDER => PatternRun::Fine,
            Some(length) if length >= BASTING_OVER => PatternRun::Basting,
            _ => PatternRun::Running,
        }
    }

    /// Makes the stitches this one. A bean stitch keeps the length they
    /// have; a fine run and a basting have their own, and a plain
    /// running stitch the cloth's, where they had one of theirs.
    fn set(self, length: &mut Option<f64>, bean: &mut u32) {
        match self {
            PatternRun::Running => {
                if PatternRun::of(*length, 1) != PatternRun::Running {
                    *length = None;
                }
                *bean = 1;
            }
            PatternRun::Fine => (*length, *bean) = (Some(FINE_LENGTH), 1),
            PatternRun::Basting => (*length, *bean) = (Some(BASTING_LENGTH), 1),
            PatternRun::Bean => *bean = 3,
            PatternRun::HeavyBean => *bean = 5,
        }
    }
}

impl SashikoStitch {
    /// Which of the kinds of running stitch it's sewn in: by how often
    /// each stitch is sewn and, sewn once, how long it is.
    pub fn run(&self) -> PatternRun {
        PatternRun::of(self.length, self.bean)
    }

    /// Sets it to be sewn in one of them. A bean stitch keeps the
    /// length its stitches have; a fine run and a basting have their
    /// own, and a plain running stitch the cloth's, where it had one of
    /// theirs.
    pub fn set_run(&mut self, run: PatternRun) {
        run.set(&mut self.length, &mut self.bean);
    }
}

impl MotifStitch {
    /// Which of the kinds of running stitch its figures are sewn in, as
    /// a sashiko's is said ([`SashikoStitch::run`]).
    pub fn run(&self) -> PatternRun {
        PatternRun::of(self.length, self.bean)
    }

    /// Sets its figures to be sewn in one of them, as a sashiko is
    /// ([`SashikoStitch::set_run`]).
    pub fn set_run(&mut self, run: PatternRun) {
        run.set(&mut self.length, &mut self.bean);
    }
}

impl FillStitch {
    /// The line shown across a fill whose own box is `bounds`, to set
    /// which way its rows run: the one they follow, where it has one;
    /// or (false) a straight one of three points through its middle at
    /// its angle, whose ends turn it and whose middle bends it.
    pub fn aim_line(&self, bounds: Rect) -> (Subpath, bool) {
        if let Some(line) = self.guide.as_ref().and_then(|guide| guide.subpaths.first())
            && !line.segments.is_empty()
        {
            return (line.clone(), true);
        }
        let middle = bounds.center();
        let half = (0.3 * bounds.min.distance(bounds.max)).max(4.0);
        let reach = Point::from_angle(self.angle.to_radians()) * half;
        let through = |at: Point| Anchor { at, corner: false };
        let line = Subpath::through(
            &[through(middle - reach), through(middle), through(middle + reach)],
            false,
        );
        (line.unwrap_or_else(|| Subpath::new(middle)), false)
    }

    /// Point `index` of that line dragged to `to`. An end of a straight
    /// line turns it: the fill's angle, to a whole degree. Its middle
    /// bends it, and any point of a line the fill has moves or bends
    /// that; the fill's angle is then the way the line goes from end to
    /// end. False: there's no such point, or it's dragged nowhere.
    pub fn drag_aim(&mut self, bounds: Rect, index: usize, to: Point) -> bool {
        let (line, own) = self.aim_line(bounds);
        let anchors = line.anchors();
        if index >= anchors.len() {
            return false;
        }
        if !own && index != 1 {
            let way = to - anchors[1].at;
            if way.length() <= 0.5 {
                return false;
            }
            // (The end in hand goes the way it's dragged.)
            let way = if index == 0 { -way } else { way };
            self.angle = row_angle(way, 1.0);
            return true;
        }
        let Some(bent) = line.dragged(index, to) else {
            return false;
        };
        self.follow(bent);
        true
    }

    /// A point more on that line, where it's nearest `at`, within
    /// `reach`: to bend it by. False, where the line isn't that near,
    /// or has a point there already.
    pub fn split_aim(&mut self, bounds: Rect, at: Point, reach: f64) -> bool {
        let (line, _) = self.aim_line(bounds);
        let Some((place, _, far)) = line.nearest(at) else {
            return false;
        };
        let split = line.inserted(place);
        if far > reach || split.segments.len() == line.segments.len() {
            return false;
        }
        self.follow(split);
        true
    }

    /// Has the rows follow `line`: the fill's angle goes with it, the
    /// way the line goes from end to end.
    fn follow(&mut self, line: Subpath) {
        let way = line.end() - line.start;
        if way.length() > 1e-6 {
            self.angle = row_angle(way, 0.1);
        }
        self.guide = Some(Path { subpaths: vec![line] });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Lettering, SashikoPattern};

    const NAVY: Color = Color::rgb(0x1D, 0x2F, 0x5F);

    fn square(x: f64, side: f64) -> Path {
        Path::rect(Rect::new(pt(x, 0.0), pt(x + side, side)))
    }

    fn fill(x: f64, side: f64) -> Object {
        Object::new(square(x, side), Stitch::Fill(FillStitch::default()), NAVY)
    }

    #[test]
    fn a_curve_sewn_by_hand_has_a_stitch_at_each_corner_of_the_line_it_follows() {
        // A line through three points, bent: by hand, it's stitches along
        // the curve, none of them far off it, its ends where they were.
        let through = |at: Point| Anchor { at, corner: false };
        let bent = Subpath::through(
            &[through(pt(0.0, 0.0)), through(pt(20.0, 12.0)), through(pt(40.0, 0.0))],
            false,
        );
        let curve = Path {
            subpaths: bent.into_iter().collect(),
        };
        let drawn = Object::new(curve.clone(), Stitch::Run(RunStitch::default()), NAVY);
        let by_hand = drawn.resewn(Stitch::Manual).unwrap();
        let line = &by_hand.path.subpaths[0];
        assert!(line.segments.iter().all(|part| matches!(part, Segment::Line(_))));
        assert!(line.segments.len() > 4, "{}", line.segments.len());
        assert_eq!((line.start, line.end()), (pt(0.0, 0.0), pt(40.0, 0.0)));
        let along = curve.subpaths[0].flatten(0.01);
        for at in line.flatten(1.0) {
            let off = (along.windows(2))
                .map(|part| {
                    let (way, to) = (part[1] - part[0], at - part[0]);
                    let share = (to.dot(way) / way.dot(way).max(1e-12)).clamp(0.0, 1.0);
                    (part[0] + way * share).distance(at)
                })
                .fold(f64::MAX, f64::min);
            assert!(off < 0.1, "{at:?}: {off}");
        }
        // A shape goes round to where it began; and what's straight
        // lines already is sewn at the points it has.
        let round = Object::new(
            Path::circle(pt(0.0, 0.0), 20.0),
            Stitch::Fill(FillStitch::default()),
            NAVY,
        );
        let ring = round.resewn(Stitch::Manual).unwrap();
        assert!(ring.path.subpaths[0].closed && ring.path.subpaths[0].segments.len() > 12);
        let boxed = fill(0.0, 30.0).resewn(Stitch::Manual).unwrap();
        assert_eq!(boxed.path, square(0.0, 30.0));
    }

    #[test]
    fn a_fills_rows_are_laid_across_its_own_outline_and_turned_with_it() {
        // A diamond: at 45° it's 20 across, where its box is 28.
        let diamond = Path::polyline(
            &[
                pt(0.0, -14.142135623730951),
                pt(14.142135623730951, 0.0),
                pt(0.0, 14.142135623730951),
                pt(-14.142135623730951, 0.0),
            ],
            true,
        );
        let mut object = Object::new(
            diamond,
            Stitch::Fill(FillStitch {
                angle: 45.0,
                ..FillStitch::default()
            }),
            NAVY,
        );
        assert_eq!(object.rows_laid(), None);
        assert!(object.lay_rows(RowShape::Wave));
        assert_eq!(object.rows_laid(), Some((RowShape::Wave, false)));
        let line = |object: &Object| match &object.stitch {
            Stitch::Fill(fill) => fill.guide.clone().unwrap().subpaths[0].clone(),
            other => panic!("{other:?}"),
        };
        let wave = line(&object);
        assert!((wave.start.distance(wave.end()) - 20.0).abs() < 1e-6);
        // Laid again it's the other way up; turned, it's laid across the
        // diamond that way, as long as it is there.
        assert!(object.lay_rows(RowShape::Wave));
        assert_eq!(object.rows_laid(), Some((RowShape::Wave, true)));
        assert!(object.turn_rows(0.0));
        assert_eq!(object.rows_laid(), Some((RowShape::Wave, true)));
        let level = line(&object);
        assert!((level.start.distance(level.end()) - 28.284271247461902).abs() < 1e-6);
        assert!((level.start.y - level.end().y).abs() < 1e-9);
        // What isn't a fill has no rows to lay.
        let mut run = Object::new(
            Path::line(pt(0.0, 0.0), pt(9.0, 0.0)),
            Stitch::Run(RunStitch::default()),
            NAVY,
        );
        assert!(!run.lay_rows(RowShape::Arc) && !run.turn_rows(30.0) && run.rows_laid().is_none());
    }

    #[test]
    fn a_ripple_comes_with_its_lines_further_apart_than_one_left_unset() {
        let Some(Stitch::Ripple(ripple)) = Stitch::usual("ripple", NAVY) else {
            panic!("a ripple");
        };
        assert_eq!(ripple.spacing, Some(2.5));
        let set = Stitch::Ripple(RippleStitch {
            spacing: Some(4.0),
            spiral: true,
            ..RippleStitch::default()
        });
        assert_eq!(set.reset(), Stitch::Ripple(ripple));
    }

    #[test]
    fn rings_inward_are_solid_or_open_and_made_the_other_keep_their_style_and_length() {
        let solid = Stitch::Contour(ContourStitch {
            spacing: Some(0.6),
            length: Some(2.0),
            spiral: true,
        });
        assert_eq!(solid.open_rings(), Some(false));
        // Open: a ripple, its lines as far apart as one's first are.
        let open = solid.with_rings(true).expect("a contour can be open");
        assert_eq!(
            open,
            Stitch::Ripple(RippleStitch {
                spacing: Some(RippleStitch::USUAL_SPACING),
                length: Some(2.0),
                spiral: true,
            })
        );
        assert_eq!(open.open_rings(), Some(true));
        // Solid again: a contour, as close as one's first are.
        assert_eq!(
            open.with_rings(false),
            Some(Stitch::Contour(ContourStitch {
                spacing: None,
                length: Some(2.0),
                spiral: true,
            }))
        );
        // What's so already isn't made so, and nothing else is rings.
        assert_eq!((solid.with_rings(false), open.with_rings(true)), (None, None));
        let fill = Stitch::Fill(FillStitch::default());
        assert_eq!((fill.open_rings(), fill.with_rings(true)), (None, None));
    }

    #[test]
    fn a_meanders_pattern_comes_with_its_own_settings_which_another_pattern_takes_the_place_of() {
        // As it ever was, where nothing is said: the classic line, its
        // bends as large as it keeps from itself, never crossing.
        let plain = MeanderStitch::default();
        assert_eq!(plain.pattern, MeanderPattern::Classic);
        assert_eq!((plain.scale_sewn(), plain.spacing_sewn()), (3.0, 3.0));
        assert_eq!((plain.smoothness_sewn(), plain.randomness_sewn()), (70.0, 50.0));
        assert!(!plain.crossings_sewn());
        assert_eq!(
            plain.params(2.0),
            crate::stitch::meander::MeanderParams::classic(3.0, 2.0)
        );
        // (Its scale goes along with its spacing until it's said.)
        let wider = MeanderStitch {
            spacing: Some(5.0),
            ..plain.clone()
        };
        assert_eq!(wider.scale_sewn(), 5.0);
        // Every pattern is offered once and has a name of its own.
        let mut names: Vec<&str> = MeanderPattern::ALL.iter().map(|pattern| pattern.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 12);
        for pattern in MeanderPattern::ALL {
            let said = serde_json::to_value(pattern).unwrap();
            assert_eq!(said.as_str(), Some(pattern.name()));
        }
        // Another pattern: its own scale, spacing, smoothness and
        // randomness, and crossing or not as it does, whatever was set;
        // the rest stays.
        let set = MeanderStitch {
            scale: Some(9.0),
            spacing: Some(4.0),
            length: Some(1.5),
            smoothness: Some(10.0),
            randomness: Some(90.0),
            rotation: 45.0,
            seed: 3,
            crossings: Some(true),
            padding: Some(2.0),
            ..plain.clone()
        };
        let hearts = set.with_pattern(MeanderPattern::Heart);
        assert_eq!((hearts.scale_sewn(), hearts.spacing_sewn()), (6.0, 2.0));
        assert_eq!((hearts.smoothness_sewn(), hearts.randomness_sewn()), (70.0, 50.0));
        assert!(!hearts.crossings_sewn());
        assert_eq!(
            (hearts.length, hearts.rotation, hearts.seed, hearts.padding),
            (Some(1.5), 45.0, 3, Some(2.0))
        );
        // The small one is small by what it comes with, the one of
        // straight lines has no round bends, and the one with loops
        // crosses itself.
        let micro = plain.with_pattern(MeanderPattern::Micro);
        assert_eq!((micro.scale_sewn(), micro.spacing_sewn()), (1.5, 1.5));
        assert_eq!(plain.with_pattern(MeanderPattern::Geometric).smoothness_sewn(), 0.0);
        assert!(plain.with_pattern(MeanderPattern::Loopy).crossings_sewn());
        // Set as usual again, it's the pattern it was.
        assert_eq!(
            Stitch::Meander(set.with_pattern(MeanderPattern::Star)).reset(),
            Stitch::Meander(MeanderStitch::default().with_pattern(MeanderPattern::Star))
        );
    }

    #[test]
    fn an_appliques_cover_is_moved_no_further_than_keeps_the_edge_and_the_tack_down_under_it() {
        use crate::model::AppliqueStitch;
        // As it comes: half of it each side of the edge.
        let usual = AppliqueStitch::default();
        assert_eq!((usual.cover(), usual.position_sewn(), usual.shift()), (3.0, 50.0, 0.0));
        // A quarter of the cover stays each side of the edge.
        assert_eq!(AppliqueStitch::position_range(3.0), (25.0, 75.0));
        assert_eq!(AppliqueStitch::position_range(6.0), (25.0, 75.0));
        let out = AppliqueStitch {
            position: Some(0.0),
            ..usual.clone()
        };
        assert_eq!((out.position_sewn(), out.shift()), (25.0, -0.75));
        let into = AppliqueStitch {
            position: Some(70.0),
            width: Some(5.0),
            ..usual.clone()
        };
        assert_eq!(into.position_sewn(), 70.0);
        assert!((into.shift() - 1.0).abs() < 1e-9);
        // A narrow one moves less: the tack-down, 0.6 mm each side of
        // the edge, stays under it. One no wider than the tack-down
        // doesn't move.
        let (least, most) = AppliqueStitch::position_range(1.5);
        assert!((least - 40.0).abs() < 1e-9 && (most - 60.0).abs() < 1e-9);
        assert_eq!(AppliqueStitch::position_range(1.2), (50.0, 50.0));
        assert_eq!(AppliqueStitch::position_range(0.8), (50.0, 50.0));
        // It's kept with the design's file only where it's said.
        assert_eq!(
            serde_json::to_string(&Stitch::Applique(usual)).unwrap(),
            r#"{"kind":"applique"}"#
        );
        let kept = serde_json::to_string(&Stitch::Applique(out.clone())).unwrap();
        assert_eq!(kept, r#"{"kind":"applique","position":0.0}"#);
        assert_eq!(serde_json::from_str::<Stitch>(&kept).unwrap(), Stitch::Applique(out));
    }

    #[test]
    fn every_kind_comes_as_itself_and_a_photo_as_none() {
        for kind in Stitch::KINDS {
            assert_eq!(Stitch::usual(kind, NAVY).unwrap().kind(), kind);
        }
        assert!(Stitch::usual("photo", NAVY).is_none());
        assert!(Stitch::usual("knot", NAVY).is_none());
        // A tartan comes in its own thread and a lighter one, a satin
        // 4 mm wide, a motif fill with a zigzag to repeat.
        let Some(Stitch::Tartan(tartan)) = Stitch::usual("tartan", NAVY) else {
            panic!()
        };
        assert_eq!(tartan.threads(), vec![NAVY, Color::rgb(0x8E, 0x97, 0xAF)]);
        let Some(Stitch::Satin(satin)) = Stitch::usual("satin", NAVY) else {
            panic!()
        };
        assert_eq!((satin.width, satin.column), (4.0, SatinColumn::Centerline));
        let Some(Stitch::Motif(motif)) = Stitch::usual("motif", NAVY) else {
            panic!()
        };
        assert_eq!(motif.figure_size(), (4.0, 2.0));
    }

    #[test]
    fn whats_picked_is_sewn_as_another_kind_but_for_whats_locked_or_a_photo() {
        let mut d = Design::new("t");
        let shape = d.add(fill(0.0, 20.0));
        let line = d.add(Object::new(
            Path::polyline(&[pt(0.0, 30.0), pt(20.0, 30.0), pt(20.0, 50.0)], false),
            Stitch::Run(RunStitch::default()),
            NAVY,
        ));
        let mut kept = fill(40.0, 20.0);
        kept.locked = true;
        let kept = d.add(kept);
        let all = [shape, line, kept];
        // A shape and a line as contours: the line closed, to go round
        // something; what's locked stays, and so does what's one already.
        assert_eq!(d.resew(&all, "contour"), vec![shape, line]);
        assert!(d.object(line).unwrap().path.is_closed());
        assert_eq!(d.object(kept).unwrap().stitch.kind(), "fill");
        assert!(d.resew(&all, "contour").is_empty());
        // As a running stitch, each goes along its outline as it is.
        assert_eq!(d.resew(&all, "run"), vec![shape, line]);
        assert_eq!(d.object(shape).unwrap().path, square(0.0, 20.0));
        // A straight line goes round nothing: it's not sewn as a fill.
        let straight = d.add(Object::new(
            Path::line(pt(0.0, 60.0), pt(20.0, 60.0)),
            Stitch::Run(RunStitch::default()),
            NAVY,
        ));
        assert!(d.resew(&[straight], "fill").is_empty());
        assert_eq!(d.object(straight).unwrap().stitch.kind(), "run");
    }

    #[test]
    fn a_column_drawn_as_its_sides_is_its_shape_once_its_sewn_another_way() {
        let mut rails = Path::line(pt(0.0, 0.0), pt(30.0, 0.0));
        rails.subpaths.extend(Path::line(pt(0.0, 6.0), pt(30.0, 6.0)).subpaths);
        let column = Object::new(rails, Stitch::Satin(SatinStitch::between_rails()), NAVY);
        let filled = column.resewn(Stitch::Fill(FillStitch::default())).unwrap();
        let bounds = filled.area().bounds();
        assert!((bounds.width() - 30.0).abs() < 0.2 && (bounds.height() - 6.0).abs() < 0.2);
        // Lettering stays its letters: a satin of it finds its columns.
        let mut words = fill(0.0, 10.0);
        words.lettering = Some(Lettering::new("HI", "a font", 10.0));
        let satin = words.resewn(Stitch::usual("satin", NAVY).unwrap()).unwrap();
        assert_eq!(satin.path, words.path);
        assert!(matches!(&satin.stitch, Stitch::Satin(satin) if satin.column == SatinColumn::Auto));
        // And divides them at their corners, where a shape that's no
        // lettering is given the satin that turns round its own.
        assert!(
            matches!(&satin.stitch, Stitch::Satin(satin) if satin.corners == SatinCorners::Divided),
            "{:?}",
            satin.stitch
        );
        let shape = fill(0.0, 10.0).resewn(Stitch::usual("satin", NAVY).unwrap()).unwrap();
        assert!(matches!(&shape.stitch, Stitch::Satin(satin) if satin.corners == SatinCorners::Auto));
    }

    #[test]
    fn a_stitch_is_set_as_usual_again_and_stays_what_it_is() {
        let sashiko = Stitch::Sashiko(SashikoStitch {
            pattern: SashikoPattern::Kikko,
            size: Some(12.0),
            bean: 3,
            ..SashikoStitch::default()
        });
        assert_eq!(
            sashiko.reset(),
            Stitch::Sashiko(SashikoStitch {
                pattern: SashikoPattern::Kikko,
                ..SashikoStitch::default()
            })
        );
        let mut motif = MotifStitch::usual();
        (motif.angle, motif.tile, motif.layout) = (30.0, Some((6.0, 6.0)), Some(MotifLayout::Hex));
        assert_eq!(Stitch::Motif(motif).reset(), Stitch::Motif(MotifStitch::usual()));
        let satin = SatinStitch {
            spacing: Some(0.6),
            lean: 20.0,
            ..SatinStitch::between_rails()
        };
        assert_eq!(
            Stitch::Satin(satin).reset(),
            Stitch::Satin(SatinStitch {
                column: SatinColumn::Rails,
                ..SatinStitch::of_width(4.0)
            })
        );
        // A tartan's stripes are what it is, and whether they're laid one
        // way.
        let mut striped = TartanStitch {
            angle: 30.0,
            spacing: Some(0.6),
            ..TartanStitch::default()
        };
        striped.set_sett(crate::model::Sett::Pinstripe, NAVY);
        assert_eq!(
            Stitch::Tartan(striped.clone()).reset(),
            Stitch::Tartan(TartanStitch {
                sett: striped.sett.clone(),
                one_way: true,
                ..TartanStitch::default()
            })
        );
    }

    #[test]
    fn a_line_picked_with_shapes_is_their_motif_and_goes() {
        let mut d = Design::new("t");
        let shape = d.add(fill(0.0, 40.0));
        let other = d.add(fill(50.0, 40.0));
        let line = d.add(Object::new(
            Path::polyline(&[pt(100.0, 13.0), pt(103.0, 10.0), pt(106.0, 13.0)], false),
            Stitch::Run(RunStitch::default()),
            NAVY,
        ));
        // One alone is no pair; nor are two lines with a shape.
        assert!(d.motif_pair(&[shape]).is_none());
        assert_eq!(d.motif_pair(&[shape, other, line]), Some((line, vec![shape, other])));
        // With no line, the smallest shape is the motif.
        let small = d.add(fill(120.0, 5.0));
        assert_eq!(d.motif_pair(&[shape, small]), Some((small, vec![shape])));
        assert!(d.motif_pair(&[shape, line, small]).is_some());
        let made = d.use_as_motif(&[shape, other, line]).unwrap();
        assert_eq!(made, vec![(shape, true), (other, true)]);
        assert!(d.object(line).is_none());
        let Stitch::Motif(motif) = &d.object(shape).unwrap().stitch else {
            panic!()
        };
        // From its own top left corner, as large as it was drawn.
        assert_eq!(motif.lines(), vec![vec![pt(0.0, 3.0), pt(3.0, 0.0), pt(6.0, 3.0)]]);
        assert_eq!(
            (motif.own_tile(), motif.layout_laid()),
            ((6.0, 3.0), MotifLayout::Brick)
        );
        // Given another, a motif fill keeps how it's set but its tiles.
        if let Stitch::Motif(motif) = &mut d.object_mut(shape).unwrap().stitch {
            (motif.angle, motif.tile) = (45.0, Some((9.0, 9.0)));
        }
        assert_eq!(d.use_as_motif(&[shape, small]), Some(vec![(shape, false)]));
        let Stitch::Motif(motif) = &d.object(shape).unwrap().stitch else {
            panic!()
        };
        assert_eq!((motif.angle, motif.tile, motif.figure_size()), (45.0, None, (5.0, 5.0)));
    }

    #[test]
    fn a_motif_is_made_larger_with_its_tiles_and_one_of_the_engines_own_as_a_drawn_one() {
        let mut motif = MotifStitch::usual();
        motif.tile = Some((5.0, 3.0));
        motif.resize(8.0);
        assert_eq!((motif.figure_size(), motif.tile), ((8.0, 4.0), Some((10.0, 6.0))));
        // One of the engine's own figures, 5 mm wide in rows 5 mm apart,
        // each over the one below: the same, as a figure drawn by hand.
        let own = MotifStitch::default();
        let drawn = own.as_drawn();
        assert!((drawn.figure_size().0 - 5.0).abs() < 1e-9);
        assert_eq!((drawn.tile, drawn.layout), (Some((5.0, 5.0)), Some(MotifLayout::Grid)));
        assert_eq!((own.tile_laid(), own.layout_laid()), ((5.0, 5.0), MotifLayout::Grid));
        // Bricks: every other row half a copy across.
        assert_eq!(MotifLayout::Brick.offset((4.0, 2.0), 1, 1), pt(6.0, 2.0));
        assert_eq!(MotifLayout::Grid.offset((4.0, 2.0), 1, 1), pt(4.0, 2.0));
        assert_eq!(MotifLayout::BrickColumn.offset((4.0, 2.0), 1, 1), pt(4.0, 3.0));
    }

    #[test]
    fn fills_are_sewn_as_a_sashiko_and_nothing_else_is() {
        let mut d = Design::new("t");
        let shape = d.add(fill(0.0, 40.0));
        let line = d.add(Object::new(
            Path::line(pt(0.0, 50.0), pt(20.0, 50.0)),
            Stitch::Run(RunStitch::default()),
            NAVY,
        ));
        assert_eq!(d.sashiko_targets(&[shape]), Some(vec![shape]));
        assert!(d.sashiko_targets(&[shape, line]).is_none());
        assert!(d.sashiko_targets(&[]).is_none());
        assert_eq!(d.sashiko_of(&[shape]), SashikoStitch::default());
        let waves = SashikoStitch {
            pattern: SashikoPattern::Seigaiha,
            ..SashikoStitch::default()
        };
        assert_eq!(d.set_sashiko(&[shape], &waves), vec![(shape, true)]);
        assert_eq!(d.sashiko_of(&[shape]), waves);
        // Set again as it is, nothing's changed; set otherwise, it's
        // still the sashiko it was.
        assert!(d.set_sashiko(&[shape], &waves).is_empty());
        let larger = SashikoStitch {
            size: Some(12.0),
            ..waves.clone()
        };
        assert_eq!(d.set_sashiko(&[shape], &larger), vec![(shape, false)]);
    }

    #[test]
    fn a_figures_pattern_is_sewn_in_one_of_five_runs_as_a_sashiko_is() {
        let mut motif = MotifStitch::usual();
        assert_eq!((motif.run(), motif.bean), (PatternRun::Running, 1));
        motif.set_run(PatternRun::Bean);
        assert_eq!((motif.run(), motif.length, motif.bean), (PatternRun::Bean, None, 3));
        motif.set_run(PatternRun::Fine);
        assert_eq!(
            (motif.run(), motif.length, motif.bean),
            (PatternRun::Fine, Some(1.5), 1)
        );
        // A bean stitch keeps the length the stitches have.
        motif.set_run(PatternRun::HeavyBean);
        assert_eq!(
            (motif.run(), motif.length, motif.bean),
            (PatternRun::HeavyBean, Some(1.5), 5)
        );
        // A plain one is the cloth's again, where it had a fine run's.
        motif.set_run(PatternRun::Running);
        assert_eq!((motif.run(), motif.length, motif.bean), (PatternRun::Running, None, 1));
        motif.set_run(PatternRun::Basting);
        assert_eq!((motif.run(), motif.length), (PatternRun::Basting, Some(4.5)));
        // A length of its own in between is kept by a plain one.
        motif.length = Some(3.0);
        motif.set_run(PatternRun::Bean);
        motif.set_run(PatternRun::Running);
        assert_eq!((motif.length, motif.bean), (Some(3.0), 1));
        // Reset, it's sewn once; and the file has nothing to say of a
        // figure sewn once, as before.
        motif.set_run(PatternRun::HeavyBean);
        let Stitch::Motif(reset) = Stitch::Motif(motif.clone()).reset() else {
            panic!("a motif");
        };
        assert_eq!(reset.bean, 1);
        let said = |motif: &MotifStitch| serde_json::to_string(motif).unwrap();
        assert!(said(&motif).contains(r#""bean":5"#));
        assert!(!said(&reset).contains("bean"));
        let read: MotifStitch = serde_json::from_str(r#"{"motif":"wave"}"#).unwrap();
        assert_eq!(read.bean, 1);
    }

    #[test]
    fn a_sashiko_is_sewn_in_one_of_five_runs() {
        let mut sashiko = SashikoStitch::default();
        assert_eq!(sashiko.run(), PatternRun::Running);
        sashiko.set_run(PatternRun::Fine);
        assert_eq!(
            (sashiko.run(), sashiko.length, sashiko.bean),
            (PatternRun::Fine, Some(1.5), 1)
        );
        // A bean stitch keeps the length the stitches have.
        sashiko.set_run(PatternRun::HeavyBean);
        assert_eq!(
            (sashiko.run(), sashiko.length, sashiko.bean),
            (PatternRun::HeavyBean, Some(1.5), 5)
        );
        // A plain running stitch, the cloth's, where it had a fine run's.
        sashiko.set_run(PatternRun::Running);
        assert_eq!(
            (sashiko.run(), sashiko.length, sashiko.bean),
            (PatternRun::Running, None, 1)
        );
        sashiko.length = Some(3.0);
        sashiko.set_run(PatternRun::Bean);
        sashiko.set_run(PatternRun::Running);
        assert_eq!(sashiko.length, Some(3.0));
        sashiko.set_run(PatternRun::Basting);
        assert_eq!((sashiko.run(), sashiko.length), (PatternRun::Basting, Some(4.5)));
    }

    #[test]
    fn a_photo_is_told_its_cloth_and_changes_the_thread_it_started_in() {
        let frame = square(0.0, 40.0);
        let mut photo = Object::new(
            frame.clone(),
            Stitch::Photo(PhotoStitch::of(crate::model::ImageId(1))),
            PhotoStitch::DARK_THREAD,
        );
        assert!(photo.set_photo_cloth(true));
        assert_eq!(photo.thread, PhotoStitch::LIGHT_THREAD);
        assert!(!photo.set_photo_cloth(true));
        // In a thread of its own, it keeps it.
        photo.thread = NAVY;
        assert!(photo.set_photo_cloth(false));
        assert_eq!(photo.thread, NAVY);
        assert!(!fill(0.0, 10.0).set_photo_cloth(true));
        // Sewn the other way, it's that way as it first comes, and
        // still for its cloth.
        assert!(!photo.set_photo_style(false));
        assert!(photo.set_photo_style(true));
        assert!(!photo.set_photo_style(true));
        let Stitch::Photo(reef) = &photo.stitch else {
            panic!("it's a photo still");
        };
        assert_eq!(reef.style, PhotoStyle::Reef(ReefLine::default()));
        assert!(!reef.dark_cloth);
        assert!(photo.set_photo_style(false));
        let Stitch::Photo(flash) = &photo.stitch else {
            panic!("it's a photo still");
        };
        assert_eq!(flash.style, PhotoStyle::Flash(FlashRows::default()));
        assert!(!fill(0.0, 10.0).set_photo_style(true));
        // Set as usual again, it's still for the cloth it was for.
        let mut dark = PhotoStitch::of(crate::model::ImageId(1));
        (dark.dark_cloth, dark.contrast) = (true, 40.0);
        let Stitch::Photo(reset) = Stitch::Photo(dark).reset() else {
            panic!()
        };
        assert_eq!((reset.dark_cloth, reset.contrast), (true, 0.0));
    }

    #[test]
    fn the_line_across_a_fill_turns_it_by_its_ends_and_bends_it_by_its_middle() {
        let bounds = Rect::new(pt(0.0, 0.0), pt(40.0, 30.0));
        let mut fill = FillStitch::default();
        // Straight through the middle at its angle, three points.
        let (line, own) = fill.aim_line(bounds);
        let anchors = line.anchors();
        assert!(!own);
        assert_eq!(anchors.len(), 3);
        assert_eq!(anchors[1].at, pt(20.0, 15.0));
        assert!((anchors[2].at - pt(35.0, 15.0)).length() < 1e-9);
        // An end dragged turns the rows, to a whole degree; the far end
        // dragged the other way, the same.
        assert!(fill.drag_aim(bounds, 2, pt(30.0, 25.0)));
        assert_eq!((fill.angle, fill.guide.is_none()), (45.0, true));
        assert!(fill.drag_aim(bounds, 0, pt(10.0, 5.0)));
        assert_eq!(fill.angle, 45.0);
        assert!(!fill.drag_aim(bounds, 2, pt(20.1, 15.0)));
        assert!(!fill.drag_aim(bounds, 7, pt(0.0, 0.0)));
        // Its middle dragged bends it: the rows follow the line.
        fill.angle = 0.0;
        assert!(fill.drag_aim(bounds, 1, pt(20.0, 5.0)));
        let (bent, own) = fill.aim_line(bounds);
        assert!(own);
        assert_eq!(bent.anchors()[1].at, pt(20.0, 5.0));
        assert_eq!(fill.angle, 0.0);
        // A point more where the line is clicked, and none far from it.
        assert!(!fill.split_aim(bounds, pt(20.0, 29.0), 1.0));
        let near = bent.point_at(crate::geom::Place { segment: 0, t: 0.5 }).unwrap();
        assert!(fill.split_aim(bounds, near, 1.0));
        assert_eq!(fill.aim_line(bounds).0.anchors().len(), 4);
        // A straight line that's clicked has the point too: it's the
        // fill's own from then on.
        let mut straight = FillStitch::default();
        assert!(straight.split_aim(bounds, pt(12.0, 15.0), 1.0));
        assert_eq!(straight.aim_line(bounds).0.anchors().len(), 4);
        assert_eq!(row_angle(pt(-1.0, -1.0), 1.0), 45.0);
        assert_eq!(row_angle(pt(0.0, 1.0), 1.0), 90.0);
        assert_eq!(row_angle(pt(0.0, -1.0), 1.0), 90.0);
    }

    #[test]
    fn a_flows_guide_lines_are_drawn_moved_turned_round_and_taken_away() {
        let mut flow = FlowStitch {
            direction: FlowDirection::Guides,
            ..FlowStitch::default()
        };
        // Drawn by hand: many points, a little unsteady. Kept as a
        // smooth line through a few of them, from where it began to
        // where it ended.
        let drawn: Vec<Point> = (0..=80)
            .map(|k| {
                let x = f64::from(k) * 0.5;
                pt(
                    x,
                    10.0 + 5.0 * (x / 40.0 * std::f64::consts::TAU).sin() + 0.03 * f64::from(k % 3),
                )
            })
            .collect();
        assert_eq!(flow.add_guide(&drawn, 0.3), Some(0));
        let points = flow.guide_points(0);
        assert!((3..=12).contains(&points.len()), "{} points", points.len());
        assert_eq!((points[0], points[points.len() - 1]), (drawn[0], drawn[80]));
        let line = flow.guides[0].flatten(0.05);
        for at in &drawn {
            let far = (line[0].points.windows(2)).fold(f64::INFINITY, |least, pair| {
                least.min(crate::geom::distance_to_segment(*at, pair[0], pair[1]).0)
            });
            assert!(far < 0.6, "{at:?} is {far} mm from the line kept");
        }
        // What's no line is none: a dab, a point, nothing.
        assert_eq!(flow.add_guide(&[pt(0.0, 0.0), pt(0.3, 0.2)], 0.3), None);
        assert_eq!(flow.add_guide(&[pt(4.0, 4.0)], 0.3), None);
        assert_eq!(flow.add_guide(&[], 0.3), None);
        assert_eq!(flow.guides.len(), 1);
        // A second, and they're given to the generator as lines of
        // points, each from its first to its last.
        assert_eq!(flow.add_guide(&[pt(0.0, 30.0), pt(20.0, 30.0)], 0.3), Some(1));
        let given = flow.params().guides;
        assert_eq!(given.len(), 2);
        assert_eq!(
            (given[1][0], given[1][given[1].len() - 1]),
            (pt(0.0, 30.0), pt(20.0, 30.0))
        );
        assert!(given[0].len() > 8, "a curve given as {} points", given[0].len());
        // A point dragged: the line goes through where it's put, and
        // its other points stay.
        let was = flow.guide_points(0);
        assert!(flow.drag_guide(0, 1, pt(9.0, 22.0)));
        let now = flow.guide_points(0);
        assert_eq!(now.len(), was.len());
        assert_eq!(now[1], pt(9.0, 22.0));
        assert_eq!((now[0], now[2]), (was[0], was[2]));
        assert!(!flow.drag_guide(0, 99, pt(0.0, 0.0)) && !flow.drag_guide(7, 0, pt(0.0, 0.0)));
        assert!(!flow.drag_guide(0, 1, pt(f64::NAN, 0.0)));
        // Turned round: one, or all of them.
        assert!(flow.reverse_guides(Some(1)));
        assert_eq!(flow.guide_points(1), [pt(20.0, 30.0), pt(0.0, 30.0)]);
        assert_eq!(flow.guide_points(0), now);
        assert!(flow.reverse_guides(None));
        assert_eq!(flow.guide_points(1), [pt(0.0, 30.0), pt(20.0, 30.0)]);
        let turned: Vec<Point> = now.iter().rev().copied().collect();
        assert_eq!(flow.guide_points(0), turned);
        // Taken away.
        assert!(flow.remove_guide(0) && !flow.remove_guide(5));
        assert_eq!(flow.guides.len(), 1);
        assert!(flow.remove_guide(0));
        assert!(!flow.reverse_guides(None) && !flow.reverse_guides(Some(0)));
        // No more than a flow keeps.
        for k in 0..FlowStitch::MOST_GUIDES {
            assert!(flow.add_guide(&[pt(0.0, k as f64), pt(20.0, k as f64)], 0.3).is_some());
        }
        assert_eq!(flow.add_guide(&[pt(0.0, 50.0), pt(20.0, 50.0)], 0.3), None);
    }

    #[test]
    fn a_flow_says_what_gives_its_strokes_their_way() {
        let flow = |pattern: FlowPattern, direction: FlowDirection| FlowStitch {
            pattern,
            direction,
            ..FlowStitch::default()
        };
        // Fur, hair and scattered strokes go the way the direction
        // says; a feather, a sunburst and curls have ways of their own.
        for pattern in FlowPattern::ALL {
            let set = flow(pattern, FlowDirection::Boundary);
            let own = matches!(pattern, FlowPattern::Feather | FlowPattern::Radial | FlowPattern::Curly);
            assert_eq!(pattern.directed(), !own, "{pattern:?}");
            let sewn = if own {
                FlowDirection::Angle
            } else {
                FlowDirection::Boundary
            };
            assert_eq!(set.direction_sewn(), sewn);
            assert_eq!(set.params().direction, sewn);
        }
        // A point is what a sunburst goes from, and any flow told to.
        assert!(flow(FlowPattern::Radial, FlowDirection::Angle).has_centre());
        assert!(flow(FlowPattern::Fur, FlowDirection::Radial).has_centre());
        assert!(!flow(FlowPattern::Fur, FlowDirection::Guides).has_centre());
        assert!(!flow(FlowPattern::Curly, FlowDirection::Radial).has_centre());
        // Guide lines are a feather's stem, and the way of a flow told
        // to follow them.
        assert!(flow(FlowPattern::Feather, FlowDirection::Angle).takes_guides());
        assert!(flow(FlowPattern::Hair, FlowDirection::Guides).takes_guides());
        assert!(!flow(FlowPattern::Hair, FlowDirection::Angle).takes_guides());
        assert!(!flow(FlowPattern::Curly, FlowDirection::Guides).takes_guides());
        // What's set in degrees is given in radians, within what can
        // be sewn.
        let set = FlowStitch {
            turn: 90.0,
            branch: Some(200.0),
            turns: Some(40.0),
            inward: true,
            staggered: true,
            centre: Some(pt(3.0, 4.0)),
            ..FlowStitch::default()
        };
        let given = set.params();
        assert!((given.turn - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        assert!((given.branch - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        assert_eq!(given.turns, 4.0);
        assert!(given.inward && given.staggered);
        assert_eq!(given.centre, Some(pt(3.0, 4.0)));
        let usual = FlowStitch::default().params();
        assert!((usual.branch - 45.0_f64.to_radians()).abs() < 1e-12);
        assert_eq!((usual.turns, usual.turn, usual.centre), (1.25, 0.0, None));
        // The presets that came with the new patterns.
        let plain = FlowStitch::default();
        for (preset, pattern, stroke, spacing, curvature) in [
            (FlowPreset::CurlyWool, FlowPattern::Curly, 5.0, 1.5, 85.0),
            (FlowPreset::Sunburst, FlowPattern::Radial, 8.0, 1.5, 0.0),
            (FlowPreset::BirdFeather, FlowPattern::Feather, 14.0, 1.0, 45.0),
        ] {
            let set = preset.applied(&plain);
            assert_eq!(
                (set.pattern, set.stroke_sewn(), set.spacing_sewn(), set.curvature_sewn()),
                (pattern, stroke, spacing, curvature)
            );
            assert_eq!(set.preset(), Some(preset));
        }
        // Set back as it comes, a flow keeps what says its way.
        let led = Stitch::Flow(FlowStitch {
            direction: FlowDirection::Radial,
            centre: Some(pt(1.0, 2.0)),
            inward: true,
            turn: 30.0,
            stroke: Some(9.0),
            branch: Some(70.0),
            ..FlowStitch::default()
        });
        assert_eq!(
            led.reset(),
            Stitch::Flow(FlowStitch {
                direction: FlowDirection::Radial,
                centre: Some(pt(1.0, 2.0)),
                inward: true,
                turn: 30.0,
                ..FlowStitch::default()
            })
        );
    }

    #[test]
    fn a_flow_moved_or_turned_takes_its_guides_and_its_point_with_it() {
        use crate::geom::Transform;
        let mut flow = FlowStitch {
            direction: FlowDirection::Radial,
            centre: Some(pt(4.0, 6.0)),
            turn: 30.0,
            angle: 0.0,
            ..FlowStitch::default()
        };
        flow.add_guide(&[pt(0.0, 5.0), pt(10.0, 5.0)], 0.3).unwrap();
        let object = Object::new(square(0.0, 10.0), Stitch::Flow(flow), NAVY);
        let of = |object: &Object| match &object.stitch {
            Stitch::Flow(flow) => flow.clone(),
            other => panic!("{other:?}"),
        };
        let near = |a: Point, b: Point| a.distance(b) < 1e-9;
        // Moved: the point and the line with it.
        let mut moved = object.clone();
        moved.transform(Transform::translate(pt(20.0, -3.0)));
        let now = of(&moved);
        assert!(near(now.centre.unwrap(), pt(24.0, 3.0)));
        assert_eq!(now.guide_points(0), [pt(20.0, 2.0), pt(30.0, 2.0)]);
        assert_eq!((now.angle, now.turn), (0.0, 30.0));
        // A quarter turn about the shape's middle: the angle, the line
        // and the point go round with it.
        let mut turned = object.clone();
        turned.transform(Transform::rotate(std::f64::consts::FRAC_PI_2).about(pt(5.0, 5.0)));
        let now = of(&turned);
        assert!((now.angle - 90.0).abs() < 1e-9, "{}", now.angle);
        assert!(near(now.centre.unwrap(), pt(4.0, 4.0)), "{:?}", now.centre);
        let line = now.guide_points(0);
        assert!(near(line[0], pt(5.0, 0.0)) && near(line[1], pt(5.0, 10.0)), "{line:?}");
        assert_eq!(now.turn, 30.0);
        // Turned over: what was turned to one hand is to the other.
        let mut over = object.clone();
        over.transform(Transform::scale(-1.0, 1.0).about(pt(5.0, 5.0)));
        let now = of(&over);
        assert_eq!(now.turn, -30.0);
        assert!(near(now.centre.unwrap(), pt(6.0, 6.0)));
        assert_eq!(now.guide_points(0), [pt(10.0, 5.0), pt(0.0, 5.0)]);
    }
}
