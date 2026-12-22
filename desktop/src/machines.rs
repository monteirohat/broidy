//! The machines a design can be made for, as the app has them: the
//! engine's list, and the person's own, made and changed in Settings
//! and kept with the app's settings.
//!
//! A machine of the person's own is a name for a hoop, a shortest
//! stitch and a file to write: a design made for it keeps the hoop and
//! the stitch itself, so it opens the same on a computer that hasn't
//! got the machine, where it's a design for any machine.

use crate::document::HOOP_SIDES;
use broidy_engine::formats::Format;
use broidy_engine::machines::{self, Machine};
use broidy_engine::model::{Design, Hoop};
use serde::{Deserialize, Serialize};

/// How long a machine's name is, at most, and how many hoops it has.
pub const NAME_LONG: usize = 60;
pub const HOOPS_MOST: usize = 12;
/// The shortest stitches a machine can be said to ask for, mm.
pub const LEAST_STITCH: std::ops::RangeInclusive<f64> = 0.1..=2.0;

/// A machine of the person's own, as it's kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnMachine {
    /// What it goes by in a design's file: `own-` and then lowercase
    /// letters, digits and dashes; no two alike.
    pub id: String,
    pub name: String,
    /// Its hoops' sewing fields, across and down, mm: never none, the
    /// one a design for it starts in first.
    pub hoops: Vec<[f64; 2]>,
    /// The file it reads, by its extension. None: it isn't said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// The shortest stitch it sews, mm, where it asks for one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_stitch: Option<f64>,
}

/// A side of a hoop, no shorter or longer than one can be.
fn side(mm: f64) -> f64 {
    let mm = if mm.is_finite() { mm } else { *HOOP_SIDES.start() };
    mm.clamp(*HOOP_SIDES.start(), *HOOP_SIDES.end())
}

/// What a machine called `name` goes by, unlike any of `taken`: its
/// letters and digits in lowercase, the rest dashes.
fn id_for(name: &str, taken: &[OwnMachine]) -> String {
    let mut slug = String::new();
    for letter in name.to_lowercase().chars() {
        if letter.is_ascii_alphanumeric() {
            slug.push(letter);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    let slug = if slug.is_empty() { "machine" } else { slug };
    let is_taken = |id: &str| taken.iter().any(|other| other.id == id) || machines::find(id).is_some();
    let first = format!("own-{slug}");
    if !is_taken(&first) {
        return first;
    }
    (2..)
        .map(|n| format!("own-{slug}-{n}"))
        .find(|id| !is_taken(id))
        .unwrap_or(first)
}

/// A name unlike any of the others': the name, or the name with the
/// first number after it that makes it so ("My Machine 2").
fn name_for(name: &str, taken: &[OwnMachine]) -> String {
    let is_taken = |name: &str| taken.iter().any(|other| other.name == name);
    if !is_taken(name) {
        return name.to_string();
    }
    (2..)
        .map(|n| format!("{name} {n}"))
        .find(|name| !is_taken(name))
        .unwrap_or_else(|| name.to_string())
}

impl OwnMachine {
    /// A new machine called `name` (or that with a number, where
    /// there's one so called among `others`), with one hoop, writing
    /// the file nearly every machine reads.
    pub fn new(name: &str, hoop: Hoop, others: &[OwnMachine]) -> OwnMachine {
        let name = name_for(name, others);
        OwnMachine {
            id: id_for(&name, others),
            name,
            hoops: vec![[side(hoop.width), side(hoop.height)]],
            format: Some(Format::Dst.extension().to_string()),
            min_stitch: None,
        }
    }

    /// Another of a machine, the engine's or the person's, to change:
    /// called `name` (or that with a number).
    pub fn copy_of(machine: &Machine, name: &str, others: &[OwnMachine]) -> OwnMachine {
        let name = name_for(name, others);
        OwnMachine {
            id: id_for(&name, others),
            name,
            hoops: (machine.hoops.iter())
                .take(HOOPS_MOST)
                .map(|hoop| [side(hoop.width), side(hoop.height)])
                .collect(),
            format: machine.format.map(|format| format.extension().to_string()),
            min_stitch: machine.min_stitch,
        }
    }

    /// The file it reads, where it's one the engine writes.
    pub fn format(&self) -> Option<Format> {
        let read = self.format.as_deref()?;
        Format::ALL.into_iter().find(|format| format.extension() == read)
    }

    /// It as the engine has a machine, to make a design for: with no
    /// maker. None, of one kept with no hoop that can be read.
    pub fn machine(&self) -> Option<Machine> {
        let hoops: Vec<Hoop> = (self.hoops.iter())
            .filter(|[across, down]| across.is_finite() && down.is_finite() && *across > 0.0 && *down > 0.0)
            .map(|[across, down]| Hoop::new(side(*across), side(*down)))
            .collect();
        (!hoops.is_empty()).then(|| Machine {
            id: self.id.clone(),
            brand: String::new(),
            name: self.name.clone(),
            hoops,
            format: self.format(),
            min_stitch: (self.min_stitch).filter(|least| least.is_finite() && *least > 0.0),
            // (How a file reaches one of the person's own isn't said:
            // it's sent wherever it's found.)
            link: None,
            // (Nor how fast it sews.)
            speed: None,
        })
    }
}

/// The machine that goes by `id`: one of the person's own, or one of
/// the engine's list.
pub fn find(own: &[OwnMachine], id: &str) -> Option<Machine> {
    (own.iter().find(|machine| machine.id == id))
        .and_then(OwnMachine::machine)
        .or_else(|| machines::find(id).cloned())
}

/// The machine a design is made for, if it's one there is here.
pub fn of(own: &[OwnMachine], design: &Design) -> Option<Machine> {
    find(own, design.machine.as_deref()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_machine_of_ones_own_goes_by_a_name_no_other_has() {
        let mut own: Vec<OwnMachine> = Vec::new();
        for (name, across, down) in [
            ("My Machine", 100.0, 100.0),
            ("My Machine", 130.0, 180.0),
            ("Ação & Cia!", 5.0, 5000.0),
            ("???", 100.0, 100.0),
        ] {
            let made = OwnMachine::new(name, Hoop::new(across, down), &own);
            own.push(made);
        }
        let ids: Vec<&str> = own.iter().map(|machine| machine.id.as_str()).collect();
        assert_eq!(
            ids,
            ["own-my-machine", "own-my-machine-2", "own-a-o-cia", "own-machine"]
        );
        assert_eq!(own[1].name, "My Machine 2");
        // (A hoop's sides are no shorter or longer than one can be.)
        assert_eq!(own[2].hoops, [[10.0, 1000.0]]);
        // It's a machine a design can be made for, found by what it
        // goes by, as the engine's are.
        let machine = find(&own, "own-my-machine-2").expect("the machine");
        assert_eq!((machine.name.as_str(), machine.brand.as_str()), ("My Machine 2", ""));
        assert_eq!(machine.hoops, [Hoop::new(130.0, 180.0)]);
        assert_eq!(machine.format, Some(Format::Dst));
        assert_eq!(
            find(&own, "janome-550e").map(|machine| machine.brand),
            Some("Janome".into())
        );
        assert_eq!(find(&own, "own-nothing"), None);
        let mut design = Design::new("for it");
        design.set_machine(Some(&machine));
        assert_eq!(of(&own, &design), Some(machine));
        assert_eq!(design.hoop, Hoop::new(130.0, 180.0));
        // (Where the machine isn't, it's a design for any, as it was set.)
        assert_eq!(of(&[], &design), None);
    }

    #[test]
    fn a_copy_of_a_machine_has_its_hoops_its_file_and_its_shortest_stitch() {
        let listed = machines::find("janome-550e").expect("the machine");
        let copy = OwnMachine::copy_of(listed, "Janome copy", &[]);
        let made = copy.machine().expect("a machine");
        assert_eq!(
            (&made.hoops, made.format, made.min_stitch),
            (&listed.hoops, listed.format, listed.min_stitch)
        );
        assert_eq!(
            (copy.id.as_str(), copy.name.as_str()),
            ("own-janome-copy", "Janome copy")
        );
        // One kept with nothing to read of its hoops is no machine.
        let broken = OwnMachine {
            hoops: vec![[f64::NAN, 10.0]],
            ..copy
        };
        assert_eq!(broken.machine(), None);
    }
}
