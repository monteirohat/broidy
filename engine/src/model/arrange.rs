//! How a design's objects are kept in order: layers, and groups.
//!
//! A **layer** is a stretch of the sewing order with a name: every
//! object of a layer is sewn before any object of the layer above it.
//! Hiding a layer hides what's in it, and so does locking it lock. An
//! object in no layer is sewn before all the layers.
//!
//! A **group** is objects (and other groups) that are picked, moved and
//! turned as one. It says nothing about when they're sewn.

use super::design::{Design, Object, ObjectId};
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
}
