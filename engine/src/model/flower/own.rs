//! A petal set by itself (since 0.3.17, the user's item 12): one petal
//! longer or shorter than the rest, wider or narrower, turned about its
//! root, of another shape or in a thread of its own, the flower still a
//! flower made from how it's set.
//!
//! What's set is kept by the petal's ring and its number in it, counted
//! from the first, straight up, the way a clock's hands go: the key its
//! part has ("petal-3", "inner-petal-3"), so it's the same petal however
//! the flower is resized, turned or set otherwise. Its length and width
//! are shares of what the flower gives it, so they go with it. A petal set
//! by itself that isn't made, there being fewer petals or the flower too
//! small for it, is kept as it's set and made so again when it's there;
//! the flower says it isn't made ([`super::FlowerLeft::PetalSet`]). A
//! style or a preset sets every petal alike again.

use serde::{Deserialize, Serialize};

use super::{Flower, FlowerPart, PETALS, PetalProfile, RINGS, Strand};

/// What a petal's length and width are set between by themselves, as
/// shares of what the flower gives it, and how far it's turned about its
/// root, degrees.
pub const OWN_LENGTHS: (f64, f64) = (0.3, 1.6);
pub const OWN_WIDTHS: (f64, f64) = (0.3, 2.5);
pub const OWN_TURNS: (f64, f64) = (-45.0, 45.0);
/// How deep a petal made notched by itself is notched, of a flower whose
/// petals aren't, as a share of its length (as the panel gives it).
pub(super) const OWN_NOTCH: f64 = 0.16;

/// What a petal is set as by itself: each, where it's given, in place of
/// what the flower gives every petal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PetalOverride {
    /// Its ring, from the outer one, 1; and its number in it, from 1.
    #[serde(default = "first", skip_serializing_if = "is_first")]
    pub ring: u32,
    pub petal: u32,
    /// How long it is, as a share of the length the flower gives it,
    /// from its root out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// How wide, as a share of the width the flower gives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    /// How far it's turned about its root, degrees, the way a clock's
    /// hands go.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<PetalProfile>,
    /// Its thread: sewn after the others of its ring, so the thread isn't
    /// changed back and forth, and over those beside it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<Strand>,
}

fn first() -> u32 {
    1
}

fn is_first(ring: &u32) -> bool {
    *ring == 1
}

impl PetalOverride {
    /// Nothing set yet, of the petal of a ring.
    pub fn of(ring: u32, petal: u32) -> PetalOverride {
        PetalOverride {
            ring,
            petal,
            length: None,
            width: None,
            turn: None,
            profile: None,
            thread: None,
        }
    }

    /// Whether nothing of it is set: it's as every petal is.
    pub fn is_empty(&self) -> bool {
        self.length.is_none()
            && self.width.is_none()
            && self.turn.is_none()
            && self.profile.is_none()
            && self.thread.is_none()
    }

    /// It within what it can be: what's no number, as the flower has it.
    fn sound(&self) -> PetalOverride {
        let within = |value: Option<f64>, (least, most): (f64, f64)| {
            value
                .filter(|value| value.is_finite())
                .map(|value| value.clamp(least, most))
        };
        PetalOverride {
            ring: self.ring.clamp(RINGS.0, RINGS.1),
            length: within(self.length, OWN_LENGTHS),
            width: within(self.width, OWN_WIDTHS),
            turn: within(self.turn, OWN_TURNS),
            ..self.clone()
        }
    }
}

/// The key of a petal's part, by its ring and number: "petal-3", and
/// further in "inner-petal-3" and "innermost-petal-3".
pub fn petal_key(ring: u32, petal: u32) -> String {
    let part = match ring {
        0 | 1 => FlowerPart::Petal,
        2 => FlowerPart::InnerPetal,
        _ => FlowerPart::InnermostPetal,
    };
    part.nth(petal as usize)
}

/// The ring and number of a petal's part, by its key.
pub fn petal_of(key: &str) -> Option<(u32, u32)> {
    match FlowerPart::of(key)? {
        (FlowerPart::Petal, Some(nth)) => Some((1, nth)),
        (FlowerPart::InnerPetal, Some(nth)) => Some((2, nth)),
        (FlowerPart::InnermostPetal, Some(nth)) => Some((3, nth)),
        _ => None,
    }
}

/// Petals set by themselves within what they can be, by their ring and
/// number, one of each (the last given), and none with nothing set.
pub(super) fn sound(set: &[PetalOverride]) -> Vec<PetalOverride> {
    let mut kept: Vec<PetalOverride> = Vec::new();
    for own in set.iter().map(PetalOverride::sound) {
        if own.petal == 0 || own.petal > PETALS.1 {
            continue;
        }
        kept.retain(|was| (was.ring, was.petal) != (own.ring, own.petal));
        if !own.is_empty() {
            kept.push(own);
        }
    }
    kept.sort_by_key(|own| (own.ring, own.petal));
    kept
}

impl Flower {
    /// What a petal of a ring is set as by itself, where it is.
    pub fn petal_set(&self, ring: u32, petal: u32) -> Option<&PetalOverride> {
        (self.petal_overrides.iter()).find(|own| (own.ring, own.petal) == (ring, petal))
    }

    pub(super) fn own(&self, ring: u32, petal: u32) -> Option<&PetalOverride> {
        self.petal_set(ring, petal)
    }

    /// The flower with a petal set as `set` says (its ring and number
    /// say which), in place of what it was set as by itself; all else as
    /// it is. What's set as every petal of its ring is (its whole length
    /// and width, no turn, the flower's shape, the ring's thread) isn't
    /// its own; set to nothing of its own, it's as the rest are.
    pub fn with_petal(&self, set: PetalOverride) -> Flower {
        let ringed = match set.ring {
            1 => self.petal_thread.color,
            _ => self.inner_strand().color,
        };
        let set = PetalOverride {
            length: set.length.filter(|long| *long != 1.0),
            width: set.width.filter(|wide| *wide != 1.0),
            turn: set.turn.filter(|turn| *turn != 0.0),
            profile: set.profile.filter(|profile| *profile != self.profile),
            thread: set.thread.filter(|thread| thread.color != ringed),
            ..set
        };
        let mut flower = self.clone();
        let mut overrides = self.petal_overrides.clone();
        overrides.push(set);
        flower.petal_overrides = sound(&overrides);
        flower
    }

    /// The flower with a petal as every petal is: Reset Petal.
    pub fn without_petal(&self, ring: u32, petal: u32) -> Flower {
        self.with_petal(PetalOverride::of(ring, petal))
    }
}
