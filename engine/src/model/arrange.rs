//! How a design's objects are kept in order: layers, and groups.
//!
//! A **layer** is a stretch of the sewing order with a name: every
//! object of a layer is sewn before any object of the layer above it.
//! Hiding a layer hides what's in it, and so does locking it lock. An
//! object in no layer is sewn before all the layers.
//!
//! A **group** is objects (and other groups) that are picked, moved and
//! turned as one. It says nothing about when they're sewn.

use super::copies::CopyOf;
use super::design::{Design, Object, ObjectId};
use super::smart::Smart;
use super::stitch::Stitch;
use crate::geom::Transform;
use serde::{Deserialize, Serialize};

fn is_false(v: &bool) -> bool {
    !*v
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LayerId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GroupId(pub u64);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub id: LayerId,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Nothing in it is shown or sewn.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// Nothing in it is to be picked or moved on the canvas.
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectGroup {
    pub id: GroupId,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The group this one is part of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<GroupId>,
    /// What it's made from, where it's a smart object (see
    /// [`crate::model::smart`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smart: Option<Smart>,
}

/// What a group holds directly: an object, or another group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Member {
    Object(ObjectId),
    Group(GroupId),
}

impl Design {
    // ---- layers ----

    /// A new layer, above the others.
    pub fn add_layer(&mut self, name: impl Into<String>) -> LayerId {
        let id = LayerId(self.fresh_id());
        self.layers.push(Layer {
            id,
            name: name.into(),
            hidden: false,
            locked: false,
        });
        id
    }

    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.layers.iter().find(|l| l.id == id)
    }

    pub fn layer_mut(&mut self, id: LayerId) -> Option<&mut Layer> {
        self.layers.iter_mut().find(|l| l.id == id)
    }

    /// Where a layer's objects come in the sewing order: 0 for an object
    /// in no layer (or in one that's gone), then the layers bottom up.
    fn rank(&self, layer: Option<LayerId>) -> usize {
        layer
            .and_then(|id| self.layers.iter().position(|l| l.id == id))
            .map_or(0, |i| i + 1)
    }

    /// Puts the objects back in the order of their layers, each layer's
    /// in the order they were. Called by everything here that moves an
    /// object or a layer; call it after changing `objects` or an
    /// object's `layer` directly.
    pub fn arrange(&mut self) {
        let ranks: Vec<usize> = self.objects.iter().map(|o| self.rank(o.layer)).collect();
        if ranks.windows(2).all(|w| w[0] <= w[1]) {
            return;
        }
        let mut ranked: Vec<(usize, Object)> = ranks.into_iter().zip(std::mem::take(&mut self.objects)).collect();
        ranked.sort_by_key(|(rank, _)| *rank);
        self.objects = ranked.into_iter().map(|(_, o)| o).collect();
    }

    /// Moves an object to a layer (None: to none), on top of what's
    /// there. False if there's no such object or layer.
    pub fn set_layer(&mut self, id: ObjectId, layer: Option<LayerId>) -> bool {
        if layer.is_some_and(|l| self.layer(l).is_none()) {
            return false;
        }
        let Some(at) = self.index_of(id) else { return false };
        let mut object = self.objects.remove(at);
        object.layer = layer;
        self.objects.push(object);
        self.arrange();
        true
    }

    /// Moves a layer to place `to` among the layers (0 is the bottom),
    /// and its objects with it.
    pub fn move_layer(&mut self, id: LayerId, to: usize) -> bool {
        let Some(from) = self.layers.iter().position(|l| l.id == id) else {
            return false;
        };
        let layer = self.layers.remove(from);
        self.layers.insert(to.min(self.layers.len()), layer);
        self.arrange();
        true
    }

    /// Takes a layer away, and what's in it: the objects are handed back.
    pub fn remove_layer(&mut self, id: LayerId) -> Vec<Object> {
        let Some(at) = self.layers.iter().position(|l| l.id == id) else {
            return Vec::new();
        };
        self.layers.remove(at);
        let (gone, kept) = std::mem::take(&mut self.objects)
            .into_iter()
            .partition(|o| o.layer == Some(id));
        self.objects = kept;
        self.prune_groups();
        gone
    }

    /// Takes a layer away and keeps what's in it, in the layer `into`
    /// (None: in no layer), on top of what's there.
    pub fn merge_layer(&mut self, id: LayerId, into: Option<LayerId>) -> bool {
        if into == Some(id) || self.layer(id).is_none() || into.is_some_and(|l| self.layer(l).is_none()) {
            return false;
        }
        // To the end first, so they land above what `into` already has.
        let (mut moved, kept): (Vec<Object>, Vec<Object>) = std::mem::take(&mut self.objects)
            .into_iter()
            .partition(|o| o.layer == Some(id));
        for o in &mut moved {
            o.layer = into;
        }
        self.objects = kept;
        self.objects.extend(moved);
        self.layers.retain(|l| l.id != id);
        self.arrange();
        true
    }

    /// A layer's objects (None: those in no layer), in sewing order.
    pub fn layer_objects(&self, layer: Option<LayerId>) -> Vec<ObjectId> {
        let rank = self.rank(layer);
        self.objects
            .iter()
            .filter(|o| self.rank(o.layer) == rank)
            .map(|o| o.id)
            .collect()
    }

    /// Whether an object is shown and sewn: neither it nor its layer is
    /// hidden.
    pub fn is_sewn(&self, object: &Object) -> bool {
        !object.hidden && !object.layer.and_then(|l| self.layer(l)).is_some_and(|l| l.hidden)
    }

    /// Whether an object is to be left alone on the canvas: it or its
    /// layer is locked.
    pub fn is_locked(&self, object: &Object) -> bool {
        object.locked || object.layer.and_then(|l| self.layer(l)).is_some_and(|l| l.locked)
    }

    /// The objects that are sewn, in the order they are.
    pub fn sewn(&self) -> impl Iterator<Item = &Object> {
        self.objects.iter().filter(|o| self.is_sewn(o))
    }

    // ---- groups ----

    pub fn group_info(&self, id: GroupId) -> Option<&ObjectGroup> {
        self.groups.iter().find(|g| g.id == id)
    }

    pub fn group_info_mut(&mut self, id: GroupId) -> Option<&mut ObjectGroup> {
        self.groups.iter_mut().find(|g| g.id == id)
    }

    /// A group and the groups it's part of, innermost first.
    fn up_from(&self, group: Option<GroupId>) -> Vec<GroupId> {
        let mut chain = Vec::new();
        let mut at = group;
        while let Some(id) = at {
            // (A file edited by hand could have groups in a circle.)
            if chain.contains(&id) || chain.len() > self.groups.len() {
                break;
            }
            let Some(info) = self.group_info(id) else { break };
            chain.push(id);
            at = info.parent;
        }
        chain
    }

    /// Makes one group of these objects. Objects already in groups
    /// bring their groups with them, whole: the new group holds those
    /// groups, not their loose members. None if none of the ids is an
    /// object's.
    pub fn group(&mut self, ids: &[ObjectId], name: impl Into<String>) -> Option<GroupId> {
        let chains: Vec<(ObjectId, Vec<GroupId>)> = ids
            .iter()
            .filter_map(|&id| self.object(id).map(|o| (id, self.up_from(o.group))))
            .collect();
        let (_, first) = chains.first()?;
        // The innermost group they're all already in: the new one goes
        // inside it.
        let around = first
            .iter()
            .copied()
            .find(|g| chains.iter().all(|(_, chain)| chain.contains(g)));
        let new = GroupId(self.fresh_id());
        for (id, chain) in &chains {
            // What of this object's is directly inside `around`: the
            // object itself, or one of its groups.
            let inside = match around {
                Some(a) => chain.iter().position(|&g| g == a).unwrap_or(chain.len()),
                None => chain.len(),
            };
            match inside.checked_sub(1) {
                Some(k) => {
                    if let Some(info) = self.group_info_mut(chain[k]) {
                        info.parent = Some(new);
                    }
                }
                None => {
                    if let Some(o) = self.object_mut(*id) {
                        o.group = Some(new);
                    }
                }
            }
        }
        self.groups.push(ObjectGroup {
            id: new,
            name: name.into(),
            parent: around,
            smart: None,
        });
        Some(new)
    }

    /// Undoes a group: what it held is loose again (or is in the group
    /// the group was in).
    pub fn ungroup(&mut self, id: GroupId) -> bool {
        let Some(at) = self.groups.iter().position(|g| g.id == id) else {
            return false;
        };
        let parent = self.groups.remove(at).parent;
        for g in self.groups.iter_mut().filter(|g| g.parent == Some(id)) {
            g.parent = parent;
        }
        for o in self.objects.iter_mut().filter(|o| o.group == Some(id)) {
            o.group = parent;
        }
        true
    }

    /// The innermost group two objects are both in: none where either
    /// is loose, or they've no group in common.
    pub fn common_group(&self, a: ObjectId, b: ObjectId) -> Option<GroupId> {
        let others = self.up_from(self.object(b)?.group);
        (self.up_from(self.object(a)?.group).into_iter()).find(|group| others.contains(group))
    }

    /// What's to go where for these objects to be in a group (None: in
    /// none): each object by itself, or, where a group is wholly among
    /// them, that group whole (the largest such it's in). Only what
    /// isn't there already.
    fn regrouping(&self, ids: &[ObjectId], into: Option<GroupId>) -> Vec<Member> {
        // (A group that holds the one they go into can't go into it.)
        let around = self.up_from(into);
        let mut going = Vec::new();
        for &id in ids {
            let Some(object) = self.object(id) else { continue };
            let (mut what, mut of) = (Member::Object(id), object.group);
            for group in self.up_from(object.group) {
                let whole = self.group_objects(group).iter().all(|other| ids.contains(other));
                if around.contains(&group) || !whole {
                    break;
                }
                what = Member::Group(group);
                of = self.group_info(group).and_then(|info| info.parent);
            }
            if of != into && !going.contains(&what) {
                going.push(what);
            }
        }
        going
    }

    /// Whether [`Design::regroup`] would change anything.
    pub fn would_regroup(&self, ids: &[ObjectId], into: Option<GroupId>) -> bool {
        into.is_none_or(|group| self.group_info(group).is_some()) && !self.regrouping(ids, into).is_empty()
    }

    /// Has these objects in a group from now on (None: in none, loose):
    /// each leaves the group it was in, but a group that's wholly among
    /// them goes whole, as one thing in the other (so no group is left
    /// with nothing in it). False if there's no such group, or they
    /// were there already.
    pub fn regroup(&mut self, ids: &[ObjectId], into: Option<GroupId>) -> bool {
        if into.is_some_and(|group| self.group_info(group).is_none()) {
            return false;
        }
        let going = self.regrouping(ids, into);
        for what in &going {
            match what {
                Member::Object(object) => {
                    if let Some(object) = self.object_mut(*object) {
                        object.group = into;
                    }
                }
                Member::Group(group) => {
                    if let Some(info) = self.group_info_mut(*group) {
                        info.parent = into;
                    }
                }
            }
        }
        !going.is_empty()
    }

    /// The outermost group an object is in: what a click on it picks.
    pub fn outermost_group(&self, id: ObjectId) -> Option<GroupId> {
        self.up_from(self.object(id)?.group).last().copied()
    }

    /// Every object in a group, and in the groups inside it, in sewing
    /// order.
    pub fn group_objects(&self, id: GroupId) -> Vec<ObjectId> {
        self.objects
            .iter()
            .filter(|o| self.up_from(o.group).contains(&id))
            .map(|o| o.id)
            .collect()
    }

    /// Moves, turns or resizes everything in a group.
    pub fn transform_group(&mut self, id: GroupId, t: Transform) {
        for object in self.group_objects(id) {
            if let Some(o) = self.object_mut(object) {
                o.transform(t);
            }
        }
    }

    /// What's copied of a design, as a design of its own: these
    /// objects, in the order they're sewn, with the groups they're in,
    /// the pictures their photos are sewn from, and the design's own
    /// hoop and settings; and none of the pictures it's drawn over.
    pub fn copied(&self, ids: &[ObjectId]) -> Design {
        let mut copy = self.clone();
        copy.objects.retain(|object| ids.contains(&object.id));
        copy.references.clear();
        copy.drop_unused_images();
        copy.prune_groups();
        copy
    }

    /// How far right and down what's pasted is put from an object it
    /// would lie exactly over, mm: a copy shows beside what it's of.
    pub const PASTE_STEP: f64 = 5.0;

    /// Adds another design's objects to this one, as what's pasted is:
    /// each a new object, sewn last in the order they were, unlocked,
    /// with all it's sewn by. They're where they were, unless one of
    /// them would lie exactly over an object that's here (a copy over
    /// what it's a copy of): then all of them are [`Design::PASTE_STEP`]
    /// right and down of that, and as much again until they're clear.
    /// Those that were in a group together are in a group of their own
    /// here, named as it was; and each is in the layer it was in, where
    /// this design has that layer. A copy that follows another object
    /// follows it as it's pasted, where that's pasted with it, and is
    /// its own otherwise. Gives the new objects' ids.
    pub fn paste(&mut self, from: &Design) -> Vec<ObjectId> {
        // (To a hundredth of a mm: what was copied comes back as its
        // drawing has it written, a hair from where it was.)
        let same = |a: f64, b: f64| (a - b).abs() < 0.01;
        let over = |by: f64| {
            from.objects.iter().any(|pasted| {
                let at = pasted.bounds();
                self.objects.iter().any(|here| {
                    let here = here.bounds();
                    same(here.min.x, at.min.x + by)
                        && same(here.min.y, at.min.y + by)
                        && same(here.max.x, at.max.x + by)
                        && same(here.max.y, at.max.y + by)
                })
            })
        };
        let mut steps = 0;
        while steps < 200 && over(f64::from(steps) * Design::PASTE_STEP) {
            steps += 1;
        }
        let by = f64::from(steps) * Design::PASTE_STEP;
        let moved = Transform::translate(crate::geom::pt(by, by));
        // The groups that hold two or more of what's pasted, each with
        // the one made for it here: one of a group pasted alone is in
        // none, and a group left holding nothing but one group inside
        // it isn't made (that one is).
        let holds = |group: GroupId| from.group_objects(group).len();
        let only_wraps = |group: GroupId| {
            (from.groups.iter()).any(|inner| {
                inner.id != group && from.up_from(inner.parent).contains(&group) && holds(inner.id) == holds(group)
            })
        };
        let together: Vec<(GroupId, GroupId)> = (from.groups.iter())
            .filter(|group| holds(group.id) >= 2 && !only_wraps(group.id))
            .map(|group| group.id)
            .collect::<Vec<_>>()
            .into_iter()
            .map(|was| (was, GroupId(self.fresh_id())))
            .collect();
        let here = |at: Option<GroupId>| {
            (from.up_from(at).into_iter())
                .find_map(|up| together.iter().find(|(was, _)| *was == up).map(|(_, now)| *now))
        };
        for (was, now) in &together {
            let Some(info) = from.group_info(*was) else {
                continue;
            };
            // (A smart object is one here, where it's pasted.)
            let smart = (info.smart.clone()).map(|smart| Smart {
                of: smart.of.transformed(moved),
                ..smart
            });
            self.groups.push(ObjectGroup {
                id: *now,
                name: info.name.clone(),
                parent: here(info.parent),
                smart,
            });
        }
        let mut ids = Vec::new();
        for object in &from.objects {
            let mut object = object.clone();
            object.transform(moved);
            object.locked = false;
            object.group = here(object.group);
            let layer = |layer: &LayerId| {
                (self.layer(*layer).zip(from.layer(*layer))).is_some_and(|(here, there)| here.name == there.name)
            };
            object.layer = object.layer.filter(layer);
            // (A photo's picture comes with it.)
            if let Stitch::Photo(photo) = &mut object.stitch
                && let Some(picture) = from.image(photo.image)
            {
                photo.image = self.keep_image(picture.clone());
            }
            ids.push(self.add(object));
        }
        // What a copy follows has another id here.
        let now =
            |was: ObjectId| (from.objects.iter().zip(&ids)).find_map(|(there, id)| (there.id == was).then_some(*id));
        for id in &ids {
            let Some(object) = self.object_mut(*id) else {
                continue;
            };
            object.copy_of = (object.copy_of).and_then(|copy| now(copy.of).map(|of| CopyOf { of, ..copy }));
        }
        // A smart object's parts are its pasted members; one pasted
        // without all of them is an ordinary group.
        for (_, made) in &together {
            let Some(smart) = self.group_info_mut(*made).and_then(|info| info.smart.as_mut()) else {
                continue;
            };
            let parts: Option<Vec<_>> = (smart.parts.iter())
                .map(|part| now(part.id).map(|id| super::smart::SmartPart { id, ..part.clone() }))
                .collect();
            match parts {
                Some(parts) => smart.parts = parts,
                None => {
                    if let Some(info) = self.group_info_mut(*made) {
                        info.smart = None;
                    }
                }
            }
        }
        ids
    }

    /// Forgets groups that hold nothing any more, and groups named by
    /// objects that don't exist.
    pub fn prune_groups(&mut self) {
        let known: Vec<GroupId> = self.groups.iter().map(|g| g.id).collect();
        for o in &mut self.objects {
            if o.group.is_some_and(|g| !known.contains(&g)) {
                o.group = None;
            }
        }
        let used: Vec<GroupId> = self.objects.iter().flat_map(|o| self.up_from(o.group)).collect();
        self.groups.retain(|g| used.contains(&g.id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, pt};
    use crate::model::{Color, Stitch};

    fn dot(x: f64) -> Object {
        Object::new(Path::line(pt(x, 0.0), pt(x + 1.0, 0.0)), Stitch::Manual, Color::BLACK)
    }

    fn names(d: &Design) -> Vec<&str> {
        d.objects.iter().map(|o| o.name.as_str()).collect()
    }

    #[test]
    fn a_layers_objects_are_sewn_before_the_layer_aboves() {
        let mut d = Design::new("t");
        let a = d.add(dot(0.0).named("a"));
        let b = d.add(dot(1.0).named("b"));
        let c = d.add(dot(2.0).named("c"));
        let (back, front) = (d.add_layer("Back"), d.add_layer("Front"));
        // Put in layers, they're sewn in the layers' order, and what's
        // in none comes first.
        assert!(d.set_layer(a, Some(front)) && d.set_layer(b, Some(back)));
        assert_eq!(names(&d), ["c", "b", "a"]);
        assert_eq!(d.layer_objects(Some(front)), [a]);
        assert_eq!(d.layer_objects(None), [c]);
        // A new object of a lower layer goes on top of that layer, not
        // of everything.
        let mut e = dot(3.0).named("e");
        e.layer = Some(back);
        let e = d.add(e);
        assert_eq!(names(&d), ["c", "b", "e", "a"]);
        // Layers change places, and their objects with them.
        assert!(d.move_layer(front, 0));
        assert_eq!(names(&d), ["c", "a", "b", "e"]);
        // No order given by hand can part a layer's objects.
        assert!(d.set_order(&[e, a, c, b]));
        assert_eq!(names(&d), ["c", "a", "e", "b"]);
        assert!(!d.set_layer(a, Some(LayerId(999))));
        // And it all comes back from a file.
        let again = Design::from_json(&d.to_json()).unwrap();
        assert_eq!(again.layers, d.layers);
        assert_eq!(names(&again), names(&d));
    }

    #[test]
    fn a_hidden_layer_isnt_sewn_and_a_locked_one_is_left_alone() {
        let mut d = Design::new("t");
        let a = d.add(dot(0.0));
        let b = d.add(dot(10.0));
        let layer = d.add_layer("Notes");
        d.set_layer(b, Some(layer));
        assert_eq!(crate::plan::plan(&d).stitch_count(), 4);
        d.layer_mut(layer).unwrap().hidden = true;
        assert_eq!(d.sewn().map(|o| o.id).collect::<Vec<_>>(), [a]);
        assert_eq!(crate::plan::plan(&d).stitch_count(), 2);
        assert_eq!(d.bounds().max.x, 1.0);
        d.layer_mut(layer).unwrap().locked = true;
        assert!(d.is_locked(d.object(b).unwrap()) && !d.is_locked(d.object(a).unwrap()));
    }

    #[test]
    fn layers_are_merged_or_taken_away_with_whats_in_them() {
        let mut d = Design::new("t");
        let a = d.add(dot(0.0).named("a"));
        let b = d.add(dot(1.0).named("b"));
        let c = d.add(dot(2.0).named("c"));
        let (one, two) = (d.add_layer("1"), d.add_layer("2"));
        d.set_layer(a, Some(two));
        d.set_layer(b, Some(one));
        d.set_layer(c, Some(one));
        assert_eq!(names(&d), ["b", "c", "a"]);
        // The upper into the lower: on top of what's there.
        assert!(d.merge_layer(two, Some(one)));
        assert_eq!((names(&d), d.layers.len()), (vec!["b", "c", "a"], 1));
        assert!(d.objects.iter().all(|o| o.layer == Some(one)));
        assert!(!d.merge_layer(one, Some(one)));
        let gone = d.remove_layer(one);
        assert_eq!(gone.len(), 3);
        assert!(d.objects.is_empty() && d.layers.is_empty());
    }

    #[test]
    fn groups_hold_objects_and_other_groups() {
        let mut d = Design::new("t");
        let ids: Vec<ObjectId> = (0..5).map(|i| d.add(dot(i as f64 * 10.0))).collect();
        let pair = d.group(&ids[0..2], "pair").unwrap();
        assert_eq!(d.group_objects(pair), &ids[0..2]);
        // Grouping one of a group's objects with another object takes
        // the group whole.
        let more = d.group(&[ids[1], ids[2]], "more").unwrap();
        assert_eq!(d.group_objects(more), &ids[0..3]);
        assert_eq!(d.group_info(pair).unwrap().parent, Some(more));
        assert_eq!(d.outermost_group(ids[0]), Some(more));
        assert_eq!(d.outermost_group(ids[4]), None);
        // Objects grouped again inside their group make a group within it.
        let inner = d.group(&[ids[0], ids[1]], "inner").unwrap();
        assert_eq!(d.group_info(inner).unwrap().parent, Some(pair));
        assert_eq!(d.object(ids[0]).unwrap().group, Some(inner));
        assert_eq!(d.outermost_group(ids[0]), Some(more));
        // A group moves as one.
        d.transform_group(more, Transform::translate(pt(0.0, 5.0)));
        let ys: Vec<f64> = d.objects.iter().map(|o| o.bounds().min.y).collect();
        assert_eq!(ys, [5.0, 5.0, 5.0, 0.0, 0.0]);
        // It's the same after a file.
        let again = Design::from_json(&d.to_json()).unwrap();
        assert_eq!(again.groups, d.groups);
        assert_eq!(again.group_objects(more), &ids[0..3]);
        // Undone from the outside in.
        assert!(d.ungroup(more));
        assert_eq!(d.outermost_group(ids[0]), Some(pair));
        assert_eq!(d.object(ids[2]).unwrap().group, None);
        // A group whose objects are gone is forgotten.
        d.remove(ids[0]);
        d.remove(ids[1]);
        assert!(d.groups.is_empty());
        assert!(d.group(&[ObjectId(999)], "none").is_none());
    }

    #[test]
    fn whats_copied_is_pasted_beside_itself_or_where_it_was_in_groups_of_its_own() {
        let mut d = Design::default();
        let ids: Vec<ObjectId> = (0..4).map(|i| d.add(dot(i as f64))).collect();
        let pair = d.group(&ids[0..2], "pair").unwrap();
        let trio = d.group(&ids[0..3], "trio").unwrap();
        let at = |d: &Design, id: ObjectId| d.object(id).unwrap().bounds().min;
        // What's copied is those objects alone, with the groups they're
        // in.
        let copied = d.copied(&[ids[1], ids[0], ids[3]]);
        let kept: Vec<ObjectId> = copied.objects.iter().map(|object| object.id).collect();
        assert_eq!(kept, [ids[0], ids[1], ids[3]]);
        assert_eq!(copied.groups.len(), 2);
        // Pasted where it was copied, it's beside what it's a copy of,
        // 5 mm right and down; the two that were in a group together
        // are in one of their own, named as it was, and the group they
        // alone were left of isn't made again.
        let was = d.clone();
        let pasted = d.paste(&copied);
        assert_eq!(pasted.len(), 3);
        assert_eq!(d.objects.len(), 7);
        assert!(pasted.iter().all(|id| !ids.contains(id)));
        for (copy, of) in pasted.iter().zip(&kept) {
            let (copy, of) = (at(&d, *copy), at(&d, *of));
            assert!((copy.x - of.x - 5.0).abs() < 1e-9 && (copy.y - of.y - 5.0).abs() < 1e-9);
        }
        let group = d.object(pasted[0]).unwrap().group.expect("a group");
        assert!(group != pair && group != trio);
        assert_eq!(d.object(pasted[1]).unwrap().group, Some(group));
        assert_eq!(d.object(pasted[2]).unwrap().group, None);
        let made = d.group_info(group).unwrap();
        assert_eq!((made.name.as_str(), made.parent), ("pair", None));
        assert_eq!(d.groups.len(), 3);
        // (All of a group in a group brings both.)
        let mut whole = Design::default();
        let all = whole.paste(&d.copied(&ids[0..3]));
        let inner = whole.object(all[0]).unwrap().group.unwrap();
        let outer = whole.object(all[2]).unwrap().group.unwrap();
        assert_eq!(whole.group_info(inner).unwrap().parent, Some(outer));
        assert_eq!(whole.groups.len(), 2);
        // What was there is as it was.
        assert_eq!(d.objects[..4], was.objects[..]);
        // Again, 5 mm further: clear of the first copies.
        let again = d.paste(&copied);
        assert!((at(&d, again[0]).x - at(&d, ids[0]).x - 10.0).abs() < 1e-9);
        // Into a design with nothing there, it's where it was; and what
        // was locked isn't.
        let mut locked = copied.clone();
        locked.objects[0].locked = true;
        let mut other = Design::default();
        let there = other.paste(&locked);
        assert_eq!(at(&other, there[0]), at(&d, ids[0]));
        assert!(!other.object(there[0]).unwrap().locked);
        assert_eq!(other.groups.len(), 1);
        // One of a group copied alone is in no group.
        let alone = d.copied(&[ids[1]]);
        let mut other = Design::default();
        let there = other.paste(&alone);
        assert!(other.object(there[0]).unwrap().group.is_none() && other.groups.is_empty());
    }

    #[test]
    fn objects_go_into_a_group_and_out_of_one_and_a_whole_group_goes_whole() {
        let mut d = Design::default();
        let ids: Vec<ObjectId> = (0..6).map(|i| d.add(dot(i as f64))).collect();
        let pair = d.group(&ids[0..2], "pair").unwrap();
        let of = |d: &Design, at: usize| d.object(ids[at]).unwrap().group;
        // A loose one into it; and there already, nothing changes.
        assert!(d.would_regroup(&[ids[2]], Some(pair)));
        assert!(d.regroup(&[ids[2]], Some(pair)));
        assert_eq!(d.group_objects(pair), &ids[0..3]);
        assert!(!d.would_regroup(&[ids[2]], Some(pair)) && !d.regroup(&[ids[2]], Some(pair)));
        // Out of it, loose: the group keeps the rest.
        assert!(d.regroup(&[ids[2]], None));
        assert_eq!((of(&d, 2), d.group_objects(pair)), (None, ids[0..2].to_vec()));
        assert!(!d.regroup(&[ids[2]], None));
        // One of another group's goes by itself, and leaves it; all of
        // it goes whole, a group in the group.
        let other = d.group(&ids[3..5], "other").unwrap();
        assert!(d.regroup(&[ids[3]], Some(pair)));
        assert_eq!((of(&d, 3), of(&d, 4)), (Some(pair), Some(other)));
        assert!(d.regroup(&[ids[3]], Some(other)));
        assert!(d.regroup(&[ids[3], ids[4], ids[5]], Some(pair)));
        assert_eq!(d.group_info(other).unwrap().parent, Some(pair));
        assert_eq!(
            (of(&d, 3), of(&d, 4), of(&d, 5)),
            (Some(other), Some(other), Some(pair))
        );
        assert_eq!(d.group_objects(pair), [ids[0], ids[1], ids[3], ids[4], ids[5]]);
        // What two are both in, innermost; and none, of one that's loose.
        assert_eq!(d.common_group(ids[3], ids[4]), Some(other));
        assert_eq!(d.common_group(ids[3], ids[0]), Some(pair));
        // The group whole, out again; and its objects into the one it's
        // in stay its own (a group isn't put inside itself).
        assert!(d.regroup(&[ids[3], ids[4]], None));
        assert_eq!((d.group_info(other).unwrap().parent, of(&d, 3)), (None, Some(other)));
        assert_eq!(d.common_group(ids[3], ids[0]), None);
        assert!(!d.regroup(&[ids[3], ids[4]], Some(other)));
        // One left alone in its group is that group, whole; and there's
        // no going into a group there isn't.
        assert!(d.regroup(&[ids[3]], None) && d.regroup(&[ids[4]], Some(pair)));
        assert_eq!(
            (of(&d, 4), d.group_info(other).unwrap().parent),
            (Some(other), Some(pair))
        );
        let none = GroupId(999);
        assert!(!d.regroup(&[ids[3]], Some(none)) && !d.would_regroup(&[ids[3]], Some(none)));
    }
}
