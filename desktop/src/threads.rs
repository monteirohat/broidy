//! The threads there are to choose from: the app's own few colors, the
//! ones a person adds, the makers' charts the engine has, and the color
//! tables a person adds: GIMP palettes (`.gpl`), each a chart of its
//! own, read from a folder the app keeps beside its settings.

use crate::words::words;
use broidy_engine::model::{Color, Spool};
use broidy_engine::threads::Chart;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// A color of thread: one of the app's own few, one of the person's, or
/// a thread of a maker's chart.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Thread {
    /// The chart it's a thread of, and its number there; neither, for
    /// one of the app's own or of the person's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub chart: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub code: String,
    /// What it's called. One of the app's own: in English, whatever the
    /// app speaks. One of the person's: its hex code. A chart's: as the
    /// chart has it, if it names its threads at all.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub color: Color,
}

/// What the app's own colors go by, as a chart.
pub const BASIC: &str = "Basic";

/// The app's own colors, in the order they're offered: named in the
/// language the app speaks by [`crate::words::Words::thread_names`].
const OWN: [(&str, u32); 13] = [
    ("Black", 0x1F1F1F),
    ("Gray", 0x8A8D91),
    ("White", 0xFAFAF7),
    ("Red", 0xC8102E),
    ("Orange", 0xF28C28),
    ("Yellow", 0xF6C324),
    ("Green", 0x2E8B57),
    ("Teal", 0x148F8B),
    ("Blue", 0x2B6CC4),
    ("Navy", 0x1D2F5F),
    ("Purple", 0x7A3E9D),
    ("Pink", 0xE86A9A),
    ("Brown", 0x7B4A2B),
];

/// The makers' charts, in the order they're offered, which is their
/// names': each with what it goes by here, the engine's name for it
/// (but Brother's, which is the maker's alone).
fn makers() -> &'static [(Chart, &'static str)] {
    static MAKERS: OnceLock<Vec<(Chart, &'static str)>> = OnceLock::new();
    MAKERS.get_or_init(|| {
        let named = |chart: Chart| match chart {
            Chart::Brother => (chart, "Brother"),
            _ => (chart, chart.name()),
        };
        let mut makers: Vec<(Chart, &'static str)> = Chart::ALL.into_iter().map(named).collect();
        makers.sort_by_key(|(_, name)| name.to_lowercase());
        makers
    })
}

/// The maker's chart that goes by a name here. None: it's none of the
/// makers' (the app's own colors, or a table of the person's).
pub fn maker(name: &str) -> Option<Chart> {
    (makers().iter())
        .find(|(_, called)| *called == name)
        .map(|(chart, _)| *chart)
}

const fn rgb(hex: u32) -> Color {
    Color::rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

impl Thread {
    /// A color of the person's own, known by its hex code: "#C81E3A".
    pub fn own(color: Color) -> Thread {
        Thread {
            chart: String::new(),
            code: String::new(),
            name: color.to_hex().to_uppercase(),
            color,
        }
    }

    /// The thread a color is, known no more of it than that: the app's
    /// own of that color, or one of the person's.
    pub fn of(color: Color) -> Thread {
        (basic().iter())
            .find(|thread| thread.color == color)
            .cloned()
            .unwrap_or_else(|| Thread::own(color))
    }

    /// The thread a new stroke is sewn in until another is chosen: navy.
    pub fn first() -> Thread {
        basic()[9].clone()
    }

    /// The spool it is, as a design says which its threads are: a
    /// chart's, by its chart, its number there and its name. None, for
    /// one of the app's own or of the person's, which a design knows
    /// by its color alone.
    pub fn spool(&self) -> Option<Spool> {
        (!self.chart.is_empty()).then(|| Spool {
            chart: self.chart.clone(),
            number: self.code.clone(),
            name: self.name.clone(),
        })
    }

    /// It's one the person added, not one of the app's or of a chart.
    pub fn is_own(&self) -> bool {
        self.chart.is_empty() && self.name.starts_with('#')
    }

    /// One of the app's own, as it's called in the language the app
    /// speaks; any other, as it's called.
    fn said(&self) -> &str {
        let own = (self.chart.is_empty())
            .then(|| OWN.iter().position(|(name, _)| *name == self.name))
            .flatten();
        match own {
            Some(place) => words().thread_names[place],
            None => &self.name,
        }
    }

    /// What it's known by in its chart: its number and its name, as far
    /// as it has them ("1624", "800 Red").
    pub fn known(&self) -> String {
        let parts: Vec<&str> = [self.code.as_str(), self.name.as_str()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect();
        parts.join(" ")
    }

    /// What to call it: "Red"; "#C81E3A"; "Madeira Polyneon 1624";
    /// "Brother 800 Red".
    pub fn title(&self) -> String {
        if self.chart.is_empty() {
            self.said().to_string()
        } else {
            format!("{} {}", self.chart, self.known())
        }
    }

    /// What goes under a swatch of it: its name, or in a chart its
    /// number there (its name, where it has no number).
    pub fn caption(&self) -> &str {
        if self.chart.is_empty() || self.code.is_empty() {
            self.said()
        } else {
            &self.code
        }
    }
}

/// The app's own colors.
pub fn basic() -> &'static [Thread] {
    static BASICS: OnceLock<Vec<Thread>> = OnceLock::new();
    BASICS.get_or_init(|| {
        (OWN.iter())
            .map(|&(name, hex)| Thread {
                chart: String::new(),
                code: String::new(),
                name: name.to_string(),
                color: rgb(hex),
            })
            .collect()
    })
}

/// The charts there are to choose from, by what each goes by: the app's
/// own colors first, then the makers'.
pub fn charts() -> &'static [(&'static str, Vec<Thread>)] {
    static CHARTS: OnceLock<Vec<(&'static str, Vec<Thread>)>> = OnceLock::new();
    CHARTS.get_or_init(|| {
        let mut charts = vec![(BASIC, basic().to_vec())];
        for &(chart, name) in makers() {
            let threads = (chart.to_choose().into_iter())
                .map(|thread| Thread {
                    chart: name.to_string(),
                    code: thread.number.unwrap_or("").to_string(),
                    name: thread.name.to_string(),
                    color: thread.color,
                })
                .collect();
            charts.push((name, threads));
        }
        charts
    })
}

/// What a color table's file is called after its name: a GIMP palette.
pub const TABLE_EXTENSION: &str = "gpl";

/// A color table of the person's own, as a chart.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnChart {
    /// What it goes by: what its file calls it, or its file's name; and
    /// no other chart's name.
    pub name: String,
    /// Its file.
    pub file: PathBuf,
    pub threads: Arc<Vec<Thread>>,
}

/// Why a file wasn't taken as a color table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoTable {
    /// It couldn't be read, or isn't a GIMP palette.
    NotOne,
    /// It's one, with no colors in it.
    Empty,
}

/// A name no chart in `taken` has: `wanted`, or that with a number
/// after it.
fn free_name(wanted: &str, taken: &[OwnChart]) -> String {
    let is_taken = |name: &str| {
        name == BASIC
            || makers().iter().any(|(_, maker)| *maker == name)
            || taken.iter().any(|chart| chart.name == name)
    };
    if !is_taken(wanted) {
        return wanted.to_string();
    }
    (2..)
        .map(|n| format!("{wanted} {n}"))
        .find(|name| !is_taken(name))
        .unwrap_or_default()
}

/// Reads a color table's file as a chart, named so as to be told from
/// those in `others`.
pub fn read_table(file: &Path, others: &[OwnChart]) -> Result<OwnChart, NoTable> {
    let text = std::fs::read(file).map_err(|_| NoTable::NotOne)?;
    let text = String::from_utf8_lossy(&text);
    let palette = broidy_engine::threads::read_palette(&text).ok_or(NoTable::NotOne)?;
    if palette.threads.is_empty() {
        return Err(NoTable::Empty);
    }
    let stem = file.file_stem().map(|stem| stem.to_string_lossy().into_owned());
    let wanted = match palette.name.trim() {
        "" => stem.unwrap_or_default(),
        name => name.to_string(),
    };
    let name = free_name(&wanted, others);
    let threads = (palette.threads.into_iter())
        .map(|thread| Thread {
            chart: name.clone(),
            code: thread.number,
            // (One with neither a number nor a name goes by its color.)
            name: match thread.name.is_empty() {
                true => thread.color.to_hex().to_uppercase(),
                false => thread.name,
            },
            color: thread.color,
        })
        .collect();
    Ok(OwnChart {
        name,
        file: file.to_path_buf(),
        threads: Arc::new(threads),
    })
}

/// The color tables in a folder, by their files' names: every GIMP
/// palette there that has colors in it.
pub fn read_tables(folder: &Path) -> Vec<OwnChart> {
    let Ok(listed) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = (listed.flatten())
        .map(|entry| entry.path())
        .filter(|file| {
            let kind = file.extension().and_then(|kind| kind.to_str());
            kind.is_some_and(|kind| kind.eq_ignore_ascii_case(TABLE_EXTENSION)) && file.is_file()
        })
        .collect();
    files.sort_by_key(|file| file.file_name().map(|name| name.to_string_lossy().to_lowercase()));
    let mut tables: Vec<OwnChart> = Vec::new();
    for file in files {
        if let Ok(table) = read_table(&file, &tables) {
            tables.push(table);
        }
    }
    tables
}

/// A chart's threads: the app's own colors, for one there isn't.
pub fn threads_of(chart: &str) -> &'static [Thread] {
    (charts().iter())
        .find(|(name, _)| *name == chart)
        .map_or(basic(), |(_, threads)| threads)
}

/// The thread of `among` (a chart's, as it lists them) that a lesson's
/// step means by what it says, whatever its case:
/// - a color, "#1f7a2e": the nearest to it there is, as the eye sees it;
/// - what a thread there goes by: its whole name ("Brother 800 Red"),
///   its number and name, its number, or its name;
/// - one of the app's own colors by its name, in English or as the app
///   says it ("Green"): that one where it's among them, and in a
///   maker's chart the nearest to it;
/// - else the first whose name has what's said in it ("gold").
///
/// None: nothing there is meant by it.
pub fn meant<'a>(said: &str, among: &'a [Thread]) -> Option<&'a Thread> {
    let nearest = |color: Color| {
        let far = |thread: &Thread| broidy_engine::threads::difference(color, thread.color);
        among.iter().min_by(|a, b| far(a).total_cmp(&far(b)))
    };
    let said = said.trim();
    if said.starts_with('#') {
        return Color::from_hex(said).and_then(nearest);
    }
    let plain = |text: &str| text.trim().to_lowercase();
    let asked = plain(said);
    if asked.is_empty() {
        return None;
    }
    let goes_by = |thread: &&Thread| {
        let names = [
            thread.title(),
            thread.known(),
            thread.code.clone(),
            thread.name.clone(),
            thread.said().to_string(),
        ];
        names.iter().any(|name| !name.is_empty() && plain(name) == asked)
    };
    if let Some(found) = among.iter().find(goes_by) {
        return Some(found);
    }
    let own = (basic().iter()).find(|thread| {
        plain(&thread.name) == asked || plain(thread.said()) == asked || (asked == "grey" && thread.name == "Gray")
    });
    if let Some(own) = own {
        return nearest(own.color);
    }
    among.iter().find(|thread| plain(&thread.name).contains(&asked))
}

/// A chart's name to show: a maker's is its own in any language.
pub fn chart_title(chart: &str) -> &str {
    if chart == BASIC { words().basic } else { chart }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_is_called_by_what_it_is() {
        let red = &basic()[3];
        assert_eq!((red.title().as_str(), red.caption()), ("Red", "Red"));
        assert!(!red.is_own());
        let own = Thread::own(Color::rgb(0xC8, 0x1E, 0x3A));
        assert_eq!((own.title().as_str(), own.caption()), ("#C81E3A", "#C81E3A"));
        assert!(own.is_own());
        assert_eq!(Thread::of(red.color), *red);
        assert_eq!(Thread::of(own.color), own);
        assert_eq!(Thread::first().name, "Navy");
    }

    /// What a lesson's step says of a thread: a color takes the nearest
    /// the chart has; a name or a number, the thread that goes by it.
    #[test]
    fn a_thread_is_meant_by_a_color_or_by_what_it_goes_by() {
        let own = basic();
        let named = |name: &str| own.iter().find(|thread| thread.name == name).expect("one of them");
        // A color: the nearest, whatever it is; with its `#`.
        assert_eq!(meant("#2e8b57", own), Some(named("Green")));
        assert_eq!(meant(" #1F7A2E ", own), Some(named("Green")));
        assert_eq!(meant("#6b3e1f", own), Some(named("Brown")));
        assert_eq!(meant("#zzz", own), None);
        // A name, whatever its case; "grey" too.
        assert_eq!(meant("red", own), Some(named("Red")));
        assert_eq!(meant("GREY", own), Some(named("Gray")));
        assert_eq!(meant("Moss Green", own), None);
        assert_eq!(meant("", own), None);
        // In a maker's chart: by its number, its whole name, its number
        // and name; a number is never read as a color.
        let brother = threads_of("Brother");
        let red = brother.iter().find(|thread| thread.name == "Red").expect("red");
        assert_eq!(red.code, "800");
        for said in ["800", "Brother 800 Red", "800 red", "Red"] {
            assert_eq!(meant(said, brother), Some(red), "{said}");
        }
        // One of the app's own colors by name, where the chart has no
        // thread called that: the nearest to it there.
        let marathon = threads_of("Marathon Polyester");
        assert!(!marathon.iter().any(|thread| thread.name == "Navy"));
        let navy = meant("Navy", marathon).expect("the nearest");
        let far = |thread: &Thread| broidy_engine::threads::difference(named("Navy").color, thread.color);
        assert!(marathon.iter().all(|other| far(navy) <= far(other)));
        // A color: the nearest of that chart, never one of another's.
        let brown = meant("#6b3e1f", marathon).expect("the nearest");
        assert_eq!(brown.chart, "Marathon Polyester");
        // Else what has it in its name.
        let gold = meant("gold", marathon).expect("one called so");
        assert!(gold.name.to_lowercase().contains("gold"), "{}", gold.title());
        assert_eq!(meant("no such thread at all", marathon), None);
    }

    #[test]
    fn the_charts_are_the_apps_own_colors_and_the_makers() {
        let names: Vec<&str> = charts().iter().map(|(name, _)| *name).collect();
        assert_eq!(
            names,
            [
                "Basic",
                "Anchor",
                "Brother",
                "Coats Alcazar",
                "Coats Sylko USA",
                "DMC",
                "Fil-Tec Glide",
                "Floriani Polyester",
                "Gunold Polyester",
                "Gütermann Creativ Dekor",
                "Hemingworth",
                "Isacord Polyester",
                "Janome",
                "Madeira Burmilana",
                "Madeira Polyneon",
                "Madeira Rayon",
                "Marathon Polyester",
                "Marathon Rayon",
                "Mettler Poly Sheen",
                "Robison-Anton Polyester",
                "Robison-Anton Rayon",
                "Simthread Polyester",
                "Sulky Polyester",
                "Sulky Rayon",
                "WonderFil Polyester"
            ]
        );
        let red = (threads_of("Brother").iter())
            .find(|thread| thread.name == "Red")
            .expect("no red");
        assert_eq!((red.title().as_str(), red.caption()), ("Brother 800 Red", "800"));
        // (A thread with a number and no name is known by its number.)
        let unnamed = (threads_of("Marathon Rayon").iter())
            .find(|thread| thread.name.is_empty())
            .expect("one with no name");
        assert_eq!(unnamed.known(), unnamed.code);
        let isacord = &threads_of("Isacord Polyester")[0];
        assert_eq!(isacord.title(), "Isacord Polyester 0003 Ghost White");
        assert_eq!(threads_of("no such chart"), basic());
    }

    #[test]
    fn a_thread_is_kept_and_read_back() {
        let thread = threads_of("Janome")[0].clone();
        let kept = serde_json::to_string(&thread).unwrap();
        assert_eq!(serde_json::from_str::<Thread>(&kept).unwrap(), thread);
        let own: Thread = serde_json::from_str(r##"{"name":"#C81E3A","color":"#c81e3a"}"##).unwrap();
        assert_eq!(own, Thread::own(Color::rgb(0xC8, 0x1E, 0x3A)));
    }
}
