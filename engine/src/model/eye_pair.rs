//! A pair of eyes (since 0.3.17): one smart object (see
//! [`super::smart`]), two eyes made as one, picked, moved, turned and
//! resized as one and set as one.
//!
//! An [`EyePair`] keeps where the pair is and how it's turned (its
//! middle, half way between its eyes' inner corners), how far apart its
//! eyes are, and one eye, [`EyePair::eye`]: the right one, as it's set in
//! the pair's own frame (its size, its own turn and flips, and all the
//! rest, but where it is, which is the pair's to say). The left eye is
//! made from it: turned over left to right where it's mirrored (the
//! inner corners toward each other), else as it is, beside it.
//!
//! - **What's mirrored.** The eye's own shape: its opening, its lids,
//!   its lines, its lashes, its own turn. Not the light: an eye's light
//!   is the page's (see [`super::eye`]), so both eyes are lit from the
//!   same place, their highlights on the same side of each, however the
//!   pair's turned. Not where they look: both look the same way on the
//!   cloth, the left's `look` the right's turned over to it, so they're
//!   neither crossed nor apart. Either can be mirrored on purpose
//!   (`shared_gaze`, `shared_light` off): both looking in, or out; lit
//!   each from its outer side.
//! - **Linked.** While it is, the two are set alike, from either one.
//!   Set apart (`linked` off), each is set by itself (the left in
//!   [`EyePair::left`], as the right would be before it's turned over),
//!   beginning as it was: what they look at and where the light is are
//!   still shared, where they're set so.
//! - **Unlinked.** [`super::Design::unlink_pair`] leaves the two eyes,
//!   each a smart object of its own, as they were in the pair.
//!
//! Its parts are each eye's, keyed by the eye's side ("left/iris",
//! "right/iris-2") and sewn part by part, the left's of each then the
//! right's (see [`super::SmartKind::made`]): two eyes are sewn in as many
//! threads as one is.

use serde::{Deserialize, Serialize};

use super::eye::{Eye, EyeMade, Turned};
use crate::geom::{Point, Transform, pt};

/// The least and most room between a pair's eyes, mm.
pub const SEPARATION: (f64, f64) = (1.0, 150.0);
/// How far a pair is turned as a whole, degrees, the least and most.
pub const PAIR_TURNS: (f64, f64) = (-360.0, 360.0);

/// Which eye of a pair: as they are on the cloth with the pair level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EyeSide {
    Left,
    #[default]
    Right,
}

impl EyeSide {
    pub const BOTH: [EyeSide; 2] = [EyeSide::Left, EyeSide::Right];

    /// What it goes by, in its parts' keys ("left/iris").
    pub fn key(self) -> &'static str {
        match self {
            EyeSide::Left => "left",
            EyeSide::Right => "right",
        }
    }

    pub fn of_key(key: &str) -> Option<EyeSide> {
        EyeSide::BOTH.into_iter().find(|side| side.key() == key)
    }

    /// What it's called where it's said in no other language.
    pub fn name(self) -> &'static str {
        match self {
            EyeSide::Left => "Left",
            EyeSide::Right => "Right",
        }
    }

    /// Its own of two things kept left then right.
    pub fn of<T>(self, both: &[T; 2]) -> &T {
        match self {
            EyeSide::Left => &both[0],
            EyeSide::Right => &both[1],
        }
    }
}

/// A pair of eyes, as it's set. Lengths are millimetres.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EyePair {
    /// Its middle, on the cloth: half way between its eyes' inner corners.
    pub at: Point,
    /// How far it's turned as a whole, degrees, the way a clock's hands
    /// go: 0, its eyes side by side, level.
    pub turn: f64,
    /// Turned over as a whole, left to right and top to bottom.
    pub flip: bool,
    pub flop: bool,
    /// The room between its eyes, from one's inner corner to the other's
    /// (as they'd be, neither turned by itself).
    pub separation: f64,
    /// The left eye is the right one turned over, inner corner to inner
    /// corner; else it's the right one as it is.
    pub mirror: bool,
    /// The two are set alike; else each by itself.
    pub linked: bool,
    /// Both look the same way on the cloth; else (mirrored) each the
    /// other's mirror image: both in, or out.
    pub shared_gaze: bool,
    /// Both are lit from the same place on the page; else (mirrored) each
    /// from the mirror image of the other's.
    pub shared_light: bool,
    /// The right eye as it's set, in the pair's own frame (both, while
    /// they're linked): its `at` is nothing, where it is being the pair's.
    pub eye: Eye,
    /// The left eye set by itself, while they're not linked: as the right
    /// one would be set, before it's turned over to be the left. (Boxed,
    /// so a pair isn't much larger than another smart object.)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left: Option<Box<Eye>>,
}

/// An eye as it's set in a pair's own frame: within what it can be, its
/// `at` nothing.
fn framed(eye: &Eye) -> Eye {
    Eye {
        at: Point::ZERO,
        ..eye.sound()
    }
}

impl Default for EyePair {
    fn default() -> Self {
        EyePair::of(&Eye {
            at: Point::ZERO,
            ..Eye::default()
        })
    }
}

/// What turns a thing over left to right (`over`), and top to bottom.
fn signs(flip: bool, flop: bool) -> (f64, f64) {
    let over = |turned: bool| if turned { -1.0 } else { 1.0 };
    (over(flip), over(flop))
}

impl EyePair {
    /// A pair of an eye: about where it is, turned and turned over as it
    /// is, as far apart as it's wide, its right eye (its left, where it's
    /// turned over) the eye as it's set.
    pub fn of(eye: &Eye) -> EyePair {
        let eye = eye.sound();
        EyePair {
            at: eye.at,
            turn: eye.turn,
            flip: eye.flip,
            flop: eye.flop,
            separation: eye.width.clamp(SEPARATION.0, SEPARATION.1),
            mirror: true,
            linked: true,
            shared_gaze: true,
            shared_light: true,
            eye: Eye {
                at: Point::ZERO,
                turn: 0.0,
                flip: false,
                flop: false,
                ..eye
            },
            left: None,
        }
    }

    /// One eye again, where the pair is: its right eye (as it's set), at
    /// its middle.
    pub fn single(&self) -> Eye {
        let pair = self.sound();
        pair.put(&pair.eye)
    }

    /// The pair with all it's set as within what it can be.
    pub fn sound(&self) -> EyePair {
        let mut pair = self.clone();
        if !pair.at.is_finite() {
            pair.at = Point::ZERO;
        }
        pair.turn = match pair.turn.is_finite() {
            true => pair.turn.clamp(PAIR_TURNS.0, PAIR_TURNS.1),
            false => 0.0,
        };
        pair.separation = match pair.separation.is_finite() {
            true => pair.separation.clamp(SEPARATION.0, SEPARATION.1),
            false => pair.eye.sound().width.clamp(SEPARATION.0, SEPARATION.1),
        };
        pair.eye = framed(&pair.eye);
        pair.left = pair.left.as_deref().map(|own| Box::new(framed(own)));
        pair
    }

    /// What takes the pair's own frame (its middle at the origin, level,
    /// its eyes along the x axis) to where it is on the cloth.
    pub fn frame(&self) -> Transform {
        let (across, down) = signs(self.flip, self.flop);
        Transform::scale(across, down)
            .then(Transform::rotate(self.turn.to_radians()))
            .then(Transform::translate(self.at))
    }

    /// What an eye of it is set as, as it's set (and shown) by itself:
    /// where it is is nothing. The left one, linked, is the right one,
    /// looking (where it's shared) the same way on the cloth and lit
    /// (where it isn't shared) from the mirror image of its light.
    pub fn settings(&self, side: EyeSide) -> Eye {
        let pair = self.sound();
        match side {
            EyeSide::Right => pair.eye.clone(),
            EyeSide::Left => pair.left_settings(),
        }
    }

    fn left_settings(&self) -> Eye {
        let linked = self.linked || self.left.is_none();
        let mut left = match (self.left.as_deref(), linked) {
            (Some(own), false) => own.clone(),
            _ => self.eye.clone(),
        };
        left.at = Point::ZERO;
        if self.shared_gaze {
            let right = self.local(EyeSide::Right, &self.eye);
            let to = self.local(EyeSide::Left, &left);
            left.look = same_way(&right, &to, self.eye.look);
        } else if linked {
            left.look = self.eye.look;
        }
        if self.shared_light {
            left.light = self.eye.light;
        } else if linked {
            left.light = match self.mirror {
                true => self.mirrored_light(self.eye.light),
                false => self.eye.light,
            };
        }
        left
    }

    /// An eye of it set as `set` is (where it is being the pair's to
    /// say): while they're linked, both are; else that one, and the other
    /// as far as they share where they look and the light.
    pub fn with_settings(&self, side: EyeSide, set: &Eye) -> EyePair {
        let mut pair = self.sound();
        let set = Eye {
            at: Point::ZERO,
            ..set.sound()
        };
        // (Where the left looks and its light, set as they were, aren't
        // brought to the right and back: that could make them a hair
        // otherwise, and an eye set as it is is to leave the pair as it
        // was.)
        let was = pair.settings(side);
        let (looks, lit) = (set.look != was.look, set.light != was.light);
        let linked = pair.linked || pair.left.is_none();
        match side {
            EyeSide::Right => pair.eye = set,
            EyeSide::Left if linked => {
                // (As the right one is, where they look and the light
                // brought back to it.)
                let mut right = set.clone();
                if pair.shared_gaze {
                    let from = pair.local(EyeSide::Left, &set);
                    let to = pair.local(EyeSide::Right, &set);
                    right.look = match looks {
                        true => same_way(&from, &to, set.look),
                        false => pair.eye.look,
                    };
                }
                if !pair.shared_light && pair.mirror {
                    right.light = match lit {
                        true => pair.mirrored_light(set.light),
                        false => pair.eye.light,
                    };
                }
                pair.eye = right;
            }
            EyeSide::Left => {
                let own = pair.left.as_deref().cloned().unwrap_or_else(|| set.clone());
                let mut left = set.clone();
                if pair.shared_gaze {
                    if looks {
                        let from = pair.local(EyeSide::Left, &set);
                        let to = pair.local(EyeSide::Right, &pair.eye);
                        pair.eye.look = same_way(&from, &to, set.look);
                    } else {
                        left.look = own.look;
                    }
                }
                if pair.shared_light {
                    if lit {
                        pair.eye.light = set.light;
                    } else {
                        left.light = own.light;
                    }
                }
                pair.left = Some(Box::new(left));
            }
        }
        pair.sound()
    }

    /// The pair linked, or set apart: each eye then set by itself,
    /// beginning as it is. Linked again, the left is the right's again.
    pub fn with_linked(&self, linked: bool) -> EyePair {
        let pair = self.sound();
        match linked {
            true => EyePair {
                linked: true,
                left: None,
                ..pair
            },
            false if !pair.linked && pair.left.is_some() => pair,
            false => EyePair {
                linked: false,
                left: Some(Box::new(pair.settings(EyeSide::Left))),
                ..pair
            },
        }
    }

    /// The light the right eye has, `light`, as the left one has it
    /// where it's the mirror image: across the line between them.
    fn mirrored_light(&self, light: f64) -> f64 {
        (180.0 - 2.0 * self.turn - light).rem_euclid(360.0)
    }

    /// An eye of it set as `set`, where it is in the pair's own frame:
    /// beside the middle by half the room between them and half its
    /// width; the left one turned over, where it's mirrored.
    fn local(&self, side: EyeSide, set: &Eye) -> Eye {
        let away = self.separation / 2.0 + set.width / 2.0;
        match side {
            EyeSide::Right => Eye {
                at: pt(away, 0.0),
                ..set.clone()
            },
            EyeSide::Left if self.mirror => Eye {
                at: pt(-away, 0.0),
                turn: -set.turn,
                flip: !set.flip,
                ..set.clone()
            },
            EyeSide::Left => Eye {
                at: pt(-away, 0.0),
                ..set.clone()
            },
        }
    }

    /// An eye as it is in the pair's own frame, put where the pair is.
    /// (Its size kept as it is: the pair's frame doesn't resize it.)
    fn put(&self, local: &Eye) -> Eye {
        match Turned::by(local.frame().then(self.frame()), local.turn, local.flip) {
            Some(there) => Eye {
                at: there.at,
                turn: there.turn,
                flip: there.flip,
                flop: there.flop,
                ..local.clone()
            }
            .sound(),
            None => local.clone(),
        }
    }

    /// Its two eyes, the left and the right, each where it is on the
    /// cloth and set as it's made.
    pub fn placed(&self) -> [Eye; 2] {
        let pair = self.sound();
        EyeSide::BOTH.map(|side| pair.put(&pair.local(side, &pair.settings(side))))
    }

    /// What each eye is sewn as, the left's and the right's.
    pub fn made(&self) -> [EyeMade; 2] {
        self.placed().map(|eye| eye.made())
    }

    /// The pair with an eye of it looking toward a place on the cloth (as
    /// [`Eye::looking_at`]), and the other as it's set to: the same way,
    /// where they share where they look.
    pub fn looking_at(&self, side: EyeSide, at: Point) -> EyePair {
        let placed = self.placed();
        let eye = side.of(&placed);
        if !eye.style.open() {
            return self.clone();
        }
        let looking = eye.looking_at(at);
        let set = Eye {
            look: looking.look,
            ..self.settings(side)
        };
        self.with_settings(side, &set)
    }

    /// The pair moved, turned, flipped or resized by `by`: the same pair
    /// there, its eyes and the room between them as many times wider and
    /// taller. (Leaned over, it's upright still.)
    pub fn transformed(&self, by: Transform) -> EyePair {
        let pair = self.sound();
        let Some(there) = Turned::by(pair.frame().then(by), pair.turn, pair.flip) else {
            return pair;
        };
        let stretch = Transform::scale(there.wider, there.taller);
        let sized = |eye: &Eye| Eye {
            at: Point::ZERO,
            ..eye.transformed(stretch)
        };
        EyePair {
            at: there.at,
            turn: there.turn,
            flip: there.flip,
            flop: there.flop,
            separation: pair.separation * there.wider,
            eye: sized(&pair.eye),
            left: pair.left.as_deref().map(|own| Box::new(sized(own))),
            ..pair
        }
        .sound()
    }
}

/// Where an eye `to` looks for its iris (with none, its pupil) to be off
/// its middle as `from`'s is looking `look`, the same way, each where it
/// is in the pair's own frame: as far as it can look, on the way there.
/// (Two eyes alike in size and level, each the other's mirror image or
/// itself, look as one does with the sign turned or not, to the last
/// figure.)
fn same_way(from: &Eye, to: &Eye, look: Point) -> Point {
    let (one, other) = (from.look_room(), to.look_room());
    let (from_over, to_over) = (signs(from.flip, from.flop), signs(to.flip, to.flop));
    if one == other && from.turn == 0.0 && to.turn == 0.0 {
        return pt(look.x * from_over.0 * to_over.0, look.y * from_over.1 * to_over.1);
    }
    if !(other.0 > 0.0 && other.1 > 0.0) {
        return look;
    }
    let own = pt(look.x * one.0 * from_over.0, look.y * one.1 * from_over.1);
    let way = own.rotated(from.turn.to_radians());
    let level = way.rotated(-to.turn.to_radians());
    let raw = pt(level.x * to_over.0 / other.0, level.y * to_over.1 / other.1);
    let far = raw.length();
    if far > 1.0 { raw * (1.0 / far) } else { raw }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Rect, Transform, pt};
    use crate::model::{Design, EyePart, EyePreset, EyeStyle, Object, SmartKind};
    use crate::model::{Expression, IrisPattern, PupilShape, Strand};
    use crate::{checks, plan};

    fn cartoon() -> Eye {
        Eye::in_box(EyeStyle::Cartoon, pt(3.0, -2.0), 12.0, 16.0)
    }

    fn near(a: Point, b: Point) -> bool {
        a.distance(b) < 1e-6
    }

    fn bounds(object: &Object) -> Rect {
        object.path.tight_bounds()
    }

    /// Where a part's middle is from its eye's middle, on the cloth.
    fn off(eye: &Eye, made: &crate::model::EyeMade, part: EyePart) -> Point {
        bounds(made.part(part).expect("the part")).center() - eye.at
    }

    #[test]
    fn a_pair_is_two_eyes_the_left_the_right_turned_over_either_side_of_its_middle() {
        let pair = EyePair::of(&cartoon());
        // As it comes: about where the eye was, as far apart as an eye is
        // wide, set alike and turned over to face each other, looking and
        // lit alike.
        assert_eq!((pair.at, pair.turn, pair.separation), (pt(3.0, -2.0), 0.0, 12.0));
        assert!(pair.mirror && pair.linked && pair.shared_gaze && pair.shared_light);
        assert_eq!(pair.left, None);
        let [left, right] = pair.placed();
        assert_eq!((left.at, right.at), (pt(-9.0, -2.0), pt(15.0, -2.0)));
        assert!(left.flip && !right.flip && !left.flop && !right.flop);
        assert_eq!((left.turn, right.turn), (0.0, 0.0));
        assert_eq!(
            Eye {
                at: right.at,
                flip: false,
                ..left.clone()
            },
            right
        );
        // Each is an eye of its own, made as it would be by itself.
        let [made_left, made_right] = pair.made();
        assert_eq!(made_left, left.made());
        assert_eq!(made_right, right.made());
        assert_eq!(made_left.keys(), made_right.keys());

        // Mirrored where it's the eye's own: its white and its line, each
        // the other's mirror image about the pair's middle.
        for part in [EyePart::Sclera, EyePart::Outline] {
            let (one, other) = (
                bounds(made_left.part(part).unwrap()),
                bounds(made_right.part(part).unwrap()),
            );
            let mirrored = Rect::new(pt(6.0 - other.max.x, other.min.y), pt(6.0 - other.min.x, other.max.y));
            assert!(near(one.min, mirrored.min) && near(one.max, mirrored.max), "{part:?}");
        }
        // The light is the page's, the same for both: each eye's highlights
        // are on the same side of it, up and to the left.
        for part in [EyePart::Highlight, EyePart::Highlight2] {
            let (one, other) = (off(&left, &made_left, part), off(&right, &made_right, part));
            assert!(near(one, other), "{part:?}: {one:?} {other:?}");
        }
        assert!(off(&left, &made_left, EyePart::Highlight).x < -0.5);
        // Looking aside, both look the same way: neither crossed nor apart.
        let looking = pair.with_settings(
            EyeSide::Right,
            &Eye {
                look: pt(0.8, 0.3),
                ..pair.settings(EyeSide::Right)
            },
        );
        let [left, right] = looking.placed();
        let (one, other) = (left.gaze().unwrap() - left.at, right.gaze().unwrap() - right.at);
        assert!(near(one, other) && one.x > 1.0 && one.y > 0.2, "{one:?} {other:?}");
        assert_eq!(left.look, pt(-0.8, 0.3));

        // Not shared, the gaze and the light are mirrored too: both eyes
        // look in, or out; and are lit from outside each.
        let mirrored = EyePair {
            shared_gaze: false,
            shared_light: false,
            ..looking.clone()
        };
        let [left, right] = mirrored.placed();
        let (one, other) = (left.gaze().unwrap() - left.at, right.gaze().unwrap() - right.at);
        assert!(near(one, pt(-other.x, other.y)) && other.x > 1.0, "{one:?} {other:?}");
        assert_eq!(left.light, 45.0);
        // (Where the light is on each, from its iris's middle.)
        let lit = |eye: &Eye| bounds(eye.made().part(EyePart::Highlight).unwrap()).center() - eye.gaze().unwrap();
        let (one, other) = (lit(&left), lit(&right));
        assert!(near(one, pt(-other.x, other.y)) && other.x < -0.5, "{one:?} {other:?}");

        // Not mirrored: the left is the right as it is, beside it.
        let alike = EyePair {
            mirror: false,
            ..looking
        };
        let [left, right] = alike.placed();
        assert!(!left.flip && !right.flip);
        assert_eq!(Eye { at: right.at, ..left }, right);
    }

    #[test]
    fn a_pairs_eyes_are_as_far_apart_as_its_separation_and_it_turns_as_a_whole() {
        // The room between the eyes' inner corners.
        let corners = |pair: &EyePair| {
            let [left, right] = pair.placed();
            let (one, other) = (left.opening().tight_bounds(), right.opening().tight_bounds());
            other.min.x - one.max.x
        };
        let mut pair = EyePair::of(&cartoon());
        assert!((corners(&pair) - 12.0).abs() < 1e-6, "{}", corners(&pair));
        pair.separation = 20.0;
        assert!((corners(&pair) - 20.0).abs() < 1e-6, "{}", corners(&pair));
        // (Of a person's eye, whose corners aren't at its middle's height,
        // the same, to what its line is fitted to.)
        let person = EyePair {
            separation: 5.0,
            ..EyePair::of(&Eye::of(EyeStyle::Realistic))
        };
        assert!((corners(&person) - 5.0).abs() < 0.02, "{}", corners(&person));
        // Held to the room there can be.
        assert_eq!(
            EyePair {
                separation: 0.0,
                ..pair.clone()
            }
            .sound()
            .separation,
            SEPARATION.0
        );
        assert_eq!(
            EyePair {
                separation: 900.0,
                ..pair.clone()
            }
            .sound()
            .separation,
            SEPARATION.1
        );
        assert_eq!(
            EyePair {
                separation: f64::NAN,
                ..pair.clone()
            }
            .sound()
            .separation,
            12.0
        );

        // Turned as a whole: the line between them turned, its middle
        // where it was, each eye turned with it, the left still the
        // right turned over.
        let turned = EyePair {
            turn: 30.0,
            ..pair.clone()
        };
        let [left, right] = turned.placed();
        let way = right.at - left.at;
        assert!((way.angle().to_degrees() - 30.0).abs() < 1e-9, "{way:?}");
        assert!((way.length() - 32.0).abs() < 1e-9);
        assert!(near(left.at.midpoint(right.at), pair.at));
        assert_eq!(
            (left.turn, right.turn, left.flip, right.flip),
            (30.0, 30.0, true, false)
        );
        // (Its eyes are those of the level pair, turned about its middle.)
        let about = Transform::rotate(30f64.to_radians()).about(pair.at);
        for (turned, level) in turned.placed().iter().zip(pair.placed()) {
            let there = level.transformed(about);
            assert!(near(turned.at, there.at) && turned.turn == there.turn && turned.flip == there.flip);
        }
        // And still lit from the page's upper left, both: the light isn't
        // turned with them.
        for eye in turned.placed() {
            assert_eq!(eye.light, 135.0);
            let lit = off(&eye, &eye.made(), EyePart::Highlight);
            assert!(lit.x < -0.5 && lit.y < -0.5, "{lit:?}");
        }
    }

    #[test]
    fn a_pair_moved_turned_flipped_or_resized_whole_is_the_same_pair_there() {
        let pair = EyePair {
            separation: 10.0,
            ..EyePair::of(&cartoon())
        };
        // Moved.
        let moved = pair.transformed(Transform::translate(pt(5.0, 1.0)));
        assert_eq!(moved.at, pt(8.0, -1.0));
        assert_eq!(
            EyePair {
                at: pair.at,
                ..moved.clone()
            },
            pair
        );
        // Twice as large about its middle: its eyes, and the room between.
        let large = pair.transformed(Transform::scale(2.0, 2.0).about(pair.at));
        assert_eq!((large.at, large.separation), (pair.at, 20.0));
        assert_eq!((large.eye.width, large.eye.height), (24.0, 32.0));
        // Wider only: the eyes wider, as far apart for it.
        let wide = pair.transformed(Transform::scale(1.5, 1.0).about(pair.at));
        assert_eq!((wide.separation, wide.eye.width, wide.eye.height), (15.0, 18.0, 16.0));
        // Turned a quarter.
        let turned = pair.transformed(Transform::rotate(std::f64::consts::FRAC_PI_2).about(pair.at));
        assert_eq!((turned.turn, turned.at), (90.0, pair.at));
        let [left, right] = turned.placed();
        assert!(
            near(left.at, pt(3.0, -13.0)) && near(right.at, pt(3.0, 9.0)),
            "{left:?}"
        );
        // Turned over left to right: each eye the mirror image of itself,
        // where the other was (its left and right being its own frame's);
        // looking aside, they look the other way.
        let looking = pair.with_settings(
            EyeSide::Right,
            &Eye {
                look: pt(0.6, 0.0),
                ..pair.settings(EyeSide::Right)
            },
        );
        let over = looking.transformed(Transform::scale(-1.0, 1.0).about(pair.at));
        assert!(over.flip && !over.flop);
        let ([left, right], [was_left, was_right]) = (over.placed(), looking.placed());
        assert!(near(left.at, pt(6.0 - was_left.at.x, was_left.at.y)));
        assert!(near(right.at, pt(6.0 - was_right.at.x, was_right.at.y)));
        assert!(!left.flip && right.flip);
        assert!(left.at.x > right.at.x);
        for eye in [&left, &right] {
            assert!(eye.gaze().unwrap().x < eye.at.x - 0.5, "{eye:?}");
        }
        // Moved and turned back, it's the pair it was.
        let back = turned.transformed(Transform::rotate(-std::f64::consts::FRAC_PI_2).about(pair.at));
        assert_eq!(back.turn, 0.0);
        assert!(near(back.placed()[0].at, pair.placed()[0].at));
    }

    #[test]
    fn a_pair_is_made_of_an_eye_and_is_that_eye_again_made_one() {
        for eye in [
            cartoon(),
            Eye {
                turn: 25.0,
                look: pt(0.4, -0.2),
                ..cartoon()
            },
            EyePreset::TabbyCat.eye(pt(-4.0, 7.0)),
        ] {
            let pair = EyePair::of(&eye);
            assert_eq!(pair.single(), eye, "{:?}", eye.style);
            // Its right eye is the eye as it was, beside where it was.
            let right = &pair.placed()[1];
            assert_eq!(
                Eye {
                    at: eye.at,
                    ..right.clone()
                },
                eye
            );
        }
        // An eye turned over, a left one: the pair turned over, its right
        // eye (in its own frame) the eye as it was, on the cloth's left,
        // and the other beside it at the right.
        let left_eye = Eye {
            flip: true,
            ..cartoon()
        };
        let pair = EyePair::of(&left_eye);
        assert!(pair.flip && !pair.eye.flip);
        let [left, right] = pair.placed();
        assert_eq!(
            Eye {
                at: left_eye.at,
                ..right.clone()
            },
            left_eye
        );
        assert!(!left.flip && left.at.x > right.at.x);
        assert_eq!(pair.single(), left_eye);
    }

    #[test]
    fn a_pairs_eyes_are_set_alike_while_linked_and_each_by_itself_when_not() {
        use crate::model::{Color, Strand};
        let pair = EyePair::of(&cartoon());
        let red = Strand::of(Color::rgb(200, 0, 0));
        let blue = Strand::of(Color::rgb(0, 0, 200));
        // Linked: either eye set, both are.
        for side in EyeSide::BOTH {
            let set = pair.with_settings(
                side,
                &Eye {
                    iris_thread: red.clone(),
                    ..pair.settings(side)
                },
            );
            assert!(set.placed().iter().all(|eye| eye.iris_thread == red), "{side:?}");
        }
        // Set apart: as they were, and then each by itself.
        let apart = pair.with_linked(false);
        assert!(!apart.linked && apart.left.is_some());
        assert_eq!(apart.made(), pair.made());
        let left_set = apart.with_settings(
            EyeSide::Left,
            &Eye {
                iris_thread: blue.clone(),
                pupil_size: 0.3,
                ..apart.settings(EyeSide::Left)
            },
        );
        let [left, right] = left_set.placed();
        assert_eq!((left.iris_thread.clone(), left.pupil_size), (blue.clone(), 0.3));
        assert_eq!(
            (right.iris_thread.clone(), right.pupil_size),
            (pair.eye.iris_thread.clone(), 0.55)
        );
        // Where it looks and where the light is, shared still: set of the
        // left, they're the right's too.
        let looking = left_set.with_settings(
            EyeSide::Left,
            &Eye {
                look: pt(-0.5, 0.2),
                light: 100.0,
                ..left_set.settings(EyeSide::Left)
            },
        );
        let [left, right] = looking.placed();
        let (one, other) = (left.gaze().unwrap() - left.at, right.gaze().unwrap() - right.at);
        assert!(near(one, other) && one.x > 0.5, "{one:?} {other:?}");
        assert_eq!((left.light, right.light), (100.0, 100.0));
        // A pupil the right's size, set of the right: the left's is its own.
        let right_set = looking.with_settings(
            EyeSide::Right,
            &Eye {
                pupil_size: 0.7,
                ..looking.settings(EyeSide::Right)
            },
        );
        assert_eq!(right_set.placed().map(|eye| eye.pupil_size), [0.3, 0.7]);
        // Linked again, the left is the right's again.
        let again = right_set.with_linked(true);
        assert_eq!(again.left, None);
        let [left, right] = again.placed();
        assert_eq!((left.pupil_size, right.pupil_size), (0.7, 0.7));
        assert_eq!(left.iris_thread, right.iris_thread);
    }

    #[test]
    fn a_pairs_gaze_taken_on_either_eye_takes_both_the_same_way() {
        let pair = EyePair {
            separation: 16.0,
            ..EyePair::of(&Eye::in_box(EyeStyle::Cartoon, pt(0.0, 0.0), 20.0, 24.0))
        };
        let way = pt(1.5, 1.0);
        for side in EyeSide::BOTH {
            let at = side.of(&pair.placed()).at;
            let looking = pair.looking_at(side, at + way);
            let [left, right] = looking.placed();
            assert!(
                near(side.of(&[left.clone(), right.clone()]).gaze().unwrap(), at + way),
                "{side:?}"
            );
            for eye in [&left, &right] {
                assert!(near(eye.gaze().unwrap() - eye.at, way), "{side:?}: {eye:?}");
            }
            // (Toward one far off: as far as each can look, the same way.)
            let far = pair.looking_at(side, at + way * 100.0);
            let [left, right] = far.placed();
            let (one, other) = (left.gaze().unwrap() - left.at, right.gaze().unwrap() - right.at);
            assert!(near(one, other) && (one.y / one.x - 2.0 / 3.0).abs() < 1e-6, "{one:?}");
        }
        // Not shared: the other eye looks the mirrored way.
        let own = EyePair {
            shared_gaze: false,
            ..pair.clone()
        };
        let at = own.placed()[1].at;
        let [left, right] = own.looking_at(EyeSide::Right, at + way).placed();
        assert!(near(right.gaze().unwrap() - right.at, way));
        assert!(near(left.gaze().unwrap() - left.at, pt(-way.x, way.y)));
        // Closed eyes look nowhere: nothing changes.
        let asleep = EyePair::of(&Eye::of(EyeStyle::Sleeping));
        assert_eq!(asleep.looking_at(EyeSide::Left, pt(40.0, 40.0)), asleep);
        assert!(asleep.placed().iter().all(|eye| eye.gaze().is_none()));
    }

    #[test]
    fn either_eye_of_a_pair_set_as_it_is_leaves_the_pair_as_it_was() {
        // (As an agent gives back what it read of an eye of it: where it
        // looks and its light, which the other eye has from it, aren't
        // brought there and back again, a hair otherwise.)
        let turned = EyePair {
            separation: 13.0,
            turn: 15.0,
            ..EyePair::of(&Eye::in_box(EyeStyle::Cartoon, pt(0.0, 5.0), 15.0, 20.0))
        };
        let looks = [pt(0.6, 0.0), pt(-0.37, 0.21), pt(0.123456789, -0.9)];
        for (look, light) in looks.into_iter().zip([135.0, 101.3, 47.77]) {
            for (mirror, shared_gaze, shared_light, linked) in
                (0..16).map(|n| (n & 1 == 0, n & 2 == 0, n & 4 == 0, n & 8 == 0))
            {
                let flags = EyePair {
                    mirror,
                    shared_gaze,
                    shared_light,
                    ..turned.clone()
                };
                let set = Eye {
                    turn: 5.0,
                    look,
                    light,
                    ..flags.settings(EyeSide::Right)
                };
                let mut pair = flags.with_settings(EyeSide::Right, &set).with_linked(linked);
                if !linked {
                    // (Its left set by itself: looking and lit otherwise.)
                    let own = Eye {
                        look: pt(0.2, 0.3),
                        light: 60.0,
                        pupil_size: 0.3,
                        ..pair.settings(EyeSide::Left)
                    };
                    pair = pair.with_settings(EyeSide::Left, &own);
                }
                for side in EyeSide::BOTH {
                    let again = pair.with_settings(side, &pair.settings(side));
                    let said = format!("{look:?} {light} {mirror} {shared_gaze} {shared_light} {linked} {side:?}");
                    assert_eq!(again, pair, "{said}");
                }
            }
        }
    }

    /// A pair's parts sewn as a design, with nothing to tell of; the same
    /// to the last stitch made twice. How many threads it's sewn in.
    fn sews_cleanly(pair: &EyePair, said: &str) -> usize {
        let design = |pair: &EyePair| {
            let mut design = Design::new("pair");
            // (In a hoop it fits, as large as a machine's largest.)
            (design.hoop.width, design.hoop.height) = (400.0, 400.0);
            let group = design.add_smart(SmartKind::EyePair(pair.clone()), "Eyes", Default::default());
            assert!(group.is_some(), "{said}");
            design
        };
        let made = design(pair);
        let sewn = plan::plan(&made);
        assert!(sewn.notes.is_empty(), "{said}: {:?}", sewn.notes);
        let issues = checks::check(&made, &sewn);
        assert!(issues.is_empty(), "{said}: {issues:?}");
        assert_eq!(plan::plan(&design(pair)), sewn, "{said}");
        sewn.blocks.len()
    }

    #[test]
    fn each_eye_of_a_pair_sews_cleanly_in_every_style_and_preset_and_the_pair_in_as_few_threads() {
        for style in EyeStyle::ALL {
            for times in [0.5, 1.0, 2.2] {
                let eye = Eye::of(style).transformed(Transform::scale(times, times));
                let pair = EyePair::of(&eye);
                let threads = sews_cleanly(&pair, &format!("{style:?} {times}"));
                // Sewn part by part, the left eye's then the right's: in as
                // many threads as one eye is, not twice as many.
                let mut one = Design::new("one");
                (one.hoop.width, one.hoop.height) = (400.0, 400.0);
                one.add_smart(SmartKind::Eye(eye.clone()), "Eye", Default::default());
                assert_eq!(threads, plan::plan(&one).blocks.len(), "{style:?} {times}");
            }
        }
        for preset in EyePreset::ALL {
            let pair = EyePair::of(&preset.eye(pt(1.0, 2.0)));
            sews_cleanly(&pair, &format!("{preset:?}"));
            // Turned, looking aside and set apart, each eye otherwise.
            let set = pair.with_linked(false);
            let set = set.with_settings(
                EyeSide::Left,
                &Eye {
                    look: pt(0.5, 0.3),
                    ..set.settings(EyeSide::Left)
                },
            );
            sews_cleanly(&EyePair { turn: 20.0, ..set }, &format!("{preset:?} turned"));
        }
    }

    #[test]
    fn a_pair_is_made_alike_a_hair_larger_or_smaller() {
        // Nothing it decides tips on the last figure of a length: each
        // style's pair made a part in 1e12 larger and smaller has the same
        // parts, each sewn the same way, where it was. (At sizes clear of
        // the edges between an eye's levels of detail, 4, 8, 12 and 18 mm
        // the smaller way, where one eye too is made with more or less.)
        for style in EyeStyle::ALL {
            for times in [0.45, 1.0, 1.7, 3.1] {
                let pair = EyePair::of(&Eye::of(style).transformed(Transform::scale(times, times)));
                let made = |pair: &EyePair| SmartKind::EyePair(pair.clone()).made();
                let was = made(&pair);
                for hair in [1.0 + 1e-12, 1.0 - 1e-12] {
                    let now = made(&pair.transformed(Transform::scale(hair, hair).about(pair.at)));
                    assert_eq!(now.len(), was.len(), "{style:?} {times}");
                    for ((key, one), (other_key, other)) in now.iter().zip(&was) {
                        assert_eq!(key, other_key, "{style:?} {times}");
                        assert_eq!(one.stitch.kind(), other.stitch.kind(), "{style:?} {times} {key}");
                        let (a, b) = (bounds(one), bounds(other));
                        // (To 0.01 mm: one eye by itself, made a hair
                        // otherwise, has a Realistic's limbus at 1.7 times
                        // reach 0.007 mm further and a Cat's slit at 0.45
                        // times 0.004 mm longer, its own as it was.)
                        let close = |a: Point, b: Point| a.distance(b) < 0.01;
                        assert!(
                            close(a.min, b.min) && close(a.max, b.max),
                            "{style:?} {times} {key} {a:?} {b:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_pair_is_kept_as_its_set_and_read_with_whats_missing_as_it_comes() {
        let pair = EyePair {
            separation: 7.5,
            turn: -12.0,
            shared_light: false,
            ..EyePair::of(&cartoon())
        }
        .with_linked(false);
        let kept = serde_json::to_string(&SmartKind::EyePair(pair.clone())).unwrap();
        assert!(kept.starts_with(r#"{"eye_pair":"#), "{kept}");
        for said in [r#""separation":7.5"#, r#""linked":false"#, r#""left":{"#] {
            assert!(kept.contains(said), "{said} in {kept}");
        }
        assert_eq!(
            serde_json::from_str::<SmartKind>(&kept).unwrap(),
            SmartKind::EyePair(pair)
        );
        // A pair with only some of it said: the rest as a pair comes.
        let bare: EyePair = serde_json::from_str(r#"{"at":[1.0,2.0],"separation":9.0}"#).unwrap();
        assert_eq!((bare.at, bare.separation, bare.turn), (pt(1.0, 2.0), 9.0, 0.0));
        assert!(bare.mirror && bare.linked && bare.shared_gaze && bare.shared_light);
        assert_eq!(
            bare.eye,
            Eye {
                at: Point::ZERO,
                ..Eye::default()
            }
        );
    }

    // What 0.3.17 brought to an eye, on a pair: the new pupils, the
    // iris's patterns and inner ring, expressions, an eyebrow and the
    // lid's shading (items 80 to 85 with item 9).

    /// An eye of `style` `across` the smaller way with all 0.3.17
    /// brought to one set: its pupil, its iris's pattern and inner ring,
    /// an expression as strongly as it goes, an eyebrow and the lid's
    /// shading.
    fn dressed(style: EyeStyle, across: f64, pupil: PupilShape, pattern: IrisPattern, expression: Expression) -> Eye {
        let eye = Eye::of(style);
        let times = across / eye.width.min(eye.height);
        let mut eye = (eye.transformed(Transform::scale(times, times)))
            .with_pupil_shape(pupil)
            .with_iris_pattern(pattern);
        eye.inner_ring = true;
        (eye.expression, eye.expression_intensity) = (Some(expression), Some(1.0));
        let mut brow = eye.eyebrow_sewn();
        brow.on = true;
        eye.eyebrow = Some(brow);
        eye.lid_shading = true;
        eye
    }

    fn all_dressed() -> Vec<(String, Eye)> {
        [
            (
                EyeStyle::Realistic,
                PupilShape::Round,
                IrisPattern::NaturalFibres,
                Expression::Angry,
            ),
            (
                EyeStyle::Cartoon,
                PupilShape::HorizontalSlit,
                IrisPattern::Spiral,
                Expression::Sad,
            ),
            (
                EyeStyle::Anime,
                PupilShape::RoundedRectangle,
                IrisPattern::TwoTone,
                Expression::Curious,
            ),
            (
                EyeStyle::Cartoon,
                PupilShape::Round,
                IrisPattern::Radial,
                Expression::Happy,
            ),
        ]
        .into_iter()
        .map(|(style, pupil, pattern, expression)| {
            let said = format!("{style:?} {pupil:?} {pattern:?} {expression:?}");
            (said, dressed(style, 20.0, pupil, pattern, expression))
        })
        .collect()
    }

    /// A part's bounds turned over about a pair's middle, left to right.
    fn over(rect: Rect, middle: f64) -> Rect {
        Rect::new(
            pt(2.0 * middle - rect.max.x, rect.min.y),
            pt(2.0 * middle - rect.min.x, rect.max.y),
        )
    }

    #[test]
    fn a_mirrored_pair_has_all_0_3_17_brought_on_both_eyes_the_left_turned_over_and_lit_alike() {
        for (said, eye) in all_dressed() {
            let pair = EyePair::of(&eye);
            let [left, right] = pair.placed();
            let [made_left, made_right] = pair.made();
            assert_eq!(made_left.keys(), made_right.keys(), "{said}");
            // Each has what it was set to have.
            for part in [
                EyePart::Pupil,
                EyePart::Fibers,
                EyePart::InnerRing,
                EyePart::Eyebrow,
                EyePart::LidShading,
            ] {
                assert!(
                    made_right.part(part).is_some(),
                    "{said}: {part:?} {:?}",
                    made_right.left_out
                );
            }
            for (side, eye) in [("left", &left), ("right", &right)] {
                let expressed = (eye.expression, eye.expression_intensity, eye.eyebrow.clone());
                assert_eq!(
                    expressed,
                    (right.expression, Some(1.0), right.eyebrow.clone()),
                    "{said} {side}"
                );
                assert_eq!(
                    (
                        eye.pupil_shape_sewn(),
                        eye.iris_pattern_sewn(),
                        eye.inner_ring,
                        eye.lid_shading
                    ),
                    (right.pupil_shape_sewn(), right.iris_pattern_sewn(), true, true),
                    "{said} {side}"
                );
            }
            // Turned over where it's the eye's own: its white, its lines,
            // its eyebrow and the shading under its lid, each the other's
            // mirror image about the pair's middle; a slit or a bar too,
            // which no light cuts.
            let mut mirrored = vec![
                EyePart::Sclera,
                EyePart::Outline,
                EyePart::Eyebrow,
                EyePart::LidShading,
                EyePart::Lashes,
                EyePart::LowerLashes,
                EyePart::LowerLid,
                EyePart::Crease,
            ];
            if right.pupil_shape_sewn() != PupilShape::Round {
                mirrored.push(EyePart::Pupil);
            }
            for part in mirrored {
                let (Some(one), Some(other)) = (made_left.part(part), made_right.part(part)) else {
                    continue;
                };
                let (one, other) = (bounds(one), over(bounds(other), pair.at.x));
                assert!(
                    near(one.min, other.min) && near(one.max, other.max),
                    "{said}: {part:?} {one:?} {other:?}"
                );
            }
            // The light the page's: each eye's highlights on the same side
            // of it, where they are on the other to a hair. (Where an
            // expression moves one lid more at its outer corner than its
            // inner, a light near it is kept inside the opening, and that
            // corner is on the light's side of one eye and not the other:
            // a sad cartoon's light comes 0.003 mm otherwise.)
            for part in [EyePart::Highlight, EyePart::Highlight2] {
                if made_right.part(part).is_none() {
                    continue;
                }
                let (one, other) = (off(&left, &made_left, part), off(&right, &made_right, part));
                let alike = one.x.signum() == other.x.signum() && one.y.signum() == other.y.signum();
                assert!(
                    alike && one.distance(other) < 0.05,
                    "{said}: {part:?} {one:?} {other:?}"
                );
                if right.expression == Some(Expression::Happy) {
                    assert!(near(one, other), "{said}: {part:?} {one:?} {other:?}");
                }
            }
            // Sewn, nothing to tell of, in as many threads as one eye.
            let threads = sews_cleanly(&pair, &said);
            let mut one = Design::new("one");
            (one.hoop.width, one.hoop.height) = (400.0, 400.0);
            one.add_smart(SmartKind::Eye(eye.clone()), "Eye", Default::default());
            assert_eq!(threads, plan::plan(&one).blocks.len(), "{said}");
        }
    }

    /// The heights of an eye's eyebrow at its end nearer a place across
    /// and at its end farther from it (down, larger).
    fn brow_ends(made: &crate::model::EyeMade, toward: f64) -> (f64, f64) {
        let brow = made.part(EyePart::Eyebrow).expect("an eyebrow");
        let points: Vec<Point> = (brow.path.subpaths.iter()).flat_map(|sub| sub.flatten(0.01)).collect();
        let by = |p: &&Point| (p.x - toward).abs();
        let near = points.iter().min_by(|a, b| by(a).total_cmp(&by(b))).unwrap();
        let far = points.iter().max_by(|a, b| by(a).total_cmp(&by(b))).unwrap();
        (near.y, far.y)
    }

    #[test]
    fn an_expression_reads_the_same_on_both_eyes_of_a_pair_never_crossed() {
        // Angry: on both eyes the brow comes down toward the pair's
        // middle, between the eyes; sad, it goes up toward it.
        for (expression, down_inside) in [(Expression::Angry, true), (Expression::Sad, false)] {
            let eye = dressed(
                EyeStyle::Cartoon,
                20.0,
                PupilShape::Round,
                IrisPattern::Solid,
                expression,
            );
            let pair = EyePair::of(&eye);
            let made = pair.made();
            for (side, made) in EyeSide::BOTH.iter().zip(&made) {
                let (inner, outer) = brow_ends(made, pair.at.x);
                assert_eq!(inner > outer, down_inside, "{expression:?} {side:?}: {inner} {outer}");
            }
        }
        // Happy: both lower lids pushed up, alike.
        let of = |expression: Expression| {
            let eye = dressed(
                EyeStyle::Cartoon,
                20.0,
                PupilShape::Round,
                IrisPattern::Solid,
                expression,
            );
            EyePair::of(&eye).placed()
        };
        let lowest = |eye: &Eye| eye.opening().tight_bounds().max.y;
        let (was, now) = (of(Expression::Neutral), of(Expression::Happy));
        let raised = [lowest(&was[0]) - lowest(&now[0]), lowest(&was[1]) - lowest(&now[1])];
        assert!(raised[0] > 0.5 && (raised[0] - raised[1]).abs() < 1e-6, "{raised:?}");
    }

    #[test]
    fn a_pair_unlinked_keeps_all_0_3_17_brought_on_both_eyes() {
        for (said, eye) in all_dressed() {
            let mut d = Design::new("eyes");
            (d.hoop.width, d.hoop.height) = (400.0, 400.0);
            let pair = EyePair::of(&eye);
            let group = (d.add_smart(SmartKind::EyePair(pair.clone()), "Eyes", Default::default())).unwrap();
            let right = d.unlink_pair(group, ["Eye 2", "Eye 3"]).expect("unlinked");
            let [left_eye, right_eye] = pair.placed();
            for (group, was) in [(group, &left_eye), (right, &right_eye)] {
                let now = (d.smart(group).and_then(|smart| smart.of.eye()))
                    .expect("an eye")
                    .clone();
                assert_eq!(now, *was, "{said}");
                assert_eq!(
                    (now.expression, now.eyebrow.clone(), now.lid_shading, now.inner_ring),
                    (eye.expression, eye.eyebrow.clone(), true, true),
                    "{said}"
                );
                assert_eq!(
                    (now.pupil_shape_sewn(), now.iris_pattern_sewn()),
                    (eye.pupil_shape_sewn(), eye.iris_pattern_sewn()),
                    "{said}"
                );
                for part in [
                    EyePart::Eyebrow,
                    EyePart::LidShading,
                    EyePart::InnerRing,
                    EyePart::Fibers,
                ] {
                    assert!(now.made().part(part).is_some(), "{said}: {part:?}");
                }
            }
        }
    }

    #[test]
    fn an_eye_set_as_one_kept_with_all_0_3_17_brought_has_it_all() {
        // A preset of one's own is an eye as it was set: put on another
        // eye, all of it comes with it.
        for (said, kept) in all_dressed() {
            let kept = Eye {
                texture_amount: Some(0.6),
                fibre_spacing: Some(1.5),
                spiral_turn: Some(-20.0),
                limbus_width: Some(0.8),
                lid_shade_thread: Some(Strand::of(crate::model::Color::rgb(0x40, 0x20, 0x10))),
                ..kept
            };
            let there = Eye::in_box(EyeStyle::Cute, pt(-30.0, 12.0), 9.0, 7.0);
            let set = there.set_as(&kept);
            assert_eq!(
                Eye {
                    at: kept.at,
                    width: kept.width,
                    height: kept.height,
                    ..set.clone()
                },
                kept.sound(),
                "{said}"
            );
            // In a pair, both eyes have it.
            let pair = EyePair::of(&there).with_settings(EyeSide::Right, &set);
            for eye in pair.placed() {
                assert_eq!(
                    (eye.expression, eye.eyebrow, eye.lid_shade_thread, eye.limbus_width),
                    (
                        kept.expression,
                        kept.eyebrow.clone(),
                        kept.lid_shade_thread.clone(),
                        Some(0.8)
                    ),
                    "{said}"
                );
            }
        }
    }
}
