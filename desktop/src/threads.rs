//! The threads there are to choose from: the app's own few colors, the
//! ones a person adds, and the makers' charts the engine has.

use crate::words::words;
use broidy_engine::model::Color;
use broidy_engine::threads::Chart;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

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

/// The makers' charts, in the order they're offered, each with what it
/// goes by here.
const MAKERS: [(Chart, &str); 6] = [
    (Chart::Madeira, "Madeira Polyneon"),
    (Chart::Sulky, "Sulky Rayon"),
    (Chart::Brother, "Brother"),
    (Chart::Isacord, "Isacord Polyester"),
    (Chart::RobisonAnton, "Robison-Anton Rayon"),
    (Chart::Janome, "Janome"),
];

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
        for (chart, name) in MAKERS {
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

/// A chart's threads: the app's own colors, for one there isn't.
pub fn threads_of(chart: &str) -> &'static [Thread] {
    (charts().iter())
        .find(|(name, _)| *name == chart)
        .map_or(basic(), |(_, threads)| threads)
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

    #[test]
    fn the_charts_are_the_apps_own_colors_and_the_makers() {
        let names: Vec<&str> = charts().iter().map(|(name, _)| *name).collect();
        assert_eq!(
            names,
            [
                "Basic",
                "Madeira Polyneon",
                "Sulky Rayon",
                "Brother",
                "Isacord Polyester",
                "Robison-Anton Rayon",
                "Janome"
            ]
        );
        let red = (threads_of("Brother").iter())
            .find(|thread| thread.name == "Red")
            .expect("no red");
        assert_eq!((red.title().as_str(), red.caption()), ("Brother 800 Red", "800"));
        // (Isacord's threads have a number and no name.)
        let isacord = &threads_of("Isacord Polyester")[0];
        assert_eq!(isacord.known(), isacord.code);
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
