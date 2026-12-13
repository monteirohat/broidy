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
//! own, written the same way: each comes after the last of its maker's
//! in the list (or, of a maker the list hasn't, at the end), and one
//! that goes by what a machine of the list does is left out, the
//! list's standing.
//!
//! A machine is added by adding an entry to `more.json`: `id`
//! (lowercase letters, digits and dashes, no two alike), `brand`,
//! `name`, `hoops` (each `"130x180"`: across and down, mm),
//! `default_hoop` (one of them), `format` (a file extension the engine
//! writes, or none) and optionally `min_stitch_mm` and `link`
//! (`"brother-wlan"`: Brother's Wireless LAN, which the desktop app
//! sends over; `"brother-usb"`: its USB cable, on which it's a drive);
//! and `source`, where what's said of it is from.

use crate::formats::Format;
use crate::model::{Design, Hoop};
use serde::Deserialize;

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
}

/// A hoop written `"130x180"`: across and down, mm.
fn hoop(written: &str) -> Option<Hoop> {
    let (width, height) = written.split_once('x')?;
    let (width, height): (f64, f64) = (width.trim().parse().ok()?, height.trim().parse().ok()?);
    (width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0).then(|| Hoop::new(width, height))
}

/// The list read: an entry with no hoop that can be read is left out.
fn read(list: &str) -> Result<Vec<Machine>, serde_json::Error> {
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
            (!hoops.is_empty()).then(|| Machine {
                format: (entry.format.as_deref())
                    .and_then(|read| Format::ALL.into_iter().find(|format| format.extension() == read)),
                min_stitch: entry.min_stitch_mm.filter(|least| least.is_finite() && *least > 0.0),
                link: entry.link.as_deref().and_then(Link::read),
                id: entry.id,
                brand: entry.brand,
                name: entry.name,
                hoops,
            })
        })
        .collect())
}

/// `list` with the machines of `more` it hasn't: each after the last of
/// its maker's (at the end, of a maker the list hasn't), and none that
/// goes by what a machine there already does.
fn with(mut list: Vec<Machine>, more: Vec<Machine>) -> Vec<Machine> {
    for machine in more {
        if list.iter().any(|has| has.id == machine.id) {
            continue;
        }
        let after = list.iter().rposition(|has| has.brand == machine.brand);
        list.insert(after.map_or(list.len(), |last| last + 1), machine);
    }
    list
}

/// Every machine there is, in the order the list has them, Broidy's
/// own among them: a maker's together.
pub fn all() -> &'static [Machine] {
    static ALL: std::sync::OnceLock<Vec<Machine>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let list = read(LIST).expect("the list of machines is kept as it's read");
        with(
            list,
            read(MORE).expect("Broidy's own machines are kept as they're read"),
        )
    })
}

/// The machine that goes by `id`.
pub fn find(id: &str) -> Option<&'static Machine> {
    all().iter().find(|machine| machine.id == id)
}

/// The makers, in the order their machines are listed.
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
    fn every_machine_of_the_list_is_well_formed() {
        let kept: Kept = serde_json::from_str(LIST).unwrap();
        let more: Kept = serde_json::from_str(MORE).unwrap();
        let machines = all();
        // None is left out: the list's in the order it has them, and
        // Broidy's own among them.
        assert_eq!((kept.machines.len(), more.machines.len(), machines.len()), (91, 1, 92));
        let listed: Vec<&Machine> = (machines.iter())
            .filter(|machine| kept.machines.iter().any(|entry| entry.id == machine.id))
            .collect();
        assert_eq!(listed.len(), 91);
        for (entry, machine) in kept.machines.iter().zip(&listed) {
            assert_eq!(entry.id, machine.id);
        }
        let entries = kept.machines.iter().chain(&more.machines);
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
    fn broidys_own_machines_are_with_their_makers_in_the_list() {
        // The Innov-is NV880E, which the list hasn't: after the last of
        // Brother's, before the next maker's first.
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
        assert_eq!(machines[at - 1].brand, "Brother");
        assert_ne!(machines[at + 1].brand, "Brother");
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
        let joined = with(list, vec![one("a-2", "A"), one("c-1", "C"), one("b-1", "X")]);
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
        // The makers, as they first come.
        assert_eq!(
            brands(),
            [
                "Brother",
                "Baby Lock",
                "BERNINA",
                "bernette",
                "Janome",
                "Elna",
                "Husqvarna Viking",
                "PFAFF",
                "Singer",
                "W6 Wertarbeit",
                "Melco",
                "Tajima",
                "JUKI",
                "Toyota",
                "Ricoma",
                "ZSK",
                "Commercial"
            ]
        );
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
