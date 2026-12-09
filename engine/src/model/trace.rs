//! A picture made shapes to sew: its colors made a few threads, and
//! what's of each color an area to fill.
//!
//! The picture is looked at in squares a fifth of a millimetre across.
//! Each is given the thread nearest its color; what's then too small or
//! too thin to fill is left to the threads beside it; and each thread's
//! squares are outlined in curves, the larger areas sewn first and run a
//! little way under the smaller, so that no cloth shows between them.

use super::color::Color;
use super::design::{Design, Object, ObjectId};
use super::reference::ReferenceId;
use super::stitch::{FillStitch, Stitch};
use crate::geom::{Area, FillRule, Fit, Path, Point, Subpath, Transform, polyline, pt};
use crate::raster::{Raster, RasterError, edges};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// How a picture is made shapes. Millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trace {
    /// The most threads it's sewn in (from 2 to 16). Fewer, where the
    /// picture hasn't that many colors that differ.
    pub threads: usize,
    /// An area smaller than this, mm², is left to what's round it.
    pub smallest: f64,
    /// How far an area runs under those sewn over it.
    pub overlap: f64,
    /// Sewn too: the ground the picture is on (the color most of its
    /// edge is). Else that's left as cloth.
    pub ground: bool,
}

impl Default for Trace {
    fn default() -> Trace {
        Trace {
            threads: 6,
            smallest: 2.0,
            overlap: 0.3,
            ground: false,
        }
    }
}

/// The picture is looked at in squares this far across, or coarser.
const SQUARE: f64 = 0.2;
/// And in no more of them than this, across or down.
const MOST_SQUARES: usize = 900;
/// What's narrower than this isn't an area to fill.
const THIN: f64 = 0.5;
/// Two colors this near each other (as the eye measures them) are one
/// thread, unless one of them is white and the other isn't.
const ALIKE: f64 = 9.0;
/// A color is white when each of its parts is this or more, of 255. A
/// light gray isn't, however near white it is: it's a thread of its own.
const WHITE: u8 = 245;
/// An outline round less than this, mm², is left out.
const FLECK: f64 = 0.25;
/// No thread: nothing's there, or it's left as cloth.
const NONE: u8 = u8::MAX;
/// Not yet given a thread.
const OPEN: u8 = u8::MAX - 1;

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The picture in squares: each one's color as the eye measures it, or
/// None where nothing's there.
struct Squares {
    wide: usize,
    tall: usize,
    colors: Vec<Option<[f64; 3]>>,
}

impl Squares {
    fn of(picture: &Raster, wide: usize, tall: usize) -> Squares {
        let (across, down) = (picture.width() as usize, picture.height() as usize);
        // (The same color is measured once.)
        let mut measured: HashMap<[u8; 3], [f64; 3]> = HashMap::new();
        let mut colors = Vec::with_capacity(wide * tall);
        for y in 0..tall {
            let (y0, y1) = (y * down / tall, ((y + 1) * down / tall).max(y * down / tall + 1));
            for x in 0..wide {
                let (x0, x1) = (x * across / wide, ((x + 1) * across / wide).max(x * across / wide + 1));
                let (mut sum, mut solid) = ([0.0f64; 3], 0.0);
                for py in y0..y1 {
                    for px in x0..x1 {
                        let [r, g, b, a] = picture.pixel(px as u32, py as u32);
                        let a = f64::from(a);
                        for (sum, part) in sum.iter_mut().zip([r, g, b]) {
                            *sum += f64::from(part) * a;
                        }
                        solid += a;
                    }
                }
                let count = ((x1 - x0) * (y1 - y0)) as f64;
                colors.push((solid >= 127.5 * count).then(|| {
                    let color = sum.map(|part| (part / solid).round() as u8);
                    *measured
                        .entry(color)
                        .or_insert_with(|| Color::rgb(color[0], color[1], color[2]).lab())
                }));
            }
        }
        Squares { wide, tall, colors }
    }

    /// The squares beside square `at`: left, right, above, below.
    fn beside(&self, at: usize) -> impl Iterator<Item = usize> {
        let (x, y) = (at % self.wide, at / self.wide);
        [
            (x > 0).then(|| at - 1),
            (x + 1 < self.wide).then(|| at + 1),
            (y > 0).then(|| at - self.wide),
            (y + 1 < self.tall).then(|| at + self.wide),
        ]
        .into_iter()
        .flatten()
    }

    fn on_the_edge(&self, at: usize) -> bool {
        let (x, y) = (at % self.wide, at / self.wide);
        x == 0 || y == 0 || x + 1 == self.wide || y + 1 == self.tall
    }
}

/// At most `most` colors that stand for all of `squares`' colors: those
/// furthest from each other (none of them alike), each then moved to
/// the middle of the colors nearest it.
fn threads(squares: &Squares, most: usize) -> Vec<[f64; 3]> {
    // Colors that are nearly the same, counted together.
    let mut heaps: HashMap<[i32; 3], ([f64; 3], f64)> = HashMap::new();
    for color in squares.colors.iter().flatten() {
        let heap = heaps.entry(color.map(|part| (part / 2.0).round() as i32)).or_default();
        for (sum, part) in heap.0.iter_mut().zip(color) {
            *sum += part;
        }
        heap.1 += 1.0;
    }
    let mut heaps: Vec<([f64; 3], f64)> = (heaps.into_values())
        .map(|(sum, count)| (sum.map(|part| part / count), count))
        .collect();
    // (In the same order every time.)
    heaps.sort_by(|a, b| {
        b.1.total_cmp(&a.1)
            .then(a.0[0].total_cmp(&b.0[0]))
            .then(a.0[1].total_cmp(&b.0[1]))
    });
    let Some(&(commonest, _)) = heaps.first() else {
        return Vec::new();
    };
    let all: f64 = heaps.iter().map(|heap| heap.1).sum();
    let nearest = |chosen: &[[f64; 3]], color: [f64; 3]| {
        (0..chosen.len())
            .map(|k| (k, apart(chosen[k], color)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((0, f64::INFINITY))
    };
    let white = |color: [f64; 3]| {
        let rgb = Color::from_lab(color);
        rgb.r.min(rgb.g).min(rgb.b) >= WHITE
    };
    // How unlike the colors chosen a color is.
    let unlike = |chosen: &[[f64; 3]], color: [f64; 3]| {
        (chosen.iter())
            .map(|&other| match white(other) == white(color) {
                true => apart(other, color),
                false => apart(other, color).max(ALIKE),
            })
            .fold(f64::INFINITY, f64::min)
    };
    let mut chosen = vec![commonest];
    while chosen.len() < most {
        // (A color of a few stray squares isn't one to choose.)
        let furthest = (heaps.iter())
            .filter(|heap| heap.1 >= all / 5000.0)
            .map(|heap| (heap.0, unlike(&chosen, heap.0)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        match furthest {
            Some((color, far)) if far >= ALIKE => chosen.push(color),
            _ => break,
        }
    }
    for _ in 0..12 {
        let mut sums = vec![([0.0f64; 3], 0.0f64); chosen.len()];
        for &(color, count) in &heaps {
            let (k, _) = nearest(&chosen, color);
            for (sum, part) in sums[k].0.iter_mut().zip(color) {
                *sum += part * count;
            }
            sums[k].1 += count;
        }
        for (chosen, (sum, count)) in chosen.iter_mut().zip(sums) {
            if count > 0.0 {
                *chosen = sum.map(|part| part / count);
            }
        }
    }
    chosen
}

/// Which squares are joined to `from` through squares of its thread.
fn joined(squares: &Squares, given: &[u8], from: usize, seen: &mut [bool]) -> Vec<usize> {
    let mut found = vec![from];
    seen[from] = true;
    let mut next = 0;
    while let Some(&at) = found.get(next) {
        next += 1;
        for beside in squares.beside(at) {
            if !seen[beside] && given[beside] == given[from] {
                seen[beside] = true;
                found.push(beside);
            }
        }
    }
    found
}

/// Each square's thread (its place in `threads`), with what's too
/// small or too thin to fill left to the threads beside it, nearest in
/// color first; and what has none beside it left out.
fn given(squares: &Squares, threads: &[[f64; 3]], least: usize, thin: bool) -> Vec<u8> {
    let nearest = |color: [f64; 3], among: &mut dyn Iterator<Item = u8>| {
        among
            .map(|k| (k, apart(threads[usize::from(k)], color)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k)
    };
    let mut given: Vec<u8> = (squares.colors.iter())
        .map(|color| {
            color
                .and_then(|color| nearest(color, &mut (0..threads.len() as u8)))
                .unwrap_or(NONE)
        })
        .collect();
    // A square in the thick of its thread: all eight round it the same.
    let (wide, tall) = (squares.wide as i64, squares.tall as i64);
    let thick = |given: &[u8], at: usize| {
        let (x, y) = ((at % squares.wide) as i64, (at / squares.wide) as i64);
        (-1..=1).all(|dy| {
            (-1..=1).all(|dx| {
                let (nx, ny) = (x + dx, y + dy);
                nx < 0 || ny < 0 || nx >= wide || ny >= tall || given[(ny * wide + nx) as usize] == given[at]
            })
        })
    };
    let mut seen = vec![false; given.len()];
    let mut open: Vec<usize> = Vec::new();
    for at in 0..given.len() {
        if seen[at] || given[at] == NONE {
            continue;
        }
        let piece = joined(squares, &given, at, &mut seen);
        if piece.len() < least || (thin && !piece.iter().any(|&at| thick(&given, at))) {
            open.extend(piece);
        }
    }
    for &at in &open {
        given[at] = OPEN;
    }
    // Taken up by the threads beside them, the squares nearest a
    // thread's color first: so a thread spreads through what's like it
    // before another gets a square of it.
    let cost = |at: usize, thread: u8| {
        squares.colors[at].map(|color| (apart(threads[usize::from(thread)], color) * 1000.0) as u64)
    };
    let mut wanted: BinaryHeap<Reverse<(u64, usize, u8)>> = BinaryHeap::new();
    for &at in &open {
        for thread in squares.beside(at).map(|b| given[b]).filter(|&k| k < OPEN) {
            wanted.extend(cost(at, thread).map(|cost| Reverse((cost, at, thread))));
        }
    }
    while let Some(Reverse((_, at, thread))) = wanted.pop() {
        if given[at] != OPEN {
            continue;
        }
        given[at] = thread;
        for beside in squares.beside(at).filter(|&b| given[b] == OPEN) {
            wanted.extend(cost(beside, thread).map(|cost| Reverse((cost, beside, thread))));
        }
    }
    open.retain(|&at| given[at] == OPEN);
    for at in open {
        given[at] = NONE;
    }
    // A square that sticks out of its thread into another (two or fewer
    // of the eight round it its own) is the other's: an edge isn't
    // ragged for a square's sake.
    for _ in 0..2 {
        let changed: Vec<(usize, u8)> = (0..given.len())
            .filter(|&at| given[at] != NONE)
            .filter_map(|at| {
                let (x, y) = ((at % squares.wide) as i64, (at / squares.wide) as i64);
                let round: Vec<u8> = (-1..=1)
                    .flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy)))
                    .filter(|&(nx, ny)| (nx, ny) != (x, y) && nx >= 0 && ny >= 0 && nx < wide && ny < tall)
                    .map(|(nx, ny)| given[(ny * wide + nx) as usize])
                    .collect();
                let own = round.iter().filter(|&&k| k == given[at]).count() + (8 - round.len());
                let commonest = (round.iter().copied())
                    .filter(|&k| k != given[at])
                    .max_by_key(|&k| (round.iter().filter(|&&other| other == k).count(), Reverse(k)))?;
                (own <= 2).then_some((at, commonest))
            })
            .collect();
        if changed.is_empty() {
            break;
        }
        for (at, thread) in changed {
            given[at] = thread;
        }
    }
    given
}

/// Takes away the ground: the thread most of the picture's edge is,
/// where it's joined to the edge. (The same color shut inside a shape
/// is part of the picture.)
fn without_ground(squares: &Squares, given: &mut [u8], threads: usize) {
    let edge: Vec<usize> = (0..given.len()).filter(|&at| squares.on_the_edge(at)).collect();
    let mut counts = vec![0usize; threads];
    for &at in &edge {
        if let Some(count) = counts.get_mut(usize::from(given[at])) {
            *count += 1;
        }
    }
    let Some((ground, &count)) = counts.iter().enumerate().max_by_key(|(_, count)| **count) else {
        return;
    };
    if count * 2 < edge.len() {
        return;
    }
    let mut seen = vec![false; given.len()];
    for at in edge {
        if !seen[at] && usize::from(given[at]) == ground {
            for at in joined(squares, given, at, &mut seen) {
                given[at] = NONE;
            }
        }
    }
}

/// Where the line through `a` and `b` meets the line through `c` and
/// `d`. None, of lines that run the same way.
fn crossing(a: Point, b: Point, c: Point, d: Point) -> Option<Point> {
    let (along, other) = (b - a, d - c);
    let across = along.cross(other);
    (across.abs() > 1e-9).then(|| a + along * ((c - a).cross(other) / across))
}

/// A closed line of points a square apart, drawn in curves: its corners
/// kept, and the steps the squares made of it smoothed away.
fn drawn(ring: &[Point], square: f64) -> Option<Subpath> {
    // Where it turns sharply is seen from three squares off either way
    // (nearer, every step would be a corner).
    const REACH: usize = 3;
    let mut round = ring.to_vec();
    round.push(ring[0]);
    let mut points = polyline::resample(&round, square);
    points.pop();
    let n = points.len();
    let fit = Fit {
        tolerance: (0.4 * square).max(0.08),
        corner: None,
    };
    if n < 6 * REACH {
        return fit.line(&points, true);
    }
    let eased = |points: &[Point], fixed: &[bool]| -> Vec<Point> {
        (0..n)
            .map(|i| {
                if fixed[i] {
                    points[i]
                } else {
                    (points[(i + n - 1) % n] + points[i] * 2.0 + points[(i + 1) % n]) * 0.25
                }
            })
            .collect()
    };
    let none = vec![false; n];
    let smooth = eased(&eased(&points, &none), &none);
    let turn = |i: usize| {
        let (before, after) = (
            smooth[i] - smooth[(i + n - REACH) % n],
            smooth[(i + REACH) % n] - smooth[i],
        );
        before.cross(after).atan2(before.dot(after)).to_degrees().abs()
    };
    let turns: Vec<f64> = (0..n).map(turn).collect();
    let sharp: Vec<bool> = (0..n)
        .map(|i| {
            turns[i] >= 50.0 && (1..=REACH).all(|k| turns[i] > turns[(i + n - k) % n] && turns[i] >= turns[(i + k) % n])
        })
        .collect();
    // (Where it turns and turns again, it's a ragged edge and not a
    // corner: smoothed, like the steps.)
    let corner: Vec<bool> = (0..n)
        .map(|i| sharp[i] && (1..=2 * REACH).all(|k| !sharp[(i + n - k) % n] && !sharp[(i + k) % n]))
        .collect();
    let mut points = eased(&eased(&points, &corner), &corner);
    let corners: Vec<usize> = (0..n).filter(|&i| corner[i]).collect();
    // A corner is where the lines either side of it meet: the squares
    // cut it off short.
    for &i in &corners {
        let at = |by: isize| (i as isize + by).rem_euclid(n as isize) as usize;
        let (r, far) = (REACH as isize, 2 * REACH as isize);
        let meet = crossing(smooth[at(-far)], smooth[at(-r)], smooth[at(far)], smooth[at(r)]);
        let Some(meet) = meet.filter(|meet| meet.distance(points[i]) <= 0.75 * square) else {
            continue;
        };
        points[i] = meet;
        for k in 1..r {
            let along = k as f64 / r as f64;
            points[at(-k)] = meet.lerp(smooth[at(-r)], along);
            points[at(k)] = meet.lerp(smooth[at(r)], along);
        }
    }
    let Some(&first) = corners.first() else {
        return fit.line(&points, true);
    };
    // From each corner to the next, a smooth line.
    let mut whole = Subpath::new(points[first]);
    for (k, &from) in corners.iter().enumerate() {
        let to = corners.get(k + 1).copied().unwrap_or(first + n);
        let stretch: Vec<Point> = (from..=to).map(|i| points[i % n]).collect();
        whole.segments.extend(fit.line(&stretch, false)?.segments);
    }
    whole.closed = true;
    Some(whole)
}

/// The shapes a picture is sewn as: an object to fill for each of its
/// colors, the largest first. `place` is where the picture lies: what
/// takes it as a square of one by one (its top left at nothing) to the
/// page. None, of a picture with nothing in it, or laid nowhere.
pub fn trace(picture: &Raster, place: Transform, how: &Trace) -> Vec<Object> {
    let (across, down) = (
        place.apply_vector(pt(1.0, 0.0)).length(),
        place.apply_vector(pt(0.0, 1.0)).length(),
    );
    if !(across.is_finite() && down.is_finite() && across > 1e-6 && down > 1e-6) {
        return Vec::new();
    }
    let most = |pixels: u32| MOST_SQUARES.min(pixels as usize);
    let wide = ((across / SQUARE).round() as usize).clamp(1, most(picture.width()));
    let tall = ((down / SQUARE).round() as usize).clamp(1, most(picture.height()));
    // (How far across a square is, on the page.)
    let square = ((across / wide as f64) * (down / tall as f64)).sqrt();
    let squares = Squares::of(picture, wide, tall);
    let threads = threads(&squares, how.threads.clamp(2, 16));
    if threads.is_empty() {
        return Vec::new();
    }
    let least = (how.smallest.max(0.0) / (square * square)).ceil().max(1.0) as usize;
    let mut given = given(&squares, &threads, least, square < THIN);
    if !how.ground {
        without_ground(&squares, &mut given, threads.len());
    }
    // Each thread's squares as an area on the page.
    let on_page = |p: Point| place.apply(pt((p.x + 0.5) / wide as f64, (p.y + 0.5) / tall as f64));
    let mut areas: Vec<(usize, Area, usize)> = (0..threads.len())
        .filter_map(|k| {
            let ink: Vec<f32> = given
                .iter()
                .map(|&g| if usize::from(g) == k { 1.0 } else { 0.0 })
                .collect();
            let count = ink.iter().filter(|&&v| v > 0.5).count();
            let rings: Vec<Vec<Point>> = (edges(&ink, wide, tall).into_iter())
                .map(|ring| ring.into_iter().map(on_page).collect())
                .collect();
            let area = Area::from_rings(&rings, FillRule::EvenOdd);
            (!area.is_empty()).then_some((k, area, count))
        })
        .collect();
    // The largest sewn first; each run a little way under those over it.
    areas.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    let mut over = Area::empty();
    let mut objects: Vec<Object> = Vec::new();
    for (k, own, _) in areas.into_iter().rev() {
        let area = if how.overlap > 0.0 && !over.is_empty() {
            own.union(&own.offset(how.overlap).intersection(&over))
        } else {
            own.clone()
        };
        over = over.union(&own);
        let path = Path {
            // (A fleck where three areas meet is nothing to sew, nor a
            // hole to leave.)
            subpaths: (area.rings())
                .filter(|ring| polyline::signed_area(ring).abs() >= FLECK)
                .filter_map(|ring| drawn(ring, square))
                .collect(),
        };
        if path.subpaths.is_empty() {
            continue;
        }
        let mut object = Object::new(path, Stitch::Fill(FillStitch::default()), Color::from_lab(threads[k]));
        object.fill_rule = FillRule::EvenOdd;
        objects.push(object);
    }
    objects.reverse();
    objects
}

impl Design {
    /// Makes shapes to sew of a picture laid on the page (see
    /// [`trace`]): added over everything, where the picture lies, as
    /// one group named as the picture is. The picture stays where it
    /// was. The new objects' ids: none, where it has nothing to sew.
    pub fn trace_reference(&mut self, id: ReferenceId, how: &Trace) -> Result<Vec<ObjectId>, RasterError> {
        let Some(reference) = self.reference(id) else {
            return Ok(Vec::new());
        };
        let place = reference.place;
        let Some(image) = self.image(reference.image) else {
            return Ok(Vec::new());
        };
        let name = image.name.clone();
        let picture = Raster::decode(image.data())?;
        let ids: Vec<ObjectId> = (trace(&picture, place, how).into_iter())
            .map(|object| self.add(object.named(name.clone())))
            .collect();
        if ids.len() > 1 {
            self.group(&ids, name);
        }
        Ok(ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Rect;

    const WHITE: [f64; 3] = [255.0, 255.0, 255.0];
    const RED: [f64; 3] = [200.0, 30.0, 40.0];
    const BLUE: [f64; 3] = [20.0, 60.0, 160.0];
    const DARK: [f64; 3] = [20.0, 20.0, 20.0];

    /// A picture 300 by 200 drawn by `at` (which gives a color for a
    /// place, or None for nothing there), its edges softened as a
    /// drawing program's are.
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

    /// A red disc with a blue square over part of it, a hairline, and a
    /// speck: on `ground`.
    fn badge(ground: Option<[f64; 3]>) -> Raster {
        painted(move |x, y| {
            if (150.0..230.0).contains(&x) && (80.0..160.0).contains(&y) {
                Some(BLUE)
            } else if (x - 110.0).hypot(y - 100.0) <= 70.0 {
                Some(RED)
            } else if ((y - 20.0).abs() <= 0.6 && (220.0..290.0).contains(&x)) || (x - 270.0).hypot(y - 170.0) <= 3.0 {
                Some(DARK)
            } else {
                ground
            }
        })
    }

    /// Laid 60 mm wide (a pixel a fifth of a millimetre), its middle at
    /// the page's.
    fn laid() -> Transform {
        Transform::translate(pt(-30.0, -20.0)).then_first(Transform::scale(60.0, 40.0))
    }

    fn near(color: Color, want: [f64; 3]) -> bool {
        apart(
            color.lab(),
            Color::rgb(want[0] as u8, want[1] as u8, want[2] as u8).lab(),
        ) < 4.0
    }

    fn area_of(object: &Object) -> Area {
        Area::from_path(&object.path, object.fill_rule, 0.02)
    }

    #[test]
    fn a_picture_s_colors_are_areas_to_fill_the_largest_first() {
        let found = trace(&badge(Some(WHITE)), laid(), &Trace::default());
        // The disc, then the square over it: not the white it's on, the
        // hairline or the speck.
        assert_eq!(
            found.len(),
            2,
            "{:?}",
            found.iter().map(|o| o.thread).collect::<Vec<_>>()
        );
        let (disc, square) = (&found[0], &found[1]);
        assert!(
            near(disc.thread, RED) && near(square.thread, BLUE),
            "{:?} {:?}",
            disc.thread,
            square.thread
        );
        assert!(found.iter().all(|o| matches!(o.stitch, Stitch::Fill(_))));
        // Where they were drawn, to a tenth of a millimetre.
        let within = |b: Rect, want: Rect| (b.min - want.min).length() < 0.15 && (b.max - want.max).length() < 0.15;
        let b = square.path.tight_bounds();
        assert!(within(b, Rect::new(pt(0.0, -4.0), pt(16.0, 12.0))), "{b:?}");
        let b = disc.path.tight_bounds();
        assert!(
            (b.min - pt(-22.0, -14.0)).length() < 0.15 && (b.max.y - 14.0).abs() < 0.15,
            "{b:?}"
        );
        // The square is its four corners and four sides, not a line of
        // steps.
        assert!(
            square.path.subpaths.len() == 1 && square.path.subpaths[0].segments.len() <= 6,
            "{:?}",
            square.path
        );
        assert!((area_of(square).area() - 256.0).abs() < 3.0);
        assert!(
            disc.path.subpaths[0].segments.len() <= 24,
            "{}",
            disc.path.subpaths[0].segments.len()
        );
        // The disc runs a little way under the square along the edges
        // they share (some 21 mm of them), and no further.
        let under = area_of(disc).intersection(&area_of(square));
        assert!((5.0..7.5).contains(&under.area()), "{}", under.area());
        assert!(under.intersection(&area_of(square).offset(-0.45)).is_empty());
    }

    #[test]
    fn the_ground_is_sewn_only_when_asked_and_nothing_is_never_sewn() {
        let with = Trace {
            ground: true,
            ..Trace::default()
        };
        let found = trace(&badge(Some(WHITE)), laid(), &with);
        assert_eq!(found.len(), 3);
        // The largest first: the ground, with the shapes run under.
        assert!(near(found[0].thread, WHITE) && near(found[1].thread, RED));
        assert!((area_of(&found[0]).bounds().width() - 60.0).abs() < 0.2);
        // On nothing, there's no ground to take away or to sew.
        for how in [Trace::default(), with] {
            let found = trace(&badge(None), laid(), &how);
            assert_eq!(found.len(), 2);
            assert!(near(found[0].thread, RED) && near(found[1].thread, BLUE));
        }
        // And a picture of nothing is no shapes.
        assert!(trace(&painted(|_, _| None), laid(), &Trace::default()).is_empty());
        assert!(trace(&badge(None), Transform::scale(0.0, 0.0), &Trace::default()).is_empty());
    }

    #[test]
    fn a_light_gray_is_a_thread_of_its_own_not_white() {
        // A gray disc on white, beside a blue square: the gray is sewn,
        // the white left as cloth.
        let on_white = |gray: f64| {
            painted(move |x, y| {
                Some(if (180.0..260.0).contains(&x) && (60.0..140.0).contains(&y) {
                    BLUE
                } else if (x - 90.0).hypot(y - 100.0) <= 50.0 {
                    [gray; 3]
                } else {
                    WHITE
                })
            })
        };
        for gray in [230.0, 238.0, 244.0] {
            let found = trace(&on_white(gray), laid(), &Trace::default());
            assert_eq!(found.len(), 2, "{gray}");
            assert!(found.iter().any(|o| near(o.thread, [gray; 3])), "{gray}");
        }
        // White, to each part: the ground's, and left as cloth.
        let found = trace(&on_white(248.0), laid(), &Trace::default());
        assert_eq!(found.len(), 1);
        assert!(near(found[0].thread, BLUE));
    }

    #[test]
    fn a_hole_stays_a_hole_and_the_ground_s_color_inside_a_shape_is_sewn() {
        // A ring: its middle is the ground's white, but shut in.
        let ring = painted(|x, y| {
            let far = (x - 150.0).hypot(y - 100.0);
            Some(if (40.0..=80.0).contains(&far) { BLUE } else { WHITE })
        });
        let found = trace(&ring, laid(), &Trace::default());
        assert_eq!(found.len(), 2);
        let (ring, middle) = (&found[0], &found[1]);
        assert!(near(ring.thread, BLUE) && near(middle.thread, WHITE));
        // The ring is filled round its hole (but for what runs under
        // the middle).
        assert_eq!((ring.path.subpaths.len(), ring.fill_rule), (2, FillRule::EvenOdd));
        let want = std::f64::consts::PI * (16.0f64.powi(2) - 8.0f64.powi(2));
        let area = area_of(ring).area();
        assert!(
            area > want && area < want + 0.4 * std::f64::consts::TAU * 8.0,
            "{area} {want}"
        );
        assert!((area_of(middle).area() - std::f64::consts::PI * 64.0).abs() < 2.0);
    }

    #[test]
    fn no_more_threads_than_asked_for_and_no_more_than_the_colors_there_are() {
        let two = Trace {
            threads: 2,
            ground: true,
            ..Trace::default()
        };
        assert_eq!(trace(&badge(Some(WHITE)), laid(), &two).len(), 2);
        let many = Trace {
            threads: 16,
            ground: true,
            ..Trace::default()
        };
        // (The blends along its soft edges aren't colors of its own.)
        assert_eq!(trace(&badge(Some(WHITE)), laid(), &many).len(), 3);
        // A speck is sewn when nothing's too small to be.
        let fine = Trace {
            smallest: 0.0,
            ..Trace::default()
        };
        assert_eq!(trace(&badge(Some(WHITE)), laid(), &fine).len(), 3);
    }

    #[test]
    fn a_reference_is_traced_where_it_lies() {
        let mut d = Design::new("traced");
        let file = crate::raster::testing::png(&badge(Some(WHITE)));
        let id = d.add_reference("badge", file, 60.0).unwrap();
        d.reference_mut(id)
            .unwrap()
            .transform(Transform::translate(pt(10.0, 5.0)));
        let ids = d.trace_reference(id, &Trace::default()).unwrap();
        assert_eq!((ids.len(), d.objects.len(), d.references.len()), (2, 2, 1));
        let square = d.object(ids[1]).unwrap();
        let b = square.path.tight_bounds();
        assert!(
            (b.min - pt(10.0, 1.0)).length() < 0.15 && (b.max - pt(26.0, 17.0)).length() < 0.15,
            "{b:?}"
        );
        // One group, named as the picture is.
        let group = square.group.and_then(|g| d.group_info(g)).unwrap();
        assert_eq!((group.name.as_str(), square.name.as_str()), ("badge", "badge"));
        assert_eq!(d.object(ids[0]).unwrap().group, square.group);
        assert!(
            d.trace_reference(ReferenceId(99), &Trace::default())
                .unwrap()
                .is_empty()
        );
    }
}
