//! Smart objects: a group of ordinary objects made from what it's set
//! as, and made again whenever that changes.
//!
//! A smart object is a group (see [`super::arrange`]) that keeps what
//! it's made of ([`Smart`], on [`ObjectGroup::smart`]): an eye (see
//! [`super::eye`]) or a flower (see [`super::flower`]). Its members are
//! objects like any other, each
//! a fill, a satin or a running stitch in its own thread, so they're
//! sewn, shown, checked, ordered and written to a machine file as any
//! are; and what it's set as is the authority over them.
//!
//! - **Made again.** Set otherwise ([`Design::set_smart`]), its members
//!   are made again in their place in the sewing order, each part with
//!   the id, the name and the flags (hidden, locked, what the thread
//!   does after it) the member that was that part had.
//! - **Moved, turned, resized.** [`Design::follow`] reads what its
//!   members were moved, turned or resized by, together, as what's
//!   picked is, into what it's set as (the eye there, that large), and
//!   makes them again: a larger eye is sewn as a larger eye is, with
//!   the detail a small one was made without, and not as the small one
//!   stretched.
//! - **Changed by hand.** A member changed some other way by itself (a
//!   node moved, its stitch or its thread changed, one taken away or
//!   another put among them) makes the smart object an ordinary group,
//!   as it is: as a copy changed by itself is its own.
//! - **Made ordinary.** [`Design::release_smart`] does as much on
//!   purpose: its members stay as they are, grouped, and are no longer
//!   made from anything.
//!
//! Nothing new is kept in a design's file for it but the group's
//! [`Smart`], beside its name: the members are written as any objects
//! are, so a program that knows nothing of smart objects shows them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::arrange::GroupId;
use super::design::{Design, Object, ObjectId};
use super::eye::{self, Eye};
use super::flower::{self, Flower};
use crate::geom::{Path, Transform};

/// The version of what a smart object keeps of itself.
pub const SMART_VERSION: u32 = 1;

/// What a smart object is made from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmartKind {
    Eye(Eye),
    Flower(Flower),
}

/// A part of a smart object, and the member that's that part.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmartPart {
    pub part: String,
    pub id: ObjectId,
}

/// What a smart object keeps of itself, on its group.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Smart {
    #[serde(rename = "v", default = "smart_version")]
    pub version: u32,
    /// What it's made from: the authority over its members.
    pub of: SmartKind,
    /// Which member is which part, for each part made.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<SmartPart>,
    /// What a member is named when its part is first made, by part, in
    /// the language the person works in: none, the part's English name.
    /// (A part that's numbered, a flower's petal, is named by what it's
    /// a part of, numbered: "petal" named "Pétala", "petal-3" is
    /// "Pétala 3".)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub names: BTreeMap<String, String>,
}

fn smart_version() -> u32 {
    SMART_VERSION
}

impl SmartKind {
    /// Its parts, in the order they're sewn, each named by its key.
    pub fn made(&self) -> Vec<(String, Object)> {
        match self {
            // (A shaded iris's bands after the first numbered: "iris-2".)
            SmartKind::Eye(eye) => {
                let made = eye.made();
                let keys = made.keys();
                (keys.into_iter().zip(made.parts))
                    .map(|(key, (_, object))| (key.to_string(), object))
                    .collect()
            }
            SmartKind::Flower(flower) => flower.made().parts,
        }
    }

    /// It moved, turned or resized by `by`.
    pub fn transformed(&self, by: Transform) -> SmartKind {
        match self {
            SmartKind::Eye(eye) => SmartKind::Eye(eye.transformed(by)),
            SmartKind::Flower(flower) => SmartKind::Flower(flower.transformed(by)),
        }
    }

    /// A part's name, where it's said in no other language: in English.
    pub fn part_name(&self, part: &str) -> String {
        match self {
            SmartKind::Eye(_) => eye::part_name(part),
            SmartKind::Flower(_) => flower::part_name(part),
        }
    }

    pub fn eye(&self) -> Option<&Eye> {
        match self {
            SmartKind::Eye(eye) => Some(eye),
            SmartKind::Flower(_) => None,
        }
    }

    pub fn flower(&self) -> Option<&Flower> {
        match self {
            SmartKind::Flower(flower) => Some(flower),
            SmartKind::Eye(_) => None,
        }
    }
}

/// What a part is named when it's first made: as `names` says, by its
/// key, or by what it's a part of, numbered as it is ("petal-3", where
/// "petal" is named "Pétala": "Pétala 3"); else in English.
fn named(of: &SmartKind, names: &BTreeMap<String, String>, part: &str) -> String {
    if let Some(name) = names.get(part) {
        return name.clone();
    }
    let numbered = part
        .rsplit_once('-')
        .filter(|(_, number)| !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()));
    match numbered.and_then(|(base, number)| Some((names.get(base)?, number))) {
        Some((name, number)) => format!("{name} {number}"),
        None => of.part_name(part),
    }
}

impl Design {
    /// Adds a smart object made from `of`, to be sewn last: its parts,
    /// in a group of their own called `name`, each part named as
    /// `names` says (by part), or in English. None, where nothing of it
    /// can be made.
    pub fn add_smart(&mut self, of: SmartKind, name: &str, names: BTreeMap<String, String>) -> Option<GroupId> {
        let made = of.made();
        if made.is_empty() {
            return None;
        }
        let mut parts = Vec::new();
        for (part, mut object) in made {
            object.name = named(&of, &names, &part);
            let id = self.add(object);
            parts.push(SmartPart { part, id });
        }
        let ids: Vec<ObjectId> = parts.iter().map(|part| part.id).collect();
        // (Of one object, as of more: it's still the eye's group.)
        let group = GroupId(self.fresh_id());
        for id in &ids {
            if let Some(object) = self.object_mut(*id) {
                object.group = Some(group);
            }
        }
        self.groups.push(super::arrange::ObjectGroup {
            id: group,
            name: name.to_string(),
            parent: None,
            smart: Some(Smart {
                version: SMART_VERSION,
                of,
                parts,
                names,
            }),
        });
        Some(group)
    }

    /// What a group is made from, where it's a smart object.
    pub fn smart(&self, group: GroupId) -> Option<&Smart> {
        self.group_info(group)?.smart.as_ref()
    }

    /// The smart object an object is a part of: the innermost group
    /// it's in that's one.
    pub fn smart_of(&self, id: ObjectId) -> Option<GroupId> {
        let mut at = self.object(id)?.group;
        // (A file edited by hand could have groups in a circle.)
        for _ in 0..=self.groups.len() {
            let info = self.group_info(at?)?;
            if info.smart.is_some() {
                return Some(info.id);
            }
            at = info.parent;
        }
        None
    }

    /// Every member of a smart object, in the order they're sewn.
    pub fn smart_members(&self, group: GroupId) -> Vec<ObjectId> {
        if self.smart(group).is_none() {
            return Vec::new();
        }
        (self.objects.iter())
            .filter(|object| object.group == Some(group))
            .map(|object| object.id)
            .collect()
    }

    /// Sets what a smart object is made from, and makes its members
    /// again. False, where it's no smart object, or is set so already.
    pub fn set_smart(&mut self, group: GroupId, of: SmartKind) -> bool {
        let Some(smart) = self.group_info_mut(group).and_then(|info| info.smart.as_mut()) else {
            return false;
        };
        if smart.of == of {
            return false;
        }
        smart.of = of;
        self.remake_smart(group);
        true
    }

    /// Makes a smart object an ordinary group: its members are as they
    /// are, grouped, and no longer made from anything. False, where it
    /// was none.
    pub fn release_smart(&mut self, group: GroupId) -> bool {
        (self.group_info_mut(group)).is_some_and(|info| info.smart.take().is_some())
    }

    /// Makes a smart object's members again from what it's made of, in
    /// the place in the sewing order (and the layer) its first member
    /// had. A part that was made before keeps its member's id, name and
    /// flags; one made anew is a new object, named as its smart object
    /// says. (With none made, the group is left with no member, and is
    /// forgotten as such groups are.)
    fn remake_smart(&mut self, group: GroupId) {
        let Some(smart) = self.smart(group).cloned() else {
            return;
        };
        let held: Vec<usize> = (self.objects.iter().enumerate())
            .filter(|(_, object)| object.group == Some(group))
            .map(|(at, _)| at)
            .collect();
        let at = held.first().copied().unwrap_or(self.objects.len());
        let layer = self
            .objects
            .get(at)
            .filter(|_| !held.is_empty())
            .and_then(|object| object.layer);
        let mut was: Vec<Object> = Vec::new();
        for index in held.iter().rev() {
            was.push(self.objects.remove(*index));
        }
        let old = |part: &str| {
            let id = smart.parts.iter().find(|kept| kept.part == part)?.id;
            was.iter().find(|object| object.id == id)
        };
        let made = smart.of.made();
        let mut parts = Vec::new();
        for (k, (part, mut object)) in made.into_iter().enumerate() {
            match old(&part) {
                Some(was) => {
                    object.id = was.id;
                    object.name.clone_from(&was.name);
                    object.hidden = was.hidden;
                    object.locked = was.locked;
                    object.trim_before = was.trim_before;
                    object.trim_after = was.trim_after;
                    object.stop_after = was.stop_after;
                    object.carry_after.clone_from(&was.carry_after);
                }
                None => {
                    object.id = ObjectId(self.fresh_id());
                    object.name = named(&smart.of, &smart.names, &part);
                }
            }
            object.group = Some(group);
            object.layer = layer;
            parts.push(SmartPart { part, id: object.id });
            self.objects.insert((at + k).min(self.objects.len()), object);
        }
        if let Some(smart) = self.group_info_mut(group).and_then(|info| info.smart.as_mut()) {
            smart.parts = parts;
        }
        self.arrange();
    }

    /// Brings the smart objects into step after a change: `before` is
    /// the design as it was before it (see [`Design::follow`]). Whether
    /// anything was done.
    ///
    /// One whose members were all moved, turned or resized alike is
    /// made again there, at the size it's come to; one whose members
    /// were changed otherwise, by themselves, is an ordinary group from
    /// then on. One set otherwise in the change was made again by it.
    pub(crate) fn follow_smart(&mut self, before: &Design) -> bool {
        let smart: Vec<GroupId> = (self.groups.iter())
            .filter(|info| info.smart.is_some())
            .map(|info| info.id)
            .collect();
        let mut any = false;
        for group in smart {
            let (Some(was), Some(now)) = (before.smart(group), self.smart(group)) else {
                continue;
            };
            if was != now {
                continue;
            }
            let members = |design: &Design| -> Vec<Object> {
                (design.objects.iter())
                    .filter(|object| object.group == Some(group))
                    .cloned()
                    .collect()
            };
            let (had, has) = (members(before), members(self));
            if has.is_empty() {
                continue;
            }
            let same_ones = had.len() == has.len() && had.iter().all(|old| has.iter().any(|new| new.id == old.id));
            // (Named, hidden, locked or cut after, a member is as it's
            // made still: that's where it is in the design, its own.)
            let made_as = |old: &Object| has.iter().any(|new| new.id == old.id && new.made_as(old));
            if same_ones && had.iter().all(made_as) {
                continue;
            }
            // What the members were moved by: alike, all of them.
            let moved = (had.iter())
                .filter_map(|old| Some((old.placed.0, has.iter().find(|new| new.id == old.id)?.placed.0)))
                .find(|(old, new)| old != new)
                .and_then(|(old, new)| Some(old.inverse()?.then(new)));
            let alike = |by: Transform| {
                had.iter().all(|old| {
                    let Some(new) = has.iter().find(|new| new.id == old.id) else {
                        return false;
                    };
                    let mut expected = old.clone();
                    expected.transform(by);
                    placed_alike(&expected, new)
                })
            };
            match moved.filter(|by| same_ones && alike(*by)) {
                Some(by) => {
                    let of = now.of.transformed(by);
                    if let Some(smart) = self.group_info_mut(group).and_then(|info| info.smart.as_mut()) {
                        smart.of = of;
                    }
                    self.remake_smart(group);
                }
                None => {
                    self.release_smart(group);
                }
            }
            any = true;
        }
        any
    }
}

/// Whether two objects are one as it's moved: alike in all but where
/// they are, and there within a hair of each other. (What's moved is
/// worked out once by the app and again here, a hair apart.)
fn placed_alike(one: &Object, other: &Object) -> bool {
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-6 * (1.0 + a.abs().max(b.abs()));
    let paths = |a: &Path, b: &Path| {
        a.subpaths.len() == b.subpaths.len()
            && a.subpaths.iter().zip(&b.subpaths).all(|(a, b)| {
                let points = |subpath: &crate::geom::Subpath| -> Vec<crate::geom::Point> {
                    let mut points = vec![subpath.start];
                    for segment in &subpath.segments {
                        match *segment {
                            crate::geom::Segment::Line(p) => points.push(p),
                            crate::geom::Segment::Quad(c, p) => points.extend([c, p]),
                            crate::geom::Segment::Cubic(c1, c2, p) => points.extend([c1, c2, p]),
                        }
                    }
                    points
                };
                let (pa, pb) = (points(a), points(b));
                a.closed == b.closed
                    && pa.len() == pb.len()
                    && pa.iter().zip(&pb).all(|(p, q)| near(p.x, q.x) && near(p.y, q.y))
            })
    };
    one.thread == other.thread
        && one.spool == other.spool
        && one.fill_rule == other.fill_rule
        && one.keep == other.keep
        && one.stitch.kind() == other.stitch.kind()
        && one.stitches.is_none()
        && other.stitches.is_none()
        && paths(&one.path, &other.path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Rect, pt};
    use crate::model::{Color, EyePart, EyeStyle, FillStitch, Stitch};

    fn eye_at(style: EyeStyle, x: f64, y: f64, width: f64, height: f64) -> SmartKind {
        SmartKind::Eye(Eye::in_box(style, pt(x, y), width, height))
    }

    /// A change to the design, the smart objects brought into step
    /// after it, as an app's are.
    fn change(d: &mut Design, change: impl FnOnce(&mut Design)) {
        let before = d.clone();
        change(d);
        d.follow(&before);
    }

    fn eye_of(d: &Design, group: GroupId) -> Eye {
        d.smart(group)
            .and_then(|smart| smart.of.eye())
            .cloned()
            .expect("an eye")
    }

    fn parts(d: &Design, group: GroupId) -> Vec<String> {
        d.smart(group)
            .unwrap()
            .parts
            .iter()
            .map(|part| part.part.clone())
            .collect()
    }

    fn sample() -> (Design, ObjectId, GroupId) {
        let mut d = Design::new("eyes");
        let before = d.add(Object::new(
            Path::rect(Rect::new(pt(-40.0, -40.0), pt(-30.0, -30.0))),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        let names = BTreeMap::from([("iris".to_string(), "Íris".to_string())]);
        let eye = d
            .add_smart(eye_at(EyeStyle::Cartoon, 0.0, 0.0, 15.0, 20.0), "Eye", names)
            .unwrap();
        (d, before, eye)
    }

    use crate::geom::Path;

    #[test]
    fn an_eye_is_a_group_of_its_parts_made_from_what_its_set_as() {
        let (d, square, eye) = sample();
        let info = d.group_info(eye).unwrap();
        assert_eq!(info.name, "Eye");
        let members = d.smart_members(eye);
        assert_eq!(
            parts(&d, eye),
            ["sclera", "iris", "pupil", "outline", "highlight", "highlight_2"]
        );
        // Sewn after what was there, in the order the eye is sewn in,
        // each the part it says.
        let ids: Vec<ObjectId> = d.objects.iter().map(|object| object.id).collect();
        assert_eq!(ids[0], square);
        assert_eq!(ids[1..], members[..]);
        let smart = d.smart(eye).unwrap();
        assert_eq!(smart.parts.iter().map(|part| part.id).collect::<Vec<_>>(), members);
        assert!(
            members
                .iter()
                .all(|id| d.smart_of(*id) == Some(eye) && d.outermost_group(*id) == Some(eye))
        );
        assert_eq!(d.smart_of(square), None);
        // Named as they're said: in the language given, else in English.
        let named: Vec<&str> = members.iter().map(|id| d.object(*id).unwrap().name.as_str()).collect();
        assert_eq!(
            named,
            ["Sclera", "Íris", "Pupil", "Outline", "Highlight", "Highlight 2"]
        );
        // Each is the eye's part as the eye makes it.
        let made = eye_of(&d, eye).made();
        for (id, (_, object)) in members.iter().zip(&made.parts) {
            let member = d.object(*id).unwrap();
            assert!(member.made_as(object), "{}", member.name);
        }
        // Nothing to make, nothing added.
        let mut none = Design::new("");
        let mut bare = Eye::of(EyeStyle::Cute);
        (bare.pupil, bare.highlights) = (false, 0);
        // (An eye with nothing asked of it is still its line: it's made.)
        assert!(none.add_smart(SmartKind::Eye(bare), "Eye", BTreeMap::new()).is_some());
    }

    #[test]
    fn an_eye_moved_turned_or_resized_is_made_again_there() {
        let (mut d, _, eye) = sample();
        let members = d.smart_members(eye);
        // Moved: the eye is there, its parts as they were, moved.
        change(&mut d, |d| d.transform_group(eye, Transform::translate(pt(10.0, -5.0))));
        assert_eq!(eye_of(&d, eye).at, pt(10.0, -5.0));
        assert_eq!(d.smart_members(eye), members);
        // Made 0.3 the size, about its middle: no white now, one light;
        // the parts there still keep their ids.
        let quarter = Transform::scale(0.3, 0.3).about(pt(10.0, -5.0));
        change(&mut d, |d| d.transform_group(eye, quarter));
        let small = eye_of(&d, eye);
        assert!((small.width - 4.5).abs() < 1e-9 && (small.height - 6.0).abs() < 1e-9);
        assert!(small.at.distance(pt(10.0, -5.0)) < 1e-9);
        assert_eq!(parts(&d, eye), ["iris", "pupil", "outline", "highlight"]);
        let now = d.smart_members(eye);
        assert_eq!(now.len(), 4);
        assert!(now.iter().all(|id| members.contains(id)));
        // Every member is the eye's part as it's made at that size: not
        // the large one's made small.
        let made = small.made();
        for (id, (_, object)) in now.iter().zip(&made.parts) {
            assert!(d.object(*id).unwrap().made_as(object));
        }
        // Back to its size: all of it again, its white a new member
        // (in its place, first), named as a white is.
        change(&mut d, |d| d.transform_group(eye, quarter.inverse().unwrap()));
        assert_eq!(
            parts(&d, eye),
            ["sclera", "iris", "pupil", "outline", "highlight", "highlight_2"]
        );
        let again = d.smart_members(eye);
        assert!(!members.contains(&again[0]) && again[1..4] == members[1..4]);
        assert_eq!(d.object(again[0]).unwrap().name, "Sclera");
        // Turned a quarter: so is the eye.
        let turn = Transform::rotate(std::f64::consts::FRAC_PI_2).about(pt(10.0, -5.0));
        change(&mut d, |d| d.transform_group(eye, turn));
        assert_eq!(eye_of(&d, eye).turn, 90.0);
        assert!(d.smart(eye).is_some());
    }

    #[test]
    fn set_otherwise_its_made_again_and_changed_by_hand_its_ordinary() {
        let (mut d, _, eye) = sample();
        let members = d.smart_members(eye);
        // Hidden, a member stays hidden as it's made again.
        change(&mut d, |d| d.object_mut(members[2]).unwrap().hidden = true);
        assert!(d.smart(eye).is_some());
        // Asleep: its lashes and its lid, in its place, and nothing of
        // an open eye's.
        let mut asleep = eye_of(&d, eye).styled(EyeStyle::Sleeping);
        asleep.lashes = 4;
        change(&mut d, |d| assert!(d.set_smart(eye, SmartKind::Eye(asleep.clone()))));
        assert_eq!(parts(&d, eye), ["lashes", "lid"]);
        assert_eq!(d.objects.len(), 3);
        assert!(!d.set_smart(eye, SmartKind::Eye(asleep.clone())));
        // Open again: the pupil hidden still.
        change(&mut d, |d| {
            assert!(d.set_smart(eye, SmartKind::Eye(asleep.styled(EyeStyle::Cartoon))))
        });
        let pupil = d
            .smart(eye)
            .unwrap()
            .parts
            .iter()
            .find(|part| part.part == "pupil")
            .unwrap()
            .id;
        // (It's a new member, the pupil having been gone: shown.)
        assert!(!d.object(pupil).unwrap().hidden);
        let members = d.smart_members(eye);

        // A member's thread changed by itself: it's an ordinary group,
        // as it is.
        change(&mut d, |d| {
            d.object_mut(members[1]).unwrap().thread = Color::rgb(0, 120, 0)
        });
        assert!(d.smart(eye).is_none());
        assert_eq!(d.group_objects(eye), members);
        assert_eq!(d.object(members[1]).unwrap().thread, Color::rgb(0, 120, 0));
        // Moved now, it's moved as any group is: nothing's made again.
        let was = d.object(members[0]).unwrap().path.clone();
        change(&mut d, |d| d.transform_group(eye, Transform::scale(0.2, 0.2)));
        assert_eq!(
            d.object(members[0]).unwrap().path,
            was.transformed(Transform::scale(0.2, 0.2))
        );

        // Made ordinary on purpose, the same: as it is, grouped.
        let (mut d, _, eye) = sample();
        let members = d.smart_members(eye);
        let objects = d.objects.clone();
        change(&mut d, |d| assert!(d.release_smart(eye)));
        assert!(d.smart(eye).is_none() && d.group_info(eye).is_some());
        assert_eq!(d.objects, objects);
        assert_eq!(d.group_objects(eye), members);
        assert!(!d.release_smart(eye));
        // One taken away by itself: ordinary, the rest as they were.
        let (mut d, _, eye) = sample();
        let members = d.smart_members(eye);
        change(&mut d, |d| {
            d.remove(members[4]);
        });
        assert!(d.smart(eye).is_none());
        assert_eq!(d.group_objects(eye).len(), members.len() - 1);
    }

    #[test]
    fn an_eye_is_kept_in_the_designs_file_and_pasted_as_an_eye() {
        let (d, _, eye) = sample();
        let svg = crate::io::design_to_svg(&d);
        let options = crate::io::SvgOptions::default();
        let (read, _) = crate::io::design_from_svg(svg.as_bytes(), "eyes", &options).unwrap();
        assert_eq!(read.smart(eye), d.smart(eye));
        assert_eq!(read.smart_members(eye), d.smart_members(eye));
        // Moved after it's opened, it's made again as it was before.
        let mut read = read;
        change(&mut read, |d| {
            d.transform_group(eye, Transform::translate(pt(5.0, 0.0)))
        });
        assert!(read.smart(eye).is_some());
        assert_eq!(eye_of(&read, eye).at, pt(5.0, 0.0));

        // Copied and pasted: an eye of its own, its parts its own.
        let mut other = d.clone();
        let copied = d.copied(&d.smart_members(eye));
        let pasted = other.paste(&copied);
        let new = other.smart_of(pasted[0]).unwrap();
        assert_ne!(new, eye);
        assert_eq!(other.smart_members(new), pasted);
        let parts: Vec<ObjectId> = other.smart(new).unwrap().parts.iter().map(|part| part.id).collect();
        assert_eq!(parts, pasted);
        assert_eq!(eye_of(&other, new).at, pt(5.0, 5.0));
        // (Moved, it's that one that's made again.)
        change(&mut other, |d| {
            d.transform_group(new, Transform::translate(pt(0.0, 10.0)))
        });
        assert_eq!(eye_of(&other, new).at, pt(5.0, 15.0));
        assert_eq!(eye_of(&other, eye).at, pt(0.0, 0.0));
        let _ = EyePart::Iris;
    }

    fn flower_of(d: &Design, group: GroupId) -> Flower {
        d.smart(group)
            .and_then(|smart| smart.of.flower())
            .cloned()
            .expect("a flower")
    }

    #[test]
    fn a_flower_is_a_group_of_its_parts_each_petal_numbered_and_made_again_as_its_set() {
        use crate::model::FlowerStyle;
        let mut d = Design::new("flowers");
        let names = BTreeMap::from([
            ("petal".to_string(), "Pétala".to_string()),
            ("center".to_string(), "Miolo".to_string()),
        ]);
        let five = Flower::in_box(FlowerStyle::ForgetMeNot, pt(0.0, 0.0), 10.0, 10.0);
        let group = d.add_smart(SmartKind::Flower(five.clone()), "Flower", names).unwrap();
        assert_eq!(
            parts(&d, group),
            ["petal-1", "petal-2", "petal-3", "petal-4", "petal-5", "center"]
        );
        let members = d.smart_members(group);
        let named: Vec<&str> = members.iter().map(|id| d.object(*id).unwrap().name.as_str()).collect();
        assert_eq!(
            named,
            ["Pétala 1", "Pétala 2", "Pétala 3", "Pétala 4", "Pétala 5", "Miolo"]
        );
        // (In English where nothing's said.)
        let mut plain = Design::new("");
        let other = plain
            .add_smart(SmartKind::Flower(five.clone()), "Flower", BTreeMap::new())
            .unwrap();
        let first = plain.smart_members(other)[0];
        assert_eq!(plain.object(first).unwrap().name, "Petal 1");

        // Three petals: the first three are the members they were, the
        // center too; the other two are gone.
        let three = Flower {
            petals: 3,
            ..five.clone()
        };
        change(&mut d, |d| {
            assert!(d.set_smart(group, SmartKind::Flower(three.clone())))
        });
        assert_eq!(parts(&d, group), ["petal-1", "petal-2", "petal-3", "center"]);
        let now = d.smart_members(group);
        assert_eq!(now[..3], members[..3]);
        assert_eq!(now[3], members[5]);
        // Six: new ones, named as a petal is.
        let six = Flower { petals: 6, ..five };
        change(&mut d, |d| assert!(d.set_smart(group, SmartKind::Flower(six.clone()))));
        let now = d.smart_members(group);
        assert_eq!(now.len(), 7);
        assert_eq!(d.object(now[5]).unwrap().name, "Pétala 6");
        // Moved, it's made again there.
        change(&mut d, |d| d.transform_group(group, Transform::translate(pt(5.0, 0.0))));
        assert_eq!(flower_of(&d, group).at, pt(5.0, 0.0));
        assert_eq!(d.smart_members(group), now);
        // Kept in the design's file, as it's set.
        let svg = crate::io::design_to_svg(&d);
        let options = crate::io::SvgOptions::default();
        let (read, _) = crate::io::design_from_svg(svg.as_bytes(), "flowers", &options).unwrap();
        assert_eq!(read.smart(group), d.smart(group));
        assert_eq!(read.smart_members(group), now);
        // A petal changed by itself: an ordinary group.
        change(&mut d, |d| d.object_mut(now[0]).unwrap().thread = Color::rgb(0, 0, 200));
        assert!(d.smart(group).is_none());
    }
}
