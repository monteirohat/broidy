//! Drawn paths: lines and Bézier curves, as a drawing program has them.
//!
//! A [`Path`] is what an object's outline is kept as. The stitch
//! generators don't work on curves: they ask for the path flattened into
//! straight pieces ([`Path::flatten`]).

use super::point::{Point, pt};
use super::transform::{Rect, Transform};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt::Write as _;

/// One piece of a subpath, from where the last one ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment {
    Line(Point),
    /// A quadratic curve: its control point, then its end.
    Quad(Point, Point),
    /// A cubic curve: its two control points, then its end.
    Cubic(Point, Point, Point),
}

impl Segment {
    /// Where the segment ends.
    pub fn end(&self) -> Point {
        match *self {
            Segment::Line(p) | Segment::Quad(_, p) | Segment::Cubic(_, _, p) => p,
        }
    }

    fn map(&self, f: impl Fn(Point) -> Point) -> Segment {
        match *self {
            Segment::Line(p) => Segment::Line(f(p)),
            Segment::Quad(c, p) => Segment::Quad(f(c), f(p)),
            Segment::Cubic(c1, c2, p) => Segment::Cubic(f(c1), f(c2), f(p)),
        }
    }
}

/// One stroke of the pen: a start and the segments from it.
#[derive(Clone, Debug, PartialEq)]
pub struct Subpath {
    pub start: Point,
    pub segments: Vec<Segment>,
    /// Joined back to its start.
    pub closed: bool,
}

impl Subpath {
    pub fn new(start: Point) -> Subpath {
        Subpath {
            start,
            segments: Vec::new(),
            closed: false,
        }
    }

    /// A subpath of straight pieces through `points`.
    pub fn polyline(points: &[Point], closed: bool) -> Option<Subpath> {
        let (&start, rest) = points.split_first()?;
        Some(Subpath {
            start,
            segments: rest.iter().map(|&p| Segment::Line(p)).collect(),
            closed,
        })
    }

    pub fn end(&self) -> Point {
        self.segments.last().map_or(self.start, Segment::end)
    }

    /// The subpath in straight pieces no further than `tol` from the
    /// curve. A closed one doesn't repeat its start at the end.
    pub fn flatten(&self, tol: f64) -> Vec<Point> {
        let mut out = vec![self.start];
        let mut at = self.start;
        for seg in &self.segments {
            match *seg {
                Segment::Line(p) => out.push(p),
                Segment::Quad(c, p) => flatten_quad(at, c, p, tol, &mut out),
                Segment::Cubic(c1, c2, p) => flatten_cubic(at, c1, c2, p, tol, &mut out),
            }
            at = seg.end();
        }
        // Points that fall on each other tell the stitches nothing.
        out.dedup_by(|b, a| a.distance(*b) < 1e-9);
        if self.closed && out.len() > 1 && out[0].distance(out[out.len() - 1]) < 1e-9 {
            out.pop();
        }
        out
    }

    /// The same subpath drawn from its other end.
    pub fn reversed(&self) -> Subpath {
        let mut starts = vec![self.start];
        starts.extend(self.segments.iter().map(Segment::end));
        let segments = self
            .segments
            .iter()
            .enumerate()
            .rev()
            .map(|(i, seg)| match *seg {
                Segment::Line(_) => Segment::Line(starts[i]),
                Segment::Quad(c, _) => Segment::Quad(c, starts[i]),
                Segment::Cubic(c1, c2, _) => Segment::Cubic(c2, c1, starts[i]),
            })
            .collect();
        Subpath {
            start: self.end(),
            segments,
            closed: self.closed,
        }
    }
}

/// A flattened subpath: straight pieces, and whether they close.
#[derive(Clone, Debug, PartialEq)]
pub struct Flat {
    pub points: Vec<Point>,
    pub closed: bool,
}

/// A drawn outline: any number of subpaths.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    pub subpaths: Vec<Subpath>,
}

/// How far a flattened curve may stray from the true one, mm, unless a
/// caller says otherwise: well under a thread's width.
pub const FLATTEN_TOLERANCE: f64 = 0.03;

impl Path {
    pub fn new() -> Path {
        Path::default()
    }

    pub fn is_empty(&self) -> bool {
        self.subpaths.iter().all(|s| s.segments.is_empty())
    }

    // --- building -------------------------------------------------------

    pub fn move_to(&mut self, p: Point) -> &mut Path {
        self.subpaths.push(Subpath::new(p));
        self
    }

    fn current(&mut self) -> &mut Subpath {
        if self.subpaths.last().is_none_or(|s| s.closed) {
            // Drawing on after a close starts where the closed one did.
            let at = self.subpaths.last().map_or(Point::ZERO, |s| s.start);
            self.subpaths.push(Subpath::new(at));
        }
        self.subpaths.last_mut().unwrap()
    }

    pub fn line_to(&mut self, p: Point) -> &mut Path {
        self.current().segments.push(Segment::Line(p));
        self
    }

    pub fn quad_to(&mut self, c: Point, p: Point) -> &mut Path {
        self.current().segments.push(Segment::Quad(c, p));
        self
    }

    pub fn cubic_to(&mut self, c1: Point, c2: Point, p: Point) -> &mut Path {
        self.current().segments.push(Segment::Cubic(c1, c2, p));
        self
    }

    pub fn close(&mut self) -> &mut Path {
        if let Some(s) = self.subpaths.last_mut() {
            s.closed = true;
        }
        self
    }

    /// A path of straight pieces through `points`.
    pub fn polyline(points: &[Point], closed: bool) -> Path {
        Path {
            subpaths: Subpath::polyline(points, closed).into_iter().collect(),
        }
    }

    pub fn line(a: Point, b: Point) -> Path {
        Path::polyline(&[a, b], false)
    }

    pub fn rect(r: Rect) -> Path {
        Path::polyline(&[r.min, pt(r.max.x, r.min.y), r.max, pt(r.min.x, r.max.y)], true)
    }

    /// An ellipse, in four cubic curves.
    pub fn ellipse(center: Point, rx: f64, ry: f64) -> Path {
        // The handle length that brings a cubic closest to a quarter circle.
        const K: f64 = 0.552_284_749_830_793_4;
        let (c, kx, ky) = (center, rx * K, ry * K);
        let mut p = Path::new();
        p.move_to(pt(c.x + rx, c.y))
            .cubic_to(pt(c.x + rx, c.y + ky), pt(c.x + kx, c.y + ry), pt(c.x, c.y + ry))
            .cubic_to(pt(c.x - kx, c.y + ry), pt(c.x - rx, c.y + ky), pt(c.x - rx, c.y))
            .cubic_to(pt(c.x - rx, c.y - ky), pt(c.x - kx, c.y - ry), pt(c.x, c.y - ry))
            .cubic_to(pt(c.x + kx, c.y - ry), pt(c.x + rx, c.y - ky), pt(c.x + rx, c.y))
            .close();
        p
    }

    pub fn circle(center: Point, radius: f64) -> Path {
        Path::ellipse(center, radius, radius)
    }

    /// A regular polygon of `sides` corners, the first one straight up.
    pub fn regular_polygon(center: Point, radius: f64, sides: usize) -> Path {
        let sides = sides.max(3);
        let pts: Vec<Point> = (0..sides)
            .map(|i| {
                let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * i as f64 / sides as f64;
                center + Point::from_angle(a) * radius
            })
            .collect();
        Path::polyline(&pts, true)
    }

    /// A star of `points` tips, the first one straight up; `inner` is the
    /// radius of the notches between them.
    pub fn star(center: Point, outer: f64, inner: f64, points: usize) -> Path {
        let n = points.max(2) * 2;
        let pts: Vec<Point> = (0..n)
            .map(|i| {
                let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * i as f64 / n as f64;
                center + Point::from_angle(a) * if i % 2 == 0 { outer } else { inner }
            })
            .collect();
        Path::polyline(&pts, true)
    }

    // --- reading --------------------------------------------------------

    /// Every subpath in straight pieces no further than `tol` from the
    /// curve. Subpaths with nothing drawn are left out.
    pub fn flatten(&self, tol: f64) -> Vec<Flat> {
        self.subpaths
            .iter()
            .filter(|s| !s.segments.is_empty())
            .map(|s| Flat {
                points: s.flatten(tol),
                closed: s.closed,
            })
            .filter(|f| f.points.len() >= 2)
            .collect()
    }

    /// The box round the path. (Round its curves' control points too, so
    /// it can be a little generous.)
    pub fn bounds(&self) -> Rect {
        let mut r = Rect::EMPTY;
        for s in &self.subpaths {
            r.add(s.start);
            for seg in &s.segments {
                match *seg {
                    Segment::Line(p) => r.add(p),
                    Segment::Quad(c, p) => {
                        r.add(c);
                        r.add(p);
                    }
                    Segment::Cubic(c1, c2, p) => {
                        r.add(c1);
                        r.add(c2);
                        r.add(p);
                    }
                }
            }
        }
        r
    }

    /// The box round the path as it's drawn, curves measured as curves.
    pub fn tight_bounds(&self) -> Rect {
        let mut r = Rect::EMPTY;
        for f in self.flatten(FLATTEN_TOLERANCE) {
            for p in f.points {
                r.add(p);
            }
        }
        r
    }

    pub fn transformed(&self, t: Transform) -> Path {
        Path {
            subpaths: self
                .subpaths
                .iter()
                .map(|s| Subpath {
                    start: t.apply(s.start),
                    segments: s.segments.iter().map(|seg| seg.map(|p| t.apply(p))).collect(),
                    closed: s.closed,
                })
                .collect(),
        }
    }

    /// Whether every subpath is closed (and there is one).
    pub fn is_closed(&self) -> bool {
        !self.subpaths.is_empty() && self.subpaths.iter().all(|s| s.closed)
    }

    // --- as text --------------------------------------------------------

    /// The path as SVG path data (`M 0 0 L 10 0 … Z`), absolute
    /// coordinates, to `decimals` places.
    pub fn to_svg(&self, decimals: usize) -> String {
        let mut out = String::new();
        let num = |v: f64| {
            let s = format!("{v:.decimals$}");
            let s = if s.contains('.') {
                s.trim_end_matches('0').trim_end_matches('.')
            } else {
                &s
            };
            if s == "-0" { "0".to_string() } else { s.to_string() }
        };
        let put = |out: &mut String, cmd: char, pts: &[Point]| {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push(cmd);
            for p in pts {
                let _ = write!(out, " {} {}", num(p.x), num(p.y));
            }
        };
        for s in &self.subpaths {
            put(&mut out, 'M', &[s.start]);
            for seg in &s.segments {
                match *seg {
                    Segment::Line(p) => put(&mut out, 'L', &[p]),
                    Segment::Quad(c, p) => put(&mut out, 'Q', &[c, p]),
                    Segment::Cubic(c1, c2, p) => put(&mut out, 'C', &[c1, c2, p]),
                }
            }
            if s.closed {
                put(&mut out, 'Z', &[]);
            }
        }
        out
    }

    /// Reads SVG path data: every command of the SVG path grammar, with
    /// arcs turned into cubic curves.
    pub fn from_svg(d: &str) -> Result<Path, PathError> {
        svg_data::parse(d)
    }
}

impl Serialize for Path {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        // Hundredths of a micron: nothing is lost that a needle could find.
        s.serialize_str(&self.to_svg(5))
    }
}

impl<'de> Deserialize<'de> for Path {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Path, D::Error> {
        let text = String::deserialize(d)?;
        Path::from_svg(&text).map_err(serde::de::Error::custom)
    }
}

/// Path data that couldn't be read.
#[derive(Clone, Debug, PartialEq)]
pub struct PathError {
    /// Where in the text it went wrong (a byte offset).
    pub at: usize,
    pub message: &'static str,
}

impl std::fmt::Display for PathError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "path data, at {}: {}", self.at, self.message)
    }
}

impl std::error::Error for PathError {}

// --- flattening -----------------------------------------------------------

/// The most pieces one curve is cut into.
const MAX_PIECES: f64 = 2000.0;

pub fn flatten_quad(p0: Point, c: Point, p1: Point, tol: f64, out: &mut Vec<Point>) {
    // The curve strays from its chord by at most a quarter of its second
    // difference; `n` pieces bring that down by n².
    let dd = (p0 - c * 2.0 + p1).length();
    let n = ((dd / (4.0 * tol.max(1e-6))).sqrt().ceil()).clamp(1.0, MAX_PIECES) as usize;
    for i in 1..=n {
        let t = i as f64 / n as f64;
        let u = 1.0 - t;
        out.push(p0 * (u * u) + c * (2.0 * u * t) + p1 * (t * t));
    }
}

pub fn flatten_cubic(p0: Point, c1: Point, c2: Point, p1: Point, tol: f64, out: &mut Vec<Point>) {
    // As for the quadratic, with the larger of the cubic's two second
    // differences (Wang's bound).
    let dd = (p0 - c1 * 2.0 + c2).length().max((c1 - c2 * 2.0 + p1).length());
    let n = ((3.0 * dd / (4.0 * tol.max(1e-6))).sqrt().ceil()).clamp(1.0, MAX_PIECES) as usize;
    for i in 1..=n {
        let t = i as f64 / n as f64;
        let u = 1.0 - t;
        out.push(p0 * (u * u * u) + c1 * (3.0 * u * u * t) + c2 * (3.0 * u * t * t) + p1 * (t * t * t));
    }
}

// --- SVG path data --------------------------------------------------------

mod svg_data {
    use super::{Path, PathError, Point, Segment, pt};

    struct Reader<'a> {
        bytes: &'a [u8],
        at: usize,
    }

    impl Reader<'_> {
        fn err(&self, message: &'static str) -> PathError {
            PathError { at: self.at, message }
        }

        fn skip_space(&mut self) {
            while self.at < self.bytes.len()
                && matches!(self.bytes[self.at], b' ' | b'\t' | b'\n' | b'\r' | 0x0c | b',')
            {
                self.at += 1;
            }
        }

        fn peek(&mut self) -> Option<u8> {
            self.skip_space();
            self.bytes.get(self.at).copied()
        }

        fn number_ahead(&mut self) -> bool {
            matches!(self.peek(), Some(b'0'..=b'9' | b'.' | b'-' | b'+'))
        }

        fn number(&mut self) -> Result<f64, PathError> {
            self.skip_space();
            let start = self.at;
            let b = self.bytes;
            let mut i = start;
            if i < b.len() && matches!(b[i], b'-' | b'+') {
                i += 1;
            }
            let digits_from = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if i < b.len() && b[i] == b'.' {
                i += 1;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if i == digits_from || (i == digits_from + 1 && b[digits_from] == b'.') {
                return Err(self.err("a number was expected"));
            }
            // An exponent, when digits follow the `e` (else it's not ours).
            if i < b.len() && matches!(b[i], b'e' | b'E') {
                let mut j = i + 1;
                if j < b.len() && matches!(b[j], b'-' | b'+') {
                    j += 1;
                }
                if j < b.len() && b[j].is_ascii_digit() {
                    while j < b.len() && b[j].is_ascii_digit() {
                        j += 1;
                    }
                    i = j;
                }
            }
            let text = std::str::from_utf8(&b[start..i]).map_err(|_| self.err("not text"))?;
            let v: f64 = text.parse().map_err(|_| self.err("not a number"))?;
            if !v.is_finite() {
                return Err(self.err("a number out of range"));
            }
            self.at = i;
            Ok(v)
        }

        /// An arc's flag: a single 0 or 1, which may run into what follows.
        fn flag(&mut self) -> Result<bool, PathError> {
            match self.peek() {
                Some(b'0') => {
                    self.at += 1;
                    Ok(false)
                }
                Some(b'1') => {
                    self.at += 1;
                    Ok(true)
                }
                _ => Err(self.err("an arc flag (0 or 1) was expected")),
            }
        }

        fn point(&mut self, relative: bool, from: Point) -> Result<Point, PathError> {
            let p = pt(self.number()?, self.number()?);
            Ok(if relative { from + p } else { p })
        }
    }

    pub fn parse(d: &str) -> Result<Path, PathError> {
        let mut r = Reader {
            bytes: d.as_bytes(),
            at: 0,
        };
        let mut path = Path::new();
        let mut at = Point::ZERO;
        let mut start = Point::ZERO;
        // The last control point, for the smooth commands to mirror.
        let mut last_cubic: Option<Point> = None;
        let mut last_quad: Option<Point> = None;
        let mut cmd = 0u8;
        while let Some(next) = r.peek() {
            if next.is_ascii_alphabetic() {
                cmd = next;
                r.at += 1;
            } else if cmd == 0 {
                return Err(r.err("path data must start with a move"));
            } else if matches!(cmd, b'Z' | b'z') {
                return Err(r.err("a command was expected after closing"));
            } else if cmd == b'M' {
                // Pairs after a move are lines.
                cmd = b'L';
            } else if cmd == b'm' {
                cmd = b'l';
            }
            if path.subpaths.is_empty() && !matches!(cmd, b'M' | b'm') {
                return Err(r.err("path data must start with a move"));
            }
            let rel = cmd.is_ascii_lowercase();
            let (mut cubic, mut quad) = (None, None);
            match cmd.to_ascii_uppercase() {
                b'M' => {
                    at = r.point(rel, at)?;
                    start = at;
                    path.move_to(at);
                }
                b'L' => {
                    at = r.point(rel, at)?;
                    path.line_to(at);
                }
                b'H' => {
                    let x = r.number()?;
                    at = pt(if rel { at.x + x } else { x }, at.y);
                    path.line_to(at);
                }
                b'V' => {
                    let y = r.number()?;
                    at = pt(at.x, if rel { at.y + y } else { y });
                    path.line_to(at);
                }
                b'C' => {
                    let c1 = r.point(rel, at)?;
                    let c2 = r.point(rel, at)?;
                    let p = r.point(rel, at)?;
                    path.cubic_to(c1, c2, p);
                    cubic = Some(c2);
                    at = p;
                }
                b'S' => {
                    let c1 = last_cubic.map_or(at, |c| at * 2.0 - c);
                    let c2 = r.point(rel, at)?;
                    let p = r.point(rel, at)?;
                    path.cubic_to(c1, c2, p);
                    cubic = Some(c2);
                    at = p;
                }
                b'Q' => {
                    let c = r.point(rel, at)?;
                    let p = r.point(rel, at)?;
                    path.quad_to(c, p);
                    quad = Some(c);
                    at = p;
                }
                b'T' => {
                    let c = last_quad.map_or(at, |c| at * 2.0 - c);
                    let p = r.point(rel, at)?;
                    path.quad_to(c, p);
                    quad = Some(c);
                    at = p;
                }
                b'A' => {
                    let (rx, ry) = (r.number()?, r.number()?);
                    let turn = r.number()?.to_radians();
                    let (large, sweep) = (r.flag()?, r.flag()?);
                    let p = r.point(rel, at)?;
                    arc(&mut path, at, rx, ry, turn, large, sweep, p);
                    at = p;
                }
                b'Z' => {
                    path.close();
                    at = start;
                }
                _ => return Err(r.err("not a path command")),
            }
            last_cubic = cubic;
            last_quad = quad;
            // A command letter may be followed by more of its numbers
            // (handled at the top of the loop), or by another letter.
            if !matches!(cmd, b'Z' | b'z')
                && !r.number_ahead()
                && let Some(c) = r.peek()
                && !c.is_ascii_alphabetic()
            {
                return Err(r.err("a number or a command was expected"));
            }
        }
        // A lone move draws nothing.
        path.subpaths.retain(|s| !s.segments.is_empty());
        Ok(path)
    }

    /// An SVG elliptical arc from `from` to `to`, as cubic curves (the
    /// conversion in the SVG specification's implementation notes).
    #[allow(clippy::too_many_arguments)]
    fn arc(path: &mut Path, from: Point, rx: f64, ry: f64, turn: f64, large: bool, sweep: bool, to: Point) {
        let (mut rx, mut ry) = (rx.abs(), ry.abs());
        if from.distance(to) < 1e-12 {
            return;
        }
        if rx < 1e-12 || ry < 1e-12 {
            path.line_to(to);
            return;
        }
        // Into the ellipse's own axes, with the chord's midpoint at 0.
        let half = (from - to) / 2.0;
        let p = half.rotated(-turn);
        // Radii too small to span the chord are scaled up until they do.
        let lambda = (p.x / rx).powi(2) + (p.y / ry).powi(2);
        if lambda > 1.0 {
            rx *= lambda.sqrt();
            ry *= lambda.sqrt();
        }
        let num = (rx * ry).powi(2) - (rx * p.y).powi(2) - (ry * p.x).powi(2);
        let den = (rx * p.y).powi(2) + (ry * p.x).powi(2);
        let mut k = (num.max(0.0) / den).sqrt();
        if large == sweep {
            k = -k;
        }
        let c = pt(k * rx * p.y / ry, -k * ry * p.x / rx);
        let center = c.rotated(turn) + from.midpoint(to);
        let a0 = pt((p.x - c.x) / rx, (p.y - c.y) / ry).angle();
        let a1 = pt((-p.x - c.x) / rx, (-p.y - c.y) / ry).angle();
        let mut sweep_angle = a1 - a0;
        if sweep && sweep_angle < 0.0 {
            sweep_angle += std::f64::consts::TAU;
        } else if !sweep && sweep_angle > 0.0 {
            sweep_angle -= std::f64::consts::TAU;
        }
        // No piece wider than a quarter turn.
        let pieces = (sweep_angle.abs() / std::f64::consts::FRAC_PI_2 - 1e-9).ceil().max(1.0) as usize;
        let step = sweep_angle / pieces as f64;
        let handle = 4.0 / 3.0 * (step / 4.0).tan();
        let on = |a: f64| pt(rx * a.cos(), ry * a.sin());
        let along = |a: f64| pt(-rx * a.sin(), ry * a.cos());
        let place = |q: Point| q.rotated(turn) + center;
        for i in 0..pieces {
            let (b0, b1) = (a0 + step * i as f64, a0 + step * (i + 1) as f64);
            let end = if i + 1 == pieces { to } else { place(on(b1)) };
            path.subpaths.last_mut().unwrap().segments.push(Segment::Cubic(
                place(on(b0) + along(b0) * handle),
                place(on(b1) - along(b1) * handle),
                end,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_circle_flattens_close_to_round() {
        let c = Path::circle(pt(0.0, 0.0), 10.0);
        let flat = c.flatten(0.01);
        assert_eq!(flat.len(), 1);
        assert!(flat[0].closed);
        for p in &flat[0].points {
            assert!((p.length() - 10.0).abs() < 0.02, "{p:?}");
        }
        // Not repeated at the end.
        assert!(flat[0].points[0].distance(*flat[0].points.last().unwrap()) > 0.1);
    }

    #[test]
    fn path_data_round_trips() {
        let mut p = Path::new();
        p.move_to(pt(0.0, 0.0))
            .line_to(pt(10.0, 0.5))
            .quad_to(pt(12.0, 3.0), pt(10.0, 6.0))
            .close();
        p.move_to(pt(1.0, 1.0))
            .cubic_to(pt(2.0, 2.0), pt(3.0, 2.0), pt(4.0, 1.0));
        let text = p.to_svg(3);
        assert_eq!(text, "M 0 0 L 10 0.5 Q 12 3 10 6 Z M 1 1 C 2 2 3 2 4 1");
        assert_eq!(Path::from_svg(&text).unwrap(), p);
    }

    #[test]
    fn reads_the_terse_forms() {
        // Relative commands, implied lines after a move, numbers run together.
        let p = Path::from_svg("m1,1 2,0 0,2h-2z M10-5.5.5.5 V3 H0").unwrap();
        assert_eq!(p.subpaths.len(), 2);
        assert_eq!(
            p.subpaths[0].flatten(0.1),
            vec![pt(1.0, 1.0), pt(3.0, 1.0), pt(3.0, 3.0), pt(1.0, 3.0)]
        );
        assert!(p.subpaths[0].closed);
        assert_eq!(
            p.subpaths[1].flatten(0.1),
            vec![pt(10.0, -5.5), pt(0.5, 0.5), pt(0.5, 3.0), pt(0.0, 3.0)]
        );
    }

    #[test]
    fn smooth_curves_mirror_the_last_handle() {
        let p = Path::from_svg("M0 0 C0 5 5 5 5 0 S10 -5 10 0").unwrap();
        assert_eq!(
            p.subpaths[0].segments[1],
            Segment::Cubic(pt(5.0, -5.0), pt(10.0, -5.0), pt(10.0, 0.0))
        );
    }

    #[test]
    fn an_arc_stays_on_its_circle() {
        // A half circle of radius 5 about (5, 0).
        let p = Path::from_svg("M0 0 A5 5 0 0 1 10 0").unwrap();
        let pts = p.subpaths[0].flatten(0.001);
        assert_eq!(*pts.last().unwrap(), pt(10.0, 0.0));
        for q in &pts {
            assert!((q.distance(pt(5.0, 0.0)) - 5.0).abs() < 0.01, "{q:?}");
        }
        // Sweep 1 goes clockwise on screen: over the top, where y is negative.
        assert!(pts[pts.len() / 2].y < -4.9);
        // Flags may run into the numbers after them.
        assert!(Path::from_svg("M0 0a5 5 0 0110 0").is_ok());
    }

    #[test]
    fn bad_data_is_refused() {
        assert!(Path::from_svg("L 1 1").is_err());
        assert!(Path::from_svg("M 1").is_err());
        assert!(Path::from_svg("M 0 0 X 1 1").is_err());
        assert!(Path::from_svg("").unwrap().is_empty());
    }

    #[test]
    fn reversing_keeps_the_shape() {
        let mut p = Path::new();
        p.move_to(pt(0.0, 0.0))
            .cubic_to(pt(1.0, 4.0), pt(5.0, 4.0), pt(6.0, 0.0))
            .line_to(pt(9.0, 0.0));
        let s = &p.subpaths[0];
        let mut back = s.reversed().flatten(0.001);
        back.reverse();
        let fwd = s.flatten(0.001);
        assert_eq!(fwd.len(), back.len());
        for (a, b) in fwd.iter().zip(&back) {
            assert!(a.distance(*b) < 1e-9);
        }
    }

    #[test]
    fn kept_as_path_data_in_a_file() {
        let p = Path::rect(Rect::new(pt(0.0, 0.0), pt(2.0, 1.0)));
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(json, "\"M 0 0 L 2 0 L 2 1 L 0 1 Z\"");
        assert_eq!(serde_json::from_str::<Path>(&json).unwrap(), p);
    }
}
