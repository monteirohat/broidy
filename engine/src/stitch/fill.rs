//! The fill stitch (tatami): rows of stitches side by side, covering an
//! area.
//!
//! The area is turned so its rows lie level, cut by a level line at
//! every row, and the cuts are gathered into sections: runs of rows that
//! can be sewn back and forth without leaving the cloth they cover. A
//! shape with a notch or a hole comes out as several sections; joining
//! them is the planner's work.

use super::running;
use crate::geom::{Area, FillRule, Point, Rect, Transform, distance_to_segment, polyline, pt};
use crate::model::FillPattern;
use crate::weave::hash;
use std::sync::Arc;

/// How an area is filled. Millimetres and radians.
#[derive(Clone, Debug, PartialEq)]
pub struct FillParams {
    /// The direction of the rows: 0 is level, positive turns clockwise
    /// on screen.
    pub angle: f64,
    /// Between rows.
    pub spacing: f64,
    /// The longest stitch along a row.
    pub length: f64,
    /// How far each end of a row is carried past the outline.
    pub pull: f64,
    /// How far inside the outline the rows stop (for underlay).
    pub inset: f64,
    /// After how many rows the needle points line up again.
    pub stagger: u32,
    /// The figure the needle points make, coming round every `stagger`
    /// rows.
    pub pattern: FillPattern,
    /// The rows open up across the area: 0 not at all, 1 until there's
    /// bare cloth at the far side (the side the angle turns the rows'
    /// last to). Negative: from the other side.
    pub fade: f64,
    /// A line the rows follow, in place of running straight: each row
    /// is the line again, moved over sideways. Where it is on the cloth,
    /// in straight pieces. It sets the rows' direction (from its one
    /// end to its other), and `angle` isn't read.
    pub guide: Option<Vec<Point>>,
    /// The shortest stitch that's sewn. Where the step from one row's
    /// end to the next row's start would be shorter (rows closer than
    /// this), the next row starts a hair inside its end, as far from
    /// where the last one stopped as this: the rows stay level, each
    /// with its own needle points, and no stitch is too short to keep.
    /// 0: rows start at their ends whatever the step.
    pub shortest: f64,
    /// A drawing worked into the fill: its lines, where they are on
    /// the cloth, in straight pieces. The needle goes down wherever a
    /// row crosses one of them, so the drawing shows in the fill as a
    /// line of needle points; between them, where there's a stitch's
    /// length or more, the row's own needle points are sewn as ever.
    /// None: a fill of its own needle points alone.
    pub texture: Vec<Vec<Point>>,
    /// How far the needle points wander from their places on the grid,
    /// 0 to 1: each by itself, the grid closer for it so that no stitch
    /// is longer than `length` (up to [`WANDER`] of a stitch closer),
    /// and a row's all together, at 1 by as much as half a stitch
    /// either way, so that they make no lines from row to row.
    pub randomness: f64,
    /// The rows' ends, uneven.
    pub feather: Feather,
    /// The box the rows and their needle points are laid out over, in
    /// the level frame (the area turned so its rows are level): None,
    /// the area's own. Part of an area filled with the whole's box has
    /// the very rows and needle points that part has in a fill of the
    /// whole.
    pub grid: Option<Rect>,
    /// The fill's whole outline, where the area is what's left of it
    /// with what's sewn over it taken away: a feather short of the
    /// outline is at the ends of rows on this outline alone, and an end
    /// where the area was cut, which is under what covers it, is sewn
    /// to the cut as a fill with no feather has it. None: the area is
    /// the whole, and every end of a row is on its outline.
    pub own: Option<Area>,
}

/// A fill's ragged ends: each turn of the thread, where one row ends
/// and the next starts, is as far from where the rows would end as
/// chance has it, up to `depth`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Feather {
    /// The furthest, mm. 0: the rows end where they end.
    pub depth: f64,
    /// At the rows' starts (the left of level rows), and at their ends.
    pub start: bool,
    pub end: bool,
    /// Past the outline, not short of it.
    pub outside: bool,
}

impl Feather {
    fn any(&self) -> bool {
        self.depth > 0.0 && (self.start || self.end)
    }
}

impl Default for FillParams {
    fn default() -> Self {
        FillParams {
            angle: 0.0,
            spacing: 0.25,
            length: 3.0,
            pull: 0.0,
            inset: 0.0,
            stagger: 4,
            pattern: FillPattern::Plain,
            fade: 0.0,
            guide: None,
            shortest: 0.0,
            texture: Vec::new(),
            randomness: 0.0,
            feather: Feather::default(),
            grid: None,
            own: None,
        }
    }
}

/// A stretch of a row narrower than this isn't sewn: there's no room
/// for a stitch in it.
const SLIVER: f64 = 0.3;
/// How many rows an area may be cut into before it's refused: a guard
/// against a spacing of nearly nothing over a large area.
const MAX_ROWS: f64 = 200_000.0;
/// Where a fading fill's rows have opened to this many times their
/// spacing, the rest is bare cloth.
const BAREST: f64 = 8.0;

/// A needle point on a drawing worked into the fill is sewn where it's
/// this far, mm, from the row's ends and from the last one on a
/// drawing: nearer, the stitch between would be too short to lie flat.
const TEXTURE_LEAST: f64 = 0.4;
/// The most places rows may cross a drawing: over it, the drawing is too
/// fine for the fill, and the fill is sewn without it.
const MAX_CROSSINGS: usize = 4_000_000;

/// How far a needle point wanders at the most randomness, as a part of
/// a stitch: either way by half of it. The grid is that much closer, so
/// two neighbours that wander apart are a stitch apart and no more, and
/// two that wander together are still a quarter of a stitch apart.
pub const WANDER: f64 = 0.375;
/// A feathered row keeps this much of its width, at the least, where
/// one end is feathered, and where both are.
const FEATHER_KEEPS: f64 = 0.5;
/// Feathered ends that go past the outline into a gap stop this far,
/// mm, short of the gap's middle: two across a gap never meet.
const FEATHER_CLEAR: f64 = 0.25;
/// The end of a row is on the fill's own outline where it's this near
/// it, mm ([`FillParams::own`]): what's left of an area that something
/// was cut out of has the outline's own edges to far less than this.
/// And this near where the rows follow a line: bent, an edge is in
/// straight pieces [`BEND_STEP`] long, which aren't the same pieces in
/// the whole and in what's left of it, and where the line turns sharply
/// the two lie apart by a part of a piece.
const ON_OUTLINE: f64 = 0.05;
const ON_BENT_OUTLINE: f64 = BEND_STEP / 2.0;
/// What chance is asked by: a needle point's wandering, and a tip's
/// depth where a section starts or ends and at a turn of the thread.
const WANDERS: u32 = 0x57A6;
const STARTS: u32 = 0x0FF5;
const TIPS: u32 = 0xFEA7;

/// One row's stretch inside the area.
#[derive(Clone, Copy, Debug)]
struct Span {
    /// As the outline cuts it.
    x0: f64,
    x1: f64,
    /// As it's sewn, with the pull.
    sew0: f64,
    sew1: f64,
    /// How far past that there's cloth clear of the row's next stretch
    /// on each side: to the middle of the gap between them, and without
    /// end where there's none.
    room0: f64,
    room1: f64,
    /// Whether each end is on the fill's own outline, where a feather
    /// short of the outline is, and not where the area was cut under
    /// what's sewn over it ([`FillParams::own`]).
    own0: bool,
    own1: bool,
}

/// A fill's whole outline, level as its rows are, to tell the ends of
/// rows that are on it from those where the area was cut
/// ([`FillParams::own`]).
struct Outline {
    edges: Vec<(Point, Point)>,
    /// How near it a place is on it.
    near: f64,
}

impl Outline {
    /// None where every end of a row is on the outline, and where it
    /// makes no difference which are: with no feather, and with one
    /// past the outline, which is sewn as it was wherever it ends.
    fn of(p: &FillParams, bend: Option<&Bend>) -> Option<Outline> {
        let own = p.own.as_ref().filter(|_| p.feather.any() && !p.feather.outside)?;
        // (Level, and bent, as the area is.)
        let inside = if p.inset > 0.0 {
            own.offset(-p.inset)
        } else {
            own.clone()
        };
        let level = match bend {
            Some(bend) => bend.level(&inside),
            None => inside.transformed(Transform::rotate(-p.angle)),
        };
        let edges = (level.rings())
            .flat_map(|ring| (0..ring.len()).map(|i| (ring[i], ring[(i + 1) % ring.len()])))
            .collect();
        let near = if bend.is_some() { ON_BENT_OUTLINE } else { ON_OUTLINE };
        Some(Outline { edges, near })
    }

    fn has(&self, q: Point) -> bool {
        let near = self.near;
        self.edges.iter().any(|&(a, b)| {
            q.y >= a.y.min(b.y) - near
                && q.y <= a.y.max(b.y) + near
                && q.x >= a.x.min(b.x) - near
                && q.x <= a.x.max(b.x) + near
                && distance_to_segment(q, a, b).0 <= near
        })
    }
}

struct Section {
    /// The row each span is on, and the span, in order.
    rows: Vec<(usize, Span)>,
}

/// The outline of an area is cut this fine, mm, before it's bent the
/// way a guide line bends the rows.
const BEND_STEP: f64 = 0.5;
/// Past its ends a guide line goes straight on, no steeper than this
/// (so many mm across the rows for each mm along them).
const STEEPEST: f64 = 2.0;

/// A guide line as the rows read it: turned so it runs from left to
/// right, how far it is above or below its own start at each place
/// along the way.
pub(super) struct Bend {
    /// Where the line's start is, and the way it heads, radians.
    angle: f64,
    /// (x, y) along it, x always further: a line that doubles back is
    /// read without the part that does.
    line: Vec<Point>,
}

impl Bend {
    pub(super) fn new(guide: &[Point]) -> Option<Bend> {
        let (&first, &last) = (guide.first()?, guide.last()?);
        let chord = last - first;
        if !chord.is_finite() || chord.length() < 1e-6 {
            return None;
        }
        let angle = chord.angle();
        let turn = Transform::rotate(-angle);
        let mut line: Vec<Point> = Vec::with_capacity(guide.len());
        for &q in guide {
            let q = turn.apply(q);
            if q.is_finite() && line.last().is_none_or(|l: &Point| q.x > l.x + 1e-6) {
                line.push(q);
            }
        }
        (line.len() >= 2).then_some(Bend { angle, line })
    }

    /// How far the line is from level at `x`.
    fn at(&self, x: f64) -> f64 {
        let n = self.line.len();
        let slope = |a: Point, b: Point| ((b.y - a.y) / (b.x - a.x)).clamp(-STEEPEST, STEEPEST);
        let (first, last) = (self.line[0], self.line[n - 1]);
        if x <= first.x {
            return first.y + (x - first.x) * slope(first, self.line[1]);
        }
        if x >= last.x {
            return last.y + (x - last.x) * slope(self.line[n - 2], last);
        }
        let i = self.line.partition_point(|q| q.x <= x).clamp(1, n - 1);
        let (a, b) = (self.line[i - 1], self.line[i]);
        a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x)
    }

    /// An area turned level with the line and bent so that the line's
    /// copies in it are level rows.
    pub(super) fn level(&self, area: &Area) -> Area {
        let turn = Transform::rotate(-self.angle);
        let mut rings: Vec<Vec<Point>> = Vec::new();
        for ring in area.rings() {
            let mut bent: Vec<Point> = Vec::new();
            for i in 0..ring.len() {
                let (a, b) = (turn.apply(ring[i]), turn.apply(ring[(i + 1) % ring.len()]));
                let parts = (a.distance(b) / BEND_STEP).ceil().max(1.0) as usize;
                for k in 0..parts {
                    let q = a.lerp(b, k as f64 / parts as f64);
                    bent.push(pt(q.x, q.y - self.at(q.x)));
                }
            }
            rings.push(bent);
        }
        Area::from_rings(&rings, FillRule::EvenOdd)
    }

    /// A line turned and bent as an area is ([`Bend::level`]).
    fn level_line(&self, line: &[Point]) -> Vec<Point> {
        let turn = Transform::rotate(-self.angle);
        let mut bent: Vec<Point> = Vec::new();
        for w in line.windows(2) {
            let (a, b) = (turn.apply(w[0]), turn.apply(w[1]));
            let parts = (a.distance(b) / BEND_STEP).ceil().max(1.0) as usize;
            for k in 0..parts {
                let q = a.lerp(b, k as f64 / parts as f64);
                bent.push(pt(q.x, q.y - self.at(q.x)));
            }
        }
        if let Some(&last) = line.last() {
            let q = turn.apply(last);
            bent.push(pt(q.x, q.y - self.at(q.x)));
        }
        bent
    }

    /// A place turned and bent as an area is ([`Bend::level`]).
    fn level_point(&self, at: Point) -> Point {
        let q = Transform::rotate(-self.angle).apply(at);
        pt(q.x, q.y - self.at(q.x))
    }

    /// Level rows' needle points back where they're sewn: bent as the
    /// line is, with a stitch that the bend made longer than `length`
    /// sewn in two or more.
    pub(super) fn back(&self, points: &[Point], length: f64) -> Vec<Point> {
        let back = Transform::rotate(self.angle);
        let bent = |q: Point| pt(q.x, q.y + self.at(q.x));
        let mut out: Vec<Point> = Vec::with_capacity(points.len());
        for (i, &q) in points.iter().enumerate() {
            if i > 0 {
                let from = points[i - 1];
                let far = bent(from).distance(bent(q));
                let parts = (far / (length * 1.05)).ceil().max(1.0) as usize;
                for k in 1..parts {
                    out.push(back.apply(bent(from.lerp(q, k as f64 / parts as f64))));
                }
            }
            out.push(back.apply(bent(q)));
        }
        out
    }
}

/// The part of an area every row of a fill covers: the area, but for a
/// fill whose rows' ends are feathered short of the outline, which
/// covers it for certain only as far as the deepest feather reaches in
/// each row. What's sewn under the fill, and thread carried across it,
/// is kept to this.
pub fn solid(area: &Area, p: &FillParams) -> Area {
    let feather = p.feather;
    if !feather.any() || feather.outside || p.spacing <= 0.0 || p.length <= 0.0 {
        return area.clone();
    }
    // The rows as the fill has them, level.
    let inside = if p.inset > 0.0 {
        area.offset(-p.inset)
    } else {
        area.clone()
    };
    let bend = p.guide.as_deref().and_then(Bend::new);
    let back = Transform::rotate(p.angle);
    let level = match &bend {
        Some(bend) => bend.level(&inside),
        None => inside.transformed(Transform::rotate(-p.angle)),
    };
    let bounds = level.bounds();
    if bounds.is_empty() || bounds.height() / p.spacing > MAX_ROWS {
        return area.clone();
    }
    let ys = row_ys(bounds, p);
    let own = Outline::of(p, bend.as_ref());
    // Each section's part: down its rows' left ends at their deepest,
    // and back up their right ends, half a row past its first and last.
    let half = p.spacing / 2.0;
    let mut rings: Vec<Vec<Point>> = Vec::new();
    for section in sections(&level, &ys, p, own.as_ref()) {
        let sure: Vec<(f64, f64, f64)> = (section.rows.iter())
            .map(|(k, span)| {
                let [left, right] = reach(span, feather);
                (ys[*k], span.sew0 + left, span.sew1 - right)
            })
            .filter(|(_, left, right)| right > left)
            .collect();
        let (Some(&(top, ..)), Some(&(foot, ..))) = (sure.first(), sure.last()) else {
            continue;
        };
        let mut ring: Vec<Point> = Vec::with_capacity(2 * sure.len() + 4);
        ring.push(pt(sure[0].1, top - half));
        ring.extend(sure.iter().map(|&(y, left, _)| pt(left, y)));
        ring.push(pt(sure[sure.len() - 1].1, foot + half));
        ring.push(pt(sure[sure.len() - 1].2, foot + half));
        ring.extend(sure.iter().rev().map(|&(y, _, right)| pt(right, y)));
        ring.push(pt(sure[0].2, top - half));
        rings.push(match &bend {
            Some(bend) => bend.back(&ring, BEND_STEP),
            None => ring.into_iter().map(|q| back.apply(q)).collect(),
        });
    }
    Area::from_rings(&rings, FillRule::NonZero).intersection(area)
}

/// How far a feather may take a row's end at the most, left and right:
/// its depth, less in a narrow row, which keeps a part of its width
/// (short of the outline), and less where the row's next stretch is
/// near (past it). Short of the outline, an end where the area was cut
/// under what's sewn over it isn't taken at all: the row goes on to the
/// cut, and no cloth shows between it and what covers it.
fn reach(span: &Span, feather: Feather) -> [f64; 2] {
    let sides = [feather.start && span.own0, feather.end && span.own1];
    let room = if feather.outside {
        [span.room0, span.room1].map(|room| (room - FEATHER_CLEAR).max(0.0))
    } else {
        let both = feather.start && feather.end;
        let spare = (span.sew1 - span.sew0) * (1.0 - FEATHER_KEEPS);
        [if both { spare / 2.0 } else { spare }; 2]
    };
    [0, 1].map(|side| {
        if sides[side] {
            room[side].min(feather.depth)
        } else {
            0.0
        }
    })
}

/// Where each row of a section is sewn from and to, left and right:
/// its stretch with the pull, and with a feather each end as far short
/// of that, or past it, as chance has it. A turn of the thread is one
/// tip: the row that ends at it and the row that starts there are as
/// far short, so the thread goes out and comes back beside itself, with
/// nothing sewn twice. The section's own two ends are no tips: they're
/// on the edge of the solid part ([`solid`]), where thread carried
/// under the fill can reach them out of sight.
fn tips(section: &Section, p: &FillParams) -> Vec<(f64, f64)> {
    let rows = &section.rows;
    let mut at: Vec<(f64, f64)> = rows.iter().map(|(_, span)| (span.sew0, span.sew1)).collect();
    let feather = p.feather;
    if !feather.any() {
        return at;
    }
    // The furthest a row's end may be taken, left and right.
    let most = |span: &Span| reach(span, feather);
    let outward = if feather.outside { 1.0 } else { -1.0 };
    let mut take = |row: usize, side: usize, deep: f64| {
        if side == 0 {
            at[row].0 -= outward * deep;
        } else {
            at[row].1 += outward * deep;
        }
    };
    // Where the section starts and where it ends, the thread comes
    // from under the fill and goes back under it: those two ends are
    // where the solid part's edge is, as far short of the outline as a
    // feather goes, or on the outline of a fill feathered past it.
    let solid = |span: &Span, side: usize| if feather.outside { 0.0 } else { most(span)[side] };
    // (A row sewn forward ends at the right, the next at the left.)
    let ends_at = |row: usize| usize::from(row.is_multiple_of(2));
    for row in 0..rows.len() {
        let (k, span) = &rows[row];
        let side = ends_at(row);
        let share = hash(*k as i64, side as i64, TIPS);
        match rows.get(row + 1) {
            Some((_, next)) => {
                let deep = share * most(span)[side].min(most(next)[side]);
                take(row, side, deep);
                take(row + 1, side, deep);
            }
            None => take(row, side, solid(span, side)),
        }
    }
    if let Some((_, span)) = rows.first() {
        let side = 1 - ends_at(0);
        take(0, side, solid(span, side));
    }
    at
}

/// The fill's stitches, as sections: each a single length of thread that
/// can be sewn from either end.
pub fn fill(area: &Area, p: &FillParams) -> Vec<Vec<Point>> {
    let Some(laid) = Laid::new(area, p) else {
        return Vec::new();
    };
    (laid.sections.iter())
        .map(|s| laid.back(sew(s, laid.bounds, &laid.ys, p, &laid.marks), p))
        .collect()
}

/// A fill laid out, before a stitch of it is made: its area level, cut
/// into rows and those gathered into sections.
struct Laid {
    sections: Vec<Section>,
    /// The height of each row, level.
    ys: Vec<f64>,
    /// The box the rows and their needle points are laid out over.
    bounds: Rect,
    /// Where each row crosses a drawing worked into the fill.
    marks: Vec<Vec<f64>>,
    /// The line the rows follow, where there is one.
    bend: Option<Bend>,
}

impl Laid {
    fn new(area: &Area, p: &FillParams) -> Option<Laid> {
        if p.spacing <= 0.0 || p.length <= 0.0 {
            return None;
        }
        let inside = if p.inset > 0.0 {
            area.offset(-p.inset)
        } else {
            area.clone()
        };
        let bend = p.guide.as_deref().and_then(Bend::new);
        let turn = Transform::rotate(-p.angle);
        let level = match &bend {
            Some(bend) => bend.level(&inside),
            None => inside.transformed(turn),
        };
        let bounds = level.bounds();
        if bounds.is_empty() || bounds.height() / p.spacing > MAX_ROWS {
            return None;
        }
        // (Laid out over a larger box where it's part of one.)
        let bounds = match p.grid {
            Some(grid) if !grid.is_empty() && grid.height() / p.spacing <= MAX_ROWS => grid,
            _ => bounds,
        };
        let ys = row_ys(bounds, p);
        let own = Outline::of(p, bend.as_ref());
        let sections = sections(&level, &ys, p, own.as_ref());
        let drawn: Vec<Vec<Point>> = (p.texture.iter())
            .map(|line| match &bend {
                Some(bend) => bend.level_line(line),
                None => line.iter().map(|&q| turn.apply(q)).collect(),
            })
            .collect();
        let marks = crossings(&drawn, &ys);
        Some(Laid {
            sections,
            ys,
            bounds,
            marks,
            bend,
        })
    }

    /// Level needle points back where they're sewn on the cloth.
    fn back(&self, points: Vec<Point>, p: &FillParams) -> Vec<Point> {
        match &self.bend {
            Some(bend) => bend.back(&points, p.length),
            None => {
                let back = Transform::rotate(p.angle);
                points.into_iter().map(|q| back.apply(q)).collect()
            }
        }
    }

    /// A place on the cloth where it is among the level rows.
    fn level(&self, at: Point, p: &FillParams) -> Point {
        match &self.bend {
            Some(bend) => bend.level_point(at),
            None => Transform::rotate(-p.angle).apply(at),
        }
    }
}

/// The height of each row, top to bottom: rows are counted from the
/// area's own top, so an area that's moved is sewn the same.
fn row_ys(bounds: Rect, p: &FillParams) -> Vec<f64> {
    let high = bounds.height();
    let fade = p.fade.clamp(-1.0, 1.0);
    if fade == 0.0 {
        let rows = (high / p.spacing).ceil() as usize;
        return (0..rows).map(|k| bounds.min.y + (k as f64 + 0.5) * p.spacing).collect();
    }
    // From the close side, each gap wider than the last.
    let mut ys = Vec::new();
    let mut down = p.spacing / 2.0;
    while down < high {
        ys.push(if fade > 0.0 {
            bounds.min.y + down
        } else {
            bounds.max.y - down
        });
        let gap = p.spacing / (1.0 - fade.abs() * down / high).max(1e-6);
        if gap > p.spacing * BAREST {
            break;
        }
        down += gap;
    }
    if fade < 0.0 {
        ys.reverse();
    }
    ys
}

/// Where each row crosses the lines of a drawing, the lines level as
/// the rows are: for each row, how far along it, from the left. None
/// for any row, with no drawing, or one the rows cross in more places
/// than can be sewn.
fn crossings(lines: &[Vec<Point>], ys: &[f64]) -> Vec<Vec<f64>> {
    if lines.is_empty() {
        return Vec::new();
    }
    let mut at: Vec<Vec<f64>> = vec![Vec::new(); ys.len()];
    let mut found = 0;
    for w in lines.iter().flat_map(|line| line.windows(2)) {
        let (top, low) = if w[0].y <= w[1].y { (w[0], w[1]) } else { (w[1], w[0]) };
        // (A piece that lies along the rows crosses none.)
        if !(top.is_finite() && low.is_finite()) || low.y - top.y < 1e-9 {
            continue;
        }
        // The rows from its top down to its foot, the foot's own row
        // left to the piece that goes on from it: a corner is one
        // needle point, not two.
        let first = ys.partition_point(|&y| y < top.y);
        for (k, &y) in ys.iter().enumerate().skip(first) {
            if y >= low.y {
                break;
            }
            at[k].push(top.x + (y - top.y) * (low.x - top.x) / (low.y - top.y));
            found += 1;
        }
        if found > MAX_CROSSINGS {
            return Vec::new();
        }
    }
    for xs in &mut at {
        xs.sort_by(f64::total_cmp);
    }
    at
}

fn sections(level: &Area, ys: &[f64], p: &FillParams, own: Option<&Outline>) -> Vec<Section> {
    let mut done: Vec<Section> = Vec::new();
    // Sections whose last row is the one just above.
    let mut open: Vec<Section> = Vec::new();
    for (k, &y) in ys.iter().enumerate() {
        let spans = spans(level, y, p.pull, own);
        let last = |s: &Section| s.rows[s.rows.len() - 1].1;
        let overlap = |a: &Span, b: &Span| a.x0 < b.x1 && b.x0 < a.x1;
        // A span carries a section on only where the two are each
        // other's one neighbour: where the area forks or two arms meet,
        // new sections start.
        let mut carried: Vec<Option<usize>> = vec![None; spans.len()];
        for (i, span) in spans.iter().enumerate() {
            let above: Vec<usize> = (0..open.len()).filter(|&j| overlap(&last(&open[j]), span)).collect();
            if let [j] = above[..]
                && spans.iter().filter(|s| overlap(&last(&open[j]), s)).count() == 1
            {
                carried[i] = Some(j);
            }
        }
        let mut next: Vec<Section> = Vec::new();
        let mut slots: Vec<Option<Section>> = open.into_iter().map(Some).collect();
        for (i, span) in spans.iter().enumerate() {
            let mut section = carried[i]
                .and_then(|j| slots[j].take())
                .unwrap_or(Section { rows: Vec::new() });
            section.rows.push((k, *span));
            next.push(section);
        }
        done.extend(slots.into_iter().flatten());
        open = next;
    }
    done.extend(open);
    // In the order they're met going down, then across.
    done.sort_by(|a, b| {
        (a.rows[0].0, a.rows[0].1.x0)
            .partial_cmp(&(b.rows[0].0, b.rows[0].1.x0))
            .unwrap()
    });
    done
}

fn spans(level: &Area, y: f64, pull: f64, own: Option<&Outline>) -> Vec<Span> {
    let cut: Vec<(f64, f64)> = level.spans_at(y).into_iter().filter(|(a, b)| b - a >= SLIVER).collect();
    (0..cut.len())
        .map(|i| {
            let (x0, x1) = cut[i];
            // Pull carries a row past the outline, but not across a slit
            // into the row beyond it: at most halfway.
            let room_before = if i > 0 {
                (x0 - cut[i - 1].1) / 2.0
            } else {
                f64::INFINITY
            };
            let room_after = if i + 1 < cut.len() {
                (cut[i + 1].0 - x1) / 2.0
            } else {
                f64::INFINITY
            };
            Span {
                x0,
                x1,
                sew0: x0 - pull.min(room_before),
                sew1: x1 + pull.min(room_after),
                room0: room_before - pull.min(room_before),
                room1: room_after - pull.min(room_after),
                own0: own.is_none_or(|own| own.has(pt(x0, y))),
                own1: own.is_none_or(|own| own.has(pt(x1, y))),
            }
        })
        .collect()
}

/// A section's needle points, in the level frame: back and forth, row
/// after row. `marks`: where each row crosses a drawing worked into
/// the fill ([`crossings`]).
fn sew(section: &Section, bounds: Rect, ys: &[f64], p: &FillParams, marks: &[Vec<f64>]) -> Vec<Point> {
    let loom = Loom {
        section,
        bounds,
        ys,
        p,
        marks,
        tips: tips(section, p),
    };
    let mut out: Vec<Point> = Vec::new();
    for i in 0..section.rows.len() {
        loom.row(&mut out, i, i % 2 == 0);
    }
    out.dedup_by(|b, a| a.distance(*b) < 1e-9);
    out
}

/// What a section's rows are sewn by, a row at a time.
struct Loom<'a> {
    section: &'a Section,
    bounds: Rect,
    ys: &'a [f64],
    p: &'a FillParams,
    marks: &'a [Vec<f64>],
    /// Where each row is sewn from and to, left and right ([`tips`]).
    tips: Vec<(f64, f64)>,
}

impl Loom<'_> {
    /// A needle point this close to a row's end would make a stitch too
    /// short to lie flat: the row's end takes its place.
    fn margin(&self) -> f64 {
        self.p.length / 4.0
    }

    fn y(&self, i: usize) -> f64 {
        self.ys[self.section.rows[i].0]
    }

    /// The section's row `i` sewn on from where `out` ends: from its
    /// left to its right (`forward`), or the other way.
    fn row(&self, out: &mut Vec<Point>, i: usize, forward: bool) {
        self.enter(out, i, forward);
        self.along(out, i, forward);
    }

    /// Row `i` from its start, where `out` ends, to its other end.
    fn along(&self, out: &mut Vec<Point>, i: usize, forward: bool) {
        let p = self.p;
        let y = self.y(i);
        let (sew0, sew1) = self.tips[i];
        let to = if forward { sew1 } else { sew0 };
        let mut xs = self.needles(i);
        if !forward {
            xs.reverse();
        }
        for x in xs {
            // (The first can be up to a margin further than a stitch
            // from the row's start: it's then sewn in two.)
            push_stitches(out, pt(x, y), p.length);
        }
        push_stitches(out, pt(to, y), p.length);
    }

    /// To where row `i` starts, sewn `forward` or the other way, from
    /// where `out` ends: its start itself, with nothing sewn yet.
    fn enter(&self, out: &mut Vec<Point>, i: usize, forward: bool) {
        let p = self.p;
        let margin = self.margin();
        let y = self.y(i);
        let (sew0, sew1) = self.tips[i];
        let (from, to) = if forward { (sew0, sew1) } else { (sew1, sew0) };
        if let Some(&prev) = out.last() {
            // To this row's start. Where that's a step too short to
            // sew, the row starts a hair inside its end: as far along
            // it as makes the step the shortest stitch there is. (No
            // further in than its first needle point would be, nor in a
            // row with no room for it.)
            let way = (to - from).signum();
            let down = (y - prev.y).abs();
            let least = p.shortest + 1e-6;
            let inside = (prev.distance(pt(from, y)) < p.shortest && down < least)
                .then(|| prev.x + way * (least * least - down * down).sqrt())
                .filter(|x| (x - from).abs() < margin && way * (to - x) >= p.shortest);
            if let Some(x) = inside {
                out.push(pt(x, y));
            } else {
                // Where the outline slants or steps, the start is some
                // way off: go along this row's own line, which its
                // stitches will cover, not straight across open cloth.
                let foot = pt(prev.x.clamp(sew0, sew1), y);
                push_stitches(out, foot, p.length);
                push_stitches(out, pt(from, y), p.length);
            }
        } else {
            out.push(pt(from, y));
        }
    }

    /// Where the needle goes down along row `i` between its two ends,
    /// from its left to its right.
    fn needles(&self, i: usize) -> Vec<f64> {
        let (p, bounds) = (self.p, self.bounds);
        let stagger = p.stagger.max(1) as usize;
        let margin = self.margin();
        // Needle points that wander are on a closer grid, so that two that
        // wander apart are no further apart than a stitch may be long.
        let wander = WANDER * p.randomness.clamp(0.0, 1.0) * p.length;
        let pitch = p.length - wander;
        let k = self.section.rows[i].0;
        let (sew0, sew1) = self.tips[i];
        // Needle points on a grid that shifts from row to row, so they
        // never line up into ridges: the same grid whichever way the
        // row is sewn.
        let (shift, second) = p.pattern.shifts(k, stagger);
        // With randomness a row's needle points are all along from
        // where the stagger has them, as far as chance has it for the
        // row, up to half a stitch either way: what breaks up the lines
        // they'd make from row to row, with no stitch the shorter or
        // the longer for it.
        let along = if wander > 0.0 {
            (hash(k as i64, 0, STARTS) - 0.5) * p.randomness.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (lo, hi) = (sew0 + margin, sew1 - margin);
        let mut xs: Vec<f64> = Vec::new();
        for (which, shift) in std::iter::once(shift).chain(second).enumerate() {
            let offset = (shift + along).rem_euclid(1.0) * pitch;
            let grid = |m: f64| bounds.min.x + offset + m * pitch;
            let mut m = ((lo - wander / 2.0 - bounds.min.x - offset) / pitch).ceil();
            while grid(m) - wander / 2.0 <= hi {
                // Each as far from its place as chance has it for the
                // row and the place: the same whichever way the row is
                // sewn, and wherever the area is on the cloth.
                let off = if wander > 0.0 {
                    let place = 2 * m as i64 + which as i64;
                    (hash(k as i64, place, WANDERS) - 0.5) * wander
                } else {
                    0.0
                };
                let x = grid(m) + off;
                if x >= lo && x <= hi {
                    xs.push(x);
                }
                m += 1.0;
            }
        }
        if second.is_some() {
            // (Two to a stitch: where they come too close to lie flat,
            // one does for both.)
            xs.sort_by(f64::total_cmp);
            xs.dedup_by(|b, a| *b - *a < margin);
        }
        if let Some(marked) = self.marks.get(k) {
            // The drawing's needle points, none too near the row's ends
            // or the one before: and the row's own only between two of
            // them that are more than a stitch apart, clear of both.
            let least = TEXTURE_LEAST.max(p.shortest);
            let mut on: Vec<f64> = Vec::new();
            for &x in marked {
                let clear = x >= sew0 + least && x <= sew1 - least;
                if clear && on.last().is_none_or(|last| x - last >= least) {
                    on.push(x);
                }
            }
            let mut all: Vec<f64> = Vec::new();
            let mut from = sew0;
            for stop in on.iter().copied().chain([sew1]) {
                if stop - from > p.length {
                    all.extend(xs.iter().filter(|&&x| x >= from + margin && x <= stop - margin));
                }
                all.push(stop);
                from = stop;
            }
            all.pop();
            xs = all;
        }
        xs
    }
}

/// How long the stitches are that carry the thread under rows still to
/// come, mm, and how far inside those rows' ends they keep.
const UNDER_LENGTH: f64 = 3.0;
const UNDER_INSET: f64 = 1.0;
/// Told to end at a place, a section ends at the end of a row where
/// one is no further from the place than its rows are and this much
/// more, mm; where none is (the place is part way along its first or
/// last row, or along a step in its outline), part way along a row.
const END_REACH: f64 = 1.0;

/// What a millimetre of carried thread left in sight counts for, in
/// millimetres of thread carried out of sight, where the ways a section
/// can be sewn are weighed.
const IN_SIGHT: f64 = 1000.0;

/// A section of a fill that can be sewn to end where it's told (since
/// 0.4.1): at the end of any of its rows, or part way along one, and not
/// only at an end of its first or last.
///
/// The row it ends with is sewn last. The rows on one side of it are
/// sewn toward it, as ever; then the thread is carried under the rows
/// on its other side, which are still to come, out to the furthest of
/// them, and those are sewn back toward it; and it's sewn last, toward
/// the place. Told to end part way along a row, that row is sewn toward
/// the place from both its ends: from one end to the place, the thread
/// carried under the rest of it to its other end, and back to the place
/// on top. Nothing's carried over a row that's sewn, and every row is
/// sewn once.
#[derive(Clone)]
pub struct Rows {
    laid: Arc<(Laid, FillParams)>,
    section: usize,
}

impl std::fmt::Debug for Rows {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Rows")
            .field("section", &self.section)
            .finish_non_exhaustive()
    }
}

impl PartialEq for Rows {
    fn eq(&self, other: &Rows) -> bool {
        Arc::ptr_eq(&self.laid, &other.laid) && self.section == other.section
    }
}

/// A fill's sections as they can be sewn to end where they're told:
/// one for each of [`fill`]'s, in its order.
pub fn rows(area: &Area, p: &FillParams) -> Vec<Rows> {
    let Some(laid) = Laid::new(area, p) else {
        return Vec::new();
    };
    let laid = Arc::new((laid, p.clone()));
    (0..laid.0.sections.len())
        .map(|section| Rows {
            laid: laid.clone(),
            section,
        })
        .collect()
}

/// Where a section is told to end: at an end of a row (0 its left, 1
/// its right), or so far along one.
#[derive(Clone, Copy)]
enum Stop {
    End(usize),
    Along(f64),
}

impl Rows {
    fn loom(&self) -> Loom<'_> {
        let (laid, p) = &*self.laid;
        let section = &laid.sections[self.section];
        Loom {
            section,
            bounds: laid.bounds,
            ys: &laid.ys,
            p,
            marks: &laid.marks,
            tips: tips(section, p),
        }
    }

    /// How far a place on the cloth is from the nearest of its rows, mm
    /// (measured with the rows level, where they follow a line).
    pub fn off(&self, at: Point) -> f64 {
        let (laid, p) = &*self.laid;
        let loom = self.loom();
        let at = laid.level(at, p);
        (0..loom.section.rows.len())
            .map(|i| {
                let (a, b) = loom.tips[i];
                at.distance(pt(at.x.max(a).min(b), loom.y(i)))
            })
            .fold(f64::INFINITY, f64::min)
    }

    /// Its needle points sewn to end at the place on its rows nearest
    /// `end`, and whether each is thread on top (true) or thread carried
    /// under rows still to come. Of the ways there are to do it (from
    /// its first row or from its last, either of them from its left or
    /// from its right), one that leaves no carried thread in sight:
    /// the one of those that carries least thread under it and begins
    /// nearest `from`, where the needle is.
    pub fn ending_at(&self, end: Point, from: Option<Point>) -> Vec<(Point, bool)> {
        let (laid, p) = &*self.laid;
        let loom = self.loom();
        let end = laid.level(end, p);
        let from = from.map(|at| laid.level(at, p));
        let mut along: Option<(f64, usize, f64)> = None;
        let mut at_end: Option<(f64, usize, usize)> = None;
        for i in 0..loom.section.rows.len() {
            let (a, b) = loom.tips[i];
            let y = loom.y(i);
            let x = end.x.max(a).min(b);
            let off = end.distance(pt(x, y));
            if along.is_none_or(|(least, ..)| off < least - 1e-9) {
                along = Some((off, i, x));
            }
            for (side, x) in [a, b].into_iter().enumerate() {
                let off = end.distance(pt(x, y));
                if at_end.is_none_or(|(least, ..)| off < least - 1e-9) {
                    at_end = Some((off, i, side));
                }
            }
        }
        let (row, stop) = match (along, at_end) {
            (Some((off, ..)), Some((end_off, i, side))) if end_off <= off + END_REACH => (i, Stop::End(side)),
            (Some((_, i, x)), _) => (i, Stop::Along(x)),
            _ => return Vec::new(),
        };
        let mut best: Option<(f64, Vec<Point>, Vec<bool>)> = None;
        for up_first in [true, false] {
            for first_forward in [true, false] {
                let Some((points, top, shows)) = loom.ending(row, stop, up_first, first_forward) else {
                    continue;
                };
                let Some(&first) = points.first() else { continue };
                let under: f64 = (points.windows(2).zip(top.windows(2)))
                    .filter(|(_, top)| !(top[0] && top[1]))
                    .map(|(two, _)| two[0].distance(two[1]))
                    .sum();
                let takes = under + from.map_or(0.0, |from| from.distance(first)) + shows * IN_SIGHT;
                if best.as_ref().is_none_or(|(least, ..)| takes < least - 1e-6) {
                    best = Some((takes, points, top));
                }
            }
        }
        let Some((_, points, top)) = best else {
            return Vec::new();
        };
        // Back on the cloth, each stretch of one kind by itself.
        let mut sewn: Vec<(Point, bool)> = Vec::with_capacity(points.len());
        let mut begun = 0;
        while begun < points.len() {
            let kind = top[begun];
            let until = (begun..points.len()).find(|k| top[*k] != kind).unwrap_or(points.len());
            let stretch = laid.back(points[begun..until].to_vec(), p);
            sewn.extend(stretch.into_iter().map(|at| (at, kind)));
            begun = until;
        }
        sewn.dedup_by(|b, a| a.0.distance(b.0) < 1e-9);
        sewn
    }
}

impl Loom<'_> {
    /// Along row `i` from `from` to `to`, by the needle points it has
    /// between them, clear of both.
    fn part(&self, out: &mut Vec<Point>, i: usize, from: f64, to: f64) {
        let (y, margin) = (self.y(i), self.margin());
        let (lo, hi) = (from.min(to) + margin, from.max(to) - margin);
        let mut xs: Vec<f64> = (self.needles(i).into_iter()).filter(|x| *x >= lo && *x <= hi).collect();
        if to < from {
            xs.reverse();
        }
        for x in xs {
            push_stitches(out, pt(x, y), self.p.length);
        }
        push_stitches(out, pt(to, y), self.p.length);
    }

    /// The needle points between `from` and `to` (neither of them) that
    /// carry the thread from one to the other under the rows `under`,
    /// which are still to be sewn, in the order they're passed: straight
    /// for `to`, but kept within each row, a little inside its ends.
    fn carried(&self, from: Point, under: &[usize], to: Point) -> Vec<Point> {
        let down = to.y - from.y;
        let mut line = vec![from];
        for &i in under {
            let y = self.y(i);
            let (a, b) = self.tips[i];
            let inset = UNDER_INSET.min((b - a) / 2.0).max(0.0);
            let share = if down.abs() > 1e-9 {
                ((y - from.y) / down).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let x = (from.x + (to.x - from.x) * share).max(a + inset).min(b - inset);
            line.push(pt(x, y));
        }
        line.push(to);
        let sewn = running::run(&polyline::simplify(&line, 0.05), UNDER_LENGTH);
        match sewn.len() {
            0..=2 => Vec::new(),
            n => sewn[1..n - 1].to_vec(),
        }
    }

    /// The section sewn to end with row `row`, at `stop`: level needle
    /// points, and whether each is thread on top. `up_first`: the rows
    /// before it are sewn first, and those after it second, from the
    /// last back to it; or the other way about. `first_forward`: the
    /// first row sewn is sewn from its left. None, where that can't end
    /// there (rows sewn one after another turn at every row's end: of a
    /// section sewn straight through, one of the two ways ends at the
    /// other end of its last row). And how much of the thread it
    /// carries is left in sight, mm: where the rows sewn first end past
    /// the end of the row the thread goes under from there (an outline
    /// that slants or steps in), it would lie beside them, on the edge.
    fn ending(
        &self,
        row: usize,
        stop: Stop,
        up_first: bool,
        first_forward: bool,
    ) -> Option<(Vec<Point>, Vec<bool>, f64)> {
        let count = self.section.rows.len();
        let (before, after): (Vec<usize>, Vec<usize>) = ((0..row).collect(), (row + 1..count).rev().collect());
        let legs: Vec<Vec<usize>> = (if up_first { [before, after] } else { [after, before] })
            .into_iter()
            .filter(|leg| !leg.is_empty())
            .collect();
        let (left, right) = self.tips[row];
        let odd = |leg: &Vec<usize>| leg.len() % 2 == 1;
        // Which way the row it ends with is sewn, where that's said: to
        // the end it stops at, or from the end further from the place,
        // so that less of it is sewn over carried thread.
        let wanted = match stop {
            Stop::End(side) => Some(side == 1),
            Stop::Along(x) => (legs.len() == 2).then_some(x - left >= right - x),
        };
        // The way the first row of each leg is sewn, and the last row.
        let (first, second, last) = match (legs.len(), wanted) {
            (2, Some(wanted)) => (first_forward, wanted ^ odd(&legs[1]), wanted),
            (1, wanted) => {
                let comes = first_forward ^ odd(&legs[0]);
                if wanted.is_some_and(|wanted| wanted != comes) {
                    return None;
                }
                (first_forward, first_forward, comes)
            }
            (_, wanted) => {
                if wanted.is_some_and(|wanted| wanted != first_forward) {
                    return None;
                }
                (first_forward, first_forward, first_forward)
            }
        };
        let mut out: Vec<Point> = Vec::new();
        let mut top: Vec<bool> = Vec::new();
        let mut shows = 0.0;
        for (k, leg) in legs.iter().enumerate() {
            let mut forward = if k == 0 { first } else { second };
            for (n, &i) in leg.iter().enumerate() {
                match (n, out.last().copied()) {
                    // To the far end of the rows still to come, under
                    // them: from the row it ends with out to this one.
                    (0, Some(from)) => {
                        let (a, b) = self.tips[i];
                        let to = pt(if forward { a } else { b }, self.y(i));
                        let under: Vec<usize> = if i > row {
                            (row..=i).collect()
                        } else {
                            (i..=row).rev().collect()
                        };
                        shows += (from.x - right).max(left - from.x).max(0.0);
                        out.extend(self.carried(from, &under, to));
                        top.resize(out.len(), false);
                        out.push(to);
                    }
                    _ => self.enter(&mut out, i, forward),
                }
                self.along(&mut out, i, forward);
                top.resize(out.len(), true);
                forward = !forward;
            }
        }
        self.enter(&mut out, row, last);
        match stop {
            Stop::End(_) => self.along(&mut out, row, last),
            Stop::Along(x) => {
                // Toward the place from both its ends: from the end the
                // needle is at, then under the rest of it to its other
                // end, and back.
                let (near, far) = if last { (left, right) } else { (right, left) };
                let y = self.y(row);
                self.part(&mut out, row, near, x);
                top.resize(out.len(), true);
                out.extend(self.carried(pt(x, y), &[], pt(far, y)));
                top.resize(out.len(), false);
                out.push(pt(far, y));
                self.part(&mut out, row, far, x);
            }
        }
        top.resize(out.len(), true);
        Some((out, top, shows))
    }
}

/// Goes on to `to` in stitches no longer than `max`.
fn push_stitches(out: &mut Vec<Point>, to: Point, max: f64) {
    let Some(&from) = out.last() else {
        out.push(to);
        return;
    };
    let d = from.distance(to);
    if d < 1e-9 {
        return;
    }
    let parts = (d / max - 1e-9).ceil().max(1.0) as usize;
    for j in 1..=parts {
        out.push(from.lerp(to, j as f64 / parts as f64));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{FillRule, Path};

    fn rect(w: f64, h: f64) -> Area {
        Area::rect(Rect::new(pt(0.0, 0.0), pt(w, h)))
    }

    fn longest(points: &[Point]) -> f64 {
        points.windows(2).map(|w| w[0].distance(w[1])).fold(0.0, f64::max)
    }

    #[test]
    fn a_section_is_sewn_to_end_at_the_end_of_any_row_or_part_way_along_one() {
        // A square 10 mm across in ten rows a millimetre apart, at 0.5,
        // 1.5 and so on down.
        let p = FillParams {
            spacing: 1.0,
            ..FillParams::default()
        };
        let area = rect(10.0, 10.0);
        let plain = fill(&area, &p);
        let sections = rows(&area, &p);
        assert_eq!((plain.len(), sections.len()), (1, 1));
        let on_top = |sewn: &[(Point, bool)]| -> f64 {
            (sewn.windows(2))
                .filter(|two| two[0].1 && two[1].1)
                .map(|two| two[0].0.distance(two[1].0))
                .sum()
        };
        let whole: f64 = plain[0].windows(2).map(|w| w[0].distance(w[1])).sum();
        // Where it ends by itself, it's sewn as ever.
        let sewn = sections[0].ending_at(*plain[0].last().unwrap(), None);
        let points: Vec<Point> = sewn.iter().map(|(at, _)| *at).collect();
        assert_eq!(points, plain[0]);
        assert!(sewn.iter().all(|(_, top)| *top));
        // To the right end of its seventh row: the six above it first,
        // then under the three below it to the last of them (the side
        // with fewer rows to go under), those back up, and the seventh
        // last, to its right end.
        let sewn = sections[0].ending_at(pt(10.0, 6.4), None);
        assert_eq!(sewn.last(), Some(&(pt(10.0, 6.5), true)));
        assert_eq!(sewn[0].0.y, 0.5);
        let under: Vec<Point> = sewn.iter().filter(|(_, top)| !top).map(|(at, _)| *at).collect();
        assert!(!under.is_empty());
        assert!(under.iter().all(|at| at.y > 6.0 && at.y < 9.6), "{under:?}");
        // (Carried under them before any of them is sewn.)
        let carried = sewn.iter().position(|(_, top)| !top).unwrap();
        assert!(sewn[..carried].iter().all(|(at, _)| at.y < 6.0));
        // (Every row once: as much thread on top as ever, give or take
        // the turns at the rows' ends.)
        assert!((on_top(&sewn) - whole).abs() < 2.0, "{} for {whole}", on_top(&sewn));
        // Part way along its last row: that row toward the place from
        // both its ends, the thread carried under its second part.
        let sewn = sections[0].ending_at(pt(4.0, 10.0), None);
        assert_eq!(sewn.last(), Some(&(pt(4.0, 9.5), true)));
        let under: Vec<Point> = sewn.iter().filter(|(_, top)| !top).map(|(at, _)| *at).collect();
        assert!(!under.is_empty() && under.iter().all(|at| at.y == 9.5), "{under:?}");
        assert!((on_top(&sewn) - whole).abs() < 2.0, "{} for {whole}", on_top(&sewn));
        // And it begins at the corner nearest where the needle is, of
        // those that take no more carrying.
        let sewn = sections[0].ending_at(pt(4.0, 10.0), Some(pt(11.0, 0.0)));
        assert_eq!(sewn[0].0, pt(10.0, 0.5));
        assert_eq!(sections[0].off(pt(4.0, 10.0)), 0.5);
    }

    #[test]
    fn rows_closer_than_the_shortest_stitch_start_a_hair_inside_their_end() {
        // Rows a quarter of a millimetre apart, and no stitch under
        // 0.3 mm kept: the step from a row's end to the next one's
        // start is as long as that, the next row starting inside its
        // end, and every row is level with its own needle points.
        let p = FillParams {
            pull: 0.2,
            shortest: 0.3,
            ..FillParams::default()
        };
        let s = fill(&rect(20.0, 10.0), &p);
        assert_eq!(s.len(), 1);
        let pts = &s[0];
        let shortest = pts.windows(2).map(|w| w[0].distance(w[1])).fold(f64::MAX, f64::min);
        assert!((0.3..0.3001).contains(&shortest), "{shortest}");
        let mut rows = 0;
        for w in pts.windows(2) {
            if (w[0].y - w[1].y).abs() > 1e-9 {
                // (A turn: from the end, past the outline, to a hair
                // inside the next row's, which the pull still carries
                // past the outline.)
                rows += 1;
                let (end, start) = (w[0], w[1]);
                assert!((end.x - 20.2).abs() < 1e-9 || (end.x + 0.2).abs() < 1e-9, "{end:?}");
                let inside = (start.x - end.x).abs();
                assert!((0.16..0.17).contains(&inside), "{end:?} {start:?}");
                assert!(!(0.0..=20.0).contains(&start.x), "{start:?}");
            }
        }
        assert_eq!(rows, 39);
        // With the same asked of rows further apart than that, and with
        // nothing asked, rows start at their ends.
        let apart = FillParams {
            spacing: 0.4,
            ..p.clone()
        };
        let plain = FillParams {
            shortest: 0.0,
            ..p.clone()
        };
        for p in [apart, plain] {
            let s = fill(&rect(20.0, 10.0), &p);
            assert!(s[0].iter().all(|q| q.x > -0.2 - 1e-9 && q.x < 20.2 + 1e-9));
            assert!(
                s[0].windows(2)
                    .all(|w| (w[0].y - w[1].y).abs() < 1e-9 || (w[0].x - w[1].x).abs() < 1e-9)
            );
        }
    }

    #[test]
    fn a_rectangle_is_one_section_of_level_rows() {
        let p = FillParams {
            spacing: 0.5,
            length: 3.0,
            ..FillParams::default()
        };
        let s = fill(&rect(20.0, 10.0), &p);
        assert_eq!(s.len(), 1);
        let pts = &s[0];
        // Twenty rows, the first half a spacing down.
        let mut ys: Vec<f64> = pts.iter().map(|q| q.y).collect();
        ys.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        assert_eq!(ys.len(), 20);
        assert!((ys[0] - 0.25).abs() < 1e-9 && (ys[19] - 9.75).abs() < 1e-9);
        // Edge to edge, and no stitch over the length.
        assert!(pts.iter().all(|q| q.x >= -1e-9 && q.x <= 20.0 + 1e-9));
        assert!(pts.iter().any(|q| q.x.abs() < 1e-9) && pts.iter().any(|q| (q.x - 20.0).abs() < 1e-9));
        assert!(longest(pts) <= 3.0 + 1e-9);
        // Back and forth: the first row ends at the right, the second at the left.
        let row = |y: f64| -> Vec<f64> { pts.iter().filter(|q| (q.y - y).abs() < 1e-9).map(|q| q.x).collect() };
        assert!(row(0.25).first() < row(0.25).last());
        assert!(row(0.75).first() > row(0.75).last());
    }

    #[test]
    fn needle_points_make_the_figure_asked_for() {
        // Where each row's needle points fall, between its ends.
        let rows = |pattern: FillPattern, stagger: u32| -> Vec<Vec<f64>> {
            let p = FillParams {
                spacing: 0.5,
                length: 4.0,
                stagger,
                pattern,
                ..FillParams::default()
            };
            let sewn = fill(&rect(40.0, 12.0), &p);
            assert_eq!(sewn.len(), 1);
            assert!(longest(&sewn[0]) <= 4.0 + 1e-9, "{pattern:?}");
            (0..24)
                .map(|k| {
                    let y = 0.25 + 0.5 * k as f64;
                    let mut xs: Vec<f64> = (sewn[0].iter())
                        .filter(|q| (q.y - y).abs() < 1e-9 && q.x > 1e-9 && q.x < 40.0 - 1e-9)
                        .map(|q| q.x)
                        .collect();
                    xs.sort_by(f64::total_cmp);
                    xs.dedup_by(|b, a| (*b - *a).abs() < 1e-9);
                    xs
                })
                .collect()
        };
        // How far along a stitch a row's first needle point is.
        let shift = |row: &[f64]| row[1].rem_euclid(4.0) / 4.0;
        // Plain: a step along with each row, round again after four.
        let plain = rows(FillPattern::Plain, 4);
        for (k, row) in plain.iter().enumerate().take(8) {
            assert!((shift(row) - (k % 4) as f64 / 4.0).abs() < 1e-9, "{k}");
        }
        // Bricks: every other row half a stitch along.
        let brick = rows(FillPattern::Brick, 4);
        for (k, row) in brick.iter().enumerate().take(8) {
            assert!((shift(row) - (k % 2) as f64 / 2.0).abs() < 1e-9, "{k}");
        }
        // A chevron goes half a stitch along and comes back; a wave too,
        // slower at its turns.
        let (chevron, wave) = (rows(FillPattern::Chevron, 8), rows(FillPattern::Wave, 8));
        for (k, row) in chevron.iter().enumerate().take(9) {
            let peak = 1.0 - (k as f64 / 4.0 - 1.0).abs();
            assert!(
                (shift(row).rem_euclid(1.0) - (peak * 0.5).rem_euclid(1.0)).abs() < 1e-9,
                "{k}"
            );
        }
        assert!((shift(&wave[4]) - 0.5).abs() < 1e-9 && shift(&wave[1]) < shift(&chevron[1]));
        // Diamonds: two needle points to a stitch, coming together where
        // the diamonds meet (there, one does for both).
        let diamond = rows(FillPattern::Diamond, 8);
        let plain_count = plain[0].len();
        assert!(diamond[0].len() <= plain_count + 1 && diamond[4].len() <= plain_count + 1);
        assert!(
            diamond[2].len() >= 2 * plain_count - 2,
            "{} {plain_count}",
            diamond[2].len()
        );
        assert!(
            diamond
                .iter()
                .all(|row| row.windows(2).all(|pair| pair[1] - pair[0] >= 1.0 - 1e-9))
        );
        // Scattered: no two rows in a dozen the same, and the same again
        // another time.
        let scatter = rows(FillPattern::Scatter, 4);
        for k in 0..12 {
            for j in 0..k {
                assert!((shift(&scatter[k]) - shift(&scatter[j])).abs() > 1e-3, "{j} {k}");
            }
        }
        assert_eq!(scatter, rows(FillPattern::Scatter, 4));
    }

    #[test]
    fn a_fading_fill_opens_up_to_bare_cloth() {
        let p = FillParams {
            spacing: 0.4,
            fade: 1.0,
            ..FillParams::default()
        };
        let rows = |p: &FillParams| -> Vec<f64> {
            let mut ys: Vec<f64> = fill(&rect(20.0, 30.0), p).iter().flatten().map(|q| q.y).collect();
            ys.sort_by(f64::total_cmp);
            ys.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
            ys
        };
        let ys = rows(&p);
        // Close at the top, each gap wider than the one before, and the
        // last of the cloth left bare.
        assert!((ys[0] - 0.2).abs() < 1e-9 && (ys[1] - ys[0] - 0.4).abs() < 0.01);
        assert!(ys.windows(3).all(|w| w[2] - w[1] > w[1] - w[0]));
        let last = ys[ys.len() - 1];
        assert!(last > 24.0 && last < 29.0, "{last}");
        assert!(ys.len() < 75 / 2 + 10, "{}", ys.len());
        // From the other side it's the same rows, the other way up.
        let other = rows(&FillParams {
            fade: -1.0,
            ..p.clone()
        });
        assert_eq!(other.len(), ys.len());
        assert!((other[other.len() - 1] - (30.0 - ys[0])).abs() < 1e-9);
        // Half a fade never gets to bare cloth.
        let half = rows(&FillParams { fade: 0.5, ..p.clone() });
        assert!(half[half.len() - 1] > 29.0 && half.len() > ys.len());
    }

    /// The needle points of a section that are on the line from `a` to
    /// `b`, as near as makes no difference.
    fn on_line(points: &[Point], a: Point, b: Point) -> usize {
        (points.iter())
            .filter(|&&q| crate::geom::distance_to_segment(q, a, b).0 < 1e-6)
            .count()
    }

    #[test]
    fn the_needle_goes_down_where_a_row_crosses_a_drawing_worked_into_the_fill() {
        // A box of rows half a millimetre apart, and a line drawn down
        // it on the slant, nowhere near where the rows' own needle
        // points fall in line: every row has a needle point on it.
        let (a, b) = (pt(6.1, -2.0), pt(9.7, 12.0));
        let p = FillParams {
            spacing: 0.5,
            length: 4.0,
            texture: vec![vec![a, b]],
            ..FillParams::default()
        };
        let sections = fill(&rect(20.0, 10.0), &p);
        assert_eq!(sections.len(), 1);
        let rows = (10.0_f64 / 0.5) as usize;
        assert_eq!(on_line(&sections[0], a, b), rows);
        // Without it there are next to none there.
        let plain = fill(
            &rect(20.0, 10.0),
            &FillParams {
                texture: Vec::new(),
                ..p.clone()
            },
        );
        assert!(on_line(&plain[0], a, b) < 2);
        // No stitch is over the length for it, nor too short to sew.
        assert!(longest(&sections[0]) <= 4.0 + 1e-6);
        let shortest = (sections[0].windows(2))
            .filter(|w| (w[0].y - w[1].y).abs() < 1e-9)
            .map(|w| w[0].distance(w[1]))
            .fold(f64::MAX, f64::min);
        assert!(shortest >= 0.4 - 1e-6, "{shortest}");
        // And the cover is what it was: as many rows, end to end.
        let ends = |points: &[Point]| points.iter().filter(|q| q.x < 1e-6 || q.x > 20.0 - 1e-6).count();
        assert_eq!(ends(&sections[0]), ends(&plain[0]));
    }

    #[test]
    fn a_drawing_is_worked_into_rows_that_turn_or_follow_a_line() {
        // Rows at 30 degrees: the needle points on the drawing are on
        // it still, where it is on the cloth.
        let (a, b) = (pt(4.0, 9.0), pt(15.0, 1.0));
        let turned = FillParams {
            angle: 30f64.to_radians(),
            spacing: 0.5,
            length: 4.0,
            texture: vec![vec![a, b]],
            ..FillParams::default()
        };
        let sewn: Vec<Point> = fill(&rect(20.0, 10.0), &turned).concat();
        assert!(on_line(&sewn, a, b) > 10, "{}", on_line(&sewn, a, b));
        // Rows that follow an arc: the same, to within the bend's own
        // fineness.
        let arc: Vec<Point> = (0..=20)
            .map(|k| pt(k as f64, 5.0 - (k as f64 - 10.0).powi(2) / 40.0))
            .collect();
        let bent = FillParams {
            guide: Some(arc),
            ..turned.clone()
        };
        let sewn: Vec<Point> = fill(&rect(20.0, 10.0), &bent).concat();
        let near = (sewn.iter())
            .filter(|&&q| crate::geom::distance_to_segment(q, a, b).0 < 0.05)
            .count();
        assert!(near > 10, "{near}");
    }

    #[test]
    fn needle_points_shift_from_row_to_row() {
        let p = FillParams {
            spacing: 0.5,
            length: 4.0,
            stagger: 4,
            ..FillParams::default()
        };
        let pts = fill(&rect(40.0, 4.0), &p).remove(0);
        let inner = |y: f64| -> Vec<f64> {
            let mut xs: Vec<f64> = pts
                .iter()
                .filter(|q| (q.y - y).abs() < 1e-9 && q.x > 1.5 && q.x < 38.5)
                .map(|q| q.x)
                .collect();
            xs.sort_by(f64::total_cmp);
            xs
        };
        // Row 0 on the 4 mm grid, row 1 a quarter of a stitch along, row 4 back on it.
        assert!((inner(0.25)[0] - 4.0).abs() < 1e-9);
        assert!((inner(0.75)[0] - 5.0).abs() < 1e-9);
        assert_eq!(inner(0.25), inner(2.25));
    }

    #[test]
    fn no_stitch_is_over_the_length_whatever_the_pull() {
        for pull in [0.0, 0.2, 0.7, 1.4] {
            let pts = fill(
                &rect(20.0, 6.0),
                &FillParams {
                    pull,
                    ..FillParams::default()
                },
            )
            .remove(0);
            assert!(longest(&pts) <= 3.0 + 1e-9, "pull {pull}: {}", longest(&pts));
        }
    }

    #[test]
    fn rows_turn_with_the_angle() {
        let p = FillParams {
            angle: std::f64::consts::FRAC_PI_2,
            spacing: 0.5,
            ..FillParams::default()
        };
        let pts = fill(&rect(10.0, 20.0), &p).remove(0);
        // Rows run up and down: twenty of them, half a millimetre apart in x.
        let mut xs: Vec<f64> = pts.iter().map(|q| (q.x * 1000.0).round() / 1000.0).collect();
        xs.sort_by(f64::total_cmp);
        xs.dedup();
        assert_eq!(xs.len(), 20);
        assert!(pts.iter().all(|q| q.y >= -1e-6 && q.y <= 20.0 + 1e-6));
    }

    #[test]
    fn pull_carries_rows_past_the_outline_and_inset_holds_them_in() {
        let pulled = fill(
            &rect(10.0, 5.0),
            &FillParams {
                pull: 0.3,
                ..FillParams::default()
            },
        )
        .remove(0);
        let reach = |pts: &[Point]| {
            pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), q| {
                (lo.min(q.x), hi.max(q.x))
            })
        };
        let (lo, hi) = reach(&pulled);
        assert!((lo + 0.3).abs() < 1e-9 && (hi - 10.3).abs() < 1e-9);
        let inset = fill(
            &rect(10.0, 5.0),
            &FillParams {
                inset: 0.4,
                ..FillParams::default()
            },
        )
        .remove(0);
        let (lo, hi) = reach(&inset);
        assert!((lo - 0.4).abs() < 0.01 && (hi - 9.6).abs() < 0.01, "{lo} {hi}");
        assert!(inset.iter().all(|q| q.y > 0.39 && q.y < 4.61));
    }

    #[test]
    fn a_hole_splits_the_area_into_sections() {
        let ring = |r: Rect| vec![r.min, pt(r.max.x, r.min.y), r.max, pt(r.min.x, r.max.y)];
        let holed = Area::from_rings(
            &[
                ring(Rect::new(pt(0.0, 0.0), pt(20.0, 20.0))),
                ring(Rect::new(pt(8.0, 8.0), pt(12.0, 12.0))),
            ],
            FillRule::EvenOdd,
        );
        let s = fill(
            &holed,
            &FillParams {
                spacing: 0.5,
                ..FillParams::default()
            },
        );
        // Above the hole, either side of it, below it.
        assert_eq!(s.len(), 4);
        // No needle point in the hole.
        for q in s.iter().flatten() {
            assert!(!(q.x > 8.01 && q.x < 11.99 && q.y > 8.01 && q.y < 11.99), "{q:?}");
        }
        // Every row of the square is sewn: 40 rows, 8 of them twice (once each side).
        let rows: usize = s
            .iter()
            .map(|sec| {
                let mut ys: Vec<f64> = sec.iter().map(|q| q.y).collect();
                ys.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
                ys.len()
            })
            .sum();
        assert_eq!(rows, 48);
    }

    #[test]
    fn no_stitch_strays_far_outside_a_slanted_shape() {
        // A lean parallelogram: each row starts well along from the last.
        let area = Area::from_rings(
            &[vec![pt(0.0, 0.0), pt(10.0, 0.0), pt(40.0, 10.0), pt(30.0, 10.0)]],
            FillRule::NonZero,
        );
        let s = fill(
            &area,
            &FillParams {
                spacing: 0.5,
                ..FillParams::default()
            },
        );
        assert_eq!(s.len(), 1);
        assert!(longest(&s[0]) <= 3.0 + 1e-9);
        let grown = area.offset(0.6);
        for w in s[0].windows(2) {
            assert!(grown.contains(w[0].midpoint(w[1])), "{w:?}");
        }
    }

    #[test]
    fn a_circle_is_covered_and_nothing_else() {
        let area = Area::from_path(&Path::circle(pt(0.0, 0.0), 10.0), FillRule::NonZero, 0.02);
        let s = fill(&area, &FillParams::default());
        assert_eq!(s.len(), 1);
        assert!(s[0].iter().all(|q| q.length() < 10.01));
        // 80 rows at a quarter of a millimetre.
        let mut ys: Vec<f64> = s[0].iter().map(|q| q.y).collect();
        ys.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        assert!((79..=80).contains(&ys.len()), "{}", ys.len());
    }

    #[test]
    fn nothing_to_sew_is_nothing_sewn() {
        assert!(fill(&Area::empty(), &FillParams::default()).is_empty());
        assert!(
            fill(
                &rect(10.0, 10.0),
                &FillParams {
                    spacing: 0.0,
                    ..FillParams::default()
                }
            )
            .is_empty()
        );
        // Too thin for a stitch.
        assert!(fill(&rect(0.2, 10.0), &FillParams::default()).is_empty());
    }

    #[test]
    fn rows_along_a_straight_line_are_the_rows_of_its_angle() {
        let area = Area::from_path(&Path::circle(pt(20.0, 15.0), 12.0), FillRule::NonZero, 0.01);
        for angle in [0.0f64, 0.6, -1.2] {
            let across = Point::from_angle(angle);
            let straight = FillParams {
                angle,
                ..FillParams::default()
            };
            // (Wherever the line is, and however long.)
            let along = FillParams {
                guide: Some(vec![pt(3.0, 40.0), pt(3.0, 40.0) + across * 7.0]),
                ..FillParams::default()
            };
            let (a, b) = (fill(&area, &straight), fill(&area, &along));
            assert_eq!(a.len(), b.len());
            let (a, b) = (a.concat(), b.concat());
            // The same rows, stitch for stitch.
            assert_eq!(a.len(), b.len());
            assert!(a.len() > 500);
            assert!(a.iter().zip(&b).all(|(p, q)| p.distance(*q) < 1e-6), "{angle}");
        }
    }

    #[test]
    fn rows_follow_a_line_bent_across_the_area() {
        let area = rect(40.0, 30.0);
        // An arc from side to side, 6 mm high in the middle.
        let arc: Vec<Point> = (0..=40)
            .map(|i| pt(i as f64, 15.0 - 6.0 * (i as f64 / 40.0 * std::f64::consts::PI).sin()))
            .collect();
        let high = |x: f64| 15.0 - 6.0 * (x / 40.0 * std::f64::consts::PI).sin();
        let p = FillParams {
            spacing: 0.5,
            length: 3.0,
            guide: Some(arc),
            ..FillParams::default()
        };
        let sewn = fill(&area, &p);
        let points: Vec<Point> = sewn.concat();
        assert!(points.len() > 500, "{} stitches", points.len());
        // Inside the area (a row's end is where the outline cuts it, in
        // pieces half a millimetre long).
        let roomy = area.offset(0.15);
        assert!(points.iter().all(|&q| roomy.contains(q)));
        // Every needle point is on a copy of the line, moved up or down:
        // the copies half a millimetre apart, from the top to the bottom.
        let mut rows: Vec<f64> = points.iter().map(|q| q.y - high(q.x)).collect();
        rows.sort_by(f64::total_cmp);
        rows.dedup_by(|b, a| (*a - *b).abs() < 0.05);
        assert!(rows.windows(2).all(|w| (w[1] - w[0] - 0.5).abs() < 0.06), "{rows:?}");
        assert!((rows.len() as f64 - 72.0).abs() <= 2.0, "{} rows", rows.len());
        // The whole of the area is under them: the corners above the arc
        // and the middle below it.
        for corner in [
            pt(1.0, 1.0),
            pt(39.0, 1.0),
            pt(20.0, 29.0),
            pt(1.0, 29.0),
            pt(20.0, 1.0),
        ] {
            assert!(points.iter().any(|q| q.distance(corner) < 1.5), "{corner:?}");
        }
        // No stitch much longer for the bend.
        let long = sewn.iter().map(|piece| longest(piece)).fold(0.0, f64::max);
        assert!(long <= 3.0 * 1.06 + 1e-9, "{long}");
        // A line that isn't one leaves the rows straight.
        let straight = fill(
            &area,
            &FillParams {
                guide: None,
                ..p.clone()
            },
        );
        for none in [vec![], vec![pt(1.0, 1.0)], vec![pt(1.0, 1.0), pt(1.0, 1.0)]] {
            assert_eq!(
                fill(
                    &area,
                    &FillParams {
                        guide: Some(none),
                        ..p.clone()
                    }
                ),
                straight
            );
        }
    }
    /// The rows of one section: each row's needle points, as they're
    /// sewn.
    fn in_rows(points: &[Point]) -> Vec<Vec<Point>> {
        let mut rows: Vec<Vec<Point>> = Vec::new();
        for &q in points {
            match rows.last_mut() {
                Some(row) if (row[0].y - q.y).abs() < 1e-6 => row.push(q),
                _ => rows.push(vec![q]),
            }
        }
        rows
    }

    /// Where each row of a section starts and ends, left and right.
    fn ends(points: &[Point]) -> Vec<(f64, f64)> {
        (in_rows(points).iter())
            .map(|row| {
                let xs = row.iter().map(|q| q.x);
                (xs.clone().fold(f64::MAX, f64::min), xs.fold(f64::MIN, f64::max))
            })
            .collect()
    }

    #[test]
    fn needle_points_wander_with_randomness_and_no_stitch_is_longer_for_it() {
        let area = rect(40.0, 10.0);
        let plain = FillParams::default();
        let even = fill(&area, &plain);
        for randomness in [0.3, 0.75, 1.0] {
            let p = FillParams {
                randomness,
                ..plain.clone()
            };
            let sewn = fill(&area, &p);
            assert_eq!(sewn.len(), 1);
            // The same each time it's sewn, and the same moved.
            assert_eq!(fill(&area, &p), sewn);
            let moved = fill(&area.transformed(Transform::translate(pt(7.3, -2.1))), &p);
            assert_eq!(moved[0].len(), sewn[0].len());
            for (a, b) in moved[0].iter().zip(&sewn[0]) {
                assert!(a.distance(*b + pt(7.3, -2.1)) < 1e-6);
            }
            // The rows are where they were, from edge to edge.
            assert_eq!(ends(&sewn[0]).len(), 40);
            for (left, right) in ends(&sewn[0]) {
                assert!(left.abs() < 1e-9 && (right - 40.0).abs() < 1e-9, "{left} {right}");
            }
            // No stitch longer than the longest asked for, nor too short
            // to lie flat: and more of them, the grid being closer.
            assert!(longest(&sewn[0]) <= 3.0 + 1e-9, "{randomness}: {}", longest(&sewn[0]));
            let shortest = (in_rows(&sewn[0]).iter())
                .flat_map(|row| row.windows(2).map(|w| w[0].distance(w[1])).collect::<Vec<_>>())
                .fold(f64::MAX, f64::min);
            assert!(shortest >= 3.0 / 4.0 - 1e-9, "{randomness}: {shortest}");
            let more = sewn[0].len() as f64 / even[0].len() as f64;
            assert!(
                more > 1.02 && more < 1.0 / (1.0 - WANDER * randomness) + 0.12,
                "{randomness}: {more}"
            );
            // The needle points are off the lines a tatami's make: a
            // plain fill's are at four places along a stitch, these at
            // as many as there are.
            let places = |points: &[Point]| {
                let mut at: Vec<i64> = (in_rows(points).iter())
                    .flat_map(|row| row[1..row.len() - 1].to_vec())
                    .map(|q| (q.x.rem_euclid(3.0) * 1000.0).round() as i64)
                    .collect();
                at.sort_unstable();
                at.dedup();
                at.len()
            };
            assert!(places(&even[0]) <= 8, "{}", places(&even[0]));
            assert!(places(&sewn[0]) > 200, "{randomness}: {}", places(&sewn[0]));
        }
        // More of it, further off.
        let off = |randomness: f64| {
            let p = FillParams {
                randomness,
                ..plain.clone()
            };
            let pitch = 3.0 * (1.0 - WANDER * randomness);
            let rows = in_rows(&fill(&area, &p)[0]);
            let all: Vec<f64> = (rows.iter())
                .flat_map(|row| {
                    row.windows(2)
                        .map(|w| (w[0].distance(w[1]) - pitch).abs())
                        .collect::<Vec<_>>()
                })
                .collect();
            all.iter().sum::<f64>() / all.len() as f64
        };
        assert!(off(0.3) < off(0.75) && off(0.75) < off(1.0));
        // And the lines a tatami's needle points make are gone: four
        // rows on, where a plain fill's are in the same places again,
        // these are nowhere near them, a little randomness being enough
        // to break the lines up.
        let astray = |randomness: f64| {
            let p = FillParams {
                randomness,
                ..plain.clone()
            };
            let rows = in_rows(&fill(&area, &p)[0]);
            let inner = |row: &[Point]| row[1..row.len() - 1].iter().map(|q| q.x).collect::<Vec<f64>>();
            let mut far = Vec::new();
            for pair in rows.windows(5) {
                let (one, other) = (inner(&pair[0]), inner(&pair[4]));
                for x in &other {
                    far.push(one.iter().map(|at| (at - x).abs()).fold(f64::MAX, f64::min));
                }
            }
            far.iter().sum::<f64>() / far.len() as f64
        };
        assert!(astray(0.0) < 1e-6, "{}", astray(0.0));
        assert!(astray(0.3) > 0.2, "{}", astray(0.3));
        assert!(astray(1.0) > 0.35, "{}", astray(1.0));
    }

    #[test]
    fn feathered_rows_end_unevenly_at_the_ends_asked_for() {
        let area = rect(40.0, 10.0);
        let feather = |start: bool, end: bool, outside: bool| FillParams {
            feather: Feather {
                depth: 2.0,
                start,
                end,
                outside,
            },
            ..FillParams::default()
        };
        let spread =
            |at: &[f64]| at.iter().copied().fold(f64::MIN, f64::max) - at.iter().copied().fold(f64::MAX, f64::min);
        for (start, end, outside) in [
            (true, true, false),
            (true, false, false),
            (false, true, false),
            (true, true, true),
            (false, true, true),
        ] {
            let p = feather(start, end, outside);
            let sewn = fill(&area, &p);
            assert_eq!(sewn.len(), 1);
            assert_eq!(fill(&area, &p), sewn);
            let ends = ends(&sewn[0]);
            assert_eq!(ends.len(), 40);
            let lefts: Vec<f64> = ends.iter().map(|e| e.0).collect();
            let rights: Vec<f64> = ends.iter().map(|e| e.1).collect();
            // A feathered end is anywhere up to the depth short of the
            // outline, or past it; one that isn't is on the outline.
            let (near, far) = if outside { (-2.0, 0.0) } else { (0.0, 2.0) };
            if start {
                assert!(
                    lefts.iter().all(|x| (near - 1e-9..=far + 1e-9).contains(x)),
                    "{lefts:?}"
                );
                assert!(spread(&lefts) > 1.4, "{}", spread(&lefts));
            } else {
                assert!(lefts.iter().all(|x| x.abs() < 1e-9), "{lefts:?}");
            }
            if end {
                assert!(
                    rights.iter().all(|x| (near - 1e-9..=far + 1e-9).contains(&(40.0 - x))),
                    "{rights:?}"
                );
                assert!(spread(&rights) > 1.4, "{}", spread(&rights));
            } else {
                assert!(rights.iter().all(|x| (x - 40.0).abs() < 1e-9), "{rights:?}");
            }
            // Each turn of the thread is one tip: the next row starts
            // beside where the last ended, a row down and no further.
            let rows = in_rows(&sewn[0]);
            for pair in rows.windows(2) {
                let (last, first) = (pair[0][pair[0].len() - 1], pair[1][0]);
                assert!(last.distance(first) < 0.25 + 1e-9, "{last:?} {first:?}");
            }
            assert!(longest(&sewn[0]) <= 3.0 + 1e-9);
        }
        // A narrow shape keeps half of every row, whatever the depth.
        let deep = FillParams {
            feather: Feather {
                depth: 5.0,
                start: true,
                end: true,
                outside: false,
            },
            ..FillParams::default()
        };
        let narrow = fill(&rect(2.0, 10.0), &deep);
        assert_eq!(narrow.len(), 1);
        for (left, right) in ends(&narrow[0]) {
            assert!(right - left >= 1.0 - 1e-9, "{left} {right}");
            assert!(left >= -1e-9 && right <= 2.0 + 1e-9);
        }
        // Past the outline, two ends across a gap stop short of meeting.
        let square = |x: f64| vec![pt(x, 0.0), pt(x + 10.0, 0.0), pt(x + 10.0, 10.0), pt(x, 10.0)];
        let apart = Area::from_rings(&[square(0.0), square(11.0)], FillRule::EvenOdd);
        let sewn = fill(
            &apart,
            &FillParams {
                feather: Feather {
                    outside: true,
                    ..deep.feather
                },
                ..FillParams::default()
            },
        );
        assert_eq!(sewn.len(), 2);
        let (first, second) = (ends(&sewn[0]), ends(&sewn[1]));
        assert!(first.iter().all(|e| e.1 <= 10.25 + 1e-9), "{first:?}");
        assert!(second.iter().all(|e| e.0 >= 10.75 - 1e-9), "{second:?}");
        // (And into open cloth as far as the depth.)
        assert!(first.iter().any(|e| e.0 < -3.0) && second.iter().any(|e| e.1 > 24.0));
    }

    #[test]
    fn the_solid_part_of_a_feathered_fill_is_what_every_row_covers() {
        let area = rect(40.0, 10.0);
        let feather = |start: bool, end: bool, outside: bool, angle: f64| FillParams {
            angle,
            feather: Feather {
                depth: 2.0,
                start,
                end,
                outside,
            },
            ..FillParams::default()
        };
        let boxed = |p: &FillParams| {
            let b = solid(&area, p).bounds();
            [b.min.x, b.min.y, b.max.x, b.max.y].map(|v| (v * 100.0).round() / 100.0)
        };
        // No feather, or one past the outline: the area itself.
        assert_eq!(boxed(&FillParams::default()), [0.0, 0.0, 40.0, 10.0]);
        assert_eq!(boxed(&feather(true, true, true, 0.0)), [0.0, 0.0, 40.0, 10.0]);
        // Inside: less the depth at each feathered end, along the rows.
        assert_eq!(boxed(&feather(true, true, false, 0.0)), [2.0, 0.0, 38.0, 10.0]);
        assert_eq!(boxed(&feather(true, false, false, 0.0)), [2.0, 0.0, 40.0, 10.0]);
        assert_eq!(boxed(&feather(false, true, false, 0.0)), [0.0, 0.0, 38.0, 10.0]);
        // (Rows that run down the cloth start at the top.)
        let down = std::f64::consts::FRAC_PI_2;
        assert_eq!(boxed(&feather(true, false, false, down)), [0.0, 2.0, 40.0, 10.0]);
        // Every row of the fill covers it.
        let p = feather(true, true, false, 0.0);
        for (left, right) in ends(&fill(&area, &p)[0]) {
            assert!(left <= 2.0 + 1e-9 && right >= 38.0 - 1e-9);
        }
    }

    #[test]
    fn a_feather_is_at_the_fills_own_outline_and_not_where_its_area_was_cut() {
        // A fill 60 by 20 with 10 cut out of its middle from top to
        // bottom, as what's sewn over a fill cuts it: two parts, each
        // row of which has one end on the fill's own outline and one at
        // the cut.
        let whole = rect(60.0, 20.0);
        let left = whole.difference(&Area::rect(Rect::new(pt(25.0, -1.0), pt(35.0, 21.0))));
        let feather = |outside: bool, own: Option<&Area>| FillParams {
            feather: Feather {
                depth: 2.0,
                start: true,
                end: true,
                outside,
            },
            own: own.cloned(),
            ..FillParams::default()
        };
        let most = |all: &[f64]| all.iter().copied().fold(f64::MIN, f64::max);
        let (untold, told) = (
            fill(&left, &feather(false, None)),
            fill(&left, &feather(false, Some(&whole))),
        );
        assert_eq!((untold.len(), told.len()), (2, 2));
        // How far short of the cut each row stops, and where each ends
        // at the fill's own outline.
        let at_cut = |sewn: &[Vec<Point>]| -> Vec<f64> {
            let (first, second) = (ends(&sewn[0]), ends(&sewn[1]));
            (first.iter().map(|e| 25.0 - e.1))
                .chain(second.iter().map(|e| e.0 - 35.0))
                .collect()
        };
        let at_own = |sewn: &[Vec<Point>]| -> Vec<f64> {
            let (first, second) = (ends(&sewn[0]), ends(&sewn[1]));
            (first.iter().map(|e| e.0))
                .chain(second.iter().map(|e| 60.0 - e.1))
                .collect()
        };
        // Not told its outline, it takes what it's given for the whole
        // of it, and is as ragged at the cut as at its own ends.
        assert!(most(&at_cut(&untold)) > 1.4, "{:?}", at_cut(&untold));
        // Told, every row goes to the cut; and at its own outline each
        // ends where it did, to the last place, as ragged as before.
        assert!(
            at_cut(&told).iter().all(|short| short.abs() < 1e-9),
            "{:?}",
            at_cut(&told)
        );
        assert_eq!(at_own(&told), at_own(&untold));
        assert!(most(&at_own(&told)) > 1.4 && at_own(&told).iter().all(|short| *short > -1e-9));
        // The part every row covers goes to the cut with them.
        let boxes = |p: &FillParams| {
            let mut all: Vec<[f64; 4]> = (solid(&left, p).polygons.iter())
                .map(|part| {
                    let b = part.bounds();
                    [b.min.x, b.min.y, b.max.x, b.max.y].map(|v| (v * 100.0).round() / 100.0)
                })
                .collect();
            all.sort_by(|a, b| a[0].total_cmp(&b[0]));
            all
        };
        assert_eq!(
            boxes(&feather(false, None)),
            [[2.0, 0.0, 23.0, 20.0], [37.0, 0.0, 58.0, 20.0]]
        );
        assert_eq!(
            boxes(&feather(false, Some(&whole))),
            [[2.0, 0.0, 25.0, 20.0], [35.0, 0.0, 58.0, 20.0]]
        );
        // A feather past the outline is as it was, told or not; and so
        // is a fill nothing was cut out of.
        assert_eq!(
            fill(&left, &feather(true, Some(&whole))),
            fill(&left, &feather(true, None))
        );
        assert_eq!(
            fill(&whole, &feather(false, Some(&whole))),
            fill(&whole, &feather(false, None))
        );
        assert_eq!(
            solid(&whole, &feather(false, Some(&whole))),
            solid(&whole, &feather(false, None))
        );

        // Rows on a slant, and along a line with corners in it: no
        // cloth is left bare along the cut (how far the nearest thread
        // is from places just inside it, all the way down), and away
        // from the cut every needle point is where it was.
        let bent = vec![
            pt(-5.0, 6.0),
            pt(15.0, 3.0),
            pt(30.0, 12.0),
            pt(45.0, 8.0),
            pt(65.0, 14.0),
        ];
        let sharp = vec![
            pt(-5.0, 2.0),
            pt(11.7, 2.0),
            pt(18.3, 14.0),
            pt(40.1, 14.0),
            pt(47.9, 3.0),
            pt(65.0, 3.0),
        ];
        for (angle, guide) in [(0.6, None), (-0.5, None), (0.0, Some(bent)), (1.0, Some(sharp))] {
            let p = |own: Option<&Area>| FillParams {
                angle,
                guide: guide.clone(),
                ..feather(false, own)
            };
            let (untold, told) = (fill(&left, &p(None)), fill(&left, &p(Some(&whole))));
            let bare = |sewn: &[Vec<Point>]| {
                let places = [24.9, 35.1]
                    .into_iter()
                    .flat_map(|x| (0..=64).map(move |k| pt(x, 2.0 + k as f64 * 0.25)));
                let far = places.map(|at| {
                    (sewn.iter())
                        .filter_map(|line| crate::geom::polyline::nearest(line, at))
                        .map(|near| near.distance)
                        .fold(f64::MAX, f64::min)
                });
                far.fold(0.0, f64::max)
            };
            assert!(bare(&untold) > 0.8, "{angle}: {}", bare(&untold));
            assert!(bare(&told) < 0.3, "{angle}: {}", bare(&told));
            let away = |sewn: &[Vec<Point>]| -> Vec<Point> {
                (sewn.iter().flatten().copied())
                    .filter(|q| q.x < 19.0 || q.x > 41.0)
                    .collect()
            };
            assert!(away(&told).len() > 1000);
            assert_eq!(away(&told), away(&untold), "{angle}");
        }
    }
}
