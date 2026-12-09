//! One design sewn many times over, each with someone's name in it:
//! the names read from a list, each put in place of a lettering's
//! words, and what's wrong with any of them said before it's sewn.

use super::{Fonts, StandIn, TextError, reset, set_all, stand_ins};
use crate::checks::{CAPITALS, SMALLEST_LETTERS};
use crate::model::{Design, ObjectId};

/// The columns of a list that names are looked for in, as they're
/// headed (in any case): the first there is of these.
const HEADINGS: [&str; 8] = [
    "name",
    "names",
    "text",
    "personalization",
    "personalisation",
    "nome",
    "nomes",
    "texto",
];
/// A column that says what was chosen of each thing an order could
/// vary in, a name among them ("Size:M, Personalization:Ana").
const CHOICES: &str = "variations";

/// The rows of a list kept as text, each row its cells: commas,
/// semicolons or tabs between cells (whichever the first row has most
/// of), a cell in quotes where it has one of those or a line break in
/// it, and a quote in such a cell written twice.
fn rows(list: &str) -> Vec<Vec<String>> {
    let list = list.trim_start_matches('\u{feff}');
    let first = list.lines().next().unwrap_or_default();
    let between = [',', ';', '\t']
        .into_iter()
        .max_by_key(|&c| (first.matches(c).count(), c == ','))
        .unwrap_or(',');
    let mut rows: Vec<Vec<String>> = Vec::new();
    let (mut row, mut cell, mut quoted) = (Vec::new(), String::new(), false);
    let mut letters = list.chars().peekable();
    while let Some(c) = letters.next() {
        match c {
            '"' if quoted && letters.peek() == Some(&'"') => {
                cell.push('"');
                letters.next();
            }
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() => quoted = true,
            c if c == between && !quoted => row.push(std::mem::take(&mut cell)),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows.retain(|row| row.iter().any(|cell| !cell.trim().is_empty()));
    rows
}

/// A name as it's sewn: no room at its ends, and one space where there
/// were several.
fn tidy(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The name in a cell of things chosen ("Size:M, Personalization:Ana
/// Lima" is Ana Lima), where there is one.
fn chosen(cell: &str) -> Option<String> {
    let mut name: Option<String> = None;
    for part in cell.split(',') {
        match part.split_once(':') {
            Some((what, value)) if HEADINGS.contains(&what.trim().to_lowercase().as_str()) => {
                name = Some(value.to_string());
            }
            // (Another thing chosen: the name has ended.)
            Some(_) if name.is_some() => break,
            // A comma in the name itself.
            None => {
                if let Some(name) = &mut name {
                    *name += ",";
                    *name += part;
                }
            }
            Some(_) => {}
        }
    }
    name
}

/// The names in a list kept as text (a spreadsheet saved as CSV, or a
/// name to a line), in its order, tidied, a name that's there twice
/// kept twice.
///
/// They're those of the column headed Name or Text (or Personalization,
/// as a shop's list of orders has it; in any case), or those found in a
/// column of Variations ("Personalization:Ana"). A list with no such
/// heading is its first column, top row and all.
pub fn read_names(list: &str) -> Vec<String> {
    let rows = rows(list);
    let Some(top) = rows.first() else {
        return Vec::new();
    };
    let headed = |heading: &str| top.iter().position(|cell| cell.trim().to_lowercase() == heading);
    let names: Vec<String> = if let Some(column) = HEADINGS.iter().find_map(|heading| headed(heading)) {
        (rows[1..].iter()).filter_map(|row| row.get(column).cloned()).collect()
    } else if let Some(column) = headed(CHOICES) {
        (rows[1..].iter()).filter_map(|row| chosen(row.get(column)?)).collect()
    } else {
        rows.iter().filter_map(|row| row.first().cloned()).collect()
    };
    names
        .iter()
        .map(|name| tidy(name))
        .filter(|name| !name.is_empty())
        .collect()
}

/// A letter as the plain letters a file's name is kept to.
fn plain(c: char) -> Option<&'static str> {
    Some(match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
        'ç' | 'ć' | 'č' => "c",
        'ď' | 'đ' => "d",
        'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => "e",
        'ğ' => "g",
        'í' | 'ì' | 'î' | 'ï' | 'ī' | 'į' | 'ı' => "i",
        'ł' | 'ľ' => "l",
        'ñ' | 'ń' | 'ň' => "n",
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => "o",
        'ř' => "r",
        'ś' | 'š' | 'ş' | 'ș' => "s",
        'ť' | 'ț' => "t",
        'ú' | 'ù' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' | 'ų' => "u",
        'ý' | 'ÿ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        'ß' => "ss",
        'æ' => "ae",
        'œ' => "oe",
        'þ' => "th",
        _ => return None,
    })
}

/// A name for each name's file, without its ending: only the letters,
/// digits and hyphens every machine and memory stick reads (an accented
/// letter is the letter, what else there is a hyphen), and no two the
/// same: the second Ana is `Ana-2`.
pub fn file_names(names: &[String]) -> Vec<String> {
    let mut given: Vec<String> = Vec::with_capacity(names.len());
    for name in names {
        let mut file = String::new();
        for c in name.chars() {
            if c.is_ascii_alphanumeric() {
                file.push(c);
                continue;
            }
            let small: Vec<char> = c.to_lowercase().collect();
            match small.as_slice() {
                [one] if plain(*one).is_some() => {
                    let letters = plain(*one).unwrap_or_default();
                    if c.is_uppercase() {
                        // (Its first a capital: Ærø is Aero.)
                        file.extend(letters[..1].chars().flat_map(char::to_uppercase));
                        file += &letters[1..];
                    } else {
                        file += letters;
                    }
                }
                _ if !file.is_empty() && !file.ends_with('-') => file.push('-'),
                _ => {}
            }
        }
        let file = file.trim_end_matches('-');
        let file = if file.is_empty() { "name" } else { file };
        // (Told apart whatever their case: not every disk does.)
        let taken = |file: &str| given.iter().any(|g| g.eq_ignore_ascii_case(file));
        let mut own = file.to_string();
        let mut count = 1;
        while taken(&own) {
            count += 1;
            own = format!("{file}-{count}");
        }
        given.push(own);
    }
    given
}

/// How names are put in a design.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Names {
    /// The lettering each name takes the place of. None: the first
    /// lettering the design sews.
    pub object: Option<ObjectId>,
    /// A name that comes out wider than the words it's in place of is
    /// set smaller, to their width: for a name that goes in a frame, or
    /// between other things. Otherwise every name is the size the words
    /// were.
    pub keep_width: bool,
}

/// What's wrong with a name once it's in the design.
#[derive(Clone, Debug, PartialEq)]
pub enum NameIssue {
    /// It reaches outside the hoop, by this much, mm.
    OutsideHoop { by: f64 },
    /// Its capitals are this tall, mm: too small to read once sewn.
    Small { height: f64 },
    /// The font hasn't these of its letters (see [`StandIn`]).
    Lacking(Vec<StandIn>),
    /// The font has none of its letters: there's nothing of it to sew.
    Blank,
}

/// A design with a name in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Named {
    pub name: String,
    /// What to call its file, without the ending (see [`file_names`]).
    pub file: String,
    /// The design. None, of a name with nothing to sew.
    pub design: Option<Design>,
    pub issues: Vec<NameIssue>,
}

/// Why names couldn't be put in a design at all.
#[derive(Clone, Debug, PartialEq)]
pub enum NamesError {
    /// There's no lettering to put them in.
    NoLettering,
    /// The lettering can't be set, whatever the name (its font isn't
    /// here).
    Text(TextError),
}

impl std::fmt::Display for NamesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NamesError::NoLettering => write!(f, "there's no lettering in the design to put a name in"),
            NamesError::Text(why) => why.fmt(f),
        }
    }
}

impl std::error::Error for NamesError {}

/// A design for each of `names`: `design` with the name in place of a
/// lettering's words (see [`Names`]), set in the same font and put
/// where the words were, and what's wrong with each (see
/// [`NameIssue`]).
///
/// Room given before single letters of the words, and what their
/// thread was told to do between two of them, were for those letters:
/// a name has neither.
pub fn named(design: &Design, names: &[String], fonts: &Fonts, how: &Names) -> Result<Vec<Named>, NamesError> {
    let object = match how.object {
        Some(id) => design.object(id).filter(|o| o.lettering.is_some()),
        None => design.sewn().find(|o| o.lettering.is_some()),
    };
    let (Some(object), Some(words)) = (object, object.and_then(|o| o.lettering.as_ref())) else {
        return Err(NamesError::NoLettering);
    };
    let id = object.id;
    // How wide the words are as they're set, before they're put in place.
    let width = |lettering: &crate::model::Lettering| {
        set_all(lettering, fonts).map(|set| set.outline.tight_bounds().width().max(0.0))
    };
    let room = width(words).map_err(NamesError::Text)?;
    let files = file_names(names);
    let mut made = Vec::with_capacity(names.len());
    for (name, file) in names.iter().zip(files) {
        let mut issues = Vec::new();
        let mut lettering = words.clone();
        lettering.text = name.clone();
        lettering.kerning.clear();
        lettering.links.clear();
        if how.keep_width {
            let wide = width(&lettering).map_err(NamesError::Text)?;
            if wide > room && room > 0.0 {
                let smaller = room / wide;
                lettering.size = (lettering.size * smaller).max(1.0);
                lettering.letter_spacing *= smaller;
            }
        }
        let lacking = stand_ins(&lettering, fonts).map_err(NamesError::Text)?;
        if !lacking.is_empty() {
            issues.push(NameIssue::Lacking(lacking));
        }
        let mut own = design.clone();
        let Some(object) = own.object_mut(id) else { continue };
        if object.name == words.text.lines().next().unwrap_or_default() {
            object.name = name.clone();
        }
        let height = lettering.size * lettering.stretch.1.abs() * lettering.placement.mean_scale() * CAPITALS;
        object.lettering = Some(lettering);
        let design = match reset(object, fonts) {
            Ok(()) => {
                let (bounds, hoop) = (object.bounds(), own.hoop.rect());
                let by = (hoop.min.x - bounds.min.x)
                    .max(hoop.min.y - bounds.min.y)
                    .max(bounds.max.x - hoop.max.x)
                    .max(bounds.max.y - hoop.max.y);
                if by > 1e-6 {
                    issues.push(NameIssue::OutsideHoop { by });
                }
                if height < SMALLEST_LETTERS {
                    issues.push(NameIssue::Small { height });
                }
                Some(own)
            }
            Err(TextError::Blank) => {
                issues.push(NameIssue::Blank);
                None
            }
            Err(why) => return Err(NamesError::Text(why)),
        };
        made.push(Named {
            name: name.clone(),
            file,
            design,
            issues,
        });
    }
    Ok(made)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, Rect, Transform, pt};
    use crate::model::{Color, FillStitch, Hoop, Kern, Lettering, Object, Stitch};
    use crate::text::{object, testing};

    fn list(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn names_are_read_from_the_column_that_has_them() {
        // A column headed for them, among others; a cell in quotes with
        // a comma, a quote and a line break in it.
        let orders = "Order,Name,Size\r\n1,  Ana   Lima ,M\r\n2,\"O\"\"Neil, Jr\",L\r\n3,,S\r\n4,\"Mary\nJane\",M\r\n";
        assert_eq!(read_names(orders), list(&["Ana Lima", "O\"Neil, Jr", "Mary Jane"]));
        // Semicolons between cells, as a spreadsheet writes where the
        // comma is the decimal point; the heading in any case.
        assert_eq!(
            read_names("id;NOME;preço\n1;João;9,90\n2;Zoë;12,00"),
            list(&["João", "Zoë"])
        );
        // A shop's orders: what was chosen, the name among it.
        let shop = "Sale,Variations\n1,\"Size:M,Personalization:Ana Lima\"\n2,\"Personalization:Li, Wei,Color:Red\"\n3,Size:S\n";
        assert_eq!(read_names(shop), list(&["Ana Lima", "Li, Wei"]));
        // No heading: a name to a line, the first too, twice if twice.
        assert_eq!(read_names("\u{feff}Ana\n\nBia\nAna\n"), list(&["Ana", "Bia", "Ana"]));
        assert!(read_names("").is_empty() && read_names(" \n ,\n").is_empty());
    }

    #[test]
    fn each_name_has_a_file_name_of_its_own_in_plain_letters() {
        let names = list(&["João", "Ana Lima", "ana lima", "Zoë & Ærø!", "愛", "Ana-Lima", "O'Neil"]);
        assert_eq!(
            file_names(&names),
            list(&[
                "Joao",
                "Ana-Lima",
                "ana-lima-2",
                "Zoe-Aero",
                "name",
                "Ana-Lima-3",
                "O-Neil"
            ])
        );
    }

    /// A badge: a frame, and a name in it 10 mm tall.
    fn badge() -> (Design, ObjectId) {
        let fonts = testing::fonts();
        let mut d = Design::new("badge");
        d.hoop = Hoop::new(100.0, 100.0);
        d.add(Object::new(
            Path::rect(Rect::new(pt(-40.0, -20.0), pt(40.0, 20.0))),
            Stitch::Fill(FillStitch::default()),
            Color::WHITE,
        ));
        let mut words = Lettering::new("NAME", "Graduate", 10.0);
        words.placement = Transform::translate(pt(0.0, 5.0));
        words.kerning = vec![Kern { at: 1, by: 2.0 }];
        let id = d.add(object(words, &fonts, Color::BLACK).unwrap());
        (d, id)
    }

    #[test]
    fn a_design_is_made_for_each_name() {
        let fonts = testing::fonts();
        let (badge, id) = badge();
        let names = list(&["ANA", "BARTHOLOMEW JONES", "ANA"]);
        let made = named(&badge, &names, &fonts, &Names::default()).unwrap();
        assert_eq!(made.len(), 3);
        assert_eq!((made[0].file.as_str(), made[2].file.as_str()), ("ANA", "ANA-2"));
        // The name in place of the words, in the middle where they
        // were, the rest of the design as it was.
        let ana = made[0].design.as_ref().unwrap();
        let sewn = ana.object(id).unwrap();
        let words = sewn.lettering.as_ref().unwrap();
        assert_eq!(
            (words.text.as_str(), sewn.name.as_str(), words.size),
            ("ANA", "ANA", 10.0)
        );
        assert!(words.kerning.is_empty());
        assert!(sewn.bounds().center().x.abs() < 0.5 && sewn.path != badge.object(id).unwrap().path);
        assert_eq!(ana.objects[0], badge.objects[0]);
        assert_eq!(made[0].issues, vec![]);
        // A long one at the same size is out of the hoop, and said.
        assert!(
            matches!(&made[1].issues[..], [NameIssue::OutsideHoop { by }] if *by > 5.0),
            "{:?}",
            made[1].issues
        );

        // Kept to the words' width it's set smaller: it fits, and is
        // small; a short one is the size the words were.
        let how = Names {
            object: Some(id),
            keep_width: true,
        };
        let made = named(&badge, &names, &fonts, &how).unwrap();
        let room = badge.object(id).unwrap().bounds().width();
        let long = made[1].design.as_ref().unwrap().object(id).unwrap();
        assert!(
            (long.bounds().width() - room).abs() < 0.5,
            "{} {room}",
            long.bounds().width()
        );
        assert!(
            matches!(&made[1].issues[..], [NameIssue::Small { height }] if *height < 3.0),
            "{:?}",
            made[1].issues
        );
        let short = made[0].design.as_ref().unwrap().object(id).unwrap();
        assert_eq!(short.lettering.as_ref().unwrap().size, 10.0);
    }

    #[test]
    fn names_the_font_cant_set_are_said() {
        let fonts = testing::fonts();
        let (badge, id) = badge();
        let made = named(&badge, &list(&["ANAש", "שש"]), &fonts, &Names::default()).unwrap();
        assert!(matches!(&made[0].issues[..], [NameIssue::Lacking(lacking)] if lacking.len() == 1));
        assert!(made[0].design.is_some());
        assert!(matches!(&made[1].issues[..], [NameIssue::Lacking(_), NameIssue::Blank]));
        assert!(made[1].design.is_none());

        // With no lettering, or without its font, there's nothing to do.
        let mut bare = badge.clone();
        bare.remove(id);
        assert_eq!(
            named(&bare, &list(&["ANA"]), &fonts, &Names::default()),
            Err(NamesError::NoLettering)
        );
        let frame = Names {
            object: Some(badge.objects[0].id),
            keep_width: false,
        };
        assert_eq!(
            named(&badge, &list(&["ANA"]), &fonts, &frame),
            Err(NamesError::NoLettering)
        );
        assert!(matches!(
            named(&badge, &list(&["ANA"]), &Fonts::new(), &Names::default()),
            Err(NamesError::Text(TextError::NoFont(_)))
        ));
    }
}
