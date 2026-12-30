//! The computer's own fonts, for the letters the interface's font hasn't.
//!
//! Inter has Latin, Greek and Cyrillic. Japanese, Korean and Chinese are
//! drawn in the font the system has for each, found as the system's own
//! programs find theirs and read where it lies: none is carried in the
//! app, which would be tens of megabytes more for each. The same letter
//! is drawn differently in each of the three (直, 骨, 门), so which
//! font comes first is said by the language spoken, and then by the one
//! the computer is set to. Anything else Inter hasn't (a design named
//! in Arabic or Thai) is in whatever font the system falls back to for
//! it.
//!
//! The system's fonts are listed the first time one is needed, which
//! takes a moment, and never where nothing asks for one.

use crate::theme::{self, BOLD, MEDIUM, SEMIBOLD};
use eframe::egui::epaint::text::VariationCoords;
use eframe::egui::{
    self, FallbackRequest, FontData, FontFamily, FontInsert, FontPriority, FontProvider, FontTweak, InsertFontFamily,
};
use fontique::{
    Attributes, Collection, CollectionOptions, FallbackKey, FontStyle, FontWeight, FontWidth, GenericFamily, Query,
    QueryFamily, QueryFont, QueryStatus, SourceCache, SourceCacheOptions,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A way of writing that needs a font of the computer's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Writing {
    Japanese,
    Korean,
    /// Chinese as it's written simplified.
    Chinese,
}

/// The writing whose font comes first in the windows opened from now
/// on, as [`Writing::ALL`] has it and one more: nought is none.
static FIRST: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

impl Writing {
    pub const ALL: [Writing; 3] = [Writing::Japanese, Writing::Korean, Writing::Chinese];

    /// The writing of a place as a computer names it ("ja-JP",
    /// "zh_CN.UTF-8"), where it's one of these. Chinese written in the
    /// traditional way (zh-TW, zh-HK, zh-Hant) is none of them: its
    /// letters are found one by one, in the font the system has for it.
    /// Where the place says which way it's written (zh-Hans-HK,
    /// zh-Hant-CN), that counts, and not where it is.
    pub fn of_locale(locale: &str) -> Option<Writing> {
        let locale = locale.to_ascii_lowercase();
        let mut parts = locale.split(['-', '_', '.', '@']);
        let language = parts.next().unwrap_or_default();
        let rest: Vec<&str> = parts.collect();
        let simplified = match () {
            () if rest.contains(&"hans") => true,
            () if rest.contains(&"hant") => false,
            () => !rest.iter().any(|part| ["tw", "hk", "mo"].contains(part)),
        };
        match language {
            "ja" => Some(Writing::Japanese),
            "ko" => Some(Writing::Korean),
            "zh" if simplified => Some(Writing::Chinese),
            _ => None,
        }
    }

    /// The writing the computer is set to.
    pub fn of_the_computer() -> Option<Writing> {
        Writing::of_locale(&sys_locale::get_locale().unwrap_or_default())
    }

    /// Letters a font of it has to have. (Chinese's first is one the
    /// other two's fonts haven't; kana, though, a Korean or a Chinese
    /// font may well have, and hangul only a Korean one.)
    pub fn letters(self) -> &'static str {
        match self {
            Writing::Japanese => "あア漢",
            Writing::Korean => "한글",
            Writing::Chinese => "这们汉",
        }
    }

    /// What the system is asked for a font by: the script, and the place
    /// that tells its fonts from the others'. (Simplified Chinese is asked
    /// for as Singapore's: the library takes "zh-CN" for no place at all,
    /// and answers with whichever font for Han it found first.)
    fn asked_by(self) -> (fontique::Script, &'static str) {
        match self {
            Writing::Japanese => (fontique::Script::from_bytes(*b"Hira"), "ja"),
            Writing::Korean => (fontique::Script::from_bytes(*b"Hang"), "ko"),
            Writing::Chinese => (fontique::Script::from_bytes(*b"Hani"), "zh-SG"),
        }
    }

    /// The interface fonts each system has for it, by name, the one its
    /// own programs use first: tried before the system is asked what it
    /// falls back to. (The Mac's PingFang is, from macOS 15 on, in a form
    /// only the Mac's own programs draw: where it can't be drawn the next
    /// is taken.)
    pub fn families(self) -> &'static [&'static str] {
        if cfg!(target_os = "macos") {
            match self {
                Writing::Japanese => &["Hiragino Sans", "Hiragino Kaku Gothic ProN"],
                Writing::Korean => &["Apple SD Gothic Neo"],
                Writing::Chinese => &["PingFang SC", "Hiragino Sans GB", "Heiti SC"],
            }
        } else if cfg!(target_os = "windows") {
            match self {
                Writing::Japanese => &["Yu Gothic UI", "Meiryo UI", "Yu Gothic", "Meiryo", "MS UI Gothic"],
                Writing::Korean => &["Malgun Gothic", "Gulim"],
                Writing::Chinese => &["Microsoft YaHei UI", "Microsoft YaHei", "SimSun"],
            }
        } else {
            match self {
                Writing::Japanese => &[
                    "Noto Sans CJK JP",
                    "Source Han Sans JP",
                    "Source Han Sans",
                    "IPAexGothic",
                    "IPAGothic",
                    "VL Gothic",
                    "TakaoGothic",
                ],
                Writing::Korean => &[
                    "Noto Sans CJK KR",
                    "Source Han Sans KR",
                    "Source Han Sans K",
                    "NanumGothic",
                    "UnDotum",
                ],
                Writing::Chinese => &[
                    "Noto Sans CJK SC",
                    "Source Han Sans SC",
                    "Source Han Sans CN",
                    "WenQuanYi Micro Hei",
                    "WenQuanYi Zen Hei",
                    "Droid Sans Fallback",
                ],
            }
        }
    }

    /// The writings a letter may be of, the likeliest first: kana are
    /// Japanese and hangul Korean; a Han letter, and the signs the three
    /// share, may be any of them. None: a letter of some other writing.
    pub fn of_letter(letter: char) -> &'static [Writing] {
        use unicode_script::{Script, UnicodeScript as _};
        match letter.script() {
            Script::Hiragana | Script::Katakana => &[Writing::Japanese],
            Script::Hangul => &[Writing::Korean],
            Script::Bopomofo => &[Writing::Chinese],
            Script::Han => &[Writing::Chinese, Writing::Japanese, Writing::Korean],
            // (Their stops, brackets and wide forms: 。「」（）：.)
            _ if matches!(letter as u32, 0x3000..=0x303F | 0x30FB..=0x30FC | 0xFE30..=0xFE4F | 0xFF00..=0xFFEF) => {
                &[Writing::Chinese, Writing::Japanese, Writing::Korean]
            }
            _ => &[],
        }
    }

    /// The family of fonts a thing is drawn in to have this writing's
    /// font first whichever comes first in the others: a language's own
    /// name among the languages to choose from. (Inter, then its font,
    /// regular.)
    pub fn family(self) -> FontFamily {
        FontFamily::Name(
            match self {
                Writing::Japanese => "japanese",
                Writing::Korean => "korean",
                Writing::Chinese => "chinese",
            }
            .into(),
        )
    }

    /// The writing a family is the own one of.
    fn of_family(family: &FontFamily) -> Option<Writing> {
        Writing::ALL.into_iter().find(|writing| writing.family() == *family)
    }

    /// Has this writing's font come first in the windows opened from now
    /// on; or, with none, the computer's own writing's.
    pub fn comes_first(writing: Option<Writing>) {
        let at = writing.and_then(|writing| Writing::ALL.iter().position(|other| *other == writing));
        FIRST.store(at.map_or(0, |at| at as u8 + 1), std::sync::atomic::Ordering::Relaxed);
    }

    /// The writing whose font comes first.
    pub fn first() -> Option<Writing> {
        let at = FIRST.load(std::sync::atomic::Ordering::Relaxed) as usize;
        at.checked_sub(1).and_then(|at| Writing::ALL.get(at).copied())
    }

    /// Whether the computer has a font for it that the app can draw.
    pub fn has_a_font(self) -> bool {
        computer().font_of(self, REGULAR).is_some()
    }

    /// The font the computer has for it, in the weight of one of the
    /// interface's families, as the font names itself: "Hiragino Sans".
    pub fn font(self, family: &FontFamily) -> Option<String> {
        (computer().font_of(self, weight_of(family))).map(|found| found.family)
    }
}

/// Whether a font a window draws with, by the name it goes by there
/// (its family, its weight, where it is: "Hiragino Sans 400: 4 at 0"),
/// is of a family of the computer's: of "Hiragino Sans", that one, and
/// not of "Hiragino Sans GB", the Chinese font whose name begins as the
/// Japanese one's does.
pub fn is_of(font: &str, family: &str) -> bool {
    let weight = font.strip_prefix(family).and_then(|rest| rest.strip_prefix(' '));
    weight.is_some_and(|weight| weight.starts_with(|digit: char| digit.is_ascii_digit()))
}

/// How heavy a font is, as fonts say it: 400 is regular.
const REGULAR: u16 = 400;

/// The weight one of the interface's families is drawn in.
pub fn weight_of(family: &FontFamily) -> u16 {
    match family {
        FontFamily::Name(name) if name.as_ref() == MEDIUM => 500,
        FontFamily::Name(name) if name.as_ref() == SEMIBOLD => 600,
        FontFamily::Name(name) if name.as_ref() == BOLD => 700,
        _ => REGULAR,
    }
}

/// A font of the computer's, found.
#[derive(Clone)]
struct Found {
    /// What its family is called, and what it goes by among the fonts
    /// the window draws with: its family, which of the family's it is,
    /// and where it is in its file.
    family: String,
    name: String,
    data: FontData,
}

impl Found {
    /// `on_the_line`: its letters are put on the line Inter's stand on.
    /// (A row has each font's letters in the middle of the row's height
    /// by how tall that font says a line of it is, and the fonts for the
    /// three writings don't say what Inter says: Hiragino's letters would
    /// ride a quarter of their height above the Latin beside them.)
    fn of(font: &QueryFont, collection: &mut Collection, on_the_line: bool) -> Found {
        let family = collection.family_name(font.family.0).unwrap_or("?").to_string();
        let weight = weight_said(font.blob.as_ref(), font.index);
        let name = format!("{family} {weight}: {} at {}", font.family.1, font.index);
        // (A font whose weights are one file with an axis is set to the
        // weight asked for.)
        let coords = (font.synthesis.variation_settings().iter()).map(|(tag, value)| (tag.to_be_bytes(), *value));
        let lower = match (
            on_the_line,
            Line::of(font.blob.as_ref(), font.index),
            Line::of(theme::INTER, 0),
        ) {
            (true, Some(its), Some(inters)) => inters.rise - (its.rise + 0.5 * (inters.height - its.height)),
            _ => 0.0,
        };
        let tweak = FontTweak {
            coords: VariationCoords::new(coords),
            y_offset_factor: lower,
            ..Default::default()
        };
        let (file, _) = font.blob.clone().into_raw_parts();
        let data = FontData::from_blob(file, font.index).tweak(tweak);
        Found { family, name, data }
    }

    fn draws(&self, letter: char) -> bool {
        draws(self.data.bytes(), self.data.index, letter)
    }

    fn put_in(&self, family: &FontFamily) -> FontInsert {
        FontInsert {
            name: self.name.clone(),
            data: self.data.clone(),
            families: vec![InsertFontFamily {
                family: family.clone(),
                priority: FontPriority::Lowest,
            }],
        }
    }
}

/// Whether a font has a letter in a form the app draws: an outline, a
/// picture or layers of color. (A font can list a letter and have its
/// shape in a form only its system reads: the Mac's PingFang.)
fn draws(file: &[u8], index: u32, letter: char) -> bool {
    use skrifa::MetadataProvider as _;
    let Ok(font) = skrifa::FontRef::from_index(file, index) else {
        return false;
    };
    let Some(glyph) = font.charmap().map(letter) else {
        return false;
    };
    font.outline_glyphs().get(glyph).is_some()
        || font.color_glyphs().get(glyph).is_some()
        || (font.bitmap_strikes())
            .glyph_for_size(skrifa::instance::Size::unscaled(), glyph)
            .is_some()
}

/// What a font says of a line of its letters, in parts of its size: how
/// far over the line they stand on they rise, and how tall the line is,
/// with the room it asks for between two.
struct Line {
    rise: f32,
    height: f32,
}

impl Line {
    fn of(file: &[u8], index: u32) -> Option<Line> {
        use skrifa::MetadataProvider as _;
        let font = skrifa::FontRef::from_index(file, index).ok()?;
        let said = font.metrics(
            skrifa::instance::Size::unscaled(),
            skrifa::instance::LocationRef::default(),
        );
        let size = f32::from(said.units_per_em);
        (size > 0.0).then_some(Line {
            rise: said.ascent / size,
            height: (said.ascent - said.descent + said.leading) / size,
        })
    }
}

/// How heavy a font says it is: 300, 400, 600.
fn weight_said(file: &[u8], index: u32) -> u16 {
    use skrifa::MetadataProvider as _;
    let font = skrifa::FontRef::from_index(file, index).ok();
    font.map_or(0, |font| font.attributes().weight.value().round() as u16)
}

/// The computer's fonts, and the ones found among them so far.
struct Computer {
    fonts: Collection,
    files: SourceCache,
    found: HashMap<(Writing, u16), Option<Found>>,
    /// How long listing them took: for whoever asks.
    listed_in: std::time::Duration,
}

static COMPUTER: Mutex<Option<Computer>> = Mutex::new(None);

/// The computer's fonts, listed the first time they're asked for.
fn computer() -> Listed {
    let mut computer = COMPUTER.lock().unwrap_or_else(PoisonError::into_inner);
    if computer.is_none() {
        let start = std::time::Instant::now();
        let fonts = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: true,
        });
        *computer = Some(Computer {
            fonts,
            files: SourceCache::new(SourceCacheOptions::default()),
            found: HashMap::new(),
            listed_in: start.elapsed(),
        });
    }
    Listed(computer)
}

struct Listed(MutexGuard<'static, Option<Computer>>);

impl Listed {
    fn all(&mut self) -> &mut Computer {
        self.0.as_mut().expect("listed as it was taken")
    }

    /// The font for a writing in a weight: the first, of the ones the
    /// system's own programs use and then of what the system falls back
    /// to, that has the writing's letters in a form the app draws.
    fn font_of(&mut self, writing: Writing, weight: u16) -> Option<Found> {
        let computer = self.all();
        if let Some(found) = computer.found.get(&(writing, weight)) {
            return found.clone();
        }
        let (script, place) = writing.asked_by();
        let place = fontique::Language::parse(place).ok();
        let mut query = computer.fonts.query(&mut computer.files);
        query.set_families(writing.families().iter().map(|name| QueryFamily::Named(name)));
        query.set_attributes(weighing(weight));
        query.set_fallbacks(FallbackKey::new(script, place.as_ref()));
        let font = first_that(&mut query, |font| {
            let file = font.blob.as_ref();
            writing.letters().chars().all(|letter| draws(file, font.index, letter))
        });
        drop(query);
        let found = font.map(|font| Found::of(&font, &mut computer.fonts, true));
        computer.found.insert((writing, weight), found.clone());
        found
    }

    /// A font for a letter of no writing above, as the system falls
    /// back for it: by the letter's script and the computer's own place;
    /// or, for a sign that's of no script, among the system's fonts for
    /// signs.
    fn fallen_back_to(&mut self, letter: char, family: &FontFamily) -> Option<Found> {
        use unicode_script::UnicodeScript as _;
        let computer = self.all();
        let kind = match family {
            FontFamily::Monospace => GenericFamily::Monospace,
            _ => GenericFamily::SansSerif,
        };
        let script = match letter.script() {
            unicode_script::Script::Common | unicode_script::Script::Inherited | unicode_script::Script::Unknown => {
                None
            }
            script => fontique::Script::parse(script.short_name()).ok(),
        };
        let place = sys_locale::get_locale().and_then(|place| fontique::Language::parse(&place).ok());
        let mut query = computer.fonts.query(&mut computer.files);
        query.set_attributes(weighing(weight_of(family)));
        match script {
            Some(script) => {
                query.set_families([QueryFamily::Generic(kind)]);
                query.set_fallbacks(FallbackKey::new(script, place.as_ref()));
            }
            None => query.set_families(
                [
                    kind,
                    GenericFamily::SystemUi,
                    GenericFamily::Emoji,
                    GenericFamily::Math,
                    GenericFamily::Serif,
                    GenericFamily::Monospace,
                ]
                .map(QueryFamily::Generic),
            ),
        }
        let font = first_that(&mut query, |font| draws(font.blob.as_ref(), font.index, letter));
        drop(query);
        font.map(|font| Found::of(&font, &mut computer.fonts, false))
    }
}

fn weighing(weight: u16) -> Attributes {
    Attributes::new(FontWidth::NORMAL, FontStyle::Normal, FontWeight::new(f32::from(weight)))
}

/// The first font a query comes to that passes.
fn first_that(query: &mut Query<'_>, passes: impl Fn(&QueryFont) -> bool) -> Option<QueryFont> {
    let mut found = None;
    query.matches_with(|font| match passes(font) {
        true => {
            found = Some(font.clone());
            QueryStatus::Stop
        }
        false => QueryStatus::Continue,
    });
    found
}

/// What gives a window the computer's fonts: the font of the writing
/// that comes first right after Inter, in each of the interface's
/// weights, and a font for any other letter the first time it's drawn.
struct ScriptFonts {
    first: Option<Writing>,
}

impl ScriptFonts {
    /// The writings to try for a letter in a family, in turn: the
    /// family's own, the one that comes first, the computer's own, then
    /// the others the letter may be of.
    fn tried_for(&self, letter: char, family: &FontFamily) -> Vec<Writing> {
        let may_be = Writing::of_letter(letter);
        let mut tried: Vec<Writing> = Vec::new();
        let wanted = [Writing::of_family(family), self.first, Writing::of_the_computer()];
        for writing in (wanted.into_iter().flatten()).chain(may_be.iter().copied()) {
            if may_be.contains(&writing) && !tried.contains(&writing) {
                tried.push(writing);
            }
        }
        tried
    }
}

impl FontProvider for ScriptFonts {
    fn fonts_for_family(&self, family: &FontFamily) -> Vec<FontInsert> {
        let Some(writing) = Writing::of_family(family).or(self.first) else {
            return Vec::new();
        };
        let found = computer().font_of(writing, weight_of(family));
        found.iter().map(|found| found.put_in(family)).collect()
    }

    fn font_for(&self, request: &FallbackRequest<'_>) -> Option<FontInsert> {
        let letter = request.cluster.chars().next()?;
        let mut computer = computer();
        let weight = weight_of(request.family);
        let of_a_writing = (self.tried_for(letter, request.family).into_iter())
            .filter_map(|writing| computer.font_of(writing, weight))
            .find(|found| found.draws(letter));
        let found = of_a_writing.or_else(|| computer.fallen_back_to(letter, request.family))?;
        Some(found.put_in(request.family))
    }
}

/// Gives a window the computer's fonts for what Inter hasn't, with the
/// font of the writing that comes first ahead of the others' (the one
/// said to, or else the computer's own, where it's one of the three):
/// called as the window is made, and again once another writing comes
/// first.
pub fn give(ctx: &egui::Context) {
    give_with(ctx, Writing::first().or_else(Writing::of_the_computer));
}

/// As [`give`], with the writing whose font comes first said here.
pub fn give_with(ctx: &egui::Context, first: Option<Writing>) {
    ctx.set_font_providers(vec![Arc::new(ScriptFonts { first })]);
}

/// Which of a window's fonts draws each of some letters in one of its
/// families, by the font's name; none for a letter no font draws.
#[cfg(test)]
pub(crate) fn drawn_by(
    ctx: &egui::Context,
    family: &FontFamily,
    letters: impl IntoIterator<Item = char>,
) -> Vec<(char, Option<String>)> {
    let letters: Vec<char> = letters.into_iter().collect();
    let mut by = Vec::new();
    let mut drawn = ctx.run_ui(egui::RawInput::default(), |ui| {
        let font = egui::FontId::new(13.0, family.clone());
        by.clear();
        ui.fonts_mut(|fonts| {
            let letters: Vec<(char, bool)> = (letters.iter())
                .map(|letter| (*letter, fonts.has_glyph(&font, *letter)))
                .collect();
            let faces = fonts.characters(family);
            for (letter, has) in letters {
                let face = faces.get(&letter).and_then(|faces| faces.first().cloned());
                by.push((letter, face.filter(|_| has)));
            }
        });
    });
    drawn.textures_delta.clear();
    by
}

/// How long listing the computer's fonts took, once they've been
/// listed.
pub fn listed_in() -> Option<std::time::Duration> {
    let computer = COMPUTER.lock().unwrap_or_else(PoisonError::into_inner);
    computer.as_ref().map(|computer| computer.listed_in)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;

    /// The writings this computer has a font for. Of one it hasn't the
    /// test says so and goes on without it: a computer set up for
    /// testing may have none of the three.
    fn written_here(test: &str) -> Vec<Writing> {
        let mut here = Vec::new();
        for writing in Writing::ALL {
            match writing.has_a_font() {
                true => here.push(writing),
                false => eprintln!("{test}: skipped for {writing:?}, this computer has no font for it"),
            }
        }
        here
    }

    /// Which of a window's fonts draws a letter, in one of its families.
    fn drawn_in(ctx: &egui::Context, family: &FontFamily, letter: char) -> Option<String> {
        drawn_by(ctx, family, [letter]).pop().and_then(|(_, face)| face)
    }

    fn families() -> [FontFamily; 5] {
        [
            FontFamily::Proportional,
            FontFamily::Name(MEDIUM.into()),
            FontFamily::Name(SEMIBOLD.into()),
            FontFamily::Name(BOLD.into()),
            FontFamily::Monospace,
        ]
    }

    #[test]
    fn a_place_is_of_a_writing_where_its_one_of_the_three() {
        for (place, writing) in [
            ("ja-JP", Some(Writing::Japanese)),
            ("ja", Some(Writing::Japanese)),
            ("ko_KR.UTF-8", Some(Writing::Korean)),
            ("zh-CN", Some(Writing::Chinese)),
            ("zh-Hans-CN", Some(Writing::Chinese)),
            ("zh_SG", Some(Writing::Chinese)),
            ("zh", Some(Writing::Chinese)),
            // Chinese written the traditional way isn't the simplified one.
            ("zh-TW", None),
            ("zh-Hant-HK", None),
            ("zh_HK.UTF-8", None),
            ("zh-MO", None),
            // (The way it's written is said before the place, and counts
            // over it: the simplified one in Hong Kong, the traditional
            // one in China.)
            ("zh-Hans-HK", Some(Writing::Chinese)),
            ("zh_Hans_TW", Some(Writing::Chinese)),
            ("zh-Hant-CN", None),
            ("en-US", None),
            ("ru-RU", None),
            ("", None),
        ] {
            assert_eq!(Writing::of_locale(place), writing, "{place}");
        }
    }

    #[test]
    fn a_letter_is_of_the_writings_that_may_have_it() {
        assert_eq!(Writing::of_letter('あ'), [Writing::Japanese]);
        assert_eq!(Writing::of_letter('ア'), [Writing::Japanese]);
        assert_eq!(Writing::of_letter('한'), [Writing::Korean]);
        assert_eq!(Writing::of_letter('ㄅ'), [Writing::Chinese]);
        for shared in ['直', '。', '「', '（', '：', '、', 'ー'] {
            assert_eq!(Writing::of_letter(shared).len(), 3, "{shared}");
        }
        for other in ['a', 'ж', '1', '…', 'ع', 'ก'] {
            assert!(Writing::of_letter(other).is_empty(), "{other}");
        }
        // The one that comes first is tried first, then the others the
        // letter may be of; a letter that isn't of it is none the more.
        let japanese = ScriptFonts {
            first: Some(Writing::Japanese),
        };
        let usual = FontFamily::Proportional;
        assert_eq!(japanese.tried_for('直', &usual)[0], Writing::Japanese);
        assert_eq!(japanese.tried_for('直', &usual).len(), 3);
        assert_eq!(japanese.tried_for('한', &usual), [Writing::Korean]);
        assert!(japanese.tried_for('ж', &usual).is_empty());
        // In a writing's own family, that writing is tried before the
        // one that comes first.
        let chinese = Writing::Chinese.family();
        assert_eq!(
            japanese.tried_for('直', &chinese)[..2],
            [Writing::Chinese, Writing::Japanese]
        );
        assert_eq!(weight_of(&chinese), 400);
    }

    #[test]
    fn the_interfaces_families_are_asked_for_in_their_weights() {
        let weights: Vec<u16> = families().iter().map(weight_of).collect();
        assert_eq!(weights, [400, 500, 600, 700, 400]);
    }

    #[test]
    fn a_font_is_of_its_own_family_and_not_of_one_whose_name_begins_the_same() {
        assert!(is_of("Hiragino Sans 400: 4 at 0", "Hiragino Sans"));
        assert!(is_of("Hiragino Sans GB 300: 0 at 0", "Hiragino Sans GB"));
        assert!(!is_of("Hiragino Sans GB 300: 0 at 0", "Hiragino Sans"));
        assert!(!is_of("Hiragino Sans 400: 4 at 0", "Hiragino Sans GB"));
        assert!(!is_of("inter", "Hiragino Sans"));
    }

    #[test]
    fn the_computers_font_for_a_writing_draws_its_letters_in_every_weight() {
        for writing in written_here("the_computers_font_for_a_writing_draws_its_letters_in_every_weight") {
            let mut said = Vec::new();
            for family in families() {
                let found = computer().font_of(writing, weight_of(&family));
                let found = found.unwrap_or_else(|| panic!("{writing:?} in {family:?}"));
                for letter in writing.letters().chars() {
                    assert!(found.draws(letter), "{writing:?}: {} hasn't {letter}", found.name);
                }
                said.push(format!("{} ({})", found.name, weight_of(&family)));
            }
            eprintln!("{writing:?}: {}", said.join(", "));
        }
        eprintln!("the computer's fonts were listed in {:?}", listed_in());
    }

    #[test]
    fn a_window_draws_the_three_writings_in_the_computers_fonts() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        // (With no writing's font ahead of the others', whichever the
        // computer is set to: each letter is then in the font found for
        // it, Japanese's before the two whose fonts have kana too.)
        give_with(&ctx, None);
        // (Inter's own letters are Inter's still, Cyrillic among them.)
        for letter in ['a', 'ж', 'ё', '…', '×'] {
            let face = drawn_in(&ctx, &FontFamily::Proportional, letter);
            assert_eq!(face.as_deref(), Some("inter"), "{letter}");
        }
        for writing in written_here("a_window_draws_the_three_writings_in_the_computers_fonts") {
            for family in families() {
                let font = writing.font(&family).expect("a font, as it has one");
                for (at, letter) in writing.letters().chars().enumerate() {
                    let face = drawn_in(&ctx, &family, letter);
                    let face = face.unwrap_or_else(|| panic!("{writing:?}: {letter} isn't drawn in {family:?}"));
                    // (Its first letter is its own font's alone. With no
                    // writing said to come first, a letter two of them
                    // have is in whichever's font was found first.)
                    assert!(
                        at > 0 || is_of(&face, &font),
                        "{writing:?}: {letter} in {family:?} is drawn in {face}, not {font}"
                    );
                }
            }
        }
    }

    /// How far under the line its font puts it on the lowest point of a
    /// letter's shape is, in parts of the font's size.
    fn lowest_of(found: &Found, letter: char) -> Option<f32> {
        use skrifa::MetadataProvider as _;
        use skrifa::instance::{LocationRef, Size};
        struct Lowest(f32);
        impl skrifa::outline::OutlinePen for Lowest {
            fn move_to(&mut self, _: f32, y: f32) {
                self.0 = self.0.min(y);
            }
            fn line_to(&mut self, _: f32, y: f32) {
                self.0 = self.0.min(y);
            }
            fn quad_to(&mut self, _: f32, y0: f32, _: f32, y: f32) {
                self.0 = self.0.min(y0).min(y);
            }
            fn curve_to(&mut self, _: f32, y0: f32, _: f32, y1: f32, _: f32, y: f32) {
                self.0 = self.0.min(y0).min(y1).min(y);
            }
            fn close(&mut self) {}
        }
        let font = skrifa::FontRef::from_index(found.data.bytes(), found.data.index).ok()?;
        let shape = font.outline_glyphs().get(font.charmap().map(letter)?)?;
        let mut lowest = Lowest(f32::MAX);
        let unscaled = skrifa::outline::DrawSettings::unhinted(Size::unscaled(), LocationRef::default());
        shape.draw(unscaled, &mut lowest).ok()?;
        let size = f32::from(font.metrics(Size::unscaled(), LocationRef::default()).units_per_em);
        Some(-lowest.0 / size)
    }

    /// A writing's letters stand on the line the app's own letters stand
    /// on: beside Inter's L, whose foot is on it, a letter of the
    /// writing's font (a wide L, all straight lines) has its foot as far
    /// under that line as its own font draws it under its own.
    #[test]
    fn a_writings_letters_stand_on_the_line_the_apps_own_stand_on() {
        for writing in written_here("a_writings_letters_stand_on_the_line_the_apps_own_stand_on") {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            give_with(&ctx, Some(writing));
            // (Drawn fine, for a foot to be told to a quarter of a point.)
            ctx.set_pixels_per_point(4.0);
            for family in families() {
                let found = computer().font_of(writing, weight_of(&family)).expect("a font");
                let wide = drawn_in(&ctx, &family, 'Ｌ');
                let (true, Some(under)) = (wide == Some(found.name.clone()), lowest_of(&found, 'Ｌ')) else {
                    eprintln!("{writing:?}: {} has no wide L to tell its line by", found.name);
                    continue;
                };
                for size in [11.0, 12.0, 13.0, 13.5, 15.0, 20.0, 28.0] {
                    let mut feet = Vec::new();
                    let mut drawn = ctx.run_ui(egui::RawInput::default(), |ui| {
                        let font = egui::FontId::new(size, family.clone());
                        let galley =
                            ui.fonts_mut(|fonts| fonts.layout_no_wrap("LＬ".into(), font, egui::Color32::BLACK));
                        let foot = |glyph: &egui::epaint::text::Glyph| {
                            glyph.pos.y + glyph.uv_rect.offset.y + glyph.uv_rect.size.y
                        };
                        feet = galley.rows[0].glyphs.iter().map(foot).collect();
                    });
                    drawn.textures_delta.clear();
                    let (apart, wanted) = (feet[1] - feet[0], under * size);
                    assert!(
                        (apart - wanted).abs() <= 0.5,
                        "{writing:?} in {family:?} at {size}: the foot of {}'s wide L is {apart:.2} under Inter's line, \
                         where its own font has it {wanted:.2} under its line",
                        found.name
                    );
                }
            }
        }
    }

    #[test]
    fn a_letter_the_writings_share_is_drawn_in_the_font_of_the_one_that_comes_first() {
        let here = written_here("a_letter_the_writings_share_is_drawn_in_the_font_of_the_one_that_comes_first");
        for first in &here {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            ctx.set_font_providers(vec![Arc::new(ScriptFonts { first: Some(*first) })]);
            // Another writing's letters drawn before it, as a design's
            // name on the start screen may be: its font is found then, and
            // comes after the first's all the same.
            for other in here.iter().filter(|other| *other != first) {
                for letter in other.letters().chars() {
                    assert!(drawn_in(&ctx, &FontFamily::Proportional, letter).is_some(), "{letter}");
                }
            }
            let font = first.font(&FontFamily::Proportional).expect("a font, as it has one");
            // (Letters all three write, each its own way: 直 and 骨; and
            // the stops they share.)
            for shared in ['直', '骨', '線', '。', '、'] {
                let found = computer().font_of(*first, REGULAR).expect("a font");
                if !found.draws(shared) {
                    continue;
                }
                let face = drawn_in(&ctx, &FontFamily::Proportional, shared).expect("drawn");
                assert!(
                    is_of(&face, &font),
                    "{first:?} first: {shared} is drawn in {face}, not {font}"
                );
            }
        }
        // Each of the three in a font of its own, where the computer
        // has them all: none stands in for another.
        if here.len() == Writing::ALL.len() {
            let fonts: Vec<String> = (Writing::ALL.iter())
                .map(|writing| writing.font(&FontFamily::Proportional).unwrap())
                .collect();
            assert!(
                fonts[0] != fonts[1] && fonts[1] != fonts[2] && fonts[0] != fonts[2],
                "{fonts:?}"
            );
        }
    }
}
