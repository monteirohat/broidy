//! Thread charts: which maker's thread a color is nearest, for naming a
//! design's threads to the person who has to find the spools.
//!
//! Twenty-four charts. Two are the ones the machine formats carry:
//! Brother's (the chart PES and PEC files number their threads by) and
//! Janome's (JEF's). Four are makers' own: Isacord Polyester, Sulky
//! Rayon and Robison-Anton Rayon, from libembroidery (see
//! `chart_data`), and Madeira Polyneon, read from Madeira's shade card
//! (see `madeira_data`), with the numbers the card shows in a color
//! another number has too as ZigZag's table of the card has them (see
//! `madeira_shared`). The other eighteen are lines of thread from
//! ZigZag's thread library (see `library`), which also names Isacord's
//! and Madeira Polyneon's threads and has the Isacord threads
//! libembroidery lacks.
//!
//! Beside the makers' charts, a table of colors of a person's own is
//! read from a file: a GIMP palette (see `palette`).
//!
//! The Brother catalog numbers (the number printed on a spool of
//! Brother Embroidery thread) are from Respira's `BrotherColor.json`
//! (<https://github.com/jhbruhn/respira>, Apache-2.0, Copyright
//! Jan-Henrik Bruhn).

mod chart_data;
mod library;
mod madeira_data;
mod madeira_shared;
mod palette;

pub use palette::{Palette, PaletteThread, read_palette};

use crate::formats::{JEF_NUMBERS, JEF_THREADS, PEC_SEWN, PEC_THREADS};
use crate::model::{Color, Spool};

/// A maker's chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Chart {
    Brother,
    Janome,
    Isacord,
    Sulky,
    RobisonAnton,
    Madeira,
    Anchor,
    CoatsAlcazar,
    CoatsSylko,
    Dmc,
    FilTecGlide,
    FlorianiPolyester,
    GunoldPolyester,
    GutermannCreativDekor,
    Hemingworth,
    MadeiraBurmilana,
    MadeiraRayon,
    MarathonPolyester,
    MarathonRayon,
    MettlerPolySheen,
    RobisonAntonPolyester,
    SimthreadPolyester,
    SulkyPolyester,
    WonderFilPolyester,
}

impl Chart {
    /// Every chart: the six the engine had first, then the lines of
    /// the library, by their makers' names.
    pub const ALL: [Chart; 24] = [
        Chart::Brother,
        Chart::Janome,
        Chart::Isacord,
        Chart::Sulky,
        Chart::RobisonAnton,
        Chart::Madeira,
        Chart::Anchor,
        Chart::CoatsAlcazar,
        Chart::CoatsSylko,
        Chart::Dmc,
        Chart::FilTecGlide,
        Chart::FlorianiPolyester,
        Chart::GunoldPolyester,
        Chart::GutermannCreativDekor,
        Chart::Hemingworth,
        Chart::MadeiraBurmilana,
        Chart::MadeiraRayon,
        Chart::MarathonPolyester,
        Chart::MarathonRayon,
        Chart::MettlerPolySheen,
        Chart::RobisonAntonPolyester,
        Chart::SimthreadPolyester,
        Chart::SulkyPolyester,
        Chart::WonderFilPolyester,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Chart::Brother => "Brother Embroidery",
            Chart::Janome => "Janome",
            Chart::Isacord => "Isacord Polyester",
            Chart::Sulky => "Sulky Rayon",
            Chart::RobisonAnton => "Robison-Anton Rayon",
            Chart::Madeira => "Madeira Polyneon",
            Chart::Anchor => "Anchor",
            Chart::CoatsAlcazar => "Coats Alcazar",
            Chart::CoatsSylko => "Coats Sylko USA",
            Chart::Dmc => "DMC",
            Chart::FilTecGlide => "Fil-Tec Glide",
            Chart::FlorianiPolyester => "Floriani Polyester",
            Chart::GunoldPolyester => "Gunold Polyester",
            Chart::GutermannCreativDekor => "Gütermann Creativ Dekor",
            Chart::Hemingworth => "Hemingworth",
            Chart::MadeiraBurmilana => "Madeira Burmilana",
            Chart::MadeiraRayon => "Madeira Rayon",
            Chart::MarathonPolyester => "Marathon Polyester",
            Chart::MarathonRayon => "Marathon Rayon",
            Chart::MettlerPolySheen => "Mettler Poly Sheen",
            Chart::RobisonAntonPolyester => "Robison-Anton Polyester",
            Chart::SimthreadPolyester => "Simthread Polyester",
            Chart::SulkyPolyester => "Sulky Polyester",
            Chart::WonderFilPolyester => "WonderFil Polyester",
        }
    }

    /// What it goes by where a word of small letters is wanted, in a
    /// setting or an agent's call: "madeira", "sulky_polyester".
    pub fn key(self) -> &'static str {
        match self {
            Chart::Brother => "brother",
            Chart::Janome => "janome",
            Chart::Isacord => "isacord",
            Chart::Sulky => "sulky",
            Chart::RobisonAnton => "robison_anton",
            Chart::Madeira => "madeira",
            Chart::Anchor => "anchor",
            Chart::CoatsAlcazar => "coats_alcazar",
            Chart::CoatsSylko => "coats_sylko_usa",
            Chart::Dmc => "dmc",
            Chart::FilTecGlide => "fil_tec_glide",
            Chart::FlorianiPolyester => "floriani_polyester",
            Chart::GunoldPolyester => "gunold_polyester",
            Chart::GutermannCreativDekor => "gutermann_creativ_dekor",
            Chart::Hemingworth => "hemingworth",
            Chart::MadeiraBurmilana => "madeira_burmilana",
            Chart::MadeiraRayon => "madeira_rayon",
            Chart::MarathonPolyester => "marathon_polyester",
            Chart::MarathonRayon => "marathon_rayon",
            Chart::MettlerPolySheen => "mettler_poly_sheen",
            Chart::RobisonAntonPolyester => "robison_anton_polyester",
            Chart::SimthreadPolyester => "simthread_polyester",
            Chart::SulkyPolyester => "sulky_polyester",
            Chart::WonderFilPolyester => "wonderfil_polyester",
        }
    }

    /// Every thread of the chart, in the chart's own order.
    pub fn threads(self) -> Vec<ChartThread> {
        // A maker's own chart: each thread's color, number and name.
        let made = |list: &'static [(u32, &'static str, &'static str)]| -> Vec<ChartThread> {
            list.iter()
                .enumerate()
                .map(|(i, &(color, number, name))| ChartThread {
                    chart: self,
                    place: i + 1,
                    number: Some(number),
                    name,
                    color: Color::rgb((color >> 16) as u8, (color >> 8) as u8, color as u8),
                })
                .collect()
        };
        let (list, numbered): (&[(&'static str, Color)], bool) = match self {
            // (Its threads: not the marks of an appliqué's steps a
            // machine's file numbers after them.)
            Chart::Brother => (&PEC_THREADS[..PEC_SEWN], true),
            Chart::Janome => (&JEF_THREADS, false),
            Chart::Isacord => return made(isacord()),
            Chart::Sulky => return made(&chart_data::SULKY_RAYON),
            Chart::RobisonAnton => return made(&chart_data::ROBISON_ANTON_RAYON),
            Chart::Madeira => return made(madeira()),
            line => return made(library::line(line).unwrap_or_default()),
        };
        list.iter()
            .enumerate()
            .map(|(i, &(name, color))| ChartThread {
                chart: self,
                place: i + 1,
                number: if numbered {
                    brother_number(color)
                } else {
                    JEF_NUMBERS.get(i).copied()
                },
                name,
                color,
            })
            .collect()
    }

    /// The chart's threads to choose from, in the chart's own order:
    /// each once, where the chart has a thread twice over (the same
    /// number, name and color).
    pub fn to_choose(self) -> Vec<ChartThread> {
        let mut threads: Vec<ChartThread> = Vec::new();
        for thread in self.threads() {
            let there = (threads.iter())
                .any(|other| (other.number, other.name, other.color) == (thread.number, thread.name, thread.color));
            if !there {
                threads.push(thread);
            }
        }
        threads
    }

    /// The chart's thread nearest `color` to the eye, and how far off it
    /// is (see [`difference`]: under 1 can't be told apart, 2 to 5 is
    /// seen side by side, past 10 is another color).
    pub fn nearest(self, color: Color) -> (ChartThread, f64) {
        self.threads()
            .into_iter()
            .map(|t| (difference(color, t.color), t))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(far, t)| (t, far))
            .expect("a chart has threads")
    }
}

/// Madeira Polyneon whole, in number order: the card's threads, and the
/// numbers that share a color with another, each as `madeira_shared`
/// has it; each with the name the library has for its number, as the
/// card itself names none.
fn madeira() -> &'static [(u32, &'static str, &'static str)] {
    static WHOLE: std::sync::OnceLock<Vec<(u32, &'static str, &'static str)>> = std::sync::OnceLock::new();
    WHOLE.get_or_init(|| {
        let shared = &madeira_shared::MADEIRA_SHARED;
        let mut whole: Vec<_> = (madeira_data::MADEIRA_POLYNEON.iter())
            .filter(|thread| shared.iter().all(|other| other.1 != thread.1))
            .chain(shared.iter())
            .copied()
            .collect();
        whole.sort_by_key(|thread| thread.1);
        library::madeira(&whole)
    })
}

/// Isacord Polyester whole, in number order: libembroidery's threads,
/// each in its color there and with the name the library has for it,
/// and the threads only the library has.
fn isacord() -> &'static [(u32, &'static str, &'static str)] {
    static WHOLE: std::sync::OnceLock<Vec<(u32, &'static str, &'static str)>> = std::sync::OnceLock::new();
    WHOLE.get_or_init(|| library::isacord(&chart_data::ISACORD_POLYESTER))
}

/// One thread of a chart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartThread {
    pub chart: Chart,
    /// Its place in the chart, from 1: what a machine file of the
    /// chart's format calls it.
    pub place: usize,
    /// The maker's catalog number, where it's known.
    pub number: Option<&'static str>,
    /// What the maker calls it: nothing, where the chart has no name
    /// for it.
    pub name: &'static str,
    pub color: Color,
}

impl ChartThread {
    /// As it's said to someone looking for the spool: "Brother
    /// Embroidery 800 Red", "Janome 225 Red", "Isacord Polyester 1902".
    pub fn label(&self) -> String {
        let mut label = self.chart.name().to_string();
        for part in [self.number.unwrap_or(""), self.name] {
            if !part.is_empty() {
                label.push(' ');
                label.push_str(part);
            }
        }
        label
    }

    /// The spool it is, to be kept with an object sewn in it.
    pub fn spool(&self) -> Spool {
        Spool {
            chart: self.chart.name().to_string(),
            number: self.number.unwrap_or("").to_string(),
            name: self.name.to_string(),
        }
    }
}

/// Brother Embroidery catalog numbers, by the thread's color.
const BROTHER_NUMBERS: [([u8; 3], &str); 61] = [
    ([240, 240, 240], "001"),
    ([239, 227, 185], "843"),
    ([255, 255, 179], "010"),
    ([227, 243, 91], "027"),
    ([168, 221, 196], "542"),
    ([168, 222, 235], "017"),
    ([178, 175, 212], "804"),
    ([253, 217, 222], "124"),
    ([252, 187, 196], "079"),
    ([216, 204, 198], "399"),
    ([254, 227, 197], "307"),
    ([168, 168, 168], "005"),
    ([255, 240, 141], "812"),
    ([240, 249, 112], "202"),
    ([158, 214, 125], "502"),
    ([102, 186, 73], "509"),
    ([37, 132, 187], "019"),
    ([145, 95, 172], "612"),
    ([228, 154, 203], "810"),
    ([249, 147, 188], "085"),
    ([246, 74, 138], "086"),
    ([208, 166, 96], "348"),
    ([135, 135, 135], "817"),
    ([254, 179, 67], "126"),
    ([255, 255, 0], "205"),
    ([112, 188, 31], "513"),
    ([0, 135, 119], "534"),
    ([9, 91, 166], "420"),
    ([104, 106, 176], "607"),
    ([145, 54, 151], "620"),
    ([247, 56, 102], "807"),
    ([209, 84, 0], "339"),
    ([186, 152, 0], "328"),
    ([79, 85, 86], "704"),
    ([254, 158, 50], "209"),
    ([255, 217, 17], "206"),
    ([47, 126, 32], "515"),
    ([0, 103, 62], "507"),
    ([10, 85, 163], "405"),
    ([75, 107, 175], "070"),
    ([119, 1, 118], "869"),
    ([199, 1, 86], "107"),
    ([254, 55, 15], "030"),
    ([125, 111, 0], "330"),
    ([41, 49, 51], "707"),
    ([232, 169, 0], "214"),
    ([254, 186, 53], "208"),
    ([67, 86, 7], "517"),
    ([19, 74, 70], "415"),
    ([11, 61, 145], "406"),
    ([78, 41, 144], "614"),
    ([106, 28, 138], "613"),
    ([181, 76, 100], "333"),
    ([237, 23, 31], "800"),
    ([209, 92, 0], "337"),
    ([0, 0, 0], "900"),
    ([42, 19, 1], "058"),
    ([178, 118, 36], "323"),
    ([19, 43, 26], "519"),
    ([0, 56, 34], "808"),
    ([14, 31, 124], "007"),
];

/// The catalog number of the Brother thread of this color. (A step of
/// rounding apart still counts as the same color.)
fn brother_number(color: Color) -> Option<&'static str> {
    let c = [color.r, color.g, color.b];
    let close = |k: &[u8; 3]| (0..3).all(|i| k[i].abs_diff(c[i]) <= 1);
    BROTHER_NUMBERS
        .iter()
        .find(|(k, _)| *k == c)
        .or_else(|| BROTHER_NUMBERS.iter().find(|(k, _)| close(k)))
        .map(|(_, n)| *n)
}

/// A color as the eye measures it (CIE L\*a\*b\*, D65): lightness, green
/// to red, blue to yellow.
pub fn lab(color: Color) -> [f64; 3] {
    color.lab()
}

/// How different two colors look (CIEDE2000): 0 for the same color,
/// about 1 for the smallest difference an eye can see, 100 between black
/// and white.
pub fn difference(a: Color, b: Color) -> f64 {
    difference_lab(lab(a), lab(b))
}

/// [`difference`], of colors already measured (see [`lab`]).
pub fn difference_lab(one: [f64; 3], other: [f64; 3]) -> f64 {
    use std::f64::consts::PI;
    let ([l1, a1, b1], [l2, a2, b2]) = (one, other);
    let chroma = |a: f64, b: f64| (a * a + b * b).sqrt();
    // Near grey, red and green are stretched apart.
    let mean = (chroma(a1, b1) + chroma(a2, b2)) / 2.0;
    let stretch = 0.5 * (1.0 - (mean.powi(7) / (mean.powi(7) + 25f64.powi(7))).sqrt());
    let (a1, a2) = (a1 * (1.0 + stretch), a2 * (1.0 + stretch));
    let (c1, c2) = (chroma(a1, b1), chroma(a2, b2));
    // Hue as an angle, 0 to 360.
    let hue = |a: f64, b: f64| {
        if a == 0.0 && b == 0.0 {
            0.0
        } else {
            let h = b.atan2(a).to_degrees();
            if h < 0.0 { h + 360.0 } else { h }
        }
    };
    let (h1, h2) = (hue(a1, b1), hue(a2, b2));
    let d_light = l2 - l1;
    let d_chroma = c2 - c1;
    let turn = if c1 * c2 == 0.0 {
        0.0
    } else if (h2 - h1).abs() <= 180.0 {
        h2 - h1
    } else if h2 - h1 > 180.0 {
        h2 - h1 - 360.0
    } else {
        h2 - h1 + 360.0
    };
    let d_hue = 2.0 * (c1 * c2).sqrt() * (turn.to_radians() / 2.0).sin();
    let light = (l1 + l2) / 2.0;
    let chroma_mean = (c1 + c2) / 2.0;
    let hue_mean = if c1 * c2 == 0.0 {
        h1 + h2
    } else if (h1 - h2).abs() <= 180.0 {
        (h1 + h2) / 2.0
    } else if h1 + h2 < 360.0 {
        (h1 + h2 + 360.0) / 2.0
    } else {
        (h1 + h2 - 360.0) / 2.0
    };
    let cos = |degrees: f64| degrees.to_radians().cos();
    let t = 1.0 - 0.17 * cos(hue_mean - 30.0) + 0.24 * cos(2.0 * hue_mean) + 0.32 * cos(3.0 * hue_mean + 6.0)
        - 0.20 * cos(4.0 * hue_mean - 63.0);
    let s_light = 1.0 + 0.015 * (light - 50.0).powi(2) / (20.0 + (light - 50.0).powi(2)).sqrt();
    let s_chroma = 1.0 + 0.045 * chroma_mean;
    let s_hue = 1.0 + 0.015 * chroma_mean * t;
    // In the blues, chroma and hue differences lean on each other.
    let swing = 30.0 * (-((hue_mean - 275.0) / 25.0).powi(2)).exp();
    let weight = 2.0 * (chroma_mean.powi(7) / (chroma_mean.powi(7) + 25f64.powi(7))).sqrt();
    let lean = -(2.0 * swing * PI / 180.0).sin() * weight;
    let (dl, dc, dh) = (d_light / s_light, d_chroma / s_chroma, d_hue / s_hue);
    (dl * dl + dc * dc + dh * dh + lean * dc * dh).max(0.0).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_charts_threads_to_choose_from_come_once_each() {
        for chart in Chart::ALL {
            let threads = chart.to_choose();
            assert!(
                !threads.is_empty() && threads.len() <= chart.threads().len(),
                "{}",
                chart.name()
            );
            for (i, thread) in threads.iter().enumerate() {
                assert!(thread.number.is_some() || !thread.name.is_empty(), "{}", chart.name());
                let twice = (threads[..i].iter())
                    .any(|other| (other.number, other.name, other.color) == (thread.number, thread.name, thread.color));
                assert!(!twice, "{} has {} twice", chart.name(), thread.label());
            }
        }
        // (In the chart's own order.)
        let brother = Chart::Brother.to_choose();
        assert_eq!(brother[0].place, 1);
    }

    #[test]
    fn the_color_difference_is_the_published_one() {
        // Pairs and answers from Sharma, Wu and Dalal's test data for
        // CIEDE2000.
        let pairs = [
            ([50.0, 2.6772, -79.7751], [50.0, 0.0, -82.7485], 2.0425),
            ([50.0, 3.1571, -77.2803], [50.0, 0.0, -82.7485], 2.8615),
            ([50.0, -1.3802, -84.2814], [50.0, 0.0, -82.7485], 1.0000),
            ([50.0, 0.0, 0.0], [50.0, -1.0, 2.0], 2.3669),
            ([50.0, 2.49, -0.001], [50.0, -2.49, 0.0009], 7.1792),
            ([50.0, 2.5, 0.0], [50.0, 0.0, -2.5], 4.3065),
            ([50.0, 2.5, 0.0], [73.0, 25.0, -18.0], 27.1492),
            ([50.0, 2.5, 0.0], [61.0, -5.0, 29.0], 22.8977),
            ([60.2574, -34.0099, 36.2677], [60.4626, -34.1751, 39.4387], 1.2644),
            ([2.0776, 0.0795, -1.1350], [0.9033, -0.0636, -0.5514], 0.9082),
        ];
        for (a, b, answer) in pairs {
            assert!(
                (difference_lab(a, b) - answer).abs() < 1e-4,
                "{a:?} {b:?}: {}",
                difference_lab(a, b)
            );
            assert!((difference_lab(b, a) - answer).abs() < 1e-4);
        }
    }

    #[test]
    fn colors_are_measured_as_the_eye_does() {
        let near = |got: [f64; 3], want: [f64; 3]| (0..3).all(|i| (got[i] - want[i]).abs() < 0.02);
        assert!(near(lab(Color::WHITE), [100.0, 0.0, 0.0]), "{:?}", lab(Color::WHITE));
        assert!(near(lab(Color::BLACK), [0.0, 0.0, 0.0]));
        assert!(
            near(lab(Color::rgb(255, 0, 0)), [53.24, 80.09, 67.20]),
            "{:?}",
            lab(Color::rgb(255, 0, 0))
        );
        assert!((difference(Color::BLACK, Color::WHITE) - 100.0).abs() < 0.01);
        assert_eq!(difference(Color::rgb(12, 99, 200), Color::rgb(12, 99, 200)), 0.0);
    }

    #[test]
    fn a_color_is_named_by_the_nearest_thread() {
        let (red, far) = Chart::Brother.nearest(Color::rgb(235, 25, 30));
        assert_eq!((red.name, red.number, red.place), ("Red", Some("800"), 5));
        assert!(far < 1.5, "{far}");
        assert_eq!(red.label(), "Brother Embroidery 800 Red");
        let (black, far) = Chart::Brother.nearest(Color::BLACK);
        assert_eq!((black.name, black.number, far), ("Black", Some("900"), 0.0));
        let (janome, _) = Chart::Janome.nearest(Color::rgb(255, 0, 0));
        assert_eq!((janome.place, janome.number), (10, Some("225")));
        assert_eq!(janome.label(), "Janome 225 Red");
        // Nearly every Brother thread has its catalog number: all but
        // two of the 61 (its Cream Yellow and its second Flesh Pink,
        // whose colors in the chart aren't the catalog's).
        let numbered = Chart::Brother.threads().iter().filter(|t| t.number.is_some()).count();
        assert_eq!(numbered, 59);
        // And every one of Janome's.
        assert!(Chart::Janome.threads().iter().all(|t| t.number.is_some()));
        assert_eq!(Chart::Janome.threads().len(), 78);
    }

    /// Brother's chart ends, in a machine's file, with three entries
    /// that are the marks of an appliqué's steps and no threads: they
    /// aren't offered to sew in, and no color is named by one.
    #[test]
    fn brothers_chart_offers_its_threads_and_none_of_the_applique_marks() {
        let marks = [
            Color::rgb(255, 153, 0),
            Color::rgb(255, 240, 141),
            Color::rgb(255, 200, 200),
        ];
        let threads = Chart::Brother.threads();
        assert_eq!(threads.len(), 61, "the threads of Brother's chart");
        let offered = Chart::Brother.to_choose();
        assert_eq!(offered.len(), 61);
        assert!(
            offered
                .iter()
                .all(|t| t.name != "Applique" && !marks.contains(&t.color))
        );
        assert!(threads.iter().enumerate().all(|(i, t)| t.place == i + 1));
        for mark in marks {
            let (thread, far) = Chart::Brother.nearest(mark);
            assert!(thread.place <= 61 && far > 0.0, "{} {far}", thread.label());
        }
        // A pale pink is said to be the pink there is.
        let (pink, _) = Chart::Brother.nearest(marks[2]);
        assert_eq!((pink.name, pink.color), ("Flesh Pink", Color::rgb(255, 204, 204)));
    }

    #[test]
    fn the_makers_own_charts_number_every_thread() {
        let counts: Vec<usize> = Chart::ALL.iter().map(|chart| chart.threads().len()).collect();
        assert_eq!(counts[2..6], [405, 333, 420, 428]);
        for chart in [Chart::Isacord, Chart::Sulky, Chart::RobisonAnton, Chart::Madeira] {
            let threads = chart.threads();
            assert!(threads.iter().all(|t| t.number.is_some_and(|n| !n.is_empty())));
            assert!(
                threads
                    .iter()
                    .enumerate()
                    .all(|(i, t)| t.place == i + 1 && t.chart == chart)
            );
            // A thread is said by its chart, its number and its name,
            // with nothing where the chart gives it no name.
            assert!(
                threads
                    .iter()
                    .all(|t| !t.label().ends_with(' ') && !t.label().contains("  "))
            );
        }
        // Isacord numbers its threads with four digits. Its names are
        // the library's, and so are the threads libembroidery lacks,
        // each where its number puts it.
        let (black, far) = Chart::Isacord.nearest(Color::BLACK);
        assert_eq!((black.number, black.name, far), (Some("0020"), "Black", 0.0));
        assert_eq!(black.label(), "Isacord Polyester 0020 Black");
        let isacord = Chart::Isacord.threads();
        let numbers: Vec<&str> = isacord.iter().filter_map(|t| t.number).collect();
        assert_eq!(numbers[..3], ["0003", "0010", "0015"]);
        assert!(numbers.windows(2).all(|two| two[0] < two[1]));
        assert_eq!(
            (isacord[0].name, isacord[0].color),
            ("Ghost White", Color::rgb(0xE9, 0xE8, 0xDE))
        );
        // (One it had keeps the color it had.)
        assert_eq!((isacord[1].name, isacord[1].color), ("Silky White", Color::WHITE));
        assert!(isacord.iter().filter(|t| !t.name.is_empty()).count() >= 398);
        let (sand, far) = Chart::Sulky.nearest(Color::rgb(0xf9, 0xe6, 0xca));
        assert_eq!((sand.label().as_str(), far), ("Sulky Rayon 508 Sand", 0.0));
        let (red, far) = Chart::RobisonAnton.nearest(Color::rgb(230, 20, 30));
        assert!(far < 6.0 && !red.name.is_empty(), "{} {far}", red.label());
        // A thread's spool says what its label does.
        assert_eq!(sand.spool().label(), sand.label());
        assert_eq!(black.spool().name, "Black");
    }

    #[test]
    fn the_librarys_lines_are_charts_like_any_other() {
        let lines = &Chart::ALL[6..];
        let counts: Vec<usize> = lines.iter().map(|chart| chart.threads().len()).collect();
        assert_eq!(
            counts,
            [
                420, 500, 303, 456, 212, 286, 300, 200, 294, 121, 357, 306, 385, 351, 447, 107, 905, 170
            ]
        );
        for chart in lines {
            let threads = chart.threads();
            assert!(
                threads.iter().all(|t| t.number.is_some_and(|n| !n.is_empty())),
                "{}",
                chart.name()
            );
            assert!(
                threads
                    .iter()
                    .enumerate()
                    .all(|(i, t)| t.place == i + 1 && t.chart == *chart)
            );
            assert!(
                threads
                    .iter()
                    .all(|t| !t.label().ends_with(' ') && !t.label().contains("  "))
            );
        }
        // Each goes by a name and by a word of its own.
        let mut names: Vec<&str> = Chart::ALL.iter().map(|chart| chart.name()).collect();
        let mut keys: Vec<&str> = Chart::ALL.iter().map(|chart| chart.key()).collect();
        names.sort();
        names.dedup();
        keys.sort();
        keys.dedup();
        assert_eq!((names.len(), keys.len()), (24, 24));
        assert!(
            keys.iter()
                .all(|key| key.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
        );
        // A thread is found by its color, and said as any other is.
        let (black, far) = Chart::Dmc.nearest(Color::BLACK);
        assert_eq!((black.label().as_str(), far), ("DMC 0310 Black", 0.0));
        let (red, far) = Chart::MadeiraRayon.nearest(Color::rgb(0xB6, 0x0F, 0x2F));
        assert_eq!((red.label().as_str(), far), ("Madeira Rayon 1147 Foxy Red", 0.0));
        assert_eq!(red.spool().chart, "Madeira Rayon");
        assert_eq!(Chart::GutermannCreativDekor.name(), "Gütermann Creativ Dekor");
    }

    #[test]
    fn madeiras_card_is_a_number_to_a_thread() {
        let threads = Chart::Madeira.threads();
        let mut numbers: Vec<&str> = threads.iter().filter_map(|t| t.number).collect();
        numbers.dedup();
        assert_eq!(numbers.len(), threads.len());
        // Its pink rose and its silver grey, each printed twice in the
        // card, are the ones sold by those names.
        let (pink, far) = Chart::Madeira.nearest(Color::rgb(0xe0, 0x53, 0x8a));
        assert_eq!((pink.label().as_str(), far), ("Madeira Polyneon 1990 Ruby Glint", 0.0));
        let (grey, _) = Chart::Madeira.nearest(Color::rgb(0xc0, 0xb8, 0xba));
        assert_eq!(grey.number, Some("1886"));
        // The card numbers its threads and names none: the names are
        // the library's, for the numbers it has.
        assert_eq!(threads.iter().filter(|t| !t.name.is_empty()).count(), 346);
        assert_eq!(grey.name, "Stainless Steel");
        // A multicolor thread is no one color, and isn't in the chart.
        assert!(!numbers.contains(&"1510"));
        // They're in their numbers' order; and the numbers the card
        // shows in one color are each a thread, a step apart that isn't
        // seen, so that each is found again by its color.
        assert!(numbers.windows(2).all(|two| two[0] < two[1]));
        let of = |number: &str| threads.iter().find(|t| t.number == Some(number)).unwrap().color;
        assert_eq!(
            (of("1518"), of("1599")),
            (Color::rgb(113, 251, 70), Color::rgb(113, 251, 71))
        );
        assert!(difference(of("1518"), of("1599")) < 1.0);
        for number in ["1511", "1607", "1972", "1640"] {
            let (found, far) = Chart::Madeira.nearest(of(number));
            assert_eq!((found.number, far), (Some(number), 0.0));
        }
        let mut colors: Vec<Color> = threads.iter().map(|t| t.color).collect();
        colors.sort_by_key(|color| (color.r, color.g, color.b));
        colors.dedup();
        assert_eq!(colors.len(), threads.len());
    }
}
