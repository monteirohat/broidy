//! A color table from a file: a GIMP palette (`.gpl`), the kind
//! Inkscape, GIMP and Krita keep their swatches in, and the kind makers'
//! thread charts are passed around as.
//!
//! ```text
//! GIMP Palette
//! Name: My threads
//! Columns: 4
//! # a remark
//! 200  30  58    Red    1147
//!  29  47  95    Navy
//! ```
//!
//! (Between a color, its name and its number there, a tab.)
//!
//! After its first line, a line is the table's name (`Name:`), how many
//! columns a program shows it in (`Columns:`, which nothing here goes
//! by), a remark (`#`), or a color: red, green and blue from 0 to 255,
//! and after them what the color is called. Where what follows the
//! color is set in columns by tabs and the last of them is a number as
//! a maker gives a thread ("1147", "N-205"), that's the thread's number
//! and the rest its name.

use crate::model::Color;

/// A table of colors read from a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Palette {
    /// What the file calls it: nothing, where it doesn't say.
    pub name: String,
    pub threads: Vec<PaletteThread>,
}

/// One color of a table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteThread {
    pub color: Color,
    /// Its number in a maker's chart: nothing, where the file has none.
    pub number: String,
    pub name: String,
}

/// What a file's first line is, for it to be a table.
const FIRST: &str = "GIMP Palette";

/// Something written like a maker's number of a thread: no spaces, and
/// a digit in it.
fn is_number(text: &str) -> bool {
    !text.is_empty() && !text.contains(char::is_whitespace) && text.chars().any(|c| c.is_ascii_digit())
}

/// A line's color and what follows it: None for a line that doesn't
/// begin with three numbers from 0 to 255.
fn color_line(line: &str) -> Option<PaletteThread> {
    let mut rest = line.trim_start();
    let mut parts = [0u8; 3];
    for part in &mut parts {
        let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        *part = rest[..end].parse().ok()?;
        // (Something has to set it off from what follows.)
        let after = &rest[end..];
        if !after.is_empty() && !after.starts_with(char::is_whitespace) {
            return None;
        }
        rest = after.trim_start();
    }
    let said = rest.trim();
    let columns: Vec<&str> = said.split('\t').map(str::trim).filter(|c| !c.is_empty()).collect();
    let (number, name) = match columns.split_last() {
        Some((last, before)) if !before.is_empty() && is_number(last) => (last.to_string(), before.join(" ")),
        _ => (String::new(), columns.join(" ")),
    };
    // (A color GIMP itself didn't name.)
    let name = if name == "Untitled" { String::new() } else { name };
    Some(PaletteThread {
        color: Color::rgb(parts[0], parts[1], parts[2]),
        number,
        name,
    })
}

/// Reads a GIMP palette. None for what isn't one: a file that doesn't
/// begin as one does. (One with no colors in it is a table of none.)
pub fn read_palette(text: &str) -> Option<Palette> {
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    if lines.next()?.trim() != FIRST {
        return None;
    }
    let mut palette = Palette {
        name: String::new(),
        threads: Vec::new(),
    };
    for line in lines {
        let line = line.trim_end();
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix("Name:") {
            palette.name = name.trim().to_string();
        } else if line.starts_with("Columns:") {
            continue;
        } else if let Some(thread) = color_line(line) {
            palette.threads.push(thread);
        }
    }
    Some(palette)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gimp_palette_is_read_with_its_name_its_colors_and_what_theyre_called() {
        let text = "GIMP Palette\r\nName: My threads\r\nColumns: 4\r\n# a remark\r\n\r\n\
                    200  30  58\tRed\t1147\r\n 29  47  95 Navy blue\r\n255 255 255\r\n\
                    0 0 0\tUntitled\r\n12 34 56\tDeep\tSea\tN-205\r\n1 2 3\t2024\r\n";
        let palette = read_palette(text).unwrap();
        assert_eq!(palette.name, "My threads");
        let read: Vec<(Color, &str, &str)> = (palette.threads.iter())
            .map(|t| (t.color, t.number.as_str(), t.name.as_str()))
            .collect();
        assert_eq!(
            read,
            [
                (Color::rgb(200, 30, 58), "1147", "Red"),
                (Color::rgb(29, 47, 95), "", "Navy blue"),
                (Color::rgb(255, 255, 255), "", ""),
                (Color::rgb(0, 0, 0), "", ""),
                (Color::rgb(12, 34, 56), "N-205", "Deep Sea"),
                // (Alone after its color, it's what the color is called.)
                (Color::rgb(1, 2, 3), "", "2024"),
            ]
        );
    }

    #[test]
    fn what_isnt_a_palette_is_none_and_a_line_that_isnt_a_color_is_passed_over() {
        assert_eq!(read_palette(""), None);
        assert_eq!(read_palette("<svg/>"), None);
        assert_eq!(read_palette("Name: no first line\n1 2 3 x\n"), None);
        // With no name and no colors, it's a table of none.
        let bare = read_palette("\u{feff}GIMP Palette\n").unwrap();
        assert_eq!((bare.name.as_str(), bare.threads.len()), ("", 0));
        // Lines that aren't colors: too few numbers, one past 255, one
        // run into its name.
        let some = read_palette("GIMP Palette\n1 2\n1 2 256 over\n1 2 3x\nhello\n9 8 7 fine\n").unwrap();
        assert_eq!(some.threads.len(), 1);
        assert_eq!(
            (some.threads[0].color, some.threads[0].name.as_str()),
            (Color::rgb(9, 8, 7), "fine")
        );
    }
}
