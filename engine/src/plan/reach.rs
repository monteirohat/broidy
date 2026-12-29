//! A line begun at the start point and ended at the end point of its
//! object (since 0.4.1), where the kind of stitch is sewn along lines
//! of its own: a running stitch, a blanket stitch, a meander, a
//! border, motifs (in rows or along a line), a sashiko, and cross
//! stitch, whose lines are the legs of its crosses.
//!
//! The needle gets to the point over the line's own stitches, and by
//! no stitch across the object from where the line would begin or end
//! by itself. A closed line is begun at the place on it nearest the
//! point, goes round and ends there; told where to start and where to
//! end, it goes round from the one and then on along itself to the
//! other, by the shorter way. An open line is sewn whole, from the end
//! that takes less of this, and before it the needle comes from the
//! start point along the line to that end, and after it goes back along
//! the line to the end point. What's sewn before a line is under it,
//! and what's sewn after it lies on it, in its own holes. A point no
//! further along the line from where it begins, or ends, than a hop
//! ([`HOP`]) is taken for that end: nothing's sewn twice for it.
//!
//! "Along the line" is over the stitches the piece has, whatever they
//! are: each needle point is a place, each stitch a way between two,
//! and the way taken is the shortest there is over them (a blanket
//! stitch's goes along its edge and up no prong, a bean stitch's over
//! each stitch once, a letter's along its strokes). Cross stitch is
//! begun and ended at a corner of a cross and never part way along a
//! leg, and the needle goes from leg to leg over the crosses: every
//! stitch it makes on the way is a leg sewn again. The corner is the
//! one that takes least sewing to get to, of those no further from the
//! point than the nearest is and a cross's width more.

use super::HOP;
use crate::geom::{Point, distance_to_segment, polyline};
use crate::model::Stitch;
use crate::model::defaults::CROSS_CELL;
use crate::stitch::{Ends, Piece};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// Where on its lines a kind of stitch can begin and end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Reach {
    /// At the place on a line nearest the point: the stitch there is
    /// sewn in two, with a needle point between them.
    Place,
    /// At a needle point there is, one of those nearest the point: no
    /// stitch is sewn in two (a cross's leg is whole). `within`: how
    /// much further from the point than the nearest of them one may
    /// be, mm: a cross's width, since the legs of crosses lead from a
    /// corner to every other corner only, and the corner beside the
    /// nearest is one they do lead to.
    Corner { within: f64 },
}

/// A place nearer a needle point than this, mm, is that needle point:
/// no stitch is made shorter than the shortest a design keeps as it
/// comes (see [`crate::model::Settings::min_stitch`]).
const SNAP: f64 = 0.4;
/// One way is taken for another only where it's shorter by more than
/// this, mm: of two as long, the first found, on every computer.
const MARGIN: f64 = 1e-6;

/// How the lines of a kind of stitch reach a point. None, of a kind
/// that isn't sewn along lines it can go back over.
pub(super) fn of(stitch: &Stitch) -> Option<Reach> {
    match stitch {
        Stitch::Run(_) | Stitch::Blanket(_) | Stitch::Meander(_) => Some(Reach::Place),
        // (A border, motifs and a sashiko: running stitches too, that
        // go over their own holes anyway or may. Not a Flow Run, whose
        // strokes are lengths of thread of their own that end at the
        // shape's edge: the one that ends nearest the point is sewn
        // first, or last, and ends there.)
        Stitch::Border(_) | Stitch::Motif(_) | Stitch::Sashiko(_) => Some(Reach::Place),
        Stitch::Cross(cross) => Some(Reach::Corner {
            within: cross.cell.unwrap_or(CROSS_CELL).max(1.0),
        }),
        _ => None,
    }
}

/// The piece whose stitches come nearest `at`, of those that `may` be
/// chosen: the first of them, of several as near.
pub(super) fn nearest(pieces: &[Piece], at: Point, may: &[bool]) -> usize {
    let mut best: Option<(f64, usize)> = None;
    for (i, piece) in pieces.iter().enumerate() {
        if !may.get(i).copied().unwrap_or(true) {
            continue;
        }
        let far = polyline::nearest(&piece.points, at).map_or(f64::INFINITY, |near| near.distance);
        if best.is_none_or(|(least, _)| far < least - MARGIN) {
            best = Some((far, i));
        }
    }
    best.map_or_else(|| may.iter().position(|may| *may).unwrap_or(0), |(_, i)| i)
}

/// A piece's needle points as it's sewn to begin at `start` and to end
/// at `end`, each where it's said (see the module).
pub(super) fn sewn(piece: &Piece, how: Reach, start: Option<Point>, end: Option<Point>) -> Vec<Point> {
    let points = &piece.points;
    if points.len() < 2 {
        return points.clone();
    }
    match &piece.ends {
        Ends::Ring => {
            let Some(first) = start.or(end) else {
                return points.clone();
            };
            let mut round = begun_at(points, first, how);
            if let (Some(_), Some(end)) = (start, end) {
                let on = back_to(&round, end, how);
                if gone_over(round[round.len() - 1], &on) > HOP {
                    round.extend(on);
                }
            }
            round
        }
        Ends::Reversible | Ends::Fixed => {
            let mut ways = vec![points.clone()];
            if piece.ends == Ends::Reversible {
                ways.push(points.iter().rev().copied().collect());
            }
            let mut best: Option<(f64, Vec<Point>)> = None;
            for way in ways {
                let (first, last) = (way[0], way[way.len() - 1]);
                let mut lead = start.map_or_else(Vec::new, |start| out_from(&way, start, how));
                let mut back = end.map_or_else(Vec::new, |end| back_to(&way, end, how));
                // (The lead goes to the first needle point: it's
                // measured from there, as the way back is from the last.)
                let led: Vec<Point> = lead.iter().rev().copied().collect();
                let (before, after) = (gone_over(first, &led), gone_over(last, &back));
                if before <= HOP {
                    lead.clear();
                }
                if after <= HOP {
                    back.clear();
                }
                let more = before + after;
                let mut all = lead;
                all.extend(&way);
                all.extend(back);
                if best.as_ref().is_none_or(|(least, _)| more < least - MARGIN) {
                    best = Some((more, all));
                }
            }
            best.map_or_else(|| points.clone(), |(_, all)| all)
        }
        Ends::Flipped(_) => points.clone(),
    }
}

/// How long the way from `from` through `way` is, mm.
fn gone_over(from: Point, way: &[Point]) -> f64 {
    let mut at = from;
    let mut long = 0.0;
    for next in way {
        long += at.distance(*next);
        at = *next;
    }
    long
}

/// The stitches of a piece as places and the ways between them.
struct Net {
    /// Which place each needle point is.
    of: Vec<usize>,
    places: Vec<Point>,
    /// From each place, the places a stitch away, and how far.
    next: Vec<Vec<(usize, f64)>>,
}

impl Net {
    fn new(points: &[Point]) -> Net {
        let mut found: HashMap<(u64, u64), usize> = HashMap::new();
        let mut net = Net {
            of: Vec::with_capacity(points.len()),
            places: Vec::new(),
            next: Vec::new(),
        };
        for point in points {
            // (Nothing and less than nothing are one place.)
            let key = ((point.x + 0.0).to_bits(), (point.y + 0.0).to_bits());
            let place = *found.entry(key).or_insert_with(|| {
                net.places.push(*point);
                net.next.push(Vec::new());
                net.places.len() - 1
            });
            if let Some(&before) = net.of.last()
                && before != place
                && !net.next[before].iter().any(|(other, _)| *other == place)
            {
                let far = net.places[before].distance(net.places[place]);
                net.next[before].push((place, far));
                net.next[place].push((before, far));
            }
            net.of.push(place);
        }
        net
    }

    /// How far each place is from `from` over the stitches, and the
    /// place it's come to from on the shortest way there.
    fn ways(&self, from: usize) -> (Vec<f64>, Vec<usize>) {
        let mut far = vec![f64::INFINITY; self.places.len()];
        let mut by = vec![usize::MAX; self.places.len()];
        far[from] = 0.0;
        // (Lengths are never less than nothing: as bits, they're in order.)
        let mut open = BinaryHeap::from([Reverse((0u64, from))]);
        while let Some(Reverse((bits, place))) = open.pop() {
            let so_far = f64::from_bits(bits);
            if so_far > far[place] {
                continue;
            }
            for &(next, step) in &self.next[place] {
                let there = so_far + step;
                if there < far[next] - MARGIN {
                    far[next] = there;
                    by[next] = place;
                    open.push(Reverse((there.to_bits(), next)));
                }
            }
        }
        (far, by)
    }
}

/// The way over a piece's own stitches from its last needle point to
/// the place on them nearest `to`: the needle points after the last,
/// in order. None, where it ends there already.
fn back_to(points: &[Point], to: Point, how: Reach) -> Vec<Point> {
    if points.len() < 2 {
        return Vec::new();
    }
    let net = Net::new(points);
    let from = net.of[points.len() - 1];
    let (far, by) = net.ways(from);
    // The place to get to, and a needle point more beyond it.
    let (target, beyond): (usize, Option<Point>) = match how {
        Reach::Place => {
            let mut nearest: Option<(f64, usize, Point)> = None;
            for (i, two) in points.windows(2).enumerate() {
                if net.of[i] == net.of[i + 1] {
                    continue;
                }
                let (off, share) = distance_to_segment(to, two[0], two[1]);
                if nearest.is_none_or(|(least, ..)| off < least - MARGIN) {
                    nearest = Some((off, i, two[0].lerp(two[1], share)));
                }
            }
            let Some((_, i, place)) = nearest else {
                return Vec::new();
            };
            let (a, b) = (net.of[i], net.of[i + 1]);
            let (to_a, to_b) = (place.distance(points[i]), place.distance(points[i + 1]));
            if to_a <= SNAP && to_a <= to_b {
                (a, None)
            } else if to_b <= SNAP {
                (b, None)
            } else if far[b] + to_b < far[a] + to_a - MARGIN {
                (b, Some(place))
            } else {
                (a, Some(place))
            }
        }
        Reach::Corner { within } => {
            // Of the needle points no further from the place than the
            // nearest is and `within` more, the one that takes least
            // going over to get to.
            let off = |place: usize| net.places[place].distance(to);
            let nearest = (0..net.places.len()).map(off).fold(f64::INFINITY, f64::min);
            let within = nearest + within + MARGIN;
            let mut best: Option<(f64, usize)> = None;
            for place in (0..net.places.len()).filter(|place| off(*place) <= within && far[*place].is_finite()) {
                if best.is_none_or(|(least, _)| far[place] < least - MARGIN) {
                    best = Some((far[place], place));
                }
            }
            let Some((_, place)) = best else {
                return Vec::new();
            };
            (place, None)
        }
    };
    let mut way: Vec<Point> = beyond.into_iter().collect();
    let mut place = target;
    while place != from && by[place] != usize::MAX {
        way.push(net.places[place]);
        place = by[place];
    }
    way.reverse();
    way
}

/// The way over a piece's own stitches to its first needle point from
/// the place on them nearest `from`: the needle points before the
/// first, in order.
fn out_from(points: &[Point], from: Point, how: Reach) -> Vec<Point> {
    let turned: Vec<Point> = points.iter().rev().copied().collect();
    let mut way = back_to(&turned, from, how);
    way.reverse();
    way
}

/// A closed line (its first needle point again at its end) begun at
/// the place on it nearest `at`, and ended there.
fn begun_at(ring: &[Point], at: Point, how: Reach) -> Vec<Point> {
    let open = &ring[..ring.len() - 1];
    if open.len() < 2 {
        return ring.to_vec();
    }
    let corner = |k: usize| {
        let mut round = polyline::rotate_ring(open, k);
        round.push(round[0]);
        round
    };
    // (The first of several as near.)
    let mut nearest: Option<(f64, usize, Point)> = None;
    for k in 0..open.len() {
        let (from, to) = (open[k], open[(k + 1) % open.len()]);
        let (off, share) = match how {
            Reach::Place => distance_to_segment(at, from, to),
            Reach::Corner { .. } => (from.distance(at), 0.0),
        };
        if nearest.is_none_or(|(least, ..)| off < least - MARGIN) {
            nearest = Some((off, k, from.lerp(to, share)));
        }
    }
    let Some((_, k, place)) = nearest else {
        return ring.to_vec();
    };
    let after = (k + 1) % open.len();
    let (to_before, to_after) = (place.distance(open[k]), place.distance(open[after]));
    if to_before <= SNAP && to_before <= to_after {
        corner(k)
    } else if to_after <= SNAP {
        corner(after)
    } else {
        let mut round = vec![place];
        round.extend(polyline::rotate_ring(open, after));
        round.push(place);
        round
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;
    use crate::stitch::running;

    fn line() -> Vec<Point> {
        (0..=10).map(|k| pt(f64::from(k) * 2.0, 0.0)).collect()
    }

    #[test]
    fn the_way_back_is_over_the_lines_own_stitches() {
        // Back along a line of stitches 2 mm long to 7 mm along it: its
        // needle points on the way, and the place itself.
        let way = back_to(&line(), pt(7.0, 3.0), Reach::Place);
        let places: Vec<f64> = way.iter().map(|at| at.x).collect();
        assert_eq!(places, [18.0, 16.0, 14.0, 12.0, 10.0, 8.0, 7.0]);
        // A place as near a needle point as makes no stitch is that one.
        let way = back_to(&line(), pt(8.3, 3.0), Reach::Place);
        assert_eq!(way.last(), Some(&pt(8.0, 0.0)));
        // Where it ends already, nothing.
        assert_eq!(back_to(&line(), pt(20.2, 1.0), Reach::Place), []);
        // A bean stitch is gone back over a stitch at a time, and a
        // line sewn there and back, which ends where it began, forward.
        let bean = running::bean(&line(), 3);
        let way = back_to(&bean, pt(7.0, 3.0), Reach::Place);
        assert_eq!(way.len(), 7);
        let there_and_back = running::passes(&line(), 2);
        let way = back_to(&there_and_back, pt(7.0, 3.0), Reach::Place);
        assert_eq!(way, [pt(2.0, 0.0), pt(4.0, 0.0), pt(6.0, 0.0), pt(7.0, 0.0)]);
        // And the way out to its first needle point is the same, turned.
        let way = out_from(&line(), pt(5.0, 3.0), Reach::Place);
        assert_eq!(way, [pt(5.0, 0.0), pt(4.0, 0.0), pt(2.0, 0.0)]);
    }

    #[test]
    fn a_ring_is_begun_where_its_asked_and_gone_on_round_by_the_shorter_way() {
        let square = [pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0), pt(0.0, 10.0), pt(0.0, 0.0)];
        let ring = Piece::top(running::run(&square, 2.5), Ends::Ring);
        let round = sewn(&ring, Reach::Place, None, Some(pt(11.0, 4.0)));
        assert_eq!((round[0], round[round.len() - 1]), (pt(10.0, 4.0), pt(10.0, 4.0)));
        assert!((polyline::length(&round) - 40.0).abs() < 1e-9);
        // From 4 mm down its right side round, and on to 4 mm along its
        // top: 10 mm more, back the way it came, and not 30 on round.
        let round = sewn(&ring, Reach::Place, Some(pt(11.0, 4.0)), Some(pt(4.0, -1.0)));
        assert_eq!((round[0], round[round.len() - 1]), (pt(10.0, 4.0), pt(4.0, 0.0)));
        assert!((polyline::length(&round) - 50.0).abs() < 1e-9);
    }

    #[test]
    fn an_open_line_is_sewn_from_the_end_that_takes_less_going_over() {
        let piece = Piece::top(line(), Ends::Reversible);
        // To end 7 mm along it, it's sewn from its far end, and goes
        // back 7 mm; to start there, it's led 7 mm to its near end.
        let all = sewn(&piece, Reach::Place, None, Some(pt(7.0, 0.0)));
        assert_eq!((all[0], all[all.len() - 1]), (pt(20.0, 0.0), pt(7.0, 0.0)));
        assert!((polyline::length(&all) - 27.0).abs() < 1e-9);
        let all = sewn(&piece, Reach::Place, Some(pt(7.0, 0.0)), None);
        assert_eq!((all[0], all[all.len() - 1]), (pt(7.0, 0.0), pt(20.0, 0.0)));
        assert!((polyline::length(&all) - 27.0).abs() < 1e-9);
        // A piece sewn only as it's written keeps its way.
        let fixed = Piece::top(line(), Ends::Fixed);
        let all = sewn(&fixed, Reach::Place, None, Some(pt(7.0, 0.0)));
        assert_eq!((all[0], all[all.len() - 1]), (pt(0.0, 0.0), pt(7.0, 0.0)));
        assert!((polyline::length(&all) - 33.0).abs() < 1e-9);
    }
}
