//! Makers' lines of thread beyond the charts the engine has from the
//! makers' own data and from libembroidery: each thread's number, its
//! name and its color on a screen.
//!
//! The tables are ZigZag's thread library
//! (<https://github.com/simpsoka/zigzag>, `src/formats/thread_library/`,
//! Apache License 2.0, whose text is beside the list of machines, in
//! `../machines/LICENSE-APACHE.txt`), each file in `library/` as it is
//! there. A file's first line says where ZigZag has it from:
//! patchempire.com's thread color charts, and for Marathon's two lines
//! Marathon Australia's shop and Marathon's own color cards. After it, a
//! line is a thread: its number, its name and its color as `RRGGBB`,
//! with a tab between them.
//!
//! A thread's color on a screen is near what's on the spool, and no
//! more than that: two threads alike here are alike to look at, which
//! isn't a maker's own word that one stands for the other.

use super::Chart;
use std::sync::OnceLock;

/// A thread of a table: its color as `0xRRGGBB`, its number, its name.
pub type Row = (u32, &'static str, &'static str);

/// The lines the library has whole, each with its table.
const LINES: [(Chart, &str); 18] = [
    (Chart::Anchor, include_str!("library/anchor.tsv")),
    (Chart::CoatsAlcazar, include_str!("library/coats-alcazar.tsv")),
    (Chart::CoatsSylko, include_str!("library/coats-sylko-usa.tsv")),
    (Chart::Dmc, include_str!("library/dmc.tsv")),
    (Chart::FilTecGlide, include_str!("library/fil-tec-glide.tsv")),
    (Chart::FlorianiPolyester, include_str!("library/floriani-polyester.tsv")),
    (Chart::GunoldPolyester, include_str!("library/gunold-polyester.tsv")),
    (
        Chart::GutermannCreativDekor,
        include_str!("library/gutermann-creativ-dekor.tsv"),
    ),
    (Chart::Hemingworth, include_str!("library/hemingworth.tsv")),
    (Chart::MadeiraBurmilana, include_str!("library/madeira-burmilana.tsv")),
    (Chart::MadeiraRayon, include_str!("library/madeira-rayon.tsv")),
    (Chart::MarathonPolyester, include_str!("library/marathon-polyester.tsv")),
    (Chart::MarathonRayon, include_str!("library/marathon-rayon.tsv")),
    (Chart::MettlerPolySheen, include_str!("library/mettler-poly-sheen.tsv")),
    (
        Chart::RobisonAntonPolyester,
        include_str!("library/robison-anton-polyester.tsv"),
    ),
    (
        Chart::SimthreadPolyester,
        include_str!("library/simthread-polyester.tsv"),
    ),
    (Chart::SulkyPolyester, include_str!("library/sulky-polyester.tsv")),
    (
        Chart::WonderFilPolyester,
        include_str!("library/wonderfil-polyester.tsv"),
    ),
];

/// Isacord Polyester as the library has it: for the names of the
/// threads the engine's own chart only numbers, and the threads it
/// lacks.
const ISACORD_POLYESTER: &str = include_str!("library/isacord-polyester.tsv");

/// Madeira Polyneon as the library has it: for the names of its
/// threads, which Madeira's card only numbers.
const MADEIRA_POLYNEON: &str = include_str!("library/madeira-polyneon.tsv");

/// A table's threads, in the table's order. A line that isn't a thread
/// (the first, which says where the table is from; an empty one; one
/// with no color to read) is passed over.
fn read(table: &'static str) -> Vec<Row> {
    let thread = |line: &'static str| -> Option<Row> {
        let mut parts = line.split('\t');
        let (number, name, color) = (parts.next()?.trim(), parts.next()?.trim(), parts.next()?.trim());
        let color = (color.len() == 6)
            .then(|| u32::from_str_radix(color, 16).ok())
            .flatten()?;
        (!number.is_empty()).then_some((color, number, name))
    };
    table
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(thread)
        .collect()
}

/// A line's threads, where the library has the line whole. Read once.
pub fn line(chart: Chart) -> Option<&'static [Row]> {
    static READ: OnceLock<Vec<(Chart, Vec<Row>)>> = OnceLock::new();
    let lines = READ.get_or_init(|| LINES.iter().map(|(chart, table)| (*chart, read(table))).collect());
    lines
        .iter()
        .find(|(line, _)| *line == chart)
        .map(|(_, threads)| threads.as_slice())
}

/// A number as it's compared: "0700" and "700" are one.
fn plain(number: &str) -> &str {
    let plain = number.trim().trim_start_matches('0');
    if plain.is_empty() { "0" } else { plain }
}

/// The name the table gives each of `threads` that has none, by its
/// number; and after them the table's threads that aren't among them.
/// In the numbers' order.
fn filled(threads: &[Row], table: &'static str, with_more: bool) -> Vec<Row> {
    let table = read(table);
    let named = |number: &str| table.iter().find(|thread| plain(thread.1) == plain(number));
    let mut whole: Vec<Row> = (threads.iter())
        .map(|&(color, number, name)| match named(number) {
            Some(thread) if name.is_empty() => (color, number, thread.2),
            _ => (color, number, name),
        })
        .collect();
    if with_more {
        let more = (table.iter()).filter(|thread| threads.iter().all(|had| plain(had.1) != plain(thread.1)));
        whole.extend(more.copied());
    }
    whole.sort_by(|one, other| (plain(one.1).len(), plain(one.1)).cmp(&(plain(other.1).len(), plain(other.1))));
    whole
}

/// Isacord Polyester whole: the engine's own chart with each thread's
/// name, and the threads only the library has.
pub fn isacord(own: &[Row]) -> Vec<Row> {
    filled(own, ISACORD_POLYESTER, true)
}

/// Madeira Polyneon's threads, each with its name where the library
/// has one for its number.
pub fn madeira(own: &[Row]) -> Vec<Row> {
    filled(own, MADEIRA_POLYNEON, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_is_read_a_thread_a_line() {
        let threads =
            read("# Where it's from\n0010\tSilky White\tFFFFFA\n\n700\t\t0A0B0C\nno color\tRed\n12\tRed\tzzzzzz\n");
        assert_eq!(threads, [(0xFFFFFA, "0010", "Silky White"), (0x0A0B0C, "700", "")]);
        // Every table is read whole: a thread for each line but the first.
        for (chart, table) in LINES {
            let threads = line(chart).expect("its threads");
            assert_eq!(threads.len(), table.lines().count() - 1, "{}", chart.name());
            assert!(table.starts_with("# "), "{}", chart.name());
        }
    }

    #[test]
    fn a_chart_is_given_the_tables_names_and_the_threads_it_lacks() {
        let own = [
            (0x111111, "0020", ""),
            (0x222222, "0101", "Its own"),
            (0x333333, "9999", ""),
        ];
        let table =
            "# From\n0020\tBlack\t000000\n101\tEggshell\tFFFFF5\n0003\tGhost White\tE9E8DE\n1055\tBark\t996633\n";
        let whole = filled(&own, table, true);
        assert_eq!(
            whole,
            [
                (0xE9E8DE, "0003", "Ghost White"),
                (0x111111, "0020", "Black"),
                (0x222222, "0101", "Its own"),
                (0x996633, "1055", "Bark"),
                (0x333333, "9999", ""),
            ]
        );
        assert_eq!(filled(&own, table, false).len(), 3);
    }
}
