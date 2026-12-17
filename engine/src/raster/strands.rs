//! The lines in a picture's pixels: the middles of its dark strokes, or
//! the borders where its colors meet, read as chains of cells from one
//! place where lines end or meet to the next.
//!
//! The picture is looked at on a grid of cells ([`Cells`]), and what
//! makes a line there is marked: what's darker than so much
//! ([`Cells::darker`]), or a border sharper than so much
//! ([`Cells::borders`]). What's marked is thinned to lines a cell wide
//! down its middle ([`thinned`]), never broken and never closed up: a
//! cell is only taken away where those round it stay joined as they
//! were. The thinned cells are then read as chains ([`chains`]). How far
//! each marked cell is from what isn't ([`distances`]) says how wide the
//! stroke is there. Nothing here knows about thread: what's made of the
//! lines is the model's (`model::line_trace`).

use super::Raster;
use std::collections::HashSet;

/// A picture as a grid of cells: each cell's color over white (red,
/// green and blue from 0 to 1), and how solid it is.
pub(crate) struct Cells {
    pub w: usize,
    pub h: usize,
    rgb: Vec<[f32; 3]>,
    alpha: Vec<f32>,
}

/// The eight cells round one, as far across and down: east first, then
/// round against the clock, north being the row before.
const AROUND: [(isize, isize); 8] = [(1, 0), (1, -1), (0, -1), (-1, -1), (-1, 0), (-1, 1), (0, 1), (1, 1)];

/// How unlike the ground a cell can be and be the ground (each part of
/// its color, from 0 to 1).
const GROUND_FAR: f32 = 0.12;

/// How light a color looks, from 0 (black) to 1 (white).
fn light(rgb: [f32; 3]) -> f32 {
    0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]
}

/// A color as the eye tells colors apart (CIE L*a*b*, white 100 from
/// black), from its red, green and blue (0 to 1).
fn lab(rgb: [f32; 3]) -> [f32; 3] {
    let linear = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let [r, g, b] = rgb.map(linear);
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
    let f = |t: f32| {
        if t > 0.008856 {
            t.cbrt()
        } else {
            7.787 * t + 16.0 / 116.0
        }
    };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

impl Cells {
    /// The picture looked at as `w` × `h` cells: each the mean of the
    /// picture's pixels in it, where it has a pixel or more each way;
    /// else the picture read between its pixels' middles.
    pub(crate) fn of(picture: &Raster, w: usize, h: usize) -> Cells {
        let (pw, ph) = (picture.width() as usize, picture.height() as usize);
        let (w, h) = (w.max(1), h.max(1));
        let rgba = picture.rgba();
        let pixel = |x: usize, y: usize| -> [f32; 4] {
            let p = &rgba[(y * pw + x) * 4..][..4];
            let a = f32::from(p[3]) / 255.0;
            let over = |part: u8| f32::from(part) / 255.0 * a + (1.0 - a);
            [over(p[0]), over(p[1]), over(p[2]), a]
        };
        let (across, down) = (pw as f64 / w as f64, ph as f64 / h as f64);
        let mut all: Vec<[f32; 4]> = Vec::with_capacity(w * h);
        if across >= 1.0 && down >= 1.0 {
            // (The pixels whose middles are in the cell, one at least.)
            let span = |k: usize, by: f64, most: usize| {
                let from = ((k as f64 * by) as usize).min(most - 1);
                let to = (((k + 1) as f64 * by) as usize).clamp(from + 1, most);
                from..to
            };
            for y in 0..h {
                let rows = span(y, down, ph);
                for x in 0..w {
                    let (mut sum, mut many) = ([0f32; 4], 0.0f32);
                    for py in rows.clone() {
                        for px in span(x, across, pw) {
                            for (sum, part) in sum.iter_mut().zip(pixel(px, py)) {
                                *sum += part;
                            }
                            many += 1.0;
                        }
                    }
                    all.push(sum.map(|sum| sum / many));
                }
            }
        } else {
            let between = |k: usize, by: f64, most: usize| {
                let at = ((k as f64 + 0.5) * by - 0.5).clamp(0.0, (most - 1) as f64);
                let low = at.floor() as usize;
                (low, (low + 1).min(most - 1), (at - low as f64) as f32)
            };
            for y in 0..h {
                let (top, bottom, down) = between(y, down, ph);
                for x in 0..w {
                    let (left, right, across) = between(x, across, pw);
                    let (a, b) = (pixel(left, top), pixel(right, top));
                    let (c, d) = (pixel(left, bottom), pixel(right, bottom));
                    let mut p = [0f32; 4];
                    for (k, part) in p.iter_mut().enumerate() {
                        let upper = a[k] + (b[k] - a[k]) * across;
                        let lower = c[k] + (d[k] - c[k]) * across;
                        *part = upper + (lower - upper) * down;
                    }
                    all.push(p);
                }
            }
        }
        Cells {
            w,
            h,
            rgb: all.iter().map(|p| [p[0], p[1], p[2]]).collect(),
            alpha: all.iter().map(|p| p[3]).collect(),
        }
    }

    /// The ground taken away, as clear as what's see-through: every cell
    /// like the color most of the grid's edge is, wherever it is (the
    /// paper inside a ring drawn on it is paper as much as outside it),
    /// and `rim` cells more round it into what's lighter than the ground
    /// (where the ground's blended with something lighter on it, as dark
    /// as a stroke, maybe, and no stroke; what's darker than the ground
    /// beside it is a stroke's own edge, and kept). Nothing, where most of
    /// the edge is clear already.
    pub(crate) fn without_ground(&mut self, rim: usize) {
        let (w, h) = (self.w, self.h);
        let mut edge: Vec<usize> = (0..w).flat_map(|x| [x, (h - 1) * w + x]).collect();
        edge.extend((1..h.saturating_sub(1)).flat_map(|y| [y * w, y * w + w - 1]));
        let solid: Vec<usize> = edge.iter().copied().filter(|&i| self.alpha[i] >= 0.5).collect();
        if solid.is_empty() || solid.len() * 2 < edge.len() {
            return;
        }
        let mut like = [0f32; 3];
        for (part, like) in like.iter_mut().enumerate() {
            let mut each: Vec<f32> = solid.iter().map(|&i| self.rgb[i][part]).collect();
            each.sort_by(f32::total_cmp);
            *like = each[each.len() / 2];
        }
        let unlike = |a: [f32; 3], b: [f32; 3]| (0..3).map(|k| (a[k] - b[k]).abs()).fold(0.0, f32::max);
        let mut ground: Vec<bool> = (self.rgb.iter().zip(&self.alpha))
            .map(|(&rgb, &alpha)| alpha >= 0.5 && unlike(rgb, like) < GROUND_FAR)
            .collect();
        let lighter = light(like);
        let mut edge: Vec<usize> = (0..w * h).filter(|&i| ground[i]).collect();
        for _ in 0..rim {
            let mut next = Vec::new();
            for &i in &edge {
                for j in around(i, w, h) {
                    if !ground[j] && light(self.rgb[j]) > lighter {
                        ground[j] = true;
                        next.push(j);
                    }
                }
            }
            edge = next;
        }
        for (i, ground) in ground.into_iter().enumerate() {
            if ground {
                (self.rgb[i], self.alpha[i]) = ([1.0; 3], 0.0);
            }
        }
    }

    /// Which cells are darker than `lightness` (0 black, 1 white): what's
    /// clear never is.
    pub(crate) fn darker(&self, lightness: f64) -> Vec<bool> {
        let most = lightness as f32;
        (self.rgb.iter().zip(&self.alpha))
            .map(|(&rgb, &alpha)| alpha >= 0.5 && light(rgb) < most)
            .collect()
    }

    /// Which cells lie on a border: where the color, as the eye tells
    /// colors apart, or how solid it is, changes by `least` or more
    /// (black and white being 100 apart, as solid and clear are), once
    /// the picture's blurred `blur` cells each way. Of each border, the
    /// cells where it's sharpest, a cell wide; and where it fades, those
    /// of it down to half `least` that carry it on.
    pub(crate) fn borders(&self, blur: f64, least: f64) -> Vec<bool> {
        let (w, h) = (self.w, self.h);
        let n = w * h;
        let blur = blur.max(1.0);
        let mut planes: Vec<Vec<f32>> = (0..4).map(|_| Vec::with_capacity(n)).collect();
        for (&rgb, &alpha) in self.rgb.iter().zip(&self.alpha) {
            let [l, a, b] = lab(rgb);
            for (plane, value) in planes.iter_mut().zip([l, a, b, alpha * 100.0]) {
                plane.push(value);
            }
        }
        let kernel = gaussian(blur);
        for plane in &mut planes {
            *plane = blurred(plane, w, h, &kernel);
        }
        // Each cell: how much the color changes across it, as far as
        // between the two sides of a border (a step blurred so is that
        // much less steep), and which way it changes most: across, down
        // to the right, down, or down to the left.
        let steep = (blur * std::f64::consts::TAU.sqrt()) as f32;
        let mut strength = vec![0f32; n];
        let mut way = vec![0u8; n];
        for y in 0..h {
            let (up, down) = (y.saturating_sub(1), (y + 1).min(h - 1));
            for x in 0..w {
                let (left, right) = (x.saturating_sub(1), (x + 1).min(w - 1));
                let (mut xx, mut yy, mut xy) = (0f32, 0f32, 0f32);
                for plane in &planes {
                    let gx = (plane[y * w + right] - plane[y * w + left]) / (right - left).max(1) as f32;
                    let gy = (plane[down * w + x] - plane[up * w + x]) / (down - up).max(1) as f32;
                    (xx, yy, xy) = (xx + gx * gx, yy + gy * gy, xy + gx * gy);
                }
                let half = (xx - yy) / 2.0;
                let most = (xx + yy) / 2.0 + (half * half + xy * xy).sqrt();
                strength[y * w + x] = most.sqrt() * steep;
                let turn = (0.5 * (2.0 * xy).atan2(xx - yy)).to_degrees().rem_euclid(180.0);
                way[y * w + x] = ((turn + 22.5) / 45.0) as u8 % 4;
            }
        }
        const WAYS: [(isize, isize); 4] = [(1, 0), (1, 1), (0, 1), (-1, 1)];
        let at = |x: usize, y: usize, (dx, dy): (isize, isize)| {
            let (x, y) = (x as isize + dx, y as isize + dy);
            match x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                true => strength[y as usize * w + x as usize],
                false => 0.0,
            }
        };
        // The sharpest of it: no weaker than the cell ahead the way it
        // changes, and stronger than the one behind (of two as sharp,
        // the first).
        let faint = (least / 2.0) as f32;
        let mut ridge = vec![false; n];
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let (dx, dy) = WAYS[usize::from(way[i])];
                let here = strength[i];
                ridge[i] = here >= faint && here >= at(x, y, (dx, dy)) && here > at(x, y, (-dx, -dy));
            }
        }
        // Kept where it's sharp, and where it fades on from there.
        let mut kept = vec![false; n];
        let mut todo: Vec<usize> = (0..n).filter(|&i| ridge[i] && strength[i] >= least as f32).collect();
        for &i in &todo {
            kept[i] = true;
        }
        while let Some(i) = todo.pop() {
            for j in around(i, w, h) {
                if ridge[j] && !kept[j] {
                    kept[j] = true;
                    todo.push(j);
                }
            }
        }
        kept
    }
}

/// The cells round cell `i` of a grid `w` across and `h` down, those of
/// the eight that are in it.
fn around(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = ((i % w) as isize, (i / w) as isize);
    (AROUND.iter()).filter_map(move |&(dx, dy)| {
        let (x, y) = (x + dx, y + dy);
        (x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h).then(|| y as usize * w + x as usize)
    })
}

/// A bell's weights, `sigma` across, to blur by: to three sigmas each
/// way, adding up to one.
fn gaussian(sigma: f64) -> Vec<f32> {
    let reach = (3.0 * sigma).ceil() as usize;
    let mut weights: Vec<f32> = (0..=2 * reach)
        .map(|k| {
            let d = k as f64 - reach as f64;
            (-(d * d) / (2.0 * sigma * sigma)).exp() as f32
        })
        .collect();
    let sum: f32 = weights.iter().sum();
    for weight in &mut weights {
        *weight /= sum;
    }
    weights
}

/// A plane of values, `w` × `h`, blurred by `weights` across and down:
/// the edge standing for what's past it.
fn blurred(plane: &[f32], w: usize, h: usize, weights: &[f32]) -> Vec<f32> {
    let reach = weights.len() / 2;
    let mut across = vec![0f32; w * h];
    for y in 0..h {
        let row = &plane[y * w..(y + 1) * w];
        for x in 0..w {
            let mut sum = 0.0;
            for (k, &weight) in weights.iter().enumerate() {
                sum += row[(x + k).saturating_sub(reach).min(w - 1)] * weight;
            }
            across[y * w + x] = sum;
        }
    }
    let mut out = vec![0f32; w * h];
    for y in 0..h {
        for (k, &weight) in weights.iter().enumerate() {
            let from = (y + k).saturating_sub(reach).min(h - 1);
            let (row, to) = (&across[from * w..(from + 1) * w], &mut out[y * w..(y + 1) * w]);
            for (to, value) in to.iter_mut().zip(row) {
                *to += value * weight;
            }
        }
    }
    out
}

/// The pieces of a grid's cells that are `marked` (or that aren't),
/// joined through their sides alone or through their corners as well
/// (`corners`): each piece's cells, and whether it reaches the grid's
/// edge.
fn pieces(on: &[bool], w: usize, h: usize, marked: bool, corners: bool) -> Vec<(Vec<usize>, bool)> {
    let mut seen = vec![false; w * h];
    let mut found = Vec::new();
    for start in 0..w * h {
        if seen[start] || on[start] != marked {
            continue;
        }
        seen[start] = true;
        let (mut cells, mut edge) = (vec![start], false);
        let mut k = 0;
        while k < cells.len() {
            let i = cells[k];
            k += 1;
            let (x, y) = (i % w, i / w);
            edge |= x == 0 || y == 0 || x + 1 == w || y + 1 == h;
            for j in around(i, w, h) {
                let side = j % w == x || j / w == y;
                if (corners || side) && !seen[j] && on[j] == marked {
                    seen[j] = true;
                    cells.push(j);
                }
            }
        }
        found.push((cells, edge));
    }
    found
}

/// Marked cells cleaned: pieces of fewer than `speck` of them taken
/// away, and holes in them of fewer than `pinhole` cells, shut in,
/// filled.
pub(crate) fn cleaned(on: &mut [bool], w: usize, h: usize, speck: usize, pinhole: usize) {
    for (cells, _) in pieces(on, w, h, true, true) {
        if cells.len() < speck {
            for i in cells {
                on[i] = false;
            }
        }
    }
    for (cells, edge) in pieces(on, w, h, false, false) {
        if !edge && cells.len() < pinhole {
            for i in cells {
                on[i] = true;
            }
        }
    }
}

/// How far each marked cell's middle is from the middle of the nearest
/// cell that isn't marked, or of the nearest past the grid's edge: in
/// cells, as the crow flies. (Of a cell that isn't marked, none.)
pub(crate) fn distances(on: &[bool], w: usize, h: usize) -> Vec<f32> {
    // (On a grid with a rim of unmarked cells round it.)
    let (wide, tall) = (w + 2, h + 2);
    const FAR: f64 = 1e12;
    let mut grid = vec![0f64; wide * tall];
    for y in 0..h {
        for x in 0..w {
            if on[y * w + x] {
                grid[(y + 1) * wide + x + 1] = FAR;
            }
        }
    }
    let longest = wide.max(tall);
    let (mut line, mut out) = (vec![0f64; longest], vec![0f64; longest]);
    let (mut lows, mut bounds) = (vec![0usize; longest], vec![0f64; longest + 1]);
    for x in 0..wide {
        for y in 0..tall {
            line[y] = grid[y * wide + x];
        }
        squared(&line[..tall], &mut out[..tall], &mut lows, &mut bounds);
        for y in 0..tall {
            grid[y * wide + x] = out[y];
        }
    }
    for y in 0..tall {
        line[..wide].copy_from_slice(&grid[y * wide..(y + 1) * wide]);
        squared(&line[..wide], &mut out[..wide], &mut lows, &mut bounds);
        grid[y * wide..(y + 1) * wide].copy_from_slice(&out[..wide]);
    }
    let mut far = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            far.push(grid[(y + 1) * wide + x + 1].sqrt() as f32);
        }
    }
    far
}

/// Along one line of places, each place's least of every other's value
/// and the square of how far that one is from it: the lowest of the
/// parabolas the values stand on (Felzenszwalb and Huttenlocher).
/// `lows` and `bounds` are room to work in.
fn squared(values: &[f64], out: &mut [f64], lows: &mut [usize], bounds: &mut [f64]) {
    let n = values.len();
    if n == 0 {
        return;
    }
    let meets = |q: usize, p: usize| {
        let (q2, p2) = ((q * q) as f64, (p * p) as f64);
        ((values[q] + q2) - (values[p] + p2)) / (2.0 * q as f64 - 2.0 * p as f64)
    };
    let mut k = 0;
    lows[0] = 0;
    bounds[0] = f64::NEG_INFINITY;
    bounds[1] = f64::INFINITY;
    for q in 1..n {
        let mut s = meets(q, lows[k]);
        // (Never past the first: its bound is as low as there is.)
        while s <= bounds[k] {
            k -= 1;
            s = meets(q, lows[k]);
        }
        k += 1;
        lows[k] = q;
        bounds[k] = s;
        bounds[k + 1] = f64::INFINITY;
    }
    k = 0;
    for (q, out) in out.iter_mut().enumerate() {
        while bounds[k + 1] < q as f64 {
            k += 1;
        }
        let d = q as f64 - lows[k] as f64;
        *out = d * d + values[lows[k]];
    }
}

/// Whether a marked cell can be taken away and leave what's round it as
/// it was: its marked neighbours (`near`, as [`AROUND`] has them) one
/// piece, touching it, and nothing unmarked shut in (Yokoi's number of
/// joins, through corners, is one).
fn simple(near: &[bool; 8]) -> bool {
    let off = |k: usize| !near[k % 8];
    let joins: usize = ([0, 2, 4, 6].iter())
        .map(|&k| usize::from(off(k)) - usize::from(off(k) && off(k + 1) && off(k + 2)))
        .sum();
    joins == 1
}

/// The marked cells thinned to lines a cell wide down their middles: a
/// layer at a time from each side in turn (above, below, right, left),
/// each cell taken away one at a time, only where that leaves what's
/// round it as it was (see [`simple`]), and never the end of a line.
/// None's left that could be.
pub(crate) fn thinned(on: &[bool], w: usize, h: usize) -> Vec<bool> {
    let mut on = on.to_vec();
    let near = |on: &[bool], i: usize| -> [bool; 8] {
        let (x, y) = ((i % w) as isize, (i / w) as isize);
        AROUND.map(|(dx, dy)| {
            let (x, y) = (x + dx, y + dy);
            x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && on[y as usize * w + x as usize]
        })
    };
    // (What may go: cells with a side to what isn't marked.)
    let mut queued = vec![false; w * h];
    let mut edge: Vec<usize> = Vec::new();
    for i in 0..w * h {
        if on[i] {
            let n = near(&on, i);
            if !(n[0] && n[2] && n[4] && n[6]) {
                queued[i] = true;
                edge.push(i);
            }
        }
    }
    loop {
        let mut any = false;
        for side in [2, 6, 0, 4] {
            // (Those open on that side as the layer's begun: not those
            // opened by what's taken away of it, or a layer would go
            // down a whole column at once.)
            let open: Vec<usize> = (edge.iter().copied())
                .filter(|&i| on[i] && !near(&on, i)[side])
                .collect();
            let mut gone = Vec::new();
            for i in open {
                let n = near(&on, i);
                if n.iter().filter(|&&on| on).count() >= 2 && simple(&n) {
                    on[i] = false;
                    gone.push(i);
                }
            }
            any |= !gone.is_empty();
            for &i in &gone {
                queued[i] = false;
                for j in around(i, w, h) {
                    if on[j] && !queued[j] {
                        queued[j] = true;
                        edge.push(j);
                    }
                }
            }
            edge.retain(|&i| on[i]);
        }
        if !any {
            break;
        }
    }
    on
}

/// Where lines end or meet, among thinned cells: an end's cell, or the
/// cells of a meeting side by side; and where that is, its cells' middle
/// (the grid's cells a unit across, the first's middle at a half).
pub(crate) struct Knot {
    pub at: (f64, f64),
    pub cells: Vec<usize>,
}

/// A line of thinned cells from one knot to another (the same one, of a
/// loop off it), the cells between in order; or round a ring with no
/// knot on it, `ends` none.
pub(crate) struct Link {
    pub ends: Option<(usize, usize)>,
    pub cells: Vec<usize>,
}

/// Thinned cells read as lines: where they end or meet, and the lines
/// between.
pub(crate) struct Chains {
    pub knots: Vec<Knot>,
    pub links: Vec<Link>,
}

/// The thinned cells of a grid (see [`thinned`]) read as chains: a cell
/// with one marked cell round it is an end; one with three or more is
/// where lines meet, together with any such beside it; and from each of
/// those the line of cells with two round them is followed to the next.
/// Cells with two round them that come to none of those are a ring. A
/// cell alone is left out.
pub(crate) fn chains(thin: &[bool], w: usize, h: usize) -> Chains {
    const NONE: usize = usize::MAX;
    let n = w * h;
    let round = |i: usize| around(i, w, h).filter(move |&j| thin[j]);
    let degree: Vec<usize> = (0..n).map(|i| if thin[i] { round(i).count() } else { 0 }).collect();
    let mut knot_of = vec![NONE; n];
    let mut knots: Vec<Knot> = Vec::new();
    for i in 0..n {
        if !thin[i] || degree[i] == 0 || degree[i] == 2 || knot_of[i] != NONE {
            continue;
        }
        let id = knots.len();
        let mut cells = vec![i];
        knot_of[i] = id;
        if degree[i] >= 3 {
            let mut k = 0;
            while k < cells.len() {
                for j in round(cells[k]) {
                    if degree[j] >= 3 && knot_of[j] == NONE {
                        knot_of[j] = id;
                        cells.push(j);
                    }
                }
                k += 1;
            }
        }
        let many = cells.len() as f64;
        let (sx, sy) = (cells.iter()).fold((0.0, 0.0), |(sx, sy), &c| {
            (sx + (c % w) as f64 + 0.5, sy + (c / w) as f64 + 0.5)
        });
        knots.push(Knot {
            at: (sx / many, sy / many),
            cells,
        });
    }
    let mut seen = vec![false; n];
    let mut links: Vec<Link> = Vec::new();
    let mut touching: HashSet<(usize, usize)> = HashSet::new();
    for (k, knot) in knots.iter().enumerate() {
        for &from in &knot.cells {
            for first in round(from) {
                let other = knot_of[first];
                if other != NONE {
                    // (An end beside a meeting, or two ends side by side.)
                    if other != k && touching.insert((k.min(other), k.max(other))) {
                        links.push(Link {
                            ends: Some((k, other)),
                            cells: Vec::new(),
                        });
                    }
                    continue;
                }
                if seen[first] {
                    continue;
                }
                seen[first] = true;
                let (mut cells, mut before, mut here) = (vec![first], from, first);
                let end = loop {
                    let Some(next) = round(here).find(|&m| m != before) else {
                        break k;
                    };
                    if knot_of[next] != NONE {
                        break knot_of[next];
                    }
                    if seen[next] {
                        break k;
                    }
                    seen[next] = true;
                    cells.push(next);
                    (before, here) = (here, next);
                };
                links.push(Link {
                    ends: Some((k, end)),
                    cells,
                });
            }
        }
    }
    for start in 0..n {
        if !thin[start] || degree[start] != 2 || seen[start] || knot_of[start] != NONE {
            continue;
        }
        seen[start] = true;
        let (mut cells, mut before, mut here) = (vec![start], NONE, start);
        while let Some(next) = round(here).find(|&m| m != before && !seen[m]) {
            seen[next] = true;
            cells.push(next);
            (before, here) = (here, next);
        }
        if cells.len() >= 3 {
            links.push(Link { ends: None, cells });
        }
    }
    Chains { knots, links }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grid drawn from rows of characters: `#` marked.
    fn drawn(rows: &[&str]) -> (Vec<bool>, usize, usize) {
        let (w, h) = (rows[0].len(), rows.len());
        let on = rows.iter().flat_map(|row| row.bytes().map(|b| b == b'#')).collect();
        (on, w, h)
    }

    fn shown(on: &[bool], w: usize) -> Vec<String> {
        on.chunks(w)
            .map(|row| row.iter().map(|&on| if on { '#' } else { '.' }).collect())
            .collect()
    }

    #[test]
    fn a_bar_is_thinned_to_one_line_down_its_middle_and_a_ring_to_a_ring() {
        // A bar five cells thick: one line, a cell wide, in its middle row.
        let mut rows = vec!["..................".to_string()];
        for _ in 0..5 {
            rows.push(".################.".to_string());
        }
        rows.push("..................".to_string());
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        let (on, w, h) = drawn(&rows);
        let thin = thinned(&on, w, h);
        let middle: Vec<usize> = (0..w).filter(|&x| thin[3 * w + x]).collect();
        assert!(middle.len() >= 10, "{:#?}", shown(&thin, w));
        // Each cell a line's: no more than two round it, but at its ends
        // (where the bar's corners leave short spurs).
        let read = chains(&thin, w, h);
        assert!(!read.links.is_empty());
        // A ring stays a ring: one closed chain, no knot.
        let mut ring = vec![false; 40 * 40];
        for y in 0..40 {
            for x in 0..40 {
                let far = (x as f64 + 0.5 - 20.0).hypot(y as f64 + 0.5 - 20.0);
                ring[y * 40 + x] = (11.0..=15.0).contains(&far);
            }
        }
        let thin = thinned(&ring, 40, 40);
        let read = chains(&thin, 40, 40);
        assert_eq!(read.links.len(), 1, "{:#?}", shown(&thin, 40));
        assert!(read.links[0].ends.is_none() && read.knots.is_empty());
        for &cell in &read.links[0].cells {
            let far = ((cell % 40) as f64 + 0.5 - 20.0).hypot((cell / 40) as f64 + 0.5 - 20.0);
            assert!((far - 13.0).abs() <= 1.2, "{far}");
        }
    }

    #[test]
    fn a_cross_is_four_lines_from_where_they_meet() {
        let (on, w, h) = drawn(&[
            ".........",
            "....#....",
            "....#....",
            "....#....",
            ".#######.",
            "....#....",
            "....#....",
            "....#....",
            ".........",
        ]);
        let thin = thinned(&on, w, h);
        assert_eq!(thin, on, "{:#?}", shown(&thin, w));
        let read = chains(&thin, w, h);
        assert_eq!(read.knots.len(), 5);
        assert_eq!(read.links.len(), 4);
        let middle = (read.knots.iter())
            .position(|knot| knot.cells.contains(&(4 * w + 4)))
            .unwrap();
        // (The meeting is the middle and the four cells beside it, each
        // of those touching two of the others.)
        assert_eq!(read.knots[middle].cells.len(), 5);
        assert_eq!(read.knots[middle].at, (4.5, 4.5));
        assert!(read.links.iter().all(|link| {
            let (a, b) = link.ends.unwrap();
            (a == middle) != (b == middle) && link.cells.len() == 1
        }));
    }

    #[test]
    fn how_far_each_cell_is_from_the_unmarked_is_as_the_crow_flies() {
        let (on, w, h) = drawn(&["......", ".####.", ".####.", ".####.", "......"]);
        let far = distances(&on, w, h);
        assert_eq!(far[2 * w + 2], 2.0);
        assert_eq!(far[w + 1], 1.0);
        assert_eq!(far[0], 0.0);
        // Past the grid's edge counts as unmarked.
        let full = vec![true; 25];
        let far = distances(&full, 5, 5);
        assert_eq!((far[12], far[0]), (3.0, 1.0));
        let corner = vec![true, false, false, false];
        assert_eq!(distances(&corner, 2, 2)[0], 1.0);
        let diagonal = drawn(&["###", "###", "##."]);
        let far = distances(&diagonal.0, 3, 3);
        assert_eq!(far[4], 2f32.sqrt());
    }

    #[test]
    fn specks_are_taken_away_and_pinholes_filled() {
        let (mut on, w, h) = drawn(&["#.........", "..######..", "..#.####..", "..######..", ".........."]);
        cleaned(&mut on, w, h, 2, 2);
        assert_eq!(
            shown(&on, w),
            ["..........", "..######..", "..######..", "..######..", ".........."]
        );
    }
}
