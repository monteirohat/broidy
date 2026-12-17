//! A picture made lines to sew: the middles of its drawn strokes, or the
//! borders where its colors meet, each line a running stitch, a bean
//! stitch or a satin, all in one thread.
//!
//! What makes a line is found in the picture's cells and thinned to
//! chains a cell wide (`raster::strands`). Here they're a web: places
//! where lines end or meet, each with how far it is there to the side
//! of the stroke, and the strands between. Two meetings nearer each
//! other than they're wide are one (where two strokes cross, thinning
//! leaves two a hair apart); a spur that reaches less than the shortest
//! line past the stroke it grows from is taken away (a stroke's square
//! end leaves one to each corner, a bump in its side another), and so
//! is a piece of lines shorter than that all told. The web is then
//! walked into runs: from the end of a line nearest where the needle
//! is, on through each meeting along the strand that goes on
//! straightest, till there's no way on; then the nearest next, all of
//! one piece of lines before the next piece. Inside a meeting the
//! thinned cells say nothing of where the lines go, so a run goes
//! straight across it. A run is drawn out to the end of its stroke,
//! smoothed, and fitted with curves; one too short for a machine to
//! hold is sewn there and back along a run it meets.

use super::color::Color;
use super::design::Object;
use super::stitch::{RunStitch, SatinStitch, Stitch};
use crate::checks::SHORT_RUN_LENGTH;
use crate::geom::{Fit, Path, Point, Transform, polyline, pt};
use crate::raster::Raster;
use crate::raster::strands::{self, Cells, Chains};

/// Where in a picture its lines are found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineSource {
    /// Its dark strokes, each sewn down its middle: line art, a sketch,
    /// a page to color in, a logo's strokes.
    Drawn,
    /// The borders where its colors meet, or its light changes sharply:
    /// a photo, or flat art.
    Edges,
}

/// How each line is sewn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineStitch {
    Run,
    /// Each stitch sewn three times: forward, back and forward.
    Bean,
    /// A satin column down the line: as wide as the stroke is, within
    /// limits; of a border, as wide as it's asked.
    Satin,
}

/// How a picture is made lines. Millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineTrace {
    pub source: LineSource,
    /// Of drawn lines: what's darker than this is a stroke, from 0
    /// (black) to 1 (white).
    pub threshold: f64,
    /// Of edges: how faint a border is still found, from 0 (only the
    /// sharpest) to 1 (the faintest).
    pub detail: f64,
    /// A line, or a piece of lines that meet, shorter than this is left
    /// out; and so is a spur off a line that reaches less than this past
    /// the stroke it grows from.
    pub shortest: f64,
    /// How much a line's wobbles are smoothed out, from 0 (only the
    /// steps of the pixels) to 1 (a millimetre and a half's).
    pub smoothness: f64,
    pub stitch: LineStitch,
    /// A running or bean stitch's length.
    pub length: f64,
    /// Of a satin: the widest it is, down a drawn stroke; how wide it is,
    /// along a border.
    pub satin: f64,
    /// The ground, all that's the color round the picture's edge
    /// (inside what's drawn on it as well as outside), left as cloth:
    /// nothing in it is a line.
    pub bare: bool,
    pub thread: Color,
}

impl Default for LineTrace {
    fn default() -> LineTrace {
        LineTrace {
            source: LineSource::Drawn,
            threshold: 0.5,
            detail: 0.5,
            shortest: 3.0,
            smoothness: 0.4,
            stitch: LineStitch::Run,
            length: 2.5,
            satin: 3.0,
            bare: false,
            thread: Color::rgb(0x1F, 0x1F, 0x1F),
        }
    }
}

/// The finest and the coarsest a picture's cells are, mm: half its
/// pixels, within these.
const FINEST: f64 = 0.1;
const COARSEST: f64 = 0.2;
/// The most cells a picture is looked at in: coarser cells for one laid
/// larger than this allows.
const MOST_CELLS: f64 = 4.0e6;
/// Of drawn strokes: a speck of ink smaller than this is left out, and
/// a hole in a stroke smaller than this is filled, mm².
const SPECK: f64 = 0.1;
const PINHOLE: f64 = 0.25;
/// Of borders: a crumb of one shorter than this is left out, mm.
const CRUMB: f64 = 0.3;
/// Of borders, with no detail and with all of it: how far the picture's
/// blurred, mm, and how much its color must change to be a border (as
/// the eye tells colors apart, black and white 100 apart).
const BLUR: [f64; 2] = [0.5, 0.15];
const CHANGE: [f64; 2] = [36.0, 6.0];
/// How far along a line which way it goes is judged, from where it
/// leaves a meeting or ends, mm.
const HEADING: f64 = 1.0;
/// How far a run too short to hold can be from a run it meets and be
/// sewn there and back along it, mm.
const MEETS: f64 = 0.6;
/// How far a satin goes into the column of a line it meets, mm.
const OVERLAP: f64 = 0.3;
/// The narrowest satin down a drawn stroke, and the shortest satin, mm.
const NARROWEST: f64 = 1.0;
const SHORTEST_SATIN: f64 = 1.0;
/// How much a line is smoothed, with no smoothness and with all of it:
/// how far along it each point's place is averaged, mm.
const SMOOTH: [f64; 2] = [0.15, 1.65];
/// How lines are drawn in curves.
const LINE: Fit = Fit {
    tolerance: 0.05,
    corner: Some(40.0),
};

/// The lines a picture is sewn as, in the order they're sewn: an object
/// for each run of thread. `place` is where the picture lies: what takes
/// it as a square of one by one (its top left at nothing) to the page.
/// None, of a picture with no lines in it, or laid nowhere.
pub fn trace_lines(picture: &Raster, place: Transform, how: &LineTrace) -> Vec<Object> {
    let Some(grid) = Grid::of(picture, place) else {
        return Vec::new();
    };
    let (w, h, unit) = (grid.w, grid.h, grid.unit);
    let mut cells = Cells::of(picture, w, h);
    if how.bare {
        cells.without_ground(grid.rim);
    }
    let drawn = how.source == LineSource::Drawn;
    let on = if drawn {
        let mut on = cells.darker(how.threshold);
        let cells_in = |mm2: f64| ((mm2 / (unit * unit)).round() as usize).max(2);
        strands::cleaned(&mut on, w, h, cells_in(SPECK), cells_in(PINHOLE));
        on
    } else {
        let detail = how.detail.clamp(0.0, 1.0);
        let blur = BLUR[0] + (BLUR[1] - BLUR[0]) * detail;
        let change = CHANGE[0] + (CHANGE[1] - CHANGE[0]) * detail;
        let mut on = cells.borders(blur / unit, change);
        strands::cleaned(&mut on, w, h, ((CRUMB / unit).round() as usize).max(2), 4);
        on
    };
    let far = strands::distances(&on, w, h);
    let thin = strands::thinned(&on, w, h);
    let mut web = Web::of(&strands::chains(&thin, w, h), &far, &grid);
    web.tidy();
    web.close_up(unit);
    web.tidy();
    let shortest = how.shortest.max(0.0);
    web.prune(shortest, drawn);
    web.drop_short(shortest.max(SHORT_RUN_LENGTH), drawn);
    let mut shaped: Vec<Shaped> = (web.walk(grid.point(0.0, 0.0)).into_iter())
        .filter_map(|run| run.shaped(how, unit))
        .collect();
    if how.stitch != LineStitch::Satin {
        held(&mut shaped);
    }
    let mut objects = Vec::new();
    for line in shaped {
        let Some(subpath) = LINE.line(&line.points, line.closed) else {
            continue;
        };
        let length = line.length();
        let stitch = match how.stitch {
            LineStitch::Satin => Stitch::Satin(SatinStitch::of_width(line.width)),
            sewn => {
                // (Four stitches at least, so the run holds.)
                let asked = how.length.max(0.1);
                Stitch::Run(RunStitch {
                    length: Some(if length / 4.0 < asked { length / 4.0 } else { asked }),
                    bean: if sewn == LineStitch::Bean { 3 } else { 1 },
                    ..RunStitch::default()
                })
            }
        };
        let path = Path {
            subpaths: vec![subpath],
        };
        objects.push(Object::new(path, stitch, how.thread));
    }
    objects
}

/// The cells a picture is looked at in, and where they are on the page.
struct Grid {
    w: usize,
    h: usize,
    /// A cell's size, mm.
    unit: f64,
    /// How many cells the blend at a color's edge can take.
    rim: usize,
    place: Transform,
}

impl Grid {
    fn of(picture: &Raster, place: Transform) -> Option<Grid> {
        let (pw, ph) = (f64::from(picture.width()), f64::from(picture.height()));
        let across = place.apply_vector(pt(1.0, 0.0)).length();
        let down = place.apply_vector(pt(0.0, 1.0)).length();
        if pw < 1.0 || ph < 1.0 || !(across.is_finite() && down.is_finite()) || across < 1e-6 || down < 1e-6 {
            return None;
        }
        let pixel = (across / pw).min(down / ph);
        let cell = (pixel / 2.0)
            .clamp(FINEST, COARSEST)
            .max((across * down / MOST_CELLS).sqrt());
        let (w, h) = ((across / cell).round().max(1.0), (down / cell).round().max(1.0));
        let unit = (across / w * down / h).sqrt();
        Some(Grid {
            w: w as usize,
            h: h as usize,
            unit,
            rim: (pixel / unit).ceil() as usize + 1,
            place,
        })
    }

    /// Where a place on the grid is on the page (in cells, the first
    /// one's middle at a half).
    fn point(&self, x: f64, y: f64) -> Point {
        self.place.apply(pt(x / self.w as f64, y / self.h as f64))
    }

    fn middle(&self, cell: usize) -> Point {
        self.point((cell % self.w) as f64 + 0.5, (cell / self.w) as f64 + 0.5)
    }
}

/// The point `d` along a line from its start (its end, past that).
fn along(points: &[Point], d: f64) -> Point {
    let mut left = d.max(0.0);
    for two in points.windows(2) {
        let step = two[0].distance(two[1]);
        if step >= left && step > 0.0 {
            return two[0].lerp(two[1], left / step);
        }
        left -= step;
    }
    points[points.len() - 1]
}

/// A place where lines end or meet: where it is, and how far it is from
/// there to the side of the stroke, mm.
struct Node {
    at: Point,
    radius: f64,
    gone: bool,
}

/// A line from one node to another (or round a ring, with none): the
/// points between, and how far each is from the side of its stroke.
struct Strand {
    from: usize,
    to: usize,
    ring: bool,
    points: Vec<Point>,
    radii: Vec<f64>,
    gone: bool,
}

/// The lines found in a picture, as where they end or meet and the
/// strands between.
struct Web {
    nodes: Vec<Node>,
    strands: Vec<Strand>,
    /// The strands from each node, each with whether it's followed
    /// forward from there (from its `from` to its `to`). A loop off a
    /// node is there both ways.
    ends: Vec<Vec<(usize, bool)>>,
}

impl Web {
    fn of(read: &Chains, far: &[f32], grid: &Grid) -> Web {
        // (How far a cell's middle is from the nearest cell not marked,
        // less a quarter of a cell: the stroke's side is between.)
        let radius = |cell: usize| (f64::from(far[cell]) - 0.25).max(0.0) * grid.unit;
        let nodes: Vec<Node> = (read.knots.iter())
            .map(|knot| Node {
                at: grid.point(knot.at.0, knot.at.1),
                radius: knot.cells.iter().map(|&c| radius(c)).fold(0.0, f64::max),
                gone: false,
            })
            .collect();
        let mut web = Web {
            ends: vec![Vec::new(); nodes.len()],
            nodes,
            strands: Vec::new(),
        };
        for link in &read.links {
            let points = link.cells.iter().map(|&c| grid.middle(c)).collect();
            let radii = link.cells.iter().map(|&c| radius(c)).collect();
            match link.ends {
                Some((from, to)) => web.add(from, to, points, radii),
                None => web.strands.push(Strand {
                    from: usize::MAX,
                    to: usize::MAX,
                    ring: true,
                    points,
                    radii,
                    gone: false,
                }),
            }
        }
        web
    }

    fn add(&mut self, from: usize, to: usize, points: Vec<Point>, radii: Vec<f64>) {
        let s = self.strands.len();
        self.strands.push(Strand {
            from,
            to,
            ring: false,
            points,
            radii,
            gone: false,
        });
        self.ends[from].push((s, true));
        self.ends[to].push((s, false));
    }

    fn remove(&mut self, s: usize) {
        let strand = &mut self.strands[s];
        strand.gone = true;
        if !strand.ring {
            let (from, to) = (strand.from, strand.to);
            self.ends[from].retain(|&(t, _)| t != s);
            self.ends[to].retain(|&(t, _)| t != s);
        }
    }

    /// Where a strand followed `forward` (or back) begins, and ends.
    fn start_of(&self, s: usize, forward: bool) -> usize {
        let strand = &self.strands[s];
        if forward { strand.from } else { strand.to }
    }

    fn end_of(&self, s: usize, forward: bool) -> usize {
        self.start_of(s, !forward)
    }

    /// A strand's points, and how far each is from the side of its
    /// stroke, followed `forward` or back.
    fn oriented(&self, s: usize, forward: bool) -> (Vec<Point>, Vec<f64>) {
        let strand = &self.strands[s];
        let (mut points, mut radii) = (strand.points.clone(), strand.radii.clone());
        if !forward {
            points.reverse();
            radii.reverse();
        }
        (points, radii)
    }

    /// A strand from end to end, its nodes and all (a ring, back to
    /// its start).
    fn line(&self, s: usize, forward: bool) -> Vec<Point> {
        let strand = &self.strands[s];
        if strand.ring {
            return polyline::closed(&strand.points);
        }
        let mut line = vec![self.nodes[self.start_of(s, forward)].at];
        line.extend(self.oriented(s, forward).0);
        line.push(self.nodes[self.end_of(s, forward)].at);
        line
    }

    fn length(&self, s: usize) -> f64 {
        polyline::length(&self.line(s, true))
    }

    /// Whether a node is where lines meet, and not where one ends.
    fn meeting(&self, n: usize) -> bool {
        self.ends[n].len() != 1
    }

    /// Which way a strand leaves the node it's followed from: judged
    /// past the meeting there, where its cells say where it goes.
    fn leaving(&self, s: usize, forward: bool) -> Point {
        let line = self.line(s, forward);
        let n = self.start_of(s, forward);
        let past = if self.meeting(n) { self.nodes[n].radius } else { 0.0 };
        let total = polyline::length(&line);
        let way = (along(&line, (past + HEADING).min(total)) - along(&line, past.min(total))).normalized();
        match way.length() > 0.5 {
            true => way,
            false => (line[line.len() - 1] - line[0]).normalized(),
        }
    }

    /// Each node with two strands to it made a place along one strand,
    /// the two joined; nodes with none taken away.
    fn tidy(&mut self) {
        for n in 0..self.nodes.len() {
            if self.nodes[n].gone {
                continue;
            }
            match self.ends[n].len() {
                0 => self.nodes[n].gone = true,
                2 => self.merge(n),
                _ => {}
            }
        }
    }

    fn merge(&mut self, n: usize) {
        let [(first, leaves_first), (second, leaves_second)] = [self.ends[n][0], self.ends[n][1]];
        let (at, radius) = (self.nodes[n].at, self.nodes[n].radius);
        self.nodes[n].gone = true;
        self.ends[n].clear();
        if first == second {
            // A loop off it and nothing else: a ring.
            let strand = &mut self.strands[first];
            strand.points.insert(0, at);
            strand.radii.insert(0, radius);
            (strand.ring, strand.from, strand.to) = (true, usize::MAX, usize::MAX);
            return;
        }
        // (The first strand followed to the node, then the second on.)
        let (from, to) = (self.start_of(first, !leaves_first), self.end_of(second, leaves_second));
        let (mut points, mut radii) = self.oriented(first, !leaves_first);
        points.push(at);
        radii.push(radius);
        let (more, wide) = self.oriented(second, leaves_second);
        points.extend(more);
        radii.extend(wide);
        self.remove(first);
        self.remove(second);
        self.add(from, to, points, radii);
    }

    /// Meetings nearer each other than they're wide made one: where two
    /// strokes cross, thinning leaves two a hair apart.
    fn close_up(&mut self, unit: f64) {
        loop {
            let mut any = false;
            for s in 0..self.strands.len() {
                let strand = &self.strands[s];
                if strand.gone || strand.ring || strand.from == strand.to {
                    continue;
                }
                let (a, b) = (strand.from, strand.to);
                if self.ends[a].len() < 3 || self.ends[b].len() < 3 {
                    continue;
                }
                let radius = self.nodes[a].radius.max(self.nodes[b].radius);
                let line = self.line(s, true);
                let length = polyline::length(&line);
                if length >= radius + 2.0 * unit {
                    continue;
                }
                self.remove(s);
                let moved = std::mem::take(&mut self.ends[b]);
                for &(t, forward) in &moved {
                    match forward {
                        true => self.strands[t].from = a,
                        false => self.strands[t].to = a,
                    }
                }
                self.ends[a].extend(moved);
                (self.nodes[a].at, self.nodes[a].radius) = (along(&line, length / 2.0), radius);
                self.nodes[b].gone = true;
                any = true;
            }
            if !any {
                break;
            }
        }
    }

    /// How far a strand from meeting `j` to where it ends (followed
    /// `forward`) reaches past the strokes it grows from: from its tip
    /// (a drawn stroke's as far on as it's wide there) to the nearest
    /// of the others from `j`, each a stroke as wide as it is just past
    /// the meeting, straight on the way it goes there and back into the
    /// meeting's middle.
    fn reach(&self, j: usize, s: usize, forward: bool, drawn: bool) -> f64 {
        let line = self.line(s, forward);
        let length = polyline::length(&line);
        let last = line[line.len() - 1];
        let past = if drawn {
            self.nodes[self.end_of(s, forward)].radius
        } else {
            0.0
        };
        let tip = last + (last - along(&line, length - HEADING.min(length / 2.0))).normalized() * past;
        let inside = self.nodes[j].radius;
        let mut reach = f64::MAX;
        for &(t, t_forward) in &self.ends[j] {
            if t == s {
                continue;
            }
            let base = self.line(t, t_forward);
            let total = polyline::length(&base);
            let way = (along(&base, (inside + HEADING).min(total)) - along(&base, inside.min(total))).normalized();
            let from = along(&base, inside.min(total)) - way * inside;
            let on = (tip - from).dot(way);
            let far = if on > 0.0 {
                (tip - from).cross(way).abs()
            } else {
                tip.distance(from)
            };
            // (How wide it is just past the meeting.)
            let (points, radii) = self.oriented(t, t_forward);
            let (mut walked, mut at) = (0.0, self.nodes[j].at);
            let mut wide: Vec<f64> = Vec::new();
            for (point, radius) in points.into_iter().zip(radii) {
                walked += at.distance(point);
                at = point;
                if walked > inside + HEADING {
                    break;
                }
                if walked >= inside {
                    wide.push(radius);
                }
            }
            wide.sort_by(f64::total_cmp);
            let wide = wide.get(wide.len() / 2).copied().unwrap_or(0.8 * inside);
            reach = reach.min(far - wide);
        }
        match reach == f64::MAX {
            true => length + past - inside,
            false => reach,
        }
    }

    /// Spurs taken away: strands from a meeting to where they end that
    /// reach less than `shortest` past the strokes they grow from (see
    /// [`Web::reach`]), and loops off a meeting shorter than that; where
    /// that's all of what meets at one place, the two that reach
    /// furthest kept. Then those that are spurs now, for as long as
    /// there are any.
    fn prune(&mut self, shortest: f64, drawn: bool) {
        loop {
            let mut cut: Vec<usize> = Vec::new();
            for j in 0..self.nodes.len() {
                if self.nodes[j].gone || self.ends[j].len() < 3 {
                    continue;
                }
                // (How far each reaches, and how many of the node's ends
                // it is.)
                let mut spurs: Vec<(f64, usize, usize)> = Vec::new();
                for &(s, forward) in &self.ends[j] {
                    let strand = &self.strands[s];
                    if strand.from == strand.to {
                        let length = self.length(s);
                        if forward && length < shortest {
                            spurs.push((length, s, 2));
                        }
                        continue;
                    }
                    let other = self.end_of(s, forward);
                    if self.ends[other].len() != 1 {
                        continue;
                    }
                    let reach = self.reach(j, s, forward, drawn);
                    if reach < shortest {
                        spurs.push((reach, s, 1));
                    }
                }
                spurs.sort_by(|a, b| b.0.total_cmp(&a.0));
                let mut going: usize = spurs.iter().map(|spur| spur.2).sum();
                let mut kept = 0;
                if going >= self.ends[j].len() {
                    while going + 2 > self.ends[j].len() && kept < spurs.len() {
                        going -= spurs[kept].2;
                        kept += 1;
                    }
                }
                cut.extend(spurs[kept..].iter().map(|spur| spur.1));
            }
            cut.sort_unstable();
            cut.dedup();
            if cut.is_empty() {
                break;
            }
            for s in cut {
                let (from, to) = (self.strands[s].from, self.strands[s].to);
                self.remove(s);
                for n in [from, to] {
                    if self.ends[n].is_empty() {
                        self.nodes[n].gone = true;
                    }
                }
            }
            self.tidy();
        }
    }

    /// The pieces of lines that meet: each piece's nodes (none, of a
    /// ring) and strands.
    fn pieces(&self) -> Vec<(Vec<usize>, Vec<usize>)> {
        let mut pieces = Vec::new();
        let mut seen = vec![false; self.nodes.len()];
        for start in 0..self.nodes.len() {
            if seen[start] || self.nodes[start].gone {
                continue;
            }
            seen[start] = true;
            let (mut nodes, mut strands) = (vec![start], Vec::new());
            let mut k = 0;
            while k < nodes.len() {
                for &(s, forward) in &self.ends[nodes[k]] {
                    if forward {
                        strands.push(s);
                    }
                    let other = self.end_of(s, forward);
                    if !seen[other] {
                        seen[other] = true;
                        nodes.push(other);
                    }
                }
                k += 1;
            }
            pieces.push((nodes, strands));
        }
        for (s, strand) in self.strands.iter().enumerate() {
            if strand.ring && !strand.gone {
                pieces.push((Vec::new(), vec![s]));
            }
        }
        pieces
    }

    /// Pieces shorter than `shortest` all told taken away (a drawn
    /// stroke's ends as far on as it's wide there).
    fn drop_short(&mut self, shortest: f64, drawn: bool) {
        for (nodes, strands) in self.pieces() {
            let tips: f64 = (nodes.iter())
                .filter(|&&n| drawn && self.ends[n].len() == 1)
                .map(|&n| self.nodes[n].radius)
                .sum();
            let total = tips + strands.iter().map(|&s| self.length(s)).sum::<f64>();
            if total < shortest {
                for s in strands {
                    self.remove(s);
                }
                for n in nodes {
                    self.nodes[n].gone = true;
                }
            }
        }
    }

    /// The web walked into runs, from `needle`: each from the end of a
    /// line (or a meeting with an odd number of strands left to sew)
    /// nearest where the last ended, all of one piece before the next,
    /// on through each meeting along the strand that goes on straightest.
    fn walk(&self, needle: Point) -> Vec<Run> {
        let pieces = self.pieces();
        let mut sewn = vec![false; self.strands.len()];
        let left = |sewn: &[bool], n: usize| self.ends[n].iter().filter(|(s, _)| !sewn[*s]).count();
        // Where a piece is best begun from `at`, and how far that is.
        let begun = |sewn: &[bool], piece: &(Vec<usize>, Vec<usize>), at: Point| -> Option<(f64, Start)> {
            let (nodes, strands) = piece;
            if nodes.is_empty() {
                let s = strands[0];
                return (!sewn[s]).then(|| {
                    let found = polyline::nearest(&polyline::closed(&self.strands[s].points), at);
                    (found.map_or(0.0, |found| found.distance), Start::Ring(s))
                });
            }
            let nearest = |odd: bool| {
                (nodes.iter())
                    .filter(|&&n| {
                        let left = left(sewn, n);
                        left > 0 && (!odd || left % 2 == 1)
                    })
                    .map(|&n| (self.nodes[n].at.distance(at), Start::Node(n)))
                    .min_by(|a, b| a.0.total_cmp(&b.0))
            };
            nearest(true).or_else(|| nearest(false))
        };
        let mut runs = Vec::new();
        let (mut needle, mut piece): (Point, Option<usize>) = (needle, None);
        let mut open: Vec<usize> = (0..pieces.len()).collect();
        loop {
            let here = piece.and_then(|p| begun(&sewn, &pieces[p], needle).map(|(_, start)| (p, start)));
            let next = here.or_else(|| {
                open.retain(|&p| begun(&sewn, &pieces[p], needle).is_some());
                (open.iter())
                    .filter_map(|&p| begun(&sewn, &pieces[p], needle).map(|(far, start)| (far, p, start)))
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, p, start)| (p, start))
            });
            let Some((p, start)) = next else {
                break;
            };
            piece = Some(p);
            let run = match start {
                Start::Ring(s) => self.ring(s, needle, &mut sewn),
                Start::Node(n) => self.run_from(n, &mut sewn),
            };
            needle = run.points[run.points.len() - 1];
            runs.push(run);
        }
        runs
    }

    /// A ring sewn round from its point nearest `needle`.
    fn ring(&self, s: usize, needle: Point, sewn: &mut [bool]) -> Run {
        sewn[s] = true;
        let strand = &self.strands[s];
        let first = (0..strand.points.len())
            .min_by(|&a, &b| {
                strand.points[a]
                    .distance(needle)
                    .total_cmp(&strand.points[b].distance(needle))
            })
            .unwrap_or(0);
        Run {
            points: polyline::rotate_ring(&strand.points, first),
            radii: strand.radii.clone(),
            closed: true,
            tips: [Tip::Round; 2],
        }
    }

    /// A run from node `n`: on through each meeting along the strand
    /// that goes on straightest, till there's no way on. From a meeting
    /// with an odd number of strands left, along the one that's left
    /// when the rest are paired, each with the one it goes on into
    /// straightest, to be sewn through later.
    fn run_from(&self, n: usize, sewn: &mut [bool]) -> Run {
        let choices: Vec<(usize, bool)> = self.ends[n].iter().copied().filter(|(s, _)| !sewn[*s]).collect();
        let mut way = choices[0];
        if choices.len() >= 3 && choices.len() % 2 == 1 {
            let ways: Vec<Point> = choices.iter().map(|&(s, forward)| self.leaving(s, forward)).collect();
            let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
            for i in 0..ways.len() {
                for j in i + 1..ways.len() {
                    pairs.push((ways[i].dot(ways[j]), i, j));
                }
            }
            pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut paired = vec![false; ways.len()];
            for (_, i, j) in pairs {
                if !paired[i] && !paired[j] {
                    (paired[i], paired[j]) = (true, true);
                }
            }
            way = choices[paired.iter().position(|&paired| !paired).unwrap_or(0)];
        }
        let tip = |n: usize| match self.meeting(n) {
            true => Tip::Knot(self.nodes[n].radius),
            false => Tip::Free(self.nodes[n].radius),
        };
        let mut run = Run {
            points: vec![self.nodes[n].at],
            radii: Vec::new(),
            closed: false,
            tips: [tip(n), Tip::Round],
        };
        let mut at = n;
        loop {
            let (s, forward) = way;
            sewn[s] = true;
            // (Inside a meeting its cells say nothing of where the lines
            // go: the run goes straight across.)
            let (points, radii) = self.oriented(s, forward);
            let middle = self.nodes[at].at;
            let inside = if self.meeting(at) { self.nodes[at].radius } else { 0.0 };
            let since = run.points.len();
            for (point, radius) in (points.into_iter().zip(radii)).skip_while(|(p, _)| p.distance(middle) < inside) {
                run.points.push(point);
                run.radii.push(radius);
            }
            let to = self.end_of(s, forward);
            if self.meeting(to) {
                let (middle, inside) = (self.nodes[to].at, self.nodes[to].radius);
                while run.points.len() > since && run.points[run.points.len() - 1].distance(middle) < inside {
                    run.points.pop();
                    run.radii.pop();
                }
            }
            let arriving = self.leaving(s, !forward) * -1.0;
            let next = (self.ends[to].iter().copied())
                .filter(|(t, _)| !sewn[*t])
                .max_by(|&(a, a_way), &(b, b_way)| {
                    arriving
                        .dot(self.leaving(a, a_way))
                        .total_cmp(&arriving.dot(self.leaving(b, b_way)))
                });
            match next {
                Some(next) => (at, way) = (to, next),
                None => {
                    run.points.push(self.nodes[to].at);
                    run.tips[1] = tip(to);
                    return run;
                }
            }
        }
    }
}

/// Where a run is begun.
#[derive(Clone, Copy)]
enum Start {
    Node(usize),
    Ring(usize),
}

/// How a run ends: where its line ends (and how far it is there to the
/// side of the stroke), where it meets others (and how wide that
/// meeting is), or round a ring.
#[derive(Clone, Copy, Debug)]
enum Tip {
    Free(f64),
    Knot(f64),
    Round,
}

/// A run of thread as walked: its points, and how far it is from each
/// (but its ends) to the side of its stroke.
struct Run {
    points: Vec<Point>,
    radii: Vec<f64>,
    closed: bool,
    tips: [Tip; 2],
}

/// A run as it's sewn: smoothed, and how wide a satin down it is.
struct Shaped {
    points: Vec<Point>,
    closed: bool,
    width: f64,
}

impl Shaped {
    fn length(&self) -> f64 {
        match self.closed {
            true => polyline::length(&polyline::closed(&self.points)),
            false => polyline::length(&self.points),
        }
    }
}

impl Run {
    /// The run drawn out to the ends of its strokes, a satin's ends into
    /// the columns it meets, and smoothed. None, of what's too short to
    /// be sewn.
    fn shaped(self, how: &LineTrace, unit: f64) -> Option<Shaped> {
        let satin = how.stitch == LineStitch::Satin;
        let mut points = self.points;
        polyline::dedupe(&mut points, 1e-9);
        if points.len() < 2 || (self.closed && points.len() < 3) {
            return None;
        }
        if !self.closed {
            // (The end, then the line turned round and its start, and
            // turned back.)
            for tip in [self.tips[1], self.tips[0]] {
                let length = polyline::length(&points);
                let last = points[points.len() - 1];
                match tip {
                    Tip::Free(radius) if how.source == LineSource::Drawn => {
                        let on = if satin { radius / 2.0 } else { radius };
                        let way = (last - along(&points, length - HEADING.min(length / 2.0))).normalized();
                        points.push(last + way * on);
                    }
                    Tip::Knot(radius) if satin => {
                        let cut = (0.8 * radius - OVERLAP).max(0.0);
                        if length <= cut {
                            return None;
                        }
                        let end = along(&points, length - cut);
                        let mut walked = 0.0;
                        let mut kept = vec![points[0]];
                        for two in points.windows(2) {
                            walked += two[0].distance(two[1]);
                            if walked >= length - cut {
                                break;
                            }
                            kept.push(two[1]);
                        }
                        kept.push(end);
                        points = kept;
                    }
                    _ => {}
                }
                points.reverse();
            }
        }
        let sigma = SMOOTH[0] + (SMOOTH[1] - SMOOTH[0]) * how.smoothness.clamp(0.0, 1.0);
        let points = smoothed(&points, self.closed, sigma, unit / 2.0);
        let width = match how.source {
            LineSource::Drawn => {
                let mut radii = self.radii;
                radii.sort_by(f64::total_cmp);
                let middle = radii.get(radii.len() / 2).copied().unwrap_or(0.0);
                (2.0 * middle).clamp(NARROWEST, how.satin.max(NARROWEST))
            }
            LineSource::Edges => how.satin.max(0.1),
        };
        let shaped = Shaped {
            points,
            closed: self.closed,
            width,
        };
        (!satin || shaped.length() >= SHORTEST_SATIN).then_some(shaped)
    }
}

/// A line smoothed: each point's place averaged with those along the
/// line within about `sigma` of it, more the nearer (a bell's weights),
/// the points first spread `step` apart. An open line's ends stay where
/// they are, and its straight stretches straight.
fn smoothed(points: &[Point], closed: bool, sigma: f64, step: f64) -> Vec<Point> {
    let mut even = match closed {
        true => polyline::resample(&polyline::closed(points), step),
        false => polyline::resample(points, step),
    };
    if closed && even.len() > 1 {
        even.pop();
    }
    let n = even.len();
    if n < 3 || sigma <= 0.0 {
        return even;
    }
    let spread = sigma / step;
    let reach = (3.0 * spread).ceil() as isize;
    let weights: Vec<f64> = (-reach..=reach)
        .map(|k| (-((k * k) as f64) / (2.0 * spread * spread)).exp())
        .collect();
    let sum: f64 = weights.iter().sum();
    let last = n as isize - 1;
    // (Past an open line's end, the line turned about that end.)
    let at = |k: isize| -> Point {
        if closed {
            even[k.rem_euclid(n as isize) as usize]
        } else if k < 0 {
            even[0] * 2.0 - even[(-k).min(last) as usize]
        } else if k > last {
            even[last as usize] * 2.0 - even[(2 * last - k).max(0) as usize]
        } else {
            even[k as usize]
        }
    };
    let mut out: Vec<Point> = (0..n as isize)
        .map(|i| {
            let mut total = pt(0.0, 0.0);
            for (k, &weight) in (-reach..=reach).zip(&weights) {
                total += at(i + k) * weight;
            }
            total / sum
        })
        .collect();
    if !closed {
        (out[0], out[n - 1]) = (even[0], even[n - 1]);
    }
    out
}

/// Runs too short for a machine to hold sewn there and back along a run
/// they meet, from the place on it nearest them; those that meet none
/// left out.
fn held(shaped: &mut Vec<Shaped>) {
    let mut k = 0;
    while k < shaped.len() {
        if shaped[k].length() >= SHORT_RUN_LENGTH {
            k += 1;
            continue;
        }
        let short = shaped.remove(k);
        if short.closed {
            continue;
        }
        let ends = [short.points[0], short.points[short.points.len() - 1]];
        // (How far, the run it meets, which end meets it, and where.)
        let mut best: Option<(f64, usize, usize, polyline::Nearest)> = None;
        for (j, host) in shaped.iter().enumerate() {
            let line = match host.closed {
                true => polyline::closed(&host.points),
                false => host.points.clone(),
            };
            for (end, &at) in ends.iter().enumerate() {
                if let Some(found) = polyline::nearest(&line, at)
                    && found.distance <= MEETS
                    && best.as_ref().is_none_or(|best| found.distance < best.0)
                {
                    best = Some((found.distance, j, end, found));
                }
            }
        }
        let Some((_, j, end, found)) = best else {
            continue;
        };
        let mut out = short.points;
        if end == 1 {
            out.reverse();
        }
        let mut there = vec![found.point];
        there.extend(out.iter().copied());
        there.extend(out.iter().rev().skip(1).copied());
        there.push(found.point);
        let host = &mut shaped[j].points;
        let at = (found.segment + 1).min(host.len());
        host.splice(at..at, there);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, Point, polyline, pt};
    use crate::model::{Design, SatinColumn, Stitch};

    const WHITE: [f64; 3] = [255.0, 255.0, 255.0];
    const INK: [f64; 3] = [25.0, 25.0, 30.0];

    /// A picture 300 by 200 drawn by `at` (a color for a place, or None
    /// for nothing there), its edges softened as a drawing program's
    /// are.
    fn painted(at: impl Fn(f64, f64) -> Option<[f64; 3]>) -> Raster {
        Raster::from_fn(300, 200, |x, y| {
            let (mut sum, mut solid) = ([0.0; 3], 0.0);
            for k in 0..9 {
                let (px, py) = (
                    f64::from(x) + (f64::from(k % 3) + 0.5) / 3.0,
                    f64::from(y) + (f64::from(k / 3) + 0.5) / 3.0,
                );
                if let Some(color) = at(px, py) {
                    for (sum, part) in sum.iter_mut().zip(color) {
                        *sum += part;
                    }
                    solid += 1.0;
                }
            }
            if solid == 0.0 {
                return [0, 0, 0, 0];
            }
            [
                (sum[0] / solid) as u8,
                (sum[1] / solid) as u8,
                (sum[2] / solid) as u8,
                (solid / 9.0 * 255.0) as u8,
            ]
        })
    }

    /// Dark strokes on white: wherever `inked` says.
    fn inked(inked: impl Fn(f64, f64) -> bool) -> Raster {
        painted(move |x, y| Some(if inked(x, y) { INK } else { WHITE }))
    }

    /// Laid 60 mm wide (a pixel a fifth of a millimetre), its middle at
    /// the page's.
    fn laid() -> Transform {
        Transform::translate(pt(-30.0, -20.0)).then_first(Transform::scale(60.0, 40.0))
    }

    /// Where a place of the picture (in its pixels) is on the page.
    fn on_page(x: f64, y: f64) -> Point {
        pt(x * 0.2 - 30.0, y * 0.2 - 20.0)
    }

    /// Whether a place is within `half` of the segment from `a` to `b`
    /// (in the picture's pixels).
    fn along(x: f64, y: f64, a: (f64, f64), b: (f64, f64), half: f64) -> bool {
        let (p, a, b) = (pt(x, y), pt(a.0, a.1), pt(b.0, b.1));
        crate::geom::distance_to_segment(p, a, b).0 <= half
    }

    /// Each object's line as points, closed ones back to their start.
    fn lines(found: &[Object]) -> Vec<Vec<Point>> {
        (found.iter())
            .flat_map(|object| object.path.flatten(0.01))
            .map(|line| match line.closed {
                true => polyline::closed(&line.points),
                false => line.points,
            })
            .collect()
    }

    fn first_and_last(path: &Path) -> (Point, Point) {
        let flat = path.flatten(0.01);
        let points = &flat[0].points;
        (points[0], points[points.len() - 1])
    }

    /// A ring 12 mm from its middle to the middle of its stroke, the
    /// stroke 1.6 mm wide.
    fn ring() -> Raster {
        inked(|x, y| (56.0..=64.0).contains(&(x - 150.0).hypot(y - 100.0)))
    }

    #[test]
    fn a_drawn_ring_is_one_closed_line_down_the_middle_of_its_stroke() {
        let found = trace_lines(&ring(), laid(), &LineTrace::default());
        assert_eq!(
            found.len(),
            1,
            "{:?}",
            found.iter().map(|o| &o.path).collect::<Vec<_>>()
        );
        let ring = &found[0];
        assert!(matches!(ring.stitch, Stitch::Run(_)), "{:?}", ring.stitch);
        assert_eq!(ring.thread, LineTrace::default().thread);
        assert_eq!(ring.path.subpaths.len(), 1);
        assert!(ring.path.subpaths[0].closed);
        // Down the middle of the stroke, all the way round, to within a
        // tenth of its width.
        let points = &lines(&found)[0];
        let worst = (points.iter()).fold(0.0f64, |worst, p| worst.max((p.length() - 12.0).abs()));
        assert!(worst < 0.16, "{worst}");
        let mut turns: Vec<f64> = points.iter().map(|p| p.y.atan2(p.x).to_degrees()).collect();
        turns.sort_by(f64::total_cmp);
        let widest =
            (turns.windows(2).map(|two| two[1] - two[0])).fold(turns[0] + 360.0 - turns[turns.len() - 1], f64::max);
        assert!(widest < 10.0, "{widest}");
    }

    #[test]
    fn an_x_is_two_lines_each_straight_on_through_where_they_cross() {
        let x = inked(|x, y| {
            along(x, y, (60.0, 30.0), (240.0, 170.0), 4.0) || along(x, y, (60.0, 170.0), (240.0, 30.0), 4.0)
        });
        let found = trace_lines(&x, laid(), &LineTrace::default());
        assert_eq!(
            found.len(),
            2,
            "{:?}",
            found.iter().map(|o| &o.path).collect::<Vec<_>>()
        );
        for (object, ends) in found
            .iter()
            .zip([[(60.0, 30.0), (240.0, 170.0)], [(60.0, 170.0), (240.0, 30.0)]])
        {
            // From the top left first: each from end to end of its stroke
            // (to within a millimetre, its round ends reaching 0.8 mm
            // past the ends of its middle), and straight through the
            // middle.
            let (first, last) = first_and_last(&object.path);
            let (a, b) = (on_page(ends[0].0, ends[0].1), on_page(ends[1].0, ends[1].1));
            let (near, far) = match first.distance(a) < first.distance(b) {
                true => (a, b),
                false => (b, a),
            };
            assert!(
                first.distance(near) < 1.0 && last.distance(far) < 1.0,
                "{first:?} {last:?}"
            );
            let points = &lines(std::slice::from_ref(object))[0];
            let across = (b - a).normalized();
            let off = (points.iter()).fold(0.0f64, |worst, &p| worst.max((p - a).cross(across).abs()));
            assert!(off < 0.25, "{off}");
        }
        // The first begun at the top left, the end nearest where the
        // needle starts.
        let (first, _) = first_and_last(&found[0].path);
        assert!(first.distance(on_page(60.0, 30.0)) < 1.0, "{first:?}");
    }

    /// A bar across, 1.6 mm wide, with a spur up off it at 100 (reaching
    /// 1.6 mm past it) and a branch down at 200 (8 mm past it).
    fn spurred() -> Raster {
        inked(|x, y| {
            let bar = (40.0..=260.0).contains(&x) && (96.0..=104.0).contains(&y);
            let spur = (96.0..=104.0).contains(&x) && (88.0..=100.0).contains(&y);
            let branch = (196.0..=204.0).contains(&x) && (100.0..=144.0).contains(&y);
            bar || spur || branch
        })
    }

    #[test]
    fn a_spur_shorter_than_the_shortest_line_is_dropped_and_a_longer_branch_kept() {
        let how = LineTrace {
            shortest: 3.0,
            ..LineTrace::default()
        };
        let found = trace_lines(&spurred(), laid(), &how);
        let all: Vec<Point> = lines(&found).concat();
        // Nothing reaches up into the spur (the bar's top is at -0.8 mm,
        // the spur's at -2.4); the branch reaches down to 8.8 mm.
        let (top, bottom) = (all.iter()).fold((f64::MAX, f64::MIN), |(top, bottom), p| (top.min(p.y), bottom.max(p.y)));
        assert!(top > -0.9, "{top}");
        assert!((bottom - 8.8).abs() < 0.6, "{bottom}");
        // The bar and the branch: two runs, the branch sewn on from the bar.
        assert_eq!(found.len(), 2);
        // A spur that's long enough is kept.
        let how = LineTrace {
            shortest: 1.0,
            ..LineTrace::default()
        };
        let found = trace_lines(&spurred(), laid(), &how);
        let top = lines(&found).concat().iter().fold(f64::MAX, |top, p| top.min(p.y));
        assert!((top + 2.4).abs() < 0.6, "{top}");
        assert_eq!(found.len(), 3);
    }

    #[test]
    fn a_spur_too_short_to_be_a_run_of_its_own_is_sewn_there_and_back_from_the_line_it_grows_from() {
        // A bar, and a tick up off it reaching 1.2 mm past it: kept, as
        // it reaches past a shortest line of 1 mm, but from where it
        // meets the bar to its tip it's under the 2 mm a run must be.
        let ticked = inked(|x, y| {
            (40.0..=260.0).contains(&x) && (96.0..=104.0).contains(&y)
                || (146.0..=154.0).contains(&x) && (90.0..=100.0).contains(&y)
        });
        let how = LineTrace {
            shortest: 1.0,
            ..LineTrace::default()
        };
        for stitch in [LineStitch::Run, LineStitch::Bean] {
            let found = trace_lines(&ticked, laid(), &LineTrace { stitch, ..how });
            assert_eq!(found.len(), 1, "{stitch:?}");
            let points = &lines(&found)[0];
            let top = points.iter().fold(f64::MAX, |top, p| top.min(p.y));
            assert!((top + 2.0).abs() < 0.5, "{stitch:?}: {top}");
            // Along the bar from end to end.
            let (first, last) = first_and_last(&found[0].path);
            assert!(
                first.distance(on_page(40.0, 100.0)) < 0.5 && last.distance(on_page(260.0, 100.0)) < 0.5,
                "{first:?} {last:?}"
            );
            let mut design = Design::new("ticked");
            design.add(found[0].clone());
            let plan = crate::plan::plan(&design);
            let issues = crate::checks::check(&design, &plan);
            assert!(
                !issues
                    .iter()
                    .any(|issue| matches!(issue.problem, crate::checks::Problem::ShortRun { .. })),
                "{issues:?}"
            );
        }
    }

    #[test]
    fn where_two_colors_meet_is_one_line_along_the_border() {
        let halves = painted(|x, _| {
            Some(if x < 150.0 {
                [150.0, 30.0, 40.0]
            } else {
                [170.0, 205.0, 235.0]
            })
        });
        let how = LineTrace {
            source: LineSource::Edges,
            ..LineTrace::default()
        };
        let found = trace_lines(&halves, laid(), &how);
        assert_eq!(
            found.len(),
            1,
            "{:?}",
            found.iter().map(|o| &o.path).collect::<Vec<_>>()
        );
        let points = &lines(&found)[0];
        assert!(points.iter().all(|p| p.x.abs() < 0.15), "{points:?}");
        let (top, bottom) =
            (points.iter()).fold((f64::MAX, f64::MIN), |(top, bottom), p| (top.min(p.y), bottom.max(p.y)));
        assert!(top < -19.0 && bottom > 19.0, "{top} {bottom}");
        // Drawn lines find nothing in it: neither half is a stroke.
        let found = trace_lines(
            &halves,
            laid(),
            &LineTrace {
                threshold: 0.2,
                ..LineTrace::default()
            },
        );
        assert!(found.is_empty());
    }

    #[test]
    fn a_subject_cut_out_has_its_outline_found_and_the_ground_can_be_left_out() {
        // A disc on nothing: its edge is a border, one ring round it.
        let disc = painted(|x, y| ((x - 150.0).hypot(y - 100.0) <= 70.0).then_some([200.0, 200.0, 190.0]));
        let edges = LineTrace {
            source: LineSource::Edges,
            ..LineTrace::default()
        };
        let found = trace_lines(&disc, laid(), &edges);
        assert_eq!(found.len(), 1);
        assert!(found[0].path.subpaths[0].closed);
        let worst = lines(&found)[0]
            .iter()
            .fold(0.0f64, |worst, p| worst.max((p.length() - 14.0).abs()));
        assert!(worst < 0.2, "{worst}");
        // A ring drawn on a white disc on a dark ground: the ground is as
        // dark as a stroke, and all of it is lines, unless it's left out.
        let framed = painted(|x, y| {
            let far = (x - 150.0).hypot(y - 100.0);
            Some(match far {
                far if (36.0..=44.0).contains(&far) => INK,
                far if far <= 90.0 => WHITE,
                _ => [90.0, 90.0, 95.0],
            })
        });
        let much = trace_lines(&framed, laid(), &LineTrace::default());
        assert!(lines(&much).concat().iter().any(|p| p.x.abs() > 20.0), "{}", much.len());
        let bare = LineTrace {
            bare: true,
            ..LineTrace::default()
        };
        let found = trace_lines(&framed, laid(), &bare);
        assert_eq!(found.len(), 1);
        let worst = lines(&found)[0]
            .iter()
            .fold(0.0f64, |worst, p| worst.max((p.length() - 8.0).abs()));
        assert!(worst < 0.16, "{worst}");
    }

    #[test]
    fn a_drawing_on_paper_as_dark_as_a_stroke_is_its_strokes_alone_where_the_paper_is_left_out_inside_them_too() {
        // On gray paper darker than half, a ring 1.6 mm wide and a line
        // 0.6 mm wide. The paper's the color round the edge, inside the
        // ring as outside it; and what's darker than the paper beside it
        // is ink, where what's blended with it isn't.
        const PAPER: [f64; 3] = [110.0, 110.0, 110.0];
        let drawn = painted(|x, y| {
            let ring = (36.0..=44.0).contains(&(x - 150.0).hypot(y - 90.0));
            let line = (60.0..=240.0).contains(&x) && (160.0..=163.0).contains(&y);
            Some(if ring || line { INK } else { PAPER })
        });
        let bare = LineTrace {
            bare: true,
            ..LineTrace::default()
        };
        let found = trace_lines(&drawn, laid(), &bare);
        let closed: Vec<bool> = (found.iter()).map(|object| object.path.subpaths[0].closed).collect();
        assert_eq!(closed.len(), 2, "{closed:?}");
        let ring = (found.iter())
            .find(|object| object.path.subpaths[0].closed)
            .expect("the ring, closed");
        let middle = on_page(150.0, 90.0);
        let worst = (lines(std::slice::from_ref(ring))[0].iter())
            .fold(0.0f64, |worst, p| worst.max((p.distance(middle) - 8.0).abs()));
        assert!(worst < 0.16, "{worst}");
        let line = (found.iter())
            .find(|object| !object.path.subpaths[0].closed)
            .expect("the line");
        let bounds = line.bounds();
        assert!(
            (bounds.width() - 36.0).abs() < 1.0 && (bounds.center().y - on_page(150.0, 161.5).y).abs() < 0.15,
            "{bounds:?}"
        );
    }

    /// Five strokes in a row along the top, each 8 mm long and 1.6 mm
    /// wide, 4 mm apart; and a T under them.
    fn strokes_and_a_t() -> Raster {
        inked(|x, y| {
            let row = (36.0..=44.0).contains(&y)
                && (0..5).any(|k| (f64::from(k) * 60.0 + 20.0..=f64::from(k) * 60.0 + 60.0).contains(&x));
            let bar = (60.0..=240.0).contains(&x) && (136.0..=144.0).contains(&y);
            let stem = (146.0..=154.0).contains(&x) && (140.0..=190.0).contains(&y);
            row || bar || stem
        })
    }

    #[test]
    fn lines_are_sewn_the_nearest_next_from_its_nearer_end_and_those_that_meet_as_one_run() {
        let found = trace_lines(&strokes_and_a_t(), laid(), &LineTrace::default());
        // The five strokes, then the T: its bar and stem in two runs, one
        // of them going on from one into the other.
        assert_eq!(
            found.len(),
            7,
            "{:?}",
            found.iter().map(|o| first_and_last(&o.path)).collect::<Vec<_>>()
        );
        let ends: Vec<(Point, Point)> = found.iter().map(|o| first_and_last(&o.path)).collect();
        for (k, (first, last)) in ends[..5].iter().enumerate() {
            // Left to right, each from its left end.
            let middle = on_page(f64::from(k as u32) * 60.0 + 40.0, 40.0);
            assert!(first.midpoint(*last).distance(middle) < 0.6, "{k}: {first:?} {last:?}");
            assert!(first.x < last.x, "{k}: {first:?} {last:?}");
        }
        // Each begun at the end of it nearer where the last ended.
        for two in ends.windows(2) {
            let ((_, was), (first, last)) = (two[0], two[1]);
            assert!(
                was.distance(first) <= was.distance(last) + 1e-9,
                "{was:?} to {first:?} {last:?}"
            );
        }
        // So the needle goes no further between them than the gaps between
        // the strokes, and then to the T and between its two runs.
        let jumps: f64 = ends.windows(2).map(|two| two[0].1.distance(two[1].0)).sum();
        assert!(jumps < 4.0 * 4.0 + 25.0 + 20.0, "{jumps}");
        let t: Vec<Point> = lines(&found[5..]).concat();
        assert!(t.iter().any(|p| p.y > 17.0) && t.iter().all(|p| p.y > 7.0));
    }

    #[test]
    fn each_stitch_sews_as_its_named() {
        // The ring, and a stroke 8 mm wide under it.
        let drawn = inked(|x, y| {
            (56.0..=64.0).contains(&(x - 150.0).hypot(y - 100.0))
                || (40.0..=110.0).contains(&x) && (160.0..=200.0).contains(&y)
        });
        let sewn = |stitch: LineStitch| {
            let how = LineTrace {
                stitch,
                length: 2.0,
                satin: 4.0,
                ..LineTrace::default()
            };
            let mut design = Design::new("lines");
            for object in trace_lines(&drawn, laid(), &how) {
                design.add(object);
            }
            design
        };
        let run = sewn(LineStitch::Run);
        assert_eq!(run.objects.len(), 2);
        assert!(
            run.objects
                .iter()
                .all(|o| matches!(&o.stitch, Stitch::Run(r) if r.bean == 1 && r.length == Some(2.0)))
        );
        let bean = sewn(LineStitch::Bean);
        assert!(
            bean.objects
                .iter()
                .all(|o| matches!(&o.stitch, Stitch::Run(r) if r.bean == 3 && r.length == Some(2.0)))
        );
        let satin = sewn(LineStitch::Satin);
        let widths: Vec<f64> = (satin.objects.iter())
            .map(|o| match &o.stitch {
                Stitch::Satin(s) if s.column == SatinColumn::Centerline => s.width,
                other => panic!("{other:?}"),
            })
            .collect();
        // As wide as the ring's stroke; the wide stroke no wider than the
        // widest asked.
        assert!((widths[0] - 1.6).abs() < 0.25, "{widths:?}");
        assert_eq!(widths[1], 4.0);
        let stitches = |design: &Design| crate::plan::plan(design).stitch_count();
        let (once, thrice) = (stitches(&run), stitches(&bean));
        assert!(thrice > once * 5 / 2 && thrice < once * 7 / 2, "{once} {thrice}");
        assert!(stitches(&satin) > once, "{} {once}", stitches(&satin));
        // Along a border, a satin is as wide as asked.
        let halves = painted(|x, _| Some(if x < 150.0 { INK } else { WHITE }));
        let edges = LineTrace {
            source: LineSource::Edges,
            stitch: LineStitch::Satin,
            satin: 2.5,
            ..LineTrace::default()
        };
        let found = trace_lines(&halves, laid(), &edges);
        assert!(
            matches!(&found[0].stitch, Stitch::Satin(s) if s.width == 2.5),
            "{:?}",
            found[0].stitch
        );
    }

    #[test]
    fn whats_traced_is_sewn_with_nothing_too_short_for_a_machine_to_hold() {
        // The ring, the X, an H whose posts are close, a tick off a
        // stroke reaching only a millimetre past it, a dash shorter than
        // a run of thread can be, and a wave.
        let drawn = inked(|x, y| {
            let ring = (26.0..=34.0).contains(&(x - 60.0).hypot(y - 60.0));
            let x_ = along(x, y, (120.0, 30.0), (180.0, 90.0), 4.0) || along(x, y, (120.0, 90.0), (180.0, 30.0), 4.0);
            let h = ((206.0..=214.0).contains(&x) || (222.0..=230.0).contains(&x)) && (30.0..=90.0).contains(&y)
                || (210.0..=226.0).contains(&x) && (56.0..=64.0).contains(&y);
            let tick = (250.0..=280.0).contains(&x) && (36.0..=44.0).contains(&y)
                || (261.0..=267.0).contains(&x) && (30.0..=40.0).contains(&y);
            let dash = (40.0..=46.0).contains(&x) && (150.0..=156.0).contains(&y);
            let wave = (y - 150.0 - 20.0 * ((x - 100.0) / 15.0).sin()).abs() <= 4.0 && (100.0..=280.0).contains(&x);
            ring || x_ || h || tick || dash || wave
        });
        let ways = [LineSource::Drawn, LineSource::Edges]
            .into_iter()
            .flat_map(|source| [LineStitch::Run, LineStitch::Bean, LineStitch::Satin].map(|stitch| (source, stitch)));
        for (source, stitch) in ways {
            let how = LineTrace {
                source,
                stitch,
                shortest: 1.0,
                ..LineTrace::default()
            };
            let mut design = Design::new("lines");
            let found = trace_lines(&drawn, laid(), &how);
            assert!(found.len() >= 5, "{source:?} {stitch:?}: {}", found.len());
            for object in found {
                design.add(object);
            }
            let plan = crate::plan::plan(&design);
            assert!(plan.notes.is_empty(), "{source:?} {stitch:?}: {:?}", plan.notes);
            let issues = crate::checks::check(&design, &plan);
            let bad: Vec<_> = (issues.iter())
                .filter(|issue| {
                    issue.severity == crate::checks::Severity::Error
                        || matches!(
                            issue.problem,
                            crate::checks::Problem::ShortRun { .. }
                                | crate::checks::Problem::TinyStitches { .. }
                                | crate::checks::Problem::ShortStitch { .. }
                                | crate::checks::Problem::Knot { .. }
                                | crate::checks::Problem::LongStitch { .. }
                        )
                })
                .collect();
            assert!(bad.is_empty(), "{source:?} {stitch:?}: {bad:?}");
        }
    }

    #[test]
    fn a_picture_with_no_lines_or_laid_nowhere_is_none() {
        let blank = Raster::from_fn(40, 40, |_, _| [255; 4]);
        assert!(trace_lines(&blank, laid(), &LineTrace::default()).is_empty());
        assert!(trace_lines(&ring(), Transform::scale(0.0, 0.0), &LineTrace::default()).is_empty());
        let edges = LineTrace {
            source: LineSource::Edges,
            ..LineTrace::default()
        };
        assert!(trace_lines(&blank, laid(), &edges).is_empty());
    }
}
