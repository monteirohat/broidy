//! The machines a design can be made for: what each has for hoops, and
//! the file it reads.
//!
//! The list is `machines/profiles.json`, kept here whole and as it
//! came, under the Apache License beside it (`LICENSE-APACHE.txt`). Of
//! each entry the engine reads what the machine is and no more: what it
//! goes by, its maker, its name, its hoops' sewing fields (the usual
//! one first), the file it reads, where it asks for one its shortest
//! stitch, and how a file reaches it beyond a USB stick (`link`). What
//! else the file says of a machine isn't read.
//!
//! The machines that list hasn't are in `machines/more.json`, Broidy's
//! own, written the same way: each is with its maker's, and one that
//! goes by what a machine of the list does is left out, the list's
//! standing. One of Broidy's own can stand in the place of a machine
//! the list came to have after it (`replaces`, what that one goes by):
//! the list's isn't shown then, and is found as Broidy's.
//!
//! The machines are given in alphabetical order, whatever order the
//! two files have them in: the makers by their names, and each
//! maker's machines by theirs, whatever the letters' case and the
//! numbers in a name as numbers ([`by_name`]). Neither file is put in
//! order for it: the list stays as it came, and an entry is added to
//! `more.json` wherever in it.
//!
//! A machine is added by adding an entry to `more.json`: `id`
//! (lowercase letters, digits and dashes, no two alike), `brand`,
//! `name`, `hoops` (each `"130x180"`: across and down, mm),
//! `default_hoop` (one of them), `format` (a file extension the engine
//! writes, or none) and optionally `min_stitch_mm` and `link`
//! (`"brother-wlan"`: Brother's Wireless LAN, which the desktop app
//! sends over; `"brother-usb"`: its USB cable, on which it's a drive);
//! `replaces`, where it stands for one of the list's; and `source`,
//! where what's said of it is from.

use crate::formats::Format;
use crate::model::{Design, Hoop};
use serde::Deserialize;
use std::cmp::Ordering;

/// A machine: who makes it, what it's called, the fields it sews (the
/// first is the one a design for it starts in), and the file it reads.
#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    /// What it goes by in a design's file: lowercase letters, digits
    /// and dashes.
    pub id: String,
    pub brand: String,
    pub name: String,
    /// Its hoops' sewing fields, never none: the usual one first.
    pub hoops: Vec<Hoop>,
    /// The file it reads, where that's known and the engine writes it.
    pub format: Option<Format>,
    /// The shortest stitch it sews, mm, where it asks for one of its
    /// own.
    pub min_stitch: Option<f64>,
    /// How a file reaches it, beyond a USB stick carried to it, where
    /// that's known.
    pub link: Option<Link>,
}

/// How a file reaches a machine from the computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    /// Over the network: Brother's Wireless LAN (Baby Lock's too), as
    /// Brother's own Design Database Transfer sends.
    Wireless,
    /// On its USB cable, where it shows as a drive.
    Cable,
}

impl Link {
    /// As the list writes it. What it writes otherwise (a link the
    /// engine knows nothing of) is none.
    fn read(written: &str) -> Option<Link> {
        match written {
            "brother-wlan" => Some(Link::Wireless),
            "brother-usb" => Some(Link::Cable),
            _ => None,
        }
    }
}

/// The list of machines, as it's kept.
const LIST: &str = include_str!("profiles.json");
/// The machines the list hasn't: Broidy's own.
const MORE: &str = include_str!("more.json");

/// The list's file: its machines, and of each what's read.
#[derive(Deserialize)]
struct Kept {
    machines: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    id: String,
    brand: String,
    name: String,
    hoops: Vec<String>,
    default_hoop: String,
    #[serde(default)]
    format: Option<String>,
    #[serde(default)]
    min_stitch_mm: Option<f64>,
    #[serde(default)]
    link: Option<String>,
    /// Of one of Broidy's own: what the machine of the list it stands
    /// in the place of goes by.
    #[serde(default)]
    replaces: Option<String>,
}

/// A hoop written `"130x180"`: across and down, mm.
fn hoop(written: &str) -> Option<Hoop> {
    let (width, height) = written.split_once('x')?;
    let (width, height): (f64, f64) = (width.trim().parse().ok()?, height.trim().parse().ok()?);
    (width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0).then(|| Hoop::new(width, height))
}

/// The list read: an entry with no hoop that can be read is left out.
fn read(list: &str) -> Result<Vec<Machine>, serde_json::Error> {
    Ok(read_own(list)?.into_iter().map(|(machine, _)| machine).collect())
}

/// A list read with what each of its machines stands in the place of,
/// where it says so.
fn read_own(list: &str) -> Result<Vec<Own>, serde_json::Error> {
    let kept: Kept = serde_json::from_str(list)?;
    Ok((kept.machines.into_iter())
        .filter_map(|entry| {
            // The usual hoop first, then the others as they're listed.
            let mut hoops: Vec<Hoop> = hoop(&entry.default_hoop).into_iter().collect();
            for other in entry.hoops.iter().filter_map(|written| hoop(written)) {
                if !hoops.iter().any(|has| same_hoop(*has, other)) {
                    hoops.push(other);
                }
            }
            let replaces = entry.replaces;
            (!hoops.is_empty()).then(|| {
                let machine = Machine {
                    format: (entry.format.as_deref())
                        .and_then(|read| Format::ALL.into_iter().find(|format| format.extension() == read)),
                    min_stitch: entry.min_stitch_mm.filter(|least| least.is_finite() && *least > 0.0),
                    link: entry.link.as_deref().and_then(Link::read),
                    id: entry.id,
                    brand: entry.brand,
                    name: entry.name,
                    hoops,
                };
                (machine, replaces)
            })
        })
        .collect())
}

/// One of Broidy's own machines, and what the machine of the list it
/// stands in the place of goes by, where it stands for one.
type Own = (Machine, Option<String>);

/// What a machine of the list that isn't shown goes by, and what the
/// one of Broidy's own standing in its place does.
type Stands = Vec<(String, String)>;

/// `list` with the machines of `more` it hasn't: each after the last of
/// its maker's (at the end, of a maker the list hasn't), and none that
/// goes by what a machine there already does. One that stands in the
/// place of a machine of the list has that one taken out; which stand
/// for which is given with them.
fn with(mut list: Vec<Machine>, more: Vec<Own>) -> (Vec<Machine>, Stands) {
    let mut stands = Stands::new();
    for (machine, replaces) in more {
        if list.iter().any(|has| has.id == machine.id) {
            continue;
        }
        if let Some(theirs) = replaces
            && let Some(at) = list.iter().position(|has| has.id == theirs)
        {
            list.remove(at);
            stands.push((theirs, machine.id.clone()));
        }
        let after = list.iter().rposition(|has| has.brand == machine.brand);
        list.insert(after.map_or(list.len(), |last| last + 1), machine);
    }
    (list, stands)
}

/// Which of two names comes first in a list a person reads down: as
/// the alphabet has them, whatever their letters' case, and a number in
/// a name as the number it is, so that 90 is before 880 and 535 before
/// 1055. Two that are the same so far as that goes, as they're written.
pub fn by_name(a: &str, b: &str) -> Ordering {
    let letters = |name: &str| -> Vec<char> { name.chars().flat_map(char::to_lowercase).collect() };
    let (one, other) = (letters(a), letters(b));
    // (The digits from a place on, with no noughts before them.)
    let number = |name: &[char], from: usize| -> (Vec<char>, usize) {
        let end = (from..name.len())
            .find(|at| !name[*at].is_ascii_digit())
            .unwrap_or(name.len());
        let first = (from..end).find(|at| name[*at] != '0').unwrap_or(end);
        (name[first..end].to_vec(), end)
    };
    let (mut i, mut j) = (0, 0);
    loop {
        match (one.get(i), other.get(j)) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let ((first, after), (second, past)) = (number(&one, i), number(&other, j));
                let which = first.len().cmp(&second.len()).then_with(|| first.cmp(&second));
                if which != Ordering::Equal {
                    return which;
                }
                (i, j) = (after, past);
            }
            (Some(x), Some(y)) if x != y => return x.cmp(y),
            _ => (i, j) = (i + 1, j + 1),
        }
    }
}

/// Machines in the order they're given in: the makers by their names,
/// and each maker's machines by theirs (see [`by_name`]).
fn in_order(mut machines: Vec<Machine>) -> Vec<Machine> {
    machines.sort_by(|a, b| by_name(&a.brand, &b.brand).then_with(|| by_name(&a.name, &b.name)));
    machines
}

/// The machines there are, and which of the list's Broidy's own stand
/// for.
fn kept() -> &'static (Vec<Machine>, Stands) {
    static ALL: std::sync::OnceLock<(Vec<Machine>, Stands)> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let list = read(LIST).expect("the list of machines is kept as it's read");
        let (machines, stands) = with(
            list,
            read_own(MORE).expect("Broidy's own machines are kept as they're read"),
        );
        (in_order(machines), stands)
    })
}

/// Every machine there is, Broidy's own among them, in alphabetical
/// order: the makers by their names, a maker's together, by theirs.
pub fn all() -> &'static [Machine] {
    &kept().0
}

/// The machine that goes by `id`: of one of the list's that one of
/// Broidy's own stands in the place of, that one.
pub fn find(id: &str) -> Option<&'static Machine> {
    let (machines, stands) = kept();
    let id = (stands.iter())
        .find(|(theirs, _)| theirs == id)
        .map_or(id, |(_, own)| own.as_str());
    machines.iter().find(|machine| machine.id == id)
}

/// The makers, in the order their machines are listed: the alphabet's.
pub fn brands() -> Vec<&'static str> {
    let mut brands: Vec<&str> = Vec::new();
    for machine in all() {
        if !brands.contains(&machine.brand.as_str()) {
            brands.push(&machine.brand);
        }
    }
    brands
}

impl Design {
    /// The machine the design is made for, if it's one there is.
    pub fn machine(&self) -> Option<&'static Machine> {
        self.machine.as_deref().and_then(find)
    }

    /// Makes the design for a machine, or (None) for any. A design
    /// with nothing in it takes the machine's usual hoop; one with
    /// objects keeps its hoop where the machine has one that size, and
    /// takes the usual one otherwise. The shortest stitch is the
    /// machine's, where it asks for one. Nothing sewn is moved.
    pub fn set_machine(&mut self, machine: Option<&Machine>) {
        self.machine = machine.map(|machine| machine.id.clone());
        let Some(machine) = machine else {
            return;
        };
        let has = (machine.hoops.iter()).any(|hoop| same_hoop(*hoop, self.hoop));
        if (self.objects.is_empty() || !has)
            && let Some(usual) = machine.hoops.first()
        {
            self.hoop = *usual;
        }
        if let Some(least) = machine.min_stitch {
            self.settings.min_stitch = least;
        }
    }
}

/// Whether two hoops are one size.
pub fn same_hoop(one: Hoop, other: Hoop) -> bool {
    (one.width - other.width).abs() < 0.005 && (one.height - other.height).abs() < 0.005
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_design_made_for_a_machine_takes_its_hoop() {
        let large = find("janome-550e").unwrap();
        let mut d = Design::new("for a machine");
        d.set_machine(Some(large));
        assert_eq!((d.machine(), d.hoop), (Some(large), Hoop::new(200.0, 360.0)));
        d.set_machine(None);
        assert_eq!((d.machine(), d.hoop), (None, Hoop::new(200.0, 360.0)));
        // One with objects keeps its hoop where the machine has one
        // that size, and takes the machine's usual one otherwise.
        d.add(crate::model::Object::new(
            crate::geom::Path::line(crate::geom::pt(0.0, 0.0), crate::geom::pt(10.0, 0.0)),
            crate::model::Stitch::Run(crate::model::RunStitch::default()),
            crate::model::Color::BLACK,
        ));
        d.hoop = Hoop::new(140.0, 200.0);
        d.set_machine(Some(large));
        assert_eq!(d.hoop, Hoop::new(140.0, 200.0));
        d.set_machine(find("brother-pe800"));
        assert_eq!(d.hoop, Hoop::new(130.0, 180.0));
        // A machine's own shortest stitch becomes the design's.
        let least = d.settings.min_stitch;
        d.set_machine(find("brother-pr"));
        assert_eq!((least, d.settings.min_stitch), (0.3, 0.4));
        // It's kept in the design's file by what it goes by.
        let read = Design::from_json(&d.to_json()).unwrap();
        assert_eq!(read.machine().map(|machine| machine.id.as_str()), Some("brother-pr"));
    }

    #[test]
    fn the_innov_is_750e_is_the_lists_among_brothers_with_the_hoops_it_sews_whole_and_no_cable() {
        let machines = all();
        let found = machines.iter().find(|machine| machine.id == "brother-innov-is-750e");
        let machine = found.expect("the Innov-is 750E");
        assert_eq!(
            (machine.brand.as_str(), machine.name.as_str()),
            ("Brother", "Brother Innov-is 750E")
        );
        assert_eq!(machine.format, Some(Format::Pes));
        // It's the list's own, which came to have it: Broidy's, which
        // was there before it, is gone, and none stands in its place.
        let kept: Kept = serde_json::from_str(LIST).unwrap();
        let more: Kept = serde_json::from_str(MORE).unwrap();
        assert!(kept.machines.iter().any(|entry| entry.id == machine.id));
        assert!(
            (more.machines.iter())
                .all(|own| own.id != machine.id && own.replaces.as_deref() != Some(machine.id.as_str()))
        );
        assert_eq!(find("brother-innov-is-750e"), Some(machine));
        // No cable to a computer: Brother's own manual for its USB
        // port says a USB flash drive is all that goes in it, so a
        // design goes to it on a stick.
        assert_eq!(machine.link, None);
        let sizes: Vec<(f64, f64)> = (machine.hoops.iter()).map(|hoop| (hoop.width, hoop.height)).collect();
        // Its usual hoop first; and not the 130 × 300 frame, which it
        // sews a part at a time, the frame moved between them.
        assert_eq!(sizes, [(130.0, 180.0), (100.0, 100.0), (20.0, 60.0)]);
        // Among Brother's, in its place by name.
        let brothers: Vec<&str> = (machines.iter())
            .filter(|machine| machine.brand == "Brother")
            .map(|machine| machine.name.as_str())
            .collect();
        let at = brothers
            .iter()
            .position(|name| *name == "Brother Innov-is 750E")
            .unwrap();
        assert!(at > 0 && at + 1 < brothers.len(), "{brothers:?}");
    }

    #[test]
    fn every_machine_of_the_list_is_well_formed() {
        let kept: Kept = serde_json::from_str(LIST).unwrap();
        let more: Kept = serde_json::from_str(MORE).unwrap();
        let machines = all();
        // None is left out: every one of the list's is there once, and
        // Broidy's own among them, whatever order they're given in.
        // (But the one of the list that one of Broidy's own stands in
        // the place of.)
        assert_eq!((kept.machines.len(), more.machines.len(), machines.len()), (98, 1, 98));
        let stood_for = |entry: &&Entry| more.machines.iter().any(|own| own.replaces.as_ref() == Some(&entry.id));
        assert_eq!(kept.machines.iter().filter(stood_for).count(), 1);
        let listed: Vec<&Machine> = (machines.iter())
            .filter(|machine| kept.machines.iter().any(|entry| entry.id == machine.id))
            .collect();
        assert_eq!(listed.len(), 97);
        let standing = kept.machines.iter().filter(|entry| !stood_for(entry));
        for entry in standing.clone() {
            assert_eq!(
                listed.iter().filter(|machine| machine.id == entry.id).count(),
                1,
                "{}",
                entry.id
            );
        }
        let entries = standing.chain(&more.machines);
        for entry in entries {
            let machine = find(&entry.id).unwrap_or_else(|| panic!("{} isn't there", entry.id));
            let id = &machine.id;
            assert!(
                !id.is_empty()
                    && id
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{id}"
            );
            assert_eq!(machines.iter().filter(|other| other.id == *id).count(), 1, "{id}");
            // (Nor is one there twice by its name.)
            assert_eq!(
                machines.iter().filter(|other| other.name == machine.name).count(),
                1,
                "{}",
                machine.name
            );
            assert!(
                !machine.brand.trim().is_empty() && !machine.name.trim().is_empty(),
                "{id}"
            );
            // Every hoop is read, each a size a hoop can be, the usual
            // one among them and first.
            assert!(
                !entry.hoops.is_empty() && entry.hoops.contains(&entry.default_hoop),
                "{id}"
            );
            assert_eq!(machine.hoops.len(), entry.hoops.len(), "{id}");
            assert_eq!(Some(machine.hoops[0]), hoop(&entry.default_hoop), "{id}");
            for written in &entry.hoops {
                let read = hoop(written).unwrap_or_else(|| panic!("{id}: {written}"));
                assert!(machine.hoops.contains(&read), "{id}: {written}");
                assert!(
                    (10.0..=1000.0).contains(&read.width) && (10.0..=1000.0).contains(&read.height),
                    "{id}: {written}"
                );
            }
            // A file it's said to read is one the engine writes.
            assert_eq!(entry.format.is_some(), machine.format.is_some(), "{id}");
            assert!(
                machine.min_stitch.is_none_or(|least| (0.05..=2.0).contains(&least)),
                "{id}"
            );
        }
        assert_eq!(find("no-such-machine"), None);
    }

    #[test]
    fn a_machine_of_broidys_own_stands_in_the_place_of_the_lists() {
        // The Innov-is NV880E came to the list after Broidy had its
        // own, which says how a design is sent to it: Broidy's stays,
        // the one NV880E there is, and the list's is found as it.
        let machines = all();
        let named: Vec<&Machine> = (machines.iter())
            .filter(|machine| machine.name == "Brother Innov-is NV880E")
            .collect();
        assert_eq!(named.len(), 1);
        assert_eq!(
            (named[0].id.as_str(), named[0].link, named[0].hoops[0]),
            ("brother-nv880e", Some(Link::Wireless), Hoop::new(160.0, 260.0))
        );
        assert!(machines.iter().all(|machine| machine.id != "brother-innov-is-nv880e"));
        assert_eq!(find("brother-innov-is-nv880e"), Some(named[0]));
        assert_eq!(find("brother-nv880e"), Some(named[0]));
        // The list's own file still has it: it's kept whole.
        let kept: Kept = serde_json::from_str(LIST).unwrap();
        assert!(kept.machines.iter().any(|entry| entry.id == "brother-innov-is-nv880e"));

        // One that stands for a machine the list hasn't is in it as any
        // other of Broidy's own, and stands for nothing.
        let one = |id: &str, brand: &str| Machine {
            id: id.to_string(),
            brand: brand.to_string(),
            name: id.to_string(),
            hoops: vec![Hoop::new(100.0, 100.0)],
            format: None,
            min_stitch: None,
            link: None,
        };
        let list = || vec![one("a-1", "A"), one("a-2", "A"), one("b-1", "B")];
        let (joined, stands) = with(
            list(),
            vec![
                (one("a-own", "A"), Some("a-1".to_string())),
                (one("c-own", "C"), Some("z-9".to_string())),
            ],
        );
        let ids: Vec<&str> = joined.iter().map(|machine| machine.id.as_str()).collect();
        assert_eq!(ids, ["a-2", "a-own", "b-1", "c-own"]);
        assert_eq!(stands, [("a-1".to_string(), "a-own".to_string())]);
        // One left out for going by what a machine of the list does
        // takes nothing out with it.
        let (joined, stands) = with(list(), vec![(one("b-1", "X"), Some("a-1".to_string()))]);
        assert_eq!(joined, list());
        assert!(stands.is_empty());
    }

    #[test]
    fn the_machines_are_in_alphabetical_order_by_maker_and_then_by_name() {
        // The makers, whatever their letters' case.
        assert_eq!(
            brands(),
            [
                "Baby Lock",
                "bernette",
                "BERNINA",
                "Brother",
                "Commercial",
                "Elna",
                "Husqvarna Viking",
                "Janome",
                "JUKI",
                "Melco",
                "Necchi",
                "PFAFF",
                "Ricoma",
                "Singer",
                "Tajima",
                "Toyota",
                "VERITAS",
                "W6 Wertarbeit",
                "ZSK",
            ]
        );
        // A maker's machines by their names, and the numbers in a name
        // as numbers.
        let names = |brand: &str| -> Vec<&'static str> {
            (all().iter())
                .filter(|machine| machine.brand == brand)
                .map(|machine| machine.name.as_str())
                .collect()
        };
        let before = |brand: &str, first: &str, then: &str| {
            let names = names(brand);
            let at = |name: &str| {
                (names.iter().position(|has| *has == name)).unwrap_or_else(|| panic!("{name} isn't there"))
            };
            assert!(at(first) < at(then), "{first} is after {then}: {names:?}");
        };
        assert_eq!(names("Brother")[0], "Brother 4×4 (PE545, SE600 class)");
        assert_eq!(names("Brother").last(), Some(&"Brother Stellaire XJ1"));
        before(
            "Brother",
            "Brother 4×4 with Wi-Fi (SE700)",
            "Brother 5×7 (SE2000, PE900)",
        );
        before("Brother", "Brother Innov-is NQ1700E", "Brother Innov-is NQ3550W");
        before("Brother", "Brother Innov-is NQ3550W", "Brother Innov-is NV880E");
        before("Brother", "Brother Innov-is NV880E", "Brother Innov-is V3 LE");
        before("Brother", "Brother PE535", "Brother PE800");
        before("Brother", "Brother PE800", "Brother PR1055X (10-needle)");
        before("Brother", "Brother SE630", "Brother SE1900");
        before("Janome", "Janome Memory Craft 400E", "Janome Memory Craft 500E");
        before("Janome", "Janome Memory Craft 550E", "Janome Memory Craft 9850");
        before("PFAFF", "PFAFF creative icon", "PFAFF creative icon 2");
        before(
            "PFAFF",
            "PFAFF creative 1.5 / creative ambition 640",
            "PFAFF creative 3.0",
        );
        before(
            "W6 Wertarbeit",
            "W6 Stickeinheit EU7 on N 3300 / N 5000 Pro / N 8000 V2",
            "W6 Stickeinheit EU7 on N 5000 / N 8000 Exklusive",
        );
        assert_eq!(
            (all()[0].name.as_str(), all()[all().len() - 1].name.as_str()),
            ("Baby Lock Alliance", "ZSK Sprint 8")
        );
    }

    #[test]
    fn names_are_put_in_order_by_their_letters_and_their_numbers() {
        use Ordering::{Equal, Greater, Less};
        // Whatever the letters' case, and a number as the number it is.
        assert_eq!(by_name("bernette", "BERNINA"), Less);
        assert_eq!(by_name("JUKI", "Janome"), Greater);
        assert_eq!(by_name("NV90", "NV880E"), Less);
        assert_eq!(by_name("PE535", "PR1055X"), Less);
        assert_eq!(by_name("SE1900", "SE630"), Greater);
        assert_eq!(by_name("creative icon", "creative icon 2"), Less);
        assert_eq!(by_name("Topaz 40", "Topaz 040"), Greater);
        assert_eq!(by_name("PR (6-needle)", "PR1055X"), Less);
        assert_eq!(by_name("W6", "W6"), Equal);
        // (A number too long for any counting is still one.)
        assert_eq!(by_name("a 99999999999999999999999", "a 100000000000000000000000"), Less);
        // Whatever order they come in, the same order out.
        let one = |brand: &str, name: &str| Machine {
            id: name.to_lowercase(),
            brand: brand.to_string(),
            name: name.to_string(),
            hoops: vec![Hoop::new(100.0, 100.0)],
            format: None,
            min_stitch: None,
            link: None,
        };
        let mixed = vec![
            one("Zed", "Zed 2"),
            one("alpha", "alpha 10"),
            one("Alpha", "Alpha 9"),
            one("Zed", "Zed 1"),
        ];
        let names: Vec<String> = in_order(mixed).into_iter().map(|machine| machine.name).collect();
        assert_eq!(names, ["Alpha 9", "alpha 10", "Zed 1", "Zed 2"]);
    }

    #[test]
    fn the_list_has_the_machines_that_came_to_it_since() {
        // Necchi's and VERITAS's, makers it hadn't: each with its usual
        // hoop, and the file it reads where the engine writes one (the
        // Logica NCH01AX takes ZHS, which it doesn't).
        let has = |id: &str| find(id).unwrap_or_else(|| panic!("{id} isn't there"));
        for (id, brand, hoop, format) in [
            ("necchi-nch01ax", "Necchi", (120.0, 180.0), None),
            ("necchi-nch05ax", "Necchi", (120.0, 180.0), Some(Format::Pes)),
            ("necchi-c2000", "Necchi", (160.0, 260.0), Some(Format::Pes)),
            ("veritas-florence", "VERITAS", (120.0, 180.0), Some(Format::Pes)),
            ("veritas-isabelle", "VERITAS", (160.0, 260.0), Some(Format::Pes)),
        ] {
            let machine = has(id);
            assert_eq!(
                (machine.brand.as_str(), machine.hoops[0], machine.format),
                (brand, Hoop::new(hoop.0, hoop.1), format),
                "{id}"
            );
        }
        let makers = brands();
        assert!(makers.contains(&"Necchi") && makers.contains(&"VERITAS"));
    }

    #[test]
    fn broidys_own_machines_are_with_their_makers_in_the_list() {
        // The Innov-is NV880E, Broidy's own: among Brother's, where its
        // name has it, between the Innov-is NQ3550W and the V3 LE.
        let machines = all();
        let at = machines
            .iter()
            .position(|machine| machine.id == "brother-nv880e")
            .unwrap();
        let nv880e = &machines[at];
        assert_eq!(
            (nv880e.brand.as_str(), nv880e.name.as_str()),
            ("Brother", "Brother Innov-is NV880E")
        );
        assert_eq!(
            nv880e.hoops,
            [
                Hoop::new(160.0, 260.0),
                Hoop::new(150.0, 150.0),
                Hoop::new(100.0, 100.0)
            ]
        );
        assert_eq!(nv880e.format, Some(Format::Pes));
        assert_eq!(
            (machines[at - 1].name.as_str(), machines[at + 1].name.as_str()),
            ("Brother Innov-is NQ3550W", "Brother Innov-is V3 LE")
        );
        // A maker's machines are together, each maker once.
        let makers = brands();
        let mut seen: Vec<&str> = Vec::new();
        for machine in machines {
            if seen.last() != Some(&machine.brand.as_str()) {
                assert!(!seen.contains(&machine.brand.as_str()), "{} twice", machine.brand);
                seen.push(&machine.brand);
            }
        }
        assert_eq!(seen, makers);

        // One of a maker the list hasn't goes at the end, and one that
        // goes by what a machine of the list does is left out.
        let one = |id: &str, brand: &str| Machine {
            id: id.to_string(),
            brand: brand.to_string(),
            name: id.to_string(),
            hoops: vec![Hoop::new(100.0, 100.0)],
            format: None,
            min_stitch: None,
            link: None,
        };
        let list = vec![one("a-1", "A"), one("b-1", "B")];
        let own = |machine: Machine| (machine, None);
        let (joined, _) = with(
            list,
            vec![own(one("a-2", "A")), own(one("c-1", "C")), own(one("b-1", "X"))],
        );
        let ids: Vec<&str> = joined.iter().map(|machine| machine.id.as_str()).collect();
        assert_eq!(ids, ["a-1", "a-2", "b-1", "c-1"]);
        assert_eq!(joined[2].brand, "B");
    }

    #[test]
    fn a_machine_reads_as_the_list_has_it() {
        let janome = find("janome-550e").unwrap();
        assert_eq!(
            (janome.brand.as_str(), janome.name.as_str()),
            ("Janome", "Janome Memory Craft 550E")
        );
        assert_eq!(janome.hoops[0], Hoop::new(200.0, 360.0));
        assert!(janome.hoops.contains(&Hoop::new(140.0, 200.0)));
        assert_eq!((janome.format, janome.min_stitch), (Some(Format::Jef), None));
        // The usual hoop comes first where the list has another before it.
        let any = find("commercial-dst").unwrap();
        assert_eq!(any.hoops[0], Hoop::new(200.0, 300.0));
        assert_eq!(any.hoops.len(), 4);
        assert_eq!((any.format, any.min_stitch), (Some(Format::Dst), Some(0.4)));
        assert_eq!(find("brother-skitch").unwrap().format, Some(Format::Pen));
        // How a file reaches it, where the list says: over Brother's
        // Wireless LAN, or on its USB cable; a link the engine knows
        // nothing of (the Skitch's own) and one not said are none.
        assert_eq!(janome.link, None);
        assert_eq!(find("brother-skitch").unwrap().link, None);
        assert_eq!(find("brother-innov-is-f580").unwrap().link, Some(Link::Wireless));
        assert_eq!(find("brother-pe800").unwrap().link, Some(Link::Cable));
        assert_eq!(find("brother-nv880e").unwrap().link, Some(Link::Wireless));
        let by = |link: Link| all().iter().filter(|machine| machine.link == Some(link)).count();
        assert_eq!((by(Link::Wireless), by(Link::Cable)), (22, 17));
        // The usual hoop first here too, where the list has the larger
        // one before it.
        let f580 = find("brother-innov-is-f580").unwrap();
        assert_eq!(
            (f580.brand.as_str(), f580.name.as_str()),
            ("Brother", "Brother Innov-is F580")
        );
        assert_eq!(f580.hoops, [Hoop::new(130.0, 180.0), Hoop::new(130.0, 300.0)]);
        assert_eq!(f580.format, Some(Format::Pes));
        // One whose file the engine doesn't write.
        assert_eq!(find("viking-jade-35").unwrap().format, None);
        // The makers, each once (in what order, see the test of it).
        assert_eq!(brands().len(), 19);
    }

    #[test]
    fn an_entry_that_cant_be_read_is_left_out_or_refused() {
        let list = r#"{"machines": [
            {"id": "a", "brand": "A", "name": "A one", "hoops": ["100x100", "oval"], "default_hoop": "100x100",
             "format": "xxx", "tested": false, "source": "said somewhere"},
            {"id": "b", "brand": "B", "name": "No hoop", "hoops": [], "default_hoop": ""}
        ]}"#;
        let read = read(list).unwrap();
        assert_eq!(read.len(), 1);
        assert_eq!(
            (read[0].hoops.as_slice(), read[0].format),
            (&[Hoop::new(100.0, 100.0)][..], None)
        );
        assert!(super::read("{}").is_err());
    }
}
