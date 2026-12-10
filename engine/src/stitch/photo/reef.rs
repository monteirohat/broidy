//! Reef: one thread wandering over the picture like coral, in a running
//! stitch. Where the photo is dark the line's loops lie close; where it's
//! light they open out. It never crosses itself, and it ends where it
//! began: one line, no trims. Far fewer stitches than Flash, and far
//! lighter on the cloth.
//!
//! How it's made: points are scattered over the picture, closer together
//! where it's darker; each is joined to some of its neighbours so that
//! they make a tree (no way round in a ring); and the line is the walk all
//! the way round that tree, a little off it, with its corners rounded.
//!
//! A photo object sews it anew whenever its frame or a setting changes,
//! so it's made in a time that grows only as the picture's points do, and
//! a picture keeps its last lines for the plans that change nothing of it.

use super::{Lines, MOST_STITCHES, PhotoError, Shading};
use crate::geom::{Point, delaunay::triangles};
use crate::model::{Image, ReefLine};
use crate::raster::{Picture, Tone};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::ops::RangeInclusive;
use std::sync::Arc;

/// How close the loops may be asked to lie, and how far apart.
pub const SPACING: RangeInclusive<f64> = 0.6..=3.0;
pub const OPEN: RangeInclusive<f64> = 2.0..=20.0;
/// How much [`ReefLine::detail`] can be.
pub const DETAIL: RangeInclusive<f64> = 0.0..=2.0;
/// How far around a point its surroundings go, for [`ReefLine::detail`].
const AROUND: f64 = 5.0;
/// No stitch is shorter than this.
const SHORTEST: f64 = 0.6;
/// A stitch is this much of the way from one loop to the next, so it can
/// go round the end of a passage.
const STITCH_OF_GAP: f64 = 0.75;
/// How far off its tree the line runs, as a share of how far apart the
/// tree's points are; and how far apart the line's loops then lie, on
/// the same measure (found by measuring: see the test).
const OFF: f64 = 0.3;
const GAP_OF_STEP: f64 = 0.74;
/// A piece of the subject with fewer points than this isn't sewn.
const FEWEST: usize = 6;
/// Two branches from one point are at a sharp angle when their
/// directions' dot product is more than this (55°).
const SHARP: f64 = 0.574;
/// Two points are joined only if they're no further apart than this
/// many of their steps, and no third point is within this much of its
/// step of the way between them.
const FARTHEST: f64 = 1.9;
const BESIDE: f64 = 0.72;
/// Where two branches are close, the line keeps this much of the way
/// between them to itself.
const ROOM: f64 = 0.4;
/// The fewest stitches a point of the tree comes to (the line goes down
/// one side of each branch and back up the other): a picture with more
/// than a third as many points as it may have stitches is refused before
/// they're joined.
const STITCHES_A_POINT: usize = 3;

/// A size to the thousandth of a millimetre. The line is made for that
/// size and no finer: a frame's sides measure a hair off what they were
/// set to once it's been moved, turned or saved, and the least
/// difference in the picture's tones is another line altogether. So a
/// photo that hasn't changed is the same line, whenever it's sewn.
fn whole_microns(mm: f64) -> f64 {
    (mm * 1000.0).round() / 1000.0
}

/// What a picture's Reef lines are kept by: the size they were sewn at
/// (see [`whole_microns`]) and every setting that shapes them.
fn key(size: (f64, f64), shading: Shading, background: Option<f64>, o: &ReefLine) -> Vec<u64> {
    vec![
        size.0.to_bits(),
        size.1.to_bits(),
        o.spacing.to_bits(),
        o.open.to_bits(),
        o.stitch.to_bits(),
        shading.contrast.to_bits(),
        u64::from(shading.dark_cloth),
        background.map_or(u64::MAX, f64::to_bits),
        o.detail.to_bits(),
        o.seed,
        o.winding.to_bits(),
    ]
}

/// A small deterministic random source (xorshift).
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng((seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)) | 1)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// 0 up to 1.
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// The picture as the line needs it: how far apart its loops lie at each
/// point, and where it may go.
struct Field<'a> {
    tone: &'a Tone,
    /// Which of the picture is sewn (of a point, mm from its top left):
    /// all of it, when nothing's said.
    keep: Option<&'a dyn Fn(Point) -> bool>,
    shading: Shading,
    o: &'a ReefLine,
    close: f64,
    open: f64,
}

impl<'a> Field<'a> {
    fn new(tone: &'a Tone, keep: Option<&'a dyn Fn(Point) -> bool>, shading: Shading, o: &'a ReefLine) -> Field<'a> {
        let close = o.spacing.clamp(*SPACING.start(), *SPACING.end());
        let open = o.open.clamp(*OPEN.start(), *OPEN.end()).max(close);
        Field {
            tone,
            keep,
            shading,
            o,
            close,
            open,
        }
    }

    /// How far apart the loops lie at a point: the thread hides as much
    /// of the cloth as the photo is dark there, between the least (loops
    /// far apart) and the most (close) it can.
    fn gap(&self, p: Point) -> f64 {
        let c = self.shading.cover(self.tone.at(p), 1.0);
        let (most, least) = (1.0 / self.close, 1.0 / self.open);
        1.0 / (least + (most - least) * c)
    }

    /// How far apart the tree's points are there.
    fn step(&self, p: Point) -> f64 {
        self.gap(p) / GAP_OF_STEP
    }

    /// How far from its neighbours a point of the tree there would be,
    /// if one may be there: in the picture and on what's sewn of it, far
    /// enough in for the line round it (which then stays inside a
    /// subject's edge, or a frame's outline, as it does the picture's).
    fn room(&self, p: Point) -> Option<f64> {
        /// Eight ways from a point, for looking round it.
        const ROUND: [(f64, f64); 8] = [
            (1.0, 0.0),
            (0.7, 0.7),
            (0.0, 1.0),
            (-0.7, 0.7),
            (-1.0, 0.0),
            (-0.7, -0.7),
            (0.0, -1.0),
            (0.7, -0.7),
        ];
        let step = self.step(p);
        let m = step * OFF * 1.2;
        (p.x >= m
            && p.y >= m
            && p.x <= self.tone.width - m
            && p.y <= self.tone.height - m
            && self
                .keep
                .is_none_or(|k| k(p) && ROUND.iter().all(|&(dx, dy)| k(p + Point::new(dx, dy) * m))))
        .then_some(step)
    }
}

/// A point of the tree: where, and how far from its neighbours.
#[derive(Clone, Copy)]
struct Node {
    p: Point,
    step: f64,
}

/// Points over the picture, each as far from the next as the picture
/// asks there (Bridson's scattering, with the distance changing). No
/// more than `most_points` of them: `None`, for a picture that asks more.
fn scatter(f: &Field, rng: &mut Rng, most_points: usize) -> Option<Vec<Node>> {
    const NONE: u32 = u32::MAX;
    let (w, h) = (f.tone.width, f.tone.height);
    let least = f.close / GAP_OF_STEP;
    let most = f.open / GAP_OF_STEP;
    let cell = least;
    let (cols, rows) = ((w / cell).ceil() as usize + 1, (h / cell).ceil() as usize + 1);
    // (A coarser grid, for how far apart the points near a place are.)
    let wide = most / 2.0;
    let (wcols, wrows) = ((w / wide).ceil() as usize + 1, (h / wide).ceil() as usize + 1);
    /// The points so far, and which are in each cell of a grid over the
    /// picture: a cell's last, and for each point the one before it there.
    /// And the widest step of the points in each cell of the coarser grid.
    struct Placed {
        nodes: Vec<Node>,
        last: Vec<u32>,
        before: Vec<u32>,
        widest: Vec<f64>,
    }
    let mut at = Placed {
        nodes: Vec::new(),
        last: vec![NONE; cols * rows],
        before: Vec::new(),
        widest: vec![0.0; wcols * wrows],
    };
    let mut active: Vec<u32> = Vec::new();
    let free = |at: &Placed, p: Point, step: f64| -> bool {
        // A point too near is within half its step and this one's: no
        // step is wider than `most`, and none near here wider than the
        // widest the coarser grid has around (far less, where the
        // picture's dark: fewer cells to look in).
        let reach = (step + most) / 2.0;
        let (c0, c1) = (
            ((p.x - reach) / wide).floor().max(0.0) as usize,
            (((p.x + reach) / wide) as usize).min(wcols - 1),
        );
        let (r0, r1) = (
            ((p.y - reach) / wide).floor().max(0.0) as usize,
            (((p.y + reach) / wide) as usize).min(wrows - 1),
        );
        let mut widest = 0f64;
        for r in r0..=r1 {
            for &s in &at.widest[r * wcols + c0..=r * wcols + c1] {
                widest = widest.max(s);
            }
        }
        let reach = (step + widest) / 2.0;
        let (c0, c1) = (
            ((p.x - reach) / cell).floor().max(0.0) as usize,
            (((p.x + reach) / cell) as usize).min(cols - 1),
        );
        let (r0, r1) = (
            ((p.y - reach) / cell).floor().max(0.0) as usize,
            (((p.y + reach) / cell) as usize).min(rows - 1),
        );
        for r in r0..=r1 {
            for &first in &at.last[r * cols + c0..=r * cols + c1] {
                let mut k = first;
                while k != NONE {
                    let q = at.nodes[k as usize];
                    if q.p.distance(p) < (step + q.step) / 2.0 {
                        return false;
                    }
                    k = at.before[k as usize];
                }
            }
        }
        true
    };
    let put = |at: &mut Placed, active: &mut Vec<u32>, p: Point, step: f64| {
        let k = at.nodes.len() as u32;
        at.nodes.push(Node { p, step });
        let c = ((p.y / cell) as usize).min(rows - 1) * cols + ((p.x / cell) as usize).min(cols - 1);
        at.before.push(at.last[c]);
        at.last[c] = k;
        let c = ((p.y / wide) as usize).min(wrows - 1) * wcols + ((p.x / wide) as usize).min(wcols - 1);
        at.widest[c] = at.widest[c].max(step);
        active.push(k);
    };
    // Wherever nothing has reached yet, a new start.
    let mut scan = 0usize;
    loop {
        while let Some(&k) = active.last() {
            let from = at.nodes[k as usize];
            let mut grew = false;
            for _ in 0..18 {
                let (a, d) = (rng.unit() * TAU, from.step * (1.0 + 0.5 * rng.unit()));
                let p = from.p + Point::from_angle(a) * d;
                let Some(step) = f.room(p) else {
                    continue;
                };
                if free(&at, p, step) {
                    put(&mut at, &mut active, p, step);
                    grew = true;
                    break;
                }
            }
            if !grew {
                let gone = active.iter().rposition(|&a| a == k).unwrap();
                active.swap_remove(gone);
            }
            if at.nodes.len() > most_points {
                return None;
            }
        }
        let mut started = false;
        while scan < cols * rows {
            let p = Point::new(
                (scan % cols) as f64 * cell + cell / 2.0,
                (scan / cols) as f64 * cell + cell / 2.0,
            );
            scan += 1;
            if let Some(step) = f.room(p)
                && free(&at, p, step)
            {
                put(&mut at, &mut active, p, step);
                started = true;
                break;
            }
        }
        if !started {
            return Some(at.nodes);
        }
    }
}

/// Which points could be joined: neighbours (the sides of the triangles
/// between them) that aren't too far apart, and don't leave the subject.
fn links(f: &Field, nodes: &[Node]) -> Vec<(u32, u32)> {
    let pts: Vec<Point> = nodes.iter().map(|n| n.p).collect();
    let mut out: Vec<(u32, u32)> = Vec::new();
    // (A side with the triangle's third point close beside it is no way
    // to go: the line round that point would be across it.)
    let mut barred: Vec<(u32, u32)> = Vec::new();
    for t in triangles(&pts) {
        for (a, b, c) in [(t[0], t[1], t[2]), (t[1], t[2], t[0]), (t[2], t[0], t[1])] {
            let side = (a.min(b) as u32, a.max(b) as u32);
            let (pa, pb, pc) = (pts[a], pts[b], pts[c]);
            let along = (pb - pa).normalized();
            let reach = (pc - pa).dot(along);
            let beside = ((pc - pa).dot(along.perp())).abs();
            if reach > 0.0 && reach < pa.distance(pb) && beside < nodes[c].step * BESIDE {
                barred.push(side);
            } else {
                out.push(side);
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    barred.sort_unstable();
    out.retain(|&(a, b)| {
        if barred.binary_search(&(a, b)).is_ok() {
            return false;
        }
        let (a, b) = (nodes[a as usize], nodes[b as usize]);
        if a.p.distance(b.p) > (a.step + b.step) * 0.5 * FARTHEST {
            return false;
        }
        f.keep
            .is_none_or(|k| [0.25, 0.5, 0.75].iter().all(|&t| k(a.p.lerp(b.p, t))))
    });
    out
}

fn find(up: &mut [u32], mut k: u32) -> u32 {
    while up[k as usize] != k {
        up[k as usize] = up[up[k as usize] as usize];
        k = up[k as usize];
    }
    k
}

/// Join the points into trees, one for each piece of the picture that
/// hangs together: each point's neighbours in the tree, in order round it.
fn trees(nodes: &[Node], links: &[(u32, u32)], winding: f64, rng: &mut Rng) -> Vec<Vec<u32>> {
    let n = nodes.len();
    let mut next: Vec<Vec<u32>> = vec![Vec::new(); n];
    for &(a, b) in links {
        next[a as usize].push(b);
        next[b as usize].push(a);
    }
    let mut tree: Vec<Vec<u32>> = vec![Vec::new(); n];
    let mut up: Vec<u32> = (0..n as u32).collect();
    // (Two branches from one point at a sharp angle leave the line no
    // room between them: not while there's another way to join up.)
    let sharp = |tree: &[Vec<u32>], a: u32, b: u32| -> bool {
        let d = (nodes[b as usize].p - nodes[a as usize].p).normalized();
        tree[a as usize]
            .iter()
            .any(|&c| (nodes[c as usize].p - nodes[a as usize].p).normalized().dot(d) > SHARP)
    };
    let join = |tree: &mut Vec<Vec<u32>>, up: &mut Vec<u32>, a: u32, b: u32, any: bool| -> bool {
        let (ra, rb) = (find(up, a), find(up, b));
        if ra == rb || !any && (sharp(tree, a, b) || sharp(tree, b, a)) {
            return false;
        }
        up[ra as usize] = rb;
        tree[a as usize].push(b);
        tree[b as usize].push(a);
        true
    };
    // Winding passages first: walks that go on as far as they can, each
    // from a point not yet in a tree, over a share of the points.
    let mut seen = vec![false; n];
    if winding > 0.0 {
        for start in 0..n {
            if seen[start] || rng.unit() >= winding {
                continue;
            }
            seen[start] = true;
            let mut here = start as u32;
            loop {
                let ways: Vec<u32> = next[here as usize]
                    .iter()
                    .copied()
                    .filter(|&k| !seen[k as usize])
                    .collect();
                if ways.is_empty() || rng.unit() >= 0.6 + 0.4 * winding {
                    break;
                }
                let to = ways[(rng.unit() * ways.len() as f64) as usize % ways.len()];
                seen[to as usize] = true;
                join(&mut tree, &mut up, here, to, false);
                here = to;
            }
        }
    }
    // Then whatever joins what's left, in any order.
    let mut order: Vec<(u64, u32, u32)> = links.iter().map(|&(a, b)| (rng.next(), a, b)).collect();
    order.sort_unstable();
    for any in [false, true] {
        for &(_, a, b) in &order {
            join(&mut tree, &mut up, a, b, any);
        }
    }
    // Round each point, its neighbours by their bearing.
    for (k, list) in tree.iter_mut().enumerate() {
        let p = nodes[k].p;
        list.sort_by(|&a, &b| {
            (nodes[a as usize].p - p)
                .angle()
                .total_cmp(&(nodes[b as usize].p - p).angle())
        });
    }
    tree
}

/// The walk all the way round the tree `start` is in, a little off it:
/// a ring of corners.
fn round(nodes: &[Node], tree: &[Vec<u32>], start: u32) -> Vec<Point> {
    let bearing = |at: u32, k: u32| (nodes[k as usize].p - nodes[at as usize].p).angle();
    // How far the line may be from the branch `at`–`k`, on the side it
    // goes along it, for the branch next to it at `k` on that side (the
    // one before it round `k`, or the one after).
    let room = |at: u32, k: u32, after: bool| -> f64 {
        let list = &tree[k as usize];
        if list.len() < 2 {
            return f64::INFINITY;
        }
        let i = list.iter().position(|&n| n == at).unwrap();
        let other = list[if after {
            (i + 1) % list.len()
        } else {
            (i + list.len() - 1) % list.len()
        }];
        let turn = if after {
            bearing(k, other) - bearing(k, at)
        } else {
            bearing(k, at) - bearing(k, other)
        }
        .rem_euclid(TAU);
        if turn >= FRAC_PI_2 {
            return f64::INFINITY;
        }
        ROOM * nodes[at as usize].p.distance(nodes[k as usize].p) * turn.sin()
    };
    let mut out: Vec<Point> = Vec::new();
    let (mut from, mut at) = (tree[start as usize][0], start);
    let first = (from, at);
    loop {
        let here = nodes[at as usize];
        let list = &tree[at as usize];
        let i = list.iter().position(|&k| k == from).unwrap();
        let to = list[(i + 1) % list.len()];
        let a = bearing(at, from);
        // Round from the way it came to the way it goes: all the way
        // round, at the end of a twig.
        let mut turn = (bearing(at, to) - a).rem_euclid(TAU);
        if to == from || turn < 1e-9 {
            turn = TAU;
        }
        let off = here.step * OFF;
        let (came, goes) = (off.min(room(at, from, false)), off.min(room(at, to, true)));
        if turn <= PI {
            // An inside corner: one point, where the two sides' lines meet
            // (not past twice as far, where the angle is sharp).
            let r = (came.min(goes) / (turn / 2.0).sin().max(1e-6)).min(off * 2.0);
            out.push(here.p + Point::from_angle(a + turn / 2.0) * r);
        } else {
            // An outside corner, or a twig's end: round the point.
            let parts = ((turn - PI) / FRAC_PI_2).ceil().max(1.0) as usize;
            for j in 0..=parts {
                let b = a + FRAC_PI_2 + (turn - PI) * j as f64 / parts as f64;
                let r = if j == 0 {
                    came
                } else if j == parts {
                    goes
                } else {
                    off
                };
                out.push(here.p + Point::from_angle(b) * r);
            }
        }
        (from, at) = (at, to);
        if (from, at) == first {
            return out;
        }
    }
}

/// A ring with its corners cut, twice over: rounded.
fn rounded(ring: &[Point]) -> Vec<Point> {
    let mut ring = ring.to_vec();
    for _ in 0..2 {
        let n = ring.len();
        let mut cut = Vec::with_capacity(n * 2);
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            cut.push(a.lerp(b, 0.25));
            cut.push(a.lerp(b, 0.75));
        }
        ring = cut;
    }
    ring
}

/// Needle points along a ring, from its first point round to it again:
/// stitches as long as the loops there allow, and no longer than asked.
fn sewn(f: &Field, ring: &[Point]) -> Vec<Point> {
    let longest = f.o.stitch.clamp(SHORTEST, 6.0);
    let mut out = vec![ring[0]];
    let mut last = ring[0];
    let n = ring.len();
    for i in 1..=n {
        let p = ring[i % n];
        let len = (f.gap(p) * STITCH_OF_GAP).clamp(SHORTEST, longest);
        if last.distance(p) >= len {
            out.push(p);
            last = p;
        }
    }
    // Back to where it began: not by a stitch too short to sew, if the
    // one before can reach instead.
    let end = ring[0];
    if out.len() > 2 && last.distance(end) < SHORTEST * 0.5 && out[out.len() - 2].distance(end) <= longest {
        out.pop();
    }
    out.push(end);
    out
}

/// The Reef line over a picture: needle points in millimetres from its
/// top left, one line for each piece of it that hangs together (one, for
/// a whole picture; its subject's pieces, where `keep` says which of it
/// is sewn). Of no more than `most` stitches: a picture that would come
/// to more is refused while its points are scattered, before the work of
/// joining them.
pub fn lines(
    tone: &Tone,
    keep: Option<&dyn Fn(Point) -> bool>,
    shading: Shading,
    o: &ReefLine,
    most: usize,
) -> Result<Lines, PhotoError> {
    let f = Field::new(tone, keep, shading, o);
    let mut rng = Rng::new(o.seed);
    let Some(nodes) = scatter(&f, &mut rng, most / STITCHES_A_POINT) else {
        return Err(PhotoError::TooManyStitches(most));
    };
    if nodes.len() < FEWEST {
        return Ok(Vec::new());
    }
    let links = links(&f, &nodes);
    let tree = trees(&nodes, &links, o.winding.clamp(0.0, 1.0), &mut rng);
    // Each tree once, biggest first.
    let mut up: Vec<u32> = (0..nodes.len() as u32).collect();
    for (a, list) in tree.iter().enumerate() {
        for &b in list {
            let (ra, rb) = (find(&mut up, a as u32), find(&mut up, b));
            if ra != rb {
                up[ra as usize] = rb;
            }
        }
    }
    let mut pieces: std::collections::BTreeMap<u32, Vec<u32>> = std::collections::BTreeMap::new();
    for k in 0..nodes.len() as u32 {
        pieces.entry(find(&mut up, k)).or_default().push(k);
    }
    let mut pieces: Vec<Vec<u32>> = pieces.into_values().filter(|p| p.len() >= FEWEST).collect();
    pieces.sort_by_key(|p| std::cmp::Reverse(p.len()));
    let mut lines = Vec::new();
    let mut count = 0usize;
    for piece in pieces {
        // From its top left, so it starts (and ends) at an edge.
        let start = *piece
            .iter()
            .min_by(|&&a, &&b| {
                let (a, b) = (nodes[a as usize].p, nodes[b as usize].p);
                (a.x + a.y).total_cmp(&(b.x + b.y))
            })
            .unwrap();
        let ring = rounded(&round(&nodes, &tree, start));
        // Finer than the shortest stitch, so a stitch ends where it should.
        let mut fine: Vec<Point> = Vec::with_capacity(ring.len() * 2);
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let parts = (a.distance(b) / 0.15).ceil().max(1.0) as usize;
            for j in 0..parts {
                fine.push(a.lerp(b, j as f64 / parts as f64));
            }
        }
        let line = sewn(&f, &fine);
        count += line.len();
        if count > most {
            return Err(PhotoError::TooManyStitches(most));
        }
        lines.push(line);
    }
    Ok(lines)
}

/// A picture sewn `size` mm (across, down, to the thousandth of a
/// millimetre) as a Reef line: each line of sewing's needle points, mm
/// from its top left. Only what's `inside` is sewn, where that's said,
/// and with a `background` tolerance only its subject. A whole picture's
/// lines are kept with its `image`, for the next plan that changes
/// neither its size nor its settings.
pub(super) fn over(
    image: &Image,
    picture: &Picture,
    size: (f64, f64),
    shading: Shading,
    background: Option<f64>,
    o: &ReefLine,
    inside: Option<&dyn Fn(Point) -> bool>,
) -> Result<Arc<Lines>, PhotoError> {
    let size = (whole_microns(size.0), whole_microns(size.1));
    let key = key(size, shading, background, o);
    if inside.is_none()
        && let Some(lines) = image.kept_lines(&key)
    {
        return Ok(lines);
    }
    let cell = (o.spacing.clamp(*SPACING.start(), *SPACING.end()) / 2.0).max(0.4);
    let toned = picture.tones(size, cell, background);
    let tone = toned
        .tone
        .emphasized(AROUND, o.detail.clamp(*DETAIL.start(), *DETAIL.end()));
    let keep = |p: Point| toned.mask.as_ref().is_none_or(|m| m.at(p)) && inside.is_none_or(|f| f(p));
    let keep: Option<&dyn Fn(Point) -> bool> = if toned.mask.is_some() || inside.is_some() {
        Some(&keep)
    } else {
        None
    };
    let lines = lines(&tone, keep, shading, o, MOST_STITCHES)?;
    if lines.is_empty() {
        return Err(if toned.mask.is_some() {
            PhotoError::NothingLeft
        } else if inside.is_some() {
            PhotoError::NothingInside
        } else {
            PhotoError::TooSmall
        });
    }
    let lines = Arc::new(lines);
    if inside.is_none() {
        image.keep_lines(key, lines.clone());
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;
    use crate::raster::Mask;

    const NO_LIMIT: usize = usize::MAX;

    fn reef(tone: &Tone, mask: Option<&Mask>, shading: Shading, o: &ReefLine) -> Lines {
        let keep = |p: Point| mask.is_none_or(|m| m.at(p));
        let keep: Option<&dyn Fn(Point) -> bool> = if mask.is_some() { Some(&keep) } else { None };
        lines(tone, keep, shading, o, NO_LIMIT).unwrap()
    }

    fn flat(dark: f32, w: f64) -> Tone {
        Tone::from_values(4, 4, vec![dark; 16], w)
    }

    fn length(line: &[Point]) -> f64 {
        line.windows(2).map(|w| w[0].distance(w[1])).sum()
    }

    /// The pairs of a line's stitches that cross one another.
    fn crossed(line: &[Point]) -> Vec<(usize, usize)> {
        let cell = 4.0;
        let mut grid: std::collections::HashMap<(i64, i64), Vec<usize>> = std::collections::HashMap::new();
        for (i, w) in line.windows(2).enumerate() {
            let (x0, x1) = (w[0].x.min(w[1].x), w[0].x.max(w[1].x));
            let (y0, y1) = (w[0].y.min(w[1].y), w[0].y.max(w[1].y));
            for gx in (x0 / cell) as i64..=(x1 / cell) as i64 {
                for gy in (y0 / cell) as i64..=(y1 / cell) as i64 {
                    grid.entry((gx, gy)).or_default().push(i);
                }
            }
        }
        let side = |a: Point, b: Point, c: Point| (b - a).cross(c - a);
        let mut found = std::collections::HashSet::new();
        for list in grid.values() {
            for (k, &i) in list.iter().enumerate() {
                for &j in &list[k + 1..] {
                    let (i, j) = (i.min(j), i.max(j));
                    if j - i < 2 || (i == 0 && j == line.len() - 2) {
                        continue;
                    }
                    let (a, b, c, d) = (line[i], line[i + 1], line[j], line[j + 1]);
                    if side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0 {
                        found.insert((i, j));
                    }
                }
            }
        }
        let mut found: Vec<(usize, usize)> = found.into_iter().collect();
        found.sort_unstable();
        found
    }

    fn ramp() -> Tone {
        // Light at the left to dark at the right, 90 × 60 mm.
        let (w, h) = (90, 60);
        Tone::from_values(
            w,
            h,
            (0..w * h).map(|k| (k % w) as f32 / (w - 1) as f32).collect(),
            90.0,
        )
    }

    /// How much thread lies between two x's, mm.
    fn thread(line: &[Point], from: f64, to: f64) -> f64 {
        line.windows(2)
            .filter(|w| (from..to).contains(&((w[0].x + w[1].x) / 2.0)))
            .map(|w| w[0].distance(w[1]))
            .sum()
    }

    #[test]
    fn the_loops_lie_as_far_apart_as_asked_closer_where_its_darker() {
        let plain = Shading::default();
        for (dark, spacing, open, want) in [
            (1.0, 1.0, 5.0, 1.0),
            (1.0, 0.7, 5.0, 0.7),
            (1.0, 2.0, 5.0, 2.0),
            (0.0, 1.0, 5.0, 5.0),
            (0.0, 1.0, 3.0, 3.0),
        ] {
            let o = ReefLine {
                spacing,
                open,
                ..Default::default()
            };
            let lines = reef(&flat(dark, 80.0), None, plain, &o);
            assert_eq!(lines.len(), 1);
            // (The picture's area over the line's length: how far apart
            // it lies from itself.)
            let got = 80.0 * 80.0 / length(&lines[0]);
            assert!((got / want - 1.0).abs() < 0.12, "{got} for {want}");
        }
        // And in one picture: several times the thread where it's dark.
        let lines = reef(&ramp(), None, plain, &ReefLine::default());
        let (light, dark) = (thread(&lines[0], 0.0, 30.0), thread(&lines[0], 60.0, 90.0));
        assert!(dark > light * 3.0, "{dark} against {light}");
        // On dark cloth it's the other way about.
        let lines = reef(
            &ramp(),
            None,
            Shading {
                dark_cloth: true,
                ..plain
            },
            &ReefLine::default(),
        );
        let (light, dark) = (thread(&lines[0], 0.0, 30.0), thread(&lines[0], 60.0, 90.0));
        assert!(light > dark * 3.0, "{light} against {dark}");
    }

    #[test]
    fn its_one_line_that_never_crosses_itself_and_ends_where_it_began() {
        for seed in 1..=4 {
            for winding in [0.0, 0.8] {
                for tone in [ramp(), flat(1.0, 60.0), flat(0.3, 60.0)] {
                    let o = ReefLine {
                        seed,
                        winding,
                        ..Default::default()
                    };
                    let lines = reef(&tone, None, Shading::default(), &o);
                    assert_eq!(lines.len(), 1, "one line, no trims");
                    let line = &lines[0];
                    assert_eq!(line.first(), line.last());
                    assert_eq!(crossed(line), vec![], "seed {seed}, winding {winding}");
                    // In the picture, and no stitch too long or too short.
                    assert!(
                        line.iter()
                            .all(|p| p.x > 0.0 && p.y > 0.0 && p.x < tone.width && p.y < tone.height)
                    );
                    let stitches: Vec<f64> = line.windows(2).map(|w| w[0].distance(w[1])).collect();
                    let (short, long) = stitches
                        .iter()
                        .fold((f64::MAX, 0f64), |(a, b), &l| (a.min(l), b.max(l)));
                    assert!(long <= o.stitch + 0.2, "{long}");
                    assert!(short >= SHORTEST * 0.45, "{short}");
                }
            }
        }
    }

    #[test]
    fn the_same_seed_is_the_same_line() {
        let (o, plain) = (ReefLine::default(), Shading::default());
        assert_eq!(reef(&ramp(), None, plain, &o), reef(&ramp(), None, plain, &o));
        assert_ne!(
            reef(&ramp(), None, plain, &o),
            reef(&ramp(), None, plain, &ReefLine { seed: 2, ..o.clone() })
        );
    }

    #[test]
    fn with_the_background_gone_each_piece_of_the_subject_is_a_line_of_its_own() {
        // Two discs, well apart, in a picture 100 × 50 mm.
        let (w, h) = (200, 100);
        let disc = |x: f64, y: f64| (x - 25.0).hypot(y - 25.0) < 18.0 || (x - 75.0).hypot(y - 25.0) < 12.0;
        let keep: Vec<bool> = (0..w * h)
            .map(|k| disc((k % w) as f64 / 2.0 + 0.25, (k / w) as f64 / 2.0 + 0.25))
            .collect();
        let mask = Mask::from_values(w, h, keep, 100.0);
        let tone = Tone::from_values(4, 2, vec![0.8; 8], 100.0);
        let lines = reef(&tone, Some(&mask), Shading::default(), &ReefLine::default());
        assert_eq!(lines.len(), 2);
        // The bigger first, and nothing sewn outside them.
        assert!(lines[0].len() > lines[1].len());
        for (line, (cx, r)) in lines.iter().zip([(25.0, 18.0), (75.0, 12.0)]) {
            assert_eq!(crossed(line), vec![]);
            assert!(
                line.iter().all(|p| p.distance(pt(cx, 25.0)) < r + 0.5),
                "outside its disc"
            );
        }
        // With nothing of it kept, nothing.
        let none = Mask::from_values(2, 1, vec![false; 2], 100.0);
        assert!(reef(&tone, Some(&none), Shading::default(), &ReefLine::default()).is_empty());
    }

    #[test]
    fn a_picture_that_would_be_too_many_stitches_is_refused() {
        let refused = lines(&flat(1.0, 80.0), None, Shading::default(), &ReefLine::default(), 3000);
        assert_eq!(refused, Err(PhotoError::TooManyStitches(3000)));
        // One too small for a line at all has none.
        let tiny = lines(
            &flat(0.0, 6.0),
            None,
            Shading::default(),
            &ReefLine::default(),
            NO_LIMIT,
        );
        assert_eq!(tiny, Ok(vec![]));
    }
}
