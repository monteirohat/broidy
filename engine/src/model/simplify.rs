//! Making a whole design simpler to sew: fewer threads, nothing too
//! small to sew well, lines joined end to end, shapes of one thread made
//! one, and what's left put in a group for each thread.

use super::color::{Color, Spool};
use super::design::{Design, Object, ObjectId};
use super::reshape::CleanUp;
use super::shape::Pathfinder;
use super::stitch::Stitch;
use crate::geom::{Area, Point, polyline};

/// What [`Design::simplify`] does. Each part is done only where it's
/// asked for, in the order they're listed here.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Simplify {
    /// As many threads as this at the most: while there are more, the
    /// two that look most alike become one, the one more is sewn in.
    pub threads: Option<usize>,
    /// Objects smaller than this, mm, are taken out: neither as wide
    /// nor as tall.
    pub smallest: Option<f64>,
    /// Lines sewn alike whose ends are within this of each other, mm,
    /// are joined into one.
    pub join: Option<f64>,
    /// Shapes that touch or overlap are made one shape.
    pub unite: Unite,
    /// The loose objects of each thread are put in a group named after
    /// it.
    pub group: bool,
}

/// Which shapes that touch are made one (see [`Simplify::unite`]).
/// Satin isn't united: two columns made one shape are sewn worse than
/// they were apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unite {
    #[default]
    Off,
    /// Those in the same thread sewn in every way the same.
    Alike,
    /// Those in the same thread and the same kind of stitch, whatever
    /// else of it differs: the one sewn later says how.
    SameThread,
}

/// What a design was made simpler by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Simplified {
    /// How many threads fewer it's sewn in.
    pub threads: usize,
    /// How many objects were too small and are gone.
    pub small: usize,
    /// How many lines were joined to another.
    pub joined: usize,
    /// How many shapes were taken into another.
    pub united: usize,
    /// How many groups were made.
    pub groups: usize,
}

impl Simplified {
    pub fn is_empty(&self) -> bool {
        *self == Simplified::default()
    }
}

/// A line counts for this much cloth for each mm of its length, mm²,
/// when threads are weighed against each other.
const LINE_WEIGHT: f64 = 0.5;

impl Object {
    /// The threads the object is sewn in.
    pub(crate) fn sewn_in(&self) -> Vec<Color> {
        match &self.stitch {
            Stitch::Tartan(tartan) => tartan.threads(),
            Stitch::Satin(satin) => satin.threads(self.thread),
            _ => vec![self.thread],
        }
    }

    /// Sews in `to` what was sewn in `from`. Whether anything was.
    fn rethread(&mut self, from: Color, to: Color, spool: &Option<Spool>) -> bool {
        let mut any = false;
        let mut change = |thread: &mut Color| {
            if *thread == from {
                *thread = to;
                any = true;
            }
        };
        match &mut self.stitch {
            Stitch::Tartan(tartan) => tartan.sett.iter_mut().for_each(|stripe| change(&mut stripe.color)),
            Stitch::Satin(satin) => satin.colors.iter_mut().for_each(&mut change),
            _ => {}
        }
        if self.thread == from {
            self.thread = to;
            self.spool = spool.clone();
            any = true;
        }
        any
    }

    /// How much of the design is this object's, for weighing its
    /// thread: the cloth it covers, or a share of its length.
    fn weight(&self) -> f64 {
        match self.covered() {
            Some(area) => area.area(),
            None => {
                LINE_WEIGHT
                    * self
                        .path
                        .flatten(0.1)
                        .iter()
                        .map(|l| polyline::length(&l.points))
                        .sum::<f64>()
            }
        }
    }

    /// The two ends of the object's line, where it's one open line and
    /// nothing else.
    fn line_ends(&self) -> Option<[Point; 2]> {
        match &self.path.subpaths[..] {
            [line] if !line.closed && !line.segments.is_empty() => Some([line.start, line.end()]),
            _ => None,
        }
    }
}

impl Design {
    /// Whether simplifying may change this object: it's sewn, it isn't
    /// locked, and it isn't one whose stitches were set by hand.
    fn simplified(&self, object: &Object) -> bool {
        self.is_sewn(object) && !self.is_locked(object) && object.stitches.is_none()
    }

    /// Whether sewing `moved` at the other end of the objects sewn after
    /// `from` and before `to` would change the piece: one of them lies
    /// where `moved` does and isn't sewn as it is, in its thread (which
    /// is on top would change), or the machine stops after one of them,
    /// or in it for an appliqué's cloth (`moved` would be sewn on the
    /// other side of the pause).
    fn between(&self, from: usize, to: usize, moved: usize) -> bool {
        let moved = &self.objects[moved];
        let bounds = moved.bounds();
        self.objects[from + 1..to]
            .iter()
            .filter(|other| self.is_sewn(other))
            .any(|other| {
                other.stop_after
                    || matches!(other.stitch, Stitch::Applique(_))
                    || (other.sewn_in() != vec![moved.thread] || other.stitch != moved.stitch)
                        && other.bounds().intersects(&bounds)
            })
    }

    /// Makes the design simpler to sew (see [`Simplify`]), and says by
    /// how much. Hidden and locked objects are left as they are, and so
    /// are those whose stitches were set by hand.
    pub fn simplify(&mut self, how: &Simplify) -> Simplified {
        let mut done = Simplified::default();
        if let Some(most) = how.threads {
            done.threads = self.fewer_threads(most.max(1));
        }
        if let Some(smallest) = how.smallest.filter(|s| *s > 0.0) {
            let only: Vec<ObjectId> = (self.objects.iter())
                .filter(|o| self.simplified(o))
                .map(|o| o.id)
                .collect();
            if !only.is_empty() {
                let what = CleanUp {
                    stray: true,
                    specks: Some(smallest),
                    points: None,
                };
                let cleaned = self.clean_up(&what, &only);
                done.small = cleaned.specks;
            }
        }
        if let Some(reach) = how.join.filter(|r| *r >= 0.0) {
            done.joined = self.join_lines(reach);
        }
        if how.unite != Unite::Off {
            done.united = self.unite_shapes(how.unite);
        }
        if how.group {
            done.groups = self.group_by_thread();
        }
        done
    }

    /// Brings the design down to `most` threads, and says how many
    /// fewer that is. A thread that a locked object is sewn in stays.
    fn fewer_threads(&mut self, most: usize) -> usize {
        // Each thread: how much is sewn in it, and whether it may go.
        let mut threads: Vec<(Color, f64, bool)> = Vec::new();
        for object in self.sewn() {
            let free = self.simplified(object);
            let own = object.sewn_in();
            let share = object.weight() / own.len().max(1) as f64;
            for thread in own {
                match threads.iter_mut().find(|(t, ..)| *t == thread) {
                    Some(found) => {
                        found.1 += share;
                        found.2 &= free;
                    }
                    None => threads.push((thread, share, free)),
                }
            }
        }
        let mut fewer = 0;
        while threads.len() > most {
            // The two most alike, of which one may go: the one less is
            // sewn in, if it may.
            let mut best: Option<(f64, usize, usize)> = None;
            for i in 0..threads.len() {
                for j in i + 1..threads.len() {
                    let (a, b) = (threads[i], threads[j]);
                    let (gone, kept) = match (a.2, b.2) {
                        (false, false) => continue,
                        (true, false) => (i, j),
                        (false, true) => (j, i),
                        (true, true) if a.1 < b.1 => (i, j),
                        (true, true) => (j, i),
                    };
                    let apart = crate::threads::difference(a.0, b.0);
                    if best.is_none_or(|(least, ..)| apart < least) {
                        best = Some((apart, gone, kept));
                    }
                }
            }
            let Some((_, gone, kept)) = best else { break };
            let (from, to) = (threads[gone].0, threads[kept].0);
            let spool = (self.sewn())
                .find(|o| o.thread == to && o.spool.is_some())
                .and_then(|o| o.spool.clone());
            let free: Vec<ObjectId> = (self.objects.iter())
                .filter(|o| self.simplified(o))
                .map(|o| o.id)
                .collect();
            for object in self.objects.iter_mut().filter(|o| free.contains(&o.id)) {
                object.rethread(from, to, &spool);
            }
            threads[kept].1 += threads[gone].1;
            threads.remove(gone);
            fewer += 1;
        }
        fewer
    }

    /// Joins lines sewn alike, in the same thread, whose ends are within
    /// `reach` of each other, and says how many were joined to another.
    /// A line takes in the one nearest it, sewn later, and is still
    /// where it was in the sewing order; not where that would change
    /// what's on top, nor across a pause.
    fn join_lines(&mut self, reach: f64) -> usize {
        let mut joined = 0;
        let mut at = 0;
        while at < self.objects.len() {
            let a = &self.objects[at];
            let (Some(ends), true) = (
                a.line_ends(),
                self.simplified(a) && a.lettering.is_none() && !a.stop_after,
            ) else {
                at += 1;
                continue;
            };
            let mut nearest: Option<(f64, usize)> = None;
            for (place, b) in self.objects.iter().enumerate().skip(at + 1) {
                if b.thread != a.thread || b.stitch != a.stitch || b.layer != a.layer {
                    continue;
                }
                if !self.simplified(b) || b.lettering.is_some() || b.stop_after {
                    continue;
                }
                let Some(others) = b.line_ends() else { continue };
                let gap = (ends.iter())
                    .flat_map(|p| others.map(|q| p.distance(q)))
                    .fold(f64::INFINITY, f64::min);
                if gap <= reach && nearest.is_none_or(|(least, _)| gap < least) && !self.between(at, place, place) {
                    nearest = Some((gap, place));
                }
            }
            let (a, b) = (a.id, nearest.map(|(_, place)| self.objects[place].id));
            match b.and_then(|b| self.join(a, b)) {
                // (And again: the line has a new end.)
                Some(_) => joined += 1,
                None => at += 1,
            }
        }
        joined
    }

    /// Makes one shape of those that touch or overlap and are sewn
    /// alike (see [`Unite`]), and says how many were taken into another.
    /// A shape is taken into the first one sewn after it that it
    /// touches, where that one is in the sewing order; not where that
    /// would change what's on top, nor across a pause.
    fn unite_shapes(&mut self, which: Unite) -> usize {
        let united = |object: &Object| {
            (!matches!(object.stitch, Stitch::Satin(_)) && !object.stop_after && !object.keep)
                .then(|| object.shape())
                .flatten()
        };
        let mut done = 0;
        let mut at = 0;
        while at < self.objects.len() {
            let a = &self.objects[at];
            let Some(area) = Some(a).filter(|a| self.simplified(a)).and_then(united) else {
                at += 1;
                continue;
            };
            let bounds = area.bounds();
            let mut into: Option<ObjectId> = None;
            for (place, b) in self.objects.iter().enumerate().skip(at + 1) {
                let alike = match which {
                    Unite::Alike => b.stitch == a.stitch && b.fill_rule == a.fill_rule,
                    _ => std::mem::discriminant(&b.stitch) == std::mem::discriminant(&a.stitch),
                };
                if b.thread != a.thread || !alike || b.layer != a.layer || !self.simplified(b) {
                    continue;
                }
                if !b.bounds().intersects(&bounds) {
                    continue;
                }
                let Some(other) = united(b) else { continue };
                if touch(&area, &other) {
                    if !self.between(at, place, at) {
                        into = Some(b.id);
                    }
                    break;
                }
            }
            let a = a.id;
            match into.and_then(|b| self.pathfinder(&[a, b], Pathfinder::Unite)) {
                // (What was at this place is gone: the next is here now.)
                Some(_) => done += 1,
                None => at += 1,
            }
        }
        done
    }

    /// Puts the objects of each thread that aren't in a group into one
    /// named after the thread, where there are two or more of them, and
    /// says how many groups that made.
    fn group_by_thread(&mut self) -> usize {
        let mut threads: Vec<(Color, String, Vec<ObjectId>)> = Vec::new();
        for object in self.objects.iter().filter(|o| self.simplified(o) && o.group.is_none()) {
            match threads.iter_mut().find(|(thread, ..)| *thread == object.thread) {
                Some((_, name, ids)) => {
                    ids.push(object.id);
                    if name.is_empty() {
                        *name = object.spool.as_ref().map(Spool::label).unwrap_or_default();
                    }
                }
                None => threads.push((
                    object.thread,
                    object.spool.as_ref().map(Spool::label).unwrap_or_default(),
                    vec![object.id],
                )),
            }
        }
        let mut made = 0;
        for (thread, name, ids) in threads {
            if ids.len() < 2 {
                continue;
            }
            let name = if name.is_empty() { thread.to_hex() } else { name };
            made += usize::from(self.group(&ids, name).is_some());
        }
        made
    }
}

/// Whether two shapes touch or overlap: together they're fewer pieces
/// than they are apart.
fn touch(a: &Area, b: &Area) -> bool {
    a.union(b).polygons.len() < a.polygons.len() + b.polygons.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, Rect, pt};
    use crate::model::{FillStitch, RunStitch, SatinStitch, StitchRun};
    use crate::stitch::Layer;

    const NAVY: Color = Color::rgb(0x1d, 0x2f, 0x5f);
    const BLUE: Color = Color::rgb(0x22, 0x36, 0x6c);
    const RED: Color = Color::rgb(0xc8, 0x20, 0x20);

    fn fill(x: f64, y: f64, w: f64, h: f64, thread: Color) -> Object {
        let path = Path::rect(Rect::new(pt(x, y), pt(x + w, y + h)));
        Object::new(path, Stitch::Fill(FillStitch::default()), thread)
    }

    fn line(points: &[(f64, f64)], thread: Color) -> Object {
        let points: Vec<Point> = points.iter().map(|&(x, y)| pt(x, y)).collect();
        Object::new(
            Path::polyline(&points, false),
            Stitch::Run(RunStitch::default()),
            thread,
        )
    }

    #[test]
    fn the_threads_most_alike_become_the_one_more_is_sewn_in() {
        let mut d = Design::new("t");
        let navy = d.add(fill(0.0, 0.0, 30.0, 30.0, NAVY));
        let blue = d.add(fill(40.0, 0.0, 5.0, 5.0, BLUE));
        let red = d.add(fill(0.0, 40.0, 10.0, 10.0, RED));
        let how = Simplify {
            threads: Some(2),
            ..Simplify::default()
        };
        let done = d.simplify(&how);
        assert_eq!((done.threads, d.threads()), (1, vec![NAVY, RED]));
        assert_eq!(d.object(blue).unwrap().thread, NAVY);
        // There are no more than were asked for already.
        assert!(d.simplify(&how).is_empty());
        // A locked object's thread stays, however little is sewn in it.
        let mut d = Design::new("t");
        d.add(fill(0.0, 0.0, 30.0, 30.0, NAVY));
        let mut small = fill(40.0, 0.0, 5.0, 5.0, BLUE);
        small.locked = true;
        d.add(small);
        d.simplify(&Simplify {
            threads: Some(1),
            ..Simplify::default()
        });
        assert_eq!(d.threads(), vec![BLUE]);
        let _ = (navy, red);
    }

    #[test]
    fn what_is_too_small_is_taken_out() {
        let mut d = Design::new("t");
        let big = d.add(fill(0.0, 0.0, 30.0, 30.0, NAVY));
        d.add(fill(40.0, 0.0, 1.5, 1.0, NAVY));
        d.add(line(&[(0.0, 40.0), (1.0, 40.5)], RED));
        let mut set = fill(50.0, 0.0, 1.0, 1.0, NAVY);
        set.locked = true;
        let locked = d.add(set);
        let done = d.simplify(&Simplify {
            smallest: Some(2.0),
            ..Simplify::default()
        });
        assert_eq!(done.small, 2);
        let left: Vec<ObjectId> = d.objects.iter().map(|o| o.id).collect();
        assert_eq!(left, vec![big, locked]);
    }

    #[test]
    fn lines_whose_ends_are_near_are_joined() {
        let mut d = Design::new("t");
        let a = d.add(line(&[(0.0, 0.0), (10.0, 0.0)], NAVY));
        d.add(line(&[(10.5, 0.2), (20.0, 0.0)], NAVY));
        d.add(line(&[(30.0, 10.0), (20.3, 0.0)], NAVY));
        let far = d.add(line(&[(40.0, 0.0), (50.0, 0.0)], NAVY));
        let other = d.add(line(&[(0.0, 0.5), (-10.0, 0.5)], RED));
        let done = d.simplify(&Simplify {
            join: Some(1.0),
            ..Simplify::default()
        });
        assert_eq!(done.joined, 2);
        let left: Vec<ObjectId> = d.objects.iter().map(|o| o.id).collect();
        assert_eq!(left, vec![a, far, other]);
        let joined = d.object(a).unwrap();
        assert_eq!(joined.path.subpaths.len(), 1);
        assert_eq!(joined.line_ends(), Some([pt(0.0, 0.0), pt(30.0, 10.0)]));
    }

    #[test]
    fn nothing_is_joined_or_united_past_what_it_would_change() {
        let satin = |points: &[(f64, f64)]| {
            let mut satin = line(points, NAVY);
            satin.stitch = Stitch::Satin(SatinStitch::of_width(2.0));
            satin
        };
        let both = Simplify {
            join: Some(1.0),
            unite: Unite::Alike,
            ..Simplify::default()
        };
        // A satin in the same thread sewn after the first line and the
        // first shape, under the second line and over the first shape:
        // joined or united, what's on top would change.
        let mut d = Design::new("t");
        d.add(line(&[(0.0, 0.0), (10.0, 0.0)], NAVY));
        d.add(satin(&[(15.0, -5.0), (15.0, 5.0)]));
        d.add(line(&[(10.5, 0.2), (20.0, 0.0)], NAVY));
        d.add(fill(0.0, 20.0, 20.0, 20.0, NAVY));
        d.add(satin(&[(5.0, 15.0), (5.0, 45.0)]));
        d.add(fill(15.0, 25.0, 20.0, 20.0, NAVY));
        assert!(d.simplify(&both).is_empty());
        // A stop after something far off between them: joined or united,
        // what was sewn before the pause would be sewn after it.
        let mut d = Design::new("t");
        d.add(line(&[(0.0, 0.0), (10.0, 0.0)], NAVY));
        let mut paused = line(&[(80.0, 0.0), (90.0, 0.0)], NAVY);
        paused.stop_after = true;
        d.add(paused);
        d.add(line(&[(10.5, 0.2), (20.0, 0.0)], NAVY));
        d.add(fill(0.0, 20.0, 20.0, 20.0, NAVY));
        let mut paused = fill(80.0, 20.0, 5.0, 5.0, NAVY);
        paused.stop_after = true;
        d.add(paused);
        d.add(fill(15.0, 25.0, 20.0, 20.0, NAVY));
        assert!(d.simplify(&both).is_empty());
        // Neither there: the lines are joined, and the shapes made one.
        let mut d = Design::new("t");
        d.add(line(&[(0.0, 0.0), (10.0, 0.0)], NAVY));
        d.add(line(&[(10.5, 0.2), (20.0, 0.0)], NAVY));
        d.add(fill(0.0, 20.0, 20.0, 20.0, NAVY));
        d.add(fill(15.0, 25.0, 20.0, 20.0, NAVY));
        let done = d.simplify(&both);
        assert_eq!((done.joined, done.united), (1, 1));
    }

    #[test]
    fn shapes_that_touch_are_made_one_where_nothing_between_would_show() {
        let how = Simplify {
            unite: Unite::Alike,
            ..Simplify::default()
        };
        let mut d = Design::new("t");
        d.add(fill(0.0, 0.0, 20.0, 20.0, NAVY));
        let apart = d.add(fill(60.0, 0.0, 20.0, 20.0, NAVY));
        let front = d.add(fill(15.0, 5.0, 20.0, 20.0, NAVY));
        let done = d.simplify(&how);
        assert_eq!(done.united, 1);
        let left: Vec<ObjectId> = d.objects.iter().map(|o| o.id).collect();
        assert_eq!(left, vec![apart, front]);
        assert!((d.object(front).unwrap().area().area() - 725.0).abs() < 2.0);

        // A red shape sewn between the two, on top of the first: with
        // the first sewn later it would be underneath.
        let mut d = Design::new("t");
        d.add(fill(0.0, 0.0, 20.0, 20.0, NAVY));
        d.add(fill(5.0, 5.0, 5.0, 5.0, RED));
        d.add(fill(15.0, 5.0, 20.0, 20.0, NAVY));
        assert!(d.simplify(&how).is_empty());

        // Sewn at another angle they're alike only by their thread, and
        // the later says how they're sewn as one.
        let mut d = Design::new("t");
        d.add(fill(0.0, 0.0, 20.0, 20.0, NAVY));
        let mut turned = fill(15.0, 5.0, 20.0, 20.0, NAVY);
        turned.stitch = Stitch::Fill(FillStitch {
            angle: 45.0,
            ..FillStitch::default()
        });
        let turned = d.add(turned);
        assert!(d.simplify(&how).is_empty());
        let done = d.simplify(&Simplify {
            unite: Unite::SameThread,
            ..Simplify::default()
        });
        assert_eq!((done.united, d.objects.len()), (1, 1));
        assert!(matches!(&d.object(turned).unwrap().stitch, Stitch::Fill(f) if f.angle == 45.0));
    }

    #[test]
    fn each_threads_loose_objects_are_grouped_and_hand_set_stitches_are_left() {
        let mut d = Design::new("t");
        let a = d.add(fill(0.0, 0.0, 20.0, 20.0, NAVY));
        let b = d.add(fill(30.0, 0.0, 20.0, 20.0, NAVY));
        let alone = d.add(fill(60.0, 0.0, 20.0, 20.0, RED));
        let set = d.add(fill(18.0, 0.0, 14.0, 20.0, NAVY));
        d.set_stitches(set, vec![StitchRun::of(vec![pt(18.0, 5.0), pt(21.0, 5.0)], Layer::Top)])
            .unwrap();
        let done = d.simplify(&Simplify {
            unite: Unite::Alike,
            group: true,
            ..Simplify::default()
        });
        assert_eq!((done.united, done.groups), (0, 1));
        let group = d.object(a).unwrap().group.unwrap();
        assert_eq!(d.group_info(group).unwrap().name, "#1d2f5f");
        assert_eq!(d.object(b).unwrap().group, Some(group));
        assert_eq!(
            (d.object(alone).unwrap().group, d.object(set).unwrap().group),
            (None, None)
        );
        assert!(d.object(set).unwrap().own_stitches().is_some());
    }
}
