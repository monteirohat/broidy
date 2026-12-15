//! Objects put in place: lined up, spread out evenly, centred in the
//! hoop, sized to it, repeated.
//!
//! A group moves as one thing, and nothing locked is moved.

use super::copies::CopyOf;
use super::design::{Design, Object, ObjectId};
use super::reference::ReferenceId;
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

    /// The objects of `ids` that move, and the middle of the box round
    /// them all. None, with nothing among them to move.
    fn moving(&self, ids: &[ObjectId]) -> Option<(Vec<ObjectId>, Point)> {
        let movers = self.movers(ids);
        let round = movers.iter().fold(Rect::EMPTY, |all, (_, round)| all.union(*round));
        if round.is_empty() {
            return None;
        }
        let members = movers.into_iter().flat_map(|(members, _)| members).collect();
        Some((members, round.center()))
    }

    fn reshape(&mut self, ids: &[ObjectId], by: Transform) -> bool {
        for &id in ids {
            if let Some(object) = self.object_mut(id) {
                object.transform(by);
            }
        }
        !ids.is_empty()
    }

    /// Turns `ids` over, together, about the middle of the box round
    /// them all: left to right (`across`, as in a mirror stood beside
    /// them), or top to bottom (as in water under them). What's locked
    /// stays. False, with nothing to turn over.
    pub fn flip(&mut self, ids: &[ObjectId], across: bool) -> bool {
        let Some((members, middle)) = self.moving(ids) else {
            return false;
        };
        let (sx, sy) = if across { (-1.0, 1.0) } else { (1.0, -1.0) };
        self.reshape(&members, Transform::scale(sx, sy).about(middle))
    }

    /// Turns `ids` together by `degrees` (the way a clock's hands go;
    /// less than none, the other way) about the middle of the box round
    /// them all. What's locked stays. False, with nothing to turn.
    pub fn turn(&mut self, ids: &[ObjectId], degrees: f64) -> bool {
        if degrees.abs() < 1e-9 {
            return false;
        }
        let Some((members, middle)) = self.moving(ids) else {
            return false;
        };
        self.reshape(&members, Transform::rotate(degrees.to_radians()).about(middle))
    }

    /// How far `ids` are turned, degrees (see [`Object::angle`]): the
    /// first of them that isn't locked speaks for them all. None, where
    /// they all are.
    pub fn angle_of(&self, ids: &[ObjectId]) -> Option<f64> {
        (ids.iter())
            .filter_map(|&id| self.object(id))
            .find(|object| !self.is_locked(object))
            .map(|object| object.angle)
    }

    /// The objects of `ids` and the reference pictures of `references`
    /// that move, and the middle of the box round them all. A locked
    /// picture stays, as a locked object does. None, with nothing among
    /// them to move.
    fn moving_with(
        &self,
        ids: &[ObjectId],
        references: &[ReferenceId],
    ) -> Option<(Vec<ObjectId>, Vec<ReferenceId>, Rect)> {
        let movers = self.movers(ids);
        let round = movers.iter().fold(Rect::EMPTY, |all, (_, round)| all.union(*round));
        let free = || (self.references.iter()).filter(|r| references.contains(&r.id) && !r.locked);
        let round = free().fold(round, |all, r| all.union(r.bounds()));
        if round.is_empty() {
            return None;
        }
        let members = movers.into_iter().flat_map(|(members, _)| members).collect();
        Some((members, free().map(|r| r.id).collect(), round))
    }

    fn reshape_with(&mut self, ids: &[ObjectId], references: &[ReferenceId], by: Transform) -> bool {
        for reference in (self.references.iter_mut()).filter(|r| references.contains(&r.id)) {
            reference.transform(by);
        }
        self.reshape(ids, by) || !references.is_empty()
    }

    /// Turns `ids` and the reference pictures `references` over,
    /// together, as [`Design::flip`] does objects: about the middle of
    /// the box round them all. What's locked stays.
    pub fn flip_with(&mut self, ids: &[ObjectId], references: &[ReferenceId], across: bool) -> bool {
        let Some((members, pictures, round)) = self.moving_with(ids, references) else {
            return false;
        };
        let (sx, sy) = if across { (-1.0, 1.0) } else { (1.0, -1.0) };
        self.reshape_with(&members, &pictures, Transform::scale(sx, sy).about(round.center()))
    }

    /// Turns `ids` and the reference pictures `references` together by
    /// `degrees`, as [`Design::turn`] does objects: about the middle of
    /// the box round them all. What's locked stays.
    pub fn turn_with(&mut self, ids: &[ObjectId], references: &[ReferenceId], degrees: f64) -> bool {
        if degrees.abs() < 1e-9 {
            return false;
        }
        let Some((members, pictures, round)) = self.moving_with(ids, references) else {
            return false;
        };
        let by = Transform::rotate(degrees.to_radians()).about(round.center());
        self.reshape_with(&members, &pictures, by)
    }

    /// How far `ids` and the reference pictures `references` are
    /// turned, degrees: the first of the objects that isn't locked
    /// speaks for them all (see [`Design::angle_of`]); with none, the
    /// first of the pictures that isn't.
    pub fn angle_with(&self, ids: &[ObjectId], references: &[ReferenceId]) -> Option<f64> {
        self.angle_of(ids).or_else(|| {
            (self.references.iter())
                .find(|r| references.contains(&r.id) && !r.locked)
                .map(|r| r.angle)
        })
    }

    /// Puts `ids` and the reference pictures `references`, together as
    /// they are, in the middle of the hoop. What's locked stays. False,
    /// where they were there already or there's nothing to move (with
    /// none said of either, nothing is: the whole design is
    /// [`Design::center_in_hoop`]'s to move).
    pub fn center_in_hoop_with(&mut self, ids: &[ObjectId], references: &[ReferenceId]) -> bool {
        self.center_in_hoop_by(ids, references, |by| by)
    }

    /// Puts `ids` and the reference pictures `references`, together as
    /// they are, in the hoop's middle one way alone: left to right
    /// (`across`), as far up as they were, or top to bottom, as far
    /// along. What's locked stays. False, where they were there already
    /// or there's nothing to move, as [`Design::center_in_hoop_with`]
    /// has it.
    pub fn center_in_hoop_along(&mut self, ids: &[ObjectId], references: &[ReferenceId], across: bool) -> bool {
        self.center_in_hoop_by(ids, references, |by| {
            if across {
                Point::new(by.x, 0.0)
            } else {
                Point::new(0.0, by.y)
            }
        })
    }

    /// Moves `ids` and `references` toward the hoop's middle by as much
    /// of the way there as `way` keeps.
    fn center_in_hoop_by(
        &mut self,
        ids: &[ObjectId],
        references: &[ReferenceId],
        way: impl Fn(Point) -> Point,
    ) -> bool {
        let Some((members, pictures, round)) = self.moving_with(ids, references) else {
            return false;
        };
        let by = way(self.hoop.rect().center() - round.center());
        if by.length() < 1e-9 {
            return false;
        }
        self.reshape_with(&members, &pictures, Transform::translate(by))
    }

    /// Makes `ids` and the reference pictures `references`, together as
    /// they are, the size that just goes in the hoop, with `spare` mm
    /// to spare at each side, and puts them in its middle: bigger or
    /// smaller, the same shape, as [`Design::fit_in_hoop`] does the
    /// whole design. What's locked stays. False, where they're that
    /// size and there already, or there's nothing to move, or no room
    /// in the hoop.
    pub fn fit_in_hoop_with(&mut self, ids: &[ObjectId], references: &[ReferenceId], spare: f64) -> bool {
        let Some((members, pictures, round)) = self.moving_with(ids, references) else {
            return false;
        };
        let hoop = self.hoop.rect();
        let room = (hoop.width() - 2.0 * spare, hoop.height() - 2.0 * spare);
        if round.width().max(round.height()) < 1e-6 || room.0 <= 0.0 || room.1 <= 0.0 {
            return false;
        }
        // (A line straight across or straight down has only its length
        // to fit.)
        let times = |room: f64, long: f64| if long > 1e-9 { room / long } else { f64::INFINITY };
        let scale = times(room.0, round.width()).min(times(room.1, round.height()));
        let by = hoop.center() - round.center();
        if (scale - 1.0).abs() < 1e-9 && by.length() < 1e-9 {
            return false;
        }
        let fit = Transform::translate(by).then_first(Transform::scale(scale, scale).about(round.center()));
        self.reshape_with(&members, &pictures, fit)
    }

    /// Another of each of the reference pictures `references`, moved by
    /// `offset` (see [`Design::duplicate_reference`]). The copies, in
    /// the order they lie.
    pub fn reference_copies(&mut self, references: &[ReferenceId], offset: Point) -> Vec<ReferenceId> {
        let originals: Vec<ReferenceId> = (self.references.iter())
            .map(|r| r.id)
            .filter(|id| references.contains(id))
            .collect();
        (originals.into_iter())
            .filter_map(|id| self.duplicate_reference(id, offset))
            .collect()
    }

    /// Another of each of `ids`, moved by `offset`: each sewn right after
    /// the one it's of, and neither hidden nor locked nor in a group,
    /// whatever that one is. The copies, in the order they're sewn.
    pub fn copies(&mut self, ids: &[ObjectId], offset: Point) -> Vec<ObjectId> {
        let originals: Vec<ObjectId> = (self.objects.iter())
            .map(|object| object.id)
            .filter(|id| ids.contains(id))
            .collect();
        let mut made = Vec::new();
        for id in originals {
            let Some(mut copy) = self.object(id).cloned() else {
                continue;
            };
            copy.hidden = false;
            copy.locked = false;
            copy.group = None;
            copy.transform(Transform::translate(offset));
            let new = self.add(copy);
            let after = self.index_of(id).map_or(self.objects.len(), |at| at + 1);
            self.reorder(new, after);
            made.push(new);
        }
        made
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

    /// Makes a copy of `ids` for each of `steps`, moved, turned or
    /// turned over by it from where they are (see [`super::layout`] for
    /// the steps of a row, a ring and a reflection): sewn right after
    /// the last of them, copy by copy, each in the order they're sewn
    /// in, so a row of them is sewn along the row. A copy is neither
    /// hidden nor locked, and is in the group its own is in. Each
    /// follows what it's a copy of from then on ([`Design::follow`]);
    /// a copy of what was itself a copy follows the object that one
    /// does. The copies' ids, copy by copy.
    pub fn repeated(&mut self, ids: &[ObjectId], steps: &[Transform]) -> Vec<ObjectId> {
        let own: Vec<Object> = (self.objects.iter()).filter(|o| ids.contains(&o.id)).cloned().collect();
        let Some(last) = own.last().and_then(|last| self.index_of(last.id)) else {
            return Vec::new();
        };
        let mut made = Vec::new();
        for step in steps.iter().take(MOST_COPIES) {
            for object in &own {
                let mut copy = object.clone();
                copy.transform(*step);
                copy.copy_of.get_or_insert(CopyOf {
                    of: object.id,
                    by: *step,
                    seen: object.placed,
                });
                copy.hidden = false;
                copy.locked = false;
                let id = self.add(copy);
                self.reorder(id, last + 1 + made.len());
                made.push(id);
            }
        }
        made
    }

    /// Makes `copies` copies of `ids`, each moved, turned or resized by
    /// `step` from the one before (the first, from the objects
    /// themselves), sewn after everything else, copy by copy. Each
    /// follows what it's a copy of, as [`Design::repeated`]'s do. The
    /// new objects' ids.
    pub fn repeat(&mut self, ids: &[ObjectId], step: Transform, copies: usize) -> Vec<ObjectId> {
        let mut last: Vec<Object> = (self.objects.iter()).filter(|o| ids.contains(&o.id)).cloned().collect();
        let mut made = Vec::new();
        for _ in 0..copies.min(MOST_COPIES) {
            for object in &mut last {
                let seen = object.placed;
                object.transform(step);
                object.copy_of.get_or_insert(CopyOf {
                    of: object.id,
                    by: step,
                    seen,
                });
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
    fn pictures_to_draw_over_are_turned_and_centred_with_the_objects_picked() {
        let sketch = crate::raster::testing::png(&crate::raster::Raster::from_fn(8, 4, |_, _| [200, 0, 0, 255]));
        let mut d = Design::new("traced");
        let a = d.add(boxed(40.0, 0.0, 10.0, 10.0));
        // A picture 40 by 20, its middle at (-20, 0); and one locked.
        let free = d.add_reference("sketch", sketch.clone(), 40.0).unwrap();
        d.reference_mut(free)
            .unwrap()
            .transform(Transform::translate(pt(-20.0, 0.0)));
        let held = d.add_reference("sketch", sketch, 10.0).unwrap();
        d.reference_mut(held).unwrap().locked = true;
        let was = d.reference(held).unwrap().clone();
        let round = |d: &Design| d.reference(free).unwrap().bounds();

        // By itself, about its own middle: a quarter turn, and it says so.
        assert!(d.turn_with(&[], &[free, held], 90.0));
        assert!((round(&d).width() - 20.0).abs() < 1e-9 && (round(&d).height() - 40.0).abs() < 1e-9);
        assert!((round(&d).center() - pt(-20.0, 0.0)).length() < 1e-9);
        assert_eq!(d.angle_with(&[], &[held, free]), Some(90.0));
        assert!(!d.turn_with(&[], &[free], 0.0) && !d.turn_with(&[], &[held], 90.0));
        assert!(d.turn_with(&[], &[free], -90.0));
        assert_eq!(d.angle_with(&[], &[free]), Some(0.0));
        assert_eq!(d.angle_with(&[], &[held]), None);

        // Turned over, the picture's left is at its right, where it lay.
        let left = d.reference(free).unwrap().corners()[0];
        assert!(d.flip_with(&[], &[free], true));
        assert!((d.reference(free).unwrap().corners()[1] - left).length() < 1e-9);
        assert!((round(&d).center() - pt(-20.0, 0.0)).length() < 1e-9);
        assert!(d.flip_with(&[], &[free], true));

        // With an object, they're one thing: about the middle of the
        // box round both, and into the middle of the hoop together.
        let both = round(&d).union(at(&d, a));
        assert!(d.flip_with(&[a], &[free], true));
        assert!((round(&d).union(at(&d, a)).center() - both.center()).length() < 1e-9);
        assert!((at(&d, a).min.x - both.min.x).abs() < 1e-9 && (round(&d).max.x - both.max.x).abs() < 1e-9);
        // (The object speaks for how far they're turned.)
        assert!(d.turn_with(&[a], &[free], 180.0));
        assert_eq!(d.angle_with(&[a], &[free]), d.angle_of(&[a]));
        assert!(d.center_in_hoop_with(&[a], &[free, held]));
        assert!(round(&d).union(at(&d, a)).center().length() < 1e-9);
        assert!(!d.center_in_hoop_with(&[a], &[free]));
        // None said of either is nothing to move; what's locked stayed.
        assert!(!d.center_in_hoop_with(&[], &[]) && !d.flip_with(&[], &[], true));
        assert_eq!(d.reference(held), Some(&was));

        // Another of each, in the order they lie, each over its own.
        let copies = d.reference_copies(&[held, free], pt(5.0, 5.0));
        assert_eq!(copies.len(), 2);
        let lie: Vec<ReferenceId> = d.references.iter().map(|r| r.id).collect();
        assert_eq!(lie, [free, copies[0], held, copies[1]]);
        assert!(!d.reference(copies[1]).unwrap().locked);
    }

    #[test]
    fn copies_made_by_their_steps_are_sewn_right_after_their_own_copy_by_copy() {
        use crate::model::layout;
        let mut d = Design::new("ring");
        let before = d.add(boxed(-40.0, -40.0, 4.0, 4.0));
        let a = d.add(boxed(0.0, -30.0, 10.0, 6.0));
        let b = d.add(boxed(2.0, -22.0, 4.0, 4.0));
        let after = d.add(boxed(40.0, 40.0, 4.0, 4.0));
        d.object_mut(b).unwrap().locked = true;
        let group = d.group(&[a, b], "Pair").unwrap();
        let round = at(&d, a).union(at(&d, b));

        // Three more round a circle: six objects, sewn after the two
        // and before what came after them, copy by copy as the two are.
        let steps = layout::ring(round, pt(5.0, 0.0), Some(4), 0.0, true);
        let made = d.repeated(&[a, b], &steps);
        assert_eq!(made.len(), 6);
        let sewn: Vec<ObjectId> = d.objects.iter().map(|o| o.id).collect();
        let mut order = vec![before, a, b];
        order.extend(&made);
        order.push(after);
        assert_eq!(sewn, order);
        for (at_, id) in made.iter().enumerate() {
            let copy = d.object(*id).unwrap();
            // In the group their own are in, and none locked.
            assert_eq!((copy.group, copy.locked, copy.hidden), (Some(group), false, false));
            let own = if at_ % 2 == 0 { a } else { b };
            let turned = steps[at_ / 2].apply(at(&d, own).center());
            assert!((at(&d, *id).center() - turned).length() < 1e-6);
        }
        // Their own are where they were.
        assert_eq!(at(&d, a), Rect::new(pt(0.0, -30.0), pt(10.0, -24.0)));
        // No steps, or none of them there: nothing.
        assert!(d.repeated(&[a], &[]).is_empty());
        assert!(d.repeated(&[ObjectId(9999)], &steps).is_empty());
    }

    #[test]
    fn whats_picked_is_put_in_the_hoops_middle_one_way_alone() {
        let mut d = Design::new("one way");
        let a = d.add(boxed(20.0, 10.0, 10.0, 10.0));
        let b = d.add(boxed(40.0, 30.0, 10.0, 20.0));
        let c = d.add(boxed(-40.0, -40.0, 5.0, 5.0));
        d.object_mut(c).unwrap().locked = true;
        let held = at(&d, c);
        let round = |d: &Design| at(d, a).union(at(d, b));
        let (was, middle) = (round(&d), d.hoop.rect().center());

        // Across: the two together, halfway along the hoop and as far
        // down as they were; each where it was by the other.
        let apart = at(&d, b).center() - at(&d, a).center();
        assert!(d.center_in_hoop_along(&[a, b, c], &[], true));
        assert!((round(&d).center().x - middle.x).abs() < 1e-9);
        assert!((round(&d).center().y - was.center().y).abs() < 1e-9);
        assert!((at(&d, b).center() - at(&d, a).center() - apart).length() < 1e-9);
        // (There already, that way.)
        assert!(!d.center_in_hoop_along(&[a, b], &[], true));
        // Down: halfway down it too, and so in its middle, with nothing
        // left for either to do, nor for the two at once.
        assert!(d.center_in_hoop_along(&[a, b], &[], false));
        assert!((round(&d).center() - middle).length() < 1e-9);
        assert!(!d.center_in_hoop_along(&[a, b], &[], false) && !d.center_in_hoop_with(&[a, b], &[]));
        // What's locked stayed, and by itself is nothing to move.
        assert_eq!(at(&d, c), held);
        assert!(!d.center_in_hoop_along(&[c], &[], true) && !d.center_in_hoop_along(&[], &[], false));
    }

    #[test]
    fn whats_picked_is_turned_over_and_turned_about_its_middle_and_says_how_far() {
        let mut d = Design::new("turn");
        let a = d.add(boxed(0.0, 0.0, 10.0, 10.0));
        let b = d.add(boxed(30.0, 0.0, 10.0, 20.0));
        let c = d.add(boxed(-40.0, -40.0, 5.0, 5.0));
        d.object_mut(c).unwrap().locked = true;
        let round = at(&d, a).union(at(&d, b));
        // A quarter turn the way a clock's hands go: about the middle of
        // the two, and said by each.
        assert!(d.turn(&[a, b, c], 90.0));
        let turned = at(&d, a).union(at(&d, b));
        assert!(turned.center().distance(round.center()) < 1e-6);
        assert!((turned.width() - round.height()).abs() < 1e-6);
        assert_eq!(d.angle_of(&[c, a, b]), Some(90.0));
        // What's locked stays as it was.
        assert_eq!(
            (d.object(c).unwrap().angle, at(&d, c)),
            (0.0, boxed(-40.0, -40.0, 5.0, 5.0).extent())
        );
        assert_eq!(d.angle_of(&[c]), None);
        // Round past a half turn, it's said the other way.
        assert!(d.turn(&[a], 120.0));
        assert_eq!(d.object(a).unwrap().angle, -150.0);
        assert!(!d.turn(&[a], 0.0) && !d.turn(&[c], 30.0));
        // Turned over, it's turned as far the other way; and it's where
        // it was, the other way round.
        let before = at(&d, b);
        assert!(d.flip(&[b], true));
        assert_eq!(d.object(b).unwrap().angle, -90.0);
        assert!(at(&d, b).center().distance(before.center()) < 1e-6);
        assert!(d.flip(&[b], false));
        assert_eq!(d.object(b).unwrap().angle, 90.0);
        assert!(!d.flip(&[c], true));
    }

    #[test]
    fn a_copy_is_sewn_after_its_object_a_little_aside_and_free() {
        let mut d = Design::new("copies");
        let a = d.add(boxed(0.0, 0.0, 10.0, 10.0).named("A"));
        let b = d.add(boxed(30.0, 0.0, 10.0, 20.0).named("B"));
        d.object_mut(a).unwrap().hidden = true;
        let made = d.copies(&[b, a], pt(5.0, 5.0));
        assert_eq!(made.len(), 2);
        let order: Vec<ObjectId> = d.objects.iter().map(|o| o.id).collect();
        assert_eq!(order, [a, made[0], b, made[1]]);
        let copy = d.object(made[0]).unwrap();
        assert_eq!(copy.name, "A");
        assert!(!copy.hidden && !copy.locked);
        assert_eq!(copy.extent().min, at(&d, a).min + pt(5.0, 5.0));
        assert!(d.copies(&[ObjectId(99)], pt(5.0, 5.0)).is_empty());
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
    fn whats_picked_is_sized_to_the_hoop_and_the_rest_stays() {
        let sketch = crate::raster::testing::png(&crate::raster::Raster::from_fn(8, 4, |_, _| [200, 0, 0, 255]));
        let mut d = Design::new("fit");
        d.hoop = Hoop {
            width: 100.0,
            height: 80.0,
        };
        let a = d.add(boxed(10.0, 10.0, 20.0, 10.0));
        let b = d.add(boxed(30.0, 20.0, 20.0, 10.0));
        let rest = d.add(boxed(-45.0, -35.0, 4.0, 4.0));
        let held = d.add(boxed(0.0, 0.0, 300.0, 300.0));
        d.object_mut(held).unwrap().locked = true;
        let was = (at(&d, rest), at(&d, held));
        // 40 by 20 in 100 by 80 with 2 to spare each side: 96 by 48, in
        // the middle; each of the two as much bigger, where it was among
        // them.
        assert!(d.fit_in_hoop_with(&[a, b, held], &[], 2.0));
        let round = at(&d, a).union(at(&d, b));
        assert!((round.width() - 96.0).abs() < 1e-9 && (round.height() - 48.0).abs() < 1e-9);
        assert!(round.center().length() < 1e-9);
        assert!((at(&d, a).width() - 48.0).abs() < 1e-9 && (at(&d, a).min - pt(-48.0, -24.0)).length() < 1e-9);
        // What wasn't said stays, and so does what's locked; and it's
        // there already the next time.
        assert_eq!((at(&d, rest), at(&d, held)), was);
        assert!(!d.fit_in_hoop_with(&[a, b], &[], 2.0));
        // Smaller, where it's too big: the taller way is the one that
        // just goes in.
        let tall = d.add(boxed(0.0, 0.0, 50.0, 400.0));
        assert!(d.fit_in_hoop_with(&[tall], &[], 2.0));
        assert!((at(&d, tall).height() - 76.0).abs() < 1e-9 && (at(&d, tall).width() - 9.5).abs() < 1e-9);
        assert!(at(&d, tall).center().length() < 1e-9);
        // A picture to draw over, with an object: one thing, by the box
        // round both. By itself, the picture alone; and not a locked one.
        let picture = d.add_reference("sketch", sketch, 40.0).unwrap();
        d.reference_mut(picture)
            .unwrap()
            .transform(Transform::translate(pt(-20.0, 0.0)));
        let before = at(&d, a).union(d.reference(picture).unwrap().bounds());
        assert!(d.fit_in_hoop_with(&[a], &[picture], 2.0));
        let both = at(&d, a).union(d.reference(picture).unwrap().bounds());
        assert!((both.width() - 96.0).abs() < 1e-9 || (both.height() - 76.0).abs() < 1e-9);
        assert!(both.width() <= 96.0 + 1e-9 && both.height() <= 76.0 + 1e-9 && both.center().length() < 1e-9);
        assert!((both.width() / both.height() - before.width() / before.height()).abs() < 1e-9);
        assert!(d.fit_in_hoop_with(&[], &[picture], 2.0));
        let alone = d.reference(picture).unwrap().bounds();
        assert!((alone.width() - 96.0).abs() < 1e-9 && (alone.height() - 48.0).abs() < 1e-9);
        d.reference_mut(picture).unwrap().locked = true;
        d.hoop.width = 200.0;
        assert!(!d.fit_in_hoop_with(&[], &[picture], 2.0));
        // Nothing said, no room, or nothing there: nothing done.
        assert!(!d.fit_in_hoop_with(&[], &[], 2.0) && !d.fit_in_hoop_with(&[a], &[], 60.0));
        assert!(!d.fit_in_hoop_with(&[ObjectId(99)], &[], 2.0));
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
