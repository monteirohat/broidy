//! Objects put in place: lined up, spread out evenly, centred in the
//! hoop, sized to it, repeated.
//!
//! A group moves as one thing, and nothing locked is moved.

use super::design::{Design, Object, ObjectId};
use crate::geom::{Point, Rect, Transform};

/// The edge, or the middle, things are lined up by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AlignBy {
    Left,
    /// Their middles, across.
    Center,
    Right,
    Top,
    /// Their middles, up and down.
    Middle,
    Bottom,
}

/// What things are lined up with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AlignTo {
    /// The box round them all.
    #[default]
    Selection,
    /// The hoop.
    Hoop,
    /// One of them, which stays where it is.
    Object(ObjectId),
}

/// How things are spread out evenly, the first and last where they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Distribute {
    /// Their left edges the same distance apart; and so on.
    Lefts,
    Centers,
    Rights,
    Tops,
    Middles,
    Bottoms,
    /// The same gap between each and the next, across.
    GapsAcross,
    /// The same, up and down.
    GapsDown,
}

/// The most copies made at once.
const MOST_COPIES: usize = 1000;

impl Object {
    /// The box round what the object sews: round a satin's width, and
    /// not only its middle line.
    pub fn extent(&self) -> Rect {
        self.covered().map_or_else(|| self.bounds(), |area| area.bounds())
    }
}

impl Design {
    /// What `ids` are, as things that move: each a group whole (the
    /// outermost an object is in) or an object on its own, with the box
    /// round it. Nothing with a locked object in it is one.
    fn movers(&self, ids: &[ObjectId]) -> Vec<(Vec<ObjectId>, Rect)> {
        let mut seen: Vec<ObjectId> = Vec::new();
        let mut movers = Vec::new();
        for &id in ids {
            if seen.contains(&id) || self.object(id).is_none() {
                continue;
            }
            let members = match self.outermost_group(id) {
                Some(group) => self.group_objects(group),
                None => vec![id],
            };
            seen.extend(&members);
            let objects: Vec<&Object> = members.iter().filter_map(|&m| self.object(m)).collect();
            if objects.iter().any(|o| self.is_locked(o)) {
                continue;
            }
            let round = objects.iter().fold(Rect::EMPTY, |all, o| all.union(o.extent()));
            if !round.is_empty() {
                movers.push((members, round));
            }
        }
        movers
    }

    fn shift(&mut self, ids: &[ObjectId], by: Point) -> bool {
        if by.length() < 1e-9 {
            return false;
        }
        for &id in ids {
            if let Some(object) = self.object_mut(id) {
                object.transform(Transform::translate(by));
            }
        }
        true
    }

    /// Lines `ids` up by an edge or by their middles. False, where
    /// nothing had to move.
    pub fn align(&mut self, ids: &[ObjectId], by: AlignBy, to: AlignTo) -> bool {
        let movers = self.movers(ids);
        let with = match to {
            AlignTo::Selection => movers.iter().fold(Rect::EMPTY, |all, (_, round)| all.union(*round)),
            AlignTo::Hoop => self.hoop.rect(),
            AlignTo::Object(key) => match movers.iter().find(|(members, _)| members.contains(&key)) {
                Some((_, round)) => *round,
                None => return false,
            },
        };
        if with.is_empty() {
            return false;
        }
        let mut moved = false;
        for (members, round) in movers {
            let by = match by {
                AlignBy::Left => Point::new(with.min.x - round.min.x, 0.0),
                AlignBy::Center => Point::new(with.center().x - round.center().x, 0.0),
                AlignBy::Right => Point::new(with.max.x - round.max.x, 0.0),
                AlignBy::Top => Point::new(0.0, with.min.y - round.min.y),
                AlignBy::Middle => Point::new(0.0, with.center().y - round.center().y),
                AlignBy::Bottom => Point::new(0.0, with.max.y - round.max.y),
            };
            moved |= self.shift(&members, by);
        }
        moved
    }

    /// Spreads `ids` out evenly between the first and the last of them,
    /// which stay. False, of fewer than three, or where they were even
    /// already.
    pub fn distribute(&mut self, ids: &[ObjectId], by: Distribute) -> bool {
        let mut movers = self.movers(ids);
        if movers.len() < 3 {
            return false;
        }
        let down = matches!(
            by,
            Distribute::Tops | Distribute::Middles | Distribute::Bottoms | Distribute::GapsDown
        );
        let low = |round: &Rect| if down { round.min.y } else { round.min.x };
        let high = |round: &Rect| if down { round.max.y } else { round.max.x };
        // Where on each the even spacing is measured from.
        let mark = |round: &Rect| {
            let (low, high) = (low(round), high(round));
            match by {
                Distribute::Lefts | Distribute::Tops => low,
                Distribute::Rights | Distribute::Bottoms => high,
                _ => (low + high) / 2.0,
            }
        };
        movers.sort_by(|a, b| mark(&a.1).total_cmp(&mark(&b.1)));
        let n = movers.len();
        let (first, last) = (movers[0].1, movers[n - 1].1);
        let gaps = matches!(by, Distribute::GapsAcross | Distribute::GapsDown);
        let filled: f64 = movers.iter().map(|(_, round)| high(round) - low(round)).sum();
        let gap = (high(&last) - low(&first) - filled) / (n - 1) as f64;
        let step = (mark(&last) - mark(&first)) / (n - 1) as f64;
        let mut moved = false;
        let mut edge = high(&first);
        for (k, (members, round)) in movers.into_iter().enumerate().take(n - 1).skip(1) {
            let by = if gaps {
                let by = edge + gap - low(&round);
                edge = high(&round) + by;
                by
            } else {
                mark(&first) + step * k as f64 - mark(&round)
            };
            moved |= self.shift(&members, if down { Point::new(0.0, by) } else { Point::new(by, 0.0) });
        }
        moved
    }

    /// Puts `ids`, together as they are, in the middle of the hoop; or
    /// the whole design, with none said (what's hidden or locked too,
    /// so nothing in it moves against the rest). False, where it was
    /// there already or there's nothing to move.
    pub fn center_in_hoop(&mut self, ids: &[ObjectId]) -> bool {
        let (members, round) = if ids.is_empty() {
            (self.objects.iter().map(|o| o.id).collect(), self.bounds())
        } else {
            let movers = self.movers(ids);
            let round = movers.iter().fold(Rect::EMPTY, |all, (_, round)| all.union(*round));
            (
                movers
                    .into_iter()
                    .flat_map(|(members, _)| members)
                    .collect::<Vec<ObjectId>>(),
                round,
            )
        };
        if round.is_empty() {
            return false;
        }
        let by = self.hoop.rect().center() - round.center();
        let moved = self.shift(&members, by);
        // (The whole design takes what it was drawn over along.)
        if moved && ids.is_empty() {
            for reference in &mut self.references {
                reference.transform(Transform::translate(by));
            }
        }
        moved
    }

    /// Makes the whole design the size that just goes in the hoop, with
    /// `spare` mm to spare at each side, and puts it in the middle:
    /// bigger or smaller, the same shape. Stitches aren't stretched:
    /// they're worked out again for the new size. The pictures it was
    /// drawn over go with it. False, of a design
    /// with nothing in it, or no room in the hoop.
    pub fn fit_in_hoop(&mut self, spare: f64) -> bool {
        let (round, hoop) = (self.bounds(), self.hoop.rect());
        let room = (hoop.width() - 2.0 * spare, hoop.height() - 2.0 * spare);
        if round.is_empty() || round.width().max(round.height()) < 1e-6 || room.0 <= 0.0 || room.1 <= 0.0 {
            return false;
        }
        let across = if round.width() > 1e-9 {
            room.0 / round.width()
        } else {
            f64::INFINITY
        };
        let down = if round.height() > 1e-9 {
            room.1 / round.height()
        } else {
            f64::INFINITY
        };
        let scale = across.min(down);
        let t = Transform::translate(hoop.center() - round.center())
            .then_first(Transform::scale(scale, scale).about(round.center()));
        for object in &mut self.objects {
            object.transform(t);
        }
        for reference in &mut self.references {
            reference.transform(t);
        }
        true
    }

    /// Makes `copies` copies of `ids`, each moved, turned or resized by
    /// `step` from the one before (the first, from the objects
    /// themselves), sewn after everything else, copy by copy. The new
    /// objects' ids.
    pub fn repeat(&mut self, ids: &[ObjectId], step: Transform, copies: usize) -> Vec<ObjectId> {
        let mut last: Vec<Object> = (self.objects.iter()).filter(|o| ids.contains(&o.id)).cloned().collect();
        let mut made = Vec::new();
        for _ in 0..copies.min(MOST_COPIES) {
            for object in &mut last {
                object.transform(step);
                object.locked = false;
                made.push(self.add(object.clone()));
            }
        }
        made
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, pt};
    use crate::model::{Color, FillStitch, Hoop, SatinStitch, Stitch};

    fn boxed(x: f64, y: f64, w: f64, h: f64) -> Object {
        let path = Path::rect(Rect::new(pt(x, y), pt(x + w, y + h)));
        Object::new(path, Stitch::Fill(FillStitch::default()), Color::BLACK)
    }

    fn at(d: &Design, id: ObjectId) -> Rect {
        d.object(id).unwrap().extent()
    }

    #[test]
    fn things_are_lined_up_with_each_other_the_hoop_or_one_of_them() {
        let mut d = Design::new("align");
        let a = d.add(boxed(0.0, 0.0, 10.0, 10.0));
        let b = d.add(boxed(20.0, 5.0, 20.0, 20.0));
        let c = d.add(boxed(-30.0, 40.0, 4.0, 4.0));
        assert!(d.align(&[a, b, c], AlignBy::Left, AlignTo::Selection));
        assert!([a, b, c].iter().all(|&id| at(&d, id).min.x == -30.0));
        assert!(!d.align(&[a, b, c], AlignBy::Left, AlignTo::Selection));
        assert!(d.align(&[a, b], AlignBy::Middle, AlignTo::Object(b)));
        assert_eq!((at(&d, a).center().y, at(&d, b).min.y), (15.0, 5.0));
        d.hoop = Hoop {
            width: 100.0,
            height: 100.0,
        };
        assert!(d.align(&[c], AlignBy::Right, AlignTo::Hoop));
        assert_eq!(at(&d, c).max.x, 50.0);
        assert!(d.align(&[c], AlignBy::Bottom, AlignTo::Hoop) && at(&d, c).max.y == 50.0);
        assert!(d.align(&[a, b], AlignBy::Center, AlignTo::Selection) && at(&d, a).center().x == at(&d, b).center().x);
        assert!(d.align(&[a, c], AlignBy::Top, AlignTo::Selection) && at(&d, a).min.y == at(&d, c).min.y);
        assert!(!d.align(&[a], AlignBy::Left, AlignTo::Object(b)));
    }

    #[test]
    fn a_group_moves_as_one_and_nothing_locked_moves() {
        let mut d = Design::new("group");
        let a = d.add(boxed(0.0, 0.0, 10.0, 10.0));
        let b = d.add(boxed(15.0, 0.0, 10.0, 10.0));
        let c = d.add(boxed(100.0, 0.0, 10.0, 10.0));
        d.group(&[a, b], "pair");
        // Named by one of its two, the pair goes to the right together.
        assert!(d.align(&[a, c], AlignBy::Right, AlignTo::Selection));
        assert_eq!((at(&d, a).min.x, at(&d, b).max.x), (85.0, 110.0));
        d.object_mut(c).unwrap().locked = true;
        assert!(d.align(&[a, c], AlignBy::Left, AlignTo::Hoop));
        assert_eq!(at(&d, c).min.x, 100.0);
        // A satin's width is part of what's lined up.
        let line = Path::line(pt(0.0, 50.0), pt(0.0, 70.0));
        let column = d.add(Object::new(
            line,
            Stitch::Satin(SatinStitch::of_width(4.0)),
            Color::BLACK,
        ));
        assert!(d.align(&[column], AlignBy::Left, AlignTo::Hoop));
        assert!((d.object(column).unwrap().bounds().min.x - (d.hoop.rect().min.x + 2.0)).abs() < 1e-6);
    }

    #[test]
    fn things_are_spread_out_evenly_between_the_first_and_last() {
        let mut d = Design::new("spread");
        let a = d.add(boxed(0.0, 0.0, 10.0, 10.0));
        let b = d.add(boxed(12.0, 3.0, 20.0, 10.0));
        let c = d.add(boxed(90.0, 50.0, 10.0, 10.0));
        assert!(!d.distribute(&[a, c], Distribute::Lefts));
        assert!(d.distribute(&[c, a, b], Distribute::Lefts));
        assert_eq!((at(&d, a).min.x, at(&d, b).min.x, at(&d, c).min.x), (0.0, 45.0, 90.0));
        assert!(d.distribute(&[a, b, c], Distribute::GapsAcross));
        assert_eq!((at(&d, b).min.x, at(&d, b).max.x), (40.0, 60.0));
        assert!(!d.distribute(&[a, b, c], Distribute::GapsAcross));
        assert!(d.distribute(&[a, b, c], Distribute::Middles) && at(&d, b).center().y == 30.0);
        assert!(d.distribute(&[a, b, c], Distribute::Rights) && at(&d, b).max.x == 55.0);
        // (Its middle half way down, the gaps above and below it are even.)
        assert!(!d.distribute(&[a, b, c], Distribute::GapsDown));
        assert_eq!((at(&d, b).min.y, at(&d, b).max.y), (25.0, 35.0));
    }

    #[test]
    fn a_design_is_centred_in_the_hoop_and_sized_to_it() {
        let mut d = Design::new("fit");
        d.hoop = Hoop {
            width: 100.0,
            height: 100.0,
        };
        let a = d.add(boxed(10.0, 10.0, 20.0, 10.0));
        let b = d.add(boxed(30.0, 20.0, 20.0, 10.0));
        assert!(d.center_in_hoop(&[]));
        assert_eq!((at(&d, a).min, at(&d, b).max), (pt(-20.0, -10.0), pt(20.0, 10.0)));
        assert!(!d.center_in_hoop(&[]));
        assert!(d.center_in_hoop(&[a]) && at(&d, a).center() == pt(0.0, 0.0) && at(&d, b).max == pt(20.0, 10.0));
        d.object_mut(a)
            .unwrap()
            .transform(Transform::translate(pt(-10.0, -5.0)));
        // 40 by 20 in 100 by 100 with 5 to spare each side: 90 by 45.
        assert!(d.fit_in_hoop(5.0));
        let round = d.bounds();
        assert!((round.width() - 90.0).abs() < 1e-9 && (round.height() - 45.0).abs() < 1e-9);
        assert!(round.center().length() < 1e-9);
        assert!(!d.fit_in_hoop(60.0) && !Design::new("empty").fit_in_hoop(5.0));
    }

    #[test]
    fn copies_are_made_each_a_step_from_the_last() {
        let mut d = Design::new("repeat");
        let a = d.add(boxed(0.0, 0.0, 10.0, 10.0));
        let step = Transform::translate(pt(15.0, 0.0));
        let copies = d.repeat(&[a], step, 3);
        assert_eq!((copies.len(), d.objects.len()), (3, 4));
        let lefts: Vec<f64> = d.objects.iter().map(|o| o.bounds().min.x).collect();
        assert_eq!(lefts, vec![0.0, 15.0, 30.0, 45.0]);
        // Turned a quarter each time, four make a ring.
        let turn = Transform::rotate(std::f64::consts::FRAC_PI_2).about(pt(20.0, 20.0));
        let ring = d.repeat(&[a], turn, 3);
        let last = d.object(ring[2]).unwrap().bounds().center();
        assert!(last.distance(pt(5.0, 35.0)) < 1e-9, "{last:?}");
    }
}
