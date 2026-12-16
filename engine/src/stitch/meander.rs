//! The meander: one wandering line through an area, as quilting is
//! sewn. Light and soft: it holds layers together without covering
//! them. It comes in patterns: the classic one, which never crosses
//! itself; the same small and close, or in straight lines and corners;
//! waves; and lines with figures along them, loops, hearts, leaves,
//! flowers, stars, drops, spirals and pebbles.
//!
//! How it's made: the area is laid with squares, and the squares inside
//! it are joined into a tree, at random. The line goes round the tree,
//! down one side of every branch and back up the other: so it passes
//! everywhere once, keeps its distance from itself, and comes back to
//! where it began. The classic line has its corners rounded off then.
//! A pattern with figures has one where each of the line's turning
//! points would be, in a room of its own, which the figure and the
//! line to and from it never leave: so nothing of one crosses another.

use super::running;
use crate::geom::{Area, Point, Transform, distance_to_segment, polyline, pt};
use crate::model::MeanderPattern;
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI, TAU};

/// The most squares an area is laid with.
const MAX_SQUARES: f64 = 250_000.0;
/// How far the line's turning points are moved off the grid at the most
/// randomness, as a share of the distance between passes. (Half of it,
/// as the classic line comes, is enough that no grid shows.)
const WANDER: f64 = 0.44;
/// How much further, where the line may cross itself.
const CROSSING_WANDER: f64 = 2.5;
/// The smoothness the classic line comes with: its corners cut twice.
const USUAL_SMOOTHNESS: f64 = 0.7;
/// The room a figure on a stem has, as so many of its own size: it
/// stands to one side of the line through its room.
const STEM_ROOM: f64 = 1.25;
/// How far back from where the line turns in its room such a figure
/// stands, as a share of the room: the line then comes to its foot from
/// below it on both sides.
const STEM_BACK: f64 = 0.12;
/// The opening left at a figure's foot, mm, where the line comes to it
/// and leaves it: the line doesn't touch itself there.
const FOOT: f64 = 0.4;
/// How far a stitch may pass from the line it's of, mm: round a bend
/// the stitches are as short as keeps them this near.
const BEND: f64 = 0.07;
/// A corner sharper than this (radians of turn) gets a needle point of
/// its own.
const CORNER_TURN: f64 = std::f64::consts::FRAC_PI_4;

const UP: u8 = 1;
const RIGHT: u8 = 2;
const DOWN: u8 = 4;
const LEFT: u8 = 8;

/// How a meander is made.
#[derive(Clone, Debug, PartialEq)]
pub struct MeanderParams {
    pub pattern: MeanderPattern,
    /// How large the pattern's forms are, mm: the classic line's bends,
    /// a wave's length, a figure across.
    pub scale: f64,
    /// How far the line keeps from itself, mm: one pass from the next,
    /// one figure from another.
    pub spacing: f64,
    /// The stitch length, mm.
    pub length: f64,
    /// How round the bends are, 0 to 1.
    pub smoothness: f64,
    /// How unlike one another the bends and the figures are, 0 to 1.
    pub randomness: f64,
    /// The pattern turned, degrees.
    pub rotation: f64,
    /// Which of the lines there could be.
    pub seed: u32,
    /// The line may cross itself.
    pub crossings: bool,
    /// How far the line keeps from the area's edge, mm. None: the
    /// pattern's own.
    pub padding: Option<f64>,
}

impl MeanderParams {
    /// The classic meander as it comes: its bends as large as the line
    /// keeps from itself.
    pub fn classic(spacing: f64, length: f64) -> MeanderParams {
        MeanderParams {
            pattern: MeanderPattern::Classic,
            scale: spacing,
            spacing,
            length,
            smoothness: USUAL_SMOOTHNESS,
            randomness: 0.5,
            rotation: 0.0,
            seed: 0,
            crossings: false,
            padding: None,
        }
    }
}

/// The line's needle points: a closed line (its first point repeated at
/// the end) for each part of the area that's on its own.
pub fn meander(area: &Area, p: &MeanderParams) -> Vec<Vec<Point>> {
    // (The classic line in stitches all one length, as it ever was, and
    // so the one of straight lines; the others in shorter ones round a
    // bend.)
    let even = matches!(p.pattern, MeanderPattern::Classic | MeanderPattern::Geometric);
    (drawn(area, p).iter())
        .map(|line| {
            if even {
                running::run(line, p.length)
            } else {
                stitched(line, p.length)
            }
        })
        .filter(|stitched| stitched.len() >= 4)
        .collect()
}

/// Needle points along a line, no stitch longer than `length`: as long
/// as that where the line is straight, and shorter round a bend, so the
/// thread keeps to the line; with one at every sharp corner.
fn stitched(line: &[Point], length: f64) -> Vec<Point> {
    let mut points = line.to_vec();
    points.dedup_by(|b, a| a.distance(*b) < 1e-9);
    if points.len() < 2 {
        return points;
    }
    // Points enough along it for a stitch to end near anywhere, and
    // which of them are corners.
    let step = length / 4.0;
    let corners = polyline::corners(&points, CORNER_TURN);
    let mut fine = Vec::with_capacity(points.len() * 2);
    let mut cut = Vec::with_capacity(points.len() * 2);
    for (i, pair) in points.windows(2).enumerate() {
        let parts = (pair[0].distance(pair[1]) / step).ceil().max(1.0) as usize;
        for part in 0..parts {
            fine.push(pair[0].lerp(pair[1], part as f64 / parts as f64));
            cut.push(part == 0 && corners.contains(&i));
        }
    }
    fine.push(points[points.len() - 1]);
    cut.push(true);
    let mut out = vec![fine[0]];
    let mut from = 0;
    while from + 1 < fine.len() {
        let mut to = from + 1;
        while !cut[to] {
            let next = to + 1;
            let strays = |k: usize| distance_to_segment(fine[k], fine[from], fine[next]).0 > BEND;
            if fine[from].distance(fine[next]) > length + 1e-9 || (from + 1..next).any(strays) {
                break;
            }
            to = next;
        }
        out.push(fine[to]);
        from = to;
    }
    out
}

/// The line as it's drawn, before it's cut into stitches: closed, for
/// each part of the area.
pub fn drawn(area: &Area, p: &MeanderParams) -> Vec<Vec<Point>> {
    let bounds = area.bounds();
    let sound = [p.scale, p.spacing, p.length].iter().all(|v| v.is_finite() && *v > 0.0);
    if bounds.is_empty() || !sound {
        return Vec::new();
    }
    let p = MeanderParams {
        smoothness: p.smoothness.clamp(0.0, 1.0),
        randomness: p.randomness.clamp(0.0, 1.0),
        ..p.clone()
    };
    let lay = |area: &Area| match p.pattern {
        MeanderPattern::Classic | MeanderPattern::Micro | MeanderPattern::Geometric | MeanderPattern::Wave => {
            wandering(area, &p)
        }
        _ => figured(area, &p),
    };
    // Turned: the area is turned the other way, laid, and what's laid
    // turned back with it.
    let turn = p.rotation.rem_euclid(360.0).to_radians();
    if turn.abs() < 1e-9 {
        return lay(area);
    }
    let about = bounds.center();
    let back = Transform::rotate(turn).about(about);
    let turned = area.transformed(Transform::rotate(-turn).about(about));
    (lay(&turned).into_iter())
        .map(|line| line.into_iter().map(|q| back.apply(q)).collect())
        .collect()
}

/// The squares an area is laid with, and which of them are in it.
struct Squares {
    cols: usize,
    rows: usize,
    /// A square's size.
    wide: f64,
    high: f64,
    corner: Point,
    inside: Vec<bool>,
}

impl Squares {
    /// Squares about `pitch` across, stretched a little so a whole
    /// number of them fits the area each way: the line then comes as
    /// near one edge as the other. None, of more than there may be.
    fn over(area: &Area, pitch: f64) -> Option<Squares> {
        let bounds = area.bounds();
        let cols = (bounds.width() / pitch).round().max(1.0) as usize;
        let rows = (bounds.height() / pitch).round().max(1.0) as usize;
        if cols as f64 * rows as f64 > MAX_SQUARES {
            return None;
        }
        Some(Squares {
            cols,
            rows,
            wide: bounds.width() / cols as f64,
            high: bounds.height() / rows as f64,
            corner: bounds.min,
            inside: vec![false; cols * rows],
        })
    }

    /// Squares `pitch` across and no other size, for what's in them to
    /// have its room: enough to go over the area, set about its middle
    /// and then `off` of a square to the right and down. None, of more
    /// than there may be.
    fn set(area: &Area, pitch: f64, off: Point) -> Option<Squares> {
        let bounds = area.bounds();
        let cols = (bounds.width() / pitch).floor() as usize + 2;
        let rows = (bounds.height() / pitch).floor() as usize + 2;
        if cols as f64 * rows as f64 > MAX_SQUARES {
            return None;
        }
        Some(Squares {
            cols,
            rows,
            wide: pitch,
            high: pitch,
            corner: bounds.center() - pt(cols as f64, rows as f64) * (pitch / 2.0) + off * pitch,
            inside: vec![false; cols * rows],
        })
    }

    fn middle(&self, square: usize) -> Point {
        let (c, r) = (square % self.cols, square / self.cols);
        self.corner + pt((c as f64 + 0.5) * self.wide, (r as f64 + 0.5) * self.high)
    }

    /// A square is in when all four of its turning points are, `x` and
    /// `y` from its middle.
    fn mark(&mut self, x: f64, y: f64, is_in: impl Fn(Point) -> bool) {
        for square in 0..self.cols * self.rows {
            let middle = self.middle(square);
            self.inside[square] = turning(x, y).iter().all(|&q| is_in(middle + q));
        }
    }

    /// The squares next to one: each with the way to it and the way
    /// back.
    fn beside(&self, square: usize) -> impl Iterator<Item = (usize, u8, u8)> {
        let (c, r) = (square % self.cols, square / self.cols);
        let ways = [
            (r > 0).then(|| (square.wrapping_sub(self.cols), UP, DOWN)),
            (c + 1 < self.cols).then(|| (square + 1, RIGHT, LEFT)),
            (r + 1 < self.rows).then(|| (square + self.cols, DOWN, UP)),
            (c > 0).then(|| (square.wrapping_sub(1), LEFT, RIGHT)),
        ];
        ways.into_iter().flatten()
    }

    /// The tree of the part of the area `first` is in: from the squares
    /// it has so far, one at random is joined to a neighbour it hasn't.
    fn grow(&self, first: usize, taken: &mut [bool], joined: &mut [u8], random: &mut Random) {
        taken[first] = true;
        let mut edge = vec![first];
        while !edge.is_empty() {
            let pick = random.below(edge.len());
            let from = edge[pick];
            let ways: Vec<(usize, u8, u8)> = (self.beside(from))
                .filter(|&(to, ..)| self.inside[to] && !taken[to])
                .collect();
            if ways.is_empty() {
                edge.swap_remove(pick);
                continue;
            }
            let (to, out, back) = ways[random.below(ways.len())];
            joined[from] |= out;
            joined[to] |= back;
            taken[to] = true;
            edge.push(to);
        }
    }

    /// The tree of that part as a comb: every square joined to the one
    /// at its right, and the rows to one another by ways up and down
    /// taken at random. The line round it runs in long passes, one
    /// under another.
    fn comb(&self, first: usize, taken: &mut [bool], joined: &mut [u8], random: &mut Random) {
        taken[first] = true;
        let mut part = vec![first];
        let mut next = 0;
        while next < part.len() {
            let from = part[next];
            next += 1;
            for (to, ..) in self.beside(from) {
                if self.inside[to] && !taken[to] {
                    taken[to] = true;
                    part.push(to);
                }
            }
        }
        let mut group: Vec<usize> = (0..self.cols * self.rows).collect();
        fn of(group: &mut [usize], mut square: usize) -> usize {
            while group[square] != square {
                group[square] = group[group[square]];
                square = group[square];
            }
            square
        }
        let mut downs = Vec::new();
        for &square in &part {
            if (square + 1) % self.cols != 0 && self.inside[square + 1] {
                joined[square] |= RIGHT;
                joined[square + 1] |= LEFT;
                let (a, b) = (of(&mut group, square), of(&mut group, square + 1));
                group[a] = b;
            }
            if square + self.cols < self.inside.len() && self.inside[square + self.cols] {
                downs.push(square);
            }
        }
        for last in (1..downs.len()).rev() {
            downs.swap(last, random.below(last + 1));
        }
        for square in downs {
            let (a, b) = (of(&mut group, square), of(&mut group, square + self.cols));
            if a != b {
                joined[square] |= DOWN;
                joined[square + self.cols] |= UP;
                group[a] = b;
            }
        }
    }

    /// Round the tree from `first`: within a square from one turning
    /// point to the next, clockwise, except where a branch leaves: then
    /// out along the branch's near side. Each turning point passed, as
    /// its square and which of the square's four it is.
    fn round(&self, first: usize, joined: &[u8]) -> Vec<(usize, usize)> {
        let mut passed = Vec::new();
        let (mut square, mut corner) = (first, 0usize);
        loop {
            passed.push((square, corner));
            let (branch, to, enters) = match corner {
                0 => (UP, square.wrapping_sub(self.cols), 3),
                1 => (RIGHT, square + 1, 0),
                2 => (DOWN, square + self.cols, 1),
                _ => (LEFT, square.wrapping_sub(1), 2),
            };
            if joined[square] & branch != 0 {
                (square, corner) = (to, enters);
            } else {
                corner = (corner + 1) % 4;
            }
            if (square, corner) == (first, 0) || passed.len() > self.cols * self.rows * 4 {
                break;
            }
        }
        passed
    }
}

/// A square's four turning points from its middle: top left, top right,
/// bottom right, bottom left.
fn turning(x: f64, y: f64) -> [Point; 4] {
    [pt(-x, -y), pt(x, -y), pt(x, y), pt(-x, y)]
}

/// The patterns that are a line and no more: the classic one, the same
/// small, the one of straight lines, and waves.
fn wandering(area: &Area, p: &MeanderParams) -> Vec<Vec<Point>> {
    let wave = p.pattern == MeanderPattern::Wave;
    // The line goes round the tree's branches: `lobe` is how far apart
    // its two sides of a branch are, `gap` how far one branch's line is
    // from the next one's. (Waves: both the spacing, and the scale is
    // the waves'.)
    let (lobe, gap) = if wave {
        (p.spacing, p.spacing)
    } else {
        (p.scale, p.spacing)
    };
    let pitch = lobe + gap;
    let Some(mut squares) = Squares::over(area, pitch) else {
        return Vec::new();
    };
    let share = lobe / pitch;
    let (x, y) = (squares.wide * share / 2.0, squares.high * share / 2.0);
    let least = lobe.min(gap);
    let reach = least * (WANDER * p.randomness) * if p.crossings { CROSSING_WANDER } else { 1.0 };
    let mut random = Random::seeded(p.seed);
    let swell = wave.then(|| Swell::of(p, pitch, &mut Random::seeded(p.seed).other()));
    let moved = |q: Point| swell.as_ref().map_or(q, |swell| swell.moved(q));
    // (As far in from the edge as the classic line ever kept, and by
    // what more than its own the points are moved about.)
    let usual = least * (WANDER * 0.5);
    let inset = p.padding.map_or(least * 0.25, |padding| padding.max(0.0) + usual)
        + (reach - usual).max(0.0) * std::f64::consts::SQRT_2;
    let inner = if inset > 1e-6 {
        area.offset(-inset)
    } else {
        area.clone()
    };
    squares.mark(x, y, |q| inner.contains(moved(q)));
    let corners = turning(x, y);
    let mut joined = vec![0u8; squares.inside.len()];
    let mut taken = vec![false; squares.inside.len()];
    let mut lines = Vec::new();
    for first in 0..squares.inside.len() {
        if !squares.inside[first] || taken[first] {
            continue;
        }
        if wave {
            squares.comb(first, &mut taken, &mut joined, &mut random);
        } else {
            squares.grow(first, &mut taken, &mut joined, &mut random);
        }
        let line: Vec<Point> = (squares.round(first, &joined).into_iter())
            .map(|(square, corner)| {
                let wander = pt(random.spread(), random.spread()) * reach;
                let on_grid = squares.middle(square) + corners[corner];
                // (Moved off the grid, but not out of the area.)
                let moved = on_grid + wander;
                if area.contains(swell.as_ref().map_or(moved, |swell| swell.moved(moved))) {
                    moved
                } else {
                    on_grid
                }
            })
            .collect();
        let mut ring = smoothed(line, p.smoothness, true);
        if let Some(swell) = &swell {
            ring = swell.over(&ring);
        }
        ring.push(ring[0]);
        lines.push(ring);
    }
    lines
}

/// A line with its corners cut off, as much as `smoothness` says: not
/// at all at none, twice at what the classic line comes with, a third
/// time past it. A closed line is given without its first point
/// repeated; an open one keeps its ends.
fn smoothed(line: Vec<Point>, smoothness: f64, closed: bool) -> Vec<Point> {
    let cut = |line: &[Point], share: f64| {
        if closed {
            rounded(line, share)
        } else {
            eased(line, share)
        }
    };
    let share = 0.25 * (smoothness / USUAL_SMOOTHNESS).min(1.0);
    let mut line = line;
    if share > 0.005 {
        line = cut(&cut(&line, share), share);
    }
    let past = 0.25 * (smoothness - USUAL_SMOOTHNESS) / (1.0 - USUAL_SMOOTHNESS);
    if past > 0.005 {
        line = cut(&line, past);
    }
    line
}

/// A closed line with every corner cut off (its points `share` and all
/// but `share` of the way along each side).
fn rounded(ring: &[Point], share: f64) -> Vec<Point> {
    let n = ring.len();
    let mut out = Vec::with_capacity(n * 2);
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        out.push(a.lerp(b, share));
        out.push(a.lerp(b, 1.0 - share));
    }
    out
}

/// An open line with every corner cut off the same way, its two ends
/// where they were.
fn eased(line: &[Point], share: f64) -> Vec<Point> {
    let n = line.len();
    if n < 3 {
        return line.to_vec();
    }
    let mut out = Vec::with_capacity(n * 2);
    out.push(line[0]);
    for i in 0..n - 1 {
        let (a, b) = (line[i], line[i + 1]);
        if i > 0 {
            out.push(a.lerp(b, share));
        }
        if i + 2 < n {
            out.push(a.lerp(b, 1.0 - share));
        }
    }
    out.push(line[n - 1]);
    out
}

/// The waves a line is moved into: every point up or down by where it
/// is across, the same for all the passes, so they stay one under
/// another and never meet.
struct Swell {
    long: f64,
    tall: f64,
    phase: f64,
    /// How much the waves lean from one pass to those under it, and
    /// over what distance.
    lean: f64,
    lean_over: f64,
    lean_phase: f64,
}

impl Swell {
    fn of(p: &MeanderParams, pitch: f64, random: &mut Random) -> Swell {
        let tall = 0.3 * p.scale;
        let lean_over = 3.0 * pitch;
        Swell {
            long: 2.0 * p.scale,
            tall,
            phase: random.spread() * PI,
            // (No more than leaves each pass under the one over it.)
            lean: (1.5 * p.randomness).min(0.5 * lean_over / tall),
            lean_over,
            lean_phase: random.spread() * PI,
        }
    }

    fn moved(&self, q: Point) -> Point {
        let lean = self.lean * (q.y / self.lean_over + self.lean_phase).sin();
        pt(q.x, q.y + self.tall * (TAU * q.x / self.long + self.phase + lean).sin())
    }

    /// A closed line moved: with points enough along it for the waves
    /// to be round.
    fn over(&self, ring: &[Point]) -> Vec<Point> {
        let step = self.long / 16.0;
        let mut out = Vec::with_capacity(ring.len() * 2);
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let parts = (a.distance(b) / step).ceil().max(1.0) as usize;
            for part in 0..parts {
                out.push(self.moved(a.lerp(b, part as f64 / parts as f64)));
            }
        }
        out
    }
}

/// A figure's room: where the line's turning point would be, where the
/// line comes into the room and where it leaves, and the ways to the
/// rooms before and after.
struct Room {
    at: Point,
    from: Point,
    to: Point,
    entry: Point,
    exit: Point,
    /// From the middle to the nearer sides.
    half: f64,
}

impl Room {
    /// The line goes straight through, in one side and out the facing
    /// one; or it turns in the room.
    fn straight(&self) -> bool {
        self.entry.dot(self.exit) < -0.5
    }

    /// The most a figure may be from the room's middle and keep its
    /// half of the spacing from the room's sides.
    fn free(&self, spacing: f64) -> f64 {
        (self.half - spacing / 2.0).max(self.half * 0.4)
    }
}

/// What's drawn in a room: the way in, from the room's side to the
/// figure; the figure; and the way out.
struct Drawn {
    lead: Vec<Point>,
    figure: Vec<Point>,
    tail: Vec<Point>,
}

/// The patterns with a figure where each of the line's turning points
/// would be.
fn figured(area: &Area, p: &MeanderParams) -> Vec<Vec<Point>> {
    let through = matches!(p.pattern, MeanderPattern::Pebble | MeanderPattern::Spiral);
    // A room for each figure: a figure the line goes through fills its
    // room, one on a stem has the line beside it.
    let step = p.scale * if through { 1.0 } else { STEM_ROOM } + p.spacing;
    // The rooms are laid over what's left of the area inside its
    // padding, and a room is in when what a figure may reach of it is.
    let padding = p.padding.map_or(p.spacing / 2.0, |padding| padding.max(0.0));
    let padded = if padding > 1e-6 {
        area.offset(-padding)
    } else {
        area.clone()
    };
    if padded.is_empty() {
        return Vec::new();
    }
    let half = step / 2.0;
    let reach = (half - p.spacing / 2.0).max(half * 0.4) * 0.96;
    // (A figure on a stem stands back from where the line turns, toward
    // its room's corner: so much further that way.)
    let cornerwise = if through {
        reach
    } else {
        (STEM_BACK * step + p.scale / 2.0).clamp(reach, reach * std::f64::consts::SQRT_2)
    };
    let about: Vec<Point> = (0..8)
        .map(|k| Point::from_angle(TAU * k as f64 / 8.0) * if k % 2 == 0 { reach } else { cornerwise })
        .collect();
    // The rooms are set where the most of them are in, four together
    // (fewer than four together the line can't go round): about the
    // area's middle, or so many quarters of a room off it either way.
    let rooms = (0..16)
        .filter_map(|quarters| {
            let off = pt((quarters % 4) as f64, (quarters / 4) as f64) * 0.25;
            let mut rooms = Squares::set(&padded, step, off)?;
            for room in 0..rooms.inside.len() {
                let q = rooms.middle(room);
                rooms.inside[room] = padded.contains(q) && about.iter().all(|&by| padded.contains(q + by));
            }
            let mut together = vec![false; rooms.inside.len()];
            for room in 0..rooms.inside.len() {
                let four = [room, room + 1, room + rooms.cols, room + rooms.cols + 1];
                if (room + 1) % rooms.cols != 0
                    && room + rooms.cols < rooms.inside.len()
                    && four.iter().all(|&room| rooms.inside[room])
                {
                    four.iter().for_each(|&room| together[room] = true);
                }
            }
            let within = together.iter().filter(|&&is_in| is_in).count();
            Some((within, rooms))
        })
        .reduce(|best, other| if other.0 > best.0 { other } else { best });
    let Some((_, rooms)) = rooms else {
        return Vec::new();
    };
    let outline = outline(p.pattern);
    let mut random = Random::seeded(p.seed);
    let mut dice = Random::seeded(p.seed).other();
    // The line goes through each room once. `next` is the room after
    // each one that's on a line, and `starts` a room of every line.
    const OFF: usize = usize::MAX;
    let (cols, rows) = (rooms.cols, rooms.rows);
    let mut next = vec![OFF; rooms.inside.len()];
    let mut starts = Vec::new();
    let room_at = |c: isize, r: isize| {
        (c >= 0 && r >= 0 && (c as usize) < cols && (r as usize) < rows).then(|| r as usize * cols + c as usize)
    };
    // First, the rooms four to a square, the squares joined in a tree,
    // and the line round the tree: as the classic line goes.
    let mut squares = Squares {
        cols: cols / 2,
        rows: rows / 2,
        wide: 2.0 * step,
        high: 2.0 * step,
        corner: rooms.corner,
        inside: Vec::new(),
    };
    let rooms_of = |square: usize| {
        let (c, r) = (2 * (square % squares.cols.max(1)), 2 * (square / squares.cols.max(1)));
        [
            c + r * cols,
            c + 1 + r * cols,
            c + 1 + (r + 1) * cols,
            c + (r + 1) * cols,
        ]
    };
    squares.inside = (0..squares.cols * squares.rows)
        .map(|square| rooms_of(square).iter().all(|&room| rooms.inside[room]))
        .collect();
    let mut joined = vec![0u8; squares.inside.len()];
    let mut taken = vec![false; squares.inside.len()];
    for first in 0..squares.inside.len() {
        if !squares.inside[first] || taken[first] {
            continue;
        }
        squares.grow(first, &mut taken, &mut joined, &mut random);
        let passed: Vec<usize> = (squares.round(first, &joined).into_iter())
            .map(|(square, corner)| rooms_of(square)[corner])
            .collect();
        for (i, &room) in passed.iter().enumerate() {
            next[room] = passed[(i + 1) % passed.len()];
        }
        starts.push(passed[0]);
    }
    // Then a line is taken out round two free rooms that stand beside
    // one of its steps, wherever there are two: so it comes nearer the
    // area's edge than whole squares do, and into where none fits.
    let widen = |start: usize, next: &mut Vec<usize>, random: &mut Random| {
        let mut open = vec![start];
        let mut room = next[start];
        while room != start {
            open.push(room);
            room = next[room];
        }
        while !open.is_empty() {
            let from = open.swap_remove(random.below(open.len()));
            let to = next[from];
            let (c, r) = ((from % cols) as isize, (from / cols) as isize);
            let (dc, dr) = ((to % cols) as isize - c, (to / cols) as isize - r);
            let first = if random.spread() < 0.0 { -1 } else { 1 };
            for side in [first, -first] {
                let beside = (
                    room_at(c - dr * side, r + dc * side),
                    room_at(c + dc - dr * side, r + dr + dc * side),
                );
                let (Some(a), Some(b)) = beside else {
                    continue;
                };
                if rooms.inside[a] && rooms.inside[b] && next[a] == OFF && next[b] == OFF {
                    next[from] = a;
                    next[a] = b;
                    next[b] = to;
                    open.extend([from, a, b]);
                    break;
                }
            }
        }
    };
    for &start in &starts {
        widen(start, &mut next, &mut random);
    }
    // And where four free rooms are left together, a line of their own
    // begins.
    for room in 0..rooms.inside.len() {
        let (c, r) = ((room % cols) as isize, (room / cols) as isize);
        let four = [
            room_at(c, r),
            room_at(c + 1, r),
            room_at(c + 1, r + 1),
            room_at(c, r + 1),
        ];
        let [Some(a), Some(b), Some(c), Some(d)] = four else {
            continue;
        };
        if [a, b, c, d].iter().all(|&room| rooms.inside[room] && next[room] == OFF) {
            (next[a], next[b], next[c], next[d]) = (b, c, d, a);
            starts.push(a);
            widen(a, &mut next, &mut random);
        }
    }
    let mut lines = Vec::new();
    for &start in &starts {
        let mut points = vec![rooms.middle(start)];
        let mut room = next[start];
        while room != start {
            points.push(rooms.middle(room));
            room = next[room];
        }
        let n = points.len();
        // Where the line passes from each room to the next: about the
        // middle of the side between them.
        let sides: Vec<Point> = (0..n)
            .map(|i| {
                let (a, b) = (points[i], points[(i + 1) % n]);
                let along = (b - a).normalized().perp();
                a.midpoint(b) + along * (dice.spread() * 0.15 * 2.0 * half * p.randomness)
            })
            .collect();
        let drawn: Vec<Drawn> = (0..n)
            .map(|i| {
                let room = Room {
                    at: points[i],
                    from: sides[(i + n - 1) % n],
                    to: sides[i],
                    entry: (points[(i + n - 1) % n] - points[i]).normalized(),
                    exit: (points[(i + 1) % n] - points[i]).normalized(),
                    half,
                };
                match p.pattern {
                    MeanderPattern::Pebble => pebble(&room, p, &mut dice),
                    MeanderPattern::Spiral => spiral(&room, p, &mut dice),
                    _ => stem(&room, p, &mut dice, &outline, &|q| padded.contains(q)),
                }
            })
            .collect();
        // One after another: each figure, and the way from it to the
        // next, its corners cut.
        let mut ring: Vec<Point> = Vec::new();
        for i in 0..n {
            ring.extend(&drawn[i].figure);
            let next = &drawn[(i + 1) % n];
            let mut way = drawn[i].tail.clone();
            way.extend(next.lead.iter().skip(1));
            ring.extend(smoothed(way, p.smoothness, false));
        }
        ring.dedup_by(|b, a| a.distance(*b) < 1e-9);
        if ring.len() >= 4 {
            // (The way from the last figure ends where the first begins.)
            if ring[ring.len() - 1].distance(ring[0]) > 1e-9 {
                ring.push(ring[0]);
            }
            lines.push(ring);
        }
    }
    lines
}

/// A figure on a stem: the line comes to its foot, goes round it, and
/// leaves from the foot again. Where the line turns in the room, the
/// figure stands in the corner away from the turn; where it goes
/// straight through, it bows to one side and the figure stands on the
/// other.
fn stem(room: &Room, p: &MeanderParams, dice: &mut Random, outline: &[Point], is_in: &dyn Fn(Point) -> bool) -> Drawn {
    let step = 2.0 * room.half;
    let free = room.free(p.spacing);
    let size = 1.0 - 0.3 * p.randomness * dice.unit();
    let tilt = 0.26 * p.randomness * dice.spread();
    let flip = dice.spread() < 0.0;
    // Its foot, the way it grows, and what the line bows round on its
    // way to the foot.
    let (foot, up, radius, bows) = if room.straight() {
        let bow = 0.28 * step;
        let radius = (p.scale / 2.0).min((free + bow) / 2.0).min(free) * size;
        let over = bow + 0.15 * step;
        let bows = |side: Point| {
            [
                room.at + room.entry * (step / 4.0) + side * over,
                room.at + room.exit * (step / 4.0) + side * over,
            ]
        };
        // (To the side where the bow stays in the area, if one doesn't.)
        let side = room.entry.perp() * if flip { -1.0 } else { 1.0 };
        let side = if bows(side).into_iter().all(is_in) || !bows(side * -1.0).into_iter().all(is_in) {
            side
        } else {
            side * -1.0
        };
        let bows = bows(side);
        (room.at + side * bow, side * -1.0, radius, Some(bows))
    } else {
        let corner = (room.entry + room.exit).normalized();
        let back = STEM_BACK * step;
        let radius = (p.scale / 2.0).min(free - back * FRAC_1_SQRT_2);
        (room.at + corner * (radius - back), corner * -1.0, radius * size, None)
    };
    // (Leant a little, toward the way out as often as the way in.)
    let up = up.rotated(tilt);
    let across = up.perp()
        * if (room.from - foot).dot(up.perp()) < 0.0 {
            -1.0
        } else {
            1.0
        };
    // The line comes to the figure's near side and leaves from its far
    // one, a hair apart. Where it may cross itself it goes on past the
    // foot instead, up the far side and back down the near one, and
    // crosses itself at the foot: a loop.
    let (across, hair) = if p.crossings {
        (across * -1.0, 0.0)
    } else {
        (across, (FOOT / 2.0).min(radius * 0.12))
    };
    let last = outline.len() - 1;
    let figure: Vec<Point> = (outline.iter().enumerate())
        .map(|(i, q)| match i {
            0 => foot + across * hair,
            i if i == last => foot - across * hair,
            _ => foot + across * (q.x * radius) + up * (q.y * radius),
        })
        .collect();
    let (start, end) = (figure[0], figure[last]);
    let (lead, tail) = match bows {
        Some([before, after]) => (vec![room.from, before, start], vec![end, after, room.to]),
        None => (vec![room.from, start], vec![end, room.to]),
    };
    Drawn { lead, figure, tail }
}

/// A figure's outline, from its foot at the origin round to its foot
/// again, starting toward the right: 2 tall and no wider, within the
/// round that stands on the origin.
fn outline(pattern: MeanderPattern) -> Vec<Point> {
    let round = |from: f64, to: f64, steps: usize, at: &dyn Fn(f64) -> Point| -> Vec<Point> {
        (0..=steps)
            .map(|i| at(from + (to - from) * i as f64 / steps as f64))
            .collect()
    };
    let mut points = match pattern {
        MeanderPattern::Heart => round(PI, -PI, 48, &|t| {
            let x = 16.0 * t.sin().powi(3);
            let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
            pt(x, y + 17.0)
        }),
        MeanderPattern::Star => (0..=10)
            .map(|k| {
                let radius = if k % 2 == 0 { 1.0 } else { 0.42 };
                pt(0.0, 1.0) + Point::from_angle(-FRAC_PI_2 + PI / 5.0 * k as f64) * radius
            })
            .collect(),
        // Five round petals: each a round standing off the middle.
        MeanderPattern::Floral => round(-FRAC_PI_2, 3.0 * FRAC_PI_2, 120, &|t| {
            let (off, petal): (f64, f64) = (0.56, 0.44);
            let fifth = TAU / 5.0;
            let from_petal = (t + FRAC_PI_2 + fifth / 2.0).rem_euclid(fifth) - fifth / 2.0;
            let reach = off * from_petal.cos() + (petal * petal - (off * from_petal.sin()).powi(2)).max(0.0).sqrt();
            pt(0.0, 1.0) + Point::from_angle(t) * reach
        }),
        MeanderPattern::Leaf => {
            // Up one side to the tip, down its vein and back, and down
            // the other side: a little bent, fuller toward the foot.
            let bend = |s: f64| 0.2 * (PI * s).sin();
            let wide = |s: f64| 0.52 * (PI * s).sin() * (1.2 - 0.5 * s);
            let mut leaf = round(0.0, 1.0, 20, &|s| pt(bend(s) + wide(s), 2.0 * s));
            leaf.extend(round(1.0, 0.3, 8, &|s| pt(bend(s), 2.0 * s)));
            leaf.extend(round(0.3, 1.0, 8, &|s| pt(bend(s), 2.0 * s)).into_iter().skip(1));
            leaf.extend(
                round(1.0, 0.0, 20, &|s| pt(bend(s) - wide(s), 2.0 * s))
                    .into_iter()
                    .skip(1),
            );
            leaf
        }
        MeanderPattern::Paisley => {
            // A drop from its point, curling over as it widens to a
            // round head.
            const PARTS: usize = 36;
            let heading = |s: f64| 1.3 + 1.8 * s.powf(1.5);
            let wide = |s: f64| 0.27 * (FRAC_PI_2 * s).sin();
            let mut spine = vec![Point::ZERO];
            for i in 0..PARTS {
                let s = (i as f64 + 0.5) / PARTS as f64;
                spine.push(spine[i] + Point::from_angle(heading(s)) / PARTS as f64);
            }
            let side = |i: usize, turn: f64| {
                let s = i as f64 / PARTS as f64;
                spine[i] + Point::from_angle(heading(s) + turn) * wide(s)
            };
            let mut drop: Vec<Point> = (0..=PARTS).map(|i| side(i, -FRAC_PI_2)).collect();
            drop.extend((1..12).map(|k| {
                spine[PARTS] + Point::from_angle(heading(1.0) - FRAC_PI_2 + PI * k as f64 / 12.0) * wide(1.0)
            }));
            drop.extend((0..=PARTS).rev().map(|i| side(i, FRAC_PI_2)));
            drop
        }
        // A loop: a round at the end of two straight sides.
        _ => {
            let (far, radius): (f64, f64) = (1.0, 0.52);
            let slant = (radius / far).asin();
            let mut drop = vec![Point::ZERO];
            drop.extend(round(-slant, PI + slant, 28, &|t| {
                pt(0.0, far) + Point::from_angle(t) * radius
            }));
            drop.push(Point::ZERO);
            drop
        }
    };
    // As large as fits the round that stands on the origin.
    let fits = (points.iter())
        .filter(|q| q.y > 1e-9)
        .map(|q| 2.0 * q.y / q.length_squared())
        .fold(f64::INFINITY, f64::min);
    if fits.is_finite() {
        for q in &mut points {
            *q = *q * (fits * 0.999);
        }
    }
    points
}

/// A pebble: a round the line goes all the way about, from where it
/// comes to it, and then on along the round to where it leaves for the
/// next. Each its own size, somewhere in its room.
fn pebble(room: &Room, p: &MeanderParams, dice: &mut Random) -> Drawn {
    let free = room.free(p.spacing);
    let most = if p.crossings { free * 1.25 } else { free };
    let radius = (p.scale / 2.0).min(most) * (1.0 - 0.45 * p.randomness * dice.unit());
    let slack = (free - radius).max(0.0) * p.randomness;
    let middle = room.at + pt(dice.spread(), dice.spread()) * slack;
    let (from, to) = ((room.from - middle).angle(), (room.to - middle).angle());
    let parts = ((TAU * radius / 0.7).ceil() as usize).clamp(12, 48);
    let part = TAU / parts as f64 * if dice.spread() < 0.0 { -1.0 } else { 1.0 };
    let on = |angle: f64| middle + Point::from_angle(angle) * radius;
    let mut figure: Vec<Point> = (0..=parts).map(|i| on(from + part * i as f64)).collect();
    // On, the shorter way, over the points it went by already.
    let mut on_by = (to - from).rem_euclid(TAU);
    if on_by > PI {
        on_by -= TAU;
    }
    let way = TAU / parts as f64 * on_by.signum();
    for i in 1..=(on_by.abs() / (TAU / parts as f64)).floor() as usize {
        figure.push(on(from + way * i as f64));
    }
    figure.push(on(to));
    let (start, end) = (figure[0], figure[figure.len() - 1]);
    Drawn {
        lead: vec![room.from, start],
        figure,
        tail: vec![end, room.to],
    }
}

/// A spiral: the line winds in to the middle and out again between its
/// own turns, leaving on the side it's bound for.
fn spiral(room: &Room, p: &MeanderParams, dice: &mut Random) -> Drawn {
    let free = room.free(p.spacing);
    let radius = (p.scale / 2.0).min(free) * (1.0 - 0.25 * p.randomness * dice.unit());
    let slack = (free - radius).max(0.0) * p.randomness;
    let middle = room.at + pt(dice.spread(), dice.spread()) * slack;
    // Which way it winds: as the line turns in the room, or either way
    // where it goes straight through.
    let quarter = room.entry.cross(room.exit);
    let either = if dice.spread() < 0.0 { -1.0 } else { 1.0 };
    let way = if room.straight() { either } else { quarter.signum() };
    // (As many turns as keep its lines about a millimetre apart.)
    let turns = (radius / 2.2).clamp(1.0, 2.5);
    let wound = TAU * turns;
    let grows = radius / wound;
    // It's come to a little round from where the line enters, so the
    // line runs into it and not at it.
    let lean = 0.6;
    let first = room.entry.angle() - way * lean - way * wound;
    let out = if room.straight() { wound } else { wound - FRAC_PI_2 };
    let on = |turned: f64, other: f64| middle + Point::from_angle(first + way * turned + other) * (grows * turned);
    let parts = |turned: f64| ((turned / 0.22).ceil() as usize).max(8);
    let mut figure: Vec<Point> = (0..=parts(wound))
        .rev()
        .map(|i| on(wound * i as f64 / parts(wound) as f64, 0.0))
        .collect();
    figure.extend((1..=parts(out)).map(|i| on(out * i as f64 / parts(out) as f64, PI)));
    let (start, end) = (figure[0], figure[figure.len() - 1]);
    Drawn {
        lead: vec![room.from, start],
        figure,
        tail: vec![end, room.to],
    }
}

/// Numbers that look random and are the same every time: a design sews
/// the same today as tomorrow.
struct Random(u64);

impl Random {
    /// The numbers of a seed: those the classic line was always made
    /// with, of none.
    fn seeded(seed: u32) -> Random {
        let mut random = Random(0x9E37_79B9_7F4A_7C15 ^ u64::from(seed).wrapping_mul(0xA24B_AED4_963E_E407));
        if seed != 0 {
            if random.0 == 0 {
                random.0 = 1;
            }
            for _ in 0..8 {
                random.next();
            }
        }
        random
    }

    /// Other numbers of the same seed: for what's drawn along the line,
    /// apart from where the line goes.
    fn other(mut self) -> Random {
        self.0 = self.0.rotate_left(29) ^ 0x5851_F42D_4C95_7F2D;
        if self.0 == 0 {
            self.0 = 1;
        }
        for _ in 0..8 {
            self.next();
        }
        self
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 33) as usize) % n.max(1)
    }

    /// From −1 to 1.
    fn spread(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }

    /// From 0 to 1.
    fn unit(&mut self) -> f64 {
        (self.spread() + 1.0) / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{FillRule, Rect, polyline, segment_intersection};

    fn crossings(line: &[Point]) -> usize {
        let mut n = 0;
        for i in 0..line.len() - 1 {
            for j in i + 2..line.len() - 1 {
                // (The last stitch ends where the first begins.)
                if i == 0 && j == line.len() - 2 {
                    continue;
                }
                if segment_intersection(line[i], line[i + 1], line[j], line[j + 1]).is_some() {
                    n += 1;
                }
            }
        }
        n
    }

    #[test]
    fn the_classic_line_is_the_one_it_always_was() {
        // As it was sewn before there were patterns: a design made then
        // sews the same.
        let area = Area::rect(Rect::new(pt(0.0, 0.0), pt(40.0, 30.0)));
        let holed = Area::rect(Rect::new(pt(0.0, 0.0), pt(40.0, 40.0)))
            .difference(&Area::rect(Rect::new(pt(14.0, 14.0), pt(26.0, 26.0))));
        let was = [
            (
                &area,
                3.0,
                194,
                (3847.374173768876, 4335.338068318531),
                pt(16.10336293055401, 1.5136060220162215),
            ),
            (
                &holed,
                2.5,
                232,
                (4661.681626352892, 6919.550172775967),
                pt(15.858373555612742, 1.1180367566571265),
            ),
            (
                &area,
                1.7,
                344,
                (6825.139598376843, 7700.914986549096),
                pt(15.31184989992229, 0.8872831620999998),
            ),
        ];
        for (area, spacing, points, sums, eighth) in was {
            let lines = meander(area, &MeanderParams::classic(spacing, 2.0));
            let line = &lines[0];
            let sum = line.iter().fold((0.0, 0.0), |sum, p| (sum.0 + p.x, sum.1 + p.y * 1.5));
            assert_eq!((line.len(), sum, line[7]), (points, sums, eighth), "{spacing}");
        }
    }

    /// Every pattern as it's sewn, as SVGs on what the test prints: to
    /// look at, asked for by name.
    #[test]
    #[ignore = "prints pictures to look at"]
    fn pictures_of_the_patterns() {
        let round: Vec<Point> = (0..72)
            .map(|i| pt(30.0, 22.0) + Point::from_angle(TAU * i as f64 / 72.0) * 21.0)
            .collect();
        let areas = [
            ("rect", Area::rect(Rect::new(pt(0.0, 0.0), pt(60.0, 44.0)))),
            ("round", Area::from_rings(&[round], FillRule::NonZero)),
        ];
        for pattern in MeanderPattern::ALL {
            for (shape, area) in &areas {
                for crossings in [false, true] {
                    let stitch = crate::model::MeanderStitch {
                        pattern,
                        crossings: Some(crossings),
                        ..Default::default()
                    };
                    let lines = meander(area, &stitch.params(2.0));
                    let mut svg = String::from(
                        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='-3 -3 66 50' width='1320' height='1000'>\
                         <rect x='-3' y='-3' width='66' height='50' fill='white'/>",
                    );
                    for ring in area.rings() {
                        let d: Vec<String> = ring.iter().map(|q| format!("{:.2},{:.2}", q.x, q.y)).collect();
                        svg += &format!(
                            "<polygon points='{}' fill='#f3efe6' stroke='#bbb' stroke-width='0.15'/>",
                            d.join(" ")
                        );
                    }
                    for line in &lines {
                        let d: Vec<String> = line.iter().map(|q| format!("{:.2},{:.2}", q.x, q.y)).collect();
                        svg += &format!(
                            "<polyline points='{}' fill='none' stroke='#1d4e89' stroke-width='0.28' stroke-linejoin='round'/>",
                            d.join(" ")
                        );
                    }
                    svg += "</svg>";
                    let crossed = if crossings { "-crossed" } else { "" };
                    println!("PICTURE {}-{shape}{crossed} {svg}", pattern.name());
                }
            }
        }
    }

    /// How many times a line goes across itself: touching, or going
    /// along itself, isn't crossing.
    fn crossed(line: &[Point]) -> usize {
        let inside = |t: f64| t > 1e-7 && t < 1.0 - 1e-7;
        // (From left to right, each against those that begin before it
        // ends.)
        let mut steps: Vec<usize> = (0..line.len() - 1).collect();
        let left = |i: usize| line[i].x.min(line[i + 1].x);
        steps.sort_by(|&i, &j| left(i).total_cmp(&left(j)));
        let mut n = 0;
        for (at, &i) in steps.iter().enumerate() {
            let (a, b) = (line[i], line[i + 1]);
            for &j in &steps[at + 1..] {
                if left(j) > a.x.max(b.x) {
                    break;
                }
                if i.abs_diff(j) < 2 {
                    continue;
                }
                let (c, d) = (line[j], line[j + 1]);
                if segment_intersection(a, b, c, d).is_some_and(|(t, u)| inside(t) && inside(u)) {
                    n += 1;
                }
            }
        }
        n
    }

    /// How many of a line's points it comes to a second time: where it
    /// crosses itself at a figure's foot.
    fn met_again(line: &[Point]) -> usize {
        let mut points: Vec<(u64, u64)> = (line[1..].iter()).map(|q| (q.x.to_bits(), q.y.to_bits())).collect();
        points.sort_unstable();
        points.windows(2).filter(|pair| pair[0] == pair[1]).count()
    }

    fn shapes() -> Vec<Area> {
        let round: Vec<Point> = (0..72)
            .map(|i| pt(30.0, 22.0) + Point::from_angle(TAU * i as f64 / 72.0) * 21.0)
            .collect();
        vec![
            Area::rect(Rect::new(pt(0.0, 0.0), pt(60.0, 44.0))),
            Area::from_rings(&[round], FillRule::NonZero),
            Area::rect(Rect::new(pt(0.0, 0.0), pt(72.0, 72.0)))
                .difference(&Area::rect(Rect::new(pt(24.0, 24.0), pt(48.0, 48.0)))),
        ]
    }

    fn of(pattern: MeanderPattern) -> crate::model::MeanderStitch {
        crate::model::MeanderStitch {
            pattern,
            ..Default::default()
        }
    }

    #[test]
    fn no_pattern_crosses_itself_unless_its_let() {
        for pattern in MeanderPattern::ALL {
            for (shape, area) in shapes().iter().enumerate() {
                for seed in 0..3 {
                    for randomness in [None, Some(100.0)] {
                        let stitch = crate::model::MeanderStitch {
                            seed,
                            randomness,
                            crossings: Some(false),
                            ..of(pattern)
                        };
                        let lines = drawn(area, &stitch.params(2.0));
                        assert!(!lines.is_empty(), "{pattern:?} in shape {shape}");
                        for line in &lines {
                            assert_eq!(line.first(), line.last());
                            assert_eq!(
                                crossed(line),
                                0,
                                "{pattern:?} in shape {shape}, seed {seed}, randomness {randomness:?}"
                            );
                            let out = line.iter().filter(|&&q| !area.contains(q)).count();
                            assert_eq!(out, 0, "{pattern:?} in shape {shape}, seed {seed}: {out} points out");
                        }
                    }
                }
            }
        }
        // Let, the one with loops crosses at every loop, as it comes;
        // and so does one with figures, at each one's foot.
        let area = &shapes()[0];
        let loops = drawn(area, &of(MeanderPattern::Loopy).params(2.0));
        assert!(met_again(&loops[0]) > 20, "{}", met_again(&loops[0]));
        let hearts = |crossings: bool| {
            let hearts = crate::model::MeanderStitch {
                crossings: Some(crossings),
                ..of(MeanderPattern::Heart)
            };
            met_again(&drawn(area, &hearts.params(2.0))[0])
        };
        assert!(hearts(true) > 10, "{}", hearts(true));
        assert_eq!(hearts(false), 0);
    }

    #[test]
    fn one_line_that_goes_everywhere_and_never_crosses_itself() {
        let area = Area::rect(Rect::new(pt(0.0, 0.0), pt(40.0, 30.0)));
        let lines = meander(&area, &MeanderParams::classic(3.0, 2.0));
        assert_eq!(lines.len(), 1);
        let line = &lines[0];
        assert_eq!(line.first(), line.last());
        assert!(line.iter().all(|&p| area.contains(p)));
        assert!(line.windows(2).all(|w| w[0].distance(w[1]) <= 2.0 + 1e-9));
        assert_eq!(crossings(line), 0);
        // Everywhere: nowhere inside is far from it.
        for x in 0..=10 {
            for y in 0..=10 {
                let p = pt(3.0 + x as f64 * 3.4, 3.0 + y as f64 * 2.4);
                let far = polyline::nearest(line, p).unwrap().distance;
                assert!(far < 3.0, "{p:?} is {far} from the line");
            }
        }
        // And it's as long as a line that keeps 3 mm from itself has to be.
        let long = polyline::length(line);
        assert!(
            long > 40.0 * 30.0 / 3.0 * 0.7 && long < 40.0 * 30.0 / 3.0 * 1.3,
            "{long}"
        );
        // The same every time.
        assert_eq!(meander(&area, &MeanderParams::classic(3.0, 2.0)), lines);
    }

    #[test]
    fn each_part_of_the_area_has_its_own_line_and_a_hole_is_gone_round() {
        let two = Area::rect(Rect::new(pt(0.0, 0.0), pt(20.0, 20.0)))
            .union(&Area::rect(Rect::new(pt(40.0, 0.0), pt(60.0, 20.0))));
        assert_eq!(meander(&two, &MeanderParams::classic(2.5, 2.0)).len(), 2);
        let holed = Area::rect(Rect::new(pt(0.0, 0.0), pt(40.0, 40.0)))
            .difference(&Area::rect(Rect::new(pt(14.0, 14.0), pt(26.0, 26.0))));
        let lines = meander(&holed, &MeanderParams::classic(2.5, 2.0));
        assert_eq!(lines.len(), 1);
        assert!(lines[0].iter().all(|&p| holed.contains(p)));
        assert_eq!(crossings(&lines[0]), 0);
        // Too small for the line to turn in: nothing.
        let speck = Area::from_rings(
            &[vec![pt(0.0, 0.0), pt(2.0, 0.0), pt(2.0, 2.0), pt(0.0, 2.0)]],
            FillRule::NonZero,
        );
        assert!(meander(&speck, &MeanderParams::classic(3.0, 2.0)).is_empty());
    }
}
