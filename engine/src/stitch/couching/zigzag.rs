//! Yarn laid back and forth over a shape in straight rows.
//!
//! The rows are spread evenly across the shape, no more than a row's
//! gap apart, each cut to the stretches of it inside the shape and
//! stopped half a gap short of the outline at both ends. Where the
//! shape makes rows part or meet (a letter's legs, the two sides of a
//! hole) the stretches fall into parts, each a run of stretches one
//! under another; a part is laid back and forth from one of its four
//! corners, and the parts are taken in the order, and each from the
//! corner, that has the least yarn laid between them. Each piece of
//! the shape that stands apart is laid by itself.

use super::ways::{Chain, Ways};
use crate::geom::{Area, Point, Transform, polyline, pt};
use crate::model::YarnCorner;

/// The shortest stretch of a row that's laid, in rows' gaps.
pub(super) const LEAST_ROW: f64 = 0.25;
/// With no more parts than this, every order of them is weighed; with
/// more, the nearest is taken each time.
const WEIGHED: usize = 12;
/// What it counts for to have no way from one part to the next: more
/// than any way is long.
const NO_WAY: f64 = 1e9;

/// A stretch of a row inside the shape: the row it's on, and where it
/// begins and ends along it, left to right.
#[derive(Clone, Copy, Debug)]
struct Stretch {
    row: usize,
    left: f64,
    right: f64,
}

/// One piece of the shape with its rows: the stretches in parts, each
/// a run of stretches one under another, top to bottom.
struct Island {
    parts: Vec<Vec<Stretch>>,
    ways: Ways<'static>,
}

/// Which corner of a part it's begun in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry {
    top: bool,
    left: bool,
}

const ENTRIES: [Entry; 4] = [
    Entry { top: true, left: true },
    Entry { top: true, left: false },
    Entry { top: false, left: true },
    Entry {
        top: false,
        left: false,
    },
];

fn entry(corner: YarnCorner) -> Entry {
    match corner {
        YarnCorner::TopLeft => ENTRIES[0],
        YarnCorner::TopRight => ENTRIES[1],
        YarnCorner::BottomLeft => ENTRIES[2],
        YarnCorner::BottomRight => ENTRIES[3],
    }
}

/// `all`, every other one going and those between coming back: the
/// first, third, fifth and so on, then back to the second.
fn out_and_back<T: Copy>(all: &[T]) -> Vec<T> {
    let mut order: Vec<T> = all.iter().step_by(2).copied().collect();
    order.extend(all.iter().skip(1).step_by(2).rev().copied());
    order
}

/// The stretches of each row of `piece` at the heights `rows`, in
/// parts: a stretch goes on the part whose last stretch, on the row
/// before, is the only one it lies under and has nothing else under
/// it; any other begins a part.
fn parts(piece: &Area, rows: &[f64], gap: f64) -> Vec<Vec<Stretch>> {
    let mut parts: Vec<Vec<Stretch>> = Vec::new();
    // The parts that reached the row before, by where they are in `parts`.
    let mut open: Vec<usize> = Vec::new();
    for (row, &height) in rows.iter().enumerate() {
        let stretches: Vec<Stretch> = (piece.spans_at(height).into_iter())
            .map(|(from, to)| Stretch {
                row,
                left: from + gap / 2.0,
                right: to - gap / 2.0,
            })
            .filter(|stretch| stretch.right - stretch.left >= gap * LEAST_ROW)
            .collect();
        let under = |over: &Stretch, stretch: &Stretch| over.left < stretch.right && stretch.left < over.right;
        let last = |part: usize| parts[part][parts[part].len() - 1];
        let onto: Vec<Option<usize>> = (stretches.iter())
            .map(|stretch| {
                let over: Vec<usize> = (open.iter().copied())
                    .filter(|&part| under(&last(part), stretch))
                    .collect();
                match over[..] {
                    [only] if stretches.iter().filter(|other| under(&last(only), other)).count() == 1 => Some(only),
                    _ => None,
                }
            })
            .collect();
        open.clear();
        for (stretch, onto) in stretches.into_iter().zip(onto) {
            match onto {
                Some(part) => {
                    parts[part].push(stretch);
                    open.push(part);
                }
                None => {
                    parts.push(vec![stretch]);
                    open.push(parts.len() - 1);
                }
            }
        }
    }
    parts
}

/// The rows of a part in the order they're laid from the corner it's
/// begun in, each from the end nearer where the one before ended:
/// where each begins and ends.
fn laid_from(part: &[Stretch], rows: &[f64], entry: Entry, back: bool) -> Vec<(Point, Point)> {
    let mut order: Vec<Stretch> = part.to_vec();
    if !entry.top {
        order.reverse();
    }
    if back {
        order = out_and_back(&order);
    }
    let mut here: Option<Point> = None;
    (order.into_iter())
        .map(|stretch| {
            let (left, right) = (
                pt(stretch.left, rows[stretch.row]),
                pt(stretch.right, rows[stretch.row]),
            );
            let from_left = match here {
                None => entry.left,
                Some(here) => here.distance(left) <= here.distance(right),
            };
            let row = if from_left { (left, right) } else { (right, left) };
            here = Some(row.1);
            row
        })
        .collect()
}

impl Island {
    /// Where the yarn enters and leaves part `part` begun in corner
    /// `corner` (one of [`ENTRIES`], by its place there).
    fn ends(&self, rows: &[f64], part: usize, corner: usize, back: bool) -> (Point, Point) {
        let laid = laid_from(&self.parts[part], rows, ENTRIES[corner], back);
        (laid[0].0, laid[laid.len() - 1].1)
    }

    /// The order its parts are laid in and the corner each is begun
    /// in, the first being `first` from corner `corner`: the one with
    /// the least yarn between parts (and, coming `back`, home again).
    fn order(&self, rows: &[f64], first: usize, corner: usize, back: bool) -> Vec<(usize, usize)> {
        let count = self.parts.len();
        let ends: Vec<[(Point, Point); 4]> = (0..count)
            .map(|part| [0, 1, 2, 3].map(|corner| self.ends(rows, part, corner, back)))
            .collect();
        let between = |from: (usize, usize), to: (usize, usize)| {
            let (a, b) = (ends[from.0][from.1].1, ends[to.0][to.1].0);
            self.ways.long(a, b).unwrap_or(NO_WAY + a.distance(b))
        };
        if count == 1 {
            return vec![(first, corner)];
        }
        if count <= WEIGHED {
            return self.weighed(first, corner, back, &between);
        }
        // The nearest each time, by the way there: looked for in the
        // order of the straight line to each, which no way is shorter
        // than, until that alone is further than the best way found.
        let mut order = vec![(first, corner)];
        let mut taken = vec![false; count];
        taken[first] = true;
        while order.len() < count {
            let from = order[order.len() - 1];
            let here = ends[from.0][from.1].1;
            let mut next: Vec<(f64, (usize, usize))> = (0..count)
                .filter(|&part| !taken[part])
                .flat_map(|part| (0..4).map(move |corner| (part, corner)))
                .map(|to| (here.distance(ends[to.0][to.1].0), to))
                .collect();
            next.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let mut best: Option<(f64, (usize, usize))> = None;
            for (straight, to) in next {
                if best.is_some_and(|(least, _)| straight >= least) {
                    break;
                }
                let long = between(from, to);
                if best.is_none_or(|(least, _)| long < least) {
                    best = Some((long, to));
                }
            }
            let Some((_, to)) = best else { break };
            taken[to.0] = true;
            order.push(to);
        }
        order
    }

    /// [`Island::order`] with every order weighed: the least yarn to
    /// have laid each set of parts and be at the end of one of them,
    /// built up from the first part alone a part at a time.
    fn weighed(
        &self,
        first: usize,
        corner: usize,
        back: bool,
        between: &dyn Fn((usize, usize), (usize, usize)) -> f64,
    ) -> Vec<(usize, usize)> {
        let count = self.parts.len();
        let ways = count * 4;
        let apart: Vec<Vec<f64>> = (0..ways)
            .map(|from| {
                (0..ways)
                    .map(|to| {
                        if from / 4 == to / 4 {
                            0.0
                        } else {
                            between((from / 4, from % 4), (to / 4, to % 4))
                        }
                    })
                    .collect()
            })
            .collect();
        let all = (1usize << count) - 1;
        let mut least = vec![f64::INFINITY; (all + 1) * ways];
        let mut came = vec![usize::MAX; (all + 1) * ways];
        let begun = first * 4 + corner;
        least[(1 << first) * ways + begun] = 0.0;
        for set in 1..=all {
            if set & (1 << first) == 0 {
                continue;
            }
            for at in 0..ways {
                let so_far = least[set * ways + at];
                if !so_far.is_finite() {
                    continue;
                }
                for to in (0..ways).filter(|to| set & (1 << (to / 4)) == 0) {
                    let with = set | (1 << (to / 4));
                    let long = so_far + apart[at][to];
                    if long < least[with * ways + to] {
                        least[with * ways + to] = long;
                        came[with * ways + to] = at;
                    }
                }
            }
        }
        let home = |at: usize| if back { apart[at][begun] } else { 0.0 };
        let Some(mut at) = (0..ways)
            .filter(|&at| least[all * ways + at].is_finite())
            .min_by(|&a, &b| (least[all * ways + a] + home(a)).total_cmp(&(least[all * ways + b] + home(b))))
        else {
            return vec![(first, corner)];
        };
        let mut order = Vec::new();
        let mut set = all;
        loop {
            order.push((at / 4, at % 4));
            let from = came[set * ways + at];
            if from == usize::MAX {
                break;
            }
            set &= !(1 << (at / 4));
            at = from;
        }
        order.reverse();
        order
    }
}

/// Zigzag rows over `area` begun in one corner: the lines of yarn, and
/// how much of their length is rows.
fn from_corner(area: &Area, gap: f64, corner: YarnCorner, back: bool, angle: f64) -> (Vec<Vec<Point>>, f64) {
    // Turned so that the rows are level.
    let level = area.transformed(Transform::rotate(-angle));
    let bounds = level.bounds();
    if bounds.is_empty() || bounds.height() <= 1e-6 {
        return (Vec::new(), 0.0);
    }
    // No more than a gap apart, spread evenly; an even number of them
    // to come back to the side the first began on.
    let mut count = ((bounds.height() / gap - 1e-9).ceil().max(1.0)) as usize;
    if back && count % 2 == 1 {
        count += 1;
    }
    let step = bounds.height() / count as f64;
    let rows: Vec<f64> = (0..count).map(|row| bounds.min.y + step * (row as f64 + 0.5)).collect();
    let begun = entry(corner);
    let islands: Vec<Island> = (level.polygons.iter())
        .map(|piece| {
            let piece = Area {
                polygons: vec![piece.clone()],
            };
            Island {
                parts: parts(&piece, &rows, gap),
                ways: Ways::of(&piece, gap),
            }
        })
        .filter(|island| !island.parts.is_empty())
        .collect();
    // In each, the part with the corner's stretch: of its first row
    // (its last, from the bottom), the leftmost (the rightmost, from
    // the right).
    let first_part = |island: &Island| -> usize {
        (0..island.parts.len())
            .min_by(|&a, &b| {
                let key = |part: usize| {
                    let stretch = if begun.top {
                        island.parts[part][0]
                    } else {
                        island.parts[part][island.parts[part].len() - 1]
                    };
                    let down = if begun.top {
                        stretch.row as f64
                    } else {
                        -(stretch.row as f64)
                    };
                    let across = if begun.left { stretch.left } else { -stretch.right };
                    (down, across)
                };
                let (a, b) = (key(a), key(b));
                a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
            })
            .unwrap_or(0)
    };
    let corner_at = ENTRIES.iter().position(|entry| *entry == begun).unwrap_or(0);
    let starts: Vec<(usize, Point)> = (islands.iter())
        .map(|island| {
            let first = first_part(island);
            (first, island.ends(&rows, first, corner_at, back).0)
        })
        .collect();
    let mut long = 0.0;
    for island in &islands {
        for stretch in island.parts.iter().flatten() {
            long += stretch.right - stretch.left;
        }
    }
    // The piece with the corner first, then the nearest each time
    // from where the yarn is.
    let mut left: Vec<usize> = (0..islands.len()).collect();
    let mut lines: Vec<Vec<Point>> = Vec::new();
    let mut here: Option<Point> = None;
    while !left.is_empty() {
        let next = (0..left.len())
            .min_by(|&a, &b| {
                let key = |k: usize| {
                    let at = starts[left[k]].1;
                    match here {
                        Some(here) => (here.distance(at), 0.0),
                        None => {
                            let down = if begun.top { at.y } else { -at.y };
                            let across = if begun.left { at.x } else { -at.x };
                            (down, across)
                        }
                    }
                };
                let (a, b) = (key(a), key(b));
                a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
            })
            .unwrap_or(0);
        let which = left.remove(next);
        let island = &islands[which];
        let mut chain = Chain::new(&island.ways, back);
        for (part, corner) in island.order(&rows, starts[which].0, corner_at, back) {
            for (from, to) in laid_from(&island.parts[part], &rows, ENTRIES[corner], back) {
                chain.along(&[from, to]);
            }
        }
        here = chain.here().or(here);
        lines.extend(chain.done());
    }
    let back_again = Transform::rotate(angle);
    let lines = (lines.into_iter())
        .map(|line| {
            let mut turned: Vec<Point> = line.iter().map(|&p| back_again.apply(p)).collect();
            // (Home is the very point it began at, turned or not.)
            if back && line.len() >= 2 && line[0] == line[line.len() - 1] {
                let last = turned.len() - 1;
                turned[last] = turned[0];
            }
            turned
        })
        .collect();
    (lines, long)
}

/// Lines of yarn that fill `area` in zigzag rows `gap` apart at
/// `angle`, radians clockwise from level, begun in `corner` (of the
/// rows turned level: the top its first row, the left that row's left
/// end) and ended at the far side from the first row, or (`back`)
/// every other row going and those between coming back, on the point
/// it began at. With no corner asked for, the one of the four that
/// makes the fewest lines of yarn and, of those, lays the least yarn
/// that isn't rows.
pub(super) fn zigzag(area: &Area, gap: f64, corner: Option<YarnCorner>, back: bool, angle: f64) -> Vec<Vec<Point>> {
    if let Some(corner) = corner {
        return from_corner(area, gap, corner, back, angle).0;
    }
    let mut best: Option<(usize, f64, Vec<Vec<Point>>)> = None;
    for corner in YarnCorner::ALL {
        let (lines, rows) = from_corner(area, gap, corner, back, angle);
        let all: f64 = lines.iter().map(|line| polyline::length(line)).sum();
        let other = (all - rows).max(0.0);
        if best
            .as_ref()
            .is_none_or(|(fewest, least, _)| lines.len() < *fewest || (lines.len() == *fewest && other < *least - 1e-9))
        {
            best = Some((lines.len(), other, lines));
        }
    }
    best.map(|(_, _, lines)| lines).unwrap_or_default()
}
