//! Checks: what's likely to go wrong when a design is sewn, found before
//! it is.
//!
//! A check never changes anything. Each problem found is an [`Issue`]:
//! what kind it is (for the app to word in the user's language), how
//! serious, and where.

use crate::geom::{Area, Point, Rect, polyline};
use crate::model::{Color, Design, ObjectId, SatinColumn, Stitch};
use crate::plan::{StitchPlan, satin_rails};
use crate::stitch::Layer;
use crate::stitch::columns::columns;
use std::collections::HashMap;

/// How much an issue matters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// It can't be sewn as it is.
    Error,
    /// It can be sewn, and is likely to come out badly.
    Warning,
    /// Worth knowing.
    Note,
}

/// What an issue is. The numbers are millimetres.
#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    /// The design is bigger than the hoop: its size, and the hoop's.
    TooBigForHoop {
        width: f64,
        height: f64,
        hoop_width: f64,
        hoop_height: f64,
    },
    /// The design would fit the hoop, but reaches past its edge where it is.
    OutsideHoop,
    /// A stitch longer than machines sew: they'd break it up or refuse it.
    LongStitch { length: f64 },
    /// A length of thread too short to hold: it's likely to pull out.
    ShortRun { stitches: usize, length: f64 },
    /// More thread in one place than the cloth takes: it puckers, and
    /// needles break.
    Dense { thread_per_mm2: f64 },
    /// A satin too narrow to sew cleanly: a running stitch does better.
    NarrowSatin { width: f64 },
    /// A satin too wide for stitches that aren't split: they'd snag.
    WideSatin { width: f64 },
    /// A fill too small to hold a row of stitches.
    TinyFill { size: f64 },
    /// More threads than a machine file can name.
    TooManyThreads { threads: usize },
    /// The design sits away from the middle of the hoop, by so much.
    OffCenter { by: f64 },
    /// Lettering too small to read once it's sewn: how tall its
    /// capitals are.
    SmallLettering { height: f64 },
    /// A fill of a shape so narrow (at its widest, so much) that satin
    /// along it would sew cleaner.
    NarrowFill { width: f64 },
    /// A sliver of cloth, so wide, left showing between this fill and
    /// one sewn before it.
    Gap { width: f64 },
    /// So much of the object's thread is sewn across the open, on bare
    /// cloth or on another thread's stitches, where nothing sewn after
    /// covers it.
    TravelShows { length: f64 },
    /// So many needle holes in a row in all but the same place: the
    /// cloth is cut there, and the thread knots.
    Knot { stitches: usize },
    /// A motif so small its figure can't be made out in stitches.
    SmallMotif { size: f64 },
    /// Stitches shorter than the design's shortest, which a machine
    /// that drops short stitches would drop: how many, and the shortest.
    ShortStitch { stitches: usize, shortest: f64 },
    /// So many stitches one after another that average so little: so
    /// little thread moves with each that it frays at the needle and
    /// breaks.
    TinyStitches { stitches: usize, mean: f64 },
    /// A fill wholly under fills sewn after it: none of it shows.
    Covered,
    /// A shape to be filled with yarn, or a part of it, too small to
    /// hold a line of it: that much isn't sewn.
    NoRoomForYarn,
    /// Something the planner couldn't do as asked, in its words.
    Planner(String),
}

impl Problem {
    /// Which kind of problem it is, in a word that stays the same
    /// whatever was measured of it: what a design keeps of one it's
    /// not to be told of again ([`crate::model::Design::ignore_issue`]).
    pub fn kind(&self) -> &'static str {
        match self {
            Problem::TooBigForHoop { .. } => "too_big_for_hoop",
            Problem::OutsideHoop => "outside_hoop",
            Problem::LongStitch { .. } => "long_stitch",
            Problem::ShortRun { .. } => "short_run",
            Problem::Dense { .. } => "dense",
            Problem::NarrowSatin { .. } => "narrow_satin",
            Problem::WideSatin { .. } => "wide_satin",
            Problem::TinyFill { .. } => "tiny_fill",
            Problem::TooManyThreads { .. } => "too_many_threads",
            Problem::OffCenter { .. } => "off_center",
            Problem::SmallLettering { .. } => "small_lettering",
            Problem::NarrowFill { .. } => "narrow_fill",
            Problem::Gap { .. } => "gap",
            Problem::TravelShows { .. } => "travel_shows",
            Problem::Knot { .. } => "knot",
            Problem::SmallMotif { .. } => "small_motif",
            Problem::ShortStitch { .. } => "short_stitch",
            Problem::TinyStitches { .. } => "tiny_stitches",
            Problem::Covered => "covered",
            Problem::NoRoomForYarn => "no_room_for_yarn",
            Problem::Planner(_) => "planner",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub severity: Severity,
    pub problem: Problem,
    /// The object it's about, when it's about one.
    pub object: Option<ObjectId>,
    /// Where on the cloth, when it's somewhere.
    pub at: Option<Point>,
}

/// The longest stitch machines sew, mm.
pub const LONGEST_STITCH: f64 = 12.1;
/// A run with fewer stitches than this, or shorter than
/// [`SHORT_RUN_LENGTH`], may not hold.
pub const SHORT_RUN_STITCHES: usize = 4;
pub const SHORT_RUN_LENGTH: f64 = 2.0;
/// Thread per square millimetre past which stitching is too dense.
pub const DENSE: f64 = 20.0;
/// A satin wider than this needs its stitches split.
pub const WIDEST_SATIN: f64 = 7.0;
/// A fill smaller than this across can't hold a row.
pub const SMALLEST_FILL: f64 = 1.5;
/// The most threads a Brother file names.
pub const MOST_THREADS: usize = 256;
/// A design's middle further than this from the hoop's, as a share of
/// the hoop's shorter side, is off center.
pub const OFF_CENTER: f64 = 0.1;
/// Capitals shorter than this don't read once sewn.
pub const SMALLEST_LETTERS: f64 = 4.0;
/// How tall a font's capitals are, in sizes, near enough.
pub(crate) const CAPITALS: f64 = 0.7;
/// A shape narrower than this is better sewn as satin than filled.
pub const NARROW_FILL: f64 = 2.5;
/// Two fills nearer than this, and not touching, leave a sliver of
/// cloth between them; and how far they run side by side before it's
/// worth saying.
pub const GAP: f64 = 1.0;
const GAP_ALONG: f64 = 3.0;
/// (Nearer than this they touch, as near as drawing goes.)
const TOUCHING: f64 = 0.1;
/// The least of an object's thread sewn in the open that's worth saying.
pub const TRAVEL_SEEN: f64 = 2.0;
/// How many stitches over the same square millimetre hide a thread
/// there: sewn later in any thread, or whenever in its own.
const COVERS: u32 = 2;
/// So many needle holes or more within [`KNOT_WITHIN`] of each other,
/// one after the other, are a knot.
pub const KNOT_STITCHES: usize = 8;
pub const KNOT_WITHIN: f64 = 0.2;
/// A motif smaller than this can't be made out.
pub const SMALLEST_MOTIF: f64 = 1.5;
/// So many stitches or more in a row that average under [`TINY`] fray
/// the thread. (The short stitches every design has, at the ends of a
/// fill's rows and in a narrow satin's tip, are longer than that, and
/// one short stitch among long ones is nothing.)
pub const TINY_STITCHES: usize = 10;
pub const TINY: f64 = 0.3;
/// A fill with less than this share of it left showing by the fills
/// sewn after it is covered.
pub const COVERED: f64 = 0.02;

/// Everything found wrong with a design and its plan, the most serious
/// first.
pub fn check(design: &Design, plan: &StitchPlan) -> Vec<Issue> {
    let mut issues = Vec::new();
    hoop(design, plan, &mut issues);
    stitches(design, plan, &mut issues);
    density(plan, &mut issues);
    objects(design, &mut issues);
    covered(design, plan, &mut issues);
    gaps(design, &mut issues);
    travel(design, plan, &mut issues);
    let threads = plan.blocks.len();
    if threads > MOST_THREADS {
        issues.push(Issue {
            severity: Severity::Warning,
            problem: Problem::TooManyThreads { threads },
            object: None,
            at: None,
        });
    }
    let mut sewn = None;
    for note in &plan.notes {
        // Yarn that doesn't fit: worth knowing where the rest of the
        // shape is sewn, and more than that where nothing is.
        let (severity, problem) = if note.message == crate::stitch::couching::NO_ROOM {
            let sewn = sewn.get_or_insert_with(|| plan.object_stitches());
            match sewn.get(&note.object) {
                Some(1..) => (Severity::Note, Problem::NoRoomForYarn),
                _ => (Severity::Warning, Problem::NoRoomForYarn),
            }
        } else {
            (Severity::Note, Problem::Planner(note.message.clone()))
        };
        issues.push(Issue {
            severity,
            problem,
            object: Some(note.object),
            at: None,
        });
    }
    issues.sort_by_key(|i| i.severity);
    issues
}

fn hoop(design: &Design, plan: &StitchPlan, issues: &mut Vec<Issue>) {
    let bounds = plan.bounds();
    if bounds.is_empty() {
        return;
    }
    let hoop = design.hoop;
    // A hair's allowance: a design drawn to the hoop's edge fits it.
    const SLACK: f64 = 0.05;
    if bounds.width() > hoop.width + SLACK || bounds.height() > hoop.height + SLACK {
        issues.push(Issue {
            severity: Severity::Error,
            problem: Problem::TooBigForHoop {
                width: bounds.width(),
                height: bounds.height(),
                hoop_width: hoop.width,
                hoop_height: hoop.height,
            },
            object: None,
            at: None,
        });
    } else if !hoop.rect().inflated(SLACK).contains_rect(&bounds) {
        issues.push(Issue {
            severity: Severity::Warning,
            problem: Problem::OutsideHoop,
            object: None,
            at: Some(bounds.center()),
        });
    } else if bounds.center().length() > OFF_CENTER * hoop.width.min(hoop.height) {
        // (The middle of the hoop is where everything's measured from.)
        issues.push(Issue {
            severity: Severity::Note,
            problem: Problem::OffCenter {
                by: bounds.center().length(),
            },
            object: None,
            at: Some(bounds.center()),
        });
    }
}

fn stitches(design: &Design, plan: &StitchPlan, issues: &mut Vec<Issue>) {
    // One issue an object, at its worst stitch: not one a stitch.
    let mut longest: HashMap<ObjectId, (f64, Point)> = HashMap::new();
    let mut knots: HashMap<ObjectId, (usize, Point)> = HashMap::new();
    // (How many, the shortest, and where that is.)
    let mut short: HashMap<ObjectId, (usize, f64, Point)> = HashMap::new();
    // (The longest stretch: its stitches, what they average, its middle.)
    let mut tiny: HashMap<ObjectId, (usize, f64, Point)> = HashMap::new();
    // (A hair under the shortest: one that's exactly it is fine.)
    let shortest = design.settings.min_stitch - 1e-6;
    for run in plan.runs() {
        // Tiny stitches one after another: each stretch once, as far as
        // it goes on. (`upto[k]`: the length of the stitches before
        // stitch `k`.)
        let mut upto = Vec::with_capacity(run.points.len());
        upto.push(0.0);
        for w in run.points.windows(2) {
            upto.push(upto[upto.len() - 1] + w[0].distance(w[1]));
        }
        let count = upto.len() - 1;
        let tiny_from =
            |k: usize| k + TINY_STITCHES <= count && upto[k + TINY_STITCHES] - upto[k] < TINY * TINY_STITCHES as f64;
        let mut k = 0;
        while k + TINY_STITCHES <= count {
            if !tiny_from(k) {
                k += 1;
                continue;
            }
            let mut last = k;
            while tiny_from(last + 1) {
                last += 1;
            }
            let end = last + TINY_STITCHES;
            let (stitches, middle) = (end - k, (k + end) / 2);
            if let Some(span) = run.span_at(middle) {
                let worst = tiny.entry(span.object).or_insert((0, 0.0, run.points[middle]));
                if stitches > worst.0 {
                    *worst = (stitches, (upto[end] - upto[k]) / stitches as f64, run.points[middle]);
                }
            }
            k = end;
        }
        // Needle holes in a row that are all near the first of them.
        let mut from = 0;
        while from < run.points.len() {
            let mut to = from + 1;
            while to < run.points.len() && run.points[to].distance(run.points[from]) <= KNOT_WITHIN {
                to += 1;
            }
            if to - from >= KNOT_STITCHES
                && let Some(span) = run.span_at(from)
            {
                let worst = knots.entry(span.object).or_insert((0, run.points[from]));
                if to - from > worst.0 {
                    *worst = (to - from, run.points[from]);
                }
            }
            from = to.max(from + 1);
        }
        for (i, w) in run.points.windows(2).enumerate() {
            let length = w[0].distance(w[1]);
            if length > LONGEST_STITCH
                && let Some(span) = run.span_at(i + 1)
            {
                let worst = longest.entry(span.object).or_insert((0.0, w[0]));
                if length > worst.0 {
                    *worst = (length, w[0].midpoint(w[1]));
                }
            }
            if length < shortest
                && let Some(span) = run.span_at(i + 1)
            {
                let worst = short.entry(span.object).or_insert((0, f64::MAX, w[1]));
                worst.0 += 1;
                if length < worst.1 {
                    (worst.1, worst.2) = (length, w[1]);
                }
            }
        }
        let length = run.length();
        let count = run.points.len().saturating_sub(1);
        if count < SHORT_RUN_STITCHES || length < SHORT_RUN_LENGTH {
            issues.push(Issue {
                severity: Severity::Warning,
                problem: Problem::ShortRun {
                    stitches: count,
                    length,
                },
                object: run.spans.first().map(|s| s.object),
                at: run.points.first().copied(),
            });
        }
    }
    let mut longest: Vec<_> = longest.into_iter().collect();
    longest.sort_by_key(|(id, _)| *id);
    for (object, (length, at)) in longest {
        issues.push(Issue {
            severity: Severity::Warning,
            problem: Problem::LongStitch { length },
            object: Some(object),
            at: Some(at),
        });
    }
    let mut knots: Vec<_> = knots.into_iter().collect();
    knots.sort_by_key(|(id, _)| *id);
    for (object, (stitches, at)) in knots {
        issues.push(Issue {
            severity: Severity::Warning,
            problem: Problem::Knot { stitches },
            object: Some(object),
            at: Some(at),
        });
    }
    let mut short: Vec<_> = short.into_iter().collect();
    short.sort_by_key(|(id, _)| *id);
    for (object, (stitches, shortest, at)) in short {
        issues.push(Issue {
            severity: Severity::Warning,
            problem: Problem::ShortStitch { stitches, shortest },
            object: Some(object),
            at: Some(at),
        });
    }
    let mut tiny: Vec<_> = tiny.into_iter().collect();
    tiny.sort_by_key(|(id, _)| *id);
    for (object, (stitches, mean, at)) in tiny {
        issues.push(Issue {
            severity: Severity::Warning,
            problem: Problem::TinyStitches { stitches, mean },
            object: Some(object),
            at: Some(at),
        });
    }
}

/// How much thread lies on the cloth, square by square: for a picture of
/// where a design is heavy.
#[derive(Clone, Debug, PartialEq)]
pub struct DensityMap {
    /// The corner of the first square (its least x and y).
    pub origin: Point,
    /// How long a square's side is, mm.
    pub side: f64,
    /// How many squares across, and down.
    pub columns: usize,
    pub rows: usize,
    /// Thread to the square millimetre at each square, mm, row after
    /// row from the origin: of a square a millimetre across, all the
    /// thread in it; of a smaller one, all the thread in the square
    /// millimetre round its middle.
    pub thread: Vec<f64>,
}

impl DensityMap {
    /// The thread at the square `p` is in: none, off the map.
    pub fn at(&self, p: Point) -> f64 {
        let (x, y) = (
            ((p.x - self.origin.x) / self.side).floor(),
            ((p.y - self.origin.y) / self.side).floor(),
        );
        if x < 0.0 || y < 0.0 || x >= self.columns as f64 || y >= self.rows as f64 {
            return 0.0;
        }
        self.thread[y as usize * self.columns + x as usize]
    }

    /// The thread at `p`, smoothed between the middles of the squares
    /// round it: for a picture with more points to it than the map has
    /// squares.
    pub fn smoothed(&self, p: Point) -> f64 {
        let (x, y) = (
            (p.x - self.origin.x) / self.side - 0.5,
            (p.y - self.origin.y) / self.side - 0.5,
        );
        let (left, top) = (x.floor(), y.floor());
        let (across, down) = (x - left, y - top);
        let square = |column: f64, row: f64| {
            if column < 0.0 || row < 0.0 || column >= self.columns as f64 || row >= self.rows as f64 {
                return 0.0;
            }
            self.thread[row as usize * self.columns + column as usize]
        };
        let over = square(left, top) * (1.0 - across) + square(left + 1.0, top) * across;
        let under = square(left, top + 1.0) * (1.0 - across) + square(left + 1.0, top + 1.0) * across;
        over * (1.0 - down) + under * down
    }

    /// The heaviest square: its middle, and the thread there.
    pub fn heaviest(&self) -> Option<(Point, f64)> {
        let (k, &thread) = (self.thread.iter().enumerate()).max_by(|a, b| a.1.total_cmp(b.1).then(b.0.cmp(&a.0)))?;
        let (x, y) = ((k % self.columns) as f64, (k / self.columns) as f64);
        let middle = Point::new((x + 0.5) * self.side, (y + 0.5) * self.side);
        Some((self.origin + middle, thread))
    }
}

/// The side of a fine map's squares, mm: a quarter of a millimetre.
pub const FINE: f64 = 0.25;
/// The widest and the tallest a map of the thread is, mm: wider than
/// any hoop. A plan that reaches further (a stitch gone astray far from
/// the rest, which would have the map as big as the way to it) is
/// mapped this far across, round where its stitches are.
pub const WIDEST_MAP: f64 = 600.0;

/// What of a plan is mapped: all its stitches reach, or, where that's
/// further across than [`WIDEST_MAP`], that far round the place half
/// its needle points are either side of.
fn mapped(plan: &StitchPlan) -> Rect {
    let bounds = plan.bounds();
    if bounds.is_empty() {
        return bounds;
    }
    let along = |least: f64, most: f64, of: fn(&Point) -> f64| {
        if most - least <= WIDEST_MAP {
            return (least, most);
        }
        let mut all: Vec<f64> = (plan.runs())
            .flat_map(|run| run.points.iter().map(of))
            .filter(|at| at.is_finite())
            .collect();
        let half = all.len() / 2;
        let (_, middle, _) = all.select_nth_unstable_by(half, f64::total_cmp);
        let from = (*middle - WIDEST_MAP / 2.0).clamp(least, most - WIDEST_MAP);
        (from, from + WIDEST_MAP)
    };
    let (left, right) = along(bounds.min.x, bounds.max.x, |p| p.x);
    let (top, bottom) = along(bounds.min.y, bounds.max.y, |p| p.y);
    Rect::new(Point::new(left, top), Point::new(right, bottom))
}

/// The thread a plan lays in each square of cloth `side` across, mm (the
/// thread itself, not yet to the square millimetre), from a corner on
/// whole millimetres.
fn gathered(plan: &StitchPlan, side: f64) -> DensityMap {
    let bounds = mapped(plan);
    if bounds.is_empty() {
        return DensityMap {
            origin: Point::ZERO,
            side,
            columns: 0,
            rows: 0,
            thread: Vec::new(),
        };
    }
    let origin = Point::new(bounds.min.x.floor(), bounds.min.y.floor());
    let columns = ((bounds.max.x - origin.x) / side).floor() as usize + 1;
    let rows = ((bounds.max.y - origin.y) / side).floor() as usize + 1;
    let mut thread = vec![0.0; columns * rows];
    let piece = (side / 2.0).min(0.5);
    for run in plan.runs() {
        for w in run.points.windows(2) {
            let length = w[0].distance(w[1]);
            let pieces = (length / piece).ceil().max(1.0) as usize;
            for k in 0..pieces {
                let p = w[0].lerp(w[1], (k as f64 + 0.5) / pieces as f64);
                // (Thread past what's mapped isn't in any square of it.)
                if !bounds.contains(p) {
                    continue;
                }
                let (x, y) = (
                    ((p.x - origin.x) / side).floor() as usize,
                    ((p.y - origin.y) / side).floor() as usize,
                );
                thread[y.min(rows - 1) * columns + x.min(columns - 1)] += length / pieces as f64;
            }
        }
    }
    DensityMap {
        origin,
        side,
        columns,
        rows,
        thread,
    }
}

/// The thread a plan lays on each square millimetre of cloth, the
/// squares on whole millimetres.
pub fn density_map(plan: &StitchPlan) -> DensityMap {
    gathered(plan, 1.0)
}

/// The same, finer: in squares [`FINE`] across, each with the thread
/// there is in the square millimetre round its middle. So it's measured
/// as the coarse map is, a square millimetre at a time, but at four
/// times as many places each way: the heaviest square millimetre is
/// found wherever it lies, not only where the whole millimetres fall.
pub fn density_map_fine(plan: &StitchPlan) -> DensityMap {
    let small = gathered(plan, FINE);
    if small.thread.is_empty() {
        return small;
    }
    // (A square millimetre is so many small squares each way.)
    let wide = (1.0 / FINE).round() as usize;
    let (columns, rows) = (small.columns + wide - 1, small.rows + wide - 1);
    // Along each row, the thread in every stretch a millimetre long:
    // the one that ends at small square `x`, for each place there is.
    let mut along = vec![0.0; columns * small.rows];
    for y in 0..small.rows {
        let mut sum = 0.0;
        for x in 0..columns {
            if x < small.columns {
                sum += small.thread[y * small.columns + x];
            }
            if x >= wide {
                sum -= small.thread[y * small.columns + x - wide];
            }
            along[y * columns + x] = sum;
        }
    }
    // And down each column of those, the same.
    let mut thread = vec![0.0; columns * rows];
    for x in 0..columns {
        let mut sum = 0.0;
        for y in 0..rows {
            if y < small.rows {
                sum += along[y * columns + x];
            }
            if y >= wide {
                sum -= along[(y - wide) * columns + x];
            }
            // (What's left of taking away as much as was added: never
            // less than nothing.)
            thread[y * columns + x] = f64::max(sum, 0.0);
        }
    }
    // The square millimetre that ends at small square `x` has its
    // middle half a millimetre before that square's far side: the
    // square of the map it's the thread of is round that middle.
    let before = (wide as f64 - 1.0) / 2.0 * FINE;
    DensityMap {
        origin: small.origin - Point::new(before, before),
        side: FINE,
        columns,
        rows,
        thread,
    }
}

/// The color a map of the thread shows each amount in, mm to the square
/// millimetre: one warm hue that only gets darker, from none to
/// [`DENSE`], so more thread always reads as more.
pub const DENSITY_RAMP: [(f64, Color); 5] = [
    (0.0, Color::rgb(0xFE, 0xF0, 0xD9)),
    (DENSE * 0.25, Color::rgb(0xFD, 0xCC, 0x8A)),
    (DENSE * 0.5, Color::rgb(0xFC, 0x8D, 0x59)),
    (DENSE * 0.75, Color::rgb(0xE3, 0x4A, 0x33)),
    (DENSE, Color::rgb(0xB3, 0x00, 0x00)),
];

/// The color of this much thread to the square millimetre on that
/// ramp: between two of its amounts, a color between theirs; past too
/// dense, the darkest.
pub fn density_color(thread: f64) -> Color {
    let thread = thread.clamp(0.0, DENSE);
    let k = (DENSITY_RAMP.iter().rposition(|(from, _)| *from <= thread))
        .unwrap_or(0)
        .min(DENSITY_RAMP.len() - 2);
    let ((from, low), (to, high)) = (DENSITY_RAMP[k], DENSITY_RAMP[k + 1]);
    let along = (thread - from) / (to - from);
    let mix = |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * along).round() as u8;
    Color::rgb(mix(low.r, high.r), mix(low.g, high.g), mix(low.b, high.b))
}

/// The object with the most thread in the square millimetre round `at`:
/// whose a heavy place is.
pub fn densest_object(plan: &StitchPlan, at: Point) -> Option<ObjectId> {
    let inside = |p: Point| (p.x - at.x).abs() <= 0.5 && (p.y - at.y).abs() <= 0.5;
    let mut theirs: HashMap<ObjectId, f64> = HashMap::new();
    const PIECE: f64 = 0.5;
    for run in plan.runs() {
        for (i, w) in run.points.windows(2).enumerate() {
            if !inside(w[0]) && !inside(w[1]) && w[0].distance(w[1]) < PIECE {
                continue;
            }
            let Some(span) = run.span_at(i + 1) else { continue };
            let length = w[0].distance(w[1]);
            let pieces = (length / PIECE).ceil().max(1.0) as usize;
            let within = (0..pieces)
                .filter(|&k| inside(w[0].lerp(w[1], (k as f64 + 0.5) / pieces as f64)))
                .count();
            if within > 0 {
                *theirs.entry(span.object).or_insert(0.0) += length * within as f64 / pieces as f64;
            }
        }
    }
    (theirs.into_iter())
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
        .map(|(id, _)| id)
}

fn density(plan: &StitchPlan, issues: &mut Vec<Issue>) {
    // The worst place says it all: a dense area is hundreds of squares.
    // (The heaviest square millimetre wherever it lies: the fine map's.)
    if let Some((at, thread)) = density_map_fine(plan).heaviest()
        && thread > DENSE
    {
        issues.push(Issue {
            severity: Severity::Note,
            problem: Problem::Dense { thread_per_mm2: thread },
            // Whose it is: the object with the most thread there.
            object: densest_object(plan, at),
            at: Some(at),
        });
    }
}

/// Fills that none of shows: all of each is under fills sewn after it.
/// (Not one the planner left out for that, and says so itself.)
fn covered(design: &Design, plan: &StitchPlan, issues: &mut Vec<Issue>) {
    let fills: Vec<(ObjectId, Area, Rect)> = (crate::plan::order::sewn(design).into_iter())
        .filter(|object| matches!(object.stitch, Stitch::Fill(_)))
        .map(|object| {
            let area = object.area();
            let bounds = area.bounds();
            (object.id, area, bounds)
        })
        .collect();
    for (j, (id, area, bounds)) in fills.iter().enumerate() {
        let whole = area.area();
        if whole <= 0.0 || plan.notes.iter().any(|note| note.object == *id) {
            continue;
        }
        // What's left of it to see, once each fill after it is sewn.
        let mut left: Option<Area> = None;
        for (_, over, others) in &fills[j + 1..] {
            if !others.intersects(bounds) {
                continue;
            }
            let rest = left.as_ref().unwrap_or(area).difference(over);
            let gone = rest.is_empty();
            left = Some(rest);
            if gone {
                break;
            }
        }
        if left.is_some_and(|left| left.area() < COVERED * whole) {
            issues.push(Issue {
                severity: Severity::Note,
                problem: Problem::Covered,
                object: Some(*id),
                at: Some(bounds.center()),
            });
        }
    }
}

/// Fills that run side by side with a sliver of cloth between them.
fn gaps(design: &Design, issues: &mut Vec<Issue>) {
    let fills: Vec<(ObjectId, Area, Rect)> = (crate::plan::order::sewn(design).into_iter())
        .filter(|object| matches!(object.stitch, Stitch::Fill(_)))
        .map(|object| {
            let area = object.area();
            let bounds = area.bounds();
            (object.id, area, bounds)
        })
        .collect();
    for (j, (id, area, bounds)) in fills.iter().enumerate() {
        // The widest sliver it leaves beside any fill before it.
        let mut worst: Option<(f64, Point)> = None;
        for (_, other, others) in &fills[..j] {
            if !others.inflated(GAP).intersects(bounds) {
                continue;
            }
            let rings: Vec<Vec<Point>> = other.rings().map(|ring| polyline::closed(ring)).collect();
            // Along this one's outline: how far off the other's is,
            // wherever that's near and this isn't over it, and the cloth
            // between the two shows: a sliver that this fill reaches
            // over itself (its edge just past the other's), or that
            // another fill covers, before or after, isn't one.
            let (mut along, mut total, mut at) = (0.0, 0.0, None);
            for ring in area.rings() {
                for p in polyline::resample(&polyline::closed(ring), GAP / 2.0) {
                    if !others.inflated(GAP).contains(p) || other.contains(p) {
                        continue;
                    }
                    let Some(near) = (rings.iter())
                        .filter_map(|ring| polyline::nearest(ring, p))
                        .min_by(|a, b| a.distance.total_cmp(&b.distance))
                    else {
                        continue;
                    };
                    let off = near.distance;
                    let between = p.midpoint(near.point);
                    let covered =
                        (fills.iter()).any(|(_, fill, bounds)| bounds.contains(between) && fill.contains(between));
                    if off > TOUCHING && off < GAP && !covered {
                        along += GAP / 2.0;
                        total += off;
                        at.get_or_insert(p);
                    }
                }
            }
            if along >= GAP_ALONG
                && let Some(at) = at
            {
                let width = total / (along / (GAP / 2.0));
                if worst.is_none_or(|(widest, _)| width > widest) {
                    worst = Some((width, at));
                }
            }
        }
        if let Some((width, at)) = worst {
            issues.push(Issue {
                severity: Severity::Warning,
                problem: Problem::Gap { width },
                object: Some(*id),
                at: Some(at),
            });
        }
    }
}

/// Thread sewn from place to place that nothing sewn after it covers.
/// Where the design asks that thread be sewn over a fill that's there
/// already ([`crate::model::Settings::sew_over_fill`]), thread sewn so
/// from one piece of an object to the next was asked for, and isn't
/// said.
fn travel(design: &Design, plan: &StitchPlan, issues: &mut Vec<Issue>) {
    let bounds = plan.bounds();
    if bounds.is_empty() {
        return;
    }
    let origin = Point::new(bounds.min.x.floor(), bounds.min.y.floor());
    let columns = (bounds.max.x - origin.x).floor() as usize + 1;
    let rows = (bounds.max.y - origin.y).floor() as usize + 1;
    let square = |p: Point| {
        let (x, y) = (
            (p.x - origin.x).floor().max(0.0) as usize,
            (p.y - origin.y).floor().max(0.0) as usize,
        );
        y.min(rows - 1) * columns + x.min(columns - 1)
    };
    const PIECE: f64 = 0.5;
    // The squares a stitch meant to be seen lies on (once a square,
    // however much of the stitch is in it).
    let squares = |from: Point, to: Point| {
        let pieces = (from.distance(to) / PIECE).ceil().max(1.0) as usize;
        let mut squares: Vec<usize> = (0..pieces)
            .map(|k| square(from.lerp(to, (k as f64 + 0.5) / pieces as f64)))
            .collect();
        squares.dedup();
        squares
    };
    // A place is covered where the square it's in is, or one beside it:
    // thread sewn along a shape's edge is under the ends of its rows.
    let beside = [(0.0, 0.0), (PIECE, 0.0), (-PIECE, 0.0), (0.0, PIECE), (0.0, -PIECE)];
    let covered =
        |count: &[u32], p: Point| (beside.iter()).any(|&(x, y)| count[square(Point::new(p.x + x, p.y + y))] >= COVERS);
    // All that's sewn to be seen in each thread: thread lying on its
    // own colour doesn't show.
    let mut own: HashMap<Color, Vec<u32>> = HashMap::new();
    for block in &plan.blocks {
        let count = own.entry(block.color).or_insert_with(|| vec![0; columns * rows]);
        for run in &block.runs {
            for i in 1..run.points.len() {
                if run.span_at(i).is_some_and(|span| span.layer == Layer::Top) {
                    for k in squares(run.points[i - 1], run.points[i]) {
                        count[k] += 1;
                    }
                }
            }
        }
    }
    // All that's sewn to be seen in any thread, where thread sewn over
    // what's there already was asked for.
    let over_fill = design.settings.sew_over_fill;
    let mut all = vec![0u32; if over_fill { columns * rows } else { 0 }];
    for count in own.values().filter(|_| over_fill) {
        for (k, sewn) in count.iter().enumerate() {
            all[k] += sewn;
        }
    }
    // From the last stitch back to the first: how many stitches meant
    // to be seen have been sewn over each square since.
    let mut over = vec![0u32; columns * rows];
    let mut seen: HashMap<ObjectId, (f64, Point)> = HashMap::new();
    for block in plan.blocks.iter().rev() {
        let own = &own[&block.color];
        for run in block.runs.iter().rev() {
            for i in (1..run.points.len()).rev() {
                let (from, to) = (run.points[i - 1], run.points[i]);
                let Some(span) = run.span_at(i) else { continue };
                match span.layer {
                    Layer::Top => {
                        for k in squares(from, to) {
                            over[k] += 1;
                        }
                    }
                    Layer::Travel => {
                        let length = from.distance(to);
                        let pieces = (length / PIECE).ceil().max(1.0) as usize;
                        // Sewn from one piece of its object to the next
                        // (what's sewn before it in its run is its
                        // own): over stitches there before it, it's as
                        // was asked.
                        let within = over_fill
                            && (run.spans.partition_point(|s| s.start <= i).checked_sub(2))
                                .is_some_and(|before| run.spans[before].object == span.object);
                        let asked = |p: Point| {
                            within
                                && (beside.iter()).any(|&(x, y)| {
                                    let k = square(Point::new(p.x + x, p.y + y));
                                    all[k] - over[k] >= COVERS
                                })
                        };
                        let open = (0..pieces)
                            .map(|k| from.lerp(to, (k as f64 + 0.5) / pieces as f64))
                            .filter(|&p| !covered(&over, p) && !covered(own, p) && !asked(p))
                            .count();
                        if open > 0 {
                            let shows = seen.entry(span.object).or_insert((0.0, from.midpoint(to)));
                            shows.0 += length * open as f64 / pieces as f64;
                        }
                    }
                    Layer::Underlay => {}
                }
            }
        }
    }
    let mut seen: Vec<_> = seen
        .into_iter()
        .filter(|(_, (length, _))| *length >= TRAVEL_SEEN)
        .collect();
    seen.sort_by_key(|(id, _)| *id);
    for (object, (length, at)) in seen {
        issues.push(Issue {
            severity: Severity::Note,
            problem: Problem::TravelShows { length },
            object: Some(object),
            at: Some(at),
        });
    }
}

fn objects(design: &Design, issues: &mut Vec<Issue>) {
    for object in design.sewn() {
        let mut warn = |problem: Problem| {
            issues.push(Issue {
                severity: Severity::Warning,
                problem,
                object: Some(object.id),
                at: Some(object.bounds().center()),
            });
        };
        match &object.stitch {
            Stitch::Satin(s) => {
                // Each column's width: the narrowest and the widest are
                // the ones that may be in trouble.
                let widths: Vec<f64> = match s.column {
                    SatinColumn::Centerline => vec![s.width],
                    SatinColumn::Rails | SatinColumn::Auto => satin_rails(object, s)
                        .map(|rails| rails.iter().map(|r| r.mean_width()).collect())
                        .unwrap_or_default(),
                };
                let narrowest = widths.iter().copied().fold(f64::MAX, f64::min);
                let widest = widths.iter().copied().fold(0.0, f64::max);
                if !widths.is_empty() && narrowest > 0.0 && narrowest < design.settings.narrow_satin {
                    warn(Problem::NarrowSatin { width: narrowest });
                } else if widest > WIDEST_SATIN && s.split == Some(0.0) {
                    warn(Problem::WideSatin { width: widest });
                }
            }
            Stitch::Fill(fill) => {
                let bounds: Rect = object.bounds();
                let size = bounds.width().min(bounds.height());
                if !bounds.is_empty() && size < SMALLEST_FILL {
                    warn(Problem::TinyFill { size });
                } else if !fill.turning && object.lettering.is_none() {
                    // All of it strokes, and none of them wide.
                    let found = columns(&object.area());
                    if !found.rails.is_empty() && found.widest < NARROW_FILL {
                        warn(Problem::NarrowFill { width: found.widest });
                    }
                }
            }
            Stitch::Motif(motif) => {
                if let Some(size) = motif.size.filter(|size| *size < SMALLEST_MOTIF) {
                    warn(Problem::SmallMotif { size });
                }
            }
            _ => {}
        }
        if let Some(lettering) = &object.lettering {
            let height = lettering.size * lettering.stretch.1.abs() * lettering.placement.mean_scale() * CAPITALS;
            if height < SMALLEST_LETTERS {
                warn(Problem::SmallLettering { height });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, pt};
    use crate::model::{Color, FillStitch, Hoop, Object, RunStitch, SatinStitch};
    use crate::plan::plan;
    use crate::stitch::Layer;

    fn problems(d: &Design) -> Vec<Problem> {
        check(d, &plan(d)).into_iter().map(|i| i.problem).collect()
    }

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Path {
        Path::rect(Rect::new(pt(x, y), pt(x + w, y + h)))
    }

    #[test]
    fn a_sound_design_has_nothing_to_say() {
        let mut d = Design::new("t");
        d.add(Object::new(
            rect(-20.0, -10.0, 40.0, 20.0),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        d.add(Object::new(
            Path::line(pt(-20.0, 15.0), pt(20.0, 15.0)),
            Stitch::Satin(SatinStitch::of_width(3.0)),
            Color::BLACK,
        ));
        assert_eq!(problems(&d), vec![]);
    }

    #[test]
    fn the_hoop_is_checked_for_size_and_for_place() {
        let mut d = Design::new("t");
        d.hoop = Hoop::new(100.0, 100.0);
        let id = d.add(Object::new(
            Path::line(pt(-60.0, 0.0), pt(60.0, 0.0)),
            Stitch::Run(RunStitch::default()),
            Color::BLACK,
        ));
        let issues = check(&d, &plan(&d));
        assert_eq!(issues[0].severity, Severity::Error);
        assert!(
            matches!(issues[0].problem, Problem::TooBigForHoop { width, hoop_width, .. } if width == 120.0 && hoop_width == 100.0)
        );
        // Small enough, but off to one side.
        d.object_mut(id).unwrap().path = Path::line(pt(10.0, 0.0), pt(60.0, 0.0));
        assert_eq!(problems(&d), vec![Problem::OutsideHoop]);
        // To the very edge is inside.
        d.object_mut(id).unwrap().path = Path::line(pt(-50.0, 0.0), pt(50.0, 0.0));
        assert_eq!(problems(&d), vec![]);
    }

    #[test]
    fn stitches_too_long_and_runs_too_short() {
        let mut d = Design::new("t");
        let long = d.add(Object::new(
            Path::line(pt(0.0, 0.0), pt(20.0, 0.0)),
            Stitch::Manual,
            Color::BLACK,
        ));
        let issues = check(&d, &plan(&d));
        assert!(
            issues.iter().any(
                |i| i.object == Some(long) && matches!(i.problem, Problem::LongStitch { length } if length == 20.0)
            )
        );
        assert!(
            issues
                .iter()
                .any(|i| matches!(i.problem, Problem::ShortRun { stitches: 1, .. }))
        );
    }

    #[test]
    fn satins_too_narrow_or_too_wide_and_fills_too_small() {
        let mut d = Design::new("t");
        let line = Path::line(pt(-20.0, 0.0), pt(20.0, 0.0));
        d.add(Object::new(
            line.clone(),
            Stitch::Satin(SatinStitch::of_width(0.6)),
            Color::BLACK,
        ));
        assert!(problems(&d).contains(&Problem::NarrowSatin { width: 0.6 }));
        let mut d = Design::new("t");
        d.add(Object::new(
            line.clone(),
            Stitch::Satin(SatinStitch {
                split: Some(0.0),
                ..SatinStitch::of_width(9.0)
            }),
            Color::BLACK,
        ));
        assert!(problems(&d).contains(&Problem::WideSatin { width: 9.0 }));
        // Split as it is unless told not to: nothing to say.
        let mut d = Design::new("t");
        d.add(Object::new(
            line,
            Stitch::Satin(SatinStitch::of_width(9.0)),
            Color::BLACK,
        ));
        assert_eq!(problems(&d), vec![]);
        let mut d = Design::new("t");
        d.add(Object::new(
            rect(0.0, 0.0, 10.0, 1.0),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        assert!(
            problems(&d)
                .iter()
                .any(|p| matches!(p, Problem::TinyFill { size } if *size == 1.0))
        );
    }

    #[test]
    fn fills_piled_on_each_other_are_dense() {
        let mut d = Design::new("t");
        d.settings.remove_overlaps = false;
        for _ in 0..4 {
            d.add(Object::new(
                rect(-10.0, -10.0, 20.0, 20.0),
                Stitch::Fill(FillStitch::default()),
                Color::BLACK,
            ));
        }
        assert!(
            problems(&d)
                .iter()
                .any(|p| matches!(p, Problem::Dense { thread_per_mm2 } if *thread_per_mm2 > 20.0))
        );
        // One fill alone is as dense as fills are meant to be.
        let mut d = Design::new("t");
        d.add(Object::new(
            rect(-10.0, -10.0, 20.0, 20.0),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        assert_eq!(problems(&d), vec![]);
    }

    #[test]
    fn a_design_off_to_one_side_and_letters_too_small_are_said() {
        use crate::model::Lettering;
        let mut d = Design::new("t");
        d.hoop = Hoop::new(100.0, 100.0);
        let id = d.add(Object::new(
            rect(-10.0, -10.0, 20.0, 20.0),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        // A little off the middle is nothing; a tenth of the hoop is.
        d.object_mut(id)
            .unwrap()
            .transform(crate::geom::Transform::translate(pt(6.0, 0.0)));
        assert_eq!(problems(&d), vec![]);
        d.object_mut(id)
            .unwrap()
            .transform(crate::geom::Transform::translate(pt(10.0, 0.0)));
        let issues = check(&d, &plan(&d));
        assert_eq!(issues.len(), 1);
        assert!(matches!(issues[0].problem, Problem::OffCenter { by } if (by - 16.0).abs() < 0.5));
        assert_eq!(issues[0].severity, Severity::Note);

        // Lettering with capitals under 4 mm; the same twice the size
        // is fine.
        let fonts = crate::text::testing::fonts();
        let small = |size: f64| {
            let mut d = Design::new("t");
            d.add(crate::text::object(Lettering::new("HI", "Graduate", size), &fonts, Color::BLACK).unwrap());
            problems(&d)
        };
        assert!(
            matches!(&small(4.0)[..], [.., Problem::SmallLettering { height }] if (*height - 2.8).abs() < 1e-9),
            "{:?}",
            small(4.0)
        );
        assert!(!small(10.0).iter().any(|p| matches!(p, Problem::SmallLettering { .. })));
    }

    #[test]
    fn a_narrow_fill_a_gap_and_a_small_motif_are_said() {
        use crate::model::MotifStitch;
        let fill = |path: Path| Object::new(path, Stitch::Fill(FillStitch::default()), Color::BLACK);
        // A stroke 2 mm wide, filled: satin would sew it cleaner. Sewn
        // with its rows turning, or wider, it's as it should be.
        let mut d = Design::new("t");
        let id = d.add(fill(rect(-15.0, -1.0, 30.0, 2.0)));
        assert!(matches!(&problems(&d)[..], [Problem::NarrowFill { width }] if (*width - 2.0).abs() < 0.2));
        d.object_mut(id).unwrap().path = rect(-15.0, -2.0, 30.0, 4.0);
        assert_eq!(problems(&d), vec![]);

        // Two fills side by side: touching, nothing; 0.6 mm apart, a
        // sliver of cloth shows; 3 mm apart, they're simply apart.
        let beside = |gap: f64| {
            let mut d = Design::new("t");
            d.add(fill(rect(-20.0, -10.0, 20.0, 20.0)));
            let second = d.add(fill(rect(gap, -10.0, 20.0, 20.0)));
            (check(&d, &plan(&d)), second)
        };
        assert!(beside(0.0).0.is_empty(), "{:?}", beside(0.0).0);
        assert!(beside(3.0).0.is_empty());
        assert_eq!(beside(0.6).0[0].problem.kind(), "gap");
        let (issues, second) = beside(0.6);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert!(matches!(issues[0].problem, Problem::Gap { width } if (width - 0.6).abs() < 0.05));
        assert_eq!(
            (issues[0].object, issues[0].severity),
            (Some(second), Severity::Warning)
        );
        assert!(issues[0].at.is_some_and(|at| at.x.abs() < 1.0));

        // No cloth between them, no sliver: a fill whose edge reaches
        // just past the one under it (a nose past its snout), a layer
        // on its own shadow set a little off, and two fills apart with
        // a third over the space between, sewn before them or after.
        let sewn = |paths: Vec<Path>| {
            let mut d = Design::new("t");
            for path in paths {
                d.add(fill(path));
            }
            check(&d, &plan(&d))
        };
        let past = sewn(vec![rect(-20.0, -10.0, 20.0, 20.0), rect(-10.0, -5.0, 10.5, 10.0)]);
        assert!(past.is_empty(), "{past:?}");
        let shadowed = sewn(vec![rect(-10.0, -10.0, 20.0, 20.0), rect(-10.7, -10.7, 20.0, 20.0)]);
        assert!(shadowed.is_empty(), "{shadowed:?}");
        let (left, right, over) = (
            rect(-20.0, -10.0, 20.0, 20.0),
            rect(0.6, -10.0, 20.0, 20.0),
            rect(-5.0, -15.0, 10.0, 30.0),
        );
        let after = sewn(vec![left.clone(), right.clone(), over.clone()]);
        assert!(after.is_empty(), "{after:?}");
        let before = sewn(vec![over, left, right]);
        assert!(before.is_empty(), "{before:?}");

        let mut d = Design::new("t");
        d.add(Object::new(
            rect(-10.0, -10.0, 20.0, 20.0),
            Stitch::Motif(MotifStitch {
                size: Some(1.0),
                ..MotifStitch::default()
            }),
            Color::BLACK,
        ));
        assert!(problems(&d).contains(&Problem::SmallMotif { size: 1.0 }));
    }

    #[test]
    fn thread_in_the_open_and_holes_on_top_of_each_other_are_said() {
        use crate::model::{Carry, StitchRun};
        // Two fills a little apart, the thread sewn across between
        // them: it lies on bare cloth, and nothing's sewn over it.
        let mut d = Design::new("t");
        let first = d.add(Object::new(
            rect(-25.0, -5.0, 20.0, 10.0),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        let second = d.add(Object::new(
            rect(5.0, -5.0, 20.0, 10.0),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        assert_eq!(problems(&d), vec![]);
        d.object_mut(first).unwrap().carry_after = Some(Carry::Run);
        let issues = check(&d, &plan(&d));
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert!(
            matches!(issues[0].problem, Problem::TravelShows { length } if (7.0..13.0).contains(&length)),
            "{issues:?}"
        );
        assert_eq!((issues[0].object, issues[0].severity), (Some(second), Severity::Note));
        // Thread carried under a fill's own rows, as it is inside a
        // shape with a notch, isn't seen.
        let mut notched = Design::new("t");
        let u = [
            pt(-15.0, -10.0),
            pt(-5.0, -10.0),
            pt(-5.0, 2.0),
            pt(5.0, 2.0),
            pt(5.0, -10.0),
            pt(15.0, -10.0),
            pt(15.0, 10.0),
            pt(-15.0, 10.0),
        ];
        notched.add(Object::new(
            Path::polyline(&u, true),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        let sewn = plan(&notched);
        assert!(sewn.runs().any(|r| r.spans.iter().any(|s| s.layer == Layer::Travel)));
        assert_eq!(check(&notched, &sewn), vec![]);

        // Stitches set by hand with the needle going down nine times in
        // one place.
        let mut knotted = Design::new("t");
        let id = knotted.add(Object::new(
            rect(-10.0, -10.0, 20.0, 20.0),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        let mut points = vec![pt(-10.0, 0.0), pt(-7.0, 0.0), pt(-4.0, 0.0)];
        points.extend((0..9).map(|k| pt(-1.0 + 0.01 * k as f64, 0.0)));
        points.extend([pt(2.0, 0.0), pt(5.0, 0.0)]);
        knotted
            .set_stitches(id, vec![StitchRun::of(points, Layer::Top)])
            .unwrap();
        let issues = check(&knotted, &plan(&knotted));
        assert!(
            (issues.iter()).any(|i| i.problem == Problem::Knot { stitches: 9 } && i.object == Some(id)),
            "{issues:?}"
        );
    }

    #[test]
    fn thread_sewn_over_a_fill_as_asked_isnt_said_to_show() {
        // Two blue lines that are one object, over a red fill, with
        // the thread sewn from one to the other over the fill.
        let mut d = Design::new("t");
        d.add(Object::new(
            rect(-30.0, -15.0, 60.0, 30.0),
            Stitch::Fill(FillStitch::default()),
            Color::rgb(200, 30, 30),
        ));
        let mut two = Path::line(pt(-20.0, 0.0), pt(-6.0, 0.0));
        two.subpaths.extend(Path::line(pt(6.0, 0.0), pt(20.0, 0.0)).subpaths);
        let lines = d.add(Object::new(
            two,
            Stitch::Run(RunStitch::default()),
            Color::rgb(30, 60, 200),
        ));
        d.settings.sew_over_fill = true;
        let sewn = plan(&d);
        assert!(sewn.steps().any(|s| s.object == lines && s.layer == Layer::Travel));
        // It was asked for: nothing's said of it.
        assert_eq!(check(&d, &sewn), vec![]);
        // The same stitches in a design that didn't ask: it shows.
        d.settings.sew_over_fill = false;
        let issues = check(&d, &sewn);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert!(
            matches!(issues[0].problem, Problem::TravelShows { length } if (8.0..=12.0).contains(&length)),
            "{issues:?}"
        );
        assert_eq!(issues[0].object, Some(lines));
        // Thread sewn across from one object to another shows whatever
        // was asked: that's the object's doing, not the setting's.
        let mut d = Design::new("t");
        d.settings.sew_over_fill = true;
        d.add(Object::new(
            rect(-30.0, -15.0, 60.0, 30.0),
            Stitch::Fill(FillStitch::default()),
            Color::rgb(200, 30, 30),
        ));
        let blue = Color::rgb(30, 60, 200);
        let run = || Stitch::Run(RunStitch::default());
        let first = d.add(Object::new(Path::line(pt(-20.0, 0.0), pt(-6.0, 0.0)), run(), blue));
        let second = d.add(Object::new(Path::line(pt(6.0, 0.0), pt(20.0, 0.0)), run(), blue));
        d.object_mut(first).unwrap().carry_after = Some(crate::model::Carry::Run);
        let issues = check(&d, &plan(&d));
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert!(matches!(issues[0].problem, Problem::TravelShows { .. }));
        assert_eq!(issues[0].object, Some(second));
    }

    #[test]
    fn stitches_too_short_and_tiny_ones_in_a_row_are_said() {
        use crate::plan::{ColorBlock, Run, Span, StitchPlan};
        let mut d = Design::new("t");
        let sewn = |points: Vec<Point>| StitchPlan {
            name: "t".into(),
            blocks: vec![ColorBlock {
                color: Color::BLACK,
                spool: None,
                stop_before: false,
                stop_asked: false,
                runs: vec![Run {
                    points,
                    spans: vec![Span {
                        start: 0,
                        object: ObjectId(7),
                        layer: Layer::Top,
                    }],
                    carried: false,
                }],
            }],
            notes: Vec::new(),
        };
        // Stitches of 2 mm with two of 0.1 mm among them: those two are
        // shorter than a machine keeps, and two aren't a stretch.
        let mut points: Vec<Point> = (0..10).map(|k| pt(2.0 * k as f64, 0.0)).collect();
        points.extend([pt(18.1, 0.0), pt(18.2, 0.0), pt(20.2, 0.0)]);
        let issues = check(&d, &sewn(points));
        let short: Vec<_> = (issues.iter())
            .filter(|i| matches!(i.problem, Problem::ShortStitch { .. }))
            .collect();
        assert_eq!(short.len(), 1);
        assert_eq!(short[0].object, Some(ObjectId(7)));
        assert!(
            matches!(short[0].problem, Problem::ShortStitch { stitches: 2, shortest } if (shortest - 0.1).abs() < 1e-9)
        );
        assert!(!issues.iter().any(|i| matches!(i.problem, Problem::TinyStitches { .. })));
        // Twelve of a quarter of a millimetre, one after another, in a
        // design set to keep stitches as short as 0.2 mm: none too
        // short to keep, and all of them together fray the thread.
        d.settings.min_stitch = 0.2;
        let mut points: Vec<Point> = (0..5).map(|k| pt(2.0 * k as f64, 0.0)).collect();
        points.extend((1..=12).map(|k| pt(8.0 + 0.25 * k as f64, 0.0)));
        points.extend((1..5).map(|k| pt(11.0 + 2.0 * k as f64, 0.0)));
        let issues = check(&d, &sewn(points));
        assert!(!issues.iter().any(|i| matches!(i.problem, Problem::ShortStitch { .. })));
        let tiny: Vec<_> = (issues.iter())
            .filter(|i| matches!(i.problem, Problem::TinyStitches { .. }))
            .collect();
        assert_eq!(tiny.len(), 1);
        assert!(
            matches!(tiny[0].problem, Problem::TinyStitches { stitches: 12, mean } if (mean - 0.25).abs() < 1e-9),
            "{:?}",
            tiny[0].problem
        );
        assert_eq!(tiny[0].severity, Severity::Warning);
    }

    #[test]
    fn a_fill_under_the_fills_sewn_after_it_is_said_to_be_covered() {
        let mut d = Design::new("t");
        // (Sewn whole, each of them: or the planner leaves out what's
        // covered, and says so itself.)
        d.settings.remove_overlaps = false;
        let fill = || Stitch::Fill(FillStitch::default());
        let under = d.add(Object::new(rect(-5.0, -5.0, 10.0, 10.0), fill(), Color::BLACK));
        // Half over it: half of it still shows.
        d.add(Object::new(
            rect(-20.0, -10.0, 20.0, 20.0),
            fill(),
            Color::rgb(200, 30, 40),
        ));
        let covered = |d: &Design| -> Vec<ObjectId> {
            (check(d, &plan(d)).iter())
                .filter(|i| i.problem == Problem::Covered)
                .filter_map(|i| i.object)
                .collect()
        };
        assert_eq!(covered(&d), vec![]);
        // And the other half under another: none of it does.
        d.add(Object::new(
            rect(0.0, -10.0, 20.0, 20.0),
            fill(),
            Color::rgb(30, 60, 200),
        ));
        assert_eq!(covered(&d), vec![under]);
        // Sewn last, it's on top of them.
        d.reorder(under, 2);
        assert_eq!(covered(&d), vec![]);
    }

    #[test]
    fn thread_piled_up_is_said_of_the_object_with_the_most_there() {
        let mut d = Design::new("t");
        d.settings.remove_overlaps = false;
        let fill = || Stitch::Fill(FillStitch::default());
        for _ in 0..4 {
            d.add(Object::new(rect(-10.0, -10.0, 20.0, 20.0), fill(), Color::BLACK));
        }
        let issues = check(&d, &plan(&d));
        let dense = issues.iter().find(|i| matches!(i.problem, Problem::Dense { .. }));
        assert!(dense.is_some_and(|i| i.object.is_some()), "{issues:?}");
    }

    #[test]
    fn the_thread_on_each_square_of_cloth_can_be_mapped() {
        let mut d = Design::new("t");
        d.add(Object::new(
            rect(-10.5, -5.5, 20.0, 10.0),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        let sewn = plan(&d);
        let map = density_map(&sewn);
        assert_eq!(map.origin, pt(-11.0, -6.0));
        assert!((20..=22).contains(&map.columns) && (10..=12).contains(&map.rows));
        assert_eq!(map.thread.len(), map.columns * map.rows);
        // All the thread is on it; the middle of the fill has a few
        // millimetres to the square, and off the fill there's none.
        let all: f64 = map.thread.iter().sum();
        assert!((all - sewn.stats().thread_length).abs() < 1e-6);
        assert!((3.0..12.0).contains(&map.at(pt(0.0, 0.0))), "{}", map.at(pt(0.0, 0.0)));
        assert_eq!(map.at(pt(40.0, 0.0)), 0.0);
        let (at, most) = map.heaviest().unwrap();
        assert!(most >= map.at(pt(0.0, 0.0)) && map.at(at) == most);
        assert_eq!(density_map(&plan(&Design::new("t"))).heaviest(), None);
    }

    #[test]
    fn a_fine_map_measures_a_square_millimetre_at_every_quarter_of_one() {
        let mut d = Design::new("t");
        d.add(Object::new(
            rect(-10.5, -5.5, 20.0, 10.0),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        let sewn = plan(&d);
        let (coarse, fine) = (density_map(&sewn), density_map_fine(&sewn));
        // Squares a quarter of a millimetre across, round the same
        // cloth and a little over its edges: a square millimetre whose
        // middle is just off the stitches still has some of them in it.
        assert_eq!((coarse.side, fine.side), (1.0, FINE));
        assert_eq!(fine.origin, coarse.origin - pt(0.375, 0.375));
        assert_eq!(fine.thread.len(), fine.columns * fine.rows);
        assert!(fine.columns >= coarse.columns * 4 - 4 && fine.columns <= coarse.columns * 4 + 3);
        // Each is the thread in the square millimetre round its middle:
        // at the middle of a whole millimetre, what the coarse map has
        // there (but for what a stitch that crosses the square's edge
        // gives to one side of it or the other, counted in smaller
        // pieces here).
        for at in [pt(0.5, 0.5), pt(-4.5, 2.5), pt(7.5, -3.5), pt(-10.5, -5.5)] {
            let (whole, round) = (coarse.at(at), fine.at(at));
            assert!((whole - round).abs() < 0.5, "{at:?}: {whole} {round}");
        }
        // Off the stitches there's none; in the fill, a few millimetres
        // everywhere, and between two squares' middles something
        // between theirs.
        assert_eq!(fine.at(pt(40.0, 0.0)), 0.0);
        assert!((3.0..12.0).contains(&fine.at(pt(0.1, -0.3))));
        // (The squares' middles are on the quarters of a millimetre.)
        let (one, next) = (fine.at(pt(0.0, 0.25)), fine.at(pt(0.0, 0.5)));
        let between = fine.smoothed(pt(0.0, 0.375));
        assert!((between - (one + next) / 2.0).abs() < 1e-9, "{one} {next} {between}");
        assert!((fine.smoothed(pt(0.0, 0.25)) - one).abs() < 1e-9);
        // Its heaviest square millimetre is at least the coarse map's:
        // found wherever it lies.
        let ((_, most), (at, finest)) = (coarse.heaviest().unwrap(), fine.heaviest().unwrap());
        assert!(finest >= most - 0.5 && fine.at(at) == finest, "{most} {finest}");
        assert_eq!(density_map_fine(&plan(&Design::new("t"))).heaviest(), None);
        // The object with the most thread there is the fill.
        assert_eq!(densest_object(&sewn, at), Some(d.objects[0].id));
        assert_eq!(densest_object(&sewn, pt(40.0, 0.0)), None);
    }

    #[test]
    fn a_stitch_gone_astray_doesnt_make_the_map_of_the_thread_any_bigger_than_a_hoop() {
        use crate::plan::{ColorBlock, Run, Span, StitchPlan};
        let sewn = |points: Vec<Point>| StitchPlan {
            name: "t".into(),
            blocks: vec![ColorBlock {
                color: Color::BLACK,
                spool: None,
                stop_before: false,
                stop_asked: false,
                runs: vec![Run {
                    points,
                    spans: vec![Span {
                        start: 0,
                        object: ObjectId(7),
                        layer: Layer::Top,
                    }],
                    carried: false,
                }],
            }],
            notes: Vec::new(),
        };
        // Thread laid thick in a patch 10 mm across, sewn to and fro.
        let patch: Vec<Point> = (0..200)
            .map(|k| pt(if k % 2 == 0 { 0.0 } else { 10.0 }, 0.05 * f64::from(k)))
            .collect();
        // The same with one stitch gone 700 mm off, each way: the map
        // is no wider than the widest there is, round where the
        // stitches are, and its heaviest square is where it was.
        let mut astray = patch.clone();
        astray.push(pt(700.0, 700.0));
        let maps: [fn(&StitchPlan) -> DensityMap; 2] = [density_map_fine, density_map];
        for map in maps {
            let (at, thread) = map(&sewn(patch.clone())).heaviest().unwrap();
            let map = map(&sewn(astray.clone()));
            let most = (WIDEST_MAP / map.side) as usize + 8;
            assert!(
                map.columns <= most && map.rows <= most,
                "{} × {}",
                map.columns,
                map.rows
            );
            let (found, heaviest) = map.heaviest().unwrap();
            assert!(found.distance(at) <= 1.0, "{found:?} for {at:?}");
            assert!((heaviest - thread).abs() <= thread * 0.1, "{heaviest} for {thread}");
        }
        // One that's wide and isn't astray (stitches all along it) is
        // mapped round its middle.
        let long: Vec<Point> = (0..=800).map(|k| pt(f64::from(k), 0.0)).collect();
        let map = density_map(&sewn(long));
        assert!(map.columns <= WIDEST_MAP as usize + 2);
        let middle = map.origin.x + map.columns as f64 * map.side / 2.0;
        assert!((middle - 400.0).abs() <= 2.0, "{middle}");
    }

    #[test]
    fn more_thread_is_always_a_darker_color_up_to_too_dense() {
        // At each of the ramp's amounts, its color; between two, one
        // between theirs.
        for (thread, color) in DENSITY_RAMP {
            assert_eq!(density_color(thread), color);
        }
        let between = density_color(DENSE * 0.375);
        assert!(between.g < DENSITY_RAMP[1].1.g && between.g > DENSITY_RAMP[2].1.g);
        // Darker with every step, from none to too dense.
        let light = |c: Color| 0.2126 * f64::from(c.r) + 0.7152 * f64::from(c.g) + 0.0722 * f64::from(c.b);
        let steps: Vec<f64> = (0..=40)
            .map(|k| light(density_color(DENSE * f64::from(k) / 40.0)))
            .collect();
        assert!(steps.windows(2).all(|pair| pair[1] < pair[0]), "{steps:?}");
        // Past too dense it's the darkest there is, and less than none
        // is none.
        assert_eq!(density_color(DENSE * 3.0), DENSITY_RAMP[4].1);
        assert_eq!(density_color(-1.0), DENSITY_RAMP[0].1);
    }

    #[test]
    fn the_planners_notes_are_passed_on() {
        let mut d = Design::new("t");
        let covered = d.add(Object::new(
            rect(-5.0, -5.0, 10.0, 10.0),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        d.add(Object::new(
            rect(-10.0, -10.0, 20.0, 20.0),
            Stitch::Fill(FillStitch::default()),
            Color::WHITE,
        ));
        let issues = check(&d, &plan(&d));
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].object, Some(covered));
        assert!(matches!(issues[0].problem, Problem::Planner(_)));
    }
}
