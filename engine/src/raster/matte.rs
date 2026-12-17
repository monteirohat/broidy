//! Which of a picture is its subject, as a segmentation model or the
//! system found it: a matte over the whole picture, cleaned for sewing,
//! and the picture cut out by it, what isn't its subject see-through, to
//! be sewn as a photo or made shapes with its background left as cloth.
//!
//! Finding the subject is an app's to do (a model's file, or the
//! system's own): what's here is what's done before and after, on
//! pixels alone.

use super::Raster;

/// What's more the subject than this is the subject.
const HALF: f32 = 0.5;
/// A piece of the subject smaller than this part of its largest is left
/// out: a tenth.
const PIECE: usize = 10;
/// A hole in the subject smaller than this part of the whole picture is
/// filled: a two thousandth (a millimetre or two across, of a picture
/// sewn a hand wide).
const HOLE: usize = 2000;

/// How much each part of a picture is its subject, from 0 (its
/// background, left as cloth) to 1 (its subject), on a grid of its own
/// laid over the whole picture, row by row from its top left: as fine
/// as whatever found it, whatever the picture's own pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Matte {
    w: usize,
    h: usize,
    v: Vec<f32>,
}

impl Matte {
    /// A matte of its own values, row by row. None unless there are `w`
    /// × `h` of them, and at least one. (A value past 0 or 1 is that
    /// end; one that's no number, background.)
    pub fn from_values(w: usize, h: usize, mut v: Vec<f32>) -> Option<Matte> {
        if w == 0 || h == 0 || w.checked_mul(h)? != v.len() {
            return None;
        }
        for value in &mut v {
            *value = if value.is_nan() { 0.0 } else { value.clamp(0.0, 1.0) };
        }
        Some(Matte { w, h, v })
    }

    /// A model's answer, as it gives it: how likely each part is the
    /// subject, before it's made a share (a logit, row by row).
    pub fn from_logits(w: usize, h: usize, logits: &[f32]) -> Option<Matte> {
        let shares = logits.iter().map(|&logit| 1.0 / (1.0 + (-logit).exp())).collect();
        Matte::from_values(w, h, shares)
    }

    /// Its cells across and down.
    pub fn size(&self) -> (usize, usize) {
        (self.w, self.h)
    }

    /// How much a place in the picture is its subject: `across` and
    /// `down` it, 0 to 1. Between the middles of its cells, between
    /// their values.
    pub fn at(&self, across: f64, down: f64) -> f32 {
        // (A cell's value is its middle's.)
        let fx = (across * self.w as f64 - 0.5).clamp(0.0, (self.w - 1) as f64);
        let fy = (down * self.h as f64 - 0.5).clamp(0.0, (self.h - 1) as f64);
        let (x0, y0) = (fx as usize, fy as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (tx, ty) = ((fx - x0 as f64) as f32, (fy - y0 as f64) as f32);
        let g = |x: usize, y: usize| self.v[y * self.w + x];
        let top = g(x0, y0) * (1.0 - tx) + g(x1, y0) * tx;
        let bottom = g(x0, y1) * (1.0 - tx) + g(x1, y1) * tx;
        top * (1.0 - ty) + bottom * ty
    }

    /// How much of the picture is its subject, 0 to 1: of its cells,
    /// those more subject than not.
    pub fn share(&self) -> f64 {
        self.v.iter().filter(|&&v| v >= HALF).count() as f64 / self.v.len() as f64
    }

    /// The matte made fit for sewing: each cell the subject or not, by
    /// whether it's more one than the other; its edge smoothed, a cell
    /// what most of those round it are; bits of the subject apart from
    /// the rest and far smaller than its largest piece left out (a speck
    /// of the background taken for it); and holes in it too small to
    /// leave bare (a fleck of light in a coat) filled.
    pub fn cleaned(&self) -> Matte {
        let (w, h) = (self.w, self.h);
        let mut keep: Vec<bool> = self.v.iter().map(|&v| v >= HALF).collect();
        // Its edge smoothed: a cell is what most of those round it are
        // (a notch or a spur a cell wide goes, a curve stays).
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
        // Specks: what's left in pieces is its largest piece, and those
        // at least a tenth its size.
        let (piece, parts) = pieces(&keep, w, h, true);
        let largest = parts.iter().map(|&(size, _)| size).max().unwrap_or(0);
        for (k, kept) in keep.iter_mut().enumerate() {
            if *kept && parts[piece[k]].0 * PIECE < largest {
                *kept = false;
            }
        }
        // Holes: a piece of the background that the subject shuts in,
        // and that's too small to leave bare, is the subject's.
        let (piece, holes) = pieces(&keep, w, h, false);
        for (k, kept) in keep.iter_mut().enumerate() {
            if !*kept {
                let (size, open) = holes[piece[k]];
                if !open && size * HOLE < w * h {
                    *kept = true;
                }
            }
        }
        Matte {
            w,
            h,
            v: keep.into_iter().map(|kept| if kept { 1.0 } else { 0.0 }).collect(),
        }
    }
}

/// The pieces of the cells that are `which`, each those that touch side
/// by side: which piece each such cell is in (none, `usize::MAX`, for
/// the others), and each piece's size and whether it reaches the edge.
fn pieces(cells: &[bool], w: usize, h: usize, which: bool) -> (Vec<usize>, Vec<(usize, bool)>) {
    let mut piece = vec![usize::MAX; w * h];
    let mut found: Vec<(usize, bool)> = Vec::new();
    for start in 0..w * h {
        if cells[start] != which || piece[start] != usize::MAX {
            continue;
        }
        let id = found.len();
        let (mut size, mut open) = (0, false);
        let mut todo = vec![start];
        piece[start] = id;
        while let Some(k) = todo.pop() {
            size += 1;
            let (x, y) = (k % w, k / w);
            open |= x == 0 || y == 0 || x + 1 == w || y + 1 == h;
            let next = [
                (x > 0).then(|| k - 1),
                (x + 1 < w).then(|| k + 1),
                (y > 0).then(|| k - w),
                (y + 1 < h).then(|| k + w),
            ];
            for j in next.into_iter().flatten() {
                if cells[j] == which && piece[j] == usize::MAX {
                    piece[j] = id;
                    todo.push(j);
                }
            }
        }
        found.push((size, open));
    }
    (piece, found)
}

/// A picture as a segmentation model is given it: resized to `side` by
/// `side` (whatever its shape), what's see-through laid on white, each
/// color 0 to 1, less `mean` and over `deviation`; red's values first,
/// row by row, then green's, then blue's.
pub fn model_input(picture: &Raster, side: usize, mean: [f32; 3], deviation: [f32; 3]) -> Vec<f32> {
    let side = side.max(1);
    let square = picture.resized(side as u32, side as u32);
    let cells = side * side;
    let mut input = vec![0f32; 3 * cells];
    for (k, pixel) in square.rgba().as_chunks::<4>().0.iter().enumerate() {
        let solid = f32::from(pixel[3]) / 255.0;
        for c in 0..3 {
            let color = f32::from(pixel[c]) / 255.0 * solid + (1.0 - solid);
            input[c * cells + k] = (color - mean[c]) / deviation[c];
        }
    }
    input
}

/// For each of `to` pixels along a line of `from`: the first of those
/// it's made of, and how much of each from there on, in all one. Made
/// smaller, a pixel is those it covers, each as much as it covers of it;
/// larger, it's between the two whose middles it's between.
fn weights(from: usize, to: usize) -> Vec<(usize, Vec<f32>)> {
    let scale = from as f64 / to as f64;
    (0..to)
        .map(|t| {
            let (first, mut each) = if scale >= 1.0 {
                let (left, right) = (t as f64 * scale, (t as f64 + 1.0) * scale);
                let first = (left.floor() as usize).min(from - 1);
                let last = (right.ceil() as usize).clamp(first + 1, from);
                let each: Vec<f32> = (first..last)
                    .map(|i| (right.min(i as f64 + 1.0) - left.max(i as f64)).max(0.0) as f32)
                    .collect();
                (first, each)
            } else {
                let middle = ((t as f64 + 0.5) * scale - 0.5).clamp(0.0, (from - 1) as f64);
                let first = (middle.floor() as usize).min(from - 1);
                let part = (middle - first as f64) as f32;
                match first + 1 < from {
                    true => (first, vec![1.0 - part, part]),
                    false => (first, vec![1.0]),
                }
            };
            let all: f32 = each.iter().sum();
            if all > 0.0 {
                for one in &mut each {
                    *one /= all;
                }
            } else {
                each = vec![1.0];
            }
            (first, each)
        })
        .collect()
}

impl Raster {
    /// The picture with all but its subject see-through, by its matte
    /// (see [`Matte::cleaned`]): what's more subject than not, read
    /// between the matte's cells, is as it was, and the rest is nothing.
    pub fn cut_out(&self, matte: &Matte) -> Raster {
        let (w, h) = (self.width as usize, self.height as usize);
        let mut rgba = self.rgba.clone();
        for y in 0..h {
            let down = (y as f64 + 0.5) / h as f64;
            for x in 0..w {
                if matte.at((x as f64 + 0.5) / w as f64, down) < HALF {
                    rgba[(y * w + x) * 4..][..4].fill(0);
                }
            }
        }
        Raster {
            width: self.width,
            height: self.height,
            rgba,
        }
    }

    /// The picture made `width` by `height` pixels: each a blend of
    /// those it's made of (what's see-through counting for nothing).
    pub fn resized(&self, width: u32, height: u32) -> Raster {
        let (width, height) = (width.max(1), height.max(1));
        if (width, height) == (self.width, self.height) {
            return self.clone();
        }
        let (sw, sh) = (self.width as usize, self.height as usize);
        let (tw, th) = (width as usize, height as usize);
        // (Each color as much as the pixel is solid, to blend.)
        let solid: Vec<[f32; 4]> = (self.rgba.as_chunks::<4>().0.iter())
            .map(|p| {
                let a = f32::from(p[3]) / 255.0;
                [
                    f32::from(p[0]) * a,
                    f32::from(p[1]) * a,
                    f32::from(p[2]) * a,
                    f32::from(p[3]),
                ]
            })
            .collect();
        let blend = |into: &mut [f32; 4], from: &[f32; 4], part: f32| {
            for (to, of) in into.iter_mut().zip(from) {
                *to += of * part;
            }
        };
        // Across, then down.
        let mut across = vec![[0f32; 4]; tw * sh];
        let along = weights(sw, tw);
        for y in 0..sh {
            for (x, (first, each)) in along.iter().enumerate() {
                let into = &mut across[y * tw + x];
                for (k, &part) in each.iter().enumerate() {
                    blend(into, &solid[y * sw + first + k], part);
                }
            }
        }
        let mut both = vec![[0f32; 4]; tw * th];
        for (y, (first, each)) in weights(sh, th).iter().enumerate() {
            for x in 0..tw {
                let into = &mut both[y * tw + x];
                for (k, &part) in each.iter().enumerate() {
                    blend(into, &across[(first + k) * tw + x], part);
                }
            }
        }
        let byte = |v: f32| v.round().clamp(0.0, 255.0) as u8;
        let rgba = (both.iter())
            .flat_map(|&[r, g, b, a]| match a > 0.0 {
                true => {
                    let solid = a / 255.0;
                    [byte(r / solid), byte(g / solid), byte(b / solid), byte(a)]
                }
                false => [0; 4],
            })
            .collect();
        Raster { width, height, rgba }
    }

    /// The picture no more than `most` pixels a side, as tall for its
    /// width as it was: itself, where it's no larger.
    pub fn fitted(&self, most: u32) -> Raster {
        let most = most.max(1);
        let longest = self.width.max(self.height);
        if longest <= most {
            return self.clone();
        }
        let scale = f64::from(most) / f64::from(longest);
        let side = |pixels: u32| ((f64::from(pixels) * scale).round() as u32).clamp(1, most);
        self.resized(side(self.width), side(self.height))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A busy picture, 200 by 100: stripes of four colors aslant, and a
    /// red disc in the middle, 30 pixels from its middle to its edge.
    fn busy() -> Raster {
        Raster::from_fn(200, 100, |x, y| {
            let (fx, fy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            if (fx - 100.0).hypot(fy - 50.0) <= 30.0 {
                [200, 30, 40, 255]
            } else {
                [
                    [20, 120, 60, 255],
                    [240, 220, 40, 255],
                    [30, 60, 200, 255],
                    [250, 250, 250, 255],
                ][((x + y) / 9 % 4) as usize]
            }
        })
    }

    /// A matte `w` by `h` of the disc in [`busy`].
    fn disc(w: usize, h: usize) -> Matte {
        let v = (0..w * h)
            .map(|k| {
                let (x, y) = ((k % w) as f64 + 0.5, (k / w) as f64 + 0.5);
                let (px, py) = (x / w as f64 * 200.0, y / h as f64 * 100.0);
                if (px - 100.0).hypot(py - 50.0) <= 30.0 {
                    1.0
                } else {
                    0.0
                }
            })
            .collect();
        Matte::from_values(w, h, v).unwrap()
    }

    #[test]
    fn a_models_answer_is_a_matte_read_between_its_cells() {
        let matte = Matte::from_logits(2, 1, &[-6.0, 6.0]).unwrap();
        assert_eq!(matte.size(), (2, 1));
        // A logit's share: nearly none of the first, nearly all the
        // second; and halfway between their middles, half.
        assert!(matte.at(0.0, 0.5) < 0.01 && matte.at(1.0, 0.5) > 0.99);
        assert!((matte.at(0.5, 0.5) - 0.5).abs() < 0.01);
        assert!((matte.at(0.375, 0.0) - 0.25).abs() < 0.01);
        assert_eq!(matte.share(), 0.5);
        // As many values as cells, and some cells, or it's no matte.
        assert!(Matte::from_logits(2, 2, &[0.0; 3]).is_none());
        assert!(Matte::from_values(0, 0, Vec::new()).is_none());
        // What's out of the range is at its end; and what's no number,
        // background.
        let odd = Matte::from_values(3, 1, vec![-1.0, 2.0, f32::NAN]).unwrap();
        assert_eq!([0.0, 0.5, 1.0].map(|at| odd.at(at, 0.0)), [0.0, 1.0, 0.0]);
    }

    #[test]
    fn a_picture_is_given_to_a_model_square_its_colors_each_set_by_its_mean() {
        // Red over blue, and a pixel of nothing.
        let picture = Raster::from_fn(2, 2, |x, y| match (x, y) {
            (_, 0) => [255, 0, 0, 255],
            (0, 1) => [0, 0, 255, 255],
            _ => [0, 0, 0, 0],
        });
        let (mean, deviation) = ([0.5, 0.25, 0.0], [0.5, 0.25, 2.0]);
        let input = model_input(&picture, 2, mean, deviation);
        assert_eq!(input.len(), 3 * 2 * 2);
        let (red, green, blue) = (&input[0..4], &input[4..8], &input[8..12]);
        // Red's, the rows first: full in the top row, none in the blue,
        // and full where there's nothing (white); likewise green and blue.
        assert_eq!(red, [1.0, 1.0, -1.0, 1.0]);
        assert_eq!(green, [-1.0, -1.0, -1.0, 3.0]);
        assert_eq!(blue, [0.0, 0.0, 0.5, 0.5]);
        // Any shape is made square: a row of four two by two, each a
        // blend of the two it's made of.
        let row = Raster::from_fn(4, 1, |x, _| if x < 2 { [0, 0, 0, 255] } else { [255, 255, 255, 255] });
        let input = model_input(&row, 2, [0.0; 3], [1.0; 3]);
        assert_eq!(&input[0..4], [0.0, 1.0, 0.0, 1.0]);
    }

    #[test]
    fn a_picture_cut_out_by_its_matte_keeps_its_subject_and_nothing_else() {
        let picture = busy();
        // A matte coarser than the picture, and one finer, are both laid
        // over the whole of it.
        for matte in [disc(50, 25), disc(400, 200)] {
            let cut = picture.cut_out(&matte);
            assert_eq!((cut.width(), cut.height()), (200, 100));
            let mut kept = 0;
            for y in 0..100 {
                for x in 0..200 {
                    let far = (f64::from(x) + 0.5 - 100.0).hypot(f64::from(y) + 0.5 - 50.0);
                    let pixel = cut.pixel(x, y);
                    if far < 27.0 {
                        assert_eq!(pixel, picture.pixel(x, y), "{x}, {y}");
                    } else if far > 33.0 {
                        assert_eq!(pixel[3], 0, "{x}, {y}");
                    }
                    kept += usize::from(pixel[3] > 0);
                }
            }
            // The disc is 2827 pixels.
            assert!((2700..2960).contains(&kept), "{kept}");
        }
        // Nothing of it the subject, nothing's left; all of it, all is.
        let none = Matte::from_values(4, 4, vec![0.0; 16]).unwrap();
        assert!(picture.cut_out(&none).rgba().chunks(4).all(|pixel| pixel[3] == 0));
        let all = Matte::from_values(1, 1, vec![1.0]).unwrap();
        assert_eq!(picture.cut_out(&all), picture);
    }

    /// A matte 100 by 100 of a square 60 across, from 20 to 80 each way,
    /// as `at` gives it (across, down) for each cell, with whatever else
    /// it says over it.
    fn matte_of(at: impl Fn(usize, usize) -> Option<f32>) -> Matte {
        let v = (0..100 * 100)
            .map(|k| {
                let (x, y) = (k % 100, k / 100);
                at(x, y).unwrap_or(if (20..80).contains(&x) && (20..80).contains(&y) {
                    0.9
                } else {
                    0.05
                })
            })
            .collect();
        Matte::from_values(100, 100, v).unwrap()
    }

    #[test]
    fn a_mattes_edge_is_cleaned_for_sewing() {
        let square = matte_of(|_, _| None).cleaned();
        // Each cell the subject or not.
        assert_eq!((square.at(0.5, 0.5), square.at(0.05, 0.05)), (1.0, 0.0));
        assert!((square.share() - 0.36).abs() < 0.001, "{}", square.share());

        let messy = matte_of(|x, y| {
            match (x, y) {
                // Specks of the background taken for the subject, away
                // from it: a few cells, and a blot of 25.
                (5, 5) | (90, 10) | (91, 10) => Some(0.8),
                (88..93, 85..90) => Some(0.7),
                // A pinhole in it, three cells across; and a hole a
                // tenth of its width across, kept.
                (40..43, 40..43) => Some(0.1),
                (55..65, 55..65) => Some(0.0),
                // A notch in its edge a cell deep, and a spur off it.
                (50, 20) => Some(0.2),
                (30, 80) => Some(0.95),
                _ => None,
            }
        });
        let clean = messy.cleaned();
        let cell = |x: usize, y: usize| clean.at((x as f64 + 0.5) / 100.0, (y as f64 + 0.5) / 100.0);
        for (x, y) in [(5, 5), (90, 10), (90, 87), (30, 80)] {
            assert_eq!(cell(x, y), 0.0, "{x}, {y}");
        }
        for (x, y) in [(40, 40), (41, 41), (42, 41), (50, 20), (25, 25)] {
            assert_eq!(cell(x, y), 1.0, "{x}, {y}");
        }
        assert_eq!(cell(60, 60), 0.0);
        // The square, but for the hole that's kept.
        assert!((clean.share() - 0.35).abs() < 0.002, "{}", clean.share());
        // Two pieces as large as each other are both kept.
        let two = Matte::from_values(10, 1, vec![1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0]).unwrap();
        assert_eq!(two.cleaned().share(), 0.6);
        // And one that's all background stays so.
        let none = Matte::from_values(8, 8, vec![0.2; 64]).unwrap();
        assert_eq!(none.cleaned().share(), 0.0);
    }

    #[test]
    fn a_picture_is_resized_each_pixel_a_blend_and_fitted_within_a_size() {
        // Halves, dark and light: at half the size each way, a pixel
        // that's all of one half is that half, and one across both a blend.
        let halves = Raster::from_fn(8, 4, |x, _| if x < 4 { [0, 0, 0, 255] } else { [200, 200, 200, 255] });
        let half = halves.resized(4, 2);
        assert_eq!((half.width(), half.height()), (4, 2));
        assert_eq!(
            (half.pixel(0, 0), half.pixel(3, 1)),
            ([0, 0, 0, 255], [200, 200, 200, 255])
        );
        let across = halves.resized(3, 1).pixel(1, 0);
        assert!((80..=120).contains(&across[0]), "{across:?}");
        // Larger, it's as it was where it was one color.
        let double = halves.resized(16, 8);
        assert_eq!(
            (double.pixel(1, 1), double.pixel(15, 7)),
            ([0, 0, 0, 255], [200, 200, 200, 255])
        );
        // Fitted: no more than so many a side, as tall for its width.
        let fitted = halves.fitted(4);
        assert_eq!((fitted.width(), fitted.height()), (4, 2));
        assert_eq!(halves.fitted(8), halves);
        assert_eq!(halves.fitted(100), halves);
        let thin = Raster::from_fn(300, 2, |_, _| [9, 9, 9, 255]).fitted(100);
        assert_eq!((thin.width(), thin.height()), (100, 1));
    }

    #[test]
    fn a_picture_cut_out_is_made_shapes_and_sewn_as_a_photo_as_its_subject_alone() {
        use crate::geom::{Transform, pt};
        use crate::model::{Design, Stitch, Trace, trace};
        let cut = busy().cut_out(&disc(200, 100).cleaned());
        // Made shapes 60 mm wide, nothing of it ground: the disc alone,
        // in its red, 9 mm from its middle to its edge.
        let laid = Transform::translate(pt(-30.0, -15.0)).then_first(Transform::scale(60.0, 30.0));
        let how = Trace {
            ground: true,
            ..Trace::default()
        };
        let found = trace(&cut, laid, &how);
        assert_eq!(
            found.len(),
            1,
            "{:?}",
            found.iter().map(|o| o.thread).collect::<Vec<_>>()
        );
        assert!(
            found[0].thread.r > 150 && found[0].thread.b < 90,
            "{:?}",
            found[0].thread
        );
        let b = found[0].path.tight_bounds();
        assert!(
            (b.width() - 18.0).abs() < 0.8 && (b.height() - 18.0).abs() < 0.8,
            "{b:?}"
        );
        // The whole picture has its stripes for shapes too.
        assert!(trace(&busy(), laid, &how).len() > 3);

        // Sewn as a photo with its background removed: the disc alone,
        // where the color round the picture's edge can't tell the
        // stripes from it.
        let sewn = |picture: &Raster| {
            let mut d = Design::new("cut");
            let id = d.add_photo("cut", picture.png(), 60.0).unwrap();
            if let Stitch::Photo(photo) = &mut d.object_mut(id).unwrap().stitch {
                photo.background = Some(0.3);
            }
            crate::plan::plan(&d)
        };
        let subject = sewn(&cut);
        assert!(subject.stitch_count() > 200, "{}", subject.stitch_count());
        assert!(subject.runs().flat_map(|r| &r.points).all(|p| p.length() < 9.0 + 1.5));
        let edge = sewn(&busy());
        assert!(edge.runs().flat_map(|r| &r.points).any(|p| p.length() > 12.0));
    }

    #[test]
    fn a_picture_is_written_as_a_png_and_read_back_the_same() {
        let cut = busy().cut_out(&disc(50, 25));
        let file = cut.png();
        assert!(file.starts_with(&[0x89, b'P', b'N', b'G']));
        assert_eq!(Raster::decode(&file).unwrap(), cut);
    }
}
