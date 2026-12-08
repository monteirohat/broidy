//! Flash: a photo as one thread in parallel rows, wide where it's dark.

use super::{Lines, MOST_STITCHES, PhotoError, Shading};
use crate::geom::Point;
use crate::model::FlashRows;
use crate::raster::{Picture, Tone};
use std::ops::RangeInclusive;

/// Rows closer than this can't be sewn as rows; further apart than this
/// they stop reading as a picture.
pub const SPACING: RangeInclusive<f64> = 0.8..=4.0;
/// How finely a row is walked, mm.
const FINE: f64 = 0.1;
/// With the background left bare: a row runs on over a gap in the subject
/// shorter than this, a bit of subject shorter than this isn't sewn, and
/// nor is a piece of it with less than this much row in all.
const GAP: f64 = 1.5;
const BIT: f64 = 1.5;
const PIECE: f64 = 8.0;
/// How much narrower than its needle's swing a satin lies once sewn: the
/// thread pulls it in. A full row is sewn that much wider, to still meet
/// the next.
const PULL: f64 = 0.15;

/// How a row is sewn where it should `cover` (see [`Shading`]): how far
/// the needle swings across the row, and how far along it each stitch
/// goes.
fn stitch(cover: f64, spacing: f64, o: &FlashRows) -> (f64, f64) {
    let thread = o.thread_width.clamp(0.1, spacing / 2.0);
    let close = o.density.clamp(0.25, 1.5) / 2.0;
    let run = o.run.clamp(1.0, 6.0);
    let least = o.min_width.clamp(0.2, spacing - thread);
    // A running stitch hides a thread's breadth of its row already: that
    // is the photo's white. Its black is rows that touch.
    let hidden = thread + (spacing - thread) * cover.clamp(0.0, 1.0);
    let satin = hidden - thread + PULL;
    if satin >= least {
        return (satin.min(spacing), close);
    }
    // Too narrow for a satin: a zigzag of the least width, its stitches
    // as far apart as lays that much thread (`per` mm of it a mm of row).
    let per = hidden / thread;
    let step = least / (per * per - 1.0).max(1e-9).sqrt();
    if step.hypot(least) >= run {
        (0.0, run)
    } else {
        (least, step.max(close))
    }
}

/// One row's line: how far across the rows it is, and from where to
/// where along it is inside the picture.
#[derive(Clone, Copy)]
struct Row {
    across: f64,
    from: f64,
    to: f64,
}

/// The rows a picture is sewn in: where they run, and how each is sewn.
struct Rows<'a> {
    tone: &'a Tone,
    shading: Shading,
    o: &'a FlashRows,
    spacing: f64,
    close: f64,
    run: f64,
    /// Along the rows, and across them.
    d: Point,
    n: Point,
}

impl<'a> Rows<'a> {
    fn new(tone: &'a Tone, shading: Shading, o: &'a FlashRows) -> Rows<'a> {
        let d = Point::from_angle(o.angle.to_radians());
        Rows {
            tone,
            shading,
            o,
            spacing: o.spacing.clamp(*SPACING.start(), *SPACING.end()),
            close: o.density.clamp(0.25, 1.5) / 2.0,
            run: o.run.clamp(1.0, 6.0),
            d,
            n: d.perp(),
        }
    }

    /// A point kept inside the picture to the last decimal.
    fn held(&self, p: Point) -> Point {
        Point::new(p.x.clamp(0.0, self.tone.width), p.y.clamp(0.0, self.tone.height))
    }

    /// The point `u` along the row that's `v` across.
    fn at(&self, v: f64, u: f64) -> Point {
        self.held(self.n * v + self.d * u)
    }

    /// Each row's line.
    fn lines(&self) -> Vec<Row> {
        let (w, h) = (self.tone.width, self.tone.height);
        let (d, n) = (self.d, self.n);
        // The rows, across the way they run: from the corner furthest back.
        let corners = [Point::ZERO, Point::new(w, 0.0), Point::new(0.0, h), Point::new(w, h)].map(|c| c.dot(n));
        let (v0, v1) = (
            corners.iter().copied().fold(f64::INFINITY, f64::min),
            corners.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        );
        let count = ((v1 - v0) / self.spacing).floor().max(1.0) as usize;
        // (Whole rows, the leftover shared between the two sides.)
        let first = v0 + ((v1 - v0) - count as f64 * self.spacing) / 2.0 + self.spacing / 2.0;
        let mut lines = Vec::with_capacity(count);
        for k in 0..count {
            let v = first + k as f64 * self.spacing;
            let (mut u0, mut u1) = (f64::NEG_INFINITY, f64::INFINITY);
            let mut inside = true;
            for (base, dir, most) in [(v * n.x, d.x, w), (v * n.y, d.y, h)] {
                if dir.abs() < 1e-9 {
                    inside &= (0.0..=most).contains(&base);
                } else {
                    let (a, b) = ((0.0 - base) / dir, (most - base) / dir);
                    u0 = u0.max(a.min(b));
                    u1 = u1.min(a.max(b));
                }
            }
            if inside && u1 - u0 >= 1.0 {
                lines.push(Row {
                    across: v,
                    from: u0,
                    to: u1,
                });
            }
        }
        lines
    }

    /// The row `v` across, sewn from `u0` to `u1` along it.
    fn sew(&self, v: f64, u0: f64, u1: f64) -> Vec<Point> {
        let mut row: Vec<Point> = vec![self.at(v, u0)];
        let sewn = |u: f64| {
            let c = self.at(v, u);
            (
                c,
                stitch(self.shading.cover(self.tone.at(c), self.o.gamma), self.spacing, self.o),
            )
        };
        // Along the row a little at a time, a stitch wherever a stitch's
        // worth of it has gone by: each as long as the photo there asks.
        let mut side = 1.0;
        let mut due = 0.0;
        let mut u = u0;
        while u + FINE < u1 {
            let (_, (_, step)) = sewn(u + FINE / 2.0);
            let gone = FINE / step;
            if due + gone >= 1.0 {
                let here = u + FINE * (1.0 - due) / gone;
                // (Not a sliver of a stitch before the row's end.)
                if u1 - here < self.close {
                    break;
                }
                let (c, (swing, _)) = sewn(here);
                row.push(self.held(c + self.n * (side * swing / 2.0)));
                if swing > 0.0 {
                    side = -side;
                }
                due += gone - 1.0;
            } else {
                due += gone;
            }
            u += FINE;
        }
        row.push(self.at(v, u1));
        row
    }

    /// Running stitches from `from` to `to`, added to `out` (`from`
    /// itself isn't).
    fn link(&self, from: Point, to: Point, out: &mut Vec<Point>) {
        let far = from.distance(to);
        if far < 1e-6 {
            return;
        }
        let parts = (far / self.run).ceil().max(1.0) as usize;
        for i in 1..=parts {
            out.push(from.lerp(to, i as f64 / parts as f64));
        }
    }
}

/// The picture's needle points in sewing order (mm from its top left),
/// and how many rows they make: one line of sewing, each row joined to
/// the next along the picture's edge. Refused past `most` stitches.
pub fn rows(tone: &Tone, shading: Shading, o: &FlashRows, most: usize) -> Result<(Vec<Point>, usize), PhotoError> {
    let r = Rows::new(tone, shading, o);
    let mut out: Vec<Point> = Vec::new();
    let mut rows = 0;
    for line in r.lines() {
        let mut row = r.sew(line.across, line.from, line.to);
        if rows % 2 == 1 {
            row.reverse();
        }
        // Along the picture's edge from the row before to this one.
        if let (Some(&from), Some(&to)) = (out.last(), row.first()) {
            let mut last = from;
            for p in edge_path(from, to, tone.width, tone.height).into_iter().chain([to]) {
                r.link(last, p, &mut out);
                last = p;
            }
            out.extend(row.into_iter().skip(1));
        } else {
            out.extend(row);
        }
        if out.len() > most {
            return Err(PhotoError::TooManyStitches(most));
        }
        rows += 1;
    }
    Ok((out, rows))
}

/// [`rows`] of the picture's subject alone (wherever `keep` says, of a
/// point of the sewn picture), its background left bare: a line of sewing
/// for each piece of it rows can sew without crossing the background, the
/// thread cut between them, and how many rows they make.
///
/// A row goes only as far as the subject does. From one to the next the
/// thread runs along a row's own line (under the stitches about to be
/// sewn, or over those just sewn), never over bare cloth.
pub fn rows_where(
    tone: &Tone,
    keep: &dyn Fn(Point) -> bool,
    shading: Shading,
    o: &FlashRows,
    most: usize,
) -> Result<(Lines, usize), PhotoError> {
    let r = Rows::new(tone, shading, o);
    let lines = r.lines();
    // Each piece: the stretches of rows that follow one another, one a row.
    let mut pieces: Vec<Vec<(usize, f64, f64)>> = Vec::new();
    let mut before: Vec<(usize, f64, f64)> = Vec::new();
    let mut rows = 0;
    let over = |a: (f64, f64), b: (f64, f64)| a.0.max(b.0) + 0.5 < a.1.min(b.1);
    for (k, line) in lines.iter().enumerate() {
        let (v, u0, u1) = (line.across, line.from, line.to);
        // Where the row is on the subject.
        let mut on: Vec<(f64, f64)> = Vec::new();
        let mut u = u0;
        while u < u1 {
            if keep(r.at(v, (u + FINE / 2.0).min(u1))) {
                match on.last_mut() {
                    Some(last) if u - last.1 < GAP => last.1 = (u + FINE).min(u1),
                    _ => on.push((u, (u + FINE).min(u1))),
                }
            }
            u += FINE;
        }
        on.retain(|s| s.1 - s.0 >= BIT);
        rows += usize::from(!on.is_empty());
        // A stretch goes on with the piece above it. Where two are under
        // one, or one under two, the pair that share the most row go on
        // together and the other starts, or ends, a piece.
        let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
        for (i, &s) in on.iter().enumerate() {
            for (j, b) in before.iter().enumerate() {
                if over(s, (b.1, b.2)) {
                    pairs.push((s.1.min(b.2) - s.0.max(b.1), i, j));
                }
            }
        }
        pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut goes: Vec<Option<usize>> = vec![None; on.len()];
        let mut taken = vec![false; before.len()];
        for (_, i, j) in pairs {
            if goes[i].is_none() && !taken[j] {
                goes[i] = Some(before[j].0);
                taken[j] = true;
            }
        }
        let mut now = Vec::with_capacity(on.len());
        for (&s, piece) in on.iter().zip(goes) {
            let piece = piece.unwrap_or_else(|| {
                pieces.push(Vec::new());
                pieces.len() - 1
            });
            pieces[piece].push((k, s.0, s.1));
            now.push((piece, s.0, s.1));
        }
        before = now;
    }
    let mut out = Vec::new();
    let mut total = 0usize;
    for piece in pieces {
        if piece.iter().map(|s| s.2 - s.1).sum::<f64>() < PIECE {
            continue;
        }
        let mut pts: Vec<Point> = Vec::new();
        for (j, &(k, a, b)) in piece.iter().enumerate() {
            let v = lines[k].across;
            let forward = j % 2 == 0;
            let mut row = r.sew(v, a, b);
            if !forward {
                row.reverse();
            }
            if let Some(&last) = pts.last() {
                // From the end of the row before (`e` along) to the start
                // of this one (`s` along): across to this row where it
                // reaches further than that one did and then out along
                // it, else back along that one and then across.
                let (kb, ab, bb) = piece[j - 1];
                let (e, s) = if forward { (ab, a) } else { (bb, b) };
                let further = if forward { s < e } else { s > e };
                let corner = if further { r.at(v, e) } else { r.at(lines[kb].across, s) };
                r.link(last, corner, &mut pts);
                r.link(corner, row[0], &mut pts);
                pts.extend(row.into_iter().skip(1));
            } else {
                pts.extend(row);
            }
            if total + pts.len() > most {
                return Err(PhotoError::TooManyStitches(most));
            }
        }
        total += pts.len();
        out.push(pts);
    }
    Ok((out, rows))
}

/// The corners passed going round the edge of a `w` by `h` picture from
/// `a` to `b` (both on its edge), the shorter way.
fn edge_path(a: Point, b: Point, w: f64, h: f64) -> Vec<Point> {
    let around = 2.0 * (w + h);
    // How far round from the top left corner, clockwise.
    let along = |p: Point| {
        let e = 1e-6;
        if p.y <= e {
            p.x
        } else if p.x >= w - e {
            w + p.y
        } else if p.y >= h - e {
            w + h + (w - p.x)
        } else {
            2.0 * w + h + (h - p.y)
        }
    };
    let corner = [
        (0.0, Point::ZERO),
        (w, Point::new(w, 0.0)),
        (w + h, Point::new(w, h)),
        (2.0 * w + h, Point::new(0.0, h)),
    ];
    let (ta, tb) = (along(a), along(b));
    let forward = (tb - ta).rem_euclid(around);
    let clockwise = forward <= around - forward;
    let far = if clockwise { forward } else { around - forward };
    let mut on: Vec<(f64, Point)> = corner
        .iter()
        .filter_map(|&(t, p)| {
            let gone = if clockwise {
                (t - ta).rem_euclid(around)
            } else {
                (ta - t).rem_euclid(around)
            };
            (gone > 1e-6 && gone < far - 1e-6).then_some((gone, p))
        })
        .collect();
    on.sort_by(|x, y| x.0.total_cmp(&y.0));
    on.into_iter().map(|(_, p)| p).collect()
}

/// A picture sewn `size` mm (across, down) as Flash rows: each line of
/// sewing's needle points, mm from its top left. Only what's `inside` is
/// sewn, where that's said, and with a `background` tolerance only its
/// subject (see [`Picture::tones`]).
pub(super) fn over(
    picture: &Picture,
    size: (f64, f64),
    shading: Shading,
    background: Option<f64>,
    o: &FlashRows,
    inside: Option<&dyn Fn(Point) -> bool>,
) -> Result<Lines, PhotoError> {
    let spacing = o.spacing.clamp(*SPACING.start(), *SPACING.end());
    let toned = picture.tones(size, spacing / 2.0, background);
    match (&toned.mask, inside) {
        (None, None) => Ok(vec![rows(&toned.tone, shading, o, MOST_STITCHES)?.0]),
        (mask, inside) => {
            let keep = |p: Point| mask.as_ref().is_none_or(|m| m.at(p)) && inside.is_none_or(|f| f(p));
            let (lines, _) = rows_where(&toned.tone, &keep, shading, o, MOST_STITCHES)?;
            if lines.is_empty() {
                return Err(if mask.is_some() {
                    PhotoError::NothingLeft
                } else {
                    PhotoError::NothingInside
                });
            }
            Ok(lines)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::SOLID_FROM;
    use super::*;
    use crate::geom::pt;
    use crate::raster::Mask;

    const NO_LIMIT: usize = usize::MAX;

    fn sewn(tone: &Tone, shading: Shading, o: &FlashRows) -> (Vec<Point>, usize) {
        rows(tone, shading, o, NO_LIMIT).unwrap()
    }

    /// Dark on the left, light on the right, 40 by 20 mm.
    fn ramp() -> Tone {
        let (w, h) = (40, 20);
        let v = (0..w * h).map(|i| 1.0 - (i % w) as f32 / (w - 1) as f32).collect();
        Tone::from_values(w, h, v, 40.0)
    }

    /// One tone all over, 40 by 20 mm.
    fn flat(dark: f32) -> Tone {
        Tone::from_values(4, 2, vec![dark; 8], 40.0)
    }

    /// How far the needle swings across its row, and how far along it a
    /// stitch goes, on average over the stitches wholly between `from`
    /// and `to` mm across the picture.
    fn sewing(pts: &[Point], from: f64, to: f64) -> (f64, f64) {
        let inside: Vec<_> = pts
            .windows(2)
            .filter(|s| s.iter().all(|p| p.x > from && p.x < to))
            .collect();
        let mean = |f: fn(&[Point]) -> f64| inside.iter().map(|s| f(s)).sum::<f64>() / inside.len() as f64;
        (mean(|s| (s[1].y - s[0].y).abs()), mean(|s| (s[1].x - s[0].x).abs()))
    }

    /// How much of the cloth a thread `thread` mm wide hides in each of
    /// `bands` equal bands across the middle of a 40 by 20 mm picture
    /// (2 mm in from its sides, where the rows turn).
    fn hidden(pts: &[Point], thread: f64, bands: usize) -> Vec<f64> {
        const PX: f64 = 0.05;
        let (cols, rows) = ((40.0 / PX) as usize, (20.0 / PX) as usize);
        let mut ink = vec![false; cols * rows];
        let r = thread / 2.0;
        for s in pts.windows(2) {
            let n = (s[0].distance(s[1]) / (PX / 2.0)).ceil().max(1.0) as usize;
            for i in 0..=n {
                let p = s[0].lerp(s[1], i as f64 / n as f64);
                let (x0, x1) = (
                    ((p.x - r) / PX).floor().max(0.0) as usize,
                    (((p.x + r) / PX).ceil() as usize).min(cols),
                );
                let (y0, y1) = (
                    ((p.y - r) / PX).floor().max(0.0) as usize,
                    (((p.y + r) / PX).ceil() as usize).min(rows),
                );
                for py in y0..y1 {
                    for px in x0..x1 {
                        let (dx, dy) = ((px as f64 + 0.5) * PX - p.x, (py as f64 + 0.5) * PX - p.y);
                        if dx * dx + dy * dy <= r * r {
                            ink[py * cols + px] = true;
                        }
                    }
                }
            }
        }
        // (Whole rows only: 12 of them, 1.6 mm apart, in the 20 mm.)
        let (top, bottom) = ((0.4 / PX) as usize, (19.6 / PX) as usize);
        (0..bands)
            .map(|b| {
                let x0 = ((2.0 + 36.0 * b as f64 / bands as f64) / PX) as usize;
                let x1 = ((2.0 + 36.0 * (b + 1) as f64 / bands as f64) / PX) as usize;
                let on = (top..bottom)
                    .map(|y| ink[y * cols + x0..y * cols + x1].iter().filter(|&&i| i).count())
                    .sum::<usize>();
                on as f64 / ((bottom - top) * (x1 - x0)) as f64
            })
            .collect()
    }

    #[test]
    fn a_row_is_a_satin_where_the_photo_is_dark_and_a_running_stitch_where_its_white() {
        let o = FlashRows::default();
        let (pts, rows) = sewn(&flat(1.0), Shading::default(), &o);
        assert_eq!(rows, 12, "20 mm of rows 1.6 mm apart");
        let (swing, along) = sewing(&pts, 2.0, 38.0);
        assert!(
            (1.35..=1.45).contains(&swing),
            "nearly the rows' distance apart: {swing}"
        );
        assert!((0.2..=0.25).contains(&along), "a satin's stitches: {along}");

        let (pts, _) = sewn(&flat(0.0), Shading::default(), &o);
        let (swing, along) = sewing(&pts, 2.0, 38.0);
        assert!(swing < 0.01, "straight along the row: {swing}");
        assert!((2.3..=2.51).contains(&along), "a running stitch's length: {along}");
    }

    #[test]
    fn between_a_satin_and_a_running_stitch_the_zigzag_opens_up() {
        // (A satin is never narrower than half a millimetre: a lighter
        // tone is the same zigzag with its stitches further apart.)
        let o = FlashRows::default();
        let mut before = 0.0;
        for dark in [0.25, 0.15, 0.08, 0.03] {
            let (pts, _) = sewn(&flat(dark), Shading::default(), &o);
            let (swing, along) = sewing(&pts, 2.0, 38.0);
            assert!((0.45..=0.55).contains(&swing), "{dark}: {swing}");
            assert!(along > before + 0.05, "{dark}: {along} after {before}");
            before = along;
        }
        assert!(before < 2.5);
    }

    #[test]
    fn thread_hides_the_cloth_as_the_photo_is_dark() {
        // Sewn, then drawn as thread and measured: from a running
        // stitch's worth of the row at white (a thread's width in the
        // rows' distance) to all of it at black, evenly in between.
        let o = FlashRows::default();
        let (pts, _) = sewn(&ramp(), Shading::default(), &o);
        let got = hidden(&pts, o.thread_width, 12);
        let least = o.thread_width / o.spacing;
        for (b, &g) in got.iter().enumerate() {
            // (The band's middle; the ramp is dark on the left.)
            let dark = 1.0 - (2.0 + 36.0 * (b as f64 + 0.5) / 12.0) / 40.0;
            let want = least + (1.0 - least) * (dark / SOLID_FROM).min(1.0);
            assert!(
                (g - want).abs() < 0.08,
                "band {b}: hides {g:.2} of the cloth, for {want:.2} ({got:.2?})"
            );
        }
        assert!(
            got.windows(2).all(|w| w[1] < w[0] + 0.01),
            "lighter all the way: {got:.2?}"
        );
    }

    #[test]
    fn the_rows_are_one_line_joined_along_the_edge() {
        for angle in [0.0, 30.0, 45.0, 90.0, -60.0] {
            let o = FlashRows {
                angle,
                ..FlashRows::default()
            };
            let (pts, rows) = sewn(&ramp(), Shading::default(), &o);
            assert!(rows > 5, "{angle}: {rows}");
            for s in pts.windows(2) {
                let far = s[0].distance(s[1]);
                assert!(far <= 2.56, "{angle}: a stitch of {far} mm from {:?}", s[0]);
            }
            for p in &pts {
                assert!(
                    (0.0..=40.0).contains(&p.x) && (0.0..=20.0).contains(&p.y),
                    "{angle}: {p:?}"
                );
            }
        }
    }

    #[test]
    fn on_dark_cloth_the_thread_is_the_photos_light() {
        let (o, dark) = (
            FlashRows::default(),
            Shading {
                dark_cloth: true,
                ..Shading::default()
            },
        );
        let (white, _) = sewn(&flat(0.0), dark, &o);
        let (black, _) = sewn(&flat(1.0), dark, &o);
        assert!(sewing(&white, 2.0, 38.0).0 > 1.35 && sewing(&black, 2.0, 38.0).0 < 0.01);
        // A background that's nearly black is bare too: straight rows,
        // not rippled by what little light it has.
        let (nearly, _) = sewn(&flat(0.93), dark, &o);
        let (swing, along) = sewing(&nearly, 2.0, 38.0);
        assert!(swing < 0.01 && along > 2.3, "{swing} {along}");
    }

    /// A 40 by 20 mm picture's subject: what's within `r` mm of any of
    /// `middles`.
    fn discs(middles: &[Point], r: f64) -> Mask {
        let (w, h) = (80, 40);
        let keep = (0..w * h)
            .map(|i| {
                let p = pt(((i % w) as f64 + 0.5) / 2.0, ((i / w) as f64 + 0.5) / 2.0);
                middles.iter().any(|m| m.distance(p) <= r)
            })
            .collect();
        Mask::from_values(w, h, keep, 40.0)
    }

    fn subject(tone: &Tone, mask: &Mask, o: &FlashRows) -> (Lines, usize) {
        rows_where(tone, &|p| mask.at(p), Shading::default(), o, NO_LIMIT).unwrap()
    }

    #[test]
    fn with_the_background_gone_the_rows_sew_the_subject_alone() {
        for angle in [0.0, 30.0, 90.0] {
            let o = FlashRows {
                angle,
                ..FlashRows::default()
            };
            let (lines, rows) = subject(&flat(0.6), &discs(&[pt(20.0, 10.0)], 8.0), &o);
            assert_eq!(lines.len(), 1, "{angle}: one piece, one line of sewing");
            assert!((8..=11).contains(&rows), "{angle}: 16 mm of rows 1.6 mm apart: {rows}");
            let pts = &lines[0];
            // On the disc (to within a cell of its edge and half a row's
            // breadth), right across it, and no stitch over bare cloth.
            for p in pts {
                let from = p.distance(pt(20.0, 10.0));
                assert!(from < 8.0 + 0.5 + 0.8, "{angle}: {p:?} is {from} mm from the middle");
            }
            let wide = pts.iter().map(|p| p.x).fold(0.0, f64::max) - pts.iter().map(|p| p.x).fold(40.0, f64::min);
            assert!(wide > 14.0, "{angle}: {wide}");
            for s in pts.windows(2) {
                let far = s[0].distance(s[1]);
                assert!(far <= 2.56, "{angle}: a stitch of {far} mm from {:?}", s[0]);
            }
        }
    }

    #[test]
    fn each_piece_of_the_subject_is_a_line_of_its_own() {
        let o = FlashRows::default();
        let (lines, _) = subject(&flat(0.6), &discs(&[pt(9.0, 10.0), pt(31.0, 10.0)], 6.0), &o);
        assert_eq!(lines.len(), 2, "the thread is cut between them, not run across");
        assert!(lines[0].iter().all(|p| p.x < 17.0) && lines[1].iter().all(|p| p.x > 23.0));
        // Two that overlap, their rows apart above and below where they
        // meet: one line goes down through one and the join, and the rest
        // of the other, above and below, is a line each.
        let (lines, _) = subject(&flat(0.6), &discs(&[pt(13.0, 10.0), pt(27.0, 10.0)], 8.0), &o);
        assert_eq!(lines.len(), 3);
        // A speck isn't sewn.
        let (lines, _) = subject(&flat(0.6), &discs(&[pt(20.0, 10.0)], 1.0), &o);
        assert!(lines.is_empty());
    }

    #[test]
    fn going_round_the_edge_takes_the_shorter_way() {
        assert_eq!(edge_path(pt(40.0, 3.0), pt(40.0, 5.0), 40.0, 20.0), vec![]);
        assert_eq!(
            edge_path(pt(40.0, 18.0), pt(38.0, 20.0), 40.0, 20.0),
            vec![pt(40.0, 20.0)]
        );
        assert_eq!(edge_path(pt(40.0, 2.0), pt(38.0, 0.0), 40.0, 20.0), vec![pt(40.0, 0.0)]);
        assert_eq!(edge_path(pt(0.0, 1.0), pt(1.0, 0.0), 40.0, 20.0), vec![pt(0.0, 0.0)]);
    }

    #[test]
    fn a_photo_of_too_many_stitches_is_refused_before_theyre_all_made() {
        let o = FlashRows::default();
        assert_eq!(
            rows(&flat(1.0), Shading::default(), &o, 500),
            Err(PhotoError::TooManyStitches(500))
        );
        let mask = discs(&[pt(20.0, 10.0)], 8.0);
        let refused = rows_where(&flat(1.0), &|p| mask.at(p), Shading::default(), &o, 500);
        assert_eq!(refused, Err(PhotoError::TooManyStitches(500)));
    }
}
