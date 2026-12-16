//! Copies that follow what they're of.
//!
//! A copy made by repeating an object (see [`Design::repeated`]) is an
//! object like any other, with its own outline and its own stitches,
//! and it says what it's a copy of and what takes that object to it
//! ([`Object::copy_of`]). After each change to the design,
//! [`Design::follow`] brings the copies into step: one whose own
//! object was reshaped, or sewn some other way or in another thread,
//! is made of it again, where it lies; one that was itself changed is
//! its own from then on.

use serde::{Deserialize, Serialize};

use super::design::{Design, Object, ObjectId};
use crate::geom::Transform;

/// All an object has been moved, turned and resized by since its design
/// was opened, one after another. It's how a copy knows its object was
/// moved and not reshaped, and no part of what the object is: it never
/// tells two objects apart, and isn't kept in a file.
#[derive(Clone, Copy, Debug, Default)]
pub struct Placed(pub Transform);

impl PartialEq for Placed {
    fn eq(&self, _: &Placed) -> bool {
        true
    }
}

/// What an object is a copy of, and how it's laid from it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CopyOf {
    /// The object it's a copy of, and follows.
    pub of: ObjectId,
    /// What takes that object to this one: moved, turned, turned over.
    pub by: Transform,
    /// How that object had been moved ([`Object::placed`]) when this
    /// one last followed it: what it's been moved by since isn't the
    /// copy's to follow. Not kept in a file.
    #[serde(skip)]
    pub seen: Placed,
}

impl Object {
    /// Whether this object is made as another is: all a copy has from
    /// what it's of. Not where either is in the design (its name, its
    /// group and layer, whether it's hidden or locked, and what the
    /// thread does on its way to the next), which is each one's own.
    pub fn made_as(&self, other: &Object) -> bool {
        // (Each of an object's parts is here by name, so one added is
        // said to be the copy's own or not.)
        let Object {
            id: _,
            name: _,
            path,
            fill_rule,
            stitch,
            thread,
            spool,
            hidden: _,
            locked: _,
            angle,
            trim_before: _,
            trim_after: _,
            stop_after: _,
            carry_after: _,
            keep,
            start,
            end,
            order,
            lettering,
            outlined,
            stitches,
            layer: _,
            group: _,
            copy_of: _,
            placed: _,
        } = self;
        *path == other.path
            && *fill_rule == other.fill_rule
            && *stitch == other.stitch
            && *thread == other.thread
            && *spool == other.spool
            && *angle == other.angle
            && *keep == other.keep
            && *start == other.start
            && *end == other.end
            && *order == other.order
            && *lettering == other.lettering
            && *outlined == other.outlined
            && *stitches == other.stitches
    }

    /// The copy `by` makes of this object, in the place `own` has in
    /// the design: with its id and name, its group and layer, hidden
    /// or locked as it is, and the thread on to the next as it has it.
    pub fn copied(&self, by: Transform, own: &Object) -> Object {
        let mut made = self.clone();
        made.transform(by);
        made.id = own.id;
        made.name.clone_from(&own.name);
        made.hidden = own.hidden;
        made.locked = own.locked;
        made.trim_before = own.trim_before;
        made.trim_after = own.trim_after;
        made.stop_after = own.stop_after;
        made.carry_after.clone_from(&own.carry_after);
        made.layer = own.layer;
        made.group = own.group;
        made.placed = own.placed;
        made.copy_of = Some(CopyOf {
            of: self.id,
            by,
            seen: self.placed,
        });
        made
    }
}

impl Design {
    /// The copies that follow an object, in the order they're sewn.
    pub fn copies_of(&self, id: ObjectId) -> Vec<ObjectId> {
        (self.objects.iter())
            .filter(|object| object.copy_of.is_some_and(|copy| copy.of == id))
            .map(|object| object.id)
            .collect()
    }

    /// Makes copies their own: they follow nothing any more, and are
    /// as they are. How many of `ids` were copies.
    pub fn release_copies(&mut self, ids: &[ObjectId]) -> usize {
        let mut released = 0;
        for object in self.objects.iter_mut().filter(|object| ids.contains(&object.id)) {
            released += usize::from(object.copy_of.take().is_some());
        }
        released
    }

    /// Brings the copies into step with what they're of, after a
    /// change: `before` is the design as it was before it. Whether
    /// anything was done.
    ///
    /// A copy is made again of its object, where the copy lies, when
    /// the object was changed and the copy wasn't. Moved, turned or
    /// resized ([`Object::transform`]), a copy stays where it's put,
    /// and where it is when its object is moved without it; both moved
    /// alike, as what's picked together is, it's moved as far and no
    /// further. A copy that was itself changed some other way than its
    /// object was is its own from then on, as it is; so is one whose
    /// object is gone. Changed alike, as what's picked together is in
    /// its thread or its stitch, they're the object and its copies
    /// still.
    pub fn follow(&mut self, before: &Design) -> bool {
        let mut any = false;
        for at in 0..self.objects.len() {
            let own = &self.objects[at];
            let Some(link) = own.copy_of else {
                continue;
            };
            let Some(source) = self.object(link.of).filter(|source| source.id != own.id) else {
                self.objects[at].copy_of = None;
                any = true;
                continue;
            };
            let (was, source_was) = (before.object(own.id), before.object(link.of));
            if was == Some(own) && source_was == Some(source) {
                continue;
            }
            // What the object has been moved by since isn't the
            // copy's to follow: it's laid from where the object is now.
            let (placed, seen) = (source.placed, link.seen.0);
            let moved = placed.0 != seen;
            let by = if moved {
                (placed.0.inverse()).map(|back| link.by.then_first(seen).then_first(back))
            } else {
                Some(link.by)
            };
            let made = by.map(|by| source.copied(by, own));
            let made = match (made, was) {
                (None, _) => None,
                (Some(made), _) if made == *own => {
                    if let Some(copy) = self.objects[at].copy_of.as_mut().filter(|_| moved) {
                        copy.seen = placed;
                    }
                    continue;
                }
                // A new copy, or one moved (or whose object was): made
                // of it there, which is what it is to a hair.
                (Some(made), None) => Some(made),
                (Some(made), Some(was)) if moved || own.placed.0 != was.placed.0 => Some(made),
                // Untouched: made again where its object was changed,
                // and left as it is where that wasn't either.
                (Some(made), Some(was)) if own.made_as(was) => {
                    if source_was.is_some_and(|source_was| source_was.made_as(source)) {
                        continue;
                    }
                    Some(made)
                }
                // Changed by itself: its own.
                (Some(_), Some(_)) => None,
            };
            match made {
                Some(made) => self.objects[at] = made,
                None => self.objects[at].copy_of = None,
            }
            any = true;
        }
        // (And the smart objects, made again where they were moved.)
        any |= self.follow_smart(before);
        any
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, Rect, pt};
    use crate::model::{Color, FillStitch, RunStitch, Stitch};

    fn boxed(x: f64, y: f64, w: f64, h: f64) -> Object {
        let path = Path::rect(Rect::new(pt(x, y), pt(x + w, y + h)));
        Object::new(path, Stitch::Fill(FillStitch::default()), Color::BLACK)
    }

    fn at(d: &Design, id: ObjectId) -> Rect {
        d.object(id).unwrap().extent()
    }

    /// A change to the design, the copies brought into step after it.
    fn change(d: &mut Design, change: impl FnOnce(&mut Design)) {
        let before = d.clone();
        change(d);
        d.follow(&before);
    }

    /// A box 10 by 6 with a copy 20 to its right and one turned over
    /// under it, about the line 10 down.
    fn repeated() -> (Design, ObjectId, ObjectId, ObjectId) {
        let mut d = Design::new("copies");
        let own = d.add(boxed(0.0, 0.0, 10.0, 6.0));
        let mut made = Vec::new();
        change(&mut d, |d| {
            let steps = [
                Transform::translate(pt(20.0, 0.0)),
                Transform::scale(1.0, -1.0).about(pt(0.0, 10.0)),
            ];
            made = d.repeated(&[own], &steps);
        });
        (d, own, made[0], made[1])
    }

    const RED: Color = Color { r: 200, g: 0, b: 0 };

    #[test]
    fn a_copy_is_made_again_of_what_its_of_when_thats_changed() {
        let (mut d, own, beside, under) = repeated();
        assert_eq!(d.copies_of(own), [beside, under]);
        assert_eq!(d.object(beside).unwrap().copy_of.map(|copy| copy.of), Some(own));
        // (Named, hidden and grouped by themselves: that's each one's own.)
        change(&mut d, |d| {
            d.object_mut(beside).unwrap().name = "Beside".into();
            d.object_mut(under).unwrap().hidden = true;
            d.group(&[beside, under], "Two");
        });
        assert_eq!(d.copies_of(own), [beside, under]);

        // Sewn in another thread and another stitch: so are they.
        change(&mut d, |d| {
            let own = d.object_mut(own).unwrap();
            own.thread = RED;
            own.stitch = Stitch::Run(RunStitch::default());
        });
        for id in [beside, under] {
            let copy = d.object(id).unwrap();
            assert_eq!(copy.thread, RED);
            assert!(matches!(copy.stitch, Stitch::Run(_)));
        }
        // Reshaped, twice as wide, with where it's begun said: each is,
        // where it lies, the one under still turned over.
        change(&mut d, |d| {
            let own = d.object_mut(own).unwrap();
            own.path = Path::rect(Rect::new(pt(0.0, 0.0), pt(20.0, 6.0)));
            own.start = Some(pt(0.0, 0.0));
        });
        assert_eq!(at(&d, beside), Rect::new(pt(20.0, 0.0), pt(40.0, 6.0)));
        assert_eq!(at(&d, under), Rect::new(pt(0.0, 14.0), pt(20.0, 20.0)));
        assert_eq!(d.object(beside).unwrap().start, Some(pt(20.0, 0.0)));
        assert_eq!(d.object(under).unwrap().start, Some(pt(0.0, 20.0)));
        // What's their own is as it was.
        let (first, second) = (d.object(beside).unwrap(), d.object(under).unwrap());
        assert_eq!(first.name, "Beside");
        assert!(second.hidden && !first.hidden);
        assert!(first.group.is_some() && first.group == second.group && d.object(own).unwrap().group.is_none());
        // And they're made as it is.
        assert!(first.made_as(&d.object(own).unwrap().copied(first.copy_of.unwrap().by, first)));
    }

    #[test]
    fn a_copy_stays_where_its_put_and_follows_from_there() {
        // The object moved by itself: its copies stay.
        let (mut d, own, beside, under) = repeated();
        change(&mut d, |d| {
            d.object_mut(own)
                .unwrap()
                .transform(Transform::translate(pt(-30.0, 5.0)))
        });
        assert_eq!(at(&d, own), Rect::new(pt(-30.0, 5.0), pt(-20.0, 11.0)));
        let near = |a: Rect, b: Rect| (a.min - b.min).length() < 1e-9 && (a.max - b.max).length() < 1e-9;
        assert!(near(at(&d, beside), Rect::new(pt(20.0, 0.0), pt(30.0, 6.0))));
        assert!(near(at(&d, under), Rect::new(pt(0.0, 14.0), pt(10.0, 20.0))));
        // A copy moved and turned by itself: it's there, and the other
        // where it was.
        change(&mut d, |d| {
            let quarter = Transform::rotate(std::f64::consts::FRAC_PI_2).about(pt(25.0, 3.0));
            d.object_mut(beside)
                .unwrap()
                .transform(quarter.then(Transform::translate(pt(0.0, -20.0))));
        });
        assert!(near(at(&d, beside), Rect::new(pt(22.0, -22.0), pt(28.0, -12.0))));
        assert!(near(at(&d, under), Rect::new(pt(0.0, 14.0), pt(10.0, 20.0))));
        // All moved together: each as far, and no further.
        change(&mut d, |d| {
            for object in &mut d.objects {
                object.transform(Transform::translate(pt(1.0, 2.0)));
            }
        });
        assert!(near(at(&d, own), Rect::new(pt(-29.0, 7.0), pt(-19.0, 13.0))));
        assert!(near(at(&d, beside), Rect::new(pt(23.0, -20.0), pt(29.0, -10.0))));
        assert!(near(at(&d, under), Rect::new(pt(1.0, 16.0), pt(11.0, 22.0))));
        // They still follow, where they are and turned as they are:
        // twice as wide, the one that was turned a quarter is twice as
        // tall.
        assert_eq!(d.copies_of(own), [beside, under]);
        change(&mut d, |d| {
            let own = d.object_mut(own).unwrap();
            own.path = Path::rect(Rect::new(pt(-29.0, 7.0), pt(-9.0, 13.0)));
            own.thread = RED;
        });
        assert!(near(at(&d, beside), Rect::new(pt(23.0, -20.0), pt(29.0, 0.0))));
        assert!(near(at(&d, under), Rect::new(pt(1.0, 16.0), pt(21.0, 22.0))));
        assert_eq!(d.object(under).unwrap().thread, RED);
    }

    #[test]
    fn a_copy_changed_by_itself_is_its_own_from_then_on() {
        let (mut d, own, beside, under) = repeated();
        // One sewn in another thread by itself: it follows no more,
        // and keeps its thread; the other still does.
        change(&mut d, |d| d.object_mut(beside).unwrap().thread = RED);
        assert_eq!(d.copies_of(own), [under]);
        assert!(d.object(beside).unwrap().copy_of.is_none());
        let blue = Color { r: 0, g: 0, b: 200 };
        change(&mut d, |d| d.object_mut(own).unwrap().thread = blue);
        assert_eq!(d.object(beside).unwrap().thread, RED);
        assert_eq!(d.object(under).unwrap().thread, blue);
        // All changed alike at once, as what's picked together is:
        // they're still its copies.
        let (mut d, own, beside, under) = repeated();
        change(&mut d, |d| {
            for object in &mut d.objects {
                object.thread = RED;
                object.stitch = Stitch::Run(RunStitch::default());
            }
        });
        assert_eq!(d.copies_of(own), [beside, under]);
        // The object gone: its copies are as they were, and their own.
        change(&mut d, |d| {
            d.remove(own);
        });
        assert_eq!(d.objects.len(), 2);
        assert!(
            d.objects
                .iter()
                .all(|object| object.copy_of.is_none() && object.thread == RED)
        );
        // Made their own by name: the same.
        let (mut d, own, beside, under) = repeated();
        assert_eq!(d.release_copies(&[own, beside]), 1);
        assert_eq!(d.copies_of(own), [under]);
    }

    #[test]
    fn copies_of_copies_and_what_theyre_pasted_as_follow_the_first() {
        // A copy repeated, and one made again beside itself, are
        // copies of what it was a copy of.
        let (mut d, own, beside, under) = repeated();
        let mut more = Vec::new();
        change(&mut d, |d| {
            more = d.repeated(&[own, beside], &[Transform::translate(pt(0.0, -30.0))]);
            more.push(d.duplicate(under, pt(40.0, 0.0)).unwrap());
        });
        assert_eq!(d.copies_of(own).len(), 5);
        change(&mut d, |d| {
            d.object_mut(own).unwrap().path = Path::rect(Rect::new(pt(0.0, 0.0), pt(10.0, 2.0)))
        });
        assert_eq!(at(&d, more[0]), Rect::new(pt(0.0, -30.0), pt(10.0, -28.0)));
        assert_eq!(at(&d, more[1]), Rect::new(pt(20.0, -30.0), pt(30.0, -28.0)));
        assert_eq!(at(&d, more[2]), Rect::new(pt(40.0, 18.0), pt(50.0, 20.0)));

        // Pasted into another design with what they're of, they're
        // copies of that one as it's pasted; without it, their own.
        let (from, own, ..) = repeated();
        let mut d = Design::new("pasted into");
        d.add(boxed(50.0, 50.0, 2.0, 2.0));
        d.add(boxed(60.0, 50.0, 2.0, 2.0));
        let mut pasted = Vec::new();
        change(&mut d, |d| pasted = d.paste(&from));
        assert_eq!(d.copies_of(pasted[0]), [pasted[1], pasted[2]]);
        assert!(
            d.objects
                .iter()
                .all(|object| object.copy_of.is_none_or(|copy| copy.of == pasted[0]))
        );
        let mut alone = from.clone();
        alone.remove(own);
        let mut d = Design::new("pasted into");
        d.add(boxed(50.0, 50.0, 2.0, 2.0));
        change(&mut d, |d| {
            d.paste(&alone);
        });
        assert!(d.objects.iter().all(|object| object.copy_of.is_none()));

        // Kept in its file, a copy is a copy still, and follows when
        // it's opened again.
        let (d, own, beside, under) = repeated();
        let mut kept = Design::from_json(&d.to_json()).unwrap();
        assert_eq!(kept.copies_of(own), [beside, under]);
        change(&mut kept, |d| d.object_mut(own).unwrap().thread = RED);
        assert_eq!(kept.object(under).unwrap().thread, RED);
        assert_eq!(at(&kept, under), Rect::new(pt(0.0, 14.0), pt(10.0, 20.0)));
    }
}
