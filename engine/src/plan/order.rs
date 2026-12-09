//! The order objects are sewn in, bettered: fewer changes of thread,
//! and less distance from each object to the next.
//!
//! Neither changes what the finished piece looks like. An object sewn
//! over another stays after it: two objects whose outlines' boxes come
//! within [`NEAR`] of each other keep the order they have.

use crate::geom::{FLATTEN_TOLERANCE, Point, Rect, polyline};
use crate::model::{Color, Design, Object, ObjectId, Stitch};

/// Objects this close, mm, count as overlapping: thread pulls stitches a
/// little past their outlines.
pub const NEAR: f64 = 1.0;

/// On a cap, a millimetre nearer the brim counts for this much of one
/// nearer the middle, and a change of thread for this share of the
/// hoop's size.
const CAP_UP: f64 = 0.5;
const CAP_CHANGE: f64 = 0.25;

/// What an order is judged by.
struct Seen {
    id: ObjectId,
    /// The thread it's sewn in (a tartan's first).
    thread: Color,
    bounds: Rect,
    /// Whether it's sewn at all: a hidden object keeps its place among
    /// the others without holding any of them back.
    sewn: bool,
    /// For a line: its two ends. Sewn from one, the needle is left at
    /// the other.
    ends: Option<(Point, Point)>,
    /// Points round it, to measure how near it is.
    outline: Vec<Point>,
    /// A cut or a stop is asked for after it, or it has a start or an
    /// end chosen by hand: it's left where it is among its neighbours.
    pinned: bool,
}

fn seen(design: &Design) -> Vec<Seen> {
    design
        .objects
        .iter()
        .map(|o| {
            let flat = o.path.flatten(FLATTEN_TOLERANCE);
            let outline: Vec<Point> = flat.iter().flat_map(|f| f.points.iter().copied()).collect();
            let line = !o.stitch.covers_area() && flat.len() == 1 && !flat[0].closed && flat[0].points.len() >= 2;
            Seen {
                id: o.id,
                thread: thread_of(o),
                bounds: o.bounds().inflated(wide(o) / 2.0),
                sewn: design.is_sewn(o),
                ends: line.then(|| (flat[0].points[0], flat[0].points[flat[0].points.len() - 1])),
                outline,
                pinned: o.trim_after || o.stop_after || o.start.is_some() || o.end.is_some(),
            }
        })
        .collect()
}

fn thread_of(o: &Object) -> Color {
    match &o.stitch {
        Stitch::Tartan(t) => t.sett.first().map_or(o.thread, |s| s.color),
        _ => o.thread,
    }
}

/// How far an object's stitches reach either side of its path.
fn wide(o: &Object) -> f64 {
    match &o.stitch {
        Stitch::Satin(s) if !o.stitch.covers_area() => s.width,
        Stitch::Blanket(b) => b.width.unwrap_or(crate::model::defaults::BLANKET_WIDTH) * 2.0,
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

/// The order that changes thread least: objects of one thread are
/// brought together wherever none of them is sewn over something
/// between. Returned as ids, first sewn first, for [`Design::set_order`].
pub fn fewest_threads(design: &Design) -> Vec<ObjectId> {
    let all = seen(design);
    let held = held_by(&all);
    let mut placed = vec![false; all.len()];
    let mut order: Vec<usize> = Vec::with_capacity(all.len());
    let mut thread: Option<Color> = None;
    while order.len() < all.len() {
        let ready = |i: usize, placed: &[bool]| !placed[i] && held[i].iter().all(|&j| placed[j]);
        // The earliest that can go next in the thread that's on the
        // machine; none: the earliest of any thread.
        let next = (0..all.len())
            .find(|&i| ready(i, &placed) && (!all[i].sewn || Some(all[i].thread) == thread))
            .or_else(|| (0..all.len()).find(|&i| ready(i, &placed)))
            .expect("the first object not yet placed is always ready");
        placed[next] = true;
        if all[next].sewn {
            thread = Some(all[next].thread);
        }
        order.push(next);
    }
    order.into_iter().map(|i| all[i].id).collect()
}

/// The order that carries the needle least far: within each stretch of
/// objects sewn one after another in one thread, each is followed by
/// the nearest that can be. The threads stay in the order they're in.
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
        let thread = all[from..].iter().find(|s| s.sewn).map(|s| s.thread);
        let mut to = from;
        while to < all.len() && (!all[to].sewn || Some(all[to].thread) == thread) {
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
            let other = thread.is_some_and(|t| t != all[i].thread);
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
            thread = Some(all[next].thread);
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
    let threads: Vec<Color> = design.sewn().map(thread_of).collect();
    threads.windows(2).filter(|w| w[0] != w[1]).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, pt};
    use crate::model::{FillStitch, RunStitch};

    const RED: Color = Color::rgb(200, 30, 30);
    const BLUE: Color = Color::rgb(30, 60, 200);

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
}
