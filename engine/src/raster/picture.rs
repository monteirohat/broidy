//! A picture as stitches read it: how dark it is at each point of the
//! size it's sewn, and which of it is its subject.

use super::{Raster, Recent};
use crate::geom::Point;
use std::sync::Arc;

/// The most cells a picture is kept as (see [`Picture`]): more than rows
/// 0.8 mm apart can show of it across a 400 mm hoop.
const PICTURE_CELLS: usize = 1 << 20;
/// How many sizes of a picture's tones stay made.
const TONES: usize = 4;

/// A picture as cells: each cell's color over white, and how solid it is.
struct Grid {
    w: usize,
    h: usize,
    rgb: Vec<[f32; 3]>,
    alpha: Vec<f32>,
}

impl Grid {
    /// The image, a cell to a pixel: or, of an image with more pixels
    /// than [`PICTURE_CELLS`], about that many cells.
    fn of(raster: &Raster) -> Grid {
        let (iw, ih) = (raster.width() as usize, raster.height() as usize);
        let fit = (PICTURE_CELLS as f64 / (iw * ih) as f64).sqrt().min(1.0);
        let (w, h) = (((iw as f64 * fit) as usize).max(1), ((ih as f64 * fit) as usize).max(1));
        let rgba = raster.rgba();
        Grid::averaged((iw, ih), (w, h), |i| {
            let p = &rgba[i * 4..][..4];
            let a = f64::from(p[3]) / 255.0;
            ([0, 1, 2].map(|c| f64::from(p[c]) / 255.0 * a + (1.0 - a)), a)
        })
    }

    /// Its cells averaged into `w` by `h` of them (no more than it has).
    fn reduced(&self, w: usize, h: usize) -> Grid {
        Grid::averaged((self.w, self.h), (w, h), |i| {
            (self.rgb[i].map(f64::from), f64::from(self.alpha[i]))
        })
    }

    /// `from` cells (each its color and how solid it is, as `at` gives
    /// them, row by row) averaged into `to` cells: never more of them
    /// than there are to average, so none is left with nothing in it.
    fn averaged(from: (usize, usize), to: (usize, usize), at: impl Fn(usize) -> ([f64; 3], f64)) -> Grid {
        let (iw, ih) = from;
        let (w, h) = (to.0.clamp(1, iw), to.1.clamp(1, ih));
        let mut sum = vec![[0f64; 4]; w * h];
        let mut n = vec![0u32; w * h];
        for y in 0..ih {
            let gy = (y * h / ih).min(h - 1);
            for x in 0..iw {
                let gx = (x * w / iw).min(w - 1);
                let (rgb, a) = at(y * iw + x);
                let cell = &mut sum[gy * w + gx];
                for c in 0..3 {
                    cell[c] += rgb[c];
                }
                cell[3] += a;
                n[gy * w + gx] += 1;
            }
        }
        let mean = |i: usize, c: usize| {
            if n[i] == 0 {
                1.0
            } else {
                (sum[i][c] / f64::from(n[i])) as f32
            }
        };
        Grid {
            w,
            h,
            rgb: (0..w * h).map(|i| [mean(i, 0), mean(i, 1), mean(i, 2)]).collect(),
            alpha: (0..w * h).map(|i| mean(i, 3)).collect(),
        }
    }

    /// How dark each cell is, stretched so the lightest of those `kept`
    /// is 0 and the darkest 1: the picture sewn `size` (across, down).
    fn tone(&self, kept: Option<&[bool]>, size: (f64, f64)) -> Tone {
        let mut v: Vec<f32> = self
            .rgb
            .iter()
            .map(|c| 1.0 - (0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]))
            .collect();
        // (A photo seldom has true black or white in it: its own range,
        // but for a hundredth at each end, is the whole of the thread's.)
        let mut sorted: Vec<f32> = match kept {
            Some(k) => v.iter().zip(k).filter(|p| *p.1).map(|p| *p.0).collect(),
            None => v.clone(),
        };
        if !sorted.is_empty() {
            sorted.sort_by(f32::total_cmp);
            let at = |q: f64| sorted[((sorted.len() - 1) as f64 * q).round() as usize];
            let (lo, hi) = (at(0.01), at(0.99));
            if hi - lo > 0.05 {
                for d in &mut v {
                    *d = ((*d - lo) / (hi - lo)).clamp(0.0, 1.0);
                }
            }
        }
        Tone {
            w: self.w,
            h: self.h,
            v,
            width: size.0,
            height: size.1,
        }
    }

    /// Which cells are the photo's subject. What's see-through isn't; in
    /// a photo with nothing see-through, nor is the plain surround: what's
    /// reached from the picture's edges through cells like its top edge
    /// and upper sides (a portrait's shoulders go off the bottom), each
    /// like the one before it, to within `tolerance` (0 to 1).
    fn subject(&self, tolerance: f64) -> Vec<bool> {
        let (w, h) = (self.w, self.h);
        let clear = self.alpha.iter().filter(|&&a| a < 0.5).count();
        let mut keep: Vec<bool> = if clear * 200 > w * h {
            self.alpha.iter().map(|&a| a >= 0.5).collect()
        } else {
            let t = tolerance.clamp(0.0, 1.0) as f32;
            // (Unlike the surround as a whole by up to `far`; unlike the
            // cell it's reached from by up to `near`, so shading across
            // the surround is followed and an edge isn't crossed.)
            let (far, near) = (0.05 + 0.35 * t, 0.015 + 0.065 * t);
            let unlike = |a: [f32; 3], b: [f32; 3]| (0..3).map(|c| (a[c] - b[c]).abs()).fold(0.0, f32::max);
            let mut edge: Vec<[f32; 3]> = (0..w).map(|x| self.rgb[x]).collect();
            for y in 0..h / 2 {
                edge.push(self.rgb[y * w]);
                edge.push(self.rgb[y * w + w - 1]);
            }
            let mut like = [0f32; 3];
            for (c, l) in like.iter_mut().enumerate() {
                let mut one: Vec<f32> = edge.iter().map(|e| e[c]).collect();
                one.sort_by(f32::total_cmp);
                *l = one[one.len() / 2];
            }
            let mut back = vec![false; w * h];
            let mut todo: Vec<usize> = Vec::new();
            for y in 0..h {
                for x in 0..w {
                    let i = y * w + x;
                    if (x == 0 || y == 0 || x == w - 1 || y == h - 1) && unlike(self.rgb[i], like) < far {
                        back[i] = true;
                        todo.push(i);
                    }
                }
            }
            while let Some(i) = todo.pop() {
                let (x, y) = (i % w, i / w);
                let mut go = |j: usize| {
                    if !back[j] && unlike(self.rgb[j], like) < far && unlike(self.rgb[j], self.rgb[i]) < near {
                        back[j] = true;
                        todo.push(j);
                    }
                };
                if x > 0 {
                    go(i - 1);
                }
                if x + 1 < w {
                    go(i + 1);
                }
                if y > 0 {
                    go(i - w);
                }
                if y + 1 < h {
                    go(i + w);
                }
            }
            back.iter().map(|&b| !b).collect()
        };
        // Its edge smoothed: a cell is what most of those round it are.
        for _ in 0..2 {
            let was = keep.clone();
            for y in 0..h {
                for x in 0..w {
                    let (mut on, mut all) = (0, 0);
                    for yy in y.saturating_sub(1)..(y + 2).min(h) {
                        for xx in x.saturating_sub(1)..(x + 2).min(w) {
                            all += 1;
                            on += usize::from(was[yy * w + xx]);
                        }
                    }
                    keep[y * w + x] = on * 2 > all;
                }
            }
        }
        // Bits of the surround the edges didn't reach (past a shadow, in
        // a fold of a curtain) aren't the subject: what's left in pieces
        // is its biggest piece, and those at least a tenth its size.
        let mut piece = vec![usize::MAX; w * h];
        let mut sizes: Vec<usize> = Vec::new();
        for start in 0..w * h {
            if !keep[start] || piece[start] != usize::MAX {
                continue;
            }
            let id = sizes.len();
            let mut size = 0;
            let mut todo = vec![start];
            piece[start] = id;
            while let Some(i) = todo.pop() {
                size += 1;
                let (x, y) = (i % w, i / w);
                let next = [
                    (x > 0).then(|| i - 1),
                    (x + 1 < w).then(|| i + 1),
                    (y > 0).then(|| i - w),
                    (y + 1 < h).then(|| i + w),
                ];
                for j in next.into_iter().flatten() {
                    if keep[j] && piece[j] == usize::MAX {
                        piece[j] = id;
                        todo.push(j);
                    }
                }
            }
            sizes.push(size);
        }
        let least = sizes.iter().copied().max().unwrap_or(0) / 10;
        for i in 0..w * h {
            if keep[i] && sizes[piece[i]] < least {
                keep[i] = false;
            }
        }
        keep
    }
}

/// How dark the picture is, 0 (white: bare cloth) to 1 (black: solid
/// thread), on a grid a little finer than the stitches that will sew it.
#[derive(Clone, Debug, PartialEq)]
pub struct Tone {
    w: usize,
    h: usize,
    v: Vec<f32>,
    /// The size it's sewn, mm.
    pub width: f64,
    pub height: f64,
}

impl Tone {
    /// A tone of its own values, row by row, sewn `width` mm across (for
    /// tests and drawings).
    pub fn from_values(w: usize, h: usize, v: Vec<f32>, width: f64) -> Tone {
        assert!(w > 0 && h > 0 && v.len() == w * h);
        Tone {
            w,
            h,
            v,
            width,
            height: width * h as f64 / w as f64,
        }
    }

    /// The picture with what's darker or lighter than its surroundings
    /// (as far as `radius` mm around) made more so, by `amount` (1 doubles
    /// the difference): an eye stands out from the face it's in, where
    /// the face's own shading would lose it.
    pub fn emphasized(&self, radius: f64, amount: f64) -> Tone {
        if amount <= 0.0 {
            return self.clone();
        }
        let (w, h) = (self.w, self.h);
        let r = ((radius / self.width * w as f64).round() as usize).clamp(1, w.max(h));
        // The surroundings: a box blur, across then down, twice over.
        let pass = |v: &[f32], n: usize, stride: usize, lines: usize, step: usize| -> Vec<f32> {
            let mut out = vec![0f32; v.len()];
            for l in 0..lines {
                let at = |i: usize| v[l * step + i * stride];
                let mut sum = 0f32;
                let mut count = 0usize;
                for i in 0..r.min(n) {
                    sum += at(i);
                    count += 1;
                }
                for i in 0..n {
                    if i + r < n {
                        sum += at(i + r);
                        count += 1;
                    }
                    if i > r {
                        sum -= at(i - r - 1);
                        count -= 1;
                    }
                    out[l * step + i * stride] = sum / count as f32;
                }
            }
            out
        };
        let mut around = self.v.clone();
        for _ in 0..2 {
            around = pass(&around, w, 1, h, w);
            around = pass(&around, h, w, w, 1);
        }
        let v = self
            .v
            .iter()
            .zip(&around)
            .map(|(&v, &a)| (v + (v - a) * amount as f32).clamp(0.0, 1.0))
            .collect();
        Tone { v, ..self.clone() }
    }

    /// The darkness at a point of the sewn picture (mm from its top left).
    pub fn at(&self, p: Point) -> f64 {
        // (A cell's value is its middle's.)
        let fx = (p.x / self.width * self.w as f64 - 0.5).clamp(0.0, (self.w - 1) as f64);
        let fy = (p.y / self.height * self.h as f64 - 0.5).clamp(0.0, (self.h - 1) as f64);
        let (x0, y0) = (fx as usize, fy as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (tx, ty) = (fx - x0 as f64, fy - y0 as f64);
        let g = |x: usize, y: usize| f64::from(self.v[y * self.w + x]);
        let top = g(x0, y0) * (1.0 - tx) + g(x1, y0) * tx;
        let bottom = g(x0, y1) * (1.0 - tx) + g(x1, y1) * tx;
        top * (1.0 - ty) + bottom * ty
    }
}

/// Which of the picture is its subject, to sew, and which its background,
/// left bare: on the same grid as its [`Tone`].
#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    w: usize,
    h: usize,
    keep: Vec<bool>,
    width: f64,
    height: f64,
}

impl Mask {
    /// A mask of its own values, row by row, over a picture sewn `width`
    /// mm across (for tests and drawings).
    pub fn from_values(w: usize, h: usize, keep: Vec<bool>, width: f64) -> Mask {
        assert!(w > 0 && h > 0 && keep.len() == w * h);
        Mask {
            w,
            h,
            keep,
            width,
            height: width * h as f64 / w as f64,
        }
    }

    /// Whether a point of the sewn picture (mm from its top left) is its
    /// subject's.
    pub fn at(&self, p: Point) -> bool {
        let gx = ((p.x / self.width * self.w as f64) as usize).min(self.w - 1);
        let gy = ((p.y / self.height * self.h as f64) as usize).min(self.h - 1);
        self.keep[gy * self.w + gx]
    }

    /// How much of the picture is its subject, 0 to 1.
    pub fn share(&self) -> f64 {
        self.keep.iter().filter(|&&k| k).count() as f64 / self.keep.len() as f64
    }
}

/// A picture's tones at the size it's sewn and, with its background
/// gone, which of it is its subject.
#[derive(Clone, Debug, PartialEq)]
pub struct Toned {
    pub tone: Tone,
    pub mask: Option<Mask>,
}

/// A picture read once, as stitches read it: what a photo is sewn from,
/// at whatever size and with whatever settings, without reading its file
/// again.
pub struct Picture {
    /// The image's width and height, pixels.
    size: (u32, u32),
    grid: Grid,
    /// Its tones at the sizes it was last sewn: what a change of angle or
    /// contrast is sewn from.
    toned: Recent<[u64; 4], Arc<Toned>>,
}

impl Picture {
    pub fn of(raster: &Raster) -> Picture {
        Picture {
            size: (raster.width(), raster.height()),
            grid: Grid::of(raster),
            toned: Recent::new(TONES),
        }
    }

    /// The image's width and height, pixels.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// How tall it is for its width.
    pub fn aspect(&self) -> f64 {
        f64::from(self.size.1.max(1)) / f64::from(self.size.0.max(1))
    }

    /// Its darkness sewn `size` mm (across, down), averaged over cells
    /// about `cell` mm across (never finer than it's kept) and stretched
    /// so its lightest is 0 and its darkest 1; see-through is white. With
    /// a `background` tolerance (0 to 1: how unlike its edges the photo
    /// can be and still be background) its background is left out: its
    /// subject's lightest is 0 and darkest 1, whatever the background was.
    ///
    /// The last few asked for are kept.
    pub fn tones(&self, size: (f64, f64), cell: f64, background: Option<f64>) -> Arc<Toned> {
        let key = [size.0, size.1, cell, background.unwrap_or(f64::NAN)].map(f64::to_bits);
        if let Some(toned) = self.toned.get(&key) {
            return toned;
        }
        let toned = Arc::new(self.make_tones(size, cell, background));
        self.toned.put(key, toned.clone());
        toned
    }

    fn make_tones(&self, size: (f64, f64), cell: f64, background: Option<f64>) -> Toned {
        let cells = |mm: f64, most: usize| ((mm / cell).ceil() as usize).clamp(1, most);
        let g = self
            .grid
            .reduced(cells(size.0, self.grid.w), cells(size.1, self.grid.h));
        let Some(tolerance) = background else {
            return Toned {
                tone: g.tone(None, size),
                mask: None,
            };
        };
        let keep = g.subject(tolerance);
        let mut tone = g.tone(Some(&keep), size);
        // The subject's tones go on a little way into the background, so
        // a row's end is the subject's tone and not half the background's.
        let (w, h) = (g.w, g.h);
        let mut known = keep.clone();
        for _ in 0..3 {
            let was = known.clone();
            for y in 0..h {
                for x in 0..w {
                    if was[y * w + x] {
                        continue;
                    }
                    let (mut sum, mut n) = (0f32, 0);
                    for yy in y.saturating_sub(1)..(y + 2).min(h) {
                        for xx in x.saturating_sub(1)..(x + 2).min(w) {
                            if was[yy * w + xx] {
                                sum += tone.v[yy * w + xx];
                                n += 1;
                            }
                        }
                    }
                    if n > 0 {
                        tone.v[y * w + x] = sum / n as f32;
                        known[y * w + x] = true;
                    }
                }
            }
        }
        let mask = Mask {
            w,
            h,
            keep,
            width: size.0,
            height: size.1,
        };
        Toned { tone, mask: Some(mask) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;

    /// A 200 by 100 image: `around` all round a disc of `middle`.
    fn portrait(around: [u8; 4], middle: [u8; 4]) -> Raster {
        Raster::from_fn(200, 100, |x, y| {
            if (f64::from(x) - 100.0).hypot(f64::from(y) - 50.0) < 35.0 {
                middle
            } else {
                around
            }
        })
    }

    #[test]
    fn tones_are_the_pictures_own_light_and_dark_stretched_to_the_whole_range() {
        // Mid grey on the left, a lighter grey on the right: black and white.
        let picture = Picture::of(&Raster::from_fn(80, 40, |x, _| {
            if x < 40 {
                [90, 90, 90, 255]
            } else {
                [180, 180, 180, 255]
            }
        }));
        assert_eq!(picture.size(), (80, 40));
        assert_eq!(picture.aspect(), 0.5);
        let toned = picture.tones((40.0, 20.0), 0.8, None);
        assert!(toned.mask.is_none());
        assert_eq!((toned.tone.width, toned.tone.height), (40.0, 20.0));
        assert!(toned.tone.at(pt(5.0, 10.0)) > 0.99 && toned.tone.at(pt(35.0, 10.0)) < 0.01);
        // Between two cells, between their tones.
        let between = toned.tone.at(pt(20.0, 10.0));
        assert!((0.3..0.7).contains(&between), "{between}");
        // What's see-through is white.
        let clear = Picture::of(&Raster::from_fn(80, 40, |x, _| {
            if x < 40 { [0, 0, 0, 255] } else { [0, 0, 0, 0] }
        }));
        assert!(clear.tones((40.0, 20.0), 0.8, None).tone.at(pt(35.0, 10.0)) < 0.01);
    }

    #[test]
    fn the_same_tones_asked_for_again_are_the_ones_already_made() {
        let picture = Picture::of(&portrait([20, 24, 30, 255], [120, 110, 100, 255]));
        let first = picture.tones((40.0, 20.0), 0.8, None);
        assert!(Arc::ptr_eq(&first, &picture.tones((40.0, 20.0), 0.8, None)));
        assert!(!Arc::ptr_eq(&first, &picture.tones((50.0, 25.0), 0.8, None)));
        assert!(!Arc::ptr_eq(&first, &picture.tones((40.0, 20.0), 0.8, Some(0.3))));
    }

    #[test]
    fn the_background_is_the_plain_surround_or_whats_see_through() {
        // A dark surround, a light one, and none at all (a cut-out).
        for around in [[20, 24, 30, 255], [235, 230, 222, 255], [0, 0, 0, 0]] {
            let picture = Picture::of(&portrait(around, [120, 110, 100, 255]));
            let toned = picture.tones((40.0, 20.0), 0.8, Some(0.3));
            let mask = toned.mask.as_ref().unwrap();
            assert!(
                mask.at(pt(20.0, 10.0)) && !mask.at(pt(2.0, 2.0)) && !mask.at(pt(38.0, 18.0)),
                "{around:?}"
            );
            // (The disc is 0.19 of the picture.)
            assert!((0.17..0.23).contains(&mask.share()), "{around:?}: {}", mask.share());
        }
        // A bit of the surround cut off from the edges by the subject isn't
        // sewn as if it were more of it: here, a far smaller disc beside it.
        let two = Raster::from_fn(200, 100, |x, y| {
            let from = |cx: f64, cy: f64| (f64::from(x) - cx).hypot(f64::from(y) - cy);
            if from(100.0, 50.0) < 35.0 || from(180.0, 20.0) < 7.0 {
                [120, 110, 100, 255]
            } else {
                [20, 24, 30, 255]
            }
        });
        let toned = Picture::of(&two).tones((40.0, 20.0), 0.8, Some(0.3));
        let mask = toned.mask.as_ref().unwrap();
        assert!(mask.at(pt(20.0, 10.0)) && !mask.at(pt(36.0, 4.0)));
        // A photo that's all one color is all background.
        let plain = Picture::of(&portrait([120, 110, 100, 255], [120, 110, 100, 255]));
        let share = plain.tones((40.0, 20.0), 0.8, Some(0.0)).mask.as_ref().unwrap().share();
        assert!(share < 0.01, "{share}");
    }

    #[test]
    fn a_picture_of_one_pixel_or_one_row_is_that_tone_all_over() {
        // Asked for at any size, it has no more cells than it has pixels.
        let dot = Picture::of(&Raster::from_fn(1, 1, |_, _| [10, 10, 10, 255]));
        let toned = dot.tones((40.0, 40.0), 0.25, None);
        let all = [pt(0.0, 0.0), pt(20.0, 20.0), pt(35.0, 35.0), pt(40.0, 40.0)].map(|p| toned.tone.at(p));
        assert!(all.iter().all(|&t| t > 0.9), "{all:?}");
        let strip = Picture::of(&Raster::from_fn(200, 1, |x, _| {
            if x < 100 { [0, 0, 0, 255] } else { [255, 255, 255, 255] }
        }));
        let toned = strip.tones((50.0, 10.0), 0.4, None);
        assert!(toned.tone.at(pt(10.0, 9.0)) > 0.99 && toned.tone.at(pt(40.0, 1.0)) < 0.01);
    }

    #[test]
    fn detail_makes_a_feature_stand_out_of_its_shading() {
        // A darker spot on a face that shades from light to dark.
        let (w, h) = (120, 80);
        let spot = |x: usize, y: usize| (x as f64 - 60.0).hypot(y as f64 - 40.0) < 4.0;
        let v: Vec<f32> = (0..w * h)
            .map(|k| {
                let (x, y) = (k % w, k / w);
                0.3 + 0.3 * x as f32 / w as f32 + if spot(x, y) { 0.15 } else { 0.0 }
            })
            .collect();
        let tone = Tone::from_values(w, h, v, 60.0);
        let more = tone.emphasized(5.0, 1.0);
        let stands = |t: &Tone| t.at(pt(30.25, 20.25)) - t.at(pt(36.0, 20.25));
        assert!(
            stands(&more) > stands(&tone) * 1.7,
            "{} from {}",
            stands(&more),
            stands(&tone)
        );
        // Its shading, away from the spot, is as it was; and none at all
        // is the picture as it was.
        assert!((more.at(pt(10.0, 10.0)) - tone.at(pt(10.0, 10.0))).abs() < 0.03);
        assert_eq!(tone.emphasized(5.0, 0.0), tone);
    }
}
