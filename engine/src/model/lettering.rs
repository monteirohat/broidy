//! Lettering: the words an object's outline was set from, kept so they
//! can be set again.

use crate::geom::{Path, Point, Transform};
use serde::{Deserialize, Serialize};

fn line_spacing() -> f64 {
    1.2
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn is_false(v: &bool) -> bool {
    !*v
}

fn unstretched() -> (f64, f64) {
    (1.0, 1.0)
}

fn is_unstretched(v: &(f64, f64)) -> bool {
    *v == unstretched()
}

fn is_level(v: &Baseline) -> bool {
    *v == Baseline::Level
}

/// Which end of a line of lettering stays put as its words change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    /// Each line starts at the same place.
    #[default]
    Start,
    /// Each line is centred on the same place.
    Middle,
    /// Each line ends at the same place.
    End,
}

/// More room before one character than the font and the spacing give it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kern {
    /// Which character: the text's first is 0, and every character
    /// counts, a line break too.
    pub at: usize,
    /// How much more room, mm; less, when negative.
    pub by: f64,
}

/// What a lettering's lines stand on.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Baseline {
    /// A level line.
    #[default]
    Level,
    /// Round a circle, each letter upright on it. The first line touches
    /// the level line where it's set and bends away to both sides.
    Arc {
        /// The circle's radius, mm: over the top of a circle below when
        /// it's positive, round the bottom of one above when negative.
        radius: f64,
    },
    /// Along a line that was drawn (the first, when a path has several),
    /// each letter upright on it; past the ends of an open line the
    /// lettering goes straight on. Further lines of text are set beneath.
    Along {
        /// The line, where it lies before the lettering's placement.
        line: Path,
        /// Where along the line the lettering starts (or is centred, or
        /// ends, as it's aligned): 0 at the line's start to 1 at its end.
        #[serde(default, skip_serializing_if = "is_zero")]
        start: f64,
        /// When given, the lettering is spread out (or drawn together)
        /// to go from `start` to here, however it's aligned. Round a
        /// closed line it goes on from `start`, past the line's own
        /// start if this is before it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        end: Option<f64>,
        /// On the line's other side, and so read the other way along it.
        #[serde(default, skip_serializing_if = "is_false")]
        flip: bool,
    },
}

/// Words set in a font. An object that has them has their outline as its
/// path: the path is what's sewn, and these are what it's set again from
/// when the words, the font or the size change (see [`crate::text`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lettering {
    /// The words. A line break starts a new line.
    pub text: String,
    /// The font's family, by name.
    pub font: String,
    /// The font's size, mm: about the height of a line.
    pub size: f64,
    /// More room (or with a negative number, less) between letters, mm.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub letter_spacing: f64,
    /// From one line to the next, in sizes.
    #[serde(default = "line_spacing")]
    pub line_spacing: f64,
    #[serde(default)]
    pub align: Align,
    /// In the family's bold face; made bolder from the plain one when
    /// the family has none.
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
    /// In the family's italic face; slanted from the upright one when
    /// the family has none.
    #[serde(default, skip_serializing_if = "is_false")]
    pub italic: bool,
    /// How many times as wide, and as tall, the letters are as the font
    /// draws them. Lines are as much further apart as the letters are
    /// taller; the room added between letters stays as it's given.
    #[serde(default = "unstretched", skip_serializing_if = "is_unstretched")]
    pub stretch: (f64, f64),
    /// Room added or taken away before single characters.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kerning: Vec<Kern>,
    /// What the lines stand on.
    #[serde(default, skip_serializing_if = "is_level")]
    pub baseline: Baseline,
    /// Where the lettering has been put since it was set: its first
    /// line's start (or middle, or end) is set at the origin, level, and
    /// this is every move, turn and stretch after. (Turned over, it
    /// reads as in a mirror.)
    #[serde(default)]
    pub placement: Transform,
    /// What the thread does between one letter and the next, where it
    /// isn't left to the planner (see [`Lettering::link`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<LetterLink>,
    /// Where its satin columns meet, set by hand, kept with the letters
    /// they're in as it's set again (see [`crate::text::keep_joins`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joins: Vec<LetterJoin>,
}

/// A join of a lettering's satin columns set by hand (see
/// [`crate::model::Join`]), kept with the letter it's in: set again,
/// the lettering has it where it was in that letter, for as long as
/// it's the same letter in the same place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LetterJoin {
    /// The letter it's in: counted as a link's are, from 0 along each
    /// line as they stand on it, line after line.
    pub letter: usize,
    /// What the letter says: where another comes in its place, the
    /// join is let go.
    pub says: String,
    /// Its two ends, where they are in the letter: each as shares of how
    /// wide the letter is along its line, from where it starts, and of
    /// how far it goes from its foot to its head, from its foot.
    pub ends: [(f64, f64); 2],
}

/// What the thread does between two letters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Link {
    /// It's cut.
    Trim,
    /// The needle is carried over without sewing, and the thread left
    /// lying across to be snipped by hand.
    Jump,
    /// It's sewn across in running stitches.
    Run,
}

/// What the thread does after one letter of a lettering, on its way to
/// the next.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LetterLink {
    /// The letter it's after: letters are counted from 0 along each
    /// line as they stand on it, line after line.
    pub after: usize,
    pub how: Link,
    /// A line between that letter and the next, as the lettering is
    /// set and before it's put in place: thread that crosses it is
    /// going from the one to the other. Found when the lettering is
    /// set (see [`crate::text::reset`]); until then the link does
    /// nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate: Option<(Point, Point)>,
}

/// How words are put in capitals and small letters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Case {
    /// ALL IN CAPITALS.
    Upper,
    /// all in small letters.
    Lower,
    /// A Capital To Start Each Word.
    Title,
    /// A capital to start each sentence. And each line.
    Sentence,
}

impl Lettering {
    /// Puts the words in `case`. Room given before single characters
    /// stays before the same ones, where one letter becomes two (a ß
    /// in capitals is SS). Whether the words changed: where they did,
    /// they're to be set again (see [`crate::text::reset`]).
    pub fn set_case(&mut self, case: Case) -> bool {
        let mut words = String::with_capacity(self.text.len());
        // Where each character now is, counted in characters.
        let mut now: Vec<usize> = Vec::new();
        let mut count = 0;
        // Whether the next letter starts a word, and a sentence.
        let (mut word, mut sentence) = (true, true);
        for c in self.text.chars() {
            let capital = match case {
                Case::Upper => true,
                Case::Lower => false,
                Case::Title => word,
                Case::Sentence => sentence,
            };
            now.push(count);
            let before = words.len();
            if capital {
                words.extend(c.to_uppercase());
            } else {
                words.extend(c.to_lowercase());
            }
            count += words[before..].chars().count();
            if c.is_alphanumeric() {
                (word, sentence) = (false, false);
            } else {
                // (An apostrophe is inside its word: don't, o'clock.)
                word |= !matches!(c, '\'' | '’');
                sentence |= matches!(c, '.' | '!' | '?' | '…' | '\n');
            }
        }
        if words == self.text {
            return false;
        }
        for kern in &mut self.kerning {
            kern.at = now.get(kern.at).copied().unwrap_or(kern.at);
        }
        self.text = words;
        true
    }

    /// Has it say `words` in place of its own. Room given before single
    /// characters stays with the pair of characters it's between: the
    /// same two, side by side still, have it wherever they now are
    /// among the words (typed before, they're further along; taken
    /// away before, nearer the start); a pair one of which is gone, or
    /// with something now between the two, has it no more. Which
    /// characters are the same goes by what the old words and the new
    /// start with alike and end with alike, and between those by the
    /// most characters the two have in the same order. They're to be
    /// set again after (see [`crate::text::reset`]).
    pub fn reword(&mut self, words: &str) {
        if words == self.text {
            return;
        }
        let was: Vec<char> = self.text.chars().collect();
        let now: Vec<char> = words.chars().collect();
        let ahead = was.iter().zip(&now).take_while(|(a, b)| a == b).count();
        let after = (was[ahead..].iter().rev())
            .zip(now[ahead..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        // Where each character of the old words is in the new, where
        // it's there.
        let mut there: Vec<Option<usize>> = vec![None; was.len()];
        for (i, place) in there.iter_mut().enumerate().take(ahead) {
            *place = Some(i);
        }
        for back in 1..=after {
            there[was.len() - back] = Some(now.len() - back);
        }
        let (old, new) = (&was[ahead..was.len() - after], &now[ahead..now.len() - after]);
        // (Between the two: the longest run of characters both have in
        // order. Words too long to be worth it keep the ends alone.)
        if !old.is_empty() && !new.is_empty() && old.len() * new.len() <= 4_000_000 {
            let wide = new.len() + 1;
            let mut most = vec![0u32; (old.len() + 1) * wide];
            for i in (0..old.len()).rev() {
                for j in (0..new.len()).rev() {
                    most[i * wide + j] = if old[i] == new[j] {
                        most[(i + 1) * wide + j + 1] + 1
                    } else {
                        most[(i + 1) * wide + j].max(most[i * wide + j + 1])
                    };
                }
            }
            let (mut i, mut j) = (0, 0);
            while i < old.len() && j < new.len() {
                if old[i] == new[j] {
                    there[ahead + i] = Some(ahead + j);
                    (i, j) = (i + 1, j + 1);
                } else if most[(i + 1) * wide + j] >= most[i * wide + j + 1] {
                    i += 1;
                } else {
                    j += 1;
                }
            }
        }
        let place = |at: usize| there.get(at).copied().flatten();
        self.kerning.retain_mut(|kern| {
            let pair = (kern.at.checked_sub(1).and_then(place)).zip(place(kern.at));
            match pair {
                Some((before, at)) if before + 1 == at => {
                    kern.at = at;
                    true
                }
                _ => false,
            }
        });
        self.text = words.to_string();
    }

    /// What's been said the thread does after letter `after` on its way
    /// to the next: None, where it's left to the planner.
    pub fn linked(&self, after: usize) -> Option<Link> {
        (self.links.iter())
            .find(|link| link.after == after)
            .map(|link| link.how)
    }

    /// Says what the thread does after letter `after` on its way to the
    /// next (None: left to the planner again). It's so once the
    /// lettering is set again (see [`crate::text::reset`]), and for as
    /// long as there's such a letter with another after it.
    pub fn link(&mut self, after: usize, how: Option<Link>) {
        self.links.retain(|link| link.after != after);
        if let Some(how) = how {
            self.links.push(LetterLink { after, how, gate: None });
            self.links.sort_by_key(|link| link.after);
        }
    }

    /// How much more room there is before character `at` than the font
    /// and the spacing give it, mm: none, where none was given.
    pub fn kern(&self, at: usize) -> f64 {
        (self.kerning.iter())
            .filter(|kern| kern.at == at)
            .map(|kern| kern.by)
            .sum()
    }

    /// Gives character `at` so much more room before it (less, when
    /// negative), in place of what it was given: to a hundredth of a
    /// millimetre. Next to none (under 0.005 mm), or before the first
    /// character, which has nothing before it to be further from, takes
    /// away what it had. It's so once the lettering is set again (see
    /// [`crate::text::reset`]).
    pub fn set_kern(&mut self, at: usize, by: f64) {
        self.kerning.retain(|kern| kern.at != at);
        if at > 0 && by.is_finite() && by.abs() >= 0.005 {
            self.kerning.push(Kern {
                at,
                by: (by * 100.0).round() / 100.0,
            });
            self.kerning.sort_by_key(|kern| kern.at);
        }
    }

    /// Takes what its placement has made of its size into the lettering
    /// itself: resized evenly (its width and its height within a
    /// hundredth of each other), its font is that much larger or
    /// smaller, and so are the room between its letters and the arc or
    /// the line it stands on; stretched one way more than the other,
    /// its letters are that much wider and taller ([`Lettering::stretch`]).
    /// The placement is left to move and turn it, and no more, and the
    /// lettering set again (see [`crate::text::reset`]) is where and as
    /// large as it was: so its size and its width are what they're seen
    /// to be, to be shown and set otherwise. (Letters stretched round an
    /// arc keep the arc, and stand a little otherwise on it.)
    ///
    /// False, with nothing changed, of a placement that doesn't resize
    /// it, or one that would take the font past the sizes there are
    /// (1 to 500 mm) or the letters past a tenth or ten times their
    /// shape.
    pub fn take_size(&mut self) -> bool {
        let placed = self.placement;
        let across = placed.a.hypot(placed.b);
        let up = placed.determinant().abs() / across;
        if !(across.is_finite() && up.is_finite() && across > 1e-9 && up > 1e-9) {
            return false;
        }
        if (across - 1.0).abs() < 1e-9 && (up - 1.0).abs() < 1e-9 {
            return false;
        }
        let even = (across - up).abs() <= 0.01 * across.max(up);
        let (wide, tall) = if even { (across, across) } else { (across, up) };
        if even {
            let size = self.size * across;
            if !(1.0..=500.0).contains(&size) {
                return false;
            }
            self.size = size;
        } else {
            let stretch = (self.stretch.0 * wide, self.stretch.1 * tall);
            let shaped = |times: f64| (0.1..=10.0).contains(&times);
            if !(shaped(stretch.0) && shaped(stretch.1)) {
                return false;
            }
            self.stretch = stretch;
        }
        self.letter_spacing *= wide;
        for kern in &mut self.kerning {
            kern.by *= wide;
        }
        match &mut self.baseline {
            Baseline::Level => {}
            Baseline::Arc { radius } => {
                if even {
                    *radius *= across;
                }
            }
            Baseline::Along { line, .. } => *line = line.transformed(Transform::scale(wide, tall)),
        }
        // (Links between letters are placed anew when it's set again.)
        self.placement = placed.then_first(Transform::scale(1.0 / wide, 1.0 / tall));
        true
    }

    /// `text` in the font `font` at `size` mm, in the middle of the hoop.
    pub fn new(text: impl Into<String>, font: impl Into<String>, size: f64) -> Lettering {
        Lettering {
            text: text.into(),
            font: font.into(),
            size,
            letter_spacing: 0.0,
            line_spacing: line_spacing(),
            align: Align::Middle,
            bold: false,
            italic: false,
            stretch: unstretched(),
            kerning: Vec::new(),
            baseline: Baseline::Level,
            placement: Transform::default(),
            links: Vec::new(),
            joins: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_room_before_a_character_stays_with_its_pair_as_the_words_change() {
        // "AVA", the A after the V a millimetre and a half nearer it.
        let reworded = |from: &str, kerned: &[(usize, f64)], to: &str| {
            let mut words = Lettering::new(from, "a font", 10.0);
            for &(at, by) in kerned {
                words.set_kern(at, by);
            }
            words.reword(to);
            assert_eq!(words.text, to);
            (words.kerning.iter())
                .map(|kern| (kern.at, kern.by))
                .collect::<Vec<_>>()
        };
        let pair = [(2, -1.5)];
        // Typed after it, before it, and taken away before it: the same
        // V and A.
        assert_eq!(reworded("AVA", &pair, "AVA!"), [(2, -1.5)]);
        assert_eq!(reworded("AVA", &pair, "LAVA"), [(3, -1.5)]);
        assert_eq!(reworded("AVA", &pair, "VA"), [(1, -1.5)]);
        assert_eq!(reworded("AVA", &pair, "A\nVA"), [(3, -1.5)]);
        // At both ends at once, as words typed on the cloth are taken;
        // and a letter the same as its neighbour.
        assert_eq!(reworded("AVA", &pair, "LAVA!"), [(3, -1.5)]);
        assert_eq!(reworded("AVA", &pair, "AAVA"), [(3, -1.5)]);
        assert_eq!(reworded("AVA", &pair, "A LAVA LAMP"), [(5, -1.5)]);
        // Something between the two, one of them another letter or
        // gone, other words altogether: the pair's no more.
        assert_eq!(reworded("AVA", &pair, "AV A"), []);
        assert_eq!(reworded("AVA", &pair, "AVX"), []);
        assert_eq!(reworded("AVA", &pair, "AWA"), []);
        assert_eq!(reworded("AVA", &pair, "AA"), []);
        assert_eq!(reworded("AVA", &pair, "Tom"), []);
        // Each pair by itself: one kept where it is, one further along,
        // one parted.
        assert_eq!(
            reworded("WAVE To", &[(1, -0.8), (3, 0.4), (6, -1.0)], "WAVES T o"),
            [(1, -0.8), (3, 0.4)]
        );
        // The same words: nothing to do.
        assert_eq!(reworded("AVA", &pair, "AVA"), [(2, -1.5)]);
    }

    #[test]
    fn words_are_put_in_capitals_and_small_letters() {
        let cased = |text: &str, case: Case| {
            let mut words = Lettering::new(text, "a font", 10.0);
            words.set_case(case);
            words.text
        };
        assert_eq!(cased("São João d'Ávila", Case::Upper), "SÃO JOÃO D'ÁVILA");
        assert_eq!(cased("São João", Case::Lower), "são joão");
        assert_eq!(
            cased("it's a well-kept\nSECRET", Case::Title),
            "It's A Well-Kept\nSecret"
        );
        assert_eq!(
            cased("HELLO there. how ARE you?\nfine", Case::Sentence),
            "Hello there. How are you?\nFine"
        );

        // As they are already, nothing changes.
        let mut words = Lettering::new("HI", "a font", 10.0);
        assert!(!words.set_case(Case::Upper) && words.set_case(Case::Lower));

        // Room before a character stays before it where a letter ahead
        // of it becomes two.
        let mut words = Lettering::new("Straße 7", "a font", 10.0);
        words.kerning = vec![Kern { at: 4, by: 1.0 }, Kern { at: 7, by: 2.0 }];
        assert!(words.set_case(Case::Upper));
        assert_eq!(words.text, "STRASSE 7");
        assert_eq!(words.kerning, vec![Kern { at: 4, by: 1.0 }, Kern { at: 8, by: 2.0 }]);
    }
}
