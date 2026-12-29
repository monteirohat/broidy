//! A satin's columns that meet, sewn as one length of thread (since
//! 0.3.16), as they're sewn by hand: an H, an E or a K with no cut.
//!
//! Where a column's end meets another column, part way along it or at
//! one of its ends, the two meet at a place, and each column is cut at
//! the places along it into stretches. The places, and the stretches
//! between them, are a graph; the columns are sewn by a walk over it
//! from where the needle comes in: down each stretch with its underlay
//! alone (or a walk down its middle where it has none) to what lies
//! beyond, and back up it in satin once that's sewn, so that thread is
//! only ever carried under satin that's still to be sewn. A stretch
//! that leads to a place reached another way is sewn out and back, and
//! one that comes back to where it began (a small Q's ring, open where
//! its tail crosses it) whole, where that takes no walk down its
//! middle. Where the needle is to leave the columns somewhere else than
//! where it came in, each stretch on the way there is sewn once, whole,
//! once all that branches off before it is. The stretches of a column
//! meet with no stitch across between them, so it looks whole.

use super::{Lid, MEETS, lid_of};
use crate::geom::{Point, Rect, distance_to_segment, polyline};
use crate::stitch::satin::{Rails, SatinParams, end_toward, top_alone, underlay_alone, underlay_crosses};
use crate::stitch::{Layer, Piece};

/// How near another column a column's end is to meet it, mm: one that
/// butts against another runs on into it, and two either side of a
/// join run on over it, so a column that meets another touches it. (A
/// small letter's columns that don't meet may lie closer to one another
/// than the needle's place is taken to be on one, [`MEETS`].)
const TOUCH: f64 = 0.25;
/// Places along a column nearer each other than this, mm, are one: a
/// stretch so short between two would be all ends.
const APART: f64 = 2.0 * MEETS;
/// The least a pass's top is brought back along its last stitch, mm,
/// and the least that brings it nearer where it goes on to.
const BACK: f64 = 0.3;

/// A stretch of one of the columns, from one place to another.
#[derive(Clone, Debug, PartialEq)]
struct Stretch {
    /// Which column (its place in [`Branches::columns`]).
    column: usize,
    /// How far along the column it begins and ends (see
    /// [`Rails::span`]).
    from: f64,
    to: f64,
    /// The places at its beginning and at its end.
    ends: [usize; 2],
}

impl Stretch {
    /// The place at its other end from `place`.
    fn beyond(&self, place: usize) -> usize {
        if self.ends[0] == place {
            self.ends[1]
        } else {
            self.ends[0]
        }
    }
}

/// How a stretch is sewn as the walk passes along it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pass {
    /// Its underlay alone, on the way to what lies beyond it.
    Under,
    /// Its top, on the way back, once that's sewn.
    Top,
    /// Underlay and top, on the way to where the needle leaves.
    Whole,
}

/// One pass of the walk: along which stretch, from its end, and how.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Step {
    stretch: usize,
    backward: bool,
    pass: Pass,
}

/// One pass of the walk sewn: its needle points, the layer of each,
/// what its top covers once it's sewn, and the column it's of.
pub(super) struct Sewing {
    pub points: Vec<Point>,
    pub layers: Vec<Layer>,
    pub lid: Option<Lid>,
    pub column: usize,
    /// It goes on along the column the pass before it was of, in an
    /// object told where to start or to end: the thread from that one
    /// to this lies within the column, under its top still to come or
    /// under this pass's own first stitch, and is sewn straight on
    /// where there's no cloth known to carry it over.
    pub led: bool,
    /// It's sewn after another pass of the same walk (since 0.4.1):
    /// where no way over cloth is found from that one to this, the
    /// thread is sewn straight on where all of it lies under satin of
    /// the walk still to come, and isn't cut.
    pub follows: bool,
}

/// Columns of a satin that meet, one to another: the places where they
/// do, and where each is cut by them.
#[derive(Clone, Debug)]
pub(super) struct Branches {
    /// The pieces of the group they are, by their place in it: a column
    /// each.
    pub pieces: Vec<usize>,
    columns: Vec<(Rails, SatinParams)>,
    /// Each column's places, in order along it: how far along, and
    /// which place. The first is at its start and the last at its end.
    cuts: Vec<Vec<(f64, usize)>>,
    /// Where each place is.
    places: Vec<Point>,
    /// Each column's middle, with half its width at each point (see
    /// [`Rails::middle_line`]), and a box round them all, widths and
    /// all: to tell how far a place is from the columns.
    middles: Vec<Vec<(Point, f64)>>,
    bounds: Rect,
    /// They're the pieces of a satin divided at its corners, which end
    /// in points: of the stretches that leave a place, the one whose
    /// end lies furthest from it is sewn last, so the needle comes back
    /// from the others near where each next one begins.
    pointed: bool,
    /// The object they're of is told where to start or to end (see
    /// [`Sewing::led`]).
    told: bool,
}

/// The columns among `pieces` that meet others, a [`Branches`] for each
/// lot that meet one another where they branch: what's sewn of them is
/// one walk. (A column that meets no other is in none, nor are those
/// that only meet end to end: unless `chains`, for a satin divided at
/// its corners (see [`crate::model::SatinCorners::Divided`]), whose
/// pieces meet end to end, a V's two, or an M's two uprights and two
/// diagonals, and are one walk as well.) `told`: where the object is
/// told to start and to end (since 0.4.1): columns one of those places
/// is part way along are a lot too, though they only meet end to end,
/// and so is a column by itself: sewn as a walk, it's entered or left
/// at that place, and not at one of its ends with the thread cut, or
/// carried over it, to get there.
pub(super) fn find(pieces: &[Piece], chains: bool, told: &[Point]) -> Vec<Branches> {
    let columns: Vec<(usize, &(Rails, SatinParams))> = (pieces.iter().enumerate())
        .filter_map(|(i, piece)| piece.column.as_deref().map(|column| (i, column)))
        .collect();
    if columns.is_empty() || (columns.len() < 2 && told.is_empty()) {
        return Vec::new();
    }
    let spans: Vec<f64> = columns.iter().map(|(_, (rails, _))| rails.span()).collect();
    let about: Vec<Rect> = (columns.iter())
        .map(|(_, (rails, _))| {
            polyline::bounds(&rails.a)
                .union(polyline::bounds(&rails.b))
                .inflated(MEETS)
        })
        .collect();
    let at_end = |c: usize, end: usize| if end == 0 { 0.0 } else { spans[c] };
    // Where each column's ends meet another: which end, and how far
    // along the other.
    let mut met: Vec<((usize, usize), (usize, f64))> = Vec::new();
    for (c, (_, (rails, _))) in columns.iter().enumerate() {
        for end in 0..2 {
            let p = rails.middle_at(at_end(c, end));
            // (A piece of a divided satin may end along the letter's
            // outline, beside the piece it meets and not on it: it
            // meets what either corner of its end touches.)
            let corners = [&rails.a, &rails.b].map(|side| if end == 0 { side.first() } else { side.last() });
            for (d, (_, (other, _))) in columns.iter().enumerate() {
                if d == c {
                    continue;
                }
                let touch = |p: Point| {
                    (about[d].contains(p))
                        .then(|| other.along(p))
                        .filter(|&(_, off)| off <= TOUCH)
                };
                let at = touch(p).or_else(|| {
                    (corners.iter().flatten())
                        .filter(|_| chains)
                        .find_map(|&&corner| touch(corner))
                });
                if let Some((at, _)) = at {
                    met.push(((c, end), (d, at)));
                }
            }
        }
    }
    if met.is_empty() && told.is_empty() {
        return Vec::new();
    }
    // Two that run into each other, each one's end on the other (a
    // serif and the arm that ends in it), meet at the end of the one
    // where the other's end is near it, and that one isn't cut there.
    let ends: Vec<(usize, usize, f64)> = (met.iter())
        .map(|((c, end), (d, _))| (*c, *d, at_end(*c, *end)))
        .collect();
    for ((c, _), (d, at)) in &mut met {
        let (c, d, here) = (*c, *d, *at);
        let nearest = (ends.iter())
            .filter(|(own, other, end)| *own == d && *other == c && (end - here).abs() <= APART)
            .min_by(|a, b| (a.2 - here).abs().total_cmp(&(b.2 - here).abs()));
        if let Some(&(.., end)) = nearest {
            *at = end;
        }
    }
    // Each column's places: its ends, and where others meet it.
    let mut cuts: Vec<Vec<f64>> = spans.iter().map(|span| vec![0.0, *span]).collect();
    for (_, (d, at)) in &met {
        cuts[*d].push(*at);
    }
    let cuts: Vec<Vec<f64>> = (cuts.into_iter().zip(&spans))
        .map(|(cut, span)| merged(cut, *span))
        .collect();
    // Each of them a knot, those that meet tied together.
    let firsts: Vec<usize> = (cuts.iter())
        .scan(0, |count, cut| {
            let first = *count;
            *count += cut.len();
            Some(first)
        })
        .collect();
    let knot = |d: usize, at: f64| {
        let nearest = (0..cuts[d].len()).min_by(|a, b| (cuts[d][*a] - at).abs().total_cmp(&(cuts[d][*b] - at).abs()));
        firsts[d] + nearest.unwrap_or(0)
    };
    let knots = firsts.last().unwrap() + cuts.last().unwrap().len();
    let mut tied = Sets::new(knots);
    for ((c, end), (d, at)) in &met {
        tied.join(knot(*c, at_end(*c, *end)), knot(*d, *at));
    }
    // And each column's knots tied to one another, for the lots that
    // meet one another.
    let mut lots = tied.clone();
    for (d, cut) in cuts.iter().enumerate() {
        for k in 1..cut.len() {
            lots.join(firsts[d], firsts[d] + k);
        }
    }
    let mut found: Vec<Branches> = Vec::new();
    let mut lot_of: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    let mut place_of: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    // (The places' points, summed, and how many: a place is where its
    // knots are, on average.)
    let mut sums: Vec<Vec<(Point, f64)>> = Vec::new();
    for (d, cut) in cuts.iter().enumerate() {
        let lot = *lot_of.entry(lots.root(firsts[d])).or_insert_with(|| {
            found.push(Branches {
                pieces: Vec::new(),
                columns: Vec::new(),
                cuts: Vec::new(),
                places: Vec::new(),
                middles: Vec::new(),
                bounds: Rect::EMPTY,
                pointed: chains,
                told: !told.is_empty(),
            });
            sums.push(Vec::new());
            found.len() - 1
        });
        let branches = &mut found[lot];
        let rails = &columns[d].1.0;
        let mut placed: Vec<(f64, usize)> = Vec::with_capacity(cut.len());
        for (k, at) in cut.iter().enumerate() {
            let place = *place_of.entry(tied.root(firsts[d] + k)).or_insert_with(|| {
                sums[lot].push((Point::ZERO, 0.0));
                sums[lot].len() - 1
            });
            let sum = &mut sums[lot][place];
            *sum = (sum.0 + rails.middle_at(*at), sum.1 + 1.0);
            placed.push((*at, place));
        }
        let middle = rails.middle_line();
        for (point, half) in &middle {
            branches.bounds = (branches.bounds).union(Rect::centered(*point, 2.0 * half, 2.0 * half));
        }
        branches.pieces.push(columns[d].0);
        branches.columns.push(columns[d].1.clone());
        branches.cuts.push(placed);
        branches.middles.push(middle);
    }
    for (branches, sums) in found.iter_mut().zip(sums) {
        branches.places = sums.into_iter().map(|(sum, count)| sum / count).collect();
    }
    // Only where they branch: columns that meet end to end, in a line
    // or a ring (a centerline's legs at its corners, an L, a V, an O),
    // are sewn one after another as they always were, but the pieces
    // of a satin divided at its corners, and those the object is told
    // to start or to end part way along.
    found.retain(|lot| lot.branch() || (chains && lot.columns.len() > 1) || told.iter().any(|at| lot.partway(*at)));
    found
}

/// A column's places along it, in order, as how far along each is: its
/// ends, and between them those nearer each other than [`APART`] made
/// one where they are on average; one as near an end (or within a
/// third of a short column's length of it) is the end.
fn merged(mut cuts: Vec<f64>, span: f64) -> Vec<f64> {
    cuts.sort_by(f64::total_cmp);
    let near_end = APART.min(span / 3.0);
    let mut kept = vec![0.0];
    let mut close: Vec<f64> = Vec::new();
    for at in cuts {
        if at < near_end || at > span - near_end {
            continue;
        }
        if close.last().is_some_and(|last| at - last >= APART) {
            kept.push(close.iter().sum::<f64>() / close.len() as f64);
            close.clear();
        }
        close.push(at);
    }
    if !close.is_empty() {
        kept.push(close.iter().sum::<f64>() / close.len() as f64);
    }
    kept.push(span);
    kept
}

/// Sets of knots tied together (a union-find).
#[derive(Clone)]
struct Sets(Vec<usize>);

impl Sets {
    fn new(count: usize) -> Sets {
        Sets((0..count).collect())
    }

    fn root(&self, mut knot: usize) -> usize {
        while self.0[knot] != knot {
            knot = self.0[knot];
        }
        knot
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        if a != b {
            self.0[a.max(b)] = a.min(b);
        }
    }
}

impl Branches {
    /// Whether more than two stretches meet at one of the places: a
    /// column met part way along, or three that meet at their ends.
    fn branch(&self) -> bool {
        let mut meet = vec![0; self.places.len()];
        for cut in &self.cuts {
            for (k, (_, place)) in cut.iter().enumerate() {
                meet[*place] += if k == 0 || k == cut.len() - 1 { 1 } else { 2 };
            }
        }
        self.columns.len() > 1 && meet.iter().any(|count| *count > 2)
    }

    /// How far `p` is from the nearest of the columns, mm: nothing,
    /// on one.
    pub(super) fn far(&self, p: Point) -> f64 {
        let mut least = f64::INFINITY;
        for middle in &self.middles {
            for two in middle.windows(2) {
                let ((from, half), (to, other)) = (two[0], two[1]);
                let (off, share) = distance_to_segment(p, from, to);
                least = least.min((off - (half + (other - half) * share)).max(0.0));
            }
        }
        least
    }

    /// Of `points`, the one nearest the columns.
    pub(super) fn nearest(&self, points: impl Iterator<Item = Point>) -> Option<Point> {
        // (Nearest the box round them first: none further from that
        // than one is from the columns can be nearer them.)
        let outside = |p: Point| {
            let x = (self.bounds.min.x - p.x).max(p.x - self.bounds.max.x).max(0.0);
            let y = (self.bounds.min.y - p.y).max(p.y - self.bounds.max.y).max(0.0);
            x.hypot(y)
        };
        let mut by_box: Vec<(f64, Point)> = points.map(|p| (outside(p), p)).collect();
        by_box.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut best: Option<(f64, Point)> = None;
        for (least, p) in by_box {
            if best.is_some_and(|(far, _)| least > far) {
                break;
            }
            let far = self.far(p);
            if best.is_none_or(|(nearest, _)| far < nearest) {
                best = Some((far, p));
            }
        }
        best.map(|(_, p)| p)
    }

    /// The places where the columns meet, and where they end.
    pub(super) fn places(&self) -> &[Point] {
        &self.places
    }

    /// Whether `p` is on one of the columns, or as near as meets it.
    pub(super) fn touches(&self, p: Point) -> bool {
        self.far(p) <= MEETS
    }

    /// Whether `p` is part way along one of the columns: on it, and
    /// further than [`APART`] from every place there is along a column
    /// it's on, so that a walk entered or left at `p` cuts the column
    /// in two there (see [`Branches::place_at`]).
    pub(super) fn partway(&self, p: Point) -> bool {
        if !self.bounds.inflated(MEETS).contains(p) {
            return false;
        }
        let mut on = false;
        for (c, (rails, _)) in self.columns.iter().enumerate() {
            let (at, off) = rails.along(p);
            if off > MEETS {
                continue;
            }
            if self.cuts[c].iter().any(|(cut, _)| (cut - at).abs() <= APART) {
                return false;
            }
            on = true;
        }
        on
    }

    /// The place on the columns nearest `p`: where `p` is on one of
    /// them, the place along it nearest there, if that's no further than
    /// [`APART`], or else a new place where the column is cut there; off
    /// them all, the nearest place there is.
    fn place_at(&mut self, p: Point) -> usize {
        // (Of the columns it's on, which, how far along, and the place
        // there nearest it, and how far that is.)
        let mut on: Vec<(usize, f64, usize, f64)> = Vec::new();
        for (c, (rails, _)) in self.columns.iter().enumerate() {
            let (at, off) = rails.along(p);
            if off > MEETS {
                continue;
            }
            let cut = &self.cuts[c];
            if let Some(k) = (0..cut.len()).min_by(|a, b| (cut[*a].0 - at).abs().total_cmp(&(cut[*b].0 - at).abs())) {
                on.push((c, at, k, (cut[k].0 - at).abs() + off));
            }
        }
        if let Some(&(c, _, k, _)) = (on.iter())
            .filter(|(c, at, k, _)| (self.cuts[*c][*k].0 - at).abs() <= APART)
            .min_by(|a, b| a.3.total_cmp(&b.3))
        {
            return self.cuts[c][k].1;
        }
        if let Some(&(c, at, ..)) = on.iter().min_by(|a, b| a.3.total_cmp(&b.3)) {
            let place = self.places.len();
            self.places.push(self.columns[c].0.middle_at(at));
            let cut = &mut self.cuts[c];
            let k = cut.partition_point(|(along, _)| *along < at);
            cut.insert(k, (at, place));
            return place;
        }
        (0..self.places.len())
            .min_by(|a, b| self.places[*a].distance(p).total_cmp(&self.places[*b].distance(p)))
            .unwrap_or(0)
    }

    fn stretches(&self) -> Vec<Stretch> {
        (self.cuts.iter().enumerate())
            .flat_map(|(column, cut)| {
                cut.windows(2).map(move |two| Stretch {
                    column,
                    from: two[0].0,
                    to: two[1].0,
                    ends: [two[0].1, two[1].1],
                })
            })
            .collect()
    }

    /// The walk over the columns' stretches from the place `from` to
    /// the place `to`: each stretch's passes, in the order they're sewn.
    /// Where it's not said where it's to end, it ends where it takes
    /// least thread carried under the columns: a stretch on the way
    /// from where it begins to where it ends is sewn once, whole, and
    /// one off the way is gone down and back up; the column's own
    /// underlay takes the needle down and its top back up where it has
    /// a line down its middle (or a zigzag), and where it hasn't (or has
    /// both), a walk down its middle does, and it's sewn whole without.
    fn walk(&self, stretches: &[Stretch], from: usize, to: Option<usize>) -> Vec<Step> {
        let mut meets: Vec<Vec<usize>> = vec![Vec::new(); self.places.len()];
        for (k, stretch) in stretches.iter().enumerate() {
            meets[stretch.ends[0]].push(k);
            if stretch.ends[1] != stretch.ends[0] {
                meets[stretch.ends[1]].push(k);
            }
        }
        // The stretch each place is first reached by, nearest first from
        // where the walk begins.
        let mut reached: Vec<Option<usize>> = vec![None; self.places.len()];
        // (And how much less is walked, mm, where the walk ends there.)
        let mut saved = vec![0.0; self.places.len()];
        let mut seen = vec![false; self.places.len()];
        seen[from] = true;
        let mut queue = std::collections::VecDeque::from([from]);
        while let Some(place) = queue.pop_front() {
            for &k in &meets[place] {
                let stretch = &stretches[k];
                let beyond = stretch.beyond(place);
                if !seen[beyond] {
                    seen[beyond] = true;
                    reached[beyond] = Some(k);
                    let walked = stretch.to - stretch.from;
                    let whole = if underlay_crosses(&self.columns[stretch.column].1) {
                        -walked
                    } else {
                        walked
                    };
                    saved[beyond] = saved[place] + whole;
                    queue.push_back(beyond);
                }
            }
        }
        let to = to.unwrap_or_else(|| {
            (0..self.places.len())
                .filter(|place| seen[*place] && saved[*place] > saved[from] + 1e-9)
                .max_by(|a, b| saved[*a].total_cmp(&saved[*b]))
                .unwrap_or(from)
        });
        // The way on from each place on the way to where it ends.
        let mut way_on: Vec<Option<usize>> = vec![None; self.places.len()];
        let mut place = to;
        while place != from {
            let Some(k) = reached[place] else { break };
            let back = stretches[k].beyond(place);
            way_on[back] = Some(k);
            place = back;
        }
        // How far each stretch's ends lie from the places they're at.
        let off: Vec<[f64; 2]> = (stretches.iter())
            .map(|stretch| {
                if !self.pointed {
                    return [0.0; 2];
                }
                let rails = &self.columns[stretch.column].0;
                [
                    rails.middle_at(stretch.from).distance(self.places[stretch.ends[0]]),
                    rails.middle_at(stretch.to).distance(self.places[stretch.ends[1]]),
                ]
            })
            .collect();
        let mut walk = Walk {
            stretches,
            off: &off,
            meets: &meets,
            reached: &reached,
            way_on: &way_on,
            crosses: (stretches.iter())
                .map(|stretch| underlay_crosses(&self.columns[stretch.column].1))
                .collect(),
            done: vec![false; stretches.len()],
            steps: Vec::new(),
        };
        walk.visit(from, None);
        walk.steps
    }

    /// The columns sewn as one walk, entered at the place nearest
    /// `enter` and left at the one nearest `leave` (or, without, where
    /// it takes least: see [`Branches::walk`]), the last stitch ending
    /// on the side nearer `then`, where the needle goes on to: each
    /// pass along a stretch.
    pub(super) fn sewn(&self, enter: Point, leave: Option<Point>, then: Option<Point>) -> Vec<Sewing> {
        let mut branches = self.clone();
        let from = branches.place_at(enter);
        let to = leave.map(|leave| branches.place_at(leave));
        let stretches = branches.stretches();
        let steps = branches.walk(&stretches, from, to);
        let mut sewn: Vec<Sewing> = Vec::with_capacity(steps.len());
        for step in steps {
            let stretch = &stretches[step.stretch];
            let (rails, params) = &branches.columns[stretch.column];
            let Some(part) = rails.stretch(stretch.from, stretch.to) else {
                continue;
            };
            // (Squared across at the column's own ends, and not where it
            // goes on in another stretch.)
            let ends = [stretch.from <= 1e-9, stretch.to >= rails.span() - 1e-9];
            let top = |sewn: &mut Vec<(Point, Layer)>| {
                sewn.extend(
                    top_alone(&part, params, step.backward, ends)
                        .into_iter()
                        .map(|p| (p, Layer::Top)),
                );
            };
            let points = match step.pass {
                Pass::Under => underlay_alone(&part, params, step.backward, true),
                Pass::Top => {
                    let mut sewn = Vec::new();
                    top(&mut sewn);
                    sewn
                }
                Pass::Whole => {
                    let mut sewn = underlay_alone(&part, params, step.backward, false);
                    top(&mut sewn);
                    sewn
                }
            };
            if points.len() < 2 {
                continue;
            }
            // The pass before ends on the side of its column nearer
            // where this one begins.
            if let Some(before) = sewn.last_mut() {
                let split = branches.columns[before.column].1.split;
                end_on_side(before, points[0].0, split, true, branches.pointed);
            }
            let (points, layers): (Vec<Point>, Vec<Layer>) = points.into_iter().unzip();
            let led = branches.told && sewn.last().is_some_and(|before| before.column == stretch.column);
            sewn.push(Sewing {
                led,
                follows: !sewn.is_empty(),
                lid: (step.pass != Pass::Under).then(|| {
                    let top: Vec<Point> = (points.iter().zip(&layers))
                        .filter(|(_, layer)| **layer == Layer::Top)
                        .map(|(p, _)| *p)
                        .collect();
                    lid_of(top)
                }),
                points,
                layers,
                column: stretch.column,
            });
        }
        if let (Some(last), Some(then)) = (sewn.last_mut(), then) {
            let split = branches.columns[last.column].1.split;
            end_on_side(last, then, split, false, branches.pointed);
        }
        sewn
    }

    /// The pieces' places in the group, in the order their columns' top
    /// is first sewn in `sewn`.
    pub(super) fn in_order(&self, sewn: &[Sewing]) -> Vec<usize> {
        let mut order: Vec<usize> = Vec::with_capacity(self.pieces.len());
        for sewing in sewn.iter().filter(|sewing| sewing.lid.is_some()) {
            let piece = self.pieces[sewing.column];
            if !order.contains(&piece) {
                order.push(piece);
            }
        }
        order
    }
}

/// A pass whose top ends where it does made to end as near `toward`,
/// where the needle goes on to, as its last stitch lets it: on the side
/// of its column nearer there (one stitch more across, where that's
/// nearer: see [`end_toward`]); and, where it's to go on along the
/// columns (`back`), brought back along that stitch to the place on it
/// nearest there, so that the thread to the next pass, which lies on
/// what's sewn, is short. (The stitch back lies on the one before it.)
/// Of a satin divided at its corners (`pointed`), whose next pass may
/// begin as a point at the column's side, a last stitch that's split is
/// sewn back across as well, part by part: a column wide enough to be
/// split is too wide for the thread to cross it in sight.
fn end_on_side(sewing: &mut Sewing, toward: Point, split: f64, back: bool, pointed: bool) {
    let mut sewn: Vec<(Point, Layer)> = (sewing.points.iter().copied())
        .zip(sewing.layers.iter().copied())
        .collect();
    end_toward(&mut sewn, toward, split);
    if pointed
        && split > 0.0
        && sewn.len() == sewing.points.len()
        && let Some(&(last, Layer::Top)) = sewn.last()
    {
        let n = sewn.len();
        let other = (n.saturating_sub(4)..n - 1)
            .filter(|&i| sewn[i].1 == Layer::Top)
            .max_by(|a, b| sewn[*a].0.distance(last).total_cmp(&sewn[*b].0.distance(last)));
        if let Some(i) = other
            && sewn[i].0.distance(last) > split
            && toward.distance(sewn[i].0) + 0.3 < toward.distance(last)
        {
            let across: Vec<(Point, Layer)> = sewn[i..n - 1].iter().rev().copied().collect();
            sewn.extend(across);
        }
    }
    if back && let [.., (from, Layer::Top), (last, Layer::Top)] = sewn[..] {
        let (_, share) = distance_to_segment(toward, from, last);
        let at = from.lerp(last, share);
        if at.distance(last) >= BACK && toward.distance(at) + BACK < toward.distance(last) {
            sewn.push((at, Layer::Top));
        }
    }
    if sewn.len() == sewing.points.len() {
        return;
    }
    (sewing.points, sewing.layers) = sewn.into_iter().unzip();
    if sewing.lid.is_some() {
        sewing.lid = Some(lid_of(
            (sewing.points.iter().zip(&sewing.layers))
                .filter(|(_, layer)| **layer == Layer::Top)
                .map(|(p, _)| *p)
                .collect(),
        ));
    }
}

/// The walk being made: what's known of the graph, and what's done.
struct Walk<'a> {
    stretches: &'a [Stretch],
    /// How far each stretch's ends lie from the places they're at:
    /// nothing, but for a satin divided at its corners.
    off: &'a [[f64; 2]],
    meets: &'a [Vec<usize>],
    reached: &'a [Option<usize>],
    way_on: &'a [Option<usize>],
    /// Whether each stretch's underlay, begun at one end, ends at the
    /// other (see [`underlay_crosses`]).
    crosses: Vec<bool>,
    done: Vec<bool>,
    steps: Vec<Step>,
}

impl Walk<'_> {
    /// All that's beyond `place` sewn, but the stretch it was come to by
    /// (`came_by`), and, on the way to where the walk ends, the needle
    /// taken on. The stretch of the same column as that one, going on
    /// past the place, is sewn last of what's beyond, so that the top
    /// of the one ends where the top of the other begins; and the way
    /// on after it.
    fn visit(&mut self, place: usize, came_by: Option<usize>) {
        let way_on = self.way_on[place];
        let column = came_by.map(|k| self.stretches[k].column);
        let goes_on = |k: &usize| Some(self.stretches[*k].column) == column;
        let mut stretches: Vec<usize> = (self.meets[place].iter().copied())
            .filter(|k| Some(*k) != way_on && !goes_on(k))
            .collect();
        // (The one that ends furthest from the place last.)
        let off = |k: &usize| self.off[*k][usize::from(self.stretches[*k].ends[0] != place)];
        stretches.sort_by(|a, b| off(a).total_cmp(&off(b)));
        stretches.extend((self.meets[place].iter().copied()).filter(|k| Some(*k) != way_on && goes_on(k)));
        stretches.extend(way_on);
        for k in stretches {
            if self.done[k] {
                continue;
            }
            self.done[k] = true;
            let stretch = &self.stretches[k];
            let beyond = stretch.beyond(place);
            let backward = stretch.ends[0] != place;
            let step = |pass: Pass, backward: bool| Step {
                stretch: k,
                backward,
                pass,
            };
            if Some(k) == way_on {
                self.steps.push(step(Pass::Whole, backward));
                self.visit(beyond, Some(k));
            } else if beyond == place && !self.crosses[k] {
                // A column whose ends meet (an O's) comes back by
                // itself, sewn whole, where that takes no walk down its
                // middle first.
                self.steps.push(step(Pass::Whole, backward));
            } else if beyond != place && self.reached[beyond] == Some(k) {
                self.steps.push(step(Pass::Under, backward));
                self.visit(beyond, Some(k));
                self.steps.push(step(Pass::Top, !backward));
            } else {
                // To a place reached another way: out and back.
                self.steps.push(step(Pass::Under, backward));
                self.steps.push(step(Pass::Top, !backward));
            }
        }
    }
}
