//! The order objects are sewn in, bettered: fewer changes of thread,
//! and less distance from each object to the next.
//!
//! Neither changes what the finished piece looks like. An object sewn
//! over another stays after it: two objects whose outlines' boxes come
//! within [`NEAR`] of each other keep the order they have.
//!
//! An object sewn in several threads (a satin in more than one, a
//! tartan) is begun in its first and leaves its last on the machine.
//!
//! [`fewest_threads`], [`shortest_travel`] and [`for_cap`] give an order
//! to put the objects in, once ([`Design::set_order`]). [`sewing`] is
//! the order a design is sewn in as it stands: the order its objects
//! are listed in, unless its settings ask that threads be grouped
//! ([`Settings::group_threads`]) or that it be sewn as a cap is
//! ([`Settings::cap_order`]). Those change what's planned, and leave
//! the list as it is.

use crate::geom::{Area, FLATTEN_TOLERANCE, Point, Rect, distance_to_segment, polyline, segment_intersection};
use crate::model::{Color, Design, Object, ObjectId, Settings, Stitch};
use crate::plan::HOP;
use std::cell::OnceCell;

/// Objects this close, mm, count as overlapping: thread pulls stitches a
/// little past their outlines.
pub const NEAR: f64 = 1.0;
/// Where threads are grouped as a design is planned, two objects in
/// different threads are one over the other when their stitches come
/// this close, mm, measured on their shapes (see [`sewing`]).
pub const LAYERED: f64 = 0.5;
/// With fewer objects than this there's no order that groups threads
/// better than the one they're in.
const FEWEST_TO_GROUP: usize = 3;

/// On a cap, a millimetre nearer the brim counts for this much of one
/// nearer the middle, and a change of thread for this share of the
/// hoop's size.
const CAP_UP: f64 = 0.5;
const CAP_CHANGE: f64 = 0.25;

/// What an order is judged by.
struct Seen {
    id: ObjectId,
    /// The thread it's begun in, and the one it leaves on the machine.
    first: Color,
    last: Color,
    /// Its thread, if it's sewn in only one.
    only: Option<Color>,
    bounds: Rect,
    /// Whether it's sewn at all: a hidden object keeps its place among
    /// the others without holding any of them back.
    sewn: bool,
    /// For a line: its two ends. Sewn from one, the needle is left at
    /// the other.
    ends: Option<(Point, Point)>,
    /// Points round it, to measure how near it is.
    outline: Vec<Point>,
    /// Its outline as the lines it's drawn in, a closed one back at its
    /// first point; and how far to either side of them its stitches
    /// reach.
    lines: Vec<Vec<Point>>,
    reach: f64,
    /// The machine is stopped after it.
    stops: bool,
    /// A cut or a stop is asked for after it, it's set to run or jump
    /// on to the next, it stops the machine itself (an appliqué, for
    /// its cloth; a couched object, for its yarn), or it has a start
    /// or an end chosen by hand: it's left where it is among its
    /// neighbours.
    pinned: bool,
    /// What's asked for after it: a cut, or to be sewn on to the next.
    cut: bool,
    carried: bool,
    /// The next is to begin with a cut.
    cut_before: bool,
}

fn seen(design: &Design) -> Vec<Seen> {
    design
        .objects
        .iter()
        .map(|o| {
            let flat = o.path.flatten(FLATTEN_TOLERANCE);
            let outline: Vec<Point> = flat.iter().flat_map(|f| f.points.iter().copied()).collect();
            let line = !o.stitch.covers_area() && flat.len() == 1 && !flat[0].closed && flat[0].points.len() >= 2;
            let threads = o.sewn_in();
            // (The machine is stopped before a couched object and after
            // it, with the thread cut, whatever it's set to.)
            let couched = matches!(o.stitch, Stitch::Couching(_));
            let first = threads.first().copied().unwrap_or(o.thread);
            let last = threads.last().copied().unwrap_or(o.thread);
            Seen {
                id: o.id,
                first,
                last,
                only: threads.iter().all(|&t| t == first).then_some(first),
                bounds: o.bounds().inflated(wide(o) / 2.0),
                sewn: design.is_sewn(o),
                ends: line.then(|| (flat[0].points[0], flat[0].points[flat[0].points.len() - 1])),
                outline,
                lines: (flat.iter())
                    .map(|f| {
                        if f.closed {
                            polyline::closed(&f.points)
                        } else {
                            f.points.clone()
                        }
                    })
                    .collect(),
                reach: wide(o) / 2.0,
                stops: o.stop_after || couched,
                cut: o.trim_after || o.stop_after || couched,
                carried: o.carry_after.is_some() && !couched,
                cut_before: o.trim_before || couched,
                pinned: o.trim_after
                    || o.stop_after
                    || o.carry_after.is_some()
                    || o.start.is_some()
                    || o.end.is_some()
                    || matches!(o.stitch, Stitch::Applique(_))
                    || couched,
            }
        })
        .collect()
}

/// How wide a band of stitches an object's path is in the middle of, mm.
fn wide(o: &Object) -> f64 {
    use crate::model::defaults::BLANKET_WIDTH;
    match &o.stitch {
        Stitch::Satin(s) if !o.stitch.covers_area() => s.width,
        Stitch::Blanket(b) => b.width.unwrap_or(BLANKET_WIDTH) * 2.0,
        // The satin over the cloth's edge, on its outline: as far to
        // one side of it as it reaches, where it's moved in or out.
        Stitch::Applique(a) => a.cover() + 2.0 * a.shift().abs(),
        // Its triangles: half their width either side of the line.
        // (Filling a shape, the yarn's rows are laid half a width
        // inside its outline, and their triangles reach it.)
        Stitch::Couching(c) if c.fills(&o.path) => 0.0,
        Stitch::Couching(c) => c.width_sewn(),
        _ => 0.0,
    }
}

/// For each object, the earlier ones it has to stay after.
fn held_by(all: &[Seen]) -> Vec<Vec<usize>> {
    (0..all.len())
        .map(|i| {
            (0..i)
                .filter(|&j| {
                    all[i].sewn && all[j].sewn && all[i].bounds.inflated(NEAR).intersects(&all[j].bounds)
                        || all[j].pinned
                        || all[i].pinned
                })
                .collect()
        })
        .collect()
}

/// Whether two lines come within `within` of each other anywhere.
fn lines_within(one: &[Point], other: &[Point], within: f64) -> bool {
    // (A line of a single point is measured as that point.)
    fn pieces(line: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
        (0..line.len().max(2) - 1).map(move |k| (line[k], line[(k + 1).min(line.len() - 1)]))
    }
    if one.is_empty() || other.is_empty() {
        return false;
    }
    let reach = Rect::of(other).inflated(within);
    pieces(one)
        .filter(|&(a, b)| reach.intersects(&Rect::of(&[a, b])))
        .any(|(a, b)| {
            let near = Rect::of(&[a, b]).inflated(within);
            pieces(other).any(|(c, d)| {
                near.intersects(&Rect::of(&[c, d]))
                    && (segment_intersection(a, b, c, d).is_some()
                        || distance_to_segment(a, c, d).0 <= within
                        || distance_to_segment(b, c, d).0 <= within
                        || distance_to_segment(c, a, b).0 <= within
                        || distance_to_segment(d, a, b).0 <= within)
            })
        })
}

/// For each object, the earlier ones it has to stay after where threads
/// are grouped as the design is planned (see [`sewing`]). What isn't
/// sewn holds nothing back and isn't held.
fn held_by_layering(design: &Design, all: &[Seen]) -> Vec<Vec<usize>> {
    // What each covers, worked out only for those it's asked of.
    let covers: Vec<OnceCell<Option<Area>>> = all.iter().map(|_| OnceCell::new()).collect();
    // Whether any of `a`'s lines begins inside what `b` covers.
    let inside = |a: usize, b: usize| {
        (covers[b].get_or_init(|| design.objects[b].covered()).as_ref()).is_some_and(|cover| {
            all[a]
                .lines
                .iter()
                .filter_map(|line| line.first())
                .any(|&p| cover.contains(p))
        })
    };
    let layered = |i: usize, j: usize| {
        let (a, b) = (&all[i], &all[j]);
        if !a.bounds.inflated(LAYERED).intersects(&b.bounds) {
            return false;
        }
        let within = LAYERED + a.reach + b.reach;
        let near = (a.lines.iter()).any(|one| b.lines.iter().any(|other| lines_within(one, other, within)));
        near || inside(i, j) || inside(j, i)
    };
    (0..all.len())
        .map(|i| {
            (0..i)
                .filter(|&j| {
                    all[i].sewn
                        && all[j].sewn
                        && (all[i].stops
                            || all[j].stops
                            // In one thread they keep the order they're in.
                            || all[i].only.is_some() && all[i].only == all[j].only
                            || layered(i, j))
                })
                .collect()
        })
        .collect()
}

/// For each object, the one it's sewn on to with no cut between, where
/// there's one: the next that's sewn, begun in the thread this one
/// leaves on the machine, with no cut asked for between them, where
/// this one is set to run or jump on to it ([`Object::carry_after`]) or
/// the two are lines that meet end to end (within [`HOP`], which is
/// always sewn straight across: the columns a letter is drawn in, say).
fn joined(all: &[Seen]) -> Vec<Option<usize>> {
    let meet = |a: &Seen, b: &Seen| match (a.ends, b.ends) {
        (Some((a1, a2)), Some((b1, b2))) => [a1, a2].iter().any(|a| [b1, b2].iter().any(|b| a.distance(*b) <= HOP)),
        _ => false,
    };
    (0..all.len())
        .map(|i| {
            let next = (i + 1..all.len()).find(|&j| all[j].sewn)?;
            let (a, b) = (&all[i], &all[next]);
            let on = a.sewn && !a.cut && !b.cut_before && a.last == b.first && (a.carried || meet(a, b));
            on.then_some(next)
        })
        .collect()
}

/// `held`, with what's sewn on to the next (see [`joined`]) kept with
/// it: it waits for whatever the next waits for, so that once it's
/// sewn the next can be, straight after it.
fn held_together(mut held: Vec<Vec<usize>>, joined: &[Option<usize>]) -> Vec<Vec<usize>> {
    // (From the last: one of a row of them waits for all the row does.)
    for i in (0..held.len()).rev() {
        let Some(next) = joined[i] else {
            continue;
        };
        let more: Vec<usize> = (held[next].iter().copied())
            .filter(|&j| j != i && !held[i].contains(&j))
            .collect();
        held[i].extend(more);
    }
    held
}

/// Objects one after another with as few changes of thread as `held`
/// leaves room for: each time, the earliest that can go next in the
/// thread that's on the machine; none: the earliest of any thread. One
/// that's sewn on to the next (`joined`) is followed by it.
fn fewest(all: &[Seen], held: &[Vec<usize>], joined: &[Option<usize>]) -> Vec<usize> {
    let mut placed = vec![false; all.len()];
    let mut order: Vec<usize> = Vec::with_capacity(all.len());
    let mut thread: Option<Color> = None;
    while order.len() < all.len() {
        let ready = |i: usize, placed: &[bool]| !placed[i] && held[i].iter().all(|&j| placed[j]);
        let next = (order.last())
            .and_then(|&last| joined[last])
            .filter(|&on| ready(on, &placed))
            .or_else(|| (0..all.len()).find(|&i| ready(i, &placed) && (!all[i].sewn || Some(all[i].first) == thread)))
            .or_else(|| (0..all.len()).find(|&i| ready(i, &placed)))
            .expect("the first object not yet placed is always ready");
        placed[next] = true;
        if all[next].sewn {
            thread = Some(all[next].last);
        }
        order.push(next);
    }
    order
}

/// The order that changes thread least: objects of one thread are
/// brought together wherever none of them is sewn over something
/// between. Returned as ids, first sewn first, for [`Design::set_order`].
pub fn fewest_threads(design: &Design) -> Vec<ObjectId> {
    let all = seen(design);
    let order = fewest(&all, &held_by(&all), &vec![None; all.len()]);
    order.into_iter().map(|i| all[i].id).collect()
}

/// The order a design is sewn in as it stands, every object's id, first
/// sewn first: what [`crate::plan::plan`] sews, a plan's sequence lists
/// and the checks read. It's the order the objects are listed in, but:
///
/// - Sewn as a cap is ([`Settings::cap_order`]), it's [`for_cap`]'s.
/// - Its threads grouped ([`Settings::group_threads`], which a cap's
///   order takes the place of), each thread is sewn in as few goes as
///   the layering leaves room for, as [`fewest_threads`] finds them, by
///   rules of its own. An object stays after one listed before it where
///   the two are in one thread; where they're in different threads and
///   one over the other (their stitches within [`LAYERED`] of each
///   other, measured on their shapes, or one inside what the other
///   covers); and where the machine is stopped after either
///   ([`Object::stop_after`]), which keeps what's listed before a stop
///   before it and what's listed after it after. What's sewn on to the
///   next with no cut between (set to run or jump on to it, or a line
///   that meets it end to end) is kept with it: nothing comes between. What isn't sewn holds
///   nothing back, and is listed after what it's listed after. With
///   fewer than three objects there's nothing to group.
///
/// Neither changes the design: its objects stay listed as they were.
pub fn sewing(design: &Design) -> Vec<ObjectId> {
    let listed = || design.objects.iter().map(|o| o.id).collect();
    if design.settings.cap_order {
        for_cap(design)
    } else if design.settings.group_threads && design.objects.len() >= FEWEST_TO_GROUP {
        let all = seen(design);
        let joined = joined(&all);
        let held = held_together(held_by_layering(design, &all), &joined);
        let grouped = fewest(&all, &held, &joined);
        // What isn't sewn goes after the object it's listed after,
        // wherever that one went.
        let mut order: Vec<usize> = grouped.into_iter().filter(|&i| all[i].sewn).collect();
        for i in (0..all.len()).filter(|&i| !all[i].sewn) {
            let at = (i.checked_sub(1))
                .and_then(|before| order.iter().position(|&o| o == before))
                .map_or(0, |at| at + 1);
            order.insert(at, i);
        }
        order.into_iter().map(|i| all[i].id).collect()
    } else {
        listed()
    }
}

/// The objects that are sewn, in the order they are (see [`sewing`]).
pub fn sewn(design: &Design) -> Vec<&Object> {
    if design.settings.sewn_as_listed() {
        return design.sewn().collect();
    }
    (sewing(design).into_iter())
        .filter_map(|id| design.object(id))
        .filter(|object| design.is_sewn(object))
        .collect()
}

impl Settings {
    /// Whether a design is sewn in the order its objects are listed in:
    /// neither its threads grouped nor sewn as a cap is (see
    /// [`sewing`]).
    pub fn sewn_as_listed(&self) -> bool {
        !self.group_threads && !self.cap_order
    }

    /// Whether the order a design is sewn in is the person's to change:
    /// not while it's sewn as a cap is, when the order is the cap's
    /// whatever order the objects are listed in. (The objects can still
    /// be listed in another order: [`Design::reorder`] and
    /// [`Design::set_order`] do as they're asked.)
    pub fn order_by_hand(&self) -> bool {
        !self.cap_order
    }
}

/// The order that carries the needle least far: within each stretch of
/// objects sewn one after another in one thread, each is followed by
/// the nearest that can be. The threads stay in the order they're in,
/// and so does an object sewn in several.
pub fn shortest_travel(design: &Design) -> Vec<ObjectId> {
    let all = seen(design);
    let held = held_by(&all);
    let mut order: Vec<usize> = Vec::with_capacity(all.len());
    let mut placed = vec![false; all.len()];
    let mut needle: Option<Point> = None;
    let mut from = 0;
    while from < all.len() {
        // A stretch: up to the next change of thread. (What isn't sewn
        // goes along with the stretch it's in.)
        let thread = all[from..].iter().find(|s| s.sewn).and_then(|s| s.only);
        let mut to = from;
        while to < all.len() && (!all[to].sewn || all[to].only.is_some() && all[to].only == thread) {
            to += 1;
        }
        // One sewn in several threads is a stretch of its own.
        if to == from {
            to += 1;
        }
        for _ in from..to {
            let ready = |i: usize| !placed[i] && held[i].iter().all(|&j| placed[j]);
            let next = (from..to)
                .filter(|&i| ready(i))
                .min_by(|&a, &b| {
                    let far = |i: usize| match (needle, all[i].sewn) {
                        (Some(at), true) => entry(&all[i], at).0,
                        // Nothing to measure from: as they are.
                        _ => 0.0,
                    };
                    far(a).total_cmp(&far(b)).then(a.cmp(&b))
                })
                .expect("the first object not yet placed is always ready");
            placed[next] = true;
            if all[next].sewn {
                let at = needle.unwrap_or_else(|| all[next].outline.first().copied().unwrap_or(Point::ZERO));
                needle = Some(entry(&all[next], at).1);
            }
            order.push(next);
        }
        from = to;
    }
    order.into_iter().map(|i| all[i].id).collect()
}

/// The order a cap is sewn in: from the middle out and from the brim
/// up, so the cloth is pushed away from what's sewn and not into a
/// pucker against it, with as few changes of thread as that leaves
/// room for. What's sewn over something stays after it (see
/// [`fewest_threads`]). The middle is the hoop's, and the brim is the
/// bottom of the design.
pub fn for_cap(design: &Design) -> Vec<ObjectId> {
    let all = seen(design);
    let held = held_by(&all);
    let middle = design.hoop.rect().center().x;
    // How much nearer the middle and the brim an object has to be to be
    // worth a change of thread.
    let change = design.hoop.width.max(design.hoop.height) * CAP_CHANGE;
    let mut placed = vec![false; all.len()];
    let mut order: Vec<usize> = Vec::with_capacity(all.len());
    let mut thread: Option<Color> = None;
    while order.len() < all.len() {
        let late = |i: usize| {
            let at = all[i].bounds.center();
            let other = thread.is_some_and(|t| t != all[i].first);
            (at.x - middle).abs() - CAP_UP * at.y + if other { change } else { 0.0 }
        };
        let next = (0..all.len())
            .filter(|&i| !placed[i] && held[i].iter().all(|&j| placed[j]))
            // (What isn't sewn goes where it comes, holding nothing up.)
            .min_by(|&a, &b| match (all[a].sewn, all[b].sewn) {
                (true, true) => late(a).total_cmp(&late(b)).then(a.cmp(&b)),
                (a_sewn, b_sewn) => a_sewn.cmp(&b_sewn).then(a.cmp(&b)),
            })
            .expect("the first object not yet placed is always ready");
        placed[next] = true;
        if all[next].sewn {
            thread = Some(all[next].last);
        }
        order.push(next);
    }
    order.into_iter().map(|i| all[i].id).collect()
}

/// How far the needle at `at` is from where `object` would be started,
/// and where it would be left once the object is sewn.
fn entry(object: &Seen, at: Point) -> (f64, Point) {
    match object.ends {
        Some((a, b)) => {
            if at.distance(a) <= at.distance(b) {
                (at.distance(a), b)
            } else {
                (at.distance(b), a)
            }
        }
        // An outline or an area: begun at its nearest point, and (as
        // near as can be told without sewing it) left there.
        None => {
            let near = polyline::nearest(&object.outline, at).map_or(at, |n| n.point);
            (at.distance(near), near)
        }
    }
}

/// How far the needle is carried between objects in the order they're
/// in: from where each is left to where the next is started, mm. For
/// showing what a new order would save.
pub fn travel(design: &Design) -> f64 {
    let mut total = 0.0;
    let mut needle: Option<Point> = None;
    for object in seen(design).iter().filter(|s| s.sewn) {
        let at = needle.unwrap_or_else(|| object.outline.first().copied().unwrap_or(Point::ZERO));
        let (far, left) = entry(object, at);
        total += far;
        needle = Some(left);
    }
    total
}

/// How many times the thread is changed, in the order the objects are in.
pub fn thread_changes(design: &Design) -> usize {
    let threads: Vec<Color> = design.sewn().flat_map(|o| o.sewn_in()).collect();
    threads.windows(2).filter(|w| w[0] != w[1]).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, pt};
    use crate::model::{AppliqueStitch, FillStitch, RunStitch, SatinStitch, Stripe, TartanStitch};

    const RED: Color = Color::rgb(200, 30, 30);
    const BLUE: Color = Color::rgb(30, 60, 200);
    const GOLD: Color = Color::rgb(220, 170, 40);
    const NAVY: Color = Color::rgb(20, 30, 90);

    fn square(x: f64, y: f64, thread: Color) -> Object {
        Object::new(
            Path::rect(Rect::new(pt(x, y), pt(x + 10.0, y + 10.0))),
            Stitch::Fill(FillStitch::default()),
            thread,
        )
    }

    fn line(x: f64, thread: Color) -> Object {
        Object::new(
            Path::line(pt(x, 0.0), pt(x, 20.0)),
            Stitch::Run(RunStitch::default()),
            thread,
        )
    }

    /// A satin sewn in red, then gold, then navy.
    fn three_threads(x: f64) -> Object {
        let satin = SatinStitch {
            colors: vec![GOLD, NAVY],
            ..SatinStitch::of_width(2.0)
        };
        Object::new(Path::line(pt(x, 0.0), pt(x, 20.0)), Stitch::Satin(satin), RED)
    }

    #[test]
    fn the_thread_left_on_the_machine_is_the_last_one_sewn() {
        // The satin leaves navy on: the navy line goes next, not the red.
        let mut d = Design::new("t");
        let satin = d.add(three_threads(0.0));
        let navy = d.add(line(20.0, NAVY));
        let red = d.add(line(40.0, RED));
        assert_eq!(thread_changes(&d), 3);
        assert_eq!(fewest_threads(&d), vec![satin, navy, red]);
        d.hoop = crate::model::Hoop {
            width: 200.0,
            height: 200.0,
        };
        let order = for_cap(&d);
        let place = |id: ObjectId| order.iter().position(|&o| o == id).unwrap();
        assert!(place(navy) == place(satin) + 1, "{order:?}");
    }

    #[test]
    fn an_object_in_several_threads_stays_where_it_is_for_shorter_travel() {
        // Red lines at 0, 60 and 40, then the satin at 20: the lines are
        // put in the nearer order, and the satin isn't brought in among
        // them (it would leave navy on, and red be needed again).
        let mut d = Design::new("t");
        let ids: Vec<ObjectId> = [0.0, 60.0, 40.0].iter().map(|&x| d.add(line(x, RED))).collect();
        let satin = d.add(three_threads(20.0));
        assert_eq!(shortest_travel(&d), vec![ids[0], ids[2], ids[1], satin]);
        // A tartan the same.
        let tartan = TartanStitch {
            sett: vec![
                Stripe { color: RED, width: 2.0 },
                Stripe {
                    color: NAVY,
                    width: 2.0,
                },
            ],
            ..TartanStitch::default()
        };
        d.object_mut(satin).unwrap().stitch = Stitch::Tartan(tartan);
        d.object_mut(satin).unwrap().path = Path::rect(Rect::new(pt(15.0, 0.0), pt(25.0, 20.0)));
        assert_eq!(shortest_travel(&d), vec![ids[0], ids[2], ids[1], satin]);
    }

    #[test]
    fn an_applique_counts_its_cover_and_keeps_its_place() {
        let mut d = Design::new("t");
        let first = d.add(line(0.0, RED));
        let applique = d.add(Object::new(
            Path::rect(Rect::new(pt(40.0, 0.0), pt(60.0, 20.0))),
            Stitch::Applique(AppliqueStitch {
                width: Some(5.0),
                ..AppliqueStitch::default()
            }),
            RED,
        ));
        let near = d.add(line(20.0, RED));
        // Its cover, on its outline, reaches 2.5 mm past it.
        let all = seen(&d);
        assert!((all[1].bounds.max.x - 62.5).abs() < 1e-9 && (all[1].bounds.min.x - 37.5).abs() < 1e-9);
        // The machine stops in it for its cloth: nothing is carried past
        // it, though the line at 20 is nearer the first.
        assert_eq!(shortest_travel(&d), vec![first, applique, near]);
        assert_eq!(fewest_threads(&d), vec![first, applique, near]);
    }

    #[test]
    fn a_cap_is_sewn_from_the_middle_out_and_the_brim_up() {
        let mut d = Design::new("cap");
        d.hoop = crate::model::Hoop {
            width: 200.0,
            height: 200.0,
        };
        // Sewn as drawn: far right, top, left, and the middle of the
        // brim last.
        let right = d.add(square(80.0, 40.0, RED));
        let top = d.add(square(0.0, -40.0, RED));
        let left = d.add(square(-50.0, 20.0, RED));
        let brim = d.add(square(0.0, 40.0, RED));
        assert_eq!(for_cap(&d), vec![brim, top, left, right]);
        // Another thread waits for what's nearly as well placed.
        d.object_mut(top).unwrap().thread = BLUE;
        assert_eq!(for_cap(&d), vec![brim, left, right, top]);
        // What's sewn over something stays over it.
        let over = d.add(square(2.0, 42.0, BLUE));
        let order = for_cap(&d);
        let place = |id: ObjectId| order.iter().position(|&o| o == id).unwrap();
        assert!(place(over) > place(brim));
        assert!(d.set_order(&order));
    }

    #[test]
    fn threads_are_brought_together_where_nothing_is_sewn_over() {
        // Red, blue, red, blue, side by side: two changes of thread saved.
        let mut d = Design::new("t");
        let ids: Vec<ObjectId> = [RED, BLUE, RED, BLUE]
            .iter()
            .enumerate()
            .map(|(i, &c)| d.add(square(i as f64 * 20.0, 0.0, c)))
            .collect();
        assert_eq!(thread_changes(&d), 3);
        let order = fewest_threads(&d);
        assert_eq!(order, vec![ids[0], ids[2], ids[1], ids[3]]);
        assert!(d.set_order(&order));
        assert_eq!(thread_changes(&d), 1);
        // Already as good as it gets: left as it is.
        assert_eq!(fewest_threads(&d), order);
    }

    #[test]
    fn what_is_sewn_over_something_stays_after_it() {
        // The second red lies over the blue: it can't go before it.
        let mut d = Design::new("t");
        let a = d.add(square(0.0, 0.0, RED));
        let b = d.add(square(20.0, 0.0, BLUE));
        let c = d.add(square(25.0, 5.0, RED));
        assert_eq!(fewest_threads(&d), vec![a, b, c]);
        assert_eq!(shortest_travel(&d), vec![a, b, c]);
        // Moved clear of it, it can.
        d.object_mut(c)
            .unwrap()
            .transform(crate::geom::Transform::translate(pt(30.0, 30.0)));
        assert_eq!(fewest_threads(&d), vec![a, c, b]);
    }

    #[test]
    fn each_object_is_followed_by_the_nearest() {
        // Lines at 0, 60, 20, 40: sewn in that order the needle crosses
        // the cloth again and again.
        let mut d = Design::new("t");
        let ids: Vec<ObjectId> = [0.0, 60.0, 20.0, 40.0].iter().map(|&x| d.add(line(x, RED))).collect();
        let before = travel(&d);
        let order = shortest_travel(&d);
        assert_eq!(order, vec![ids[0], ids[2], ids[3], ids[1]]);
        d.set_order(&order);
        // Each line is left at its far end, 20 mm from the next: 3 × 20.
        assert!(
            (travel(&d) - 60.0).abs() < 1e-9 && before > 100.0,
            "{before} {}",
            travel(&d)
        );
        // The plan agrees: the lines are sewn boustrophedon.
        let p = crate::plan::plan(&d);
        let firsts: Vec<f64> = p.runs().map(|r| r.points[0].y).collect();
        assert_eq!(firsts, vec![0.0, 20.0, 0.0, 20.0]);
    }

    #[test]
    fn threads_keep_their_order_and_pinned_objects_their_place() {
        let mut d = Design::new("t");
        let a = d.add(line(0.0, RED));
        let b = d.add(line(60.0, RED));
        let c = d.add(line(20.0, BLUE));
        let e = d.add(line(40.0, RED));
        // The blue stays between: the last red isn't brought forward.
        assert_eq!(shortest_travel(&d), vec![a, b, c, e]);
        // One with a cut asked after it stays where it is among the
        // others; a hidden one goes along.
        let mut d = Design::new("t");
        let ids: Vec<ObjectId> = [0.0, 60.0, 20.0, 40.0].iter().map(|&x| d.add(line(x, RED))).collect();
        d.object_mut(ids[1]).unwrap().trim_after = true;
        // (What comes after it is still put in the nearer order.)
        assert_eq!(shortest_travel(&d), vec![ids[0], ids[1], ids[3], ids[2]]);
        d.object_mut(ids[1]).unwrap().trim_after = false;
        d.object_mut(ids[1]).unwrap().hidden = true;
        let order = shortest_travel(&d);
        assert_eq!(order.len(), 4);
        let sewn: Vec<ObjectId> = order.into_iter().filter(|&id| id != ids[1]).collect();
        assert_eq!(sewn, vec![ids[0], ids[2], ids[3]]);
    }

    /// The threads a plan's blocks are in, and its objects in the order
    /// each is first sewn.
    fn as_sewn(d: &Design) -> (Vec<Color>, Vec<ObjectId>) {
        let plan = crate::plan::plan(d);
        let mut objects: Vec<ObjectId> = Vec::new();
        for step in plan.steps() {
            if !objects.contains(&step.object) {
                objects.push(step.object);
            }
        }
        (plan.blocks.iter().map(|b| b.color).collect(), objects)
    }

    #[test]
    fn grouped_threads_are_sewn_together_and_the_list_is_left_as_it_is() {
        // Red, blue, red, blue, side by side: four blocks as listed.
        let mut d = Design::new("t");
        let ids: Vec<ObjectId> = [RED, BLUE, RED, BLUE]
            .iter()
            .enumerate()
            .map(|(i, &c)| d.add(square(i as f64 * 20.0, 0.0, c)))
            .collect();
        let listed = d.clone();
        let as_listed = crate::plan::plan(&d);
        assert_eq!(sewing(&d), ids);
        assert_eq!(as_sewn(&d), (vec![RED, BLUE, RED, BLUE], ids.clone()));
        assert!(d.settings.sewn_as_listed() && d.settings.order_by_hand());
        // Grouped: two, each thread once. The objects stay listed as
        // they were.
        d.settings.group_threads = true;
        let grouped = vec![ids[0], ids[2], ids[1], ids[3]];
        assert_eq!(sewing(&d), grouped);
        assert_eq!(as_sewn(&d), (vec![RED, BLUE], grouped));
        assert_eq!(d.objects, listed.objects);
        // (And the order is still the person's to change.)
        assert!(!d.settings.sewn_as_listed() && d.settings.order_by_hand());
        // Turned off again, the plan is the one it was.
        d.settings.group_threads = false;
        assert_eq!(crate::plan::plan(&d), as_listed);
        // Two objects have no better order.
        let mut two = Design::new("t");
        let pair = vec![two.add(square(0.0, 0.0, RED)), two.add(square(20.0, 0.0, BLUE))];
        two.settings.group_threads = true;
        assert_eq!(sewing(&two), pair);
    }

    #[test]
    fn grouping_threads_keeps_what_is_sewn_over_something_after_it() {
        // The second red lies over the blue: it can't go before it.
        let mut d = Design::new("t");
        d.settings.group_threads = true;
        let a = d.add(square(0.0, 0.0, RED));
        let b = d.add(square(20.0, 0.0, BLUE));
        let c = d.add(square(25.0, 5.0, RED));
        assert_eq!(sewing(&d), vec![a, b, c]);
        assert_eq!(as_sewn(&d).0, vec![RED, BLUE, RED]);
        // Moved clear of it, it can.
        d.object_mut(c)
            .unwrap()
            .transform(crate::geom::Transform::translate(pt(30.0, 30.0)));
        assert_eq!(sewing(&d), vec![a, c, b]);
        assert_eq!(as_sewn(&d).0, vec![RED, BLUE]);
        // Within half a millimetre of it, it's over it still; further
        // off, it isn't.
        let beside = |gap: f64| {
            let mut d = Design::new("t");
            d.settings.group_threads = true;
            let a = d.add(square(0.0, 30.0, RED));
            let b = d.add(square(20.0, 0.0, BLUE));
            let c = d.add(square(30.0 + gap, 0.0, RED));
            sewing(&d) == vec![a, b, c]
        };
        assert!(beside(0.4) && !beside(0.7));
        // A line inside a fill, far from its edge, is sewn over it.
        let mut d = Design::new("t");
        d.settings.group_threads = true;
        let first = d.add(line(100.0, BLUE));
        let ground = d.add(Object::new(
            Path::rect(Rect::new(pt(-20.0, -20.0), pt(20.0, 40.0))),
            Stitch::Fill(FillStitch::default()),
            RED,
        ));
        let over = d.add(line(0.0, BLUE));
        let apart = d.add(line(60.0, RED));
        assert_eq!(sewing(&d), vec![first, ground, apart, over]);
        // A satin's stitches reach half its width from its line: a line
        // 3.4 mm from the middle of a column 6 mm wide is against it,
        // and one a millimetre clear of its edge isn't.
        let by_a_column = |x: f64| {
            let mut d = Design::new("t");
            d.settings.group_threads = true;
            let far = d.add(line(100.0, BLUE));
            let column = d.add(Object::new(
                Path::line(pt(0.0, 0.0), pt(0.0, 20.0)),
                Stitch::Satin(SatinStitch::of_width(6.0)),
                RED,
            ));
            let near = d.add(line(x, BLUE));
            sewing(&d) == vec![far, column, near]
        };
        assert!(by_a_column(3.4) && !by_a_column(4.0));
    }

    #[test]
    fn layering_is_measured_on_the_shapes_and_not_on_the_boxes_round_them() {
        // A blue line round two sides of a red square, 5 mm off it: the
        // boxes round the two overlap, and the shapes are well apart.
        let mut d = Design::new("t");
        let far = d.add(square(60.0, 0.0, RED));
        let round = d.add(Object::new(
            Path::polyline(&[pt(-5.0, -5.0), pt(-5.0, 15.0), pt(15.0, 15.0)], false),
            Stitch::Run(RunStitch::default()),
            BLUE,
        ));
        let within = d.add(square(0.0, 0.0, RED));
        // Put in order once, by boxes, the square waits for the line.
        assert_eq!(fewest_threads(&d), vec![far, round, within]);
        // Grouped as it's planned, it doesn't.
        d.settings.group_threads = true;
        assert_eq!(sewing(&d), vec![far, within, round]);
        assert_eq!(as_sewn(&d).0, vec![RED, BLUE]);
    }

    #[test]
    fn grouped_threads_keep_their_listed_order_within_a_thread() {
        // Red, blue, a red over the blue, and a red clear of them all.
        let mut d = Design::new("t");
        let a = d.add(square(0.0, 0.0, RED));
        let b = d.add(square(20.0, 0.0, BLUE));
        let c = d.add(square(25.0, 5.0, RED));
        let e = d.add(square(60.0, 0.0, RED));
        // Put in order once, the last red is brought forward past the
        // one before it.
        assert_eq!(fewest_threads(&d), vec![a, e, b, c]);
        // Grouped as it's planned, the reds stay in the order they're
        // listed in: the last waits for the one over the blue.
        d.settings.group_threads = true;
        assert_eq!(sewing(&d), vec![a, b, c, e]);
    }

    #[test]
    fn a_stop_keeps_what_is_listed_before_it_before_and_what_is_after_after() {
        let mut d = Design::new("t");
        d.settings.group_threads = true;
        let ids: Vec<ObjectId> = [RED, BLUE, RED, BLUE, RED]
            .iter()
            .enumerate()
            .map(|(i, &c)| d.add(square(i as f64 * 20.0, 0.0, c)))
            .collect();
        assert_eq!(sewing(&d), vec![ids[0], ids[2], ids[4], ids[1], ids[3]]);
        // The machine is stopped after the middle one: the blue before
        // it is sewn before it, and the blue after it after.
        d.object_mut(ids[2]).unwrap().stop_after = true;
        assert_eq!(sewing(&d), vec![ids[0], ids[1], ids[2], ids[4], ids[3]]);
        let plan = crate::plan::plan(&d);
        let blocks: Vec<(Color, bool)> = plan.blocks.iter().map(|b| (b.color, b.stop_before)).collect();
        assert_eq!(
            blocks,
            [(RED, false), (BLUE, false), (RED, false), (RED, true), (BLUE, false)]
        );
        // A cut asked for after one, or a place it's to start at, holds
        // nothing: those go with the object wherever it's sewn.
        d.object_mut(ids[2]).unwrap().stop_after = false;
        d.object_mut(ids[2]).unwrap().trim_after = true;
        d.object_mut(ids[4]).unwrap().start = Some(pt(80.0, 0.0));
        assert_eq!(sewing(&d), vec![ids[0], ids[2], ids[4], ids[1], ids[3]]);
    }

    #[test]
    fn what_isnt_sewn_holds_nothing_back_where_threads_are_grouped() {
        // A hidden blue lies over the second red, and comes between the
        // reds in the list.
        let mut d = Design::new("t");
        d.settings.group_threads = true;
        let a = d.add(square(0.0, 0.0, RED));
        let hidden = d.add(square(42.0, 2.0, BLUE));
        let b = d.add(square(20.0, 0.0, BLUE));
        let c = d.add(square(40.0, 0.0, RED));
        // Sewn, the red that lies on it waits for it, and the other
        // blue goes with it.
        assert_eq!(sewing(&d), vec![a, hidden, b, c]);
        // Hidden, it holds nothing, the thread on the machine isn't its
        // thread, and it's listed after what it's listed after.
        d.object_mut(hidden).unwrap().hidden = true;
        assert_eq!(sewing(&d), vec![a, hidden, c, b]);
        assert_eq!(as_sewn(&d), (vec![RED, BLUE], vec![a, c, b]));
        // The same with it gone.
        let mut without = d.clone();
        without.remove(hidden);
        assert_eq!(sewing(&without), vec![a, c, b]);
        assert_eq!(crate::plan::plan(&without), crate::plan::plan(&d));
        // One hidden with its layer, the same.
        d.object_mut(hidden).unwrap().hidden = false;
        let layer = d.add_layer("put away");
        assert!(d.set_layer(hidden, Some(layer)));
        d.layer_mut(layer).unwrap().hidden = true;
        assert_eq!(as_sewn(&d), (vec![RED, BLUE], vec![a, c, b]));
    }

    #[test]
    fn a_caps_order_takes_the_place_of_the_listed_one_and_of_grouping() {
        let mut d = Design::new("cap");
        d.hoop = crate::model::Hoop {
            width: 200.0,
            height: 200.0,
        };
        let right = d.add(square(80.0, 40.0, RED));
        let top = d.add(square(0.0, -40.0, BLUE));
        let left = d.add(square(-50.0, 20.0, RED));
        let brim = d.add(square(0.0, 40.0, RED));
        let over = d.add(square(2.0, 42.0, BLUE));
        let listed = vec![right, top, left, brim, over];
        assert_eq!(as_sewn(&d).1, listed);
        // Grouped: the reds, then the blues.
        d.settings.group_threads = true;
        assert_eq!(sewing(&d), vec![right, left, brim, top, over]);
        // As a cap: from the middle out and the brim up, what's sewn
        // over something still after it, whether threads are grouped or
        // not.
        d.settings.cap_order = true;
        let cap = for_cap(&d);
        assert_eq!(cap[0], brim);
        let place = |id: ObjectId| cap.iter().position(|&o| o == id).unwrap();
        assert!(place(over) > place(brim) && place(left) < place(right));
        assert_eq!(sewing(&d), cap);
        assert_eq!(as_sewn(&d).1, cap);
        d.settings.group_threads = false;
        assert_eq!(sewing(&d), cap);
        // The order isn't the person's to change while it's the cap's:
        // the list can be put in another order, and the cap is sewn as
        // it was.
        assert!(!d.settings.order_by_hand() && !d.settings.sewn_as_listed());
        assert!(d.reorder(right, 4));
        assert_eq!(d.objects.last().map(|o| o.id), Some(right));
        assert_eq!(d.objects.iter().map(|o| o.id).collect::<Vec<_>>()[..2], [top, left]);
        // (Listed last, the right one is still sewn before the one over
        // the brim's that it was sewn before.)
        assert_eq!(as_sewn(&d).1[0], brim);
        d.settings.cap_order = false;
        assert!(d.set_order(&listed));
        assert_eq!(as_sewn(&d).1, listed);
    }

    #[test]
    fn the_plan_its_sequence_the_checks_and_a_machine_file_agree_on_the_order() {
        use crate::formats::{self, Format};
        let mut d = Design::new("t");
        d.hoop = crate::model::Hoop {
            width: 200.0,
            height: 200.0,
        };
        let ids: Vec<ObjectId> = [RED, BLUE, RED, BLUE, GOLD]
            .iter()
            .enumerate()
            .map(|(i, &c)| d.add(square(i as f64 * 20.0 - 50.0, i as f64 * 6.0, c)))
            .collect();
        d.object_mut(ids[3]).unwrap().hidden = true;
        for (group, cap) in [(false, false), (true, false), (false, true), (true, true)] {
            d.settings.group_threads = group;
            d.settings.cap_order = cap;
            let order = sewing(&d);
            let plan = crate::plan::plan(&d);
            // The plan sews what's sewn in that order.
            let (threads, sewn_in) = as_sewn(&d);
            let sewn_order: Vec<ObjectId> = order.iter().copied().filter(|&id| id != ids[3]).collect();
            assert_eq!(sewn_in, sewn_order, "{group} {cap}");
            assert_eq!(
                sewn(&d).iter().map(|o| o.id).collect::<Vec<_>>(),
                sewn_order,
                "{group} {cap}"
            );
            // Its sequence lists every object in it, counted from 1, a
            // block under the first object of each, the blocks in the
            // order the machine sews them; and the hidden one with the
            // objects of its thread, or (where none is about it) in a
            // block of its own that isn't sewn.
            let steps = plan.sequence(&d);
            assert_eq!(steps.iter().map(|s| s.object).collect::<Vec<_>>(), order);
            assert_eq!(
                steps.iter().map(|s| s.number).collect::<Vec<_>>(),
                (1..=5).collect::<Vec<_>>()
            );
            let blocks: Vec<(usize, Color, usize)> = (steps.iter())
                .filter_map(|s| s.block.as_ref().filter(|b| b.sewn))
                .map(|b| (b.first, b.color, b.objects))
                .collect();
            let unsewn: Vec<(ObjectId, Color)> = (steps.iter())
                .filter_map(|s| s.block.as_ref().filter(|b| !b.sewn).map(|b| (s.object, b.color)))
                .collect();
            assert!(
                unsewn.is_empty() || unsewn == [(ids[3], BLUE)],
                "{group} {cap} {unsewn:?}"
            );
            assert_eq!(
                blocks.iter().map(|b| (b.0, b.1)).collect::<Vec<_>>(),
                threads.iter().enumerate().map(|(k, &c)| (k + 1, c)).collect::<Vec<_>>(),
                "{group} {cap}"
            );
            assert_eq!(blocks.iter().map(|b| b.2).sum::<usize>(), 4);
            // A machine file sews the same threads in the same order,
            // each begun where the plan begins it.
            let read = formats::read(
                &formats::write(&plan, Format::Pes, d.settings.lock).unwrap(),
                Format::Pes,
            )
            .unwrap();
            // (In the nearest of the threads such a file names.)
            let named: Vec<Color> = read.blocks.iter().map(|b| b.color).collect();
            assert_eq!(named.len(), threads.len());
            for (k, thread) in threads.iter().enumerate() {
                let same = |all: &[Color], one: Color| all.iter().map(|&c| c == one).collect::<Vec<_>>();
                assert_eq!(same(&named, named[k]), same(&threads, *thread), "{group} {cap}");
            }
            let read = formats::read(
                &formats::write(&plan, Format::Dst, d.settings.lock).unwrap(),
                Format::Dst,
            )
            .unwrap();
            assert_eq!(read.blocks.len(), plan.blocks.len());
            for (file, planned) in read.blocks.iter().zip(&plan.blocks) {
                let (at, begun) = (file.runs[0].points[0], planned.runs[0].points[0]);
                assert!(at.distance(begun) < 1.0, "{group} {cap}: {at:?} {begun:?}");
            }
            // And nothing's found wrong with it, whichever order it is.
            assert_eq!(crate::checks::check(&d, &plan), vec![], "{group} {cap}");
        }
        // Grouped, it's a block fewer than as listed.
        d.settings.cap_order = false;
        d.settings.group_threads = true;
        assert_eq!(as_sewn(&d).0, vec![RED, BLUE, GOLD]);
        d.settings.group_threads = false;
        assert_eq!(as_sewn(&d).0, vec![RED, BLUE, RED, GOLD]);
    }

    #[test]
    fn grouping_threads_keeps_an_object_with_the_one_its_sewn_on_to() {
        use crate::model::Carry;
        // A red, a blue, a red that runs on to the next, and a last red
        // that lies over the blue. Grouped, the third could go straight
        // after the first, in the thread that's on the machine; but the
        // one it runs on to can't yet, and the two aren't to be parted.
        let design = |carry: Option<Carry>, grouped: bool| {
            let mut d = Design::new("t");
            d.settings.group_threads = grouped;
            let first = d.add(square(0.0, 0.0, RED));
            let blue = d.add(square(40.0, 0.0, BLUE));
            let from = d.add(square(20.0, 0.0, RED));
            let to = d.add(square(45.0, 5.0, RED));
            d.object_mut(from).unwrap().carry_after = carry;
            (d, [first, blue, from, to])
        };
        let (d, [first, blue, from, to]) = design(Some(Carry::Run), true);
        assert_eq!(sewing(&d), vec![first, blue, from, to]);
        // Sewn as it is as listed: the two in one run of red, a way
        // sewn between them.
        let runs = |d: &Design| {
            let plan = crate::plan::plan(d);
            let block = plan.blocks.last().unwrap();
            (block.color, block.runs.len())
        };
        assert_eq!(runs(&d), (RED, 1));
        assert_eq!(runs(&d), runs(&design(Some(Carry::Run), false).0));
        // A jump asked for holds them together the same.
        assert_eq!(sewing(&design(Some(Carry::Jump), true).0), vec![first, blue, from, to]);
        // With nothing asked between them, the third goes where the
        // threads are fewest to begin with, as ever.
        assert_eq!(sewing(&design(None, true).0), vec![first, from, blue, to]);
        // A cut asked for after it takes the join away, and it's free again.
        let (mut cut, _) = design(Some(Carry::Run), true);
        cut.object_mut(from).unwrap().trim_after = true;
        assert_eq!(sewing(&cut), vec![first, from, blue, to]);

        // The one it runs on to isn't taken by something else of its
        // thread either: a striped satin that begins in red, listed
        // last and lying clear of them all.
        let (mut d, [first, blue, from, to]) = design(Some(Carry::Run), true);
        let striped = d.add(Object::new(
            Path::line(pt(100.0, 0.0), pt(100.0, 20.0)),
            Stitch::Satin(SatinStitch {
                colors: vec![RED, BLUE],
                ..SatinStitch::of_width(2.0)
            }),
            RED,
        ));
        let order = sewing(&d);
        let at = |id: ObjectId| order.iter().position(|&o| o == id).unwrap();
        assert_eq!(at(to), at(from) + 1, "{order:?}");
        assert!(at(first) < at(from) && at(blue) < at(to));
        let _ = striped;

        // Two lines of one thread that meet end to end are sewn as one
        // without being asked: they're kept together too.
        let mut d = Design::new("t");
        d.settings.group_threads = true;
        let first = d.add(square(0.0, 30.0, RED));
        let blue = d.add(square(40.0, 30.0, BLUE));
        let stem = d.add(Object::new(
            Path::line(pt(20.0, 0.0), pt(20.0, 20.0)),
            Stitch::Run(RunStitch::default()),
            RED,
        ));
        let bar = d.add(Object::new(
            Path::line(pt(20.0, 20.5), pt(45.0, 35.0)),
            Stitch::Run(RunStitch::default()),
            RED,
        ));
        assert_eq!(sewing(&d), vec![first, blue, stem, bar]);
    }

    #[test]
    fn a_couched_outline_reaches_half_its_triangles_width_past_it_and_stays_where_its_listed() {
        use crate::model::CouchingStitch;
        let mut d = Design::new("t");
        d.add(Object::new(
            Path::rect(Rect::new(pt(0.0, 0.0), pt(30.0, 30.0))),
            Stitch::Couching(CouchingStitch {
                width: Some(3.0),
                ..CouchingStitch::default()
            }),
            RED,
        ));
        // (Wider than the foot takes, it's sewn at its widest, 4 mm.)
        d.add(Object::new(
            Path::line(pt(50.0, 0.0), pt(50.0, 30.0)),
            Stitch::Couching(CouchingStitch {
                width: Some(9.0),
                ..CouchingStitch::default()
            }),
            RED,
        ));
        // Filling a shape, the yarn stays within its outline.
        d.add(Object::new(
            Path::rect(Rect::new(pt(60.0, 0.0), pt(90.0, 30.0))),
            Stitch::Couching(CouchingStitch {
                width: Some(3.0),
                fill: true,
                ..CouchingStitch::default()
            }),
            RED,
        ));
        let all = seen(&d);
        assert!((all[2].bounds.min.x - 60.0).abs() < 1e-9 && (all[2].bounds.max.x - 90.0).abs() < 1e-9);
        assert!((all[0].bounds.min.x + 1.5).abs() < 1e-9 && (all[0].bounds.max.x - 31.5).abs() < 1e-9);
        assert!((all[0].bounds.min.y + 1.5).abs() < 1e-9 && (all[0].bounds.max.y - 31.5).abs() < 1e-9);
        assert!((all[1].bounds.min.x - 48.0).abs() < 1e-9 && (all[1].bounds.max.x - 52.0).abs() < 1e-9);
        assert!(
            all.iter()
                .all(|it| it.pinned && it.stops && it.cut && it.cut_before && !it.carried)
        );
    }
}
