//! The edges of what's painted in a grid of places: the closed lines
//! round it, and round the holes in it.

use crate::geom::{Point, pt};
use std::collections::{HashMap, HashSet};

/// The closed lines along which `ink` (so much paint at each place of
/// a grid `width` by `height`) is half there: places in the grid, a
/// place's middle at its number across and down. Lines of fewer than
/// eight points are passed over.
pub(crate) fn edges(ink: &[f32], width: usize, height: usize) -> Vec<Vec<Point>> {
    let (w, h) = (width as i32, height as i32);
    // (The grid has a rim of nothing round it: what's painted to the
    // edge is closed there.)
    let value = |x: i32, y: i32| -> f32 {
        if x < 0 || y < 0 || x >= w || y >= h {
            0.5
        } else {
            0.5 - ink[y as usize * width + x as usize]
        }
    };
    // A crossing of the edge with a line of the grid: across from
    // (x, y), or down from it.
    type Crossing = (i32, i32, bool);
    let place = |(x, y, down): Crossing| -> Point {
        let a = value(x, y);
        let b = if down { value(x, y + 1) } else { value(x + 1, y) };
        let t = f64::from(a / (a - b));
        if down {
            pt(f64::from(x), f64::from(y) + t)
        } else {
            pt(f64::from(x) + t, f64::from(y))
        }
    };
    let mut joined: HashMap<Crossing, Vec<Crossing>> = HashMap::new();
    let mut order: Vec<Crossing> = Vec::new();
    let mut join = |a: Crossing, b: Crossing| {
        for (from, to) in [(a, b), (b, a)] {
            let ends = joined.entry(from).or_default();
            if ends.is_empty() {
                order.push(from);
            }
            ends.push(to);
        }
    };
    for y in -1..h {
        for x in -1..w {
            let (a, b, c, d) = (
                value(x, y) < 0.0,
                value(x + 1, y) < 0.0,
                value(x + 1, y + 1) < 0.0,
                value(x, y + 1) < 0.0,
            );
            if a == b && b == c && c == d {
                continue;
            }
            let (top, right, bottom, left) = ((x, y, false), (x + 1, y, true), (x, y + 1, false), (x, y, true));
            let crossed: Vec<Crossing> = [(a != b, top), (b != c, right), (c != d, bottom), (d != a, left)]
                .into_iter()
                .filter_map(|(is, crossing)| is.then_some(crossing))
                .collect();
            if crossed.len() == 2 {
                join(crossed[0], crossed[1]);
            } else if crossed.len() == 4 {
                // Two corners painted, across from each other: joined
                // through the middle, or not, as the middle is.
                let middle = (value(x, y) + value(x + 1, y) + value(x + 1, y + 1) + value(x, y + 1)) / 4.0 < 0.0;
                if a == middle {
                    join(top, right);
                    join(bottom, left);
                } else {
                    join(top, left);
                    join(right, bottom);
                }
            }
        }
    }
    let mut loops = Vec::new();
    let mut seen: HashSet<Crossing> = HashSet::new();
    for start in order {
        if seen.contains(&start) {
            continue;
        }
        let mut line = Vec::new();
        let (mut before, mut here): (Option<Crossing>, Crossing) = (None, start);
        while seen.insert(here) {
            line.push(place(here));
            let next = joined[&here]
                .iter()
                .copied()
                .find(|&next| Some(next) != before && !seen.contains(&next));
            let Some(next) = next else { break };
            (before, here) = (Some(here), next);
        }
        if line.len() >= 8 {
            loops.push(line);
        }
    }
    loops
}
