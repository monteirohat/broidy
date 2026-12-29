//! The app's words, in each language it speaks: English and Brazilian
//! Portuguese here, and each of the others in a file of its own under
//! `words`.

mod chinese;
mod dutch;
mod french;
mod german;
mod italian;
mod japanese;
mod korean;
mod polish;
mod russian;
mod spanish;
mod turkish;

use crate::script_fonts::Writing;
use crate::unit::Unit;
use broidy_engine::model::BrushStyle;
use std::sync::atomic::{AtomicU8, Ordering};

/// The languages the app speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    German,
    English,
    Spanish,
    French,
    Italian,
    Dutch,
    Polish,
    Portuguese,
    Turkish,
    Russian,
    Japanese,
    Chinese,
    Korean,
}

/// The one being spoken: where it comes in [`Language::ALL`], and one
/// more. Nought: none was said yet, which is English.
static SPOKEN: AtomicU8 = AtomicU8::new(0);

impl Language {
    /// Each of them, in the order they're offered: by what each is
    /// called in itself.
    pub const ALL: [Language; 13] = [
        Language::German,
        Language::English,
        Language::Spanish,
        Language::French,
        Language::Italian,
        Language::Dutch,
        Language::Polish,
        Language::Portuguese,
        Language::Turkish,
        Language::Russian,
        Language::Japanese,
        Language::Chinese,
        Language::Korean,
    ];

    /// What it goes by in the app's settings.
    pub fn code(self) -> &'static str {
        match self {
            Language::German => "de",
            Language::English => "en",
            Language::Spanish => "es",
            Language::French => "fr",
            Language::Italian => "it",
            Language::Dutch => "nl",
            Language::Polish => "pl",
            Language::Portuguese => "pt",
            Language::Turkish => "tr",
            Language::Russian => "ru",
            Language::Japanese => "ja",
            Language::Chinese => "zh-Hans",
            Language::Korean => "ko",
        }
    }

    /// What it goes by where a thing has a name in each language: the
    /// catalogs of shapes and of designs.
    pub fn names_code(self) -> &'static str {
        match self {
            Language::Portuguese => "pt-BR",
            other => other.code(),
        }
    }

    /// What it's called, in itself.
    pub fn name(self) -> &'static str {
        match self {
            Language::German => "Deutsch",
            Language::English => "English",
            Language::Spanish => "Español",
            Language::French => "Français",
            Language::Italian => "Italiano",
            Language::Dutch => "Nederlands",
            Language::Polish => "Polski",
            Language::Portuguese => "Português (Brasil)",
            Language::Turkish => "Türkçe",
            Language::Russian => "Русский",
            Language::Japanese => "日本語",
            Language::Chinese => "简体中文",
            Language::Korean => "한국어",
        }
    }

    /// The writing it's in, where that's one the interface's own font
    /// hasn't the letters of, and a font of the computer's draws.
    pub fn writing(self) -> Option<Writing> {
        match self {
            Language::Japanese => Some(Writing::Japanese),
            Language::Korean => Some(Writing::Korean),
            Language::Chinese => Some(Writing::Chinese),
            _ => None,
        }
    }

    /// Whether the computer can write it: any language in the letters
    /// the app brings, and one in a writing of its own where the
    /// computer has a font for it.
    pub fn is_written(self) -> bool {
        self.writing().is_none_or(Writing::has_a_font)
    }

    /// The languages there are to choose from, in the order they're
    /// offered: all of them but one this computer has no font to write.
    pub fn offered() -> Vec<Language> {
        Language::offered_where(Writing::has_a_font)
    }

    /// The languages offered on a computer that has a font for the
    /// writings `has_a_font` says.
    fn offered_where(has_a_font: impl Fn(Writing) -> bool) -> Vec<Language> {
        let written = |language: &Language| language.writing().is_none_or(&has_a_font);
        Language::ALL.into_iter().filter(written).collect()
    }

    /// The one that goes by `code`, if the app speaks it.
    pub fn of_code(code: &str) -> Option<Language> {
        Language::ALL.into_iter().find(|language| language.code() == code)
    }

    /// The language the settings say, by its code; or, where they say
    /// none the app speaks, or one this computer has no font to write,
    /// the computer's.
    pub fn chosen(code: Option<&str>) -> Language {
        let said = code
            .and_then(Language::of_code)
            .filter(|language| language.is_written());
        said.unwrap_or_else(Language::of_the_computer)
    }

    /// The language the computer is set to, where the app speaks it and
    /// the computer can write it: English otherwise.
    pub fn of_the_computer() -> Language {
        let its_own = Language::of_locale(&sys_locale::get_locale().unwrap_or_default());
        match its_own.is_written() {
            true => its_own,
            false => Language::English,
        }
    }

    /// The language of a place as a computer names it ("pt-BR",
    /// "de_DE.UTF-8"), where the app speaks it: English otherwise.
    /// (Chinese is written two ways, and the app speaks it in the
    /// simplified one: a place that writes it so, zh-CN, zh-SG, zh-Hans
    /// wherever, is spoken to in it, and one that writes the traditional
    /// way, zh-TW, zh-HK, zh-MO, zh-Hant, in English.)
    pub fn of_locale(locale: &str) -> Language {
        let locale = locale.to_ascii_lowercase();
        let language = locale.split(['-', '_', '.']).next().unwrap_or_default();
        let code = match language {
            "zh" if Writing::of_locale(&locale) == Some(Writing::Chinese) => Language::Chinese.code(),
            other => other,
        };
        Language::of_code(code).unwrap_or(Language::English)
    }

    /// Has the app speak this language from now on, with the font of its
    /// writing ahead of the other writings' in the windows made after
    /// (a window there is already is given them by
    /// [`crate::script_fonts::give`]).
    pub fn speak(self) {
        let at = Language::ALL.iter().position(|other| *other == self).unwrap_or(0);
        SPOKEN.store(at as u8 + 1, Ordering::Relaxed);
        Writing::comes_first(self.writing());
    }

    pub fn spoken() -> Language {
        let at = SPOKEN.load(Ordering::Relaxed) as usize;
        (at.checked_sub(1).and_then(|at| Language::ALL.get(at).copied())).unwrap_or(Language::English)
    }
}

/// How a language says so many of a thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counting {
    /// One of it one way, any other number another.
    Two,
    /// As [`Counting::Two`], with none of it said as one is: French.
    NoneAsOne,
    /// One, a few (2, 3, 4, 22…) and many (5, 11, 12, 25…) each their
    /// own way: Polish.
    Few,
    /// As [`Counting::Few`], with every number that ends in one, eleven
    /// apart, said as one is (21, 31, 101, and not 11 or 111): Russian.
    EndsInOne,
}

/// A thing counted, as it's said of one of it, of a few and of many.
/// (A language that says a few as it says many has those two alike.)
pub type Counted = [&'static str; 3];

impl Counting {
    /// How so many of a thing are said, of the ways there are.
    pub fn said(self, n: u64, ways: Counted) -> &'static str {
        let [one, few, many] = ways;
        let a_few = (2..=4).contains(&(n % 10)) && !(12..=14).contains(&(n % 100));
        match self {
            _ if n == 1 => one,
            Counting::NoneAsOne if n == 0 => one,
            Counting::EndsInOne if n % 10 == 1 && n % 100 != 11 => one,
            Counting::Few | Counting::EndsInOne if a_few => few,
            _ => many,
        }
    }
}

/// So many of a thing, with the number as it's written and the way the
/// thing is said of so many: "3 stitches". A way that says where its
/// number goes has it there, for a language that writes it against the
/// word or after it: "{}針" is "3針", "파일 {}개" is "파일 3개".
pub fn counted_as(number: &str, way: &str) -> String {
    match way.contains("{}") {
        true => way.replace("{}", number),
        false => format!("{number} {way}"),
    }
}

/// Everything the app says, in one language.
pub struct Words {
    pub file: &'static str,
    pub edit: &'static str,
    pub view: &'static str,
    pub view_zoom_in: &'static str,
    pub view_zoom_out: &'static str,
    pub zoom_to_fit: &'static str,
    pub actual_size: &'static str,
    pub rulers: &'static str,
    /// The View menu's, which shows the guides ruled across the cloth
    /// or hides them, apart from the rulers.
    pub guides: &'static str,
    /// The View menu's, which takes the guides off the cloth.
    pub clear_ruled: &'static str,
    /// The Window menu, and what it has.
    pub window: &'static str,
    pub enter_full_screen: &'static str,
    pub exit_full_screen: &'static str,
    pub new_design: &'static str,
    /// The start screen: what it's called, what the arrow that goes
    /// back to it is, and what it says on the design that was in the
    /// work area last and under one that has no file yet.
    pub your_designs: &'static str,
    /// The button that's in the bar once there's a newer version, and
    /// what it says of it to hover for: "Broidy 1.0.1 is available".
    pub update: &'static str,
    update_available: &'static str,
    /// What the button is once the newer version has been downloaded by
    /// itself, and what it says of it to hover for: "{}" is the version.
    pub relaunch_to_update: &'static str,
    update_ready: &'static str,
    /// Looking for a newer version because it was asked for: the
    /// menu's item, what's said while it's looked for, and what's
    /// found: none newer, with which this one is; a newer one, with
    /// which this one is and the way not to get it yet; or that the
    /// releases couldn't be read, with what to do.
    pub check_for_updates: &'static str,
    pub checking_for_updates: &'static str,
    pub up_to_date: &'static str,
    newest_there_is: &'static str,
    you_have: &'static str,
    pub not_now: &'static str,
    pub couldnt_check: &'static str,
    pub releases_unreached: &'static str,
    /// Over what's said while a newer version is fetched: "{}" is it.
    updating_to: &'static str,
    /// How much of it has come: "{done}" of "{all}", megabytes.
    downloading: &'static str,
    pub update_installing: &'static str,
    pub couldnt_update: &'static str,
    pub update_unreached: &'static str,
    pub update_damaged: &'static str,
    pub update_not_signed: &'static str,
    /// "{}" is why, as the system says it.
    update_not_placed: &'static str,
    /// Where the designs open couldn't be kept for the newer version to
    /// open again: "{}" is why, as the system says it.
    designs_not_kept: &'static str,
    /// Where the newer version didn't start and this one was put back in
    /// its place: what's said of it once, "{}" the newer version.
    didnt_start: &'static str,
    pub put_back: &'static str,
    pub save_before_update: &'static str,
    /// "{names}" are the designs, "{update}" the button's name.
    unsaved_before_update: &'static str,
    pub release_page: &'static str,
    pub to_designs: &'static str,
    pub last_opened: &'static str,
    pub not_saved_yet: &'static str,
    /// How its designs are shown, from its bar; and what it says of
    /// the one it asks whether to delete: a file, and one never saved.
    pub show_as_grid: &'static str,
    pub show_as_list: &'static str,
    pub file_goes_to_trash: &'static str,
    pub never_saved_is_gone: &'static str,
    pub couldnt_delete: &'static str,
    /// Export: its window's name and the names over its kinds of file;
    /// what's under two of them; where the files go; what's under its
    /// button; what it asks before it writes over a file; and what's
    /// said where it couldn't write.
    pub export: &'static str,
    pub machine_file: &'static str,
    pub image: &'static str,
    pub artwork: &'static str,
    pub transparent_preview: &'static str,
    pub preview_on_fabric: &'static str,
    pub broidy_design: &'static str,
    pub destination: &'static str,
    pub choose_folder_next: &'static str,
    pub selection_remembered: &'static str,
    pub replace: &'static str,
    /// "Export {}" and "Replace {}?", with so many files where the braces are.
    export_files: &'static str,
    replace_files: &'static str,
    already_has: &'static str,
    /// The worksheet's kinds of file, and what's under each; and the
    /// button for everything at once, with what it says to hover for
    /// and what its dialog calls an archive.
    pub production_worksheet: &'static str,
    pub web_page: &'static str,
    pub pdf_document: &'static str,
    pub export_all_formats: &'static str,
    pub all_formats_about: &'static str,
    /// Export's other capsule, what it makes, and its panel's words.
    pub export_sizes: &'static str,
    pub sizes_about: &'static str,
    pub working_out: &'static str,
    pub across_hoop: &'static str,
    pub sizes_under: &'static str,
    pub zip_archives: &'static str,
    pub couldnt_export: &'static str,
    /// Over the files a design couldn't be written as, where others were.
    pub not_all_exported: &'static str,
    /// Why a design isn't written as a file: "{file}", "{has}", "{most}".
    too_many_threads: &'static str,
    too_many_parts: &'static str,
    /// When the latest of the designs was changed: "last edited 8 minutes ago".
    last_edited: &'static str,
    /// What it says while there's no design yet.
    pub first_embroidery: &'static str,
    pub first_embroidery_hint: &'static str,
    /// How long ago: just now, and then a minute, an hour, a day, a
    /// week, a month and a year, each for one and for more.
    now: &'static str,
    ago: [Counted; 6],
    /// The Lettering panel: its name, and what it says.
    pub lettering_panel: &'static str,
    /// The words' font: what its row is called, and its button says.
    pub font: &'static str,
    /// In the fonts to pick from: what its search says while it's empty.
    pub search_fonts: &'static str,
    /// The button beside the font's box, and the window it opens:
    /// words tried out in the fonts there are.
    pub browse_fonts: &'static str,
    /// The fonts of every kind (the other two are named for the stitch they're made for).
    pub all_fonts: &'static str,
    /// What marks a font drawn in single lines, to be sewn along them.
    pub made_for_embroidery: &'static str,
    /// Under the fonts' window's list: the button that shows the fonts
    /// missing letters of the words tried, which it leaves out, and the
    /// one that leaves them out again, as each reads and as each is
    /// told; and what a font that's missing some says of them, after
    /// "{letters}" in it.
    pub show_lacking: &'static str,
    pub hide_lacking: &'static str,
    pub show_fonts_lacking: &'static str,
    pub hide_fonts_lacking: &'static str,
    missing_letters: &'static str,
    pub bold: &'static str,
    pub italic: &'static str,
    /// How tall the capitals are.
    pub capital_height: &'static str,
    /// The room added between all the letters.
    pub tracking: &'static str,
    /// The room added between one pair of letters, and the pair it's of.
    pub kern: &'static str,
    pub pair: &'static str,
    pub previous_pair: &'static str,
    pub next_pair: &'static str,
    /// How far apart the lines are, in capitals.
    pub leading: &'static str,
    /// Under Width: letters that were stretched are the font's own shape again.
    pub reset_width: &'static str,
    /// Where the lines line up.
    pub align_lines: &'static str,
    pub align_left: &'static str,
    pub align_center: &'static str,
    pub align_right: &'static str,
    /// What the letters stand on.
    pub baseline: &'static str,
    pub straight: &'static str,
    pub arc_over: &'static str,
    pub arc_under: &'static str,
    pub arc_radius: &'static str,
    /// The lettering picked is to stand on something that was drawn: the button, and what it says to do next.
    pub put_on_a_path: &'static str,
    pub click_the_path: &'static str,
    /// Of lettering that stands on a path: that it does, the way off it, and where on it its room is.
    pub on_a_path: &'static str,
    pub straighten: &'static str,
    pub straighten_hint: &'static str,
    pub path_start: &'static str,
    pub path_end: &'static str,
    pub path_side: &'static str,
    /// With no lettering picked: the words in the panel go in the middle of the hoop, or where the cloth is clicked.
    pub add_to_design: &'static str,
    pub or_click_the_cloth: &'static str,
    /// What the field of words says while it's empty.
    pub your_text: &'static str,
    /// The Transform panel: its name, and what it says.
    pub transform_panel: &'static str,
    /// With nothing picked.
    pub select_to_transform: &'static str,
    /// Where what's picked is: the point of the box round it that X
    /// and Y are of, across and down from the hoop's middle.
    pub position: &'static str,
    pub position_across: &'static str,
    pub position_down: &'static str,
    /// The nine points there are to choose that one from, a row at a
    /// time from the top left; and what the choice does.
    pub reference_point: &'static str,
    pub reference_point_hint: &'static str,
    pub reference_points: [&'static str; 9],
    /// How large it is: the letters before its width and its height,
    /// and what the height is called.
    pub size_across: &'static str,
    pub size_down: &'static str,
    pub height: &'static str,
    /// Between the two: off and on, and on because a picture to draw
    /// over is among what's picked.
    pub keep_proportions: &'static str,
    pub proportions_locked: &'static str,
    pub proportions_of_image: &'static str,
    /// How far it's turned: the row's name, and what its field says of
    /// itself.
    pub rotate: &'static str,
    pub rotation_hint: &'static str,
    /// The rows of what else is done to it, and what the Select bar
    /// hasn't: made the size that just goes in the hoop.
    pub flip_over: &'static str,
    pub in_hoop: &'static str,
    pub fit_to_hoop: &'static str,
    /// Shapes made from the shapes picked: the two groups, and each way
    /// with what it makes, in the order the engine has them.
    pub shape_modes: &'static str,
    pub pathfinders: &'static str,
    pub shape_ways: [(&'static str, &'static str); 10],
    /// The Path panel: its name; each of its ways of making objects
    /// from the ones picked, with what it makes, in the panel's order;
    /// what has to be picked for those that can't be done with what
    /// is (shapes, something to cut with a shape in front of it,
    /// objects, one drawn with several lines, one in several pieces);
    /// and what its foot says of a way that found nothing to do.
    pub path_panel: &'static str,
    pub path_ways: [(&'static str, &'static str); 12],
    pub path_needs: [&'static str; 6],
    pub path_unchanged: &'static str,
    /// The Path panel's last two rows, Create Outlines and Restore
    /// Lettering (named as the Edit menu's are): what each makes, and
    /// what each wants picked.
    pub outlines_make: [&'static str; 2],
    pub outlines_need: [&'static str; 2],
    pub sides_points_makes: &'static str,
    pub sides_points_wants: &'static str,
    /// The Document panel: its name, and what it says.
    pub document_panel: &'static str,
    /// What the design is made for: the machine (or any), with the
    /// search of the list of them; the cloth it's sewn on, by its kind,
    /// in the order the engine has them; and the hoop, with the two
    /// sides of one of a size of its own.
    pub machine: &'static str,
    pub any_machine: &'static str,
    pub search_machines: &'static str,
    pub no_machines_found: &'static str,
    pub design_fabric: &'static str,
    pub design_fabrics: [&'static str; 8],
    pub hoop: &'static str,
    pub custom_hoop: &'static str,
    pub hoop_size: &'static str,
    pub hoop_width: &'static str,
    pub hoop_height: &'static str,
    /// How the whole design is sewn: what the four that are on or off
    /// are about, what each is called and what it does, on and off, in
    /// the order remove overlaps, group threads, cap order, sew over
    /// fill.
    pub sewing: &'static str,
    pub sewing_options: [(&'static str, &'static str, &'static str); 4],
    /// The satin narrower than which the issues say a running stitch
    /// would do better, and what that's for.
    pub narrow_satin: &'static str,
    pub narrow_satin_hint: &'static str,
    /// In the panel's foot, after the file a machine reads: "shortest stitch 0.4 mm".
    pub shortest_stitch: &'static str,
    /// In the sequence, while the design is sewn as a cap is: why its rows can't be dragged.
    pub cap_order_note: &'static str,
    /// (The file's and the bar's, again.)
    pub new: &'static str,
    pub open: &'static str,
    pub open_recent: &'static str,
    /// File › Import…: a drawing or a machine file added to the design
    /// that's showing.
    pub import: &'static str,
    pub gallery: &'static str,
    pub save: &'static str,
    pub save_as: &'static str,
    pub nothing_opened_lately: &'static str,
    pub about: &'static str,
    pub hide: &'static str,
    pub hide_others: &'static str,
    pub show_all: &'static str,
    pub quit: &'static str,

    pub untitled: &'static str,
    pub designs: &'static str,
    pub machine_files: &'static str,
    pub embroidery_files: &'static str,
    pub drawings: &'static str,
    /// The kinds of file Import's dialog offers first, all it adds:
    /// designs, drawings and machine files (no pictures).
    pub import_files: &'static str,

    pub zoom_in: &'static str,
    pub zoom_out: &'static str,
    pub fit_hoop: &'static str,
    pub zoom: &'static str,
    pub zoom_sizes: &'static str,
    // The tools.
    pub select: &'static str,
    pub hand: &'static str,
    pub run: &'static str,
    pub line: &'static str,
    /// The tools that draw a shape out; what's said beside the pointer
    /// where it's level or upright with a point of something on the
    /// cloth; and what a polygon's and a star's bars set.
    pub rectangle: &'static str,
    pub ellipse: &'static str,
    pub polygon: &'static str,
    pub star: &'static str,
    pub in_line: &'static str,
    pub sides: &'static str,
    pub star_points: &'static str,
    pub star_inner: &'static str,
    pub border: &'static str,
    pub satin: &'static str,
    pub satin_column: &'static str,
    pub fill: &'static str,
    pub blob_brush: &'static str,
    /// The paintbrush, and its styles in the order the engine has them.
    pub brush: &'static str,
    brush_styles: [&'static str; 10],
    pub pen: &'static str,
    pub curvature: &'static str,
    pub eraser: &'static str,
    pub scissors: &'static str,
    pub shapes: &'static str,
    pub type_tool: &'static str,
    pub type_on_a_path: &'static str,
    /// The tool that says how far it is from one place on the cloth to
    /// another; and the first of what it says (the rest are the angle,
    /// the width and the height).
    pub measure: &'static str,
    pub eyedropper: &'static str,
    /// The Repeat tool, the ways it lays copies out besides a line, and
    /// what its bar sets and says.
    pub repeat: &'static str,
    pub circle: &'static str,
    pub kaleidoscope: &'static str,
    pub mirror: &'static str,
    pub gap: &'static str,
    pub count: &'static str,
    pub copies: &'static str,
    pub turn_copies: &'static str,
    pub mirror_across: &'static str,
    pub mirror_down: &'static str,
    pub mirror_both: &'static str,
    pub repeat_pick: &'static str,
    pub distance: &'static str,
    /// The Rotate tool's bar: what its angle is, and what Copy does.
    pub rotate_angle_hint: &'static str,
    pub rotate_copy_hint: &'static str,
    /// What the arrows over the tools do.
    pub tools_in_two_columns: &'static str,
    pub tools_in_one_column: &'static str,
    pub thread_color: &'static str,
    /// The threads to choose from, in the order they're offered.
    pub thread_names: [&'static str; 13],
    pub recent: &'static str,
    pub thread_chart: &'static str,
    /// The app's own colors, as a chart.
    pub basic: &'static str,
    pub search_code_or_name: &'static str,
    pub clear: &'static str,
    pub no_threads_found: &'static str,
    pub add: &'static str,
    pub new_color: &'static str,
    pub delete: &'static str,
    pub color: &'static str,
    pub hex: &'static str,
    pub choose_a_color: &'static str,
    // The shapes: beside their button, in their gallery, in the catalog.
    pub more_shapes: &'static str,
    pub my_shapes: &'static str,
    pub downloaded_shapes: &'static str,
    pub get_shapes: &'static str,
    pub add_a_shape: &'static str,
    pub shape_files: &'static str,
    pub no_shape_found: &'static str,
    pub choose_a_drawing: &'static str,
    pub loading_shapes: &'static str,
    pub couldnt_load_shapes: &'static str,
    pub check_the_connection: &'static str,
    pub try_again: &'static str,
    pub done: &'static str,
    pub new_shapes: &'static str,
    pub all_shapes: &'static str,
    pub no_new_shapes: &'static str,
    pub has_every_shape: &'static str,
    pub no_shapes_found: &'static str,
    pub try_another_word: &'static str,
    pub search_shapes: &'static str,
    pub in_the_app: &'static str,
    pub downloaded: &'static str,
    pub download: &'static str,
    // The designs there are to download: their button on the start
    // screen, and their window.
    pub get_designs: &'static str,
    pub loading_designs: &'static str,
    pub couldnt_load_designs: &'static str,
    pub no_designs_to_get: &'static str,
    pub designs_come_later: &'static str,
    pub design_downloaded: &'static str,
    pub couldnt_download: &'static str,
    /// Ends the placing of points.
    pub finish: &'static str,
    /// What's shown where words are to be typed.
    pub text: &'static str,
    /// What new objects are called, before their number: a running
    /// stitch, a satin, a fill, a border.
    object_names: [&'static str; 4],
    /// What the time to sew is, to hover for: `{}` is the speed.
    sewn_at: &'static str,
    /// What the size beside the foot's eye is, to hover for.
    pub artwork_size: &'static str,
    /// What the choice of unit is called.
    pub unit: &'static str,
    /// The units' names, in the order of [`Unit::ALL`].
    units: [&'static str; 5],
    /// What follows a number of inches.
    inches: &'static str,
    pub threads: &'static str,

    pub places: &'static str,
    pub home: &'static str,
    pub desktop: &'static str,
    pub documents: &'static str,
    pub downloads: &'static str,
    pub computer: &'static str,
    pub up: &'static str,
    pub close: &'static str,
    pub cancel: &'static str,
    pub undo: &'static str,
    pub redo: &'static str,
    // How the design is shown on the cloth: each view's name under its
    // button, and what the button is called in full.
    pub shapes_view: (&'static str, &'static str),
    pub thread_view: (&'static str, &'static str),
    pub lines_view: (&'static str, &'static str),
    // The player: the design sewn a stitch at a time. Its button, what's
    // in its bar, what it shows besides the stitches, and what it marks
    // along its bar.
    pub player: &'static str,
    pub previous_color: &'static str,
    pub previous_stitch: &'static str,
    pub play: &'static str,
    pub pause: &'static str,
    pub next_stitch: &'static str,
    pub next_color: &'static str,
    pub close_player: &'static str,
    pub back_to_start: &'static str,
    pub hide_panels: &'static str,
    pub timeline: &'static str,
    pub speed: &'static str,
    stitches_a_second: &'static str,
    pub trims: &'static str,
    pub stops: &'static str,
    pub color_changes: &'static str,
    pub trim: &'static str,
    pub stop: &'static str,
    pub color_change: &'static str,
    // How the cloth is looked at, from the eye in the foot: what the eye
    // is called while it's shut and while it's open, what it turns on
    // and off, and what the design is previewed on.
    pub view_options: (&'static str, &'static str),
    pub grid: &'static str,
    pub needle_points: &'static str,
    pub jump_stitches: &'static str,
    /// The objects' numbers in the sewing order, as the eye's list has
    /// them and as the View menu does.
    pub sewing_order: &'static str,
    /// The eye's: a line round all the design sews.
    pub sewing_area: &'static str,
    pub view_sewing_order: &'static str,
    /// The rest of what the eye turns on and off, as the View menu
    /// names them.
    pub view_needle_points: &'static str,
    pub view_jump_stitches: &'static str,
    pub view_realistic_thread: &'static str,
    pub view_sewing_area: &'static str,
    /// The density heatmap: what the eye calls it, and its legend; what
    /// the View menu does; how much thread there is under the pointer
    /// ("Here 6.2") or at the heaviest place ("Most 23.1"); and what
    /// the legend's amounts are of, with where too dense begins.
    pub density_heatmap: &'static str,
    pub view_density_heatmap: &'static str,
    pub density_here: &'static str,
    pub density_most: &'static str,
    pub density_measure: &'static str,
    /// The Gantt chart under the cloth: what it's called, in the View
    /// menu, in the Sequence panel's head and in its own; what closes
    /// it; what its top edge does; a cut of the thread, among what
    /// the machine waits for; and, while its time is zoomed, the button
    /// in its head that fits the whole of it again.
    pub gantt_chart: &'static str,
    pub close_gantt: &'static str,
    pub resize_gantt: &'static str,
    pub gantt_cut: &'static str,
    pub fit_gantt: &'static str,
    pub realistic_thread: &'static str,
    /// How thread is drawn: how thick, and lit from where.
    pub thread_look: &'static str,
    pub thread_thickness: &'static str,
    pub thread_light: &'static str,
    /// Where the light on thread is from, as [`crate::settings::Light::ALL`]
    /// sets them out.
    pub lights: [&'static str; 9],
    pub preview_on: &'static str,
    pub fabric_color: &'static str,
    pub preview_fabric: &'static str,
    pub no_fabric: &'static str,
    /// The weaves, in the order the engine has them.
    pub fabrics: [&'static str; 17],
    pub back: &'static str,
    // What's set of the tool in hand, in the bar under the cloth.
    pub stitch_length: &'static str,
    pub width: &'static str,
    pub spacing: &'static str,
    pub angle: &'static str,
    pub size: &'static str,
    pub smoothness: &'static str,
    pub square_eraser: &'static str,
    pub round_eraser: &'static str,
    // What's done to what's picked, in the bar under the cloth.
    pub nodes: &'static str,
    pub split: &'static str,
    /// The corners of what's picked taken off: the button, how far
    /// back from each (the slider), and the three ways.
    pub round_corners: &'static str,
    pub sides_and_points: &'static str,
    pub corner_radius: &'static str,
    pub corner_kinds: [&'static str; 3],
    /// Beside the radius said while a corner's ball is dragged with
    /// Option (Alt) held: that corner alone is rounded.
    pub one_corner: &'static str,
    pub copy: &'static str,
    pub center_in_hoop: &'static str,
    pub center_across_hoop: &'static str,
    pub center_down_hoop: &'static str,
    pub flip_horizontal: &'static str,
    pub flip_vertical: &'static str,
    pub turn_left: &'static str,
    pub turn_right: &'static str,
    // The panels down the right of the work area, and the layers.
    pub hide_panel: &'static str,
    pub show_panel: &'static str,
    pub clean_view: &'static str,
    pub layers: &'static str,
    pub list_in_sewing_order: &'static str,
    pub panel_options: &'static str,
    pub dock_left: &'static str,
    pub dock_right: &'static str,
    pub float: &'static str,
    pub pin: &'static str,
    pub collapse: &'static str,
    pub expand: &'static str,
    pub nothing_drawn: &'static str,
    pub name: &'static str,
    pub rename: &'static str,
    /// Before a layer's name: what its check, its eye and its lock do.
    pub select_layer: &'static str,
    pub deselect_layer: &'static str,
    pub hide_layer: &'static str,
    pub show_layer: &'static str,
    pub lock_layer: &'static str,
    pub unlock_layer: &'static str,
    // A picture laid on the cloth to draw over: what the layers' Add
    // offers; the files it's chosen among; what its row says it is;
    // and what goes before its name at the button it's shown more
    // strongly or less by.
    pub reference_image: &'static str,
    // Groups (objects picked, moved and turned as one) and folders (a
    // stretch of the sewing order with a name), in the Layers panel
    // and the bar of what's picked.
    // The Edit menu's Paste, of a drawing copied in another program,
    // and what's said of one pasted, or of none.
    pub paste: &'static str,
    pub nothing_to_paste: &'static str,
    pub no_drawing_copied: &'static str,
    /// What takes what's picked out of the design and has it to paste.
    pub cut: &'static str,
    pub couldnt_paste: &'static str,
    pub couldnt_copy: &'static str,
    pub pasted_with_notes: &'static str,
    pub group: &'static str,
    pub ungroup: &'static str,
    /// In the Edit menu: lettering that's picked made a shape like any
    /// other, and a shape made so made lettering again.
    pub create_outlines: &'static str,
    pub restore_lettering: &'static str,
    pub a_group: &'static str,
    /// What each design of a machine file that holds several (a VP3
    /// can) is called with its number: a group of its own in the
    /// layers, "Design 2".
    pub a_design: &'static str,
    pub new_folder: &'static str,
    pub a_folder: &'static str,
    pub move_to_folder: &'static str,
    pub no_folder: &'static str,
    pub remove_folder: &'static str,
    pub delete_folder: &'static str,
    pub move_up: &'static str,
    pub move_down: &'static str,
    pub fold: &'static str,
    pub unfold: &'static str,
    pub pictures: &'static str,
    pub a_reference_image: &'static str,
    pub opacity: &'static str,
    // The sequence the design is sewn in: what its panel is called;
    // what the thread does once an object is sewn, to choose (a stop
    // is the player's `stop`); what the button that chooses is, and
    // what goes before an object's name at it; and what goes before
    // the name at the handle its row is dragged by.
    pub sequence: &'static str,
    pub trim_after: &'static str,
    pub jump_to_next: &'static str,
    pub run_to_next: &'static str,
    pub after_this_object: &'static str,
    after_object: &'static str,
    /// A text's letters, listed under its layer: shown or put away
    /// (said before the text's name);
    /// and what the thread does after one of them, on its way to the
    /// next (left to Broidy, it's [`Words::automatic`]; or as the
    /// Sequence panel calls it).
    pub show_letters: &'static str,
    pub hide_letters: &'static str,
    pub after_this_letter: &'static str,
    after_letter: &'static str,
    pub move_layer: &'static str,
    // The Stitch panel: what it's called; the kinds of stitch there
    // are to give what's picked, in the order the engine has them
    // (`Stitch::KINDS`); and everything there is to set of each.
    pub stitch_panel: &'static str,
    pub use_as_motif: &'static str,
    pub use_as_motif_hint: &'static str,
    pub select_to_change_stitch: &'static str,
    pub direction: &'static str,
    pub sew_straight: &'static str,
    pub arc: &'static str,
    pub peak: &'static str,
    pub wave: &'static str,
    pub fill_angle: &'static str,
    pub fill_angle_hint: &'static str,
    pub fade: &'static str,
    pub flip: &'static str,
    pub length: &'static str,
    pub pull_comp: &'static str,
    pub underlay: &'static str,
    pub automatic: &'static str,
    pub edge_walk: &'static str,
    pub rows: &'static str,
    pub none: &'static str,
    pub inset: &'static str,
    pub row_gap: &'static str,
    pub joins: &'static str,
    pub reset_joins: &'static str,
    pub add_join: &'static str,
    pub delete_join: &'static str,
    pub zigzag_gap: &'static str,
    /// Where across a satin's column its spacing is measured.
    pub spacing_at: &'static str,
    pub satin_style: &'static str,
    pub plain_satin: &'static str,
    pub s_stitch: &'static str,
    pub zig_zag: &'static str,
    /// A satin's figure, drawn by its needle holes: its row, and its
    /// choices.
    pub satin_pattern: &'static str,
    /// What a satin does at a sharp corner, and its ways: its stitches
    /// turning round it, two columns meeting in a point, one square
    /// against the other, and one over the other (as
    /// `SatinCorners`'s are in order).
    pub satin_corners: &'static str,
    pub satin_corner_names: [&'static str; 5],
    pub no_pattern: &'static str,
    pub chevron: &'static str,
    pub hearts: &'static str,
    pub leaves: &'static str,
    pub diamonds: &'static str,
    pub stars: &'static str,
    pub double_wave: &'static str,
    /// How far in from a satin's sides its figure is drawn.
    pub margin: &'static str,
    pub density: &'static str,
    pub center: &'static str,
    pub zigzag: &'static str,
    pub curves: &'static str,
    pub short_stitches: &'static str,
    pub stitches_row: &'static str,
    pub even: &'static str,
    pub lean: &'static str,
    pub auto_split: &'static str,
    pub split_over: &'static str,
    pub passes: &'static str,
    pub single: &'static str,
    pub double: &'static str,
    pub triple: &'static str,
    pub border_note: &'static str,
    pub style: &'static str,
    pub rings: &'static str,
    pub spiral: &'static str,
    pub prong: &'static str,
    pub cover: &'static str,
    pub under_the_cover: &'static str,
    pub cell: &'static str,
    pub tile_width: &'static str,
    pub tile_height: &'static str,
    pub layout: &'static str,
    pub fit: &'static str,
    pub motif_note: &'static str,
    pub contrast: &'static str,
    pub cloth: &'static str,
    pub light: &'static str,
    pub dark: &'static str,
    pub remove_background: &'static str,
    pub tolerance: &'static str,
    pub photo_note: &'static str,
    /// A photo sewn as Reef: how its line goes (in short twigs, or in
    /// long winding passages), how its features stand out, and what
    /// that way of sewing is.
    pub coral: &'static str,
    pub maze: &'static str,
    pub detail: &'static str,
    pub reef_note: &'static str,
    /// The window a picture's file is set in to be sewn as a photo, or
    /// made shapes to sew: what it's called, and the row that says
    /// which; the two ways its picture is shown, what's said while the
    /// file is read and where nothing of it is sewn, and what puts it
    /// in a design.
    pub picture: &'static str,
    pub sew_as: &'static str,
    pub photo: &'static str,
    pub preview: &'static str,
    pub stitched: &'static str,
    pub original: &'static str,
    pub reading_picture: &'static str,
    pub nothing_of_photo: &'static str,
    pub nothing_of_picture: &'static str,
    pub place: &'static str,
    /// A picture made shapes: the most threads they're in, how far
    /// across the smallest shape kept is, whether what's thin is sewn
    /// as lines and how wide a line can be, and what's made of it.
    pub colors: &'static str,
    pub smallest_shape: &'static str,
    pub thin_as_lines: &'static str,
    pub widest_line: &'static str,
    pub shapes_note: &'static str,
    /// The part of a picture that's kept, as a photo or made shapes, and
    /// the way back to all of it; how much a picture's grain is smoothed
    /// out before it's made shapes; and its colors adjusted first.
    pub crop: &'static str,
    pub whole_picture: &'static str,
    pub smoothing: &'static str,
    pub hue: &'static str,
    pub saturation: &'static str,
    pub brightness: &'static str,
    /// Under a picture's file in the gallery: what opening it does.
    pub opens_to_sew: &'static str,
    /// In the gallery's bar, the kinds of file it shows: before the
    /// embroidery's, and before the pictures'.
    gallery_opens: (&'static str, &'static str),
    /// And which of a folder's files it shows: what that choice is
    /// called, and its three ways, the embroidery, the pictures, all.
    pub gallery_show: &'static str,
    gallery_filters: [&'static str; 3],
    pub no_embroidery_here: &'static str,
    pub no_pictures_here: &'static str,
    pub reset_to_defaults: &'static str,
    pub pick_a_fill: &'static str,
    pub aim_hint: &'static str,
    // Where what's picked starts and ends, in the Stitch panel: Start
    // and End, what each offers (Trim After, Jump to Next and Run to
    // Next are the sequence's, and Stop the player's) and what each
    // does, to hover for; what a box says of a point; and what the
    // bar under the cloth says while a point's to be put.
    pub start: &'static str,
    pub end: &'static str,
    pub set_start_point: &'static str,
    pub set_end_point: &'static str,
    pub start_point: &'static str,
    pub end_point: &'static str,
    pub trim_before: &'static str,
    pub as_planned: &'static str,
    pub set_start_point_hint: &'static str,
    pub set_end_point_hint: &'static str,
    pub trim_before_hint: &'static str,
    pub start_planned_hint: &'static str,
    pub trim_after_hint: &'static str,
    pub jump_to_next_hint: &'static str,
    pub run_to_next_hint: &'static str,
    pub stop_hint: &'static str,
    pub end_planned_hint: &'static str,
    pub click_where_sewing_starts: &'static str,
    pub click_where_sewing_ends: &'static str,
    /// Order, under Start and End: the order the parts of the object
    /// picked are sewn in. Its row, the one that sets it on the cloth,
    /// what the box says once it's set, what each of its two does, and
    /// what the bar under the cloth says while the parts are clicked.
    pub part_order: &'static str,
    pub set_order: &'static str,
    pub order_by_hand: &'static str,
    pub set_order_hint: &'static str,
    pub order_planned_hint: &'static str,
    pub click_parts_in_order: &'static str,
    /// An object's stitches set by hand on the cloth: what the bar
    /// under the cloth says while its needle points show, and the
    /// button that gives it back to be sewn as it's set.
    pub drag_needle_points: &'static str,
    pub reset_stitches: &'static str,
    /// A needle point's own menu, while stitches are set by hand: one
    /// more before it or after it, and it taken out.
    pub add_point_before: &'static str,
    pub add_point_after: &'static str,
    pub delete_point: &'static str,
    /// The order what's picked is sewn in, as it lies on the cloth (the
    /// menu over the cloth): last, in front of all the rest; after the
    /// next; before the one before; and first, at the back.
    pub bring_to_front: &'static str,
    pub bring_forward: &'static str,
    pub send_backward: &'static str,
    pub send_to_back: &'static str,
    pub run_row: &'static str,
    pub scale: &'static str,
    pub apply: &'static str,
    /// The pattern fill: its tile; the row its pattern is chosen in;
    /// the way it's sewn, and the two there are (in a running stitch,
    /// worked into a fill), with what each does; how far a pattern is
    /// turned; what a pattern drawn by hand is called; the folders the
    /// patterns are in (as `patterns::Folder::ALL` has them), and the
    /// patterns, all but sashiko's, which keep their own names (in the
    /// order of `patterns::PATTERNS`).
    pub pattern_fill: &'static str,
    pub pattern_row: &'static str,
    pub pattern_mode: &'static str,
    pub pattern_modes: [&'static str; 3],
    pub pattern_mode_notes: [&'static str; 3],
    /// How wide the band of a sashiko sewn along the outline is.
    pub pattern_band: &'static str,
    // A meander's patterns, in the order the engine offers them, and
    // what's set of one.
    meander_patterns: [&'static str; 12],
    pub randomness: &'static str,
    pub rotation: &'static str,
    pub seed: &'static str,
    pub allow_crossings: &'static str,
    pub edge_padding: &'static str,
    flow_patterns: [&'static str; 6],
    flow_presets: [&'static str; 11],
    flow_directions: [&'static str; 4],
    pub edit_guides: &'static str,
    pub reverse_direction: &'static str,
    pub clear_guides: &'static str,
    pub move_centre: &'static str,
    pub reset_centre: &'static str,
    pub inward: &'static str,
    pub angular_offset: &'static str,
    pub branch_angle: &'static str,
    pub symmetric: &'static str,
    pub turns: &'static str,
    pub curl_size: &'static str,
    pub no_guides_note: &'static str,
    pub no_stem_note: &'static str,
    /// The bar under the cloth while a flow's guides are drawn, or its
    /// point is put: what there is to do, and what turns a guide round.
    pub guides_hint: &'static str,
    pub centre_hint: &'static str,
    pub pick_a_flow: &'static str,
    pub reverse: &'static str,
    pub preset: &'static str,
    pub regenerate: &'static str,
    pub geometry: &'static str,
    pub stitch_part: &'static str,
    pub stroke_length: &'static str,
    pub length_variation: &'static str,
    pub spacing_variation: &'static str,
    pub angle_variation: &'static str,
    pub curvature_variation: &'static str,
    pub position_jitter: &'static str,
    pub allow_overlap: &'static str,
    pub min_stitch_length: &'static str,
    pub run_style: &'static str,
    pub connections: &'static str,
    pub connection: &'static str,
    flow_joins: [&'static str; 4],
    flow_join_hints: [&'static str; 4],
    pub max_jump: &'static str,
    pub pattern_angle: &'static str,
    pub custom_pattern: &'static str,
    /// The window a pattern's points are moved in: what it's called,
    /// what it says of a copy and of one of the design's own, why a
    /// sashiko has none, the folder of those in no folder, taking one
    /// out, and what one of its points is told by.
    pub edit_pattern: &'static str,
    pub edit_pattern_notes: [&'static str; 2],
    pub sashiko_no_points: &'static str,
    pub my_patterns: &'static str,
    pub remove_from_gallery: &'static str,
    pub pattern_point: &'static str,
    /// A new pattern, and what's more in the window: what a new one
    /// is called and told, what's said of its points, what its drawing
    /// goes by, beginning from a shape or an SVG file, the way to the
    /// cloth and what that does, what's said of a drawing with nothing
    /// to it or too much, what a pattern's tab is called (`{name}` the
    /// pattern), and what's said saving one with nothing drawn.
    pub new_pattern: &'static str,
    pub new_pattern_note: &'static str,
    pub pattern_points_note: &'static str,
    pub pattern_drawing: &'static str,
    pub pattern_from_shape: &'static str,
    pub pattern_import_svg: &'static str,
    pub pattern_on_canvas: &'static str,
    pub pattern_on_canvas_hint: &'static str,
    pub pattern_nothing_in: &'static str,
    pub pattern_too_many: &'static str,
    pub pattern_tab: &'static str,
    pub pattern_nothing_drawn: &'static str,
    /// What's said under an appliqué's Position: where the cover sits
    /// on the piece's edge.
    pub applique_position_note: &'static str,
    /// Whether a contour's lines cover the cloth or stand open (which
    /// is the engine's ripple): the setting, its two choices, and what
    /// each is, in a line.
    pub coverage: &'static str,
    pub coverage_choices: [&'static str; 2],
    pub coverage_notes: [&'static str; 2],
    /// A fill's style: what the row is called, the four styles, the
    /// arrow that brings out what a style sets, and each of those: after
    /// how many rows the needle points come round, how deep the rows'
    /// ragged ends are, which ends are ragged (where the rows start,
    /// where they end, both), and whether they stop short of the
    /// outline or go past it, with a line for each. (How far the needle
    /// points wander is [`Words::randomness`], which side of the outline
    /// [`Words::position`], and settings that are no style's are
    /// [`Words::custom_pattern`].)
    pub fill_style: &'static str,
    pub fill_styles: [&'static str; 4],
    pub adjust_style: &'static str,
    pub stagger: &'static str,
    pub feather: &'static str,
    pub feather_edges: &'static str,
    pub feather_ends: [&'static str; 3],
    pub feather_sides: [&'static str; 2],
    pub feather_side_notes: [&'static str; 2],
    /// A tartan's stripes: what they're headed, what one goes by, its
    /// color's button and the one that takes it away (`{n}` its place
    /// among them), the button that adds one, and how they repeat.
    pub stripes: &'static str,
    pub stripe: &'static str,
    pub stripe_color: &'static str,
    pub remove_stripe: &'static str,
    pub add_stripe: &'static str,
    pub stripes_note: &'static str,
    /// A tartan's ready-made setts: what they're headed, and each one's
    /// name, in the order the engine has them (see [`Words::sett_name`]);
    /// and whether its stripes are laid both ways or one way, under
    /// [`Words::direction`].
    pub sett: &'static str,
    sett_names: [&'static str; 6],
    pub ways: [&'static str; 2],
    pattern_folders: [&'static str; 7],
    pattern_names: [&'static str; 46],
    stitch_kinds: [&'static str; 16],
    motif_layouts: [&'static str; 5],
    pattern_runs: [&'static str; 5],
    // What's likely to go wrong when the design is sewn: the list, and
    // what each kind is called and all there is to say of it (what's
    // measured of it goes where the numbers in braces are), in the
    // order `issues` has them.
    pub issues: &'static str,
    pub no_issues: &'static str,
    pub whole_design: &'static str,
    /// Under an issue in the list: not to be told of it again; and of
    /// one that's ignored, to be told of it again.
    pub ignore_issue: &'static str,
    pub restore_issue: &'static str,
    /// At the foot of the list: the ignored ones shown with the rest,
    /// or put away.
    pub show_ignored: &'static str,
    pub hide_ignored: &'static str,
    /// Under a gap between fills: fills the sliver of cloth.
    pub close_gap: &'static str,
    pub has_issues: &'static str,
    pub found_in_places: &'static str,
    pub issue_titles: [&'static str; 18],
    pub issue_details: [&'static str; 18],
    /// Before its width, of a satin ready to pick: "Satin 2 mm".
    pub satin_of: &'static str,
    pub open_zigzag: &'static str,
    pub dont_save: &'static str,
    /// Before the design's name, in asking.
    pub save_changes_to: &'static str,
    pub changes_would_be_lost: &'static str,
    pub ok: &'static str,
    pub no_files_here: &'static str,
    pub no_files_hint: &'static str,
    pub folder_unread: &'static str,
    /// While a folder's files are still being told apart.
    pub reading_folder: &'static str,
    pub unreadable: &'static str,
    pub choose_a_file: &'static str,

    pub couldnt_open: &'static str,
    /// Before the name of a file that's still being read, to open; and
    /// why it may be taking so long.
    pub opening: &'static str,
    pub slow_to_come: &'static str,
    pub couldnt_save: &'static str,
    pub opened_with_notes: &'static str,
    /// A file File › Import couldn't add (before its name, as
    /// `couldnt_open` is); and one it added with something left out.
    pub couldnt_import: &'static str,
    pub imported_with_notes: &'static str,
    /// A machine file opened that ends before it should: a line of
    /// the notice, and what Send to Machine says of it in its list.
    pub file_ends_early: &'static str,
    /// A design opened whose lettering names a font the computer
    /// hasn't: the notice's title, its line for each font ({font}),
    /// and what the Lettering panel says under the font's box.
    pub font_missing: &'static str,
    pub font_missing_line: &'static str,
    pub font_not_here: &'static str,
    pub not_an_embroidery_file: &'static str,

    stitch: Counted,
    thread: Counted,
    file_found: Counted,
    size_found: Counted,
    design_found: Counted,
    layer: Counted,
    object_found: Counted,
    issue: Counted,
    color_block: Counted,
    /// Fonts missing letters of the words tried in the fonts' window.
    font_lacking: Counted,
    /// How so many of a thing are said.
    pub counting: Counting,
    /// What sets a number's thousands apart. (Where it's a comma, a
    /// number's parts are set apart by a point; anywhere else, by a comma.)
    thousands: char,
    /// The Help menu, and what it has.
    pub help: &'static str,
    pub whats_new: &'static str,
    pub contact_support: &'static str,
    /// "Version 1.0.1".
    version_is: &'static str,
    /// What the app is, in a line.
    pub about_line: &'static str,
    pub about_rights: &'static str,
    /// The thanks under them: thanks alone, what's whose being in the
    /// credits.
    pub about_thanks: &'static str,
    pub credits: &'static str,
    pub on_github: &'static str,
    /// "What's new in Broidy 1.0.1".
    whats_new_in: &'static str,
    pub reading_notes: &'static str,
    pub notes_elsewhere: &'static str,
    pub all_release_notes: &'static str,
    /// A message to support.
    pub support_title: &'static str,
    pub support_about: &'static str,
    pub support_topic: &'static str,
    pub support_topics: [&'static str; 4],
    pub message: &'static str,
    pub message_hint: &'static str,
    /// "Goes with it: Broidy 1.0.1 on macOS (aarch64)".
    sent_with: &'static str,
    pub continue_on_github: &'static str,
    /// The plus in the threads' popover, and what it offers: a color table
    /// (a GIMP palette) added to the charts of threads.
    pub add_color_table: &'static str,
    pub import_color_table: &'static str,
    pub show_color_tables: &'static str,
    pub color_tables_hint: &'static str,
    /// The kind of file a color table is, where one is asked for.
    pub color_tables: &'static str,
    pub couldnt_add: &'static str,
    pub not_a_color_table: &'static str,
    pub color_table_empty: &'static str,
    /// The Agent panel, and all it says.
    pub assistant: crate::assistant_words::AssistantWords,
    /// What's said of extensions: their menu, and a run of one.
    pub extensions: crate::extension_words::ExtensionWords,
    /// What's said of sending designs to a machine.
    pub send: crate::send_words::SendWords,
    /// What the Print Template window says.
    pub template: crate::template_words::TemplateWords,
    /// What the Picture window says of a picture's subject, found to
    /// remove its background.
    pub subject: crate::subject_words::SubjectWords,
    /// What the Picture window says of a picture made lines.
    pub lines: crate::lines_words::LinesWords,
    /// What's said of the Eye Generator.
    pub eye: crate::eye_words::EyeWords,
    /// A lesson's bar, its pointers' tags and the teacher's own notes.
    pub teach: crate::teach_words::TeachWords,
    /// What's said of the Flower Generator.
    pub flower: crate::flower_words::FlowerWords,
    /// What's said of couching.
    pub couching: crate::couching_words::CouchingWords,
    /// The Settings window's.
    pub settings: crate::settings_words::SettingsWords,
    /// The server an agent draws through, its button and its window.
    pub mcp_server: &'static str,
    /// The server's state, said under its name and on its button.
    pub mcp_stopped: &'static str,
    pub mcp_running: &'static str,
    /// "Couldn't start: " and why.
    pub mcp_couldnt_start: &'static str,
    /// Why, where another program listens there already.
    pub mcp_port_taken: &'static str,
    /// What the server is for, under its switch.
    pub mcp_about: &'static str,
    /// Where an agent reaches the server.
    pub mcp_address: &'static str,
    pub mcp_address_about: &'static str,
    /// Has the address end in another code.
    pub mcp_new_code: &'static str,
    /// Asked before it does.
    pub mcp_new_code_ask: &'static str,
    pub mcp_new_code_about: &'static str,
    pub mcp_change_code: &'static str,
    /// How an agent is told of the server.
    pub mcp_connect: &'static str,
    /// A program that isn't one of those named.
    pub mcp_other: &'static str,
    pub mcp_run_this: &'static str,
    /// "Add this to " a file ":".
    pub mcp_add_to: &'static str,
    pub mcp_beside: &'static str,
    pub mcp_other_entry: &'static str,
    /// The agents that have called.
    pub mcp_clients: &'static str,
    pub mcp_no_clients: &'static str,
    /// The tools agents have called.
    pub mcp_activity: &'static str,
    /// "3 calls · 12 requests".
    pub mcp_counts: &'static str,
    pub mcp_no_calls: &'static str,
    /// "Tools (27)": the tools an agent is offered.
    pub mcp_tools: &'static str,
    /// Of a call that didn't do what was asked.
    pub mcp_failed: &'static str,
    /// On a Copy button, for a moment after it's pressed.
    pub copied: &'static str,
}

const ENGLISH: Words = Words {
    file: "File",
    edit: "Edit",
    view: "View",
    view_zoom_in: "Zoom In",
    view_zoom_out: "Zoom Out",
    zoom_to_fit: "Zoom to Fit",
    actual_size: "Actual Size",
    rulers: "Rulers",
    guides: "Guides",
    clear_ruled: "Clear Guides",
    window: "Window",
    enter_full_screen: "Enter Full Screen",
    exit_full_screen: "Exit Full Screen",
    new_design: "New design",
    your_designs: "Your designs",
    update: "Update",
    update_available: "Broidy {} is available",
    relaunch_to_update: "Relaunch to Update",
    update_ready: "Broidy {} is ready. Your designs open again as they are.",
    check_for_updates: "Check for Updates…",
    checking_for_updates: "Checking for updates…",
    up_to_date: "Broidy is up to date",
    newest_there_is: "Version {} is the newest there is.",
    you_have: "You have version {}.",
    not_now: "Not now",
    couldnt_check: "Couldn't check for updates",
    releases_unreached: "The releases couldn't be reached. Check the connection and try again.",
    updating_to: "Updating to Broidy {}",
    downloading: "Downloading: {done} of {all} MB",
    update_installing: "Installing…",
    couldnt_update: "Couldn't update Broidy",
    update_unreached: "The new version couldn't be downloaded. Check the connection and try again.",
    update_damaged: "What was downloaded isn't the file the release has. Nothing was changed.",
    update_not_signed: "The new version isn't signed as this one is. Nothing was changed.",
    update_not_placed: "The new version couldn't be put in this one's place: {}",
    designs_not_kept: "Your designs couldn't be kept for the new version: {}. Nothing was changed.",
    didnt_start: "Broidy {} didn't start",
    put_back: "This version was put back, with your designs as they were.",
    save_before_update: "Save your designs first",
    unsaved_before_update: "Not saved yet: {names}. Save or close them, then press {update} again.",
    release_page: "Release Page",
    to_designs: "Designs",
    last_opened: "Last opened",
    not_saved_yet: "Not saved yet",
    show_as_grid: "Show as a grid",
    show_as_list: "Show as a list",
    file_goes_to_trash: if cfg!(target_os = "windows") {
        "Its file will be moved to the Recycle Bin."
    } else {
        "Its file will be moved to the Trash."
    },
    never_saved_is_gone: "It was never saved: it can't be brought back.",
    couldnt_delete: "The file couldn't be deleted",
    export: "Export",
    machine_file: "Machine file",
    image: "Image",
    artwork: "Artwork",
    transparent_preview: "Transparent preview",
    preview_on_fabric: "Preview on its fabric",
    broidy_design: "Broidy design",
    destination: "Destination",
    choose_folder_next: "Choose the folder when exporting",
    selection_remembered: "Your selection is remembered.",
    replace: "Replace",
    export_files: "Export {}",
    replace_files: "Replace {}?",
    production_worksheet: "Production worksheet",
    web_page: "Web page",
    pdf_document: "PDF document",
    export_all_formats: "Export All Formats…",
    all_formats_about: "Every machine format, the worksheet and a picture, in one .zip",
    export_sizes: "Export Sizes…",
    sizes_about: "The design as large as each hoop takes, its stitches worked out again for each size, in one .zip",
    working_out: "Working out…",
    across_hoop: "Across the hoop",
    sizes_under: "One .zip, with a folder for each size.",
    zip_archives: "Zip archives",
    already_has: "“{folder}” already has {files}.",
    couldnt_export: "The design couldn't be exported",
    not_all_exported: "Some files weren't exported",
    too_many_threads: "{file}: the design has {has} threads (a stop counts as one more), and this kind of file holds {most} at most.",
    too_many_parts: "{file}: the design is in {has} parts, and a PES file lists {most} at most. A PEC file holds it.",
    last_edited: "last edited {}",
    first_embroidery: "Draw your first embroidery",
    first_embroidery_hint: "Start a new design and draw it with the tools, or open an embroidery file from the Gallery.",
    now: "now",
    ago: [
        ["1 minute ago", "{} minutes ago", "{} minutes ago"],
        ["1 hour ago", "{} hours ago", "{} hours ago"],
        ["yesterday", "{} days ago", "{} days ago"],
        ["last week", "{} weeks ago", "{} weeks ago"],
        ["last month", "{} months ago", "{} months ago"],
        ["last year", "{} years ago", "{} years ago"],
    ],
    // The Lettering panel.
    lettering_panel: "Lettering",
    font: "Font",
    search_fonts: "Search fonts",
    browse_fonts: "Browse Fonts",
    all_fonts: "All",
    made_for_embroidery: "Made for embroidery",
    show_lacking: "Show",
    hide_lacking: "Hide",
    show_fonts_lacking: "Show fonts missing letters",
    hide_fonts_lacking: "Hide fonts missing letters",
    missing_letters: "Missing letters: {letters}",
    bold: "Bold",
    italic: "Italic",
    capital_height: "Height",
    tracking: "Tracking",
    kern: "Kern",
    pair: "Pair",
    previous_pair: "Previous pair",
    next_pair: "Next pair",
    leading: "Leading",
    reset_width: "Reset",
    align_lines: "Align",
    align_left: "Align Left",
    align_center: "Align Center",
    align_right: "Align Right",
    baseline: "Baseline",
    straight: "Straight",
    arc_over: "Arc Over",
    arc_under: "Arc Under",
    arc_radius: "Radius",
    put_on_a_path: "Put on a Path",
    click_the_path: "Click the path it should follow",
    on_a_path: "On a path",
    straighten: "Straighten",
    straighten_hint: "Take the text off its path",
    path_start: "Start",
    path_end: "End",
    path_side: "Side",
    add_to_design: "Add to Design",
    or_click_the_cloth: "Or click the cloth where the text goes.",
    your_text: "Your text",
    // The Transform panel.
    transform_panel: "Transform",
    select_to_transform: "Select something to move, resize or turn it.",
    position: "Position",
    position_across: "X",
    position_down: "Y",
    reference_point: "Reference point",
    reference_point_hint: "X and Y show this point; resizing keeps it in place",
    reference_points: [
        "top left",
        "top",
        "top right",
        "left",
        "center",
        "right",
        "bottom left",
        "bottom",
        "bottom right",
    ],
    size_across: "W",
    size_down: "H",
    height: "Height",
    keep_proportions: "Keep proportions",
    proportions_locked: "Proportions locked",
    proportions_of_image: "Proportions locked: a reference image is always resized whole",
    rotate: "Rotate",
    rotation_hint: "How far it's turned: the way a clock's hands go, or the other way with a minus",
    flip_over: "Flip",
    in_hoop: "Hoop",
    fit_to_hoop: "Fit to hoop",
    shape_modes: "Shape Modes",
    pathfinders: "Pathfinders",
    shape_ways: [
        ("Unite", "All of them as one shape, sewn as the one in front."),
        ("Minus Front", "The one at the back, less what the others cover."),
        ("Minus Back", "The one in front, less what the others cover."),
        ("Intersect", "Where they all overlap, sewn as the one in front."),
        ("Exclude", "What they cover, less where they overlap."),
        (
            "Divide",
            "Every part their outlines cut each other into, a shape of its own.",
        ),
        ("Trim", "Each loses what's hidden under the ones in front of it."),
        ("Merge", "Trimmed, and those in the same thread and stitch made one."),
        (
            "Crop",
            "What's inside the one in front is kept of the others, and the one in front goes.",
        ),
        (
            "Outline",
            "Their outlines, cut where they cross, each piece a line of running stitch.",
        ),
    ],
    path_panel: "Path",
    path_ways: [
        ("Union", "All of them as one shape, sewn as the one in front."),
        ("Difference", "The one at the back, less what the others cover."),
        ("Intersection", "Where they all overlap, sewn as the one in front."),
        ("Exclusion", "What they cover, less where they overlap."),
        ("Division", "Each shape cut in pieces by the one in front, which goes."),
        (
            "Cut Path",
            "Outlines and lines cut where the outline of the shape in front crosses them. A shape cut is its outline, in running stitch, and the one in front goes.",
        ),
        (
            "Combine",
            "All of them as one object, drawn with the lines of them all and sewn as the one in front.",
        ),
        (
            "Break Apart",
            "Each line an object is drawn with, an object of its own: the line round a hole is a shape.",
        ),
        (
            "Split Path",
            "Each separate piece an object of its own, its holes still in it.",
        ),
        (
            "Split into Columns",
            "Each satin column found in a shape or a letter, an object of its own, in a group: the parts Set Order puts in order, each to be cut after, started, ended and threaded on its own.",
        ),
        (
            "Fracture",
            "Every part their outlines cut each other into, a shape of its own.",
        ),
        ("Flatten", "Each loses what's hidden under the ones in front of it."),
    ],
    path_needs: [
        "Select two shapes or more: fills, satins or appliqués.",
        "Select what's to be cut and, in front of it, the shape to cut it with.",
        "Select two objects or more.",
        "Select an object drawn with more than one line.",
        "Select an object in separate pieces.",
        "Select a satin with more than one column to find in it: a letter, say.",
    ],
    path_unchanged: "Nothing changed: nothing to make that way.",
    outlines_make: [
        "The lettering becomes its letters, each a shape like any other, in a group: reshaped by its nodes as shapes are, and no longer set from its words.",
        "A shape made of lettering is lettering again, set anew from its words where it now is.",
    ],
    outlines_need: [
        "Select lettering.",
        "Select a shape that was made of lettering, in a font this computer has.",
    ],
    sides_points_makes: "How many sides a polygon has, and how many points a star has and its inner radius, set again: in a popover beside the row, seen on the cloth as they're set.",
    sides_points_wants: "Select a polygon or a star.",
    // The Document panel.
    document_panel: "Document",
    machine: "Machine",
    any_machine: "Any machine",
    search_machines: "Search machines",
    no_machines_found: "No machines found",
    design_fabric: "Fabric",
    design_fabrics: [
        "Woven",
        "Light woven",
        "Knit",
        "Stretch knit",
        "Cap",
        "Soft cap",
        "Towel and pile",
        "Leather and vinyl",
    ],
    hoop: "Hoop",
    custom_hoop: "Custom",
    hoop_size: "Size",
    hoop_width: "Hoop width",
    hoop_height: "Hoop height",
    sewing: "Sewing",
    sewing_options: [
        (
            "Layers",
            "Remove overlaps",
            "On: a fill isn't sewn where another fill, sewn over it, will cover it, but for a little kept under the edge so no cloth shows between the two. Less thread, and a flatter piece. Off: every fill is sewn whole, one over the other.",
        ),
        (
            "Threads",
            "Group threads",
            "On: each thread is sewn in as few goes as the layering allows, so there are fewer thread changes. What lies over something is still sewn after it, and the layers stay listed as they are. Off: the design is sewn in the order it's listed in.",
        ),
        (
            "Order",
            "Cap order",
            "On: the design is sewn as a cap needs, from the middle out and from the brim up, the rows of its fills too, changing thread only where that costs less than going back. The order is set for you: it can't be changed by hand, and grouping threads does nothing. Off: the order is yours to set.",
        ),
        (
            "Travel",
            "Sew over fill",
            "On: where the thread can't get from one part of an object to the next out of sight, it's sewn across a fill that's sewn there already, and shows on it, in place of being cut. Off: the thread is cut.",
        ),
    ],
    narrow_satin: "Narrow satin",
    narrow_satin_hint: "A satin narrower than this is listed among the issues as better sewn as a running stitch. How narrow a column still sews cleanly depends on the cloth and the thread. The stitches themselves don't change.",
    shortest_stitch: "shortest stitch {}",
    cap_order_note: "Cap order is on: the order is set for you. Turn it off in the Document panel to order by hand.",
    // (The file's and the bar's, again.)
    new: "New",
    open: "Open",
    open_recent: "Open Recent",
    import: "Import",
    gallery: "Gallery",
    save: "Save",
    save_as: "Save as",
    nothing_opened_lately: "Nothing opened lately",
    about: "About Broidy",
    hide: "Hide Broidy",
    hide_others: "Hide Others",
    show_all: "Show All",
    quit: "Quit Broidy",

    untitled: "Untitled",
    designs: "Broidy designs",
    machine_files: "Machine files",
    embroidery_files: "Embroidery files and pictures",
    drawings: "Drawings",
    import_files: "Embroidery files",

    zoom_in: "Zoom in",
    zoom_out: "Zoom out",
    fit_hoop: "Fit the hoop",
    zoom: "Zoom",
    zoom_sizes: "Zoom sizes",
    select: "Select",
    hand: "Hand",
    run: "Running stitch",
    line: "Line",
    rectangle: "Rectangle",
    ellipse: "Ellipse",
    polygon: "Polygon",
    star: "Star",
    in_line: "align",
    sides: "Sides",
    star_points: "Points",
    star_inner: "Inner radius",
    border: "Border",
    satin: "Satin stitch",
    satin_column: "Satin Column",
    fill: "Fill stitch",
    blob_brush: "Blob Brush",
    brush: "Brush",
    brush_styles: [
        "Round",
        "Tapered",
        "Calligraphy",
        "Feathered",
        "Bristles",
        "Scribble",
        "Grass",
        "Stars",
        "Hearts",
        "Leaves",
    ],
    pen: "Pen",
    curvature: "Curvature",
    eraser: "Eraser",
    scissors: "Scissors",
    shapes: "Shapes",
    type_tool: "Type",
    type_on_a_path: "Type on a Path",
    measure: "Measure",
    eyedropper: "Eyedropper",
    repeat: "Repeat",
    circle: "Circle",
    kaleidoscope: "Kaleidoscope",
    mirror: "Mirror",
    gap: "Gap",
    count: "Count",
    copies: "Copies",
    turn_copies: "Turn",
    mirror_across: "Mirror horizontally",
    mirror_down: "Mirror vertically",
    mirror_both: "Mirror both ways",
    repeat_pick: "Click what to repeat",
    distance: "Distance",
    rotate_angle_hint: "How far Enter turns what's picked about the point: the way a clock's hands go, or the other way with a minus",
    rotate_copy_hint: "Turns a copy of what's picked by the angle about the point, and picks it",
    tools_in_two_columns: "Show the tools in two columns",
    tools_in_one_column: "Show the tools in one column",
    thread_color: "Thread color",
    thread_names: [
        "Black", "Gray", "White", "Red", "Orange", "Yellow", "Green", "Teal", "Blue", "Navy", "Purple", "Pink", "Brown",
    ],
    recent: "Recent",
    thread_chart: "Thread chart",
    basic: "Basic",
    search_code_or_name: "Search code or name",
    clear: "Clear",
    no_threads_found: "No threads found",
    add: "Add",
    new_color: "New color",
    delete: "Delete",
    color: "Color",
    hex: "Hex",
    choose_a_color: "Choose a color, or type its hex code.",
    more_shapes: "More shapes…",
    my_shapes: "My shapes",
    downloaded_shapes: "Downloaded",
    get_shapes: "Get shapes",
    add_a_shape: "Add a shape",
    shape_files: "Drawings and pictures",
    no_shape_found: "No shape found",
    choose_a_drawing: "Choose a drawing (SVG) or a picture with a shape that stands out from what's behind it.",
    loading_shapes: "Loading shapes…",
    couldnt_load_shapes: "Couldn't load the shapes",
    check_the_connection: "Check the connection and try again.",
    try_again: "Try again",
    done: "Done",
    new_shapes: "New shapes",
    all_shapes: "All shapes",
    no_new_shapes: "No new shapes",
    has_every_shape: "The app has every shape there is.",
    no_shapes_found: "No shapes found",
    try_another_word: "Try another word.",
    search_shapes: "Search shapes",
    in_the_app: "In the app",
    downloaded: "Downloaded",
    download: "Download",
    get_designs: "Get designs",
    loading_designs: "Loading designs…",
    couldnt_load_designs: "Couldn't load the designs",
    no_designs_to_get: "No designs yet",
    designs_come_later: "There's nothing to download for now.",
    design_downloaded: "Downloaded",
    couldnt_download: "Couldn't download",
    finish: "Finish",
    text: "Text",
    object_names: ["Run", "Satin", "Fill", "Border"],
    sewn_at: "Estimated time to sew, at {} stitches a minute",
    artwork_size: "The size of the embroidery itself: what a machine goes by, whatever the hoop",
    unit: "Unit",
    units: ["Millimeters", "Centimeters", "Inches", "Points", "Pixels"],
    inches: "in",
    threads: "Threads",

    places: "PLACES",
    home: "Home",
    desktop: "Desktop",
    documents: "Documents",
    downloads: "Downloads",
    computer: "Computer",
    up: "Up a folder",
    close: "Close",
    cancel: "Cancel",
    undo: "Undo",
    redo: "Redo",
    shapes_view: ("Shapes", "Shapes view"),
    thread_view: ("Thread", "Thread view"),
    lines_view: ("Stitch Lines", "Stitch Lines view"),
    player: "Player",
    previous_color: "Previous color",
    previous_stitch: "Previous stitch",
    play: "Play",
    pause: "Pause",
    next_stitch: "Next stitch",
    next_color: "Next color",
    close_player: "Close player",
    back_to_start: "Back to start",
    hide_panels: "Hide panels",
    timeline: "Timeline",
    speed: "Speed",
    stitches_a_second: "{} stitches a second",
    trims: "Trims",
    stops: "Stops",
    color_changes: "Color changes",
    trim: "Trim",
    stop: "Stop",
    color_change: "Color change",
    view_options: ("Show view options", "Hide view options"),
    grid: "Grid",
    needle_points: "Needle points",
    jump_stitches: "Jump stitches",
    sewing_order: "Sewing order",
    sewing_area: "Embroidery area",
    view_sewing_order: "Sewing Order",
    view_needle_points: "Needle Points",
    view_jump_stitches: "Jump Stitches",
    view_realistic_thread: "Realistic Thread",
    view_sewing_area: "Embroidery Area",
    density_heatmap: "Density heatmap",
    view_density_heatmap: "Density Heatmap",
    density_here: "Here {}",
    density_most: "Most {}",
    density_measure: "mm of thread per mm² · too dense from {}",
    gantt_chart: "Gantt Chart",
    close_gantt: "Close Gantt Chart",
    resize_gantt: "Resize Gantt Chart",
    gantt_cut: "Thread cut",
    fit_gantt: "Fit the whole sewing",
    realistic_thread: "Realistic thread",
    thread_look: "Thread",
    thread_thickness: "Thickness",
    thread_light: "Light",
    lights: [
        "Top left",
        "Top",
        "Top right",
        "Left",
        "Straight on",
        "Right",
        "Bottom left",
        "Bottom",
        "Bottom right",
    ],
    preview_on: "Preview on",
    fabric_color: "Fabric color",
    preview_fabric: "Preview fabric",
    no_fabric: "No Fabric",
    fabrics: [
        "T-shirt",
        "Polo",
        "Mesh",
        "Sweatshirt",
        "Sweater",
        "Beanie",
        "Denim",
        "Corduroy",
        "Twill",
        "Canvas",
        "Linen",
        "Wool",
        "Felt",
        "Nylon",
        "Satin",
        "Leather",
        "Towel",
    ],
    back: "Back",
    stitch_length: "Stitch length",
    width: "Width",
    spacing: "Spacing",
    angle: "Angle",
    size: "Size",
    smoothness: "Smoothness",
    square_eraser: "Square eraser",
    round_eraser: "Round eraser",
    nodes: "Nodes",
    split: "Split",
    round_corners: "Round Corners",
    sides_and_points: "Sides and Points",
    corner_radius: "Corner radius",
    corner_kinds: ["Round", "Inverted", "Chamfer"],
    one_corner: "One corner",
    copy: "Copy",
    center_in_hoop: "Center in hoop",
    center_across_hoop: "Center horizontally in hoop",
    center_down_hoop: "Center vertically in hoop",
    flip_horizontal: "Flip horizontal",
    flip_vertical: "Flip vertical",
    turn_left: "Turn left",
    turn_right: "Turn right",
    hide_panel: "Hide panel",
    show_panel: "Show panel",
    clean_view: "Clean view",
    layers: "Layers",
    list_in_sewing_order: "List in Sewing Order",
    panel_options: "Panel options",
    dock_left: "Dock Left",
    dock_right: "Dock Right",
    float: "Float",
    pin: "Pin",
    collapse: "Collapse",
    expand: "Expand",
    nothing_drawn: "Nothing drawn yet.",
    name: "Name",
    rename: "Rename",
    select_layer: "Select",
    deselect_layer: "Deselect",
    hide_layer: "Hide",
    show_layer: "Show",
    lock_layer: "Lock",
    unlock_layer: "Unlock",
    reference_image: "Reference Image…",
    group: "Group",
    paste: "Paste",
    nothing_to_paste: "Nothing to paste",
    no_drawing_copied: "There's nothing to paste on the clipboard. Copy what's picked in a design, or shapes in a drawing program such as Inkscape, and paste here.",
    cut: "Cut",
    couldnt_paste: "Couldn't paste",
    couldnt_copy: "Couldn't copy to the clipboard",
    pasted_with_notes: "Pasted, with something left out",
    ungroup: "Ungroup",
    create_outlines: "Create Outlines",
    restore_lettering: "Restore Lettering",
    a_group: "Group",
    a_design: "Design",
    new_folder: "New Folder",
    a_folder: "Folder",
    move_to_folder: "Move to Folder",
    no_folder: "No Folder",
    remove_folder: "Remove Folder",
    delete_folder: "Delete Folder and Contents",
    move_up: "Move Up",
    move_down: "Move Down",
    fold: "Fold",
    unfold: "Unfold",
    pictures: "Pictures",
    a_reference_image: "Reference image",
    opacity: "Opacity",
    sequence: "Sequence",
    trim_after: "Trim After",
    jump_to_next: "Jump to Next",
    run_to_next: "Run to Next",
    after_this_object: "After this object",
    after_object: "After {}",
    show_letters: "Show the Letters of",
    hide_letters: "Hide the Letters of",
    after_this_letter: "After this letter",
    after_letter: "After letter {}",
    move_layer: "Move",
    stitch_panel: "Stitch",
    use_as_motif: "Use as Motif",
    use_as_motif_hint: "The line picked is repeated over the shapes picked with it, in rows of running stitch.",
    select_to_change_stitch: "Select an object to change its stitch.",
    direction: "Direction",
    sew_straight: "Sew Straight",
    arc: "Arc",
    peak: "Peak",
    wave: "Wave",
    fill_angle: "Fill Angle",
    fill_angle_hint: "Drag across the shape to set the angle; click its line to add points and bend it",
    fade: "Fade",
    flip: "Flip",
    length: "Length",
    pull_comp: "Pull comp.",
    underlay: "Underlay",
    automatic: "Automatic",
    edge_walk: "Edge walk",
    rows: "Rows",
    none: "None",
    inset: "Inset",
    row_gap: "Row gap",
    joins: "Joins",
    reset_joins: "Reset Joins",
    add_join: "Add Join",
    delete_join: "Delete Join",
    zigzag_gap: "Zigzag gap",
    spacing_at: "Fractional spacing",
    satin_style: "Stitch",
    plain_satin: "Satin",
    s_stitch: "S-stitch",
    zig_zag: "Zig-zag",
    satin_pattern: "Pattern",
    satin_corners: "Corners",
    satin_corner_names: ["Round", "Pointed", "Square", "Overlap", "Divided"],
    no_pattern: "None",
    chevron: "Chevron",
    hearts: "Hearts",
    leaves: "Leaves",
    diamonds: "Diamonds",
    stars: "Stars",
    double_wave: "Double Wave",
    margin: "Margin",
    density: "Density",
    center: "Center",
    zigzag: "Zigzag",
    curves: "Curves",
    short_stitches: "Short stitches",
    stitches_row: "Stitches",
    even: "Even",
    lean: "Lean",
    auto_split: "Auto split",
    split_over: "Split over",
    passes: "Passes",
    single: "Single",
    double: "Double",
    triple: "Triple",
    border_note: "Stitches are shorter round a curve, with one in each corner. Each pass goes through the same holes.",
    style: "Style",
    rings: "Rings",
    spiral: "Spiral",
    prong: "Prong",
    cover: "Cover",
    under_the_cover: "Under the cover",
    cell: "Cell",
    tile_width: "Tile width",
    tile_height: "Tile height",
    layout: "Layout",
    fit: "Fit",
    motif_note: "To use a drawing of your own: draw a small line, select it with this shape, and click Use as Motif.",
    contrast: "Contrast",
    cloth: "Fabric",
    light: "Light",
    dark: "Dark",
    remove_background: "Remove background",
    tolerance: "Tolerance",
    photo_note: "One thread in rows across the photo: wide where it's dark, a single line where it's light. Resize it or change these, and it's sewn again.",
    coral: "Coral",
    maze: "Maze",
    detail: "Detail",
    reef_note: "One line of running stitch wandering over the photo, never crossing itself: its loops close together where it's dark, far apart where it's light. Resize it or change these, and it's sewn again.",
    picture: "Picture",
    sew_as: "Sew as",
    photo: "Photo",
    preview: "Preview",
    stitched: "Stitched",
    original: "Original",
    reading_picture: "Reading the picture…",
    nothing_of_photo: "There's nothing to sew of this photo as it's set.",
    nothing_of_picture: "There's nothing to sew of this picture as it's set.",
    place: "Place",
    colors: "Colors",
    smallest_shape: "Smallest shape",
    thin_as_lines: "Thin parts as lines",
    widest_line: "Widest line",
    shapes_note: "Each color of the picture is a shape filled in its own thread; what's thin is a satin column, or a running stitch where it's thinner still. Placed, they're shapes like any others, to reshape and to sew another way.",
    crop: "Crop",
    whole_picture: "Whole Picture",
    smoothing: "Smoothing",
    hue: "Hue",
    saturation: "Saturation",
    brightness: "Brightness",
    opens_to_sew: "Opens as photo or shapes",
    gallery_opens: ("Opens", "Pictures, as a photo or shapes"),
    gallery_show: "Show",
    gallery_filters: ["Embroidery", "Pictures", "All"],
    no_embroidery_here: "No embroidery files here",
    no_pictures_here: "No pictures here",
    reset_to_defaults: "Reset to Defaults",
    pick_a_fill: "Pick a fill to set which way its stitches run",
    aim_hint: "Drag across the fill to set its angle. Drag a point of the line to bend it, or click the line for another point.",
    start: "Start",
    end: "End",
    set_start_point: "Set Start Point",
    set_end_point: "Set End Point",
    start_point: "Start Point",
    end_point: "End Point",
    trim_before: "Trim Before",
    as_planned: "As Planned",
    set_start_point_hint: "Click on the outline where sewing starts. Its mark can be dragged along it.",
    set_end_point_hint: "Click on the outline where sewing ends, near what's sewn next. Its mark can be dragged along it.",
    trim_before_hint: "Cut the thread before this object, however near the one before ends.",
    start_planned_hint: "Broidy chooses where sewing starts, and whether to cut before it.",
    trim_after_hint: "Cut the thread after this object, however near the next one is.",
    jump_to_next_hint: "No cut: the needle is carried to the next object, leaving a thread across to snip by hand.",
    run_to_next_hint: "No cut: running stitches are sewn straight to the next object. They show, unless something sewn later covers them.",
    stop_hint: "The machine stops after this object: to lay appliqué fabric, or foam.",
    end_planned_hint: "Broidy chooses where sewing ends, and sews on to the next object where it's close, or cuts.",
    click_where_sewing_starts: "Click on the outline where sewing starts",
    click_where_sewing_ends: "Click on the outline where sewing ends",
    part_order: "Order",
    set_order: "Set Order",
    order_by_hand: "By Hand",
    set_order_hint: "Click the object's parts on the cloth in the order they're sewn. Where two meet, the one sewn later is on top.",
    order_planned_hint: "Broidy chooses the order the object's parts are sewn in.",
    click_parts_in_order: "Click the parts in the order they're sewn: the last is on top",
    drag_needle_points: "Drag a needle point to move it",
    reset_stitches: "Reset Stitches",
    add_point_before: "Add Point Before",
    add_point_after: "Add Point After",
    delete_point: "Delete Point",
    bring_to_front: "Bring to Front",
    bring_forward: "Bring Forward",
    send_backward: "Send Backward",
    send_to_back: "Send to Back",
    run_row: "Run",
    scale: "Scale",
    apply: "Apply",
    pattern_fill: "Pattern Fill",
    pattern_row: "Pattern",
    pattern_mode: "Mode",
    pattern_modes: ["Motif", "Texture", "Outline"],
    pattern_mode_notes: [
        "The pattern's lines are sewn in a running stitch: an open cover that lets the cloth show.",
        "The pattern is worked into a solid fill: the needle goes down wherever a row crosses one of its lines.",
        "The pattern follows the shape's outline in a running stitch, in place of covering all of it.",
    ],
    pattern_band: "Band",
    meander_patterns: [
        "Classic",
        "Loopy",
        "Geometric",
        "Spiral",
        "Hearts",
        "Leaves",
        "Floral",
        "Pebbles",
        "Stars",
        "Waves",
        "Paisley",
        "Micro",
    ],
    randomness: "Randomness",
    rotation: "Rotation",
    seed: "Seed",
    allow_crossings: "Allow crossings",
    edge_padding: "Edge padding",
    flow_patterns: ["Fur", "Hair", "Feather", "Radial", "Curly", "Scatter"],
    flow_presets: [
        "Short Animal Fur",
        "Long Animal Fur",
        "Soft Teddy Bear",
        "Golden Retriever",
        "Straight Hair",
        "Wavy Hair",
        "Curly Wool",
        "Fine Grass",
        "Sketch Texture",
        "Sunburst",
        "Bird Feather",
    ],
    flow_directions: ["Fixed Angle", "Guide Curves", "Radial", "Boundary Following"],
    edit_guides: "Edit Guides",
    reverse_direction: "Reverse Direction",
    clear_guides: "Clear Guides",
    move_centre: "Move Center",
    reset_centre: "Reset Center",
    inward: "Inward",
    angular_offset: "Angular offset",
    branch_angle: "Branch angle",
    symmetric: "Symmetric",
    turns: "Turns",
    curl_size: "Curl size",
    no_guides_note: "No guide yet, so the strokes follow the angle. Press Edit Guides and draw a line across the shape.",
    no_stem_note: "The stem runs through the middle of the shape at the angle. Press Edit Guides to draw it yourself.",
    guides_hint: "Drag across the shape to draw a guide: the strokes follow it from its first point to its last. Drag a point to reshape it; click a guide to pick it.",
    centre_hint: "Drag the point, or click the shape, to set where the strokes go out from.",
    pick_a_flow: "Pick a Flow Run to set which way its strokes go",
    reverse: "Reverse",
    preset: "Preset",
    regenerate: "Regenerate",
    geometry: "Geometry",
    stitch_part: "Stitch",
    stroke_length: "Stroke length",
    length_variation: "Length variation",
    spacing_variation: "Spacing variation",
    angle_variation: "Angle variation",
    curvature_variation: "Curvature variation",
    position_jitter: "Position jitter",
    allow_overlap: "Allow overlap",
    min_stitch_length: "Min stitch length",
    run_style: "Run style",
    connections: "Connections",
    connection: "Connection",
    flow_joins: ["Auto", "Jump", "Connected", "Trim"],
    flow_join_hints: [
        "A stroke is sewn on to the next only where that lies along the strokes, and the thread is cut between the rest: a clean look, with fewer cuts than one after every stroke.",
        "Nothing is sewn between strokes: the needle jumps short gaps with the thread uncut, to snip afterwards, and long ones are cut.",
        "Every short gap inside the shape is sewn across, and the rest cut: the fewest cuts, and the joining stitches show.",
        "The thread is cut after every stroke: the cleanest look, and the longest to sew.",
    ],
    max_jump: "Max jump length",
    pattern_angle: "Pattern angle",
    custom_pattern: "Custom",
    edit_pattern: "Edit Pattern",
    edit_pattern_notes: [
        "Drag the points to change a copy. The pattern it's made from stays in the gallery.",
        "Drag the points to change this pattern wherever the design uses it.",
    ],
    sashiko_no_points: "A sashiko is drawn by rule: it has no points to move.",
    my_patterns: "My Patterns",
    remove_from_gallery: "Remove from Gallery",
    pattern_point: "Point",
    new_pattern: "New Pattern",
    new_pattern_note: "Click in the drawing to put points, or begin from a shape or an SVG file.",
    pattern_points_note: "Drag a point to move it. Click a line twice for a point more there, a point twice to take it away.",
    pattern_drawing: "Drawing",
    pattern_from_shape: "From a Shape",
    pattern_import_svg: "Import SVG…",
    pattern_on_canvas: "Edit on Canvas",
    pattern_on_canvas_hint: "Opens the pattern in a tab of its own, to draw it with the tools. Save there to keep it.",
    pattern_nothing_in: "There's no line in it to make a pattern of.",
    pattern_too_many: "It has too many points to be a pattern.",
    pattern_tab: "Pattern: {name}",
    pattern_nothing_drawn: "There's nothing drawn to keep as the pattern.",
    applique_position_note: "How much of the cover is inside the piece's edge: under 50% more of it is outside, over 50% more inside. The edge and the tack-down stay covered.",
    coverage: "Coverage",
    coverage_choices: ["Solid", "Open"],
    coverage_notes: [
        "The lines are close enough to cover the cloth.",
        "The lines stand apart, and the cloth shows between them.",
    ],
    fill_style: "Fill Style",
    fill_styles: ["Tatami", "Natural", "Fur", "Thread Painting"],
    adjust_style: "Adjust Style",
    stagger: "Stagger",
    feather: "Feather",
    feather_edges: "Edges",
    feather_ends: ["Start", "End", "Both"],
    feather_sides: ["Inside", "Outside"],
    feather_side_notes: [
        "The ragged ends stop short of the outline: the shape's edge is thin.",
        "The ragged ends go past the outline: the shape is filled whole.",
    ],
    stripes: "Stripes",
    stripe: "Stripe {n}",
    stripe_color: "Color of stripe {n}",
    remove_stripe: "Remove stripe {n}",
    add_stripe: "Add Stripe",
    stripes_note: "The stripes are laid out and then back again: 1 2 3 2 1 2 3…",
    sett: "Sett",
    sett_names: [
        "Gingham",
        "Buffalo Check",
        "Windowpane",
        "Tattersall",
        "Pinstripe",
        "Awning Stripe",
    ],
    ways: ["Both Ways", "One Way"],
    pattern_folders: [
        "Lines",
        "Geometric",
        "Decorative",
        "Floral",
        "Nature",
        "Texture",
        "Sashiko",
    ],
    pattern_names: [
        "Wave",
        "Zigzag",
        "Scallop",
        "Loop",
        "Steps",
        "Arches",
        "Pickets",
        "Vine",
        "Diamonds",
        "Hexagons",
        "Triangles",
        "Squares",
        "Pyramids",
        "Arrows",
        "Crosses",
        "Hearts",
        "Stars",
        "Bows",
        "Sparkles",
        "Crowns",
        "Moons",
        "Drops",
        "Bells",
        "Daisies",
        "Tulips",
        "Buds",
        "Lotus",
        "Lavender",
        "Clover",
        "Roses",
        "Sprigs",
        "Leaves",
        "Mountains",
        "Pines",
        "Mushrooms",
        "Crests",
        "Suns",
        "Clouds",
        "Fish",
        "Pebbles",
        "Ripples",
        "Herringbone",
        "Basket weave",
        "Stipple",
        "Scales",
        "Bricks",
    ],
    stitch_kinds: [
        "Fill",
        "Satin",
        "Run",
        "Contour",
        "Blanket",
        "Appliqué",
        "Meander",
        "Ripple",
        "Cross-stitch",
        "Tartan",
        "Motif",
        "Manual",
        "Border",
        "Sashiko",
        "Flow Run",
        "Couching",
    ],
    motif_layouts: ["Grid", "Brick", "Brick (columns)", "Hexagon", "Hexagon (columns)"],
    pattern_runs: ["Running Stitch", "Fine Run", "Bean Stitch", "Heavy Bean", "Basting"],
    issues: "Issues",
    no_issues: "No issues",
    whole_design: "The whole design",
    ignore_issue: "Ignore",
    restore_issue: "Restore",
    show_ignored: "Show Ignored",
    hide_ignored: "Hide Ignored",
    close_gap: "Close Gap",
    has_issues: "Has issues",
    found_in_places: "Found in {} places; this is the worst.",
    issue_titles: [
        "Bigger than the hoop",
        "Past the hoop's edge",
        "Stitch too long",
        "Thread too short to hold",
        "Thread piles up",
        "Satin too narrow",
        "Satin too wide",
        "Too small to fill",
        "Too many threads",
        "Lettering too small",
        "Narrow for a fill",
        "Gap between fills",
        "Thread shows on top",
        "Needle holes bunched",
        "Motif too small",
        "Stitches too short",
        "Tiny stitches in a row",
        "Completely covered",
    ],
    issue_details: [
        "The design is {0} × {1} mm, and its hoop sews {2} × {3} mm.",
        "The design fits the hoop, but reaches past its edge where it is. Move it towards the middle.",
        "A stitch {0} mm long: more than a machine sews as one. Shorten the stitch length.",
        "A piece of thread {0} mm long between two cuts: it may pull out, and a trimmer can miss it.",
        "{0} mm of thread over one square millimetre (a layer of satin is about 5): stitching that thick is stiff and breaks needles. Open the spacing, or keep objects from lying on each other there.",
        "This satin is only {0} mm wide: too narrow to sew smooth. A running stitch does better.",
        "This satin is up to {0} mm wide: stitches that long get loose and snag. Split them, or use a fill.",
        "Only {0} mm across: too small to hold a row of stitches. Make it bigger, or use a running stitch.",
        "{0} threads: more than a machine's file can name.",
        "Its capitals are {0} mm tall: under 4 mm, letters don't read once they're sewn.",
        "It's only {0} mm wide: satin along it would sew cleaner.",
        "A sliver of cloth {0} mm wide shows between this fill and one sewn before it. Let them overlap a little.",
        "{0} mm of its thread is sewn across the open, where nothing sewn after covers it.",
        "{0} needle holes in a row in all but the same place: the cloth is cut there, and the thread knots.",
        "A motif {0} mm across: too small for its figure to be made out.",
        "Stitches too short for a machine to keep: {0} of them, the shortest {1} mm. A machine that drops short stitches drops them.",
        "{0} stitches one after another that average {1} mm: so little thread moves with each that it frays at the needle and breaks.",
        "All of it is under fills sewn after it: none of it shows.",
    ],
    satin_of: "Satin",
    open_zigzag: "Open Zigzag",
    dont_save: "Don't save",
    save_changes_to: "Save the changes to",
    changes_would_be_lost: "They'll be lost if you don't save them.",
    ok: "OK",
    no_files_here: "No embroidery files or pictures here",
    no_files_hint: "Choose another folder on the left.",
    folder_unread: "This folder couldn't be read.",
    reading_folder: "Reading the folder…",
    unreadable: "Couldn't be read",
    choose_a_file: "Click a file to choose it",

    couldnt_open: "Couldn't open",
    opening: "Opening",
    slow_to_come: "The file is slow to come: it may be kept somewhere else, and on its way to this computer.",
    couldnt_save: "Couldn't save",
    opened_with_notes: "Opened, with something left out",
    couldnt_import: "Couldn't import",
    imported_with_notes: "Imported, with something left out",
    file_ends_early: "The file ends early: stitches may be missing.",
    font_missing: "A font is missing",
    font_missing_line: "“{font}” isn't on this computer. The lettering set in it sews as it was saved; to change it, choose another font for it first.",
    font_not_here: "This font isn't on this computer. Choose another to change the lettering.",
    not_an_embroidery_file: "it isn't a design or a machine file Broidy reads",

    stitch: ["stitch", "stitches", "stitches"],
    thread: ["thread", "threads", "threads"],
    file_found: ["file", "files", "files"],
    size_found: ["size", "sizes", "sizes"],
    design_found: ["design", "designs", "designs"],
    layer: ["layer", "layers", "layers"],
    object_found: ["object", "objects", "objects"],
    issue: ["issue", "issues", "issues"],
    color_block: ["color", "colors", "colors"],
    font_lacking: ["font missing letters", "fonts missing letters", "fonts missing letters"],
    counting: Counting::Two,
    thousands: ',',
    help: "Help",
    whats_new: "What's New in Broidy",
    contact_support: "Contact Support…",
    version_is: "Version {}",
    about_line: "Draw embroidery, see it sewn, and make the file your machine sews.",
    about_rights: "© The Broidy authors. MIT License.",
    about_thanks: "With thanks to ZigZag and the people who make it.",
    credits: "Credits",
    on_github: "GitHub",
    whats_new_in: "What's new in Broidy {}",
    reading_notes: "Reading the release notes…",
    notes_elsewhere: "This version's changes are in its release notes.",
    all_release_notes: "All Release Notes",
    support_title: "Contact Support",
    support_about: "A message to the people who make Broidy. It's posted as an issue on Broidy's page on GitHub, which opens in your browser with the message filled in: you send it there, signed in to GitHub.",
    support_topic: "What it's about",
    support_topics: ["Bug", "Feature request", "Question", "Something else"],
    message: "Message",
    message_hint: "What happened, or what's on your mind",
    sent_with: "Goes with it: {}",
    continue_on_github: "Continue on GitHub",
    add_color_table: "Add color table",
    import_color_table: "Import Color Table…",
    show_color_tables: "Open Color Tables Folder",
    color_tables_hint: "A GIMP palette (.gpl) put in this folder is a color table the next time this is opened",
    color_tables: "Color tables (GIMP palettes)",
    couldnt_add: "Couldn't add",
    not_a_color_table: "It isn't a color table Broidy reads: a GIMP palette (.gpl), as Inkscape and GIMP keep their colors in.",
    color_table_empty: "The color table has no colors in it.",
    assistant: crate::assistant_words::ENGLISH,
    extensions: crate::extension_words::ENGLISH,
    send: crate::send_words::ENGLISH,
    template: crate::template_words::ENGLISH,
    subject: crate::subject_words::ENGLISH,
    lines: crate::lines_words::ENGLISH,
    eye: crate::eye_words::ENGLISH,
    teach: crate::teach_words::ENGLISH,
    flower: crate::flower_words::ENGLISH,
    couching: crate::couching_words::ENGLISH,
    settings: crate::settings_words::ENGLISH,
    mcp_server: "MCP Server",
    mcp_stopped: "Stopped",
    mcp_running: "Running",
    mcp_couldnt_start: "Couldn't start: {}",
    mcp_port_taken: "port {} is in use by another program",
    mcp_about: "Lets an agent on this computer draw in the designs open here, while Broidy is open. Every call is one undo step.",
    mcp_address: "Address",
    mcp_address_about: "Streamable HTTP, answered on this computer only. Whoever has the address can change your designs, and open, save and export files on this computer: give it only to your own agent.",
    mcp_new_code: "New Code",
    mcp_new_code_ask: "Change the address's code?",
    mcp_new_code_about: "An agent that has this address stops reaching Broidy until it's given the new one.",
    mcp_change_code: "Change",
    mcp_connect: "Connect",
    mcp_other: "Other",
    mcp_run_this: "Run this in a terminal:",
    mcp_add_to: "Add this to {}:",
    mcp_beside: "If the file has servers already, put this one in beside them.",
    mcp_other_entry: "Most other clients take this entry in their settings:",
    mcp_clients: "Clients",
    mcp_no_clients: "No agent has connected since Broidy opened.",
    mcp_activity: "Activity",
    mcp_counts: "{} calls · {} requests",
    mcp_no_calls: "No tool calls yet.",
    mcp_tools: "Tools ({})",
    mcp_failed: "Failed",
    copied: "Copied",
};

const PORTUGUESE: Words = Words {
    file: "Arquivo",
    edit: "Editar",
    view: "Visualizar",
    view_zoom_in: "Ampliar",
    view_zoom_out: "Reduzir",
    zoom_to_fit: "Ajustar à janela",
    actual_size: "Tamanho real",
    rulers: "Réguas",
    guides: "Guias",
    clear_ruled: "Limpar guias",
    window: "Janela",
    enter_full_screen: "Entrar em Tela Cheia",
    exit_full_screen: "Sair da Tela Cheia",
    new_design: "Novo desenho",
    your_designs: "Seus bordados",
    update: "Atualizar",
    update_available: "O Broidy {} está disponível",
    relaunch_to_update: "Reabrir para Atualizar",
    update_ready: "O Broidy {} está pronto. Seus bordados abrem de novo como estão.",
    check_for_updates: "Buscar atualizações…",
    checking_for_updates: "Buscando atualizações…",
    up_to_date: "O Broidy está atualizado",
    newest_there_is: "A versão {} é a mais recente.",
    you_have: "Você tem a versão {}.",
    not_now: "Agora não",
    couldnt_check: "Não foi possível buscar atualizações",
    releases_unreached: "Não foi possível acessar as versões. Verifique a conexão e tente de novo.",
    updating_to: "Atualizando para o Broidy {}",
    downloading: "Baixando: {done} de {all} MB",
    update_installing: "Instalando…",
    couldnt_update: "Não foi possível atualizar o Broidy",
    update_unreached: "Não foi possível baixar a nova versão. Verifique a conexão e tente de novo.",
    update_damaged: "O que foi baixado não é o arquivo que a versão tem. Nada foi alterado.",
    update_not_signed: "A nova versão não está assinada como esta. Nada foi alterado.",
    update_not_placed: "Não foi possível colocar a nova versão no lugar desta: {}",
    designs_not_kept: "Não foi possível guardar seus bordados para a nova versão: {}. Nada foi alterado.",
    didnt_start: "O Broidy {} não iniciou",
    put_back: "Esta versão foi colocada de volta, com seus bordados como estavam.",
    save_before_update: "Salve seus bordados primeiro",
    unsaved_before_update: "Ainda não salvos: {names}. Salve ou feche, e clique em {update} de novo.",
    release_page: "Página da versão",
    to_designs: "Bordados",
    last_opened: "Último aberto",
    not_saved_yet: "Ainda não salvo",
    show_as_grid: "Mostrar em grade",
    show_as_list: "Mostrar em lista",
    file_goes_to_trash: if cfg!(target_os = "macos") {
        "O arquivo vai para o Lixo."
    } else {
        "O arquivo vai para a Lixeira."
    },
    never_saved_is_gone: "Nunca foi salvo: não dá para trazer de volta.",
    couldnt_delete: "Não foi possível apagar o arquivo",
    export: "Exportar",
    machine_file: "Arquivo de máquina",
    image: "Imagem",
    artwork: "Arte",
    transparent_preview: "Prévia transparente",
    preview_on_fabric: "Prévia sobre o tecido",
    broidy_design: "Design do Broidy",
    destination: "Destino",
    choose_folder_next: "Escolha a pasta ao exportar",
    selection_remembered: "Sua seleção fica guardada.",
    replace: "Substituir",
    export_files: "Exportar {}",
    replace_files: "Substituir {}?",
    production_worksheet: "Ficha de produção",
    web_page: "Página da web",
    pdf_document: "Documento PDF",
    export_all_formats: "Exportar todos os formatos…",
    all_formats_about: "Todos os formatos de máquina, a ficha e uma imagem, em um .zip",
    export_sizes: "Exportar tamanhos…",
    sizes_about: "O design no maior tamanho que cabe em cada bastidor, com os pontos refeitos para cada tamanho, em um .zip",
    working_out: "Calculando…",
    across_hoop: "Atravessado no bastidor",
    sizes_under: "Um .zip, com uma pasta para cada tamanho.",
    zip_archives: "Arquivos zip",
    already_has: "“{folder}” já tem {files}.",
    couldnt_export: "Não foi possível exportar o design",
    not_all_exported: "Alguns arquivos não foram exportados",
    too_many_threads: "{file}: o design tem {has} linhas (uma parada conta como mais uma), e este tipo de arquivo comporta no máximo {most}.",
    too_many_parts: "{file}: o design tem {has} trechos, e um arquivo PES lista no máximo {most}. Um arquivo PEC o comporta.",
    last_edited: "editado {}",
    first_embroidery: "Desenhe seu primeiro bordado",
    first_embroidery_hint: "Comece um bordado novo e desenhe com as ferramentas, ou abra um arquivo de bordado pela Galeria.",
    now: "agora",
    ago: [
        ["há 1 minuto", "há {} minutos", "há {} minutos"],
        ["há 1 hora", "há {} horas", "há {} horas"],
        ["ontem", "há {} dias", "há {} dias"],
        ["semana passada", "há {} semanas", "há {} semanas"],
        ["mês passado", "há {} meses", "há {} meses"],
        ["ano passado", "há {} anos", "há {} anos"],
    ],
    // The Lettering panel.
    lettering_panel: "Letras",
    font: "Fonte",
    search_fonts: "Buscar fontes",
    browse_fonts: "Explorar fontes",
    all_fonts: "Todas",
    made_for_embroidery: "Feita para bordado",
    show_lacking: "Mostrar",
    hide_lacking: "Ocultar",
    show_fonts_lacking: "Mostrar fontes com letras faltando",
    hide_fonts_lacking: "Ocultar fontes com letras faltando",
    missing_letters: "Letras que faltam: {letters}",
    bold: "Negrito",
    italic: "Itálico",
    capital_height: "Altura",
    tracking: "Tracking",
    kern: "Kerning",
    pair: "Par",
    previous_pair: "Par anterior",
    next_pair: "Próximo par",
    leading: "Entrelinha",
    reset_width: "Redefinir",
    align_lines: "Alinhar",
    align_left: "Alinhar à esquerda",
    align_center: "Centralizar",
    align_right: "Alinhar à direita",
    baseline: "Linha de base",
    straight: "Reta",
    arc_over: "Arco por cima",
    arc_under: "Arco por baixo",
    arc_radius: "Raio",
    put_on_a_path: "Colocar num demarcador",
    click_the_path: "Clique no demarcador que ele deve seguir",
    on_a_path: "Num demarcador",
    straighten: "Endireitar",
    straighten_hint: "Tirar o texto do demarcador",
    path_start: "Início",
    path_end: "Fim",
    path_side: "Lado",
    add_to_design: "Adicionar ao design",
    or_click_the_cloth: "Ou clique no tecido onde o texto deve ficar.",
    your_text: "Seu texto",
    // The Transform panel.
    transform_panel: "Transformar",
    select_to_transform: "Selecione algo para mover, redimensionar ou girar.",
    position: "Posição",
    position_across: "X",
    position_down: "Y",
    reference_point: "Ponto de referência",
    reference_point_hint: "X e Y mostram este ponto; ao redimensionar, ele fica no lugar",
    reference_points: [
        "superior esquerdo",
        "superior",
        "superior direito",
        "esquerdo",
        "centro",
        "direito",
        "inferior esquerdo",
        "inferior",
        "inferior direito",
    ],
    size_across: "L",
    size_down: "A",
    height: "Altura",
    keep_proportions: "Manter proporções",
    proportions_locked: "Proporções travadas",
    proportions_of_image: "Proporções travadas: uma imagem de referência é sempre redimensionada inteira",
    rotate: "Girar",
    rotation_hint: "Quanto está girado: no sentido horário, ou no outro com um sinal de menos",
    flip_over: "Refletir",
    in_hoop: "Bastidor",
    fit_to_hoop: "Encaixar no bastidor",
    shape_modes: "Modos de forma",
    pathfinders: "Pathfinders",
    shape_ways: [
        ("Unir", "Todas como uma só forma, bordada como a da frente."),
        ("Menos frente", "A de trás, menos o que as outras cobrem."),
        ("Menos atrás", "A da frente, menos o que as outras cobrem."),
        ("Interseção", "Onde todas se sobrepõem, bordada como a da frente."),
        ("Excluir", "O que elas cobrem, menos onde se sobrepõem."),
        ("Dividir", "Cada parte em que os contornos se cortam vira uma forma."),
        ("Aparar", "Cada uma perde o que fica escondido sob as da frente."),
        ("Mesclar", "Aparadas, e as de mesma linha e mesmo ponto viram uma só."),
        (
            "Cortar",
            "Das outras, fica o que está dentro da forma da frente, que some.",
        ),
        (
            "Contorno",
            "Os contornos, cortados onde se cruzam, cada pedaço uma linha de ponto corrido.",
        ),
    ],
    path_panel: "Caminho",
    path_ways: [
        ("União", "Todas como uma só forma, bordada como a da frente."),
        ("Diferença", "A de trás, menos o que as outras cobrem."),
        ("Interseção", "Onde todas se sobrepõem, bordada como a da frente."),
        ("Exclusão", "O que elas cobrem, menos onde se sobrepõem."),
        ("Divisão", "Cada forma cortada em pedaços pela da frente, que some."),
        (
            "Cortar caminho",
            "Contornos e linhas cortados onde o contorno da forma da frente os cruza. Uma forma cortada vira o seu contorno, em ponto corrido, e a da frente some.",
        ),
        (
            "Combinar",
            "Todos como um só objeto, desenhado com as linhas de todos e bordado como o da frente.",
        ),
        (
            "Separar",
            "Cada linha com que o objeto é desenhado vira um objeto: a linha em volta de um furo vira uma forma.",
        ),
        (
            "Dividir caminho",
            "Cada pedaço separado vira um objeto, com os furos que tem.",
        ),
        (
            "Separar em colunas",
            "Cada coluna de cetim encontrada em uma forma ou letra vira um objeto, em um grupo: são as partes que Definir ordem põe em ordem, cada uma com o seu corte, o seu início, o seu fim e a sua linha.",
        ),
        ("Fraturar", "Cada parte em que os contornos se cortam vira uma forma."),
        ("Achatar", "Cada uma perde o que fica escondido sob as da frente."),
    ],
    path_needs: [
        "Selecione duas formas ou mais: preenchimentos, cetins ou apliques.",
        "Selecione o que será cortado e, na frente, a forma que corta.",
        "Selecione dois objetos ou mais.",
        "Selecione um objeto desenhado com mais de uma linha.",
        "Selecione um objeto em pedaços separados.",
        "Selecione um cetim com mais de uma coluna: uma letra, por exemplo.",
    ],
    path_unchanged: "Nada mudou: não havia o que fazer assim.",
    outlines_make: [
        "O texto vira suas letras, cada uma uma forma como outra qualquer, em um grupo: remodelada pelos nós como as formas, e não mais composta a partir das palavras.",
        "Uma forma feita de texto volta a ser texto, composto de novo a partir das palavras, onde ela está agora.",
    ],
    outlines_need: [
        "Selecione um texto.",
        "Selecione uma forma que foi feita de texto, com uma fonte que este computador tenha.",
    ],
    sides_points_makes: "Quantos lados um polígono tem, e quantas pontas uma estrela tem e seu raio interno, definidos de novo: em um popover ao lado da linha, vistos no tecido enquanto são definidos.",
    sides_points_wants: "Selecione um polígono ou uma estrela.",
    // The Document panel.
    document_panel: "Documento",
    machine: "Máquina",
    any_machine: "Qualquer máquina",
    search_machines: "Buscar máquinas",
    no_machines_found: "Nenhuma máquina encontrada",
    design_fabric: "Tecido",
    design_fabrics: [
        "Tecido plano",
        "Tecido plano leve",
        "Malha",
        "Malha elástica",
        "Boné",
        "Boné desestruturado",
        "Toalha e felpudos",
        "Couro e vinil",
    ],
    hoop: "Bastidor",
    custom_hoop: "Personalizado",
    hoop_size: "Tamanho",
    hoop_width: "Largura do bastidor",
    hoop_height: "Altura do bastidor",
    sewing: "Ao bordar",
    sewing_options: [
        (
            "Camadas",
            "Remover sobreposições",
            "Ligado: um preenchimento não é bordado onde outro, bordado por cima, vai cobri-lo, a não ser por uma pequena faixa mantida sob a borda, para o tecido não aparecer entre os dois. Menos linha, e um bordado mais plano. Desligado: cada preenchimento é bordado inteiro, um sobre o outro.",
        ),
        (
            "Linhas",
            "Agrupar linhas",
            "Ligado: cada linha é bordada no menor número de vezes que as camadas permitem, com menos trocas de linha. O que fica por cima de algo continua sendo bordado depois, e a lista de camadas não muda. Desligado: o bordado segue a ordem da lista.",
        ),
        (
            "Ordem",
            "Ordem de boné",
            "Ligado: o bordado é feito como um boné pede, do meio para fora e da aba para cima, inclusive as fileiras dos preenchimentos, trocando de linha só quando isso custa menos do que voltar. A ordem é definida para você: não pode ser mudada à mão, e agrupar linhas não faz diferença. Desligado: a ordem é a que você define.",
        ),
        (
            "Percurso",
            "Sobre o preenchimento",
            "Ligado: onde a linha não consegue ir escondida de uma parte de um objeto à seguinte, ela é bordada por cima de um preenchimento que já está bordado ali, e aparece sobre ele, em vez de ser cortada. Desligado: a linha é cortada.",
        ),
    ],
    narrow_satin: "Cetim estreito",
    narrow_satin_hint: "Um cetim mais estreito do que isto aparece entre os problemas como melhor em ponto corrido. A largura mínima que ainda fica limpa depende do tecido e da linha. Os pontos em si não mudam.",
    shortest_stitch: "ponto mais curto {}",
    cap_order_note: "A ordem de boné está ligada: a ordem é definida para você. Desligue-a no painel Documento para ordenar à mão.",
    // (The file's and the bar's, again.)
    new: "Novo",
    open: "Abrir",
    open_recent: "Abrir recente",
    import: "Importar",
    gallery: "Galeria",
    save: "Salvar",
    save_as: "Salvar como",
    nothing_opened_lately: "Nada aberto ultimamente",
    about: "Sobre o Broidy",
    hide: "Ocultar Broidy",
    hide_others: "Ocultar outros",
    show_all: "Mostrar tudo",
    quit: "Encerrar Broidy",

    untitled: "Sem título",
    designs: "Bordados do Broidy",
    machine_files: "Arquivos de máquina",
    embroidery_files: "Arquivos de bordado e imagens",
    drawings: "Desenhos",
    import_files: "Arquivos de bordado",

    zoom_in: "Aumentar",
    zoom_out: "Diminuir",
    fit_hoop: "Ajustar ao bastidor",
    zoom: "Zoom",
    zoom_sizes: "Tamanhos de zoom",
    select: "Selecionar",
    hand: "Mão",
    run: "Ponto corrido",
    line: "Linha",
    rectangle: "Retângulo",
    ellipse: "Elipse",
    polygon: "Polígono",
    star: "Estrela",
    in_line: "alinhado",
    sides: "Lados",
    star_points: "Pontas",
    star_inner: "Raio interno",
    border: "Borda",
    satin: "Ponto cetim",
    satin_column: "Coluna de cetim",
    fill: "Ponto de preenchimento",
    blob_brush: "Pincel de bolhas",
    brush: "Pincel",
    brush_styles: [
        "Redondo",
        "Afilado",
        "Caligrafia",
        "Esfumado",
        "Cerdas",
        "Rabisco",
        "Grama",
        "Estrelas",
        "Corações",
        "Folhas",
    ],
    pen: "Caneta",
    curvature: "Curvatura",
    eraser: "Borracha",
    scissors: "Tesoura",
    shapes: "Formas",
    type_tool: "Texto",
    type_on_a_path: "Texto no demarcador",
    measure: "Medir",
    eyedropper: "Conta-gotas",
    repeat: "Repetir",
    circle: "Círculo",
    kaleidoscope: "Caleidoscópio",
    mirror: "Espelhar",
    gap: "Espaço",
    count: "Quantidade",
    copies: "Cópias",
    turn_copies: "Girar",
    mirror_across: "Espelhar na horizontal",
    mirror_down: "Espelhar na vertical",
    mirror_both: "Espelhar nos dois sentidos",
    repeat_pick: "Clique no que repetir",
    distance: "Distância",
    rotate_angle_hint: "Quanto o Enter gira o que está selecionado em torno do ponto: no sentido horário, ou no outro com um sinal de menos",
    rotate_copy_hint: "Gira uma cópia do que está selecionado pelo ângulo em torno do ponto, e a seleciona",
    tools_in_two_columns: "Mostrar as ferramentas em duas colunas",
    tools_in_one_column: "Mostrar as ferramentas em uma coluna",
    thread_color: "Cor da linha",
    thread_names: [
        "Preto",
        "Cinza",
        "Branco",
        "Vermelho",
        "Laranja",
        "Amarelo",
        "Verde",
        "Azul-petróleo",
        "Azul",
        "Azul-marinho",
        "Roxo",
        "Rosa",
        "Marrom",
    ],
    recent: "Recentes",
    thread_chart: "Tabela de linhas",
    basic: "Básicas",
    search_code_or_name: "Buscar código ou nome",
    clear: "Limpar",
    no_threads_found: "Nenhuma linha encontrada",
    add: "Adicionar",
    new_color: "Nova cor",
    delete: "Apagar",
    color: "Cor",
    hex: "Hex",
    choose_a_color: "Escolha uma cor ou digite o código hexadecimal.",
    more_shapes: "Mais formas…",
    my_shapes: "Minhas formas",
    downloaded_shapes: "Baixadas",
    get_shapes: "Baixar formas",
    add_a_shape: "Adicionar forma",
    shape_files: "Desenhos e imagens",
    no_shape_found: "Nenhuma forma encontrada",
    choose_a_drawing: "Escolha um desenho (SVG) ou uma imagem com uma forma que se destaque do fundo.",
    loading_shapes: "Carregando formas…",
    couldnt_load_shapes: "Não foi possível carregar as formas",
    check_the_connection: "Verifique a conexão e tente de novo.",
    try_again: "Tentar de novo",
    done: "OK",
    new_shapes: "Novas",
    all_shapes: "Todas",
    no_new_shapes: "Nenhuma forma nova",
    has_every_shape: "O app já tem todas as formas.",
    no_shapes_found: "Nenhuma forma encontrada",
    try_another_word: "Tente outra palavra.",
    search_shapes: "Buscar formas",
    in_the_app: "No app",
    downloaded: "Baixada",
    download: "Baixar",
    get_designs: "Baixar bordados",
    loading_designs: "Carregando bordados…",
    couldnt_load_designs: "Não foi possível carregar os bordados",
    no_designs_to_get: "Nenhum bordado ainda",
    designs_come_later: "Por enquanto não há nada para baixar.",
    design_downloaded: "Baixado",
    couldnt_download: "Não foi possível baixar",
    finish: "Concluir",
    text: "Texto",
    object_names: ["Corrido", "Cetim", "Preenchimento", "Borda"],
    sewn_at: "Tempo estimado de bordado, a {} pontos por minuto",
    artwork_size: "O tamanho do bordado em si: é o que a máquina considera, seja qual for o bastidor",
    unit: "Unidade",
    units: ["Milímetros", "Centímetros", "Polegadas", "Pontos", "Pixels"],
    inches: "pol",
    threads: "Linhas",

    places: "LOCAIS",
    home: "Início",
    desktop: "Área de Trabalho",
    documents: "Documentos",
    downloads: "Downloads",
    computer: "Computador",
    up: "Subir uma pasta",
    close: "Fechar",
    cancel: "Cancelar",
    undo: "Desfazer",
    redo: "Refazer",
    shapes_view: ("Formas", "Ver formas"),
    thread_view: ("Linha", "Ver linha"),
    lines_view: ("Linhas de ponto", "Ver linhas de ponto"),
    player: "Player",
    previous_color: "Cor anterior",
    previous_stitch: "Ponto anterior",
    play: "Tocar",
    pause: "Pausar",
    next_stitch: "Próximo ponto",
    next_color: "Próxima cor",
    close_player: "Fechar o player",
    back_to_start: "Voltar ao início",
    hide_panels: "Ocultar painéis",
    timeline: "Linha do tempo",
    speed: "Velocidade",
    stitches_a_second: "{} pontos por segundo",
    trims: "Cortes",
    stops: "Paradas",
    color_changes: "Trocas de cor",
    trim: "Corte",
    stop: "Parada",
    color_change: "Troca de cor",
    view_options: ("Mostrar opções de visualização", "Ocultar opções de visualização"),
    grid: "Grade",
    needle_points: "Pontos da agulha",
    jump_stitches: "Pontos de salto",
    sewing_order: "Ordem do bordado",
    sewing_area: "Área de bordado",
    view_sewing_order: "Ordem do bordado",
    view_needle_points: "Pontos da agulha",
    view_jump_stitches: "Pontos de salto",
    view_realistic_thread: "Linha realista",
    view_sewing_area: "Área de bordado",
    density_heatmap: "Mapa de calor",
    view_density_heatmap: "Mapa de calor",
    density_here: "Aqui {}",
    density_most: "Máximo {}",
    density_measure: "mm de linha por mm² · denso demais a partir de {}",
    gantt_chart: "Gráfico de Gantt",
    close_gantt: "Fechar gráfico de Gantt",
    resize_gantt: "Redimensionar gráfico de Gantt",
    gantt_cut: "Corte de linha",
    fit_gantt: "Ajustar ao bordado inteiro",
    realistic_thread: "Linha realista",
    thread_look: "Linha",
    thread_thickness: "Espessura",
    thread_light: "Luz",
    lights: [
        "Em cima à esquerda",
        "Em cima",
        "Em cima à direita",
        "À esquerda",
        "De frente",
        "À direita",
        "Embaixo à esquerda",
        "Embaixo",
        "Embaixo à direita",
    ],
    preview_on: "Visualizar sobre",
    fabric_color: "Cor do tecido",
    preview_fabric: "Tecido da prévia",
    no_fabric: "Sem tecido",
    fabrics: [
        "Camiseta",
        "Polo",
        "Malha furadinha",
        "Moletom",
        "Suéter",
        "Gorro",
        "Jeans",
        "Veludo cotelê",
        "Sarja",
        "Lona",
        "Linho",
        "Lã",
        "Feltro",
        "Náilon",
        "Cetim",
        "Couro",
        "Toalha",
    ],
    back: "Voltar",
    stitch_length: "Comprimento do ponto",
    width: "Largura",
    spacing: "Espaçamento",
    angle: "Ângulo",
    size: "Tamanho",
    smoothness: "Suavidade",
    square_eraser: "Borracha quadrada",
    round_eraser: "Borracha redonda",
    nodes: "Nós",
    split: "Dividir",
    round_corners: "Arredondar cantos",
    sides_and_points: "Lados e pontas",
    corner_radius: "Raio do canto",
    corner_kinds: ["Redondo", "Invertido", "Chanfro"],
    one_corner: "Um canto",
    copy: "Copiar",
    center_in_hoop: "Centralizar no bastidor",
    center_across_hoop: "Centralizar na horizontal no bastidor",
    center_down_hoop: "Centralizar na vertical no bastidor",
    flip_horizontal: "Refletir na horizontal",
    flip_vertical: "Refletir na vertical",
    turn_left: "Girar para a esquerda",
    turn_right: "Girar para a direita",
    hide_panel: "Ocultar painel",
    show_panel: "Mostrar painel",
    clean_view: "Visão limpa",
    layers: "Camadas",
    list_in_sewing_order: "Listar na ordem do bordado",
    panel_options: "Opções do painel",
    dock_left: "Encaixar à esquerda",
    dock_right: "Encaixar à direita",
    float: "Flutuar",
    pin: "Fixar",
    collapse: "Recolher",
    expand: "Expandir",
    nothing_drawn: "Nada desenhado ainda.",
    name: "Nome",
    rename: "Renomear",
    select_layer: "Selecionar",
    deselect_layer: "Desmarcar",
    hide_layer: "Ocultar",
    show_layer: "Mostrar",
    lock_layer: "Bloquear",
    unlock_layer: "Desbloquear",
    reference_image: "Imagem de referência…",
    group: "Agrupar",
    paste: "Colar",
    nothing_to_paste: "Nada para colar",
    no_drawing_copied: "Não há nada para colar na área de transferência. Copie o que está selecionado num design, ou formas num programa de desenho, como o Inkscape, e cole aqui.",
    cut: "Recortar",
    couldnt_paste: "Não foi possível colar",
    couldnt_copy: "Não foi possível copiar para a área de transferência",
    pasted_with_notes: "Colado, com algo deixado de fora",
    ungroup: "Desagrupar",
    create_outlines: "Criar contornos",
    restore_lettering: "Restaurar texto",
    a_group: "Grupo",
    a_design: "Desenho",
    new_folder: "Nova pasta",
    a_folder: "Pasta",
    move_to_folder: "Mover para a pasta",
    no_folder: "Nenhuma pasta",
    remove_folder: "Remover pasta",
    delete_folder: "Excluir pasta e conteúdo",
    move_up: "Mover para cima",
    move_down: "Mover para baixo",
    fold: "Recolher",
    unfold: "Expandir",
    pictures: "Imagens",
    a_reference_image: "Imagem de referência",
    opacity: "Opacidade",
    sequence: "Sequência",
    trim_after: "Cortar depois",
    jump_to_next: "Saltar para o próximo",
    run_to_next: "Ponto corrido até o próximo",
    after_this_object: "Depois deste objeto",
    after_object: "Depois de {}",
    show_letters: "Mostrar as letras de",
    hide_letters: "Ocultar as letras de",
    after_this_letter: "Depois desta letra",
    after_letter: "Depois da letra {}",
    move_layer: "Mover",
    stitch_panel: "Ponto",
    use_as_motif: "Usar como motivo",
    use_as_motif_hint: "O traço selecionado é repetido sobre as formas selecionadas com ele, em fileiras de ponto corrido.",
    select_to_change_stitch: "Selecione um objeto para mudar o ponto.",
    direction: "Direção",
    sew_straight: "Bordar reto",
    arc: "Arco",
    peak: "Pico",
    wave: "Onda",
    fill_angle: "Ângulo do preenchimento",
    fill_angle_hint: "Arraste sobre a forma para definir o ângulo; clique na linha para adicionar pontos e curvá-la",
    fade: "Esmaecer",
    flip: "Espelhar",
    length: "Comprimento",
    pull_comp: "Comp. tração",
    underlay: "Reforço",
    automatic: "Automático",
    edge_walk: "Contorno",
    rows: "Fileiras",
    none: "Nenhum",
    inset: "Recuo",
    row_gap: "Vão das fileiras",
    joins: "Junções",
    reset_joins: "Redefinir junções",
    add_join: "Adicionar junção",
    delete_join: "Excluir junção",
    zigzag_gap: "Vão do zigue-zague",
    spacing_at: "Espaçamento fracionário",
    satin_style: "Ponto",
    plain_satin: "Cetim",
    s_stitch: "Ponto S",
    zig_zag: "Zigue-zague",
    satin_pattern: "Padrão",
    satin_corners: "Cantos",
    satin_corner_names: ["Redondo", "Pontiagudo", "Quadrado", "Sobreposto", "Dividido"],
    no_pattern: "Nenhum",
    chevron: "Chevron",
    hearts: "Corações",
    leaves: "Folhas",
    diamonds: "Losangos",
    stars: "Estrelas",
    double_wave: "Onda dupla",
    margin: "Margem",
    density: "Densidade",
    center: "Central",
    zigzag: "Zigue-zague",
    curves: "Curvas",
    short_stitches: "Pontos curtos",
    stitches_row: "Pontos",
    even: "Uniforme",
    lean: "Inclinação",
    auto_split: "Divisão auto",
    split_over: "Dividir acima de",
    passes: "Passadas",
    single: "Simples",
    double: "Duplo",
    triple: "Triplo",
    border_note: "Os pontos encurtam nas curvas, com um em cada canto. Cada passada passa pelos mesmos furos.",
    style: "Estilo",
    rings: "Anéis",
    spiral: "Espiral",
    prong: "Ponta",
    cover: "Cobertura",
    under_the_cover: "Sob a cobertura",
    cell: "Célula",
    tile_width: "Ladrilho (largura)",
    tile_height: "Ladrilho (altura)",
    layout: "Disposição",
    fit: "Ajustar",
    motif_note: "Para usar um desenho seu: desenhe um traço pequeno, selecione-o junto com esta forma e clique em Usar como motivo.",
    contrast: "Contraste",
    cloth: "Tecido",
    light: "Claro",
    dark: "Escuro",
    remove_background: "Remover fundo",
    tolerance: "Tolerância",
    photo_note: "Uma só linha em fileiras ao longo da foto: larga onde a foto é escura, um traço único onde é clara. Redimensione-a ou altere estes ajustes, e ela é bordada de novo.",
    coral: "Coral",
    maze: "Labirinto",
    detail: "Detalhe",
    reef_note: "Uma só linha de ponto corrido que passeia pela foto sem nunca se cruzar: as voltas juntas onde a foto é escura, afastadas onde é clara. Redimensione-a ou altere estes ajustes, e ela é bordada de novo.",
    picture: "Imagem",
    sew_as: "Bordar como",
    photo: "Foto",
    preview: "Prévia",
    stitched: "Bordado",
    original: "Original",
    reading_picture: "Lendo a imagem…",
    nothing_of_photo: "Não há nada para bordar desta foto com estes ajustes.",
    nothing_of_picture: "Não há nada para bordar desta imagem com estes ajustes.",
    place: "Colocar",
    colors: "Cores",
    smallest_shape: "Menor forma",
    thin_as_lines: "Partes finas como traços",
    widest_line: "Traço mais largo",
    shapes_note: "Cada cor da imagem vira uma forma preenchida com a sua linha; o que é fino vira coluna de cetim, ou ponto corrido onde é mais fino ainda. Depois de colocadas, são formas como quaisquer outras: para remodelar e bordar de outro jeito.",
    crop: "Recorte",
    whole_picture: "Imagem inteira",
    smoothing: "Suavização",
    hue: "Matiz",
    saturation: "Saturação",
    brightness: "Brilho",
    opens_to_sew: "Abre como foto ou formas",
    gallery_opens: ("Abre", "Imagens, como foto ou formas"),
    gallery_show: "Mostrar",
    gallery_filters: ["Bordados", "Imagens", "Tudo"],
    no_embroidery_here: "Nenhum arquivo de bordado aqui",
    no_pictures_here: "Nenhuma imagem aqui",
    reset_to_defaults: "Restaurar padrões",
    pick_a_fill: "Selecione um preenchimento para definir a direção dos pontos",
    aim_hint: "Arraste sobre o preenchimento para definir o ângulo. Arraste um ponto da linha para curvá-la ou clique na linha para criar outro ponto.",
    start: "Início",
    end: "Fim",
    set_start_point: "Definir ponto de início",
    set_end_point: "Definir ponto de fim",
    start_point: "Ponto de início",
    end_point: "Ponto de fim",
    trim_before: "Cortar antes",
    as_planned: "Como planejado",
    set_start_point_hint: "Clique no contorno onde a costura começa. A marca pode ser arrastada ao longo dele.",
    set_end_point_hint: "Clique no contorno onde a costura termina, perto do que vem depois. A marca pode ser arrastada ao longo dele.",
    trim_before_hint: "Cortar a linha antes deste objeto, por mais perto que o anterior termine.",
    start_planned_hint: "O Broidy escolhe onde a costura começa e se corta antes dela.",
    trim_after_hint: "Cortar a linha depois deste objeto, por mais perto que esteja o próximo.",
    jump_to_next_hint: "Sem corte: a agulha é levada ao próximo objeto, deixando um fio solto para cortar à mão.",
    run_to_next_hint: "Sem corte: pontos corridos vão direto ao próximo objeto. Eles aparecem, a menos que algo costurado depois os cubra.",
    stop_hint: "A máquina para depois deste objeto: para pôr o tecido do aplique ou a espuma.",
    end_planned_hint: "O Broidy escolhe onde a costura termina, e segue para o próximo objeto quando está perto, ou corta.",
    click_where_sewing_starts: "Clique no contorno onde a costura começa",
    click_where_sewing_ends: "Clique no contorno onde a costura termina",
    part_order: "Ordem",
    set_order: "Definir ordem",
    order_by_hand: "À mão",
    set_order_hint: "Clique nas partes do objeto, no tecido, na ordem em que são bordadas. Onde duas se encontram, a bordada depois fica por cima.",
    order_planned_hint: "O Broidy escolhe a ordem em que as partes do objeto são bordadas.",
    click_parts_in_order: "Clique nas partes na ordem em que são bordadas: a última fica por cima",
    drag_needle_points: "Arraste um ponto da agulha para movê-lo",
    reset_stitches: "Restaurar pontos",
    add_point_before: "Adicionar ponto antes",
    add_point_after: "Adicionar ponto depois",
    delete_point: "Excluir ponto",
    bring_to_front: "Trazer para a frente",
    bring_forward: "Avançar",
    send_backward: "Recuar",
    send_to_back: "Enviar para trás",
    run_row: "Corrido",
    scale: "Escala",
    apply: "Aplicar",
    pattern_fill: "Padrão",
    pattern_row: "Padrão",
    pattern_mode: "Modo",
    pattern_modes: ["Motivo", "Textura", "Contorno"],
    pattern_mode_notes: [
        "As linhas do padrão são bordadas em ponto corrido: uma cobertura aberta, que deixa o tecido aparecer.",
        "O padrão é trabalhado dentro de um preenchimento cheio: a agulha desce onde cada fileira cruza uma das suas linhas.",
        "O padrão segue o contorno da forma em ponto corrido, em vez de cobri-la toda.",
    ],
    pattern_band: "Faixa",
    meander_patterns: [
        "Clássico",
        "Laços",
        "Geométrico",
        "Espiral",
        "Corações",
        "Folhas",
        "Floral",
        "Pedrinhas",
        "Estrelas",
        "Ondas",
        "Paisley",
        "Micro",
    ],
    randomness: "Aleatoriedade",
    rotation: "Rotação",
    seed: "Semente",
    allow_crossings: "Permitir cruzamentos",
    edge_padding: "Margem da borda",
    flow_patterns: ["Pelo", "Cabelo", "Pena", "Radial", "Cacheado", "Espalhado"],
    flow_presets: [
        "Pelo curto",
        "Pelo longo",
        "Ursinho de pelúcia",
        "Golden retriever",
        "Cabelo liso",
        "Cabelo ondulado",
        "Lã cacheada",
        "Grama fina",
        "Esboço",
        "Raios de sol",
        "Pena de pássaro",
    ],
    flow_directions: ["Ângulo fixo", "Curvas-guia", "Radial", "Seguir o contorno"],
    edit_guides: "Editar guias",
    reverse_direction: "Inverter direção",
    clear_guides: "Limpar guias",
    move_centre: "Mover centro",
    reset_centre: "Redefinir centro",
    inward: "Para dentro",
    angular_offset: "Deslocamento angular",
    branch_angle: "Ângulo dos ramos",
    symmetric: "Simétrico",
    turns: "Voltas",
    curl_size: "Tamanho do cacho",
    no_guides_note: "Ainda não há guia, então os traços seguem o ângulo. Clique em Editar guias e desenhe uma linha sobre a forma.",
    no_stem_note: "A haste passa pelo meio da forma, no ângulo definido. Clique em Editar guias para desenhá-la você mesmo.",
    guides_hint: "Arraste sobre a forma para desenhar uma guia: os traços a seguem do primeiro ponto ao último. Arraste um ponto para remodelá-la; clique em uma guia para selecioná-la.",
    centre_hint: "Arraste o ponto, ou clique na forma, para definir de onde os traços partem.",
    pick_a_flow: "Selecione um Flow Run para definir a direção dos traços",
    reverse: "Inverter",
    preset: "Predefinição",
    regenerate: "Gerar de novo",
    geometry: "Geometria",
    stitch_part: "Ponto",
    stroke_length: "Comprimento do traço",
    length_variation: "Variação do comprimento",
    spacing_variation: "Variação do espaçamento",
    angle_variation: "Variação do ângulo",
    curvature_variation: "Variação da curvatura",
    position_jitter: "Desvio de posição",
    allow_overlap: "Permitir sobreposição",
    min_stitch_length: "Ponto mínimo",
    run_style: "Estilo do ponto",
    connections: "Conexões",
    connection: "Conexão",
    flow_joins: ["Automático", "Salto", "Conectado", "Corte"],
    flow_join_hints: [
        "Um traço só é costurado ao seguinte onde isso segue a direção dos traços, e a linha é cortada entre os demais: um visual limpo, com menos cortes do que um depois de cada traço.",
        "Nada é costurado entre os traços: a agulha salta os espaços curtos sem cortar a linha, para aparar depois, e os longos são cortados.",
        "Todo espaço curto dentro da forma é costurado, e o resto é cortado: menos cortes, e os pontos de ligação aparecem.",
        "A linha é cortada depois de cada traço: o visual mais limpo e o bordado mais demorado.",
    ],
    max_jump: "Salto máximo",
    pattern_angle: "Ângulo do padrão",
    custom_pattern: "Personalizado",
    edit_pattern: "Editar padrão",
    edit_pattern_notes: [
        "Arraste os pontos para alterar uma cópia. O padrão de origem continua na galeria.",
        "Arraste os pontos para alterar este padrão em todo lugar onde o desenho o usa.",
    ],
    sashiko_no_points: "Um sashiko é desenhado por regra: não tem pontos para mover.",
    my_patterns: "Meus padrões",
    remove_from_gallery: "Remover da galeria",
    pattern_point: "Ponto",
    new_pattern: "Novo padrão",
    new_pattern_note: "Clique no desenho para pôr pontos, ou comece de uma forma ou de um arquivo SVG.",
    pattern_points_note: "Arraste um ponto para movê-lo. Clique duas vezes numa linha para pôr mais um ponto ali, e duas vezes num ponto para tirá-lo.",
    pattern_drawing: "Desenho",
    pattern_from_shape: "De uma forma",
    pattern_import_svg: "Importar SVG…",
    pattern_on_canvas: "Editar na tela",
    pattern_on_canvas_hint: "Abre o padrão numa aba própria, para desenhá-lo com as ferramentas. Salve ali para guardá-lo.",
    pattern_nothing_in: "Não há nenhuma linha nele para fazer um padrão.",
    pattern_too_many: "Tem pontos demais para ser um padrão.",
    pattern_tab: "Padrão: {name}",
    pattern_nothing_drawn: "Não há nada desenhado para guardar como padrão.",
    applique_position_note: "Quanto da cobertura fica para dentro da borda da peça: abaixo de 50% mais para fora, acima de 50% mais para dentro. A borda e o alinhavo ficam sempre cobertos.",
    coverage: "Cobertura",
    coverage_choices: ["Sólida", "Aberta"],
    coverage_notes: [
        "As linhas ficam juntas o bastante para cobrir o tecido.",
        "As linhas ficam afastadas, e o tecido aparece entre elas.",
    ],
    fill_style: "Estilo do preenchimento",
    fill_styles: ["Tatami", "Natural", "Pelo", "Pintura de agulha"],
    adjust_style: "Ajustar estilo",
    stagger: "Escalonamento",
    feather: "Desfiado",
    feather_edges: "Bordas",
    feather_ends: ["Início", "Fim", "Ambas"],
    feather_sides: ["Dentro", "Fora"],
    feather_side_notes: [
        "As pontas irregulares param antes do contorno: a borda da forma fica rala.",
        "As pontas irregulares passam do contorno: a forma fica toda preenchida.",
    ],
    stripes: "Listras",
    stripe: "Listra {n}",
    stripe_color: "Cor da listra {n}",
    remove_stripe: "Remover a listra {n}",
    add_stripe: "Adicionar listra",
    stripes_note: "As listras vão e voltam: 1 2 3 2 1 2 3…",
    sett: "Padronagem",
    sett_names: [
        "Vichy",
        "Xadrez búfalo",
        "Janela",
        "Tattersall",
        "Risca de giz",
        "Listra de toldo",
    ],
    ways: ["Dois sentidos", "Um sentido"],
    pattern_folders: [
        "Linhas",
        "Geométricos",
        "Decorativos",
        "Florais",
        "Natureza",
        "Textura",
        "Sashiko",
    ],
    pattern_names: [
        "Onda",
        "Zigue-zague",
        "Festão",
        "Laçada",
        "Degraus",
        "Arcos",
        "Cerca",
        "Ramo",
        "Losangos",
        "Hexágonos",
        "Triângulos",
        "Quadrados",
        "Pirâmides",
        "Setas",
        "Cruzes",
        "Corações",
        "Estrelas",
        "Laços",
        "Brilhos",
        "Coroas",
        "Luas",
        "Gotas",
        "Sinos",
        "Margaridas",
        "Tulipas",
        "Botões",
        "Lótus",
        "Lavanda",
        "Trevo",
        "Rosas",
        "Raminhos",
        "Folhas",
        "Montanhas",
        "Pinheiros",
        "Cogumelos",
        "Ondas do mar",
        "Sóis",
        "Nuvens",
        "Peixes",
        "Seixos",
        "Ondulações",
        "Espinha de peixe",
        "Cestaria",
        "Pontilhado",
        "Escamas",
        "Tijolos",
    ],
    stitch_kinds: [
        "Preenchimento",
        "Cetim",
        "Corrido",
        "Contorno",
        "Caseado",
        "Aplicação",
        "Meandro",
        "Ondulado",
        "Ponto cruz",
        "Tartan",
        "Motivo",
        "Manual",
        "Borda",
        "Sashiko",
        "Flow Run",
        "Couching",
    ],
    motif_layouts: ["Grade", "Tijolo", "Tijolo (colunas)", "Hexágono", "Hexágono (colunas)"],
    pattern_runs: [
        "Ponto corrido",
        "Corrido fino",
        "Ponto triplo",
        "Triplo reforçado",
        "Alinhavo",
    ],
    issues: "Problemas",
    no_issues: "Nenhum problema",
    whole_design: "O bordado inteiro",
    ignore_issue: "Ignorar",
    restore_issue: "Restaurar",
    show_ignored: "Mostrar ignorados",
    hide_ignored: "Ocultar ignorados",
    close_gap: "Fechar fresta",
    has_issues: "Com problemas",
    found_in_places: "Encontrado em {} lugares; este é o pior.",
    issue_titles: [
        "Maior que o bastidor",
        "Passa da borda do bastidor",
        "Ponto longo demais",
        "Linha curta demais para firmar",
        "Linha acumulada",
        "Cetim estreito demais",
        "Cetim largo demais",
        "Pequeno demais para preencher",
        "Linhas demais",
        "Letras pequenas demais",
        "Estreito para preenchimento",
        "Fresta entre preenchimentos",
        "Linha aparente por cima",
        "Furos de agulha amontoados",
        "Motivo pequeno demais",
        "Pontos curtos demais",
        "Pontos minúsculos em sequência",
        "Totalmente coberto",
    ],
    issue_details: [
        "O bordado tem {0} × {1} mm, e o bastidor borda {2} × {3} mm.",
        "O bordado cabe no bastidor, mas passa da borda onde está. Mova-o para o meio.",
        "Um ponto de {0} mm: mais do que a máquina faz de uma vez. Diminua o comprimento do ponto.",
        "Um pedaço de linha de {0} mm entre dois cortes: pode soltar, e o cortador pode não pegá-lo.",
        "{0} mm de linha em um milímetro quadrado (uma camada de cetim tem cerca de 5): um bordado tão grosso fica duro e quebra agulhas. Aumente o espaçamento, ou evite objetos uns sobre os outros ali.",
        "Este cetim tem só {0} mm de largura: estreito demais para ficar liso. Um ponto corrido fica melhor.",
        "Este cetim chega a {0} mm de largura: pontos tão longos ficam frouxos e enroscam. Divida-os, ou use um preenchimento.",
        "Só {0} mm de tamanho: pequeno demais para uma fileira de pontos. Aumente, ou use um ponto corrido.",
        "{0} linhas: mais do que o arquivo da máquina consegue guardar.",
        "As maiúsculas têm {0} mm de altura: abaixo de 4 mm, as letras não ficam legíveis depois de bordadas.",
        "Tem só {0} mm de largura: um cetim ao longo dele ficaria mais limpo.",
        "Uma fresta de tecido de {0} mm aparece entre este preenchimento e um bordado antes dele. Deixe que se sobreponham um pouco.",
        "{0} mm da linha passam a descoberto, onde nada bordado depois a cobre.",
        "{0} furos de agulha seguidos quase no mesmo lugar: o tecido é cortado ali, e a linha embola.",
        "Um motivo de {0} mm: pequeno demais para se reconhecer a figura.",
        "Pontos curtos demais para a máquina manter: {0} deles, o menor com {1} mm. Uma máquina que descarta pontos curtos os descarta.",
        "{0} pontos seguidos com média de {1} mm: passa tão pouca linha em cada um que ela desfia na agulha e arrebenta.",
        "Está todo debaixo de preenchimentos bordados depois dele: nada dele aparece.",
    ],
    satin_of: "Cetim",
    open_zigzag: "Zigue-zague aberto",
    dont_save: "Não salvar",
    save_changes_to: "Salvar as alterações em",
    changes_would_be_lost: "Elas serão perdidas se você não salvar.",
    ok: "OK",
    no_files_here: "Nenhum arquivo de bordado ou imagem aqui",
    no_files_hint: "Escolha outra pasta à esquerda.",
    folder_unread: "Não foi possível ler esta pasta.",
    reading_folder: "Lendo a pasta…",
    unreadable: "Não foi possível ler",
    choose_a_file: "Clique em um arquivo para escolher",

    couldnt_open: "Não foi possível abrir",
    opening: "Abrindo",
    slow_to_come: "O arquivo está demorando a chegar: pode estar guardado em outro lugar e a caminho deste computador.",
    couldnt_save: "Não foi possível salvar",
    opened_with_notes: "Aberto, com algo deixado de fora",
    couldnt_import: "Não foi possível importar",
    imported_with_notes: "Importado, com algo deixado de fora",
    file_ends_early: "O arquivo termina antes do fim: podem faltar pontos.",
    font_missing: "Falta uma fonte",
    font_missing_line: "“{font}” não está neste computador. O texto feito com ela é bordado como foi salvo; para alterá-lo, escolha antes outra fonte para ele.",
    font_not_here: "Esta fonte não está neste computador. Escolha outra para alterar o texto.",
    not_an_embroidery_file: "não é um bordado nem um arquivo de máquina que o Broidy leia",

    stitch: ["ponto", "pontos", "pontos"],
    thread: ["linha", "linhas", "linhas"],
    file_found: ["arquivo", "arquivos", "arquivos"],
    size_found: ["tamanho", "tamanhos", "tamanhos"],
    design_found: ["bordado", "bordados", "bordados"],
    layer: ["camada", "camadas", "camadas"],
    object_found: ["objeto", "objetos", "objetos"],
    issue: ["problema", "problemas", "problemas"],
    color_block: ["cor", "cores", "cores"],
    font_lacking: [
        "fonte com letras faltando",
        "fontes com letras faltando",
        "fontes com letras faltando",
    ],
    counting: Counting::Two,
    thousands: '.',
    help: "Ajuda",
    whats_new: "Novidades do Broidy",
    contact_support: "Contatar o suporte…",
    version_is: "Versão {}",
    about_line: "Desenhe bordados, veja como são bordados e gere o arquivo que a sua máquina borda.",
    about_rights: "© Os autores do Broidy. Licença MIT.",
    about_thanks: "Com um agradecimento ao ZigZag e a quem o faz.",
    credits: "Créditos",
    on_github: "GitHub",
    whats_new_in: "Novidades do Broidy {}",
    reading_notes: "Lendo as notas da versão…",
    notes_elsewhere: "As mudanças desta versão estão nas notas da versão.",
    all_release_notes: "Todas as notas de versão",
    support_title: "Contatar o suporte",
    support_about: "Uma mensagem para quem faz o Broidy. Ela é publicada como uma issue na página do Broidy no GitHub, que abre no seu navegador com a mensagem preenchida: você a envia por lá, com a sua conta do GitHub.",
    support_topic: "Assunto",
    support_topics: ["Problema", "Sugestão", "Dúvida", "Outro assunto"],
    message: "Mensagem",
    message_hint: "O que aconteceu, ou o que você tem em mente",
    sent_with: "Vai junto: {}",
    continue_on_github: "Continuar no GitHub",
    add_color_table: "Adicionar tabela de cores",
    import_color_table: "Importar tabela de cores…",
    show_color_tables: "Abrir pasta das tabelas de cores",
    color_tables_hint: "Uma paleta do GIMP (.gpl) colocada nesta pasta vira uma tabela de cores na próxima vez que isto for aberto",
    color_tables: "Tabelas de cores (paletas do GIMP)",
    couldnt_add: "Não foi possível adicionar",
    not_a_color_table: "Não é uma tabela de cores que o Broidy lê: uma paleta do GIMP (.gpl), como as que o Inkscape e o GIMP usam.",
    color_table_empty: "A tabela de cores não tem nenhuma cor.",
    assistant: crate::assistant_words::PORTUGUESE,
    extensions: crate::extension_words::PORTUGUESE,
    send: crate::send_words::PORTUGUESE,
    template: crate::template_words::PORTUGUESE,
    subject: crate::subject_words::PORTUGUESE,
    lines: crate::lines_words::PORTUGUESE,
    eye: crate::eye_words::PORTUGUESE,
    teach: crate::teach_words::PORTUGUESE,
    flower: crate::flower_words::PORTUGUESE,
    couching: crate::couching_words::PORTUGUESE,
    settings: crate::settings_words::PORTUGUESE,
    mcp_server: "Servidor MCP",
    mcp_stopped: "Parado",
    mcp_running: "Em execução",
    mcp_couldnt_start: "Não foi possível iniciar: {}",
    mcp_port_taken: "a porta {} está em uso por outro programa",
    mcp_about: "Permite que um agente neste computador desenhe nos bordados abertos aqui, enquanto o Broidy estiver aberto. Cada chamada é um passo de desfazer.",
    mcp_address: "Endereço",
    mcp_address_about: "Streamable HTTP, atendido só neste computador. Quem tiver o endereço pode alterar seus bordados e abrir, salvar e exportar arquivos neste computador: passe-o somente ao seu próprio agente.",
    mcp_new_code: "Novo código",
    mcp_new_code_ask: "Trocar o código do endereço?",
    mcp_new_code_about: "Um agente que tenha este endereço deixa de alcançar o Broidy até receber o novo.",
    mcp_change_code: "Trocar",
    mcp_connect: "Conectar",
    mcp_other: "Outro",
    mcp_run_this: "Execute isto em um terminal:",
    mcp_add_to: "Adicione isto a {}:",
    mcp_beside: "Se o arquivo já tiver servidores, coloque este ao lado deles.",
    mcp_other_entry: "A maioria dos outros clientes aceita esta entrada nas configurações:",
    mcp_clients: "Clientes",
    mcp_no_clients: "Nenhum agente se conectou desde que o Broidy foi aberto.",
    mcp_activity: "Atividade",
    mcp_counts: "{} chamadas · {} requisições",
    mcp_no_calls: "Nenhuma chamada de ferramenta ainda.",
    mcp_tools: "Ferramentas ({})",
    mcp_failed: "Falhou",
    copied: "Copiado",
};

/// A text in capitals, as the language spoken writes them: Turkish has
/// a dot on the capital of its dotted i, and none on the other's.
pub fn capitals(text: &str) -> String {
    match Language::spoken() {
        Language::Turkish => text.replace('i', "İ").to_uppercase(),
        _ => text.to_uppercase(),
    }
}

/// A text in small letters, whichever language it's in: Turkish's dotted
/// capital I is the plain small one.
fn small(text: &str) -> String {
    text.replace('İ', "i").to_lowercase()
}

/// Whether what's typed after a number says it's in inches: the sign for
/// them, or what follows a number of them in any language the app speaks.
pub fn means_inches(typed: &str) -> bool {
    let typed = small(typed.trim());
    matches!(typed.as_str(), "\"" | "″")
        || Language::ALL
            .iter()
            .any(|language| small(language.words().inches) == typed)
}

/// The words of the language the app is speaking.
pub fn words() -> &'static Words {
    Language::spoken().words()
}

impl Language {
    /// Everything the app says, in this language.
    pub fn words(self) -> &'static Words {
        match self {
            Language::German => &german::WORDS,
            Language::English => &ENGLISH,
            Language::Spanish => &spanish::WORDS,
            Language::French => &french::WORDS,
            Language::Italian => &italian::WORDS,
            Language::Dutch => &dutch::WORDS,
            Language::Polish => &polish::WORDS,
            Language::Portuguese => &PORTUGUESE,
            Language::Turkish => &turkish::WORDS,
            Language::Russian => &russian::WORDS,
            Language::Japanese => &japanese::WORDS,
            Language::Chinese => &chinese::WORDS,
            Language::Korean => &korean::WORDS,
        }
    }
}

impl Words {
    /// What a weave to preview a design on is called; or none.
    pub fn fabric(&self, weave: Option<broidy_engine::weave::Weave>) -> &'static str {
        use broidy_engine::weave::Weave;
        let at = weave.and_then(|weave| Weave::ALL.iter().position(|other| *other == weave));
        at.map_or(self.no_fabric, |at| self.fabrics[at])
    }

    /// A whole number with its thousands set apart: 12,480.
    pub fn number(&self, n: usize) -> String {
        let digits = n.to_string();
        let mut out = String::new();
        for (i, digit) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push(self.thousands);
            }
            out.push(digit);
        }
        out
    }

    fn counted(&self, n: usize, ways: Counted) -> String {
        counted_as(&self.number(n), self.counting.said(n as u64, ways))
    }

    /// "3 issues".
    pub fn issues_found(&self, n: usize) -> String {
        self.counted(n, self.issue)
    }

    /// "12,480 stitches".
    pub fn stitches(&self, n: usize) -> String {
        self.counted(n, self.stitch)
    }

    /// A time to sew, as it's said: "45 s", "12 min", "1 h 05 min".
    pub fn time(&self, seconds: f64) -> String {
        let seconds = seconds.max(0.0).round() as u64;
        let minutes = (seconds + 30) / 60;
        // (By the minutes it rounds to: 59 and a half are an hour, not 60 min.)
        if seconds < 60 {
            format!("{seconds} s")
        } else if minutes < 60 {
            format!("{minutes} min")
        } else {
            format!("{} h {:02} min", minutes / 60, minutes % 60)
        }
    }

    /// How fast the player sews: "40 stitches a second".
    pub fn stitches_a_second(&self, a_second: f64) -> String {
        self.stitches_a_second
            .replace("{}", &self.number(a_second.round() as usize))
    }

    /// What a time to sew is reckoned at: "Estimated time to sew, at 600
    /// stitches a minute".
    pub fn sewn_at(&self, a_minute: f64) -> String {
        self.sewn_at.replace("{}", &self.number(a_minute.round() as usize))
    }

    /// "5 threads".
    pub fn thread_count(&self, n: usize) -> String {
        self.counted(n, self.thread)
    }

    /// "3 layers".
    pub fn layer_count(&self, n: usize) -> String {
        self.counted(n, self.layer)
    }

    /// "3 objects", of what a group or a folder holds.
    pub fn object_count(&self, n: usize) -> String {
        self.counted(n, self.object_found)
    }

    /// "12 lines", of a picture made lines.
    pub fn line_count(&self, n: usize) -> String {
        self.counted(n, self.lines.line)
    }

    /// "4 colors", of the color blocks a design is sewn in.
    pub fn color_count(&self, n: usize) -> String {
        self.counted(n, self.color_block)
    }

    /// "12 fonts missing letters", of the words tried in the fonts'
    /// window.
    pub fn fonts_lacking(&self, n: usize) -> String {
        self.counted(n, self.font_lacking)
    }

    /// What a font in the fonts' window says of the letters of the
    /// words tried it's missing: "Missing letters: ł ź".
    pub fn missing_letters(&self, letters: &str) -> String {
        self.missing_letters.replace("{letters}", letters)
    }

    /// What the button that says what the thread does after an object
    /// is called: "After Rose".
    pub fn after_object(&self, name: &str) -> String {
        self.after_object.replace("{}", name)
    }

    /// What the button that says what the thread does after one of a
    /// text's letters is called, by where the letter comes, counted
    /// from 1: "After letter 2".
    pub fn after_letter(&self, number: usize) -> String {
        self.after_letter.replace("{}", &self.number(number))
    }

    /// How long ago something was, so many seconds back: "now", "8
    /// minutes ago", "yesterday", "3 weeks ago".
    pub fn ago(&self, seconds: u64) -> String {
        let (minutes, hours, days) = (seconds / 60, seconds / 3600, seconds / 86_400);
        let (which, n) = match () {
            () if minutes == 0 => return self.now.to_string(),
            () if hours == 0 => (0, minutes),
            () if days == 0 => (1, hours),
            () if days < 7 => (2, days),
            () if days < 30 => (3, days / 7),
            () if days < 365 => (4, days / 30),
            () => (5, days / 365),
        };
        // (The number goes where a way has room for it: the way for one
        // has none in a language that says "a minute ago", and has in
        // one that says 21 minutes as it says one.)
        (self.counting.said(n, self.ago[which])).replace("{}", &self.number(n as usize))
    }

    /// "Version 1.0.1".
    pub fn version_is(&self, version: &str) -> String {
        self.version_is.replace("{}", version)
    }

    /// "What's new in Broidy 1.0.1".
    pub fn whats_new_in(&self, version: &str) -> String {
        self.whats_new_in.replace("{}", version)
    }

    /// "Goes with it: Broidy 1.0.1 on macOS (aarch64)", of a message to
    /// support.
    pub fn sent_with(&self, app: &str) -> String {
        self.sent_with.replace("{}", app)
    }

    /// "Couldn't start: " and why, of the MCP server.
    pub fn mcp_couldnt_start(&self, why: &str) -> String {
        self.mcp_couldnt_start.replace("{}", why)
    }

    /// "port 7265 is in use by another program".
    pub fn mcp_port_taken(&self, port: u16) -> String {
        self.mcp_port_taken.replace("{}", &port.to_string())
    }

    /// "Add this to ~/.gemini/config/mcp_config.json:".
    pub fn mcp_add_to(&self, file: &str) -> String {
        self.mcp_add_to.replace("{}", file)
    }

    /// "3 calls · 12 requests".
    pub fn mcp_counts(&self, calls: usize, requests: usize) -> String {
        (self.mcp_counts.replacen("{}", &calls.to_string(), 1)).replacen("{}", &requests.to_string(), 1)
    }

    /// "Tools (27)".
    pub fn mcp_tools(&self, count: usize) -> String {
        self.mcp_tools.replace("{}", &count.to_string())
    }

    /// "Broidy 1.0.1 is available".
    pub fn update_available(&self, version: &str) -> String {
        self.update_available.replace("{}", version)
    }

    /// "Broidy 1.0.1 is ready. Your designs open again as they are."
    pub fn update_ready(&self, version: &str) -> String {
        self.update_ready.replace("{}", version)
    }

    /// "Broidy 1.0.1 didn't start".
    pub fn didnt_start(&self, version: &str) -> String {
        self.didnt_start.replace("{}", version)
    }

    /// "Your designs couldn't be kept for the new version: …".
    pub fn designs_not_kept(&self, why: &str) -> String {
        self.designs_not_kept.replace("{}", why)
    }

    /// "Version 0.1.0 is the newest there is."
    pub fn newest_there_is(&self, version: &str) -> String {
        self.newest_there_is.replace("{}", version)
    }

    /// "You have version 0.1.0."
    pub fn you_have(&self, version: &str) -> String {
        self.you_have.replace("{}", version)
    }

    /// "last edited 8 minutes ago".
    pub fn last_edited(&self, ago: &str) -> String {
        self.last_edited.replace("{}", ago)
    }

    /// "Export 3 files", on Export's button.
    pub fn export_files(&self, n: usize) -> String {
        self.export_files.replace("{}", &self.counted(n, self.file_found))
    }

    /// What Export Sizes' button says: "Export 3 sizes".
    pub fn export_sizes_of(&self, n: usize) -> String {
        self.export_files.replace("{}", &self.counted(n, self.size_found))
    }

    /// What its panel is headed: the capsule's words, without the dots
    /// that say there's more to ask.
    pub fn export_sizes_title(&self) -> &'static str {
        self.export_sizes.trim_end_matches('…')
    }

    /// "Replace 2 files?", of the files a folder has already.
    pub fn replace_files(&self, n: usize) -> String {
        self.replace_files.replace("{}", &self.counted(n, self.file_found))
    }

    /// "Updating to Broidy 1.0.1".
    pub fn updating_to(&self, version: &str) -> String {
        self.updating_to.replace("{}", version)
    }

    /// "Downloading: 12.4 of 29.3 MB", of so many bytes.
    pub fn downloading(&self, come: u64, all: u64) -> String {
        let megabytes = |bytes: u64| self.figure(bytes as f64 / 1_000_000.0, 1);
        (self.downloading.replace("{done}", &megabytes(come.min(all)))).replace("{all}", &megabytes(all))
    }

    /// "The new version couldn't be put in this one's place: …".
    pub fn update_not_placed(&self, why: &str) -> String {
        self.update_not_placed.replace("{}", why)
    }

    /// "Not saved yet: Rose, Untitled. Save or close them, then press
    /// Update again."
    pub fn unsaved_before_update(&self, names: &str) -> String {
        (self.unsaved_before_update.replace("{names}", names)).replace("{update}", self.update)
    }

    /// "Rose.pes: the design has 300 threads…": why a design with more
    /// threads than a machine's file lists isn't written as it.
    pub fn too_many_threads(&self, file: &str, has: usize, most: usize) -> String {
        (self.too_many_threads.replace("{file}", file))
            .replace("{has}", &has.to_string())
            .replace("{most}", &most.to_string())
    }

    /// "Rose.pes: the design is in 80000 parts…": why a design in more
    /// parts than a PES lists isn't written as one.
    pub fn too_many_parts(&self, file: &str, has: usize, most: usize) -> String {
        (self.too_many_parts.replace("{file}", file))
            .replace("{has}", &has.to_string())
            .replace("{most}", &most.to_string())
    }

    /// "“Sewing” already has Rose.dst, Rose.pes."
    pub fn already_has(&self, folder: &str, files: &str) -> String {
        self.already_has.replace("{folder}", folder).replace("{files}", files)
    }

    /// "8 files", of the files found in a folder that the app opens.
    pub fn files_found(&self, n: usize) -> String {
        self.counted(n, self.file_found)
    }

    /// "8 designs", of the designs there are on the start screen.
    pub fn designs_found(&self, n: usize) -> String {
        self.counted(n, self.design_found)
    }

    /// The kinds of file the gallery shows, as their names end: "Opens:
    /// SVG, DST, PES · Pictures, as a photo or shapes: PNG, JPG". Either
    /// part alone, where the other's kinds aren't shown.
    pub fn gallery_opens(&self, embroidery: &[String], pictures: &[String]) -> String {
        let (opens, as_photo) = self.gallery_opens;
        let parts = [(opens, embroidery), (as_photo, pictures)];
        let said: Vec<String> = (parts.iter())
            .filter(|(_, kinds)| !kinds.is_empty())
            .map(|(before, kinds)| format!("{before}: {}", kinds.join(", ")))
            .collect();
        said.join(" · ")
    }

    /// What one of the gallery's ways of showing a folder is called:
    /// "All", "Embroidery", "Pictures".
    pub fn gallery_filter(&self, filter: crate::gallery::Filter) -> &'static str {
        use crate::gallery::Filter;
        match filter {
            Filter::Embroidery => self.gallery_filters[0],
            Filter::Pictures => self.gallery_filters[1],
            Filter::All => self.gallery_filters[2],
        }
    }

    /// What a new object is called: "Satin 2". `kind` is its stitch's,
    /// as the engine names it.
    pub fn object_name(&self, kind: &str, number: usize) -> String {
        let name = match kind {
            "run" => self.object_names[0],
            "satin" => self.object_names[1],
            "border" => self.object_names[3],
            "fill" | "photo" => self.object_names[2],
            kind => self.kind_name(kind),
        };
        format!("{name} {number}")
    }

    /// What a kind of stitch is called, as the engine names it: "Fill",
    /// "Cross-stitch".
    ///
    /// A ripple is called a contour: see [`Words::coverage`].
    pub fn kind_name(&self, kind: &str) -> &'static str {
        // (Rings that stand open are a contour too, here: the engine's
        // ripple, which has no name of its own in the app.)
        let kind = if kind == "ripple" { "contour" } else { kind };
        let at = broidy_engine::model::Stitch::KINDS
            .iter()
            .position(|other| *other == kind);
        at.map_or(self.object_names[2], |at| self.stitch_kinds[at])
    }

    /// What one of a flow's patterns is called.
    pub fn flow_pattern(&self, pattern: broidy_engine::model::FlowPattern) -> &'static str {
        let at = (broidy_engine::model::FlowPattern::ALL.iter()).position(|other| *other == pattern);
        self.flow_patterns[at.unwrap_or(0)]
    }

    /// What one of a flow's presets is called.
    pub fn flow_preset(&self, preset: broidy_engine::model::FlowPreset) -> &'static str {
        let at = (broidy_engine::model::FlowPreset::ALL.iter()).position(|other| *other == preset);
        self.flow_presets[at.unwrap_or(0)]
    }

    /// What says the way a flow's strokes go, as each is called, in the
    /// order they're offered.
    pub fn flow_directions(&self) -> [(broidy_engine::model::FlowDirection, &'static str); 4] {
        use broidy_engine::model::FlowDirection;
        let ways = [
            FlowDirection::Angle,
            FlowDirection::Guides,
            FlowDirection::Radial,
            FlowDirection::Boundary,
        ];
        std::array::from_fn(|k| (ways[k], self.flow_directions[k]))
    }

    /// The ways a flow's strokes are joined, as they're called, in the
    /// order they're offered, and what each does, in a line.
    pub fn flow_joins(&self) -> [(broidy_engine::model::FlowJoin, &'static str, &'static str); 4] {
        use broidy_engine::model::FlowJoin;
        let ways = [FlowJoin::Auto, FlowJoin::Jump, FlowJoin::Connected, FlowJoin::Trim];
        std::array::from_fn(|k| (ways[k], self.flow_joins[k], self.flow_join_hints[k]))
    }

    /// What one of the engine's patterns is called, by the name the
    /// engine has for it. (A pattern of sashiko keeps its own name.)
    pub fn pattern_name(&self, name: &str) -> &'static str {
        let drawn = broidy_engine::patterns::PATTERNS
            .iter()
            .filter(|pattern| pattern.sashiko().is_none());
        let at = drawn.clone().position(|pattern| pattern.name == name);
        at.and_then(|at| self.pattern_names.get(at).copied())
            .unwrap_or(self.custom_pattern)
    }

    /// What a folder of patterns is called.
    pub fn pattern_folder(&self, folder: broidy_engine::patterns::Folder) -> &'static str {
        let at = (broidy_engine::patterns::Folder::ALL.iter()).position(|other| *other == folder);
        self.pattern_folders[at.unwrap_or(0)]
    }

    /// What a way of laying a motif's copies out is called.
    pub fn motif_layout(&self, layout: broidy_engine::model::MotifLayout) -> &'static str {
        let at = (broidy_engine::model::MotifLayout::ALL.iter()).position(|other| *other == layout);
        self.motif_layouts[at.unwrap_or(0)]
    }

    /// What a satin's figure is called, or its having none.
    pub fn satin_figure(&self, figure: Option<broidy_engine::model::SatinPattern>) -> &'static str {
        use broidy_engine::model::SatinPattern;
        match figure {
            None => self.no_pattern,
            Some(SatinPattern::Wave) => self.wave,
            Some(SatinPattern::Chevron) => self.chevron,
            Some(SatinPattern::Hearts) => self.hearts,
            Some(SatinPattern::Leaves) => self.leaves,
            Some(SatinPattern::Diamonds) => self.diamonds,
            Some(SatinPattern::Stars) => self.stars,
            Some(SatinPattern::DoubleWave) => self.double_wave,
        }
    }

    /// What a meander's pattern is called.
    pub fn meander_pattern(&self, pattern: broidy_engine::model::MeanderPattern) -> &'static str {
        let at = (broidy_engine::model::MeanderPattern::ALL.iter()).position(|other| *other == pattern);
        self.meander_patterns[at.unwrap_or(0)]
    }

    /// What a kind of running stitch a sashiko is sewn in is called.
    pub fn pattern_run(&self, run: broidy_engine::model::PatternRun) -> &'static str {
        let at = (broidy_engine::model::PatternRun::ALL.iter()).position(|other| *other == run);
        self.pattern_runs[at.unwrap_or(0)]
    }

    /// What follows a number in a unit: "mm".
    pub fn unit_symbol(&self, unit: Unit) -> &'static str {
        match unit {
            Unit::Millimeters => "mm",
            Unit::Centimeters => "cm",
            Unit::Inches => self.inches,
            Unit::Points => "pt",
            Unit::Pixels => "px",
        }
    }

    /// A unit by its name, with what follows a number in it: "Millimeters
    /// (mm)"; the name alone where that's what follows its numbers too
    /// (German's "Zoll").
    pub fn unit_name(&self, unit: Unit) -> String {
        let at = Unit::ALL.iter().position(|other| *other == unit).unwrap_or(0);
        let (name, symbol) = (self.units[at], self.unit_symbol(unit));
        match small(name) == small(symbol) {
            true => name.to_owned(),
            false => format!("{name} ({symbol})"),
        }
    }

    /// What a pattern's tab is called: "Pattern: Pines 2".
    pub fn pattern_tab(&self, name: &str) -> String {
        self.pattern_tab.replace("{name}", name)
    }

    /// A tartan's stripe, by its place among them: "Stripe 2".
    pub fn stripe(&self, n: usize) -> String {
        self.stripe.replace("{n}", &n.to_string())
    }

    /// What the button of a stripe's color goes by.
    pub fn stripe_color(&self, n: usize) -> String {
        self.stripe_color.replace("{n}", &n.to_string())
    }

    /// What the button that takes a stripe away goes by.
    pub fn remove_stripe(&self, n: usize) -> String {
        self.remove_stripe.replace("{n}", &n.to_string())
    }

    /// A size on the cloth: "100 × 100 mm".
    pub fn size(&self, width: f64, height: f64, unit: Unit) -> String {
        format!("{} {}", self.sides(width, height, unit), self.unit_symbol(unit))
    }

    /// A size on the cloth without its unit, for the unit to follow: "100 × 100".
    pub fn sides(&self, width: f64, height: f64, unit: Unit) -> String {
        format!("{} × {}", self.length(width, unit), self.length(height, unit))
    }

    /// A length of so many millimetres, in a unit: to as many places as
    /// the unit is shown to, without the noughts it ends in.
    fn length(&self, mm: f64, unit: Unit) -> String {
        self.figure(unit.of(mm), unit.places())
    }

    /// A length the tool in hand is set to, in a unit: finer than a size
    /// is said, by as much as the unit is larger than a millimetre.
    /// `places` is how many it has in millimetres: "2.5 mm", "0.098 in".
    pub fn setting(&self, mm: f64, places: usize, unit: Unit) -> String {
        let places = match unit {
            Unit::Millimeters | Unit::Points | Unit::Pixels => places,
            Unit::Centimeters => places + 1,
            Unit::Inches => places + 2,
        };
        format!("{} {}", self.figure(unit.of(mm), places), self.unit_symbol(unit))
    }

    /// What a style of a fill is called.
    pub fn fill_style_name(&self, style: broidy_engine::model::FillStyle) -> &'static str {
        use broidy_engine::model::FillStyle;
        let at = FillStyle::ALL.iter().position(|other| *other == style).unwrap_or(0);
        self.fill_styles[at]
    }

    /// What a ready-made sett of a tartan is called.
    pub fn sett_name(&self, sett: broidy_engine::model::Sett) -> &'static str {
        use broidy_engine::model::Sett;
        let at = Sett::ALL.iter().position(|other| *other == sett).unwrap_or(0);
        self.sett_names[at]
    }

    /// What a style of the paintbrush is called.
    pub fn brush_style(&self, style: BrushStyle) -> &'static str {
        let at = BrushStyle::ALL.iter().position(|other| *other == style).unwrap_or(0);
        self.brush_styles[at]
    }

    /// What a satin ready to pick is called, after its width: "Satin 2 mm",
    /// "Satin 0.08 in".
    pub fn satin_named(&self, width: f64, unit: Unit) -> String {
        let places = if unit == Unit::Millimeters { 0 } else { unit.places() };
        let width = self.figure(unit.of(width), places);
        format!("{} {width} {}", self.satin_of, self.unit_symbol(unit))
    }

    /// What sets a number's tenths apart from its whole, as [`Words::figure`]
    /// has it: "." in English, "," in Portuguese.
    pub fn decimal_point(&self) -> char {
        match self.thousands {
            ',' => '.',
            _ => ',',
        }
    }

    /// A number to so many places at most, without the noughts it ends
    /// in: 3.94, 10, 0.5 (in Portuguese 3,94 and 0,5).
    pub fn figure(&self, number: f64, places: usize) -> String {
        let mut text = format!("{number:.places$}");
        if text.contains('.') {
            text.truncate(text.trim_end_matches('0').trim_end_matches('.').len());
        }
        if text == "-0" {
            text = "0".into();
        }
        match self.thousands {
            ',' => text,
            _ => text.replace('.', ","),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unit_whose_name_follows_its_numbers_is_named_once() {
        assert_eq!(ENGLISH.unit_name(Unit::Inches), "Inches (in)");
        assert_eq!(Language::German.words().unit_name(Unit::Inches), "Zoll");
        assert_eq!(Language::Turkish.words().unit_name(Unit::Inches), "İnç");
        assert_eq!(Language::Polish.words().unit_name(Unit::Inches), "Cale (cal)");
        for language in Language::ALL {
            assert!(means_inches(language.words().unit_symbol(Unit::Inches)), "{language:?}");
        }
        assert!(!means_inches("mm") && !means_inches(""));
    }

    #[test]
    fn files_are_counted_where_each_language_has_them_in_what_it_asks() {
        assert_eq!(ENGLISH.export_files(3), "Export 3 files");
        assert_eq!(ENGLISH.replace_files(1), "Replace 1 file?");
        assert_eq!(PORTUGUESE.replace_files(2), "Substituir 2 arquivos?");
        assert_eq!(Language::German.words().export_files(3), "3 Dateien exportieren");
        assert_eq!(Language::Spanish.words().replace_files(2), "¿Reemplazar 2 archivos?");
    }

    #[test]
    fn the_computers_language_is_spoken_where_the_app_speaks_it() {
        assert_eq!(Language::of_locale("pt-BR"), Language::Portuguese);
        assert_eq!(Language::of_locale("pt_PT"), Language::Portuguese);
        assert_eq!(Language::of_locale("de_DE.UTF-8"), Language::German);
        assert_eq!(Language::of_locale("es-MX"), Language::Spanish);
        assert_eq!(Language::of_locale("fr"), Language::French);
        assert_eq!(Language::of_locale("IT-it"), Language::Italian);
        assert_eq!(Language::of_locale("nl-BE"), Language::Dutch);
        assert_eq!(Language::of_locale("pl-PL"), Language::Polish);
        assert_eq!(Language::of_locale("tr-TR"), Language::Turkish);
        assert_eq!(Language::of_locale("en-GB"), Language::English);
        // One the app doesn't speak is English; so is none.
        assert_eq!(Language::of_locale("sv-SE"), Language::English);
        assert_eq!(Language::of_locale(""), Language::English);
        // Each goes by a code of its own, and is called something.
        for language in Language::ALL {
            assert_eq!(Language::of_code(language.code()), Some(language));
            assert!(!language.name().is_empty());
        }
        assert_eq!(Language::Portuguese.names_code(), "pt-BR");
        assert_eq!(Language::Polish.names_code(), "pl");
        // They're offered by what each is called in itself.
        let names: Vec<&str> = Language::ALL.iter().map(|language| language.name()).collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted);
    }

    /// A language by its code, held to be called what it calls itself,
    /// to be among the ones offered, and to be the one spoken on a
    /// computer set to each of the places.
    fn spoken_by(code: &str, name: &str, places: &[&str]) -> Language {
        let language = Language::of_code(code).unwrap_or_else(|| panic!("no language goes by {code}"));
        assert_eq!(language.name(), name);
        assert!(Language::ALL.contains(&language), "{name} isn't among the languages");
        for place in places {
            assert_eq!(Language::of_locale(place), language, "{place}");
        }
        language
    }

    #[test]
    fn japanese_is_spoken_by_its_own_name_and_on_a_computer_set_to_it() {
        spoken_by("ja", "日本語", &["ja-JP", "ja", "ja_JP.UTF-8"]);
    }

    /// Every letter a language's words are written in: its own file's,
    /// its words in the smaller sets, and what it calls the shapes and
    /// the designs. None, for the two whose words are in this file.
    fn letters_of(language: Language) -> std::collections::BTreeSet<char> {
        let its_own = match language {
            Language::German => include_str!("words/german.rs"),
            Language::Spanish => include_str!("words/spanish.rs"),
            Language::French => include_str!("words/french.rs"),
            Language::Italian => include_str!("words/italian.rs"),
            Language::Dutch => include_str!("words/dutch.rs"),
            Language::Polish => include_str!("words/polish.rs"),
            Language::Turkish => include_str!("words/turkish.rs"),
            Language::Russian => include_str!("words/russian.rs"),
            Language::Japanese => include_str!("words/japanese.rs"),
            Language::Chinese => include_str!("words/chinese.rs"),
            Language::Korean => include_str!("words/korean.rs"),
            Language::English | Language::Portuguese => return Default::default(),
        };
        let sets = [
            include_str!("couching_words.rs"),
            include_str!("extension_words.rs"),
            include_str!("eye_words.rs"),
            include_str!("flower_words.rs"),
            include_str!("lines_words.rs"),
            include_str!("send_words.rs"),
            include_str!("subject_words.rs"),
            include_str!("teach_words.rs"),
            include_str!("template_words.rs"),
            include_str!("video_words.rs"),
        ];
        let named = format!("pub const {}: ", format!("{language:?}").to_uppercase());
        let mut written = String::from(its_own);
        for set in sets {
            let from = set.find(&named).unwrap_or_else(|| panic!("{language:?}: no {named}"));
            let to = set[from..].find("\n};").map_or(set.len(), |to| from + to);
            written.push_str(&set[from..to]);
        }
        let tag = language.names_code();
        for group in broidy_engine::shapes::Group::ALL {
            written.push_str(broidy_engine::shapes::catalog::said_in(&group.titles(), tag));
        }
        for shape in broidy_engine::shapes::ready() {
            written.push_str(shape.title_in(tag));
        }
        let catalogs = [
            include_str!("../../shapes/index.json"),
            include_str!("../../designs/index.json"),
        ];
        for catalog in catalogs {
            let catalog: serde_json::Value = serde_json::from_str(catalog).expect("a catalog");
            for kind in ["groups", "shapes", "designs"] {
                for item in catalog[kind].as_array().into_iter().flatten() {
                    written.push_str(item["title"][tag].as_str().unwrap_or_default());
                }
            }
        }
        (written.chars())
            .filter(|letter| !letter.is_whitespace() && !letter.is_control())
            .collect()
    }

    /// No box where a letter should be: every letter of every language's
    /// words is one the interface's own font has, or the font the
    /// computer has for the language's writing, in each weight the
    /// interface is drawn in. (On a computer with no font for a writing
    /// its languages aren't offered, and aren't held to this.)
    #[test]
    fn every_letter_of_a_languages_words_is_drawn_in_the_apps_font_or_its_writings() {
        use crate::theme::{BOLD, MEDIUM, SEMIBOLD};
        use eframe::egui::FontFamily;
        let families = [
            FontFamily::Proportional,
            FontFamily::Name(MEDIUM.into()),
            FontFamily::Name(SEMIBOLD.into()),
            FontFamily::Name(BOLD.into()),
        ];
        for language in Language::ALL {
            let letters = letters_of(language);
            if letters.is_empty() {
                continue;
            }
            if !language.is_written() {
                eprintln!(
                    "every_letter_of_a_languages_words_is_drawn_in_the_apps_font_or_its_writings: skipped for {language:?}, this computer has no font for its writing"
                );
                continue;
            }
            let ctx = eframe::egui::Context::default();
            crate::theme::apply(&ctx);
            crate::script_fonts::give_with(&ctx, language.writing());
            let mut not_drawn = Vec::new();
            for family in &families {
                let its_own = language.writing().and_then(|writing| writing.font(family));
                for (letter, face) in crate::script_fonts::drawn_by(&ctx, family, letters.iter().copied()) {
                    let the_apps = face.as_deref().is_some_and(|face| face.starts_with("inter"));
                    let its_writings = (face.as_deref().zip(its_own.as_deref()))
                        .is_some_and(|(face, own)| crate::script_fonts::is_of(face, own));
                    if !the_apps && !its_writings {
                        let face = face.unwrap_or_else(|| "no font".into());
                        not_drawn.push(format!("{letter} (U+{:04X}) in {family:?}: {face}", letter as u32));
                    }
                }
            }
            assert!(
                not_drawn.is_empty(),
                "{language:?}: {} of its {} letters, in a weight each, aren't drawn in the app's font or its writing's:\n{}",
                not_drawn.len(),
                letters.len(),
                not_drawn.join("\n")
            );
            eprintln!("{language:?}: its {} letters are all drawn", letters.len());
        }
    }

    #[test]
    fn a_language_this_computer_has_no_font_to_write_isnt_offered() {
        // With a font for each writing, every language is; with none, the
        // ones in the letters the app brings are, in their order.
        assert_eq!(Language::offered_where(|_| true), Language::ALL);
        let unwritten = Language::offered_where(|_| false);
        assert!(unwritten.len() < Language::ALL.len());
        assert!(unwritten.iter().all(|language| language.writing().is_none()));
        assert!(unwritten.contains(&Language::English) && unwritten.contains(&Language::Turkish));
        for language in Language::ALL {
            let Some(writing) = language.writing() else {
                assert!(language.is_written(), "{language:?}");
                continue;
            };
            let without = Language::offered_where(|other| other != writing);
            assert!(!without.contains(&language), "{language:?}");
            // (And what's offered here is what this computer can write.)
            assert_eq!(Language::offered().contains(&language), writing.has_a_font());
            assert_eq!(language.is_written(), writing.has_a_font());
        }
    }

    #[test]
    fn a_counted_thing_says_where_its_number_goes_or_has_it_before() {
        // As most have it: the number, a space, the thing.
        assert_eq!(ENGLISH.counted(3, ["stitch", "stitches", "stitches"]), "3 stitches");
        assert_eq!(counted_as("3", "steps"), "3 steps");
        // A language that writes the number against its word, or after
        // it, says where it goes.
        assert_eq!(ENGLISH.counted(12_480, ["{}針"; 3]), "12,480針");
        assert_eq!(ENGLISH.counted(3, ["파일 {}개"; 3]), "파일 3개");
        assert_eq!(counted_as("2", "{}件のコメント"), "2件のコメント");
        // How long ago: the number goes where the way has room for it,
        // in the way for one as in the others (Russian's 21 minutes are
        // said as one is).
        let said = Words {
            ago: [["{} m1", "{} m2", "{} m5"]; 6],
            counting: Counting::Few,
            ..ENGLISH
        };
        assert_eq!(said.ago(60), "1 m1");
        assert_eq!(said.ago(3 * 60), "3 m2");
        assert_eq!(said.ago(5 * 60), "5 m5");
        // (And one that has a word for one says the word.)
        assert_eq!(ENGLISH.ago(86_400), "yesterday");
    }

    #[test]
    fn korean_is_spoken_by_its_own_name_and_on_a_computer_set_to_it() {
        spoken_by("ko", "한국어", &["ko-KR", "ko", "ko_KR.UTF-8"]);
    }

    #[test]
    fn chinese_is_spoken_by_its_own_name_and_on_a_computer_set_to_it_simplified() {
        let places = [
            "zh-CN",
            "zh-Hans",
            "zh-Hans-CN",
            "zh_CN.UTF-8",
            "zh-SG",
            "zh-Hans-HK",
            "zh",
        ];
        spoken_by("zh-Hans", "简体中文", &places);
        // A computer set to Chinese as it's written the traditional way
        // isn't spoken to in the simplified one: English.
        for place in ["zh-TW", "zh-Hant", "zh-Hant-TW", "zh_HK.UTF-8", "zh-MO", "zh-Hant-CN"] {
            assert_eq!(Language::of_locale(place), Language::English, "{place}");
        }
    }

    #[test]
    fn russian_is_spoken_by_its_own_name_and_on_a_computer_set_to_it() {
        spoken_by("ru", "Русский", &["ru-RU", "ru", "ru_RU.UTF-8", "ru-KZ"]);
    }

    /// Russian says so many of a thing three ways, as Polish does, but
    /// says every number that ends in one, eleven apart, as it says
    /// one: 1 стежок, 21 стежок, 101 стежок; 2, 3, 4, 22 стежка; 5, 11,
    /// 12, 14, 20, 25, 111 стежков.
    #[test]
    fn russian_says_so_many_of_a_thing_in_its_three_ways() {
        let russian = Language::Russian.words();
        let ways = ["one", "few", "many"];
        let numbers = [
            (0, "many"),
            (1, "one"),
            (2, "few"),
            (3, "few"),
            (4, "few"),
            (5, "many"),
            (10, "many"),
            (11, "many"),
            (12, "many"),
            (14, "many"),
            (15, "many"),
            (20, "many"),
            (21, "one"),
            (22, "few"),
            (24, "few"),
            (25, "many"),
            (100, "many"),
            (101, "one"),
            (102, "few"),
            (111, "many"),
            (112, "many"),
            (114, "many"),
            (121, "one"),
            (1001, "one"),
            (1011, "many"),
        ];
        for (n, said) in numbers {
            assert_eq!(russian.counting.said(n, ways), said, "{n}");
            assert_eq!(russian.assistant.counting.said(n, ways), said, "the agent's, {n}");
        }
        // In its own words: stitches, layers, files, and how long ago.
        for (n, said) in [
            (1, "1 стежок"),
            (2, "2 стежка"),
            (5, "5 стежков"),
            (11, "11 стежков"),
            (21, "21 стежок"),
            (22, "22 стежка"),
            (25, "25 стежков"),
            (111, "111 стежков"),
            (121, "121 стежок"),
            (1_001, "1\u{a0}001 стежок"),
            (12_480, "12\u{a0}480 стежков"),
        ] {
            assert_eq!(russian.stitches(n), said);
        }
        assert_eq!(russian.files_found(1), "1 файл");
        assert_eq!(russian.files_found(3), "3 файла");
        assert_eq!(russian.files_found(21), "21 файл");
        assert_eq!(russian.files_found(40), "40 файлов");
        assert_eq!(russian.issues_found(1), "1 проблема");
        assert_eq!(russian.issues_found(4), "4 проблемы");
        assert_eq!(russian.issues_found(31), "31 проблема");
        assert_eq!(russian.issues_found(12), "12 проблем");
        assert_eq!(russian.ago(60), "1 минуту назад");
        assert_eq!(russian.ago(2 * 60), "2 минуты назад");
        assert_eq!(russian.ago(5 * 60), "5 минут назад");
        assert_eq!(russian.ago(11 * 60), "11 минут назад");
        assert_eq!(russian.ago(21 * 60), "21 минуту назад");
        assert_eq!(russian.ago(3600), "1 час назад");
        assert_eq!(russian.ago(21 * 3600), "21 час назад");
        assert_eq!(russian.ago(23 * 3600), "23 часа назад");
        assert_eq!(russian.ago(86_400), "вчера");
        assert_eq!(russian.ago(5 * 86_400), "5 дней назад");
        assert_eq!(russian.ago(21 * 365 * 86_400), "21 год назад");
        assert_eq!(russian.ago(5 * 365 * 86_400), "5 лет назад");
    }

    #[test]
    fn so_many_of_a_thing_are_said_as_each_language_says_them() {
        let ways = ["one", "few", "many"];
        for (n, said) in [(0, "many"), (1, "one"), (2, "many"), (5, "many"), (22, "many")] {
            assert_eq!(Counting::Two.said(n, ways), said, "{n}");
        }
        for (n, said) in [(0, "one"), (1, "one"), (2, "many"), (21, "many")] {
            assert_eq!(Counting::NoneAsOne.said(n, ways), said, "{n}");
        }
        let polish = [
            (0, "many"),
            (1, "one"),
            (2, "few"),
            (4, "few"),
            (5, "many"),
            (11, "many"),
            (12, "many"),
            (14, "many"),
            (21, "many"),
            (22, "few"),
            (25, "many"),
            (112, "many"),
            (124, "few"),
        ];
        for (n, said) in polish {
            assert_eq!(Counting::Few.said(n, ways), said, "{n}");
        }
        // In the languages themselves: Polish has its three ways, and
        // French says none of a thing as it says one.
        let after = |said: String| said.split_once(' ').map(|(_, thing)| thing.to_string()).unwrap();
        let polish = Language::Polish.words();
        let (one, few, many) = (
            after(polish.stitches(1)),
            after(polish.stitches(3)),
            after(polish.stitches(7)),
        );
        assert!(one != few && few != many && one != many, "{one}, {few}, {many}");
        assert_eq!(after(polish.stitches(23)), few);
        assert_eq!(after(polish.stitches(13)), many);
        assert_ne!(polish.ago(3 * 3600), polish.ago(6 * 3600).replace('6', "3"));
        let french = Language::French.words();
        assert_eq!(after(french.stitches(0)), after(french.stitches(1)));
        assert_ne!(after(french.stitches(2)), after(french.stitches(1)));
        // A number's thousands and its parts are set apart as each does.
        assert_eq!(french.number(12_480), "12\u{a0}480");
        assert_eq!(french.figure(2.5, 1), "2,5");
        assert_eq!(Language::German.words().number(12_480), "12.480");
        assert_eq!(Language::German.words().figure(0.125, 3), "0,125");
    }

    #[test]
    fn every_language_fills_in_what_its_words_leave_room_for() {
        for language in Language::ALL {
            let said = language.words();
            let whole = |text: String| {
                assert!(!text.trim().is_empty(), "{language:?}: nothing said");
                assert!(!text.contains(['{', '}']), "{language:?}: {text}");
                text
            };
            let has = |text: String, part: &str| {
                let text = whole(text);
                assert!(text.contains(part), "{language:?}: {part} isn't in {text}");
            };
            for n in [0, 1, 2, 3, 5, 12, 22, 1_200] {
                has(said.stitches(n), &said.number(n));
                whole(said.issues_found(n));
                whole(said.thread_count(n));
                whole(said.layer_count(n));
                whole(said.object_count(n));
                whole(said.color_count(n));
                has(said.fonts_lacking(n), &said.number(n));
                whole(said.files_found(n));
                whole(said.designs_found(n));
                has(said.export_files(n), &said.counted(n, said.file_found));
                has(said.replace_files(n), &said.counted(n, said.file_found));
                // (It asks, with the sign its writing asks with.)
                let asks = said.replace_files(n);
                assert!(asks.contains(['?', '？']), "{language:?}: {asks} doesn't ask");
                whole(said.assistant.steps(n));
                whole(said.assistant.turns(n as u64));
                // (The issues the agent's asked to fix at once: two or more.)
                if n > 1 {
                    has(said.assistant.fix_these(n), &n.to_string());
                }
                has(said.assistant.comments_went(n), &n.to_string());
                has(said.assistant.uncomment(n), &n.to_string());
                has(said.assistant.comment_called(n, "Make it red"), "Make it red");
                has(said.assistant.comment_called(n, "Make it red"), &n.to_string());
            }
            has(said.assistant.fix_all_with.replace("{agent}", "Codex"), "Codex");
            whole(said.assistant.fix_all.to_string());
            for seconds in [
                0, 59, 60, 150, 3_600, 9_000, 86_400, 200_000, 700_000, 3_000_000, 40_000_000, 90_000_000,
            ] {
                whole(said.ago(seconds));
                whole(said.assistant.ago(seconds));
            }
            has(said.ago(5 * 60), "5");
            has(said.after_object("Rose"), "Rose");
            has(said.missing_letters("ł ź"), "ł ź");
            // The buttons under the fonts' window's list say what they're
            // told by, whatever its letters' case.
            for (told, word) in [
                (said.show_fonts_lacking, said.show_lacking),
                (said.hide_fonts_lacking, said.hide_lacking),
            ] {
                has(told.to_lowercase(), &word.to_lowercase());
            }
            has(said.after_letter(2), "2");
            has(said.version_is("1.2.3"), "1.2.3");
            has(said.whats_new_in("1.2.3"), "1.2.3");
            has(said.sent_with("Broidy 1.2.3"), "Broidy 1.2.3");
            has(said.mcp_couldnt_start("the why"), "the why");
            has(said.mcp_port_taken(7265), "7265");
            has(said.mcp_add_to("~/config.json"), "~/config.json");
            has(said.mcp_tools(66), "66");
            has(said.update_available("1.2.3"), "1.2.3");
            has(said.newest_there_is("1.2.3"), "1.2.3");
            has(said.you_have("1.2.3"), "1.2.3");
            has(said.last_edited("xyz"), "xyz");
            has(said.already_has("Sewing", "Rose.dst"), "Sewing");
            has(said.already_has("Sewing", "Rose.dst"), "Rose.dst");
            has(said.updating_to("1.2.3"), "1.2.3");
            has(said.downloading(12_400_000, 29_300_000), &said.figure(12.4, 1));
            has(said.downloading(12_400_000, 29_300_000), &said.figure(29.3, 1));
            has(said.update_not_placed("the why"), "the why");
            has(said.unsaved_before_update("Rose, Violet"), "Rose, Violet");
            has(said.unsaved_before_update("Rose, Violet"), said.update);
            has(said.update_ready("1.2.3"), "1.2.3");
            has(said.didnt_start("1.2.3"), "1.2.3");
            has(said.designs_not_kept("the why"), "the why");
            for told in [
                said.update_installing,
                said.couldnt_update,
                said.update_unreached,
                said.update_damaged,
                said.update_not_signed,
                said.save_before_update,
                said.release_page,
                said.relaunch_to_update,
                said.put_back,
                said.settings.download_updates,
            ] {
                whole(told.to_string());
            }
            // (Relaunch to Update isn't Update, nor what checks for one.)
            assert_ne!(said.relaunch_to_update, said.update, "{language:?}");
            assert_ne!(
                said.settings.download_updates, said.settings.updates_at_start,
                "{language:?}"
            );
            whole(said.not_all_exported.to_string());
            for why in [
                said.too_many_threads("Rose.pes", 300, 256),
                said.too_many_parts("Rose.pes", 80_000, 65_535),
            ] {
                has(why.clone(), "Rose.pes");
                assert!(why.ends_with(['.', '。']), "{language:?}: {why}");
            }
            has(said.too_many_threads("Rose.pes", 300, 256), "300");
            has(said.too_many_threads("Rose.pes", 300, 256), "256");
            has(said.too_many_parts("Rose.pes", 80_000, 65_535), "80000");
            has(said.too_many_parts("Rose.pes", 80_000, 65_535), "65535");
            has(said.too_many_parts("Rose.pes", 80_000, 65_535), "PEC");
            has(said.stitches_a_second(40.0), "40");
            has(said.sewn_at(600.0), "600");
            has(said.satin_named(2.0, Unit::Millimeters), "2 mm");
            // (The calls come before the requests, as they're counted.)
            let counts = whole(said.mcp_counts(3, 12));
            let (calls, requests) = (counts.find('3').unwrap(), counts.find("12").unwrap());
            assert!(calls < requests, "{language:?}: {counts}");
            let kinds = ["SVG".to_string(), "PES".to_string()];
            has(said.gallery_opens(&kinds, &["PNG".to_string()]), "SVG, PES");
            for unit in Unit::ALL {
                whole(said.unit_name(unit));
                has(said.size(100.0, 62.5, unit), "×");
            }
            // What's asked for by name after a slash: each name one word
            // in small letters, none said twice, and found again by it.
            let asks = said.assistant.asks_from("");
            assert!(asks.len() >= 6, "{language:?}");
            for request in &asks {
                let name = request.name;
                assert!(
                    !name.is_empty() && !name.contains(char::is_whitespace),
                    "{language:?}: {name}"
                );
                assert_eq!(name, name.to_lowercase(), "{language:?}");
                assert_eq!(
                    asks.iter().filter(|other| other.name == name).count(),
                    1,
                    "{language:?}: {name}"
                );
                let asked = said.assistant.asked(&format!("/{name} a rose"));
                assert_eq!(asked, format!("{} a rose", request.ask), "{language:?}");
            }
        }
    }

    #[test]
    fn numbers_have_their_thousands_set_apart() {
        assert_eq!(ENGLISH.number(7), "7");
        assert_eq!(ENGLISH.number(480), "480");
        assert_eq!(ENGLISH.number(12_480), "12,480");
        assert_eq!(PORTUGUESE.number(1_234_567), "1.234.567");
    }

    #[test]
    fn one_of_a_thing_is_said_as_one() {
        assert_eq!(ENGLISH.stitches(1), "1 stitch");
        assert_eq!(ENGLISH.stitches(2_000), "2,000 stitches");
        assert_eq!(PORTUGUESE.thread_count(1), "1 linha");
    }

    #[test]
    fn a_size_drops_a_tenth_it_doesnt_have() {
        assert_eq!(ENGLISH.size(100.0, 62.46, Unit::Millimeters), "100 × 62.5 mm");
        assert_eq!(PORTUGUESE.size(100.0, 62.46, Unit::Millimeters), "100 × 62,5 mm");
    }

    #[test]
    fn a_size_is_said_in_the_unit_asked_for() {
        let said: Vec<String> = Unit::ALL.iter().map(|unit| ENGLISH.size(100.0, 130.0, *unit)).collect();
        assert_eq!(
            said,
            [
                "100 × 130 mm",
                "10 × 13 cm",
                "3.94 × 5.12 in",
                "283.5 × 368.5 pt",
                "378 × 491 px"
            ]
        );
        assert_eq!(PORTUGUESE.size(100.0, 130.0, Unit::Inches), "3,94 × 5,12 pol");
        assert_eq!(ENGLISH.sides(101.6, 200.0, Unit::Inches), "4 × 7.87");
    }

    #[test]
    fn a_time_is_said_in_what_its_long_enough_for() {
        let said: Vec<String> = ([0.0, 45.4, 60.0, 700.0, 3569.0, 3570.0, 3900.0, 36_000.0].iter())
            .map(|seconds| ENGLISH.time(*seconds))
            .collect();
        assert_eq!(
            said,
            [
                "0 s",
                "45 s",
                "1 min",
                "12 min",
                "59 min",
                "1 h 00 min",
                "1 h 05 min",
                "10 h 00 min"
            ]
        );
        assert_eq!(
            ENGLISH.sewn_at(600.0),
            "Estimated time to sew, at 600 stitches a minute"
        );
        assert_eq!(
            PORTUGUESE.sewn_at(1200.0),
            "Tempo estimado de bordado, a 1.200 pontos por minuto"
        );
    }

    #[test]
    fn a_figure_drops_the_noughts_it_ends_in() {
        let said: Vec<String> = ([0.125, 0.5, 20.0, -0.25, -0.0001, 100.0].iter())
            .map(|number| ENGLISH.figure(*number, 3))
            .collect();
        assert_eq!(said, ["0.125", "0.5", "20", "-0.25", "0", "100"]);
        assert_eq!(PORTUGUESE.figure(0.125, 3), "0,125");
    }

    #[test]
    fn each_unit_has_its_name_with_what_follows_a_number() {
        let named: Vec<String> = Unit::ALL.iter().map(|unit| ENGLISH.unit_name(*unit)).collect();
        assert_eq!(
            named,
            [
                "Millimeters (mm)",
                "Centimeters (cm)",
                "Inches (in)",
                "Points (pt)",
                "Pixels (px)"
            ]
        );
        assert_eq!(PORTUGUESE.unit_name(Unit::Inches), "Polegadas (pol)");
    }
}
