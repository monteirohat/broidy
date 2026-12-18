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
use super::eye::{self, Eye, EyeMade};
use super::eye_pair::{EyePair, EyeSide};
use super::flower::{self, Flower};
use crate::geom::{Path, Transform};

/// The version of what a smart object keeps of itself.
pub const SMART_VERSION: u32 = 1;

/// What a smart object is made from. (An eye is larger than a flower
/// by all it can be set to, since 0.3.17: a design has a few of them,
/// and a box round it would be one more step to every one of its uses.)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum SmartKind {
    Eye(Eye),
    Flower(Flower),
    /// Two eyes made as one (since 0.3.17).
    EyePair(EyePair),
}

/// An eye's parts, each keyed as it goes ("iris-2"), the key after
/// `side` where it's an eye of a pair ("left/iris-2").
fn keyed(made: EyeMade, side: Option<EyeSide>) -> Vec<(String, Object)> {
    let keys = made.keys();
    (keys.into_iter().zip(made.parts))
        .map(|(key, (_, object))| match side {
            Some(side) => (format!("{}/{key}", side.key()), object),
            None => (key.to_string(), object),
        })
        .collect()
}

/// What a part of an eye of a pair is within its eye ("iris-2", of
/// "left/iris-2").
fn within_eye(key: &str) -> &str {
    key.split_once('/').map_or(key, |(_, part)| part)
}

/// Two eyes' parts, sewn part by part: each of the left's, and with it
/// the right's of the same part (and any of the right's before that that
/// the left hasn't), so that a thread is sewn in both eyes before the
/// next. Each eye's own are in the order they were.
fn part_by_part(left: Vec<(String, Object)>, right: Vec<(String, Object)>) -> Vec<(String, Object)> {
    let mut right = right.into_iter();
    let mut sewn = Vec::new();
    let mut waiting: Vec<(String, Object)> = Vec::new();
    for (key, object) in left {
        let part = within_eye(&key).to_string();
        sewn.push((key, object));
        if let Some(at) = waiting.iter().position(|(other, _)| within_eye(other) == part) {
            sewn.extend(waiting.drain(..=at));
            continue;
        }
        for (other, object) in right.by_ref() {
            let same = within_eye(&other) == part;
            waiting.push((other, object));
            if same {
                sewn.append(&mut waiting);
                break;
            }
        }
    }
    sewn.append(&mut waiting);
    sewn.extend(right);
    sewn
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
            SmartKind::Eye(eye) => keyed(eye.made(), None),
            SmartKind::Flower(flower) => flower.made().parts,
            // (Each eye's keyed by its side, "left/iris"; sewn part by part.)
            SmartKind::EyePair(pair) => {
                let [left, right] = pair.made();
                part_by_part(keyed(left, Some(EyeSide::Left)), keyed(right, Some(EyeSide::Right)))
            }
        }
    }

    /// It moved, turned or resized by `by`.
    pub fn transformed(&self, by: Transform) -> SmartKind {
        match self {
            SmartKind::Eye(eye) => SmartKind::Eye(eye.transformed(by)),
            SmartKind::Flower(flower) => SmartKind::Flower(flower.transformed(by)),
            SmartKind::EyePair(pair) => SmartKind::EyePair(pair.transformed(by)),
        }
    }

    /// A part's name, where it's said in no other language: in English
    /// (an eye's of a pair, its side's first: "Left Iris 2").
    pub fn part_name(&self, part: &str) -> String {
        match self {
            SmartKind::Eye(_) => eye::part_name(part),
            SmartKind::Flower(_) => flower::part_name(part),
            SmartKind::EyePair(_) => match part.split_once('/') {
                Some((side, part)) => match EyeSide::of_key(side) {
                    Some(side) => format!("{} {}", side.name(), eye::part_name(part)),
                    None => eye::part_name(part),
                },
                None => eye::part_name(part),
            },
        }
    }

    pub fn eye(&self) -> Option<&Eye> {
        match self {
            SmartKind::Eye(eye) => Some(eye),
            _ => None,
        }
    }

    pub fn flower(&self) -> Option<&Flower> {
        match self {
            SmartKind::Flower(flower) => Some(flower),
            _ => None,
        }
    }

    pub fn eye_pair(&self) -> Option<&EyePair> {
        match self {
            SmartKind::EyePair(pair) => Some(pair),
            _ => None,
        }
    }
}

/// What a part is named when it's first made: as `names` says, by its
/// key, or by what it's a part of, numbered as it is ("petal-3", where
/// "petal" is named "Pétala": "Pétala 3"); else in English. A part of an
/// eye of a pair ("left/iris-2") is named within its eye ("Íris 2"), in
/// what `names` has for its side ("{} do olho esquerdo": "Íris 2 do
/// olho esquerdo"), or in English ("Left Íris 2").
fn named(of: &SmartKind, names: &BTreeMap<String, String>, part: &str) -> String {
    if let Some(name) = names.get(part) {
        return name.clone();
    }
    if let Some((side, inner)) = part.split_once('/') {
        let within = named(of, names, inner);
        return match (names.get(side), EyeSide::of_key(side)) {
            (Some(said), _) if said.contains("{}") => said.replace("{}", &within),
            (_, Some(side)) => format!("{} {within}", side.name()),
            _ => within,
        };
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

    /// Unlinks a pair of eyes (since 0.3.17): its two eyes, each a smart
    /// object of its own, set as it was in the pair and where it was. The
    /// pair's group is its left eye's from then on, called `names[0]`;
    /// a new one beside it, called `names[1]`, is the right's. Their parts
    /// are the members that were, as they are and where they're sewn, each
    /// its eye's part (its key within it, "iris-2"). The new group, or
    /// None where `group` is no pair.
    pub fn unlink_pair(&mut self, group: GroupId, names: [&str; 2]) -> Option<GroupId> {
        let at = self.groups.iter().position(|info| info.id == group)?;
        let (smart, parent) = (self.groups[at].smart.clone()?, self.groups[at].parent);
        let pair = smart.of.eye_pair()?.clone();
        let [left, right] = pair.placed();
        let side_of = |side: EyeSide| -> Vec<SmartPart> {
            (smart.parts.iter())
                .filter_map(|part| {
                    let (of, key) = part.part.split_once('/')?;
                    (of == side.key()).then(|| SmartPart {
                        part: key.to_string(),
                        id: part.id,
                    })
                })
                .collect()
        };
        let (left_parts, right_parts) = (side_of(EyeSide::Left), side_of(EyeSide::Right));
        let other = GroupId(self.fresh_id());
        for part in &right_parts {
            if let Some(object) = self.object_mut(part.id) {
                object.group = Some(other);
            }
        }
        let made = |of: Eye, parts: Vec<SmartPart>| Smart {
            version: SMART_VERSION,
            of: SmartKind::Eye(of),
            parts,
            names: smart.names.clone(),
        };
        self.groups[at].name = names[0].to_string();
        self.groups[at].smart = Some(made(left, left_parts));
        self.groups.insert(
            at + 1,
            super::arrange::ObjectGroup {
                id: other,
                name: names[1].to_string(),
                parent,
                smart: Some(made(right, right_parts)),
            },
        );
        Some(other)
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
    use crate::model::{Color, EyePair, EyePart, EyeStyle, FillStitch, Stitch};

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

    fn pair_of(d: &Design, group: GroupId) -> EyePair {
        d.smart(group)
            .and_then(|smart| smart.of.eye_pair())
            .cloned()
            .expect("a pair of eyes")
    }

    #[test]
    fn a_pair_of_eyes_is_one_smart_object_its_parts_named_for_their_eye_and_sewn_part_by_part() {
        let (mut d, _, eye) = sample();
        let single = eye_of(&d, eye);
        // Made a pair: the eye's group is the pair's, its parts each eye's,
        // the left's and the right's of each part one after the other, so
        // a thread is sewn in both before the next.
        change(&mut d, |d| {
            assert!(d.set_smart(eye, SmartKind::EyePair(EyePair::of(&single))))
        });
        let pair = pair_of(&d, eye);
        assert_eq!(
            parts(&d, eye),
            [
                "left/sclera",
                "right/sclera",
                "left/iris",
                "right/iris",
                "left/pupil",
                "right/pupil",
                "left/outline",
                "right/outline",
                "left/highlight",
                "right/highlight",
                "left/highlight_2",
                "right/highlight_2"
            ]
        );
        // Named for their eye: as the language given says ("Íris" and the
        // left eye's "{} do olho esquerdo"), else in English.
        let members = d.smart_members(eye);
        let named: Vec<&str> = members.iter().map(|id| d.object(*id).unwrap().name.as_str()).collect();
        assert_eq!(&named[..4], ["Left Sclera", "Right Sclera", "Left Íris", "Right Íris"]);
        let mut there = Design::new("");
        let names = BTreeMap::from([
            ("iris".to_string(), "Íris".to_string()),
            ("left".to_string(), "{} do olho esquerdo".to_string()),
        ]);
        let other = there
            .add_smart(SmartKind::EyePair(pair.clone()), "Olhos", names)
            .unwrap();
        let named: Vec<String> = (there.smart_members(other).iter())
            .map(|id| there.object(*id).unwrap().name.clone())
            .collect();
        assert_eq!(
            named[..4],
            [
                "Sclera do olho esquerdo",
                "Right Sclera",
                "Íris do olho esquerdo",
                "Right Íris"
            ]
        );
        // (A band of a shaded iris numbered within its eye's name.)
        let mut person = Design::new("");
        let names = BTreeMap::from([("left".to_string(), "{} do olho esquerdo".to_string())]);
        let shaded = EyePair::of(&Eye::in_box(EyeStyle::Realistic, pt(0.0, 0.0), 28.0, 14.0));
        let group = person.add_smart(SmartKind::EyePair(shaded), "", names).unwrap();
        let band = (person.smart(group).unwrap().parts.iter())
            .find(|part| part.part == "left/iris-2")
            .map(|part| person.object(part.id).unwrap().name.clone());
        assert_eq!(band.as_deref(), Some("Iris 2 do olho esquerdo"));
        // Each part is its eye's as that eye is made.
        let [left, right] = pair.made();
        let made = SmartKind::EyePair(pair.clone()).made();
        for (key, object) in &made {
            let (side, part) = key.split_once('/').unwrap();
            let of = if side == "left" { &left } else { &right };
            let at = of.keys().iter().position(|each| *each == part).unwrap();
            assert!(object.made_as(&of.parts[at].1), "{key}");
        }

        // Moved, turned and resized whole, it's made again there as one.
        let members = d.smart_members(eye);
        change(&mut d, |d| d.transform_group(eye, Transform::translate(pt(4.0, 0.0))));
        assert_eq!(pair_of(&d, eye).at, pair.at + pt(4.0, 0.0));
        assert_eq!(d.smart_members(eye), members);
        let about = pair_of(&d, eye).at;
        change(&mut d, |d| {
            d.transform_group(eye, Transform::rotate(std::f64::consts::FRAC_PI_2).about(about))
        });
        assert_eq!(pair_of(&d, eye).turn, 90.0);
        change(&mut d, |d| {
            d.transform_group(eye, Transform::scale(0.5, 0.5).about(about))
        });
        let small = pair_of(&d, eye);
        assert!((small.separation - pair.separation / 2.0).abs() < 1e-9);
        assert!((small.eye.width - pair.eye.width / 2.0).abs() < 1e-9);
        assert!(d.smart(eye).is_some());
        // Kept in the design's file, as it's set.
        let svg = crate::io::design_to_svg(&d);
        let options = crate::io::SvgOptions::default();
        let (read, _) = crate::io::design_from_svg(svg.as_bytes(), "pair", &options).unwrap();
        assert_eq!(read.smart(eye), d.smart(eye));
        // One again: the eye, where the pair was.
        change(&mut d, |d| assert!(d.set_smart(eye, SmartKind::Eye(small.single()))));
        assert_eq!(eye_of(&d, eye), small.single());
        assert!(parts(&d, eye).iter().all(|part| !part.contains('/')));
        // A part of a pair changed by itself: an ordinary group.
        change(&mut d, |d| {
            d.set_smart(eye, SmartKind::EyePair(EyePair::of(&single)));
        });
        let first = d.smart_members(eye)[0];
        change(&mut d, |d| d.object_mut(first).unwrap().thread = Color::rgb(0, 0, 200));
        assert!(d.smart(eye).is_none());
    }

    #[test]
    fn a_pair_unlinked_is_two_eyes_that_look_and_sew_as_the_pair_did() {
        let mut d = Design::new("eyes");
        let eye = Eye {
            look: pt(0.5, 0.2),
            ..Eye::in_box(EyeStyle::Realistic, pt(5.0, 5.0), 28.0, 14.0)
        };
        let pair = EyePair {
            turn: 10.0,
            shared_light: false,
            ..EyePair::of(&eye)
        };
        let names = BTreeMap::from([("left".to_string(), "{} do olho esquerdo".to_string())]);
        let group = d.add_smart(SmartKind::EyePair(pair.clone()), "Olhos 1", names).unwrap();
        let objects = d.objects.clone();
        let kept = d.smart(group).unwrap().clone();
        let before = d.clone();
        let right = d.unlink_pair(group, ["Olho 2", "Olho 3"]).expect("unlinked");
        d.follow(&before);
        // The pair's group is the left eye's now, and a new one the right's,
        // beside it; each an eye set as it was in the pair.
        assert_ne!(right, group);
        assert_eq!(d.group_info(group).unwrap().name, "Olho 2");
        assert_eq!(d.group_info(right).unwrap().name, "Olho 3");
        let [left_eye, right_eye] = pair.placed();
        assert_eq!(eye_of(&d, group), left_eye);
        assert_eq!(eye_of(&d, right), right_eye);
        // Their parts are the pair's, as they were, in the order they were
        // sewn: nothing new is made, and they look and sew as they did.
        assert_eq!(d.objects, {
            let mut were = objects.clone();
            for object in &mut were {
                let part = kept.parts.iter().find(|part| part.id == object.id).unwrap();
                if part.part.starts_with("right/") {
                    object.group = Some(right);
                }
            }
            were
        });
        for (group, side) in [(group, "left/"), (right, "right/")] {
            let smart = d.smart(group).unwrap();
            let wanted: Vec<&SmartPart> = kept.parts.iter().filter(|part| part.part.starts_with(side)).collect();
            assert_eq!(smart.parts.len(), wanted.len());
            for (part, was) in smart.parts.iter().zip(wanted) {
                assert_eq!((part.id, format!("{side}{}", part.part)), (was.id, was.part.clone()));
            }
            let made = smart.of.made();
            for ((key, object), member) in made.iter().zip(d.smart_members(group)) {
                assert!(d.object(member).unwrap().made_as(object), "{side}{key}");
            }
        }
        // Each is an eye of its own: one moved, the other isn't.
        change(&mut d, |d| d.transform_group(right, Transform::translate(pt(0.0, 9.0))));
        assert!(eye_of(&d, right).at.distance(right_eye.at + pt(0.0, 9.0)) < 1e-9);
        assert_eq!(eye_of(&d, group), left_eye);
        // Of what's no pair, nothing.
        assert_eq!(d.unlink_pair(group, ["", ""]), None);
        assert_eq!(d.unlink_pair(GroupId(9999), ["", ""]), None);
    }
}
